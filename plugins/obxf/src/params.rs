//! The parameters in the order of their field keys in schema.json, which start at FIRST_KEY.

pub const FIRST_KEY: u16 = 10;
pub const COUNT: usize = 108;
pub type Values = [f32; COUNT];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mapping {
    Linear(f32, f32),
    Exponential(f32, f32),
    /// Decibels, `min`, `mid` and `max`. The value is the gain.
    Level(f32, f32, f32),
    Whole(i32, i32),
    Switch
}

use Mapping::*;

pub const VOLUME: usize = 0;
pub const TRANSPOSE: usize = 1;
pub const TUNE: usize = 2;
pub const POLYPHONY: usize = 3;
pub const HQ_MODE: usize = 4;
pub const UNISON_VOICES: usize = 5;
pub const PORTAMENTO: usize = 6;
pub const UNISON: usize = 7;
pub const UNISON_DETUNE: usize = 8;
pub const ENV_LEGATO_MODE: usize = 9;
pub const NOTE_PRIORITY: usize = 10;
pub const VOICE_REASSIGN: usize = 11;
pub const OSC1_PITCH: usize = 12;
pub const OSC2_DETUNE: usize = 13;
pub const OSC2_PITCH: usize = 14;
pub const OSC2_KEYTRACK: usize = 15;
pub const OSC1_SAW: usize = 16;
pub const OSC1_PULSE: usize = 17;
pub const OSC2_SAW: usize = 18;
pub const OSC2_PULSE: usize = 19;
pub const OSC_PW: usize = 20;
pub const OSC2_PW_OFFSET: usize = 21;
pub const ENV_TO_PITCH: usize = 22;
pub const ENV_TO_PITCH_BOTH: usize = 23;
pub const ENV_TO_PITCH_INVERT: usize = 24;
pub const ENV_TO_PW: usize = 25;
pub const ENV_TO_PW_BOTH: usize = 26;
pub const ENV_TO_PW_INVERT: usize = 27;
pub const CROSSMOD: usize = 28;
pub const OSC_SYNC: usize = 29;
pub const OSC_BRIGHTNESS: usize = 30;
pub const OSC1_VOLUME: usize = 31;
pub const OSC2_VOLUME: usize = 32;
pub const RING_MOD_VOLUME: usize = 33;
pub const NOISE_VOLUME: usize = 34;
pub const NOISE_COLOR: usize = 35;
pub const BEND_UP: usize = 36;
pub const BEND_DOWN: usize = 37;
pub const BEND_OSC2_ONLY: usize = 38;
pub const VIBRATO_WAVE: usize = 39;
pub const VIBRATO_RATE: usize = 40;
pub const CUTOFF: usize = 41;
pub const RESONANCE: usize = 42;
pub const FILTER_ENV_AMOUNT: usize = 43;
pub const FILTER_KEYTRACK: usize = 44;
pub const FILTER_MODE: usize = 45;
pub const FILTER_BP_BLEND: usize = 46;
pub const FILTER_PUSH: usize = 47;
pub const FILTER4_POLE: usize = 48;
pub const FILTER_XPANDER: usize = 49;
pub const FILTER_XPANDER_MODE: usize = 50;
pub const LFO1_SYNC: usize = 51;
pub const LFO1_RATE: usize = 52;
pub const LFO1_DIVISION: usize = 53;
pub const LFO1_AMOUNT1: usize = 54;
pub const LFO1_AMOUNT2: usize = 55;
pub const LFO1_WAVE1: usize = 56;
pub const LFO1_WAVE2: usize = 57;
pub const LFO1_WAVE3: usize = 58;
pub const LFO1_PW: usize = 59;
pub const LFO1_OSC1_PITCH: usize = 60;
pub const LFO1_OSC2_PITCH: usize = 61;
pub const LFO1_CUTOFF: usize = 62;
pub const LFO1_OSC1_PW: usize = 63;
pub const LFO1_OSC2_PW: usize = 64;
pub const LFO1_VOLUME: usize = 65;
pub const LFO2_SYNC: usize = 66;
pub const LFO2_RATE: usize = 67;
pub const LFO2_DIVISION: usize = 68;
pub const LFO2_AMOUNT1: usize = 69;
pub const LFO2_AMOUNT2: usize = 70;
pub const LFO2_WAVE1: usize = 71;
pub const LFO2_WAVE2: usize = 72;
pub const LFO2_WAVE3: usize = 73;
pub const LFO2_PW: usize = 74;
pub const LFO2_OSC1_PITCH: usize = 75;
pub const LFO2_OSC2_PITCH: usize = 76;
pub const LFO2_CUTOFF: usize = 77;
pub const LFO2_OSC1_PW: usize = 78;
pub const LFO2_OSC2_PW: usize = 79;
pub const LFO2_VOLUME: usize = 80;
pub const FILTER_ATTACK: usize = 81;
pub const FILTER_DECAY: usize = 82;
pub const FILTER_SUSTAIN: usize = 83;
pub const FILTER_RELEASE: usize = 84;
pub const FILTER_ATTACK_CURVE: usize = 85;
pub const FILTER_VELOCITY: usize = 86;
pub const FILTER_ENV_INVERT: usize = 87;
pub const AMP_ATTACK: usize = 88;
pub const AMP_DECAY: usize = 89;
pub const AMP_SUSTAIN: usize = 90;
pub const AMP_RELEASE: usize = 91;
pub const AMP_ATTACK_CURVE: usize = 92;
pub const AMP_VELOCITY: usize = 93;
pub const PORTAMENTO_SLOP: usize = 94;
pub const FILTER_SLOP: usize = 95;
pub const ENVELOPE_SLOP: usize = 96;
pub const LEVEL_SLOP: usize = 97;
pub const PAN1: usize = 98;
pub const PAN2: usize = 99;
pub const PAN3: usize = 100;
pub const PAN4: usize = 101;
pub const PAN5: usize = 102;
pub const PAN6: usize = 103;
pub const PAN7: usize = 104;
pub const PAN8: usize = 105;
pub const BEND: usize = 106;
pub const WHEEL: usize = 107;

