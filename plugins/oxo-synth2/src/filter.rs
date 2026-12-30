//! The five filters. The cutoff is counted in steps of its knob, the modulation adds to it.
use crate::tables::{LADDER_CUTOFF_HZ, LADDER_FEEDBACK_COMP, LPDL_G, LPDL_K, LPDL_W, SATURATION_A};
use core::f64::consts::{PI, TAU};

const STEPS: usize = 32;
const SIZE: usize = 127 * STEPS + 2;
const LIMIT_MAX: f64 = 64.0;
const LIMIT_STEPS: f64 = 32.0;
const LIMIT_SIZE: usize = 64 * 32 + 2;
/// Below it the limiter does nothing.
const LIMIT_FLOOR: f64 = 0.39;
const LADDER_THRESHOLD: f64 = 5.5;
const LADDER_EXPONENT: f64 = 0.883;
const DIODE_INPUT: f64 = 1.3;
const DIODE_FEEDBACK: f64 = 2.0;

/// The structures: low, high and band pass with 12 dB, the ladder with 24 dB, the diode ladder.
pub const STATE_VARIABLE: usize = 0;
pub const LADDER: usize = 1;
pub const DIODE: usize = 2;

pub const fn kind_of(filter: i32) -> usize {
    match filter {
        1 => LADDER,
        4 => DIODE,
        _ => STATE_VARIABLE
    }
}

/// The coefficients along the knob, for all voices.
pub struct FilterTables {
    frequency: [f64; SIZE],
    ladder: [f64; SIZE],
    compensation: [f64; SIZE],
    limit: [f64; LIMIT_SIZE],
    sample_rate: f64,
    ladder_attack: f64,
    ladder_release: f64,
    limit_attack: f64,
    limit_release: f64
}

impl FilterTables {
    pub fn init(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
        for (index, value) in self.limit.iter_mut().enumerate() {
            let level = index as f64 / LIMIT_STEPS / 1.038;
            // far below the knee the power is nothing, far above it is all there is
            *value = if level < 0.05 {1.0} else {libm::pow(1.0 + libm::pow(level, 11.54), -0.856 / 11.54)};
        }
        let mut logs = [0.0; 128];
        for (log, &hz) in logs.iter_mut().zip(&LADDER_CUTOFF_HZ) {*log = libm::log(hz as f64)}
        for index in 0..SIZE {
            let knob = (index as f64 / STEPS as f64).min(127.0);
            let hz = 16.7 * libm::exp2(knob.min(125.0) / 12.624);
            self.frequency[index] = 2.0 * libm::sin(PI * hz.min(sample_rate) / (2.0 * sample_rate));
            let cell = (knob as usize).min(126);
            let t = knob - cell as f64;
            let hz = libm::exp(logs[cell] * (1.0 - t) + logs[cell + 1] * t);
            let g = libm::tan(PI * hz.min(sample_rate * 0.49) / sample_rate);
            self.ladder[index] = g / (1.0 + g);
            self.compensation[index] = LADDER_FEEDBACK_COMP[cell] as f64 * (1.0 - t) + LADDER_FEEDBACK_COMP[cell + 1] as f64 * t;
        }
        let coefficient = |seconds: f64| 1.0 - libm::exp(-1.0 / (seconds * sample_rate));
        self.ladder_attack = coefficient(0.0012);
        self.ladder_release = coefficient(0.2017);
        self.limit_attack = coefficient(0.003714);
        self.limit_release = coefficient(0.00689);
    }

    /// The cell of the knob and the place in it.
    #[inline(always)]
    fn cell(cutoff: f64) -> (usize, f64) {
        let position = cutoff.clamp(0.0, 127.0) * STEPS as f64;
        let cell = (position as usize).min(SIZE - 2);
        (cell, position - cell as f64)
    }

    #[inline(always)]
    fn limit(&self, level: f64) -> f64 {
        let position = level.min(LIMIT_MAX) * LIMIT_STEPS;
        let cell = (position as usize).min(LIMIT_SIZE - 2);
        self.limit[cell] + (self.limit[cell + 1] - self.limit[cell]) * (position - cell as f64)
    }
}

#[inline(always)]
fn line(table: &[f64; SIZE], cell: usize, t: f64) -> f64 {table[cell] + (table[cell + 1] - table[cell]) * t}

#[inline(always)]
fn follow(envelope: f64, level: f64, attack: f64, release: f64) -> f64 {
    let distance = level - envelope;
    envelope + (if distance > 0.0 {attack} else {release}) * distance
}

/// tanh(x) / x
#[inline(always)]
fn tanh_over_x(x: f64) -> f64 {
    let x2 = x * x;
    if x2 > 24.7 {return 1.0 / x.abs()}
    (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2))) / (135135.0 + x2 * (62370.0 + x2 * (3150.0 + 28.0 * x2)))
}

