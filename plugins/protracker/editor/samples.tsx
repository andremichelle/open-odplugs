import {createElement, replaceChildren} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {int, isDefined, Nullable} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"
import {hex, MaxSampleBytes, Sample, Slots} from "./module"
import {Song} from "./song"

// the rate C-2 plays a sample at (PAL colour clock / period 428)
const C2Rate = 8287
// where a loaded sound plays at its own pitch: higher notes keep more of its treble and take more bytes
const Pitches = [{name: "C-1", rate: C2Rate / 2.0}, {name: "C-2", rate: C2Rate}, {name: "C-3", rate: C2Rate * 2.0}] as const
const SoundTypes = [{description: "Sound", accept: {"audio/*": [".wav", ".aif", ".aiff", ".flac", ".mp3", ".ogg", ".m4a"]}}] as const
const EmptySample: Sample = {name: "", length: 0, finetune: 0, volume: 0, loopStart: 0, loopLength: 2}
const even = (value: number): int => Math.max(0, Math.round(value / 2.0) * 2)

// The 31 samples: name, volume, finetune and loop, the loop also by its ends in the wave. Load takes any sound the
// browser reads.
export const SampleEditor = (context: PluginEditorContext, song: Song): HTMLElement => {
    const {lifecycle, theme, ui, services} = context
    let slot: int = 0
    let loop: {start: int, end: int} = {start: 0, end: 0}
    let dragging: Nullable<"start" | "end"> = null
    let pitch: int = 1
    let audio: Nullable<AudioContext> = null
    let voice: Nullable<{readonly source: AudioBufferSourceNode, readonly rate: number}> = null
    const input = (name: string): HTMLInputElement => {
        const element: HTMLInputElement = <input className={name} maxLength={name === "name" ? 22 : 6} spellcheck={false} autocomplete="off"/>
        element.onkeydown = event => {
            event.stopPropagation()
            if (event.key === "Enter") {element.blur()}
        }
        return element
    }
    const [name, volume, finetune, loopStart, loopLength] = [input("name"), input("value"), input("value"), input("value"), input("value")]
    const list: HTMLElement = <div className="slots"/>
    const info: HTMLElement = <span className="info"/>
    const hasLoop = (): boolean => loop.end - loop.start > 2
    const button = (text: string, tooltip: string): HTMLElement => {
        const element: HTMLElement = <div className="button">{text}</div>
        lifecycle.own(ui.tooltip(element, () => tooltip))
        return element
    }
    const wave = DefaultFactory.of(context).canvas(({context: graphics, devicePixelRatio, width, height}) => {
        const {length} = song.sample(slot)
        const data = song.data(slot)
        if (length === 0) {return}
        const x = (bytes: number): number => bytes / length * width
        if (hasLoop()) {
            graphics.fillStyle = theme.grid(0.1)
            graphics.fillRect(x(loop.start), 0, x(loop.end) - x(loop.start), height)
        }
        graphics.fillStyle = theme.display(0.75)
        const middle = height / 2.0
        const at = (index: int): int => (data[index] ?? 0) << 24 >> 24
        for (let column = 0; column < width; column++) {
            const from = Math.floor(column / width * length)
            const to = Math.max(from + 1, Math.floor((column + 1) / width * length))
            let [low, high] = [0, 0]
            for (let index = from; index < to; index++) {
                low = Math.min(low, at(index))
                high = Math.max(high, at(index))
            }
            graphics.fillRect(column, middle - high / 128.0 * middle, 1, Math.max(1, (high - low) / 128.0 * middle))
        }
        if (hasLoop()) {
            graphics.fillStyle = theme.color("cream")
            graphics.fillRect(Math.min(width - devicePixelRatio, x(loop.start)), 0, devicePixelRatio, height)
            graphics.fillRect(Math.max(0, x(loop.end) - devicePixelRatio), 0, devicePixelRatio, height)
        }
    })
    const preview = button("Preview", "Plays the sample at C-2")
    const stop = (): void => {
        voice?.source.stop()
        voice = null
        preview.textContent = "Preview"
        preview.classList.remove("active")
    }
    const loopVoice = (): void => {
        if (voice === null) {return}
        voice.source.loop = hasLoop()
        voice.source.loopStart = loop.start / voice.rate
        voice.source.loopEnd = loop.end / voice.rate
    }
    preview.onclick = () => {
        if (voice !== null) {return stop()}
        const data = song.data(slot)
        if (data.length === 0) {return}
        const sample = song.sample(slot)
        audio ??= new AudioContext()
        audio.resume().then()
        const rate = C2Rate * 2.0 ** (sample.finetune / 96.0)
        const buffer = audio.createBuffer(1, data.length, rate)
        const channel = buffer.getChannelData(0)
        data.forEach((value, index) => channel[index] = (value << 24 >> 24) / 128.0 * sample.volume / 64.0)
        const source = audio.createBufferSource()
        source.buffer = buffer
        source.connect(audio.destination)
        source.onended = () => {if (voice?.source === source) {stop()}}
        voice = {source, rate}
        loopVoice()
        source.start()
        preview.textContent = "Stop"
        preview.classList.add("active")
    }
    const choose = (index: int): void => {
        if (index === slot) {return}
        stop()
        slot = index
        refresh()
    }
    const showLoop = (): void => {
        loopStart.value = String(loop.start)
        loopLength.value = String(hasLoop() ? loop.end - loop.start : 0)
        wave.update()
    }
    const refresh = (): void => {
        replaceChildren(list, ...Array.from({length: Slots}, (_, index) => {
            const {name, length} = song.sample(index)
            const item: HTMLElement = (
                <div className={Html.buildClassList("item", index === slot && "selected", length === 0 && "empty")}>
                    <span>{hex(index + 1, 2)}</span><span className="name">{name}</span><span>{length === 0 ? "" : String(length)}</span>
                </div>
            )
            item.onclick = () => choose(index)
            return item
        }))
        const sample = song.sample(slot)
        name.value = sample.name
        volume.value = String(sample.volume)
        finetune.value = String(sample.finetune)
        for (const element of [name, volume, finetune, loopStart, loopLength]) {
            element.classList.remove("invalid")
            element.disabled = sample.length === 0 && element !== name
        }
        info.textContent = sample.length === 0 ? "This slot is empty" : `${(sample.length / C2Rate).toFixed(2)} s at C-2`
        if (dragging !== null) {return}
        loop = sample.loopLength > 2 ? {start: sample.loopStart, end: Math.min(sample.length, sample.loopStart + sample.loopLength)} : {start: 0, end: 0}
        showLoop()
        loopVoice()
    }
    const store = (): void => {
        const sample = song.sample(slot)
        const read = (element: HTMLInputElement, min: int, max: int): Nullable<int> => {
            const value = element.value.trim() === "" ? Number.NaN : Number(element.value)
            const valid = Number.isInteger(value) && value >= min && value <= max
            element.classList.toggle("invalid", !valid)
            return valid ? value : null
        }
        const [vol, fine] = [read(volume, 0, 64), read(finetune, -8, 7)]
        if (vol === null || fine === null) {return}
        song.setSample(slot, {
            name: name.value, length: sample.length, volume: vol, finetune: fine,
            loopStart: hasLoop() ? loop.start : 0, loopLength: hasLoop() ? loop.end - loop.start : 2
        })
    }
    for (const element of [name, volume, finetune]) {element.onchange = store}
    loopStart.onchange = loopLength.onchange = () => {
        const [start, length] = [even(Number(loopStart.value)), even(Number(loopLength.value))]
        const valid = Number.isFinite(start + length) && start + length <= song.sample(slot).length
        loopStart.classList.toggle("invalid", !valid)
        loopLength.classList.toggle("invalid", !valid)
        if (!valid) {return}
        loop = length > 2 ? {start, end: start + length} : {start: 0, end: 0}
        store()
    }
    const load = async (file: File): Promise<void> => {
        const target = slot
        const decoded = await new OfflineAudioContext(1, 1, Pitches[pitch].rate).decodeAudioData(await file.arrayBuffer()).catch(() => null)
        if (decoded === null) {return ui.notify(`${file.name} is no sound the browser can read`, "Warning")}
        const frames = Math.min(decoded.length, MaxSampleBytes) & ~1
        const channels = Array.from({length: decoded.numberOfChannels}, (_, index) => decoded.getChannelData(index))
        const mono = Float32Array.from({length: frames}, (_, index) => channels.reduce((sum, channel) => sum + channel[index], 0.0) / channels.length)
        const peak = mono.reduce((highest, value) => Math.max(highest, Math.abs(value)), 0.0)
        const data = Uint8Array.from(mono, value => peak > 0.0 ? Math.round(value / peak * 127.0) & 0xFF : 0)
        const title = file.name.replace(/\.[^.]*$/, "").slice(0, 22)
        song.setSampleData(target, {...EmptySample, name: title, volume: 64}, data)
        if (decoded.length > frames + 1) {ui.notify(`A sample ends after ${MaxSampleBytes} bytes, ${file.name} was cut`, "Warning")}
    }
    const loadButton = button("Load...", "Puts a sound file into this slot")
    loadButton.onclick = () => {
        services.openFiles({types: SoundTypes}).then(([file]) => load(file)).catch((error: unknown) => {
            if (!(error instanceof Error && error.name === "AbortError")) {ui.notify(String(error), "Warning")}
        })
    }
    const clearButton = button("Clear", "Empties this slot")
    clearButton.onclick = () => {if (song.sample(slot).length > 0) {song.setSampleData(slot, EmptySample, new Uint8Array(0))}}
    const pitchButton = button(Pitches[pitch].name, "The note a loaded sound plays at its own pitch")
    pitchButton.classList.add("dropdown")
    const canvas = wave.element
    const bytesAt = (event: PointerEvent): int => {
        const {left, width} = canvas.getBoundingClientRect()
        return even(Math.max(0.0, Math.min(1.0, (event.clientX - left) / width)) * song.sample(slot).length)
    }
    canvas.onpointerdown = event => {
        const {length} = song.sample(slot)
        if (length === 0 || event.button !== 0) {return}
        const at = bytesAt(event)
        const near = (bytes: int): boolean => Math.abs(bytes - at) / length * canvas.clientWidth < 8.0
        if (!hasLoop()) {
            loop = {start: Math.min(at, length - 2), end: Math.min(length, at + 2)}
            dragging = "end"
        } else if (near(loop.start) && !near(loop.end)) {
            dragging = "start"
        } else if (near(loop.end)) {
            dragging = "end"
        } else {
            return
        }
        canvas.setPointerCapture(event.pointerId)
    }
    canvas.onpointermove = event => {
        if (dragging === null) {return}
        const at = bytesAt(event)
        loop = dragging === "start" ? {start: Math.min(at, loop.end - 2), end: loop.end} : {start: loop.start, end: Math.max(at, loop.start + 2)}
        showLoop()
        loopVoice()
    }
    canvas.onpointerup = canvas.onpointercancel = () => {
        if (dragging === null) {return}
        dragging = null
        store()
        showLoop()
    }
    const element: HTMLElement = (
        <div className="page">
            <div className="side">
                <div className="head"><span>Sample</span><span>Bytes</span></div>
                {list}
            </div>
            <div className="sample">
                <div className="tools">
                    <label>Name</label>{name}
                    <label>Volume</label>{volume}
                    <label>Finetune</label>{finetune}
                    <label>Loop start</label>{loopStart}
                    <label>Loop length</label>{loopLength}
                </div>
                {canvas}
                <div className="tools">
                    {preview}
                    {info}
                    <span className="space"/>
                    <label>Load at</label>{pitchButton}
                    {loadButton}
                    {clearButton}
                </div>
            </div>
        </div>
    )
    element.ondragover = event => event.preventDefault()
    element.ondrop = event => {
        event.preventDefault()
        const file = event.dataTransfer?.files[0]
        if (isDefined(file)) {load(file).then()}
    }
    lifecycle.ownAll(
        song.subscribe(refresh),
        ui.menu(pitchButton, () => Pitches.map(({name}, index) => ({
            label: name, checked: index === pitch, action: () => {
                pitch = index
                pitchButton.textContent = name
            }
        }))),
        ui.tooltip(canvas, () => song.sample(slot).length === 0 ? "" : "Drag an end of the loop, or draw one"),
        {terminate: () => {
            stop()
            audio?.close().then()
        }})
    refresh()
    return element
}
