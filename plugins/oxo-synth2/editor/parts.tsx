import {createElement} from "@opendaw/lib-jsx"
import {Events} from "@opendaw/lib-dom"
import {Exec, int, isDefined} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {KnobView} from "./knob"
import {dependency, destinationEntries, destinationName, effectKnobs, print} from "./model"

// the icons of the original, 14 by 14
const Icons = {
    sine: "M1 7Q4 1 7 7T13 7", saw: "M1 11L6 3V11L11 3V11L13 8", pulse: "M1 3H8V11H13", triangle: "M1 11L5 3L9 11L13 3",
    noise: "M1 8L3 4L5 10L7 2L9 9L11 5L13 8", square: "M1 3H7V11H13", falling: "M1 3L6 11V3L11 11V3L13 6",
    random: "M1 9H4V4H8V8H13", smooth: "M1 7C4 1 6 1 7 7C8 13 10 13 13 7"
} as const
type Icon = keyof typeof Icons
const Lfo: ReadonlyArray<Icon> = ["falling", "triangle", "square", "random", "smooth", "sine"]
const Waves: Readonly<Record<string, ReadonlyArray<Icon>>> = {
    osc1Shape: ["sine", "saw", "pulse", "triangle"], osc2Shape: ["saw", "pulse", "triangle", "noise"],
    subShape: ["sine", "triangle", "saw", "square"], lfo1Shape: Lfo, lfo2Shape: Lfo
}
const Switches: ReadonlySet<string> = new Set(["lfo1Tempo", "lfo2Tempo"])

export type Parts = ReturnType<typeof Parts>

