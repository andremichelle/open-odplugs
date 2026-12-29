import {createElement} from "@opendaw/lib-jsx"
import {Exec, int, isDefined, Nullable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import type {Bounds} from "./assets"
import {isPlain, Named} from "./names"
import {place} from "./skin"

const Svg = "http://www.w3.org/2000/svg"
// how the frames of a knob lie in their picture
const Frames = 129
const WheelFrames = 65
const Columns = 13
// the marks around a knob leave this much free to each side of the bottom, in degrees
const Gap = 44.0

// where a picture of a knob begins, its size, where its middle is and how far the marks reach
const Knobs = {
    "4x4_a": {inlay: [0, 1], size: [6, 6], middle: 24 / 56, reach: 0.39},
    "5x5_a": {inlay: [0, 1], size: [7, 7], middle: 28 / 64, reach: 0.42},
    "6x6_a": {inlay: [1, 1], size: [6, 8], middle: 32 / 72, reach: 0.42},
    "6x6_b": {inlay: [1, 1], size: [6, 8], middle: 32 / 72, reach: 0.42},
    "8x8_a": {inlay: [1, 1], size: [8, 10], middle: 40 / 88, reach: 0.46},
    "8x8_b": {inlay: [1, 1], size: [8, 10], middle: 40 / 88, reach: 0.46}
} as const

export type Knob = keyof typeof Knobs
export type Controls = ReturnType<typeof Controls>
export type Entry = PluginEditorContext.MenuEntry
type Paint = (graphics: CanvasRenderingContext2D, width: number, height: number, ratio: number) => void

export const line = (path: string, width: number, height: number): HTMLElement => {
    const svg = document.createElementNS(Svg, "svg")
    const element = document.createElementNS(Svg, "path")
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`)
    element.setAttribute("d", path)
    svg.append(element)
    return svg as unknown as HTMLElement
}
const marks = ([, , width, height]: Bounds, middle: number, reach: number, count: int): HTMLElement => {
    const from = height * middle
    const path = Array.from({length: count}, (_, index) => {
        const angle = (Gap + (360.0 - 2.0 * Gap) * index / (count - 1)) * Math.PI / 180.0
        return `M${width * 0.5} ${from}L${(width * (0.5 + reach * Math.sin(angle))).toFixed(3)} ${(from + width * reach * Math.cos(angle)).toFixed(3)}`
    }).join("")
    const element = line(path, width, height)
    element.setAttribute("stroke-width", String(height / 50.0))
    return element
}
const showFrame = (element: HTMLElement, unit: number, frames: int): void => {
    const frame = Math.round(unit * (frames - 1))
    const rows = Math.ceil(frames / Columns)
    element.style.backgroundPosition = `${(frame % Columns) / (Columns - 1) * 100.0}% ${Math.floor(frame / Columns) / (rows - 1) * 100.0}%`
}

// The controls of Odin, made of its own graphics. A name leads to a parameter or to a plain field of the box, whichever it is
export const Controls = (context: PluginEditorContext) => {
    const {fields, lifecycle, parameters, ui} = context
    const factory = DefaultFactory.of(context)

    const read = (name: string): number => isPlain(name) ? fields.number(name).getValue() : parameters.number(name).getControlledValue()
    const isOn = (name: string): boolean => parameters.boolean(name).getControlledValue()
    // inside an edit
    const store = (name: string, value: number): void => isPlain(name) ? fields.number(name).setValue(value) : parameters.number(name).setValue(value)
    const write = (name: string, value: number): void => context.edit(() => store(name, value))
    // calls `update` now and whenever one of the numbers changes
    const watch = (names: ReadonlyArray<string>, update: Exec): void => {
        names.forEach(name => lifecycle.own(isPlain(name) ? fields.number(name).subscribe(update) : parameters.number(name).subscribe(update)))
        update()
    }
    const watchSwitch = (name: string, update: (on: boolean) => void): void =>
        void lifecycle.own(parameters.boolean(name).catchupAndSubscribe(owner => update(owner.getControlledValue())))

    const label = (bounds: Bounds, text: string, className = ""): HTMLElement => place(<h5 className={className}>{text}</h5>, bounds, 1.0 / 1.4)

    const knob = (bounds: Bounds, name: string, kind: Knob, count: int = 19): HTMLElement => {
        const parameter = parameters.number(name)
        const {inlay: [x, y], size: [width, height], middle, reach} = Knobs[kind]
        const picture: HTMLElement = place(<i className={`frames i-knob_${kind}`}/>, [x, y, width, height])
        const element: HTMLElement = place(<div className="knob">{count > 0 ? marks(bounds, middle, reach, count) : <span/>}{picture}</div>, bounds)
        lifecycle.own(parameter.catchupAndSubscribe(owner => showFrame(picture, owner.getControlledUnitValue(), Frames)))
        return ui.parameter(element, parameter)
    }
    const wheel = (bounds: Bounds, name: string): HTMLElement => {
        const parameter = parameters.number(name)
        const element: HTMLElement = place(<div className="wheel i-wheel"/>, bounds)
        lifecycle.own(parameter.catchupAndSubscribe(owner => showFrame(element, owner.getControlledUnitValue(), WheelFrames)))
        return ui.parameter(element, parameter)
    }
    const fader = (bounds: Bounds, name: string): HTMLElement => {
        const parameter = parameters.number(name)
        const [, , width, height] = bounds
        // the shadow of the cap may stand out
        const travel = height - 4.0 * 0.9
        const cap: HTMLElement = place(<i className="i-cap"/>, [0, 0, width, 4])
        const element: HTMLElement = place(<div className="fader">{cap}</div>, bounds)
        lifecycle.own(parameter.catchupAndSubscribe(owner => place(cap, [0, (1.0 - owner.getControlledUnitValue()) * travel, width, 4])))
        return ui.parameter(element, parameter, {guide: {trackLength: travel * 5, ratio: 1.0}})
    }

    // a picture of six states, `on` and what the pointer does choose among them
    const button = (bounds: Bounds, image: string, text = "", letters = 0.5): HTMLElement => place(<div className={`button i-b${image}`}>{text}</div>, bounds, letters)
    const toggle = (bounds: Bounds, name: string, image: string, text = "", letters = 0.5): HTMLElement => {
        const element = button(bounds, image, text, letters)
        watchSwitch(name, on => element.classList.toggle("on", on))
        return ui.parameter(element, parameters.boolean(name), {flyout: false})
    }
    const press = (bounds: Bounds, image: string, action: Exec, text = "", letters = 0.5): HTMLElement => {
        const element = button(bounds, image, text, letters)
        element.addEventListener("click", action)
        return element
    }
    // one value of a plain field
    const choice = (bounds: Bounds, name: string, value: int, image: string, text: string): HTMLElement => {
        const element = press(bounds, image, () => write(name, value), text)
        watch([name], () => element.classList.toggle("on", read(name) === value))
        return element
    }

    // entries of a table, the lines between them drawn
    const entriesOf = (table: ReadonlyArray<Named>, name: string): ReadonlyArray<Entry> => table.flatMap((entry, index) => entry === null ? [] : [{
        label: entry[1], checked: entry[0] === read(name), separatorBefore: index > 0 && table[index - 1] === null, action: () => write(name, entry[0])
    }])
    const numbered = (labels: ReadonlyArray<string>, name: string): ReadonlyArray<Entry> => entriesOf(labels.map((label, value): Named => [value, label]), name)
    // a text on glass that opens a menu, `image` is empty where the glass is part of what is behind
    const dropdown = (bounds: Bounds, image: string, names: ReadonlyArray<string>, show: () => string, entries: () => ReadonlyArray<Entry>): HTMLElement => {
        const text: HTMLElement = <span/>
        const element: HTMLElement = place(<div className={`dropdown ${image === "" ? "" : `i-sdropdown_${image}`}`}>{text}<i/></div>, bounds, 0.54)
        watch(names, () => text.textContent = show())
        lifecycle.own(ui.menu(element, entries))
        return element
    }
    const arrows = ([x, y, , height]: Bounds, step: (direction: int) => void): ReadonlyArray<HTMLElement> => [
        press([x, y, height, height * 0.5], "4x2_arrow_up", () => step(1)), press([x, y + height * 0.5, height, height * 0.5], "4x2_arrow_down", () => step(-1))
    ]
    const stepOf = (name: string, values: ReadonlyArray<int>) => (direction: int): void => {
        const next = values[values.indexOf(read(name)) + direction]
        if (isDefined(next)) {write(name, next)}
    }
    // a plain number with arrows, a press on it shows all it can be
    const stepper = (bounds: Bounds, image: string, name: string, values: ReadonlyArray<int>, show: (value: int) => string,
                     entries: () => ReadonlyArray<Entry> = () => entriesOf(values.map((value): Named => [value, show(value)]), name)): HTMLElement => {
        const [, , width, height] = bounds
        const left = image.endsWith("_L")
        const text: HTMLElement = place(<span className="value"/>, [left ? height : 0, 0, width - height, height])
        watch([name], () => text.textContent = show(read(name)))
        lifecycle.own(ui.menu(text, entries))
        return place(<div className={`stepper i-sup_down_${image}`}>{text}{arrows([left ? 0 : width - height, 0, height, height], stepOf(name, values))}</div>, bounds)
    }
    // how long a note is, its number to the left and its length to the right
    const note = (bounds: Bounds, image: string, owner: string, lengths: ReadonlyArray<string>): HTMLElement => {
        const [, , width, height] = bounds
        const numbers = Array.from({length: 8}, (_, index) => String(index + 1))
        const part = (name: string, labels: ReadonlyArray<string>, className: string): HTMLElement => {
            const element: HTMLElement = <span className={className}/>
            watch([name], () => element.textContent = labels[read(name)])
            lifecycle.own(ui.menu(element, () => numbered(labels, name)))
            return element
        }
        const text: HTMLElement = place(
            <div className="note">{part(`${owner}.numerator`, numbers, "first")}/{part(`${owner}.denominator`, lengths, "second")}</div>, [height, 0, width - 2 * height, height])
        return place((
            <div className={`stepper i-sup_down_${image}`}>
                {arrows([0, 0, height, height], stepOf(`${owner}.numerator`, numbers.map((_, index) => index)))}
                {text}
                {arrows([width - height, 0, height, height], stepOf(`${owner}.denominator`, lengths.map((_, index) => index)))}
            </div>
        ), bounds)
    }
    // a number as text, dragged or typed. With a bar it shows how far it is from 0
    const number = (bounds: Bounds, name: string, image: string, show?: (value: number) => string): HTMLElement => {
        const parameter = parameters.number(name)
        const [text, bar]: ReadonlyArray<HTMLElement> = [<span/>, <b/>]
        const element: HTMLElement = place(<div className={`number ${image === "" ? "" : `i-sdropdown_${image}`}`}>{isDefined(show) ? bar : <u/>}{text}</div>, bounds, isDefined(show) ? 1.0 / 1.8 : 0.5)
        lifecycle.own(parameter.catchupAndSubscribe(owner => {
            const value = owner.getControlledValue()
            bar.style.width = `${Math.min(1.0, Math.abs(value)) * 100.0}%`
            bar.className = value < 0.0 ? "less" : ""
            const mapped = owner.stringMapping.x(value)
            text.textContent = isDefined(show) ? show(value) : `${mapped.value} ${mapped.unit}`.trim()
        }))
        return ui.parameter(element, parameter, {flyout: false})
    }

    const plot = (bounds: Bounds, className: string, paint: Paint): {readonly element: HTMLElement, readonly update: Exec} => {
        const {element, update} = factory.canvas(({context: graphics, width, height, devicePixelRatio}) => {
            graphics.clearRect(0.0, 0.0, width, height)
            paint(graphics, width, height, devicePixelRatio)
        })
        return {element: place(<div className={`plot ${className}`}>{element}</div>, bounds), update}
    }
    // drags with the pointer captured
    const drag = (element: HTMLElement, begin: (event: PointerEvent) => boolean, move: (event: PointerEvent) => void, end: Exec = context.mark): void => {
        let pointer: Nullable<int> = null
        element.addEventListener("pointerdown", event => {
            if (event.button !== 0 || event.ctrlKey || !begin(event)) {return}
            pointer = event.pointerId
            element.setPointerCapture(pointer)
        })
        element.addEventListener("pointermove", event => {if (event.pointerId === pointer) {move(event)}})
        const stop = (): void => {
            if (pointer === null) {return}
            pointer = null
            end()
        }
        element.addEventListener("pointerup", stop)
        element.addEventListener("pointercancel", stop)
    }
    // one of several contents behind their buttons, each is built when it is first seen
    const tabs = (buttons: ReadonlyArray<HTMLElement>, contents: ReadonlyArray<() => HTMLElement>, first: int = 0): HTMLElement => {
        const built = new Map<int, HTMLElement>()
        const area: HTMLElement = <div className="area"/>
        const show = (index: int): void => {
            const content = built.get(index) ?? contents[index]()
            built.set(index, content)
            area.replaceChildren(content)
            buttons.forEach((element, other) => element.classList.toggle("on", other === index))
        }
        buttons.forEach((element, index) => element.addEventListener("click", () => show(index)))
        show(first)
        return area
    }

    return {context, read, isOn, store, write, watch, watchSwitch, label, knob, wheel, fader, button, toggle, press, choice, entriesOf, numbered, dropdown, stepper, note, number, plot, drag, tabs}
}
