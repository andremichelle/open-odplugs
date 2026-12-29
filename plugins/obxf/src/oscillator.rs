//! The steps and ramps in the waves of one oscillator of four voices, taken from its phases and put in as band-limited
//! residuals. Which frame has one is found for four voices at once, the rare frame that has is done voice by voice.
use crate::group::{CHUNK, LANES};
use crate::simd::{each_lane, F4, U4};
use crate::tables::{Table, LENGTH, PLACES};

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Waves {pub saw: bool, pub pulse: bool}

impl Waves {
    fn triangle(self) -> bool {!self.saw && !self.pulse}
}

#[derive(Clone, Copy)]
pub struct Tables {pub step: &'static Table, pub ramp: &'static Table}

/// A residual starts in the frame before the first it changes.
const ROOM: usize = CHUNK + LENGTH + 1;

/// What the residuals of four voices add up to, shared by all oscillators while they render.
pub struct Residuals([[f32; ROOM]; LANES]);

impl Residuals {
    #[inline(always)]
    fn add(&mut self, lane: usize, frame: usize, table: &Table, place: f32, scale: f32) {
        let place = place * PLACES as f32;
        // not a number where the frequency is 0
        let index = (place as i32).clamp(0, PLACES as i32 - 1) as usize;
        let part = place - index as f32;
        let (first, second) = (F4::splat((1.0 - part) * scale), F4::splat(part * scale));
        let target = &mut self.0[lane][frame..frame + LENGTH];
        for ((target, a), b) in target.chunks_exact_mut(4).zip(table[index].chunks_exact(4)).zip(table[index + 1].chunks_exact(4)) {
            (F4::load(target) + F4::load(a) * first + F4::load(b) * second).store(target);
        }
    }
}

/// Where the oscillator that leads started again, in parts of a frame before it, below 0 where it did not.
pub type Sync = F4;

pub struct Oscillator {
    phase: F4,
    width: F4,
    // the pulse is up
    up: U4,
    tail: [[f32; LENGTH - 1]; LANES]
}

impl Oscillator {
    pub fn init(&mut self, phase: F4) {self.phase = phase}

    /// Runs over `steps`, the frequencies in cycles a frame, and leaves the waves without their residuals in `naive`. With `follows` it
    /// starts again where `syncs` says so, without it writes there where it did.
    #[inline(always)]
    pub fn run(&mut self, waves: Waves, tables: Tables, follows: bool, steps: &[F4], widths: &[F4], syncs: &mut [Sync], naive: &mut [F4],
               residuals: &mut Residuals) {
        let (zero, half, one) = (F4::splat(0.0), F4::splat(0.5), F4::splat(1.0));
        for (tail, residual) in self.tail.iter().zip(&mut residuals.0) {
            residual[1..LENGTH].copy_from_slice(tail);
            residual[LENGTH..].fill(0.0);
        }
        let triangle = waves.triangle();
        for (frame, (((&step, &width), sync), naive)) in steps.iter().zip(widths).zip(syncs).zip(naive).enumerate() {
            let mut phase = self.phase + step;
            let mut events = phase.reaches(one);
            if waves.pulse {events = events.or(phase.reaches(width).without(self.up))}
            if triangle {events = events.or(phase.reaches(half).without((phase - step).reaches(half)))}
            if follows {events = events.or(sync.reaches(zero))}
            let mut restart = F4::splat(-1.0);
            if events.any() {
                each_lane(events.lanes(), |lane| {
                    let (now, step) = (phase.lane(lane), step.lane(lane));
                    let sync = if follows {sync.lane(lane)} else {-1.0};
                    if waves.pulse {
                        let mut up = self.up.array();
                        up[lane] = if pulse(residuals, lane, frame, tables, now, step, sync, [self.width.lane(lane), width.lane(lane)], up[lane] != 0) {u32::MAX} else {0};
                        self.up = U4::from(up);
                    }
                    if waves.saw {saw(residuals, lane, frame, tables, now, step, sync)}
                    if triangle {ramps(residuals, lane, frame, tables, now, step, sync)}
                    let mut after = now;
                    if now >= 1.0 {
                        after -= 1.0;
                        restart = restart.with(lane, after / step);
                    }
                    if sync >= 0.0 {after = step * sync}
                    phase = phase.with(lane, after);
                });
            }
            if !follows {*sync = restart}
            self.width = width;
            self.phase = phase;
            let mut value = zero;
            if waves.pulse {value = width - one + phase.reaches(width).keep(one)}
            if waves.saw {value = value + phase - half}
            if triangle {value = half - F4::splat(2.0) * (phase - half).abs()}
            *naive = value;
        }
        let frames = steps.len();
        for (tail, residual) in self.tail.iter_mut().zip(&residuals.0) {tail.copy_from_slice(&residual[frames + 1..frames + LENGTH])}
    }
}

