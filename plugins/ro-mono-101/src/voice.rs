//! The synth board of the SH-101 from the CPU's voltages to the OUTPUT jack (core/voice.cpp, core/filter.cpp), at 176 to
//! 192 kHz, trimmed as the original's "real unit".

use core::f64::consts::{LN_2, PI};

use crate::circuit::{taper, Lines, LfoWave, Modulator, PortamentoMode, PwmSource, SubMode, Trigger, BUS, POT, TRANSISTOR_IS, V14, V15,
                     VT};
use crate::decimator::Decimator;
use crate::envelope::Envelope;
use crate::fast::{exp, ln, ln1p};
use crate::lfo::Lfo;
use crate::osc::{OscFrame, Oscillator};
use crate::vca::Vca;
use crate::vcf::Vcf;

/// the sliders and knobs as their way from 0 to 1
#[derive(Clone, Copy, PartialEq)]
pub struct Controls {
    pub tune: f64,
    pub lfo_rate: f64,
    pub vco_mod: f64,
    pub pulse_width: f64,
    pub pulse_level: f64,
    pub saw_level: f64,
    pub sub_level: f64,
    pub noise_level: f64,
    pub vcf_freq: f64,
    pub vcf_res: f64,
    pub vcf_env: f64,
    pub vcf_mod: f64,
    pub vcf_kybd: f64,
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
    pub volume: f64,
    pub portamento: f64,
    pub bend_vco: f64,
    pub bend_vcf: f64,
    pub lfo_mod_depth: f64,
    pub lfo_wave: LfoWave,
    pub pwm_source: PwmSource,
    pub sub_mode: SubMode,
    pub by_gate: bool, // the VCA
    pub trigger: Trigger,
    pub portamento_mode: PortamentoMode
}

impl Controls {
    pub const DEFAULT: Self = Self {
        tune: 0.5, lfo_rate: 0.5, vco_mod: 0.0, pulse_width: 0.0, pulse_level: 0.0, saw_level: 1.0, sub_level: 0.4, noise_level: 0.0,
        vcf_freq: 0.35, vcf_res: 0.3, vcf_env: 0.5, vcf_mod: 0.0, vcf_kybd: 0.5, attack: 0.0, decay: 0.4, sustain: 0.3, release: 0.2,
        volume: 0.7, portamento: 0.0, bend_vco: 0.2, bend_vcf: 0.0, lfo_mod_depth: 0.5, lfo_wave: LfoWave::Triangle,
        pwm_source: PwmSource::Manual, sub_mode: SubMode::TwoOctaves, by_gate: false, trigger: Trigger::GateTrig,
        portamento_mode: PortamentoMode::Off
    };

    fn travels(&mut self) -> [&mut f64; 22] {
        [&mut self.tune, &mut self.lfo_rate, &mut self.vco_mod, &mut self.pulse_width, &mut self.pulse_level, &mut self.saw_level,
         &mut self.sub_level, &mut self.noise_level, &mut self.vcf_freq, &mut self.vcf_res, &mut self.vcf_env, &mut self.vcf_mod,
         &mut self.vcf_kybd, &mut self.attack, &mut self.decay, &mut self.sustain, &mut self.release, &mut self.volume,
         &mut self.portamento, &mut self.bend_vco, &mut self.bend_vcf, &mut self.lfo_mod_depth]
    }

    /// `self` on its way to `target`, the switches at once
    fn towards(&self, mut target: Self) -> Self {
        let mut from = *self;
        for (to, from) in target.travels().into_iter().zip(from.travels()) {
            let way = *to - *from;
            if way.abs() > 1e-4 {*to = *from + way * SMOOTHING}
        }
        target
    }
}

/// the lever: -1 to 1 sideways, pushed from a half on
#[derive(Clone, Copy, PartialEq)]
pub struct Performance {
    pub bend: f64,
    pub push: f64
}

