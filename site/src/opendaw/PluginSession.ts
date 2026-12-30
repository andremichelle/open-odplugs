import {asInstanceOf, isDefined, Option, panic, Terminable, Terminator, UUID} from "@opendaw/lib-std"
import {AudioData, ClassicWaveform} from "@opendaw/lib-dsp"
import {Address, DeviceSchemaBox, InstrumentDeviceSchemaBox, PointerField} from "@opendaw/lib-box"
import {
    AutomatableParameterFieldAdapter, BpmDetector, InstrumentBox, InstrumentFactories, NoteSignal, PluginAdapters,
    PluginDeviceAdapter, PluginDevices, PluginManifest
} from "@opendaw/studio-adapters"
import {
    AudioFileBox, AudioRegionBox, AudioUnitBox, MIDIOutputBox, MIDIOutputDeviceBox, TrackBox
} from "@opendaw/studio-boxes"
import {
    AudioContentFactory, CaptureAudio, EngineWorklet, PluginFactories, PluginLoader, PluginPackage, PluginPackages, Project,
    SampleService, SoundfontService
} from "@opendaw/studio-core"
import {Env} from "@/opendaw/Boot"
import {DevicePresets} from "@/opendaw/DevicePresets"
import {LocalSamples} from "@/opendaw/LocalSamples"
import {Catalogue, PluginKind} from "@/opendaw/Catalogue"

export type InputKind = "none" | "microphone" | "file" | "tone" | "noise"

export type PluginParameter = AutomatableParameterFieldAdapter<number> | AutomatableParameterFieldAdapter<boolean>

// Where a MIDI effect's notes go: a sine, or a MIDI output device
export type NoteOutput = { readonly kind: "sine" } | { readonly kind: "midi", readonly device: MIDIOutput }

// What a sidechain can listen to
export type SidechainSource = { readonly label: string, readonly address: Address, readonly sample: string }

type Created = {
    readonly audioUnitBox: AudioUnitBox
    readonly trackBox: TrackBox
    readonly device: DeviceSchemaBox
    readonly instrument: Option<InstrumentBox>
}

// One plugin in its own openDAW project: an instrument on an instrument unit, an effect on an audio track, or a
// MIDI effect between a note track and a sine (or a MIDI output). Notes go to the unit, effect input comes from
// the track (a looped sample) or the unit's monitored capture.
export class PluginSession implements Terminable {
    // from an .odplug, or by its id one of openDAW's own devices, which the SDK serves
    static async create(env: Env, source: ArrayBuffer | string): Promise<PluginSession> {
        const plugin = typeof source === "string"
            ? PluginPackages.byId(source).unwrap(`openDAW has no device '${source}'`)
            : await PluginPackages.install(source)
        const {manifest} = plugin
        await PluginLoader.load(manifest.id) // its presets are in memory then
        const {audioContext, audioWorklets, sampleManager, soundfontManager} = env
        const project = Project.new({
            audioContext, audioWorklets, sampleManager, soundfontManager,
            sampleService: new SampleService(audioContext, BpmDetector.Unknown),
            soundfontService: new SoundfontService()
        })
        const created = project.editing.modify(() => PluginSession.#build(project, manifest), false)
            .unwrap("Could not create the device")
        const worklet = project.startAudioWorklet()
        await project.engine.isReady()
        return new PluginSession(env, plugin, project, worklet, created)
    }

    static #build({api}: Project, manifest: PluginManifest): Created {
        switch (manifest.kind) {
            case "instrument": {
                const {audioUnitBox, instrumentBox, trackBox} = api.createInstrument(PluginFactories.instrument(manifest))
                return {audioUnitBox, trackBox, device: asInstanceOf(instrumentBox, DeviceSchemaBox), instrument: Option.None}
            }
            case "midi-effect": {
                const {audioUnitBox, instrumentBox, trackBox} = api.createInstrument(InstrumentFactories.Vaporisateur)
                PluginSession.#sine(instrumentBox)
                const device = asInstanceOf(api.insertEffect(audioUnitBox.midiEffects, PluginFactories.effect(manifest)), DeviceSchemaBox)
                return {audioUnitBox, trackBox, device, instrument: Option.wrap<InstrumentBox>(instrumentBox)}
            }
            case "audio-effect": {
                const {audioUnitBox, trackBox} = api.createInstrument(InstrumentFactories.Tape)
                const device = asInstanceOf(api.insertEffect(audioUnitBox.audioEffects, PluginFactories.effect(manifest)), DeviceSchemaBox)
                return {audioUnitBox, trackBox, device, instrument: Option.None}
            }
            default:
                return panic(`'${String(manifest.kind)}' is no plugin kind`)
        }
    }

