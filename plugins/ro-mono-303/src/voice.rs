//! The TB-303's voice board, part by part as in core/voice.cpp of the original (model 4): the control circuits run once
//! per sample, the ladder, the VCA and the output at 176.4 kHz or more, the saw and its square shaper at twice that.
//! The part numbers are those of the service notes' schematic, docs/circuit.md of the original explains each block.

use crate::decimator::Decimator;
use crate::fast::{exp, expm1, ln, ln1p, pow, tanh};
use crate::settled::SETTLED;
use crate::units::Calibration;
use core::f64::consts::PI;

const VT: f64 = 0.025693; // thermal voltage at 25 C
const RAIL: f64 = 11.85; // "+12 V"
const REFERENCE: f64 = 5.333;
const FULL_SCALE: f64 = 2.72; // volts at the OUTPUT jack
const SAW_TOP: f64 = 10.85;
const SAW_BOTTOM: f64 = 5.6;
const FLYBACK: f64 = 1e-6;
const MIXER_IN: f64 = 50.4e3;
const SMALL_IS: f64 = 3.3e-14; // the small signal transistors' saturation current
const SLEEP_LEVEL: f64 = 1e-6;
const SLEEP_SECONDS: f64 = 0.1;

/// the knobs as pot rotations from 0 to 1
#[derive(Clone, Copy, PartialEq)]
pub struct Controls {
    pub tuning: f64,
    pub cutoff: f64,
    pub resonance: f64,
    pub env_mod: f64,
    pub decay: f64,
    pub accent: f64,
    pub volume: f64,
    pub square: bool
}

impl Controls {
    pub const DEFAULT: Self =
        Self {tuning: 0.5, cutoff: 0.5, resonance: 0.5, env_mod: 0.5, decay: 0.5, accent: 0.5, volume: 0.7, square: false};
}

/// what the CPU drives into the voice board, the note as a MIDI key with cents as its fraction
#[derive(Clone, Copy, PartialEq)]
pub struct Lines {
    pub note: f64,
    pub gate: bool,
    pub accent: bool,
    pub slide: bool
}

impl Lines {
    pub const DEFAULT: Self = Self {note: 36.0, gate: false, accent: false, slide: false};
}

fn taper_a(x: f64, mid: f64, shape: f64, knee: f64) -> f64 {
    let s = 1.0 / mid - 1.0;
    let b = s * s;
    let x = x.clamp(0.0, 1.0);
    let curve = (pow(b, x) - 1.0) / (b - 1.0);
    let segments = if x < knee {mid * x / knee} else {mid + (1.0 - mid) * (x - knee) / (1.0 - knee)};
    curve + shape * (segments - curve)
}

fn dial(x: f64, low: f64, high: f64) -> f64 {((x - low) / (high - low)).clamp(0.0, 1.0)}

fn cutoff_dial(x: f64, cal: &Calibration) -> f64 {
    let track = |x: f64| dial(x, cal.cutoff_dial_low, cal.cutoff_dial_high);
    if cal.cutoff_dial_start > cal.cutoff_dial_low && x < cal.cutoff_dial_start {
        cal.cutoff_stop_track + x.max(0.0) / cal.cutoff_dial_start * (track(cal.cutoff_dial_start) - cal.cutoff_stop_track)
    } else {
        track(x)
    }
}

const DIODE_IS: f64 = 4e-9; // 1S1588
const DIODE_NVT: f64 = 1.9 * VT;

// the voltage across a diode in series with `r`, driven by `v`
fn solve_diode(v: f64, r: f64, guess: f64) -> f64 {
    if v <= 0.0 {return v}
    let mut vd = guess.clamp(-1.0, v);
    for _ in 0..50 {
        let a = vd / DIODE_NVT;
        let e = exp(a.min(40.0));
        let current = DIODE_IS * (if a > 40.0 {e * (1.0 + a - 40.0)} else {e} - 1.0);
        let step = (vd + current * r - v) / (1.0 + DIODE_IS / DIODE_NVT * e * r);
        vd = (vd - step).min(v);
        if step.abs() < 1e-9 {break}
    }
    vd
}

fn diode_slope(v: f64) -> f64 {DIODE_IS / DIODE_NVT * exp((v / DIODE_NVT).min(40.0))}

fn junction(a: f64) -> f64 {if a < -40.0 {-1.0} else {expm1(a.min(40.0))}}

// (1 + p)^(-1/n)
#[inline(always)]
fn root_reciprocal(p: f64, n: f64) -> f64 {
    if p >= 0.02 {return exp(-ln(1.0 + p) / n)}
    let a = -1.0 / n;
    let c2 = a * (a - 1.0) / 2.0;
    let c3 = c2 * (a - 2.0) / 3.0;
    let c4 = c3 * (a - 3.0) / 4.0;
    let c5 = c4 * (a - 4.0) / 5.0;
    1.0 + p * (a + p * (c2 + p * (c3 + p * (c4 + p * c5))))
}

#[inline(always)]
fn hard_limit(v: f64, limit: f64) -> f64 {
    let r = v / limit;
    let r2 = r * r;
    v * root_reciprocal(r2 * r2 * r2, 6.0)
}

#[inline(always)]
fn sharp_limit(v: f64, limit: f64) -> f64 {
    let r = v / limit;
    let r2 = r * r;
    let r4 = r2 * r2;
    let r8 = r4 * r4;
    v * root_reciprocal(r8 * r8, 16.0)
}

// one pole, trapezoidal, its state lives in the circuit
#[derive(Clone, Copy)]
struct HighPass {
    g: f64,
    a: f64
}

impl HighPass {
    const NONE: Self = Self {g: 0.0, a: 1.0};

    fn new(frequency: f64, rate: f64) -> Self {
        let g = libm::tan(PI * frequency.min(0.45 * rate) / rate);
        Self {g, a: 1.0 / (1.0 + g)}
    }

    #[inline(always)]
    fn process(&self, s: &mut f64, x: f64) -> f64 {
        let v = (x - *s) * self.g * self.a;
        let low = v + *s;
        *s = low + v;
        x - low
    }
}

// the voltages and currents that carry over from one step to the next, all f64: `settled.rs` holds two of these
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Circuit {
    v_cv: f64,
    phase: f64,
    saw_held: f64,
    q8_ve: f64,
    q8_q: f64,
    q8_vb: f64,
    q8_vc: f64,
    c17: f64,
    v16: f64,
    u: [f64; 4],
    f_prev: [f64; 4],
    f_prev2: [f64; 4],
    if_now: f64,
    s25: f64,
    s14: f64,
    s15: f64,
    s23: f64,
    s_out: f64,
    res_wiper0: f64,
    vcf_out: f64,
    vcf_wiper: f64,
    c72: f64,
    gate_int: f64,
    q36_veb: f64,
    c54: f64,
    v55: f64,
    q38_vb: f64,
    q38_vc: f64,
    nc38: f64,
    vd_d37: f64,
    vd_d36q: f64,
    i_meg_fall: f64,
    meg_raw: f64,
    meg_vbe: f64,
    vb32: f64,
    ib32: f64,
    c62: f64,
    meg: f64,
    v_acc: f64,
    c36: f64,
    i_acc: f64,
    c13: f64,
    i_d24: f64,
    vd_d24: f64,
    vd_d27: f64,
    sweep_wiper: f64,
    c42: f64,
    i_veg: f64,
    ie31: f64,
    ib31: f64,
    q31_ve: f64,
    vd_d35: f64,
    vd_d36: f64,
    i_abc_now: f64,
    node_e: f64,
    v_sum: f64,
    ib10: f64,
    c21: f64,
    c22: f64,
    pnp_v: f64,
    pnp_i: f64,
    npn_v: f64,
    npn_i: f64
}

pub const CIRCUIT_VALUES: usize = core::mem::size_of::<Circuit>() / 8;

