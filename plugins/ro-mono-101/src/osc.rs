//! From the CPU's voltages to the source mixer (core/osc.cpp, core/osc_circuit.cpp): portamento, bender, the CEM3340 with
//! its saw and pulse, the 4013 sub-oscillator, the noise and the waveform switch of the MODULATOR.

use core::f64::consts::{LN_2, PI};

use crate::circuit::{junction, op_amp, taper, wiper, LfoWave, Lines, Modulator, PortamentoMode, PwmSource, Source, SubMode, BUS,
                     DIODE_IS, DIODE_N, POT, V14, V15, VT};
use crate::fast::{exp, ln, sqrt, tanh};
use crate::voice::{Controls, Performance};

// how the original's "real unit" is trimmed
const TUNE_HERTZ: f64 = 440.0; // at a KCV of 4.75 V, RANGE 0 and TUNE in the centre
const VCO_DELAY: f64 = 1.1e-6;
const PW_FULL: f64 = 5.0;
const PORTAMENTO_SECONDS: f64 = 0.78;
const LEVER_VOLTS: f64 = 1.48;
const NOISE_RMS: f64 = 0.98;
const NOISE_CORNER: f64 = 1150.0;

const R109: f64 = 150e3;
const R110: f64 = 680e3;
const R111: f64 = 470e3;
const R112: f64 = 820e3;
const MAX_HERTZ: f64 = 57e3;

fn pole(seconds: f64, tau: f64) -> f64 {1.0 - exp(-seconds / tau)}

struct Portamento {
    step: f64,
    volts: f64, // C10
    c11: f64,
    node: f64,
    track: f64,
    glide: f64,
    mode: PortamentoMode,
    shorting: bool,
    last_gate: bool,
    busy: u32
}

impl Portamento {
    const CAPACITY: f64 = 0.33e-6 * PORTAMENTO_SECONDS / (2e6 * 0.33e-6);
    const TRACK: f64 = 2e6;
    const END: f64 = 0.005;

    fn new(step: f64) -> Self {
        Self {
            step, volts: 0.0, c11: 0.0, node: 0.0, track: 1.0, glide: 1.0, mode: PortamentoMode::Off, shorting: false,
            last_gate: false, busy: (0.01 / step) as u32
        }
    }

    fn set(&mut self, knob: f64, mode: PortamentoMode) {
        self.track = Self::TRACK * (Self::END + (1.0 - Self::END) * taper(knob));
        self.glide = pole(self.step, self.track * Self::CAPACITY);
        if mode != self.mode {self.busy = (0.01 / self.step) as u32}
        self.mode = mode;
    }

    fn jump(&mut self, volts: f64) {
        self.volts = volts;
        self.c11 = 0.0;
        self.node = 0.0;
        self.busy = (0.01 / self.step) as u32;
    }

    #[inline(always)]
    fn next(&mut self, kcv: f64, gate: bool) -> f64 {
        const R15: f64 = 47e3;
        const C11: f64 = 4.7e-9;
        const R16: f64 = 220e3;
        const R23: f64 = 100e3;
        let resistance = R15 + self.step / C11;
        let source = (if gate {12.0} else {0.0}) - self.c11;
        if gate != self.last_gate {
            self.busy = (0.01 / self.step) as u32;
            self.last_gate = gate;
        }
        if self.mode == PortamentoMode::Auto {
            if self.busy > 0 {
                // TR5's base: it shorts the pot for a moment after the gate opens
                const IS: f64 = 3.3e-14;
                const BETA: f64 = 300.0;
                const MOST: f64 = (V14 - 0.6) / 100e3;
                const NVT: f64 = DIODE_N * VT;
                let mut node = self.node;
                for _ in 0..8 {
                    let base = exp(node.min(0.9) / VT);
                    let diode = exp((-node).min(0.9) / NVT);
                    let saturated = IS * base > MOST;
                    let current = IS / BETA * (base - 1.0) + if saturated {IS * base - MOST} else {0.0};
                    let slope = IS / BETA * base / VT + if saturated {IS * base / VT} else {0.0};
                    let f = (source - node) / resistance - node / R16 - node / R23 - current + DIODE_IS * (diode - 1.0);
                    let df = -1.0 / resistance - 1.0 / R16 - 1.0 / R23 - slope - DIODE_IS * diode / NVT;
                    node = (node - f / df).clamp(-1.0, 0.8);
                }
                self.node = node;
                self.shorting = IS * exp(node / VT) > 30e-6;
                self.busy -= 1;
            }
        } else {
            self.node = source / resistance / (1.0 / resistance + 1.0 / R16);
            self.shorting = false;
        }
        self.c11 += self.step / C11 * (source - self.node) / resistance;
        if self.mode != PortamentoMode::Off && !self.shorting {
            self.volts += (kcv - self.volts) * self.glide;
            return self.volts;
        }
        // TR1, a FET as a switch of limited current. One step of a sample stays well inside its time constant
        const BETA: f64 = 1e-3;
        let across = (kcv - self.volts).abs();
        let overdrive = 1.0 + if kcv > self.volts {across.min(0.6)} else {0.0};
        let current = if across < overdrive {
            BETA * (2.0 * overdrive * across - across * across)
        } else {
            BETA * overdrive * overdrive * (1.0 + 0.01 * (across - overdrive))
        };
        let total = (if kcv > self.volts {current} else {-current}) + (kcv - self.volts) / self.track;
        self.volts += self.step * total / Self::CAPACITY;
        self.volts
    }
}

