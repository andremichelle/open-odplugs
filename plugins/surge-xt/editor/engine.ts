import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Exec, int, isDefined, Optional, Procedure, Provider, Subscription, Terminable} from "@opendaw/lib-std"

// The engine of the device a second time, in a worker of the editor. It holds the same values and knows what the original prints, offers and
// draws for them. This side sends what changed and keeps what it is told about each parameter
export const Flag = {Deform: 32, Bipolar: 64, Off: 128, Number: 256, Used: 512, Modulated: 1024, Pitch: 4096} as const

export type Info = {
    readonly name: string, readonly text: string, readonly flags: int
    readonly initial: number // the value it starts with, 0 to 1
    readonly range: number // of a number in the engine's unit, of a choice the count less 1
    readonly type: int, readonly fullName: string, readonly row: int
}
type Told = readonly [name: string, text: string, flags: int, initial: number, range: number, type: int, fullName: string, row: int]
export type Table = readonly [name: string, size: int, count: int]
export type Option = readonly [section: string, label: string, field: int, value: int, on: boolean]
export type MenuValue = readonly [value: int, label: string, group: string, unit: number]

enum Kind {Number, Integer, Switch, Unit, Options, Text, Play, Sample, Input}
const MaxResult = 1 << 21
const Silent: Subscription = {terminate: () => {}}

const isSwitch = (path: string, kind: Kind): boolean =>
    kind === Kind.Switch || path.startsWith("macro") && path.endsWith(".bipolar")

export type Engine = ReturnType<typeof Engine>

