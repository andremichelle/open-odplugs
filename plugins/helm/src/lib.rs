#![cfg_attr(target_family = "wasm", no_std)]
//! Helm by Matt Tytel. Controls and modulation have one value a part of a block, as in the original.

pub mod curves;
pub mod effects;
pub mod envelope;
pub mod filter;
pub mod formant;
pub mod lfo;
pub mod notes;
pub mod params;
pub mod routes;
pub mod simd;
pub mod stutter;
pub mod voice;
pub mod waves;

use abi::{bool_value, float_value, int_value, Block, EventRecord, FieldValue, Instrument, ParamValue};
use curves::{db_to_gain, Frames, Glide, Random, BLOCK};
use effects::{Blocker, Delay, Distortion, Reverb};
use lfo::{Lfo, Steps};
use math::value_mapping::{Decibel, Exponential, Linear, LinearInteger};
use notes::{Allocator, Arpeggiator, Event, Key, Settings, VOICES};
use params::*;
use routes::*;
use simd::F4;
use voice::{rate, square, Shared, Voice};

const PULSES: f64 = 960.0;
const FIRST_KEY: u16 = 10;
const ROUTES_KEY: u16 = 160;
/// What the editor shows: the thirteen sources, the LFOs' phases, the step, how many voices sound, the stages
/// of the newest voice's envelopes and the highest level since the last time.
const PLAYBACK: u16 = 170;
const PLAYBACK_LENGTH: usize = SOURCES + 9;
const SHOW_EVERY: u32 = 4;
/// Below, a voice or the output is silent.
const VOICE_FLOOR: f32 = 1e-5;
const FLOOR: f32 = 1e-6;

pub struct State {
    sample_rate: f64,
    ids: [u32; COUNT],
    routes_id: u32,
    playback: u32,
    blocks: u32,
    values: Values,
    routes: Routes,
    random: Random,
    notes: Allocator,
    arpeggiator: Arpeggiator,
    was_arpeggiating: bool,
    lfos: [Lfo; 2],
    steps: Steps,
    /// The sources there is one of; those of a voice are its last one's.
    sources: [f32; SOURCES],
    cutoff: f64,
    lfo_steps: [f64; 3],
    arpeggio_step: f64,
    voices: [Voice; VOICES],
    audio: [Frames; VOICES],
    style: [f32; 2],
    distortion: Distortion,
    delay: Delay,
    blocker: Blocker,
    reverb: Reverb,
    volume: Glide,
    quiet: f64,
    peak: f32,
    asleep: bool
}

impl State {
    fn wake(&mut self) {
        self.asleep = false;
        self.quiet = 0.0;
    }

    fn silence(&mut self) {
        self.notes.init();
        self.arpeggiator.clear();
        self.delay.clear();
        self.reverb.clear();
        self.blocker.clear();
        self.asleep = true;
    }

    // where the song is, for the LFOs that follow it and the steps: they reach it at the end of the part they compute
    fn follow(&mut self, seconds: f64, part: usize) {
        let frames = seconds * self.sample_rate - part as f64;
        for (index, retrigger) in [MONO_LFO_1_RETRIGGER, MONO_LFO_2_RETRIGGER].into_iter().enumerate() {
            if self.values[retrigger] == 2.0 {self.lfos[index].follow(frames * self.lfo_steps[index])}
        }
        let count = (self.values[NUM_STEPS] as i32).clamp(1, 32) as usize;
        self.steps.follow(frames * self.lfo_steps[2], count);
    }

    fn switch_arpeggiator(&mut self) {
        let on = self.values[ARP_ON] != 0.0;
        if on != self.was_arpeggiating {
            self.arpeggiator.clear();
            self.notes.all_off();
            self.was_arpeggiating = on;
        }
    }

