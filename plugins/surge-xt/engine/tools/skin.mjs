// node engine/tools/skin.mjs <surge source> <layout.json of `convert layout`>
// The dark skin of the original for the editor: its artwork, colours and the place of each control, in editor/skin.json. What it does not name is
// that of the classic skin, as in the original
import {readFileSync, writeFileSync, existsSync} from "node:fs"

const [source, layoutFile] = process.argv.slice(2)
const dark = `${source}/resources/data/skins/dark-mode.surge-skin`, folders = [`${dark}/SVG`, `${source}/resources/classic-skin-svgs`]
const Images = [102, 105, 112, 113, 114, 117, 118, 119, 120, 121, 122, 123, 125, 126, 132, 134, 137, 140, 143, 144, 145, 146, 149, 151, 152, 153, 154,
    157, 160, 161, 162, 164, 166, 167, 168, 169, 173, 174, 175, 176, 177, 178, 179, 181, 183, 184, 191, 301, 302, 303, 304, 305, 306, 307]
// numbers with more than two digits after the point say nothing at this size
const small = svg => svg.replace(/<!--[\s\S]*?-->/g, "").replace(/<\?xml[^>]*>/, "").replace(/\s*\n\s*/g, " ").replace(/>\s+</g, "><")
    .replace(/-?\d*\.\d{3,}/g, number => String(Math.round(Number(number) * 100) / 100)).replace(/([MLHVCSQTAZ]) /g, "$1").trim()
const read = name => {
    const folder = folders.find(folder => existsSync(`${folder}/${name}.svg`))
    return folder === undefined ? undefined : small(readFileSync(`${folder}/${name}.svg`, "utf8"))
}
const images = {}
for (const id of Images) {
    const number = String(id).padStart(5, "0"), image = read(`bmp${number}`)
    const [, width] = image.match(/<svg[^>]*?width="([\d.]+)/), [, height] = image.match(/<svg[^>]*?height="([\d.]+)/)
    images[id] = {width: Number(width), height: Number(height), image, hover: read(`hover${number}`), hoverOn: read(`hoverOn${number}`),
        sync: read(`bmpTS${number}`), syncHover: read(`hoverTS${number}`)}
}
// the handles of the sliders by the classes of the skin, the plain ones are 153 and 157
for (const [name, file] of [["defH", "hslider_def"], ["modH", "hslider_mod"], ["modV", "vslider_mod"]]) {
    const vertical = name.endsWith("V")
    images[name] = {width: vertical ? 48 : 56, height: vertical ? 56 : 48, image: read(file), hover: read(`${file}_hover`), sync: read(`${file}_ts`), syncHover: read(`${file}_ts`)}
}
const Handles = {"def-hslider": "defH", "mod-hslider": "modH", "mod-vslider": "modV"}
// the words over the patch browser, its buttons and the history, and its frame: openDAW has all of that
const Words = [["197.98", "50.05"], ["284.06", "48.16"], ["474.4", "44.52"], ["323.76", "6.39"], ["157.5", "14.5"], ["159.5", "13"]]
const found = new Set()
images[102].image = images[102].image.replace(/<path[^>]*? d="M([\d.]+) ([\d.]+)[^>]*>/g, (path, x, y) => {
    const at = Words.findIndex(word => Number(word[0]) === Number(x) && Number(word[1]) === Number(y))
    if (at < 0) {return path}
    found.add(at)
    return ""
})
if (found.size !== Words.length) {throw new Error("the words of the patch browser are elsewhere")}
const controls = new Map(JSON.parse(readFileSync(layoutFile, "utf8")).map(it => [it.id, it]))
const skin = readFileSync(`${dark}/skin.xml`, "utf8").replace(/<!--[\s\S]*?-->/g, "")
const tags = name => [...skin.matchAll(new RegExp(`<${name} ([^>]*?)/?>`, "g"))].map(([, attributes]) => Object.fromEntries([...attributes.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, key, value]) => [key, value])))
// places are relative to the panel a control is in, and a panel the skin moves takes its controls with it
const near = new Map([...controls].map(([id, {x, y, parent}]) => [id, {x: x - (controls.get(parent)?.x ?? 0), y: y - (controls.get(parent)?.y ?? 0)}]))
const handles = {}
for (const {ui_identifier: id, x, y, w, h, class: kind} of tags("control")) {
    const it = controls.get(id)
    if (it === undefined) {continue}
    if (x !== undefined) {near.get(id).x = Number(x)}
    if (y !== undefined) {near.get(id).y = Number(y)}
    if (w !== undefined) {it.w = Number(w)}
    if (h !== undefined) {it.h = Number(h)}
    if (kind !== undefined) {handles[id] = Handles[kind]}
}
const spot = id => {
    const {x, y} = near.get(id), {parent} = controls.get(id)
    if (parent === "") {return [x, y]}
    const [left, top] = spot(parent)
    return [left + x, top + y]
}
const layout = Object.fromEntries([...controls.values()].filter(it => !it.component.startsWith("--GROUP"))
    .map(({id, w, h, style, image, rows, columns, offset}) => [id, [...spot(id), w, h, style, image, rows, columns, offset, handles[id]]]))
// the original draws the shapes of the LFO itself, over this picture
layout["lfo.shape"][5] = 166
// #rrggbb or #rrggbbaa. The code of the original writes the alpha first, its skins last
const colors = {}
for (const [, name, value, alpha] of readFileSync(`${source}/src/common/SkinColors.cpp`, "utf8").matchAll(/\w+\(\s*"([^"]+)",\s*0x([0-9A-Fa-f]+)(?:,\s*0x([0-9A-Fa-f]+))?\s*\)/g)) {
    const digits = value.padStart(6, "0")
    colors[name] = `#${digits.length === 8 ? digits.slice(2) + digits.slice(0, 2) : digits + (alpha ?? "")}`.toLowerCase()
}
const named = {}
for (const {id, value} of tags("color")) {
    const color = value.startsWith("#") ? value.toLowerCase() : named[value]
    if (color === undefined) {throw new Error(`${id} is ${value}, which is no colour`)}
    named[id] = colors[id] = color
}
writeFileSync(new URL("../../editor/skin.json", import.meta.url), JSON.stringify({images, layout, colors}))
