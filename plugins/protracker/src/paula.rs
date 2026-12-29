//! The four sound channels of the Amiga's Paula chip: DMA, periods and volumes, one output frame at a time.

/// Colour clocks a second (PAL).
pub const CLOCK: f64 = 3546895.0;
/// A sample is up to 65535 words, each has a slot of its own. Address 0 to `SLOT` holds nothing.
pub const SLOT: usize = 0x20000;
pub const SAMPLES: usize = 31;
pub const SAMPLE_BYTES: usize = SLOT * SAMPLES;

/// The address of the first byte of sample `index`.
pub fn address(index: usize) -> u32 {((index + 1) * SLOT) as u32}

/// The index into the sample data an address refers to.
pub fn index_of(address: u32) -> Option<usize> {(address as usize).checked_sub(SLOT).filter(|&index| index < SAMPLE_BYTES)}

fn byte(samples: &[u8], address: u32) -> i8 {
    index_of(address).and_then(|index| samples.get(index)).map_or(0, |&byte| byte as i8)
}

fn or_all(value: u16) -> u32 {if value == 0 {65536} else {value as u32}}

#[derive(Clone, Copy)]
pub struct Channel {
    pub location: u32,
    pub length: u16,
    pub period: u16,
    pub volume: u16,
    pointer: u32,
    words: u32,
    // clocks until the next sample byte
    wait: i32,
    out: i8,
    low: i8,
    // the low byte of the word comes next
    low_next: bool,
    pub on: bool,
    /// The beat in which the DMA started last.
    pub started: u32,
    gain: f32,
    fade: f32,
    fade_gain: f32
}

impl Channel {
    pub fn level(&self) -> u8 {if self.volume & 0x40 != 0 {64} else {(self.volume & 0x3f) as u8}}

    fn step(&mut self, samples: &[u8]) {
        self.wait += or_all(self.period) as i32;
        if self.low_next {
            self.out = self.low;
            self.low_next = false;
            return
        }
        if self.words == 0 {
            self.pointer = self.location;
            self.words = or_all(self.length);
        }
        self.out = byte(samples, self.pointer);
        self.low = byte(samples, self.pointer + 1);
        self.pointer = self.pointer.wrapping_add(2);
        self.words -= 1;
        self.low_next = true;
    }

    // the sum of the output over `clocks`
    fn sum(&mut self, clocks: i32, samples: &[u8]) -> i32 {
        if !self.on {return self.out as i32 * clocks}
        let mut sum = 0;
        let mut left = clocks;
        loop {
            let wait = self.wait.max(1);
            if wait > left {
                self.wait -= left;
                return sum + self.out as i32 * left
            }
            sum += self.out as i32 * (wait - 1);
            left -= wait - 1;
            self.wait -= wait;
            // the clock of the step already sounds the new byte
            self.step(samples);
            self.wait += 1;
            if left == 0 {return sum}
        }
    }

    /// Moves the DMA on by `clocks` without sound.
    pub fn advance(&mut self, clocks: f64, samples: &[u8]) {
        if !self.on || clocks <= 0.0 {return}
        if clocks < self.wait as f64 {
            self.wait -= clocks as i32;
            return
        }
        let period = or_all(self.period);
        let after = clocks - self.wait as f64;
        let periods = libm::floor(after / period as f64);
        let mut steps = 1 + periods as u64;
        self.wait = (period as f64 - (after - periods * period as f64)) as i32;
        if self.low_next {
            steps -= 1;
            self.low_next = false;
        }
        let words = steps.div_ceil(2);
        self.low_next = steps & 1 == 1;
        if words == 0 {
            self.out = self.low;
            return
        }
        if words <= self.words as u64 {
            self.pointer = self.pointer.wrapping_add(2 * words as u32);
            self.words -= words as u32;
        } else {
            let looped = or_all(self.length);
            let last = ((words - self.words as u64 - 1) % looped as u64) as u32 + 1;
            self.pointer = self.location.wrapping_add(2 * last);
            self.words = looped - last;
        }
        self.low = byte(samples, self.pointer.wrapping_sub(1));
        self.out = if self.low_next {byte(samples, self.pointer.wrapping_sub(2))} else {self.low};
    }
}

#[derive(Clone, Copy)]
pub struct Paula {
    pub channels: [Channel; 4],
    /// The power LED is dark and its filter off.
    pub filter_off: bool,
    pub declick: bool,
    /// The beat being played, kept with every DMA start.
    pub beat: u32
}

impl Paula {
    pub fn start(&mut self) {self.filter_off = true}

    pub fn set_location(&mut self, channel: usize, address: u32) {self.channels[channel].location = address & !1}

    /// DMACON: bit 15 switches the channels in the low bits on, else off.
    pub fn set_dma(&mut self, value: u16) {
        for (index, channel) in self.channels.iter_mut().enumerate() {
            if value & 1 << index == 0 {continue}
            let on = value & 0x8000 != 0;
            if on && !channel.on {
                if self.declick {
                    channel.fade = channel.out as f32 * channel.gain;
                    channel.fade_gain = 1.0;
                    channel.gain = 0.0;
                }
                channel.pointer = channel.location;
                channel.words = or_all(channel.length);
                channel.low_next = false;
                channel.wait = 1;
                channel.started = self.beat;
            }
            channel.on = on;
        }
    }

    pub fn advance(&mut self, clocks: f64, samples: &[u8]) {
        for channel in self.channels.iter_mut() {channel.advance(clocks, samples)}
    }

    /// The mean of each channel over the next `clocks`, 8192 is full scale. `ramp` is how far the volume moves in a frame with
    /// Declick on, 1 the whole way.
    pub fn frame(&mut self, clocks: i32, ramp: f32, samples: &[u8]) -> [f32; 4] {
        let mut values = [0.0; 4];
        for (channel, value) in self.channels.iter_mut().zip(values.iter_mut()) {
            let target = channel.level() as f32;
            let mut fade = 0.0;
            if self.declick {
                let step = 64.0 * ramp;
                channel.gain += (target - channel.gain).clamp(-step, step);
                if channel.fade_gain > 0.0 {
                    channel.fade_gain = (channel.fade_gain - ramp).max(0.0);
                    fade = channel.fade * channel.fade_gain;
                }
            } else {
                channel.gain = target;
                channel.fade_gain = 0.0;
            }
            *value = channel.sum(clocks, samples) as f32 * channel.gain / clocks as f32 + fade;
        }
        values
    }
}
