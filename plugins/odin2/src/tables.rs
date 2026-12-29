//! The waves, each without the harmonics that a pitch has no room for.
use crate::simd::{F4, U4};
use crate::waves::DRAWN;
use core::f32::consts::TAU;

pub const LENGTH: usize = 512;
/// One value more, so that the last has one after it.
pub const STRIDE: usize = LENGTH + 1;
pub const LEVELS: usize = 33;
pub const WAVE: usize = LEVELS * STRIDE;
const HARMONICS: usize = 256;
const LOWEST: f32 = 27.5;
const THIRD: f64 = 1.189_207_115;

#[repr(align(4))]
struct Aligned<const N: usize>([u8; N]);

static WAVES: Aligned<{160 * LENGTH * 4}> = Aligned(*include_bytes!("data/waves.f32"));
static LFOS: Aligned<{13 * LENGTH * 4}> = Aligned(*include_bytes!("data/lfos.f32"));

fn value(bytes: &[u8], index: usize) -> f32 {
    let at = index * 4;
    f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The level for a frequency, a new one starts every three semitones. Every A, C, D sharp and F sharp is right where one starts, so
/// there is a little more room than the rounding needs.
#[inline(always)]
pub fn level(frequency: F4) -> U4 {
    let ratio = (frequency.abs() * F4::splat(1.000_002 / LOWEST)).max(F4::splat(0.9)).min(F4::splat(250.0));
    let bits = ratio.bits();
    let part = bits.and(0x7f_ffff).or(U4::splat(0x3f80_0000)).as_f32();
    let octaves = bits.shr::<23>().sub(U4::splat(127)).shl::<2>().add(U4::splat(1));
    [1.189_207_1, 1.414_213_5, 1.681_792_9].into_iter()
        .fold(octaves, |level, edge| level.sub(part.reaches(F4::splat(edge))))
}

/// The value of a table at a phase of 32 bits. `offset` is where the wave and its level start.
#[inline(always)]
pub fn read(table: &[f32], offset: U4, phase: U4) -> F4 {
    let (low, high) = offset.add(phase.shr::<23>()).pairs(table);
    low + (high - low) * phase.and(0x7f_ffff).to_f32() * F4::splat(1.0 / 8388608.0)
}

#[inline(always)]
pub fn offset(frequency: F4) -> U4 {level(frequency).mul(U4::splat(STRIDE as u32))}

/// The four waves of an oscillator.
pub struct Bank {
    pub data: [f32; WAVE * 4],
    /// One more than the wave that is there.
    held: [u8; 4],
    version: [u32; 4]
}

/// What the user drew for one oscillator, in thousandths.
pub struct Drawings<'a> {pub waves: [&'a [f32]; 3], pub chips: [&'a [f32]; 3], pub spectra: [&'a [f32]; 3], pub version: u32}

impl Bank {
    pub fn load(&mut self, slot: usize, wave: u8, drawings: &Drawings, work: &mut Work) {
        let version = if wave >= DRAWN {drawings.version} else {0};
        if self.held[slot] == wave + 1 && self.version[slot] == version {return}
        self.held[slot] = wave + 1;
        self.version[slot] = version;
        let target = &mut self.data[slot * WAVE..][..WAVE];
        if wave < DRAWN {
            for index in 0..LENGTH {work.wave[index] = [value(&WAVES.0, wave as usize * LENGTH + index), 0.0]}
            work.transform(false);
            for index in 0..HARMONICS {
                let [real, imaginary] = work.wave[index];
                work.harmonics[index] = [real / LENGTH as f32, imaginary / LENGTH as f32];
            }
            work.build(target);
        } else {
            draw(wave - DRAWN, drawings, work);
            work.build(target);
            normalise(target);
        }
    }
}

fn normalise(target: &mut [f32]) {
    let most = target.iter().fold(0.0_f32, |most, value| most.max(value.abs()));
    if most > 1e-5 {for value in target {*value /= most}}
}

/// Fills in the harmonics of a drawn wave.
fn draw(which: u8, drawings: &Drawings, work: &mut Work) {
    let slot = which as usize % 3;
    work.harmonics = [[0.0; 2]; HARMONICS];
    match which / 3 {
        0 => {
            let steps = drawings.waves[slot];
            let drawn = steps.iter().any(|&value| value != 0.0);
            work.segments(steps.len(), true, |index| {
                if drawn {steps[index] * 0.001} else {libm::sinf(TAU * index as f32 / steps.len() as f32) * 0.9}
            });
        }
        1 => {
            let steps = drawings.chips[slot];
            let drawn = steps.iter().any(|&value| value != 0.0);
            work.segments(steps.len(), false, |index| {
                if drawn {steps[index] * 0.001} else if index < steps.len() / 2 {0.875} else {-0.875}
            });
        }
        _ => {
            let bars = drawings.spectra[slot];
            let drawn = bars.iter().any(|&value| value != 0.0);
            for (index, &value) in bars.iter().enumerate() {
                let value = if drawn {value * 0.001} else if index == 0 {1.0} else {0.0};
                work.harmonics[index + 1] = [0.0, -0.5 * value / libm::sqrtf(index as f32 + 1.0)];
            }
        }
    }
}

/// Room to work in.
pub struct Work {
    wave: [[f32; 2]; LENGTH],
    /// Half the size of each harmonic, as the transform gives them.
    harmonics: [[f32; 2]; HARMONICS],
    turns: [[f32; 2]; LENGTH / 2]
}

