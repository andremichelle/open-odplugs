// npm run build [-- <folder>...]: type-checks and builds the named plugins, or all of them, into plugins/<folder>/dist
import {execFileSync} from "node:child_process"
import {existsSync, readdirSync} from "node:fs"
import {join, resolve} from "node:path"

const root = resolve(import.meta.dirname, "..", "plugins")
const all = readdirSync(root).filter(name => existsSync(join(root, name, "plugin.json")))
const named = process.argv.slice(2)
const unknown = named.filter(name => !all.includes(name))
if (unknown.length > 0) {
    console.error(`no such plugin: ${unknown.join(", ")} (there are: ${all.join(", ")})`)
    process.exit(1)
}
for (const name of named.length > 0 ? named : all) {
    const cwd = join(root, name)
    const npm = (...args) => execFileSync("npm", args, {cwd, stdio: "inherit", shell: process.platform === "win32"})
    console.log(`\n${name}`)
    if (!existsSync(join(cwd, "node_modules"))) {npm("install")}
    npm("run", "check")
    npm("run", "build")
}
