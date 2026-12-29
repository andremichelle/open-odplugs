//! One oscillator of four voices, every kind of the original.
use crate::functions::{clamp, exp2, semitones, tan_pi, Buffer, Chunk, Line, Random, Third, CHUNK, ZERO};
use crate::matrix::target as to;
use crate::simd::{F4, U4};
use crate::tables::{offset, read, STRIDE, WAVE};

/// Where the bank has the modulator, between is the wave that comes after the carrier.
pub const MODULATOR: usize = 2;
const HIGHEST: f32 = 20480.0;
const TURN: f32 = 4294967296.0;
/// Seconds from one drift to the next.
const DRIFT_SECONDS: f32 = 5.0;
const DRIFT_RANGE: f32 = 0.2;
/// The noise of the chiptune oscillator draws a value for so much of a turn.
const NOISE_PART: f32 = 90.0 / 512.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {Off, Analog, Wavetable, Multi, Vector, Chiptune, Frequency, Phase, Noise, Drawn}

/// What all voices share. Pairs are values at both ends of the chunk.
#[derive(Clone, Copy)]
pub struct Settings {
    pub kind: Kind,
    pub reset: bool,
    pub sync: bool,
    /// Octave, semitones and cents.
    pub ratio: f32,
    pub pulse: bool,
    pub width: [f32; 2],
    pub drift: f32,
    pub position: [f32; 2],
    pub position_mod: f32,
    pub from_lfo: bool,
    pub multi_position: f32,
    pub detune: f32,
    pub spread: f32,
    pub x: [f32; 2],
    pub y: [f32; 2],
    pub noise: bool,
    pub arp: bool,
    pub arp_speed: f32,
    pub steps: [f32; 3],
    pub step_count: u32,
    pub fm: f32,
    pub exponential: bool,
    /// The modulator's frequency to the carrier's.
    pub modulator: f32,
    pub low_pass: f32,
    pub high_pass: f32
}

/// Where oscillator 1 started over, for the ones that follow it.
#[derive(Clone, Copy)]
pub struct Starts {pub over: [U4; CHUNK], pub at: [U4; CHUNK]}

/// What every oscillator of the group gets.
pub struct Pitch {
    pub sample_rate: f32,
    pub target: F4,
    pub detune: F4,
    pub bend: f32,
    /// What is left of a glide after the chunk.
    pub glide: f32
}

#[derive(Clone, Copy)]
pub struct Oscillator {
    phase: [U4; 4],
    step: [U4; 4],
    /// The frequency on its way to the note's.
    pub base: F4,
    drift: [F4; 2],
    drift_at: F4,
    arp_at: F4,
    arp_step: U4,
    values: [F4; 2],
    phases: [F4; 2],
    low: F4,
    high: F4,
    held: F4,
    third: Third,
    third_noise: Third,
    blocked: [F4; 2]
}

impl Oscillator {
    pub fn init(&mut self, random: &mut Random) {
        self.phase = [U4::splat(0); 4];
        self.step = [U4::splat(0); 4];
        self.base = F4::splat(440.0);
        self.drift = [random.bipolar(), random.bipolar()];
        self.drift_at = ZERO;
        self.arp_at = ZERO;
        self.arp_step = U4::splat(0);
        self.values = [ZERO; 2];
        self.held = ZERO;
        self.clear(U4::splat(u32::MAX));
    }

    fn clear(&mut self, lanes: U4) {
        self.third.clear(lanes);
        self.third_noise.clear(lanes);
        for value in self.blocked.iter_mut().chain(&mut self.phases).chain([&mut self.low, &mut self.high]) {
            *value = lanes.select(ZERO, *value);
        }
    }

    /// A note begins in some lanes.
    pub fn start(&mut self, lanes: U4, settings: &Settings, last: F4, shuffle: U4, free: U4, random: &mut Random) {
        self.base = lanes.select(last, self.base);
        self.arp_at = lanes.select(ZERO, self.arp_at);
        self.arp_step = lanes.choose(U4::splat(0), self.arp_step);
        let shuffle = if settings.kind == Kind::Multi {free} else {shuffle};
        for phase in &mut self.phase {*phase = shuffle.choose(random.next(), *phase)}
        if settings.reset {
            for phase in &mut self.phase {*phase = lanes.choose(U4::splat(0), *phase)}
            self.clear(lanes);
        }
    }

