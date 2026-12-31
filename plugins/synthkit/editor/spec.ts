import type {int} from "@opendaw/lib-std"
import {FieldSpec, Kind, KindName, Kinds} from "./kinds"

export type Signal = "sound" | "control" | "pitch" | "gate"
export type SlotSpec = {
    readonly name: string, readonly label: string, readonly signal: Signal
    /** what the slot takes while it has no cable, `field` is a switch between two of them */
    readonly tag?: string | { readonly field: string, readonly names: readonly [string, string] }
    readonly wave?: int
    /** shown while this is the only input with a cable */
    readonly alone?: string
}
export type KnobSpec = { readonly field: string, readonly label: string, readonly names?: ReadonlyArray<string> }
export type ChoiceSpec = { readonly field: string, readonly names: ReadonlyArray<string> }
export type ModuleSpec = {
    readonly kind: Kind, readonly title: string, readonly signal: Signal, readonly group: string
    readonly width: int, readonly height: int
    readonly inputs: ReadonlyArray<SlotSpec>, readonly outputs: ReadonlyArray<SlotSpec>
    /** rows of the picture */
    readonly display: int
    readonly choices: ReadonlyArray<ChoiceSpec>
    readonly knobs: ReadonlyArray<ReadonlyArray<KnobSpec>>
    readonly sliders: boolean, readonly number: boolean
}

/** the grid's step in pixels */
export const Cell = 24
/** the DSP computes no more */
export const MaxModules = 64
export const Groups = ["Sources", "Modulation", "Sound", "Math", "Tools"] as const
/** the note lengths of a synced rate, 0 is Hertz (QUARTERS in src/engine.rs) */
export const Lengths = ["Hz", "8/1", "4/1", "2/1", "1/1", "3/4", "1/2", "1/2T", "3/8", "1/4", "1/4T", "3/16", "1/8", "1/8T", "1/16", "1/16T", "1/32"]
export const QuarterNote = 9

const slot = (name: string, label: string, signal: Signal, tag?: SlotSpec["tag"], wave?: int): SlotSpec => ({name, label, signal, tag, wave})
const knob = (field: string, label: string, names?: ReadonlyArray<string>): KnobSpec => ({field, label, names})
type Parts = Partial<Omit<ModuleSpec, "kind" | "height">> & Pick<ModuleSpec, "title" | "signal" | "group" | "width">
const spec = (name: KindName, parts: Parts): ModuleSpec => {
    const kind = Kinds.find(kind => kind.name === name) ?? Kinds[0]
    const {inputs = [], outputs = [], display = 0, choices = [], knobs = [], sliders = false, number = false} = parts
    return {
        ...parts, kind, inputs, outputs, display, choices, knobs, sliders, number,
        height: 1 + Math.max(inputs.length, outputs.length) + display + choices.length + knobs.length * 3
    }
}
const out = (signal: Signal, label: string = "Out") => slot("output", label, signal)
const rate = {field: "sync", names: ["Hz", "Notes"]}

