import {Exec, int, Terminable, Terminator} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {EmptyPattern, fromText, Pattern, toText} from "./geometry"

export const Patterns = 12
const PlaybackKey = 100

// The twelve patterns of the project, read once when their text changes
export class PatternStore {
    readonly #context: PluginEditorContext
    readonly #fields: ReadonlyArray<PluginEditorContext.Value<string>>
    readonly #patterns: Array<Pattern>
    readonly #parameter: PluginEditorContext.Parameter<number>

    constructor(context: PluginEditorContext) {
        this.#context = context
        this.#fields = Array.from({length: Patterns}, (_, index) => context.fields.string(`patterns.${index}`))
        this.#patterns = this.#fields.map(field => fromText(field.getValue()))
        this.#parameter = context.parameters.number("pattern")
        context.lifecycle.ownAll(...this.#fields.map((field, index) =>
            field.subscribe(() => this.#patterns[index] = fromText(field.getValue()))))
    }

    get(index: int): Pattern {return this.#patterns[index]}

    text(index: int): string {return this.#fields[index].getValue()}

    // `mark` false while a drag goes on
    set(index: int, pattern: Pattern, mark: boolean = true): void {
        const text = toText(pattern)
        if (text === this.#fields[index].getValue()) {
            if (mark) {this.#context.mark()}
            return
        }
        this.#context.edit(() => this.#fields[index].setValue(text), mark)
    }

    get picked(): int {return this.#parameter.getControlledValue() - 1}
    set picked(index: int) {this.#context.edit(() => this.#parameter.setValue(index + 1))}

    subscribe(observer: Exec): Terminable {
        const terminator = new Terminator()
        terminator.ownAll(this.#parameter.subscribe(observer), ...this.#fields.map(field => field.subscribe(observer)))
        return terminator
    }
}

// what the DSP tells of the loop (src/lib.rs): positions and phases in turns, `mix` 0 hears the first head and 1 the second
export type Playback = {playing: boolean, pattern: int, phase: number, heads: ReadonlyArray<number>, mix: number, grain: number}

export const watchPlayback = ({lifecycle, project}: PluginEditorContext, observer: Exec): Playback => {
    const playback: Playback = {playing: false, pattern: 0, phase: 0.0, heads: [0.0, 0.0], mix: 0.0, grain: 0.0}
    lifecycle.own(project.floats(PlaybackKey, ([playing, pattern, phase, first, second, mix, grain]) => {
        if (!playback.playing && playing === 0.0) {return}
        Object.assign(playback, {playing: playing > 0.0, pattern, phase, heads: [first, second], mix, grain})
        observer()
    }))
    return playback
}
