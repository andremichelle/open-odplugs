import css from "./Window.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Legato, Pans, Parts, Priorities, Xpander} from "./parts"
import {className as skin, place} from "./skin"

const className = Html.adoptStyleSheet(css, "OBXfWindow")
export const WindowSize = {width: 1150, height: 485} as const

const Knobs: ReadonlyArray<[widget: string, parameter: string]> = [
    ["volumeKnob", "volume"], ["transposeKnob", "transpose"], ["tuneKnob", "tune"],
    ["portamentoKnob", "portamento"], ["unisonDetuneKnob", "unisonDetune"], ["bendKnob", "bend"], ["wheelKnob", "wheel"],
    ["osc1PitchKnob", "osc1Pitch"], ["osc2DetuneKnob", "osc2Detune"], ["osc2PitchKnob", "osc2Pitch"], ["oscPWKnob", "oscPw"], ["osc2PWOffsetKnob", "osc2PwOffset"],
    ["envToPitchAmountKnob", "envToPitch"], ["envToPWAmountKnob", "envToPw"], ["oscCrossmodKnob", "crossmod"], ["oscBrightnessKnob", "oscBrightness"],
    ["osc1VolKnob", "osc1Volume"], ["osc2VolKnob", "osc2Volume"], ["ringModVolKnob", "ringModVolume"], ["noiseVolKnob", "noiseVolume"], ["vibratoRateKnob", "vibratoRate"],
    ["filterCutoffKnob", "cutoff"], ["filterResonanceKnob", "resonance"], ["filterEnvAmountKnob", "filterEnvAmount"], ["filterKeyTrackKnob", "filterKeytrack"],
    ["portamentoSlopKnob", "portamentoSlop"], ["filterSlopKnob", "filterSlop"], ["envelopeSlopKnob", "envelopeSlop"], ["levelSlopKnob", "levelSlop"]
]
const Buttons: ReadonlyArray<[widget: string, parameter: string, picture: string]> = [
    ["hqModeButton", "hqMode", "button"], ["unisonButton", "unison", "button"], ["osc1SawButton", "osc1Saw", "button"], ["osc1PulseButton", "osc1Pulse", "button"],
    ["osc2SawButton", "osc2Saw", "button"], ["osc2PulseButton", "osc2Pulse", "button"], ["oscSyncButton", "oscSync", "button"], ["bendOsc2OnlyButton", "bendOsc2Only", "button"],
    ["envToPitchBothOscsButton", "envToPitchBoth", "slim1"], ["envToPitchInvertButton", "envToPitchInvert", "slim1"],
    ["envToPWBothOscsButton", "envToPwBoth", "slim1"], ["envToPWInvertButton", "envToPwInvert", "slim1"],
    ["filter4PoleModeButton", "filter4Pole", "slim1"], ["filterEnvInvertButton", "filterEnvInvert", "slim1"]
]
const Routes: ReadonlyArray<[widget: string, parameter: string]> = [
    ["ToOsc1PitchButton", "Osc1Pitch"], ["ToOsc2PitchButton", "Osc2Pitch"], ["ToFilterCutoffButton", "Cutoff"],
    ["ToOsc1PWButton", "Osc1Pw"], ["ToOsc2PWButton", "Osc2Pw"], ["ToVolumeButton", "Volume"]
]

