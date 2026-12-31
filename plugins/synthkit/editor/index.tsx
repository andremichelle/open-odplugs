import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {Option, Terminable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {MacroCount, Model} from "./model"
import {paintPreview} from "./preview"
import {Signal} from "./spec"
import {SynthkitWindow, WindowSize} from "./window"

export {SynthkitWindow}

const className = Html.adoptStyleSheet(css, "SynthkitEditor")

export default (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui, theme, project} = context
    const model = Model(context)
    const factory = DefaultFactory.of(context)
    const open = (): void => ui.window({title: "Synthkit", icon: "Piano", ...WindowSize}, SynthkitWindow)
    const colorOf = (signal: Signal): string =>
        theme.color(signal === "sound" ? "blue" : signal === "control" ? "orange" : signal === "pitch" ? "green" : "purple")
    const preview = factory.canvas(canvas => paintPreview(canvas, theme, model.patch.modules, colorOf))
    const cells = Array.from({length: MacroCount}, (_, index) => {
        const cell: HTMLElement = <div/>
        const shown: { title: string, scope: Option<Terminable> } = {title: "", scope: Option.None}
        return {
            cell, update: (): void => {
                const title = model.macroName(index)
                cell.classList.toggle("unused", !model.patch.links.some(({macro}) => macro === index))
                if (shown.title === title) {return}
                shown.title = title
                shown.scope.ifSome(scope => scope.terminate())
                const scope = context.scope()
                shown.scope = Option.wrap(scope)
                cell.replaceChildren(DefaultFactory.of(scope.context).knob(scope.context.parameters.number(`macro${index + 1}`), {label: title}))
            }
        }
    })
    const update = (): void => {
        cells.forEach(({update}) => update())
        preview.update()
    }
    update()
    ui.presetSteps()
    lifecycle.own(project.subscribeToUpdates(() => {
        model.refresh()
        update()
    }))
    return (
        <div className={className}>
            <div className="preview" onclick={open}>{preview.element}</div>
            {cells.map(({cell}) => cell)}
            <div className="open"><button onclick={open}>Editor</button></div>
        </div>
    )
}
