import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {color, loadFont} from "./skin"
import {Quiet} from "./engine"
import {View} from "./view"
import {Controls} from "./controls"
import {Displays} from "./displays"
import {Macro, Sections} from "./sections"
import {Sources} from "./routing"
import {SurgeWindow, WindowSize} from "./window"

export {SurgeWindow}
const className = Html.adoptStyleSheet(css, "SurgePanel")
const Scale = 192 / 170
const Names = {
    volume: "Global Volume", "filter1.cutoff": "Cutoff 1", "filter1.resonance": "Resonance 1", "filter2.cutoff": "Cutoff 2", "filter2.resonance": "Resonance 2", "portamento": "Portamento",
    "ampEnvelope.attack": "Attack", "ampEnvelope.decay": "Decay", "ampEnvelope.sustain": "Sustain", "ampEnvelope.release": "Release",
    activeScene: "Scene", sceneMode: "Scene Mode", polyphony: "Polyphony", splitPoint: "Split"
}

// What is played with, from the pieces of the window. The button opens all of it. The second engine starts with the window only
export default (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui, project} = context
    ui.presetSteps()
    loadFont().catch(() => {})
    const view = View(context, Quiet(context, Names), {effects: [], modulators: []})
    view.zoom.setValue(Scale)
    const controls = Controls(context, view), {at, slider} = controls
    const displays = Displays(context, view, controls)
    const open = (): void => ui.window({title: "Surge XT", icon: "Piano", ...WindowSize}, SurgeWindow)
    const card = (kind: string, x: number, w: number): HTMLElement => at(<div className={`card ${kind}`}/>, x, 2, w, 166)
    const title = (text: string, x: number, w: number, kind: string = ""): HTMLElement => at(<h2 className={kind}>{text}</h2>, x, 5, w, 16)
    const legend = (text: string, x: number, y: number, w: number, kind: string = ""): HTMLElement => at(<h5 className={kind}>{text}</h5>, x, y, w, 11)

    const played: HTMLElement = <div className="section"/>
    const scope: { current?: PluginEditorContext.Scope } = {}
    lifecycle.ownAll(view.scene.catchupAndSubscribe(owner => {
        const s = owner.getValue()
        scope.current?.terminate()
        scope.current = context.scope()
        const {slider} = Controls(scope.current.context, view)
        played.replaceChildren(
            ...["filter1.cutoff", "filter1.resonance", "filter2.cutoff", "filter2.resonance", "portamento"].map((name, index) => slider(152, 24 + index * 28, `${s}.${name}`, {handle: "defH"})),
            ...["attack", "decay", "sustain", "release"].map((name, index) => slider(304 + index * 20, 48, `${s}.ampEnvelope.${name}`, {vertical: true})))
    }), {terminate: () => scope.current?.terminate()}, project.floats(1000, ([left, right, voices]) => {
        view.peaks.setValue([left, right])
        view.voices.setValue(voices)
    }))
    const meter = displays.meter()
    const [scenes, mode, split, voices] = Sections({context, view, controls, displays}).global()
    at(scenes, 8, 27, 40, 42)
    at(mode, 53, 27, 40, 42)
    at(split, 99, 32, 43, 14)
    at(voices, 99, 58, 43, 14)
    at(meter, 13, 102, 123, 13)
    const macros = Sources.filter(({y}) => y === 0).map((it, index) => {
        const element = Macro({context, view, controls}, it, () => [], () => {})
        element.className = "source used macro"
        return at(element, 394, 6 + index * 20, 89, 20)
    })
    const stage: HTMLElement = (
        <div className="stage">
            {card("", 2, 146)}{card("", 150, 146)}{card("", 298, 90)}{card("blue", 390, 98)}
            {title("Scene", 2, 146)}{title("Filter", 150, 146)}{title("Amp EG", 298, 90)}
            {legend("Split", 99, 21, 43)}{legend("Poly", 99, 47, 43)}{scenes}{mode}{split}{voices}
            {slider(5, 74, "volume", {handle: "defH"})}{meter}
            {at(<button className="open" onclick={open}>Editor</button>, 13, 128, 123, 30)}
            {played}{["A", "D", "S", "R"].map((letter, index) => legend(letter, 304 + index * 20, 133, 22))}
            <div className="sources">{macros}</div>
        </div>
    )
    for (const name of ["slider.light.label", "slider.dark.label"]) {stage.style.setProperty(`--${name.replaceAll(".", "-")}`, color(name))}
    const element: HTMLElement = <div className={`${className} panel`}>{stage}</div>
    element.style.width = `${Math.ceil(490 * Scale)}px`
    return element
}
