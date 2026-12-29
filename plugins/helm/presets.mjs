// Writes presets.json from the factory patches of the original: node presets.mjs <folder of Helm>
//
// A patch is brought to the version the port is made after as the original does it (src/common/load_save.cpp, varToState),
// then each value to the unit of its field. A value that is the default is left out.
import {readdirSync, readFileSync, writeFileSync} from "node:fs"
import {join} from "node:path"
import {Controls} from "./editor/table.ts"

const root = join(process.argv[2], "patches/Factory Presets")
const here = import.meta.dirname
const fields = Object.fromEntries(Object.entries(JSON.parse(readFileSync(join(here, "schema.json"), "utf8"))[0].class.fields)
    .filter(([key]) => Number(key) >= 10).map(([, field]) => [field.name, field]))
const controls = new Map(Controls.map((control, index) => [control.name, {...control, index}]))
// in the order of the DSP (src/routes.rs)
const sources = ["amp_envelope", "fil_envelope", "mod_envelope", "mono_lfo_1", "mono_lfo_2", "poly_lfo", "step_sequencer", "velocity", "note",
    "aftertouch", "mod_wheel", "pitch_wheel", "random"]
const MaxRoutes = 32

const isUpTo = (version, ...limit) => {
    const at = version.findIndex((part, index) => part !== limit[index])
    return at < 0 || version[at] < limit[at]
}
const migrate = patch => {
    const version = (patch.synth_version ?? "0.4.1").split(".").map(Number)
    const {modulations: list = [], ...settings} = isUpTo(version, 0, 4, 1) ? patch : patch.settings
    const get = name => Number(settings[name] ?? 0)
    let modulations = list.map(modulation => ({...modulation}))
    if (isUpTo(version, 0, 5, 0)) {
        if (settings.osc_mix !== undefined) {
            settings.osc_1_volume = Math.sqrt(1 - get("osc_mix"))
            settings.osc_2_volume = Math.sqrt(get("osc_mix"))
        }
        modulations = modulations.flatMap(({source, destination, amount}) => destination !== "osc_mix" ? [{source, destination, amount}]
            : [{source, destination: "osc_1_volume", amount: -amount}, {source, destination: "osc_2_volume", amount}])
    }
    if (isUpTo(version, 0, 7, 2) && get("stutter_on") !== 0) {Object.assign(settings, {stutter_resample_sync: 0, stutter_sync: 0})}
    if (isUpTo(version, 0, 8, 6)) {
        for (const index of [1, 2]) {
            settings[`osc_${index}_volume`] = Math.sqrt(get(`osc_${index}_volume`) ** 2 * Math.sqrt(.5 / ((get(`osc_${index}_unison_voices`) + 1) / 2)))
        }
        settings.sub_volume = Math.SQRT1_2 * get("sub_volume")
        if (isUpTo(version, 0, 5, 0)) {Object.assign(settings, {sub_octave: 1, cutoff: get("cutoff") - get("keytrack") * 12})}
        const type = get("filter_type")
        if (type >= 6) {
            settings.filter_on = 0
        } else if (type >= 3) {
            Object.assign(settings, {filter_shelf: type >= 5 ? 1 : type >= 4 ? 2 : 0, filter_on: 1, filter_style: 2})
        } else {
            Object.assign(settings, {filter_on: 1, filter_style: 0}, type >= 2 ? {filter_blend: 1} : type >= 1 ? {filter_blend: 2} : {})
        }
        Object.assign(settings, {distortion_on: 1, distortion_type: 0, distortion_mix: 1, distortion_drive: get("filter_saturation") + (type >= 6 ? 0 : 12)})
        if (type < 6) {settings.filter_drive = -12}
        modulations.forEach(modulation => {if (modulation.destination === "filter_saturation") {modulation.destination = "distortion_drive"}})
        let volume = get("volume")
        for (const effect of ["delay", "reverb"]) {
            const wet = get(`${effect}_dry_wet`)
            if (get(`${effect}_on`) === 0 || wet === 0 || wet === 1) {continue}
            const next = 1 - 1 / (1 + (wet / (1 - wet)) ** 2)
            settings[`${effect}_dry_wet`] = next
            volume *= Math.sqrt(wet / Math.sqrt(next))
        }
        settings.volume = volume
    }
    return {settings, modulations}
}

