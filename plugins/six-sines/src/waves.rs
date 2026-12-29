//! The waveforms as curves of the third degree, 1024 to a cycle.
use crate::functions::sin_pi;
use crate::simd::{F4, U4};
use core::f64::consts::PI;
use libm::{cos, pow, sin};

/// The choices, and three as version 1.2 had them.
pub const WAVES: usize = CHOICES + 3;
const CHOICES: usize = 21;
const PIECES: usize = 1024;
const TAU: f64 = 2.0 * PI;

pub const SINE: usize = 0;
const SQUARISH: usize = 2;
const SAWISH: usize = 3;
pub const HANN: usize = 17;
pub const BLACKMAN_HARRIS: usize = 18;
pub const TUKEY: usize = 20;

/// The factors of 1, x, x^2 and x^3 for each piece.
pub type Wave = [[f32; 4]; PIECES];

/// Where a choice's table stands.
pub fn table(wave: usize, legacy: bool) -> usize {
    match wave {
        SQUARISH if legacy => CHOICES,
        SAWISH if legacy => CHOICES + 1,
        BLACKMAN_HARRIS if legacy => CHOICES + 2,
        _ => wave.min(CHOICES - 1)
    }
}

/// Waves that the original holds free of an offset in the mix.
pub fn has_offset(wave: usize) -> bool {matches!(wave, 7 | 8 | 11 | 12 | 14 | 16)}

/// The slopes that version 1.2 had, with the values of today.
fn curve_before(wave: usize, x: f64, quarter: usize) -> (f64, f64) {
    let (value, slope) = curve(wave, x, quarter);
    match wave {
        SQUARISH => {
            const EDGE: f64 = 1.0 / 32.0;
            let edge = |times: f64| 8.0 * TAU * cos(TAU * times * x);
            if x <= EDGE || x > 1.0 - EDGE {(value, edge(4.0))} else if x > 0.5 - EDGE && x < 0.5 + EDGE {(value, edge(8.0))} else {(value, 0.0)}
        }
        SAWISH => {
            // the change of the blend was as good as none
            let amount = sin(PI * (32.0 * pow(x - 0.5, 6.0) + 0.5));
            let slope = 3.0 * TAU * cos(3.0 * TAU * x);
            (value, -(slope + amount * (-2.0 - slope)))
        }
        _ => (value, -slope)
    }
}

