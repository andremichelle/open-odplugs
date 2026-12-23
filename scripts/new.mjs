// npm run new -- <folder> <id> "<Name>": a new plugin in plugins/<folder>, from the template of openDAW's plugin kit
import {execFileSync} from "node:child_process"
import {existsSync, readFileSync} from "node:fs"
import {join, resolve} from "node:path"

const [folder, id, name] = process.argv.slice(2)
if (folder === undefined || id === undefined || name === undefined || !/^[a-z][a-z0-9-]*$/.test(folder)) {
    console.error("usage: npm run new -- <folder> <id> \"<Name>\"   for example: npm run new -- my-gain com.example.gain \"My Gain\"")
    process.exit(1)
}
const target = resolve(import.meta.dirname, "..", "plugins", folder)
if (existsSync(target)) {
    console.error(`plugins/${folder} exists already`)
    process.exit(1)
}
const run = (command, args, cwd) => execFileSync(command, args, {cwd, stdio: "inherit", shell: process.platform === "win32"})
run("npx", ["--yes", "-p", "@opendaw/plugin-kit", "opendaw-plugin", "init", target, id, JSON.stringify(name).slice(1, -1)],
    resolve(import.meta.dirname, ".."))
run("npm", ["install"], target)
console.log(`\n${JSON.parse(readFileSync(join(target, "plugin.json"), "utf8")).name} is in plugins/${folder}. Next: npm run build -- ${folder}`)
