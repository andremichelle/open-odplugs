import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Controls} from "./controls"
import {className as skin} from "./skin"
import {Odin2Window, WindowSize} from "./window"

export {Odin2Window}

const className = Html.adoptStyleSheet(css, "Odin2Editor")

// What is played with, with the knobs of Odin. The button opens the whole of it
export default (context: PluginEditorContext): HTMLElement => {
    const {knob, label, press} = Controls(context)
    context.ui.presetSteps()
    const open = (): void => context.ui.window({title: "Odin 2", icon: "Piano", ...WindowSize}, Odin2Window)
    const cell = (content: ReadonlyArray<HTMLElement>): HTMLElement => <div className="cell">{content}</div>
    const cells = (entries: ReadonlyArray<readonly [string, string]>): ReadonlyArray<HTMLElement> =>
        entries.map(([name, title]) => cell([knob([2.2, 0, 7, 8], name, "5x5_a"), label([0, 7.5, 11.4, 3.4], title)]))
    return (
        <div className={`${skin} ${className}`}>
            {cells([["osc1.volume", "Osc 1"], ["osc2.volume", "Osc 2"], ["osc3.volume", "Osc 3"], ["filter1.frequency", "Frequency"], ["filter1.resonance", "Resonance"], ["filter1.envelope", "Env"]])}
            {cell([press([0.7, 1.5, 10, 4], "10x4", open, "Editor")])}
            {cells([["ampEnvelope.attack", "Attack"], ["ampEnvelope.decay", "Decay"], ["ampEnvelope.sustain", "Sustain"], ["ampEnvelope.release", "Release"], ["play.glide", "Glide"], ["amp.pan", "Pan"], ["amp.gain", "Gain"]])}
            {cells([["play.x", "X"], ["play.y", "Y"], ["play.wheel", "Modwheel"], ["play.detune", "Detune"], ["play.width", "Width"], ["distortion.boost", "Boost"], ["play.master", "Master"]])}
        </div>
    )
}
