import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {clamp, int, isDefined, Optional} from "@opendaw/lib-std"
import {choicesOf, isPlain, Kind, nodeOf, Nodes, Ops, sourceName, targetName} from "./nodes"
import {Patches} from "./patches"
import {Initials, Rows, Unit} from "./table"

// What a value is in the original: every number of the editor is in these units, the box holds plain ones (ms, Hz, dB)
export type Spec = {
    readonly name: string
    readonly kind: Kind
    readonly key: string
    readonly title: string
    readonly min: number
    readonly max: number
    readonly initial: number
    readonly unit: Unit
    readonly choices: Optional<ReadonlyArray<string>>
}
// a node or a part of it, held for pasting
export type Clip = {readonly type: string, readonly values: ReadonlyMap<string, number>}

const [TimeLow, TimeHigh] = [0.6931471824646, 10.1267113685608]
const ShortestTime = 0.5
const specs = new Map<string, Spec>()

export const specOf = (name: string): Spec => {
    const known = specs.get(name)
    if (known !== undefined) {return known}
    const {kind, prefix} = nodeOf(name)
    const key = name.slice(name.indexOf(".") + 1)
    const [text, min, max, initial, unit] = Rows[kind][key]
    // the lists of the original are longer than the ranges it gives the host
    const highest = key === "env.trigger" ? 4 : key === "trigger" ? 2 : max
    const spec: Spec = {
        name, kind, key, title: `${prefix} ${text}`, min, max: highest, initial: Initials[name] ?? initial, unit, choices: choicesOf(kind, key)
    }
    specs.set(name, spec)
    return spec
}
const Names: ReadonlyArray<string> = Nodes.flatMap(({name, kind}) => Object.keys(Rows[kind]).map(key => `${name}.${key}`))

const tidy = (value: number): number => Math.round(value * 1e6) / 1e6
const milliseconds = (value: number): number =>
    value < 2.0 / 1024.0 ? ShortestTime : clamp(Math.exp(TimeLow + value * (TimeHigh - TimeLow)) - 2.0, ShortestTime, 25000.0)
const toPort = (unit: Unit, value: number): number => {
    switch (unit) {
        case "whole": case "source": case "target": return Math.round(value)
        case "step": return Math.round(value * 1000.0)
        case "offset": return value * 12.0
        case "x1200": return value * 1200.0
        case "ratio": case "rate": return 2.0 ** value
        case "pitch": return 440.0 * 2.0 ** (value / 12.0)
        case "glide": return 1000.0 * 2.0 ** value
        case "gain": return value <= 0.0 ? Number.NEGATIVE_INFINITY : 60.0 * Math.log10(value)
        case "time": return milliseconds(value)
        default: return value
    }
}
const fromPort = (unit: Unit, value: number): number => {
    switch (unit) {
        case "step": return value / 1000.0
        case "offset": return value / 12.0
        case "x1200": return value / 1200.0
        case "ratio": case "rate": return Math.log2(value)
        case "pitch": return 12.0 * Math.log2(value / 440.0)
        case "glide": return Math.log2(value / 1000.0)
        case "gain": return Number.isFinite(value) ? 10.0 ** (value / 60.0) : 0.0
        case "time": return value <= ShortestTime * 1.0001 ? 0.0 : (Math.log(value + 2.0) - TimeLow) / (TimeHigh - TimeLow)
        default: return value
    }
}

