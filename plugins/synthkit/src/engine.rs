//! Notes to voices, knobs with their macros, the clocks all voices share, and the change from one patch to the next.
use abi::Table;
use crate::patch::{value_of, Patch, MODULES, NONE, OUTPUTS};
use crate::spec::*;
use crate::voice::{Lane, Quad, Shared, CHUNK, LANES};

pub const POLYPHONY: usize = 16;
/// Four more, so a voice that is taken away can fade out beside the new one.
const QUADS: usize = POLYPHONY / LANES + 1;
const SLOTS: usize = QUADS * LANES;
pub const MACROS: usize = 8;
const HELD: usize = 32;
/// Points of the picture of a module's sound: two periods of the note.
pub const WAVE: usize = 64;
/// Seconds a change of the wiring takes to fade out, and in again.
const FADE: f32 = 0.004;
/// Synced rates in quarter notes, 0 is Hertz.
const QUARTERS: [f32; 17] = [0.0, 32.0, 16.0, 8.0, 4.0, 3.0, 2.0, 4.0 / 3.0, 1.5, 1.0, 2.0 / 3.0, 0.75, 0.5, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125];

#[derive(Clone, Copy)]
struct Note {id: u32, pitch: f32}

pub struct Engine {
    sample_rate: f32,
    pub patch: Patch,
    /// The patch the boxes describe, it takes over when the old one has faded out.
    next: Patch,
    changing: bool,
    gain: f32,
    pub macros: [f32; MACROS],
    aims: [[f32; KNOBS]; MODULES],
    units: [[f32; KNOBS]; MODULES],
    knobs: [[f32; KNOBS]; MODULES],
    settled: bool,
    phases: [f32; MODULES],
    steps: [f32; MODULES],
    pub limit: usize,
    age: u32,
    newest: usize,
    quads: [Quad; QUADS],
    held: [Note; HELD],
    held_count: usize,
    // what a chunk still holds when a block ends inside it
    rest: [[f32; CHUNK]; 2],
    read: usize,
    /// Whether the editor looks at the signals.
    pub shown: bool,
    waves: [[f32; WAVE]; MODULES],
    turn: f32
}

impl Engine {
    pub fn init(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.patch = Patch::EMPTY;
        self.next = Patch::EMPTY;
        self.changing = false;
        self.gain = 1.0;
        self.macros = [0.0; MACROS];
        self.limit = 8;
        self.age = 0;
        self.held = [Note {id: 0, pitch: 0.0}; HELD];
        self.phases = [0.0; MODULES];
        self.steps = [0.0; MODULES];
        self.waves = [[0.0; WAVE]; MODULES];
        self.turn = 0.0;
        self.shown = false;
        self.aim();
        self.silence();
    }

    pub fn silence(&mut self) {
        for quad in &mut self.quads {quad.silence()}
        self.newest = 0;
        self.held_count = 0;
        self.rest = [[0.0; CHUNK]; 2];
        self.read = CHUNK;
        if self.changing {self.take_over()}
        self.gain = 1.0;
    }

    /// The boxes changed: a knob at once, another way to Out after a short fade.
    pub fn rewire(&mut self, modules: &Table, cables: &Table, links: &Table) {
        self.next.read(modules, cables, links);
        self.changing = true;
        if self.next.sounds_as(&self.patch) || self.active() == 0 {self.take_over()}
    }

    fn take_over(&mut self) {
        let before = (self.patch.boxes, self.patch.kinds);
        self.patch.clone_from(&self.next);
        self.changing = false;
        self.aim();
        for module in 0..MODULES {
            let kind = self.patch.kinds[module];
            if before.0[module] == self.patch.boxes[module] && before.1[module] == kind {continue}
            for quad in &mut self.quads {quad.clear(module, kind)}
            self.phases[module] = 0.0;
            self.waves[module] = [0.0; WAVE];
            // a module that is new starts with its values, only a turned knob glides
            self.jump(module);
        }
    }