impl Circuit {
    const COLD: Self = Self {
        v_cv: 2.0, phase: 0.0, saw_held: 12.0, q8_ve: 8.6, q8_q: 0.0, q8_vb: 8.0, q8_vc: 5.4, c17: 0.0, v16: 0.0,
        u: [0.0; 4], f_prev: [0.0; 4], f_prev2: [0.0; 4], if_now: 10e-6, s25: 0.0, s14: 0.0, s15: 0.0, s23: 0.0, s_out: 0.0,
        res_wiper0: 0.0, vcf_out: 0.0, vcf_wiper: 0.0, c72: 0.0, gate_int: 0.0, q36_veb: 0.0, c54: 0.03 - 11.85, v55: 11.85,
        q38_vb: 11.85, q38_vc: 0.0, nc38: 0.0, vd_d37: 0.5, vd_d36q: 0.5, i_meg_fall: 0.0, meg_raw: 0.0, meg_vbe: 0.3,
        vb32: 0.0, ib32: 0.0, c62: 0.0, meg: 0.0, v_acc: 0.0, c36: 0.0, i_acc: 0.0, c13: 3.19, i_d24: 0.0, vd_d24: 0.0,
        vd_d27: 0.5, sweep_wiper: 3.27, c42: 11.5, i_veg: 0.0, ie31: 0.0, ib31: 0.0, q31_ve: 0.6, vd_d35: 0.5, vd_d36: 0.5,
        i_abc_now: 0.0, node_e: 3.225, v_sum: 3.27, ib10: 0.0, c21: 0.0, c22: 0.0, pnp_v: 0.0, pnp_i: 0.0, npn_v: 0.0, npn_i: 0.0
    };

    // Circuit is repr(C) and nothing but f64
    pub fn to_values(self) -> [f64; CIRCUIT_VALUES] {unsafe {core::mem::transmute(self)}}
    fn from_values(values: [f64; CIRCUIT_VALUES]) -> Self {unsafe {core::mem::transmute(values)}}
}

// what follows from the calibration, the knobs and the rate
#[derive(Clone, Copy)]
struct Derived {
    hp25: HighPass,
    hp14: HighPass,
    hp15: HighPass,
    hp23: HighPass,
    hp_out: HighPass,
    r_load: f64,
    amp_gain: f64,
    noise_sigma: f64,
    tm3: f64,
    meg_scale: f64,
    diode_string: f64, // the drop of D28/D27/D26 without a current from C62
    cutoff_track: f64, // the tapers at the knobs' positions
    env_mod_track: f64,
    r_decay: f64,
    resonance: f64,
    accent: f64,
    tune_octaves: f64,
    volume_share: f64,
    vca_top: f64,
    slide_step: f64,
    c54_gate: f64
}

#[derive(Clone, Copy)]
struct Quiet {
    samples: usize,
    meg: f64,
    sweep: f64,
    veg: f64
}

#[derive(Clone, Copy)]
pub struct Voice {
    circuit: Circuit,
    derived: Derived,
    cal: Calibration,
    controls: Controls,
    lines: Lines,
    decimator: Decimator,
    vco_decimator: Decimator,
    noise: u64,
    stages: usize,
    host_rate: f64,
    fs: f64,
    q38_on: bool,
    gate_was: bool,
    retrigger: bool,
    retrigger_was: bool,
    pnp_follows: bool,
    npn_follows: bool,
    ramp_cv: f64, // the pitch `ramp` was computed for
    ramp: f64,
    asleep: bool,
    quiet: Quiet
}

const NOISE_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

impl Voice {
    pub fn new(host_rate: f64, cal: Calibration) -> Self {
        let mut stages = 0;
        while stages < 3 && host_rate * ((1 << stages) as f64) < 176_000.0 {stages += 1}
        let fs = host_rate * (1 << stages) as f64;
        let high_pass = |ohms: f64| HighPass::new(1.0 / (2.0 * PI * 1e-6 * ohms), fs);
        let derived = Derived {
            hp25: HighPass::NONE, hp14: high_pass(50e3), hp15: high_pass(98e3), hp23: high_pass(12.2e3), hp_out: HighPass::new(3.2, fs),
            r_load: 38e3, amp_gain: 5.94, noise_sigma: 0.0, tm3: 106e3, meg_scale: 1.0,
            diode_string: DIODE_NVT * ln1p(0.19e-3 / DIODE_IS), cutoff_track: 0.0, env_mod_track: 0.0, r_decay: 68e3,
            resonance: 0.0, accent: 0.0, tune_octaves: 0.0, volume_share: 1.0, vca_top: 4.7,
            slide_step: -expm1(-1.0 / (2.0 * fs) / 22e-3),
            c54_gate: -expm1(-1.0 / (4.0 * host_rate) / (20e3 * 0.047e-6))
        };
        let mut voice = Self {
            circuit: Circuit::COLD, derived, cal, controls: Controls::DEFAULT, lines: Lines::DEFAULT,
            decimator: Decimator::new(stages), vco_decimator: Decimator::new(1), noise: NOISE_SEED, stages, host_rate, fs,
            q38_on: false, gate_was: false, retrigger: false, retrigger_was: false, pnp_follows: false, npn_follows: false,
            ramp_cv: f64::NAN, ramp: 1.0, asleep: false, quiet: Quiet {samples: 0, meg: 0.0, sweep: 0.0, veg: 0.0}
        };
        voice.set_calibration(cal);
        voice
    }

    pub fn latency(&self) -> f64 {
        self.decimator.latency() + self.vco_decimator.latency() / (1 << self.stages) as f64
    }

    pub fn is_asleep(&self) -> bool {self.asleep}

    pub fn circuit(&self) -> Circuit {self.circuit}

    /// the state after a minute with the power on, silent. The original computes 0.6 s of sound to get there, too much
    /// for an audio thread.
    pub fn settle(&mut self) {
        self.restart(Circuit::from_values(SETTLED[self.controls.square as usize]));
        // the parts of node E's network without a capacitor follow the unit and the knobs at once
        self.calibrate_tm3();
    }

    /// as the original starts
    pub fn warm_up(&mut self, seconds: f64) {
        self.restart(Circuit::COLD);
        self.calibrate_tm3();
        for _ in 0..12 * ((self.host_rate * seconds / 12.0) as usize + 1) {self.compute();}
    }

    fn restart(&mut self, circuit: Circuit) {
        self.circuit = circuit;
        self.lines = Lines::DEFAULT;
        self.decimator.clear();
        self.vco_decimator.clear();
        self.noise = NOISE_SEED;
        self.q38_on = false;
        self.gate_was = false;
        self.retrigger = false;
        self.retrigger_was = false;
        self.pnp_follows = false;
        self.npn_follows = false;
        self.ramp_cv = f64::NAN;
        self.wake();
    }

    fn wake(&mut self) {
        self.asleep = false;
        self.quiet.samples = 0;
    }

    /// `trigger` tells a note that starts anew from one that slides
    pub fn set_lines(&mut self, lines: Lines, trigger: bool) {
        if trigger && lines.gate && self.lines.gate && !lines.slide {self.retrigger = true}
        self.lines = lines;
        self.wake();
    }

    pub fn set_controls(&mut self, controls: Controls) {
        if self.controls == controls {return}
        self.controls = controls;
        self.derive_controls();
        self.wake();
    }

    pub fn set_calibration(&mut self, cal: Calibration) {
        self.cal = cal;
        let derived = &mut self.derived;
        // C25/C27 into R113/R114 in parallel with Q21's r_pi
        let i_side = cal.q21_tail_ma * 1e-3 / 2.0;
        let r_pi = cal.q21_beta * VT / i_side;
        let r = 1.0 / (1.0 / 100e3 + 1.0 / r_pi);
        derived.hp25 = HighPass::new(1.0 / (2.0 * PI * 0.1e-6 * r), self.fs);
        derived.r_load = 2.0 * r;
        derived.amp_gain = 1.0 / (1.0 / 22e3 + i_side / 100.0 + 1.0 / 2.4e6) * i_side * 0.994 * 0.975;
        derived.noise_sigma = cal.vca_noise_nv * 1e-9 * libm::sqrt(self.fs / 2.0);
        let (mut vbe, mut raw) = (0.64, 10.0);
        for _ in 0..4 {raw = solve_meg_buffer(RAIL - 0.65, 3.25, raw, false, &mut vbe).0}
        derived.meg_scale = cal.meg_peak_v / raw;
        self.ramp_cv = f64::NAN;
        self.calibrate_tm3();
        self.derive_controls();
        self.wake();
    }

