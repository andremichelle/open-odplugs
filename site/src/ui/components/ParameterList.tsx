import css from "./ParameterList.sass?inline"
import {Lifecycle, Terminator} from "@opendaw/lib-std"
import {createElement, replaceChildren} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {PluginParameter, PluginSession} from "@/opendaw/PluginSession"

const className = Html.adoptStyleSheet(css, "ParameterList")

type Construct = { lifecycle: Lifecycle, session: PluginSession, filter: HTMLInputElement, count: HTMLElement }

// The plugin's automatable parameters as openDAW sees them, a slider each. Changes from the editor flash.
export const ParameterList = ({lifecycle, session, filter, count}: Construct) => {
    const element: HTMLElement = <div className={className}><p className="empty">This plugin has no parameters</p></div>
    const rows: Array<{ element: HTMLElement, text: string }> = []
    const rowsLifecycle = lifecycle.own(new Terminator())
    const Row = (parameter: PluginParameter) => {
        // the track fills up to the value
        const fill = (unitValue: number) => range.style.setProperty("--fill", `${unitValue * 100.0}%`)
        const range: HTMLInputElement = (
            <input type="range" min="0" max="1" step="0.001"
                   oninput={() => {
                       editing = true
                       fill(Number(range.value))
                       session.setParameter(parameter, Number(range.value))
                       editing = false
                   }}/>
        )
        const value: HTMLElement = <span className="value"/>
        const row: HTMLElement = (
            <div className="param">
                <span className="name" title={parameter.name}>{parameter.name}</span>
                {range}
                {value}
            </div>
        )
        let editing = false
        let timer = 0
        const update = () => {
            const {value: text, unit} = parameter.getPrintValue()
            value.textContent = `${text}${unit.length > 0 ? ` ${unit}` : ""}`
            if (editing) {return}
            range.value = String(parameter.getUnitValue())
            fill(parameter.getUnitValue())
            row.classList.add("flash")
            clearTimeout(timer)
            timer = window.setTimeout(() => row.classList.remove("flash"), 300)
        }
        update()
        rowsLifecycle.own(parameter.subscribe(update))
        rows.push({element: row, text: parameter.name.toLowerCase()})
        return row
    }
    const build = () => {
        rowsLifecycle.terminate()
        rows.length = 0
        const parameters = session.parameters()
        count.textContent = parameters.length > 0 ? String(parameters.length) : ""
        if (parameters.length === 0) {return}
        replaceChildren(element, parameters.map(Row))
        rows.forEach(row => row.element.classList.remove("flash"))
        applyFilter()
    }
    const applyFilter = () => {
        const query = filter.value.trim().toLowerCase()
        rows.forEach(row => row.element.hidden = query !== "" && !row.text.includes(query))
    }
    filter.oninput = applyFilter
    build()
    return element
}
