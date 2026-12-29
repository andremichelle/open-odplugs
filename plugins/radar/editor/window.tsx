import css from "./Window.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {DefaultObservableValue, int, isDefined, Nullable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {circle, drawPicture} from "./circle"
import {Box, Choice, Colors, Dial, faded, fontOf, IconButton, Pill, place, Stepper, text} from "./controls"
import {Face, loadFonts} from "./fonts"
import {add, EmptyPattern, fromText, mul, Pattern, toText} from "./geometry"
import {Patterns, PatternStore, watchPlayback} from "./patterns"
import {watchWaveform, withoutExtension} from "./sample"
import {Tool, View} from "./view"

const className = Html.adoptStyleSheet(css, "RadarWindow")

export const WindowSize = {width: 900, height: 600}

const Angles = [4, 6, 8, 12, 16, 24, 32, 48, 64, 96]
const Rings = [1, 2, 3, 4, 6, 8, 12, 16, 24]
const MaxSteps = 200

// The window of Radar, in the look and the places of the original
export const DrawWindow = (context: PluginEditorContext): HTMLElement => {
    loadFonts()
    const {fields, lifecycle, parameters, project, ui} = context
    const store = new PatternStore(context)
    const file = fields.pointer("sample")
    const root: HTMLElement = <div className={className} tabIndex={-1}/>
    const tool = lifecycle.own(new DefaultObservableValue<Tool>("select"))
    const snapping = lifecycle.own(new DefaultObservableValue(true))
    const angles = lifecycle.own(new DefaultObservableValue(32))
    const rings = lifecycle.own(new DefaultObservableValue(8))
    let shown = store.picked
    let clipboard: Nullable<Pattern> = null
    let status = ""

    // the steps back and forth of this window, gone when a pattern changes elsewhere
    type Step = {readonly index: int, readonly text: string}
    const [undo, redo]: ReadonlyArray<Array<Step>> = [[], []]
    const known = Array.from({length: Patterns}, (_, index) => store.text(index))
    const write = (index: int, pattern: Pattern, mark: boolean): void => {
        known[index] = toText(pattern)
        store.set(index, pattern, mark)
        cells[index].update()
    }
    const commit = (pattern: Pattern, before: Pattern): void => {
        const previous = toText(before)
        write(shown, pattern, true)
        if (previous === known[shown]) {return}
        undo.push({index: shown, text: previous})
        if (undo.length > MaxSteps) {undo.shift()}
        redo.length = 0
        refresh()
    }
    const go = (from: Array<Step>, to: Array<Step>): void => {
        const step = from.pop()
        if (!isDefined(step)) {return}
        const {index, text} = step
        to.push({index, text: store.text(index)})
        write(index, fromText(text), true)
        if (index !== store.picked) {store.picked = index}
        view.select([])
    }
    const replace = (pattern: Pattern): void => {
        const before = store.get(shown)
        if (toText(before) === toText(pattern)) {return}
        view.select([])
        commit(pattern, before)
    }

    const waveform = watchWaveform(() => project.audioFile(file).flatMap(audio => audio.peaks).unwrapOrNull())
    const playback = watchPlayback(context, () => {
        view.update()
        cells.forEach(cell => cell.update())
    })
    const view = View({
        context, root, tool, snapping, angles, rings, waveform, commit, message: () => status, playback: () => playback, shown: () => shown,
        pattern: () => store.get(shown), change: pattern => write(shown, pattern, false), selected: () => refresh()
    })

    const cell = (index: int): {readonly element: HTMLElement, update(): void, redraw(): void} => {
        const box: Box = [8 + index * 58, 558, 55, 36]
        let [isOver, look] = [false, ""]
        const display = DefaultFactory.of(context).canvas(({context: graphics, devicePixelRatio}) => {
            const [isPicked, isPlaying] = [store.picked === index, playback.playing && playback.pattern === index]
            const [width, height] = [box[2], box[3]]
            graphics.save()
            graphics.scale(devicePixelRatio, devicePixelRatio)
            const frame = (inset: number): void => {
                graphics.beginPath()
                graphics.roundRect(inset, inset, width - 2.0 * inset, height - 2.0 * inset, 3.0)
            }
            frame(1.0)
            graphics.fillStyle = isPicked ? "#3f3f3f" : isOver ? "#363636" : Colors.panel
            graphics.fill()
            graphics.lineWidth = 1.0
            if (isPlaying || isPicked) {
                frame(1.5)
                graphics.strokeStyle = isPlaying ? Colors.orange : faded(Colors.label, 0.5)
                graphics.stroke()
            }
            let left = 6.0
            if (isPlaying) {
                graphics.beginPath()
                graphics.moveTo(left, 5.5)
                graphics.lineTo(left, 12.5)
                graphics.lineTo(left + 6.0, 9.0)
                graphics.fillStyle = Colors.orange
                graphics.fill()
                left += 9.0
            }
            const number = String(index + 1)
            graphics.font = fontOf(11.0)
            graphics.fillStyle = isPicked || isPlaying ? Colors.text : Colors.label
            graphics.fillText(number, left, 11.8)
            // the picture on the right, clear of the number
            const end = left + graphics.measureText(number).width
            const radius = Math.min(height - 8.0, width - 1.0 - 4.0 - (end + 4.0)) * 0.5
            const center = {x: width - 5.0 - radius, y: height * 0.5}
            circle(graphics, center, radius)
            graphics.fillStyle = Colors.background
            graphics.fill()
            graphics.strokeStyle = Colors.track
            circle(graphics, center, radius - 0.5)
            graphics.stroke()
            graphics.strokeStyle = isPicked ? Colors.text : Colors.label
            const pattern = store.get(index)
            drawPicture(graphics, pattern, center, radius)
            graphics.fillStyle = Colors.caption
            circle(graphics, add(center, mul(pattern.origin, radius)), 1.25)
            graphics.fill()
            graphics.restore()
        })
        const element = place(display.element, box)
        element.onclick = () => store.picked = index
        const hover = (over: boolean): void => {
            isOver = over
            display.update()
        }
        element.onpointerenter = () => hover(true)
        element.onpointerleave = () => hover(false)
        return {
            element: ui.parameter(element, parameters.number("pattern"), {change: false, flyout: false, automation: true}),
            redraw: display.update,
            // drawn again only when something of it changed
            update: () => {
                const next = `${store.text(index)}|${store.picked === index}|${playback.playing && playback.pattern === index}`
                if (next === look) {return}
                look = next
                display.update()
            }
        }
    }
    const cells = Array.from({length: Patterns}, (_, index) => cell(index))

    const tools = (["select", "line", "arc", "curve"] as const).map((value, index) => {
        const element = IconButton(["Select", "Line", "Arc", "Curve"][index], [0, 46 + index * 46, 72, 46], () => tool.setValue(value))
        lifecycle.own(tool.catchupAndSubscribe(owner => element.classList.toggle("on", owner.getValue() === value)))
        return element
    })
    const action = (label: string, index: int, run: () => void): HTMLElement => IconButton(label, [0, 244 + index * 46, 72, 46], run)
    const duplicate = action("Duplicate", 0, view.duplicate)
    const turning = [action("Rotate", 1, view.rotate), action("Flip H", 2, () => view.flip(true)), action("Flip V", 3, () => view.flip(false))]
    const centre = action("Centre", 4, view.centre)
    const remove = action("Delete", 5, view.remove)

    const load = Pill("Load\u2026", [692, 6, 64, 22], () => {})
    const undoPill = Pill("Undo", [780, 6, 52, 22], () => go(undo, redo))
    const redoPill = Pill("Redo", [838, 6, 52, 22], () => go(redo, undo))
    const copy = Pill("Copy", [724, 565, 52, 22], () => {
        clipboard = store.get(shown)
        refresh()
    })
    const paste = Pill("Paste", [782, 565, 52, 22], () => {if (clipboard !== null) {replace(clipboard)}})
    const clear = Pill("Clear", [840, 565, 52, 22], () => replace(EmptyPattern))
    const snap = Pill("Snap", [636, 453, 64, 22], () => snapping.setValue(!snapping.getValue()))
    lifecycle.own(snapping.catchupAndSubscribe(owner => snap.classList.toggle("on", owner.getValue())))

    const refresh = (): void => {
        const {origin, segments} = store.get(shown)
        const isCentred = origin.x === 0.0 && origin.y === 0.0
        const enable = (element: HTMLElement, isEnabled: boolean): void => {element.classList.toggle("disabled", !isEnabled)}
        enable(duplicate, segments.length > 0)
        turning.forEach(element => enable(element, segments.length > 0 || !isCentred))
        enable(centre, !isCentred)
        enable(remove, view.selection().length > 0)
        enable(undoPill, undo.length > 0)
        enable(redoPill, redo.length > 0)
        enable(paste, clipboard !== null)
        view.update()
    }

    const dial = (name: string, title: string, column: int, y: number, color: string) => Dial(context, name, title, [630 + column * 87, y, 87, 58], color)
    const [attack, release] = [dial("attack", "Attack", 0, 328, Colors.pink), dial("release", "Release", 1, 328, Colors.pink)]
    const dials = [
        dial("bars", "Bars", 0, 84, Colors.teal), dial("grain", "Grain", 1, 84, Colors.orange), dial("pitch", "Pitch", 2, 84, Colors.violet),
        attack, release, dial("volume", "Volume", 2, 328, Colors.teal)
    ]
    const sample = text("", [230, 6, 452, 22], 12, "right")
    const area = (className: string, box: Box): HTMLElement => place(<div className={className}/>, box)
    const title = (label: string, y: number): HTMLElement => text(label, [634, y, 200, 24], 12, "italic")
    root.append(
        area("header", [0, 0, 900, 34]), text("RADAR", [14, 0, 90, 34], 15, "bright name"), text("Ray Loop Sampler", [92, 0, 200, 34], 12, "italic caption"),
        sample, load, undoPill, redoPill,
        area("panel", [0, 36, 72, 514]), area("panel", [74, 36, 546, 514]), area("panel", [622, 36, 278, 514]), area("panel", [0, 552, 900, 48]),
        ...tools, area("divider", [10, 237, 52, 1]), duplicate, ...turning, centre, remove,
        place(view.element, [82, 44, 530, 498]),
        title("Loop", 38), title("Mode", 168), title("Amp", 282), title("Edit", 412),
        ...[166, 280, 410].map(y => area("divider", [622, y - 1, 278, 2])),
        ...dials.map(({element}) => element),
        text("Play", [636, 209, 52, 24], 11), Choice(context, "play", [688, 209, 130, 24], ["Note", "Free"]),
        text("Keys", [636, 237, 52, 24], 11), Choice(context, "keys", [688, 237, 130, 24], ["Pattern", "Pitch"]),
        snap, Stepper("Angles", [636, 483, 170, 22], Angles, angles), Stepper("Rings", [636, 509, 170, 22], Rings, rings),
        ...cells.map(({element}) => element), copy, paste, clear)

    ui.sampleTarget(file, {drop: root, browse: load})
    root.addEventListener("pointerdown", () => root.focus({preventScroll: true}))
    // a file over the window changes the circle
    const dropping = new MutationObserver(view.update)
    dropping.observe(root, {attributes: true, attributeFilter: ["class"]})
    const play = parameters.number("play")
    lifecycle.ownAll(
        {terminate: () => dropping.disconnect()},
        // free the loop follows the transport, attack and release are for notes
        play.catchupAndSubscribe(() => [attack, release].forEach(dial => dial.enable(play.getControlledValue() !== 1))),
        store.subscribe(() => {
            const isForeign = known.some((text, index) => text !== store.text(index))
            if (isForeign) {
                undo.length = redo.length = 0
                known.forEach((_, index) => known[index] = store.text(index))
            }
            if (shown !== store.picked) {
                shown = store.picked
                view.select([])
            }
            const {segments} = store.get(shown)
            if (view.selection().some(index => index >= segments.length)) {view.select(view.selection().filter(index => index < segments.length))}
            cells.forEach(cell => cell.update())
            refresh()
        }),
        project.subscribeAudioFile(file, state => {
            const isLoaded = state.type === "loaded"
            const seconds = project.audioFileSeconds(file).unwrapOrElse(0.0)
            sample.textContent = isLoaded ? `${withoutExtension(state.name)}\u00a0 ${seconds.toFixed(2)} s` : "No sample"
            sample.classList.toggle("bright", isLoaded)
            sample.classList.toggle("caption", !isLoaded)
            status = isLoaded ? "" : state.type === "none" ? "Drop a sample here" : state.type === "error" ? state.reason : "Loading\u2026"
            view.update()
        }))
    refresh()
    // the first pictures may come before the font
    Promise.all([fontOf(11.0), fontOf(13.0, true)].map(font => document.fonts.load(font))).then(() => {
        cells.forEach(cell => cell.redraw())
        view.update()
    })
    return root
}
