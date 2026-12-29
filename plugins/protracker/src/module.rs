//! The module as the project stores it: the header, each pattern and each sample as a base64 text of its own, so an edit
//! changes only what it touches. Without a header the built-in example plays.
use crate::paula::{SAMPLES, SAMPLE_BYTES, SLOT};
use crate::routine::{Song, HEADER, PATTERN};

pub const PATTERNS: usize = 128;
const SONG_BYTES: usize = HEADER + PATTERNS * PATTERN;
static EXAMPLE: &[u8] = include_bytes!("../assets/jam_-_heatwave_cruise.mod");

pub struct Module {
    song: [u8; SONG_BYTES],
    pub samples: [u8; SAMPLE_BYTES],
    // the project has a module of its own
    own: bool,
    // `song` and `samples` hold the example
    example: bool
}

fn word(bytes: &[u8], at: usize) -> usize {(bytes[at] as usize) << 8 | bytes[at + 1] as usize}

fn put_word(bytes: &mut [u8], at: usize, value: usize) {
    bytes[at] = (value >> 8) as u8;
    bytes[at + 1] = value as u8;
}

// As ProTracker's loader does: an empty loop is one word, a loop ends with its sample.
fn sanitize(header: &mut [u8]) {
    for sample in 0..SAMPLES {
        let at = 20 + 30 * sample;
        let length = word(header, at + 22);
        let (mut start, mut repeat) = (word(header, at + 26), word(header, at + 28));
        if length != 0 && start >= length {(start, repeat) = (0, 1)}
        if length != 0 && start + repeat > length {repeat = length - start}
        put_word(header, at + 26, start);
        put_word(header, at + 28, repeat.max(1));
    }
}

fn digit(letter: u8) -> Option<u32> {
    Some(match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None
    } as u32)
}

/// Fills `target` with the bytes of a base64 text, and with zeros behind them.
fn decode(text: &str, target: &mut [u8]) {
    let mut count = 0;
    let (mut bits, mut held) = (0u32, 0);
    for value in text.bytes().map_while(digit) {
        bits = bits << 6 | value;
        held += 6;
        if held >= 8 {
            held -= 8;
            if count == target.len() {break}
            target[count] = (bits >> held) as u8;
            count += 1;
        }
    }
    target[count..].fill(0)
}

impl Module {
    pub fn song(&self) -> Song<'_> {Song(&self.song)}

    pub fn parts(&mut self) -> (Song<'_>, &mut [u8]) {(Song(&self.song), &mut self.samples)}

    pub fn is_example(&self) -> bool {self.example}

    // the project's own texts start from nothing, not from the example
    fn leave_example(&mut self) {
        if self.example {
            self.song.fill(0);
            self.samples.fill(0);
            self.example = false;
        }
    }

    pub fn set_header(&mut self, text: &str) {
        self.own = !text.is_empty();
        if !self.own {return}
        self.leave_example();
        decode(text, &mut self.song[..HEADER]);
        sanitize(&mut self.song[..HEADER]);
    }

    pub fn set_pattern(&mut self, index: usize, text: &str) {
        if self.example && text.is_empty() {return}
        self.leave_example();
        let at = HEADER + index * PATTERN;
        decode(text, &mut self.song[at..at + PATTERN]);
    }

    pub fn set_sample(&mut self, index: usize, text: &str) {
        if self.example && text.is_empty() {return}
        self.leave_example();
        let slot = &mut self.samples[index * SLOT..(index + 1) * SLOT];
        decode(text, slot);
        // the playroutine clears the first two words of every sample
        slot[..4].fill(0);
    }

    /// Before a block: a project without a module gets the example. True when it was just put in.
    pub fn settle(&mut self) -> bool {
        if self.own || self.example {return false}
        self.example = true;
        self.song.fill(0);
        self.samples.fill(0);
        let count = EXAMPLE[952..952 + 128].iter().copied().max().unwrap_or(0) as usize + 1;
        let mut at = HEADER + count * PATTERN;
        self.song[..at].copy_from_slice(&EXAMPLE[..at]);
        for sample in 0..SAMPLES {
            let length = (word(EXAMPLE, 20 + 30 * sample + 22) * 2).min(EXAMPLE.len() - at);
            let slot = &mut self.samples[sample * SLOT..(sample + 1) * SLOT];
            slot[..length].copy_from_slice(&EXAMPLE[at..at + length]);
            slot[..4].fill(0);
            at += length;
        }
        sanitize(&mut self.song[..HEADER]);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64() {
        let mut target = [9; 6];
        decode("AP+qVQ==", &mut target);
        assert_eq!(target, [0, 255, 170, 85, 0, 0]);
        decode("/////////////w==", &mut target);
        assert_eq!(target, [255; 6]);
    }

    #[test]
    fn loops_end_with_their_sample() {
        let mut header = [0u8; HEADER];
        put_word(&mut header, 42, 100);
        put_word(&mut header, 46, 90);
        put_word(&mut header, 48, 50);
        sanitize(&mut header);
        assert_eq!((word(&header, 46), word(&header, 48)), (90, 10));
        assert_eq!(word(&header, 78), 1);
    }
}
