use crate::layout::{BankKey, Model, BANK_MODES, FS, KEYS};
use crate::CHUNK;

const GAIN: f32 = 0.18;
const TRANSITION: f32 = 1.0 / (0.04 * FS as f32);
const SILENCE: f32 = 1e-5; // about -160 dB at the output

// The strings that are not struck, driven by the force of all other keys. A key's own notes do not drive it.
#[repr(C)]
pub struct Bank {
    keys: [StringGroup; KEYS]
}

#[repr(C)]
struct StringGroup {
    re: [f32; BANK_MODES],
    im: [f32; BANK_MODES],
    openness: f32,
    sounding: bool
}

impl Bank {
    pub fn reset(&mut self, model: &Model) {
        for (group, key) in self.keys.iter_mut().zip(&model.keys) {
            group.re.fill(0.0);
            group.im.fill(0.0);
            group.openness = if key.has_damper == 0 {1.0} else {0.0};
            group.sounding = false;
        }
    }

    // `own` is each key's own force, only read for keys marked in `struck`. The sound is added to `wet`.
    pub fn process(&mut self, model: &Model, force: &[f32], own: &[[f32; CHUNK]; KEYS], struck: &[bool; KEYS],
                   held: &[bool; KEYS], lift: f32, wet: &mut [f32; CHUNK]) {
        let count = force.len();
        let driven = force.iter().any(|value| *value != 0.0);
        let mut sums = [[0.0f32; 4]; CHUNK];
        for (index, group) in self.keys.iter_mut().enumerate() {
            let target = if held[index] || model.keys[index].has_damper == 0 {1.0} else {lift};
            let moving = group.openness != target;
            if !group.sounding && (!driven || (group.openness == 0.0 && !moving)) {
                group.openness = approach(group.openness, target, TRANSITION * count as f32);
                continue
            }
            let mut drive = [0.0f32; CHUNK];
            drive[..count].copy_from_slice(force);
            if struck[index] {drive.iter_mut().zip(&own[index]).for_each(|(drive, own)| *drive -= own)}
            let table = &model.bank[index];
            if moving {group.render::<true>(table, target, &drive[..count], &mut sums)}
            else {group.render::<false>(table, target, &drive[..count], &mut sums)}
            group.sounding = group.re.iter().chain(&group.im).any(|value| value.abs() > SILENCE);
            if !group.sounding {
                group.re.fill(0.0);
                group.im.fill(0.0);
            }
        }
        wet[..count].iter_mut().zip(&sums).for_each(|(wet, sums)| *wet += GAIN * (sums[0] + sums[1] + sums[2] + sums[3]));
    }
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    if value < target {(value + step).min(target)} else {(value - step).max(target)}
}

fn coefficients(table: &BankKey, openness: f32) -> [[f32; BANK_MODES]; 3] {
    [
        core::array::from_fn(|mode| table.turn_re[mode] + openness * table.lift_re[mode]),
        core::array::from_fn(|mode| table.turn_im[mode] + openness * table.lift_im[mode]),
        core::array::from_fn(|mode| table.drive[mode] * openness)
    ]
}

impl StringGroup {
    fn render<const MOVING: bool>(&mut self, table: &BankKey, target: f32, drive: &[f32], sums: &mut [[f32; 4]; CHUNK]) {
        let (mut re, mut im) = (self.re, self.im);
        let mut openness = self.openness;
        let mut coefficients = coefficients(table, openness);
        for (drive, sums) in drive.iter().zip(sums) {
            if MOVING {
                openness = approach(openness, target, TRANSITION);
                coefficients = self::coefficients(table, openness);
            }
            let [step_re, step_im, gains] = &coefficients;
            for mode in 0..BANK_MODES {
                let next = re[mode] + (re[mode] * step_re[mode] - im[mode] * step_im[mode] + gains[mode] * drive);
                im[mode] += re[mode] * step_im[mode] + im[mode] * step_re[mode];
                re[mode] = next;
            }
            for lane in 0..4 {sums[lane] += (re[lane] + re[lane + 4]) + (re[lane + 8] + re[lane + 12])}
        }
        self.openness = openness;
        self.re = re;
        self.im = im;
    }
}
