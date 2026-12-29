import {clamp, int} from "@opendaw/lib-std"
import type {Bounds} from "./assets"
import type {Controls} from "./controls"
import {place as put} from "./skin"

const Light = "#86cbf6"
const Chip = "#eee6d9"

type Drawn = {readonly field: string, readonly count: int, readonly lowest: number, readonly smooth: boolean, readonly start: (index: int) => number}
// the three waves that are drawn, in thousandths. As long as all are 0 the DSP plays `start` (src/tables.rs)
export const Drawings = {
    wave: {field: "waveDraw", count: 193, lowest: -1, smooth: true, start: index => Math.sin(index / 193.0 * Math.PI * 2.0) * 0.9},
    chip: {field: "chipDraw", count: 32, lowest: -1, smooth: false, start: index => index < 16 ? 0.875 : -0.875},
    spectrum: {field: "specDraw", count: 49, lowest: 0, smooth: false, start: index => index === 0 ? 1.0 : 0.0}
} satisfies Record<string, Drawn>

// where the glass of the drawings lets something be seen
const Glass: Bounds = [2, 12.4, 46.5, 21.2]

// a field to draw a wave in
export const drawField = ({context, read, store, watch, plot, drag}: Controls, owner: string, {field, count, lowest, smooth, start}: Drawn): HTMLElement => {
    const names = Array.from({length: count}, (_, index) => `${owner}.${field}.${index}`)
    const values = (): ReadonlyArray<number> => {
        const stored = names.map(name => read(name) / 1000.0)
        return stored.every(value => value === 0.0) ? names.map((_, index) => start(index)) : stored
    }
    const {element, update} = plot(Glass, "draw", (graphics, width, height, ratio) => {
        const toY = (value: number): number => ratio + (1.0 - (value - lowest) / (1.0 - lowest)) * (height - 2.0 * ratio)
        const column = width / count
        graphics.strokeStyle = graphics.fillStyle = field === "chipDraw" ? Chip : Light
        graphics.lineWidth = 1.5 * ratio
        if (lowest === 0) {
            values().forEach((value, index) => graphics.fillRect((index + 0.5) * column - 0.75 * ratio, toY(value), 1.5 * ratio, toY(0.0) - toY(value)))
            return
        }
        graphics.beginPath()
        values().forEach((value, index) => {
            if (smooth) {
                graphics.lineTo(index / (count - 1) * width, toY(value))
            } else {
                graphics.lineTo(index * column, toY(value))
                graphics.lineTo((index + 1) * column, toY(value))
            }
        })
        graphics.stroke()
        graphics.lineTo(width, toY(0.0))
        graphics.lineTo(0.0, toY(0.0))
        graphics.globalAlpha = 0.15
        graphics.fill()
        graphics.globalAlpha = 1.0
    })
    watch(names, update)
    let last: readonly [int, number] = [0, 0.0]
    const place = (event: PointerEvent): readonly [int, number] => {
        const {left, top, width, height} = element.getBoundingClientRect()
        const value = lowest + (1.0 - lowest) * clamp(1.0 - (event.clientY - top) / height, 0.0, 1.0)
        // a chip knows 16 levels
        return [clamp(Math.floor((event.clientX - left) / width * count), 0, count - 1), field === "chipDraw" ? Math.round(value * 8.0) / 8.0 : value]
    }
    // everything between two places is filled in, at least 1 so that a wave of nothing but 0 is not taken for none
    const draw = ([from, first]: readonly [int, number], [to, second]: readonly [int, number]): void => {
        const before = values()
        context.edit(() => names.forEach((name, index) => {
            const inside = index >= Math.min(from, to) && index <= Math.max(from, to)
            const value = !inside ? before[index] : from === to ? second : first + (second - first) * (index - from) / (to - from)
            const whole = Math.round(value * 1000.0)
            if (inside || read(name) !== whole) {store(name, index === 0 && whole === 0 ? 1 : whole)}
        }), false)
    }
    drag(element, event => {
        last = place(event)
        draw(last, last)
        return true
    }, event => {
        const next = place(event)
        draw(last, next)
        last = next
    })
    context.lifecycle.own(context.ui.contextMenu(element, () => [{label: "Start Again", action: () => context.edit(() => names.forEach(name => store(name, 0)))}], true))
    return element
}

