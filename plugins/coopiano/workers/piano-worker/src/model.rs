use crate::board::{self, Responses, Stereo};
use crate::fft::{fft, Complex};
use crate::key::{midi_to_freq, smooth, Key, Params, LONGITUDINAL_GAIN};
use crate::layout::*;
use crate::random::Random;
use std::alloc::{alloc_zeroed, handle_alloc_error, Layout};
use std::f64::consts::PI;

const PHANTOM_MAX: f64 = 4200.0;
const RATE: f64 = FS as f64;
const NOISE_SEED: u64 = 0x6e6f697365;

pub fn build(keys: &[Key]) -> Box<Model> {
    let layout = Layout::new::<Model>();
    // plain numbers only, zero is a valid value of every field
    let mut model: Box<Model> = unsafe {
        let pointer = alloc_zeroed(layout).cast::<Model>();
        if pointer.is_null() {handle_alloc_error(layout)}
        Box::from_raw(pointer)
    };
    let (mut modes_at, mut pairs_at) = (0, 0);
    for (index, key) in keys.iter().enumerate() {
        model.keys[index] = key_table(index, &key.params);
        for (string, strings) in key.strings.iter().enumerate() {
            let modes = string_modes(key, string);
            let parents: Vec<Parent> = modes.iter().filter(|mode| mode.w / (2.0 * PI) < 3500.0).copied().collect();
            let pairs = [
                phantoms(&key.params, &parents, |parent| (parent.w, parent.sigma_v)),
                phantoms(&key.params, &parents, |parent| (parent.horizontal, parent.sigma_h))
            ];
            debug_assert_eq!(modes.len(), strings.w.len());
            model.keys[index].strings[string] = StringTable {
                modes_at: modes_at as u32, modes: modes.len() as u32, parents: parents.len() as u32,
                pairs_at: [pairs_at as u32, (pairs_at + pairs[0].len()) as u32],
                pairs: [pairs[0].len() as u32, pairs[1].len() as u32]
            };
            for mode in &modes {
                model.modes[modes_at] = mode.table;
                modes_at += 1;
            }
            for pair in pairs.iter().flatten() {
                model.pairs[pairs_at] = *pair;
                pairs_at += 1;
            }
        }
        model.bank[index] = bank_key(&key.params);
    }
    noises(&mut model);
    let responses = board::responses();
    set_board(&mut model, &responses);
    let mut half = 1;
    while half < FFT_MAX {
        for index in 0..half {
            let angle = -PI * index as f64 / half as f64;
            model.twiddle_re[half + index] = angle.cos() as f32;
            model.twiddle_im[half + index] = angle.sin() as f32;
        }
        half *= 2;
    }
    model
}

fn register(key: &Params, midi: f64, scale: f64) -> f64 {
    smooth((key.f0 / midi_to_freq(midi)).log2() * scale)
}

fn key_table(index: usize, key: &Params) -> KeyTable {
    let empty = StringTable {modes_at: 0, modes: 0, parents: 0, pairs_at: [0; 2], pairs: [0; 2]};
    let position = (index as f64 / 87.0) * REGIONS as f64 - 0.5;
    let region = position.clamp(0.0, REGIONS as f64 - 1.0).floor();
    let treble_knock = register(key, 84.0, 1.0);
    KeyTable {
        strings: [empty; STRINGS],
        string_count: key.strings as u32,
        has_damper: key.has_damper as u32,
        region: region as u32,
        region_fraction: if region as usize + 1 < REGIONS {(position - region).clamp(0.0, 1.0) as f32} else {0.0},
        low_mid: (880.0 / key.f0).log2().clamp(0.0, 1.0) as f32,
        thump: (1.0 + 0.8 * treble_knock * (1.0 - register(key, 96.0, 1.0))) as f32,
        treble_knock: treble_knock as f32,
        body: register(key, 68.0, 1.5) as f32,
        felt: (0.0035 * (261.0 / key.f0).powf(0.3).clamp(0.5, 1.4)) as f32
    }
}

#[derive(Clone, Copy)]
struct Parent {
    table: Mode,
    w: f64,
    horizontal: f64,
    sigma_v: f64,
    sigma_h: f64
}

fn step(sigma: f64, w: f64) -> [f64; 2] {
    let radius = (-sigma / RATE).exp();
    [radius * (w / RATE).cos(), radius * (w / RATE).sin()]
}

fn damper_sigma(key: &Params) -> f64 {
    if key.has_damper {1000f64.ln() / (0.25 * (220.0 / key.f0).powf(0.3)).clamp(0.06, 0.45)} else {0.0}
}

fn damping(sigma: f64, damper: f64) -> f32 {
    -((sigma - sigma.max(damper)) / RATE).exp_m1() as f32
}

