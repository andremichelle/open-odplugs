use crate::layout::*;
use crate::random::Random;
use crate::CHUNK;

const DAMPER_TRANSITION: i32 = 1_764; // 40 ms
const CULL_INTERVAL: usize = 8_192;
const SILENCE_RATIO: f32 = 3.162_277_7e-5; // -90 dB below the note's peak
const ONSET: usize = 88; // 2 ms, the phantoms fade in
const PARENT_LIMIT: f32 = 0.65;
const LEVEL_WINDOW: usize = 2_048;
const CHOKE: usize = 220; // 5 ms
const LANES: usize = 8;
const GROUPS: usize = VOICE_MODES / LANES;

type Group = [f32; LANES];

#[repr(C)]
#[derive(Clone, Copy)]
struct Modes {
    re: Group, // the state, scaled to its force on the bridge
    im: Group,
    open_re: Group, // the step minus one
    open_im: Group,
    step_re: Group, // the same with the damper where it is
    step_im: Group,
    damping: Group
}

#[repr(C)]
pub struct Voice {
    pub occupied: bool,
    pub held: bool,
    pub id: u32,
    pub key: usize,
    pub level: f32, // mean square of the last full window, negative before
    energy: f32,
    energy_count: usize,
    age: usize,
    contact: usize,
    attack: usize,
    strike: usize,
    gains: [f32; STRINGS],
    noise: usize,
    thump: f32,
    treble: f32,
    knock: f32,
    scrape: f32,
    felt: f32,
    felt_position: usize,
    damper: i32,
    damper_target: i32,
    silence: f32,
    until_cull: usize,
    choke: usize, // samples left, 0 when not choked
    transverse: usize,
    count: usize,
    modes: [Modes; GROUPS]
}

fn load_scale(words: &[i16]) -> f32 {
    f32::from_bits(words[0] as u16 as u32 | (words[1] as u16 as u32) << 16)
}

fn root(value: f32) -> f32 {libm::sqrtf(value)}

struct Parents {
    re: [f32; PARENTS],
    im: [f32; PARENTS],
    root: [f32; PARENTS]
}

impl Voice {
    // `strikes` are the solved strikes, this note's at `strike`
    pub fn start(&mut self, model: &Model, strikes: &[i16], strike: usize, id: u32, seed: u64, noise: usize) {
        let [key, velocity, samples, _] = [strikes[strike], strikes[strike + 1], strikes[strike + 2], strikes[strike + 3]];
        self.key = (key as usize).clamp(FIRST_KEY, FIRST_KEY + KEYS - 1) - FIRST_KEY;
        self.id = id;
        self.occupied = true;
        self.held = true;
        self.level = -1.0;
        self.energy = 0.0;
        self.energy_count = 0;
        self.age = 0;
        self.contact = samples as usize;
        self.strike = strike + STRIKE_HEADER;
        self.noise = noise % NOISES;
        self.felt_position = FELT;
        self.damper = 0;
        self.damper_target = 0;
        self.until_cull = CULL_INTERVAL;
        self.choke = 0;
        self.transverse = 0;
        self.count = 0;
        let table = &model.keys[self.key];
        let strings = (table.string_count as usize).min(STRINGS);
        let mut random = Random::new(seed);
        for string in 0..strings {
            let asymmetry = if strings != 2 {0.0} else if string == 0 {0.25} else {-0.25};
            self.gains[string] = ((1.0 + HORIZONTAL_RATIO) * (1.0 + asymmetry + 0.13 * random.uniform(-1.0, 1.0))) as f32;
        }
        let states = self.strike + strings * (2 + even(self.contact));
        let (mut peak, mut loudest) = (0.0f32, 0.0f32);
        for phantoms in [false, true] {
            let mut at = states;
            for string in 0..strings {
                let words = &strikes[at..];
                let modes = table.strings[string].modes as usize;
                at += modes.div_ceil(STRIKE_GROUP) * STRIKE_GROUP_WORDS;
                if phantoms {self.phantoms(model, string, words, &mut peak)}
                else {loudest = loudest.max(self.transverse(model, string, words))}
            }
            if !phantoms {
                self.transverse = self.count;
                self.count = self.count.next_multiple_of(LANES);
                self.clear_lanes(self.transverse, self.count);
            }
        }
        self.clear_lanes(self.count, self.count.next_multiple_of(LANES));
        self.silence = peak.max(loudest) * SILENCE_RATIO;
        self.set_noises(table, velocity as f32 / 127.0, loudest);
    }