const SMOOTHING: f64 = 0.15; // of the way to a moved slider, every SMOOTHING_FRAMES
const SMOOTHING_FRAMES: u32 = 32;
const OUTPUT: f64 = 1.0 / 2.2 * 3.447_466_065_731_494; // 0 dBFS is 2.2 V, and the plugin adds 10.75 dB
const SLEEP_LEVEL: f64 = 1e-5;
const SLEEP_SECONDS: f64 = 0.1;

/// the cutoff: a summer about the bus, a divider and the exponential converter of the IR3109
struct Cutoff {
    vr8: f64, // VCF WIDTH, trimmed so that KYBD 10 follows the keys by octaves
    slew: f64,
    pin9: f64,
    junction: f64, // of TR42
    last_keyboard: Option<f64>,
    emitter: f64,
    last_pin9: f64,
    amps: f64
}

impl Cutoff {
    const PER_OCTAVE: f64 = 22.8e-3;
    const DIVIDER: f64 = 820.0 / (4.7e3 + 820.0 + 1.0 / (1.0 / 5.6e3 + 1.0 / (1.8e3 + 1e3)));
    const R192: f64 = 33e3;

    fn new(rate: f64) -> Self {
        Self {
            vr8: Self::trim(), slew: 1.0 - exp(-2.0 * PI * 5e3 / rate), pin9: 0.0, junction: 0.62, last_keyboard: None, emitter: 0.0,
            last_pin9: f64::NAN, amps: 0.0
        }
    }

    fn reset(&mut self) {
        self.pin9 = 0.0;
        self.junction = 0.62;
        self.last_keyboard = None;
        self.last_pin9 = f64::NAN;
    }

    fn trim() -> f64 {
        let wanted = Self::PER_OCTAVE / (Self::R192 / 150e3 * Self::DIVIDER);
        let settled = |volts: f64, vr8: f64| {
            let (mut junction, mut emitter) = (0.62, 0.0);
            for _ in 0..4 {emitter = Self::follow(volts, 1.0, vr8, &mut junction)}
            emitter
        };
        let miss = |vr8: f64| settled(41.0 / 12.0, vr8) - settled(29.0 / 12.0, vr8) - wanted;
        let mut a = (100e3 * (1.0 / wanted - 1.0)).clamp(1.0, 47e3);
        let mut b = a * 0.98;
        let (mut miss_a, mut miss_b) = (miss(a), miss(b));
        for _ in 0..20 {
            if miss_b.abs() <= 1e-9 || miss_a == miss_b {break}
            let next = b - miss_b * (b - a) / (miss_b - miss_a);
            (a, miss_a) = (b, miss_b);
            b = next.clamp(0.0, 47e3);
            miss_b = miss(b);
        }
        b
    }

    // TR42's emitter over the KYBD slider
    fn follow(volts: f64, slider: f64, vr8: f64, junction: &mut f64) -> f64 {
        let open = volts * 100e3 * slider / (100e3 + vr8);
        let ohms = 1.0 / (1.0 / (100e3 * slider + 1e-3) + 1.0 / (vr8 + 100e3 * (1.0 - slider) + 1e-3));
        let mut emitter = open + *junction;
        for _ in 0..3 {
            let current = ((V14 - emitter) / 33e3 - (emitter - BUS) / 150e3).max(1e-6);
            *junction = VT * ln(current / TRANSISTOR_IS);
            emitter = open + current / 301.0 * ohms + *junction;
        }
        emitter
    }

