//! Four voices: their nodes in the order in which they need each other, and the six operators.
use crate::functions::{clamp, exp2, sin_pi, Ramp, Random};
use crate::node::{self, Inputs, Node, Setup};
use crate::noise::{Kind, Tables};
use crate::operator::{Moves, Operator, Signal, Sound, CYCLE, PHASE, PITCH, RING};
use crate::params::{feedback, knob, main, matrix, mixer, source, tune, FEEDBACKS, MACROS, MAIN, MATRIX, MIXERS, NODES, PAN_MOD, SOURCES, TUNE};
use crate::patch::{lag, matrix_index, Patch, LINEAR_FM, NOISE, OPS};
use crate::simd::{each_lane, mask, F4, U4};
use crate::waves::{self, Wave, WAVES};
use crate::BLOCK;

pub const LANES: usize = 4;
const FADE_BLOCKS: u8 = 32;
/// What a voice at its loudest is worth in the mix.
const VOICE_LEVEL: f32 = 0.15;
const BLOCKER: f32 = 0.9993;

/// Which of the envelopes a key starts again.
#[derive(Clone, Copy, PartialEq)]
pub enum Again {
    /// Another key while one is held.
    Moved,
    /// A key after the last was let go.
    Struck
}

/// How a voice begins.
#[derive(Clone, Copy)]
pub struct Start {
    pub key: f32,
    pub velocity: f32,
    /// From -1 to 1 among the voices of the note.
    pub place: f32,
    pub has_center: bool,
    pub random_phase: bool,
    pub seed: u32,
    /// Where it glides from, how far that is in a block.
    pub glide: f32,
    pub glide_step: f32
}

#[derive(Clone, Copy)]
struct Mix {
    left: Ramp,
    right: Ramp,
    // what is taken off an offset
    input: F4,
    output: F4
}

pub struct Group {
    /// The voices that sound, a bit each.
    pub active: u8,
    on: u64,
    inputs: Inputs,
    nodes: [Node; NODES],
    ops: [Operator; OPS],
    depths: [Ramp; NODES - MATRIX],
    feedbacks: [Ramp; OPS],
    mixes: [Mix; OPS],
    main: [Ramp; 2],
    /// The last block of both sides, for the sound of version 1.2.
    last: [Signal; 2],
    sums: node::Sums,
    gains: [F4; 2],
    key: F4,
    velocity: F4,
    pan: F4,
    tuned: F4,
    // a voice in the middle, of a note with one in the middle
    centers: U4,
    has_center: U4,
    glide: F4,
    glide_step: F4,
    fades: [u8; LANES],
    fading: u8,
    random: Random
}

/// What the groups add up to.
pub struct Bus {pub left: Signal, pub right: Signal}

/// What the editor shows of a block, only gathered while it does.
pub struct Peaks {pub wanted: bool, pub ops: [f32; OPS]}

fn blend(mode: usize, base: F4, depth: F4, lfo: F4) -> F4 {
    let one = F4::splat(1.0);
    match mode {
        0 => base + depth * lfo,
        1 => base * (one - depth + depth * lfo),
        _ => base * (one - depth * lfo)
    }
}

/// Both sides for -1 to 1, 1 each in the middle.
fn pan_law(pan: F4) -> [F4; 2] {
    let turn = (pan + F4::splat(1.0)) * F4::splat(0.25);
    let level = F4::splat(core::f32::consts::SQRT_2);
    [sin_pi(F4::splat(0.5) - turn) * level, sin_pi(turn) * level]
}

fn go(ramp: &mut Ramp, to: F4, fresh: u8, first: impl FnOnce() -> F4) {
    ramp.from = if fresh == 0 {ramp.to} else {mask(fresh).select(first(), ramp.to)};
    ramp.to = to;
}

