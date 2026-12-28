import {createElement} from "@opendaw/lib-jsx"
import {Dragging} from "@opendaw/lib-dom"
import {Exec, Option, Provider} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {
    Dial, KnobReach, LargeKnobReach, paintKey, paintKnob, paintLamp, paintSwitch, paintWaveform, patternAngle, patternLabelAt,
    Point, Switch
} from "./panel"
import {Patterns} from "./patterns"
import {PatternCount} from "./shared"

type Paint = (graphics: CanvasRenderingContext2D) => void
/** an element of the panel and what repaints it */
export type Part = { readonly element: HTMLElement, readonly update: Exec }
type Box = { readonly x: number, readonly y: number, readonly width: number, readonly height: number }

const Hints: Readonly<Record<string, string>> = {
    tuning: "Pitch, up to a fifth down or up",
    cutoff: "Where the filter opens to",
    resonance: "Resonance, and the shape of the accent's sweep",
    envMod: "How far the envelope opens the filter",
    decay: "Decay of the envelope. Accented notes always have the shortest",
    accent: "Strength of the accent: notes from velocity 100 (79 %) have it",
    volume: "Volume, off at the left end"
}
const Waveforms = ["Saw", "Square"] as const

/** the controls of the machine, placed in millimetres on a panel of `width` and `height` */
export class Controls {
    readonly #context: PluginEditorContext
    readonly #factory: DefaultFactory
    readonly #width: number
    readonly #height: number

    constructor(context: PluginEditorContext, width: number, height: number) {
        this.#context = context
        this.#factory = DefaultFactory.of(context)
        this.#width = width
        this.#height = height
    }

    place(element: HTMLElement, {x, y, width, height}: Box): HTMLElement {
        element.style.left = `${x / this.#width * 100.0}%`
        element.style.top = `${y / this.#height * 100.0}%`
        element.style.width = `${width / this.#width * 100.0}%`
        element.style.height = `${height / this.#height * 100.0}%`
        return element
    }

