//! The BA662 VCA with TR28 as its control, VOLUME and the output (core/vca_ba662.cpp), and the transistor of the mute on the
//! jack board, which softly limits loud negative peaks (core/jack_board.cpp).

use core::f64::consts::PI;

use crate::circuit::{BUS, DIODE_IS, DIODE_N, TRANSISTOR_IS as IS, V14, VT};
use crate::fast::{exp, ln1p, tanh};

const R133: f64 = 12e3;
const R196: f64 = 120e3;
const R197: f64 = 3.3e3;
const R28: f64 = 1e3;
const R29: f64 = 2.2e3;
const R30: f64 = 100e3;
const C2: f64 = 2.2e-6;
const LOAD: f64 = 47e3;

/// TR28's emitter current, with the last one to start from
struct Control {
    amps: f64,
    drive: f64,
    ohms: f64,
    settled: bool
}

impl Control {
    #[inline(always)]
    fn next(&mut self, volts: f64, ohms: f64) -> f64 {
        let drive = volts - BUS;
        if self.settled && drive == self.drive && ohms == self.ohms {return self.amps}
        self.drive = drive;
        self.ohms = ohms;
        let before = self.amps;
        if drive <= 0.3 {
            self.amps = (IS * (exp(drive.max(-1.0) / VT) - 1.0)).max(0.0);
        } else {
            let mut amps = before.max(1e-12);
            for _ in 0..20 {
                let f = amps * ohms + VT * ln1p(amps / IS) - drive;
                let change = -f / (ohms + VT / (IS + amps));
                let change = if amps + change <= 0.0 {-0.5 * amps} else {change};
                amps += change;
                if change.abs() < 1e-13 {break}
            }
            self.amps = amps;
        }
        self.settled = self.amps == before;
        self.amps
    }
}

// straight up to 90 % of the limit
#[inline(always)]
fn soft_limit(volts: f64, low: f64, high: f64) -> f64 {
    let (size, top) = if volts >= 0.0 {(volts, high)} else {(-volts, -low)};
    let knee = 0.9 * top;
    if size <= knee {return volts}
    (knee + (top - knee) * tanh((size - knee) / (top - knee))).copysign(volts)
}

pub struct Vca {
    control: Control,
    volume: f64,
    volume_target: f64,
    glide: f64,
    high_a: f64,
    high_x: f64,
    high_y: f64,
    low_a: f64,
    low_b: f64,
    low_x: f64,
    low_y: f64,
    jack: Jack
}

impl Vca {
    const JACK_GAIN: f64 = LOAD / (R29 + R28 + LOAD);

    pub fn new(rate: f64) -> Self {
        let ohms = 1.0 / (1.0 / R30 + 1.0 / (R29 + R28 + LOAD));
        let high = libm::tan(1.0 / (2.0 * C2 * ohms) / rate);
        let ohms = 1.0 / (1.0 / R29 + 1.0 / (R28 + LOAD));
        // bilinear, exact at 10 kHz
        let reference = PI * 10e3 / rate;
        let low = 1.0 / (2.0 * 1e-9 * ohms) / rate * libm::tan(reference) / reference;
        Self {
            control: Control {amps: 0.0, drive: 0.0, ohms: 0.0, settled: false}, volume: 0.0, volume_target: 0.0, glide: 1.0 - exp(-1.0 / (0.002 * rate)),
            high_a: (1.0 - high) / (1.0 + high), high_x: 0.0, high_y: 0.0,
            low_a: (1.0 - low) / (1.0 + low), low_b: low / (1.0 + low), low_x: 0.0, low_y: 0.0,
            jack: Jack::new(rate)
        }
    }

    pub fn reset(&mut self) {
        self.volume = self.volume_target;
        self.control.amps = 0.0;
        self.control.settled = false;
        (self.high_x, self.high_y, self.low_x, self.low_y) = (0.0, 0.0, 0.0, 0.0);
        self.jack.reset();
    }

    pub fn set_volume(&mut self, track: f64) {self.volume_target = track}

    #[inline(always)]
    pub fn by_envelope(&mut self, volts: f64) -> f64 {
        const G: f64 = 1.0 / R197 + 1.0 / R196;
        self.control.next((volts / R197 + V14 / R196) / G, 1.0 / G + R133)
    }

    #[inline(always)]
    pub fn by_gate(&mut self, volts: f64) -> f64 {self.control.next(volts, R133)}

    /// the voltage at the OUTPUT jack
    #[inline(always)]
    pub fn next(&mut self, input: f64, control: f64) -> f64 {
        const PIN3_OHMS: f64 = 1.0 / (1.0 / 1e3 + 1.0 / 75e3);
        let amps = control * 300.0 / 301.0;
        let resistance = 4.0 * 220.0 * VT + 1e3 * amps;
        let volts = (input * resistance / (resistance + PIN3_OHMS * amps) + 0.1e-3) / (1.0 + amps / 5.5e-3);
        let out = soft_limit(0.985 * amps * tanh(volts / (2.0 * VT)) * 47e3, -4.2, 8.0);
        self.volume += (self.volume_target - self.volume) * self.glide;
        let level = soft_limit(self.volume * out, -3.8, 2.8);
        self.high_y = self.high_a * self.high_y + (1.0 + self.high_a) / 2.0 * (level - self.high_x);
        self.high_x = level;
        let x = self.high_y * Self::JACK_GAIN;
        self.low_y = self.low_a * self.low_y + self.low_b * (x + self.low_x);
        self.low_x = x;
        self.jack.next(self.low_y)
    }
}

