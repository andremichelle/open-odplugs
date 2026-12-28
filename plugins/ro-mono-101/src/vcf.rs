//! The IR3109 filter with its resonance loop (core/vcf_ir3109.cpp): four OTA stages, the phase splitter TR26, the follower
//! TR27 and the diode clamp D30/D31, solved together for every sample by Newton's method. Voltages are against the bus.

use crate::circuit::{DIODE_IS, DIODE_N, V14, VT};
use crate::fast::{exp, expm1, ln, ln1p, sqrt, sqrt4, tan};

const CAPACITY: f64 = 240e-12 + 2.65e-12;
const OTA_GMRO: f64 = 33.7e3;
const LOW: f64 = -5.0; // the rails, a guard
const HIGH: f64 = 4.0;
const SOURCE_TOP: f64 = 3.8;
const BETA: f64 = 300.0;
const BUFFER_K: f64 = 1e-3;
const BUFFER_VTO: f64 = 2.3;
const BUFFER_LAMBDA: f64 = 0.01;
const G113: f64 = 1.0 / 15e3;
const G68: f64 = 1.0 / 68e3;
const G129: f64 = 1.0 / 5.6e3;
const G137: f64 = 1.0 / 33e3;
const G560: f64 = 1.0 / 560.0;
const G2: f64 = 2.0 * G68 + G560;
const NEXT: f64 = G68 / G2; // an output into the next stage's input
const R131: f64 = 10e3;
const R136: f64 = 15e3;
const R130: f64 = 150e3;
const R139: f64 = 1e3;
const COUPLING: f64 = 10e-6;
const TWO_VT: f64 = 2.0 * VT;
const NVT: f64 = DIODE_N * VT;
const BAND: f64 = 20.0 * VT;
const MAX_PARTS: usize = 16;

const SOFT: f64 = 0.05;

#[inline(always)]
fn softplus(z: f64) -> f64 {
    if z > 20.0 * SOFT {z} else if z < -20.0 * SOFT {0.0} else {SOFT * ln1p(exp(z / SOFT))}
}

#[inline(always)]
fn sigmoid(z: f64) -> f64 {
    if z > 20.0 * SOFT {1.0} else if z < -20.0 * SOFT {0.0} else {1.0 / (1.0 + exp(-z / SOFT))}
}

fn asinh(x: f64) -> f64 {
    let size = x.abs();
    ln(size + sqrt(size * size + 1.0)).copysign(x)
}

/// the P-MOS follower behind each stage: its load, less the pull-up's current
struct Buffers {
    a: [f64; 4],
    b: [f64; 4],
    k: [f64; 4],
    rest: [f64; 4], // the capacitors at rest
    gain: [f64; 4]
}

impl Buffers {
    const KW: f64 = BUFFER_K * BUFFER_LAMBDA;

    fn new() -> Self {
        let mut buffers = Self {a: [0.0; 4], b: [0.0; 4], k: [0.0; 4], rest: [0.0; 4], gain: [1.0; 4]};
        for stage in 0..4 {
            let pull_up = stage % 2 == 0;
            let load = if stage == 3 {G68 + 1.0 / 100e3 + 1.0 / R130} else {2.0 * G68};
            buffers.a[stage] = if pull_up {4.0 / 20e3} else {0.3687e-3};
            buffers.b[stage] = load + if pull_up {1.0 / 20e3} else {1.0 / 123e3};
            let overdrive = sqrt(2.0 * buffers.a[stage] / (BUFFER_K * (1.0 + BUFFER_LAMBDA * 5.0)));
            buffers.k[stage] = BUFFER_K * (1.0 + BUFFER_LAMBDA * (5.0 + overdrive));
            buffers.rest[stage] = -(BUFFER_VTO + overdrive);
        }
        buffers.gain = buffers.apply(&buffers.rest).1;
        buffers
    }

