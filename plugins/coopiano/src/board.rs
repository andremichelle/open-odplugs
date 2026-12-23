use crate::fft::{accumulate, forward, inverse};
use crate::layout::*;
use crate::CHUNK;

// input exactly zero for this long leaves every state zero
const SETTLED: usize = (REGION_PARTS + 2) * BLOCK + (FAR_PARTS + 4) * FAR_BLOCK;
const FAR_TASKS: usize = FAR_PARTS + 2;

// The soundboard: per region of the bridge a direct FIR for the first 256 taps and partitions of 256 for the rest
// of its head, then the shared tail in partitions of 2048, its work spread over the next 2048 samples.
#[repr(C)]
pub struct Board {
    history: [[f32; 2 * BLOCK]; REGIONS], // the last 256 samples and the coming ones
    position: usize,
    head: usize,
    done: usize, // partitions added up for the coming block
    spectra: [[[[f32; BINS]; 2]; REGION_PARTS]; REGIONS],
    sum: [[[f32; BINS]; 2]; 2],
    tail: [[f32; BLOCK]; 2],
    scratch: [[f32; 2 * BLOCK]; 2],
    far: Far,
    zeros: usize
}

#[repr(C)]
struct Far {
    input: [[f32; FAR_BLOCK]; 3], // previous, pending, current
    order: [usize; 3],
    position: usize,
    head: usize,
    done: usize,
    spectra: [[[f32; FAR_BINS]; 2]; FAR_PARTS],
    sum: [[[f32; FAR_BINS]; 2]; 2],
    output: [[[f32; FAR_BLOCK]; 2]; 2],
    playing: usize,
    frame: [[f32; 2 * FAR_BLOCK]; 2]
}

impl Board {
    pub fn reset(&mut self) {
        self.history.as_flattened_mut().fill(0.0);
        self.position = 0;
        self.head = 0;
        self.done = 1;
        self.spectra.as_flattened_mut().as_flattened_mut().as_flattened_mut().fill(0.0);
        self.sum.as_flattened_mut().as_flattened_mut().fill(0.0);
        self.tail.as_flattened_mut().fill(0.0);
        self.far.reset();
        self.zeros = SETTLED;
    }

    pub fn asleep(&self) -> bool {self.zeros >= SETTLED}

    // `total` is the sum of the regions' forces
    pub fn process(&mut self, model: &Model, regions: &[[f32; CHUNK]; REGIONS], total: &[f32], output: &mut [[f32; CHUNK]; 2]) {
        let count = total.len();
        let silent = total.iter().all(|value| *value == 0.0) && regions.iter().all(|region| region[..count].iter().all(|value| *value == 0.0));
        self.zeros = if silent {(self.zeros + count).min(SETTLED)} else {0};
        let mut start = 0;
        while start < count {
            let length = (count - start).min(BLOCK - self.position);
            self.near(model, regions, start, length, output);
            start += length;
        }
        self.far.process(model, total, output);
    }

    fn near(&mut self, model: &Model, regions: &[[f32; CHUNK]; REGIONS], start: usize, length: usize, output: &mut [[f32; CHUNK]; 2]) {
        for channel in 0..2 {
            output[channel][start..start + length].copy_from_slice(&self.tail[channel][self.position..self.position + length]);
        }
        for ((region, history), heads) in regions.iter().zip(&mut self.history).zip(&model.heads) {
            history[BLOCK + self.position..BLOCK + self.position + length].copy_from_slice(&region[start..start + length]);
            for index in 0..length {
                let end = BLOCK + self.position + index + 1;
                let (left, right) = dot(&history[end - BLOCK..end], &heads[0], &heads[1]);
                output[0][start + index] += left;
                output[1][start + index] += right;
            }
        }
        self.position += length;
        if self.position == BLOCK {self.block(model)} else {
            self.advance(model, 1 + (REGION_PARTS - 1) * self.position / BLOCK);
        }
    }

    // the older partitions only need past input, so their work is spread over the block
    fn advance(&mut self, model: &Model, target: usize) {
        while self.done < target {
            self.add_partition(model, self.done);
            self.done += 1;
        }
    }

    fn add_partition(&mut self, model: &Model, part: usize) {
        let slot = (self.head + REGION_PARTS - part) % REGION_PARTS;
        let [[left_re, left_im], [right_re, right_im]] = &mut self.sum;
        for (spectra, responses) in self.spectra.iter().zip(&model.near) {
            let [re, im] = &spectra[slot];
            let response = &responses[part];
            accumulate([re, im], [&response.left_re, &response.left_im], [left_re, left_im]);
            accumulate([re, im], [&response.right_re, &response.right_im], [right_re, right_im]);
        }
    }

