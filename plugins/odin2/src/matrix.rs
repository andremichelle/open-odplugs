//! What moves what: nine rows of a source, two targets, and a second source that scales it.
use crate::functions::ZERO;
use crate::params::{row, ROWS};
use crate::simd::F4;

/// Targets of an oscillator, a filter and so on, from the start of their part.
pub mod target {
    pub const PITCH: usize = 0;
    pub const PITCH_LINEAR: usize = 1;
    pub const VOLUME: usize = 2;
    pub const PULSE_WIDTH: usize = 3;
    pub const POSITION: usize = 4;
    pub const DETUNE: usize = 5;
    pub const SPREAD: usize = 6;
    pub const X: usize = 7;
    pub const Y: usize = 8;
    pub const ARP_SPEED: usize = 9;
    pub const FM: usize = 10;
    pub const CARRIER: usize = 11;
    pub const MODULATOR: usize = 12;
    pub const LOW_PASS: usize = 13;
    pub const HIGH_PASS: usize = 14;

    pub const FREQUENCY: usize = 0;
    pub const RESONANCE: usize = 1;
    pub const GAIN: usize = 2;
    pub const ENVELOPE: usize = 3;
    pub const VELOCITY: usize = 4;
    pub const KEYBOARD: usize = 5;
    pub const SATURATION: usize = 6;
    pub const TRANSITION: usize = 7;
    pub const VOWELS: usize = 8;
    pub const RING: usize = 9;
}

use target::*;

pub const OSCILLATOR: usize = 15;
pub const FILTER: usize = 10;

/// The targets of a voice.
pub const FILTERS: usize = 3 * OSCILLATOR;
pub const ENVELOPES: usize = FILTERS + 2 * FILTER;
pub const LFOS: usize = ENVELOPES + 12;
pub const AMP: usize = LFOS + 3;
pub const DISTORTION: usize = AMP + 3;
pub const VOICE_TARGETS: usize = DISTORTION + 2;

/// The targets there are once.
pub const LAST_FILTER: usize = 0;
pub const GLOBAL_ENVELOPE: usize = FILTER;
pub const GLOBAL_LFO: usize = GLOBAL_ENVELOPE + 4;
/// Time, feedback, high-pass, dry and wet.
pub const DELAY: usize = GLOBAL_LFO + 1;
/// Rate, amount, frequency, feedback and mix.
pub const PHASER: usize = DELAY + 5;
/// Rate, amount, feedback and mix.
pub const FLANGER: usize = PHASER + 5;
pub const CHORUS: usize = FLANGER + 4;
pub const ARP: usize = CHORUS + 4;
pub const PAD: usize = ARP + 2;
pub const GLIDE: usize = PAD + 2;
pub const MASTER: usize = GLIDE + 1;
pub const GLOBAL_TARGETS: usize = MASTER + 1;

/// The sources of a voice.
pub const FROM_OSCILLATORS: usize = 0;
pub const FROM_FILTERS: usize = 3;
pub const FROM_ENVELOPES: usize = 5;
pub const FROM_LFOS: usize = 8;
pub const FROM_KEY: usize = 11;
pub const FROM_VELOCITY: usize = 12;
pub const FROM_RANDOM: usize = 13;
pub const FROM_UNISON: usize = 14;
pub const FROM_ARP: usize = 15;
pub const FROM_GLOBALS: usize = 17;
/// Envelope, LFO, X, Y, wheel, bend and one that is always 1.
pub const GLOBAL_SOURCES: usize = 7;
pub const SOURCES: usize = FROM_GLOBALS + GLOBAL_SOURCES;

#[derive(Clone, Copy, PartialEq)]
pub enum Target {None, Voice(u8), Global(u8)}