    fn set_noises(&mut self, table: &KeyTable, velocity: f32, loudest: f32) {
        let velocity = velocity.clamp(0.02, 1.0);
        let restrained = velocity.min(0.5) + 0.12 * libm::tanhf((velocity - 0.5).max(0.0) / 0.12);
        let gain = 2.2 * loudest * (velocity + table.low_mid * (restrained - velocity));
        self.thump = gain * table.thump;
        self.treble = gain * table.treble_knock;
        self.knock = 0.20 * table.body * gain;
        self.scrape = 0.011 * loudest * libm::powf(velocity, 1.8);
        self.felt = if table.has_damper != 0 {loudest * (0.4 + 0.6 * velocity) * table.felt} else {0.0};
        self.attack = if table.body > 0.0 {KNOCK} else {self.contact.max(SCRAPE)};
    }

    fn state(&self, string: usize, table: &Mode, words: &[i16], mode: usize) -> [(f32, f32); 2] {
        let group = &words[mode / STRIKE_GROUP * STRIKE_GROUP_WORDS..][..STRIKE_GROUP_WORDS];
        let lane = 4 + mode % STRIKE_GROUP;
        let weight = self.gains[string] * table.weight;
        let q = group[lane] as f32 * load_scale(group) * weight;
        let qd = group[lane + STRIKE_GROUP] as f32 * load_scale(&group[2..]) * weight;
        [
            (table.share_v * q, -table.share_v * (qd + table.sigma_v * q) * table.inverse_v),
            (table.share_h * q, -table.share_h * (qd + table.sigma_h * q) * table.inverse_h)
        ]
    }

    // returns the loudest mode
    fn transverse(&mut self, model: &Model, string: usize, words: &[i16]) -> f32 {
        let strings = &model.keys[self.key].strings[string];
        let mut loudest = 0.0f32;
        for (mode, table) in model.modes[strings.modes_at as usize..][..strings.modes as usize].iter().enumerate() {
            let [vertical, horizontal] = self.state(string, table, words, mode);
            self.push(vertical, table.step_v, table.damping_v);
            self.push(horizontal, table.step_h, table.damping_h);
            loudest = loudest.max(vertical.0 * vertical.0 + vertical.1 * vertical.1).max(horizontal.0 * horizontal.0 + horizontal.1 * horizontal.1);
        }
        root(loudest)
    }

    fn phantoms(&mut self, model: &Model, string: usize, words: &[i16], peak: &mut f32) {
        let strings = &model.keys[self.key].strings[string];
        if strings.pairs[0] == 0 {return}
        let count = (strings.parents as usize).min(PARENTS);
        let empty = || Parents {re: [0.0; PARENTS], im: [0.0; PARENTS], root: [0.0; PARENTS]};
        let mut parents = [empty(), empty()];
        let mut loudest = [0.0f32; 2];
        for (mode, table) in model.modes[strings.modes_at as usize..][..count].iter().enumerate() {
            for (polarization, state) in self.state(string, table, words, mode).into_iter().enumerate() {
                let amplitude = root(state.0 * state.0 + state.1 * state.1);
                parents[polarization].re[mode] = state.0;
                parents[polarization].im[mode] = state.1;
                parents[polarization].root[mode] = root(amplitude);
                loudest[polarization] = loudest[polarization].max(amplitude);
            }
        }
        for (polarization, parents) in parents.iter().enumerate() {
            let threshold = 1e-4 * loudest[polarization];
            for pair in &model.pairs[strings.pairs_at[polarization] as usize..][..strings.pairs[polarization] as usize] {
                let (first, second) = (pair.first as usize, pair.second as usize);
                let mean = parents.root[first] * parents.root[second];
                let ratio = pair.excite * mean / PARENT_LIMIT;
                let square = ratio * ratio;
                let fourth = square * square;
                let gain = pair.excite * pair.resonate / root(root(root(1.0 + fourth * fourth)));
                let amplitude = mean * mean * gain;
                if amplitude < threshold || amplitude == 0.0 {continue}
                let gain = gain * pair.radiate;
                let (a, b) = ((parents.re[first], parents.im[first]), (parents.re[second], parents.im[second]));
                self.push((gain * (a.0 * b.0 - a.1 * b.1), gain * (a.0 * b.1 + a.1 * b.0)), pair.step, pair.damping);
                *peak = peak.max(amplitude * pair.radiate);
            }
        }
    }

