import css from "./Machine.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Dragging, Html} from "@opendaw/lib-dom"
import {Option, Terminable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Controls, Part} from "./controls"
import {installKeys, watchLamps} from "./keyboard"
import {deviceEntries} from "./menu"
import {
    badge, Dial, disc, Ink, legend, legendStretch, linear, paintCase, paintSeam, patternScale, Point, socket, Switch, ticks, well
} from "./panel"
import {Patterns} from "./patterns"
import {Boxes, Fills, Labels, Lines, Texts} from "./print"
import {StepCount, UnitNames} from "./shared"

const className = Html.adoptStyleSheet(css, "RoMono303Machine")

// the whole machine: its panel of 300 x 142 mm, below it the steps of the pattern at a glance
const Width = 300.0
const Height = 206.0
const Scale = 3.4
export const MachineWidth = Width * Scale
export const MachineHeight = Math.round(Height * Scale)

type Mode = "normal" | "pitch" | "time"

const Strip = ["tuning", "cutoff", "resonance", "envMod", "decay", "accent"].map((field, index): Dial =>
    ({field, x: 89.23 + index * 22.468, y: 15.32, large: false}))
const Volume: Dial = {field: "volume", x: 262.3, y: 51.73, large: true}
const LengthKnob: Dial = {field: "length", x: 44.01, y: 51.73, large: true}
const PatternAt: Point = {x: 95.0, y: 51.73}
const StepAt: Point = {x: 150.0, y: 51.73}
const StepAngles = [50, 75, 105, 130].map(degrees => degrees * Math.PI / 180.0)
const StepLabels = ["1/8", "1/8 T", "1/16", "1/32"] as const
const stepLabelAt = (index: number): Point =>
    ({x: StepAt.x + 14.4 * Math.sin(StepAngles[index]), y: StepAt.y - 14.4 * Math.cos(StepAngles[index])})
const UnitBox = {x: 190.0, y: 40.0, width: 40.0, height: 5.6} as const
const GrooveBox = {x: 190.0, y: 54.0, width: 40.0, height: 5.6} as const

// the keys of the octave from C, white ones and black ones as they lie on the panel
const KeyCaps: ReadonlyArray<Point> = [
    {x: 71.14, y: 104.97}, {x: 79.37, y: 85.45}, {x: 87.48, y: 104.97}, {x: 95.73, y: 85.45}, {x: 103.92, y: 104.97},
    {x: 120.31, y: 104.97}, {x: 128.59, y: 85.45}, {x: 136.69, y: 104.97}, {x: 144.98, y: 85.45}, {x: 153.08, y: 104.97},
    {x: 161.38, y: 85.45}, {x: 169.47, y: 104.97}, {x: 185.86, y: 104.97}
]
const WhiteKeys = [0, 2, 4, 5, 7, 9, 11, 12] as const // in normal mode the keys of the patterns 1 to 8
const lampOf = ({x, y}: Point): Point => ({x: x + 3.17, y: y - (y > 100.0 ? 3.6 : 3.5)})
const Tall = {width: 6.35, height: 12.34} as const
const Flat = {width: 12.34, height: 6.35} as const
const Wide = {width: 18.6, height: 12.34} as const
const StepKeys = {
    down: {x: 203.27, y: 104.97, ...Tall}, up: {x: 219.56, y: 104.97, ...Tall},
    accent: {x: 235.95, y: 104.97, ...Tall}, slide: {x: 252.34, y: 104.97, ...Tall}
} as const
const NormalKey = {x: 41.45, y: 104.97, ...Tall} as const
const PitchKey = {x: 44.42, y: 87.77, ...Flat} as const
const TimeKey = {x: 248.43, y: 83.81, ...Flat} as const
const ClearKey = {x: 14.92, y: 87.7, ...Flat} as const
const RandomKey = {x: 11.77, y: 104.97, ...Wide} as const
const BackKey = {x: 272.93, y: 87.89, ...Flat} as const
const NextKey = {x: 269.89, y: 105.06, ...Wide} as const
const NormalLamp: Point = {x: 60.11, y: 101.42}
const PitchLamp: Point = {x: 51.01, y: 82.85}
const TimeLamp: Point = {x: 254.6, y: 80.4}
const RunLamp: Point = {x: 21.05, y: 101.34}

