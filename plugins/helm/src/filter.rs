use crate::curves::{tanh_4, Frames, BLOCK};
use crate::simd::F4;
use crate::voice::{Filter, Voice};

/// The filters of up to four voices side by side.
pub fn process(voices: &mut [Voice], audio: &mut [Frames], group: &[u8], steep: bool, fresh: bool, frames: usize) {
    let mut filters = [Filter {integrators: [0.0; 4], mix: [0.0; 3], mix_to: [0.0; 3], drive: 0.0, drive_to: 0.0, coefficients: [0.0; 3]}; 4];
    for (filter, &voice) in filters.iter_mut().zip(group) {
        *filter = voices[voice as usize].filter;
        if fresh || voices[voice as usize].started {
            filter.integrators = [0.0; 4];
            filter.mix = filter.mix_to;
            filter.drive = filter.drive_to;
        }
    }
    let lanes = |value: &dyn Fn(&Filter) -> f32| F4::from(core::array::from_fn(|lane| value(&filters[lane])));
    let part = F4::splat(1.0 / frames as f32);
    let mut mix: [F4; 3] = core::array::from_fn(|index| lanes(&|filter| filter.mix[index]));
    let mut drive = lanes(&|filter| filter.drive);
    let mix_steps: [F4; 3] = core::array::from_fn(|index| (lanes(&|filter| filter.mix_to[index]) - mix[index]) * part);
    let drive_step = (lanes(&|filter| filter.drive_to) - drive) * part;
    let [a_1, a_2, a_3]: [F4; 3] = core::array::from_fn(|index| lanes(&|filter| filter.coefficients[index]));
    let mut states: [F4; 4] = core::array::from_fn(|index| lanes(&|filter| filter.integrators[index]));
    let mut place = [0usize; 4];
    for (place, &voice) in place.iter_mut().zip(group) {*place = voice as usize}
    // a voice's four frames are a row, the voices of a frame a column
    let two = F4::splat(2.0);
    let step = |input: F4, mix: [F4; 3], first: &mut F4, second: &mut F4| {
        let rest = input - *second;
        let band = a_1 * *first + a_2 * rest;
        let low = *second + a_2 * *first + a_3 * rest;
        *first = two * band - *first;
        *second = two * low - *second;
        mix[0] * input + mix[1] * band + mix[2] * low
    };
    let mut at = 0;
    while at < frames {
        let mut rows = [F4::splat(0.0); 4];
        for (row, &voice) in rows.iter_mut().zip(&place).take(group.len()) {*row = F4::load(&audio[voice][at..at + 4])}
        let mut columns = F4::transpose(rows);
        for column in columns.iter_mut().take(frames - at) {
            for (mix, step) in mix.iter_mut().zip(mix_steps) {*mix = *mix + step}
            drive = drive + drive_step;
            let input = *column * drive;
            let [a, b, c, d] = &mut states;
            *column = if steep {
                let first = tanh_4(step(input, mix, a, b));
                step(first, mix, c, d)
            } else {
                step(tanh_4(input), mix, a, b)
            };
        }
        for (row, &voice) in F4::transpose(columns).into_iter().zip(&place).take(group.len()) {row.store(&mut audio[voice][at..at + 4])}
        at += 4;
    }
    debug_assert!(at <= BLOCK + 4);
    let states = states.map(F4::array);
    for (lane, &voice) in group.iter().enumerate() {
        let filter = &mut voices[voice as usize].filter;
        filter.integrators = core::array::from_fn(|index| states[index][lane]);
        filter.mix = filter.mix_to;
        filter.drive = filter.drive_to;
    }
}
