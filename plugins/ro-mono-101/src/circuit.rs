//! The rails, the pots and what the sections of the synth board share (core/osc_circuit.h, core/lines.h).

use crate::fast::{ln, pow};

pub const V15: f64 = 14.87;
pub const V14: f64 = 14.3;
pub const BUS: f64 = 5.0; // the +5 V reference the audio and the control voltages move around
pub const VT: f64 = 0.025693; // kT/q at 25 degrees
pub const POT: f64 = 100e3;
pub const TRANSISTOR_IS: f64 = 3.3e-14; // 2SC1815, 2SA1015
pub const DIODE_IS: f64 = 2.52e-9; // 1S2473
pub const DIODE_N: f64 = 1.752;

#[derive(Clone, Copy, PartialEq)]
pub enum LfoWave {Triangle, Square, Random, Noise}

#[derive(Clone, Copy, PartialEq)]
pub enum PwmSource {Lfo, Manual, Envelope}

#[derive(Clone, Copy, PartialEq)]
pub enum SubMode {Octave, TwoOctaves, TwoOctavesPulse}

#[derive(Clone, Copy, PartialEq)]
pub enum PortamentoMode {Auto, Off, On}

#[derive(Clone, Copy, PartialEq)]
pub enum Trigger {GateTrig, Gate, Lfo}

/// what the CPU board hands the synth board, the voltages in twelfths of a volt
#[derive(Clone, Copy, PartialEq)]
pub struct Lines {
    pub kcv: f64,
    pub range: f64,
    pub random: f64,
    pub gate: bool,
    pub clock_reset: bool
}

impl Lines {
    pub const REST: Self = Self {kcv: 0.0, range: 0.0, random: 0.0, gate: false, clock_reset: false};
}

/// one sample of the modulator
#[derive(Clone, Copy)]
pub struct Modulator {
    pub triangle: f64, // against the bus
    pub square: bool
}

/// a source and its resistance (Thevenin)
#[derive(Clone, Copy)]
pub struct Source {
    pub volts: f64,
    pub ohms: f64
}

impl Source {
    pub const NONE: Self = Self {volts: 0.0, ohms: 1e12};

    pub const fn new(volts: f64, ohms: f64) -> Self {Self {volts, ohms}}

    /// the current into a node held at `node` through `series`
    #[inline(always)]
    pub fn into(self, node: f64, series: f64) -> f64 {(self.volts - node) / (series + self.ohms)}
}

/// an audio pot (Roland's "A"): 15 % of the track at half its way
pub fn taper(travel: f64) -> f64 {
    const S: f64 = 1.0 / 0.15 - 1.0;
    const B: f64 = S * S;
    (pow(B, travel.clamp(0.0, 1.0)) - 1.0) / (B - 1.0)
}

/// the wiper at the share `k` of a track from `bottom` to `top`, which is driven through `source` ohms
#[inline(always)]
pub fn wiper(top: f64, source: f64, bottom: f64, k: f64) -> Source {
    let above = (1.0 - k) * POT + source;
    let below = k * POT;
    if below <= 0.0 {return Source::new(bottom, 0.0)}
    if above <= 0.0 {return Source::new(top, 0.0)}
    Source::new(bottom + (top - bottom) * below / (above + below), above * below / (above + below))
}

/// an op-amp stays 1.5 V inside its rails
#[inline(always)]
pub fn op_amp(volts: f64, low: f64, high: f64) -> f64 {volts.clamp(low + 1.5, high - 1.5)}

/// the base-emitter voltage at a current
#[inline(always)]
pub fn junction(amps: f64) -> f64 {VT * ln(amps.max(1e-12) / TRANSISTOR_IS + 1.0)}