// OB-Xf's panel with the graphics of its default theme, everything where the theme has it
export const OBXfWindow = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui, parameters} = context
    const {part, frame, knob, button, cycle, route, digits, menu, slider, wave, follow, voices, showIf} = Parts(context)
    // ui.parameter wraps a control in an element without a box, the control in it gets the place
    const at = (widget: string, control: HTMLElement): HTMLElement => {
        const element = control.matches(".part, .knob, .slider, .led") ? control : control.querySelector<HTMLElement>(".part, .knob, .slider")
        place(element ?? control, widget)
        return control
    }
    const hint = (widget: string, control: HTMLElement, text: string): HTMLElement => {
        lifecycle.own(ui.tooltip(control.querySelector<HTMLElement>(".part") ?? control, () => text))
        return at(widget, control)
    }

    const lfo = (index: int): HTMLElement => {
        const [prefix, sync] = [`lfo${index}`, [`lfo${index}Sync`]]
        return (
            <div className="group">
                {at(`${prefix}TempoSyncButton`, button(`${prefix}Sync`, `slim${index}`))}
                {showIf(<div className="group">{at(`${prefix}RateKnob`, knob(`${prefix}Rate`))}</div>, sync, on => !on)}
                {showIf(<div className="group">{at(`${prefix}RateKnob`, knob(`${prefix}Division`))}</div>, sync, on => on)}
                {at(`${prefix}ModAmount1Knob`, knob(`${prefix}Amount1`))}
                {at(`${prefix}ModAmount2Knob`, knob(`${prefix}Amount2`))}
                {[1, 2, 3].map(shape => at(`${prefix}Wave${shape}Knob`, knob(`${prefix}Wave${shape}`)))}
                {at(`${prefix}PWSlider`, slider(`${prefix}Pw`, "up"))}
                {at(`${prefix}Wave2Label`, wave("wave2", [`${prefix}Pw`], width => Math.min(23, Math.round(width * 24))))}
                {Routes.map(([widget, parameter]) => at(prefix + widget, route(prefix + parameter, `dual${index}`)))}
            </div>
        )
    }
    const lfos = [lfo(1), lfo(2)]
    const selects = [part("slim1", "press"), part("slim2", "press")]
    const select = (index: int): void => {
        lfos.forEach((element, other) => element.classList.toggle("hidden", other !== index))
        selects.forEach((element, other) => frame(element, other === index ? 2 : 0))
    }
    selects.forEach((element, index) => element.onclick = () => select(index))
    select(0)

    const envelope = (prefix: string, widget: string, velocity: string): ReadonlyArray<HTMLElement> => [
        ...["Attack", "Decay", "Sustain", "Release"].map(name => at(`${widget}${name}Knob`, knob(prefix + name))),
        at(`${widget}AttackCurveSlider`, slider(`${prefix}AttackCurve`, "across")),
        at(velocity, slider(`${prefix}Velocity`, "across"))
    ]
    const poles = ["filter4Pole", "filterXpander"]
    // the number of the voices of unison is dark while there is none
    const unison = digits("unisonVoices", "poly", 1)
    lifecycle.own(parameters.boolean("unison").catchupAndSubscribe(owner =>
        unison.querySelector(".part")?.classList.toggle("dark", !owner.getControlledValue())))
    // of the original's 0 to 50, the pulse gets as thin as 46 of the first knob
    const pulse = (first: number, second = 0.0): int => Math.min(49, Math.round(first * 46.0) + Math.round(second * 46.0))
    const triangle = (saw: boolean, pulse: boolean): int => saw || pulse ? 0 : 1

    return (
        <div className={`${className} ${skin} i-window`}>
            {Knobs.map(([widget, parameter]) => at(widget, knob(parameter)))}
            {Buttons.map(([widget, parameter, picture]) => at(widget, button(parameter, picture)))}
            {hint("osc2KeytrackButton", button("osc2Keytrack", "keytrack"), "Oscillator 2 follows the keys")}
            {hint("voiceReassignButton", button("voiceReassign", "reassign"), "A key that is played again takes the voice that it had")}
            {at("polyphonyMenu", digits("polyphony", "poly", 1))}
            {at("unisonVoicesMenu", unison)}
            {at("bendDownRangeMenu", digits("bendDown", "bend", 0))}
            {at("bendUpRangeMenu", digits("bendUp", "bend", 0))}
            {at("envLegatoModeMenu", menu("envLegatoMode", "legato", Legato))}
            {at("notePriorityMenu", menu("notePriority", "priority", Priorities))}
            {at("osc1TriangleLabel", follow("triangle", ["osc1Saw", "osc1Pulse"], triangle))}
            {at("osc2TriangleLabel", follow("triangle", ["osc2Saw", "osc2Pulse"], triangle))}
            {at("osc1PulseLabel", wave("pulse", ["oscPw"], pulse))}
            {at("osc2PulseLabel", wave("pulse", ["oscPw", "osc2PwOffset"], pulse))}
            {at("noiseColorButton", cycle("noiseColor", "noise", 3))}
            {at("vibratoWaveButton", cycle("vibratoWave", "vibrato", 2))}
            {at("filterModeLabel", follow("filtermode", ["filter4Pole", "filterXpander", "filterBpBlend"], (four, xpander, blend) =>
                four ? xpander ? 3 : 2 : blend ? 1 : 0))}
            {at("filterOptionsLabel", follow("filteroptions", ["filter4Pole"], four => four ? 1 : 0))}
            {showIf(<div className="group">{at("filterModeKnob", knob("filterMode"))}</div>, poles, (four, xpander) => !(four && xpander))}
            {showIf(<div className="group">{at("filterXpanderModeMenu", menu("filterXpanderMode", "xpander", Xpander))}</div>, poles, (four, xpander) => four && xpander)}
            {showIf(<div className="group">
                {at("filter2PoleBPBlendButton", button("filterBpBlend", "slim1"))}
                {at("filter2PolePushButton", button("filterPush", "slim1"))}
            </div>, poles, four => !four)}
            {showIf(<div className="group">{at("filter4PoleXpanderButton", button("filterXpander"))}</div>, poles, four => four)}
            {selects.map((element, index) => at(`lfo${index + 1}SelectButton`, element))}
            {lfos}
            {envelope("filter", "filterEnv", "velToFilterEnvSlider")}
            {envelope("amp", "ampEnv", "velToAmpEnvSlider")}
            {Array.from({length: Pans}, (_, pan) => [
                at(`pan${pan + 1}Knob`, knob(`pan${pan + 1}`)),
                ...voices(pan).map((light, bank) => at(`voice${bank * Pans + pan + 1}LED`, light))
            ])}
        </div>
    )
}
