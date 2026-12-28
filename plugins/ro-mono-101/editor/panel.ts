// The panel of the SH-101, drawn from the measurements of ro-mono-101 (docs/panel.json, plugin/HardwareView.cpp).
// Everything is in millimetres of the real panel. The controls are narrower and stand closer together than on the
// original, and its controller section (volume, portamento, bender) follows as the last one.
// It is seen from straight above and lit from the bottom edge: shadows fall up, faces turned down are light.

export const Top = 38.0 // of the shown strip on the real panel, all y are the panel's own
export const Height = 88.0

export type Point = Readonly<{ x: number, y: number }>
export type Box = Point & Readonly<{ width: number, height: number }>
export type Stripe = "green" | "orange"
export type Slider = Readonly<{ field: string, x: number, stripe: Stripe, short: boolean }>
export type Turn = Readonly<{ field: string, x: number, y: number }>
export type Stack = Readonly<{ field: string, x: number, detents: ReadonlyArray<number>, labels: ReadonlyArray<Box> }>
export type Row = Readonly<{ field: string, x: number, y: number }>

const Sections = [
    {title: "", width: 22.0},
    {title: "MODULATOR", width: 43.0},
    {title: "VCO", width: 66.0},
    {title: "SOURCE MIXER", width: 63.0},
    {title: "VCF", width: 53.0},
    {title: "VCA", width: 17.0},
    {title: "ENV", width: 59.0},
    {title: "CONTROLLER", width: 81.0}
] as const
const starts = Sections.map((_, index) => Sections.slice(0, index).reduce((sum, {width}) => sum + width, 0.0))
const [tune, modulator, vco, mixer, vcf, vca, env, controller] = starts
export const Width = starts[7] + Sections[7].width

const Pitch = 9.4 // from slider to slider, with one scale between them
const First = 7.6 // the first slider of a section
const slider = (field: string, x: number, stripe: Stripe, short: boolean = false): Slider => ({field, x, stripe, short})
const bendX = controller + 53.1

export const Sliders: ReadonlyArray<Slider> = [
    slider("lfoRate", modulator + First, "green"),
    slider("vcoMod", vco + First, "orange"),
    slider("pulseWidth", vco + 43.9, "orange"),
    slider("pulseLevel", mixer + First, "green"),
    slider("sawLevel", mixer + First + Pitch, "green"),
    slider("subLevel", mixer + First + Pitch * 2.0, "green"),
    slider("noiseLevel", mixer + 55.3, "green"),
    slider("vcfFreq", vcf + First, "orange"),
    slider("vcfRes", vcf + First + Pitch, "orange"),
    slider("vcfEnv", vcf + First + Pitch * 2.0, "orange"),
    slider("vcfMod", vcf + First + Pitch * 3.0, "orange"),
    slider("vcfKybd", vcf + First + Pitch * 4.0, "orange"),
    slider("attack", env + 23.2, "orange"),
    slider("decay", env + 23.2 + Pitch, "orange"),
    slider("sustain", env + 23.2 + Pitch * 2.0, "orange"),
    slider("release", env + 23.2 + Pitch * 3.0, "orange"),
    slider("bendVco", bendX, "orange", true),
    slider("bendVcf", bendX + Pitch, "orange", true),
    slider("lfoModDepth", bendX + Pitch * 2.0, "orange", true)
]
export type Track = Readonly<{ channel: number, bottom: number, full: number, zero: number, half: number, width: number, height: number }>
const Long: Track = {channel: 61.9, bottom: 112.2, full: 71.45, zero: 102.65, half: 2.9, width: 4.8, height: 14.5}
const Short: Track = {channel: 61.9, bottom: 97.0, full: 69.2, zero: 89.4, half: 2.9, width: 4.8, height: 12.5}
export const track = ({short}: { short: boolean }): Track => short ? Short : Long

