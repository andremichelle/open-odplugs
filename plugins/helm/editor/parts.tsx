import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame, Events} from "@opendaw/lib-dom"
import {clamp, EmptyExec, Exec, Func, int, isDefined, Nullable, Optional, Procedure, unitValue} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {Blue, Bright, curve, dot, Edge, envelope, filter, glide, line, Meter, Shadow, waveAt} from "./displays"
import {KnobView} from "./knob"
import {colorOf, isSent, Model, number, print, sourceOf, Sources, Text} from "./model"
import {Control} from "./table"

// what the DSP tells (src/lib.rs): the sources, the phases of the LFOs, the step, how many voices sound, the stages of the
// newest voice's envelopes and the highest level
const PlaybackKey = 170
const Phases = Sources.length
const Step = Phases + 3
const Voices = Step + 1
const Stages = Voices + 1
const Peak = Stages + 3

const StepNames = Array.from({length: 32}, (_, index) => `step_seq_${String(index).padStart(2, "0")}`)

export type Lfo = {readonly prefix: string, readonly phase: int, readonly poly: boolean}
export type Parts = ReturnType<typeof Parts>

const unitOf = ({min, max}: Control, value: number): unitValue => (value - min) / (max - min)

// The parts of the original's page. Everything is drawn, dragged and printed in its values (model.ts)
export const Parts = (context: PluginEditorContext) => {
    const {lifecycle, project, theme, ui} = context
    const factory = DefaultFactory.of(context)
    const model = Model(context)
    const {armed, get, set} = model
    let activity: ArrayLike<number> = new Float32Array(Peak + 1)
    let dragging = false
    const followers: Array<Exec> = []
    const voices = (): int => Math.round(activity[Voices])
    // calls `update` now and whenever one of the controls changes
    const watch = (names: ReadonlyArray<string>, update: Exec): void => {
        model.subscribe(names, update)
        update()
    }
    const change = (name: string, value: number): void => {if (value !== get(name)) {context.edit(() => set(name, value))}}
    const withMenu = (element: HTMLElement, name: string): HTMLElement =>
        ui.parameter(element, model.parameterOf(name), {change: false, flyout: false})
    const isPress = (event: PointerEvent): boolean => event.button === 0 && !event.ctrlKey

    // one undo step, Escape takes it back. `begin` returns what follows the pointer, nothing leaves the press alone
    const drag = (element: HTMLElement, begin: Func<PointerEvent, Optional<Procedure<PointerEvent>>>): void => {
        let running: Nullable<{readonly pointerId: int, readonly move: Procedure<PointerEvent>}> = null
        const end = (cancelled: boolean): void => {
            if (running === null) {return}
            running = null
            dragging = false
            element.classList.remove("modifying")
            if (cancelled) {model.cancelDrag()}
            context.mark()
        }
        lifecycle.ownAll(
            Events.subscribe(element, "pointerdown", event => {
                if (!isPress(event) || running !== null) {return}
                model.beginDrag()
                const move = begin(event)
                if (!isDefined(move)) {return}
                element.setPointerCapture(event.pointerId)
                running = {pointerId: event.pointerId, move}
                dragging = true
                element.classList.add("modifying")
            }),
            Events.subscribe(element, "pointermove", event => {if (event.pointerId === running?.pointerId) {running.move(event)}}),
            Events.subscribe(element, "pointerup", () => end(false)),
            Events.subscribe(element, "pointercancel", () => end(false)),
            Events.subscribe(element, "lostpointercapture", () => end(false)),
            Events.subscribe(window, "keydown", event => {if (event.key === "Escape") {end(true)}}))
    }
    // up and down, 128 pixels at half as much again, finer with alt or shift
    const vertical = (start: unitValue, move: Procedure<unitValue>): Procedure<PointerEvent> => {
        let unit = start
        return ({movementY, altKey, shiftKey}) => {
            unit = clamp(unit - movementY / 128.0 * (altKey || shiftKey ? 0.25 : 1.5), 0.0, 1.0)
            move(unit)
        }
    }

    // A knob. While a source is picked it wears its colour, shows how far the source moves it and sets that by dragging
    const knob = (title: string, name: string): HTMLElement => {
        const control = model.controlOf(name)
        const {min, max, steps, mod} = control
        const range = max - min
        const view = KnobView(min < 0.0 && max > 0.0 ? -min / range : 0.0)
        const label: HTMLElement = <label/>
        const element: HTMLElement = <div className="column"><h5>{title}</h5>{view.svg}{label}</div>
        const show = ([value, unit]: Text): void => {
            label.textContent = value
            label.setAttribute("unit", unit)
        }
        const follow = (): void => {
            const routes = model.routesTo(name)
            if (routes.length === 0 || (voices() === 0 && routes.every(({source}) => activity[source] === 0.0))) {return view.still()}
            view.live(unitOf(control, routes.reduce((sum, {source, amount}) => sum + activity[source] * amount, get(name))))
        }
        const update = (): void => {
            const value = get(name)
            const source = armed.getValue()
            const modulating = source !== null && mod
            const routes = model.routesTo(name)
            const shown = source === null ? routes.at(0) : routes.find(route => route.source === source)
            view.value(unitOf(control, value))
            element.classList.toggle("modulating", modulating)
            element.classList.toggle("unmodulatable", source !== null && !mod)
            if (modulating) {element.style.setProperty("--source-color", colorOf(source))}
            if (isDefined(shown)) {view.route(unitOf(control, value), unitOf(control, value + shown.amount), colorOf(shown.source))} else {view.noRoute()}
            if (modulating) {
                const amount = shown?.amount ?? 0.0
                show([`${amount >= 0.0 ? "+" : ""}${number(amount)}`, ""])
            } else {
                show(print(control, value))
            }
            follow()
        }
        drag(element, () => {
            const source = armed.getValue()
            if (source === null) {
                return vertical(unitOf(control, get(name)), unit => {
                    const value = min + unit * range
                    const next = steps > 0 ? Math.round(value) : value
                    if (next !== get(name)) {context.edit(() => set(name, next), false)}
                })
            }
            if (!mod) {return undefined}
            return vertical(0.5 + model.amountOf(source, name) / (2.0 * range), unit => {
                const amount = (unit - 0.5) * 2.0 * range
                context.edit(() => model.setAmount(source, name, Math.abs(amount) < 1e-4 * range ? 0.0 : amount), false)
            })
        })
        // enters a value, while a source is picked it removes the route
        lifecycle.own(Events.subscribe(element, "dblclick", () => {
            const source = armed.getValue()
            if (source !== null) {return context.edit(() => model.setAmount(source, name, 0.0))}
            const [text, unit] = print(control, get(name))
            ui.floatingInput(label, text, {unit}).then(typed => {
                const chosen = control.choices?.findIndex(choice => choice.toLowerCase() === typed.trim().toLowerCase()) ?? -1
                const value = chosen >= 0 ? min + chosen : isDefined(control.choices) ? undefined : model.parse(name, typed, unit)
                if (isDefined(value)) {change(name, value)}
            }, EmptyExec)
        }))
        model.onRoutes(update)
        followers.push(follow)
        watch([name], update)
        return withMenu(element, name)
    }
    // the rate of what can follow the tempo: its own while it runs free
    const rate = (title: string, prefix: string, owner: string = prefix): HTMLElement => {
        const [free, synced] = [knob(title, `${prefix}_frequency`), knob(title, `${owner}_tempo`)]
        const element: HTMLElement = <div className="rate"><div className="free">{free}</div><div className="tempo">{synced}</div></div>
        watch([`${owner}_sync`], () => element.classList.toggle("synced", get(`${owner}_sync`) !== 0))
        return element
    }

    // the page's own menu, below what opens it or above when there is no room
    const popup = (anchor: HTMLElement, className: string, fill: Func<Exec, ReadonlyArray<HTMLElement>>): void => {
        const root = anchor.closest<HTMLElement>(".window")
        if (root === null) {return}
        root.querySelectorAll(".menu").forEach(menu => menu.remove())
        const menu: HTMLElement = <div className={`menu ${className}`}/>
        const closing = Events.subscribe(window, "pointerdown", event => {if (!menu.contains(event.target as Node)) {close()}}, {capture: true})
        const close = (): void => {
            closing.terminate()
            menu.remove()
        }
        lifecycle.own(closing)
        menu.append(...fill(close))
        root.append(menu)
        const {left, top, bottom} = anchor.getBoundingClientRect()
        const {offsetWidth: width, offsetHeight: height} = menu
        menu.style.left = `${clamp(left, 4, innerWidth - width - 4)}px`
        menu.style.top = `${bottom + height + 4 <= innerHeight ? bottom + 2 : Math.max(4, top - height - 2)}px`
    }
    const wheel = (element: HTMLElement, name: string): void => {
        const {min, max} = model.controlOf(name)
        lifecycle.own(Events.subscribe(element, "wheel", event => {
            event.preventDefault()
            change(name, clamp(get(name) + Math.sign(event.deltaY), min, max))
        }, {passive: false}))
    }
    // a choice as a button. The device panel is too low for the page's menu, there it is the studio's
    const pick = (name: string): HTMLElement => {
        const control = model.controlOf(name)
        const choices = control.choices ?? []
        const button: HTMLElement = <button className="choice"/>
        const isCurrent = (index: int): boolean => Math.round(get(name) - control.min) === index
        lifecycle.own(Events.subscribe(button, "pointerdown", event => {
            if (!isPress(event)) {return}
            if (button.closest(".window") === null) {
                return ui.openMenu(button, choices.map((label, index) =>
                    ({label, checked: isCurrent(index), action: () => change(name, control.min + index)})))
            }
            popup(button, "", close => choices.map((text, index) =>
                <div className={isCurrent(index) ? "current" : ""} onclick={() => {
                    change(name, control.min + index)
                    close()
                }}>{text}</div>))
        }))
        wheel(button, name)
        watch([name], () => button.textContent = print(control, get(name))[0])
        return withMenu(button, name)
    }
    const choice = (title: string, name: string): HTMLElement =>
        <div className="column"><h5>{title}</h5>{pick(name)}<span/></div>
    const toggle = (title: string, name: string, [off, on]: readonly [string, string] = ["OFF", "ON"]): HTMLElement => {
        const button: HTMLElement = <button className="toggle"/>
        lifecycle.own(Events.subscribe(button, "pointerdown", event => {if (isPress(event)) {change(name, get(name) > 0.5 ? 0 : 1)}}))
        watch([name], () => {
            const value = get(name) > 0.5
            button.classList.toggle("on", value)
            button.textContent = value ? on : off
        })
        return <div className="column"><h5>{title}</h5>{withMenu(button, name)}<span/></div>
    }

    const cell = (columns: int, rows: int, canvas: HTMLElement): HTMLElement =>
        <div className="display-cell" style={{gridColumn: `span ${columns}`, gridRow: `span ${rows}`}}>{canvas}</div>
    // an LFO shows where it is. The random waves show the cycle they are in, the end of a glide follows from how far it came
    const wave = (name: string, lfo?: Lfo): HTMLElement => {
        const cycle = {phase: -1.0, from: 0.0}
        const source = isDefined(lfo) ? sourceOf(lfo.prefix) : -1
        const amplitude = isDefined(lfo) ? `${lfo.prefix}_amplitude` : null
        const {element, update} = factory.canvas(painting => {
            const {context: graphics, devicePixelRatio, width} = painting
            const shape = Math.round(get(name))
            const scale = amplitude === null ? 1.0 : get(amplitude)
            const phase = isDefined(lfo) ? activity[Phases + lfo.phase] : 0.0
            const level = isDefined(lfo) ? activity[source] : 0.0
            if (phase < cycle.phase || cycle.phase < 0.0) {cycle.from = level}
            cycle.phase = phase
            const to = glide(phase) > 0.2 ? clamp(cycle.from + (level - cycle.from) / glide(phase), -1.0, 1.0) : cycle.from
            const at = (x: number): number => shape < 11 ? waveAt(shape, x) * scale
                : shape === 11 ? level : cycle.from + (to - cycle.from) * glide(x)
            const toY = curve(painting, at)
            const isRunning = isDefined(lfo) && (lfo.poly ? voices() > 0 : level !== 0.0 || phase !== 0.0 || voices() === 0)
            if (isRunning) {dot(graphics, phase * width, toY(at(phase)), 2.5 * devicePixelRatio)}
        })
        element.classList.add("display")
        watch(amplitude === null ? [name] : [name, amplitude], update)
        if (isDefined(lfo)) {followers.push(update)}
        wheel(element, name)
        return cell(2, 1, withMenu(element, name))
    }
    const envelopeDisplay = (prefix: string, source: int): HTMLElement => {
        const names = ["attack", "decay", "sustain", "release"].map(name => `${prefix}_${name}`)
        const {element, update} = factory.canvas(painting => {
            const [attack, decay, sustain, release] = names.map(get)
            envelope(painting, {attack, decay, sustain, release}, voices() > 0 ? {level: activity[source], stage: activity[Stages + source]} : null)
        })
        element.classList.add("display")
        watch(names, update)
        followers.push(update)
        return cell(2, 2, element)
    }
    // dragging sideways sets the cutoff, up and down the resonance
    const filterDisplay = (columns: int): HTMLElement => {
        const {element, update} = factory.canvas(painting => filter(painting, {
            on: get("filter_on") > 0.5, style: Math.round(get("filter_style")), shelf: Math.round(get("filter_shelf")),
            cutoff: get("cutoff"), resonance: get("resonance"), blend: get("filter_blend")
        }))
        const cutoff = model.controlOf("cutoff")
        element.classList.add("display")
        drag(element, () => ({movementX, movementY}) => context.edit(() => {
            set("cutoff", get("cutoff") + movementX * (cutoff.max - cutoff.min) / 300.0)
            set("resonance", get("resonance") - movementY / 150.0)
        }, false))
        watch(["filter_on", "filter_style", "filter_shelf", "cutoff", "resonance", "filter_blend"], update)
        return cell(columns, 2, withMenu(element, "cutoff"))
    }
    // the vowels stand in the corners
    const formant = (): HTMLElement => {
        const {element, update} = factory.canvas(({context: graphics, devicePixelRatio: ratio, width, height}) => {
            graphics.font = theme.font(9.0 * ratio)
            graphics.fillStyle = Shadow
            graphics.textBaseline = "top"
            graphics.textAlign = "left"
            graphics.fillText("A", 3.0 * ratio, 3.0 * ratio)
            graphics.fillText("I", 3.0 * ratio, height - 12.0 * ratio)
            graphics.textAlign = "right"
            graphics.fillText("O", width - 3.0 * ratio, 3.0 * ratio)
            graphics.fillText("E", width - 3.0 * ratio, height - 12.0 * ratio)
            dot(graphics, get("formant_x") * width, get("formant_y") * height, 4.0 * ratio, get("formant_on") > 0.5 ? Blue : Shadow)
        })
        const place = ({clientX, clientY}: PointerEvent): void => {
            const {left, top, width, height} = element.getBoundingClientRect()
            context.edit(() => {
                set("formant_x", (clientX - left) / width)
                set("formant_y", (clientY - top) / height)
            }, false)
        }
        element.classList.add("display")
        drag(element, event => {
            place(event)
            return place
        })
        watch(["formant_on", "formant_x", "formant_y"], update)
        return cell(2, 2, withMenu(element, "formant_x"))
    }
    // all 32 steps, drawn with the pointer
    const steps = (): HTMLElement => {
        const {element, update} = factory.canvas(({context: graphics, devicePixelRatio: ratio, width, height}) => {
            const [size, center, count] = [width / StepNames.length, height / 2.0, Math.round(get("num_steps"))]
            graphics.lineWidth = 1.0
            line(graphics, 0.0, center, width, center)
            StepNames.forEach((name, index) => {
                const y = center - get(name) * (center - 2.0 * ratio)
                graphics.fillStyle = index >= count ? Edge : voices() > 0 && index === activity[Step] ? Bright : Blue
                graphics.fillRect(index * size + ratio, Math.min(y, center), size - 2.0 * ratio, Math.max(Math.abs(y - center), ratio))
            })
        })
        const draw = ({clientX, clientY}: PointerEvent): void => {
            const {left, top, width, height} = element.getBoundingClientRect()
            const index = clamp(Math.floor((clientX - left) / width * StepNames.length), 0, StepNames.length - 1)
            const value = clamp(1.0 - 2.0 * (clientY - top) / height, -1.0, 1.0)
            context.edit(() => set(StepNames[index], Math.abs(value) < 0.03 ? 0.0 : value), false)
        }
        element.classList.add("display")
        drag(element, event => {
            draw(event)
            return draw
        })
        watch([...StepNames, "num_steps"], update)
        followers.push(update)
        return cell(5, 2, element)
    }

    const section = (title: string, power: Nullable<string>, ...controls: ReadonlyArray<HTMLElement>): HTMLElement => {
        const header: HTMLElement = <header/>
        const element: HTMLElement = <section>{header}<div className="controls">{controls}</div></section>
        if (power !== null) {
            const button: HTMLElement = <span className="power"/>
            lifecycle.own(Events.subscribe(button, "pointerdown", event => {if (isPress(event)) {change(power, get(power) > 0.5 ? 0 : 1)}}))
            watch([power], () => {
                const on = get(power) > 0.5
                button.classList.toggle("on", on)
                element.classList.toggle("off", !on)
            })
            header.append(withMenu(button, power))
        }
        header.append(<h1>{title}</h1>)
        return element
    }
    // the bar of sources: one is picked to set how far it moves the knobs, Escape or a second press leaves
    const sources = (): HTMLElement => {
        const buttons = Sources.map(({label}, source) => {
            const count: HTMLElement = <span className="count"/>
            const button: HTMLElement = <div className="source"><span>{label}</span>{count}</div>
            button.style.setProperty("--source-color", colorOf(source))
            if (isSent(source)) {
                lifecycle.own(Events.subscribe(button, "pointerdown", event => {
                    if (isPress(event)) {armed.setValue(armed.getValue() === source ? null : source)}
                }))
            } else {
                button.classList.add("unavailable")
                button.title = "Not sent by this host"
            }
            const update = (): void => {
                const routes = model.countOf(source)
                count.textContent = routes > 0 ? String(routes) : ""
                button.classList.toggle("selected", armed.getValue() === source)
            }
            model.onRoutes(update)
            update()
            return button
        })
        followers.push(() => buttons.forEach((button, source) =>
            button.style.setProperty("--level", String(Math.min(1.0, Math.abs(activity[source]))))))
        lifecycle.own(Events.subscribe(window, "keydown", event => {if (event.key === "Escape" && !dragging) {armed.setValue(null)}}))
        return <div className="sources">{buttons}</div>
    }
    const voiceCount = (): HTMLElement => {
        const count: HTMLElement = <span>0</span>
        followers.push(() => count.textContent = String(voices()))
        return <span className="voices">{count} voices</span>
    }
    const meter = (): HTMLElement => {
        const {take, isStill, paint} = Meter()
        const {element, update} = factory.canvas(paint)
        followers.push(() => take(activity[Peak]))
        lifecycle.own(AnimationFrame.add(() => {if (!isStill()) {update()}}))
        return <div className="meter" title="Output">{element}</div>
    }
    lifecycle.own(project.floats(PlaybackKey, values => {
        activity = values
        followers.forEach(follow => follow())
    }))
    return {
        model, popup, knob, rate, choice, pick, toggle, wave, envelope: envelopeDisplay, filter: filterDisplay, formant, steps, section,
        sources, voiceCount, meter
    }
}
