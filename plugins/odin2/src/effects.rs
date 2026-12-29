//! The five effects. The left side is in the first lane, the right one in the second.
use crate::functions::{clamp, cos_pi, Buffer, Chunk, Line, CHUNK, ZERO};
use crate::simd::{F4, U4};
use core::array::from_fn;

const BOTH: usize = 2;

/// An LFO of two half circles, from -1 to 1.
#[derive(Clone, Copy, Default)]
struct Swing(f32);

impl Swing {
    /// Halves of a turn, `step` is for each sample.
    fn advance(&mut self, step: f32, samples: usize) -> f32 {
        let place = self.0 + step * samples as f32;
        self.0 = place - libm::floorf(place * 0.5) * 2.0;
        let part = self.0 - libm::floorf(self.0);
        4.0 * part * (1.0 - part) * if self.0 < 1.0 {1.0} else {-1.0}
    }
}

fn sides(left: f32, right: f32) -> F4 {F4::from([left, right, 0.0, 0.0])}

/// A ring of both sides.
struct Ring<const N: usize> {data: [[f32; BOTH]; N], at: usize, age: usize}

impl<const N: usize> Ring<N> {
    fn clear(&mut self) {self.age = 0}

    #[inline(always)]
    fn write(&mut self, value: F4) {
        let [left, right, ..] = value.array();
        self.data[self.at] = [left, right];
        self.at = (self.at + 1) & (N - 1);
        self.age = (self.age + 1).min(N);
    }

    #[inline(always)]
    fn sample(&self, back: usize, side: usize) -> f32 {
        if back > self.age {0.0} else {self.data[self.at.wrapping_sub(back) & (N - 1)][side]}
    }

    /// The sound of so many samples ago, for each side.
    #[inline(always)]
    fn read(&self, back: F4) -> F4 {
        let back = clamp(back, 1.0, (N - 2) as f32);
        let whole = back.floor();
        let part = back - whole;
        let [left, right, ..] = whole.to_u32().array().map(|value| value as usize);
        let newer = sides(self.sample(left, 0), self.sample(right, 1));
        let older = sides(self.sample(left + 1, 0), self.sample(right + 1, 1));
        newer + (older - newer) * part
    }
}

/// A second order all-pass, of the form the original has.
#[derive(Clone, Copy)]
struct Turner([F4; 2]);

impl Turner {
    #[inline(always)]
    fn next(&mut self, input: F4, middle: F4, outer: f32) -> F4 {
        let left = input - self.0[1] * F4::splat(outer) - self.0[0] * middle;
        let output = self.0[1] + middle * self.0[0] + F4::splat(outer) * left;
        self.0 = [left, self.0[0]];
        output
    }
}

/// The values of an effect at the end of the chunk, all moves included.
#[derive(Clone, Copy, Default)]
pub struct Motion {
    /// Turns for each sample, the moves of the rate included.
    pub steps: [f32; 2],
    pub amount: f32,
    pub frequency: f32,
    pub feedback: f32,
    pub mix: f32
}

pub struct Phaser {stages: [Turner; 12], turns: [F4; 12], swing: [Swing; 2], last: F4, mixed: [F4; 2]}

const PHASER_RADIUS: f32 = 1.25;
const PHASER_RANGE: f32 = 4000.0;
const PHASER_STAGES: [f32; 12] = [1.2, 1.0, 0.6, 0.66, 0.87, 1.4, 1.13, 0.77, 0.625, 0.71, 0.91, 1.36];

impl Phaser {
    /// Both sides together, as the original begins.
    pub fn align(&mut self) {self.swing = [Swing(0.0); 2]}

    pub fn restart(&mut self) {self.swing = [Swing(0.0), Swing(0.5)]}

    pub fn clear(&mut self) {
        self.stages = [Turner([ZERO; 2]); 12];
        self.last = ZERO;
    }

    pub fn render(&mut self, chunk: &Chunk, motion: &Motion, rate: f32, sound: &mut Buffer) {
        let swing: [f32; 2] = from_fn(|side| self.swing[side].advance(motion.steps[side] * 2.0, chunk.length));
        let base = motion.frequency.clamp(400.0, 8000.0);
        let reach = motion.amount.clamp(0.0, 1.5) * PHASER_RANGE;
        let place = sides(base + swing[0] * reach, base + swing[1] * reach) * F4::splat(2.0 / rate);
        let mut turns: [Line; 12] = from_fn(|index| {
            let cosine = cos_pi((place * F4::splat(PHASER_STAGES[index])).abs().min(F4::splat(1.0)));
            chunk.line(&mut self.turns[index], cosine * F4::splat(-2.0 / PHASER_RADIUS))
        });
        let mut back = chunk.line(&mut self.mixed[0], F4::splat(motion.feedback.clamp(0.0, 0.97)));
        let mut mix = chunk.line(&mut self.mixed[1], F4::splat(motion.mix.clamp(0.0, 1.0) * 0.5));
        for value in &mut sound[..chunk.length] {
            let mut turned = *value + self.last * back.next();
            for (stage, turn) in self.stages.iter_mut().zip(&mut turns) {
                turned = stage.next(turned, turn.next(), 1.0 / (PHASER_RADIUS * PHASER_RADIUS));
            }
            self.last = turned;
            *value = *value + (turned - *value) * mix.next();
        }
    }
}

