import {int, isDefined, Optional} from "@opendaw/lib-std"
import {NodeIds, ValueIds} from "./ids"
import {specOf} from "./model"
import {MacroOutput, MacroSource, nodeOf, Nodes} from "./nodes"
import {Rows} from "./table"

// The patches of the original, .sxsnp: XML with the values that are not the default
export type PatchFile = {
    readonly name: string, readonly author: string, readonly macros: ReadonlyArray<string>, readonly values: ReadonlyMap<string, number>
}
const Version = 14

const Ids = new Map(Nodes.flatMap(({name, kind}) => Object.keys(Rows[kind]).map((key, index) =>
    [NodeIds[name] + ValueIds[kind][index], `${name}.${key}`] as const)))

// the numbers of the sources and the targets there and here
const Sources = new Map<int, int>([
    [100, 26], [101, 24], [201, 25], [5000, 13], [5050, 14], [5051, 15], [5060, 16], [5061, 17], [5200, 18], [5201, 19], [5202, 20], [5203, 21],
    [5400, 22], [5401, 23], [5001, 27], [5002, 28], [5100, 29], [5101, 30], [5103, 31],
    ...[0, 1, 2, 3, 4, 5].flatMap(index => [[400 + index, MacroSource + index], [410 + index, MacroOutput + index]] as Array<[int, int]>),
    ...Array.from({length: 126}, (_, index): [int, int] => [202 + index, 102 + index])
])
const Shared: ReadonlyArray<int> = [45, 40, 41, 42, 43, 44, 46, 47, 48, 49, 50, 51, 52]
const Own: Readonly<Record<string, ReadonlyArray<int>>> = {
    source: [10, 11, 15, 18, 19, 20, 30], feedback: [10, 20, 30], matrix: [10, 20, 30], mixer: [10, 15, 20, 30, 35], macro: [10, 20],
    tune: [10, 11, 14, 17, 20, 25], pan: [10, 11, 14, 17, 20, 25], main: [10, 15, 20, 25]
}
const targetIn = (kind: string, id: int): int => {
    const [shared, own] = [Shared.indexOf(id), Own[kind].indexOf(id)]
    return shared >= 0 ? shared + 1 : own >= 0 ? own + 14 : 0
}
const targetOut = (kind: string, id: int): int => id === 0 ? 0 : id < 14 ? Shared[id - 1] : Own[kind][id - 14]
const sourceOut = (id: int): int => [...Sources].find(([_, here]) => here === id)?.[0] ?? 0

// what older versions wrote for the same sound
const updated = (name: string, value: number, version: int, values: Map<string, number>): number => {
    const {kind, key} = specOf(name)
    if (kind === "source" && key === "waveform" && version < 9) {
        const moved = value > 3 ? value + 1 : value
        return new Map([[6, 13], [8, 14], [10, 15], [12, 16]]).get(Math.round(moved)) ?? moved
    }
    if (key === "env.trigger" && version === 5 && value === 2) {return 3}
    if (key === "env.trigger" && version === 7 && value === 5) {
        values.set(name.replace("trigger", "oneShot"), 1)
        return 3
    }
    if (name === "main.playMode" && version <= 3 && value > 0) {return 1}
    if (name === "main.trigger" && version === 6 && value === 1) {return 0}
    if (key === "lfo.deform" && version <= 11 && values.get(name.replace("deform", "shape")) === 7) {return value / 2.0}
    return value
}

export const read = (text: string, fileName: string): Optional<PatchFile> => {
    const root = new DOMParser().parseFromString(text, "text/xml").documentElement
    if (root.nodeName !== "patch" || !(root.getAttribute("id") ?? "").includes("six-sines")) {return undefined}
    const version = Number(root.getAttribute("version") ?? Version)
    const values = new Map<string, number>()
    root.querySelectorAll("params > p").forEach(entry => {
        const [name, value] = [Ids.get(Number(entry.getAttribute("id"))), Number(entry.getAttribute("v"))]
        if (isDefined(name) && Number.isFinite(value)) {values.set(name, value)}
    })
    ;[...values].forEach(([name, value]) => {
        const {kind, unit} = specOf(name)
        values.set(name, unit === "source" ? Sources.get(Math.round(value)) ?? 0 : unit === "target" ? targetIn(kind, Math.round(value))
            : updated(name, value, version, values))
    })
    if (version <= 10) {values.set("main.bitRateFilter", 0)}
    if (version < 14) {values.set("main.legacy", 1)}
    return {
        name: fileName.replace(/\.sxsnp$/i, ""), author: root.getAttribute("author") ?? "", values,
        macros: [...root.querySelectorAll("macroNames > macroName")].map((entry, index) =>
            entry.textContent === `Macro ${index + 1}` ? "" : entry.textContent ?? "")
    }
}

const escaped = (text: string): string => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;")
export const write = ({name, author, macros, values}: PatchFile): string => {
    const params = [...Ids].flatMap(([id, name]) => {
        const value = values.get(name)
        if (!isDefined(value)) {return []}
        const {unit} = specOf(name)
        const written = unit === "source" ? sourceOut(value) : unit === "target" ? targetOut(nodeOf(name).kind, value) : value
        return [`        <p id="${id}" v="${written.toFixed(6)}" />`]
    })
    return [
        `<patch id="org.baconpaul.six-sines" version="${Version}" name="${escaped(name)}" author="${escaped(author)}">`,
        "    <params>", ...params, "    </params>", "    <macroNames>",
        ...macros.map((title, index) => `        <macroName idx="${index}"><![CDATA[${title === "" ? `Macro ${index + 1}` : title.replace(/]]>/g, "")}]]></macroName>`),
        "    </macroNames>", "</patch>", ""
    ].join("\n")
}
