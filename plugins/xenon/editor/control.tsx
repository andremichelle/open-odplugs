import {createElement} from "@opendaw/lib-jsx"
import {clamp, Exec, int, Nullable, Procedure, unitValue} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {Modulation, Sources, Targets} from "./modulation"
import type {Entry} from "./values"

const [Bright, Faint] = ["#e8e8e8", "#34363a"]
// a wheel turned without a rest is one step of undo
const WheelRest = 400

type Construct = {
    readonly context: PluginEditorContext
    readonly modulation: Modulation
    readonly entry: Entry
    /** where a target stands with its modulation, from 0 to 1 */
    readonly live: (target: int) => unitValue
    /** called whenever that moves */
    readonly follow: Procedure<Exec>
}

// A value of the page: its name, its number and nine dots. A drag, the wheel, a double click and, where it has choices, a click
// change it. While a source is chosen they set how far that source moves it
export const Control = ({context, modulation, entry: {name, label, text, initial, steps}, live, follow}: Construct): HTMLElement => {
    const {lifecycle, parameters, ui} = context
    const {armed, pointed} = modulation
    const isSwitch = name === "keyTrack"
    const parameter = isSwitch ? parameters.boolean(name) : parameters.number(name)
    const target = Targets.indexOf(name)
    const assignable = (): boolean => armed.getValue() === null || target !== -1
    const [value, unit]: ReadonlyArray<HTMLElement> = [<span className="number"/>, <span className="unit"/>]
    const dots = DefaultFactory.of(context).canvas(({context: graphics, devicePixelRatio: ratio, width}) => {
        const toX = (normal: number): number => width * 0.5 + (clamp(normal, 0.0, 1.0) * 32.0 - 16.0) * ratio
        const dot = (x: number, y: number, radius: number, color: string): void => {
            graphics.fillStyle = color
            graphics.beginPath()
            graphics.arc(x, y * ratio, radius * ratio, 0.0, Math.PI * 2.0)
            graphics.fill()
        }
        const normal = parameter.getControlledUnitValue()
        const lit = Math.round(normal * 8.0)
        for (let index = 0; index <= 8; index++) {dot(toX(index / 8.0), 3.0, index === lit ? 1.4 : 1.0, index <= lit ? Bright : Faint)}
        if (target === -1) {return}
        const source = armed.getValue()
        if (source === null) {
            const strongest = modulation.strongest(name)
            if (strongest !== null) {dot(toX(live(target)), 9.0, 1.3, Sources[strongest].color)}
            return
        }
        const depth = modulation.depth(name, source).getValue()
        if (depth === 0.0) {return}
        graphics.strokeStyle = Sources[source].color
        graphics.lineWidth = ratio
        graphics.beginPath()
        graphics.moveTo(toX(normal), 9.0 * ratio)
        graphics.lineTo(toX(normal + depth), 9.0 * ratio)
        graphics.stroke()
    })
    const element: HTMLElement = <div className="control"><h3>{label}</h3><div className="value">{value}{unit}</div>{dots.element}</div>
    const store = (normal: number, mark: boolean): void => {
        const next = clamp(steps === 0 ? normal : Math.round(normal * steps) / steps, 0.0, 1.0)
        if (next !== parameter.getUnitValue()) {context.edit(() => parameter.setUnitValue(next), mark)}
    }
    let drag: Nullable<{readonly y: number, readonly start: number, readonly source: Nullable<int>, moved: boolean}> = null
    element.onpointerdown = event => {
        // a click with ctrl opens the menu on macOS
        if (event.button !== 0 || event.ctrlKey || !assignable()) {return}
        element.setPointerCapture(event.pointerId)
        const source = armed.getValue()
        drag = {y: event.clientY, source, moved: false, start: source === null ? parameter.getUnitValue() : modulation.depth(name, source).getValue()}
        element.classList.add("dragged")
    }
    element.onpointermove = ({clientY, shiftKey}) => {
        if (drag === null) {return}
        const {y, start, source} = drag
        const travel = y - clientY
        drag.moved ||= Math.abs(travel) > 2.0
        if (source !== null) {
            const depth = clamp(start + travel / (shiftKey ? 600.0 : 120.0), -1.0, 1.0)
            context.edit(() => modulation.depth(name, source).setValue(Math.abs(depth) < 0.005 ? 0.0 : depth), false)
        } else if (steps > 0) {
            store(start + Math.round(travel / 12.0) / steps, false)
        } else {
            store(start + travel / (shiftKey ? 600.0 : 150.0), false)
        }
    }
    const release = (): void => {
        if (drag === null) {return}
        const {source, moved} = drag
        drag = null
        element.classList.remove("dragged")
        // a click steps to the next choice, after the last comes the first
        if (source === null && steps > 0 && !moved) {
            const normal = parameter.getUnitValue()
            store(normal >= 1.0 ? 0.0 : normal + 1.0 / steps, false)
        }
        context.mark()
    }
    element.onpointerup = element.onpointercancel = element.onlostpointercapture = release
    element.ondblclick = () => {
        if (!assignable()) {return}
        const source = armed.getValue()
        context.edit(() => {
            if (source !== null) {
                modulation.depth(name, source).setValue(0.0)
            } else if (isSwitch) {
                parameters.boolean(name).setValue(initial === 1.0)
            } else {
                parameters.number(name).setValue(initial)
            }
        })
    }
    let resting = 0
    element.addEventListener("wheel", event => {
        if (armed.getValue() !== null) {return}
        event.preventDefault()
        const way = -Math.sign(event.deltaY)
        if (way === 0) {return}
        store(parameter.getUnitValue() + way * (steps > 0 ? 1.0 / steps : event.shiftKey ? 0.002 : 0.02), false)
        clearTimeout(resting)
        resting = window.setTimeout(() => context.mark(), WheelRest)
    }, {passive: false})
    const update = (): void => {
        [value.textContent, unit.textContent] = text(Number(parameter.getControlledValue()))
        element.classList.toggle("fixed", !assignable())
        dots.update()
    }
    lifecycle.ownAll(parameter.subscribe(update), armed.subscribe(update), {terminate: () => clearTimeout(resting)})
    if (name === "position") {lifecycle.own(pointed.subscribe(owner => element.classList.toggle("pointed", owner.getValue())))}
    if (target !== -1) {
        lifecycle.ownAll(...Sources.map((_, source) => modulation.depth(name, source).subscribe(update)))
        follow(() => {if (armed.getValue() === null && modulation.strongest(name) !== null) {dots.update()}})
    }
    update()
    return ui.parameter(element, parameter, {change: false, flyout: false})
}
