use std::f64::consts::PI;

pub type Complex = (f64, f64);

pub fn mul(a: Complex, b: Complex) -> Complex {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

pub fn exp(value: Complex) -> Complex {
    let radius = value.0.exp();
    (radius * value.1.cos(), radius * value.1.sin())
}

pub fn fft(values: &mut [Complex], inverse: bool) {
    let n = values.len();
    let mut reversed = 0;
    for index in 1..n {
        let mut bit = n >> 1;
        while reversed & bit != 0 {
            reversed ^= bit;
            bit >>= 1;
        }
        reversed ^= bit;
        if index < reversed {values.swap(index, reversed)}
    }
    let sign = if inverse {1.0} else {-1.0};
    let table: Vec<Complex> = (0..n / 2).map(|index| {
        let angle = sign * 2.0 * PI * index as f64 / n as f64;
        (angle.cos(), angle.sin())
    }).collect();
    let mut half = 1;
    while half < n {
        let stride = n / (2 * half);
        for block in values.chunks_exact_mut(2 * half) {
            let (low, high) = block.split_at_mut(half);
            for index in 0..half {
                let (x, y) = (low[index], mul(high[index], table[index * stride]));
                low[index] = (x.0 + y.0, x.1 + y.1);
                high[index] = (x.0 - y.0, x.1 - y.1);
            }
        }
        half *= 2;
    }
    if inverse {
        for value in values {
            value.0 /= n as f64;
            value.1 /= n as f64;
        }
    }
}