#[derive(Clone, Copy)]
pub struct Filter {
    output: i32,
    frequency: f64,
    damping: f64,
    gain: f64,
    low: f64,
    band: f64,
    ladder: f64,
    feedback_gain: f64,
    stages: [f64; 4],
    feedback: f64,
    ladder_gain: f64,
    ladder_level: f64,
    limit_level: f64,
    diode: Diode
}

impl Filter {
    pub fn new() -> Self {
        Self {
            output: 0, frequency: 0.1, damping: 1.0, gain: 1.0, low: 0.0, band: 0.0, ladder: 0.5, feedback_gain: 0.0, stages: [0.0; 4],
            feedback: 0.0, ladder_gain: 1.0, ladder_level: 0.0, limit_level: 0.0, diode: Diode::new()
        }
    }

    pub fn clear(&mut self) {
        self.low = 0.0;
        self.band = 0.0;
        self.stages = [0.0; 4];
        self.feedback = 0.0;
        self.ladder_gain = 1.0;
        self.ladder_level = 0.0;
        self.limit_level = 0.0;
        self.diode.state = [0.0; 5];
        self.diode.input = 0.0;
    }

    /// What stays for the block.
    #[inline(always)]
    pub fn prepare(&mut self, filter: i32, resonance: i32) {
        self.output = filter;
        let amount = resonance as f64 / 127.0;
        self.damping = 1.0 - amount;
        self.gain = 1.0 - 0.7 * amount;
    }

    #[inline(always)]
    pub fn tune<const KIND: usize>(&mut self, tables: &FilterTables, cutoff: f64, resonance: i32) {
        if KIND == DIODE {return self.diode.tune(tables.sample_rate, cutoff, resonance)}
        let (cell, t) = FilterTables::cell(cutoff);
        if KIND == LADDER {
            self.ladder = line(&tables.ladder, cell, t);
            self.feedback_gain = (0.0297 * resonance as f64 - 0.076).max(0.0) * line(&tables.compensation, cell, t);
        } else {
            self.frequency = line(&tables.frequency, cell, t);
        }
    }

    #[inline(always)]
    pub fn process<const KIND: usize>(&mut self, tables: &FilterTables, input: f64) -> f64 {
        let output = match KIND {
            DIODE => return self.diode.process(input),
            LADDER => self.ladder(tables, input),
            _ => self.state_variable(input)
        };
        self.limit_level = follow(self.limit_level, output.abs(), tables.limit_attack, tables.limit_release);
        if self.limit_level > LIMIT_FLOOR {output * tables.limit(self.limit_level)} else {output}
    }

    #[inline(always)]
    fn state_variable(&mut self, input: f64) -> f64 {
        let input = input * self.gain;
        let mut high = 0.0;
        for _ in 0..2 {
            self.low += self.frequency * self.band;
            high = input - self.low - self.damping * self.band;
            self.band += self.frequency * high;
        }
        match self.output {
            0 => self.low,
            2 => high,
            _ => self.band
        }
    }

    #[inline(always)]
    fn ladder(&mut self, tables: &FilterTables, input: f64) -> f64 {
        let mut signal = input - self.feedback_gain * self.ladder_gain * self.feedback;
        for stage in &mut self.stages {
            let v = (signal - *stage) * self.ladder;
            signal = v + *stage;
            *stage = signal + v;
        }
        self.feedback = signal;
        self.ladder_level = follow(self.ladder_level, signal.abs(), tables.ladder_attack, tables.ladder_release);
        self.ladder_gain = if self.ladder_level > LADDER_THRESHOLD {
            libm::pow(LADDER_THRESHOLD / self.ladder_level, LADDER_EXPONENT)
        } else {
            1.0
        };
        signal
    }
}

/// Four stages and the high pass in the feedback, solved twice per sample.
#[derive(Clone, Copy)]
struct Diode {
    state: [f64; 5],
    input: f64,
    gain: f64,
    speed: f64,
    feedback: f64,
    drive: f64,
    cutoff: f64,
    resonance: i32,
    /// M⁻¹N by columns, and the first column of M⁻¹ times the drive: one step of the trapezoidal rule
    advance: [[f64; 5]; 5],
    push: [f64; 5]
}

impl Diode {
    fn new() -> Self {
        Self {
            state: [0.0; 5], input: 0.0, gain: 1.0, speed: -1.0, feedback: -1.0, drive: 0.0, cutoff: -1e9, resonance: -1,
            advance: [[0.0; 5]; 5], push: [0.0; 5]
        }
    }

