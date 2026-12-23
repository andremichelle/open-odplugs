// Copies what openDAW has not published to npm from a checkout next to this repository (../openDAW) into vendor/:
// the runtime of the sandboxed editor frame, the types of its messages and the icon library. Run it after an update
// of the SDK packages, with openDAW at the commit of that SDK: npm run vendor
import {execFileSync} from "node:child_process"
import {createRequire} from "node:module"
import {copyFileSync, writeFileSync} from "node:fs"
import {resolve} from "node:path"

const vendor = resolve(import.meta.dirname, "../vendor")
const openDAW = resolve(import.meta.dirname, "../../..", process.argv[2] ?? "openDAW")
const frame = resolve(openDAW, "packages/studio/plugin-frame")
const {build} = createRequire(resolve(openDAW, "package.json"))("esbuild")

execFileSync("npm", ["run", "build"], {cwd: frame, stdio: "inherit"})
copyFileSync(resolve(frame, "dist/frame-runtime.js"), resolve(vendor, "frame-runtime.js"))
copyFileSync(resolve(frame, "src/FrameProtocol.ts"), resolve(vendor, "FrameProtocol.ts"))
await build({
    entryPoints: [resolve(openDAW, "packages/studio/icons/src/IconLibrary.tsx")], outfile: resolve(vendor, "icon-library.js"),
    bundle: true, format: "esm", platform: "browser", target: "es2022", external: ["@opendaw/*"],
    jsx: "transform", jsxFactory: "createElement", jsxFragment: "Frag", logLevel: "warning"
})
const commit = execFileSync("git", ["rev-parse", "HEAD"], {cwd: openDAW, encoding: "utf8"}).trim()
writeFileSync(resolve(vendor, "README.md"), `# Vendored from openDAW

From https://github.com/andremichelle/openDAW at ${commit}, LGPL-3.0-or-later, not on npm. Written by
\`npm run vendor\` (scripts/vendor-frame.mjs), do not edit.

- \`frame-runtime.js\`: \`packages/studio/plugin-frame\`, runs a plugin's editor in its sandboxed frame
- \`FrameProtocol.ts\`: the messages between the page and that frame
- \`icon-library.js\`: \`packages/studio/icons\`, the icons an editor refers to by name
`)
