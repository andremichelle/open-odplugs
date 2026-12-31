// writes schema.json, src/spec.rs and editor/kinds.ts from one list of the modules
import {writeFileSync} from "node:fs"
const id = "opendaw.synthkit"
const slot = name => ({type: "field", name, pointerRules: {accepts: ["VoltageConnection"], mandatory: false}})
const macro = {pointerRules: {accepts: ["MacroMapping"], mandatory: false}}
const knob = (name, value, min, max, unit = "", scaling = "linear") => ({type: "float32", name, ...macro, value, constraints: {min, max, scaling}, unit})
const percent = (name, value, min = 0, max = 1) => knob(name, value, min, max, "%")
const whole = (name, value, min, max, unit = "") => ({type: "int32", name, ...macro, value, constraints: {min, max}, unit})
const choice = (name, value, length) => ({type: "int32", name, value, constraints: {length}, unit: ""})
const toggle = (name, value) => ({type: "boolean", name, value})
const rate = [knob("rate", 2, 0.03, 30, "Hz", "exponential"), choice("sync", 0, 17)]
export const kinds = [
    ["Keys", [], ["pitch", "gate", "velocity"], [toggle("legato", false)]],
    ["Oscillator", ["pitch", "fm", "width", "sync"], ["sine", "triangle", "saw", "pulse"],
        [whole("octave", 0, -4, 4), whole("semi", 0, -12, 12, "st"), knob("fine", 0, -100, 100, "ct"), percent("pulseWidth", 0.5, 0.03, 0.5), percent("fmAmount", 0), toggle("fixed", false)]],
    ["Supersaw", ["pitch"], ["output"], [percent("detune", 0.3), percent("mix", 0.7)]],
    ["Noise", [], ["output"], [toggle("pink", false)]],
    ["Envelope", ["gate"], ["output"], [knob("attack", 4, 0.5, 10000, "ms", "exponential"), knob("decay", 480, 1, 20000, "ms", "exponential"),
        percent("sustain", 0.45), knob("release", 300, 1, 20000, "ms", "exponential")]],
    ["Lfo", ["restart"], ["output"], [choice("wave", 0, 4), ...rate, knob("phase", 0, 0, 360, "°"), percent("depth", 1), toggle("keys", false)]],
    ["SampleHold", ["input", "clock"], ["output"], [...rate, percent("smooth", 0)]],
    ["Filter", ["input", "cutoffInput", "pitch"], ["output"], [knob("cutoff", 640, 20, 20000, "Hz", "exponential"), percent("resonance", 0.2),
        percent("amount", 0.6, -1, 1), percent("keyFollow", 0), choice("mode", 0, 4), toggle("steep", true)]],
    ["Amp", ["input", "level"], ["output"], [knob("gain", 0, -60, 12, "dB")]],
    ["Mixer", ["input1", "input2", "input3", "input4", "input5"], ["output"], [1, 2, 3, 4, 5].map(n => percent(`level${n}`, 0.7))],
    ["Shaper", ["input", "driveInput"], ["output"], [choice("shape", 0, 3), knob("drive", 12, 0, 36, "dB")]],
    ["Value", [], ["output"], [knob("value", 0, -128, 128)]],
    ["Add", ["a", "b"], ["output"], []],
    ["Multiply", ["a", "b"], ["output"], []],
    ["Range", ["input"], ["output"], [knob("from", 0, -128, 128), knob("to", 1, -128, 128), toggle("bipolar", false)]],
    ["Quantize", ["input"], ["output"], [toggle("songKey", false)]],
    ["Compare", ["a", "b"], ["gate"], []],
    ["Glide", ["input"], ["output"], [knob("time", 120, 1, 5000, "ms", "exponential"), toggle("tied", false)]],
    ["Scope", ["input"], [], []],
    ["Out", ["left", "right"], [], [knob("volume", -6, -60, 6, "dB")]]
]
const box = (name, fields, extra = {}) => ({type: "box", class: {name: `${id}:${name}`, fields}, ...extra})
const module = ([name, inputs, outputs, values], kind) => box(`${name}Box`, {
    1: {type: "pointer", name: "device", pointerType: "ModuleCollection", mandatory: true},
    2: {type: "int32", name: "index", constraints: "index", unit: ""},
    3: {type: "pointer", name: "patch", pointerType: "ModuleCollection", mandatory: true},
    4: {type: "int32", name: "kind", value: kind, constraints: {values: [kind]}, unit: ""},
    5: {type: "int32", name: "x", value: 0, constraints: "any", unit: ""},
    6: {type: "int32", name: "y", value: 0, constraints: "any", unit: ""},
    ...Object.fromEntries(inputs.map((each, index) => [10 + index, slot(each)])),
    ...Object.fromEntries(outputs.map((each, index) => [20 + index, slot(each)])),
    ...Object.fromEntries(values.map((each, index) => [30 + index, each]))
}, {pointerRules: {accepts: ["Selection"], mandatory: false}})
const all = ["Modulation", "Automation", "MIDIControl", "MacroMapping"]
const hub = (name, accepts, mandatory = false) => ({type: "field", name, pointerRules: {accepts: [accepts], mandatory}})
const device = box("SynthkitDeviceBox", {
    1: {type: "pointer", name: "host", pointerType: "InstrumentHost", mandatory: true},
    2: {type: "string", name: "label"}, 3: {type: "string", name: "icon"},
    4: {type: "boolean", name: "enabled", value: true}, 5: {type: "boolean", name: "minimized", value: false},
    10: hub("modules", "ModuleCollection"), 11: hub("connections", "ConnectionCollection"), 12: hub("links", "FxBundlerMapping"),
    // the pointer names the patch that plays: when two people load a preset at once, a live room drops the patch it does not name
    13: hub("patches", "ModuleCollection"), 14: {type: "pointer", name: "patch", pointerType: "ModuleCollection", mandatory: false},
    ...Object.fromEntries(Array.from({length: 8}, (_, index) => [20 + index, {type: "float32", name: `macro${index + 1}`,
        pointerRules: {accepts: all, mandatory: false}, value: 0, constraints: "unipolar", unit: "", parameter: {name: `Macro ${index + 1}`}}]))
}, {pointerRules: {accepts: ["Device", "Selection", "MetaData", "SideChain"], mandatory: false}, tags: {type: "device", "device-type": "instrument"}})
const patch = box("PatchBox", {
    1: {type: "pointer", name: "device", pointerType: "ModuleCollection", mandatory: true},
    2: {type: "int32", name: "index", constraints: "index", unit: ""},
    3: {type: "int32", name: "voices", value: 8, constraints: {min: 1, max: 16}, unit: ""},
    4: hub("members", "ModuleCollection"),
    // what a lesson says, shown beside the grid while nothing is selected
    5: {type: "string", name: "text"},
    6: hub("owner", "ModuleCollection", true),
    ...Object.fromEntries(Array.from({length: 8}, (_, index) => [10 + index, {type: "string", name: `macroName${index + 1}`}]))
})
const member = {type: "pointer", name: "patch", pointerType: "ModuleCollection", mandatory: true}
const index = {type: "int32", name: "index", constraints: "index", unit: ""}
const connection = box("ConnectionBox", {
    1: {type: "pointer", name: "device", pointerType: "ConnectionCollection", mandatory: true}, 2: index,
    3: {type: "pointer", name: "source", pointerType: "VoltageConnection", mandatory: true},
    4: {type: "pointer", name: "target", pointerType: "VoltageConnection", mandatory: true}, 5: member
})
const link = box("LinkBox", {
    1: {type: "pointer", name: "device", pointerType: "FxBundlerMapping", mandatory: true}, 2: index,
    3: {type: "pointer", name: "target", pointerType: "MacroMapping", mandatory: true},
    4: {type: "int32", name: "macro", value: 0, constraints: {length: 8}, unit: ""},
    5: {type: "float32", name: "amount", value: 0, constraints: "bipolar", unit: ""}, 6: member
})
writeFileSync("schema.json", JSON.stringify([device, patch, connection, link, ...kinds.map(module)], null, 1))
const range = field => field.type === "float32" ? `Knob {min: ${f(field.constraints.min)}, max: ${f(field.constraints.max)}, value: ${f(field.value)}, scale: Scale::${field.constraints.scaling === "linear" ? "Linear" : "Exponential"}}`
    : field.type === "boolean" ? `Knob {min: 0.0, max: 1.0, value: ${f(Number(field.value))}, scale: Scale::Choice}`
        : field.constraints.length ? `Knob {min: 0.0, max: ${f(field.constraints.length - 1)}, value: ${f(field.value)}, scale: Scale::Choice}`
            : `Knob {min: ${f(field.constraints.min)}, max: ${f(field.constraints.max)}, value: ${f(field.value)}, scale: Scale::Whole}`