/// Takes the residuals from the waves.
#[inline(always)]
pub fn correct(residuals: &Residuals, waves: &mut [F4]) {
    for (group, waves) in waves.chunks_mut(4).enumerate() {
        let from = group * 4 + 1;
        let rows = F4::transpose(core::array::from_fn(|lane| F4::load(&residuals.0[lane][from..from + 4])));
        for (wave, row) in waves.iter_mut().zip(rows) {*wave = *wave - row}
    }
}

fn saw(residuals: &mut Residuals, lane: usize, frame: usize, tables: Tables, mut phase: f32, step: f32, sync: f32) {
    if phase >= 1.0 {
        let place = (phase - 1.0) / step;
        if place > sync {
            phase -= 1.0;
            residuals.add(lane, frame, tables.step, place, 1.0);
        }
    }
    if sync >= 0.0 {residuals.add(lane, frame, tables.step, sync, phase - step * sync)}
}

/// Gives whether the pulse is up after it.
fn pulse(residuals: &mut Residuals, lane: usize, frame: usize, tables: Tables, mut phase: f32, step: f32, sync: f32, [before, width]: [f32; 2], mut up: bool) -> bool {
    let pace = step - (width - before);
    for round in 0..2 {
        if up && phase >= 1.0 {
            let place = (phase - 1.0) / step;
            if place > sync {
                phase -= 1.0;
                residuals.add(lane, frame, tables.step, place, 1.0);
                up = false;
            }
        }
        if round == 0 && !up && phase >= width && phase - pace <= width {
            let place = (phase - width) / pace;
            if place > sync {
                residuals.add(lane, frame, tables.step, place, -1.0);
                up = true;
            }
        }
    }
    if sync >= 0.0 {
        if up {residuals.add(lane, frame, tables.step, sync, 1.0)}
        up = false;
    }
    up
}

fn ramps(residuals: &mut Residuals, lane: usize, frame: usize, tables: Tables, mut phase: f32, step: f32, sync: f32) {
    // half the residual's 32 frames, up and down by 2
    let turn = 4.0 * (LENGTH / 2) as f32 * step;
    let mut passed = true;
    for round in 0..2 {
        if passed && phase >= 1.0 {
            let place = (phase - 1.0) / step;
            if place > sync {
                phase -= 1.0;
                residuals.add(lane, frame, tables.ramp, place, -turn);
            } else {
                passed = false;
            }
        }
        if round == 0 && passed && phase >= 0.5 && phase - step < 0.5 {
            let place = (phase - 0.5) / step;
            if place > sync {residuals.add(lane, frame, tables.ramp, place, turn)}
        }
    }
    if sync >= 0.0 {
        let phase = phase - step * sync;
        if phase > 0.5 {residuals.add(lane, frame, tables.ramp, sync, -turn)}
        residuals.add(lane, frame, tables.step, sync, 1.0 - 2.0 * (phase - 0.5).abs());
    }
}
