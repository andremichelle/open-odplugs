//! Plays the song locked to the project's beats: four rows are a beat, the ticks of a beat spread evenly over it.
//!
//! A scan runs the song ahead without sound, a few beats a block, and keeps the machine every fourth beat. A jump of the
//! transport starts at the one before it and is there after a few beats, wherever it goes.
use crate::output::Output;
use crate::paula::{index_of, CLOCK};
use crate::routine::{Machine, Song};

const TICKS_MAX: u32 = 1024;
const BEATS: usize = 8192;
const SPACING: usize = 4;
const SNAPSHOTS: usize = BEATS / SPACING;
const INVERTS: usize = 1 << 16;
const SCAN_BEATS: usize = 2;
// the blocks a tempo has to stay before the scan runs again with it
const TEMPO_BLOCKS: u32 = 400;
const TOLERANCE: f64 = 1.0e-3;

struct Scan {
    machine: Machine,
    /// The beats done, `machine` stands before the next.
    beats: usize,
    /// The tempo the channels of the snapshots moved on with.
    tempo: f32,
    snapshots: [Machine; SNAPSHOTS],
    inverted: [u32; INVERTS]
}

pub struct Player {
    pub machine: Machine,
    scan: Scan,
    playing: bool,
    beat: u32,
    // ticks of the beat fired and in all
    tick: u32,
    ticks: u32,
    expected: f64,
    tempo_blocks: u32,
    // the sample bytes inverted now, in their order
    inverted: [u32; INVERTS],
    inverted_count: usize
}

fn clocks_per_beat(tempo: f32) -> f64 {CLOCK * 60.0 / tempo as f64}

// the ticks of the beat that starts now, tried on a copy
fn measure(machine: &Machine, song: Song) -> u32 {
    let mut machine = *machine;
    let mut beat = 0.0;
    let mut ticks = 0;
    while beat < 1.0 - 1.0e-9 && ticks < TICKS_MAX {
        machine.tick(&song, &mut |_, _| {});
        beat += 0.25 / machine.ticks_per_row() as f64;
        ticks += 1;
    }
    ticks
}

// Runs `machine` from the start of `beat` until every tick before `target` fired, its channels moving on by `clocks` a
// beat. Returns the beat it stands in, the ticks fired in it and those it has.
fn run(machine: &mut Machine, song: Song, samples: &[u8], mut beat: u32, target: f64, clocks: f64,
       invert: &mut dyn FnMut(u32, u32)) -> (u32, u32, u32) {
    loop {
        let ticks = measure(machine, song);
        let within = target - beat as f64;
        let count = if within <= 0.0 {0} else {(libm::ceil(within * ticks as f64) as u32).min(ticks)};
        machine.paula.beat = beat;
        for tick in 0..count {
            machine.tick(&song, invert);
            let from = tick as f64 / ticks as f64;
            let to = (tick + 1) as f64 / ticks as f64;
            machine.paula.advance(clocks * (to.min(within) - from), samples);
        }
        if count < ticks {return (beat, count, ticks)}
        beat += 1;
    }
}

impl Player {
    /// The song changed: the scan starts anew, what plays goes on.
    pub fn rescan(&mut self) {
        self.scan.beats = 0;
        self.scan.machine.start();
    }

    /// Stops until the next block of a playing transport, which finds its place anew.
    pub fn stop(&mut self) {self.playing = false}

    /// Takes the inversions back, before the sample data changes.
    pub fn restore(&mut self, samples: &mut [u8]) {
        for &address in self.inverted[..self.inverted_count].iter() {flip(samples, address)}
        self.inverted_count = 0;
        self.machine.inverts = 0;
        self.playing = false;
    }

    /// A few beats of the scan, once a block.
    pub fn prepare(&mut self, song: Song, samples: &[u8], tempo: f32) {
        self.tempo_blocks = if tempo == self.scan.tempo {0} else {self.tempo_blocks + 1};
        if self.tempo_blocks > TEMPO_BLOCKS {
            self.scan.tempo = tempo;
            self.rescan();
        }
        self.scan(song, samples, (self.scan.beats + SCAN_BEATS).min(BEATS));
    }