const camel = name => name.replace(/_([a-z0-9])/g, (_, letter) => letter.toUpperCase())
// silence below the lowest volume
const decibel = value => value <= 0 || 40 * Math.log10(value) <= -72 ? "-Infinity" : 40 * Math.log10(value)
// as toPlain of editor/model.ts
const plain = ({name, min, steps, choices}, value) => {
    if (steps > 0) {return min === 0 || choices === undefined ? value : value - min}
    if (/_(attack|decay|release)$/.test(name)) {return value * value * 1000}
    if (name.endsWith("frequency")) {return 2 ** value}
    if (name.endsWith("volume")) {return decibel(value)}
    if (name === "cutoff") {return 8.1757989156 * 2 ** (value / 12)}
    if (name === "portamento") {return 12 * 2 ** value}
    if (name === "cross_modulation") {return value * 2}
    if (name.endsWith("_tune")) {return value * 100}
    return name === "step_smoothing" ? value * 1000 : value
}
const within = ({constraints}, value) => {
    const [min, max] = constraints === "unipolar" ? [0, 1] : constraints === "bipolar" ? [-1, 1] : [constraints.min, constraints.max]
    return Math.min(max, Math.max(min, Number(value.toPrecision(6))))
}
const lost = []
const convert = (name, {settings, modulations}) => {
    const values = {}
    for (const control of controls.values()) {
        const given = Number(settings[control.name] ?? control.default)
        // the tempo is that of the project
        if (control.name === "beats_per_minute" || Math.abs(given - control.default) < 1e-6) {continue}
        const field = fields[camel(control.name)]
        const inside = Math.min(control.max, Math.max(control.min, control.steps > 0 ? Math.round(given) : given))
        const value = field.type === "boolean" ? inside > .5 : plain(control, inside)
        const set = typeof value === "number" ? within(field, value) : value
        if (set !== field.value) {values[field.name] = set}
    }
    const routes = modulations.filter(({amount}) => amount !== 0).flatMap(({source, destination, amount}) => {
        const [from, target] = [sources.indexOf(source), controls.get(destination)]
        if (from >= 0 && target?.mod === true) {return [`${from} ${target.index} ${Number(amount.toFixed(6))}`]}
        lost.push(`${name}: ${source} to ${destination}`)
        return []
    })
    if (routes.length > MaxRoutes) {lost.push(`${name}: ${routes.length - MaxRoutes} routes`)}
    if (routes.length > 0) {values.routes = routes.slice(0, MaxRoutes).join(";")}
    return values
}
const byName = (a, b) => a.localeCompare(b, "en", {numeric: true, sensitivity: "base"})
const licenses = {}
const presets = readdirSync(root, {withFileTypes: true}).filter(entry => entry.isDirectory()).map(({name}) => name).sort(byName)
    .flatMap(group => readdirSync(join(root, group)).filter(file => file.endsWith(".helm")).sort(byName).map(file => {
        const patch = JSON.parse(readFileSync(join(root, group, file), "utf8"))
        const name = file.replace(/\.helm$/, "")
        const license = /Creative Commons Attribution 4\.0/.test(patch.license) ? "CC-BY-4.0" : /GNU General Public License/.test(patch.license) ? "GPL-3.0-or-later" : "none"
        ;(licenses[license] ??= []).push(`${group}/${name}`)
        // one author writes the name in two ways, one patch of theirs has none
        const author = /^(sf)?$/i.test(patch.author.trim()) ? "SF" : patch.author.trim()
        return {name, group, author, values: convert(`${group}/${name}`, migrate(patch))}
    }))
if (licenses.none !== undefined) {throw new Error(`No license: ${licenses.none.join(", ")}`)}
// a preset a line, so a change of one shows as one
writeFileSync(join(here, "presets.json"), `{"license": "${Object.keys(licenses).sort().join(" AND ")}", "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`)
const authors = Object.entries(Object.groupBy(presets, ({author}) => author)).sort(([, a], [, b]) => b.length - a.length)
console.log(`${presets.length} presets in ${new Set(presets.map(({group}) => group)).size} groups`)
console.log(authors.map(([author, own]) => `${author} (${own.length})`).join(", "))
console.log(`GPL-3.0-or-later: ${(licenses["GPL-3.0-or-later"] ?? []).join(", ")}`)
console.log(lost.length === 0 ? "nothing is lost" : `lost: ${lost.join(", ")}`)
