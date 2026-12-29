//! The ProTracker 2.3A playroutine (PT-CIAPlay.s, Peter "Crayon" Hanning / Mushroom Studios 1992, public domain),
//! translated from 68000 assembly with its quirks. One `tick` is one interrupt.
use crate::paula::{address, Paula};
use crate::tables::{FUNK, PERIODS, VIBRATO};

pub const HEADER: usize = 1084;
pub const PATTERN: usize = 1024;

/// The header and the patterns. Reads behind the end give 0.
#[derive(Clone, Copy)]
pub struct Song<'a>(pub &'a [u8]);

impl Song<'_> {
    fn byte(&self, at: usize) -> u8 {self.0.get(at).copied().unwrap_or(0)}
    fn word(&self, at: usize) -> u16 {(self.byte(at) as u16) << 8 | self.byte(at + 1) as u16}
}

#[derive(Clone, Copy)]
pub struct Voice {
    note: u16,
    cmd: u8,
    arg: u8,
    start: u32,
    length: u16,
    loop_start: u32,
    replen: u16,
    period: u16,
    finetune: u8,
    volume: u8,
    porta_up: bool,
    porta_speed: u8,
    wanted: u16,
    vibrato_cmd: u8,
    vibrato_pos: u8,
    tremolo_cmd: u8,
    tremolo_pos: u8,
    wave_control: u8,
    gliss_funk: u8,
    sample_offset: u8,
    loop_row: u8,
    loop_count: u8,
    funk_offset: u8,
    wave_start: u32
}

#[derive(Clone, Copy)]
pub struct Machine {
    pub paula: Paula,
    /// Bytes of sample data inverted since the song's start.
    pub inverts: u32,
    voices: [Voice; 4],
    enabled: bool,
    speed: u8,
    counter: u8,
    pub position: u8,
    break_row: u8,
    jump: bool,
    break_flag: bool,
    low_mask: u8,
    delay: u8,
    delaying: u8,
    offset: u16,
    dma: u16
}

// The routine reads behind its table for the highest notes of finetune -1, there lie the variables of channel 1.
fn period_at(index: usize, first: &Voice) -> u16 {
    if index < PERIODS.len() {return PERIODS[index]}
    match index - PERIODS.len() {
        0 => first.note,
        1 => (first.cmd as u16) << 8 | first.arg as u16,
        2 => (first.start >> 16) as u16,
        3 => first.start as u16,
        4 => first.length,
        5 => (first.loop_start >> 16) as u16,
        6 => first.loop_start as u16,
        7 => first.replen,
        8 => first.period,
        9 => (first.finetune as u16) << 8 | first.volume as u16,
        10 => 1,
        11 => (first.porta_up as u16) << 8 | first.porta_speed as u16,
        12 => first.wanted,
        13 => (first.vibrato_cmd as u16) << 8 | first.vibrato_pos as u16,
        14 => (first.tremolo_cmd as u16) << 8 | first.tremolo_pos as u16,
        _ => (first.wave_control as u16) << 8 | first.gliss_funk as u16
    }
}

// a word moved into a byte register's place keeps the sign of the byte
fn negative(value: u8) -> bool {value & 0x80 != 0}

impl Machine {
    /// Before the first tick of row 0. `mt_init` leaves the routine five empty ticks earlier.
    pub fn start(&mut self) {
        // SAFETY: numbers, bools and arrays of them
        *self = unsafe { core::mem::zeroed() };
        self.speed = 6;
        self.counter = 5;
        self.enabled = true;
        self.paula.start();
    }

    pub fn row(&self) -> u8 {(self.offset >> 4) as u8}

    /// Ticks a row takes, never 0.
    pub fn ticks_per_row(&self) -> u32 {if self.speed == 0 {6} else {self.speed as u32}}

    /// One interrupt. `invert` gets the address of a sample byte to flip (Invert Loop) and how many were before it.
    pub fn tick(&mut self, song: &Song, invert: &mut dyn FnMut(u32, u32)) {
        if !self.enabled {return}
        self.counter = self.counter.wrapping_add(1);
        if self.counter < self.speed {
            self.effects(invert);
        } else {
            self.counter = 0;
            if self.delaying == 0 {self.new_row(song, invert)} else {self.effects(invert)}
            self.advance();
        }
        while self.jump || self.offset >= 1024 {self.next_position(song)}
    }

