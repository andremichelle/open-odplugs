import {int, Lifecycle} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"

// the keys the DSP broadcasts at (src/lib.rs)
const StatusKey = 100
const LevelsKey = 101

export interface Status {
    playing: boolean
    position: int
    row: int
    readonly levels: Float32Array
    // of each channel, 0 while it is silent
    readonly periods: Int32Array
}

// What plays now, `update` runs when it changes
export const watchStatus = ({project, lifecycle}: PluginEditorContext, update: () => void): Status => {
    const status: Status = {playing: false, position: 0, row: 0, levels: new Float32Array(4), periods: new Int32Array(4)}
    const own: Lifecycle = lifecycle
    own.ownAll(
        project.integers(StatusKey, values => {
            const [playing, position, row] = values
            // playing, position, row and speed, then period, volume and whether it sounds for each channel
            const periods = Array.from({length: 4}, (_, channel) => values[6 + channel * 3] === 0 ? 0 : values[4 + channel * 3])
            if (status.playing === (playing !== 0) && status.position === position && status.row === row
                && periods.every((period, channel) => period === status.periods[channel])) {return}
            status.periods.set(periods)
            Object.assign(status, {playing: playing !== 0, position, row})
            update()
        }),
        project.floats(LevelsKey, values => {
            if (values.every((value, index) => value === status.levels[index])) {return}
            status.levels.set(values)
            update()
        }))
    return status
}
