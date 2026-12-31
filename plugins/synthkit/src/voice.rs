//! Four voices compute the whole patch at once. Modules run in the patch's order, `CHUNK` samples each.
use crate::patch::{Patch, INPUTS, MODULES, OUTPUTS};
use crate::simd::{exp2, sine, tan, tanh, Mask, Random, F4, ONE, ZERO};
use crate::spec::*;

pub const CHUNK: usize = 16;
pub const LANES: usize = 4;
pub type Signal = [F4; CHUNK];
const MEMORY: usize = 10;
const SILENCE: Signal = [ZERO; CHUNK];
/// After the key is up a voice that stays silent for so many chunks ends.
const SILENT_CHUNKS: u32 = 256;
/// -log2(1000): an envelope falls to a thousandth in its time.
const FALL: f32 = -9.965_784;

/// What all voices share during a chunk.
pub struct Shared<'a> {
    pub patch: &'a Patch,
    pub knobs: &'a [[f32; KNOBS]; MODULES],
    pub sample_rate: f32,
    pub base_frequency: f32,
    pub root: i32,
    pub scale: i32,
    /// The phase of every LFO and S&H at the start of the chunk, and its step per sample.
    pub phases: &'a [f32; MODULES],
    pub steps: &'a [f32; MODULES],
    /// Whether modules that do not reach Out run too, because someone looks at them.
    pub all: bool
}

#[derive(Clone, Copy)]
pub struct Lane {
    pub active: bool,
    pub held: bool,
    pub id: u32,
    pub age: u32,
    pub pitch: f32,
    pub velocity: f32,
    pub restart: bool,
    /// Fades out quickly: no envelope is left, or the voice was taken away.
    pub stopping: bool,
    silent: u32
}

pub struct Quad {
    pub lanes: [Lane; LANES],
    fade: F4,
    random: Random,
    /// Envelopes that ended since the key went up, a bit a lane.
    done: [u8; MODULES],
    pub memory: [[F4; MEMORY]; MODULES],
    pub out: [[Signal; OUTPUTS]; MODULES]
}

/// Rounds the step of a saw at phase 0.
#[inline(always)]
fn blep(phase: F4, step: F4, inverse: F4) -> F4 {
    let after = phase * inverse;
    let before = (phase - ONE) * inverse;
    let one = after + after - after * after - ONE;
    let two = before * before + before + before + ONE;
    step.above(phase).select(one, phase.above(ONE - step).select(two, ZERO))
}

/// Rounds a corner at phase 0, for a slope that changes by one per sample.
#[inline(always)]
fn blamp(phase: F4, inverse: F4) -> F4 {
    let near = (ONE - phase.min(ONE - phase) * inverse).max(ZERO);
    near * near * near * (1.0 / 6.0)
}

impl Quad {
    pub fn silence(&mut self) {
        self.lanes = [Lane {active: false, held: false, id: 0, age: 0, pitch: 60.0, velocity: 0.0, restart: false, stopping: false, silent: 0}; LANES];
        self.fade = ZERO;
        self.random = Random::from([0x9e37_79b9, 0x7f4a_7c15, 0xf39c_c060, 0x5ced_c834]);
        self.done = [0; MODULES];
        self.memory = [[ZERO; MEMORY]; MODULES];
        self.out = [[SILENCE; OUTPUTS]; MODULES];
    }

    pub fn active(&self) -> bool {self.lanes.iter().any(|lane| lane.active)}

    pub fn start(&mut self, lane: usize, patch: &Patch, id: u32, age: u32, pitch: f32, velocity: f32) {
        self.lanes[lane] = Lane {active: true, held: true, id, age, pitch, velocity, restart: false, stopping: false, silent: 0};
        self.fade = self.fade.with(lane, 1.0);
        for &module in &patch.order[..patch.order_count] {self.clear_lane(lane, module as usize, patch.kinds[module as usize])}
    }

    fn clear_lane(&mut self, lane: usize, module: usize, kind: u8) {
        self.done[module] &= !(1 << lane);
        let random = self.random.next().array();
        for (at, cell) in self.memory[module].iter_mut().enumerate() {
            *cell = cell.with(lane, match kind as usize {
                SUPERSAW if at < 7 => {
                    let phase = random[lane] * (at as f32 * 1.618 + 1.0) + at as f32 * 0.37;
                    phase - libm::floorf(phase)
                }
                GLIDE if at == 1 => 1.0,
                SAMPLE_HOLD if at == 3 => 1.0,
                _ => 0.0
            });
        }
        for signal in &mut self.out[module] {for value in signal {*value = value.with(lane, 0.0)}}
    }

