//! A voice: two oscillators, eight detuned copies of the first, a sub, FM, ring modulation and sync, the filter, its saturation
//! and the amplitude.
use crate::envelope::{Envelope, Stage, Times};
use crate::filter::{kind_of, Filter, FilterTables, Saturation, DIODE, LADDER, STATE_VARIABLE};
use crate::params::*;
use crate::tables::*;
use crate::wave::{Copies, Wave, Waves, COPY_BITS, COPY_POINTS};
use core::f64::consts::PI;

/// The longest run of samples in one go.
pub const CHUNK: usize = 64;
/// The gain is computed at every 256th sample and moves in a line between.
const GRID: usize = 256;
const COPY_COUNT: usize = 8;
const LEVEL: f64 = 0.2;
const NOISE: f64 = 0.65039;
const NOISE_FM: f64 = 0.65;
const NOISE_SEED: u32 = 0x70A6E;
const PHASE_UNITS: f64 = 134217728.0;
const FM_STEP: f64 = 261.6255653 / 44100.0;
const SYNC_PHASE: f64 = 7e-5;
const DETUNE: [f64; COPY_COUNT] = [-7.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 7.0];
const COPY_START: [f64; COPY_COUNT] = [321.0, 172.0, 291.0, 202.0, 0.0, 69.0, 210.0, 126.0];
const WIDTH_MIN: f64 = 1.25 / 254.0;
const WIDTH_MAX: f64 = 1.0 - 1.375 / 254.0;
/// A glide and the modulation of the pitch move in steps of 1/128 octave.
const GLIDE_STEP: f64 = 12.0 / 128.0;
const GLIDE_AIM: f64 = 0.0135;
const GLIDE_EVERY: usize = 16;

const TO_OSC2: usize = 1;
const TO_BOTH: usize = 2;
const TO_FILTER: usize = 3;
const TO_AMP: usize = 4;
const TO_WIDTH: usize = 5;
const TO_FM: usize = 6;
pub const TO_PAN: usize = 7;

/// What moves the oscillators within a chunk: nothing, their pitch or width, or one the other.
const STILL: usize = 0;
const MOVING: usize = 1;
const CROSSED: usize = 2;

const SINE: i32 = 0;
const SAW: i32 = 1;
const PULSE: i32 = 2;

/// A knob on its way over a chunk.
#[derive(Clone, Copy)]
pub struct Ramp {
    pub start: f64,
    pub step: f64
}

impl Ramp {
    fn from(self, offset: usize) -> Self {Self {start: self.start + self.step * offset as f64, step: self.step}}
}

