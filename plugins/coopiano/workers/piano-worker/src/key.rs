use crate::layout::{FIRST_KEY, KEYS};
use crate::random::Random;
use std::f64::consts::PI;
use std::sync::OnceLock;

// coopiano's default voicing
pub const HAMMER_VELOCITY: f64 = 6.0;
pub const HAMMER_EXPONENT: f64 = 1.8;
pub const LONGITUDINAL_GAIN: f64 = 0.22;
const HAMMER_STIFFNESS: f64 = 0.90;
const HAMMER_MASS: f64 = 1.3;
const FELT_WIDTH: f64 = 1.4;
const DECAY: f64 = 1.10;
const INHARMONICITY: f64 = 0.85;
const UNISON_DETUNE: f64 = 0.35;
const FAST_DECAY: f64 = 0.95;
const TREBLE_DECAY: f64 = 0.38;
const TREBLE_UNISON: f64 = 0.875;
const MID_GAIN_DB: f64 = -1.5;
const MID_FREQUENCY: f64 = 1200.0;
const MID_WIDTH: f64 = 0.9;
const FREQUENCY_LIMIT: f64 = 17_500.0;

pub fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

// with the Railsback stretch: the bass flat, the treble sharp
pub fn midi_to_freq(midi: f64) -> f64 {
    let x = (midi - 69.0) / if midi < 69.0 {48.0} else {39.0};
    let cents = 14.0 * x * x * x + 16.0 * x.powi(7);
    440.0 * 2f64.powf((midi - 69.0 + cents / 100.0) / 12.0)
}

fn interpolate(midi: f64, points: &[(f64, f64)]) -> f64 {
    if midi <= points[0].0 {return points[0].1}
    for pair in points.windows(2) {
        let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
        if midi <= x1 {return y0 * (y1 / y0).powf((midi - x0) / (x1 - x0))}
    }
    points[points.len() - 1].1
}

pub struct Params {
    pub f0: f64,
    pub length: f64,
    pub tension: f64,
    pub string_mass: f64,
    pub inharmonicity: f64,
    pub strike_position: f64,
    pub t60: f64,
    pub loss: f64,
    pub hammer_mass: f64,
    pub stiffness: f64,
    pub felt_exponent: f64,
    pub fast_ratio: f64,
    pub detune: f64,
    pub longitudinal: f64,
    pub felt_width: f64,
    pub level: f64,
    pub strings: usize,
    pub has_damper: bool
}

impl Params {
    fn new(midi: f64) -> Self {
        let f0 = midi_to_freq(midi);
        let length = interpolate(midi, &[(21.0, 1.92), (36.0, 1.30), (48.0, 0.92), (60.0, 0.65), (69.0, 0.41), (84.0, 0.185), (108.0, 0.052)]);
        let tension = if midi < 40.0 {760.0} else {700.0};
        let speed = 2.0 * length * f0;
        let inharmonicity = (7.0e-4 * (f0 / 440.0).powf(1.4) + 1.0e-4 * (55.0 / f0).clamp(0.0, 2.2)) * INHARMONICITY;
        let treble_decay = if midi >= 90.0 {TREBLE_DECAY} else {1.0 + (TREBLE_DECAY - 1.0) * smooth((midi - 84.0) / 6.0)};
        let t60 = interpolate(midi, &[(21.0, 58.0), (45.0, 48.0), (57.0, 35.0), (69.0, 24.0), (81.0, 14.0), (84.0, 10.0), (96.0, 4.2), (108.0, 1.2)]);
        let loss = 1.0e-7 * interpolate(midi, &[(21.0, 3.0), (33.0, 2.5), (44.0, 1.6), (52.0, 1.0), (60.0, 0.6), (72.0, 0.5), (108.0, 0.5)]);
        // the hammer: heavy and soft in the bass, light and hard in the treble
        let t = ((midi - 21.0) / 87.0).clamp(0.0, 1.0);
        let treble = (midi - 72.0).clamp(0.0, 36.0);
        let treble = if treble < 3.0 {treble * treble / 6.0} else {treble - 1.5};
        let gentle = smooth((midi - 84.0) / 12.0);
        let stiffness = 10f64.powf(10.70 + 2.15 * t) * 10f64.powf(4.0 * treble / 34.5) * 10f64.powf(-0.4 * gentle) * HAMMER_STIFFNESS;
        let octaves = ((midi - 72.0) / 12.0).clamp(0.0, 3.0);
        let level_db = if octaves <= 1.0 {-3.0 * octaves * octaves} else {3.0 - 6.0 * octaves};
        let trim = smooth((midi - 84.0) / 24.0);
        let fast_ratio = interpolate(midi, &[(21.0, 7.0), (69.0, 6.5), (84.0, 3.0), (96.0, 2.0), (108.0, 1.5)]);
        let detune = (620.0 / f0).clamp(0.30, 1.0) * UNISON_DETUNE;
        let wound = interpolate(midi, &[(21.0, 0.75), (33.0, 0.79), (41.0, 0.86), (47.0, 1.0), (108.0, 1.0)]);
        Self {
            f0, length, tension, inharmonicity,
            string_mass: tension / (speed * speed) * length,
            strike_position: interpolate(midi, &[(21.0, 0.125), (60.0, 0.118), (84.0, 0.10), (108.0, 0.065)]),
            t60: t60 * treble_decay * DECAY,
            loss,
            hammer_mass: (11.0 - 7.0 * t) * 1e-3 * HAMMER_MASS,
            stiffness,
            felt_exponent: 2.85 + 0.85 * t,
            fast_ratio: (fast_ratio * FAST_DECAY).max(1.0),
            detune: detune + smooth((midi - 79.0) / 5.0) * (TREBLE_UNISON - detune).max(0.0),
            longitudinal: 5100.0 * wound / (2.0 * length),
            felt_width: interpolate(midi, &[(21.0, 0.013), (60.0, 0.010), (84.0, 0.007), (108.0, 0.004)]) * FELT_WIDTH,
            level: 10f64.powf((level_db - 2.0 * trim + 1.0 * gentle) / 20.0),
            strings: if midi < 31.0 {1} else if midi < 41.0 {2} else {3},
            has_damper: f0 < 1400.0
        }
    }

