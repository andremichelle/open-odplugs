//! Four voices, computed at once.
use crate::envelope::{Envelope, Stage, Times};
use crate::functions::{atan, exp2, low_pass, tan_pi, Random, SEMITONE};
use crate::lfo::{Lfo, Shape};
use crate::oscillator::{correct, Oscillator, Residuals, Tables, Waves};
use crate::simd::{F4, U4};

pub const LANES: usize = 4;
/// Frames at once, at most.
pub const CHUNK: usize = 64;
/// How late a step's residual lets a wave be.
const LATE: usize = 15;
/// How late the oscillators are, and so what moves the filter and the volume.
pub const LATER: usize = 31;
/// Keys and pitches are semitones from the 440 Hz of this one.
const TUNING_KEY: f32 = 93.0;
const FIXED_KEY: f32 = -33.0;
const PINK_ROWS: usize = 10;

pub type Track = [F4; CHUNK];

/// The last values of a line, in front of its next ones.
struct Delay<const FRAMES: usize>([F4; FRAMES]);

impl<const FRAMES: usize> Delay<FRAMES> {
    /// Writes a line's values as `FRAMES` before into `late`.
    #[inline(always)]
    fn run(&mut self, line: &[F4], late: &mut [F4]) {
        let frames = line.len();
        if frames >= FRAMES {
            late[..FRAMES].copy_from_slice(&self.0);
            late[FRAMES..frames].copy_from_slice(&line[..frames - FRAMES]);
            self.0.copy_from_slice(&line[frames - FRAMES..]);
        } else {
            late[..frames].copy_from_slice(&self.0[..frames]);
            self.0.copy_within(frames.., 0);
            self.0[FRAMES - frames..].copy_from_slice(line);
        }
    }

