import {Exec, Notifier, Option, Subscription, Terminable} from "@opendaw/lib-std"
import {deferNextFrame} from "@opendaw/lib-dom"
import {DeviceSchemaBox, Propagation} from "@opendaw/lib-box"
import {PluginPreset, PluginPresetFile, PluginPresets} from "@opendaw/studio-adapters"
import {PluginPresetFiles, Project} from "@opendaw/studio-core"

// The presets inside the .odplug, applied as openDAW does it (packages/app/studio/src/ui/plugins/PluginPresetChoice.ts)
export class DevicePresets {
    readonly #project: Project
    readonly #device: DeviceSchemaBox
    readonly #notifier: Notifier<void> = new Notifier()
    readonly #state: { chosen: Option<PluginPreset> } = {chosen: Option.None}

    constructor(project: Project, device: DeviceSchemaBox) {
        this.#project = project
        this.#device = device
    }

    get file(): Option<PluginPresetFile> {return PluginPresetFiles.of(this.#device.name)}

    // the preset the device has, `changed` once a value differs from it
    current(): Option<{ readonly preset: PluginPreset, readonly changed: boolean }> {
        return this.file.flatMap(file => PluginPresets.current(this.#device, file, this.#state.chosen.unwrapOrUndefined()))
    }

    // after (1) or before (-1) the current one in the order of the menu, none at the ends
    next(direction: -1 | 1): Option<PluginPreset> {
        return this.file.flatMap(file => PluginPresets.step(this.#device, file, this.#state.chosen.unwrapOrUndefined(), direction))
    }

    apply(preset: PluginPreset): void {
        this.file.ifSome(file => {
            this.#project.editing.modify(() => PluginPresets.apply(this.#device, file, preset))
            this.#state.chosen = Option.wrap(preset)
            this.#notifier.notify()
        })
    }

    catchupAndSubscribe(observer: Exec): Subscription {
        const deferred = deferNextFrame(observer)
        observer()
        return Terminable.many(
            this.#device.graph.subscribeVertexUpdates(Propagation.Children, this.#device.address, () => deferred.request()),
            this.#notifier.subscribe(() => deferred.request()),
            deferred)
    }
}
