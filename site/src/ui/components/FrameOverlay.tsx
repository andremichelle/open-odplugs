import css from "./FrameOverlay.sass?inline"
import {Exec, isDefined, Option, Procedure, Terminable} from "@opendaw/lib-std"
import {createElement} from "@opendaw/lib-jsx"
import {Events, Html} from "@opendaw/lib-dom"
import {FrameProtocol} from "@vendor/FrameProtocol"

const className = Html.adoptStyleSheet(css, "FrameOverlay")

type Position = { readonly x: number, readonly y: number }

// What an editor's frame cannot draw outside its own area: menus, tooltips and the field to type a value
export namespace FrameOverlay {
    const place = (element: HTMLElement, {x, y}: Position): void => {
        document.body.append(element)
        const {width, height} = element.getBoundingClientRect()
        element.style.left = `${Math.max(0, Math.min(x, innerWidth - width))}px`
        element.style.top = `${Math.max(0, Math.min(y, innerHeight - height))}px`
    }

    export const menu = (entries: ReadonlyArray<FrameProtocol.MenuData>, position: Position,
                         choose: Procedure<number>, closed: Exec): Terminable => {
        const child: { menu: Option<Terminable> } = {menu: Option.None}
        const closeChild = (): void => {
            child.menu.ifSome(open => open.terminate())
            child.menu = Option.None
        }
        const state = {open: true}
        const close = (): void => {
            if (!state.open) {return}
            state.open = false
            closeChild()
            subscriptions.terminate()
            element.remove()
            closed()
        }
        const element: HTMLElement = (
            <div className={Html.buildClassList(className, "menu")}>
                {entries.map(({label, checked, selectable, separatorBefore, children, action}) => {
                    const entry: HTMLElement = (
                        <div className={Html.buildClassList("entry", checked === true && "checked",
                            selectable === false && "disabled", separatorBefore === true && "separated")}
                             onpointerenter={() => {
                                 closeChild()
                                 if (!isDefined(children)) {return}
                                 const {right, top} = entry.getBoundingClientRect()
                                 child.menu = Option.wrap(menu(children, {x: right, y: top}, index => {
                                     close()
                                     choose(index)
                                 }, () => {}))
                             }}
                             onclick={() => {
                                 if (!isDefined(action)) {return}
                                 close()
                                 choose(action)
                             }}>{isDefined(children) ? `${label} ›` : label}</div>
                    )
                    return entry
                })}
            </div>
        )
        const outside = (event: Event): void => {
            if (!(event.target instanceof Element && isDefined(event.target.closest(`.${className}`)))) {close()}
        }
        const subscriptions = Terminable.many(
            Events.subscribe(window, "pointerdown", outside, {capture: true}),
            Events.subscribe(window, "keydown", (event: KeyboardEvent) => {if (event.key === "Escape") {close()}}))
        place(element, position)
        return {terminate: close}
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
