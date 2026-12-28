// The upper panel of the TB-303, drawn from the measurements of ro-mono-303 (docs/panel.json, plugin/HardwareView.cpp).
// Everything is in millimetres of the real panel, the origin is the corner of the part shown here.

import {PatternCount} from "./shared"

export const Width = 142.0
export const Height = 62.5

export type Point = Readonly<{ x: number, y: number }>
export type Dial = Readonly<{ field: string, x: number, y: number, large: boolean }>

const Pitch = 22.46
const strip = (field: string, index: number): Dial => ({field, x: 15.03 + index * Pitch, y: 14.42, large: false})

export const Dials: ReadonlyArray<Dial> = [
    ...["tuning", "cutoff", "resonance", "envMod", "decay", "accent"].map(strip),
    {field: "volume", x: 121.5, y: 48.4, large: true}
]
export const Switch = {x: 9.0, y: 33.6, width: 22.0, height: 12.4} as const // the slide switch with its two waveforms
export const PatternSwitch: Point = {x: 63.5, y: 48.0}
export const EditorKey = {x: 87.5, y: 41.8, width: 12.4, height: 6.4} as const // opens the whole machine
export const Lamps: ReadonlyArray<Point & { label: string }> = [
    {x: 9.5, y: 53.6, label: "GATE"}, {x: 20.0, y: 53.6, label: "ACCENT"}, {x: 30.5, y: 53.6, label: "SLIDE"}
]
export const KnobReach = 7.4 // half the side of the canvas a knob turns on
export const LargeKnobReach = 10.8

export const Ink = "#1e1e20"
export const Paper = "#ececea"
const Lift = 0.55 // the tops lean up the panel, seen from in front
const StripLabels: ReadonlyArray<readonly [string, number]> = [ // with their widths on the panel
    ["TUNING", 9.76], ["CUT OFF FREQ", 19.7], ["RESONANCE", 16.58], ["ENV MOD", 12.34], ["DECAY", 8.3], ["ACCENT", 10.68]
]

/** the switch's angle at pattern `value`, 0 is OFF */
export const patternAngle = (value: number): number => (value / PatternCount - 0.5) * Math.PI * 4.0 / 3.0

/** the middle of the label of `value` around a pattern switch */
export const patternLabelAt = ({x, y}: Point, value: number): Point => {
    const angle = patternAngle(value)
    return {x: x + 14.9 * Math.sin(angle), y: y - 14.6 * Math.cos(angle)}
}

export const linear = (g: CanvasRenderingContext2D, from: Point, to: Point, stops: ReadonlyArray<string>): CanvasGradient => {
    const gradient = g.createLinearGradient(from.x, from.y, to.x, to.y)
    stops.forEach((color, index) => gradient.addColorStop(index / (stops.length - 1), color))
    return gradient
}

export const disc = (g: CanvasRenderingContext2D, x: number, y: number, radius: number): void => {
    g.beginPath()
    g.arc(x, y, radius, 0.0, Math.PI * 2.0)
}

const font = (capHeight: number, bold: boolean): string => `${bold ? 700 : 500} ${capHeight / 0.717}px "Helvetica Neue", Helvetica, Arial, sans-serif`

// all legends share one stretch, as on the panel: the measured widths against those of the font at hand
export const legendStretch = (g: CanvasRenderingContext2D): number => {
    g.font = font(1.93, false)
    const ratios = StripLabels.map(([text, width]) => width / g.measureText(text).width).sort((a, b) => a - b)
    return Math.min(1.25, Math.max(0.78, ratios[ratios.length >> 1]))
}

export const legend = (g: CanvasRenderingContext2D, text: string, x: number, y: number, capHeight: number,
                stretch: number, color: string = Ink, bold: boolean = false, maxWidth: number = Number.POSITIVE_INFINITY): void => {
    g.save()
    g.translate(x, y + capHeight * 0.5)
    g.font = font(capHeight, bold)
    g.scale(Math.min(stretch, maxWidth / g.measureText(text).width), 1.0)
    g.textAlign = "center"
    g.fillStyle = color
    g.fillText(text, 0.0, 0.0)
    g.restore()
}

export const ticks = (g: CanvasRenderingContext2D, {x, y, large}: Dial): void => {
    const count = large ? 20 : 10
    g.strokeStyle = Ink
    g.lineWidth = large ? 0.45 : 0.4
    g.beginPath()
    for (let index = 0; index <= count; index++) {
        if (!large && index === 5) {continue} // the square marker
        const angle = (index / count - 0.5) * Math.PI * 5.0 / 3.0
        const [inner, outer] = large ? [12.8, index % 2 === 0 ? 14.83 : 13.72] : [8.66, 10.41]
        g.moveTo(x + inner * Math.sin(angle), y - inner * Math.cos(angle))
        g.lineTo(x + outer * Math.sin(angle), y - outer * Math.cos(angle))
    }
    g.stroke()
}