    // a MIDI effect's default output: one sine oscillator
    static #sine(box: InstrumentDeviceSchemaBox): void {
        PluginDevices.applyCreate(box, {
            "oscillators.0.waveform": ClassicWaveform.sine,
            "oscillators.0.volume": -6.0,
            "oscillators.1.volume": "-Infinity",
            "release": 0.05 // short, so a sequence's notes stay apart
        }, {})
    }

    readonly #terminator = new Terminator()
    readonly #input: { region: Option<AudioRegionBox>, file: Option<AudioFileBox>, sample: Option<string> } =
        {region: Option.None, file: Option.None, sample: Option.None}
    readonly #output: { instrument: Option<InstrumentBox> }
    readonly #sidechain: { source: Option<SidechainSource>, connected: boolean } = {source: Option.None, connected: false}

    readonly kind: PluginKind
    readonly audioUnitBox: AudioUnitBox
    readonly device: DeviceSchemaBox
    readonly adapter: PluginDeviceAdapter
    readonly presets: DevicePresets
    readonly #trackBox: TrackBox

    private constructor(readonly env: Env,
                        readonly plugin: PluginPackage,
                        readonly project: Project,
                        readonly worklet: EngineWorklet,
                        {audioUnitBox, trackBox, device, instrument}: Created) {
        const {kind} = plugin.manifest
        this.kind = Catalogue.isKind(kind) ? kind : panic(`'${String(kind)}' is no plugin kind`)
        this.audioUnitBox = audioUnitBox
        this.device = device
        this.presets = new DevicePresets(project, device)
        this.adapter = project.boxAdapters.adapterFor(device, PluginAdapters.isPluginDevice)
        this.#trackBox = trackBox
        this.#output = {instrument}
        this.#terminator.own(project)
    }

    get engine() {return this.project.engine}

    // What reaches the speakers: the engine, plus the monitored microphone (it returns past the worklet)
    outputs(): ReadonlyArray<AudioNode> {
        return this.#capture().match<ReadonlyArray<AudioNode>>({
            none: () => [this.worklet], some: capture => [this.worklet, capture.monitorPanNode]
        })
    }

    parameters(): ReadonlyArray<PluginParameter> {
        const {knobs, switches} = this.adapter.parameters
        return [...knobs, ...switches]
    }

    setParameter(parameter: PluginParameter, unitValue: number): void {
        this.project.editing.modify(() => parameter.setUnitValue(unitValue), false)
    }

    note(pitch: number, on: boolean, velocity: number = 0.8): void {
        const unit = this.audioUnitBox.address.uuid
        this.engine.noteSignal(on ? NoteSignal.on(unit, pitch, velocity) : NoteSignal.off(unit, pitch))
    }

    midi(event: MIDIMessageEvent): void {
        this.engine.noteSignal(NoteSignal.fromEvent(event, this.audioUnitBox.address.uuid))
    }

    // MIDI effects: the instrument after the effect, a sine or a MIDI Output sending to `device`
    setOutput(output: NoteOutput): void {
        this.#output.instrument.ifSome(target => {
            const {project} = this
            this.#output.instrument = project.editing.modify((): InstrumentBox => {
                if (output.kind === "sine") {
                    const sine = asInstanceOf(project.api.replaceMIDIInstrument(target, InstrumentFactories.Vaporisateur)
                        .asOption().unwrap("Could not create the sine"), InstrumentDeviceSchemaBox)
                    PluginSession.#sine(sine)
                    return sine
                }
                const {rootBox} = project
                const {device} = output
                const outputBox = rootBox.outputMidiDevices.pointerHub.incoming()
                    .map(({box}) => box).find((box): box is MIDIOutputBox => box instanceof MIDIOutputBox && box.id.getValue() === device.id)
                    ?? MIDIOutputBox.create(project.boxGraph, UUID.generate(), box => {
                        box.id.setValue(device.id)
                        box.label.setValue(device.name ?? device.id)
                        box.root.refer(rootBox.outputMidiDevices)
                    })
                const midi = asInstanceOf(project.api.replaceMIDIInstrument(target, InstrumentFactories.MIDIOutput)
                    .asOption().unwrap("Could not create the MIDI output"), MIDIOutputDeviceBox)
                midi.device.refer(outputBox.device)
                return midi
            }, false)
        })
    }

    // Effects: what plays into the track. The microphone runs through the unit's effects as monitoring, the
    // others are a looped sample on the track.
    async setInput(kind: InputKind, file?: { name: string, buffer: AudioBuffer }): Promise<void> {
        this.#clearInput()
        if (kind === "microphone") {this.#capture().ifSome(capture => capture.monitoringMode = "effects")}
        const audioData = this.#signalOf(kind, file)
        if (audioData.isEmpty()) {
            if (this.#sidechain.connected) {this.engine.play()}
            return
        }
        const sample = LocalSamples.add(kind === "file" && isDefined(file) ? file.name : kind, audioData.unwrap())
        const {project} = this
        project.editing.modify(() => {
            const audioFileBox = AudioFileBox.create(project.boxGraph, UUID.parse(sample.uuid), box => {
                box.fileName.setValue(sample.name)
                box.endInSeconds.setValue(sample.duration)
            })
            const position = 0
            const duration = AudioContentFactory.calculateDuration(sample, project.tempoMap, position, true)
            const region = project.api.createNotStretchedRegion({
                boxGraph: project.boxGraph, targetTrack: this.#trackBox, audioFileBox, sample, position
            })
            const {loopArea} = project.timelineBox
            loopArea.from.setValue(position)
            loopArea.to.setValue(position + duration)
            loopArea.enabled.setValue(true)
            this.#input.region = Option.wrap(region)
            this.#input.file = Option.wrap(audioFileBox)
            this.#input.sample = Option.wrap(sample.uuid)
        }, false)
        await project.engine.queryLoadingComplete()
        project.engine.setPosition(0)
        project.engine.play()
    }

    // A sample for one of the plugin's own pointers
    loadSample(pointer: PointerField, {name, buffer, uuid}: {
        readonly name: string, readonly buffer: AudioBuffer, readonly uuid?: UUID.String
    }): void {
        const sample = LocalSamples.add(name, LocalSamples.fromAudioBuffer(buffer), uuid)
        const {boxGraph, editing} = this.project
        editing.modify(() => {
            this.#dropSample(pointer)
            pointer.refer(AudioFileBox.create(boxGraph, UUID.parse(sample.uuid), box => {
                box.fileName.setValue(sample.name)
                box.endInSeconds.setValue(sample.duration)
            }))
        })
    }

    removeSample(pointer: PointerField): void {this.project.editing.modify(() => this.#dropSample(pointer))}

    #dropSample(pointer: PointerField): void {
        const file = pointer.targetVertex.map(({box}) => box)
        pointer.defer()
        file.ifSome(box => {if (box.isAttached() && box.incomingEdges().length === 0) {box.delete()}})
    }

    // A looped kick on a muted track of its own, made when first asked for. A sidechain takes it before the mute.
    sidechainSource(): SidechainSource {
        return this.#sidechain.source.match({
            some: source => source,
            none: () => {
                const {project} = this
                const label = "Test kick"
                const sample = LocalSamples.add(label, LocalSamples.kick(this.env.audioContext.sampleRate))
                const source = project.editing.modify((): SidechainSource => {
                    const {audioUnitBox, instrumentBox, trackBox} = project.api.createInstrument(InstrumentFactories.Tape, {name: label})
                    audioUnitBox.mute.setValue(true)
                    const audioFileBox = AudioFileBox.create(project.boxGraph, UUID.parse(sample.uuid), box => {
                        box.fileName.setValue(sample.name)
                        box.endInSeconds.setValue(sample.duration)
                    })
                    const region = project.api.createNotStretchedRegion({
                        boxGraph: project.boxGraph, targetTrack: trackBox, audioFileBox, sample, position: 0
                    })
                    region.duration.setValue(3600.0)
                    return {label, address: instrumentBox.address, sample: sample.uuid}
                }, false).unwrap("Could not create the sidechain source")
                this.#sidechain.source = Option.wrap(source)
                return source
            }
        })
    }

    // the kick needs the transport, which an effect without a looped input leaves stopped
    connectSidechain(connected: boolean): void {
        if (this.#sidechain.connected === connected) {return}
        this.#sidechain.connected = connected
        if (connected) {
            if (!this.engine.isPlaying.getValue()) {this.engine.play()}
        } else if (this.kind === "audio-effect" && this.#input.region.isEmpty()) {
            this.engine.stop()
        }
    }

    #signalOf(kind: InputKind, file?: { name: string, buffer: AudioBuffer }): Option<AudioData> {
        const {sampleRate} = this.env.audioContext
        switch (kind) {
            case "tone": return Option.wrap(LocalSamples.tone(sampleRate))
            case "noise": return Option.wrap(LocalSamples.noise(sampleRate))
            case "file": return Option.wrap(file).map(({buffer}) => LocalSamples.fromAudioBuffer(buffer))
            default: return Option.None
        }
    }

    #capture(): Option<CaptureAudio> {
        return this.project.captureDevices.get(this.audioUnitBox.address.uuid)
            .flatMap(capture => capture instanceof CaptureAudio ? Option.wrap(capture) : Option.None)
    }

    #clearInput(): void {
        this.#capture().ifSome(capture => {if (capture.monitoringMode !== "off") {capture.monitoringMode = "off"}})
        this.engine.stop()
        const {region, file, sample} = this.#input
        if (region.nonEmpty() || file.nonEmpty()) {
            this.project.editing.modify(() => {
                region.ifSome(box => box.delete())
                file.ifSome(box => box.delete())
            }, false)
        }
        sample.ifSome(uuid => LocalSamples.remove(uuid))
        this.#input.region = Option.None
        this.#input.file = Option.None
        this.#input.sample = Option.None
    }

    terminate(): void {
        this.#clearInput()
        this.#sidechain.source.ifSome(({sample}) => LocalSamples.remove(sample))
        this.#terminator.terminate()
    }
}