export const Knobs: ReadonlyArray<Turn> = [
    {field: "tune", x: tune + 11.0, y: 85.55},
    {field: "volume", x: controller + 11.5, y: 75.5},
    {field: "portamento", x: controller + 32.5, y: 75.5}
]
const Wave: Turn = {field: "lfoWave", x: modulator + 26.6, y: 85.6}
const Range: Turn = {field: "range", x: vco + 26.2, y: 85.6}
export const Rotaries: ReadonlyArray<Turn & { labels: ReadonlyArray<Box> }> = [
    {
        ...Wave, labels: [
            {x: Wave.x - 12.6, y: 73.2, width: 6.0, height: 5.6}, {x: Wave.x - 6.2, y: 70.2, width: 6.6, height: 5.0},
            {x: Wave.x + 1.2, y: 70.6, width: 12.0, height: 3.8}, {x: Wave.x + 7.0, y: 74.4, width: 9.0, height: 3.8}
        ]
    },
    {
        ...Range, labels: [
            {x: Range.x - 12.0, y: 73.6, width: 5.2, height: 5.0}, {x: Range.x - 5.4, y: 70.4, width: 5.0, height: 5.0},
            {x: Range.x + 1.0, y: 70.4, width: 5.0, height: 5.0}, {x: Range.x + 6.8, y: 73.6, width: 4.6, height: 5.0}
        ]
    }
]
export const Detents: ReadonlyArray<number> = [-45.0, -15.0, 15.0, 45.0].map(degrees => degrees * Math.PI / 180.0)

const pwmX = vco + 53.3
const subX = mixer + 35.8
const vcaX = vca + 12.4
const triggerX = env + 13.8
const beside = (x: number, width: number, rows: ReadonlyArray<readonly [number, number]>): ReadonlyArray<Box> =>
    rows.map(([y, height]) => ({x, y, width, height}))
const Three = [83.2, 86.9, 90.6]
export const Stacks: ReadonlyArray<Stack> = [
    {field: "pwmSource", x: pwmX, detents: Three, labels: beside(pwmX + 3.0, 9.0, [[75.6, 9.0], [85.0, 8.0], [93.4, 8.6]])},
    {field: "subMode", x: subX, detents: Three, labels: beside(subX + 3.0, 9.8, [[70.6, 10.4], [81.0, 10.2], [91.4, 10.4]])},
    {field: "vcaMode", x: vcaX, detents: [84.9, 88.9], labels: beside(vcaX - 11.6, 8.6, [[79.0, 8.4], [87.6, 8.6]])},
    {field: "trigger", x: triggerX, detents: Three, labels: beside(triggerX - 12.8, 9.7, [[73.0, 9.0], [84.4, 5.2], [94.2, 5.0]])}
]
const RowPitch = 5.6
export const Rows: ReadonlyArray<Row> = [
    {field: "transpose", x: controller + 11.5, y: 104.0},
    {field: "portaMode", x: controller + 32.5, y: 104.0}
]
export const RowSize = {width: 17.0, height: 5.6, pitch: RowPitch} as const
export const RateLamp: Box = {x: modulator + First - 2.2, y: 116.2, width: 4.4, height: 2.0}
export const Lever: Box = {x: bendX + Pitch - 17.0, y: 104.4, width: 34.0, height: 8.6}
export const Push: Box = {x: bendX + Pitch * 2.0 - 3.0, y: 97.2, width: 6.0, height: 7.0} // the arrow above the lever

export const KnobReach = 7.8 // half the side of the area a knob is turned on
export const Shade = 4.0 // how far the canvas of a cap or a knob reaches beyond its area, for the shadow
const Print = "#d0cfc9"
const Panel = "#6e6c67"
const Stripes = {green: "#5dc25a", orange: "#f08a2e", yellow: "#e6cf55"} as const

const vertical = (g: CanvasRenderingContext2D, from: number, to: number, first: string, last: string): CanvasGradient => {
    const gradient = g.createLinearGradient(0.0, from, 0.0, to)
    gradient.addColorStop(0.0, first)
    gradient.addColorStop(1.0, last)
    return gradient
}

const disc = (g: CanvasRenderingContext2D, x: number, y: number, radius: number): void => {
    g.beginPath()
    g.arc(x, y, radius, 0.0, Math.PI * 2.0)
}

const rounded = (g: CanvasRenderingContext2D, x: number, y: number, width: number, height: number, radius: number): void => {
    g.beginPath()
    g.roundRect(x, y, width, height, radius)
}

