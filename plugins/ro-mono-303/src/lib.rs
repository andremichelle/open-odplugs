#![cfg_attr(target_family = "wasm", no_std)]

//! ro-mono-303 of Lemus as an odPlug: the TB-303's voice board (voice.rs) played by notes and by patterns
//! (sequencer.rs). The original's own sequencer needs the ROM of the TB-303's CPU and is not part of this port.

pub mod decimator;
pub mod fast;
pub mod notes;
pub mod sequencer;
pub mod settled;
pub mod units;
pub mod voice;

use abi::{float_value, int_value, Block, BlockFlags, EventRecord, FieldValue, GrooveFollower, Instrument, ParamValue, EVENT_CHOKE,
          EVENT_NOTE_OFF, EVENT_NOTE_ON};
use math::value_mapping::{Linear, LinearInteger};
use notes::Notes;
use sequencer::{is_own, Sequencer, LISTS, PATTERNS, ROOT, STEPS};
use units::UNITS;
use voice::{Controls, Lines, Voice};

const TUNING: [u16; 1] = [10];
const CUTOFF: [u16; 1] = [11];
const RESONANCE: [u16; 1] = [12];
const ENV_MOD: [u16; 1] = [13];
const DECAY: [u16; 1] = [14];
const ACCENT: [u16; 1] = [15];
const VOLUME: [u16; 1] = [16];
const WAVEFORM: [u16; 1] = [17];
const UNIT: [u16; 1] = [18];
const PATTERN: [u16; 1] = [19];
const RATE: [u16; 1] = [20];
const PATTERN_LIST: u16 = 21; // of objects: 1 the length, 2 to 6 the lists of the steps
const GROOVE: [u16; 1] = [22];
const LAMPS: [u16; 1] = [1000]; // gate, accent, slide and the step that plays, for the editor
const TUNING_MAPPING: Linear = Linear {min: -7.0, max: 7.0};
const KNOB_MAPPING: Linear = Linear {min: 0.0, max: 10.0};
const WAVEFORM_MAPPING: LinearInteger = LinearInteger {min: 0, max: 1};
const PATTERN_MAPPING: LinearInteger = LinearInteger {min: 0, max: PATTERNS as i32};
const RATE_MAPPING: LinearInteger = LinearInteger {min: 0, max: 3};
const POWER_ON: f64 = 0.005; // VOLUME below this is the POWER switch at OFF
const ACCENT_VELOCITY: f32 = 100.0;

pub struct State {
    voice: Voice,
    notes: Notes,
    controls: Controls,
    fresh: bool, // the voice settles before its next sample, with the waveform known by then
    pub sequencer: Sequencer,
    keys: Notes, // the held notes from outside while a pattern plays, they transpose it
    transpose: f64,
    parameters: [u32; 10],
    unit: u32,
    lengths: [u32; PATTERNS],
    lists: [[u32; LISTS]; PATTERNS],
    lamps: u32,
    step: i32
}

impl State {
    // changes reach the voice here, together: a note-off and a note-on on one sample are one change of its lines
    fn update_voice(&mut self) {
        self.voice.set_controls(self.controls);
        if self.fresh {
            self.voice.settle();
            self.fresh = false;
        }
        let Some(change) = self.notes.take_change() else {return};
        if change.started {
            // looked up here and not at the note, so that a key pressed on the first step already moves it
            self.transpose = if self.sequencer.playing() {self.keys.newest().map_or(0.0, |key| key - ROOT)} else {0.0};
        }
        let Lines {note, ..} = change.lines;
        self.voice.set_lines(Lines {note: note + self.transpose, ..change.lines}, change.trigger)
    }

    fn light_lamps(&self) {
        let pointer = abi::broadcast_ptr(self.lamps);
        if pointer == 0 {return}
        let lines = self.notes.lines();
        let values = unsafe {core::slice::from_raw_parts_mut(pointer as *mut f32, 4)};
        let lit = |lit: bool| if lines.gate && lit {1.0} else {0.0};
        values.copy_from_slice(&[lit(true), lit(lines.accent), lit(lines.slide), self.step as f32]);
    }
}

pub struct RoMono303;

