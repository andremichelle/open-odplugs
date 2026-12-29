#![cfg_attr(target_family = "wasm", no_std)]
//! Six Sines by Paul Walker (baconpaul). Four voices are computed at once.

pub mod engine;
pub mod envelope;
pub mod functions;
pub mod group;
pub mod lfo;
pub mod node;
pub mod noise;
pub mod operator;
pub mod output;
pub mod params;
pub mod patch;
pub mod simd;
pub mod waves;

use abi::{bool_value, float_value, int_value, Block, EventRecord, FieldValue, Instrument, ParamValue};
use engine::{Engine, SHOWN};
use math::value_mapping::{Decibel, Exponential, Linear, LinearInteger};
use params::{common_offset, own, Read, COMMON, COMMON_COUNT, COUNT, NODES, NODE_KEY, NODE_STARTS, STEPS_KEYS};

/// Everything that is worked out only now and then is worked out for so many samples.
pub const BLOCK: usize = 8;

const PULSES: f64 = 960.0;
/// What the editor shows: how loud the operators and both sides are, and how many voices sound.
const LEVELS: u16 = 200;
const SHOW_EVERY: u32 = 4;
/// The last samples for the analyzer: how many there were so far, then a ring.
const SCOPE: u16 = 201;
const SCOPE_SAMPLES: usize = 8192;
/// Ids are given one after the other, more than one for a few.
const IDS: usize = COUNT + 256;
const NOBODY: u16 = u16::MAX;

pub struct State {
    /// The value an id stands for.
    parameters: [u16; IDS],
    fields: [u16; IDS],
    levels: u32,
    scope: u32,
    written: u32,
    blocks: u32,
    playing: bool,
    engine: Engine
}

pub struct SixSines;

impl State {
    fn listen(&mut self, left: &[f32], right: &[f32]) {
        if !abi::broadcast_active(self.scope) {return}
        let target = abi::broadcast_ptr(self.scope) as *mut f32;
        if target.is_null() {return}
        // SAFETY: the engine gave as many floats there
        let target = unsafe { core::slice::from_raw_parts_mut(target, SCOPE_SAMPLES + 1) };
        for (left, right) in left.iter().zip(right) {
            target[1 + self.written as usize % SCOPE_SAMPLES] = (left + right) * 0.5;
            // a float counts so far without a gap
            self.written = (self.written + 1) & 0xff_ffff;
        }
        target[0] = self.written as f32;
    }
}

fn remember(ids: &mut [u16; IDS], id: u32, index: usize) {
    if let Some(slot) = ids.get_mut(id as usize) {*slot = index as u16}
}

/// How the value at an index is read.
fn read_of(index: usize) -> Read {
    let node = NODE_STARTS.partition_point(|&start| start <= index) - 1;
    let offset = index - NODE_STARTS[node];
    if offset >= COMMON_COUNT {return own(node)[offset - COMMON_COUNT].1}
    let steps = params::lfo::STEPS;
    if offset < steps {COMMON[offset].1} else if offset < steps + 16 {Read::Plain} else {COMMON[offset - 16].1}
}

impl Instrument for SixSines {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.parameters = [NOBODY; IDS];
        state.fields = [NOBODY; IDS];
        for node in 0..NODES {
            let key = NODE_KEY + node as u16;
            let common = COMMON.iter().enumerate().map(|(index, entry)| (common_offset(index), entry));
            let entries = own(node).iter().enumerate().map(|(index, entry)| (COMMON_COUNT + index, entry));
            for (offset, entry) in common.chain(entries) {
                let index = NODE_STARTS[node] + offset;
                let path = [key, entry.0[0], entry.0[1]];
                let path = if entry.0[1] == 0 {&path[..2]} else {&path[..]};
                if matches!(entry.1, Read::Plain) {
                    remember(&mut state.fields, abi::observe_field(path), index);
                } else {
                    remember(&mut state.parameters, abi::bind_parameter(path), index);
                }
            }
            remember(&mut state.fields, abi::observe_field(&[key, STEPS_KEYS[0], STEPS_KEYS[1]]), NODE_STARTS[node] + params::lfo::STEPS);
        }
        state.levels = abi::bind_broadcast(&[LEVELS], SHOWN as u32);
        state.scope = abi::bind_broadcast(&[SCOPE], SCOPE_SAMPLES as u32 + 1);
        state.engine.init(sample_rate);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(&index) = state.parameters.get(id as usize).filter(|&&index| index != NOBODY) else {return};
        let index = index as usize;
        let (value, smooth) = match read_of(index) {
            Read::Linear(min, max, scale) => (float_value(value, &Linear {min, max}) * scale, true),
            Read::Exponential(min, max) => (float_value(value, &Exponential {min, max}), true),
            Read::Octaves(min, max) => (libm::log2f(float_value(value, &Exponential {min, max})), true),
            Read::Time => (envelope::from_milliseconds(float_value(value, &Exponential {min: 0.5, max: 25000.0})), false),
            Read::Level(min, mid, max) => (libm::exp10f(float_value(value, &Decibel::new(min, mid, max)) / 20.0), true),
            Read::Whole(min, max) => (int_value(value, &LinearInteger {min, max}) as f32, false),
            Read::Switch => (bool_value(value) as i32 as f32, false),
            Read::Plain => return
        };
        state.engine.set(index, value, smooth);
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let Some(&index) = state.fields.get(id as usize).filter(|&&index| index != NOBODY) else {return};
        let index = index as usize;
        match value {
            FieldValue::Int(value) => state.engine.set(index, value as f32, false),
            FieldValue::Float(value) => state.engine.set(index, value, false),
            FieldValue::Bool(value) => state.engine.set(index, value as i32 as f32, false),
            FieldValue::Ints(steps) => for (step, &value) in steps.iter().take(16).enumerate() {
                state.engine.set(index + step, value as f32 * 0.001, false);
            },
            _ => {}
        }
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            abi::EVENT_NOTE_ON => state.engine.note_on(event.id, event.pitch as f32 + event.cent * 0.01, event.velocity),
            abi::EVENT_NOTE_OFF => state.engine.note_off(event.id),
            abi::EVENT_CHOKE => state.engine.all_off(),
            _ => {}
        }
    }

    fn reset(state: &mut State) {state.engine.silence()}

    fn process_audio(state: &mut State, [left, right]: [&mut [f32]; 2], block: &Block) {
        let range = block.s0 as usize..(block.s1 as usize).min(left.len()).min(right.len());
        if range.is_empty() {return}
        state.engine.tempo(block.bpm);
        let playing = block.flags.playing();
        if playing && (block.flags.discontinuous() || !state.playing) {state.engine.follow(block.p0 / PULSES)}
        state.playing = playing;
        state.engine.render(&mut left[range.clone()], &mut right[range.clone()]);
        state.listen(&left[range.clone()], &right[range]);
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {
        state.blocks = state.blocks.wrapping_add(1);
        if state.blocks % SHOW_EVERY != 0 {return}
        state.engine.shown = abi::broadcast_active(state.levels);
        if !state.engine.shown {return}
        let target = abi::broadcast_ptr(state.levels) as *mut f32;
        if target.is_null() {return}
        // SAFETY: the engine gave as many floats there
        unsafe { core::slice::from_raw_parts_mut(target, SHOWN) }.copy_from_slice(state.engine.peaks());
    }
}

abi::export_instrument!(SixSines);
