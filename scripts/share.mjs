// npm run share -- <folder|file> [--publish] [--source <https address>] [--to <address>] [--no-open]
// npm run share -- key [--to <address>]
// Uploads a built plugin, an .odplug or a .wclap.tar.gz, to the openDAW Community with the member's agent key. A new plugin
// opens in the browser, where the member publishes it. A new version goes up with --publish.
import {execFileSync, spawn} from "node:child_process"
import {chmodSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync} from "node:fs"
import {request} from "node:https"
import {homedir} from "node:os"
import {basename, join, resolve} from "node:path"
import {parseArgs} from "node:util"

const Community = "https://opendaw.community"
const MaxBytes = 64 << 20
const Usage = `usage: npm run share -- <folder|file> [--publish] [--source <https address>] [--to <address>] [--no-open]
       npm run share -- key [--to <address>]      keeps your agent key, run it in your own terminal`
const root = resolve(import.meta.dirname, "..")
const keysFile = join(homedir(), ".config", "opendaw", "community-keys.json")

const fail = message => {
    console.error(message)
    process.exit(1)
}

const optionsOf = () => {
    try {
        return parseArgs({
            allowPositionals: true,
            options: {
                publish: {type: "boolean", default: false}, source: {type: "string"},
                to: {type: "string", default: Community}, "no-open": {type: "boolean", default: false}
            }
        })
    } catch (reason) {
        return fail(`${reason.message}\n${Usage}`)
    }
}
const {values: options, positionals} = optionsOf()
if (positionals.length !== 1) {fail(Usage)}
if (!URL.canParse(options.to) || new URL(options.to).protocol !== "https:") {fail("--to must be an address starting with https://")}
const site = new URL(options.to)

const savedKeys = () => existsSync(keysFile) ? JSON.parse(readFileSync(keysFile, "utf8")) : {}

// Every key belongs to one address and is sent to no other
const keyFor = origin => {
    const key = origin === Community && process.env.OPENDAW_COMMUNITY_KEY ? process.env.OPENDAW_COMMUNITY_KEY.trim() : savedKeys()[origin]
    return key ?? fail(`There is no agent key for ${origin}. Make one there in Settings → Publishing → Agent keys, then run this in your own terminal:
  npm run share -- key${origin === Community ? "" : ` --to ${origin}`}`)
}

// Redirects are not followed, so the key stays with its address. A local site has a certificate of its own.
const call = (method, path, {key, body, type}) => new Promise((done, failed) => {
    const sent = request(new URL(path, site), {
        method, rejectUnauthorized: site.hostname !== "localhost",
        headers: {authorization: `Bearer ${key}`, ...(body === undefined ? {} : {"content-type": type, "content-length": body.length})}
    }, response => {
        const chunks = []
        response.on("data", chunk => chunks.push(chunk))
        response.on("error", failed)
        response.on("end", () => {
            const text = Buffer.concat(chunks).toString("utf8")
            const json = (() => {
                try {return JSON.parse(text)} catch {return {}}
            })()
            if (response.statusCode >= 200 && response.statusCode < 300) {return done(json)}
            failed(new Error(json.error ?? `${site.host} answered ${response.statusCode}`))
        })
    })
    sent.on("error", failed)
    sent.end(body)
})

// typed or pasted without showing it
const askHidden = question => new Promise(done => {
    const {stdin, stdout} = process
    stdout.write(question)
    stdin.setRawMode(true)
    stdin.setEncoding("utf8")
    let text = ""
    stdin.on("data", chunk => {
        for (const char of chunk) {
            if (char === "\u0003") {
                stdout.write("\n")
                process.exit(1)
            }
            if (char === "\r" || char === "\n") {
                stdin.setRawMode(false)
                stdin.pause()
                stdout.write("\n")
                return done(text.trim())
            }
            text = char === "\u007f" ? text.slice(0, -1) : text + char
        }
    })
})

