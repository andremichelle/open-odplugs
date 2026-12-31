//! What the boxes say, copied out of the observed tables: every module has a slot for as long as its box is there.
use abi::{Table, TableColumn, TABLE_NONE};
use crate::spec::{Scale, KINDS, KNOBS, OUT, SPEC};

pub const MODULES: usize = 64;
pub const INPUTS: usize = 5;
pub const OUTPUTS: usize = 4;
pub const CABLES: usize = 256;
pub const LINKS: usize = 256;
const FIRST_INPUT: u32 = 10;
const FIRST_OUTPUT: u32 = 20;
const FIRST_KNOB: u32 = 30;

pub const MODULE_COLUMNS: [TableColumn; 10] = [TableColumn::id(), TableColumn::value(4),
    TableColumn::value(30), TableColumn::value(31), TableColumn::value(32), TableColumn::value(33),
    TableColumn::value(34), TableColumn::value(35), TableColumn::value(36), TableColumn::value(37)];
pub const CABLE_COLUMNS: [TableColumn; 4] = [TableColumn::target_id(3), TableColumn::target_field(3),
    TableColumn::target_id(4), TableColumn::target_field(4)];
pub const LINK_COLUMNS: [TableColumn; 4] = [TableColumn::target_id(3), TableColumn::target_field(3),
    TableColumn::value(4), TableColumn::value(5)];

pub const NONE: u8 = u8::MAX;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cable {pub source: u8, pub output: u8, pub target: u8, pub input: u8}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Link {pub module: u8, pub knob: u8, pub macro_index: u8, pub amount: f32}

#[derive(Clone)]
pub struct Patch {
    /// The box in a slot, `TABLE_NONE` for a free one.
    pub boxes: [u32; MODULES],
    pub kinds: [u8; MODULES],
    /// The slots in the order of the table, the editor sorts its modules the same way.
    pub rows: [u8; MODULES],
    pub row_count: usize,
    /// 0 to 1 for a continuous knob, the value itself for a choice.
    pub knobs: [[f32; KNOBS]; MODULES],
    pub cables: [Cable; CABLES],
    pub cable_count: usize,
    pub links: [Link; LINKS],
    pub link_count: usize,
    /// Sources come before what they feed.
    pub order: [u8; MODULES],
    pub order_count: usize,
    /// Whether a module reaches Out.
    pub heard: [bool; MODULES],
    /// Where the cables of an input start, they are sorted by it.
    first: [[u16; INPUTS + 1]; MODULES]
}

pub fn unit_of(kind: usize, knob: usize, value: f32) -> f32 {
    let spec = &SPEC[kind][knob];
    match spec.scale {
        Scale::Linear | Scale::Whole => (value - spec.min) / (spec.max - spec.min),
        Scale::Exponential => libm::logf(value / spec.min) / libm::logf(spec.max / spec.min),
        Scale::Choice => value
    }
}

pub fn value_of(kind: usize, knob: usize, unit: f32) -> f32 {
    let spec = &SPEC[kind][knob];
    match spec.scale {
        Scale::Linear => spec.min + unit * (spec.max - spec.min),
        Scale::Whole => libm::roundf(spec.min + unit * (spec.max - spec.min)),
        Scale::Exponential => spec.min * libm::expf(unit * libm::logf(spec.max / spec.min)),
        Scale::Choice => unit
    }
}

impl Patch {
    pub const EMPTY: Self = Self {
        boxes: [TABLE_NONE; MODULES], kinds: [NONE; MODULES], rows: [0; MODULES], row_count: 0, knobs: [[0.0; KNOBS]; MODULES],
        cables: [Cable {source: 0, output: 0, target: 0, input: 0}; CABLES], cable_count: 0,
        links: [Link {module: 0, knob: 0, macro_index: 0, amount: 0.0}; LINKS], link_count: 0,
        order: [0; MODULES], order_count: 0, heard: [false; MODULES], first: [[0; INPUTS + 1]; MODULES]
    };

    fn slot_of(&self, id: u32) -> Option<usize> {
        if id == TABLE_NONE {None} else {self.boxes.iter().position(|&own| own == id)}
    }

    /// The cables and links come with it: a module that left makes room for another one.
    pub fn read(&mut self, modules: &Table, cables: &Table, links: &Table) {
        self.read_modules(modules);
        self.read_cables(cables);
        self.read_links(links);
        self.sort();
    }

