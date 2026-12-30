// node engine/tools/schema.mjs <convert> <data>: writes schema.json, the fields of the device, from the parameters of the engine.
import {execFileSync} from "node:child_process"
import {writeFileSync} from "node:fs"

const [convert, data] = process.argv.slice(2)
const Kind = {Number: 0, Integer: 1, Switch: 2, Unit: 3, Options: 4, Text: 5, Play: 6, Sample: 7, Input: 8}
const fields = JSON.parse(execFileSync(convert, ["describe", data], {maxBuffer: 1 << 28, encoding: "utf8"}))
const accepts = {accepts: ["Modulation", "Automation", "MIDIControl", "MacroMapping"], mandatory: false}
const words = name => name.replace(/([a-z])([A-Z0-9])/g, "$1 $2").replace(/([0-9])([A-Za-z])/g, "$1 $2").replace(/^./, first => first.toUpperCase())
const Playing = {wheel: "Modulation Wheel", bend: "Pitch Bend", aftertouch: "Aftertouch", breath: "Breath", expression: "Expression", sustain: "Sustain Pedal"}

const title = ({path, name}) => {
    const parts = path.split(".")
    if (Playing[path]) return Playing[path]
    if (parts[0] === "a" || parts[0] === "b") return `${parts[0].toUpperCase()} ${name ?? parts.slice(1).map(words).join(" ")}`
    if (/^fx\d+$/.test(parts[0])) {
        const slot = Number(parts[0].slice(2)) - 1
        const place = ["A1", "A2", "B1", "B2", "S1", "S2", "G1", "G2", "A3", "A4", "B3", "B4", "S3", "S4", "G3", "G4"][slot]
        return `FX ${place} ${parts[1].replace(/^p(\d+)$/, "Param $1").replace(/^t/, "T").replace(/^r/, "R")}`
    }
    return name ?? parts.map(words).join(" ")
}

const define = field => {
    const {path, kind, plain, min, max, unit, scaling, labels} = field
    const name = path.split(".").at(-1)
    const parameter = {name: title(field)}
    const rules = plain ? {} : {pointerRules: accepts}
    const value = field.default
    if (kind === Kind.Text) return {type: "string", name}
    if (kind === Kind.Sample) return {type: "pointer", name, pointerType: "AudioFile", mandatory: false}
    if (kind === Kind.Input) return {type: "pointer", name, pointerType: "SideChain", mandatory: false}
    if (kind === Kind.Switch || path.endsWith(".bipolar")) return {type: "boolean", name, value: value > 0.5, ...rules, ...(plain ? {} : {parameter})}
    if (kind === Kind.Options) return {type: "int32", name, value, constraints: {min, max}, unit: ""}
    if (kind === Kind.Integer) {
        if (path === "splitPoint" || path.endsWith("keytrackRoot")) parameter.format = "note"
        else if (labels && labels.some(label => !/^-?\d+$/.test(label))) parameter.labels = labels.map((label, index) => label || String(index))
        if (path === "activeScene") parameter.labels = ["A", "B"]
        return {type: "int32", name, value, ...rules, constraints: {min, max}, unit: "", ...(plain ? {} : {parameter})}
    }
    const shown = kind === Kind.Number ? unit : "%"
    if (min < 0 && max === -min) parameter.anchor = 0.5
    return {
        type: "float32", name, value, ...rules, constraints: {min, max, scaling: scaling === 0 ? "linear" : "exponential"}, unit: shown,
        parameter: {...parameter, ...(shown === "s" || shown === "Hz" ? {unitPrefix: true} : {fractionDigits: shown === "%" ? 1 : 2})}
    }
}

const root = {
    1: {type: "pointer", name: "host", pointerType: "InstrumentHost", mandatory: true},
    2: {type: "string", name: "label"},
    3: {type: "string", name: "icon"},
    4: {type: "boolean", name: "enabled", value: true},
    5: {type: "boolean", name: "minimized", value: false}
}
fields.forEach(field => {
    const names = field.path.split(".")
    let level = root
    field.keys.slice(0, -1).forEach((key, at) => {
        level[key] ??= {type: "object", name: names[at], class: {name: names.slice(0, at + 1).map(name => name[0].toUpperCase() + name.slice(1)).join(""), fields: {}}}
        level = level[key].class.fields
    })
    const key = field.keys.at(-1)
    if (level[key]) throw new Error(`the key of ${field.path} is taken by ${level[key].name}`)
    level[key] = define(field)
})
writeFileSync("schema.json", JSON.stringify([{
    type: "box",
    class: {name: "opendaw.surge-xt:SurgeXTDeviceBox", fields: root},
    pointerRules: {accepts: ["Device", "Selection", "MetaData", "SideChain"], mandatory: false},
    tags: {type: "device", "device-type": "instrument"}
}], null, 1) + "\n")
console.log(`${fields.length} fields, ${fields.filter(field => !field.plain && field.kind < Kind.Text).length} parameters`)
