import css from "./DevicePanel.sass?inline"
import frameCss from "@/ui/EditorFrameRoot.sass?inline"
import runtime from "@vendor/frame-runtime.js?raw"
import {IconLibrary} from "@vendor/icon-library.js"
import {FrameProtocol, FrameTasks} from "@vendor/FrameProtocol"
import WasmWorkerUrl from "@opendaw/lib-wasm-worker/worker.js?worker&url"
import {
    Arrays, ControlSource, isDefined, Lifecycle, Option, Procedure, Terminable, Terminator, tryCatch, UUID
} from "@opendaw/lib-std"
import {createElement} from "@opendaw/lib-jsx"
import {AnimationFrame, Events, Html} from "@opendaw/lib-dom"
import {Address, applyUpdateTasks, Box, PointerField, PrimitiveField, PrimitiveType, SchemaRegistry, UpdateTasks} from "@opendaw/lib-box"
import {NoteStreamReceiver} from "@opendaw/studio-adapters"
import {WasmWorker} from "@opendaw/lib-wasm-worker"
import {PluginSession} from "@/opendaw/PluginSession"
import {FrameOverlay} from "@/ui/components/FrameOverlay"

const className = Html.adoptStyleSheet(css, "DevicePanel")

const CSP = "default-src 'none'; script-src 'unsafe-inline' blob:; style-src 'unsafe-inline'; img-src data: blob:; form-action 'none'; base-uri 'none'"

type Message<T extends FrameProtocol.FrameMessage["type"]> = Extract<FrameProtocol.FrameMessage, { type: T }>

type Construct = { lifecycle: Lifecycle, session: PluginSession, log: Procedure<string> }

const inline = (source: string, tag: string): string => source.replace(new RegExp(`</(${tag})`, "gi"), "<\\/$1")

const buildSrcdoc = (): string => {
    const library: Element = <IconLibrary/>
    const {style} = document.documentElement
    const variables = Array.from(style).filter(name => name.startsWith("--"))
        .map(name => `${name}: ${style.getPropertyValue(name)};`).join(" ")
    return `<!doctype html>
<html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${CSP}">
<style>${inline(`${frameCss}\n:root { ${variables} }`, "style")}</style></head>
<body><svg width="0" height="0" style="position: absolute">${library.outerHTML}</svg><script>${inline(runtime, "script")}</script></body></html>`
}

const loadFonts = (): Promise<ReadonlyArray<FrameProtocol.Font>> => Promise.all([300, 400].map(weight =>
    fetch(`/fonts/rubik-${weight}.woff2`).then(response => response.arrayBuffer()).then(bytes => ({weight, bytes}))))