pub struct Flanger {ring: Ring<8192>, swing: [Swing; 2], delay: F4, mixed: [F4; 3]}

const FLANGER_DELAY: f32 = 0.0105;
const FLANGER_RANGE: f32 = 0.0095;

impl Flanger {
    pub fn restart(&mut self) {self.swing = [Swing(0.0), Swing(0.5)]}

    pub fn clear(&mut self) {
        self.ring.clear();
        self.delay = F4::splat(FLANGER_DELAY);
    }

    pub fn render(&mut self, chunk: &Chunk, motion: &Motion, rate: f32, sound: &mut Buffer) {
        let swing: [f32; 2] = from_fn(|side| self.swing[side].advance(motion.steps[side] * 2.0, chunk.length));
        let reach = motion.amount.clamp(0.0, 1.0) * FLANGER_RANGE;
        let target = sides(FLANGER_DELAY + swing[0] * reach, FLANGER_DELAY + swing[1] * reach);
        self.delay = target + (self.delay - target) * F4::splat(libm::powf(0.999, chunk.length as f32));
        let mut delay = chunk.line(&mut self.mixed[0], self.delay * F4::splat(rate));
        let mut back = chunk.line(&mut self.mixed[1], F4::splat(motion.feedback.clamp(-0.97, 0.97)));
        let mut mix = chunk.line(&mut self.mixed[2], F4::splat(motion.mix.clamp(0.0, 1.0)));
        for value in &mut sound[..chunk.length] {
            let heard = self.ring.read(delay.next());
            self.ring.write(*value + heard * back.next());
            *value = *value + ((*value + heard) * F4::splat(0.5) - *value) * mix.next();
        }
    }
}

pub struct Chorus {ring: Ring<32768>, swing: [Swing; 2], turners: [Turner; 2], amount: f32, mixed: [F4; 4]}

impl Chorus {
    /// Both sides together, as the original begins.
    pub fn align(&mut self) {self.swing = [Swing(0.0); 2]}

    pub fn restart(&mut self) {self.swing = [Swing(0.0), Swing(0.25)]}

    pub fn clear(&mut self) {
        self.ring.clear();
        self.turners = [Turner([ZERO; 2]); 2];
    }

    /// `moved` comes on top of the smoothed amount.
    pub fn render(&mut self, chunk: &Chunk, motion: &Motion, moved: f32, rate: f32, sound: &mut Buffer) {
        let target = motion.amount * motion.amount;
        self.amount = target + (self.amount - target) * libm::powf(0.995, chunk.length as f32);
        let reach = (self.amount + moved).max(0.0) * 0.02;
        let swing: [f32; 2] = from_fn(|side| self.swing[side].advance(motion.steps[side] * 2.0, chunk.length) * 0.5 + 0.5);
        let mut first = chunk.line(&mut self.mixed[0], sides(0.015 + swing[0] * reach, 0.015 + swing[1] * reach) * F4::splat(rate));
        let mut second = chunk.line(&mut self.mixed[1],
            sides(0.011 + (1.0 - swing[0]) * reach, 0.011 + (1.0 - swing[1]) * reach) * F4::splat(rate));
        let mut back = chunk.line(&mut self.mixed[2], F4::splat(motion.feedback.clamp(-1.0, 1.0)));
        let mut mix = chunk.line(&mut self.mixed[3], F4::splat(motion.mix.clamp(0.0, 1.0)));
        let turn = |frequency: f32, radius: f32| F4::splat(-2.0 / radius * libm::cosf(core::f32::consts::TAU * frequency / rate));
        let (high, low) = (turn(5000.0, 1.3), turn(1000.0, 1.25));
        for value in &mut sound[..chunk.length] {
            let turned = self.turners[0].next(self.ring.read(first.next()), high, 1.0 / (1.3 * 1.3));
            let turned = self.turners[1].next(turned, low, 1.0 / (1.25 * 1.25));
            let output = (turned - self.ring.read(second.next()) + *value * F4::splat(0.5)) * F4::splat(0.4);
            self.ring.write(*value + output * back.next());
            *value = *value + (output - *value) * mix.next();
        }
    }
}

