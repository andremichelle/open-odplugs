#![cfg_attr(target_family = "wasm", no_std)]
//! Odin 2 by TheWaveWarden. Four voices are computed at once.

pub mod arpeggiator;
pub mod effects;
pub mod engine;
pub mod envelope;
pub mod filter;
pub mod functions;
pub mod group;
pub mod matrix;
pub mod oscillator;
pub mod params;
pub mod simd;
pub mod tables;
pub mod waves;

use abi::{bool_value, float_value, int_value, Block, EventRecord, FieldValue, Instrument, ParamValue};
use engine::{Engine, SHOWN};
use math::value_mapping::{Linear, LinearInteger, Power};
use params::{Read, ENTRIES};

const DISPLAY: u16 = 200;
const SHOW_EVERY: u32 = 4;
/// Ids are given one after the other, more than one for a few.
const IDS: usize = ENTRIES.len() + 128;
const NOBODY: u16 = u16::MAX;

pub struct State {
    /// The entry an id stands for. Parameters and fields are counted apart, both have an id 1.
    parameters: [u16; IDS],
    fields: [u16; IDS],
    display: u32,
    blocks: u32,
    engine: Engine
}

pub struct Odin2;

fn entry(ids: &[u16; IDS], id: u32) -> Option<(Read, usize)> {
    let index = *ids.get(id as usize)?;
    ENTRIES.get(index as usize).map(|&(_, _, read, at)| (read, at))
}

impl Instrument for Odin2 {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        (state.parameters, state.fields) = ([NOBODY; IDS], [NOBODY; IDS]);
        state.engine.init(sample_rate);
        for (index, &(group, field, read, _)) in ENTRIES.iter().enumerate() {
            let path = [group, field];
            let (ids, id) = if matches!(read, Read::Plain | Read::Array(_)) {
                (&mut state.fields, abi::observe_field(&path))
            } else {
                (&mut state.parameters, abi::bind_parameter(&path))
            };
            if let Some(slot) = ids.get_mut(id as usize) {*slot = index as u16}
        }
        state.display = abi::bind_broadcast(&[DISPLAY], SHOWN as u32);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some((read, at)) = entry(&state.parameters, id) else {return};
        let value = match read {
            Read::Linear(min, max) => float_value(value, &Linear {min, max}),
            Read::Power(exp, min, max) => float_value(value, &Power {exp, min, max}),
            Read::Whole(min, max) => int_value(value, &LinearInteger {min, max}) as f32,
            Read::Switch => bool_value(value) as i32 as f32,
            Read::Plain | Read::Array(_) => return
        };
        state.engine.set(at, value);
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let Some((read, at)) = entry(&state.fields, id) else {return};
        match (read, value) {
            (Read::Plain, FieldValue::Int(value)) => state.engine.set(at, value as f32),
            (Read::Array(length), FieldValue::Ints(values)) => for (index, &value) in values.iter().take(length).enumerate() {
                state.engine.set(at + index, value as f32);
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
        state.engine.render(&mut left[range.clone()], &mut right[range]);
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {
        state.blocks = state.blocks.wrapping_add(1);
        if state.blocks % SHOW_EVERY != 0 || !abi::broadcast_active(state.display) {return}
        let target = abi::broadcast_ptr(state.display) as *mut f32;
        if target.is_null() {return}
        // SAFETY: the engine gave as many floats there
        unsafe { core::slice::from_raw_parts_mut(target, SHOWN) }.copy_from_slice(state.engine.display());
    }
}

abi::export_instrument!(Odin2);
