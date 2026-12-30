import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame, Events} from "@opendaw/lib-dom"
import {clamp, Exec, int, isDefined, Procedure} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {color, Font, place} from "./skin"
import {lfoPath} from "./routing"
import {Controls} from "./controls"
import {View} from "./view"

type Graphics = CanvasRenderingContext2D
export type Displays = ReturnType<typeof Displays>

export type Sequence = {
    readonly text: string, readonly from: int, readonly to: int, readonly shuffle: number
    readonly triggers: ReadonlyArray<int>, readonly steps: ReadonlyArray<number>
}
const WaveshaperNames = ["Off", "Soft", "Hard", "Asym", "Sine", "Digital", "Harm 2", "Harm 3", "Harm 4", "Harm 5", "FullRect", "HalfPos", "HalfNeg", "SoftRect", "1Fold",
    "2Fold", "WCFold", "Add12", "Add13", "Add14", "Add15", "Add1-5", "AddSaw3", "AddSqr3", "Fuzz", "SoftFz", "HeavyFz", "CenterFz", "EdgeFz", "Sin+x", "Sin2x+x", "Sin3x+x",
    "Sin7x+x", "Sin10x+x", "2Cycle", "7Cycle", "10Cycle", "2CycleB", "7CycleB", "10CycleB", "Medium", "OJD", "Sft1Fld"]
const Alias = 11, WavetableTypes = [2, 7], StepSequencer = 7, Mseg = 8, Formula = 9

export const line = (g: Graphics, x0: number, y0: number, x1: number, y1: number, width: number = 1): void => {
    g.lineWidth = width
    g.beginPath()
    g.moveTo(x0, y0)
    g.lineTo(x1, y1)
    g.stroke()
}

