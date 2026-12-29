import {Exec, int, isDefined, Nullable, Terminable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Examples} from "./examples"
import {
    Cell, decode, encode, HeaderBytes, insertPosition, maxPatterns, parse, PatternBytes, Parts, positionsOf, readSample, removePosition, Sample,
    setPosition, Slots, toFile, writeCell, writeSample
} from "./module"

const PatternFields = 128
const NoPattern = new Uint8Array(PatternBytes)

export const FileTypes = [{description: "ProTracker Module", accept: {"application/octet-stream": [".mod"]}}] as const

// The module as the project holds it, or the first example while it has none. Every change is one undo step.
export class Song {
    readonly #context: PluginEditorContext
    readonly #header: PluginEditorContext.Value<string>
    readonly #patterns: ReadonlyArray<PluginEditorContext.Value<string>>
    readonly #samples: ReadonlyArray<PluginEditorContext.Value<string>>
    readonly #decoded = new Map<string, {readonly text: string, readonly bytes: Uint8Array}>()
    readonly #observers = new Set<Exec>()
    readonly #example: Parts
    #changed = false

    constructor(context: PluginEditorContext) {
        this.#context = context
        const field = (path: string): PluginEditorContext.Value<string> => context.fields.string(path)
        this.#header = field("header")
        this.#patterns = Array.from({length: PatternFields}, (_, index) => field(`patterns.${index}`))
        this.#samples = Array.from({length: Slots}, (_, index) => field(`samples.${index}`))
        this.#example = parse(decode(Examples[0].data))
        const notify = (): void => {
            // a module is many fields, they are told as one change
            if (this.#changed) {return}
            this.#changed = true
            queueMicrotask(() => {
                this.#changed = false
                this.#observers.forEach(observer => observer())
            })
        }
        context.lifecycle.ownAll(...[this.#header, ...this.#patterns, ...this.#samples].map(value => value.subscribe(notify)))
    }

    get #own(): boolean {return this.#header.getValue() !== ""}

    get header(): Uint8Array {
        if (!this.#own) {return this.#example.header}
        const bytes = this.#read("header", this.#header.getValue())
        if (bytes.length === HeaderBytes) {return bytes}
        const padded = new Uint8Array(HeaderBytes)
        padded.set(bytes.subarray(0, HeaderBytes))
        return padded
    }

    get positions(): ReadonlyArray<int> {return positionsOf(this.header)}

    pattern(index: int): Uint8Array {
        const bytes = this.#own ? this.#read(`pattern ${index}`, this.#patterns[index]?.getValue() ?? "") : this.#example.patterns[index]
        return isDefined(bytes) && bytes.length > 0 ? bytes : NoPattern
    }

    data(slot: int): Uint8Array {return this.#own ? this.#read(`sample ${slot}`, this.#samples[slot].getValue()) : this.#example.samples[slot]}

    sample(slot: int): Sample {return readSample(this.header, slot)}

    subscribe(observer: Exec): Terminable {
        this.#observers.add(observer)
        return {terminate: () => {this.#observers.delete(observer)}}
    }

    load(file: Uint8Array): void {
        const parts = parse(file)
        this.#context.edit(() => this.#store(parts))
    }

    toFile(): Uint8Array {
        return toFile({
            header: this.header, patterns: this.#patterns.map((_, index) => this.pattern(index)),
            samples: this.#samples.map((_, slot) => this.data(slot))
        })
    }

    setCell(pattern: int, row: int, channel: int, cell: Cell): void {
        this.#change(() => this.#patterns[pattern].setValue(encode(writeCell(this.pattern(pattern), row, channel, cell))))
    }

    setPosition(position: int, pattern: int): boolean {
        return pattern >= 0 && pattern < maxPatterns(this.header) && this.#setHeader(setPosition(this.header, position, pattern))
    }

    insertPosition(position: int): boolean {return this.#setHeader(insertPosition(this.header, position))}

    removePosition(position: int): boolean {return this.#setHeader(removePosition(this.header, position))}

    setSample(slot: int, sample: Sample): void {this.#setHeader(writeSample(this.header, slot, sample))}

    setSampleData(slot: int, sample: Sample, data: Uint8Array): void {
        this.#change(() => {
            this.#samples[slot].setValue(encode(data))
            this.#header.setValue(encode(writeSample(this.header, slot, {...sample, length: data.length})))
        })
    }

    #setHeader(header: Nullable<Uint8Array>): boolean {
        if (header === null) {return false}
        this.#change(() => this.#header.setValue(encode(header)))
        return true
    }

    // the first change makes the example the project's own module
    #change(change: Exec): void {
        this.#context.edit(() => {
            if (!this.#own) {this.#store(this.#example)}
            change()
        })
    }

    #store({header, patterns, samples}: Parts): void {
        this.#header.setValue(encode(header))
        this.#patterns.forEach((field, index) => {
            const pattern = patterns[index]
            field.setValue(isDefined(pattern) && pattern.some(value => value !== 0) ? encode(pattern) : "")
        })
        this.#samples.forEach((field, slot) => field.setValue(encode(samples[slot])))
    }

    #read(key: string, text: string): Uint8Array {
        const known = this.#decoded.get(key)
        if (isDefined(known) && known.text === text) {return known.bytes}
        const bytes = decode(text)
        this.#decoded.set(key, {text, bytes})
        return bytes
    }
}
