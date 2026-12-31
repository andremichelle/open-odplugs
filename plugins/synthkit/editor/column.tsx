import {createElement} from "@opendaw/lib-jsx"
import {Exec, int, isDefined} from "@opendaw/lib-std"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {Desk} from "./desk"
import {Explain} from "./explain"
import {Module, Slots} from "./model"

type Shown = { readonly key: string, readonly update: Exec }

/** the column at the right: the picked macro, or what the selected module does, or what the patch says */
export const Column = (desk: Desk, selected: () => ReadonlyArray<string>) => {
    const {model, state, context} = desk
    const element: HTMLElement = <aside/>
    const factory = DefaultFactory.of(context)
    const shown: { now: Shown } = {now: {key: "", update: () => {}}}
    const attempt = (text: string): HTMLElement => <div className="try"><h4>Try it</h4><p>{text}</p></div>

    const macro = (index: int): Exec => {
        const input: HTMLInputElement = <input className="name" maxLength={12} placeholder={`Macro ${index + 1}`}/>
        input.onchange = () => {
            model.setMacroName(index, input.value.trim())
            desk.changed()
        }
        input.onkeydown = event => {
            event.stopPropagation()
            if (event.key === "Enter" || event.key === "Escape") {input.blur()}
        }
        const list: HTMLElement = <div className="list"/>
        const empty: HTMLElement = <p>Nothing yet. Drag any knob on the grid up or down.</p>
        element.replaceChildren(
            <label>{`Name of macro ${index + 1}`}</label>, input,
            <div className="turn">{factory.knob(context.parameters.number(`macro${index + 1}`), {label: "Now"})}</div>,
            <p>While this macro is picked, every knob shows how far the macro moves it. Drag a knob to change that.</p>,
            <h4>What it moves</h4>, list, empty,
            <h4>Good to know</h4>,
            <p>Double-click a knob to type the amount. 0 takes it off the macro, and so does its right-click menu.</p>,
            <p>Click the macro again or press Escape to see the knobs' own values.</p>)
        return () => {
            if (input.ownerDocument.activeElement !== input) {input.value = model.patch.names[index]}
            const links = model.patch.links.filter(link => link.macro === index)
            empty.classList.toggle("hidden", links.length > 0)
            list.replaceChildren(...links.flatMap(({module: uuid, field, amount}): ReadonlyArray<HTMLElement> => {
                const module = model.moduleOf(uuid)
                return isDefined(module)
                    ? [<div><span>{`${module.title}, ${desk.nameOf(module.spec, field)}`}</span><b>{`${amount > 0 ? "+" : ""}${Math.round(amount * 100)}%`}</b></div>] : []
            }))
        }
    }
    const explain = (first: Module): Exec => {
        const {spec, uuid} = first
        const {what, knobs, attempt: idea} = Explain.Texts[spec.kind.name]
        const title: HTMLElement = <h2/>
        const comesIn: HTMLElement = <div className="cables-in"/>
        title.style.color = desk.colorOf(spec.signal)
        const labels = Object.entries(knobs).map(([field, text]): HTMLElement => {
            const choice = spec.choices.some(choice => choice.field === field) || spec.inputs.some(({tag}) => typeof tag === "object" && tag.field === field)
            return choice || spec.number ? <p>{`${text.charAt(0).toUpperCase()}${text.substring(1)}`}</p>
                : <p><b>{desk.nameOf(spec, field)}</b>{` ${text}`}</p>
        })
        const moved: HTMLElement = <p/>
        element.replaceChildren(title, <p>{what}</p>, comesIn, ...(labels.length > 0 ? [<h4>Knobs</h4>, ...labels] : []), moved, attempt(idea))
        return () => {
            const module = model.moduleOf(uuid)
            if (!isDefined(module)) {return}
            title.textContent = module.title
            const lines = spec.inputs.flatMap(({name, label, signal}): ReadonlyArray<HTMLElement> => {
                const sources = model.cablesAt({module: uuid, name, isInput: true}).flatMap(({source}) => model.moduleOf(source.module)?.title ?? [])
                if (sources.length === 0 && !isDefined(Explain.Slots[name])) {return []}
                const slot: HTMLElement = <b>{label}</b>
                slot.style.color = desk.colorOf(signal)
                const hint = Explain.Slots[name]
                return [<p>{slot}{`${sources.length > 0 ? ` from ${sources.join(" and ")}` : ""}${isDefined(hint) ? `${sources.length > 0 ? "," : ""} ${hint}` : ""}.`}</p>]
            })
            comesIn.replaceChildren(...(lines.length > 0 ? [<h4>What comes in</h4>, ...lines] : []))
            const macros = Array.from(new Set(model.patch.links.filter(link => link.module === uuid).map(({macro}) => model.macroName(macro))))
            moved.textContent = macros.length > 0 ? `Moved by the macro${macros.length > 1 ? "s" : ""} ${macros.join(" and ")}.` : ""
        }
    }
    const about = (): Exec => {
        const text: HTMLElement = <div className="lesson"/>
        element.replaceChildren(text)
        return () => {
            const lines = (model.patch.text === "" ? `Synthkit\n${Explain.Welcome}` : model.patch.text).split("\n").filter(line => line.trim() !== "")
            text.replaceChildren(...lines.map((line, index): HTMLElement => index === 0 ? <h2>{line}</h2>
                : line.startsWith("Try: ") ? attempt(line.substring(5)) : <p>{line}</p>))
        }
    }
    return {
        element,
        update: (): void => {
            const uuids = selected()
            const module = uuids.length === 1 ? model.moduleOf(uuids[0]) : undefined
            const key = isDefined(state.picked) ? `macro ${state.picked}` : module?.uuid ?? "about"
            if (shown.now.key !== key) {
                shown.now = {key, update: isDefined(state.picked) ? macro(state.picked) : isDefined(module) ? explain(module) : about()}
                element.scrollTop = 0
            }
            shown.now.update()
        }
    }
}
