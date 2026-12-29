import {clamp, int, unitValue} from "@opendaw/lib-std"
import {mapPhase, noiseOf, noisy, stepAt, waveAt, windowAt} from "./curves"

type Rgb = readonly [number, number, number]
type Graphics = CanvasRenderingContext2D

const brighter = ([r, g, b]: Rgb, amount: number): Rgb => {
    const scale = 1.0 / (1.0 + amount)
    return [255 - scale * (255 - r), 255 - scale * (255 - g), 255 - scale * (255 - b)]
}
const darker = ([r, g, b]: Rgb, amount: number): Rgb => {
    const scale = 1.0 / (1.0 + amount)
    return [r * scale, g * scale, b * scale]
}
const css = ([r, g, b]: Rgb, alpha = 1.0): string => `rgba(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)}, ${alpha})`

// the dark theme of the original (src/ui/six-sines-skin.h)
const Value: Rgb = [255, 144, 0]
const Gutter: Rgb = [5, 5, 0]
const Handle: Rgb = [208, 208, 208]
const Label: Rgb = [220, 220, 220]
const Fill: Rgb = [48, 48, 51]
const Body: Rgb = [82, 82, 82]
export const [Accent, Text] = [css(Value), css(Label)]

export type Look = {readonly enabled: boolean, readonly hovered: boolean}

// how the original paints: in its pixels, however dense the screen is
export const canvas = (width: int, height: int): {readonly element: HTMLCanvasElement, readonly draw: (paint: (graphics: Graphics) => void) => void} => {
    const element = document.createElement("canvas")
    const scale = Math.max(2, Math.ceil(devicePixelRatio))
    element.width = width * scale
    element.height = height * scale
    element.style.width = `${width}px`
    element.style.height = `${height}px`
    const graphics = element.getContext("2d")!
    return {
        element,
        draw: paint => {
            graphics.setTransform(scale, 0, 0, scale, 0, 0)
            graphics.clearRect(0, 0, width, height)
            graphics.save()
            paint(graphics)
            graphics.restore()
        }
    }
}

const Turn = 0.8 * Math.PI
export const knob = (graphics: Graphics, size: int, value: unitValue, bipolar: boolean, {enabled, hovered}: Look): void => {
    const stroke = size < 21 ? 3 : 5
    const center = size * 0.5
    const radius = (size - stroke - 2) * 0.5
    const gap = Math.asin(3.0 / size) * 0.8 / (2.0 * Math.PI)
    const angleOf = (at: number): number => Turn * (2.0 * at - 1.0) - Math.PI * 0.5
    const arc = (from: number, to: number, color: string): void => {
        if (to <= from) {return}
        graphics.strokeStyle = color
        graphics.lineWidth = stroke
        graphics.beginPath()
        graphics.arc(center, center, radius, angleOf(from), angleOf(to))
        graphics.stroke()
    }
    const gutter = enabled ? css(hovered ? brighter(Gutter, 0.3) : Gutter) : css(Gutter, 0.5)
    if (bipolar) {
        arc(0.0, 0.5 - gap, gutter)
        arc(0.5 + gap, 1.0, gutter)
    } else {
        arc(0.0, 1.0, gutter)
    }
    const accent = css(hovered && enabled ? brighter(Value, 0.2) : Value, enabled ? 1.0 : 0.3)
    if (!bipolar) {arc(0.0, value, accent)} else if (value < 0.5) {arc(value, 0.5 - gap, accent)} else {arc(0.5 + gap, value, accent)}
    // what stands in the middle leaves a thin line
    if (bipolar && !enabled && Math.abs(value - 0.5) < gap) {arc(0.496, 0.504, accent)}
    const handle = css(hovered ? brighter(Handle, 0.2) : Handle)
    if (enabled) {arc(Math.max(0.0, value - gap), Math.min(1.0, value + gap), handle)}
    const alpha = enabled ? 1.0 : 0.166
    const disc = (inset: number, from: Rgb, to: Rgb): void => {
        const reach = center - inset
        const fade = graphics.createLinearGradient(0, -reach, 0, reach)
        fade.addColorStop(0.0, css(from, alpha))
        fade.addColorStop(1.0, css(to, alpha))
        graphics.fillStyle = fade
        graphics.beginPath()
        graphics.arc(0, 0, reach, 0, Math.PI * 2.0)
        graphics.fill()
    }
    graphics.save()
    graphics.translate(center, center)
    if (stroke > 4) {
        graphics.save()
        graphics.rotate(-0.3)
        disc(stroke + 0.5, brighter(Body, 0.2), darker(Body, 0.3))
        disc(stroke + 3.0, darker(Body, 0.15), brighter(Body, 0.25))
        graphics.restore()
        graphics.strokeStyle = css(darker(Body, 0.4), alpha)
        graphics.lineWidth = 1
        graphics.beginPath()
        graphics.arc(0, 0, center - stroke - 0.5, 0, Math.PI * 2.0)
        graphics.stroke()
    } else {
        disc(3.0, Body, Body)
    }
    graphics.rotate(Turn * (2.0 * value - 1.0))
    const width = size < 20 ? 3 : 2
    graphics.fillStyle = hovered && enabled ? handle : css(Handle, 0.2)
    graphics.fillRect(-width * 0.5, stroke + 1 - center, width, 8)
    graphics.strokeStyle = css(Handle, 0.4)
    graphics.lineWidth = 0.5
    graphics.strokeRect(-width * 0.5, stroke + 1 - center, width, 8)
    graphics.restore()
}

