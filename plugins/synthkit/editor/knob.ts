const Namespace = "http://www.w3.org/2000/svg"

export const svg = <K extends keyof SVGElementTagNameMap>(name: K, attributes: Readonly<Record<string, string | number>>,
                                                         ...children: ReadonlyArray<Element>): SVGElementTagNameMap[K] => {
    const element = document.createElementNS(Namespace, name)
    Object.entries(attributes).forEach(([key, value]) => element.setAttribute(key, String(value)))
    element.append(...children)
    return element
}

const [Range, Center] = [140, 16]
const point = (radius: number, degrees: number): string =>
    `${(Center + radius * Math.sin(degrees * Math.PI / 180)).toFixed(2)} ${(Center - radius * Math.cos(degrees * Math.PI / 180)).toFixed(2)}`
const arc = (radius: number, from: number, to: number): string => {
    const [start, end] = from < to ? [from, to] : [to, from]
    return end - start < 0.5 ? "" : `M${point(radius, start)}A${radius} ${radius} 0 ${end - start > 180 ? 1 : 0} 1 ${point(radius, end)}`
}
const angleOf = (unit: number): number => -Range + 2 * Range * Math.min(1, Math.max(0, unit))

/** a dial of 32 pixels: the disc, the arc of the value and around it how far macros move it */
export type Dial = ReturnType<typeof Dial>
export const Dial = () => {
    const [value, move] = [svg("path", {class: "value"}), svg("path", {class: "move"})]
    const pointer = svg("path", {class: "pointer"})
    const element = svg("svg", {class: "dial", viewBox: "0 0 32 32", width: 32, height: 32, fill: "none"},
        svg("path", {class: "track", d: arc(12, -Range, Range)}), value, move, svg("circle", {class: "disc", cx: Center, cy: Center, r: 8}), pointer)
    return {
        element,
        set: (unit: number, anchor: number, offset: number): void => {
            const angle = angleOf(unit)
            value.setAttribute("d", arc(12, angleOf(anchor), angle))
            move.setAttribute("d", offset === 0 ? "" : arc(15, angle, angleOf(unit + offset)))
            pointer.setAttribute("d", `M${point(3, angle)}L${point(7, angle)}`)
        }
    }
}
