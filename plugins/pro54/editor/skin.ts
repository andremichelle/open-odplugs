import {Html} from "@opendaw/lib-dom"
import {Images} from "./assets"

// the original shows its pictures one and a half times as large as they are
export const Scale = 1.5

// a class for each picture of the original
export const className = Html.adoptStyleSheet(
    Object.entries(Images).map(([name, url]) => `component.i-${name},component .i-${name}{background-image:url(${url})}`).join(""), "Pro54Skin")

// puts an element where the original has it, in the pixels of its pictures
export const place = (element: HTMLElement, x: number, y: number, width: number, height: number): HTMLElement => {
    element.classList.add("at")
    Object.assign(element.style, {left: `${x * Scale}px`, top: `${y * Scale}px`, width: `${width * Scale}px`, height: `${height * Scale}px`})
    return element
}
