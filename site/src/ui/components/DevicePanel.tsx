import css from "./DevicePanel.sass?inline"
import frameCss from "@/ui/EditorFrameRoot.sass?inline"
import runtime from "@vendor/frame-runtime.js?raw"
import {IconLibrary} from "@vendor/icon-library.js"
import {FrameProtocol, FrameTasks} from "@vendor/FrameProtocol"
import WasmWorkerUrl from "@opendaw/lib-wasm-worker/worker.js?worker&url"
import {
    Arrays, ControlSource, Exec, Func, isDefined, Lifecycle, Notifier, Option, Optional, panic, Procedure, Terminable, Terminator, tryCatch, UUID
} from "@opendaw/lib-std"
import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame, Dragging, Events, Html, Shortcut} from "@opendaw/lib-dom"
import {
    Address, applyUpdateTasks, Box, BoxSchema, PointerField, PointerTypes, PrimitiveField, PrimitiveType, SchemaRegistry, UpdateTasks, Vertex
} from "@opendaw/lib-box"
import {AudioFileBoxAdapter, Grooves, NoteStreamReceiver, PluginBoxNames, PluginDevices} from "@opendaw/studio-adapters"
import {AudioFileBox} from "@opendaw/studio-boxes"
import {Pointers} from "@opendaw/studio-enums"
import {WasmWorker} from "@opendaw/lib-wasm-worker"
import {PluginSession} from "@/opendaw/PluginSession"
import {Menu} from "@/ui/components/Menu"
import {PresetControls} from "@/ui/components/PresetControls"
import {FrameOverlay} from "@/ui/components/FrameOverlay"

const className = Html.adoptStyleSheet(css, "DevicePanel")

const CSP = "default-src 'none'; script-src 'unsafe-inline' blob:; style-src 'unsafe-inline'; img-src data: blob:; form-action 'none'; base-uri 'none'"

type Message<T extends FrameProtocol.FrameMessage["type"]> = Extract<FrameProtocol.FrameMessage, { type: T }>

// `window` shows a view the plugin opened with `ui.window` in place of the device panel's editor
type Construct = {
    lifecycle: Lifecycle, session: PluginSession, log: Procedure<string>, window?: Message<"window">
    title?: string // above the panel
    controls?: HTMLElement // the page's own controls, in the title's place above the panel or its window in `windowHost`
    windowHost?: HTMLElement // always shows the plugin's window, in the page's flow, with the presets in its title; without it the window opens over the page
    onWindow?: Exec // with `windowHost`: its window is there, or the plugin has none
    probe?: Procedure<Message<"window">> // a hidden copy that only finds out which window the plugin has
    fontUrl?: Func<number, string> // where the page serves Rubik, by weight
    onRefused?: Procedure<string> // told once per kind of message that only openDAW itself answers
}

// what the plugins copied, by type, and the frames that watch it
const clipboard = {entries: new Map<string, string>(), changed: new Notifier<string>()}

const inline = (source: string, tag: string): string => source.replace(new RegExp(`</(${tag})`, "gi"), "<\\/$1")

const buildSrcdoc = (probe: boolean): string => {
    const library: Element = <IconLibrary/>
    const {style} = document.documentElement
    const variables = Array.from(style).filter(name => name.startsWith("--"))
        .map(name => `${name}: ${style.getPropertyValue(name)};`).join(" ")
    return `<!doctype html>
<html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${CSP}">
<style>${inline(`${frameCss}\n:root { ${variables} }`, "style")}</style></head>
<body><svg width="0" height="0" style="position: absolute">${library.outerHTML}</svg><script>${inline(runtime, "script")}</script>${probe ? `<script>${ProbeScript}</script>` : ""}</body></html>`
}

// An editor names its window only when its own button is pressed. In a hidden copy of the editor, whose messages change
// nothing, this presses one element after the other until it does; what reads like the button comes first.
const ProbeScript = `
Element.prototype.setPointerCapture = () => {}
HTMLElement.prototype.focus = SVGElement.prototype.focus = HTMLInputElement.prototype.select = () => {}
console.warn = console.error = () => {}
addEventListener("error", event => event.preventDefault())
addEventListener("unhandledrejection", event => event.preventDefault())
addEventListener("click", event => event.preventDefault())
addEventListener("message", ({data}) => {
    if (data !== "probe") {return}
    const words = /\\b(edit|editor|open|window)\\b/i
    // a button whose word is a picture is known by its class
    const named = element => words.test([element.textContent, element.title, element.getAttribute("aria-label"),
        element.getAttribute("class"), element.parentElement.getAttribute("class")].join(" ")) ? 0 : 1
    const leaves = Array.from(document.querySelectorAll(".frame-root *")).filter(element => element.childElementCount === 0)
        .sort((a, b) => named(a) - named(b))
    // a browser slows the timers of a frame nobody sees (Chrome: one a second), messages keep their pace
    const {port1, port2} = new MessageChannel()
    port1.onmessage = () => next()
    const next = () => {
        const element = leaves.shift()
        if (element === undefined) {return parent.postMessage("probed", "*")}
        const {left, top, width, height} = element.getBoundingClientRect()
        const init = {bubbles: true, cancelable: true, composed: true, button: 0, pointerId: 1, isPrimary: true,
            clientX: left + width / 2, clientY: top + height / 2}
        element.dispatchEvent(new PointerEvent("pointerdown", {...init, buttons: 1}))
        element.dispatchEvent(new PointerEvent("pointerup", init))
        element.dispatchEvent(new MouseEvent("click", init))
        port2.postMessage(null)
    }
    next()
})`

