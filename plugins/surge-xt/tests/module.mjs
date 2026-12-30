// node tests/module.mjs [module.wasm] : drives the finished module like openDAW does, several devices in one memory. The engine is C++, so
// what can go wrong lies between it and the module: memory that belongs to another instance, order of values, full memory.
import {readFileSync} from "node:fs"
import {test} from "node:test"
import assert from "node:assert/strict"

const root = new URL("../", import.meta.url)
const file = process.env.MODULE ?? new URL("dist/opendaw_surge_xt.wasm", root)
const json = name => JSON.parse(readFileSync(new URL(name, root), "utf8"))
const presets = new Map(json("presets.json").presets.map(preset => [preset.name, preset.values]))
const fields = new Map()
const walk = (list, keys, names) => Object.entries(list).forEach(([key, field]) => {
    if (keys.length === 0 && Number(key) < 10) {return}
    const path = [...keys, Number(key)], name = [...names, field.name]
    if (field.type === "object") {walk(field.class.fields, path, name)} else {fields.set(path.join(","), {...field, path: name.join(".")})}
})
walk(json("schema.json")[0].class.fields, [], [])

const module = new WebAssembly.Module(readFileSync(file))
const info = (() => {
    const bytes = new Uint8Array(WebAssembly.Module.customSections(module, "dylink.0")[0])
    let pos = 1
    const varint = () => {
        let result = 0, shift = 0, byte
        do {
            byte = bytes[pos++]
            result |= (byte & 127) << shift
            shift += 7
        } while (byte & 128)
        return result
    }
    varint()
    const memory = varint()
    varint()
    return {memory, table: varint()}
})()

