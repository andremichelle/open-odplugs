import {int, isDefined, Optional} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {KindName} from "./kinds"
import {MaxModules, Modules, ModuleSpec, SlotSpec, Values} from "./spec"

type Box = PluginEditorContext.Box
export type Module = {
    readonly uuid: string, readonly box: Box, readonly spec: ModuleSpec, readonly title: string, readonly x: int, readonly y: int
    /** by field name, a switch is 0 or 1 */
    readonly values: Readonly<Record<string, number>>
}
export type Slot = { readonly module: string, readonly name: string, readonly isInput: boolean }
export type Cable = { readonly uuid: string, readonly box: Box, readonly source: Slot, readonly target: Slot }
export type Link = { readonly box: Box, readonly module: string, readonly field: string, readonly macro: int, readonly amount: number }
export type Copied = {
    readonly modules: ReadonlyArray<{ readonly kind: string, readonly x: int, readonly y: int, readonly values: Readonly<Record<string, number>> }>
    readonly cables: ReadonlyArray<{ readonly from: int, readonly output: string, readonly to: int, readonly input: string }>
    readonly links: ReadonlyArray<{ readonly module: int, readonly field: string, readonly macro: int, readonly amount: number }>
}
export type Patch = {
    readonly modules: ReadonlyArray<Module>, readonly cables: ReadonlyArray<Cable>, readonly links: ReadonlyArray<Link>
    readonly voices: int, readonly names: ReadonlyArray<string>, readonly text: string
}
export const MacroCount = 8

const Id = "opendaw.synthkit"
const kindOf = (name: string): Optional<ModuleSpec> => Modules.find(({kind}) => name.split(":")[1] === `${kind.name}Box`)

export namespace Slots {
    export const keyOf = ({module, name, isInput}: Slot): string => `${module}/${isInput ? "in" : "out"}/${name}`
    export const specOf = ({spec}: Module, {name, isInput}: Slot): Optional<SlotSpec> => (isInput ? spec.inputs : spec.outputs).find(slot => slot.name === name)
}