// The plugin's editor as openDAW's device panel shows it: in the studio's sandboxed frame, which edits the device
// through messages. What needs the studio around it (sample and soundfont browsers, presets, dialogs) is refused
// and noted in the page's messages.
export const DevicePanel = ({lifecycle, session, log}: Construct) => {
    const {project, device, adapter, plugin, engine, audioUnitBox} = session
    const {manifest} = plugin
    const {graph} = device
    const {editing, timelineBox, liveStreamReceiver} = project
    const viewport: HTMLElement = <div className="viewport"/>
    const element: HTMLElement = (
        <div className={className}>
            <div className="titlebar"><span>Device panel</span></div>
            {viewport}
        </div>
    )
    if (!isDefined(manifest.editor)) {
        viewport.append(<p>This plugin has no editor of its own. In openDAW it gets a knob per parameter.</p>)
        return element
    }
    const editorUrl = plugin.url(manifest.editor)
    const ownTypes = (manifest.boxes ?? []).map(({class: {name}}) => name)
    const parameters = session.parameters()
    const keyOf = ({field: {address: {fieldKeys}}}: typeof parameters[number]): string => FrameProtocol.keyOf(fieldKeys)
    const frame: HTMLIFrameElement = <iframe sandbox="allow-scripts" title={`${manifest.name} editor`}/>
    const terminator = lifecycle.own(new Terminator())
    const streams = new Map<number, Terminable>()
    const workers = new Map<number, Promise<WasmWorker>>()
    const calls = new Map<number, AbortController>()
    const auditions = new Map<number, number>()
    const refused = new Set<string>()
    const touched = new Map<string, Address>()
    const state: {
        members: ReadonlySet<Box>, applying: boolean, pending: boolean, menu: Option<Terminable>, tooltip: Option<Terminable>,
        notes: Option<Terminable>
    } = {members: new Set(), applying: false, pending: false, menu: Option.None, tooltip: Option.None, notes: Option.None}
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
    const channel = new MessageChannel()
    const send = (message: FrameProtocol.HostMessage): void => channel.port1.postMessage(message)
    const at = (x: number, y: number) => {
        const {left, top} = frame.getBoundingClientRect()
        return {x: left + x, y: top + y}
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
    const transaction = ({tasks, mark}: Message<"transaction">): void => {
        const added = tasks.flatMap(task => task.type === "new" && ownTypes.includes(task.name) ? [task.uuid] : [])
        const allowed = tasks.every(task => {
            const uuid = task.type === "new" || task.type === "delete" ? task.uuid : task.address[0]
            return isMember(state.members, uuid) || added.some(other => UUID.equals(other, uuid))
        })
        if (!allowed) {return log("The editor tried to change something outside its device, refused")}
        state.applying = true
        const result = tryCatch(() => editing.modify(() => applyUpdateTasks(graph, tasks), mark))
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
        state.menu = Option.wrap(FrameOverlay.menu(entries, position,
            action => send({type: "menu-action", id, action}), () => {
                state.menu = Option.None
                send({type: "menu-closed", id})
            }))
    }
    const hideTooltip = (): void => {
        state.tooltip.ifSome(tooltip => tooltip.terminate())
        state.tooltip = Option.None
    }
    // answered as cancelled, so the editor does not wait for it
    const refuse = (message: FrameProtocol.FrameMessage): void => {
        if (!refused.has(message.type)) {
            refused.add(message.type)
            log(`The editor asked for "${message.type}", which only openDAW itself offers`)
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
            case "clipboard-read": return send({type: "clipboard-data", id: message.id, json: undefined})
            case "bytes-read": return send({type: "bytes", id: message.id, data: undefined})
        }
    }
    const receive = (message: FrameProtocol.FrameMessage): void => {
        switch (message.type) {
            case "ready":
                frame.dataset.ready = "true"
                return log("Editor ready")
            case "size":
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
            case "menu": return openMenu(message.id, at(message.x, message.y), message.entries)
            case "menu-close": return state.menu.ifSome(menu => menu.terminate())
            case "context-menu": {
                const entries = message.sections.flatMap(section => section.type === "entries" ? section.entries : [])
                if (entries.length > 0) {openMenu(message.id, at(message.clientX, message.clientY), entries)}
                return
            }
            case "text-input":
                FrameOverlay.input(message.value, at(message.x, message.y)).then(typed => {
                    const value = typed.mapOr(text => message.numeric ? text.replace(",", ".") : text, "")
                    send({type: "text-input", id: message.id, accepted: typed.nonEmpty(), value})
                })
                return
            case "tooltip": {
                const {tooltip} = message
                if (message.phase === "update" && state.tooltip.isEmpty()) {return}
                hideTooltip()
                const text = tooltip.kind === "text" ? tooltip.text : `${tooltip.value} ${tooltip.unit}`.trim()
                state.tooltip = Option.wrap(FrameOverlay.tooltip(text, at(tooltip.clientX, tooltip.clientY)))
                return
            }
            case "tooltip-hide": return hideTooltip()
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
            // the studio's own places, nothing to show here
            case "wheel":
            case "device-menu":
            case "header":
            case "clipboard-watch":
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
                    if (tasks.length > 0) {send({type: "updates", tasks})}
                }
            }))
        const ordered = [device, ...Array.from(state.members).filter(member => member !== device)]
        target.postMessage("connect", "*", [channel.port2])
        send({
            type: "init", editor, ownTypes, device: device.address.uuid,
            schemas: [device.schema, ...ownTypes.map(name => SchemaRegistry.find(name).unwrap(`${name} is not registered`))],
            tasks: ordered.map(member => ({
                type: "new", name: member.name, uuid: member.address.uuid, buffer: member.toArrayBuffer()
            })),
            controlled: parameters.map(parameter => ({key: keyOf(parameter), value: parameter.getControlledUnitValue()})),
            sources: parameters.map(parameter => ({key: keyOf(parameter), sources: []})),
            sampleRate: session.env.audioContext.sampleRate, development: true, fontFamily: "Rubik", fonts,
            inherited: "font-family: Rubik, sans-serif; font-size: 16px; font-weight: 300; color: var(--color-bright);",
            shortcuts: [], view: undefined
        })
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
            hideTooltip()
            state.menu.ifSome(menu => menu.terminate())
            state.notes.ifSome(subscription => subscription.terminate())
            streams.forEach(stream => stream.terminate())
            calls.forEach(controller => controller.abort())
            workers.forEach(started => started.then(worker => worker.terminate(), () => {}))
        }
    })
    const alive = {value: true}
    terminator.own({terminate: () => alive.value = false})
    Promise.all([fetch(editorUrl).then(response => response.text()), loadFonts()]).then(([editor, fonts]) => {
        if (!alive.value) {return}
        // a second load is a page the editor navigated to, it gets no connection
        terminator.own(Events.subscribe(frame, "load", () => connect(editor, fonts), {once: true}))
        frame.srcdoc = buildSrcdoc()
        viewport.append(frame)
    }, reason => log(`The editor could not load: ${String(reason)}`))
    return element
}
