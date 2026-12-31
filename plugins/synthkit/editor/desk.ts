import {EmptyExec, Exec, int, isDefined, Optional, Provider} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Macros, Model, Module} from "./model"
import {Lengths, ModuleSpec, QuarterNote, Signal, Values} from "./spec"

type Entries = Provider<ReadonlyArray<PluginEditorContext.MenuEntry>>
export type Gesture = { readonly move: (pixels: number) => void, readonly end: Exec }

/** what the parts of the window share */
export type Desk = ReturnType<typeof Desk>
export const Desk = (context: PluginEditorContext, root: HTMLElement) => {
    const {ui, theme} = context
    const model = Model(context)
    const state: { picked: Optional<int>, zoom: number } = {picked: undefined, zoom: 1}
    const listeners: Array<Exec> = []
    const menus = new WeakMap<Element, Entries>()
    const changed = (): void => listeners.forEach(listener => listener())
    const colorOf = (signal: Signal, opacity?: number): string =>
        theme.color(signal === "sound" ? "blue" : signal === "control" ? "orange" : signal === "pitch" ? "green" : "purple", opacity)
    const nameOf = (spec: ModuleSpec, field: string): string =>
        spec.knobs.flat().find(knob => knob.field === field)?.label ?? (field.startsWith("level") ? `Level ${field.at(-1)}` : spec.title)
    const pick = (macro: Optional<int>): void => {
        state.picked = macro
        changed()
    }

    /** a drag of the mouse up (or to the right), with Shift ten times finer */
    const draggable = (element: Element, isHorizontal: boolean, begin: Provider<Optional<Gesture>>): void => {
        element.addEventListener("pointerdown", event => {
            if (!(event instanceof PointerEvent) || event.button !== 0 || event.ctrlKey) {return}
            const gesture = begin()
            event.stopPropagation()
            if (!isDefined(gesture)) {return}
            element.setPointerCapture(event.pointerId)
            const drag = {last: isHorizontal ? event.clientX : -event.clientY, pixels: 0, isMoving: false}
            const move = (event: Event): void => {
                if (!(event instanceof PointerEvent)) {return}
                const now = isHorizontal ? event.clientX : -event.clientY
                drag.pixels += (now - drag.last) * (event.shiftKey ? 0.1 : 1)
                drag.last = now
                // a click or the first half of a double click changes nothing
                if (!drag.isMoving && Math.abs(drag.pixels) < 2) {return}
                drag.isMoving = true
                gesture.move(drag.pixels)
            }
            const end = (): void => {
                element.removeEventListener("pointermove", move)
                element.removeEventListener("pointerup", end)
                element.removeEventListener("pointercancel", end)
                if (drag.isMoving) {gesture.end()}
            }
            element.addEventListener("pointermove", move)
            element.addEventListener("pointerup", end)
            element.addEventListener("pointercancel", end)
        })
    }
    const enter = (anchor: HTMLElement, value: string, apply: (text: string) => void): void => {
        ui.floatingInput(anchor, value).then(text => {
            apply(text)
            changed()
        }, EmptyExec).finally(() => root.focus({preventScroll: true}))
    }

    /** a synced rate steps through the note lengths, every other field is itself */
    const shownField = ({values}: Module, field: string): string => field === "rate" && values.sync > 0 ? "sync" : field

    /** drag, double click and right click of one of a module's values, `pixels` the way from one end to the other */
    const control = (element: HTMLElement, uuid: string, name: string, options: { readonly pixels: number, readonly isHorizontal?: boolean, readonly step?: number }): void => {
        const begin = (): Optional<Gesture> => {
            const module = model.moduleOf(uuid)
            if (!isDefined(module)) {return undefined}
            const {picked} = state
            const field = shownField(module, name)
            if (isDefined(picked)) {
                if (!Macros.takes(module.spec, field)) {return undefined}
                const start = model.linkOf(module, field, picked)?.amount ?? 0
                const last = {amount: start}
                return {
                    move: pixels => {
                        last.amount = Math.min(1, Math.max(-1, start + pixels / options.pixels))
                        model.setAmount(module, field, picked, last.amount, false)
                        changed()
                    },
                    end: () => {
                        model.setAmount(module, field, picked, last.amount, false)
                        const link = model.linkOf(module, field, picked)
                        if (isDefined(link) && Math.abs(link.amount) < 0.0005) {model.setAmount(module, field, picked, 0, true)}
                        context.mark()
                        changed()
                    }
                }
            }
            const spec = Values.fieldOf(module.spec, field)
            const start = module.values[field]
            const valueAt = (pixels: number): number => {
                if (field === "sync") {return Math.min(Lengths.length - 1, Math.max(1, Math.round(start + pixels / 12)))}
                if (isDefined(options.step)) {return Math.min(spec.max, Math.max(spec.min, Math.round((start + pixels * options.step) * 100) / 100))}
                return Values.valueOf(spec, Values.unitOf(spec, start) + pixels / options.pixels)
            }
            return {
                move: pixels => {
                    model.set(module, field, valueAt(pixels), false)
                    changed()
                },
                end: () => context.mark()
            }
        }
        draggable(element, options.isHorizontal === true, begin)
        const type = (): void => {
            const module = model.moduleOf(uuid)
            if (!isDefined(module)) {return}
            const {picked} = state
            const field = shownField(module, name)
            const spec = Values.fieldOf(module.spec, field)
            if (isDefined(picked)) {
                if (!Macros.takes(module.spec, field)) {return}
                const amount = model.linkOf(module, field, picked)?.amount ?? 0
                return enter(element, `${Math.round(amount * 1000) / 10}%`, text => {
                    const typed = Number.parseFloat(text.replace(",", "."))
                    if (Number.isFinite(typed)) {model.setAmount(module, field, picked, typed / 100, true)}
                })
            }
            enter(element, printed(module, name), text => {
                const names = choicesOf(module.spec, field)
                const chosen = names.findIndex(name => name.toLowerCase() === text.trim().toLowerCase())
                if (field === "sync" || field === "rate") {
                    const length = Lengths.indexOf(text.trim().toUpperCase())
                    if (length > 0) {return model.set(module, "sync", length, true)}
                    const rate = Values.fieldOf(module.spec, "rate")
                    const typed = Values.parse(rate, text)
                    if (Number.isFinite(typed)) {
                        model.set(module, "sync", 0, false)
                        model.set(module, "rate", typed, true)
                    }
                    return
                }
                if (names.length > 0) {return chosen < 0 ? undefined : model.set(module, field, chosen, true)}
                const typed = Values.parse(spec, text)
                if (Number.isFinite(typed)) {model.set(module, field, typed, true)}
            })
        }
        element.addEventListener("dblclick", event => {
            event.stopPropagation()
            type()
        })
        menus.set(element, () => {
            const module = model.moduleOf(uuid)
            if (!isDefined(module)) {return []}
            const field = shownField(module, name)
            const spec = Values.fieldOf(module.spec, field)
            const choices = field === "sync" ? Lengths.slice(1).map((label, index) => ({label, value: index + 1}))
                : choicesOf(module.spec, field).map((label, value) => ({label, value}))
            const isTaken = isDefined(state.picked) && !Macros.takes(module.spec, field)
            return [
                ...choices.map(({label, value}) => ({label, checked: module.values[field] === value, action: () => {
                    model.set(module, field, value, true)
                    changed()
                }})),
                {label: "Enter Value...", selectable: !isTaken, separatorBefore: choices.length > 0, action: type},
                {label: "Reset", action: () => {
                    model.set(module, field, field === "sync" ? QuarterNote : spec.value, true)
                    changed()
                }},
                ...model.linksOf(module, field).map(({macro}, index) => ({
                    label: `Remove from ${model.macroName(macro)}`, separatorBefore: index === 0, action: () => {
                        model.setAmount(module, field, macro, 0, true)
                        changed()
                    }
                }))
            ]
        })
    }
    const choicesOf = (spec: ModuleSpec, field: string): ReadonlyArray<string> => spec.knobs.flat().find(knob => knob.field === field)?.names ?? []
    const printed = (module: Module, name: string): string => {
        const field = shownField(module, name)
        const value = module.values[field]
        return field === "sync" ? Lengths[value] : choicesOf(module.spec, field)[value] ?? Values.print(Values.fieldOf(module.spec, field), value)
    }
    context.lifecycle.own(ui.contextMenu(root, ({clientX, clientY}) => {
        let element: Element | null = root.ownerDocument.elementFromPoint(clientX, clientY)
        while (element !== null) {
            const entries = menus.get(element)
            if (isDefined(entries)) {return entries()}
            element = element.parentElement
        }
        return []
    }))
    return {
        context, model, state, menus, colorOf, nameOf, pick, changed, draggable, enter, control, printed, shownField,
        onChange: (listener: Exec): void => {listeners.push(listener)}
    }
}
