import {createElement} from "@opendaw/lib-jsx"
import {Dragging} from "@opendaw/lib-dom"
import {int, Option} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import type {Places} from "./assets"
import {place, Scale} from "./skin"

type Strip = {readonly width: number, readonly height: number, readonly frames: int, readonly columns: int}

const Strips = {
    knob: {width: 25, height: 25, frames: 128, columns: 16},
    metal: {width: 25, height: 25, frames: 128, columns: 16},
    wheel: {width: 10, height: 71, frames: 64, columns: 16},
    voices: {width: 20, height: 14, frames: 32, columns: 1},
    filter: {width: 10, height: 28, frames: 3, columns: 1}
} satisfies Record<string, Strip>

// the controls by the names that the original has for them
const Knobs: Readonly<Record<string, string>> = {
    PolyModFilterEnv: "polyModFilterEnv", PolyModOscB: "polyModOscB",
    OscAFreq: "oscAFreq", OscAPW: "oscAPw", OscBFreq: "oscBFreq", OscBFreqFine: "oscBFine", OscBPWAmount: "oscBPw",
    MixerOscALevel: "mixerOscA", MixerOscBLevel: "mixerOscB", MixerNoiseLevel: "mixerNoise", ExternalInputLevel: "mixerExternal",
    FilterCutoff: "filterCutoff", FilterResonance: "filterResonance", FilterEnvAmt: "filterEnvAmount", FilterKeyboardTracking: "filterKeyboard",
    FilterAttack: "filterAttack", FilterDecay: "filterDecay", FilterSustain: "filterSustain", FilterRelease: "filterRelease",
    AmplifierAttack: "ampAttack", AmplifierDecay: "ampDecay", AmplifierSustain: "ampSustain", AmplifierRelease: "ampRelease",
    DelayTime: "delayTime", DelaySpread: "delaySpread", DelayDepth: "delayDepth", DelayRate: "delayRate", DelayFeedback: "delayFeedback",
    DelayHiCut: "delayLowCut", DelayLoCut: "delayHighCut", DelayWet: "delayWet",
    LfoFrequency: "lfoFrequency", WheelModulationLfoNoise: "wheelModNoise", Glide: "glide", Analog: "analog"
}
const MetalKnobs: Readonly<Record<string, string>> = {MasterTune: "tune", Volume: "volume"}
const Buttons: Readonly<Record<string, string>> = {
    PolyModFreqA: "polyModFreqA", PolyModPWA: "polyModPwA", PolyModFilt: "polyModFilter",
    OscASaw: "oscASaw", OscAPulse: "oscAPulse", OscASync: "oscASync",
    OscBShapeSaw: "oscBSaw", OscBShapeTri: "oscBTri", OscBShapePulse: "oscBPulse", OscBSubOsc: "oscBLowFreq", OscBKKeyboardTracking: "oscBKeyboard",
    Repeat: "repeat", LfoMidiSync: "lfoTempoSync", LfoShapeSaw: "lfoSaw", LfoShapeTri: "lfoTri", LfoShapePulse: "lfoPulse",
    WheelModulationFreqOscA: "wheelModFreqA", WheelModulationFreqOscB: "wheelModFreqB", WheelModulationPWA: "wheelModPwA",
    WheelModulationPWB: "wheelModPwB", WheelModulationFilter: "wheelModFilter",
    FilterHPF: "filterHpf", FilterInvertEnv: "filterEnvInvert", Drone: "hold", Unison: "unison", Velocity: "velocity", Release: "release",
    DelayINV: "delayInvert", DelayON: "delayOn", DelaySync: "delaySync", DelayMidi: "delayTempoSync", TestTone: "a440"
}