/// The value and the slope at `x` of the cycle, in its quarter `quarter`: a corner has one slope on either side.
fn curve(wave: usize, x: f64, quarter: usize) -> (f64, f64) {
    let s = |times: f64| sin(times * TAU * x);
    let c = |times: f64| cos(times * TAU * x);
    // a bump of (1 - cos) / 2, `times` in a cycle
    let bump = |times: f64| (0.5 * (1.0 - c(times)), 0.5 * times * TAU * s(times));
    let signed = |(value, slope): (f64, f64), sign: f64| (value * sign, slope * sign);
    // half of a spike and the other half of it
    let spike = |times: f64, falls: bool| if falls {(1.0 + c(times), -times * TAU * s(times))} else {(1.0 - c(times), times * TAU * s(times))};
    let eighth = quarter * 2 + (x > quarter as f64 * 0.25 + 0.125) as usize;
    match wave {
        SINE => (s(1.0), TAU * c(1.0)),
        1 => (pow(s(1.0), 5.0), 5.0 * TAU * pow(s(1.0), 4.0) * c(1.0)),
        2 => {
            const EDGE: f64 = 1.0 / 32.0;
            if x <= EDGE || x > 1.0 - EDGE {
                (s(8.0), 8.0 * TAU * c(8.0))
            } else if x <= 0.5 - EDGE {
                (1.0, 0.0)
            } else if x < 0.5 + EDGE {
                (-s(8.0), -8.0 * TAU * c(8.0))
            } else {
                (-1.0, 0.0)
            }
        }
        3 => {
            let line = 1.0 - 2.0 * x;
            let blend = |x: f64| sin(PI * (32.0 * pow(x - 0.5, 6.0) + 0.5));
            let (b, db, amount) = (s(3.0), 3.0 * TAU * c(3.0), blend(x));
            let slope = (blend(x + 1e-5) - blend(x - 1e-5)) / 2e-5;
            (-(b + amount * (line - b)), -(db + slope * (line - b) + amount * (-2.0 - db)))
        }
        4 => match quarter {
            0 => (4.0 * x, 4.0),
            3 => (4.0 * x - 4.0, 4.0),
            _ => (2.0 - 4.0 * x, -4.0)
        },
        5 => {
            let z = 2.0 * x - 1.0;
            (sin(TAU * z * z * z), 6.0 * TAU * z * z * cos(TAU * z * z * z))
        }
        6 => signed(bump(2.0), if quarter < 2 {1.0} else {-1.0}),
        7 if quarter < 2 => (s(1.0), TAU * c(1.0)),
        8 if quarter < 2 => bump(2.0),
        9 if quarter < 2 => (s(2.0), 2.0 * TAU * c(2.0)),
        10 if quarter < 2 => signed(bump(4.0), if quarter == 0 {1.0} else {-1.0}),
        11 if quarter < 2 => signed((s(2.0), 2.0 * TAU * c(2.0)), if quarter == 0 {1.0} else {-1.0}),
        12 if quarter < 2 => bump(4.0),
        13 => signed(match quarter {0 | 3 => spike(1.0, false), _ => spike(1.0, true)}, if quarter < 2 {1.0} else {-1.0}),
        14 if quarter < 2 => spike(1.0, quarter == 1),
        15 if quarter < 2 => signed(spike(2.0, matches!(eighth, 1 | 2)), if quarter == 0 {1.0} else {-1.0}),
        16 if quarter < 2 => spike(2.0, matches!(eighth, 1 | 2)),
        HANN => bump(1.0),
        BLACKMAN_HARRIS => blackman_harris(x),
        19 if quarter < 2 => {
            let (value, slope) = blackman_harris(2.0 * x);
            (value, 2.0 * slope)
        }
        TUKEY => {
            const WIDTH: f64 = 0.15;
            let (x, sign) = if quarter < 2 {(x, 1.0)} else {(1.0 - x, -1.0)};
            if x < WIDTH / 2.0 {
                (0.5 * (1.0 - cos(TAU * x / WIDTH)), sign * PI * sin(TAU * x / WIDTH) / WIDTH)
            } else {
                (1.0, 0.0)
            }
        }
        _ => (0.0, 0.0)
    }
}

fn blackman_harris(x: f64) -> (f64, f64) {
    let factors = [0.35875, -0.48829, 0.14128, -0.01168, 0.00196];
    let mut sum = (0.0, 0.0);
    for (index, factor) in factors.into_iter().enumerate() {
        let turns = index as f64 * TAU;
        sum.0 += factor * cos(turns * x);
        sum.1 -= factor * turns * sin(turns * x);
    }
    sum
}

pub fn fill(waves: &mut [Wave; WAVES]) {
    for (index, wave) in waves.iter_mut().enumerate() {
        for (piece, factors) in wave.iter_mut().enumerate() {
            let width = 1.0 / PIECES as f64;
            let quarter = piece / (PIECES / 4);
            let at = |piece: usize| {
                let x = piece as f64 * width;
                if index < CHOICES {curve(index, x, quarter)} else {curve_before([SQUARISH, SAWISH, BLACKMAN_HARRIS][index - CHOICES], x, quarter)}
            };
            let ((v0, d0), (v1, d1)) = (at(piece), at(piece + 1));
            let (d0, d1) = (d0 * width, d1 * width);
            *factors = [v0, d0, 3.0 * (v1 - v0) - 2.0 * d0 - d1, 2.0 * (v0 - v1) + d0 + d1].map(|value| value as f32);
        }
    }
}

/// The wave at a phase of 26 bits, higher bits are whole cycles.
#[inline(always)]
pub fn sine(phase: U4) -> F4 {sin_pi(phase.shl::<6>().signed() * F4::splat(1.0 / 2147483648.0))}

#[inline(always)]
pub fn read(wave: &Wave, phase: U4) -> F4 {
    let rows = phase.shr::<16>().and(PIECES as u32 - 1).array().map(|piece| F4::load(&wave[piece as usize & (PIECES - 1)]));
    let [a, b, c, d] = F4::transpose(rows);
    let part = phase.and(0xffff).signed() * F4::splat(1.0 / 65536.0);
    ((d * part + c) * part + b) * part + a
}