/// What all voices share.
pub struct Shared<'a> {
    pub sample_rate: f64,
    pub values: &'a Values,
    pub filter: &'a FilterTables,
    pub bend: f64,
    pub cutoff: Ramp,
    pub gain: f64,
    /// `None` for an LFO that moves nothing
    pub lfo: [Option<&'a [f64; CHUNK]>; 2],
    pub steps: [&'a [i32; CHUNK]; 2],
    /// The place of the chunk in the block of the host, and the length of that block.
    pub at: usize,
    pub end: usize
}

/// How a note starts.
#[derive(Clone, Copy)]
pub struct Start {
    pub key: i32,
    pub pitch: f64,
    pub velocity: i32,
    pub glide: bool,
    pub age: u64,
    /// The place in a stack of voices: semitones, side, which one, how far its phases are shifted.
    pub detune: f64,
    pub pan: f64,
    pub index: usize,
    pub shift: f64
}

/// The LFOs on one destination.
#[derive(Clone, Copy)]
struct Route<'a> {
    count: usize,
    values: [&'a [f64]; 2],
    steps: [&'a [i32]; 2],
    scale: [f64; 2]
}

impl Route<'_> {
    const NONE: Self = Self {count: 0, values: [&[]; 2], steps: [&[]; 2], scale: [0.0; 2]};
    #[inline(always)]
    fn is_on(&self) -> bool {self.count > 0}
    #[inline(always)]
    fn sum(&self, index: usize, of: impl Fn(f64) -> f64) -> f64 {
        let mut sum = 0.0;
        for route in 0..self.count {sum += self.scale[route] * of(self.values[route][index])}
        sum
    }
    #[inline(always)]
    fn signed(&self, index: usize) -> f64 {self.sum(index, |value| value)}
    #[inline(always)]
    fn unipolar(&self, index: usize) -> f64 {self.sum(index, |value| 0.5 * (value + 1.0))}
    #[inline(always)]
    fn steps(&self, index: usize) -> i32 {
        let mut sum = 0;
        for route in 0..self.count {sum += self.steps[route][index]}
        sum
    }
}

/// The destination of an LFO, 0 without one.
pub fn destination(values: &Values, lfo: usize) -> usize {
    let (on, depth, to) = [(LFO1_ON, LFO1_DEPTH, LFO1_DEST), (LFO2_ON, LFO2_DEPTH, LFO2_DEST)][lfo];
    if values[on] != 0 && values[depth] > 0 {values[to] as usize} else {0}
}

fn hertz(note: f64) -> f64 {440.0 * libm::exp2((note - 69.0) / 12.0)}
#[inline(always)]
fn phase_step(increment: f64) -> f64 {(increment * PHASE_UNITS) as i64 as f64 * (1.0 / PHASE_UNITS)}
#[inline(always)]
fn wrap(phase: f64) -> f64 {if (0.0..1.0).contains(&phase) {phase} else {phase - libm::floor(phase)}}
#[inline(always)]
fn wrap_next(phase: f64) -> f64 {if phase >= 1.0 {phase - 1.0} else {phase}}
/// Cycles as a fraction of 2⁶⁴, which wraps by itself.
fn fixed(cycles: f64) -> u64 {
    let part = wrap(cycles).min(1.0 - f64::EPSILON / 2.0);
    ((part * 9223372036854775808.0) as i64 as u64) << 1
}
#[inline(always)]
fn sine(phase: f64) -> f64 {
    let x = phase - 0.5;
    let a = x.abs();
    let r = 2.0 * PI * a.min(0.5 - a);
    let r2 = r * r;
    let s = ((((-1.0 / 39916800.0 * r2 + 1.0 / 362880.0) * r2 - 1.0 / 5040.0) * r2 + 1.0 / 120.0) * r2 - 1.0 / 6.0) * r2 + 1.0;
    libm::copysign(s * r, -x)
}
#[inline(always)]
fn oscillate(shape: i32, saw: Wave, triangle: Wave, phase: f64, width: f64) -> f64 {
    match shape {
        SINE => sine(phase),
        SAW => saw.read(phase),
        PULSE => 0.5 * (saw.read(phase) - saw.read(wrap_next(phase + width))),
        _ => triangle.read(phase)
    }
}
fn fm_index(knob: usize) -> f64 {if knob > 0 {FM_BETA[knob] as f64} else {0.0}}
fn width_points(width: f64) -> u32 {(width * COPY_POINTS as f64) as u32}
fn filter_times(values: &Values) -> Times {
    Times {attack: values[FILTER_ATTACK], decay: values[FILTER_DECAY], sustain: values[FILTER_SUSTAIN], release: values[FILTER_RELEASE]}
}
fn amp_times(values: &Values) -> Times {
    Times {attack: values[AMP_ATTACK], decay: values[AMP_DECAY], sustain: values[AMP_SUSTAIN], release: values[AMP_RELEASE]}
}
fn mod_times(values: &Values) -> Times {
    Times {attack: values[MOD_ENV_ATTACK], decay: values[MOD_ENV_DECAY], sustain: 0, release: 0}
}

/// The pitch as a factor, computed when the steps change.
struct PitchRatio {
    steps: i32,
    ratio: f64
}

impl PitchRatio {
    const ONE: Self = Self {steps: 0, ratio: 1.0};
    #[inline(always)]
    fn get(&mut self, steps: i32) -> f64 {
        if steps != self.steps {
            self.steps = steps;
            self.ratio = libm::exp2(9.375 * steps as f64 / 1200.0);
        }
        self.ratio
    }
}

/// The detuned copies of oscillator 1 and of the sub: they share their phases.
#[derive(Clone, Copy)]
struct Swarm<'a> {
    table: &'a [f32; COPY_POINTS],
    pulse: bool,
    sub: Option<(&'a [f32; COPY_POINTS], bool)>,
    shift: u32
}

impl Swarm<'_> {
    #[inline(always)]
    fn sum(table: &[f32; COPY_POINTS], indices: &[u32; COPY_COUNT], offset: u32) -> f32 {
        let v: [f32; COPY_COUNT] = core::array::from_fn(|copy| table[(indices[copy].wrapping_add(offset)) as usize & (COPY_POINTS - 1)]);
        ((v[0] + v[1]) + (v[2] + v[3])) + ((v[4] + v[5]) + (v[6] + v[7]))
    }

    /// The copies of oscillator 1 and those of the sub.
    #[inline(always)]
    fn read(&self, phases: &[u64; COPY_COUNT], width: u32) -> (f64, f64) {
        let indices = phases.map(|phase| ((phase << self.shift) >> (64 - COPY_BITS)) as u32);
        let own = Self::sum(self.table, &indices, 0);
        let own = if self.pulse {0.5 * (own - Self::sum(self.table, &indices, width))} else {own};
        let Some((table, square)) = self.sub else {return (own as f64, 0.0)};
        let indices = phases.map(|phase| (phase >> (64 - COPY_BITS)) as u32);
        let sub = Self::sum(table, &indices, 0);
        let sub = if square {0.5 * (sub - Self::sum(table, &indices, COPY_POINTS as u32 / 2))} else {sub};
        (own as f64, sub as f64)
    }
}

