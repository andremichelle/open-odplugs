import {createElement} from "@opendaw/lib-jsx"
import {clamp, DefaultObservableValue, Exec, int, Nullable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {strokePath} from "./circle"
import {Face} from "./fonts"
import {knobOf, WindowTexts} from "./values"

export type Box = readonly [x: number, y: number, width: number, height: number]

export const Colors = {
    background: "#232323", panel: "#2c2c2c", text: "#d8d8d8", label: "#a6a6a6", caption: "#969696", track: "#3c3c3c",
    teal: "#38c7b0", violet: "#a77bff", orange: "#f2a33a", pink: "#ff7aa8"
} as const

export const faded = (color: string, alpha: number): string => `${color}${Math.round(clamp(alpha, 0.0, 1.0) * 255.0).toString(16).padStart(2, "0")}`

// the size in CSS of a text whose line is `height` pixels high
export const sizeOf = (height: number): number => height / 1.21
export const fontOf = (height: number, isItalic: boolean = false): string => `${isItalic ? "italic " : ""}${sizeOf(height)}px ${Face}, sans-serif`

export const place = <T extends HTMLElement>(element: T, [x, y, width, height]: Box): T => {
    Object.assign(element.style, {left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`, lineHeight: `${height}px`})
    return element
}
export const text = (label: string, box: Box, height: number, className: string = ""): HTMLElement => {
    const element: HTMLElement = place(<div className={`text ${className}`}>{label}</div>, box)
    element.style.fontSize = `${sizeOf(height)}px`
    return element
}

// a click ends on the control it began on
const onPress = (element: HTMLElement, action: (event: MouseEvent) => void): void => {
    element.onclick = event => {if (!element.classList.contains("disabled")) {action(event)}}
}

export const Pill = (label: string, box: Box, action: Exec): HTMLElement => {
    const element: HTMLElement = place(<div className="pill"><span>{label}</span></div>, box)
    onPress(element, action)
    return element
}

// the icons of Radar's window, in a square of 20
const Icons: Readonly<Record<string, string>> = {
    "Select": "M5 2.5L15.5 12L10.5 12.5L13.5 18L11.5 19L8.5 13.5L5 17Z",
    "Line": "M3.5 16.5L16.5 3.5",
    "Arc": "M2.5 14A7.5 7.5 0 0 1 17.5 14",
    "Curve": "M3 16C6 0 14 20 17 4",
    "Duplicate": "M4.5 6H11.5A1.5 1.5 0 0 1 13 7.5V14.5A1.5 1.5 0 0 1 11.5 16H4.5A1.5 1.5 0 0 1 3 14.5V7.5A1.5 1.5 0 0 1 4.5 6ZM8.5 2.5H15.5A1.5 1.5 0 0 1 17 4V11A1.5 1.5 0 0 1 15.5 12.5H8.5A1.5 1.5 0 0 1 7 11V4A1.5 1.5 0 0 1 8.5 2.5Z",
    "Rotate": "M4.74 14.33A6.5 6.5 0 1 1 15.91 13.2M13 2.5L17.5 6.5L12 7.5Z",
    "Flip H": "M8 4V16H2ZM12 4V16H18Z",
    "Flip V": "M16 8H4V2ZM16 12H4V18Z",
    "Centre": "M14 10A4 4 0 1 1 6 10A4 4 0 1 1 14 10ZM10 1.5V5M10 15V18.5M1.5 10H5M15 10H18.5",
    "Delete": "M4 5.5H16M8 5.5L8.5 3H11.5L12 5.5M5.5 5.5L6.5 17H13.5L14.5 5.5"
}
export const IconButton = (label: string, box: Box, action: Exec): HTMLElement => {
    const element: HTMLElement = place((
        <div className="icon">
            <svg viewBox="0 0 20 20" className={label === "Select" ? "filled" : ""}><path d={Icons[label]}/></svg>
            {text(label, [0, 30, box[2], 12], 10)}
        </div>
    ), box)
    onPress(element, action)
    return element
}

// a number stepped through a list: arrows at its sides, the wheel
export const Stepper = (label: string, [x, y, width, height]: Box, values: ReadonlyArray<int>, model: DefaultObservableValue<int>): HTMLElement => {
    const step = (way: int): void => {model.setValue(values[clamp(values.indexOf(model.getValue()) + way, 0, values.length - 1)])}
    const arrow = (way: -1 | 1): HTMLElement => {
        const [tip, back] = way > 0 ? [11, 5.5] : [5, 10.5]
        const element: HTMLElement = place(<svg className="arrow" viewBox="0 0 16 22"><path d={`M${back} 7V15L${tip} 11Z`}/></svg>, [way > 0 ? width - 16 : width - 64, 0, 16, height])
        model.catchupAndSubscribe(owner => element.classList.toggle("disabled", owner.getValue() === values.at(way < 0 ? 0 : -1)))
        return element
    }
    const value = text("", [width - 48, 0, 32, height], 11, "bright center")
    model.catchupAndSubscribe(owner => value.textContent = String(owner.getValue()))
    const element: HTMLElement = place(<div className="stepper">{text(label, [0, 0, width - 64, height], 11)}{arrow(-1)}{value}{arrow(1)}</div>, [x, y, width, height])
    element.onclick = ({clientX}) => {
        const at = clientX - element.getBoundingClientRect().left
        if (at > width - 64) {step(at > width - 32 ? 1 : -1)}
    }
    element.addEventListener("wheel", event => {
        event.preventDefault()
        if (event.deltaY !== 0.0) {step(event.deltaY < 0.0 ? 1 : -1)}
    }, {passive: false})
    return element
}

// the choices of a parameter as words, the current one on a pill
export const Choice = ({lifecycle, edit, parameters, ui}: PluginEditorContext, name: string, [x, y, width, height]: Box, choices: ReadonlyArray<string>): HTMLElement => {
    const parameter = parameters.number(name)
    const words = choices.map((choice, value): HTMLElement => <span onclick={() => edit(() => parameter.setValue(value))}>{choice}</span>)
    lifecycle.own(parameter.catchupAndSubscribe(() => words.forEach((word, value) => word.classList.toggle("on", parameter.getControlledValue() === value))))
    return ui.parameter(place(<div className="choice">{words}</div>, [x, y, width, height]), parameter, {change: false, flyout: false})
}

const [KnobSize, KnobStart, KnobEnd] = [42.0, 1.2 * Math.PI, 2.8 * Math.PI]
// the way of the pointer for the whole knob, and what one notch of the wheel (100) turns
const [DragLength, WheelTurn] = [160.0, 100.0 * 0.5 / 256.0 * 0.15]
const WheelRest = 400

export type DialControl = {readonly element: HTMLElement, enable(isEnabled: boolean): void}

// a knob with its name below, which shows the value under the pointer
export const Dial = (context: PluginEditorContext, name: string, title: string, box: Box, color: string): DialControl => {
    const {lifecycle, ui} = context
    const knob = knobOf(context, name)
    const {parameter, isBipolar, step} = knob
    const display = DefaultFactory.of(context).canvas(({context: graphics, devicePixelRatio}) => {
        graphics.save()
        graphics.scale(devicePixelRatio, devicePixelRatio)
        const center = KnobSize * 0.5
        const radius = center - 1.5
        const [stroke, ring] = [2.5, radius - 2.5 * 0.6]
        const angle = KnobStart + knob.unit() * (KnobEnd - KnobStart)
        const arc = (from: number, to: number, color: string): void => {
            graphics.beginPath()
            graphics.arc(center, center, ring, from - Math.PI * 0.5, to - Math.PI * 0.5)
            graphics.strokeStyle = color
            graphics.stroke()
        }
        const ellipse = (radius: number): void => {
            graphics.beginPath()
            graphics.arc(center, center, radius, 0.0, 2.0 * Math.PI)
        }
        graphics.lineCap = "round"
        graphics.lineWidth = stroke
        arc(KnobStart, KnobEnd, Colors.track)
        const origin = isBipolar ? (KnobStart + KnobEnd) * 0.5 : KnobStart
        if (Math.abs(angle - origin) > 0.01) {arc(Math.min(origin, angle), Math.max(origin, angle), color)}
        const body = radius - stroke - 3.0
        const gradient = graphics.createLinearGradient(0.0, center - body, 0.0, center + body)
        gradient.addColorStop(0.0, "#4a4a4a")
        gradient.addColorStop(1.0, "#262626")
        ellipse(body)
        graphics.fillStyle = gradient
        graphics.fill()
        graphics.lineWidth = 1.0
        ellipse(body - 0.5)
        graphics.strokeStyle = "#141414"
        graphics.stroke()
        ellipse(body - 1.5)
        graphics.strokeStyle = "rgba(255, 255, 255, 0.08)"
        graphics.stroke()
        graphics.lineCap = "butt"
        graphics.lineWidth = 2.0
        graphics.strokeStyle = "#eeeeee"
        const pointer = (part: number) => ({x: center + Math.sin(angle) * body * part, y: center - Math.cos(angle) * body * part})
        strokePath(graphics, [pointer(0.25), pointer(0.85)])
        graphics.restore()
    })
    const canvas = place(display.element, [(box[2] - KnobSize) >> 1, 0, KnobSize, KnobSize])
    const label = text(title, [0, KnobSize + 2, box[2], 14], 10.5, "center")
    const element: HTMLElement = place(<div className="dial">{canvas}{label}</div>, box)
    let [isOver, isEnabled, unit] = [false, true, 0.0]
    let drag: Nullable<{y: number, last: number, readonly start: number}> = null
    const show = (): void => {
        const showsValue = isOver || drag !== null
        label.textContent = showsValue ? WindowTexts[name](knob.value()) : title
        label.classList.toggle("bright", showsValue)
        display.update()
    }
    canvas.onpointerenter = () => {
        isOver = true
        show()
    }
    canvas.onpointerleave = () => {
        isOver = false
        show()
    }
    canvas.onpointerdown = event => {
        if (event.button !== 0 || event.ctrlKey || !isEnabled) {return}
        canvas.setPointerCapture(event.pointerId)
        unit = knob.unit()
        drag = {y: event.clientY, last: event.clientY, start: unit}
        show()
    }
    canvas.onpointermove = event => {
        if (drag === null) {return}
        if (event.altKey || event.ctrlKey || event.metaKey) {
            // the faster the pointer the further it turns, slow ways are fine
            const way = drag.last - event.clientY
            const speed = Math.min(200.0, Math.abs(way))
            const turn = speed === 0.0 ? 0.0 : 0.2 * (1.0 + Math.sin(Math.PI * (1.5 + Math.min(0.5, Math.max(0.0, speed - 1.0) / 200.0))))
            unit = clamp(unit + Math.sign(way) * turn, 0.0, 1.0)
        } else {
            unit = clamp(drag.start + (drag.y - event.clientY) / DragLength, 0.0, 1.0)
        }
        drag.last = event.clientY
        knob.set(knob.valueAt(unit), false)
    }
    canvas.onlostpointercapture = () => {
        if (drag === null) {return}
        drag = null
        context.mark()
        show()
    }
    canvas.ondblclick = () => {if (isEnabled) {knob.reset()}}
    let resting = 0
    canvas.addEventListener("wheel", event => {
        event.preventDefault()
        if (!isEnabled || drag !== null) {return}
        const way = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : -event.deltaY
        const change = knob.valueAt(knob.unit() + way * WheelTurn / 100.0) - knob.value()
        if (change === 0.0) {return}
        knob.set(knob.value() + Math.sign(change) * Math.max(step, Math.abs(change)), false)
        clearTimeout(resting)
        resting = window.setTimeout(() => context.mark(), WheelRest)
    }, {passive: false})
    lifecycle.ownAll(parameter.catchupAndSubscribe(show), {terminate: () => clearTimeout(resting)})
    return {
        element: ui.parameter(element, parameter, {change: false, flyout: false}),
        enable: enabled => {
            isEnabled = enabled
            element.classList.toggle("disabled", !enabled)
        }
    }
}
