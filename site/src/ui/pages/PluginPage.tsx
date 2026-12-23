import css from "./PluginPage.sass?inline"
import {DefaultObservableValue, isDefined, Lifecycle, Optional, Provider} from "@opendaw/lib-std"
import {createElement, Frag, JsxValue, PageFactory, replaceChildren} from "@opendaw/lib-jsx"
import {Events, Html} from "@opendaw/lib-dom"
import {boot} from "@/opendaw/Boot"
import {Catalogue, CommunityPlugin, LocalPlugin} from "@/opendaw/Catalogue"
import {Imports} from "@/opendaw/Imports"
import {PluginSession} from "@/opendaw/PluginSession"
import {Button} from "@/ui/components/Button"
import {Panel} from "@/ui/components/Panel"
import {DevicePanel} from "@/ui/components/DevicePanel"
import {Messages} from "@/ui/components/Messages"
import {ParameterList} from "@/ui/components/ParameterList"
import {Keyboard} from "@/ui/components/Keyboard"
import {InputSource} from "@/ui/components/InputSource"
import {NoteOutput} from "@/ui/components/NoteOutput"
import {Meter} from "@/ui/components/Meter"
import {ColumnResizer} from "@/ui/components/ColumnResizer"
import {HeaderTitle} from "@/ui/Header"
import {Presentation} from "@/ui/Presentation"
import {LoadingProgress, LoadingState} from "@/ui/components/LoadingProgress"

const className = Html.adoptStyleSheet(css, "PluginPage")

const download = async (url: string): Promise<ArrayBuffer> => {
    const response = await fetch(url, {credentials: "omit"})
    return response.ok ? response.arrayBuffer() : Promise.reject(new Error(`${url}: ${response.status}`))
}

export const CommunityPage = (plugin: CommunityPlugin): PageFactory<null> => ({lifecycle}) => (
    <PluginView lifecycle={lifecycle} name={plugin.name} archive={() => download(Catalogue.fileOf(plugin))}
                links={(
                    <div className="links">
                        <a href={plugin.url} target="_blank" rel="noopener noreferrer">Community page</a>
                        <span>by {plugin.vendor}</span>
                        <span>{plugin.license}</span>
                    </div>
                )}/>
)

// A plugin of this checkout. A new build may change the plugin's fields, which needs a fresh page.
export const LocalPage = (plugin: LocalPlugin): PageFactory<null> => ({lifecycle}) => {
    lifecycle.own(Catalogue.watch(plugin.folder, () => location.reload()))
    return (
        <PluginView lifecycle={lifecycle} name={plugin.name} archive={() => download(Catalogue.localFileOf(plugin))}
                    links={<div className="links"><span>plugins/{plugin.folder}</span></div>}
                    hint={<p>Build it with <code>npm run build -- {plugin.folder}</code>, this page then reloads by itself.</p>}/>
    )
}

export const ImportedPage: PageFactory<null> = ({lifecycle, path}) => {
    const file = Imports.get(Number(path.split("/")[2]))
    if (!isDefined(file)) {
        document.title = "open-odplugs"
        return (
            <div className={className}>
                <div className="body">
                    <div className="message"><p>A reload forgets opened files. Open the .odplug again with Open… in the header.</p></div>
                </div>
            </div>
        )
    }
    return (
        <PluginView lifecycle={lifecycle} name={file.name} archive={() => file.arrayBuffer()}
                    links={<div className="links"><span>{file.name}</span></div>}/>
    )
}

type PluginViewConstruct = {
    lifecycle: Lifecycle
    name: string // until the plugin tells its own
    links: JsxValue
    archive: Provider<Promise<ArrayBuffer>>
    hint?: JsxValue // under the error, when the plugin could not be loaded
}

const PluginView = ({lifecycle, name, links, archive, hint}: PluginViewConstruct) => {
    const alive = {value: true}
    lifecycle.own({terminate: () => alive.value = false})
    const title: HTMLElement = <h1>{name}</h1>
    const subtitle: HTMLElement = <span className="subtitle">loading…</span>
    const loading = new DefaultObservableValue<LoadingState>({text: "Starting openDAW…", fraction: null})
    const body: HTMLElement = (
        <div className="body">
            <div className="loading"><LoadingProgress lifecycle={lifecycle} state={loading}/></div>
        </div>
    )
    document.title = `${name} · open-odplugs`
    HeaderTitle.show(lifecycle, <Frag>{title}{subtitle}{links}</Frag>)
    const open = async (): Promise<Optional<PluginSession>> => {
        const env = await boot(text => loading.setValue({text, fraction: null}))
        loading.setValue({text: `Loading ${name}…`, fraction: null})
        const bytes = await archive()
        return alive.value ? PluginSession.create(env, bytes) : undefined
    }
    open().then(session => {
        if (!isDefined(session)) {return}
        if (!alive.value) {return session.terminate()}
        lifecycle.own(session)
        const {manifest} = session.plugin
        title.textContent = manifest.name
        document.title = `${manifest.name} · open-odplugs`
        subtitle.textContent = `${manifest.id} ${manifest.version}`
        replaceChildren(body, <Workbench lifecycle={lifecycle} session={session}/>)
    }).catch((reason: unknown) => {
        console.warn(reason)
        if (!alive.value) {return}
        subtitle.textContent = "not loaded"
        replaceChildren(body, (
            <div className="message">
                <p className="error">{name} could not be loaded: {reason instanceof Error ? reason.message : String(reason)}</p>
                {hint}
            </div>
        ))
    })
    return <div className={className}>{body}</div>
}