    fn advance(&mut self) {
        self.offset = self.offset.wrapping_add(16);
        if self.delay != 0 {
            self.delaying = self.delay;
            self.delay = 0;
        }
        if self.delaying != 0 {
            self.delaying -= 1;
            if self.delaying != 0 {self.offset = self.offset.wrapping_sub(16)}
        }
        if self.break_flag {
            self.break_flag = false;
            self.offset = (self.break_row as u16) << 4;
            self.break_row = 0;
        }
    }

    fn next_position(&mut self, song: &Song) {
        self.offset = (self.break_row as u16) << 4;
        self.break_row = 0;
        self.jump = false;
        self.position = self.position.wrapping_add(1) & 0x7f;
        if self.position >= song.byte(950) {self.position = 0}
    }

    fn effects(&mut self, invert: &mut dyn FnMut(u32, u32)) {
        for channel in 0..4 {self.check_effect(channel, invert)}
    }

    fn new_row(&mut self, song: &Song, invert: &mut dyn FnMut(u32, u32)) {
        let pattern = song.byte(952 + self.position as usize) as usize;
        let mut cell = HEADER + pattern * PATTERN + self.offset as usize;
        self.dma = 0;
        for channel in 0..4 {
            self.play_voice(channel, cell, song, invert);
            cell += 4;
        }
        self.paula.set_dma(0x8000 | self.dma);
        for channel in 0..4 {self.set_loop(channel)}
    }

    fn set_loop(&mut self, channel: usize) {
        let voice = &self.voices[channel];
        self.paula.set_location(channel, voice.loop_start);
        self.paula.channels[channel].length = voice.replen;
    }

    fn reset_period(&mut self, channel: usize) {
        self.paula.channels[channel].period = self.voices[channel].period;
    }

    fn set_volume(&mut self, channel: usize, volume: u16) {self.paula.channels[channel].volume = volume}

    fn play_voice(&mut self, channel: usize, cell: usize, song: &Song, invert: &mut dyn FnMut(u32, u32)) {
        let old = &self.voices[channel];
        if old.note == 0 && old.cmd == 0 && old.arg == 0 {self.reset_period(channel)}
        let voice = &mut self.voices[channel];
        // F00 leaves the routine reading the rest of the row from the hardware registers, which read as 0
        let cell = if self.enabled {cell} else {usize::MAX - 3};
        voice.note = song.word(cell);
        voice.cmd = song.byte(cell + 2);
        voice.arg = song.byte(cell + 3);
        let sample = (voice.cmd >> 4 | (voice.note >> 8) as u8 & 0xf0) as usize;
        if sample != 0 {
            let header = 12 + 30 * sample;
            voice.start = address(sample - 1);
            voice.length = song.word(header);
            voice.finetune = song.byte(header + 2);
            voice.volume = song.byte(header + 3);
            let repeat = song.word(header + 4);
            voice.replen = song.word(header + 6);
            voice.loop_start = voice.start.wrapping_add(repeat.wrapping_mul(2) as u32);
            voice.wave_start = voice.loop_start;
            if repeat != 0 {voice.length = repeat.wrapping_add(voice.replen)}
            let volume = voice.volume as u16;
            self.set_volume(channel, volume);
        }
        let voice = &self.voices[channel];
        if voice.note & 0xfff == 0 {return self.check_more_effects(channel, invert)}
        if voice.cmd & 0xf == 0xe && voice.arg & 0xf0 == 0x50 {
            self.set_finetune(channel);
        } else if matches!(voice.cmd & 0xf, 3 | 5) {
            self.set_tone_porta(channel);
            return self.check_more_effects(channel, invert);
        } else if voice.cmd & 0xf == 9 {
            // the offset is added here and once more below, as the original does
            self.check_more_effects(channel, invert);
        }
        self.set_period(channel, invert)
    }

