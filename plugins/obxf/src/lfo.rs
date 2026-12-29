//! Four LFOs. A new value every eight frames, smoothed.
use crate::functions::{low_pass, sin_pi, Random};
use crate::simd::{each_lane, F4};

const STEP: usize = 8;

/// Cycles a beat; the original's first four are not what it calls them.
pub const DIVISIONS: [f32; 21] = [1.0 / 12.0, 1.0 / 8.0, 1.0 / 6.0, 3.0 / 16.0, 1.0 / 4.0, 1.0 / 3.0, 3.0 / 8.0, 1.0 / 2.0, 2.0 / 3.0, 3.0 / 4.0, 1.0,
    3.0 / 2.0, 4.0 / 3.0, 2.0, 8.0 / 3.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0];

#[derive(Clone, Copy)]
pub struct Shape {
    pub sine: F4,
    pub triangle: F4,
    pub pulse: F4,
    pub saw: F4,
    pub hold: F4,
    pub glide: F4,
    /// 0 to 1.
    pub width: F4,
    /// The lower level of the pulse.
    pub low: F4
}

impl Shape {
    /// `waves`: three from -1 to 1, a wave at each end.
    pub fn new(waves: [[f32; 4]; 3], width: [f32; 4], low: [f32; 4]) -> Self {
        let left = |wave: [f32; 4]| F4::from(wave.map(|value| (-value).max(0.0)));
        let right = |wave: [f32; 4]| F4::from(wave.map(|value| value.max(0.0)));
        let [first, second, third] = waves;
        Self {
            sine: left(first), triangle: right(first), pulse: left(second), saw: right(second), hold: left(third), glide: right(third),
            width: F4::from(width), low: F4::from(low)
        }
    }
}

pub struct Lfo {
    // from -1 to 1
    phase: F4,
    held: F4,
    before: F4,
    target: F4,
    smooth: F4,
    random: Random,
    position: usize
}

impl Lfo {
    pub fn init(&mut self, seed: u32) {
        self.random = Random::new(seed);
        self.held = self.random.half() * F4::splat(2.0);
        self.before = self.held;
    }

    pub fn restart(&mut self, lane: usize) {self.phase = self.phase.with(lane, -1.0)}

    /// To where it is after `cycles`.
    pub fn follow(&mut self, lane: usize, cycles: f64) {
        self.phase = self.phase.with(lane, ((cycles - libm::floor(cycles)) * 2.0 - 1.0) as f32);
    }

    fn compute(&mut self, step: F4, shape: &Shape) {
        let one = F4::splat(1.0);
        self.phase = self.phase + step;
        let ended = self.phase.above(one);
        if ended.any() {
            each_lane(ended.lanes(), |lane| {
                let phase = self.phase.lane(lane);
                self.phase = self.phase.with(lane, phase - 2.0 * libm::ceilf((phase - 1.0) / 2.0));
            });
            self.before = ended.select(self.held, self.before);
            self.held = ended.select(self.random.half() * F4::splat(2.0), self.held);
        }
        let phase = self.phase;
        let half = F4::splat(0.5);
        let triangle = (phase + half - phase.above(half).keep(F4::splat(2.0))).abs() * F4::splat(2.0) - one;
        let pulse = phase.above(shape.width * F4::splat(0.9)).select(shape.low, one);
        let bend = shape.width * F4::splat(-0.5);
        let mut saw = F4::splat(0.0) - phase;
        for _ in 0..3 {saw = saw + bend * (one - saw * saw)}
        let glide = self.before + (self.held - self.before) * (one + phase) * half;
        self.target = sin_pi(phase) * shape.sine + triangle * shape.triangle + pulse * shape.pulse + saw * shape.saw + self.held * shape.hold
            + glide * shape.glide;
    }

    /// `step`: how far the phase goes in eight frames, of 2. `gain`: that of the low pass.
    #[inline(always)]
    pub fn next(&mut self, step: F4, shape: &Shape, gain: F4) -> F4 {
        if self.position == 0 {
            self.position = STEP;
            self.compute(step, shape);
        }
        self.position -= 1;
        low_pass(&mut self.smooth, self.target, gain)
    }

    /// Goes on without being heard.
    pub fn skip(&mut self, step: F4, shape: &Shape, frames: usize) {
        self.compute(step * F4::splat(frames as f32 / STEP as f32), shape);
        self.smooth = self.target;
    }
}