    #[inline(always)]
    fn next(&mut self, controls: &Controls, vcf_mod: f64, envelope: f64, frame: &OscFrame) -> f64 {
        if self.last_keyboard != Some(frame.keyboard) {
            let before = self.junction;
            self.emitter = Self::follow(frame.keyboard, controls.vcf_kybd, self.vr8, &mut self.junction);
            self.last_keyboard = if self.junction == before {Some(frame.keyboard)} else {None};
        }
        let pot = |volts: f64, k: f64, series: f64| volts * k / (series + POT * k * (1.0 - k));
        let freq = controls.vcf_freq;
        let current = (V15 - BUS) / 680e3 + (V15 * freq - BUS) / (200e3 + POT * freq * (1.0 - freq))
            + 0.9 * pot(envelope - BUS, controls.vcf_env, 100e3) + pot(frame.modulation, vcf_mod, 100e3)
            + (self.emitter - BUS) / 150e3
            + frame.bend.volts / (100e3 + frame.bend.ohms) + frame.grip.volts / (220e3 + frame.grip.ohms);
        let sum = (-Self::R192 * current).clamp(2.0 - BUS, V14 - 2.0 - BUS);
        self.pin9 += (sum * Self::DIVIDER - self.pin9) * self.slew;
        if self.pin9 != self.last_pin9 {
            // exponential, with a knee of the third order towards the top
            const KNEE: f64 = 408e-6;
            const START: f64 = -4.817_344_705_931_727; // ln(3.3 uA / KNEE)
            const SCALE: f64 = Cutoff::PER_OCTAVE / LN_2;
            let q = START - self.pin9 / SCALE;
            self.amps = KNEE * exp(q - ln1p(exp(3.0 * q)) / 3.0);
            self.last_pin9 = self.pin9;
        }
        self.amps
    }
}

struct Quiet {
    frames: u32,
    envelope: f64,
    control: f64,
    cv: f64
}

pub struct Voice {
    lfo: Lfo,
    oscillator: Oscillator,
    envelope: Envelope,
    cutoff: Cutoff,
    pub vcf: Vcf,
    vca: Vca,
    decimator: Decimator,
    factor: usize,
    controls: Controls,
    target: Controls,
    countdown: u32,
    vcf_mod: f64,
    performance: Performance,
    lines: Lines,
    clock: bool,
    random: u32,
    thermal: u32,
    control: f64,
    quiet: Quiet,
    sleep_frames: u32,
    asleep: bool
}

const RANDOM_SEED: u32 = 0x1015_101b;
const THERMAL_SEED: u32 = 0x9e37_79b9;

