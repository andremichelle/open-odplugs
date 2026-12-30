//! The delay: four taps, each moved by an LFO of its own or all by the first.
use crate::curves::{decibels, frequency, natural, Table};
use crate::params::*;
use crate::simd::F4;

/// What is lower than this is silence.
const SILENCE: f32 = 1.0e-6;

/// What moves with each sample.
#[derive(Clone, Copy)]
struct Head {
    write: usize,
    /// Samples since something went into the line.
    quiet: usize,
    moved: F4,
    positions: F4,
    low: [f32; 2],
    sum: f32
}

pub struct Delay {
    line: *mut f32,
    length: usize,
    head: Head,
    pub active: bool,
    sync: bool,
    pub inverted: f32,
    pub low_cut: f32,
    high_cut: f32,
    depth: f32,
    times: F4,
    rates: F4
}

/// The line lasts as long as at 48 kHz in the original, 2.7 seconds.
pub fn length(sample_rate: f32) -> usize {if sample_rate > 65536.0 {(sample_rate * 2.0) as usize} else {1 << 17}.next_power_of_two()}

/// From -1 to 1 and, for positions from 1 to 3, back.
#[inline(always)]
fn triangle(position: F4) -> F4 {position.above(F4::splat(1.0)).select(F4::splat(2.0) - position, position)}

impl Delay {
    /// # Safety
    /// `line` must be as many zeros as `length` says.
    pub unsafe fn init(&mut self, line: *mut f32, sample_rate: f32) {
        self.line = line;
        self.length = length(sample_rate);
        self.head.write = 0;
        self.head.quiet = self.length;
        self.active = false;
        self.start();
    }

    fn line(&mut self) -> &mut [f32] {
        // SAFETY: `init` was given as much
        unsafe { core::slice::from_raw_parts_mut(self.line, self.length) }
    }

    pub fn clear(&mut self) {
        // a line without sound may hold what is left of the last
        self.line().fill(0.0);
        self.head.quiet = self.length;
    }

    fn start(&mut self) {
        self.head.sum = 0.0;
        self.head.low = [0.0; 2];
        self.head.positions = F4::splat(0.0);
        self.head.moved = self.times;
    }

    pub fn set(&mut self, values: &[f32; COUNT], table: &Table, sample_rate: f32, tempo: f32) {
        let time = values[DELAY_TIME];
        let seconds = if values[DELAY_TEMPO_SYNC] != 0.0 {
            // from 1/512 to 2 whole notes, dotted between them: at 120 beats a minute 1 is half a second
            let octave = -8.97 + 9.97 * time;
            crate::engine::ratio(octave) * 60.0 / tempo
        } else {decibels(table, -60.0 + 60.0 * time)};
        let depth = values[DELAY_DEPTH];
        self.depth = if depth > 0.0 {natural(table, 5.0 * depth) * 0.000185 * sample_rate} else {0.0};
        let spread = values[DELAY_SPREAD];
        let sync = values[DELAY_SYNC] != 0.0;
        // whole samples keep the treble
        let samples = (seconds * sample_rate + 0.5) as i32 as f32;
        let ways = if sync {[-1.0, -0.5, 0.5, 1.0]} else {[-1.0, -0.4, 0.5, 0.9]};
        let end = (self.length - 1) as f32 - self.depth;
        self.times = F4::from(ways.map(|way| (samples * (1.0 + way * spread)).max(self.depth).min(end)));
        let rate = frequency(table, -60.0 + 80.0 * values[DELAY_RATE]);
        self.rates = F4::from(if sync {[rate; 4]} else {[1.029, 0.917, 0.972, 1.091].map(|detune| rate * detune)}.map(|rate| rate * 4.0 / sample_rate));
        if sync != self.sync {self.head.positions = F4::splat(self.head.positions.lane(0))}
        self.sync = sync;
        let filter = 6.283 / sample_rate;
        self.high_cut = (frequency(table, 40.0 + 80.0 * values[DELAY_HIGH_CUT]) * filter).min(0.99);
        self.low_cut = (frequency(table, 120.0 * values[DELAY_LOW_CUT]) * filter).min(0.99);
        self.inverted = if values[DELAY_INVERT] != 0.0 {-1.0} else {1.0};
        let active = values[DELAY_ON] != 0.0;
        if active && !self.active {
            if self.head.quiet < self.length {self.clear()}
            self.start();
        }
        self.active = active;
    }

    pub fn silent(&self) -> bool {!self.active || self.head.quiet >= self.length}

    /// While there is no sound only the LFOs go on.
    pub fn pass(&mut self, samples: usize, slide: f32) {
        if !self.active {return}
        let position = self.head.positions + self.rates * F4::splat(samples as f32);
        let position = position - ((position + F4::splat(1.0)) * F4::splat(0.25)).floor() * F4::splat(4.0);
        self.head.positions = position;
        let target = self.times + F4::splat(self.depth) * triangle(position);
        self.head.moved = self.head.moved + (target - self.head.moved) * F4::splat((slide * samples as f32).min(1.0));
    }

    /// The sound goes into the line and both sides come out. `feedback` is its level at the start and what it gains with each sample.
    pub fn process(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32], [mut feedback, step]: [f32; 2], ramp: usize, slide: f32) {
        let (rates, times, depth, slide) = (self.rates, self.times, F4::splat(self.depth), F4::splat(slide));
        let (low_cut, high_cut) = (self.low_cut, self.high_cut);
        let mut head = self.head;
        let line = self.line();
        let mask = line.len() - 1;
        for (index, ((&input, left), right)) in input.iter().zip(left).zip(right).enumerate() {
            if index < ramp {feedback += step}
            let position = head.positions + rates;
            head.positions = position - position.above(F4::splat(3.0)).keep(F4::splat(4.0));
            let target = times + depth * triangle(head.positions);
            head.moved = head.moved + (target - head.moved) * slide;
            let high = input + head.sum * feedback - head.low[0];
            head.low[0] += high * low_cut + 1.0e-12;
            head.low[1] += (high - head.low[1]) * high_cut;
            let into = head.low[1];
            head.quiet = if into.abs() > SILENCE {0} else {head.quiet + 1};
            line[head.write & mask] = into;
            let whole = head.moved.to_i32();
            let [a, b, c, d] = whole.array().map(|back| head.write.wrapping_sub(back as usize));
            let near = F4::from([line[a & mask], line[b & mask], line[c & mask], line[d & mask]]);
            let far = F4::from([a, b, c, d].map(|at| line[at.wrapping_sub(1) & mask]));
            head.write = (head.write + 1) & mask;
            let taps = near + (head.moved - whole.signed()) * (far - near);
            head.sum = taps.sum();
            // the first two taps lie half left and half right, the others at the sides
            *left = (taps * F4::from([0.75, 0.25, 1.0, 0.0])).sum();
            *right = (taps * F4::from([0.25, 0.75, 0.0, 1.0])).sum();
        }
        head.quiet = head.quiet.min(self.length);
        self.head = head;
    }
}