/** white print in a black box around its middle */
export const badge = (g: CanvasRenderingContext2D, text: string, {x, y}: Point, width: number, height: number, stretch: number): void => {
    g.fillStyle = Ink
    g.fillRect(x - width * 0.5, y - height * 0.5, width, height)
    legend(g, text, x, y, Math.min(height * 0.64, 2.3), stretch, Paper, true)
}

/** the legends around a pattern switch */
export const patternScale = (g: CanvasRenderingContext2D, center: Point, stretch: number): void => {
    for (let value = 0; value <= PatternCount; value++) {
        const at = patternLabelAt(center, value)
        if (value === 0) {legend(g, "OFF", at.x - 0.6, at.y + 0.6, 1.57, stretch)} else {badge(g, String(value), at, 3.0, 2.4, stretch)}
    }
}

export const well = (g: CanvasRenderingContext2D, {x, y}: Point, radius: number): void => {
    g.fillStyle = linear(g, {x: x - radius, y: y - radius}, {x: x + radius, y: y + radius}, ["#f4f4f2", "#8e8e8a"])
    disc(g, x, y, radius)
    g.fill()
    g.fillStyle = "#151515"
    disc(g, x, y, radius - 0.95)
    g.fill()
}

/** the silver of the case, `height` is where its sheen ends */
export const paintCase = (g: CanvasRenderingContext2D, width: number, height: number): void => {
    g.fillStyle = "#c3c3bf"
    g.fillRect(0.0, 0.0, width, height)
    g.fillStyle = linear(g, {x: 0.0, y: 0.0}, {x: 0.0, y: height}, ["rgba(255,255,255,0.10)", "rgba(0,0,0,0.05)"])
    g.fillRect(0.0, 0.0, width, height)
}

/** the seam below the strip of the knobs */
export const paintSeam = (g: CanvasRenderingContext2D, x: number, y: number, width: number): void => {
    g.fillStyle = "#7c7c78"
    g.fillRect(x, y, width, 0.83)
    g.fillStyle = "#e8e8e4"
    g.fillRect(x, y + 0.83, width, 0.3)
}

/** the dark socket of a lamp */
export const socket = (g: CanvasRenderingContext2D, {x, y}: Point): void => {
    g.fillStyle = "rgba(0,0,0,0.55)"
    disc(g, x, y, 1.75)
    g.fill()
}

export const paintPanel = (g: CanvasRenderingContext2D): void => {
    paintCase(g, Width, Height)
    paintSeam(g, 0.0, 25.5, Width)
    const stretch = legendStretch(g)
    StripLabels.forEach(([text], index) => {
        const {x} = Dials[index]
        legend(g, text, x, 2.56, 1.93, stretch)
        g.fillStyle = Ink
        g.fillRect(x - 0.65, 4.34, 1.3, 1.3)
    })
    g.fillStyle = Ink
    g.fillRect(1.35, 1.68, 0.46, 21.45)
    g.fillRect(Width - 1.88, 1.68, 0.46, 21.45)
    Dials.forEach(dial => {
        ticks(g, dial)
        well(g, dial, dial.large ? 11.7 : 7.92)
    })
    const [volume] = Dials.slice(-1)
    legend(g, "VOLUME", volume.x, 28.9, 2.49, stretch)
    legend(g, "OFF", volume.x - 11.6, 60.5, 1.57, stretch)
    legend(g, "MAX", volume.x + 11.6, 60.5, 1.57, stretch)
    legend(g, "PATTERN", PatternSwitch.x, 28.9, 2.49, stretch)
    patternScale(g, PatternSwitch, stretch)
    well(g, PatternSwitch, 11.7)
    legend(g, "EDITOR", EditorKey.x + EditorKey.width * 0.5, EditorKey.y - 2.4, 1.93, stretch)
    legend(g, "WAVEFORM", Switch.x + Switch.width * 0.5, 28.9, 2.49, stretch)
    Lamps.forEach(({x, y, label}) => {
        legend(g, label, x, y + 4.6, 1.57, stretch)
        socket(g, {x, y})
    })
}

// ---- the parts that move

// how squarely a face turned to `direction` (clockwise from up) meets the light from the upper left
const lit = (direction: number): number => 0.5 + 0.5 * Math.cos(direction + Math.PI * 0.25)

