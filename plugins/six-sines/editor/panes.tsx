import {createElement} from "@opendaw/lib-jsx"
import {int, Procedure, Provider} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Model, specOf} from "./model"
import {isSent, Kind, MacroOutput, MacroSource, ModeM, ModeN, Node, Nodes, Ops, Routes, Sources, StepShape, targetsOf, targetName, WaveMenu} from "./nodes"
import {noise, phaseMap, stereo, sweep, wave, canvas, icon} from "./paint"
import {Box, Entry, place, Widgets} from "./widgets"

const [Width, Height] = [386, 612]
const Arrow = "\u2192"
const Below = 180
const Row = 18

type On = Provider<boolean>
export type Use = {readonly node: Node, readonly modulated: boolean, readonly target: string}

// where a macro moves something
export const usesOf = (model: Model, macro: int): ReadonlyArray<Use> => Nodes.flatMap(node => Routes.flatMap((route): ReadonlyArray<Use> => {
    const [source, target] = [model.get(`${node.name}.mod.source${route}`), model.get(`${node.name}.mod.target${route}`)]
    const modulated = source === MacroOutput + macro - 1
    return target === 0 || (!modulated && source !== MacroSource + macro - 1) ? [] : [{node, modulated, target: targetName(node.kind, target)}]
}))

