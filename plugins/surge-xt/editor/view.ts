import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultObservableValue, int, isDefined, Optional} from "@opendaw/lib-std"
import {Engine, Flag} from "./engine"
import {lfoTag, parse, print, Routing, same, Source, sourceOf} from "./routing"

export type Values = Readonly<Record<string, number | string | boolean>>
export type Library = {
    readonly effects: ReadonlyArray<{ readonly type: int, readonly name: string, readonly values: Readonly<Record<string, number>> }>
    readonly modulators: ReadonlyArray<{ readonly group: string, readonly name: string, readonly values: Values }>
}
export type Scene = "a" | "b"
export type View = ReturnType<typeof View>

// What the window shows: the scene, the selected oscillator, LFO and effect, and the source whose modulation the sliders show
export const View = (context: PluginEditorContext, engine: Engine, library: Library) => {
    const {lifecycle, fields, parameters} = context
    const own = <T>(value: T): DefaultObservableValue<T> => lifecycle.own(new DefaultObservableValue<T>(value))
    const activeScene = parameters.number("activeScene")
    const modulation = fields.string("modulation")
    const scene = own<Scene>(activeScene.getControlledValue() < 0.5 ? "a" : "b")
    const osc = own<int>(0), lfo = own<int>(0), effect = own<int>(0), sends = own<int>(0)
    const source = own<string>(lfoTag(0)), output = own<int>(0), armed = own<boolean>(false)
    const targets = own<ReadonlySet<string>>(new Set())
    const routings = own<ReadonlyArray<Routing>>(parse(modulation.getValue()))
    const reading = own<Optional<string>>(undefined) // the parameter in the readout
    const zoom = own<number>(1.25)
    const peaks = own<ReadonlyArray<number>>([0, 0])
    const voices = own<int>(0), refused = own<int>(0)
    const pointed = own<Optional<string>>(undefined) // the source under the pointer
    const layer = own<string>("") // what lies over the panel

    lifecycle.ownAll(
        activeScene.subscribe(() => scene.setValue(activeScene.getControlledValue() < 0.5 ? "a" : "b")),
        modulation.subscribe(() => routings.setValue(parse(modulation.getValue()))),
        effect.subscribe(owner => {
            const slot = owner.getValue()
            if (slot === 4 || slot === 5) {sends.setValue(0)} else if (slot === 12 || slot === 13) {sends.setValue(2)}
        }),
        engine.subscribe(changed => {if ([...changed].some(path => path.endsWith("type") || path.endsWith("Offset"))) {learn()}}))

    const learn = (): void => {
        const id = sourceOf(source.getValue())?.id
        if (!isDefined(id)) {return}
        engine.json<ReadonlyArray<int>>(`targets ${id}`).then(list => targets.setValue(new Set(list.map(engine.pathAt))), () => {})
    }
    lifecycle.own(source.subscribe(() => {
        output.setValue(0)
        learn()
    }))
    engine.whenReady(learn)

    const isGlobal = (path: string): boolean => !path.startsWith("a.") && !path.startsWith("b.")
    const routingTo = (path: string): Routing => ({
        source: source.getValue(), target: engine.nameOf(path), depth: 0, output: output.getValue(), sceneB: isGlobal(path) && scene.getValue() === "b", muted: false
    })
    const write = (list: ReadonlyArray<Routing>, mark: boolean = true): void => context.edit(() => modulation.setValue(print(list)), mark)
    const change = (routing: Routing, mark: boolean = true): void => {
        const list = routings.getValue()
        const known = list.some(it => same(it, routing))
        write(routing.depth === 0 ? list.filter(it => !same(it, routing)) : known ? list.map(it => same(it, routing) ? routing : it) : [...list, routing], mark)
    }
    return {
        engine, scene, osc, lfo, effect, sends, source, output, armed, targets, routings, reading, zoom, peaks, voices, refused, pointed, layer, library, write, change, isGlobal,
        toggle: (name: string): void => {layer.setValue(layer.getValue() === name ? "" : name)},
        oscPath: (): string => `${scene.getValue()}.osc${osc.getValue() + 1}`,
        // the depth of the selected source on a parameter, as a part of its range
        depthOf: (path: string): number => {
            const asked = routingTo(path)
            return (routings.getValue().find(it => same(it, asked))?.depth ?? 0) / (engine.info(path)?.range ?? 1)
        },
        setDepth: (path: string, depth: number, mark: boolean): void => {
            const asked = routingTo(path)
            const now = routings.getValue().find(it => same(it, asked)) ?? asked
            change({...now, depth: Math.min(Math.max(depth, -1), 1) * (engine.info(path)?.range ?? 1)}, mark)
        },
        routingsOf: (path: string): ReadonlyArray<Routing> => {
            const name = engine.nameOf(path)
            return routings.getValue().filter(it => it.target === name)
        },
        // whether a source is used in the scene that is shown
        uses: (it: Source): boolean => routings.getValue().some(({source, target, sceneB}) => {
            if (source !== it.tag) {return false}
            const path = engine.pathOf(target)
            return isDefined(path) && (isGlobal(path) ? it.y === 0 || sceneB === (scene.getValue() === "b") : path.startsWith(scene.getValue()) || it.y === 0)
        }),
        select: (tag: string): void => {
            if (source.getValue() === tag) {armed.setValue(!armed.getValue())} else {
                source.setValue(tag)
                armed.setValue(false)
            }
        },
        isBipolar: (tag: string): boolean => {
            const it = sourceOf(tag)
            if (!isDefined(it)) {return false}
            if (it.y === 0) {return fields.boolean(`macro${it.x + 1}.bipolar`).getValue()}
            const lfo = tag.startsWith("vlfo_") ? `lfo${tag.slice(5)}` : tag.startsWith("slfo_") ? `sceneLfo${tag.slice(5)}` : undefined
            if (isDefined(lfo)) {
                const path = `${scene.getValue()}.${lfo}`
                return !(fields.boolean(`${path}.unipolar`).getValue() || fields.number(`${path}.type`).getValue() === 6)
            }
            return ["keytrk", "lowest_key", "highest_key", "latest_key", "pb", "rand_bi", "alt_bi", "timbre"].includes(tag)
        },
        canModulate: (path: string): boolean => targets.getValue().has(path) && ((engine.info(path)?.flags ?? 0) & Flag.Modulated) !== 0
    }
}