    pub fn set_macro(&mut self, index: usize, value: f32) {
        if self.macros[index] == value {return}
        self.macros[index] = value;
        self.aim();
    }

    fn aim(&mut self) {
        self.aims = self.patch.knobs;
        for link in &self.patch.links[..self.patch.link_count] {
            self.aims[link.module as usize][link.knob as usize] += self.macros[link.macro_index as usize] * link.amount;
        }
        for module in 0..MODULES {
            let kind = self.patch.kinds[module];
            if kind == NONE {continue}
            for (knob, aim) in self.aims[module].iter_mut().enumerate() {
                if SPEC[kind as usize][knob].scale == Scale::Choice {*aim = self.patch.knobs[module][knob]} else {*aim = aim.clamp(0.0, 1.0)}
            }
        }
        self.settled = false;
    }

    fn jump(&mut self, module: usize) {
        let kind = self.patch.kinds[module];
        if kind == NONE {return}
        self.units[module] = self.aims[module];
        for knob in 0..KNOBS {self.knobs[module][knob] = value_of(kind as usize, knob, self.units[module][knob])}
    }

    fn smooth(&mut self) {
        if self.settled {return}
        let speed = (CHUNK as f32 / (0.005 * self.sample_rate)).min(1.0);
        self.settled = true;
        for module in 0..MODULES {
            let kind = self.patch.kinds[module];
            if kind == NONE {continue}
            for knob in 0..KNOBS {
                let (aim, unit) = (self.aims[module][knob], self.units[module][knob]);
                if aim == unit {continue}
                let next = if matches!(SPEC[kind as usize][knob].scale, Scale::Choice | Scale::Whole) || (aim - unit).abs() < 1.0e-5 {aim} else {
                    self.settled = false;
                    unit + (aim - unit) * speed
                };
                self.units[module][knob] = next;
                self.knobs[module][knob] = value_of(kind as usize, knob, next);
            }
        }
    }

    fn lane(&mut self, slot: usize) -> &mut Lane {&mut self.quads[slot / LANES].lanes[slot % LANES]}

    fn is(&self, kind: usize, module: usize) -> bool {self.patch.kinds[module] == kind as u8}

    pub fn note_on(&mut self, id: u32, pitch: f32, velocity: f32) {
        let tied = self.held_count > 0;
        if self.held_count == HELD {
            self.held.copy_within(1.., 0);
            self.held_count -= 1;
        }
        self.held[self.held_count] = Note {id, pitch};
        self.held_count += 1;
        self.age = self.age.wrapping_add(1);
        let (age, newest) = (self.age, self.newest);
        if self.limit == 1 {
            let legato = (0..MODULES).any(|module| self.is(KEYS, module) && self.patch.knobs[module][0] > 0.5);
            let lane = self.lane(newest);
            if lane.active && lane.held && !lane.stopping {
                (lane.id, lane.pitch) = (id, pitch);
                if !legato {(lane.velocity, lane.restart) = (velocity, true)}
                return;
            }
        }
        let since = |lane: &Lane| age.wrapping_sub(lane.age);
        // one more than allowed: the oldest released voice goes, else the oldest
        let playing = self.quads.iter().flat_map(|quad| &quad.lanes).filter(|lane| lane.active && !lane.stopping).count();
        if playing >= self.limit {
            if let Some(lane) = self.quads.iter_mut().flat_map(|quad| &mut quad.lanes).filter(|lane| lane.active && !lane.stopping)
                .max_by_key(|lane| (!lane.held, since(lane))) {
                (lane.stopping, lane.held) = (true, false);
            }
        }
        // a free one beside others that sound, so few groups of four run
        let rank = |slot: usize| {
            let quad = &self.quads[slot / LANES];
            let lane = &quad.lanes[slot % LANES];
            (!lane.active, quad.active(), lane.stopping, if lane.active {since(lane)} else {0})
        };
        let slot = (0..SLOTS).max_by_key(|&slot| rank(slot)).unwrap_or(0);
        let glides: [f32; MODULES] = core::array::from_fn(|module| self.quads[newest / LANES].memory[module][0].array()[newest % LANES]);
        let (quad, lane) = (&mut self.quads[slot / LANES], slot % LANES);
        quad.start(lane, &self.patch, id, age, pitch, velocity);
        if age > 1 {
            for module in (0..MODULES).filter(|&module| self.patch.kinds[module] == GLIDE as u8) {
                // from where the newest voice was, one that is set to Tied only while another key is down
                if self.patch.knobs[module][1] > 0.5 && !tied {continue}
                quad.memory[module][0] = quad.memory[module][0].with(lane, glides[module]);
                quad.memory[module][1] = quad.memory[module][1].with(lane, 0.0);
            }
        }
        self.newest = slot;
    }

