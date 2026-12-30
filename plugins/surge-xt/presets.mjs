// node presets.mjs <convert> <data>: the factory patches of Surge XT as presets.json, with the build of engine/tools/convert.cpp.
import {execFileSync} from "node:child_process"
import {writeFileSync} from "node:fs"

const [convert, data] = process.argv.slice(2)
const patches = JSON.parse(execFileSync(convert, ["presets", data, "engine/data/library.bin"], {maxBuffer: 1 << 28, encoding: "utf8"}))
// starting points and lessons, no sounds to play
const Examples = ["Templates", "Tutorials"]
const taken = new Set()
const presets = patches.filter(({group}) => !Examples.includes(group.split("/")[0])).map(({name, group, author, values}) => {
    // folders below a group become a part of its name, the menu has one level
    const label = group.replaceAll("/", ", ")
    if (taken.has(`${label}/${name}`)) throw new Error(`${label}/${name} is there twice`)
    taken.add(`${label}/${name}`)
    return {name, group: label, ...(author ? {author} : {}), values}
})
writeFileSync("presets.json", JSON.stringify({
    license: "GPL-3.0-or-later",
    keep: ["wheel", "bend", "aftertouch", "breath", "expression", "sustain", "fxBypass"],
    presets
}) + "\n")
console.log(`${presets.length} presets in ${new Set(presets.map(({group}) => group)).size} groups`)
