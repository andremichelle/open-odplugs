use crate::key::{Key, HAMMER_EXPONENT, HAMMER_VELOCITY};
use crate::layout::{even, FIRST_KEY, FS, KEYS, STRIKE_GROUP, STRIKE_GROUP_WORDS, STRIKE_HEADER};

const OVERSAMPLING: usize = 32;
const MAX_STEPS: usize = (0.030 * FS as f64) as usize * OVERSAMPLING;

struct Motion {
    q: Vec<f64>,
    qd: Vec<f64>,
    force: Vec<f64>
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut sums = [0.0; 4];
    let (a4, b4) = (a.chunks_exact(4), b.chunks_exact(4));
    let rest: f64 = a4.remainder().iter().zip(b4.remainder()).map(|(a, b)| a * b).sum();
    for (a, b) in a4.zip(b4) {
        for lane in 0..4 {sums[lane] += a[lane] * b[lane]}
    }
    (sums[0] + sums[1]) + (sums[2] + sums[3]) + rest
}

// Hammer and strings against a hysteretic power law felt, until the hammer has left and the output sample is
// complete. The strings keep the motion they swing on with.
fn solve(key: &Key, velocity: f64) -> Vec<Motion> {
    let dt = 1.0 / (FS * OVERSAMPLING) as f64;
    let params = &key.params;
    let mut motions: Vec<Motion> = key.strings.iter()
        .map(|string| Motion {q: vec![0.0; string.w.len()], qd: vec![0.0; string.w.len()], force: vec![]}).collect();
    let coefficients: Vec<Vec<[f64; 3]>> = key.strings.iter().map(|string| (0..string.w.len())
        .map(|mode| [-string.w[mode] * string.w[mode], 2.0 * string.sigma[mode], string.drive[mode]]).collect()).collect();
    let mut hammer = 0.0;
    let mut hammer_velocity = HAMMER_VELOCITY * velocity.powf(HAMMER_EXPONENT);
    let (mut touched, mut separated) = (false, false);
    for step in 0..MAX_STEPS {
        if step % OVERSAMPLING == 0 {
            if separated {break}
            for (string, motion) in key.strings.iter().zip(&mut motions) {motion.force.push(dot(&string.bridge, &motion.q))}
        }
        let mut total = 0.0;
        let mut contact = false;
        for ((string, motion), coefficients) in key.strings.iter().zip(&mut motions).zip(&coefficients) {
            let mut force = 0.0;
            if !separated {
                let delta = hammer - dot(&string.shape, &motion.q);
                if delta > 0.0 {
                    contact = true;
                    let speed = hammer_velocity - dot(&string.shape, &motion.qd);
                    force = (params.stiffness * delta.powf(params.felt_exponent) * (1.0 + 0.12 * speed)).max(0.0);
                }
            }
            total += force;
            for ((q, qd), [stiffness, damping, drive]) in motion.q.iter_mut().zip(&mut motion.qd).zip(coefficients) {
                *qd += dt * (stiffness * *q - damping * *qd + drive * force);
                *q += dt * *qd;
            }
        }
        touched |= contact;
        if !separated && touched && !contact && hammer_velocity < 0.0 {separated = true}
        hammer_velocity -= dt * total / params.hammer_mass;
        hammer += dt * hammer_velocity;
    }
    motions
}

fn push_scale(words: &mut Vec<i16>, scale: f32) {
    let bits = scale.to_bits();
    words.extend([bits as u16 as i16, (bits >> 16) as u16 as i16]);
}

fn scale_of(values: &[f64]) -> f32 {
    (values.iter().fold(0.0f64, |peak, value| peak.max(value.abs())) / 32767.0) as f32
}

fn push_values(words: &mut Vec<i16>, values: &[f64], scale: f32, length: usize) {
    let factor = if scale > 0.0 {1.0 / scale as f64} else {0.0};
    words.extend((0..length).map(|index| values.get(index).map_or(0, |value| (value * factor).round().clamp(-32767.0, 32767.0) as i16)));
}

// the words of layout.rs
fn encode(key: usize, velocity: usize, motions: &[Motion]) -> Vec<i16> {
    let samples = motions[0].force.len();
    let mut words = vec![key as i16, velocity as i16, samples as i16, 0];
    debug_assert_eq!(words.len(), STRIKE_HEADER);
    for motion in motions {
        let scale = scale_of(&motion.force);
        push_scale(&mut words, scale);
        push_values(&mut words, &motion.force, scale, even(samples));
    }
    for motion in motions {
        for (q, qd) in motion.q.chunks(STRIKE_GROUP).zip(motion.qd.chunks(STRIKE_GROUP)) {
            let (scale_q, scale_qd) = (scale_of(q), scale_of(qd));
            let start = words.len();
            push_scale(&mut words, scale_q);
            push_scale(&mut words, scale_qd);
            push_values(&mut words, q, scale_q, STRIKE_GROUP);
            push_values(&mut words, qd, scale_qd, STRIKE_GROUP);
            debug_assert_eq!(words.len() - start, STRIKE_GROUP_WORDS);
        }
    }
    words[3] = (words.len() / 2) as i16;
    words
}

pub struct StrikeCache {
    strikes: Vec<Option<Box<[i16]>>>
}

impl StrikeCache {
    pub fn new() -> Self {Self {strikes: (0..KEYS * 128).map(|_| None).collect()}}

    pub fn has(&self, key: usize, velocity: usize) -> bool {
        key >= FIRST_KEY && self.strikes.get((key - FIRST_KEY) * 128 + velocity).is_some_and(|strike| strike.is_some())
    }

    pub fn get(&mut self, keys: &[Key], key: usize, velocity: usize) -> Option<&[i16]> {
        if key < FIRST_KEY || key >= FIRST_KEY + KEYS || velocity < 1 || velocity > 127 {return None}
        let index = key - FIRST_KEY;
        let strike = self.strikes[index * 128 + velocity].get_or_insert_with(|| {
            let motions = solve(&keys[index], (velocity as f64 / 127.0).clamp(0.02, 1.0));
            encode(key, velocity, &motions).into_boxed_slice()
        });
        Some(strike)
    }
}