// two parameters on one glass, the lower left is where both are 0
export const pad = ({context: {edit, parameters}, watch, drag}: Controls, bounds: Bounds, x: string, y: string, corners: boolean): HTMLElement => {
    const element = document.createElement("div")
    element.className = "pad"
    const child = (tag: string, className: string): HTMLElement => {
        const result = document.createElement(tag)
        result.className = className
        element.append(result)
        return result
    }
    const [, , width, height] = bounds
    // the spot stays inside
    const inlay = 1.0 / 3.0
    const spot = child("i", "i-sdot")
    const lines = corners ? [] : [child("b", "across"), child("b", "down")]
    if (corners) {["B", "C", "A", "D"].forEach(letter => child("em", letter).textContent = letter)}
    watch([x, y], () => {
        const left = inlay + parameters.number(x).getControlledUnitValue() * (width - 2.0 - 2.0 * inlay)
        const top = inlay + (1.0 - parameters.number(y).getControlledUnitValue()) * (height - 2.0 - 2.0 * inlay)
        put(spot, [left, top, 2, 2])
        if (lines.length === 2) {
            put(lines[0], [0.6, top + 0.9, width - 1.2, 0.2])
            put(lines[1], [left + 0.9, 0.6, 0.2, height - 1.2])
        }
    })
    const move = (event: PointerEvent): boolean => {
        const rect = element.getBoundingClientRect()
        const margin = (1.0 + inlay) / width
        const unit = (at: number): number => clamp((at - margin) / (1.0 - 2.0 * margin), 0.0, 1.0)
        edit(() => {
            parameters.number(x).setUnitValue(unit((event.clientX - rect.left) / rect.width))
            parameters.number(y).setUnitValue(unit(1.0 - (event.clientY - rect.top) / rect.height))
        }, false)
        return true
    }
    drag(element, move, move)
    return put(element, bounds, 1.0 / 11.0)
}

const stairs = (steps: int) => (x: number): number => Math.floor(x * steps) / (steps - 1) * 2.0 - 1.0
const pyramid = (steps: int) => (x: number): number => {
    const half = steps / 2
    const step = Math.floor(x * steps)
    return (step < half ? step : steps - 1 - step) / (half - 1) * 2.0 - 1.0
}
const Shapes: ReadonlyArray<(x: number) => number> = [
    x => Math.sin(x * Math.PI * 2.0), x => 1.0 - 2.0 * x, x => 1.0 - 4.0 * Math.abs((x + 0.25) % 1.0 - 0.5), x => x < 0.5 ? 1.0 : -1.0, x => x < 0.25 ? 1.0 : -1.0,
    x => x < 0.125 ? 1.0 : -1.0, x => Math.exp(-6.0 * x) * 2.0 - 1.0, x => [0.4, -0.7, 0.9, -0.2, 0.1, -1.0, 0.6, -0.4][Math.floor(x * 7.99)],
    pyramid(4), pyramid(6), pyramid(8), pyramid(12), stairs(3), stairs(4), stairs(6), stairs(8), stairs(12)
]
// the wave of an LFO as a line, the drawn ones as a hand would
export const wavePath = (wave: int, width: int, height: int): string => {
    const shape = Shapes[wave] ?? ((x: number): number => Math.sin(x * 9.0) * 0.6 + Math.sin(x * 23.0) * 0.35)
    const points = Array.from({length: width * 2 + 1}, (_, index) => {
        const x = Math.min(index / (width * 2), 0.9999)
        return `${(x * width).toFixed(1)} ${(height * 0.5 - shape(x) * (height * 0.5 - 1.0)).toFixed(1)}`
    })
    return `M${points.join("L")}`
}
