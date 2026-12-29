use crate::curves::{sine_4, tanh_4, Frames, Glide, Line, BLOCK};
use crate::simd::F4;

pub struct Distortion {mix: f32, drive: f32}

impl Distortion {
    pub fn process(&mut self, kind: usize, drive: f32, mix: f32, frames: usize, audio: &mut Frames) {
        // these start from the last value
        let line = |from: f32, to: f32| Line {first: from, step: (to - from) / frames as f32};
        let (mixes, drives) = (line(self.mix, mix), line(self.drive, drive));
        (self.mix, self.drive) = (mix, drive);
        let one = F4::splat(1.0);
        match kind {
            0 => shape(mixes, drives, audio, tanh_4),
            1 => shape(mixes, drives, audio, |value| value.max(F4::splat(-1.0)).min(one)),
            2 => shape(mixes, drives, audio, |value| {
                let turns = F4::splat(0.25) * value + F4::splat(0.75);
                (F4::splat(2.0) - F4::splat(4.0) * (turns - turns.floor())).abs() - one
            }),
            _ => shape(mixes, drives, audio, |value| {
                let turns = F4::splat(-0.25) * value + F4::splat(0.5);
                sine_4(turns - turns.floor())
            })
        }
    }
}

#[inline(always)]
fn shape(mix: Line, drive: Line, audio: &mut Frames, function: impl Fn(F4) -> F4) {
    for (index, audio) in audio.chunks_exact_mut(4).enumerate() {
        let dry = F4::load(audio);
        (dry + mix.four(index * 4) * (function(dry * drive.four(index * 4)) - dry)).store(audio);
    }
}

/// 11 seconds at 48 kHz.
const DELAY: usize = 1 << 19;

pub struct Delay {
    at: usize,
    /// Frames written since it was cleared.
    filled: usize,
    hz: f64,
    period: f64,
    feedback: f32,
    wet: f32,
    dry: f32,
    memory: [f32; DELAY + 4]
}

impl Delay {
    pub fn init(&mut self) {
        self.hz = 1.0;
        self.period = 100.0;
    }

    pub fn clear(&mut self) {self.filled = 0}

    pub fn process(&mut self, hz: f64, feedback: f32, wet: f32, sample_rate: f64, frames: usize, audio: &mut Frames) {
        // a new time is a fifth of a second away by half
        self.hz = hz + (self.hz - hz) * libm::exp2(-(frames as f64) / (0.2 * sample_rate));
        let period = (sample_rate / self.hz).clamp(2.0, DELAY as f64 - BLOCK as f64 - 8.0);
        let mut slope = (period - self.period) / frames as f64;
        if slope.abs() < 1e-9 {
            self.period = period;
            slope = 0.0;
        }
        let wet = wet.clamp(0.0, 1.0);
        let line = |from: &mut f32, to: f32| {
            let step = (to - *from) / frames as f32;
            let line = Line {first: *from + step, step};
            *from = to;
            line
        };
        let dry = line(&mut self.dry, libm::sqrtf(1.0 - wet));
        let wet = line(&mut self.wet, libm::sqrtf(wet));
        let feedback = line(&mut self.feedback, feedback);
        const MASK: usize = DELAY - 1;
        let whole = self.period as usize;
        let from = self.at.wrapping_sub(whole) & MASK;
        let straight = slope == 0.0 && whole > 4 && from >= 1 && from + frames + 4 < DELAY && self.at + frames + 4 < DELAY;
        if straight && (self.filled > whole + 1 || self.filled + frames < whole) {
            let part = F4::splat((self.period - whole as f64) as f32);
            let filled = self.filled > whole + 1;
            for (index, audio) in audio.chunks_exact_mut(4).take(frames.div_ceil(4)).enumerate() {
                let at = from + index * 4;
                let input = F4::load(audio);
                let read = if filled {
                    let (near, far) = (F4::load(&self.memory[at..at + 4]), F4::load(&self.memory[at - 1..at + 3]));
                    near + part * (far - near)
                } else {
                    F4::splat(0.0)
                };
                (input + read * feedback.four(index * 4)).store(&mut self.memory[self.at + index * 4..self.at + index * 4 + 4]);
                (input * dry.four(index * 4) + read * wet.four(index * 4)).store(audio);
            }
        } else {
            for (index, audio) in audio[..frames].iter_mut().enumerate() {
                self.period += slope;
                let whole = self.period as usize;
                let at = self.at + index;
                let past = |frames: usize| if frames <= self.filled + index {self.memory[at.wrapping_sub(frames) & MASK]} else {0.0};
                let (near, far) = (past(whole), past(whole + 1));
                let read = near + (self.period - whole as f64) as f32 * (far - near);
                let value = |line: Line| line.first + line.step * index as f32;
                self.memory[at & MASK] = *audio + read * value(feedback);
                *audio = *audio * value(dry) + read * value(wet);
            }
        }
        self.period = period;
        self.at = (self.at + frames) & MASK;
        self.filled = (self.filled + frames).min(DELAY);
    }
}

/// Takes out what is below hearing.
pub struct Blocker {input: f32, output: f32}

impl Blocker {
    pub fn clear(&mut self) {*self = Self {input: 0.0, output: 0.0}}

    pub fn process(&mut self, sample_rate: f64, audio: &mut [f32]) {
        let kept = (1.0 - 25.0 / sample_rate) as f32;
        let (mut input, mut output) = (self.input, self.output);
        for audio in audio {
            output = *audio - input + kept * output;
            input = *audio;
            *audio = output;
        }
        (self.input, self.output) = (input, output);
    }
}

