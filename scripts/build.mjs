// npm run build [-- <folder>...]: type-checks and builds the named plugins, or all of them, into plugins/<folder>/dist
// A LICENSE and a NOTICE.md in the plugin's folder go into the .odplug: a license like the AGPL asks for its text with every copy.
import {execFileSync} from "node:child_process"
import {existsSync, readdirSync, readFileSync, writeFileSync} from "node:fs"
import {join, resolve} from "node:path"
import {pathToFileURL} from "node:url"
import {gunzipSync} from "node:zlib"

const root = resolve(import.meta.dirname, "..", "plugins")
const all = readdirSync(root).filter(name => existsSync(join(root, name, "plugin.json")))
const named = process.argv.slice(2)
const unknown = named.filter(name => !all.includes(name))
if (unknown.length > 0) {
    console.error(`no such plugin: ${unknown.join(", ")} (there are: ${all.join(", ")})`)
    process.exit(1)
}
const unpack = archive => {
    const tar = gunzipSync(archive)
    const text = (at, length) => tar.toString("utf8", at, at + length).replace(/\0.*$/s, "")
    const files = []
    for (let at = 0; tar[at] !== 0;) {
        const size = parseInt(text(at + 124, 12), 8)
        files.push({path: text(at, 100), bytes: new Uint8Array(tar.subarray(at + 512, at + 512 + size))})
        at += 512 + Math.ceil(size / 512) * 512
    }
    return files
}
const addLegalFiles = async cwd => {
    const legal = ["LICENSE", "NOTICE.md"].filter(name => existsSync(join(cwd, name)))
    if (legal.length === 0) {return}
    const {id, version} = JSON.parse(readFileSync(join(cwd, "plugin.json"), "utf8"))
    const file = join(cwd, "dist", `${id}-${version}.odplug`)
    const {Archive} = await import(pathToFileURL(join(cwd, "node_modules/@opendaw/plugin-kit/dist/Archive.js")).href)
    const files = [...unpack(readFileSync(file)), ...legal.map(name => ({path: name, bytes: new Uint8Array(readFileSync(join(cwd, name)))}))]
    writeFileSync(file, Archive.pack(files))
    console.log(`${legal.join(" and ")} added`)
}
for (const name of named.length > 0 ? named : all) {
    const cwd = join(root, name)
    const npm = (...args) => execFileSync("npm", args, {cwd, stdio: "inherit", shell: process.platform === "win32"})
    console.log(`\n${name}`)
    if (!existsSync(join(cwd, "node_modules"))) {npm("install")}
    npm("run", "check")
    npm("run", "build")
    await addLegalFiles(cwd)
}