impl Instrument for RoMono303 {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.voice = Voice::new(sample_rate as f64, UNITS[0]);
        state.notes = Notes::NONE;
        state.controls = Controls::DEFAULT;
        state.fresh = true;
        state.parameters = [&TUNING, &CUTOFF, &RESONANCE, &ENV_MOD, &DECAY, &ACCENT, &VOLUME, &WAVEFORM, &PATTERN, &RATE]
            .map(|path| abi::bind_parameter(path));
        state.unit = abi::observe_field(&UNIT);
        state.sequencer = Sequencer::new(GrooveFollower::observe(&GROOVE));
        state.keys = Notes::NONE;
        state.transpose = 0.0;
        for index in 0..PATTERNS {
            state.lengths[index] = abi::observe_field(&[PATTERN_LIST, index as u16, 1]);
            for list in 0..LISTS {state.lists[index][list] = abi::observe_field(&[PATTERN_LIST, index as u16, 2 + list as u16])}
        }
        state.lamps = abi::bind_broadcast(&LAMPS, 4);
        state.step = -1;
        abi::set_latency(libm::round(state.voice.latency()) as u32);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.parameters.iter().position(|parameter| *parameter == id) else {return};
        let controls = &mut state.controls;
        let knob = match index {
            0 => {
                controls.tuning = (float_value(value, &TUNING_MAPPING) as f64 + 7.0) / 14.0;
                return
            }
            1 => &mut controls.cutoff,
            2 => &mut controls.resonance,
            3 => &mut controls.env_mod,
            4 => &mut controls.decay,
            5 => &mut controls.accent,
            6 => &mut controls.volume,
            7 => {
                controls.square = int_value(value, &WAVEFORM_MAPPING) == 1;
                return
            }
            8 => {
                state.sequencer.selected = int_value(value, &PATTERN_MAPPING);
                return
            }
            _ => {
                state.sequencer.rate = int_value(value, &RATE_MAPPING).clamp(0, 3) as usize;
                return
            }
        };
        *knob = float_value(value, &KNOB_MAPPING) as f64 / 10.0;
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        match value {
            FieldValue::Int(value) if id == state.unit => {
                if let Some(unit) = UNITS.get(value as usize) {state.voice.set_calibration(*unit)}
            }
            FieldValue::Int(value) => {
                if let Some(index) = state.lengths.iter().position(|length| *length == id) {
                    state.sequencer.patterns[index].length = value
                }
            }
            FieldValue::Ints(values) => {
                for (pattern, ids) in state.sequencer.patterns.iter_mut().zip(&state.lists) {
                    let Some(list) = ids.iter().position(|list| *list == id) else {continue};
                    let count = values.len().min(STEPS);
                    pattern.lists[list][..count].copy_from_slice(&values[..count]);
                }
            }
            _ => {}
        }
    }

    const GENERATES: bool = true;

    fn generate_events(state: &mut State, from: f64, to: f64, flags: BlockFlags, out: &mut [EventRecord]) -> usize {
        let before = state.sequencer.playing();
        let count = state.sequencer.generate(from, to, flags, out);
        // a key held across the start or the end of the pattern falls silent
        if before != state.sequencer.playing() {
            state.notes.all_off();
            state.keys.all_off();
        }
        count
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        let transposes = state.sequencer.playing() && !is_own(event.id);
        let target = if transposes {&mut state.keys} else {&mut state.notes};
        match event.kind {
            EVENT_NOTE_ON => {
                let reference = if transposes {0.0} else {12.0 * libm::log2(abi::base_frequency() as f64 / 440.0)};
                let note = event.pitch as f64 + event.cent as f64 / 100.0 + reference;
                target.on(event.id, note, libm::roundf(event.velocity * 127.0) >= ACCENT_VELOCITY)
            }
            EVENT_NOTE_OFF => target.off(event.id),
            EVENT_CHOKE => {
                state.notes.all_off();
                state.keys.all_off();
            }
            _ => {}
        }
    }

    fn reset(state: &mut State) {
        state.notes = Notes::NONE;
        state.keys = Notes::NONE;
        state.sequencer.silence();
        state.fresh = true;
    }

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], block: &Block) {
        let [left, right] = output;
        if left.is_empty() {return}
        state.update_voice();
        let gain = if state.controls.volume < POWER_ON {0.0} else {1.0};
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            let value = state.voice.next() * gain;
            *left += value;
            *right += value;
        }
        state.step = state.sequencer.step_at(block.p0);
        state.light_lamps();
    }
}

abi::export_instrument!(RoMono303);