/// The level of a node at the block's end, and for voices that begin at its start.
fn level(ramp: &mut Ramp, node: &Node, setup: &Setup, fresh: u8, at: impl Fn(F4, F4) -> F4) {
    let value = |env: F4, lfo: F4| at(env, if setup.lfo.enveloped {lfo * env} else {lfo});
    go(ramp, value(node.env.value, node.lfo.value), fresh, || value(node.env.before, node.lfo.before));
}

impl Group {
    pub fn init(&mut self, index: usize) {
        self.random = Random::new(index as u32 * 97 + 1);
        for (op, operator) in self.ops.iter_mut().enumerate() {operator.seed((index * OPS + op) as u32 * 31 + 7)}
        for node in &mut self.nodes {
            for lane in 0..LANES {node.stop(lane)}
        }
    }

    pub fn silence(&mut self) {each_lane(self.active, |lane| self.free(lane))}

    fn free(&mut self, lane: usize) {
        self.active &= !(1 << lane);
        self.fading &= !(1 << lane);
        self.inputs.fresh &= !(1 << lane);
        for node in &mut self.nodes {node.stop(lane)}
        for ramp in &mut self.main {
            *ramp = Ramp {from: ramp.from.with(lane, 0.0), to: ramp.to.with(lane, 0.0)};
        }
        self.gains = self.gains.map(|gain| gain.with(lane, 0.0));
    }

    fn input(&mut self, source: usize, lane: usize, value: f32) {self.inputs.values[source] = self.inputs.values[source].with(lane, value)}

    fn gate(&mut self, lane: usize, held: bool) {
        self.inputs.held = self.inputs.held & !(1 << lane) | (held as u8) << lane;
        self.inputs.changed = true;
        self.input(node::GATED, lane, held as i32 as f32);
        self.input(node::RELEASED, lane, !held as i32 as f32);
    }

    /// What is the same for all voices.
    fn common(&mut self, patch: &Patch) {
        for index in 0..OPS {
            let level = F4::splat(patch.value(MACROS + index, knob::LEVEL));
            self.inputs.values[node::MACRO + index] = level;
            if !patch.nodes[MACROS + index].on {self.inputs.values[node::MACRO_OUTPUT + index] = level}
        }
    }

    pub fn start(&mut self, lane: usize, start: &Start, patch: &Patch) {
        self.free(lane);
        for signal in &mut self.last {
            for value in signal {*value = value.with(lane, 0.0)}
        }
        if self.active == 0 {self.on = 0}
        self.active |= 1 << lane;
        self.gate(lane, true);
        self.common(patch);
        self.place(lane, start.key, start.velocity);
        self.velocity = self.velocity.with(lane, start.velocity);
        self.input(node::VELOCITY, lane, start.velocity);
        self.input(node::UNISON, lane, start.place);
        self.has_center = lane_mask(self.has_center, lane, start.has_center);
        self.centers = lane_mask(self.centers, lane, start.has_center && start.place == 0.0);
        self.glide = self.glide.with(lane, start.glide);
        self.glide_step = self.glide_step.with(lane, start.glide_step);
        self.inputs.fresh |= 1 << lane;
        for index in 0..NODES {
            if patch.nodes[index].on {self.begin(index, 1 << lane, start.seed, start.random_phase, patch)}
        }
        if self.on == 0 {self.on = on_bits(patch)}
    }

    /// The lanes' voices begin in one node.
    fn begin(&mut self, index: usize, lanes: u8, seed: u32, random_phase: bool, patch: &Patch) {
        let setup = &patch.nodes[index];
        each_lane(lanes, |lane| {
            let sums = self.nodes[index].start(lane, setup, &self.inputs, &patch.clock, index, seed, &mut self.random);
            match index {
                SOURCES..FEEDBACKS => {
                    let op = index - SOURCES;
                    let mut phase = patch.value(index, source::PHASE) + sums[2].lane(lane);
                    if random_phase && patch.choice(index, source::UNISON) & 1 == 1 {phase += self.random.unipolar().lane(lane)}
                    self.ops[op].start(lane, phase - libm::floorf(phase));
                }
                MIXERS..MACROS => {
                    let mix = &mut self.mixes[index - MIXERS];
                    (mix.input, mix.output) = (mix.input.with(lane, 0.0), mix.output.with(lane, 0.0));
                }
                TUNE => self.tuned = self.tuned.with(lane, 0.0),
                PAN_MOD => self.pan = self.pan.with(lane, 0.0),
                _ => {}
            }
        });
    }

