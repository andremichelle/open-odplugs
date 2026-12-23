#![cfg_attr(target_family = "wasm", no_std)]
//! coopiano by Peter Cooper (https://github.com/peterc/coopiano), a physically modelled piano, as an odPlug.
//! The worker solves the hammer strikes and computes the soundboard, this module only plays them.

#[path = "../shared/layout.rs"]
pub mod layout;
#[path = "../shared/random.rs"]
mod random;
mod bank;
mod board;
mod fft;
mod resampler;
mod reverb;
mod strikes;
mod voice;

use abi::{float_value, Block, EventRecord, Instrument, Job, JobStatus, ParamValue, EVENT_CHOKE, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use bank::Bank;
use board::Board;
use layout::*;
use math::value_mapping::Linear;
use resampler::Resampler;
use reverb::Reverb;
use strikes::Strikes;
use voice::Voice;

pub const CHUNK: usize = 64;
const VOICES: usize = 160;
const GAIN: f32 = 0.0011;
const FADE: usize = 441; // 10 ms, a stolen voice fades out
const LATE: usize = FS / 10; // a note its strike did not come for in time is dropped
const VOLUME: [u16; 1] = [10];
const REVERB: [u16; 1] = [11];
const SUSTAIN: [u16; 1] = [12];
const VOLUME_MAPPING: Linear = Linear {min: -24.0, max: 12.0};
const UNIT_MAPPING: Linear = Linear {min: 0.0, max: 1.0};

#[repr(C)]
#[derive(Clone, Copy)]
struct Note {
    id: u32,
    key: usize,
    velocity: usize,
    age: usize,
    released: bool
}

#[repr(C)]
pub struct State {
    model: Model,
    model_jobs: [Option<Job>; MODEL_PARTS],
    model_parts: usize, // taken over, in order
    filters_job: Option<Job>,
    failed: bool,
    strikes: Strikes,
    voices: [Voice; VOICES],
    waiting: [Note; VOICES],
    waiting_count: usize,
    notes: u64,
    bank: Bank,
    board: Board,
    reverb: Reverb,
    resampler: Resampler,
    own: [[f32; CHUNK]; KEYS],
    fade: [f32; FADE],
    fade_position: usize,
    fade_left: usize,
    blocker: [[f32; 2]; 2],
    quiet: usize, // samples since the soundboard fell silent
    gain: f32,
    mix: f32,
    target_gain: f32,
    target_mix: f32,
    settled: bool,
    pedal: f32,
    ids: [u32; 3]
}

pub struct Coopiano;

impl Instrument for Coopiano {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.resampler.init(sample_rate as usize);
        abi::set_latency(state.resampler.latency());
        state.model_parts = 0;
        state.failed = !state.resampler.supported();
        state.notes = 1;
        state.settled = false;
        state.target_gain = GAIN;
        state.target_mix = 0.3;
        state.pedal = 0.0;
        state.strikes.init();
        state.clear();
        state.ids = [abi::bind_parameter(&VOLUME), abi::bind_parameter(&REVERB), abi::bind_parameter(&SUSTAIN)];
        state.load(sample_rate as u32);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        if id == state.ids[0] {
            state.target_gain = GAIN * libm::powf(10.0, float_value(value, &VOLUME_MAPPING) / 20.0)
        } else if id == state.ids[1] {
            state.target_mix = float_value(value, &UNIT_MAPPING)
        } else if id == state.ids[2] {
            state.pedal = float_value(value, &UNIT_MAPPING);
            let contact = damper_contact(state.pedal);
            for voice in state.voices.iter_mut().filter(|voice| voice.occupied && !voice.held) {
                voice.set_damper(&state.model, contact)
            }
        }
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            EVENT_NOTE_ON => state.note_on(event),
            EVENT_NOTE_OFF => state.note_off(event.id),
            EVENT_CHOKE => {
                state.waiting_count = 0;
                state.voices.iter_mut().filter(|voice| voice.occupied).for_each(|voice| {
                    voice.held = false;
                    voice.choke();
                })
            }
            _ => {}
        }
    }

    fn reset(state: &mut State) {
        state.clear();
        if state.ready() {state.bank.reset(&state.model)}
    }

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], block: &Block) {
        let [left, right] = output;
        let range = block.s0 as usize..(block.s1 as usize).min(left.len()).min(right.len());
        if range.is_empty() || state.failed {return}
        let frames = range.len();
        if !state.ready() {
            state.take_part();
            state.age_waiting(frames);
            return
        }
        state.strikes.update(frames);
        state.start_waiting();
        let needed = state.resampler.needed(frames);
        let mut rendered = 0;
        while rendered < needed {
            let count = (needed - rendered).min(CHUNK);
            let mut native = [[0.0f32; CHUNK]; 2];
            state.render(count, &mut native);
            state.resampler.push(&native, count);
            rendered += count;
        }
        state.resampler.pull(&mut left[range.clone()], &mut right[range]);
        state.age_waiting(frames);
    }
}

