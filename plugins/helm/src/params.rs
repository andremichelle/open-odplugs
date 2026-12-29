//! The controls, in the order of their names as in the original. A route names its target by this order.
use Kind::*;

/// How a parameter turns into the value the routes add to.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {Choice, Switch, Count, Time, Rate, Level, Cutoff, Glide, Half, Cents, Milli, Plain, Tempo}

#[derive(Clone, Copy)]
pub struct Range {pub kind: Kind, pub min: f32, pub max: f32}

pub const AMP_ATTACK: usize = 0;
pub const AMP_DECAY: usize = 1;
pub const AMP_RELEASE: usize = 2;
pub const AMP_SUSTAIN: usize = 3;
pub const ARP_FREQUENCY: usize = 4;
pub const ARP_GATE: usize = 5;
pub const ARP_OCTAVES: usize = 6;
pub const ARP_ON: usize = 7;
pub const ARP_PATTERN: usize = 8;
pub const ARP_SYNC: usize = 9;
pub const ARP_TEMPO: usize = 10;
pub const BEATS_PER_MINUTE: usize = 11;
pub const CROSS_MODULATION: usize = 12;
pub const CUTOFF: usize = 13;
pub const DELAY_DRY_WET: usize = 14;
pub const DELAY_FEEDBACK: usize = 15;
pub const DELAY_FREQUENCY: usize = 16;
pub const DELAY_ON: usize = 17;
pub const DELAY_SYNC: usize = 18;
pub const DELAY_TEMPO: usize = 19;
pub const DISTORTION_DRIVE: usize = 20;
pub const DISTORTION_MIX: usize = 21;
pub const DISTORTION_ON: usize = 22;
pub const DISTORTION_TYPE: usize = 23;
pub const FIL_ATTACK: usize = 24;
pub const FIL_DECAY: usize = 25;
pub const FIL_ENV_DEPTH: usize = 26;
pub const FIL_RELEASE: usize = 27;
pub const FIL_SUSTAIN: usize = 28;
pub const FILTER_BLEND: usize = 29;
pub const FILTER_DRIVE: usize = 30;
pub const FILTER_ON: usize = 31;
pub const FILTER_SHELF: usize = 32;
pub const FILTER_STYLE: usize = 33;
pub const FORMANT_ON: usize = 34;
pub const FORMANT_X: usize = 35;
pub const FORMANT_Y: usize = 36;
pub const KEYTRACK: usize = 37;
pub const LEGATO: usize = 38;
pub const MOD_ATTACK: usize = 39;
pub const MOD_DECAY: usize = 40;
pub const MOD_RELEASE: usize = 41;
pub const MOD_SUSTAIN: usize = 42;
pub const MONO_LFO_1_AMPLITUDE: usize = 43;
pub const MONO_LFO_1_FREQUENCY: usize = 44;
pub const MONO_LFO_1_RETRIGGER: usize = 45;
pub const MONO_LFO_1_SYNC: usize = 46;
pub const MONO_LFO_1_TEMPO: usize = 47;
pub const MONO_LFO_1_WAVEFORM: usize = 48;
pub const MONO_LFO_2_AMPLITUDE: usize = 49;
pub const MONO_LFO_2_FREQUENCY: usize = 50;
pub const MONO_LFO_2_RETRIGGER: usize = 51;
pub const MONO_LFO_2_SYNC: usize = 52;
pub const MONO_LFO_2_TEMPO: usize = 53;
pub const MONO_LFO_2_WAVEFORM: usize = 54;
pub const NOISE_VOLUME: usize = 55;
pub const NUM_STEPS: usize = 56;
pub const OSC_1_TRANSPOSE: usize = 57;
pub const OSC_1_TUNE: usize = 58;
pub const OSC_1_UNISON_DETUNE: usize = 59;
pub const OSC_1_UNISON_VOICES: usize = 60;
pub const OSC_1_VOLUME: usize = 61;
pub const OSC_1_WAVEFORM: usize = 62;
pub const OSC_2_TRANSPOSE: usize = 63;
pub const OSC_2_TUNE: usize = 64;
pub const OSC_2_UNISON_DETUNE: usize = 65;
pub const OSC_2_UNISON_VOICES: usize = 66;
pub const OSC_2_VOLUME: usize = 67;
pub const OSC_2_WAVEFORM: usize = 68;
pub const OSC_FEEDBACK_AMOUNT: usize = 69;
pub const OSC_FEEDBACK_TRANSPOSE: usize = 70;
pub const OSC_FEEDBACK_TUNE: usize = 71;
pub const PITCH_BEND_RANGE: usize = 72;
pub const POLY_LFO_AMPLITUDE: usize = 73;
pub const POLY_LFO_FREQUENCY: usize = 74;
pub const POLY_LFO_SYNC: usize = 75;
pub const POLY_LFO_TEMPO: usize = 76;
pub const POLY_LFO_WAVEFORM: usize = 77;
pub const POLYPHONY: usize = 78;
pub const PORTAMENTO: usize = 79;
pub const PORTAMENTO_TYPE: usize = 80;
pub const RESONANCE: usize = 81;
pub const REVERB_DAMPING: usize = 82;
pub const REVERB_DRY_WET: usize = 83;
pub const REVERB_FEEDBACK: usize = 84;
pub const REVERB_ON: usize = 85;
pub const STEP_FREQUENCY: usize = 86;
pub const STEP_SEQ_00: usize = 87;
pub const STEP_SEQUENCER_RETRIGGER: usize = 119;
pub const STEP_SEQUENCER_SYNC: usize = 120;
pub const STEP_SEQUENCER_TEMPO: usize = 121;
pub const STEP_SMOOTHING: usize = 122;
pub const STUTTER_FREQUENCY: usize = 123;
pub const STUTTER_ON: usize = 124;
pub const STUTTER_RESAMPLE_FREQUENCY: usize = 125;
pub const STUTTER_RESAMPLE_SYNC: usize = 126;
pub const STUTTER_RESAMPLE_TEMPO: usize = 127;
pub const STUTTER_SOFTNESS: usize = 128;
pub const STUTTER_SYNC: usize = 129;
pub const STUTTER_TEMPO: usize = 130;
pub const SUB_OCTAVE: usize = 131;
pub const SUB_SHUFFLE: usize = 132;
pub const SUB_VOLUME: usize = 133;
pub const SUB_WAVEFORM: usize = 134;
pub const UNISON_1_HARMONIZE: usize = 135;
pub const UNISON_2_HARMONIZE: usize = 136;
pub const VELOCITY_TRACK: usize = 137;
pub const VOLUME: usize = 138;

