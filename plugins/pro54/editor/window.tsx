import css from "./Window.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {WindowPlaces} from "./assets"
import {Keyboard} from "./keyboard"
import {Parts} from "./parts"
import {className as skin, place} from "./skin"

const className = Html.adoptStyleSheet(css, "Pro54Window")
export const WindowSize = {width: 1143, height: 537} as const
// the light stays on that long
const Blink = 200

// The original's panel without its Programmer, everything else is where it was
export const Pro54Window = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui, fields, project} = context
    const {controls, wheel, bend, voices, versions, bandPass} = Parts(context, WindowPlaces)

    const light = (): HTMLElement => {
        const [x, y] = WindowPlaces.MidiBlink
        const element = place(<i className="picture i-light hidden"/>, x, y, 9, 9)
        const state = {timer: 0}
        lifecycle.ownAll(
            project.subscribeToNotes(() => {
                element.classList.remove("hidden")
                clearTimeout(state.timer)
                state.timer = window.setTimeout(() => element.classList.add("hidden"), Blink)
            }),
            {terminate: () => clearTimeout(state.timer)})
        return element
    }

    // the words below the knob choose what comes in
    const external = (): HTMLElement => {
        const pointer = fields.pointer("externalInput")
        const element = place(<div className="source"/>, 384, 93, 27, 9)
        lifecycle.ownAll(
            ui.menu(element, () => ui.sidechainEntries(pointer)),
            ui.tooltip(element, () => `Ext In: ${project.sidechainLabel(pointer).unwrapOrElse("choose what comes in")}`))
        return element
    }

    return (
        <div className={`${className} ${skin} i-window`}>
            {controls()}
            {versions()}
            {bandPass()}
            {voices()}
            {external()}
            {light()}
            {bend()}
            {wheel()}
            {Keyboard(context)}
        </div>
    )
}
