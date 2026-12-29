import {int, Nullable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {onCircle, Point} from "./geometry"

const Bins = 2048
const Rows = 256

// the lowest and the highest value of each part of the sample, read from the studio's drawing of its peaks
export type Waveform = {readonly low: Float32Array, readonly high: Float32Array}

const read = (peaks: PluginEditorContext.Peaks): Waveform => {
    const {numChannels, numFrames} = peaks
    const canvas = document.createElement("canvas")
    Object.assign(canvas, {width: Bins, height: Rows})
    const graphics = canvas.getContext("2d", {willReadFrequently: true})!
    graphics.fillStyle = "white"
    for (let channel = 0; channel < numChannels; channel++) {
        peaks.paint(graphics, channel, {u0: 0, u1: numFrames, x0: 0, x1: Bins, v0: 1.0, v1: -1.0, y0: 0, y1: Rows})
    }
    const {data} = graphics.getImageData(0, 0, Bins, Rows)
    const isDrawn = (bin: int, row: int): boolean => data[(row * Bins + bin) * 4 + 3] > 64
    const [low, high] = [new Float32Array(Bins), new Float32Array(Bins)]
    for (let bin = 0; bin < Bins; bin++) {
        let [top, bottom] = [0, Rows - 1]
        while (top < Rows && !isDrawn(bin, top)) {top++}
        if (top === Rows) {continue}
        while (!isDrawn(bin, bottom)) {bottom--}
        high[bin] = 1.0 - 2.0 * top / Rows
        low[bin] = 1.0 - 2.0 * (bottom + 1) / Rows
    }
    return {low, high}
}

// the waveform of the loaded sample, read once
export const watchWaveform = (peaks: () => Nullable<PluginEditorContext.Peaks>): () => Nullable<Waveform> => {
    let known: Nullable<{readonly peaks: PluginEditorContext.Peaks, readonly waveform: Waveform}> = null
    return () => {
        const next = peaks()
        if (next === null) {return null}
        if (known === null || known.peaks !== next) {known = {peaks: next, waveform: read(next)}}
        return known.waveform
    }
}

// The sample around a circle, `outer` its edge and `ring` its width: all of it, or `length` turns from `from` on
export const strokeWaveform = (graphics: CanvasRenderingContext2D, {low, high}: Waveform, center: Point, outer: number, ring: number,
                               from: number = 0.0, length: number = 1.0): void => {
    const middle = outer - ring * 0.5
    const amplitude = ring * 0.5 - 1.0
    graphics.beginPath()
    for (let bin = 0; bin < Bins; bin++) {
        const turns = (bin + 0.5) / Bins
        if (length < 1.0 && ((turns - from) % 1.0 + 1.0) % 1.0 >= length) {continue}
        const {x, y} = onCircle(turns)
        const thin = amplitude * (high[bin] - low[bin]) < 0.6 ? 0.3 : 0.0
        const [first, last] = [middle + amplitude * low[bin] - thin, middle + amplitude * high[bin] + thin]
        graphics.moveTo(center.x + x * first, center.y + y * first)
        graphics.lineTo(center.x + x * last, center.y + y * last)
    }
    graphics.stroke()
}

// Radar shows a sample without the ending of its file
export const withoutExtension = (name: string): string => name.replace(/\.(wav|aiff?|flac|mp3|ogg|opus|m4a|aac|webm)$/i, "")