/** text of `capHeight` around `x` and `y`, as wide as on the panel where `width` is given */
const text = (g: CanvasRenderingContext2D, value: string, x: number, y: number, capHeight: number, width?: number): void => {
    g.save()
    g.translate(x, y + capHeight * 0.5)
    g.font = `700 ${capHeight / 0.717}px "Helvetica Neue", Helvetica, Arial, sans-serif`
    if (width !== undefined) {g.scale(Math.min(1.3, Math.max(0.75, width / g.measureText(value).width)), 1.0)}
    g.textAlign = "center"
    g.fillStyle = Print
    g.fillText(value, 0.0, 0.0)
    g.restore()
}

const line = (g: CanvasRenderingContext2D, x: number, points: ReadonlyArray<readonly [number, number]>, width: number = 0.45): void => {
    g.strokeStyle = Print
    g.lineWidth = width
    g.beginPath()
    points.forEach(([dx, y]) => g.lineTo(x + dx, y))
    g.stroke()
}

const Pixel = Height / 192.0

/** the notch across below the titles: its upper edge catches the light, a pixel (two of a Retina display) right above the dark */
const notch = (g: CanvasRenderingContext2D, y: number): void => {
    const top = Top + Math.round((y - Top) / Pixel) * Pixel
    g.fillStyle = "#7f7d77"
    g.fillRect(0.0, top, Width, Pixel)
    g.fillStyle = "#2e2c2a"
    g.fillRect(0.0, top + Pixel, Width, Pixel)
}

/** the recess of a slider: its upper wall is lit, its lower one in shade, and the slot */
const channel = (g: CanvasRenderingContext2D, x: number, half: number, top: number, bottom: number, slotTop: number, slotBottom: number): void => {
    const [left, width, height] = [x - half, half * 2.0, bottom - top]
    g.fillStyle = vertical(g, top, bottom, "#66645f", "#5a5853")
    g.fillRect(left, top, width, height)
    g.fillStyle = "rgba(0,0,0,0.32)"
    g.fillRect(left, top, 0.45, height)
    g.fillRect(left + width - 0.45, top, 0.45, height)
    g.fillStyle = "#a5a299"
    g.fillRect(left, top, width, 0.5)
    g.fillStyle = vertical(g, bottom - 1.8, bottom, "rgba(0,0,0,0.0)", "rgba(0,0,0,0.6)")
    g.fillRect(left, bottom - 1.8, width, 1.8)
    g.fillStyle = "#0b0b0c"
    g.fillRect(x - 1.1, slotTop, 2.2, slotBottom - slotTop)
}

const paintSliderScale = (g: CanvasRenderingContext2D, {x, short}: Slider, left: boolean, right: boolean): void => {
    const {full, zero, half} = track({short})
    const [from, to] = [half + 0.3, 6.2]
    g.fillStyle = Print
    for (let step = 0; step <= 10; step++) {
        const y = full + (zero - full) * step / 10.0
        if (left) {g.fillRect(x - to, y - 0.28, to - from, 0.56)}
        if (right) {g.fillRect(x + from, y - 0.28, to - from, 0.56)}
    }
}

/** the numerals of the scale left of the slider at `x` */
const numerals = (g: CanvasRenderingContext2D, x: number): void =>
    [[10, 71.45], [5, 87.05], [0, 102.65]].forEach(([value, y]) => text(g, String(value), x - 4.7, y - 1.6, 2.1, value === 10 ? 2.9 : 1.5))

const knobScale = (g: CanvasRenderingContext2D, {x, y}: Point): void => {
    g.strokeStyle = Print
    g.lineWidth = 0.5
    g.beginPath()
    for (let step = 0; step <= 10; step++) {
        const angle = (step / 10.0 - 0.5) * Math.PI * 5.0 / 3.0
        g.moveTo(x + 8.3 * Math.sin(angle), y - 8.3 * Math.cos(angle))
        g.lineTo(x + 9.7 * Math.sin(angle), y - 9.7 * Math.cos(angle))
    }
    g.stroke()
    text(g, "5", x, y - 11.6, 2.2)
    text(g, "0", x - 6.2, y + 10.2, 2.2)
    text(g, "10", x + 6.2, y + 10.2, 2.2)
}

