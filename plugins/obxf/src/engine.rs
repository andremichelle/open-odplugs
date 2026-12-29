//! The synthesizer apart from the device: from the parameters to what the voices need, and all voices to one signal.
use crate::decimator::Decimator;
use crate::envelope::Times;
use crate::functions::log_scale;
use crate::group::{Color, Common, Group, Patch, Routes, Scratch, CHUNK, LANES, LATER};
use crate::lfo::{Lfo, Shape, DIVISIONS};
use crate::oscillator::{Tables, Waves};
use crate::params::*;
use crate::simd::F4;
use crate::tables::{RAMP, RAMP_HQ, STEP, STEP_HQ};
use crate::voices::{Allocator, Mode, Player, Priority, VOICES};

const GROUPS: usize = VOICES / LANES;
const FULL: f32 = 0.15;

// each of the Xpander's filters: how much of the input and of the four poles
const XPANDER: [[f32; 5]; 15] = [
    [0.0, 0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 1.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0, 0.0],
    [1.0, -3.0, 3.0, -1.0, 0.0], [1.0, -2.0, 1.0, 0.0, 0.0], [1.0, -1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 2.0, -4.0, 2.0], [0.0, -2.0, 2.0, 0.0, 0.0], [1.0, -2.0, 2.0, 0.0, 0.0], [1.0, -3.0, 6.0, -4.0, 0.0],
    [0.0, -1.0, 2.0, -1.0, 0.0], [0.0, -1.0, 3.0, -3.0, 1.0], [0.0, -1.0, 2.0, -2.0, 0.0], [0.0, -1.0, 3.0, -6.0, 4.0]
];

/// Follows a value, faster at first.
#[derive(Clone, Copy, Default)]
struct Smooth {value: f32, target: f32}

impl Smooth {
    #[inline(always)]
    fn next(&mut self, gain: f32) -> f32 {
        let rest = self.target - self.value;
        if rest.abs() < 1e-5 {self.value = self.target} else {self.value += rest * gain}
        self.value
    }
}

struct Groups([Group; GROUPS]);

impl Player for Groups {
    fn start(&mut self, voice: usize, pitch: f32, velocity: Option<f32>, attacks: [bool; 2], sounds: bool) {
        self.0[voice / LANES].note_on(voice % LANES, pitch, velocity, attacks, sounds);
    }

    fn stop(&mut self, voice: usize) {self.0[voice / LANES].note_off(voice % LANES)}

    fn silence(&mut self, voice: usize) {self.0[voice / LANES].silence(voice % LANES)}
}

// at its lowest rate an LFO stands still, as the original's does at 0
fn rate(hertz: f32) -> f32 {if hertz <= 0.010001 {0.0} else {hertz}}

pub struct Engine {
    sample_rate: f32,
    pub values: Values,
    changed: bool,
    fresh: bool,
    bpm: f32,
    patch: Patch,
    groups: Groups,
    allocator: Allocator,
    // the first LFO, which all voices share, and the vibrato
    lfos: Lfo,
    lfo_past: [f32; LATER],
    lfo_steps: F4,
    lfo_shape: Shape,
    cutoff: Smooth,
    resonance: Smooth,
    mode: Smooth,
    bend: Smooth,
    wheel: Smooth,
    // the last resonance and what it comes to
    known: [f32; 2],
    volume: f32,
    common: Common,
    scratch: Scratch,
    decimators: [Decimator; 2]
}

impl Engine {
    pub fn init(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.fresh = true;
        self.changed = true;
        self.bpm = 120.0;
        self.known = [f32::NAN; 2];
        for (index, group) in self.groups.0.iter_mut().enumerate() {group.init(index as u32 + 1)}
        self.lfos.init(1000);
    }

    pub fn set(&mut self, index: usize, value: f32) {
        self.values[index] = value;
        self.changed = true;
    }

    fn lfo(&self, first: usize) -> (f32, Shape, Routes) {
        let value = |index: usize| self.values[first + index - LFO1_SYNC];
        let hertz = if value(LFO1_SYNC) != 0.0 {DIVISIONS[(value(LFO1_DIVISION) as usize).min(20)] * self.bpm / 60.0} else {rate(value(LFO1_RATE))};
        let amount = log_scale(log_scale(value(LFO1_AMOUNT1), 0.0, 1.0, 60.0), 0.0, 60.0, 10.0);
        let second = value(LFO1_AMOUNT2);
        let sign = |index: usize| [0.0, 1.0, -1.0][(value(index) as usize).min(2)];
        let shape = Shape::new([LFO1_WAVE1, LFO1_WAVE2, LFO1_WAVE3].map(|wave| [value(wave); 4]), [(value(LFO1_PW) - 0.5) / 0.45; 4], [-1.0; 4]);
        let routes = Routes {
            pitch: [LFO1_OSC1_PITCH, LFO1_OSC2_PITCH].map(|index| sign(index) * amount),
            width: [LFO1_OSC1_PW, LFO1_OSC2_PW].map(|index| sign(index) * second * 0.7),
            cutoff: sign(LFO1_CUTOFF) * amount,
            volume: sign(LFO1_VOLUME) * second
        };
        (hertz, shape, routes)
    }

