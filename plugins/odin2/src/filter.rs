//! The filters of four voices, or of both sides after them.
use crate::functions::{clamp, cos_pi, exp2, semitones, sin_pi, tan_pi, tanh, Buffer, Chunk, Line, ZERO};
use crate::matrix::target as to;
use crate::simd::{F4, U4};
use core::array::from_fn;

/// Room for 25 ms at 192 kHz.
const COMB: usize = 8192;
const LONGEST: f32 = 1.0 / 40.0;
const RADIUS: f32 = 0.996;
const RESONATOR: f32 = 0.08;
const VOWELS: [[f32; 2]; 8] = [[1000.0, 1400.0], [500.0, 2300.0], [320.0, 3200.0], [500.0, 1000.0],
    [320.0, 800.0], [700.0, 1800.0], [500.0, 1500.0], [320.0, 1650.0]];
const COEFFICIENTS: usize = 11;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {Off, Ladder(u8), Sem, Diode, Korg {low: bool}, Comb, Formant, Ring}

impl Kind {
    pub fn of(number: u32) -> Self {
        match number {
            2..=7 => Self::Ladder(number as u8 - 2),
            15 => Self::Sem,
            19 => Self::Diode,
            24 | 25 => Self::Korg {low: number == 24},
            30 => Self::Comb,
            35 => Self::Formant,
            40 => Self::Ring,
            _ => Self::Off
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub kind: Kind,
    /// The frequency where the chunk ends.
    pub frequency: f32,
    pub resonance: f32,
    pub velocity: f32,
    pub envelope: f32,
    pub keyboard: f32,
    pub saturation: f32,
    pub transition: f32,
    pub vowels: f32,
    /// A curve through both vowels, for each resonator.
    pub curves: [[f32; 3]; 2],
    pub negative: bool,
    pub ring: f32
}

pub fn vowel_curves(left: usize, right: usize) -> [[f32; 3]; 2] {
    from_fn(|index| {
        let (from, to) = (VOWELS[left.min(7)][index], VOWELS[right.min(7)][index]);
        let middle = from * libm::sqrtf(to / from);
        [2.0 * to - 4.0 * middle + 2.0 * from, 4.0 * middle - 3.0 * from - to, from]
    })
}

/// How loud the resonators are at a sample rate.
fn formant_gain(rate: f32) -> f32 {
    let decibels = if rate < 88200.0 {(rate - 44100.0) * -11.0 / 44100.0} else {(rate - 88200.0) * -7.0 / 104400.0 - 11.0};
    libm::exp10f(decibels / 20.0) * 0.35
}

/// The notes the lanes play.
pub struct Notes {pub key: F4, pub velocity: F4, pub envelope: F4}

pub struct Filter {
    pub kind: Kind,
    state: [F4; 4],
    coefficients: [F4; COEFFICIENTS],
    moving: [F4; 3],
    ring: U4,
    ring_step: F4,
    delay: F4,
    /// How much was written since the note began, before that there is silence.
    age: F4,
    at: usize,
    comb: [F4; COMB]
}

impl Filter {
    pub fn start(&mut self, lanes: U4) {
        for value in &mut self.state {*value = lanes.select(ZERO, *value)}
        self.age = lanes.select(ZERO, self.age);
    }

    /// What went wrong must not stay.
    pub fn heal(&mut self) {
        for value in &mut self.state {*value = F4::splat(1e15).above(value.abs()).keep(*value)}
    }

    #[inline(always)]
    fn glide<const N: usize>(&mut self, chunk: &Chunk, targets: [F4; N]) -> [Line; N] {
        from_fn(|index| chunk.line(&mut self.coefficients[index], targets[index]))
    }

    pub fn render(&mut self, chunk: &Chunk, settings: &Settings, notes: &Notes, moves: &[F4], rate: f32, sound: &mut Buffer) {
        let everyone = U4::splat(u32::MAX);
        let changed = Chunk {fresh: if self.kind == settings.kind {chunk.fresh} else {everyone}, ..*chunk};
        if self.kind != settings.kind {
            self.kind = settings.kind;
            self.start(everyone);
        }
        let chunk = &changed;
        let sound = &mut sound[..chunk.length];
        let one = F4::splat(1.0);
        let keyboard = (F4::splat(settings.keyboard) + moves[to::KEYBOARD]).max(ZERO);
        let velocity = (F4::splat(settings.velocity) + moves[to::VELOCITY]).max(ZERO);
        let envelope = F4::splat(settings.envelope) + moves[to::ENVELOPE];
        let (push, hit, swing) = (keyboard * notes.key, velocity * notes.velocity, envelope * notes.envelope);
        // The original moves nothing when these add up to exactly nothing, so a keyboard of 1 and an envelope of -1
        // cancel each other. Factory presets are made with it.
        let moved = (moves[to::FREQUENCY] + keyboard + envelope + velocity).abs().above(ZERO);
        // the tangent of the frequency, where the filter turns
        let tangent = || {
            let away = moves[to::FREQUENCY] * F4::splat(64.0) + push + (swing + hit) * F4::splat(64.0);
            let away = moved.select(away, ZERO);
            let frequency = clamp(F4::splat(settings.frequency) * semitones(away), 20.0, 20000.0);
            tan_pi((frequency * F4::splat(1.0 / rate)).min(F4::splat(0.497)))
        };
        let resonance = |full: f32, base: f32, range: f32, min: f32, max: f32|
            clamp(F4::splat(settings.resonance * full + base) + moves[to::RESONANCE] * F4::splat(range), min, max);
        let mut drive = chunk.line(&mut self.moving[0],
            (F4::splat(settings.saturation * 2.0) + moves[to::SATURATION] * F4::splat(2.0)).max(ZERO));
        let driven = settings.saturation > 0.0 || moves[to::SATURATION].abs().above(ZERO).any();
        let mut saturate = |value: F4, factor: f32| {
            if !driven {return value}
            let drive = drive.next();
            let mixed = value + drive * (tanh(value * F4::splat(factor)) - value);
            let pushed = tanh(value * drive * F4::splat(factor));
            drive.reaches(one).select(pushed, drive.above(F4::splat(0.01)).select(mixed, value))
        };
        match settings.kind {
            Kind::Off => {}
            Kind::Ladder(taps) => {
                let g = tangent();
                let k = resonance(3.88, 0.0, 4.0, 0.0, 3.88);
                let (below, share) = (one / (one + g), g / (one + g));
                let square = share * share;
                let level = one / (one + k * square * square);
                let mut lines = self.glide(chunk, [share, below, k, level]);
                let mut state = self.state;
                let mix = [[0.0, 0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 4.0, -8.0, 4.0],
                    [0.0, 2.0, -2.0, 0.0, 0.0], [1.0, -4.0, 6.0, -4.0, 1.0], [1.0, -2.0, 1.0, 0.0, 0.0]][taps as usize % 6].map(F4::splat);
                for value in sound {
                    let [share, below, k, level] = from_fn(#[inline(always)] |index| lines[index].next());
                    let sum = ((state[0] * share + state[1]) * share + state[2]) * share + state[3];
                    let entry = (*value - k * sum * below) * level;
                    let mut last = entry;
                    let mut output = entry * mix[0];
                    for (state, mix) in state.iter_mut().zip(&mix[1..]) {
                        let step = (last - *state) * share;
                        last = step + *state;
                        *state = step + last;
                        output = output + last * *mix;
                    }
                    *value = saturate(output, 3.5);
                }
                self.state = state;
            }
            Kind::Sem => {
                let g = tangent();
                let quality = settings.resonance * settings.resonance;
                let quality = clamp(F4::splat(24.5 * quality * quality + 0.5) + moves[to::RESONANCE] * F4::splat(24.5), 0.5, 25.0);
                let damp = one / quality;
                let mut lines = self.glide(chunk, [g, one / (one + (damp + g) * g), damp]);
                let shift = clamp(F4::splat(settings.transition) + moves[to::TRANSITION] * F4::splat(2.0), -1.0, 1.0);
                let mut shift = chunk.line(&mut self.moving[1], shift);
                let [mut first, mut second, ..] = self.state;
                for value in sound {
                    let [g, level, damp] = from_fn(#[inline(always)] |index| lines[index].next());
                    let high = level * (*value - (damp + g) * first - second);
                    let band = g * high + first;
                    let low = g * band + second;
                    let stop = *value - damp * band;
                    first = g * high + band;
                    second = g * band + low;
                    let shift = shift.next();
                    let far = ZERO.above(shift).select(low, high);
                    *value = stop + (far - stop) * shift.abs();
                }
                (self.state[0], self.state[1]) = (first, second);
            }
            Kind::Diode => {
                let g = tangent();
                let half = F4::splat(0.5);
                let k = resonance(16.0, 0.0, 16.0, 0.0, 16.0);
                let bottom = one + g;
                let g4 = half * g / bottom;
                let b3 = one / (bottom - half * g * g4);
                let g3 = half * g * b3;
                let b2 = one / (bottom - half * g * g3);
                let g2 = half * g * b2;
                let b1 = one / (bottom - g * g2);
                let level = one / (one + k * g4 * g3 * g2 * g * b1);
                let mut lines = self.glide(chunk, [g, g / bottom, one / bottom, g4, b3, g3, b2, g2, b1, k, level]);
                let [mut z1, mut z2, mut z3, mut z4] = self.state;
                for value in sound {
                    let [g, share, b4, g4, b3, g3, b2, g2, b1, k, level] = from_fn(#[inline(always)] |index| lines[index].next());
                    let low = half * g;
                    let out4 = b4 * z4;
                    let out3 = b3 * (z3 + out4 * low);
                    let out2 = b2 * (z2 + out3 * low);
                    let out1 = b1 * (z1 + out2 * g);
                    let sum = ((out1 * g2 + out2) * g3 + out3) * g4 + out4;
                    let entry = (*value * (one + F4::splat(0.3) * k) - k * sum) * level;
                    let stage = |input: F4, state: &mut F4| {
                        let step = (input - *state) * share;
                        let output = step + *state;
                        *state = step + output;
                        output
                    };
                    let first = stage(entry * (one + g * b1 * g2) + out2 + g2 * out1, &mut z1);
                    let second = stage((first * (one + g2 * g3) + out3 + g3 * out2) * half, &mut z2);
                    let third = stage((second * (one + g3 * g4) + out4 + g4 * out3) * half, &mut z3);
                    *value = saturate(stage(third * half, &mut z4), 3.5);
                }
                self.state = [z1, z2, z3, z4];
            }
            Kind::Korg {low} => {
                let g = tangent();
                let k = resonance(1.95, 0.01, 2.0, 0.01, 1.96);
                let (below, share) = (one / (one + g), g / (one + g));
                let level = one / (one - k * share + k * share * share);
                let mut lines = self.glide(chunk, [share, below, k, level]);
                let [mut z1, mut z2, mut z3, _] = self.state;
                for value in sound {
                    let [share, below, k, level] = from_fn(#[inline(always)] |index| lines[index].next());
                    let pass = |input: F4, state: &mut F4| {
                        let step = (input - *state) * share;
                        let output = step + *state;
                        *state = step + output;
                        output
                    };
                    let output = if low {
                        let first = pass(*value, &mut z1);
                        let entry = level * (first + (k * (one - share) * z2 - z3) * below);
                        let output = pass(entry, &mut z2);
                        pass(k * output, &mut z3);
                        output
                    } else {
                        let first = *value - pass(*value, &mut z1);
                        let entry = level * (first + (z3 - share * z2) * below);
                        let raised = k * entry;
                        let high = raised - pass(raised, &mut z2);
                        pass(high, &mut z3);
                        entry
                    };
                    *value = saturate(output, 3.0);
                }
                (self.state[0], self.state[1], self.state[2]) = (z1, z2, z3);
            }
            Kind::Comb => {
                let away = (moves[to::FREQUENCY] + swing + (F4::splat(settings.velocity) + moves[to::VELOCITY]) * notes.velocity)
                    * F4::splat(48.0) + (F4::splat(settings.keyboard) + moves[to::KEYBOARD]) * notes.key;
                let amount = moves[to::FREQUENCY] + F4::splat(settings.velocity) + moves[to::VELOCITY] + envelope;
                let keyboard = F4::splat(settings.keyboard) + moves[to::KEYBOARD];
                let away = amount.abs().above(ZERO).select(away, keyboard.abs().above(ZERO).select(away, ZERO));
                let target = F4::splat(1.0 / settings.frequency.max(40.0));
                let start = chunk.fresh.select(target, self.coefficients[0]);
                self.coefficients[0] = target + (start - target) * F4::splat(libm::powf(0.999, chunk.length as f32));
                let time = (self.coefficients[0] * semitones(ZERO - away)).min(F4::splat(LONGEST));
                let time = clamp(time * F4::splat(rate), 1.0, (COMB - 2) as f32);
                let mut time = chunk.line(&mut self.delay, time);
                let sign = F4::splat(if settings.negative {-1.0} else {1.0});
                let mut back = chunk.line(&mut self.moving[1], resonance(1.0, 0.0, 1.0, 0.0, 1.0) * sign);
                for value in sound {
                    let time = time.next();
                    let whole = time.floor();
                    let part = time - whole;
                    let heard = self.age.reaches(whole);
                    let (delays, later) = (whole.to_u32().array(), self.age.above(whole));
                    let newer = F4::from(from_fn(|lane| self.comb[self.at.wrapping_sub(delays[lane] as usize) & (COMB - 1)].lane(lane)));
                    let older = F4::from(from_fn(|lane| self.comb[self.at.wrapping_sub(delays[lane] as usize + 1) & (COMB - 1)].lane(lane)));
                    let output = heard.keep(newer) * (one - part) + later.keep(older) * part;
                    self.comb[self.at] = *value + output * back.next();
                    self.at = (self.at + 1) & (COMB - 1);
                    self.age = (self.age + one).min(F4::splat(1e6));
                    *value = (*value + output) * F4::splat(0.5);
                }
            }
            Kind::Formant => {
                // the original never tells this one how hard a note was struck
                let place = clamp(F4::splat(settings.vowels) + moves[to::VOWELS] + swing, 0.0, 1.0);
                let turns = settings.curves.map(|[a, b, c]| {
                    let frequency = (F4::splat(a) * place + F4::splat(b)) * place + F4::splat(c);
                    cos_pi((frequency * F4::splat(2.0 / rate)).min(one)) * F4::splat(-2.0 * RADIUS)
                });
                let mut lines = self.glide(chunk, turns);
                let [mut a1, mut a2, mut b1, mut b2] = self.state;
                let (gain, damp) = (F4::splat(RESONATOR), F4::splat(RADIUS * RADIUS));
                let loud = F4::splat(formant_gain(rate));
                for value in sound {
                    let [first, second] = from_fn(#[inline(always)] |index| lines[index].next());
                    let left = *value - b2 * damp - b1 * second;
                    let output = (left - b2) * gain;
                    (b2, b1) = (b1, left);
                    let left = output - a2 * damp - a1 * first;
                    *value = (left - a2) * gain * loud;
                    (a2, a1) = (a1, left);
                }
                self.state = [a1, a2, b1, b2];
            }
            Kind::Ring => {
                let away = push + (swing + hit) * F4::splat(48.0) + moves[to::FREQUENCY] * F4::splat(24.0);
                let frequency = (F4::splat(settings.frequency) * exp2(clamp(away * F4::splat(1.0 / 12.0), -30.0, 30.0))).min(F4::splat(20480.0));
                let mut step = chunk.line(&mut self.ring_step, frequency * F4::splat(4294967296.0 / rate));
                let mut mix = chunk.line(&mut self.moving[2], clamp(F4::splat(settings.ring) + moves[to::RING], 0.0, 1.0));
                for value in sound {
                    let wave = sin_pi(self.ring.signed() * F4::splat(1.0 / 2147483648.0));
                    let mix = mix.next();
                    *value = *value * (wave * mix + one - mix);
                    self.ring = self.ring.add(step.next().to_i32());
                }
            }
        }
    }
}