const saveKey = async () => {
    if (!process.stdin.isTTY) {fail("Run this in your own terminal and paste the key there, so it stays out of any chat.")}
    const key = (await askHidden(`Agent key for ${site.origin}: `)).replace(/^\u001b\[200~|\u001b\[201~$/g, "")
    const {handle} = await call("GET", "/api/agent/me", {key})
    mkdirSync(join(keysFile, ".."), {recursive: true, mode: 0o700})
    writeFileSync(keysFile, `${JSON.stringify({...savedKeys(), [site.origin]: key}, null, 2)}\n`, {mode: 0o600})
    chmodSync(keysFile, 0o600)
    console.log(`Plugins are shared as @${handle} now. The key is in ${keysFile}, readable by you only.`)
}

const fileOf = name => {
    const folder = join(root, "plugins", name)
    if (!existsSync(join(folder, "plugin.json"))) {
        const file = resolve(process.env.INIT_CWD ?? process.cwd(), name)
        return existsSync(file) && statSync(file).isFile() ? {file} : fail(`There is no plugin and no file named ${name}.`)
    }
    const {id, version} = JSON.parse(readFileSync(join(folder, "plugin.json"), "utf8"))
    const file = join(folder, "dist", `${id}-${version}.odplug`)
    return existsSync(file) ? {file, folder} : fail(`${id} ${version} is not built yet: npm run build -- ${name}`)
}

const git = (cwd, ...args) => {
    try {return execFileSync("git", args, {cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"]}).trim()} catch {return null}
}

const sourceWarnings = folder => {
    if (options.source === undefined || folder === undefined) {return []}
    if (git(folder, "status", "--porcelain", "--", ".") !== "") {return ["the plugin's folder has changes that are not committed, so nobody can read the source of this build yet"]}
    const ahead = git(folder, "log", "--oneline", "@{upstream}..", "--", ".")
    return ahead === "" ? [] : ["the plugin's last commits are not pushed, so nobody can read the source of this build yet"]
}

const openPage = address => {
    if (options["no-open"]) {return}
    const [command, ...args] = process.platform === "darwin" ? ["open", address]
        : process.platform === "win32" ? ["rundll32", "url.dll,FileProtocolHandler", address] : ["xdg-open", address]
    spawn(command, args, {stdio: "ignore", detached: true}).on("error", () => {}).unref()
}

const share = async () => {
    const {file, folder} = fileOf(positionals[0])
    if (statSync(file).size > MaxBytes) {fail(`${basename(file)} is larger than 64 MB.`)}
    const key = keyFor(site.origin)
    const {handle} = await call("GET", "/api/agent/me", {key})
    const query = options.source === undefined ? "" : `?source=${encodeURIComponent(options.source)}`
    const checked = await call("POST", `/api/agent/plugins/check${query}`, {key, body: readFileSync(file), type: "application/octet-stream"})
    const isNew = checked.action === "new"
    console.log([
        `${checked.name} ${checked.version} (${checked.pluginId}), ${checked.format}, ${checked.kind}`,
        `  file      ${file}, ${(checked.bytes / 1024).toFixed(0)} KB`,
        `  account   @${handle} on ${site.host}`,
        `  license   ${checked.licence ?? "not in the file"}`,
        `  this is   ${isNew ? "a new plugin" : `a new version, ${checked.previous} is on the site`}`
    ].join("\n"))
    const warnings = [
        ...(checked.blurb && checked.format === "odplug" ? [] : [`the file has no description${isNew ? ", the form asks for it" : ", the page keeps its own"}`]),
        ...(checked.licence ? [] : [`the file names no license${isNew ? ", the form asks for it" : ", the page keeps its own"}`]),
        ...(checked.problem ? [checked.problem] : []),
        ...sourceWarnings(folder)
    ]
    warnings.forEach(warning => console.log(`  note      ${warning}`))
    if (isNew) {
        openPage(checked.confirm)
        console.log(`\nNot published yet. Sign in as @${handle}, look at it and choose Publish plugin, within 30 minutes:\n${checked.confirm}`)
        return
    }
    if (!options.publish) {
        console.log("\nNot published. Add --publish to publish this version.")
        return
    }
    const {url} = await call("POST", "/api/agent/plugins", {
        key, body: Buffer.from(JSON.stringify({upload: checked.upload})), type: "application/json"
    })
    console.log(`\nPublished: ${url}`)
}

await (positionals[0] === "key" ? saveKey() : share()).catch(reason => fail(reason.message || String(reason.code ?? reason)))
