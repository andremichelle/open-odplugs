//! Attack in a line, decay and release exponential.
use crate::tables::{AMP_ATTACK_SECONDS, AMP_SUSTAIN_LEVEL, ENV_TAU_SECONDS};

/// The amplitude is kept in steps of 1/2048. A decay aims that much below its target, or ends there.
const STEP: f64 = 1.0 / 2048.0;
const CHOKE_SECONDS: f64 = 0.0015;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage {Idle, Attack, Decay, Release}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Times {
    pub attack: i32,
    pub decay: i32,
    pub sustain: i32,
    pub release: i32
}

#[derive(Clone, Copy)]
pub struct Envelope {
    times: Times,
    pub stage: Stage,
    pub level: f64,
    attack: f64,
    decay: f64,
    release: f64,
    sustain: f64,
    aim: f64,
    stop: f64,
    amplitude: bool
}

impl Envelope {
    pub fn new(amplitude: bool) -> Self {
        let (aim, stop) = if amplitude {(0.0, STEP)} else {(STEP, 0.0)};
        Self {
            times: Times {attack: -1, decay: -1, sustain: -1, release: -1}, stage: Stage::Idle, level: 0.0, attack: 1.0,
            decay: 1.0, release: 1.0, sustain: 1.0, aim, stop, amplitude
        }
    }

    pub fn configure(&mut self, sample_rate: f64, times: Times) {
        if times == self.times {return}
        self.times = times;
        let coefficient = |seconds: f64| 1.0 - libm::exp(-1.0 / (seconds * sample_rate));
        self.attack = 1.0 / (AMP_ATTACK_SECONDS[times.attack as usize] as f64 * sample_rate).max(1.0);
        self.decay = coefficient(ENV_TAU_SECONDS[times.decay as usize] as f64);
        self.release = coefficient(ENV_TAU_SECONDS[times.release as usize] as f64);
        self.sustain = if self.amplitude {AMP_SUSTAIN_LEVEL[times.sustain as usize] as f64} else {times.sustain as f64 / 127.0};
    }

    pub fn trigger(&mut self) {self.stage = Stage::Attack}
    pub fn release(&mut self) {if self.stage != Stage::Idle {self.stage = Stage::Release}}
    pub fn choke(&mut self, sample_rate: f64) {
        self.release();
        self.release = 1.0 - libm::exp(-1.0 / (CHOKE_SECONDS * sample_rate));
        // the times come back with the next note
        self.times.release = -1;
    }
    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
    }
    #[inline(always)]
    pub fn active(&self) -> bool {self.stage != Stage::Idle}

    /// Another step changes nothing.
    pub fn holding(&self) -> bool {
        let mut next = *self;
        next.next();
        next.stage == self.stage && next.level == self.level
    }

    #[inline(always)]
    pub fn next(&mut self) -> f64 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += self.attack;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level += (self.sustain - self.aim - self.level) * self.decay;
                if self.level <= self.sustain + self.stop {self.level = self.sustain}
            }
            Stage::Release => {
                self.level += (-self.aim - self.level) * self.release;
                if self.level <= self.stop {self.reset()}
            }
        }
        self.level
    }
}