// the steps: from -12 to 24 semitones, then a row each for the accents and the slides
const Roll = {x: 5.0, y: 146.0, width: 290.0, height: 56.0, left: 20.0, notes: 44.4, row: 5.8} as const
const Lowest = -12
const Highest = 24
const Rows = Highest - Lowest + 1
const RowHeight = Roll.notes / Rows
const StepWidth = (Roll.width - Roll.left) / StepCount
const Orange = "#c4502a"

const paintFace = (g: CanvasRenderingContext2D): void => {
    paintCase(g, Width, 70.0)
    g.fillStyle = "#a9a9a5"
    g.fillRect(0.0, 70.0, Width, Height - 70.0)
    g.fillStyle = linear(g, {x: 0.0, y: 69.98}, {x: 0.0, y: 71.55}, ["#8d8d89", "#b5b5b1"])
    g.fillRect(1.01, 69.98, 297.98, 1.57)
    g.fillStyle = "#cdcdca"
    g.fillRect(2.39, 71.55, 295.86, 63.82)
    g.fillStyle = "rgba(255,255,255,0.6)"
    g.fillRect(2.39, 71.45, 295.86, 0.18)
    g.fillStyle = linear(g, {x: 0.0, y: 135.37}, {x: 0.0, y: 137.0}, ["#8f8f8b", "#a9a9a5"])
    g.fillRect(0.0, 135.37, Width, 1.63)
    paintSeam(g, 1.38, 26.66, 297.4)
    const stretch = legendStretch(g)
    for (const [x, y, width, height, radius, color] of Fills) {
        g.fillStyle = color
        g.beginPath()
        g.roundRect(x, y, width, height, [0.0, 0.0, radius, radius])
        g.fill()
    }
    g.strokeStyle = Ink
    for (const [x, y, width, height, line] of Boxes) {
        g.lineWidth = line
        g.strokeRect(x, y, width, height)
    }
    for (const [color, line, ...points] of Lines) {
        g.strokeStyle = color
        g.lineWidth = line
        g.beginPath()
        for (let index = 0; index < points.length; index += 2) {g.lineTo(points[index], points[index + 1])}
        g.stroke()
    }
    for (const [x, y, width, height, text] of Labels) {
        badge(g, text, {x: x + width * 0.5, y: y + height * 0.5}, width, height, stretch)
    }
    for (const [text, x, y, capHeight, width, bold, color] of Texts) {
        // the measured widths are those of the ink, a glyph has a little space around it
        legend(g, text, x, y, capHeight, stretch, color, bold, width + capHeight * 0.2)
    }
    const print = (text: string, x: number, y: number, capHeight: number): void => legend(g, text, x, y, capHeight, stretch)
    Strip.forEach(({x}) => {
        g.fillStyle = Ink
        g.fillRect(x - 0.65, 5.24, 1.3, 1.3)
    })
    print("WAVEFORM", 38.0, 20.6, 1.93)
    legend(g, "Lemus ro-mono-303", 256.0, 13.4, 4.2, 1.0, Ink, true, 70.0)
    print("LENGTH", LengthKnob.x, 31.7, 2.49)
    print("1", LengthKnob.x - 10.5, 63.8, 1.57)
    print("16", LengthKnob.x + 10.5, 63.8, 1.57)
    print("PATTERN", PatternAt.x, 31.7, 2.49)
    print("STEP", StepAt.x, 31.7, 2.49)
    print("OFF", Volume.x - 11.0, 63.8, 1.57)
    print("MAX", Volume.x + 11.0, 63.8, 1.57)
    print("UNIT", UnitBox.x + UnitBox.width * 0.5, UnitBox.y - 2.4, 1.93)
    print("SHUFFLE", GrooveBox.x + GrooveBox.width * 0.5, GrooveBox.y - 2.4, 1.93)
    print("PATTERN CLEAR", 20.8, 81.0, 1.93)
    print("RUN", 14.4, RunLamp.y, 1.77)
    print("RANDOM", 21.0, 122.4, 2.16)
    print("WRITE/NEXT", 279.0, 122.4, 1.93)
    print("NOTE", 206.4, 87.4, 1.93)
    print("TIE", 222.7, 87.4, 1.93)
    print("REST", 239.1, 87.4, 1.93)
    patternScale(g, PatternAt, stretch)
    StepLabels.forEach((label, index) => {
        const {x, y} = stepLabelAt(index)
        g.fillStyle = Ink
        disc(g, x, y, 0.45)
        g.fill()
        print(label, x + 5.4, y, 1.93)
    })
    for (const dial of [...Strip, Volume, LengthKnob]) {
        ticks(g, dial)
        well(g, dial, dial.large ? 11.7 : 7.92)
    }
    well(g, PatternAt, 11.7)
    well(g, StepAt, 11.7)
    const sockets = [...KeyCaps, StepKeys.down, StepKeys.up, StepKeys.accent, StepKeys.slide].map(lampOf)
    for (const at of [...sockets, NormalLamp, PitchLamp, TimeLamp, RunLamp]) {socket(g, at)}
}

