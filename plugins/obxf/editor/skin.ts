import {Html} from "@opendaw/lib-dom"
import {Bounds, Images, Layout} from "./assets"

// a class for each picture of the original
export const className = Html.adoptStyleSheet(
    Object.entries(Images).map(([name, url]) => `component.i-${name},component .i-${name}{background-image:url(${url})}`).join(""), "OBXfSkin")

// puts an element where the original has the widget with this name
export const place = (element: HTMLElement, widget: string): HTMLElement => {
    const [x, y, width, height]: Bounds = Layout[widget]
    element.classList.add("at")
    Object.assign(element.style, {left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`})
    return element
}
