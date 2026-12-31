// writes presets.json and the start patch in plugin.json, boxes in the form BoxGraph.toJSON writes
import {readFileSync, writeFileSync} from "node:fs"
import {createHash} from "node:crypto"
import {build} from "esbuild"
const {outputFiles: [bundle]} = await build({entryPoints: ["editor/spec.ts"], bundle: true, write: false, format: "esm", logLevel: "error"})
const {Modules} = await import(`data:text/javascript,${encodeURIComponent(bundle.text)}`)
const sizes = new Map(Modules.map(({kind: {name}, ...spec}) => [name, spec]))
const id = "opendaw.synthkit"
const schema = new Map(JSON.parse(readFileSync("schema.json", "utf8")).map(({class: {name, fields}}) => [name.split(":")[1], Object.entries(fields)]))
const key = (box, name) => Number((schema.get(box).find(([, field]) => field.name === name) ?? (() => {throw new Error(`${box} has no ${name}`)})())[0])
// the signal runs from left to right: a module stands one column before the first one it feeds, near the slots it feeds
const layout = (kinds, cables) => {
    const specOf = label => sizes.get(kinds[label])
    const labels = Object.keys(kinds)
    const depth = new Map()
    const depthOf = (label, open) => {
        if (depth.has(label)) {return depth.get(label)}
        const depths = cables.filter(([from, , to]) => from === label && !open.includes(to)).map(([, , to]) => depthOf(to, [...open, label]) + 1)
        const result = depths.length === 0 ? (label === "out" ? 0 : 1) : Math.max(...depths)
        depth.set(label, result)
        return result
    }
    depthOf("out", [])
    labels.forEach(label => depthOf(label, []))
    const deepest = Math.max(...depth.values())
    // nothing plugged into Keys: it stands at the left all the same
    if (!cables.some(([from]) => from === "keys")) {depth.set("keys", labels.some(label => label !== "keys" && depth.get(label) === deepest) && deepest < 4 ? deepest + 1 : deepest)}
    const places = {}
    let right = 0
    for (let column = 0; column <= Math.max(...depth.values()); column++) {
        const own = labels.filter(label => depth.get(label) === column)
        if (own.length === 0) {continue}
        const wish = label => {
            const rows = cables.filter(([from, , to]) => from === label && to in places).map(([, output, to, input]) =>
                places[to].y + specOf(to).inputs.findIndex(({name}) => name === input) - Math.max(0, specOf(label).outputs.findIndex(({name}) => name === output)))
            return rows.length === 0 ? 0 : rows.reduce((sum, row) => sum + row, 0) / rows.length
        }
        const wishes = new Map(own.map(label => [label, wish(label)]))
        const sorted = own.sort((a, b) => wishes.get(a) - wishes.get(b))
        const width = Math.max(...own.map(label => specOf(label).width))
        let bottom = -Infinity
        const tops = sorted.map(label => {
            const y = Math.max(Math.round(wishes.get(label)), bottom)
            bottom = y + specOf(label).height + 1
            return y
        })
        const shift = Math.round(tops.reduce((sum, y, index) => sum + y - wishes.get(sorted[index]), 0) / tops.length)
        sorted.forEach((label, index) => places[label] = {x: right - width, y: tops[index] - shift})
        right -= width + 2
    }
    const [left, top] = [Math.min(...Object.values(places).map(({x}) => x)), Math.min(...Object.values(places).map(({y}) => y))]
    return Object.fromEntries(Object.entries(places).map(([label, {x, y}]) => [label, {x: x - left + 2, y: y - top + 2}]))
}
const wiresOf = chains => chains.flatMap(chain => {
    const [from, ...to] = chain.split(" > ")
    return to.map(target => [...from.split("."), ...target.split(".")])
})
const patch = (name, group, voices, modules, chains, {links = [], names = {}, macros = {}, down = {}, text} = {}) => {
    const cables = wiresOf(chains)
    const all = {keys: ["Keys"], out: ["Out"], ...modules}
    const places = layout(Object.fromEntries(Object.entries(all).map(([label, [kind]]) => [label, kind])), cables)
    // a module that a cable would cross goes down some rows
    Object.entries(down).forEach(([label, rows]) => places[label].y += rows)
    const uuid = what => {
        const h = createHash("sha256").update(`${name}/${what}`).digest("hex")
        return `${h.slice(0, 8)}-${h.slice(8, 12)}-4${h.slice(13, 16)}-8${h.slice(17, 20)}-${h.slice(20, 32)}`
    }
    const device = uuid("device")
    const boxes = {[uuid("patch")]: {name: `${id}:PatchBox`, fields: {
        1: `${device}/13`, 2: 0, 3: voices, ...(text === undefined ? {} : {5: text}), ...Object.fromEntries(Object.entries(names).map(([macro, text]) => [9 + Number(macro), text]))
    }}}
    const member = `${uuid("patch")}/4`
    const kinds = {}
    const point = text => {
        const [module, field] = text.split(".")
        if (!(module in kinds)) {throw new Error(`${name}: no module ${module}`)}
        return `${uuid(module)}/${key(kinds[module], field)}`
    }
    Object.entries(all).forEach(([label, [kind, values = {}]], index) => {
        kinds[label] = `${kind}Box`
        boxes[uuid(label)] = {name: `${id}:${kind}Box`, fields: {
            1: `${device}/10`, 2: index, 3: member, 4: schema.get(`${kind}Box`).find(([at]) => at === "4")[1].value, 5: places[label].x, 6: places[label].y,
            ...Object.fromEntries(Object.entries(values).map(([field, value]) => [key(`${kind}Box`, field), value]))
        }}
    })
    cables.forEach(([from, output, to, input], index) => boxes[uuid(`cable${index}`)] = {name: `${id}:ConnectionBox`,
        fields: {1: `${device}/11`, 2: index, 3: point(`${from}.${output}`), 4: point(`${to}.${input}`), 5: member}})
    links.forEach(([macro, to, amount], index) => boxes[uuid(`link${index}`)] = {name: `${id}:LinkBox`, fields: {1: `${device}/12`, 2: index, 3: point(to), 4: macro - 1, 5: amount, 6: member}})
    return {name, group, values: Object.fromEntries(Object.entries(macros).map(([macro, value]) => [`macro${macro}`, value])), boxes, pointers: {patch: `${uuid("patch")}/6`}}
}
const tail = ["amp.output > out.left"]
const lessons = [
    patch("1 One Tone", "Lessons", 8, {osc: ["Oscillator"]}, ["osc.sine > out.left"], {text: `One Tone
This is the smallest synth there is: an Oscillator plugged into Out. Oscillator knows which key you play, so it needs no cable for that.
It makes four waves at once. Only the one with a cable is heard, Sine is the plainest of them.
Try: Point at the dot beside Sine, take the cable off there and plug it into Triangle, then Saw, then Pulse. Each one is brighter than the one before.`}),
    patch("2 Loud and Soft", "Lessons", 8, {osc: ["Oscillator"], env: ["Envelope", {attack: 10, decay: 600, sustain: 0.3, release: 400}], amp: ["Amp"]},
        ["osc.saw > amp.input", "env.output > amp.level", ...tail], {links: [[1, "env.attack", 0.6], [2, "env.release", 0.35]], names: {1: "Slower", 2: "Longer"}, text: `Loud and Soft
A piano starts loud and fades, a violin swells. The Envelope draws that curve anew for every key, and the Amp follows it.
Attack is the way up, Decay the way down to Sustain, Release what is left when you let go.
Try: Turn Attack up until the note breathes in. Then set Attack back and Sustain to 0%: now it is plucked.`}),
    patch("3 Dark and Bright", "Lessons", 8, {osc: ["Oscillator"], filter: ["Filter", {cutoff: 500, resonance: 0.4}], env: ["Envelope"], amp: ["Amp"]},
        ["osc.saw > filter.input", "filter.output > amp.input", "env.output > amp.level", ...tail], {links: [[1, "filter.cutoff", 0.45], [2, "filter.resonance", 0.5]], names: {1: "Cutoff", 2: "Reso"}, text: `Dark and Bright
A Saw holds many tones above the one you hear. The Filter takes the high ones away, from Cutoff on.
Reso makes the tones around Cutoff stand out.
Try: Hold a key and move Cutoff slowly from left to right. Then do it again with Reso at 80%.`}),
    patch("4 The Pluck", "Lessons", 8, {osc: ["Oscillator"], filter: ["Filter", {cutoff: 160, resonance: 0.35, amount: 0.8}], env: ["Envelope", {attack: 1, decay: 350, sustain: 0.1, release: 300}], amp: ["Amp"]},
        ["osc.saw > filter.input", "filter.output > amp.input", "env.output > filter.cutoffInput > amp.level", ...tail], {links: [[1, "filter.cutoff", 0.4], [2, "env.decay", 0.3]], names: {1: "Cutoff", 2: "Longer"}, text: `The Pluck
One output can feed many slots. Here the Envelope moves two things at once: how loud the note is and how bright.
That is how strings behave. They start bright and get darker while they fade.
Try: Turn Amount of the Filter to the left past the middle. Now every note starts dark and gets brighter.`}),
    patch("5 Something Moves", "Lessons", 8, {lfo: ["Lfo", {rate: 5, depth: 0.3}], add: ["Add"], osc: ["Oscillator"], filter: ["Filter", {cutoff: 1500}], env: ["Envelope", {attack: 40, sustain: 0.8}], amp: ["Amp"]},
        ["keys.pitch > add.a", "lfo.output > add.b", "add.output > osc.pitch", "osc.saw > filter.input", "filter.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "lfo.depth", 0.5], [2, "lfo.rate", 0.3]], names: {1: "Vibrato", 2: "Speed"}, text: `Something Moves
The LFO is a wave that is too slow to hear. Added to the pitch it makes the tone sway, as singers do.
Pitch is just a number, one for each semitone. So a Depth of 30% sways by a third of a semitone.
Try: Take the cable off Add and plug the LFO into Cutoff of the Filter instead. Same movement, another effect.`}),
    patch("6 Two Are Wider", "Lessons", 8, {a: ["Oscillator", {fine: -8}], b: ["Oscillator", {fine: 8}], mix: ["Mixer"], filter: ["Filter", {cutoff: 1800, amount: 0.3}], env: ["Envelope", {attack: 60, sustain: 0.8, release: 700}], amp: ["Amp", {gain: -3}]},
        ["a.saw > mix.input1", "b.saw > mix.input2", "mix.output > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "b.fine", 0.2], [2, "filter.cutoff", 0.3]], names: {1: "Detune", 2: "Cutoff"}, text: `Two Are Wider
Two choirs sound bigger than one, because nobody sings exactly the same pitch. These two oscillators are a sixth of a semitone apart.
You hear them drift against each other.
Try: Set Octave of one of them to -1. Then set Semi to 7 for a fifth.`}),
    patch("7 Bells", "Lessons", 8, {mod: ["Oscillator", {octave: 1, semi: 7}], fall: ["Envelope", {attack: 0.5, decay: 900, sustain: 0, release: 900}], shape: ["Multiply"], osc: ["Oscillator", {fmAmount: 0.35}], env: ["Envelope", {attack: 0.5, decay: 3000, sustain: 0, release: 1500}], amp: ["Amp"]},
        ["mod.sine > shape.a", "fall.output > shape.b", "shape.output > osc.fm", "osc.sine > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "osc.fmAmount", 0.5], [2, "mod.semi", 0.3]], names: {1: "Brighter", 2: "Other Bell"}, text: `Bells
Here one oscillator shakes the other so fast that you hear no movement but a new sound. This is FM, the sound of the eighties.
Multiply turns the shaking down while the note fades, so the bell gets softer.
Try: Change Semi of the first oscillator by one step at a time. Each step is another bell.`}),
    patch("8 It Plays Itself", "Lessons", 4, {hold: ["SampleHold", {rate: 6, sync: 12}], range: ["Range", {from: 48, to: 72}], tune: ["Quantize", {songKey: true}], osc: ["Oscillator"], filter: ["Filter", {cutoff: 700, resonance: 0.4}],
        clock: ["Lfo", {wave: 3, sync: 12, keys: true}], env: ["Envelope", {attack: 1, decay: 160, sustain: 0, release: 160}], amp: ["Amp"]},
        ["clock.output > hold.clock > env.gate", "hold.output > range.input", "range.output > tune.input", "tune.output > osc.pitch", "osc.saw > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.4], [2, "env.decay", 0.25]], names: {1: "Cutoff", 2: "Longer"}, text: `It Plays Itself
Hold one key. The LFO ticks in eighth notes, S&H draws a random number at every tick, Range makes it a pitch between 48 and 72, and Quantize rounds that to the key of your song.
The same tick starts the Envelope.
Try: Change To of the Range to 60, then to 96. Then set Rate of the LFO to 1/16.`})
]
const sounds = [
    patch("Deep Bass", "Bass", 1, {osc: ["Oscillator", {octave: -1}], sub: ["Oscillator", {octave: -2}], mix: ["Mixer", {level2: 0.8}], filter: ["Filter", {cutoff: 180, resonance: 0.15, amount: 0.5}], env: ["Envelope", {attack: 2, decay: 350, sustain: 0.4, release: 120}], amp: ["Amp"]},
        ["osc.saw > mix.input1", "sub.sine > mix.input2", "mix.output > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.4], [2, "filter.resonance", 0.6], [3, "env.decay", 0.3], [4, "sub.octave", 0.125]], names: {1: "Cutoff", 2: "Reso", 3: "Longer", 4: "Sub Up"}}),
    patch("Wobble Bass", "Bass", 1, {osc: ["Oscillator", {octave: -1, fine: -6}], two: ["Oscillator", {octave: -1, fine: 7}], mix: ["Mixer"], lfo: ["Lfo", {wave: 0, sync: 12, keys: true}], filter: ["Filter", {cutoff: 420, resonance: 0.45, amount: 0.45}], drive: ["Shaper", {drive: 14}], env: ["Envelope", {attack: 3, sustain: 1, release: 80}], amp: ["Amp", {gain: -4}]},
        ["osc.saw > mix.input1", "two.pulse > mix.input2", "mix.output > filter.input", "lfo.output > filter.cutoffInput", "filter.output > drive.input", "drive.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "filter.cutoff", 0.35], [2, "lfo.depth", -0.8], [3, "drive.drive", 0.4]], names: {1: "Cutoff", 2: "Steady", 3: "Dirt"}}),
    patch("Reese", "Bass", 1, {a: ["Oscillator", {octave: -1, fine: -18}], b: ["Oscillator", {octave: -1, fine: 18}], sub: ["Oscillator", {octave: -2}], mix: ["Mixer", {level3: 0.6}], filter: ["Filter", {cutoff: 600, amount: 0.15}], lfo: ["Lfo", {rate: 0.2}], env: ["Envelope", {attack: 10, sustain: 1, release: 150}], amp: ["Amp", {gain: -3}]},
        ["a.saw > mix.input1", "b.saw > mix.input2", "sub.sine > mix.input3", "mix.output > filter.input", "lfo.output > filter.cutoffInput", "filter.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "filter.cutoff", 0.35], [2, "b.fine", 0.25]], names: {1: "Cutoff", 2: "Wider"}}),
    patch("FM Bass", "Bass", 1, {mod: ["Oscillator", {octave: -1}], fall: ["Envelope", {attack: 0.5, decay: 220, sustain: 0.15}], index: ["Multiply"], osc: ["Oscillator", {octave: -1, fmAmount: 0.3}], env: ["Envelope", {attack: 1, decay: 900, sustain: 0.5, release: 100}], amp: ["Amp"]},
        ["mod.sine > index.a", "fall.output > index.b", "index.output > osc.fm", "osc.sine > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "osc.fmAmount", 0.4], [2, "fall.decay", 0.3], [3, "mod.octave", 0.125]], names: {1: "Bite", 2: "Longer", 3: "Harder"}}),
    patch("Sync Lead", "Leads", 1, {main: ["Oscillator"], sweep: ["Envelope", {attack: 2, decay: 700, sustain: 0.2}], range: ["Range", {from: 3, to: 28}], add: ["Add"], osc: ["Oscillator"], filter: ["Filter", {cutoff: 5000, resonance: 0.1}], env: ["Envelope", {attack: 2, sustain: 0.8, release: 150}], amp: ["Amp", {gain: -3}]},
        ["sweep.output > range.input", "keys.pitch > add.a", "range.output > add.b", "add.output > osc.pitch", "main.saw > osc.sync", "osc.saw > filter.input", "filter.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "range.to", 0.12], [2, "sweep.decay", 0.3], [3, "filter.cutoff", -0.3]], names: {1: "Scream", 2: "Longer", 3: "Darker"}}),
    patch("Soft Lead", "Leads", 1, {glide: ["Glide", {time: 90, tied: true}], lfo: ["Lfo", {rate: 5.2, depth: 0.2}], add: ["Add"], osc: ["Oscillator"], filter: ["Filter", {cutoff: 1400, resonance: 0.2, amount: 0.2}], env: ["Envelope", {attack: 30, decay: 500, sustain: 0.8, release: 250}], amp: ["Amp", {gain: -8}]},
        ["keys.pitch > glide.input", "glide.output > add.a", "lfo.output > add.b", "add.output > osc.pitch", "osc.triangle > filter.input", "osc.pulse > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.3], [2, "lfo.depth", 0.4], [3, "glide.time", 0.3]], names: {1: "Cutoff", 2: "Vibrato", 3: "Glide"}}),
    patch("Fold Lead", "Leads", 1, {osc: ["Oscillator"], env: ["Envelope", {attack: 5, decay: 900, sustain: 0.4, release: 200}], fold: ["Shaper", {shape: 2, drive: 6}], amp: ["Amp", {gain: -3}]},
        ["osc.triangle > fold.input", "env.output > fold.driveInput > amp.level", "fold.output > amp.input", ...tail],
        {links: [[1, "fold.drive", 0.5], [2, "env.attack", 0.4]], names: {1: "Folds", 2: "Slower"}}),
    patch("Soft Keys", "Keys", 8, {mod: ["Oscillator", {octave: 3}], tine: ["Envelope", {attack: 0.5, decay: 350, sustain: 0.05}], hit: ["Multiply"], index: ["Multiply"], osc: ["Oscillator", {fmAmount: 0.25}], env: ["Envelope", {attack: 1, decay: 2600, sustain: 0.1, release: 350}], touch: ["Multiply"], amp: ["Amp", {gain: -3}]},
        ["tine.output > hit.a", "keys.velocity > hit.b > touch.b", "mod.sine > index.a", "hit.output > index.b", "index.output > osc.fm", "osc.sine > amp.input", "env.output > touch.a", "touch.output > amp.level", ...tail],
        {links: [[1, "osc.fmAmount", 0.35], [2, "env.decay", 0.15]], names: {1: "Tine", 2: "Longer"}}),
    patch("Organ", "Keys", 8, {a: ["Oscillator", {octave: -1}], b: ["Oscillator"], c: ["Oscillator", {octave: 1}], d: ["Oscillator", {octave: 1, semi: 7}], mix: ["Mixer", {level1: 0.7, level2: 0.8, level3: 0.35, level4: 0.3}], env: ["Envelope", {attack: 3, sustain: 1, release: 40}], amp: ["Amp", {gain: -7}]},
        ["a.sine > mix.input1", "b.sine > mix.input2", "c.sine > mix.input3", "d.sine > mix.input4", "mix.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "mix.level1", -0.7], [2, "mix.level3", 0.5], [3, "mix.level4", 0.5]], names: {1: "Less Low", 2: "Octave", 3: "Quint"}}),
    // both measured against samples of the instruments: the overtones, and how the harp dies away
    patch("Clavinet", "Keys", 8, {osc: ["Oscillator", {pulseWidth: 0.127}], thin: ["Filter", {mode: 2, steep: false, cutoff: 298, resonance: 0, amount: 0, keyFollow: 1}],
        filter: ["Filter", {steep: false, cutoff: 2270, resonance: 0.55, amount: 0.1, keyFollow: 0.84}], snap: ["Envelope", {attack: 0.5, decay: 720, sustain: 0, release: 60}],
        ring: ["Envelope", {attack: 0.5, decay: 6000, sustain: 0, release: 60}], level: ["Mixer", {level1: 0.5, level2: 0.7}], touch: ["Multiply"], amp: ["Amp", {gain: -7}]},
        ["osc.pulse > thin.input", "thin.output > filter.input", "snap.output > filter.cutoffInput > level.input1", "ring.output > level.input2", "level.output > touch.a", "keys.velocity > touch.b",
            "touch.output > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.2], [2, "osc.pulseWidth", 0.6]], names: {1: "Cutoff", 2: "Fuller"}}),
    patch("Harp", "Keys", 12, {osc: ["Oscillator"], mix: ["Mixer", {level1: 0.06, level2: 0.24, level3: 0.35}], filter: ["Filter", {steep: false, cutoff: 1230, resonance: 0.07, amount: 0.1, keyFollow: 0.91}],
        pluck: ["Envelope", {attack: 1, decay: 420, sustain: 0, release: 300}], ring: ["Envelope", {attack: 1, decay: 3300, sustain: 0, release: 3300}],
        level: ["Mixer", {level1: 0.55, level2: 0.7}], touch: ["Multiply"], amp: ["Amp", {gain: 3}]},
        ["osc.sine > mix.input1", "osc.saw > mix.input2", "osc.pulse > mix.input3", "mix.output > filter.input", "pluck.output > filter.cutoffInput > level.input1", "ring.output > level.input2",
            "level.output > touch.a", "keys.velocity > touch.b", "touch.output > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.2], [2, "ring.decay", 0.1], [2, "ring.release", 0.1]], names: {1: "Cutoff", 2: "Longer"}}),
    patch("Warm Pad", "Pads", 8, {a: ["Oscillator", {fine: -7}], b: ["Oscillator", {fine: 7}], lfo: ["Lfo", {rate: 0.25, wave: 1}], mix: ["Mixer"], filter: ["Filter", {cutoff: 700, resonance: 0.15, amount: 0.25}], env: ["Envelope", {attack: 700, decay: 2500, sustain: 0.7, release: 1800}], amp: ["Amp", {gain: -4}]},
        ["lfo.output > a.width > b.width", "a.pulse > mix.input1", "b.saw > mix.input2", "mix.output > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.35], [2, "env.attack", 0.25], [3, "b.fine", 0.12]], names: {1: "Cutoff", 2: "Slower", 3: "Wider"}}),
    patch("Wide Strings", "Pads", 8, {left: ["Supersaw", {detune: 0.25, mix: 0.6}], right: ["Supersaw", {detune: 0.35, mix: 0.6}], fa: ["Filter", {cutoff: 2200, resonance: 0.05}], fb: ["Filter", {cutoff: 2200, resonance: 0.05}], env: ["Envelope", {attack: 300, sustain: 0.8, release: 900}], aa: ["Amp", {gain: -5}], ab: ["Amp", {gain: -5}]},
        ["left.output > fa.input", "right.output > fb.input", "fa.output > aa.input", "fb.output > ab.input", "env.output > aa.level > ab.level", "aa.output > out.left", "ab.output > out.right"],
        {links: [[1, "fa.cutoff", 0.25], [1, "fb.cutoff", 0.25], [2, "env.attack", 0.25], [3, "env.release", 0.2]], names: {1: "Cutoff", 2: "Slower", 3: "Longer"}}),
    patch("Glass Pad", "Pads", 8, {mod: ["Oscillator", {octave: 2}], lfo: ["Lfo", {rate: 0.15}], range: ["Range", {from: 0.1, to: 0.7, bipolar: true}], index: ["Multiply"], osc: ["Oscillator", {fmAmount: 0.2}], env: ["Envelope", {attack: 900, sustain: 0.9, release: 2500}], amp: ["Amp", {gain: 0}]},
        ["mod.sine > index.a", "lfo.output > range.input", "range.output > index.b", "index.output > osc.fm", "osc.sine > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "osc.fmAmount", 0.3], [2, "lfo.rate", 0.4]], names: {1: "Brighter", 2: "Speed"}}),
    patch("Wind", "Effects", 4, {noise: ["Noise", {pink: true}], lfo: ["Lfo", {rate: 0.13}], hold: ["SampleHold", {rate: 1.5, smooth: 1}], move: ["Mixer", {level1: 0.5, level2: 0.5}], filter: ["Filter", {mode: 1, cutoff: 500, resonance: 0.8, amount: 0.35, keyFollow: 1}], env: ["Envelope", {attack: 900, sustain: 1, release: 2000}], amp: ["Amp", {gain: 11}]},
        ["noise.output > filter.input", "lfo.output > move.input1", "hold.output > move.input2", "move.output > filter.cutoffInput", "filter.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "filter.resonance", 0.18], [2, "hold.rate", 0.3]], names: {1: "Whistle", 2: "Storm"}}),
    patch("Robot", "Effects", 1, {hold: ["SampleHold", {rate: 9}], osc: ["Oscillator"], filter: ["Filter", {cutoff: 300, resonance: 0.88, amount: 0.6}], env: ["Envelope", {attack: 2, sustain: 1, release: 100}], amp: ["Amp", {gain: -4}]},
        ["hold.output > filter.cutoffInput", "osc.pulse > filter.input", "filter.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "hold.rate", 0.3], [2, "hold.smooth", 1], [3, "filter.cutoff", 0.3]], names: {1: "Speed", 2: "Smooth", 3: "Cutoff"}}),
    patch("Laser", "Effects", 4, {drop: ["Envelope", {attack: 0.5, decay: 180, sustain: 0, release: 180}], range: ["Range", {from: 0, to: 48}], add: ["Add"], osc: ["Oscillator"], env: ["Envelope", {attack: 0.5, decay: 400, sustain: 0, release: 200}], amp: ["Amp"]},
        ["drop.output > range.input", "keys.pitch > add.a", "range.output > add.b", "add.output > osc.pitch", "osc.triangle > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "range.to", 0.12], [2, "drop.decay", 0.3]], names: {1: "Higher", 2: "Slower"}}),
    patch("Kick", "Drums", 1, {drop: ["Envelope", {attack: 0.5, decay: 45, sustain: 0, release: 45}], range: ["Range", {from: 33, to: 81}], osc: ["Oscillator"], env: ["Envelope", {attack: 0.5, decay: 380, sustain: 0, release: 380}], drive: ["Shaper", {drive: 6}], amp: ["Amp"]},
        ["drop.output > range.input", "range.output > osc.pitch", "osc.sine > drive.input", "drive.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "range.from", 0.05], [2, "env.decay", 0.15], [3, "drive.drive", 0.5]], names: {1: "Tune", 2: "Longer", 3: "Dirt"}}),
    patch("Snare", "Drums", 1, {tone: ["Oscillator", {fixed: true, semi: -5}], noise: ["Noise"], snap: ["Envelope", {attack: 0.5, decay: 170, sustain: 0, release: 170}], ring: ["Envelope", {attack: 0.5, decay: 90, sustain: 0, release: 90}], high: ["Filter", {mode: 2, steep: false, cutoff: 1500}], a: ["Amp"], b: ["Amp", {gain: -3}], mix: ["Mixer"]},
        ["tone.triangle > a.input", "ring.output > a.level", "noise.output > high.input", "high.output > b.input", "snap.output > b.level", "a.output > mix.input1", "b.output > mix.input2", "mix.output > out.left"],
        {links: [[1, "tone.semi", 0.4], [2, "snap.decay", 0.15], [3, "mix.level1", -0.6]], names: {1: "Tune", 2: "Longer", 3: "Less Tone"}}),
    patch("Hi-Hat", "Drums", 1, {noise: ["Noise"], filter: ["Filter", {mode: 2, cutoff: 7500, resonance: 0.3}], env: ["Envelope", {attack: 0.5, decay: 70, sustain: 0, release: 70}], amp: ["Amp"]},
        ["noise.output > filter.input", "filter.output > amp.input", "env.output > amp.level", ...tail],
        {links: [[1, "env.decay", 0.3], [2, "filter.cutoff", -0.2]], names: {1: "Open", 2: "Darker"}})
]
const classics = [
    patch("SH-101", "Classics", 1, {
        glide: ["Glide", {time: 60, tied: true}], sub: ["Oscillator", {octave: -1}], osc: ["Oscillator", {pulseWidth: 0.4}], noise: ["Noise"],
        mix: ["Mixer", {level1: 0.7, level2: 0.4, level3: 0.5, level4: 0}], lfo: ["Lfo", {rate: 5}], mod: ["Mixer", {level1: 0.8, level2: 0.1}],
        env: ["Envelope", {attack: 2, decay: 400, sustain: 0.3, release: 200}], filter: ["Filter", {cutoff: 300, resonance: 0.5, amount: 0.7, keyFollow: 0.5}],
        amp: ["Amp", {gain: -3}], bender: ["Value"], bend: ["Add"]
    }, ["keys.pitch > bend.a", "bender.output > bend.b", "bend.output > glide.input", "glide.output > osc.pitch > sub.pitch > filter.pitch",
        "sub.pulse > osc.sync > mix.input3", "osc.saw > mix.input1", "osc.pulse > mix.input2", "noise.output > mix.input4", "lfo.output > osc.width > mod.input2",
        "env.output > mod.input1 > amp.level", "mod.output > filter.cutoffInput", "mix.output > filter.input", "filter.output > amp.input", ...tail],
        {links: [[1, "filter.cutoff", 0.5], [2, "filter.resonance", 0.45], [3, "mod.level2", 0.6], [4, "env.decay", 0.3], [8, "bender.value", 12 / 256]],
            names: {1: "Cutoff", 2: "Reso", 3: "Wobble", 4: "Longer", 8: "Bend"}}),
    // measured against the circuit of Ro Mono 303: its five knobs from 0 to 10 are the macros from 0 to 100%
    patch("TB-303", "Classics", 1, {
        keys: ["Keys", {legato: true}], glide: ["Glide", {time: 101, tied: true}], osc: ["Oscillator", {pulseWidth: 0.477}], wave: ["Mixer", {level1: 1, level2: 0}],
        thin: ["Filter", {mode: 2, steep: false, cutoff: 89, resonance: 0, amount: 0}], filter: ["Filter", {cutoff: 245, resonance: 0.185, amount: 0}],
        env: ["Envelope", {attack: 1.5, decay: 473, sustain: 0, release: 60}], loud: ["Envelope", {attack: 3, decay: 12300, sustain: 0, release: 6}],
        hard: ["Value", {value: 0.78}], accented: ["Compare"], accent: ["Envelope", {attack: 7.9, decay: 338, sustain: 0, release: 60}],
        sweep: ["Mixer", {level1: 1, level2: 0}], level: ["Mixer", {level1: 0.26, level2: 0}], amp: ["Amp", {gain: 4}], drive: ["Shaper", {drive: 0}]
    }, ["keys.pitch > glide.input", "glide.output > osc.pitch", "osc.saw > wave.input1", "osc.pulse > wave.input2", "wave.output > thin.input", "thin.output > filter.input",
        "keys.velocity > accented.a", "hard.output > accented.b", "accented.gate > accent.gate", "env.output > sweep.input1", "accent.output > sweep.input2 > level.input2", "loud.output > level.input1",
        "sweep.output > filter.cutoffInput", "filter.output > amp.input", "level.output > amp.level", "amp.output > drive.input", "drive.output > out.left"], {
        links: [[1, "filter.cutoff", 0.283], [2, "filter.resonance", 0.784], [3, "filter.amount", 0.388], [3, "filter.cutoff", -0.111], [4, "env.decay", 0.25], [5, "sweep.level2", 0.393], [5, "level.level2", 0.666],
            [6, "wave.level1", -1], [6, "wave.level2", 0.483], [7, "drive.drive", 0.6]],
        names: {1: "Cutoff", 2: "Reso", 3: "Env Mod", 4: "Decay", 5: "Accent", 6: "Square", 7: "Dirt"}, macros: {1: 0.4, 2: 0.75, 3: 0.6, 4: 0.4, 5: 0.6}, down: {loud: 3}}),
    patch("Minimoog", "Classics", 1, {
        glide: ["Glide", {time: 80}], a: ["Oscillator", {octave: -1}], b: ["Oscillator", {octave: -1, fine: 7}], c: ["Oscillator", {octave: -2, fine: -5}], noise: ["Noise", {pink: true}],
        mix: ["Mixer", {level4: 0.03, level5: 0.2}], filter: ["Filter", {cutoff: 350, resonance: 0.25, amount: 0.5, keyFollow: 0.33}], env: ["Envelope", {attack: 5, decay: 700, sustain: 0.2}],
        loud: ["Envelope", {attack: 3, decay: 900, sustain: 0.7, release: 250}], amp: ["Amp", {gain: -4}]
    }, ["keys.pitch > glide.input", "glide.output > a.pitch > b.pitch > c.pitch > filter.pitch", "a.saw > mix.input1", "b.saw > mix.input2", "c.pulse > mix.input3", "noise.output > mix.input4",
        "amp.output > mix.input5", "mix.output > filter.input", "env.output > filter.cutoffInput", "filter.output > amp.input", "loud.output > amp.level", ...tail], {links: [[1, "filter.cutoff", 0.45], [2, "filter.resonance", 0.5], [3, "b.fine", 0.15], [4, "mix.level5", 0.6]], names: {1: "Cutoff", 2: "Reso", 3: "Detune", 4: "Feedback"}}),
    patch("ARP 2600", "Classics", 2, {
        a: ["Oscillator"], b: ["Oscillator", {semi: 7}], ring: ["Multiply"], noise: ["Noise"], hold: ["SampleHold", {rate: 7}], mix: ["Mixer", {level2: 0.5}], mod: ["Mixer", {level1: 0.5, level2: 0.6}],
        filter: ["Filter", {cutoff: 500, resonance: 0.6, amount: 0.6}], env: ["Envelope", {sustain: 0.4}], amp: ["Amp", {gain: -4}]
    }, ["a.sine > ring.a", "b.sine > ring.b", "ring.output > mix.input1", "a.saw > mix.input2", "noise.output > hold.input", "hold.output > mod.input1", "env.output > mod.input2 > amp.level",
        "mod.output > filter.cutoffInput", "mix.output > filter.input", "filter.output > amp.input", ...tail], {links: [[1, "filter.cutoff", 0.4], [2, "hold.rate", 0.3], [3, "mix.level1", -0.7]], names: {1: "Cutoff", 2: "Speed", 3: "Less Ring"}}),
    patch("MS-20", "Classics", 1, {
        a: ["Oscillator"], b: ["Oscillator", {octave: -1, fine: 6}], mix: ["Mixer"], high: ["Filter", {mode: 2, steep: false, cutoff: 120, resonance: 0.6}], low: ["Filter", {steep: false, cutoff: 700, resonance: 0.8, amount: 0.5}],
        dirt: ["Shaper", {drive: 10}], env: ["Envelope", {decay: 300, sustain: 0.3}], amp: ["Amp", {gain: -5}]
    }, ["a.saw > mix.input1", "b.pulse > mix.input2", "mix.output > high.input", "high.output > low.input", "env.output > low.cutoffInput > amp.level", "low.output > dirt.input", "dirt.output > amp.input", ...tail], {links: [[1, "low.cutoff", 0.4], [2, "high.cutoff", 0.4], [3, "dirt.drive", 0.5]], names: {1: "Low", 2: "High", 3: "Dirt"}}),
    patch("Prophet-5", "Classics", 5, {
        a: ["Oscillator"], b: ["Oscillator", {fine: 6}], poly: ["Multiply"], depth: ["Value", {value: 0.3}], mix: ["Mixer"], filter: ["Filter", {cutoff: 900, resonance: 0.3, amount: 0.4}],
        env: ["Envelope", {attack: 30, decay: 900}], loud: ["Envelope", {attack: 20, sustain: 0.8, release: 500}], amp: ["Amp", {gain: -8}]
    }, ["env.output > filter.cutoffInput > poly.a", "depth.output > poly.b", "poly.output > a.width", "a.pulse > mix.input1", "b.saw > mix.input2", "mix.output > filter.input", "filter.output > amp.input", "loud.output > amp.level", ...tail], {links: [[1, "filter.cutoff", 0.35], [2, "filter.resonance", 0.4], [3, "b.fine", 0.15]], names: {1: "Cutoff", 2: "Reso", 3: "Detune"}}),
    patch("Juno-60", "Classics", 6, {
        osc: ["Oscillator"], sub: ["Oscillator", {octave: -1}], lfo: ["Lfo", {rate: 0.6, wave: 1}], mix: ["Mixer", {level3: 0.4}], filter: ["Filter", {cutoff: 1200, amount: 0.3}],
        env: ["Envelope", {attack: 200, decay: 1500, sustain: 0.7, release: 900}], amp: ["Amp", {gain: -8}]
    }, ["lfo.output > osc.width", "sub.pulse > osc.sync > mix.input3", "osc.pulse > mix.input1", "osc.saw > mix.input2", "mix.output > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail], {links: [[1, "filter.cutoff", 0.35], [2, "filter.resonance", 0.5], [3, "lfo.rate", 0.4]], names: {1: "Cutoff", 2: "Reso", 3: "Speed"}}),
    patch("Trance Lead", "Leads", 8, {
        saws: ["Supersaw", {detune: 0.4, mix: 0.8}], filter: ["Filter", {cutoff: 3000, amount: 0.4}], env: ["Envelope", {sustain: 0.7, release: 400}], amp: ["Amp", {gain: -8}]
    }, ["saws.output > filter.input", "env.output > filter.cutoffInput > amp.level", "filter.output > amp.input", ...tail], {links: [[1, "filter.cutoff", 0.25], [2, "saws.detune", 0.4], [3, "env.release", 0.25]], names: {1: "Cutoff", 2: "Wider", 3: "Longer"}}),
    patch("DX Bells", "Keys", 8, {
        mod: ["Oscillator", {octave: 1, semi: 9, fine: 40}], car: ["Oscillator", {fmAmount: 0.4}], index: ["Multiply"], fall: ["Envelope", {attack: 0.5, decay: 1200, sustain: 0, release: 800}],
        env: ["Envelope", {attack: 0.5, decay: 4000, sustain: 0, release: 1500}], amp: ["Amp", {gain: -6}]
    }, ["mod.sine > index.a", "fall.output > index.b", "index.output > car.fm", "car.sine > amp.input", "env.output > amp.level", ...tail], {links: [[1, "car.fmAmount", 0.4], [2, "fall.decay", 0.2]], names: {1: "Brighter", 2: "Longer"}})
]
writeFileSync("presets.json", JSON.stringify({license: "CC0-1.0", presets: [...lessons, ...sounds, ...classics]}, null, 1))
const plugin = JSON.parse(readFileSync("plugin.json", "utf8"))
const starts = plugin.createBoxes.filter(({into}) => into === "modules")
const places = layout(Object.fromEntries(starts.map(({id: label, box}) => [label, box.slice(box.indexOf(":") + 1, -3)])),
    plugin.createBoxes.filter(({into}) => into === "connections").map(({values: {source, target}}) => [source.target, source.field, target.target, target.field]))
starts.forEach(({id: label, values}) => Object.assign(values, places[label]))
writeFileSync("plugin.json", JSON.stringify(plugin, null, 1))
