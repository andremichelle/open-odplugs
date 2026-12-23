import {Color, isDefined, Optional} from "@opendaw/lib-std"
import {Colors} from "@opendaw/studio-enums"

export type PluginKind = "instrument" | "audio-effect" | "midi-effect"

// a plugin shared on the openDAW Community, its newest version (the index's own shape)
export type CommunityPlugin = {
    readonly uuid: string
    readonly id: string
    readonly name: string
    readonly version: string
    readonly kind: PluginKind
    readonly vendor: string
    readonly size: number
    readonly url: string
    readonly description: string
    readonly license: string
}

// a plugin of this checkout, plugins/<folder>
export type LocalPlugin = {
    readonly folder: string
    readonly id: string
    readonly name: string
    readonly version: string
    readonly kind: PluginKind
    readonly description: string
    readonly built: boolean
}

export namespace Catalogue {
    export const CommunityUrl = "https://opendaw.community"
    export const Kinds: ReadonlyArray<PluginKind> = ["instrument", "audio-effect", "midi-effect"]
    export const KindLabels: Readonly<Record<PluginKind, string>> =
        {"instrument": "Instrument", "audio-effect": "Audio effect", "midi-effect": "MIDI effect"}
    export const KindColors: Readonly<Record<PluginKind, Color>> =
        {"instrument": Colors.green, "audio-effect": Colors.blue, "midi-effect": Colors.orange}

    const Api = `${CommunityUrl}/api/studio/odplugs`
    const lists: { community: ReadonlyArray<CommunityPlugin>, local: ReadonlyArray<LocalPlugin>, error: Optional<string> } =
        {community: [], local: [], error: undefined}

    const json = async <T>(url: string): Promise<T> => {
        const response = await fetch(url, {cache: "no-cache", credentials: "omit"})
        return response.ok ? response.json() : Promise.reject(new Error(`${url}: ${response.status}`))
    }

    // read once at start, the site works without the community
    export const load = async (): Promise<void> => {
        const [community, local] = await Promise.allSettled([
            json<{ plugins: ReadonlyArray<CommunityPlugin> }>(`${Api}/index.json`),
            import.meta.env.DEV ? json<ReadonlyArray<LocalPlugin>>("/__local/index.json") : Promise.resolve([])
        ])
        if (community.status === "fulfilled") {
            lists.community = community.value.plugins.toSorted((left, right) => left.name.localeCompare(right.name))
        } else {
            lists.error = String(community.reason)
        }
        if (local.status === "fulfilled") {lists.local = local.value} else {console.warn(local.reason)}
    }

    export const community = (): ReadonlyArray<CommunityPlugin> => lists.community
    export const local = (): ReadonlyArray<LocalPlugin> => lists.local
    export const communityError = (): Optional<string> => lists.error

    export const fileOf = (plugin: CommunityPlugin): string => `${Api}/${plugin.uuid}.odplug`
    export const localFileOf = (plugin: LocalPlugin): string => `/__local/${plugin.folder}.odplug`

    // calls back after every new build of the folder
    export const watch = (folder: string, rebuilt: () => void): { terminate: () => void } => {
        const events = new EventSource("/__local/events")
        events.addEventListener("build", ({data}: MessageEvent) => {if (JSON.parse(data) === folder) {rebuilt()}})
        return {terminate: () => events.close()}
    }

    export const isKind = (kind: Optional<string>): kind is PluginKind => isDefined(kind) && Kinds.some(known => known === kind)
}
