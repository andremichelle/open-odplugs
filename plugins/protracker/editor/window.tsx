import css from "./Window.sass?inline"
import {createElement, replaceChildren} from "@opendaw/lib-jsx"
import {AnimationFrame, Events, Html} from "@opendaw/lib-dom"
import {int, isDefined, Nullable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {ChannelMeters} from "./channels"
import {acceptModules, moduleEntries} from "./menu"
import {Mixer} from "./mixer"
import {canInsert, Cell, cellTexts, EmptyCell, hex, isEmpty, noteName, periodOf, readCell, Rows, titleOf} from "./module"
import {SampleEditor} from "./samples"
import {Song} from "./song"
import {watchStatus} from "./status"

const className = Html.adoptStyleSheet(css, "ProTrackerWindow")
const Channels = [0, 1, 2, 3] as const
const decimal = (value: int): string => String(value).padStart(3, "0")

type Step = {readonly pattern: int, readonly row: int, readonly channel: int}

// a number in hex up to `max`, nothing is 0, null for anything else
const readHex = (text: string, max: int): Nullable<int> => {
    if (text.trim() === "") {return 0}
    const value = /^[0-9a-f]+$/i.test(text.trim()) ? Number.parseInt(text, 16) : Number.NaN
    return value <= max ? value : null
}

const field = (length: int, name: string = ""): HTMLInputElement => {
    const input: HTMLInputElement = <input className={name} maxLength={length} spellcheck={false} autocomplete="off"/>
    input.onfocus = () => input.select()
    return input
}

export const TrackerWindow = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, ui} = context
    const song = new Song(context)
    const selected = {position: 0, step: null as Nullable<Step>}
    // while playing the view runs with the song, an open flyout holds it
    const editing = {position: false}
    const positions: HTMLElement = <div className="positions"/>
    const rows: HTMLElement = <div className="rows"/>
    const patternInput = field(2, "pattern")
    const [noteInput, sampleInput, effectInput] = [field(3, "note"), field(2, "sample"), field(3, "effect")]
    const inputs = [noteInput, sampleInput, effectInput]
    const where: HTMLElement = <span className="where"/>
    let items: ReadonlyArray<HTMLElement> = []
    let lines: ReadonlyArray<HTMLElement> = []
    let cells: ReadonlyArray<ReadonlyArray<HTMLElement>> = []
    let shownPattern = -1
    const patternAt = (position: int): int => song.positions[position] ?? 0

    // below its place or to its right, inside the window
    const anchor = (flyout: HTMLElement, target: HTMLElement, below: boolean): void => {
        const [place, frame] = [target.getBoundingClientRect(), element.getBoundingClientRect()]
        const [left, top] = below ? [place.left, place.bottom + 2] : [place.right + 4, place.top]
        const {offsetWidth, offsetHeight} = flyout
        const over = top + offsetHeight > frame.bottom
        flyout.style.left = `${Math.max(0, Math.min(left - frame.left, frame.width - offsetWidth))}px`
        flyout.style.top = `${(over ? (below ? place.top - 2 : frame.bottom) - offsetHeight : top) - frame.top}px`
    }
    const showStep = (): void => {
        cells.forEach((line, row) => line.forEach((cell, channel) => cell.classList.toggle("selected",
            selected.step?.row === row && selected.step.channel === channel && selected.step.pattern === shownPattern)))
        const step = selected.step
        inputs.forEach(input => {
            input.disabled = step === null
            input.classList.remove("invalid")
        })
        const cell = step === null ? EmptyCell : readCell(song.pattern(step.pattern), step.row, step.channel)
        where.textContent = step === null ? "" : `pat ${decimal(step.pattern).slice(1)} row ${hex(step.row, 2)} ch ${step.channel + 1}`
        const cellElement = step === null ? undefined : cells[step.row]?.[step.channel]
        stepFlyout.classList.toggle("hidden", !isDefined(cellElement))
        if (isDefined(cellElement)) {anchor(stepFlyout, cellElement, true)}
        noteInput.value = noteName(cell.period)
        sampleInput.value = hex(cell.sample, 2)
        effectInput.value = hex(cell.effect, 1) + hex(cell.arg, 2)
    }
    const showCell = (row: int, channel: int): void => {
        const cell = readCell(song.pattern(shownPattern), row, channel)
        replaceChildren(cells[row][channel], ...cellTexts(cell).map((text, index) =>
            <span className={/^[-.]+$/.test(text) ? "none" : ["note", "sample", "effect"][index]}>{text}</span>))
        cells[row][channel].classList.toggle("empty", isEmpty(cell))
    }
    const showPattern = (pattern: int): void => {
        shownPattern = pattern
        for (let row = 0; row < Rows; row++) {for (const channel of Channels) {showCell(row, channel)}}
        showStep()
    }
    const showPositions = (): void => {
        items = song.positions.map((pattern, position) => {
            const item: HTMLElement = <div className="item"><span>{decimal(position)}</span><span>{decimal(pattern)}</span></div>
            item.onclick = () => {
                const close = editing.position && selected.position === position
                editing.position = !close
                select(position)
                if (close) {return}
                patternInput.focus()
            }
            return item
        })
        replaceChildren(positions, ...items)
    }
    const markPosition = (): void => {
        items.forEach((item, position) => {
            item.classList.toggle("selected", position === selected.position)
            item.classList.toggle("playing", status.playing && position === status.position)
        })
        patternInput.value = decimal(patternAt(selected.position)).slice(1)
        patternInput.classList.remove("invalid")
        ;[insertBefore, insertAfter].forEach(button => button.classList.toggle("disabled", !canInsert(song.header)))
        positionLabel.textContent = `pos ${decimal(selected.position)}`
        const item = items[selected.position]
        positionFlyout.classList.toggle("hidden", !editing.position || !isDefined(item))
        if (editing.position && isDefined(item)) {anchor(positionFlyout, item, false)}
        remove.classList.toggle("disabled", song.positions.length < 2)
    }
    const select = (position: int): void => {
        selected.position = Math.max(0, Math.min(song.positions.length - 1, position))
        selected.step = null
        const pattern = patternAt(selected.position)
        if (pattern !== shownPattern) {showPattern(pattern)} else {showStep()}
        items[selected.position]?.scrollIntoView({block: "nearest"})
        markPosition()
    }
    const reveal = (row: int): void => {
        const line = lines[row]
        if (isDefined(line)) {rows.scrollTop = line.offsetTop - (rows.clientHeight - line.clientHeight) / 2}
    }
    const showPlaying = (): void => {
        channels.show()
        const follows = selected.step === null && !editing.position
        state.textContent = status.playing ? "playing" : "stopped"
        const moved = follows && status.playing && status.position !== selected.position
        if (moved) {
            selected.position = Math.min(status.position, song.positions.length - 1)
            const pattern = patternAt(selected.position)
            if (pattern !== shownPattern) {showPattern(pattern)}
            items[selected.position]?.scrollIntoView({block: "nearest"})
        }
        const row = status.playing && patternAt(status.position) === shownPattern ? status.row : -1
        lines.forEach((line, index) => line.classList.toggle("playing", index === row))
        if (row >= 0 && follows) {reveal(row)}
        markPosition()
    }
    const open = (step: Step): void => {
        selected.step = step
        editing.position = false
        markPosition()
        showStep()
        cells[step.row][step.channel].scrollIntoView({block: "nearest"})
        if (!inputs.some(input => input === document.activeElement)) {noteInput.focus()}
    }
    // what is typed goes into the step, false when it is no step
    const apply = (): boolean => {
        const step = selected.step
        if (step === null) {return false}
        const before = readCell(song.pattern(step.pattern), step.row, step.channel)
        // a period between two notes stays while its name is not touched
        const period = noteInput.value.trim().toUpperCase() === noteName(before.period) ? before.period : periodOf(noteInput.value)
        const sample = readHex(sampleInput.value, 31)
        const effect = readHex(effectInput.value, 0xFFF)
        noteInput.classList.toggle("invalid", period === null)
        sampleInput.classList.toggle("invalid", sample === null)
        effectInput.classList.toggle("invalid", effect === null)
        if (period === null || sample === null || effect === null) {return false}
        write(step, {period, sample, effect: effect >> 8, arg: effect & 0xFF})
        return true
    }
    const write = (step: Step, cell: Cell): void => {
        const before = readCell(song.pattern(step.pattern), step.row, step.channel)
        if (cellTexts(before).join() === cellTexts(cell).join() && before.period === cell.period) {return}
        song.setCell(step.pattern, step.row, step.channel, cell)
    }
    const move = (by: int, across: int): void => {
        const step = selected.step
        if (step === null || !apply()) {return}
        open({...step, row: (step.row + by + Rows) % Rows, channel: (step.channel + across + 4) % 4})
        inputs.find(input => input === document.activeElement)?.select()
    }
    for (const input of inputs) {
        input.onchange = () => {if (apply()) {showStep()}}
        input.onkeydown = event => {
            event.stopPropagation()
            if (event.key === "Enter") {
                move(1, 0)
            } else if (event.key === "Escape") {
                selected.step = null
                input.blur()
                showStep()
            } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
                event.preventDefault()
                move(event.key === "ArrowUp" ? -1 : 1, 0)
            } else if (event.key === "Tab") {
                const index = inputs.indexOf(input) + (event.shiftKey ? -1 : 1)
                if (index >= 0 && index < inputs.length) {return}
                event.preventDefault()
                move(0, event.shiftKey ? -1 : 1)
                inputs[event.shiftKey ? inputs.length - 1 : 0].focus()
            }
        }
    }
    patternInput.onkeydown = event => {
        event.stopPropagation()
        if (event.key === "Enter") {patternInput.blur()}
        if (event.key === "Escape") {closePosition()}
    }
    patternInput.onchange = () => {
        const pattern = /^[0-9]+$/.test(patternInput.value.trim()) ? Number(patternInput.value) : -1
        const done = pattern === patternAt(selected.position) || song.setPosition(selected.position, pattern)
        patternInput.classList.toggle("invalid", !done)
        if (!done) {ui.notify("The song has no room for this pattern", "Warning", patternInput)}
    }
    const button = (text: string, tooltip: string, action: () => void): HTMLElement => {
        const element: HTMLElement = <div className="button">{text}</div>
        element.onclick = () => {if (!element.classList.contains("disabled")) {action()}}
        lifecycle.own(ui.tooltip(element, () => tooltip))
        return element
    }
    const insertAt = (position: int): void => {
        if (!song.insertPosition(position)) {return}
        refresh()
        select(position)
    }
    const insertBefore = button("Insert before", "A new empty pattern before this position", () => insertAt(selected.position))
    const insertAfter = button("Insert after", "A new empty pattern after this position", () => insertAt(selected.position + 1))
    const remove = button("Remove", "Takes this position out of the song, its pattern stays", () => song.removePosition(selected.position))
    const clear = button("Clear", "Empties the step", () => {
        if (selected.step === null) {return}
        write(selected.step, EmptyCell)
    })
    const positionLabel: HTMLElement = <span className="where"/>
    const positionFlyout: HTMLElement = <div className="flyout hidden">{positionLabel}{patternInput}{insertBefore}{insertAfter}{remove}</div>
    const stepFlyout: HTMLElement = (
        <div className="flyout hidden">
            {where}<label>note</label>{noteInput}<label>smp</label>{sampleInput}<label>fx</label>{effectInput}{clear}
            <div className="hint">↑ ↓ move through the pattern, Enter applies, Esc closes</div>
        </div>
    )
    const closePosition = (): void => {
        editing.position = false
        patternInput.blur()
        markPosition()
    }
    const channels = ChannelMeters(() => status)
    const state: HTMLElement = <span className="state"/>
    const title: HTMLElement = <span className="title"/>
    const moduleButton: HTMLElement = <div className="button dropdown">Module</div>
    cells = Array.from({length: Rows}, (_, row) => Channels.map(channel => {
        const cell: HTMLElement = <span className="cell"/>
        cell.onclick = () => open({pattern: shownPattern, row, channel})
        return cell
    }))
    lines = cells.map((line, row) => <div className={Html.buildClassList("row", row % 4 === 0 && "beat")}><span className="index">{hex(row, 2)}</span>{line}</div>)
    replaceChildren(rows, ...lines)
    const patternPage: HTMLElement = (
        <div className="page">
            <div className="side">
                <div className="head"><span>pos</span><span>pat</span></div>
                {positions}
            </div>
            <div className="pattern">
                <div className="head row"><span/>{Channels.map(channel => <span>{`ch ${channel + 1}`}</span>)}</div>
                {rows}
            </div>
        </div>
    )
    const samplePage = SampleEditor(context, song)
    const tabs = [{name: "Pattern", page: patternPage}, {name: "Samples", page: samplePage}].map(({name, page}, index) => {
        const tab: HTMLElement = <div className="button">{name}</div>
        tab.onclick = () => show(index)
        return {tab, page}
    })
    const show = (active: int): void => {
        tabs.forEach(({tab, page}, index) => {
            page.classList.toggle("hidden", index !== active)
            tab.classList.toggle("active", index === active)
        })
        closeFlyouts()
    }
    const closeFlyouts = (): void => {
        selected.step = null
        closePosition()
        showStep()
    }
    const refresh = (): void => {
        title.textContent = titleOf(song.header) || "Untitled"
        selected.position = Math.min(selected.position, song.positions.length - 1)
        showPositions()
        showPattern(patternAt(selected.position))
        markPosition()
    }
    const element: HTMLElement = (
        <div className={className}>
            <div className="bar">{title}{state}{tabs.map(({tab}) => tab)}{moduleButton}</div>
            {patternPage}
            {samplePage}
            {channels.element}
            {Mixer(context)}
            {positionFlyout}
            {stepFlyout}
        </div>
    )
    acceptModules(context, song, patternPage)
    const status = watchStatus(context, () => showPlaying())
    lifecycle.ownAll(
        ui.menu(moduleButton, () => moduleEntries(context, song)),
        AnimationFrame.add(channels.show),
        Events.subscribe(element, "pointerdown", event => {
            const target = event.target
            // a step or a position opens another one
            if (target instanceof Element && target.closest(".flyout, .cell, .positions") === null) {closeFlyouts()}
        }),
        song.subscribe(refresh))
    refresh()
    show(0)
    return element
}
