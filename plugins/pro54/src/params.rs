//! The parameters in the order of their field keys in schema.json, which start at FIRST_KEY.

pub const FIRST_KEY: u16 = 10;
pub const COUNT: usize = 73;
/// The audio input, behind the parameters.
pub const EXTERNAL_KEY: u16 = FIRST_KEY + COUNT as u16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mapping {
    Linear(f32, f32),
    /// Exponential between its ends. The engine gets where the knob stands, from 0 to 1.
    Unit(f32, f32),
    Whole(i32, i32),
    Switch
}

use Mapping::*;

pub const POLY_MOD_FILTER_ENV: usize = 0;
pub const POLY_MOD_OSC_B: usize = 1;
pub const POLY_MOD_FREQ_A: usize = 2;
pub const POLY_MOD_PW_A: usize = 3;
pub const POLY_MOD_FILTER: usize = 4;
pub const OSC_A_FREQ: usize = 5;
pub const OSC_A_SAW: usize = 6;
pub const OSC_A_PULSE: usize = 7;
pub const OSC_A_PW: usize = 8;
pub const OSC_A_SYNC: usize = 9;
pub const MIXER_OSC_A: usize = 10;
pub const MIXER_OSC_B: usize = 11;
pub const MIXER_NOISE: usize = 12;
pub const MIXER_EXTERNAL: usize = 13;
pub const FILTER_CUTOFF: usize = 14;
pub const FILTER_RESONANCE: usize = 15;
pub const FILTER_ENV_AMOUNT: usize = 16;
pub const FILTER_KEYBOARD: usize = 17;
pub const FILTER_ATTACK: usize = 18;
pub const FILTER_DECAY: usize = 19;
pub const FILTER_SUSTAIN: usize = 20;
pub const FILTER_RELEASE: usize = 21;
pub const DELAY_TIME: usize = 22;
pub const DELAY_SPREAD: usize = 23;
pub const DELAY_DEPTH: usize = 24;
pub const DELAY_RATE: usize = 25;
pub const DELAY_FEEDBACK: usize = 26;
pub const DELAY_LOW_CUT: usize = 27;
pub const DELAY_HIGH_CUT: usize = 28;
pub const DELAY_INVERT: usize = 29;
pub const DELAY_ON: usize = 30;
pub const DELAY_WET: usize = 31;
pub const DELAY_SYNC: usize = 32;
pub const DELAY_TEMPO_SYNC: usize = 33;
pub const LFO_TEMPO_SYNC: usize = 34;
pub const LFO_FREQUENCY: usize = 35;
pub const LFO_SAW: usize = 36;
pub const LFO_TRI: usize = 37;
pub const LFO_PULSE: usize = 38;
pub const OSC_B_FREQ: usize = 39;
pub const OSC_B_FINE: usize = 40;
pub const OSC_B_SAW: usize = 41;
pub const OSC_B_TRI: usize = 42;
pub const OSC_B_PULSE: usize = 43;
pub const OSC_B_PW: usize = 44;
pub const OSC_B_LOW_FREQ: usize = 45;
pub const OSC_B_KEYBOARD: usize = 46;
pub const WHEEL_MOD_NOISE: usize = 47;
pub const WHEEL_MOD_FREQ_A: usize = 48;
pub const WHEEL_MOD_FREQ_B: usize = 49;
pub const WHEEL_MOD_PW_A: usize = 50;
pub const WHEEL_MOD_PW_B: usize = 51;
pub const WHEEL_MOD_FILTER: usize = 52;
pub const GLIDE: usize = 53;
pub const UNISON: usize = 54;
pub const AMP_ATTACK: usize = 55;
pub const AMP_DECAY: usize = 56;
pub const AMP_SUSTAIN: usize = 57;
pub const AMP_RELEASE: usize = 58;
pub const RELEASE: usize = 59;
pub const VELOCITY: usize = 60;
pub const REPEAT: usize = 61;
pub const HOLD: usize = 62;
pub const FILTER_HPF: usize = 63;
pub const FILTER_ENV_INVERT: usize = 64;
pub const ANALOG: usize = 65;
pub const TUNE: usize = 66;
pub const VOLUME: usize = 67;
pub const WHEEL: usize = 68;
pub const BEND: usize = 69;
pub const FILTER_VERSION: usize = 70;
pub const VOICES: usize = 71;
pub const A440: usize = 72;

pub const MAPPINGS: [Mapping; COUNT] = [
    Linear(0.0, 1.0), Linear(0.0, 1.0), Switch, Switch, Switch, Whole(-24, 24),
    Switch, Switch, Linear(0.0, 1.0), Switch, Linear(0.0, 1.0), Linear(0.0, 1.0),
    Linear(0.0, 1.0), Linear(0.0, 1.0), Unit(6.489136, 6644.875), Linear(0.0, 1.0), Linear(0.0, 1.0), Linear(0.0, 1.0),
    Unit(0.5623413, 19275.25), Unit(0.7079458, 12589.25), Linear(0.0, 1.0), Unit(0.3162278, 13645.83), Unit(1.0, 1000.0), Linear(0.0, 1.0),
    Linear(0.0, 1.0), Unit(0.2554937, 25.95654), Linear(0.0, 1.0), Unit(8.175799, 8372.018), Unit(82.40689, 8372.018), Switch,
    Switch, Linear(0.0, 1.0), Switch, Switch, Switch, Unit(0.03864323, 32.70319),
    Switch, Switch, Switch, Linear(-24.0, 24.0), Linear(1.5, 95.0), Switch,
    Switch, Switch, Linear(0.0, 1.0), Switch, Switch, Linear(0.0, 1.0),
    Switch, Switch, Switch, Switch, Switch, Linear(0.0, 1.0),
    Switch, Unit(0.5623413, 19275.25), Unit(0.7079458, 12589.25), Linear(0.0, 1.0), Unit(0.3162278, 12589.25), Switch,
    Switch, Switch, Switch, Switch, Switch, Linear(0.0, 1.0),
    Linear(-70.0, 70.0), Linear(0.0, 1.0), Linear(0.0, 1.0), Linear(-2.0, 2.0), Whole(0, 2), Whole(1, 32),
    Switch
];
