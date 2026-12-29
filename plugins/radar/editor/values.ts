import {clamp, unitValue} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"

// How the knobs of Radar move: from 0 to 1 bent by an exponent, and rounded to a step
type Curve = {readonly min: number, readonly max: number, readonly bend: number, readonly step: number}
const Curves: Readonly<Record<string, Curve>> = {
    bars: {min: 1.0, max: 16.0, bend: 1.0, step: 1.0},
    grain: {min: 5.0, max: 250.0, bend: 0.4, step: 0.0},
    pitch: {min: -24.0, max: 24.0, bend: 1.0, step: 0.01},
    attack: {min: 0.0, max: 1000.0, bend: 0.3, step: 0.0},
    release: {min: 1.0, max: 2000.0, bend: 0.3, step: 0.0},
    volume: {min: -48.0, max: 6.0, bend: 2.0, step: 0.0}
}
const Defaults: Readonly<Record<string, number>> = {bars: 2.0, grain: 30.0, pitch: 0.0, attack: 2.0, release: 40.0, volume: 0.0}

export type Knob = {
    readonly parameter: PluginEditorContext.Parameter<number>
    readonly isBipolar: boolean
    value(): number
    unit(): unitValue
    /** the value of a place on the knob */
    valueAt(unit: unitValue): number
    /** the smallest step of the value, 0 without one */
    readonly step: number
    set(value: number, mark: boolean): void
    reset(): void
}

export const knobOf = (context: PluginEditorContext, name: string): Knob => {
    const {min, max, bend, step} = Curves[name]
    const parameter = context.parameters.number(name)
    const value = (): number => parameter.getControlledValue()
    // the shortest attack is 0.1 ms, the knob ends at 0
    const set = (value: number, mark: boolean): void => {
        const next = clamp(step === 0.0 ? value : Math.round(value / step) * step, name === "attack" ? 0.1 : min, max)
        if (next !== parameter.getValue()) {context.edit(() => parameter.setValue(next), mark)}
    }
    return {
        parameter, step, value, set, isBipolar: name === "pitch",
        unit: () => clamp((value() - min) / (max - min), 0.0, 1.0) ** bend,
        valueAt: unit => min + clamp(unit, 0.0, 1.0) ** (1.0 / bend) * (max - min),
        reset: () => set(Defaults[name], true)
    }
}

const Minus = "\u2212"
export type Format = (value: number) => string
// as Radar's window writes them
export const WindowTexts: Readonly<Record<string, Format>> = {
    bars: value => `${Math.round(value)} ${Math.round(value) === 1 ? "bar" : "bars"}`,
    grain: value => milliseconds(value), attack: value => milliseconds(value), release: value => milliseconds(value),
    pitch: value => `${value < -0.005 ? Minus : value > 0.005 ? "+" : ""}${Math.abs(value).toFixed(2)} st`,
    volume: value => value <= -47.9 ? `${Minus}\u221e` : `${value < -0.05 ? Minus : ""}${Math.abs(value).toFixed(1)} dB`
}
// as its device panel writes them
export const PanelTexts: Readonly<Record<string, Format>> = {
    bars: WindowTexts.bars,
    grain: value => `${value < 10.0 ? value.toFixed(1) : Math.round(value)} ms`,
    pitch: value => `${value.toFixed(2)} st`,
    volume: value => `${value.toFixed(1)} dB`
}
const milliseconds: Format = value =>
    value < 10.0 ? `${value.toFixed(1)} ms` : value < 1000.0 ? `${Math.round(value)} ms` : `${(value / 1000.0).toFixed(2)} s`
