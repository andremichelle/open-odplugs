//! What all voices share, and the notes. The names of the original are in the comments where they help to find it there.
use crate::curves::{decibels, fill, frequency, natural, speed, Table};
use crate::delay::{self, Delay};
use crate::group::{Group, Settings, Signals, FLOOR, FRAMES, LANES};
use crate::params::*;
use crate::queue::{Queue, VOICES as LIMIT};
use crate::simd::{F4, U4};

const GROUPS: usize = LIMIT / LANES;
/// Samples a knob takes to its new value.
const SMOOTH: i32 = 20;
const WAVE: f32 = 0.4;
const TONE: f32 = 1.66;
/// The note of Hold when no key is down.
const HOLD_PITCH: i32 = 60;
const HOLD_ID: u32 = u32::MAX;

// what has to be computed again
const PITCHES: u32 = 1;
const MIX: u32 = 2;
const LEVELS: u32 = 4;
const ENVELOPES: u32 = 8;
const LFO: u32 = 16;
const DELAY: u32 = 32;
const SWITCHES: u32 = 64;
const RANDOMS: u32 = 128;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    /// Never played.
    None,
    Down(i32),
    /// The voice still knows the key it had.
    Up(i32)
}

#[derive(Clone, Copy)]
struct Voice {
    key: Key,
    id: u32,
    /// How hard the key was hit, 0 when it is let go.
    gate: f32,
    note: f32,
    released: bool,
    sustained: bool
}

/// Values on their way to where the knobs are: mixer, pulse widths and filter.
#[derive(Clone, Copy)]
struct Mix([f32; 7]);

/// Volume, dry, wet and feedback, slower.
#[derive(Clone, Copy)]
struct Levels([f32; 4]);

pub struct Engine {
    values: [f32; COUNT],
    dirty: u32,
    sample_rate: f32,
    tau: f32,
    tempo: f32,
    reference: f32,
    voices: [Voice; LIMIT],
    count: usize,
    queue: Queue,
    alive: [U4; GROUPS],
    groups: [Group; GROUPS],
    signals: Signals,
    settings: Settings,
    sum: [F4; FRAMES],
    table: Table,
    // LFO
    phase: f32,
    high: bool,
    frequency: f32,
    /// Added to each step while the LFO is brought back to the song.
    correction: f32,
    saw: f32,
    triangle: f32,
    pulse: f32,
    constant: f32,
    hold: bool,
    held: f32,
    // noise
    register: u32,
    red: f32,
    red_factor: f32,
    // glide
    glide: f32,
    glide_from: f32,
    glide_to: f32,
    glide_step: f32,
    unison: bool,
    unison_note: f32,
    unison_gate: bool,
    pedal: bool,
    holding: bool,
    // knobs
    mix: Mix,
    mix_step: Mix,
    mix_left: i32,
    levels: Levels,
    levels_step: Levels,
    levels_left: i32,
    amp_attack: f32,
    amp_release: f32,
    env_attack: f32,
    env_release: f32,
    delay: Delay,
    tone_phase: f32,
    tone_low: f32
}

/// The length of a synced knob in whole numbers, dotted between them.
pub fn ratio(octave: f32) -> f32 {
    let whole = libm::floorf(octave);
    libm::exp2f(whole) * if octave - whole > 0.58 {1.5} else {1.0}
}

fn at(field: &mut [Group; GROUPS], voice: usize) -> (&mut Group, usize) {(&mut field[voice / LANES], voice % LANES)}

impl Engine {
    /// Bytes behind the state.
    pub fn memory(sample_rate: f32) -> usize {delay::length(sample_rate) * size_of::<f32>()}

    /// # Safety
    /// `memory` must be as many zeros as `memory` says.
    pub unsafe fn init(&mut self, sample_rate: f32, memory: *mut f32) {
        fill(&mut self.table);
        self.sample_rate = sample_rate;
        self.tau = 1.0 / sample_rate;
        self.tempo = 120.0;
        self.dirty = u32::MAX;
        self.count = 5;
        self.glide_from = 36.0;
        self.register = 1;
        let filter = 6.283 / sample_rate;
        self.red_factor = frequency(&self.table, 50.0) * filter;
        self.settings.rumble = frequency(&self.table, -40.0) * filter;
        self.settings.tau = self.tau;
        for voice in 0..LIMIT {self.voices[voice] = Voice {key: Key::None, id: 0, gate: 0.0, note: 255.0, released: true, sustained: false}}
        unsafe { self.delay.init(memory, sample_rate) }
        self.silence();
    }

