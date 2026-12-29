#![cfg_attr(target_family = "wasm", no_std)]
//! OB-Xf by the Surge Synth Team after Vadim Filatov's OB-Xd. Four voices are computed at once.

pub mod decimator;
pub mod engine;
pub mod envelope;
pub mod functions;
pub mod group;
pub mod lfo;
pub mod oscillator;
pub mod params;
pub mod simd;
pub mod tables;
pub mod voices;

use abi::{bool_value, float_value, int_value, Block, EventRecord, Instrument, ParamValue};
use engine::Engine;
use math::value_mapping::{Decibel, Exponential, Linear, LinearInteger};
use params::{Mapping, COUNT, FIRST_KEY, MAPPINGS};
use voices::VOICES;

const PULSES: f64 = 960.0;
/// What the editor shows: how loud each voice is.
const LEVELS: u16 = 200;
const SHOW_EVERY: u32 = 4;

pub struct State {
    ids: [u32; COUNT],
    levels: u32,
    blocks: u32,
    playing: bool,
    engine: Engine
}

pub struct Obxf;

impl Instrument for Obxf {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.ids = core::array::from_fn(|index| abi::bind_parameter(&[FIRST_KEY + index as u16]));
        state.levels = abi::bind_broadcast(&[LEVELS], VOICES as u32);
        state.engine.init(sample_rate);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.ids.iter().position(|&other| other == id) else {return};
        state.engine.set(index, match MAPPINGS[index] {
            Mapping::Linear(min, max) => float_value(value, &Linear {min, max}),
            Mapping::Exponential(min, max) => float_value(value, &Exponential {min, max}),
            Mapping::Level(min, mid, max) => libm::exp10f(float_value(value, &Decibel::new(min, mid, max)) / 20.0),
            Mapping::Whole(min, max) => int_value(value, &LinearInteger {min, max}) as f32,
            Mapping::Switch => bool_value(value) as i32 as f32
        });
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            abi::EVENT_NOTE_ON => state.engine.note_on(event.id, event.pitch as usize, event.cent, event.velocity),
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
        state.engine.render(&mut left[range.clone()], &mut right[range]);
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {
        state.blocks = state.blocks.wrapping_add(1);
        if state.blocks % SHOW_EVERY != 0 || !abi::broadcast_active(state.levels) {return}
        let target = abi::broadcast_ptr(state.levels) as *mut f32;
        if target.is_null() {return}
        // SAFETY: the engine gave as many floats there
        state.engine.levels(unsafe { core::slice::from_raw_parts_mut(target, VOICES) });
    }
}

abi::export_instrument!(Obxf);