const triplet = (exponent: int, scale: string): string => {
    if (exponent < 2) {return `1/${1 << 2 - exponent} ${scale === "" ? "note" : scale}`}
    const wholes = 1 << exponent - 2
    if (scale === "") {return wholes === 1 ? "whole note" : `${wholes} whole notes`}
    if (scale === "triplet") {return wholes === 1 ? "whole triplet" : `${wholes} whole triplets`}
    return exponent >= 3 ? `${wholes * 1.5} whole notes` : "dotted whole note"
}
// 33 lengths, the shortest is none: the order is straight, the next one's triplet, dotted
const noteOfTime = (value: number): string => {
    const index = Math.round(clamp(value, 0.0, 1.0) * 32.0)
    if (index === 0) {return "0 s"}
    if (index >= 31) {return triplet(5, index === 31 ? "" : "dotted")}
    const [step, exponent] = [(index - 1) % 3, Math.floor((index - 1) / 3) - 5]
    return step === 0 ? triplet(exponent, "") : step === 1 ? triplet(exponent + 1, "triplet") : triplet(exponent, "dotted")
}
const noteOfRate = (value: number): string => {
    const [whole, part] = [Math.floor(-value), 2.0 ** (-value - Math.floor(-value))]
    return part > 1.41 ? triplet(whole + 1, "dotted") : part > 1.167 ? triplet(whole + 2, "triplet") : triplet(whole + 1, "")
}
const times = (value: number, unit: string): string => `${value < 0.0 ? "1/" : ""}${(2.0 ** Math.abs(value)).toFixed(4)} ${unit}`
const cubed = (value: number): number => 60.0 * Math.log10(value)

export const print = ({key, kind, unit, choices}: Spec, value: number, synced = false): string => {
    if (isDefined(choices)) {return choices[Math.round(value)] ?? String(value)}
    switch (unit) {
        case "percent": case "step": return `${(value * 100.0).toFixed(2)} %`
        case "ratio": return times(value, "x")
        case "offset": return times(value, "offset")
        case "x1200": return times(value, "x")
        case "fine": return `${value.toFixed(4)}  cents`
        case "cents": return `${value.toFixed(2)} cents`
        case "semitones": return `${value.toFixed(2)} semitones`
        case "hertz": return `${value.toFixed(2)} Hz`
        case "pitch": return `${(440.0 * 2.0 ** (value / 12.0)).toFixed(2)} Hz`
        case "plain": return `${value.toFixed(2)} `
        case "rate": return synced ? noteOfRate(value) : `${(2.0 ** value).toFixed(2)} Hz`
        case "gain": return value <= 0.0 ? "-inf dB" : `${cubed(value).toFixed(2)} dB`
        case "glide": return value <= -8.0 ? "Off" : value < 0.0 ? `${(1000.0 * 2.0 ** value).toFixed(1)} ms` : `${(2.0 ** value).toFixed(4)} s`
        case "time": {
            if (synced) {return noteOfTime(value)}
            const length = Math.max(0.0, Math.exp(TimeLow + value * (TimeHigh - TimeLow)) - 2.0)
            return length < 1000.0 ? `${length.toFixed(1)} ms` : `${(length / 1000.0).toFixed(2)} s`
        }
        case "switch": return key === "env.scales" ? (value > 0.5 ? "Scale" : "Add") : value > 0.5 ? "On" : "Off"
        case "source": return sourceName(value)
        case "target": return targetName(kind, value)
        default: return key === "lfo.stepCount" ? `${value} steps` : key.startsWith("bend") ? `${value.toFixed(2)} ` : String(Math.round(value))
    }
}
// a typed value, in the unit it is shown in unless it names another
export const parse = ({unit, min, max}: Spec, text: string): Optional<number> => {
    const typed = text.trim().toLowerCase()
    const numbers = typed.match(/-?\d*[.,]?\d+/g)?.map(part => Number(part.replace(",", ".")))
    if (typed === "off" && unit === "glide" || typed.startsWith("-inf")) {return min}
    const first = numbers?.at(0)
    if (first === undefined || !Number.isFinite(first)) {return undefined}
    const seconds = typed.includes("ms") ? first / 1000.0 : first
    const value = ((): number => {
        switch (unit) {
            case "percent": case "step": return first / 100.0
            case "ratio": case "offset": case "x1200": {
                const divided = typed.startsWith("1/") && numbers !== undefined && numbers.length > 1 ? numbers[1] : first < 0.0 ? -first : 0.0
                return divided > 0.0 ? -Math.log2(divided) : Math.log2(first)
            }
            case "pitch": return 12.0 * Math.log2(first / 440.0)
            case "rate": return Math.log2(first)
            case "glide": return Math.log2(seconds)
            case "gain": return 10.0 ** (first / 60.0)
            case "time": return (Math.log(seconds * 1000.0 + 2.0) - TimeLow) / (TimeHigh - TimeLow)
            default: return first
        }
    })()
    return Number.isNaN(value) ? undefined : clamp(value, min, max)
}