    /// the outputs and their slopes
    #[inline(always)]
    fn apply(&self, x: &[f64; 4]) -> ([f64; 4], [f64; 4]) {
        let (mut y, mut slope) = ([0.0; 4], [0.0; 4]);
        let (mut w, mut q, mut under) = ([0.0; 4], [0.0; 4], [0.0; 4]);
        for stage in 0..4 {
            let b = self.b[stage];
            w[stage] = x[stage] + BUFFER_VTO;
            q[stage] = self.a[stage] - b * w[stage];
            under[stage] = b * b + 2.0 * (self.k[stage] + Self::KW * w[stage]) * q[stage].max(0.0);
        }
        let root = sqrt4(under);
        for stage in 0..4 {
            let b = self.b[stage];
            let s = 2.0 * q[stage] / (b + root[stage]);
            y[stage] = w[stage] + s;
            slope[stage] = 1.0 - (b + 0.5 * Self::KW * s * s) / root[stage];
        }
        for stage in 0..4 {
            if q[stage] <= 0.0 { // cut off, the pull-up alone against the load
                y[stage] = self.a[stage] / self.b[stage];
                slope[stage] = 0.0;
            }
        }
        for stage in [1, 3] {
            let z = y[stage] - SOURCE_TOP;
            slope[stage] *= 1.0 - sigmoid(z);
            y[stage] -= softplus(z);
        }
        (y, slope)
    }
}

/// what the filter makes of the control current
struct Tuning {
    amps: f64,
    stage: [f64; 4],
    leak: [f64; 4],
    low: f64, // where the outputs of the OTAs saturate
    high: f64
}

/// TR26 and TR27 at rest
struct Loop {
    gain: f64,
    follow: f64,
    back: f64,
    amps: f64,
    saturation: f64,
    low: f64,
    high: f64
}

impl Loop {
    fn new() -> Self {
        let amps26 = (5.0 - 0.62) / R131;
        let emitter = 1.0 / (1.0 / R131 + 1.0 / R130);
        let follow = emitter / (emitter + VT / amps26);
        let collector = V14 - (amps26 + 0.196e-3) * 1e3 - R136 * amps26;
        let amps = (collector - 0.62) * G137;
        let load = 1.0 / (G137 + 1.0 / (5.6e3 + 15e3));
        let input = (BETA + 1.0) * (VT / amps + load);
        let share = BETA / (BETA + 1.0) * input / (input + R136);
        Self {
            gain: R136 * (1.0 / R131 + 1.0 / R130) * follow * share, follow, back: R136 / R130 * share, amps,
            saturation: 5.0 - 0.62 + 0.15 - collector, low: -(collector - 0.62), high: V14 - (collector - 0.62)
        }
    }
}

#[derive(Clone, Copy)]
struct Memory {
    x: [f64; 6], // the four capacitors, the diodes' node and TR27's emitter
    last: [f64; 6],
    slopes: [f64; 4],
    c45: f64,
    c52: f64
}

struct Input {
    amps: f64,
    resonance: f64,
    volts: f64,
    conductance: f64
}

pub struct Vcf {
    step: f64,
    buffers: Buffers,
    resonance: Loop,
    tuning: Tuning,
    diode_limit: f64,
    memory: Memory,
    before: [f64; 6], // the sample before the last, for the prediction
    outputs: [f64; 4],
    c53: f64,
    pin3: f64,
    charged: bool,
    pub retries: u32,
    pub failures: u32
}

impl Vcf {
    pub fn new(rate: f64) -> Self {
        let mut vcf = Self {
            step: 1.0 / rate, buffers: Buffers::new(), resonance: Loop::new(),
            tuning: Tuning {amps: -1.0, stage: [0.0; 4], leak: [0.0; 4], low: LOW, high: HIGH},
            diode_limit: NVT * asinh(2e-3 / (2.0 * DIODE_IS)),
            memory: Memory {x: [0.0; 6], last: [0.0; 6], slopes: [0.0; 4], c45: 0.0, c52: 0.0},
            before: [0.0; 6], outputs: [0.0; 4], c53: 0.0, pin3: 0.0, charged: false, retries: 0, failures: 0
        };
        vcf.reset();
        vcf
    }

    pub fn reset(&mut self) {
        let [a, b, c, d] = self.buffers.rest;
        let rest = [a, b, c, d, 0.0, 0.0];
        self.memory = Memory {x: rest, last: rest, slopes: [0.0; 4], c45: 0.0, c52: 0.0};
        self.before = rest;
        self.outputs = [0.0; 4];
        self.c53 = 0.0;
        self.pin3 = 0.0;
        self.charged = false;
    }

    /// charges the capacitor between mixer and filter, which else takes the first sample
    pub fn charge(&mut self, volts: f64) {
        self.memory.c45 = volts;
        self.charged = true;
    }

