import type {PluginEditorContext} from "@opendaw/studio-adapters"
import type {Patterns} from "./patterns"
import {randomize} from "./shared"
import {shortcuts as declared} from "../plugin.json"

const LampsKey = 1000 // the broadcast of the DSP

export type Lamps = { gate: boolean, accent: boolean, slide: boolean, step: number }

/** what the voice does now, `step` is -1 while no pattern plays */
export const watchLamps = ({lifecycle, project}: PluginEditorContext, changed: (lamps: Lamps) => void): void => {
    lifecycle.own(project.floats(LampsKey, ([gate, accent, slide, step]) =>
        changed({gate: gate > 0.5, accent: accent > 0.5, slide: slide > 0.5, step: Math.round(step)})))
}

export const randomizeKnobs = ({edit, parameters}: PluginEditorContext): void =>
    edit(() => randomize((field, value) => parameters.number(field).setUnitValue(value)))

type Key = { readonly code: string, readonly shift?: boolean }

const isPressed = ({code, shift}: Key, event: KeyboardEvent): boolean =>
    (code === "DeleteAction" ? event.code === "Delete" || event.code === "Backspace" : event.code === code)
    && event.shiftKey === (shift ?? false) && !event.ctrlKey && !event.metaKey && !event.altKey

/** openDAW up to December 2026 knows the shortcuts of its stock plugins only and refuses all others: then the keys of
 * plugin.json are listened to here, they work the same but cannot be rebound */
const bindKey = ({lifecycle, shortcuts}: PluginEditorContext, element: HTMLElement, id: string, key: Key, action: () => void): void => {
    try {
        lifecycle.own(shortcuts.on(element, id, () => {
            action()
            return true
        }))
    } catch {
        const listener = (event: KeyboardEvent) => {
            if (event.defaultPrevented || !isPressed(key, event)) {return}
            event.preventDefault()
            event.stopPropagation()
            action()
        }
        element.addEventListener("keydown", listener)
        lifecycle.own({terminate: () => element.removeEventListener("keydown", listener)})
    }
}

/** the shortcuts and the clipboard work while `element` holds the focus */
export const installKeys = (context: PluginEditorContext, element: HTMLElement, patterns: Patterns): void => {
    const {edit, parameters} = context
    const waveform = parameters.number("waveform")
    const actions: Readonly<Record<keyof typeof declared, () => void>> = {
        "next-pattern": () => patterns.chooseNext(1),
        "previous-pattern": () => patterns.chooseNext(-1),
        "clear-pattern": () => patterns.clear(),
        "switch-waveform": () => edit(() => waveform.setValue(1 - waveform.getValue())),
        "randomize": () => randomizeKnobs(context)
    }
    element.tabIndex = -1
    const ids = Object.keys(actions) as ReadonlyArray<keyof typeof declared>
    ids.forEach(id => bindKey(context, element, id, declared[id], actions[id]))
    patterns.installClipboard(element)
}
