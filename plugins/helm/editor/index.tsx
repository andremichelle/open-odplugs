import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Parts} from "./parts"
import {HelmWindow, WindowSize} from "./window"

export {HelmWindow}

const className = Html.adoptStyleSheet(css, "HelmEditor")

// What is played with, drawn as on Helm's page: the display of a section above four of its knobs. The button opens the page
export default (context: PluginEditorContext): HTMLElement => {
    const {section, pick, wave, filter, envelope, knob} = Parts(context)
    context.ui.presetSteps()
    const open = (): void => context.ui.window({title: "Helm", icon: "Piano", ...WindowSize}, HelmWindow)
    const withChoice = (element: HTMLElement, name: string): HTMLElement => {
        element.querySelector("header")?.append(pick(name))
        return element
    }
    const oscillator = (index: int): HTMLElement => withChoice(section(`Osc ${index}`, null,
        wave(`osc_${index}_waveform`), knob("volume", `osc_${index}_volume`), knob("transpose", `osc_${index}_transpose`),
        knob("unison", `osc_${index}_unison_voices`), knob("detune", `osc_${index}_unison_detune`)), `osc_${index}_waveform`)
    return (
        <div className={`${className} panel`}>
            {oscillator(1)}
            {oscillator(2)}
            {withChoice(section("Filter", "filter_on", filter(2), knob("cutoff", "cutoff"), knob("resonance", "resonance"),
                knob("drive", "filter_drive"), knob("env depth", "fil_env_depth")), "filter_style")}
            {section("Amp Envelope", null, envelope("amp", 0), knob("attack", "amp_attack"), knob("decay", "amp_decay"),
                knob("sustain", "amp_sustain"), knob("release", "amp_release"))}
            <div className="side">
                <div className="open" onclick={open}>Editor</div>
                {knob("voices", "polyphony")}
                {knob("volume", "volume")}
            </div>
        </div>
    )
}