    pub fn set(&mut self, index: usize, value: f32) {
        if self.values[index] == value && self.dirty != u32::MAX {return}
        self.values[index] = value;
        self.dirty |= match index {
            OSC_A_FREQ | OSC_B_FREQ | OSC_B_FINE | OSC_B_LOW_FREQ | OSC_B_KEYBOARD | TUNE | BEND => PITCHES,
            OSC_A_PW | OSC_B_PW | MIXER_OSC_A | MIXER_OSC_B | FILTER_CUTOFF | FILTER_ENV_AMOUNT | FILTER_ENV_INVERT | FILTER_KEYBOARD => MIX,
            FILTER_RESONANCE => MIX | SWITCHES,
            FILTER_ATTACK..=FILTER_RELEASE | AMP_ATTACK..=AMP_RELEASE | RELEASE => ENVELOPES,
            VOLUME => LEVELS,
            DELAY_TIME..=DELAY_TEMPO_SYNC => DELAY | LEVELS,
            LFO_TEMPO_SYNC..=LFO_PULSE => LFO,
            ANALOG => RANDOMS,
            VOICES | UNISON | HOLD | WHEEL | VELOCITY | A440 => 0,
            _ => SWITCHES
        };
    }

    pub fn set_tempo(&mut self, tempo: f32) {
        if tempo == self.tempo || tempo <= 0.0 {return}
        self.tempo = tempo;
        if self.values[LFO_TEMPO_SYNC] != 0.0 {self.dirty |= LFO}
        if self.values[DELAY_TEMPO_SYNC] != 0.0 {self.dirty |= DELAY}
    }

    /// Brings a synced LFO to where the song is: at once after a jump, else within the next `frames`.
    pub fn follow(&mut self, quarters: f64, jump: bool, frames: usize) {
        self.correction = 0.0;
        if self.values[LFO_TEMPO_SYNC] == 0.0 {return}
        self.settle();
        let waves = quarters * (self.frequency * 60.0 / self.tempo) as f64;
        let phase = (waves - libm::floor(waves)) as f32;
        if jump {
            // 1 is the start of a wave
            (self.phase, self.high) = if phase == 0.0 {(1.0, true)} else {(phase, phase >= 0.5)};
        } else {
            let away = phase - self.phase;
            let away = away - libm::roundf(away);
            if away.abs() < 0.05 {self.correction = away / frames as f32}
        }
    }

    /// Semitones between the tuning of the project and 440 Hz.
    pub fn set_reference(&mut self, semitones: f32) {
        if semitones != self.reference {
            self.reference = semitones;
            self.dirty |= PITCHES;
        }
    }

    pub fn sounding_voices(&self) -> usize {self.alive.iter().map(|lanes| lanes.lanes().count_ones() as usize).sum()}
    pub fn is_down(&self, pitch: i32) -> bool {self.voices[..self.count].iter().any(|voice| voice.key == Key::Down(pitch))}

    /// Takes over what has changed.
    fn settle(&mut self) {
        let count = (self.values[VOICES] as usize).clamp(1, LIMIT);
        if count != self.count {
            self.count = count;
            self.dirty |= RANDOMS;
            self.silence();
        }
        if self.dirty != 0 {self.update()}
        let unison = self.values[UNISON] != 0.0;
        if unison != self.unison {self.set_unison(unison)}
        let holding = self.values[HOLD] != 0.0;
        if holding != self.holding {
            self.holding = holding;
            if !holding {
                self.pedal_up();
            } else if self.voices[..self.count].iter().any(|voice| matches!(voice.key, Key::Down(_))) {
                self.pedal = true;
            } else {
                self.hold_note();
            }
        }
    }

