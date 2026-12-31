import {createElement} from "@opendaw/lib-jsx"
import {int, isDefined, Optional} from "@opendaw/lib-std"
import {Desk} from "./desk"
import {Dial, svg} from "./knob"
import {Macros, Module, Slot} from "./model"
import {Shape, Shapes} from "./shapes"
import {Cell, KnobSpec, Lengths, QuarterNote, SlotSpec, Values} from "./spec"

/** what the DSP tells of a module: its picture and its first output, of an LFO and an envelope also where it is */
export type Live = {
    readonly wave: Float32Array, readonly value: number, readonly isSounding: boolean
    readonly place: number, readonly isPlaying: boolean
}
export type ModuleView = ReturnType<typeof ModuleView>

const HistoryLength = 96
const pathOf = (shape: Shape, width: number, height: number, inset: number): string => shape.map(([x, y], index) =>
    `${index === 0 ? "M" : "L"}${(inset + x * (width - inset * 2)).toFixed(1)} ${(inset + (1 - y) * (height - inset * 2)).toFixed(1)}`).join("")

export const ModuleView = (desk: Desk, first: Module) => {
    const {model, state, colorOf} = desk
    const {uuid, spec} = first
    const {inputs, outputs, display, choices, knobs, kind, width, height} = spec
    const updates: Array<(module: Module) => void> = []
    const rows = Math.max(inputs.length, outputs.length)
    const current = {module: first}
    const title: HTMLElement = <header/>
    const element: HTMLElement = <section className="module" data-uuid={uuid}>{title}</section>
    const color = colorOf(spec.signal)
    element.style.width = `${width * Cell}px`
    element.style.height = `${height * Cell}px`
    element.style.setProperty("--own", color)
    const at = (child: HTMLElement, row: number, count: number = 1): HTMLElement => {
        child.style.top = `${row * Cell}px`
        child.style.height = `${count * Cell}px`
        element.append(child)
        return child
    }
    const set = (field: string, value: number): void => {
        model.set(current.module, field, value, true)
        desk.changed()
    }

    const slotRow = (slot: SlotSpec, index: int, isInput: boolean): void => {
        const place: Slot = {module: uuid, name: slot.name, isInput}
        const dot: HTMLElement = <i className="slot" data-slot={slot.name} data-side={isInput ? "in" : "out"}/>
        const row: HTMLElement = <div className={isInput ? "input" : "output"}>{dot}<span>{slot.label}</span></div>
        row.style.setProperty("--signal", colorOf(slot.signal))
        if (isDefined(slot.wave)) {
            row.append(svg("svg", {width: 26, height: 14, fill: "none"}, svg("path", {d: pathOf(Shapes.wave(slot.wave, slot.wave < 2 ? 1 : 2), 26, 14, 1.5), stroke: colorOf(slot.signal), "stroke-width": 1.25})) as unknown as HTMLElement)
        }
        const {tag} = slot
        if (isDefined(tag)) {
            const label: HTMLElement = <b>{typeof tag === "string" ? tag : tag.names[0]}</b>
            row.append(label)
            if (typeof tag !== "string") {
                label.classList.add("switch")
                label.onpointerdown = event => event.stopPropagation()
                label.onclick = () => set(tag.field, 1 - current.module.values[tag.field])
            }
            updates.push(({values}) => {
                label.classList.toggle("hidden", model.cablesAt(place).length > 0)
                if (typeof tag !== "string") {label.textContent = tag.names[values[tag.field]]}
            })
        }
        if (isDefined(slot.alone)) {
            const label: HTMLElement = <b>{slot.alone}</b>
            row.append(label)
            updates.push(() => label.classList.toggle("hidden",
                !inputs.every(({name}) => (model.cablesAt({module: uuid, name, isInput: true}).length > 0) === (name === slot.name))))
        }
        updates.push(() => dot.classList.toggle("wired", model.cablesAt(place).length > 0))
        at(row, 1 + index)
    }
    inputs.forEach((slot, index) => slotRow(slot, index, true))
    outputs.forEach((slot, index) => slotRow(slot, index, false))

    const offsetOf = (module: Module, field: string): number => {
        const {picked} = state
        return model.linksOf(module, field).filter(({macro}) => !isDefined(picked) || macro === picked).reduce((sum, {amount}) => sum + amount, 0)
    }
    const knobView = ({field: name, label}: KnobSpec): HTMLElement => {
        const dial = Dial()
        const [text, value]: ReadonlyArray<HTMLElement> = [<h5>{label}</h5>, <span className="value"/>]
        const cell: HTMLElement = <div className="knob">{text}{value}</div>
        cell.insertBefore(dial.element, value)
        desk.control(cell, uuid, name, {pixels: 160, ...(kind.name === "Range" ? {step: 0.5} : {})})
        updates.push(module => {
            const field = desk.shownField(module, name)
            const spec = Values.fieldOf(module.spec, field)
            const [takes, offset, isPicking] = [Macros.takes(module.spec, field), offsetOf(module, field), isDefined(state.picked)]
            const anchor = spec.min < 0 && spec.type !== "exponential" && spec.unit !== "dB" ? 0.5 : 0
            dial.set(field === "sync" ? (module.values.sync - 1) / (Lengths.length - 2) : Values.unitOf(spec, module.values[field]), anchor, takes ? offset : 0)
            cell.classList.toggle("moved", takes && offset !== 0)
            cell.classList.toggle("fixed", isPicking && !takes)
            value.textContent = !isPicking ? desk.printed(module, name) : takes ? `${offset > 0 ? "+" : ""}${Math.round(offset * 100)}%` : ""
        })
        return cell
    }
    const sliderView = (index: int): void => {
        const name = `level${index + 1}`
        const [bar, move, handle, text]: ReadonlyArray<HTMLElement> = [<i className="bar"/>, <i className="move"/>, <i className="handle"/>, <span/>]
        const slider: HTMLElement = <div className="slider">{bar}{move}{handle}{text}</div>
        desk.control(slider, uuid, name, {pixels: 74, isHorizontal: true})
        updates.push(module => {
            const [level, offset] = [module.values[name], offsetOf(module, name)]
            const end = Math.min(1, Math.max(0, level + offset))
            bar.style.width = `${level * 100}%`
            handle.style.left = `${level * 100}%`
            move.style.left = `${Math.min(level, end) * 100}%`
            move.style.width = `${Math.abs(end - level) * 100}%`
            slider.classList.toggle("moved", offset !== 0)
            text.textContent = isDefined(state.picked) ? `${offset > 0 ? "+" : ""}${Math.round(offset * 100)}%` : `${Math.round(level * 100)}%`
        })
        at(slider, 1 + index)
    }

    const canvas: HTMLCanvasElement = <canvas/>
    const history: Array<number> = []
    const isHistory = kind.name === "SampleHold" || kind.name === "Quantize" || kind.name === "Glide"
    const isWave = kind.name === "Supersaw" || kind.name === "Noise" || kind.name === "Shaper" || kind.name === "Scope"
    const shapeOf = (live: Optional<Live>): Shape => {
        // a sketch until something sounds
        if (!isDefined(live) || !(isHistory || (isWave && live.isSounding))) {return kind.name === "Scope" ? [[0, 0.5], [1, 0.5]] : Shapes.of(current.module)}
        const values = isWave ? Array.from(live.wave) : history
        if (values.length < 2) {return Shapes.of(current.module)}
        // sound lies around 0, a pitch fills the picture by itself
        const [low, high] = [Math.min(...values), Math.max(...values)]
        const [bottom, top] = isWave ? [-Math.max(1, -low, high), Math.max(1, -low, high)] : high - low < 0.1 ? [low - 0.5, high + 0.5] : [low, high]
        const last = isWave ? values.length - 1 : HistoryLength - 1
        return values.map((value, index) => [(index + last + 1 - values.length) / last, (value - bottom) / (top - bottom)])
    }
    // the picture of an LFO has two periods, the dot runs through both
    const turn = {phase: 0, second: false}
    const placeOf = ({value, place, isPlaying}: Live): number => {
        if (kind.name === "Envelope") {return Shapes.envelopeAt(current.module, value, place)}
        turn.second = isPlaying && turn.second !== place < turn.phase
        turn.phase = isPlaying ? place : 0
        return (place + (turn.second ? 1 : 0)) / 2
    }
    const draw = (live?: Live): void => {
        if (display === 0) {return}
        if (isDefined(live) && isHistory && live.isSounding) {
            history.push(live.value)
            if (history.length > HistoryLength) {history.shift()}
        }
        const [w, h] = [width * Cell - 16, display * Cell - 4]
        const ratio = Math.max(1, state.zoom) * devicePixelRatio
        const [pixelsX, pixelsY] = [Math.round(w * ratio), Math.round(h * ratio)]
        if (canvas.width !== pixelsX || canvas.height !== pixelsY) {[canvas.width, canvas.height] = [pixelsX, pixelsY]}
        const graphics = canvas.getContext("2d")
        if (graphics === null) {return}
        graphics.setTransform(ratio, 0, 0, ratio, 0, 0)
        graphics.clearRect(0, 0, w, h)
        graphics.fillStyle = desk.context.theme.grid(0.12)
        graphics.fillRect(0, Math.round(h / 2), w, 1)
        const shape = shapeOf(live)
        const path = new Path2D(pathOf(shape, w, h, 4))
        graphics.strokeStyle = color
        graphics.lineWidth = 1.5
        graphics.lineJoin = "round"
        if (Shapes.isFilled(current.module)) {
            const area = new Path2D(path)
            area.lineTo(w - 4, h)
            area.lineTo(4, h)
            graphics.fillStyle = colorOf(spec.signal, 0.14)
            graphics.fill(area)
        }
        graphics.stroke(path)
        // where an envelope or an LFO is now
        if (isDefined(live) && (kind.name === "Envelope" || kind.name === "Lfo")) {
            const x = placeOf(live)
            if (!live.isPlaying) {return}
            graphics.fillStyle = "white"
            graphics.beginPath()
            graphics.arc(4 + x * (w - 8), 4 + (1 - Shapes.heightAt(shape, x)) * (h - 8), 3, 0, Math.PI * 2)
            graphics.fill()
        }
    }
    if (display > 0) {
        const holder = at(<div className="display">{canvas}</div>, 1 + rows, display)
        holder.style.setProperty("height", `${display * Cell - 4}px`)
        holder.style.setProperty("top", `${(1 + rows) * Cell + 2}px`)
    }
    choices.forEach(({field, names}, index) => {
        const options = names.map((name, value): HTMLElement => {
            const option: HTMLElement = <span>{name}</span>
            option.onpointerdown = event => event.stopPropagation()
            // Hz or a note length: the knob beside it shows which one
            option.onclick = () => set(field, field === "sync" && value === 1 ? Math.max(current.module.values.sync, 0) || QuarterNote : value)
            return option
        })
        updates.push(({values}) => options.forEach((option, value) => option.classList.toggle("active", Math.min(values[field], names.length - 1) === value)))
        at(<div className="choices">{options}</div>, 1 + rows + display + index)
    })
    knobs.forEach((line, index) => at(<div className="knobs">{line.map(knobView)}</div>, 1 + rows + display + choices.length + index * 3, 3))
    if (spec.sliders) {inputs.forEach((_, index) => sliderView(index))}
    if (spec.number) {
        const number: HTMLElement = <div className="number"/>
        desk.control(number, uuid, "value", {pixels: 160, step: 0.5})
        updates.push(module => {
            const offset = offsetOf(module, "value")
            number.textContent = isDefined(state.picked) ? `${offset > 0 ? "+" : ""}${Math.round(offset * 100)}%` : desk.printed(module, "value")
            number.classList.toggle("moved", offset !== 0)
        })
        at(number, 1)
    }
    return {
        uuid, spec, element, title, draw,
        update: (module: Module): void => {
            current.module = module
            title.textContent = module.title
            element.style.left = `${module.x * Cell}px`
            element.style.top = `${module.y * Cell}px`
            updates.forEach(update => update(module))
            draw()
        }
    }
}
