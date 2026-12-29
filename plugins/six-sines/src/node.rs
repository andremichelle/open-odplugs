//! What every node of the synth has: an envelope, an LFO and three routes from sources to targets.
use crate::envelope::{self, Envelope};
use crate::functions::{clamp, exp2, Random};
use crate::lfo::{self, Lfo};
use crate::simd::{F4, U4};

pub const ROUTES: usize = 3;
pub const SOURCES: usize = 27;

// what a route takes, those before 18 and from 24 on stand in the inputs
pub const MACRO: usize = 1;
pub const MACRO_OUTPUT: usize = 7;
pub const VELOCITY: usize = 13;
pub const GATED: usize = 14;
pub const RELEASED: usize = 15;
pub const UNISON: usize = 16;
pub const KEY: usize = 17;
pub const RANDOM: usize = 18;
pub const LFO: usize = 22;
pub const ENVELOPE: usize = 23;
pub const BEND: usize = 24;

// what a route moves: from 1 the envelope's ten, then the LFO's three, then the node's own
const LFO_RATE: usize = 11;
/// The first target that is the node's own.
pub const OWN: usize = 14;
/// As many as a node may have of its own.
pub const OWN_COUNT: usize = 7;
/// What the routes add up to for each of the node's own targets.
pub type Sums = [F4; OWN_COUNT];

#[derive(Clone, Copy)]
pub struct Route {pub source: usize, pub target: usize, pub depth: f32}

/// What a patch makes of a node.
#[derive(Clone, Copy)]
pub struct Setup {
    pub on: bool,
    pub version: u32,
    pub env: envelope::Setup,
    /// Whether the envelope is switched on, whether it scales the level or adds to it.
    pub power: bool,
    pub scales: bool,
    pub floored: bool,
    pub fixed: bool,
    pub trigger: usize,
    pub lfo: lfo::Setup,
    pub lfo_used: bool,
    pub routes: [Route; ROUTES],
    pub count: usize,
    /// The sources in use, a bit each.
    pub sources: u32,
    /// The targets that take something away instead of adding, a bit each.
    pub attenuates: u8
}

/// What the lanes of a group offer to the routes.
#[derive(Clone, Copy)]
pub struct Inputs {
    pub values: [F4; SOURCES],
    /// Those that change with this block, a bit each.
    pub moving: u32,
    pub held: u8,
    /// A key went down or up, or a voice started.
    pub changed: bool,
    pub fresh: u8
}

/// Blocks in a second, seconds of a quarter note, what an LFO's smoothing takes in a block, seconds of the song.
#[derive(Clone, Copy)]
pub struct Clock {pub rate: f32, pub beat: f32, pub lag: f32, pub song: f64}

#[derive(Clone, Copy)]
pub struct Node {
    pub env: Envelope,
    pub lfo: Lfo,
    random: [F4; 4],
    version: u32,
    // the envelope as the routes make it for each lane
    own: [envelope::Setup; 4],
    moved: [F4; 10],
    is_moved: bool,
    rate: Option<F4>,
    deform: F4,
    start: F4
}

