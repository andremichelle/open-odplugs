//! The ray, the search for the best place and the text of a pattern.
use opendaw_radar::geometry::Pattern;
use opendaw_radar::heads::{fit, read, BLOCK};

fn pattern(text: &str) -> Box<Pattern> {
    // SAFETY: all zeros is the empty pattern
    let mut pattern: Box<Pattern> = unsafe { Box::new_zeroed().assume_init() };
    pattern.read(text);
    pattern
}

fn close(value: Option<f64>, expected: f64) {
    let value = value.expect("trapped");
    assert!((value - expected).abs() < 1.0e-6, "{value} is not {expected}");
}

// the original's interpolation and search, one value at a time
fn hermite(plane: &[f32], position: f64) -> f32 {
    let index = position.floor();
    let t = (position - index) as f32;
    let at = |offset: i64| plane[(index as i64 + offset).rem_euclid(plane.len() as i64) as usize];
    let (y0, y1, y2, y3) = (at(-1), at(0), at(1), at(2));
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + y1
}

fn error(plane: &[f32], audible: f64, position: f64, step: f64) -> f32 {
    (0..32).map(|point| {
        let way = point as f64 * 4.0 * step;
        (hermite(plane, audible + way) - hermite(plane, position + way)).powi(2)
    }).sum()
}

fn noise(count: usize) -> Vec<f32> {
    let mut seed = 1u64;
    (0..count).map(|_| {
        seed = seed * 16807 % 2147483647;
        seed as f32 / 1073741824.0 - 1.0
    }).collect()
}

#[test]
fn an_empty_pattern_plays_straight_through() {
    let pattern = pattern("");
    for step in 0..1000 {close(pattern.trace(step as f64 / 1000.0), step as f64 / 1000.0)}
}

#[test]
fn segments_reflect() {
    // a level wall above the center sends the ray back down, at the same angle to the side
    for text in ["0 0;l -9000 -3000 9000 -3000", "0 0;c -9000 -3000 9000 -3000 0 -3000", "0 0;a -9000 -3000 9000 -3000 0"] {
        let pattern = pattern(text);
        close(pattern.trace(0.0), 0.5);
        close(pattern.trace(0.25), 0.25);
        let (left, right) = (pattern.trace(0.95).unwrap(), pattern.trace(0.05).unwrap());
        assert!((left + right - 1.0).abs() < 1.0e-6 && right > 0.25 && right < 0.5);
    }
    // from its middle a circle's arc sends every ray back through the center
    close(pattern("0 0;a -5000 0 5000 0 10000").trace(0.05), 0.55);
}

#[test]
fn a_closed_shape_traps_the_ray() {
    let pattern = pattern("0 0;l -3000 -3000 3000 -3000;l 3000 -3000 3000 3000;l 3000 3000 -3000 3000;l -3000 3000 -3000 -3000");
    assert_eq!(pattern.trace(0.0), None);
}

#[test]
fn a_text_with_an_error_is_empty() {
    let many = "0 0".to_string() + &";l 0 0 1000 1000".repeat(97);
    for text in ["", "0", "0 0 0", "0 0;", "0 0;x 1 2 3 4", "0 0;l 1 2 3", "0 0;l 1 2 3 4 5", "0 0;a 1 2 3 four 5", "0 0;l 1 2 3 999999999", "0 0;ä", &many] {
        let pattern = pattern(text);
        for step in 0..8 {close(pattern.trace(step as f64 / 8.0), step as f64 / 8.0)}
    }
}

#[test]
fn the_best_place_is_the_originals() {
    for count in [1, 3, 7, 40, 700, 20000] {
        let plane = noise(count);
        for (audible, position, step) in [(0.0, 0.0, 1.0), (0.37, 0.99, 1.7), (0.5, 0.01, 0.3), (0.9, 0.5, 4.0), (0.2, 0.2001, 1.0)] {
            let (audible, position) = (audible * count as f64, position * count as f64);
            let range = (count / 8).min(256) as i32;
            let best = (0..=range).map(|place| place * 2 - range)
                .map(|offset| error(&plane, audible, position + offset as f64, step)).fold(f32::MAX, f32::min);
            let offset = fit(&plane, audible, position, step);
            assert!(offset.abs() <= range as f64);
            let found = error(&plane, audible, position + offset, step);
            assert!(found <= best + 1.0e-4, "{found} instead of {best} for {count} frames");
        }
    }
}

#[test]
fn reading_loops_the_sample() {
    for count in [1, 3, 5, 200, 9000] {
        let left = noise(count);
        let right: Vec<f32> = left.iter().map(|value| value * 0.5).collect();
        for (start, step) in [(0.0, 1.0), (0.999, 0.7), (0.5, 3.3), (0.99, 40.0)] {
            let start = start * count as f64;
            let (mut to_left, mut to_right) = ([0.0; BLOCK + 4], [0.0; BLOCK + 4]);
            read(&left, &right, start, step, &[1.0; BLOCK + 4], BLOCK, &mut to_left, &mut to_right);
            for frame in 0..BLOCK {
                let expected = hermite(&left, start + step * frame as f64);
                assert!((to_left[frame] - expected).abs() < 1.0e-4 && (to_right[frame] - expected * 0.5).abs() < 1.0e-4);
            }
        }
    }
}
