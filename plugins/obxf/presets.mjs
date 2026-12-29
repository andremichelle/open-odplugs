// Writes presets.json from the factory patches of the original: node presets.mjs <folder of OB-Xf>
//
// A patch holds each parameter as 0 to 1, a field here holds what is heard (Hz, ms, dB). A value that is the default of its
// field is left out. A patch without a license is left out too.
import {readdirSync, readFileSync, writeFileSync} from "node:fs"
import {join} from "node:path"

const root = join(process.argv[2], "assets/installer/Surge Synth Team/OB-Xf/Patches")
const here = import.meta.dirname
const fields = Object.fromEntries(Object.entries(JSON.parse(readFileSync(join(here, "schema.json"), "utf8"))[0].class.fields)
    .filter(([key]) => Number(key) >= 10).map(([, field]) => [field.name, field]))

const curve = (value, min, max, rolloff = 19) => (Math.exp(value * Math.log(rolloff + 1)) - 1) / rolloff * (max - min) + min
const same = value => value
const on = value => value >= .5
const both = value => value * 2 - 1
const third = value => Math.round(value * 2)
const voices = value => Math.min(32, 1 + Math.floor(value * 32))
const decibel = value => value <= 0 ? "-Infinity" : 20 * Math.log10(value)
const time = min => value => curve(value, min, 60000, 900)

// the original's name: [field, value], several fields one after the other
const table = {
    Volume: ["volume", value => decibel(value * 2)], Transpose: ["transpose", value => Math.round(value * 48 - 24)], Tune: ["tune", value => value * 200 - 100],
    Polyphony: ["polyphony", voices], HQMode: ["hqMode", on], UnisonVoices: ["unisonVoices", voices], Portamento: ["portamento", same],
    Unison: ["unison", on], UnisonDetune: ["unisonDetune", same], EnvLegatoMode: ["envLegatoMode", value => Math.floor(value * 3)],
    NotePriority: ["notePriority", value => Math.floor(value * 2)], VoiceReassign: ["voiceReassign", on],
    Osc1Pitch: ["osc1Pitch", value => value * 48 - 24], Osc2Pitch: ["osc2Pitch", value => value * 48 - 24], Osc2Detune: ["osc2Detune", value => curve(value, .1, 60)],
    Osc2Keytrack: ["osc2Keytrack", on], Osc1SawWave: ["osc1Saw", on], Osc1PulseWave: ["osc1Pulse", on], Osc2SawWave: ["osc2Saw", on], Osc2PulseWave: ["osc2Pulse", on],
    OscPW: ["oscPw", value => .5 + value * .475], Osc2PWOffset: ["osc2PwOffset", value => value * .475],
    EnvToPitchAmount: ["envToPitch", value => value * 36], EnvToPitchBothOscs: ["envToPitchBoth", on], EnvToPitchInvert: ["envToPitchInvert", on],
    EnvToPWAmount: ["envToPw", same], EnvToPWBothOscs: ["envToPwBoth", on], EnvToPWInvert: ["envToPwInvert", on],
    OscCrossmod: ["crossmod", same], OscSync: ["oscSync", on], OscBrightness: ["oscBrightness", same],
    Osc1Mix: ["osc1Volume", decibel], Osc2Mix: ["osc2Volume", decibel], RingModMix: ["ringModVolume", decibel], NoiseMix: ["noiseVolume", decibel],
    NoiseColor: ["noiseColor", value => value < 1 / 3 ? 0 : value < 2 / 3 ? 1 : 2],
    PitchBendUp: ["bendUp", value => Math.round(value * 48)], PitchBendDown: ["bendDown", value => Math.round(value * 48)], BendOsc2Only: ["bendOsc2Only", on],
    VibratoWave: ["vibratoWave", value => on(value) ? 1 : 0], VibratoRate: ["vibratoRate", value => 2 + 10 * value],
    FilterCutoff: ["cutoff", value => 440 * 2 ** ((value * 120 - 45) / 12)], FilterResonance: ["resonance", same], FilterEnvAmount: ["filterEnvAmount", same],
    FilterKeyFollow: ["filterKeytrack", same], FilterMode: ["filterMode", same], Filter2PoleBPBlend: ["filterBpBlend", on], Filter2PolePush: ["filterPush", on],
    Filter4PoleMode: ["filter4Pole", on], Filter4PoleXpander: ["filterXpander", on], FilterXpanderMode: ["filterXpanderMode", value => Math.round(value * 14)],
    FilterEnvInvert: ["filterEnvInvert", on], VelToFilterEnv: ["filterVelocity", same], VelToAmpEnv: ["ampVelocity", same],
    PortamentoSlop: ["portamentoSlop", same], FilterSlop: ["filterSlop", same], EnvelopeSlop: ["envelopeSlop", same], LevelSlop: ["levelSlop", same]
}
for (const lfo of ["LFO1", "LFO2"]) {
    const own = lfo.toLowerCase()
    Object.assign(table, {
        [`${lfo}TempoSync`]: [`${own}Sync`, on],
        [`${lfo}Rate`]: [`${own}Rate`, value => Math.max(.01, curve(value, 0, 250, 3775)), `${own}Division`, value => Math.floor(value * 20)],
        [`${lfo}ModAmount1`]: [`${own}Amount1`, same], [`${lfo}ModAmount2`]: [`${own}Amount2`, same], [`${lfo}PW`]: [`${own}Pw`, value => .5 + .45 * value],
        [`${lfo}Wave1`]: [`${own}Wave1`, both], [`${lfo}Wave2`]: [`${own}Wave2`, both], [`${lfo}Wave3`]: [`${own}Wave3`, both],
        [`${lfo}ToOsc1Pitch`]: [`${own}Osc1Pitch`, third], [`${lfo}ToOsc2Pitch`]: [`${own}Osc2Pitch`, third], [`${lfo}ToFilterCutoff`]: [`${own}Cutoff`, third],
        [`${lfo}ToOsc1PW`]: [`${own}Osc1Pw`, third], [`${lfo}ToOsc2PW`]: [`${own}Osc2Pw`, third], [`${lfo}ToVolume`]: [`${own}Volume`, third]
    })
}
for (const [name, own, attack, release] of [["FilterEnv", "filter", 1, 1], ["AmpEnv", "amp", 4, 8]]) {
    Object.assign(table, {
        [`${name}Attack`]: [`${own}Attack`, time(attack)], [`${name}Decay`]: [`${own}Decay`, time(attack)], [`${name}Sustain`]: [`${own}Sustain`, same],
        [`${name}Release`]: [`${own}Release`, time(release)], [`${name}AttackCurve`]: [`${own}AttackCurve`, same]
    })
}
for (let voice = 1; voice <= 8; voice++) {table[`PanVoice${voice}`] = [`pan${voice}`, both]}

