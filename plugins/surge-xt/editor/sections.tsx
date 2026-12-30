import {createElement} from "@opendaw/lib-jsx"
import {Events} from "@opendaw/lib-dom"
import {clamp, Exec, int, isDefined} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {place} from "./skin"
import {lfoOf, lfoPath, lfoTag, Others, Source, sourceOf, Sources} from "./routing"
import {Controls, SliderLook} from "./controls"
import {Displays} from "./displays"
import {Values, View} from "./view"

type Elements = ReadonlyArray<HTMLElement>
type MenuEntry = PluginEditorContext.MenuEntry
export type Parts = { readonly context: PluginEditorContext, readonly view: View, readonly controls: Controls, readonly displays: Displays }

const FilterGlyphs = [[0, 0], [0, 1], [1, 1], [3, 1], [0, 3], [1, 3], [0, 2], [0, 4], [1, 6], [3, 6], [4, 1], [6, 1], [7, 1], [2, 1], [2, 3], [5, 1], [8, 1], [4, 3], [3, 4], [3, 2],
    [3, 3], [2, 4], [2, 2], [1, 2], [1, 4], [2, 6], [0, 6], [0, 6], [9, 1], [5, 3], [4, 4], [4, 2], [0, 6], [0, 5], [1, 5], [2, 5]]
const OscillatorNames = ["Classic", "Sine", "WT", "S&H Noise", "Audio In", "FM3", "FM2", "Window", "Modern", "String", "Twist", "Alias"]
export const SlotNames = ["A Insert FX 1", "A Insert FX 2", "B Insert FX 1", "B Insert FX 2", "Send FX 1", "Send FX 2", "Global FX 1", "Global FX 2",
    "A Insert FX 3", "A Insert FX 4", "B Insert FX 3", "B Insert FX 4", "Send FX 3", "Send FX 4", "Global FX 3", "Global FX 4"]
const EffectNames = ["OFF", "DLY", "RV1", "PH", "ROT", "DIST", "EQ", "FRQ", "DYN", "CH", "VOC", "RV2", "FL", "RM", "AW", "NEU", "GEQ", "RES", "CHW", "XCT", "ENS", "CMB", "NIM",
    "TAPE", "TM", "WS", "M-S", "SRV", "BON", "IN", "FDL", "IR"]
const Vertical: SliderLook = {vertical: true, light: true}
const Light: SliderLook = {light: true}
const Airwindows = 14, Convolution = 31, Portable = "opendaw.surge-xt/effect "