    #[inline(always)]
    fn tune(&mut self, sample_rate: f64, cutoff: f64, resonance: i32) {
        if resonance != self.resonance || (cutoff - self.cutoff).abs() >= 0.125 {self.solve(sample_rate, cutoff, resonance)}
    }

    #[inline(never)]
    fn solve(&mut self, sample_rate: f64, cutoff: f64, resonance: i32) {
        const RESONANCES: [i32; 9] = [0, 16, 32, 48, 64, 80, 96, 112, 127];
        self.resonance = resonance;
        self.cutoff = cutoff;
        let mut row = 0;
        while row < 7 && resonance > RESONANCES[row + 1] {row += 1}
        let between = ((resonance - RESONANCES[row]) as f64 / (RESONANCES[row + 1] - RESONANCES[row]) as f64).clamp(0.0, 1.0);
        let position = cutoff.clamp(0.0, 127.0) / 4.0;
        let column = (position as usize).min(30);
        let t = position - column as f64;
        let at = |table: &[f32; 288], exponential: bool| {
            let row_at = |row: usize| {
                let (a, b) = (table[row * 32 + column] as f64, table[row * 32 + column + 1] as f64);
                if exponential {a * libm::exp(libm::log(b / a) * t)} else {a + (b - a) * t.min(1.0)}
            };
            let (a, b) = (row_at(row), row_at(row + 1));
            a + (b - a) * between
        };
        let (w, k) = (at(&LPDL_W, true), at(&LPDL_K, false));
        self.gain = at(&LPDL_G, false);
        if w == self.speed && k == self.feedback {return}
        self.speed = w;
        self.feedback = k;
        let h = 0.25 / sample_rate;
        let high = TAU * 100.0;
        let system = [
            [-2.0 * w, w, 0.0, -k * w, k * w],
            [w, -2.0 * w, w, 0.0, 0.0],
            [0.0, w, -2.0 * w, w, 0.0],
            [0.0, 0.0, w, -w, 0.0],
            [0.0, 0.0, 0.0, high, -high]
        ];
        // (I - hA) is eliminated, the right side holds (I + hA) and what the input pushes
        let mut rows = [[0.0; 11]; 5];
        for i in 0..5 {
            for j in 0..5 {
                let identity = if i == j {1.0} else {0.0};
                rows[i][j] = identity - h * system[i][j];
                rows[i][5 + j] = identity + h * system[i][j];
            }
        }
        rows[0][10] = h * w;
        for i in 0..5 {
            let mut pivot = i;
            for row in i + 1..5 {if rows[row][i].abs() > rows[pivot][i].abs() {pivot = row}}
            rows.swap(i, pivot);
            let scale = 1.0 / rows[i][i];
            for value in &mut rows[i] {*value *= scale}
            let current = rows[i];
            for (index, row) in rows.iter_mut().enumerate() {
                if index == i || row[i] == 0.0 {continue}
                let factor = row[i];
                for (value, own) in row.iter_mut().zip(&current) {*value -= factor * own}
            }
        }
        for (i, row) in rows.iter().enumerate() {
            for j in 0..5 {self.advance[j][i] = row[5 + j]}
            self.push[i] = row[10];
        }
        self.drive = h * w;
    }

    #[inline(always)]
    fn step(&mut self, input: f64) {
        let mut next = [0.0; 5];
        for (value, push) in next.iter_mut().zip(&self.push) {*value = push * input}
        for (column, state) in self.advance.iter().zip(&self.state) {
            for (value, factor) in next.iter_mut().zip(column) {*value += factor * state}
        }
        self.state = next.map(|value| value.clamp(-50.0, 50.0));
    }

    #[inline(always)]
    fn process(&mut self, input: f64) -> f64 {
        let scale = DIODE_INPUT / self.gain;
        let driven = scale * input;
        let saturated = driven * tanh_over_x(driven);
        let middle = 0.5 * (self.input + saturated);
        let feedback = self.feedback * (self.state[3] - self.state[4]);
        let lost = feedback * (1.0 - tanh_over_x(DIODE_FEEDBACK * feedback));
        self.step(self.input + middle + 2.0 * lost);
        self.step(middle + saturated + 2.0 * lost);
        self.input = saturated;
        self.gain / scale * 0.5 * (self.state[2] + self.state[3])
    }
}

/// The saturation behind the filter.
pub struct Saturation(f64);

impl Saturation {
    pub fn of(knob: i32) -> Self {Self(SATURATION_A[knob as usize] as f64)}
    #[inline(always)]
    pub fn process(&self, x: f64) -> f64 {if self.0 > 0.0 {(1.0 + self.0) * x / (1.0 + self.0 * x.abs())} else {x}}
}
