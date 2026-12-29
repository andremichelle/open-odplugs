//! Segments inside the unit circle and the ray they reflect: x to the right, y down.
//!
//! A ray starts at the pattern's origin, pointing at a phase (0 up, clockwise, 1 a full turn). It reflects off the
//! segments until it leaves the circle, and where it leaves is the position in the sample.

pub const MAX_SEGMENTS: usize = 96;
/// More, and the ray counts as trapped.
pub const MAX_BOUNCES: usize = 12;
const TAU: f64 = core::f64::consts::TAU;
// a ray that leaves a reflection does not hit the same point again
const EPSILON: f64 = 1.0e-5;
// the numbers of a pattern's text are ten-thousandths of the radius
const UNIT: f64 = 1.0e-4;
const LIMIT: i64 = 160_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vector {pub x: f64, pub y: f64}

impl Vector {
    pub const ZERO: Self = Self {x: 0.0, y: 0.0};

    const fn new(x: f64, y: f64) -> Self {Self {x, y}}
    fn add(self, other: Self) -> Self {Self::new(self.x + other.x, self.y + other.y)}
    fn sub(self, other: Self) -> Self {Self::new(self.x - other.x, self.y - other.y)}
    fn mul(self, scale: f64) -> Self {Self::new(self.x * scale, self.y * scale)}
    fn dot(self, other: Self) -> f64 {self.x * other.x + self.y * other.y}
    fn cross(self, other: Self) -> f64 {self.x * other.y - self.y * other.x}

    fn normalised(self) -> Self {
        let length = libm::sqrt(self.dot(self));
        if length > 0.0 {self.mul(1.0 / length)} else {self}
    }

    fn inside(self, radius: f64) -> Self {
        let length = libm::sqrt(self.dot(self));
        if length > radius {self.mul(radius / length)} else {self}
    }

    fn on_circle(turns: f64) -> Self {Self::new(libm::sin(turns * TAU), -libm::cos(turns * TAU))}

    fn turns(self) -> f64 {
        let turns = libm::atan2(self.x, -self.y) / TAU;
        if turns < 0.0 {turns + 1.0} else {turns}
    }
}

/// A reflecting segment, prepared for the ray.
#[derive(Clone, Copy)]
enum Segment {
    Line {a: Vector, chord: Vector, normal: Vector},
    /// The part of a circle on one side of its chord.
    Arc {a: Vector, chord: Vector, center: Vector, radius: f64, side: bool},
    /// The quadratic curve from `a` to `b` with its control point `c`.
    Curve {a: Vector, b: Vector, c: Vector}
}

struct Hit {distance: f64, normal: Vector}

impl Segment {
    fn line(a: Vector, b: Vector) -> Self {
        let chord = b.sub(a);
        Self::Line {a, chord, normal: Vector::new(-chord.y, chord.x).normalised()}
    }

    // its peak lies `bend` times half the chord beside the chord's middle
    fn arc(a: Vector, b: Vector, bend: f64) -> Self {
        let chord = b.sub(a);
        let peak = a.add(b).mul(0.5).add(Vector::new(chord.y, -chord.x).mul(0.5 * bend));
        let d = 2.0 * (a.x * (b.y - peak.y) + b.x * (peak.y - a.y) + peak.x * (a.y - b.y));
        if bend.abs() < 1.0e-4 || d.abs() < 1.0e-9 {return Self::line(a, b)}
        let (aa, bb, cc) = (a.dot(a), b.dot(b), peak.dot(peak));
        let center = Vector::new(
            (aa * (b.y - peak.y) + bb * (peak.y - a.y) + cc * (a.y - b.y)) / d,
            (aa * (peak.x - b.x) + bb * (a.x - peak.x) + cc * (b.x - a.x)) / d);
        let radius = libm::sqrt(a.sub(center).dot(a.sub(center)));
        Self::Arc {a, chord, center, radius, side: chord.cross(peak.sub(a)) > 0.0}
    }