const mix = (from: readonly [number, number, number], to: readonly [number, number, number], amount: number): string =>
    `rgb(${from.map((value, index) => Math.round(value + (to[index] - value) * amount)).join(",")})`

const metal = (light: number): string => mix([0x5b, 0x59, 0x55], [0xf0, 0xf0, 0xed], light)
const slope = (direction: number): string => metal(0.06 + 0.5 * lit(direction))

const turned = (x: number, y: number, angle: number, lift: number): Point => ({
    x: x * Math.cos(angle) - y * Math.sin(angle), y: x * Math.sin(angle) + y * Math.cos(angle) - lift
})

const polygon = (g: CanvasRenderingContext2D, points: ReadonlyArray<Point>): void => {
    g.beginPath()
    points.forEach(({x, y}) => g.lineTo(x, y))
    g.closePath()
}

const base = (g: CanvasRenderingContext2D, radius: number): void => {
    g.fillStyle = "rgba(0,0,0,0.35)"
    disc(g, 0.7, 1.1, radius + 0.2)
    g.fill()
    g.fillStyle = linear(g, {x: -radius * 0.7, y: -radius * 0.7}, {x: radius * 0.7, y: radius * 0.7}, ["#dededb", "#83837f"])
    disc(g, 0.0, 0.0, radius)
    g.fill()
    g.strokeStyle = "rgba(255,255,255,0.35)"
    g.lineWidth = 0.2
    disc(g, 0.0, 0.0, radius - 0.12)
    g.stroke()
}

const groove = (g: CanvasRenderingContext2D, from: Point, to: Point, angle: number, width: number): void => {
    const side = {x: Math.cos(angle) * width * 0.5, y: Math.sin(angle) * width * 0.5}
    g.fillStyle = "#252422"
    polygon(g, [
        {x: from.x - side.x, y: from.y - side.y}, {x: from.x + side.x, y: from.y + side.y},
        {x: to.x + side.x, y: to.y + side.y}, {x: to.x - side.x, y: to.y - side.y}
    ])
    g.fill()
    g.strokeStyle = "rgba(255,255,255,0.45)"
    g.lineWidth = 0.16
    g.beginPath()
    g.moveTo(from.x + side.x, from.y + side.y)
    g.lineTo(to.x + side.x, to.y + side.y)
    g.stroke()
}

// the satin top: an arc from `half` round to -`half`, cut straight at the pointer, the groove notched into the cut
const satin = (g: CanvasRenderingContext2D, angle: number, radius: number, arc: readonly [number, number],
               cut: number, side: number, notch: number, depth: number): void => {
    const gradient = g.createRadialGradient(-radius * 0.6, -radius * 0.7 - Lift, 0.0, -radius * 0.6, -radius * 0.7 - Lift, radius * 1.98)
    gradient.addColorStop(0.0, "#e2e2df")
    gradient.addColorStop(0.45, "#c8c8c6")
    gradient.addColorStop(1.0, "#9c9c98")
    const points: Array<Point> = []
    for (let step = 0; step <= 48; step++) {
        const at = arc[0] + (arc[1] - arc[0]) * step / 48.0
        points.push(turned(radius * Math.sin(at), -radius * Math.cos(at), angle, Lift))
    }
    const half = notch * 0.5
    const edge: ReadonlyArray<readonly [number, number]> =
        [[-side, -cut], [-half, -cut], [-half, -cut + depth], [half, -cut + depth], [half, -cut], [side, -cut]]
    edge.forEach(([x, y]) => points.push(turned(x, y, angle, Lift)))
    g.fillStyle = "#1e1d1b"
    polygon(g, [[-half, -cut - 0.05], [half, -cut - 0.05], [half, -cut + depth], [-half, -cut + depth]]
        .map(([x, y]) => turned(x, y, angle, Lift)))
    g.fill()
    polygon(g, points)
    g.fillStyle = gradient
    g.fill()
    g.strokeStyle = "rgba(255,255,255,0.5)"
    g.lineWidth = 0.16
    g.stroke()
}

