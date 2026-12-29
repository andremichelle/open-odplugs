import {int, Nullable} from "@opendaw/lib-std"

// The segments of a pattern inside the unit circle and the ray they reflect, as the DSP computes them (src/geometry.rs)
export type Point = {readonly x: number, readonly y: number}
export type Shape = "line" | "arc" | "curve"
// an arc's peak lies `bend` times half the chord beside the chord's middle, `c` is a curve's control point
export type Segment = {readonly shape: Shape, readonly a: Point, readonly b: Point, readonly c: Point, readonly bend: number}
export type Pattern = {readonly origin: Point, readonly segments: ReadonlyArray<Segment>}
export type Trace = {readonly path: ReadonlyArray<Point>, readonly escaped: boolean}

type Circle = {readonly center: Point, readonly radius: number}
type Hit = {readonly distance: number, readonly normal: Point}

export const MaxSegments = 96
export const Center: Point = {x: 0.0, y: 0.0}
export const EmptyPattern: Pattern = {origin: Center, segments: []}
const Turn = 2.0 * Math.PI
const MaxBounces = 12
const Epsilon = 1.0e-5
const Unit = 10000.0

export const add = (p: Point, q: Point): Point => ({x: p.x + q.x, y: p.y + q.y})
export const sub = (p: Point, q: Point): Point => ({x: p.x - q.x, y: p.y - q.y})
export const mul = (p: Point, scale: number): Point => ({x: p.x * scale, y: p.y * scale})
export const length = (p: Point): number => Math.hypot(p.x, p.y)
const dot = (p: Point, q: Point): number => p.x * q.x + p.y * q.y
const cross = (p: Point, q: Point): number => p.x * q.y - p.y * q.x
const normalised = (p: Point): Point => length(p) > 0.0 ? mul(p, 1.0 / length(p)) : p
const middle = ({a, b}: Segment): Point => mul(add(a, b), 0.5)

export const onCircle = (turns: number, radius: number = 1.0): Point => ({x: Math.sin(turns * Turn) * radius, y: -Math.cos(turns * Turn) * radius})
export const turnsOf = ({x, y}: Point): number => {
    const turns = Math.atan2(x, -y) / Turn
    return turns < 0.0 ? turns + 1.0 : turns
}
export const inside = (p: Point, radius: number = 1.0): Point => length(p) > radius ? mul(p, radius / length(p)) : p

// the handle that bends an arc or a curve
export const peakOf = (segment: Segment): Point => {
    if (segment.shape === "curve") {return add(mul(middle(segment), 0.5), mul(segment.c, 0.5))}
    const chord = sub(segment.b, segment.a)
    return add(middle(segment), mul({x: chord.y, y: -chord.x}, 0.5 * segment.bend))
}
export const withPeak = (segment: Segment, peak: Point): Segment => {
    if (segment.shape === "curve") {return {...segment, c: sub(mul(peak, 2.0), middle(segment))}}
    const chord = sub(segment.b, segment.a)
    const square = dot(chord, chord)
    if (square <= 1.0e-8) {return segment}
    const way = sub(peak, middle(segment))
    return {...segment, bend: Math.max(-4.0, Math.min(4.0, 2.0 * (chord.y * way.x - chord.x * way.y) / square))}
}

const circleOf = (segment: Segment): Nullable<Circle> => {
    if (segment.shape !== "arc" || Math.abs(segment.bend) < 1.0e-4) {return null}
    const {a, b} = segment
    const c = peakOf(segment)
    const d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y))
    if (Math.abs(d) < 1.0e-9) {return null}
    const [aa, bb, cc] = [dot(a, a), dot(b, b), dot(c, c)]
    const center = {
        x: (aa * (b.y - c.y) + bb * (c.y - a.y) + cc * (a.y - b.y)) / d,
        y: (aa * (c.x - b.x) + bb * (a.x - c.x) + cc * (b.x - a.x)) / d
    }
    return {center, radius: length(sub(a, center))}
}

