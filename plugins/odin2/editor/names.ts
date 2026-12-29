import type {int} from "@opendaw/lib-std"

// the number the DSP knows it by and its name, nothing for a line in a menu
export type Named = readonly [int, string] | null
export type Group = readonly [string, ReadonlyArray<Named>]

export const Oscillator = {None: 1, Analog: 2, Wavetable: 3, Multi: 4, Vector: 5, Chiptune: 6, Fm: 7, Pm: 8, Noise: 15, Wavedraw: 20, Chipdraw: 21, Specdraw: 22}
export const Filter = {Bypass: 1, Sem: 15, Comb: 30, Formant: 35, Ring: 40}

export const Oscillators: ReadonlyArray<Named> = [
    [1, "None"], null,
    [2, "Analog"], [3, "Wavetable"], [4, "Multi"], [5, "Vector"], [6, "Chiptune"], [7, "FM"], [8, "PhaseMod"], [15, "Noise"], null,
    [20, "Wavedraw"], [21, "Chipdraw"], [22, "Specdraw"]
]
export const Filters: ReadonlyArray<Named> = [
    [1, "Bypass"], null,
    [2, "Lowpass 24"], [3, "Lowpass 12"], [4, "Bandpass 24"], [5, "Bandpass 12"], [6, "Highpass 24"], [7, "Highpass 12"], null,
    [15, "SEM-12"], [19, "Diode Ladder"], [24, "KRG-35 LP"], [25, "KRG-35 HP"], null,
    [30, "Comb Filter"], [35, "Formant Filter"], [40, "Ring Modulator"]
]
const Tables = [
    "Nasal", "Reed", "Glass", "FM", "BrokenSine", "Harsh", "Mean", "Rectangular", "Bitreduced", "Strings", "Piano", "Organ", "Oboe", "Trumpet",
    "MixedWaves A", "MixedWaves B", "MixedWaves C", "MixedWaves D", "Voice A", "Voice B", "Voice C", "Voice D", "Additive A", "Additive B",
    "Additive C", "Additive D", "Overtones A", "Overtones B", "Harmonics A", "Harmonics B", "MutantSaw A", "MutantSaw B", "MutantSquare A",
    "MutantSquare B"
]
export const Wavetables: ReadonlyArray<Named> = ["Classic Analog", ...Tables].map((name, index): Named => [index + 1, name])

const osc = (from: int, name: string): ReadonlyArray<Named> => [1, 2, 3].map((index): Named => [from + index, `${name} Osc${index}`])
const WaveDraws: Group = ["WaveDraw", osc(600, "WaveDraw")]
const ChipDraws: Group = ["ChipDraw", osc(700, "ChipDraw")]
const SpecDraws: Group = ["SpecDraw", osc(800, "SpecDraw")]
const Chips: Group = ["Chiptune", [[501, "Square 50"], [502, "Square 25"], [503, "Square 12.5"], [504, "ChipTriangle"], [505, "ChipSaw"], [506, "ChipSine"]]]
export const Waves: ReadonlyArray<Group> = [
    ["Classic Analog", [[101, "Saw"], [102, "Square"], [103, "Triangle"], [104, "Sine"]]],
    ...Tables.map((name, index): Group => [name, [1, 2, 3, 4].map((wave): Named => [120 + index * 10 + wave, `${name} ${wave}`])])
]
export const OtherWaves: ReadonlyArray<Group> = [Chips, WaveDraws, ChipDraws, SpecDraws]
export const Sine: Named = [1, "Sine"]
export const ChipWaves: ReadonlyArray<Named> = [
    [1, "Pulse 50"], [2, "Pulse 25"], [3, "Pulse 12.5"], [4, "ChipTriangle"], [5, "ChipSaw"], [6, "ChipSine"], null, ...ChipDraws[1]
]
const Every = new Map<int, string>([Sine!, ...[...Waves, ...OtherWaves].flatMap(([, entries]) => entries.flatMap(entry => entry === null ? [] : [entry]))])
export const waveName = (wave: int): string => Every.get(wave) ?? "Sine"

