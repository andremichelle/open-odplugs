//! Curves for four voices at a time, as exact as single floats are.
use crate::simd::{F4, U4};

pub const ZERO: f32 = 0.0;

#[inline(always)]
pub fn exp2(value: F4) -> F4 {
    let whole = (value + F4::splat(0.5)).floor();
    let part = value - whole;
    let mut sum = F4::splat(1.540_353e-4);
    for factor in [1.333_355_8e-3, 9.618_129e-3, 5.550_410_9e-2, 0.240_226_5, 0.693_147_2, 1.0] {sum = sum * part + F4::splat(factor)}
    sum * whole.to_i32().add(U4::splat(127)).shl::<23>().as_f32()
}

/// sin(pi x), x from -1 to 1.
#[inline(always)]
pub fn sin_pi(x: F4) -> F4 {
    let size = x.abs();
    let folded = size.min(F4::splat(1.0) - size);
    let square = folded * folded;
    let mut sum = F4::splat(-7.370_43e-3);
    for factor in [8.214_589e-2, -0.599_264_5, 2.550_164, -5.167_713, core::f32::consts::PI] {sum = sum * square + F4::splat(factor)}
    // the sign of x
    (sum * folded).bits().or(x.bits().and(0x8000_0000)).as_f32()
}

#[inline(always)]
pub fn clamp(value: F4, min: f32, max: f32) -> F4 {value.max(F4::splat(min)).min(F4::splat(max))}

/// From one block's end to the next's, a straight line.
#[derive(Clone, Copy)]
pub struct Ramp {pub from: F4, pub to: F4}

impl Ramp {
    #[inline(always)]
    pub fn hold(&mut self) {self.from = self.to}

    #[inline(always)]
    pub fn step(&self) -> F4 {(self.to - self.from) * F4::splat(1.0 / crate::BLOCK as f32)}

    /// The first value and the seven after it.
    #[inline(always)]
    pub fn values(&self) -> [F4; crate::BLOCK] {
        let step = self.step();
        let mut value = self.from;
        core::array::from_fn(|_| {
            let current = value;
            value = value + step;
            current
        })
    }
}

/// Random numbers, a row for each lane.
#[derive(Clone, Copy)]
pub struct Random(U4);

impl Random {
    pub fn new(seed: u32) -> Self {Self(U4::from([1, 2, 3, 4].map(|lane: u32| (seed * 4 + lane).wrapping_mul(0x9e37_79b1) | 1)))}

    #[inline(always)]
    pub fn next(&mut self) -> U4 {
        let mut bits = self.0;
        bits = xor(bits, bits.shl::<13>());
        bits = xor(bits, bits.shr::<17>());
        bits = xor(bits, bits.shl::<5>());
        self.0 = bits;
        bits
    }

    /// From -1 to 1.
    #[inline(always)]
    pub fn bipolar(&mut self) -> F4 {self.next().signed() * F4::splat(1.0 / 2147483648.0)}

    /// From 0 to 1.
    #[inline(always)]
    pub fn unipolar(&mut self) -> F4 {self.next().shr::<8>().to_f32() * F4::splat(1.0 / 16777216.0)}

    /// Around 0, a third as wide as the normal distribution.
    pub fn normal(&mut self) -> F4 {
        let mut sum = F4::splat(-6.0);
        for _ in 0..12 {sum = sum + self.unipolar()}
        sum * F4::splat(1.0 / 3.0)
    }
}

#[inline(always)]
pub fn xor(a: U4, b: U4) -> U4 {a.or(b).without(a.mask(b))}
