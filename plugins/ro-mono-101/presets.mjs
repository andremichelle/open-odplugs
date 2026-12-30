// Writes presets of D16's LuSH-101 (.shprst) as presets of Ro Mono 101: node presets.mjs <folder with .shprst> <presets.json>
//
// A .shprst is XML with every knob from 0 to 1. LuSH-101 has more than an SH-101 (8 layers, two envelopes, two LFOs, a high-pass,
// a modulation matrix, effects), so this takes the first layer, brings it down to the one envelope and the one LFO, and prints
// what it left out. D16 does not document the curves of the knobs. Assumed here:
// - the cutoff goes from 20 Hz to 20 kHz by octaves, and the keys leave it alone at the key a preset is meant for (Reference)
// - all other sliders stand where they would stand on an SH-101
import {readdirSync, readFileSync, writeFileSync} from "node:fs"
import {basename, join} from "node:path"

const [source, target] = process.argv.slice(2)
if (target === undefined) {
    console.error("node presets.mjs <folder with .shprst> <presets.json>")
    process.exit(1)
}
const fields = Object.values(JSON.parse(readFileSync(join(import.meta.dirname, "schema.json"), "utf8"))[0].class.fields)
const keep = ["tune", "volume", "bend", "push"] // what belongs to the instrument and not to a sound
const Groups = {BS: "Basses", LD: "Leads", SY: "Synths"}
const Reference = {BS: 48, LD: 60, SY: 60}
const Ranges = ["16'", "8'", "4'", "2'"]
const Subs = ["Sqr 1 Oct", "Sqr 2 Oct", "Pulse 2 Oct"]
// measured: the self-oscillation in Hz with VCF FREQ at 0, 1, ... 10 and KYBD at 0. KYBD at 10 adds an octave per octave from key 37
const Cutoffs = [4.29, 10.22, 23.16, 47.45, 99.16, 206.02, 433.22, 940.36, 2154.76, 5352.46, 14702.03]
const UnmovedKey = 37
const LeftOut = ["DR Analog Kick.shprst"]

const clamp = (value, max) => Math.min(max, Math.max(0, value))
const cutoffSlider = hertz => {
    const above = Cutoffs.findIndex(step => step >= hertz)
    if (above <= 0) {return above === 0 ? 0 : 10}
    return above - 1 + Math.log(hertz / Cutoffs[above - 1]) / Math.log(Cutoffs[above] / Cutoffs[above - 1])
}
// the inverse of the audio taper of the LFO's pot, 5 Hz in the middle
const rateSlider = hertz => {
    const base = (1 / 0.15 - 1) ** 2
    return clamp(10 * Math.log(1 + hertz * 0.15 / 5 * (base - 1)) / Math.log(base), 10)
}

