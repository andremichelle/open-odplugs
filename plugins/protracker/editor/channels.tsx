import {createElement} from "@opendaw/lib-jsx"
import {Provider} from "@opendaw/lib-std"
import {noteName} from "./module"
import {Status} from "./status"

// The channels of ProTracker's page: what each plays and its level, which falls back slowly
export const ChannelMeters = (status: Provider<Status>): {readonly element: HTMLElement, show(): void} => {
    const shown = new Float32Array(4)
    const notes: ReadonlyArray<HTMLElement> = Array.from(shown, () => <span className="note"/>)
    const bars: ReadonlyArray<HTMLElement> = Array.from(shown, () => <i/>)
    const element: HTMLElement = (
        <div className="channels">
            {notes.map((note, index) => <div className="channel"><span>{`ch ${index + 1}`}</span>{note}<div className="meter">{bars[index]}</div></div>)}
        </div>
    )
    return {
        element,
        show: () => {
            const {levels, periods} = status()
            shown.forEach((level, index) => {
                shown[index] = Math.max(Math.sqrt(levels[index]), level * 0.85)
                bars[index].style.width = `${Math.min(1.0, shown[index]) * 100.0}%`
                const name = noteName(periods[index])
                if (notes[index].textContent !== name) {notes[index].textContent = name}
            })
        }
    }
}
