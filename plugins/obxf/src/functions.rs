//! Curves for four voices at a time, as exact as single floats are.
use crate::simd::{F4, U4};

pub const SEMITONE: f32 = 1.0 / 12.0;

#[inline(always)]
pub fn exp2(value: F4) -> F4 {
    let whole = (value + F4::splat(0.5)).floor();
    let part = value - whole;
    let mut sum = F4::splat(1.540_353e-4);
    for factor in [1.333_355_8e-3, 9.618_129e-3, 5.550_410_9e-2, 0.240_226_5, 0.693_147_2, 1.0] {sum = sum * part + F4::splat(factor)}
    sum * whole.to_i32().add(U4::splat(127)).shl::<23>().as_f32()
}

/// The natural logarithm of what is above 0.
#[inline(always)]
pub fn ln(value: F4) -> F4 {
    const ROOT_HALF: u32 = 0x3f35_04f3;
    let bits = value.bits();
    let exponent = bits.sub(U4::splat(ROOT_HALF)).sar::<23>();
    let part = bits.sub(exponent.shl::<23>()).as_f32() - F4::splat(1.0);
    let ratio = part / (part + F4::splat(2.0));
    let square = ratio * ratio;
    let series = F4::splat(2.0) + square * (F4::splat(2.0 / 3.0) + square * (F4::splat(0.4) + square * F4::splat(2.0 / 7.0)));
    exponent.signed() * F4::splat(core::f32::consts::LN_2) + ratio * series
}

/// tan(pi x), x from 0 to below 0.5.
#[inline(always)]
pub fn tan_pi(x: F4) -> F4 {
    // that of the half angle as a fraction, then doubled
    let half = x * F4::splat(core::f32::consts::FRAC_PI_2);
    let square = half * half;
    let above = half * (F4::splat(945.0) + square * (square - F4::splat(105.0)));
    let below = F4::splat(945.0) + square * (square * F4::splat(15.0) - F4::splat(420.0));
    F4::splat(2.0) * above * below / ((below - above) * (below + above))
}

#[inline(always)]
pub fn atan(value: F4) -> F4 {
    let size = value.abs();
    let one = F4::splat(1.0);
    let zero = F4::splat(0.0);
    let (mut part, mut offset) = (size, zero);
    let large = size.above(F4::splat(0.414_213_57));
    if large.any() {
        let huge = size.above(F4::splat(2.414_213_7));
        part = large.select((size - one) / (size + one), size);
        part = huge.select(zero - one / size, part);
        offset = huge.select(F4::splat(core::f32::consts::FRAC_PI_2), large.keep(F4::splat(core::f32::consts::FRAC_PI_4)));
    }
    let square = part * part;
    let series = ((F4::splat(8.053_745e-2) * square - F4::splat(0.138_776_86)) * square + F4::splat(0.199_777_1)) * square - F4::splat(0.333_329_5);
    let angle = offset + part + part * square * series;
    zero.above(value).select(zero - angle, angle)
}

/// sin(pi x), x from -1 to 1.
#[inline(always)]
pub fn sin_pi(x: F4) -> F4 {
    let size = x.abs();
    let folded = size.min(F4::splat(1.0) - size);
    let square = folded * folded;
    let mut sum = F4::splat(-7.370_43e-3);
    for factor in [8.214_589e-2, -0.599_264_5, 2.550_164, -5.167_713, core::f32::consts::PI] {sum = sum * square + F4::splat(factor)}
    let value = sum * folded;
    F4::splat(0.0).above(x).select(F4::splat(0.0) - value, value)
}

/// A low pass of one pole, `gain` is g / (1 + g).
#[inline(always)]
pub fn low_pass(state: &mut F4, input: F4, gain: F4) -> F4 {
    let step = (input - *state) * gain;
    let output = step + *state;
    *state = output + step;
    output
}

/// From 0..1 to `min`..`max`, exponential; the larger `bend` the more so.
pub fn log_scale(value: f32, min: f32, max: f32, bend: f32) -> f32 {
    (libm::expf(value * libm::logf(bend + 1.0)) - 1.0) / bend * (max - min) + min
}

/// The original's random numbers, whole ones; `next() * volume` is its white noise.
#[derive(Clone, Copy)]
pub struct Random(U4);

impl Random {
    pub fn new(seed: u32) -> Self {Self(U4::from([1, 2, 3, 4].map(|lane: u32| (seed * 4 + lane).wrapping_mul(0x9e37_79b1))))}

    #[inline(always)]
    pub fn next(&mut self) -> U4 {
        self.0 = self.0.mul(U4::splat(1103515245)).add(U4::splat(12345));
        self.0
    }

    /// From -0.5 to 0.5.
    #[inline(always)]
    pub fn half(&mut self) -> F4 {self.next().signed() * F4::splat(0.5 / 2147483648.0)}
}
