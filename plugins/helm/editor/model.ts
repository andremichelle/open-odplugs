import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {clamp, DefaultObservableValue, Exec, int, isDefined, Nullable, Optional} from "@opendaw/lib-std"
import {Control, Controls} from "./table"
import {Patch} from "./patches"

// in the order of the DSP (src/routes.rs)
export const Sources = [
    {name: "amp_envelope", label: "Amp Env", hue: 189}, {name: "fil_envelope", label: "Filter Env", hue: 30},
    {name: "mod_envelope", label: "Mod Env", hue: 280}, {name: "mono_lfo_1", label: "LFO 1", hue: 140},
    {name: "mono_lfo_2", label: "LFO 2", hue: 90}, {name: "poly_lfo", label: "Poly LFO", hue: 330},
    {name: "step_sequencer", label: "Step Seq", hue: 50}, {name: "velocity", label: "Velocity", hue: 0},
    {name: "note", label: "Note", hue: 210}, {name: "aftertouch", label: "Aftertouch", hue: 260},
    {name: "mod_wheel", label: "Mod Wheel", hue: 170}, {name: "pitch_wheel", label: "Pitch Wheel", hue: 110},
    {name: "random", label: "Random", hue: 240}
] as const
export const sourceOf = (name: string): int => Sources.findIndex(source => source.name === name)
export const colorOf = (source: int): string => `hsl(${Sources[source].hue}, 80%, 65%)`
// openDAW sends no pressure and no wheels
export const isSent = (source: int): boolean => source < 9 || source > 11

const MaxRoutes = 32
export type Route = {readonly source: int, readonly target: int, readonly amount: number}
export type Text = readonly [value: string, unit: string]

const camel = (name: string): string => name.replace(/_([a-z0-9])/g, (_, letter: string) => letter.toUpperCase())
const isTime = (name: string): boolean => /_(attack|decay|release)$/.test(name)
const LowestKey = 8.1757989156

// The page shows the values of the original, the odPlug's parameters have plain units (ms, Hz, dB): src/lib.rs, parameter_changed
const toOriginal = ({name, min, steps}: Control, value: number): number => {
    if (steps > 0) {return min === 0 || !isIndexed(name) ? value : value + min}
    if (isTime(name)) {return value < 0.1001 ? 0.0 : Math.sqrt(value / 1000.0)}
    if (name.endsWith("frequency")) {return Math.log2(value)}
    if (name.endsWith("volume")) {return 10.0 ** (value / 40.0)}
    if (name === "cutoff") {return 12.0 * Math.log2(value / LowestKey)}
    if (name === "portamento") {return Math.log2(value / 12.0)}
    if (name === "cross_modulation") {return value / 2.0}
    if (name.endsWith("_tune")) {return value / 100.0}
    return name === "step_smoothing" ? value / 1000.0 : value
}
// the lowest volume of the parameters is silence
const decibel = (value: number, max: number): number => {
    const level = value <= 0.0 ? Number.NEGATIVE_INFINITY : 40.0 * Math.log10(value)
    return level <= -72.0 ? Number.NEGATIVE_INFINITY : Math.min(max, level)
}
const toPlain = ({name, min, steps}: Control, value: number): number => {
    if (steps > 0) {return min === 0 || !isIndexed(name) ? value : value - min}
    if (isTime(name)) {return Math.max(0.1, value * value * 1000.0)}
    if (name.endsWith("frequency")) {return 2.0 ** value}
    if (name.endsWith("volume")) {return decibel(value, name === "volume" ? 6.0 : 0.0)}
    if (name === "cutoff") {return LowestKey * 2.0 ** (value / 12.0)}
    if (name === "portamento") {return 12.0 * 2.0 ** value}
    if (name === "cross_modulation") {return value * 2.0}
    if (name.endsWith("_tune")) {return value * 100.0}
    return name === "step_smoothing" ? value * 1000.0 : value
}
// what is chosen by its place in a list starts at 0
const isIndexed = (name: string): boolean => isDefined(Controls.find(control => control.name === name)?.choices)

