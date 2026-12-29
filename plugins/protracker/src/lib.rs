#![cfg_attr(target_family = "wasm", no_std)]

pub mod module;
pub mod output;
pub mod paula;
pub mod player;
pub mod routine;
mod tables;

use abi::{bool_value, float_value, Block, EventRecord, FieldValue, Instrument, ParamValue};
use core::f32::consts::FRAC_PI_4;
use math::value_mapping::Linear;
use module::{Module, PATTERNS};
use output::Output;
use paula::SAMPLES;
use player::Player;

const PULSES: f64 = 960.0;
const CHANNEL: u16 = 10;
const SEPARATION: u16 = 14;
const FILTER: u16 = 15;
const DECLICK: u16 = 16;
const HEADER_FIELD: u16 = 20;
const PATTERNS_FIELD: u16 = 21;
const SAMPLES_FIELD: u16 = 22;
// what the editor shows: playing, position, row, speed, then period, volume and DMA of each channel, and the levels
const STATUS: u16 = 100;
const LEVELS: u16 = 101;
const STATUS_LENGTH: usize = 16;
const RAMP: u32 = 128;
const UNIPOLAR: Linear = Linear {min: 0.0, max: 1.0};
const BIPOLAR: Linear = Linear {min: -1.0, max: 1.0};

#[derive(Clone, Copy)]
struct Strip {pan: f32, volume: f32, mute: bool}

pub struct State {
    module: Module,
    player: Player,
    output: Output,
    sample_rate: f32,
    strips: [Strip; 4],
    separation: f32,
    declick: bool,
    playing: bool,
    tempo: f32,
    // the first mix starts without a ramp
    started: bool,
    mix_changed: bool,
    strip_ids: [[u32; 3]; 4],
    ids: [u32; 3],
    header_id: u32,
    pattern_ids: [u32; PATTERNS],
    sample_ids: [u32; SAMPLES],
    status: u32,
    levels: u32
}

impl State {
    // equal power, the separation narrows every pan towards the middle
    fn mix(&mut self) {
        let mut gains = [[0.0; 2]; 4];
        for (strip, gains) in self.strips.iter().zip(gains.iter_mut()) {
            let angle = (strip.pan * self.separation + 1.0) * FRAC_PI_4;
            let gain = if strip.mute {0.0} else {strip.volume};
            *gains = [libm::cosf(angle) * gain, libm::sinf(angle) * gain];
        }
        self.output.mix(gains, if self.started {RAMP} else {0});
        self.started = true;
        self.mix_changed = false;
    }

    fn show(&mut self, playing: bool) {
        let machine = &self.player.machine;
        let status = abi::broadcast_ptr(self.status) as *mut i32;
        if !status.is_null() {
            // SAFETY: the engine gave STATUS_LENGTH ints there
            let status = unsafe { core::slice::from_raw_parts_mut(status, STATUS_LENGTH) };
            status[..4].copy_from_slice(&[playing as i32, machine.position as i32, machine.row() as i32, machine.ticks_per_row() as i32]);
            for (channel, target) in machine.paula.channels.iter().zip(status[4..].chunks_exact_mut(3)) {
                target.copy_from_slice(&[channel.period as i32, channel.level() as i32, (playing && channel.on) as i32]);
            }
        }
        let levels = abi::broadcast_ptr(self.levels) as *mut f32;
        if !levels.is_null() {
            // SAFETY: the engine gave four floats there
            let levels = unsafe { core::slice::from_raw_parts_mut(levels, 4) };
            // the meters fall by 60 dB a second
            let fall = libm::powf(0.001, 128.0 / self.sample_rate);
            for (level, peak) in levels.iter_mut().zip(self.output.peaks.iter_mut()) {
                *level = if *level * fall < 0.0001 {*peak} else {peak.max(*level * fall)};
                *peak = 0.0;
            }
        }
    }
}

pub struct ProTracker;