    fn set_period(&mut self, channel: usize, invert: &mut dyn FnMut(u32, u32)) {
        let first = self.voices[0];
        let voice = &mut self.voices[channel];
        let note = voice.note & 0xfff;
        let index = (0..37).find(|&index| note >= period_at(index, &first)).unwrap_or(37);
        voice.period = period_at(voice.finetune as usize * 36 + index, &first);
        if voice.cmd & 0xf != 0xe || voice.arg & 0xf0 != 0xd0 {
            if voice.wave_control & 0x04 == 0 {voice.vibrato_pos = 0}
            if voice.wave_control & 0x40 == 0 {voice.tremolo_pos = 0}
            let (start, length, period) = (voice.start, voice.length, voice.period);
            self.paula.set_dma(1 << channel);
            self.paula.set_location(channel, start);
            self.paula.channels[channel].length = length;
            self.paula.channels[channel].period = period;
            self.dma |= 1 << channel;
        }
        self.check_more_effects(channel, invert)
    }

    fn set_tone_porta(&mut self, channel: usize) {
        let first = self.voices[0];
        let voice = &mut self.voices[channel];
        let note = voice.note & 0xfff;
        // 37 periods a finetune, the table has 36
        let table = voice.finetune as usize * 37;
        let mut index = (0..37).find(|&index| note >= period_at(table + index, &first)).unwrap_or(35);
        if voice.finetune & 8 != 0 && index != 0 {index -= 1}
        let wanted = period_at(table + index, &first);
        voice.wanted = wanted;
        voice.porta_up = false;
        if wanted == voice.period {
            voice.wanted = 0;
        } else if (wanted as i16) < voice.period as i16 {
            voice.porta_up = true;
        }
    }

    fn check_effect(&mut self, channel: usize, invert: &mut dyn FnMut(u32, u32)) {
        self.update_funk(channel, invert);
        let voice = &self.voices[channel];
        let command = voice.cmd & 0xf;
        if command == 0 && voice.arg == 0 {return self.reset_period(channel)}
        match command {
            0 => self.arpeggio(channel),
            1 => self.porta_up(channel),
            2 => self.porta_down(channel),
            3 => self.tone_porta(channel, true),
            4 => self.vibrato(channel, true),
            5 => {
                self.tone_porta(channel, false);
                self.volume_slide(channel);
            }
            6 => {
                self.vibrato(channel, false);
                self.volume_slide(channel);
            }
            0xe => self.extended(channel, invert),
            _ => {
                self.reset_period(channel);
                if command == 7 {self.tremolo(channel)} else if command == 0xa {self.volume_slide(channel)}
            }
        }
    }

    fn check_more_effects(&mut self, channel: usize, invert: &mut dyn FnMut(u32, u32)) {
        self.update_funk(channel, invert);
        let voice = &mut self.voices[channel];
        let arg = voice.arg;
        match voice.cmd & 0xf {
            0x9 => {
                if arg != 0 {voice.sample_offset = arg}
                let words = (voice.sample_offset as u16) << 7;
                if (words as i16) < voice.length as i16 {
                    voice.length -= words;
                    voice.start = voice.start.wrapping_add(words.wrapping_mul(2) as u32);
                } else {
                    voice.length = 1;
                }
            }
            0xb => {
                self.position = arg.wrapping_sub(1);
                self.break_row = 0;
                self.jump = true;
            }
            0xd => {
                let row = (arg >> 4) * 10 + (arg & 0xf);
                self.break_row = if row > 63 {0} else {row};
                self.jump = true;
            }
            0xe => self.extended(channel, invert),
            0xf => {
                if arg == 0 {
                    self.enabled = false;
                    for channel in 0..4 {self.set_volume(channel, 0)}
                    self.paula.set_dma(0xf);
                } else if arg < 32 {
                    self.counter = 0;
                    self.speed = arg;
                }
                // from 32 on it is a tempo, which the project gives here
            }
            0xc => {
                voice.volume = arg.min(0x40);
                let volume = voice.volume as u16;
                self.set_volume(channel, volume);
            }
            _ => self.reset_period(channel)
        }
    }

