import {createElement} from "@opendaw/lib-jsx"
import {Exec, int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Travel, Words} from "./assets"

// the pictures of a knob lie in a grid
const Knob = {frames: 140, columns: 14, rows: 10} as const
// where the DSP tells how loud each voice is (src/lib.rs)
const LevelsKey = 200
// voices that share a pan knob
const Banks = 4
export const Pans = 8

export type Parts = ReturnType<typeof Parts>

// The parts of OB-Xf's panel. Each shows a frame of one of the original's pictures, that of a pressed button is the one below
export const Parts = (context: PluginEditorContext) => {
    const {lifecycle, parameters, project, ui} = context

    const part = (picture: string, className = ""): HTMLElement => <div className={`part i-${picture} ${className}`}/>
    const frame = (element: HTMLElement, index: int): void => element.style.setProperty("--frame", String(index))

    const knob = (name: string): HTMLElement => {
        const parameter = parameters.number(name)
        const element: HTMLElement = <div className="knob i-knob"/>
        lifecycle.own(parameter.catchupAndSubscribe(owner => {
            const index = Math.round(owner.getControlledUnitValue() * (Knob.frames - 1))
            const [column, row] = [index % Knob.columns, Math.floor(index / Knob.columns)]
            element.style.backgroundPosition = `${column / (Knob.columns - 1) * 100}% ${row / (Knob.rows - 1) * 100}%`
        }))
        return ui.parameter(element, parameter)
    }

    // a button with two states
    const button = (name: string, picture = "button"): HTMLElement => {
        const parameter = parameters.boolean(name)
        const element = part(picture, "press")
        lifecycle.own(parameter.catchupAndSubscribe(owner => frame(element, owner.getControlledValue() ? 2 : 0)))
        return ui.parameter(element, parameter)
    }

    // a button that takes the next of `count` values with each click
    const cycle = (name: string, picture: string, count: int): HTMLElement => {
        const parameter = parameters.number(name)
        const element = part(picture, "press")
        element.onclick = () => context.edit(() => parameter.setValue((parameter.getValue() + 1) % count))
        lifecycle.own(parameter.catchupAndSubscribe(owner => frame(element, Math.round(owner.getControlledValue()) * 2)))
        return ui.parameter(element, parameter, {change: false})
    }

    // what an LFO moves: off, on (left light) or inverted (right light)
    const route = (name: string, picture: string): HTMLElement => {
        const element = cycle(name, picture, 3)
        lifecycle.own(ui.tooltip(element, () => "Off, on (left light) or inverted (right light)"))
        return element
    }

    // a number in red digits, dragged or typed. `first` is the number of the first frame
    const digits = (name: string, picture: string, first: int): HTMLElement => {
        const parameter = parameters.number(name)
        const element = part(picture, "digits")
        lifecycle.own(parameter.catchupAndSubscribe(owner => frame(element, Math.round(owner.getControlledValue()) - first)))
        return ui.parameter(element, parameter, {flyout: false})
    }

    // a choice in red letters
    const menu = (name: string, picture: string, names: ReadonlyArray<string>): HTMLElement => {
        const parameter = parameters.number(name)
        const element = part(picture, "menu")
        lifecycle.ownAll(
            parameter.catchupAndSubscribe(owner => frame(element, Math.round(owner.getControlledValue()))),
            ui.menu(element, () => names.map((label, value) => ({
                label, checked: parameter.getValue() === value, action: () => context.edit(() => parameter.setValue(value))
            }))))
        return ui.parameter(element, parameter, {change: false})
    }

    const slider = (name: string, direction: "across" | "up"): HTMLElement => {
        const parameter = parameters.number(name)
        const [x, y, toX, toY, width, height] = Travel[direction]
        const thumb: HTMLElement = <div className={`thumb i-${direction}`} style={{width: `${width}px`, height: `${height}px`}}/>
        const element: HTMLElement = <div className="slider">{thumb}</div>
        lifecycle.own(parameter.catchupAndSubscribe(owner => {
            const unit = owner.getControlledUnitValue()
            thumb.style.transform = `translate(${(x + (toX - x) * unit).toFixed(2)}px, ${(y + (toY - y) * unit).toFixed(2)}px)`
        }))
        return ui.parameter(element, parameter, {guide: {horizontal: direction === "across", trackLength: Math.abs(toX - x + toY - y), ratio: 1.0}})
    }

    // a wave that is drawn as wide as its pulse is: `show` makes a frame of the values between 0 and 1
    const wave = (picture: string, names: ReadonlyArray<string>, show: (...units: ReadonlyArray<number>) => int): HTMLElement => {
        const element = part(picture, "drawing")
        const update: Exec = () => frame(element, show(...names.map(name => parameters.number(name).getControlledUnitValue())))
        names.forEach(name => lifecycle.own(parameters.number(name).subscribe(update)))
        update()
        return element
    }

    // a drawing that follows switches
    const follow = (picture: string, names: ReadonlyArray<string>, show: (...values: ReadonlyArray<boolean>) => int): HTMLElement => {
        const element = part(picture, "drawing")
        const update: Exec = () => frame(element, show(...names.map(name => parameters.boolean(name).getControlledValue())))
        names.forEach(name => lifecycle.own(parameters.boolean(name).subscribe(update)))
        update()
        return element
    }

    // four lights for each pan knob, as many as there are voices
    const voices = (pan: int): ReadonlyArray<HTMLElement> => {
        const lights = Array.from({length: Banks}, (): HTMLElement => <div className="led i-led"><i className="i-led"/></div>)
        const polyphony = parameters.number("polyphony")
        lifecycle.ownAll(
            project.floats(LevelsKey, levels => lights.forEach((light, bank) =>
                light.style.setProperty("--level", Math.min(1.0, levels[bank * Pans + pan]).toFixed(2)))),
            polyphony.catchupAndSubscribe(owner => lights.forEach((light, bank) =>
                light.classList.toggle("hidden", bank * Pans + pan >= owner.getControlledValue()))))
        return lights
    }

    // shows an element while a parameter says so
    const showIf = (element: HTMLElement, names: ReadonlyArray<string>, test: (...values: ReadonlyArray<boolean>) => boolean): HTMLElement => {
        const update: Exec = () => element.classList.toggle("hidden", !test(...names.map(name => parameters.boolean(name).getControlledValue())))
        names.forEach(name => lifecycle.own(parameters.boolean(name).subscribe(update)))
        update()
        return element
    }

    // a word in the original's letters
    const word = (text: string, scale: number): HTMLElement => {
        const [width, height] = Words[text]
        return <div className={`word i-w-${text.toLowerCase().replaceAll(" ", "-")}`} title=""
                    style={{width: `${(width * scale).toFixed(2)}px`, height: `${(height * scale).toFixed(2)}px`}}/>
    }

    return {context, part, frame, knob, button, cycle, route, digits, menu, slider, wave, follow, voices, showIf, word}
}

export const Legato: ReadonlyArray<string> = ["Both", "Filter", "Amp", "Retrig"]
export const Priorities: ReadonlyArray<string> = ["Last", "Low", "High"]
export const Xpander: ReadonlyArray<string> = [
    "LP4", "LP3", "LP2", "LP1", "HP3", "HP2", "HP1", "BP4", "BP2", "N2", "PH3", "HP2+LP1", "HP3+LP1", "N2+LP1", "PH3+LP1"
]