    // what the parameters come to
    fn refresh(&mut self) {
        self.changed = false;
        let values = &self.values;
        let on = |index: usize| values[index] != 0.0;
        let hq = on(HQ_MODE);
        if hq != self.patch.hq {
            self.allocator.clear(&mut self.groups);
            for group in &mut self.groups.0 {group.reset_filter()}
            // SAFETY: only numbers
            self.decimators = unsafe { core::mem::zeroed() };
        }
        let sample_rate = self.sample_rate * if hq {2.0} else {1.0};
        let (first_hertz, first_shape, first_routes) = self.lfo(LFO1_SYNC);
        let (second_hertz, second_shape, second_routes) = self.lfo(LFO2_SYNC);
        let step = 16.0 / sample_rate;
        let lfo_gain = 250.0 / sample_rate * core::f32::consts::PI;
        self.lfo_steps = F4::from([first_hertz * step, values[VIBRATO_RATE] * step, 0.0, 0.0]);
        let square = on(VIBRATO_WAVE);
        let first = |weight: F4| weight.lane(0);
        self.lfo_shape = Shape {
            sine: F4::from([first(first_shape.sine), if square {0.0} else {1.0}, 0.0, 0.0]),
            pulse: F4::from([first(first_shape.pulse), if square {1.0} else {0.0}, 0.0, 0.0]),
            width: F4::from([first(first_shape.width), 0.0, 0.0, 0.0]),
            low: F4::from([-1.0, 0.0, 0.0, 0.0]),
            ..first_shape
        };
        let tuned = values[TUNE] * 0.01 + values[TRANSPOSE];
        // the filter's envelope turned around does so for the pitch and the pulse width, too; it stays at 0.9 at most
        let turned = |invert: usize| if on(FILTER_ENV_INVERT) != on(invert) {-1.0} else {1.0};
        let env_pitch = values[ENV_TO_PITCH] / 0.9 * turned(ENV_TO_PITCH_INVERT);
        let env_width = values[ENV_TO_PW] * 0.95 / 0.9 * turned(ENV_TO_PW_INVERT);
        let both = |amount: f32, both: usize| [if on(both) {amount} else {0.0}, amount];
        let width = (values[OSC_PW] - 0.5) * 2.0;
        self.patch = Patch {
            sample_rate, hq,
            glide: log_scale(1.0 - values[PORTAMENTO], 0.14, 250.0, 150.0),
            glide_slop: values[PORTAMENTO_SLOP] * 0.75,
            pitches: [values[OSC1_PITCH] + 24.0 + tuned, values[OSC2_PITCH] + 24.0 + tuned + values[OSC2_DETUNE] * 0.01],
            keytrack: on(OSC2_KEYTRACK),
            detune: log_scale(values[UNISON_DETUNE], 0.001, 1.0, 19.0),
            bend: [if on(BEND_OSC2_ONLY) {0.0} else {1.0}, 1.0],
            waves: [Waves {saw: on(OSC1_SAW), pulse: on(OSC1_PULSE)}, Waves {saw: on(OSC2_SAW), pulse: on(OSC2_PULSE)}],
            widths: [width, width + values[OSC2_PW_OFFSET] * 2.0],
            env_pitch: both(env_pitch, ENV_TO_PITCH_BOTH),
            env_width: both(env_width, ENV_TO_PW_BOTH),
            crossmod: values[CROSSMOD] * 48.0,
            sync: on(OSC_SYNC),
            brightness: 7000.0 + 19000.0 * values[OSC_BRIGHTNESS],
            volumes: [values[OSC1_VOLUME], values[OSC2_VOLUME]],
            ring: values[RING_MOD_VOLUME],
            noise: values[NOISE_VOLUME],
            color: [Color::White, Color::Pink, Color::Red][(values[NOISE_COLOR] as usize).min(2)],
            routes: [first_routes, second_routes],
            four_poles: on(FILTER4_POLE),
            push: on(FILTER_PUSH),
            env_cutoff: values[FILTER_ENV_AMOUNT] * if on(FILTER_ENV_INVERT) {-140.0} else {140.0},
            cutoff_slop: values[FILTER_SLOP] * 18.0,
            keys_cutoff: values[FILTER_KEYTRACK],
            filter_velocity: values[FILTER_VELOCITY],
            amp_velocity: values[AMP_VELOCITY],
            level_slop: values[LEVEL_SLOP] * 0.67,
            lfo_step: second_hertz * step,
            lfo_shape: second_shape,
            lfo_gain: lfo_gain / (1.0 + lfo_gain)
        };
        let times = |first: usize| {
            let value = |index: usize| values[first + index - FILTER_ATTACK];
            Times {attack: value(FILTER_ATTACK), decay: value(FILTER_DECAY), sustain: value(FILTER_SUSTAIN), release: value(FILTER_RELEASE), curve: value(FILTER_ATTACK_CURVE)}
        };
        for group in &mut self.groups.0 {group.set_envelopes(times(AMP_ATTACK), times(FILTER_ATTACK), values[ENVELOPE_SLOP], sample_rate)}
        let legato = values[ENV_LEGATO_MODE] as u32;
        let mode = Mode {
            voices: (values[POLYPHONY] as usize).clamp(1, VOICES),
            per_key: if on(UNISON) {(values[UNISON_VOICES] as usize).clamp(1, VOICES)} else {1},
            priority: [Priority::Last, Priority::Low, Priority::High][(values[NOTE_PRIORITY] as usize).min(2)],
            same_voice: on(VOICE_REASSIGN),
            retrigger: [legato & 1 != 0, legato & 2 != 0]
        };
        self.cutoff.target = 12.0 * libm::log2f(values[CUTOFF] / 440.0) + 45.0;
        self.resonance.target = values[RESONANCE];
        self.mode.target = values[FILTER_MODE];
        self.bend.target = values[BEND] * values[if values[BEND] < 0.0 {BEND_DOWN} else {BEND_UP}];
        self.wheel.target = values[WHEEL];
        let volume = values[VOLUME] * FULL;
        if core::mem::take(&mut self.fresh) {
            for smooth in [&mut self.cutoff, &mut self.resonance, &mut self.mode, &mut self.bend, &mut self.wheel] {smooth.value = smooth.target}
            self.volume = volume;
        }
        self.allocator.set_mode(mode, &mut self.groups);
    }