const detents = (g: CanvasRenderingContext2D, {x, y}: Point): void => {
    g.strokeStyle = Print
    g.lineWidth = 0.6
    g.beginPath()
    Detents.forEach(angle => {
        g.moveTo(x + 8.3 * Math.sin(angle), y - 8.3 * Math.cos(angle))
        g.lineTo(x + 9.9 * Math.sin(angle), y - 9.9 * Math.cos(angle))
    })
    g.stroke()
}

const triangle = (g: CanvasRenderingContext2D, points: ReadonlyArray<readonly [number, number]>): void => {
    g.fillStyle = Print
    g.beginPath()
    points.forEach(([x, y]) => g.lineTo(x, y))
    g.fill()
}

/** the wave of a pulse with its width marked, 4.8 wide */
const pulseGlyph = (g: CanvasRenderingContext2D, x: number, y: number): void => {
    line(g, x, [[-2.4, y + 1.3], [-2.4, y - 1.3], [-0.8, y - 1.3], [-0.8, y + 1.3], [2.4, y + 1.3], [2.4, y - 1.3]], 0.4)
    g.setLineDash([0.6, 0.45])
    line(g, x, [[0.2, y - 1.3], [0.2, y + 0.5], [1.6, y + 0.5], [1.6, y - 1.3]], 0.4)
    g.setLineDash([])
}

const Name = 55.6 // the row of the names
const NameHeight = 2.6
const SmallHeight = 2.3
const Adsr: ReadonlyArray<readonly [number, number]> = [[0.0, 2.6], [0.7, 2.6], [1.5, 0.0], [2.3, 0.7], [3.6, 0.7], [4.4, 2.6], [5.2, 2.6]]
const Gate: ReadonlyArray<readonly [number, number]> = [[0.0, 2.6], [1.3, 2.6], [1.3, 0.0], [3.9, 0.0], [3.9, 2.6], [5.2, 2.6]]
const Square: ReadonlyArray<readonly [number, number]> = [[0.0, 2.6], [0.0, 0.0], [2.0, 0.0], [2.0, 2.6], [4.0, 2.6], [4.0, 0.0]]
const Triangle: ReadonlyArray<readonly [number, number]> = [[0.0, 2.1], [1.0, 0.0], [2.6, 2.8], [3.6, 0.8]]
const moved = (points: ReadonlyArray<readonly [number, number]>, x: number, y: number): ReadonlyArray<readonly [number, number]> =>
    points.map(([px, py]) => [px + x, py + y] as const)

