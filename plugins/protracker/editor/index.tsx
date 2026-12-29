import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {isDefined} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {acceptModules, moduleEntries} from "./menu"
import {Mixer} from "./mixer"
import {cellTexts, hex, isEmpty, readCell, Rows, titleOf} from "./module"
import {Song} from "./song"
import {watchStatus} from "./status"
import {TrackerWindow} from "./window"

export {TrackerWindow}

const className = Html.adoptStyleSheet(css, "ProTrackerEditor")
const Channels = [0, 1, 2, 3] as const
const HeadHeight = 14
const RowHeight = 9
const IndexWidth = 16

export default (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, parameters, theme, ui} = context
    const factory = DefaultFactory.of(context)
    const song = new Song(context)
    const mutes = Channels.map(channel => parameters.boolean(`channel${channel + 1}.mute`))
    const open = (): void => ui.window({title: "ProTracker", icon: "Waveform", width: 960, height: 640}, TrackerWindow)
    // the pattern as it runs through the middle row
    const display = factory.canvas(({context: graphics, devicePixelRatio, width, height}) => {
        graphics.save()
        graphics.scale(devicePixelRatio, devicePixelRatio)
        const [w, h] = [width / devicePixelRatio, height / devicePixelRatio]
        const column = (w - IndexWidth) / 4
        const pattern = song.pattern(song.positions[status.position] ?? 0)
        const middle = HeadHeight + Math.floor((h - HeadHeight - RowHeight) / 2)
        graphics.fillStyle = theme.grid(0.12)
        graphics.fillRect(0, middle, w, RowHeight)
        graphics.font = "500 6.5px ui-monospace, Menlo, Consolas, monospace"
        graphics.textBaseline = "middle"
        for (let offset = -Math.ceil(middle / RowHeight); middle + offset * RowHeight < h; offset++) {
            const row = status.row + offset
            const y = middle + (offset + 0.5) * RowHeight
            if (row < 0 || row >= Rows || y < HeadHeight + 2) {continue}
            graphics.textAlign = "center"
            graphics.fillStyle = theme.grid(row % 4 === 0 ? 0.6 : 0.3)
            graphics.fillText(hex(row, 2), IndexWidth / 2, y)
            for (const channel of Channels) {
                const cell = readCell(pattern, row, channel)
                const muted = mutes[channel].getControlledValue()
                const texts = cellTexts(cell)
                const left = IndexWidth + channel * column
                texts.forEach((text, index) => {
                    const filled = !isEmpty(cell) && !/^[-.]+$/.test(text)
                    graphics.fillStyle = !filled ? theme.grid(0.18) : muted ? theme.grid(0.4) : index === 0
                        ? theme.display(offset === 0 ? 1.0 : 0.75) : theme.color(index === 1 ? "green" : "orange", offset === 0 ? 1.0 : 0.65)
                    graphics.fillText(text, left + column * [0.22, 0.52, 0.8][index], y)
                })
            }
        }
        graphics.fillStyle = theme.grid(0.05)
        graphics.fillRect(0, 0, w, HeadHeight - 2)
        graphics.font = theme.font(8)
        graphics.textAlign = "center"
        graphics.fillStyle = theme.grid(0.6)
        graphics.fillText(hex(status.position, 2), IndexWidth / 2, HeadHeight / 2 - 1)
        for (const channel of Channels) {
            const left = IndexWidth + channel * column + 2
            graphics.fillStyle = theme.grid(0.15)
            graphics.fillRect(left, 5, column - 4, 2)
            graphics.fillStyle = theme.color("green")
            graphics.fillRect(left, 5, (column - 4) * Math.min(1.0, Math.sqrt(status.levels[channel])), 2)
        }
        graphics.restore()
    })
    const status = watchStatus(context, display.update)
    display.element.onclick = open
    const title: HTMLElement = <div className="title"/>
    const show = (): void => {
        title.textContent = titleOf(song.header) || "Untitled"
        display.update()
    }
    const moduleButton: HTMLElement = <div className="action dropdown">Module</div>
    const editorButton: HTMLElement = <div className="action">Editor</div>
    editorButton.onclick = open
    const panel: HTMLElement = (
        <div className={className}>
            <div className="display">{title}{display.element}</div>
            <div className="side">
                {Mixer(context)}
                <div className="actions">{moduleButton}{editorButton}</div>
            </div>
        </div>
    )
    acceptModules(context, song, panel)
    lifecycle.ownAll(
        song.subscribe(show),
        ...mutes.map(mute => mute.subscribe(display.update)),
        ui.menu(moduleButton, () => moduleEntries(context, song)),
        ui.contextMenu(panel, () => moduleEntries(context, song)),
        ui.tooltip(display.element, () => isDefined(song.positions[status.position]) ? "Opens the editor" : ""))
    ui.deviceMenu(() => moduleEntries(context, song))
    show()
    return panel
}