const hitLine = ({a, b}: Segment, origin: Point, direction: Point): Nullable<Hit> => {
    const chord = sub(b, a)
    const denominator = cross(direction, chord)
    if (Math.abs(denominator) < 1.0e-12) {return null}
    const way = sub(a, origin)
    const distance = cross(way, chord) / denominator
    const place = cross(way, direction) / denominator
    return distance <= Epsilon || place < 0.0 || place > 1.0 ? null : {distance, normal: normalised({x: -chord.y, y: chord.x})}
}

const hitArc = (segment: Segment, {center, radius}: Circle, origin: Point, direction: Point): Nullable<Hit> => {
    const {a, b} = segment
    const chord = sub(b, a)
    const side = cross(chord, sub(peakOf(segment), a)) > 0.0
    const way = sub(origin, center)
    const half = dot(way, direction)
    const discriminant = half * half - (dot(way, way) - radius * radius)
    if (discriminant < 0.0) {return null}
    for (const distance of [-half - Math.sqrt(discriminant), -half + Math.sqrt(discriminant)]) {
        const point = add(origin, mul(direction, distance))
        if (distance > Epsilon && cross(chord, sub(point, a)) > 0.0 === side) {
            return {distance, normal: mul(sub(point, center), 1.0 / radius)}
        }
    }
    return null
}

const pointAt = ({a, b, c}: Segment, t: number): Point =>
    add(add(mul(a, (1.0 - t) * (1.0 - t)), mul(c, 2.0 * t * (1.0 - t))), mul(b, t * t))

const hitCurve = (segment: Segment, origin: Point, direction: Point): Nullable<Hit> => {
    const {a, b, c} = segment
    const across = {x: -direction.y, y: direction.x}
    const qa = dot(across, add(sub(a, mul(c, 2.0)), b))
    const qb = dot(across, mul(sub(c, a), 2.0))
    const qc = dot(across, sub(a, origin))
    // no root gives NaN, which no comparison accepts
    const root = Math.sqrt(qb * qb - 4.0 * qa * qc)
    const roots = Math.abs(qa) < 1.0e-12 ? [-qc / qb] : [(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)]
    return roots.filter(t => t >= 0.0 && t <= 1.0).reduce((nearest: Nullable<Hit>, t) => {
        const distance = dot(direction, sub(pointAt(segment, t), origin))
        const tangent = add(mul(sub(c, a), 1.0 - t), mul(sub(b, c), t))
        const counts = distance > Epsilon && dot(tangent, tangent) >= 1.0e-18 && (nearest === null || distance < nearest.distance)
        return counts ? {distance, normal: normalised({x: -tangent.y, y: tangent.x})} : nearest
    }, null)
}

const hit = (segment: Segment, origin: Point, direction: Point): Nullable<Hit> => {
    if (segment.shape === "curve") {return hitCurve(segment, origin, direction)}
    const circle = circleOf(segment)
    return circle === null ? hitLine(segment, origin, direction) : hitArc(segment, circle, origin, direction)
}

export const edgeFrom = (origin: Point, direction: Point): Point => {
    const along = dot(origin, direction)
    return add(origin, mul(direction, -along + Math.sqrt(Math.max(0.0, along * along - (dot(origin, origin) - 1.0)))))
}

// every point the ray of a phase touches, the last one on the circle unless it is trapped
export const trace = ({origin, segments}: Pattern, phase: number): Trace => {
    const path = [inside(origin, 0.98)]
    let direction = onCircle(phase)
    for (let bounce = 0; bounce <= MaxBounces; bounce++) {
        const from = path[path.length - 1]
        const edge = edgeFrom(from, direction)
        const nearest = segments.reduce((nearest: Hit, segment) => {
            const next = hit(segment, from, direction)
            return next !== null && next.distance < nearest.distance ? next : nearest
        }, {distance: length(sub(edge, from)), normal: Center})
        path.push(add(from, mul(direction, nearest.distance)))
        if (nearest.normal === Center) {return {path, escaped: true}}
        direction = normalised(sub(direction, mul(nearest.normal, 2.0 * dot(direction, nearest.normal))))
    }
    return {path, escaped: false}
}