    fn update(&mut self) {
        let dirty = core::mem::take(&mut self.dirty);
        let (values, table, tau) = (&self.values, &self.table, self.tau);
        let on = |index: usize| values[index] != 0.0;
        let switch = |index: usize, value: f32| if values[index] != 0.0 {value} else {0.0};
        if dirty & (SWITCHES | MIX) != 0 {
            let k = &mut self.settings;
            let env = 0.4 + 4.7 * values[POLY_MOD_FILTER_ENV];
            k.poly_env = env * env - 0.16;
            k.poly_osc_b = 3.09 * values[POLY_MOD_OSC_B];
            k.poly_pitch = switch(POLY_MOD_FREQ_A, 0.4);
            k.poly_width = switch(POLY_MOD_PW_A, -1.0);
            k.poly_filter = switch(POLY_MOD_FILTER, 3.8);
            k.saw_a = switch(OSC_A_SAW, 1.0);
            k.pulse_a = on(OSC_A_PULSE);
            k.sync = on(OSC_A_SYNC);
            k.saw_b = switch(OSC_B_SAW, 0.5);
            k.triangle_b = on(OSC_B_TRI);
            k.pulse_b = on(OSC_B_PULSE);
            k.noise = 1.75 * values[MIXER_NOISE];
            k.high_pass = on(FILTER_HPF);
            k.poly_mod = k.poly_pitch != 0.0 || k.poly_filter != 0.0 || (k.poly_width != 0.0 && k.pulse_a);
            k.version = values[FILTER_VERSION] as i32;
            let knob = values[FILTER_RESONANCE];
            k.resonance = 4.1 * knob;
            let resonance = if knob < 0.25 {2.32 * knob} else if knob < 0.5 {0.52 * knob + 0.45} else if knob < 0.75 {0.92 * knob + 0.25} else {0.036 * knob + 0.913};
            let limit = |resonance: f32| if k.high_pass {0.5 + 0.0318 * resonance * (27.5989 + resonance)} else {0.7352 + 0.2930 * resonance * (1.3075 + resonance)};
            k.damping = 2.0 - 2.0 * resonance;
            k.damping2 = 2.0 - 1.6 * resonance;
            (k.limit, k.limit2) = (limit(resonance), limit(0.8 * resonance));
        }
        if dirty & ENVELOPES != 0 {
            let factor = |time: f32| {
                let step = speed(table, time) * tau;
                if step > 1.0 {0.0} else {1.0 - step}
            };
            let release = switch(RELEASE, 1.0);
            self.amp_attack = tau * speed(table, -5.0 + 90.7 * values[AMP_ATTACK]);
            self.env_attack = tau * speed(table, -5.0 + 90.7 * values[FILTER_ATTACK]);
            self.amp_release = factor(release * (-10.0 + 92.0 * values[AMP_RELEASE]));
            self.env_release = factor(release * (-10.0 + 92.7 * values[FILTER_RELEASE]));
            let k = &mut self.settings;
            k.amp_decay = factor(-3.0 + 85.0 * values[AMP_DECAY]);
            k.env_decay = factor(-3.0 + 85.0 * values[FILTER_DECAY]);
            k.amp_sustain = 0.95 * values[AMP_SUSTAIN];
            k.env_sustain = 0.98 * values[FILTER_SUSTAIN];
            // the voices that decay or are let go take it over
            for (index, group) in self.groups.iter_mut().enumerate() {
                let released = U4::from(core::array::from_fn(|lane| if self.voices[index * LANES + lane].released {u32::MAX} else {0}));
                let splat = F4::splat;
                let sustain = |peak: F4, floor: f32, sustain: f32| (peak - splat(floor)) * splat(sustain) + splat(floor);
                let amp_decays = U4::splat(u32::MAX).without(released).without(group.amp_attack.bits());
                group.amp_factor = released.select(splat(self.amp_release), splat(k.amp_decay));
                group.amp_level = amp_decays.select(sustain(group.amp_peak, FLOOR, k.amp_sustain), group.amp_level);
                group.amp_way = amp_decays.select(group.amp - group.amp_level, group.amp_way);
                let env_decays = U4::splat(u32::MAX).without(released).without(group.env_attack.bits());
                group.env_factor = released.select(splat(self.env_release), splat(k.env_decay));
                group.env_level = env_decays.select(sustain(group.env_peak, 0.0, k.env_sustain), group.env_level);
                group.env_way = env_decays.select(group.env - group.env_level, group.env_way);
            }
        }
        if dirty & (MIX | SWITCHES) != 0 {
            let target = [
                values[MIXER_OSC_A], 2.0 * values[MIXER_OSC_B], values[OSC_A_PW] * 2.0 - 1.0, values[OSC_B_PW] * 2.0 - 1.0,
                192.0 * values[FILTER_ENV_AMOUNT] * if on(FILTER_ENV_INVERT) {-1.0} else {1.0}, values[FILTER_KEYBOARD],
                35.0 * (1.0 - values[FILTER_KEYBOARD]) + 120.0 * values[FILTER_CUTOFF] - 39.0 + 4.5 * values[FILTER_RESONANCE]
            ];
            self.mix_step = Mix(core::array::from_fn(|index| (target[index] - self.mix.0[index]) / SMOOTH as f32));
            self.mix_left = SMOOTH;
        }
        if dirty & LFO != 0 {
            let knob = values[LFO_FREQUENCY];
            self.frequency = if on(LFO_TEMPO_SYNC) {ratio(-5.5 + 9.725 * knob) * self.tempo / 60.0} else {frequency(table, -92.7 + 116.7 * knob)};
            let shapes = [LFO_SAW, LFO_TRI, LFO_PULSE].map(on);
            self.hold = shapes == [true; 3];
            let wave = |shape: usize| if shapes[shape] && !self.hold {WAVE} else {0.0};
            (self.saw, self.triangle, self.pulse) = (wave(0), wave(1), wave(2));
            self.constant = if shapes == [false; 3] {WAVE} else {0.0};
        }
        if dirty & DELAY != 0 {self.delay.set(values, table, self.sample_rate, self.tempo)}
        if dirty & (LEVELS | DELAY) != 0 {
            let curve = |level: f32| level * (1.828 - 0.828 * level);
            let wet = values[DELAY_WET];
            let [dry, wet] = if self.delay.active {[curve(1.0 - wet), curve(wet) * 0.5 * self.delay.inverted]} else {[1.0, 0.0]};
            let feedback = values[DELAY_FEEDBACK] * 0.25 * self.delay.inverted * (1.0 - 0.5 * self.delay.low_cut);
            let target = [0.224 * values[VOLUME], dry, wet, feedback];
            self.levels_left = (0.02 * self.sample_rate) as i32;
            self.levels_step = Levels(core::array::from_fn(|index| (target[index] - self.levels.0[index]) / self.levels_left as f32));
        }
        if dirty & RANDOMS != 0 {self.scatter()}
        if dirty & (RANDOMS | PITCHES) != 0 {self.tune()}
    }

