//! Four voices at a time. Native builds, for the tests, use plain arrays.
#[cfg(target_arch = "wasm32")]
mod lanes {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct F4(v128);

    /// All bits of a lane set, or none.
    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct Mask(v128);

    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct Random(v128);

    impl F4 {
        #[inline(always)]
        pub const fn splat(value: f32) -> Self {Self(f32x4(value, value, value, value))}
        #[inline(always)]
        pub fn from([a, b, c, d]: [f32; 4]) -> Self {Self(f32x4(a, b, c, d))}
        #[inline(always)]
        pub fn array(self) -> [f32; 4] {
            [f32x4_extract_lane::<0>(self.0), f32x4_extract_lane::<1>(self.0), f32x4_extract_lane::<2>(self.0), f32x4_extract_lane::<3>(self.0)]
        }
        #[inline(always)]
        pub fn above(self, other: Self) -> Mask {Mask(f32x4_gt(self.0, other.0))}
        #[inline(always)]
        pub fn reaches(self, other: Self) -> Mask {Mask(f32x4_ge(self.0, other.0))}
        #[inline(always)]
        pub fn abs(self) -> Self {Self(f32x4_abs(self.0))}
        #[inline(always)]
        pub fn floor(self) -> Self {Self(f32x4_floor(self.0))}
        #[inline(always)]
        pub fn max(self, other: Self) -> Self {Self(f32x4_pmax(self.0, other.0))}
        #[inline(always)]
        pub fn min(self, other: Self) -> Self {Self(f32x4_pmin(self.0, other.0))}
        /// 2 to the power of a whole number from -126 to 127.
        #[inline(always)]
        pub fn exponent(self) -> Self {Self(i32x4_shl(i32x4_add(i32x4_trunc_sat_f32x4(self.0), i32x4_splat(127)), 23))}
    }

    impl Mask {
        #[inline(always)]
        pub fn from(lanes: [bool; 4]) -> Self {
            let [a, b, c, d] = lanes.map(|lane| -(lane as i32));
            Self(i32x4(a, b, c, d))
        }
        #[inline(always)]
        pub fn bits(self) -> u8 {i32x4_bitmask(self.0)}
        #[inline(always)]
        pub fn and(self, other: Self) -> Self {Self(v128_and(self.0, other.0))}
        #[inline(always)]
        pub fn or(self, other: Self) -> Self {Self(v128_or(self.0, other.0))}
        /// Where `self` is set and `other` is not.
        #[inline(always)]
        pub fn without(self, other: Self) -> Self {Self(v128_andnot(self.0, other.0))}
        #[inline(always)]
        pub fn select(self, yes: F4, no: F4) -> F4 {F4(v128_bitselect(yes.0, no.0, self.0))}
    }

    impl Random {
        #[inline(always)]
        pub fn from([a, b, c, d]: [u32; 4]) -> Self {Self(u32x4(a, b, c, d))}
        #[inline(always)]
        pub fn array(self) -> [u32; 4] {
            [u32x4_extract_lane::<0>(self.0), u32x4_extract_lane::<1>(self.0), u32x4_extract_lane::<2>(self.0), u32x4_extract_lane::<3>(self.0)]
        }
        /// From 0 up to 1.
        #[inline(always)]
        pub fn next(&mut self) -> F4 {
            self.0 = v128_xor(self.0, i32x4_shl(self.0, 13));
            self.0 = v128_xor(self.0, u32x4_shr(self.0, 17));
            self.0 = v128_xor(self.0, i32x4_shl(self.0, 5));
            F4(f32x4_mul(f32x4_convert_u32x4(u32x4_shr(self.0, 8)), f32x4_splat(1.0 / 16_777_216.0)))
        }
    }

    macro_rules! op {
        ($($name:ident $method:ident $function:ident),*) => {$(
            impl core::ops::$name for F4 {
                type Output = Self;
                #[inline(always)]
                fn $method(self, other: Self) -> Self {Self($function(self.0, other.0))}
            }
        )*}
    }
    op!(Add add f32x4_add, Sub sub f32x4_sub, Mul mul f32x4_mul, Div div f32x4_div);
}

#[cfg(not(target_arch = "wasm32"))]
mod lanes {
    use core::array::from_fn;

    #[derive(Clone, Copy)]
    pub struct F4([f32; 4]);
    #[derive(Clone, Copy)]
    pub struct Mask([bool; 4]);
    #[derive(Clone, Copy)]
    pub struct Random([u32; 4]);