// What is behind each node, in the original's pixels from the corner of the area for editing
export const Panes = (context: PluginEditorContext, model: Model, widgets: Widgets, select: Procedure<Node>) => {
    const {get, isOn, change} = model
    const {watch, popup, dial, upright, lying, label, ruled, button, toggle, light, menuButton, list, stepper, jog, number, plot, sequence} = widgets
    const choices = (name: string): ReadonlyArray<string> => specOf(name).choices ?? []

    // a knob and what it is called below it
    const named = (name: string, text: string, x: int, y: int, options: {readonly enabled?: On, readonly cubic?: boolean} = {}): ReadonlyArray<HTMLElement> => [
        dial({name, box: [x, y, 45, 45], ...options}), label(text, [x, y + 47, 45, Row], "", options.enabled)
    ]

    const envelope = (node: Node, on: On): ReadonlyArray<HTMLElement> => {
        const key = (name: string): string => `${node.name}.env.${name}`
        const letters = ["L", "S", "K", "D", "R"]
        const texts = ["On Start or In Release (Legato)", "On Start Voice Only", "On Any Key Press", "Patch Default", "On Release"]
        // the output has one envelope for each voice, there is no start of another or a release to wait for
        const isAllowed = (mode: int): boolean => node.kind !== "main" || (mode !== 1 && mode !== 4)
        const triggers = (element: HTMLElement): void => {
            const mode = get(key("trigger"))
            const entry = (index: int): Entry =>
                ({label: texts[index], checked: mode === index, enabled: isAllowed(index), action: () => change(key("trigger"), index)})
            popup(element, "Trigger Mode", [
                entry(2), entry(0), entry(1), entry(4), null, entry(3), null,
                {label: "One Shot", checked: isOn(key("oneShot")), enabled: mode !== 4, action: () => model.flip(key("oneShot"))},
                {label: "Retrigger from Zero", checked: isOn(key("fromZero")), action: () => model.flip(key("fromZero"))}
            ])
        }
        return [
            ruled("Envelope", [0, 0, 127, Row], on), light(key("sync"), "metronome", [128, 1, 15, 15]),
            button(() => `${letters[get(key("trigger"))]}${isOn(key("oneShot")) && get(key("trigger")) !== 4 ? "\u00b9" : ""}`, [2, 24, 20, 20], triggers, on),
            ...["attackShape", "decayShape", "releaseShape"].map((name, index) => dial({name: key(name), box: [24 + index * 48, 22, 24, 24], enabled: on})),
            ...["delay", "attack", "hold", "decay", "sustain", "release"].flatMap((name, index) => [
                upright({name: key(name), box: [index * 24, 46, 24, 110], enabled: on}), label("DAHDSR"[index], [index * 24, 158, 24, Row], "", on)
            ])
        ]
    }
    const lfo = (node: Node, on: On): ReadonlyArray<HTMLElement> => {
        const key = (name: string): string => `${node.name}.lfo.${name}`
        const isStep = (): boolean => on() && get(key("shape")) === StepShape
        const texts = ["Retrigger on Attack", "Song Position", "Random Phase per Voice", "Random Phase per Note (Unison Shared)"]
        return [
            ruled("LFO", [148, 0, 221, Row], on), light(key("sync"), "metronome", [370, 1, 15, 15]),
            list(key("shape"), choices(key("shape")), [148, 22, 67, 131], on),
            toggle(key("bipolar"), "Bipolar", [148, 157, 67, Row], () => on() && get(key("shape")) !== StepShape),
            dial({name: key("rate"), box: [224, 22, 45, 45], enabled: on}), label("Rate", [219, 69, 56, Row]),
            label("D", [219, 91, 14, Row]), lying({name: key("deform"), box: [233, 93, 42, 14], enabled: on}),
            label("\u03c6", [219, 113, 14, Row]), lying({name: key("phase"), box: [233, 115, 42, 14], enabled: on}),
            toggle(key("enveloped"), "* Env", [219, 135, 56, Row], on),
            menuButton(() => model.text(key("run")), [219, 157, 56, Row], element => popup(element, "LFO Run Mode", texts.map((text, index): Entry =>
                ({label: text, checked: get(key("run")) === index, action: () => change(key("run"), index)}))), on),
            sequence(node.name, [279, 22, 107, 132], isStep),
            jog(key("stepCount"), [279, 158, 70, Row], {enabled: isStep}),
            toggle(key("cycle"), "cyc", [353, 158, 33, Row], isStep)
        ]
    }
    const modulation = (node: Node, on: On): ReadonlyArray<HTMLElement> => {
        const macro = node.kind === "macro" ? Number(node.name.at(-1)) : 7
        const isAvailable = (target: int): boolean => {
            const mode = node.kind === "source" ? get(`${node.name}.mode`) : 3
            return node.kind !== "source" || (target === ModeM ? mode > 0 : target === ModeN ? mode === 3 : true)
        }
        return [
            ruled("Other Modulation", [0, 516, Width, Row], on),
            ...Routes.flatMap((route, index) => {
                const y = 538 + index * 26
                const [source, target, depth] = ["source", "target", "depth"].map(part => `${node.name}.mod.${part}${route}`)
                const sources = (element: HTMLElement): void => {
                    const entry = ([id, name]: readonly [int, string]): Entry => ({
                        label: name, checked: get(source) === id,
                        // a macro that is off gives nothing: one that is chosen here comes on
                        action: () => context.edit(() => {
                            const power = `macro${id - MacroOutput + 1}.power`
                            if (id >= MacroOutput && id < MacroOutput + Ops.length && !isOn(power)) {model.set(power, 1)}
                            model.set(source, id)
                        })
                    })
                    // a macro takes only those before it
                    const isFree = (id: int): boolean => id >= MacroOutput + Ops.length || (id - 1) % Ops.length + 1 < macro
                    popup(element, "Modulation Source", [entry([0, "Off"]), ...Sources.map(([group, list]): Entry => {
                        const children = list.filter(item => item === null || isFree(item[0])).map(item => item === null ? null : entry(item))
                        const isEmpty = children.every(child => child === null)
                        return {
                            label: group, children: isEmpty ? [] : children, checked: list.some(item => item !== null && item[0] === get(source))
                        }
                    }).filter(item => item === null || item instanceof HTMLElement || item.children?.length !== 0)])
                }
                const targets = (element: HTMLElement): void => popup(element, "Modulation Target", targetsOf(node.kind).map((entry): Entry =>
                    entry === null ? null : {
                        label: entry[1], checked: get(target) === entry[0], enabled: isAvailable(entry[0]), action: () => change(target, entry[0])
                    }))
                const menu = menuButton(() => model.text(source), [0, y, 126, 22], sources, on)
                watch(() => isSent(get(source)), sent => menu.title = sent ? "" : "openDAW does not send this to instruments")
                return [
                    menu, menuButton(() => model.text(target), [130, y, 126, 22], targets, on),
                    lying({name: depth, box: [260, y + 4, 126, 14], enabled: on})
                ]
            })
        ]
    }
    // how far the envelope goes, only when it is added
    const additive = (node: string): On => () => !isOn(`${node}.env.scales`)
    const scales = (node: string, box: Box, on?: On): HTMLElement => list(`${node}.env.scales`, ["Add", "Scale"], box, on)

    const matrix = ({name}: Node, depth: string, reach: string): ReadonlyArray<HTMLElement> => [
        ruled(`Env${Arrow}`, [0, Below, 69, Row]), ...named(`${name}.${depth}`, "Level", 12, 202, {enabled: additive(name), cubic: true}),
        scales(name, [0, 271, 69, 40]),
        ruled(`LFO${Arrow}`, [77, Below, 69, Row]), ...named(`${name}.${reach}`, "Depth", 89, 202, {cubic: true}),
        list(`${name}.lfoMode`, choices(`${name}.lfoMode`), [77, 271, 69, 58]),
        ruled("OverDrv", [154, Below, 69, Row]), toggle(`${name}.overdrive`, "10x", [154, 202, 69, Row])
    ]
    const mixer = ({name}: Node): ReadonlyArray<HTMLElement> => [
        ruled(`Env${Arrow}`, [0, Below, 69, Row]), ...named(`${name}.envToLevel`, "Level", 12, 202, {enabled: additive(name), cubic: true}),
        scales(name, [0, 271, 69, 40]),
        ruled(`LFO${Arrow}`, [77, Below, 142, Row]), ...named(`${name}.lfoToLevel`, "Level", 89, 202, {cubic: true}),
        ...named(`${name}.lfoToPan`, "Pan", 158, 202, {cubic: true}), list(`${name}.lfoMode`, choices(`${name}.lfoMode`), [77, 271, 69, 58])
    ]
    const pair = (title: string, y: int, left: ReadonlyArray<HTMLElement>, right: ReadonlyArray<HTMLElement>): ReadonlyArray<HTMLElement> =>
        [ruled(title, [0, y, 94, Row]), ...left, ...right]
    const main = ({name}: Node): ReadonlyArray<HTMLElement> => pair("Mod", Below,
        named(`${name}.velocity`, "Vel Sens", 0, 202), named(`${name}.lfoDepth`, `LFO ${Arrow}`, 49, 202, {cubic: true}))
    const pan = ({name}: Node): ReadonlyArray<HTMLElement> => pair("Pan", Below,
        named(`${name}.envDepth`, `Env ${Arrow}`, 0, 202, {cubic: true}), named(`${name}.lfoDepth`, `LFO ${Arrow}`, 49, 202, {cubic: true}))
    const tune = ({name}: Node): ReadonlyArray<HTMLElement> => [
        ...pair("Tune", Below, named("main.fine", "Fine", 0, 202), named(`${name}.coarse`, "Coarse", 49, 202)),
        ...pair("Env Depth", 271, named(`${name}.envDepth`, "Fine", 0, 293, {cubic: true}), named(`${name}.envToCoarse`, "Coarse", 49, 293, {cubic: true})),
        ...pair("LFO Depth", 362, named(`${name}.lfoDepth`, "Fine", 0, 384, {cubic: true}), named(`${name}.lfoToCoarse`, "Coarse", 49, 384, {cubic: true}))
    ]

    const source = ({name}: Node): ReadonlyArray<HTMLElement> => {
        const key = (part: string): string => `${name}.${part}`
        const op = name[2]
        const [fixed, low] = [() => !isOn(key("keytrack")), () => isOn(key("lowFrequency"))]
        const high = lying({name: key("frequency"), box: [176, 248, 60, 14], enabled: fixed})
        const deep = lying({name: key("frequencyLow"), box: [176, 248, 60, 14], enabled: fixed, cubic: true})
        watch(low, value => {
            high.hidden = value
            deep.hidden = !value
        })
        const unison = (element: HTMLElement): void => {
            const [parts, mix, odd] = [get(key("unison")), get(key("unisonToMain")), get("main.unison") % 2 === 1]
            popup(element, `Op ${op} Unison Behavior`, [
                {label: "Participates in Tuning", checked: (parts & 1) !== 0, action: () => change(key("unison"), parts ^ 1)},
                {label: "Participates in Pan", checked: (parts & 2) !== 0, action: () => change(key("unison"), parts ^ 2)}, null,
                ...["All Voices to Main", "Center Voice Only to Main", "Side Voices Only to Main", "No Voices to Main"].map((text, index): Entry =>
                    ({label: text, checked: mix === index, enabled: odd || index === 0 || index === 3, action: () => change(key("unisonToMain"), index)}))
            ])
        }
        const extended: HTMLElement = place(<div/>, [0, 370, Width, 146])
        const scope = {}
        const inner = watchMode(name, extended, scope)
        return [
            ruled(`Env${Arrow}`, [0, Below, 69, Row]), ...named(key("envToRatio"), "Coarse", 12, 202), ...named(key("envToFine"), "Fine", 12, 271),
            ruled(`LFO${Arrow}`, [77, Below, 69, Row]), ...named(key("lfoToRatio"), "Coarse", 89, 202), ...named(key("lfoToFine"), "Fine", 89, 271),
            ruled("Pitch", [154, Below, 82, Row]), label("Oct", [154, 202, 20, Row]),
            jog(key("octave"), [178, 202, 58, Row], {enabled: () => isOn(key("keytrack"))}),
            toggle(key("keytrack"), "Key Track", [154, 224, 82, Row]), toggle(key("lowFrequency"), "Lo", [154, 246, 21, Row], fixed), high, deep,
            label("Abs", [154, 268, 22, Row]), lying({name: key("offset"), box: [176, 270, 60, 14], cubic: true}),
            menuButton(() => "Unison", [154, 290, 82, Row], unison, () => get("main.unison") > 1),
            ruled("Wave", [244, Below, 143, Row]),
            plot([244, 202, 143, 94], [key("waveform"), key("phase")], (graphics, width, height) =>
                wave(graphics, width, height, get(key("waveform")), get(key("phase")))),
            jog(key("waveform"), [244, 300, 143, Row], {order: WaveMenu, title: `Op ${op} Waveform`}),
            label("\u03c6", [244, 322, 14, Row]), lying({name: key("phase"), box: [258, 324, 129, 14]}),
            place(<hr/>, [0, 353, 79, 1]), label("Extended Mode", [83, 344, 90, Row]), jog(key("mode"), [173, 344, 130, Row]),
            place(<hr/>, [307, 353, 79, 1]), inner
        ]
    }
    // the part below the wave, another for each mode
    const watchMode = (name: string, element: HTMLElement, scope: object): HTMLElement => {
        const key = (part: string): string => `${name}.${part}`
        const depths = (part: "m" | "n", at: (index: int) => int, y: int, enabled?: On): ReadonlyArray<HTMLElement> => {
            const letter = part.toUpperCase()
            return [
                ...named(key(part), letter, at(0), y, {enabled}),
                ...named(key(`envTo${letter}`), `Env${Arrow}${letter}`, at(1), y, {enabled, cubic: true}),
                ...named(key(`lfoTo${letter}`), `LFO${Arrow}${letter}`, at(2), y, {enabled, cubic: true})
            ]
        }
        const map = (): ReadonlyArray<HTMLElement> => [
            list(key("mapShape"), choices(key("mapShape")), [0, 0, 90, 148]),
            plot([98, 0, 288, 79], ["waveform", "phase", "mapShape", "m", "mapPhase"].map(key), (graphics, width, height) =>
                phaseMap(graphics, width, height, 143, {
                    wave: get(key("waveform")), phase: get(key("phase")), map: get(key("mapShape")), amount: get(key("m")), read: get(key("mapPhase"))
                })),
            ...depths("m", index => 98 + index * 49, 87), label("\u03b8 off", [249, 87, 34, Row]),
            ...["0", "\u03c0/4", "\u03c0/2"].map((text, index) => button(text, [283 + index * 35, 87, 33, Row], () => change(key("mapPhase"), index * 0.25))),
            lying({name: key("mapPhase"), box: [249, 111, 137, 14]})
        ]
        const swept = (): ReadonlyArray<HTMLElement> => [
            list(key("window"), choices(key("window")), [0, 0, 90, 148]),
            plot([98, 0, 288, 79], ["waveform", "phase", "window", "m", "sweepDepth"].map(key), (graphics, width, height) =>
                sweep(graphics, width, height, {
                    wave: get(key("waveform")), phase: get(key("phase")), window: get(key("window")), amount: get(key("m")),
                    octaves: [2, 4, 10][get(key("sweepDepth"))]
                })),
            label("Depth", [98, 87, 67, Row]), jog(key("sweepDepth"), [98, 107, 67, Row]), ...depths("m", index => 169 + index * 49, 87)
        ]
        const noised = (): ReadonlyArray<HTMLElement> => {
            const colored = (): boolean => get(key("noiseType")) >= 2
            const chip = [label("LFSR", [0, 44, 44, Row]), jog(key("lfsrMode"), [48, 44, 132, Row])]
            watch(() => get(key("noiseType")) === 3, value => chip.forEach(element => element.hidden = !value))
            return [
                ...["noiseMode", "noiseType"].flatMap((part, index) => [
                    label(["Mode", "Type"][index], [0, index * 22, 44, Row]), jog(key(part), [48, index * 22, 132, Row])
                ]), ...chip,
                plot([188, 0, 198, 79], ["waveform", "phase", "noiseMode", "noiseType", "m", "n"].map(key), (graphics, width, height) =>
                    noise(graphics, width, height, {
                        wave: get(key("waveform")), phase: get(key("phase")), mode: get(key("noiseMode")), type: get(key("noiseType")),
                        amount: get(key("m")), color: get(key("n"))
                    })),
                ...depths("m", index => 8 + index * 65, 87), ...depths("n", index => 203 + index * 65, 87, colored)
            ]
        }
        let first = true
        watch(() => get(key("mode")), mode => {
            // the first belongs to the pane as it is built, the others replace it while it stands
            const build = (): ReadonlyArray<HTMLElement> => mode === 1 ? map() : mode === 2 ? swept() : mode === 3 ? noised() : []
            widgets.release(scope)
            element.replaceChildren(...(first ? widgets.nested(scope, build) : widgets.own(scope, build)))
            first = false
        })
        modes.push(scope)
        return element
    }
    let modes: Array<object> = []

    const macro = (node: Node): ReadonlyArray<HTMLElement> => {
        const {name} = node
        const index = Number(name.at(-1))
        const on = (): boolean => isOn(`${name}.power`)
        const input: HTMLInputElement = <input className="name"/>
        input.onkeydown = event => {
            event.stopPropagation()
            if (event.key === "Enter") {input.blur()}
        }
        input.onblur = () => model.setMacroTitle(index, input.value)
        watch(() => model.macroTitle(index), title => input.value = title)
        const rows: HTMLElement = place(<div/>, [0, 347, Width, 164])
        const uses = (): ReadonlyArray<Use> => usesOf(model, index)
        watch(() => uses().map(({node, modulated, target}) => `${node.name}${modulated}${target}`).join(), () => {
            const list = uses()
            if (list.length === 0) {return rows.replaceChildren(label("(macro unused)", [0, 0, Width, Row]))}
            rows.replaceChildren(...list.flatMap(({node, modulated, target}, row) => {
                const jump: HTMLElement = place(<div className="button">{icon("right")}</div>, [0, row * 20, Row, Row])
                jump.onclick = () => select(node)
                return [
                    jump, label(node.used, [22, row * 20, 140, Row]), label(modulated ? "mod" : "amp", [166, row * 20, 40, Row]),
                    label(target, [210, row * 20, 176, Row])
                ]
            }))
        })
        const added = (): boolean => on() && !isOn(`${name}.env.scales`)
        return [
            ruled(`Env${Arrow}`, [0, 184, 142, Row], on), dial({name: `${name}.envDepth`, box: [12, 206, 45, 45], enabled: added, cubic: true}),
            label("Depth", [0, 253, 69, Row], "", added), scales(name, [73, 218, 69, 40], on),
            ruled(`LFO${Arrow}`, [150, 184, 142, Row], on), dial({name: `${name}.lfoDepth`, box: [162, 206, 45, 45], enabled: on, cubic: true}),
            label("Depth", [150, 253, 69, Row], "", on), list(`${name}.lfoMode`, choices(`${name}.lfoMode`), [223, 210, 69, 56], on),
            ruled("Name", [0, 275, Width, Row]), place(input, [60, 297, Width - 120, 24]), ruled("Used By", [0, 325, Width, Row]), rows
        ]
    }

    // what no node has. Nothing of openDAW leads to a dimmed one
    const settings = (): HTMLElement => {
        const never = (): boolean => false
        const [mono, many] = [() => get("main.playMode") === 1, () => get("main.unison") > 1]
        const limits = [4, 6, 8, 12, 16, 24, 32, 48, 64]
        const limit = (): int => get("main.polyLimit")
        const voices = stepper([0, 22, 75, Row], {
            text: () => String(limit()),
            step: way => change("main.polyLimit", way > 0 ? limits.find(value => value > limit()) ?? limits[0]
                : limits.filter(value => value < limit()).at(-1) ?? 64),
            menu: element => popup(element, "Voice Limit", limits.map((value): Entry =>
                ({label: String(value), checked: value === limit(), action: () => change("main.polyLimit", value)})))
        })
        const field = canvas(14, Row)
        watch(many, value => field.draw(graphics => stereo(graphics, 14, Row, value ? 1.0 : 0.5)))
        const fork: HTMLElement = place(<div className="glyph">{icon("tuning")}</div>, [0, 132, 14, Row])
        watch(many, value => fork.classList.toggle("disabled", !value))
        const triggers = (element: HTMLElement): void => popup(element, "Default Trigger Mode", [
            {label: "On Any Key Press", checked: get("main.trigger") === 2, action: () => change("main.trigger", 2)},
            {label: "On Start or In Release (Legato)", checked: get("main.trigger") !== 2, action: () => change("main.trigger", 0)}, null,
            {
                label: "Reset Phase on Retrigger", checked: isOn("main.rephase"), enabled: !isOn("main.unisonRandomPhase") || !many(),
                action: () => model.flip("main.rephase")
            }, null,
            {label: "Attack Floored on Retrigger", checked: isOn("main.attackFloor"), action: () => model.flip("main.attackFloor")}
        ])
        const continuation = (element: HTMLElement): void => popup(element, "Portamento Continuation",
            ["Reset after Release", "Pause after Release", "Continue after Release"].map((text, index): Entry =>
                ({label: text, checked: get("main.glideContinues") === index, action: () => change("main.glideContinues", index)})))
        const rate = context.project.sampleRate
        const row = (index: int): int => 302 + index * 22
        const [right, rest] = [132, Width - 132]
        const heads = ["Sample Rate:", "Ultrasonic Filter:", "Saturation:", "Sample Rate ZOH:", "Bit Depth:", "Low Pass:", "High Pass:", "Output:", "Downsampler:"]
        const inert = (box: Box, text = ""): HTMLElement => {
            const element: HTMLElement = place(<div className="gutter disabled">{text}</div>, box)
            element.title = "Not in openDAW"
            return element
        }
        return <div className="pane">{[
            ruled("Voices", [0, 0, 75, Row]), voices, ruled("Unison", [0, 44, 75, Row]), jog("main.unison", [0, 66, 75, Row]),
            label(() => many() ? "Voices" : "Voice", [0, 88, 75, Row]), toggle("main.unisonRandomPhase", "Rand Phase", [0, 110, 75, Row], many),
            fork, lying({name: "main.unisonSpread", box: [14, 134, 61, 14], enabled: many, cubic: true}),
            place(field.element, [0, 154, 14, Row]), lying({name: "main.unisonStereo", box: [14, 156, 61, 14], enabled: many}),
            ruled("Play", [83, 0, 75, Row]), list("main.playMode", ["Poly", "Mono"], [83, 22, 75, 40]),
            button(() => get("main.trigger") === 2 ? "On Key" : "On Str/Rel", [83, 66, 75, Row], triggers),
            toggle("main.pianoMode", "Piano Mode", [83, 88, 75, Row], () => !mono()), label("Porta", [83, 110, 75, Row], "", mono),
            lying({name: "main.glide", box: [83, 134, 75, 14], enabled: mono}),
            button(() => model.text("main.glideContinues"), [83, 154, 75, Row], continuation, mono),
            ruled("Bend", [166, 0, 75, Row]), label("+", [166, 22, 14, Row]), number("main.bendUp", [180, 22, 61, Row]),
            label("-", [166, 44, 14, Row]), number("main.bendDown", [180, 44, 61, Row]), ruled("Octave", [166, 66, 75, Row]), jog("main.octave", [166, 88, 75, Row]),
            ruled("MTS", [249, 0, 75, Row]), label("No MTS", [249, 22, 75, Row], "", never), ruled("Panic", [249, 44, 75, Row]),
            button("Sound Off", [249, 66, 75, Row], () => {}, never),
            ruled("MPE + Smoothing", [0, 180, Width, Row], never), label("MPE", [0, 206, 128, Row], "right", never),
            button("Active", [right, 206, 103, Row], () => {}, never), label("Bend", [239, 206, 40, Row], "", never), inert([279, 206, 107, Row], "24"),
            label("MIDI Smoothing", [0, 228, 128, Row], "right", never), inert([right + 2, 232, rest - 4, 10]),
            label("Param Smoothing", [0, 250, 128, Row], "right", never), inert([right + 2, 254, rest - 4, 10]),
            ruled("Output Stage (Main)", [0, 276, Width, Row]), ...heads.map((text, index) => label(text, [0, row(index), 128, Row], "right")),
            jog("main.oversampling", [right, row(0), rest, Row]), toggle("main.ultrasonicFilter", `@ ${Number((rate / 2000).toPrecision(6))} kHz`, [right, row(1), rest, Row]),
            jog("main.saturation", [right, row(2), 103, Row]), lying({name: "main.drive", box: [239, row(2), 147, Row]}),
            jog("main.bitRate", [right, row(3), 103, Row]), light("main.bitRateFilter", "power", [239, row(3), Row, Row], () => get("main.bitRate") > 0),
            label("Pre-Filter", [261, row(3), 125, Row], "left", () => get("main.bitRate") > 0),
            jog("main.bitDepth", [right, row(4), rest, Row]), jog("main.lowPass", [right, row(5), rest, Row]), jog("main.highPass", [right, row(6), rest, Row]),
            lying({name: "main.outputGain", box: [right, row(7), rest - 73, Row]}), toggle("main.legacy", "<= 1.2 dsp", [317, row(7), 69, Row]),
            jog("main.resampler", [right, row(8), rest, Row])
        ]}</div>
    }

    const always: On = () => true
    const parts: Readonly<Record<Kind, (node: Node) => ReadonlyArray<HTMLElement>>> = {
        source, macro, mixer, main, pan, tune,
        feedback: node => matrix(node, "envToLevel", "lfoToLevel"), matrix: node => matrix(node, "envToDepth", "lfoToDepth")
    }
    return {
        settings,
        pane: (node: Node): HTMLElement => {
            const on: On = node.kind === "macro" ? () => isOn(`${node.name}.power`) : always
            return <div className="pane">{envelope(node, on)}{lfo(node, on)}{parts[node.kind](node)}{modulation(node, on)}</div>
        },
        release: (): void => {
            modes.forEach(widgets.release)
            modes = []
        }
    }
}
export const PaneHeight = Height