export const Modules: ReadonlyArray<ModuleSpec> = [
    spec("Keys", {
        title: "Keys", signal: "pitch", group: "", width: 6,
        outputs: [slot("pitch", "Pitch", "pitch"), slot("gate", "Gate", "gate"), slot("velocity", "Velocity", "control")],
        choices: [{field: "legato", names: ["Retrigger", "Legato"]}]
    }),
    spec("Oscillator", {
        title: "Oscillator", signal: "sound", group: "Sources", width: 8,
        inputs: [slot("pitch", "Pitch", "pitch", {field: "fixed", names: ["Keys", "Fixed"]}), slot("fm", "FM", "sound"),
            slot("width", "Width", "control"), slot("sync", "Sync", "sound")],
        outputs: [slot("sine", "Sine", "sound", undefined, 0), slot("triangle", "Triangle", "sound", undefined, 1),
            slot("saw", "Saw", "sound", undefined, 2), slot("pulse", "Pulse", "sound", undefined, 3)],
        knobs: [[knob("octave", "Octave"), knob("semi", "Semi"), knob("fine", "Fine"), knob("pulseWidth", "Width"), knob("fmAmount", "FM")]]
    }),
    spec("Supersaw", {
        title: "Supersaw", signal: "sound", group: "Sources", width: 5, display: 2,
        inputs: [slot("pitch", "Pitch", "pitch", "Keys")], outputs: [out("sound", "")], knobs: [[knob("detune", "Detune"), knob("mix", "Mix")]]
    }),
    spec("Noise", {
        title: "Noise", signal: "sound", group: "Sources", width: 5, display: 2,
        outputs: [out("sound")], choices: [{field: "pink", names: ["White", "Pink"]}]
    }),
    spec("Envelope", {
        title: "Envelope", signal: "control", group: "Modulation", width: 8, display: 3,
        inputs: [slot("gate", "Gate", "gate", "Keys")], outputs: [out("control")],
        knobs: [[knob("attack", "Attack"), knob("decay", "Decay"), knob("sustain", "Sustain"), knob("release", "Release")]]
    }),
    spec("Lfo", {
        title: "LFO", signal: "control", group: "Modulation", width: 6, display: 2,
        inputs: [slot("restart", "Restart", "gate", {field: "keys", names: ["Free", "Keys"]})], outputs: [out("control")], choices: [rate],
        knobs: [[knob("wave", "Wave", ["Sine", "Tri", "Saw", "Square"]), knob("rate", "Rate")], [knob("phase", "Phase"), knob("depth", "Depth")]]
    }),
    spec("SampleHold", {
        title: "S&H", signal: "control", group: "Modulation", width: 6, display: 2,
        inputs: [slot("input", "In", "sound", "Random"), slot("clock", "Clock", "gate")], outputs: [out("control")], choices: [rate],
        knobs: [[knob("rate", "Rate"), knob("smooth", "Smooth")]]
    }),
    spec("Filter", {
        title: "Filter", signal: "sound", group: "Sound", width: 8, display: 3,
        inputs: [slot("input", "In", "sound"), slot("cutoffInput", "Cutoff", "control"), slot("pitch", "Pitch", "pitch", "Keys")], outputs: [out("sound")],
        choices: [{field: "mode", names: ["Low", "Band", "High", "Notch"]}, {field: "steep", names: ["12 dB", "24 dB"]}],
        knobs: [[knob("cutoff", "Cutoff"), knob("resonance", "Reso"), knob("amount", "Amount"), knob("keyFollow", "Key")]]
    }),
    spec("Amp", {
        title: "Amp", signal: "sound", group: "Sound", width: 4,
        inputs: [slot("input", "In", "sound"), slot("level", "Level", "control")], outputs: [out("sound")], knobs: [[knob("gain", "Gain")]]
    }),
    spec("Mixer", {
        title: "Mixer", signal: "sound", group: "Sound", width: 5, sliders: true,
        inputs: [1, 2, 3, 4, 5].map(index => slot(`input${index}`, String(index), "sound")), outputs: [out("sound", "")]
    }),
    spec("Shaper", {
        title: "Shaper", signal: "sound", group: "Sound", width: 5, display: 2,
        inputs: [slot("input", "In", "sound"), slot("driveInput", "Drive", "control")], outputs: [out("sound")],
        knobs: [[knob("shape", "Shape", ["Soft", "Hard", "Fold"]), knob("drive", "Drive")]]
    }),
    spec("Value", {title: "Value", signal: "control", group: "Math", width: 4, number: true, outputs: [out("control", "")]}),
    spec("Add", {
        title: "Add", signal: "control", group: "Math", width: 4,
        inputs: [slot("a", "A", "control"), slot("b", "B", "control")], outputs: [out("control")]
    }),
    spec("Multiply", {
        title: "Multiply", signal: "control", group: "Math", width: 4,
        inputs: [slot("a", "A", "control"), slot("b", "B", "control")], outputs: [out("control")]
    }),
    spec("Range", {
        title: "Range", signal: "control", group: "Math", width: 5,
        inputs: [slot("input", "In", "control")], outputs: [out("control")], choices: [{field: "bipolar", names: ["0 to 1", "±1"]}],
        knobs: [[knob("from", "From"), knob("to", "To")]]
    }),
    spec("Quantize", {
        title: "Quantize", signal: "pitch", group: "Math", width: 5, display: 2,
        inputs: [slot("input", "In", "pitch")], outputs: [out("pitch")], choices: [{field: "songKey", names: ["Notes", "Key"]}]
    }),
    spec("Compare", {
        title: "Compare", signal: "gate", group: "Math", width: 5,
        inputs: [slot("a", "A", "control"), slot("b", "B", "control")], outputs: [slot("gate", "Gate", "gate")]
    }),
    spec("Glide", {
        title: "Glide", signal: "pitch", group: "Tools", width: 5, display: 2,
        inputs: [slot("input", "In", "pitch", "Keys")], outputs: [out("pitch")], choices: [{field: "tied", names: ["Always", "Tied"]}],
        knobs: [[knob("time", "Time")]]
    }),
    spec("Scope", {title: "Scope", signal: "sound", group: "Tools", width: 8, display: 4, inputs: [slot("input", "In", "sound")]}),
    spec("Out", {
        title: "Out", signal: "sound", group: "", width: 5,
        inputs: [{...slot("left", "Left", "sound"), alone: "Mono"}, slot("right", "Right", "sound")], knobs: [[knob("volume", "Volume")]]
    })
]

