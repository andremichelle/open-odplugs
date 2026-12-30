import {createElement} from "@opendaw/lib-jsx"
import {Events} from "@opendaw/lib-dom"
import {clamp, int, isDefined} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {color, Font, place} from "./skin"
import {lfoPath, Routing, sourceOf} from "./routing"
import {Controls} from "./controls"
import {Displays, line} from "./displays"
import {View} from "./view"

type MenuEntry = PluginEditorContext.MenuEntry
type Graphics = CanvasRenderingContext2D
type Segment = readonly [start: number, duration: number, type: int, from: number, to: number, x: number, y: number, flags: int]
type Envelope = {
    readonly text: string | null, readonly total: number, readonly edit: int, readonly loop: int, readonly ends: int, readonly from: int, readonly to: int
    readonly snap: readonly [number, number, number, number], readonly segments: ReadonlyArray<Segment>, readonly curve: ReadonlyArray<number>, readonly deformed: ReadonlyArray<number>
}
type Tuning = {
    readonly error?: string, readonly name: string, readonly tones: ReadonlyArray<readonly [string, number]>, readonly standard: boolean
    readonly scale: string, readonly mapping: string, readonly keys: ReadonlyArray<readonly [number, number]>
}
const SegmentTypes: ReadonlyArray<readonly [int, string]> = [
    [9, "Hold"], [1, "Linear"], [2, "Bezier"], [3, "S-Curve"], [12, "Bump"], [4, "Sine"], [10, "Sawtooth"], [8, "Triangle"], [7, "Square"], [5, "Stairs"], [13, "Smooth Stairs"], [6, "Brownian Bridge"]
]
const Hold = 9, Bezier = 2