    fn derive_controls(&mut self) {
        let (cal, controls, derived) = (&self.cal, &self.controls, &mut self.derived);
        derived.resonance = dial(controls.resonance, cal.res_dial_low, cal.res_dial_high).min(cal.res_track_max);
        derived.accent = dial(controls.accent, cal.accent_dial_low, cal.accent_dial_high);
        derived.cutoff_track = cutoff_track(cal, cutoff_dial(controls.cutoff, cal));
        derived.env_mod_track = env_mod_track(cal, dial(controls.env_mod, cal.env_mod_dial_low, cal.env_mod_dial_high));
        let decay = dial(controls.decay, cal.decay_dial_low, cal.decay_dial_high);
        derived.r_decay = cal.decay_pot_ohms * taper_a(decay, cal.decay_taper_mid, cal.decay_taper_shape, 0.5);
        derived.tune_octaves = (controls.tuning.clamp(0.0, 1.0) - 0.5) * 2.0 * cal.tuning_range_cents / 1200.0;
        // VOLUME with R155 and Q34's emitter on its wiper: its share, and the top the VCA reaches into it
        let x = taper_a(controls.volume, 0.15, 0.0, 0.5);
        let (to_ground, above) = (50e3 * x + 1.0, 50e3 * (1.0 - x) + 1.0);
        let wiper = to_ground * MIXER_IN / (to_ground + MIXER_IN);
        derived.volume_share = wiper / (above + wiper);
        derived.vca_top = (RAIL - 5.29) * (above + wiper) / (above + wiper + 10e3);
        self.ramp_cv = f64::NAN;
    }

    // sets TM3 for the unit's ring at the centre of CUT OFF, node E with it
    fn calibrate_tm3(&mut self) {
        let cal = &self.cal;
        let target = cal.vcf_ring_hz * 2.0 * PI * 2.0 * VT * 33e-9 / 0.692;
        let track = cutoff_track(cal, cutoff_dial(0.5, cal));
        let env_mod = env_mod_track(cal, 0.0);
        let mut node_e = self.circuit.node_e;
        let mut ib = 0.0;
        for _ in 0..20 {
            let env = env_mod_pot(env_mod, 0.0, node_e);
            let g63 = 1.0 / (env.r + cal.r63_ohms);
            let vs = (env.v * g63 + node_e / 2.2e3 + ib) / (g63 + 1.0 / 2.2e3);
            let factor = exp((vs - node_e) / VT);
            let pot = cutoff_pot(cal, track, node_e);
            let vbe11 = VT * ln(target / SMALL_IS);
            self.derived.tm3 = (factor * (pot.v - node_e - vbe11) / target - pot.r - 100e3).max(0.0);
            let ie10 = target / factor;
            ib = ie10 / 301.0;
            let i63 = (env.v - vs) * g63;
            let ie9 = (pot.v - ie10 * pot.r - node_e) / pot.lower + ie10 + (env.v - i63 * env.r - node_e) / (10e3 + 1.0)
                + (vs - node_e) / 2.2e3 + target;
            node_e = node_e_for(ie9);
        }
        self.circuit.node_e = node_e;
    }

    /// one sample at the host's rate, 1 is 2.72 V at the OUTPUT jack
    pub fn next(&mut self) -> f32 {
        if self.asleep {return 0.0}
        let output = self.compute();
        if !output.is_finite() {
            // never happened in a test: silence, and the circuit starts again
            let lines = self.lines;
            self.settle();
            self.lines = lines;
            return 0.0
        }
        if self.lines.gate || output.abs() > SLEEP_LEVEL {self.quiet.samples = 0} else {self.fall_asleep()}
        output as f32
    }

    // once the output is below -120 dB and the envelopes have not moved for 100 ms
    fn fall_asleep(&mut self) {
        let circuit = &self.circuit;
        let now = Quiet {samples: 1, meg: circuit.meg, sweep: circuit.sweep_wiper, veg: circuit.i_veg.max(0.0)};
        if self.quiet.samples == 0 {
            self.quiet = now;
            return
        }
        self.quiet.samples += 1;
        if self.quiet.samples < (SLEEP_SECONDS * self.host_rate) as usize {return}
        let from = self.quiet;
        let meg_moves = (now.meg - from.meg).abs() > 1e-4 && now.meg.max(from.meg) >= 0.25;
        if meg_moves || (now.sweep - from.sweep).abs() > 1e-4 || (now.veg - from.veg).abs() > 1e-9 {
            self.quiet = now
        } else {
            self.asleep = true
        }
    }

    fn compute(&mut self) -> f64 {
        let (if_prev, abc_prev) = (self.circuit.if_now, self.circuit.i_abc_now);
        self.control_step();
        self.retrigger = false;
        let factor = 1 << self.stages;
        // the ladder current moves in even ratios from one control step to the next
        let ratio = exp(ln(self.circuit.if_now / if_prev) / factor as f64);
        let mut i_f = if_prev;
        let square = self.controls.square;
        let v_dac = (self.lines.note - 12.0) / 12.0;
        let abc_step = (self.circuit.i_abc_now - abc_prev) / factor as f64;
        let mut work = [0.0; 8];
        for (index, slot) in work[..factor].iter_mut().enumerate() {
            i_f *= ratio;
            let i_abc = abc_prev + abc_step * (index + 1) as f64;
            let mut pair = [0.0; 8];
            for sample in pair[..2].iter_mut() {
                if self.lines.slide {
                    self.circuit.v_cv += (v_dac - self.circuit.v_cv) * self.derived.slide_step
                } else {
                    self.circuit.v_cv = v_dac
                }
                let saw = self.saw_step();
                *sample = if square {self.square_step(saw)} else {saw};
            }
            let oscillator = self.vco_decimator.process(&mut pair);
            // R62 220k, C17, R70 2.2k to Q12's bias node
            let i17 = (oscillator - REFERENCE - self.circuit.c17 - self.circuit.v16) / 222.2e3;
            self.circuit.c17 += i17 / (self.fs * 1e-6);
            self.filter_step(2.2e3 * i17, i_f);
            let vca = self.vca_step(i_abc);
            // the inverting mixer Q33/Q34, which clips unevenly
            let v = -vca * self.derived.volume_share * 100e3 / MIXER_IN;
            let v = self.derived.hp_out.process(&mut self.circuit.s_out, v);
            *slot = hard_limit(v, if v >= 0.0 {6.9} else {4.25}) / FULL_SCALE;
        }
        self.decimator.process(&mut work)
    }

    // ---------------------------------------------------------------- the control circuits, once per host sample

    fn control_step(&mut self) {
        let dt = 1.0 / self.host_rate;
        let gate = self.lines.gate && !self.retrigger;
        if gate && !self.gate_was {
            // touching notes drop the gate for one step, too short for C54 to recover
            if self.retrigger_was {self.circuit.c54 = -self.circuit.c72}
            self.q38_on = true;
            self.circuit.q38_vb = self.circuit.v55 - 0.72;
            self.circuit.q38_vc = self.circuit.v55 - 0.05;
        }
        self.retrigger_was = self.retrigger;
        self.gate_was = gate;
        self.gate_step(dt, gate);
        self.meg_step(dt, gate);
        self.accent_step(dt);
        self.veg_step(dt);
        self.pin1_step();
        self.cutoff_step();
    }