const convert = file => {
    const text = readFileSync(file, "utf8")
    const params = new Map([...text.matchAll(/<param name="([^"]*)" value="([^"]*)"/g)].map(([, name, value]) => [name, value]))
    const get = name => {
        const value = params.get(`Layer 1 ${name}`)
        if (value === undefined) {throw new Error(`${file}: no ${name}`)}
        return value
    }
    const num = name => Number(get(name))
    const pick = (list, name) => {
        const index = list.indexOf(get(name))
        if (index < 0) {throw new Error(`${file}: ${name} is ${get(name)}`)}
        return index
    }
    const [, prefix, name] = basename(file, ".shprst").match(/^(\w\w) (.*)$/)
    const kind = prefix.toUpperCase()
    const lost = []
    const lose = (condition, what) => {if (condition) {lost.push(what)}}

    const matrix = text.match(/<ModulationMatrix layer="0">.*?<\/ModulationMatrix>/s)[0]
    const byPitch = {"VCF Frequency": 0, "VCF Resonance": 0}
    for (const [, controller, parameter, amount] of matrix.matchAll(/<assign controller="([^"]*)" parameter="([^"]*)" amount="([^"]*)"/g)) {
        if (controller !== "Pitch" || !(parameter in byPitch)) {throw new Error(`${file}: ${controller} to ${parameter}`)}
        byPitch[parameter] += Number(amount)
    }
    const semitones = num("Transpose")
    if (![-12, 0, 12].includes(semitones)) {throw new Error(`${file}: transposed by ${semitones}`)}
    const key = Reference[kind]

    // filter: the matrix counts the keys from 0 to 127
    const octaves = Math.log2(1000)
    const tracking = num("VCF Keyboard") + byPitch["VCF Frequency"] * 12 / 127 * octaves
    lose(tracking < -0.02, `the filter closes by ${(-tracking).toFixed(2)} octaves per octave of the keys`)
    const vcfKybd = clamp(tracking, 1)
    const hertz = 20 * 1000 ** clamp(num("VCF Frequency") + byPitch["VCF Frequency"] * key / 127, 1)
    const moved = vcfKybd * (key + semitones - UnmovedKey) / 12

    // envelopes: ENV1 is the amplifier's, ENV2 the filter's, one has to do for both
    const envelope = index => Object.fromEntries(["Attack", "Decay", "Sustain", "Release"]
        .map(stage => [stage.toLowerCase(), num(`ENV${index} ${stage}`)]))
    const [amp, filter] = [envelope(1), envelope(2)]
    const depth = num("VCF ENV2")
    const gated = get("VCA Source") === "Gate"
    let vcaMode = 1
    let main = filter
    if (!gated && depth === 0) {
        vcaMode = 0
        main = amp
    } else if (!gated && amp.sustain >= 0.8) {
        lose(amp.release > 0.05, `the release of the amplifier (${amp.release.toFixed(2)})`)
        lose(amp.sustain < 1, "the short decay of the amplifier")
    } else if (!gated) {
        vcaMode = 0
        main = {attack: amp.attack, decay: (amp.decay + filter.decay) / 2, sustain: (amp.sustain + filter.sustain) / 2, release: amp.release}
        lost.push(`two envelopes in one (decay ${amp.decay.toFixed(2)} and ${filter.decay.toFixed(2)}, sustain ${amp.sustain.toFixed(2)} and ${filter.sustain.toFixed(2)})`)
    }
    // without MONO every note starts the envelopes
    const env = main === filter ? 2 : 1
    const legato = get("Polyphony Mono Mode") === "on" && get(`ENV${env} Trigger Source`) === "Gate"

    // one LFO: only LFO1 reaches the pitch and the filter in these presets
    const [vcoMod, vcfMod, pwm] = [num("VCO Modulation"), num("VCF LFO1"), num("VCO Pulse Modulation")]
    const lfo = {}
    if (vcoMod > 0 || vcfMod > 0) {
        const wave = get("LFO1 Waveform")
        lfo.lfoWave = {Triangle: 0, Sqr: 1, Random: 2, Noise: 3}[wave] ?? 0
        lose(!(wave in {Triangle: 0, Sqr: 1, Random: 2, Noise: 3}), `LFO wave ${wave}, now a triangle`)
        const synced = get("LFO1 Sync") === "on"
        lose(synced, `LFO in sync at ${get("LFO1 Note Rate")}, now free as at 120 bpm`)
        lose(get("LFO1 Keyboard Track") === "on", "the LFO follows the keys")
        const [over, under] = get("LFO1 Note Rate").split(" ")[0].split("/").map(Number)
        lfo.lfoRate = synced ? rateSlider(120 / 240 * under / over) : 10 * num("LFO1 Rate")
        lfo.vcoMod = 10 * vcoMod
        lfo.vcfMod = 10 * vcfMod
    }
    // the slider is either the width or the depth of its modulation
    lose(pwm > 0, `pulse width modulation of ${pwm.toFixed(2)}`)
    lose(num("HPF Frequency") > 0, `high-pass at ${num("HPF Frequency").toFixed(2)}`)
    lose(["SQR", "SAW", "SUB"].some(part => get(`Mixer ${part} Env`) === "on") && amp.sustain < 1, "the envelope on the mixer's sliders")
    lose(get("VCO Tracking") === "off" && num("Mixer SQR Volume") + num("Mixer SAW Volume") + num("Mixer SUB Volume") > 0, "fixed pitch")
    lose(get("EQ") === "on", "EQ")
    lose(get("Compression") === "on", "compressor")
    lose(params.get("FX 1 State") === "on" && num("FX1 Send") > 0, "reverb")
    lose(params.get("FX 2 State") === "on" && num("FX2 Send") > 0, "delay")
    lose(num("Super Saw Amount") > 0, "super saw")
    lose(num("Mixer Noise Volume") > 0 && get("Mixer Noise Type") !== "White", "noise colour")

    const glides = num("Portamento Time") > 0
    const wanted = {
        ...lfo,
        range: pick(Ranges, "VCO Range"),
        transpose: semitones / 12 + 1,
        pulseWidth: 10 * num("VCO Pulse Width"),
        pulseLevel: 10 * num("Mixer SQR Volume"),
        sawLevel: 10 * num("Mixer SAW Volume"),
        subLevel: 10 * num("Mixer SUB Volume"),
        subMode: pick(Subs, "Mixer SUB Wave"),
        noiseLevel: 10 * num("Mixer Noise Volume"),
        vcfFreq: cutoffSlider(hertz / 2 ** moved),
        vcfRes: 10 * clamp(num("VCF Resonance") + byPitch["VCF Resonance"] * key / 127, 1),
        vcfEnv: 10 * depth,
        vcfKybd: 10 * vcfKybd,
        vcaMode,
        trigger: legato ? 1 : 0,
        ...Object.fromEntries(Object.entries(main).map(([stage, value]) => [stage, 10 * value])),
        portamento: 10 * num("Portamento Time"),
        portaMode: glides ? pick(["Auto", "Off", "On"], "Portamento Mode") : 1
    }
    const values = {}
    for (const [id, value] of Object.entries(wanted)) {
        const field = fields.find(field => field.name === id)
        if (field === undefined || keep.includes(id)) {throw new Error(id)}
        const {min, max} = field.constraints
        const rounded = Number(value.toFixed(2))
        if (!(rounded >= min && rounded <= max)) {throw new Error(`${file}: ${id} at ${value}`)}
        if (rounded !== (field.value ?? 0)) {values[id] = rounded}
    }
    console.log(`${name}: ${lost.length === 0 ? "complete" : `without ${lost.join(", ")}`}`)
    return {name, group: Groups[kind], author: "Walter Cruz", values}
}

const files = readdirSync(source).filter(name => name.endsWith(".shprst") && !LeftOut.includes(name)).sort((a, b) => a.localeCompare(b, "en"))
const presets = files.map(name => convert(join(source, name)))
writeFileSync(target, `{"keep": ${JSON.stringify(keep)}, "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`)
console.log(`${presets.length} presets`)