    // the LFOs, the steps and what they move; gives the values the voices start from
    fn modulate(&mut self, frames: usize, beats_per_second: f64) -> Values {
        let sample_rate = self.sample_rate;
        let mut values = self.values;
        values[BEATS_PER_MINUTE] = beats_per_second as f32;
        let to = values[CUTOFF] as f64;
        self.cutoff = to + (self.cutoff - to) * libm::exp(-core::f64::consts::TAU * 3.0 * frames as f64 / sample_rate);
        values[CUTOFF] = self.cutoff as f32;
        for route in self.routes.all() {
            if route.late && is_global(route.target) {values[route.target] += self.sources[route.source] * route.amount}
        }
        let restart = self.notes.restart.take();
        for source in self.routes.mono_order {
            let beats = if values[BEATS_PER_MINUTE] == beats_per_second as f32 {beats_per_second} else {values[BEATS_PER_MINUTE].max(0.0) as f64};
            let value = if source == STEPS {
                let mut left = frames;
                if let Some(offset) = restart.filter(|_| values[STEP_SEQUENCER_RETRIGGER] == 1.0) {
                    self.steps.restart();
                    left = frames - offset;
                }
                let step = rate(&values, STEP_FREQUENCY, STEP_SEQUENCER_SYNC, STEP_SEQUENCER_TEMPO, beats) / sample_rate;
                self.lfo_steps[2] = step;
                let count = (values[NUM_STEPS] as i32).clamp(1, 32) as usize;
                self.steps.next(&values[STEP_SEQ_00..STEP_SEQ_00 + count], step, values[STEP_SMOOTHING] as f64, left, sample_rate)
            } else {
                let index = source - MONO_LFO_1;
                let [frequency, sync, tempo, wave, amplitude, retrigger] = if index == 0 {
                    [MONO_LFO_1_FREQUENCY, MONO_LFO_1_SYNC, MONO_LFO_1_TEMPO, MONO_LFO_1_WAVEFORM, MONO_LFO_1_AMPLITUDE, MONO_LFO_1_RETRIGGER]
                } else {
                    [MONO_LFO_2_FREQUENCY, MONO_LFO_2_SYNC, MONO_LFO_2_TEMPO, MONO_LFO_2_WAVEFORM, MONO_LFO_2_AMPLITUDE, MONO_LFO_2_RETRIGGER]
                };
                let mut left = frames;
                if let Some(offset) = restart.filter(|_| values[retrigger] == 1.0) {
                    self.lfos[index].restart(&mut self.random);
                    left = frames - offset;
                }
                let step = rate(&values, frequency, sync, tempo, beats) / sample_rate;
                self.lfo_steps[index] = step;
                self.lfos[index].next(values[wave] as usize, step, left, &mut self.random) * values[amplitude]
            };
            self.sources[source] = value;
            self.routes.apply(&mut values, source, value, |route| !route.late);
        }
        self.arpeggio_step = rate(&values, ARP_FREQUENCY, ARP_SYNC, ARP_TEMPO, beats_per_second) / sample_rate;
        values
    }