export const paintPanel = (g: CanvasRenderingContext2D): void => {
    g.translate(0.0, -Top)
    g.fillStyle = Panel
    g.fillRect(0.0, Top, Width, Height)
    g.fillStyle = vertical(g, Top, Top + Height, "rgba(0,0,0,0.05)", "rgba(255,255,255,0.06)")
    g.fillRect(0.0, Top, Width, Height)
    notch(g, 46.4)
    g.fillStyle = "#2e2c2a"
    starts.slice(1).forEach(x => g.fillRect(x - 0.22, Top, 0.45, Height))
    Sections.forEach(({title, width}, index) => text(g, title, starts[index] + width * 0.5, 42.3, 3.2))
    const name = (value: string, x: number, width?: number): void => text(g, value, x, Name, NameHeight, width)
    const small = (value: string, x: number, y: number, width?: number): void => text(g, value, x, y, SmallHeight, width)
    Sliders.forEach(slider => {
        const {channel: top, bottom, half, full, zero, height} = track(slider)
        channel(g, slider.x, half, top, bottom, full - height * 0.25, zero + height * 0.25)
    })
    // a slider with a neighbour leaves the scale between them to that neighbour
    const shared = new Set(["pulseLevel", "sawLevel", "vcfFreq", "vcfRes", "vcfEnv", "vcfMod", "attack", "decay", "sustain", "bendVco", "bendVcf"])
    Sliders.forEach(slider => paintSliderScale(g, slider, true, !shared.has(slider.field)))
    const at = (field: string): number => Sliders.find(slider => slider.field === field)!.x
    ;["lfoRate", "vcoMod", "pulseWidth", "pulseLevel", "noiseLevel", "vcfFreq", "attack"].forEach(field => numerals(g, at(field)))
    // TUNE
    const [tuning, ...others] = Knobs
    name("TUNE", tuning.x, 8.4)
    g.strokeStyle = Print
    g.lineWidth = 0.45
    g.beginPath()
    g.arc(tuning.x, tuning.y, 9.5, Math.PI * (-0.5 - 145.0 / 180.0), Math.PI * (-0.5 + 145.0 / 180.0))
    g.stroke()
    for (const side of [-1.0, 1.0]) { // the ends of the turn
        line(g, tuning.x, [[side * 4.0, tuning.y + 7.9], [side * 5.1, tuning.y + 10.2]])
    }
    line(g, tuning.x, [[0.0, 74.4], [0.0, 77.0]])
    text(g, "♭", tuning.x - 7.6, 97.4, 3.4)
    text(g, "♯", tuning.x + 7.6, 97.4, 3.4)
    // MODULATOR
    name("RATE", at("lfoRate"), 7.8)
    g.fillStyle = "rgba(0,0,0,0.6)"
    g.fillRect(RateLamp.x - 0.35, RateLamp.y - 0.35, RateLamp.width + 0.7, RateLamp.height + 0.7)
    name("WAVE FORM", Wave.x, 17.8)
    detents(g, Wave)
    line(g, Wave.x, moved(Triangle, -11.6, 74.6), 0.4)
    line(g, Wave.x, moved(Square, -5.2, 71.6), 0.4)
    small("RANDOM", Wave.x + 7.0, 72.6, 10.6)
    small("NOISE", Wave.x + 11.6, 76.2, 7.7)
    // VCO
    name("MOD", at("vcoMod"), 7.0)
    name("RANGE", Range.x, 10.1)
    detents(g, Range)
    small("16′", Range.x - 9.2, 76.0)
    small("8′", Range.x - 3.0, 72.8)
    small("4′", Range.x + 3.4, 72.8)
    small("2′", Range.x + 9.0, 76.0)
    name("PULSE WIDTH", vco + 47.0, 18.8)
    pulseGlyph(g, vco + 60.2, Name)
    // SOURCE MIXER
    pulseGlyph(g, at("pulseLevel"), Name)
    line(g, at("sawLevel"), [[-1.9, Name + 1.3], [1.9, Name - 1.3], [1.9, Name + 1.3]], 0.4)
    name("SUB OSC", (at("subLevel") + subX) * 0.5, 11.0)
    name("NOISE", at("noiseLevel"), 9.1)
    // VCF and ENV
    for (const [field, label, width] of [["vcfFreq", "FREQ", 7.8], ["vcfRes", "RES", 6.0], ["vcfEnv", "ENV", 6.1], ["vcfMod", "MOD", 6.8],
        ["vcfKybd", "KYBD", 8.2], ["attack", "A", undefined], ["decay", "D", undefined], ["sustain", "S", undefined],
        ["release", "R", undefined]] as const) {name(label, at(field), width)}
    // the slide switches
    Stacks.forEach(({x, detents: positions}) =>
        channel(g, x, 2.9, 61.9, 112.2, positions[0] - 2.0, positions[positions.length - 1] + 12.0))
    /** from the detent at `from` to the label at `to`, on the side of `side` */
    const lead = (x: number, side: number, from: number, to: number): void =>
        line(g, x, [[side * 3.3, from], [side * 4.3, from], [side * 4.3, to], [side * 5.2, to]], 0.4)
    const pair = (x: number): void => line(g, x, [[-Pitch, 113.2], [-Pitch, 115.6], [0.0, 115.6], [0.0, 113.2]], 0.4)
    lead(pwmX, 1.0, 83.2, 77.6)
    lead(pwmX, 1.0, 86.9, 86.9)
    lead(pwmX, 1.0, 90.6, 96.2)
    small("LFO", pwmX + 8.4, 77.6, 5.0)
    line(g, pwmX, moved(Triangle, 6.4, 79.8), 0.4)
    small("MAN", pwmX + 8.8, 86.9, 5.8)
    small("ENV", pwmX + 8.5, 96.2, 5.2)
    line(g, pwmX, moved(Adsr, 5.9, 98.4), 0.4)
    pair(pwmX)
    lead(subX, 1.0, 83.2, 75.0)
    lead(subX, 1.0, 86.9, 85.0)
    lead(subX, 1.0, 90.6, 95.0)
    ;[["1 OCT", 73.7], ["2 OCT", 83.7], ["2 OCT", 93.7]].forEach(([label, y]) => {
        text(g, String(label), subX + 9.0, Number(y), 2.1, 6.4)
        text(g, "DOWN", subX + 9.0, Number(y) + 2.6, 2.1, 6.8)
    })
    line(g, subX, moved(Square, 7.0, 78.2), 0.4)
    line(g, subX, moved(Square, 7.0, 88.2), 0.4)
    line(g, subX, [[7.0, 98.2], [7.7, 98.2], [7.7, 100.8], [11.0, 100.8], [11.0, 98.2]], 0.4)
    pair(subX)
    small("ENV", vcaX - 7.4, 81.0, 5.2)
    line(g, vcaX, moved(Adsr, -10.0, 83.2), 0.4)
    small("GATE", vcaX - 7.4, 89.4, 6.8)
    line(g, vcaX, moved(Gate, -10.0, 91.6), 0.4)
    lead(triggerX, -1.0, 83.2, 77.6)
    lead(triggerX, -1.0, 86.9, 86.9)
    lead(triggerX, -1.0, 90.6, 96.2)
    small("GATE", triggerX - 9.1, 75.0, 6.6)
    text(g, "+", triggerX - 9.1, 77.5, 2.0)
    small("TRIG", triggerX - 9.1, 80.2, 6.0)
    small("GATE", triggerX - 9.1, 86.9, 6.6)
    small("LFO", triggerX - 8.5, 96.2, 5.0)
    // CONTROLLER
    others.forEach(knob => knobScale(g, knob))
    const [volume, portamento] = others
    name("VOLUME", volume.x, 12.4)
    name("PORTAMENTO", portamento.x, 19.6)
    line(g, portamento.x, [[0.0, 86.2], [0.0, 94.0]], 0.4)
    line(g, portamento.x, [[-RowPitch, 96.4], [-RowPitch, 94.0], [RowPitch, 94.0], [RowPitch, 96.4]], 0.4)
    Rows.forEach(({x, y}, index) => {
        const labels = index === 0 ? [["L", -RowPitch, 1.4], ["M", 0.0, 2.0], ["H", RowPitch, 1.8]] as const
            : [["AUTO", -6.8, 6.0], ["OFF", 0.0, 4.6], ["ON", RowPitch + 0.2, 3.8]] as const
        labels.forEach(([label, offset, width]) => text(g, label, x + offset, y - 5.2, 2.1, width))
        g.fillStyle = "#151414"
        rounded(g, x - RowSize.width * 0.5, y - RowSize.height * 0.5, RowSize.width, RowSize.height, RowSize.height * 0.5)
        g.fill()
        g.strokeStyle = "rgba(255,255,255,0.2)"
        g.lineWidth = 0.3
        g.stroke()
    })
    small("TRANSPOSE", Rows[0].x, 110.4, 15.4)
    small("MODE", Rows[1].x, 110.4)
    const [first, second, third] = [at("bendVco"), at("bendVcf"), at("lfoModDepth")]
    name("VCO", first, 6.4)
    name("VCF", second, 6.0)
    name("LFO", third, 6.0)
    const {full, zero} = track({short: true})
    ;[10, 5, 0].forEach((value, index) => text(g, String(value), first - 8.0, full + (zero - full) * index / 2.0, 2.1))
    line(g, first, [[0.0, 98.0], [0.0, 100.2], [Pitch, 100.2], [Pitch, 98.0]], 0.4)
    line(g, first, [[Pitch * 0.5, 100.2], [Pitch * 0.5, 103.4]], 0.4)
    line(g, third, [[0.0, 99.6], [0.0, 103.6]], 0.4)
    triangle(g, [[third, 97.8], [third - 1.2, 100.2], [third + 1.2, 100.2]])
    g.fillStyle = "#151414"
    rounded(g, Lever.x, Lever.y, Lever.width, Lever.height, 0.8)
    g.fill()
    g.strokeStyle = "rgba(255,255,255,0.15)"
    g.lineWidth = 0.35
    g.stroke()
    const middle = Lever.x + Lever.width * 0.5
    const arrow = 116.6
    small("BENDER", middle, arrow, 10.6)
    for (const side of [-1.0, 1.0]) {
        line(g, middle, [[side * 7.0, arrow], [side * 14.4, arrow]], 0.4)
        triangle(g, [[middle + side * 16.6, arrow], [middle + side * 14.2, arrow - 1.2], [middle + side * 14.2, arrow + 1.2]])
    }
}