    pub fn slow_sigma(&self) -> f64 {1000f64.ln() / self.t60}

    // the prompt stage's decay, following the board's admittance at the partial
    pub fn fast_decay(&self, slow_sigma: f64, frequency: f64) -> f64 {
        let base = self.slow_sigma();
        let bridge = BridgeAdmittance::get();
        let ratio = if frequency < BridgeAdmittance::MAX {
            (3.0 * bridge.real_at(frequency) / BridgeAdmittance::MEAN).clamp(0.1, 8.0)
        } else {1.0};
        base * self.fast_ratio * ratio + (slow_sigma - base).max(0.0) * self.fast_ratio.sqrt()
    }

    // the empirical register dependent bridge voicing
    pub fn bridge_voicing(&self, frequency: f64) -> f64 {
        const FREQUENCIES: [f64; 9] = [250.0, 400.0, 600.0, 900.0, 1250.0, 1700.0, 2200.0, 3000.0, 4000.0];
        const DECIBELS: [f64; 9] = [0.0, 1.0, 1.0, 2.0, 2.0, 8.0, 3.0, 0.0, 0.0];
        let db = if frequency > FREQUENCIES[0] && frequency < FREQUENCIES[8] {
            let index = (1..9).find(|index| frequency <= FREQUENCIES[*index]).unwrap_or(8) - 1;
            let t = (frequency / FREQUENCIES[index]).ln() / (FREQUENCIES[index + 1] / FREQUENCIES[index]).ln();
            DECIBELS[index] + t * (DECIBELS[index + 1] - DECIBELS[index])
        } else {0.0};
        let strength = ((523.25 / self.f0).ln() / (523.25f64 / 440.0).ln()).clamp(0.0, 1.0);
        let bass = smooth((midi_to_freq(56.0) / self.f0).log2() / (16.0 / 12.0));
        let low = smooth((400.0 / frequency).log2() / (400.0f64 / 150.0).log2());
        let mid = (-0.5 * ((frequency / 850.0).log2() / 0.7).powi(2)).exp();
        let shaped = strength * db * (1.0 - bass) + bass * (6.0 * low - 4.0 * mid)
            + MID_GAIN_DB * (-0.5 * ((frequency / MID_FREQUENCY).log2() / MID_WIDTH).powi(2)).exp();
        10f64.powf(shaped / 20.0) * self.level
    }

    fn treble_tilt(&self, frequency: f64) -> f64 {
        let register = smooth((self.f0 / midi_to_freq(79.0)).log2() * 12.0 / 5.0);
        let octaves = (frequency / (1.4 * self.f0)).log2();
        if register <= 0.0 || octaves <= 0.0 {1.0} else {10f64.powf(-register * (12.0 * octaves).min(18.0) / 20.0)}
    }
}

// The soundboard's driving point admittance at the bridge, per Hz, as a sum of random modes
struct BridgeAdmittance {
    re: Vec<f64>,
    im: Vec<f64>
}

impl BridgeAdmittance {
    const MAX: f64 = 12_000.0;
    const MEAN: f64 = 1.5e-3;