    fn place(&mut self, lane: usize, key: f32, velocity: f32) {
        self.key = self.key.with(lane, key);
        self.velocity = self.velocity.with(lane, velocity);
        self.input(node::KEY, lane, (key - 60.0) / 12.0);
        self.inputs.changed = true;
    }

    /// Another key for a voice. `blocks` is how long it glides, 0 for not at all.
    pub fn move_to(&mut self, lane: usize, key: f32, velocity: f32, blocks: f32) {
        let distance = if blocks > 0.0 {self.key.lane(lane) + self.glide.lane(lane) - key} else {0.0};
        self.glide = self.glide.with(lane, distance);
        self.glide_step = self.glide_step.with(lane, if distance == 0.0 {0.0} else {distance / blocks});
        self.place(lane, key, velocity);
    }

    /// What is left of a glide, and how far it goes in a block.
    pub fn gliding(&self, lane: usize) -> (f32, f32, f32) {(self.key.lane(lane), self.glide.lane(lane), self.glide_step.lane(lane))}

    pub fn again(&mut self, lane: usize, how: Again, patch: &Patch) {
        self.gate(lane, true);
        let rephase = patch.is_on(MAIN, main::REPHASE) && !patch.is_on(MAIN, main::UNISON_RANDOM_PHASE);
        for index in 0..NODES {
            let setup = &patch.nodes[index];
            // 0 starts with the gate, 1 only with a voice, 2 with every key, 4 when the key goes up
            if !setup.on || if how == Again::Moved {setup.trigger != 2} else {matches!(setup.trigger, 1 | 4)} {continue}
            self.nodes[index].retrigger(lane, setup, &self.inputs, &patch.clock);
            if rephase && (SOURCES..FEEDBACKS).contains(&index) {self.ops[index - SOURCES].rephase(lane)}
        }
    }

    pub fn velocity(&mut self, lane: usize, velocity: f32) {self.velocity = self.velocity.with(lane, velocity)}

    pub fn release(&mut self, lane: usize) {self.gate(lane, false)}

    pub fn fade(&mut self, lane: usize) {
        self.release(lane);
        if self.fading >> lane & 1 == 1 {return}
        self.fading |= 1 << lane;
        self.fades[lane] = FADE_BLOCKS;
    }

    pub fn is_fading(&self, lane: usize) -> bool {self.fading >> lane & 1 == 1}

    fn advance(&mut self, index: usize, patch: &Patch) -> Option<node::Sums> {
        self.nodes[index].advance(&patch.nodes[index], &self.inputs, &patch.clock, &mut self.random)
    }

