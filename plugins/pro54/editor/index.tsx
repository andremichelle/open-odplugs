import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {PanelPlaces} from "./assets"
import {Parts} from "./parts"
import {className as skin} from "./skin"
import {Pro54Window, WindowSize} from "./window"

export {Pro54Window}

const className = Html.adoptStyleSheet(css, "Pro54Editor")

// Mixer, amplifier and filter as they are on the original. The button opens the whole panel
export default (context: PluginEditorContext): HTMLElement => {
    const {ui, fields} = context
    const {controls, bandPass} = Parts(context, PanelPlaces)
    ui.presetSteps()
    ui.deviceMenu(() => [{label: "Ext In", children: () => ui.sidechainEntries(fields.pointer("externalInput"))}])
    const open = (): void => ui.window({title: "Pro54", icon: "Piano", ...WindowSize}, Pro54Window)
    return (
        <div className={`${className} ${skin}`}>
            <div className="sections i-panel">{controls()}{bandPass()}</div>
            <div className="wood i-wood"><button className="i-editor" onclick={open} aria-label="Editor"/></div>
        </div>
    )
}