    pub fn note_on(&mut self, id: u32, key: usize, cent: f32, velocity: f32) {
        if self.changed {self.refresh()}
        self.allocator.note_on(id, key, cent, velocity, &mut self.groups);
    }

    pub fn note_off(&mut self, id: u32) {self.allocator.note_off(id, &mut self.groups)}

    pub fn all_off(&mut self) {self.allocator.all_off(&mut self.groups)}

    pub fn silence(&mut self) {
        self.allocator.clear(&mut self.groups);
        for group in &mut self.groups.0 {group.reset_filter()}
    }

    pub fn tempo(&mut self, bpm: f32) {
        if bpm != self.bpm {
            self.bpm = bpm;
            self.changed = true;
        }
    }

    /// The LFOs in the tempo go to where the song is.
    pub fn follow(&mut self, beats: f64) {
        let cycles = |index: usize| DIVISIONS[(self.values[index] as usize).min(20)] as f64 * beats;
        if self.values[LFO1_SYNC] != 0.0 {self.lfos.follow(0, cycles(LFO1_DIVISION))}
        if self.values[LFO2_SYNC] != 0.0 {
            for group in &mut self.groups.0 {for lane in 0..LANES {group.lfo.follow(lane, cycles(LFO2_DIVISION))}}
        }
    }

    pub fn is_silent(&self) -> bool {self.groups.0.iter().all(Group::is_silent)}

    /// How loud each voice is.
    pub fn levels(&self, target: &mut [f32]) {
        for ((group, voices), target) in self.groups.0.iter().zip(self.allocator.voices.chunks_exact(LANES)).zip(target.chunks_exact_mut(LANES)) {
            for ((target, level), voice) in target.iter_mut().zip(group.levels()).zip(voices) {*target = if voice.sounds {level} else {0.0}}
        }
    }

