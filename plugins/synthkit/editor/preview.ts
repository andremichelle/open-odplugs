import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Module} from "./model"
import {Shapes} from "./shapes"
import {Signal} from "./spec"

/** the blocks of the grid, small, each with its picture and without cables */
export const paintPreview = ({context, width, height, devicePixelRatio}: PluginEditorContext.Canvas, theme: PluginEditorContext.Theme,
                             modules: ReadonlyArray<Module>, colorOf: (signal: Signal) => string): void => {
    context.clearRect(0, 0, width, height)
    if (modules.length === 0) {return}
    const [left, top] = [Math.min(...modules.map(({x}) => x)), Math.min(...modules.map(({y}) => y))]
    const [right, bottom] = [Math.max(...modules.map(({x, spec}) => x + spec.width)), Math.max(...modules.map(({y, spec}) => y + spec.height))]
    const inset = 8 * devicePixelRatio
    const scale = Math.min((width - inset * 2) / (right - left), (height - inset * 2) / (bottom - top), 9 * devicePixelRatio)
    const [originX, originY] = [(width - (right - left) * scale) / 2, (height - (bottom - top) * scale) / 2]
    modules.forEach(module => {
        const {spec, x, y} = module
        const [px, py, w, h] = [originX + (x - left) * scale, originY + (y - top) * scale, spec.width * scale, spec.height * scale]
        context.fillStyle = theme.color("cream", 0.1)
        context.beginPath()
        context.roundRect(px, py, w, h, 2 * devicePixelRatio)
        context.fill()
        const shape = Shapes.of(module)
        const color = colorOf(spec.signal)
        if (shape.length === 0) {
            context.fillStyle = color
            context.beginPath()
            context.arc(px + w / 2, py + h / 2, Math.min(2.5 * devicePixelRatio, w / 5), 0, Math.PI * 2)
            return context.fill()
        }
        context.strokeStyle = color
        context.lineWidth = devicePixelRatio
        context.lineJoin = "round"
        context.beginPath()
        shape.forEach(([sx, sy]) => context.lineTo(px + w * (0.12 + sx * 0.76), py + h * (0.75 - sy * 0.5)))
        context.stroke()
    })
}