/** the device's boxes as plain values, and every change the editor makes to them */
export type Model = ReturnType<typeof Model>
export const Model = (context: PluginEditorContext) => {
    const {boxes, fields} = context
    const [modulesField, cablesField, linksField, patchField] = ["modules", "connections", "links", "patches"].map(name => context.box.field(name).unwrap(name))
    const patchPointer = fields.pointer("patch")
    const patchBox = (): Optional<Box> => boxes.collect(patchField).find(box => boxes.uuidOf(box) === boxes.targetOf(patchPointer))
    // a device without one (made before its boxes arrived) gets it with the first edit
    const ownPatch = (): Box => patchBox() ?? boxes.append(`${Id}:PatchBox`, patchField, created =>
        boxes.refer(patchPointer, created.field("owner").unwrap("owner")))
    const readModule = (box: Box): Optional<Omit<Module, "title">> => {
        const spec = kindOf(box.name)
        if (!isDefined(spec)) {return undefined}
        return {
            uuid: boxes.uuidOf(box), box, spec, x: fields.number("x", box).getValue(), y: fields.number("y", box).getValue(),
            values: Object.fromEntries(spec.kind.fields.map(({name, type}) =>
                [name, type === "switch" ? Number(fields.boolean(name, box).getValue()) : fields.number(name, box).getValue()]))
        }
    }
    const targetOf = (name: string, box: Box): Optional<{ module: string, name: string }> => {
        const pointer = fields.pointer(name, box)
        const [module, field] = [boxes.targetOf(pointer), boxes.targetField(pointer)]
        return isDefined(module) && isDefined(field) ? {module, name: field.fieldName} : undefined
    }
    const readModules = (): ReadonlyArray<Module> => {
        const found = boxes.collect(modulesField).flatMap(box => readModule(box) ?? [])
        const counts = new Map<ModuleSpec, int>()
        return found.map(module => {
            const {spec} = module
            const number = (counts.get(spec) ?? 0) + 1
            counts.set(spec, number)
            return {...module, title: found.filter(other => other.spec === spec).length > 1 ? `${spec.title} ${number}` : spec.title}
        })
    }
    const read = (): Patch => {
        const patch = patchBox()
        const cables = boxes.collect(cablesField).flatMap((box): ReadonlyArray<Cable> => {
            const [source, target] = [targetOf("source", box), targetOf("target", box)]
            return isDefined(source) && isDefined(target)
                ? [{uuid: boxes.uuidOf(box), box, source: {...source, isInput: false}, target: {...target, isInput: true}}] : []
        })
        const links = boxes.collect(linksField).flatMap((box): ReadonlyArray<Link> => {
            const target = targetOf("target", box)
            return isDefined(target) ? [{
                box, module: target.module, field: target.name,
                macro: fields.number("macro", box).getValue(), amount: fields.number("amount", box).getValue()
            }] : []
        })
        return {
            modules: readModules(), cables, links,
            voices: isDefined(patch) ? fields.number("voices", patch).getValue() : 8,
            names: Array.from({length: MacroCount}, (_, index) => isDefined(patch) ? fields.string(`macroName${index + 1}`, patch).getValue() : ""),
            text: isDefined(patch) ? fields.string("text", patch).getValue() : ""
        }
    }
    const state = {patch: read()}
    const moduleOf = (uuid: string): Optional<Module> => state.patch.modules.find(module => module.uuid === uuid)
    // the change and what is shown of it, `mark` false while a drag goes on
    const edit = (change: () => void, mark: boolean = true): void => {
        context.edit(change, mark)
        state.patch = read()
    }
    const join = (box: Box): void => boxes.refer(fields.pointer("patch", box), ownPatch().field("members").unwrap("members"))
    const write = (box: Box, spec: ModuleSpec, name: string, value: number): void => {
        if (Values.fieldOf(spec, name).type === "switch") {fields.boolean(name, box).setValue(value > 0.5)} else {fields.number(name, box).setValue(value)}
    }
    const append = (spec: ModuleSpec, x: int, y: int, values: Readonly<Record<string, number>> = {}): Box =>
        boxes.append(`${Id}:${spec.kind.name}Box`, modulesField, box => {
            join(box)
            fields.number("x", box).setValue(x)
            fields.number("y", box).setValue(y)
            spec.kind.fields.forEach(({name}) => {if (isDefined(values[name])) {write(box, spec, name, values[name])}})
        })
    const plug = (source: Box, output: string, target: Box, input: string): void => {
        boxes.append(`${Id}:ConnectionBox`, cablesField, box => {
            join(box)
            boxes.refer(fields.pointer("source", box), source.field(output).unwrap(output))
            boxes.refer(fields.pointer("target", box), target.field(input).unwrap(input))
        })
    }
    const attach = (target: Box, field: string, macro: int, amount: number): void => {
        boxes.append(`${Id}:LinkBox`, linksField, box => {
            join(box)
            boxes.refer(fields.pointer("target", box), target.field(field).unwrap(field))
            fields.number("macro", box).setValue(macro)
            fields.number("amount", box).setValue(amount)
        })
    }
    const isFixed = ({spec: {kind}}: Module): boolean => kind.name === "Keys" || kind.name === "Out"
    const room = (): int => MaxModules - state.patch.modules.length
    const linkOf = ({uuid}: Module, field: string, macro: int): Optional<Link> =>
        state.patch.links.find(link => link.module === uuid && link.field === field && link.macro === macro)
    return {
        get patch() {return state.patch},
        refresh: (): void => {state.patch = read()},
        moduleOf, isFixed, linkOf, room,
        linksOf: ({uuid}: Module, field: string): ReadonlyArray<Link> => state.patch.links.filter(link => link.module === uuid && link.field === field),
        cablesAt: ({module, name, isInput}: Slot): ReadonlyArray<Cable> => state.patch.cables.filter(({source, target}) => {
            const slot = isInput ? target : source
            return slot.module === module && slot.name === name
        }),
        macroName: (index: int): string => state.patch.names[index] === "" ? `Macro ${index + 1}` : state.patch.names[index],
        /** a new module, wired to `from` when it is given */
        add: (spec: ModuleSpec, x: int, y: int, from?: Slot): Optional<string> => {
            if (room() <= 0) {return undefined}
            const made: { uuid?: string } = {}
            edit(() => {
                const box = append(spec, x, y)
                made.uuid = boxes.uuidOf(box)
                const source = isDefined(from) ? moduleOf(from.module) : undefined
                const input = spec.inputs.at(0)
                if (isDefined(from) && isDefined(source) && isDefined(input)) {plug(source.box, from.name, box, input.name)}
            })
            return made.uuid
        },
        remove: (modules: ReadonlyArray<Module>): void => {
            const removable = modules.filter(module => !isFixed(module))
            if (removable.length > 0) {edit(() => removable.forEach(({box}) => boxes.remove(box)))}
        },
        move: (places: ReadonlyArray<{ readonly module: Module, readonly x: int, readonly y: int }>, mark: boolean): void => edit(() => places.forEach(({module: {box}, x, y}) => {
            fields.number("x", box).setValue(x)
            fields.number("y", box).setValue(y)
        }), mark),
        set: ({box, spec}: Module, field: string, value: number, mark: boolean): void => edit(() => write(box, spec, field, value), mark),
        /** a cable that is there already is not doubled */
        connect: (pairs: ReadonlyArray<readonly [Slot, Slot]>, mark: boolean): void => edit(() => pairs.forEach(([source, target]) => {
            const isSame = (slot: Slot, other: Slot): boolean => Slots.keyOf(slot) === Slots.keyOf(other)
            if (state.patch.cables.some(cable => isSame(cable.source, source) && isSame(cable.target, target))) {return}
            const [from, to] = [moduleOf(source.module), moduleOf(target.module)]
            if (isDefined(from) && isDefined(to)) {plug(from.box, source.name, to.box, target.name)}
        }), mark),
        disconnect: (cables: ReadonlyArray<Cable>, mark: boolean): void => edit(() => cables.forEach(({box}) => boxes.remove(box)), mark),
        /** how far a macro moves a knob, 0 takes the knob off the macro unless a drag goes on */
        setAmount: (module: Module, field: string, macro: int, amount: number, mark: boolean): void => {
            const link = linkOf(module, field, macro)
            const limited = Math.min(1, Math.max(-1, amount))
            const isNone = Math.abs(limited) < 0.0005
            if (!isDefined(link)) {
                if (!isNone) {edit(() => attach(module.box, field, macro, limited), mark)}
            } else if (isNone && mark) {edit(() => boxes.remove(link.box))} else {edit(() => fields.number("amount", link.box).setValue(limited), mark)}
        },
        setVoices: (voices: int, mark: boolean): void => edit(() => fields.number("voices", ownPatch()).setValue(voices), mark),
        setMacroName: (index: int, name: string): void => edit(() => fields.string(`macroName${index + 1}`, ownPatch()).setValue(name)),
        copy: (modules: ReadonlyArray<Module>): Copied => {
            const chosen = modules.filter(module => !isFixed(module))
            const indexOf = (uuid: string): int => chosen.findIndex(module => module.uuid === uuid)
            return {
                modules: chosen.map(({spec, x, y, values}) => ({kind: spec.kind.name, x, y, values})),
                cables: state.patch.cables.map(({source, target}) =>
                    ({from: indexOf(source.module), output: source.name, to: indexOf(target.module), input: target.name}))
                    .filter(({from, to}) => from >= 0 && to >= 0),
                links: state.patch.links.map(({module, field, macro, amount}) => ({module: indexOf(module), field, macro, amount}))
                    .filter(({module}) => module >= 0)
            }
        },
        paste: ({modules, cables, links}: Copied, dx: int, dy: int): ReadonlyArray<string> => {
            const made: Array<string> = []
            const known = modules.slice(0, room()).map(entry => ({entry, spec: Modules.find(({kind}) => kind.name === entry.kind)}))
            edit(() => {
                const created = known.map(({entry: {x, y, values}, spec}) => {
                    if (!isDefined(spec) || spec.group === "") {return undefined}
                    const box = append(spec, Math.round(x) + dx, Math.round(y) + dy, values)
                    made.push(boxes.uuidOf(box))
                    return {box, spec}
                })
                cables.forEach(({from, output, to, input}) => {
                    const [source, target] = [created[from], created[to]]
                    if (isDefined(source) && isDefined(target) && source.spec.outputs.some(({name}) => name === output)
                        && target.spec.inputs.some(({name}) => name === input)) {plug(source.box, output, target.box, input)}
                })
                links.forEach(({module, field, macro, amount}) => {
                    const target = created[module]
                    if (isDefined(target) && Macros.takes(target.spec, field) && macro >= 0 && macro < MacroCount) {attach(target.box, field, Math.round(macro), Math.min(1, Math.max(-1, amount)))}
                })
            })
            return made
        }
    }
}

export namespace Macros {
    /** choices take no macro */
    export const takes = (spec: ModuleSpec, name: string): boolean =>
        spec.kind.fields.some(field => field.name === name && field.type !== "choice" && field.type !== "switch")
}

export namespace Copies {
    const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value)
    const isList = (value: unknown, valid: (entry: Record<string, unknown>) => boolean): boolean =>
        Array.isArray(value) && value.every(entry => typeof entry === "object" && entry !== null && valid(entry))
    export const isCopied = (value: unknown): value is Copied => {
        if (typeof value !== "object" || value === null) {return false}
        const {modules, cables, links}: Record<string, unknown> = Object(value)
        return isList(modules, ({kind, x, y, values}) => typeof kind === "string" && isNumber(x) && isNumber(y)
                && typeof values === "object" && values !== null && Object.values(values).every(isNumber))
            && isList(cables, ({from, output, to, input}) => isNumber(from) && isNumber(to) && typeof output === "string" && typeof input === "string")
            && isList(links, ({module, field, macro, amount}) => isNumber(module) && typeof field === "string" && isNumber(macro) && isNumber(amount))
    }
}

export type {KindName}
