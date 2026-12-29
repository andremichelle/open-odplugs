//! One operator of four voices: a phase, moved by the others, and a waveform. The loop that everything else is for.
use crate::functions::{clamp, Ramp, ZERO};
use crate::noise::{Kind, Noise, Tables};
use crate::patch::{NOISE, PHASE_MAP, SWEEP};
use crate::simd::{F4, U4};
use crate::waves::{self, Wave};
use crate::BLOCK;

pub type Signal = [F4; BLOCK];

/// A cycle of the phase, higher bits fall away.
pub const CYCLE: f32 = 67108864.0;
const MASK: u32 = 0x3ff_ffff;
const SOFT_BLOCKS: u8 = 16;
/// How far a noise moves the phase.
const NOISE_TO_PHASE: f32 = 0.33;

/// What comes from the other operators, only what is flagged counts.
pub struct Moves {
    pub phase: Signal,
    pub pitch: Signal,
    pub ring: Signal,
    pub flags: u8
}

pub const PHASE: u8 = 1;
pub const PITCH: u8 = 2;
pub const RING: u8 = 4;

/// What the patch says about the sound.
pub struct Sound<'a> {
    pub waves: &'a [Wave; waves::WAVES],
    pub wave: usize,
    pub mode: usize,
    pub map: usize,
    pub map_phase: f32,
    pub window: usize,
    /// With the tables of version 1.2.
    pub legacy: bool,
    pub depth: f32,
    pub noise_mode: usize,
    pub noise: Kind,
    pub tables: &'a Tables
}

#[derive(Clone, Copy)]
pub struct Operator {
    phase: U4,
    // the last two samples
    back: [F4; 2],
    /// Phase in a sample, and what is added whatever moves the pitch.
    pub speed: Ramp,
    pub offset: F4,
    pub hertz: F4,
    pub m: Ramp,
    pub m_target: F4,
    pub n: F4,
    pub n_target: F4,
    /// As the routes and the envelope have it, times the speed.
    pub ratio: F4,
    noise: Noise,
    noises: Signal,
    // a phase that takes over, block by block
    soft_phase: U4,
    soft_back: [F4; 2],
    soft: [u8; 4]
}

impl Operator {
    pub fn seed(&mut self, seed: u32) {self.noise.seed(seed)}

    pub fn start(&mut self, lane: usize, phase: f32) {
        self.phase = with(self.phase, lane, (phase * CYCLE) as i64 as u32 & MASK);
        self.back = self.back.map(|value| value.with(lane, 0.0));
        self.soft[lane] = 0;
    }

    /// Goes back to where the wave begins without a click.
    pub fn rephase(&mut self, lane: usize) {
        self.soft_phase = with(self.soft_phase, lane, 0);
        self.soft_back = self.soft_back.map(|value| value.with(lane, 0.0));
        self.soft[lane] = SOFT_BLOCKS;
    }

    pub fn rest(&mut self) {self.back = [F4::splat(0.0); 2]}

    pub fn render(&mut self, sound: &Sound, moves: &Moves, feedback: Option<&Ramp>, target: &mut Signal) {
        if sound.mode == NOISE {self.noise.fill(&mut self.noises, sound.noise, self.n, self.hertz, sound.tables)}
        if self.soft == [0; 4] {
            (self.phase, self.back) = self.run(sound, moves, feedback, self.phase, self.back, target);
            return;
        }
        let mut other = [F4::splat(0.0); BLOCK];
        let (phase, back) = self.run(sound, moves, feedback, self.phase, self.back, target);
        let (soft_phase, soft_back) = self.run(sound, moves, feedback, self.soft_phase, self.soft_back, &mut other);
        (self.phase, self.back, self.soft_phase, self.soft_back) = (phase, back, soft_phase, soft_back);
        let share = F4::from(self.soft.map(|left| left as f32 / SOFT_BLOCKS as f32));
        for (index, (value, other)) in target.iter_mut().zip(other).enumerate() {
            let share = (share - F4::splat(index as f32 / (BLOCK as f32 * SOFT_BLOCKS as f32))).max(F4::splat(0.0));
            *value = other + share * (*value - other);
        }
        for lane in 0..4 {
            if self.soft[lane] != 1 {
                self.soft[lane] = self.soft[lane].saturating_sub(1);
                continue;
            }
            self.soft[lane] = 0;
            self.phase = with(self.phase, lane, self.soft_phase.array()[lane]);
            for (back, soft) in self.back.iter_mut().zip(self.soft_back) {*back = back.with(lane, soft.lane(lane))}
        }
    }

