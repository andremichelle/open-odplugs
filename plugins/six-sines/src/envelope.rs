//! Delay, attack, hold, decay, sustain and release, each with a curve. A value for each block.
use crate::functions::exp2;
use crate::simd::{each_lane, F4};

const LANES: usize = 4;

pub const DELAY: usize = 0;
pub const ATTACK: usize = 1;
pub const HOLD: usize = 2;
pub const DECAY: usize = 3;
pub const SUSTAIN: usize = 4;
pub const RELEASE: usize = 5;
pub const DONE: usize = 6;

// a time of 0 to 1 is 0 to 25 seconds
const TIME_LOW: f32 = 0.693_147_2;
const TIME_RANGE: f32 = 10.126_711 - TIME_LOW;
/// The least attack of an envelope that starts again from where it is.
const FLOOR: f32 = 0.05;

/// Milliseconds as 0 to 1.
pub fn from_milliseconds(value: f32) -> f32 {
    if value <= 0.5001 {0.0} else {((libm::logf(value + 2.0) - TIME_LOW) / TIME_RANGE).min(1.0)}
}

/// The length in quarter notes, by all notes from 1/128 to dotted eight whole ones.
fn beats(value: f32) -> f32 {
    let place = value * 32.0;
    let length = |index: u32| if index == 0 {
        0.0
    } else {
        // straight, triplet of the next, dotted
        let (octave, kind) = ((index - 1) / 3, (index - 1) % 3);
        [1.0, 4.0 / 3.0, 1.5][kind as usize] * libm::exp2f(octave as f32 - 5.0)
    };
    let index = (place as u32).min(31);
    let part = place - index as f32;
    length(index) * (1.0 - part) + length(index + 1) * part
}

#[derive(Clone, Copy)]
struct Curve {scale: f32, norm: f32}

impl Curve {
    /// Bent by -1 to 1. A scale of 0 is a straight line.
    fn new(bend: f32) -> Self {
        if bend.abs() < 0.015 {return Self {scale: 0.0, norm: 1.0}}
        let scale = 8.0 * bend * bend.abs() * core::f32::consts::LOG2_E;
        Self {scale, norm: 1.0 / (libm::exp2f(scale) - 1.0)}
    }
}

/// What a patch, or a voice's modulation of it, makes of an envelope.
#[derive(Clone, Copy)]
pub struct Setup {
    /// Delay, attack, hold, decay, release from 0 to 1.
    pub times: [f32; 5],
    pub sustain: f32,
    /// Of attack, decay and release.
    pub bends: [f32; 3],
    pub sync: bool,
    pub one_shot: bool,
    pub from_zero: bool,
    /// It waits for the key to go up, and takes a key that goes down again for its end.
    pub on_release: bool,
    steps: [f32; 5],
    // the step of the least attack
    floor: f32,
    curves: [Curve; 3]
}

impl Setup {
    /// `rate` is the blocks in a second, `beat` the seconds of a quarter note.
    pub fn derive(&mut self, rate: f32, beat: f32, speed: f32) {
        self.steps = self.times.map(|time| speed * self.step(time, rate, beat));
        self.floor = speed * self.step(FLOOR, rate, beat);
        self.curves = self.bends.map(Curve::new);
    }

    fn step(&self, time: f32, rate: f32, beat: f32) -> f32 {
        let seconds = if self.sync {
            beats(time) * beat
        } else if time <= 0.0 {
            0.0
        } else {
            (libm::expf(TIME_LOW + time * TIME_RANGE) - 2.0) * 0.001
        };
        if seconds * rate <= 1.0 {1.0} else {1.0 / (seconds * rate)}
    }

    /// Whether it does nothing but sustain for ever.
    pub fn is_constant(&self) -> bool {self.times[..4].iter().all(|&time| time < 1e-4) && self.times[4] > 0.9999}
}

#[derive(Clone, Copy)]
pub struct Envelope {
    pub stages: [u8; LANES],
    /// At the start of the block and at its end.
    pub before: F4,
    pub value: F4,
    pub moves: bool,
    phase: F4,
    step: F4,
    base: F4,
    span: F4,
    scale: F4,
    norm: F4,
    bends: bool,
    // where attack, delay and release begin, and the least attack
    from: [f32; LANES],
    floor: [f32; LANES],
    // lanes that sustain whatever happens
    fixed: u8,
    // lanes whose key was down in the last block
    pressed: u8
}

impl Envelope {
    /// Starts lane by lane. A lane that sounds goes on from its value.
    pub fn trigger(&mut self, lane: usize, setup: &Setup, floored: bool, fixed: bool) {
        self.fixed = self.fixed & !(1 << lane) | (fixed as u8) << lane;
        if fixed {
            self.stages[lane] = SUSTAIN as u8;
            self.value = self.value.with(lane, setup.sustain);
            return self.refresh(lane, setup);
        }
        if setup.on_release {
            self.pressed |= 1 << lane;
            return self.stop(lane);
        }
        let runs = (self.stages[lane] as usize) <= RELEASE;
        self.floor[lane] = if runs && floored {FLOOR} else {0.0};
        let from = if runs && !setup.from_zero {self.value.lane(lane)} else {0.0};
        self.from[lane] = from;
        if setup.times[0] < 1e-6 && setup.times[1].max(self.floor[lane]) < 1e-6 {
            self.value = self.value.with(lane, 1.0);
        } else if !runs {
            self.value = self.value.with(lane, 0.0);
        }
        self.enter(lane, DELAY, 0.0, setup);
    }

    pub fn stop(&mut self, lane: usize) {
        self.stages[lane] = DONE as u8;
        self.value = self.value.with(lane, 0.0);
        self.set(lane, 0.0, 0.0, 0.0, Curve {scale: 0.0, norm: 1.0});
    }