    // all voices into `sum`
    fn play(&mut self, values: &Values, beats_per_second: f64, frames: usize, sum: &mut Frames) {
        self.notes.legato = values[LEGATO] != 0.0;
        self.notes.limit((values[POLYPHONY] as i32).clamp(1, 32) as usize);
        let shared = Shared {frames, sample_rate: self.sample_rate, beats_per_second, values, routes: &self.routes, waves: waves::waves()};
        let Self {notes, voices, audio, random, ..} = self;
        let mut active = [0; VOICES];
        let count = notes.active().len();
        active[..count].copy_from_slice(notes.active());
        let active = &active[..count];
        for &voice in active {voices[voice as usize].render(&shared, &mut notes.orders[voice as usize], random, &mut audio[voice as usize])}
        if values[FILTER_ON] != 0.0 {
            let style = [values[FILTER_STYLE], if values[FILTER_STYLE] == 2.0 {values[FILTER_SHELF]} else {self.style[1]}];
            let fresh = style != self.style;
            self.style = style;
            for group in active.chunks(4) {filter::process(voices, audio, group, style[0] == 1.0, fresh, frames)}
        } else {
            self.style = [-1.0; 2];
        }
        let mut silent = [false; VOICES];
        for (index, &voice) in active.iter().enumerate() {
            let (voice, order) = (voice as usize, &notes.orders[voice as usize]);
            let (voice, audio) = (&mut voices[voice], &mut audio[voice]);
            if values[STUTTER_ON] != 0.0 {voice.stutter.process(frames, voice.started, audio)}
            if values[FORMANT_ON] != 0.0 {voice.formant.process(voice.formant_at, self.sample_rate, frames, voice.started, audio)}
            let gain = voice.gain;
            for (group, (sum, audio)) in sum.chunks_exact_mut(4).zip(audio.chunks_exact(4)).take(frames.div_ceil(4)).enumerate() {
                (F4::load(sum) + F4::load(audio) * gain.four(group * 4)).store(sum);
            }
            let last = gain.first + gain.step * (frames - 1) as f32;
            silent[index] = order.event != Event::On && gain.first.abs() <= VOICE_FLOOR && last.abs() <= VOICE_FLOOR;
            if index + 1 == count {
                for (source, value) in voice.sources.iter().enumerate() {if !is_mono(source) {self.sources[source] = *value}}
            }
        }
        notes.retire(&silent);
        if notes.active().is_empty() {
            for (source, value) in self.sources.iter_mut().enumerate() {if !is_mono(source) {*value = 0.0}}
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], beats_per_second: f64) {
        let frames = left.len();
        self.switch_arpeggiator();
        if self.was_arpeggiating {
            let values = &self.values;
            let mut moved = [values[ARP_GATE], values[ARP_OCTAVES], values[ARP_PATTERN]];
            for route in self.routes.all() {
                if let Some(index) = [ARP_GATE, ARP_OCTAVES, ARP_PATTERN].iter().position(|&target| target == route.target) {
                    moved[index] += self.sources[route.source] * route.amount;
                }
            }
            let settings = Settings {step: self.arpeggio_step, gate: moved[0] as f64, octaves: (moved[1] as i32).max(1) as usize, pattern: moved[2] as i32 as usize};
            self.arpeggiator.next(settings, frames, self.sample_rate, &mut self.notes, &mut self.random);
        }
        let values = self.modulate(frames, beats_per_second);
        let mut audio: Frames = [0.0; BLOCK + 4];
        self.play(&values, beats_per_second, frames, &mut audio);

        if values[DISTORTION_ON] != 0.0 {
            let drive = db_to_gain(values[DISTORTION_DRIVE] as f64) as f32;
            self.distortion.process(values[DISTORTION_TYPE] as usize, drive, values[DISTORTION_MIX], frames, &mut audio);
        }
        if values[DELAY_ON] != 0.0 {
            let hz = rate(&values, DELAY_FREQUENCY, DELAY_SYNC, DELAY_TEMPO, beats_per_second);
            self.delay.process(hz, values[DELAY_FEEDBACK].clamp(-1.0, 1.0), values[DELAY_DRY_WET], self.sample_rate, frames, &mut audio);
        }
        self.blocker.process(self.sample_rate, &mut audio[..frames]);
        let mut sides = [audio; 2];
        if values[REVERB_ON] != 0.0 {
            self.reverb.process(values[REVERB_FEEDBACK], values[REVERB_DAMPING], values[REVERB_DRY_WET], frames, &audio, &mut sides);
        }
        let volume = self.volume.line(square(values[VOLUME]), false, frames);
        let mut peak = F4::splat(0.0);
        let limit = F4::splat(2.1);
        for (target, side) in [left, right].into_iter().zip(&mut sides) {
            for (index, side) in side.chunks_exact_mut(4).take(frames.div_ceil(4)).enumerate() {
                let value = (F4::load(side) * volume.four(index * 4)).min(limit).max(F4::splat(-2.1));
                peak = peak.max(value.abs());
                value.store(side);
            }
            for (target, side) in target.iter_mut().zip(side) {*target += *side}
        }
        let peak = peak.array().into_iter().fold(0.0, f32::max);
        self.peak = self.peak.max(peak);
        let sounds = peak >= FLOOR;
        if sounds || !self.notes.is_idle() || !self.arpeggiator.is_idle() {
            self.quiet = 0.0;
        } else {
            self.quiet += frames as f64;
            self.asleep = self.quiet > self.sample_rate / 2.0;
        }
    }

    fn show(&mut self) {
        self.blocks = self.blocks.wrapping_add(1);
        if self.blocks % SHOW_EVERY != 0 || !abi::broadcast_active(self.playback) {return}
        let target = abi::broadcast_ptr(self.playback) as *mut f32;
        if target.is_null() {return}
        // SAFETY: the engine gave PLAYBACK_LENGTH floats there
        let target = unsafe { core::slice::from_raw_parts_mut(target, PLAYBACK_LENGTH) };
        let (sources, rest) = target.split_at_mut(SOURCES);
        sources.copy_from_slice(&self.sources);
        let last = self.notes.active().last().map(|&voice| &self.voices[voice as usize]);
        let [amp, filter, modulation] = last.map_or([0.0; 3], Voice::stages);
        rest.copy_from_slice(&[self.lfos[0].phase(), self.lfos[1].phase(), last.map_or(0.0, Voice::lfo_phase), self.steps.step as f32, self.notes.active().len() as f32,
            amp, filter, modulation, self.peak]);
        self.peak = 0.0;
    }
}

