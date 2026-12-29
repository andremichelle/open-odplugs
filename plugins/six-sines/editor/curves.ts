import {clamp, int} from "@opendaw/lib-std"

// What the displays draw, x and phases from 0 to 1. The DSP has the same in src/waves.rs, src/operator.rs and src/lfo.rs.

const Tau = Math.PI * 2.0
const NoiseToPhase = 0.33
const fraction = (value: number): number => value - Math.floor(value)
const bump = (x: number, times: number): number => 0.5 * (1.0 - Math.cos(times * Tau * x))
const spike = (x: number, times: number): number => 1.0 - Math.abs(Math.cos(times * Math.PI * x))
const blackmanHarris = (x: number): number =>
    0.35875 - 0.48829 * Math.cos(Tau * x) + 0.14128 * Math.cos(2.0 * Tau * x) - 0.01168 * Math.cos(3.0 * Tau * x) + 0.00196 * Math.cos(4.0 * Tau * x)
const tukey = (x: number): number => {
    const edge = Math.min(x, 1.0 - x)
    return edge < 0.075 ? 0.5 * (1.0 - Math.cos(Tau * edge / 0.15)) : 1.0
}
const sawish = (x: number): number => {
    const blend = Math.sin(Math.PI * (32.0 * Math.pow(x - 0.5, 6.0) + 0.5))
    const curve = Math.sin(3.0 * Tau * x)
    return -(curve + blend * (1.0 - 2.0 * x - curve))
}
const squarish = (x: number): number => {
    if (x <= 1.0 / 32.0 || x > 31.0 / 32.0) {return Math.sin(8.0 * Tau * x)}
    if (x <= 15.0 / 32.0) {return 1.0}
    return x < 17.0 / 32.0 ? -Math.sin(8.0 * Tau * x) : -1.0
}

export const waveAt = (wave: int, phase: number): number => {
    const x = fraction(phase)
    const first = x < 0.5
    const sign = x < 0.25 ? 1.0 : -1.0
    switch (wave) {
        case 1: return Math.pow(Math.sin(Tau * x), 5.0)
        case 2: return squarish(x)
        case 3: return sawish(x)
        case 4: return 1.0 - 4.0 * Math.abs(fraction(x + 0.25) - 0.5)
        case 5: return Math.sin(Tau * Math.pow(2.0 * x - 1.0, 3.0))
        case 6: return bump(x, 2.0) * (first ? 1.0 : -1.0)
        case 7: return first ? Math.sin(Tau * x) : 0.0
        case 8: return first ? bump(x, 2.0) : 0.0
        case 9: return first ? Math.sin(2.0 * Tau * x) : 0.0
        case 10: return first ? bump(x, 4.0) * sign : 0.0
        case 11: return first ? Math.abs(Math.sin(2.0 * Tau * x)) : 0.0
        case 12: return first ? bump(x, 4.0) : 0.0
        case 13: return spike(x, 2.0) * (first ? 1.0 : -1.0)
        case 14: return first ? spike(x, 2.0) : 0.0
        case 15: return first ? spike(x, 4.0) * sign : 0.0
        case 16: return first ? spike(x, 4.0) : 0.0
        case 17: return bump(x, 1.0)
        case 18: return blackmanHarris(x)
        case 19: return first ? blackmanHarris(2.0 * x) : 0.0
        case 20: return tukey(x)
        default: return Math.sin(Tau * x)
    }
}

export const mapPhase = (shape: int, phase: number, amount: number): number => {
    const x = fraction(phase)
    const m = clamp(amount, 0.03, 0.97)
    const rest = 1.0 - m
    switch (shape) {
        case 0: {
            const knee = 0.5 * rest
            return x < knee ? x * 0.5 / knee : 0.5 + (x - knee) * 0.5 / (1.0 - knee)
        }
        case 1: return Math.min(x / rest, 1.0)
        case 2: return x < m ? 0.25 : 0.25 + (x - m) / rest
        case 3: {
            if (x < 0.5 * rest) {return x / rest}
            if (x < 0.5) {return 0.5}
            return x < 1.0 - 0.5 * m ? 0.5 + (x - 0.5) / rest : 1.0
        }
        case 4: {
            const hold = 0.5 * m
            if (x < hold) {return 0.25}
            if (x < 0.5) {return 0.25 + (x - hold) / rest}
            return x < 0.5 + hold ? 0.75 : 0.75 + (x - 0.5 - hold) / rest
        }
        default: {
            const steep = 0.25 * rest
            if (x < steep) {return x / rest}
            return x < 1.0 - steep ? 0.25 + (x - steep) / (1.0 + m) : 0.75 + (x - 1.0 + steep) / rest
        }
    }
}

