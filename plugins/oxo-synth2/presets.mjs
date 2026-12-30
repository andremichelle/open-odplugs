// Writes presets.json from the patches of the original: node presets.mjs <folder of oxo_synth2>
//
// A .sy1 file holds the values as Synth1 counts them, and so do the fields. A value that is the default is left out.
import {readdirSync, readFileSync, writeFileSync} from "node:fs"
import {join} from "node:path"

const root = join(process.argv[2], "Shared/Resources")
const here = import.meta.dirname
const FirstKey = 10
const [ChorusType, FirstSource, SecondSource] = [64, 86, 88]
const ModWheel = 0xB001
const fields = JSON.parse(readFileSync(join(here, "schema.json"), "utf8"))[0].class.fields
const keep = ["volume", "wheel", "bend"]

const Prefixes = {PAD: "Pads", BAS: "Basses", SYN: "Synths", DUB: "Dub Chords", ARP: "Arpeggios"}
// the bank of Madame Eljay has no order of its own, these are by the names of its patches
const Kinds = [
    ["Drums", /\b(hat|drum)\b/i],
    ["Basses", /\bbass\b/i],
    ["Leads", /\b(lead|leader|solo|theramin|sync)\b/i],
    ["Brass", /(brass|horn|fanfare)/i],
    ["Voices", /(voice|vox|choir|voca|angel|breather)/i],
    ["Strings", /(string|cello|pizzicato)/i],
    ["Keys & Plucks", /(bell|chimes|piano|organ|harp|pluck|marimba|koto|dulcimer|clav|vibes|music box|strat|stab|short)/i],
    ["Pads", /\bpad(ding)?\b/i]
]

const read = path => {
    const [name, ...lines] = readFileSync(path, "utf8").split(/\r?\n/)
    const values = new Map(lines.map(line => line.split(",")).filter(parts => parts.length > 1).map(([id, value]) => [Number(id), Number(value)]))
    return {name: name.trim().replace(/ \?$/, ""), values}
}
const convert = values => {
    const result = {}
    for (const [id, value] of values) {
        if (id === FirstSource || id === SecondSource) {
            if (value !== ModWheel && value !== -1) {throw new Error(`source ${value}`)}
            continue
        }
        const field = fields[FirstKey + id]
        // a destination without a source moves nothing
        const plain = id - 1 === FirstSource || id - 1 === SecondSource ? values.get(id - 1) === -1 ? -1 : value
            // Synth1 counts 1, 2, 3 and 4 for its x1, x2 and x4, 3 sounds as 2
            : id === ChorusType ? [0, 0, 1, 1, 2][value]
                : field.type === "boolean" ? value !== 0 : value
        // some patches go beyond the ends, the original clamps them when it loads
        const set = typeof plain === "number" ? Math.min(field.constraints.max, Math.max(field.constraints.min, plain)) : plain
        if (set !== plain) {console.log(`${field.name} ${plain} -> ${set}`)}
        if (set !== field.value) {result[field.name] = set}
    }
    return result
}
const patches = folder => readdirSync(join(root, folder)).filter(name => name.endsWith(".sy1")).sort().map(name => read(join(root, folder, name)))
const factory = patches("Synth2 Factory").map(({name, values}) => {
    const [prefix, ...rest] = name.split(" ")
    const group = Prefixes[prefix]
    return {name: group === undefined ? "Init" : rest.join(" "), group: group ?? "Init", author: "Francois Chabloz", values: convert(values)}
})
const starter = patches("Synth2 Starter Banks/Madame Eljay").map(({name, values}) => {
    const kind = Kinds.find(([, names]) => names.test(name))?.[0] ?? "Atmospheres"
    return {name, group: `Eljay ${kind}`, author: "Madame Eljay", values: convert(values)}
})
const order = ["Pads", "Atmospheres", "Strings", "Voices", "Brass", "Keys & Plucks", "Leads", "Basses", "Drums"].map(kind => `Eljay ${kind}`)
starter.sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group) || a.name.localeCompare(b.name, "en", {numeric: true}))
// a new device has the values of Init: it is the first, so the arrows in the header lead on from there
const presets = [...factory, ...starter]
// a preset a line, so a change of one shows as one
writeFileSync(join(here, "presets.json"), `{"license": "MIT", "keep": ${JSON.stringify(keep)}, "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`)
const groups = Object.groupBy(presets, ({group}) => group)
Object.entries(groups).forEach(([group, own]) => console.log(`${group} (${own.length}): ${own.map(({name}) => name).join(", ")}`))
console.log(`${presets.length} presets`)
