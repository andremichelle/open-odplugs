//! The parameters in the order of schema.json, the sources of modulation and the depths between them.
use abi::{float_value, int_value, bool_value, ParamValue};
use math::value_mapping::{Exponential, Linear, LinearInteger};

pub const POSITION: usize = 0;
pub const SPRAY: usize = 1;
pub const SCAN: usize = 2;
pub const SIZE: usize = 3;
pub const DENSITY: usize = 4;
pub const SYNC: usize = 5;
pub const REVERSE: usize = 6;
pub const SHAPE: usize = 7;
pub const PITCH: usize = 8;
pub const FINE: usize = 9;
pub const PITCH_RANDOM: usize = 10;
pub const SCALE: usize = 11;
pub const KEY_TRACK: usize = 12;
pub const GLIDE: usize = 13;
pub const FILTER_TYPE: usize = 14;
pub const CUTOFF: usize = 15;
pub const RESONANCE: usize = 16;
pub const CUTOFF_RANDOM: usize = 17;
pub const AZIMUTH: usize = 18;
pub const SPREAD: usize = 19;
pub const ELEVATION: usize = 20;
pub const DISTANCE: usize = 21;
pub const DISTANCE_RANDOM: usize = 22;
pub const MOTION: usize = 23;
pub const ROOM: usize = 24;
pub const WIDTH: usize = 25;
pub const ATTACK: usize = 26;
pub const DECAY: usize = 27;
pub const SUSTAIN: usize = 28;
pub const RELEASE: usize = 29;
pub const VELOCITY: usize = 30;
pub const GAIN: usize = 31;
pub const VOICES: usize = 32;
pub const MODE: usize = 33;
pub const LFO1_RATE: usize = 34;
pub const LFO1_SHAPE: usize = 35;
pub const LFO2_RATE: usize = 36;
pub const LFO2_SHAPE: usize = 37;
pub const ENV2_ATTACK: usize = 38;
pub const ENV2_DECAY: usize = 39;
pub const ENV2_SUSTAIN: usize = 40;
pub const ENV2_RELEASE: usize = 41;
pub const WHEEL: usize = 42;
pub const PRESSURE: usize = 43;
pub const COUNT: usize = 44;

/// What the depths of modulation reach, the keys of the schema's `modulation` less one.
pub const TARGETS: [usize; 20] = [POSITION, SPRAY, SIZE, DENSITY, REVERSE, SHAPE, PITCH, FINE, PITCH_RANDOM, CUTOFF, RESONANCE,
    CUTOFF_RANDOM, AZIMUTH, SPREAD, ELEVATION, DISTANCE, DISTANCE_RANDOM, MOTION, ROOM, GAIN];

pub const LFO1: usize = 0;
pub const LFO2: usize = 1;
pub const ENV1: usize = 2;
pub const ENV2: usize = 3;
pub const RANDOM: usize = 4;
pub const BY_VELOCITY: usize = 5;
pub const KEY: usize = 6;
pub const BY_WHEEL: usize = 7;
pub const BY_PRESSURE: usize = 8;
/// The age of a grain moves its values while it sounds, the other sources apply when it starts.
pub const AGE: usize = 9;
pub const SOURCES: usize = 10;

pub type Sources = [f64; SOURCES];

#[derive(Clone, Copy)]
enum Kind {Linear(f32, f32), Exponential(f32, f32), Integer(i32, i32), Switch}

const fn kind(id: usize) -> Kind {
    match id {
        SCAN => Kind::Linear(-2.0, 2.0),
        SIZE => Kind::Exponential(1.0, 2000.0),
        DENSITY => Kind::Exponential(0.5, 200.0),
        SYNC | SCALE | LFO1_SHAPE | LFO2_SHAPE => Kind::Integer(0, 4),
        PITCH => Kind::Linear(-48.0, 48.0),
        FINE => Kind::Linear(-100.0, 100.0),
        PITCH_RANDOM => Kind::Linear(0.0, 24.0),
        KEY_TRACK => Kind::Switch,
        GLIDE => Kind::Linear(0.0, 1000.0),
        FILTER_TYPE => Kind::Integer(0, 2),
        CUTOFF => Kind::Exponential(20.0, 20000.0),
        AZIMUTH => Kind::Linear(-180.0, 180.0),
        SPREAD => Kind::Linear(0.0, 180.0),
        ELEVATION => Kind::Linear(-90.0, 90.0),
        DISTANCE => Kind::Exponential(0.5, 30.0),
        ATTACK | DECAY | ENV2_ATTACK | ENV2_DECAY => Kind::Exponential(1.0, 5000.0),
        RELEASE | ENV2_RELEASE => Kind::Exponential(1.0, 8000.0),
        GAIN => Kind::Linear(-36.0, 12.0),
        VOICES => Kind::Integer(1, 16),
        MODE => Kind::Integer(0, 1),
        LFO1_RATE | LFO2_RATE => Kind::Exponential(0.02, 20.0),
        _ => Kind::Linear(0.0, 1.0)
    }
}

pub struct Params {
    values: [f64; COUNT],
    /// From 0 to 1.
    normals: [f64; COUNT],
    depths: [[f32; SOURCES]; COUNT],
    // a source other than the age reaches it
    modulated: [bool; COUNT],
    /// The age of the grains reaches a target.
    pub ages: bool
}

impl Params {
    pub fn set(&mut self, id: usize, value: ParamValue) {
        let (value, normal) = match kind(id) {
            Kind::Linear(min, max) => {
                let value = float_value(value, &Linear {min, max}) as f64;
                (value, (value - min as f64) / (max - min) as f64)
            }
            Kind::Exponential(min, max) => {
                let value = float_value(value, &Exponential {min, max}) as f64;
                (value, libm::log(value / min as f64) / libm::log(max as f64 / min as f64))
            }
            Kind::Integer(min, max) => {
                let value = int_value(value, &LinearInteger {min, max}) as f64;
                (value, (value - min as f64) / (max - min) as f64)
            }
            Kind::Switch => {
                let value = if bool_value(value) {1.0} else {0.0};
                (value, value)
            }
        };
        self.values[id] = value;
        self.normals[id] = normal;
    }

    pub fn set_depth(&mut self, id: usize, source: usize, depth: f32) {
        self.depths[id][source] = depth;
        self.modulated[id] = self.depths[id][..AGE].iter().any(|&depth| depth != 0.0);
        self.ages = self.depths.iter().any(|depths| depths[AGE] != 0.0);
    }

    pub fn get(&self, id: usize) -> f64 {self.values[id]}

    pub fn int(&self, id: usize) -> i32 {self.values[id] as i32}

    /// The value from 0 to 1 with its modulation.
    pub fn normal(&self, id: usize, sources: &Sources) -> f64 {
        let moved: f64 = self.depths[id][..AGE].iter().zip(sources).map(|(&depth, source)| depth as f64 * source).sum();
        (self.normals[id] + moved).clamp(0.0, 1.0)
    }

    pub fn modulated(&self, id: usize, sources: &Sources) -> f64 {
        if !self.modulated[id] {return self.values[id]}
        let normal = self.normal(id, sources);
        match kind(id) {
            Kind::Exponential(min, max) => min as f64 * libm::pow(max as f64 / min as f64, normal),
            Kind::Linear(min, max) => min as f64 + normal * (max - min) as f64,
            _ => self.values[id]
        }
    }

    pub fn age(&self, id: usize) -> f64 {self.depths[id][AGE] as f64}
}
