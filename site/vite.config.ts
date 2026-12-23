import {cpSync, existsSync, readdirSync, readFileSync, statSync, watch} from "fs"
import {ServerResponse} from "http"
import {join, resolve} from "path"
import {defineConfig, Plugin} from "vite"
import {openDAW} from "@opendaw/studio-sdk/vite"

const plugins = resolve(__dirname, "../plugins")

// a plugin folder's newest .odplug
const buildOf = (folder: string): string | undefined => {
    const dist = join(plugins, folder, "dist")
    if (!existsSync(dist)) {return undefined}
    return readdirSync(dist).filter(name => name.endsWith(".odplug")).map(name => join(dist, name))
        .sort((left, right) => statSync(right).mtimeMs - statSync(left).mtimeMs).at(0)
}

// Dev only: the plugins of this checkout. /__local/index.json lists them, /__local/<folder>.odplug is a folder's
// build, /__local/events announces a new build so the page that shows it reloads.
const localBuilds = (): Plugin => ({
    name: "local-builds",
    configureServer(server) {
        const listeners = new Set<ServerResponse>()
        const timers = new Map<string, NodeJS.Timeout>()
        const watcher = watch(plugins, {recursive: true}, (_event, file) => {
            if (file === null || !file.endsWith(".odplug") || file.includes("node_modules")) {return}
            const [folder] = file.split(/[\\/]/)
            clearTimeout(timers.get(folder))
            timers.set(folder, setTimeout(() => listeners.forEach(response =>
                response.write(`event: build\ndata: ${JSON.stringify(folder)}\n\n`)), 200))
        })
        server.httpServer?.on("close", () => watcher.close())
        server.middlewares.use("/__local", (request, response, next) => {
            const name = decodeURIComponent((request.url ?? "").split("?")[0]).replace(/^\//, "")
            if (name === "events") {
                response.writeHead(200, {"Content-Type": "text/event-stream", "Cache-Control": "no-store"})
                response.write(":\n\n")
                listeners.add(response)
                request.on("close", () => listeners.delete(response))
                return
            }
            response.setHeader("Cache-Control", "no-store")
            const folders = readdirSync(plugins).filter(folder => existsSync(join(plugins, folder, "plugin.json")))
            if (name === "index.json") {
                response.setHeader("Content-Type", "application/json")
                return response.end(JSON.stringify(folders.map(folder => {
                    const manifest = JSON.parse(readFileSync(join(plugins, folder, "plugin.json"), "utf8"))
                    const {id, name, version, kind, description} = manifest
                    return {folder, id, name, version, kind, description, built: buildOf(folder) !== undefined}
                })))
            }
            const folder = folders.find(folder => name === `${folder}.odplug`)
            if (folder === undefined) {return next()}
            const file = buildOf(folder)
            if (file === undefined) {
                response.statusCode = 404
                return response.end("not built")
            }
            response.setHeader("Content-Type", "application/gzip")
            response.end(readFileSync(file))
        })
    }
})

// GitHub Pages has no rewrites: unknown paths (a plugin page opened directly) get 404.html, the app
const spaFallback = (): Plugin => ({
    name: "spa-fallback",
    writeBundle(options) {
        const dir = options.dir ?? resolve(__dirname, "dist")
        cpSync(resolve(dir, "index.html"), resolve(dir, "404.html"))
    }
})

export default defineConfig({
    resolve: {alias: {"@": resolve(__dirname, "./src"), "@vendor": resolve(__dirname, "./vendor")}},
    build: {target: "esnext", sourcemap: true},
    esbuild: {target: "esnext"},
    clearScreen: false,
    server: {port: 8140},
    preview: {port: 8140},
    plugins: [openDAW(), localBuilds(), spaFallback()]
})
