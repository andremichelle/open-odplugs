import {clamp, unitValue} from "@opendaw/lib-std"

// The knob of the original's page: a disc with a pointer, the ring of the value, inside of it the ring of a route and on it
// a dot where the modulation is
const Radius = 20.0
const TrackWidth = 1.5
const AngleOffset = Math.PI / 5.0
const [Inner, Outer] = [0.3, 0.6]
const TrackRadius = Math.floor(Radius - TrackWidth * 0.5)
const RouteRadius = TrackRadius - 3.5
const AngleMin = Math.PI / 2.0 + AngleOffset
const AngleRange = Math.PI * 2.0 - AngleOffset * 2.0
const Height = Radius + Math.ceil(Math.cos(AngleOffset) * Radius)

const angleOf = (unit: unitValue): number => AngleMin + clamp(unit, 0.0, 1.0) * AngleRange
const point = (radius: number, angle: number): string => `${(Math.cos(angle) * radius).toFixed(3)} ${(Math.sin(angle) * radius).toFixed(3)}`
const segment = (radius: number, from: number, to: number): string =>
    `M${point(radius, from)}A${radius} ${radius} 0 ${to - from > Math.PI ? 1 : 0} 1 ${point(radius, to)}`
const element = (name: string, attributes: Readonly<Record<string, string | number>>, ...children: ReadonlyArray<SVGElement>): SVGElement => {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", name)
    Object.entries(attributes).forEach(([key, value]) => svg.setAttribute(key, String(value)))
    svg.append(...children)
    return svg
}

let count = 0

export type KnobView = ReturnType<typeof KnobView>
export const KnobView = (anchor: unitValue) => {
    const rim = `helm-rim-${count++}`
    const value = element("path", {})
    const route = element("path", {"stroke-width": 2})
    const live = element("circle", {r: 1.6, stroke: "none", fill: "white", visibility: "hidden"})
    const pointer = element("path", {"stroke-linecap": "round", "stroke-width": 2.5, stroke: "rgba(0,0,0,0.5)"})
    const svg = element("svg", {viewBox: `0 0 ${Radius * 2.0} ${Height}`, class: "knob"},
        element("defs", {}, element("linearGradient", {id: rim, x1: 0, y1: 0, x2: 0, y2: 1},
            element("stop", {offset: "0%", "stop-color": "white"}), element("stop", {offset: "100%", "stop-color": "black"}))),
        element("g", {fill: "none", stroke: "currentColor", "stroke-width": TrackWidth, transform: `translate(${Radius}, ${Radius})`},
            element("circle", {r: Radius * Outer * 1.1, stroke: "none", fill: "black", class: "shadow", cy: Radius * 0.1}),
            element("circle", {r: Radius * Outer, stroke: "none", fill: "currentColor", class: "disc"}),
            element("circle", {r: Radius * Outer, stroke: `url(#${rim})`, "stroke-opacity": 0.5}),
            element("path", {"stroke-opacity": 1.0 / 3.0, d: segment(TrackRadius, AngleMin, AngleMin + AngleRange)}),
            value, route, live, pointer))
    const start = AngleMin + anchor * AngleRange
    return {
        svg,
        value: (unit: unitValue): void => {
            const angle = angleOf(unit)
            value.setAttribute("d", segment(TrackRadius, Math.min(angle, start) - 1.0 / TrackRadius, Math.max(angle, start) + 1.0 / TrackRadius))
            pointer.setAttribute("d", `M${point(TrackRadius * Inner, angle)}L${point(TrackRadius * Outer, angle)}`)
        },
        route: (from: unitValue, to: unitValue, color: string): void => {
            const first = angleOf(Math.min(from, to))
            route.setAttribute("d", segment(RouteRadius, first, Math.max(angleOf(Math.max(from, to)), first + 0.02)))
            route.setAttribute("stroke", color)
        },
        noRoute: (): void => route.setAttribute("d", ""),
        live: (unit: unitValue): void => {
            const angle = angleOf(unit)
            live.setAttribute("visibility", "visible")
            live.setAttribute("cx", (Math.cos(angle) * TrackRadius).toFixed(3))
            live.setAttribute("cy", (Math.sin(angle) * TrackRadius).toFixed(3))
        },
        still: (): void => live.setAttribute("visibility", "hidden")
    }
}