export const Engine = (context: PluginEditorContext) => {
    const {lifecycle, fields, project} = context
    const worker = context.wasmWorker("surge_worker.wasm")
    const encoder = new TextEncoder()
    const decoder = new TextDecoder()

    const paths: Array<string> = []
    const indices = new Map<string, int>()
    const storage = new Map<string, int>() // the names of the parameters in the texts of the modulation
    const kinds = new Map<string, Kind>()
    const readers: Array<Optional<Provider<string>>> = []
    const controlled = new Map<string, Provider<string>>()
    const infos: Array<Optional<Info>> = []
    const observers = new Map<string, Set<Exec>>()
    const listeners = new Set<Procedure<ReadonlySet<string>>>()
    const ready: Array<Exec> = []
    const state = {told: new Array<string>(), tables: new Array<Table>(), open: false, busy: false, again: false, failures: 0, ended: false}

    const raw = (question: string): Promise<ArrayBuffer> => worker.call("ask", encoder.encode(question).buffer as ArrayBuffer, {maxResultBytes: MaxResult})
    const text = async (question: string): Promise<string> => decoder.decode(await raw(question))
    const json = async <T>(question: string): Promise<T> => JSON.parse(await text(question))
    const curve = async (question: string): Promise<Float32Array> => new Float32Array(await raw(question))

    const readerOf = (path: string, kind: Kind): Optional<Provider<string>> => {
        if (kind === Kind.Sample || kind === Kind.Input) {return undefined}
        if (kind === Kind.Text) {
            const field = fields.string(path)
            return () => field.getValue()
        }
        if (isSwitch(path, kind)) {
            const field = fields.boolean(path)
            return () => field.getValue() ? "1" : "0"
        }
        const field = fields.number(path)
        return () => String(field.getValue())
    }
    const open = async (): Promise<void> => {
        const {fields, tables} = await json<{ fields: ReadonlyArray<readonly [string, Kind, string?]>, tables: ReadonlyArray<Table> }>(`open ${project.sampleRate}`)
        state.told.length = 0
        state.tables.splice(0, Infinity, ...tables)
        if (paths.length === 0) {
            fields.forEach(([path, kind, name], index) => {
                paths.push(path)
                indices.set(path, index)
                if (isDefined(name) && kind !== Kind.Options) {storage.set(name, index)}
                kinds.set(path, kind)
                readers.push(readerOf(path, kind))
            })
        }
        state.open = true
    }
    // What the device holds and the worker was not told yet goes there, then the controls hear what is new
    const sync = async (): Promise<void> => {
        if (state.busy) {
            state.again = true
            return
        }
        state.busy = true
        try {
            do {
                state.again = false
                if (!state.open) {await open()}
                const changed = new Set<string>()
                let message = "sync "
                readers.forEach((reader, index) => {
                    if (!isDefined(reader)) {return}
                    const value = (controlled.get(paths[index]) ?? reader)()
                    if (state.told[index] === value) {return}
                    state.told[index] = value
                    changed.add(paths[index])
                    message += `${index} ${value}\0`
                })
                if (changed.size === 0) {continue}
                const answer = await json<Record<string, Told>>(message)
                for (const [key, [name, text, flags, initial, range, type, fullName, row]] of Object.entries(answer)) {
                    const path = paths[Number(key)]
                    infos[Number(key)] = {name, text, flags, initial, range, type, fullName, row}
                    changed.add(path)
                }
                if (state.ended) {return}
                changed.forEach(path => observers.get(path)?.forEach(observer => observer()))
                listeners.forEach(listener => listener(changed))
                ready.splice(0).forEach(run => run())
                state.failures = 0
            } while (state.again)
        } catch (reason) {
            if (state.ended) {return}
            console.warn("Surge XT: the editor's engine starts again", reason)
            state.open = false
            if (++state.failures < 3) {setTimeout(sync, 100)}
        } finally {
            state.busy = false
        }
    }
    lifecycle.ownAll(project.subscribeToUpdates(() => {sync()}), worker, {terminate: () => {state.ended = true}})
    sync()

    const index = (path: string): int => indices.get(path) ?? -1
    const info = (path: string): Optional<Info> => infos[index(path)]
    const observe = (path: string, observer: Exec): Subscription => {
        const set = observers.get(path) ?? new Set<Exec>()
        observers.set(path, set)
        set.add(observer)
        return {terminate: () => {set.delete(observer)}}
    }
    return {
        text, json, curve, index, info, observe, sync, quiet: false,
        // whether a parameter is 0 to 1 over whatever the oscillator or the effect makes of it
        isUnit: (path: string): boolean => kinds.get(path) === Kind.Unit,
        isText: (path: string): boolean => kinds.get(path) === Kind.Text,
        isSwitch: (path: string): boolean => isSwitch(path, kinds.get(path) ?? Kind.Number),
        isNumber: (path: string): boolean => [Kind.Number, Kind.Integer, Kind.Unit, Kind.Options].includes(kinds.get(path) ?? Kind.Text),
        below: (path: string): ReadonlyArray<string> => paths.filter(it => it.startsWith(`${path}.`)),
        pathAt: (index: int): string => paths[index],
        pathOf: (name: string): Optional<string> => {
            const index = storage.get(name)
            return isDefined(index) ? paths[index] : undefined
        },
        nameOf: (path: string): string => {
            for (const [name, index] of storage) {if (paths[index] === path) {return name}}
            return ""
        },
        tables: (): ReadonlyArray<Table> => state.tables,
        // calls back after every exchange with the paths that changed
        subscribe: (listener: Procedure<ReadonlySet<string>>): Terminable => {
            listeners.add(listener)
            return {terminate: () => {listeners.delete(listener)}}
        },
        whenReady: (run: Exec): void => {if (infos.length > 0) {run()} else {ready.push(run)}},
        // the value with automation in it is what the worker is told while a control shows the parameter
        follow: (path: string, parameter: PluginEditorContext.Parameter<number> | PluginEditorContext.Parameter<boolean>): Subscription => {
            const read = (): string => {
                const value = parameter.getControlledValue()
                return typeof value === "boolean" ? value ? "1" : "0" : String(value)
            }
            if (controlled.has(path)) {return Silent}
            controlled.set(path, read)
            const subscription = parameter.subscribe(() => {sync()})
            return {
                terminate: () => {
                    controlled.delete(path)
                    subscription.terminate()
                }
            }
        }
    }
}

// The device's panel has no engine of its own, its few controls speak with the values of the device
export const Quiet = (context: PluginEditorContext, names: Readonly<Record<string, string>>): Engine => {
    const {parameters} = context
    const none: Terminable = {terminate: () => {}}
    const info = (path: string): Info => {
        const parameter = parameters.number(path)
        const {value, unit} = parameter.stringMapping.x(parameter.getControlledValue())
        const name = names[path.replace(/^[ab]\./, "")] ?? path
        return {name, text: `${value} ${unit}`.trim(), flags: Flag.Used | Flag.Number, initial: Number.NaN, range: 1, type: 0, fullName: name, row: 0}
    }
    return {
        text: () => Promise.reject(new Error("quiet")), json: () => Promise.reject(new Error("quiet")), curve: () => Promise.reject(new Error("quiet")), sync: () => Promise.resolve(),
        index: () => -1, info, observe: () => none, pathAt: () => "", pathOf: () => undefined, nameOf: () => "", tables: () => [], subscribe: () => none, whenReady: () => {},
        isUnit: () => false, isText: () => false, isSwitch: () => false, isNumber: () => true, below: () => [], follow: () => none, quiet: true
    }
}