    /// A block of its voices is added to the bus.
    pub fn render(&mut self, patch: &Patch, changed: bool, waves: &[Wave; WAVES], tables: &Tables, bus: &mut Bus, peaks: &mut Peaks) {
        let zero = F4::splat(0.0);
        let one = F4::splat(1.0);
        let fresh = self.inputs.fresh;
        if changed {
            self.common(patch);
            let on = on_bits(patch);
            let mut begins = on & !self.on;
            while begins != 0 {
                let index = begins.trailing_zeros() as usize;
                begins &= begins - 1;
                self.begin(index, self.active, index as u32, false, patch);
            }
            self.on = on;
        }
        self.inputs.moving = 0;
        let velocity = &mut self.inputs.values[node::VELOCITY];
        let distance = self.velocity - *velocity;
        if distance.abs().above(F4::splat(1e-5)).any() {
            *velocity = *velocity + distance * F4::splat(lag(0.01, patch.clock.rate));
            self.inputs.moving |= 1 << node::VELOCITY;
        }
        for index in 0..OPS {self.knob(index, patch)}
        self.tuning(patch);
        let moved = self.output(patch, fresh);
        let pitch = self.pitch(patch);
        let place = self.inputs.values[node::UNISON];
        let spread = F4::splat(libm::exp2f(patch.value(MAIN, main::UNISON_SPREAD)) - 1.0) * place;
        let unison = place.reaches(zero).select(one + spread, one / (one - spread));
        let stereo = clamp(place * F4::splat(patch.value(MAIN, main::UNISON_STEREO)), -1.0, 1.0);
        let legacy = patch.is_on(MAIN, main::LEGACY);
        let mut outputs = [[zero; BLOCK]; OPS];
        let mut left = [zero; BLOCK];
        let mut right = [zero; BLOCK];
        for op in 0..OPS {
            if !patch.used[op] {continue}
            let (before, rest) = outputs.split_at_mut(op);
            let target = &mut rest[0];
            let moves = self.moves(op, before, patch, fresh);
            let feedback = self.feedback(op, patch, fresh);
            self.source(op, patch, pitch, unison, fresh);
            let node = SOURCES + op;
            let sound = Sound {
                waves,
                wave: waves::table(patch.choice(node, source::WAVEFORM), legacy),
                mode: patch.choice(node, source::MODE),
                map: patch.choice(node, source::MAP_SHAPE),
                map_phase: patch.value(node, source::MAP_PHASE),
                window: patch.choice(node, source::WINDOW),
                legacy,
                depth: [2.0, 4.0, 10.0][patch.choice(node, source::SWEEP_DEPTH).min(2)],
                noise_mode: patch.choice(node, source::NOISE_MODE),
                noise: Kind {color: patch.choice(node, source::NOISE_TYPE), chip: patch.choice(node, source::LFSR_MODE)},
                tables
            };
            self.ops[op].render(&sound, &moves, if feedback {Some(&self.feedbacks[op])} else {None}, target);
            if patch.nodes[MIXERS + op].on {
                let blocks = moves.flags & RING != 0 && !legacy || waves::has_offset(sound.wave);
                self.mix(op, patch, target, blocks, stereo, fresh, [&mut left, &mut right]);
                if peaks.wanted {
                    let mix = &self.mixes[op];
                    let gain = (mix.left.to.abs() + mix.right.to.abs()) * (self.gains[0] + self.gains[1]) * F4::splat(0.25);
                    let loudest = target.iter().fold(zero, |sum, value| sum.max(value.abs())) * gain.abs();
                    peaks.ops[op] += loudest.sum();
                }
            }
        }
        if legacy {self.sum_as_before(&left, &right, bus)} else {self.sum(moved, &left, &right, bus)}
        self.inputs.fresh = 0;
        self.inputs.changed = false;
        let over = self.nodes[MAIN].env.done() & self.active;
        each_lane(over, |lane| self.free(lane));
    }

    fn knob(&mut self, index: usize, patch: &Patch) {
        let setup = &patch.nodes[MACROS + index];
        if !setup.on {return}
        let Some(sums) = self.advance(MACROS + index, patch) else {return};
        let own = |key: usize| F4::splat(patch.value(MACROS + index, key));
        let node = &self.nodes[MACROS + index];
        let (env, lfo) = (node.env.value, node.lfo.value);
        let lfo = if setup.lfo.enveloped {lfo * env} else {lfo};
        let amount = clamp(own(knob::LEVEL) + sums[0], -1.0, 1.0);
        let base = if setup.scales {amount * env * sums[1]} else {amount + own(knob::ENV_DEPTH) * env * sums[1]};
        let value = blend(patch.choice(MACROS + index, knob::LFO_MODE), base, own(knob::LFO_DEPTH), lfo);
        self.inputs.values[node::MACRO_OUTPUT + index] = clamp(value, -1.0, 1.0);
        self.inputs.moving |= 1 << (node::MACRO_OUTPUT + index);
    }