// digits by size: 1234, 123, 12.3, 1.23, 0.123
export const number = (value: number): string => {
    if (!Number.isFinite(value)) {return value < 0.0 ? "-\u221e" : "\u221e"}
    const size = Math.abs(value)
    return Number(value.toFixed(size >= 100.0 ? 0 : size >= 10.0 ? 1 : size >= 1.0 ? 2 : 3)).toString()
}
const [Quadratic, SquareRoot, Exponential] = [1, 2, 3]
const shown = ({skew, offset, invert, multiply}: Control, value: number): number => {
    const curved = skew === Quadratic ? value * value : skew === Exponential ? 2.0 ** value : skew === SquareRoot ? Math.sqrt(value) : value
    return (invert ? 1.0 / (curved + offset) : curved + offset) * multiply
}
export const print = (control: Control, value: number): Text => {
    const {name, min, steps, choices, units} = control
    if (isDefined(choices)) {return [choices[clamp(Math.round(value - min), 0, choices.length - 1)], ""]}
    if (name === "cutoff") {
        const hz = 440.0 * 2.0 ** ((value - 69.0) / 12.0)
        return hz >= 1000.0 ? [number(hz / 1000.0), "kHz"] : [number(hz), "Hz"]
    }
    const display = shown(control, value)
    switch (units) {
        case "secs": return display < 1.0 ? [number(display * 1000.0), "ms"] : [number(display), "s"]
        case "semitones": return [number(display), "st"]
        case "cents": return [number(display), "ct"]
        case "octaves": return [String(Math.round(display)), "oct"]
        case "voices": case "v": return [String(Math.round(display)), ""]
        case "s/oct": case "dB": case "%": return [number(display), units]
        default: return [steps > 0 ? String(Math.round(display)) : number(display), ""]
    }
}
// a typed number, in the unit that is shown unless it names another
const parse = (control: Control, text: string, unit: string): Optional<number> => {
    const typed = Number.parseFloat(text.replace(",", "."))
    if (!Number.isFinite(typed)) {return undefined}
    const lower = text.toLowerCase()
    if (control.name === "cutoff") {
        const kilo = lower.includes("k") || (unit === "kHz" && !lower.includes("hz"))
        return typed <= 0.0 ? undefined : 69.0 + 12.0 * Math.log2(typed * (kilo ? 1000.0 : 1.0) / 440.0)
    }
    const milli = control.units === "secs" && (lower.includes("ms") || (unit === "ms" && !lower.includes("s")))
    const display = (milli ? typed / 1000.0 : typed) / control.multiply
    const curved = (control.invert ? 1.0 / display : display) - control.offset
    const value = control.skew === Quadratic ? Math.sqrt(Math.max(0.0, curved)) : control.skew === Exponential ? Math.log2(curved)
        : control.skew === SquareRoot ? curved * curved : curved
    return Number.isNaN(value) ? undefined : value
}

export type Model = ReturnType<typeof Model>