    pub fn note_off(&mut self, id: u32) {
        if let Some(at) = self.held[..self.held_count].iter().position(|note| note.id == id) {
            self.held.copy_within(at + 1..self.held_count, at);
            self.held_count -= 1;
        }
        let Some(slot) = (0..SLOTS).find(|&slot| {
            let lane = &self.quads[slot / LANES].lanes[slot % LANES];
            lane.active && lane.held && lane.id == id
        }) else {return};
        if self.limit == 1 && self.held_count > 0 {
            let note = self.held[self.held_count - 1];
            let lane = self.lane(slot);
            (lane.id, lane.pitch) = (note.id, note.pitch);
            return;
        }
        self.quads[slot / LANES].release(slot % LANES);
    }

    pub fn all_off(&mut self) {
        self.held_count = 0;
        for lane in self.quads.iter_mut().flat_map(|quad| &mut quad.lanes).filter(|lane| lane.active) {
            (lane.held, lane.stopping) = (false, true);
        }
    }

    pub fn active(&self) -> usize {self.quads.iter().flat_map(|quad| &quad.lanes).filter(|lane| lane.active).count()}

    /// For the editor, in the order of the modules' ids: the four outputs of each in the newest voice, and its picture.
    /// An LFO and an envelope have one output, the next two values tell where they are and whether the voice sounds.
    pub fn show(&self, values: &mut [f32], waves: &mut [f32]) {
        let (quad, lane) = (&self.quads[self.newest / LANES], self.newest % LANES);
        for (row, &module) in self.patch.rows[..self.patch.row_count].iter().enumerate() {
            for (output, signal) in quad.out[module as usize].iter().enumerate() {
                values[row * OUTPUTS + output] = signal[CHUNK - 1].array()[lane];
            }
            let memory = |at: usize| quad.memory[module as usize][at].array()[lane];
            let place = match self.patch.kinds[module as usize] as usize {
                LFO => Some(memory(0)),
                // 2 in the attack, 1 while the gate is open, 0 in the release
                ENVELOPE => Some(memory(1) + if memory(2) > 0.0 {1.0} else {0.0}),
                _ => None
            };
            if let Some(place) = place {
                values[row * OUTPUTS + 1] = place;
                values[row * OUTPUTS + 2] = if quad.lanes[lane].active {1.0} else {0.0};
            }
            waves[row * WAVE..][..WAVE].copy_from_slice(&self.waves[module as usize]);
        }
    }

    // every module draws two periods of the note over each other, so what is in tune stands still
    fn draw(&mut self) {
        let (quad, at) = (&self.quads[self.newest / LANES], self.newest % LANES);
        let lane = &quad.lanes[at];
        if !lane.active {
            for wave in &mut self.waves {for value in wave {*value *= 0.8}}
            return;
        }
        let hertz = abi::base_frequency() * libm::exp2f((lane.pitch - 69.0) * (1.0 / 12.0));
        let step = (hertz * 0.5 / self.sample_rate).min(0.5);
        for i in 0..CHUNK {
            let (from, turn) = ((self.turn * WAVE as f32) as usize, self.turn + step);
            self.turn = if turn >= 1.0 {turn - 1.0} else {turn};
            let to = (turn * WAVE as f32) as usize;
            if from == to {continue}
            for &module in &self.patch.rows[..self.patch.row_count] {
                let module = module as usize;
                let output = if self.patch.kinds[module] == OSCILLATOR as u8 {self.drawn(module)} else {0};
                let value = quad.out[module][output][i].array()[at];
                for point in from + 1..=to {self.waves[module][point % WAVE] = value}
            }
        }
    }

