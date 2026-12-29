import {clamp, Func, int, Nullable} from "@opendaw/lib-std"

// The drawings of the original's page. Its colours are the studio's
export const Blue = "hsl(189, 100%, 65%)"
export const Shadow = "hsl(197, 10%, 60%)"
export const Bright = "hsl(197, 5%, 100%)"
export const Edge = "hsla(197, 30%, 80%, 0.08)"

export type Painting = {readonly context: CanvasRenderingContext2D, readonly devicePixelRatio: number, readonly width: number, readonly height: number}

const fraction = (value: number): number => value - Math.floor(value)
const random = (index: int): number => fraction(Math.sin(index * 12.9898 + 78.233) * 43758.5453) * 2.0 - 1.0
const square = (phase: number): number => phase < 0.5 ? 1.0 : -1.0
const steps = (phase: number, count: int): number => 2.0 * Math.floor(count * phase) / (count - 1) - 1.0
const pyramid = (phase: number, count: int): number => {
    let sum = 0.0
    for (let index = 0; index < count - 1; index++) {sum += square(fraction(0.75 + phase + index / (2.0 * (count - 1))))}
    return sum / (count - 1)
}
const sine = (phase: number): number => {
    const centered = 0.5 - phase
    const rough = centered * (8.0 - 16.0 * Math.abs(centered))
    return rough * (0.776 + 0.224 * Math.abs(rough))
}
// a wave from -1 to 1 by its number. Those of the saws are the other way round than their names, as in Helm
export const waveAt = (wave: int, phase: number): number => {
    switch (wave) {
        case 0: return sine(phase)
        case 1: return Math.abs(2.0 - 4.0 * fraction(phase + 0.75)) - 1.0
        case 2: return square(phase)
        case 3: return 1.0 - 2.0 * phase
        case 4: return 2.0 * phase - 1.0
        case 5: return steps(phase, 3)
        case 6: return steps(phase, 4)
        case 7: return steps(phase, 8)
        case 8: return pyramid(phase, 3)
        case 9: return pyramid(phase, 5)
        case 10: return pyramid(phase, 9)
        case 11: return random(Math.floor(phase * 6.0))
        default: {
            const index = Math.floor(phase * 6.0)
            return random(index) + (random(index + 1) - random(index)) * glide(phase * 6.0 - index)
        }
    }
}
// from one random value to the next, along half a cosine
export const glide = (phase: number): number => (1.0 - Math.cos(Math.PI * phase)) * 0.5

const fade = (context: CanvasRenderingContext2D, top: number, bottom: number, hue = "189, 100%, 65%"): CanvasGradient => {
    const gradient = context.createLinearGradient(0.0, top, 0.0, bottom)
    gradient.addColorStop(0.0, `hsla(${hue}, 0.2)`)
    gradient.addColorStop(1.0, `hsla(${hue}, 0.0)`)
    return gradient
}
export const dot = (context: CanvasRenderingContext2D, x: number, y: number, radius: number, color = Blue): void => {
    context.fillStyle = color
    context.beginPath()
    context.arc(x, y, radius, 0.0, Math.PI * 2.0)
    context.fill()
}
export const line = (context: CanvasRenderingContext2D, x0: number, y0: number, x1: number, y1: number): void => {
    context.strokeStyle = Edge
    context.beginPath()
    context.moveTo(x0, y0)
    context.lineTo(x1, y1)
    context.stroke()
}
export const curve = ({context, devicePixelRatio, width, height}: Painting, at: Func<number, number>): Func<number, number> => {
    const toY = (value: number): number => height / 2.0 - value * (height / 2.0 - 3.0 * devicePixelRatio)
    context.lineWidth = 1.0
    line(context, 0.0, height / 2.0, width, height / 2.0)
    context.strokeStyle = Blue
    context.lineWidth = 1.5 * devicePixelRatio
    context.beginPath()
    for (let x = 0; x <= width; x++) {context.lineTo(x, toY(at(x / width)))}
    context.stroke()
    return toY
}

export type Shape = {readonly attack: number, readonly decay: number, readonly sustain: number, readonly release: number}
// the stages as the DSP numbers them (src/envelope.rs)
const [Attack, Decay] = [1, 2]

// the times in the original's units, each as wide as it is long. A dot shows where the newest voice is
export const envelope = ({context, devicePixelRatio, width, height}: Painting, {attack, decay, sustain, release}: Shape,
                         voice: Nullable<{readonly level: number, readonly stage: int}>): void => {
    const inset = 3.0 * devicePixelRatio
    const [a, d, r] = [attack ** 2, decay ** 2, release ** 2]
    const toY = (level: number): number => height - inset - level * (height - 2.0 * inset)
    const total = Math.max(a + d + r, 0.001) * 1.25
    const span = width - 2.0 * inset
    const hold = span * 0.2
    const x0 = inset
    const x1 = x0 + (span - hold) * a / total
    const x2 = x1 + (span - hold) * d / total
    const x3 = x2 + hold
    const x4 = Math.min(width - inset, x3 + (span - hold) * r / total)
    context.beginPath()
    context.moveTo(x0, toY(0.0))
    context.lineTo(x1, toY(1.0))
    for (let step = 1; step <= 16; step++) {context.lineTo(x1 + (x2 - x1) * step / 16.0, toY(sustain + (1.0 - sustain) * (1.0 - step / 16.0) ** 3))}
    context.lineTo(x3, toY(sustain))
    for (let step = 1; step <= 16; step++) {context.lineTo(x3 + (x4 - x3) * step / 16.0, toY(sustain * (1.0 - step / 16.0) ** 3))}
    context.strokeStyle = Blue
    context.lineWidth = 1.5 * devicePixelRatio
    context.stroke()
    context.lineTo(x4, toY(0.0))
    context.closePath()
    context.fillStyle = fade(context, inset, height - inset)
    context.fill()
    if (voice === null || voice.level <= 0.0) {return}
    const {level, stage} = voice
    const position = (): number => {
        if (stage === Attack) {return x0 + (x1 - x0) * level}
        if (stage !== Decay) {return x3 + (x4 - x3) * (1.0 - Math.cbrt(clamp(level / Math.max(sustain, level, 1.0e-6), 0.0, 1.0)))}
        const rest = sustain >= 0.999 ? 0.0 : clamp((level - sustain) / (1.0 - sustain), 0.0, 1.0)
        return rest < 0.01 ? x3 : x1 + (x2 - x1) * (1.0 - Math.cbrt(rest))
    }
    dot(context, position(), toY(level), 2.5 * devicePixelRatio)
}