    impl F4 {
        pub const fn splat(value: f32) -> Self {Self([value; 4])}
        pub fn from(values: [f32; 4]) -> Self {Self(values)}
        pub fn array(self) -> [f32; 4] {self.0}
        pub fn above(self, other: Self) -> Mask {Mask(from_fn(|lane| self.0[lane] > other.0[lane]))}
        pub fn reaches(self, other: Self) -> Mask {Mask(from_fn(|lane| self.0[lane] >= other.0[lane]))}
        pub fn abs(self) -> Self {Self(self.0.map(f32::abs))}
        pub fn floor(self) -> Self {Self(self.0.map(f32::floor))}
        pub fn max(self, other: Self) -> Self {Self(from_fn(|lane| if self.0[lane] < other.0[lane] {other.0[lane]} else {self.0[lane]}))}
        pub fn min(self, other: Self) -> Self {Self(from_fn(|lane| if other.0[lane] < self.0[lane] {other.0[lane]} else {self.0[lane]}))}
        pub fn exponent(self) -> Self {Self(self.0.map(|value| f32::from_bits(((value as i32 + 127) << 23) as u32)))}
    }

    impl Mask {
        pub fn from(lanes: [bool; 4]) -> Self {Self(lanes)}
        pub fn bits(self) -> u8 {(0..4).fold(0, |bits, lane| bits | (self.0[lane] as u8) << lane)}
        pub fn and(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] && other.0[lane]))}
        pub fn or(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] || other.0[lane]))}
        pub fn without(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] && !other.0[lane]))}
        pub fn select(self, yes: F4, no: F4) -> F4 {F4(from_fn(|lane| if self.0[lane] {yes.0[lane]} else {no.0[lane]}))}
    }

    impl Random {
        pub fn from(seeds: [u32; 4]) -> Self {Self(seeds)}
        pub fn array(self) -> [u32; 4] {self.0}
        pub fn next(&mut self) -> F4 {
            for seed in &mut self.0 {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 17;
                *seed ^= *seed << 5;
            }
            F4(self.0.map(|seed| (seed >> 8) as f32 * (1.0 / 16_777_216.0)))
        }
    }

    macro_rules! op {
        ($($name:ident $method:ident $sign:tt),*) => {$(
            impl core::ops::$name for F4 {
                type Output = Self;
                fn $method(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] $sign other.0[lane]))}
            }
        )*}
    }
    op!(Add add +, Sub sub -, Mul mul *, Div div /);
}

pub use lanes::{Mask, Random, F4};

pub const ZERO: F4 = F4::splat(0.0);
pub const ONE: F4 = F4::splat(1.0);

macro_rules! scalar {
    ($($name:ident $method:ident $sign:tt),*) => {$(
        impl core::ops::$name<f32> for F4 {
            type Output = F4;
            #[inline(always)]
            fn $method(self, other: f32) -> F4 {self $sign F4::splat(other)}
        }
    )*}
}
scalar!(Add add +, Sub sub -, Mul mul *);

impl core::ops::Neg for F4 {
    type Output = F4;
    #[inline(always)]
    fn neg(self) -> F4 {ZERO - self}
}

impl F4 {
    #[inline(always)]
    pub fn with(self, lane: usize, value: f32) -> Self {
        let mut values = self.array();
        values[lane] = value;
        Self::from(values)
    }
    #[inline(always)]
    pub fn sum(self) -> f32 {
        let [a, b, c, d] = self.array();
        (a + b) + (c + d)
    }
    #[inline(always)]
    pub fn clamp(self, min: f32, max: f32) -> Self {self.max(F4::splat(min)).min(F4::splat(max))}
    #[inline(always)]
    pub fn fract(self) -> Self {self - self.floor()}
    /// Keeps a value within the range of a signal, what is no number becomes 0.
    #[inline(always)]
    pub fn tame(self) -> Self {self.abs().reaches(ZERO).select(self.clamp(-1.0e4, 1.0e4), ZERO)}
}

/// 2^x, exact to about 1e-7 of its value.
#[inline(always)]
pub fn exp2(x: F4) -> F4 {
    let x = x.clamp(-60.0, 60.0);
    let whole = x.floor();
    let t = x - whole;
    let value = ONE + t * (t * (t * (t * (t * (t * 0.000_154_0 + 0.001_333_4) + 0.009_618_1) + 0.055_504_1) + 0.240_226_5) + 0.693_147_2);
    value * whole.exponent()
}

/// sin(2 pi x) for any x.
#[inline(always)]
pub fn sine(x: F4) -> F4 {
    let x = x.fract() - 0.5;
    let half = x.above(ZERO).select(F4::splat(0.5), F4::splat(-0.5));
    let y = x.abs().above(F4::splat(0.25)).select(half - x, x);
    let z = y * y;
    y * (z * (z * (z * (z * -42.0 + 76.705_8) - 81.605_2) + 41.341_69) - 6.283_185)
}

/// tan(pi x) from 0 to 0.45.
#[inline(always)]
pub fn tan(x: F4) -> F4 {sine(x * 0.5) / sine(x * 0.5 + 0.25)}

#[inline(always)]
pub fn tanh(x: F4) -> F4 {
    let x = x.clamp(-3.0, 3.0);
    let z = x * x;
    x * (z + 27.0) / (z * 9.0 + 27.0)
}