    fn tuning(&mut self, patch: &Patch) {
        for index in [TUNE, PAN_MOD] {
            let setup = &patch.nodes[index];
            let target = if index == TUNE {&mut self.tuned} else {&mut self.pan};
            if !setup.on {
                *target = F4::splat(0.0);
                continue;
            }
            let Some([direct, coarse, env_depth, lfo_depth, env_part, lfo_part, _]) = self.advance(index, patch) else {continue};
            let own = |key: usize| F4::splat(patch.value(index, key));
            let node = &self.nodes[index];
            let env = node.env.value * env_part;
            let lfo = node.lfo.value * lfo_part * if setup.lfo.enveloped {node.env.value} else {F4::splat(1.0)};
            let sum = |direct: F4, to_env: usize, to_lfo: usize| direct + env * (own(to_env) + env_depth) + lfo * (own(to_lfo) + lfo_depth);
            // the same keys for both
            let level = sum(direct, tune::ENV_DEPTH, tune::LFO_DEPTH);
            if index == TUNE {
                self.tuned = level * F4::splat(2.0) + sum(coarse, tune::ENV_TO_COARSE, tune::LFO_TO_COARSE) * F4::splat(24.0);
            } else {
                self.pan = level;
            }
        }
    }

    /// The voices' levels, whether they move.
    fn output(&mut self, patch: &Patch, fresh: u8) -> bool {
        let setup = &patch.nodes[MAIN];
        let sums = self.advance(MAIN, patch);
        let panned = patch.nodes[PAN_MOD].on;
        let speaks = self.inputs.moving >> node::VELOCITY & 1 == 1;
        if sums.is_none() && !panned && !speaks && self.fading == 0 {
            self.main.iter_mut().for_each(Ramp::hold);
            return false;
        }
        let one = F4::splat(1.0);
        if let Some(sums) = sums {self.sums = sums}
        let [amp, pan, env_part, lfo_part, ..] = self.sums;
        let own = |key: usize| F4::splat(patch.value(MAIN, key));
        let depth = own(main::LFO_DEPTH) * lfo_part;
        let level = clamp(own(main::LEVEL) + amp, 0.0, 1.0);
        let touch = one - own(main::VELOCITY) * (one - self.inputs.values[node::VELOCITY]);
        let level = clamp(touch * level * level * level, 0.0, 1.0) * F4::splat(VOICE_LEVEL);
        let pan = pan_law(clamp(own(main::PAN) + pan + self.pan, -1.0, 1.0));
        let mut fade = one;
        each_lane(self.fading, |lane| {
            self.fades[lane] = self.fades[lane].saturating_sub(1);
            fade = fade.with(lane, self.fades[lane] as f32 / FADE_BLOCKS as f32);
            if self.fades[lane] == 0 {self.nodes[MAIN].stop(lane)}
        });
        let node = &self.nodes[MAIN];
        let at = |env: F4, lfo: F4| (env * env_part + depth * if setup.lfo.enveloped {lfo * env} else {lfo}) * level * fade;
        let now = at(node.env.value, node.lfo.value);
        let first = at(node.env.before, node.lfo.before);
        self.gains = pan.map(|side| side * now);
        go(&mut self.main[0], pan[0] * now, fresh, || pan[0] * first);
        go(&mut self.main[1], pan[1] * now, fresh, || pan[1] * first);
        true
    }

    /// The frequency of the keys.
    fn pitch(&mut self, patch: &Patch) -> F4 {
        let shift = patch.value(MAIN, main::FINE) + patch.value(TUNE, tune::COARSE) - 69.0;
        let semitones = self.key + self.glide + self.tuned + F4::splat(shift);
        let arrives = self.glide_step.abs().reaches(self.glide.abs());
        self.glide = arrives.select(F4::splat(0.0), self.glide - self.glide_step);
        exp2(semitones * F4::splat(1.0 / 12.0)) * F4::splat(440.0)
    }