// how far the damper touches the strings of a released key: the pedal clears them past the middle of its travel
fn damper_contact(pedal: f32) -> f32 {
    let x = ((pedal - 0.25) / 0.4).clamp(0.0, 1.0);
    let seated = 1.0 - x * x * (3.0 - 2.0 * x);
    seated * seated
}

fn limit(value: f32) -> f32 {
    const KNEE: f32 = 0.8;
    let level = value.abs();
    if level <= KNEE {value} else {libm::copysignf(KNEE + (1.0 - KNEE) * libm::tanhf((level - KNEE) / (1.0 - KNEE)), value)}
}

impl State {
    fn ready(&self) -> bool {self.model_parts == MODEL_PARTS && self.filters_job.is_none()}

    fn clear(&mut self) {
        self.voices.iter_mut().for_each(|voice| voice.stop());
        self.waiting_count = 0;
        self.board.reset();
        self.reverb.reset();
        self.resampler.reset();
        self.fade.fill(0.0);
        self.fade_position = 0;
        self.fade_left = 0;
        self.blocker = [[0.0; 2]; 2];
        self.quiet = reverb::TAIL;
    }

    fn model_part(&mut self, part: usize) -> &mut [u8] {
        let bytes = unsafe { core::slice::from_raw_parts_mut((&raw mut self.model).cast::<u8>(), MODEL_BYTES) };
        &mut bytes[part * PART_BYTES..((part + 1) * PART_BYTES).min(MODEL_BYTES)]
    }

    fn load(&mut self, rate: u32) {
        if self.failed {return}
        let filters = &mut self.resampler.filters;
        let bytes = unsafe { core::slice::from_raw_parts_mut(filters.as_mut_ptr().cast::<u8>(), filters.len() * 4) };
        self.filters_job = abi::submit_job(0, "filters", &[&rate.to_le_bytes()], bytes);
        self.failed = self.filters_job.is_none();
        for part in 0..MODEL_PARTS {
            self.model_jobs[part] = abi::submit_job(0, "part", &[&(part as u32).to_le_bytes()], self.model_part(part));
            self.failed |= self.model_jobs[part].is_none();
        }
    }

    // one result per call, so no block has to copy much. Returns whether there was one.
    fn take_part(&mut self) -> bool {
        let filters = self.filters_job.is_some();
        let job = if filters {self.filters_job} else {self.model_jobs[self.model_parts]};
        let Some(job) = job else {return false};
        match abi::poll_job(job) {
            JobStatus::Pending => return false,
            JobStatus::Failed => {
                self.failed = true;
                return false
            }
            JobStatus::Done(_) => {}
        }
        if filters {self.filters_job = None} else {self.model_parts += 1}
        if self.ready() {self.bank.reset(&self.model)}
        true
    }

    fn note_on(&mut self, event: &EventRecord) {
        if self.failed {return}
        // a note is waiting, now everything that is there is worth taking over at once
        while !self.ready() && self.take_part() {}
        let note = Note {
            id: event.id,
            key: (event.pitch as usize).clamp(FIRST_KEY, FIRST_KEY + KEYS - 1) - FIRST_KEY,
            velocity: (libm::roundf(event.velocity * 127.0) as usize).clamp(1, 127),
            age: 0,
            released: false
        };
        self.strikes.want(note.key, note.velocity);
        if self.ready() {
            // without the exact strike the note waits a block for it, then takes the closest there is
            if self.strikes.exact(note.key, note.velocity).is_some() && self.start(&note) {return}
            self.strikes.ask();
        }
        if self.waiting_count < VOICES {
            self.waiting[self.waiting_count] = note;
            self.waiting_count += 1;
        }
    }

    fn note_off(&mut self, id: u32) {
        let contact = damper_contact(self.pedal);
        for voice in self.voices.iter_mut().filter(|voice| voice.occupied && voice.held && voice.id == id) {
            voice.held = false;
            voice.set_damper(&self.model, contact);
        }
        self.waiting[..self.waiting_count].iter_mut().filter(|note| note.id == id).for_each(|note| note.released = true);
    }

    fn start_waiting(&mut self) {
        let mut kept = 0;
        for index in 0..self.waiting_count {
            let note = self.waiting[index];
            if self.start(&note) {
                if note.released {self.note_off(note.id)}
            } else {
                self.strikes.want(note.key, note.velocity);
                self.waiting[kept] = note;
                kept += 1;
            }
        }
        self.waiting_count = kept;
    }

    fn age_waiting(&mut self, frames: usize) {
        let mut kept = 0;
        for index in 0..self.waiting_count {
            let mut note = self.waiting[index];
            note.age += frames;
            if note.age <= LATE {
                self.waiting[kept] = note;
                kept += 1;
            }
        }
        self.waiting_count = kept;
    }