/** a knurled knob around the origin, `value` from 0 to 1 */
export const paintKnob = (g: CanvasRenderingContext2D, value: number, large: boolean): void => {
    const angle = (value - 0.5) * Math.PI * 5.0 / 3.0
    const [bottom, foot, cap] = large ? [9.75, 8.2, 7.1] : [6.5, 4.95, 4.05]
    const flat = cap * (large ? 0.6 : 0.7)
    const notch = large ? 1.25 : 1.0
    const ridges = large ? 50 : 30
    base(g, bottom)
    g.fillStyle = "rgba(0,0,0,0.28)"
    disc(g, 0.45, 0.6, foot)
    g.fill()
    g.fillStyle = "#55514b"
    disc(g, 0.0, 0.0, foot)
    g.fill()
    for (let ridge = 0; ridge < ridges; ridge++) {
        const from = angle + 2.0 * Math.PI * (ridge + 0.25) / ridges
        const to = from + Math.PI / ridges
        const at = (radius: number, direction: number, lift: number): Point =>
            ({x: radius * Math.sin(direction), y: -radius * Math.cos(direction) - lift})
        g.fillStyle = mix([0x55, 0x51, 0x4b], [0xe4, 0xe4, 0xe2], 0.12 + 0.75 * lit(from))
        polygon(g, [at(foot, from, 0.0), at(foot, to, 0.0), at(cap * 0.97, to, Lift), at(cap * 0.97, from, Lift)])
        g.fill()
    }
    // the sloping face at the pointer, where a plane from the cap's edge to the foot cuts the taper
    const face: Array<Point> = []
    for (const side of [-1.0, 1.0]) {
        for (let step = 0; step <= 12; step++) {
            const t = side < 0.0 ? step / 12.0 : 1.0 - step / 12.0
            const radius = cap + (foot - cap) * t
            const distance = flat + (foot * 0.985 - flat) * t
            face.push(turned(side * Math.sqrt(Math.max(0.0, radius * radius - distance * distance)), -distance, angle, Lift * (1.0 - t)))
        }
    }
    polygon(g, face)
    g.fillStyle = slope(angle)
    g.fill()
    g.strokeStyle = "rgba(0,0,0,0.3)"
    g.lineWidth = 0.14
    g.stroke()
    groove(g, turned(0.0, -flat, angle, Lift), turned(0.0, -foot * 0.985, angle, 0.0), angle, notch * 0.6)
    if (large) {groove(g, turned(0.0, -bottom + 0.9, angle, 0.0), turned(0.0, -bottom + 0.05, angle, 0.0), angle, notch * 0.6)}
    const half = Math.acos(flat / cap)
    satin(g, angle, cap, [half, 2.0 * Math.PI - half], flat, cap * Math.sin(half), notch, large ? 0.8 : 0.65)
}

/** the rotary switch around the origin: a round base with a bar across it */
export const paintSwitch = (g: CanvasRenderingContext2D, angle: number): void => {
    const [half, foot, front, tail] = [3.45, 5.5, 5.8, 8.8]
    const radius = 9.35
    base(g, 9.5)
    const rim = (from: number, to: number): ReadonlyArray<Point> => Array.from({length: 13}, (_, index) => {
        const at = from + (to - from) * index / 12.0
        return turned(radius * Math.sin(at), -radius * Math.cos(at), angle, 0.0)
    })
    for (const side of [-1.0, 1.0]) {
        const [inner, outer] = [Math.asin((half - Lift) / radius), Math.asin(foot / radius)]
        const light = lit(angle + side * Math.PI * 0.5)
        g.fillStyle = linear(g, turned(side * half, 0.0, angle, 0.0), turned(side * foot, 0.0, angle, 0.0),
            [metal(0.9 * light), metal(0.1 + 0.85 * light), metal(0.35 + 0.5 * light)])
        polygon(g, [...rim(side * inner, side * outer), ...rim(side * (Math.PI - outer), side * (Math.PI - inner))])
        g.fill()
    }
    const width = Math.asin(half / radius)
    const face = (direction: number, end: number): void => {
        const side = direction === 0.0 ? half : -half
        polygon(g, [...rim(direction - width, direction + width), turned(side, end, angle, Lift), turned(-side, end, angle, Lift)])
        g.fillStyle = slope(angle + direction)
        g.fill()
        g.strokeStyle = "rgba(0,0,0,0.3)"
        g.lineWidth = 0.14
        g.stroke()
    }
    face(0.0, -front)
    face(Math.PI, Math.sqrt(tail * tail - half * half))
    groove(g, turned(0.0, -front, angle, Lift), turned(0.0, -radius, angle, 0.0), angle, 0.65)
    const end = Math.asin(half / tail)
    satin(g, angle, tail, [Math.PI - end, Math.PI + end], front, half, 1.0, 0.7)
}

