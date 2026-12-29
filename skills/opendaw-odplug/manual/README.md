# The odPlug Manual

Everything needed to build a plugin for openDAW, for people and for AI agents.

| Chapter | Read it |
|---|---|
| [01 What an odPlug Is](./01-what-is-an-odplug.md) | first |
| [02 For VST and CLAP Developers](./02-for-vst-and-clap-developers.md) | when you know those formats |
| [03 Getting Started](./03-getting-started.md) | before the first build |
| [04 plugin.json](./04-plugin-json.md) | before the first build |
| [05 schema.json](./05-schema-json.md) | before you add a parameter or a field |
| [06 The DSP](./06-dsp.md) | before `src/lib.rs` |
| [07 Instruments and MIDI Effects](./07-instruments-and-midi.md) | when it plays or changes notes |
| [08 Host Services in the DSP](./08-host-services.md) | samples, soundfonts, tables, values for the editor |
| [09 Workers](./09-workers.md) | when something computes longer than a fraction of a block |
| [10 The Editor](./10-editor.md) | before `editor/index.tsx` |
| [11 House Design](./11-house-design.md) | before `editor/index.tsx`, and again before you show the panel |
| [12 Samples and Soundfonts in the Editor](./12-samples-soundfonts-in-the-editor.md) | when the user loads files |
| [13 Import](./13-import.md) | when a soundfont is dropped on the device |
| [14 Scripts](./14-scripts.md) | when scripts need more than the fields |
| [15 Migrations](./15-migrations.md) | when a shared plugin changes its fields |
| [16 Packing, Installing and the Sandbox](./16-packing-installing-sandbox.md) | before you share it |
| [17 Cookbook](./17-cookbook.md) | to find a stock device like yours |
| [18 Formats](./18-formats.md) | to look up a field, a type, a colour or an icon |
| [19 Testing](./19-testing.md) | before you hand anything over |
| [20 Porting a Plugin](./20-porting.md) | when an original exists |
| [21 Problems and Their Causes](./21-problems.md) | when something does not work |
| [22 Sharing](./22-sharing.md) | before you upload it to the openDAW Community |
| [23 Presets](./23-presets.md) | when the plugin brings its own presets, or its original has some |

## The API

After `npm install` the exact API of your version is in the plugin's `node_modules/@opendaw`:

| What | Where |
|---|---|
| what the DSP can call | `plugin-kit/crates/abi/src/lib.rs`, with `dsp` and `math` next to it |
| what the editor can call | `studio-adapters/dist/plugins/PluginEditorContext.d.ts` |
| the knobs, switches and canvases | `plugin-ui/dist/DefaultFactory.d.ts` |
| import, script and migration modules | `PluginImportModule.d.ts`, `PluginScriptContext.d.ts`, `PluginSandboxMigrations.d.ts` in `studio-adapters/dist/plugins` |

The same as web pages: [the TypeScript and Rust reference](https://dev.opendaw.studio/docs/plugins/).
