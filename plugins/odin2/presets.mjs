// Writes presets.json from the factory patches of the original: node presets.mjs <folder of Odin 2>
//
// A patch is a value tree of JUCE. What it does not have is that of the original's first patch, as PluginProcessorReadPatch.cpp
// does it, and those are the defaults of the fields. A value that is the default is left out.
import {readdirSync, readFileSync, writeFileSync} from "node:fs"
import {join} from "node:path"
import {Sources, targetName} from "./editor/names.ts"

const root = join(process.argv[2], "assets/Soundbanks/Factory Presets")
const here = import.meta.dirname
const Drawings = {
    wavedraw: ["waveDraw", 193, index => Math.sin(index / 193 * Math.PI * 2) * .9], chipdraw: ["chipDraw", 32, index => index < 16 ? .875 : -.875],
    specdraw: ["specDraw", 49, index => index === 0 ? 1 : 0]
}

const readTree = bytes => {
    let at = 0
    const compact = () => {
        const size = bytes[at++]
        let value = 0
        for (let index = 0; index < (size & 127); index++) {value += bytes[at++] * 256 ** index}
        return size > 127 ? -value : value
    }
    const text = () => {
        const end = bytes.indexOf(0, at)
        const result = bytes.toString("utf8", at, end)
        at = end + 1
        return result
    }
    const value = () => {
        const size = compact()
        if (size === 0) {return undefined}
        const [type, data] = [bytes[at], bytes.subarray(at + 1, at + size)]
        at += size
        switch (type) {
            case 1: return data.readInt32LE()
            case 2: return 1
            case 3: return 0
            case 4: return data.readDoubleLE()
            case 5: return data.toString("utf8", 0, data.indexOf(0))
            default: throw new Error(`A value of type ${type}`)
        }
    }
    const tree = () => {
        const name = text()
        const properties = {}
        for (let count = compact(); count > 0; count--) {
            const key = text()
            properties[key] = value()
        }
        return {name, properties, children: Array.from({length: compact()}, tree)}
    }
    return tree()
}
// one name for each value. The ratios and the bend range were parameters once, now they are among the others
const flat = ({children}) => Object.fromEntries(children.flatMap(({name, properties}) =>
    name === "PARAM" ? [[properties.id, properties.value]] : Object.entries(properties)))