export const fader = (graphics: Graphics, width: int, height: int, value: unitValue, {enabled, hovered}: Look): void => {
    const [left, top] = [width * 0.5 - 2, 11]
    const bottom = height - 11
    graphics.fillStyle = css(hovered ? brighter(Gutter, 0.3) : Gutter)
    graphics.fillRect(left, top, 4, bottom - top)
    if (!enabled) {return}
    const y = top - 1 + (1.0 - value) * (bottom - top + 2)
    graphics.fillStyle = css(hovered ? brighter(Value, 0.2) : Value)
    graphics.fillRect(left - 1, y, 6, bottom + 1 - y)
    graphics.fillStyle = css(hovered ? brighter(Handle, 0.2) : Handle)
    graphics.beginPath()
    graphics.arc(width * 0.5, y + 0.5, 7, 0, Math.PI * 2.0)
    graphics.fill()
}

export const slider = (graphics: Graphics, width: int, height: int, value: unitValue, bipolar: boolean, {enabled, hovered}: Look): void => {
    const [inner, reach] = [width - 4, height - 4]
    const x = 2 + value * inner
    const from = bipolar ? 2 + inner * 0.5 : 2
    graphics.fillStyle = css(hovered && enabled ? brighter(Gutter, 0.3) : Gutter)
    graphics.fillRect(2, 2, inner, reach)
    graphics.fillStyle = css(hovered && enabled ? brighter(Value, 0.2) : Value, enabled ? 1.0 : 0.5)
    graphics.fillRect(Math.min(from, x), 2, Math.max(Math.abs(x - from), bipolar && !enabled ? 0.5 : 0.0), reach)
    if (!enabled) {return}
    graphics.fillStyle = css(hovered ? brighter(Handle, 0.2) : Handle)
    graphics.fillRect(x - 0.5, 2, 2, reach)
}

