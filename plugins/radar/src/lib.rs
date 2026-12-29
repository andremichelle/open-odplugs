#![cfg_attr(target_family = "wasm", no_std)]

pub mod geometry;
pub mod heads;
pub mod simd;

use abi::{float_value, int_value, resolve_sample, with_planes, Block, EventRecord, FieldValue, Instrument, ParamValue, SampleRef};
use core::f32::consts::FRAC_PI_2;
use geometry::Pattern;
use heads::{fit, read, Frames, BLOCK};
use math::value_mapping::{Exponential, Linear, LinearInteger};
use simd::Stored;

pub const PATTERNS: usize = 12;
const PULSES: f64 = 960.0;
const PATTERN: u16 = 10;
const BARS: u16 = 11;
const GRAIN: u16 = 12;
const PITCH: u16 = 13;
const KEYS: u16 = 14;
const PLAY: u16 = 15;
const ATTACK: u16 = 16;
const RELEASE: u16 = 17;
const VOLUME: u16 = 18;
const SAMPLE_FIELD: u16 = 20;
const PATTERNS_FIELD: u16 = 21;
// what the editor shows: playing, pattern, the ray's phase, both heads, the fade and the length of a grain
const PLAYBACK: u16 = 100;
const PLAYBACK_LENGTH: usize = 7;
const HELD: usize = 32;
// Free fades with the transport, a loop cut off by a note fades as fast
const FADE_MS: f32 = 5.0;

const PATTERN_RANGE: LinearInteger = LinearInteger {min: 1, max: PATTERNS as i32};
const BARS_RANGE: LinearInteger = LinearInteger {min: 1, max: 16};
const GRAIN_RANGE: Exponential = Exponential {min: 5.0, max: 250.0};
const PITCH_RANGE: Linear = Linear {min: -24.0, max: 24.0};
const CHOICE: LinearInteger = LinearInteger {min: 0, max: 1};
const ATTACK_RANGE: Exponential = Exponential {min: 0.1, max: 1000.0};
const RELEASE_RANGE: Exponential = Exponential {min: 1.0, max: 2000.0};
const VOLUME_RANGE: Linear = Linear {min: -48.0, max: 6.0};

#[derive(Clone, Copy)]
struct Note {id: u32, key: f32, pitch: u8, velocity: f32}

/// Two read heads and how far the sound has faded from the first to the second.
#[derive(Clone, Copy)]
struct Pair {positions: [f64; 2], step: f64, fade: f32, slope: f32}

/// The loop a new note cut off.
#[derive(Clone, Copy)]
struct Tail {pair: Pair, level: f32, remaining: usize, length: usize}

pub struct State {
    sample_rate: f64,
    ids: [u32; 9],
    sample_id: u32,
    sample: Option<u32>,
    pattern_ids: [u32; PATTERNS],
    playback: u32,
    patterns: [Pattern; PATTERNS],
    // parameters
    picked: usize,
    bars: i32,
    grain_ms: f32,
    pitch: f32,
    keys_pick_pitch: bool,
    free: bool,
    attack_ms: f32,
    release_ms: f32,
    gain: f32,
    // notes, the last one is the one that counts
    held: [Note; HELD],
    held_count: usize,
    last: Note,
    /// The pattern the last note picked, 1 to 12, 0 for none: Free keeps it until Pattern moves.
    latched: usize,
    retrigger: bool,
    // the loop
    envelope: f32,
    free_phase: f64,
    phase: f64,
    pattern: usize,
    exit: f64,
    restart: bool,
    heads: [f64; 2],
    step: f64,
    grain: usize,
    fade: usize,
    toward_second: bool,
    tail: Tail,
    // of the last frame, for the tail
    level: f32
}

impl State {
    fn stop(&mut self) {
        self.held_count = 0;
        self.retrigger = false;
        self.envelope = 0.0;
        self.tail.remaining = 0;
        self.restart = true;
        self.free_phase = 0.0;
    }

