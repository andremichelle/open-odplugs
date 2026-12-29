//! From the voices' sum to what is heard: filters, saturation, coarser samples, and the way down to the host's rate.
use crate::params::{main, MAIN};
use crate::patch::Patch;
use crate::simd::F4;
use crate::BLOCK;
use core::f64::consts::PI;
use libm::{cos, sin, sqrt, tanf};

/// The host's rate is divided to something near this, then multiplied.
const BASE: f32 = 46000.0;
/// Twice what the base is multiplied with.
const TIMES: [usize; 4] = [5, 6, 8, 10];
const PHASES: usize = 8;
const TAPS: usize = 1216;
const HISTORY: usize = TAPS + 512;

const LOW_PASSES: [f32; 6] = [0.0, 7500.0, 10000.0, 13000.0, 16000.0, 20000.0];
const HIGH_PASSES: [f32; 4] = [0.0, 10.0, 20.0, 50.0];
const RATES: [f32; 10] = [0.0, 12000.0, 16000.0, 18000.0, 20000.0, 22000.0, 24000.0, 28000.0, 32000.0, 48000.0];
const BITS: [f32; 4] = [0.0, 128.0, 2048.0, 32768.0];

const SECTIONS: usize = 8;

/// A Butterworth filter of twice as many poles as it has sections. Left and right are two lanes.
#[derive(Clone, Copy)]
struct Filter {on: bool, high: bool, count: usize, factors: [[f32; 4]; SECTIONS], state: [[F4; 2]; SECTIONS]}

impl Filter {
    fn set(&mut self, cutoff: f32, rate: f32, count: usize, high: bool) {
        let on = cutoff > 0.0;
        if on != self.on || high != self.high || count != self.count {self.state = [[F4::splat(0.0); 2]; SECTIONS]}
        (self.on, self.high, self.count) = (on, high, count);
        let g = tanf(core::f32::consts::PI * (cutoff / rate).min(0.49));
        for (index, factors) in self.factors[..count].iter_mut().enumerate() {
            let k = 2.0 * cos(PI * (2 * index + 1) as f64 / (4 * count) as f64) as f32;
            let a = 1.0 / (1.0 + g * (g + k));
            *factors = [k, a, g * a, g * g * a];
        }
    }

    fn process(&mut self, signal: &mut [F4; BLOCK]) {
        if !self.on {return}
        for ([first, second], factors) in self.state[..self.count].iter_mut().zip(&self.factors) {
            let [k, a1, a2, a3] = factors.map(F4::splat);
            for value in signal.iter_mut() {
                let rest = *value - *second;
                let band = a1 * *first + a2 * rest;
                let low = *second + a2 * *first + a3 * rest;
                *first = band + band - *first;
                *second = low + low - *second;
                *value = if self.high {*value - k * band - low} else {low};
            }
        }
    }
}

pub struct Output {
    times: usize,
    division: usize,
    resampler: usize,
    host: f32,
    pub rate: f32,
    // the samples still to come and those the filter needs, both sides
    history: [[f32; HISTORY]; 2],
    end: usize,
    place: usize,
    phase: usize,
    taps: usize,
    table: [[f32; TAPS]; PHASES],
    ultrasonic: Filter,
    before_rate: Filter,
    low: Filter,
    high: Filter,
    held: F4,
    clock: f32,
    /// Blocks since something sounded.
    quiet: u32
}

fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for index in 1..40 {
        term *= (x / (2 * index) as f64) * (x / (2 * index) as f64);
        sum += term;
    }
    sum
}

fn sinc(x: f64) -> f64 {if x.abs() < 1e-9 {1.0} else {sin(PI * x) / (PI * x)}}

impl Output {
    /// Whether the rate is another one now.
    pub fn choose(&mut self, host: f32, oversampling: usize, resampler: usize) -> bool {
        let division = libm::roundf(host / BASE).clamp(1.0, (PHASES / 2) as f32) as usize;
        let times = TIMES[oversampling.min(3)];
        if self.host == host && self.times == times && self.resampler == resampler {return false}
        (self.host, self.times, self.division, self.resampler) = (host, times, division, resampler);
        self.rate = host / division as f32 * times as f32 * 0.5;
        self.fill();
        self.clear();
        true
    }

