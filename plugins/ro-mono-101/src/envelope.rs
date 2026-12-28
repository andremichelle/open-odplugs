//! ENV GEN (core/env_gen.cpp): C59, charged and discharged by transistors through the pots. In volts against ground.

use crate::circuit::{taper, Trigger, BUS, TRANSISTOR_IS as IS, V14, VT};
use crate::fast::{exp, ln};

const POT_OHMS: f64 = 0.9e6; // the real unit's are 10 % short
const POT_END: f64 = 200.0;
const C59: f64 = 4.7e-6;
const C58: f64 = 10e-6;
const C57: f64 = 0.047e-6;
const R163: f64 = 47.0;
const R41: f64 = 33e3;
const R142: f64 = 12e3;
const SATURATION_VOLTS: f64 = 0.006;
const SATURATION_OHMS: f64 = 8.0;
const BETA: f64 = 300.0;

pub struct Envelope {
    step: f64,
    release: f64, // ohms
    threshold: f64,
    attack_factor: f64,
    decay_factor: f64,
    follower: f64, // SUSTAIN less TR37's drop
    base: f64,
    current159: f64,
    trigger: Trigger,
    c59: f64,
    c58: f64,
    gate_level: f64,
    latched: bool,
    current: f64,
    high_pass: f64,
    amplified: f64,
    last_kcv: Option<f64>,
    high_pass_factor: f64,
    amplifier_coefficient: f64,
    c58_coefficient: f64,
    gate_on: f64,
    gate_off: f64,
    pub gate_load: f64
}

const GATE_OHMS: f64 = R142 * R41 / (R142 + R41) + SATURATION_OHMS;
const GATE_VOLTS: f64 = ((V14 - SATURATION_VOLTS) / R142 + BUS / R41) * GATE_OHMS;

impl Envelope {
    pub fn new(rate: f64) -> Self {
        let step = 1.0 / rate;
        let mut envelope = Self {
            step, release: 1.0, threshold: 10.11, attack_factor: 0.0, decay_factor: 0.0, follower: BUS, base: 0.0, current159: 0.0,
            trigger: Trigger::GateTrig, c59: BUS, c58: BUS, gate_level: BUS, latched: false, current: 0.0, high_pass: 0.0,
            amplified: 0.0, last_kcv: None,
            high_pass_factor: exp(-step / (4.7e-9 * 68e3)),
            amplifier_coefficient: 1.0 - exp(-step / (470e3 * 150e-12)),
            c58_coefficient: 1.0 - exp(-step / (R163 * C58)),
            gate_on: exp(-step / (GATE_OHMS * C57)),
            gate_off: exp(-step / (R41 * C57)),
            gate_load: 0.0
        };
        envelope.set(0.0, 0.3, 0.0, 0.2, Trigger::GateTrig);
        envelope.reset();
        envelope
    }

    pub fn reset(&mut self) {
        self.c58 = BUS;
        self.gate_level = BUS;
        self.c59 = BUS + 0.015;
        self.latched = false;
        self.current = 0.0;
        self.high_pass = 0.0;
        self.amplified = 0.0;
        self.last_kcv = None;
        self.gate_load = 0.0;
    }

    pub fn set(&mut self, attack: f64, decay: f64, sustain: f64, release: f64, trigger: Trigger) {
        let ohms = |series: f64, travel: f64| series + POT_END + POT_OHMS * taper(travel);
        self.release = ohms(220.0, release);
        self.attack_factor = exp(-self.step / (ohms(270.0, attack) * C59));
        self.decay_factor = exp(-self.step / (ohms(150.0, decay) * C59));
        self.trigger = trigger;
        // the threshold and SUSTAIN share a divider
        let sustain = sustain.clamp(0.0, 1.0);
        let top = 1.0 / 82e3;
        let above = 1.0 / (100e3 * (1.0 - sustain)).max(1.0);
        let below = 1.0 / (100e3 * sustain).max(1.0);
        let load = 1.0 / (33e3 * (BETA + 1.0));
        let (a11, a12, b1) = (top + above, -above, top * V14);
        let (a21, a22, b2) = (-above, above + below + load, below * BUS + load * 0.6);
        let determinant = a11 * a22 - a12 * a21;
        self.threshold = (b1 * a22 - a12 * b2) / determinant;
        let level = (a11 * b2 - a21 * b1) / determinant;
        self.follower = level - VT * ln((level - 0.6) / 33e3 / IS + 1.0);
        // TR35, saturated in the decay
        let output = V14 - 2.0;
        let (mut vbe, mut base) = (0.56, 0.0);
        for _ in 0..4 {
            base = (output - vbe - self.follower) / 33e3 - vbe / 10e3;
            vbe = VT * ln(base.max(1e-9) / (IS * (1.0 / BETA + 1.0 / 6.0)));
        }
        self.base = base.max(0.0);
        self.current159 = ((output - vbe - self.follower) / 33e3).max(0.0);
    }

    pub fn threshold(&self) -> f64 {self.threshold}
    pub fn volts(&self) -> f64 {self.c59}
    pub fn gate_level(&self) -> f64 {self.gate_level}

    #[inline(always)]
    pub fn next(&mut self, gate: bool, kcv: f64, square: bool) -> f64 {
        let step = self.step;
        // TRIG: a jump of the pitch, amplified, beyond a diode's drop
        let last = self.last_kcv.unwrap_or(kcv);
        self.last_kcv = Some(kcv);
        self.high_pass = self.high_pass_factor * (self.high_pass + kcv - last);
        if self.high_pass.abs() < 1e-30 {self.high_pass = 0.0}
        self.amplified += ((1.0 + 470.0 / 15.0) * self.high_pass - self.amplified) * self.amplifier_coefficient;
        if self.amplified.abs() < 1e-30 {self.amplified = 0.0}
        let resets = !gate || match self.trigger {
            Trigger::GateTrig => self.amplified.abs() > 0.6,
            Trigger::Gate => false,
            Trigger::Lfo => !square
        };
        let saturation = SATURATION_VOLTS + SATURATION_OHMS * self.current;
        let before = self.c59;
        if resets {
            self.latched = false;
            let emitter = self.c58 + R163 * (V14 - 0.65 - BUS) / 47e3;
            let current = if before > emitter + saturation {(before - saturation - emitter) / self.release} else {0.0};
            let current = current / (1.0 + step / (C59 * self.release) + step / (C58 * self.release));
            self.c59 -= step / C59 * current;
            self.c58 += step / C58 * current;
            self.current = current;
        } else if !self.latched {
            let target = V14 - saturation;
            self.c59 = target + (before - target) * self.attack_factor;
            self.current = (self.c59 - before) * C59 / step;
            self.latched = self.c59 >= self.threshold;
        } else {
            let drop = VT * ln((self.current159 + self.current.max(0.0)) / IS + 1.0);
            let target = self.follower + drop + saturation;
            let change = (before - target) * (self.decay_factor - 1.0);
            let unit = self.base * step / C59;
            self.c59 = before + change.clamp(-BETA * unit, unit);
            self.current = (before - self.c59) * C59 / step;
        }
        self.c58 += (BUS - self.c58) * self.c58_coefficient;
        let (source, factor) = if gate {(GATE_VOLTS, self.gate_on)} else {(BUS, self.gate_off)};
        self.gate_level = source + (self.gate_level - source) * factor - step / C57 * self.gate_load;
        self.c59
    }
}