    /// Analog: small differences between the voices, the same ones each time.
    fn scatter(&mut self) {
        let knob = self.values[ANALOG];
        let amount = if knob > 0.0 {natural(&self.table, 5.0 * knob) * 0.19205} else {0.0};
        let mut seed = 1234567890i32;
        let mut random = || {
            let feedback = (seed ^ (seed >> 5) ^ (seed >> 13)) << 31;
            seed = (seed >> 1) | feedback;
            amount * (-1.0 + 3.0518e-5 * (seed & 65535) as f32)
        };
        for voice in 0..LIMIT {
            let (a, b, filter, env, unison) = (0.01 * random(), 0.01 * random(), 0.5 * random(), 1.0 + 0.1 * random(), 0.035 * random());
            let spread = 0.07 / self.count as f32 * if voice & 1 == 1 {((voice + 1) >> 1) as f32} else {-((voice >> 1) as f32)};
            let (group, lane) = at(&mut self.groups, voice);
            // `tune` adds the pitch to these
            group.random_a = group.random_a.with(lane, a);
            group.random_b = group.random_b.with(lane, b);
            group.filter_random = group.filter_random.with(lane, filter);
            group.poly_mod_random = group.poly_mod_random.with(lane, env);
            group.unison = group.unison.with(lane, if amount != 0.0 {unison} else {spread});
        }
        if self.unison {
            self.glide_to = self.unison_note;
            self.start_glide();
        }
    }

    fn tune(&mut self) {
        let values = &self.values;
        let shared = values[TUNE] / 100.0 + values[BEND] + self.reference;
        let a = values[OSC_A_FREQ] + 12.0 + shared;
        let keyboard = if values[OSC_B_KEYBOARD] != 0.0 {1.0} else {0.0};
        let steps = ((2.0 - keyboard) * (values[OSC_B_FREQ] + 24.4)) as i32 as f32;
        let b = 23.0 - 35.0 * keyboard + steps + if values[OSC_B_LOW_FREQ] != 0.0 {-91.3} else {0.0} + values[OSC_B_FINE] / 100.0 + shared;
        self.settings.follow_b = keyboard;
        for group in self.groups.iter_mut() {
            group.tune_a = group.random_a + F4::splat(a);
            group.tune_b = group.random_b + F4::splat(b);
        }
        for group in 0..GROUPS {self.pitch_group(group)}
    }

    fn pitch_group(&mut self, index: usize) {
        let (group, table) = (&mut self.groups[index], &self.table);
        group.frequency_a = crate::curves::frequencies(table, group.pitch + group.tune_a);
        group.frequency_b = crate::curves::frequencies(table, F4::splat(self.settings.follow_b) * group.pitch + group.tune_b);
    }

    fn pitch_unison(&mut self, pitch: f32) {
        for index in 0..self.count.div_ceil(LANES) {
            self.groups[index].pitch = self.groups[index].unison + F4::splat(pitch);
            self.pitch_group(index);
        }
    }

    /// From where the pitch is to `glide_to`.
    fn start_glide(&mut self) {
        if self.glide_from == self.glide_to {
            self.glide_step = 0.0;
            self.pitch_unison(self.glide_to);
        } else {
            self.glide = decibels(&self.table, 80.0 - 72.0 * self.values[GLIDE]) * self.tau;
            self.glide_step = if self.glide_to > self.glide_from {self.glide} else {-self.glide};
        }
    }

    fn set_unison(&mut self, unison: bool) {
        self.unison = unison;
        if unison {
            self.glide_to = self.unison_note;
            self.start_glide();
            if self.holding {
                self.pedal_up();
                self.hold_note();
            }
            return;
        }
        self.glide_step = 0.0;
        for voice in 0..LIMIT {
            let state = self.voices[voice];
            if state.note >= 0.0 {
                let (group, lane) = at(&mut self.groups, voice);
                group.pitch = group.pitch.with(lane, state.note);
            }
            if state.gate <= 0.0 {self.end(voice)}
        }
        for group in 0..GROUPS {self.pitch_group(group)}
        self.unison_gate = false;
    }