    fn scan(&mut self, song: Song, samples: &[u8], until: usize) {
        let Scan {machine, beats, tempo, snapshots, inverted} = &mut self.scan;
        while *beats < until {
            if *beats % SPACING == 0 {snapshots[*beats / SPACING] = *machine}
            let beat = *beats as u32;
            run(machine, song, samples, beat, (beat + 1) as f64, clocks_per_beat(*tempo), &mut |address, index| {
                if let Some(entry) = inverted.get_mut(index as usize) {*entry = address}
            });
            *beats += 1;
        }
    }

    // the machine as it is at `beats`
    fn seek(&mut self, song: Song, samples: &mut [u8], beats: f64, tempo: f32) {
        let target = (beats - 1.0e-9).max(0.0);
        if self.scan.beats == 0 {self.scan.tempo = tempo}
        self.scan(song, samples, (target as usize + 1).min(BEATS));
        let nearest = |beat: usize| (beat / SPACING).min(SNAPSHOTS - 1);
        let mut from = nearest(target as usize);
        let mut machine = self.scan.snapshots[from];
        if tempo != self.scan.tempo {
            // the channels' places depend on the tempo: again from the start of the oldest sound
            run(&mut machine, song, samples, (from * SPACING) as u32, target, 0.0, &mut |_, _| {});
            from = machine.paula.channels.iter().filter(|channel| channel.on)
                .map(|channel| nearest(channel.started as usize)).min().unwrap_or(from).min(from);
            machine = self.scan.snapshots[from];
        }
        self.restore(samples);
        self.inverted_count = (machine.inverts as usize).min(INVERTS);
        self.inverted[..self.inverted_count].copy_from_slice(&self.scan.inverted[..self.inverted_count]);
        for &address in self.inverted[..self.inverted_count].iter() {flip(samples, address)}
        let (inverted, inverted_count) = (&mut self.inverted, &mut self.inverted_count);
        let mut addresses = |address: u32, _: u32| {
            if let Some(entry) = inverted.get_mut(*inverted_count) {
                *entry = address;
                *inverted_count += 1;
            }
        };
        let before = machine.inverts as usize;
        (self.beat, self.tick, self.ticks) = run(&mut machine, song, samples, (from * SPACING) as u32, target,
            clocks_per_beat(tempo), &mut addresses);
        for &address in self.inverted[before.min(self.inverted_count)..self.inverted_count].iter() {flip(samples, address)}
        self.machine = machine;
        self.playing = true;
    }

    fn fire(&mut self, song: Song, samples: &mut [u8]) {
        let (inverted, inverted_count) = (&mut self.inverted, &mut self.inverted_count);
        self.machine.paula.beat = self.beat;
        self.machine.tick(&song, &mut |address, _| {
            if let Some(entry) = inverted.get_mut(*inverted_count) {
                *entry = address;
                *inverted_count += 1;
                flip(samples, address);
            }
        });
        self.tick += 1;
        if self.tick >= self.ticks {
            self.beat += 1;
            self.tick = 0;
            self.ticks = measure(&self.machine, song);
        }
    }

    /// Plays into `left` and `right`. The first frame is at `beats`, `frame_of` tells the frame a beat is at.
    #[allow(clippy::too_many_arguments)]
    pub fn play(&mut self, song: Song, samples: &mut [u8], output: &mut Output, declick: bool, beats: f64, tempo: f32,
                sample_rate: f32, frame_of: impl Fn(f64) -> f64, left: &mut [f32], right: &mut [f32]) {
        if !self.playing || (beats - self.expected).abs() > TOLERANCE {self.seek(song, samples, beats, tempo)}
        self.machine.paula.declick = declick;
        let ramp = 1000.0 / sample_rate;
        let frames = left.len();
        let mut frame = 0;
        while frame < frames {
            let next = self.beat as f64 + self.tick as f64 / self.ticks as f64;
            let at = frame_of(next) - 1.0e-6;
            if at <= frame as f64 {
                self.fire(song, samples);
                continue
            }
            let until = if at >= frames as f64 {frames} else {libm::ceil(at) as usize};
            let led = !self.machine.paula.filter_off;
            for index in frame..until {
                let channels = self.machine.paula.frame(output.clocks(), ramp, samples);
                let [to_left, to_right] = output.frame(channels, led);
                left[index] += to_left;
                right[index] += to_right;
            }
            frame = until;
        }
        self.expected = beats + tempo as f64 * frames as f64 / (60.0 * sample_rate as f64);
    }
}

fn flip(samples: &mut [u8], address: u32) {
    if let Some(byte) = index_of(address).and_then(|index| samples.get_mut(index)) {*byte = !*byte}
}
