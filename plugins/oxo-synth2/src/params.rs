//! The 99 parameters of Synth1 in its own order, and the volume behind them. The key of a field is `FIRST_KEY` + its place.

pub const FIRST_KEY: u16 = 10;
pub const OSC1_SHAPE: usize = 0;
pub const OSC2_SHAPE: usize = 1;
pub const OSC2_PITCH: usize = 2;
pub const OSC2_FINE: usize = 3;
pub const OSC2_KBD_TRACK: usize = 4;
pub const OSC_MIX: usize = 5;
pub const OSC2_SYNC: usize = 6;
pub const OSC2_RING: usize = 7;
pub const OSC_PULSE_WIDTH: usize = 8;
pub const OSC_KEY_SHIFT: usize = 9;
pub const MOD_ENV_ON: usize = 10;
pub const MOD_ENV_AMOUNT: usize = 11;
pub const MOD_ENV_ATTACK: usize = 12;
pub const MOD_ENV_DECAY: usize = 13;
pub const FILTER_TYPE: usize = 14;
pub const FILTER_ATTACK: usize = 15;
pub const FILTER_DECAY: usize = 16;
pub const FILTER_SUSTAIN: usize = 17;
pub const FILTER_RELEASE: usize = 18;
pub const FILTER_FREQ: usize = 19;
pub const FILTER_RES: usize = 20;
pub const FILTER_AMOUNT: usize = 21;
pub const FILTER_KBD_TRACK: usize = 22;
pub const FILTER_SAT: usize = 23;
pub const FILTER_VEL_SWITCH: usize = 24;
pub const AMP_ATTACK: usize = 25;
pub const AMP_DECAY: usize = 26;
pub const AMP_SUSTAIN: usize = 27;
pub const AMP_RELEASE: usize = 28;
pub const AMP_GAIN_KNOB: usize = 29;
pub const AMP_VEL_SENS: usize = 30;
pub const ARP_TYPE: usize = 31;
pub const ARP_OCT_RANGE: usize = 32;
pub const ARP_BEAT: usize = 33;
pub const ARP_GATE: usize = 34;
pub const DELAY_TIME: usize = 35;
pub const DELAY_FEEDBACK: usize = 36;
pub const DELAY_DRY_WET: usize = 37;
pub const PLAY_MODE: usize = 38;
pub const PORTA_TIME: usize = 39;
pub const BEND_RANGE: usize = 40;
pub const LFO1_DEST: usize = 41;
pub const LFO1_TYPE: usize = 42;
pub const LFO1_SPEED: usize = 43;
pub const LFO1_DEPTH: usize = 44;
pub const OSC1_FM: usize = 45;
pub const LFO2_DEST: usize = 46;
pub const LFO2_TYPE: usize = 47;
pub const LFO2_SPEED: usize = 48;
pub const LFO2_DEPTH: usize = 49;
pub const WHEEL_SPEED_SENS: usize = 50;
pub const WHEEL_AMOUNT_SENS: usize = 51;
pub const CHORUS_TIME: usize = 52;
pub const CHORUS_DEPTH: usize = 53;
pub const CHORUS_RATE: usize = 54;
pub const CHORUS_FEEDBACK: usize = 55;
pub const CHORUS_LEVEL: usize = 56;
pub const LFO1_ON: usize = 57;
pub const LFO2_ON: usize = 58;
pub const ARP_ON: usize = 59;
pub const EQ_TONE: usize = 60;
pub const EQ_FREQ: usize = 61;
pub const EQ_LEVEL: usize = 62;
pub const EQ_Q: usize = 63;
pub const CHORUS_TYPE: usize = 64;
pub const DELAY_ON: usize = 65;
pub const CHORUS_ON: usize = 66;
pub const LFO1_TEMPO_SYNC: usize = 67;
pub const LFO1_KEY_SYNC: usize = 68;
pub const LFO2_TEMPO_SYNC: usize = 69;
pub const LFO2_KEY_SYNC: usize = 70;
pub const MOD_ENV_DEST: usize = 71;
pub const OSC_FINE_TUNE: usize = 72;
pub const UNISON_ON: usize = 73;
pub const PORTA_AUTO: usize = 74;
pub const UNISON_DETUNE: usize = 75;
pub const OSC1_DETUNE: usize = 76;
pub const EFFECT_ON: usize = 77;
pub const EFFECT_TYPE: usize = 78;
pub const EFFECT_CTRL1: usize = 79;
pub const EFFECT_CTRL2: usize = 80;
pub const EFFECT_LEVEL: usize = 81;
pub const DELAY_TYPE: usize = 82;
pub const DELAY_SPREAD: usize = 83;
pub const UNISON_PAN: usize = 84;
pub const UNISON_PITCH: usize = 85;
pub const CTRL_SRC1: usize = 86;
pub const CTRL_ASSIGN1: usize = 87;
pub const CTRL_SRC2: usize = 88;
pub const CTRL_ASSIGN2: usize = 89;
pub const PAN: usize = 90;
pub const OSC_PHASE: usize = 91;
pub const UNISON_PHASE: usize = 92;
pub const UNISON_VOICES: usize = 93;
pub const POLYPHONY: usize = 94;
pub const SUB_GAIN: usize = 95;
pub const SUB_SHAPE: usize = 96;
pub const SUB_OCTAVE: usize = 97;
pub const DELAY_TONE: usize = 98;
pub const VOLUME: usize = 99;
pub const COUNT: usize = 99;