export const Sections = ({context, view, controls, displays}: Parts) => {
    const {lifecycle, parameters, fields, ui, project} = context
    const {engine} = view
    const {at, layer, offset, slider, choices, toggle, button, jog, numberField, valueMenu, frames} = controls
    const inPlace = (id: string, path: string, look?: SliderLook): HTMLElement => slider(place(id).x, place(id).y, path, {handle: place(id).handle, ...look})
    const note = (key: int): string => `${["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][key % 12]}${Math.floor(key / 12) - 1}`

    const global = (): Elements => {
        const mode = (): int => controls.valueOf("sceneMode")
        const split = numberField("scene.splitpoint", "splitPoint", () => {
            const key = controls.valueOf("splitPoint")
            return mode() === 1 ? note(key) : mode() === 3 ? `Ch ${Math.floor(key / 8) + 1}` : "-"
        }, "scene.split_poly.text", "scene.split_poly.text.hover", ["sceneMode"])
        const voices = numberField("scene.polylimit", "polyphony", () => `${view.voices.getValue()} / ${controls.valueOf("polyphony")}`, "scene.split_poly.text", "scene.split_poly.text.hover")
        lifecycle.own(view.voices.subscribe(() => (voices as HTMLElement & { update: Exec }).update()))
        return [
            choices("global.active_scene", "activeScene"), choices("global.scene_mode", "sceneMode"), split, voices,
            choices("global.character", "character"), choices("global.fx_bypass", "fxBypass"), inPlace("global.volume", "volume"), displays.meter()
        ]
    }

    const oscillator = (): Elements => {
        const base = view.oscPath(), typePath = `${base}.type`
        const {x, y, w, h} = place("osc.type")
        const words: HTMLElement = <span/>
        const type: HTMLElement = <button className="kind osc-type">{layer(119)}{layer(119, "hover")}{words}</button>
        const select = async (value: int): Promise<void> => {
            const defaults = await engine.json<ReadonlyArray<readonly [int, number]>>(`defaults ${engine.index(typePath)} ${value}`)
            context.edit(() => {
                parameters.number(typePath).setValue(value)
                write(defaults)
            })
        }
        valueMenu(type, () => typePath, ([value]) => {select(value)})
        const speak = (): void => {
            words.textContent = OscillatorNames[controls.valueOf(typePath)]
            type.ariaLabel = `Oscillator type: ${words.textContent}`
        }
        lifecycle.ownAll(parameters.number(typePath).subscribe(speak), Events.subscribe(type, "wheel", event => {
            event.preventDefault()
            select((controls.valueOf(typePath) + Math.sign(event.deltaY) + 12) % 12)
        }))
        speak()
        const which = frames("osc.select", () => ["Oscillator 1", "Oscillator 2", "Oscillator 3"], () => view.osc.getValue(), index => view.osc.setValue(index))
        ui.contextMenu(which.element, () => [
            {label: "Copy to", children: () => [0, 1, 2].filter(index => index !== view.osc.getValue()).map(index => ({
                label: `Oscillator ${index + 1}`, action: () => copy(base, `${view.scene.getValue()}.osc${index + 1}`)
            }))}
        ])
        return [
            which.element, displays.oscillator(), toggle("osc.keytrack", `${base}.keytrack`), toggle("osc.retrigger", `${base}.retrigger`), at(type, x, y, w, h),
            choices("osc.octave", `${base}.octave`), inPlace("osc.pitch", `${base}.pitch`), ...[1, 2, 3, 4, 5, 6, 7].map(index => inPlace(`osc.param_${index}`, `${base}.p${index}`))
        ]
    }
    // values of the engine for fields, inside an edit
    const write = (values: ReadonlyArray<readonly [int, number]>): void => values.forEach(([index, value]) => {
        const path = engine.pathAt(index)
        if (engine.isUnit(path)) {parameters.number(path).setUnitValue(clamp(value, 0, 1))}
        else if (engine.isSwitch(path)) {fields.boolean(path).setValue(value > 0.5)} else {fields.number(path).setValue(value)}
    })
    // everything below one path to another of the same kind
    const copy = (from: string, to: string): void => context.edit(() => engine.below(from).forEach(path => {
        const target = `${to}${path.slice(from.length)}`
        if (engine.isText(path)) {fields.string(target).setValue(fields.string(path).getValue())}
        else if (engine.isSwitch(path)) {fields.boolean(target).setValue(fields.boolean(path).getValue())}
        else if (engine.isNumber(path)) {fields.number(target).setValue(fields.number(path).getValue())}
    }))

    const filterType = (index: 1 | 2): Elements => {
        const base = `${view.scene.getValue()}.filter${index}`, typePath = `${base}.type`, subtypePath = `${base}.subtype`
        const {x, y, w, h} = place(`filter.type_${index}`), small = place(`filter.subtype_${index}`)
        const glyph = layer(169), glyphHover = layer(169, "hover"), words: HTMLElement = <span/>
        const element: HTMLElement = (
            <button className="kind filter-type"><u>{layer(168)}{layer(168, "hover")}</u><s>{glyph}{glyphHover}</s>{words}</button>
        )
        const names = Array.from({length: controls.count(subtypePath)}, () => "")
        const subs: { values: ReadonlyArray<string> } = {values: names}
        const subtype = frames(`filter.subtype_${index}`, () => subs.values, () => controls.valueOf(subtypePath), value => controls.set(subtypePath, value), true)
        const ask = (): void => {engine.json<ReadonlyArray<readonly [int, string]>>(`menu ${engine.index(subtypePath)}`).then(values => {
            subs.values = values.length > 0 ? values.map(([, name]) => name) : [""]
            subtype.update()
        }, () => {})}
        valueMenu(element, () => typePath, ([value]) => context.edit(() => {
            fields.number(typePath).setValue(value)
            fields.number(subtypePath).setValue(0)
        }))
        const update = (): void => {
            const type = controls.valueOf(typePath), [column, row] = FilterGlyphs[type]
            words.textContent = controls.nameAt(typePath, type)
            element.ariaLabel = `Filter ${index} type: ${words.textContent}`
            for (const it of [glyph, glyphHover]) {offset(it, -column * 18, -row * 18)}
            subtype.element.classList.toggle("off", type === 0)
        }
        lifecycle.ownAll(parameters.number(typePath).subscribe(() => {
            update()
            ask()
        }), engine.follow(typePath, parameters.number(typePath)), parameters.number(subtypePath).subscribe(subtype.update), engine.follow(subtypePath, parameters.number(subtypePath)))
        update()
        engine.whenReady(ask)
        const host = controls.bind(at(element, x, y, w, h), parameters.number(typePath), {change: false, flyout: false})
        const smallHost = controls.bind(at(subtype.element, small.x, small.y, small.w, small.h), parameters.number(subtypePath), {change: false, flyout: false})
        controls.withMenu(element, typePath, false)
        controls.read(element, typePath)
        controls.read(subtype.element, subtypePath)
        return [host, smallHost]
    }

    const scene = (): Elements => {
        const s = view.scene.getValue(), root = `${s}.keytrackRoot`
        const mixer = (name: string, path: string): Elements => [
            toggle(`mixer.mute_${name}`, `${s}.mixer.${path}.mute`), toggle(`mixer.solo_${name}`, `${s}.mixer.${path}.solo`),
            choices(`mixer.route_${name}`, `${s}.mixer.${path}.route`), inPlace(`mixer.level_${name}`, `${s}.mixer.${path}.level`, Vertical)
        ]
        const envelope = (id: string, name: string): Elements => [
            ...["attack", "decay", "release"].map(stage => choices(`${id}.${stage}_shape`, `${s}.${name}.${stage}Shape`, true)), choices(`${id}.mode`, `${s}.${name}.mode`),
            ...["attack", "decay", "sustain", "release"].map(stage => inPlace(`${id}.${stage}`, `${s}.${name}.${stage}`, {...Vertical, label: stage}))
        ]
        const playMode = choices("scene.playmode", `${s}.playMode`)
        const pick = (path: string, labels: ReadonlyArray<string>): () => ReadonlyArray<MenuEntry> => () => labels.map((label, index) =>
            ({label, checked: fields.number(path).getValue() === index, action: () => context.edit(() => fields.number(path).setValue(index))}))
        ui.contextMenu(playMode, () => controls.valueOf(`${s}.playMode`) % 5 === 0 ? [
            {label: "Same Key", separatorBefore: true, children: () => ["A New Voice for Each Note", "One Voice per Key"].map((label, index) => ({
                label, checked: fields.boolean(`${s}.onePerKey`).getValue() === (index === 1), action: () => context.edit(() => fields.boolean(`${s}.onePerKey`).setValue(index === 1))
            }))}
        ] : [
            {label: "Note Priority", separatorBefore: true, children: pick(`${s}.monoPriority`, ["Last with Return to Highest (Legacy)", "Last", "High", "Low"])},
            {label: "Envelope Retrigger", children: pick(`${s}.monoEnvelope`, ["Reset to Zero", "Continue from Current Level"])}
        ])
        const bend = (id: string, path: string): HTMLElement => numberField(id, path, () => {
            const value = parameters.number(path).getControlledValue()
            return (engine.info(path)?.text ?? String(value)).replace(/ .*/, "").replace(/\.0+$/, "")
        }, "scene.pbrange.text", "scene.pbrange.text.hover")
        const first = view.sends.getValue() + 1
        return [
            bend("scene.pbrange_dn", `${s}.bendDown`), bend("scene.pbrange_up", `${s}.bendUp`), playMode,
            inPlace("scene.drift", `${s}.drift`, Light), inPlace("scene.noise_color", `${s}.noiseColor`, Light), choices("scene.octave", `${s}.octave`),
            inPlace("scene.pitch", `${s}.pitch`), inPlace("scene.portamento", `${s}.portamento`),
            choices("scene.fmrouting", `${s}.fmRouting`), inPlace("scene.fmdepth", `${s}.fmDepth`, Light),
            choices("filter.config", `${s}.filterConfiguration`), inPlace("filter.feedback", `${s}.feedback`, Light),
            inPlace("scene.volume", `${s}.volume`, Light), inPlace("scene.pan", `${s}.pan`, Light), inPlace("scene.width", `${s}.width`, Light),
            inPlace("scene.send_fx_1", `${s}.send${first}`, Light), inPlace("scene.send_fx_2", `${s}.send${first + 1}`, Light),
            ...mixer("o1", "osc1"), ...mixer("o2", "osc2"), ...mixer("o3", "osc3"), ...mixer("ring12", "ring12"), ...mixer("ring23", "ring23"), ...mixer("noise", "noise"),
            inPlace("mixer.level_prefiltergain", `${s}.preFilterGain`, Vertical),
            ...filterType(1), ...filterType(2),
            inPlace("filter.cutoff_1", `${s}.filter1.cutoff`), inPlace("filter.resonance_1", `${s}.filter1.resonance`),
            inPlace("filter.cutoff_2", `${s}.filter2.cutoff`), inPlace("filter.resonance_2", `${s}.filter2.resonance`), inPlace("filter.balance", `${s}.filterBalance`),
            toggle("filter.f2_offset_mode", `${s}.filter2Offset`), toggle("filter.f2_link_resonance", `${s}.filter2LinkResonance`),
            numberField("scene.keytrack_root", root, () => note(controls.valueOf(root)), "scene.keytrackroot.text", "scene.keytrackroot.text.hover"),
            inPlace("filter.keytrack_1", `${s}.filter1.keytrack`, Vertical), inPlace("filter.keytrack_2", `${s}.filter2.keytrack`, Vertical),
            inPlace("filter.envmod_1", `${s}.filter1.envelope`, Vertical), inPlace("filter.envmod_2", `${s}.filter2.envelope`, Vertical),
            inPlace("filter.highpass", `${s}.highpass`, Vertical), displays.waveshaper(), inPlace("filter.waveshaper_drive", `${s}.waveshaperDrive`, Vertical),
            jog("filter.waveshaper_prevnext", "waveshaper", by => step(`${s}.waveshaper`, by)),
            button("filter.waveshaper_preview", "Waveshaper analysis", () => view.toggle("waveshaper")), button("filter.filter_preview", "Filter analysis", () => view.toggle("filter")),
            ...envelope("feg", "filterEnvelope"), ...envelope("aeg", "ampEnvelope"),
            inPlace("scene.velocity_sensitivity", `${s}.velocity`, Vertical), inPlace("scene.gain", `${s}.gain`, Vertical)
        ]
    }
    // one further in the order of the engine's menu
    const step = (path: string, by: int): void => {
        engine.json<ReadonlyArray<readonly [value: int]>>(`menu ${engine.index(path)}`).then(values => {
            const now = values.findIndex(([value]) => value === controls.valueOf(path))
            controls.set(path, values[(now + by + values.length) % values.length][0])
        }, () => {})
    }

    const lfo = (): Elements => {
        const index = view.lfo.getValue(), base = `${view.scene.getValue()}.${lfoPath(index)}`
        const title: HTMLElement = <span className="lfo-title">{index < 6 ? `LFO ${index + 1}` : `S-LFO ${index - 5}`}</span>
        const {x, y, w, h} = place("lfo.title")
        const type = parameters.number(`${base}.type`)
        const edit = button("lfo.mseg_editor", "MSEG or formula editor", () => view.toggle(controls.valueOf(`${base}.type`) === 9 ? "formula" : "mseg"))
        const presets = button("lfo.presets", "Modulator presets", element => {ui.openMenu(element, modulators(base))})
        const update = (): void => {edit.classList.toggle("hidden", controls.valueOf(`${base}.type`) < 8)}
        lifecycle.own(type.subscribe(update))
        update()
        return [
            at(title, x, y, w, h), presets, ...["rate", "phase", "deform", "amplitude"].map(name => inPlace(`lfo.${name}`, `${base}.${name}`)),
            choices("lfo.trigger_mode", `${base}.trigger`), toggle("lfo.unipolar", `${base}.unipolar`), displays.lfo(layer => view.toggle(layer)), edit,
            ...["delay", "attack", "hold", "decay", "sustain", "release"].map(name => inPlace(`lfo.${name}`, `${base}.${name}`, {vertical: true, mini: true}))
        ]
    }
    const modulators = (base: string): ReadonlyArray<MenuEntry> => {
        const folder = (path: string): ReadonlyArray<MenuEntry> => {
            const inside = view.library.modulators.filter(({group}) => group.startsWith(path))
            const folders = [...new Set(inside.flatMap(({group}) => group.length > path.length ? [group.slice(path.length + 1).split("/")[0]] : []))]
            return [
                ...folders.map((label): MenuEntry => ({label, children: () => folder(`${path}/${label}`)})),
                ...inside.filter(({group}) => group === path).map(({name, values}): MenuEntry => ({label: name, action: () => take(base, values, () => true)}))
            ].filter(({label}) => label !== "")
        }
        return [...new Set(view.library.modulators.map(({group}) => group.split("/")[0]))].map(label => ({label, children: () => folder(label)}))
    }
    // a preset of the library. What it leaves out is off or empty
    const take = (base: string, values: Values, mine: (path: string) => boolean): void => context.edit(() => engine.below(base).filter(mine).forEach(path => {
        const value = values[path.slice(base.length + 1)]
        if (engine.isText(path)) {fields.string(path).setValue(typeof value === "string" ? value : "")}
        else if (engine.isSwitch(path)) {fields.boolean(path).setValue(value === true)}
        else if (engine.isNumber(path) && (isDefined(value) || path.endsWith("Options"))) {fields.number(path).setValue(typeof value === "number" ? value : 0)}
    }))

    // the sixteen places of the effects. A click selects, a double click turns off, a drag moves
    const effects = (): Elements => {
        const {x, y, w, h} = place("fx.selector")
        const disabled = parameters.number("fxDisabled")
        const slots = SlotNames.map((name, slot) => {
            const row = Math.floor(slot / 2) % 4, number = slot % 2 + (slot >= 8 ? 2 : 0)
            const element: HTMLElement = <button className="slot" draggable={true}/>
            const update = (): void => {
                const type = controls.valueOf(`fx${slot + 1}.type`), off = (controls.valueOf("fxDisabled") >> slot & 1) !== 0
                const refused = (view.refused.getValue() >> slot & 1) !== 0
                element.textContent = EffectNames[type]
                element.className = `at slot${type === 0 ? " empty" : ""}${off ? " bypassed" : ""}${view.effect.getValue() === slot ? " selected" : ""}${refused ? " refused" : ""}`
                element.ariaLabel = `${name}: ${controls.nameAt(`fx${slot + 1}.type`, type)}${off ? ", off" : ""}${refused ? ", silent for lack of memory" : ""}`
                element.ariaPressed = String(view.effect.getValue() === slot)
            }
            const flip = (): void => context.edit(() => disabled.setValue(controls.valueOf("fxDisabled") ^ 1 << slot))
            lifecycle.ownAll(
                parameters.number(`fx${slot + 1}.type`).subscribe(update), disabled.subscribe(update), view.effect.subscribe(update), view.refused.subscribe(update),
                Events.subscribe(element, "click", () => view.effect.setValue(slot)), Events.subscribe(element, "dblclick", flip),
                Events.subscribe(element, "dragstart", event => {event.dataTransfer?.setData("text/plain", `${Portable}${slot}`)}),
                Events.subscribe(element, "dragover", event => event.preventDefault()),
                Events.subscribe(element, "drop", event => {
                    const text = event.dataTransfer?.getData("text/plain") ?? ""
                    if (!text.startsWith(Portable)) {return}
                    event.preventDefault()
                    event.stopPropagation()
                    const from = Number(text.slice(Portable.length))
                    if (from !== slot) {move(from, slot, event.altKey)}
                }),
                ui.contextMenu(element, () => [
                    {label: "On", checked: (controls.valueOf("fxDisabled") >> slot & 1) === 0, action: flip},
                    ...(["Copy to", "Exchange with"] as const).map((label, index): MenuEntry => ({
                        label, children: () => SlotNames.flatMap((name, to) => to === slot ? [] : [{label: name, action: () => move(slot, to, index === 0)}])
                    }))
                ]), ui.tooltip(element, () => element.ariaLabel ?? name))
            update()
            return row < 3 ? at(element, 15 + number * 23, [0, 45, 23][row], 19, 11) : at(element, 120, number * 15, 19, 11)
        })
        const labels = [["A", 0], ["B", 45]].map(([label, top]) => at(<span className="slot scene">{label}</span>, 4, Number(top), 9, 11))
        const grid: HTMLElement = at(<div className="effects">{layer(137)}{labels}{slots}</div>, x, y, w, h)
        const first = view.sends.getValue() === 0 ? 5 : 13
        return [grid, inPlace("global.fx1_return", `fx${first}.return`), inPlace("global.fx2_return", `fx${first + 1}.return`)]
    }
    const Portion = ["type", ...Array.from({length: 12}, (_, index) => `p${index + 1}`), ...Array.from({length: 12}, (_, index) => `p${index + 1}Options`)]
    const move = (from: int, to: int, keep: boolean): void => {
        const a = `fx${from + 1}`, b = `fx${to + 1}`
        const target = (name: string): string => engine.nameOf(name)
        // the routings go with their effect
        const list = view.routings.getValue()
        const renamed = (routing: typeof list[number]): typeof list => {
            const path = engine.pathOf(routing.target) ?? ""
            const [slot, name] = path.split(".")
            if (!name?.startsWith("p")) {return [routing]}
            if (keep) {return slot === b ? [] : slot === a ? [routing, {...routing, target: target(`${b}.${name}`)}] : [routing]}
            return slot === a ? [{...routing, target: target(`${b}.${name}`)}] : slot === b ? [{...routing, target: target(`${a}.${name}`)}] : [routing]
        }
        context.edit(() => {
            Portion.forEach(name => {
                const source = fields.number(`${a}.${name}`), other = fields.number(`${b}.${name}`), value = other.getValue()
                other.setValue(source.getValue())
                if (!keep) {source.setValue(value)}
            })
            view.write(list.flatMap(renamed), false)
        })
        view.effect.setValue(to)
    }

    const effect = (): Elements => {
        const slot = view.effect.getValue(), base = `fx${slot + 1}`, typePath = `${base}.type`
        const {x, y, w, h} = place("fx.type")
        const words: HTMLElement = <span/>, name: HTMLElement = <span>{SlotNames[slot]}</span>
        const element: HTMLElement = <button className="kind fx-type">{layer(167)}{layer(167, "hover")}{name}{words}</button>
        const type = (): int => controls.valueOf(typePath)
        const select = async (path: string, value: int): Promise<void> => {
            const defaults = await engine.json<ReadonlyArray<readonly [int, number]>>(`defaults ${engine.index(path)} ${value}`)
            shown.preset = ""
            context.edit(() => {
                fields.number(path).setValue(value)
                write(defaults)
                view.write(view.routings.getValue().filter(({target}) => !engine.pathOf(target)?.startsWith(`${base}.p`)), false)
            })
        }
        const shown = {preset: ""}
        valueMenu(element, () => typePath, ([value]) => {select(typePath, value)})
        const rows = place("fx.param_1")
        const sliders = Array.from({length: 12}, (_, index) => slider(rows.x, rows.y + 20 * index, `${base}.p${index + 1}`))
        const heads: HTMLElement = <div className="headlines"/>
        const presetName: HTMLElement = <button className="fx-preset"/>
        const presets = (): ReadonlyArray<{ type: int, name: string, values: Readonly<Record<string, number>> }> => view.library.effects.filter(it => it.type === type())
        const use = (preset: ReturnType<typeof presets>[number]): void => {
            shown.preset = preset.name
            take(base, preset.values, path => /\.p\d/.test(path))
            update()
        }
        const step = (by: int): void => {
            const list = presets()
            if (list.length === 0) {return}
            const now = list.findIndex(({name}) => name === shown.preset)
            use(list[now < 0 ? by > 0 ? 0 : list.length - 1 : (now + by + list.length) % list.length])
        }
        lifecycle.own(ui.menu(presetName, () => presets().map(it => ({label: it.name, checked: it.name === shown.preset, action: () => use(it)}))))
        const label = place("fx.preset.name")
        const impulse = fields.pointer(`${base}.impulse`)
        const file: HTMLElement = <button className="impulse"/>
        const airwindow: HTMLElement = <span/>, chosen: HTMLElement = <button className="kind fx-type">{layer(167)}{layer(167, "hover")}<span>FX</span>{airwindow}</button>
        // the effect chooses the rows of its parameters and the headlines between them
        const update = (): void => {
            words.textContent = controls.nameAt(typePath, type())
            element.ariaLabel = `${SlotNames[slot]}: ${words.textContent}`
            presetName.textContent = shown.preset === "" ? "(none)" : shown.preset
            presetName.ariaLabel = `Effect preset: ${presetName.textContent}`
            presetName.classList.toggle("gone", presets().length === 0)
            file.classList.toggle("gone", type() !== Convolution)
            chosen.classList.toggle("gone", type() !== Airwindows)
            sliders[0].style.visibility = type() === Airwindows ? "hidden" : "visible"
            airwindow.textContent = engine.info(`${base}.p1`)?.text ?? ""
            chosen.ariaLabel = `Airwindows effect: ${airwindow.textContent}`
            chosen.style.top = `${rows.y + 5 + 10 * (engine.info(`${base}.p1`)?.row ?? 0)}px`
            file.textContent = project.audioFile(impulse).mapOr(({name}) => name, "Drop an impulse response")
            sliders.forEach((it, index) => {it.style.top = `${rows.y + 20 * index + 10 * (engine.info(`${base}.p${index + 1}`)?.row ?? 0)}px`})
            engine.json<ReadonlyArray<readonly [string, int]>>(`headlines ${slot}`).then(lines => heads.replaceChildren(...lines.map(([text, row]) =>
                at(<h4>{text}</h4>, rows.x + 5, rows.y + 10 * row - 12, 125, 20))), () => {})
        }
        const parts = Array.from({length: 12}, (_, index) => `${base}.p${index + 1}`)
        lifecycle.ownAll(engine.subscribe(changed => {if (changed.has(typePath) || parts.some(path => changed.has(path))) {update()}}), parameters.number(typePath).subscribe(update),
            engine.follow(typePath, parameters.number(typePath)), project.subscribeAudioFile(impulse, update))
        ui.sampleTarget(impulse, {drop: file, browse: file})
        update()
        // the many effects of Airwindows are a menu in place of the first slider
        lifecycle.own(Events.subscribe(chosen, "click", () => {
            const path = `${base}.p1`
            engine.json<ReadonlyArray<readonly [int, string, string]>>(`menu ${engine.index(path)}`).then(values => {
                const groups = [...new Set(values.map(([, , group]) => group))], now = engine.info(path)?.text
                ui.openMenu(chosen, groups.map(group => ({
                    label: group === "" ? "Effects" : group, children: () => values.filter(it => it[2] === group).map(([value, label]) =>
                        ({label, checked: label === now, action: () => {select(path, value)}}))
                })))
            }, () => {})
        }))
        ui.contextMenu(element, () => [{label: "Reset", action: () => {select(typePath, type())}}])
        return [at(element, x, y, w, h), at(presetName, label.x, label.y, label.w, label.h), jog("fx.preset.prevnext", "effect preset", step), ...sliders, heads, at(chosen, x, rows.y + 5, w, h),
            at(file, rows.x + 6, 548, 80, 14)]
    }

    const sources = (): Elements => {
        const {x, y} = place("controls.modulation.panel")
        const tint = (element: HTMLElement, it: Source, tag: string): void => {
            const selected = view.source.getValue() === tag
            const used = view.uses({...it, tag}) || it.other !== undefined && view.uses({...it, tag: it.other})
            element.className = `at source${selected ? view.armed.getValue() ? " armed" : " selected" : ""}${used ? " used" : ""}${it.y === 0 ? " macro" : ""}`
            element.ariaPressed = String(selected && view.armed.getValue())
        }
        const update: Array<Exec> = []
        const entries = (it: Source, tag: string): ReadonlyArray<MenuEntry> => {
            const list = view.routings.getValue().filter(({source}) => source === tag)
            const index = lfoOf(tag), outputs = tag.startsWith("rand") ? ["Uniform", "Normal"] : index >= 0
                ? controls.valueOf(`${view.scene.getValue()}.${lfoPath(index)}.type`) === 9 ? Array.from({length: 8}, (_, output) => `Output ${output + 1}`) : ["LFO", "Raw Waveform", "Envelope Only"] : []
            return [
                {label: "Modulate", checked: view.source.getValue() === tag && view.armed.getValue(), action: () => {
                    view.source.setValue(tag)
                    view.armed.setValue(!view.armed.getValue())
                }},
                ...outputs.length === 0 ? [] : [{label: "Output", children: () => outputs.map((label, index) => ({
                    label, checked: view.source.getValue() === tag && view.output.getValue() === index, action: () => {
                        view.source.setValue(tag)
                        view.output.setValue(index)
                    }
                }))}],
                ...isDefined(it.other) ? [{label: `Switch to ${sourceOf(it.other)?.name}`, action: () => {
                    const other = it.other === chosen.get(it.tag) ? it.tag : it.other ?? it.tag
                    chosen.set(it.tag, other)
                    view.source.setValue(other)
                    update.forEach(run => run())
                }}] : [],
                ...index < 0 ? [] : [{label: "Copy to", children: () => Array.from({length: 12}, (_, to) => to).filter(to => to !== index).map(to => ({
                    label: sourceOf(lfoTag(to))?.name ?? "", action: () => copy(`${view.scene.getValue()}.${lfoPath(index)}`, `${view.scene.getValue()}.${lfoPath(to)}`)
                }))}],
                ...list.map((routing, index): MenuEntry => ({
                    label: engine.info(engine.pathOf(routing.target) ?? "")?.fullName ?? routing.target, separatorBefore: index === 0, children: () => [
                        {label: "Edit Depth...", action: () => controls.typeDepth(engine.pathOf(routing.target) ?? "", routing, elements.get(it.tag) ?? grid)},
                        {label: routing.muted ? "Unmute" : "Mute", action: () => view.change({...routing, muted: !routing.muted})},
                        {label: "Remove", action: () => view.change({...routing, depth: 0})}
                    ]
                })),
                ...list.length > 1 ? [{label: "Remove All", action: () => view.write(view.routings.getValue().filter(({source}) => source !== tag))}] : []
            ]
        }
        const chosen = new Map(Sources.map(({tag}) => [tag, tag]))
        const elements = new Map<string, HTMLElement>()
        const macro = (it: Source): HTMLElement => Macro({context, view, controls}, it, () => entries(it, it.tag))
        const buttons = Sources.map(it => {
            const isMacro = it.y === 0, index = lfoOf(it.tag)
            const words: HTMLElement = <span/>
            const element: HTMLElement = isMacro ? macro(it) : <button>{words}</button>
            elements.set(it.tag, element)
            if (index >= 0) {
                const arrow = layer(179)
                offset(arrow, 0, -16)
                arrow.classList.add("arrow")
                element.append(arrow)
                lifecycle.own(view.lfo.catchupAndSubscribe(owner => offset(arrow, 0, owner.getValue() === index ? -16 : 0)))
            }
            const refresh = (): void => {
                const tag = chosen.get(it.tag) ?? it.tag
                tint(element, it, tag)
                if (!isMacro) {
                    words.textContent = tag === it.tag ? it.label : Others.find(other => other.tag === tag)?.label ?? it.label
                    element.ariaLabel = sourceOf(tag)?.name ?? it.label
                }
            }
            update.push(refresh)
            if (!isMacro) {
                lifecycle.ownAll(
                    // the arrow shows the LFO, the rest of the button takes it as the source, too
                    Events.subscribe(element, "click", event => {
                        const area = element.getBoundingClientRect()
                        if (index >= 0) {view.lfo.setValue(index)}
                        if (index < 0 || event.clientX - area.left < area.width * 57 / 71) {view.select(chosen.get(it.tag) ?? it.tag)}
                    }),
                    ui.contextMenu(element, () => entries(it, chosen.get(it.tag) ?? it.tag)))
            }
            lifecycle.own(Events.subscribe(element, "pointerenter", () => view.pointed.setValue(chosen.get(it.tag))))
            lifecycle.own(Events.subscribe(element, "pointerleave", () => view.pointed.setValue(undefined)))
            return isMacro ? at(element, 23 + 90 * it.x, 0, 89, 22) : at(element, 23 + 72 * it.x, 8 * it.y, 71, 14)
        })
        const list: HTMLElement = <button className="source list" onclick={() => view.toggle("list")}>{[..."List"].map(char => <span>{char}</span>)}</button>
        list.ariaLabel = "List of all modulations"
        const grid: HTMLElement = at(<div className="sources">{at(list, 1, 0, 20, 70)}{buttons}</div>, x, y, 750, 72)
        const refresh = (): void => update.forEach(run => run())
        lifecycle.ownAll(view.source.subscribe(refresh), view.armed.subscribe(refresh), view.routings.subscribe(refresh), view.scene.subscribe(refresh))
        engine.whenReady(refresh)
        refresh()
        return [grid]
    }
    // the row at the bottom right and the tuning
    const tools = (): Elements => {
        const tune = button("controls.status.tune", "Tuning", () => view.toggle("tuning"), () => fields.string("scale").getValue() !== "" || fields.string("keyboardMapping").getValue() !== "" ? 1 : 0)
        const update = (): void => {(tune as HTMLElement & { update: Exec }).update()}
        lifecycle.ownAll(fields.string("scale").subscribe(update), fields.string("keyboardMapping").subscribe(update))
        const menu = button("controls.surge_menu", "Menu", () => {})
        const flag = (label: string, path: string): MenuEntry => ({label, checked: fields.boolean(path).getValue(), action: () => context.edit(() => fields.boolean(path).setValue(!fields.boolean(path).getValue()))})
        const scene = (): string => view.scene.getValue()
        const window = (label: string, name: string): MenuEntry => ({label, checked: view.layer.getValue() === name, action: () => view.toggle(name)})
        lifecycle.own(ui.menu(menu, () => [
            window("Modulation List", "list"), window("Tuning", "tuning"), window("Filter Analysis", "filter"), window("Waveshaper Analysis", "waveshaper"),
            {label: `Copy Scene ${scene().toUpperCase()} to ${scene() === "a" ? "B" : "A"}`, separatorBefore: true, action: () => copyScene(scene(), scene() === "a" ? "b" : "a")},
            {label: "Sidechain Input", children: () => [...ui.sidechainEntries(fields.pointer("input"))]},
            {...flag("Apply Tuning after Modulation", "tuneAll"), separatorBefore: true}, flag("Correctly Tuned Combination Filter", "combTuning"),
            flag("Sustain Pedal in Mono Modes Allows Note Off Retrigger", "pedalDetached"),
            {label: "Output Limit", children: () => ["Hard Clip at +18 dBFS", "Hard Clip at 0 dBFS"].map((label, index) =>
                ({label, checked: fields.number("hardClip").getValue() === index + 1, action: () => context.edit(() => fields.number("hardClip").setValue(index + 1))}))},
            {label: `Limit of Scene ${scene().toUpperCase()}`, children: () => ["Hard Clip at +18 dBFS", "Hard Clip at 0 dBFS", "Off"].map((label, index) => ({
                label, checked: fields.number(`${scene()}.hardClip`).getValue() === index + 1, action: () => context.edit(() => fields.number(`${scene()}.hardClip`).setValue(index + 1))
            }))}
        ]))
        return [tune, menu]
    }
    const copyScene = (from: string, to: string): void => {
        const list = view.routings.getValue()
        const start = (path: string): boolean => path.startsWith(`${to}.`)
        const kept = list.filter(({target}) => !start(engine.pathOf(target) ?? ""))
        const added = list.flatMap(routing => {
            const path = engine.pathOf(routing.target) ?? ""
            return path.startsWith(`${from}.`) ? [{...routing, target: engine.nameOf(`${to}${path.slice(1)}`)}] : []
        })
        context.edit(() => {
            copy(from, to)
            view.write([...kept, ...added], false)
        })
    }
    return {global, oscillator, scene, lfo, effects, effect, sources, tools}
}