    fn note_on(&mut self, note: Note) {
        if self.held_count == 0 && self.envelope <= 0.0 {
            // a loop that starts from a note starts at its beginning
            self.restart = true;
            self.free_phase = 0.0;
        }
        self.release(|held| held.pitch == note.pitch);
        if self.held_count == HELD {self.release(|_| true)}
        self.held[self.held_count] = note;
        self.held_count += 1;
        self.last = note;
        self.retrigger = true;
    }

    fn release(&mut self, ends: impl Fn(&Note) -> bool) {
        let mut kept = 0;
        for index in 0..self.held_count {
            if !ends(&self.held[index]) {
                self.held[kept] = self.held[index];
                kept += 1;
            }
        }
        self.held_count = kept;
        // the pitch and the pattern go back to the newest key, its velocity stays
        if kept > 0 {self.last = Note {velocity: self.last.velocity, ..self.held[kept - 1]}}
    }

    // the head that is silent jumps to where the ray points
    fn jump<T: Stored>(&mut self, head: usize, phase: f64, plane: &[T]) {
        if let Some(exit) = self.patterns[self.pattern].trace(phase) {self.exit = exit}
        let length = plane.len() as f64;
        let position = self.exit * length;
        self.heads[head] = wrap(position + fit(plane, self.heads[1 - head], position, self.step), length);
    }

    fn render<T: Stored>(&mut self, left: &mut [f32], right: &mut [f32], planes: [&[T]; 2], locked: Option<f64>, turn: f64) {
        let length = planes[0].len() as f64;
        let gate = if self.free {locked.is_some()} else {self.held_count > 0};
        let per_ms = self.sample_rate as f32 * 0.001;
        let [attack, release] = [self.attack_ms, self.release_ms].map(|ms| 1.0 / (if self.free {FADE_MS} else {ms} * per_ms).max(1.0));
        let full = self.gain * if self.free {1.0} else {self.last.velocity};
        let mut done = 0;
        while done < left.len() {
            let mut frames = (left.len() - done).min(BLOCK);
            let (mut out_left, mut out_right) = ([0.0; BLOCK + 4], [0.0; BLOCK + 4]);
            let tail_frames = frames.min(self.tail.remaining);
            // the loop is over in the frame its envelope reaches 0
            let sounding = if gate {frames} else {((self.envelope / release) as usize).min(frames)};
            if sounding == 0 {
                self.envelope = 0.0;
                self.restart = true;
                if tail_frames == 0 {return}
                frames = tail_frames;
            } else {
                frames = sounding;
                let phase = locked.map_or(self.free_phase, |phase| fraction(phase + done as f64 * turn));
                if self.restart {
                    self.restart = false;
                    self.exit = self.patterns[self.pattern].trace(phase).unwrap_or(phase);
                    self.heads = [self.exit * length; 2];
                    self.fade = 0;
                    self.toward_second = true;
                    self.jump(1, phase, planes[0]);
                }
                // the heads take turns: the one that has faded out jumps
                if self.toward_second && self.fade + 1 >= self.grain {
                    self.toward_second = false;
                    self.fade = self.grain;
                    self.jump(0, phase, planes[0]);
                } else if !self.toward_second && self.fade <= 1 {
                    self.toward_second = true;
                    self.fade = 0;
                    self.jump(1, phase, planes[0]);
                } else {
                    self.fade = if self.toward_second {self.fade + 1} else {self.fade - 1};
                }
                let until_jump = if self.toward_second {self.grain - self.fade} else {self.fade};
                frames = frames.min(until_jump.max(1));
                let slope = if self.toward_second {1.0} else {-1.0} / self.grain as f32;
                let pair = Pair {positions: self.heads, step: self.step, fade: self.fade as f32 / self.grain as f32, slope};
                let (first, rise) = if gate {(self.envelope + attack, attack)} else {(self.envelope - release, -release)};
                pair.play(planes, [first * full, rise * full], full, frames, &mut out_left, &mut out_right);
                self.envelope = (self.envelope + rise * frames as f32).clamp(0.0, 1.0);
                self.level = self.envelope * full;
                self.fade = if self.toward_second {self.fade + frames - 1} else {self.fade + 1 - frames};
                self.heads = self.heads.map(|head| wrap(head + self.step * frames as f64, length));
                self.free_phase = fraction(self.free_phase + turn * frames as f64);
                self.phase = fraction(phase + turn * frames as f64);
            }
            let tail_frames = frames.min(self.tail.remaining);
            if tail_frames > 0 {
                let tail = &mut self.tail;
                let slope = tail.level / tail.length as f32;
                tail.pair.play(planes, [tail.remaining as f32 * slope, -slope], tail.level, tail_frames, &mut out_left, &mut out_right);
                tail.pair.positions = tail.pair.positions.map(|head| wrap(head + tail.pair.step * tail_frames as f64, length));
                tail.remaining -= tail_frames;
            }
            for (target, source) in [(&mut *left, &out_left), (&mut *right, &out_right)] {
                for (target, source) in target[done..done + frames].iter_mut().zip(source) {*target += source}
            }
            done += frames;
        }
    }