// ---- the parts that move

/** what `paint` fills throws a soft shadow of `length` straight up */
const shaded = (g: CanvasRenderingContext2D, blur: number, length: number, paint: () => void): void => {
    const scale = g.getTransform().a // shadows are measured in pixels
    g.save()
    g.shadowColor = "rgba(0,0,0,0.65)"
    g.shadowBlur = blur * scale
    g.shadowOffsetY = -length * scale
    paint()
    g.restore()
}

const RibPitch = 2.0 * Pixel // two pixels, finer ones would blur

/** a black cap from above: two ribbed plates in a rim and the raised bar between them with its line at `lineY` */
const cap = (g: CanvasRenderingContext2D, x: number, y: number, width: number, height: number, lineY: number, color: string): void => {
    // whole pixels, or the ribs change while it moves
    const {d, f} = g.getTransform()
    const shift = (Math.round(y * d + f) - f) / d - y
    const [top, line] = [y + shift, lineY + shift]
    const bottom = top + height
    g.fillStyle = "#17161a"
    shaded(g, 1.6, 1.2, () => {
        rounded(g, x, top, width, height, 0.8)
        g.fill()
    })
    const rim = 0.55
    g.fillStyle = "#4b4a4e" // the rim's lower slope
    g.fillRect(x + rim, bottom - rim, width - rim * 2.0, 0.4)
    g.fillStyle = "#2a292c"
    g.fillRect(x + rim, top + rim, width - rim * 2.0, height - rim * 2.0)
    g.fillStyle = "#454448"
    for (let rib = top + rim + RibPitch * 0.5; rib < bottom - rim - RibPitch * 0.4; rib += RibPitch) {
        g.fillRect(x + rim, rib, width - rim * 2.0, RibPitch * 0.45)
    }
    // the bar stands out: its shadow lies on the upper plate, its lower edge is lit
    const [barTop, barHeight] = [line - 2.1, 4.2]
    g.fillStyle = "#2e2d31"
    shaded(g, 1.2, 1.3, () => {
        rounded(g, x - 0.1, barTop, width + 0.2, barHeight, 0.35)
        g.fill()
    })
    g.fillStyle = vertical(g, barTop, barTop + barHeight, "#232226", "#3b3a3e")
    rounded(g, x - 0.1, barTop, width + 0.2, barHeight, 0.35)
    g.fill()
    g.fillStyle = "#77757a"
    g.fillRect(x + 0.15, barTop + barHeight - 0.45, width - 0.3, 0.35)
    g.fillStyle = color
    g.fillRect(x - 0.1, line - 0.5, width + 0.2, 1.0)
}

