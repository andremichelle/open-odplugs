//! Four floats at a time, from Xenon. Native builds, for the tests, use plain arrays.
#[cfg(target_arch = "wasm32")]
mod lanes {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct F4(v128);

    impl F4 {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {Self(f32x4_splat(value))}

        #[inline(always)]
        pub fn from([a, b, c, d]: [f32; 4]) -> Self {Self(f32x4(a, b, c, d))}

        /// The first four values, there must be as many.
        #[inline(always)]
        pub fn load(values: &[f32]) -> Self {
            assert!(values.len() >= 4);
            // SAFETY: checked above
            Self(unsafe { v128_load(values.as_ptr() as *const v128) })
        }

        #[inline(always)]
        pub fn store(self, target: &mut [f32]) {
            assert!(target.len() >= 4);
            // SAFETY: checked above
            unsafe { v128_store(target.as_mut_ptr() as *mut v128, self.0) }
        }

        #[inline(always)]
        pub fn add(self, other: Self) -> Self {Self(f32x4_add(self.0, other.0))}

        #[inline(always)]
        pub fn sub(self, other: Self) -> Self {Self(f32x4_sub(self.0, other.0))}

        #[inline(always)]
        pub fn mul(self, other: Self) -> Self {Self(f32x4_mul(self.0, other.0))}

        #[inline(always)]
        pub fn min(self, other: Self) -> Self {Self(f32x4_pmin(self.0, other.0))}

        /// Fractions of 1 in 32 bits.
        #[inline(always)]
        pub fn fractions([a, b, c, d]: [u32; 4]) -> Self {
            let bits = u32x4_shr(u32x4(a, b, c, d), 8);
            Self(f32x4_mul(f32x4_convert_i32x4(bits), f32x4_splat(1.0 / 16777216.0)))
        }

        /// 16 bit samples as floats.
        #[inline(always)]
        pub fn load_i16(values: &[i16]) -> Self {
            assert!(values.len() >= 4);
            // SAFETY: checked above
            let wide = unsafe { i32x4_load_extend_i16x4(values.as_ptr()) };
            Self(f32x4_mul(f32x4_convert_i32x4(wide), f32x4_splat(1.0 / 32768.0)))
        }

        /// Every second of eight values: the even and the odd ones.
        #[inline(always)]
        pub fn halves(first: Self, second: Self) -> [Self; 2] {
            [Self(i32x4_shuffle::<0, 2, 4, 6>(first.0, second.0)), Self(i32x4_shuffle::<1, 3, 5, 7>(first.0, second.0))]
        }

        #[inline(always)]
        pub fn sum(self) -> f32 {
            f32x4_extract_lane::<0>(self.0) + f32x4_extract_lane::<1>(self.0) + f32x4_extract_lane::<2>(self.0) + f32x4_extract_lane::<3>(self.0)
        }

        #[inline(always)]
        pub fn max(self, other: Self) -> Self {Self(f32x4_pmax(self.0, other.0))}

        #[inline(always)]
        pub fn transpose([a, b, c, d]: [Self; 4]) -> [Self; 4] {
            let (ab, cd) = (i32x4_shuffle::<0, 4, 1, 5>(a.0, b.0), i32x4_shuffle::<0, 4, 1, 5>(c.0, d.0));
            let (ef, gh) = (i32x4_shuffle::<2, 6, 3, 7>(a.0, b.0), i32x4_shuffle::<2, 6, 3, 7>(c.0, d.0));
            [Self(i64x2_shuffle::<0, 2>(ab, cd)), Self(i64x2_shuffle::<1, 3>(ab, cd)),
                Self(i64x2_shuffle::<0, 2>(ef, gh)), Self(i64x2_shuffle::<1, 3>(ef, gh))]
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod lanes {
    use core::array::from_fn;

    #[derive(Clone, Copy)]
    pub struct F4([f32; 4]);

    impl F4 {
        pub fn splat(value: f32) -> Self {Self([value; 4])}
        pub fn from(values: [f32; 4]) -> Self {Self(values)}
        pub fn load(values: &[f32]) -> Self {Self(from_fn(|lane| values[lane]))}
        pub fn store(self, target: &mut [f32]) {target[..4].copy_from_slice(&self.0)}
        pub fn add(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] + other.0[lane]))}
        pub fn sub(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] - other.0[lane]))}
        pub fn mul(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] * other.0[lane]))}
        pub fn min(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].min(other.0[lane])))}
        pub fn fractions(bits: [u32; 4]) -> Self {Self(bits.map(|bits| (bits >> 8) as f32 / 16777216.0))}
        pub fn load_i16(values: &[i16]) -> Self {Self(from_fn(|lane| values[lane] as f32 / 32768.0))}
        pub fn halves(first: Self, second: Self) -> [Self; 2] {
            from_fn(|odd| Self([first.0[odd], first.0[odd + 2], second.0[odd], second.0[odd + 2]]))
        }
        pub fn sum(self) -> f32 {self.0.iter().sum()}
        pub fn max(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].max(other.0[lane])))}
        pub fn transpose(rows: [Self; 4]) -> [Self; 4] {from_fn(|row| Self(from_fn(|lane| rows[lane].0[row])))}
    }
}

pub use lanes::F4;

/// The formats a sample is stored in.
pub trait Stored: math::Pcm {
    fn four(values: &[Self]) -> F4;
}

impl Stored for f32 {
    #[inline(always)]
    fn four(values: &[f32]) -> F4 {F4::load(values)}
}

impl Stored for i16 {
    #[inline(always)]
    fn four(values: &[i16]) -> F4 {F4::load_i16(values)}
}
