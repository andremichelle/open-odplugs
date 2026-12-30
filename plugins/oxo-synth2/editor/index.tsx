import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Parts} from "./parts"
import {OxoSynth2Window, WindowSize} from "./window"

export {OxoSynth2Window}

const className = Html.adoptStyleSheet(css, "OxoSynth2Editor")

// What is played with, drawn as in the window. The button opens all sections
export default (context: PluginEditorContext): HTMLElement => {
    const {badge, knob, toggle, waves, lights, section} = Parts(context)
    context.ui.presetSteps()
    const open = (): void => context.ui.window({title: "Oxo Synth2", icon: "Piano", ...WindowSize}, OxoSynth2Window)
    return (
        <div className={`${className} panel`}>
            {section("Oscillators", 172, 176,
                badge(14, 47, "1"), waves(52, 47, "osc1Shape"), badge(96, 47, "2"), waves(134, 47, "osc2Shape"),
                knob(30, 92, "mix", "oscMix"), knob(86, 92, "p/w", "pulseWidth"), knob(142, 92, "FM", "osc1Fm"),
                knob(30, 143, "detune", "osc1Detune"), knob(86, 143, "pitch 2", "osc2Pitch"), knob(142, 143, "sub", "subGain"))}
            {section("Filter", 204, 176,
                knob(27, 41, "freq", "filterCutoff"), knob(73, 41, "res", "filterResonance"), knob(119, 41, "sat", "filterSaturation"),
                knob(27, 92, "A", "filterAttack"), knob(73, 92, "D", "filterDecay"), knob(119, 92, "S", "filterSustain"),
                knob(27, 143, "R", "filterRelease"), knob(73, 143, "amount", "filterAmount"), knob(119, 143, "track", "filterTrack"),
                lights(150, 98, 24, "filterType", ["LP12", "LP24", "HP12", "BP12", "diode"]))}
            {section("Amplifier", 100, 176,
                knob(27, 41, "A", "ampAttack"), knob(73, 41, "D", "ampDecay"), knob(27, 92, "S", "ampSustain"),
                knob(73, 92, "R", "ampRelease"), knob(27, 143, "gain", "ampGain"), knob(73, 143, "velocity", "ampVelocity"))}
            <div className="tools">
                <button className="button open" onclick={open}>Editor</button>
                {toggle(33, 34, 66, "arp", "arpOn", "Arpeggiator on or off")}
                {toggle(33, 58, 66, "unison", "unisonOn", "Several voices for a key")}
                {knob(33, 92, "wheel", "wheel")}
                {knob(33, 143, "volume", "volume")}
            </div>
        </div>
    )
}