/** the plugin's window: the whole face of the machine */
export const MachineWindow = (context: PluginEditorContext): HTMLElement => {
    const {edit, fields, lifecycle, project, ui} = context
    const controls = new Controls(context, Width, Height)
    const patterns = new Patterns(context)
    const unit = fields.number("unit")
    const groove = fields.pointer("groove")
    const state: { mode: Mode, step: number, playing: number, note: Terminable } =
        {mode: "pitch", step: 0, playing: -1, note: Terminable.Empty}

    const moveTo = (step: number): void => {
        state.step = (step + patterns.length) % patterns.length
        update()
    }
    const setMode = (mode: Mode): void => {
        state.mode = mode
        update()
    }
    // heard only while the transport stands, a note would transpose the pattern that plays
    const sound = (pitch: number): void => {
        state.note.terminate()
        state.note = project.isPlaying.getValue() ? Terminable.Empty
            : project.audition(36 + pitch, patterns.get("accents", state.step) === 1 ? 1.0 : 0.6)
    }
    const silence = (): void => {
        state.note.terminate()
        state.note = Terminable.Empty
    }
    lifecycle.own({terminate: silence})

    const pressKey = (key: number): void => {
        if (state.mode === "normal") {
            const index = WhiteKeys.findIndex(white => white === key)
            if (index !== -1) {patterns.choose(index + 1)}
            return
        }
        edit(() => {
            patterns.set("notes", state.step, key)
            patterns.set("gates", state.step, 1)
        })
        sound(patterns.pitch(state.step))
    }
    const transpose = (direction: number): void => {
        const {step} = state
        const octave = patterns.get("octaves", step)
        edit(() => patterns.set("octaves", step, octave === direction ? 0 : direction))
        if (patterns.get("gates", step) === 1) {sound(patterns.pitch(step))}
    }
    // time mode: a note, the note before it held on, or a rest, then the next step
    const writeTime = (kind: "note" | "tie" | "rest"): void => {
        const {step} = state
        edit(() => {
            patterns.set("gates", step, kind === "rest" ? 0 : 1)
            if (kind === "tie" && step > 0) {
                patterns.set("slides", step - 1, 1)
                patterns.setPitch(step, patterns.pitch(step - 1))
            }
        })
        moveTo(step + 1)
    }
    const pressStep = (time: "note" | "tie" | "rest" | "none", other: () => void) => (): void => {
        if (state.mode === "time" && time !== "none") {writeTime(time)} else {other()}
    }

    const isLit = (list: "accents" | "slides"): boolean => patterns.get(list, state.step) === 1
    const lamps: ReadonlyArray<Part> = [
        ...KeyCaps.map((cap, key) => controls.lamp(lampOf(cap), () => state.mode === "normal"
            ? patterns.parameter.getValue() > 0 && WhiteKeys[patterns.shown] === key
            : patterns.get("gates", state.step) === 1 && patterns.get("notes", state.step) === key)),
        controls.lamp(lampOf(StepKeys.down), () => patterns.get("octaves", state.step) === -1),
        controls.lamp(lampOf(StepKeys.up), () => patterns.get("octaves", state.step) === 1),
        controls.lamp(lampOf(StepKeys.accent), () => isLit("accents")),
        controls.lamp(lampOf(StepKeys.slide), () => isLit("slides")),
        controls.lamp(NormalLamp, () => state.mode === "normal"),
        controls.lamp(PitchLamp, () => state.mode === "pitch"),
        controls.lamp(TimeLamp, () => state.mode === "time"),
        controls.lamp(RunLamp, () => state.playing !== -1)
    ]
    const roll = controls.display(Roll.width, Roll.height, 0.0, graphics => paintRoll(graphics, patterns, state.step, state.playing))
    const length = controls.counter(LengthKnob, StepCount, () => patterns.length, value => patterns.setLength(value),
        () => `${patterns.length} steps`)
    const unitLabel: HTMLElement = controls.place(<div className="control choice"/>, UnitBox)
    const grooveLabel: HTMLElement = controls.place(<div className="control choice"/>, GrooveBox)
    const update = (): void => {
        if (state.step >= patterns.length) {state.step = patterns.length - 1}
        unitLabel.textContent = UnitNames[unit.getValue()]
        grooveLabel.textContent = project.grooveName(groove)
        lamps.forEach(lamp => lamp.update())
        length.update()
        roll.update()
    }

    const rollElement = controls.place(<div className="control">{roll.element}</div>, Roll)
    lifecycle.ownAll(
        ui.menu(unitLabel, () => UnitNames.map((label, value) => ({
            label, checked: unit.getValue() === value, action: () => edit(() => unit.setValue(value))
        }))),
        ui.tooltip(unitLabel, () => "The TB-303 whose parts it plays with"),
        ui.menu(grooveLabel, () => ui.grooveEntries(groove)),
        ui.tooltip(grooveLabel, () => "The groove the steps follow"),
        ui.contextMenu(rollElement, () => patterns.entries(), true),
        attachRoll(context, rollElement, patterns, step => {
            state.step = step
            update()
        }, sound, silence),
        patterns.parameter.subscribe(update),
        patterns.subscribe(update)
    )
    watchLamps(context, ({step}) => {
        if (step === state.playing) {return}
        state.playing = step
        update()
    })

    const key = controls.key.bind(controls)
    const machine: HTMLElement = (
        <div className={className}>
            {controls.display(Width, Height, 0.0, paintFace).element}
            {[...Strip, Volume].map(dial => controls.dial(dial))}
            {length.element}
            {controls.waveform(27.0, 6.0)}
            {controls.patternSwitch(PatternAt, patterns)}
            {controls.rotary(StepAt, patterns.rate, StepAngles, StepLabels.map((_, index) => {
                const {x, y} = stepLabelAt(index)
                return {x: x - 1.0, y: y - 2.2, width: 11.0, height: 4.4}
            }), "The length of a step")}
            {unitLabel}
            {grooveLabel}
            {KeyCaps.map((cap, index) => key({...cap, ...Tall}, () => state.mode !== "normal" ? "Writes this note into the step"
                : WhiteKeys.some(white => white === index) ? `Pattern ${WhiteKeys.findIndex(white => white === index) + 1}` : "Writes notes in pitch mode",
                () => pressKey(index), silence))}
            {key(StepKeys.down, () => state.mode === "time" ? "Note, then the next step" : "An octave down",
                pressStep("note", () => transpose(-1)), silence)}
            {key(StepKeys.up, () => state.mode === "time" ? "Holds the note before, then the next step" : "An octave up",
                pressStep("tie", () => transpose(1)), silence)}
            {key(StepKeys.accent, () => state.mode === "time" ? "Rest, then the next step" : "Accents the step",
                pressStep("rest", () => patterns.toggle("accents", state.step)))}
            {key(StepKeys.slide, () => "Slides into the next step", pressStep("none", () => patterns.toggle("slides", state.step)))}
            {key(NormalKey, () => "Normal mode: the keys 1 to 8 choose the pattern", () => setMode("normal"))}
            {key(PitchKey, () => "Pitch mode: the keys write the note of the step", () => setMode("pitch"))}
            {key(TimeKey, () => "Time mode: note, tie or rest, step by step", () => setMode("time"))}
            {key(ClearKey, () => "Clears the pattern", () => patterns.clear())}
            {key(RandomKey, () => "Writes a random pattern", () => patterns.randomize())}
            {key(BackKey, () => "The step before", () => moveTo(state.step - 1))}
            {key(NextKey, () => "The next step", () => moveTo(state.step + 1))}
            {lamps.map(({element}) => element)}
            {rollElement}
        </div>
    )
    lifecycle.own(ui.contextMenu(machine, () => deviceEntries(context, patterns)))
    installKeys(context, machine, patterns)
    update()
    return machine
}