/// TR7 with its base network. It only conducts while the node before the jack is low enough.
struct Jack {
    step: f64,
    relax_a: f64,
    relax_y: f64,
    // node A, D4's cathode, TR7's base, the node before the jack and what TR7 leaves on C2
    nodes: [f64; 5]
}

impl Jack {
    const NODE: f64 = (R28 + LOAD) / LOAD;
    const BACK: f64 = (R28 + LOAD) / (R29 + R28 + LOAD);
    const CONDUCTS_BELOW: f64 = -0.4;
    const R35: f64 = 47e3;
    const R36: f64 = 220e3;
    const C13: f64 = 10e-6;

    fn new(rate: f64) -> Self {
        let step = 1.0 / rate;
        Self {
            step, relax_a: exp(-step / (Self::R36 * Self::C13)),
            relax_y: exp(-step / (C2 / (1.0 / R30 + 1.0 / (R29 + R28 + LOAD)))), nodes: [0.0; 5]
        }
    }

    fn reset(&mut self) {self.nodes = [0.0; 5]}

    #[inline(always)]
    fn next(&mut self, jack: f64) -> f64 {
        let open = jack * Self::NODE;
        let left = self.nodes[4] * self.relax_y;
        let node = open + Self::BACK * left;
        if node > Self::CONDUCTS_BELOW {
            self.nodes[0] *= self.relax_a;
            self.nodes[3] = node;
            self.nodes[4] = left;
            for index in [0, 4] {if self.nodes[index].abs() < 1e-30 {self.nodes[index] = 0.0}}
            return node / Self::NODE
        }
        self.solve(open) / Self::NODE
    }

    #[inline(never)]
    fn solve(&mut self, open: f64) -> f64 {
        const DVT: f64 = DIODE_N * VT;
        const BF: f64 = 300.0;
        const BR: f64 = 5.0;
        const LOAD_G: f64 = 1.0 / (R28 + LOAD);
        let junction = |volts: f64, vt: f64| exp(volts.min(1.2) / vt);
        let (g13, g2) = (Self::C13 / self.step, C2 / self.step);
        let before = self.nodes;
        let mut v = before;
        for _ in 0..40 {
            let [va, vb, base, x, yi] = v;
            let (e4, e3) = (DIODE_IS * junction(va - vb, DVT), DIODE_IS * junction(-va, DVT));
            let (i4, g4, i3, g3) = (e4 - DIODE_IS, e4 / DVT, e3 - DIODE_IS, e3 / DVT);
            let (ef, er) = (IS * junction(base, VT), IS * junction(base - x, VT));
            let (forward, reverse, gf, gr) = (ef - IS, er - IS, ef / VT, er / VT);
            let xi = x - open;
            let mut d = [
                -(g13 * (va - before[0]) + va / Self::R36 + i4 - i3),
                i4 - (vb - base) / Self::R35,
                (vb - base) / Self::R35 - forward / BF - reverse / BR,
                -((xi - yi) / R29 + xi * LOAD_G + forward - reverse * (1.0 + 1.0 / BR)),
                -(g2 * (yi - before[4]) + yi / R30 + (yi - xi) / R29)
            ];
            // three diagonals
            let a = [0.0, -g4, -1.0 / Self::R35, gf - gr * (1.0 + 1.0 / BR), -1.0 / R29];
            let mut b = [
                g13 + 1.0 / Self::R36 + g4 + g3, g4 + 1.0 / Self::R35, 1.0 / Self::R35 + gf / BF + gr / BR,
                1.0 / R29 + LOAD_G + gr * (1.0 + 1.0 / BR), g2 + 1.0 / R30 + 1.0 / R29
            ];
            let c = [-g4, -1.0 / Self::R35, -gr / BR, -1.0 / R29, 0.0];
            for index in 1..5 {
                let m = a[index] / b[index - 1];
                b[index] -= m * c[index - 1];
                d[index] -= m * d[index - 1];
            }
            let mut dx = [0.0; 5];
            dx[4] = d[4] / b[4];
            for index in (0..4).rev() {dx[index] = (d[index] - c[index] * dx[index + 1]) / b[index]}
            let step = (dx[0] - dx[1]).abs().max(dx[2].abs()).max((dx[2] - dx[3]).abs());
            let share = if step > 0.1 {0.1 / step} else {1.0};
            let mut most = 0.0f64;
            for index in 0..5 {
                v[index] += share * dx[index];
                most = most.max((share * dx[index]).abs());
            }
            if most < 1e-10 || (most < 1e-5 && share == 1.0) {break}
        }
        if !v.iter().sum::<f64>().is_finite() {v = [0.0; 5]}
        self.nodes = v;
        v[3]
    }
}