    /// What the operators before this one do to it.
    fn moves(&mut self, op: usize, before: &[Signal], patch: &Patch, fresh: u8) -> Moves {
        let one = F4::splat(1.0);
        let mut moves = Moves {phase: [F4::splat(0.0); BLOCK], pitch: [F4::splat(0.0); BLOCK], ring: [one; BLOCK], flags: 0};
        let mut wide = false;
        for (from, signal) in before.iter().enumerate() {
            let place = matrix_index(from, op);
            let index = MATRIX + place;
            let setup = &patch.nodes[index];
            if !setup.on {continue}
            let mode = patch.choice(index, matrix::MODE);
            let driven = patch.is_on(index, matrix::OVERDRIVE);
            let factor = F4::splat(match mode {
                // half of what a cycle has for each way
                0 => CYCLE * if driven {20.0} else {2.0},
                crate::patch::RING => 1.0,
                LINEAR_FM => if driven {10.0} else {1.0},
                _ => if driven {3.0} else {1.0}
            });
            if let Some(sums) = self.advance(index, patch) {
                let own = |key: usize| F4::splat(patch.value(index, key));
                let (depth, env_depth) = (own(matrix::DEPTH), own(matrix::ENV_TO_DEPTH) * sums[1]);
                let lfo_depth = own(matrix::LFO_TO_DEPTH) * sums[2];
                let way = patch.choice(index, matrix::LFO_MODE);
                level(&mut self.depths[place], &self.nodes[index], setup, fresh, |env, lfo| {
                    let base = if setup.scales {sums[0] + depth * sums[1] * env} else {sums[0] + depth + env_depth * env};
                    blend(way, base, lfo_depth, lfo) * factor
                });
            } else {
                self.depths[place].hold();
            }
            let depths = self.depths[place].values();
            match mode {
                0 => {
                    moves.flags |= PHASE;
                    wide |= driven;
                    for ((target, depth), value) in moves.phase.iter_mut().zip(depths).zip(signal) {*target = *target + depth * *value}
                }
                crate::patch::RING => {
                    moves.flags |= RING;
                    let scale = patch.choice(index, matrix::RING_SCALE);
                    for ((target, depth), value) in moves.ring.iter_mut().zip(depths).zip(signal) {
                        let value = match scale {0 => *value, 1 => value.abs(), _ => (*value + one) * F4::splat(0.5)};
                        *target = *target + depth * (value - one);
                    }
                }
                LINEAR_FM => {
                    moves.flags |= PITCH;
                    for ((target, depth), value) in moves.pitch.iter_mut().zip(depths).zip(signal) {*target = *target + depth * *value}
                }
                _ => {
                    moves.flags |= PITCH;
                    for ((target, depth), value) in moves.pitch.iter_mut().zip(depths).zip(signal) {*target = *target + exp2(depth * *value) - one}
                }
            }
        }
        if wide {
            // whole cycles do nothing but overflow
            for value in &mut moves.phase {
                let turns = *value * F4::splat(1.0 / CYCLE);
                *value = (turns - turns.floor()) * F4::splat(CYCLE);
            }
        }
        moves
    }

    fn feedback(&mut self, op: usize, patch: &Patch, fresh: u8) -> bool {
        let index = FEEDBACKS + op;
        let setup = &patch.nodes[index];
        if !setup.on {return false}
        let factor = F4::splat(CYCLE * 0.25 * if patch.is_on(index, feedback::OVERDRIVE) {10.0} else {1.0});
        if let Some(sums) = self.advance(index, patch) {
            let own = |key: usize| F4::splat(patch.value(index, key));
            let (base, env_depth) = (own(feedback::LEVEL), own(feedback::ENV_TO_LEVEL) * sums[1]);
            let lfo_depth = own(feedback::LFO_TO_LEVEL) * sums[2];
            let way = patch.choice(index, feedback::LFO_MODE);
            level(&mut self.feedbacks[op], &self.nodes[index], setup, fresh, |env, lfo| {
                let base = if setup.scales {sums[0] + base * sums[1] * env} else {sums[0] + base + env_depth * env};
                blend(way, base, lfo_depth, lfo) * factor
            });
        } else {
            self.feedbacks[op].hold();
        }
        let Ramp {from, to} = self.feedbacks[op];
        (from.abs() + to.abs()).above(F4::splat(0.0)).any()
    }