    fn hit(&self, origin: Vector, direction: Vector) -> Option<Hit> {
        match *self {
            Self::Line {a, chord, normal} => {
                let denominator = direction.cross(chord);
                if denominator.abs() < 1.0e-12 {return None}
                let way = a.sub(origin);
                let distance = way.cross(chord) / denominator;
                let place = way.cross(direction) / denominator;
                (distance > EPSILON && (0.0..=1.0).contains(&place)).then_some(Hit {distance, normal})
            }
            Self::Arc {a, chord, center, radius, side} => {
                let way = origin.sub(center);
                let half = way.dot(direction);
                let discriminant = half * half - (way.dot(way) - radius * radius);
                if discriminant < 0.0 {return None}
                let root = libm::sqrt(discriminant);
                [-half - root, -half + root].into_iter().filter(|&distance| distance > EPSILON).find_map(|distance| {
                    let point = origin.add(direction.mul(distance));
                    ((chord.cross(point.sub(a)) > 0.0) == side)
                        .then(|| Hit {distance, normal: point.sub(center).mul(1.0 / radius)})
                })
            }
            Self::Curve {a, b, c} => {
                // the curve's distance across the ray, a quadratic
                let across = Vector::new(-direction.y, direction.x);
                let (qa, qb, qc) = (across.dot(a.sub(c.mul(2.0)).add(b)), across.dot(c.sub(a).mul(2.0)), across.dot(a.sub(origin)));
                let roots = if qa.abs() < 1.0e-12 {
                    [if qb.abs() > 1.0e-12 {-qc / qb} else {f64::NAN}, f64::NAN]
                } else {
                    let discriminant = qb * qb - 4.0 * qa * qc;
                    let root = if discriminant >= 0.0 {libm::sqrt(discriminant)} else {f64::NAN};
                    [(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)]
                };
                let mut nearest: Option<Hit> = None;
                for t in roots.into_iter().filter(|t| (0.0..=1.0).contains(t)) {
                    let point = a.mul((1.0 - t) * (1.0 - t)).add(c.mul(2.0 * t * (1.0 - t))).add(b.mul(t * t));
                    let distance = direction.dot(point.sub(origin));
                    let tangent = c.sub(a).mul(1.0 - t).add(b.sub(c).mul(t));
                    let nearer = nearest.as_ref().is_none_or(|nearest| distance < nearest.distance);
                    if distance > EPSILON && tangent.dot(tangent) >= 1.0e-18 && nearer {
                        nearest = Some(Hit {distance, normal: Vector::new(-tangent.y, tangent.x).normalised()});
                    }
                }
                nearest
            }
        }
    }
}

/// The segments of a pattern and the origin of its ray. All zeros is the empty pattern.
pub struct Pattern {
    origin: Vector,
    count: usize,
    segments: [Segment; MAX_SEGMENTS]
}

impl Pattern {
    /// Takes the text of a field: `x y` of the origin, then for each segment a semicolon and `l ax ay bx by`,
    /// `a ax ay bx by bend` or `c ax ay bx by cx cy`, whole numbers in ten-thousandths of the radius. A text with an
    /// error, and one with too many segments, gives the empty pattern.
    pub fn read(&mut self, text: &str) {
        self.origin = Vector::ZERO;
        self.count = 0;
        if !text.is_empty() && self.parse(text).is_none() {
            self.origin = Vector::ZERO;
            self.count = 0;
        }
    }

    fn parse(&mut self, text: &str) -> Option<()> {
        let mut parts = text.split(';');
        let [x, y, ..] = numbers(parts.next()?, 2)?;
        self.origin = Vector::new(x, y).inside(0.98);
        for part in parts {
            let kind = *part.as_bytes().first()?;
            let rest = part.get(1..)?;
            let [ax, ay, bx, by, cx, cy] = numbers(rest, match kind {b'l' => 4, b'a' => 5, b'c' => 6, _ => return None})?;
            let (a, b) = (Vector::new(ax, ay).inside(1.0), Vector::new(bx, by).inside(1.0));
            *self.segments.get_mut(self.count)? = match kind {
                b'l' => Segment::line(a, b),
                b'a' => Segment::arc(a, b, cx),
                _ => Segment::Curve {a, b, c: Vector::new(cx, cy)}
            };
            self.count += 1;
        }
        Some(())
    }

    /// Where the ray of a phase leaves the circle, in turns, `None` when it is trapped.
    pub fn trace(&self, phase: f64) -> Option<f64> {
        let mut origin = self.origin;
        let mut direction = Vector::on_circle(phase);
        for _ in 0..=MAX_BOUNCES {
            // the edge of the circle, unless a segment is nearer
            let along = origin.dot(direction);
            let mut nearest = -along + libm::sqrt((along * along - (origin.dot(origin) - 1.0)).max(0.0));
            let mut normal = None;
            for segment in &self.segments[..self.count] {
                if let Some(hit) = segment.hit(origin, direction).filter(|hit| hit.distance < nearest) {
                    nearest = hit.distance;
                    normal = Some(hit.normal);
                }
            }
            origin = origin.add(direction.mul(nearest));
            let Some(normal) = normal else {return Some(origin.turns())};
            direction = direction.sub(normal.mul(2.0 * direction.dot(normal))).normalised();
        }
        None
    }
}

// exactly `count` numbers between spaces
fn numbers(text: &str, count: usize) -> Option<[f64; 6]> {
    let mut values = [0.0; 6];
    let mut found = 0;
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        if found == count {return None}
        let value: i64 = word.parse().ok()?;
        if value.abs() > LIMIT {return None}
        values[found] = value as f64 * UNIT;
        found += 1;
    }
    (found == count).then_some(values)
}
