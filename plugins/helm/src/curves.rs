//! Curves the voices and the effects share, and the original's random numbers.
use crate::simd::{F4, U4};

/// Frames in a part of a block, at most.
pub const BLOCK: usize = 128;
/// A part of a block: loops write whole groups of four, up to three frames past its end.
pub type Frames = [f32; BLOCK + 4];

pub const KILL_SECONDS: f64 = 0.02;

/// As C's rand in the library the original is built with: a linear congruence, its upper 31 bits.
pub struct Random(u64);

impl Random {
    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 33) as u32
    }

    pub fn unipolar(&mut self) -> f64 {self.next() as f64 / 2147483647.0}

    pub fn bipolar(&mut self) -> f32 {(2.0 * self.unipolar() - 1.0) as f32}
}

/// A function's last result, for values that seldom change from block to block.
#[derive(Clone, Copy)]
pub struct Memo {input: f64, output: f64, known: bool}

impl Memo {
    #[inline(always)]
    pub fn get(&mut self, input: f64, function: impl Fn(f64) -> f64) -> f64 {
        if !self.known || self.input != input {*self = Memo {input, output: function(input), known: true}}
        self.output
    }
}

pub fn midi_to_hz(key: f64) -> f64 {8.1757989156 * libm::exp2(key.clamp(0.0, 128.0) / 12.0)}

pub fn db_to_gain(db: f64) -> f64 {libm::exp(db.clamp(-60.0, 60.0) * (core::f64::consts::LN_10 / 20.0))}

/// What is left of a decaying value after `frames`, `length` the frames it takes to fall to a 256th.
pub fn decay(length: f64, frames: f64) -> f64 {
    if length <= 1.0 {return 0.0}
    // straight between the points of the original's table
    const STEPS: f64 = 2046.0;
    let index = STEPS / length;
    let whole = libm::floor(index);
    let at = |step: f64| libm::exp2(-8.0 * step / STEPS);
    let from = at(whole);
    libm::pow(from + (index - whole) * (at(whole + 1.0) - from), frames)
}

pub fn mix(from: f32, to: f32, at: f32) -> f32 {from + at * (to - from)}

/// A parabola for a sine, the phase from -0.5 to 0.5.
#[inline(always)]
pub fn parabola(phase: f32) -> f32 {phase * (8.0 - 16.0 * phase.abs())}

/// A sine, the phase from 0 to 1.
pub fn sine(phase: f32) -> f32 {
    let rough = parabola(0.5 - phase);
    rough * (0.776 + 0.224 * rough.abs())
}

#[inline(always)]
pub fn sine_4(phase: F4) -> F4 {
    let phase = F4::splat(0.5) - phase;
    let rough = phase * (F4::splat(8.0) - F4::splat(16.0) * phase.abs());
    rough * (F4::splat(0.776) + F4::splat(0.224) * rough.abs())
}

/// The original's fast tanh.
#[inline(always)]
pub fn tanh_4(value: F4) -> F4 {
    let size = value.abs();
    let square = value * value;
    let (a, b) = (F4::splat(2.455_507_5), F4::splat(2.445_066_3));
    let above = value * (a + a * size + square * (F4::splat(0.893_229_85) + F4::splat(0.821_226_67) * size));
    let below = b + (b + square) * (value + F4::splat(0.814_642_73) * value * size).abs();
    above / below
}

/// A value that moves in a straight line over a part of a block.
#[derive(Clone, Copy, Default)]
pub struct Line {pub first: f32, pub step: f32}

impl Line {
    /// The values of four frames, `index` that of the first.
    #[inline(always)]
    pub fn four(self, index: usize) -> F4 {
        let index = U4::splat(index as u32).add(U4::from([0, 1, 2, 3])).to_f32();
        F4::splat(self.first) + index * F4::splat(self.step)
    }

    pub fn silent(self) -> bool {self.first == 0.0 && self.step == 0.0}
}

/// Glides to every new value over one part of a block.
#[derive(Clone, Copy, Default)]
pub struct Glide(f64);

impl Glide {
    /// `jump`: no glide, a note starts.
    pub fn to(&mut self, value: f64, jump: bool, frames: usize) -> (f64, f64) {
        if jump {self.0 = value}
        let step = (value - self.0) / frames as f64;
        let first = self.0 + step;
        self.0 = value;
        (first, step)
    }

    pub fn line(&mut self, value: f64, jump: bool, frames: usize) -> Line {
        let (first, step) = self.to(value, jump, frames);
        Line {first: first as f32, step: step as f32}
    }
}
