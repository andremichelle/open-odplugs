import {isDefined, Optional} from "@opendaw/lib-std"
import {Desk} from "./desk"
import {svg} from "./knob"
import {Cable, Module, Slot, Slots} from "./model"
import {Cell} from "./spec"

export type Point = { readonly x: number, readonly y: number }

/** cables that carry the value of the chunk before, because they close a loop */
export const lateCables = (modules: ReadonlyArray<Module>, cables: ReadonlyArray<Cable>): ReadonlySet<string> => {
    const [late, done, open] = [new Set<string>(), new Set<string>(), new Set<string>()]
    const visit = (uuid: string): void => {
        open.add(uuid)
        cables.filter(({target}) => target.module === uuid).forEach(({uuid: cable, source}) => {
            if (open.has(source.module)) {late.add(cable)} else if (!done.has(source.module)) {visit(source.module)}
        })
        open.delete(uuid)
        done.add(uuid)
    }
    const isOut = ({spec: {kind}}: Module): boolean => kind.name === "Out"
    ;[...modules.filter(isOut), ...modules].forEach(({uuid}) => {if (!done.has(uuid)) {visit(uuid)}})
    return late
}

/** the middle of a slot on the grid */
export const centerOf = (desk: Desk, {module: uuid, name, isInput}: Slot): Optional<Point> => {
    const module = desk.model.moduleOf(uuid)
    if (!isDefined(module)) {return undefined}
    const {spec, x, y} = module
    const row = (isInput ? spec.inputs : spec.outputs).findIndex(slot => slot.name === name)
    return row < 0 ? undefined : {x: (isInput ? x : x + spec.width) * Cell, y: (y + 1.5 + row) * Cell}
}

const curve = (from: Point, to: Point): string => {
    const reach = Math.max(28, Math.abs(to.x - from.x) * 0.5)
    return `M${from.x} ${from.y}C${from.x + reach} ${from.y} ${to.x - reach} ${to.y} ${to.x} ${to.y}`
}

/** `shown` lies over the modules, `felt` below them and takes the pointer */
export type Cables = ReturnType<typeof Cables>
export const Cables = (desk: Desk) => {
    const [shown, felt] = ["shown", "felt"].map(name => svg("svg", {class: `cables ${name}`, fill: "none"}))
    const views = new Map<string, { readonly path: SVGPathElement, readonly hit: SVGPathElement }>()
    return {
        shown, felt,
        update: (): void => {
            const {modules, cables} = desk.model.patch
            const late = lateCables(modules, cables)
            Array.from(views).filter(([uuid]) => !cables.some(cable => cable.uuid === uuid)).forEach(([uuid, {path, hit}]) => {
                path.remove()
                hit.remove()
                views.delete(uuid)
            })
            cables.forEach(({uuid, source, target}) => {
                const known = views.get(uuid)
                const view = known ?? {path: svg("path", {}), hit: svg("path", {"data-cable": uuid})}
                if (!isDefined(known)) {
                    views.set(uuid, view)
                    shown.append(view.path)
                    felt.append(view.hit)
                }
                const [from, to] = [centerOf(desk, source), centerOf(desk, target)]
                const module = desk.model.moduleOf(source.module)
                if (!isDefined(from) || !isDefined(to) || !isDefined(module)) {return}
                const line = curve(from, to)
                view.path.setAttribute("d", line)
                view.hit.setAttribute("d", line)
                view.path.setAttribute("stroke", desk.colorOf(Slots.specOf(module, source)?.signal ?? "sound"))
                view.path.classList.toggle("late", late.has(uuid))
            })
        },
        light: (uuids: ReadonlyArray<string>): void => views.forEach(({path}, uuid) => path.classList.toggle("bold", uuids.includes(uuid)))
    }
}

type Host = {
    readonly root: HTMLElement
    readonly grid: HTMLElement
    /** the layer of the grid the picker and the loose cables are drawn in */
    readonly layer: HTMLElement
    readonly cables: Cables
    readonly toWorld: (event: { readonly clientX: number, readonly clientY: number }) => Point
    readonly slotElements: () => ReadonlyArray<readonly [Slot, HTMLElement]>
    readonly scrollAtEdge: (event: { readonly clientX: number, readonly clientY: number }) => boolean
}