    /// Adds to `left` and `right`.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.changed {self.refresh()}
        let most = if self.patch.hq {CHUNK / 2} else {CHUNK};
        for (left, right) in left.chunks_mut(most).zip(right.chunks_mut(most)) {self.chunk(left, right)}
    }

    // what all voices share
    fn prepare(&mut self, frames: usize, times: usize) {
        let gain = 0.003 * self.sample_rate / 44000.0;
        let Self {common, values, ..} = self;
        let (four, xpander, blend) = (values[FILTER4_POLE] != 0.0, values[FILTER_XPANDER] != 0.0, values[FILTER_BP_BLEND] != 0.0);
        let fixed = XPANDER[(values[FILTER_XPANDER_MODE] as usize).min(14)];
        let lfo_gain = F4::splat(self.patch.lfo_gain);
        for frame in 0..frames {
            let (cutoff, resonance, mode) = (self.cutoff.next(gain), self.resonance.next(gain), self.mode.next(gain));
            let (bend, wheel) = (self.bend.next(gain), self.wheel.next(gain));
            if self.known[0] != resonance {self.known = [resonance, 0.991 - log_scale(1.0 - resonance, 0.0, 0.991, 40.0)]}
            let poles = if !four {
                match (blend, mode < 0.5) {
                    (false, _) => [mode, 0.0, 1.0 - mode, 0.0, 0.0],
                    (true, true) => [0.0, 2.0 * mode, 1.0 - 2.0 * mode, 0.0, 0.0],
                    (true, false) => [2.0 * mode - 1.0, 2.0 - 2.0 * mode, 0.0, 0.0, 0.0]
                }
            } else if xpander {
                fixed
            } else {
                let at = mode * 3.0;
                let pole = (at as usize).min(2);
                let part = at - pole as f32;
                let mut poles = [0.0; 5];
                poles[4 - pole] = 1.0 - part;
                poles[3 - pole] = part;
                poles
            };
            for index in frame * times..(frame + 1) * times {
                let lfos = self.lfos.next(self.lfo_steps, &self.lfo_shape, lfo_gain);
                common.lfo[index] = lfos.lane(0);
                common.vibrato[index] = lfos.lane(1) * wheel * wheel * 4.0;
                common.bend[index] = bend;
                common.cutoff[index] = cutoff;
                common.resonance[index] = self.known[1];
                common.poles[index] = poles;
            }
        }
        let frames = frames * times;
        let mut line = [0.0; LATER + CHUNK];
        line[..LATER].copy_from_slice(&self.lfo_past);
        line[LATER..].copy_from_slice(&common.lfo);
        common.lfo_late.copy_from_slice(&line[..CHUNK]);
        self.lfo_past.copy_from_slice(&line[frames..frames + LATER]);
    }

    fn chunk(&mut self, left: &mut [f32], right: &mut [f32]) {
        let times = if self.patch.hq {2} else {1};
        let frames = left.len() * times;
        if self.is_silent() {
            self.lfos.skip(self.lfo_steps, &self.lfo_shape, frames);
            for smooth in [&mut self.cutoff, &mut self.resonance, &mut self.mode, &mut self.bend, &mut self.wheel] {smooth.value = smooth.target}
            return;
        }
        self.prepare(left.len(), times);
        let tables = if self.patch.hq {Tables {step: &STEP_HQ, ramp: &RAMP_HQ}} else {Tables {step: &STEP, ramp: &RAMP}};
        let mut sums = [[F4::splat(0.0); CHUNK]; 2];
        for (index, group) in self.groups.0.iter_mut().enumerate() {
            if group.is_silent() {continue}
            let first = PAN1 + index % 2 * LANES;
            let place = F4::from(core::array::from_fn(|lane| self.values[first + lane] * 0.5 + 0.5));
            group.render(&self.patch, &self.common, tables, [F4::splat(1.0) - place, place], frames, &mut self.scratch, &mut sums);
            self.allocator.retire(index, core::array::from_fn(|lane| group.sounds(lane)));
        }
        let volume = self.values[VOLUME] * FULL;
        let step = (volume - self.volume) / left.len() as f32;
        for ((target, sums), decimator) in [left, right].into_iter().zip(&sums).zip(&mut self.decimators) {
            let mut signal = [0.0; CHUNK];
            for (signal, sums) in signal.chunks_exact_mut(4).zip(sums.chunks_exact(4)).take(frames.div_ceil(4)) {
                let [a, b, c, d] = F4::transpose([sums[0], sums[1], sums[2], sums[3]]);
                ((a + b) + (c + d)).store(signal);
            }
            if times == 2 {decimator.process(&mut signal, target.len())}
            let mut volume = self.volume;
            for (target, value) in target.iter_mut().zip(signal) {
                volume += step;
                *target += value * volume;
            }
        }
        self.volume = volume;
    }
}