    fn tune(&mut self, amps: f64) {
        let log = ln(amps.max(1e-18));
        let gain = 1.02213 * (1.0 - 1.433e-3 * (log + 13.815510557964274));
        let ideal = amps / CAPACITY;
        for stage in 0..4 {
            if stage == 2 { // the same buffer as the first
                self.tuning.stage[2] = self.tuning.stage[0];
                self.tuning.leak[2] = self.tuning.leak[0];
                continue;
            }
            // the bilinear transform put right at the pole
            let half = self.buffers.gain[stage] * gain * ideal * G68 / (G2 * TWO_VT) * self.step * 0.5;
            let warp = if half > 1e-6 {let half = half.min(1.4); tan(half) / half} else {1.0};
            self.tuning.stage[stage] = ideal * gain * warp;
            self.tuning.leak[stage] = ideal * warp / (TWO_VT * OTA_GMRO);
        }
        const LN_HALF_IS: f64 = 34.848_022_645_278_306; // ln(0.5 / 3.67e-16 A)
        let junction = VT * (log + LN_HALF_IS);
        self.tuning.low = -5.0 + junction;
        self.tuning.high = 4.0 - junction;
        self.tuning.amps = amps;
    }

    // the mirrors saturate near the rails: the change of an OTA's current and its slopes
    fn saturate(&self, t: f64, x: f64) -> (f64, f64, f64) {
        let (p, q) = (1.0 + t, 1.0 - t);
        let (mut low, mut low_p, mut low_x) = (p, 1.0, 0.0);
        let (mut high, mut high_q, mut high_x) = (q, 1.0, 0.0);
        let (above, below) = (x - self.tuning.low, self.tuning.high - x);
        if above < BAND {
            let a = exp((above / VT).max(-700.0));
            let s = a + p;
            low = p * (a - p) / s;
            low_p = (a * a - 2.0 * p * a - p * p) / (s * s);
            low_x = 2.0 * p * p * a / (VT * s * s);
        }
        if below < BAND {
            let b = exp((below / VT).max(-700.0));
            let s = b + q;
            high = q * (b - q) / s;
            high_q = (b * b - 2.0 * q * b - q * q) / (s * s);
            high_x = -2.0 * q * q * b / (VT * s * s);
        }
        (0.5 * ((high - q) - (low - p)), 1.0 - 0.5 * (high_q + low_p), 0.5 * (high_x - low_x))
    }

