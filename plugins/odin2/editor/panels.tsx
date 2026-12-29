import {createElement} from "@opendaw/lib-jsx"
import {int} from "@opendaw/lib-std"
import type {Controls, Entry, Knob} from "./controls"
import {drawField, Drawings, pad} from "./draws"
import {ChipWaves, Filter, Filters, labelOf, Named, Oscillator, Oscillators, OtherWaves, Sine, Vowels, waveName, Waves, Wavetables} from "./names"
import {at, place} from "./skin"

const idsOf = (table: ReadonlyArray<Named>): ReadonlyArray<int> => table.flatMap(entry => entry === null ? [] : [entry[0]])
const WaveIds = idsOf([Sine, ...[...Waves, ...OtherWaves].flatMap(([, entries]) => entries)])
const PositionSources: ReadonlyArray<Named> = [[1, "Mod Env"], [10, "LFO 1"]]
const Ratios = Array.from({length: 16}, (_, index) => index + 1)

// The coloured panels: what an oscillator and a filter show follows from their kind
export const Panels = (controls: Controls) => {
    const {read, watch, watchSwitch, label, knob, toggle, choice, entriesOf, dropdown, stepper} = controls

    // shows what `build` returns for the value of a field, each is built once
    const changing = (name: string, build: (value: int) => ReadonlyArray<HTMLElement>): HTMLElement => {
        const element: HTMLElement = <div className="area"/>
        const built = new Map<int, ReadonlyArray<HTMLElement>>()
        watch([name], () => {
            const kind = read(name)
            const content = built.get(kind) ?? build(kind)
            built.set(kind, content)
            element.replaceChildren(...content)
        })
        return element
    }
    // a panel with the picture of its kind, none where it is empty
    const panel = (place_: string, className: string, type: string, none: int, picture: string, menu: ReadonlyArray<Named>, drop: string, content: ReadonlyArray<HTMLElement>): HTMLElement => {
        const [left, top] = at(place_)
        const button = controls.button(at(drop, -left, -top), "dropdown_5x2")
        button.classList.add("title")
        controls.context.lifecycle.own(controls.context.ui.menu(button, () => entriesOf(menu, type)))
        const element: HTMLElement = place(<section>{content}{button}</section>, at(place_))
        watch([type], () => element.className = `${className} ${read(type) === none ? "empty" : `i-${picture}${read(type)}`}`)
        return element
    }
    const wave = (bounds: string, name: string): HTMLElement => stepper(at(bounds), "24x4_R", name, WaveIds, waveName, () => waveEntries(name, true))
    const waveEntries = (name: string, sine: boolean): ReadonlyArray<Entry> => {
        const group = ([label, entries]: readonly [string, ReadonlyArray<Named>], separatorBefore: boolean): Entry =>
            ({label, separatorBefore, checked: entries.some(entry => entry !== null && entry[0] === read(name)), children: () => entriesOf(entries, name)})
        return [
            ...(sine ? entriesOf([Sine], name) : []),
            {label: "Wavetables", children: () => Waves.map(entry => group(entry, false))},
            ...OtherWaves.map((entry, index) => group(entry, index === 0))
        ]
    }
    const list = (bounds: string, name: string, table: ReadonlyArray<Named>): HTMLElement =>
        stepper(at(bounds), "24x4_R", name, idsOf(table), value => labelOf(table, value), () => entriesOf(table, name))

    const oscillatorBody = (name: string, kind: int): ReadonlyArray<HTMLElement> => {
        const own = (field: string): string => `${name}.${field}`
        const big = (bounds: string, field: string, count?: int): HTMLElement => knob(at(bounds), own(field), "8x8_a", count)
        const middle = (bounds: string, field: string): HTMLElement => knob(at(bounds), own(field), "5x5_a")
        const text = (bounds: string, content: string, className?: string): HTMLElement => label(at(bounds), content, className)
        switch (kind) {
            case Oscillator.Analog: return [
                big("OscPW", "pulseWidth", 0), text("Osc_pw_label", "PW"), big("OscDrift", "drift"), text("Osc_drift_label", "Drift"),
                ...(["Saw", "Pulse", "Triangle", "Sine"] as const).map((wave, value) => choice(at(`Osc${wave}LED`), own("wave"), value, "9x4", ["Saw", "PWM", "Tri", "Sine"][value]))
            ]
            case Oscillator.Wavetable: return [
                big("OscPos", "position"), text("OscWtPosLabel", "WT-Position"), big("OscPosMod", "positionMod"), text("OscWtAmountLabel", "Amount"),
                text("OscWtSelectLabel", "Wavetable"), list("OscWaveWT", own("wavetable"), Wavetables),
                text("OscWtModLabel", "Modulation"), list("OscModSource", own("positionSource"), PositionSources)
            ]
            case Oscillator.Multi: return [
                middle("OscSpread", "spread"), text("OscDetuneSpreadLabel", "WT-Spread"), middle("OscPositionMulti", "multiPosition"), text("OscDetunePosLabel", "WT-Position"),
                big("OscDetune", "detune"), text("OscDetuneLabel", "Detune"), text("OscDetuneWtLabel", "Wavetable"), list("OscWaveMulti", own("wavetable"), Wavetables)
            ]
            case Oscillator.Vector: return [
                pad(controls, at("OscXy"), own("x"), own("y"), true), // the original has these two titles the wrong way round
                middle("OscXyX", "x"), text("OscVecYLabel", "X"), middle("OscXyY", "y"), text("OscVecXLabel", "Y"),
                ...["A", "B", "C", "D"].flatMap(corner => [
                    text(`OscVec${corner}Label`, corner),
                    dropdown(at(`OscVec${corner}`), "14x4", [own(`vector${corner}`)], () => waveName(read(own(`vector${corner}`))), () => waveEntries(own(`vector${corner}`), false))
                ])
            ]
            case Oscillator.Chiptune: {
                const steps: HTMLElement = (
                    <div className="group">
                        {text("ChipStepLabel", "Steps:")}{text("Chip1Label", "1")}{text("Chip2Label", "2")}
                        {[1, 2].map(step => knob(at(`OscStep${step}`), own(`step${step}`), "4x4_a"))}
                        {toggle(at("OscStep", -0.5), own("step3On"), "7x4", "3")}
                        {big("OscSpeed", "arpSpeed")}{text("ChipSpeedLabel", "Speed")}
                    </div>
                )
                const third: HTMLElement = <div className="group">{knob(at("OscStep3"), own("step3"), "4x4_a")}</div>
                const [arpOn, thirdOn] = [own("arpOn"), own("step3On")]
                const update = (): void => {
                    steps.classList.toggle("dim", !controls.isOn(arpOn))
                    third.classList.toggle("dim", !controls.isOn(arpOn) || !controls.isOn(thirdOn))
                }
                watchSwitch(arpOn, update)
                watchSwitch(thirdOn, update)
                return [
                    toggle(at("OscArpeggiator"), arpOn, "4x4_power"), text("ChipArpLabel", "ARPEGGIATOR"), steps, third,
                    list("ChipWave", own("chipWave"), ChipWaves), toggle(at("OscNoise"), own("chipNoise"), "7x4", "Noise")
                ]
            }
            case Oscillator.Fm:
            case Oscillator.Pm: {
                const isFm = kind === Oscillator.Fm
                const ratio = (bounds: string, field: string): HTMLElement => stepper(at(bounds), "12x4_R", own(field), Ratios, String)
                return [
                    text("CarrierLabel", "Carrier"), wave("CarrWave", own("carrierWave")), ratio("OscCarrRatio", "carrierRatio"),
                    text("ModulatorLabel", "Modulator"), wave("ModWave", own("modulatorWave")), ratio("OscModRatio", "modulatorRatio"),
                    big("OscFM", "fm"), text("FmLabel", isFm ? "FM" : "PM"),
                    ...(isFm ? [toggle(at("OscFmExp"), own("fmExponential"), "exp"), text("FmExpLabel", "Exponential", "left"), text("FmLinLabel", "Linear", "left")] : [])
                ]
            }
            case Oscillator.Noise: return [big("OscHP", "highpass"), text("NoiseHpLabel", "HighPass"), big("OscLP", "lowpass"), text("NoiseLpLabel", "LowPass")]
            case Oscillator.Wavedraw: return [drawField(controls, name, Drawings.wave)]
            case Oscillator.Chipdraw: return [drawField(controls, name, Drawings.chip)]
            case Oscillator.Specdraw: return [drawField(controls, name, Drawings.spectrum)]
            default: return []
        }
    }
    const oscillator = (index: int): HTMLElement => {
        const name = `osc${index}`
        const own = (field: string): string => `${name}.${field}`
        const pitch = [["Oct", "octave", 9], ["Semi", "semitone", 13], ["Fine", "fine", 19]] as const
        return panel(`Osc${index}`, "oscillator", own("type"), Oscillator.None, "osc", Oscillators, `Osc${index}DD`, [changing(own("type"), kind => kind === Oscillator.None ? [] : [
            ...oscillatorBody(name, kind),
            knob(at("OscVol"), own("volume"), "5x5_a"), label(at("Osc_vol_label"), "Vol"),
            ...(kind === Oscillator.Noise ? [] : [
                ...pitch.flatMap(([title, field, count]) => [knob(at(`Osc${title}`), own(field), "4x4_a", count), label(at(`Osc_${title.toLowerCase()}_label`), title)]),
                toggle(at("OscReset"), own("reset"), "7x4", "Reset"),
                ...(index === 1 || kind === Oscillator.Multi || kind === Oscillator.Fm || kind === Oscillator.Pm ? [] : [toggle(at("OscSync"), own("sync"), "7x4", "Sync")])
            ])
        ])])
    }

    const filterBody = (name: string, kind: int): ReadonlyArray<HTMLElement> => {
        const turn = (bounds: string, field: string, kind: Knob, title: string, below = bounds): ReadonlyArray<HTMLElement> =>
            [knob(at(bounds), `${name}.${field}`, kind), label(at(`${below}Label`), title)]
        const vowel = (bounds: string, field: string, image: string): HTMLElement =>
            stepper(at(bounds), image, `${name}.${field}`, Vowels.map((_, value) => value), value => Vowels[value])
        const plain = [...turn("FilRes", "resonance", "5x5_a", "Resonance"), ...turn("FilFreq", "frequency", "8x8_a", "Frequency")]
        switch (kind) {
            case Filter.Bypass: return []
            case Filter.Sem: return [...plain, ...turn("FilSemTransition", "transition", "5x5_a", "Notch", "FilSemNotch"), label(at("FilSemLpLabel"), "LP"), label(at("FilSemHpLabel"), "HP")]
            case Filter.Comb: return [
                ...turn("FilResComb", "resonance", "8x8_a", "Resonance"), ...turn("FilFreqComb", "frequency", "8x8_a", "Frequency"),
                switchOf(at("FilCombPlusMinus"), `${name}.polarity`)
            ]
            case Filter.Formant: return [
                label(at("FilVowel1Label"), "Vowel 1"), vowel("FilVowelLeft", "vowelLeft", "8x4_L"), ...turn("FilFormantTransition", "vowels", "8x8_a", "Transition"),
                label(at("FilVowel2Label"), "Vowel 2"), vowel("FilVowelRight", "vowelRight", "8x4_R")
            ]
            case Filter.Ring: return [...turn("FilRingModAmount", "ringAmount", "8x8_a", "Amount"), ...turn("FilFreqComb", "frequency", "8x8_a", "Frequency")]
            default: return [...plain, ...turn("FilSaturation", "saturation", "5x5_a", "Saturation")]
        }
    }
    // minus or plus, 1 is minus
    const switchOf = (bounds: ReturnType<typeof at>, name: string): HTMLElement => {
        const element = controls.press(bounds, "comb", () => controls.write(name, 1 - read(name)))
        watch([name], () => element.classList.toggle("on", read(name) === 0))
        return element
    }
    const filter = (index: int): HTMLElement => {
        const name = `filter${index}`
        const [left, top] = at(`Fil${index}`)
        const input = (bounds: string, field: string, text: string): HTMLElement => toggle(at(bounds, -left, -top), `${name}.${field}`, "5x5", text)
        // the third has no choice, it follows both others
        const inputs = index === 3 ? [] : [1, 2, 3].map(osc => input(`Fil${index === 1 ? "Left" : "Right"}${osc}`, `osc${osc}`, String(osc)))
        const small = [["Vel", "velocity"], ["Env", "envelope"], ["Kbd", "keyboard"], ["Gain", "gain"]] as const
        return panel(`Fil${index}`, "filter", `${name}.type`, Filter.Bypass, "filter", Filters, `Fil${index}DD`, [
            changing(`${name}.type`, kind => kind === Filter.Bypass ? [] : [
                ...small.filter(([title]) => title !== "Kbd" || kind !== Filter.Formant)
                    .flatMap(([title, field]) => [knob(at(`Fil${title}`), `${name}.${field}`, "4x4_a"), label(at(`Fil${title}Label`), title)]),
                ...filterBody(name, kind)
            ]),
            ...inputs, ...(index === 2 ? [input("FilRightF1", "filter1", "F1")] : [])
        ])
    }
    return {oscillator, filter}
}