    // Q37, Q36 and C72: the gate the VCA's envelope sees, some 5 ms late
    fn gate_step(&mut self, dt: f64, gate: bool) {
        let circuit = &mut self.circuit;
        let h = dt / 4.0;
        let i_sat = (RAIL - 0.1) / 10e3 + circuit.ie31;
        for _ in 0..4 {
            let mut v = circuit.q36_veb;
            let (mut ic, mut ib, mut dib, mut dr) = (0.0, 0.0, 0.0, 1.0);
            for _ in 0..30 {
                let i = SMALL_IS * exp(v.min(0.95) / VT);
                let di = i / VT;
                let saturated = i > i_sat;
                ic = if saturated {i_sat} else {i};
                ib = i / 300.0 + if saturated {(i - i_sat) / 6.0} else {0.0};
                dib = di * (1.0 / 300.0 + if saturated {1.0 / 6.0} else {0.0});
                let dic = if saturated {0.0} else {di};
                dr = 1.0 + 22.0 * (dic + dib) + 50.0 * dib;
                let step = ((v + 22.0 * (ic + ib) + 50.0 * ib - circuit.c72) / dr).clamp(-0.05, 0.05);
                v -= step;
                if step.abs() < 1e-10 {break}
            }
            circuit.q36_veb = v;
            let i143 = if gate {
                if !self.q38_on {circuit.c54 += ((0.03 - RAIL) - circuit.c54) * self.derived.c54_gate}
                (RAIL - circuit.c72 - 0.03) / 10e3
            } else {
                let i143 = ((-circuit.c72 - circuit.c54) / 30e3).max(0.0);
                circuit.c54 += h * i143 / 0.047e-6;
                i143
            };
            let g = dib / dr + 1.0 / 10e3 + if gate {1.0 / 10e3} else {0.0};
            let f = i143 - circuit.c72 / 10e3 - ib;
            circuit.c72 = (circuit.c72 + h * f / (10e-6 + h * g)).max(0.0);
            circuit.gate_int = ((ic - circuit.ie31) * 10e3).clamp(0.0, RAIL - 0.1);
        }
    }

    // the filter's envelope: C62 charged by the Q38 pulse, discharged through DECAY and three diodes
    fn meg_step(&mut self, dt: f64, gate: bool) {
        self.pulse_step(dt, gate);
        let circuit = &mut self.circuit;
        let c62_farad = self.cal.meg_cap_uf * 1e-6;
        let r_decay = 68e3 + if self.lines.accent {0.0} else {self.derived.r_decay};
        let mut i = 0.0;
        if circuit.c62 > self.derived.diode_string {
            i = circuit.i_meg_fall;
            for _ in 0..30 {
                let a = (i + DIODE_IS) / DIODE_NVT;
                let b = (i + 0.19e-3 + DIODE_IS) / DIODE_NVT;
                let string = 2.0 * DIODE_NVT * ln1p(i / DIODE_IS) + DIODE_NVT * ln1p((i + 0.19e-3) / DIODE_IS);
                let step = (i * r_decay + string - circuit.c62) / (r_decay + 2.0 / a + 1.0 / b);
                i = (i - step).max(0.0);
                if step.abs() < 1e-13 {break}
            }
        }
        circuit.i_meg_fall = i;
        circuit.c62 = (circuit.c62 - i * dt / c62_farad).max(0.0);
        let (raw, ib41) = solve_meg_buffer(circuit.c62, circuit.node_e, circuit.meg_raw, self.lines.accent, &mut circuit.meg_vbe);
        circuit.meg_raw = raw;
        circuit.c62 = (circuit.c62 - ib41 * dt / c62_farad).max(0.0);
        circuit.meg = raw * self.derived.meg_scale;
    }

    // Q38, the pulse at the start of a note, in steps of about 3 us while it conducts
    fn pulse_step(&mut self, dt: f64, gate: bool) {
        const BF: f64 = 300.0;
        const BR: f64 = 5.0;
        const RB: f64 = 50.0;
        const C54: f64 = 0.047e-6;
        let circuit = &mut self.circuit;
        if !gate {self.q38_on = false}
        if !self.q38_on {
            circuit.nc38 = 0.0;
            if circuit.v55 != RAIL {
                circuit.v55 = RAIL - (RAIL - circuit.v55) * exp(-dt / (22.0 * 47e-6));
                if (RAIL - circuit.v55).abs() < 1e-12 {circuit.v55 = RAIL}
            }
            return
        }
        let c62_farad = self.cal.meg_cap_uf * 1e-6;
        let n = (libm::ceil(dt / 3e-6) as usize).max(1);
        let h = dt / n as f64;
        let r54 = 10e3 + h / C54;
        let r37 = 100.0 + h / c62_farad;
        let gb = 1.0 / 10e3 + 1.0 / r54;
        let (mut sum, mut ic, mut vc) = (0.0, 0.0, 0.0);
        for _ in 0..n {
            let nc54 = 0.03 - circuit.c54;
            let (mut x1, mut x2) = (circuit.q38_vb, circuit.q38_vc);
            let (mut ib, mut vb, mut i37) = (0.0, 0.0, 0.0);
            for _ in 0..40 {
                let ef = exp(((circuit.v55 - x1) / VT).min(40.0));
                let er = exp(((x2 - x1) / VT).min(40.0));
                let (i_f, i_r) = (SMALL_IS * (ef - 1.0), SMALL_IS * (er - 1.0));
                let (gf, gr) = (SMALL_IS / VT * ef, SMALL_IS / VT * er);
                ic = i_f - i_r * (1.0 + 1.0 / BR);
                ib = i_f / BF + i_r / BR;
                vb = x1 - RB * ib;
                vc = x2 - ic;
                let (mut g37, mut i36, mut g36) = (0.0, 0.0, 0.0);
                i37 = 0.0;
                if vc > circuit.c62 {
                    circuit.vd_d37 = solve_diode(vc - circuit.c62, r37, circuit.vd_d37);
                    i37 = ((vc - circuit.c62 - circuit.vd_d37) / r37).max(0.0);
                    let slope = diode_slope(circuit.vd_d37);
                    g37 = slope / (1.0 + r37 * slope);
                }
                if vc > circuit.vb32 {
                    circuit.vd_d36q = solve_diode(vc - circuit.vb32, 22e3, circuit.vd_d36q);
                    i36 = ((vc - circuit.vb32 - circuit.vd_d36q) / 22e3).max(0.0);
                    let slope = diode_slope(circuit.vd_d36q);
                    g36 = slope / (1.0 + 22e3 * slope);
                }
                let f1 = ib + (RAIL - vb) / 10e3 - (vb - nc54) / r54;
                let f2 = ic - vc / 22e3 - i36 - i37;
                let (dic1, dic2) = (-gf + gr * (1.0 + 1.0 / BR), -gr * (1.0 + 1.0 / BR));
                let (dib1, dib2) = (-gf / BF - gr / BR, gr / BR);
                let (dvb1, dvb2) = (1.0 - RB * dib1, -RB * dib2);
                let (dvc1, dvc2) = (-dic1, 1.0 - dic2);
                let gl = 1.0 / 22e3 + g36 + g37;
                let (j11, j12) = (dib1 - gb * dvb1, dib2 - gb * dvb2);
                let (j21, j22) = (dic1 - gl * dvc1, dic2 - gl * dvc2);
                let determinant = j11 * j22 - j12 * j21;
                let d1 = ((f1 * j22 - f2 * j12) / determinant).clamp(-1.0, 0.05);
                let d2 = ((j11 * f2 - j21 * f1) / determinant).clamp(-0.05, 1.0);
                x1 -= d1;
                x2 -= d2;
                if d1.abs() < 1e-9 && d2.abs() < 1e-9 {break}
            }
            circuit.q38_vb = x1;
            circuit.q38_vc = x2;
            circuit.c54 = 0.03 - (nc54 + h * (vb - nc54) / r54 / C54);
            circuit.c62 += h * i37 / c62_farad;
            circuit.v55 += h / 47e-6 * ((RAIL - circuit.v55) / 22.0 - ic - ib);
            sum += vc;
        }
        circuit.nc38 = sum / n as f64;
        if ic < 1e-6 && vc < 0.05 {self.q38_on = false}
    }

