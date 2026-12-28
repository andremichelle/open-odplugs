//! Notes to the lines of the CPU, as core/voice_keys.h does it without the ROM: GATE+TRIG plays the newest note and falls
//! back to the lowest, the others play the lowest, and the gate only closes when no note is held.

use crate::circuit::{Lines, Trigger};

const MAX_HELD: usize = 32;
const GAP_SECONDS: f64 = 0.003; // a repeated note closes the gate for a loop of the firmware
const CLOCK_RESET_SECONDS: f64 = 0.002;
const LOWEST: f64 = 53.0; // the lowest key at TRANSPOSE L

/// the switches the CPU reads
#[derive(Clone, Copy, PartialEq)]
pub struct Switches {
    pub range: u32, // 16', 8', 4', 2'
    pub transpose: u32, // L, M, H
    pub trigger: Trigger
}

pub struct Keys {
    held: [(u32, f64); MAX_HELD], // id and pitch, the oldest first
    count: usize,
    newest: Option<u32>,
    sounding: Option<f64>,
    gap: u32,
    clock_reset: u32,
    gap_frames: u32,
    clock_reset_frames: u32,
    pub switches: Switches,
    lines: Lines
}

impl Keys {
    pub fn new(rate: f64) -> Self {
        let frames = |seconds: f64| ((seconds * rate + 0.5) as u32).max(1);
        Self {
            held: [(0, 0.0); MAX_HELD], count: 0, newest: None, sounding: None, gap: 0, clock_reset: 0,
            gap_frames: frames(GAP_SECONDS), clock_reset_frames: frames(CLOCK_RESET_SECONDS),
            switches: Switches {range: 1, transpose: 1, trigger: Trigger::GateTrig}, lines: Lines::REST
        }
    }

    pub fn reset(&mut self) {
        self.count = 0;
        self.newest = None;
        self.sounding = None;
        self.gap = 0;
        self.clock_reset = 0;
        self.lines = Lines::REST;
    }

    pub fn on(&mut self, id: u32, pitch: f64) {
        if self.lines.gate && self.sounding == Some(pitch) {self.gap = self.gap_frames}
        if self.count == 0 && self.switches.trigger == Trigger::Lfo {self.clock_reset = self.clock_reset_frames}
        if self.count == MAX_HELD {self.remove(0)}
        self.held[self.count] = (id, pitch);
        self.count += 1;
        self.newest = Some(id);
    }

    pub fn off(&mut self, id: u32) {
        let Some(index) = self.held[..self.count].iter().position(|(held, _)| *held == id) else {return};
        self.remove(index);
        if self.newest == Some(id) {self.newest = None}
    }

    pub fn all_off(&mut self) {
        self.count = 0;
        self.newest = None;
    }

    /// once per sample, the lines if they changed
    #[inline(always)]
    pub fn next(&mut self) -> Option<Lines> {
        let held = &self.held[..self.count];
        if !held.is_empty() {
            let newest = if self.switches.trigger == Trigger::GateTrig {self.newest} else {None};
            let newest = newest.and_then(|id| held.iter().rev().find(|(held, _)| *held == id)).map(|(_, pitch)| *pitch);
            self.sounding = Some(newest.unwrap_or_else(|| held.iter().fold(f64::INFINITY, |lowest, (_, pitch)| lowest.min(*pitch))));
        }
        let lines = Lines {
            kcv: self.sounding.map_or(0.0, |pitch| pitch - LOWEST + 12.0 * self.switches.transpose as f64 + 5.0),
            range: 12.0 * (self.switches.range + 1) as f64,
            random: 0.0,
            gate: self.count > 0 && self.gap == 0,
            clock_reset: self.clock_reset > 0
        };
        self.gap = self.gap.saturating_sub(1);
        self.clock_reset = self.clock_reset.saturating_sub(1);
        if lines == self.lines {return None}
        self.lines = lines;
        Some(lines)
    }

    fn remove(&mut self, index: usize) {
        self.held.copy_within(index + 1..self.count, index);
        self.count -= 1;
    }
}