    fn source(&mut self, op: usize, patch: &Patch, pitch: F4, unison: F4, fresh: u8) {
        let index = SOURCES + op;
        let setup = &patch.nodes[index];
        let own = |key: usize| patch.value(index, key);
        let sums = self.advance(index, patch);
        let node = &self.nodes[index];
        let operator = &mut self.ops[op];
        let mode = patch.choice(index, source::MODE);
        let env = node.env.value;
        let lfo = if setup.lfo.enveloped {node.lfo.before * env} else {node.lfo.before};
        if let Some(sums) = sums {
            let to_env = F4::splat(own(source::ENV_TO_RATIO) + own(source::ENV_TO_FINE)) * sums[5];
            let to_lfo = F4::splat(own(source::LFO_TO_RATIO) + own(source::LFO_TO_FINE)) * sums[6];
            let direct = sums[0] * F4::splat(2.0) + sums[1] * F4::splat(1.0 / 6.0);
            operator.ratio = exp2(F4::splat(own(source::RATIO)) + to_env * env + to_lfo * lfo + direct);
            if mode != 0 {
                let target = F4::splat(own(source::M)) + sums[3] + F4::splat(own(source::ENV_TO_M)) * env + F4::splat(own(source::LFO_TO_M)) * lfo;
                operator.m_target = target;
                operator.n_target = F4::splat(own(source::N)) + sums[4] + F4::splat(own(source::ENV_TO_N)) * env + F4::splat(own(source::LFO_TO_N)) * lfo;
            }
        }
        if mode != 0 {
            let follow = F4::splat(lag(0.01, patch.clock.rate));
            let to = operator.m.to + (operator.m_target - operator.m.to) * follow;
            let target = operator.m_target;
            go(&mut operator.m, mask(fresh).select(target, to), fresh, || target);
            if mode == NOISE {
                let n = operator.n + (operator.n_target - operator.n) * follow;
                operator.n = mask(fresh).select(operator.n_target, n);
            }
        }
        let unison = if patch.choice(index, source::UNISON) & 1 == 1 {unison} else {F4::splat(1.0)};
        operator.hertz = if patch.is_on(index, source::KEYTRACK) {
            pitch * F4::splat(libm::exp2f(patch.value(MAIN, main::OCTAVE) + own(source::OCTAVE)))
        } else {
            F4::splat(own(if patch.is_on(index, source::LOW_FREQUENCY) {source::FREQUENCY_LOW} else {source::FREQUENCY}))
        };
        let scale = F4::splat(CYCLE / patch.sample_rate);
        operator.offset = F4::splat(own(source::OFFSET)) * scale;
        let speed = operator.hertz * operator.ratio * unison * scale;
        go(&mut operator.speed, speed, fresh, || speed);
    }