    // ACCENT's pot, and through D24 and the second gang of RESONANCE the sweep that C13 holds from note to note
    fn accent_step(&mut self, dt: f64) {
        let (circuit, cal) = (&mut self.circuit, &self.cal);
        let x = self.derived.accent;
        let accent = self.lines.accent;
        let v_top = if accent {circuit.meg * x} else {0.0};
        let r_top = if accent {50e3 * x * (1.0 - x) + 200.0} else {50e3 * x + 1.0};
        let w = self.derived.resonance;
        let r1w = cal.vr4b_ohms * w + 10.0;
        let gwc = 1.0 / (cal.vr4b_ohms * (1.0 - w) + 10.0);
        let g72 = 1.0 / cal.r72_ohms;
        let c13_farad = cal.c13_uf * 1e-6;
        let g_cap = c13_farad / dt;
        let gc = gwc * g_cap / (gwc + g_cap);
        let v0 = (gc * circuit.c13 + g72 * circuit.v_sum) / (gc + g72);
        let r_total = 47e3 + r1w + 1.0 / (gc + g72);
        let mut v = circuit.v_acc;
        for _ in 0..8 {
            let drive = v - v0;
            let (mut id, mut did) = (0.0, 0.0);
            if drive > 0.0 {
                circuit.vd_d24 = solve_diode(drive, r_total, circuit.vd_d24);
                id = ((drive - circuit.vd_d24) / r_total).max(0.0);
                did = 1.0 / (r_total + DIODE_NVT / (id + DIODE_IS));
            }
            let f = (v_top - v) / r_top - (v - circuit.c36) / cal.r119_ohms - id;
            let step = f / (-1.0 / r_top - 1.0 / cal.r119_ohms - did);
            v -= step;
            circuit.i_d24 = id;
            if step.abs() < 1e-7 {break}
        }
        circuit.v_acc = v;
        if v - v0 <= 0.0 {circuit.i_d24 = 0.0}
        circuit.c36 += dt / 33e-9 * ((v - circuit.c36) / cal.r119_ohms - circuit.i_acc);
        circuit.sweep_wiper = (circuit.i_d24 + gc * circuit.c13 + g72 * circuit.v_sum) / (gc + g72);
        circuit.c13 += (circuit.sweep_wiper - circuit.c13) * gc * dt / c13_farad;
    }

    // the VCA's envelope: Q32 empties C42 at the start of a note, R123 fills it again
    fn veg_step(&mut self, dt: f64) {
        const BF: f64 = 300.0;
        const BR: f64 = 5.0;
        let circuit = &mut self.circuit;
        let ve = 100.0 * circuit.ib32;
        let c42 = circuit.c42;
        let base = |x: f64| SMALL_IS / BF * junction((x - ve) / VT) + SMALL_IS / BR * junction((x - c42) / VT);
        let mut v = circuit.vb32;
        for _ in 0..30 {
            let vd = &mut circuit.vd_d36;
            let (held, collector) = (circuit.vb32, circuit.nc38);
            let mut net = |x: f64| {
                let mut i134 = 0.0;
                let drive = collector - x;
                if collector > 0.0 && drive > 0.0 {
                    *vd = solve_diode(drive, 22e3, *vd);
                    i134 = ((drive - *vd) / 22e3).max(0.0);
                }
                x - held - dt / 0.1e-6 * (i134 - base(x))
            };
            let value = net(v);
            let slope = (net(v + 1e-6) - value) / 1e-6;
            let step = (value / slope).clamp(-0.05, 0.05);
            v -= step;
            if step.abs() < 1e-9 {break}
        }
        circuit.vb32 = v;
        circuit.ib32 = base(v);
        let vb = v;
        let ib31 = circuit.ib31;
        let forward = SMALL_IS * junction((vb - ve) / VT);
        let node = |x: f64| {
            let i = forward - SMALL_IS * junction((vb - x) / VT) * (1.0 + 1.0 / BR);
            let i_r = (x - ve).max(0.0) / 200.0 + 1e-12;
            let ic = if i > 0.0 {i * i_r / (i + i_r)} else {i};
            x - c42 - dt / 1e-6 * ((RAIL - x) / 1.5e6 + ib31 - ic)
        };
        let mut v = c42;
        for _ in 0..30 {
            let value = node(v);
            let slope = (node(v + 1e-6) - value) / 1e-6;
            let step = (value / slope).clamp(-0.5, 0.5);
            v -= step;
            if step.abs() < 1e-9 {break}
        }
        circuit.c42 = v;
    }

    // the VCA's control pin: Q31's current from the envelope and the accent's through D27
    fn pin1_step(&mut self) {
        let circuit = &mut self.circuit;
        let head = circuit.gate_int - circuit.q31_ve;
        let mut ie = 0.0;
        if head > 0.0 {
            circuit.vd_d35 = solve_diode(head, 222.2e3, circuit.vd_d35);
            ie = ((head - circuit.vd_d35) / 222.2e3).max(0.0);
        }
        let (c36, c42, shift, r120) = (circuit.c36, circuit.c42, self.cal.pin1_shift_v, self.cal.r120_ohms);
        let vd = &mut circuit.vd_d27;
        // (what is left over at the pin, Q31's collector, D27, Q31's base-collector junction)
        let mut solve = |i: f64| {
            let vp = VT * ln1p(i / 5e-16) + 450.0 * i + shift;
            let iec = SMALL_IS * junction((vp - c42) / VT);
            let ic = (ie + iec) / (1.0 + 1.0 / 300.0) - iec * (1.0 + 1.0 / 5.0);
            let drive = c36 - vp;
            let mut id = 0.0;
            if drive > 0.0 {
                *vd = solve_diode(drive, r120, *vd);
                id = ((drive - *vd) / r120).max(0.0);
            }
            (ic + id - i, ic, id, iec)
        };
        let (mut low, mut high) = (0.0, ie + circuit.i_acc + 1e-6);
        for _ in 0..60 {
            if solve(high).0 <= 0.0 {break}
            high *= 2.0;
        }
        let mut i = circuit.i_abc_now.clamp(low, high);
        let mut converged = false;
        for _ in 0..40 {
            let value = solve(i).0;
            if value > 0.0 {low = i} else {high = i}
            let di = 1e-3 * i + 1e-10;
            let slope = (solve(i + di).0 - value) / di;
            let mut next = if slope < 0.0 {i - value / slope} else {0.5 * (low + high)};
            if !(next > low && next < high) {next = 0.5 * (low + high)}
            let done = (next - i).abs() < 1e-11;
            i = next;
            if done || high - low < 1e-11 {
                converged = true;
                break
            }
        }
        for _ in 0..60 {
            if converged {break}
            i = 0.5 * (low + high);
            if solve(i).0 > 0.0 {low = i} else {high = i}
            converged = high - low < 1e-11;
        }
        let (_, ic, id, iec) = solve(i);
        circuit.i_veg = ic;
        circuit.i_acc = id;
        circuit.ie31 = ie;
        circuit.ib31 = ie - ic;
        circuit.q31_ve = c42 + VT * ln1p(((ie + iec) / (1.0 + 1.0 / 300.0)).max(0.0) / SMALL_IS);
        circuit.i_abc_now = ic + id;
    }

