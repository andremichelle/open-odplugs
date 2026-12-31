import css from "./Window.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {Exec, int, isDefined, Option, Optional, Provider, tryCatch} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Cables, centerOf, Picker, Point} from "./cables"
import {Column} from "./column"
import {Desk} from "./desk"
import {Dial} from "./knob"
import {Copied, Copies, MacroCount, Module, Slot, Slots} from "./model"
import {ModuleView} from "./module"
import {Cell, Groups, MaxModules, Modules, ModuleSpec} from "./spec"

const className = Html.adoptStyleSheet(css, "SynthkitWindow")
export const WindowSize = {width: 1240, height: 760, resizable: true, minWidth: 860, minHeight: 540} as const
// what the DSP shows, by the order of the modules' ids (src/lib.rs)
const [ValuesKey, WavesKey, Outputs, WaveLength] = [200, 201, 4, 64]
const [MinZoom, MaxZoom] = [0.35, 1.5]
const CopyType = "opendaw.synthkit.modules"
type Place = { readonly clientX: number, readonly clientY: number }

/** the grid of the synth: its modules, their cables, the macros along the bottom and what it all means at the right */
export const SynthkitWindow = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui, project, clipboard, shortcuts} = context
    const root: HTMLElement = <div className={className} tabIndex={0}/>
    const desk = Desk(context, root)
    const {model, state, colorOf} = desk
    const selection = new Set<string>()
    const views = new Map<string, ModuleView>()
    const view = {x: 0, y: 0}
    const cables = Cables(desk)
    const layer: HTMLElement = <div className="wiring-layer"/>
    const world: HTMLElement = <div className="world"/>
    const [bubble, marquee]: ReadonlyArray<HTMLElement> = [<div className="bubble hidden"/>, <div className="marquee hidden"/>]
    const grid: HTMLElement = <div className="grid">{world}{marquee}{bubble}</div>
    world.append(cables.felt, cables.shown, layer)

    const toWorld = ({clientX, clientY}: Place): Point => {
        const {left, top} = grid.getBoundingClientRect()
        return {x: (clientX - left - view.x) / state.zoom, y: (clientY - top - view.y) / state.zoom}
    }
    const percent: HTMLElement = <button className="trigger"/>
    const place = (): void => {
        world.style.transform = `translate(${view.x}px, ${view.y}px) scale(${state.zoom})`
        world.style.setProperty("--zoom", String(state.zoom))
        // from afar the dots stand close together
        grid.style.setProperty("--dots", String(0.4 * Math.min(1, Math.max(0.1, (state.zoom - 0.3) / 0.7))))
        const step = Cell * state.zoom
        grid.style.backgroundSize = `${step}px ${step}px`
        grid.style.backgroundPosition = `${view.x - step / 2}px ${view.y - step / 2}px`
        percent.textContent = `${Math.round(state.zoom * 100)}%`
    }
    const zoomTo = (zoom: number, {clientX, clientY}: Place): void => {
        const {left, top} = grid.getBoundingClientRect()
        const before = toWorld({clientX, clientY})
        state.zoom = Math.min(MaxZoom, Math.max(MinZoom, zoom))
        view.x = clientX - left - before.x * state.zoom
        view.y = clientY - top - before.y * state.zoom
        place()
        views.forEach(({draw}) => draw())
    }
    const middle = (): Place => {
        const {left, top, width, height} = grid.getBoundingClientRect()
        return {clientX: left + width / 2, clientY: top + height / 2}
    }
    const fit = (): void => {
        const {modules} = model.patch
        const {width, height} = grid.getBoundingClientRect()
        if (modules.length === 0 || width === 0) {return}
        const [left, top] = [Math.min(...modules.map(({x}) => x)), Math.min(...modules.map(({y}) => y))]
        const [right, bottom] = [Math.max(...modules.map(({x, spec}) => x + spec.width)), Math.max(...modules.map(({y, spec}) => y + spec.height))]
        const [w, h] = [(right - left) * Cell, (bottom - top) * Cell]
        state.zoom = Math.max(MinZoom, Math.min(1, (width - 48) / w, (height - 48) / h))
        view.x = Math.round((width - w * state.zoom) / 2 - left * Cell * state.zoom)
        view.y = Math.round((height - h * state.zoom) / 2 - top * Cell * state.zoom)
        place()
        views.forEach(({draw}) => draw())
    }
    const scrollAtEdge = ({clientX, clientY}: Place): boolean => {
        const {left, top, right, bottom} = grid.getBoundingClientRect()
        const push = (low: number, high: number): number => low < 24 ? Math.min(8, (24 - low) / 4) : high < 24 ? -Math.min(8, (24 - high) / 4) : 0
        const [x, y] = [push(clientX - left, right - clientX), push(clientY - top, bottom - clientY)]
        if (x === 0 && y === 0) {return false}
        view.x += x
        view.y += y
        place()
        return true
    }
    const slotElements = (): ReadonlyArray<readonly [Slot, HTMLElement]> => Array.from(views.values()).flatMap(({uuid, element}) =>
        Array.from(element.querySelectorAll<HTMLElement>("i.slot")).map(dot =>
            [{module: uuid, name: dot.dataset.slot ?? "", isInput: dot.dataset.side === "in"}, dot] as const))
    const picker = Picker(desk, {root, grid, layer, cables, toWorld, slotElements, scrollAtEdge})

    const select = (uuids: ReadonlyArray<string>): void => {
        selection.clear()
        uuids.forEach(uuid => selection.add(uuid))
        desk.changed()
    }
    const chosen = (): ReadonlyArray<Module> => model.patch.modules.filter(({uuid}) => selection.has(uuid))
    type Area = { readonly x: int, readonly y: int, readonly width: int, readonly height: int }
    const isFree = (area: Area, dx: int, dy: int): boolean => model.patch.modules.every(({x, y, spec: {width, height}}) =>
        area.x + dx + area.width < x || x + width < area.x + dx || area.y + dy + area.height < y || y + height < area.y + dy)
    /** how far the areas have to move together until none touches a module */
    const wayToFree = (areas: ReadonlyArray<Area>): readonly [int, int] => {
        for (let ring = 0; ring < 80; ring++) {
            for (let dy = -ring; dy <= ring; dy++) {
                for (let dx = -ring; dx <= ring; dx += Math.abs(dy) === ring ? 1 : Math.max(1, ring * 2)) {
                    if (areas.every(area => isFree(area, dx, dy))) {return [dx, dy]}
                }
            }
        }
        return [1, 1]
    }
    const nearestFree = ({width, height}: ModuleSpec, x: int, y: int): readonly [int, int] => {
        const [dx, dy] = wayToFree([{x, y, width, height}])
        return [x + dx, y + dy]
    }
    const isFull = (): boolean => {
        if (model.room() > 0) {return false}
        ui.notify(`A patch holds ${MaxModules} modules.`, "Info", grid)
        return true
    }
    const add = (spec: ModuleSpec, x: int, y: int, from?: Slot): void => {
        if (isFull()) {return}
        const uuid = model.add(spec, x, y, from)
        if (isDefined(uuid)) {select([uuid])}
    }

    // moving modules by their title or any place without a control
    const startMoving = (uuid: string, event: PointerEvent): void => {
        if (event.shiftKey) {
            if (selection.has(uuid)) {selection.delete(uuid)} else {selection.add(uuid)}
            return desk.changed()
        }
        const wasSelected = selection.has(uuid)
        if (!wasSelected) {select([uuid])}
        const start = toWorld(event)
        const starts = chosen()
        const pointer = {event, frame: 0, dx: 0, dy: 0, moved: false}
        const update = (): void => {
            const {x, y} = toWorld(pointer.event)
            const [dx, dy] = [Math.round((x - start.x) / Cell), Math.round((y - start.y) / Cell)]
            if (dx === pointer.dx && dy === pointer.dy) {return}
            Object.assign(pointer, {dx, dy, moved: true})
            model.move(starts.map(module => ({module, x: module.x + dx, y: module.y + dy})), false)
            desk.changed()
        }
        follow(event, (event, isEnd) => {
            pointer.event = event
            update()
            if (!isEnd) {return}
            if (pointer.moved) {context.mark()} else if (wasSelected) {select([uuid])}
        }, update)
    }
    /** calls `each` until the pointer is up, the grid scrolls while it is at an edge */
    const follow = (first: PointerEvent, each: (event: PointerEvent, isEnd: boolean) => void, scrolled: Optional<Exec>): void => {
        const pointer = {event: first, frame: 0}
        const loop = (): void => {
            if (isDefined(scrolled) && scrollAtEdge(pointer.event)) {scrolled()}
            pointer.frame = requestAnimationFrame(loop)
        }
        const move = (event: PointerEvent): void => {
            pointer.event = event
            each(event, false)
        }
        const end = (event: PointerEvent): void => {
            cancelAnimationFrame(pointer.frame)
            window.removeEventListener("pointermove", move)
            window.removeEventListener("pointerup", end)
            window.removeEventListener("pointercancel", end)
            each(event, true)
        }
        window.addEventListener("pointermove", move)
        window.addEventListener("pointerup", end)
        window.addEventListener("pointercancel", end)
        loop()
    }
    const startMarquee = (event: PointerEvent): void => {
        const start = toWorld(event)
        const kept = Array.from(selection)
        const update = (event: PointerEvent, isEnd: boolean): void => {
            const now = toWorld(event)
            const [x0, x1, y0, y1] = [Math.min(start.x, now.x), Math.max(start.x, now.x), Math.min(start.y, now.y), Math.max(start.y, now.y)]
            marquee.classList.toggle("hidden", isEnd || (x1 - x0 < 3 && y1 - y0 < 3))
            Object.assign(marquee.style, {
                left: `${x0 * state.zoom + view.x}px`, top: `${y0 * state.zoom + view.y}px`,
                width: `${(x1 - x0) * state.zoom}px`, height: `${(y1 - y0) * state.zoom}px`
            })
            select([...kept, ...model.patch.modules.filter(({x, y, spec}) => x * Cell < x1 && (x + spec.width) * Cell > x0
                && y * Cell < y1 && (y + spec.height) * Cell > y0).map(({uuid}) => uuid)])
        }
        follow(event, update, undefined)
    }
    const startPanning = (event: PointerEvent): void => {
        const start = {x: view.x - event.clientX, y: view.y - event.clientY}
        const drag = {isMoving: false}
        follow(event, ({clientX, clientY}, isEnd) => {
            drag.isMoving ||= Math.hypot(clientX - event.clientX, clientY - event.clientY) >= 3
            grid.classList.toggle("panning", drag.isMoving && !isEnd)
            if (drag.isMoving) {
                view.x = start.x + clientX
                view.y = start.y + clientY
                place()
            } else if (isEnd && event.button === 0) {
                select([])
            }
        }, undefined)
    }
    grid.addEventListener("pointerdown", event => {
        if (event.button === 1) {
            event.preventDefault()
            return startPanning(event)
        }
        if (event.button !== 0 || event.ctrlKey || !(event.target instanceof Element)) {return}
        picker.hide()
        const uuid = event.target.closest<HTMLElement>("section.module")?.dataset.uuid
        if (isDefined(uuid)) {return startMoving(uuid, event)}
        // the empty board: a drag moves it, with Shift it selects, a click selects nothing
        if (event.shiftKey) {startMarquee(event)} else {startPanning(event)}
    })
    grid.addEventListener("wheel", event => {
        event.preventDefault()
        picker.hide()
        if (event.ctrlKey || event.metaKey) {return zoomTo(state.zoom * Math.exp(-event.deltaY * 0.01), event)}
        const factor = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 24 : 1
        view.x -= (event.shiftKey && event.deltaX === 0 ? event.deltaY : event.deltaX) * factor
        view.y -= (event.shiftKey && event.deltaX === 0 ? 0 : event.deltaY) * factor
        place()
    }, {passive: false})

    // the number a cable carries
    const live: { values: Float32Array, waves: Float32Array, rows: ReadonlyMap<string, int> } = {
        values: new Float32Array(0), waves: new Float32Array(0), rows: new Map()
    }
    const hovered: { cable: Optional<string>, at: number } = {cable: undefined, at: 0}
    const tell = (): void => {
        const cable = model.patch.cables.find(({uuid}) => uuid === hovered.cable)
        bubble.classList.toggle("hidden", !isDefined(cable))
        if (!isDefined(cable)) {return}
        const module = model.moduleOf(cable.source.module)
        const row = live.rows.get(cable.source.module)
        if (!isDefined(module) || !isDefined(row)) {return}
        const output = module.spec.outputs.findIndex(({name}) => name === cable.source.name)
        const value = live.values[row * Outputs + output] ?? 0
        const isPitch = Slots.specOf(module, cable.source)?.signal === "pitch"
        bubble.textContent = Math.abs(value) >= 100 || isPitch ? String(Math.round(value * 10) / 10) : value.toFixed(2)
    }
    cables.felt.addEventListener("pointermove", event => {
        const uuid = event.target instanceof Element ? event.target.getAttribute("data-cable") : null
        if (uuid === null || picker.isWiring() || event.buttons !== 0) {return}
        const {left, top} = grid.getBoundingClientRect()
        bubble.style.left = `${event.clientX - left}px`
        bubble.style.top = `${event.clientY - top}px`
        if (hovered.cable !== uuid) {
            hovered.cable = uuid
            cables.light([uuid])
            tell()
        }
    })
    cables.felt.addEventListener("pointerout", () => {
        if (!isDefined(hovered.cable)) {return}
        hovered.cable = undefined
        cables.light([])
        tell()
    })
    desk.menus.set(cables.felt, () => {
        const cable = model.patch.cables.find(({uuid}) => uuid === hovered.cable)
        return isDefined(cable) ? [{label: "Remove Cable", action: () => {
            model.disconnect([cable], true)
            desk.changed()
        }}] : []
    })

    // the list of modules: a click puts one on the grid, or it is dragged to its place, also onto an output
    const entryOf = (spec: ModuleSpec): HTMLElement => {
        const dot: HTMLElement = <i/>
        dot.style.backgroundColor = colorOf(spec.signal)
        const entry: HTMLElement = <div className="entry">{dot}{spec.title}</div>
        entry.onpointerdown = event => {
            if (event.button !== 0 || event.ctrlKey || isFull()) {return}
            const ghost: HTMLElement = <div className="ghost">{spec.title}</div>
            Object.assign(ghost.style, {width: `${spec.width * Cell}px`, height: `${spec.height * Cell}px`, color: colorOf(spec.signal)})
            const start = {x: event.clientX, y: event.clientY}
            const target = (event: PointerEvent): Optional<{ x: int, y: int, from?: Slot }> => {
                const {left, top, right, bottom} = grid.getBoundingClientRect()
                if (event.clientX < left || event.clientX > right || event.clientY < top || event.clientY > bottom) {return undefined}
                const {x, y} = toWorld(event)
                const from = spec.inputs.length === 0 ? undefined : slotElements().map(([slot]) => slot).filter(({isInput}) => !isInput).find(slot => {
                    const center = centerOf(desk, slot)
                    return isDefined(center) && Math.hypot(center.x - x, center.y - y) < 20
                })
                const center = isDefined(from) ? centerOf(desk, from) : undefined
                if (isDefined(from) && isDefined(center)) {
                    const [free, row] = nearestFree(spec, center.x / Cell + 2, Math.round(center.y / Cell - 1.5))
                    return {x: free, y: row, from}
                }
                return {x: Math.round(x / Cell - spec.width / 2), y: Math.round(y / Cell - 0.5)}
            }
            follow(event, (event, isEnd) => {
                const isClick = Math.hypot(event.clientX - start.x, event.clientY - start.y) < 4
                const found = target(event)
                if (isEnd) {
                    ghost.remove()
                    if (event.type !== "pointerup") {return}
                    if (isClick) {
                        const {x, y} = toWorld(middle())
                        return add(spec, ...nearestFree(spec, Math.round(x / Cell - spec.width / 2), Math.round(y / Cell - spec.height / 2)))
                    }
                    return isDefined(found) ? add(spec, found.x, found.y, found.from) : undefined
                }
                if (isClick || !isDefined(found)) {return ghost.remove()}
                Object.assign(ghost.style, {left: `${found.x * Cell}px`, top: `${found.y * Cell}px`})
                ghost.classList.toggle("plugged", isDefined(found.from))
                if (!ghost.isConnected) {layer.append(ghost)}
            }, undefined)
        }
        return entry
    }
    const list: HTMLElement = (
        <nav>{Groups.map(group => <div><h4>{group}</h4>{Modules.filter(spec => spec.group === group).map(entryOf)}</div>)}</nav>
    )

    const voices: HTMLElement = <div className="number"/>
    const setVoices = (count: number, mark: boolean): void => {
        model.setVoices(Math.min(16, Math.max(1, Math.round(count))), mark)
        desk.changed()
    }
    desk.draggable(voices, false, () => {
        const start = model.patch.voices
        return {move: pixels => setVoices(start + pixels / 8, false), end: () => context.mark()}
    })
    voices.ondblclick = () => desk.enter(voices, String(model.patch.voices), text => {
        const typed = Number.parseInt(text)
        if (Number.isFinite(typed)) {setVoices(typed, true)}
    })
    lifecycle.own(ui.tooltip(voices, () => "Notes at once. With 1 the synth is mono"))

    const column = Column(desk, () => Array.from(selection))
    // a macro that is picked opens the column, what the switch says goes for both
    const columnState: { isOpen: boolean, isOpenForMacro: boolean, picked: Optional<int> } = {isOpen: true, isOpenForMacro: true, picked: undefined}
    const isColumnOpen = (): boolean => isDefined(state.picked) ? columnState.isOpenForMacro : columnState.isOpen
    const explain: HTMLElement = <button className="toggle"><i/>Explain</button>
    const showColumn = (): void => {
        if (columnState.picked !== state.picked) {
            columnState.picked = state.picked
            columnState.isOpenForMacro = true
        }
        const isOpen = isColumnOpen()
        column.element.classList.toggle("hidden", !isOpen)
        explain.classList.toggle("active", isOpen)
    }
    explain.onclick = () => {
        const isOpen = !isColumnOpen()
        Object.assign(columnState, {isOpen, isOpenForMacro: isOpen})
        showColumn()
    }
    percent.onclick = () => zoomTo(1, middle())

    const macros = Array.from({length: MacroCount}, (_, index) => {
        const [name, count]: ReadonlyArray<HTMLElement> = [<span/>, <b/>]
        const button: HTMLElement = <button>{name}{count}</button>
        const parameter = context.parameters.number(`macro${index + 1}`)
        const dial = Dial()
        const turn = ui.parameter(<div className="turn">{dial.element}</div>, parameter, {flyout: true})
        lifecycle.own(parameter.catchupAndSubscribe(() => dial.set(parameter.getControlledUnitValue(), parameter.anchor, 0)))
        const element: HTMLElement = <div className="macro">{turn}{button}</div>
        button.onclick = () => desk.pick(state.picked === index ? undefined : index)
        desk.menus.set(button, () => ui.automationEntries(parameter))
        return {
            element, update: (): void => {
                const moves = model.patch.links.filter(({macro}) => macro === index).length
                const isNamed = model.patch.names[index] !== ""
                name.textContent = model.macroName(index)
                count.textContent = String(moves)
                element.classList.toggle("used", moves > 0 || isNamed)
                element.classList.toggle("picked", state.picked === index)
            }
        }
    })

    const update = (): void => {
        const {modules} = model.patch
        Array.from(views).filter(([uuid]) => !isDefined(model.moduleOf(uuid))).forEach(([uuid, {element}]) => {
            element.remove()
            views.delete(uuid)
            selection.delete(uuid)
        })
        modules.forEach(module => {
            const known = views.get(module.uuid)
            const view = known ?? ModuleView(desk, module)
            if (!isDefined(known)) {
                views.set(module.uuid, view)
                world.insertBefore(view.element, cables.shown)
                desk.menus.set(view.element, () => moduleEntries(module.uuid))
            }
            view.update(module)
            view.element.classList.toggle("selected", selection.has(module.uuid))
        })
        live.rows = new Map(modules.map(({uuid}) => uuid).sort().map((uuid, row) => [uuid, row]))
        cables.update()
        macros.forEach(({update}) => update())
        voices.textContent = String(model.patch.voices)
        root.classList.toggle("picking", isDefined(state.picked))
        showColumn()
        column.update()
    }
    desk.onChange(update)

    const removeSelected = (): boolean => {
        const removable = chosen().filter(module => !model.isFixed(module))
        if (removable.length === 0) {return false}
        model.remove(removable)
        desk.changed()
        return true
    }
    const paste = (copied: Copied, at?: Point): void => {
        if (copied.modules.length === 0 || isFull()) {return}
        const [left, top] = [Math.min(...copied.modules.map(({x}) => x)), Math.min(...copied.modules.map(({y}) => y))]
        const [toX, toY] = isDefined(at) ? [Math.round(at.x / Cell) - left, Math.round(at.y / Cell) - top] : [0, 0]
        const [dx, dy] = wayToFree(copied.modules.flatMap(({kind, x, y}) => {
            const spec = Modules.find(spec => spec.kind.name === kind)
            return isDefined(spec) ? [{x: x + toX, y: y + toY, width: spec.width, height: spec.height}] : []
        }))
        select(model.paste(copied, toX + dx, toY + dy))
    }
    const canCopy = (): boolean => chosen().some(module => !model.isFixed(module))
    const duplicate = (): boolean => {
        if (!canCopy()) {return false}
        paste(model.copy(chosen()))
        return true
    }
    const selectAll = (): boolean => {
        select(model.patch.modules.map(({uuid}) => uuid))
        return true
    }
    const moduleEntries = (uuid: string): ReadonlyArray<PluginEditorContext.MenuEntry> => {
        if (!selection.has(uuid)) {select([uuid])}
        const can = canCopy()
        return [
            {label: "Copy", selectable: can, action: () => clipboard.write(CopyType, model.copy(chosen()))},
            {label: "Duplicate", selectable: can, shortcut: "duplicate", action: duplicate},
            {label: "Delete", selectable: can, shortcut: "delete", separatorBefore: true, action: removeSelected}
        ]
    }
    desk.menus.set(grid, () => {
        const at = pointer.world
        return [
            {label: "Paste", selectable: clipboard.pastable(CopyType, Copies.isCopied), action: () => clipboard.paste(CopyType, Copies.isCopied, copied => paste(copied, at))},
            {label: "Select All", shortcut: "select-all", action: selectAll},
            {label: "Show Everything", separatorBefore: true, action: fit}
        ]
    })
    const pointer = {world: {x: 0, y: 0}}
    grid.addEventListener("contextmenu", event => {pointer.world = toWorld(event)}, {capture: true})
    // openDAW up to December 2026 has no shortcuts for installed plugins and throws
    const shortcut = (id: string, action: Provider<boolean>): void => {
        const result = tryCatch(() => lifecycle.own(shortcuts.on(root, id, action)))
        if (result.status === "failure") {console.warn(result.error)}
    }
    shortcut("delete", removeSelected)
    shortcut("duplicate", duplicate)
    shortcut("select-all", selectAll)
    lifecycle.own(clipboard.install<Copied>(root, CopyType, Copies.isCopied, {
        canCopy, copy: () => canCopy() ? Option.wrap(model.copy(chosen())) : Option.None, paste: copied => paste(copied)
    }))
    root.addEventListener("pointerdown", event => {
        if (!(event.target instanceof HTMLInputElement)) {root.focus({preventScroll: true})}
    }, {capture: true})
    root.addEventListener("keydown", event => {
        if (event.target instanceof HTMLInputElement) {return}
        if (event.key === "Escape" && (isDefined(state.picked) || selection.size > 0)) {
            event.preventDefault()
            if (isDefined(state.picked)) {return desk.pick(undefined)}
            select([])
        }
    })
    root.append(
        <div className="top">
            <label>Voices</label>{voices}
            <div className="legend">{(["sound", "control", "pitch", "gate"] as const).map(signal => {
                const mark: HTMLElement = <i/>
                mark.style.backgroundColor = colorOf(signal)
                return <span>{mark}{`${signal.charAt(0).toUpperCase()}${signal.substring(1)}`}</span>
            })}</div>
            {explain}<button className="trigger" onclick={fit}>Fit</button>{percent}
        </div>,
        <div className="middle">{list}{grid}{column.element}</div>,
        <div className="macros">
            <div><h4>Macros</h4><p>Click a name to set its targets</p></div>
            {macros.map(({element}) => element)}
        </div>)
    lifecycle.ownAll(
        project.subscribeToUpdates(() => {
            model.refresh()
            update()
        }),
        project.floats(ValuesKey, values => {
            live.values = values
            const now = performance.now()
            if (isDefined(hovered.cable) && now - hovered.at > 80) {
                hovered.at = now
                tell()
            }
        }),
        project.floats(WavesKey, waves => {
            live.waves = waves
            views.forEach(({uuid, spec, draw}) => {
                const row = live.rows.get(uuid)
                if (spec.display === 0 || !isDefined(row)) {return}
                const wave = waves.slice(row * WaveLength, (row + 1) * WaveLength)
                const [value, place, playing] = live.values.subarray(row * Outputs, (row + 1) * Outputs)
                draw({wave, value: value ?? 0, place: place ?? 0, isPlaying: playing > 0, isSounding: wave.some(value => Math.abs(value) > 1e-4)})
            })
        }))
    update()
    place()
    // the grid has a size once it is on the page
    const observer = new ResizeObserver(() => {
        if (grid.clientWidth === 0) {return}
        observer.disconnect()
        fit()
    })
    observer.observe(grid)
    lifecycle.own({terminate: () => observer.disconnect()})
    return root
}