export type Model = ReturnType<typeof Model>

// The values of the original on the box of the odPlug
export const Model = (context: PluginEditorContext) => {
    const {fields, lifecycle, parameters, project} = context
    type Access = {readonly read: (controlled: boolean) => number, readonly write: (value: number) => void}
    const known = new Map<string, Access>()
    const access = (name: string): Access => {
        const found = known.get(name)
        if (found !== undefined) {return found}
        const {unit} = specOf(name)
        const made = ((): Access => {
            if (unit === "switch") {
                if (isPlain(name)) {
                    const field = fields.boolean(name)
                    return {read: () => Number(field.getValue()), write: value => field.setValue(value > 0.5)}
                }
                const parameter = parameters.boolean(name)
                return {
                    read: controlled => Number(controlled ? parameter.getControlledValue() : parameter.getValue()),
                    write: value => parameter.setValue(value > 0.5)
                }
            }
            if (isPlain(name)) {
                const field = fields.number(name)
                return {read: () => tidy(fromPort(unit, field.getValue())), write: value => field.setValue(toPort(unit, value))}
            }
            const parameter = parameters.number(name)
            return {
                read: controlled => tidy(fromPort(unit, controlled ? parameter.getControlledValue() : parameter.getValue())),
                write: value => parameter.setValue(toPort(unit, value))
            }
        })()
        known.set(name, made)
        return made
    }
    const get = (name: string): number => access(name).read(true)
    const isOn = (name: string): boolean => get(name) > 0.5
    const [patch, author] = [fields.string("patch"), fields.string("author")]
    const macroTitles = Ops.map(op => fields.string(`macro${op}.title`))

    // what was there when a drag began, to go back to it: `revert` of the context would take back more than the drag
    const before = new Map<string, number>()
    let changed = true
    // inside of `edit`
    const set = (name: string, value: number): void => {
        const {min, max, unit} = specOf(name)
        const {read, write} = access(name)
        if (!before.has(name)) {before.set(name, read(false))}
        write(unit === "source" || unit === "target" ? value : clamp(value, min, max))
        changed = true
    }
    const change = (name: string, value: number): void => {if (value !== access(name).read(false)) {context.edit(() => set(name, value))}}

    // the values of a patch that are not the defaults, by name
    const valuesOf = (index: int): ReadonlyMap<string, number> => {
        const list = Patches[index]?.[4] ?? []
        return new Map(Array.from({length: list.length / 2}, (_, at) => [Names[list[at * 2]], list[at * 2 + 1]]))
    }
    const initial = (name: string): number => {
        const {unit, initial} = specOf(name)
        return unit === "source" || unit === "target" ? 0 : initial
    }
    // some patches share a name: the one that was loaded stays until the name is another
    let loaded = -1
    let loads = 0
    const index = (): int => {
        const name = patch.getValue()
        if (loaded < 0 || pathOf(loaded) !== name) {loaded = Patches.findIndex((_, at) => pathOf(at) === name)}
        return loaded
    }
    const pathOf = (at: int): string => `${Patches[at][0]}/${Patches[at][1]}`
    const apply = (name: string, by: string, titles: ReadonlyArray<string>, values: ReadonlyMap<string, number>): void => context.edit(() => {
        Names.forEach(name => access(name).write(values.get(name) ?? initial(name)))
        macroTitles.forEach((field, index) => field.setValue(titles[index] ?? ""))
        patch.setValue(name)
        author.setValue(by)
        loads++
        changed = true
    })
    // -1 is the state without a patch
    const load = (at: int): void => {
        loaded = at
        const row = Patches[at]
        if (row === undefined) {return apply("Init", "", [], new Map())}
        apply(pathOf(at), row[2], row[3] === 0 ? [] : row[3], valuesOf(at))
    }
    const isDirty = (): boolean => {
        const at = index()
        if (at < 0 && patch.getValue() !== "Init") {return false}
        const values = valuesOf(at)
        // the box holds times and ratios as 32-bit floats
        return Names.some(name => {
            const {unit} = specOf(name)
            const stored = values.get(name) ?? initial(name)
            const wanted = unit === "whole" ? Math.round(stored) : stored
            const value = access(name).read(false)
            return Math.abs(value - wanted) > 1e-3 && !(unit === "time" && Math.max(value, wanted) < 0.0237)
        })
    }
    const partOf = (node: string, part: string): ReadonlyArray<string> => {
        const isIn = (key: string): boolean => part === "node" || (part === "envelope" ? key.startsWith("env.")
            : part === "lfo" ? key.startsWith("lfo.") : key.startsWith("mod."))
        return Object.keys(Rows[nodeOf(node).kind]).filter(isIn)
    }
    lifecycle.own(project.subscribeToUpdates(() => changed = true))
    return {
        get, set, isOn, change, load, apply, index, patch, author, isDirty, initial,
        // how many patches were loaded
        loads: (): int => loads,
        flip: (name: string): void => change(name, isOn(name) ? 0 : 1),
        parameterOf: (name: string): Optional<PluginEditorContext.Parameter<number> | PluginEditorContext.Parameter<boolean>> =>
            isPlain(name) ? undefined : specOf(name).unit === "switch" ? parameters.boolean(name) : parameters.number(name),
        text: (name: string): string => {
            const sync = specOf(name).unit === "time" ? "env.sync" : "lfo.sync"
            return print(specOf(name), get(name), (specOf(name).unit === "time" || specOf(name).unit === "rate") && isOn(`${nodeOf(name).name}.${sync}`))
        },
        beginDrag: (): void => {
            context.mark()
            before.clear()
        },
        cancelDrag: (): void => {
            if (before.size > 0) {context.edit(() => [...before].forEach(([name, value]) => access(name).write(value)), false)}
            changed = true
        },
        macroTitle: (op: int): string => macroTitles[op - 1].getValue() === "" ? `Macro ${op}` : macroTitles[op - 1].getValue(),
        setMacroTitle: (op: int, text: string): void => {
            const title = text.trim() === `Macro ${op}` ? "" : text.trim()
            if (title !== macroTitles[op - 1].getValue()) {context.edit(() => macroTitles[op - 1].setValue(title))}
        },
        // every stored value and the names, for a file
        snapshot: () => ({
            values: Object.fromEntries(Names.map(name => [name, access(name).read(false)] as const).filter(([name, value]) => value !== initial(name))),
            macros: macroTitles.map(field => field.getValue())
        }),
        copy: (node: string, part: string): Clip => ({
            type: part === "node" ? nodeOf(node).kind : part,
            values: new Map(partOf(node, part).map(key => [key, access(`${node}.${key}`).read(false)]))
        }),
        paste: (node: string, {values}: Clip): void => context.edit(() => values.forEach((value, key) => {
            if (isDefined(Rows[nodeOf(node).kind][key])) {set(`${node}.${key}`, value)}
        })),
        reset: (node: string, part: string): void => context.edit(() =>
            partOf(node, part).forEach(key => set(`${node}.${key}`, initial(`${node}.${key}`)))),
        // whether something changed since the last call
        takeChange: (): boolean => {
            const result = changed
            changed = false
            return result
        }
    }
}