const Oscillator = {
    type: "type", octave: "oct", semitone: "semi", fine: "fine", volume: "vol", reset: "reset", sync: "sync", wave: "analog_wave",
    pulseWidth: "pulsewidth", drift: "drift", wavetable: "wavetable", position: "position", positionMod: "pos_mod", positionSource: "mod_source",
    multiPosition: "multi_position", detune: "detune", spread: "spread", vectorA: "vec_a", vectorB: "vec_b", vectorC: "vec_c", vectorD: "vec_d",
    x: "vec_x", y: "vec_y", chipWave: "chipwave", chipNoise: "chipnoise", arpOn: "arp_on", arpSpeed: "arp_speed", step1: "step_1",
    step2: "step_2", step3: "step_3", step3On: "step_3_on", carrierWave: "carrier_wave", modulatorWave: "modulator_wave",
    carrierRatio: "carrier_ratio", modulatorRatio: "modulator_ratio", fm: "fm", fmExponential: "exp_fm", lowpass: "lp", highpass: "hp"
}
const Filter = {
    type: "type", frequency: "freq", resonance: "res", velocity: "vel", envelope: "env", keyboard: "kbd", gain: "gain", saturation: "saturation",
    transition: "sem_transition", vowels: "formant_transition", vowelLeft: "vowel_left", vowelRight: "vowel_right", polarity: "comb_polarity",
    ringAmount: "ring_mod_amount", osc1: "osc1", osc2: "osc2", osc3: "osc3", filter1: "fil1"
}
const Envelope = {attack: "attack", decay: "decay", sustain: "sustain", release: "release", loop: "loop"}
const Synced = {sync: "sync", numerator: "synctime_numerator", denominator: "synctime_denominator"}
const Lfo = {wave: "wave", frequency: "freq", reset: "reset", ...Synced}
const Effect = {on: "on", position: "position", reset: "reset", rate: "rate", amount: "amount", feedback: "feedback", mix: "drywet", ...Synced}
const under = (group, prefix, names) => Object.entries(names).map(([field, name]) => [`${group}.${field}`, `${prefix}_${name}`])
const Names = new Map([
    ...[1, 2, 3].flatMap(index => [...under(`osc${index}`, `osc${index}`, Oscillator), ...under(`filter${index}`, `fil${index}`, Filter)]),
    ["amp.filter1", "fil1_to_amp"], ["amp.filter2", "fil2_to_amp"], ...under("amp", "amp", {velocity: "velocity", gain: "gain", pan: "pan"}),
    ...under("distortion", "dist", {on: "on", algorithm: "algo", boost: "boost", mix: "drywet"}),
    ...["ampEnvelope", "filterEnvelope", "modEnvelope", "globalEnvelope"].flatMap((group, index) => under(group, `env${index + 1}`, Envelope)),
    ...["lfo1", "lfo2", "lfo3", "globalLfo"].flatMap((group, index) => under(group, `lfo${index + 1}`, Lfo)),
    ...under("delay", "delay", {
        on: "on", position: "position", time: "time", feedback: "feedback", highpass: "hp", ducking: "ducking", dry: "dry", wet: "wet", pingPong: "pingpong", ...Synced
    }),
    ...under("phaser", "phaser", {...Effect, amount: "mod", frequency: "freq"}), ...under("flanger", "flanger", Effect), ...under("chorus", "chorus", Effect),
    ...under("reverb", "reverb", {on: "on", position: "position"}),
    ...under("reverb", "rev", {delay: "delay", hall: "mid_hall", damping: "hf_damp", eqGain: "eqgain", eqFrequency: "eqfreq", mix: "drywet"}),
    ...Object.entries({unison: "unison_voices", mode: "legato", detune: "unison_detune", width: "unison_width", glide: "glide",
        bendRange: "pitchbend_amount", x: "xy_x", y: "xy_y", master: "master"}).map(([field, name]) => [`play.${field}`, name]),
    ...under("arp", "arp", {
        on: "on", oneShot: "one_shot", octaves: "octaves", direction: "direction", steps: "steps", gate: "gate",
        numerator: "synctime_numerator", denominator: "synctime_denominator"
    }),
    ...Array.from({length: 16}, (_, step) => under("arp", `step_${step}`, {
        [`on${step + 1}`]: "on", [`transpose${step + 1}`]: "transpose", [`first${step + 1}`]: "mod_1", [`second${step + 1}`]: "mod_2"
    })).flat(),
    ...Array.from({length: 9}, (_, row) => Object.entries({
        source: "source", target1: "dest_1", target2: "dest_2", scale: "scale", amount1: "amount_0", amount2: "amount_1", scaleAmount: "amount_2"
    }).map(([field, name]) => [`row${row + 1}.${field}`, `${name}_row_${row}`])).flat()
])
// the bend and the wheel are those of who plays, the original does not take them from a patch either
const Left = ["play.bend", "play.wheel"]

const schema = JSON.parse(readFileSync(join(here, "schema.json"), "utf8"))[0]
const fields = new Map(Object.entries(schema.class.fields).filter(([key]) => Number(key) >= 10)
    .flatMap(([, group]) => Object.values(group.class.fields).map(field => [`${group.name}.${field.name}`, field])))
// fields that are there because the kinds are alike, the original has nothing of the sort
const Alike = /^(osc1\.sync|filter[13]\.filter1|filter3\.osc[123])$/
const unknown = [...fields].filter(([path, {type}]) => type !== "array" && !Names.has(path) && !Left.includes(path)).map(([path]) => path)
const wrong = [...Names.keys()].filter(path => !fields.has(path) && !Alike.test(path))
if (unknown.length + wrong.length > 0) {throw new Error(`No value for ${unknown.join(", ")}, no field for ${wrong.join(", ")}`)}

