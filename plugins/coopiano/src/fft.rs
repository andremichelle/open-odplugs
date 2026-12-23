use crate::layout::{Model, FFT_MAX};

// forward transform of re.len() points in place, not normalized
pub fn forward(model: &Model, re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    if im.len() != n || !n.is_power_of_two() || n > FFT_MAX {return}
    let shift = usize::BITS - n.trailing_zeros();
    for index in 1..n {
        let reversed = index.reverse_bits() >> shift;
        if index < reversed {
            re.swap(index, reversed);
            im.swap(index, reversed);
        }
    }
    let mut half = 1;
    while half < n {
        let (twiddle_re, twiddle_im) = (&model.twiddle_re[half..2 * half], &model.twiddle_im[half..2 * half]);
        for (re, im) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
            let (low_re, high_re) = re.split_at_mut(half);
            let (low_im, high_im) = im.split_at_mut(half);
            let twiddles = twiddle_re.iter().zip(twiddle_im);
            let low = low_re.iter_mut().zip(low_im.iter_mut());
            let high = high_re.iter_mut().zip(high_im.iter_mut());
            for (((low_re, low_im), (high_re, high_im)), (cosine, sine)) in low.zip(high).zip(twiddles) {
                let (a, b) = (*high_re * cosine - *high_im * sine, *high_re * sine + *high_im * cosine);
                (*high_re, *high_im) = (*low_re - a, *low_im - b);
                *low_re += a;
                *low_im += b;
            }
        }
        half *= 2;
    }
}

// two real signals from the spectra of both, `left` + i `right`. The halves of the output swap their roles:
// the inverse of z is the forward transform of z with re and im swapped, the result swapped again.
pub fn inverse(model: &Model, left: [&[f32]; 2], right: [&[f32]; 2], re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let half = n / 2;
    for bin in 0..=half {
        re[bin] = left[0][bin] - right[1][bin];
        im[bin] = left[1][bin] + right[0][bin];
    }
    for bin in 1..half {
        re[n - bin] = left[0][bin] + right[1][bin];
        im[n - bin] = right[0][bin] - left[1][bin];
    }
    forward(model, im, re);
}

pub fn accumulate<const N: usize>(input: [&[f32; N]; 2], response: [&[f32; N]; 2], output: [&mut [f32; N]; 2]) {
    let [input_re, input_im] = input;
    let [response_re, response_im] = response;
    let [output_re, output_im] = output;
    for bin in 0..N {
        output_re[bin] += input_re[bin] * response_re[bin] - input_im[bin] * response_im[bin];
        output_im[bin] += input_re[bin] * response_im[bin] + input_im[bin] * response_re[bin];
    }
}