    fn read_modules(&mut self, table: &Table) {
        let is_known = |row: usize| table.word(row, 0) != TABLE_NONE && (0..KINDS as i32).contains(&table.int(row, 1));
        for slot in 0..MODULES {
            if self.boxes[slot] != TABLE_NONE && !(0..table.rows()).any(|row| is_known(row) && table.word(row, 0) == self.boxes[slot]) {
                (self.boxes[slot], self.kinds[slot]) = (TABLE_NONE, NONE);
            }
        }
        self.row_count = 0;
        for row in (0..table.rows()).filter(|&row| is_known(row)) {
            let id = table.word(row, 0);
            let Some(slot) = self.slot_of(id).or_else(|| self.boxes.iter().position(|&own| own == TABLE_NONE)) else {continue};
            let kind = table.int(row, 1) as usize;
            (self.boxes[slot], self.kinds[slot]) = (id, kind as u8);
            self.rows[self.row_count] = slot as u8;
            self.row_count += 1;
            for knob in 0..KNOBS {
                let spec = &SPEC[kind][knob];
                let word = table.word(row, 2 + knob);
                // an int of -1 has the bits of `TABLE_NONE`
                let value = if word == TABLE_NONE && spec.scale != Scale::Whole {spec.value} else {
                    match spec.scale {
                        Scale::Linear | Scale::Exponential => f32::from_bits(word),
                        Scale::Whole | Scale::Choice => word as i32 as f32
                    }
                };
                self.knobs[slot][knob] = if spec.max > spec.min {unit_of(kind, knob, value.clamp(spec.min, spec.max))} else {0.0};
            }
        }
    }

    fn read_cables(&mut self, table: &Table) {
        self.cable_count = 0;
        for row in 0..table.rows() {
            let (Some(source), Some(target)) = (self.slot_of(table.word(row, 0)), self.slot_of(table.word(row, 2))) else {continue};
            let (output, input) = (table.word(row, 1).wrapping_sub(FIRST_OUTPUT), table.word(row, 3).wrapping_sub(FIRST_INPUT));
            if output >= OUTPUTS as u32 || input >= INPUTS as u32 || self.cable_count == CABLES {continue}
            self.cables[self.cable_count] = Cable {source: source as u8, output: output as u8, target: target as u8, input: input as u8};
            self.cable_count += 1;
        }
    }

    fn read_links(&mut self, table: &Table) {
        self.link_count = 0;
        for row in 0..table.rows() {
            let Some(module) = self.slot_of(table.word(row, 0)) else {continue};
            let knob = table.word(row, 1).wrapping_sub(FIRST_KNOB);
            if knob >= KNOBS as u32 || self.link_count == LINKS {continue}
            self.links[self.link_count] = Link {module: module as u8, knob: knob as u8, macro_index: table.int(row, 2) as u8 & 7, amount: table.float(row, 3)};
            self.link_count += 1;
        }
    }

    #[inline]
    pub fn sources(&self, module: usize, input: usize) -> &[Cable] {
        &self.cables[self.first[module][input] as usize..self.first[module][input + 1] as usize]
    }

    /// Cables by target and input, then the modules so that a source comes first. A cable that closes a loop is
    /// read before its source is computed, so it carries the chunk before.
    fn sort(&mut self) {
        let count = self.cable_count;
        self.cables[..count].sort_unstable_by_key(|cable| (cable.target, cable.input, cable.source, cable.output));
        let mut at = 0;
        for module in 0..MODULES {
            for input in 0..INPUTS {
                self.first[module][input] = at as u16;
                while at < count && (self.cables[at].target, self.cables[at].input) == (module as u8, input as u8) {at += 1}
            }
            self.first[module][INPUTS] = at as u16;
        }
        // a walk to the sources without recursion: 0 new, 1 on the way, 2 done. Out first, so what it reaches is heard
        let mut state = [0u8; MODULES];
        let mut stack = [(0u8, 0u16); MODULES];
        self.order_count = 0;
        self.heard = [false; MODULES];
        for pass in 0..2 {
            for root in 0..MODULES {
                if self.kinds[root] == NONE || state[root] != 0 || (pass == 0 && self.kinds[root] != OUT as u8) {continue}
                let mut depth = 1;
                stack[0] = (root as u8, self.first[root][0]);
                state[root] = 1;
                while depth > 0 {
                    let (module, next) = stack[depth - 1];
                    let module = module as usize;
                    if next < self.first[module][INPUTS] {
                        stack[depth - 1].1 += 1;
                        let source = self.cables[next as usize].source as usize;
                        if state[source] == 0 {
                            state[source] = 1;
                            stack[depth] = (source as u8, self.first[source][0]);
                            depth += 1;
                        }
                    } else {
                        state[module] = 2;
                        self.heard[module] = pass == 0;
                        self.order[self.order_count] = module as u8;
                        self.order_count += 1;
                        depth -= 1;
                    }
                }
            }
        }
    }

    /// Whether the way to Out is the same, so a change needs no fade.
    pub fn sounds_as(&self, other: &Self) -> bool {
        let same = |slot: usize| self.heard[slot] == other.heard[slot] && (!self.heard[slot] || self.boxes[slot] == other.boxes[slot]);
        (0..MODULES).all(same) && self.heard_cables().eq(other.heard_cables())
    }

    fn heard_cables(&self) -> impl Iterator<Item = &Cable> {
        self.cables[..self.cable_count].iter().filter(|cable| self.heard[cable.target as usize])
    }
}
