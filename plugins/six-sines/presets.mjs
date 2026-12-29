// Writes presets.json from the factory patches of the original: node presets.mjs <folder of Six Sines>
//
// The editor of this port reads such files too, so its code does the conversion here. A value that is the default of its field is
// left out.
import {readdirSync, readFileSync, writeFileSync} from "node:fs"
import {join} from "node:path"
import {build} from "esbuild"

const root = join(process.argv[2], "resources/factory_patches")
const here = import.meta.dirname
const entry = 'export {read} from "./files"\nexport {initialOf, Names, specOf, toPort} from "./model"'
const {outputFiles: [{text}]} = await build({
    stdin: {contents: entry, resolveDir: join(here, "editor"), loader: "ts"}, bundle: true, format: "esm", write: false
})
const {read, initialOf, Names, specOf, toPort} = await import(`data:text/javascript;base64,${Buffer.from(text).toString("base64")}`)

// as much of a DOMParser as such a file needs
const entities = {amp: "&", lt: "<", gt: ">", quot: "\"", apos: "'"}
const decode = value => value.replace(/&(#?\w+);/g, (_, entity) => entity.startsWith("#")
    ? String.fromCodePoint(entity[1] === "x" ? parseInt(entity.slice(2), 16) : Number(entity.slice(1))) : entities[entity])
const element = (nodeName, attributes, textContent = "") => {
    const known = new Map([...attributes.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, decode(value)]))
    return {nodeName, textContent, getAttribute: name => known.get(name) ?? null}
}
globalThis.DOMParser = class {
    parseFromString(source) {
        const lists = {
            "params > p": () => [...source.matchAll(/<p\s([^>]*?)\/>/g)].map(([, attributes]) => element("p", attributes)),
            "macroNames > macroName": () => [...source.matchAll(/<macroName\s([^>]*?)(?:\/>|>(.*?)<\/macroName>)/gs)].map(([, attributes, content = ""]) =>
                element("macroName", attributes, content.startsWith("<![CDATA[") ? content.slice(9, -3) : decode(content)))
        }
        const [, attributes] = source.match(/<patch\s([^>]*)>/)
        return {documentElement: {...element("patch", attributes), querySelectorAll: selector => lists[selector]()}}
    }
}

const [device] = JSON.parse(readFileSync(join(here, "schema.json"), "utf8"))
const childOf = (fields, name) => Object.values(fields).find(field => field.name === name)
const fieldOf = path => path.split(".").reduce((field, name) => field.type === "array" ? field.element : childOf(field.class.fields, name), device)
const convert = ({name, author, macros, values}, group) => {
    const result = {patch: `${group}/${name}`, author}
    for (const path of Names) {
        const field = fieldOf(path)
        const exact = toPort(specOf(path).unit, values.get(path) ?? initialOf(path))
        const limits = field.constraints === "unipolar" ? {min: 0, max: 1} : field.constraints === "bipolar" ? {min: -1, max: 1} : field.constraints
        const value = field.type === "boolean" ? exact > .5 : exact === -Infinity ? "-Infinity"
            : Math.min(limits.max, Math.max(limits.min, Number(exact.toPrecision(6))))
        const same = typeof value === "number" ? Math.abs(value - field.value) <= Math.abs(value) * 1e-5 : value === field.value
        if (!same) {result[path] = value}
    }
    macros.forEach((title, index) => {if (title !== "") {result[`macro${index + 1}.title`] = title}})
    return result
}
const byName = (a, b) => a.localeCompare(b, "en", {numeric: true, sensitivity: "base"})
const presets = readdirSync(root, {withFileTypes: true}).filter(entry => entry.isDirectory()).map(({name}) => name).sort(byName)
    .flatMap(group => readdirSync(join(root, group)).filter(file => file.endsWith(".sxsnp")).sort(byName).map(file => {
        const patch = read(readFileSync(join(root, group, file), "utf8"), file)
        return {name: patch.name, group, author: patch.author === "" ? undefined : patch.author, values: convert(patch, group)}
    }))
// a preset a line, so a change of one shows as one
writeFileSync(join(here, "presets.json"), `{"license": "MIT", "presets": [\n${presets.map(preset => JSON.stringify(preset)).join(",\n")}\n]}\n`)
const authors = Object.entries(Object.groupBy(presets, ({author}) => author)).sort(([, a], [, b]) => b.length - a.length)
console.log(`${presets.length} presets in ${new Set(presets.map(({group}) => group)).size} groups`)
console.log(authors.map(([author, own]) => `${author === "undefined" ? "without a name" : author} (${own.length})`).join(", "))
