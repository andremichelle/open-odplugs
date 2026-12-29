//! Curves for four lanes, and values that move in a straight line over a chunk.
use crate::simd::{F4, U4};

/// The most samples that are worked out with one set of moved values.
pub const CHUNK: usize = 8;
pub type Buffer = [F4; CHUNK];

pub const ZERO: F4 = unsafe { core::mem::transmute::<[f32; 4], F4>([0.0; 4]) };

/// How long the chunk is, and which lanes begin a note in it.
#[derive(Clone, Copy)]
pub struct Chunk {
    pub length: usize,
    pub step: f32,
    pub fresh: U4
}

/// A value on its way to where the chunk ends.
#[derive(Clone, Copy)]
pub struct Line {value: F4, step: F4}

impl Line {
    /// The value after the next sample.
    #[inline(always)]
    pub fn next(&mut self) -> F4 {
        self.value = self.value + self.step;
        self.value
    }
}

impl Chunk {
    /// From where the value was, or right there in the lanes that begin.
    #[inline(always)]
    pub fn line(&self, last: &mut F4, to: F4) -> Line {
        let from = self.fresh.select(to, *last);
        *last = to;
        Line {value: from, step: (to - from) * F4::splat(self.step)}
    }

    #[inline(always)]
    pub fn between(&self, [from, to]: [f32; 2]) -> Line {
        Line {value: F4::splat(from), step: F4::splat((to - from) * self.step)}
    }
}

#[inline(always)]
pub fn exp2(value: F4) -> F4 {
    let whole = (value + F4::splat(0.5)).floor();
    let part = value - whole;
    let mut sum = F4::splat(1.540_353e-4);
    for factor in [1.333_355_8e-3, 9.618_129e-3, 5.550_410_9e-2, 0.240_226_5, 0.693_147_2, 1.0] {
        sum = sum * part + F4::splat(factor);
    }
    sum * whole.to_i32().add(U4::splat(127)).shl::<23>().as_f32()
}

/// How many times higher so many semitones are.
#[inline(always)]
pub fn semitones(value: F4) -> F4 {exp2(clamp(value * F4::splat(1.0 / 12.0), -40.0, 40.0))}

/// sin(pi x), x from -1 to 1.
#[inline(always)]
pub fn sin_pi(x: F4) -> F4 {
    let size = x.abs();
    let folded = size.min(F4::splat(1.0) - size);
    let square = folded * folded;
    let mut sum = F4::splat(-7.370_43e-3);
    for factor in [8.214_589e-2, -0.599_264_5, 2.550_164, -5.167_713, core::f32::consts::PI] {
        sum = sum * square + F4::splat(factor);
    }
    // the sign of x
    (sum * folded).bits().or(x.bits().and(0x8000_0000)).as_f32()
}

/// cos(pi x), x from -1 to 1.
#[inline(always)]
pub fn cos_pi(x: F4) -> F4 {sin_pi(F4::splat(0.5) - x.abs())}

/// tan(pi x), x from 0 to below a half.
#[inline(always)]
pub fn tan_pi(x: F4) -> F4 {sin_pi(x) / cos_pi(x)}

/// The curve of the original, exact up to about 5.
#[inline(always)]
pub fn tanh(x: F4) -> F4 {
    let square = x * x;
    let above = x * (F4::splat(135135.0) + square * (F4::splat(17325.0) + square * (F4::splat(378.0) + square)));
    let below = F4::splat(135135.0) + square * (F4::splat(62370.0) + square * (F4::splat(3150.0) + F4::splat(28.0) * square));
    above / below
}

#[inline(always)]
pub fn clamp(value: F4, min: f32, max: f32) -> F4 {value.max(F4::splat(min)).min(F4::splat(max))}

/// Random numbers, a row for each lane.
#[derive(Clone, Copy)]
pub struct Random(U4);

impl Random {
    pub fn new(seed: u32) -> Self {
        Self(U4::from([1, 2, 3, 4].map(|lane: u32| (seed * 4 + lane).wrapping_mul(0x9e37_79b1) | 1)))
    }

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
}

#[inline(always)]
fn xor(a: U4, b: U4) -> U4 {a.or(b).without(a.mask(b))}

/// The 9th order low-pass of the original at a third of its rate's half, in sections, each a sample at a time.
#[derive(Clone, Copy)]
pub struct Third([F4; 9]);

const SINGLE: f32 = 0.165_939_27;
const PAIRS: [(f32, f32); 4] = [(0.341_904_44, 0.058_576_917), (0.374_477_95, 0.159_428_61),
    (0.438_480_16, 0.357_587_03), (0.554_794_23, 0.717_709_33)];

impl Third {
    pub const fn new() -> Self {Self([ZERO; 9])}

    #[inline(always)]
    pub fn clear(&mut self, lanes: U4) {for value in &mut self.0 {*value = lanes.select(ZERO, *value)}}

    #[inline(always)]
    pub fn next(&mut self, input: F4) -> F4 {
        // each section lets a constant through as it is, half a sum at a time
        let scaled = input * F4::splat((1.0 + SINGLE) * 0.5);
        let mut value = scaled + self.0[0];
        self.0[0] = scaled - F4::splat(SINGLE) * value;
        for (index, (first, second)) in PAIRS.into_iter().enumerate() {
            let scaled = value * F4::splat((1.0 + first + second) * 0.25);
            let output = scaled + self.0[1 + index * 2];
            self.0[1 + index * 2] = scaled + scaled - F4::splat(first) * output + self.0[2 + index * 2];
            self.0[2 + index * 2] = scaled - F4::splat(second) * output;
            value = output;
        }
        value
    }
}

/// What is left of a distance after some samples, for the steps of a smoothed value.
#[derive(Clone, Copy)]
pub struct Fade([f32; CHUNK + 1]);

impl Fade {
    pub fn new(factor: f32) -> Self {
        let mut power = 1.0;
        Self(core::array::from_fn(|_| {
            let current = power;
            power *= factor;
            current
        }))
    }

    /// Moves the value closer to the target, and gives where it was and where it is.
    #[inline(always)]
    pub fn follow(&self, value: &mut f32, target: f32, length: usize) -> [f32; 2] {
        let from = *value;
        let distance = (from - target) * self.0[length];
        *value = if distance.abs() < 1e-9 {target} else {target + distance};
        [from, *value]
    }

    #[inline(always)]
    pub fn left(&self, length: usize) -> f32 {self.0[length]}
}
