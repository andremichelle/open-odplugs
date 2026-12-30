// npm run engine : fetches the source of Surge XT, patches it, and compiles the engine for the plugin (engine/lib/wasm) and this machine
// (engine/lib/native, and the converter of presets). Wants git, patch, cmake and Emscripten, in the PATH or at $EMSDK. Only the parts that
// changed are done again. `node engine/build.mjs wasm` or `native` does one of the two.
import {execFile, execFileSync} from "node:child_process"
import {copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync} from "node:fs"
import {availableParallelism} from "node:os"
import {dirname, join} from "node:path"
import {fileURLToPath} from "node:url"
import {promisify} from "node:util"

const Tag = "v1.4.2", Commit = "3e06b219456d36783dfb8d9a384735d9a1a2d806"
const Libraries = ["PEGTL", "eurorack/eurorack", "fmt", "pffft", "r8brain-free-src", "simde", "sst/sst-basic-blocks", "sst/sst-cmake", "sst/sst-cpputils",
    "sst/sst-effects", "sst/sst-filters", "sst/sst-plugininfra", "sst/sst-waveshapers", "tuning-library", "zstd"]
const Runtime = ["libc", "libc++-except", "libc++abi-except", "libunwind-except", "libcompiler_rt-wasm-sjlj"]

const engine = dirname(fileURLToPath(import.meta.url))
const source = process.env.SURGE_SOURCE ?? join(engine, "source"), build = join(engine, "build")
const run = (command, args, cwd = engine) => execFileSync(command, args, {cwd, stdio: ["ignore", "ignore", "inherit"]})
const start = async (command, args, cwd = engine) => {
    await promisify(execFile)(command, args, {cwd, maxBuffer: 1 << 28}).catch(error => {
        console.error(String(error.stdout).split("\n").concat(String(error.stderr).split("\n")).filter(line => /error|undefined/i.test(line)).slice(0, 40).join("\n"))
        process.exit(1)
    })
}
const files = (folder, end) => readdirSync(folder, {recursive: true}).filter(name => name.endsWith(end)).map(name => join(folder, name))

const fetchSource = () => {
    const patches = readdirSync(join(engine, "patches")).sort(), mark = join(source, ".patched")
    if (existsSync(mark)) {return}
    if (!existsSync(join(source, ".git"))) {
        run("git", ["clone", "--quiet", "--depth", "1", "--branch", Tag, "https://github.com/surge-synthesizer/surge.git", source])
    }
    const commit = execFileSync("git", ["rev-parse", "HEAD"], {cwd: source, encoding: "utf8"}).trim()
    if (commit !== Commit) {throw new Error(`${Tag} is ${commit}, not ${Commit}`)}
    run("git", ["submodule", "--quiet", "update", "--init", "--depth", "1", "--jobs", "4", ...Libraries.map(name => `libs/${name}`)], source)
    run("git", ["submodule", "--quiet", "update", "--init", "--depth", "1", "libs/filesystem/ghc-filesystem"], join(source, "libs/sst/sst-plugininfra"))
    // 128 bit on some machines and emulated in WebAssembly, where it is many times slower. The versions for Windows and ARM are 64 bit too
    for (const file of files(join(source, "libs/airwindows"), "").filter(name => /\.(h|cpp)$/.test(name))) {
        const text = readFileSync(file, "utf8")
        if (text.includes("long double")) {writeFileSync(file, text.replaceAll("long double", "double"))}
    }
    for (const patch of patches) {run("patch", ["-p1", "--silent", "-i", join(engine, "patches", patch)], source)}
    writeFileSync(mark, patches.join("\n"))
}

const collect = (from, target) => {
    const folder = join(engine, "lib", target)
    rmSync(folder, {recursive: true, force: true})
    mkdirSync(folder, {recursive: true})
    for (const file of files(from, ".a")) {copyFileSync(file, join(folder, file.split("/").at(-1)))}
    return folder
}

const jobs = only => String(Math.max(2, Math.floor(availableParallelism() / (only === undefined ? 2 : 1)))) // two builds share the machine

const buildNative = async only => {
    const folder = join(build, "native")
    run("cmake", ["-S", engine, "-B", folder, `-DSURGE=${source}`, "-DCMAKE_BUILD_TYPE=Release"])
    await start("cmake", ["--build", folder, "--parallel", jobs(only), "--target", "convert"])
    collect(folder, "native")
}

const buildWasm = async only => {
    const home = process.env.EMSDK ? join(process.env.EMSDK, "upstream/emscripten")
        : dirname(execFileSync("which", ["emcc"], {encoding: "utf8"}).trim())
    const folder = join(build, "wasm")
    const runtime = join(execFileSync(join(home, "em-config"), ["CACHE"], {encoding: "utf8"}).trim(), "sysroot/lib/wasm32-emscripten/pic")
    const missing = Runtime.filter(name => !existsSync(join(runtime, `${name}.a`)))
    if (missing.length > 0) {run(join(home, "embuilder"), ["build", "--pic", ...missing])}
    run(join(home, "emcmake"), ["cmake", "-S", engine, "-B", folder, `-DSURGE=${source}`, "-DCMAKE_BUILD_TYPE=Release"])
    await start("cmake", ["--build", folder, "--parallel", jobs(only), "--target", "surge"])
    const target = collect(folder, "wasm")
    for (const name of Runtime) {copyFileSync(join(runtime, `${name}.a`), join(target, `${name}.a`))}
    run(process.execPath, [join(engine, "hide.mjs"), ...files(target, ".a")])
}

const only = process.argv[2]
fetchSource()
await Promise.all([only === "wasm" ? null : buildNative(only), only === "native" ? null : buildWasm(only)])
console.log("engine/lib is ready")
