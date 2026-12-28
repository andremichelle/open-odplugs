#![cfg_attr(target_family = "wasm", no_std)]

//! ro-mono-101 of Lemus as an odPlug: the SH-101's synth board (voice.rs) played by notes (keys.rs). The original's
//! arpeggio and sequencer need the ROM of the SH-101's CPU and are not part of this port.

pub mod circuit;
pub mod decimator;
pub mod envelope;
pub mod fast;
pub mod keys;
pub mod lfo;
pub mod osc;
pub mod vca;
pub mod vcf;
pub mod voice;

use abi::{float_value, int_value, Block, EventRecord, Instrument, ParamValue, EVENT_CHOKE, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use circuit::{LfoWave, PortamentoMode, PwmSource, SubMode, Trigger};
use keys::Keys;
use math::value_mapping::{Linear, LinearInteger};
use voice::{Controls, Performance, Voice};

const FIRST_KEY: u16 = 10; // of the parameters in schema.json, in their order
const PARAMETERS: usize = 32;
const LAMP: [u16; 1] = [1000];
const TUNE_MAPPING: Linear = Linear {min: -64.0, max: 64.0}; // cents, what the circuit makes of the knob's travel to 0.6
const SLIDER_MAPPING: Linear = Linear {min: 0.0, max: 10.0};
const BEND_MAPPING: Linear = Linear {min: -1.0, max: 1.0};
const PUSH_MAPPING: Linear = Linear {min: 0.0, max: 1.0};

pub struct State {
    voice: Voice,
    keys: Keys,
    controls: Controls,
    performance: Performance,
    fresh: bool, // the voice starts anew before its next sample, with the controls known by then
    silent: bool, // no note since then
    parameters: [u32; PARAMETERS],
    lamp: u32
}

impl State {
    /// samples the filter found no exact solution for
    pub fn failures(&self) -> u32 {self.voice.vcf.failures}
}

pub struct RoMono101;

impl Instrument for RoMono101 {
    type State = State;

    fn init(state: &mut State, sample_rate: f32) {
        state.voice = Voice::new(sample_rate as f64);
        state.keys = Keys::new(sample_rate as f64);
        state.controls = Controls::DEFAULT;
        state.performance = Performance {bend: 0.0, push: 0.0};
        state.fresh = true;
        state.silent = true;
        for index in 0..PARAMETERS {state.parameters[index] = abi::bind_parameter(&[FIRST_KEY + index as u16])}
        state.lamp = abi::bind_broadcast(&LAMP, 1);
        abi::set_latency(libm::round(state.voice.latency()) as u32);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = state.parameters.iter().position(|parameter| *parameter == id) else {return};
        let slider = || float_value(value, &SLIDER_MAPPING) as f64 / 10.0;
        let choice = |max: i32| int_value(value, &LinearInteger {min: 0, max}).clamp(0, max) as usize;
        let State {controls, performance, keys, ..} = state;
        match FIRST_KEY + index as u16 {
            10 => controls.tune = (float_value(value, &TUNE_MAPPING) as f64 + 64.0) / 128.0,
            11 => controls.lfo_rate = slider(),
            12 => controls.lfo_wave = [LfoWave::Triangle, LfoWave::Square, LfoWave::Random, LfoWave::Noise][choice(3)],
            13 => controls.vco_mod = slider(),
            14 => keys.switches.range = choice(3) as u32,
            15 => controls.pulse_width = slider(),
            16 => controls.pwm_source = [PwmSource::Lfo, PwmSource::Manual, PwmSource::Envelope][choice(2)],
            17 => controls.pulse_level = slider(),
            18 => controls.saw_level = slider(),
            19 => controls.sub_level = slider(),
            20 => controls.sub_mode = [SubMode::Octave, SubMode::TwoOctaves, SubMode::TwoOctavesPulse][choice(2)],
            21 => controls.noise_level = slider(),
            22 => controls.vcf_freq = slider(),
            23 => controls.vcf_res = slider(),
            24 => controls.vcf_env = slider(),
            25 => controls.vcf_mod = slider(),
            26 => controls.vcf_kybd = slider(),
            27 => controls.by_gate = choice(1) == 1,
            28 => {
                controls.trigger = [Trigger::GateTrig, Trigger::Gate, Trigger::Lfo][choice(2)];
                keys.switches.trigger = controls.trigger;
            }
            29 => controls.attack = slider(),
            30 => controls.decay = slider(),
            31 => controls.sustain = slider(),
            32 => controls.release = slider(),
            33 => controls.volume = slider(),
            34 => controls.portamento = slider(),
            35 => controls.portamento_mode = [PortamentoMode::Auto, PortamentoMode::Off, PortamentoMode::On][choice(2)],
            36 => keys.switches.transpose = choice(2) as u32,
            37 => controls.bend_vco = slider(),
            38 => controls.bend_vcf = slider(),
            39 => controls.lfo_mod_depth = slider(),
            40 => performance.bend = float_value(value, &BEND_MAPPING) as f64,
            _ => performance.push = float_value(value, &PUSH_MAPPING) as f64
        }
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        match event.kind {
            EVENT_NOTE_ON => {
                let reference = 12.0 * libm::log2(abi::base_frequency() as f64 / 440.0);
                state.keys.on(event.id, event.pitch as f64 + event.cent as f64 / 100.0 + reference)
            }
            EVENT_NOTE_OFF => state.keys.off(event.id),
            EVENT_CHOKE => state.keys.all_off(),
            _ => {}
        }
    }

    fn reset(state: &mut State) {
        state.keys.reset();
        state.fresh = true;
    }

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], _block: &Block) {
        let [left, right] = output;
        state.voice.set_controls(state.controls);
        state.voice.set_performance(state.performance);
        if state.fresh {
            state.voice.reset();
            state.voice.settle();
            state.fresh = false;
            state.silent = true;
        }
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            if let Some(lines) = state.keys.next() {
                if lines.gate && state.silent {
                    state.voice.jump(lines.kcv);
                    state.silent = false;
                }
                state.voice.set_lines(lines);
            }
            let value = state.voice.next();
            *left += value;
            *right += value;
        }
        let pointer = abi::broadcast_ptr(state.lamp);
        if pointer != 0 {unsafe {*(pointer as *mut f32) = if state.voice.clock() {1.0} else {0.0}}}
    }
}

abi::export_instrument!(RoMono101);
