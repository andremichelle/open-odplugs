import {int, isDefined, Optional} from "@opendaw/lib-std"

// The modulation is a text of the device with a line for each routing, see engine/bridge/fields.cpp:
// <source> <parameter> <depth in the unit of the parameter> [#output] [@b] [off]
export type Routing = { readonly source: string, readonly target: string, readonly depth: number, readonly output: int, readonly sceneB: boolean, readonly muted: boolean }

export const parse = (text: string): ReadonlyArray<Routing> => text.split("\n").flatMap(line => {
    const [source, target, depth, ...rest] = line.split(" ")
    return isDefined(depth) ? [{
        source, target, depth: Number(depth), output: Number(rest.find(word => word.startsWith("#"))?.slice(1) ?? 0),
        sceneB: rest.includes("@b"), muted: rest.includes("off")
    }] : []
})
export const print = (routings: ReadonlyArray<Routing>): string => routings.map(({source, target, depth, output, sceneB, muted}) =>
    `${source} ${target} ${Number(depth.toPrecision(7))}${output > 0 ? ` #${output}` : ""}${sceneB ? " @b" : ""}${muted ? " off" : ""}`).join("\n")
export const same = (a: Routing, b: Routing): boolean =>
    a.source === b.source && a.target === b.target && a.output === b.output && a.sceneB === b.sceneB

export type Source = { readonly id: int, readonly tag: string, readonly label: string, readonly name: string, readonly x: int, readonly y: int, readonly other?: string }
const source = (id: int, tag: string, label: string, name: string, x: int, y: int, other?: string): Source => ({id, tag, label, name, x, y, other})
const Six = [0, 1, 2, 3, 4, 5]
// in the places of the original, x in columns, y in steps of 8 px
export const Sources: ReadonlyArray<Source> = [
    ...[...Six, 6, 7].map(index => source(7 + index, `macro_${index + 1}`, `Macro ${index + 1}`, `Macro ${index + 1}`, index, 0)),
    source(1, "vel", "Velocity", "Velocity", 0, 3), source(30, "rel_vel", "Release Velocity", "Release Velocity", 1, 3),
    source(3, "pat", "Poly AT", "Polyphonic Aftertouch", 2, 3), source(4, "at", "Channel AT", "Channel Aftertouch", 3, 3),
    source(5, "pb", "Pitch Bend", "Pitch Bend", 4, 3), source(6, "mw", "Modwheel", "Modwheel", 5, 3),
    source(35, "breath", "Breath", "Breath", 6, 3), source(36, "expr", "Expression", "Expression", 7, 3),
    source(37, "sus", "Sustain", "Sustain Pedal", 8, 3), source(29, "timbre", "Timbre", "Timbre", 9, 3),
    ...Six.map(index => source(17 + index, `vlfo_${index + 1}`, `LFO ${index + 1}`, `Voice LFO ${index + 1}`, index, 5)),
    source(16, "feg", "Filter EG", "Filter EG", 6, 5), source(15, "aeg", "Amp EG", "Amp EG", 7, 5),
    source(31, "rand_bi", "Random", "Random Bipolar", 8, 5, "rand_uni"), source(33, "alt_bi", "Alternate", "Alternate Bipolar", 9, 5, "alt_uni"),
    ...Six.map(index => source(23 + index, `slfo_${index + 1}`, `S-LFO ${index + 1}`, `Scene LFO ${index + 1}`, index, 7)),
    source(2, "keytrk", "Keytrack", "Keytrack", 6, 7), source(38, "lowest_key", "Lowest Key", "Lowest Key", 7, 7),
    source(39, "highest_key", "Highest Key", "Highest Key", 8, 7), source(40, "latest_key", "Latest Key", "Latest Key", 9, 7)
]
export const Others: ReadonlyArray<Source> = [
    source(32, "rand_uni", "Rand Uni", "Random Unipolar", 8, 5, "rand_bi"), source(34, "alt_uni", "Alternate Uni", "Alternate Unipolar", 9, 5, "alt_bi")
]
export const sourceOf = (tag: string): Optional<Source> => Sources.find(it => it.tag === tag) ?? Others.find(it => it.tag === tag)
// voice LFOs are 0 to 5, scene LFOs 6 to 11
export const lfoOf = (tag: string): int => tag.startsWith("vlfo_") ? Number(tag.slice(5)) - 1 : tag.startsWith("slfo_") ? Number(tag.slice(5)) + 5 : -1
export const lfoTag = (index: int): string => index < 6 ? `vlfo_${index + 1}` : `slfo_${index - 5}`
export const lfoPath = (index: int): string => index < 6 ? `lfo${index + 1}` : `sceneLfo${index - 5}`
