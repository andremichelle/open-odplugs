import css from "./FrameOverlay.sass?inline"
import {Option, Terminable} from "@opendaw/lib-std"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"

const className = Html.adoptStyleSheet(css, "FrameOverlay")

type Position = { readonly x: number, readonly y: number }

// What an editor's frame cannot draw outside its own area besides menus: tooltips and the field to type a value
export namespace FrameOverlay {
    const place = (element: HTMLElement, {x, y}: Position): void => {
        document.body.append(element)
        const {width, height} = element.getBoundingClientRect()
        element.style.left = `${Math.max(0, Math.min(x, innerWidth - width))}px`
        element.style.top = `${Math.max(0, Math.min(y, innerHeight - height))}px`
    }

    export const tooltip = (text: string, {x, y}: Position): Terminable => {
        const element: HTMLElement = <div className={Html.buildClassList(className, "tooltip")}>{text}</div>
        place(element, {x: x + 12, y: y + 12})
        return {terminate: () => element.remove()}
    }

    // resolves with the typed text, or none when the field is left without Enter
    export const input = (value: string, unit: string, {x, y}: Position): Promise<Option<string>> => {
        const {promise, resolve} = Promise.withResolvers<Option<string>>()
        const finish = (result: Option<string>): void => {
            field.onblur = null
            element.remove()
            resolve(result)
        }
        const field: HTMLInputElement = (
            <input type="text" value={value} onblur={() => finish(Option.None)} onkeydown={(event: KeyboardEvent) => {
                event.stopPropagation()
                if (event.key === "Enter") {finish(Option.wrap(field.value))}
                if (event.key === "Escape") {finish(Option.None)}
            }}/>
        )
        const element: HTMLElement = <div className={Html.buildClassList(className, "input")}>{field}</div>
        if (unit !== "") {element.setAttribute("unit", unit)}
        // the studio's offset: the field sits centred on the position
        place(element, {x: x - 4, y: y - 16})
        field.select()
        return promise
    }
}