struct Bend {
    pitch: f64, // IC3a
    vcf: Source,
    vcf_lfo: Source
}

struct Bender {
    step: f64,
    release: f64,
    c9: f64,
    lever: f64,
    pushed: bool,
    to_vco: f64,
    to_vcf: f64,
    lfo: f64
}

impl Bender {
    const C9: f64 = 0.47e-6;
    const OFFSET: f64 = (V15 / 68e3 + BUS / 22e3) / (1.0 / 68e3 + 1.0 / 22e3); // the trim that puts the sine on the bus

    fn new(step: f64) -> Self {
        Self {step, release: exp(-step / (100.0 * Self::C9)), c9: 0.0, lever: 0.0, pushed: false, to_vco: 0.0, to_vcf: 0.0, lfo: 0.0}
    }

    #[inline(always)]
    fn next(&mut self, triangle: f64, vco_mod: Source) -> Bend {
        const VBE: f64 = 0.58;
        const TOP: f64 = BUS - 0.51 - 0.03;
        const BETA: f64 = 250.0;
        const R25: f64 = 68e3;
        const R22: f64 = 1e6;
        if self.pushed {
            let emitter = self.c9 - VBE;
            if emitter >= TOP {
                self.c9 = TOP + VBE
            } else {
                let base = emitter.max(0.0) / (R25 * (BETA + 1.0));
                self.c9 += self.step / Self::C9 * ((V14 - self.c9) / R22 - base);
            }
        } else {
            self.c9 *= self.release;
            if self.c9 < 1e-30 {self.c9 = 0.0}
        }
        let emitter = (self.c9 - VBE).min(TOP);
        let tail = if emitter >= TOP && self.pushed {
            (TOP / R25 - (V14 - self.c9) / R22).max(0.0)
        } else {
            BETA / (BETA + 1.0) * emitter.max(0.0) / R25
        };
        // TR2 rounds the triangle to a sine
        let shaped = if tail != 0.0 {tanh((triangle - BUS) * 2.2e3 / (100e3 + 2.2e3) / (2.0 * VT))} else {0.0};
        let first = tail * 0.5 * (1.0 + shaped);
        let second = tail - first;
        let pin3 = (V15 / 68e3 + BUS / 22e3 + Self::OFFSET / 470e3 - first) / (1.0 / 68e3 + 1.0 / 22e3 + 1.0 / 470e3);
        let sine = (BUS - 22e3 * (first - second) + 22e3 / 470e3 * (Self::OFFSET - pin3)).clamp(-3.5, V14 - 1.5);
        let lfo = wiper(sine, 0.0, BUS, self.lfo);
        let lever = op_amp(BUS + self.lever, 0.0, V14);
        let current = vco_mod.into(BUS, 150e3) + lfo.into(BUS, 150e3) + wiper(lever, 0.0, BUS, self.to_vco).into(BUS, 100e3);
        Bend {pitch: op_amp(BUS - 100e3 * current, 0.0, V14), vcf: wiper(lever, 0.0, BUS, self.to_vcf), vcf_lfo: lfo}
    }
}

/// IC12b, which adds TUNE to the bender's sum
struct PitchMixer {
    coefficient: f64,
    state: f64
}

impl PitchMixer {
    fn new(step: f64) -> Self {Self {coefficient: pole(step, 100e3 * 680e-12), state: 0.0}}

