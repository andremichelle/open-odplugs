import {clamp, unitValue} from "@opendaw/lib-std"

// The knob of the original: a black disc with a ring for the value and a white hand
const Size = 30
const [Center, Disc, Ring] = [Size / 2, Size / 2 - 1, Size / 2 - 5]
const Sweep = 270.0

const element = (name: string, attributes: Readonly<Record<string, string | number>>): SVGElement => {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", name)
    Object.entries(attributes).forEach(([key, value]) => svg.setAttribute(key, String(value)))
    return svg
}
// 0 is up, in degrees
const point = (radius: number, angle: number): string => {
    const radians = (angle - 90.0) * Math.PI / 180.0
    return `${(Center + radius * Math.cos(radians)).toFixed(2)} ${(Center + radius * Math.sin(radians)).toFixed(2)}`
}
const arc = (from: number, to: number): string => `M${point(Ring, from)}A${Ring} ${Ring} 0 ${to - from > 180.0 ? 1 : 0} 1 ${point(Ring, to)}`
const angleOf = (unit: unitValue): number => clamp(unit, 0.0, 1.0) * Sweep - Sweep / 2.0

export const KnobView = (anchor: unitValue) => {
    const value = element("path", {class: "value"})
    const hand = element("path", {class: "hand"})
    const svg = element("svg", {width: Size, height: Size, viewBox: `0 0 ${Size} ${Size}`})
    svg.append(element("circle", {class: "disc", cx: Center, cy: Center, r: Disc}),
        element("path", {class: "track", d: arc(angleOf(0.0), angleOf(1.0))}), value, hand)
    const start = angleOf(anchor)
    return {
        svg,
        update: (unit: unitValue): void => {
            const angle = angleOf(unit)
            value.setAttribute("d", arc(Math.min(angle, start), Math.max(angle, start) + 0.01))
            hand.setAttribute("d", `M${Center} ${Center}L${point(Disc - 4, angle)}`)
        }
    }
}