/// The lowest and the highest value.
pub static RANGES: [(i32, i32); COUNT] = [
    (0, 3), (1, 4), (0, 127), (0, 127), (0, 1), (0, 127), (0, 1), (0, 1), (0, 127), (-24, 24), (0, 1), (0, 127), (0, 127),
    (0, 127), (0, 4), (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (0, 1), (0, 127),
    (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (1, 4), (0, 3), (0, 18), (0, 127), (0, 19), (0, 127), (0, 127), (0, 2),
    (0, 127), (0, 24), (1, 7), (0, 5), (0, 127), (0, 127), (0, 127), (1, 7), (0, 5), (0, 127), (0, 127), (0, 127), (0, 127),
    (0, 127), (0, 127), (0, 127), (0, 127), (0, 127), (0, 1), (0, 1), (0, 1), (0, 127), (0, 127), (0, 127), (0, 127), (1, 4),
    (0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (0, 2), (0, 127), (0, 1), (0, 1), (0, 127), (0, 127), (0, 1), (0, 9),
    (0, 127), (0, 127), (0, 127), (0, 2), (0, 127), (0, 127), (0, 48), (-1, 65535), (-1, 65535), (-1, 65535), (-1, 65535),
    (0, 127), (0, 127), (0, 127), (2, 8), (1, 32), (0, 127), (0, 3), (0, 1), (0, 127)
];

/// The original's own init patch.
pub static INIT: [i32; COUNT] = [
    1, 2, 64, 66, 1, 0, 0, 0, 112, 0, 0, 64, 0, 0, 0, 0, 48, 21, 49, 127, 0, 64, 64, 0, 0, 0, 49, 127, 49, 64, 0, 1, 1, 14, 29,
    10, 51, 45, 0, 0, 12, 5, 5, 37, 0, 0, 3, 4, 10, 0, 64, 64, 64, 72, 50, 64, 105, 1, 1, 0, 64, 64, 64, 64, 2, 0, 0, 0, 0, 0, 0,
    0, 64, 0, 0, 26, 0, 0, 0, 64, 64, 64, 0, 64, 64, 24, 45057, 44, 45057, 49, 64, 0, 0, 2, 16, 0, 3, 1, 64
];

/// The steps of the arpeggiator in quarter notes.
pub static ARP_BEATS: [f64; 19] = [4.0, 3.5, 3.0, 2.0, 1.75, 1.5, 4.0 / 3.0, 1.0, 0.875, 0.75, 2.0 / 3.0, 0.5, 0.375, 1.0 / 3.0,
    0.25, 1.0 / 6.0, 0.125, 1.0 / 12.0, 1.0 / 24.0];

pub type Values = [i32; COUNT];

pub fn clamp(id: usize, value: i32) -> i32 {
    let (min, max) = RANGES[id];
    value.clamp(min, max)
}