pub const MAPPINGS: [Mapping; COUNT] = [
    Level(-72.0, -6.0, 6.0206),
    Whole(-24, 24),
    Linear(-100.0, 100.0),
    Whole(1, 32),
    Switch,
    Whole(1, 32),
    Linear(0.0, 1.0),
    Switch,
    Linear(0.0, 1.0),
    Whole(0, 3),
    Whole(0, 2),
    Switch,
    Linear(-24.0, 24.0),
    Exponential(0.1, 60.0),
    Linear(-24.0, 24.0),
    Switch,
    Switch,
    Switch,
    Switch,
    Switch,
    Linear(0.5, 0.975),
    Linear(0.0, 0.475),
    Linear(0.0, 36.0),
    Switch,
    Switch,
    Linear(0.0, 1.0),
    Switch,
    Switch,
    Linear(0.0, 1.0),
    Switch,
    Linear(0.0, 1.0),
    Level(-72.0, -6.0206, 0.0),
    Level(-72.0, -6.0206, 0.0),
    Level(-72.0, -6.0206, 0.0),
    Level(-72.0, -6.0206, 0.0),
    Whole(0, 2),
    Whole(0, 48),
    Whole(0, 48),
    Switch,
    Whole(0, 1),
    Linear(2.0, 12.0),
    Exponential(32.7032, 33488.07),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Switch,
    Switch,
    Switch,
    Switch,
    Whole(0, 14),
    Switch,
    Exponential(0.01, 250.0),
    Whole(0, 20),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(0.5, 0.95),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Switch,
    Exponential(0.01, 250.0),
    Whole(0, 20),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(0.5, 0.95),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Whole(0, 2),
    Exponential(1.0, 60000.0),
    Exponential(1.0, 60000.0),
    Linear(0.0, 1.0),
    Exponential(1.0, 60000.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Switch,
    Exponential(4.0, 60000.0),
    Exponential(4.0, 60000.0),
    Linear(0.0, 1.0),
    Exponential(8.0, 60000.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(0.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(-1.0, 1.0),
    Linear(0.0, 1.0)
];