const paintRoll = (g: CanvasRenderingContext2D, patterns: Patterns, selected: number, playing: number): void => {
    const {length} = patterns
    const {left, notes, row, width, height} = Roll
    const yOf = (pitch: number): number => (Highest - pitch) * RowHeight
    const print = (text: string, y: number, capHeight: number): void => legend(g, text, left * 0.5, y, capHeight, 1.0, "#b9b9b6")
    g.fillStyle = "#151515"
    g.fillRect(0.0, 0.0, width, height)
    for (let pitch = Lowest; pitch <= Highest; pitch++) {
        const semitone = (pitch + 12) % 12
        g.fillStyle = semitone === 0 ? "#35332f" : [1, 3, 6, 8, 10].includes(semitone) ? "#1b1b1b" : "#242424"
        g.fillRect(left, yOf(pitch), width - left, RowHeight - 0.1)
        if (semitone === 0) {print(`C${pitch / 12 + 2}`, Math.max(1.4, yOf(pitch) + RowHeight * 0.5), 1.7)}
    }
    const accentAt = notes + 0.6
    const slideAt = accentAt + row - 0.3
    print("ACCENT", accentAt + row * 0.5 - 0.3, 1.7)
    print("SLIDE", slideAt + row * 0.5 - 0.3, 1.7)
    for (let step = 0; step < StepCount; step++) {
        const x = left + step * StepWidth
        const inside = step < length
        if (step === playing && inside) {
            g.fillStyle = "rgba(255,30,50,0.16)"
            g.fillRect(x, 0.0, StepWidth, height)
        }
        g.globalAlpha = inside ? 1.0 : 0.25
        g.fillStyle = step % 4 === 0 ? "#5a5a57" : "#333331"
        g.fillRect(x, 0.0, 0.2, height)
        const gate = patterns.get("gates", step) === 1
        const accent = patterns.get("accents", step) === 1
        const slide = patterns.get("slides", step) === 1
        if (gate) {
            const y = yOf(patterns.pitch(step))
            const next = step + 1 < length ? step + 1 : 0
            const slides = slide && patterns.get("gates", next) === 1
            g.fillStyle = accent ? "#ff7a4a" : Orange
            g.fillRect(x + 0.3, y, slides ? StepWidth - 0.3 : StepWidth * 0.62, RowHeight - 0.1)
            if (slides && next > step) {
                g.strokeStyle = g.fillStyle
                g.lineWidth = 0.35
                g.beginPath()
                g.moveTo(x + StepWidth, y + RowHeight * 0.5)
                g.lineTo(x + StepWidth + 0.3, yOf(patterns.pitch(next)) + RowHeight * 0.5)
                g.stroke()
            }
        }
        for (const [on, y] of [[accent, accentAt], [slide, slideAt]] as const) {
            g.fillStyle = on ? "#ff1e32" : "#2b2b2a"
            g.beginPath()
            g.roundRect(x + 1.2, y + 0.6, StepWidth - 2.4, row - 2.2, 0.5)
            g.fill()
        }
        if (step === selected) {
            g.strokeStyle = "#ececea"
            g.lineWidth = 0.35
            g.strokeRect(x + 0.2, 0.2, StepWidth - 0.3, height - 0.4)
        }
        g.globalAlpha = 1.0
    }
}