impl Node {
    fn route(&mut self, setup: &Setup, inputs: &Inputs, clock: &Clock) -> Sums {
        let (zero, one) = (F4::splat(0.0), F4::splat(1.0));
        let mut sums: Sums = core::array::from_fn(|index| if setup.attenuates >> index & 1 == 1 {one} else {zero});
        (self.rate, self.deform, self.start) = (None, zero, zero);
        if setup.count == 0 {
            self.is_moved = false;
            return sums;
        }
        let mut moved = [zero; 10];
        let mut is_moved = false;
        for &Route {source, target, depth} in &setup.routes[..setup.count] {
            let value = match source {
                RANDOM..LFO => self.random[source - RANDOM],
                LFO => self.lfo.value,
                ENVELOPE => self.env.value,
                _ => inputs.values[source]
            };
            let depth = F4::splat(depth);
            match target {
                1..LFO_RATE => {
                    moved[target - 1] = depth * value;
                    is_moved = true;
                }
                LFO_RATE => self.rate = Some(depth * value * F4::splat(4.0)),
                12 => self.deform = depth * value,
                13 => self.start = depth * value,
                _ => {
                    let index = (target - OWN).min(OWN_COUNT - 1);
                    sums[index] = if setup.attenuates >> index & 1 == 1 {
                        sums[index] * (one - depth * (one - clamp(value, 0.0, 1.0)))
                    } else {
                        sums[index] + depth * value
                    };
                }
            }
        }
        if is_moved {
            let differs = !self.is_moved || self.version != setup.version
                || moved.iter().zip(&self.moved).fold(U4::splat(0), |sum, (a, b)| sum.or((*a - *b).abs().above(zero))).any();
            if differs {
                self.moved = moved;
                let speeds = exp2(moved[9] * F4::splat(3.0)).array();
                let moved = moved.map(F4::array);
                for (lane, own) in self.own.iter_mut().enumerate() {
                    let base = &setup.env;
                    *own = *base;
                    for (index, target) in [0, 1, 2, 3, 5].into_iter().enumerate() {
                        own.times[index] = (base.times[index] + moved[target][lane]).clamp(0.0, 1.0);
                    }
                    own.sustain = base.sustain + moved[4][lane];
                    own.bends = core::array::from_fn(|index| (base.bends[index] + moved[6 + index][lane]).clamp(-1.0, 1.0));
                    own.derive(clock.rate, clock.beat, speeds[lane]);
                }
            }
        }
        self.is_moved = is_moved;
        sums
    }

    fn envelope(&self, setup: &Setup, lane: usize) -> envelope::Setup {if self.is_moved {self.own[lane]} else {setup.env}}

    /// A voice begins, its inputs are set.
    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, lane: usize, setup: &Setup, inputs: &Inputs, clock: &Clock, index: usize, seed: u32, random: &mut Random) -> Sums {
        self.env.stop(lane);
        self.lfo.value = self.lfo.value.with(lane, 0.0);
        let normal = random.normal();
        let drawn = [random.unipolar(), random.bipolar(), normal, random.normal().abs()];
        for (value, drawn) in self.random.iter_mut().zip(drawn) {*value = value.with(lane, drawn.lane(lane))}
        let sums = self.route(setup, inputs, clock);
        self.lfo.start(lane, &setup.lfo, self.start.lane(lane), index, seed, clock.song, random);
        self.env.trigger(lane, &self.envelope(setup, lane), false, setup.fixed);
        sums
    }

    pub fn retrigger(&mut self, lane: usize, setup: &Setup, inputs: &Inputs, clock: &Clock) {
        self.route(setup, inputs, clock);
        self.env.trigger(lane, &self.envelope(setup, lane), setup.floored, setup.fixed);
    }

    pub fn stop(&mut self, lane: usize) {self.env.stop(lane)}

    /// A block on: what the routes add up to, or nothing where all is as it was.
    pub fn advance(&mut self, setup: &Setup, inputs: &Inputs, clock: &Clock, random: &mut Random) -> Option<Sums> {
        let changed = inputs.changed || self.version != setup.version;
        let moving = inputs.moving | (self.env.moves as u32) << ENVELOPE | (setup.lfo_used as u32) << LFO;
        if !changed && !self.env.moves && !setup.lfo_used && setup.sources & moving == 0 {return None}
        let sums = self.route(setup, inputs, clock);
        if !setup.power {
            self.env.hold(F4::splat(0.0));
        } else if self.is_moved {
            let [a, b, c, d] = &self.own;
            // the routes may have moved it
            self.env.advance([a, b, c, d], inputs.held, true);
        } else {
            self.env.advance([&setup.env; 4], inputs.held, changed);
        }
        if setup.lfo_used {
            self.lfo.advance(&setup.lfo, self.rate, self.deform, clock.lag, random);
        } else {
            self.lfo.rest();
        }
        self.version = setup.version;
        Some(sums)
    }
}
