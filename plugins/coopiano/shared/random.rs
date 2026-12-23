// std::mt19937_64 with libc++'s distributions, so every seed gives coopiano's own values
const N: usize = 312;
const M: usize = 156;

#[repr(C)]
pub struct Random {
    words: [u64; N],
    index: usize,
    spare: f64,
    has_spare: bool
}

impl Random {
    pub fn new(seed: u64) -> Self {
        let mut random = Self {words: [0; N], index: N, spare: 0.0, has_spare: false};
        random.seed(seed);
        random
    }

    pub fn seed(&mut self, seed: u64) {
        self.words[0] = seed;
        for index in 1..N {
            let last = self.words[index - 1];
            self.words[index] = 6364136223846793005u64.wrapping_mul(last ^ (last >> 62)).wrapping_add(index as u64);
        }
        self.index = N;
        self.has_spare = false;
    }

    fn twist(&mut self) {
        for index in 0..N {
            let bits = (self.words[index] & 0xFFFFFFFF80000000) | (self.words[(index + 1) % N] & 0x7FFFFFFF);
            let odd = if bits & 1 == 0 {0} else {0xB5026F5AA96619E9};
            self.words[index] = self.words[(index + M) % N] ^ (bits >> 1) ^ odd;
        }
        self.index = 0;
    }

    fn next(&mut self) -> u64 {
        if self.index >= N {self.twist()}
        let mut bits = self.words[self.index];
        self.index += 1;
        bits ^= (bits >> 29) & 0x5555555555555555;
        bits ^= (bits << 17) & 0x71D67FFFEDA60000;
        bits ^= (bits << 37) & 0xFFF7EEE000000000;
        bits ^ (bits >> 43)
    }

    pub fn uniform(&mut self, min: f64, max: f64) -> f64 {
        self.next() as f64 / 18446744073709551616.0 * (max - min) + min
    }

    // forgets the second value of the last normal pair, as a new std::normal_distribution does
    #[allow(dead_code)]
    pub fn restart_normal(&mut self) {self.has_spare = false}

    // the polar method, `scale` is sqrt(-2 ln(s) / s)
    #[allow(dead_code)]
    pub fn normal(&mut self, scale: impl Fn(f64) -> f64) -> f64 {
        if self.has_spare {
            self.has_spare = false;
            return self.spare
        }
        loop {
            let first = self.uniform(-1.0, 1.0);
            let second = self.uniform(-1.0, 1.0);
            let sum = first * first + second * second;
            if sum > 0.0 && sum <= 1.0 {
                let scale = scale(sum);
                self.spare = second * scale;
                self.has_spare = true;
                return first * scale
            }
        }
    }
}