// two bars, side by side in a standing meter and one above the other in a lying one
export const meter = (graphics: Graphics, width: int, height: int, levels: readonly [number, number], lying: boolean): void => {
    const along = lying ? width : height
    const loud = 0.7937 * along
    const fade = lying ? graphics.createLinearGradient(0, 0, loud, 0) : graphics.createLinearGradient(0, height, 0, height - loud)
    fade.addColorStop(0.0, "rgb(200, 200, 100)")
    fade.addColorStop(1.0, "rgb(100, 100, 220)")
    const [rows, columns] = [Math.floor(height / 2), width * 0.5]
    levels.forEach((level, index) => {
        const reach = Math.cbrt(clamp(0.5 * level, 0.0, 1.0)) * along
        graphics.fillStyle = "black"
        if (lying) {
            const [y, high] = [index * rows + 2, height - rows - 4 + (index === 0 ? rows * 2 - height : 0)]
            graphics.fillRect(0, y, width, high)
            graphics.fillStyle = fade
            graphics.fillRect(0, y, reach, high)
            graphics.fillStyle = "rgb(200, 50, 50)"
            if (reach > loud) {graphics.fillRect(loud, y, reach - loud, high)}
            graphics.fillStyle = "black"
            for (let x = 0; x < reach; x += 3) {graphics.fillRect(x, y, 1, high)}
            graphics.strokeRect(0.5, y + 0.5, width - 1, high - 1)
        } else {
            const x = index * columns
            graphics.fillRect(x, 0, columns, height)
            graphics.fillStyle = reach > loud ? "rgb(200, 50, 50)" : fade
            graphics.fillRect(x, height - reach, columns, reach)
            graphics.fillStyle = "black"
            for (let y = height - 2; y > height - reach + 1; y -= 3) {graphics.fillRect(x, y, columns, 1)}
        }
    })
    if (lying) {return}
    graphics.fillRect(Math.floor(columns), 0, 1, height)
    graphics.strokeStyle = "black"
    graphics.strokeRect(0.5, 0.5, width - 1, height - 1)
}

export const Icons = {
    power: "M9 4.85199C6.20955 6.02454 4.25 8.78342 4.25 12C4.25 16.2802 7.71979 19.75 12 19.75C16.2802 19.75 19.75 16.2802 19.75 12C19.75 8.78342 17.7905 6.02454 15 4.85199V6.51571C16.9368 7.57746 18.25 9.63536 18.25 12C18.25 15.4518 15.4518 18.25 12 18.25C8.54822 18.25 5.75 15.4518 5.75 12C5.75 9.63536 7.06315 7.57746 9 6.51571V4.85199ZM11 2H13V10H11Z",
    metronome: "M14.6147 13.4365L20 5.15107L17.8013 4L13.823 10.1207L12 4H10L6 20H16L14.6147 13.4365ZM14.6147 13.4365L11.0909 18.8578L8.8922 17.7067L13.823 10.1207L14.6147 13.4365Z",
    settings: "M13 7H11V8.12602C10.633 8.22048 10.2863 8.36573 9.96803 8.55382L9.17157 7.75736L7.75735 9.17157L8.55382 9.96803C8.36573 10.2863 8.22048 10.633 8.12602 11H7V13H8.12602C8.22048 13.367 8.36572 13.7136 8.55381 14.0319L7.75736 14.8284L9.17157 16.2426L9.96801 15.4462C10.2863 15.6343 10.633 15.7795 11 15.874V17H13V15.874C13.367 15.7795 13.7137 15.6343 14.032 15.4462L14.8284 16.2426L16.2426 14.8284L15.4462 14.032C15.6343 13.7137 15.7795 13.367 15.874 13H17V11H15.874C15.7795 10.633 15.6343 10.2863 15.4462 9.96801L16.2426 9.17154L14.8284 7.75732L14.0319 8.55381C13.7136 8.36572 13.367 8.22048 13 8.12602V7ZM12 14C13.1046 14 14 13.1046 14 12C14 10.8954 13.1046 10 12 10C10.8954 10 10 10.8954 10 12C10 13.1046 10.8954 14 12 14Z",
    tuning: "M10.5453 10.5455C9.74781 11.343 9.74204 12.6324 10.528 13.437L10.5629 13.4719C11.3675 14.2578 12.6569 14.252 13.4545 13.4545L18.5454 8.36363L20 9.81818L14.909 14.9091C13.5535 16.2646 11.4875 16.4765 9.90984 15.5448L5.45456 20L4 18.5455L8.45521 14.0903C7.52333 12.5126 7.73518 10.4465 9.09076 9.09091L14.1817 4L15.6363 5.45454L10.5453 10.5455Z",
    pin: "M12 19L11 14.5L7 14L7 13L9 13L9 11L15 11L15 13L17 13L17 14L13 14.5L12 19Z",
    up: "M12 8L17.1961 14H6.80383L12 8Z",
    down: "M12 16L6.80385 10L17.1962 10L12 16Z",
    left: "M8 12L14 6.80385L14 17.1962L8 12Z",
    right: "M16 12L10 17.1962L10 6.80385L16 12Z",
    plus: "M11 6H13V11H18V13H13V18H11V13H6V11H11Z",
    minus: "M6 11H18V13H6Z"
} as const
export type Icon = keyof typeof Icons