    #[allow(clippy::too_many_arguments)]
    fn mix(&mut self, op: usize, patch: &Patch, signal: &Signal, blocks: bool, stereo: F4, fresh: u8, [left, right]: [&mut Signal; 2]) {
        let index = MIXERS + op;
        let setup = &patch.nodes[index];
        let zero = F4::splat(0.0);
        if let Some(sums) = self.advance(index, patch) {
            let own = |key: usize| F4::splat(patch.value(index, key));
            let node = &self.nodes[index];
            let [amp, pan, env_part, lfo_part, lfo_pan_part, ..] = sums;
            let amount = clamp(own(mixer::LEVEL) + amp, 0.0, 1.0) * env_part;
            let (env_depth, lfo_depth) = (own(mixer::ENV_TO_LEVEL), own(mixer::LFO_TO_LEVEL) * lfo_part);
            let way = patch.choice(index, mixer::LFO_MODE);
            let silent = patch.muted[op];
            let at = |env: F4, lfo: F4| {
                let lfo = if setup.lfo.enveloped {lfo * env} else {lfo};
                let base = if setup.scales {amount * env} else {amount + env_depth * env};
                if silent {zero} else {blend(way, base, lfo_depth, lfo)}
            };
            let lfo = if setup.lfo.enveloped {node.lfo.value * node.env.value} else {node.lfo.value};
            let spread = if patch.choice(SOURCES + op, source::UNISON) & 2 == 2 {stereo} else {zero};
            let sides = pan_law(clamp(own(mixer::PAN) + lfo_pan_part * own(mixer::LFO_TO_PAN) * lfo + spread + pan, -1.0, 1.0));
            // some of a note's voices may only move other operators
            let out = match patch.choice(SOURCES + op, source::UNISON_TO_MAIN) {
                0 => U4::splat(u32::MAX),
                1 => self.centers.or(U4::splat(u32::MAX).without(self.has_center)),
                2 => U4::splat(u32::MAX).without(self.centers),
                _ => U4::splat(0)
            };
            let (now, first) = (out.keep(at(node.env.value, node.lfo.value)), out.keep(at(node.env.before, node.lfo.before)));
            let mix = &mut self.mixes[op];
            go(&mut mix.left, sides[0] * now, fresh, || sides[0] * first);
            go(&mut mix.right, sides[1] * now, fresh, || sides[1] * first);
        } else {
            self.mixes[op].left.hold();
            self.mixes[op].right.hold();
        }
        let mix = &mut self.mixes[op];
        let (mut gain_left, mut gain_right) = (mix.left.from, mix.right.from);
        let (step_left, step_right) = (mix.left.step(), mix.right.step());
        for index in 0..BLOCK {
            let mut value = signal[index];
            if blocks {
                let next = value - mix.input + mix.output * F4::splat(BLOCKER);
                (mix.input, mix.output) = (value, next);
                value = next;
            }
            left[index] = left[index] + value * gain_left;
            right[index] = right[index] + value * gain_right;
            gain_left = gain_left + step_left;
            gain_right = gain_right + step_right;
        }
    }

    /// Version 1.2 did not clear a voice's output between two blocks: each has the one before in it.
    fn sum_as_before(&mut self, left: &Signal, right: &Signal, bus: &mut Bus) {
        let sides = [(left, &mut bus.left), (right, &mut bus.right)];
        for ((ramp, last), (signal, target)) in self.main.iter().zip(&mut self.last).zip(sides) {
            for (((target, gain), value), last) in target.iter_mut().zip(ramp.values()).zip(signal).zip(last) {
                *last = gain * (*value + *last);
                *target = *target + *last;
            }
        }
    }

    fn sum(&self, moves: bool, left: &Signal, right: &Signal, bus: &mut Bus) {
        let sides = [(&self.main[0], left, &mut bus.left), (&self.main[1], right, &mut bus.right)];
        for (ramp, signal, target) in sides {
            if moves {
                for ((target, gain), value) in target.iter_mut().zip(ramp.values()).zip(signal) {*target = *target + gain * *value}
            } else {
                for (target, value) in target.iter_mut().zip(signal) {*target = *target + ramp.to * *value}
            }
        }
    }
}

fn on_bits(patch: &Patch) -> u64 {patch.nodes.iter().enumerate().fold(0, |bits, (index, setup)| bits | (setup.on as u64) << index)}

fn lane_mask(values: U4, lane: usize, set: bool) -> U4 {
    let mut values = values.array();
    values[lane] = if set {u32::MAX} else {0};
    U4::from(values)
}
