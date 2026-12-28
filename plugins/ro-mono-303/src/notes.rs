//! Notes to the lines of the 303's CPU, as in core/midi.h of the original: a note that starts while another is held
//! slides to its pitch, the end of the newest note slides back to the one before.

use crate::voice::Lines;

const MAX_HELD: usize = 32;

pub struct Notes {
    held: [(u32, f64); MAX_HELD], // id and pitch, the oldest first
    count: usize,
    lines: Lines,
    changed: bool,
    trigger: bool, // a note started anew since the last change was taken
    started: bool // a note started at all
}

pub struct Change {
    pub lines: Lines,
    pub trigger: bool,
    pub started: bool
}

impl Notes {
    pub const NONE: Self =
        Self {held: [(0, 0.0); MAX_HELD], count: 0, lines: Lines::DEFAULT, changed: false, trigger: false, started: false};

    pub fn lines(&self) -> Lines {self.lines}

    pub fn on(&mut self, id: u32, note: f64, accent: bool) {
        let slide = self.count > 0;
        if self.count == MAX_HELD {self.remove(0)}
        self.held[self.count] = (id, note);
        self.count += 1;
        self.lines = Lines {note, gate: true, accent, slide};
        self.changed = true;
        self.trigger |= !slide;
        self.started = true;
    }

    pub fn off(&mut self, id: u32) {
        let Some(index) = self.held[..self.count].iter().position(|(held, _)| *held == id) else {return};
        let newest = index + 1 == self.count;
        self.remove(index);
        if self.count == 0 {
            self.lines.gate = false
        } else if newest {
            self.lines.note = self.held[self.count - 1].1;
            self.lines.slide = true
        }
        self.changed = true;
    }

    pub fn all_off(&mut self) {
        self.count = 0;
        self.lines.gate = false;
        self.changed = true;
    }

    pub fn newest(&self) -> Option<f64> {self.held[..self.count].last().map(|(_, note)| *note)}

    pub fn take_change(&mut self) -> Option<Change> {
        if !self.changed {return None}
        let change = Change {lines: self.lines, trigger: self.trigger, started: self.started};
        self.changed = false;
        self.trigger = false;
        self.started = false;
        Some(change)
    }

    fn remove(&mut self, index: usize) {
        self.held.copy_within(index + 1..self.count, index);
        self.count -= 1;
    }
}
