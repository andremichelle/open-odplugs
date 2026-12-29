//! Which source moves which control, by how much: "source target amount" each, separated by semicolons.
use crate::params::*;

pub const ROUTES: usize = 32;
pub const SOURCES: usize = 13;

pub const AMP_ENVELOPE: usize = 0;
pub const FILTER_ENVELOPE: usize = 1;
pub const MOD_ENVELOPE: usize = 2;
pub const MONO_LFO_1: usize = 3;
pub const MONO_LFO_2: usize = 4;
pub const POLY_LFO: usize = 5;
pub const STEPS: usize = 6;
pub const VELOCITY: usize = 7;
pub const NOTE: usize = 8;
/// An odPlug gets no pressure and no wheels: these three are always 0.
pub const PRESSURE: usize = 9;
pub const MOD_WHEEL: usize = 10;
pub const PITCH_WHEEL: usize = 11;
pub const RANDOM: usize = 12;

/// Sources there is one of, the others belong to a voice.
pub const fn is_mono(source: usize) -> bool {matches!(source, MONO_LFO_1 | MONO_LFO_2 | STEPS | MOD_WHEEL | PITCH_WHEEL)}

#[derive(Clone, Copy)]
pub struct Route {pub source: usize, pub target: usize, pub amount: f32,
    /// Its source is computed after what it moves: it brings the value of the block before.
    pub late: bool}

pub struct Routes {
    list: [Route; ROUTES],
    count: usize,
    /// The order of the LFOs and the steps, and that of a voice's own.
    pub mono_order: [usize; 3],
    pub voice_order: [usize; 4]
}

pub type Values = [f32; COUNT];

impl Routes {
    pub fn read(&mut self, text: &str) {
        self.count = 0;
        for route in text.split(';') {
            let mut parts = route.split_ascii_whitespace();
            let (Some(source), Some(target), Some(amount)) = (parts.next(), parts.next(), parts.next()) else {continue};
            let (Ok(source), Ok(target), Ok(amount)) = (source.parse::<usize>(), target.parse::<usize>(), amount.parse::<f32>()) else {continue};
            let known = source < SOURCES && is_target(target) && amount.is_finite() && amount != 0.0;
            if !known || self.count == ROUTES {continue}
            self.list[self.count] = Route {source, target, amount, late: false};
            self.count += 1;
        }
        self.mono_order = self.arrange([MONO_LFO_1, MONO_LFO_2, STEPS]);
        self.voice_order = self.arrange([AMP_ENVELOPE, FILTER_ENVELOPE, MOD_ENVELOPE, POLY_LFO]);
        for index in 0..self.count {
            let Route {source, target, ..} = self.list[index];
            let place = |order: &[usize], source: usize| order.iter().position(|&other| other == source);
            let owner = owner(target);
            self.list[index].late = match (place(&self.mono_order, source), owner.and_then(|owner| place(&self.mono_order, owner))) {
                (Some(from), Some(to)) => from >= to,
                // what there is one of runs before the voices, or as if it did: as in the original
                _ if is_global(target) => !is_mono(source),
                _ => match (place(&self.voice_order, source), owner.and_then(|owner| place(&self.voice_order, owner))) {
                    (Some(from), Some(to)) => from >= to,
                    _ => false
                }
            };
        }
    }

    pub fn all(&self) -> &[Route] {&self.list[..self.count]}

    /// Adds what a source brings to what it moves.
    #[inline(always)]
    pub fn apply(&self, values: &mut Values, source: usize, value: f32, wanted: impl Fn(&Route) -> bool) {
        for route in self.all() {
            if route.source == source && wanted(route) {values[route.target] += value * route.amount}
        }
    }

    // a source comes after the ones that move it, unless they go in a circle
    fn arrange<const N: usize>(&self, sources: [usize; N]) -> [usize; N] {
        let mut order = [0; N];
        let mut placed = [false; N];
        for place in &mut order {
            let free = |index: usize| !placed[index] && !self.all().iter().any(|route| owner(route.target) == Some(sources[index])
                && sources.iter().zip(&placed).enumerate().any(|(other, (&source, &placed))| other != index && !placed && source == route.source));
            let next = (0..N).find(|&index| free(index)).or_else(|| (0..N).find(|&index| !placed[index])).unwrap_or(0);
            placed[next] = true;
            *place = sources[next];
        }
        order
    }
}

/// Switches and the like take no routes, as in the original.
pub fn is_target(target: usize) -> bool {
    target < COUNT && !matches!(RANGES[target].kind, Kind::Switch) && !matches!(target, FILTER_STYLE | FILTER_SHELF | DISTORTION_TYPE
        | PORTAMENTO_TYPE | MONO_LFO_1_RETRIGGER | MONO_LFO_2_RETRIGGER | STEP_SEQUENCER_RETRIGGER | ARP_SYNC | DELAY_SYNC
        | MONO_LFO_1_SYNC | MONO_LFO_2_SYNC | POLY_LFO_SYNC | STEP_SEQUENCER_SYNC | STUTTER_SYNC | STUTTER_RESAMPLE_SYNC)
        && !(STEP_SEQ_00..STEP_SEQ_00 + 32).contains(&target)
}

/// Controls there is one of, the others are a voice's.
pub fn is_global(target: usize) -> bool {
    matches!(target, VOLUME | POLYPHONY | DISTORTION_DRIVE | DISTORTION_MIX | DELAY_DRY_WET | DELAY_FEEDBACK | DELAY_FREQUENCY | DELAY_TEMPO
        | REVERB_DAMPING | REVERB_DRY_WET | REVERB_FEEDBACK
        | ARP_FREQUENCY | ARP_GATE | ARP_OCTAVES | ARP_PATTERN | ARP_TEMPO | BEATS_PER_MINUTE
        | MONO_LFO_1_AMPLITUDE | MONO_LFO_1_FREQUENCY | MONO_LFO_1_TEMPO | MONO_LFO_1_WAVEFORM
        | MONO_LFO_2_AMPLITUDE | MONO_LFO_2_FREQUENCY | MONO_LFO_2_TEMPO | MONO_LFO_2_WAVEFORM
        | STEP_FREQUENCY | STEP_SMOOTHING | STEP_SEQUENCER_TEMPO | NUM_STEPS)
}

// the source a control belongs to
fn owner(target: usize) -> Option<usize> {
    Some(match target {
        AMP_ATTACK | AMP_DECAY | AMP_SUSTAIN | AMP_RELEASE => AMP_ENVELOPE,
        FIL_ATTACK | FIL_DECAY | FIL_SUSTAIN | FIL_RELEASE => FILTER_ENVELOPE,
        MOD_ATTACK | MOD_DECAY | MOD_SUSTAIN | MOD_RELEASE => MOD_ENVELOPE,
        POLY_LFO_AMPLITUDE | POLY_LFO_FREQUENCY | POLY_LFO_TEMPO | POLY_LFO_WAVEFORM => POLY_LFO,
        MONO_LFO_1_AMPLITUDE | MONO_LFO_1_FREQUENCY | MONO_LFO_1_TEMPO | MONO_LFO_1_WAVEFORM => MONO_LFO_1,
        MONO_LFO_2_AMPLITUDE | MONO_LFO_2_FREQUENCY | MONO_LFO_2_TEMPO | MONO_LFO_2_WAVEFORM => MONO_LFO_2,
        STEP_FREQUENCY | STEP_SMOOTHING | STEP_SEQUENCER_TEMPO | NUM_STEPS => STEPS,
        _ => return None
    })
}
