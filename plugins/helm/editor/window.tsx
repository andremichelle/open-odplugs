import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Events, Html} from "@opendaw/lib-dom"
import {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Parts} from "./parts"
import {Patches} from "./patches"

const className = Html.adoptStyleSheet(css, "HelmWindow")
export const WindowSize = {width: 1128, height: 700} as const

const Init = {name: "Init", author: "", values: {}, modulations: []} as const

// the patch in use: a step to the next ones, a menu of all by their folders
const patchBrowser = ({model, popup}: Parts, context: PluginEditorContext): ReadonlyArray<HTMLElement> => {
    const {lifecycle} = context
    const {patch, author, load} = model
    const folder: HTMLElement = <span className="folder"/>
    const name: HTMLElement = <span className="name"/>
    const by: HTMLElement = <span className="author"/>
    const button: HTMLElement = <button className="patch">{folder}{name}</button>
    // some patches share a name: the one that was loaded stays until the name is another
    let loaded = -1
    const index = (): int => {
        if (Patches[loaded]?.name !== patch.getValue()) {
            loaded = Patches.findIndex(({name}) => name === patch.getValue())
        }
        return loaded
    }
    const show = (next: int): void => {
        loaded = next
        load(Patches[next])
    }
    const update = (): void => {
        name.textContent = patch.getValue() === "" ? Init.name : patch.getValue()
        folder.textContent = Patches[index()]?.folder ?? ""
        by.textContent = author.getValue() === "" ? "" : `by ${author.getValue()}, CC BY 4.0`
    }
    lifecycle.ownAll(patch.catchupAndSubscribe(update), author.catchupAndSubscribe(update))
    lifecycle.own(Events.subscribe(button, "pointerdown", event => {
        if (event.button !== 0 || event.ctrlKey) {return}
        popup(button, "patches", close => {
            const heading = (text: string): HTMLElement => <div className="heading">{text.toUpperCase()}</div>
            const item = (text: string, current: boolean, action: () => void): HTMLElement => <div className={current ? "current" : ""} onclick={() => {
                action()
                close()
            }}>{text}</div>
            const columns: ReadonlyArray<HTMLElement> = [<div className="folder"/>, <div className="folder"/>, <div className="folder"/>]
            columns[0].append(heading(Init.name), item(Init.name, false, () => load(Init)))
            const folders = [...new Set(Patches.map(({folder}) => folder))]
            const current = index()
            const third = (Patches.length + folders.length + 2) / 3.0
            let [column, rows] = [0, 1]
            for (const folder of folders) {
                const patches = Patches.filter(patch => patch.folder === folder)
                if (rows > third && column < 2) {[column, rows] = [column + 1, 0]}
                columns[column].append(heading(folder), ...patches.map(patch => item(patch.name, patch === Patches[current], () => show(Patches.indexOf(patch)))))
                rows += patches.length + 1
            }
            return columns
        })
    }))
    return [
        <button title="Previous patch" onclick={() => show((Math.max(index(), 0) - 1 + Patches.length) % Patches.length)}>{"\u2039"}</button>,
        <button title="Next patch" onclick={() => show((index() + 1) % Patches.length)}>{"\u203a"}</button>,
        button, by
    ]
}