/** the cap of a slider in its channel, `value` from 0 to 1, the origin is the channel's upper left corner */
export const paintSlider = (g: CanvasRenderingContext2D, {short, stripe}: Slider, value: number): void => {
    const {channel: top, full, zero, half, width, height} = track({short})
    const y = zero + (full - zero) * value - top
    cap(g, half - width * 0.5, y - height * 0.5, width, height, y, Stripes[stripe])
}

/** the cap of a slide switch at `y` below the top of its channel */
export const paintStack = (g: CanvasRenderingContext2D, y: number): void => {
    const [width, height] = [4.8, 14.5]
    cap(g, 2.9 - width * 0.5, y - height * 0.47, width, height, y, Stripes.yellow)
}

/** the ball of a switch across, the origin is the corner of its slot */
export const paintBall = (g: CanvasRenderingContext2D, value: number): void => {
    const [x, y, radius] = [RowSize.width * 0.5 + (value - 1) * RowSize.pitch, RowSize.height * 0.5, 2.0]
    g.fillStyle = "rgba(0,0,0,0.5)"
    disc(g, x, y - 0.7, radius)
    g.fill()
    const ball = g.createRadialGradient(x, y + radius * 0.5, 0.0, x, y + radius * 0.5, radius * 1.7)
    ball.addColorStop(0.0, "#f4f2ee")
    ball.addColorStop(1.0, "#6d6a64")
    g.fillStyle = ball
    disc(g, x, y, radius)
    g.fill()
}