const Svg = "http://www.w3.org/2000/svg"
export const icon = (name: Icon): HTMLElement => {
    const element = document.createElementNS(Svg, "svg")
    const path = document.createElementNS(Svg, "path")
    element.setAttribute("viewBox", "0 0 24 24")
    path.setAttribute("d", Icons[name])
    path.setAttribute("fill-rule", "evenodd")
    element.append(path)
    return element as unknown as HTMLElement
}
export const stereo = (graphics: Graphics, width: int, height: int, alpha: number): void => {
    const reach = Math.min(width, height) * 0.4
    graphics.strokeStyle = css(Label, alpha)
    graphics.lineWidth = 1
    ;[0.3, 0.55, 0.8].forEach(scale => [0.0, Math.PI].forEach(side => {
        graphics.beginPath()
        graphics.arc(width * 0.5, height * 0.5, reach * scale, side - Math.PI * 0.25, side + Math.PI * 0.25)
        graphics.stroke()
    }))
}
export const logo = (graphics: Graphics): void => {
    graphics.lineWidth = 1
    for (let index = 1; index <= 5; index++) {
        graphics.strokeStyle = css(Label, 0.9 - Math.sqrt((index - 1) / 7.0))
        graphics.beginPath()
        for (let x = 0; x <= 110; x++) {graphics.lineTo(x + 3, 0.45 * (1.0 - Math.sin(x / 110.0 * index * Math.PI * 2.0)) * 30.0 + 4.0)}
        graphics.stroke()
    }
}
export const analyzerIcon = (graphics: Graphics, size: int): void => {
    const reach = size - 6
    const step = 3.0 * Math.PI / reach
    let phase = 0.0
    graphics.strokeStyle = Accent
    graphics.lineWidth = 1
    graphics.beginPath()
    for (let x = 0; x <= reach; x++) {
        phase += step * (1.0 + 0.1 * Math.sin(phase * 2.32))
        const level = 0.6 * Math.sin(phase) + 0.3 * Math.sin(phase * 3.32)
        graphics.lineTo(3 + x, 3 + (1.0 - level) * 0.5 * reach)
    }
    graphics.stroke()
}

