//! The values of a patch: where each stands and how it is read. Generated with schema.json.
//! A patch is one list of floats: a stretch for each node, first what all nodes have
//! (envelope, LFO, modulation), then its own.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Read {
    /// min, max, and what the value is multiplied with
    Linear(f32, f32, f32),
    Exponential(f32, f32),
    /// As a power of two.
    Octaves(f32, f32),
    /// Milliseconds as the original's 0 to 1.
    Time,
    /// Decibels as a gain.
    Level(f32, f32, f32),
    Whole(i32, i32),
    Switch,
    /// A field that is no parameter.
    Plain
}

/// One value: its keys within the node and how to read it.
pub struct Entry(pub [u16; 2], pub Read);

pub const NODE_KEY: u16 = 20;
pub const STEPS_KEYS: [u16; 2] = [2, 11];
pub const NODES: usize = 42;
pub const COMMON_COUNT: usize = 50;

pub mod env {
    pub const POWER: usize = 0;
    pub const DELAY: usize = 1;
    pub const ATTACK: usize = 2;
    pub const HOLD: usize = 3;
    pub const DECAY: usize = 4;
    pub const SUSTAIN: usize = 5;
    pub const RELEASE: usize = 6;
    pub const ATTACK_SHAPE: usize = 7;
    pub const DECAY_SHAPE: usize = 8;
    pub const RELEASE_SHAPE: usize = 9;
    pub const TRIGGER: usize = 10;
    pub const SCALES: usize = 11;
    pub const ONE_SHOT: usize = 12;
    pub const FROM_ZERO: usize = 13;
    pub const SYNC: usize = 14;
}

pub mod lfo {
    pub const RATE: usize = 15;
    pub const DEFORM: usize = 16;
    pub const SHAPE: usize = 17;
    pub const PHASE: usize = 18;
    pub const SYNC: usize = 19;
    pub const BIPOLAR: usize = 20;
    pub const ENVELOPED: usize = 21;
    pub const RUN: usize = 22;
    pub const STEP_COUNT: usize = 23;
    pub const CYCLE: usize = 24;
    /// Sixteen of them.
    pub const STEPS: usize = 25;
}

pub mod route {
    pub const SOURCE: usize = 41;
    pub const TARGET: usize = 44;
    pub const DEPTH: usize = 47;
}

pub mod main {
    pub const LEVEL: usize = 50;
    pub const VELOCITY: usize = 51;
    pub const LFO_DEPTH: usize = 52;
    pub const PAN: usize = 53;
    pub const PLAY_MODE: usize = 54;
    pub const POLY_LIMIT: usize = 55;
    pub const TRIGGER: usize = 56;
    pub const GLIDE: usize = 57;
    pub const GLIDE_CONTINUES: usize = 58;
    pub const PIANO_MODE: usize = 59;
    pub const UNISON: usize = 60;
    pub const UNISON_SPREAD: usize = 61;
    pub const UNISON_STEREO: usize = 62;
    pub const UNISON_RANDOM_PHASE: usize = 63;
    pub const OCTAVE: usize = 64;
    pub const FINE: usize = 65;
    pub const ATTACK_FLOOR: usize = 66;
    pub const REPHASE: usize = 67;
    pub const OVERSAMPLING: usize = 68;
    pub const RESAMPLER: usize = 69;
    pub const SATURATION: usize = 70;
    pub const DRIVE: usize = 71;
    pub const LOW_PASS: usize = 72;
    pub const BIT_RATE: usize = 73;
    pub const BIT_RATE_FILTER: usize = 74;
    pub const ULTRASONIC_FILTER: usize = 75;
    pub const BIT_DEPTH: usize = 76;
    pub const HIGH_PASS: usize = 77;
    pub const OUTPUT_GAIN: usize = 78;
    pub const BEND_UP: usize = 79;
    pub const BEND_DOWN: usize = 80;
    pub const LEGACY: usize = 81;
}

pub mod tune {
    pub const LFO_DEPTH: usize = 50;
    pub const ENV_DEPTH: usize = 51;
    pub const COARSE: usize = 52;
    pub const LFO_TO_COARSE: usize = 53;
    pub const ENV_TO_COARSE: usize = 54;
}

pub mod pan {
    pub const LFO_DEPTH: usize = 50;
    pub const ENV_DEPTH: usize = 51;
}

pub mod source {
    pub const ACTIVE: usize = 50;
    pub const RATIO: usize = 51;
    pub const ENV_TO_RATIO: usize = 52;
    pub const LFO_TO_RATIO: usize = 53;
    pub const ENV_TO_FINE: usize = 54;
    pub const LFO_TO_FINE: usize = 55;
    pub const WAVEFORM: usize = 56;
    pub const KEYTRACK: usize = 57;
    pub const FREQUENCY: usize = 58;
    pub const LOW_FREQUENCY: usize = 59;
    pub const FREQUENCY_LOW: usize = 60;
    pub const PHASE: usize = 61;
    pub const OCTAVE: usize = 62;
    pub const OFFSET: usize = 63;
    pub const UNISON: usize = 64;
    pub const UNISON_TO_MAIN: usize = 65;
    pub const MODE: usize = 66;
    pub const M: usize = 67;
    pub const N: usize = 68;
    pub const ENV_TO_M: usize = 69;
    pub const ENV_TO_N: usize = 70;
    pub const LFO_TO_M: usize = 71;
    pub const LFO_TO_N: usize = 72;
    pub const MAP_SHAPE: usize = 73;
    pub const MAP_PHASE: usize = 74;
    pub const WINDOW: usize = 75;
    pub const SWEEP_DEPTH: usize = 76;
    pub const NOISE_MODE: usize = 77;
    pub const NOISE_TYPE: usize = 78;
    pub const LFSR_MODE: usize = 79;
}