/// Four seconds at 192 kHz.
const ECHO: usize = 1 << 20;

pub struct Delay {ring: Ring<ECHO>, time: f32, low: F4, blocked: [F4; 2], sum: f32, mean: f32, mixed: [F4; 5]}

#[derive(Clone, Copy, Default)]
pub struct Echo {
    pub time: f32,
    /// How many times longer the time is moved.
    pub stretch: f32,
    pub feedback: f32,
    pub high_pass: f32,
    pub ducking: f32,
    pub dry: f32,
    pub wet: f32,
    pub ping_pong: bool
}

impl Delay {
    pub fn clear(&mut self, time: f32) {
        self.ring.clear();
        self.time = time;
        self.low = ZERO;
        self.blocked = [ZERO; 2];
        self.sum = 0.0;
        self.mean = 0.0;
    }

    pub fn render(&mut self, chunk: &Chunk, echo: &Echo, rate: f32, sound: &mut Buffer) {
        self.time = echo.time + (self.time - echo.time) * libm::powf(0.99994, chunk.length as f32);
        let mut back = chunk.line(&mut self.mixed[0], F4::splat((self.time * echo.stretch * rate).min((ECHO - 2) as f32)));
        let mut feedback = chunk.line(&mut self.mixed[1], F4::splat(echo.feedback.clamp(0.0, 1.0)));
        let mut dry = chunk.line(&mut self.mixed[2], F4::splat(echo.dry.clamp(0.0, 1.0)));
        let mut wet = chunk.line(&mut self.mixed[3], F4::splat(echo.wet.clamp(0.0, 1.0)));
        let tangent = libm::tanf(core::f32::consts::PI * (echo.high_pass.clamp(20.0, 20000.0) / rate).min(0.497));
        let mut share = chunk.line(&mut self.mixed[4], F4::splat(tangent / (1.0 + tangent)));
        for value in &mut sound[..chunk.length] {
            let input = *value;
            let heard = self.ring.read(back.next());
            let returned = heard * feedback.next();
            self.ring.write(if echo.ping_pong {
                let ([left, right, ..], [first, second, ..]) = (input.array(), returned.array());
                sides((left + right) * 0.5 + second, first)
            } else {input + returned});
            let step = (heard - self.low) * share.next();
            let below = step + self.low;
            self.low = step + below;
            let mut echoed = heard - below;
            if echo.ducking > 0.0 {
                let duck = input.abs().array();
                let levels: [f32; 2] = from_fn(|side| {
                    self.sum += duck[side] - self.mean;
                    self.mean = self.sum / 441.0;
                    1.0 - (self.mean * 5.0).min(1.0) * echo.ducking
                });
                echoed = echoed * sides(levels[0], levels[1]);
            }
            let clean = echoed - self.blocked[0] + self.blocked[1] * F4::splat(0.995);
            self.blocked = [echoed, clean];
            *value = input * dry.next() + clean * wet.next();
        }
    }
}

const LINES: usize = 8;
const LINE: usize = 1 << 16;
const EARLY: usize = 1 << 14;
const DIFFUSIONS: [f32; LINES] = [20346e-6, 24421e-6, 31604e-6, 27333e-6, 22904e-6, 29291e-6, 13458e-6, 19123e-6];
const DELAYS: [f32; LINES] = [153129e-6, 210389e-6, 127837e-6, 256891e-6, 174713e-6, 192303e-6, 125000e-6, 219991e-6];

/// The hall after zita-rev1 by Fons Adriaensen.
pub struct Reverb {
    lines: [[f32; LINE]; LINES],
    diffusions: [[f32; EARLY]; LINES],
    early: Ring<EARLY>,
    at: usize,
    lengths: [[usize; 2]; LINES],
    /// Low and high shelf of each line.
    low: [F4; 2],
    high: [F4; 2],
    /// Gain, gain of the lows, share of the lows and of the highs.
    shelves: [[F4; 2]; 4],
    ahead: usize,
    equal: [f32; 5],
    states: [F4; 2],
    gains: [f32; 2]
}

/// Delay in seconds, hall in seconds, damping, gain of the equalizer, its frequency and the mix.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Hall(pub [f32; 6]);

impl Reverb {
    pub fn clear(&mut self) {
        for line in &mut self.lines {line.fill(0.0)}
        for line in &mut self.diffusions {line.fill(0.0)}
        self.early.clear();
        self.low = [ZERO; 2];
        self.high = [ZERO; 2];
        self.states = [ZERO; 2];
    }

