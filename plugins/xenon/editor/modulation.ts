import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultObservableValue, int, Nullable} from "@opendaw/lib-std"

// in the order of the schema and of the DSP (src/params.rs), with the names and the colours of Xenon's page
export const Sources = [
    {name: "lfo1", label: "L1", color: "#ff8a3d"}, {name: "lfo2", label: "L2", color: "#ffd23d"},
    {name: "env1", label: "E1", color: "#ff4d7a"}, {name: "env2", label: "E2", color: "#c45cff"},
    {name: "random", label: "Rnd", color: "#8aff5c"}, {name: "velocity", label: "Vel", color: "#f0f0f0"},
    {name: "key", label: "Key", color: "#3dff9e"}, {name: "wheel", label: "MW", color: "#5c9dff"},
    {name: "pressure", label: "AT", color: "#ff5cf0"}, {name: "age", label: "Age", color: "#9ee7ff"}
] as const

export const Targets: ReadonlyArray<string> = ["position", "spray", "size", "density", "reverse", "shape", "pitch", "fine", "pitchRandom",
    "cutoff", "resonance", "cutoffRandom", "azimuth", "spread", "elevation", "distance", "distanceRandom", "motion", "room", "gain"]

// The source whose depths a drag sets, null for the values
export class Modulation {
    /** the pointer is at the waveform, where it sets the position */
    readonly pointed = new DefaultObservableValue<boolean>(false)
    readonly armed = new DefaultObservableValue<Nullable<int>>(null)
    readonly #depths: ReadonlyMap<string, ReadonlyArray<PluginEditorContext.Value<number>>>

    constructor({fields}: PluginEditorContext) {
        this.#depths = new Map(Targets.map(target => [target, Sources.map(({name}) => fields.number(`modulation.${target}.${name}`))]))
    }

    depth(target: string, source: int): PluginEditorContext.Value<number> {return this.#depths.get(target)![source]}

    uses(source: int): boolean {return Targets.some(target => this.depth(target, source).getValue() !== 0.0)}

    // the source that moves a target the most, null without any
    strongest(target: string): Nullable<int> {
        const depths = this.#depths.get(target)?.map(depth => Math.abs(depth.getValue())) ?? []
        const most = Math.max(0.0, ...depths)
        return most === 0.0 ? null : depths.indexOf(most)
    }
}