impl Instrument for ProTracker {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.sample_rate = sample_rate;
        state.tempo = 120.0;
        state.output.init(sample_rate as f64);
        for (index, strip) in state.strips.iter_mut().enumerate() {
            *strip = Strip {pan: if index == 0 || index == 3 {-1.0} else {1.0}, volume: 1.0, mute: false};
            state.strip_ids[index] = core::array::from_fn(|field| abi::bind_parameter(&[CHANNEL + index as u16, field as u16 + 1]));
        }
        state.separation = 1.0;
        state.mix_changed = true;
        state.ids = [abi::bind_parameter(&[SEPARATION]), abi::bind_parameter(&[FILTER]), abi::bind_parameter(&[DECLICK])];
        state.status = abi::bind_broadcast_int_array(&[STATUS], STATUS_LENGTH as u32);
        state.levels = abi::bind_broadcast(&[LEVELS], 4);
        state.player.rescan();
        state.player.machine.start();
        state.header_id = abi::observe_field(&[HEADER_FIELD]);
        state.pattern_ids = core::array::from_fn(|index| abi::observe_field(&[PATTERNS_FIELD, index as u16]));
        state.sample_ids = core::array::from_fn(|index| abi::observe_field(&[SAMPLES_FIELD, index as u16]));
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        if id == state.ids[1] {return state.output.filter = bool_value(value)}
        if id == state.ids[2] {return state.declick = bool_value(value)}
        if id == state.ids[0] {
            state.separation = float_value(value, &UNIPOLAR)
        } else {
            for (ids, strip) in state.strip_ids.iter().zip(state.strips.iter_mut()) {
                if id == ids[0] {strip.pan = float_value(value, &BIPOLAR)}
                if id == ids[1] {strip.volume = float_value(value, &UNIPOLAR)}
                if id == ids[2] {strip.mute = bool_value(value)}
            }
        }
        state.mix_changed = true;
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let FieldValue::String(text) = value else {return};
        if id == state.header_id {
            if text.is_empty() || state.module.is_example() {state.player.restore(&mut state.module.samples)}
            state.module.set_header(text);
        } else if let Some(index) = state.pattern_ids.iter().position(|&other| other == id) {
            state.module.set_pattern(index, text);
        } else if let Some(index) = state.sample_ids.iter().position(|&other| other == id) {
            state.player.restore(&mut state.module.samples);
            state.module.set_sample(index, text);
        } else {
            return
        }
        state.player.rescan();
    }

    fn handle_event(_state: &mut State, _event: &EventRecord) {}

    fn reset(state: &mut State) {state.player.stop()}

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], block: &Block) {
        let [left, right] = output;
        let range = block.s0 as usize..(block.s1 as usize).min(left.len()).min(right.len());
        if state.module.settle() {
            state.player.restore(&mut []);
            state.player.rescan();
        }
        if state.mix_changed {state.mix()}
        let playing = block.flags.playing();
        let (song, samples) = state.module.parts();
        if playing {
            let sample_rate = state.sample_rate;
            // beats to frames of this part of the block
            let scale = PULSES * 60.0 * sample_rate as f64 / (PULSES * block.bpm as f64);
            let origin = block.anchor_frame as f64 - block.anchor / PULSES * scale - block.s0 as f64;
            state.player.play(song, samples, &mut state.output, state.declick, block.p0 / PULSES, block.bpm, sample_rate,
                |beat| origin + beat * scale, &mut left[range.clone()], &mut right[range]);
        } else {
            state.player.stop();
        }
        state.playing = playing;
        state.tempo = block.bpm;
    }

    fn finish(state: &mut State, _output: [&mut [f32]; 2]) {
        state.player.prepare(state.module.song(), &state.module.samples, state.tempo);
        state.show(state.playing);
    }
}

#[cfg(target_family = "wasm")]
abi::export_instrument!(ProTracker);
