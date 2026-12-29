import {clamp, DefaultObservableValue, Exec, int, isDefined, Nullable, Procedure} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {circle, drawQuarters, drawRay, drawSweep, strokeArc, strokePath} from "./circle"
import {Colors, faded, fontOf} from "./controls"
import {
    add, Center, distanceTo, inside, length, mapped, MaxSegments, mul, onCircle, Pattern, peakOf, Point, pointsOf, rotation, Segment, Shape,
    sub, turnsOf, withPeak
} from "./geometry"
import type {Playback} from "./patterns"
import {strokeWaveform, Waveform} from "./sample"

export type Tool = "select" | Shape

const Keys: Readonly<Record<string, Tool>> = {v: "select", l: "line", a: "arc", c: "curve"}
const [Ring, HandleReach, OriginReach, SegmentReach, EndReach] = [30.0, 7.0, 9.0, 6.0, 8.0]

// what is under the pointer: the origin, an end or the peak of a segment
type Handle = {readonly type: "origin"} | {readonly type: "a" | "b" | "peak", readonly index: int}
type Drag =
    | {readonly type: "handle", readonly handle: Handle, readonly before: Pattern}
    | {readonly type: "move", readonly start: Point, readonly anchor: Point, readonly index: int, readonly before: Pattern}
    | {readonly type: "band", readonly from: Point, readonly to: Point, readonly initial: ReadonlyArray<int>}
    | {readonly type: "create", readonly before: Pattern, readonly segment: Segment}

type Construct = {
    readonly context: PluginEditorContext
    readonly root: HTMLElement
    readonly tool: DefaultObservableValue<Tool>
    readonly snapping: DefaultObservableValue<boolean>
    readonly angles: DefaultObservableValue<int>
    readonly rings: DefaultObservableValue<int>
    readonly playback: () => Playback
    readonly waveform: () => Nullable<Waveform>
    /** what stands in the circle, "" for nothing */
    readonly message: () => string
    readonly shown: () => int
    readonly pattern: () => Pattern
    /** a change that still goes on */
    readonly change: Procedure<Pattern>
    /** a change is complete, `before` it the pattern was another */
    readonly commit: (pattern: Pattern, before: Pattern) => void
    readonly selected: Exec
}

export type View = {
    readonly element: HTMLElement
    readonly update: Exec
    selection(): ReadonlyArray<int>
    select(segments: ReadonlyArray<int>): void
    remove(): void
    duplicate(): void
    rotate(): void
    flip(isHorizontal: boolean): void
    centre(): void
}

