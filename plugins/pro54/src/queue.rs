//! Which voice a key gets: the one it had, else the one that is off for longest, else the oldest.

pub const VOICES: usize = 32;
const NONE: usize = usize::MAX;

pub struct Queue {
    next: [usize; VOICES],
    previous: [usize; VOICES],
    oldest: usize,
    /// The voice that was let go last, NONE while all are held.
    youngest_off: usize
}

impl Queue {
    pub fn clear(&mut self, count: usize) {
        self.next = core::array::from_fn(|voice| (voice + 1) % count.max(1));
        self.previous = core::array::from_fn(|voice| if voice == 0 {count - 1} else {voice - 1});
        self.oldest = 0;
        self.youngest_off = count - 1;
    }

    fn insert_after(&mut self, target: usize, voice: usize) {
        if voice == target {return}
        self.next[self.previous[voice]] = self.next[voice];
        self.previous[self.next[voice]] = self.previous[voice];
        self.next[voice] = self.next[target];
        self.previous[voice] = target;
        self.previous[self.next[target]] = voice;
        self.next[target] = voice;
    }

    fn insert_before(&mut self, target: usize, voice: usize) {
        if voice != target {self.insert_after(self.previous[target], voice)}
    }

    /// The voice for a new key. `had` is the one that plays or played it.
    pub fn take(&mut self, had: Option<usize>) -> usize {
        let last = self.oldest;
        let voice = if let Some(voice) = had {
            if voice == self.oldest {
                self.oldest = self.next[voice];
                if voice == self.youngest_off {self.youngest_off = NONE}
            } else if voice == self.youngest_off {
                self.youngest_off = self.previous[voice];
            }
            voice
        } else {
            self.oldest = self.next[last];
            if last == self.youngest_off {self.youngest_off = NONE}
            last
        };
        self.insert_before(last, voice);
        voice
    }

    pub fn release(&mut self, voice: usize) {
        if self.youngest_off == NONE {
            self.insert_before(self.oldest, voice);
            self.oldest = voice;
        } else {
            self.insert_after(self.youngest_off, voice);
        }
        self.youngest_off = voice;
    }
}