export type FilterValues = {
    readonly on: boolean, readonly style: int, readonly shelf: int, readonly cutoff: number, readonly resonance: number, readonly blend: number
}

export const filter = ({context, devicePixelRatio, width, height}: Painting, {on, style, shelf, cutoff, resonance, blend}: FilterValues): void => {
    const hz = 440.0 * 2.0 ** ((cutoff - 69.0) / 12.0)
    const q = 2.0 ** (5.0 * clamp(resonance, 0.0, 1.0) - 1.0)
    const gain = 10.0 ** ((48.0 * resonance - 24.0) / 40.0)
    const toY = (decibel: number): number => height - (clamp(decibel, -36.0, 30.0) + 36.0) / 66.0 * height
    const size = (w: number): number => {
        const below = (1.0 - w * w) ** 2 + (w / q) ** 2
        const squared = gain * gain
        if (style === 2) {
            const above = shelf === 0 ? (squared - w * w) ** 2 + (gain * w / q) ** 2
                : shelf === 2 ? (1.0 - squared * w * w) ** 2 + (gain * w / q) ** 2 : (1.0 - w * w) ** 2 + (squared * w / q) ** 2
            return Math.sqrt(above / below)
        }
        // from low pass to band pass to high pass
        const [real, imaginary] = blend <= 1.0 ? [1.0 - blend, blend * w / q] : [-(blend - 1.0) * w * w, (2.0 - blend) * w / q]
        const magnitude = Math.sqrt((real * real + imaginary * imaginary) / below)
        return style === 1 ? magnitude * magnitude : magnitude
    }
    context.lineWidth = 1.0
    line(context, 0.0, toY(0.0), width, toY(0.0))
    for (const frequency of [100.0, 1000.0, 10000.0]) {
        const x = Math.log(frequency / 20.0) / Math.log(1000.0) * width
        line(context, x, 0.0, x, height)
    }
    context.strokeStyle = on ? Blue : Shadow
    context.lineWidth = 1.5 * devicePixelRatio
    context.beginPath()
    for (let x = 0; x <= width; x++) {context.lineTo(x, toY(on ? 20.0 * Math.log10(Math.max(size(20.0 * 1000.0 ** (x / width) / hz), 1.0e-6)) : 0.0))}
    context.stroke()
    context.lineTo(width, height)
    context.lineTo(0.0, height)
    context.closePath()
    context.fillStyle = fade(context, 0.0, height, on ? undefined : "197, 10%, 60%")
    context.fill()
}

// the studio's meter: from -48 to 9 dB, green to -12, yellow to 0, red above. The highest level stays for two seconds
export const Meter = () => {
    const toX = (decibel: number): number => clamp((decibel + 48.0) / 57.0, 0.0, 1.0)
    const Fall = 0.75
    let [level, held, since] = [Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY, 0]
    return {
        take: (peak: number): void => {level = Math.max(level, peak > 0.0 ? 20.0 * Math.log10(peak) : Number.NEGATIVE_INFINITY)},
        isStill: (): boolean => level < -48.0 && held < -48.0,
        paint: ({context, devicePixelRatio, width, height}: Painting): void => {
            const now = Date.now()
            const bar = (size: number): void => {
                context.beginPath()
                context.roundRect(0.0, 0.0, size, height, 3.0 * devicePixelRatio)
                context.fill()
            }
            const gradient = context.createLinearGradient(0.0, 0.0, width, 0.0)
            gradient.addColorStop(toX(-12.0), "hsl(150, 77%, 69%)")
            gradient.addColorStop(toX(-12.0), "hsl(60, 100%, 84%)")
            gradient.addColorStop(toX(0.0), "hsl(60, 100%, 84%)")
            gradient.addColorStop(toX(0.0), "hsl(354, 100%, 65%)")
            context.fillStyle = gradient
            context.globalAlpha = 0.08
            bar(width)
            context.globalAlpha = 1.0
            const current = Number.isFinite(level) ? level : -48.0
            if (toX(current) > 0.0) {bar(width * toX(current))}
            if (held <= current) {[held, since] = [current, now]} else if (now - since >= 2000) {held -= Fall}
            const x = Math.ceil(width * toX(held))
            if (x > 0) {context.fillRect(x, 0.0, 1.0, height)}
            level -= Fall
        }
    }
}
