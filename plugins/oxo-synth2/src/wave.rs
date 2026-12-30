//! One cycle of the saw and the triangle for every note, with every harmonic below half the sample rate. A pulse is the
//! difference of two saws. A note is computed when it is needed first, the others one per block, so nothing waits for them.
use core::f64::consts::{PI, TAU};

pub const NOTES: usize = 128;
/// The detuned copies of oscillator 1 read tables of 2048 points without interpolation, as Synth1 does.
pub const COPY_BITS: u32 = 11;
pub const COPY_POINTS: usize = 1 << COPY_BITS;
const SHAPES: usize = 2;
/// One point before the cycle, three after it: the interpolation reads four, a phase of 1 is allowed.
const GUARD: usize = 4;

fn harmonics(note: usize, sample_rate: f64) -> usize {
    let hz = 440.0 * libm::exp2((note as f64 - 69.0) / 12.0);
    (libm::ceil(sample_rate / 2.0 / hz) as usize - 1).max(1)
}

fn points(note: usize, sample_rate: f64) -> usize {(4 * harmonics(note, sample_rate)).next_power_of_two().max(1024)}

/// A cycle, read with a cubic through four points.
#[derive(Clone, Copy)]
pub struct Wave {
    data: *const f32,
    size: f64
}

impl Wave {
    /// `phase` in 0..=1
    #[inline(always)]
    pub fn read(self, phase: f64) -> f64 {
        debug_assert!((0.0..=1.0).contains(&phase), "{phase}");
        let position = phase * self.size;
        // SAFETY: a table has `GUARD` points more than its size
        let (index, [before, x0, x1, x2]) = unsafe {
            let index = position.to_int_unchecked::<u32>();
            (index, *(self.data.add(index as usize) as *const [f32; 4]))
        };
        let t = (position - index as f64) as f32;
        let c1 = 0.5 * (x1 - before);
        let c2 = before - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - before) + 1.5 * (x0 - x1);
        (((c3 * t + c2) * t + c1) * t + x0) as f64
    }
}

#[derive(Clone, Copy)]
pub enum Copies {Sine, Saw, Triangle}

/// The tables stand behind the state (`State::tail` in lib.rs): their size follows the sample rate.
pub struct Waves {
    sample_rate: f64,
    scratch: *mut f64,
    cycles: *mut f32,
    copies: *mut f32,
    offsets: [u32; NOTES],
    sizes: [u32; NOTES],
    built: [bool; NOTES],
    next: usize,
    sine: [f32; COPY_POINTS]
}

impl Waves {
    /// In bytes.
    pub fn memory(sample_rate: f64) -> usize {
        let cycles: usize = (0..NOTES).map(|note| SHAPES * (points(note, sample_rate) + GUARD)).sum();
        2 * points(0, sample_rate) * size_of::<f64>() + (cycles + SHAPES * NOTES * COPY_POINTS) * size_of::<f32>()
    }

    /// # Safety
    /// `memory` points to `Waves::memory(sample_rate)` bytes, aligned to 8, that stay where they are.
    pub unsafe fn init(&mut self, sample_rate: f64, memory: *mut u8) {
        self.sample_rate = sample_rate;
        self.scratch = memory as *mut f64;
        self.copies = self.scratch.add(2 * points(0, sample_rate)) as *mut f32;
        self.cycles = self.copies.add(SHAPES * NOTES * COPY_POINTS);
        let mut offset = 0;
        for note in 0..NOTES {
            let size = points(note, sample_rate);
            self.offsets[note] = offset as u32;
            self.sizes[note] = size as u32;
            offset += SHAPES * (size + GUARD);
        }
        self.built = [false; NOTES];
        self.next = 0;
        for (index, value) in self.sine.iter_mut().enumerate() {
            *value = libm::sin(TAU * index as f64 / COPY_POINTS as f64) as f32;
        }
    }

    pub fn saw(&self, note: usize) -> Wave {self.cycle(note, 0)}
    pub fn triangle(&self, note: usize) -> Wave {self.cycle(note, 1)}

