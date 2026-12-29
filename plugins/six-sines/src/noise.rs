//! The noises of an operator, white, pink, tilted, and that of old sound chips.
use crate::functions::{clamp, exp2, xor, Random};
use crate::simd::{F4, U4};
use core::f32::consts::PI;

const SHELVES: usize = 11;
/// Of the shelves.
const DAMPING: f32 = 1.86;
/// How far the tilt goes to either side, in decibels an octave.
const TILT: f32 = 6.0;
/// What shifts the chip's register at 48 kHz, for a note of 261.62 Hz.
const CHIP: f32 = 1.789e6 / 48000.0 * 96.0 / 261.62;
const CHIP_MAX: f32 = 20000.0;

/// What a sample rate makes of the filters.
#[derive(Clone, Copy)]
pub struct Tables {shelves: [[f32; 3]; SHELVES], rate: f32}

impl Tables {
    pub fn new(rate: f32) -> Self {
        Self {
            shelves: core::array::from_fn(|index| {
                let g = libm::tanf(PI * (libm::exp2f(index as f32 + 1.0) * 10.0 / rate).min(0.49));
                let a = 1.0 / (1.0 + g * (g + DAMPING));
                [a, g * a, g * g * a]
            }),
            rate
        }
    }
}

/// "A New Shade of Pink" by Stefan Stenzel: random steps at every octave, their sum behind a short filter.
#[derive(Clone, Copy)]
struct Pink {bits: U4, add: U4, take: U4, sum: U4, count: u32}

const PINK_START: u32 = 0x04_cccc;
const PINK_FIRST: [f32; 6] = [1.190_566, 0.162_58, 0.002_208, 0.025_475, -0.001_522, 0.007_322];
const PINK_SECOND: [f32; 6] = [0.001_774, 0.004_529, -0.001_561, 0.000_776, -0.000_486, 0.002_017];

#[derive(Clone, Copy)]
pub struct Noise {
    random: Random,
    shelves: [[F4; 2]; SHELVES],
    queue: [F4; SHELVES],
    pink: Pink,
    register: U4,
    clock: F4
}

#[derive(Clone, Copy)]
pub struct Kind {pub color: usize, pub chip: usize}

const PINK: usize = 1;
const TILTED: usize = 2;
const CHIP_KIND: usize = 3;

impl Noise {
    pub fn seed(&mut self, seed: u32) {
        self.random = Random::new(seed);
        self.pink = Pink {bits: self.random.next(), add: U4::splat(PINK_START), take: U4::splat(PINK_START), sum: F4::splat(3.0).bits(), count: 0};
        self.register = U4::from(self.random.next().array().map(|bits| bits & 0x7fff | 1));
    }

    /// `n` turns the color, `hertz` is the note.
    pub fn fill(&mut self, target: &mut [F4; crate::BLOCK], kind: Kind, n: F4, hertz: F4, tables: &Tables) {
        match kind.color {
            PINK => for value in target {*value = self.pink()},
            TILTED => self.tilt(target, n, tables),
            CHIP_KIND => {
                let hertz = if kind.chip & 1 == 1 {hertz} else {F4::splat(261.62)};
                let speed = hertz * F4::splat(CHIP) * exp2((n - F4::splat(0.5)) * F4::splat(12.0));
                let step = speed.min(F4::splat(CHIP_MAX)) * F4::splat(1.0 / tables.rate);
                let one = F4::splat(1.0);
                for value in target {
                    self.clock = self.clock + step;
                    let turns = self.clock.reaches(one);
                    self.clock = self.clock - turns.keep(one);
                    let bits = self.register;
                    let other = if kind.chip < 2 {bits.shr::<6>()} else {bits.shr::<1>()};
                    let next = bits.shr::<1>().or(xor(bits, other).and(1).shl::<14>());
                    self.register = turns.select(next.as_f32(), bits.as_f32()).bits();
                    *value = self.register.and(1).to_f32() * F4::splat(2.0) - one;
                }
            }
            _ => for value in target {*value = self.random.bipolar()}
        }
    }

    fn pink(&mut self) -> F4 {
        let Pink {bits, add, take, sum, count} = self.pink;
        // the octaves take turns, the slower the rarer
        let mask = if count == 0 {0} else {0x4_0000 >> count.trailing_zeros()};
        let bit = bits.sar::<31>();
        let take = take.without(U4::splat(mask)).or(add.and(mask));
        let next = xor(bits.shl::<1>(), bit.and(0x4600_0001));
        let place = |shift: usize| (0..6).fold(F4::splat(0.0), |sum, index| {
            let set = next.shr_by((shift + index) as u32).and(1).to_f32();
            sum + (set + set - F4::splat(1.0)) * F4::splat(0.0625 * if shift == 0 {PINK_FIRST[index]} else {PINK_SECOND[index]})
        });
        let value = sum.as_f32() - F4::splat(3.0) + place(0) + place(6);
        let add = xor(add, bit.and(mask));
        self.pink = Pink {bits: next, add, take, sum: sum.add(add.sub(take)), count: (count + 1) & 0xfff};
        value
    }

    fn tilt(&mut self, target: &mut [F4; crate::BLOCK], n: F4, tables: &Tables) {
        let one = F4::splat(1.0);
        let k = F4::splat(DAMPING);
        let slope = clamp((n + n - one) * F4::splat(TILT), -TILT, TILT);
        // decibels as powers of two
        let decibel = F4::splat(core::f32::consts::LOG2_10 / 20.0);
        let high = exp2(slope * F4::splat(0.5) * decibel);
        let low = exp2(slope * F4::splat(-0.5) * decibel);
        let level = exp2((slope * F4::splat(-4.0) * decibel).min(F4::splat(0.0)));
        // low shelves, the original's two of a mixed kind, high shelves
        let low_shelf = [one, k * (low - one), low * low - one];
        let high_shelf = [high * high, k * (one - high) * high, one - high * high];
        let mixed = [high * high, low_shelf[1], low_shelf[2]];
        for value in target {
            // one sample waits before each of them, so the original can do them at once
            for index in (1..SHELVES).rev() {self.queue[index] = self.queue[index - 1]}
            self.queue[0] = self.random.bipolar();
            let mut last = one;
            for (index, ([first, second], input)) in self.shelves.iter_mut().zip(&mut self.queue).enumerate() {
                let [a1, a2, a3] = tables.shelves[index].map(F4::splat);
                let [m0, m1, m2] = match index {0..4 => low_shelf, 4 | 5 | 8.. => high_shelf, _ => mixed};
                let rest = *input - *second;
                let band = a1 * *first + a2 * rest;
                let deep = *second + a2 * *first + a3 * rest;
                (*first, *second) = (band + band - *first, deep + deep - *second);
                *input = m0 * *input + m1 * band + m2 * deep;
                last = *input;
            }
            *value = last * level;
        }
    }
}