    fn get() -> &'static Self {
        static TABLE: OnceLock<BridgeAdmittance> = OnceLock::new();
        TABLE.get_or_init(Self::new)
    }

    fn new() -> Self {
        let mut random = Random::new(0x6272696467655a);
        let mut modes: Vec<(f64, f64, f64)> = Vec::new();
        let mut frequency = 55.0;
        while frequency < Self::MAX * 1.2 {
            let power = -random.uniform(0.0, 1.0).max(1e-6).ln();
            modes.push((2.0 * PI * frequency, PI * 0.03 * frequency, power));
            frequency += 15.0 * (0.6 + 0.8 * random.uniform(0.0, 1.0));
        }
        let (mut re, mut im) = (vec![0.0; Self::MAX as usize + 1], vec![0.0; Self::MAX as usize + 1]);
        for index in 1..re.len() {
            let w = 2.0 * PI * index as f64;
            let trend = 1.0 / (1.0 + index as f64 / 400.0);
            let (mut real, mut imaginary) = (0.0, 0.0);
            for (mode, sigma, power) in &modes {
                // i w power / (mode^2 - w^2 + 2 i sigma w)
                let (a, b) = (mode * mode - w * w, 2.0 * sigma * w);
                let scale = w * power / (a * a + b * b);
                real += b * scale;
                imaginary += a * scale;
            }
            re[index] = real * trend;
            im[index] = imaginary * trend;
        }
        let scale = Self::MEAN / (re[150..=300].iter().sum::<f64>() / 151.0);
        re.iter_mut().chain(im.iter_mut()).for_each(|value| *value *= scale);
        Self {re, im}
    }

    fn at(table: &[f64], frequency: f64) -> f64 {
        let index = frequency as usize;
        table[index] + (frequency - frequency.floor()) * (table[index + 1] - table[index])
    }

    fn real_at(&self, frequency: f64) -> f64 {Self::at(&self.re, frequency)}
    fn imaginary_at(&self, frequency: f64) -> f64 {Self::at(&self.im, frequency)}
}

pub struct StringModes {
    pub w: Vec<f64>, // angular frequency
    pub horizontal: Vec<f64>, // the second polarization's
    pub sigma: Vec<f64>,
    pub drive: Vec<f64>, // force coupling at the strike point
    pub shape: Vec<f64>, // displacement at the strike point
    pub bridge: Vec<f64> // force on the bridge
}

impl StringModes {
    fn new(key: &Params, detune_cents: f64) -> Self {
        let f0 = key.f0 * 2f64.powf(detune_cents / 1200.0);
        let impedance = (key.tension * key.string_mass / key.length).sqrt();
        let admittance = BridgeAdmittance::get();
        let mut string = Self {w: vec![], horizontal: vec![], sigma: vec![], drive: vec![], shape: vec![], bridge: vec![]};
        for number in 1..=600 {
            let n = number as f64;
            let stretched = n * f0 * (1.0 + key.inharmonicity * n * n).sqrt();
            if stretched > FREQUENCY_LIMIT {break}
            let sigma = key.slow_sigma() + key.loss * (stretched * stretched - f0 * f0) / (1.0 + stretched / 2500.0)
                + 0.8 * (stretched / 4000.0).powi(3);
            let frequency = if stretched < BridgeAdmittance::MAX {
                stretched + f0 * impedance * admittance.imaginary_at(stretched) / PI
            } else {stretched};
            let width = (-0.5 * (n * PI * key.felt_width / key.length).powi(2)).exp();
            let shape = (n * PI * key.strike_position).sin() * width;
            let sign = if number & 1 == 1 {-1.0} else {1.0};
            string.w.push(2.0 * PI * frequency);
            string.sigma.push(sigma);
            string.shape.push(shape);
            string.drive.push(2.0 / key.string_mass * shape);
            string.bridge.push(key.tension * (n * PI / key.length) * sign * key.bridge_voicing(frequency) * key.treble_tilt(frequency));
        }
        string
    }
}

pub struct Key {
    pub params: Params,
    pub strings: Vec<StringModes>
}

impl Key {
    fn new(midi: f64) -> Self {
        const DETUNE: [f64; 3] = [-1.15, 0.1, 0.7];
        let params = Params::new(midi);
        let mut random = Random::new(0x7069616e6f ^ (params.f0 * 1048576.0).round() as u64);
        let mut strings: Vec<StringModes> = (0..params.strings).map(|index| {
            let cents = if params.strings == 1 {0.0} else {DETUNE[index] * params.detune * (0.8 + 0.4 * random.uniform(-1.0, 1.0))};
            StringModes::new(&params, cents)
        }).collect();
        for string in &mut strings {
            string.horizontal = string.w.iter().map(|w| w * (1.0 + 2.5e-6 * (1.0 + 0.8 * random.uniform(-1.0, 1.0)))).collect();
        }
        Self {params, strings}
    }
}

pub fn all() -> Vec<Key> {
    (0..KEYS).map(|key| Key::new((FIRST_KEY + key) as f64)).collect()
}
