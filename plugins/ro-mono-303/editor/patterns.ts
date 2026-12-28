import {Exec, Option, Subscription} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Lists, PatternCount, randomizeSteps, StepCount} from "./shared"

export type PatternData = {
    readonly length: number
    readonly notes: ReadonlyArray<number>
    readonly octaves: ReadonlyArray<number>
    readonly gates: ReadonlyArray<number>
    readonly accents: ReadonlyArray<number>
    readonly slides: ReadonlyArray<number>
}

const ListNames: ReadonlyArray<Lists> = ["notes", "octaves", "gates", "accents", "slides"]
const ClipboardType = "opendaw.ro-mono-303.pattern"
const Root = 36
const StepPulses = [480, 320, 240, 120] as const
const zeros: ReadonlyArray<number> = Array.from({length: StepCount}, () => 0)
const Empty: PatternData = {length: StepCount, notes: zeros, octaves: zeros, gates: zeros, accents: zeros, slides: zeros}

/** the patterns in the project and which of them is chosen */
export class Patterns {
    readonly #context: PluginEditorContext
    readonly parameter: PluginEditorContext.Parameter<number>
    readonly rate: PluginEditorContext.Parameter<number>
    #shown: number // the pattern the editor works on, it stays while the switch is at OFF

    constructor(context: PluginEditorContext) {
        this.#context = context
        this.parameter = context.parameters.number("pattern")
        this.rate = context.parameters.number("rate")
        this.#shown = Math.max(0, this.parameter.getValue() - 1)
        context.lifecycle.own(this.parameter.catchupAndSubscribe(() => {
            const value = Math.round(this.parameter.getControlledValue())
            if (value > 0) {this.#shown = value - 1}
        }))
    }

    get shown(): number {return this.#shown}

    subscribe(observer: Exec): Subscription {return this.#context.project.subscribeToUpdates(observer)}

    /** 0 is off. While the transport plays, the next bar starts the pattern */
    choose(value: number): void {
        const {edit, project} = this.#context
        edit(() => this.parameter.setValueAt(value, project.nextBar()))
    }

    chooseNext(direction: number): void {
        const current = this.parameter.getValue()
        this.choose(current === 0 ? this.#shown + 1 : (current - 1 + direction + PatternCount) % PatternCount + 1)
    }

    get length(): number {return this.#field("length").getValue()}
    setLength(value: number): void {this.#field("length").setValue(Math.min(StepCount, Math.max(1, Math.round(value))))}

    get(list: Lists, step: number): number {return this.#field(`${list}.${step}`).getValue()}
    /** inside an edit */
    set(list: Lists, step: number, value: number): void {this.#field(`${list}.${step}`).setValue(value)}
    toggle(list: Lists, step: number): void {
        this.#context.edit(() => this.set(list, step, this.get(list, step) === 0 ? 1 : 0))
    }

    /** semitones from the C two octaves below middle C */
    pitch(step: number): number {return this.get("notes", step) + this.get("octaves", step) * 12}
    setPitch(step: number, pitch: number): void {
        const octave = Math.min(1, Math.floor(pitch / 12))
        this.set("notes", step, pitch - octave * 12)
        this.set("octaves", step, octave)
    }

    clear(): void {this.#context.edit(() => this.#write(Empty))}

    randomize(): void {this.#context.edit(() => randomizeSteps((list, step, value) => this.set(list, step, value)))}

    /** moves the steps within the pattern's length */
    rotate(direction: number): void {
        const {length} = this
        this.#context.edit(() => ListNames.forEach(list => {
            const values = Array.from({length}, (_, step) => this.get(list, step))
            values.forEach((value, step) => this.set(list, (step + direction + length) % length, value))
        }))
    }

    installClipboard(element: HTMLElement): void {
        const {clipboard, edit, lifecycle} = this.#context
        lifecycle.own(clipboard.install(element, ClipboardType, this.#valid, {
            canCopy: () => true,
            copy: () => Option.wrap(this.#read()),
            paste: data => edit(() => this.#write(data))
        }))
    }

    entries(): ReadonlyArray<PluginEditorContext.MenuEntry> {
        const {clipboard, edit, project, ui} = this.#context
        return [
            {label: "Copy Pattern", action: () => clipboard.write(ClipboardType, this.#read())},
            {
                label: "Paste Pattern", selectable: clipboard.pastable(ClipboardType, this.#valid),
                action: () => clipboard.paste(ClipboardType, this.#valid, data => edit(() => this.#write(data)))
            },
            {label: "Clear Pattern", shortcut: "clear-pattern", action: () => this.clear()},
            {label: "Randomize Pattern", action: () => this.randomize()},
            {label: "Move One Step Left", separatorBefore: true, action: () => this.rotate(-1)},
            {label: "Move One Step Right", action: () => this.rotate(1)},
            {
                label: "Export to Note Region", separatorBefore: true, action: () => {
                    if (!this.#export("region")) {ui.notify("The unit has no notes track", "Warning")}
                }
            },
            {
                label: "Export to Note Clip", action: () => {
                    if (!this.#export("clip")) {ui.notify("The unit has no notes track", "Warning")}
                }
            },
            {
                label: "Import Selected Notes", selectable: project.selectedNotes().nonEmpty(),
                action: () => project.selectedNotes().ifSome(notes => this.#import(notes))
            }
        ]
    }

    #field(path: string): PluginEditorContext.Value<number> {
        return this.#context.fields.number(`patterns.${this.#shown}.${path}`)
    }

    readonly #valid = (value: unknown): value is PatternData => this.#context.clipboard.matches(Empty, value)

    #read(): PatternData {
        const list = (name: Lists): ReadonlyArray<number> => Array.from({length: StepCount}, (_, step) => this.get(name, step))
        return {
            length: this.length, notes: list("notes"), octaves: list("octaves"), gates: list("gates"),
            accents: list("accents"), slides: list("slides")
        }
    }

    #write(data: PatternData): void {
        this.setLength(data.length)
        const limit = (list: Lists, value: number): number => {
            const [min, max] = list === "notes" ? [0, 12] : list === "octaves" ? [-1, 1] : [0, 1]
            return Math.min(max, Math.max(min, Math.round(value)))
        }
        ListNames.forEach(list => data[list].forEach((value, step) => this.set(list, step, limit(list, value))))
    }

    #export(target: "region" | "clip"): boolean {
        const pulses = StepPulses[this.rate.getValue()]
        const {length} = this
        const notes = Array.from({length}, (_, step) => step).filter(step => this.get("gates", step) === 1).map(step => {
            const slides = this.get("slides", step) === 1 && step + 1 < length && this.get("gates", step + 1) === 1
            return {
                position: step * pulses, duration: Math.round(pulses * (slides ? 1.1 : 0.5)), pitch: Root + this.pitch(step),
                velocity: this.get("accents", step) === 1 ? 1.0 : 0.6
            }
        })
        return this.#context.project.exportNotes(`303 Pattern ${this.#shown + 1}`, length * pulses, notes, target)
    }

    // each step takes the newest note that starts in it, a note that reaches into the next step slides
    #import({notes}: PluginEditorContext.Notes): void {
        const pulses = StepPulses[this.rate.getValue()]
        this.#context.edit(() => {
            this.#write(Empty)
            notes.forEach(({position, duration, pitch, velocity}) => {
                const step = Math.round(position / pulses)
                if (step >= StepCount) {return}
                const relative = pitch - Root
                this.setPitch(step, relative < -12 ? relative % 12 : relative > 24 ? relative % 12 + 12 : relative)
                this.set("gates", step, 1)
                this.set("accents", step, Math.round(velocity * 127.0) >= 100 ? 1 : 0)
                this.set("slides", step, position + duration > (step + 1) * pulses + 1 ? 1 : 0)
            })
        })
    }
}
