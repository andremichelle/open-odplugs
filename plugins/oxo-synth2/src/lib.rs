#![cfg_attr(target_family = "wasm", no_std)]
//! Oxo Synth2 by Francois Chabloz, a recreation of Synth1 by Daichi Laboratory.

pub mod effects;
pub mod engine;
pub mod envelope;
pub mod filter;
pub mod lfo;
pub mod params;
pub mod tables;
pub mod voice;
pub mod wave;

use abi::{bool_value, float_value, int_value, Block, EventRecord, FieldValue, Instrument, ParamValue};
use engine::Engine;
use math::value_mapping::{Linear, LinearInteger};
use params::{CHORUS_TYPE, CTRL_ASSIGN1, CTRL_ASSIGN2, CTRL_SRC1, CTRL_SRC2, FIRST_KEY, RANGES, VOLUME};

/// Behind the parameters of the original: the wheels, which reach no plugin as notes do.
const WHEEL: usize = 100;
const BEND: usize = 101;
const BOUND: usize = 102;

#[repr(C)]
pub struct State {
    ids: [Option<u32>; BOUND],
    targets: [u32; 2],
    engine: Engine,
    tail: [f64; 0]
}

pub struct OxoSynth2;

impl Instrument for OxoSynth2 {
    type State = State;

    fn state_size(sample_rate: f32) -> u32 {(size_of::<State>() + Engine::memory(sample_rate as f64)) as u32}

    fn init(state: &mut State, sample_rate: f32) {
        // the wheels are parameters of their own, their destinations are plain fields
        let bound = |index: usize| !matches!(index, CTRL_SRC1 | CTRL_SRC2 | CTRL_ASSIGN1 | CTRL_ASSIGN2);
        state.ids = core::array::from_fn(|index| bound(index).then(|| abi::bind_parameter(&[FIRST_KEY + index as u16])));
        state.targets = [CTRL_ASSIGN1, CTRL_ASSIGN2].map(|index| abi::observe_field(&[FIRST_KEY + index as u16]));
        // SAFETY: `state_size` adds the memory behind the state
        unsafe { state.engine.init(sample_rate as f64, state.tail.as_mut_ptr() as *mut u8) }
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.ids.iter().position(|&other| other == Some(id)) else {return};
        let engine = &mut state.engine;
        match index {
            VOLUME => engine.set_volume(int_value(value, &LinearInteger {min: 0, max: 127})),
            WHEEL => engine.set_wheel(int_value(value, &LinearInteger {min: 0, max: 127})),
            BEND => engine.set_bend(float_value(value, &Linear {min: -1.0, max: 1.0}) as f64),
            // the original counts 1, 2, 3 and 4, where 3 is 2
            CHORUS_TYPE => engine.set(index, [1, 2, 4][int_value(value, &LinearInteger {min: 0, max: 2}) as usize]),
            _ => engine.set(index, match RANGES[index] {
                (0, 1) => bool_value(value) as i32,
                (min, max) => int_value(value, &LinearInteger {min, max})
            })
        }
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let FieldValue::Int(value) = value else {return};
        for (index, target) in [CTRL_ASSIGN1, CTRL_ASSIGN2].into_iter().zip(state.targets) {
            if target == id {state.engine.set(index, value)}
        }
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        let engine = &mut state.engine;
        match event.kind {
            abi::EVENT_NOTE_ON => {
                engine.set_reference(12.0 * libm::log2(abi::base_frequency() as f64 / 440.0));
                engine.note_on(event.id, event.pitch as usize, event.cent as f64, event.velocity as f64);
            }
            abi::EVENT_NOTE_OFF => engine.note_off(event.id),
            abi::EVENT_CHOKE => engine.choke(),
            _ => {}
        }
    }

    fn reset(state: &mut State) {state.engine.silence()}

    fn process_audio(state: &mut State, [left, right]: [&mut [f32]; 2], block: &Block) {
        let frames = (block.s1 as usize).min(left.len()).min(right.len());
        if frames == 0 {return}
        state.engine.set_tempo(block.bpm as f64);
        state.engine.render(&mut left[..frames], &mut right[..frames]);
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {state.engine.end_block()}
}

abi::export_instrument!(OxoSynth2);