    /// Everything as if it never played.
    pub fn restart(&mut self) {
        self.phase = [U4::splat(0); 4];
        self.clear(U4::splat(u32::MAX));
    }

    #[inline(always)]
    fn frequency(&mut self, settings: &Settings, pitch: &Pitch, moves: &[F4], other: F4) -> F4 {
        self.base = pitch.target + (self.base - pitch.target) * F4::splat(pitch.glide);
        let bent = F4::splat(pitch.bend) + moves[to::PITCH] * F4::splat(24.0) + other;
        let frequency = self.base * F4::splat(settings.ratio) * pitch.detune * semitones(bent);
        frequency + frequency * moves[to::PITCH_LINEAR] * F4::splat(2.0)
    }

    /// The first step of a phase in this chunk, and how it changes. The last one gets there.
    #[inline(always)]
    fn turn(&mut self, index: usize, chunk: &Chunk, frequency: F4, pitch: &Pitch) -> [U4; 2] {
        let target = (frequency * F4::splat(TURN / pitch.sample_rate)).to_i32();
        let from = chunk.fresh.choose(target, self.step[index]);
        self.step[index] = target;
        [from, (target.sub(from).signed() * F4::splat(chunk.step)).to_i32()]
    }

    /// Reads a phase sample by sample, starts over with oscillator 1 where it has to.
    #[inline(always)]
    fn run(&mut self, chunk: &Chunk, [mut step, change]: [U4; 2], full: bool, follow: Option<&Starts>,
           starts: Option<&mut Starts>, out: &mut Buffer, mut value: impl FnMut(U4, usize) -> F4) {
        let mut phase = self.phase[0];
        if let Some(lead) = follow {
            for index in 0..chunk.length {
                step = step.add(change);
                phase = lead.over[index].choose(lead.at[index], phase);
                let part = if full {step} else {(step.signed() * F4::splat(1.0 / 3.0)).to_i32()};
                let mut last = ZERO;
                for _ in 0..3 {
                    last = self.third.next(value(phase, index));
                    phase = phase.add(part);
                }
                // without the constant part
                let clean = last - self.blocked[0] + self.blocked[1] * F4::splat(0.995);
                self.blocked = [last, clean];
                out[index] = clean;
            }
        } else if let Some(starts) = starts {
            for index in 0..chunk.length {
                step = step.add(change);
                out[index] = value(phase, index);
                let next = phase.add(step);
                starts.over[index] = next.below(phase).without(step.sar::<31>());
                starts.at[index] = next;
                phase = next;
            }
        } else {
            for index in 0..chunk.length {
                step = step.add(change);
                out[index] = value(phase, index);
                phase = phase.add(step);
            }
        }
        self.phase[0] = phase;
    }