    pub fn clear(&mut self) {
        for side in &mut self.history {side.fill(0.0)}
        for filter in [&mut self.ultrasonic, &mut self.before_rate, &mut self.low, &mut self.high] {filter.state = [[F4::splat(0.0); 2]; SECTIONS]}
        (self.end, self.place, self.phase, self.quiet) = (self.taps, 0, 0, u32::MAX);
        self.held = F4::splat(0.0);
    }

    fn fill(&mut self) {
        let phases = 2 * self.division;
        // samples of ours for one of the host's, all bands are in halves of the host's rate
        let ratio = self.times as f64 / phases as f64;
        // where it falls and over which width, as the original's three qualities do, and how deep
        let (cutoff, band, decibels) = match self.resampler {
            0 => (0.84, 0.31, 95.0),
            1 => (0.905, 0.155, 110.0),
            2 => (0.955, 0.065, 120.0),
            _ => (1.0, 0.0, 0.0)
        };
        let taps = match self.resampler {
            0..=2 => ((decibels - 8.0) / (2.285 * PI * band / ratio.max(1.0)) / 4.0 + 1.0) as usize * 4,
            3 => 8,
            _ => 4
        };
        self.taps = taps.min(TAPS);
        let taps = self.taps;
        let beta = 0.1102 * (decibels - 8.7);
        let half = taps as f64 / 2.0;
        for phase in 0..phases {
            let part = phase as f64 / phases as f64;
            let row = &mut self.table[phase];
            let mut sum = 0.0;
            for (index, value) in row[..taps].iter_mut().enumerate() {
                // how far the sample is from where we read
                let x = index as f64 - (half - 1.0) - part;
                let weight = match self.resampler {
                    0..=2 => {
                        let edge = 1.0 - (x / half) * (x / half);
                        if edge <= 0.0 {0.0} else {sinc(x * cutoff / ratio.max(1.0)) * bessel(beta * sqrt(edge)) / bessel(beta)}
                    }
                    3 => if x.abs() >= 4.0 {0.0} else {sinc(x) * sinc(x / 4.0)},
                    4 => (1.0 - x.abs()).max(0.0),
                    _ => if x > -1.0 && x <= 0.0 {1.0} else {0.0}
                };
                sum += weight;
                *value = weight as f32;
            }
            for value in &mut row[..taps] {*value /= sum as f32}
        }
    }

    pub fn follow(&mut self, patch: &Patch) {
        let pick = |values: &[f32], key: usize| values[patch.choice(MAIN, key).min(values.len() - 1)];
        let rate = self.rate;
        let ultrasonic = if patch.is_on(MAIN, main::ULTRASONIC_FILTER) {self.host * 0.5} else {0.0};
        self.ultrasonic.set(ultrasonic, rate, 8, false);
        let coarse = pick(&RATES, main::BIT_RATE);
        let guard = if patch.is_on(MAIN, main::BIT_RATE_FILTER) {(coarse * 0.5).min(20000.0)} else {0.0};
        self.before_rate.set(guard, rate, 4, false);
        self.low.set(pick(&LOW_PASSES, main::LOW_PASS), rate, 3, false);
        self.high.set(pick(&HIGH_PASSES, main::HIGH_PASS), rate, 3, true);
    }

    /// Whether the next sample needs another block of ours.
    pub fn wants(&self) -> bool {self.place + self.taps > self.end}

    /// Nothing sounds and nothing is left of what did.
    pub fn is_quiet(&self) -> bool {self.quiet as usize > self.taps / BLOCK + 2000}

    pub fn push(&mut self, left: &[F4; BLOCK], right: &[F4; BLOCK], sounds: bool, patch: &Patch) {
        self.quiet = if sounds {0} else {self.quiet.saturating_add(1)};
        if self.end + BLOCK > HISTORY {
            // a short resampler steps over more than it reads, so its place can be past the end
            let from = self.place.min(self.end);
            for side in &mut self.history {side.copy_within(from..self.end, 0)}
            self.end -= from;
            self.place -= from;
        }
        let mut signal: [F4; BLOCK] = core::array::from_fn(|index| F4::from([left[index].sum(), right[index].sum(), 0.0, 0.0]));
        if !self.is_quiet() {self.color(&mut signal, patch)}
        for (index, value) in signal.iter().enumerate() {
            let [left, right, ..] = value.array();
            self.history[0][self.end + index] = left;
            self.history[1][self.end + index] = right;
        }
        self.end += BLOCK;
    }