// The circle: the sample around it, the grid, the sweep and the ray, the segments and the origin, all to edit
export const View = ({context, root, tool, snapping, angles, rings, playback, waveform, message, shown, pattern, change, commit, selected}: Construct): View => {
    let selection: ReadonlyArray<int> = []
    let hovered: Nullable<Handle | int> = null
    let drag: Nullable<Drag> = null
    let cursor: Nullable<{readonly at: Point, readonly isMagnet: boolean}> = null
    let [center, outer, radius] = [Center, 100.0, 60.0]
    let images: Nullable<{readonly ratio: number, readonly waveform: Waveform, readonly quiet: HTMLCanvasElement, readonly loud: HTMLCanvasElement}> = null
    const toView = (p: Point): Point => add(center, mul(p, radius))
    const toModel = (p: Point): Point => mul(sub(p, center), 1.0 / radius)
    const isSelected = (segment: int): boolean => selection.includes(segment)

    const drawRing = (graphics: CanvasRenderingContext2D, ratio: number, width: number, height: number): void => {
        graphics.lineWidth = 2.0
        graphics.strokeStyle = Colors.track
        circle(graphics, center, radius + 4.0)
        graphics.stroke()
        const drawn = waveform()
        if (drawn === null) {return}
        if (images === null || images.ratio !== ratio || images.waveform !== drawn) {
            const render = (color: string): HTMLCanvasElement => {
                const canvas = document.createElement("canvas")
                Object.assign(canvas, {width: width * ratio, height: height * ratio})
                const graphics = canvas.getContext("2d")!
                graphics.scale(ratio, ratio)
                graphics.strokeStyle = color
                strokeWaveform(graphics, drawn, center, outer, Ring)
                return canvas
            }
            images = {ratio, waveform: drawn, quiet: render(faded(Colors.label, 0.45)), loud: render(Colors.violet)}
        }
        const {quiet, loud} = images
        graphics.drawImage(quiet, 0.0, 0.0, width, height)
        const {playing, pattern, mix, heads, grain} = playback()
        if (!playing || pattern !== shown()) {return}
        // the grain of each head, as bright as the head is loud
        const stretch = clamp(grain, 0.002, 0.5)
        const levels = [Math.cos(mix * Math.PI * 0.5), Math.sin(mix * Math.PI * 0.5)]
        heads.forEach((head, index) => {
            if (levels[index] < 0.02) {return}
            const from = (head - 0.25) * 2.0 * Math.PI
            graphics.save()
            graphics.beginPath()
            graphics.moveTo(center.x, center.y)
            graphics.arc(center.x, center.y, outer, from, from + stretch * 2.0 * Math.PI)
            graphics.closePath()
            graphics.clip()
            graphics.globalAlpha = levels[index]
            graphics.drawImage(loud, 0.0, 0.0, width, height)
            graphics.restore()
            graphics.lineWidth = 3.0
            graphics.strokeStyle = faded(Colors.violet, levels[index])
            strokeArc(graphics, center, radius + 4.0, head, stretch)
        })
    }
    const drawGrid = (graphics: CanvasRenderingContext2D): void => {
        if (snapping.getValue()) {
            graphics.fillStyle = Colors.track
            for (let ring = 1; ring <= rings.getValue(); ring++) {
                for (let spoke = 0; spoke < angles.getValue(); spoke++) {
                    circle(graphics, toView(onCircle(spoke / angles.getValue(), ring / rings.getValue())), 1.0)
                    graphics.fill()
                }
            }
        }
        graphics.lineCap = "butt"
        graphics.lineWidth = 1.0
        graphics.strokeStyle = Colors.caption
        drawQuarters(graphics, center, radius, 7.0)
        graphics.lineCap = "round"
    }
    const drawHandles = (graphics: CanvasRenderingContext2D, {segments}: Pattern): void => {
        segments.forEach((segment, index) => {
            const isChosen = isSelected(index)
            graphics.lineWidth = 1.5
            graphics.fillStyle = Colors.background
            graphics.strokeStyle = isChosen ? Colors.orange : Colors.label
            for (const end of [segment.a, segment.b]) {
                circle(graphics, toView(end), isChosen ? 4.0 : 3.0)
                graphics.fill()
                graphics.stroke()
            }
            if (!isChosen || segment.shape === "line") {return}
            const peak = toView(peakOf(segment))
            const size = 3.5 * Math.SQRT2
            graphics.beginPath()
            graphics.moveTo(peak.x, peak.y - size)
            graphics.lineTo(peak.x + size, peak.y)
            graphics.lineTo(peak.x, peak.y + size)
            graphics.lineTo(peak.x - size, peak.y)
            graphics.fillStyle = Colors.orange
            graphics.fill()
            if (segment.shape !== "curve") {return}
            graphics.save()
            graphics.lineCap = "butt"
            graphics.lineWidth = 1.0
            graphics.setLineDash([3.0, 3.0])
            graphics.strokeStyle = faded(Colors.orange, 0.35)
            strokePath(graphics, [toView(mul(add(segment.a, segment.b), 0.5)), peak])
            graphics.restore()
        })
        if (cursor !== null && tool.getValue() !== "select") {
            const {at, isMagnet} = cursor
            graphics.fillStyle = graphics.strokeStyle = isMagnet ? Colors.orange : Colors.text
            circle(graphics, toView(at), 2.5)
            graphics.fill()
            if (isMagnet) {
                graphics.lineWidth = 1.0
                circle(graphics, toView(at), 6.0)
                graphics.stroke()
            }
        }
        if (drag?.type === "band") {
            const {from, to} = drag
            const [x, y, width, height] = [Math.min(from.x, to.x), Math.min(from.y, to.y), Math.abs(to.x - from.x), Math.abs(to.y - from.y)]
            if (width === 0.0 || height === 0.0) {return}
            graphics.fillStyle = faded(Colors.orange, 0.08)
            graphics.fillRect(x, y, width, height)
            graphics.lineWidth = 1.0
            graphics.strokeStyle = faded(Colors.orange, 0.6)
            graphics.strokeRect(x + 0.5, y + 0.5, width - 1.0, height - 1.0)
        }
    }
    const display = DefaultFactory.of(context).canvas(({context: graphics, devicePixelRatio: ratio, width: pixels, height: lines}) => {
        const [width, height] = [pixels / ratio, lines / ratio]
        center = {x: width * 0.5, y: height * 0.5}
        outer = Math.min(width, height) * 0.5 - 2.0
        radius = outer - Ring - 10.0
        graphics.save()
        graphics.scale(ratio, ratio)
        graphics.lineCap = graphics.lineJoin = "round"
        const pattern_ = pattern()
        const {phase, playing, pattern: played} = playback()
        drawRing(graphics, ratio, width, height)
        circle(graphics, center, radius)
        graphics.fillStyle = Colors.background
        graphics.fill()
        graphics.lineWidth = 1.0
        graphics.strokeStyle = Colors.track
        circle(graphics, center, radius - 0.5)
        graphics.stroke()
        drawGrid(graphics)
        // the sweep, the ray and the segments end at the circle
        graphics.save()
        circle(graphics, center, radius)
        graphics.clip()
        drawSweep(graphics, pattern_, phase, toView, strength => `rgba(255, 255, 255, ${0.05 * strength})`)
        graphics.lineWidth = 1.2
        const exit = drawRay(graphics, pattern_, phase, toView, (strength, escaped) => faded(escaped ? Colors.text : Colors.pink, strength))
        if (exit !== null) {
            graphics.fillStyle = Colors.violet
            circle(graphics, exit, 3.0)
            graphics.fill()
        }
        graphics.lineWidth = 2.0
        pattern_.segments.forEach((segment, index) => {
            const isHovered = hovered === index || typeof hovered === "object" && hovered !== null && hovered.type !== "origin" && hovered.index === index
            graphics.strokeStyle = isSelected(index) ? Colors.orange : isHovered ? Colors.text : Colors.label
            strokePath(graphics, pointsOf(segment).map(toView))
        })
        graphics.restore()
        circle(graphics, toView(pattern_.origin), 5.0)
        graphics.fillStyle = Colors.background
        graphics.fill()
        graphics.lineWidth = 1.5
        graphics.strokeStyle = typeof hovered === "object" && hovered?.type === "origin" ? Colors.text : Colors.label
        graphics.stroke()
        drawHandles(graphics, pattern_)
        const isDropping = root.classList.contains("accept")
        if (isDropping) {
            graphics.lineWidth = 2.0
            graphics.strokeStyle = faded(Colors.violet, 0.8)
            circle(graphics, center, outer - 1.0)
            graphics.stroke()
        }
        const words = isDropping ? "Drop to load" : message() !== "" ? message() : playing && played !== shown() ? `Pattern ${played + 1} plays` : ""
        if (words !== "") {
            graphics.font = fontOf(13.0, true)
            graphics.textAlign = "center"
            graphics.fillStyle = Colors.label
            graphics.fillText(words, center.x, center.y + radius * 0.5 + 4.0)
        }
        graphics.restore()
    })
    const canvas = display.element

    const select = (segments: ReadonlyArray<int>): void => {
        selection = segments
        display.update()
        selected()
    }
    // the segments an action changes: the selected ones, all without a selection
    const targets = (): ReadonlyArray<int> => selection.length > 0 ? selection : pattern().segments.map((_, index) => index)
    const transform = (map: (p: Point) => Point, mirrors: boolean): void => {
        const before = pattern()
        const {origin, segments} = before
        const changed = targets()
        commit({
            origin: selection.length > 0 ? origin : inside(map(origin), 0.98),
            segments: segments.map((segment, index) => changed.includes(index) ? mapped(segment, map, mirrors) : segment)
        }, before)
    }
    const step = () => rotation(1.0 / angles.getValue())
    // turned on by one angle: repeated, the copies go round the circle
    const duplicate = (): void => {
        const before = pattern()
        const {origin, segments} = before
        const copies = targets().slice(0, MaxSegments - segments.length).map(index => mapped(segments[index], step(), false))
        commit({origin, segments: [...segments, ...copies]}, before)
        select(copies.map((_, index) => segments.length + index))
    }
    const remove = (): void => {
        if (selection.length === 0) {return}
        const before = pattern()
        const {origin, segments} = before
        const removed = selection
        selection = []
        commit({origin, segments: segments.filter((_, index) => !removed.includes(index))}, before)
        select([])
    }
    // the selection moved, as far as its ends stay inside the circle
    const moved = ({origin, segments}: Pattern, offset: Point): Pattern => {
        const fits = (scale: number): boolean => selection.every(index => [segments[index].a, segments[index].b]
            .every(end => length(add(end, mul(offset, scale))) <= 1.0))
        let [low, high] = [fits(1.0) ? 1.0 : 0.0, 1.0]
        for (let round = 0; round < 12 && low < 1.0; round++) {
            const middle = (low + high) * 0.5
            if (fits(middle)) {low = middle} else {high = middle}
        }
        const way = mul(offset, low)
        return {
            origin, segments: segments.map((segment, index) => isSelected(index)
                ? {...segment, a: add(segment.a, way), b: add(segment.b, way), c: add(segment.c, way)} : segment)
        }
    }
    const pointOf = ({clientX, clientY}: MouseEvent): Point => {
        const {left, top} = canvas.getBoundingClientRect()
        return {x: clientX - left, y: clientY - top}
    }
    // to the end of a segment nearby, else to the grid, Alt snaps to nothing
    const snap = (p: Point, isFree: boolean, exclude: int = -1): {readonly at: Point, readonly isMagnet: boolean} => {
        if (isFree) {return {at: p, isMagnet: false}}
        const end = pattern().segments.filter((_, index) => index !== exclude).flatMap(({a, b}) => [a, b])
            .find(end => length(sub(end, p)) < EndReach / radius)
        if (isDefined(end)) {return {at: end, isMagnet: true}}
        if (!snapping.getValue()) {return {at: p, isMagnet: false}}
        const [ring, angle] = [rings.getValue(), angles.getValue()]
        return {at: onCircle(Math.round(turnsOf(p) * angle) / angle, Math.min(1.0, Math.round(length(p) * ring) / ring)), isMagnet: false}
    }
    const handleAt = (point: Point): Nullable<Handle> => {
        const {origin, segments} = pattern()
        const distance = (p: Point): number => length(sub(toView(p), point))
        const handles = segments.flatMap((segment, index): ReadonlyArray<{readonly handle: Handle, readonly distance: number}> => [
            {handle: {type: "a", index}, distance: distance(segment.a)},
            {handle: {type: "b", index}, distance: distance(segment.b)},
            ...(isSelected(index) && segment.shape !== "line" ? [{handle: {type: "peak", index} as const, distance: distance(peakOf(segment))}] : [])
        ]).filter(({distance}) => distance < HandleReach).sort((left, right) => left.distance - right.distance)
        return handles.at(0)?.handle ?? (distance(origin) < OriginReach ? {type: "origin"} : null)
    }
    const segmentAt = (point: Point): Nullable<int> => {
        const p = toModel(point)
        const nearest = pattern().segments.map((segment, index) => ({index, distance: distanceTo(segment, p)}))
            .sort((left, right) => left.distance - right.distance).at(0)
        return isDefined(nearest) && nearest.distance < SegmentReach / radius ? nearest.index : null
    }

    canvas.onpointerdown = event => {
        const point = pointOf(event)
        const segment = segmentAt(point)
        if (event.button === 2 || event.button === 0 && event.ctrlKey) {
            // a right click removes a segment
            if (segment !== null) {
                selection = [segment]
                remove()
            }
            return
        }
        if (event.button !== 0) {return}
        canvas.setPointerCapture(event.pointerId)
        const shape = tool.getValue()
        const before = pattern()
        if (shape !== "select") {
            if (before.segments.length >= MaxSegments) {return}
            const a = inside(snap(toModel(point), event.altKey).at)
            drag = {type: "create", before, segment: {shape, a, b: a, c: a, bend: shape === "arc" ? 0.6 : 0.0}}
            return select([])
        }
        const handle = handleAt(point)
        if (handle !== null) {
            drag = {type: "handle", handle, before}
            if (handle.type !== "origin" && !isSelected(handle.index)) {select([handle.index])}
        } else if (segment !== null && event.shiftKey) {
            select(isSelected(segment) ? selection.filter(index => index !== segment) : [...selection, segment])
        } else if (segment !== null) {
            if (!isSelected(segment)) {select([segment])}
            // the end nearest to the pointer snaps, the rest follows
            const {a, b} = before.segments[segment]
            const start = toModel(point)
            drag = {type: "move", start, anchor: length(sub(a, start)) < length(sub(b, start)) ? a : b, index: segment, before}
        } else {
            drag = {type: "band", from: point, to: point, initial: event.shiftKey ? selection : []}
        }
    }
    const follow = (event: PointerEvent, drag_: Drag): void => {
        const point = pointOf(event)
        const p = toModel(point)
        const free = event.altKey
        const {origin, segments} = pattern()
        switch (drag_.type) {
            case "band": {
                const {from, initial} = drag_
                const [left, right, top, bottom] = [Math.min(from.x, point.x), Math.max(from.x, point.x), Math.min(from.y, point.y), Math.max(from.y, point.y)]
                const caught = segments.flatMap((segment, index) => !initial.includes(index) && pointsOf(segment, 24).map(toView)
                    .some(({x, y}) => x >= left && x < right && y >= top && y < bottom) ? [index] : [])
                drag = {...drag_, to: point}
                return select([...initial, ...caught])
            }
            case "move": {
                const {start, anchor, before, index} = drag_
                return change(moved(before, sub(snap(add(anchor, sub(p, start)), free, index).at, anchor)))
            }
            case "create": {
                const {before, segment} = drag_
                const {at, isMagnet} = snap(p, free, before.segments.length)
                const b = inside(at)
                cursor = {at: b, isMagnet}
                const chord = sub(b, segment.a)
                const next = {...segment, b}
                // a curve starts as a gentle bow to the right of the way it is drawn
                const drawn = segment.shape !== "curve" ? next
                    : withPeak(next, add(mul(add(segment.a, b), 0.5), mul({x: chord.y, y: -chord.x}, 0.25)))
                // a click without a drag draws nothing
                const isVisible = length(chord) * radius >= 4.0
                selection = isVisible ? [before.segments.length] : []
                change(isVisible ? {origin, segments: [...before.segments, drawn]} : before)
                return selected()
            }
            case "handle": {
                const {handle} = drag_
                if (handle.type === "origin") {return change({origin: inside(snap(p, free).at, 0.98), segments})}
                return change({
                    origin, segments: segments.map((segment, index) => index !== handle.index ? segment
                        : handle.type === "peak" ? withPeak(segment, segment.shape === "curve" ? inside(p, 1.5) : p)
                            : {...segment, [handle.type]: inside(snap(p, free, index).at)})
                })
            }
        }
    }
    const setCursor = (): void => {
        canvas.style.cursor = tool.getValue() !== "select" ? "crosshair" : hovered === null ? "default" : typeof hovered === "object" ? "grab" : "pointer"
    }
    canvas.onpointermove = event => {
        if (drag !== null) {
            follow(event, drag)
        } else if (tool.getValue() === "select") {
            const point = pointOf(event)
            hovered = handleAt(point) ?? segmentAt(point)
            setCursor()
        } else {
            cursor = snap(toModel(pointOf(event)), event.altKey)
        }
        display.update()
    }
    canvas.onlostpointercapture = () => {
        if (drag === null) {return}
        const ended = drag
        drag = null
        if (ended.type !== "band") {commit(pattern(), ended.before)}
        display.update()
        selected()
    }
    canvas.onpointerleave = () => {
        hovered = cursor = null
        display.update()
    }
    canvas.oncontextmenu = event => {
        event.preventDefault()
        event.stopPropagation()
    }
    root.addEventListener("keydown", event => {
        const nudge = (event.shiftKey ? 10.0 : 1.0) / radius
        const ways: Readonly<Record<string, Point>> = {
            ArrowLeft: {x: -nudge, y: 0.0}, ArrowRight: {x: nudge, y: 0.0}, ArrowUp: {x: 0.0, y: -nudge}, ArrowDown: {x: 0.0, y: nudge}
        }
        const way = ways[event.key]
        const chosen = Keys[event.key]
        if (event.ctrlKey || event.metaKey || drag !== null) {return}
        if (event.key === "Delete" || event.key === "Backspace") {
            remove()
        } else if (event.key === "Escape") {
            select([])
            tool.setValue("select")
        } else if (isDefined(way)) {
            if (selection.length > 0) {commit(moved(pattern(), way), pattern())}
        } else if (isDefined(chosen) && !event.shiftKey && !event.altKey) {
            tool.setValue(chosen)
        } else {
            return
        }
        event.preventDefault()
        event.stopPropagation()
    })
    context.lifecycle.ownAll(
        tool.subscribe(() => {
            hovered = cursor = null
            setCursor()
            display.update()
        }),
        snapping.subscribe(display.update), angles.subscribe(display.update), rings.subscribe(display.update))
    return {
        element: canvas, update: display.update, select, remove, duplicate, selection: () => selection,
        rotate: () => transform(step(), false),
        flip: isHorizontal => transform(({x, y}) => isHorizontal ? {x: -x, y} : {x, y: -y}, true),
        centre: () => commit({...pattern(), origin: Center}, pattern())
    }
}
