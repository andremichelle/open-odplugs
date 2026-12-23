#![cfg_attr(target_family = "wasm", no_std)]

#[cfg(target_family = "wasm")]
use core::panic::PanicInfo;
use abi::{float_value, AudioEffect, Block, ParamValue, Ports};
use math::value_mapping::{Exponential, Linear};
use math::TAU;

#[cfg(target_family = "wasm")]
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    abi::panic_to_host(info)
}

// the field keys in schema.json and their mappings from the knob's 0..1
const RATE_FIELD: [u16; 1] = [10];
const DEPTH_FIELD: [u16; 1] = [11];
const RATE_MAPPING: Exponential = Exponential {min: 0.1, max: 20.0};
const DEPTH_MAPPING: Linear = Linear {min: 0.0, max: 1.0};

pub struct State {
    sample_rate: f32,
    phase: f32,
    rate: f32,
    depth: f32,
    rate_id: u32,
    depth_id: u32
}

pub struct Tremolo;

impl AudioEffect for Tremolo {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.sample_rate = sample_rate;
        state.phase = 0.0;
        state.rate = 4.0;
        state.depth = 0.5;
        state.rate_id = abi::bind_parameter(&RATE_FIELD);
        state.depth_id = abi::bind_parameter(&DEPTH_FIELD);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        if id == state.rate_id {
            state.rate = float_value(value, &RATE_MAPPING)
        } else if id == state.depth_id {
            state.depth = float_value(value, &DEPTH_MAPPING)
        }
    }

    fn reset(state: &mut State) {
        state.phase = 0.0;
    }

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], block: &Block) {
        let Some(input) = abi::resolve_input(abi::MAIN_INPUT) else {return};
        let [in_left, in_right] = input.channels();
        let [out_left, out_right] = output;
        let increment = state.rate / state.sample_rate;
        for index in block.s0 as usize..block.s1 as usize {
            // the level swings from 1 down to 1 - depth and back, once per cycle
            let gain = 1.0 - state.depth * 0.5 * (1.0 - libm::cosf(state.phase * TAU));
            out_left[index] = in_left[index] * gain;
            out_right[index] = in_right[index] * gain;
            state.phase += increment;
            if state.phase >= 1.0 {state.phase -= 1.0}
        }
    }
}

#[no_mangle]
pub extern "C" fn kind() -> u32 {
    abi::DEVICE_KIND_AUDIO_EFFECT
}

#[no_mangle]
pub extern "C" fn state_size(_sample_rate: f32) -> u32 {
    core::mem::size_of::<State>() as u32
}

#[no_mangle]
pub extern "C" fn process(desc_ptr: u32) {
    let ports = unsafe { Ports::<State>::from_descriptor(desc_ptr) };
    abi::render_effect::<Tremolo>(ports);
}

#[no_mangle]
pub extern "C" fn init(state_ptr: u32, sample_rate: f32) {
    unsafe { abi::with_state(state_ptr, |state| <Tremolo as AudioEffect>::init(state, sample_rate)) }
}

#[no_mangle]
pub extern "C" fn parameter_changed(state_ptr: u32, id: u32, kind: u32, value: f32, modulation: f32) {
    unsafe { abi::with_state(state_ptr, |state| <Tremolo as AudioEffect>::parameter_changed(state, id, ParamValue::from_wire(kind, value, modulation))) }
}

#[no_mangle]
pub extern "C" fn reset(state_ptr: u32) {
    unsafe { abi::with_state(state_ptr, <Tremolo as AudioEffect>::reset) }
}