const first = flat(readTree(readFileSync(join(process.argv[2], "assets/init_patch.odin"))))
const known = new Set(Sources.flatMap(entry => entry === null ? [] : [entry[0]]))
const absent = []
const rounded = value => Number(value.toPrecision(6))
const convert = (name, patch) => {
    const values = {}
    for (const [path, field] of fields) {
        if (!Names.has(path) || Alike.test(path)) {continue}
        const given = Number(patch[Names.get(path)] ?? first[Names.get(path)])
        if (!Number.isFinite(given)) {throw new Error(`${name} has no number for ${path}`)}
        if (field.type === "boolean") {
            if (given > .5 !== field.value) {values[path] = given > .5}
            continue
        }
        const {min, max} = field.constraints === "unipolar" ? {min: 0, max: 1} : field.constraints === "bipolar" ? {min: -1, max: 1}
            : field.constraints.values === undefined ? field.constraints : {min: 1, max: 12}
        const value = Math.min(max, Math.max(min, field.type === "int32" ? Math.round(given) : rounded(given)))
        if (Math.abs(value - field.value) > Math.abs(value) * 1e-6) {values[path] = value}
        if (Math.abs(value - given) > Math.abs(given) * 1e-5) {absent.push(`${name}: ${path} is ${given}, set to ${value}`)}
    }
    for (const osc of [1, 2, 3]) {
        for (const [drawing, [field, count, start]] of Object.entries(Drawings)) {
            const points = Array.from({length: count}, (_, index) => patch[`osc${osc}_${drawing}_values_${index}`])
            if (points[0] === undefined) {continue}
            const thousandths = points.map(point => Math.round(Number(point) * 1000))
            if (thousandths.every((point, index) => Math.abs(point - start(index) * 1000) < 1)) {continue}
            // a drawing of zeros only is that of a new device
            if (thousandths.every(point => point === 0)) {
                absent.push(`${name}: ${drawing} of oscillator ${osc} is empty`)
                thousandths[0] = 1
            }
            thousandths.forEach((point, index) => {if (point !== 0) {values[`osc${osc}.${field}.${index}`] = point}})
        }
    }
    for (let row = 1; row <= 9; row++) {
        const [source, scale] = [values[`row${row}.source`] ?? 0, values[`row${row}.scale`] ?? 0]
        const targets = [1, 2].filter(index => values[`row${row}.target${index}`] > 0 && (values[`row${row}.amount${index}`] ?? 0) !== 0)
        if (source === 0 || targets.length === 0) {continue}
        for (const from of [source, scale]) {if (!known.has(from)) {absent.push(`${name}: row ${row} is moved by ${from}`)}}
        for (const index of targets) {
            const target = values[`row${row}.target${index}`]
            if (targetName(target) === "") {absent.push(`${name}: row ${row} leads to ${target}`)}
        }
    }
    return values
}
const byName = (a, b) => a.localeCompare(b, "en", {numeric: true, sensitivity: "base"})
const presets = readdirSync(root, {withFileTypes: true}).filter(entry => entry.isDirectory()).map(({name}) => name).sort(byName)
    .flatMap(group => readdirSync(join(root, group)).filter(file => file.endsWith(".odin")).sort(byName).map(file => {
        const name = file.replace(/\.odin$/, "")
        // who made a patch wrote so at its end
        const author = name.match(/\[([^\]]+)]$/)?.[1]
        return {name, group, author, values: convert(`${group}/${name}`, flat(readTree(readFileSync(join(root, group, file)))))}
    }))
// a preset a line, so a change of one shows as one
writeFileSync(join(here, "presets.json"), `{"license": "GPL-3.0-or-later", "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`)
const authors = Object.entries(Object.groupBy(presets, ({author}) => author ?? "without a name")).sort(([, a], [, b]) => b.length - a.length)
console.log(`${presets.length} presets in ${new Set(presets.map(({group}) => group)).size} groups`)
console.log(authors.map(([author, own]) => `${author} (${own.length})`).join(", "))
console.log(absent.length === 0 ? "nothing is lost" : absent.join("\n"))