// the button of a macro with its slider
export const Macro = ({context, view, controls}: Pick<Parts, "context" | "view" | "controls">, it: Source, entries: () => ReadonlyArray<MenuEntry>, press: () => void = () => view.select(it.tag)): HTMLElement => {
    const {lifecycle, parameters, fields, ui} = context, {engine} = view
    const base = `macro${it.x + 1}`, value = parameters.number(`${base}.value`), name = fields.string(`${base}.title`), bipolar = fields.boolean(`${base}.bipolar`)
    const label: HTMLElement = <button/>, fill: HTMLElement = <b/>, notch: HTMLElement = <i/>
    const track: HTMLElement = <div className="track">{fill}{notch}</div>
    Object.assign(track.style, {left: "1px", top: "13px", width: "87px", height: "8px"})
    const element: HTMLElement = <div>{label}{controls.bind(track, value, {flyout: false, guide: {horizontal: true, trackLength: 85 * view.zoom.getValue(), ratio: 1.0}})}</div>
    const paint = (): void => {
        const now = value.getControlledUnitValue(), middle = bipolar.getValue() ? 0.5 : 0
        fill.style.left = `${Math.min(now, middle) * 100}%`
        fill.style.width = `${Math.abs(now - middle) * 100}%`
        notch.style.left = `${now * 83}px`
        label.textContent = name.getValue() === "" ? it.label : name.getValue()
        track.ariaValueText = engine.info(`${base}.value`)?.text ?? ""
        track.ariaLabel = label.textContent
    }
    track.role = "slider"
    lifecycle.ownAll(value.subscribe(paint), name.subscribe(paint), bipolar.subscribe(paint), engine.follow(`${base}.value`, value),
        Events.subscribe(label, "click", press),
        ui.contextMenu(label, () => [
            ...entries().map((entry, index) => index === 1 ? {...entry, separatorBefore: true} : entry),
            {label: "Rename...", separatorBefore: true, action: () => {
                ui.floatingInput(label, label.textContent ?? "").then(text => context.edit(() => name.setValue(text)), () => {})
            }},
            {label: "Bipolar", checked: bipolar.getValue(), action: () => context.edit(() => {
                const unit = value.getUnitValue()
                bipolar.setValue(!bipolar.getValue())
                value.setUnitValue(bipolar.getValue() ? (unit + 1) / 2 : Math.max(unit * 2 - 1, 0))
            })}
        ]))
    controls.keys(track, `${base}.value`, () => 0.01)
    controls.read(track, `${base}.value`)
    paint()
    return element
}
