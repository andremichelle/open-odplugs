import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {randomizeKnobs} from "./keyboard"
import type {Patterns} from "./patterns"
import {UnitNames} from "./shared"

/** the device's menu: in openDAW's header, and on a right-click on the panel or the machine */
export const deviceEntries = (context: PluginEditorContext, patterns: Patterns): ReadonlyArray<PluginEditorContext.MenuEntry> => {
    const {edit, fields, project, ui} = context
    const unit = fields.number("unit")
    const groove = fields.pointer("groove")
    return [
        {
            label: "Unit", children: () => UnitNames.map((label, value) => ({
                label, checked: unit.getValue() === value, action: () => edit(() => unit.setValue(value))
            }))
        },
        {label: `Shuffle (${project.grooveName(groove)})`, children: () => ui.grooveEntries(groove)},
        {label: "Randomize Knobs", shortcut: "randomize", action: () => randomizeKnobs(context)},
        {label: `Pattern ${patterns.shown + 1}`, children: () => patterns.entries()}
    ]
}
