import type {int} from "@opendaw/lib-std"
import {Module} from "./model"

/** x and y from 0 to 1, y upwards */
export type Shape = ReadonlyArray<readonly [number, number]>

const TAU = Math.PI * 2
const sampled = (count: int, func: (x: number) => number): Shape => Array.from({length: count + 1}, (_, index) => [index / count, func(index / count)])
const steps = (levels: ReadonlyArray<number>): Shape => levels.flatMap((level, index): Shape => [[index / levels.length, level], [(index + 1) / levels.length, level]])
// the same picture each time
const chance = (index: int): number => {
    const value = Math.sin(index * 127.1 + 11.7) * 43758.5453
    return value - Math.floor(value)
}

export namespace Shapes {
    /** the four waves, `periods` of them */
    export const wave = (index: int, periods: int, phase: number = 0, width: number = 0.5, depth: number = 1): Shape => {
        const at = (x: number): number => {
            const place = x * periods + phase
            const turn = place - Math.floor(place)
            if (index === 0) {return Math.sin(turn * TAU)}
            if (index === 1) {return 1 - Math.abs((turn + 0.25) % 1 - 0.5) * 4}
            if (index === 2) {return turn * 2 - 1}
            return turn < width ? 1 : -1
        }
        return sampled(160, x => 0.5 + 0.5 * depth * at(x * 0.9999))
    }

    /** the height of a shape at `x` */
    export const heightAt = (shape: Shape, x: number): number => {
        const index = shape.findIndex(([right]) => right >= x)
        if (index <= 0) {return shape.at(index)?.[1] ?? 0}
        const [[left, from], [right, to]] = [shape[index - 1], shape[index]]
        return right === left ? to : from + (to - from) * (x - left) / (right - left)
    }

    // each stage takes room by its length, long ones are pressed together
    const room = (time: number): number => 0.04 + 0.26 * Math.log10(1 + time / 20) / Math.log10(501)

    /** where an envelope is in its picture: `stage` is 2 in the attack, 1 while the gate is open, 0 in the release */
    export const envelopeAt = ({values: {attack, decay, sustain, release}}: Module, level: number, stage: number): number => {
        const [rise, fall, end] = [attack, decay, release].map(room)
        // how far a curve has come that falls to a hundred and fiftieth of its way
        const passed = (rest: number): number => rest <= 0 ? 1 : Math.min(1, Math.max(0, -Math.log(rest) / 5))
        if (stage >= 2) {return rise * Math.min(1, level)}
        // a key that goes up early leaves the envelope above its sustain
        if (stage >= 1 || level > sustain) {return rise + fall * passed((level - sustain) / Math.max(1e-3, 1 - sustain))}
        return 1 - end + end * passed(level / Math.max(1e-3, sustain))
    }

    export const envelope = (attack: number, decay: number, sustain: number, release: number): Shape => {
        const [rise, fall, end] = [attack, decay, release].map(room)
        const curve = (from: number, to: number, start: number, length: number): Shape =>
            sampled(24, x => x).map(([x]) => [start + x * length, to + (from - to) * Math.exp(-5 * x)])
        const last = 1 - end
        return [[0, 0], [rise, 1], ...curve(1, sustain, rise, fall), [last, sustain], ...curve(sustain, 0, last, end)]
    }

    /** the response from 20 Hz to 20 kHz, -48 to +24 dB */
    export const filter = (cutoff: number, resonance: number, mode: int, steep: boolean): Shape => {
        const stage = (w: number, k: number): number => {
            const [real, imaginary] = [1 - w * w, k * w]
            const top = mode === 0 ? 1 : mode === 1 ? w : mode === 2 ? w * w : Math.abs(real)
            return top / Math.sqrt(real * real + imaginary * imaginary + 1e-9)
        }
        return sampled(120, x => {
            const w = 20 * 1000 ** x / cutoff
            const gain = stage(w, Math.max(0.03, 2 - 2.04 * resonance)) * (steep ? stage(w, 1.414) : 1)
            return Math.min(1, Math.max(0, (20 * Math.log10(gain + 1e-6) + 48) / 72))
        })
    }

    const shaper = (shape: int, drive: number): Shape => sampled(160, x => {
        const value = Math.sin(x * TAU * 2) * 10 ** (drive / 20)
        return 0.5 + 0.5 * (shape === 0 ? Math.tanh(value) : shape === 1 ? Math.max(-1, Math.min(1, value)) : Math.sin(value * TAU / 4))
    })

    const supersaw = (detune: number, mix: number): Shape => sampled(200, x => 0.5 + [0, -0.11, -0.063, -0.02, 0.02, 0.062, 0.107].reduce((sum, spread, index) => {
        const place = x * 3 * (1 + spread * detune * detune * 6) + chance(index) * mix
        return sum + (place - Math.floor(place) - 0.5) * (index === 0 ? 1 - 0.6 * mix : mix * 0.5)
    }, 0) * 0.55)

    const noise = (pink: boolean): Shape => {
        const state = {value: 0}
        return sampled(80, x => {
            const white = chance(Math.round(x * 80)) - 0.5
            state.value = state.value * 0.8 + white * 0.6
            return 0.5 + (pink ? state.value * 0.8 : white)
        })
    }

    /** what a module does as a picture, none for those without one */
    export const of = ({spec: {kind: {name}}, values}: Module): Shape => {
        switch (name) {
            case "Oscillator": return wave(2, 2)
            case "Supersaw": return supersaw(values.detune, values.mix)
            case "Noise": return noise(values.pink > 0)
            case "Envelope": return envelope(values.attack, values.decay, values.sustain, values.release)
            case "Lfo": return wave(values.wave, 2, values.phase / 360, 0.5, values.depth)
            case "SampleHold": return steps([0.3, 0.8, 0.15, 0.6, 0.95, 0.4])
            case "Filter": return filter(values.cutoff, values.resonance, values.mode, values.steep > 0)
            case "Shaper": return shaper(values.shape, values.drive)
            case "Quantize": return steps([0, 0.2, 0.4, 0.6, 0.8, 1])
            case "Glide": return [[0, 0.2], [0.25, 0.2], ...sampled(24, x => x).map(([x]): readonly [number, number] => [0.25 + x * 0.75, 0.2 + 0.6 * (1 - Math.exp(-5 * x))])]
            case "Scope": return wave(2, 2, 0, 0.5, 0.7)
            default: return []
        }
    }

    export const isFilled = ({spec: {kind: {name}}}: Module): boolean => name === "Envelope" || name === "Filter"
}
