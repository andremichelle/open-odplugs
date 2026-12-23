import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"

const className = Html.adoptStyleSheet(css, "CoopianoEditor")

export default (context: PluginEditorContext): HTMLElement => {
    const {parameters} = context
    const factory = DefaultFactory.of(context)
    return (
        <div className={className}>
            {factory.knob(parameters.number("volume"))}
            {factory.knob(parameters.number("reverb"))}
            {factory.knob(parameters.number("sustain"))}
        </div>
    )
}