    fn color(&mut self, signal: &mut [F4; BLOCK], patch: &Patch) {
        self.ultrasonic.process(signal);
        let kind = patch.choice(MAIN, main::SATURATION);
        if kind != 0 {
            let drive = F4::splat(libm::exp10f(patch.value(MAIN, main::DRIVE) / 20.0));
            for value in signal.iter_mut() {*value = if kind == 1 {soft(*value * drive)} else {hard(*value * drive)}}
        }
        let coarse = RATES[patch.choice(MAIN, main::BIT_RATE).min(RATES.len() - 1)];
        if coarse > 0.0 {
            self.before_rate.process(signal);
            for value in signal.iter_mut() {
                self.clock += coarse / self.rate;
                if self.clock >= 1.0 {
                    self.clock -= 1.0;
                    self.held = *value;
                }
                *value = self.held;
            }
        }
        let steps = BITS[patch.choice(MAIN, main::BIT_DEPTH).min(3)];
        if steps > 0.0 {
            let (steps, back) = (F4::splat(steps), F4::splat(1.0 / steps));
            for value in signal.iter_mut() {*value = (*value * steps + F4::splat(0.5)).floor() * back}
        }
        self.low.process(signal);
        self.high.process(signal);
        let gain = F4::splat(patch.value(MAIN, main::OUTPUT_GAIN));
        for value in signal.iter_mut() {*value = *value * gain}
    }

    /// A sample of the host's.
    pub fn pull(&mut self) -> [f32; 2] {
        let taps = self.taps;
        let row = &self.table[self.phase][..taps];
        let sample = if self.is_quiet() {
            [0.0; 2]
        } else {
            let [left, right] = &self.history;
            let (left, right) = (&left[self.place..self.place + taps], &right[self.place..self.place + taps]);
            let mut sums = [F4::splat(0.0); 4];
            for ((factors, left), right) in row.chunks_exact(8).zip(left.chunks_exact(8)).zip(right.chunks_exact(8)) {
                let (a, b) = (F4::load(factors), F4::load(&factors[4..]));
                sums[0] = sums[0] + a * F4::load(left);
                sums[1] = sums[1] + b * F4::load(&left[4..]);
                sums[2] = sums[2] + a * F4::load(right);
                sums[3] = sums[3] + b * F4::load(&right[4..]);
            }
            if taps % 8 != 0 {
                let from = taps - 4;
                sums[0] = sums[0] + F4::load(&row[from..]) * F4::load(&left[from..]);
                sums[2] = sums[2] + F4::load(&row[from..]) * F4::load(&right[from..]);
            }
            [(sums[0] + sums[1]).sum(), (sums[2] + sums[3]).sum()]
        };
        self.phase += self.times;
        self.place += self.phase / (2 * self.division);
        self.phase %= 2 * self.division;
        sample
    }
}

fn soft(value: F4) -> F4 {
    let value = value.max(F4::splat(-4.0)).min(F4::splat(4.0));
    let square = value * value;
    value * (F4::splat(27.0) + square) / (F4::splat(27.0) + F4::splat(9.0) * square)
}

/// Straight in the middle, a short bend on each side, earlier below zero.
fn hard(value: F4) -> F4 {
    let bend = |over: F4, width: f32| over - over * over * F4::splat(1.0 / (4.0 * width));
    let above = |edge: f32| value.above(F4::splat(edge));
    let high = above(0.9).select(F4::splat(0.9) + bend(value - F4::splat(0.9), 0.1), value);
    let high = above(1.1).select(F4::splat(1.0), high);
    let under = F4::splat(0.0) - value;
    let is_low = under.above(F4::splat(0.3));
    let low = F4::splat(0.0) - (F4::splat(0.3) + bend(under - F4::splat(0.3), 0.7));
    let low = under.above(F4::splat(1.7)).select(F4::splat(-1.0), low);
    is_low.select(low, high)
}
