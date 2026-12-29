import {createElement} from "@opendaw/lib-jsx"
import {clamp, Exec, int, Terminable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {canvas, icon} from "./paint"
import type {Widgets} from "./widgets"

// where the DSP writes what it plays, a ring of samples after their count (src/lib.rs)
const ScopeKey = 201
const [Width, Height] = [720, 690]
const [Left, PlotWidth, Rows] = [38, 682, 256]
const [SpectrumHeight, LineTop, LineHeight, ScopeTop, ScopeHeight] = [350, 354, 186, 558, 132]
const [Lowest, Loudest] = [-96.0, 0.0]
const Modes: ReadonlyArray<readonly [size: int, hop: int]> = [[2048, 512], [4096, 512], [8192, 512], [16384, 1024]]
const Ticks: ReadonlyArray<int> = [50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]
const Stops: ReadonlyArray<ReadonlyArray<int>> = [[0, 0, 4], [40, 11, 84], [140, 41, 129], [241, 96, 93], [252, 253, 191]]
// the colours of the original between its ground and its borders
const [Ground, Inset, Frame, Grid, Middle, Text] = ["#252528", "#1a1a1d", "#505050", "#3d3d3e", "#474748", "rgb(220, 220, 220)"]

// in place, of a length that is a power of two
const transform = (real: Float32Array, imaginary: Float32Array): void => {
    const size = real.length
    for (let index = 1, other = 0; index < size; index++) {
        let bit = size >> 1
        for (; (other & bit) !== 0; bit >>= 1) {other ^= bit}
        other ^= bit
        if (index < other) {[real[index], real[other]] = [real[other], real[index]]}
    }
    for (let length = 2; length <= size; length <<= 1) {
        const half = length >> 1
        const angle = -2.0 * Math.PI / length
        for (let step = 0; step < half; step++) {
            const [cosine, sine] = [Math.cos(angle * step), Math.sin(angle * step)]
            for (let at = step; at < size; at += length) {
                const to = at + half
                const [re, im] = [real[to] * cosine - imaginary[to] * sine, real[to] * sine + imaginary[to] * cosine]
                real[to] = real[at] - re
                imaginary[to] = imaginary[at] - im
                real[at] += re
                imaginary[at] += im
            }
        }
    }
}

// they stay while the page is open
let [chosen, scale, pinned] = [2, 1, true]

// What sounds: the last spectra, the present one with its peaks, and 20 ms of the wave
export const Analyzer = (context: PluginEditorContext, {popup, pointOf}: Widgets): Terminable & {readonly element: HTMLElement} => {
    const {sampleRate} = context.project
    const scope = context.scope()
    const {element: surface, draw} = canvas(Width, Height)
    const history = document.createElement("canvas")
    history.width = PlotWidth
    history.height = Rows
    const image = history.getContext("2d")!
    const row = image.createImageData(PlotWidth, 1)
    const highest = Math.max(sampleRate * 0.5, 40.0)
    const reach = Math.log(highest / 20.0)
    const xOf = (frequency: number): number => Left + Math.log(frequency / 20.0) / reach * PlotWidth

    let [size, hop] = Modes[chosen]
    let window = new Float32Array(size)
    let recent = new Float32Array(size)
    let [filled, fresh] = [0, 0]
    let edges = new Float32Array(PlotWidth + 1)
    let [line, peak] = [new Float32Array(size / 2), new Float32Array(size / 2)]
    const frameLength = Math.max(64, Math.round(0.02 * sampleRate))
    const building = new Float32Array(frameLength)
    const shown = new Float32Array(frameLength)
    let [collected, waiting, previous] = [0, false, 0.0]

    const choose = (mode: int): void => {
        chosen = mode
        ;[size, hop] = Modes[mode]
        window = Float32Array.from({length: size}, (_, index) => 0.5 - 0.5 * Math.cos(2.0 * Math.PI * index / (size - 1)))
        recent = new Float32Array(size)
        ;[filled, fresh] = [0, 0]
        edges = Float32Array.from({length: PlotWidth + 1}, (_, index) => 20.0 * Math.exp(index / PlotWidth * reach) * size / sampleRate)
        ;[line, peak] = [new Float32Array(size / 2), new Float32Array(size / 2)]
        image.fillStyle = "rgb(0, 0, 4)"
        image.fillRect(0, 0, PlotWidth, Rows)
        paint()
    }
    // the loudest between the edges of a column, or what lies between two of them
    const at = (levels: Float32Array, x: int): number => {
        const [from, to] = [edges[x], edges[x + 1]]
        const first = Math.max(0, Math.floor(from))
        if (to - from < 1.0 && first + 1 < levels.length) {
            const middle = 0.5 * (from + to)
            const bin = clamp(Math.floor(middle), 0, levels.length - 2)
            return levels[bin] * (1.0 - middle + bin) + levels[bin + 1] * (middle - bin)
        }
        let highest = 0.0
        for (let bin = first; bin <= Math.min(levels.length - 1, Math.ceil(to)); bin++) {highest = Math.max(highest, levels[bin])}
        return highest
    }
    const analyze = (): void => {
        const real = new Float32Array(size)
        const imaginary = new Float32Array(size)
        for (let index = 0; index < size; index++) {real[index] = recent[(filled + index) % size] * window[index]}
        transform(real, imaginary)
        const fall = 0.5 ** (hop / sampleRate / 1.2)
        for (let bin = 0; bin < line.length; bin++) {
            const level = Math.hypot(real[bin], imaginary[bin]) * 2.0 / size
            line[bin] = (20.0 * Math.log10(Math.max(level, 1e-12)) - Lowest) / (Loudest - Lowest)
            peak[bin] = Math.max(line[bin], peak[bin] * fall)
        }
        for (let x = 0; x < PlotWidth; x++) {
            const place = clamp(at(line, x), 0.0, 1.0) * 4.0
            const index = Math.min(Math.floor(place), 3)
            for (let part = 0; part < 3; part++) {
                row.data[x * 4 + part] = Stops[index][part] + (Stops[index + 1][part] - Stops[index][part]) * (place - index)
            }
            row.data[x * 4 + 3] = 255
        }
        image.drawImage(history, 0, -1)
        image.putImageData(row, 0, Rows - 1)
    }
    const take = (sample: number): void => {
        recent[filled % size] = sample
        filled++
        fresh++
        if (fresh >= hop && filled >= size) {
            analyze()
            fresh = 0
        }
        // a new wave begins where it rises through nothing
        if (waiting && previous <= 0.0 && sample > 0.0) {[waiting, collected] = [false, 0]}
        if (!waiting) {
            building[collected++] = sample
            if (collected === frameLength) {
                shown.set(building)
                waiting = true
            }
        }
        previous = sample
    }
    const paint = (): void => draw(graphics => {
        const rule = (color: string, x: number, y: number, width: number, height: number): void => {
            graphics.fillStyle = color
            graphics.fillRect(x, y, width, height)
        }
        const box = (top: int, height: int): void => {
            rule(Inset, Left, top, PlotWidth, height)
            graphics.strokeStyle = Frame
            graphics.lineWidth = 1
            graphics.strokeRect(Left + 0.5, top + 0.5, PlotWidth - 1, height - 1)
        }
        const curve = (color: string, width: number, count: int, x: (index: int) => number, y: (index: int) => number): void => {
            graphics.strokeStyle = color
            graphics.lineWidth = width
            graphics.beginPath()
            for (let index = 0; index < count; index++) {graphics.lineTo(x(index), y(index))}
            graphics.stroke()
        }
        const clipped = (top: int, height: int, content: Exec): void => {
            graphics.save()
            graphics.beginPath()
            graphics.rect(Left, top, PlotWidth, height)
            graphics.clip()
            content()
            graphics.restore()
        }
        rule(Ground, 0, 0, Width, Height)
        graphics.drawImage(history, Left, 0, PlotWidth, SpectrumHeight)
        const bottom = LineTop + LineHeight
        const yOf = (decibels: number): number => bottom - (decibels - Lowest) / (Loudest - Lowest) * LineHeight
        const ticks = Ticks.filter(frequency => frequency <= highest)
        clipped(LineTop, LineHeight, () => {
            box(LineTop, LineHeight)
            ;[-20, -40, -60, -80].forEach(decibels => rule(Grid, Left, Math.floor(yOf(decibels)), PlotWidth, 1))
            ticks.forEach(frequency => rule(Grid, Math.floor(xOf(frequency)), LineTop, 1, LineHeight))
            curve("rgb(182, 103, 0)", 1.0, PlotWidth, x => Left + x, x => bottom - at(peak, x) * LineHeight)
            curve("rgb(255, 144, 0)", 1.5, PlotWidth, x => Left + x, x => bottom - at(line, x) * LineHeight)
        })
        graphics.font = "9px sans-serif"
        graphics.textBaseline = "middle"
        graphics.fillStyle = Text
        graphics.textAlign = "center"
        ticks.forEach(frequency => graphics.fillText(frequency < 1000 ? String(frequency) : `${frequency / 1000}k`, Math.floor(xOf(frequency)), bottom + 7.5))
        graphics.textAlign = "right"
        ;[0, -20, -40, -60, -80].forEach(decibels => graphics.fillText(String(decibels), Left - 4, Math.floor(yOf(decibels)) + 0.5))
        clipped(ScopeTop, ScopeHeight, () => {
            box(ScopeTop, ScopeHeight)
            const [middle, half] = [ScopeTop + ScopeHeight * 0.5, ScopeHeight * 0.5]
            rule(Middle, Left, middle, PlotWidth, 1)
            rule(Grid, Left, middle - half * 0.5, PlotWidth, 1)
            rule(Grid, Left, middle + half * 0.5, PlotWidth, 1)
            curve("rgb(255, 144, 0)", 1.0, frameLength, index => Left + index / (frameLength - 1) * PlotWidth, index => middle - shown[index] * scale * half)
        })
        const info = (top: int, text: string): void => {
            rule("rgba(37, 37, 40, 0.65)", Left + 4, top + 4, 200, 14)
            graphics.fillStyle = Text
            graphics.textAlign = "left"
            graphics.fillText(text, Left + 8, top + 11.5)
        }
        info(0, `${size}/${hop} - RMB to change`)
        info(ScopeTop, `${scale}x - RMB to change`)
    })
    choose(chosen)
    let last = -1
    scope.context.lifecycle.own(scope.context.project.floats(ScopeKey, values => {
        const length = values.length - 1
        const count = values[0]
        if (count === last) {return}
        // the count begins again after 24 bits
        const behind = last < 0 ? 0 : Math.min((count - last + (1 << 24)) % (1 << 24), length)
        for (let index = count - behind; index < count; index++) {take(values[1 + (index + length) % length])}
        last = count
        paint()
    }))
    const pin: HTMLElement = <div className={`pin${pinned ? " on" : ""}`}>{icon("pin")}</div>
    pin.onclick = () => {
        pinned = !pinned
        pin.classList.toggle("on", pinned)
    }
    const element: HTMLElement = <div className="analyzer">{surface}{pin}</div>
    element.oncontextmenu = event => {
        event.preventDefault()
        event.stopPropagation()
        popup(pointOf(event), "Resolution", [
            ...Modes.map(([size, hop], index) => ({label: `${size} / ${hop}`, checked: index === chosen, action: () => choose(index)})),
            null, <h6>Waveform Scale</h6>,
            ...[1, 2, 3].map(value => ({
                label: `${value}x`, checked: value === scale, action: () => {
                    scale = value
                    paint()
                }
            }))
        ])
    }
    return {element, terminate: () => scope.terminate()}
}