    /// The envelopes of a voice start, from where they are.
    fn start(&mut self, voice: usize, velocity: f32) {
        let [peak, env_peak] = self.peaks(velocity);
        let k = self.settings;
        self.alive[voice / LANES] = self.alive[voice / LANES].or(lane_of(voice));
        self.voices[voice].released = false;
        let (amp_attack, env_attack) = (self.amp_attack, self.env_attack);
        let (group, lane) = at(&mut self.groups, voice);
        let now = group.amp.lane(lane).max(0.0);
        group.amp = group.amp.with(lane, now);
        if now > peak {
            let level = (now - FLOOR) * k.amp_sustain + FLOOR;
            decay(lane, [&mut group.amp_attack, &mut group.amp_peak, &mut group.amp_factor, &mut group.amp_level, &mut group.amp_way], [now, k.amp_decay, level, now - level]);
        } else {
            group.amp_step = group.amp_step.with(lane, peak * amp_attack);
            group.amp_peak = group.amp_peak.with(lane, peak);
            group.amp_attack = mask_with(group.amp_attack, lane, true);
        }
        let now = group.env.lane(lane);
        if now > env_peak {
            let level = now * k.env_sustain;
            decay(lane, [&mut group.env_attack, &mut group.env_peak, &mut group.env_factor, &mut group.env_level, &mut group.env_way], [now, k.env_decay, level, now - level]);
        } else {
            group.env_step = group.env_step.with(lane, env_peak * env_attack);
            group.env_peak = group.env_peak.with(lane, env_peak);
            group.env_attack = mask_with(group.env_attack, lane, true);
            group.env_way = group.env_way.with(lane, 1.0);
        }
    }

    /// A further key of a unison that sounds: only the peaks change.
    fn go_on(&mut self, voice: usize, velocity: f32) {
        let [peak, env_peak] = self.peaks(velocity);
        let k = self.settings;
        self.voices[voice].released = false;
        let (amp_attack, env_attack) = (self.amp_attack, self.env_attack);
        let (group, lane) = at(&mut self.groups, voice);
        let now = group.amp.lane(lane);
        group.amp_peak = group.amp_peak.with(lane, peak);
        if group.amp_attack.bits().array()[lane] != 0 && now < peak {
            group.amp_step = group.amp_step.with(lane, peak * amp_attack);
        } else {
            let level = (peak - FLOOR) * k.amp_sustain + FLOOR;
            decay(lane, [&mut group.amp_attack, &mut group.amp_peak, &mut group.amp_factor, &mut group.amp_level, &mut group.amp_way], [peak, k.amp_decay, level, now - level]);
        }
        let now = group.env.lane(lane);
        group.env_peak = group.env_peak.with(lane, env_peak);
        if group.env_attack.bits().array()[lane] != 0 && now < env_peak {
            group.env_step = group.env_step.with(lane, env_peak * env_attack);
            group.env_way = group.env_way.with(lane, 1.0);
        } else {
            let level = env_peak * k.env_sustain;
            decay(lane, [&mut group.env_attack, &mut group.env_peak, &mut group.env_factor, &mut group.env_level, &mut group.env_way], [env_peak, k.env_decay, level, now - level]);
        }
    }

    fn peaks(&self, velocity: f32) -> [f32; 2] {
        let amount = |amount: f32| 0.5 + if self.values[VELOCITY] != 0.0 {amount} else {0.0} * (velocity / 128.0 - 0.5);
        [amount(0.8), amount(0.55)]
    }

    /// The envelopes of a voice fall to their end.
    fn end(&mut self, voice: usize) {
        self.voices[voice].released = true;
        let (amp_release, env_release) = (self.amp_release, self.env_release);
        let (group, lane) = at(&mut self.groups, voice);
        let (amp, env) = (group.amp.lane(lane), group.env.lane(lane));
        let (amp_peak, env_peak) = (group.amp_peak.lane(lane), group.env_peak.lane(lane));
        decay(lane, [&mut group.amp_attack, &mut group.amp_peak, &mut group.amp_factor, &mut group.amp_level, &mut group.amp_way], [amp_peak, amp_release, FLOOR, amp - FLOOR]);
        decay(lane, [&mut group.env_attack, &mut group.env_peak, &mut group.env_factor, &mut group.env_level, &mut group.env_way], [env_peak, env_release, 0.0, env]);
    }

    fn held_keys(&self) -> usize {self.voices[..self.count].iter().filter(|voice| voice.gate > 0.0).count()}

    pub fn note_on(&mut self, id: u32, pitch: i32, cent: f32, velocity: f32) {
        self.settle();
        self.key_down(id, pitch, cent, libm::floorf(velocity * 128.0));
    }

