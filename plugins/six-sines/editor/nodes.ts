import {int} from "@opendaw/lib-std"

export type Kind = "source" | "feedback" | "mixer" | "matrix" | "macro" | "main" | "tune" | "pan"
// `title` heads its pane, `used` names it where a macro lists what it moves, `prefix` begins the names of its values
export type Node = {readonly name: string, readonly kind: Kind, readonly title: string, readonly used: string, readonly prefix: string}
// the number the DSP knows it by and its name, nothing for a line in a menu
export type Named = readonly [int, string] | null

export const Ops: ReadonlyArray<int> = [1, 2, 3, 4, 5, 6]
export const Routes: ReadonlyArray<int> = [1, 2, 3]
const Arrow = "\u2192"

// in the order the factory patches count the values
export const Nodes: ReadonlyArray<Node> = [
    {name: "main", kind: "main", title: "Main Output", used: "Main Output", prefix: "Main"},
    {name: "tune", kind: "tune", title: "Main Tuning", used: "Main Tuning", prefix: "Main Tune"},
    {name: "panMod", kind: "pan", title: "Main Panning", used: "Main Pan", prefix: "Main Pan Mod"},
    ...Ops.map((op): Node => ({name: `op${op}Source`, kind: "source", title: `Op ${op} Source`, used: `Op ${op} Source`, prefix: `Op ${op} Source`})),
    ...Ops.map((op): Node => ({name: `op${op}Feedback`, kind: "feedback", title: `Op ${op} feedback`, used: `Op ${op} Self`, prefix: `Op ${op} Feedback`})),
    ...Ops.map((op): Node => ({name: `op${op}Mixer`, kind: "mixer", title: `Op ${op} Mix`, used: `Op ${op} Mixer`, prefix: `Op ${op} Mixer`})),
    ...Ops.map((op): Node => ({name: `macro${op}`, kind: "macro", title: `Macro ${op}`, used: `Macro ${op}`, prefix: `Macro ${op}`})),
    ...Ops.flatMap(target => Ops.filter(source => source < target).map((source): Node => ({
        name: `op${source}To${target}`, kind: "matrix", title: `Op ${source} ${Arrow} Op ${target}`, used: `Op ${source} ${Arrow} Op ${target}`,
        prefix: `Op ${source} to Op ${target}`
    })))
]
const byName = new Map(Nodes.map(node => [node.name, node]))
export const nodeOf = (name: string): Node => {
    const node = byName.get(name.split(".")[0])
    if (node === undefined) {throw new Error(`No node ${name}`)}
    return node
}

// a macro as its knob stands, and as its envelope and LFO move it
export const MacroSource = 1
export const MacroOutput = 7
const Controllers = 100
// registered parameters and what ends notes
const Unlisted: ReadonlyArray<int> = [98, 99, 100, 101, 120, 123]

const ControllerNames: Readonly<Record<int, string>> = {
    1: "Mod Wheel", 2: "Breath", 4: "Foot", 5: "Porta Time", 7: "Volume", 8: "Balance", 10: "Pan", 11: "Expression",
    64: "Sustain Pedal", 65: "Portamento Pedal", 66: "Sostenuto Pedal", 67: "Soft Pedal", 68: "Legato Pedal",
    69: "Hold Pedal", 120: "All Sound Off", 123: "All Notes Off"
}