    // CUT OFF, ENV MOD and the sweep add up at Q10's base, Q10 and Q11 turn the sum into the ladder's current
    fn cutoff_step(&mut self) {
        let (circuit, cal, derived) = (&mut self.circuit, &self.cal, &self.derived);
        let node_e = circuit.node_e;
        let env = env_mod_pot(derived.env_mod_track, circuit.meg, node_e);
        let g63 = 1.0 / (env.r + cal.r63_ohms);
        let g72 = 1.0 / cal.r72_ohms;
        let g71 = 1.0 / 2.2e3;
        circuit.v_sum = (env.v * g63 + circuit.sweep_wiper * g72 + node_e * g71 + circuit.ib10) / (g63 + g72 + g71);
        let v71 = circuit.v_sum - node_e;
        let pot = cutoff_pot(cal, derived.cutoff_track, node_e);
        let a = exp((v71 / VT).min(30.0));
        let r = pot.r + 100e3 + derived.tm3;
        let mut x = (a * (pot.v - node_e - 0.52) / r).max(1e-12);
        for _ in 0..40 {
            let g = x - a * ((pot.v - node_e - VT * ln(x / SMALL_IS)) / r - x / 300.0);
            let next = (x - g / (1.0 + a * (VT / (x * r) + 1.0 / 300.0))).max(1e-12);
            let done = (next - x).abs() < 1e-6 * x;
            x = next;
            if done {break}
        }
        let ie10 = x / a;
        circuit.ib10 = ie10 / 301.0;
        let i_pot = ie10 + x / 300.0;
        let i63 = (env.v - circuit.v_sum) * g63;
        circuit.node_e = node_e_for((pot.v - i_pot * pot.r - node_e) / pot.lower + ie10
            + (env.v - i63 * env.r - node_e) / env.lower + v71 / 2.2e3 + x);
        circuit.if_now = limit_ladder_current(x, circuit.node_e).max(1e-9);
    }

    // ---------------------------------------------------------------- the oscillator, at twice the inner rate

    #[inline(always)]
    fn saw_step(&mut self) -> f64 {
        let hv = 0.5 / self.fs;
        let circuit = &mut self.circuit;
        if circuit.v_cv != self.ramp_cv {
            self.ramp_cv = circuit.v_cv;
            let octaves = (circuit.v_cv - 2.75) * self.cal.vco_scale + self.derived.tune_octaves + self.cal.tune_cents / 1200.0;
            self.ramp = (1.0 / (110.0 * exp(octaves * core::f64::consts::LN_2)) - FLYBACK).max(8.0 * hv);
        }
        const JUMP: f64 = SAW_TOP - SAW_BOTTOM;
        circuit.phase += hv / self.ramp;
        let mut held = circuit.saw_held;
        if circuit.phase >= 1.0 {
            // a 2 point polyBLEP rounds the jump, what is left of the flyback goes into the next ramp
            let since = (circuit.phase - 1.0) * self.ramp;
            let t = (since / hv).min(1.0);
            circuit.phase = (since - FLYBACK) / self.ramp;
            held += 0.5 * JUMP * t * t;
            circuit.saw_held = SAW_TOP - JUMP * circuit.phase.max(0.0) - 0.5 * JUMP * (1.0 - t) * (1.0 - t);
        } else {
            circuit.saw_held = SAW_TOP - JUMP * circuit.phase;
        }
        held
    }

    // Q8, which shapes the square out of the saw. On the board it also runs while the saw is chosen, here it waits: the
    // saw does not hear it, and its capacitors stay close to where it left them
    #[inline(always)]
    fn square_step(&mut self, saw: f64) -> f64 {
        const G36: f64 = 1.0 / 10e3;
        const G35: f64 = 1.0 / 100e3;
        const G34: f64 = 1.0 / 10e3;
        const G_LOAD: f64 = 1.0 / 222.2e3; // the filter's input
        const IS: f64 = 2e-14;
        const BF: f64 = 250.0;
        const BR: f64 = 5.0;
        const AF: f64 = (1.0 + BF) / BF;
        const AR: f64 = (1.0 + BR) / BR;
        let circuit = &mut self.circuit;
        let g45 = 1.0 / self.cal.r45_ohms;
        let c11 = self.cal.c11_uf * 1e-6 * 2.0 * self.fs;
        let c10 = self.cal.c10_uf * 1e-6 * 2.0 * self.fs;
        let v_load = REFERENCE + circuit.c17;
        let (ve0, q0) = (circuit.q8_ve, circuit.q8_q);
        let (mut ve, mut q, mut vb, mut vc) = (ve0, q0, circuit.q8_vb, circuit.q8_vc);
        let i11 = 1.0 / (c10 + G34);
        let k = -G34 * i11;
        for _ in 0..40 {
            let (af, ar) = ((ve - vb) / VT, (vc - vb) / VT);
            let ef = if af < -50.0 {0.0} else {exp(af.min(40.0))};
            let er = if ar < -50.0 {0.0} else {exp(ar.min(40.0))};
            let i_f = IS * (if af > 40.0 {ef * (1.0 + af - 40.0)} else {ef} - 1.0);
            let i_r = IS * (if ar > 40.0 {er * (1.0 + ar - 40.0)} else {er} - 1.0);
            let (df, dr) = (IS / VT * ef, IS / VT * er);
            let vx = saw - q;
            // the currents into C11, C10, the base and the collector, C10's row eliminated first
            let f0 = (ve - ve0) * c11 - ((RAIL - ve) * g45 - (i_f * AF - i_r));
            let f1 = (q - q0) * c10 - (vx - vb) * G34;
            let f2 = i_f / BF + i_r / BR + (saw - vb) * G35 + (vx - vb) * G34;
            let f3 = i_f - i_r * AR - (vc - REFERENCE) * G36 - G_LOAD * (vc - v_load);
            let (j00, j02, j03) = (c11 + g45 + df * AF, dr - df * AF, -dr);
            let (j20, j22, j23) = (df / BF, -df / BF - dr / BR - G35 - G34 - k * G34, dr / BR);
            let (j30, j32, j33) = (df, dr * AR - df, -dr * AR - G36 - G_LOAD);
            let i00 = 1.0 / j00;
            let (m2, m3) = (j20 * i00, j30 * i00);
            let (mut a, mut b, mut r2) = (j22 - m2 * j02, j23 - m2 * j03, -f2 + k * f1 + m2 * f0);
            let (mut c, mut e, mut r3) = (j32 - m3 * j02, j33 - m3 * j03, -f3 + m3 * f0);
            if c.abs() > a.abs() {
                core::mem::swap(&mut a, &mut c);
                core::mem::swap(&mut b, &mut e);
                core::mem::swap(&mut r2, &mut r3);
            }
            let ia = 1.0 / a;
            let m = c * ia;
            let d3 = (r3 - m * r2) / (e - m * b);
            let d2 = (r2 - b * d3) * ia;
            let d0 = (-f0 - j02 * d2 - j03 * d3) * i00;
            let d1 = (-f1 - G34 * d2) * i11;
            ve += d0.clamp(-1.0, 1.0);
            q += d1.clamp(-2.0, 2.0);
            vb += d2.clamp(-0.5, 0.5);
            vc += d3.clamp(-2.0, 2.0);
            if d0.abs() + d2.abs() + d3.abs() < 1e-7 {break}
        }
        circuit.q8_ve = ve;
        circuit.q8_q = q;
        circuit.q8_vb = vb;
        circuit.q8_vc = vc;
        vc
    }

    // ---------------------------------------------------------------- filter, VCA