/// How far the copies go per sample, kept while oscillator 1 keeps its step.
struct CopySteps {
    increment: f64,
    step: f64,
    steps: [u64; COPY_COUNT]
}

impl CopySteps {
    #[inline(always)]
    fn update(&mut self, increment: f64, step: f64, ratios: &[f64; COPY_COUNT], half: f64) {
        if step == self.step && increment == self.increment {return}
        self.step = step;
        self.increment = increment;
        let deviation = step - increment;
        for (target, ratio) in self.steps.iter_mut().zip(ratios) {
            let cycles = (increment * ratio + deviation) * half;
            *target = if step.abs() < 0.9 {((cycles * 9223372036854775808.0) as i64 as u64) << 1} else {fixed(cycles)};
        }
    }
}

#[inline(always)]
fn advance(phases: &mut [u64; COPY_COUNT], steps: &[u64; COPY_COUNT]) {
    for (phase, step) in phases.iter_mut().zip(steps) {*phase = phase.wrapping_add(*step)}
}

pub struct Voice {
    amp: Envelope,
    filter_envelope: Envelope,
    mod_envelope: Envelope,
    filter: Filter,
    pub key: i32,
    velocity: i32,
    pitch: f64,
    detune: f64,
    pan: f64,
    shift: f64,
    index: usize,
    /// Where the pitch is on its way.
    glide: f64,
    glide_aim: f64,
    glide_tick: usize,
    pub age: u64,
    pub gate: bool,
    phase1: f64,
    phase2: f64,
    phase_sub: f64,
    /// Those of the sub: with a sub one octave down they run at half the speed.
    copies: [u64; COPY_COUNT],
    halved: bool,
    ratios_of: i32,
    ratios: [f64; COPY_COUNT],
    noise: u32,
    /// The envelope is done, the voice waits for the end of the block.
    tail: bool,
    gain: f64,
    gain_step: f64,
    gain_left: i32,
    gain_since: usize,
    gain_stage: Stage,
    /// The cutoff as it was heard last, for the editor.
    pub cutoff: f64
}

impl Voice {
    /// Every voice starts with phases of its own and never sets them back while the phase knob is at 0.
    pub fn new(slot: usize) -> Self {
        Self {
            amp: Envelope::new(true), filter_envelope: Envelope::new(false), mod_envelope: Envelope::new(false), filter: Filter::new(),
            key: 0, velocity: 0, pitch: 0.0, detune: 0.0, pan: 0.0, shift: 0.0, index: 0, glide: 0.0, glide_aim: 0.0,
            glide_tick: GLIDE_EVERY, age: 0, gate: false, phase1: SLOT_OSC1_PHASE[slot] as f64, phase2: SLOT_OSC2_PHASE[slot] as f64,
            phase_sub: 0.0,
            copies: core::array::from_fn(|copy| fixed((SLOT_COPY_PHASE[slot * COPY_COUNT + copy] as f64).min(1.0 - f64::EPSILON / 2.0))),
            halved: false, ratios_of: -1, ratios: [1.0; COPY_COUNT], noise: NOISE_SEED, tail: false, gain: 0.0, gain_step: 0.0,
            gain_left: 0, gain_since: 0, gain_stage: Stage::Idle, cutoff: 0.0
        }
    }

    #[inline(always)]
    pub fn active(&self) -> bool {self.amp.active() || self.tail}
    pub fn sounding(&self) -> bool {self.active() && self.gate}

    pub fn start(&mut self, start: &Start, values: &Values, sample_rate: f64) {
        self.detune = start.detune;
        self.pan = start.pan;
        self.set_note(start.key, start.pitch, start.glide);
        self.velocity = start.velocity;
        self.age = start.age;
        self.gate = true;
        let stolen = self.amp.active();
        self.amp.configure(sample_rate, amp_times(values));
        self.amp.trigger();
        self.gain_since = 0;
        self.gain_left = 0;
        self.filter_envelope.configure(sample_rate, filter_times(values));
        self.filter_envelope.trigger();
        self.mod_envelope.configure(sample_rate, mod_times(values));
        self.mod_envelope.trigger();
        self.index = start.index % SLOT_OSC1_PHASE.len();
        self.shift = start.shift;
        self.start_phases(values, !stolen);
        self.tail = false;
        // a voice that still sounds keeps its filter, or it clicks
        if !stolen {self.filter.clear()}
    }

