import css from "./Window.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame, Html} from "@opendaw/lib-dom"
import {clamp, Exec, int, isDefined, Nullable, Procedure, Terminable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Acknowledgements, Logo} from "./about"
import {Analyzer} from "./analyzer"
import {read, write} from "./files"
import {loadFonts} from "./fonts"
import {Clip, Model} from "./model"
import {Node, nodeOf, Nodes, Ops} from "./nodes"
import {analyzerIcon, canvas, icon, logo} from "./paint"
import {PaneHeight, Panes, Use, usesOf} from "./panes"
import {Patches} from "./patches"
import {Box, Entry, place, Widgets} from "./widgets"

const className = Html.adoptStyleSheet(css, "SixSinesWindow")
export const WindowSize = {width: 1048, height: 690}
// where the DSP tells how loud the operators and the outputs are and how many voices sound (src/lib.rs)
const [LevelsKey, LeftOut, RightOut, VoiceCount] = [200, 6, 7, 8]
const Manual = "https://github.com/baconpaul/six-sines/blob/main/doc/manual.md"
const Repository = "https://github.com/baconpaul/six-sines/"
const Arrow = "\u2192"
const PatchFiles = [{description: "Six Sines patch", accept: {"application/xml": [".sxsnp" as const]}}]

// they stay while the page is open
let clip: Nullable<Clip> = null
let withKnobs = false