const COMBS: [f64; 8] = [0.02530612244, 0.02693877551, 0.02895691609, 0.03074829931, 0.03224489795, 0.0338095238, 0.03530612244, 0.03666666666];
const PASSES: [f64; 4] = [0.01260770975, 0.01, 0.0077324263, 0.00510204081];
const SPREAD: f64 = 0.00052154195;
/// More than the longest comb at 192 kHz.
const LINE: usize = 8192;

struct Loop {period: usize, memory: [f32; LINE + 4]}

impl Loop {
    // what left it a period ago
    #[inline(always)]
    fn read(&self, at: usize, frames: usize, target: &mut Frames) {
        let from = at.wrapping_sub(self.period + 1) & (LINE - 1);
        for index in (0..frames).step_by(4) {
            let from = (from + index) & (LINE - 1);
            if from + 4 <= LINE {
                F4::load(&self.memory[from..from + 4]).store(&mut target[index..index + 4]);
            } else {
                for step in 0..4 {target[index + step] = self.memory[(from + step) & (LINE - 1)]}
            }
        }
    }

    // up to three frames too many: the next part of the block writes them again
    #[inline(always)]
    fn write(&mut self, at: usize, value: F4) {
        if at + 4 <= LINE {
            value.store(&mut self.memory[at..at + 4]);
        } else {
            for (step, value) in value.array().into_iter().enumerate() {self.memory[(at + step) & (LINE - 1)] = value}
        }
    }
}

/// Eight combs and four all-passes a side, as in Freeverb.
pub struct Reverb {
    at: usize,
    combs: [[Loop; 8]; 2],
    passes: [[Loop; 4]; 2],
    filtered: [[[f32; 4]; 2]; 2],
    feedback: Glide,
    damping: Glide,
    wet: f32,
    dry: f32,
    used: bool
}

impl Reverb {
    pub fn init(&mut self, sample_rate: f64) {
        for (side, (combs, passes)) in self.combs.iter_mut().zip(&mut self.passes).enumerate() {
            let set = |line: &mut Loop, seconds: f64| line.period = (((seconds + side as f64 * SPREAD) * sample_rate) as usize).min(LINE - BLOCK - 8);
            combs.iter_mut().zip(COMBS).for_each(|(line, seconds)| set(line, seconds));
            passes.iter_mut().zip(PASSES).for_each(|(line, seconds)| set(line, seconds));
        }
    }

    pub fn clear(&mut self) {
        if !core::mem::take(&mut self.used) {return}
        self.combs.iter_mut().flatten().chain(self.passes.iter_mut().flatten()).for_each(|line| line.memory = [0.0; LINE + 4]);
        self.filtered = [[[0.0; 4]; 2]; 2];
    }

    pub fn process(&mut self, feedback: f32, damping: f32, wet: f32, frames: usize, audio: &Frames, sides: &mut [Frames; 2]) {
        self.used = true;
        let feedback = self.feedback.line(feedback.clamp(-1.0, 1.0) as f64, false, frames);
        let damping = self.damping.line(damping.clamp(0.0, 1.0) as f64, false, frames);
        let wet = wet.clamp(0.0, 1.0);
        let line = |from: &mut f32, to: f32| {
            let line = Line {first: *from, step: (to - *from) / frames as f32};
            *from = to;
            line
        };
        let dry = line(&mut self.dry, libm::sqrtf(1.0 - wet));
        let wet = line(&mut self.wet, libm::sqrtf(wet));
        let groups = frames.div_ceil(4);
        for (side, sum) in sides.iter_mut().enumerate() {
            *sum = [0.0; BLOCK + 4];
            for (group, combs) in self.combs[side].chunks_exact_mut(4).enumerate() {
                let mut read = [[0.0; BLOCK + 4]; 4];
                for (comb, read) in combs.iter().zip(&mut read) {comb.read(self.at, frames, read)}
                let mut filtered = F4::load(&self.filtered[side][group]);
                for part in 0..groups {
                    let at = part * 4;
                    let rows: [F4; 4] = core::array::from_fn(|comb| F4::load(&read[comb][at..at + 4]));
                    (F4::load(&sum[at..at + 4]) + rows[0] + rows[1] + rows[2] + rows[3]).store(&mut sum[at..at + 4]);
                    let mut columns = F4::transpose(rows);
                    let input = F4::load(&audio[at..at + 4]) * F4::splat(0.015);
                    let (inputs, feedbacks, dampings) = (input.array(), feedback.four(at).array(), damping.four(at).array());
                    // one frame after the other, four combs at a time
                    for (step, column) in columns.iter_mut().enumerate() {
                        let next = *column + F4::splat(dampings[step]) * (filtered - *column);
                        if at + step < frames {filtered = next}
                        *column = F4::splat(inputs[step]) + next * F4::splat(feedbacks[step]);
                    }
                    let place = (self.at + at) & (LINE - 1);
                    for (comb, row) in combs.iter_mut().zip(F4::transpose(columns)) {comb.write(place, row)}
                }
                filtered.store(&mut self.filtered[side][group]);
            }
            for pass in &mut self.passes[side] {
                let mut read = [0.0; BLOCK + 4];
                pass.read(self.at, frames, &mut read);
                for part in 0..groups {
                    let at = part * 4;
                    let (input, late) = (F4::load(&sum[at..at + 4]), F4::load(&read[at..at + 4]));
                    pass.write((self.at + at) & (LINE - 1), input + late * F4::splat(0.5));
                    (late - input).store(&mut sum[at..at + 4]);
                }
            }
            for (index, (sum, audio)) in sum.chunks_exact_mut(4).zip(audio.chunks_exact(4)).take(groups).enumerate() {
                (F4::load(audio) * dry.four(index * 4) + F4::load(sum) * wet.four(index * 4)).store(sum);
            }
        }
        self.at = (self.at + frames) & (LINE - 1);
    }
}