    /// `position` is the envelope or LFO that moves the wavetable.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, chunk: &Chunk, settings: &Settings, pitch: &Pitch, moves: &[F4], position: F4, table: &[f32],
                  lead: Option<&Starts>, mut starts: Option<&mut Starts>, random: &mut Random, out: &mut Buffer) {
        let follow = if settings.sync {lead} else {None};
        match settings.kind {
            Kind::Off => {}
            Kind::Analog => {
                let drift = if settings.drift > 0.0 {self.wander(chunk, pitch.sample_rate, random)} else {ZERO};
                let other = drift * F4::splat(settings.drift * DRIFT_RANGE);
                let frequency = self.held_in(settings, pitch, moves, other);
                let step = self.turn(0, chunk, frequency, pitch);
                let place = offset(frequency);
                if !settings.pulse {
                    return self.run(chunk, step, false, follow, starts, out, #[inline(always)] |phase, _| read(table, place, phase));
                }
                let mut width = chunk.between(settings.width);
                let mut moved = chunk.line(&mut self.values[0], moves[to::PULSE_WIDTH] * F4::splat(0.5));
                let shapes: [(U4, F4); CHUNK] = core::array::from_fn(#[inline(always)] |_| {
                    let width = width.next() + moved.next();
                    let part = width - width.floor();
                    let scale = part.max(F4::splat(1.0) - part) * F4::splat(0.6);
                    ((part * F4::splat(TURN)).to_u32(), scale)
                });
                // the original gives the pulse three whole steps where it starts over with oscillator 1
                self.run(chunk, step, true, follow, starts, out, #[inline(always)] |phase, index| {
                    let (ahead, scale) = shapes[index];
                    (read(table, place, phase) - read(table, place, phase.add(ahead))) * scale
                });
            }
            Kind::Drawn => {
                let frequency = self.held_in(settings, pitch, moves, ZERO);
                let step = self.turn(0, chunk, frequency, pitch);
                let place = offset(frequency);
                self.run(chunk, step, false, follow, starts, out, #[inline(always)] |phase, _| read(table, place, phase));
            }
            Kind::Wavetable => {
                let frequency = self.held_in(settings, pitch, moves, ZERO);
                let step = self.turn(0, chunk, frequency, pitch);
                let place = offset(frequency);
                let mut smooth = chunk.between(settings.position);
                let mut moved = chunk.line(&mut self.values[0], moves[to::POSITION] + position * F4::splat(settings.position_mod));
                let places: [(U4, F4); CHUNK] = core::array::from_fn(#[inline(always)] |_| {
                    let (wave, part) = between_waves(smooth.next() + moved.next());
                    (place.add(wave), part)
                });
                self.run(chunk, step, false, follow, starts, out, #[inline(always)] |phase, index| {
                    let (place, part) = places[index];
                    let left = read(table, place, phase);
                    left + (read(table, place.add(U4::splat(WAVE as u32)), phase) - left) * part
                });
            }
            Kind::Vector => {
                let frequency = self.held_in(settings, pitch, moves, ZERO);
                let step = self.turn(0, chunk, frequency, pitch);
                let place = offset(frequency);
                let (mut x, mut y) = (chunk.between(settings.x), chunk.between(settings.y));
                let mut moved_x = chunk.line(&mut self.values[0], moves[to::X]);
                let mut moved_y = chunk.line(&mut self.values[1], moves[to::Y]);
                let places: [(F4, F4); CHUNK] = core::array::from_fn(#[inline(always)] |_|
                    (clamp(x.next() + moved_x.next(), 0.0, 1.0), clamp(y.next() + moved_y.next(), 0.0, 1.0)));
                let corners: [U4; 4] = core::array::from_fn(|corner| place.add(U4::splat((corner * WAVE) as u32)));
                self.run(chunk, step, false, follow, starts, out, #[inline(always)] |phase, index| {
                    let (x, y) = places[index];
                    let [a, b, c, d] = corners.map(#[inline(always)] |place| read(table, place, phase));
                    let (bottom, top) = (a + (d - a) * x, b + (c - b) * x);
                    bottom + (top - bottom) * y
                });
            }
            Kind::Chiptune => {
                let other = if settings.arp {self.play_steps(chunk, settings, pitch, moves)} else {ZERO};
                let frequency = self.held_in(settings, pitch, moves, other);
                let step = self.turn(0, chunk, frequency, pitch);
                if settings.noise {
                    self.crackle(chunk, step, follow.is_some(), random, out);
                    if let Some(starts) = starts {starts.over = [U4::splat(0); CHUNK]}
                    return;
                }
                let place = offset(frequency);
                self.run(chunk, step, false, follow, starts, out, #[inline(always)] |phase, _| read(table, place, phase));
            }
            Kind::Multi => {
                let frequency = self.frequency(settings, pitch, moves, ZERO);
                let detune = (F4::splat(settings.detune) + moves[to::DETUNE]).max(ZERO);
                let spread = (F4::splat(settings.spread) + moves[to::SPREAD]) * F4::splat(0.5);
                let mut place = U4::splat(0);
                *out = [ZERO; CHUNK];
                for voice in 0..4 {
                    let away = F4::splat([0.97, -0.348, 0.238, -1.0][voice]) * detune;
                    let frequency = clamp(frequency * exp2(away * F4::splat(1.0 / 12.0)), -HIGHEST, HIGHEST);
                    if voice == 0 {place = offset(frequency)}
                    let [mut step, change] = self.turn(voice, chunk, frequency, pitch);
                    let position = F4::splat(settings.multi_position) + F4::splat(voice as f32 - 1.5) * spread + moves[to::POSITION];
                    let (wave, part) = between_waves(position);
                    let left = place.add(wave);
                    let right = left.add(U4::splat(WAVE as u32));
                    let mut phase = self.phase[voice];
                    for index in 0..chunk.length {
                        step = step.add(change);
                        let low = read(table, left, phase);
                        out[index] = out[index] + (low + (read(table, right, phase) - low) * part) * F4::splat(0.25);
                        let next = phase.add(step);
                        if voice == 3 {
                            if let Some(starts) = &mut starts {
                                starts.over[index] = next.below(phase).without(step.sar::<31>());
                                starts.at[index] = next;
                            }
                        }
                        phase = next;
                    }
                    self.phase[voice] = phase;
                }
            }
            Kind::Frequency | Kind::Phase => self.modulate(chunk, settings, pitch, moves, table, starts, out),
            Kind::Noise => {
                let rate = F4::splat(1.0 / pitch.sample_rate);
                let one = F4::splat(1.0);
                let share = |base: f32, moved: F4| {
                    let frequency = clamp(F4::splat(base) * semitones(moved * F4::splat(64.0)), 20.0, 20000.0);
                    let tangent = tan_pi(frequency * rate);
                    tangent / (one + tangent)
                };
                let mut low = chunk.line(&mut self.values[0], share(settings.low_pass, moves[to::LOW_PASS]));
                let mut high = chunk.line(&mut self.values[1], share(settings.high_pass, moves[to::HIGH_PASS]));
                for value in &mut out[..chunk.length] {
                    let step = (random.bipolar() - self.low) * low.next();
                    let passed = step + self.low;
                    self.low = step + passed;
                    let step = (passed - self.high) * high.next();
                    let below = step + self.high;
                    self.high = step + below;
                    *value = passed - below;
                }
                if let Some(starts) = starts {starts.over = [U4::splat(0); CHUNK]}
            }
        }
    }

    #[inline(always)]
    fn held_in(&mut self, settings: &Settings, pitch: &Pitch, moves: &[F4], other: F4) -> F4 {
        clamp(self.frequency(settings, pitch, moves, other), -HIGHEST, HIGHEST)
    }

    /// The slow way of an analog oscillator out of tune and back.
    fn wander(&mut self, chunk: &Chunk, sample_rate: f32, random: &mut Random) -> F4 {
        let at = self.drift_at + F4::splat(chunk.length as f32 / (DRIFT_SECONDS * sample_rate));
        let over = at.reaches(F4::splat(1.0));
        if over.any() {
            self.drift = [over.select(self.drift[1], self.drift[0]), over.select(random.bipolar(), self.drift[1])];
        }
        self.drift_at = over.select(ZERO, at);
        self.drift[0] + (self.drift[1] - self.drift[0]) * self.drift_at
    }

    fn play_steps(&mut self, chunk: &Chunk, settings: &Settings, pitch: &Pitch, moves: &[F4]) -> F4 {
        let speed = F4::splat(settings.arp_speed / pitch.sample_rate * chunk.length as f32) * semitones(moves[to::ARP_SPEED] * F4::splat(24.0));
        let at = self.arp_at + speed;
        let over = at.above(F4::splat(1.0));
        self.arp_at = at - over.select(at.floor(), ZERO);
        let next = self.arp_step.sub(over);
        self.arp_step = next.below(U4::splat(settings.step_count)).choose(next, U4::splat(0));
        F4::from(self.arp_step.array().map(|step| settings.steps[step as usize % 3]))
    }

    /// The noise that holds a value for a part of the pitch's turn.
    fn crackle(&mut self, chunk: &Chunk, [mut step, change]: [U4; 2], three: bool, random: &mut Random, out: &mut Buffer) {
        for value in &mut out[..chunk.length] {
            step = step.add(change);
            let length = step.signed() * F4::splat(1.0 / TURN);
            let mut last = ZERO;
            for _ in 0..if three {3} else {1} {
                let at = self.phases[0] + length;
                let over = at.above(F4::splat(NOISE_PART));
                self.phases[0] = over.select(ZERO, at);
                if over.any() {
                    let drawn = (random.next().shr::<28>().to_f32() - F4::splat(8.0)) * F4::splat(0.125);
                    self.held = over.select(drawn, self.held);
                }
                for _ in 0..3 {last = self.third_noise.next(self.held)}
                if three {last = self.third.next(last)}
            }
            if three {
                let clean = last - self.blocked[0] + self.blocked[1] * F4::splat(0.995);
                self.blocked = [last, clean];
                last = clean;
            }
            *value = last;
        }
    }

    /// The carrier with its frequency or its phase moved by the modulator.
    #[allow(clippy::too_many_arguments)]
    fn modulate(&mut self, chunk: &Chunk, settings: &Settings, pitch: &Pitch, moves: &[F4], table: &[f32],
                mut starts: Option<&mut Starts>, out: &mut Buffer) {
        let frequency = self.held_in(settings, pitch, moves, ZERO);
        let ratio = F4::splat(settings.modulator) * semitones((moves[to::MODULATOR] - moves[to::CARRIER]) * F4::splat(24.0));
        let modulator = clamp(frequency * ratio, -HIGHEST, HIGHEST);
        let [mut step, change] = self.turn(1, chunk, modulator, pitch);
        let place = offset(modulator);
        let mut carrier: Line = chunk.line(&mut self.values[0], frequency);
        let amount = F4::splat(settings.fm) + moves[to::FM];
        let is_phase = settings.kind == Kind::Phase;
        let mut amount = chunk.line(&mut self.values[1], if is_phase {amount} else {amount.max(ZERO)});
        let modulating = &table[MODULATOR * WAVE..];
        let turn = F4::splat(TURN / pitch.sample_rate);
        let (mut phase, mut other) = (self.phase[0], self.phase[1]);
        for index in 0..chunk.length {
            step = step.add(change);
            let moved = read(modulating, place, other) * amount.next();
            other = other.add(step);
            let frequency = carrier.next();
            let next;
            if is_phase {
                // the level is that of the pitch and of how fast the phase moves. The original reads the one after
                // it, and in the last one the wave after it, which it is heard by
                let speed = (moved - self.phases[1]) * F4::splat(pitch.sample_rate);
                self.phases = [moved, self.phases[0]];
                let place = offset(frequency + speed).add(U4::splat(STRIDE as u32));
                let ahead = ((moved - moved.floor()) * F4::splat(TURN)).to_u32();
                out[index] = read(table, place, phase.add(ahead));
                next = phase.add((frequency * turn).to_i32());
                if let Some(starts) = &mut starts {starts.over[index] = next.below(phase).without(frequency.bits().sar::<31>())}
            } else {
                let frequency = if settings.exponential {frequency * exp2(clamp(moved * F4::splat(2.0), -30.0, 30.0))} else {
                    frequency + moved * frequency * F4::splat(15.0)
                };
                let frequency = clamp(frequency, -HIGHEST, HIGHEST);
                out[index] = read(table, offset(frequency), phase);
                next = phase.add((frequency * turn).to_i32());
                if let Some(starts) = &mut starts {starts.over[index] = next.below(phase).without(frequency.bits().sar::<31>())}
            }
            if let Some(starts) = &mut starts {starts.at[index] = next}
            phase = next;
        }
        (self.phase[0], self.phase[1]) = (phase, other);
    }
}

/// Which wave is to the left of a position from 0 to 1, as the start of its table, and how far the right one is in.
#[inline(always)]
fn between_waves(position: F4) -> (U4, F4) {
    let place = clamp(position, 0.0, 1.0) * F4::splat(3.0);
    let left = place.floor().min(F4::splat(2.0));
    (left.to_u32().mul(U4::splat(WAVE as u32)), place - left)
}
