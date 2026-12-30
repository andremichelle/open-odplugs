// Writes presets.json from the programs of the original: node presets.mjs <folder of cmajor>
//
// The original counts every knob from 0 to 100, the fields count in what the knobs are: Hz, milliseconds, semitones.
// A value that is the default is left out.
import {readFileSync, writeFileSync} from "node:fs"
import {join, resolve} from "node:path"

const patch = resolve(process.argv[2], "examples/patches/Pro54")
const here = import.meta.dirname
const FirstKey = 10
const FolderSize = 64
const fields = JSON.parse(readFileSync(join(here, "schema.json"), "utf8"))[0].class.fields
// what belongs to the instrument and not to a program
const keep = ["hold", "tune", "volume", "bend", "filterVersion", "a440"]

// the fields have the order of the original's parameters
const inputs = [...readFileSync(join(patch, "Pro54.cmajor"), "utf8").matchAll(/^\s*input event float (\w+)/gm)].map(([, name]) => name)
const fieldOf = new Map(inputs.map((name, index) => [name, fields[FirstKey + index]]))

const shorten = value => Number(value.toPrecision(5))
const convert = (field, raw) => {
    const unit = raw / 100.0
    const {constraints} = field
    // the oscillators and the filter of a program stand on semitones
    if (field.name === "oscAFreq") {return -24 + Math.trunc(0.375 * 127.0 * unit + 0.4)}
    if (field.name === "oscBFreq") {return shorten(-24.0 + 0.375 * 127.0 * unit)}
    const place = field.name === "filterCutoff" ? Math.trunc(120.0 * unit + 1.0e-6) / 120.0 : unit
    if (field.type === "boolean") {return raw !== 0}
    if (field.type === "int32") {return Math.trunc(raw)}
    if (constraints === "unipolar") {return shorten(unit)}
    const {min, max, scaling} = constraints
const value = shorten(scaling === "exponential" ? min * (max / min) ** place : min + (max - min) * place)
    return Math.min(max, Math.max(min, value))
}
const same = (field, value) => typeof value === "boolean" ? value === field.value : Math.abs(value - field.value) <= 1.0e-4 * Math.abs(field.value)

const {PresetBank} = await import(join(patch, "gui/presets/presetBank.js"))
const names = new Map()
const presets = [...new PresetBank().bank].map(([id, {PatchName, ...program}], index) => {
    const folder = Math.floor(index / FolderSize) + 1
    const values = {}
    for (const [name, raw] of Object.entries(program)) {
        const field = fieldOf.get(name)
        if (field === undefined || keep.includes(field.name)) {throw new Error(`${id}: ${name}`)}
        const value = convert(field, raw)
        if (!same(field, value)) {values[field.name] = value}
    }
    // a name can stand once in a group
    const key = `${folder} ${PatchName.trim()}`
    const count = (names.get(key) ?? 0) + 1
    names.set(key, count)
    if (count > 1) {console.log(`${id}: ${PatchName} for the ${count}. time in folder ${folder}`)}
    return {name: count > 1 ? `${PatchName.trim()} ${count}` : PatchName.trim(), group: `Folder ${folder}`, values}
})
const text = `{"license": "GPL-3.0", "keep": ${JSON.stringify(keep)}, "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`
writeFileSync(join(here, "presets.json"), text)
console.log(`${presets.length} presets, ${text.length} bytes`)
