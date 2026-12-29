//! Four values at a time. Native builds, for the tests, use plain arrays.
#[cfg(target_arch = "wasm32")]
mod lanes {
    use core::arch::wasm32::*;

    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct F4(v128);

    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct U4(v128);

    impl F4 {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {Self(f32x4_splat(value))}

        #[inline(always)]
        pub fn from([a, b, c, d]: [f32; 4]) -> Self {Self(f32x4(a, b, c, d))}

        #[inline(always)]
        pub fn array(self) -> [f32; 4] {
            [f32x4_extract_lane::<0>(self.0), f32x4_extract_lane::<1>(self.0), f32x4_extract_lane::<2>(self.0), f32x4_extract_lane::<3>(self.0)]
        }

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
        pub fn above(self, other: Self) -> U4 {U4(f32x4_gt(self.0, other.0))}

        #[inline(always)]
        pub fn reaches(self, other: Self) -> U4 {U4(f32x4_ge(self.0, other.0))}

        #[inline(always)]
        pub fn bits(self) -> U4 {U4(self.0)}

        #[inline(always)]
        pub fn abs(self) -> Self {Self(f32x4_abs(self.0))}

        #[inline(always)]
        pub fn floor(self) -> Self {Self(f32x4_floor(self.0))}

        #[inline(always)]
        pub fn max(self, other: Self) -> Self {Self(f32x4_pmax(self.0, other.0))}

        #[inline(always)]
        pub fn min(self, other: Self) -> Self {Self(f32x4_pmin(self.0, other.0))}

        /// The nearest whole number below, held to what 32 bits without a sign can hold.
        #[inline(always)]
        pub fn to_u32(self) -> U4 {U4(u32x4_trunc_sat_f32x4(self.0))}

        #[inline(always)]
        pub fn to_i32(self) -> U4 {U4(i32x4_trunc_sat_f32x4(self.0))}

        #[inline(always)]
        pub fn transpose([a, b, c, d]: [Self; 4]) -> [Self; 4] {
            let (ab, cd) = (i32x4_shuffle::<0, 4, 1, 5>(a.0, b.0), i32x4_shuffle::<0, 4, 1, 5>(c.0, d.0));
            let (ef, gh) = (i32x4_shuffle::<2, 6, 3, 7>(a.0, b.0), i32x4_shuffle::<2, 6, 3, 7>(c.0, d.0));
            [Self(i64x2_shuffle::<0, 2>(ab, cd)), Self(i64x2_shuffle::<1, 3>(ab, cd)),
                Self(i64x2_shuffle::<0, 2>(ef, gh)), Self(i64x2_shuffle::<1, 3>(ef, gh))]
        }

    }

    impl U4 {
        #[inline(always)]
        pub fn splat(value: u32) -> Self {Self(u32x4_splat(value))}

        #[inline(always)]
        pub fn from([a, b, c, d]: [u32; 4]) -> Self {Self(u32x4(a, b, c, d))}

        #[inline(always)]
        pub fn array(self) -> [u32; 4] {
            [u32x4_extract_lane::<0>(self.0), u32x4_extract_lane::<1>(self.0), u32x4_extract_lane::<2>(self.0), u32x4_extract_lane::<3>(self.0)]
        }

        #[inline(always)]
        pub fn load(values: &[u32]) -> Self {
            assert!(values.len() >= 4);
            // SAFETY: checked above
            Self(unsafe { v128_load(values.as_ptr() as *const v128) })
        }

        #[inline(always)]
        pub fn store(self, target: &mut [u32]) {
            assert!(target.len() >= 4);
            // SAFETY: checked above
            unsafe { v128_store(target.as_mut_ptr() as *mut v128, self.0) }
        }

        #[inline(always)]
        pub fn add(self, other: Self) -> Self {Self(i32x4_add(self.0, other.0))}

        #[inline(always)]
        pub fn sub(self, other: Self) -> Self {Self(i32x4_sub(self.0, other.0))}

        #[inline(always)]
        pub fn mul(self, other: Self) -> Self {Self(i32x4_mul(self.0, other.0))}

