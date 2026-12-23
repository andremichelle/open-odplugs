// What the worker computes and the DSP reads, the same bytes on both sides. Compiled into both crates.
pub const FS: usize = 44_100; // the model's sample rate
pub const KEYS: usize = 88;
pub const FIRST_KEY: usize = 21;
pub const STRINGS: usize = 3;
pub const MODES: usize = 12_279; // of all strings of all keys
pub const PAIRS: usize = 14_232; // phantom partials of all strings, both polarizations
pub const PARENTS: usize = 84; // the most modes of a string that take part in phantoms
pub const VOICE_MODES: usize = 1_280; // the most of a note, phantoms included
pub const BANK_MODES: usize = 16; // sympathetic modes per key
pub const REGIONS: usize = 4;
pub const BLOCK: usize = 256;
pub const BINS: usize = BLOCK + 4; // 0..=BLOCK, padded to a multiple of 4
pub const REGION_PARTS: usize = 34;
pub const FAR_BLOCK: usize = 2048;
pub const FAR_BINS: usize = FAR_BLOCK + 4;
pub const FAR_PARTS: usize = 32; // from 2 * FAR_BLOCK on, the shared tail is silent before
pub const FFT_MAX: usize = 2 * FAR_BLOCK;
pub const KNOCK: usize = 28_665; // 0.65 s
pub const THUMP: usize = 529; // 12 ms
pub const SCRAPE: usize = 1_102; // 25 ms
pub const FELT: usize = 1_323; // 30 ms
pub const NOISES: usize = 32; // the notes take turns
pub const HORIZONTAL_RATIO: f64 = 0.4;
pub const RESAMPLER_HALF: usize = 128;
pub const RESAMPLER_TAPS: usize = 264; // 257, padded to a multiple of 8
pub const RESAMPLER_MAX_PHASES: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mode {
    pub step_v: [f64; 2],
    pub step_h: [f64; 2],
    pub weight: f32, // to the bridge
    pub sigma_v: f32,
    pub sigma_h: f32,
    pub inverse_v: f32, // 1 / angular frequency
    pub inverse_h: f32,
    pub share_v: f32,
    pub share_h: f32,
    pub damping_v: f32, // what the seated damper takes off per sample, on top of the open string's decay
    pub damping_h: f32,
    pub unused: f32
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pair {
    pub step: [f64; 2],
    pub excite: f32,
    pub resonate: f32,
    pub radiate: f32,
    pub damping: f32,
    pub first: u16,
    pub second: u16,
    pub unused: u32
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StringTable {
    pub modes_at: u32,
    pub modes: u32,
    pub parents: u32,
    pub pairs_at: [u32; 2], // vertical, horizontal
    pub pairs: [u32; 2]
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeyTable {
    pub strings: [StringTable; STRINGS],
    pub string_count: u32,
    pub has_damper: u32,
    pub region: u32,
    pub region_fraction: f32, // toward the next region
    pub low_mid: f32,
    pub thump: f32,
    pub treble_knock: f32,
    pub body: f32,
    pub felt: f32
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BankKey {
    pub turn_re: [f32; BANK_MODES], // the step minus one with the damper seated
    pub turn_im: [f32; BANK_MODES],
    pub lift_re: [f32; BANK_MODES], // what a lifted damper adds to it
    pub lift_im: [f32; BANK_MODES],
    pub drive: [f32; BANK_MODES]
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Spectrum<const N: usize> {
    pub left_re: [f32; N],
    pub left_im: [f32; N],
    pub right_re: [f32; N],
    pub right_im: [f32; N]
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Noise {
    pub thump: [f32; THUMP],
    pub treble: [f32; THUMP],
    pub scrape: [f32; SCRAPE],
    pub felt: [f32; FELT]
}

#[repr(C)]
pub struct Model {
    pub keys: [KeyTable; KEYS],
    pub bank: [BankKey; KEYS],
    pub modes: [Mode; MODES],
    pub pairs: [Pair; PAIRS],
    pub heads: [[[f32; BLOCK]; 2]; REGIONS], // the first taps, last tap first
    pub near: [[Spectrum<BINS>; REGION_PARTS]; REGIONS],
    pub far: [Spectrum<FAR_BINS>; FAR_PARTS],
    pub twiddle_re: [f32; FFT_MAX], // half + index for the stage of 2 * half
    pub twiddle_im: [f32; FFT_MAX],
    pub knock: [f32; KNOCK],
    pub pulse: [f32; THUMP],
    pub noises: [Noise; NOISES]
}

pub const PART_BYTES: usize = 128 * 1024;
pub const MODEL_BYTES: usize = core::mem::size_of::<Model>();
pub const MODEL_PARTS: usize = MODEL_BYTES.div_ceil(PART_BYTES);

// A strike as 16 bit words: a header, per string the bridge force during the contact (scale, samples), then per
// string its modes in groups of 8 (scale of q, scale of qd, 8 q, 8 qd). A scale is an f32 in two words.
// The result of a strikes job starts with the number of strikes the worker had to solve for it, in two words.
pub const STRIKES_HEADER: usize = 2;
pub const STRIKE_HEADER: usize = 4; // key, velocity, contact samples, length in pairs of words
pub const STRIKE_GROUP: usize = 8;
pub const STRIKE_GROUP_WORDS: usize = 4 + 2 * STRIKE_GROUP;

pub const fn even(words: usize) -> usize {(words + 1) & !1}

pub const fn resampler_phases(rate: usize) -> usize {
    let (mut a, mut b) = (rate, FS);
    while b != 0 {
        let rest = a % b;
        a = b;
        b = rest;
    }
    if a == 0 {0} else {rate / a}
}
pub const STRIKE_BYTES: usize = 7_320; // the longest
pub const STRIKES_OUTPUT: usize = 64 * 1024; // of one job
pub const STRIKES_WORDS: usize = 8_106_440; // every key at every velocity