    fn arpeggio(&mut self, channel: usize) {
        let first = self.voices[0];
        let voice = &self.voices[channel];
        let step = match self.counter % 3 {
            0 => return self.reset_period(channel),
            1 => voice.arg >> 4,
            _ => voice.arg & 0xf
        } as usize;
        let table = voice.finetune as usize * 36;
        if let Some(index) = (0..37).find(|&index| voice.period >= period_at(table + index, &first)) {
            self.paula.channels[channel].period = period_at(table + index + step, &first);
        }
    }

    fn masked_arg(&mut self, channel: usize) -> u16 {
        let value = self.voices[channel].arg & self.low_mask;
        self.low_mask = 0xff;
        value as u16
    }

    fn porta_up(&mut self, channel: usize) {
        let amount = self.masked_arg(channel);
        let voice = &mut self.voices[channel];
        voice.period = voice.period.wrapping_sub(amount);
        if voice.period & 0xfff < 113 {voice.period = voice.period & 0xf000 | 113}
        self.paula.channels[channel].period = voice.period & 0xfff;
    }

    fn porta_down(&mut self, channel: usize) {
        let amount = self.masked_arg(channel);
        let voice = &mut self.voices[channel];
        voice.period = voice.period.wrapping_add(amount);
        if voice.period & 0xfff >= 856 {voice.period = voice.period & 0xf000 | 856}
        self.paula.channels[channel].period = voice.period & 0xfff;
    }

    fn tone_porta(&mut self, channel: usize, command: bool) {
        let first = self.voices[0];
        let voice = &mut self.voices[channel];
        if command && voice.arg != 0 {
            voice.porta_speed = voice.arg;
            voice.arg = 0;
        }
        if voice.wanted == 0 {return}
        let speed = voice.porta_speed as u16;
        let arrived = if voice.porta_up {
            voice.period = voice.period.wrapping_sub(speed);
            voice.wanted as i16 >= voice.period as i16
        } else {
            voice.period = voice.period.wrapping_add(speed);
            voice.wanted as i16 <= voice.period as i16
        };
        if arrived {
            voice.period = voice.wanted;
            voice.wanted = 0;
        }
        let mut period = voice.period;
        if voice.gliss_funk & 0xf != 0 {
            let table = voice.finetune as usize * 36;
            period = period_at(table + (0..36).find(|&index| period >= period_at(table + index, &first)).unwrap_or(35), &first);
        }
        self.paula.channels[channel].period = period;
    }

    fn vibrato(&mut self, channel: usize, command: bool) {
        let voice = &mut self.voices[channel];
        if command {merge(&mut voice.vibrato_cmd, voice.arg)}
        let depth = wave(voice.wave_control, voice.vibrato_pos, voice.vibrato_pos) as u16 * (voice.vibrato_cmd & 0xf) as u16 >> 7;
        self.paula.channels[channel].period = if negative(voice.vibrato_pos) {voice.period.wrapping_sub(depth)}
            else {voice.period.wrapping_add(depth)};
        voice.vibrato_pos = voice.vibrato_pos.wrapping_add(voice.vibrato_cmd >> 2 & 0x3c);
    }

    fn tremolo(&mut self, channel: usize) {
        let voice = &mut self.voices[channel];
        merge(&mut voice.tremolo_cmd, voice.arg);
        // the ramp looks at the vibrato's position, as the original does
        let depth = wave(voice.wave_control >> 4, voice.tremolo_pos, voice.vibrato_pos) as i16 as i32
            * (voice.tremolo_cmd & 0xf) as i32 >> 6;
        let volume = voice.volume as i32 + if negative(voice.tremolo_pos) {-depth} else {depth};
        voice.tremolo_pos = voice.tremolo_pos.wrapping_add(voice.tremolo_cmd >> 2 & 0x3c);
        self.set_volume(channel, volume.clamp(0, 0x40) as u16)
    }

    fn volume_slide(&mut self, channel: usize) {
        let arg = self.voices[channel].arg;
        if arg >> 4 != 0 {self.volume_up(channel, arg >> 4)} else {self.volume_down(channel, arg & 0xf)}
    }

    fn volume_up(&mut self, channel: usize, amount: u8) {
        let voice = &mut self.voices[channel];
        voice.volume = voice.volume.wrapping_add(amount);
        if !negative(voice.volume.wrapping_sub(0x40)) {voice.volume = 0x40}
        let volume = voice.volume as u16;
        self.set_volume(channel, volume)
    }

