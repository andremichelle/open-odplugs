import {createElement} from "@opendaw/lib-jsx"
import {Dragging, Events} from "@opendaw/lib-dom"
import {Exec, Option} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {
    Box, Detents, Height, KnobReach, Lever, paintBall, paintKnob, paintLamp, paintLever, paintSlider, paintStack, Push,
    RateLamp, Row, RowSize, Shade, Slider, Stack, Top, track, Turn, Width
} from "./panel"

type Paint = (graphics: CanvasRenderingContext2D) => void
type Part = { readonly element: HTMLElement, readonly update: Exec }

const PixelsPerMillimetre = 192.0 / Height

// for the switches, a slider or knob shows its value in the same place
const Hints: Readonly<Record<string, string>> = {
    pwmSource: "What moves the pulse width",
    subMode: "Octave of the sub-oscillator",
    vcaMode: "What opens the amplifier",
    trigger: "What starts the envelope",
    portaMode: "AUTO glides between overlapping notes",
    transpose: "Octave down or up"
}

/** the controls of the panel, placed in the millimetres of the real one */
export class Controls {
    readonly #context: PluginEditorContext
    readonly #factory: DefaultFactory

    constructor(context: PluginEditorContext) {
        this.#context = context
        this.#factory = DefaultFactory.of(context)
    }