fn string_modes(key: &Key, string: usize) -> Vec<Parent> {
    let params = &key.params;
    let string = &key.strings[string];
    let damper = damper_sigma(params);
    let top_tail = register(params, 84.0, 2.0);
    let last_octave = register(params, 96.0, 1.0);
    let upper = register(params, 72.0, 3.0);
    let high = register(params, 76.0, 4.0);
    (0..string.w.len()).map(|n| {
        let (w, horizontal) = (string.w[n], string.horizontal[n]);
        let loss = upper * 0.6 * n.min(3) as f64;
        let sigma_h = string.sigma[n] * (1.0 - 0.45 * top_tail - 0.25 * last_octave) + loss;
        let prompt = params.fast_decay(string.sigma[n], w / (2.0 * PI)) + loss;
        let early = (if n == 0 {10.0} else {5.0 + 2.0 * n.min(3) as f64 + 3.0 * high}) * (1.0 + 0.6 * last_octave);
        let sigma_v = prompt + (if n == 0 {high} else {upper}) * (early - prompt).max(0.0);
        let tail = match n {0 => 1.0, 1 => 0.85 - 0.20 * high, _ => 0.75 - 0.25 * high};
        let aftersound = match n {0 => 0.35, 1 => 0.6, _ => 1.0};
        let share = HORIZONTAL_RATIO * aftersound * (1.0 + upper * (tail - 1.0));
        Parent {
            w, horizontal, sigma_v, sigma_h,
            table: Mode {
                step_v: step(sigma_v, w), step_h: step(sigma_h, horizontal),
                weight: string.bridge[n] as f32,
                sigma_v: sigma_v as f32, sigma_h: sigma_h as f32,
                inverse_v: (1.0 / w) as f32, inverse_h: (1.0 / horizontal) as f32,
                share_v: (1.0 / (1.0 + share)) as f32, share_h: (share / (1.0 + share)) as f32,
                damping_v: damping(sigma_v, damper), damping_h: damping(sigma_h, damper), unused: 0.0
            }
        }
    }).collect()
}

fn longitudinal_gain(f: f64, fundamental: f64) -> f64 {
    (1..).map(|number| number as f64 * fundamental).take_while(|mode| *mode < PHANTOM_MAX + 800.0).fold(1.0, |gain, mode| {
        let width = mode / 50.0;
        gain + 4.6 * width * width / ((f - mode) * (f - mode) + width * width)
    })
}

// full up to E2, 30 % at C3, nothing from G#3 on
fn longitudinal_register(f0: f64) -> f64 {
    if f0 <= midi_to_freq(40.0) {return 1.0}
    if f0 >= midi_to_freq(56.0) {return 0.0}
    let midi = 69.0 + 12.0 * (f0 / 440.0).log2();
    if midi <= 40.0 {1.0} else if midi < 48.0 {1.0 - 0.7 * smooth((midi - 40.0) / 8.0)} else {0.3 * (1.0 - smooth((midi - 48.0) / 8.0))}
}

// the sum frequencies of neighbouring partials
fn phantoms(key: &Params, parents: &[Parent], polarization: impl Fn(&Parent) -> (f64, f64)) -> Vec<Pair> {
    let register = longitudinal_register(key.f0);
    if register <= 0.0 {return vec![]}
    let damper = 2.0 * damper_sigma(key);
    let mut pairs = vec![];
    for first in 0..parents.len() {
        for second in first..parents.len().min(first + 4) {
            let ((w1, sigma1), (w2, sigma2)) = (polarization(&parents[first]), polarization(&parents[second]));
            let (w, sigma) = (w1 + w2, sigma1 + sigma2);
            let f = w / (2.0 * PI);
            if f > PHANTOM_MAX {break}
            let voicing = key.bridge_voicing(f) / (key.bridge_voicing(w1 / (2.0 * PI)) * key.bridge_voicing(w2 / (2.0 * PI)));
            pairs.push(Pair {
                step: step(sigma, w),
                excite: (LONGITUDINAL_GAIN * 0.55f64.powi((second - first) as i32) * voicing) as f32,
                resonate: longitudinal_gain(f, key.longitudinal) as f32,
                radiate: (register * (1.0 - 0.75 * smooth((f - 500.0) / 500.0))) as f32,
                damping: damping(sigma, damper),
                first: first as u16, second: second as u16, unused: 0
            });
        }
    }
    pairs
}

fn bank_key(key: &Params) -> BankKey {
    let zero = [0.0f32; BANK_MODES];
    let mut bank = BankKey {turn_re: zero, turn_im: zero, lift_re: zero, lift_im: zero, drive: zero};
    for index in 0..BANK_MODES {
        let partial = (index + 1) as f64;
        let f = partial * key.f0 * (1.0 + key.inharmonicity * partial * partial).sqrt();
        if f > 7000.0 {break}
        let sigma = 1000f64.ln() / key.t60.min(12.0) + key.loss * (f * f - key.f0 * key.f0);
        let open = (-sigma / RATE).exp();
        let angle = 2.0 * PI * f / RATE;
        let closed = (-sigma.max(1000f64.ln() / 0.18) / RATE).exp();
        bank.turn_re[index] = (closed * angle.cos() - 1.0) as f32;
        bank.turn_im[index] = (closed * angle.sin()) as f32;
        bank.lift_re[index] = ((open - closed) * angle.cos()) as f32;
        bank.lift_im[index] = ((open - closed) * angle.sin()) as f32;
        bank.drive[index] = (2.0 * (1.0 - open) / (partial * (1.0 + (f / 3500.0).powi(2)))) as f32;
    }
    bank
}

