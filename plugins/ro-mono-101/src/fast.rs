//! exp, tanh and ln in f64 without branches or tables, exact to a few units in the last place. The circuit solves
//! call them some ten million times a second, and written this way the compiler runs two at a time.

const INV_LN2: f64 = core::f64::consts::LOG2_E;
const LN2_HIGH: f64 = 6.931_471_803_691_238e-1;
const LN2_LOW: f64 = 1.908_214_929_270_587_7e-10;
const SHIFT: f64 = 6_755_399_441_055_744.0; // 1.5 * 2^52: adding it rounds to an integer in the low bits

// (e^r - 1, 2^k) with x = k ln 2 + r
#[inline(always)]
fn reduce(x: f64) -> (f64, f64) {
    let shifted = x * INV_LN2 + SHIFT;
    let k = shifted - SHIFT;
    let r = (x - k * LN2_HIGH) - k * LN2_LOW;
    let scale = f64::from_bits(shifted.to_bits().wrapping_add(1023) << 52);
    // the series from r^2 / 2 to r^12 / 12!, in pairs so that the additions do not wait for each other
    let r2 = r * r;
    let r4 = r2 * r2;
    let low = (0.5 + r * (1.0 / 6.0)) + r2 * (1.0 / 24.0 + r * (1.0 / 120.0));
    let middle = (1.0 / 720.0 + r * (1.0 / 5_040.0)) + r2 * (1.0 / 40_320.0 + r * (1.0 / 362_880.0));
    let high = (1.0 / 3_628_800.0 + r * (1.0 / 39_916_800.0)) + r2 * (1.0 / 479_001_600.0);
    let p = low + r4 * (middle + r4 * high);
    (r + r2 * p, scale)
}

#[inline(always)]
fn bounded(x: f64, low: f64, high: f64) -> f64 {
    let x = if x < low {low} else {x};
    if x > high {high} else {x}
}

#[inline(always)]
pub fn exp(x: f64) -> f64 {
    let (p, scale) = reduce(bounded(x, -700.0, 700.0));
    scale + scale * p
}

#[inline(always)]
pub fn expm1(x: f64) -> f64 {
    let (p, scale) = reduce(bounded(x, -700.0, 700.0));
    scale * p + (scale - 1.0)
}

#[inline(always)]
pub fn tanh(x: f64) -> f64 {
    let e = expm1(bounded(2.0 * x, -40.0, 40.0));
    e / (e + 2.0)
}

// ln((1 + s) / (1 - s)) for |s| < 0.18
#[inline(always)]
fn log_ratio(s: f64) -> f64 {
    let q = s * s;
    let mut p = 1.0 / 21.0;
    p = p * q + 1.0 / 19.0;
    p = p * q + 1.0 / 17.0;
    p = p * q + 1.0 / 15.0;
    p = p * q + 1.0 / 13.0;
    p = p * q + 1.0 / 11.0;
    p = p * q + 1.0 / 9.0;
    p = p * q + 1.0 / 7.0;
    p = p * q + 1.0 / 5.0;
    p = p * q + 1.0 / 3.0;
    2.0 * (s + s * q * p)
}

/// for normal positive numbers
#[inline(always)]
pub fn ln(x: f64) -> f64 {
    const HALF_ROOT: u64 = 0x3fe6_a09e_667f_3bcd; // the bits of sqrt(1/2)
    let offset = x.to_bits().wrapping_sub(HALF_ROOT) as i64 >> 52;
    let mantissa = f64::from_bits(x.to_bits().wrapping_sub((offset as u64) << 52));
    let k = offset as f64;
    k * LN2_HIGH + (k * LN2_LOW + log_ratio((mantissa - 1.0) / (mantissa + 1.0)))
}

/// ln(1 + x) for x > -1
#[inline(always)]
pub fn ln1p(x: f64) -> f64 {
    if x > -0.25 && x < 0.4 {log_ratio(x / (2.0 + x))} else {ln(1.0 + x)}
}

#[inline(always)]
pub fn pow(base: f64, exponent: f64) -> f64 {exp(exponent * ln(base))}

/// for |x| below 1.5, through half the angle
#[inline(always)]
pub fn tan(x: f64) -> f64 {
    let y = 0.5 * x;
    let q = y * y;
    let sin = y * (1.0 + q * (-1.0 / 6.0 + q * (1.0 / 120.0 + q * (-1.0 / 5_040.0 + q * (1.0 / 362_880.0
        + q * (-1.0 / 39_916_800.0 + q * (1.0 / 6_227_020_800.0 - q * (1.0 / 1_307_674_368_000.0))))))));
    let cos = 1.0 + q * (-0.5 + q * (1.0 / 24.0 + q * (-1.0 / 720.0 + q * (1.0 / 40_320.0
        + q * (-1.0 / 3_628_800.0 + q * (1.0 / 479_001_600.0 - q * (1.0 / 87_178_291_200.0)))))));
    2.0 * sin * cos / (cos * cos - sin * sin)
}

/// libm computes the root step by step in wasm, the instruction is only within reach through SIMD
#[cfg(target_arch = "wasm32")]
#[inline(always)]
pub fn sqrt4(x: [f64; 4]) -> [f64; 4] {
    use core::arch::wasm32::{f64x2, f64x2_extract_lane, f64x2_sqrt};
    let (a, b) = (f64x2_sqrt(f64x2(x[0], x[1])), f64x2_sqrt(f64x2(x[2], x[3])));
    [f64x2_extract_lane::<0>(a), f64x2_extract_lane::<1>(a), f64x2_extract_lane::<0>(b), f64x2_extract_lane::<1>(b)]
}

#[cfg(not(target_arch = "wasm32"))]
#[inline(always)]
pub fn sqrt4(x: [f64; 4]) -> [f64; 4] {x.map(f64::sqrt)}

#[inline(always)]
pub fn sqrt(x: f64) -> f64 {sqrt4([x; 4])[0]}
