import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Events, Html} from "@opendaw/lib-dom"
import {DefaultObservableValue, Exec, int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Control} from "./control"
import {Modulation, Sources, Targets} from "./modulation"
import {Sections} from "./values"
import {WaveDisplay} from "./wave"

const className = Html.adoptStyleSheet(css, "XenonEditor")

// the key the DSP broadcasts the targets at, each from 0 to 1 with its modulation (src/lib.rs)
const LiveKey = 101

// Xenon's page: the sample, the tabs and the sources, the values of the open tab
export default (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, parameters, project, ui} = context
    const modulation = new Modulation(context)
    const {armed} = modulation
    const section = lifecycle.own(new DefaultObservableValue<int>(0))
    const values = Float32Array.from(Targets, target => parameters.number(target).getControlledUnitValue())
    const followers: Array<Exec> = []
    lifecycle.own(project.floats(LiveKey, moved => {
        values.set(moved)
        followers.forEach(follow => follow())
    }))
    const live = (target: int): number => values[target]
    const pages: ReadonlyArray<HTMLElement> = Sections.map(({entries}) => (
        <div className="page">{entries.map(entry => Control({context, modulation, entry, live, follow: update => followers.push(update)}))}</div>
    ))
    const tabs: ReadonlyArray<HTMLElement> = Sections.map(({title}, index) => <div className="tab" onpointerdown={({button}: PointerEvent) => {if (button === 0) {section.setValue(index)}}}>{title}</div>)
    lifecycle.own(section.catchupAndSubscribe(owner => {
        pages.forEach((page, index) => page.classList.toggle("hidden", index !== owner.getValue()))
        tabs.forEach((tab, index) => tab.classList.toggle("active", index === owner.getValue()))
    }))
    const sourceButton = ({name, label, color}: typeof Sources[number], source: int): HTMLElement => {
        const button: HTMLElement = <div className="source" style={{"--color": color}}>{label}</div>
        button.onpointerdown = event => {if (event.button === 0 && !event.ctrlKey) {armed.setValue(armed.getValue() === source ? null : source)}}
        const show = (): void => {button.classList.toggle("used", modulation.uses(source))}
        lifecycle.ownAll(
            armed.catchupAndSubscribe(owner => button.classList.toggle("active", owner.getValue() === source)),
            ...Targets.map(target => modulation.depth(target, source).subscribe(show)))
        show()
        // openDAW sends no mod wheel and no pressure, both are parameters to automate
        return name === "wheel" || name === "pressure" ? ui.parameter(button, parameters.number(name), {change: false, flyout: false}) : button
    }
    lifecycle.own(Events.subscribe(window, "keydown", event => {if (event.key === "Escape") {armed.setValue(null)}}))
    return (
        <div className={className}>
            {WaveDisplay(context, live, over => modulation.pointed.setValue(over))}
            <div className="tabs">{tabs}<div className="sources">{Sources.map(sourceButton)}</div></div>
            {pages}
        </div>
    )
}
