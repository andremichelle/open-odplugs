import {int} from "@opendaw/lib-std"

type Text = (value: number) => readonly [number: string, unit: string]
export type Entry = {
    readonly name: string, readonly label: string, readonly text: Text
    /** what a double click sets */
    readonly initial: number
    /** the steps from the first to the last choice, 0 for a value without steps */
    readonly steps: int
}

const percent: Text = value => [`${Math.round(value * 100.0)}`, "%"]
const time: Text = value => value >= 1000.0 ? [(value / 1000.0).toFixed(2), "s"] : [value < 10.0 ? value.toFixed(1) : `${Math.round(value)}`, "ms"]
const signed = (digits: int, unit: string): Text => value => [`${value > 0.0 ? "+" : ""}${value.toFixed(digits)}`, unit]
const plain = (digits: int, unit: string): Text => value => [value.toFixed(digits), unit]
const choice = (texts: ReadonlyArray<string>): Text => value => [texts[Math.round(value)], ""]
const frequency: Text = value => value >= 1000.0 ? [(value / 1000.0).toFixed(value >= 10000.0 ? 1 : 2), "kHz"] : [`${Math.round(value)}`, "Hz"]
const density: Text = value => [value < 10.0 ? value.toFixed(1) : `${Math.round(value)}`, "/s"]
const rate: Text = value => [value < 1.0 ? value.toFixed(2) : value.toFixed(1), "Hz"]
const shape: Text = value => [["Gauss", "Hann", "Tri", "Perc", "Swell"][Math.round(value * 4.0)], ""]
const wave = choice(["Sin", "Tri", "Saw", "Sqr", "S&H"])

const entry = (name: string, label: string, text: Text, initial: number, steps: int = 0): Entry => ({name, label, text, initial, steps})

// The tabs of Xenon's page with their values
export const Sections: ReadonlyArray<{readonly title: string, readonly entries: ReadonlyArray<Entry>}> = [
    {title: "Grain", entries: [entry("position", "Pos", percent, 0.0), entry("spray", "Spray", percent, 0.05), entry("scan", "Scan", signed(2, "x"), 0.0), entry("size", "Size", time, 80.0),
        entry("density", "Dens", density, 20.0), entry("sync", "Sync", choice(["Off", "1/4", "1/8", "1/16", "1/32"]), 0.0, 4), entry("reverse", "Rev", percent, 0.0), entry("shape", "Shape", shape, 0.25)]},
    {title: "Pitch", entries: [entry("pitch", "Pitch", signed(1, "st"), 0.0), entry("fine", "Fine", signed(0, "ct"), 0.0), entry("pitchRandom", "Rand", plain(1, "st"), 0.0),
        entry("scale", "Scale", choice(["Off", "Oct", "5th", "Maj", "Min"]), 0.0, 4), entry("keyTrack", "Key", choice(["Off", "On"]), 1.0, 1), entry("glide", "Glide", time, 0.0)]},
    {title: "Filter", entries: [entry("filterType", "Type", choice(["LP", "BP", "HP"]), 0.0, 2), entry("cutoff", "Cut", frequency, 20000.0), entry("resonance", "Res", percent, 0.1),
        entry("cutoffRandom", "Rand", percent, 0.0)]},
    {title: "Space", entries: [entry("azimuth", "Azim", signed(0, "°"), 0.0), entry("spread", "Spread", plain(0, "°"), 30.0), entry("elevation", "Elev", signed(0, "°"), 0.0), entry("distance", "Dist", plain(1, "m"), 1.0),
        entry("distanceRandom", "Rand", percent, 0.0), entry("motion", "Motion", percent, 0.0), entry("room", "Room", percent, 0.15), entry("width", "Width", percent, 1.0)]},
    {title: "Amp", entries: [entry("attack", "Atk", time, 10.0), entry("decay", "Dec", time, 300.0), entry("sustain", "Sus", percent, 1.0), entry("release", "Rel", time, 600.0),
        entry("velocity", "Vel", percent, 0.5), entry("gain", "Gain", signed(1, "dB"), 0.0), entry("voices", "Voices", plain(0, ""), 8.0, 15), entry("mode", "Mode", choice(["Mono", "Poly"]), 1.0, 1)]},
    {title: "Mod", entries: [entry("lfo1Rate", "L1 Rate", rate, 0.5), entry("lfo1Shape", "L1 Wave", wave, 0.0, 4), entry("lfo2Rate", "L2 Rate", rate, 3.0), entry("lfo2Shape", "L2 Wave", wave, 1.0, 4),
        entry("env2Attack", "E2 Atk", time, 200.0), entry("env2Decay", "E2 Dec", time, 800.0), entry("env2Sustain", "E2 Sus", percent, 0.0), entry("env2Release", "E2 Rel", time, 600.0)]}
]
