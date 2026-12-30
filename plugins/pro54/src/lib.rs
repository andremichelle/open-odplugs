#![cfg_attr(target_family = "wasm", no_std)]
//! Pro-54 by Cmajor Software, a port of the Pro-53 by Native Instruments. Four voices are computed at once.

pub mod curves;
pub mod delay;
pub mod engine;
pub mod group;
pub mod params;
pub mod queue;
pub mod simd;

use abi::{bool_value, float_value, int_value, unit_value, Block, EventRecord, Instrument, ParamValue};
use engine::Engine;
use math::value_mapping::{Exponential, Linear, LinearInteger};
use params::{Mapping, COUNT, EXTERNAL_KEY, FIRST_KEY, MAPPINGS};

const PULSES: f64 = 960.0;

#[repr(C)]
pub struct State {
    ids: [u32; COUNT],
    external: u32,
    playing: bool,
    engine: Engine,
    tail: [f32; 0]
}

pub struct Pro54;

impl Instrument for Pro54 {
    type State = State;

    fn state_size(sample_rate: f32) -> u32 {(size_of::<State>() + Engine::memory(sample_rate)) as u32}

    fn init(state: &mut State, sample_rate: f32) {
        state.ids = core::array::from_fn(|index| abi::bind_parameter(&[FIRST_KEY + index as u16]));
        state.external = abi::bind_sidechain(&[EXTERNAL_KEY]);
        // SAFETY: `state_size` adds the memory behind the state
        unsafe { state.engine.init(sample_rate, state.tail.as_mut_ptr()) }
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.ids.iter().position(|&other| other == id) else {return};
        state.engine.set(index, match MAPPINGS[index] {
            Mapping::Linear(min, max) => float_value(value, &Linear {min, max}),
            Mapping::Unit(min, max) => unit_value(value, &Exponential {min, max}),
            Mapping::Whole(min, max) => int_value(value, &LinearInteger {min, max}) as f32,
            Mapping::Switch => bool_value(value) as i32 as f32
        });
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            abi::EVENT_NOTE_ON => {
                state.engine.set_reference(12.0 * libm::log2f(abi::base_frequency() / 440.0));
                state.engine.note_on(event.id, event.pitch as i32, event.cent, event.velocity);
            }
            abi::EVENT_NOTE_OFF => state.engine.note_off(event.id),
            abi::EVENT_CHOKE => state.engine.silence(),
            _ => {}
        }
    }

    fn reset(state: &mut State) {state.engine.silence()}

    fn process_audio(state: &mut State, [left, right]: [&mut [f32]; 2], block: &Block) {
        let frames = left.len().min(right.len());
        if frames == 0 {return}
        state.engine.set_tempo(block.bpm);
        let playing = block.flags.playing();
        if playing {state.engine.follow(block.p0 / PULSES, block.flags.discontinuous() || !state.playing, frames)}
        state.playing = playing;
        let start = abi::chunk_start();
        let external = abi::resolve_input(state.external);
        let external = external.as_ref().map(|input| input.channels().map(|side| side.get(start..start + frames).unwrap_or(&[])));
        state.engine.render(&mut left[..frames], &mut right[..frames], external);
    }
}

abi::export_instrument!(Pro54);
