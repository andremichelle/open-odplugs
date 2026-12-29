import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {clamp, EmptyExec, int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {circle, drawPicture, drawQuarters, drawRay, drawSweep, strokeArc, strokePath} from "./circle"
import {add, mul, onCircle, Point, pointsOf} from "./geometry"
import {Patterns, PatternStore, watchPlayback} from "./patterns"
import {strokeWaveform, watchWaveform, withoutExtension} from "./sample"
import {knobOf, PanelTexts} from "./values"
import {DrawWindow, WindowSize} from "./window"

export {DrawWindow}

const className = Html.adoptStyleSheet(css, "RadarEditor")

const [ScreenWidth, Size] = [304, 160]
const [Outer, Ring] = [Size * 0.5 - 1.0, 15.0]
const Radius = Outer - Ring - 5.0
const Middle: Point = {x: Size * 0.5, y: Size * 0.5}
// the patterns beside the circle: a number and its circle
const Grid = {x: Size + 12, columns: 3, rows: Patterns / 3, width: 44, radius: 14}
const cellOf = (index: int): Point => ({
    x: Grid.x + index % Grid.columns * Grid.width,
    y: 1 + Grid.radius + Math.floor(index / Grid.columns) * (Size - 2 - 2 * Grid.radius) / (Grid.rows - 1)
})
const ink = (alpha: number): string => `hsla(200, 83%, 60%, ${alpha})`
const faint = (alpha: number): string => `rgba(200, 225, 240, ${alpha})`
const grey = (alpha: number): string => `hsla(197, 10%, 60%, ${alpha})`
const [Start, Sweep] = [-135.0, 270.0]

// Radar's device panel: the circle of the pattern that plays, else of the picked one, the twelve patterns, and the values to play with
export default (context: PluginEditorContext): HTMLElement => {
    const {fields, lifecycle, parameters, project, ui} = context
    const store = new PatternStore(context)
    const file = fields.pointer("sample")
    const open = (): void => ui.window({title: "Radar", icon: "Waveform", ...WindowSize}, DrawWindow)
    const waveform = watchWaveform(() => project.audioFile(file).flatMap(audio => audio.peaks).unwrapOrNull())
    let [name, isLoading] = ["", false]
    const toView = (p: Point): Point => add(Middle, mul(p, Radius))
    const drawCircle = (graphics: CanvasRenderingContext2D): void => {
        const index = playback.playing ? clamp(playback.pattern, 0, Patterns - 1) : store.picked
        const pattern = store.get(index)
        const isDropping = screen.classList.contains("accept")
        graphics.lineWidth = 1.0
        graphics.strokeStyle = isDropping ? ink(0.8) : faint(0.14)
        circle(graphics, Middle, Radius)
        graphics.stroke()
        graphics.strokeStyle = faint(0.3)
        drawQuarters(graphics, Middle, Radius, 4.0)
        const drawn = waveform()
        graphics.strokeStyle = ink(0.28)
        if (drawn === null) {
            circle(graphics, Middle, Outer - Ring * 0.5)
            graphics.stroke()
        } else {
            graphics.lineWidth = 0.75
            strokeWaveform(graphics, drawn, Middle, Outer, Ring)
            if (playback.playing) {
                // the grain of each head, as bright as the head is loud
                const grain = clamp(playback.grain, 0.002, 0.5)
                const levels = [Math.cos(playback.mix * Math.PI * 0.5), Math.sin(playback.mix * Math.PI * 0.5)]
                playback.heads.forEach((head, at) => {
                    if (levels[at] < 0.02) {return}
                    graphics.lineWidth = 0.75
                    graphics.strokeStyle = ink(0.9 * levels[at])
                    strokeWaveform(graphics, drawn, Middle, Outer, Ring, head, grain)
                    graphics.lineWidth = 2.0
                    graphics.strokeStyle = ink(levels[at])
                    strokeArc(graphics, Middle, Radius + 2.5, head, grain)
                })
            }
        }
        if (playback.playing) {drawSweep(graphics, pattern, playback.phase, toView, strength => ink(0.07 * strength))}
        graphics.lineWidth = 1.25
        graphics.strokeStyle = ink(0.85)
        pattern.segments.forEach(segment => strokePath(graphics, pointsOf(segment).map(toView)))
        graphics.lineWidth = 1.0
        const exit = drawRay(graphics, pattern, playback.phase, toView, (strength, escaped) => escaped ? `rgba(230, 240, 245, ${strength})` : grey(strength * 0.7))
        if (exit !== null) {
            graphics.fillStyle = ink(0.95)
            circle(graphics, exit, 2.0)
            graphics.fill()
        }
        circle(graphics, toView(pattern.origin), 2.5)
        graphics.fillStyle = "hsl(197, 14%, 12%)"
        graphics.fill()
        graphics.strokeStyle = faint(0.6)
        graphics.stroke()
        const message = isDropping ? "Drop to load" : isLoading ? "Loading\u2026" : drawn === null ? name === "" ? "Drop a sample" : name : ""
        const [x, y] = [Middle.x, Middle.y + Radius * 0.5 + 3.0]
        graphics.textAlign = "center"
        if (message !== "") {
            graphics.font = "400 9px Rubik, sans-serif"
            graphics.fillStyle = grey(0.7)
            graphics.fillText(message, x, y)
            return
        }
        // the name and the length of the sample, shortened to the width of the circle there
        graphics.font = "400 7px Rubik, sans-serif"
        const seconds = ` ${project.audioFileSeconds(file).unwrapOrElse(0.0).toFixed(2)} s`
        let shown = name
        while (shown.length > 1 && graphics.measureText(`${shown}\u2026${seconds}`).width > Radius * 1.4) {shown = shown.slice(0, -1)}
        graphics.fillStyle = grey(0.51)
        graphics.fillText(`${shown}${shown === name ? "" : "\u2026"}${seconds}`, x, y)
    }
    const drawPatterns = (graphics: CanvasRenderingContext2D): void => {
        graphics.font = "400 7px Rubik, sans-serif"
        graphics.textAlign = "left"
        graphics.lineWidth = 1.0
        for (let index = 0; index < Patterns; index++) {
            const {x, y} = cellOf(index)
            const center = {x: x + 10.0 + Grid.radius, y}
            const isPicked = index === store.picked
            graphics.fillStyle = grey(isPicked ? 0.96 : 0.51)
            graphics.fillText(String(index + 1), x, y - Grid.radius + 6.0)
            graphics.strokeStyle = faint(isPicked ? 0.4 : 0.12)
            circle(graphics, center, Grid.radius)
            graphics.stroke()
            graphics.strokeStyle = ink(isPicked ? 0.95 : 0.45)
            drawPicture(graphics, store.get(index), center, Grid.radius)
            if (playback.playing && playback.pattern === index) {
                graphics.fillStyle = ink(0.95)
                circle(graphics, add(center, onCircle(playback.phase, Grid.radius)), 1.5)
                graphics.fill()
            }
        }
    }
    const display = DefaultFactory.of(context).canvas(({context: graphics, devicePixelRatio}) => {
        graphics.save()
        graphics.scale(devicePixelRatio, devicePixelRatio)
        graphics.lineCap = graphics.lineJoin = "round"
        drawCircle(graphics)
        drawPatterns(graphics)
        graphics.restore()
    })
    const canvas = display.element
    const screen: HTMLElement = <div className="screen">{canvas}<span className="edit" onclick={open}>Edit</span></div>
    const playback = watchPlayback(context, display.update)
    canvas.onclick = event => {
        const {left, top, width} = canvas.getBoundingClientRect()
        const scale = ScreenWidth / width
        const [column, row] = [Math.floor(((event.clientX - left) * scale - Grid.x) / Grid.width), Math.floor((event.clientY - top) * scale / (Size / Grid.rows))]
        if (column < 0 || column >= Grid.columns || row < 0 || row >= Grid.rows) {return open()}
        store.picked = row * Grid.columns + column
    }
    const knob = (id: string, title: string): HTMLElement => {
        const knob = knobOf(context, id)
        const {parameter} = knob
        const [size, center] = [28.0, 14.0]
        const place = (degrees: number): string => {
            const {x, y} = onCircle(degrees / 360.0, center - 0.75)
            return `${(center + x).toFixed(2)} ${(center + y).toFixed(2)}`
        }
        const arc = (from: number, to: number): string => Math.abs(to - from) < 0.01 ? ""
            : `M${place(Math.min(from, to))}A${center - 0.75} ${center - 0.75} 0 ${Math.abs(to - from) > 180.0 ? 1 : 0} 1 ${place(Math.max(from, to))}`
        const value: SVGPathElement = <path className="value"/>
        const pointer: SVGLineElement = <line className="pointer" x1={center} y1={10.5} x2={center} y2={5.25}/>
        const readout: HTMLElement = <div className="readout"/>
        const element: HTMLElement = (
            <div className="control">
                <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
                    <path className="track" d={arc(Start, Start + Sweep)}/>{value}<circle cx={center} cy={center} r={10}/>{pointer}
                </svg>
                <div className="label">{title}</div>
                {readout}
            </div>
        )
        let unit = 0.0
        element.onpointerdown = event => {
            if (event.button !== 0 || event.ctrlKey) {return}
            element.setPointerCapture(event.pointerId)
            unit = knob.unit()
        }
        element.onpointermove = event => {
            if (!element.hasPointerCapture(event.pointerId)) {return}
            unit = clamp(unit - event.movementY / 128.0 * (event.altKey || event.shiftKey ? 0.2 : 1.2), 0.0, 1.0)
            knob.set(knob.valueAt(unit), false)
        }
        element.onlostpointercapture = () => context.mark()
        element.ondblclick = () => {
            ui.floatingInput(element, knob.value().toFixed(2).replace(/\.?0+$/, ""), {numeric: true})
                .then(text => {
                    const typed = Number.parseFloat(text)
                    if (Number.isFinite(typed)) {knob.set(typed, true)}
                }, EmptyExec)
        }
        lifecycle.own(parameter.catchupAndSubscribe(() => {
            const angle = Start + knob.unit() * Sweep
            value.setAttribute("d", arc(knob.isBipolar ? 0.0 : Start, angle))
            pointer.setAttribute("transform", `rotate(${angle} ${center} ${center})`)
            readout.textContent = PanelTexts[id](knob.value())
        }))
        return <div className="cell">{ui.parameter(element, parameter, {change: false, flyout: false})}</div>
    }
    const choice = (id: string, title: string, choices: ReadonlyArray<string>): ReadonlyArray<HTMLElement> => {
        const parameter = parameters.number(id)
        const steps = choices.map((choice, value): HTMLElement => (
            <span onpointerdown={({button, ctrlKey}: PointerEvent) => {
                if (button === 0 && !ctrlKey) {context.edit(() => parameter.setValue(value))}
            }}>{choice}</span>
        ))
        lifecycle.own(parameter.catchupAndSubscribe(() => steps.forEach((step, value) => step.classList.toggle("on", parameter.getControlledValue() === value))))
        return [<span className="name">{title}</span>, ui.parameter(<span className="pills">{steps}</span>, parameter, {change: false, flyout: false})]
    }
    ui.sampleTarget(file, {drop: screen, menu: canvas})
    // a file over the panel changes the circle
    const dropping = new MutationObserver(display.update)
    dropping.observe(screen, {attributes: true, attributeFilter: ["class"]})
    lifecycle.ownAll(
        {terminate: () => dropping.disconnect()},
        store.subscribe(display.update),
        project.subscribeAudioFile(file, state => {
            isLoading = state.type === "progress" || state.type === "file"
            name = state.type === "none" || state.type === "progress" ? "" : state.type === "error" ? state.reason : withoutExtension(state.name)
            display.update()
        }))
    return (
        <div className={className}>
            {screen}
            <div className="controls">
                <div className="choices">{choice("play", "Play", ["Note", "Free"])}{choice("keys", "Keys", ["Pattern", "Pitch"])}</div>
                {knob("bars", "Bars")}{knob("grain", "Grain")}{knob("pitch", "Pitch")}{knob("volume", "Volume")}
            </div>
        </div>
    )
}