/// The source of a menu's number. There is no breath, pressure or pedal here.
fn source(number: u32) -> Option<u8> {
    Some(match number {
        100..=102 => FROM_OSCILLATORS + number as usize - 100,
        110..=111 => FROM_FILTERS + number as usize - 110,
        200..=202 => FROM_ENVELOPES + number as usize - 200,
        203 => FROM_GLOBALS,
        300..=302 => FROM_LFOS + number as usize - 300,
        303 => FROM_GLOBALS + 1,
        400..=403 => FROM_GLOBALS + 2 + number as usize - 400,
        404 => FROM_KEY,
        405 => FROM_VELOCITY,
        420 => FROM_UNISON,
        430 => FROM_ARP,
        435 => FROM_ARP + 1,
        999 => FROM_RANDOM,
        1000 => FROM_GLOBALS + 6,
        _ => return None
    } as u8)
}

fn target_of(number: u32) -> Target {
    let number = number as usize;
    let oscillator = |offset| match offset {
        2 => PITCH, 3 => PITCH_LINEAR, 4 => VOLUME, 10 => PULSE_WIDTH, 20 => POSITION, 21 => DETUNE, 22 => SPREAD, 30 => X, 31 => Y,
        40 => ARP_SPEED, 50 => FM, 51 => CARRIER, 52 => MODULATOR, 60 => LOW_PASS, 61 => HIGH_PASS, _ => usize::MAX
    };
    let filter = |offset| match offset {
        1 => FREQUENCY, 2 => RESONANCE, 3 => GAIN, 4 => ENVELOPE, 5 => VELOCITY, 6 => KEYBOARD, 7 => SATURATION, 10 => TRANSITION,
        20 => VOWELS, 30 => RING, _ => usize::MAX
    };
    let (voice, start, offset) = match number {
        2..=299 => (true, number / 100 * OSCILLATOR, oscillator(number % 100)),
        300..=499 => (true, FILTERS + (number / 100 - 3) * FILTER, filter(number % 100)),
        500..=599 => (false, LAST_FILTER, filter(number % 100)),
        601..=634 if number % 10 >= 1 && number % 10 <= 4 => {
            let (which, part) = ((number - 600) / 10, number % 10 - 1);
            if which < 3 {(true, ENVELOPES + which * 4, part)} else {(false, GLOBAL_ENVELOPE, part)}
        }
        651 | 661 | 671 => (true, LFOS, (number - 651) / 10),
        681 => (false, GLOBAL_LFO, 0),
        701..=705 => (false, DELAY, number - 701),
        751..=755 => (false, PHASER, number - 751),
        801..=804 => (false, FLANGER, number - 801),
        851..=854 => (false, CHORUS, number - 851),
        900..=902 => (true, AMP, number - 900),
        950..=951 => (true, DISTORTION, number - 950),
        970 => (false, ARP, 0),
        973 => (false, ARP, 1),
        980 => (false, PAD, 0),
        982 => (false, PAD, 1),
        999 => (false, GLIDE, 0),
        1000 => (false, MASTER, 0),
        _ => return Target::None
    };
    if offset == usize::MAX {return Target::None}
    if voice {Target::Voice((start + offset) as u8)} else {Target::Global((start + offset) as u8)}
}

#[derive(Clone, Copy)]
struct Row {
    source: u8,
    scale: Option<u8>,
    scale_amount: f32,
    targets: [(Target, f32); 2]
}

/// The rows that do something.
pub struct Matrix {
    rows: [Row; ROWS.len()],
    count: usize,
    /// Which LFOs, the last the global one, and which envelopes, the mod and the global one, are needed.
    pub lfos: [bool; 4],
    pub envelopes: [bool; 2],
    /// An oscillator or a filter is a source, that takes every sample on its own.
    pub fast: bool,
    /// Such a source moves something that there is once.
    pub fast_globals: bool
}