    // the ladder with Q21 and the resonance in one implicit step, `x_in` is Q12's left base over its bias node
    #[inline(always)]
    fn filter_step(&mut self, x_in: f64, i_f: f64) {
        const LOOP_FOLLOWER: f64 = 0.989 * 0.977;
        const DIVIDER: f64 = 2.2 / 12.2;
        let h = 1.0 / self.fs;
        let (circuit, derived) = (&mut self.circuit, &self.derived);
        // the wiper of RESONANCE with its two loads, Q18 through C15 and the VCA through C22
        let kr = derived.resonance;
        let r_wiper = kr * (1.0 - kr) * 50e3;
        let g15 = 1.0 / 98e3;
        let g22 = 1.0 / (102.2e3 * (1.0 + h / (2.0 * 102.2e3 * 10e-9)));
        let loaded = 1.0 / (1.0 + r_wiper * (derived.hp15.a * g15 + g22));
        let loss = i_f / self.cal.res_loss_i;
        let res_wiper = kr * loaded / (1.0 + loss * loss);
        circuit.res_wiper0 = r_wiper * (circuit.c22 * g22 + circuit.s15 * derived.hp15.a * g15) * loaded;

        // feedback = gain tanh(w / 2 VT) + offset with w = a25 u4 + b25
        let (a25, b25) = (derived.hp25.a, -circuit.s25 * derived.hp25.a);
        let (a14, b14) = (derived.hp14.a, -circuit.s14 * derived.hp14.a);
        let a15 = derived.hp15.a;
        let b15 = -circuit.s15 * a15 + a15 * circuit.res_wiper0;
        let (a23, b23) = (derived.hp23.a, -circuit.s23 * derived.hp23.a);
        let gain = DIVIDER * a23 * LOOP_FOLLOWER * a15 * res_wiper * a14 * derived.amp_gain;
        let offset = DIVIDER * (a23 * LOOP_FOLLOWER * (a15 * res_wiper * b14 + b15) + b23) - DIVIDER * a23 * circuit.v16;
        let ladder = Ladder {
            kc: [i_f * (0.5 / 0.018e-6), i_f * (0.5 / 0.033e-6), i_f * (0.5 / 0.033e-6), i_f * (0.5 / 0.033e-6)],
            g_top: 1.0 / (derived.r_load * 0.033e-6), a: a25, b: b25, gain, offset, x_in
        };
        let mut un = [0.0; 4];
        for i in 0..4 {un[i] = circuit.u[i] + h * (1.5 * circuit.f_prev[i] - 0.5 * circuit.f_prev2[i])}
        let mut tc = [0.0; 5];
        if !ladder.step(&circuit.u, &circuit.f_prev, h, &mut un, &mut tc) {
            ladder.step_in_parts(&circuit.u, &circuit.f_prev, h, &mut un, &mut tc)
        }
        circuit.f_prev2 = circuit.f_prev;
        circuit.f_prev = ladder.derivatives(&tc, &un);
        circuit.u = un;
        let w = derived.hp25.process(&mut circuit.s25, un[3]);
        let amp = derived.amp_gain * tanh(w * (0.5 / VT));
        circuit.vcf_out = derived.hp14.process(&mut circuit.s14, amp);
        circuit.vcf_wiper = res_wiper * circuit.vcf_out + circuit.res_wiper0;
        let q18 = derived.hp15.process(&mut circuit.s15, circuit.vcf_wiper);
        let v23 = derived.hp23.process(&mut circuit.s23, LOOP_FOLLOWER * q18 - circuit.v16);
        circuit.v16 += h / 10e-6 * (x_in / 2.2e3 + v23 / 12.2e3 - circuit.v16 / 2.2e3);
    }

    // the BA662 with its noise, the turn-on of its mirrors and where it saturates
    #[inline(always)]
    fn vca_step(&mut self, i_abc: f64) -> f64 {
        const R1: f64 = 222.2e3;
        const R2: f64 = 102.2e3;
        const C: f64 = 10e-9;
        let h = 1.0 / self.fs;
        let i1 = (self.circuit.vcf_out - self.circuit.c21) / (R1 * (1.0 + h / (2.0 * R1 * C)));
        let i2 = (self.circuit.vcf_wiper - self.circuit.c22) / (R2 * (1.0 + h / (2.0 * R2 * C)));
        self.circuit.c21 += h / C * i1;
        self.circuit.c22 += h / C * i2;
        let v_in = 2.2e3 * (i1 + i2) + self.derived.noise_sigma * self.gaussian();
        let t = tanh(v_in / (1.0 + i_abc / 2.5e-3) / (2.0 * VT));
        let half = 0.5 * 0.985 * i_abc;
        let (cal, circuit) = (&self.cal, &mut self.circuit);
        let leak = 1e-9 / cal.vca_node_leak_gohm;
        let ip = mirror(&mut circuit.pnp_v, &mut circuit.pnp_i, &mut self.pnp_follows, cal.vca_pnp_node_pf * 1e-12 * self.fs, leak, half);
        let i_n = mirror(&mut circuit.npn_v, &mut circuit.npn_i, &mut self.npn_follows, cal.vca_npn_node_pf * 1e-12 * self.fs, leak,
            ip * (1.0 - t));
        let v = (ip * (1.0 + t) - i_n) * 52.5e3;
        sharp_limit(v, if v >= 0.0 {self.derived.vca_top.min(cal.vca_sat_v)} else {4.5 * cal.vca_swing})
    }

    #[inline(always)]
    fn gaussian(&mut self) -> f64 {
        let first = self.uniform().max(1e-300);
        let second = self.uniform();
        libm::sqrt(-2.0 * ln(first)) * libm::cos(2.0 * PI * second)
    }

    #[inline(always)]
    fn uniform(&mut self) -> f64 {
        self.noise ^= self.noise >> 12;
        self.noise ^= self.noise << 25;
        self.noise ^= self.noise >> 27;
        (self.noise.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }
}

struct Ladder {
    kc: [f64; 4],
    g_top: f64,
    a: f64,
    b: f64,
    gain: f64,
    offset: f64,
    x_in: f64
}

impl Ladder {
    #[inline(always)]
    fn derivatives(&self, tc: &[f64; 5], un: &[f64; 4]) -> [f64; 4] {
        [
            self.kc[0] * (tc[0] - tc[1]),
            self.kc[1] * (tc[1] - tc[2]),
            self.kc[2] * (tc[2] - tc[3]),
            self.kc[3] * (tc[3] - tc[4]) - (self.a * un[3] + self.b) * self.g_top
        ]
    }

    // one trapezoidal step of length `hs` from `u0`, Newton from the guess in `un`, `tc` gets the tanh terms at the end
    #[inline(always)]
    fn step(&self, u0: &[f64; 4], f0: &[f64; 4], hs: f64, un: &mut [f64; 4], tc: &mut [f64; 5]) -> bool {
        const K: f64 = 0.5 / VT;
        let hh = 0.5 * hs;
        let kc = &self.kc;
        for _ in 0..8 {
            let mut t = [(self.a * un[3] + self.b) * K, (un[0] - un[1]) * K, (un[1] - un[2]) * K, (un[2] - un[3]) * K, un[3] * K, 0.0];
            for value in t.iter_mut() {*value = tanh(*value)}
            let [amp, t1, t2, t3, t4, _] = t;
            let feedback_slope = self.gain * (1.0 - amp * amp) * K * self.a;
            let t0 = tanh((self.x_in - (self.gain * amp + self.offset)) * K);
            let f = self.derivatives(&[t0, t1, t2, t3, t4], un);
            let mut d = [0.0; 4];
            for i in 0..4 {d[i] = -(un[i] - u0[i] - hh * (f[i] + f0[i]))}
            let slope = |t: f64| (1.0 - t * t) * K;
            let (d0, d1, d2, d3, d4) = (slope(t0), slope(t1), slope(t2), slope(t3), slope(t4));
            // (1 - hh J) d = -F: three diagonals and the feedback in the corner
            let (m00, m01, m03) = (1.0 + hh * kc[0] * d1, -hh * kc[0] * d1, hh * kc[0] * d0 * feedback_slope);
            let (m10, m12) = (-hh * kc[1] * d1, -hh * kc[1] * d2);
            let (m21, m23) = (-hh * kc[2] * d2, -hh * kc[2] * d3);
            let m32 = -hh * kc[3] * d3;
            let e1 = m10 / m00;
            let m11 = 1.0 + hh * kc[1] * (d1 + d2) - e1 * m01;
            let m13 = -e1 * m03;
            d[1] -= e1 * d[0];
            let e2 = m21 / m11;
            let m22 = 1.0 + hh * kc[2] * (d2 + d3) - e2 * m12;
            let m23 = m23 - e2 * m13;
            d[2] -= e2 * d[1];
            let e3 = m32 / m22;
            let m33 = 1.0 + hh * (kc[3] * (d3 + d4) + self.a * self.g_top) - e3 * m23;
            d[3] = (d[3] - e3 * d[2]) / m33;
            d[2] = (d[2] - m23 * d[3]) / m22;
            d[1] = (d[1] - m12 * d[2] - m13 * d[3]) / m11;
            d[0] = (d[0] - m01 * d[1] - m03 * d[3]) / m00;
            let mut largest = 0.0f64;
            for i in 0..4 {
                un[i] += d[i].clamp(-0.1, 0.1);
                largest = largest.max(d[i].abs());
            }
            if largest < 1e-10 {
                // the tanh terms where the step ends, to first order
                *tc = [
                    t0,
                    t1 + d1 * (d[0] - d[1]),
                    t2 + d2 * (d[1] - d[2]),
                    t3 + d3 * (d[2] - d[3]),
                    t4 + d4 * d[3]
                ];
                return true
            }
        }
        let feedback = self.gain * tanh((self.a * un[3] + self.b) * K) + self.offset;
        *tc = [
            tanh((self.x_in - feedback) * K),
            tanh((un[0] - un[1]) * K),
            tanh((un[1] - un[2]) * K),
            tanh((un[2] - un[3]) * K),
            tanh(un[3] * K)
        ];
        false
    }

