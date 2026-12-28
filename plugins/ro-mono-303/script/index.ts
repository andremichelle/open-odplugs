import type {PluginScriptContext} from "@opendaw/studio-adapters"
import {PatternCount, randomize, randomizeSteps, UnitNames} from "../editor/shared"

// a script reaches every knob by its name already (cutoff, resonance, ...), this adds
//   unitName      "Factory", "Adolf", "AV-RE303", "Din Sync" or "Kai Tracid"
//   randomize()   new positions for the knobs of the sound
//   randomizePattern(1 to 8)
export default (context: PluginScriptContext, facade: object): void => {
    const {box, edit} = context
    const unit = context.number(box, "unit")
    Object.defineProperty(facade, "unitName", {
        enumerable: true,
        get: (): string => UnitNames[unit.getValue()],
        set: (name: unknown): void => {
            const index = UnitNames.findIndex(unitName => unitName === name)
            if (index === -1) {throw new RangeError(`unitName must be one of ${UnitNames.join(", ")}`)}
            edit(() => unit.setValue(index))
        }
    })
    Object.defineProperty(facade, "randomize", {
        value: (): void => edit(() => randomize((field, value) => context.number(box, field).setValue(value * 10.0)))
    })
    Object.defineProperty(facade, "randomizePattern", {
        value: (pattern: unknown): void => {
            if (typeof pattern !== "number" || !Number.isInteger(pattern) || pattern < 1 || pattern > PatternCount) {
                throw new RangeError(`randomizePattern takes a pattern from 1 to ${PatternCount}`)
            }
            edit(() => randomizeSteps((list, step, value) =>
                context.number(box, `patterns.${pattern - 1}.${list}.${step}`).setValue(value)))
        }
    })
}
