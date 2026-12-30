import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Controls} from "./controls"
import {Height, Knobs, paintPanel, Rotaries, Rows, Sliders, Stacks, Width} from "./panel"
import {randomize} from "./shared"

const className = Html.adoptStyleSheet(css, "RoMono101Editor")
const LampKey = 1000 // the broadcast of the DSP

export default (context: PluginEditorContext): HTMLElement => {
    const {edit, lifecycle, parameters, project, ui} = context
    const controls = new Controls(context)
    const lamp = controls.lamp()
    lifecycle.own(project.floats(LampKey, ([value]) => lamp.show(value > 0.5)))
    const entries = (): ReadonlyArray<PluginEditorContext.MenuEntry> => [{
        label: "Randomize Sliders",
        action: () => edit(() => randomize((field, value) => parameters.number(field).setUnitValue(value)))
    }]
    ui.deviceMenu(entries)
    ui.presetSteps()
    const panel: HTMLElement = (
        <div className={className}>
            {controls.display(Width, Height, 0.0, 0.0, paintPanel).element}
            {Sliders.map(slider => controls.slider(slider))}
            {Knobs.map(knob => controls.knob(knob))}
            {Rotaries.map(rotary => controls.rotary(rotary))}
            {Stacks.map(stack => controls.stack(stack))}
            {Rows.map(row => controls.row(row))}
            {controls.bender()}
            {lamp.element}
        </div>
    )
    lifecycle.own(ui.contextMenu(panel, entries))
    return panel
}
