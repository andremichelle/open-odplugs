import {createElement} from "@opendaw/lib-jsx"
import {Events} from "@opendaw/lib-dom"
import {clamp, Exec, int, isDefined, Provider} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Flag, MenuValue, Option} from "./engine"
import {color, image, place, sizeOf, Picture} from "./skin"
import {Routing, sourceOf, Sources} from "./routing"
import {View} from "./view"

type MenuEntry = PluginEditorContext.MenuEntry
export type Controls = ReturnType<typeof Controls>
export type SliderLook = { readonly vertical?: boolean, readonly light?: boolean, readonly mini?: boolean, readonly label?: string, readonly handle?: Picture }

const Range = 112, VerticalRange = 56, MiniRange = 39

// The controls of the original from its own artwork. `context` is the one of the section they are in
export const Controls = (context: PluginEditorContext, view: View) => {
    const {lifecycle, parameters, fields, ui} = context
    const {engine} = view

    const at = (element: HTMLElement, x: number, y: number, w: number, h: number): HTMLElement => {
        Object.assign(element.style, {left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px`})
        element.classList.add("at")
        return element
    }
    // the host puts a parameter's element into one of its own that shows the automation, that one takes the place
    const bind = (element: HTMLElement, parameter: PluginEditorContext.Parameter<number> | PluginEditorContext.Parameter<boolean>, options: Parameters<PluginEditorContext["ui"]["parameter"]>[2] = {}): HTMLElement => {
        const {left, top, width, height} = element.style
        const host = ui.parameter(element, parameter, options)
        if (host === element) {return host}
        Object.assign(host.style, {position: "absolute", display: "block", left, top, width, height})
        Object.assign(element.style, {position: "absolute", left: "0", top: "0", width: "100%", height: "100%"})
        return host
    }
    const layer = (id: Picture, variant: "image" | "hover" | "hoverOn" | "sync" | "syncHover" = "image"): HTMLElement => {
        const {width, height} = sizeOf(id)
        const element: HTMLElement = <i className={variant}/>
        const url = image(id, variant)
        if (isDefined(url)) {Object.assign(element.style, {backgroundImage: url, backgroundSize: `${width}px ${height}px`})}
        return element
    }
    const offset = (element: HTMLElement, x: number, y: number): void => {element.style.backgroundPosition = `${x}px ${y}px`}
    const scaleOf = (element: HTMLElement): number => element.getBoundingClientRect().width / element.offsetWidth || 1

    // told to the readout while the pointer or the keyboard is on it
    const read = (element: HTMLElement, path: string): void => lifecycle.ownAll(
        Events.subscribe(element, "pointerenter", () => view.reading.setValue(path)),
        Events.subscribe(element, "focus", () => view.reading.setValue(path)),
        Events.subscribe(element, "pointerleave", () => {if (view.reading.getValue() === path) {view.reading.setValue(undefined)}}))
    const speak = (element: HTMLElement, path: string, update?: Exec): void => {
        const tell = (): void => {
            const info = engine.info(path)
            if (isDefined(info)) {
                element.ariaLabel = info.fullName
                if (element.role === "slider" || element.role === "spinbutton") {element.ariaValueText = info.text}
                element.classList.toggle("off", (info.flags & Flag.Off) !== 0)
            }
            update?.()
        }
        lifecycle.own(engine.observe(path, tell))
        tell()
    }

    const type = (path: string, anchor: HTMLElement): void => {
        if (engine.quiet) {
            ui.floatingInput(anchor, engine.info(path)?.text ?? "").then(text => context.edit(() => parameters.number(path).setPrintValue(text)), () => {})
            return
        }
        ui.floatingInput(anchor, engine.info(path)?.text ?? "").then(async text => {
            const answer = await engine.json<{ unit?: number, error?: string }>(`parse ${engine.index(path)} ${text}`)
            if (isDefined(answer.unit)) {
                const {unit} = answer
                context.edit(() => parameters.number(path).setUnitValue(clamp(unit, 0, 1)))
            } else {ui.notify(answer.error === "" ? "This is not a value" : answer.error ?? "This is not a value", "Info", anchor)}
        }, () => {})
    }
    const typeDepth = (path: string, routing: Routing, anchor: HTMLElement): void => {
        const range = engine.info(path)?.range ?? 1
        engine.json<{ typed: string }>(`depth ${engine.index(path)} ${routing.depth} ${view.isBipolar(routing.source) ? 1 : 0}`).then(({typed}) =>
            ui.floatingInput(anchor, typed)).then(async text => {
            const {depth, error} = await engine.json<{ depth?: number, error?: string }>(`parseDepth ${engine.index(path)} ${text}`)
            if (isDefined(depth)) {view.change({...routing, depth: clamp(depth, -1, 1) * range})} else {ui.notify(error ?? "This is not a depth", "Info", anchor)}
        }, () => {})
    }
    const routingLabel = ({source, output, muted}: Routing): string =>
        `${sourceOf(source)?.name ?? source}${output > 0 ? ` (Output ${output + 1})` : ""}${muted ? " (muted)" : ""}`

    // the entries over those of the host. The engine's answer has to be there before the menu opens, so it is asked for when the pointer comes
    const withMenu = (element: HTMLElement, path: string, number: boolean): void => {
        if (engine.quiet) {return}
        const known: { options: ReadonlyArray<Option> } = {options: []}
        const ask = (): void => {engine.json<ReadonlyArray<Option>>(`options ${engine.index(path)}`).then(options => {known.options = options}, () => {})}
        const entry = ([, label, field, value, on]: Option): MenuEntry =>
            ({label, checked: on, action: () => context.edit(() => fields.number(engine.pathAt(field)).setValue(value))})
        const options = (): ReadonlyArray<MenuEntry> => {
            const sections = new Map<string, Array<Option>>()
            known.options.forEach(option => sections.set(option[0], [...sections.get(option[0]) ?? [], option]))
            return [...sections].flatMap(([section, list]) => section === "" ? list.map(entry) : [{label: section, children: () => list.map(entry)}])
        }
        const modulation = (): ReadonlyArray<MenuEntry> => view.routingsOf(path).map((routing, index) => ({
            label: routingLabel(routing), separatorBefore: index === 0, children: () => [
                {label: "Edit Depth...", action: () => typeDepth(path, routing, element)},
                {label: routing.muted ? "Unmute" : "Mute", action: () => view.change({...routing, muted: !routing.muted})},
                {label: "Remove", action: () => view.change({...routing, depth: 0})}
            ]
        }))
        lifecycle.ownAll(
            Events.subscribe(element, "pointerenter", ask), Events.subscribe(element, "focus", ask), engine.observe(path, () => {if (element.matches(":hover")) {ask()}}),
            ui.contextMenu(element, () => {
                const info = engine.info(path)
                if (!isDefined(info)) {return []}
                const canModulate = view.canModulate(path)
                return [
                    ...number ? [{label: `${info.name}: ${info.text}...`, action: () => type(path, element)}, {label: "Reset", action: () => reset(path)}] : [],
                    ...options().map((it, index) => index === 0 ? {...it, separatorBefore: true} : it), ...modulation(),
                    ...canModulate ? [{
                        label: `Modulate with ${sourceOf(view.source.getValue())?.name}...`, separatorBefore: true,
                        action: () => typeDepth(path, {
                            source: view.source.getValue(), target: engine.nameOf(path), depth: view.depthOf(path) * info.range, output: view.output.getValue(),
                            sceneB: view.isGlobal(path) && view.scene.getValue() === "b", muted: false
                        }, element)
                    }] : []
                ]
            }))
    }
    const reset = (path: string): void => {
        const initial = engine.info(path)?.initial
        if (isDefined(initial) && !Number.isNaN(initial)) {context.edit(() => parameters.number(path).setUnitValue(initial))}
    }
    // steps with the arrow keys, as the original's accessible controls do
    const keys = (element: HTMLElement, path: string, step: Provider<number>): void => {
        element.tabIndex = 0
        const parameter = parameters.number(path)
        lifecycle.own(Events.subscribe(element, "keydown", event => {
            const move = (by: number): void => context.edit(() => parameter.setUnitValue(clamp(parameter.getUnitValue() + by * step() * (event.shiftKey ? 0.1 : 1), 0, 1)))
            switch (event.key) {
                case "ArrowUp": case "ArrowRight": move(1); break
                case "ArrowDown": case "ArrowLeft": move(-1); break
                case "PageUp": move(10); break
                case "PageDown": move(-10); break
                case "Home": context.edit(() => parameter.setUnitValue(1)); break
                case "End": context.edit(() => parameter.setUnitValue(0)); break
                case "Delete": case "Backspace": reset(path); break
                case "Enter": type(path, element); break
                default: return
            }
            event.preventDefault()
        }))
    }

    const slider = (x: number, y: number, path: string, {vertical = false, light = false, mini = false, label, handle: look}: SliderLook = {}): HTMLElement => {
        const parameter = parameters.number(path)
        const range = vertical ? mini ? MiniRange : VerticalRange : Range
        const tray = layer(vertical ? 105 : 154), id = look ?? (vertical ? 157 : 153)
        const thumb = (): HTMLElement => <b className="handle">{layer(id)}{layer(id, "hover")}{layer(id, "sync")}{layer(id, "syncHover")}</b>
        const handle = thumb(), depth = thumb()
        depth.classList.add("depth")
        const plus: HTMLElement = <em/>, minus: HTMLElement = <em className="minus"/>
        const title: HTMLElement = <span className={light ? "label light" : "label"}/>
        const cover: HTMLElement = <div className="cover"/>
        const element: HTMLElement = (
            <div className={vertical ? "slider vertical" : "slider"}>
                <div className="tray">{tray}</div>{plus}{minus}{vertical ? "" : title}{handle}{depth}{cover}
            </div>
        )
        element.role = "slider"
        element.ariaValueMin = "0"
        element.ariaValueMax = "100"
        element.ariaOrientation = vertical ? "vertical" : "horizontal"
        const move = (thumb: HTMLElement, value: number, sprite: number): void => {
            const centre = vertical ? (1 - value) * range + 9 : value * range + 10.5
            thumb.style.transform = vertical ? `translate(0px, ${Math.floor(centre) - 10}px)` : `translate(${Math.floor(centre) - 10}px, 2px)`
            for (const child of thumb.children) {offset(child as HTMLElement, 1 - sprite, 1)}
        }
        const bar = (line: HTMLElement, from: number, to: number): void => {
            const low = clamp(Math.min(from, to), 0, 1), high = clamp(Math.max(from, to), 0, 1)
            Object.assign(line.style, vertical
                ? {left: "9px", top: `${(1 - high) * range + 11}px`, width: "2px", height: `${(high - low) * range}px`}
                : {left: `${low * range + 12.5}px`, top: "11px", width: `${(high - low) * range}px`, height: "2px"})
        }
        const update = (): void => {
            const info = engine.info(path)
            if (!isDefined(info)) {return}
            const used = (info.flags & Flag.Used) !== 0
            element.classList.toggle("gone", !used)
            if (!used) {return}
            const now = clamp(parameter.getControlledUnitValue(), 0, 1)
            const routings = view.routingsOf(path)
            const active = routings.some(({source}) => source === view.source.getValue())
            const editing = view.armed.getValue() && view.canModulate(path)
            const row = vertical ? mini ? 2 : (info.flags & Flag.Bipolar) !== 0 ? 1 : 0 : ((info.flags & Flag.Pitch) !== 0 ? 2 : (info.flags & Flag.Bipolar) !== 0 ? 1 : 0) + (light ? 3 : 0)
            offset(tray, (active ? 2 : routings.length > 0 ? 1 : 0) * (vertical ? -16 : -133), row * (vertical ? -75 : -14))
            move(handle, now, 0)
            element.ariaValueNow = String(Math.round(now * 100))
            element.classList.toggle("sync", engine.index(`${path}Options`) >= 0 && (Number(fields.number(`${path}Options`).getValue()) & 1) !== 0 && (info.flags & 1) !== 0)
            element.classList.toggle("editing", editing)
            if (editing) {
                const amount = view.depthOf(path)
                move(depth, clamp(now + amount, 0, 1), vertical ? 24 : 28)
                bar(plus, now, now + amount)
                bar(minus, now, view.isBipolar(view.source.getValue()) ? now - amount : now)
            }
            title.textContent = label ?? info.name
            if (engine.quiet) {element.ariaValueText = info.text}
        }
        const drag = {pointer: -1, at: 0, depth: 0}
        lifecycle.ownAll(
            parameter.subscribe(update), engine.follow(path, parameter), view.routings.subscribe(update), view.source.subscribe(update), view.armed.subscribe(update),
            view.targets.subscribe(update), view.output.subscribe(update),
            Events.subscribe(element, "dblclick", event => {
                if (engine.quiet) {return}
                event.stopImmediatePropagation()
                if (view.armed.getValue() && view.canModulate(path)) {view.setDepth(path, 0, true)} else {reset(path)}
            }, {capture: true}),
            // over the slider while a source is armed: the same drag sets the depth
            Events.subscribe(cover, "pointerdown", event => {
                if (event.button !== 0) {return}
                event.stopPropagation()
                event.preventDefault()
                Object.assign(drag, {pointer: event.pointerId, at: vertical ? -event.clientY : event.clientX, depth: view.depthOf(path)})
                cover.setPointerCapture(event.pointerId)
                element.classList.add("pressed")
            }),
            Events.subscribe(cover, "pointermove", event => {
                if (event.pointerId !== drag.pointer) {return}
                const now = vertical ? -event.clientY : event.clientX
                drag.depth += (now - drag.at) / range / scaleOf(element) * (event.shiftKey ? 0.1 : 1)
                drag.at = now
                view.setDepth(path, drag.depth, false)
            }),
            Events.subscribe(cover, "lostpointercapture", () => {
                if (drag.pointer < 0) {return}
                drag.pointer = -1
                element.classList.remove("pressed")
                context.mark()
            }),
            Events.subscribe(cover, "wheel", event => {
                event.stopPropagation()
                event.preventDefault()
                view.setDepth(path, view.depthOf(path) - Math.sign(event.deltaY) * (event.shiftKey ? 0.001 : 0.01), true)
            }))
        at(element, x, y, vertical ? 22 : 140, vertical ? mini ? 67 : 84 : 26)
        const host = bind(element, parameter, {flyout: false, guide: {horizontal: !vertical, trackLength: range * view.zoom.getValue(), ratio: 1.0}})
        withMenu(element, path, true)
        keys(element, path, () => 0.01)
        read(element, path)
        speak(element, path, update)
        return host
    }

    const valueOf = (path: string): int => Math.round(parameters.number(path).getControlledValue())
    const set = (path: string, value: number): void => context.edit(() => parameters.number(path).setValue(value))
    const first = (path: string): int => parameters.number(path).valueMapping.y(0.0)
    const count = (path: string): int => parameters.number(path).valueMapping.y(1.0) - first(path) + 1
    const nameAt = (path: string, value: int): string => parameters.number(path).stringMapping.x(value).value

    // all choices in one picture, with a frame for each that is on. `cycle` for a picture that a click moves on
    const frames = (id: string, names: Provider<ReadonlyArray<string>>, get: Provider<int>, put: (index: int) => void, cycle: boolean = false, look?: { rows: int, columns: int, w: int, h: int }): { element: HTMLElement, update: Exec } => {
        const spot = place(id)
        const {x, y, image: picture, offset: frame} = spot
        const {rows, columns, w, h} = look ?? spot
        const base = layer(picture), hover = layer(picture, "hover"), hoverOn = layer(picture, "hoverOn")
        const over = {index: -1}
        const cells = Array.from({length: cycle ? 1 : rows * columns}, (_, index) => {
            const cell: HTMLElement = <button tabIndex={-1}/>
            if (!cycle) {cell.role = "radio"}
            lifecycle.ownAll(
                Events.subscribe(cell, "click", () => put(cycle ? (get() + 1) % names().length : index)),
                Events.subscribe(cell, "pointerenter", () => point(index)), Events.subscribe(cell, "pointerleave", () => point(-1)))
            return cell
        })
        const element: HTMLElement = <div className="choices" style={{gridTemplate: cycle ? "1fr / 1fr" : `repeat(${rows}, 1fr) / repeat(${columns}, 1fr)`}}>{base}{hover}{hoverOn}{cells}</div>
        element.role = cycle ? "group" : "radiogroup"
        const update = (): void => {
            const now = get(), words = names()
            offset(base, 0, -(now + frame) * h)
            hover.classList.toggle("shown", over.index >= 0 && (cycle || over.index !== now))
            hoverOn.classList.toggle("shown", !cycle && over.index === now)
            offset(hover, 0, -((cycle ? now : over.index) + frame) * h)
            offset(hoverOn, 0, -(now + frame) * h)
            cells.forEach((cell, index) => {
                if (cycle) {cell.ariaLabel = words[now] ?? ""} else {
                    cell.ariaChecked = String(index === now)
                    cell.ariaLabel = words[index] ?? ""
                }
            })
        }
        const point = (index: int): void => {
            over.index = index
            update()
        }
        lifecycle.own(Events.subscribe(element, "wheel", event => {
            event.preventDefault()
            put(clamp(get() + Math.sign(event.deltaY), 0, names().length - 1))
        }))
        update()
        return {element: at(element, x, y, w, h), update}
    }
    // the same for a parameter
    const choices = (id: string, path: string, cycle: boolean = false, look?: { rows: int, columns: int, w: int, h: int }): HTMLElement => {
        const parameter = parameters.number(path)
        const {element, update} = frames(id, () => Array.from({length: count(path)}, (_, index) => nameAt(path, first(path) + index)),
            () => valueOf(path) - first(path), index => set(path, first(path) + index), cycle, look)
        lifecycle.ownAll(parameter.subscribe(update), engine.follow(path, parameter))
        const host = bind(element, parameter, {change: false, flyout: false})
        withMenu(element, path, false)
        keys(element, path, () => 1 / (count(path) - 1))
        read(element, path)
        speak(element, path, update)
        return host
    }
    // on or off
    const toggle = (id: string, path: string): HTMLElement => {
        const {x, y, w, h, image: picture} = place(id)
        const parameter = parameters.boolean(path)
        const base = layer(picture), hover = layer(picture, "hover")
        const element: HTMLElement = <button className="switch">{base}{hover}</button>
        element.role = "switch"
        const update = (): void => {
            const on = parameter.getControlledValue()
            offset(base, 0, on ? -h : 0)
            offset(hover, 0, on ? -h : 0)
            element.ariaChecked = String(on)
        }
        lifecycle.ownAll(parameter.subscribe(update), engine.follow(path, parameter))
        const host = bind(at(element, x, y, w, h), parameter, {flyout: false})
        read(element, path)
        speak(element, path, update)
        update()
        return host
    }
    // a picture that does something, with an optional frame
    const button = (id: string, title: string, run: (element: HTMLElement) => void, frame?: Provider<int>): HTMLElement & { update?: Exec } => {
        const {x, y, w, h, image: picture} = place(id)
        const base = layer(picture), hover = layer(picture, "hover")
        const element: HTMLElement = <button className="switch">{base}{hover}</button>
        element.ariaLabel = title
        const update = (): void => {
            const index = frame?.() ?? 0
            offset(base, 0, -index * h)
            offset(hover, 0, -index * h)
        }
        lifecycle.ownAll(Events.subscribe(element, "click", () => run(element)), ui.tooltip(element, () => title))
        update()
        return Object.assign(at(element, x, y, w, h), {update})
    }
    // two halves, back and forth
    const jog = (id: string, title: string, step: (by: int) => void): HTMLElement => {
        const {x, y, w, h} = place(id)
        const base = layer(149), hover = layer(149, "hover")
        const cells = [-1, 1].map((by, index) => {
            const cell: HTMLElement = <button/>
            cell.ariaLabel = `${by < 0 ? "Previous" : "Next"} ${title}`
            lifecycle.ownAll(
                Events.subscribe(cell, "click", () => step(by)),
                Events.subscribe(cell, "pointerenter", () => {
                    hover.classList.add("shown")
                    offset(hover, 0, -index * h)
                }),
                Events.subscribe(cell, "pointerleave", () => hover.classList.remove("shown")))
            return cell
        })
        return at(<div className="choices" style={{gridTemplate: "1fr / 1fr 1fr"}}>{base}{hover}{cells}</div>, x, y, w, h)
    }
    const numberField = (id: string, path: string, text: Provider<string>, ink: string, inkHover: string, others: ReadonlyArray<string> = []): HTMLElement => {
        const {x, y, w, h, image: picture} = place(id)
        const words: HTMLElement = <span/>
        const element: HTMLElement = <div className="number" style={{color: color(ink)}}>{layer(picture)}{layer(picture, "hover")}{words}</div>
        element.style.setProperty("--hover", color(inkHover))
        element.role = "spinbutton"
        const update = (): void => {words.textContent = text()}
        lifecycle.ownAll(parameters.number(path).subscribe(update), engine.follow(path, parameters.number(path)),
            Events.subscribe(element, "dblclick", event => {
                if (engine.quiet) {return}
                event.stopImmediatePropagation()
                reset(path)
            }, {capture: true}), ...others.map(other => engine.observe(other, update)))
        const host = bind(at(element, x, y, w, h), parameters.number(path), {flyout: false})
        withMenu(element, path, true)
        keys(element, path, () => 1 / (count(path) - 1))
        read(element, path)
        speak(element, path, update)
        return Object.assign(host, {update})
    }
    // a menu of the values of a parameter in their groups. The engine lists them, `pick` takes one over
    const valueMenu = (element: HTMLElement, path: Provider<string>, pick: (value: MenuValue) => void): void => {
        const known: { values: ReadonlyArray<MenuValue> } = {values: []}
        const ask = (): Promise<void> => engine.json<ReadonlyArray<MenuValue>>(`menu ${engine.index(path())}`).then(values => {known.values = values}, () => {})
        const entry = (value: MenuValue): MenuEntry => ({
            label: value[1], checked: engine.isUnit(path()) ? Math.abs(parameters.number(path()).getUnitValue() - value[3]) < 0.0001 : valueOf(path()) === value[0],
            action: () => pick(value)
        })
        engine.whenReady(ask)
        lifecycle.ownAll(Events.subscribe(element, "pointerenter", ask), Events.subscribe(element, "focus", ask), ui.menu(element, () => {
            // the engine has not answered yet: the plain list
            if (known.values.length === 0) {
                const from = first(path())
                return Array.from({length: count(path())}, (_, index) => ({
                    label: nameAt(path(), from + index), checked: valueOf(path()) === from + index, action: () => pick([from + index, "", "", index / Math.max(count(path()) - 1, 1)])
                }))
            }
            const groups = [...new Set(known.values.map(([, , group]) => group))]
            return groups.flatMap(group => {
                const entries = known.values.filter(it => it[2] === group).map(entry)
                return group === "" ? entries : [{label: group, children: () => entries}]
            })
        }))
    }
    return {at, bind, layer, offset, slider, frames, choices, toggle, button, jog, numberField, valueMenu, withMenu, read, speak, keys, valueOf, set, first, count, nameAt, reset, type, scaleOf, routingLabel, typeDepth, sources: Sources}
}
export type Entry = MenuEntry