    pub fn clear(&mut self, module: usize, kind: u8) {
        for lane in 0..LANES {self.clear_lane(lane, module, kind)}
    }

    pub fn release(&mut self, lane: usize) {
        self.lanes[lane].held = false;
        for done in &mut self.done {*done &= !(1 << lane)}
    }

    #[inline]
    fn input(&self, patch: &Patch, module: usize, input: usize) -> Option<Signal> {
        let (first, rest) = patch.sources(module, input).split_first()?;
        let mut sum = self.out[first.source as usize][first.output as usize];
        for cable in rest {
            let source = &self.out[cable.source as usize][cable.output as usize];
            for i in 0..CHUNK {sum[i] = sum[i] + source[i]}
        }
        Some(sum)
    }

    fn mask(&self, is: impl Fn(&Lane) -> bool) -> Mask {Mask::from(self.lanes.map(|lane| is(&lane)))}

    pub fn render(&mut self, shared: &Shared, left: &mut [f32; CHUNK], right: &mut [f32; CHUNK]) {
        let patch = shared.patch;
        let rate = shared.sample_rate;
        let held = self.mask(|lane| lane.held);
        let gate = held.select(ONE, ZERO);
        let mut keys_gate = [gate; CHUNK];
        keys_gate[0] = self.mask(|lane| lane.restart).select(ZERO, gate);
        for lane in &mut self.lanes {lane.restart = false}
        let keys_pitch = [F4::from(self.lanes.map(|lane| lane.pitch)); CHUNK];
        let velocity = F4::from(self.lanes.map(|lane| lane.velocity));
        // the lanes an envelope still holds
        let mut running = 0u8;
        let mut sound = [SILENCE; 2];
        for &module in &patch.order[..patch.order_count] {
            let module = module as usize;
            if !patch.heard[module] && !shared.all {continue}
            let kind = patch.kinds[module] as usize;
            let knob = &shared.knobs[module];
            let inputs: [Option<Signal>; INPUTS] = core::array::from_fn(|input| self.input(patch, module, input));
            let mut memory = self.memory[module];
            let mut out = [SILENCE; OUTPUTS];
            match kind {
                KEYS => out = [keys_pitch, keys_gate, [velocity; CHUNK], SILENCE],
                OSCILLATOR => {
                    let [a, b, c, d, _] = inputs;
                    let pitch = a.unwrap_or(if knob[5] > 0.5 {[F4::splat(60.0); CHUNK]} else {keys_pitch});
                    let tune = knob[0] * 12.0 + knob[1] + knob[2] * 0.01 - 69.0;
                    let scale = shared.base_frequency / rate;
                    let depth = knob[4] * 2.0;
                    for i in 0..CHUNK {
                        let step = (exp2((pitch[i] + tune) * (1.0 / 12.0)) * scale).min(F4::splat(0.45));
                        if let Some(sync) = &d {
                            // where between the two samples the signal rose through 0
                            let rose = sync[i].above(ZERO).without(memory[1].above(ZERO));
                            let since = sync[i] / (sync[i] - memory[1]).max(F4::splat(1.0e-9));
                            memory[0] = rose.select(since.clamp(0.0, 1.0) * step, memory[0]);
                            memory[1] = sync[i];
                        }
                        let phase = match &b {Some(fm) => (memory[0] + fm[i] * depth).fract(), None => memory[0]};
                        let width = match &c {Some(width) => F4::splat(knob[3]) - width[i] * 0.47, None => F4::splat(knob[3])}.clamp(0.03, 0.97);
                        let inverse = ONE / step;
                        let other = (phase + ONE - width).fract();
                        let at_zero = blep(phase, step, inverse);
                        // the bottom lies at three quarters of a period, the top at one quarter
                        let corner = blamp((phase + 0.25).fract(), inverse) - blamp((phase + 0.75).fract(), inverse);
                        out[0][i] = sine(phase);
                        out[1][i] = ONE - ((phase + 0.25).fract() - 0.5).abs() * 4.0 + corner * step * 8.0;
                        out[2][i] = phase + phase - ONE - at_zero;
                        out[3][i] = width.above(phase).select(ONE, -ONE) + at_zero - blep(other, step, inverse);
                        memory[0] = (memory[0] + step).fract();
                    }
                }
                SUPERSAW => {
                    const SPREAD: [f32; 7] = [0.0, -0.110_023, -0.062_884, -0.019_524, 0.019_912, 0.062_165, 0.107_452];
                    let pitch = inputs[0].unwrap_or(keys_pitch);
                    let detune = knob[0] * knob[0];
                    let (center, side) = (1.0 - 0.6 * knob[1], knob[1] * 0.5);
                    let scale = shared.base_frequency / rate;
                    for i in 0..CHUNK {
                        let step = (exp2((pitch[i] - 69.0) * (1.0 / 12.0)) * scale).min(F4::splat(0.4));
                        let inverse = ONE / step;
                        let mut sum = ZERO;
                        for saw in 0..7 {
                            // the seven steps differ too little to divide by each
                            let own = step * (1.0 + SPREAD[saw] * detune);
                            let phase = memory[saw];
                            sum = sum + (phase + phase - ONE - blep(phase, step, inverse)) * if saw == 0 {center} else {side};
                            memory[saw] = (phase + own).fract();
                        }
                        // a high pass below the note takes the rumble of the beating away
                        memory[7] = memory[7] + (sum - memory[7]) * (step * 2.0);
                        out[0][i] = (sum - memory[7]) * 0.6;
                    }
                }
                NOISE => {
                    let mut random = self.random;
                    for value in out[0].iter_mut() {
                        let white = random.next() * 2.0 - 1.0;
                        *value = if knob[0] > 0.5 {
                            memory[0] = memory[0] * 0.997_65 + white * 0.099_046;
                            memory[1] = memory[1] * 0.963 + white * 0.296_516_4;
                            memory[2] = memory[2] * 0.57 + white * 1.052_691_3;
                            (memory[0] + memory[1] + memory[2] + white * 0.184_8) * 0.25
                        } else {white};
                    }
                    self.random = random;
                }
                ENVELOPE => {
                    let gate = inputs[0].unwrap_or(keys_gate);
                    let attack = 1000.0 / (knob[0] * rate);
                    // a stage comes within a thousandth of its aim in its time
                    let decay = 1.0 - libm::exp2f(FALL * 1000.0 / (knob[1] * rate));
                    let release = 1.0 - libm::exp2f(FALL * 1000.0 / (knob[3] * rate));
                    // memory: level, attacking, gate before
                    for i in 0..CHUNK {
                        let open = gate[i].above(ZERO);
                        let began = open.without(memory[2].above(ZERO));
                        let attacking = began.or(memory[1].above(ZERO)).and(open);
                        let rising = memory[0] + attack;
                        let top = rising.reaches(ONE);
                        let falling = memory[0] - memory[0] * release;
                        let falling = F4::splat(1.0e-4).above(falling).select(ZERO, falling);
                        let settling = memory[0] + (F4::splat(knob[2]) - memory[0]) * decay;
                        memory[0] = attacking.select(rising.min(ONE), open.select(settling, falling));
                        memory[1] = attacking.without(top).select(ONE, ZERO);
                        memory[2] = gate[i];
                        out[0][i] = memory[0];
                    }
                    if patch.heard[module] {
                        // with the key up, an envelope that ended or that something else keeps open holds the voice no longer
                        let ended = ZERO.reaches(memory[0]).or(memory[2].above(ZERO)).without(held).bits();
                        self.done[module] |= ended;
                        running |= !self.done[module];
                    }
                }
                LFO => {
                    let own = inputs[0].is_some() || knob[5] > 0.5;
                    let step = shared.steps[module];
                    let mut phase = if own {memory[0]} else {F4::splat(shared.phases[module])};
                    let offset = knob[3] * (1.0 / 360.0);
                    for i in 0..CHUNK {
                        if let Some(restart) = &inputs[0] {
                            phase = restart[i].above(ZERO).without(memory[1].above(ZERO)).select(ZERO, phase);
                            memory[1] = restart[i];
                        }
                        let at = (phase + offset).fract();
                        out[0][i] = match knob[0] as u32 {
                            0 => sine(at),
                            1 => ONE - ((at + 0.25).fract() - 0.5).abs() * 4.0,
                            2 => at + at - ONE,
                            _ => F4::splat(0.5).above(at).select(ONE, -ONE)
                        } * knob[4];
                        phase = (phase + step).fract();
                    }
                    memory[0] = phase;
                }
                SAMPLE_HOLD => {
                    // memory: held, smoothed, clock before, take at once
                    let step = shared.steps[module];
                    let mut phase = shared.phases[module];
                    let smooth = if knob[2] <= 0.0 {1.0} else {(step * 4.0 / knob[2]).min(1.0)};
                    let mut random = self.random;
                    for i in 0..CHUNK {
                        let first = memory[3].above(ZERO);
                        let tick = match &inputs[1] {
                            Some(clock) => {
                                let tick = clock[i].above(ZERO).without(memory[2].above(ZERO));
                                memory[2] = clock[i];
                                tick
                            }
                            None => {
                                phase += step;
                                let tick = phase >= 1.0;
                                if tick {phase -= 1.0}
                                Mask::from([tick; LANES])
                            }
                        }.or(first);
                        let taken = match &inputs[0] {Some(signal) => signal[i], None => random.next()};
                        memory[0] = tick.select(taken, memory[0]);
                        memory[1] = first.select(memory[0], memory[1] + (memory[0] - memory[1]) * smooth);
                        memory[3] = ZERO;
                        out[0][i] = memory[1];
                    }
                    self.random = random;
                }
                FILTER => {
                    let signal = inputs[0].unwrap_or(SILENCE);
                    let pitch = inputs[2].unwrap_or(keys_pitch);
                    let resonance = 2.0 - 2.04 * knob[1];
                    let stages = if knob[5] > 0.5 {2} else {1};
                    let base = libm::log2f(knob[0]);
                    let (amount, follow) = (knob[2] * 5.0, knob[3] * (1.0 / 12.0));
                    let mode = knob[4] as u32;
                    for i in 0..CHUNK {
                        let octaves = (pitch[i] - 60.0) * follow + base;
                        let octaves = match &inputs[1] {Some(cutoff) => octaves + cutoff[i] * amount, None => octaves};
                        let g = tan(exp2(octaves).clamp(10.0, rate * 0.45) * (1.0 / rate));
                        let mut value = signal[i];
                        for stage in 0..stages {
                            let k = if stage == 0 {resonance} else {1.414};
                            let (one, two) = (memory[stage * 2], memory[stage * 2 + 1]);
                            // the state that feeds the resonance is bent, so it rings and never runs away
                            let bent = tanh(one * (1.0 / 1.5)) * 1.5;
                            let high = (value - (g + k) * bent - two) / (g * (g + k.max(0.0)) + 1.0);
                            let band = g * high + bent;
                            let low = g * band + two;
                            memory[stage * 2] = g * high + band;
                            memory[stage * 2 + 1] = g * band + low;
                            value = match mode {0 => low, 1 => band, 2 => high, _ => high + low};
                        }
                        out[0][i] = value;
                    }
                    for state in &mut memory[..4] {
                        *state = state.abs().above(F4::splat(1.0e-15)).select(state.tame(), ZERO);
                    }
                }
                AMP => {
                    let gain = math::db_to_gain(knob[0]);
                    let signal = inputs[0].unwrap_or(SILENCE);
                    match &inputs[1] {
                        Some(level) => for i in 0..CHUNK {out[0][i] = signal[i] * level[i] * gain},
                        None => for i in 0..CHUNK {out[0][i] = signal[i] * gain}
                    }
                }
                MIXER => for (input, signal) in inputs.iter().enumerate() {
                    if let Some(signal) = signal {for i in 0..CHUNK {out[0][i] = out[0][i] + signal[i] * knob[input]}}
                },
                SHAPER => {
                    let signal = inputs[0].unwrap_or(SILENCE);
                    let more = inputs[1].unwrap_or(SILENCE);
                    for i in 0..CHUNK {
                        let x = signal[i] * exp2((more[i] * 36.0 + knob[1]) * 0.166_096_4);
                        out[0][i] = match knob[0] as u32 {0 => tanh(x), 1 => x.clamp(-1.0, 1.0), _ => sine(x * 0.25)};
                    }
                }
                VALUE => out[0] = [F4::splat(knob[0]); CHUNK],
                ADD => out[0] = match (inputs[0], inputs[1]) {
                    (Some(a), Some(b)) => core::array::from_fn(|i| a[i] + b[i]),
                    (one, two) => one.or(two).unwrap_or(SILENCE)
                },
                MULTIPLY => out[0] = match (inputs[0], inputs[1]) {
                    (Some(a), Some(b)) => core::array::from_fn(|i| a[i] * b[i]),
                    (one, two) => one.or(two).unwrap_or(SILENCE)
                },
                RANGE => {
                    let signal = inputs[0].unwrap_or(SILENCE);
                    let (scale, offset) = if knob[2] > 0.5 {(0.5, 0.5)} else {(1.0, 0.0)};
                    for i in 0..CHUNK {out[0][i] = (signal[i] * scale + offset) * (knob[1] - knob[0]) + knob[0]}
                }
                QUANTIZE => {
                    // memory: the note asked for, the note of the key
                    let signal = inputs[0].unwrap_or(SILENCE);
                    for i in 0..CHUNK {
                        let note = (signal[i] + 0.5).floor();
                        if knob[0] <= 0.5 {out[0][i] = note} else {
                            if i == 0 || (note - memory[0]).abs().above(ZERO).bits() != 0 {
                                memory[1] = F4::from(note.array().map(|note| math::harmony::quantise(note as i32, shared.root, shared.scale) as f32));
                                memory[0] = note;
                            }
                            out[0][i] = memory[1];
                        }
                    }
                }
                COMPARE => {
                    let (a, b) = (inputs[0].unwrap_or(SILENCE), inputs[1].unwrap_or(SILENCE));
                    for i in 0..CHUNK {out[0][i] = a[i].above(b[i]).select(ONE, ZERO)}
                }
                GLIDE => {
                    // memory: value, take at once
                    let signal = inputs[0].unwrap_or(keys_pitch);
                    let speed = 1.0 - libm::exp2f(-6644.0 / (knob[0] * rate));
                    memory[0] = memory[1].above(ZERO).select(signal[0], memory[0]);
                    memory[1] = ZERO;
                    for i in 0..CHUNK {
                        memory[0] = memory[0] + (signal[i] - memory[0]) * speed;
                        out[0][i] = memory[0];
                    }
                }
                SCOPE => out[0] = inputs[0].unwrap_or(SILENCE),
                OUT => {
                    let volume = math::db_to_gain(knob[0]);
                    let one = inputs[0].unwrap_or(SILENCE);
                    let two = inputs[1].unwrap_or(one);
                    for i in 0..CHUNK {
                        sound[0][i] = sound[0][i] + one[i] * volume;
                        sound[1][i] = sound[1][i] + two[i] * volume;
                    }
                    out = [one, two, SILENCE, SILENCE];
                }
                _ => {}
            }
            // a loop that grows must not leave its voice
            for signal in &mut out {for value in signal.iter_mut() {*value = value.tame()}}
            self.memory[module] = memory;
            self.out[module] = out;
        }
        for (at, lane) in self.lanes.iter_mut().enumerate() {
            if !lane.held && running >> at & 1 == 0 {lane.stopping = true}
        }
        let fall = self.mask(|lane| lane.stopping).select(F4::splat(1.0 / (0.004 * rate)), ZERO);
        let mut peak = ZERO;
        for i in 0..CHUNK {
            self.fade = (self.fade - fall).max(ZERO);
            left[i] += (sound[0][i] * self.fade).sum();
            right[i] += (sound[1][i] * self.fade).sum();
            peak = peak.max(sound[0][i].abs()).max(sound[1][i].abs());
        }
        let (peak, fade) = (peak.array(), self.fade.array());
        for (at, lane) in self.lanes.iter_mut().enumerate().filter(|(_, lane)| lane.active) {
            lane.silent = if lane.held || peak[at] > 1.0e-5 {0} else {lane.silent + 1};
            if fade[at] <= 0.0 || lane.silent > SILENT_CHUNKS {
                (lane.active, lane.held) = (false, false);
                self.fade = self.fade.with(at, 0.0);
            }
        }
    }
}
