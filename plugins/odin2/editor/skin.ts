import {Html} from "@opendaw/lib-dom"
import {Aldrich, Bounds, Images, Layout} from "./assets"

// Odin's graphics are drawn for 8 pixels a unit of its layout, here a unit is 5 wide and stays sharp on a fine screen
export const Unit = 5
// JUCE measures a font from the top of its highest to the bottom of its lowest letter, a browser by its em
const Em = 2048 / 2458

// an editor may not load a font, not even from a data url, but it may bring its bytes
document.fonts.add(new FontFace("Aldrich", Uint8Array.from(atob(Aldrich), letter => letter.charCodeAt(0))))

export const className = Html.adoptStyleSheet(
    Object.entries(Images).map(([name, url]) => `component.i-${name},component .i-${name}{background-image:url(${url})}`).join(""), "Odin2Skin")

// where the original has something, seen from the section it is in
export const at = (name: string, right: number = 0, down: number = 0): Bounds => {
    const [x, y, width, height] = Layout[name]
    return [x + right, y + down, width, height]
}
export const place = (element: HTMLElement, [x, y, width, height]: Bounds, letters: number = 0.5): HTMLElement => {
    Object.assign(element.style, {
        left: `${x * Unit}px`, top: `${y * Unit}px`, width: `${width * Unit}px`, height: `${height * Unit}px`, fontSize: `${(height * Unit * letters * Em).toFixed(2)}px`
    })
    return element
}