    #[inline(never)]
    fn run(&self, sound: &Sound, moves: &Moves, feedback: Option<&Ramp>, phase: U4, back: [F4; 2], target: &mut Signal) -> (U4, [F4; 2]) {
        if sound.mode != 0 {return self.bent(sound, moves, feedback, phase, back, target)}
        const BACK: u8 = 8;
        const SINE: u8 = 16;
        let flags = moves.flags | if feedback.is_some() {BACK} else {0} | if sound.wave == waves::SINE {SINE} else {0};
        let feedback = feedback.copied().unwrap_or(Ramp {from: F4::splat(0.0), to: F4::splat(0.0)});
        let wave = &sound.waves[sound.wave];
        macro_rules! ways {
            ($($flags:literal)*) => {
                match flags {
                    $($flags => self.plain::<{$flags & 1 != 0}, {$flags & 2 != 0}, {$flags & 4 != 0}, {$flags & 8 != 0}, {$flags & 16 != 0}>(wave, moves, feedback, phase, back, target),)*
                    _ => (phase, back)
                }
            }
        }
        ways!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31)
    }

    #[inline(always)]
    fn plain<const PM: bool, const FM: bool, const RM: bool, const BACK: bool, const SINE: bool>(&self, wave: &Wave, moves: &Moves, feedback: Ramp, mut phase: U4, mut back: [F4; 2], target: &mut Signal) -> (U4, [F4; 2]) {
        let (mut speed, step) = (self.speed.from, self.speed.step());
        let (mut level, level_step) = (feedback.from, feedback.step());
        for (index, target) in target.iter_mut().enumerate() {
            let add = if FM {speed * (F4::splat(1.0) + moves.pitch[index]) + self.offset} else {speed + self.offset};
            speed = speed + step;
            phase = phase.add(add.to_i32());
            let mut place = phase;
            let mut shift = if PM {moves.phase[index]} else {F4::splat(0.0)};
            if BACK {
                shift = shift + returned(back, level);
                level = level + level_step;
            }
            if PM || BACK {place = place.add(shift.to_i32())}
            let mut value = if SINE {waves::sine(place)} else {waves::read(wave, place)};
            if RM {value = value * moves.ring[index]}
            if BACK {back = [value, back[0]]}
            *target = value;
        }
        if !BACK {back = [target[BLOCK - 1], target[BLOCK - 2]]}
        (phase, back)
    }

    /// The same with a phase map, a sweep or a noise.
    fn bent(&self, sound: &Sound, moves: &Moves, feedback: Option<&Ramp>, mut phase: U4, mut back: [F4; 2], target: &mut Signal) -> (U4, [F4; 2]) {
        let wave = &sound.waves[sound.wave];
        let one = F4::splat(1.0);
        let read = |place: U4| if sound.wave == waves::SINE {waves::sine(place)} else {waves::read(wave, place)};
        let shift = U4::splat((sound.map_phase * CYCLE) as u32);
        let (mut speed, step) = (self.speed.from, self.speed.step());
        let (mut m, m_step) = (self.m.from, self.m.step());
        for (index, target) in target.iter_mut().enumerate() {
            let pitch = if moves.flags & PITCH != 0 {one + moves.pitch[index]} else {one};
            phase = phase.add((speed * pitch + self.offset).to_i32());
            speed = speed + step;
            let mut place = phase;
            if moves.flags & PHASE != 0 {place = place.add(moves.phase[index].to_i32())}
            if let Some(feedback) = feedback {
                let level = feedback.from + feedback.step() * F4::splat(index as f32);
                place = place.add(returned(back, level).to_i32());
            }
            let noise = self.noises[index];
            let mut value = match sound.mode {
                PHASE_MAP => read(map(sound.map, part(place), clamp(m, 0.03, 0.97)).add(shift)),
                SWEEP => {
                    let part = part(place);
                    let turns = (m * F4::splat(sound.depth) + one).max(F4::splat(0.0));
                    let inner = part * turns;
                    window(sound, place, part) * read(((inner - inner.floor()) * F4::splat(CYCLE)).to_u32())
                }
                _ => match sound.noise_mode {
                    0 => read(place.add((m * noise * F4::splat(CYCLE * NOISE_TO_PHASE)).to_i32())),
                    1 => read(place) + m * noise,
                    2 => {
                        let value = read(place);
                        value + m * (noise - value)
                    }
                    3 => read(place) * (one + m * noise),
                    _ => (read(place) + one) * (one + m * noise) - one
                }
            };
            m = m + m_step;
            if moves.flags & RING != 0 {value = value * moves.ring[index]}
            back = [value, back[0]];
            *target = value;
        }
        (phase, back)
    }
}

