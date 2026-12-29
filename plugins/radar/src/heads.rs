//! Reads the looping sample: a stretch of it for a read head, and the place where two heads fit best.
use crate::simd::{Stored, F4};

pub const BLOCK: usize = 128;
/// A block with room for a last group of four.
pub type Frames = [f32; BLOCK + 4];

const ONE: f64 = 4294967296.0;
// two places are compared at this many points, four frames of the output apart
const POINTS: usize = 32;
const STRIDE: f64 = 4.0;
// as many frames of the sample the best place is looked for on either side, every second one
const RANGE: usize = 256;
const PLACES: usize = RANGE + 1;

// the weights of four neighbours at `t` between the middle two
#[inline(always)]
fn weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [-0.5 * t + t2 - 0.5 * t3, 1.0 - 2.5 * t2 + 1.5 * t3, 0.5 * t + 2.0 * t2 - 1.5 * t3, -0.5 * t2 + 0.5 * t3]
}

fn at<T: Stored>(plane: &[T], position: f64) -> f32 {
    let whole = libm::floor(position);
    let count = plane.len() as i64;
    let [a, b, c, d] = weights((position - whole) as f32);
    let value = |offset: i64| plane[(whole as i64 + offset).rem_euclid(count) as usize].to_f32();
    value(-1) * a + value(0) * b + value(1) * c + value(2) * d
}

/// Adds `frames` of both planes from `position` on, `step` apart, each at its level. The same plane twice is read once.
#[allow(clippy::too_many_arguments)]
pub fn read<T: Stored>(left: &[T], right: &[T], position: f64, step: f64, levels: &Frames, frames: usize,
                       to_left: &mut Frames, to_right: &mut Frames) {
    let count = left.len() as i64;
    let stereo = !core::ptr::eq(left, right);
    let begin = (position * ONE) as i64;
    let step = (step * ONE) as i64;
    let last = begin + step * frames as i64;
    // the last four may read past the end, a clamped index keeps them in
    let inside = begin >> 32 >= 1 && (last >> 32) + 3 < count;
    for frame in (0..frames).step_by(4) {
        let places: [i64; 4] = core::array::from_fn(|lane| begin + step * (frame + lane) as i64);
        let t = F4::fractions(places.map(|place| place as u32));
        let curve = |plane: &[T]| {
            let [y0, y1, y2, y3] = F4::transpose(places.map(|place| {
                let index = (place >> 32) - 1;
                if inside {
                    let index = index.clamp(0, count - 4) as usize;
                    return T::four(&plane[index..index + 4])
                }
                F4::from(core::array::from_fn(|offset| plane[(index + offset as i64).rem_euclid(count) as usize].to_f32()))
            }));
            let half = F4::splat(0.5);
            let c1 = y2.sub(y0).mul(half);
            let c2 = y0.sub(y1.mul(F4::splat(2.5))).add(y2.add(y2)).sub(y3.mul(half));
            let c3 = y3.sub(y0).mul(half).add(y1.sub(y2).mul(F4::splat(1.5)));
            c3.mul(t).add(c2).mul(t).add(c1).mul(t).add(y1)
        };
        let level = F4::load(&levels[frame..]);
        let value = curve(left);
        F4::load(&to_left[frame..]).add(value.mul(level)).store(&mut to_left[frame..]);
        let value = if stereo {curve(right)} else {value};
        F4::load(&to_right[frame..]).add(value.mul(level)).store(&mut to_right[frame..]);
    }
}

/// The offset from `position` where the sample goes on most like at `audible`, so that a fade between both does not comb.
pub fn fit<T: Stored>(plane: &[T], audible: f64, position: f64, step: f64) -> f64 {
    let count = plane.len();
    let range = (count / 8).min(RANGE);
    let places = range + 1;
    let mut errors = [0.0f32; PLACES + 3];
    let mut window = [0.0f32; 2 * PLACES + 16];
    for point in 0..POINTS {
        let way = point as f64 * STRIDE * step;
        let expected = F4::splat(at(plane, audible + way));
        let first = position + way - range as f64;
        let whole = libm::floor(first);
        let [a, b, c, d] = weights((first - whole) as f32).map(F4::splat);
        // the frames that all places read at this point, one after the other
        let from = (whole as i64 - 1).rem_euclid(count as i64) as usize;
        let length = (places + 3) / 4 * 8 + 8;
        if from + length <= count {
            for (target, source) in window[..length].chunks_exact_mut(4).zip(plane[from..from + length].chunks_exact(4)) {
                T::four(source).store(target);
            }
        } else {
            let mut index = from;
            for value in window[..length].iter_mut() {
                *value = plane[index].to_f32();
                index += 1;
                if index == count {index = 0}
            }
        }
        for group in 0..places.div_ceil(4) {
            let at = group * 8;
            let [y0, y1] = F4::halves(F4::load(&window[at..]), F4::load(&window[at + 4..]));
            let [y2, y3] = F4::halves(F4::load(&window[at + 2..]), F4::load(&window[at + 6..]));
            let error = y0.mul(a).add(y1.mul(b)).add(y2.mul(c)).add(y3.mul(d)).sub(expected);
            let sum = F4::load(&errors[group * 4..]).add(error.mul(error));
            sum.store(&mut errors[group * 4..]);
        }
    }
    let mut best = 0;
    for place in 1..places {if errors[place] < errors[best] {best = place}}
    best as f64 * 2.0 - range as f64
}