    fn key_down(&mut self, id: u32, pitch: i32, cent: f32, velocity: f32) {
        let had = self.voices[..self.count].iter().position(|voice| voice.key == Key::Down(pitch) || voice.key == Key::Up(pitch));
        let voice = self.queue.take(had);
        let note = pitch as f32 + cent / 100.0;
        self.voices[voice] = Voice {key: Key::Down(pitch), id, note, sustained: false, ..self.voices[voice]};
        let repeat = self.values[REPEAT] != 0.0;
        // the LFO starts the envelopes of Repeat, and with the first key unless it follows the song
        if repeat && self.values[LFO_TEMPO_SYNC] == 0.0 && self.held_keys() == 0 {self.phase = 1.0}
        self.unison_note = note;
        if self.unison {
            self.glide_to = note;
            self.start_glide();
            self.unison_gate = true;
            if !repeat {
                let first = self.held_keys() == 0;
                for voice in 0..self.count {if first {self.start(voice, velocity)} else {self.go_on(voice, velocity)}}
            }
        } else {
            if !repeat {self.start(voice, velocity)}
            let (group, lane) = at(&mut self.groups, voice);
            group.pitch = group.pitch.with(lane, note);
            self.pitch_group(voice / LANES);
        }
        self.voices[voice].gate = velocity.max(1.0);
    }

    pub fn note_off(&mut self, id: u32) {
        self.settle();
        for voice in 0..self.count {
            if self.voices[voice].id == id && matches!(self.voices[voice].key, Key::Down(_)) {
                if self.pedal {self.voices[voice].sustained = true} else {self.key_up(voice)}
            }
        }
    }

    fn key_up(&mut self, voice: usize) {
        self.release(voice);
        self.queue.release(voice);
        if let Key::Down(pitch) = self.voices[voice].key {self.voices[voice].key = Key::Up(pitch)}
    }

    fn release(&mut self, voice: usize) {
        let note = self.voices[voice].note;
        if !self.unison {
            self.end(voice);
        } else if note == self.unison_note && self.voices[voice].gate > 0.0 {
            // back to the nearest key that is still down
            let distance = |other: f32| libm::fabsf(libm::truncf(note - other));
            let nearest = self.voices[..self.count].iter().enumerate().filter(|&(other, state)| other != voice && state.gate > 0.0)
                .fold(None, |best: Option<f32>, (_, state)| match best {
                    Some(best) if distance(state.note) >= distance(best) => Some(best),
                    _ => Some(state.note)
                });
            if let Some(nearest) = nearest {
                self.unison_note = nearest;
                self.glide_to = nearest;
                self.start_glide();
            } else {
                for voice in 0..self.count {self.end(voice)}
                self.unison_gate = false;
            }
        }
        self.voices[voice].gate = 0.0;
    }

    fn hold_note(&mut self) {
        self.key_down(HOLD_ID, HOLD_PITCH, 0.0, 64.0);
        self.pedal = true;
        for voice in &mut self.voices[..self.count] {if voice.id == HOLD_ID && voice.key == Key::Down(HOLD_PITCH) {voice.sustained = true}}
    }

    fn pedal_up(&mut self) {
        self.pedal = false;
        for voice in 0..self.count {
            if core::mem::take(&mut self.voices[voice].sustained) {self.key_up(voice)}
        }
    }

    /// All sound ends at once.
    pub fn silence(&mut self) {
        let zero = F4::splat(0.0);
        for index in 0..GROUPS {
            let group = &mut self.groups[index];
            // phases that are as good as random
            let phase = |factor: f32| F4::from(core::array::from_fn(|lane| libm::fmodf((index * LANES + lane) as f32 * factor, 2.0) - 1.0));
            (group.phase_a, group.phase_b) = (phase(1.97), phase(1.87));
            for field in [&mut group.saw_a, &mut group.pulse_a, &mut group.saw_b, &mut group.pulse_b, &mut group.band, &mut group.low, &mut group.band2, &mut group.low2,
                &mut group.amp, &mut group.amp_way, &mut group.amp_level, &mut group.amp_attack, &mut group.env, &mut group.env_attack] {*field = zero}
            self.alive[index] = U4::splat(0);
        }
        for voice in 0..LIMIT {
            self.voices[voice] = Voice {key: Key::None, id: 0, gate: 0.0, note: -300.0, released: true, sustained: false};
            self.end(voice);
        }
        self.unison_note = 36.0;
        self.unison_gate = false;
        self.pedal = false;
        self.queue.clear(self.count);
        self.delay.clear();
        // what holds starts again
        self.holding = false;
    }