const Workbench = ({lifecycle, session}: { lifecycle: Lifecycle, session: PluginSession }) => {
    const {kind, env: {audioContext}} = session
    const messages = new Messages()
    const midiStatus: HTMLElement = <span className="muted"/>
    const filter: HTMLInputElement = <input type="search" placeholder="Filter"/>
    const parameterCount: HTMLElement = <span className="muted"/>
    const aside: HTMLElement = (
        <aside>
            <Panel title="Audio">
                <div className="row audio">
                    <AudioSwitch lifecycle={lifecycle} context={audioContext}/>
                    <Meter lifecycle={lifecycle} context={audioContext} sources={session.outputs()}/>
                </div>
                {kind !== "audio-effect" && midiStatus}
            </Panel>
            {kind === "audio-effect"
                ? <Panel title="Input"><InputSource lifecycle={lifecycle} session={session}/></Panel>
                : <Panel title="Transport"><TransportSwitch lifecycle={lifecycle} session={session}/></Panel>}
            {kind === "midi-effect" && <Panel title="Output"><NoteOutput lifecycle={lifecycle} session={session}/></Panel>}
            <Panel title="Parameters" grow actions={<Frag>{parameterCount}{filter}</Frag>}>
                <ParameterList lifecycle={lifecycle} session={session} filter={filter} count={parameterCount}/>
            </Panel>
            <Panel title="Messages" grow>{messages.element}</Panel>
        </aside>
    )
    const stack: HTMLElement = (
        <div className="stack">
            <DevicePanel lifecycle={lifecycle} session={session} log={messages.add}/>
            {kind !== "audio-effect" && <Keyboard lifecycle={lifecycle} session={session} midiStatus={midiStatus}/>}
        </div>
    )
    const main: HTMLElement = (
        <div className="main">
            <button type="button" className="leave-presentation" title="Leave presentation mode (Escape)"
                    onclick={() => Presentation.toggle()}>×</button>
            {stack}
        </div>
    )
    Presentation.register(lifecycle, main, stack)
    return (
        <div className="workbench">
            {main}
            <ColumnResizer lifecycle={lifecycle} target={aside} minWidth={240} maxWidth={400}
                           storageKey="open-odplugs-aside-width"/>
            {aside}
        </div>
    )
}

// Browsers start audio only after a user gesture. The button toggles; any other click starts it as well.
const AudioSwitch = ({lifecycle, context}: { lifecycle: Lifecycle, context: AudioContext }) => {
    const button: HTMLButtonElement = (
        <Button lifecycle={lifecycle} className="audio" tooltip="Browsers start audio only after a click"
                onClick={() => context.state === "running" ? context.suspend() : context.resume()}>Start audio</Button>
    )
    const update = () => {
        const running = context.state === "running"
        button.textContent = running ? `Audio on · ${context.sampleRate} Hz` : "Start audio"
        button.classList.toggle("active", running)
    }
    const resume = () => {if (context.state === "suspended") {context.resume().then(update, () => {})}}
    // The button's own press must not resume: its click would then see the context running and suspend it
    // (keys relayed from the editor are dispatched on the window itself, not on a node)
    const resumeOutside = (event: Event) => {
        if (!(event.target instanceof Node && button.contains(event.target))) {resume()}
    }
    lifecycle.ownAll(
        Events.subscribe(context, "statechange", update),
        Events.subscribe(window, "pointerdown", resumeOutside),
        Events.subscribe(window, "keydown", resumeOutside),
        // a click into the editor counts too
        Events.subscribe(window, "blur", () => setTimeout(() => {
            if (document.activeElement instanceof HTMLIFrameElement) {resume()}
        }))
    )
    update()
    return button
}

// Plays and stops the engine's transport, for instruments and MIDI effects that follow it (an audio effect's input runs it already)
const TransportSwitch = ({lifecycle, session}: { lifecycle: Lifecycle, session: PluginSession }) => {
    const {engine} = session
    const label: HTMLElement = <span/>
    lifecycle.own(engine.isPlaying.catchupAndSubscribe(owner => label.textContent = owner.getValue() ? "Stop" : "Play"))
    return (
        <div className="row">
            <Button lifecycle={lifecycle} onClick={() => engine.isPlaying.getValue() ? engine.stop() : engine.play()}>{label}</Button>
        </div>
    )
}