// points along a segment, for drawing and for finding it under the pointer
export const pointsOf = (segment: Segment, steps: int = 48): ReadonlyArray<Point> => {
    if (segment.shape === "curve") {return Array.from({length: steps + 1}, (_, index) => pointAt(segment, index / steps))}
    const circle = circleOf(segment)
    if (circle === null) {return [segment.a, segment.b]}
    const {center, radius} = circle
    const angleOf = (p: Point): number => Math.atan2(p.y - center.y, p.x - center.x)
    const wrap = (angle: number): number => angle - Turn * Math.floor(angle / Turn)
    // from a to b on the way that passes the peak
    const start = angleOf(segment.a)
    const sweep = wrap(angleOf(segment.b) - start)
    const way = wrap(angleOf(peakOf(segment)) - start) < sweep ? sweep : sweep - Turn
    return Array.from({length: steps + 1}, (_, index) => {
        const angle = start + way * index / steps
        return {x: center.x + Math.cos(angle) * radius, y: center.y + Math.sin(angle) * radius}
    })
}

export const distanceTo = (segment: Segment, p: Point): number => {
    const points = pointsOf(segment, 64)
    return points.slice(1).reduce((nearest, next, index) => {
        const from = points[index]
        const way = sub(next, from)
        const square = dot(way, way)
        const t = square > 0.0 ? Math.max(0.0, Math.min(1.0, dot(sub(p, from), way) / square)) : 0.0
        return Math.min(nearest, length(sub(p, add(from, mul(way, t)))))
    }, Number.POSITIVE_INFINITY)
}

export const rotation = (turns: number) => (p: Point): Point => {
    const [cos, sin] = [Math.cos(turns * Turn), Math.sin(turns * Turn)]
    return {x: p.x * cos - p.y * sin, y: p.x * sin + p.y * cos}
}

// a mirror turns the bulge of an arc to the other side
export const mapped = (segment: Segment, map: (p: Point) => Point, mirrors: boolean): Segment => ({
    ...segment, a: inside(map(segment.a)), b: inside(map(segment.b)), c: map(segment.c), bend: mirrors ? -segment.bend : segment.bend
})

// --- the text of a pattern's field: src/geometry.rs reads the same ---

const write = (...values: ReadonlyArray<number>): string => values.map(value => String(Math.round(value * Unit))).join(" ")

export const toText = ({origin, segments}: Pattern): string => {
    const head = write(origin.x, origin.y)
    // the empty pattern is the empty text
    return segments.length === 0 && head.replaceAll("-", "") === "0 0" ? "" : [head, ...segments.map(({shape, a, b, c, bend}) =>
        shape === "line" ? `l ${write(a.x, a.y, b.x, b.y)}`
            : shape === "arc" ? `a ${write(a.x, a.y, b.x, b.y, bend)}`
                : `c ${write(a.x, a.y, b.x, b.y, c.x, c.y)}`)].join(";")
}

export const fromText = (text: string): Pattern => {
    if (text === "") {return EmptyPattern}
    const [head, ...parts] = text.split(";")
    const numbers = (text: string): ReadonlyArray<number> => text.trim().split(/ +/).map(word => Number(word) / Unit)
    const [x, y] = numbers(head)
    const segments = parts.map((part): Segment => {
        const [ax, ay, bx, by, cx = 0.0, cy = 0.0] = numbers(part.slice(1))
        const [a, b] = [inside({x: ax, y: ay}), inside({x: bx, y: by})]
        switch (part[0]) {
            case "a": return {shape: "arc", a, b, c: a, bend: cx}
            case "c": return {shape: "curve", a, b, c: {x: cx, y: cy}, bend: 0.0}
            default: return {shape: "line", a, b, c: a, bend: 0.0}
        }
    })
    const valid = [x, y, ...segments.flatMap(({a, b, c, bend}) => [a.x, a.y, b.x, b.y, c.x, c.y, bend])].every(Number.isFinite)
    return valid && segments.length <= MaxSegments ? {origin: inside({x, y}, 0.98), segments} : EmptyPattern
}