    fn volume_down(&mut self, channel: usize, amount: u8) {
        let voice = &mut self.voices[channel];
        voice.volume = voice.volume.wrapping_sub(amount);
        if negative(voice.volume) {voice.volume = 0}
        let volume = voice.volume as u16;
        self.set_volume(channel, volume)
    }

    fn set_finetune(&mut self, channel: usize) {self.voices[channel].finetune = self.voices[channel].arg & 0xf}

    fn extended(&mut self, channel: usize, invert: &mut dyn FnMut(u32, u32)) {
        let first = self.counter == 0;
        let row = self.row();
        let voice = &mut self.voices[channel];
        let value = voice.arg & 0xf;
        match voice.arg >> 4 {
            0x0 => self.paula.filter_off = value & 1 != 0,
            0x1 if first => {
                self.low_mask = 0xf;
                self.porta_up(channel);
            }
            0x2 if first => {
                self.low_mask = 0xf;
                self.porta_down(channel);
            }
            0x3 => voice.gliss_funk = voice.gliss_funk & 0xf0 | value,
            0x4 => voice.wave_control = voice.wave_control & 0xf0 | value,
            0x5 => self.set_finetune(channel),
            0x6 if first => {
                if value == 0 {
                    voice.loop_row = row;
                    return
                }
                if voice.loop_count == 0 {
                    voice.loop_count = value;
                } else {
                    voice.loop_count -= 1;
                    if voice.loop_count == 0 {return}
                }
                self.break_row = voice.loop_row;
                self.break_flag = true;
            }
            0x7 => voice.wave_control = voice.wave_control & 0x0f | value << 4,
            0x9 => {
                if value == 0 || first && voice.note & 0xfff != 0 || self.counter % value != 0 {return}
                self.retrigger(channel)
            }
            0xa if first => self.volume_up(channel, value),
            0xb if first => self.volume_down(channel, value),
            0xc if value == self.counter => {
                voice.volume = 0;
                self.set_volume(channel, 0);
            }
            0xd if value == self.counter && voice.note != 0 => self.retrigger(channel),
            0xe if first && self.delaying == 0 => self.delay = value + 1,
            0xf if first => {
                voice.gliss_funk = voice.gliss_funk & 0x0f | value << 4;
                if value != 0 {self.update_funk(channel, invert)}
            }
            _ => {}
        }
    }

    fn retrigger(&mut self, channel: usize) {
        let voice = self.voices[channel];
        self.paula.set_dma(1 << channel);
        self.paula.set_location(channel, voice.start);
        self.paula.channels[channel].length = voice.length;
        self.paula.set_dma(0x8000 | 1 << channel);
        self.set_loop(channel);
        // the long word the original writes here holds the period too
        self.reset_period(channel);
    }

    fn update_funk(&mut self, channel: usize, invert: &mut dyn FnMut(u32, u32)) {
        let voice = &mut self.voices[channel];
        let speed = voice.gliss_funk >> 4;
        if speed == 0 {return}
        voice.funk_offset = voice.funk_offset.wrapping_add(FUNK[speed as usize]);
        if !negative(voice.funk_offset) {return}
        voice.funk_offset = 0;
        voice.wave_start += 1;
        if voice.wave_start >= voice.loop_start + voice.replen as u32 * 2 {voice.wave_start = voice.loop_start}
        invert(voice.wave_start, self.inverts);
        self.inverts += 1;
    }
}

// an argument's halves each replace the kept one unless 0
fn merge(kept: &mut u8, arg: u8) {
    if arg & 0x0f != 0 {*kept = *kept & 0xf0 | arg & 0x0f}
    if arg & 0xf0 != 0 {*kept = *kept & 0x0f | arg & 0xf0}
}

fn wave(control: u8, position: u8, sign: u8) -> u8 {
    let step = position >> 2 & 0x1f;
    match control & 3 {
        0 => VIBRATO[step as usize],
        1 => if negative(sign) {255 - (step << 3)} else {step << 3},
        _ => 255
    }
}