    fn target(bend: f64, tune: Source) -> f64 {-100e3 * ((bend - BUS) / 100e3 + (tune.volts - BUS) / (4.7e6 + tune.ohms))}

    #[inline(always)]
    fn next(&mut self, bend: f64, tune: Source) -> f64 {
        self.state += (Self::target(bend, tune) - self.state) * self.coefficient;
        op_amp(BUS + self.state, 0.0, V14)
    }
}

/// the CEM3340's exponential converter
struct Converter {
    trim: f64, // VR7
    ideal: f64,
    last: f64
}

impl Converter {
    const RT: f64 = 5.6e3;
    const RZ: f64 = 28e3;
    const RS: f64 = 3.0 * LN_2 * Self::RT / (22.0 * Self::RZ * 10e-6);
    const R108: f64 = 470e3;

    fn new() -> Self {
        let mut converter = Self {trim: 0.0, ideal: 0.0, last: -1.0};
        // the service notes' trim
        let tuned = BUS + PitchMixer::target(BUS, wiper(BUS, 0.0, 0.0, 0.5));
        let ideal = TUNE_HERTZ / (1.0 - VCO_DELAY * TUNE_HERTZ);
        let current = (ln(ideal / 1000.0) + 22.0 * Self::RS / Self::RT) * 3.0 * Self::RT / (22.0 * Self::RS * Self::RZ);
        converter.trim = ((current - converter.current(4.75, 0.0, tuned, ideal)) * Self::R108).clamp(-5.0, 0.0);
        converter
    }

    #[inline(always)]
    fn current(&self, cv: f64, range: f64, mixer: f64, ideal: f64) -> f64 {
        const C: f64 = 1e-9;
        let feedback = ideal * 2.0 * V15 * C / 3.0 / 4.0 * 10e3 / 1.5e6;
        cv / 100e3 + range / 100e3 + mixer / 100e3 + self.trim / Self::R108 + feedback
    }

    #[inline(always)]
    fn next(&mut self, cv: f64, range: f64, mixer: f64, limit: f64) -> f64 {
        let current = self.current(cv, range, mixer, self.ideal);
        if current != self.last {
            self.last = current;
            self.ideal = 1000.0 * exp(-22.0 * Self::RS / Self::RT * (1.0 - current.max(0.0) * Self::RZ / 3.0));
        }
        (self.ideal / (1.0 + VCO_DELAY * self.ideal)).min(limit)
    }
}

/// PULSE WIDTH: the switch, the slider, TR25 and C37
struct Width {
    lower: f64, // R94 and the trim VR4
    coefficient: f64,
    drop: f64,
    pin5: f64
}

impl Width {
    const R96: f64 = 100e3;

    fn new(step: f64) -> Self {
        // trimmed for a square at PULSE WIDTH 0
        let half = 0.5 * PW_FULL;
        let mut lower = 128e3;
        for _ in 0..5 {
            let emitter = BUS - junction((BUS - 0.55) / (Self::R96 + lower));
            lower = Self::R96 * half / (emitter - half);
        }
        let lower = 100e3 + (lower - 100e3).clamp(0.0, 50e3);
        let tau = 10e-9 * Self::R96 * lower / (Self::R96 + lower);
        Self {lower, coefficient: pole(step, tau), drop: 0.55, pin5: 2.5}
    }

    #[inline(always)]
    fn target(&mut self, source: PwmSource, slider: f64, triangle: f64, envelope: f64) -> f64 {
        const G: f64 = 1.0 / 82e3 + 1.0 / 150e3;
        let top = match source {
            PwmSource::Lfo => Source::new((triangle / 82e3 + V14 / 150e3) / G, 1.0 / G),
            PwmSource::Manual => Source::new(V14, 120e3),
            PwmSource::Envelope => Source::new(envelope, 18e3)
        };
        let base = wiper(top.volts, top.ohms, BUS, slider).volts;
        let emitter = (base - junction((base - self.drop).max(0.0) / (Self::R96 + self.lower))).max(0.0);
        self.drop = if base - emitter > 0.3 {base - emitter} else {0.55};
        emitter * self.lower / (Self::R96 + self.lower)
    }

    /// the phase above which the pulse is high
    #[inline(always)]
    fn next(&mut self, source: PwmSource, slider: f64, triangle: f64, envelope: f64) -> f64 {
        self.pin5 += (self.target(source, slider, triangle, envelope) - self.pin5) * self.coefficient;
        self.pin5 / PW_FULL
    }
}