fn with(value: U4, lane: usize, bits: u32) -> U4 {
    let mut values = value.array();
    values[lane] = bits;
    U4::from(values)
}

/// The mean of the last two samples, squared where the level is below zero.
#[inline(always)]
fn returned([a, b]: [F4; 2], level: F4) -> F4 {
    let mean = (a + b) * F4::splat(0.5);
    F4::splat(ZERO).above(level).select(mean * mean, mean) * level
}

/// The phase as 0 to 1.
#[inline(always)]
fn part(phase: U4) -> F4 {phase.and(MASK).signed() * F4::splat(1.0 / CYCLE)}

/// Where the wave is read, `x` and `m` from 0 to 1.
#[inline(always)]
fn map(shape: usize, x: F4, m: F4) -> U4 {
    let [one, half, quarter, most] = [1.0, 0.5, 0.25, 0.75].map(F4::splat);
    let rest = one - m;
    let below = |edge: F4, yes: F4, no: F4| edge.above(x).select(yes, no);
    let place = match shape {
        0 => {
            let edge = half * rest;
            below(edge, x * half / edge, half + (x - edge) * half / (one - edge))
        }
        1 => x / rest,
        2 => below(m, quarter, quarter + (x - m) / rest),
        3 => below(half, (x / rest).min(half), half + ((x - half) / rest).min(half)),
        4 => {
            let (a, b) = (half * m, half * rest);
            below(a + b, quarter + ((x - a) / rest).max(F4::splat(0.0)), most + ((x - (m + b)) / rest).max(F4::splat(0.0)))
        }
        _ => {
            let a = quarter * rest;
            let b = one - a;
            below(a, x / rest, below(b, quarter + (x - a) / (one + m), most + (x - b) / rest))
        }
    };
    // one and more is held where the map holds, only 2 and 4 go round
    let place = if matches!(shape, 2 | 4) {place} else {place.min(F4::splat(0.999_999_94))};
    (place * F4::splat(CYCLE)).to_u32()
}

#[inline(always)]
fn window(sound: &Sound, place: U4, x: F4) -> F4 {
    let one = F4::splat(1.0);
    match sound.window {
        0 => one - x,
        1 => one - (x + x - one).abs(),
        2 => (F4::splat(2.0) * (one - x)).min(one),
        3 => (x.min(one - x) * F4::splat(4.0)).min(one),
        4 => waves::read(&sound.waves[waves::HANN], place),
        5 => waves::read(&sound.waves[waves::table(waves::BLACKMAN_HARRIS, sound.legacy)], place),
        _ => waves::read(&sound.waves[waves::TUKEY], place)
    }
}
