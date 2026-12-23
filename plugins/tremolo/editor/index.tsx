import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"

const className = Html.adoptStyleSheet(css, "TremoloEditor")

export default (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, parameters, theme} = context
    const factory = DefaultFactory.of(context)
    const rate = parameters.number("rate")
    const depth = parameters.number("depth")
    // one second of the level the tremolo applies
    const display = factory.canvas(({context: graphics, devicePixelRatio, width, height}) => {
        const cycles = rate.getControlledValue()
        const amount = depth.getControlledValue()
        const margin = devicePixelRatio * 2
        graphics.beginPath()
        for (let x = 0; x <= width; x++) {
            const gain = 1.0 - amount * 0.5 * (1.0 - Math.cos(x / width * cycles * Math.PI * 2.0))
            const y = margin + (height - margin * 2) * (1.0 - gain)
            if (x === 0) {graphics.moveTo(x, y)} else {graphics.lineTo(x, y)}
        }
        graphics.lineWidth = devicePixelRatio
        graphics.strokeStyle = theme.display(0.75)
        graphics.stroke()
    })
    lifecycle.own(rate.catchupAndSubscribe(display.update))
    lifecycle.own(depth.catchupAndSubscribe(display.update))
    return (
        <div className={className}>
            {display.element}
            <div className="controls">
                {factory.knob(rate)}
                {factory.knob(depth)}
            </div>
        </div>
    )
}