pub mod feedback {
    pub const ACTIVE: usize = 50;
    pub const LEVEL: usize = 51;
    pub const LFO_TO_LEVEL: usize = 52;
    pub const ENV_TO_LEVEL: usize = 53;
    pub const OVERDRIVE: usize = 54;
    pub const LFO_MODE: usize = 55;
}

pub mod mixer {
    pub const ACTIVE: usize = 50;
    pub const LEVEL: usize = 51;
    pub const PAN: usize = 52;
    pub const LFO_TO_LEVEL: usize = 53;
    pub const LFO_TO_PAN: usize = 54;
    pub const ENV_TO_LEVEL: usize = 55;
    pub const SOLO: usize = 56;
    pub const LFO_MODE: usize = 57;
}

pub mod knob {
    pub const POWER: usize = 50;
    pub const LEVEL: usize = 51;
    pub const ENV_DEPTH: usize = 52;
    pub const LFO_DEPTH: usize = 53;
    pub const LFO_MODE: usize = 54;
}

pub mod matrix {
    pub const ACTIVE: usize = 50;
    pub const DEPTH: usize = 51;
    pub const MODE: usize = 52;
    pub const RING_SCALE: usize = 53;
    pub const LFO_TO_DEPTH: usize = 54;
    pub const ENV_TO_DEPTH: usize = 55;
    pub const OVERDRIVE: usize = 56;
    pub const LFO_MODE: usize = 57;
}