    fn play(&mut self, left: &mut [f32], right: &mut [f32], sample: &SampleRef, locked: Option<f64>, turn: f64) {
        let rate = sample.sample_rate as f64;
        let transpose = if self.keys_pick_pitch && self.held_count > 0 {self.last.key - 60.0} else {0.0};
        self.step = rate / self.sample_rate * libm::exp2((self.pitch + transpose) as f64 / 12.0);
        let grain = ((self.grain_ms as f64 * 0.001 * self.sample_rate + 0.5) as usize).max(32);
        if self.grain != grain {
            // the fade goes on from where it is
            if self.grain > 0 {self.fade = (self.fade * grain / self.grain).min(grain)}
            self.grain = grain;
        }
        // a note starts the loop again, the one it cuts off fades out beside it
        if core::mem::take(&mut self.retrigger) && !self.free && self.envelope > 0.0 {
            let length = ((FADE_MS * 0.001) as f64 * self.sample_rate + 0.5) as usize;
            let pair = Pair {positions: self.heads, step: self.step, fade: self.fade as f32 / self.grain as f32, slope: 0.0};
            self.tail = Tail {pair, level: self.level, remaining: length.max(1), length: length.max(1)};
            self.envelope = 0.0;
            self.restart = true;
            self.free_phase = 0.0;
        }
        with_planes!(sample, |first, second| self.render(left, right, [first, second], locked, turn));
    }

    fn show(&self) {
        if !abi::broadcast_active(self.playback) {return}
        let target = abi::broadcast_ptr(self.playback) as *mut f32;
        if target.is_null() {return}
        // SAFETY: the engine gave PLAYBACK_LENGTH floats there
        let target = unsafe { core::slice::from_raw_parts_mut(target, PLAYBACK_LENGTH) };
        let length = self.sample.and_then(resolve_sample).map_or(1.0, |sample| sample.frame_count.max(1) as f64);
        target.copy_from_slice(&[(self.envelope > 0.0) as i32 as f32, self.pattern as f32, self.phase as f32,
            (self.heads[0] / length) as f32, (self.heads[1] / length) as f32,
            self.fade as f32 / self.grain.max(1) as f32, (self.grain as f64 * self.step / length) as f32]);
    }
}

impl Pair {
    // adds both heads, `level` its value at the first frame and its step, up to `full`
    fn play<T: Stored>(&self, planes: [&[T]; 2], level: [f32; 2], full: f32, frames: usize, left: &mut Frames, right: &mut Frames) {
        let mut levels = [[0.0; BLOCK + 4]; 2];
        let [first, second] = &mut levels;
        let angle = self.fade * FRAC_PI_2;
        let (mut cos, mut sin) = (libm::cosf(angle), libm::sinf(angle));
        let turn = self.slope * FRAC_PI_2;
        let (turn_cos, turn_sin) = (libm::cosf(turn), libm::sinf(turn));
        for (index, (first, second)) in first[..frames].iter_mut().zip(second[..frames].iter_mut()).enumerate() {
            let level = (level[0] + level[1] * index as f32).min(full);
            *first = cos * level;
            *second = sin * level;
            (cos, sin) = (cos * turn_cos - sin * turn_sin, sin * turn_cos + cos * turn_sin);
        }
        for (position, levels) in self.positions.iter().zip(&levels) {
            read(planes[0], planes[1], *position, self.step, levels, frames, left, right);
        }
    }
}

