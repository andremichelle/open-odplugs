import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Controls} from "./controls"
import {installKeys, watchLamps} from "./keyboard"
import {MachineHeight, MachineWidth, MachineWindow} from "./machine"
import {deviceEntries} from "./menu"
import {Dials, EditorKey, Height, Lamps, paintPanel, PatternSwitch, Switch, Width} from "./panel"
import {Patterns} from "./patterns"

export {MachineWindow}

const className = Html.adoptStyleSheet(css, "RoMono303Editor")

export default (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui} = context
    const controls = new Controls(context, Width, Height)
    const patterns = new Patterns(context)
    const open = (): void =>
        ui.window({title: "Ro Mono 303", icon: "Sawtooth", width: MachineWidth, height: MachineHeight}, MachineWindow)
    const now = {gate: false, accent: false, slide: false}
    const lamps = [() => now.gate, () => now.accent, () => now.slide].map((on, index) => controls.lamp(Lamps[index], on))
    watchLamps(context, state => {
        Object.assign(now, state)
        lamps.forEach(({update}) => update())
    })
    ui.deviceMenu(() => deviceEntries(context, patterns))
    const panel: HTMLElement = (
        <div className={className}>
            {controls.display(Width, Height, 0.0, paintPanel).element}
            {Dials.map(dial => controls.dial(dial))}
            {controls.waveform(Switch.x, Switch.y)}
            {controls.patternSwitch(PatternSwitch, patterns)}
            {controls.key(EditorKey, () => "Opens the whole machine", () => {}, open)}
            {lamps.map(({element}) => element)}
        </div>
    )
    lifecycle.own(ui.contextMenu(panel, () => deviceEntries(context, patterns)))
    installKeys(context, panel, patterns)
    return panel
}
