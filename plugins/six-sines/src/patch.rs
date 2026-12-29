//! The values of a patch, smoothed, and what the nodes need of them.
use crate::lfo;
use crate::node::{self, Clock, Route, Setup, ROUTES};
use crate::params::{self, env, feedback, knob, main, matrix, mixer, route, source, tune, COUNT, FEEDBACKS, MACROS, MAIN, MATRIX, MIXERS, NODES, NODE_STARTS, PAN_MOD, SOURCES, TUNE};
use crate::BLOCK;

pub const OPS: usize = 6;
const LAGS: usize = 64;
/// How long a value takes to follow, in seconds.
const FOLLOW: f32 = 0.002;

pub const RING: usize = 1;
pub const LINEAR_FM: usize = 2;

pub const PHASE_MAP: usize = 1;
pub const SWEEP: usize = 2;
pub const NOISE: usize = 3;

/// The node that leads from one operator to a higher one.
pub const fn matrix_index(from: usize, to: usize) -> usize {to * (to - 1) / 2 + from}

pub struct Patch {
    values: [f32; COUNT],
    targets: [f32; COUNT],
    lagging: [u16; LAGS],
    lag_count: usize,
    dirty: u64,
    pub nodes: [Setup; NODES],
    /// Operators that sound or move one that does.
    pub used: [bool; OPS],
    pub muted: [bool; OPS],
    pub clock: Clock,
    pub sample_rate: f32,
    /// How far a value goes to its target in a block.
    follow: f32,
    bpm: f32
}

fn node_of(index: usize) -> usize {NODE_STARTS.partition_point(|&start| start <= index) - 1}

/// How far something goes in a block that takes so many seconds. The original's measure.
pub fn lag(seconds: f32, block_rate: f32) -> f32 {1.0 - libm::expf(-core::f32::consts::TAU / (seconds * block_rate))}

/// Rates that fit the beat: straight, triplet or dotted.
fn snap(rate: f32) -> f32 {
    let rate = -rate;
    let whole = libm::floorf(rate);
    let part = libm::exp2f(rate - whole);
    -(whole + if part > 1.41 {0.584_962_5} else if part > 1.167 {0.415_037_5} else {0.0})
}

impl Patch {
    pub fn value(&self, node: usize, key: usize) -> f32 {self.values[NODE_STARTS[node] + key]}

    pub fn choice(&self, node: usize, key: usize) -> usize {self.value(node, key) as usize}

    pub fn is_on(&self, node: usize, key: usize) -> bool {self.value(node, key) > 0.5}

    /// `smooth` where a jump would be heard.
    pub fn set(&mut self, index: usize, value: f32, smooth: bool) {
        self.targets[index] = value;
        if self.values[index] == value {return}
        let slot = index as u16;
        if self.lagging[..self.lag_count].contains(&slot) {return}
        if smooth && self.lag_count < LAGS {
            self.lagging[self.lag_count] = slot;
            self.lag_count += 1;
        } else {
            self.values[index] = value;
            self.mark(index);
        }
    }

    fn mark(&mut self, index: usize) {
        let node = node_of(index);
        self.dirty |= 1 << node;
        // what other nodes take from this one
        if [main::TRIGGER, main::ATTACK_FLOOR].iter().any(|key| index == NODE_STARTS[MAIN] + key) {self.dirty = u64::MAX}
        if (MACROS..MATRIX).contains(&node) {
            for (other, setup) in self.nodes.iter().enumerate() {
                if setup.sources >> (node::MACRO + node - MACROS) & 0x41 != 0 {self.dirty |= 1 << other}
            }
        }
    }

    pub fn prepare(&mut self, sample_rate: f32) {
        self.sample_rate = sample_rate;
        self.clock.rate = sample_rate / BLOCK as f32;
        self.clock.lag = 1.0 - libm::expf(-core::f32::consts::TAU * BLOCK as f32 / (0.01 * sample_rate));
        self.follow = lag(FOLLOW, self.clock.rate);
        self.tempo(if self.bpm > 0.0 {self.bpm} else {120.0});
        self.dirty = u64::MAX;
    }

    pub fn tempo(&mut self, bpm: f32) {
        if self.bpm == bpm {return}
        self.bpm = bpm;
        self.clock.beat = 60.0 / bpm;
        self.dirty = u64::MAX;
    }