const load = jobs => {
    const memory = new WebAssembly.Memory({initial: 256, maximum: 65536}), table = new WebAssembly.Table({initial: info.table + 16, element: "anyfunc"})
    let top = 65536
    const alloc = size => {
        const at = top
        top = (top + size + 65535) & ~65535
        const missing = top / 65536 - memory.buffer.byteLength / 65536
        if (missing > 0) {memory.grow(missing)}
        return at
    }
    const constant = value => new WebAssembly.Global({value: "i32", mutable: false}, value)
    const stack = alloc(262144), host = {}
    const env = {memory, __indirect_function_table: table, __memory_base: constant(alloc(info.memory)), __table_base: constant(16),
        __stack_pointer: new WebAssembly.Global({value: "i32", mutable: true}, stack + 262144)}
    for (const {module: from, name, kind} of WebAssembly.Module.imports(module)) {
        if (from === "env" && kind === "function") {
            env[name] = name === "host_panic"
                ? (at, size) => {throw new Error(Buffer.from(new Uint8Array(memory.buffer, at, size)).toString())}
                : name === "host_job_submit" ? (...args) => jobs?.submit(memory, args) ?? 0
                : name === "host_job_poll" ? job => jobs?.poll(memory, job) ?? -2
                : (...args) => host[name]?.(...args) ?? 0
        }
    }
    const exports = new WebAssembly.Instance(module, {env}).exports
    exports.__wasm_apply_data_relocs?.()
    exports.__wasm_call_ctors?.()
    const view = () => new DataView(memory.buffer)
    const keysAt = (at, size) => [...new Uint16Array(memory.buffer, at, size)].join(",")
    const bytes = array => {
        const at = alloc(array.byteLength)
        new Uint8Array(memory.buffer, at, array.byteLength).set(new Uint8Array(array.buffer, array.byteOffset, array.byteLength))
        return at
    }
    const text = alloc(1 << 20)

    const create = values => {
        const size = exports.state_size(48000), state = alloc(size)
        const descriptor = alloc(64), outputs = alloc(8), left = alloc(512), right = alloc(512), events = alloc(40 * 1024), block = alloc(64)
        const ids = [new Map(), new Map(), new Map()], samples = new Map(), queue = []
        let count = [0, 0, 0], side = null, frame = 0, level = 0, playing = false
        const bind = kind => (at, length) => {
            ids[kind].set(fields.get(keysAt(at, length)).path, count[kind])
            return count[kind]++
        }
        view().setUint32(outputs, left, true)
        view().setUint32(outputs + 4, right, true)
        ;[128, 0, 0, 2, outputs, 0, 0, state, 1024, events, 0, 0, 1, block].forEach((value, at) => view().setUint32(descriptor + at * 4, value, true))
        view().setFloat32(descriptor + 56, 48000, true)
        const enter = () => Object.assign(host, {
            host_bind_parameter: bind(0), host_observe_field: bind(1), host_observe_sample: bind(2),
            host_base_frequency: () => 440, host_first_update_position: () => Infinity, host_next_update_position: () => Infinity,
            host_bind_broadcast: () => 0, host_broadcast_ptr: () => level,
            host_resolve_input: (_id, out) => {
                if (side === null) {return 0}
                view().setUint32(out, side, true)
                view().setUint32(out + 4, side + 512, true)
                view().setUint32(out + 8, 128, true)
                return 1
            },
            host_resolve_sample: (handle, out) => {
                const {at, frames, channels, rate} = samples.get(handle)
                view().setUint32(out, at, true)
                view().setUint32(out + 4, frames, true)
                view().setUint32(out + 8, channels, true)
                view().setFloat32(out + 12, rate, true)
                view().setUint32(out + 16, 0, true)
                return 1
            },
            host_pull_events: (from, _to, _flags, out) => queue.splice(0).map(({kind, id, pitch, velocity}, index) => {
                const at = out + index * 40, v = view()
                v.setFloat64(at, from, true)
                v.setUint32(at + 8, 0, true)
                v.setUint32(at + 12, kind, true)
                v.setUint32(at + 16, id, true)
                v.setUint32(at + 20, pitch, true)
                v.setFloat32(at + 24, velocity, true)
                v.setFloat32(at + 28, 0, true)
            }).length
        })
        const set = (path, value, modulation = NaN) => {
            enter()
            const field = [...fields.values()].find(field => field.path === path)
            if (ids[0].has(path)) {
                exports.parameter_changed(state, ids[0].get(path), field.type === "float32" ? 2 : field.type === "int32" ? 1 : 3, Number(value), modulation)
            } else if (field.type === "string") {
                const encoded = new TextEncoder().encode(value)
                new Uint8Array(memory.buffer, text, encoded.length).set(encoded)
                exports.field_changed(state, ids[1].get(path), 3, text, encoded.length)
            } else {
                const bits = new DataView(new ArrayBuffer(4))
                if (field.type === "float32") {bits.setFloat32(0, value)} else {bits.setInt32(0, Number(value))}
                exports.field_changed(state, ids[1].get(path), field.type === "int32" ? 0 : field.type === "float32" ? 1 : 2, bits.getUint32(0), 0)
            }
        }
        enter()
        new Uint8Array(memory.buffer, state, size).fill(0)
        exports.init(state, 48000)
        const all = {}
        for (const {path, type, value} of fields.values()) {if (type !== "pointer") {all[path] = value ?? ""}}
        for (const [path, value] of Object.entries({...all, ...values})) {if (ids[0].has(path) || ids[1].has(path)) {set(path, value)}}
        level = alloc(16)
        return {
            set, state,
            on: (id, pitch, velocity = 0.8) => queue.push({kind: 0, id, pitch, velocity}),
            off: id => queue.push({kind: 1, id, pitch: 0, velocity: 0}),
            choke: () => queue.push({kind: 3, id: 0, pitch: 0, velocity: 0}),
            play: value => {playing = value},
            reset: () => {
                enter()
                exports.reset(state)
            },
            sample: (path, channels, rate = 48000) => {
                enter()
                if (channels === null) {return exports.sample_changed(state, ids[2].get(path), 0, 0)}
                const planar = new Float32Array(channels.length * channels[0].length)
                channels.forEach((channel, index) => planar.set(channel, index * channel.length))
                samples.set(samples.size + 1, {at: bytes(planar), frames: channels[0].length, channels: channels.length, rate})
                exports.sample_changed(state, ids[2].get(path), samples.size, 1)
            },
            meter: () => [...new Float32Array(memory.buffer, level, 4)],
            peak: () => exports.surge_memory(state) / 1048576,
            poison: () => new Uint8Array(memory.buffer, state, size).fill(0xa5),
            render: (blocks, input = null) => {
                const result = new Float32Array(blocks * 128)
                for (let index = 0; index < blocks; index++) {
                    enter()
                    if (input !== null) {
                        side ??= alloc(1024)
                        for (let at = 0; at < 128; at++) {
                            const value = input(frame + at)
                            view().setFloat32(side + at * 4, value, true)
                            view().setFloat32(side + 512 + at * 4, value, true)
                        }
                    }
                    const v = view(), pulse = frame * 0.04
                    v.setUint32(block + 4, playing ? 1 : 0, true)
                    v.setFloat64(block + 8, pulse, true)
                    v.setFloat64(block + 16, pulse + 5.12, true)
                    v.setUint32(block + 44, 128, true)
                    v.setFloat32(block + 48, 120, true)
                    exports.process(descriptor)
                    frame += 128
                    result.set(new Float32Array(memory.buffer, left, 128), index * 128)
                }
                assert(result.every(value => Math.abs(value) < 8), "not a number, or far too loud")
                return result
            }
        }
    }
    return create
}