fn xorshift(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

impl Voice {
    pub fn new(rate: f64) -> Self {
        let stages = if rate < 50e3 {2} else if rate < 100e3 {1} else {0};
        let factor = 1 << stages;
        let internal = rate * factor as f64;
        let mut voice = Self {
            lfo: Lfo::new(rate), oscillator: Oscillator::new(internal), envelope: Envelope::new(internal), cutoff: Cutoff::new(internal),
            vcf: Vcf::new(internal), vca: Vca::new(internal), decimator: Decimator::new(stages), factor, controls: Controls::DEFAULT,
            target: Controls::DEFAULT, countdown: 0, vcf_mod: 0.0, performance: Performance {bend: 0.0, push: 0.0}, lines: Lines::REST,
            clock: false, random: RANDOM_SEED, thermal: THERMAL_SEED, control: 0.0,
            quiet: Quiet {frames: 0, envelope: 0.0, control: 0.0, cv: 0.0}, sleep_frames: (SLEEP_SECONDS * rate) as u32, asleep: false
        };
        voice.apply(Controls::DEFAULT);
        voice
    }

    /// in samples of the output
    pub fn latency(&self) -> f64 {self.decimator.latency()}

    /// silent, with the power on for long
    pub fn reset(&mut self) {
        self.apply(self.target);
        self.lfo.reset();
        self.oscillator.reset();
        self.envelope.reset();
        self.cutoff.reset();
        self.vcf.reset();
        self.vca.reset();
        self.decimator.clear();
        self.lines = Lines::REST;
        self.clock = false;
        self.random = RANDOM_SEED;
        self.thermal = THERMAL_SEED;
        self.control = 0.0;
        self.quiet.frames = 0;
        self.asleep = false;
    }

    /// the coupling capacitor at the mean of what it couples, where the original takes 0.2 seconds to get to
    pub fn settle(&mut self) {
        let mean = self.oscillator.mean_mix();
        self.vcf.charge(mean);
    }

    pub fn set_controls(&mut self, controls: Controls) {
        if controls == self.target {return}
        self.target = controls;
        self.wake();
    }

    pub fn set_performance(&mut self, performance: Performance) {
        if performance == self.performance {return}
        self.performance = performance;
        self.oscillator.set_performance(performance);
        self.wake();
    }

    /// everything but the random voltage, which follows the modulator
    pub fn set_lines(&mut self, lines: Lines) {
        let random = self.lines.random;
        self.lines = Lines {random, ..lines};
        self.wake();
    }

    /// the pitch starts here instead of gliding from where it was
    pub fn jump(&mut self, kcv: f64) {self.oscillator.jump(kcv)}

    pub fn clock(&self) -> bool {self.clock}
    pub fn lfo_hertz(&self) -> f64 {self.lfo.hertz()}
    pub fn is_asleep(&self) -> bool {self.asleep}

    fn wake(&mut self) {
        self.asleep = false;
        self.quiet.frames = 0;
    }

    fn apply(&mut self, controls: Controls) {
        self.controls = controls;
        self.lfo.set(controls.lfo_rate, controls.lfo_wave);
        self.oscillator.set_controls(&controls);
        self.envelope.set(controls.attack, controls.decay, controls.sustain, controls.release, controls.trigger);
        self.vca.set_volume(taper(controls.volume));
        self.vcf_mod = taper(controls.vcf_mod);
        self.cutoff.last_keyboard = None;
    }

    pub fn next(&mut self) -> f32 {
        if self.countdown == 0 {
            self.countdown = SMOOTHING_FRAMES;
            if self.controls != self.target {self.apply(self.controls.towards(self.target))}
        }
        self.countdown -= 1;
        let modulator = self.lfo.next(self.lines.clock_reset);
        if modulator.square && !self.clock {self.lines.random = (xorshift(&mut self.random) >> 26) as f64}
        self.clock = modulator.square;
        if self.asleep {return 0.0}
        let mut work = [0.0; 8];
        for value in work[..self.factor].iter_mut() {*value = self.step(modulator)}
        let output = self.decimator.process(&mut work) * OUTPUT;
        if self.lines.gate || output.abs() > SLEEP_LEVEL {self.quiet.frames = 0} else {self.fall_asleep()}
        output as f32
    }

    #[inline(always)]
    fn step(&mut self, modulator: Modulator) -> f64 {
        let envelope = self.envelope.next(self.lines.gate, self.lines.kcv / 12.0, modulator.square);
        let frame = self.oscillator.next(modulator, &self.lines, envelope);
        let amps = self.cutoff.next(&self.controls, self.vcf_mod, envelope, &frame);
        // the circuit's own noise, inaudible: it starts the self-oscillation
        let mut thermal = 0.0;
        for _ in 0..4 {thermal += xorshift(&mut self.thermal) as f64 * (1.0 / 4_294_967_296.0) - 0.5}
        let filtered = self.vcf.next(amps, self.controls.vcf_res, frame.mix + thermal * 20e-6 * 1.732_050_807_568_877_2, frame.mix_ohms);
        if self.controls.by_gate {
            self.control = self.vca.by_gate(self.envelope.gate_level());
            self.envelope.gate_load = self.control;
        } else {
            self.control = self.vca.by_envelope(envelope);
            self.envelope.gate_load = 0.0;
        }
        self.vca.next(filtered, self.control)
    }

    // once nothing sounds and nothing moves
    fn fall_asleep(&mut self) {
        let (envelope, control, cv) = (self.envelope.volts(), self.control, self.oscillator.cv());
        let quiet = &mut self.quiet;
        if quiet.frames == 0 {*quiet = Quiet {frames: 0, envelope, control, cv}}
        quiet.frames += 1;
        if quiet.frames < self.sleep_frames {return}
        let still = (envelope - quiet.envelope).abs() < 5e-6 && (control - quiet.control).abs() < 1e-11
            && (cv - quiet.cv).abs() < 1e-5;
        self.asleep = still;
        quiet.frames = 0;
    }
}