/** Chromaflow's wire picker: a slot opens its handles, the plus on the slot for a new cable, a pill for each one it has, the lines for all */
export type Picker = ReturnType<typeof Picker>
export const Picker = (desk: Desk, {root, grid, layer, cables, toWorld, slotElements, scrollAtEdge}: Host) => {
    const {model, context} = desk
    const state: { subject: Optional<Slot>, selection: Array<Cable>, wiring: boolean } = {subject: undefined, selection: [], wiring: false}
    const icon = (path: string): SVGSVGElement => svg("svg", {width: 16, height: 16, viewBox: "0 0 24 24"}, svg("path", {d: path, "fill-rule": "evenodd"}))
    const make = (className: string, ...content: ReadonlyArray<Element>): HTMLElement => {
        const element = document.createElement("div")
        element.className = className
        element.append(...content)
        return element
    }
    const all = make("all", icon("M4 5h16v2.5H4zM4 10.75h16v2.5H4zM4 16.5h16V19H4z"))
    const plus = make("new", icon("M12 0a12 12 0 1 0 0 24a12 12 0 1 0 0-24zm6 13h-5v5h-2v-5H6v-2h5V6h2v5h5z"))
    const pills = make("pills")
    const element = make("picker", all, pills, plus)
    const otherOf = ({source, target}: Cable, slot: Slot): Slot => slot.isInput ? source : target
    const hide = (): void => {
        if (!isDefined(state.subject)) {return}
        state.subject = undefined
        state.selection = []
        element.remove()
        cables.light([])
    }
    const fits = (slot: Slot, ends: ReadonlyArray<Slot>): boolean => slot.isInput !== ends[0].isInput
    // a cable is plugged in where the pointer is, a little beside a slot is near enough
    const slotNear = (event: PointerEvent, ends: ReadonlyArray<Slot>): Optional<Slot> => {
        const {x, y} = toWorld(event)
        return slotElements().filter(([slot]) => fits(slot, ends)).flatMap(([slot]) => {
            const center = centerOf(desk, slot)
            return isDefined(center) ? [{slot, distance: Math.hypot(center.x - x, center.y - y)}] : []
        }).filter(({distance}) => distance < 14).sort((a, b) => a.distance - b.distance).at(0)?.slot
    }
    const startWiring = (ends: ReadonlyArray<Slot>, event: PointerEvent, taken: ReadonlyArray<Cable>): void => {
        if (state.wiring || ends.length === 0) {return}
        hide()
        state.wiring = true
        if (taken.length > 0) {
            model.disconnect(taken, false)
            desk.changed()
        }
        const lines = ends.map(() => svg("line", {}))
        const loose = svg("svg", {class: "cables loose"}, ...lines)
        layer.append(loose)
        const fitting = slotElements().filter(([slot]) => fits(slot, ends)).map(([, dot]) => dot)
        fitting.forEach(dot => dot.classList.add("fitting"))
        root.classList.add("wiring")
        const pointer = {event, frame: 0}
        const draw = (): void => {
            const near = slotNear(pointer.event, ends)
            const {x, y} = isDefined(near) ? centerOf(desk, near) ?? toWorld(pointer.event) : toWorld(pointer.event)
            lines.forEach((line, index) => {
                const center = centerOf(desk, ends[index])
                if (!isDefined(center)) {return}
                Object.entries({x1: center.x, y1: center.y, x2: x, y2: y}).forEach(([key, value]) => line.setAttribute(key, String(value)))
            })
        }
        const loop = (): void => {
            if (scrollAtEdge(pointer.event)) {draw()}
            pointer.frame = requestAnimationFrame(loop)
        }
        const move = (event: PointerEvent): void => {
            pointer.event = event
            draw()
        }
        const end = (event: PointerEvent): void => {
            cancelAnimationFrame(pointer.frame)
            window.removeEventListener("pointermove", move)
            window.removeEventListener("pointerup", end)
            window.removeEventListener("pointercancel", end)
            loose.remove()
            fitting.forEach(dot => dot.classList.remove("fitting"))
            root.classList.remove("wiring")
            state.wiring = false
            const near = event.type === "pointerup" ? slotNear(event, ends) : undefined
            if (isDefined(near)) {
                model.connect(ends.map(slot => slot.isInput ? [near, slot] as const : [slot, near] as const), false)
            }
            context.mark()
            desk.changed()
        }
        draw()
        loop()
        window.addEventListener("pointermove", move)
        window.addEventListener("pointerup", end)
        window.addEventListener("pointercancel", end)
    }
    const pillOf = (cable: Cable): HTMLElement => {
        const {source, target} = cable
        const colors = [source, target].map(slot => {
            const module = model.moduleOf(slot.module)
            return desk.colorOf((isDefined(module) ? Slots.specOf(module, slot)?.signal : undefined) ?? "sound")
        })
        const pill = make("pill", svg("svg", {width: 32, height: 16}, svg("path", {d: "M8 8H24", "stroke-width": 1.5}),
            svg("circle", {cx: 8, cy: 8, r: 4, fill: colors[0]}), svg("circle", {cx: 24, cy: 8, r: 4, fill: colors[1]})))
        const light = (hovered: ReadonlyArray<Cable>): void => cables.light([...state.selection, ...hovered].map(({uuid}) => uuid))
        pill.onpointerenter = () => light([cable])
        pill.onpointerleave = () => light([])
        pill.onpointerdown = event => {
            event.stopPropagation()
            if (event.button !== 0) {return}
            const isChosen = state.selection.includes(cable)
            if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) {
                state.selection = isChosen ? state.selection.filter(other => other !== cable) : [...state.selection, cable]
                pill.classList.toggle("selected", !isChosen)
                return light([cable])
            }
            const taken = isChosen ? state.selection : [...state.selection, cable]
            const {subject} = state
            if (isDefined(subject)) {startWiring(taken.map(cable => otherOf(cable, subject)), event, taken)}
        }
        return pill
    }
    const showFor = (slot: Slot): void => {
        const center = centerOf(desk, slot)
        if (!isDefined(center)) {return}
        hide()
        state.subject = slot
        // by the direction a cable leaves, so the pills do not cross
        const angleOf = (cable: Cable): number => {
            const other = centerOf(desk, otherOf(cable, slot)) ?? center
            return Math.abs(Math.atan2(other.y - center.y, other.x - center.x) - Math.PI * 0.5)
        }
        const own = model.cablesAt(slot).slice().sort((a, b) => angleOf(b) - angleOf(a))
        all.classList.toggle("hidden", own.length < 2)
        pills.classList.toggle("hidden", own.length === 0)
        pills.replaceChildren(...own.map(pillOf))
        element.classList.toggle("mirrored", slot.isInput)
        element.style.left = `${center.x}px`
        element.style.top = `${center.y}px`
        layer.append(element)
    }
    const subjectCables = (): ReadonlyArray<Cable> => isDefined(state.subject) ? model.cablesAt(state.subject) : []
    all.onpointerenter = () => cables.light(subjectCables().map(({uuid}) => uuid))
    all.onpointerleave = () => cables.light(state.selection.map(({uuid}) => uuid))
    all.onpointerdown = event => {
        event.stopPropagation()
        const {subject} = state
        if (event.button === 0 && isDefined(subject)) {startWiring(subjectCables().map(cable => otherOf(cable, subject)), event, subjectCables())}
    }
    plus.onpointerdown = event => {
        event.stopPropagation()
        if (event.button === 0 && isDefined(state.subject)) {startWiring([state.subject], event, [])}
    }
    element.onpointerleave = hide
    const slotOf = (target: Optional<EventTarget>): Optional<Slot> => {
        if (!(target instanceof HTMLElement) || !target.classList.contains("slot")) {return undefined}
        const {slot: name, side} = target.dataset
        const module = target.closest<HTMLElement>("[data-uuid]")?.dataset.uuid
        return isDefined(name) && isDefined(module) ? {module, name, isInput: side === "in"} : undefined
    }
    grid.addEventListener("pointerover", event => {
        if (state.wiring || event.buttons !== 0) {return}
        const slot = slotOf(event.target ?? undefined)
        if (isDefined(slot)) {return showFor(slot)}
        // the pointer can leave the handles faster than they hear of it
        if (event.target instanceof Node && !element.contains(event.target)) {hide()}
    })
    // a finger has no hover
    grid.addEventListener("pointerdown", event => {
        const slot = slotOf(event.target ?? undefined)
        if (!isDefined(slot) || event.button !== 0) {return}
        event.stopPropagation()
        startWiring([slot], event, [])
    }, {capture: true})
    return {hide, isWiring: (): boolean => state.wiring}
}