/** a matte black knob around the origin with its pointer at `angle`: a flat top in a sloping skirt */
export const paintKnob = (g: CanvasRenderingContext2D, angle: number): void => {
    const radius = 7.6
    const top = radius * 0.9
    g.fillStyle = "#17161a"
    shaded(g, 3.0, 2.0, () => {
        disc(g, 0.0, 0.0, radius)
        g.fill()
    })
    g.fillStyle = vertical(g, -radius, radius, "#0e0d10", "#454448")
    disc(g, 0.0, 0.0, radius)
    g.fill()
    g.fillStyle = vertical(g, -top, top, "#29282b", "#323135")
    disc(g, 0.0, 0.0, top)
    g.fill()
    // the edge of the top catches the light at the bottom only
    const glint = g.createLinearGradient(-top * 0.75, 0.0, top * 0.75, 0.0)
    glint.addColorStop(0.0, "rgba(255,255,255,0.0)")
    glint.addColorStop(0.5, "rgba(255,255,255,0.5)")
    glint.addColorStop(1.0, "rgba(255,255,255,0.0)")
    g.strokeStyle = glint
    g.lineWidth = 0.28
    g.beginPath()
    g.arc(0.0, 0.0, top, Math.PI * 0.22, Math.PI * 0.78)
    g.stroke()
    g.save()
    g.rotate(angle)
    g.fillStyle = "#f08a2e"
    g.fillRect(-0.55, -radius, 1.1, radius * 0.45)
    g.restore()
}

/** the red lamp of the modulator, 1.6 mm inside its canvas for the glow */
export const paintLamp = (g: CanvasRenderingContext2D, on: boolean): void => {
    const {width, height} = RateLamp
    if (on) {
        g.fillStyle = "rgba(255,59,47,0.28)"
        rounded(g, -1.6, -1.2, width + 3.2, height + 2.4, 1.4)
        g.fill()
    }
    g.fillStyle = on ? "#ff3b2f" : "#4a1d1e"
    g.fillRect(0.0, 0.0, width, height)
    g.fillStyle = `rgba(255,255,255,${on ? 0.42 : 0.12})`
    g.fillRect(0.4, height - 0.75, width - 0.8, 0.4)
}

/** the lever in its slot, `bend` from -1 to 1 and `push` from 0 to 1, the origin is the slot's corner */
export const paintLever = (g: CanvasRenderingContext2D, bend: number, push: number): void => {
    const [width, height] = [14.0, 6.8]
    g.save()
    rounded(g, 0.0, 0.0, Lever.width, Lever.height, 0.8)
    g.clip()
    g.translate(Lever.width * 0.5 + bend * 9.0, 0.9 - push * 0.9 + height * 0.5)
    g.fillStyle = vertical(g, -height * 0.5, height * 0.5, "#1a191b", push > 0.0 ? "#5a565b" : "#454246")
    rounded(g, -width * 0.5, -height * 0.5, width, height, 0.9)
    g.fill()
    g.fillStyle = "rgba(255,255,255,0.25)"
    g.fillRect(-width * 0.5 + 1.0, height * 0.5 - 0.9, width - 2.0, 0.4)
    g.fillStyle = Stripes.orange
    g.fillRect(-0.4, -height * 0.5 + 1.4, 0.8, height - 2.8)
    g.restore()
}
