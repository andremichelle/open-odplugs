import type {int} from "@opendaw/lib-std"

// The line of Xenon's page: noise moves it as far as the sample is loud, the grains excite it
export const PeakColumns = 2048
const ActivityColumns = 512
const Cyan = [0.18, 0.9, 1.0]
const Vertex = "#version 300 es\nin vec2 position;\nvoid main() {gl_Position = vec4(position, 0.0, 1.0);}"
const Fragment = `#version 300 es
precision highp float;
uniform sampler2D peaks;
uniform sampler2D activity;
uniform vec2 size;
uniform float scale;
uniform float time;
uniform vec3 hue;
uniform vec2 range;
uniform float dropping;
uniform float loaded;
out vec4 fragment;
float hash(vec2 p) {p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y);}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p), u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), u.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), u.x), u.y);
}
float fbm(vec2 p) {float v = 0.0, a = 0.5; for (int i = 0; i < 4; i++) {v += a * noise(p); p = p * 2.03 + 17.0; a *= 0.5;} return v;}
float amplitude(float x) {vec2 p = texture(peaks, vec2(clamp(x, 0.0, 1.0), 0.5)).rg * 2.0 - 1.0; return max(abs(p.x), abs(p.y)) * loaded + 0.02;}
float act(float x) {return 1.6 * (1.0 - exp(-texture(activity, vec2(clamp(x, 0.0, 1.0), 0.5)).r * 2.5));}
float line(float x, float span) {
    return (fbm(vec2(x * 48.0 + time * 0.6, time * 1.4)) - 0.5) * 2.4 * amplitude(x) * span * (0.35 + act(x));
}
void main() {
    vec2 pixel = gl_FragCoord.xy;
    float x = pixel.x / size.x;
    float span = size.y * 0.42;
    float y = pixel.y - size.y * 0.5;
    float radius = 14.0 * scale;
    float a = act(x);
    float d = 1e9;
    for (int j = -6; j <= 6; j++) {
        float dx = float(j) * radius / 6.0;
        d = min(d, length(vec2(dx, y - line(x + dx / size.x, span))));
    }
    float center = line(x, span);
    float haze = fbm(vec2(x * 22.0, y / span * 2.0 - time * 1.2)) * exp(-abs(y - center) / (10.0 * scale)) * (0.15 + 0.5 * a) * amplitude(x);
    float core = exp(-d / (1.0 * scale));
    float glow = exp(-d / (7.0 * scale * (1.0 + 0.8 * a))) * 0.6;
    vec3 color = hue * (glow + haze + core * 0.6) + vec3(core * (0.3 + 0.4 * a));
    float marker = abs(pixel.x - range.x * size.x);
    color += hue * exp(-marker / (0.6 * scale)) * 0.3 * loaded;
    float spray = 1.0 - smoothstep(range.y * 0.6, range.y + 0.004, abs(x - range.x));
    color += hue * spray * 0.012 * loaded;
    color *= mix(1.0, 0.22, dropping);
    color = 1.0 - exp(-color * 1.35);
    fragment = vec4(color, clamp(max(color.r, max(color.g, color.b)) * 1.2, 0.0, 1.0));
}`

export type Grain = {readonly place: number, readonly width: number, readonly level: number}
export type Look = {readonly position: number, readonly spray: number, readonly loaded: boolean, readonly dropping: number, readonly grains: ReadonlyArray<Grain>}
export type Line = {setPeaks(peaks: Float32Array): void, render(seconds: number, scale: number, look: Look): void}

// null where the browser has no WebGL
export const createLine = (canvas: HTMLCanvasElement): Line | null => {
    const gl = canvas.getContext("webgl2", {premultipliedAlpha: true, antialias: false})
    if (gl === null) {return null}
    const program = gl.createProgram()
    for (const [type, source] of [[gl.VERTEX_SHADER, Vertex], [gl.FRAGMENT_SHADER, Fragment]] as const) {
        const shader = gl.createShader(type)
        if (shader === null) {return null}
        gl.shaderSource(shader, source)
        gl.compileShader(shader)
        gl.attachShader(program, shader)
    }
    gl.linkProgram(program)
    if (gl.getProgramParameter(program, gl.LINK_STATUS) !== true) {return null}
    gl.useProgram(program)
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW)
    const location = gl.getAttribLocation(program, "position")
    gl.enableVertexAttribArray(location)
    gl.vertexAttribPointer(location, 2, gl.FLOAT, false, 0, 0)
    const texture = (unit: int, width: int): void => {
        gl.activeTexture(gl.TEXTURE0 + unit)
        gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(width * 4).fill(127))
    }
    texture(0, PeakColumns)
    texture(1, ActivityColumns)
    const uniform = (name: string): WebGLUniformLocation | null => gl.getUniformLocation(program, name)
    gl.uniform1i(uniform("peaks"), 0)
    gl.uniform1i(uniform("activity"), 1)
    gl.uniform3fv(uniform("hue"), Cyan)
    const [size, scaling, time, range, dropping, loaded] = ["size", "scale", "time", "range", "dropping", "loaded"].map(uniform)
    const activity = new Float32Array(ActivityColumns)
    const bytes = new Uint8Array(ActivityColumns * 4)
    return {
        // from 0 to 1 for each column
        setPeaks: peaks => {
            const most = Math.max(1.0e-3, ...peaks)
            const data = new Uint8Array(PeakColumns * 4)
            peaks.forEach((peak, column) => {
                data[column * 4] = Math.round((1.0 - peak / most) * 127.5)
                data[column * 4 + 1] = Math.round((1.0 + peak / most) * 127.5)
            })
            gl.activeTexture(gl.TEXTURE0)
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, PeakColumns, 1, gl.RGBA, gl.UNSIGNED_BYTE, data)
        },
        render: (seconds, scale, look) => {
            activity.fill(0.0)
            for (const {place, width, level} of look.grains) {
                const spread = Math.max(width, 0.004)
                const from = Math.max(0, Math.floor((place - spread * 3.0) * ActivityColumns))
                const to = Math.min(ActivityColumns - 1, Math.ceil((place + spread * 3.0) * ActivityColumns))
                for (let column = from; column <= to; column++) {
                    const distance = (column / ActivityColumns - place) / spread
                    activity[column] += level * Math.exp(-distance * distance)
                }
            }
            activity.forEach((value, column) => bytes[column * 4] = Math.min(255, Math.round(value / 2.5 * 255.0)))
            gl.activeTexture(gl.TEXTURE1)
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, ActivityColumns, 1, gl.RGBA, gl.UNSIGNED_BYTE, bytes)
            gl.viewport(0, 0, canvas.width, canvas.height)
            gl.uniform2f(size, canvas.width, canvas.height)
            gl.uniform1f(scaling, scale)
            gl.uniform1f(time, seconds)
            gl.uniform2f(range, look.position, look.spray * 0.5)
            gl.uniform1f(dropping, look.dropping)
            gl.uniform1f(loaded, look.loaded ? 1.0 : 0.0)
            gl.clearColor(0, 0, 0, 0)
            gl.clear(gl.COLOR_BUFFER_BIT)
            gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
        }
    }
}
