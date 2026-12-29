import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Parts} from "./parts"

const className = Html.adoptStyleSheet(css, "HelmWindow")
export const WindowSize = {width: 1128, height: 700} as const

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
