//! The oscillator of the MODULATOR (core/lfo.cpp): an integrator into C9 and a comparator, at the host's rate.

use crate::circuit::{taper, LfoWave, Modulator, BUS, POT, V15};
use crate::osc::switch;

const C9: f64 = 0.1e-6;
const R15: f64 = 120e3;
const R16: f64 = 15e3;
const R168: f64 = 220.0;
const HIGH: f64 = V15 - 2.0;
const LOW: f64 = -3.0;
// the clock reset turns TR4 on: its base current and, while the square is high, its collector's
const BASE: f64 = (V15 - 0.62 - 0.65 - BUS) / (82e3 + 47e3);
const FAST: f64 = (HIGH - 0.6 - 0.1 - BUS) / R16;

pub struct Lfo {
    step: f64,
    share: f64,
    input: f64,
    upper: f64,
    volts: f64,
    high: bool
}

impl Lfo {
    pub fn new(rate: f64) -> Self {
        let mut lfo = Self {step: 1.0 / rate, share: 0.0, input: R15, upper: 10.3, volts: 5.2, high: false};
        lfo.set(0.5, LfoWave::Triangle);
        lfo
    }

    pub fn reset(&mut self) {
        self.volts = 5.2;
        self.high = false;
    }

    pub fn set(&mut self, rate: f64, wave: LfoWave) {
        let track = taper(rate);
        let below = track * POT + R168;
        let above = (1.0 - track) * POT;
        self.share = below / (below + above);
        self.input = R15 + below * above / (below + above);
        self.upper = switch::threshold(wave);
    }

    pub fn hertz(&self) -> f64 {
        self.share * (HIGH - BUS) / self.input / (2.0 * C9 * (self.upper - switch::SATURATED))
    }

    #[inline(always)]
    pub fn next(&mut self, reset: bool) -> Modulator {
        let lower = switch::SATURATED;
        let mut time = self.step;
        for _ in 0..8 {
            if time <= 0.0 {break}
            self.volts = self.volts.max(LOW + 0.5);
            let square = if self.high {HIGH} else {LOW};
            let mut slope = -self.share * (square - BUS) / self.input / C9;
            if reset {slope -= (BASE + if self.high {FAST} else {0.0}) / C9}
            if self.high {
                let hit = (self.volts - lower) / -slope;
                if hit >= time {
                    self.volts += slope * time;
                    break;
                }
                self.volts = lower;
                time -= hit;
                self.high = false;
            } else {
                let threshold = if reset {lower} else {self.upper};
                if self.volts > threshold + 1e-9 {
                    self.high = true;
                    continue;
                }
                let hit = if slope <= 0.0 {f64::INFINITY} else {(threshold - self.volts) / slope};
                if hit >= time {
                    self.volts += slope * time;
                    break;
                }
                self.volts = threshold;
                time -= hit;
                self.high = true;
            }
        }
        Modulator {triangle: (self.volts - BUS) as f32 as f64, square: self.high || reset}
    }
}
