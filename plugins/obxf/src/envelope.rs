//! The envelopes of four voices. Every stage is one formula with its own factors, so all four compute the same.
use crate::functions::ln;
use crate::simd::{each_lane, F4, U4};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Stage {#[default] Silent, Attack, Decay, Sustain, Release}

/// Milliseconds, the sustain and the curve of the attack from 0, exponential, to 1, straight.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Times {pub attack: f32, pub decay: f32, pub sustain: f32, pub release: f32, pub curve: f32}

const ATTACK_START: f32 = 0.001;
const ATTACK_TARGET: f32 = 1.3;
const ATTACK_REST: f32 = 0.1;
const TOP: f32 = 0.9;
const SILENT: f32 = 20e-6;
const LN_FLOOR: f32 = -11.512_925;

pub struct Envelope {
    value: F4,
    straight: F4,
    // value += (value - target) * factor
    factor: F4,
    target: F4,
    straight_step: F4,
    weight: F4,
    // a stage ends once value * sign > limit
    sign: F4,
    limit: F4,
    releasing: U4,
    release_rate: F4,
    stages: [Stage; 4],
    /// How much longer each voice's times are.
    pub stretch: [f32; 4],
    frames_per_ms: f32,
    times: Times
}

impl Envelope {
    pub fn init(&mut self) {
        self.stretch = [1.0; 4];
        for lane in 0..4 {self.reset(lane)}
    }

    pub fn set(&mut self, times: Times, stretch: [f32; 4], sample_rate: f32) {
        self.times = times;
        self.stretch = stretch;
        self.frames_per_ms = sample_rate * 0.001;
        for lane in 0..4 {self.enter(lane, self.stages[lane])}
    }

    pub fn stage(&self, lane: usize) -> Stage {self.stages[lane]}

    pub fn is_silent(&self) -> bool {self.stages == [Stage::Silent; 4]}

    pub fn reset(&mut self, lane: usize) {
        self.value = self.value.with(lane, 0.0);
        self.straight = self.straight.with(lane, 0.0);
        self.enter(lane, Stage::Silent);
    }

    pub fn attack(&mut self, lane: usize) {
        let value = self.value.lane(lane);
        let curve = self.times.curve;
        // where both curves start so that they meet the value; the exponential one is about 1.6 times the straight one
        let (exponential, straight) = (1.6 / 2.6, 1.0 / 2.6);
        let size = value / ((1.0 - curve) * exponential + curve * straight);
        self.value = self.value.with(lane, exponential * size);
        self.straight = self.straight.with(lane, straight * size);
        self.enter(lane, Stage::Attack);
    }

    pub fn release(&mut self, lane: usize) {
        if self.stages[lane] == Stage::Attack {self.settle(lane)}
        self.enter(lane, Stage::Release);
    }

    // out of the attack's two curves one value
    fn settle(&mut self, lane: usize) {
        let (value, straight) = (self.value.lane(lane), self.straight.lane(lane));
        self.value = self.value.with(lane, (value + (straight - value) * self.times.curve).min(0.99));
    }

    fn enter(&mut self, lane: usize, stage: Stage) {
        self.stages[lane] = stage;
        let Times {attack, decay, sustain, release, curve} = self.times;
        let frames = |ms: f32| (self.frames_per_ms * ms * self.stretch[lane]).max(1.0);
        let never = (0.0, 1.0);
        let (factor, target, step, weight, (sign, limit)) = match stage {
            Stage::Silent => (-1.0, 0.0, 0.0, 0.0, never),
            Stage::Attack => {
                let frames = frames(attack * 3.0);
                let part = libm::logf(ATTACK_REST) / libm::logf(ATTACK_START);
                let step = (1.0 - ATTACK_REST) / ((1.0 - part * ATTACK_REST) * part * frames);
                (libm::logf(ATTACK_START / ATTACK_TARGET) / frames, 1.0, step, curve, (1.0, 1.0 - ATTACK_REST))
            }
            Stage::Decay => (libm::logf((sustain + 0.0001).min(0.99)) / frames(decay), 0.0, 0.0, 0.0, (-1.0, -(sustain + 10e-6))),
            Stage::Sustain => (-1.0, sustain.min(TOP), 0.0, 0.0, never),
            Stage::Release => (0.0, 0.0, 0.0, 0.0, (-1.0, -SILENT))
        };
        self.factor = self.factor.with(lane, factor);
        self.target = self.target.with(lane, target);
        self.straight_step = self.straight_step.with(lane, step);
        self.weight = self.weight.with(lane, weight);
        self.sign = self.sign.with(lane, sign);
        self.limit = self.limit.with(lane, limit);
        self.release_rate = self.release_rate.with(lane, 1.0 / frames(release));
        self.releasing = U4::from(self.stages.map(|stage| if stage == Stage::Release {u32::MAX} else {0}));
    }

    #[cold]
    #[inline(never)]
    fn advance(&mut self, lanes: u8) {
        each_lane(lanes, |lane| match self.stages[lane] {
            Stage::Attack => {
                self.settle(lane);
                self.enter(lane, Stage::Decay);
                if self.value.lane(lane) - self.times.sustain < 10e-6 {self.enter(lane, Stage::Sustain)}
            }
            Stage::Decay => self.enter(lane, Stage::Sustain),
            Stage::Release => self.enter(lane, Stage::Silent),
            Stage::Sustain | Stage::Silent => {}
        });
    }

    #[inline(always)]
    pub fn next(&mut self) -> F4 {
        let ended = (self.value * self.sign).above(self.limit);
        if ended.any() {self.advance(ended.lanes())}
        let mut factor = self.factor;
        if self.releasing.any() {
            // the lower the slower
            let release = (F4::splat(LN_FLOOR) - ln(self.value + F4::splat(0.0001))) * self.release_rate;
            factor = self.releasing.select(release, factor);
        }
        self.value = self.value + (self.value - self.target) * factor;
        self.straight = self.straight + self.straight_step;
        self.value + (self.straight - self.value) * self.weight
    }
}