const Grid = css(Label, 0.3)
const line = (graphics: Graphics, x: number, y: number, width: number, height: number): void => {
    graphics.fillStyle = Grid
    graphics.fillRect(x, y, width, height)
}
const frame = (graphics: Graphics, x: number, width: number, height: number): void => {
    graphics.strokeStyle = Grid
    graphics.lineWidth = 1
    graphics.strokeRect(x + 0.5, 0.5, width - 1, height - 1)
}
const trace = (graphics: Graphics, x: number, width: number, height: number, at: (unit: number) => number, color = Accent, thick = 1.5): void => {
    graphics.strokeStyle = color
    graphics.lineWidth = thick
    graphics.beginPath()
    for (let index = 0; index < width; index++) {graphics.lineTo(x + index, 1 + (1.0 - (at(index / (width - 1)) * 0.98 + 1.0) * 0.5) * (height - 2))}
    graphics.stroke()
}
const background = (graphics: Graphics, width: int, height: int): void => {
    graphics.fillStyle = css(Fill)
    graphics.fillRect(0, 0, width, height)
}
export const wave = (graphics: Graphics, width: int, height: int, shape: int, phase: number): void => {
    background(graphics, width, height)
    frame(graphics, 0, width, height)
    line(graphics, 0, Math.floor(height / 2), width, 1)
    trace(graphics, 0, width, height, x => waveAt(shape, x * 0.99999 + phase))
}
export type Mapped = {readonly wave: int, readonly phase: number, readonly map: int, readonly amount: number, readonly read: number}
// the map at the left, the wave it reads at the right, as wide as the one above it
export const phaseMap = (graphics: Graphics, width: int, height: int, inner: int, {wave, phase, map, amount, read}: Mapped): void => {
    background(graphics, width, height)
    const left = width - inner - 6
    frame(graphics, 0, left, height)
    graphics.strokeStyle = css(Label, 0.18)
    graphics.beginPath()
    graphics.moveTo(0, height - 1)
    graphics.lineTo(left - 1, 1)
    graphics.stroke()
    trace(graphics, 0, left, height, x => mapPhase(map, x * 0.99999, amount) * 2.0 - 1.0)
    frame(graphics, left + 6, inner, height)
    line(graphics, left + 6, Math.floor(height / 2), inner, 1)
    trace(graphics, left + 6, inner, height, x => waveAt(wave, mapPhase(map, x * 0.99999 + phase, amount) + read))
}
export type Swept = {readonly wave: int, readonly phase: number, readonly window: int, readonly amount: number, readonly octaves: number}
export const sweep = (graphics: Graphics, width: int, height: int, {wave, phase, window, amount, octaves}: Swept): void => {
    background(graphics, width, height)
    frame(graphics, 0, width, height)
    const middle = Math.floor(height / 2)
    line(graphics, 0, middle, width, 1)
    for (let quarter = 1; quarter < 8; quarter++) {
        const reach = quarter % 4 === 0 ? 10 : 5
        line(graphics, Math.floor(quarter / 8 * width), middle - reach, 1, reach * 2)
    }
    const at = (x: number): number => {
        const cycle = x * 1.99999 + phase
        return cycle - Math.floor(cycle)
    }
    const inner = (x: number): number => waveAt(wave, at(x) * (octaves * amount + 1.0))
    trace(graphics, 0, width, height, inner, css(Value, 0.2), 1.0)
    graphics.setLineDash([3, 3])
    trace(graphics, 0, width, height, x => windowAt(window, at(x)), css(Value, 0.3), 1.0)
    graphics.setLineDash([])
    trace(graphics, 0, width, height, x => windowAt(window, at(x)) * inner(x))
}
export type Noised = {
    readonly wave: int, readonly phase: number, readonly mode: int, readonly type: int, readonly amount: number, readonly color: number
}
export const noise = (graphics: Graphics, width: int, height: int, {wave, phase, mode, type, amount, color}: Noised): void => {
    background(graphics, width, height)
    frame(graphics, 0, width, height)
    line(graphics, 0, Math.floor(height / 2), width, 1)
    ;[0.25, 0.75].forEach(quarter => line(graphics, Math.floor(quarter * width), Math.floor(height / 2) - 5, 1, 10))
    const samples = noiseOf(type, color, width)
    graphics.beginPath()
    graphics.rect(0, 0, width, height)
    graphics.clip()
    trace(graphics, 0, width, height, x =>
        noisy(mode, at => waveAt(wave, at), x * 0.99999 + phase, samples[Math.round(x * (width - 1))], amount))
}
export const steps = (graphics: Graphics, width: int, height: int, values: ReadonlyArray<number>, smooth: number, enabled: boolean): void => {
    background(graphics, width, height)
    const [row, middle] = [height / values.length, width * 0.5]
    values.forEach((value, index) => {
        const x = middle + value * middle
        graphics.fillStyle = css(Value, enabled ? 1.0 : 0.2)
        graphics.fillRect(Math.min(x, middle), index * row, Math.abs(x - middle), row)
        if (enabled) {return}
        graphics.fillStyle = css(Handle, 0.2)
        graphics.fillRect(x - 0.5, index * row, 1, row)
    })
    graphics.fillStyle = css(Handle, 0.3)
    values.forEach((_, index) => {if (index > 0) {graphics.fillRect(0, Math.floor(index * row), width, 1)}})
    if (!enabled) {return}
    const points = values.length * 24
    graphics.strokeStyle = css(Handle)
    graphics.lineWidth = 2
    graphics.beginPath()
    for (let index = 0; index < points; index++) {
        graphics.lineTo(middle + clamp(stepAt(values, index / 24.0, smooth), -1.0, 1.0) * middle, index / (points - 1) * height)
    }
    graphics.stroke()
}