const f = n => Number.isInteger(n) ? `${n}.0` : String(n)
const none = "Knob {min: 0.0, max: 0.0, value: 0.0, scale: Scale::Choice}"
writeFileSync("src/spec.rs", `//! Written by schema.mjs together with schema.json.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scale {Linear, Exponential, Whole, Choice}
#[derive(Clone, Copy, Debug)]
pub struct Knob {pub min: f32, pub max: f32, pub value: f32, pub scale: Scale}
pub const KINDS: usize = ${kinds.length};
pub const KNOBS: usize = 8;
${kinds.map(([name], kind) => `pub const ${name.replace(/(?<=.)([A-Z])/g, "_$1").toUpperCase()}: usize = ${kind};`).join("\n")}
pub const SPEC: [[Knob; KNOBS]; KINDS] = [
${kinds.map(([, , , values]) => `    [${[...values.map(range), ...Array(8 - values.length).fill(none)].join(", ")}]`).join(",\n")}
];
`)
const fieldOf = field => {
    const base = {name: field.name, value: field.value, unit: field.unit ?? ""}
    if (field.type === "boolean") {return {...base, value: Number(field.value), type: "switch", min: 0, max: 1}}
    if (field.constraints.length) {return {...base, type: "choice", min: 0, max: field.constraints.length - 1}}
    const {min, max, scaling} = field.constraints
    return {...base, type: field.type === "int32" ? "whole" : scaling, min, max}
}
writeFileSync("editor/kinds.ts", `// Written by schema.mjs together with schema.json.
export type FieldSpec = {
    readonly name: string, readonly value: number, readonly unit: string
    readonly type: "linear" | "exponential" | "whole" | "choice" | "switch", readonly min: number, readonly max: number
}
export type KindName = ${kinds.map(([name]) => `"${name}"`).join(" | ")}
export type Kind = {
    readonly name: KindName, readonly inputs: ReadonlyArray<string>, readonly outputs: ReadonlyArray<string>
    readonly fields: ReadonlyArray<FieldSpec>
}
export const Kinds: ReadonlyArray<Kind> = [
${kinds.map(([name, inputs, outputs, values]) => `    ${JSON.stringify({name, inputs, outputs, fields: values.map(fieldOf)})}`).join(",\n")}
]
`)