    pub fn start_phases(&mut self, values: &Values, relock: bool) {
        let mut copies: [u64; COPY_COUNT] = core::array::from_fn(|copy| self.copy_phase(copy));
        let mut past = [false; COPY_COUNT];
        let fixed_phase = values[OSC_PHASE] > 0;
        if fixed_phase {
            let turn = (values[OSC_PHASE] - 1) as f64 / 126.0;
            self.phase1 = wrap(SLOT_OSC1_PHASE[self.index] as f64 * self.shift);
            self.phase2 = wrap(0.5 * turn + SLOT_OSC2_PHASE[self.index] as f64 * self.shift);
            for copy in 0..COPY_COUNT {
                let cycles = COPY_START[copy] / 360.0 * turn + SLOT_COPY_PHASE[self.index * COPY_COUNT + copy] as f64 * self.shift;
                copies[copy] = fixed(cycles);
                past[copy] = cycles >= 1.0;
            }
        }
        if relock || fixed_phase {
            let half = values[SUB_OCTAVE] != 0;
            self.phase_sub = self.phase1 * if half {0.5} else {1.0};
            self.set_copies(&copies, half);
            if half {
                for (copy, past) in self.copies.iter_mut().zip(past) {if past {*copy = copy.wrapping_add(1 << 63)}}
            }
        }
    }

    /// Another key on a voice that sounds.
    pub fn change_note(&mut self, key: i32, pitch: f64, velocity: Option<i32>, retrigger: bool, glide: bool) {
        self.set_note(key, pitch, glide);
        self.gate = true;
        if retrigger {
            if let Some(velocity) = velocity {self.velocity = velocity}
            self.amp.trigger();
            self.filter_envelope.trigger();
            self.mod_envelope.trigger();
        }
    }

    pub fn release(&mut self) {
        self.gate = false;
        self.amp.release();
        self.filter_envelope.release();
    }
    pub fn choke(&mut self, sample_rate: f64) {
        self.release();
        self.amp.choke(sample_rate);
    }
    pub fn kill(&mut self) {
        self.gate = false;
        self.amp.reset();
        self.tail = false;
    }
    pub fn clear_filter(&mut self) {self.filter.clear()}

    fn set_note(&mut self, key: i32, pitch: f64, glide: bool) {
        self.key = key;
        self.pitch = pitch;
        if !glide {self.glide = pitch}
        self.glide_aim = GLIDE_AIM * (self.glide - pitch).abs();
        self.glide_tick = GLIDE_EVERY;
    }

    fn copy_phase(&self, copy: usize) -> u64 {if self.halved {self.copies[copy] << 1} else {self.copies[copy]}}
    fn set_copies(&mut self, copies: &[u64; COPY_COUNT], half: bool) {
        self.halved = half;
        self.copies = if half {copies.map(|phase| phase >> 1)} else {*copies};
    }

    /// The notes whose waves the next chunk reads.
    fn notes(&self, values: &Values, bend: f64) -> Notes {
        let tune = FINE_CENTS[values[OSC_FINE_TUNE] as usize] as f64 / 100.0;
        let gap = self.glide - self.pitch;
        let away = GLIDE_STEP * libm::ceil(gap.abs() / GLIDE_STEP - 1e-9);
        let played = self.pitch + if gap < 0.0 {-away} else {away};
        let first = played + values[OSC_KEY_SHIFT] as f64 + tune + self.detune;
        let second = if values[OSC2_KBD_TRACK] != 0 {first} else {57.0 + tune}
            + OSC2_PITCH_SEMIS[values[OSC2_PITCH] as usize] as f64 + FINE_CENTS[values[OSC2_FINE] as usize] as f64 / 100.0;
        let table = |note: f64| libm::round(note + bend) as i32;
        Notes {first, second, tables: [table(first), table(second), table(first) - if values[SUB_OCTAVE] != 0 {12} else {0}]}
    }