// The parts of the original's panel at `places`. Each shows a frame of one of its pictures
export const Parts = (context: PluginEditorContext, places: Places) => {
    const {lifecycle, parameters, ui} = context

    const strip = (picture: keyof typeof Strips, name: string, at: string): HTMLElement => {
        const {width, height, frames, columns}: Strip = Strips[picture]
        const rows = frames / columns
        const parameter = parameters.number(name)
        const [x, y] = places[at]
        const element = place(<div className={`strip i-${picture}`} style={{backgroundSize: `${columns * 100}% ${rows * 100}%`}}/>, x, y, width, height)
        const state = {frame: -1}
        lifecycle.own(parameter.catchupAndSubscribe(owner => {
            const frame = Math.min(frames - 1, Math.floor(owner.getControlledUnitValue() * frames))
            if (frame === state.frame) {return}
            state.frame = frame
            element.style.backgroundPosition = `${-(frame % columns) * width * Scale}px ${-Math.floor(frame / columns) * height * Scale}px`
        }))
        return element
    }
    const knob = (picture: "knob" | "metal", name: string, at: string): HTMLElement =>
        ui.parameter(strip(picture, name, at), parameters.number(name))

    // the panel shows it dark, the picture lies over it while it is on
    const button = (name: string, at: string): HTMLElement => {
        const parameter = parameters.boolean(name)
        const [x, y] = places[at]
        const light: HTMLElement = <i className={`light i-${at === "TestTone" ? "grey" : "button"}`}/>
        const element = place(<div className="button">{light}</div>, x, y, 13, 19)
        lifecycle.ownAll(
            parameter.catchupAndSubscribe(owner => element.classList.toggle("on", owner.getControlledValue())),
            ui.tooltip(element, () => parameter.name))
        return ui.parameter(element, parameter, {flyout: false})
    }

    const wheel = (): HTMLElement => ui.parameter(strip("wheel", "wheel", "ModWheel"), parameters.number("wheel"))

    // springs back to the middle when it is let go
    const bend = (): HTMLElement => {
        const parameter = parameters.number("bend")
        const element = strip("wheel", "bend", "PitchBend")
        const spring = (): void => {
            context.edit(() => parameter.setUnitValue(0.5), false)
            context.mark()
        }
        lifecycle.ownAll(
            ui.tooltip(element, () => "Bend, springs back when it is let go"),
            Dragging.attach(element, ({clientY: start}) => {
                context.mark()
                return Option.wrap({
                    update: ({clientY}) => context.edit(() =>
                        parameter.setUnitValue(Math.min(1.0, Math.max(0.0, 0.5 + (start - clientY) / 100.0))), false),
                    cancel: spring,
                    approve: spring
                })
            }))
        return ui.parameter(element, parameter, {change: false})
    }

    const voices = (): HTMLElement => {
        const element = strip("voices", "voices", "ActiveVoices")
        lifecycle.own(ui.tooltip(element, () => "Voices"))
        return ui.parameter(element, parameters.number("voices"), {flyout: false})
    }

    // a line for each filter, a click on it takes that one
    const versions = (): HTMLElement => {
        const parameter = parameters.number("filterVersion")
        const names = ["New AA: after the circuit, with less aliasing", "New: after the circuit", "Old: the filter of the Pro-53"]
        const [x, y] = places.FilterVersion
        const lights = strip("filter", "filterVersion", "FilterVersion")
        const rows = names.map((text, index) => {
            const row = place(<div className="choice"/>, 0, index * 9 - 0.5, 50, 9)
            lifecycle.ownAll(ui.choice(row, parameter, 2 - index), ui.tooltip(row, () => text))
            return row
        })
        const element = place(<div>{rows}</div>, x, y, 50, 28)
        return <div>{lights}{ui.parameter(element, parameter, {change: false})}</div>
    }

    // the high pass is a band pass with the new filters
    const bandPass = (): HTMLElement => {
        const [x, y] = places.BPF
        const element = place(<i className="picture i-bpf"/>, x, y, 17, 9)
        lifecycle.own(parameters.number("filterVersion").catchupAndSubscribe(owner => element.classList.toggle("hidden", owner.getControlledValue() < 1)))
        return element
    }

    // all knobs and buttons that have a place
    const controls = (): ReadonlyArray<HTMLElement> => Object.keys(places).flatMap(at =>
        at in Knobs ? [knob("knob", Knobs[at], at)] : at in MetalKnobs ? [knob("metal", MetalKnobs[at], at)] : at in Buttons ? [button(Buttons[at], at)] : [])

    return {controls, wheel, bend, voices, versions, bandPass}
}
