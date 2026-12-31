#![cfg_attr(target_family = "wasm", no_std)]
//! Synthkit: a small modular synth. The patch, its modules, cables and macro links are boxes, observed as tables.
pub mod engine;
pub mod patch;
pub mod simd;
pub mod spec;
pub mod voice;

use abi::{Block, EventRecord, Instrument, ParamValue, Table, TableColumn};
use engine::{Engine, MACROS, POLYPHONY, WAVE};
use patch::{CABLE_COLUMNS, LINK_COLUMNS, MODULES, MODULE_COLUMNS, OUTPUTS};

const PULSES: f64 = 960.0;
/// What the editor shows: every module's four outputs, and a picture of the first one.
const VALUES: u16 = 200;
const WAVES: u16 = 201;

pub struct State {
    ids: [u32; 4],
    tables: [Table; 3],
    macros: [u32; MACROS],
    values: u32,
    waves: u32,
    playing: bool,
    engine: Engine
}

pub struct Synthkit;

impl Instrument for Synthkit {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.engine.init(sample_rate);
        state.tables = [Table::empty(); 3];
        state.playing = false;
        state.ids = [
            abi::observe_table(&[10], &MODULE_COLUMNS), abi::observe_table(&[11], &CABLE_COLUMNS), abi::observe_table(&[12], &LINK_COLUMNS),
            abi::observe_table(&[13], &[TableColumn::value(3)])
        ];
        for (index, id) in state.macros.iter_mut().enumerate() {*id = abi::bind_parameter(&[20 + index as u16])}
        state.values = abi::bind_broadcast(&[VALUES], (MODULES * OUTPUTS) as u32);
        state.waves = abi::bind_broadcast(&[WAVES], (MODULES * WAVE) as u32);
    }

    fn table_changed(state: &mut State, id: u32, table: Table) {
        match state.ids.iter().position(|&own| own == id) {
            Some(3) => if table.rows() > 0 {state.engine.limit = table.int(0, 0).clamp(1, POLYPHONY as i32) as usize},
            Some(at) => {
                state.tables[at] = table;
                let [modules, cables, links] = &state.tables;
                state.engine.rewire(modules, cables, links);
            }
            None => {}
        }
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        if let Some(index) = state.macros.iter().position(|&own| own == id) {
            state.engine.set_macro(index, abi::float_value(value, &math::value_mapping::Linear::unipolar()));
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
        let playing = block.flags.playing();
        if playing && (block.flags.discontinuous() || !state.playing) {state.engine.locate(block.p0 / PULSES)}
        state.playing = playing;
        state.engine.render(&mut left[range.clone()], &mut right[range], block.bpm, block.p0);
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {
        state.engine.shown = abi::broadcast_active(state.values) && abi::broadcast_active(state.waves);
        if !state.engine.shown {return}
        let (values, waves) = (abi::broadcast_ptr(state.values) as *mut f32, abi::broadcast_ptr(state.waves) as *mut f32);
        if values.is_null() || waves.is_null() {return}
        // SAFETY: the engine gave as many floats there
        let (values, waves) = unsafe {(
            core::slice::from_raw_parts_mut(values, MODULES * OUTPUTS), core::slice::from_raw_parts_mut(waves, MODULES * WAVE)
        )};
        state.engine.show(values, waves);
    }
}

abi::export_instrument!(Synthkit);
