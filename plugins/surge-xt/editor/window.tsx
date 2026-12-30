import css from "./Editor.sass?inline"
import library from "./library.json"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {clamp, isDefined} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {color, image, loadFont, sizeOf} from "./skin"
import {Engine} from "./engine"
import {Library, View} from "./view"
import {Controls} from "./controls"
import {Displays} from "./displays"
import {Sections} from "./sections"
import {Overlays} from "./overlays"
import {sourceOf} from "./routing"

const className = Html.adoptStyleSheet(css, "SurgeWindow")
const [Width, Height] = [904, 569]
export const WindowSize = {width: Math.round(Width * 1.25), height: Math.round(Height * 1.25)} as const

type Section = (context: PluginEditorContext) => ReadonlyArray<HTMLElement>

// The window of the original in its dark skin. The patch browser gave its place to a display of the control under the pointer, the presets are in
// the header of the device
export const SurgeWindow = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, project} = context
    const engine = Engine(context)
    const view = View(context, engine, library as unknown as Library)
    loadFont().then(() => view.zoom.setValue(view.zoom.getValue() + 1e-6), () => {})

    const stage: HTMLElement = <div className="stage"/>
    const {width, height} = sizeOf(102)
    Object.assign(stage.style, {backgroundImage: image(102) ?? "", backgroundSize: `${width}px ${height}px`})
    for (const name of ["osc.wavename.background", "osc.wavename.text", "osc.type.text", "osc.type.text.hover", "filtermenu.value", "filtermenu.value.hover", "waveshaper.text",
        "slider.light.label", "slider.dark.label", "slider.modulation.positive", "slider.modulation.negative", "effect.label.text", "effect.label.separator",
        "effect.label.presetname", "effect.menu.text", "effect.menu.text.hover", "lfo.title.text", "formulaeditor.background", "formulaeditor.text"]) {
        stage.style.setProperty(`--${name.replaceAll(".", "-")}`, color(name))
    }

    // a part of the panel that is built anew when what it shows is another one
    const section = (build: Section, ...triggers: ReadonlyArray<{ subscribe: (observer: () => void) => { terminate: () => void } }>): HTMLElement => {
        const host: HTMLElement = <div className="section"/>
        const state: { scope?: PluginEditorContext.Scope } = {}
        const run = (): void => {
            state.scope?.terminate()
            const scope = context.scope()
            state.scope = scope
            host.replaceChildren(...build(scope.context))
        }
        run()
        lifecycle.ownAll(...triggers.map(trigger => trigger.subscribe(run)), {terminate: () => state.scope?.terminate()})
        return host
    }
    const parts = (context: PluginEditorContext): ReturnType<typeof Sections> => {
        const controls = Controls(context, view)
        return Sections({context, view, controls, displays: Displays(context, view, controls)})
    }
    const {scene, osc, lfo, effect, sends, layer, zoom} = view

    const readout = (): HTMLElement => {
        const name: HTMLElement = <strong/>, value: HTMLElement = <span className="value"/>, routes: HTMLElement = <span className="routes"/>
        const element: HTMLElement = <output className="readout" ariaLive="polite">{name}{value}{routes}</output>
        const update = (): void => {
            const path = view.reading.getValue(), pointed = view.pointed.getValue()
            if (isDefined(path)) {
                const info = engine.info(path)
                name.textContent = info?.fullName ?? ""
                value.textContent = info?.text ?? ""
                const armed = view.armed.getValue() && view.canModulate(path)
                const list = view.routingsOf(path).filter(({muted}) => !muted).map(({source}) => sourceOf(source)?.name ?? source)
                routes.textContent = armed ? `drag for the depth of ${sourceOf(view.source.getValue())?.name}` : list.length > 0 ? `modulated by ${list.join(", ")}` : ""
            } else if (isDefined(pointed)) {
                const count = view.routings.getValue().filter(({source}) => source === pointed).length
                name.textContent = sourceOf(pointed)?.name ?? ""
                value.textContent = ""
                routes.textContent = count === 0 ? "modulates nothing yet" : `modulates ${count} ${count === 1 ? "parameter" : "parameters"}`
            } else {
                name.textContent = view.armed.getValue() ? `${sourceOf(view.source.getValue())?.name}` : ""
                value.textContent = ""
                routes.textContent = view.armed.getValue() ? "drag the green handles, click the source again to end" : ""
            }
        }
        lifecycle.ownAll(view.reading.subscribe(update), view.pointed.subscribe(update), view.armed.subscribe(update), view.routings.subscribe(update), engine.subscribe(changed => {
            const path = view.reading.getValue()
            if (isDefined(path) && changed.has(path)) {update()}
        }))
        update()
        return element
    }
    const overlay = section(context => {
        const name = layer.getValue()
        const controls = Controls(context, view)
        return name === "" ? [] : Overlays(context, view, controls, Displays(context, view, controls), name)
    }, layer, ...[scene, osc, lfo])

    stage.append(
        section(context => parts(context).global(), zoom), section(context => parts(context).oscillator(), scene, osc, zoom), section(context => parts(context).scene(), scene, sends, zoom),
        section(context => parts(context).lfo(), scene, lfo, zoom), section(context => parts(context).effects(), sends, zoom), section(context => parts(context).effect(), effect, zoom),
        section(context => parts(context).sources(), zoom), section(context => parts(context).tools()), readout(), overlay)
    const element: HTMLElement = <div className={`${className} window`}>{stage}</div>
    lifecycle.own(project.floats(1000, ([left, right, voices, refused]) => {
        view.peaks.setValue([left, right])
        view.voices.setValue(voices)
        view.refused.setValue(refused)
    }))
    const fit = {timer: 0}
    const observer = new ResizeObserver(() => {
        const {clientWidth, clientHeight} = element
        if (clientWidth === 0 || clientHeight === 0) {return}
        const scale = clamp(Math.min(clientWidth / Width, clientHeight / Height), 0.5, 4)
        stage.style.transform = `translate(${Math.round((clientWidth - Width * scale) / 2)}px, ${Math.round((clientHeight - Height * scale) / 2)}px) scale(${scale})`
        // the pictures and the length of the drags follow once the size is found
        window.clearTimeout(fit.timer)
        fit.timer = window.setTimeout(() => {if (Math.abs(view.zoom.getValue() - scale) > 0.005) {view.zoom.setValue(scale)}}, 150)
    })
    observer.observe(element)
    lifecycle.own({
        terminate: () => {
            observer.disconnect()
            window.clearTimeout(fit.timer)
        }
    })
    return element
}