    fn push(&mut self, state: (f32, f32), step: [f64; 2], damping: f32) {
        if self.count == VOICE_MODES {return}
        let (modes, lane) = (&mut self.modes[self.count / LANES], self.count % LANES);
        let (re, im) = ((step[0] - 1.0) as f32, step[1] as f32);
        modes.re[lane] = state.0;
        modes.im[lane] = state.1;
        modes.open_re[lane] = re;
        modes.open_im[lane] = im;
        modes.step_re[lane] = re;
        modes.step_im[lane] = im;
        modes.damping[lane] = damping;
        self.count += 1;
    }

    fn clear_lanes(&mut self, from: usize, to: usize) {
        for index in from..to {
            self.modes[index / LANES].re[index % LANES] = 0.0;
            self.modes[index / LANES].im[index % LANES] = 0.0;
        }
    }

    // how far the damper touches the string, 0 to 1
    pub fn set_damper(&mut self, model: &Model, contact: f32) {
        if model.keys[self.key].has_damper != 0 {
            self.damper_target = libm::roundf(contact.clamp(0.0, 1.0) * DAMPER_TRANSITION as f32) as i32;
        }
    }

    pub fn choke(&mut self) {
        if self.choke == 0 {self.choke = CHOKE}
    }

    pub fn stop(&mut self) {
        self.occupied = false;
        self.held = false;
    }

    fn sounding(&self) -> bool {self.count > 0 || self.age < self.attack || self.felt_position < FELT}

    // the voice's force on the bridge. Ends the voice once nothing sounds anymore and the key is up.
    pub fn render(&mut self, model: &Model, strikes: &[i16], output: &mut [f32]) {
        output.fill(0.0);
        let mut start = 0;
        while start < output.len() {
            let mut length = (output.len() - start).min(self.until_cull).min(CHUNK);
            if self.age < self.contact {length = length.min(self.contact - self.age)}
            else if self.age < self.contact + ONSET {length = length.min(self.contact + ONSET - self.age)}
            if self.moving() {length = length.min((self.damper_target - self.damper).unsigned_abs() as usize)}
            self.span(model, strikes, &mut output[start..start + length]);
            start += length;
        }
        if self.choke > 0 {
            for value in output.iter_mut() {
                *value *= self.choke as f32 / CHOKE as f32;
                self.choke = self.choke.saturating_sub(1);
            }
            if self.choke == 0 {self.stop()}
        }
        for value in output.iter() {
            self.energy += value * value;
            self.energy_count += 1;
            if self.energy_count == LEVEL_WINDOW {
                self.level = self.energy / LEVEL_WINDOW as f32;
                self.energy = 0.0;
                self.energy_count = 0;
            }
        }
        if !self.held && !self.sounding() {self.stop()}
    }

    // the damper waits for the hammer to leave
    fn moving(&self) -> bool {self.age >= self.contact && self.damper != self.damper_target}

    fn span(&mut self, model: &Model, strikes: &[i16], output: &mut [f32]) {
        let length = output.len();
        if self.age < self.attack {self.render_attack(model, strikes, output)}
        let moving = self.moving();
        if moving && self.damper == 0 {self.felt_position = 0}
        if self.age >= self.contact && self.count > 0 {
            let direction = (self.damper_target - self.damper).signum();
            let mut mix = [0.0f32; CHUNK];
            if moving {
                for (index, mix) in mix.iter_mut().enumerate() {
                    *mix = (self.damper + direction * index as i32) as f32 / DAMPER_TRANSITION as f32;
                }
            }
            let mix = if moving {Some(&mix)} else {None};
            let split = self.transverse.div_ceil(LANES);
            let end = self.count.div_ceil(LANES);
            let since = self.age - self.contact;
            let mut sums = [[0.0f32; 4]; CHUNK];
            render_modes(&mut self.modes[split..end], mix, &mut sums[..length]);
            if since < ONSET {
                for (index, sums) in sums[..length].iter_mut().enumerate() {
                    let t = (since + index) as f32 / ONSET as f32;
                    sums.iter_mut().for_each(|sum| *sum *= t * t * (3.0 - 2.0 * t));
                }
            }
            render_modes(&mut self.modes[..split], mix, &mut sums[..length]);
            output.iter_mut().zip(&sums).for_each(|(target, sums)| *target += (sums[0] + sums[1]) + (sums[2] + sums[3]));
        }
        if moving {
            self.damper += (self.damper_target - self.damper).signum() * length as i32;
            if self.damper == self.damper_target {self.settle_damper()}
        }
        if self.felt_position < FELT {
            let noise = &model.noises[self.noise].felt[self.felt_position..];
            output.iter_mut().zip(noise).for_each(|(target, noise)| *target += self.felt * noise);
            self.felt_position = (self.felt_position + length).min(FELT);
        }
        self.age += length;
        self.until_cull -= length;
        if self.until_cull == 0 {
            self.until_cull = CULL_INTERVAL;
            self.cull();
        }
    }