const entities = {amp: "&", lt: "<", gt: ">", quot: "\"", apos: "'"}
const read = file => {
    const text = readFileSync(file, "utf8")
    const start = text.indexOf("<OB-Xf")
    const element = text.slice(start, text.indexOf(">", start))
    return Object.fromEntries([...element.matchAll(/([\w-]+)="([^"]*)"/g)]
        .map(([, name, value]) => [name, value.replace(/&(#?\w+);/g, (_, entity) => entity.startsWith("#")
            ? String.fromCodePoint(Number(entity.slice(1))) : entities[entity])]))
}
const convert = patch => {
    const values = {}
    for (const [name, targets] of Object.entries(table)) {
        if (patch[name] === undefined) {continue}
        // patches before this version count the unison voices up to 8
        const value = name === "UnisonVoices" && patch["ob-xf_version"] < "2025-12-13" ? Math.round(Number(patch[name]) * 7) / 31 : Number(patch[name])
        for (let index = 0; index < targets.length; index += 2) {
            const field = fields[targets[index]]
            const exact = targets[index + 1](value)
            // six digits are far below what can be heard, the range is the field's
            const set = typeof exact !== "number" ? exact
                : typeof field.constraints === "object" ? Math.min(field.constraints.max, Math.max(field.constraints.min, Number(exact.toPrecision(6)))) : Number(exact.toPrecision(6))
            if (set !== field.value) {values[targets[index]] = set}
        }
    }
    // the rate that is not in use says nothing
    for (const lfo of ["lfo1", "lfo2"]) {delete values[values[`${lfo}Sync`] ? `${lfo}Rate` : `${lfo}Division`]}
    return values
}
const sorted = folder => readdirSync(folder, {withFileTypes: true}).filter(({name}) => !name.startsWith("."))
    .map(({name}) => name).sort((a, b) => a.localeCompare(b, "en", {numeric: true}))
const left = []
const presets = sorted(root).flatMap(group => sorted(join(root, group)).flatMap(file => {
    const patch = read(join(root, group, file))
    // the file's name, as the original lists it: the name inside is there twice for some
    const name = file.replace(/\.fxp$/, "")
    if (!/^CC0/.test(patch.license ?? "")) {
        left.push(`${group}/${name}`)
        return []
    }
    return [{name, group, author: patch.author, values: convert(patch)}]
}))
// a preset a line, so a change of one shows as one
writeFileSync(join(here, "presets.json"), `{"license": "CC0-1.0", "keep": ["bend", "wheel"], "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`)
const authors = Object.entries(Object.groupBy(presets, ({author}) => author)).sort(([, a], [, b]) => b.length - a.length)
console.log(`${presets.length} presets in ${new Set(presets.map(({group}) => group)).size} groups, without a license and left out: ${left.join(", ")}`)
console.log(authors.map(([author, own]) => `${author} (${own.length})`).join(", "))