    // one step from the memory. `linear` above 0 predicts from the last change, for the short steps of a retry
    #[inline(always)]
    fn solve(&mut self, input: &Input, linear: f64) -> bool {
        let half = self.step * 0.5;
        let r1 = 1.0 / (input.conductance + G113 + G68 + G560);
        if input.amps != self.tuning.amps {self.tune(input.amps)}
        let Tuning {stage, leak, low, high, ..} = self.tuning;
        let previous = self.memory;
        let mix = input.conductance * (input.volts - previous.c45);
        let a = input.resonance;
        let Loop {gain, follow, back, amps: amps27, saturation, low: emitter_low, high: emitter_high} = self.resonance;
        let node = back * (self.c53 + self.pin3);
        let rest = self.buffers.rest;
        let limit = self.diode_limit;

        let mut x = [0.0; 6];
        for index in 0..6 {
            let change = previous.x[index] - previous.last[index];
            x[index] = if linear > 0.0 {previous.x[index] + linear * change} else {3.0 * change + self.before[index]};
        }
        let (bottom, top) = (low.max(LOW), high.min(HIGH));
        for index in 0..4 {x[index] = x[index].max(bottom).min(top)}
        x[4] = x[4].max(-limit).min(limit);
        x[5] = x[5].max(emitter_low).min(emitter_high);

        let (mut y, mut slope) = ([0.0; 4], [0.0; 4]);
        let (mut u, mut f, mut kf) = ([0.0; 4], [0.0; 4], [0.0; 4]);
        let mut dx = [0.0; 6];
        let mut converged = false;
        for _ in 0..32 {
            let capacitors = [x[0], x[1], x[2], x[3]];
            (y, slope) = self.buffers.apply(&capacitors);
            let (d, e) = (x[4], x[5]);
            u = [(mix + d * G113 + y[0] * G68) * r1, (y[0] + y[1]) * NEXT, (y[1] + y[2]) * NEXT, (y[2] + y[3]) * NEXT];
            let mut t = [0.0; 4];
            let (mut extra, mut by_input, mut by_volts) = ([0.0; 4], [0.0; 4], [0.0; 4]);
            for index in 0..4 {
                let twice = (2.0 / TWO_VT * u[index]).max(-40.0).min(40.0);
                let power = expm1(twice);
                t[index] = power / (power + 2.0);
            }
            for index in 0..4 {
                let bent = (1.0 - t[index] * t[index]) * (1.0 / TWO_VT);
                f[index] = -stage[index] * t[index] - leak[index] * (x[index] - rest[index]);
                kf[index] = -stage[index] * bent;
                by_input[index] = half * kf[index];
            }
            for index in 0..4 {
                if x[index] - low < BAND || high - x[index] < BAND {
                    let (change, by_t, by_x) = self.saturate(t[index], x[index]);
                    let k = self.step * stage[index];
                    extra[index] = k * change;
                    by_input[index] += k * by_t * (1.0 - t[index] * t[index]) / TWO_VT;
                    by_volts[index] = k * by_x;
                }
            }
            // TR26's collector, which saturates
            let open = -gain * a * y[3] + node;
            let least = saturation + follow * a * y[3];
            let collector = least + softplus(open - least);
            let by_y4 = follow * a - sigmoid(open - least) * (gain + follow) * a;
            // TR27
            let z = (collector - e) / VT;
            let power = exp(z.min(40.0));
            let emitter = amps27 * power * if z > 40.0 {z - 39.0} else {1.0};
            let by_emitter = amps27 * power / VT;
            // the diodes
            let up = exp((d / NVT).max(-40.0).min(40.0));
            let down = 1.0 / up;
            let diode = DIODE_IS * (up - down);
            let by_diode = DIODE_IS * (up + down) / NVT;
            let through = (e - previous.c52 - d) * G129;

            let mut b = [0.0; 4];
            for index in 0..4 {b[index] = previous.x[index] - x[index] + half * (f[index] + previous.slopes[index]) + extra[index]}
            let b4 = diode - through + (d - u[0]) * G113;
            let b5 = amps27 - emitter + e * G137 + through;

            // each capacitor hangs on the one before, which leaves two equations for the diodes' node and the emitter
            let by_first = slope[0] * G68 * r1;
            let by_node = G113 * r1;
            let j00 = 1.0 - by_input[0] * by_first + half * leak[0] - by_volts[0];
            let mut alpha = [b[0] / j00, 0.0, 0.0, 0.0];
            let mut beta = [by_input[0] * by_node / j00, 0.0, 0.0, 0.0];
            for index in 1..4 {
                let coupling = by_input[index] * NEXT;
                let below = -coupling * slope[index - 1];
                let own = 1.0 / (1.0 - coupling * slope[index] + half * leak[index] - by_volts[index]);
                alpha[index] = (b[index] - below * alpha[index - 1]) * own;
                beta[index] = -below * beta[index - 1] * own;
            }
            let j40 = by_first * G113;
            let j53 = by_emitter * by_y4 * slope[3];
            let ma = -G129 - by_diode - (1.0 - by_node) * G113 + j40 * beta[0];
            let mp = b4 - j40 * alpha[0];
            let mc = G129 + j53 * beta[3];
            let md = -by_emitter - G137 - G129;
            let mq = b5 - j53 * alpha[3];
            let determinant = ma * md - G129 * mc;
            if !(determinant.abs() > 1e-300 && determinant.is_finite()) {break}
            dx[4] = (mp * md - G129 * mq) / determinant;
            dx[5] = (ma * mq - mc * mp) / determinant;
            for index in 0..4 {dx[index] = alpha[index] + beta[index] * dx[4]}

            // the junctions step in current, not in voltage
            if d.abs() > 3.0 * NVT {
                let next = diode + by_diode * dx[4];
                if next * diode > 0.0 {dx[4] = NVT * asinh(next / (2.0 * DIODE_IS)) - d}
            }
            if z < 40.0 {
                let moved = by_y4 * slope[3] * dx[3];
                let change = moved - dx[5];
                if change.abs() > 0.25 * VT {
                    let next = emitter + by_emitter * change;
                    if next > 0.0 {dx[5] = moved - VT * ln(next / emitter)}
                }
            }
            let mut limited = dx[4].abs() > 0.3 || (x[4] + dx[4]).abs() > limit || dx[5].abs() > 0.5;
            dx[4] = (x[4] + dx[4].max(-0.3).min(0.3)).max(-limit).min(limit) - x[4];
            dx[5] = dx[5].max(-0.5).min(0.5);
            for index in 0..4 {
                let wanted = dx[index];
                dx[index] = wanted.max(-1.0).min(1.0);
                // a step across the knee of a mirror stops on it
                let (from, to) = (x[index], x[index] + dx[index]);
                const KNEE: f64 = VT * core::f64::consts::LN_2;
                if dx[index].abs() > 2.0 * VT && (from.min(to) < low + KNEE || from.max(to) > high - KNEE) {
                    let knee_low = low + VT * ln((1.0 + t[index]).max(1e-30));
                    let knee_high = high - VT * ln((1.0 - t[index]).max(1e-30));
                    if (from - knee_low) * (to - knee_low) < 0.0 {
                        dx[index] = knee_low - from
                    } else if (from - knee_high) * (to - knee_high) < 0.0 {
                        dx[index] = knee_high - from
                    }
                }
                limited |= dx[index] != wanted;
            }
            let mut largest = 0.0f64;
            for index in 0..6 {
                x[index] += dx[index];
                largest = largest.max(dx[index].abs());
            }
            if largest < 1e-7 || (largest < 1e-4 && !limited) {
                converged = true;
                break
            }
        }

        self.before = previous.last;
        let memory = &mut self.memory;
        memory.last = previous.x;
        let mut held = false;
        for index in 0..4 {
            x[index] = x[index].clamp(LOW, HIGH);
            held |= x[index] == LOW || x[index] == HIGH;
        }
        x[5] = x[5].clamp(emitter_low, emitter_high);
        memory.x = x;
        let first;
        if converged && !held {
            // the last evaluation carried over the last, tiny step
            for index in 0..4 {y[index] += slope[index] * dx[index]}
            let next = [(mix + x[4] * G113 + y[0] * G68) * r1, (y[0] + y[1]) * NEXT, (y[1] + y[2]) * NEXT, (y[2] + y[3]) * NEXT];
            for index in 0..4 {memory.slopes[index] = f[index] + kf[index] * (next[index] - u[index]) - leak[index] * dx[index]}
            first = next[0];
        } else {
            (y, _) = self.buffers.apply(&[x[0], x[1], x[2], x[3]]);
            let next = [(mix + x[4] * G113 + y[0] * G68) * r1, (y[0] + y[1]) * NEXT, (y[1] + y[2]) * NEXT, (y[2] + y[3]) * NEXT];
            for index in 0..4 {
                let change = -stage[index] * crate::fast::tanh(next[index] / TWO_VT) - leak[index] * (x[index] - rest[index]);
                let blocked = (x[index] <= LOW && change < 0.0) || (x[index] >= HIGH && change > 0.0);
                memory.slopes[index] = if blocked {0.0} else {change};
            }
            first = next[0];
        }
        self.outputs = y;
        memory.c45 += self.step / COUPLING * input.conductance * (input.volts - previous.c45 - first);
        memory.c52 += self.step / COUPLING * (x[5] - previous.c52 - x[4]) * G129;
        converged
    }

