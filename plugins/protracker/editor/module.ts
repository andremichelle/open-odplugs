import {int, isDefined, Nullable} from "@opendaw/lib-std"

export interface Cell {
    readonly period: int
    readonly sample: int
    readonly effect: int
    readonly arg: int
}

// One of the 31 sample slots. Lengths and loops are in bytes, always even. A loop of 2 or less is none.
export interface Sample {
    readonly name: string
    readonly length: int
    readonly finetune: int
    readonly volume: int
    readonly loopStart: int
    readonly loopLength: int
}

// The parts a module has: the header with title, samples and positions, 1024 bytes a pattern, the data of 31 samples
export interface Parts {
    readonly header: Uint8Array
    readonly patterns: ReadonlyArray<Uint8Array>
    readonly samples: ReadonlyArray<Uint8Array>
}

export const EmptyCell: Cell = {period: 0, sample: 0, effect: 0, arg: 0}
export const HeaderBytes = 1084
export const PatternBytes = 1024
export const Rows = 64
export const Slots = 31
export const MaxSampleBytes = 0xFFFF * 2
const TableAt = 952
const Positions = 128

const Periods = [
    856, 808, 762, 720, 678, 640, 604, 570, 538, 508, 480, 453,
    428, 404, 381, 360, 339, 320, 302, 285, 269, 254, 240, 226,
    214, 202, 190, 180, 170, 160, 151, 143, 135, 127, 120, 113]
const Names = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"]

export const hex = (value: int, digits: int): string => value.toString(16).toUpperCase().padStart(digits, "0")

export const noteName = (period: int): string => {
    if (period === 0) {return "---"}
    const best = Periods.reduce((closest, value, index) =>
        Math.abs(value - period) < Math.abs(Periods[closest] - period) ? index : closest, 0)
    return `${Names[best % 12]}${1 + Math.floor(best / 12)}`
}

