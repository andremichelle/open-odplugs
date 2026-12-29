import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Examples} from "./examples"
import {decode, titleOf} from "./module"
import {FileTypes, Song} from "./song"

const reason = (error: unknown): string => error instanceof Error ? error.message : String(error)
const cancelled = (error: unknown): boolean => error instanceof Error && error.name === "AbortError"

export const loadModule = (context: PluginEditorContext, song: Song, bytes: Uint8Array): void => {
    try {
        song.load(bytes)
    } catch (error: unknown) {
        context.ui.notify(reason(error), "Warning")
    }
}

const openModule = async (context: PluginEditorContext, song: Song): Promise<void> => {
    const [file] = await context.services.openFiles({types: FileTypes})
    loadModule(context, song, new Uint8Array(await file.arrayBuffer()))
}

const saveModule = async (context: PluginEditorContext, song: Song): Promise<void> => {
    const title = titleOf(song.header).replace(/[^\w -]/g, "").trim() || "module"
    await context.services.saveFile(song.toFile().slice().buffer, {suggestedName: `${title}.mod`, types: FileTypes})
}

export const moduleEntries = (context: PluginEditorContext, song: Song): ReadonlyArray<PluginEditorContext.MenuEntry> => {
    const attempt = (promise: Promise<void>): void => {
        promise.catch((error: unknown) => {if (!cancelled(error)) {context.ui.notify(reason(error), "Warning")}})
    }
    return [
        {label: "Open Module...", action: () => attempt(openModule(context, song))},
        {label: "Save Module...", action: () => attempt(saveModule(context, song))},
        ...Examples.map(({name, data}, index) =>
            ({label: name, separatorBefore: index === 0, action: () => loadModule(context, song, decode(data))}))
    ]
}

// a module dropped on `element` is opened
export const acceptModules = (context: PluginEditorContext, song: Song, element: HTMLElement): void => {
    element.ondragover = event => event.preventDefault()
    element.ondrop = event => {
        event.preventDefault()
        const file = event.dataTransfer?.files[0]
        if (file !== undefined) {file.arrayBuffer().then(buffer => loadModule(context, song, new Uint8Array(buffer)))}
    }
}