    // an oscillator shows the first of its outputs that is wired, else the saw
    fn drawn(&self, module: usize) -> usize {
        self.patch.cables[..self.patch.cable_count].iter().filter(|cable| cable.source as usize == module).map(|cable| cable.output as usize).min().unwrap_or(2)
    }

    // the knob of a clock's rate, its sync follows
    fn clock(&self, module: usize) -> Option<usize> {
        if self.is(LFO, module) {Some(1)} else if self.is(SAMPLE_HOLD, module) {Some(0)} else {None}
    }

    fn quarters(&self, module: usize, rate: usize) -> f32 {QUARTERS[(self.knobs[module][rate + 1] as usize).min(16)]}

    fn clocks(&mut self, bpm: f32) {
        for module in 0..MODULES {
            let Some(rate) = self.clock(module) else {continue};
            let quarters = self.quarters(module, rate);
            let hertz = if quarters > 0.0 {bpm / 60.0 / quarters} else {self.knobs[module][rate]};
            self.steps[module] = hertz / self.sample_rate;
        }
    }

    /// Synced clocks follow the song's position, in quarter notes, when it starts or jumps.
    pub fn locate(&mut self, position: f64) {
        for module in 0..MODULES {
            let Some(rate) = self.clock(module) else {continue};
            let quarters = self.quarters(module, rate);
            if quarters > 0.0 {
                let phase = position / quarters as f64;
                self.phases[module] = (phase - libm::floor(phase)) as f32;
            }
        }
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], bpm: f32, position: f64) {
        for (left, right) in left.iter_mut().zip(right) {
            if self.read == CHUNK {
                self.chunk(bpm, position);
                self.read = 0;
            }
            *left += self.rest[0][self.read];
            *right += self.rest[1][self.read];
            self.read += 1;
        }
    }

    fn chunk(&mut self, bpm: f32, position: f64) {
        self.rest = [[0.0; CHUNK]; 2];
        if self.changing && self.gain <= 0.0 {self.take_over()}
        self.smooth();
        self.clocks(bpm);
        let keyed = (0..MODULES).any(|module| self.is(QUANTIZE, module) && self.patch.knobs[module][0] > 0.5);
        let (root, scale) = if keyed {
            let harmony = abi::harmony_at(position);
            (harmony.root, harmony.bits)
        } else {(0, math::harmony::MAJOR_BITS)};
        let shared = Shared {
            patch: &self.patch, knobs: &self.knobs, sample_rate: self.sample_rate, base_frequency: abi::base_frequency(),
            root, scale, phases: &self.phases, steps: &self.steps, all: self.shown
        };
        let [left, right] = &mut self.rest;
        for quad in self.quads.iter_mut().filter(|quad| quad.active()) {quad.render(&shared, left, right)}
        if self.shown {self.draw()}
        for module in 0..MODULES {
            let phase = self.phases[module] + self.steps[module] * CHUNK as f32;
            self.phases[module] = phase - libm::floorf(phase);
        }
        let fade = if self.changing {-1.0} else {1.0} / (FADE * self.sample_rate);
        if self.gain < 1.0 || self.changing {
            for i in 0..CHUNK {
                self.gain = (self.gain + fade).clamp(0.0, 1.0);
                self.rest[0][i] *= self.gain;
                self.rest[1][i] *= self.gain;
            }
        }
    }
}