    /// Repeat: the LFO is the key.
    fn repeat(&mut self, down: bool) {
        for voice in 0..self.count {
            let gate = self.voices[voice].gate;
            if gate <= 0.0 && !self.unison_gate {continue}
            if down {
                self.start(voice, gate);
            } else if self.alive[voice / LANES].mask(lane_of(voice)).any() {
                self.end(voice);
            }
        }
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], external: Option<[&[f32]; 2]>) {
        self.settle();
        let level = 25.0 * self.values[MIXER_EXTERNAL];
        let mut start = 0;
        for (left, right) in left.chunks_mut(FRAMES).zip(right.chunks_mut(FRAMES)) {
            let frames = left.len().min(right.len());
            let input = external.filter(|_| level > 0.0).map(|sides| sides.map(|side| side.get(start..start + frames).unwrap_or(&[])));
            if let Some([a, b]) = input {
                self.signals.external.fill(0.0);
                for ((target, a), b) in self.signals.external.iter_mut().zip(a).zip(b) {*target = (a + b) * 0.5 * level}
            } else {
                self.signals.external.fill(0.0);
            }
            self.chunk(&mut left[..frames], &mut right[..frames]);
            start += frames;
        }
    }

    fn chunk(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len();
        self.sum[..frames].fill(F4::splat(0.0));
        let repeat = self.values[REPEAT] != 0.0;
        let step = self.frequency * self.tau + self.correction;
        let wheel = self.values[WHEEL] * 5.0;
        let noise_mix = self.values[WHEEL_MOD_NOISE];
        let to = |index: usize, amount: f32| if self.values[index] != 0.0 {amount} else {0.0};
        let (to_a, to_b, to_width_a, to_width_b, to_filter) =
            (to(WHEEL_MOD_FREQ_A, 0.4), to(WHEEL_MOD_FREQ_B, 0.4), to(WHEEL_MOD_PW_A, 1.0), to(WHEEL_MOD_PW_B, 1.0), to(WHEEL_MOD_FILTER, 60.0));
        self.settings.gliding = self.glide_step != 0.0;
        let mut done = 0;
        for index in 0..frames {
            // LFO, its edges are as steep as a sample
            self.phase += step;
            let half = 0.5 * step;
            let (saw, triangle, pulse);
            if self.high {
                let left = 1.0 - self.phase;
                if left > half {
                    pulse = self.pulse;
                    saw = self.saw * self.phase;
                    triangle = self.triangle * (2.0 * self.phase - 1.5);
                } else {
                    let part = 0.5 + left / step;
                    pulse = self.pulse * part;
                    saw = self.saw * (part - left);
                    triangle = self.triangle * (0.5 - step);
                    self.phase -= 1.0;
                    self.high = false;
                    self.held = if self.hold {self.red} else {0.0};
                    if repeat {
                        self.voices(done..index);
                        done = index;
                        self.repeat(true);
                    }
                }
            } else {
                let left = 0.5 - self.phase;
                if left > half {
                    pulse = 0.0;
                    triangle = self.triangle * (0.5 - 2.0 * self.phase);
                } else {
                    pulse = self.pulse * (0.5 - left / step);
                    triangle = self.triangle * (step - 0.5);
                    self.high = true;
                    if repeat {
                        self.voices(done..index);
                        done = index;
                        self.repeat(false);
                    }
                }
                saw = self.saw * self.phase;
            }
            let bits = self.register;
            self.register = (bits >> 1) | (bits ^ (bits >> 5) ^ (bits >> 13)) << 31;
            let white = (self.register & 1) as f32 - 0.5;
            self.red += (white - self.red) * self.red_factor;
            let lfo = pulse + saw + triangle + self.held + self.constant;
            let moved = (lfo + noise_mix * (self.red - lfo)) * wheel;
            let signals = &mut self.signals;
            signals.noise[index] = white;
            signals.bend_a[index] = to_a * moved;
            signals.bend_b[index] = to_b * moved;
            let [_, _, width_a, width_b, ..] = self.mix.0;
            signals.width_a[index] = width_a + to_width_a * moved;
            signals.width_b[index] = (width_b + to_width_b * moved).clamp(-1.0, 1.0);
            if self.mix_left > 0 {
                self.mix_left -= 1;
                for (value, step) in self.mix.0.iter_mut().zip(self.mix_step.0) {*value += step}
            }
            let [level_a, level_b, _, _, filter_env, keyboard, cutoff] = self.mix.0;
            signals.level_a[index] = level_a;
            signals.level_b[index] = level_b;
            signals.filter_env[index] = filter_env;
            signals.keyboard[index] = keyboard;
            signals.cutoff[index] = to_filter * moved + cutoff;
            if self.glide_step != 0.0 {
                self.glide_from += self.glide_step;
                if (self.glide_from - self.glide_to) * self.glide_step > 0.0 {
                    self.glide_from = self.glide_to;
                    self.glide_step = 0.0;
                }
            }
            signals.glide[index] = self.glide_from;
        }
        self.voices(done..frames);
        self.mix_down(left, right);
    }

    fn voices(&mut self, range: core::ops::Range<usize>) {
        if range.is_empty() {return}
        // the groups that sound, two at a time
        let mut waiting = None;
        for index in 0..self.count.div_ceil(LANES) {
            if !self.alive[index].any() {continue}
            let Some(first) = waiting.take() else {
                waiting = Some(index);
                continue;
            };
            let (mut groups, mut alive) = ([self.groups[first], self.groups[index]], [self.alive[first], self.alive[index]]);
            Group::render(&mut groups, &self.signals, &self.settings, &self.table, range.clone(), &mut alive, &mut self.sum);
            [self.groups[first], self.groups[index]] = groups;
            [self.alive[first], self.alive[index]] = alive;
        }
        if let Some(index) = waiting {
            let mut alive = [self.alive[index]];
            Group::render(core::array::from_mut(&mut self.groups[index]), &self.signals, &self.settings, &self.table, range.clone(), &mut alive, &mut self.sum);
            [self.alive[index]] = alive;
        }
        // all voices glide along, those without sound too
        if self.settings.gliding {self.pitch_unison(self.signals.glide[range.end - 1])}
    }

    fn mix_down(&mut self, left: &mut [f32], right: &mut [f32]) {
        let tone = self.values[A440] != 0.0;
        let sounds = self.alive.iter().any(|lanes| lanes.any());
        // the taps take 40 ms to a new time
        let slide = 25.0 * self.tau;
        // a voice may have ended within this stretch
        let sounds = sounds || self.sum[..left.len()].iter().any(|lanes| lanes.abs().above(F4::splat(0.0)).any());
        if !sounds && !tone && self.delay.silent() {
            let passed = (left.len() as i32).min(self.levels_left);
            for (level, step) in self.levels.0.iter_mut().zip(self.levels_step.0) {*level += step * passed as f32}
            self.levels_left -= passed;
            self.delay.pass(left.len(), slide);
            return;
        }
        let frames = left.len();
        let (mut dry, mut wet) = ([0.0; FRAMES], [[0.0; FRAMES]; 2]);
        for (target, lanes) in dry[..frames].iter_mut().zip(&self.sum) {*target = lanes.sum()}
        let ramp = (self.levels_left as usize).min(frames);
        let (mut levels, steps) = (self.levels.0, self.levels_step.0);
        if self.delay.active {
            let [left, right] = &mut wet;
            self.delay.process(&dry[..frames], &mut left[..frames], &mut right[..frames], [levels[3], steps[3]], ramp, slide);
        }
        let mut tones = [0.0; FRAMES];
        if tone {self.tone(&mut tones[..frames])}
        for index in 0..frames {
            if index < ramp {
                for (level, step) in levels.iter_mut().zip(steps) {*level += step}
            }
            let [volume, dry_level, wet_level, _] = levels;
            let sound = dry[index] * dry_level + tones[index];
            left[index] += volume * (sound + wet_level * wet[0][index]);
            right[index] += volume * (sound + wet_level * wet[1][index]);
        }
        self.levels.0 = levels;
        self.levels_left -= ramp as i32;
    }

    /// The A of 440 Hz to tune by.
    fn tone(&mut self, output: &mut [f32]) {
        let step = 440.0 * self.tau;
        let factor = frequency(&self.table, 55.0) * 6.283 * self.tau;
        for output in output {
            self.tone_phase += step;
            if self.tone_phase >= 1.0 {self.tone_phase -= 1.0}
            // a square with edges a sample long
            let edge = |distance: f32| (0.5 + distance / step).clamp(0.0, 1.0);
            let square = if self.tone_phase < 0.25 {1.0 - edge(self.tone_phase)} else if self.tone_phase < 0.75 {edge(self.tone_phase - 0.5)} else {edge(1.0 - self.tone_phase)};
            self.tone_low += (TONE * (square - 0.5) - self.tone_low) * factor;
            *output = self.tone_low;
        }
    }
}

fn lane_of(voice: usize) -> U4 {U4::from(core::array::from_fn(|lane| if lane == voice % LANES {u32::MAX} else {0}))}

fn mask_with(mask: F4, lane: usize, on: bool) -> F4 {
    let mut bits = mask.bits().array();
    bits[lane] = if on {u32::MAX} else {0};
    U4::from(bits).as_f32()
}

/// An envelope falls from its peak: attack, peak, factor, level and way.
fn decay(lane: usize, [attack, peak, factor, level, way]: [&mut F4; 5], values: [f32; 4]) {
    *attack = mask_with(*attack, lane, false);
    for (field, value) in [peak, factor, level, way].into_iter().zip(values) {*field = field.with(lane, value)}
}
