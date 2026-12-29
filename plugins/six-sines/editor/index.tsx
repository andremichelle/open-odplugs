import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame, Html} from "@opendaw/lib-dom"
import {int, isDefined} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {loadFonts} from "./fonts"
import {Model} from "./model"
import {Ops} from "./nodes"
import {Box, place, Widgets} from "./widgets"
import {SixSinesWindow, WindowSize} from "./window"

export {SixSinesWindow}

const className = Html.adoptStyleSheet(css, "SixSinesEditor")
const [Column, Row] = [60, 59]

// What is played with, drawn as in the window: a ratio and a level for each operator, the macros and the output. The button
// opens the window
export default (context: PluginEditorContext): HTMLElement => {
    loadFonts()
    const {lifecycle, project, ui} = context
    const model = Model(context)
    ui.presetSteps()
    const root: HTMLElement = <div className={className}/>
    const widgets = Widgets(context, model, root)
    const {dial, label, light, ratio, button} = widgets
    const at = (column: int, row: int, x: int, y: int, width: int, height: int): Box => [column * Column + x, row * Row + y, width, height]
    // the studio's own menu: automation and MIDI controllers
    const hosted = (element: HTMLElement, name: string): HTMLElement => {
        element.oncontextmenu = null
        element.querySelectorAll<HTMLElement>("*").forEach(child => child.oncontextmenu = null)
        const parameter = model.parameterOf(name)
        return isDefined(parameter) ? ui.parameter(element, parameter, {change: false, flyout: false}) : element
    }
    const knob = (column: int, row: int, name: string, text: string | (() => string), options: object = {}): ReadonlyArray<HTMLElement> => {
        const element = dial({name, box: at(column, row, 10, 0, 40, 40), ...options})
        hosted(element, name)
        return [element, label(text, at(column, row, 0, 41, Column, 16))]
    }
    const open = (): void => ui.window({title: "Six Sines", icon: "Piano", ...WindowSize}, SixSinesWindow)
    // openDAW opens a window after a click, a pointer that is still down is too early
    const editor = button("Editor", at(7, 0, 4, 0, 52, 40), () => {})
    editor.onclick = open
    root.append(...Ops.flatMap((op, index): ReadonlyArray<HTMLElement> => [
        hosted(ratio(`op${op}Source.ratio`, at(index, 0, 0, 0, Column - 4, 40), () => {}), `op${op}Source.ratio`),
        hosted(light(`op${op}Source.active`, "power", at(index, 0, 6, 42, 14, 14)), `op${op}Source.active`), label(`Op ${op}`, at(index, 0, 20, 41, 32, 16)),
        ...knob(index, 1, `op${op}Mixer.level`, `Op ${op} Level`, {wake: {from: "minimum", switches: [`op${op}Mixer.active`, `op${op}Source.active`]}}),
        ...knob(index, 2, `macro${op}.level`, () => model.macroTitle(op))
    ]),
    ...knob(6, 0, "main.level", "Level"), ...knob(6, 1, "main.pan", "Pan"), ...knob(6, 2, "main.fine", "Tune"),
    editor,
    ...knob(7, 1, "main.env.attack", "Attack"), ...knob(7, 2, "main.env.release", "Release"))
    lifecycle.own(AnimationFrame.add(() => {if (model.takeChange() || project.isPlaying.getValue()) {widgets.refresh()}}))
    return root
}