export const Sources: ReadonlyArray<readonly [string, ReadonlyArray<Named>]> = [
    ["MIDI", [[26, "Channel AT"], [25, "Mod Wheel"], [24, "Pitch Bend"], [28, "Poly AT"], [27, "Release Velocity"], [13, "Velocity"]]],
    ["MIDI CC", Array.from({length: 126}, (_, index) => index + 2).filter(index => !Unlisted.includes(index)).map((index): Named =>
        [Controllers + index, `CC ${String(index).padStart(3, "0")}${ControllerNames[index] === undefined ? "" : ` - ${ControllerNames[index]}`}`])],
    ["MPE", [[29, "Pressure"], [30, "Timbre"], [31, "Timbre (Bipolar)"]]],
    ["Macros", [
        ...Ops.map((op): Named => [MacroSource + op - 1, `Macro ${op} Amplitude`]), null,
        ...Ops.map((op): Named => [MacroOutput + op - 1, `Macro ${op} Modulated`])
    ]],
    ["Random", [[21, "Rand HalfNorm"], [20, "Rand Normal"], [18, "Rand Unif 01"], [19, "Rand Unif Bi"]]],
    ["Voice", [[14, "Gated"], [17, "Keytrack from 60"], [15, "Released"], [16, "Unison Position"]]],
    ["Voice Modulators", [[23, "Envelope"], [22, "LFO"]]]
]
// openDAW sends a plugin notes, no controllers, no pressure and no bend
export const isSent = (source: int): boolean => source < 24
export const sourceName = (id: int): string => Sources.flatMap(([_, list]) => list).find(entry => entry !== null && entry[0] === id)?.[1] ?? "Off"

const EnvelopeTargets: ReadonlyArray<Named> = [
    [1, "Env Delay"], [2, "Env Attack"], [3, "Env Hold"], [4, "Env Decay"], [5, "Env Sustain"], [6, "Env Release"], null,
    [7, "Env Attack Shape"], [8, "Env Decay Shape"], [9, "Env Release Shape"], null, [10, "Env Rate"]
]
const LfoTargets: ReadonlyArray<Named> = [[11, "LFO Rate"], [12, "LFO Deform"], [13, "LFO Phase"]]

const OwnTargets: Readonly<Record<Kind, ReadonlyArray<Named>>> = {
    main: [[14, "Amplitude"], [15, "Pan"], null, [16, "Env Atten"], [17, "LFO Atten"]],
    tune: [[14, "Fine"], [15, "Coarse"], [16, "Env Depth"], [17, "LFO Depth"], null, [18, "Env Atten"], [19, "LFO Atten"]],
    pan: [[14, "Pan"], [16, "Env Depth"], [17, "LFO Depth"], null, [18, "Env Atten"], [19, "LFO Atten"]],
    source: [
        [14, "Ratio"], [15, "Ratio (Fine)"], [16, "Phase"], [19, "Env Atten"], [20, "LFO Atten"], null,
        [17, "Extended Mode M"], [18, "Extended Mode N"]
    ],
    feedback: [[14, "Feedback Level"], [15, "Env Atten"], [16, "LFO Atten"]],
    matrix: [[14, "Level"], [15, "Env Atten"], [16, "LFO Atten"]],
    mixer: [[14, "Amplitude"], [15, "Pan"], null, [16, "Env Atten"], [17, "LFO\u2192Amp Atten"], [18, "LFO\u2192Pan Atten"]],
    macro: [[14, "Level"], [15, "Depth Atten"]]
}
export const [ModeM, ModeN] = [17, 18]
export const targetsOf = (kind: Kind): ReadonlyArray<Named> => [[0, "Off"], null, ...OwnTargets[kind], null, ...LfoTargets, null, ...EnvelopeTargets]
export const targetName = (kind: Kind, id: int): string => targetsOf(kind).find(entry => entry !== null && entry[0] === id)?.[1] ?? "Off"

// the order of the arrows and the menu, with other names than on the button
export const WaveMenu: ReadonlyArray<Named> = [
    [0, "Sin"], [1, "Sin Fifth"], [5, "Sin of Cubed"], [4, "Triangle"], [3, "Sawish"], [2, "Squarish"], null,
    [6, "TX2"], [7, "TX3"], [8, "TX4"], [9, "TX5"], [10, "TX6"], [11, "TX7"], [12, "TX8"], null,
    [13, "Spiky TX2"], [14, "Spiky TX4"], [15, "Spiky TX6"], [16, "Spiky TX8"], null,
    [17, "Hann Window"], [18, "Blackman-Harris Window"], [19, "Half Blackman-Harris Window"], [20, "Tukey Window"]
]
export const StepShape = 7