// The editors of the original that lie over the panel. One is open at a time
export const Overlays = (context: PluginEditorContext, view: View, controls: Controls, displays: Displays, name: string): ReadonlyArray<HTMLElement> => {
    const {lifecycle, fields, ui, services} = context
    const {engine} = view
    const close = (): void => view.layer.setValue("")
    const frame = (id: string, title: string, ...content: ReadonlyArray<HTMLElement>): ReadonlyArray<HTMLElement> => {
        const {x, y, w, h} = place(id)
        const element: HTMLElement = (
            <div className="overlay">
                <header><h3>{title}</h3><button ariaLabel="Close" onclick={close}>✕</button></header>
                <div className="content">{content}</div>
            </div>
        )
        element.role = "dialog"
        element.ariaLabel = title
        element.tabIndex = -1
        lifecycle.own(Events.subscribe(element, "keydown", event => {
            if (event.key !== "Escape") {return}
            event.preventDefault()
            close()
        }))
        return [controls.at(element, x, y, w, h)]
    }
    const tabs = (names: ReadonlyArray<string>, get: () => int, put: (index: int) => void): { element: HTMLElement, update: () => void } => {
        const cells = names.map((label, index): HTMLElement => <button role="radio" onclick={() => put(index)}>{label}</button>)
        const update = (): void => cells.forEach((cell, index) => {
            cell.classList.toggle("on", index === get())
            cell.ariaChecked = String(index === get())
        })
        update()
        return {element: <div className="tabs" role="radiogroup">{cells}</div>, update}
    }
    const target = `${view.scene.getValue()}.${lfoPath(view.lfo.getValue())}`
    const index = `${view.scene.getValue() === "a" ? 0 : 1} ${view.lfo.getValue()}`

    const list = (): ReadonlyArray<HTMLElement> => {
        const order = {byTarget: false}, rows: HTMLElement = <div className="rows"/>
        const empty = "Nothing is modulated yet. Click a source below, click it again, then drag the green handles of the sliders."
        const row = (routing: Routing): HTMLElement => {
            const path = engine.pathOf(routing.target) ?? "", info = engine.info(path), range = info?.range ?? 1
            const depth: HTMLElement = <span className="amount"/>, bar: HTMLElement = <b/>, track: HTMLElement = <div className="depth"><i/>{bar}</div>
            const part = clamp(routing.depth / range, -1, 1)
            bar.style.left = `${50 + Math.min(part, 0) * 50}%`
            bar.style.width = `${Math.abs(part) * 50}%`
            const drag = {at: 0, part}
            engine.json<{ text: string }>(`depth ${engine.index(path)} ${routing.depth} ${view.isBipolar(routing.source) ? 1 : 0}`).then(({text}) => {depth.textContent = text}, () => {})
            Events.subscribe(track, "pointerdown", event => {
                track.setPointerCapture(event.pointerId)
                Object.assign(drag, {at: event.clientX, part})
                state.held = true
            })
            Events.subscribe(track, "pointermove", event => {
                if (!track.hasPointerCapture(event.pointerId)) {return}
                drag.part = clamp(part + (event.clientX - drag.at) / track.getBoundingClientRect().width * 2, -1, 1)
                bar.style.left = `${50 + Math.min(drag.part, 0) * 50}%`
                bar.style.width = `${Math.abs(drag.part) * 50}%`
                view.change({...routing, depth: drag.part === 0 ? range * 1e-6 : drag.part * range}, false)
            })
            Events.subscribe(track, "lostpointercapture", () => {
                state.held = false
                context.mark()
                paint()
            })
            Events.subscribe(track, "dblclick", () => controls.typeDepth(path, routing, track))
            return (
                <div className={routing.muted ? "row muted" : "row"}>
                    <span>{controls.routingLabel({...routing, muted: false})}{routing.sceneB ? " (B)" : ""}</span><span>{info?.fullName ?? routing.target}</span>{track}{depth}
                    <button ariaLabel={routing.muted ? "Unmute" : "Mute"} onclick={() => view.change({...routing, muted: !routing.muted})}>M</button>
                    <button ariaLabel="Remove" onclick={() => view.change({...routing, depth: 0})}>✕</button>
                </div>
            )
        }
        const state = {held: false}
        const paint = (): void => {
            if (state.held) {return}
            const place = ({source, target}: Routing): number => order.byTarget ? engine.index(engine.pathOf(target) ?? "") : sourceOf(source)?.id ?? 0
            const sorted = [...view.routings.getValue()].sort((a, b) => place(a) - place(b))
            rows.replaceChildren(...sorted.length === 0 ? [<p>{empty}</p>] : sorted.map(row))
            sort.update()
        }
        const sort = tabs(["By Source", "By Target"], () => order.byTarget ? 1 : 0, index => {
            order.byTarget = index === 1
            paint()
        })
        lifecycle.own(view.routings.subscribe(paint))
        engine.whenReady(paint)
        return frame("modlist.window", "Modulation List", <div className="bar">{sort.element}</div>, rows)
    }

    const waveshaper = (): ReadonlyArray<HTMLElement> => {
        const [w, h] = [300, 140], path = `${view.scene.getValue()}.waveshaper`, drive = `${view.scene.getValue()}.waveshaperDrive`
        const shown = {curve: new Float32Array() as Float32Array, wave: true}
        const {element, update} = displays.canvas(0, 0, w, h, g => {
            const curve = shown.curve
            g.fillStyle = color("waveshaper.preview.background")
            g.fillRect(0, 0, w, h)
            const py = (y: number): number => h / 2 - clamp(y, -1.6, 1.6) / 1.6 * (h / 2 - 8)
            g.strokeStyle = color("osc.line.bounds")
            for (const y of [-1, 1]) {line(g, 8, py(y), w - 8, py(y))}
            g.strokeStyle = color("osc.line.center")
            line(g, 8, py(0), w - 8, py(0))
            const count = curve.length / 2
            const trace = (offset: int, stroke: string, width: number): void => {
                g.strokeStyle = stroke
                g.lineWidth = width
                g.beginPath()
                for (let index = 0; index < count; index++) {g.lineTo(8 + index / (count - 1) * (w - 16), py(curve[index * 2 + offset]))}
                g.stroke()
            }
            if (shown.wave) {trace(0, color("osc.line.center"), 1.3)}
            trace(1, color("osc.waveform"), 1.3)
        })
        const run = displays.live(changed => changed === path || changed === drive, () =>
            engine.curve(`shaper ${controls.valueOf(path)} ${Math.pow(10, context.parameters.number(drive).getControlledValue() / 20)} ${shown.wave ? 1 : 0}`), curve => {
            shown.curve = curve
            update()
        })
        const kind = tabs(["Wave", "Transfer"], () => shown.wave ? 0 : 1, index => {
            shown.wave = index === 0
            kind.update()
            run()
        })
        element.classList.add("fill")
        return frame("filter.waveshaper_analysis.window", "Waveshaper Analysis", element, <div className="float">{kind.element}</div>)
    }

    const filter = (): ReadonlyArray<HTMLElement> => {
        const [w, h] = [450, 192], state = {which: 1, curve: new Float32Array() as Float32Array}
        const base = (): string => `${view.scene.getValue()}.filter${state.which}`
        const [low, high, top, bottom] = [20, 20000, 24, -60]
        const px = (hz: number): number => 34 + Math.log(hz / low) / Math.log(high / low) * (w - 44), py = (db: number): number => 10 + (top - db) / (top - bottom) * (h - 30)
        const {element, update} = displays.canvas(0, 0, w, h, g => {
            g.fillStyle = color("waveshaper.preview.background")
            g.fillRect(0, 0, w, h)
            g.font = `8px "${Font}"`
            g.textBaseline = "middle"
            g.fillStyle = color("msegeditor.axis.text")
            g.strokeStyle = color("osc.line.bounds")
            for (let db = bottom; db <= top; db += 12) {
                line(g, px(low), py(db), px(high), py(db), db === 0 ? 1 : 0.5)
                g.textAlign = "right"
                g.fillText(`${db}`, 30, py(db))
            }
            for (const hz of [50, 100, 200, 500, 1000, 2000, 5000, 10000]) {
                line(g, px(hz), py(top), px(hz), py(bottom), 0.5)
                g.textAlign = "center"
                g.fillText(hz < 1000 ? `${hz} Hz` : `${hz / 1000} kHz`, px(hz), h - 9)
            }
            g.save()
            g.beginPath()
            g.rect(px(low), py(top), px(high) - px(low), py(bottom) - py(top))
            g.clip()
            g.strokeStyle = color("osc.waveform")
            g.lineWidth = 1.5
            g.beginPath()
            for (let index = 0; index < state.curve.length; index += 2) {g.lineTo(px(Math.max(state.curve[index], 1)), py(state.curve[index + 1]))}
            g.stroke()
            g.restore()
        })
        const semitones = (): number => {
            const hz = context.parameters.number(`${base()}.cutoff`).getControlledValue()
            return 12 * Math.log2(hz / 440)
        }
        const resonance = (): number => clamp(context.parameters.number(`${base()}.resonance`).getControlledUnitValue(), 0, 1)
        const run = displays.live(path => path.startsWith(`${base()}.`), () =>
            engine.curve(`filter ${controls.valueOf(`${base()}.type`)} ${controls.valueOf(`${base()}.subtype`)} ${semitones()} ${resonance()} 0`), curve => {
            state.curve = curve
            update()
        })
        const which = tabs(["Filter 1", "Filter 2"], () => state.which - 1, index => {
            state.which = index + 1
            which.update()
            run()
        })
        element.classList.add("fill")
        // the curve is a handle for the cutoff and the resonance
        const move = (event: PointerEvent): void => {
            const area = element.getBoundingClientRect(), scale = area.width / w
            const hz = low * Math.pow(high / low, clamp(((event.clientX - area.left) / scale - 34) / (w - 44), 0, 1))
            context.edit(() => {
                fields.number(`${base()}.cutoff`).setValue(clamp(hz, 13.75, 25087))
                context.parameters.number(`${base()}.resonance`).setUnitValue(clamp(1 - ((event.clientY - area.top) / scale - 10) / (h - 30), 0, 1))
            }, false)
        }
        lifecycle.ownAll(Events.subscribe(element, "pointerdown", event => {
            element.setPointerCapture(event.pointerId)
            move(event)
        }), Events.subscribe(element, "pointermove", event => {if (element.hasPointerCapture(event.pointerId)) {move(event)}}),
            Events.subscribe(element, "lostpointercapture", () => context.mark()))
        return frame("filter.filter_analysis.window", "Filter Analysis", element, <div className="float">{which.element}</div>)
    }

    // a text with its own undo that is taken over with a button or the shortcut
    const code = (value: string, apply: (text: string) => void): { area: HTMLTextAreaElement, element: HTMLElement } => {
        const area = <textarea spellcheck={false}/> as unknown as HTMLTextAreaElement
        const colors: HTMLElement = <pre ariaHidden="true"/>, element: HTMLElement = <div className="code">{colors}{area}</div>
        const paint = (): void => {
            const token = /(--[^\n]*)|("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*')|\b(and|break|do|else|elseif|end|false|for|function|if|in|local|nil|not|or|repeat|return|then|true|until|while)\b|(\b\d[\w.]*)|([()[\]{}])/g
            const kinds = ["comment", "string", "keyword", "number", "bracket"], text = area.value
            const pieces: Array<Node> = []
            let at = 0
            for (const match of text.matchAll(token)) {
                pieces.push(document.createTextNode(text.slice(at, match.index)))
                const kind = kinds[match.slice(1).findIndex(isDefined)]
                const span: HTMLElement = <span>{match[0]}</span>
                span.style.color = color(`formulaeditor.lua.${kind}`)
                pieces.push(span)
                at = match.index + match[0].length
            }
            colors.replaceChildren(...pieces, document.createTextNode(`${text.slice(at)}\n`))
        }
        area.value = value
        paint()
        lifecycle.ownAll(Events.subscribe(area, "input", paint), Events.subscribe(area, "scroll", () => {
            colors.scrollTop = area.scrollTop
            colors.scrollLeft = area.scrollLeft
        }), Events.subscribe(area, "keydown", event => {
            if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
                event.preventDefault()
                apply(area.value)
            } else if (event.key === "Tab") {
                event.preventDefault()
                area.setRangeText("    ", area.selectionStart, area.selectionEnd, "end")
                paint()
            }
            event.stopPropagation()
        }))
        return {area, element}
    }

    const formula = (): ReadonlyArray<HTMLElement> => {
        const field = fields.string(`${target}.formula`)
        const status: HTMLElement = <span className="status"/>
        const apply = (text: string): void => {
            context.edit(() => {
                field.setValue(text)
                if (controls.valueOf(`${target}.type`) !== 9) {fields.number(`${target}.type`).setValue(9)}
            })
            status.textContent = "Applied"
        }
        const {area, element} = code("", apply)
        const load = (): void => {engine.text(`formula ${index}`).then(text => {
            area.value = text
            area.dispatchEvent(new Event("input"))
        }, () => {})}
        engine.whenReady(load)
        displays.live(path => path.startsWith(`${target}.`), async () => {
            await engine.curve(`lfo ${index} 64 0`)
            return engine.text("fault")
        }, fault => {if (fault !== "") {status.textContent = fault}})
        return frame("formulaeditor.window", `Formula Editor - ${sourceOf(view.lfo.getValue() < 6 ? `vlfo_${view.lfo.getValue() + 1}` : `slfo_${view.lfo.getValue() - 5}`)?.name}`, element,
            <div className="bar">{status}<button onclick={load}>Revert</button><button onclick={() => apply(area.value)}>Apply</button></div>)
    }

    const script = (): ReadonlyArray<HTMLElement> => {
        const base = view.oscPath(), field = fields.string(`${base}.script`)
        const frames = fields.number(`${base}.scriptFrames`), size = fields.number(`${base}.scriptSize`)
        const status: HTMLElement = <span className="status"/>
        const apply = (text: string): void => {
            context.edit(() => field.setValue(text))
            engine.text(`table ${frames.getValue()} ${size.getValue()} ${text}`).then(answer => {status.textContent = answer.startsWith("!") ? answer.slice(1) : status.textContent}, () => {})
        }
        const {area, element} = code(field.getValue(), apply)
        const show = (text: string): void => {
            area.value = text
            area.dispatchEvent(new Event("input"))
        }
        if (field.getValue() === "") {engine.whenReady(() => {engine.text("script").then(show, () => {})})}
        const number = (label: string, value: () => string, change: (text: string) => void): HTMLElement => {
            const button: HTMLElement = <button className="field">{`${label}: ${value()}`}</button>
            lifecycle.own(Events.subscribe(button, "click", () => {ui.floatingInput(button, value(), {numeric: true}).then(text => {
                change(text)
                button.textContent = `${label}: ${value()}`
            }, () => {})}))
            return button
        }
        const kind = fields.number(`${base}.type`)
        return frame("wtseditor.window", `Wavetable Script Editor - Osc ${view.osc.getValue() + 1}`, element, <div className="bar">{status}
            {number("Frames", () => String(frames.getValue()), text => context.edit(() => frames.setValue(clamp(Math.round(Number(text) || 10), 1, 256))))}
            {number("Samples", () => String(16 << size.getValue()), text => context.edit(() => size.setValue(clamp(Math.round(Math.log2((Number(text) || 512) / 16)), 1, 8))))}
            <button onclick={() => {
                context.edit(() => field.setValue(""))
                engine.text("script").then(show, () => {})
            }}>Remove</button>
            <button onclick={() => {
                if (![2, 7].includes(kind.getValue())) {status.textContent = "Choose the oscillator type Wavetable or Window to hear it"}
                apply(area.value)
            }}>Generate</button></div>)
    }

    const tuning = (): ReadonlyArray<HTMLElement> => {
        const scale = fields.string("scale"), mapping = fields.string("keyboardMapping")
        const status: HTMLElement = <span className="status"/>, title: HTMLElement = <strong/>, tones: HTMLElement = <div className="tones"/>
        const area = <textarea spellcheck={false}/> as unknown as HTMLTextAreaElement
        const state = {tab: 0, data: undefined as Tuning | undefined}
        const [w, h] = [420, 420]
        const {element: dial, update} = displays.canvas(0, 0, w, h, g => {
            const {data} = state
            g.fillStyle = color("tuningeditor.radial.background")
            g.fillRect(0, 0, w, h)
            if (!isDefined(data) || data.tones.length === 0) {return}
            const octave = data.tones.at(-1)?.[1] ?? 1200, r = 140
            g.strokeStyle = color("tuningeditor.radial.tonelabel")
            g.beginPath()
            g.arc(w / 2, h / 2, r, 0, 2 * Math.PI)
            g.stroke()
            g.font = `10px "${Font}"`
            g.textAlign = "center"
            g.textBaseline = "middle"
            data.tones.forEach(([, cents], index) => {
                const angle = cents / octave * 2 * Math.PI - Math.PI / 2, [x, y] = [Math.cos(angle), Math.sin(angle)]
                const even = (index + 1) / data.tones.length * 2 * Math.PI - Math.PI / 2
                g.strokeStyle = color("osc.line.bounds")
                line(g, w / 2, h / 2, w / 2 + Math.cos(even) * r, h / 2 + Math.sin(even) * r, 0.5)
                g.strokeStyle = color("tuningeditor.radial.knob.played")
                line(g, w / 2, h / 2, w / 2 + x * r, h / 2 + y * r)
                g.fillStyle = color("tuningeditor.radial.knob.fill")
                g.strokeStyle = color("tuningeditor.radial.knob.border")
                g.beginPath()
                g.arc(w / 2 + x * r, h / 2 + y * r, data.tones.length > 40 ? 3 : 7, 0, 2 * Math.PI)
                g.fill()
                g.stroke()
                if (data.tones.length <= 40) {
                    g.fillStyle = color("tuningeditor.radial.tonelabel.text")
                    g.fillText(String((index + 1) % data.tones.length), w / 2 + x * (r + 22), h / 2 + y * (r + 22))
                }
            })
        })
        const show = (): void => {
            const {data} = state
            if (!isDefined(data)) {return}
            title.textContent = data.name
            if (document.activeElement !== area) {area.value = state.tab === 0 ? data.scale : data.mapping}
            tones.replaceChildren(...data.tones.map(([, cents], index) => <div><b>{String(index + 1)}</b><span>{cents.toFixed(3)}</span></div>))
            tab.update()
            update()
        }
        const load = (): void => {engine.json<Tuning>("tuning get").then(data => {
            state.data = data
            show()
        }, () => {})}
        const apply = (text: string, which: int = state.tab): void => {
            engine.json<Tuning>(`tuning ${which === 0 ? "scale" : "keys"} ${text}`).then(data => {
                if (isDefined(data.error)) {
                    status.textContent = data.error
                    return
                }
                status.textContent = ""
                context.edit(() => (which === 0 ? scale : mapping).setValue(text))
            }, () => {})
        }
        const tab = tabs(["Scale (.scl)", "Keyboard (.kbm)"], () => state.tab, index => {
            state.tab = index
            area.blur()
            show()
        })
        const open = async (): Promise<void> => {
            const [file] = await services.openFiles({types: [{description: "Tuning", accept: {"text/plain": [".scl", ".kbm"]}}]})
            if (isDefined(file)) {apply(await file.text(), file.name.toLowerCase().endsWith(".kbm") ? 1 : 0)}
        }
        lifecycle.ownAll(engine.subscribe(changed => {if (changed.has("scale") || changed.has("keyboardMapping")) {load()}}),
            Events.subscribe(area, "keydown", event => event.stopPropagation()))
        engine.whenReady(load)
        return frame("tuningeditor.window", "Tuning Editor", <div className="tuning">{dial}
            <div className="column">{title}{tones}{tab.element}{area}</div></div>, <div className="bar">{status}
            <button onclick={() => {open().catch(() => {})}}>Open File...</button>
            <button onclick={() => context.edit(() => {
                scale.setValue("")
                mapping.setValue("")
            })}>Standard Tuning</button>
            <button onclick={() => apply(area.value)}>Apply</button></div>)
    }

    const mseg = (): ReadonlyArray<HTMLElement> => {
        const [w, h] = [750, 292], [left, right, top, bottom] = [36, w - 12, 12, h - 24]
        const field = fields.string(`${target}.mseg`)
        const state: { data?: Envelope, busy: boolean, next?: string, mode: int, hover: string } = {busy: false, mode: 0, hover: ""}
        const px = (time: number): number => left + time / (state.data?.total ?? 1) * (right - left), py = (value: number): number => top + (1 - value) / 2 * (bottom - top)
        const middle = ([start, duration, type, , , x]: Segment): number => start + duration * (type === Bezier ? x : 0.5)
        const heightAt = (time: number): number => {
            const curve = state.data?.curve ?? [0]
            return curve[clamp(Math.round(time / (state.data?.total ?? 1) * (curve.length - 1)), 0, curve.length - 1)]
        }
        const {element, update} = displays.canvas(0, 0, w, h, g => {
            const {data} = state
            g.fillStyle = color("msegeditor.background")
            g.fillRect(0, 0, w, h)
            if (!isDefined(data)) {return}
            const [now, , stepX, stepY] = data.snap
            if (data.loop !== 1 && data.segments.length > 0) {
                const [from, to] = [data.segments[Math.max(data.from, 0)], data.segments[data.to < 0 ? data.segments.length - 1 : data.to]]
                if (isDefined(from) && isDefined(to)) {
                    g.fillStyle = color("msegeditor.loop.region.fill")
                    g.fillRect(px(from[0]), top, px(to[0] + to[1]) - px(from[0]), bottom - top)
                    g.fillStyle = color("msegeditor.loop.marker")
                    g.fillRect(px(from[0]), bottom, 8, 8)
                    g.fillRect(px(to[0] + to[1]) - 8, bottom, 8, 8)
                }
            }
            g.font = `9px "${Font}"`
            g.textBaseline = "middle"
            g.textAlign = "center"
            const every = data.total <= 1 ? 0.25 : data.total <= 8 ? 1 : Math.pow(2, Math.ceil(Math.log2(data.total / 8)))
            const fine = now > 0 ? now : stepX
            if (data.total / fine < 200) {
                g.strokeStyle = color("msegeditor.grid.secondary.vertical")
                for (let time = 0; time <= data.total + 1e-6; time += fine) {line(g, px(time), top, px(time), bottom)}
            }
            for (let time = 0; time <= data.total + 1e-6; time += every) {
                g.strokeStyle = color("msegeditor.grid.secondary.horizontal")
                line(g, px(time), top, px(time), bottom)
                g.fillStyle = color("msegeditor.axis.text")
                g.fillText(time.toFixed(every < 1 ? 2 : 0), px(time), bottom + 14)
            }
            g.textAlign = "right"
            for (let value = -1; value <= 1 + 1e-6; value += Math.max(stepY, 0.1)) {
                g.strokeStyle = color(Math.abs(value) < 1e-6 ? "msegeditor.grid.primary" : "msegeditor.grid.secondary.horizontal")
                line(g, left, py(value), right, py(value))
            }
            g.fillStyle = color("msegeditor.axis.text")
            for (const value of [-1, -0.5, 0, 0.5, 1]) {g.fillText(value.toFixed(1), left - 6, py(value))}
            const trace = (curve: ReadonlyArray<number>): void => {
                g.beginPath()
                curve.forEach((value, index) => g.lineTo(left + index / (curve.length - 1) * (right - left), py(value)))
            }
            trace(data.curve)
            g.lineTo(right, py(0))
            g.lineTo(left, py(0))
            const fill = g.createLinearGradient(0, top, 0, bottom)
            fill.addColorStop(0, color("msegeditor.fill.gradient.start"))
            fill.addColorStop(0.5, color("msegeditor.fill.gradient.end"))
            fill.addColorStop(1, color("msegeditor.fill.gradient.start"))
            g.fillStyle = fill
            g.fill()
            if (data.deformed.length > 0) {
                trace(data.deformed)
                g.strokeStyle = color("msegeditor.curve.deformed")
                g.lineWidth = 1
                g.stroke()
            }
            trace(data.curve)
            g.strokeStyle = color("msegeditor.curve")
            g.lineWidth = 1.5
            g.stroke()
            handles().forEach(([x, y, id]) => {
                const control = id.startsWith("c")
                g.fillStyle = color(state.hover === id ? "msegeditor.curve" : "msegeditor.curve.highlight")
                g.strokeStyle = color("msegeditor.background")
                g.beginPath()
                g.arc(x, y, control ? 3.5 : 5, 0, 2 * Math.PI)
                g.fill()
                g.stroke()
            })
        })
        // the points between the segments and the handles of the curves
        const handles = (): ReadonlyArray<readonly [x: number, y: number, id: string]> => (state.data?.segments ?? []).flatMap((segment, index) => {
            const [start, duration, type, from, to] = segment, list = state.data?.segments ?? []
            const last = index === list.length - 1
            return [
                [px(start), py(from), `p${index}`], ...type === Hold ? [] : [[px(middle(segment)), py(heightAt(middle(segment))), `c${index}`]],
                ...last ? [[px(start + duration), py(to), `p${index + 1}`]] : []
            ] as unknown as ReadonlyArray<readonly [number, number, string]>
        })
        const load = async (): Promise<void> => {
            state.data = await engine.json<Envelope>(`envelope ${index} get`)
            update()
            refresh()
        }
        // one change at a time, of a drag the newest
        const act = async (operation: string, mark: boolean = true): Promise<void> => {
            if (state.busy) {
                state.next = operation
                return
            }
            state.busy = true
            try {
                const answer = await engine.json<Envelope>(`envelope ${index} ${operation}`)
                const {text} = answer
                if (text !== null) {
                    state.data = answer
                    context.edit(() => {
                        field.setValue(text)
                        if (controls.valueOf(`${target}.type`) !== 8) {fields.number(`${target}.type`).setValue(8)}
                    }, mark)
                    await engine.sync()
                    update()
                    refresh()
                }
            } catch (_) {/* the engine starts again */}
            state.busy = false
            const next = state.next
            state.next = undefined
            if (isDefined(next)) {await act(next, mark)}
        }
        const snapped = (value: number, step: number, off: boolean): number => step > 0 && !off ? Math.round(value / step) * step : value
        const locate = (event: MouseEvent): readonly [time: number, value: number, x: number, y: number] => {
            const area = element.getBoundingClientRect(), scale = area.width / w, x = (event.clientX - area.left) / scale, y = (event.clientY - area.top) / scale
            return [clamp((x - left) / (right - left), 0, 1) * (state.data?.total ?? 1), clamp(1 - 2 * (y - top) / (bottom - top), -1, 1), x, y]
        }
        const hit = (x: number, y: number): string => {
            const near = handles().map(([hx, hy, id]) => [Math.hypot(hx - x, hy - y), id] as const).sort((a, b) => a[0] - b[0])[0]
            return isDefined(near) && near[0] < 9 ? near[1] : ""
        }
        const segmentAt = (time: number): int => {
            const index = (state.data?.segments ?? []).findIndex(([start, duration]) => time >= start && time < start + duration)
            return index < 0 ? Math.max((state.data?.segments.length ?? 1) - 1, 0) : index
        }
        const drag = {id: "", time: 0, value: 0, across: 0, height: 0}
        lifecycle.ownAll(
            Events.subscribe(element, "pointerdown", event => {
                if (event.button !== 0) {return}
                const [time, value, x, y] = locate(event)
                drag.id = y >= bottom ? Math.abs(px(loopTime(true)) - x) < Math.abs(px(loopTime(false)) - x) ? "from" : "to" : hit(x, y)
                if (drag.id === "" && y < bottom) {return}
                const segment = state.data?.segments[Number(drag.id.slice(1))]
                Object.assign(drag, {time, value, across: segment?.[5] ?? 0, height: segment?.[6] ?? 0})
                element.setPointerCapture(event.pointerId)
                if (drag.id === "from" || drag.id === "to") {act(`${drag.id} ${segmentAt(time)}`, false)}
            }),
            Events.subscribe(element, "pointermove", event => {
                const [time, value, x, y] = locate(event)
                if (!element.hasPointerCapture(event.pointerId) || drag.id === "") {
                    const hover = hit(x, y)
                    if (hover !== state.hover) {
                        state.hover = hover
                        element.style.cursor = hover === "" ? "default" : "grab"
                        update()
                    }
                    return
                }
                const [stepX, stepY] = state.data?.snap ?? [0, 0], number = Number(drag.id.slice(1))
                if (drag.id.startsWith("p")) {act(`move ${number} ${snapped(time, stepX, event.shiftKey)} ${snapped(value, stepY, event.shiftKey)} ${state.mode}`, false)}
                else if (drag.id.startsWith("c")) {
                    const segment = state.data?.segments[number]
                    if (!isDefined(segment)) {return}
                    const falls = segment[4] < segment[3] && segment[2] < 4 && segment[2] !== Bezier
                    drag.across += (time - drag.time) / Math.max(segment[1], 1e-6)
                    drag.height += (value - drag.value) * (falls ? -1 : 1)
                    Object.assign(drag, {time, value})
                    act(`control ${number} ${clamp(drag.across, 0, 1)} ${clamp(drag.height, -1, 1)}`, false)
                } else {act(`${drag.id} ${segmentAt(time)}`, false)}
            }),
            Events.subscribe(element, "lostpointercapture", () => {
                drag.id = ""
                context.mark()
            }),
            Events.subscribe(element, "dblclick", event => {
                const [time, value, x, y] = locate(event), id = hit(x, y)
                if (id.startsWith("c")) {act(`reset ${id.slice(1)}`)} else if (id.startsWith("p")) {act(`unsplit ${state.data?.segments[Number(id.slice(1))]?.[0] ?? time}`)}
                else {act(`split ${time} ${value}`)}
            }),
            ui.contextMenu(element, ({clientX, clientY}) => {
                const [time, value] = locate({clientX, clientY} as MouseEvent), at = segmentAt(time), segment = state.data?.segments[at]
                const flags = segment?.[7] ?? 0
                const flag = (label: string, bit: int): MenuEntry => ({label, checked: (flags & bit) !== 0, action: () => {act(`flags ${at} ${flags ^ bit}`)}})
                return [
                    {label: "Segment Type", children: () => SegmentTypes.map(([type, label]) => ({label, checked: segment?.[2] === type, action: () => {act(`type ${at} ${type}`)}}))},
                    {label: "Split Here", action: () => {act(`split ${time} ${value}`)}}, {label: "Delete Segment", action: () => {act(`delete ${at}`)}},
                    {...flag("Apply Deform to Segment", 1), separatorBefore: true}, flag("Invert Deform", 2), flag("Retrigger Filter EG", 4), flag("Retrigger Amp EG", 8),
                    {label: "Loop Starts Here", separatorBefore: true, action: () => {act(`from ${at}`)}}, {label: "Loop Ends Here", action: () => {act(`to ${at}`)}},
                    {label: "Create", separatorBefore: true, children: () => [
                        {label: "Minimal MSEG", action: () => {act("clear")}}, {label: "Default Voice MSEG", action: () => {act("voice")}}, {label: "Default Scene MSEG", action: () => {act("scene")}},
                        ...[8, 16, 32, 64].map((steps, index): MenuEntry => ({label: `${steps} Steps`, separatorBefore: index === 0, action: () => {act(`steps ${steps}`)}})),
                        ...[4, 8, 16, 32].map((count, index): MenuEntry => ({label: `${count} Sawtooths`, separatorBefore: index === 0, action: () => {act(`saws ${count}`)}})),
                        {label: "Sine out of Curves", action: () => {act("sines 1")}}
                    ]},
                    {label: "Mirror", action: () => {act("mirror")}}, {label: "Double", action: () => {act("durations 2")}}, {label: "Halve", action: () => {act("durations 0.5")}},
                    {label: "Values to Zero", action: () => {act("values 0")}}, {label: "Invert Values", action: () => {act("values -1")}}
                ]
            }))
        const loopTime = (first: boolean): number => {
            const {segments = [], from = 0, to = 0} = state.data ?? {}, segment = segments[first ? Math.max(from, 0) : to < 0 ? segments.length - 1 : to]
            return isDefined(segment) ? first ? segment[0] : segment[0] + segment[1] : 0
        }
        const movement = tabs(["Shift", "Constant Total"], () => state.mode, index => {
            state.mode = index
            movement.update()
        })
        const edit = tabs(["Envelope", "LFO"], () => state.data?.edit ?? 0, index => {act(`edit ${index}`)})
        const loop = tabs(["Off", "On", "Gate"], () => (state.data?.loop ?? 1) - 1, index => {act(`loop ${index + 1}`)})
        const snap = (axis: 0 | 1): HTMLElement => {
            const label = axis === 0 ? "Snap to Grid ↔" : "Snap to Grid ↕"
            const button: HTMLElement = <button className="toggle" role="switch" onclick={() => {
                const {snap: [x, y, stepX, stepY]} = state.data ?? {snap: [0, 0, 0.125, 0.25]}
                act(axis === 0 ? `snap ${x > 0 ? 0 : stepX} ${y}` : `snap ${x} ${y > 0 ? 0 : stepY}`)
            }}>{label}</button>
            snaps.push(() => {
                const on = (state.data?.snap[axis] ?? 0) > 0
                button.classList.toggle("on", on)
                button.ariaChecked = String(on)
            })
            return button
        }
        const snaps: Array<() => void> = []
        const refresh = (): void => {
            edit.update()
            loop.update()
            snaps.forEach(run => run())
        }
        element.classList.add("fill")
        displays.live(path => (path.startsWith(`${target}.`)) && !state.busy, load, () => {})
        const group = (label: string, content: HTMLElement): HTMLElement => <div className="group"><label>{label}</label>{content}</div>
        return frame("msegeditor.window", `MSEG Editor - ${sourceOf(view.lfo.getValue() < 6 ? `vlfo_${view.lfo.getValue() + 1}` : `slfo_${view.lfo.getValue() - 5}`)?.name}`, element,
            <div className="bar">{group("Movement", movement.element)}{group("Edit Mode", edit.element)}{group("Loop Mode", loop.element)}{snap(0)}{snap(1)}</div>)
    }
    const known: Readonly<Record<string, () => ReadonlyArray<HTMLElement>>> = {list, waveshaper, filter, formula, script, tuning, mseg}
    return known[name]?.() ?? []
}
export type Paint = (g: Graphics) => void