const ProbeTimeout = 10_000
// the last element was pressed: the window's message comes another way and can be a moment behind
const ProbeGrace = 250

const FontUrl = (weight: number): string => `/fonts/rubik-${weight}.woff2`

const loadFonts = (url: Func<number, string>): Promise<ReadonlyArray<FrameProtocol.Font>> => Promise.all([300, 400].map(weight =>
    fetch(url(weight)).then(response => response.arrayBuffer()).then(bytes => ({weight, bytes}))))

// The plugin's editor as openDAW's device panel shows it: in the studio's sandboxed frame, which edits the device
// through messages. Samples come from files. What needs the studio around it (its browsers, the user's presets, dialogs) is refused
// and noted in the page's messages.
export const DevicePanel = ({
    lifecycle, session, log, window: view, title = "Device panel", controls, windowHost, onWindow, probe, fontUrl = FontUrl, onRefused
}: Construct) => {
    const {project, device, adapter, plugin, engine, audioUnitBox} = session
    const {manifest} = plugin
    const {graph} = device
    const {editing, timelineBox, liveStreamReceiver} = project
    const viewport: HTMLElement = <div className="viewport"/>
    const titlebar: HTMLElement = <div className="titlebar">{controls ?? <span>{view?.title ?? title}</span>}</div>
    const element: HTMLElement = (
        <div className={className}>
            {titlebar}
            {viewport}
        </div>
    )
    // in openDAW they are in the device's header, a window gets its own below
    const presetControls = isDefined(view) || session.presets.file.isEmpty()
        ? Option.None : Option.wrap(PresetControls({lifecycle, presets: session.presets}))
    presetControls.ifSome(controls => titlebar.append(controls.element))
    if (!isDefined(manifest.editor)) {
        viewport.append(<p>This plugin has no editor of its own. In openDAW it gets a knob per parameter.</p>)
        onWindow?.()
        return element
    }
    const editorUrl = plugin.url(manifest.editor)
    const ownTypes = (manifest.boxes ?? []).map(({class: {name}}) => name)
    // a plugin's code knows its box types without the build, the names change on the way to its frame and back
    const {plainOf} = PluginBoxNames
    const departing = (tasks: FrameTasks): FrameTasks =>
        tasks.map(task => task.type === "new" ? {...task, name: plainOf(task.name)} : task)
    const arriving = (tasks: FrameTasks): FrameTasks => tasks.map(task => task.type === "new"
        ? {...task, name: ownTypes.find(type => plainOf(type) === task.name) ?? task.name} : task)
    const plainSchema = (schema: BoxSchema<PointerTypes>): BoxSchema<PointerTypes> =>
        ({...schema, class: {...schema.class, name: plainOf(schema.class.name)}})
    const parameters = session.parameters()
    const keyOf = ({field: {address: {fieldKeys}}}: typeof parameters[number]): string => FrameProtocol.keyOf(fieldKeys)
    const frame: HTMLIFrameElement = <iframe sandbox="allow-scripts" title={`${manifest.name} editor`}/>
    if (isDefined(view)) {
        frame.style.width = `${view.width}px`
        frame.style.height = `${view.height}px`
    }
    // as wide as a panel can be, so everything in it has a size
    if (isDefined(probe)) {frame.style.width = "1200px"}
    const terminator = lifecycle.own(new Terminator())
    const streams = new Map<number, Terminable>()
    const workers = new Map<number, Promise<WasmWorker>>()
    const calls = new Map<number, AbortController>()
    const auditions = new Map<number, number>()
    const audioSent = new Map<string, string>()
    const audioWatches = new Map<string, Terminable>()
    const refused = new Set<string>()
    const touched = new Map<string, Address>()
    const state: {
        members: ReadonlySet<Box>, applying: boolean, pending: boolean, menu: Option<Terminable>,
        notes: Option<Terminable>, window: Option<Terminable>
    } = {members: new Set(), applying: false, pending: false, menu: Option.None, notes: Option.None, window: Option.None}
    // the device box and the plugin's own boxes pointing into it, directly or through another
    const members = (): ReadonlySet<Box> => {
        const found = new Set<Box>([device])
        const visit = (owner: Box): void => owner.incomingEdges().forEach(({box: source}) => {
            if (ownTypes.includes(source.name) && !found.has(source)) {
                found.add(source)
                visit(source)
            }
        })
        visit(device)
        return found
    }
    const isMember = (list: ReadonlySet<Box>, uuid: UUID.Bytes): boolean =>
        Array.from(list).some(({address}) => UUID.equals(address.uuid, uuid))
    const shortcuts = Object.entries(manifest.shortcuts ?? {})
        .map(([id, {code, ctrl, shift, alt}]) => ({id, shortcut: Shortcut.of(code, {ctrl, shift, alt})}))
    const channel = new MessageChannel()
    const send = (message: FrameProtocol.HostMessage): void => channel.port1.postMessage(message)
    const at = (x: number, y: number) => {
        // a page may show the frame smaller than it is
        const {left, top, width} = frame.getBoundingClientRect()
        const scale = frame.offsetWidth > 0 ? width / frame.offsetWidth : 1
        return {x: left + x * scale, y: top + y * scale}
    }
    // the project's values of the fields an edit touched, the frame takes them over where the project clamped them
    const echo = (): void => {
        const tasks = Array.from(touched.values()).flatMap((address): FrameTasks => graph.findVertex(address).mapOr((vertex): FrameTasks =>
            vertex instanceof PrimitiveField && vertex.type !== PrimitiveType.Bytes
                ? [{type: "update-primitive", address: address.decompose(), primitiveType: vertex.type, value: vertex.getValue()}]
                : vertex instanceof PointerField
                    ? [{type: "update-pointer", address: address.decompose(), target: vertex.targetAddress.unwrapOrNull()?.decompose()}]
                    : [], []))
        touched.clear()
        if (tasks.length > 0) {send({type: "updates", tasks})}
    }
    const transaction = ({tasks: sent, mark, releases}: Message<"transaction">): void => {
        const tasks = arriving(sent)
        const added = tasks.flatMap(task => task.type === "new" && ownTypes.includes(task.name) ? [task.uuid] : [])
        const allowed = tasks.every(task => {
            const uuid = task.type === "new" || task.type === "delete" ? task.uuid : task.address[0]
            return isMember(state.members, uuid) || added.some(other => UUID.equals(other, uuid))
        })
        if (!allowed) {return log("The editor tried to change something outside its device, refused")}
        // a drag begins: a later revert drops the editor's own edits and nothing that was open before
        if (!mark && !state.pending) {editing.mark()}
        state.applying = true
        const result = tryCatch(() => editing.modify(() => {
            applyUpdateTasks(graph, tasks)
            // the samples the editor let go, away when nothing else uses them
            releases.forEach(uuid => graph.findBox(UUID.parse(uuid)).ifSome(box => {
                if (box instanceof AudioFileBox && box.isAttached() && box.pointerHub.isEmpty()) {box.delete()}
            }))
        }, mark))
        state.applying = false
        if (result.status === "failure") {return log(`An edit failed: ${String(result.error)}`)}
        tasks.forEach(task => {
            if (task.type === "update-primitive" || task.type === "update-pointer") {
                const address = Address.reconstruct(task.address)
                touched.set(address.toString(), address)
            }
        })
        state.pending = !mark
        if (mark) {echo()}
    }
    const openStream = ({id, kind, key}: Message<"stream-open">): void => {
        const address = isDefined(key) ? device.address.append(key) : device.address
        switch (kind) {
            case "integers":
                streams.set(id, liveStreamReceiver.subscribeIntegers(address, values => send({type: "stream", id, values: values.slice()})))
                return
            case "floats":
                streams.set(id, liveStreamReceiver.subscribeFloats(address, values => send({type: "stream", id, values: values.slice()})))
                return
            case "float":
                streams.set(id, liveStreamReceiver.subscribeFloat(address, values => send({type: "stream", id, values})))
        }
    }
    const watchNotes = (watch: boolean): void => {
        state.notes.ifSome(subscription => subscription.terminate())
        state.notes = Option.None
        if (!watch) {return}
        const receiver = new NoteStreamReceiver(liveStreamReceiver, audioUnitBox.address)
        const subscription = receiver.subscribe(() =>
            send({type: "notes", on: Array.from({length: 128}, (_, key) => key).filter(key => receiver.isNoteOn(key))}))
        state.notes = Option.wrap(Terminable.many(subscription, receiver))
    }
    const startWorker = ({worker, file}: Message<"worker-start">): void => {
        const started = (manifest.editorWorkers ?? []).includes(file)
            ? fetch(plugin.url(file)).then(response => response.arrayBuffer()).then(bytes => WebAssembly.compile(bytes))
                .then(module => WasmWorker.create({name: file, module, endpoint: WasmWorker.fromUrl(WasmWorkerUrl, file)}))
            : Promise.reject(new Error(`'${file}' is not listed in "editorWorkers" of plugin.json`))
        started.catch(reason => log(String(reason)))
        workers.set(worker, started)
    }
    const callWorker = ({worker, id, method, input, maxResultBytes}: Message<"worker-call">): void => {
        const controller = new AbortController()
        calls.set(id, controller)
        const started = workers.get(worker) ?? Promise.reject(new Error("No worker"))
        started.then(handle => handle.call(method, input, {maxResultBytes, signal: controller.signal}))
            .then(output => send({type: "worker-result", id, output, error: undefined}),
                (reason: unknown) => send({type: "worker-result", id, output: undefined, error: String(reason)}))
            .finally(() => calls.delete(id))
    }
    const openMenu = (id: number, position: { x: number, y: number }, entries: ReadonlyArray<FrameProtocol.MenuData>): void => {
        state.menu.ifSome(menu => menu.terminate())
        state.menu = Option.wrap(Menu.open(entries, position.x, position.y, {
            choose: action => send({type: "menu-action", id, action}),
            closed: () => {
                state.menu = Option.None
                send({type: "menu-closed", id})
            },
            shortcutOf: shortcut => shortcuts.find(({id}) => id === shortcut)?.shortcut.format()
        }))
    }
    const openWindow = (message: Message<"window">): void => {
        if (shown.name === message.name) {return}
        state.window.ifSome(open => open.terminate())
        const owner = new Terminator()
        const content: HTMLElement = (
            <DevicePanel lifecycle={owner} session={session} log={log} window={message} fontUrl={fontUrl} onRefused={onRefused}
                         controls={isDefined(windowHost) ? controls : undefined}/>
        )
        const close = (): void => {
            owner.terminate()
            content.remove()
            state.window = Option.None
            shown.name = ""
        }
        const bar = content.querySelector<HTMLElement>(".titlebar") ?? panic("No title bar")
        state.window = Option.wrap({terminate: close})
        if (isDefined(windowHost)) {
            shown.name = message.name
            // the page shows the window alone, the presets stay in reach
            presetControls.ifSome(controls => bar.append(controls.element))
            windowHost.append(content)
            return
        }
        if (session.presets.file.nonEmpty()) {
            const presets = PresetControls({lifecycle: owner, presets: session.presets})
            presets.showSteps()
            bar.append(presets.element)
        }
        bar.append(<button type="button" className="close" onclick={close}>Close</button>)
        owner.own(Dragging.attach(bar, event => {
            if (event.target instanceof Element && isDefined(event.target.closest("button"))) {return Option.None}
            const {left, top} = content.getBoundingClientRect()
            return Option.wrap({
                update: ({clientX, clientY}: Dragging.Event) => {
                    content.style.left = `${left + clientX - event.clientX}px`
                    content.style.top = `${Math.max(0, top + clientY - event.clientY)}px`
                }
            })
        }))
        content.classList.add("window")
        document.body.append(content)
        content.style.left = `${Math.max(0, (innerWidth - message.width) / 2)}px`
        content.style.top = `${Math.max(0, (innerHeight - message.height - bar.offsetHeight) / 2)}px`
    }
    // the window `windowHost` shows, its button in the editor does not open it anew
    const shown = {name: ""}
    const findWindow = (): void => {
        const owner = terminator.own(new Terminator())
        const done = (): void => {
            if (!isDefined(copy.parentNode)) {return}
            clearTimeout(timeout)
            owner.terminate()
            copy.remove()
            onWindow?.()
        }
        const copy: HTMLElement = (
            <div style={{position: "absolute", width: "0", height: "0", overflow: "hidden", visibility: "hidden"}}>
                <DevicePanel lifecycle={owner} session={session} log={() => {}} fontUrl={fontUrl} probe={message => {
                    if (!isDefined(copy.parentNode)) {return}
                    openWindow(message)
                    done()
                }}/>
            </div>
        )
        owner.own(Events.subscribe(window, "message", (event: MessageEvent) => {
            if (event.data === "probed" && event.source === copy.querySelector("iframe")?.contentWindow) {setTimeout(done, ProbeGrace)}
        }))
        const timeout = setTimeout(done, ProbeTimeout)
        element.append(copy)
    }
    // a parameter shows its value and a hint at the same time
    const tooltips = new Map<string, Terminable>()
    const hideTooltip = (kind: string): void => {
        tooltips.get(kind)?.terminate()
        tooltips.delete(kind)
    }
    // answered as cancelled, so the editor does not wait for it
    const refuse = (message: FrameProtocol.FrameMessage): void => {
        if (!refused.has(message.type)) {
            refused.add(message.type)
            log(`The editor asked for "${message.type}", which only openDAW itself offers`)
            onRefused?.(message.type)
        }
        switch (message.type) {
            case "select": return send({type: "select-result", id: message.id, index: undefined})
            case "open-files":
            case "save-file":
                return send({type: "files-result", id: message.id, files: [], name: "", error: "Not available here", aborted: true})
            case "sample-frames": return send({type: "frames", id: message.id, frames: undefined})
            case "sample-drop": return send({type: "drop-samples", id: message.id, samples: []})
            case "record-sample":
            case "import-sample":
            case "import-files":
            case "file-samples":
                return send({type: "service-result", id: message.id, samples: [], error: "Not available here"})
            case "read-soundfont": return send({type: "soundfont", id: message.id, bank: undefined, error: "Not available here"})
            case "save-preset": return send({type: "preset-saved", id: message.id, error: "Not available here"})
            case "bytes-read": return send({type: "bytes", id: message.id, data: undefined})
        }
    }
    const sendClipboard = (entryType: string): void => {
        const json = clipboard.entries.get(entryType)
        if (isDefined(json)) {send({type: "clipboard", entryType, json})}
    }
    // the device's groove pointers, here they can take the project's shuffle or none
    const grooves = (vertices: ReadonlyArray<Vertex> = device.fields()): ReadonlyArray<PointerField> => vertices.flatMap(vertex =>
        vertex instanceof PointerField ? vertex.pointerType === Pointers.Groove ? [vertex] : [] : grooves(vertex.fields()))
    const sendGrooves = (): void => {
        const pointers = grooves()
        if (pointers.length === 0) {return}
        const shuffle = Grooves.globalGroove(project)
        send({
            type: "grooves", grooves: pointers.map(pointer => {
                const chosen = pointer.nonEmpty()
                return {
                    key: pointer.address.toString(), name: chosen ? shuffle.label.getValue() : "None",
                    entries: [{label: "None", checked: !chosen, action: 0}, {label: shuffle.label.getValue(), checked: chosen, action: 0}]
                }
            })
        })
    }
    const chooseGroove = ({key, path: [index]}: Message<"groove-choose">): void => {
        const pointer = grooves().find(({address}) => address.toString() === key)
        if (!isDefined(pointer)) {return}
        editing.modify(() => index === 0 ? pointer.defer() : pointer.refer(Grooves.globalGroove(project)))
    }
    // the sidechain pointers of the device and its own boxes, here they can take the session's test signal
    const sidechains = (vertices: ReadonlyArray<Vertex>): ReadonlyArray<PointerField> => vertices.flatMap(vertex =>
        vertex instanceof PointerField ? vertex.pointerType === Pointers.SideChain ? [vertex] : [] : sidechains(vertex.fields()))
    const sendSidechains = (): void => {
        const pointers = sidechains(Array.from(state.members))
        // the source is an edit of its own, it waits for the end of a drag
        if (pointers.length === 0 || state.pending) {return}
        const {label, address} = session.sidechainSource()
        const isConnected = (pointer: PointerField): boolean => pointer.targetAddress.mapOr(target => target.equals(address), false)
        send({
            type: "sidechains", sidechains: pointers.map(pointer => ({
                key: pointer.address.toString(), label: isConnected(pointer) ? label : undefined,
                sources: [{type: "header", label: "Tracks", color: "orange"}, {type: "source", label, address: address.decompose()}]
            }))
        })
        session.connectSidechain(pointers.some(isConnected))
    }
    // the sample pointers of the device and its own boxes, a sample is a file from the disk
    const audioPointers = (vertices: ReadonlyArray<Vertex> = Array.from(state.members)): ReadonlyArray<PointerField> => vertices.flatMap(vertex =>
        vertex instanceof PointerField ? PluginDevices.isAudioFile(vertex) ? [vertex] : [] : audioPointers(vertex.fields()))
    const audioPointer = (key: string): Option<PointerField> =>
        Option.wrap(audioPointers().find(({address}) => address.toString() === key))
    const audioFileOf = (pointer: PointerField): Option<AudioFileBoxAdapter> => pointer.targetVertex.flatMap(({box}) =>
        box instanceof AudioFileBox ? Option.wrap(project.boxAdapters.adapterFor(box, AudioFileBoxAdapter)) : Option.None)
    const sendAudioFiles = (): void => audioPointers().forEach(pointer => {
        const key = pointer.address.toString()
        const file = audioFileOf(pointer)
        const signature = file.mapOr(({address, info, peaks}) => `${address.toString()}:${info.nonEmpty()}:${peaks.nonEmpty()}`, "")
        if (audioSent.get(key) === signature) {return}
        audioSent.set(key, signature)
        const info = file.flatMap(({info}) => info).map(({numberOfFrames, sampleRate}) => ({numFrames: numberOfFrames, sampleRate}))
        send({
            type: "audio-file", key, name: file.mapOr(({fileName}) => fileName, undefined), info: info.unwrapOrUndefined(),
            seconds: info.mapOr(({numFrames, sampleRate}) => numFrames / sampleRate, undefined),
            peaks: file.flatMap(({peaks}) => peaks).map(({stages, data, numFrames, numChannels}) => ({
                stages: stages.map(({shift, numPeaks, dataOffset}) => ({shift, numPeaks, dataOffset})),
                data: data.map(array => array.slice()), numFrames, numChannels
            })).unwrapOrUndefined()
        })
    })
    const watchAudioFile = ({key, watch}: Message<"audio-file-watch">): void => {
        audioWatches.get(key)?.terminate()
        audioWatches.delete(key)
        if (!watch) {return}
        audioPointer(key).ifSome(pointer => {
            const loading = new Terminator()
            const report = (state: Extract<FrameProtocol.HostMessage, { type: "audio-file-state" }>["state"]): void =>
                send({type: "audio-file-state", key, state})
            audioWatches.set(key, Terminable.many(loading, pointer.catchupAndSubscribe(() => {
                loading.terminate()
                audioFileOf(pointer).match({
                    none: () => report({type: "none"}),
                    some: file => {
                        const name = file.fileName
                        report({type: "file", name})
                        loading.own(file.getOrCreateLoader().subscribe(state => {
                            if (state.type === "loaded") {
                                sendAudioFiles()
                                report({type: "loaded", name})
                            } else if (state.type === "progress") {
                                report({type: "progress", progress: state.progress})
                            } else if (state.type === "error") {
                                report({type: "error", reason: state.reason})
                            }
                        }))
                    }
                })
            })))
        })
    }
    const loadSample = (key: string, file: Optional<File>): void => {
        if (!isDefined(file)) {return}
        file.arrayBuffer().then(bytes => session.env.audioContext.decodeAudioData(bytes)).then(
            buffer => audioPointer(key).ifSome(pointer => session.loadSample(pointer, {name: file.name, buffer})),
            () => log(`${file.name} is no audio file this browser can read`))
    }
    const sampleTarget = ({key, action, files}: Message<"sample-target">): void => {
        switch (action) {
            case "drop": return loadSample(key, files.at(0))
            case "browse": {
                const input: HTMLInputElement = <input type="file" accept="audio/*"/>
                input.onchange = () => loadSample(key, input.files?.item(0) ?? undefined)
                return input.click()
            }
            case "remove": return audioPointer(key).ifSome(pointer => session.removeSample(pointer))
            case "record":
                onRefused?.("record-sample")
                return log("Only openDAW records samples")
        }
    }
    const receive = (message: FrameProtocol.FrameMessage): void => {
        if (isDefined(probe)) {
            if (message.type === "ready") {frame.contentWindow?.postMessage("probe", "*")}
            if (message.type === "window") {probe(message)}
            // its button can be the one in the device's header, which the studio draws
            if (message.type === "header") {send({type: "header-click"})}
            return
        }
        switch (message.type) {
            case "ready":
                frame.dataset.ready = "true"
                if (isDefined(windowHost)) {findWindow()}
                return log("Editor ready")
            case "size":
                if (isDefined(view)) {return}
                frame.style.width = `${Math.min(4096, message.width)}px`
                return
            case "transaction": return transaction(message)
            case "mark":
                if (!state.pending) {return}
                state.pending = false
                editing.mark()
                return echo()
            case "revert":
                if (!state.pending) {return}
                state.pending = false
                editing.revertPending()
                return echo()
            case "error": return log(`Editor error: ${message.message}`)
            case "restart": return log(`The editor lost track of its device, reload the page: ${message.message}`)
            case "stream-open": return openStream(message)
            case "stream-close":
                streams.get(message.id)?.terminate()
                streams.delete(message.id)
                return
            case "notes-watch": return watchNotes(message.watch)
            case "audition": {
                const {id, pitch, velocity, duration} = message
                session.note(pitch, true, velocity)
                if (isDefined(duration)) {
                    const seconds = project.tempoMap.intervalToSeconds(0, duration)
                    setTimeout(() => session.note(pitch, false), seconds * 1000)
                } else {
                    auditions.set(id, pitch)
                }
                return
            }
            case "audition-stop": {
                const pitch = auditions.get(message.id)
                if (isDefined(pitch)) {session.note(pitch, false)}
                auditions.delete(message.id)
                return
            }
            case "override": return engine.overrideDeviceField(device.address.uuid, message.key, message.value)
            case "worker-start": return startWorker(message)
            case "worker-call": return callWorker(message)
            case "worker-abort": return calls.get(message.id)?.abort()
            case "worker-end":
                workers.get(message.worker)?.then(worker => worker.terminate(), () => {})
                workers.delete(message.worker)
                return
            case "menu": return openMenu(message.id, at(message.x, message.y + Menu.Padding), message.entries)
            case "menu-close": return state.menu.ifSome(menu => menu.terminate())
            case "context-menu": {
                const entries = message.sections.flatMap(section => section.type === "entries" ? section.entries : [])
                if (entries.length > 0) {openMenu(message.id, at(message.clientX + Menu.ContextOffset, message.clientY), entries)}
                return
            }
            case "text-input":
                FrameOverlay.input(message.value, message.unit, at(message.x, message.y)).then(typed => {
                    const value = typed.mapOr(text => message.numeric ? text.replace(",", ".") : text, "")
                    send({type: "text-input", id: message.id, accepted: typed.nonEmpty(), value})
                })
                return
            case "tooltip": {
                const {tooltip} = message
                if (message.phase === "update" && !tooltips.has(tooltip.kind)) {return}
                hideTooltip(tooltip.kind)
                const text = tooltip.kind === "text" ? tooltip.text : `${tooltip.value} ${tooltip.unit}`.trim()
                tooltips.set(tooltip.kind, FrameOverlay.tooltip(text, at(tooltip.clientX, tooltip.clientY)))
                return
            }
            case "tooltip-hide": return hideTooltip(message.kind)
            case "notify": return log(message.message)
            case "notifier-info":
                log([message.headline, message.message].filter(isDefined).join(": "))
                return send({type: "notifier-answer", id: message.id, approved: true})
            case "notifier-approve":
                log(`${message.message} (answered with no)`)
                return send({type: "notifier-answer", id: message.id, approved: false})
            case "key":
                window.dispatchEvent(new KeyboardEvent(message.kind, message.init))
                return
            case "header": return log(`The editor puts "${message.label}" into the device's header, it belongs into the body`)
            case "preset-steps": return presetControls.ifSome(controls => controls.showSteps())
            case "device-menu": {
                const {id, first, last} = message
                titlebar.title = "Right-click for the device menu"
                titlebar.oncontextmenu = event => {
                    event.preventDefault()
                    openMenu(id, {x: event.clientX + Menu.ContextOffset, y: event.clientY}, [...first, ...last])
                }
                return
            }
            case "window": return openWindow(message)
            case "groove-choose": return chooseGroove(message)
            case "audio-file-watch": return watchAudioFile(message)
            case "sample-target": return sampleTarget(message)
            case "clipboard-watch": return sendClipboard(message.entryType)
            case "clipboard-write":
                clipboard.entries.set(message.entryType, message.json)
                return clipboard.changed.notify(message.entryType)
            case "clipboard-read":
                return send({type: "clipboard-data", id: message.id, json: clipboard.entries.get(message.entryType)})
            // the studio's own places, nothing to show here
            case "wheel":
            case "clipboard-result":
            case "notifier-progress":
            case "notifier-update":
            case "notifier-close":
                return
            default: return refuse(message)
        }
    }
    const connect = (editor: string, fonts: ReadonlyArray<FrameProtocol.Font>): void => {
        const target = frame.contentWindow
        if (!isDefined(target)) {return}
        channel.port1.onmessage = ({data}: MessageEvent) => {
            const result = tryCatch(() => receive(data))
            if (result.status === "failure") {log(`A message of the editor failed: ${String(result.error)}`)}
        }
        const updates: Array<FrameTasks[number]> = []
        const sources = new Map<string, Array<ControlSource>>(parameters.map(parameter => [keyOf(parameter), []]))
        state.members = members()
        terminator.ownAll(
            graph.subscribeToAllUpdatesImmediate({
                onUpdate: update => {if (!state.applying) {updates.push(UpdateTasks.of<Record<string, unknown>>(update))}}
            }),
            graph.subscribeTransaction({
                onBeginTransaction: () => Arrays.clear(updates),
                onEndTransaction: (rolledBack: boolean) => {
                    const before = state.members
                    state.members = members()
                    const tasks = rolledBack ? [] : updates.filter(task => {
                        const uuid = task.type === "new" || task.type === "delete" ? task.uuid : task.address[0]
                        return isMember(state.members, uuid) || isMember(before, uuid)
                    })
                    Arrays.clear(updates)
                    // a pointer that changes finds its file in the frame
                    sendAudioFiles()
                    if (tasks.length > 0) {send({type: "updates", tasks: departing(tasks)})}
                }
            }))
        const ordered = [device, ...Array.from(state.members).filter(member => member !== device)]
        target.postMessage("connect", "*", [channel.port2])
        send({
            type: "init", editor, ownTypes: ownTypes.map(plainOf), device: device.address.uuid,
            schemas: [device.schema, ...ownTypes.map(name => SchemaRegistry.find(name).unwrap(`${name} is not registered`))].map(plainSchema),
            tasks: ordered.map(member => ({
                type: "new", name: plainOf(member.name), uuid: member.address.uuid, buffer: member.toArrayBuffer()
            })),
            controlled: parameters.map(parameter => ({key: keyOf(parameter), value: parameter.getControlledUnitValue()})),
            sources: parameters.map(parameter => ({key: keyOf(parameter), sources: []})),
            sampleRate: session.env.audioContext.sampleRate, development: true, fontFamily: "Rubik", fonts,
            inherited: "font-family: Rubik, sans-serif; font-size: 16px; font-weight: 300; color: var(--color-bright);",
            shortcuts: shortcuts.map(({id, shortcut}) => ({id, shortcut: shortcut.toJSON()})),
            view: isDefined(view) ? {kind: "window", name: view.name, input: null} : undefined
        })
        sendGrooves()
        sendSidechains()
        sendAudioFiles()
        const transport = (): void => send({
            type: "transport", isPlaying: engine.isPlaying.getValue(), position: engine.position.getValue(),
            bpm: timelineBox.bpm.getValue(), nextBar: undefined
        })
        const tempo = (): void => send({type: "tempo", bpm: timelineBox.bpm.getValue(), events: undefined})
        const pending = {update: false}
        transport()
        tempo()
        send({
            type: "unit", noteNames: [], hasNotesTrack: adapter.audioUnitBoxAdapter().tracks.collection.size() > 0,
            selectedNotes: undefined, automated: [], padKey: undefined
        })
        send({type: "wheel-controls", enabled: false})
        terminator.ownAll(
            clipboard.changed.subscribe(sendClipboard),
            engine.isPlaying.subscribe(transport),
            engine.position.subscribe(transport),
            timelineBox.bpm.subscribe(() => {
                transport()
                tempo()
            }),
            graph.subscribeToAllUpdates({onUpdate: () => pending.update = true}),
            AnimationFrame.add(() => {
                if (!pending.update) {return}
                pending.update = false
                sendGrooves()
                sendSidechains()
                send({type: "updated"})
            }),
            ...parameters.flatMap(parameter => {
                const key = keyOf(parameter)
                const list = sources.get(key) ?? []
                const update = (): void => send({type: "sources", key, sources: Array.from(new Set(list))})
                return [
                    parameter.subscribe(() => send({type: "controlled", key, value: parameter.getControlledUnitValue()})),
                    parameter.catchupAndSubscribeControlSources({
                        onControlSourceAdd: source => {
                            list.push(source)
                            update()
                        },
                        onControlSourceRemove: source => {
                            Arrays.removeOpt(list, source)
                            update()
                        }
                    })
                ]
            }))
    }
    terminator.own({
        terminate: () => {
            send({type: "terminate"})
            channel.port1.close()
            hideTooltip("text")
            hideTooltip("value")
            state.menu.ifSome(menu => menu.terminate())
            state.window.ifSome(open => open.terminate())
            state.notes.ifSome(subscription => subscription.terminate())
            streams.forEach(stream => stream.terminate())
            audioWatches.forEach(watch => watch.terminate())
            calls.forEach(controller => controller.abort())
            workers.forEach(started => started.then(worker => worker.terminate(), () => {}))
        }
    })
    const alive = {value: true}
    terminator.own({terminate: () => alive.value = false})
    Promise.all([fetch(editorUrl).then(response => response.text()), loadFonts(fontUrl)]).then(([editor, fonts]) => {
        if (!alive.value) {return}
        // a second load is a page the editor navigated to, it gets no connection
        terminator.own(Events.subscribe(frame, "load", () => connect(editor, fonts), {once: true}))
        frame.srcdoc = buildSrcdoc(isDefined(probe))
        viewport.append(frame)
    }, reason => {
        log(`The editor could not load: ${String(reason)}`)
        onWindow?.()
    })
    return element
}