// The controls of the original: knobs, buttons with a light, wave icons, rows of lights and the blue displays. What places
// them centres them on a point of their section, as the original does
export const Parts = (context: PluginEditorContext) => {
    const {lifecycle, parameters, fields, ui} = context
    const number = parameters.number
    const value = (name: string): number => number(name).getControlledValue()
    const first = (name: string): int => number(name).valueMapping.y(0.0)
    const count = (name: string): int => number(name).valueMapping.y(1.0) - first(name) + 1
    const labelOf = (name: string, index: int): string => number(name).stringMapping.x(first(name) + index).value
    const watch = (names: ReadonlyArray<string>, update: Exec): void => {
        names.forEach(name => lifecycle.own(Switches.has(name) ? parameters.boolean(name).subscribe(update) : number(name).subscribe(update)))
        update()
    }
    const withMenu = (element: HTMLElement, name: string): HTMLElement => ui.parameter(element, number(name), {change: false, flyout: false})

    const at = (x: number, y: number, element: HTMLElement): HTMLElement =>
        <div className="at" style={{left: `${x}px`, top: `${y}px`}}>{element}</div>
    const text = (x: number, y: number, words: string): HTMLElement => at(x, y, <span className="text">{words}</span>)
    const badge = (x: number, y: number, words: string): HTMLElement => at(x, y, <span className="badge">{words}</span>)

    // the name below gives way to the value while the pointer is on the knob
    const knob = (x: number, y: number, title: string, name: string): HTMLElement => {
        const parameter = number(name)
        const view = KnobView(parameter.anchor)
        const label: HTMLElement = <span className="text"/>
        const element: HTMLElement = <div className="knob">{view.svg}{label}</div>
        const other = dependency(name)
        const effect = ["effectControl1", "effectControl2", "effectLevel"].indexOf(name)
        const pointer = {over: false, down: false}
        const update = (): void => {
            const known = effect < 0 ? title : effectKnobs(context)[effect]
            const reading = isDefined(known) && (pointer.over || pointer.down)
            view.update(parameter.getControlledUnitValue())
            element.classList.toggle("reading", reading)
            element.classList.toggle("idle", !isDefined(known))
            label.textContent = reading ? print(context, name) : known ?? "-"
        }
        const change = (state: Partial<typeof pointer>) => (): void => {
            Object.assign(pointer, state)
            update()
        }
        lifecycle.ownAll(
            Events.subscribe(element, "pointerenter", change({over: true})),
            Events.subscribe(element, "pointerleave", change({over: false})),
            Events.subscribe(element, "pointerdown", change({down: true})),
            Events.subscribe(window, "pointerup", change({down: false})),
            Events.subscribe(window, "pointercancel", change({down: false})))
        watch(isDefined(other) ? [name, other] : [name], update)
        return at(x, y, ui.parameter(element, parameter, {flyout: false}))
    }
    const toggle = (x: number, y: number, width: int, words: string, name: string, hint: string): HTMLElement => {
        const parameter = parameters.boolean(name)
        const button: HTMLElement = <button className="button" style={{width: `${width}px`}}><i/>{words}</button>
        lifecycle.ownAll(
            parameter.catchupAndSubscribe(() => button.classList.toggle("on", parameter.getControlledValue())),
            ui.tooltip(button, () => hint))
        return at(x, y, ui.parameter(button, parameter, {flyout: false}))
    }
    const waves = (x: number, y: number, name: string): HTMLElement => {
        const icons = Waves[name]
        const cells = icons.map((icon, index) => {
            const svg: HTMLElement = <span/>
            svg.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14"><path d="${Icons[icon]}"/></svg>`
            const cell: HTMLElement = <button className="wave">{svg}<i/></button>
            lifecycle.ownAll(ui.choice(cell, number(name), first(name) + index), ui.tooltip(cell, () => labelOf(name, index)))
            return cell
        })
        watch([name], () => cells.forEach((cell, index) => cell.classList.toggle("on", value(name) === first(name) + index)))
        return at(x, y, withMenu(<div className="waves" style={{gridTemplateColumns: `repeat(${icons.length / 2}, 24px)`}}>{cells}</div>, name))
    }
    // the choices below each other with a light for the one that is on. `x` is the left end, `y` the middle
    const lights = (x: number, y: number, step: int, name: string, words: ReadonlyArray<string>, flat: boolean = false): HTMLElement => {
        const rows = words.map((word, index) => {
            const row: HTMLElement = <button className="light" style={{height: `${step}px`}}><i/>{word}</button>
            lifecycle.own(ui.choice(row, number(name), first(name) + index))
            return row
        })
        watch([name], () => rows.forEach((row, index) => row.classList.toggle("on", value(name) === first(name) + index)))
        const element: HTMLElement = <div className={flat ? "lights flat" : "lights"} style={{left: `${x}px`, top: `${y}px`}}>{rows}</div>
        return withMenu(element, name)
    }
    // a number in a display: drag it
    const digits = (x: number, y: number, width: int, title: string, name: string): HTMLElement => {
        const element: HTMLElement = <div className="display" style={{width: `${width}px`}}/>
        watch([name], () => element.textContent = print(context, name))
        return at(x, y, <div className="titled">{ui.parameter(element, number(name), {flyout: false})}<span className="text">{title}</span></div>)
    }
    // a choice in a display: a press opens the menu
    const choice = (x: number, y: number, width: int, name: string, words: ReadonlyArray<string>): HTMLElement => {
        const element: HTMLElement = <button className="display" style={{width: `${width}px`}}/>
        lifecycle.own(ui.menu(element, () => Array.from({length: count(name)}, (_, index) => ({
            label: labelOf(name, index), checked: value(name) === first(name) + index,
            action: () => context.edit(() => number(name).setValue(first(name) + index))
        }))))
        watch([name], () => element.textContent = words[value(name) - first(name)])
        return at(x, y, withMenu(element, name))
    }
    const destination = (x: number, y: number, width: int, field: string): HTMLElement => {
        const target = fields.number(field)
        const element: HTMLElement = <button className="display" style={{width: `${width}px`}}/>
        lifecycle.ownAll(
            ui.menu(element, () => destinationEntries(context, field)),
            target.catchupAndSubscribe(() => element.textContent = destinationName(context, target.getValue())))
        return at(x, y, element)
    }
    const section = (title: string, width: int, height: int, ...controls: ReadonlyArray<HTMLElement>): HTMLElement =>
        <section style={{width: `${width}px`, height: `${height}px`}}><h1>{title}</h1>{controls}</section>
    return {text, badge, knob, toggle, waves, lights, digits, choice, destination, section}
}