const rms = signal => Math.sqrt(signal.reduce((sum, value) => sum + value * value, 0) / signal.length)
const db = signal => 20 * Math.log10(rms(signal) + 1e-9)
const pitch = signal => { // by its rising zeros
    const zeros = []
    for (let at = 1; at < signal.length; at++) {
        if (signal[at - 1] < 0 && signal[at] >= 0) {zeros.push(at - signal[at] / (signal[at] - signal[at - 1]))}
    }
    return 48000 * (zeros.length - 1) / (zeros.at(-1) - zeros[0])
}
const sine = {"a.osc1.type": 1, "a.osc1.p1": 0, "a.osc1.p2": 0.5, "a.osc1.p3": 0, "a.osc1.p4": 0, "a.osc1.p5": 1, "a.osc1.p6": 0, "a.osc1.p7": 0, "a.osc1.retrigger": true, "a.drift": 0}
const listen = (device, key = 69, blocks = 100) => {
    device.on(1, key)
    device.render(20)
    const result = device.render(blocks)
    device.off(1)
    device.render(200)
    return result
}

test("a removed device takes nothing with it", () => {
    const create = load(), names = ["Init Saw", "Korg Triton", "13 Duophony"].filter(name => presets.has(name))
    for (const values of [...names.map(name => presets.get(name)), {"fx1.type": 14, "a.osc1.type": 7}, {"fx1.type": 15, "a.waveshaper": 9}]) {
        const alone = load()(values), first = create(values), second = create(values)
        first.on(1, 60)
        first.render(20)
        first.poison()
        const third = create(values)
        for (const device of [alone, second, third]) {device.on(1, 57)}
        const wanted = db(alone.render(200)), signals = [second.render(200), third.render(200)]
        for (const signal of signals) {assert(Math.abs(db(signal) - wanted) < 3, `${db(signal)} is not ${wanted}`)}
    }
})

test("devices do not hear each other", () => {
    const create = load(), one = create(sine), other = create(sine), alone = load()(sine)
    one.on(1, 69)
    alone.on(1, 69)
    other.on(1, 40)
    for (let block = 0; block < 100; block++) {
        const [mine, wanted] = [one.render(1), alone.render(1)]
        other.render(1)
        assert.deepEqual(mine, wanted)
    }
})

test("notes start, stop and are choked", () => {
    const device = load()({...sine})
    assert.equal(rms(device.render(10)), 0)
    assert(Math.abs(pitch(listen(device)) - 440) < 0.5)
    assert(db(device.render(20)) < -90)
    device.on(1, 60)
    device.on(2, 64)
    device.render(20)
    assert.equal(device.meter()[2], 2)
    device.choke()
    device.render(40)
    assert(db(device.render(20)) < -90, "choke")
    device.on(3, 60)
    device.render(20)
    device.reset()
    assert(db(device.render(20)) < -90, "reset")
    assert(db(listen(device)) > -40, "after a reset")
})

test("parameters move while a note plays, modulation adds to them", () => {
    const device = load()({...sine})
    device.on(1, 69)
    const loud = db(device.render(60))
    device.set("volume", -20)
    device.render(20)
    const quiet = db(device.render(60))
    assert(loud - quiet > 14, `${loud} ${quiet}`)
    device.set("volume", -20, 0.2)
    device.render(20)
    assert(db(device.render(60)) - quiet > 3)
})

test("scales and frequency of the studio", () => {
    const device = load()({...sine})
    device.set("scale", "! x.scl\n!\nquarter\n 24\n!\n" + Array.from({length: 24}, (_, at) => ` ${(at + 1) * 50}.0`).join("\n") + "\n")
    const quarter = pitch(listen(device, 61)) / pitch(listen(device, 60))
    assert(Math.abs(1200 * Math.log2(quarter) - 50) < 2, `${1200 * Math.log2(quarter)} cent`)
    for (const wrong of ["", "nonsense", "! x\n!\n\n 12\n 1/0\n", "\u0000\u0001", "9".repeat(5000)]) {
        device.set("scale", wrong)
        device.set("keyboardMapping", wrong)
        assert(Math.abs(pitch(listen(device)) - 440) < 1, `after ${JSON.stringify(wrong.slice(0, 20))}`)
    }
})

test("scripts that fail or never end leave the device playing", () => {
    for (const formula of ["", "function process(state) error('x') end", "}{", "function process(state) local t={} for i=1,1e9 do t[i]=i end end", "function process(state) while true do end end",
        "function process(state) state.big=(state.big or 'x')..(state.big or 'x') state.output=0 return state end"]) {
        const device = load()({...sine, "a.lfo1.type": 9, "a.lfo1.formula": formula, modulation: "lfo1 a_osc1_pitch 0.01"})
        assert(db(listen(device)) > -40, formula)
    }
})