    /// Adds to the output, whose length is a chunk at most.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], waves: &mut Waves, shared: &Shared) {
        if !self.active() {return}
        if shared.values[PORTA_TIME] <= 0 {self.glide = self.pitch}
        let mut offset = 0;
        while offset < left.len() {
            let gliding = self.glide != self.pitch;
            let count = if gliding {(left.len() - offset).min(self.glide_tick)} else {left.len() - offset};
            let notes = self.notes(shared.values, shared.bend);
            for note in notes.tables {waves.ensure(note.clamp(0, 127) as usize)}
            let range = offset..offset + count;
            self.render_part(&mut left[range.clone()], &mut right[range], offset, waves, &notes, shared);
            offset += count;
            if gliding {
                self.glide_tick -= count;
                if self.glide_tick == 0 {
                    self.glide_tick = GLIDE_EVERY;
                    let rest = self.glide - self.pitch;
                    let tau = PORTA_TAU[shared.values[PORTA_TIME] as usize] as f64;
                    let a = libm::exp(-(GLIDE_EVERY as f64) / (tau * shared.sample_rate));
                    let next = (rest.abs() * a - self.glide_aim * (1.0 - a)).max(0.0);
                    self.glide = self.pitch + if rest < 0.0 {-next} else {next};
                }
            }
        }
    }

    fn render_part(&mut self, left: &mut [f32], right: &mut [f32], offset: usize, waves: &Waves, notes: &Notes, shared: &Shared) {
        let values = shared.values;
        let modulated = values[MOD_ENV_ON] != 0;
        let mut crossed = values[OSC2_RING] != 0 || values[OSC2_SYNC] != 0 || values[OSC1_FM] > 0 || (modulated && values[MOD_ENV_DEST] == 1);
        let mut moving = modulated;
        let mut routes = [Route::NONE; 8];
        for lfo in 0..2 {
            let Some(data) = shared.lfo[lfo] else {continue};
            let target = destination(values, lfo);
            let route = &mut routes[target];
            if target == 0 {continue}
            let range = offset..offset + left.len();
            let steps = &shared.steps[lfo][range.clone()];
            route.values[route.count] = &data[range];
            route.steps[route.count] = steps;
            route.scale[route.count] = values[[LFO1_DEPTH, LFO2_DEPTH][lfo]] as f64 / 127.0;
            route.count += 1;
            crossed |= target == TO_FM;
            moving |= target == TO_WIDTH || (target <= TO_BOTH && steps.iter().any(|&step| step != steps[0]));
        }
        let part = Part {waves, notes, shared, routes: &routes, offset};
        let motion = if crossed {CROSSED} else if moving {MOVING} else {STILL};
        macro_rules! dispatch {
            ($($motion:ident $detuned:literal $kind:ident),*) => {
                match (motion, values[OSC1_DETUNE] > 0, kind_of(values[FILTER_TYPE])) {
                    $(($motion, $detuned, $kind) => self.render_as::<$motion, $detuned, $kind>(left, right, &part),)*
                    _ => unreachable!()
                }
            }
        }
        dispatch!(
            STILL false STATE_VARIABLE, STILL false LADDER, STILL false DIODE, STILL true STATE_VARIABLE, STILL true LADDER, STILL true DIODE,
            MOVING false STATE_VARIABLE, MOVING false LADDER, MOVING false DIODE,
            MOVING true STATE_VARIABLE, MOVING true LADDER, MOVING true DIODE,
            CROSSED false STATE_VARIABLE, CROSSED false LADDER, CROSSED false DIODE,
            CROSSED true STATE_VARIABLE, CROSSED true LADDER, CROSSED true DIODE)
    }

    #[inline(never)]
    fn render_as<const MOTION: usize, const DETUNED: bool, const KIND: usize>(&mut self, left: &mut [f32], right: &mut [f32], part: &Part) {
        let Part {waves, notes, shared, routes, offset} = *part;
        let Shared {sample_rate, values, bend, gain, ..} = *shared;
        let frames = left.len().min(right.len()).min(CHUNK);
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        let at = shared.at + offset;

        // the oscillators
        let bend_steps = (bend * 100.0 / 9.375) as i32;
        let bend_ratio = libm::exp2(9.375 * bend_steps as f64 / 1200.0);
        let [table1, table2, table_sub] = notes.tables;
        let (silent1, silent2) = (table1 > 127, table2 > 127);
        let [table1, table2, table_sub] = [table1, table2, table_sub].map(|note| note.clamp(0, 127) as usize);
        let (saw1, triangle1) = (waves.saw(table1), waves.triangle(table1));
        let (saw2, triangle2) = (waves.saw(table2), waves.triangle(table2));
        let (saw_sub, triangle_sub) = (waves.saw(table_sub), waves.triangle(table_sub));
        let (increment1, increment2) = (hertz(notes.first) / sample_rate, hertz(notes.second) / sample_rate);
        let width = values[OSC_PULSE_WIDTH] as f64 / 254.0;
        let (shape1, shape2) = (values[OSC1_SHAPE], values[OSC2_SHAPE]);
        // sine, triangle, saw, square, counted like oscillator 1
        let shape_sub = [SINE, 3, SAW, PULSE][values[SUB_SHAPE] as usize];
        let ring = MOTION == CROSSED && values[OSC2_RING] != 0;
        let sync = MOTION == CROSSED && values[OSC2_SYNC] != 0;

        // the mix
        let mix = values[OSC_MIX] as f64 / 127.0;
        let sub_gain = values[SUB_GAIN] as f64;
        let has_sub = values[SUB_GAIN] > 0;
        let sub_weight = sub_gain / (sub_gain + 32.0);
        let main_weight = 1.0 - sub_weight;
        let norm = 1.0 / (1.0 - mix * sub_weight);
        let (mix1, mix2) = ((1.0 - mix) * norm, mix * main_weight * norm);
        let sub_ratio = if values[SUB_OCTAVE] != 0 {0.5} else {1.0};

        // the copies
        if values[OSC1_DETUNE] != self.ratios_of {
            self.ratios_of = values[OSC1_DETUNE];
            for (ratio, cents) in self.ratios.iter_mut().zip(DETUNE) {
                *ratio = libm::exp2(cents * (20.0 * self.ratios_of as f64 / 127.0) / 1200.0);
            }
        }
        if self.halved != (values[SUB_OCTAVE] != 0) {
            let copies = core::array::from_fn(|copy| self.copy_phase(copy));
            self.set_copies(&copies, values[SUB_OCTAVE] != 0);
        }
        let copy_gain = if shape1 == SINE {0.288} else {0.297};
        let swarm = Swarm {
            table: waves.copies(if shape1 == SINE {Copies::Sine} else if shape1 == 3 {Copies::Triangle} else {Copies::Saw}, table1),
            pulse: shape1 == PULSE,
            sub: if has_sub {
                let wave = if shape_sub == SINE {Copies::Sine} else if shape_sub == 3 {Copies::Triangle} else {Copies::Saw};
                Some((waves.copies(wave, table_sub), shape_sub == PULSE))
            } else {
                None
            },
            shift: if self.halved {1} else {0}
        };
        let copy_half = if self.halved {0.5} else {1.0};
        let ratios = self.ratios;
        let mut copy_steps = CopySteps {increment: f64::NAN, step: f64::NAN, steps: [0; COPY_COUNT]};
        let mut copies = self.copies;

        // the envelopes, and what the cutoff starts from
        self.filter_envelope.configure(sample_rate, filter_times(values));
        self.amp.configure(sample_rate, amp_times(values));
        self.mod_envelope.configure(sample_rate, mod_times(values));
        let resonance = values[FILTER_RES];
        let tracked = KBD_TRACK[values[FILTER_KBD_TRACK] as usize] as f64 * (self.pitch - 48.0) * (12.624 / 12.0);
        let cutoff = shared.cutoff.from(offset);
        let depth = (values[FILTER_AMOUNT] - 64) as f64 * 1.984
            * if values[FILTER_VEL_SWITCH] != 0 {FILTER_VEL_SCALE[self.velocity as usize] as f64} else {1.0};
        let saturation = Saturation::of(values[FILTER_SAT]);
        let has_mod = MOTION != STILL && values[MOD_ENV_ON] != 0;
        let mod_to = values[MOD_ENV_DEST];
        let mod_amount = (values[MOD_ENV_AMOUNT] - 64) as f64 / if values[MOD_ENV_AMOUNT] > 64 {63.0} else {64.0};
        let level = LEVEL * gain
            * libm::exp10(-15.0 * (values[AMP_VEL_SENS] as f64 / 64.0) * (127 - self.velocity) as f64 / 126.0 / 20.0);
        let (level_left, level_right) = ((1.0 - self.pan).min(1.0), (1.0 + self.pan).min(1.0));

        // what moves the oscillators, ahead for the chunk
        let (mut ratio1, mut ratio2) = (bend_ratio, bend_ratio);
        if MOTION == STILL && (routes[TO_OSC2].is_on() || routes[TO_BOTH].is_on()) {
            let both = bend_steps + routes[TO_BOTH].steps(0);
            let mut ratio = PitchRatio::ONE;
            ratio1 = ratio.get(both);
            ratio2 = ratio.get(both + routes[TO_OSC2].steps(0));
        }
        let still = (phase_step(increment1 * ratio1), increment2 * ratio2, width.clamp(WIDTH_MIN, WIDTH_MAX));
        let mut steps1 = [still.0; CHUNK];
        let mut steps2 = [still.1; CHUNK];
        let mut widths = [still.2; CHUNK];
        let mut indices = [fm_index(values[OSC1_FM] as usize); CHUNK];
        let mod_before = self.mod_envelope;
        if MOTION != STILL {
            let (to_pitch, to_fm, to_width) = (has_mod && mod_to == 0, has_mod && mod_to == 1, has_mod && mod_to == 2);
            if routes[TO_OSC2].is_on() || routes[TO_BOTH].is_on() || to_pitch {
                let (mut both, mut second) = (PitchRatio::ONE, PitchRatio::ONE);
                for index in 0..frames {
                    let steps = bend_steps + routes[TO_BOTH].steps(index);
                    let ratio = both.get(steps);
                    let ratio2 = second.get(steps + routes[TO_OSC2].steps(index));
                    let bent = if to_pitch {libm::exp2(self.mod_envelope.next() * mod_amount * 60.0 / 12.0)} else {1.0};
                    steps1[index] = phase_step(increment1 * ratio);
                    steps2[index] = increment2 * ratio2 * bent;
                }
            }
            if routes[TO_WIDTH].is_on() || to_width {
                for (index, target) in widths[..frames].iter_mut().enumerate() {
                    let mut value = width;
                    if routes[TO_WIDTH].is_on() {
                        let amount = routes[TO_WIDTH].signed(index);
                        value += amount * if amount > 0.0 {1.0 - width} else {width};
                    }
                    if to_width {
                        let amount = (self.mod_envelope.next() * mod_amount).clamp(-1.0, 1.0);
                        value += amount * if amount > 0.0 {1.0 - value} else {value};
                    }
                    *target = value.clamp(WIDTH_MIN, WIDTH_MAX);
                }
            }
            if MOTION == CROSSED && (routes[TO_FM].is_on() || to_fm) {
                for (index, target) in indices[..frames].iter_mut().enumerate() {
                    let mut knob = values[OSC1_FM] as f64;
                    if routes[TO_FM].is_on() {knob += (127.0 - knob) * routes[TO_FM].unipolar(index)}
                    if to_fm {
                        let level = self.mod_envelope.next();
                        // the decay is even in dB
                        let shaped = if self.mod_envelope.stage == Stage::Attack {level}
                            else if level > 1e-4 {1.0 + libm::log(level) / 9.210340371976184} else {0.0};
                        let amount = (mod_amount * shaped).clamp(-1.0, 1.0);
                        knob += amount * if amount > 0.0 {127.0 - knob} else {knob};
                    }
                    let knob = knob.clamp(0.0, 127.0);
                    let cell = (knob as usize).min(126);
                    *target = fm_index(cell) + (fm_index(cell + 1) - fm_index(cell)) * (knob - cell as f64);
                }
            }
        }
        let mut fm_of = f64::NAN;
        let mut fm_unit = 0.0;
        let fm_scale = FM_STEP * if shape2 == 4 {NOISE_FM / NOISE} else {1.0};
        // the ring modulation takes a pulse and the noise at full level as soon as the patch has FM
        let ring_fm = values[OSC1_FM] > 0 || routes[TO_FM].is_on() || (has_mod && mod_to == 1 && values[MOD_ENV_AMOUNT] >= 67);
        let ring_gain = match shape2 {
            2 => 2.0,
            4 => 1.0 / NOISE,
            _ => 1.0
        };
        let has_second = MOTION != STILL || mix2 != 0.0 || shape2 == 4;

        // the cutoff
        let tables = shared.filter;
        let cutoff_at = |index: usize, envelope: f64| {
            let base = cutoff.start + cutoff.step * index as f64 + tracked;
            let low = base - 2.1;
            let value = low + ((base + depth).clamp(-2.0, 125.0) - low) * envelope;
            if !routes[TO_FILTER].is_on() {return value}
            value + (125.0 - value).max(0.0) * routes[TO_FILTER].unipolar(index).min(1.0)
        };
        self.filter.prepare(values[FILTER_TYPE], resonance);
        let held = cutoff.step == 0.0 && !routes[TO_FILTER].is_on() && self.filter_envelope.holding();
        self.cutoff = cutoff_at(0, self.filter_envelope.level);
        if held {self.filter.tune::<KIND>(tables, self.cutoff, resonance)}

        for index in 0..frames {
            let (step1, step2, width) = if MOTION == STILL {still} else {(steps1[index], steps2[index], widths[index])};
            let mut second = 0.0;
            if has_second {
                second = match shape2 {
                    1 => saw2.read(self.phase2),
                    2 => 0.5 * (saw2.read(self.phase2) - saw2.read(wrap_next(self.phase2 + width))),
                    3 => triangle2.read(self.phase2),
                    _ => {
                        let bit = (self.noise >> 12 ^ self.noise >> 17 ^ self.noise >> 18 ^ self.noise >> 19) & 1;
                        self.noise = (self.noise << 1 | bit) & 0xFFFFF;
                        if bit != 0 {NOISE} else {-NOISE}
                    }
                };
                if silent2 && shape2 != 4 {second = 0.0}
            }
            let mut fm = 1.0;
            if MOTION == CROSSED && !ring {
                if step1 != fm_of {
                    fm_of = step1;
                    fm_unit = fm_scale / step1;
                }
                fm += indices[index] * second * fm_unit;
            }
            let mut first = oscillate(shape1, saw1, triangle1, self.phase1, width);
            let mut sub = if has_sub {oscillate(shape_sub, saw_sub, triangle_sub, self.phase_sub, 0.5)} else {0.0};
            if DETUNED {
                let (own, below) = swarm.read(&copies, width_points(width));
                copy_steps.update(step1, step1 * fm, &ratios, copy_half);
                advance(&mut copies, &copy_steps.steps);
                first = (first + own) * copy_gain;
                sub = (sub + below) * if ring {1.0} else {copy_gain};
            }
            if silent1 {
                first = 0.0;
                sub = 0.0;
            }
            let below = if has_sub {main_weight * first + sub_weight * sub} else {first};
            if ring {second *= if ring_fm || indices[index] > 0.0 {first * ring_gain} else {first}}

            self.phase1 += if MOTION == CROSSED {phase_step(step1 * fm)} else {step1};
            let (forward, backward) = (self.phase1 >= 1.0, self.phase1 < 0.0);
            self.phase1 = wrap(self.phase1);
            self.phase_sub = wrap(self.phase_sub + step1 * sub_ratio * fm);
            if sync && (forward || (fm < 0.0 && !backward)) {
                self.phase2 = if forward {SYNC_PHASE} else {0.0};
                self.noise = NOISE_SEED;
            } else {
                self.phase2 = wrap(self.phase2 + step2);
            }

            if !held {
                let envelope = self.filter_envelope.next();
                self.filter.tune::<KIND>(tables, cutoff_at(index, envelope), resonance);
            }
            let filtered = saturation.process(self.filter.process::<KIND>(tables, mix1 * below + mix2 * second));
            let envelope = self.amp.next();
            let mut gain = self.amplitude(envelope, at + index, shared.end) * level;
            let route = &routes[TO_AMP];
            for lfo in 0..route.count {gain *= 1.0 - route.scale[lfo] * 0.5 * (1.0 - route.values[lfo][index])}
            let output = filtered * gain;
            left[index] += (output * level_left) as f32;
            right[index] += (output * level_right) as f32;
            self.tail = !self.amp.active();
            if self.tail && ((at + index + 1) % GRID == 0 || at + index + 1 >= shared.end) {
                self.tail = false;
                if has_mod {
                    self.mod_envelope = mod_before;
                    for _ in 0..=index {self.mod_envelope.next();}
                }
                break;
            }
        }
        if DETUNED {self.copies = copies}
    }

    /// The gain follows the envelope sample by sample in the attack, after it in lines between steps of 1/2048.
    #[inline(always)]
    fn amplitude(&mut self, envelope: f64, at: usize, end: usize) -> f64 {
        let stage = self.amp.stage;
        let boundary = at % GRID == 0;
        if self.gain_since < GRID {self.gain_since += 1}
        if stage == Stage::Attack || stage == Stage::Idle || (self.gain_left <= 0 && (self.gain_since < GRID || !boundary)) {
            self.gain_stage = stage;
            self.gain_left = 0;
            self.gain = envelope;
            return envelope;
        }
        if boundary || stage != self.gain_stage || self.gain_left <= 0 {return self.next_line(envelope, stage, at, end)}
        self.gain_left -= 1;
        self.gain += self.gain_step;
        self.gain
    }

    #[inline(never)]
    fn next_line(&mut self, envelope: f64, stage: Stage, at: usize, end: usize) -> f64 {
        let quantized = |level: f64| libm::floor(level * 2048.0) * (1.0 / 2048.0);
        if at % GRID == 0 {self.gain = quantized(envelope)}
        self.gain_stage = stage;
        let count = (GRID - at % GRID).min(end.saturating_sub(at)).max(1);
        let mut ahead = self.amp;
        for _ in 0..count {ahead.next();}
        self.gain_step = (quantized(ahead.level) - self.gain) / count as f64;
        self.gain_left = count as i32;
        self.gain
    }
}

struct Notes {
    first: f64,
    second: f64,
    tables: [i32; 3]
}

#[derive(Clone, Copy)]
struct Part<'a> {
    waves: &'a Waves,
    notes: &'a Notes,
    shared: &'a Shared<'a>,
    routes: &'a [Route<'a>; 8],
    offset: usize
}