export namespace Values {
    export const fieldOf = ({kind: {fields}}: ModuleSpec, name: string): FieldSpec => fields.find(field => field.name === name) ?? fields[0]

    export const unitOf = ({type, min, max}: FieldSpec, value: number): number =>
        type === "exponential" ? Math.log(value / min) / Math.log(max / min) : (value - min) / (max - min)

    export const valueOf = ({type, min, max}: FieldSpec, unit: number): number => {
        const limited = Math.min(1, Math.max(0, unit))
        if (type === "exponential") {return min * (max / min) ** limited}
        const value = min + limited * (max - min)
        return type === "linear" ? value : Math.round(value)
    }

    const plain = (value: number, digits: int): string => String(Number(value.toFixed(digits)))

    export const print = ({unit, name}: FieldSpec, value: number): string => {
        const sign = value > 0 && (unit === "ct" || unit === "st" || name === "amount" || name === "octave") ? "+" : ""
        switch (unit) {
            case "%": return `${sign}${Math.round(value * 100)}%`
            case "Hz": return value >= 10000 ? `${plain(value / 1000, 1)} kHz` : value >= 1000 ? `${plain(value / 1000, 2)} kHz` : `${plain(value, value < 10 ? 2 : 0)} Hz`
            case "ms": return value >= 1000 ? `${plain(value / 1000, 2)} s` : `${plain(value, value < 10 ? 1 : 0)} ms`
            case "dB": return `${plain(value, 1)} dB`
            case "°": return `${Math.round(value)}°`
            case "ct": return `${sign}${Math.round(value)} ct`
            case "": return `${sign}${plain(value, 2)}`
            default: return `${sign}${plain(value, 2)}`
        }
    }

    // "1.2k", "1.5 s", "70%", "-6 dB"
    export const parse = ({unit, min, max, type}: FieldSpec, text: string): number => {
        const [, digits, suffix] = /^\s*([+-]?[\d.,]+)\s*([a-z%]*)/i.exec(text) ?? []
        const number = Number.parseFloat((digits ?? "").replace(",", "."))
        const end = (suffix ?? "").toLowerCase()
        const factor = unit === "%" ? 0.01 : unit === "Hz" && end.startsWith("k") ? 1000 : unit === "ms" && end === "s" ? 1000 : 1
        const value = Math.min(max, Math.max(min, number * factor))
        return type === "whole" ? Math.round(value) : value
    }
}
