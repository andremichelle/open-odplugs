//! The voices with their two envelopes.
#[derive(Clone, Copy, PartialEq)]
pub enum Stage {Idle, Attack, Decay, Sustain, Release}

/// The steps of an envelope, for a step of `frames`.
#[derive(Clone, Copy)]
pub struct Rates {attack: f64, decay: f64, sustain: f64, release: f64}

impl Rates {
    pub fn new([attack, decay, sustain, release]: [f64; 4], frames: f64, sample_rate: f64) -> Self {
        let falling = |time: f64| libm::exp(-5000.0 * frames / (time * sample_rate));
        Self {attack: 1000.0 * frames / (attack * sample_rate), decay: 1.0 - falling(decay), sustain, release: falling(release)}
    }
}

#[derive(Clone, Copy)]
pub struct Adsr {pub stage: Stage, pub level: f64}

impl Adsr {
    pub const IDLE: Self = Self {stage: Stage::Idle, level: 0.0};

    pub fn gate(&mut self, on: bool) {
        if on {self.stage = Stage::Attack} else if self.stage != Stage::Idle {self.stage = Stage::Release}
    }

    #[inline(always)]
    pub fn step(&mut self, rates: &Rates) -> f64 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += rates.attack;
                if self.level >= 1.0 {(self.level, self.stage) = (1.0, Stage::Decay)}
            }
            Stage::Decay => {
                self.level += (rates.sustain - self.level) * rates.decay;
                if (self.level - rates.sustain).abs() < 1.0e-4 {(self.level, self.stage) = (rates.sustain, Stage::Sustain)}
            }
            Stage::Sustain => self.level = rates.sustain,
            Stage::Release => {
                self.level *= rates.release;
                if self.level < 1.0e-4 {(self.level, self.stage) = (0.0, Stage::Idle)}
            }
        }
        self.level
    }
}

#[derive(Clone, Copy)]
pub struct Voice {
    pub active: bool,
    pub gate: bool,
    /// Ends within milliseconds.
    pub choked: bool,
    pub id: u32,
    pub velocity: f64,
    /// The key it plays now and the one it glides to.
    pub note: f64,
    pub target: f64,
    pub amp: Adsr,
    pub env: Adsr,
    /// Frames until the next grain.
    pub countdown: f64,
    pub scan: f64,
    pub started: u32
}

impl Voice {
    pub const IDLE: Self = Self {
        active: false, gate: false, choked: false, id: 0, velocity: 0.0, note: 60.0, target: 60.0, amp: Adsr::IDLE, env: Adsr::IDLE,
        countdown: 0.0, scan: 0.0, started: 0
    };

    pub fn start(&mut self, id: u32, key: f64, velocity: f64, legato: bool, glides: bool, clock: u32) {
        self.id = id;
        self.target = key;
        if !(legato && glides) {self.note = key}
        self.velocity = velocity;
        self.gate = true;
        self.choked = false;
        self.started = clock;
        if !legato || !self.active {
            self.amp.gate(true);
            self.env.gate(true);
            self.countdown = 0.0;
            self.scan = 0.0;
        }
        self.active = true;
    }

    pub fn release(&mut self) {
        self.gate = false;
        self.amp.gate(false);
        self.env.gate(false);
    }
}