    /** a canvas of `width` and `height` millimetres, painted in them, the origin lies `x` and `y` inside its corner */
    display(width: number, height: number, x: number, y: number, paint: Paint): PluginEditorContext.Display {
        return this.#factory.canvas(({context: graphics, width: columns, height: rows}) => {
            graphics.setTransform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
            graphics.clearRect(0.0, 0.0, columns, rows)
            // each axis on its own, the canvas is rounded to whole pixels
            const [scaleX, scaleY] = [columns / width, rows / height]
            graphics.setTransform(scaleX, 0.0, 0.0, scaleY, x * scaleX, y * scaleY)
            paint(graphics)
        })
    }

    slider(slider: Slider): HTMLElement {
        const {edit, lifecycle, parameters, ui} = this.#context
        const {field, x, short} = slider
        const {channel, bottom, half, full, zero, height} = track(slider)
        const parameter = parameters.number(field)
        const {element, update} = this.#part({x: x - half, y: channel, width: half * 2.0, height: bottom - channel}, Shade,
            graphics => paintSlider(graphics, slider, parameter.getControlledUnitValue()))
        lifecycle.own(parameter.catchupAndSubscribe(update))
        // beside the cap the press puts it under the pointer, before the drag of the host takes the value it starts from
        lifecycle.own(Events.subscribe(element, "pointerdown", ({button, buttons, ctrlKey, isPrimary, clientY}: PointerEvent) => {
            if (button !== 0 || buttons !== 1 || ctrlKey || !isPrimary) {return}
            const {top, height: pixels} = element.getBoundingClientRect()
            const y = channel + (clientY - top) / pixels * (bottom - channel)
            const cap = zero + (full - zero) * parameter.getControlledUnitValue()
            if (Math.abs(y - cap) <= height * 0.5) {return}
            edit(() => parameter.setUnitValue(Math.min(1.0, Math.max(0.0, (zero - y) / (zero - full)))), false)
            this.#context.mark()
        }))
        // the cap follows the pointer
        return ui.parameter(element, parameter, {guide: {trackLength: (zero - full) * PixelsPerMillimetre, ratio: 1.0}, offset: short ? 0 : 1})
    }

    knob({field, x, y}: Turn): HTMLElement {
        const {lifecycle, parameters, ui} = this.#context
        const parameter = parameters.number(field)
        const {element, update} = this.#round(x, y,
            graphics => paintKnob(graphics, (parameter.getControlledUnitValue() - 0.5) * Math.PI * 5.0 / 3.0))
        lifecycle.own(parameter.catchupAndSubscribe(update))
        return ui.parameter(element, parameter, field === "tune" ? {guide: {snap: {threshold: 0.5}}} : {})
    }

    rotary({field, x, y, labels}: Turn & { labels: ReadonlyArray<Box> }): ReadonlyArray<HTMLElement> {
        const {lifecycle, parameters, ui} = this.#context
        const parameter = parameters.number(field)
        const {element, update} = this.#round(x, y,
            graphics => paintKnob(graphics, Detents[Math.round(parameter.getControlledValue())]))
        lifecycle.own(parameter.catchupAndSubscribe(update))
        return [ui.parameter(element, parameter), ...this.#labels(parameter, labels)]
    }

    /** a slide switch with its positions above each other, also chosen by their labels */
    stack({field, x, detents, labels}: Stack): ReadonlyArray<HTMLElement> {
        const {lifecycle, parameters, ui} = this.#context
        const {channel, bottom, half} = track({short: false})
        const parameter = parameters.number(field)
        const {element, update} = this.#part({x: x - half, y: channel, width: half * 2.0, height: bottom - channel}, Shade,
            graphics => paintStack(graphics, detents[Math.round(parameter.getControlledValue())] - channel))
        this.#slide(element, parameter, detents.map(detent => detent - channel), bottom - channel, false)
        lifecycle.ownAll(parameter.catchupAndSubscribe(update), ui.tooltip(element, () => Hints[field]))
        return [ui.parameter(element, parameter, {change: false}), ...this.#labels(parameter, labels)]
    }

    /** a switch with three positions side by side */
    row({field, x, y}: Row): HTMLElement {
        const {lifecycle, parameters, ui} = this.#context
        const {width, height} = RowSize
        const parameter = parameters.number(field)
        // the labels above the slot belong to the click area
        const above = 4.0
        const {element, update} = this.#part({x: x - width * 0.5, y: y - height * 0.5 - above, width, height: height + above}, 0.0,
            graphics => {
                graphics.translate(0.0, above)
                paintBall(graphics, Math.round(parameter.getControlledValue()))
            })
        this.#slide(element, parameter, [-1, 0, 1].map(step => width * 0.5 + step * RowSize.pitch), width, true)
        lifecycle.ownAll(parameter.catchupAndSubscribe(update), ui.tooltip(element, () => Hints[field]))
        return ui.parameter(element, parameter, {change: false})
    }

    /** the lever: dragged sideways it bends, forward it pushes, and it springs back when let go */
    bender(): ReadonlyArray<HTMLElement> {
        const {edit, lifecycle, parameters, ui} = this.#context
        const [bend, push] = [parameters.number("bend"), parameters.number("push")]
        const {element, update} = this.#part(Lever, 0.0,
            graphics => paintLever(graphics, bend.getControlledValue(), push.getControlledValue()))
        const arrow = this.#place(<div className="control"/>, Push)
        // written and not reverted: a revert may take back what others left open, a running recording for one
        const spring = (): void => {
            edit(() => {
                bend.setValue(0.0)
                push.setValue(0.0)
            }, false)
            this.#context.mark()
        }
        lifecycle.ownAll(
            bend.catchupAndSubscribe(update),
            push.catchupAndSubscribe(update),
            ui.tooltip(element, () => "Drag sideways to bend, up for vibrato"),
            ui.tooltip(arrow, () => "Vibrato, right-click to automate"),
            Dragging.attach(element, ({clientX: startX, clientY: startY}) => {
                this.#context.mark()
                const clamp = (value: number, min: number): number => Math.min(1.0, Math.max(min, value))
                return Option.wrap({
                    update: ({clientX, clientY}) => edit(() => {
                        bend.setValue(clamp((clientX - startX) / 40.0, -1.0))
                        push.setValue(clamp((startY - clientY) / 40.0, 0.0))
                    }, false),
                    cancel: spring,
                    approve: spring
                })
            })
        )
        return [ui.parameter(element, bend, {change: false}), ui.parameter(arrow, push, {change: false})]
    }

    /** the lamp of the modulator */
    lamp(): { readonly element: HTMLElement, readonly show: (on: boolean) => void } {
        const {x, y, width, height} = RateLamp
        const state = {lit: false}
        const glow = 1.6
        const {element, update} = this.display(width + glow * 2.0, height + glow * 2.0, glow, glow, graphics => paintLamp(graphics, state.lit))
        const show = (on: boolean): void => {
            if (on === state.lit) {return}
            state.lit = on
            update()
        }
        return {element: this.#place(<div className="lamp">{element}</div>,
            {x: x - glow, y: y - glow, width: width + glow * 2.0, height: height + glow * 2.0}), show}
    }

    #place(element: HTMLElement, {x, y, width, height}: Box): HTMLElement {
        element.style.left = `${x / Width * 100.0}%`
        element.style.top = `${(y - Top) / Height * 100.0}%`
        element.style.width = `${width / Width * 100.0}%`
        element.style.height = `${height / Height * 100.0}%`
        return element
    }

    /** a control filling `box`, its canvas reaches `overhang` beyond it on every side */
    #part(box: Box, overhang: number, paint: Paint): Part {
        const {width, height} = box
        const [columns, rows] = [width + overhang * 2.0, height + overhang * 2.0]
        const {element, update} = this.display(columns, rows, overhang, overhang, paint)
        element.style.left = `${-overhang / width * 100.0}%`
        element.style.top = `${-overhang / height * 100.0}%`
        element.style.width = `${columns / width * 100.0}%`
        element.style.height = `${rows / height * 100.0}%`
        return {element: this.#place(<div className="control">{element}</div>, box), update}
    }

    #round(x: number, y: number, paint: Paint): Part {
        const side = KnobReach * 2.0
        return this.#part({x: x - KnobReach, y: y - KnobReach, width: side, height: side}, Shade, graphics => {
            graphics.translate(KnobReach, KnobReach)
            paint(graphics)
        })
    }

    #labels(parameter: PluginEditorContext.Parameter<number>, labels: ReadonlyArray<Box>): ReadonlyArray<HTMLElement> {
        const {lifecycle, ui} = this.#context
        return labels.map((box, value) => {
            const label = this.#place(<div className="control"/>, box)
            lifecycle.own(ui.choice(label, parameter, value))
            return label
        })
    }

    /** drags a switch between its `detents`, in millimetres on a side of `length`. A click takes the third under the pointer */
    #slide(element: HTMLElement, parameter: PluginEditorContext.Parameter<number>, detents: ReadonlyArray<number>, length: number,
           across: boolean): void {
        const {edit, lifecycle} = this.#context
        lifecycle.own(Dragging.attach(element, press => {
            const {left, top, width, height} = element.getBoundingClientRect()
            const at = ({clientX, clientY}: Dragging.Event | PointerEvent): number =>
                (across ? (clientX - left) / width : (clientY - top) / height) * length
            const start = at(press)
            const from = parameter.getValue()
            let moved = false
            const choose = (value: number): void => {
                if (value !== parameter.getValue()) {edit(() => parameter.setValue(value), false)}
            }
            this.#context.mark()
            return Option.wrap({
                update: (event: Dragging.Event) => {
                    const way = at(event) - start
                    moved ||= Math.abs(way) > 1.0
                    if (!moved) {return}
                    const distances = detents.map(detent => Math.abs(detents[from] + way - detent))
                    choose(distances.indexOf(Math.min(...distances)))
                },
                approve: () => {
                    if (!moved) {choose(Math.min(detents.length - 1, Math.max(0, Math.floor(start / length * detents.length))))}
                    this.#context.mark()
                },
                cancel: () => {
                    choose(from)
                    this.#context.mark()
                }
            })
        }))
    }
}