/// S2, the waveform switch of the MODULATOR, with IC18a behind it
pub mod switch {
    use super::{LfoWave, BUS, V14, V15};

    pub const SATURATED: f64 = 0.02;
    const R188: f64 = 100e3;

    /// what hangs on the switch moves the comparator's upper threshold and with it the rate
    pub fn threshold(wave: LfoWave) -> f64 {
        let (mut g, mut current) = (1.0 / 100e3 + 1.0 / 220e3, V15 / 100e3 + 0.62 / 220e3);
        if wave != LfoWave::Noise {
            g += 1.0 / 200e3;
            current += BUS / 200e3;
        }
        current / g
    }

    #[inline(always)]
    pub fn triangle(volts: f64) -> f64 {(volts * R188 + BUS * 47e3) / (47e3 + R188)}

    pub fn square(high: bool) -> f64 {
        let node = if high {SATURATED} else {threshold(LfoWave::Square)};
        BUS + (node - BUS) * R188 / (100e3 + R188)
    }

    #[inline(always)]
    pub fn random(code: f64) -> f64 {BUS + ((2.0 * code / 12.0).min(V14 - 1.5) - BUS) * R188 / (33e3 + R188)}
}

/// TR23's noise with its filters. The seed is fixed, every start sounds the same.
struct Noise {
    seed: [u64; 2],
    spare: Option<f64>,
    sigma: f64,
    a1: f64,
    b0: f64,
    b1: f64,
    a: f64,
    low: f64,
    shelf: f64,
    // as the waveform switch passes it on
    high: f64,
    last: f64,
    out: f64,
    high_coefficient: f64,
    low_coefficient: f64
}

impl Noise {
    const SEED: [u64; 2] = [0x9e37_79b9_7f4a_7c15, 0xbf58_476d_1ce4_e5b9];

    fn new(rate: f64) -> Self {
        let a1 = exp(-2.0 * PI * NOISE_CORNER / rate);
        let gain = 1.0 + 220e3 / 10e3;
        let k = 1.0 / libm::tan(1.0 / (220e3 * 240e-12) / (2.0 * rate));
        let (b0, b1, a) = ((gain + k) / (1.0 + k), (gain - k) / (1.0 + k), (1.0 - k) / (1.0 + k));
        // the level the filters leave of white noise
        const POINTS: usize = 4096;
        let mut sum = 0.0;
        for index in 0..POINTS {
            let (sin, cos) = libm::sincos(PI * (index as f64 + 0.5) / POINTS as f64);
            let square = |x: f64| x * x;
            let low = square(1.0 - a1) / (square(1.0 - a1 * cos) + square(a1 * sin));
            sum += low * (square(b0 + b1 * cos) + square(b1 * sin)) / (square(1.0 + a * cos) + square(a * sin));
        }
        Self {
            seed: Self::SEED, spare: None, sigma: NOISE_RMS / sqrt(sum / POINTS as f64), a1, b0, b1, a, low: 0.0, shelf: 0.0,
            high: 0.0, last: BUS, out: BUS,
            high_coefficient: exp(-1.0 / rate / (10e-6 * Self::LOAD)),
            low_coefficient: pole(1.0 / rate, 1e3 * 100e3 / (1e3 + 100e3) * 10e-9)
        }
    }

    const LOAD: f64 = 1.0 / (1.0 / 100e3 + 1.0 / 2.2e6 + 1.0 / (1e3 + 100e3));

    fn reset(&mut self) {
        self.seed = Self::SEED;
        self.spare = None;
        (self.low, self.shelf, self.high, self.last, self.out) = (0.0, 0.0, 0.0, BUS, BUS);
    }

