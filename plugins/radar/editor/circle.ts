import {add, edgeFrom, inside, mul, onCircle, Pattern, Point, pointsOf, trace} from "./geometry"

type Graphics = CanvasRenderingContext2D
type ToView = (p: Point) => Point

const Turn = 2.0 * Math.PI

export const strokePath = (graphics: Graphics, points: ReadonlyArray<Point>): void => {
    graphics.beginPath()
    points.forEach(({x, y}) => graphics.lineTo(x, y))
    graphics.stroke()
}

export const circle = (graphics: Graphics, {x, y}: Point, radius: number): void => {
    graphics.beginPath()
    graphics.arc(x, y, radius, 0.0, Turn)
}

export const strokeArc = (graphics: Graphics, {x, y}: Point, radius: number, from: number, length: number): void => {
    graphics.beginPath()
    graphics.arc(x, y, radius, (from - 0.25) * Turn, (from + length - 0.25) * Turn)
    graphics.stroke()
}

// the quarters of the loop on the edge, `size` pixels long
export const drawQuarters = (graphics: Graphics, center: Point, radius: number, size: number): void => {
    for (let quarter = 0; quarter < 4; quarter++) {
        strokePath(graphics, [radius - size, radius].map(distance => add(center, onCircle(quarter / 4, distance))))
    }
}

// the directions the ray just pointed in, fading behind it. `light` gives the colour of a strength from 0 to 1
export const drawSweep = (graphics: Graphics, {origin}: Pattern, phase: number, toView: ToView, light: (strength: number) => string): void => {
    const from = inside(origin, 0.98)
    const [slices, width] = [16, 0.004]
    for (let slice = 0; slice < slices; slice++) {
        const turns = phase - (slice + 1) * width
        graphics.beginPath()
        for (const p of [from, edgeFrom(from, onCircle(turns)), edgeFrom(from, onCircle(turns + width))]) {
            const {x, y} = toView(p)
            graphics.lineTo(x, y)
        }
        graphics.fillStyle = light(1.0 - slice / slices)
        graphics.fill()
    }
}

// each reflection dims the ray. Returns where it left the circle, null for a trapped one
export const drawRay = (graphics: Graphics, pattern: Pattern, phase: number, toView: ToView, light: (strength: number, escaped: boolean) => string): Point | null => {
    const {path, escaped} = trace(pattern, phase)
    const points = path.map(toView)
    points.slice(1).forEach((point, index) => {
        graphics.strokeStyle = light(0.9 * 0.8 ** index, escaped)
        strokePath(graphics, [points[index], point])
    })
    return escaped ? points[points.length - 1] : null
}

// the segments of a pattern around `center`, for the small pictures
export const drawPicture = (graphics: Graphics, {segments}: Pattern, center: Point, radius: number): void =>
    segments.forEach(segment => strokePath(graphics, pointsOf(segment, 16).map(p => add(center, mul(p, radius)))))