    /** a canvas of `width` and `height` millimetres, painted in them, the origin lies `origin` inside its corner */
    display(width: number, height: number, origin: number, paint: Paint): PluginEditorContext.Display {
        return this.#factory.canvas(({context: graphics, width: columns, height: rows}) => {
            graphics.setTransform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
            graphics.clearRect(0.0, 0.0, columns, rows)
            // each axis on its own, the canvas is rounded to whole pixels
            const [scaleX, scaleY] = [columns / width, rows / height]
            graphics.setTransform(scaleX, 0.0, 0.0, scaleY, origin * scaleX, origin * scaleY)
            paint(graphics)
        })
    }

    dial({field, x, y, large}: Dial): HTMLElement {
        const {lifecycle, parameters, ui} = this.#context
        const parameter = parameters.number(field)
        const {element, update} = this.#round({x, y}, large ? LargeKnobReach : KnobReach,
            graphics => paintKnob(graphics, parameter.getControlledUnitValue(), large))
        lifecycle.ownAll(parameter.catchupAndSubscribe(update), ui.tooltip(element, () => Hints[field]))
        return ui.parameter(element, parameter)
    }

    /** a large knob for `count` values of a plain field from 1 */
    counter({x, y}: Point, count: number, get: Provider<number>, set: (value: number) => void, hint: Provider<string>): Part {
        const {edit, lifecycle, ui} = this.#context
        const display = this.#round({x, y}, LargeKnobReach,
            graphics => paintKnob(graphics, (get() - 1) / (count - 1), true))
        lifecycle.ownAll(
            ui.tooltip(display.element, hint),
            Dragging.attach(display.element, ({clientY: start}) => {
                const before = get()
                return Option.wrap({
                    update: ({clientY}) => {
                        const value = Math.min(count, Math.max(1, before + Math.round((start - clientY) / 8.0)))
                        if (value !== get()) {edit(() => set(value), false)}
                    },
                    cancel: () => this.#context.revert(),
                    approve: () => this.#context.mark()
                })
            })
        )
        return display
    }

    waveform(x: number, y: number): HTMLElement {
        const {lifecycle, parameters, ui} = this.#context
        const parameter = parameters.number("waveform")
        const {element: canvas, update} = this.display(Switch.width, Switch.height, 0.0,
            graphics => paintWaveform(graphics, parameter.getControlledValue() >= 0.5))
        const element = this.place(<div className="control">{canvas}</div>, {...Switch, x, y})
        Waveforms.forEach((name, value) => {
            const half: HTMLElement = <div className="half"/>
            element.appendChild(half)
            lifecycle.ownAll(ui.choice(half, parameter, value), ui.tooltip(half, () => name))
        })
        lifecycle.own(parameter.catchupAndSubscribe(update))
        return ui.parameter(element, parameter, {change: false})
    }

    /** the switch with OFF and the patterns around it */
    patternSwitch(center: Point, patterns: Patterns): ReadonlyArray<HTMLElement> {
        const {lifecycle, ui} = this.#context
        const {parameter} = patterns
        const {element, update} = this.#round(center, LargeKnobReach,
            graphics => paintSwitch(graphics, patternAngle(Math.round(parameter.getControlledValue()))))
        lifecycle.ownAll(parameter.catchupAndSubscribe(update),
            ui.tooltip(element, () => "The pattern that plays with the transport. Held notes transpose it"))
        const labels = Array.from({length: PatternCount + 1}, (_, value) => {
            const at = patternLabelAt(center, value)
            const label = this.place(<div className="control"/>, {x: at.x - 2.3, y: at.y - 2.3, width: 4.6, height: 4.6})
            label.onclick = () => patterns.choose(value)
            lifecycle.own(ui.tooltip(label, () => value === 0 ? "No pattern, only notes play" : `Pattern ${value}, from the next bar`))
            return label
        })
        return [ui.parameter(element, parameter), ...labels]
    }

    /** a switch for the values of `parameter` at `angles`, with a click area at each of `labels` */
    rotary(center: Point, parameter: PluginEditorContext.Parameter<number>, angles: ReadonlyArray<number>,
           labels: ReadonlyArray<Box>, hint: string): ReadonlyArray<HTMLElement> {
        const {lifecycle, ui} = this.#context
        const {element, update} = this.#round(center, LargeKnobReach,
            graphics => paintSwitch(graphics, angles[Math.round(parameter.getControlledValue())]))
        lifecycle.ownAll(parameter.catchupAndSubscribe(update), ui.tooltip(element, () => hint))
        return [ui.parameter(element, parameter), ...labels.map((box, value) => {
            const label = this.place(<div className="control"/>, box)
            lifecycle.own(ui.choice(label, parameter, value))
            return label
        })]
    }

    key(box: Box, hint: Provider<string>, press: Exec, release: Exec = () => {}): HTMLElement {
        const {lifecycle, ui} = this.#context
        const state = {down: false}
        const {element: canvas, update} = this.display(box.width, box.height, 0.0,
            graphics => paintKey(graphics, box.width, box.height, state.down))
        const element = this.place(<div className="control">{canvas}</div>, box)
        const set = (down: boolean): void => {
            if (state.down === down) {return}
            state.down = down
            update()
            if (down) {press()} else {release()}
        }
        element.onpointerdown = ({button, pointerId}: PointerEvent): void => {
            if (button !== 0) {return}
            element.setPointerCapture(pointerId)
            set(true)
        }
        element.onpointerup = () => set(false)
        element.onpointercancel = () => set(false)
        lifecycle.ownAll(ui.tooltip(element, hint), {terminate: () => set(false)})
        return element
    }

    /** a lamp that shows `on` whenever it is updated */
    lamp({x, y}: Point, on: Provider<boolean>): Part {
        const state = {lit: false}
        const {element, update} = this.display(7.0, 7.0, 3.5, graphics => paintLamp(graphics, state.lit))
        return {
            element: this.place(<div className="lamp">{element}</div>, {x: x - 3.5, y: y - 3.5, width: 7.0, height: 7.0}),
            update: () => {
                const lit = on()
                if (lit === state.lit) {return}
                state.lit = lit
                update()
            }
        }
    }

    #round({x, y}: Point, reach: number, paint: Paint): Part {
        const {element, update} = this.display(reach * 2.0, reach * 2.0, reach, paint)
        const side = reach * 2.0
        return {element: this.place(<div className="control">{element}</div>, {x: x - reach, y: y - reach, width: side, height: side}), update}
    }
}