    fn block(&mut self, model: &Model) {
        for pair in 0..REGIONS / 2 {
            let [re, im] = &mut self.scratch;
            re.copy_from_slice(&self.history[2 * pair]);
            im.copy_from_slice(&self.history[2 * pair + 1]);
            forward(model, re, im);
            for bin in 0..=BLOCK {
                let mirror = (2 * BLOCK - bin) % (2 * BLOCK);
                let first = &mut self.spectra[2 * pair][self.head];
                first[0][bin] = 0.5 * (re[bin] + re[mirror]);
                first[1][bin] = 0.5 * (im[bin] - im[mirror]);
                let second = &mut self.spectra[2 * pair + 1][self.head];
                second[0][bin] = 0.5 * (im[bin] + im[mirror]);
                second[1][bin] = 0.5 * (re[mirror] - re[bin]);
            }
        }
        self.history.iter_mut().for_each(|history| history.copy_within(BLOCK.., 0));
        self.advance(model, REGION_PARTS);
        self.add_partition(model, 0);
        let [[left_re, left_im], [right_re, right_im]] = &self.sum;
        let [re, im] = &mut self.scratch;
        inverse(model, [left_re, left_im], [right_re, right_im], re, im);
        self.tail[0].copy_from_slice(&re[BLOCK..]);
        self.tail[1].copy_from_slice(&im[BLOCK..]);
        self.sum.as_flattened_mut().as_flattened_mut().fill(0.0);
        self.head = (self.head + 1) % REGION_PARTS;
        self.position = 0;
        self.done = 1;
    }
}

impl Far {
    fn reset(&mut self) {
        self.input.as_flattened_mut().fill(0.0);
        self.order = [0, 1, 2];
        self.position = 0;
        self.head = 0;
        self.done = FAR_TASKS;
        self.spectra.as_flattened_mut().as_flattened_mut().fill(0.0);
        self.sum.as_flattened_mut().as_flattened_mut().fill(0.0);
        self.output.as_flattened_mut().as_flattened_mut().fill(0.0);
        self.playing = 0;
    }

    fn process(&mut self, model: &Model, total: &[f32], output: &mut [[f32; CHUNK]; 2]) {
        let mut start = 0;
        while start < total.len() {
            let length = (total.len() - start).min(FAR_BLOCK - self.position);
            let range = self.position..self.position + length;
            self.input[self.order[2]][range.clone()].copy_from_slice(&total[start..start + length]);
            for channel in 0..2 {
                output[channel][start..start + length].iter_mut().zip(&self.output[self.playing][channel][range.clone()])
                    .for_each(|(target, value)| *target += value);
            }
            self.position += length;
            start += length;
            let target = FAR_TASKS * self.position / FAR_BLOCK;
            while self.done < target {
                self.task(model, self.done);
                self.done += 1;
            }
            if self.position == FAR_BLOCK {
                self.playing = 1 - self.playing;
                self.head = (self.head + 1) % FAR_PARTS;
                self.order.rotate_left(1);
                self.position = 0;
                self.done = 0;
            }
        }
    }

    fn task(&mut self, model: &Model, task: usize) {
        let [re, im] = &mut self.frame;
        if task == 0 {
            re[..FAR_BLOCK].copy_from_slice(&self.input[self.order[0]]);
            re[FAR_BLOCK..].copy_from_slice(&self.input[self.order[1]]);
            im.fill(0.0);
            forward(model, re, im);
            self.spectra[self.head][0][..=FAR_BLOCK].copy_from_slice(&re[..=FAR_BLOCK]);
            self.spectra[self.head][1][..=FAR_BLOCK].copy_from_slice(&im[..=FAR_BLOCK]);
        } else if task <= FAR_PARTS {
            let part = task - 1;
            let [input_re, input_im] = &self.spectra[(self.head + FAR_PARTS - part) % FAR_PARTS];
            let response = &model.far[part];
            let [[left_re, left_im], [right_re, right_im]] = &mut self.sum;
            accumulate([input_re, input_im], [&response.left_re, &response.left_im], [left_re, left_im]);
            accumulate([input_re, input_im], [&response.right_re, &response.right_im], [right_re, right_im]);
        } else {
            let [[left_re, left_im], [right_re, right_im]] = &self.sum;
            inverse(model, [left_re, left_im], [right_re, right_im], re, im);
            let [left, right] = &mut self.output[1 - self.playing];
            left.copy_from_slice(&re[FAR_BLOCK..]);
            right.copy_from_slice(&im[FAR_BLOCK..]);
            self.sum.as_flattened_mut().as_flattened_mut().fill(0.0);
        }
    }
}

pub fn dot(input: &[f32], left: &[f32], right: &[f32]) -> (f32, f32) {
    let (mut sums_left, mut sums_right) = ([0.0f32; 8], [0.0f32; 8]);
    for ((input, left), right) in input.chunks_exact(8).zip(left.chunks_exact(8)).zip(right.chunks_exact(8)) {
        for lane in 0..8 {
            sums_left[lane] += input[lane] * left[lane];
            sums_right[lane] += input[lane] * right[lane];
        }
    }
    (sums_left.iter().sum(), sums_right.iter().sum())
}