fn noises(model: &mut Model) {
    const RESONANCES: [(f64, f64); 5] = [(89.0, 1.0), (117.0, 0.65), (163.0, 0.32), (231.0, 0.20), (277.0, 0.28)];
    for (index, target) in model.knock.iter_mut().enumerate() {
        let t = index as f64 / RATE;
        let rise = 1.0 - (-t / 0.003).exp();
        let end = ((0.65 - t) / 0.04).clamp(0.0, 1.0);
        *target = RESONANCES.iter().map(|(f, weight)|
            weight * rise * rise * (-(8.0 + 0.01 * f) * t).exp() * (2.0 * PI * f * t).sin() * end * end).sum::<f64>() as f32;
    }
    for (index, target) in model.pulse.iter_mut().enumerate() {
        *target = (PI * index as f64 / THUMP as f64).sin().powi(2) as f32;
    }
    for (variant, noise) in model.noises.iter_mut().enumerate() {set_noise(noise, NOISE_SEED ^ variant as u64)}
}

fn set_noise(noise: &mut Noise, seed: u64) {
    let polar = |sum: f64| (-2.0 * sum.ln() / sum).sqrt();
    let mut random = Random::new(seed);
    let (mut a, mut b) = (0.0, 0.0);
    for (index, target) in noise.thump.iter_mut().enumerate() {
        a = 0.92 * a + 0.08 * random.normal(polar);
        b = 0.92 * b + 0.08 * a;
        *target = (3.4 * b * (PI * index as f64 / THUMP as f64).sin()) as f32;
    }
    let (mut low, mut last, mut high) = (0.0, 0.0, 0.0);
    for (index, target) in noise.scrape.iter_mut().enumerate() {
        let t = index as f64 / SCRAPE as f64;
        low = 0.45 * low + 0.55 * random.normal(polar);
        high = low - last + 0.93 * high;
        last = low;
        *target = (high * (-7.0 * t).exp() * (1.0 - (-40.0 * t).exp())) as f32;
    }
    let mut poles = [0.0; 3];
    for (index, target) in noise.treble.iter_mut().enumerate() {
        let t = index as f64 / RATE;
        let mut value = random.normal(polar);
        for pole in &mut poles {
            *pole = 0.8 * *pole + 0.2 * value;
            value = *pole;
        }
        *target = (11.0 * value * (1.0 - (-t / 0.0015).exp()) * (-t / 0.004).exp()) as f32;
    }
    random.restart_normal();
    let mut felt = 0.0;
    for (index, target) in noise.felt.iter_mut().enumerate() {
        let t = index as f64 / FELT as f64;
        felt = 0.85 * felt + 0.15 * random.normal(polar);
        *target = (felt * (-4.0 * t).exp() * (1.0 - (-25.0 * t).exp())) as f32;
    }
}

// a partition's spectrum, scaled for a transform without normalization
fn spectrum<const N: usize>(response: &Stereo, at: usize, block: usize, target: &mut Spectrum<N>) {
    let scale = 1.0 / (2 * block) as f64;
    let transform = |channel: &[f64]| -> Vec<Complex> {
        let mut values: Vec<Complex> = (0..2 * block)
            .map(|index| (if index < block {channel.get(at + index).copied().unwrap_or(0.0) * scale} else {0.0}, 0.0)).collect();
        fft(&mut values, false);
        values
    };
    let (left, right) = (transform(&response[0]), transform(&response[1]));
    for bin in 0..=block {
        target.left_re[bin] = left[bin].0 as f32;
        target.left_im[bin] = left[bin].1 as f32;
        target.right_re[bin] = right[bin].0 as f32;
        target.right_im[bin] = right[bin].1 as f32;
    }
}

fn set_board(model: &mut Model, responses: &Responses) {
    for (region, response) in responses.regions.iter().enumerate() {
        for channel in 0..2 {
            for tap in 0..BLOCK {model.heads[region][channel][BLOCK - 1 - tap] = response[channel][tap] as f32}
        }
        for part in 0..REGION_PARTS {spectrum(response, (part + 1) * BLOCK, BLOCK, &mut model.near[region][part])}
    }
    for part in 0..FAR_PARTS {spectrum(&responses.tail, (part + 2) * FAR_BLOCK, FAR_BLOCK, &mut model.far[part])}
}