// the host's side of the jobs with the real worker, a job is done one poll later
const worker = () => {
    const module = new WebAssembly.Module(readFileSync(new URL("dist/surge_tables.wasm", root)))
    const {memory, alloc, ...methods} = new WebAssembly.Instance(module, {}).exports
    const jobs = new Map()
    let last = 0
    return {
        count: () => last,
        submit: (outer, [, method, methodSize, parts, count, output, capacity]) => {
            const name = Buffer.from(new Uint8Array(outer.buffer, method, methodSize)).toString()
            const view = new DataView(outer.buffer)
            const input = Buffer.concat(Array.from({length: count}, (_, index) =>
                new Uint8Array(outer.buffer, view.getUint32(parts + index * 8, true), view.getUint32(parts + index * 8 + 4, true))))
            const from = alloc(input.length), to = alloc(capacity)
            new Uint8Array(memory.buffer, from, input.length).set(input)
            const size = methods[name](from, input.length, to, capacity)
            jobs.set(++last, {output, answer: size < 0 ? null : new Uint8Array(memory.buffer, to, size).slice()})
            return last
        },
        poll: (outer, job) => {
            const {output, answer} = jobs.get(job)
            jobs.delete(job)
            if (answer === null) {return -2}
            new Uint8Array(outer.buffer, output, answer.length).set(answer)
            return answer.length
        }
    }
}

test("a wavetable script is played, a broken one leaves the table", () => {
    const quiet = "function generate(wt) local r={} for i=1,wt.sample_count do r[i]=0 end return r end"
    const play = script => {
        const jobs = worker()
        const device = load(jobs)({...sine, "a.osc1.type": 2, "a.osc1.script": script, "a.osc1.scriptSize": 8, "a.osc1.scriptFrames": 20})
        const before = db(listen(device))
        return {level: db(listen(device)), before, jobs: jobs.count()}
    }
    assert(play("").level > -40)
    const silent = play(quiet)
    assert(silent.jobs > 5, `${silent.jobs} jobs`)
    assert(silent.level < -80, `${silent.level} dB`)
    assert(play("function generate(wt) error('x') end").level > -40)
})

test("a dropped sample is a wavetable or plays once", () => {
    const create = load(), table = new Float32Array(2048 * 4).map((_, at) => Math.sin(at / 2048 * 2 * Math.PI))
    const device = create({"a.osc1.type": 2, "a.osc1.retrigger": true, "a.drift": 0})
    device.sample("a.osc1.sample", [table])
    assert(Math.abs(pitch(listen(device)) - 440) < 1)
    device.sample("a.osc1.sample", [new Float32Array(30000).map((_, at) => Math.sin(at / 20)), new Float32Array(30000)], 44100)
    assert(db(listen(device, 60, 20)) > -50)
    device.sample("a.osc1.sample", null)
    listen(device)
    device.sample("a.osc1.sample", [new Float32Array(3e6).map((_, at) => at % 100 / 100)])
    listen(device)
    device.sample("a.osc1.sample", [new Float32Array(1)])
    listen(device)
})

test("the sidechain reaches the vocoder, the impulse the convolution", () => {
    const create = load(), noise = at => Math.sin(at * at * 0.37) * 0.5
    const device = create({"fx1.type": 10, "fx1.p1": 0.64, "fx1.p2": 0.1, "fx1.p3": 0.5, "fx1.p4": 0.5, "fx1.p6": 0.995, "fx1.p7": 0.285, "fx1.p8": 0.818, "fx1.p9": 0.005, "fx1.p10": 0.5, "fx1.p11": 0.5, "fx1.p12": 1})
    device.on(1, 45)
    device.render(100, () => 0)
    const silent = db(device.render(100, () => 0)), speaking = db(device.render(100, noise))
    assert(speaking > silent + 6, `${silent} ${speaking}`)
    const room = create({...sine, "fx1.type": 31})
    room.sample("fx1.impulse", [new Float32Array(48000).map((_, at) => noise(at) * Math.exp(-at / 8000)), new Float32Array(48000)])
    assert(db(listen(room)) > -60)
    room.sample("fx1.impulse", [new Float32Array(48000 * 60), new Float32Array(48000 * 60)])
    assert(room.peak() < 64)
    listen(room)
})

test("memory runs out without a stop", () => {
    const heavy = [15, 27, 11, 31, 30], values = {}
    for (let slot = 1; slot <= 16; slot++) {values[`fx${slot}.type`] = heavy[slot % heavy.length]}
    const device = load()({...sine, ...values})
    device.render(10)
    assert(device.meter()[3] > 0, "some are refused")
    for (let slot = 1; slot <= 16; slot++) {device.set(`fx${slot}.type`, 0)}
    device.set("fx16.type", 15)
    device.render(10)
    assert.equal(device.meter()[3], 0)
    device.set("fx16.type", 0)
    assert(db(listen(device)) > -40)
})
