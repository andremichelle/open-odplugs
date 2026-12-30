import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {int, isDefined, Optional} from "@opendaw/lib-std"

// What a parameter prints depends on another one in two places: an LFO that follows the tempo has a note length for its
// speed, and the three knobs of the effect do something else in each effect
const Divisions = [
    "16 bars", "12 bars", "9 bars", "8 bars", "6 bars", "4.5 bars", "4 bars", "3 bars", "2.25 bars", "2 bars", "1/1.", "1/1",
    "1/2..", "1/2.", "1/2", "1/4..", "1/4.", "1/2T", "1/4", "1/8..", "1/8.", "1/4T", "1/8", "1/16.", "1/8T", "1/16", "1/16T",
    "1/32", "1/32T", "1/64T"
]
type EffectKnobs = readonly [first: string, second: Optional<string>, third: string]
const Drive: EffectKnobs = ["drive", "low pass", "level"]
const Phaser: EffectKnobs = ["depth", "speed", "feedback"]
const EffectNames: ReadonlyArray<EffectKnobs> = [
    Drive, Drive, Drive, ["rate", "bits", "mix"], ["frequency", undefined, "mix"], ["amount", "attack", "level"],
    Phaser, Phaser, Phaser, Phaser
]
const FirstPhaser = 6

export const print = ({parameters}: PluginEditorContext, name: string): string => {
    const parameter = parameters.number(name)
    if ((name === "lfo1Speed" || name === "lfo2Speed") && parameters.boolean(name.replace("Speed", "Tempo")).getControlledValue()) {
        return Divisions[Math.floor(parameter.getControlledValue() * Divisions.length / 128)]
    }
    if (name === "effectLevel" && parameters.number("effectType").getControlledValue() >= FirstPhaser) {
        const value = parameter.getControlledValue() - 64
        const percent = Math.round(value * 100 / (value >= 0 ? 63 : 64))
        return `${percent > 0 ? "+" : ""}${percent}%`
    }
    const {value, unit} = parameter.stringMapping.x(parameter.getControlledValue())
    return `${value}${unit}`
}
// what else changes the text or the name of a knob
export const dependency = (name: string): Optional<string> =>
    name === "lfo1Speed" ? "lfo1Tempo" : name === "lfo2Speed" ? "lfo2Tempo" : name.startsWith("effect") ? "effectType" : undefined
export const effectKnobs = ({parameters}: PluginEditorContext): EffectKnobs => EffectNames[parameters.number("effectType").getControlledValue()]

// what the wheel can move, in the sections of the window. The number of a destination is its key less the first
const FirstKey = 10
const Destinations: ReadonlyArray<readonly [section: string, names: ReadonlyArray<string>]> = [
    ["Oscillators", ["osc1Shape", "osc1Detune", "osc1Fm", "osc2Shape", "osc2Pitch", "osc2Fine", "oscMix", "pulseWidth", "keyShift", "oscTune", "oscPhase"]],
    ["Sub", ["subShape", "subGain", "subOctave"]],
    ["Mod Envelope", ["modEnvAttack", "modEnvDecay", "modEnvAmount", "modEnvDest"]],
    ["Filter", ["filterType", "filterCutoff", "filterResonance", "filterSaturation", "filterTrack"]],
    ["Filter Envelope", ["filterAttack", "filterDecay", "filterSustain", "filterRelease", "filterAmount"]],
    ["Amplifier", ["ampAttack", "ampDecay", "ampSustain", "ampRelease", "ampGain", "ampVelocity"]],
    ["LFO 1", ["lfo1Shape", "lfo1Dest", "lfo1Speed", "lfo1Depth"]],
    ["LFO 2", ["lfo2Shape", "lfo2Dest", "lfo2Speed", "lfo2Depth"]],
    ["Arpeggiator", ["arpType", "arpRange", "arpBeat", "arpGate"]],
    ["Voice", ["portaTime", "unisonVoices", "unisonDetune", "unisonPhase", "unisonSpread", "unisonPitch"]],
    ["Effect", ["effectType", "effectControl1", "effectControl2", "effectLevel"]],
    ["Equalizer", ["eqFrequency", "eqLevel", "eqQ", "eqTone", "pan"]],
    ["Delay", ["delayType", "delayTime", "delayFeedback", "delayMix", "delayTone", "delaySpread"]],
    ["Chorus", ["chorusType", "chorusTime", "chorusDepth", "chorusRate", "chorusFeedback", "chorusLevel"]]
]
export const destinationName = ({parameters}: PluginEditorContext, id: int): string => {
    const name = Destinations.flatMap(([, names]) => names).find(name => idOf(parameters, name) === id)
    return isDefined(name) ? nameOf(parameters, name) : id < 0 ? "Nothing" : `Parameter ${id}`
}
const nameOf = ({boolean, number}: PluginEditorContext["parameters"], name: string): string =>
    (name === "subOctave" ? boolean(name) : number(name)).name
const idOf = (parameters: PluginEditorContext["parameters"], name: string): int => parameters.key(name) - FirstKey
export const destinationEntries = (context: PluginEditorContext, field: string): ReadonlyArray<PluginEditorContext.MenuEntry> => {
    const {fields, parameters} = context
    const target = fields.number(field)
    const choose = (id: int) => () => context.edit(() => target.setValue(id))
    return [{label: "Nothing", checked: target.getValue() < 0, action: choose(-1)}, ...Destinations.map(([section, names], index) => ({
        label: section, separatorBefore: index === 0, children: () => names.map(name => {
            const id = idOf(parameters, name)
            return {label: nameOf(parameters, name), checked: target.getValue() === id, action: choose(id)}
        })
    }))]
}