// Six Sines' window as it is: the same parts at the same pixels
export const SixSinesWindow = (context: PluginEditorContext): HTMLElement => {
    loadFonts()
    const {lifecycle, project, services} = context
    const model = Model(context)
    const root: HTMLElement = <div className={className}/>
    const widgets = Widgets(context, model, root)
    const {watch, popup, pointOf, dial, label, button, toggle, light, stepper, ratio, levels} = widgets
    const {get, isOn, change} = model
    const cells = new Map<string, HTMLElement>()
    const area: HTMLElement = place(<div/>, [653, 58, 386, PaneHeight])
    let selected: Nullable<Node | "settings"> = null
    // what the settings were opened over
    let before: Nullable<Node> = null
    let scope: object = {}

    // these look at everything, once after each change
    let [dirty, uses]: [boolean, ReadonlyArray<ReadonlyArray<Use>>] = [false, []]
    const look = (): void => {
        dirty = model.isDirty()
        uses = Ops.map(op => usesOf(model, op))
    }
    look()

    const show = (next: Nullable<Node | "settings">, build: () => HTMLElement): void => {
        if (selected === next) {return}
        widgets.closeMenu()
        widgets.release(scope)
        panes.release()
        scope = {}
        if (selected !== "settings") {before = selected}
        selected = next
        cells.forEach((cell, key) => cell.classList.toggle("selected", key === (next === "settings" ? next : next?.name)))
        area.replaceChildren(widgets.own(scope, build))
        root.classList.toggle("with-node", next !== null && next !== "settings")
        widgets.refresh()
    }
    const select = (node: Node): void => show(node, () => panes.pane(node))
    const settings = (): void => show("settings", () => panes.settings())
    // the original only puts out the light of its button, here a second press goes back
    const toggleSettings = (): void => {
        if (selected !== "settings") {return settings()}
        if (before === null) {show(null, () => <div/>)} else {select(before)}
    }
    const panes = Panes(context, model, widgets, select)
    const titleOf = (): string => selected === null ? "Edit" : selected === "settings" ? "Voicing"
        : selected.kind === "macro" ? model.macroTitle(Number(selected.name.at(-1))) : selected.title

    // a press anywhere in it selects the node
    const cell = (name: string, box: Box, className: string, ...content: ReadonlyArray<HTMLElement>): HTMLElement => {
        const element = place(<div className={`cell ${className}`}>{content}</div>, box)
        element.addEventListener("pointerdown", () => select(nodeOf(name)), {capture: true})
        cells.set(name, element)
        return element
    }
    const panel = (title: string, [x, y, width, height]: Box, menu?: Procedure<HTMLElement>): HTMLElement => {
        const element: HTMLElement = <section><header><h4>{title}</h4></header></section>
        if (isDefined(menu)) {element.querySelector("header")!.append(dots(menu))}
        return place(element, [x + 2.5, y + 2.5, width - 5, height - 5])
    }
    const dots = (menu: Procedure<HTMLElement>): HTMLElement => {
        const element: HTMLElement = <div className="dots"><i/><i/><i/></div>
        element.onpointerdown = event => {if (widgets.isPress(event)) {menu(element)}}
        return element
    }

    const source = (op: int): HTMLElement => {
        const [name, node] = [`op${op}Source`, nodeOf(`op${op}Source`)]
        const digits = ratio(`${name}.ratio`, [0, 0, 73, 45], () => select(node))
        const knob = dial({name: `${name}.ratio`, box: [28, 0, 45, 45]})
        // to the next harmonic, or with the command key to the next octave
        const step = (way: -1 | 1) => (event: PointerEvent): void => {
            if (!widgets.isPress(event)) {return}
            const value = get(`${name}.ratio`)
            const edge = way * 1e-5
            const next = event.metaKey ? (way > 0 ? Math.floor(value + edge) + 1 : Math.ceil(value + edge) - 1)
                : way > 0 ? (value + edge >= 0.0 ? Math.log2(Math.floor(2.0 ** value + 1e-3) + 1) : -Math.log2(Math.max(1, Math.ceil(2.0 ** -value - 1e-3) - 1)))
                    : value + edge <= 0.0 ? -Math.log2(Math.floor(2.0 ** -value + 1e-3) + 1) : Math.log2(Math.max(1, Math.ceil(2.0 ** value - 1e-3) - 1))
            change(`${name}.ratio`, clamp(next, -5.0, 5.0))
        }
        const stepping = (shape: "plus" | "minus", x: int, way: -1 | 1): HTMLElement => {
            const element = place(<div className="button">{icon(shape)}</div>, [x, 26, 12, 17])
            element.onpointerdown = step(way)
            return element
        }
        const [segments, dials]: ReadonlyArray<HTMLElement> = [
            <div>{digits}{light(`${name}.active`, "power", [2, 49, 14, 14])}{label(`Op ${op}`, [22, 47, 51, 18])}</div>,
            <div>{knob}{light(`${name}.active`, "power", [4, 4, 16, 16])}{stepping("minus", 0, -1)}{stepping("plus", 12, 1)}{label(`Op ${op} Ratio`, [0, 47, 73, 18])}</div>
        ]
        dials.hidden = !withKnobs
        segments.hidden = withKnobs
        modes.push(() => {
            dials.hidden = !withKnobs
            segments.hidden = withKnobs
        })
        return cell(name, [9 + (op - 1) * 77, 58, 73, 65], "", segments, dials)
    }
    const modes: Array<Exec> = []
    const sourceMenu = (element: HTMLElement): void => {
        const entry = (label: string, knobs: boolean): Entry => ({
            label, checked: withKnobs === knobs, action: () => {
                withKnobs = knobs
                modes.forEach(update => update())
            }
        })
        popup(element, "Source Editor", [entry("Knob", true), entry("Segmented", false)])
    }

    const matrixAt = (column: int, row: int): Box => [9 + (column - 1) * 77, 157 + (row - 1) * 69, 73, 65]
    const feedback = (op: int): HTMLElement => {
        const name = `op${op}Feedback`
        return cell(name, matrixAt(op, op), "", light(`${name}.active`, "power", [4, 4, 16, 16]),
            dial({name: `${name}.level`, box: [28, 0, 45, 45], cubic: true, wake: {from: "default", switches: [`${name}.active`, `op${op}Source.active`]}}),
            label(`Op ${op} \u21a9`, [0, 47, 73, 18]))
    }
    const matrix = (from: int, to: int): HTMLElement => {
        const name = `op${from}To${to}`
        const mode = button(() => ["PM", "RM", "Lin", "Exp"][get(`${name}.mode`)], [0, 26, 24, 17], element => popup(element, `Op ${from} to Op ${to} modulation mode`, [
            ...["Phase Modulation", "Ring Modulation", "Linear FM", "Exponential FM"].map((label, index): Entry =>
                ({label, checked: get(`${name}.mode`) === index, action: () => change(`${name}.mode`, index)})), null,
            ...["RM by Signal", "RM by abs(Signal)", "RM by (1+Signal)/2"].map((label, index): Entry => ({
                label, checked: get(`${name}.mode`) === 1 && get(`${name}.ringScale`) === index, enabled: get(`${name}.mode`) === 1, action: () => change(`${name}.ringScale`, index)
            }))
        ]))
        return cell(name, matrixAt(from, to), "", light(`${name}.active`, "power", [4, 4, 16, 16]), mode,
            dial({name: `${name}.depth`, box: [28, 0, 45, 45], cubic: true, wake: {from: "minimum", switches: [`${name}.active`, `op${from}Source.active`]}}),
            label(`Op ${from} ${from === to - 1 ? Arrow : "+"}`, [0, 47, 73, 18]))
    }

    const loudness = new Float32Array(9)
    const mixer = (op: int): HTMLElement => {
        const name = `op${op}Mixer`
        return cell(name, [486, 157 + (op - 1) * 69, 122, 65], "", light(`${name}.active`, "power", [4, 4, 16, 16]),
            toggle(`${name}.solo`, "S", [3, 26, 16, 17]),
            dial({name: `${name}.level`, box: [28, 0, 45, 45], wake: {from: "minimum", switches: [`${name}.active`, `op${op}Source.active`]}}),
            label(`Op ${op} Level`, [0, 47, 73, 18]), dial({name: `${name}.pan`, box: [77, 0, 45, 45]}), label("Pan", [77, 47, 45, 18]))
    }
    const meters = Ops.map(op => levels([616, 157 + (op - 1) * 69, 13, 45], false, () => [loudness[op - 1], loudness[op - 1]]))
    const [output, updateOutput] = levels([894, 4, 150, 29], true, () => [loudness[LeftOut], loudness[RightOut]])

    const macro = (op: int): HTMLElement => {
        const name = `macro${op}`
        const used = (): boolean => uses[op - 1].length > 0
        const count = button(() => String(uses[op - 1].length), [0, 26, 24, 17], element => popup(element, model.macroTitle(op),
            uses[op - 1].map(({node, target, modulated}): Entry =>
                ({label: `${node.used} \u2014 ${target}${modulated ? " (mod)" : ""}`, action: () => select(node)}))), used)
        return cell(name, [9 + (op - 1) * 77, 601, 73, 65], "", light(`${name}.power`, "power", [4, 4, 16, 16]), count,
            dial({name: `${name}.level`, box: [28, 0, 45, 45]}), label(() => model.macroTitle(op), [0, 47, 73, 18], "", used))
    }
    const main = (node: string, name: string, text: string, x: int): HTMLElement =>
        cell(node, [486 + x, 58, 45, 65], "", dial({name, box: [0, 0, 45, 45]}), label(text, [0, 47, 45, 18]))

    const gear = place(<div className="button gear">{icon("settings")}</div>, [494, 609, 53, 53])
    gear.onpointerdown = event => {if (widgets.isPress(event)) {toggleSettings()}}
    cells.set("settings", gear)
    let voices = 0
    lifecycle.own(project.floats(LevelsKey, values => {
        loudness.set(values.subarray(0, loudness.length))
        voices = Math.round(values[VoiceCount])
    }))

    // the analyzer lies over the left side, as in the page of the original
    let analyzer: Nullable<Terminable & {readonly element: HTMLElement}> = null
    const toggleAnalyzer = (): void => {
        if (analyzer === null) {
            analyzer = Analyzer(context, widgets)
            root.append(analyzer.element)
            return
        }
        analyzer.terminate()
        analyzer.element.remove()
        analyzer = null
    }
    const wave = canvas(29, 29)
    wave.draw(graphics => analyzerIcon(graphics, 29))
    const analyze = place(<div className="button">{wave.element}</div>, [861, 4, 29, 29])
    analyze.onpointerdown = event => {if (widgets.isPress(event)) {toggleAnalyzer()}}

    const visit = (address: string): void => {window.open(address, "_blank", "noopener")}
    // over everything, a press outside of its content closes it
    const overlay = (content: HTMLElement): Exec => {
        const element: HTMLElement = <div className="overlay">{content}</div>
        element.onpointerdown = event => {if (event.target === element) {element.remove()}}
        element.oncontextmenu = event => {
            event.preventDefault()
            event.stopPropagation()
        }
        root.append(element)
        return () => element.remove()
    }
    const about = (): void => {
        const info: ReadonlyArray<readonly [string, string]> = [
            ["Version", "Six Sines 1.2.0 (main/03f3b9a), ported to openDAW"], ["Host", "openDAW"],
            ["Sample Rate", `${project.sampleRate.toFixed(0)} Hz`]
        ]
        const link = (text: string, action: Exec): HTMLElement => {
            const element: HTMLElement = <div className="button">{text}</div>
            element.onpointerdown = event => {
                event.stopPropagation()
                action()
            }
            return element
        }
        const content: HTMLElement = <div className="about">
            <div className="side">
                <img src={Logo} alt=""/>
                {link("Read the Manual", () => visit(Manual))}{link("Get the Source", () => visit(Repository))}
                {link("Copy Info", () => {navigator.clipboard.writeText(info.map(([key, value]) => `${key}: ${value}\n`).join("")).catch(() => {})})}
            </div>
            <div className="text">
                <header><h1>Six Sines</h1><h2>An Audio-rate Modulation Synth<br/>by BaconPaul</h2></header>
                {Acknowledgements.map(text => <p>{text}</p>)}
            </div>
            <dl>{info.flatMap(([key, value]) => [<dt>{key}</dt>, <dd>{value}</dd>])}</dl>
        </div>
        const close = overlay(content)
        content.onpointerdown = close
    }
    const askAuthor = (): void => {
        const input: HTMLInputElement = <input className="name" value={model.author.getValue()}/>
        const finish = (taken: boolean): void => {
            close()
            if (taken) {context.edit(() => model.author.setValue(input.value.trim()))}
        }
        const choice = (text: string, taken: boolean): HTMLElement => {
            const element: HTMLElement = <div className="button">{text}</div>
            element.onclick = () => finish(taken)
            return element
        }
        input.onkeydown = event => {
            event.stopPropagation()
            if (event.key === "Enter") {finish(true)} else if (event.key === "Escape") {finish(false)}
        }
        const close = overlay(<div className="prompt">
            <h5>Set Author</h5><p>Please provide the author name you want embedded in the patch.</p>{input}
            <div className="choices">{choice("Cancel", false)}{choice("OK", true)}</div>
        </div>)
        input.focus()
        input.select()
    }

    const shownName = (): string => `${model.patch.getValue() === "" ? "Init" : model.patch.getValue()}${dirty ? " *" : ""}`
    // a picker that is closed rejects, there is nothing to say then
    const report = (error: unknown): void => {
        if (error instanceof DOMException && error.name === "AbortError") {return}
        context.ui.notify(error instanceof Error ? error.message : String(error))
    }
    const loadFile = async (): Promise<void> => {
        const [file] = await services.openFiles({types: PatchFiles})
        if (!isDefined(file)) {return}
        const patch = read(await file.text(), file.name)
        if (!isDefined(patch)) {throw new Error(`${file.name} is not a patch of Six Sines.`)}
        model.load(-1)
        model.apply(patch.name, patch.author, patch.macros, patch.values)
    }
    const saveFile = async (): Promise<void> => {
        const name = model.patch.getValue().split("/").at(-1) ?? "Init"
        const {values, macros} = model.snapshot()
        const text = write({name, author: model.author.getValue(), macros, values: new Map(Object.entries(values))})
        await services.saveFile(new TextEncoder().encode(text).buffer, {suggestedName: `${name}.sxsnp`, types: PatchFiles})
    }
    const presets = (at: HTMLElement | readonly [number, number]): void => {
        const current = model.index()
        const folders = [...new Set(Patches.map(([folder]) => folder))]
        popup(at, "Main Menu", [
            {
                label: "Factory Presets", children: folders.map((folder): Entry => ({
                    label: folder, children: Patches.flatMap(([other, label], index): ReadonlyArray<Entry> =>
                        other === folder ? [{label, checked: index === current, action: () => model.load(index)}] : [])
                }))
            }, null,
            {label: "Load Patch", action: () => {loadFile().catch(report)}}, {label: "Save Patch", action: () => {saveFile().catch(report)}}, null,
            {label: model.author.getValue() === "" ? "Set Author" : `Set Author (${model.author.getValue()})`, action: askAuthor}, null,
            {label: "Reset to Init", action: () => model.load(-1)}, null,
            {label: analyzer === null ? "Show Analyzer" : "Hide Analyzer", action: toggleAnalyzer}, null,
            {label: "Read the Manual", action: () => visit(Manual)}, {label: "Get the Source", action: () => visit(Repository)}, null,
            {label: "About Six Sines", action: about}
        ])
    }
    const jog = stepper([110, 4, 747, 29], {
        className: "patch", text: shownName, menu: presets,
        // a file that was loaded has no place among them, the arrows begin at the first
        step: way => {
            const count = Patches.length + 1
            model.load((model.index() + 1 + way + count) % count - 1)
        }
    })
    const navigation = (event: MouseEvent): void => {
        const list = (label: string, nodes: ReadonlyArray<Node>, name: (node: Node) => string): Entry =>
            ({label, children: nodes.map(node => ({label: name(node), action: () => select(node)}))})
        const of = (kind: Node["kind"]): ReadonlyArray<Node> => Nodes.filter(node => node.kind === kind)
        popup(pointOf(event), "Navigation", [
            {label: "Preset Browser", action: () => presets(jog)}, null,
            list("Sources", of("source"), ({name}) => `Op ${name[2]} Ratio`), list("Matrix Feedback", of("feedback"), ({name}) => `Op ${name[2]} Feedback Level`),
            list("Matrix Modulation", of("matrix"), ({name}) => `Op ${name[2]} to Op ${name[5]} Level`),
            list("Mixer", of("mixer"), ({name}) => `Op ${name[2]} Level`), list("Macros", of("macro"), ({name}) => model.macroTitle(Number(name[5]))),
            list("Main", ["main", "panMod", "tune"].map(nodeOf), ({name}) => name === "main" ? "Main Level" : name === "tune" ? "Main Tune" : "Main Pan"), null,
            {label: "Settings", action: settings}, null,
            {label: analyzer === null ? "Show Analyzer" : "Hide Analyzer", action: toggleAnalyzer}, null, {label: "About Six Sines", action: about}
        ])
    }
    const editMenu = (element: HTMLElement): void => {
        if (selected === null || selected === "settings") {return}
        const {name, kind} = selected
        const hold = (part: string): void => {clip = model.copy(name, part)}
        const group = (title: string, part: string, type: string): ReadonlyArray<Entry> => [
            {label: `Copy ${title}`, action: () => hold(part)},
            {label: `Paste ${title}`, enabled: clip?.type === type, action: () => {if (clip !== null) {model.paste(name, clip)}}},
            {label: `Reset ${title}`, action: () => model.reset(name, part)}
        ]
        const isWhole = kind === "source" || kind === "mixer" || kind === "matrix" || kind === "feedback"
        popup(element, titleOf(), [
            ...(isWhole ? [...group("Node", "node", kind), null] : []), ...group("Envelope", "envelope", "envelope"), null,
            ...group("LFO", "lfo", "lfo"), null, ...group("Modulation", "modulation", "modulation")
        ])
    }

    const crest = canvas(116, 35)
    crest.draw(logo)
    const title: HTMLElement = <h4/>
    watch(titleOf, text => title.textContent = text)
    const address = label("https://github.com/baconpaul/six-sines", [3, 675, 340, 13], "foot left")
    address.onclick = () => visit(Repository)
    const edit = panel("", [644, 33, 404, 642], editMenu)
    edit.classList.add("edit")
    edit.querySelector("h4")!.replaceWith(title)
    root.append(
        place(crest.element, [0, 0, 116, 35]), jog, analyze, output,
        panel("Source", [0, 33, 477, 99], sourceMenu), panel("Main", [477, 33, 167, 99]), panel("Matrix", [0, 132, 477, 444]),
        panel("Mixer", [477, 132, 167, 444]), panel("Macros", [0, 576, 477, 99]), panel("Settings", [477, 576, 167, 99]), edit,
        ...[1, 3, 5].map(row => place(<div className="stripe"/>, [14, 158 + row * 69, 460, 63])),
        ...[1, 3, 5].map(column => place(<div className="stripe"/>, [9 + column * 77, 157, 73, 414])),
        ...Ops.map(source), main("main", "main.level", "Level", 0), main("panMod", "main.pan", "Pan", 49), main("tune", "main.fine", "Tune", 98),
        ...Ops.map(feedback), ...Ops.flatMap(to => Ops.filter(from => from < to).map(from => matrix(from, to))),
        ...Ops.map(mixer), ...meters.map(([element]) => element), ...Ops.map(macro), gear,
        label(() => `Voices: ${voices}`, [555, 617, 80, 18]), area, address,
        label("1.2.0 (openDAW)", [344, 675, 360, 13], "foot"), label(`03f3b9a @ ${(project.sampleRate / 1000.0).toFixed(1)}k`, [745, 675, 300, 13], "foot right")
    )
    root.oncontextmenu = event => {
        event.preventDefault()
        navigation(event)
    }
    lifecycle.ownAll(
        AnimationFrame.add(() => {
            const changed = model.takeChange()
            if (changed) {look()}
            // automation moves values without a change of the project
            if (changed || project.isPlaying.getValue() || voices !== shownVoices) {widgets.refresh()}
            shownVoices = voices
            meters.forEach(([_, update]) => update())
            updateOutput()
        }),
        {
            terminate: () => {
                widgets.closeMenu()
                analyzer?.terminate()
            }
        }
    )
    let shownVoices = 0
    return root
}