export const Vowels = ["A", "E", "I", "O", "U", "\u00c4", "\u00d6", "\u00dc"]
export const Algorithms: ReadonlyArray<Named> = [[1, "Clamp"], [2, "Fold"], [3, "Zero"]]
export const Modes = ["Legato", "Poly", "Retrig"]
export const Unisons: ReadonlyArray<int> = [1, 2, 3, 4, 6, 12]
export const DenominatorNames = ["1", "2", "4", "8", "8T", "16", "16T", "32", "32T"]
export const Directions: ReadonlyArray<Named> = [
    [10, "Up"], [20, "Down"], [30, "Up/Down"], [40, "Down/Up"], [50, "Random"], [60, "Crawl Up"], [70, "Crawl Down"]
]
export const LfoWaves = [
    "Sine", "Saw", "Triangle", "Square 50", "Square 25", "Square 12.5", "Spike", "S&H", "Pyramid 4", "Pyramid 6", "Pyramid 8", "Pyramid 12",
    "Stairs 3", "Stairs 4", "Stairs 6", "Stairs 8", "Stairs 12", "WaveDraw Osc1", "WaveDraw Osc2", "WaveDraw Osc3", "ChipDraw Osc1", "ChipDraw Osc2",
    "ChipDraw Osc3"
]

export const Sources: ReadonlyArray<Named> = [
    [0, "Off"], null,
    [100, "Oscillator 1"], [101, "Oscillator 2"], [102, "Oscillator 3"], null, [110, "Filter 1 Out"], [111, "Filter 2 Out"], null,
    [200, "Amp Envelope"], [201, "Filter Envelope"], [202, "Mod Envelope"], [203, "Global Envelope"], null,
    [300, "LFO 1"], [301, "LFO 2"], [302, "LFO 3"], [303, "Global LFO"], null, [400, "X"], [401, "Y"], null,
    [402, "ModWheel"], [403, "PitchBend"], null, [404, "MIDI Note"], [405, "MIDI Velocity"], [420, "Unison Index"], null,
    [430, "Arp Mod 1"], [435, "Arp Mod 2"], null, [999, "Random"], [1000, "Constant"]
]

// what the kinds have beside pitch and volume
const OscillatorTargets = new Map<int, ReadonlyArray<readonly [int, string]>>([
    [2, [[10, "Pulse Width"]]], [3, [[20, "Position"]]], [4, [[21, "Detune"], [20, "Position"], [22, "Spread"]]], [5, [[30, "X"], [31, "Y"]]],
    [6, [[40, "Arp Speed"]]], [7, [[50, "FM Amount"], [51, "Carrier Ratio"], [52, "Modulator Ratio"]]],
    [8, [[50, "PM Amount"], [51, "Carrier Ratio"], [52, "Modulator Ratio"]]], [15, [[60, "LP Frequency"], [61, "HP Frequency"]]]
])
const Pitch: ReadonlyArray<readonly [int, string]> = [[2, "Pitch Exp"], [3, "Pitch Lin"]]
const Volume: readonly [int, string] = [4, "Volume"]
const FilterTargets: ReadonlyArray<readonly [int, string]> = [
    [1, "Frequency"], [2, "Resonance"], [3, "Gain"], [4, "Env Amount"], [5, "Vel Amount"], [6, "Kbd Amount"], [7, "Saturation"],
    [10, "SEM Transition"], [20, "Formant Transition"], [30, "RingMod Amount"]
]
const filterTargets = (type: int): ReadonlyArray<int> => {
    switch (type) {
        case Filter.Sem: return [1, 2, 3, 4, 5, 6, 10]
        case Filter.Comb: return [1, 2, 3, 4, 5, 6]
        case Filter.Formant: return [3, 4, 5, 20]
        case Filter.Ring: return [1, 3, 4, 5, 6, 30]
        default: return [1, 2, 3, 4, 5, 6, 7]
    }
}
const envelope = (from: int, name: string): Group =>
    [name, ["Attack", "Decay", "Sustain", "Release"].map((stage, index): Named => [from + index + 1, `${name} ${stage}`])]