        #[inline(always)]
        pub fn shl<const N: u32>(self) -> Self {Self(i32x4_shl(self.0, N))}

        /// Shifts right and keeps the sign.
        #[inline(always)]
        pub fn sar<const N: u32>(self) -> Self {Self(i32x4_shr(self.0, N))}

        #[inline(always)]
        pub fn or(self, other: Self) -> Self {Self(v128_or(self.0, other.0))}

        /// The bits of `self` where `other` has none.
        #[inline(always)]
        pub fn without(self, other: Self) -> Self {Self(v128_andnot(self.0, other.0))}

        #[inline(always)]
        pub fn any(self) -> bool {v128_any_true(self.0)}

        /// One bit a lane, that of its sign.
        #[inline(always)]
        pub fn lanes(self) -> u8 {i32x4_bitmask(self.0)}

        #[inline(always)]
        pub fn as_f32(self) -> F4 {F4(self.0)}

        /// The value where the mask is set, else 0.
        #[inline(always)]
        pub fn keep(self, value: F4) -> F4 {F4(v128_and(self.0, value.0))}

        #[inline(always)]
        pub fn shr<const N: u32>(self) -> Self {Self(u32x4_shr(self.0, N))}

        #[inline(always)]
        pub fn shr_by(self, count: u32) -> Self {Self(u32x4_shr(self.0, count))}

        #[inline(always)]
        pub fn and(self, mask: u32) -> Self {Self(v128_and(self.0, u32x4_splat(mask)))}

        #[inline(always)]
        pub fn to_f32(self) -> F4 {F4(f32x4_convert_u32x4(self.0))}

        #[inline(always)]
        pub fn signed(self) -> F4 {F4(f32x4_convert_i32x4(self.0))}

        /// The value at each index of a table and the one after it.
        #[inline(always)]
        pub fn pairs(self, table: &[f32]) -> (F4, F4) {
            let [a, b, c, d] = self.array().map(|index| index as usize);
            assert!(a.max(b).max(c).max(d) + 1 < table.len());
            let start = table.as_ptr();
            // SAFETY: checked above
            let (front, back) = unsafe {
                (v128_load64_lane::<1>(v128_load64_zero(start.add(a) as *const u64), start.add(b) as *const u64),
                    v128_load64_lane::<1>(v128_load64_zero(start.add(c) as *const u64), start.add(d) as *const u64))
            };
            (F4(i32x4_shuffle::<0, 2, 4, 6>(front, back)), F4(i32x4_shuffle::<1, 3, 5, 7>(front, back)))
        }

        /// All bits of a lane where it is below the other.
        #[inline(always)]
        pub fn below(self, other: Self) -> Self {Self(u32x4_lt(self.0, other.0))}

        #[inline(always)]
        pub fn select(self, yes: F4, no: F4) -> F4 {F4(v128_bitselect(yes.0, no.0, self.0))}

        #[inline(always)]
        pub fn mask(self, other: Self) -> Self {Self(v128_and(self.0, other.0))}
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
    pub struct U4([u32; 4]);