    // false while there is no strike for the note
    fn start(&mut self, note: &Note) -> bool {
        let Some(strike) = self.strikes.nearest(note.key, note.velocity) else {return false};
        let Some(index) = self.free_voice() else {return true};
        let seed = 0x9e3779b97f4a7c15 ^ self.notes.wrapping_mul(0x100000001b3) ^ ((FIRST_KEY + note.key) as u64) << 32;
        self.voices[index].start(&self.model, &self.strikes.words, strike, note.id, seed, self.notes as usize);
        self.notes += 1;
        true
    }

    // a free one, or the quietest: released ones first, never one younger than its first level
    fn free_voice(&mut self) -> Option<usize> {
        if let Some(index) = self.voices.iter().position(|voice| !voice.occupied) {return Some(index)}
        let order = |voice: &Voice| (voice.held, voice.level);
        let mut victim: Option<usize> = None;
        for (index, voice) in self.voices.iter().enumerate().filter(|(_, voice)| voice.level >= 0.0) {
            if victim.is_none_or(|victim| order(voice) < order(&self.voices[victim])) {victim = Some(index)}
        }
        let index = victim?;
        let mut position = self.fade_position;
        let mut done = 0;
        while done < FADE {
            let mut force = [0.0f32; CHUNK];
            let force = &mut force[..CHUNK.min(FADE - done)];
            self.voices[index].render(&self.model, &self.strikes.words, force);
            for value in force.iter() {
                let window = 0.5 * (1.0 + libm::cosf(core::f32::consts::PI * done as f32 / FADE as f32));
                self.fade[position] += value * window;
                position = (position + 1) % FADE;
                done += 1;
            }
            if !self.voices[index].occupied {break}
        }
        self.fade_left = FADE;
        self.voices[index].stop();
        Some(index)
    }

    // `count` samples at 44.1 kHz
    fn render(&mut self, count: usize, output: &mut [[f32; CHUNK]; 2]) {
        let mut force = [0.0f32; CHUNK];
        let mut even = [0.0f32; CHUNK]; // the force no region owns
        let mut regions = [[0.0f32; CHUNK]; REGIONS];
        let mut struck = [false; KEYS];
        let mut held = [false; KEYS];
        let mut scratch = [0.0f32; CHUNK];
        for voice in self.voices.iter_mut().filter(|voice| voice.occupied) {
            held[voice.key] |= voice.held;
            voice.render(&self.model, &self.strikes.words, &mut scratch[..count]);
            let own = &mut self.own[voice.key];
            if !struck[voice.key] {
                struck[voice.key] = true;
                own.fill(0.0);
            }
            let table = &self.model.keys[voice.key];
            let (region, fraction) = (table.region as usize, table.region_fraction);
            for (index, value) in scratch[..count].iter().enumerate() {
                force[index] += value;
                own[index] += value;
                regions[region][index] += (1.0 - fraction) * value;
                if fraction > 0.0 {regions[region + 1][index] += fraction * value}
            }
        }
        for index in 0..count.min(self.fade_left) {
            force[index] += self.fade[self.fade_position];
            even[index] += self.fade[self.fade_position];
            self.fade[self.fade_position] = 0.0;
            self.fade_position = (self.fade_position + 1) % FADE;
        }
        self.fade_left = self.fade_left.saturating_sub(count);
        let mut wet = [0.0f32; CHUNK];
        let lift = 1.0 - damper_contact(self.pedal);
        self.bank.process(&self.model, &force[..count], &self.own, &struck, &held, lift, &mut wet);
        for index in 0..count {
            force[index] += wet[index];
            even[index] += wet[index];
        }
        for region in &mut regions {
            region[..count].iter_mut().zip(&even).for_each(|(region, even)| *region += even / REGIONS as f32);
        }
        if self.board.asleep() && self.quiet >= reverb::TAIL && force[..count].iter().all(|value| *value == 0.0) {return}
        if !self.board.asleep() || force[..count].iter().any(|value| *value != 0.0) {
            self.quiet = 0;
            self.board.process(&self.model, &regions, &force[..count], output);
        } else {self.quiet += count}
        self.finish(count, output);
    }

    fn finish(&mut self, count: usize, output: &mut [[f32; CHUNK]; 2]) {
        const POLE: f32 = 1.0 - core::f32::consts::TAU * 20.0 / FS as f32;
        if !self.settled {
            self.settled = true;
            self.gain = self.target_gain;
            self.mix = self.target_mix;
        }
        let gain_step = (self.target_gain - self.gain) / count as f32;
        let mix_step = (self.target_mix - self.mix) / count as f32;
        for index in 0..count {
            let mut frame = [output[0][index], output[1][index]];
            for (value, [input, blocked]) in frame.iter_mut().zip(&mut self.blocker) {
                *blocked = *value - *input + POLE * *blocked;
                *input = *value;
                *value = *blocked;
            }
            let wet = self.reverb.process(frame);
            self.gain += gain_step;
            self.mix += mix_step;
            for channel in 0..2 {output[channel][index] = limit((frame[channel] + self.mix * wet[channel]) * self.gain)}
        }
        self.gain = self.target_gain;
        self.mix = self.target_mix;
    }
}

abi::export_instrument!(Coopiano);