const FixedTargets: ReadonlyArray<ReadonlyArray<Group>> = [
    [["Amplifier", [[900, "Amp Gain"], [901, "Amp Pan"]]], ["Distortion", [[950, "Distortion Boost"], [951, "Distortion DryWet"]]]],
    [envelope(600, "Amp Env"), envelope(610, "Filter Env"), envelope(620, "Mod Env"), envelope(630, "Global Env")],
    [["LFO 1", [[651, "LFO1 Freq"]]], ["LFO 2", [[661, "LFO2 Freq"]]], ["LFO 3", [[671, "LFO3 Freq"]]], ["Global LFO", [[681, "Global LFO Freq"]]]],
    [
        ["Delay", [[701, "Delay Time"], [702, "Delay Feedback"], [703, "Delay HP Freq"], [704, "Delay Dry"], [705, "Delay Wet"]]],
        ["Phaser", [[751, "Phaser Rate"], [752, "Phaser Amount"], [753, "Phaser Freq"], [754, "Phaser Feedback"], [755, "Phaser DryWet"]]],
        ["Flanger", [[801, "Flanger Rate"], [802, "Flanger Amount"], [803, "Flanger Feedback"], [804, "Flanger DryWet"]]],
        ["Chorus", [[851, "Chorus Rate"], [852, "Chorus Amount"], [853, "Chorus Feedback"], [854, "Chorus DryWet"]]]
    ],
    [["Arpeggiator", [[970, "Arp Speed"], [973, "Arp Gate"]]], ["XY-Pad", [[980, "XY-Pad X"], [982, "XY-Pad Y"]]]]
]
export const LastTargets: ReadonlyArray<readonly [int, string]> = [[999, "Glide"], [1000, "Master"]]

const oscillatorTargets = (index: int, type: int): ReadonlyArray<Named> => [
    ...(type === Oscillator.Noise ? [Volume] : [...Pitch, Volume]), ...(OscillatorTargets.get(type) ?? [])
].map(([id, name]): Named => [index * 100 + id, `Osc${index + 1} ${name}`])
const targetsOf = (index: int, ids: ReadonlyArray<int>): ReadonlyArray<Named> =>
    FilterTargets.filter(([id]) => ids.includes(id)).map(([id, name]): Named => [300 + index * 100 + id, `Filter${index + 1} ${name}`])

// blocks of submenus. What an oscillator or a filter offers depends on its kind, none at all when it is off
export const targetGroups = (oscillators: ReadonlyArray<int>, filters: ReadonlyArray<int>): ReadonlyArray<ReadonlyArray<Group>> => [
    oscillators.map((type, index): Group => [`Osc ${index + 1}`, type === Oscillator.None ? [] : oscillatorTargets(index, type)]),
    filters.map((type, index): Group => [`Filter ${index + 1}`, type === Filter.Bypass ? [] : targetsOf(index, filterTargets(type))]),
    ...FixedTargets
]
const nameOf = (table: ReadonlyArray<Named>, id: int): string | undefined => table.find(entry => entry !== null && entry[0] === id)?.[1]
export const labelOf = (table: ReadonlyArray<Named>, id: int): string => nameOf(table, id) ?? ""
// a row may lead to something its oscillator or filter has no more
const AllTargets = new Map<int, string>([
    ...[0, 1, 2].flatMap(index => [...OscillatorTargets.keys()].flatMap(type => oscillatorTargets(index, type))),
    ...[0, 1, 2].flatMap(index => targetsOf(index, FilterTargets.map(([id]) => id))),
    ...FixedTargets.flat().flatMap(([, entries]) => entries), ...LastTargets
].flatMap(entry => entry === null ? [] : [entry]))
export const targetName = (id: int): string => AllTargets.get(id) ?? ""

const Plain = new Set([
    "type", "wave", "wavetable", "positionSource", "vectorA", "vectorB", "vectorC", "vectorD", "chipWave", "carrierWave", "modulatorWave",
    "carrierRatio", "modulatorRatio", "waveDraw", "chipDraw", "specDraw", "vowelLeft", "vowelRight", "polarity", "algorithm", "numerator",
    "denominator", "unison", "mode", "bendRange", "octaves", "direction", "steps", "gate", "source", "target1", "target2", "scale"
])
// whether a name leads to a plain field and not to a parameter. An effect's place is one, a wavetable's position is none
export const isPlain = (name: string): boolean => {
    const [owner, field] = name.split(".")
    return Plain.has(field) || field === "position" && !owner.startsWith("osc")
}