impl Matrix {
    pub fn update(&mut self, values: &[f32]) {
        self.count = 0;
        self.lfos = [false; 4];
        self.envelopes = [false; 2];
        self.fast = false;
        self.fast_globals = false;
        for start in ROWS {
            let number = |index| values[start + index] as u32;
            let Some(from) = source(number(row::SOURCE)) else {continue};
            let scale = source(number(row::SCALE));
            let squared = |index: usize| {
                let amount = values[start + index];
                amount * amount.abs()
            };
            let targets = [(target_of(number(row::TARGET1)), squared(row::AMOUNT1)), (target_of(number(row::TARGET2)), squared(row::AMOUNT2))];
            let targets = targets.map(|(target, amount)| if amount == 0.0 {(Target::None, 0.0)} else {(target, amount)});
            if targets.iter().all(|&(target, _)| target == Target::None) {continue}
            for used in [Some(from), scale].into_iter().flatten().map(usize::from) {
                match used {
                    FROM_OSCILLATORS..FROM_ENVELOPES => {
                        self.fast = true;
                        self.fast_globals |= targets.iter().any(|(target, _)| matches!(target, Target::Global(_)));
                    }
                    FROM_LFOS..FROM_KEY => self.lfos[used - FROM_LFOS] = true,
                    _ => {}
                }
                if used == FROM_ENVELOPES + 2 {self.envelopes[0] = true}
                if used == FROM_GLOBALS {self.envelopes[1] = true}
                if used == FROM_GLOBALS + 1 {self.lfos[3] = true}
            }
            self.rows[self.count] = Row {source: from, scale, scale_amount: values[start + row::SCALE_AMOUNT], targets};
            self.count += 1;
        }
    }

    /// How far each target of the four voices is moved.
    #[inline(always)]
    pub fn move_voices(&self, sources: &[F4; SOURCES], moves: &mut [F4; VOICE_TARGETS]) {
        *moves = [ZERO; VOICE_TARGETS];
        for row in &self.rows[..self.count] {
            let mut value = sources[row.source as usize];
            if let Some(scale) = row.scale {
                let scale = sources[scale as usize];
                let one = F4::splat(1.0);
                let part = if row.scale_amount >= 0.0 {scale - one} else {scale.abs()};
                value = value * (one + part * F4::splat(row.scale_amount));
            }
            for (target, amount) in row.targets {
                if let Target::Voice(index) = target {
                    let slot = &mut moves[index as usize % VOICE_TARGETS];
                    *slot = *slot + value * F4::splat(amount);
                }
            }
        }
    }

    /// The same for what there is once, by the latest voice.
    pub fn move_globals(&self, sources: &[F4; SOURCES], lane: usize, moves: &mut [f32; GLOBAL_TARGETS]) {
        *moves = [0.0; GLOBAL_TARGETS];
        for row in &self.rows[..self.count] {
            if !row.targets.iter().any(|(target, _)| matches!(target, Target::Global(_))) {continue}
            let mut value = sources[row.source as usize].lane(lane);
            if let Some(scale) = row.scale {
                let scale = sources[scale as usize].lane(lane);
                value *= if row.scale_amount >= 0.0 {1.0 + (scale - 1.0) * row.scale_amount} else {1.0 + scale.abs() * row.scale_amount};
            }
            for (target, amount) in row.targets {
                if let Target::Global(index) = target {moves[index as usize] += value * amount}
            }
        }
    }
}

/// How a volume is moved, by the original's rule.
#[inline(always)]
pub fn moved_volume(volume: f32, moved: F4) -> F4 {
    const HIGHEST: f32 = 3.981_072;
    const LOW: f32 = 0.251_189;
    let start = F4::splat(volume);
    let up = if volume > LOW {start * crate::functions::exp2(moved * F4::splat(1.993_156_8))} else {
        start + (F4::splat(1.0) - start) * moved
    };
    let down = (start * (F4::splat(1.0) + moved)).max(ZERO);
    let changed = ZERO.above(moved).select(down, up.min(F4::splat(HIGHEST)));
    // nothing is held back where nothing moves
    moved.abs().above(ZERO).select(changed, start)
}