impl Work {
    pub fn init(&mut self) {
        for (index, turn) in self.turns.iter_mut().enumerate() {
            let angle = TAU * index as f32 / LENGTH as f32;
            *turn = [libm::cosf(angle), libm::sinf(angle)];
        }
    }

    /// The harmonics of straight pieces, level or from each value to the next.
    fn segments(&mut self, count: usize, sloped: bool, value: impl Fn(usize) -> f32) {
        let width = TAU / count as f32;
        for harmonic in 1..HARMONICS {
            let order = harmonic as f32;
            let (mut sine, mut cosine) = (0.0, 0.0);
            let turn = |index: usize| {
                let angle = TAU * ((index * harmonic) % count) as f32 / count as f32;
                [libm::cosf(angle), libm::sinf(angle)]
            };
            let mut start = turn(0);
            for index in 0..count {
                let end = turn(index + 1);
                let (from, to) = (value(index), if sloped {value((index + 1) % count)} else {value(index)});
                let slope = (to - from) / width;
                sine += (from * start[0] - to * end[0]) / order + slope * (end[1] - start[1]) / (order * order);
                cosine += (to * end[1] - from * start[1]) / order + slope * (end[0] - start[0]) / (order * order);
                start = end;
            }
            self.harmonics[harmonic] = [cosine * 0.5, -sine * 0.5];
        }
    }

    /// Every level from the harmonics, two with each transform.
    fn build(&mut self, target: &mut [f32]) {
        let mut edge = LOWEST as f64;
        let counts: [usize; LEVELS] = core::array::from_fn(|_| {
            let count = ((22050.0 / edge) as f32 - 1.0) as usize;
            edge *= THIRD;
            count.min(HARMONICS)
        });
        let mut level = 0;
        while level < LEVELS {
            let second = (level + 1).min(LEVELS - 1);
            self.wave = [[0.0; 2]; LENGTH];
            for index in 0..counts[level].max(1) {
                let [real, imaginary] = self.harmonics[index];
                // a second wave rides on the imaginary side
                let both = index < counts[second].max(1);
                let (other_real, other_imaginary) = if both {(real, imaginary)} else {(0.0, 0.0)};
                self.wave[index] = [real - other_imaginary, imaginary + other_real];
                if index > 0 {self.wave[LENGTH - index] = [real + other_imaginary, other_real - imaginary]}
            }
            self.transform(true);
            for (part, level) in [level, second].into_iter().enumerate() {
                let row = &mut target[level * STRIDE..][..STRIDE];
                for (value, wave) in row.iter_mut().zip(&self.wave) {*value = wave[part]}
                row[LENGTH] = row[0];
            }
            level += 2;
        }
    }

    fn transform(&mut self, back: bool) {
        let wave = &mut self.wave;
        for index in 0..LENGTH {
            let other = index.reverse_bits() >> (usize::BITS - LENGTH.trailing_zeros());
            if index < other {wave.swap(index, other)}
        }
        let mut half = 1;
        while half < LENGTH {
            let stride = LENGTH / 2 / half;
            for start in (0..LENGTH).step_by(half * 2) {
                for index in 0..half {
                    let [cos, sin] = self.turns[index * stride];
                    let sin = if back {sin} else {-sin};
                    let [real, imaginary] = wave[start + index + half];
                    let (real, imaginary) = (real * cos - imaginary * sin, real * sin + imaginary * cos);
                    let [first, second] = wave[start + index];
                    wave[start + index] = [first + real, second + imaginary];
                    wave[start + index + half] = [first - real, second - imaginary];
                }
            }
            half *= 2;
        }
    }
}

/// The wave of an LFO, every shape in one table.
pub struct Shapes {pub data: [f32; STRIDE], held: u8, version: u32}

impl Shapes {
    /// The shape by its number in the list, without sample and hold.
    pub fn load(&mut self, shape: usize, drawings: &Drawings, work: &mut Work, room: &mut [f32]) {
        let drawn = shape >= 16;
        let version = if drawn {drawings.version} else {0};
        if self.held == shape as u8 + 1 && self.version == version {return}
        self.held = shape as u8 + 1;
        self.version = version;
        let whole = |data: &mut [f32; STRIDE], bytes: &[u8], row: usize| {
            for (index, target) in data.iter_mut().enumerate() {*target = value(bytes, row * LENGTH + index % LENGTH)}
        };
        match shape {
            0 => whole(&mut self.data, &WAVES.0, crate::waves::SINE as usize),
            1 => whole(&mut self.data, &WAVES.0, crate::waves::SAW as usize),
            2 => whole(&mut self.data, &WAVES.0, crate::waves::TRIANGLE as usize),
            3..=15 => whole(&mut self.data, &LFOS.0, shape - 3),
            _ => {
                draw((shape - 16).min(5) as u8, drawings, work);
                let room = &mut room[..WAVE];
                work.build(room);
                normalise(room);
                self.data.copy_from_slice(&room[..STRIDE]);
            }
        }
    }

    pub fn at(&self, phase: f32) -> f32 {
        let place = phase * LENGTH as f32;
        let index = (place as usize).min(LENGTH - 1);
        self.data[index] + (self.data[index + 1] - self.data[index]) * (place - index as f32)
    }
}