    pub fn set(&mut self, Hall([delay, middle, damping, gain, frequency, mix]): Hall, rate: f32) {
        use core::f32::consts::TAU;
        self.ahead = ((delay - 0.020) * rate + 0.5) as usize;
        let mut shelves = [[0.0; LINES]; 4];
        let bright = if damping > 0.49 * rate {2.0} else {1.0 - libm::cosf(TAU * damping / rate)};
        for (index, &seconds) in DELAYS.iter().enumerate() {
            let first = libm::floorf(DIFFUSIONS[index] * rate + 0.5) as usize;
            self.lengths[index] = [first, libm::floorf(seconds * rate + 0.5) as usize - first];
            let level = libm::powf(0.001, seconds / middle);
            let g = libm::powf(0.001, seconds / (0.5 * middle)) / level;
            let t = (1.0 - g * g) / (2.0 * g * g * bright);
            shelves[0][index] = level;
            shelves[1][index] = libm::powf(0.001, seconds / 3.0) / level - 1.0;
            shelves[2][index] = TAU * 200.0 / rate;
            shelves[3][index] = (libm::sqrtf(1.0 + 4.0 * t) - 1.0) / (2.0 * t);
        }
        self.shelves = shelves.map(|row| [F4::load(&row), F4::load(&row[4..])]);
        let turn = TAU * frequency / rate;
        let alpha = libm::sinf(turn) / 1.8;
        let size = libm::exp10f(gain / 40.0);
        let base = 1.0 + alpha / size;
        self.equal = [(1.0 + alpha * size) / base, -2.0 * libm::cosf(turn) / base, (1.0 - alpha * size) / base,
            -2.0 * libm::cosf(turn) / base, (1.0 - alpha / size) / base];
        let dry = (1.0 - mix) * (1.0 - mix);
        self.gains = [dry, 1.0 - dry];
    }

    pub fn render(&mut self, length: usize, sound: &mut Buffer) {
        let mut rows = [[0.0; CHUNK]; LINES];
        let mut early = [[0.0; CHUNK]; 2];
        for index in 0..length {
            self.early.write(sound[index]);
            early[0][index] = self.early.sample(self.ahead + 1, 0) * 0.3;
            early[1][index] = self.early.sample(self.ahead + 1, 1) * 0.3;
        }
        for (index, row) in rows.iter_mut().enumerate() {
            let [diffusion, delay] = self.lengths[index];
            let factor = if index % 2 == 0 {0.6} else {-0.6};
            let sign = if index % 4 < 2 {1.0} else {-1.0};
            let (line, spread) = (&self.lines[index], &mut self.diffusions[index]);
            for (offset, value) in row[..length].iter_mut().enumerate() {
                let at = self.at + offset;
                let entry = line[at.wrapping_sub(delay) & (LINE - 1)] + early[index / 4][offset] * sign;
                let before = spread[at.wrapping_sub(diffusion) & (EARLY - 1)];
                let entry = entry - factor * before;
                spread[at & (EARLY - 1)] = entry;
                *value = before + factor * entry;
            }
        }
        let [b0, b1, b2, a1, a2] = self.equal.map(F4::splat);
        let [dry, wet] = self.gains.map(F4::splat);
        for index in 0..length {
            let four = |start: usize| F4::from(from_fn(|line| rows[start + line][index]));
            let (first, second) = (four(0), four(4));
            // sums and differences three times over
            let mut both = [first + second, first - second];
            for half in &mut both {
                let [a, b, c, d] = half.array();
                let (e, f, g, h) = (a + b, a - b, c + d, c - d);
                *half = F4::from([e + g, f + h, e - g, f - h]);
            }
            let out = both[0].array();
            let output = sides(out[1] + out[2], out[1] - out[2]) * wet;
            for (part, half) in both.into_iter().enumerate() {
                let entry = half * F4::splat(0.35355);
                self.low[part] = self.low[part] + self.shelves[2][part] * (entry - self.low[part]) + F4::splat(1e-10);
                let entry = entry + self.shelves[1][part] * self.low[part];
                self.high[part] = self.high[part] + self.shelves[3][part] * (entry - self.high[part]);
                let back = (self.shelves[0][part] * self.high[part]).array();
                for (line, value) in back.into_iter().enumerate() {
                    self.lines[part * 4 + line][(self.at + index) & (LINE - 1)] = value;
                }
            }
            let left = output - self.states[1] * a2 - self.states[0] * a1;
            let shaped = b2 * self.states[1] + b1 * self.states[0] + b0 * left;
            self.states = [left, self.states[0]];
            sound[index] = shaped + sound[index] * dry;
        }
        self.at = (self.at + length) & (LINE - 1);
    }
}

/// Which lanes hold a side.
pub fn both() -> U4 {U4::from([u32::MAX, u32::MAX, 0, 0])}