    #[cold]
    #[inline(never)]
    fn retry(&mut self, input: &Input, start: Memory) {
        self.retries += 1;
        let step = self.step;
        let mut parts = 2;
        let mut solved = false;
        while parts <= MAX_PARTS && !solved {
            self.memory = start;
            self.step = step / parts as f64;
            self.tuning.amps = -1.0;
            solved = true;
            for part in 0..parts {
                solved = self.solve(input, if part == 0 {1.0 / parts as f64} else {1.0});
                if !solved {break}
            }
            parts *= 2;
        }
        self.step = step;
        self.tuning.amps = -1.0;
        self.memory.last = start.x;
        self.before = start.last;
        if !solved {self.failures += 1}
    }

    /// `amps` from the expo converter, `resonance` the slider, the mixer as a source. Returns the VCA's input
    #[inline(always)]
    pub fn next(&mut self, amps: f64, resonance: f64, volts: f64, ohms: f64) -> f64 {
        if !self.charged {self.charge(volts)}
        let track = 100e3 * resonance * (1.0 - resonance);
        let input26 = (BETA + 1.0) * R131;
        let wiper = resonance * input26 / (input26 + track);
        let input = Input {amps: amps.max(0.0), resonance: wiper, volts, conductance: 1.0 / ohms};
        let start = self.memory;
        if !self.solve(&input, 0.0) {self.retry(&input, start)}
        if !self.memory.x.iter().sum::<f64>().is_finite() {
            self.reset();
            return 0.0
        }
        let out = self.outputs[3];
        let current = (out + self.resonance.follow * wiper * out - 2.0 * self.c53) / (2.0 * R139 + R130);
        self.c53 += self.step / COUPLING * current;
        self.pin3 = R139 * current;
        self.pin3
    }
}