pub const COUNT: usize = 139;

pub const RANGES: [Range; COUNT] = [
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Rate, min: 0.5, max: 16.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Count, min: 1.0, max: 4.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Choice, min: 0.0, max: 4.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Tempo, min: 0.0, max: 1.0},
    Range {kind: Half, min: 0.0, max: 1.0},
    Range {kind: Cutoff, min: 41.2034446, max: 12543.854},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Rate, min: 0.25, max: 32.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Plain, min: -30.0, max: 30.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Plain, min: -128.0, max: 128.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.0, max: 2.0},
    Range {kind: Plain, min: -12.0, max: 20.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Choice, min: 0.0, max: 2.0},
    Range {kind: Choice, min: 0.0, max: 2.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Time, min: 0.1, max: 16000.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Rate, min: 0.0078125, max: 64.0},
    Range {kind: Choice, min: 0.0, max: 2.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Choice, min: 0.0, max: 12.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Rate, min: 0.0078125, max: 64.0},
    Range {kind: Choice, min: 0.0, max: 2.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Choice, min: 0.0, max: 12.0},
    Range {kind: Level, min: -72.0, max: 0.0},
    Range {kind: Count, min: 1.0, max: 32.0},
    Range {kind: Count, min: -48.0, max: 48.0},
    Range {kind: Cents, min: -100.0, max: 100.0},
    Range {kind: Plain, min: 0.0, max: 100.0},
    Range {kind: Count, min: 1.0, max: 15.0},
    Range {kind: Level, min: -72.0, max: 0.0},
    Range {kind: Choice, min: 0.0, max: 10.0},
    Range {kind: Count, min: -48.0, max: 48.0},
    Range {kind: Cents, min: -100.0, max: 100.0},
    Range {kind: Plain, min: 0.0, max: 100.0},
    Range {kind: Count, min: 1.0, max: 15.0},
    Range {kind: Level, min: -72.0, max: 0.0},
    Range {kind: Choice, min: 0.0, max: 10.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Count, min: -24.0, max: 24.0},
    Range {kind: Cents, min: -100.0, max: 100.0},
    Range {kind: Count, min: 0.0, max: 48.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Rate, min: 0.0078125, max: 64.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Choice, min: 0.0, max: 12.0},
    Range {kind: Count, min: 1.0, max: 32.0},
    Range {kind: Glide, min: 0.0234375, max: 6.0},
    Range {kind: Choice, min: 0.0, max: 2.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.8, max: 1.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Rate, min: 0.03125, max: 64.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Choice, min: 0.0, max: 2.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Milli, min: 0.0, max: 500.0},
    Range {kind: Rate, min: 1.0, max: 128.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Rate, min: 0.0078125, max: 16.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 0.0, max: 11.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Choice, min: 0.0, max: 3.0},
    Range {kind: Choice, min: 6.0, max: 11.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Plain, min: 0.0, max: 1.0},
    Range {kind: Level, min: -72.0, max: 0.0},
    Range {kind: Choice, min: 0.0, max: 10.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Switch, min: 0.0, max: 1.0},
    Range {kind: Plain, min: -1.0, max: 1.0},
    Range {kind: Level, min: -72.0, max: 6.0}
];