    impl F4 {
        pub fn splat(value: f32) -> Self {Self([value; 4])}
        pub fn from(values: [f32; 4]) -> Self {Self(values)}
        pub fn array(self) -> [f32; 4] {self.0}
        pub fn load(values: &[f32]) -> Self {Self(from_fn(|lane| values[lane]))}
        pub fn store(self, target: &mut [f32]) {target[..4].copy_from_slice(&self.0)}
        pub fn above(self, other: Self) -> U4 {U4(from_fn(|lane| if self.0[lane] > other.0[lane] {u32::MAX} else {0}))}
        pub fn reaches(self, other: Self) -> U4 {U4(from_fn(|lane| if self.0[lane] >= other.0[lane] {u32::MAX} else {0}))}
        pub fn bits(self) -> U4 {U4(self.0.map(f32::to_bits))}
        pub fn abs(self) -> Self {Self(self.0.map(f32::abs))}
        pub fn floor(self) -> Self {Self(self.0.map(f32::floor))}
        pub fn max(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].max(other.0[lane])))}
        pub fn min(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].min(other.0[lane])))}
        pub fn to_u32(self) -> U4 {U4(self.0.map(|value| value as u32))}
        pub fn to_i32(self) -> U4 {U4(self.0.map(|value| value as i32 as u32))}
        pub fn transpose(rows: [Self; 4]) -> [Self; 4] {from_fn(|row| Self(from_fn(|lane| rows[lane].0[row])))}
    }

    impl U4 {
        pub fn splat(value: u32) -> Self {Self([value; 4])}
        pub fn from(values: [u32; 4]) -> Self {Self(values)}
        pub fn array(self) -> [u32; 4] {self.0}
        pub fn load(values: &[u32]) -> Self {Self(from_fn(|lane| values[lane]))}
        pub fn store(self, target: &mut [u32]) {target[..4].copy_from_slice(&self.0)}
        pub fn add(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].wrapping_add(other.0[lane])))}
        pub fn sub(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].wrapping_sub(other.0[lane])))}
        pub fn mul(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane].wrapping_mul(other.0[lane])))}
        pub fn shl<const N: u32>(self) -> Self {Self(self.0.map(|value| value << N))}
        pub fn sar<const N: u32>(self) -> Self {Self(self.0.map(|value| (value as i32 >> N) as u32))}
        pub fn or(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] | other.0[lane]))}
        pub fn without(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] & !other.0[lane]))}
        pub fn any(self) -> bool {self.0.iter().any(|&value| value != 0)}
        pub fn lanes(self) -> u8 {(0..4).fold(0, |bits, lane| bits | ((self.0[lane] >> 31) as u8) << lane)}
        pub fn as_f32(self) -> F4 {F4(self.0.map(f32::from_bits))}
        pub fn keep(self, value: F4) -> F4 {F4(from_fn(|lane| f32::from_bits(self.0[lane] & value.0[lane].to_bits())))}
        pub fn shr<const N: u32>(self) -> Self {Self(self.0.map(|value| value >> N))}
        pub fn shr_by(self, count: u32) -> Self {Self(self.0.map(|value| value >> count))}
        pub fn and(self, mask: u32) -> Self {Self(self.0.map(|value| value & mask))}
        pub fn to_f32(self) -> F4 {F4(self.0.map(|value| value as f32))}
        pub fn signed(self) -> F4 {F4(self.0.map(|value| value as i32 as f32))}
        pub fn pairs(self, table: &[f32]) -> (F4, F4) {
            (F4(self.0.map(|index| table[index as usize])), F4(self.0.map(|index| table[index as usize + 1])))
        }
        pub fn below(self, other: Self) -> Self {Self(from_fn(|lane| if self.0[lane] < other.0[lane] {u32::MAX} else {0}))}
        pub fn select(self, yes: F4, no: F4) -> F4 {F4(from_fn(|lane| if self.0[lane] != 0 {yes.0[lane]} else {no.0[lane]}))}
        pub fn mask(self, other: Self) -> Self {Self(from_fn(|lane| self.0[lane] & other.0[lane]))}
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

pub use lanes::{F4, U4};

impl F4 {
    #[inline(always)]
    pub fn lane(self, lane: usize) -> f32 {self.array()[lane]}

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
}

impl From<f32> for F4 {
    #[inline(always)]
    fn from(value: f32) -> Self {Self::splat(value)}
}

impl U4 {
    #[inline(always)]
    pub fn choose(self, yes: Self, no: Self) -> Self {self.select(yes.as_f32(), no.as_f32()).bits()}
}

/// All bits of the lanes named by the lowest four bits.
#[inline(always)]
pub fn mask(lanes: u8) -> U4 {U4::from(core::array::from_fn(|lane| if lanes >> lane & 1 == 0 {0} else {u32::MAX}))}

/// The lanes whose bits are set.
pub fn each_lane(mut lanes: u8, mut action: impl FnMut(usize)) {
    while lanes != 0 {
        action(lanes.trailing_zeros() as usize);
        lanes &= lanes - 1;
    }
}