    /// A block on. Whether anything changed.
    pub fn advance(&mut self) -> bool {
        let mut at = 0;
        while at < self.lag_count {
            let index = self.lagging[at] as usize;
            let distance = self.targets[index] - self.values[index];
            let arrives = distance.abs() <= 1e-5 * self.targets[index].abs().max(0.1);
            self.values[index] = if arrives {self.targets[index]} else {self.values[index] + distance * self.follow};
            self.mark(index);
            if arrives {
                self.lag_count -= 1;
                self.lagging[at] = self.lagging[self.lag_count];
            } else {
                at += 1;
            }
        }
        self.refresh()
    }

    /// All values are where they go. Whether anything changed.
    pub fn settle(&mut self) -> bool {
        while self.lag_count > 0 {
            self.lag_count -= 1;
            let index = self.lagging[self.lag_count] as usize;
            self.values[index] = self.targets[index];
            self.mark(index);
        }
        self.refresh()
    }

    fn refresh(&mut self) -> bool {
        if self.dirty == 0 {return false}
        let mut dirty = core::mem::take(&mut self.dirty) & ((1 << NODES) - 1);
        self.usage();
        while dirty != 0 {
            let node = dirty.trailing_zeros() as usize;
            dirty &= dirty - 1;
            self.derive(node);
        }
        true
    }

    fn usage(&mut self) {
        let solo = (0..OPS).any(|op| self.is_on(MIXERS + op, mixer::ACTIVE) && self.is_on(MIXERS + op, mixer::SOLO));
        for op in (0..OPS).rev() {
            let feeds = (op + 1..OPS).any(|to| self.used[to] && self.is_on(MATRIX + matrix_index(op, to), matrix::ACTIVE));
            self.used[op] = self.is_on(SOURCES + op, source::ACTIVE) && (self.is_on(MIXERS + op, mixer::ACTIVE) || feeds);
            self.muted[op] = solo && !self.is_on(MIXERS + op, mixer::SOLO);
        }
        for op in 0..OPS {
            let (used, sounds) = (self.used[op], self.is_on(MIXERS + op, mixer::ACTIVE));
            self.nodes[SOURCES + op].on = used;
            self.nodes[FEEDBACKS + op].on = used && self.is_on(FEEDBACKS + op, feedback::ACTIVE);
            self.nodes[MIXERS + op].on = used && sounds;
            self.nodes[MACROS + op].on = self.is_on(MACROS + op, knob::POWER);
            for from in 0..op {
                let index = MATRIX + matrix_index(from, op);
                // a ring modulation by silence is heard
                let sends = self.used[from] || self.choice(index, matrix::MODE) == RING;
                self.nodes[index].on = used && sends && self.is_on(index, matrix::ACTIVE);
            }
        }
        self.nodes[MAIN].on = true;
    }