    // the safety net: the same step in 2, 4, 8 and 16 parts
    #[cold]
    fn step_in_parts(&self, u: &[f64; 4], f_prev: &[f64; 4], h: f64, un: &mut [f64; 4], tc: &mut [f64; 5]) {
        for parts in [2usize, 4, 8, 16] {
            let hs = h / parts as f64;
            let (mut us, mut f, mut f_before) = (*u, *f_prev, *f_prev);
            let mut converged = true;
            for part in 0..parts {
                if !converged && parts < 16 {break}
                for i in 0..4 {un[i] = us[i] + hs * if part == 0 {f[i]} else {1.5 * f[i] - 0.5 * f_before[i]}}
                converged &= self.step(&us, &f, hs, un, tc);
                f_before = f;
                f = self.derivatives(tc, un);
                us = *un;
            }
            if converged {return}
        }
    }
}

struct Pot {
    v: f64, // the wiper's open voltage
    r: f64, // and resistance
    lower: f64 // from the wiper down to node E
}

fn cutoff_track(cal: &Calibration, x: f64) -> f64 {taper_a(x, cal.cutoff_taper_mid, cal.cutoff_taper_shape, cal.cutoff_knee)}

fn env_mod_track(cal: &Calibration, x: f64) -> f64 {taper_a(x, cal.env_mod_taper_mid, cal.env_mod_taper_shape, cal.env_mod_knee)}

fn pot(track: f64, foot: f64, top: f64, node_e: f64) -> Pot {
    let lower = foot + 50e3 * track + 1.0;
    let upper = 50e3 * (1.0 - track) + 1.0;
    Pot {v: node_e + (top - node_e) * lower / (lower + upper), r: lower * upper / (lower + upper), lower}
}

fn cutoff_pot(cal: &Calibration, track: f64, node_e: f64) -> Pot {pot(track, cal.r47_ohms, RAIL, node_e)}

fn env_mod_pot(track: f64, meg: f64, node_e: f64) -> Pot {pot(track, 10e3, meg, node_e)}

// Q9's emitter, which sinks the converter's currents
fn node_e_for(ie9: f64) -> f64 {
    let ie9 = ie9.max(1e-9);
    REFERENCE / 2.0 + ie9 / 301.0 * 5e3 + VT * ln(ie9 / SMALL_IS + 1.0)
}

// Q11 saturates once R69's drop brings its collector down to node E, near 0.63 mA
fn limit_ladder_current(i: f64, node_e: f64) -> f64 {
    if i < 300e-6 {return i}
    let headroom = |x: f64| REFERENCE - VT * ln(0.5 * x / 8.4e-14) - node_e;
    let mut x = i.min(headroom(600e-6) / 2.2e3);
    for _ in 0..40 {
        let saturated = i * (1.0 + 1.0 / 5.0) * exp((-(headroom(x) - 2.2e3 * x) / VT).min(40.0));
        let step = (x - i + saturated) / (1.0 + saturated * (2.2e3 / VT + 1.0 / x));
        x = (x - step).max(1e-6);
        if step.abs() < 1e-9 * x {break}
    }
    x
}

// the Darlington Q41/Q40 from C62 into J39 and the pots: its output and the current it draws from C62
fn solve_meg_buffer(c62: f64, node_e: f64, previous: f64, accent: bool, vbe: &mut f64) -> (f64, f64) {
    const BF: f64 = 300.0;
    const VAF: f64 = 100.0;
    const BJ: f64 = 0.89e-3;
    const VP: f64 = 1.5;
    const LAMBDA: f64 = 0.01;
    let early40 = 1.0 + (RAIL - previous).max(0.0) / VAF;
    let early41 = 1.0 + (RAIL - previous - 0.65).max(0.0) / VAF;
    let g_accent = if accent {1.0 / 50e3} else {0.0};
    let s41 = SMALL_IS * (1.0 + 1.0 / BF) * early41;
    let (mut meg, mut ie41) = (previous, 0.0);
    for _ in 0..40 {
        let e = exp((*vbe / VT).min(40.0));
        ie41 = SMALL_IS / BF * (e - 1.0);
        let ie40 = SMALL_IS * (e - 1.0) * early40 + ie41;
        let die40 = SMALL_IS * e / VT * (early40 + 1.0 / BF);
        let die41 = SMALL_IS / BF * e / VT;
        let y = VT * ln1p(ie41.max(-0.999 * s41) / s41);
        meg = c62 - *vbe - y - 50.0 * ie41;
        let dmeg = -1.0 - VT * die41 / (s41 + ie41) - 50.0 * die41;
        let (ij, dj) = if meg >= VP {
            (BJ * VP * VP * (1.0 + LAMBDA * meg), BJ * VP * VP * LAMBDA)
        } else {
            (BJ * meg * (2.0 * VP - meg) * (1.0 + LAMBDA * meg),
             BJ * ((2.0 * VP - 2.0 * meg) * (1.0 + LAMBDA * meg) + meg * (2.0 * VP - meg) * LAMBDA))
        };
        let balance = ij + (meg - node_e) / 60e3 + meg * g_accent - ie40;
        let step = (balance / ((dj + 1.0 / 60e3 + g_accent) * dmeg - die40)).clamp(-0.05, 1.0);
        *vbe -= step;
        if step.abs() < 1e-11 {break}
    }
    (meg, ie41 / (1.0 + BF))
}

// the input node of a Wilson mirror in the BA662: filling it at the start of a note is the 303's click. Returns what it
// passes on, `c` is its capacitance over a sample
#[inline(always)]
fn mirror(v: &mut f64, held: &mut f64, follows: &mut bool, c: f64, leak: f64, input: f64) -> f64 {
    const IS: f64 = 5e-16;
    const N2VT: f64 = 2.0 * VT;
    let fast = input > 20.0 * c * N2VT;
    if *follows {
        if fast {
            *held = input;
            return input
        }
        *follows = false;
        *v = N2VT * ln1p(*held / IS);
    }
    let x0 = *v;
    if x0 < 0.25 {
        let x = (c * x0 + input.max(0.0)) / (c + leak);
        if x < 0.25 {
            *v = x;
            return IS * x / N2VT
        }
    }
    let mut x = x0;
    let mut e = IS * exp(x0 / N2VT);
    if e - IS + leak * x0 - input < 0.0 {
        x = x0.max(N2VT * ln1p(input.max(0.0) / IS));
        e = IS * exp(x / N2VT);
    }
    for _ in 0..60 {
        let step = (c * (x - x0) - input + e - IS + leak * x) / (c + e / N2VT + leak);
        x -= step;
        if step < 1e-9 {break}
        e = IS * exp(x / N2VT);
    }
    *v = x;
    let output = input - c * (x - x0) - leak * x;
    if fast && (input - output).abs() < 1e-2 * input {
        *follows = true;
        *held = input;
    }
    output
}
