import {isDefined, Option, panic, Procedure, UUID} from "@opendaw/lib-std"
import {AudioWorklets, GlobalSampleLoaderManager, GlobalSoundfontLoaderManager} from "@opendaw/studio-core"
import {WasmEngine} from "@opendaw/studio-core-wasm"
import {SdkAssets} from "@opendaw/studio-sdk"
import {LocalSamples} from "@/opendaw/LocalSamples"

// What lives for the whole site: one context, one engine, one sample cache. Each plugin page runs its own project.
export type Env = {
    readonly audioContext: AudioContext
    readonly audioWorklets: AudioWorklets
    readonly sampleManager: GlobalSampleLoaderManager
    readonly soundfontManager: GlobalSoundfontLoaderManager
}

const env: { promise: Option<Promise<Env>> } = {promise: Option.None}

export const boot = (progress: Procedure<string>): Promise<Env> => env.promise.unwrapOrElse(() => {
    const promise = setup(progress)
    env.promise = Option.wrap(promise)
    promise.catch(() => env.promise = Option.None)
    return promise
})

const setup = async (progress: Procedure<string>): Promise<Env> => {
    if (!isDefined(globalThis.SharedArrayBuffer) || !crossOriginIsolated) {
        return panic("The page is not cross-origin isolated, the engine cannot run")
    }
    progress("Loading the openDAW engine")
    await SdkAssets.install()
    const audioContext = new AudioContext({sampleRate: 48000, latencyHint: 0})
    if (!await WasmEngine.ensureReady(audioContext)) {return panic("Could not load the openDAW engine")}
    return {
        audioContext,
        audioWorklets: new AudioWorklets(audioContext),
        sampleManager: new GlobalSampleLoaderManager(LocalSamples),
        soundfontManager: new GlobalSoundfontLoaderManager({
            fetch: async (uuid: UUID.Bytes) => panic(`No soundfonts here (${UUID.toString(uuid)})`)
        })
    }
}