    fn derive(&mut self, node: usize) {
        let start = NODE_STARTS[node];
        let values: [f32; params::COMMON_COUNT] = core::array::from_fn(|index| self.values[start + index]);
        let on = |key: usize| values[key] > 0.5;
        let default = self.choice(MAIN, main::TRIGGER);
        let trigger = match (node, values[env::TRIGGER] as usize) {
            // the voice lives as long as this one
            (MAIN, 1 | 4) => 0,
            (MAIN, 3) if default == 1 => 0,
            (_, 3) => default,
            (_, trigger) => trigger
        };
        let mut routes = [Route {source: 0, target: 0, depth: 0.0}; ROUTES];
        let (mut count, mut sources) = (0, 0u32);
        for index in 0..ROUTES {
            let entry = Route {
                source: values[route::SOURCE + index] as usize,
                target: values[route::TARGET + index] as usize,
                depth: values[route::DEPTH + index]
            };
            if entry.source == 0 || entry.source >= node::SOURCES {continue}
            // the LFO runs for a route that leads nowhere yet
            sources |= 1 << entry.source;
            if entry.target == 0 {continue}
            routes[count] = entry;
            count += 1;
        }
        let own = |key: usize| self.values[start + key];
        let is_set = |keys: &[usize]| keys.iter().any(|&key| own(key) != 0.0);
        let mode = if (SOURCES..FEEDBACKS).contains(&node) {self.choice(node, source::MODE)} else {0};
        // which of the LFO's ways lead somewhere, and which targets take something away
        let (lfo_used, attenuates) = match node {
            MAIN => (is_set(&[main::LFO_DEPTH]), 0b1100),
            TUNE => (is_set(&[tune::LFO_DEPTH, tune::LFO_TO_COARSE]), 0b110000),
            PAN_MOD => (is_set(&[params::pan::LFO_DEPTH]), 0b110000),
            SOURCES..FEEDBACKS => {
                let pitch = is_set(&[source::LFO_TO_RATIO, source::LFO_TO_FINE]);
                (pitch || mode != 0 && is_set(&[source::LFO_TO_M]) || mode == NOISE && is_set(&[source::LFO_TO_N]), 0b1100000)
            }
            FEEDBACKS..MIXERS => (is_set(&[feedback::LFO_TO_LEVEL]), 0b110),
            MIXERS..MACROS => (is_set(&[mixer::LFO_TO_LEVEL, mixer::LFO_TO_PAN]), 0b11100),
            MACROS..MATRIX => (is_set(&[knob::LFO_DEPTH]), 0b10),
            _ => (is_set(&[matrix::LFO_TO_DEPTH]), 0b110)
        };
        let lfo_used = lfo_used || sources >> node::LFO & 1 == 1;
        let moves = match node {
            TUNE => Some(is_set(&[tune::LFO_DEPTH, tune::ENV_DEPTH, tune::LFO_TO_COARSE, tune::ENV_TO_COARSE])),
            PAN_MOD => Some(is_set(&[params::pan::LFO_DEPTH, params::pan::ENV_DEPTH])),
            _ => None
        };
        let sync = on(params::lfo::SYNC);
        let shape = values[params::lfo::SHAPE] as usize;
        let steps = (values[params::lfo::STEP_COUNT] as usize).clamp(1, 16);
        let rate = if sync {snap(values[params::lfo::RATE])} else {values[params::lfo::RATE]};
        let scale = if sync {self.bpm / 120.0} else {1.0}
            * if shape == lfo::STEPS && on(params::lfo::CYCLE) {steps as f32} else {1.0};
        let setup = &mut self.nodes[node];
        if let Some(moves) = moves {setup.on = moves || sources != 0}
        setup.version = setup.version.wrapping_add(1);
        setup.power = on(env::POWER);
        setup.scales = on(env::SCALES);
        setup.floored = !(SOURCES..FEEDBACKS).contains(&node) && self.values[NODE_STARTS[MAIN] + main::ATTACK_FLOOR] > 0.5;
        setup.trigger = trigger;
        setup.env.times = [env::DELAY, env::ATTACK, env::HOLD, env::DECAY, env::RELEASE].map(|key| values[key]);
        setup.env.sustain = values[env::SUSTAIN];
        setup.env.bends = [env::ATTACK_SHAPE, env::DECAY_SHAPE, env::RELEASE_SHAPE].map(|key| values[key]);
        setup.env.sync = on(env::SYNC);
        setup.env.one_shot = on(env::ONE_SHOT);
        setup.env.from_zero = on(env::FROM_ZERO);
        setup.env.on_release = trigger == 4;
        setup.env.derive(self.clock.rate, self.clock.beat, 1.0);
        setup.fixed = node != MAIN && setup.env.is_constant();
        setup.lfo = lfo::Setup {
            shape,
            rate,
            scale: 1.0 / self.clock.rate,
            hertz: libm::exp2f(rate) * scale,
            deform: values[params::lfo::DEFORM],
            start: values[params::lfo::PHASE],
            bipolar: on(params::lfo::BIPOLAR),
            enveloped: on(params::lfo::ENVELOPED),
            smooth: matches!(shape, lfo::RAMP | lfo::SAW | lfo::PULSE | lfo::HOLD | lfo::STEPS) && !(SOURCES..FEEDBACKS).contains(&node),
            run: values[params::lfo::RUN] as usize,
            count: steps,
            steps: core::array::from_fn(|index| values[params::lfo::STEPS + index])
        };
        (setup.lfo_used, setup.routes, setup.count, setup.sources, setup.attenuates) = (lfo_used, routes, count, sources, attenuates);
    }
}