/** the slide switch of the rear panel with the two waveforms below it, the origin is its corner */
export const paintWaveform = (g: CanvasRenderingContext2D, square: boolean): void => {
    const [slot, cap] = [{x: 5.0, y: 0.4, width: 12.0, height: 3.6}, 5.6]
    g.fillStyle = "#151515"
    g.beginPath()
    g.roundRect(slot.x, slot.y, slot.width, slot.height, 0.7)
    g.fill()
    const x = square ? slot.x + slot.width - cap - 0.4 : slot.x + 0.4
    g.fillStyle = linear(g, {x, y: slot.y}, {x, y: slot.y + slot.height}, ["#7a7a7a", "#2a2a2a"])
    g.beginPath()
    g.roundRect(x, slot.y + 0.4, cap, slot.height - 0.8, 0.45)
    g.fill()
    g.strokeStyle = "rgba(255,255,255,0.3)"
    g.lineWidth = 0.2
    g.beginPath()
    for (let ridge = 1; ridge < 5; ridge++) {
        g.moveTo(x + cap * ridge / 5.0, slot.y + 0.9)
        g.lineTo(x + cap * ridge / 5.0, slot.y + slot.height - 0.9)
    }
    g.stroke()
    const [top, bottom] = [6.4, 10.8]
    g.strokeStyle = Ink
    g.lineWidth = 0.6
    g.lineJoin = "miter"
    g.globalAlpha = square ? 0.45 : 1.0
    g.beginPath()
    g.moveTo(0.4, bottom)
    g.lineTo(0.4, top)
    g.lineTo(4.6, bottom)
    g.lineTo(4.6, top)
    g.lineTo(8.8, bottom)
    g.stroke()
    g.globalAlpha = square ? 1.0 : 0.45
    g.beginPath()
    g.moveTo(13.2, bottom)
    for (const start of [13.2, 17.4]) {
        g.lineTo(start, top)
        g.lineTo(start + 2.1, top)
        g.lineTo(start + 2.1, bottom)
        g.lineTo(start + 4.2, bottom)
    }
    g.stroke()
    g.globalAlpha = 1.0
}

/** a red LED around the origin */
export const paintLamp = (g: CanvasRenderingContext2D, on: boolean): void => {
    if (on) {
        const glow = g.createRadialGradient(0.0, 0.0, 1.0, 0.0, 0.0, 3.4)
        glow.addColorStop(0.0, "rgba(255,30,50,0.55)")
        glow.addColorStop(1.0, "rgba(255,30,50,0.0)")
        g.fillStyle = glow
        disc(g, 0.0, 0.0, 3.4)
        g.fill()
    }
    const dome = g.createRadialGradient(-0.4, -0.5, 0.0, 0.0, 0.0, 1.45)
    dome.addColorStop(0.0, on ? "#ff8a90" : "#8f3a40")
    dome.addColorStop(1.0, on ? "#ff1e32" : "#5a0c12")
    g.fillStyle = dome
    disc(g, 0.0, 0.0, 1.45)
    g.fill()
    g.fillStyle = "rgba(255,255,255,0.55)"
    g.beginPath()
    g.ellipse(-0.45, -0.6, 0.36, 0.25, 0.0, 0.0, Math.PI * 2.0)
    g.fill()
}

/** a key of the panel, its hole filling `width` and `height` */
export const paintKey = (g: CanvasRenderingContext2D, width: number, height: number, down: boolean): void => {
    const box = (x: number, y: number, w: number, h: number, radius: number): void => {
        g.beginPath()
        g.roundRect(x, y, w, h, radius)
    }
    g.fillStyle = "#151515"
    box(0.0, 0.0, width, height, 0.35)
    g.fill()
    const inset = 0.42
    const lip = 0.5 // the front of the cap, in shade below its face, the frame stays even around both
    const [x, y] = [inset, down ? inset + 0.3 : inset]
    const [w, h] = [width - inset * 2.0, height - inset * 2.0 - lip]
    g.fillStyle = "#6f6f6c"
    box(x, inset + lip, w, h, 0.45)
    g.fill()
    g.fillStyle = linear(g, {x, y}, {x: x + w, y: y + h}, down ? ["#a8a8a5", "#8f8f8c"] : ["#cfcfcc", "#a9a9a6"])
    box(x, y, w, h, 0.45)
    g.fill()
    g.strokeStyle = `rgba(240,240,237,${down ? 0.35 : 0.85})`
    g.lineWidth = 0.28
    g.beginPath()
    g.moveTo(x + 0.25, y + h - 0.4)
    g.lineTo(x + 0.25, y + 0.25)
    g.lineTo(x + w - 0.4, y + 0.25)
    g.stroke()
    g.fillStyle = linear(g, {x, y}, {x, y: y + h}, ["#c4c4c1", "#b0b0ad"])
    box(x + 0.7, y + 0.7, w - 1.4, h - 1.4, 0.3)
    g.fill()
}
