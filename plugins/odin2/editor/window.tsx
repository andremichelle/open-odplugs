import css from "./Window.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import type {Bounds} from "./assets"
import {Controls, line} from "./controls"
import type {Entry, Knob} from "./controls"
import {pad, wavePath} from "./draws"
import {Algorithms, DenominatorNames, Directions, Group, labelOf, LastTargets, LfoWaves, Modes, Sources, targetGroups, targetName, Unisons} from "./names"
import {Panels} from "./panels"
import {at, className as skin, place, Unit} from "./skin"

const className = Html.adoptStyleSheet(css, "Odin2Window")
// what the DSP shows: the step the arpeggiator plays (src/lib.rs)
const DisplayKey = 200
const Steps = Array.from({length: 16}, (_, index) => index + 1)
const Rows = Array.from({length: 9}, (_, index) => index + 1)
const Gates = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 125, 150, 175, 200]
// the original has its tuning, its reset and its menu to the right of the master knob. The studio does all that, the knob takes their place
const MasterShift = 33

export const WindowSize = {width: 200 * Unit, height: 154 * Unit}

// Odin's window, everything where the original has it
export const Odin2Window = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, project, ui} = context
    const controls = Controls(context)
    const {read, isOn, store, write, watch, watchSwitch, label, knob, wheel, fader, button, toggle, press, entriesOf, numbered, dropdown, stepper, note, number, drag, tabs} = controls
    const {oscillator, filter} = Panels(controls)

    const range = (from: int, to: int): ReadonlyArray<int> => Array.from({length: to - from + 1}, (_, index) => from + index)
    // shows one or the other
    const either = (name: string, on: ReadonlyArray<HTMLElement>, off: ReadonlyArray<HTMLElement>): HTMLElement => {
        const element: HTMLElement = <div className="group"/>
        watchSwitch(name, value => element.replaceChildren(...(value ? on : off)))
        return element
    }
    const section = (name: string, className: string, content: ReadonlyArray<HTMLElement>): HTMLElement => place(<section className={className}>{content}</section>, at(name))
    const turn = (bounds: string, name: string, kind: Knob, title: string): ReadonlyArray<HTMLElement> => [knob(at(bounds), name, kind), label(at(`${bounds}Label`), title)]

    const envelope = (bounds: string, name: string) => (): HTMLElement => section(bounds, "envelope", [
        ...(["Attack", "Decay", "Sustain", "Release"] as const).flatMap(title => [
            fader(at(`ADSR${title}`), `${name}.${title.toLowerCase()}`), label(at(`${title}Label`), title.charAt(0))
        ]),
        toggle(at("ADSRLoop", 0.5), `${name}.loop`, "loop")
    ])
    const lfo = (bounds: string, name: string) => (): HTMLElement => {
        const wave = `${name}.wave`
        const [x, y, width, height] = at("LFOSelector")
        const step = (direction: int): void => write(wave, (read(wave) + direction + LfoWaves.length) % LfoWaves.length)
        const shown: HTMLElement = place(<div className="wave"/>, [0, 0, width - height, height])
        watch([wave], () => shown.replaceChildren(line(wavePath(read(wave), 32, 12), 32, 12)))
        lifecycle.own(ui.menu(shown, () => LfoWaves.map((label, value): Entry =>
            ({label, checked: read(wave) === value, separatorBefore: value === 8 || value === 12 || value === 17, action: () => write(wave, value)}))))
        lifecycle.own(ui.tooltip(shown, () => LfoWaves[read(wave)]))
        return section(bounds, "lfo", [
            place((
                <div className="stepper i-sup_down_13x4_R">
                    {shown}
                    {press([width - height, 0, height, 2], "4x2_arrow_up", () => step(1))}{press([width - height, 2, height, 2], "4x2_arrow_down", () => step(-1))}
                </div>
            ), [x, y, width, height]),
            toggle(at("LFOReset"), `${name}.reset`, "13x4", "Reset"), toggle(at("LFOSync"), `${name}.sync`, "13x4", "Sync"),
            either(`${name}.sync`, [note(at("LFOSyncTime"), "13x4_LR", name, DenominatorNames)], [number(at("LFOFreq"), `${name}.frequency`, "13x4")])
        ])
    }
    // two of a kind behind two buttons
    const half = (buttons: ReadonlyArray<readonly [string, string]>, contents: ReadonlyArray<() => HTMLElement>): ReadonlyArray<HTMLElement> => {
        const elements = buttons.map(([bounds, title]) => button(at(bounds), "13x4_EnvLFO", title))
        return [...elements, tabs(elements, contents)]
    }

    const chorus = (name: string): ReadonlyArray<HTMLElement> => [
        either(`${name}.sync`, [note(at("FXSyncTime"), "14x4_LR", name, DenominatorNames)], [knob(at("FXRate"), `${name}.rate`, "8x8_b")]), label(at("FXRateLabel"), "Rate"),
        ...turn("FXAmount", `${name}.amount`, "8x8_a", "Amount"), ...turn("FXFeedback", `${name}.feedback`, "8x8_a", "Feedback"), ...turn("FXDryWet", `${name}.mix`, "8x8_b", "DryWet"),
        toggle(at("FXSync"), `${name}.sync`, "10x4", "Sync"), toggle(at("FXReset"), `${name}.reset`, "10x4", "Reset")
    ]
    const effects: ReadonlyArray<readonly [string, string, () => ReadonlyArray<HTMLElement>]> = [
        ["delay", "Delay", () => [
            either("delay.sync", [note(at("DelaySyncTime"), "14x4_LR", "delay", DenominatorNames)], [knob(at("DelayTime"), "delay.time", "8x8_b")]), label(at("DelayTimeLabel"), "Time"),
            toggle(at("DelaySync"), "delay.sync", "10x4", "Sync"), toggle(at("DelayPingpong"), "delay.pingPong", "12x4", "PingPong"),
            ...turn("DelayFeedback", "delay.feedback", "8x8_a", "Feedback"), ...turn("DelayHp", "delay.highpass", "5x5_a", "HP"), ...turn("DelayDucking", "delay.ducking", "5x5_a", "Ducking"),
            ...turn("DelayDry", "delay.dry", "5x5_a", "Dry"), ...turn("DelayWet", "delay.wet", "5x5_a", "Wet")
        ]],
        ["phaser", "Phaser", () => [
            either("phaser.sync", [note(at("PhaserSyncTime"), "14x4_LR", "phaser", DenominatorNames), label(at("PhaserRateLabelSync"), "Rate")], turn("PhaserRate", "phaser.rate", "8x8_b", "Rate")),
            ...turn("PhaserMod", "phaser.amount", "8x8_a", "Amount"), ...turn("PhaserFreq", "phaser.frequency", "8x8_a", "Freq"),
            ...turn("PhaserFeedback", "phaser.feedback", "8x8_a", "Feedback"), ...turn("PhaserDryWet", "phaser.mix", "8x8_b", "DryWet"),
            toggle(at("PhaserSync"), "phaser.sync", "10x4", "Sync"), toggle(at("PhaserReset"), "phaser.reset", "10x4", "Reset")
        ]],
        ["chorus", "Chorus", () => chorus("chorus")],
        ["flanger", "Flanger", () => chorus("flanger")],
        ["reverb", "Reverb", () => [
            ...turn("RevDelay", "reverb.delay", "8x8_a", "Delay"), ...turn("RevMidHall", "reverb.hall", "8x8_a", "Decay"), ...turn("RevHfDamp", "reverb.damping", "8x8_a", "HF Damp"),
            ...turn("RevEqGain", "reverb.eqGain", "5x5_a", "EQ Gain"), ...turn("RevEqFreq", "reverb.eqFrequency", "5x5_a", "EQ Freq"), ...turn("RevDryWet", "reverb.mix", "8x8_b", "DryWet")
        ]]
    ]
    // the buttons of the effects stand in the order the sound goes through them, dragging one moves it
    const effectSection = (): ReadonlyArray<HTMLElement> => {
        const [left, top, width, height] = at("FXButtons")
        const slot = width / effects.length
        const buttons = effects.map(([, title]) => button([0, 0, slot, height], "12x4_FX", title, 0.53))
        const area = tabs(buttons, effects.map(([name, , content]) => () => {
            const inside: HTMLElement = <div className="group">{content()}</div>
            watchSwitch(`${name}.on`, on => inside.classList.toggle("dim", !on))
            return section("FX", `effect i-${name}`, [inside])
        }))
        const positions = effects.map(([name]) => `${name}.position`)
        const slots = effects.map(([name], index): HTMLElement => <div className="slot">{buttons[index]}{toggle([0, height, slot, 2], `${name}.on`, "12x2_power")}</div>)
        watch(positions, () => slots.forEach((element, index) => place(element, [read(positions[index]) * slot, 0, slot, height + 2])))
        const row: HTMLElement = place(<div className="slots">{slots}</div>, [left, top, width, height + 2])
        buttons.forEach((element, index) => {
            drag(element, () => true, ({clientX}) => {
                const {left, width} = row.getBoundingClientRect()
                const from = read(positions[index])
                const to = Math.min(4, Math.max(0, Math.floor((clientX - left) / width * 5.0)))
                if (from === to) {return}
                context.edit(() => positions.forEach((name, other) => {
                    const place = read(name)
                    if (other === index) {store(name, to)}
                    else if (from < to && place > from && place <= to) {store(name, place - 1)}
                    else if (from > to && place >= to && place < from) {store(name, place + 1)}
                }), false)
            })
        })
        return [row, area]
    }

    const target = (bounds: Bounds, name: string, title: string): HTMLElement => {
        const leaf = ([label, entries]: Group, separatorBefore: boolean): Entry => ({
            label, separatorBefore, selectable: entries.length > 0, checked: entries.some(entry => entry !== null && entry[0] === read(name)),
            children: () => entriesOf(entries, name)
        })
        return dropdown(bounds, "", [name], () => read(name) <= 1 ? title : targetName(read(name)), () => [
            {label: "Off", checked: read(name) <= 1, action: () => write(name, 0)},
            ...targetGroups([1, 2, 3].map(index => read(`osc${index}.type`)), [1, 2, 3].map(index => read(`filter${index}.type`)))
                .flatMap(block => block.map((group, index) => leaf(group, index === 0))),
            ...entriesOf(LastTargets, name).map((entry, index) => ({...entry, separatorBefore: index === 0}))
        ])
    }
    const source = (bounds: Bounds, name: string, title: string): HTMLElement =>
        dropdown(bounds, "", [name], () => read(name) <= 1 ? title : labelOf(Sources, read(name)), () => entriesOf(Sources, name))
    const matrix = (): HTMLElement => section("MatrixArpPreset", "matrix i-matrix", Rows.map((row): HTMLElement => {
        const own = (field: string): string => `row${row}.${field}`
        const inRow = (name: string): Bounds => at(`Matrix${name}`, 0, -1)
        const amount = (bounds: string, field: string): HTMLElement => number(inRow(bounds), own(field), "", value => String(Math.round(value * 100.0)))
        return place((
            <div className="line">
                {source(inRow("Source"), own("source"), "Source")}{amount("Amount1", "amount1")}{target(inRow("Dest1"), own("target1"), "Dest 1")}
                {amount("Amount2", "amount2")}{target(inRow("Dest2"), own("target2"), "Dest 2")}{amount("Amount3", "scaleAmount")}{source(inRow("Scale"), own("scale"), "Scale")}
                {press(inRow("ClearButton"), "close", () => context.edit(() => ["source", "target1", "target2", "scale", "amount1", "amount2", "scaleAmount"].forEach(field => store(own(field), 0))))}
            </div>
        ), [0, 1 + (row - 1) * 4, 122, 4])
    }))
    let lights: ReadonlyArray<HTMLElement> = []
    const arpeggiator = (): HTMLElement => {
        const [left, top, width, height] = at("ArpStep_0")
        // the second row shows how far the steps are transposed or their second modulation
        const rows = ["transpose", "second"]
        const second = Steps.map(step => rows.map((field): HTMLElement => <div className="group">{knob(at("ArpStepMod_2"), `arp.${field}${step}`, "5x5_a")}</div>))
        const chosen = press(at("ArpModTranspose"), "7x5", () => show(1 - shown), "", 0.4)
        let shown = 0
        const show = (index: int): void => {
            shown = index
            chosen.textContent = ["Trans", "Mod 2"][index]
            second.forEach(both => both.forEach((element, other) => element.classList.toggle("hidden", other !== index)))
        }
        show(0)
        lights = Steps.map((): HTMLElement => place(<i className="states i-led"/>, at("ArpStepLed")))
        const columns = Steps.map((step, index): HTMLElement => place((
            <div className="step">{knob(at("ArpStepMod_1"), `arp.first${step}`, "5x5_a")}{second[index]}{toggle(at("ArpStepStepOn"), `arp.on${step}`, "5x5", String(step))}{lights[index]}</div>
        ), [left + index * width, top, width, height]))
        watch(["arp.steps"], () => columns.forEach((column, index) => column.classList.toggle("off", index >= read("arp.steps"))))
        const inside: HTMLElement = (
            <div className="group">
                {note(at("ArpSyncTime"), "13x4_LR", "arp", DenominatorNames)}
                {stepper(at("ArpOctaveSelector"), "16x4_R", "arp.octaves", range(1, 4), value => `Octaves: ${value}`)}
                {stepper(at("ArpStepsSelector"), "16x4_R", "arp.steps", range(1, 16), value => `Steps: ${value}`)}
                {stepper(at("ArpDirection"), "16x4_R", "arp.direction", Directions.flatMap(entry => entry === null ? [] : [entry[0]]), value => labelOf(Directions, value))}
                {stepper(at("ArpGate"), "16x4_R", "arp.gate", Gates, value => `Gate: ${value}%`)}
                {label(at("ArpMod1Label"), "Mod 1", "small")}{chosen}{toggle(at("ArpOneShot"), "arp.oneShot", "7x5", "1-Shot", 0.4)}{columns}
            </div>
        )
        watchSwitch("arp.on", on => inside.classList.toggle("dim", !on))
        return section("MatrixArpPreset", "arp i-arp", [toggle(at("ArpOn"), "arp.on", "4x4_power"), inside])
    }
    lifecycle.own(project.floats(DisplayKey, ([step]) => lights.forEach((light, index) => light.classList.toggle("on", index === Math.round(step)))))

    const amplifier = (): HTMLElement => {
        const inside: HTMLElement = (
            <div className="group">
                {knob(at("Boost"), "distortion.boost", "8x8_b")}{label(at("BoostLabel"), "Boost")}
                {dropdown(at("DistortionAlgo"), "12x4", ["distortion.algorithm"], () => labelOf(Algorithms, read("distortion.algorithm")), () => entriesOf(Algorithms, "distortion.algorithm"))}
                {knob(at("DryWet"), "distortion.mix", "8x8_b")}{label(at("DistDryWetLabel"), "DryWet")}
            </div>
        )
        watchSwitch("distortion.on", on => inside.classList.toggle("dim", !on))
        return section("AmpDist", "amp", [
            toggle(at("FlowRight"), "amp.filter1", "5x5_arrow_R"), toggle(at("FlowLeft"), "amp.filter2", "5x5_arrow_L"),
            knob(at("AmpVelocity"), "amp.velocity", "5x5_a"), label(at("VelocityLabel"), "Velocity"), knob(at("AmpGain"), "amp.gain", "8x8_a"), label(at("GainLabel"), "Gain"),
            knob(at("AmpPan"), "amp.pan", "5x5_a"), label(at("PanLabel"), "Pan"),
            label(at("DistModuleLabel"), "DISTORTION"), toggle(at("Distortion"), "distortion.on", "12x2_power"), inside
        ])
    }
    // the third button of the original leads to its presets, which are the studio's here
    const [left, top, , height] = at("SelectArp")
    const halfWidth = at("MatrixArpPreset")[2] * 0.5
    const lower = ["Arpeggiator", "ModMatrix"].map((title, index) => button([left + index * halfWidth, top, halfWidth, height], "select_bot_41x5", title))
    return (
        <div className={`${skin} ${className} i-background`}>
            {stepper(at("UnisonAmount"), "14x4_R", "play.unison", Unisons, value => `Unison: ${value}`)}
            {label(at("DetuneLabel"), "Detune")}{knob(at("UnisonDetune"), "play.detune", "4x4_a")}{label(at("WidthLabel"), "Width")}{knob(at("UnisonWidth"), "play.width", "4x4_a")}
            {dropdown(at("Playmode"), "14x4", ["play.mode"], () => Modes[read("play.mode")], () => numbered(Modes, "play.mode"))}
            {label(at("MasterLabel", MasterShift), "Master")}{knob(at("Master", MasterShift), "play.master", "4x4_a")}
            {[1, 2, 3].map(oscillator)}
            {[1, 2, 3].map(filter)}
            {amplifier()}
            {half([["ADSRButton1", "Amp Env"], ["ADSRButton3", "Mod Env"]], [envelope("ADSRLeft", "ampEnvelope"), envelope("ADSRLeft", "modEnvelope")])}
            {half([["ADSRButton2", "Filter Env"], ["ADSRButton4", "Global Env"]], [envelope("ADSRRight", "filterEnvelope"), envelope("ADSRRight", "globalEnvelope")])}
            {half([["LFOButton1", "LFO 1"], ["LFOButton2", "LFO 2"]], [lfo("LFOLeft", "lfo1"), lfo("LFOLeft", "lfo2")])}
            {half([["LFOButton3", "LFO 3"], ["LFOButton4", "Global LFO"]], [lfo("LFORight", "lfo3"), lfo("LFORight", "globalLfo")])}
            {effectSection()}
            {lower}{tabs(lower, [arpeggiator, matrix], isOn("arp.on") ? 0 : 1)}
            {wheel(at("ModWheel"), "play.wheel")}{wheel(at("PitchBend"), "play.bend")}
            {stepper(at("PitchBend Amount"), "8x4_R", "play.bendRange", range(0, 24), String)}
            {knob(at("Glide"), "play.glide", "6x6_b")}{label(at("GlideLabel"), "Glide")}
            {section("XY_SECTION", "play", [
                pad(controls, at("XyPad"), "play.x", "play.y", false),
                knob(at("Modx"), "play.x", "6x6_a"), label(at("LabelX"), "X"), knob(at("Mody"), "play.y", "6x6_a"), label(at("LabelY"), "Y")
            ])}
        </div>
    )
}
