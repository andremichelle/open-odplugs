import {createElement} from "@opendaw/lib-jsx"
import {clamp, Exec, int, isDefined, Nullable, Optional, Procedure, Provider, unitValue} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Model, parse, print, specOf} from "./model"
import {canvas, fader, Icon, icon, knob, Look, meter, slider, steps} from "./paint"

export type Box = readonly [x: number, y: number, width: number, height: number]
export type Item = {
    readonly label: string, readonly checked?: boolean, readonly enabled?: boolean, readonly action?: Exec, readonly children?: ReadonlyArray<Entry>
}
export type Entry = Item | HTMLElement | null
export type Widgets = ReturnType<typeof Widgets>
// `cubic` bends the way of a value as the original does for depths: fine around nothing
type Bound = {readonly name: string, readonly box: Box, readonly enabled?: Provider<boolean>, readonly cubic?: boolean, readonly wake?: Wake}
export type Wake = {readonly from: "minimum" | "default", readonly switches: ReadonlyArray<string>}

export const place = (element: HTMLElement, [x, y, width, height]: Box): HTMLElement => {
    element.classList.add("at")
    Object.assign(element.style, {left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`})
    return element
}
const always: Provider<boolean> = () => true

// The controls of the original (sst-jucegui). `refresh` lets each look at its values and paint itself when they are others
export const Widgets = (context: PluginEditorContext, model: Model, root: HTMLElement) => {
    type Watcher = {readonly owner: Nullable<object>, readonly update: Exec}
    let watchers: Array<Watcher> = []
    // what is made for a pane goes with it
    let owner: Nullable<object> = null
    const watch = <T extends string | number | boolean>(read: Provider<T>, show: Procedure<T>): void => {
        let last: Optional<T> = undefined
        const update = (): void => {
            const next = read()
            if (next === last) {return}
            last = next
            show(next)
        }
        update()
        watchers.push({owner, update})
    }
    const refresh = (): void => watchers.forEach(({update}) => update())
    const own = <T extends unknown>(scope: object, build: Provider<T>): T => {
        owner = scope
        const result = build()
        owner = null
        return result
    }
    // the same within the building of another scope
    const nested = <T extends unknown>(scope: object, build: Provider<T>): T => {
        const outer = owner
        const result = own(scope, build)
        owner = outer
        return result
    }
    const release = (scope: object): void => {watchers = watchers.filter(watcher => watcher.owner !== scope)}

    const pointOf = (event: MouseEvent): readonly [number, number] => {
        const {left, top, width} = root.getBoundingClientRect()
        const scale = width / root.offsetWidth
        return [(event.clientX - left) / scale, (event.clientY - top) / scale]
    }
    const boxOf = (element: HTMLElement): Box => {
        const [outer, inner] = [root.getBoundingClientRect(), element.getBoundingClientRect()]
        const scale = outer.width / root.offsetWidth
        return [(inner.left - outer.left) / scale, (inner.top - outer.top) / scale, inner.width / scale, inner.height / scale]
    }

    // what a value is called and where it stands, below its control
    const [heading, reading]: ReadonlyArray<HTMLElement> = [<div/>, <div/>]
    const tip: HTMLElement = <div className="tip">{heading}{reading}</div>
    let resting: ReturnType<typeof setTimeout> | undefined = undefined
    const hideTip = (): void => {
        clearTimeout(resting)
        tip.remove()
    }
    const showTip = (element: HTMLElement, name: string): void => {
        heading.textContent = specOf(name).title
        reading.textContent = model.text(name)
        root.append(tip)
        tip.style.width = "auto"
        tip.style.width = `${Math.ceil(tip.offsetWidth / 20) * 20 + 5}px`
        const [left, top, width, height] = boxOf(element)
        const [across, down] = [tip.offsetWidth, tip.offsetHeight]
        tip.style.left = `${left + across > root.offsetWidth ? left - across + width - 3 : left}px`
        tip.style.top = `${top + height + down > root.offsetHeight - 40 ? top - 3 - down : top + height}px`
    }

    // the menus of the original, one at a time, at the pointer and towards the middle of the window
    let pointer: readonly [number, number] = [0, 0]
    ;["pointerdown", "contextmenu"].forEach(type =>
        root.addEventListener(type, event => pointer = pointOf(event as MouseEvent), {capture: true}))
    let closeMenu: Exec = () => {}
    const popup = (at: readonly [number, number] | HTMLElement, title: string, entries: ReadonlyArray<Entry>): void => {
        closeMenu()
        hideTip()
        const layers: Array<HTMLElement> = []
        const closeFrom = (depth: int): void => layers.splice(depth).forEach(layer => layer.remove())
        const outside = (event: Event): void => {if (!layers.some(layer => layer.contains(event.target as Node))) {closeMenu()}}
        const escape = (event: KeyboardEvent): void => {
            if (event.key !== "Escape") {return}
            event.stopPropagation()
            closeMenu()
        }
        const view = root.ownerDocument.defaultView ?? window
        closeMenu = () => {
            closeFrom(0)
            view.removeEventListener("pointerdown", outside, true)
            view.removeEventListener("keydown", escape, true)
            closeMenu = () => {}
        }
        view.addEventListener("pointerdown", outside, true)
        view.addEventListener("keydown", escape, true)
        const open = (depth: int, x: number, y: number, back: number, head: string, list: ReadonlyArray<Entry>): void => {
            closeFrom(depth)
            const menu: HTMLElement = <div className="popup">{head === "" ? [] : [<h6>{head}</h6>, <hr/>]}{list.map(entry => {
                if (entry === null) {return <hr/>}
                if (entry instanceof HTMLElement) {return entry}
                const {label, checked, enabled, action, children} = entry
                const dead = enabled === false || (isDefined(children) && children.length === 0)
                const item: HTMLElement = <div className={`item${checked === true ? " checked" : ""}${dead ? " dead" : ""}${isDefined(children) ? " more" : ""}`}>{label}</div>
                item.onpointerenter = () => {
                    menu.querySelectorAll(".open").forEach(other => other.classList.remove("open"))
                    if (dead || !isDefined(children)) {return closeFrom(depth + 1)}
                    item.classList.add("open")
                    const [left, top, width] = boxOf(item)
                    open(depth + 1, left + width, top - 1, left, "", children)
                }
                if (!dead && isDefined(action)) {
                    item.onclick = () => {
                        closeMenu()
                        action()
                    }
                }
                return item
            })}</div>
            menu.oncontextmenu = event => event.preventDefault()
            root.append(menu)
            layers.push(menu)
            menu.style.maxHeight = `${root.offsetHeight - 8}px`
            const [across, down] = [menu.offsetWidth, menu.offsetHeight]
            const isLeft = depth === 0 ? x > root.offsetWidth * 0.5 : x + across > root.offsetWidth - 2
            const top = depth === 0 && y > root.offsetHeight * 0.5 ? y - down : y
            menu.style.left = `${Math.max(2, isLeft ? back - across : x)}px`
            menu.style.top = `${clamp(top, 2, Math.max(2, root.offsetHeight - down - 2))}px`
        }
        const [x, y] = at instanceof HTMLElement ? pointer : at
        open(0, x, y, x, title, entries)
    }
    const isPress = (event: PointerEvent): boolean => event.button === 0 && !event.ctrlKey
    const dead = (element: HTMLElement): boolean => element.classList.contains("disabled")
    // what openDAW offers for a parameter, after what the original has
    const hosted = (name: string): ReadonlyArray<Entry> => {
        const parameter = model.parameterOf(name)
        if (!isDefined(parameter)) {return []}
        return [null, ...context.ui.automationEntries(parameter).map(({label, checked, selectable, action}): Entry =>
            ({label, checked, enabled: selectable, action}))]
    }
    const valueMenu = (element: HTMLElement, provide: Provider<string>, more: ReadonlyArray<Entry> = []): void => {
        element.oncontextmenu = event => {
            event.preventDefault()
            event.stopPropagation()
            if (dead(element)) {return}
            const name = provide()
            const spec = specOf(name)
            const input: HTMLInputElement = <input className="type-in" value={model.text(name)}/>
            input.onkeydown = event => {
                event.stopPropagation()
                if (event.key === "Escape") {return closeMenu()}
                if (event.key !== "Enter") {return}
                const value = input.value.trim() === "" ? model.initial(name) : parse(spec, input.value)
                closeMenu()
                if (isDefined(value)) {model.change(name, value)}
            }
            popup(pointOf(event), spec.title, [
                input, null, {label: "Set to Default", action: () => model.change(name, model.initial(name))}, ...hosted(name),
                ...(more.length > 0 ? [null, ...more] : [])
            ])
            input.focus()
            input.select()
        }
    }

    // one undo step, Escape takes it back. `begin` returns what follows the pointer
    const drag = (element: HTMLElement, begin: (event: PointerEvent) => Procedure<PointerEvent>, end: Exec = () => {}): void => {
        let move: Nullable<Procedure<PointerEvent>> = null
        const finish = (cancelled: boolean): void => {
            if (move === null) {return}
            move = null
            element.ownerDocument.removeEventListener("keydown", escape, true)
            if (cancelled) {model.cancelDrag()}
            context.mark()
            hideTip()
            end()
        }
        const escape = (event: KeyboardEvent): void => {
            if (event.key !== "Escape") {return}
            event.stopPropagation()
            finish(true)
        }
        element.addEventListener("pointerdown", event => {
            if (!isPress(event) || dead(element) || move !== null) {return}
            model.beginDrag()
            element.setPointerCapture(event.pointerId)
            element.ownerDocument.addEventListener("keydown", escape, true)
            move = begin(event)
        })
        element.addEventListener("pointermove", event => move?.(event))
        element.addEventListener("pointerup", () => finish(false))
        element.addEventListener("pointercancel", () => finish(false))
        element.addEventListener("lostpointercapture", () => finish(false))
    }

    const continuous = (element: HTMLElement, {name, box, enabled = always, cubic = false, wake}: Bound, vertical: boolean, paint: (unit: unitValue, look: Look) => void): HTMLElement => {
        const {min, max, title, key} = specOf(name)
        const range = max - min
        const steps = key.startsWith("bend") ? 1 : 0
        const bend = (value: number): number => cubic ? Math.cbrt(value / max) * max : value
        const straight = (value: number): number => cubic ? (value / max) ** 3 * max : value
        const unit = (): unitValue => clamp((bend(model.get(name)) - min) / range, 0.0, 1.0)
        let hovered = false
        const show = (): void => paint(unit(), {enabled: enabled(), hovered})
        watch(() => `${model.get(name).toFixed(5)}${enabled()}`, () => {
            element.classList.toggle("disabled", !enabled())
            show()
        })
        const store = (at: number, joined: boolean): void => {
            const value = straight(clamp(at, min, max))
            const next = steps > 0 ? Math.round(value) : Math.abs(value) < range * 1e-6 ? 0.0 : value
            const old = model.get(name)
            if (next === old) {return}
            const wakes = isDefined(wake) && old === (wake.from === "minimum" ? min : model.initial(name))
            context.edit(() => {
                model.set(name, next)
                if (wakes) {wake.switches.forEach(target => {if (!model.isOn(target)) {model.set(target, 1)}})}
            }, !joined)
            refresh()
            showTip(element, name)
        }
        const quantized = (value: number): number => {
            const grid = range > 20 ? 1 : range > 4 ? 0.25 : range / 20
            return Math.round(value / grid) * grid
        }
        element.setAttribute("aria-label", title)
        element.tabIndex = -1
        drag(element, () => {
            let value = bend(model.get(name))
            showTip(element, name)
            return ({movementX, movementY, shiftKey, metaKey}) => {
                const way = vertical ? (movementX * 0.1 - movementY) / 150.0 : (movementX - 0.1 * movementY) / box[2]
                value = clamp(value + way * range * (shiftKey ? 0.1 : 1.0), min, max)
                store(metaKey ? quantized(value) : value, true)
            }
        })
        element.addEventListener("dblclick", () => {
            if (dead(element)) {return}
            model.change(name, model.initial(name))
            refresh()
        })
        element.addEventListener("wheel", event => {
            if (dead(element)) {return}
            event.preventDefault()
            const way = clamp(-(event.deltaY + event.deltaX) / 1500.0, -0.1, 0.1)
            store(bend(model.get(name)) + way * range * (event.shiftKey ? 0.1 : 1.0), true)
        }, {passive: false})
        element.onkeydown = ({key}) => {
            const way = key === "ArrowUp" || key === "ArrowRight" ? 1 : key === "ArrowDown" || key === "ArrowLeft" ? -1 : 0
            if (way !== 0 && !dead(element)) {store(bend(model.get(name)) + way * range * 0.025, false)}
        }
        element.addEventListener("pointerenter", ({buttons}) => {
            if (buttons !== 0 || dead(element)) {return}
            hovered = true
            show()
            resting = setTimeout(() => showTip(element, name), 1000)
        })
        element.addEventListener("pointerleave", () => {
            hovered = false
            show()
            hideTip()
        })
        valueMenu(element, () => name)
        return place(element, box)
    }
    const isBipolar = (name: string): boolean => ["n", "outputGain"].includes(specOf(name).key) || specOf(name).min < 0.0 && specOf(name).max > 0.0 && specOf(name).unit !== "glide" && specOf(name).unit !== "rate"
    const dial = (bound: Bound): HTMLElement => {
        const [size, bipolar] = [bound.box[2], isBipolar(bound.name)]
        const {element, draw} = canvas(size, size)
        return continuous(element, bound, true, (unit, look) => draw(graphics => knob(graphics, size, unit, bipolar, look)))
    }
    const upright = (bound: Bound): HTMLElement => {
        const [_x, _y, width, height] = bound.box
        const {element, draw} = canvas(width, height)
        return continuous(element, bound, true, (unit, look) => draw(graphics => fader(graphics, width, height, unit, look)))
    }
    const lying = (bound: Bound): HTMLElement => {
        const [_x, _y, width, height] = bound.box
        const {element, draw} = canvas(width, height)
        const bipolar = isBipolar(bound.name)
        return continuous(element, bound, false, (unit, look) => draw(graphics => slider(graphics, width, height, unit, bipolar, look)))
    }

    const label = (text: string | Provider<string>, box: Box, className = "", enabled: Provider<boolean> = always): HTMLElement => {
        const element: HTMLElement = <div className={`label ${className}`}/>
        if (typeof text === "string") {element.textContent = text} else {watch(text, value => element.textContent = value)}
        if (enabled !== always) {watch(enabled, value => element.classList.toggle("disabled", !value))}
        return place(element, box)
    }
    const ruled = (text: string, box: Box, enabled: Provider<boolean> = always): HTMLElement => label(text, box, "ruled", enabled)

    const button = (text: string | Provider<string>, box: Box, action: Procedure<HTMLElement>, enabled: Provider<boolean> = always): HTMLElement => {
        const element = label(text, box, "button", enabled)
        element.onpointerdown = event => {if (isPress(event) && !dead(element)) {action(element)}}
        return element
    }
    const toggle = (name: string, text: string | Provider<string>, box: Box, enabled: Provider<boolean> = always): HTMLElement => {
        const element = button(text, box, () => {
            model.flip(name)
            refresh()
        }, enabled)
        watch(() => model.isOn(name), value => element.classList.toggle("on", value))
        element.oncontextmenu = switchMenu(name)
        return element
    }
    const switchMenu = (name: string) => (event: MouseEvent): void => {
        event.preventDefault()
        event.stopPropagation()
        const entries = hosted(name)
        if (entries.length > 1) {popup(pointOf(event), specOf(name).title, entries.slice(1))}
    }
    const light = (name: string, shape: Icon, box: Box, enabled: Provider<boolean> = always): HTMLElement => {
        const element: HTMLElement = <div className="light">{icon(shape)}</div>
        element.setAttribute("aria-label", specOf(name).title)
        element.onpointerdown = event => {
            if (!isPress(event) || dead(element)) {return}
            model.flip(name)
            refresh()
        }
        element.oncontextmenu = switchMenu(name)
        watch(() => model.isOn(name), value => element.classList.toggle("on", value))
        if (enabled !== always) {watch(enabled, value => element.classList.toggle("disabled", !value))}
        return place(element, box)
    }
    const menuButton = (text: Provider<string>, box: Box, open: Procedure<HTMLElement>, enabled: Provider<boolean> = always): HTMLElement => {
        const element = label(text, box, "menu-button", enabled)
        element.onpointerdown = event => {if (isPress(event) && !dead(element)) {open(element)}}
        return element
    }
    // one of a few, one above the other, dragging runs through them
    const list = (name: string, choices: ReadonlyArray<string>, box: Box, enabled: Provider<boolean> = always): HTMLElement => {
        const items: ReadonlyArray<HTMLElement> = choices.map(choice => <div>{choice}</div>)
        const element: HTMLElement = <div className="list">{items}</div>
        watch(() => model.get(name), value => items.forEach((item, index) => item.classList.toggle("on", index === value)))
        if (enabled !== always) {watch(enabled, value => element.classList.toggle("disabled", !value))}
        const pick = ({clientY}: PointerEvent): void => {
            const {top, height} = element.getBoundingClientRect()
            const next = clamp(Math.floor((clientY - top) / height * choices.length), 0, choices.length - 1)
            if (next === model.get(name)) {return}
            context.edit(() => model.set(name, next), false)
            refresh()
        }
        drag(element, event => {
            pick(event)
            return pick
        })
        element.oncontextmenu = switchMenu(name)
        return place(element, box)
    }
    type Jog = {
        readonly text: Provider<string>, readonly step: Procedure<-1 | 1>, readonly menu: Procedure<HTMLElement>
        readonly enabled?: Provider<boolean>, readonly className?: string
    }
    const stepper = (box: Box, {text, step, menu, enabled = always, className = ""}: Jog): HTMLElement => {
        const [left, right]: ReadonlyArray<HTMLElement> = [<i>{icon("left")}</i>, <i>{icon("right")}</i>]
        const middle: HTMLElement = <span/>
        const element: HTMLElement = <div className={`jog ${className}`}>{left}{middle}{right}</div>
        watch(text, value => middle.textContent = value)
        if (enabled !== always) {watch(enabled, value => element.classList.toggle("disabled", !value))}
        element.onpointerdown = event => {
            if (event.button !== 0 || dead(element)) {return}
            const target = event.target as Node
            const way = left.contains(target) ? -1 : right.contains(target) ? 1 : 0
            if (way === 0 || event.ctrlKey) {return menu(element)}
            step(way)
            refresh()
        }
        element.oncontextmenu = event => {
            event.preventDefault()
            event.stopPropagation()
            if (!dead(element)) {menu(element)}
        }
        return place(element, box)
    }
    // the arrows run in a circle, `order` is another than that of the numbers
    const jog = (name: string, box: Box, {enabled, order, title}: {readonly enabled?: Provider<boolean>, readonly order?: ReadonlyArray<readonly [int, string] | null>, readonly title?: string} = {}): HTMLElement => {
        const spec = specOf(name)
        const values = order?.flatMap(entry => entry === null ? [] : [entry[0]]) ?? Array.from({length: spec.max - spec.min + 1}, (_, index) => spec.min + index)
        const entries = order ?? values.map(value => [value, print(spec, value)] as const)
        const at = (): int => values.indexOf(Math.round(model.get(name)))
        return stepper(box, {
            enabled,
            text: () => model.text(name),
            step: way => model.change(name, values[(at() + way + values.length) % values.length]),
            menu: element => popup(element, title ?? spec.title, [
                ...entries.map((entry): Entry => entry === null ? null
                    : {label: entry[1], checked: entry[0] === Math.round(model.get(name)), action: () => model.change(name, entry[0])}),
                ...hosted(name)
            ])
        })
    }
    // a number in the colour of the values, to drag and to type
    const number = (name: string, box: Box): HTMLElement => {
        const {min, max} = specOf(name)
        const element = label(() => model.get(name).toFixed(2), box, "number")
        drag(element, () => {
            let value = model.get(name)
            return ({movementY, shiftKey}) => {
                value = clamp(value - movementY / 150.0 * (max - min) * (shiftKey ? 0.1 : 1.0), min, max)
                if (Math.round(value) !== model.get(name)) {context.edit(() => model.set(name, Math.round(value)), false)}
                refresh()
            }
        })
        element.ondblclick = () => typeIn(element, model.get(name).toFixed(2), text => {
            const value = parse(specOf(name), text)
            if (isDefined(value)) {model.change(name, value)}
        })
        valueMenu(element, () => name)
        return element
    }
    // a text field over a control, Enter takes what is typed
    const typeIn = (over: HTMLElement, text: string, take: Procedure<string>, className = ""): void => {
        const input: HTMLInputElement = <input className={`over ${className}`} value={text}/>
        let open = true
        const close = (taken: boolean): void => {
            if (!open) {return}
            open = false
            input.remove()
            if (taken) {
                take(input.value)
                refresh()
            }
        }
        input.onkeydown = event => {
            event.stopPropagation()
            if (event.key === "Enter") {close(true)} else if (event.key === "Escape") {close(false)}
        }
        input.onblur = () => close(true)
        root.append(place(input, boxOf(over)))
        input.focus()
        input.select()
    }

    // a ratio in three groups of digits: up to 32 or down to one 32nd, written with a minus
    const ratio = (name: string, [x, y, width, height]: Box, select: Exec): HTMLElement => {
        const Edge = 1e-5
        let negative = model.get(name) < 0.0
        const digits = (): readonly [int, int, int] => {
            const value = model.get(name)
            if (Math.abs(value) >= Edge) {negative = value < 0.0}
            const all = Math.round(2.0 ** Math.abs(value) * 10000.0)
            const whole = Math.floor(all / 10000)
            return [negative ? -whole : whole, Math.floor(all / 100) % 100, all % 100]
        }
        const write = ([whole, high, low]: readonly [int, int, int], joined: boolean): void => {
            const size = Math.abs(whole)
            const value = size >= 32 ? 5.0 : Math.log2(size + high / 100.0 + low / 10000.0)
            negative = whole < 0
            context.edit(() => model.set(name, negative ? -value : value), !joined)
            refresh()
            show()
        }
        const moved = ([whole, high, low]: readonly [int, int, int], slot: int, by: int): readonly [int, int, int] => {
            if (slot === 1) {return [whole, clamp(high + by, 0, 99), low]}
            if (slot === 2) {return [whole, high, clamp(low + by, 0, 99)]}
            const next = whole + by
            // there is no nothing between 1 and -1
            const passed = whole > 0 && next <= 0 ? next - 1 : whole < 0 && next >= 0 ? next + 1 : next
            return [clamp(passed, -32, 32), high, low]
        }
        const text: HTMLElement = <pre/>
        const slots: ReadonlyArray<HTMLElement> = [<b/>, <b/>, <b/>]
        const field: HTMLElement = <div className="digits">{slots}{text}</div>
        const show = (): void => {
            const [whole, high, low] = digits()
            text.textContent = `${String(whole).padStart(3)}.${String(high).padStart(2, "0")}${String(low).padStart(2, "0")} `
        }
        let patch = model.patch.getValue()
        watch(() => `${model.get(name)}|${model.patch.getValue()}`, () => {
            // what is neither above nor below 1 begins above it with a patch
            if (patch !== model.patch.getValue()) {negative = false}
            patch = model.patch.getValue()
            show()
        })
        const slotWidth = Math.floor((width - 2) / 3)
        slots.forEach((slot, index) => place(slot, [index * slotWidth, 0, index === 2 ? width - 2 - 2 * slotWidth : slotWidth, height - 22]))
        const slotAt = ({clientX}: PointerEvent): int => {
            const {left, width} = field.getBoundingClientRect()
            return clamp(Math.floor((clientX - left) / width * 3.0), 0, 2)
        }
        let pressed = -1
        const mark = (slot: int): void => slots.forEach((element, index) => element.classList.toggle("on", index === slot))
        field.addEventListener("pointermove", event => {if (pressed < 0) {mark(slotAt(event))}})
        field.addEventListener("pointerleave", () => {if (pressed < 0) {mark(-1)}})
        let dragged = false
        drag(field, event => {
            select()
            const [from, top] = [digits(), event.clientY]
            pressed = slotAt(event)
            dragged = false
            mark(pressed)
            return ({clientY, shiftKey}) => {
                const by = Math.round((top - clientY) / ((pressed === 0 ? 8.0 : 4.0) / (shiftKey ? 0.25 : 1.0)))
                if (by === 0 && !dragged) {return}
                dragged = true
                write(moved(from, pressed, by), true)
                showTip(whole, name)
            }
        }, () => {
            pressed = -1
            if (dragged) {return}
            typeIn(field, model.text(name).replace(/ x$/, "").replace(/^1\//, "-"), typed => {
                const value = typed.trim() === "" ? model.initial(name) : parse(specOf(name), typed)
                if (!isDefined(value)) {return}
                negative = value < 0.0 || /^(-|1\/)/.test(typed.trim())
                model.change(name, value)
                show()
            }, "ratio")
        })
        valueMenu(field, () => name)
        const arrow = (slot: int, way: -1 | 1): HTMLElement => {
            const element: HTMLElement = <div className="arrow">{icon(way > 0 ? "up" : "down")}</div>
            let timer: ReturnType<typeof setTimeout> | undefined = undefined
            const stop = (): void => {
                clearTimeout(timer)
                timer = undefined
                context.mark()
            }
            const press = (delay: int): void => {
                write(moved(digits(), slot, way), true)
                timer = setTimeout(() => press(100), delay)
            }
            element.onpointerdown = event => {
                if (!isPress(event)) {return}
                element.setPointerCapture(event.pointerId)
                context.mark()
                press(500)
            }
            element.onpointerup = stop
            element.onlostpointercapture = stop
            const wide = slot === 2 ? width - 2 - 2 * slotWidth : slotWidth
            return place(element, [2 + slot * slotWidth, way > 0 ? 1 : height - 10, wide - 2, 9])
        }
        const whole: HTMLElement = <div className="ratio">
            {place(field, [1, 11, width - 2, height - 22])}
            {[0, 1, 2].flatMap(slot => [arrow(slot, 1), arrow(slot, -1)])}
        </div>
        return place(whole, [x, y, width, height])
    }

    const plot = (box: Box, names: ReadonlyArray<string>, paint: (graphics: CanvasRenderingContext2D, width: int, height: int) => void): HTMLElement => {
        const [_x, _y, width, height] = box
        const {element, draw} = canvas(width, height)
        watch(() => names.map(model.get).join(), () => draw(graphics => paint(graphics, width, height)))
        return place(element, box)
    }
    // the steps from the top down, each from the middle to its value
    const sequence = (node: string, box: Box, enabled: Provider<boolean>): HTMLElement => {
        const [_x, _y, width, height] = box
        const names = Array.from({length: 16}, (_, index) => `${node}.lfo.steps.${index}`)
        const count = (): int => Math.round(model.get(`${node}.lfo.stepCount`))
        const {element, draw} = canvas(width, height)
        watch(() => `${names.map(model.get)}|${count()}|${model.get(`${node}.lfo.deform`)}|${enabled()}`, () => {
            element.classList.toggle("disabled", !enabled())
            draw(graphics => steps(graphics, width, height, names.slice(0, count()).map(model.get), model.get(`${node}.lfo.deform`), enabled()))
        })
        const rowAt = ({clientY}: MouseEvent): int => {
            const {top, height} = element.getBoundingClientRect()
            return clamp(Math.floor((clientY - top) / height * count()), 0, count() - 1)
        }
        const write = (event: PointerEvent): void => {
            const {left, width} = element.getBoundingClientRect()
            const name = names[rowAt(event)]
            context.edit(() => model.set(name, clamp((event.clientX - left) / width, 0.0, 1.0) * 2.0 - 1.0), false)
            refresh()
            showTip(element, name)
        }
        drag(element, event => {
            write(event)
            return write
        })
        let row = 0
        element.addEventListener("contextmenu", event => row = rowAt(event), {capture: true})
        valueMenu(element, () => names[row], [{label: "Clear All Steps", action: () => context.edit(() => names.forEach(name => model.set(name, 0)))}])
        return place(element, box)
    }
    const levels = (box: Box, horizontal: boolean, read: Provider<readonly [number, number]>): readonly [HTMLElement, Exec] => {
        const [_x, _y, width, height] = box
        const {element, draw} = canvas(width, height)
        let last = ""
        const update = (): void => {
            const pair = read()
            const next = pair.map(level => Math.round(Math.cbrt(level) * 400.0)).join()
            if (next === last) {return}
            last = next
            draw(graphics => meter(graphics, width, height, pair, horizontal))
        }
        update()
        return [place(element, box), update]
    }
    return {
        watch, refresh, own, nested, release, pointOf, popup, isPress, dial, upright, lying, label, ruled, button, toggle, light, menuButton, list,
        stepper, jog, number, ratio, plot, sequence, levels, hideTip, closeMenu: () => closeMenu()
    }
}