    fn clear(&mut self, lane: usize) {
        for value in &mut self.0 {*value = value.with(lane, 0.0)}
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Color {#[default] White, Pink, Red}

/// How far an LFO moves what it moves.
#[derive(Clone, Copy, Default)]
pub struct Routes {pub pitch: [f32; 2], pub width: [f32; 2], pub cutoff: f32, pub volume: f32}

/// What the parameters come to, at the rate the voices run at.
pub struct Patch {
    pub sample_rate: f32,
    pub hq: bool,
    /// The low pass of the glide, in Hz.
    pub glide: f32,
    pub glide_slop: f32,
    /// Semitones above TUNING_KEY's, both oscillators.
    pub pitches: [f32; 2],
    pub keytrack: bool,
    pub detune: f32,
    pub bend: [f32; 2],
    pub waves: [Waves; 2],
    pub widths: [f32; 2],
    pub env_pitch: [f32; 2],
    pub env_width: [f32; 2],
    pub crossmod: f32,
    pub sync: bool,
    pub brightness: f32,
    pub volumes: [f32; 2],
    pub ring: f32,
    pub noise: f32,
    pub color: Color,
    pub routes: [Routes; 2],
    pub four_poles: bool,
    pub push: bool,
    pub env_cutoff: f32,
    pub cutoff_slop: f32,
    pub keys_cutoff: f32,
    pub filter_velocity: f32,
    pub amp_velocity: f32,
    pub level_slop: f32,
    pub lfo_step: f32,
    pub lfo_shape: Shape,
    pub lfo_gain: f32
}

impl Patch {
    /// White noise is that much louder, as its band is wider than at 44.1 kHz.
    fn loudness(&self) -> f32 {libm::sqrtf(self.sample_rate / 44100.0)}
}

/// What all voices have in common in every frame.
pub struct Common {
    pub lfo: [f32; CHUNK],
    pub lfo_late: [f32; CHUNK],
    pub vibrato: [f32; CHUNK],
    pub bend: [f32; CHUNK],
    pub cutoff: [f32; CHUNK],
    pub resonance: [f32; CHUNK],
    /// How much of the filter's input and of each pole is heard.
    pub poles: [[f32; 5]; CHUNK]
}

/// Room for what is only needed while a chunk is computed.
pub struct Scratch {
    residuals: Residuals,
    steps: [Track; 2],
    widths: [Track; 2],
    amp: Track,
    envelope: Track,
    lfo: Track,
    late: [Track; 3],
    keys: Track,
    pitch: Track,
    naive: Track,
    waves: [Track; 3],
    syncs: [Track; 2],
    /// tan(pi f), the filter's frequency.
    coefficient: Track,
    signal: Track
}

pub struct Group {
    key: F4,
    glide: F4,
    velocity: F4,
    slop_glide: F4,
    slop_cutoff: F4,
    slop_level: F4,
    slop_pitch: [F4; 2],
    slop_envelopes: [[f32; LANES]; 2],
    pub amp: Envelope,
    pub filter: Envelope,
    pub lfo: Lfo,
    random: Random,
    oscillators: [Oscillator; 2],
    late_pitch: Delay<LATE>,
    late_naive: [Delay<LATE>; 2],
    late_wave: Delay<LATE>,
    late_sync: Delay<LATE>,
    late_amp: Delay<LATER>,
    late_envelope: Delay<LATER>,
    late_lfo: Delay<LATER>,
    pink_rows: [U4; PINK_ROWS],
    pink_sum: U4,
    pink_index: u32,
    red: F4,
    offset: F4,
    bright: F4,
    poles: [F4; 4],
    level: F4
}

impl Group {
    pub fn init(&mut self, seed: u32) {
        self.random = Random::new(seed * 2 + 1);
        for _ in 0..8 {self.random.next();}
        self.lfo.init(seed * 2 + 2);
        self.slop_glide = self.random.half();
        self.slop_cutoff = self.random.half();
        self.slop_level = self.random.half();
        self.slop_pitch = [self.random.half(), self.random.half()];
        self.slop_envelopes = [self.random.half().array(), self.random.half().array()];
        for oscillator in &mut self.oscillators {oscillator.init(self.random.half())}
        self.late_sync = Delay([F4::splat(-1.0); LATE]);
        self.amp.init();
        self.filter.init();
    }

    pub fn set_envelopes(&mut self, amp: Times, filter: Times, slop: f32, sample_rate: f32) {
        self.amp.set(amp, self.slop_envelopes[0].map(|value| 1.0 + value * slop), sample_rate);
        self.filter.set(filter, self.slop_envelopes[1].map(|value| 1.0 + value * slop), sample_rate);
    }

    pub fn reset_filter(&mut self) {self.poles = [F4::splat(0.0); 4]}

    /// `velocity`: none keeps that of the key before.
    pub fn note_on(&mut self, lane: usize, key: f32, velocity: Option<f32>, attacks: [bool; 2], sounds: bool) {
        if !sounds {
            self.late_amp.clear(lane);
            self.late_envelope.clear(lane);
            self.amp.reset(lane);
            self.filter.reset(lane);
        }
        // a voice's first key glides from TUNING_KEY, sounds count on it
        self.key = self.key.with(lane, key - TUNING_KEY);
        if let Some(velocity) = velocity {self.velocity = self.velocity.with(lane, velocity)}
        let [amp, filter] = attacks;
        if amp {self.amp.attack(lane)}
        if filter {self.filter.attack(lane)}
        self.lfo.restart(lane);
    }

    pub fn note_off(&mut self, lane: usize) {
        self.amp.release(lane);
        self.filter.release(lane);
    }

    pub fn silence(&mut self, lane: usize) {
        self.amp.reset(lane);
        self.filter.reset(lane);
    }

    pub fn sounds(&self, lane: usize) -> bool {self.amp.stage(lane) != Stage::Silent}

    pub fn is_silent(&self) -> bool {self.amp.is_silent()}

    /// How loud each voice is, for its light.
    pub fn levels(&self) -> [f32; LANES] {self.level.array()}

    /// Adds the voices to `sums`, left and right, voice by voice.
    pub fn render(&mut self, patch: &Patch, common: &Common, tables: Tables, pans: [F4; 2], frames: usize, scratch: &mut Scratch, sums: &mut [Track; 2]) {
        self.modulate(patch, common, frames, scratch);
        self.oscillate(patch, tables, frames, scratch);
        self.mix(patch, frames, scratch);
        if patch.four_poles {self.filter_four(patch, common, frames, scratch)} else {self.filter_two(patch.push, common, frames, scratch)}
        let [left, right] = sums;
        for ((left, right), (signal, amp)) in left.iter_mut().zip(right).zip(scratch.signal.iter().zip(&scratch.amp)).take(frames) {
            let value = *signal * *amp;
            *left = *left + value * pans[0];
            *right = *right + value * pans[1];
        }
    }

    // the LFO, the envelopes and the glide, and what they come to: pitches, widths, the filter's coefficient, the volume
    #[inline(never)]
    fn modulate(&mut self, patch: &Patch, common: &Common, frames: usize, scratch: &mut Scratch) {
        let one = F4::splat(1.0);
        let velocity = |amount: f32| one - (one - self.velocity) * F4::splat(amount);
        let (filter_size, amp_size) = (velocity(patch.filter_velocity), velocity(patch.amp_velocity));
        let step = F4::splat(patch.lfo_step);
        let lfo_gain = F4::splat(patch.lfo_gain);
        for (((amp, envelope), lfo), _) in scratch.amp.iter_mut().zip(&mut scratch.envelope).zip(&mut scratch.lfo).zip(0..frames) {
            *amp = self.amp.next() * amp_size;
            *envelope = self.filter.next() * filter_size;
            *lfo = self.lfo.next(step, &patch.lfo_shape, lfo_gain);
        }
        let [amp_late, envelope_late, lfo_late] = &mut scratch.late;
        self.late_amp.run(&scratch.amp[..frames], &mut amp_late[..frames]);
        self.late_envelope.run(&scratch.envelope[..frames], &mut envelope_late[..frames]);
        self.late_lfo.run(&scratch.lfo[..frames], &mut lfo_late[..frames]);
        self.level = amp_late[frames - 1];

        let glide = F4::splat(patch.glide / patch.sample_rate * core::f32::consts::PI) * (one + self.slop_glide * F4::splat(patch.glide_slop));
        let glide = glide / (one + glide);
        for keys in &mut scratch.keys[..frames] {*keys = low_pass(&mut self.glide, self.key, glide)}

        // semitones to octaves here, so exp2 needs no more
        let octaves = |semitones: f32| F4::splat(semitones * SEMITONE);
        let jitter = octaves(0.1 * patch.loudness());
        let hertz = F4::splat(440.0 / patch.sample_rate);
        let most = F4::splat(0.45);
        let [first, second] = patch.routes;
        for index in 0..2 {
            let base = octaves(patch.pitches[index]) + self.slop_pitch[index] * octaves(patch.detune);
            let (keyed, base) = if index == 1 && !patch.keytrack {(octaves(0.0), base + octaves(FIXED_KEY))} else {(octaves(1.0), base)};
            let (bend, vibrato) = (octaves(patch.bend[index]), octaves(1.0));
            let (envelope, first, second) = (octaves(patch.env_pitch[index]), octaves(first.pitch[index]), octaves(second.pitch[index]));
            for frame in 0..frames {
                let octave = base + self.random.half() * jitter + scratch.keys[frame] * keyed + F4::splat(common.bend[frame]) * bend
                    + F4::splat(common.vibrato[frame]) * vibrato + F4::splat(common.lfo[frame]) * first + scratch.lfo[frame] * second
                    + scratch.envelope[frame] * envelope;
                if index == 0 {
                    scratch.steps[0][frame] = (exp2(octave) * hertz).min(most);
                } else {
                    scratch.pitch[frame] = octave;
                }
            }
        }
        for index in 0..2 {
            let base = F4::splat(patch.widths[index] * 0.5 + 0.5);
            let (envelope, first, second) = (F4::splat(patch.env_width[index] * 0.5), F4::splat(first.width[index] * 0.5), F4::splat(second.width[index] * 0.5));
            for frame in 0..frames {
                let width = base + F4::splat(common.lfo[frame]) * first + scratch.lfo[frame] * second + scratch.envelope[frame] * envelope;
                scratch.widths[index][frame] = width.max(F4::splat(0.1)).min(one);
            }
        }

        let base = self.slop_cutoff * octaves(patch.cutoff_slop) + octaves(patch.keys_cutoff * 40.0 - 45.0);
        let (envelope, keyed, first_cutoff, second_cutoff) = (octaves(patch.env_cutoff), octaves(patch.keys_cutoff), octaves(first.cutoff), octaves(second.cutoff));
        let noise = F4::splat(3.365 * patch.loudness() / patch.sample_rate);
        let limit = 0.5 - 120.0 / patch.sample_rate;
        let limit = if patch.push {limit.min((if patch.hq {24000.0} else {19000.0}) / patch.sample_rate)} else {limit};
        // the LFOs turn the volume down from full
        let [first_volume, second_volume] = [first.volume, second.volume].map(|volume| (F4::splat(volume * -0.5), F4::splat(1.0 - volume.abs() * 0.5)));
        for frame in 0..frames {
            let octave = base + F4::splat(common.cutoff[frame] * SEMITONE) + envelope_late[frame] * envelope
                + (F4::splat(common.bend[frame]) + scratch.keys[frame]) * keyed
                + F4::splat(common.lfo_late[frame]) * first_cutoff + lfo_late[frame] * second_cutoff;
            let frequency = exp2(octave) * hertz + self.random.half() * noise;
            scratch.coefficient[frame] = tan_pi(frequency.max(F4::splat(0.0)).min(F4::splat(limit)));
            scratch.amp[frame] = amp_late[frame] * (first_volume.1 + F4::splat(common.lfo[frame]) * first_volume.0)
                * (second_volume.1 + scratch.lfo[frame] * second_volume.0);
        }
    }

    #[inline(never)]
    fn oscillate(&mut self, patch: &Patch, tables: Tables, frames: usize, scratch: &mut Scratch) {
        let Scratch {residuals, steps: [first_steps, second_steps], widths: [first_widths, second_widths], naive, pitch, late, waves, syncs, ..} = scratch;
        let [first_wave, first_late, second_wave] = waves;
        let [late_pitch, ..] = late;
        let [sync, sync_late] = syncs;
        let [first, second] = &mut self.oscillators;
        first.run(patch.waves[0], tables, false, &first_steps[..frames], &first_widths[..frames], &mut sync[..frames], naive, residuals);
        self.late_naive[0].run(&naive[..frames], &mut first_wave[..frames]);
        correct(residuals, &mut first_wave[..frames]);
        self.late_wave.run(&first_wave[..frames], &mut first_late[..frames]);
        self.late_sync.run(&sync[..frames], &mut sync_late[..frames]);

        let crossmod = F4::splat(patch.crossmod * SEMITONE);
        for (pitch, wave) in pitch.iter_mut().zip(first_wave.iter()).take(frames) {*pitch = *pitch + *wave * crossmod}
        self.late_pitch.run(&pitch[..frames], &mut late_pitch[..frames]);
        let (hertz, most) = (F4::splat(440.0 / patch.sample_rate), F4::splat(0.45));
        for (step, pitch) in second_steps.iter_mut().zip(late_pitch.iter()).take(frames) {*step = (exp2(*pitch) * hertz).min(most)}
        second.run(patch.waves[1], tables, patch.sync, &second_steps[..frames], &second_widths[..frames], &mut sync_late[..frames], naive, residuals);
        self.late_naive[1].run(&naive[..frames], &mut second_wave[..frames]);
        correct(residuals, &mut second_wave[..frames]);
    }

    #[inline(always)]
    fn pink(&mut self) -> F4 {
        let next = |random: &mut Random| random.next().sar::<8>();
        self.pink_index = (self.pink_index + 1) % (1 << PINK_ROWS);
        if self.pink_index != 0 {
            let row = &mut self.pink_rows[self.pink_index.trailing_zeros() as usize % PINK_ROWS];
            let value = next(&mut self.random);
            self.pink_sum = self.pink_sum.sub(*row).add(value);
            *row = value;
        }
        self.pink_sum.add(next(&mut self.random)).signed() * F4::splat(1.0 / ((PINK_ROWS as u32 + 1) << 23) as f32)
    }

    #[inline(always)]
    fn red(&mut self, step: F4) -> F4 {
        let one = F4::splat(1.0);
        let value = self.red + self.random.half() * step;
        // reflected at 1 and -1
        self.red = value - (value.abs() - one).max(F4::splat(0.0)) * F4::splat(2.0) * F4::splat(0.0).above(value).select(F4::splat(-1.0), one);
        self.red
    }

    // the oscillators, their product and the noise, without an offset and with less highs
    #[inline(never)]
    fn mix(&mut self, patch: &Patch, frames: usize, scratch: &mut Scratch) {
        let [_, first, second] = &scratch.waves;
        let level = (F4::splat(1.0) - self.slop_level * F4::splat(patch.level_slop)) * F4::splat(3.0);
        let [first_level, second_level] = patch.volumes.map(|volume| F4::splat(volume) * level);
        let ring = F4::splat(patch.ring) * level;
        // some noise is always there
        let noise = F4::splat((patch.noise + 0.0006) * if patch.color == Color::White {patch.loudness()} else {1.0}) * level;
        let red_step = F4::splat(0.05 * patch.loudness());
        let gain = |tangent: f32| F4::splat(tangent / (1.0 + tangent));
        let offset_gain = gain(12.0 / patch.sample_rate * core::f32::consts::PI);
        let bright_gain = gain(libm::tanf(patch.brightness.min(patch.sample_rate * 0.5 - 10.0) * core::f32::consts::PI / patch.sample_rate));
        for frame in 0..frames {
            let color = match patch.color {
                Color::White => self.random.half(),
                Color::Pink => self.pink(),
                Color::Red => self.red(red_step)
            };
            let (first, second) = (first[frame], second[frame]);
            let value = first * first_level + second * second_level + first * second * ring + color * noise;
            let value = value - low_pass(&mut self.offset, value, offset_gain);
            scratch.signal[frame] = low_pass(&mut self.bright, value, bright_gain);
        }
    }

    #[inline(never)]
    fn filter_two(&mut self, push: bool, common: &Common, frames: usize, scratch: &mut Scratch) {
        let (one, two) = (F4::splat(1.0), F4::splat(2.0));
        let [mut first, mut second, ..] = self.poles;
        let push = F4::splat(if push {0.035} else {0.0});
        for frame in 0..frames {
            let (input, g) = (scratch.signal[frame], scratch.coefficient[frame]);
            // a pair of diodes that do not match, as a series
            let x = first * F4::splat(0.0876);
            let bent = (((F4::splat(0.0103592) * x + F4::splat(0.00920833)) * x + F4::splat(0.185)) * x + F4::splat(0.05)) * x - push;
            let damping = two * (one - F4::splat(common.resonance[frame]) + bent);
            let high = (input - first * (damping + g) - second) / (one + g * (damping + g));
            let step = high * g;
            let band = step + first;
            first = step + band;
            let step = band * g;
            let low = step + second;
            second = step + low;
            let [a, b, c, ..] = common.poles[frame];
            scratch.signal[frame] = high * F4::splat(a) + band * F4::splat(b) + low * F4::splat(c);
        }
        self.poles[0] = first;
        self.poles[1] = second;
    }

    #[inline(never)]
    fn filter_four(&mut self, patch: &Patch, common: &Common, frames: usize, scratch: &mut Scratch) {
        let one = F4::splat(1.0);
        let [mut first, mut second, mut third, mut fourth] = self.poles;
        let bend = 970.0 / 44000.0 * libm::sqrtf(44000.0 / patch.sample_rate);
        let (bend, back) = (F4::splat(bend), F4::splat(1.0 / bend));
        for frame in 0..frames {
            let (input, g) = (scratch.signal[frame], scratch.coefficient[frame]);
            let share = one / (one + g);
            let gain = g * share;
            let resonance = F4::splat(3.5 * common.resonance[frame]);
            let past = (gain * (gain * (gain * first + second) + third) + fourth) * share;
            let square = gain * gain;
            let input = (input - resonance * past) / (one + resonance * square * square);
            let one_pole = low_pass(&mut first, input, gain);
            first = atan(first * bend) * back;
            let two_poles = low_pass(&mut second, one_pole, gain);
            let three_poles = low_pass(&mut third, two_poles, gain);
            let four_poles = low_pass(&mut fourth, three_poles, gain);
            let [a, b, c, d, e] = common.poles[frame];
            let value = input * F4::splat(a) + one_pole * F4::splat(b) + two_poles * F4::splat(c) + three_poles * F4::splat(d) + four_poles * F4::splat(e);
            scratch.signal[frame] = value * (one + resonance * F4::splat(0.45));
        }
        self.poles = [first, second, third, fourth];
    }
}