pub static COMMON: [Entry; 34] = [
    Entry([1, 1], Read::Switch),
    Entry([1, 2], Read::Time),
    Entry([1, 3], Read::Time),
    Entry([1, 4], Read::Time),
    Entry([1, 5], Read::Time),
    Entry([1, 6], Read::Linear(0.0, 1.0, 1.0)),
    Entry([1, 7], Read::Time),
    Entry([1, 8], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([1, 9], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([1, 10], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([1, 11], Read::Plain),
    Entry([1, 12], Read::Plain),
    Entry([1, 13], Read::Plain),
    Entry([1, 14], Read::Plain),
    Entry([1, 15], Read::Plain),
    Entry([2, 1], Read::Octaves(0.0078125, 2048.0)),
    Entry([2, 2], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([2, 3], Read::Whole(0, 7)),
    Entry([2, 4], Read::Linear(0.0, 1.0, 1.0)),
    Entry([2, 5], Read::Plain),
    Entry([2, 6], Read::Plain),
    Entry([2, 7], Read::Plain),
    Entry([2, 8], Read::Plain),
    Entry([2, 9], Read::Plain),
    Entry([2, 10], Read::Plain),
    Entry([3, 1], Read::Plain),
    Entry([3, 2], Read::Plain),
    Entry([3, 3], Read::Plain),
    Entry([3, 4], Read::Plain),
    Entry([3, 5], Read::Plain),
    Entry([3, 6], Read::Plain),
    Entry([3, 7], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([3, 8], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([3, 9], Read::Linear(-1.0, 1.0, 1.0))
];

/// Where a common entry stands in the node, the steps lie between.
pub const fn common_offset(index: usize) -> usize {if index < lfo::STEPS {index} else {index + 16}}

static MAIN_ENTRIES: [Entry; 32] = [
    Entry([10, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([11, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([12, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([13, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([14, 0], Read::Whole(0, 1)),
    Entry([15, 0], Read::Whole(1, 64)),
    Entry([16, 0], Read::Plain),
    Entry([17, 0], Read::Octaves(3.90625, 4000.0)),
    Entry([18, 0], Read::Plain),
    Entry([19, 0], Read::Plain),
    Entry([20, 0], Read::Whole(1, 5)),
    Entry([21, 0], Read::Linear(0.0, 200.0, 0.000833333)),
    Entry([22, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([23, 0], Read::Plain),
    Entry([24, 0], Read::Whole(-3, 3)),
    Entry([25, 0], Read::Linear(-200.0, 200.0, 0.01)),
    Entry([26, 0], Read::Plain),
    Entry([27, 0], Read::Plain),
    Entry([28, 0], Read::Plain),
    Entry([29, 0], Read::Plain),
    Entry([30, 0], Read::Whole(0, 2)),
    Entry([31, 0], Read::Linear(0.0, 28.627, 1.0)),
    Entry([32, 0], Read::Whole(0, 5)),
    Entry([33, 0], Read::Whole(0, 9)),
    Entry([34, 0], Read::Plain),
    Entry([35, 0], Read::Plain),
    Entry([36, 0], Read::Whole(0, 3)),
    Entry([37, 0], Read::Whole(0, 3)),
    Entry([38, 0], Read::Level(-72.0, 0.0, 18.0618)),
    Entry([39, 0], Read::Plain),
    Entry([40, 0], Read::Plain),
    Entry([41, 0], Read::Plain)
];

static TUNE_ENTRIES: [Entry; 5] = [
    Entry([10, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([11, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([12, 0], Read::Linear(-24.0, 24.0, 1.0)),
    Entry([13, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([14, 0], Read::Linear(-1.0, 1.0, 1.0))
];

static PAN_ENTRIES: [Entry; 2] = [
    Entry([10, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([11, 0], Read::Linear(-1.0, 1.0, 1.0))
];

static SOURCE_ENTRIES: [Entry; 30] = [
    Entry([10, 0], Read::Switch),
    Entry([11, 0], Read::Octaves(0.03125, 32.0)),
    Entry([12, 0], Read::Linear(-60.0, 60.0, 0.083333333)),
    Entry([13, 0], Read::Linear(-60.0, 60.0, 0.083333333)),
    Entry([14, 0], Read::Linear(-200.0, 200.0, 0.000833333)),
    Entry([15, 0], Read::Linear(-200.0, 200.0, 0.000833333)),
    Entry([16, 0], Read::Whole(0, 20)),
    Entry([17, 0], Read::Switch),
    Entry([18, 0], Read::Exponential(7.716926582, 25087.707902831)),
    Entry([19, 0], Read::Plain),
    Entry([20, 0], Read::Linear(0.0, 10.0, 1.0)),
    Entry([21, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([22, 0], Read::Whole(-3, 3)),
    Entry([23, 0], Read::Linear(-50.0, 50.0, 1.0)),
    Entry([24, 0], Read::Plain),
    Entry([25, 0], Read::Plain),
    Entry([26, 0], Read::Whole(0, 3)),
    Entry([27, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([28, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([29, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([30, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([31, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([32, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([33, 0], Read::Whole(0, 5)),
    Entry([34, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([35, 0], Read::Whole(0, 6)),
    Entry([36, 0], Read::Whole(0, 2)),
    Entry([37, 0], Read::Whole(0, 4)),
    Entry([38, 0], Read::Whole(0, 3)),
    Entry([39, 0], Read::Whole(0, 3))
];

static FEEDBACK_ENTRIES: [Entry; 6] = [
    Entry([10, 0], Read::Switch),
    Entry([11, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([12, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([13, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([14, 0], Read::Plain),
    Entry([15, 0], Read::Plain)
];

static MIXER_ENTRIES: [Entry; 8] = [
    Entry([10, 0], Read::Switch),
    Entry([11, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([12, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([13, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([14, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([15, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([16, 0], Read::Switch),
    Entry([17, 0], Read::Plain)
];

static MACRO_ENTRIES: [Entry; 5] = [
    Entry([10, 0], Read::Switch),
    Entry([11, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([12, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([13, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([14, 0], Read::Plain)
];

static MATRIX_ENTRIES: [Entry; 8] = [
    Entry([10, 0], Read::Switch),
    Entry([11, 0], Read::Linear(0.0, 1.0, 1.0)),
    Entry([12, 0], Read::Whole(0, 3)),
    Entry([13, 0], Read::Plain),
    Entry([14, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([15, 0], Read::Linear(-1.0, 1.0, 1.0)),
    Entry([16, 0], Read::Plain),
    Entry([17, 0], Read::Plain)
];

pub const COUNT: usize = 2553;
pub const NODE_STARTS: [usize; NODES] = [
    0, 82, 137, 189, 269, 349, 429, 509, 589, 669, 725, 781, 837, 893, 949, 1005, 1063, 1121, 1179, 1237, 1295,
    1353, 1408, 1463, 1518, 1573, 1628, 1683, 1741, 1799, 1857, 1915, 1973, 2031, 2089, 2147, 2205, 2263, 2321, 2379, 2437, 2495
];

pub const MAIN: usize = 0;
pub const TUNE: usize = 1;
pub const PAN_MOD: usize = 2;
pub const SOURCES: usize = 3;
pub const FEEDBACKS: usize = 9;
pub const MIXERS: usize = 15;
pub const MACROS: usize = 21;
pub const MATRIX: usize = 27;

/// What a node has of its own.
pub fn own(node: usize) -> &'static [Entry] {
    match node {
        MAIN => &MAIN_ENTRIES,
        TUNE => &TUNE_ENTRIES,
        PAN_MOD => &PAN_ENTRIES,
        SOURCES..FEEDBACKS => &SOURCE_ENTRIES,
        FEEDBACKS..MIXERS => &FEEDBACK_ENTRIES,
        MIXERS..MACROS => &MIXER_ENTRIES,
        MACROS..MATRIX => &MACRO_ENTRIES,
        _ => &MATRIX_ENTRIES
    }
}