// What the original draws with the engine's own oscillators and LFOs. The curves come from the worker
export const Displays = (context: PluginEditorContext, view: View, controls: Controls) => {
    const {lifecycle, parameters, fields, ui} = context
    const {engine} = view
    const {at} = controls

    // a canvas in the pixels of the skin
    const canvas = (x: number, y: number, w: number, h: number, paint: Procedure<Graphics>): { element: HTMLElement, update: Exec } => {
        const element = <canvas/> as unknown as HTMLCanvasElement
        const state = {asked: false}
        const update = (): void => {
            if (state.asked) {return}
            state.asked = true
            AnimationFrame.once(() => {
                state.asked = false
                const ratio = window.devicePixelRatio * view.zoom.getValue()
                element.width = Math.round(w * ratio)
                element.height = Math.round(h * ratio)
                const g = element.getContext("2d")
                if (!isDefined(g)) {return}
                g.scale(element.width / w, element.height / h)
                g.lineJoin = "bevel"
                paint(g)
            })
        }
        lifecycle.own(view.zoom.subscribe(update))
        update()
        return {element: at(element, x, y, w, h), update}
    }
    // asks again when a parameter below `prefix` changed, one question at a time
    const live = <T, >(watched: (path: string) => boolean, ask: () => Promise<T>, take: Procedure<T>): Exec => {
        const state = {busy: false, again: false, ended: false}
        const run = async (): Promise<void> => {
            if (state.busy) {
                state.again = true
                return
            }
            state.busy = true
            do {
                state.again = false
                try {
                    const answer = await ask()
                    if (!state.ended) {take(answer)}
                } catch (_) {/* the engine starts again and then tells what changed */}
            } while (state.again && !state.ended)
            state.busy = false
        }
        lifecycle.ownAll(engine.subscribe(changed => {
            for (const path of changed) {
                if (watched(path)) {
                    run()
                    return
                }
            }
        }), {terminate: () => {state.ended = true}})
        engine.whenReady(run)
        return run
    }
    const sceneIndex = (): int => view.scene.getValue() === "a" ? 0 : 1

    const oscillator = (): HTMLElement => {
        const [w, h] = [141, 99], base = view.oscPath()
        const type = (): int => parameters.number(`${base}.type`).getValue()
        const isTable = (): boolean => WavetableTypes.includes(type())
        const shown: { wave: Float32Array<ArrayBufferLike>, extras: Array<number>, editing: boolean } = {wave: new Float32Array(), extras: [], editing: false}
        const {element: picture, update} = canvas(0, 0, w, h, g => {
            if (shown.editing) {
                bars(g)
                return
            }
            const table = isTable(), margin = table ? 2 : 0, height = h - (table ? 12 : 0) - 2 * margin
            const px = (x: number): number => 2 + x * (w - 4), py = (y: number): number => height / 2 + margin - y * 0.765 * height / 2
            g.strokeStyle = color("osc.line.bounds")
            for (const y of [-1, 1]) {line(g, px(0), py(y), px(1), py(y))}
            g.strokeStyle = color("osc.line.center")
            line(g, px(0), py(0), px(1), py(0))
            g.fillStyle = color("osc.waveform.dots")
            for (let x = 0; x < 21; x++) {for (let y = 0; y < 13; y++) {g.fillRect(px(x / 20) - 0.5, py(y / 6 - 1) - 0.5, 1, 1)}}
            g.strokeStyle = color("osc.waveform")
            g.lineWidth = 1.3
            g.beginPath()
            shown.wave.forEach((value, index) => g.lineTo(px(index / shown.wave.length), py(value)))
            if (shown.wave.length === 0) {
                g.moveTo(px(0), py(0))
                g.lineTo(px(1), py(0))
            }
            g.stroke()
        })
        const bars = (g: Graphics): void => {
            const height = h - 14, width = (w - 4) / shown.extras.length
            g.strokeStyle = color("osc.line.center")
            line(g, 2, height / 2 + 1, w - 2, height / 2 + 1)
            shown.extras.forEach((value, index) => {
                g.fillStyle = color("osc.line.bounds")
                g.fillRect(2 + index * width + 0.5, 2, width - 1, height - 2)
                g.fillStyle = color("osc.waveform")
                const size = value * (height / 2 - 1)
                g.fillRect(2 + index * width + 0.5, height / 2 + 1 - Math.max(size, 0), width - 1, Math.max(Math.abs(size), 0.5))
            })
        }
        const name: HTMLElement = <button className="name"/>
        const browse: HTMLElement = <button className="browse">Sample</button>
        lifecycle.own(ui.tooltip(browse, () => "A sample as the wavetable, chosen here or dropped on the display"))
        const table: HTMLElement = (
            <div className="table">
                <button className="arrow" ariaLabel="Previous wavetable" onclick={() => step(-1)}>{triangle(true)}</button>
                {name}
                <button className="arrow" ariaLabel="Next wavetable" onclick={() => step(1)}>{triangle(false)}</button>
            </div>
        )
        const edit: HTMLElement = <button className="edit" onclick={() => {
            shown.editing = !shown.editing
            refresh()
        }}/>
        const field = fields.string(`${base}.wavetable`), sample = fields.pointer(`${base}.sample`)
        const element: HTMLElement = at(<div className="oscillator">{picture}{table}{browse}{edit}</div>, 4, 81, w, h)
        const current = (): int => Math.max(engine.tables().findIndex(([it]) => it === field.getValue()), 0)
        const hasSample = (): boolean => context.project.audioFile(sample).nonEmpty()
        const take = (table: string): void => context.edit(() => {
            sample.defer()
            field.setValue(table)
            fields.string(`${base}.script`).setValue("")
        })
        const step = (by: int): void => {
            const tables = engine.tables()
            if (tables.length > 0) {take(tables[(current() + by + tables.length) % tables.length][0])}
        }
        const refresh = (): void => {
            const additive = type() === Alias && shown.extras.length > 0 && engine.info(`${base}.p1`)?.text === "Additive"
            if (!additive) {shown.editing = false}
            element.classList.toggle("tables", isTable())
            element.classList.toggle("additive", additive)
            const file = context.project.audioFile(sample)
            const label = file.mapOr(({name}) => name, (engine.tables()[current()]?.[0] ?? "").split("/").at(-1) ?? "")
            name.textContent = label
            name.ariaLabel = `Wavetable: ${label}`
            edit.textContent = shown.editing ? "Close" : "Edit"
            update()
        }
        const frameSizes = (): ReadonlyArray<PluginEditorContext.MenuEntry> => {
            const size = fields.number(`${base}.frameSize`)
            return [["Automatic", 0], ...[7, 8, 9, 10, 11, 12].map(bits => [`${1 << bits} samples`, bits] as const)].map(([label, bits]) =>
                ({label: String(label), checked: size.getValue() === bits, action: () => context.edit(() => size.setValue(Number(bits)))}))
        }
        lifecycle.ownAll(
            ui.menu(name, () => {
                const groups = new Map<string, Array<string>>()
                engine.tables().forEach(([it]) => {
                    const [group, ...rest] = it.split("/")
                    groups.set(group, [...groups.get(group) ?? [], rest.join("/")])
                })
                return [
                    ...[...groups].map(([group, names]) => ({
                        label: group, checked: !hasSample() && field.getValue().startsWith(`${group}/`), children: () => names.map(it =>
                            ({label: it, checked: !hasSample() && field.getValue() === `${group}/${it}`, action: () => take(`${group}/${it}`)}))
                    })),
                    {label: "Frame Size of a Sample", separatorBefore: true, children: frameSizes},
                    {label: "Wavetable Script...", action: () => view.layer.setValue("script")}
                ]
            }),
            sample.subscribe(refresh), context.project.subscribeAudioFile(sample, refresh),
            Events.subscribe(picture, "pointerdown", event => {
                if (!shown.editing || event.button !== 0) {return}
                picture.setPointerCapture(event.pointerId)
                draw(event)
            }),
            Events.subscribe(picture, "pointermove", event => {if (shown.editing && picture.hasPointerCapture(event.pointerId)) {draw(event)}}),
            Events.subscribe(picture, "lostpointercapture", () => context.mark()))
        ui.sampleTarget(sample, {drop: element, browse})
        const draw = (event: PointerEvent): void => {
            const area = picture.getBoundingClientRect(), scale = area.width / w
            const index = Math.floor(((event.clientX - area.left) / scale - 2) / ((w - 4) / shown.extras.length))
            if (index < 0 || index >= shown.extras.length) {return}
            const value = event.metaKey || event.ctrlKey ? 0 : clamp(1 - 2 * ((event.clientY - area.top) / scale - 2) / (h - 16), -1, 1)
            shown.extras[index] = Math.round(value * 1000) / 1000
            context.edit(() => fields.string(`${base}.extra`).setValue(shown.extras.join(" ")), false)
            update()
        }
        const index = (): string => `${sceneIndex()} ${view.osc.getValue()}`
        live(path => path.startsWith(base) || path === "modulation" || path === "a.osc1.type", async () => ({
            wave: await engine.curve(`osc ${index()} ${w}`), extras: await engine.json<Array<number>>(`extras ${index()}`)
        }), answer => {
            Object.assign(shown, answer)
            refresh()
        })
        refresh()
        return element
    }

    const waveshaper = (): HTMLElement => {
        const {x, y} = {x: 386, y: 310}, path = `${view.scene.getValue()}.waveshaper`
        const shown: { curve: Float32Array<ArrayBufferLike> } = {curve: new Float32Array()}
        const words: HTMLElement = <span/>
        const top = 11, left = 1, w = 32, h = 35
        const {element: picture, update} = canvas(0, 0, 34, 47, g => {
            const px = (x: number): number => left + (x + 2) * 0.25 * w, py = (y: number): number => top + (1.3 - y) * 0.4 * h
            g.fillStyle = color("waveshaper.waveform.dots")
            for (let x = 1; x < 6; x++) {for (let y = 0; y < 7; y++) {g.fillRect(px(4 * x / 6 - 2) - 0.5, py(y / 3 - 1) - 0.5, 1, 1)}}
            g.beginPath()
            g.rect(left, top, w, h)
            g.clip()
            g.strokeStyle = color("waveshaper.waveform")
            g.lineWidth = 1
            g.beginPath()
            for (let index = 0; index < shown.curve.length; index += 2) {g.lineTo(px(shown.curve[index]), py(shown.curve[index + 1]))}
            g.stroke()
        })
        const label: HTMLElement = <button className="kind">{words}</button>
        const element: HTMLElement = <div className="waveshaper">{controls.layer(183)}{controls.layer(183, "hover")}{picture}{label}</div>
        controls.valueMenu(label, () => path, ([value]) => controls.set(path, value))
        const refresh = live(changed => changed === path, () => engine.curve(`shaper ${controls.valueOf(path)} 1 0`), curve => {
            shown.curve = curve
            update()
        })
        const speak = (): void => {words.textContent = WaveshaperNames[controls.valueOf(path)]}
        lifecycle.ownAll(parameters.number(path).subscribe(() => {
            speak()
            refresh()
        }), engine.follow(path, parameters.number(path)))
        speak()
        const host = controls.bind(at(element, x, y, 34, 47), parameters.number(path), {flyout: false, guide: {trackLength: 300}})
        controls.withMenu(element, path, false)
        controls.read(element, path)
        controls.keys(element, path, () => 1 / 42)
        element.role = "spinbutton"
        controls.speak(element, path, speak)
        return host
    }

    const lfo = (open: Procedure<string>): HTMLElement => {
        const [w, h] = [288, 84], base = `${view.scene.getValue()}.${lfoPath(view.lfo.getValue())}`
        const index = `${sceneIndex()} ${view.lfo.getValue()}`, voice = view.lfo.getValue() < 6
        const typePath = `${base}.type`, type = (): int => controls.valueOf(typePath)
        const unipolar = parameters.boolean(`${base}.unipolar`)
        const shown: { curve: Float32Array<ArrayBufferLike>, steps: Float32Array<ArrayBufferLike>, sequence?: Sequence, fault: string, label: string, labelAt: [number, number] } =
            {curve: new Float32Array(), steps: new Float32Array(), fault: "", label: "", labelAt: [0, 0]}
        const bpm = context.project.bpm
        const {element: picture, update} = canvas(52, 0, 307, h, g => {
            if (type() === StepSequencer) {sequencer(g)} else {
                g.translate(17, 0)
                waveform(g)
            }
        })
        const waveform = (g: Graphics): void => {
            const px = (x: number): number => x * w, py = (y: number): number => ((1 - y) * 0.4 + 0.1) * h
            const curve = shown.curve
            g.strokeStyle = color("lfo.waveform.center")
            line(g, 0, h / 2, w, h / 2)
            g.strokeStyle = color("lfo.waveform.bounds")
            for (const y of [0.1, 0.9]) {line(g, 0, y * h, w, y * h)}
            g.fillStyle = color("lfo.waveform.dots")
            for (let x = 0; x < 61; x++) {for (let y = 1; y < 8; y++) {if (y !== 4) {g.fillRect(px(x / 60 * 0.99) - 1, (0.1 * y + 0.1) * h - 1, 1, 1)}}}
            const count = (curve.length - 3) / 5
            if (count <= 0) {return}
            const seconds = curve[0]
            const path = (paint: (at: int) => void): void => {
                g.beginPath()
                for (let point = 0; point < count; point++) {paint(point)}
                g.stroke()
            }
            const between = (low: int, high: int) => (point: int): void => {
                const at = 3 + point * 5, up = point % 2 === 0
                g.lineTo(px(point / count), py(curve[at + (up ? low : high)]))
                g.lineTo(px(point / count), py(curve[at + (up ? high : low)]))
            }
            g.lineWidth = 1
            if (curve[1] > 0) {
                g.strokeStyle = color("lfo.waveform.envelope")
                path(point => g.lineTo(px(point / count), py(curve[3 + point * 5 + 2])))
                if (!unipolar.getValue()) {path(point => g.lineTo(px(point / count), py(-curve[3 + point * 5 + 2])))}
            }
            g.font = `8px "${Font}"`
            g.textBaseline = "top"
            if (["rate", "delay", "attack", "hold", "decay", "release"].some(name => engine.index(`${base}.${name}Options`) >= 0 && (fields.number(`${base}.${name}Options`).getValue() & 1) !== 0)) {
                const beat = 60 / bpm.getValue() / seconds, beats = Math.max(Math.ceil(1 / beat), 1)
                let every = 1
                while (beat * 4 * every < 0.04) {every *= 2}
                for (let index = 0; index <= beats; index++) {
                    const x = px(index * beat)
                    if (index % (4 * every) === 0 || beats <= 4) {
                        g.strokeStyle = color("lfo.waveform.ruler.ticks.extended")
                        line(g, x, 0.15 * h, x, 0.85 * h)
                        g.strokeStyle = color(index % 4 === 0 ? "lfo.waveform.ruler.ticks" : "lfo.waveform.ruler.ticks.small")
                        line(g, x, 0.01 * h, x, 0.1 * h)
                        g.fillStyle = color("lfo.waveform.ruler.text")
                        g.fillText(String(index + 1), x + 3, 0)
                    } else if (every === 1) {
                        g.strokeStyle = color("lfo.waveform.ruler.ticks.small")
                        line(g, x, 0.06 * h, x, 0.1 * h, 0.5)
                    }
                }
            }
            if (curve[2] > 0) {
                g.save()
                g.lineWidth = 0.5
                if (curve[2] === 1) {g.setLineDash([4, 2])}
                g.strokeStyle = color(curve[2] === 1 ? "lfo.waveform.wave.ghosted" : "lfo.waveform.wave.deactivated")
                path(between(3, 4))
                g.restore()
            }
            g.strokeStyle = color("lfo.waveform.wave")
            path(between(0, 1))
            const delta = [0.05, 0.1, 0.25, 0.5, 1, 2.5, 5].find(delta => seconds / delta <= 5) ?? 10
            g.fillStyle = color("lfo.waveform.ruler.text")
            g.strokeStyle = color("lfo.waveform.ruler.ticks")
            for (let time = 0; time <= seconds; time += delta) {
                const x = px(time / seconds)
                g.fillText(`${Number.isInteger(time) ? time : time.toFixed(delta < 0.1 ? 2 : 1)} s`, x + 2, 0.91 * h)
                line(g, x, 0.9 * h, x, 0.95 * h)
            }
            if (shown.fault !== "") {
                g.fillStyle = color("lfo.waveform.wave")
                g.font = `bold 9px "${Font}"`
                g.fillText(shown.fault.slice(0, 70), 4, 14)
            }
        }
        // the steps of the original, 18 px each
        const Step = 18, Top = voice ? 9 : 2, Bottom = h - 5
        const sequencer = (g: Graphics): void => {
            const {sequence, steps: wave} = shown
            if (!isDefined(sequence)) {return}
            const {from, to, steps, triggers} = sequence, low = Math.min(from, to), high = Math.max(from, to)
            const height = Bottom - Top, one = unipolar.getValue()
            g.fillStyle = color("lfo.stepseq.button.border")
            g.fillRect(5, 26, 10, 32)
            g.fillStyle = color("lfo.stepseq.button.background")
            g.fillRect(6, 27, 8, 15)
            g.fillRect(6, 43, 8, 14)
            g.fillStyle = color("lfo.stepseq.button.arrow")
            for (const [x0, x1, y] of [[12, 8, 34.5], [8, 12, 50]]) {
                g.beginPath()
                g.moveTo(x0, y - 5)
                g.lineTo(x0, y + 5)
                g.lineTo(x1, y)
                g.fill()
            }
            g.save()
            g.translate(19, 0)
            steps.forEach((value, index) => {
                const x = index * Step, inside = index >= low && index <= high, last = index === 15 ? 1 : 0
                const fill = color(`lfo.stepseq.loop.${inside ? "" : "outside."}step.${index % 4 !== 0 ? "primary" : "secondary"}`)
                const ink = color(inside ? "lfo.stepseq.step.fill" : "lfo.stepseq.step.fill.outside")
                g.fillStyle = color("lfo.stepseq.column.shadow")
                g.fillRect(x, 2, Step, Bottom - 2)
                if (voice) {
                    const width = Step - 1 - last, bit = 1 << index
                    g.fillStyle = (triggers[0] & bit) !== 0 ? ink : fill
                    g.fillRect(x + 1, 3, width, 6)
                    g.fillStyle = ink
                    if ((triggers[1] & bit) !== 0) {g.fillRect(x + 1, 3, width / 2, 6)}
                    if ((triggers[2] & bit) !== 0) {g.fillRect(x + 1 + width / 2, 3, width / 2, 6)}
                }
                g.fillStyle = fill
                g.fillRect(x + 1, Top + 1, Step - 1 - last, height - 2)
                const middle = Top + height / 2
                if (!one) {
                    g.fillStyle = color("lfo.stepseq.column.shadow")
                    g.fillRect(x, middle - 0.5, Step, 1)
                }
                g.fillStyle = ink
                const size = one ? Math.max(value, 0) * height : value * height / 2, zero = one ? Bottom : middle
                g.fillRect(x + 1, zero - Math.max(size, 0), Step - 1, Math.abs(size))
            })
            g.fillStyle = color("lfo.stepseq.loop.markers")
            g.fillRect(from * Step - 1, Bottom, 7, 5)
            g.fillRect((to + 1) * Step - 7, Bottom, 7, 5)
            g.fillRect(from * Step - 0.5, Top, 1, height)
            g.fillRect((to + 1) * Step - 0.5, Top, 1, height)
            if (wave.length > 1) {
                g.beginPath()
                g.rect(0, Top, w, height)
                g.clip()
                const draw = (offset: int, map: (value: number) => number, stroke: string): void => {
                    g.strokeStyle = stroke
                    g.lineWidth = 1
                    g.beginPath()
                    for (let index = 0; index * 2 + 1 < wave.length; index++) {g.lineTo(index / wave[0] * w, Top + (1 - map(wave[1 + index * 2 + offset])) / 2 * height)}
                    g.stroke()
                }
                draw(1, value => value, color("lfo.stepseq.envelope"))
                if (!one) {draw(1, value => -value, color("lfo.stepseq.envelope"))}
                draw(0, value => one ? value * 2 - 1 : value, color("lfo.stepseq.wave"))
            }
            g.restore()
            if (shown.label !== "") {
                g.font = `8px "${Font}"`
                const width = g.measureText(shown.label).width + 6
                const [x, y] = [19 + shown.labelAt[0] - (shown.labelAt[0] > w / 2 ? width + Step : 0), clamp(shown.labelAt[1] - 12, 2, h - 14)]
                g.fillStyle = color("lfo.stepseq.popup.border")
                g.fillRect(x, y, width, 12)
                g.fillStyle = color("lfo.stepseq.popup.background")
                g.fillRect(x + 1, y + 1, width - 2, 10)
                g.fillStyle = color("lfo.stepseq.popup.text")
                g.textBaseline = "middle"
                g.fillText(shown.label, x + 3, y + 6.5)
            }
        }
        // writes the sequence with something changed
        const write = (change: Partial<Sequence>, mark: boolean): void => {
            if (!isDefined(shown.sequence)) {return}
            const next = {...shown.sequence, ...change}
            shown.sequence = next
            update()
            engine.json<Sequence>(`sequence ${index} ${next.from} ${next.to} ${next.shuffle} ${next.triggers.join(" ")} ${next.steps.join(" ")}`)
                .then(({text}) => context.edit(() => fields.string(`${base}.steps`).setValue(text), mark), () => {})
        }
        const turn = <T, >(list: ReadonlyArray<T>, by: int): ReadonlyArray<T> => list.map((_, index) => list[(index + by + 16) % 16])
        const shift = (by: int): void => {
            if (!isDefined(shown.sequence)) {return}
            const {steps, triggers} = shown.sequence
            write({
                steps: turn(steps, by), triggers: triggers.map(mask =>
                    turn(Array.from({length: 16}, (_, index) => mask >> index & 1), by).reduce((sum, bit, index) => sum | bit << index, 0))
            }, true)
        }
        const drag = {mode: "", trigger: 0, at: -1}
        const locate = (event: PointerEvent | WheelEvent): readonly [x: number, y: number, step: int] => {
            const area = picture.getBoundingClientRect(), scale = area.width / 307
            const x = (event.clientX - area.left) / scale - 19, y = (event.clientY - area.top) / scale
            return [x, y, clamp(Math.floor(x / Step), 0, 15)]
        }
        const pick = (step: int, value: number, text: string = ""): void => {
            if (!isDefined(shown.sequence)) {return}
            const limited = clamp(value, unipolar.getValue() ? 0 : -1, 1)
            shown.label = text === "" ? `${(limited * 100).toFixed(2)} %` : text
            shown.labelAt = [(step + 1) * Step, unipolar.getValue() ? Bottom - limited * (Bottom - Top) : Top + (1 - limited) / 2 * (Bottom - Top)]
            write({steps: shown.sequence.steps.map((it, index) => index === step ? limited : it)}, false)
        }
        const act = (event: PointerEvent): void => {
            const [, y, step] = locate(event), {sequence} = shown
            if (!isDefined(sequence)) {return}
            if (drag.mode === "value") {
                const part = 1 - (y - Top) / (Bottom - Top), value = unipolar.getValue() ? part : part * 2 - 1
                pick(step, event.metaKey || event.ctrlKey ? 0 : event.shiftKey ? Math.round(value * 12) / 12 : value)
            } else if (drag.mode === "trigger") {
                const bit = 1 << step
                write({triggers: sequence.triggers.map((mask, index) => drag.trigger === index + 1 ? mask | bit : mask & ~bit)}, false)
            } else if (drag.mode === "from") {write({from: step}, false)} else if (drag.mode === "to") {write({to: step}, false)}
        }
        const icons: HTMLElement = controls.choices("lfo.shape", typePath, false, {rows: 5, columns: 2, w: 50, h: 76})
        const element: HTMLElement = at(<div className="lfo">{at(icons, 0, 4, 50, 76)}{picture}</div>, place("lfo.shape").x, place("lfo.shape").y, 359, h)
        picture.ariaLabel = "The curve of the LFO"
        lifecycle.ownAll(
            Events.subscribe(picture, "pointerdown", event => {
                if (event.button !== 0) {return}
                if (type() === Mseg || type() === Formula) {
                    open(type() === Mseg ? "mseg" : "formula")
                    return
                }
                const {sequence} = shown
                if (type() !== StepSequencer || !isDefined(sequence)) {return}
                const [x, y, step] = locate(event)
                if (x < -4) {
                    if (y > 26 && y < 58) {shift(y < 42 ? 1 : -1)}
                    return
                }
                if (y >= Bottom) {drag.mode = Math.abs(x - sequence.from * Step) <= Math.abs(x - (sequence.to + 1) * Step) ? "from" : "to"}
                else if (voice && y < Top) {
                    drag.mode = "trigger"
                    const now = sequence.triggers.findIndex(mask => (mask >> step & 1) !== 0) + 1
                    drag.trigger = event.shiftKey ? now === 2 ? 3 : 2 : now > 0 ? 0 : 1
                } else {drag.mode = "value"}
                picture.setPointerCapture(event.pointerId)
                act(event)
            }),
            Events.subscribe(picture, "pointermove", event => {if (drag.mode !== "") {act(event)}}),
            Events.subscribe(picture, "lostpointercapture", () => {
                drag.mode = ""
                shown.label = ""
                update()
                context.mark()
            }),
            Events.subscribe(picture, "wheel", event => {
                if (type() !== StepSequencer || !isDefined(shown.sequence)) {return}
                event.preventDefault()
                const [, , step] = locate(event)
                pick(step, shown.sequence.steps[step] - Math.sign(event.deltaY) * (event.shiftKey ? 0.005 : 0.05))
                shown.label = ""
                context.mark()
            }),
            ui.contextMenu(picture, () => type() === StepSequencer ? [
                {label: "Set All Steps to 0", action: () => write({steps: new Array(16).fill(0)}, true)},
                {label: "Randomize", action: () => write({steps: Array.from({length: 16}, () => Math.round((unipolar.getValue() ? Math.random() : Math.random() * 2 - 1) * 1000) / 1000)}, true)},
                {label: "Shift Left", separatorBefore: true, action: () => shift(1)}, {label: "Shift Right", action: () => shift(-1)}
            ] : type() === Mseg ? [{label: "Open the MSEG Editor", action: () => open("mseg")}]
                : type() === Formula ? [{label: "Open the Formula Editor", action: () => open("formula")}] : []),
            unipolar.subscribe(update))
        const run = live(path => path.startsWith(`${base}.`), async () => {
            if (type() === StepSequencer) {
                const steps = await engine.curve(`steps ${index}`)
                return {steps, ...drag.mode === "" ? {sequence: await engine.json<Sequence>(`sequence ${index}`)} : {}}
            }
            const curve = await engine.curve(`lfo ${index} ${w} ${view.output.getValue()}`)
            return {curve, fault: type() === Formula ? await engine.text("fault") : ""}
        }, answer => {
            Object.assign(shown, answer)
            picture.style.cursor = type() === Mseg || type() === Formula ? "pointer" : "default"
            update()
        })
        lifecycle.ownAll(bpm.catchupAndSubscribe(owner => {engine.whenReady(() => {engine.text(`tempo ${owner.getValue()}`).then(run, () => {})})}), view.output.subscribe(run))
        return element
    }

    const meter = (): HTMLElement => {
        const [w, h] = [123, 13], cover = [<b/>, <b/>] as ReadonlyArray<HTMLElement>
        const bars = controls.layer(181)
        controls.offset(bars, 0, -h)
        const width = (peak: number): number => Math.cbrt(clamp(0.5 * peak, 0, 1)) * w
        lifecycle.own(view.peaks.catchupAndSubscribe(owner => owner.getValue().forEach((peak, index) => {cover[index].style.left = `${clamp(width(peak), 2, w - 2)}px`})))
        return at(<div className="meter" ariaHidden="true">{bars}{cover}</div>, place("controls.vu_meter").x, place("controls.vu_meter").y, w, h)
    }
    return {canvas, live, oscillator, waveshaper, lfo, meter}
}

export const triangle = (left: boolean): HTMLElement => {
    const element: HTMLElement = <span/>
    element.innerHTML = `<svg width="12" height="11" viewBox="0 0 12 11"><path d="${left ? "M10 2V9L2 5.5Z" : "M2 2V9L10 5.5Z"}" fill="currentColor"/></svg>`
    return element
}
