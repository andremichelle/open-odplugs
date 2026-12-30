//! The curves of the original. Its exponential is a table with straight lines between the entries, 60 an octave.
use crate::simd::{F4, U4};

pub const ENTRIES: usize = 2401;
/// Each entry with the way to the next.
pub type Table = [[f32; 2]; ENTRIES];

pub fn fill(table: &mut Table) {
    table[0][0] = libm::powf(2.0, -20.0);
    for index in 1..ENTRIES {
        table[index][0] = libm::powf(2.0, (index as f32 - 1200.0) / 60.0);
        table[index - 1][1] = table[index][0] - table[index - 1][0];
    }
    table[ENTRIES - 1][1] = 0.0;
}

fn exponential(table: &Table, x: f32) -> f32 {
    let index = x as i32;
    if index < 0 {return 0.0}
    if index as usize >= ENTRIES - 1 {return table[ENTRIES - 1][0]}
    let [value, slope] = table[index as usize];
    value + (x - index as f32) * slope
}

/// The frequency of a pitch in semitones.
pub fn frequency(table: &Table, pitch: f32) -> f32 {exponential(table, pitch * 5.0 + 1381.88158)}
/// Steps a second of an envelope, 1000 at 0 and a tenth of it for each 20 more.
pub fn speed(table: &Table, time: f32) -> f32 {exponential(table, 1797.94705708 - time * 9.96578428466)}
pub fn decibels(table: &Table, value: f32) -> f32 {exponential(table, value * 9.96578428466 + 1200.0)}
pub fn natural(table: &Table, value: f32) -> f32 {exponential(table, value * 86.56170245334 + 1200.0)}

#[inline(always)]
pub fn frequencies(table: &Table, pitch: F4) -> F4 {
    let x = pitch * F4::splat(5.0) + F4::splat(1381.88158);
    // beyond the last entry its slope of 0 holds the value, below the first there is silence
    let index = x.min(F4::splat((ENTRIES - 1) as f32)).max(F4::splat(-1.0)).to_i32();
    let (value, slope) = U4::pairs(index, table);
    let inside = x.above(F4::splat(-1.0));
    inside.keep(value + (x - index.signed()) * slope)
}

/// The tangent, for 0 to 1.5.
#[inline(always)]
pub fn tangent(x: F4) -> F4 {
    let a = ((x * F4::splat(-0.0896638) + F4::splat(0.0388452)) * x + F4::splat(1.00005)) * x;
    let b = (x * F4::splat(-0.430871) + F4::splat(0.0404318)) * x + F4::splat(1.0);
    a / b
}

/// The hyperbolic tangent as the original's plain filter has it.
#[inline(always)]
pub fn saturate(x: F4) -> F4 {
    let end = F4::splat(4.9717869);
    let x = x.min(end).max(F4::splat(0.0) - end);
    let square = x * x;
    let a = (((square + F4::splat(378.0)) * square + F4::splat(17325.0)) * square + F4::splat(135135.0)) * x;
    let b = ((square * F4::splat(28.0) + F4::splat(3150.0)) * square + F4::splat(62370.0)) * square + F4::splat(135135.0);
    a / b
}

/// e to the power of minus twice the value, which must not be negative.
#[inline(always)]
fn decay(x: F4) -> F4 {
    let x = (x * F4::splat(-2.0 * core::f32::consts::LOG2_E)).max(F4::splat(-60.0));
    let whole = (x + F4::splat(0.5)).floor();
    let part = x - whole;
    let power = ((((part * F4::splat(0.00134004322) + F4::splat(0.0096760371)) * part + F4::splat(0.0555032721)) * part + F4::splat(0.240221074)) * part
        + F4::splat(0.693147207)) * part + F4::splat(1.0);
    whole.to_i32().add(U4::splat(127)).shl::<23>().as_f32() * power
}

/// The hyperbolic tangent averaged on the way from the last value to this one, which keeps aliasing low.
/// `last` holds the last value and `area` the logarithm of its hyperbolic cosine.
#[inline(always)]
pub fn smooth_saturate(x: F4, last: &mut F4, area: &mut F4) -> F4 {
    let absolute = x.abs();
    let t = decay(absolute);
    let logarithm = (((((((t * F4::splat(-0.00615147096) + F4::splat(0.0348497125)) * t + F4::splat(-0.093252039)) * t + F4::splat(0.165822753)) * t
        + F4::splat(-0.23982616)) * t + F4::splat(0.331548617)) * t + F4::splat(-0.499838562)) * t + F4::splat(0.999994272)) * t;
    let now = absolute - F4::splat(core::f32::consts::LN_2) + logarithm;
    let step = x - *last;
    // too small a step has no exact slope
    let small = F4::splat(0.001).above(step.abs());
    let slope = (now - *area) / small.select(F4::splat(1.0), step);
    let middle = (x + *last) * F4::splat(0.5);
    let result = if small.any() {small.select(saturate(middle), slope)} else {slope};
    *last = x;
    *area = now;
    result
}