    #[inline(always)]
    fn uniform(&mut self) -> f64 {
        let [mut first, second] = self.seed;
        first ^= first << 23;
        let next = first ^ second ^ (first >> 17) ^ (second >> 26);
        self.seed = [second, next];
        (next.wrapping_add(second) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    #[inline(always)]
    fn gaussian(&mut self) -> f64 {
        if let Some(spare) = self.spare.take() {return spare}
        let radius = sqrt(-2.0 * ln(self.uniform().max(1e-300)));
        let (sin, cos) = libm::sincos(2.0 * PI * self.uniform());
        self.spare = Some(radius * sin);
        radius * cos
    }

    #[inline(always)]
    fn next(&mut self) -> f64 {
        let white = self.gaussian() * self.sigma;
        let before = self.low;
        self.low = (1.0 - self.a1) * white + self.a1 * self.low;
        self.shelf = self.b0 * self.low + self.b1 * before - self.a * self.shelf;
        BUS + self.shelf
    }

    #[inline(always)]
    fn as_modulator(&mut self, noise: f64) -> f64 {
        const REST: f64 = (BUS / 100e3 + BUS / (1e3 + 100e3)) * Noise::LOAD;
        self.high = self.high_coefficient * (self.high + noise - self.last);
        self.last = noise;
        let target = ((REST + self.high) * 100e3 + BUS * 1e3) / (1e3 + 100e3);
        self.out += (target - self.out) * self.low_coefficient;
        self.out
    }
}

/// steps with the corners of a cubic B-spline, two samples late
struct Blep {
    buffer: [f64; 4],
    position: usize
}

impl Blep {
    fn new(level: f64) -> Self {Self {buffer: [level, level, 0.0, 0.0], position: 0}}

    #[inline(always)]
    fn step(&mut self, height: f64, fraction: f64) {
        // the spline's integral less the step, at -1 - f, -f, 1 - f and 2 - f
        let outer = |u: f64| u * u * u * u / 24.0;
        let inner = |x: f64| 1.0 / 24.0 + (4.0 * x - 2.0 * x * x * x - 0.75 * x * x * x * x + 2.75) / 6.0;
        let residuals = [outer(1.0 - fraction), inner(-fraction), -inner(fraction - 1.0), -outer(fraction)];
        for (offset, residual) in residuals.into_iter().enumerate() {self.buffer[(self.position + offset) & 3] += height * residual}
    }

    #[inline(always)]
    fn push(&mut self, value: f64) -> f64 {
        self.buffer[(self.position + 2) & 3] += value;
        let out = self.buffer[self.position & 3];
        self.buffer[self.position & 3] = 0.0;
        self.position = (self.position + 1) & 3;
        out
    }
}

/// what the source mixer makes of the sliders
struct Mixer {
    saw: f64,
    pulse: [f64; 2],
    sub: [f64; 4], // by the first and twice the second flip-flop
    noise: f64,
    // the conductances of the four and the resistance of all
    saw_g: f64,
    pulse_g: f64,
    sub_g: f64,
    noise_g: f64,
    ohms: f64
}

impl Mixer {
    fn new(controls: &Controls) -> Self {
        let linear = |k: f64| k * (1.0 - k) * POT;
        // the same current out of one resistance
        let same = |source: Source, series: f64, ohms: f64| BUS + (source.volts - BUS) * ohms / (series + source.ohms);
        let pulse = [Source::new(0.01, 20.0), Source::new(V14, 68e3)].map(|top| wiper(top.volts, top.ohms, BUS, controls.pulse_level));
        let pulse_ohms = R110 + 0.5 * (pulse[0].ohms + pulse[1].ohms);
        let sub = [0, 1, 2, 3].map(|state| {
            let top = Self::sub_top(controls.sub_mode, state & 1 != 0, state & 2 != 0);
            wiper(top.volts, top.ohms, 0.0, controls.sub_level)
        });
        let sub_ohms = R112 + sub.iter().map(|source| source.ohms).sum::<f64>() / 4.0;
        let [saw_g, pulse_g, sub_g, noise_g] =
            [R111 + linear(controls.saw_level), pulse_ohms, sub_ohms, R109 + linear(controls.noise_level)].map(|ohms| 1.0 / ohms);
        Self {
            saw: controls.saw_level, pulse: pulse.map(|source| same(source, R110, pulse_ohms)),
            sub: sub.map(|source| same(source, R112, sub_ohms)), noise: controls.noise_level,
            saw_g, pulse_g, sub_g, noise_g, ohms: 1.0 / (saw_g + pulse_g + sub_g + noise_g)
        }
    }

    fn sub_top(mode: SubMode, first: bool, second: bool) -> Source {
        let high = |on: bool| Source::new(if on {V14} else {0.0}, 47e3);
        match mode {
            SubMode::Octave => high(first),
            SubMode::TwoOctaves => high(second),
            SubMode::TwoOctavesPulse => {
                // both flip-flops over a diode each
                let count = first as u32 + second as u32;
                if count == 0 {return Source::NONE}
                let ohms = 47e3 / count as f64;
                let drop = |volts: f64| DIODE_N * VT * ln((volts / 100e3 / count as f64).max(1e-15) / DIODE_IS + 1.0);
                let mut volts = 9.0;
                for _ in 0..8 {volts = (V14 - drop(volts)) * 100e3 / (100e3 + ohms)}
                Source::new(V14 - drop(volts), ohms)
            }
        }
    }
}

/// what the filter section gets
pub struct OscFrame {
    pub mix: f64, // the four sources as one
    pub mix_ohms: f64,
    pub modulation: f64, // the chosen wave against the bus
    pub keyboard: f64, // the pitch after the portamento
    pub bend: Source, // against the bus
    pub grip: Source
}

pub struct Oscillator {
    limit: f64,
    rate: f64,
    portamento: Portamento,
    bender: Bender,
    pitch: PitchMixer,
    converter: Converter,
    width: Width,
    noise: Noise,
    mixer: Mixer,
    tune: Source,
    vco_mod: f64,
    pulse_width: f64,
    pwm_source: PwmSource,
    wave: LfoWave,
    phase: f64,
    last_width: f64,
    pulse_high: bool,
    divider: usize,
    saw_blep: Blep,
    pulse_blep: Blep,
    sub_blep: Blep
}

impl Oscillator {
    pub fn new(rate: f64) -> Self {
        let step = 1.0 / rate;
        let mut oscillator = Self {
            limit: MAX_HERTZ.min(0.45 * rate), rate, portamento: Portamento::new(step), bender: Bender::new(step),
            pitch: PitchMixer::new(step), converter: Converter::new(), width: Width::new(step), noise: Noise::new(rate),
            mixer: Mixer::new(&Controls::DEFAULT), tune: Source::NONE, vco_mod: 0.0, pulse_width: 0.0, pwm_source: PwmSource::Manual,
            wave: LfoWave::Triangle, phase: 0.0, last_width: 0.5, pulse_high: false, divider: 0, saw_blep: Blep::new(0.0),
            pulse_blep: Blep::new(0.0), sub_blep: Blep::new(0.0)
        };
        oscillator.set_controls(&Controls::DEFAULT);
        oscillator.reset();
        oscillator
    }

    pub fn reset(&mut self) {
        self.portamento.jump(0.0);
        self.bender.c9 = 0.0;
        self.pitch.state = 0.0;
        self.noise.reset();
        self.converter.ideal = 0.0;
        self.converter.last = -1.0;
        self.width.drop = 0.55;
        self.width.pin5 = 2.5;
        self.phase = 0.0;
        self.last_width = 0.5;
        self.pulse_high = false;
        self.divider = 0;
        self.saw_blep = Blep::new(BUS - self.mixer.saw * BUS);
        self.pulse_blep = Blep::new(self.mixer.pulse[0]);
        self.sub_blep = Blep::new(self.mixer.sub[0]);
    }

    pub fn set_controls(&mut self, controls: &Controls) {
        self.mixer = Mixer::new(controls);
        // TUNE's track runs from the bus to ground, clockwise is sharp
        self.tune = wiper(BUS, 0.0, 0.0, 1.0 - controls.tune);
        self.vco_mod = taper(controls.vco_mod);
        self.pulse_width = controls.pulse_width;
        self.pwm_source = controls.pwm_source;
        self.wave = controls.lfo_wave;
        self.portamento.set(controls.portamento, controls.portamento_mode);
        self.bender.to_vco = controls.bend_vco;
        self.bender.to_vcf = controls.bend_vcf;
        self.bender.lfo = taper(controls.lfo_mod_depth);
    }

    pub fn set_performance(&mut self, performance: Performance) {
        self.bender.lever = performance.bend.clamp(-1.0, 1.0) * LEVER_VOLTS;
        self.bender.pushed = performance.push >= 0.5;
    }

    /// starts at this pitch instead of gliding there
    pub fn jump(&mut self, kcv: f64) {self.portamento.jump(kcv / 12.0)}

    pub fn cv(&self) -> f64 {self.portamento.volts}

    /// the mean of the mix with the envelope at rest, the charge of the coupling capacitor behind it
    pub fn mean_mix(&mut self) -> f64 {
        for _ in 0..4 {self.width.pin5 = self.width.target(self.pwm_source, self.pulse_width, BUS, BUS)}
        let low = (self.width.pin5 / PW_FULL).clamp(0.0, 1.0);
        let pulse = low * self.mixer.pulse[0] + (1.0 - low) * self.mixer.pulse[1];
        self.mix(BUS, pulse, self.mixer.sub.iter().sum::<f64>() / 4.0, BUS).0
    }

    #[inline(always)]
    fn mix(&self, saw: f64, pulse: f64, sub: f64, noise: f64) -> (f64, f64) {
        let Mixer {saw_g, pulse_g, sub_g, noise_g, ohms, ..} = self.mixer;
        ((saw * saw_g + pulse * pulse_g + sub * sub_g + noise * noise_g) * ohms, ohms)
    }

    #[inline(always)]
    pub fn next(&mut self, modulator: Modulator, lines: &Lines, envelope: f64) -> OscFrame {
        let triangle = modulator.triangle + BUS;
        // the noise rests while nothing takes it
        let noise = if self.mixer.noise > 0.0 || self.wave == LfoWave::Noise {self.noise.next()} else {BUS};
        let cv = self.portamento.next(lines.kcv / 12.0, lines.gate);
        let modulation = op_amp(match self.wave {
            LfoWave::Triangle => switch::triangle(triangle),
            LfoWave::Square => switch::square(modulator.square),
            LfoWave::Random => switch::random(lines.random),
            LfoWave::Noise => self.noise.as_modulator(noise)
        }, 0.0, V14);
        let bend = self.bender.next(triangle, wiper(modulation, 0.0, BUS, self.vco_mod));
        let pitch = self.pitch.next(bend.pitch, self.tune);
        let hertz = self.converter.next(cv, lines.range / 12.0, pitch, self.limit);
        let width = self.width.next(self.pwm_source, self.pulse_width, triangle, envelope);
        self.advance(hertz, width);
        let saw = self.saw_blep.push(BUS + self.mixer.saw * (10.0 * self.phase - BUS));
        let pulse = self.pulse_blep.push(self.mixer.pulse[self.pulse_high as usize]);
        let sub = self.sub_blep.push(self.mixer.sub[self.divider & 3]);
        let (mix, mix_ohms) = self.mix(saw, pulse, sub, BUS + self.mixer.noise * (noise - BUS));
        OscFrame {
            mix, mix_ohms, modulation: modulation - BUS, keyboard: cv,
            bend: Source::new(bend.vcf.volts - BUS, bend.vcf.ohms), grip: Source::new(bend.vcf_lfo.volts - BUS, bend.vcf_lfo.ohms)
        }
    }

    // the pulse is high while phase - width is positive, which moves in a straight line from `from` to `to`
    #[inline(always)]
    fn cross(&mut self, from: f64, to: f64, start: f64, end: f64) {
        let high = to >= 0.0;
        if high == self.pulse_high {return}
        let at = if from != to {(from / (from - to)).clamp(0.0, 1.0)} else {1.0};
        self.flip((start + (end - start) * at).max(1e-9));
    }

    #[inline(always)]
    fn flip(&mut self, fraction: f64) {
        let height = self.mixer.pulse[1] - self.mixer.pulse[0];
        self.pulse_blep.step(if self.pulse_high {-height} else {height}, fraction);
        self.pulse_high = !self.pulse_high;
    }

    #[inline(always)]
    fn advance(&mut self, hertz: f64, width: f64) {
        let delta = (hertz / self.rate).clamp(0.0, 0.45);
        let (before, width_before) = (self.phase, self.last_width);
        let mut phase = before + delta;
        if phase >= 1.0 {
            let wrap = ((1.0 - before) / delta).clamp(1e-9, 1.0);
            let width_wrap = width_before + (width - width_before) * wrap;
            self.cross(before - width_before, 1.0 - width_wrap, 0.0, wrap);
            self.saw_blep.step(-10.0 * self.mixer.saw, wrap);
            if self.pulse_high && width_wrap > 0.0 {self.flip(wrap)}
            phase -= 1.0;
            self.cross(-width_wrap, phase - width, wrap, 1.0);
            // the second flip-flop follows the first one's rise
            let sub = self.mixer.sub[self.divider & 3];
            self.divider ^= 1;
            if self.divider & 1 != 0 {self.divider ^= 2}
            self.sub_blep.step(self.mixer.sub[self.divider & 3] - sub, wrap);
        } else {
            self.cross(before - width_before, phase - width, 0.0, 1.0);
        }
        self.phase = phase;
        self.last_width = width;
    }
}
