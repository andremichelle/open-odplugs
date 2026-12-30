import {createElement} from "@opendaw/lib-jsx"
import {Events} from "@opendaw/lib-dom"
import {int, Terminable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {place} from "./skin"

const [First, Count] = [36, 61]
const [Left, Top, Height] = [82, 249, 102]
const [Natural, Accidental, AccidentalHeight] = [18.58, 11, 0.62]
// how far the black keys lie beside the middle between two white ones
const Aside: Readonly<Record<int, number>> = {1: -Accidental / 16, 3: 3 * Accidental / 16, 6: -Accidental / 16, 8: 0, 10: 3 * Accidental / 16}
const Velocity = 100 / 127

// The keys of the picture: they play, a drag plays all it crosses, and those that sound are shaded
export const Keyboard = ({lifecycle, project}: PluginEditorContext): HTMLElement => {
    const keys = new Map<int, HTMLElement>()
    const pointers = new Map<int, {readonly note: int, readonly sound: Terminable}>()
    const [whites, blacks]: [Array<HTMLElement>, Array<HTMLElement>] = [[], []]
    for (let note = First; note < First + Count; note++) {
        const black = note % 12 in Aside
        const element = black
            ? place(<i className="key"/>, whites.length * Natural - Accidental / 2 + Aside[note % 12], 0, Accidental, Height * AccidentalHeight)
            : place(<i className="key"/>, whites.length * Natural + 1, 0, Natural - 1, Height)
        element.dataset.note = String(note)
        keys.set(note, element)
        ;(black ? blacks : whites).push(element)
    }
    const element: HTMLElement = place(<div className="keyboard">{whites}{blacks}</div>, Left, Top, whites.length * Natural + 1, Height)
    const update = (): void => {
        const played = new Set([...pointers.values()].map(({note}) => note))
        keys.forEach((key, note) => key.classList.toggle("down", played.has(note) || project.isNoteOn(note)))
    }
    const stop = (pointer: int): void => {
        const playing = pointers.get(pointer)
        if (playing === undefined) {return}
        pointers.delete(pointer)
        playing.sound.terminate()
    }
    const play = ({pointerId, clientX, clientY}: PointerEvent): void => {
        const target = element.ownerDocument.elementFromPoint(clientX, clientY)
        const note = target instanceof HTMLElement && element.contains(target) ? Number(target.dataset.note ?? "-1") : -1
        if (pointers.get(pointerId)?.note === note) {return}
        stop(pointerId)
        if (note >= 0) {pointers.set(pointerId, {note, sound: project.audition(note, Velocity)})}
        update()
    }
    const release = ({pointerId}: PointerEvent): void => {
        held.delete(pointerId)
        stop(pointerId)
        update()
    }
    const held = new Set<int>()
    lifecycle.ownAll(
        Events.subscribe(element, "pointerdown", event => {
            if (event.button !== 0) {return}
            event.preventDefault()
            element.setPointerCapture(event.pointerId)
            held.add(event.pointerId)
            play(event)
        }),
        Events.subscribe(element, "pointermove", event => {if (held.has(event.pointerId)) {play(event)}}),
        Events.subscribe(element, "pointerup", release),
        Events.subscribe(element, "pointercancel", release),
        Events.subscribe(element, "lostpointercapture", release),
        project.subscribeToNotes(update),
        {terminate: () => [...pointers.keys()].forEach(stop)}
    )
    update()
    return element
}