pub struct Helm;

impl Instrument for Helm {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        waves::waves();
        state.sample_rate = sample_rate as f64;
        state.ids = core::array::from_fn(|index| if index == BEATS_PER_MINUTE {u32::MAX} else {abi::bind_parameter(&[FIRST_KEY + index as u16])});
        state.routes_id = abi::observe_field(&[ROUTES_KEY]);
        state.playback = abi::bind_broadcast(&[PLAYBACK], PLAYBACK_LENGTH as u32);
        state.notes.init();
        state.notes.polyphony = 32;
        state.arpeggiator.init();
        state.delay.init();
        state.reverb.init(state.sample_rate);
        state.routes.read("");
        state.style = [-1.0; 2];
        // the first cutoff is there at once
        state.cutoff = f64::NAN;
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.ids.iter().position(|&other| other == id) else {return};
        let Range {kind, min, max} = RANGES[index];
        let whole = LinearInteger {min: 0, max: (max - min) as i32};
        let linear = Linear {min, max};
        let exponential = Exponential {min, max};
        state.values[index] = match kind {
            Kind::Choice => min + int_value(value, &whole) as f32,
            Kind::Count => int_value(value, &LinearInteger {min: min as i32, max: max as i32}) as f32,
            Kind::Switch => bool_value(value) as i32 as f32,
            // the shortest time is none
            Kind::Time => {
                let ms = float_value(value, &exponential);
                if ms <= min {0.0} else {libm::sqrtf(ms / 1000.0)}
            }
            Kind::Rate => libm::log2f(float_value(value, &exponential)),
            Kind::Level => libm::exp10f(float_value(value, &Decibel::new(min, -12.0, max)) / 40.0),
            Kind::Cutoff => 12.0 * libm::log2f(float_value(value, &exponential) / 8.175_799),
            Kind::Glide => libm::log2f(float_value(value, &exponential) / 12.0),
            Kind::Half => float_value(value, &linear) / 2.0,
            Kind::Cents => float_value(value, &linear) / 100.0,
            Kind::Milli => float_value(value, &linear) / 1000.0,
            Kind::Plain | Kind::Tempo => float_value(value, &linear)
        };
        if index == CUTOFF && state.cutoff.is_nan() {state.cutoff = state.values[CUTOFF] as f64}
        state.wake();
    }

    fn field_changed(state: &mut State, _id: u32, value: FieldValue) {
        let FieldValue::String(text) = value else {return};
        state.routes.read(text);
        state.wake();
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        state.wake();
        state.switch_arpeggiator();
        let arpeggiates = state.was_arpeggiating;
        match event.kind {
            abi::EVENT_NOTE_ON => {
                let key = Key {id: event.id, key: event.pitch as f32 + event.cent * 0.01, velocity: event.velocity};
                if arpeggiates {state.arpeggiator.note_on(key)} else {state.notes.note_on(key, 0)}
            }
            abi::EVENT_NOTE_OFF if arpeggiates => state.arpeggiator.note_off(event.id),
            abi::EVENT_NOTE_OFF => state.notes.note_off(event.id, 0),
            abi::EVENT_CHOKE => {
                state.arpeggiator.clear();
                state.notes.all_off();
            }
            _ => {}
        }
    }

    fn reset(state: &mut State) {state.silence()}

    fn process_audio(state: &mut State, [left, right]: [&mut [f32]; 2], block: &Block) {
        let range = block.s0 as usize..(block.s1 as usize).min(left.len()).min(right.len());
        if range.is_empty() {return}
        let beats_per_second = block.bpm as f64 / 60.0;
        if block.flags.playing() {state.follow(block.p0 / PULSES / beats_per_second, range.len().min(BLOCK))}
        let mut from = range.start;
        while from < range.end {
            let to = range.end.min(from + BLOCK);
            if !state.asleep {state.render(&mut left[from..to], &mut right[from..to], beats_per_second)}
            from = to;
        }
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {state.show()}
}

abi::export_instrument!(Helm);
