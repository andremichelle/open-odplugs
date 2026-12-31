// Written by schema.mjs together with schema.json.
export type FieldSpec = {
    readonly name: string, readonly value: number, readonly unit: string
    readonly type: "linear" | "exponential" | "whole" | "choice" | "switch", readonly min: number, readonly max: number
}
export type KindName = "Keys" | "Oscillator" | "Supersaw" | "Noise" | "Envelope" | "Lfo" | "SampleHold" | "Filter" | "Amp" | "Mixer" | "Shaper" | "Value" | "Add" | "Multiply" | "Range" | "Quantize" | "Compare" | "Glide" | "Scope" | "Out"
export type Kind = {
    readonly name: KindName, readonly inputs: ReadonlyArray<string>, readonly outputs: ReadonlyArray<string>
    readonly fields: ReadonlyArray<FieldSpec>
}
export const Kinds: ReadonlyArray<Kind> = [
    {"name":"Keys","inputs":[],"outputs":["pitch","gate","velocity"],"fields":[{"name":"legato","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Oscillator","inputs":["pitch","fm","width","sync"],"outputs":["sine","triangle","saw","pulse"],"fields":[{"name":"octave","value":0,"unit":"","type":"whole","min":-4,"max":4},{"name":"semi","value":0,"unit":"st","type":"whole","min":-12,"max":12},{"name":"fine","value":0,"unit":"ct","type":"linear","min":-100,"max":100},{"name":"pulseWidth","value":0.5,"unit":"%","type":"linear","min":0.03,"max":0.5},{"name":"fmAmount","value":0,"unit":"%","type":"linear","min":0,"max":1},{"name":"fixed","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Supersaw","inputs":["pitch"],"outputs":["output"],"fields":[{"name":"detune","value":0.3,"unit":"%","type":"linear","min":0,"max":1},{"name":"mix","value":0.7,"unit":"%","type":"linear","min":0,"max":1}]},
    {"name":"Noise","inputs":[],"outputs":["output"],"fields":[{"name":"pink","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Envelope","inputs":["gate"],"outputs":["output"],"fields":[{"name":"attack","value":4,"unit":"ms","type":"exponential","min":0.5,"max":10000},{"name":"decay","value":480,"unit":"ms","type":"exponential","min":1,"max":20000},{"name":"sustain","value":0.45,"unit":"%","type":"linear","min":0,"max":1},{"name":"release","value":300,"unit":"ms","type":"exponential","min":1,"max":20000}]},
    {"name":"Lfo","inputs":["restart"],"outputs":["output"],"fields":[{"name":"wave","value":0,"unit":"","type":"choice","min":0,"max":3},{"name":"rate","value":2,"unit":"Hz","type":"exponential","min":0.03,"max":30},{"name":"sync","value":0,"unit":"","type":"choice","min":0,"max":16},{"name":"phase","value":0,"unit":"°","type":"linear","min":0,"max":360},{"name":"depth","value":1,"unit":"%","type":"linear","min":0,"max":1},{"name":"keys","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"SampleHold","inputs":["input","clock"],"outputs":["output"],"fields":[{"name":"rate","value":2,"unit":"Hz","type":"exponential","min":0.03,"max":30},{"name":"sync","value":0,"unit":"","type":"choice","min":0,"max":16},{"name":"smooth","value":0,"unit":"%","type":"linear","min":0,"max":1}]},
    {"name":"Filter","inputs":["input","cutoffInput","pitch"],"outputs":["output"],"fields":[{"name":"cutoff","value":640,"unit":"Hz","type":"exponential","min":20,"max":20000},{"name":"resonance","value":0.2,"unit":"%","type":"linear","min":0,"max":1},{"name":"amount","value":0.6,"unit":"%","type":"linear","min":-1,"max":1},{"name":"keyFollow","value":0,"unit":"%","type":"linear","min":0,"max":1},{"name":"mode","value":0,"unit":"","type":"choice","min":0,"max":3},{"name":"steep","value":1,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Amp","inputs":["input","level"],"outputs":["output"],"fields":[{"name":"gain","value":0,"unit":"dB","type":"linear","min":-60,"max":12}]},
    {"name":"Mixer","inputs":["input1","input2","input3","input4","input5"],"outputs":["output"],"fields":[{"name":"level1","value":0.7,"unit":"%","type":"linear","min":0,"max":1},{"name":"level2","value":0.7,"unit":"%","type":"linear","min":0,"max":1},{"name":"level3","value":0.7,"unit":"%","type":"linear","min":0,"max":1},{"name":"level4","value":0.7,"unit":"%","type":"linear","min":0,"max":1},{"name":"level5","value":0.7,"unit":"%","type":"linear","min":0,"max":1}]},
    {"name":"Shaper","inputs":["input","driveInput"],"outputs":["output"],"fields":[{"name":"shape","value":0,"unit":"","type":"choice","min":0,"max":2},{"name":"drive","value":12,"unit":"dB","type":"linear","min":0,"max":36}]},
    {"name":"Value","inputs":[],"outputs":["output"],"fields":[{"name":"value","value":0,"unit":"","type":"linear","min":-128,"max":128}]},
    {"name":"Add","inputs":["a","b"],"outputs":["output"],"fields":[]},
    {"name":"Multiply","inputs":["a","b"],"outputs":["output"],"fields":[]},
    {"name":"Range","inputs":["input"],"outputs":["output"],"fields":[{"name":"from","value":0,"unit":"","type":"linear","min":-128,"max":128},{"name":"to","value":1,"unit":"","type":"linear","min":-128,"max":128},{"name":"bipolar","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Quantize","inputs":["input"],"outputs":["output"],"fields":[{"name":"songKey","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Compare","inputs":["a","b"],"outputs":["gate"],"fields":[]},
    {"name":"Glide","inputs":["input"],"outputs":["output"],"fields":[{"name":"time","value":120,"unit":"ms","type":"exponential","min":1,"max":5000},{"name":"tied","value":0,"unit":"","type":"switch","min":0,"max":1}]},
    {"name":"Scope","inputs":["input"],"outputs":[],"fields":[]},
    {"name":"Out","inputs":["left","right"],"outputs":[],"fields":[{"name":"volume","value":-6,"unit":"dB","type":"linear","min":-60,"max":6}]}
]