// "C-1", "F#2" or "a#3", 0 for "---" or nothing, null for what is no note
export const periodOf = (name: string): Nullable<int> => {
    const text = name.trim().toUpperCase()
    if (text === "" || /^-+$/.test(text)) {return 0}
    const match = /^([A-G])([-#]?)([1-3])$/.exec(text)
    if (!isDefined(match)) {return null}
    const index = Names.indexOf(`${match[1]}${match[2] === "#" ? "#" : "-"}`)
    return index < 0 ? null : Periods[(Number(match[3]) - 1) * 12 + index]
}

export const isEmpty = ({period, sample, effect, arg}: Cell): boolean =>
    period === 0 && sample === 0 && effect === 0 && arg === 0

export const cellTexts = ({period, sample, effect, arg}: Cell): readonly [string, string, string] => [
    noteName(period), sample === 0 ? ".." : hex(sample, 2), effect === 0 && arg === 0 ? "..." : hex(effect, 1) + hex(arg, 2)]

export const readCell = (pattern: Uint8Array, row: int, channel: int): Cell => {
    const at = row * 16 + channel * 4
    const [first, second, third, fourth] = [0, 1, 2, 3].map(offset => pattern[at + offset] ?? 0)
    return {period: (first & 0x0F) << 8 | second, sample: first & 0xF0 | third >> 4, effect: third & 0x0F, arg: fourth}
}

export const writeCell = (pattern: Uint8Array, row: int, channel: int, {period, sample, effect, arg}: Cell): Uint8Array => {
    const result = new Uint8Array(PatternBytes)
    result.set(pattern)
    result.set([sample & 0xF0 | period >> 8 & 0x0F, period & 0xFF, (sample & 0x0F) << 4 | effect & 0x0F, arg & 0xFF], row * 16 + channel * 4)
    return result
}

const text = (bytes: Uint8Array): string => String.fromCharCode(...bytes).replace(/\0.*$/, "").trimEnd()

export const titleOf = (header: Uint8Array): string => text(header.subarray(0, 20))

export const positionsOf = (header: Uint8Array): ReadonlyArray<int> => Array.from(header.subarray(TableAt, TableAt + header[950]))

// ProTracker counts all 128 entries, also those behind the song's end
export const patternCount = (header: Uint8Array): int => Math.max(...header.subarray(TableAt, TableAt + Positions)) + 1

const tagOf = (bytes: Uint8Array): string => bytes.length < HeaderBytes ? "" : String.fromCharCode(...bytes.subarray(1080, 1084))

export const maxPatterns = (header: Uint8Array): int => tagOf(header) === "M!K!" ? 100 : 64

export const canInsert = (header: Uint8Array): boolean => header[950] < Positions && patternCount(header) < maxPatterns(header)

export const readSample = (header: Uint8Array, slot: int): Sample => {
    const at = 20 + 30 * slot
    const word = (offset: int): int => (header[at + offset] << 8 | header[at + offset + 1]) * 2
    return {
        name: text(header.subarray(at, at + 22)), length: word(22), finetune: (header[at + 24] & 0x0F ^ 8) - 8,
        volume: Math.min(64, header[at + 25]), loopStart: word(26), loopLength: word(28)
    }
}

export const writeSample = (header: Uint8Array, slot: int, sample: Sample): Uint8Array => {
    const {name, length, finetune, volume, loopStart, loopLength} = sample
    const result = header.slice()
    const at = 20 + 30 * slot
    const word = (offset: int, value: int): void => {
        const words = Math.max(0, Math.min(0xFFFF, value >> 1))
        result.set([words >> 8, words & 0xFF], at + offset)
    }
    result.set(Array.from({length: 22}, (_, index) => index < name.length ? name.charCodeAt(index) & 0xFF : 0), at)
    word(22, length)
    result[at + 24] = finetune & 0x0F
    result[at + 25] = Math.max(0, Math.min(64, volume))
    word(26, loopStart)
    word(28, Math.max(2, loopLength))
    return result
}

// Plays `pattern` at `position`. A pattern that plays nowhere now is kept by a free entry behind the song, so its steps
// stay in the file. Null when that has no room.
export const setPosition = (header: Uint8Array, position: int, pattern: int): Nullable<Uint8Array> => {
    const result = header.slice()
    result[TableAt + position] = pattern
    return keepPatterns(header, result)
}

// A new empty pattern plays at `position`, what was there and behind it moves on.
export const insertPosition = (header: Uint8Array, position: int): Nullable<Uint8Array> => {
    if (!canInsert(header)) {return null}
    const result = header.slice()
    result.copyWithin(TableAt + position + 1, TableAt + position, TableAt + Positions - 1)
    result[TableAt + position] = patternCount(header)
    result[950]++
    return keepPatterns(header, result)
}

// Takes `position` out of the song, the pattern stays.
export const removePosition = (header: Uint8Array, position: int): Nullable<Uint8Array> => {
    if (header[950] < 2) {return null}
    const result = header.slice()
    result.copyWithin(TableAt + position, TableAt + position + 1, TableAt + Positions)
    result[TableAt + Positions - 1] = 0
    result[950]--
    return keepPatterns(header, result)
}

const keepPatterns = (before: Uint8Array, after: Uint8Array): Nullable<Uint8Array> => {
    const count = patternCount(before)
    if (patternCount(after) >= count) {return after}
    if (after[950] >= Positions) {return null}
    after[TableAt + after[950]] = count - 1
    return after
}

const Tags = ["M.K.", "M!K!", "FLT4", "4CHN"]
const MultiChannel = /^(?:[0-9]{1,2}CHN?|OCTA|CD81|TDZ[1-4]|FA0[4-8])$/
const Foreign = [
    {name: "a FastTracker II module", offset: 0, bytes: "Extended Module: "}, {name: "an Impulse Tracker module", offset: 0, bytes: "IMPM"},
    {name: "a Scream Tracker 3 module", offset: 44, bytes: "SCRM"}, {name: "a MultiTracker module", offset: 0, bytes: "MTM"}
] as const

// Old files with 15 samples get 31, as ProTracker's loader does it.
const padSamples = (file: Uint8Array): Uint8Array => {
    const rest = file.subarray(600)
    const result = new Uint8Array(HeaderBytes + rest.length)
    result.set(file.subarray(0, 20))
    for (let slot = 0; slot < Slots; slot++) {
        const at = 20 + 30 * slot
        if (slot >= 15) {
            result[at + 29] = 1
            continue
        }
        result.set(file.subarray(at, at + 30), at)
        const repeat = file[at + 28] << 8 | file[at + 29]
        const start = repeat <= 1 ? 0 : (file[at + 26] << 8 | file[at + 27]) >> 1
        result.set([0, file[at + 25], start >> 8, start & 0xFF, Math.max(1, repeat) >> 8, Math.max(1, repeat) & 0xFF], at + 24)
    }
    result[950] = file[470]
    result[951] = 127
    result.set(file.subarray(472, 600), TableAt)
    result.set([77, 46, 75, 46], 1080)
    result.set(rest, HeaderBytes)
    return result
}

// Throws an Error that says what the file is when it is no module of four channels.
export const parse = (input: Uint8Array): Parts => {
    const foreign = Foreign.find(({offset, bytes}) => [...bytes].every((letter, index) => input[offset + index] === letter.charCodeAt(0)))
    if (isDefined(foreign)) {throw new Error(`This is ${foreign.name}, not a ProTracker module`)}
    const known = Tags.includes(tagOf(input))
    if (!known && MultiChannel.test(tagOf(input))) {throw new Error("This module has more than four channels")}
    // a file without a tag has 15 samples: its volumes and its song length tell it from any other file
    const old = input.length >= 600 && input[470] > 0 && input[470] <= Positions
        && Array.from({length: 15}, (_, slot) => input[45 + 30 * slot]).every(volume => volume <= 64)
        && input.subarray(472, 600).every(pattern => pattern < 64)
    if (!known && !old) {throw new Error("This is no ProTracker module")}
    const file = known ? input : padSamples(input)
    const header = file.slice(0, HeaderBytes)
    const count = patternCount(header)
    if (count > 100) {throw new Error("This module has more than 100 patterns")}
    const part = (at: int, length: int): Uint8Array => {
        const result = new Uint8Array(length)
        result.set(file.subarray(at, at + length))
        return result
    }
    let at = HeaderBytes + count * PatternBytes
    const samples = Array.from({length: Slots}, (_, slot) => {
        const {length} = readSample(header, slot)
        const data = file.slice(at, at + length)
        at += length
        return data
    })
    return {header, patterns: Array.from({length: count}, (_, index) => part(HeaderBytes + index * PatternBytes, PatternBytes)), samples}
}

export const toFile = ({header, patterns, samples}: Parts): Uint8Array => {
    const count = patternCount(header)
    const lengths = samples.map((_, slot) => readSample(header, slot).length)
    const file = new Uint8Array(HeaderBytes + count * PatternBytes + lengths.reduce((sum, length) => sum + length, 0))
    file.set(header)
    for (let index = 0; index < count; index++) {
        const pattern = patterns[index]
        if (isDefined(pattern)) {file.set(pattern.subarray(0, PatternBytes), HeaderBytes + index * PatternBytes)}
    }
    lengths.reduce((at, length, slot) => {
        file.set(samples[slot].subarray(0, length), at)
        return at + length
    }, HeaderBytes + count * PatternBytes)
    return file
}

export const encode = (bytes: Uint8Array): string => {
    let letters = ""
    for (let at = 0; at < bytes.length; at += 0x6000) {letters += btoa(String.fromCharCode(...bytes.subarray(at, at + 0x6000)))}
    return letters
}

export const decode = (letters: string): Uint8Array => Uint8Array.from(atob(letters), letter => letter.charCodeAt(0))
