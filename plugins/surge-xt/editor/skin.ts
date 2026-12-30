import {int, isDefined, Nullable, Optional} from "@opendaw/lib-std"
import data from "./skin.json"
import fonts from "./fonts.json"

// The dark skin of the original, made by engine/tools/skin.mjs
type Variant = "image" | "hover" | "hoverOn" | "sync" | "syncHover"
type Image = { readonly width: number, readonly height: number } & Readonly<Partial<Record<Variant, string>>>
export type Picture = int | "defH" | "modH" | "modV"
type Place = readonly [x: number, y: number, w: number, h: number, style: int, image: int, rows: int, columns: int, offset: int, handle: Nullable<Picture>]
const {images, layout, colors} = data as unknown as {
    images: Readonly<Record<Picture, Image>>, layout: Readonly<Record<string, Place>>, colors: Readonly<Record<string, string>>
}

const urls = new Map<string, string>()
export const image = (id: Picture, variant: Variant = "image"): Optional<string> => {
    const svg = images[id][variant]
    if (!isDefined(svg)) {return undefined}
    const key = `${id}-${variant}`
    const known = urls.get(key)
    if (isDefined(known)) {return known}
    const url = `url("${URL.createObjectURL(new Blob([svg], {type: "image/svg+xml"}))}")`
    urls.set(key, url)
    return url
}
export const sizeOf = (id: Picture): Image => images[id]
export const color = (name: string): string => colors[name]
export const place = (id: string): { x: number, y: number, w: number, h: number, style: int, image: int, rows: int, columns: int, offset: int, handle?: Picture } => {
    const [x, y, w, h, style, image, rows, columns, offset, handle] = layout[id]
    return {x, y, w, h, style, image, rows, columns, offset, handle: handle ?? undefined}
}

// the original's font under a name of our own, as its licence asks for a changed file
export const Font = "Surge Sans"
export const loadFont = (): Promise<unknown> => Promise.all([[fonts.regular, "400"], [fonts.bold, "700"]].map(async ([source, weight]) => {
    const bytes = Uint8Array.from(atob(source), char => char.charCodeAt(0))
    document.fonts.add(await new FontFace(Font, bytes, {weight}).load())
}))