    fn set(&mut self, lane: usize, step: f32, base: f32, span: f32, curve: Curve) {
        self.step = self.step.with(lane, step);
        self.base = self.base.with(lane, base);
        self.span = self.span.with(lane, span);
        self.scale = self.scale.with(lane, curve.scale);
        self.norm = self.norm.with(lane, curve.norm);
    }

    /// Goes to a stage, or to the next one that takes time.
    fn enter(&mut self, lane: usize, mut stage: usize, phase: f32, setup: &Setup) {
        while stage < SUSTAIN && self.time(lane, stage, setup) < 1e-6 {stage += 1}
        if stage == RELEASE && setup.times[4] <= 0.0 {stage = DONE}
        self.stages[lane] = stage as u8;
        self.phase = self.phase.with(lane, phase);
        self.refresh(lane, setup);
    }

    fn time(&self, lane: usize, stage: usize, setup: &Setup) -> f32 {
        if stage == ATTACK {setup.times[ATTACK].max(self.floor[lane])} else {setup.times[stage]}
    }

    fn step_of(&self, lane: usize, stage: usize, setup: &Setup) -> f32 {
        // the floor is 52 milliseconds
        if stage == ATTACK && setup.times[ATTACK] < self.floor[lane] {setup.floor} else {setup.steps[stage]}
    }

    fn refresh(&mut self, lane: usize, setup: &Setup) {
        let straight = Curve {scale: 0.0, norm: 1.0};
        let from = self.from[lane];
        match self.stages[lane] as usize {
            DELAY => self.set(lane, setup.steps[DELAY], from, 0.0, straight),
            ATTACK => self.set(lane, self.step_of(lane, ATTACK, setup), from, 1.0 - from, setup.curves[0]),
            HOLD => self.set(lane, setup.steps[HOLD], 1.0, 0.0, straight),
            DECAY => self.set(lane, setup.steps[DECAY], 1.0, setup.sustain - 1.0, setup.curves[1]),
            SUSTAIN => self.set(lane, 0.0, setup.sustain, 0.0, straight),
            RELEASE => self.set(lane, setup.steps[4], from, -from, setup.curves[2]),
            _ => self.set(lane, 0.0, 0.0, 0.0, straight)
        }
    }

    /// A block on. `changed` when the setups, or which keys are held, may not be those of the last block.
    pub fn advance(&mut self, setups: [&Setup; LANES], held: u8, changed: bool) {
        self.before = self.value;
        let held = held | self.fixed;
        if changed || setups[0].one_shot {
            for (lane, setup) in setups.into_iter().enumerate() {
                let stage = self.stages[lane] as usize;
                let held = held >> lane & 1 == 1;
                let held = if setup.on_release && self.fixed >> lane & 1 == 0 {
                    let goes_up = !held && self.pressed >> lane & 1 == 1;
                    self.pressed = self.pressed & !(1 << lane) | (held as u8) << lane;
                    if goes_up {
                        self.from[lane] = self.value.lane(lane);
                        self.floor[lane] = 0.0;
                        self.enter(lane, DELAY, 0.0, setup);
                        continue;
                    }
                    !held
                } else if setup.one_shot {
                    stage < SUSTAIN
                } else {
                    held
                };
                if stage < RELEASE && !held {
                    self.from[lane] = self.value.lane(lane);
                    self.enter(lane, RELEASE, 0.0, setup);
                } else if changed {
                    if stage < SUSTAIN && self.time(lane, stage, setup) < 1e-6 {
                        self.enter(lane, stage, 0.0, setup);
                    } else {
                        self.refresh(lane, setup);
                    }
                }
            }
            self.bends = self.scale.abs().above(F4::splat(0.0)).any();
        }
        self.phase = self.phase + self.step;
        let ended = self.phase.above(F4::splat(1.0)).mask(self.step.above(F4::splat(0.0)));
        if ended.any() {
            each_lane(ended.lanes(), |lane| self.end_stage(lane, setups[lane]));
            self.bends = self.scale.abs().above(F4::splat(0.0)).any();
        }
        self.moves = self.step.above(F4::splat(0.0)).any() || setups[0].one_shot && self.stages.iter().any(|&stage| stage as usize == SUSTAIN);
        let kernel = if self.bends {
            let bent = (exp2(self.scale * self.phase) - F4::splat(1.0)) * self.norm;
            self.scale.abs().above(F4::splat(0.0)).select(bent, self.phase)
        } else {
            self.phase
        };
        self.value = self.span.abs().above(F4::splat(0.0)).select(self.base + self.span * kernel, self.base);
    }

    fn end_stage(&mut self, lane: usize, setup: &Setup) {
        let stage = self.stages[lane] as usize;
        if stage >= DECAY {return self.enter(lane, if stage == DECAY {SUSTAIN} else {DONE}, 0.0, setup)}
        let (phase, step) = (self.phase.lane(lane), self.step.lane(lane));
        let mut next = stage + 1;
        while next < SUSTAIN && self.time(lane, next, setup) < 1e-6 {next += 1}
        let part = if next == SUSTAIN {0.0} else {(phase - libm::floorf(phase)) * (self.step_of(lane, next, setup) / step).min(1.0)};
        self.enter(lane, next, if stage == DELAY {part.min(0.02)} else {part}, setup);
    }

    /// The lanes whose envelope is over.
    pub fn done(&self) -> u8 {(0..LANES).fold(0, |lanes, lane| lanes | ((self.stages[lane] as usize == DONE) as u8) << lane)}

    pub fn hold(&mut self, value: F4) {
        self.before = self.value;
        self.value = value;
        self.moves = false;
    }
}
