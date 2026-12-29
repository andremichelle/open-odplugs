import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame} from "@opendaw/lib-dom"
import {clamp, int, isDefined, Procedure} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {createLine, Grain, PeakColumns} from "./line"

// the key the DSP broadcasts the grains at (src/lib.rs)
const GrainsKey = 100
const GrainValues = 3
const PeakRows = 128
const Extension = /\.(wav|aiff?|flac|mp3|ogg|opus|m4a|aac|webm)$/i

// how loud each column of the sample is, read from the studio's drawing of its peaks
const loudness = (peaks: PluginEditorContext.Peaks): Float32Array => {
    const {numFrames, numChannels} = peaks
    const context = new OffscreenCanvas(PeakColumns, PeakRows).getContext("2d")!
    context.fillStyle = "white"
    for (let channel = 0; channel < numChannels; channel++) {
        peaks.paint(context as unknown as CanvasRenderingContext2D, channel,
            {u0: 0, u1: numFrames, x0: 0, x1: PeakColumns, v0: 1.0, v1: -1.0, y0: 0, y1: PeakRows})
    }
    const {data} = context.getImageData(0, 0, PeakColumns, PeakRows)
    return Float32Array.from({length: PeakColumns}, (_, column) => {
        for (let row = 0; row < PeakRows / 2; row++) {
            if (data[(row * PeakColumns + column) * 4 + 3] > 64 || data[((PeakRows - 1 - row) * PeakColumns + column) * 4 + 3] > 64) {
                return 1.0 - row / (PeakRows / 2)
            }
        }
        return 0.0
    })
}

// The sample as Xenon's glowing line. It takes samples, a drag sets the position. `live` gives a target's value from 0 to 1,
// `hover` tells whether the pointer is at the position
export const WaveDisplay = (context: PluginEditorContext, live: (target: int) => number, hover: Procedure<boolean>): HTMLElement => {
    const {boxes, fields, lifecycle, parameters, project, ui} = context
    const file = fields.pointer("sample")
    const position = parameters.number("position")
    const canvas: HTMLCanvasElement = <canvas/>
    const [name, hint, load, clear]: ReadonlyArray<HTMLElement> = [
        <div className="tag name"/>, <div className="hint">Drop a sample</div>, <div className="tag load">Load</div>, <div className="tag clear hidden">Clear</div>
    ]
    const element: HTMLElement = <div className="wave">{canvas}{hint}<div className="drop">Drop</div>{name}{clear}{load}</div>
    const line = createLine(canvas)
    let grains: ReadonlyArray<Grain> = []
    let loaded = false
    ui.sampleTarget(file, {drop: element, browse: load, menu: element})
    // a sample's box may not stay in the project without a user
    clear.onclick = () => context.edit(() => {
        const uuid = boxes.targetOf(file)
        file.defer()
        if (isDefined(uuid)) {boxes.releaseSample(uuid)}
    })
    let dragging = false
    let dropping = 0.0
    const place = (event: PointerEvent): void => {
        const {left, width} = canvas.getBoundingClientRect()
        context.edit(() => position.setUnitValue(clamp((event.clientX - left) / width, 0.0, 1.0)), false)
    }
    canvas.onpointerdown = event => {
        if (event.button !== 0 || event.ctrlKey || !loaded) {return}
        dragging = true
        canvas.setPointerCapture(event.pointerId)
        place(event)
    }
    canvas.onpointermove = event => {
        if (dragging) {place(event)}
        hover(loaded)
    }
    canvas.onpointerleave = () => {if (!dragging) {hover(false)}}
    canvas.onpointerup = canvas.onpointercancel = canvas.onlostpointercapture = () => {
        if (!dragging) {return}
        dragging = false
        context.mark()
    }
    lifecycle.ownAll(
        project.subscribeAudioFile(file, state => {
            loaded = state.type === "loaded"
            const audio = project.audioFile(file)
            const seconds = audio.flatMap(({info}) => info).match({none: () => "", some: ({numFrames, sampleRate}) => ` · ${(numFrames / sampleRate).toFixed(2)} s`})
            name.textContent = state.type === "none" ? ""
                : state.type === "progress" ? "Loading"
                    : state.type === "error" ? state.reason : `${state.name.replace(Extension, "")}${seconds}`
            hint.classList.toggle("hidden", state.type !== "none")
            clear.classList.toggle("hidden", state.type === "none")
            if (loaded) {audio.flatMap(({peaks}) => peaks).ifSome(peaks => line?.setPeaks(loudness(peaks)))}
        }),
        project.floats(GrainsKey, values => {
            grains = Array.from({length: values[0]}, (_, index) => {
                const [place, width, level] = values.subarray(1 + index * GrainValues, 1 + (index + 1) * GrainValues)
                return {place, width, level}
            })
        }),
        AnimationFrame.add(() => {
            const ratio = window.devicePixelRatio
            const [width, height] = [canvas.clientWidth, canvas.clientHeight].map(size => Math.round(size * ratio))
            if (width === 0) {return}
            if (canvas.width !== width || canvas.height !== height) {Object.assign(canvas, {width, height})}
            dropping += ((element.classList.contains("accept") ? 1.0 : 0.0) - dropping) * 0.25
            line?.render(performance.now() / 1000.0 % 3600.0, ratio, {position: live(0), spray: live(1), loaded, dropping, grains})
        }))
    return element
}
