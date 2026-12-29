// npm run look -- <folder>: opens a built plugin on the testing site (npm run site) without a window, saves a picture of its
// panel and measures the visible text in it. It fails when a text is cut or not in the middle of its field.
import {mkdirSync} from "node:fs"
import {join, resolve} from "node:path"

const [folder, address = "http://localhost:8140"] = process.argv.slice(2)
if (folder === undefined) {
    console.error("usage: npm run look -- <folder> [address of the testing site]")
    process.exit(1)
}
const {chromium} = await import("playwright-core").catch(() => {
    console.error("playwright-core is missing: npm install")
    process.exit(1)
})
// Chrome paints the sandboxed frame only partly when the page alone is scaled, so the browser gets the factor too
const Scale = 4
const browser = await chromium.launch({channel: "chrome", args: [`--force-device-scale-factor=${Scale}`]}).catch(reason => {
    console.error(`Google Chrome did not start: ${reason.message.split("\n")[0]}`)
    process.exit(1)
})
// in CSS pixels: how far text may sit from the middle. Letters have uneven shapes, so exact is not possible.
const Tolerance = 1.5
const problems = []
let measured = 0
try {
    const page = await browser.newPage({viewport: {width: 1600, height: 1000}, deviceScaleFactor: Scale})
    page.on("pageerror", reason => problems.push(`error: ${reason.message}`))
    await page.goto(`${address}/local/${folder}`)
    const element = page.locator("iframe[data-ready=\"true\"]").first()
    await element.waitFor({timeout: 30_000})
    await page.waitForTimeout(1000)
    const frame = await (await element.elementHandle()).contentFrame()
    // fields: what draws a background around text. titled: a title, the knob and the value below it.
    const {fields, titled, cut, knobs, buttons, texts} = await frame.evaluate(() => {
        const area = node => {
            const {x, y, width, height} = node.getBoundingClientRect()
            return {x, y, width, height}
        }
        const shown = ({width, height}) => width > 0 && height > 0
        const text = node => node.textContent.trim().replace(/\s+/g, " ").slice(0, 60)
        const painted = node => !/^(transparent|rgba\(.*, 0\)|.*\/ 0\))$/.test(getComputedStyle(node).backgroundColor)
        // openDAW draws an arrow below the text of a button with this class
        const fields = [...document.body.querySelectorAll("*")]
            .filter(node => painted(node) && text(node) !== "" && node.querySelector("canvas, svg, input") === null
                && !node.classList.contains("tiny-triangle"))
            .map(node => ({text: text(node), size: Number.parseFloat(getComputedStyle(node.querySelector("label") ?? node).fontSize), ...area(node)})).filter(field => shown(field) && field.height <= 40)
        const titles = [...document.querySelectorAll("h3, h5")].filter(node => text(node) !== "" && shown(area(node)))
        const titled = titles.flatMap(title => {
            const cell = title.parentElement
            const {x, width} = area(cell)
            const row = node => ({x, width, y: area(node).y, height: area(node).height})
            const labels = [...cell.querySelectorAll("label")].filter(node => shown(area(node)) && text(node) !== "")
            const drawings = [...cell.querySelectorAll("svg")].filter(node => shown(area(node)))
            // more than one belongs to a radio group or to a group of controls with a common title
            return cell.querySelectorAll("h3, h5").length > 1 || labels.length !== 1 || drawings.length > 1 ? [] : [{
                text: text(title), title: row(title), value: row(labels[0]),
                knob: drawings.map(node => area(node).x + area(node).width / 2 - x - width / 2).at(0)
            }]
        })
        const cut = [...titles, ...document.querySelectorAll("label, button")]
            .filter(node => node.clientWidth > 0 && node.scrollWidth > node.clientWidth + 1).map(text)
        const titleOf = node => node === null ? undefined : node.querySelector("h3, h5") ?? titleOf(node.parentElement)
        const knobs = [...document.querySelectorAll("svg[class*=knob]")].filter(node => shown(area(node)))
            .map(node => ({text: text(titleOf(node)), height: area(node).height, y: area(node).y + area(node).height / 2}))
        // what is clicked: menus, and elements with a background around a single text
        const buttons = [...document.body.querySelectorAll("*")]
            .filter(node => text(node) !== "" && (node.tagName === "BUTTON" || (node.tagName === "DIV" && painted(node) && node.childElementCount === 0)))
            .map(node => ({text: text(node), ...area(node)})).filter(button => shown(button) && button.height <= 40)
        const texts = [...document.querySelectorAll("h2, h3, h5, label")].filter(node => text(node) !== "" && shown(area(node)))
            .map(node => {
                const range = document.createRange()
                range.selectNodeContents(node)
                return {text: text(node), ...area(range)}
            })
        return {fields, titled, cut, knobs, buttons, texts}
    })
    const shots = resolve(import.meta.dirname, "..", "plugins", folder, "dist")
    mkdirSync(shots, {recursive: true})
    const path = join(shots, "panel.png")
    const picture = (await element.screenshot({path})).toString("base64")
    // the tail of a "g" reaches into the value below it, so the values get a picture of their own
    await frame.addStyleTag({content: "h3, h5, svg {visibility: hidden !important}"})
    const values = (await element.screenshot()).toString("base64")
    // the margins around the pixels that differ from the background, undefined where there are none
    const measure = (picture, areas) => page.evaluate(async ({picture, scale, areas}) => {
        const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${picture}`)).blob())
        const canvas = new OffscreenCanvas(image.width, image.height)
        const context = canvas.getContext("2d")
        context.drawImage(image, 0, 0)
        return areas.map(({x, y, width, height}) => {
            // the outermost pixel may be a border or a round corner
            const [left, top, w, h] = [(x + 1) * scale, (y + 1) * scale, (width - 2) * scale, (height - 2) * scale].map(Math.round)
            if (w < 2 || h < 2) {return undefined}
            const {data} = context.getImageData(left, top, w, h)
            const middle = Math.floor(h / 2) * w * 4
            const differs = at => Math.abs(data[at] - data[middle]) + Math.abs(data[at + 1] - data[middle + 1])
                + Math.abs(data[at + 2] - data[middle + 2]) > 120
            const box = {left: w, right: -1, top: h, bottom: -1}
            for (let row = 0; row < h; row++) {
                for (let column = 0; column < w; column++) {
                    if (!differs((row * w + column) * 4)) {continue}
                    box.left = Math.min(box.left, column)
                    box.right = Math.max(box.right, column)
                    box.top = Math.min(box.top, row)
                    box.bottom = Math.max(box.bottom, row)
                }
            }
            return box.right < 0 ? undefined : {
                left: box.left / scale, right: (w - 1 - box.right) / scale, top: box.top / scale + 1, bottom: (h - 1 - box.bottom) / scale + 1
            }
        })
    }, {picture, scale: Scale, areas})
    const inFields = await measure(picture, fields)
    const inTitles = await measure(picture, titled.map(({title}) => title))
    const inValues = await measure(values, titled.map(({value}) => value))
    cut.forEach(text => problems.push(`"${text}" is cut`))
    fields.forEach(({text, size}, index) => {
        const box = inFields[index]
        if (box === undefined) {
            problems.push(`"${text}" is not visible in the picture`)
            return
        }
        // the letters sit in the middle, the tail of a "p" hangs below them
        const tail = /[gjpqy]/.test(text) ? size * 0.2 : 0
        if (Math.min(Math.abs(box.top - box.bottom), Math.abs(box.top - box.bottom - tail)) / 2 > Tolerance / 2) {
            problems.push(`"${text}" is not in the middle of its field: ${box.top} px above, ${box.bottom} px below`)
        }
    })
    titled.forEach(({text, knob}, index) => {
        const [title, value] = [inTitles[index], inValues[index]]
        if (title === undefined || value === undefined) {
            problems.push(`"${text}" or its value is not visible in the picture`)
            return
        }
        const middle = ({left, right}) => (left - right) / 2
        const compare = (name, apart) => {
            if (Math.abs(apart) > Tolerance) {
                problems.push(`the ${name} of "${text}" sits ${Math.abs(apart).toFixed(1)} px ${apart < 0 ? "left" : "right"} of its title`)
            }
        }
        compare("value", middle(value) - middle(title))
        if (knob !== undefined) {compare("knob", knob - middle(title))}
    })
    // knobs side by side stand on one line: a small step between two of them is a mistake, a big one another row
    const uneven = new Set()
    knobs.forEach(({text, y, height}, index) => knobs.slice(index + 1).forEach(other => {
        const apart = Math.abs(other.y - y)
        if (apart > 1 && apart < Math.max(height, other.height) && !uneven.has(other.text)) {
            uneven.add(other.text)
            problems.push(`the knob of "${other.text}" is ${apart.toFixed(1)} px off the line of "${text}"`)
        }
    }))
    texts.forEach((one, index) => texts.slice(index + 1).forEach(other => {
        const across = Math.min(one.x + one.width, other.x + other.width) - Math.max(one.x, other.x)
        const down = Math.min(one.y + one.height, other.y + other.height) - Math.max(one.y, other.y)
        // the boxes of a title and its value may touch, their letters do not
        if (across > 1 && down > Math.min(one.height, other.height) * 0.4) {problems.push(`"${one.text}" and "${other.text}" overlap`)}
    }))
    // buttons on one line have one height
    const line = new Set()
    buttons.forEach((button, index) => buttons.slice(index + 1).forEach(other => {
        const step = Math.max(Math.abs(button.y - other.y), Math.abs(button.y + button.height - other.y - other.height))
        const sameLine = Math.abs(button.y + button.height / 2 - other.y - other.height / 2) < 6
        if (sameLine && step >= 0.75 && !line.has(other.text)) {
            line.add(other.text)
            problems.push(`the buttons "${button.text}" and "${other.text}" share a line but not their height: ${button.height} px at ${button.y}, ${other.height} px at ${other.y}`)
        }
    }))
    measured = fields.length + titled.length
    console.log(`${path}\n${fields.length} fields and ${titled.length} titles measured`)
} finally {
    await browser.close()
}
problems.forEach(problem => console.log(`- ${problem}`))
console.log(problems.length === 0 ? measured === 0
    ? "There was no field or title to measure, look at the picture." : "Everything measured sits in the middle." : `${problems.length} to look at`)
process.exit(problems.length === 0 ? 0 : 1)
