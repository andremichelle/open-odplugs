use abi::{Job, JobStatus};
use crate::layout::*;

const VELOCITIES: [u8; 8] = [64, 32, 96, 16, 48, 80, 112, 8]; // solved first, for every key
const COARSE: usize = VELOCITIES.len() * KEYS;
const NEAREST: usize = 8;
const REQUESTS: usize = 16; // of one job
const FAST: usize = 128; // frames, a job this quick was waited for
const OFFLINE: usize = 3; // such jobs in a row

// The strikes the worker has solved. A played one is asked for at once, the others fill up in the background.
#[repr(C)]
pub struct Strikes {
    pub words: [i16; STRIKES_WORDS],
    index: [[u32; 128]; KEYS], // the position in `words` plus one, 0 when not solved yet
    used: usize,
    wanted: [[u8; 2]; REQUESTS],
    wanted_count: usize,
    next: usize, // of the background order
    played: Request,
    background: Request,
    fine: bool, // the running background job has to solve all it may
    quick: usize,
    failed: bool
}

#[repr(C)]
struct Request {
    output: [i16; STRIKES_OUTPUT / 2],
    job: Option<Job>,
    waited: usize
}

impl Request {
    // false when the worker does not take jobs
    fn submit(&mut self, must: usize, may: usize, strikes: &[[u8; 2]]) -> bool {
        let output = unsafe { core::slice::from_raw_parts_mut(self.output.as_mut_ptr().cast::<u8>(), STRIKES_OUTPUT) };
        self.waited = 0;
        self.job = abi::submit_job(0, "strikes", &[&[must as u8, may as u8], strikes.as_flattened()], output);
        self.job.is_some()
    }

    // the words of the result once it is there
    fn poll(&mut self, frames: usize) -> Result<Option<usize>, ()> {
        let Some(job) = self.job else {return Ok(None)};
        self.waited += frames;
        match abi::poll_job(job) {
            JobStatus::Pending => Ok(None),
            JobStatus::Done(bytes) => {
                self.job = None;
                Ok(Some((bytes as usize / 2).min(self.output.len())))
            }
            JobStatus::Failed => Err(())
        }
    }
}

impl Strikes {
    pub fn init(&mut self) {
        self.index.as_flattened_mut().fill(0);
        self.used = 0;
        self.wanted_count = 0;
        self.next = 0;
        self.played.job = None;
        self.background.job = None;
        self.fine = false;
        self.quick = 0;
        self.failed = false;
    }

    pub fn exact(&self, key: usize, velocity: usize) -> Option<usize> {
        match self.index[key][velocity] {
            0 => None,
            position => Some(position as usize - 1)
        }
    }

    // the strike itself, or the closest one there is for now
    pub fn nearest(&self, key: usize, velocity: usize) -> Option<usize> {
        (0..=NEAREST).find_map(|distance| {
            let below = velocity.checked_sub(distance).filter(|velocity| *velocity >= 1).and_then(|velocity| self.exact(key, velocity));
            below.or_else(|| if velocity + distance <= 127 {self.exact(key, velocity + distance)} else {None})
        })
    }

    pub fn want(&mut self, key: usize, velocity: usize) {
        let request = [(FIRST_KEY + key) as u8, velocity as u8];
        if self.wanted_count == REQUESTS || self.exact(key, velocity).is_some()
            || self.wanted[..self.wanted_count].contains(&request) {return}
        self.wanted[self.wanted_count] = request;
        self.wanted_count += 1;
    }

    // once per block
    pub fn update(&mut self, frames: usize) {
        if self.failed {return}
        match self.background.poll(frames) {
            Ok(None) => {}
            Ok(Some(length)) => {
                let solved = self.background.output[0] as usize;
                // an offline render waits for every job: it gets what is played, not the whole piano
                if self.fine && solved >= REQUESTS / 2 {
                    self.quick = if self.background.waited <= FAST {self.quick + 1} else {0}
                }
                self.take(length, |strikes| &strikes.background)
            }
            Err(()) => self.failed = true
        }
        match self.played.poll(frames) {
            Ok(None) => {}
            Ok(Some(length)) => self.take(length, |strikes| &strikes.played),
            Err(()) => self.failed = true
        }
        self.ask();
        if self.background.job.is_none() && self.quick < OFFLINE {self.prepare()}
    }

    fn take(&mut self, length: usize, request: impl Fn(&Self) -> &Request) {
        let mut position = STRIKES_HEADER;
        while position + STRIKE_HEADER <= length {
            let [key, velocity, _, pairs] = core::array::from_fn(|word| request(self).output[position + word] as usize);
            let words = (pairs * 2).max(STRIKE_HEADER);
            let valid = key >= FIRST_KEY && key < FIRST_KEY + KEYS && velocity < 128 && position + words <= length;
            if valid && self.used + words <= STRIKES_WORDS && self.exact(key - FIRST_KEY, velocity).is_none() {
                for word in 0..words {self.words[self.used + word] = request(self).output[position + word]}
                self.index[key - FIRST_KEY][velocity] = self.used as u32 + 1;
                self.used += words;
            }
            position += words;
        }
    }

    fn solved(&self, request: [u8; 2]) -> bool {
        self.index[request[0] as usize - FIRST_KEY][request[1] as usize] != 0
    }

    // hands the played strikes to the worker, which has at most one other job to finish first
    pub fn ask(&mut self) {
        if self.failed || self.played.job.is_some() || self.wanted_count == 0 {return}
        let mut requests = [[0u8; 2]; REQUESTS];
        let mut count = 0;
        for request in &self.wanted[..self.wanted_count] {
            if !self.solved(*request) {
                requests[count] = *request;
                count += 1;
            }
        }
        self.wanted_count = 0;
        if count > 0 {self.failed = !self.played.submit(count, 0, &requests[..count])}
    }

    fn prepare(&mut self) {
        while background(self.next).is_some_and(|request| self.solved(request)) {self.next += 1}
        self.fine = self.next >= COARSE;
        let end = if self.fine {COARSE + 127 * KEYS} else {COARSE};
        let mut requests = [[0u8; 2]; REQUESTS];
        let mut count = 0;
        for request in (self.next..end).map_while(background).filter(|request| !self.solved(*request)).take(REQUESTS) {
            requests[count] = request;
            count += 1;
        }
        // while coarse velocities are missing a played note may have to wait, so the worker solves one at a time
        if count > 0 {self.failed |= !self.background.submit(0, if self.fine {REQUESTS} else {1}, &requests[..count])}
    }
}

// the eight velocities of every key, then all of them, from the middle of the keyboard outwards
fn background(index: usize) -> Option<[u8; 2]> {
    let key = |index: usize| {
        let offset = (index % KEYS).div_ceil(2);
        let middle = FIRST_KEY + KEYS / 2 - 1;
        (if index % 2 == 1 {middle + offset} else {middle - offset}) as u8
    };
    if index < COARSE {return Some([key(index), VELOCITIES[index / KEYS]])}
    let velocity = (index - COARSE) / KEYS + 1;
    if velocity > 127 {None} else {Some([key(index), velocity as u8])}
}