export const windowAt = (window: int, phase: number): number => {
    const x = fraction(phase)
    switch (window) {
        case 0: return 1.0 - x
        case 1: return 1.0 - Math.abs(2.0 * x - 1.0)
        case 2: return x < 0.5 ? 1.0 : 2.0 * (1.0 - x)
        case 3: return clamp(4.0 * Math.min(x, 1.0 - x), 0.0, 1.0)
        case 4: return bump(x, 1.0)
        case 5: return blackmanHarris(x)
        default: return tukey(x)
    }
}

// a noise that looks the same each time it is drawn
export const noiseOf = (type: int, color: number, count: int): ReadonlyArray<number> => {
    let seed = 0x2f6e2b1
    const white = (): number => {
        seed = Math.imul(seed ^ seed >>> 15, seed | 1)
        seed ^= seed + Math.imul(seed ^ seed >>> 7, seed | 61)
        seed = seed + 0x6d2b79f5 | 0
        return ((seed ^ seed >>> 14) >>> 0) / 2147483648.0 - 1.0
    }
    const hold = 1 + Math.round((1.0 - color) * 10.0)
    const octaves = Array.from({length: 6}, white)
    let slow = 0.0
    let chip = 1.0
    return Array.from({length: count}, (_, index) => {
        const next = white()
        slow += (next - slow) * 0.15
        if (index % hold === 0) {chip = next < 0.0 ? -1.0 : 1.0}
        octaves.forEach((_, octave) => {if (index % (1 << octave) === 0) {octaves[octave] = white()}})
        switch (type) {
            case 0: return next
            case 1: return octaves.reduce((sum, value) => sum + value, next) / 12.0
            case 2: return color < 0.5 ? next + (slow * 2.5 - next) * (1.0 - 2.0 * color) : next - slow * (2.0 * color - 1.0)
            default: return chip
        }
    })
}

export const noisy = (mode: int, wave: (phase: number) => number, x: number, noise: number, amount: number): number => {
    switch (mode) {
        case 0: return wave(x + amount * noise * NoiseToPhase)
        case 1: return wave(x) + amount * noise
        case 2: return wave(x) + (noise - wave(x)) * amount
        case 3: return wave(x) * (1.0 + amount * noise)
        default: return (wave(x) + 1.0) * (1.0 + amount * noise) - 1.0
    }
}

// between steps: `smooth` from -1, spikes, over 0, steps, to 1, curves
export const stepAt = (steps: ReadonlyArray<number>, place: number, smooth: number): number => {
    const index = Math.floor(place)
    const phase = place - index
    const [last, now, next] = [-1, 0, 1].map(offset => steps[(index + offset + steps.length) % steps.length])
    if (smooth > 0.5) {
        const line = phase > 0.5 ? now + (phase - 0.5) * (next - now) : last + (phase + 0.5) * (now - last)
        const square = phase * phase
        const curve = 0.5 * (next * square + now * (2.0 * phase - 2.0 * square + 1.0) + last * (square - 2.0 * phase + 1.0))
        return (2.0 - 2.0 * smooth) * line + (2.0 * smooth - 1.0) * curve
    }
    if (smooth > -0.0001) {
        const [at, early, late] = phase > 0.5 ? [phase - 1.0, now, next] : [phase, last, now]
        return late + clamp(0.5 - at / (2.0 * smooth + 0.00001), 0.0, 1.0) * (early - late)
    }
    if (smooth > -0.5) {return now * clamp((1.0 - phase) / (0.00001 - 2.0 * smooth), 0.0, 1.0)}
    return now * (1.0 - clamp(phase / (2.0 + 2.0 * smooth + 0.00001), 0.0, 1.0))
}