fn fraction(value: f64) -> f64 {value - libm::floor(value)}

// into the looping sample, however short it is
fn wrap(position: f64, length: f64) -> f64 {
    let position = position - libm::floor(position / length) * length;
    if position < length {position} else {0.0}
}

pub struct Radar;

impl Instrument for Radar {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.sample_rate = sample_rate as f64;
        state.restart = true;
        state.ids = [PATTERN, BARS, GRAIN, PITCH, KEYS, PLAY, ATTACK, RELEASE, VOLUME].map(|key| abi::bind_parameter(&[key]));
        state.playback = abi::bind_broadcast(&[PLAYBACK], PLAYBACK_LENGTH as u32);
        state.sample_id = abi::observe_sample(&[SAMPLE_FIELD]);
        state.pattern_ids = core::array::from_fn(|index| abi::observe_field(&[PATTERNS_FIELD, index as u16]));
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.ids.iter().position(|&other| other == id) else {return};
        match index as u16 + PATTERN {
            PATTERN => {
                let picked = (int_value(value, &PATTERN_RANGE) - 1) as usize;
                if picked != state.picked {state.latched = 0}
                state.picked = picked;
            }
            BARS => state.bars = int_value(value, &BARS_RANGE),
            GRAIN => state.grain_ms = float_value(value, &GRAIN_RANGE),
            PITCH => state.pitch = float_value(value, &PITCH_RANGE),
            KEYS => state.keys_pick_pitch = int_value(value, &CHOICE) == 1,
            PLAY => state.free = int_value(value, &CHOICE) == 1,
            ATTACK => state.attack_ms = float_value(value, &ATTACK_RANGE),
            RELEASE => state.release_ms = float_value(value, &RELEASE_RANGE),
            _ => {
                let db = float_value(value, &VOLUME_RANGE);
                state.gain = if db <= VOLUME_RANGE.min {0.0} else {libm::powf(10.0, db / 20.0)};
            }
        }
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let FieldValue::String(text) = value else {return};
        if let Some(index) = state.pattern_ids.iter().position(|&other| other == id) {state.patterns[index].read(text)}
    }

    fn sample_changed(state: &mut State, _id: u32, sample: Option<u32>) {
        state.sample = sample;
        state.restart = true;
        state.tail.remaining = 0;
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            abi::EVENT_NOTE_ON => state.note_on(Note {
                id: event.id, key: event.pitch as f32 + event.cent * 0.01, pitch: event.pitch as u8, velocity: event.velocity
            }),
            abi::EVENT_NOTE_OFF => state.release(|note| note.id == event.id),
            abi::EVENT_CHOKE => state.held_count = 0,
            _ => {}
        }
    }

    fn reset(state: &mut State) {state.stop()}

    fn process_audio(state: &mut State, [left, right]: [&mut [f32]; 2], block: &Block) {
        let range = block.s0 as usize..(block.s1 as usize).min(left.len()).min(right.len());
        let quarters = state.bars.max(1) as f64 * abi::bar_at(block.p0).length / PULSES;
        // of a turn of the ray, a frame
        let turn = block.bpm as f64 / 60.0 / state.sample_rate / quarters;
        let locked = block.flags.playing().then(|| fraction(block.p0 / PULSES / quarters));
        let noted = state.held_count > 0;
        if !state.keys_pick_pitch && noted {state.latched = state.last.pitch as usize % PATTERNS + 1}
        let by_note = !state.keys_pick_pitch && (noted || state.free) && state.latched > 0;
        state.pattern = if by_note {state.latched - 1} else {state.picked};
        let Some(sample) = state.sample.and_then(resolve_sample).filter(|sample| sample.frame_count > 0) else {return};
        state.play(&mut left[range.clone()], &mut right[range], &sample, locked, turn);
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {state.show()}
}

abi::export_instrument!(Radar);