// a press on a note removes it, anywhere else writes one, a drag draws on. The rows below switch, a drag switches alike
const attachRoll = (context: PluginEditorContext, element: HTMLElement, patterns: Patterns,
                    select: (step: number) => void, sound: (pitch: number) => void, silence: () => void): Terminable =>
    Dragging.attach(element, event => {
        const {left, top, width} = element.getBoundingClientRect()
        const scale = Roll.width / width
        const stepAt = ({clientX}: Dragging.Event): number =>
            Math.min(patterns.length - 1, Math.max(0, Math.floor(((clientX - left) * scale - Roll.left) / StepWidth)))
        const pitchAt = ({clientY}: Dragging.Event): number =>
            Math.min(Highest, Math.max(Lowest, Highest - Math.floor((clientY - top) * scale / RowHeight)))
        const y = (event.clientY - top) * scale
        const first = stepAt(event)
        const drag = {step: -1, pitch: Number.NaN}
        const list = y > Roll.notes + Roll.row ? "slides" : "accents"
        const value = 1 - patterns.get(list, first)
        const rows = y > Roll.notes
        const erase = !rows && patterns.get("gates", first) === 1 && patterns.pitch(first) === pitchAt(event)
        return Option.wrap({
            update: (at: Dragging.Event) => {
                const step = stepAt(at)
                const pitch = pitchAt(at)
                if (step === drag.step && (rows || erase || pitch === drag.pitch)) {return}
                const sounds = pitch !== drag.pitch
                drag.step = step
                drag.pitch = pitch
                context.edit(() => {
                    if (rows) {
                        patterns.set(list, step, value)
                    } else if (erase) {
                        patterns.set("gates", step, 0)
                    } else {
                        patterns.set("gates", step, 1)
                        patterns.setPitch(step, pitch)
                    }
                }, false)
                select(step)
                if (!rows && !erase && sounds) {sound(pitch)}
            },
            approve: () => context.mark(),
            cancel: () => context.revert(),
            finally: silence
        })
    }, {immediate: true})
