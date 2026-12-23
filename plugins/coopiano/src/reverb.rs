use crate::layout::FS;
use core::f32::consts::FRAC_1_SQRT_2;

const LINES: [usize; 8] = [1493, 1601, 1747, 1867, 1999, 2131, 2281, 2423];
const DIFFUSION: [usize; 4] = [191, 337, 211, 373];
const TAPS: [usize; 6] = [309, 485, 750, 1014, 1279, 1367]; // 7, 11, 17, 23, 29 and 31 ms
const PREDELAY: usize = 529; // 12 ms
const DECAY: f64 = 1.1; // seconds
const LOWPASS: f64 = 5500.0;
const HIGHPASS: f64 = 150.0;
const NORM: f32 = 0.5 * FRAC_1_SQRT_2; // 1 / sqrt(8)
const TINY: f32 = 1e-30;
pub const TAIL: usize = 104_164; // samples, two decays

// The room: predelay, early reflections and eight delay lines fed back through a Hadamard matrix.
#[repr(C)]
pub struct Reverb {
    lines: [Delay<2423>; 8],
    diffusion: [Delay<373>; 4],
    predelay: [Delay<PREDELAY>; 2],
    early: [Delay<1368>; 2],
    feedback: [f32; 8],
    filtered: [f32; 8],
    previous: [f32; 2],
    high: [f32; 2],
    lowpass: f32,
    highpass: f32
}

#[repr(C)]
struct Delay<const N: usize> {
    samples: [f32; N],
    length: usize,
    head: usize
}

impl<const N: usize> Delay<N> {
    fn reset(&mut self, length: usize) {
        self.samples.fill(0.0);
        self.length = length.min(N);
        self.head = 0;
    }

    fn read(&self) -> f32 {self.samples[self.head]}

    fn tap(&self, lag: usize) -> f32 {
        self.samples[if self.head >= lag {self.head - lag} else {self.head + self.length - lag}]
    }

    fn push(&mut self, value: f32) {
        self.samples[self.head] = if value.abs() < TINY {0.0} else {value};
        self.head += 1;
        if self.head >= self.length {self.head = 0}
    }

    fn process(&mut self, value: f32) -> f32 {
        let delayed = self.read();
        self.push(value);
        delayed
    }

    fn allpass(&mut self, value: f32) -> f32 {
        let output = self.read() - 0.6 * value;
        self.push(value + 0.6 * output);
        output
    }
}

impl Reverb {
    pub fn reset(&mut self) {
        let tau = core::f64::consts::TAU / FS as f64;
        self.lowpass = libm::exp(-tau * LOWPASS) as f32;
        self.highpass = libm::exp(-tau * HIGHPASS) as f32;
        for (index, line) in self.lines.iter_mut().enumerate() {
            line.reset(LINES[index]);
            self.feedback[index] = libm::pow(10.0, -3.0 * LINES[index] as f64 / (FS as f64 * DECAY)) as f32;
        }
        self.diffusion.iter_mut().zip(DIFFUSION).for_each(|(delay, length)| delay.reset(length));
        self.predelay.iter_mut().for_each(|delay| delay.reset(PREDELAY));
        self.early.iter_mut().for_each(|delay| delay.reset(TAPS[5] + 1));
        self.filtered = [0.0; 8];
        self.previous = [0.0; 2];
        self.high = [0.0; 2];
    }

    // the wet signal of one frame
    pub fn process(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let mut input = [0.0; 2];
        for channel in 0..2 {
            let value = frame[channel] - self.previous[channel] + self.highpass * self.high[channel];
            self.previous[channel] = frame[channel];
            self.high[channel] = if value.abs() < TINY {0.0} else {value};
            input[channel] = self.predelay[channel].process(self.high[channel]);
        }
        let [first, second] = &self.early;
        let early = [
            0.55 * first.tap(TAPS[0]) + 0.30 * second.tap(TAPS[2]) - 0.15 * first.tap(TAPS[4]),
            0.55 * second.tap(TAPS[1]) + 0.30 * first.tap(TAPS[3]) - 0.15 * second.tap(TAPS[5])
        ];
        self.early[0].push(input[0]);
        self.early[1].push(input[1]);
        let [a, b, c, d] = &mut self.diffusion;
        let (left, right) = (b.allpass(a.allpass(input[0])), d.allpass(c.allpass(input[1])));
        let delayed: [f32; 8] = core::array::from_fn(|line| self.lines[line].read());
        let mut mixed = [0.0; 8];
        for line in 0..8 {
            let value = (1.0 - self.lowpass) * delayed[line] + self.lowpass * self.filtered[line];
            self.filtered[line] = if value.abs() < TINY {0.0} else {value};
            mixed[line] = self.filtered[line];
        }
        let mut width = 1;
        while width < 8 {
            for start in (0..8).step_by(2 * width) {
                for index in start..start + width {
                    let (a, b) = (mixed[index], mixed[index + width]);
                    mixed[index] = a + b;
                    mixed[index + width] = a - b;
                }
            }
            width *= 2;
        }
        for line in 0..8 {
            let input = if line < 4 {left + right} else {left - right};
            self.lines[line].push(NORM * (input + self.feedback[line] * mixed[line]));
        }
        let [l0, l1, l2, l3, l4, l5, l6, l7] = delayed;
        let late_left = (l0 + l1 - l2 - l3) + (l4 + l5 - l6 - l7);
        let late_right = (l0 - l1 + l2 - l3) + (l4 - l5 + l6 - l7);
        [0.45 * early[0] + 0.70 * NORM * late_left, 0.45 * early[1] + 0.70 * NORM * late_right]
    }
}
