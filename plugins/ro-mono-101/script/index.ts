import type {PluginScriptContext} from "@opendaw/studio-adapters"
import {randomize} from "../editor/shared"

// a script reaches every control by its name already (vcfFreq, sawLevel, ...), this adds
//   randomize()   new positions for the sliders of the sound
export default (context: PluginScriptContext, facade: object): void => {
    const {box, edit} = context
    Object.defineProperty(facade, "randomize", {
        value: (): void => edit(() => randomize((field, value) => context.number(box, field).setValue(value * 10.0)))
    })
}