const Whole: Readonly<Record<string, ReadonlyArray<string>>> = {
    "env.trigger": ["Gate Start", "Voice Start", "Patch Default", "Key Press"],
    "playMode": ["Poly", "Mono"],
    "trigger": ["On Gated", "On Key press"],
    "oversampling": ["110.25/120 kHz", "136.3/144 kHz", "176.4/192 kHz", "220.5/240 kHz"],
    "resampler": ["SRC Fast (rec)", "SRC Medium", "SRC Expensive", "Lanczos A=4", "Linear Interp", "ZOH"],
    "glideContinues": ["Reset", "Pause", "Continue"],
    "saturation": ["None", "Soft", "OJD"],
    "lowPass": ["None", "7.5 kHz", "10 kHz", "13 kHz", "16 kHz", "20 kHz"],
    "bitRate": [
        "None", "12 kHz ZOH", "16 kHz ZOH", "18 kHz ZOH", "20 kHz ZOH", "22 kHz ZOH", "24 kHz ZOH", "28 kHz ZOH", "32 kHz ZOH", "48 kHz ZOH"
    ],
    "bitDepth": ["None", "8 bit", "12 bit", "16 bit"],
    "highPass": ["None", "10 Hz", "20 Hz", "50 Hz"],
    "lfo.shape": ["Sine", "Ramp", "Sawtooth", "Triangle", "Pulse", "Noise", "S and H", "Step"],
    "lfo.run": ["Retrig", "Song", "RndVc", "RndNt"],
    "waveform": [
        "Sin", "Sin^5 x", "Squarish", "Sawish", "Triangle", "Sin(x^3)", "TX 2", "TX 3", "TX 4", "TX 5", "TX 6", "TX 7", "TX 8", "Spiky TX 2",
        "Spiky TX 4", "Spiky TX 6", "Spiky TX 8", "Hann", "Blackman Harris", "\u00bd Blackman Harris", "Tukey"
    ],
    "unison": ["Skip Unison", "Tuning Only", "Pan Only", "Tuning and Pan"],
    "unisonToMain": ["All to Main", "Center to Main", "Sides to Main", "None to Main"],
    "mode": ["None", "Phase Map", "Resonant Sweep", "Noise"],
    "mapShape": ["Saw (CZ1)", "Square (CZ2)", "Pulse (CZ3)", "Double (CZ4)", "Sin to Square", "Sin to Saw"],
    "window": ["Saw", "Tri", "1/2 Trap", "Full Trap", "Hann", "Blkmn/Harris", "Tukey"],
    "sweepDepth": ["2 oct", "4 oct", "10 oct"],
    "noiseMode": ["Add to Phase", "Add to Signal", "Mix", "Mul by Signal", "Mul by Uni Signal"],
    "noiseType": ["White", "Pink", "Tilt", "Chip LFSR"],
    "lfsrMode": ["Short", "Short Keytrack", "Long", "Long Keytrack"],
    "lfoMode": ["Add", "Scale", "Atten"],
    "ringScale": ["Signal", "abs(Signal)", "(1+Signal)/2"]
}
const MatrixModes: ReadonlyArray<string> = ["Phase Modulation", "Ring Modulation", "Linear FM", "Exponential FM"]
// what a whole number of a node is called, nothing where it is the number
export const choicesOf = (kind: Kind, key: string): ReadonlyArray<string> | undefined =>
    kind === "matrix" && key === "mode" ? MatrixModes : kind === "main" && key === "unison" ? undefined : Whole[key]

// what the box holds as a plain field, everything else is a parameter
const Plain = new RegExp("(" + [
    "\\.env\\.(trigger|scales|oneShot|fromZero|sync)", "\\.lfo\\.(sync|bipolar|enveloped|run|stepCount|cycle|steps\\.\\d+)",
    "\\.mod\\.(source|target)\\d", "\\.(lfoMode|lowFrequency|unisonToMain|overdrive|ringScale)", "Source\\.unison",
    "main\\.(trigger|glideContinues|pianoMode|unisonRandomPhase|attackFloor|rephase|oversampling|resampler|bitRateFilter|ultrasonicFilter|bendUp|bendDown|legacy)"
].join("|") + ")$")
export const isPlain = (name: string): boolean => Plain.test(name)