    fn cycle(&self, note: usize, shape: usize) -> Wave {
        debug_assert!(self.built[note]);
        let size = self.sizes[note] as usize;
        // SAFETY: laid out in `init`
        Wave {data: unsafe { self.cycles.add(self.offsets[note] as usize + shape * (size + GUARD)) }, size: size as f64}
    }

    pub fn copies(&self, wave: Copies, note: usize) -> &[f32; COPY_POINTS] {
        let shape = match wave {
            Copies::Sine => return &self.sine,
            Copies::Saw => 0,
            Copies::Triangle => 1
        };
        debug_assert!(self.built[note]);
        // SAFETY: laid out in `init`
        unsafe { &*(self.copies.add((note * SHAPES + shape) * COPY_POINTS) as *const [f32; COPY_POINTS]) }
    }

    #[inline]
    pub fn ensure(&mut self, note: usize) {if !self.built[note] {self.build(note)}}

    /// One more note, from the middle of the keyboard outwards.
    pub fn build_ahead(&mut self) {
        while self.next < NOTES {
            let step = self.next / 2;
            let note = if self.next % 2 == 0 {63 - step} else {64 + step};
            self.next += 1;
            if !self.built[note] {return self.build(note)}
        }
    }

    #[cold]
    #[inline(never)]
    fn build(&mut self, note: usize) {
        self.built[note] = true;
        let size = self.sizes[note] as usize;
        let count = harmonics(note, self.sample_rate);
        // SAFETY: laid out in `init`, the areas do not overlap
        let (scratch, cycles, copies) = unsafe {(
            core::slice::from_raw_parts_mut(self.scratch as *mut [f64; 2], size.max(COPY_POINTS)),
            core::slice::from_raw_parts_mut(self.cycles.add(self.offsets[note] as usize), SHAPES * (size + GUARD)),
            core::slice::from_raw_parts_mut(self.copies.add(note * SHAPES * COPY_POINTS), SHAPES * COPY_POINTS)
        )};
        cycle(&mut scratch[..COPY_POINTS], count);
        for (index, &[saw, triangle]) in scratch[..COPY_POINTS].iter().enumerate() {
            copies[index] = saw as f32;
            copies[COPY_POINTS + index] = triangle as f32;
        }
        // a smaller cycle is every other point of the one that is there
        if size > COPY_POINTS {cycle(&mut scratch[..size], count)}
        let stride = (COPY_POINTS / size).max(1);
        for (shape, table) in cycles.chunks_exact_mut(size + GUARD).enumerate() {
            for (index, value) in table.iter_mut().enumerate() {
                *value = scratch[(index + size - 1) % size * stride][shape] as f32;
            }
        }
    }
}

/// The saw in the real part, the triangle in the imaginary one: one inverse transform for both.
fn cycle(data: &mut [[f64; 2]], harmonics: usize) {
    let size = data.len();
    data.fill([0.0; 2]);
    for harmonic in 1..=harmonics.min(size / 2 - 1) {
        let saw = 1.0 / (PI * harmonic as f64);
        let triangle = match harmonic % 4 {
            1 => 4.0,
            3 => -4.0,
            _ => 0.0
        } / (PI * PI * (harmonic * harmonic) as f64);
        data[harmonic] = [triangle, -saw];
        data[size - harmonic] = [-triangle, saw];
    }
    let shift = usize::BITS - size.trailing_zeros();
    for index in 0..size {
        let other = index.reverse_bits() >> shift;
        if index < other {data.swap(index, other)}
    }
    let mut length = 2;
    while length <= size {
        let (sin, cos) = libm::sincos(TAU / length as f64);
        for part in data.chunks_exact_mut(length) {
            let (low, high) = part.split_at_mut(length / 2);
            let mut turn = [1.0, 0.0];
            for (a, b) in low.iter_mut().zip(high) {
                let v = [b[0] * turn[0] - b[1] * turn[1], b[0] * turn[1] + b[1] * turn[0]];
                *b = [a[0] - v[0], a[1] - v[1]];
                *a = [a[0] + v[0], a[1] + v[1]];
                turn = [turn[0] * cos - turn[1] * sin, turn[0] * sin + turn[1] * cos];
            }
        }
        length *= 2;
    }
}