// The values and the routes of the original's page on the parameters of the odPlug
export const Model = (context: PluginEditorContext) => {
    const {fields, lifecycle, parameters} = context
    const ids = new Map(Controls.map(({name}, id) => [name, id]))
    const idOf = (name: string): int => {
        const id = ids.get(name)
        if (id === undefined) {throw new Error(`No control ${name}`)}
        return id
    }
    const controlOf = (name: string): Control => Controls[idOf(name)]
    const isSwitch = (name: string): boolean => controlOf(name).steps === 2
    const parameterOf = (name: string): PluginEditorContext.Parameter<number> | PluginEditorContext.Parameter<boolean> =>
        isSwitch(name) ? parameters.boolean(camel(name)) : parameters.number(camel(name))
    const get = (name: string): number => isSwitch(name) ? Number(parameters.boolean(camel(name)).getControlledValue())
        : toOriginal(controlOf(name), parameters.number(camel(name)).getControlledValue())
    // what was there when a drag began, to go back to it: `revert` of the context would take back more than the drag
    const before = new Map<string, Exec>()
    const remember = (key: string, restore: Exec): void => {if (!before.has(key)) {before.set(key, restore)}}
    // inside of `edit`
    const set = (name: string, value: number): void => {
        if (isSwitch(name)) {
            const parameter = parameters.boolean(camel(name))
            const old = parameter.getValue()
            remember(name, () => parameter.setValue(old))
        } else {
            const parameter = parameters.number(camel(name))
            const old = parameter.getValue()
            remember(name, () => parameter.setValue(old))
        }
        const control = controlOf(name)
        const inside = clamp(control.steps > 0 ? Math.round(value) : value, control.min, control.max)
        if (isSwitch(name)) {parameters.boolean(camel(name)).setValue(inside > 0.5)}
        else {parameters.number(camel(name)).setValue(toPlain(control, inside))}
    }
    const subscribe = (names: ReadonlyArray<string>, observer: Exec): void => names.forEach(name =>
        lifecycle.own(isSwitch(name) ? parameters.boolean(camel(name)).subscribe(observer) : parameters.number(camel(name)).subscribe(observer)))

    // which source moves which control: "source target amount;..." is what the DSP reads, the amount in the original's units
    const text = fields.string("routes")
    const readRoutes = (): ReadonlyArray<Route> => text.getValue().split(";").map(part => part.trim().split(" ").map(Number))
        .filter(([source, target, amount]) => Number.isInteger(source) && Number.isInteger(target) && Number.isFinite(amount))
        .map(([source, target, amount]) => ({source, target, amount}))
    let routes = readRoutes()
    const writeRoutes = (next: ReadonlyArray<Route>): void => {
        const old = text.getValue()
        remember("", () => text.setValue(old))
        text.setValue(next.map(({source, target, amount}) => `${source} ${target} ${Number(amount.toFixed(6))}`).join(";"))
    }
    const amountOf = (source: int, name: string): number =>
        routes.find(route => route.source === source && route.target === idOf(name))?.amount ?? 0.0
    const setAmount = (source: int, name: string, amount: number): void => {
        const target = idOf(name)
        const known = routes.some(route => route.source === source && route.target === target)
        if (amount === 0.0) {return writeRoutes(routes.filter(route => route.source !== source || route.target !== target))}
        if (known) {return writeRoutes(routes.map(route => route.source === source && route.target === target ? {source, target, amount} : route))}
        if (routes.length >= MaxRoutes) {return context.ui.notify(`All ${MaxRoutes} routes are used`, "Warning")}
        writeRoutes([...routes, {source, target, amount}])
    }

    const [patch, author] = [fields.string("patch"), fields.string("author")]
    // the defaults, then what the patch has: one undo step
    const load = ({name, author: by, values, modulations}: Omit<Patch, "folder">): void => context.edit(() => {
        Controls.forEach(control => {if (control.name !== "beats_per_minute") {set(control.name, values[control.name] ?? control.default)}})
        writeRoutes(modulations.map(([source, target, amount]) => ({source: sourceOf(source), target: ids.get(target) ?? -1, amount}))
            .filter(({source, target}) => source >= 0 && target >= 0 && Controls[target].mod).slice(0, MaxRoutes))
        patch.setValue(name)
        author.setValue(by)
    })
    // the source whose depths the knobs show and set, null for their values
    const armed = new DefaultObservableValue<Nullable<int>>(null)
    const routed: Array<Exec> = []
    lifecycle.ownAll(
        text.subscribe(() => {
            routes = readRoutes()
            routed.forEach(update => update())
        }),
        armed.subscribe(() => routed.forEach(update => update())))
    return {
        beginDrag: (): void => {
            context.mark()
            before.clear()
        },
        cancelDrag: (): void => {if (before.size > 0) {context.edit(() => [...before.values()].forEach(restore => restore()), false)}},
        controlOf, parameterOf, get, set, subscribe, amountOf, setAmount, armed, patch, author, load,
        parse: (name: string, typed: string, unit: string): Optional<number> => parse(controlOf(name), typed, unit),
        routesTo: (name: string): ReadonlyArray<Route> => routes.filter(route => route.target === idOf(name)),
        countOf: (source: int): int => routes.filter(route => route.source === source).length,
        // calls `update` when the routes or the armed source change
        onRoutes: (update: Exec): void => {routed.push(update)}
    }
}
