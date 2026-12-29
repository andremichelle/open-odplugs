#![cfg_attr(target_family = "wasm", no_std)]

//! Xenon, a granular synthesizer: voices start grains (grain.rs), a room (room.rs) takes what they send.

pub mod grain;
pub mod params;
pub mod room;
pub mod simd;
pub mod voice;
pub mod window;

use abi::{Block, EventRecord, FieldValue, Instrument, ParamValue, SampleRef, SampleView, EVENT_CHOKE, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use grain::{Bus, Frames, Grain, Start, BLOCK, POOL};
use params::*;
use room::Room;
use voice::{Rates, Stage, Voice};
use window::Windows;

const FIRST_PARAMETER: u16 = 10;
const SAMPLE_FIELD: u16 = 60;
const MODULATION_FIELD: u16 = 61;
// for the editor: the number of grains, then of each its place, its width and its level
const GRAINS_KEY: u16 = 100;
const GRAIN_VALUES: usize = 3;
// the parameters from 0 to 1 with the modulation of the newest voice
const LIVE_KEY: u16 = 101;
const VOICE_LIMIT: usize = 16;
const HELD: usize = 32;
// the editor draws a frame in about six blocks
const SHOW_BLOCKS: u32 = 4;
const CHOKE_MS: f64 = 5.0;

#[derive(Clone, Copy)]
struct Held {id: u32, key: f64}

#[derive(Clone, Copy)]
struct Lfo {phase: f64, hold: f64, value: f64}

pub struct State {
    params: Params,
    windows: Windows,
    room: Room,
    grains: [Grain; POOL],
    voices: [Voice; VOICE_LIMIT],
    envelopes: [Frames; VOICE_LIMIT],
    // the held keys, the newest last, for Mono
    held: [Held; HELD],
    held_count: usize,
    lfos: [Lfo; 2],
    random: u32,
    clock: u32,
    blocks: u32,
    sample_rate: f64,
    tempo: f64,
    sample: Option<u32>,
    sample_id: u32,
    ids: [u32; COUNT],
    depth_ids: [[u32; SOURCES]; TARGETS.len()],
    grains_id: u32,
    live_id: u32,
    // the steps of both envelopes, and the frames they were computed for
    amp: Rates,
    choke: Rates,
    env: Rates,
    env_frames: usize,
    rates_changed: bool
}

fn wave(shape: i32, phase: f64, hold: f64) -> f64 {
    match shape {
        0 => libm::sin(core::f64::consts::TAU * phase),
        1 => 1.0 - 4.0 * (phase - 0.5).abs(),
        2 => 2.0 * phase - 1.0,
        3 => if phase < 0.5 {1.0} else {-1.0},
        _ => hold
    }
}

fn in_scale(scale: i32, semitone: i32) -> bool {
    let degree = semitone.rem_euclid(12);
    match scale {
        1 => degree == 0,
        2 => degree == 0 || degree == 7,
        3 => matches!(degree, 0 | 2 | 4 | 5 | 7 | 9 | 11),
        4 => matches!(degree, 0 | 2 | 3 | 5 | 7 | 8 | 10),
        _ => true
    }
}

fn next_random(random: &mut u32) -> f64 {
    *random ^= *random << 13;
    *random ^= *random >> 17;
    *random ^= *random << 5;
    *random as f64 / 4294967296.0
}

fn bipolar(random: &mut u32) -> f64 {next_random(random) * 2.0 - 1.0}

fn random_pitch(random: &mut u32, range: f64, scale: i32) -> f64 {
    if range <= 0.0 {return 0.0}
    if scale == 0 {return bipolar(random) * range}
    let limit = range as i32;
    let steps = || (-limit..=limit).filter(|&semitone| in_scale(scale, semitone));
    let pick = (next_random(random) * steps().count() as f64) as usize;
    steps().nth(pick).unwrap_or(0) as f64
}

impl State {
    fn silence(&mut self) {
        self.voices = [Voice::IDLE; VOICE_LIMIT];
        for grain in self.grains.iter_mut() {grain.active = false}
        self.held_count = 0;
    }

    fn limit(&self) -> usize {if self.params.int(MODE) == 0 {1} else {self.params.int(VOICES) as usize}}

    fn note_on(&mut self, id: u32, key: f64, velocity: f64) {
        self.clock += 1;
        if self.held_count == HELD {
            self.held.copy_within(1.., 0);
            self.held_count -= 1;
        }
        self.held[self.held_count] = Held {id, key};
        self.held_count += 1;
        let (clock, glides) = (self.clock, self.params.get(GLIDE) > 0.0);
        if self.params.int(MODE) == 0 {
            let voice = &mut self.voices[0];
            let legato = voice.active && voice.gate;
            return voice.start(id, key, velocity, legato, glides, clock)
        }
        let limit = self.limit();
        let voices = &mut self.voices[..limit];
        let chosen = voices.iter().position(|voice| !voice.active)
            .or_else(|| (0..limit).min_by_key(|&index| voices[index].started)).unwrap_or(0);
        voices[chosen].start(id, key, velocity, false, glides, clock);
    }

    fn note_off(&mut self, id: u32) {
        if let Some(index) = self.held[..self.held_count].iter().position(|held| held.id == id) {
            self.held.copy_within(index + 1..self.held_count, index);
            self.held_count -= 1;
        }
        if self.params.int(MODE) == 0 && self.voices[0].active && self.voices[0].id == id && self.held_count > 0 {
            let Held {id, key} = self.held[self.held_count - 1];
            let velocity = self.voices[0].velocity;
            let glides = self.params.get(GLIDE) > 0.0;
            return self.voices[0].start(id, key, velocity, true, glides, self.clock)
        }
        for voice in self.voices.iter_mut() {
            if voice.active && voice.gate && voice.id == id {voice.release()}
        }
    }

    fn advance_lfos(&mut self, frames: usize) {
        for (index, lfo) in self.lfos.iter_mut().enumerate() {
            let (rate, shape) = [(LFO1_RATE, LFO1_SHAPE), (LFO2_RATE, LFO2_SHAPE)][index];
            lfo.phase += self.params.get(rate) * frames as f64 / self.sample_rate;
            if lfo.phase >= 1.0 {
                lfo.phase -= libm::floor(lfo.phase);
                lfo.hold = bipolar(&mut self.random);
            }
            lfo.value = wave(self.params.int(shape), lfo.phase, lfo.hold);
        }
    }

    fn sources(&self, voice: &Voice) -> Sources {
        let mut sources = [0.0; SOURCES];
        sources[LFO1] = self.lfos[0].value;
        sources[LFO2] = self.lfos[1].value;
        sources[ENV1] = voice.amp.level;
        sources[ENV2] = voice.env.level;
        sources[BY_VELOCITY] = voice.velocity;
        sources[KEY] = (voice.note - 60.0) / 60.0;
        sources[BY_WHEEL] = self.params.get(WHEEL);
        sources[BY_PRESSURE] = self.params.get(PRESSURE);
        sources
    }

    // frames between two grains, None when the density sets them
    fn sync_interval(&self) -> Option<f64> {
        let sync = self.params.int(SYNC);
        if sync == 0 {None} else {Some(self.sample_rate * 60.0 / self.tempo / (1 << (sync - 1)) as f64)}
    }

    fn spawn(&mut self, index: usize, offset: usize, sample: &SampleRef) {
        if sample.frame_count < 4 {return}
        let Some(free) = self.grains.iter().position(|grain| !grain.active) else {return};
        let voice = self.voices[index];
        let mut sources = self.sources(&voice);
        let (params, random) = (&self.params, &mut self.random);
        sources[RANDOM] = bipolar(random);
        let get = |id: usize| params.modulated(id, &sources);
        // the order of the random numbers is the original's
        let place = get(POSITION) + voice.scan + bipolar(random) * get(SPRAY) * 0.5;
        let size = get(SIZE);
        let reverse = next_random(random) < get(REVERSE);
        let key = if params.int(KEY_TRACK) == 1 {voice.note - 60.0} else {0.0};
        let semitones = get(PITCH) + get(FINE) * 0.01 + key + random_pitch(random, get(PITCH_RANDOM), params.int(SCALE));
        let cutoff = get(CUTOFF) * libm::exp2(get(CUTOFF_RANDOM) * 4.0 * bipolar(random));
        let azimuth = get(AZIMUTH) + bipolar(random) * get(SPREAD) * 0.5;
        let distance = (get(DISTANCE) * libm::exp(bipolar(random) * get(DISTANCE_RANDOM) * 1.386_294_361_119_890_6)).clamp(0.5, 30.0);
        let turn = if next_random(random) < 0.5 {-360.0} else {360.0} * get(MOTION);
        let density = match self.sync_interval() {
            Some(interval) => self.sample_rate / interval,
            None => self.params.modulated(DENSITY, &sources)
        };
        let get = |id: usize| self.params.modulated(id, &sources);
        // many grains at once are quieter
        let overlap = (density * size * 0.001).max(1.0);
        let start = Start {
            voice: index as u8, position: (place - libm::floor(place)) * sample.frame_count as f64,
            increment: if reverse {-1.0} else {1.0} * sample.sample_rate as f64 / self.sample_rate, length: size * 0.001 * self.sample_rate,
            age: -(offset as f64), shape: get(SHAPE), semitones, filter: self.params.int(FILTER_TYPE), cutoff, resonance: get(RESONANCE),
            azimuth, elevation: get(ELEVATION), distance, turn, room: get(ROOM), gain: get(GAIN) - 10.0 * libm::log10(overlap)
        };
        self.grains[free].spawn(start, &self.params, self.sample_rate as f32);
    }

    fn update_rates(&mut self, frames: usize) {
        let get = |ids: [usize; 4]| ids.map(|id| self.params.get(id));
        if self.rates_changed {
            let amp = get([ATTACK, DECAY, SUSTAIN, RELEASE]);
            self.amp = Rates::new(amp, 1.0, self.sample_rate);
            self.choke = Rates::new([amp[0], amp[1], amp[2], CHOKE_MS], 1.0, self.sample_rate);
        }
        if self.rates_changed || self.env_frames != frames {
            self.env = Rates::new(get([ENV2_ATTACK, ENV2_DECAY, ENV2_SUSTAIN, ENV2_RELEASE]), frames as f64, self.sample_rate);
            self.env_frames = frames;
        }
        self.rates_changed = false;
    }

    fn advance_voices(&mut self, frames: usize, sample: Option<&SampleRef>) {
        self.update_rates(frames);
        let limit = self.limit();
        let glide = self.params.get(GLIDE);
        let glide = if glide > 0.0 {1.0 - libm::exp(-5000.0 * frames as f64 / (glide * self.sample_rate))} else {1.0};
        let velocity_amount = self.params.get(VELOCITY);
        for index in 0..VOICE_LIMIT {
            let voice = &mut self.voices[index];
            if !voice.active {continue}
            if index >= limit && voice.gate {voice.release()}
            let level = 1.0 - velocity_amount * (1.0 - voice.velocity);
            let rates = if voice.choked {&self.choke} else {&self.amp};
            for value in self.envelopes[index][..frames].iter_mut() {*value = (level * voice.amp.step(rates)) as f32}
            voice.env.step(&self.env);
            voice.note += (voice.target - voice.note) * glide;
            if let Some(sample) = sample {
                voice.scan += self.params.get(SCAN) * frames as f64 * sample.sample_rate as f64 / self.sample_rate / sample.frame_count.max(1) as f64;
                voice.scan -= libm::floor(voice.scan);
            }
            if voice.amp.stage == Stage::Idle {
                voice.active = false;
                for grain in self.grains.iter_mut() {if grain.start.voice as usize == index {grain.active = false}}
                continue
            }
            if !voice.gate {continue}
            let mut countdown = voice.countdown;
            if countdown < frames as f64 {
                let voice = *voice;
                let interval = self.sync_interval()
                    .unwrap_or_else(|| self.sample_rate / self.params.modulated(DENSITY, &self.sources(&voice)));
                while countdown < frames as f64 {
                    if let Some(sample) = sample {self.spawn(index, countdown.max(0.0) as usize, sample)}
                    countdown += interval;
                }
            }
            self.voices[index].countdown = countdown - frames as f64;
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], sample: Option<&SampleRef>) {
        let frames = left.len();
        let (mut out_left, mut out_right, mut send) = ([0.0; BLOCK], [0.0; BLOCK], [0.0; BLOCK]);
        self.advance_lfos(frames);
        self.advance_voices(frames, sample);
        if let Some(sample) = sample {
            let stereo = sample.channel_count > 1;
            let mut bus = Bus {left: &mut out_left, right: &mut out_right, room: &mut send};
            let (windows, voices, sample_rate) = (&self.windows, &self.envelopes, self.sample_rate as f32);
            let mut active = self.grains.iter_mut().filter(|grain| grain.active);
            let mut silent: [Grain; 3] = [IDLE_GRAIN; 3];
            let mut spare = silent.iter_mut();
            while let Some(first) = active.next() {
                // the last group is filled up with silent ones
                let mut next = || active.next().or_else(|| spare.next());
                let (Some(second), Some(third), Some(fourth)) = (next(), next(), next()) else {break};
                let mut four = [first, second, third, fourth];
                match sample.view() {
                    SampleView::F32 {left, right} =>
                        grain::render(&mut four, windows, voices, left, right, stereo, frames, sample_rate, &mut bus),
                    SampleView::I16 {left, right} =>
                        grain::render(&mut four, windows, voices, left, right, stereo, frames, sample_rate, &mut bus)
                }
            }
        }
        self.room.process(&send[..frames], &mut out_left[..frames], &mut out_right[..frames]);
        let width = self.params.get(WIDTH) as f32;
        for index in 0..frames {
            let middle = 0.5 * (out_left[index] + out_right[index]);
            let side = 0.5 * (out_left[index] - out_right[index]) * width;
            left[index] += middle + side;
            right[index] += middle - side;
        }
    }

    fn show(&mut self) {
        if abi::broadcast_active(self.grains_id) {
            let target = abi::broadcast_ptr(self.grains_id) as *mut f32;
            if !target.is_null() {
                // SAFETY: the engine gave as many floats
                let target = unsafe { core::slice::from_raw_parts_mut(target, 1 + POOL * GRAIN_VALUES) };
                let mut count = 0;
                if let Some(sample) = self.sample.and_then(abi::resolve_sample) {
                    let length = sample.frame_count.max(1) as f32;
                    let sounding = self.grains.iter().filter(|grain| grain.active && grain.start.age >= 0.0);
                    for (grain, values) in sounding.zip(target[1..].chunks_exact_mut(GRAIN_VALUES)) {
                        let place = grain.start.position as f32 / length;
                        let level = grain.level(&self.windows) * self.envelopes[grain.start.voice as usize][0];
                        values.copy_from_slice(&[place - libm::floorf(place), grain.span() / length, level]);
                        count += 1;
                    }
                }
                target[0] = count as f32;
            }
        }
        if abi::broadcast_active(self.live_id) {
            let target = abi::broadcast_ptr(self.live_id) as *mut f32;
            if !target.is_null() {
                let newest = self.voices.iter().filter(|voice| voice.active).max_by_key(|voice| voice.started).copied();
                let sources = self.sources(&newest.unwrap_or(Voice::IDLE));
                // SAFETY: the engine gave as many floats
                let target = unsafe { core::slice::from_raw_parts_mut(target, TARGETS.len()) };
                for (value, &id) in target.iter_mut().zip(TARGETS.iter()) {*value = self.params.normal(id, &sources) as f32}
            }
        }
    }
}

// SAFETY: numbers, bools and arrays of them
const IDLE_GRAIN: Grain = unsafe { core::mem::zeroed() };

pub struct Xenon;

impl Instrument for Xenon {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.sample_rate = sample_rate as f64;
        state.tempo = 120.0;
        state.random = 0x9e37_79b9;
        state.sample = None;
        state.voices = [Voice::IDLE; VOICE_LIMIT];
        state.rates_changed = true;
        state.windows.init();
        state.room.init(sample_rate as f64);
        state.ids = core::array::from_fn(|index| abi::bind_parameter(&[FIRST_PARAMETER + index as u16]));
        state.depth_ids = core::array::from_fn(|target| core::array::from_fn(|source|
            abi::observe_field(&[MODULATION_FIELD, TARGETS[target] as u16 + 1, source as u16 + 1])));
        state.sample_id = abi::observe_sample(&[SAMPLE_FIELD]);
        state.grains_id = abi::bind_broadcast(&[GRAINS_KEY], (1 + POOL * GRAIN_VALUES) as u32);
        state.live_id = abi::bind_broadcast(&[LIVE_KEY], TARGETS.len() as u32);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        if let Some(index) = state.ids.iter().position(|&other| other == id) {
            state.params.set(index, value);
            state.rates_changed = true;
        }
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let FieldValue::Float(depth) = value else {return};
        for (target, ids) in state.depth_ids.iter().enumerate() {
            if let Some(source) = ids.iter().position(|&other| other == id) {
                return state.params.set_depth(TARGETS[target], source, depth)
            }
        }
    }

    fn sample_changed(state: &mut State, id: u32, sample: Option<u32>) {
        if id != state.sample_id {return}
        state.sample = sample;
        for grain in state.grains.iter_mut() {grain.active = false}
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            EVENT_NOTE_ON => state.note_on(event.id, event.pitch as f64 + event.cent as f64 / 100.0, event.velocity as f64),
            EVENT_NOTE_OFF => state.note_off(event.id),
            EVENT_CHOKE => {
                state.held_count = 0;
                for voice in state.voices.iter_mut() {
                    voice.release();
                    voice.choked = true;
                }
            }
            _ => {}
        }
    }

    fn reset(state: &mut State) {
        state.silence();
        state.room.clear();
    }

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], block: &Block) {
        state.tempo = if block.bpm > 1.0 {block.bpm as f64} else {120.0};
        let sample = state.sample.and_then(abi::resolve_sample).filter(|sample| sample.frame_count > 0);
        let [left, right] = output;
        for (left, right) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {state.render(left, right, sample.as_ref())}
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {
        state.blocks = state.blocks.wrapping_add(1);
        if state.blocks % SHOW_BLOCKS == 0 {state.show()}
    }
}

#[cfg(target_family = "wasm")]
abi::export_instrument!(Xenon);