// The page of the WebCLAP: the bar, the sources of the modulation, all sections. A row that leaves room gets an empty tile
// at either end
export const HelmWindow = (context: PluginEditorContext): HTMLElement => {
    const parts = Parts(context)
    const {section, wave, choice, knob, toggle, rate, envelope, filter, formant, steps} = parts
    const oscillator = (index: int): HTMLElement => section(`Oscillator ${index}`, null,
        wave(`osc_${index}_waveform`), choice("wave", `osc_${index}_waveform`), knob("volume", `osc_${index}_volume`),
        knob("transpose", `osc_${index}_transpose`), knob("tune", `osc_${index}_tune`),
        knob("unison", `osc_${index}_unison_voices`), knob("detune", `osc_${index}_unison_detune`),
        toggle("harmonize", `unison_${index}_harmonize`))
    const adsr = (title: string, prefix: string, source: int): HTMLElement => section(title, null,
        envelope(prefix, source), knob("attack", `${prefix}_attack`), knob("decay", `${prefix}_decay`),
        knob("sustain", `${prefix}_sustain`), knob("release", `${prefix}_release`))
    const monoLfo = (index: int): HTMLElement => {
        const prefix = `mono_lfo_${index}`
        return section(`Mono LFO ${index}`, null,
            wave(`${prefix}_waveform`, {prefix, phase: index - 1, poly: false}),
            choice("wave", `${prefix}_waveform`), knob("amp", `${prefix}_amplitude`),
            rate("rate", prefix), choice("sync", `${prefix}_sync`), choice("retrigger", `${prefix}_retrigger`))
    }
    const padding = (): HTMLElement => <section className="padding"/>
    return (
        <div className={`${className} window`}>
            <div className="bar">
                <span className="logo">HELM</span>
                {patchBrowser(parts, context)}
                {parts.voiceCount()}
                {parts.meter()}
                <span className="master">{knob("volume", "volume")}</span>
            </div>
            {parts.sources()}
            <div className="row">
                {oscillator(1)}
                {oscillator(2)}
                {section("Sub, Noise, Cross Mod", null,
                    wave("sub_waveform"), choice("sub wave", "sub_waveform"), toggle("octave", "sub_octave", ["0", "-1"]),
                    knob("sub", "sub_volume"), knob("shuffle", "sub_shuffle"),
                    knob("noise", "noise_volume"), knob("cross mod", "cross_modulation"))}
                {section("Feedback", null,
                    knob("amount", "osc_feedback_amount"), knob("transpose", "osc_feedback_transpose"), knob("tune", "osc_feedback_tune"))}
                {section("Voice", null,
                    knob("voices", "polyphony"), knob("bend range", "pitch_bend_range"),
                    knob("glide", "portamento"), choice("glide", "portamento_type"),
                    toggle("legato", "legato"), knob("velocity", "velocity_track"))}
            </div>
            <div className="row">
                {padding()}
                {section("Filter", "filter_on",
                    filter(3), choice("style", "filter_style"), knob("blend", "filter_blend"),
                    knob("cutoff", "cutoff"), knob("resonance", "resonance"), knob("drive", "filter_drive"), knob("key track", "keytrack"),
                    choice("shelf", "filter_shelf"), knob("env depth", "fil_env_depth"))}
                {adsr("Filter Envelope", "fil", 1)}
                {adsr("Amp Envelope", "amp", 0)}
                {section("Formant", "formant_on", formant())}
                {padding()}
            </div>
            <div className="row">
                {padding()}
                {adsr("Mod Envelope", "mod", 2)}
                {monoLfo(1)}
                {monoLfo(2)}
                {section("Poly LFO", null,
                    wave("poly_lfo_waveform", {prefix: "poly_lfo", phase: 2, poly: true}),
                    choice("wave", "poly_lfo_waveform"), knob("amp", "poly_lfo_amplitude"),
                    rate("rate", "poly_lfo"), choice("sync", "poly_lfo_sync"))}
                {section("Arpeggiator", "arp_on",
                    rate("rate", "arp"), choice("sync", "arp_sync"), knob("gate", "arp_gate"),
                    knob("octaves", "arp_octaves"), choice("pattern", "arp_pattern"))}
                {padding()}
            </div>
            <div className="row">
                {padding()}
                {section("Step Sequencer", null,
                    steps(), knob("steps", "num_steps"), knob("smooth", "step_smoothing"), rate("rate", "step", "step_sequencer"),
                    choice("sync", "step_sequencer_sync"), choice("retrigger", "step_sequencer_retrigger"))}
                {section("Distortion", "distortion_on",
                    choice("type", "distortion_type"), knob("drive", "distortion_drive"), knob("mix", "distortion_mix"))}
                {section("Stutter", "stutter_on",
                    rate("rate", "stutter"), choice("sync", "stutter_sync"),
                    rate("resample", "stutter_resample"), choice("sync", "stutter_resample_sync"), knob("softness", "stutter_softness"))}
                {section("Delay", "delay_on",
                    rate("rate", "delay"), choice("sync", "delay_sync"), knob("feedback", "delay_feedback"), knob("mix", "delay_dry_wet"))}
                {section("Reverb", "reverb_on",
                    knob("feedback", "reverb_feedback"), knob("damping", "reverb_damping"), knob("mix", "reverb_dry_wet"))}
                {padding()}
            </div>
        </div>
    )
}