    fn render_attack(&self, model: &Model, strikes: &[i16], output: &mut [f32]) {
        fn add(output: &mut [f32], table: &[f32], at: usize, gain: f32) {
            if at < table.len() {output.iter_mut().zip(&table[at..]).for_each(|(target, value)| *target += gain * value)}
        }
        let noise = &model.noises[self.noise];
        if self.age < self.contact {
            let strings = (model.keys[self.key].string_count as usize).min(STRINGS);
            for string in 0..strings {
                let words = &strikes[self.strike + string * (2 + even(self.contact))..];
                let gain = self.gains[string] * load_scale(words);
                output.iter_mut().zip(&words[2 + self.age..2 + self.contact])
                    .for_each(|(target, value)| *target += gain * *value as f32);
            }
        }
        add(output, &model.pulse, self.age, self.thump);
        add(output, &noise.thump, self.age, self.thump);
        add(output, &noise.scrape, self.age, self.scrape);
        if self.treble > 0.0 {add(output, &noise.treble, self.age, self.treble)}
        if self.knock > 0.0 {add(output, &model.knock, self.age, self.knock)}
    }

    fn settle_damper(&mut self) {
        let mix = self.damper as f32 / DAMPER_TRANSITION as f32;
        for modes in &mut self.modes[..self.count.div_ceil(LANES)] {
            for lane in 0..LANES {
                let loss = mix * modes.damping[lane];
                modes.step_re[lane] = modes.open_re[lane] - loss * (1.0 + modes.open_re[lane]);
                modes.step_im[lane] = modes.open_im[lane] - loss * modes.open_im[lane];
            }
        }
    }

    // drops the modes that became inaudible
    fn cull(&mut self) {
        let threshold = self.silence * self.silence;
        let split = self.transverse.next_multiple_of(LANES);
        let transverse = self.compact(0..self.transverse, 0, threshold);
        let start = transverse.next_multiple_of(LANES);
        let end = self.compact(split..self.count, start, threshold);
        self.clear_lanes(transverse, start);
        self.clear_lanes(end, end.next_multiple_of(LANES));
        self.transverse = transverse;
        self.count = end;
    }

    fn compact(&mut self, range: core::ops::Range<usize>, mut target: usize, threshold: f32) -> usize {
        for index in range {
            let (source, lane) = (&self.modes[index / LANES], index % LANES);
            if source.re[lane] * source.re[lane] + source.im[lane] * source.im[lane] < threshold {continue}
            let values = [source.re[lane], source.im[lane], source.open_re[lane], source.open_im[lane],
                source.step_re[lane], source.step_im[lane], source.damping[lane]];
            let (modes, lane) = (&mut self.modes[target / LANES], target % LANES);
            [modes.re[lane], modes.im[lane], modes.open_re[lane], modes.open_im[lane],
                modes.step_re[lane], modes.step_im[lane], modes.damping[lane]] = values;
            target += 1;
        }
        target
    }
}

fn render_modes(groups: &mut [Modes], mix: Option<&[f32; CHUNK]>, sums: &mut [[f32; 4]]) {
    for modes in groups {
        let (mut re, mut im) = (modes.re, modes.im);
        if let Some(mix) = mix {
            let (step_re, step_im, damping) = (&modes.open_re, &modes.open_im, &modes.damping);
            for (sums, mix) in sums.iter_mut().zip(mix) {
                for lane in 0..4 {sums[lane] += re[lane] + re[lane + 4]}
                for lane in 0..LANES {
                    let next_re = re[lane] + (re[lane] * step_re[lane] - im[lane] * step_im[lane]);
                    let next_im = im[lane] + (re[lane] * step_im[lane] + im[lane] * step_re[lane]);
                    let loss = mix * damping[lane];
                    re[lane] = next_re - next_re * loss;
                    im[lane] = next_im - next_im * loss;
                }
            }
        } else {
            let (step_re, step_im) = (&modes.step_re, &modes.step_im);
            for sums in sums.iter_mut() {
                for lane in 0..4 {sums[lane] += re[lane] + re[lane + 4]}
                for lane in 0..LANES {
                    let next = re[lane] + (re[lane] * step_re[lane] - im[lane] * step_im[lane]);
                    im[lane] += re[lane] * step_im[lane] + im[lane] * step_re[lane];
                    re[lane] = next;
                }
            }
        }
        modes.re = re;
        modes.im = im;
    }
}
