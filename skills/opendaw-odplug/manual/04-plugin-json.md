# plugin.json

The manifest. openDAW reads it when the plugin is installed and lists the device by it. Its type is `PluginManifest`.

```json
{
    "id": "com.example.gain",
    "key": "MyGain",
    "version": "1.0.0",
    "kind": "audio-effect",
    "name": "My Gain",
    "icon": "Waveform",
    "brief": "Gain",
    "description": "Changes the level of the signal",
    "license": "MIT",
    "manual": "",
    "tags": ["utility"],
    "boxType": "com.example.gain:MyGainDeviceBox",
    "module": "com_example_gain.wasm",
    "editor": "editor.js"
}
```

## Fields

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | yours for life: a letter, then lower case letters, digits, `.`, `_`, `-`, at most 128 characters |
| `key` | yes | the name scripts and presets use (`unit.addAudioEffect("MyGain")`) |
| `version` | yes | `major.minor.patch` |
| `kind` | yes | `instrument`, `audio-effect` or `midi-effect` |
| `name` | yes | shown in the device browser and on the device |
| `icon` | yes | the name of one of openDAW's icons |
| `brief` | yes | a few words in the device browser |
| `description` | yes | what it does and how it sounds: shown in the device browser and on its page on the openDAW Community, at most 2000 characters |
| `license` | no | the license you share it under, see [License](#license) |
| `manual` | yes | the url of the plugin's manual, `""` without one |
| `tags` | yes | words the device browser filters by |
| `boxType` | yes | the device box type in schema.json, `<id>:<Key>DeviceBox` |
| `module` | yes | the DSP module file |
| `editor` | no | the editor file. Without it the device shows generic controls for its parameters |
| `workers` | no | worker modules the DSP hands jobs to, see [Workers](./09-workers.md) |
| `editorWorkers` | no | worker modules the editor calls, see [Workers](./09-workers.md) |
| `migrate` | no | the module upgrading older boxes, see [Migrations](./15-migrations.md) |
| `script` | no | the script module, see [Scripts](./14-scripts.md) |
| `accepts` | no | what the studio hands the import module, only `["soundfont"]` today |
| `import` | no | the import module, see [The Import Module](./13-import.md) |
| `presets` | no | the file with the presets the plugin brings along, see [Presets](./23-presets.md) |
| `shortcuts` | no | the editor's keyboard shortcuts by id |
| `create` | no | the values a new device starts with |
| `createBoxes` | no | the plugin's own boxes a new device starts with |

## License

The openDAW Community reads `license` and `description` from this file, they win over what is typed into its form. It
takes open licenses: `MIT`, `GPL-3.0`, `LGPL-3.0`, `AGPL-3.0`, `MPL-2.0`, `Apache-2.0`, `BSD-3-Clause`, `ISC`, `CC0-1.0`
and `Unlicense`, the GPL ones also with `-only` or `-or-later`. It refuses a file that names another one. Without
`license` the form asks for it. A port keeps the license of its original and names the author in `description`.

To change either one on the Community, change it here, raise `version` and upload the new build.

## File names

`module`, `editor`, `migrate`, `import`, `script` and every worker name a plain file: a lower case letter, then lower
case letters, digits and `_`, ending in `.wasm` or `.js` (`com_example_gain.wasm`, `editor.js`). The kit builds each
from its folder:

| Field | Built from |
|---|---|
| `module` | `Cargo.toml` and `src/` |
| `editor` | `editor/index.tsx` or `editor/index.ts` |
| `import` | `import/index.ts` |
| `script` | `script/index.ts` |
| `migrate` | `migrate/index.ts` |
| a worker `my_worker.wasm` | the crate `workers/my-worker/` |

`presets` names a plain file too, ending in `.json` (`presets.json`). It lies next to plugin.json. The kit checks it and packs
it without the white space.

## shortcuts

Keys the editor handles, listed in openDAW's shortcuts so users can rebind them. The id is the plugin's own, the
editor binds it with `context.shortcuts.on(element, id, action)`. `code` is a `KeyboardEvent.code` (`"KeyA"`,
`"ArrowUp"`) or `"DeleteAction"` (Delete and Backspace). The type is `PluginShortcut`.

```json
"shortcuts": {
    "delete-lane": {"code": "DeleteAction", "description": "Delete the focused lane"},
    "next-step": {"code": "ArrowRight", "alt": true, "description": "Select the next step"}
}
```

## create

Values a new device starts with, by field path (schema names joined with `.`, list elements by their index). A value
is written as it is. Three forms do more. The type is `PluginCreateValue`.

| Form | Meaning |
|---|---|
| `12`, `true`, `"saw"` | the value |
| `{"type": "init", "value": 12}` | the value, also kept as the field's initial value |
| `{"type": "random", "min": 0, "max": 65536}` | a random integer from `min` up to `max`, `max` excluded (a seed) |
| `{"type": "refer", "target": "groove"}` | a pointer refers to a box of the project. `groove` is the project's global groove |

```json
"create": {
    "version": 1,
    "seed": {"type": "random", "min": 0, "max": 2147418112},
    "patterns.1.steps": 12
}
```

## createBoxes

The plugin's own boxes a new device starts with, in this order. `box` is the box type, `into` the path of the
collection field of the device box the new box points into, `values` its starting values like `create`. The type is
`PluginCreateBox`. See [schema.json](./05-schema-json.md) for collections.

```json
"createBoxes": [
    {"box": "com.example.steps:StepBox", "into": "steps", "values": {"label": "Step 1"}}
]
```

Boxes that point at each other, the modules and cables of a modular synth, get an `id`. A `refer` in a later entry names
that `id`, or `device` for the device box, and with `field` the path of one of its fields:

```json
"createBoxes": [
    {"id": "osc", "box": "com.example.patch:OscillatorBox", "into": "modules"},
    {"id": "out", "box": "com.example.patch:OutBox", "into": "modules"},
    {"box": "com.example.patch:CableBox", "into": "cables", "values": {
        "source": {"type": "refer", "target": "osc", "field": "output"},
        "target": {"type": "refer", "target": "out", "field": "input"}
    }}
]
```

The device can point at one of them too: `"create": {"patch": {"type": "refer", "target": "patch", "field": "owner"}}` with the
`id` of an entry waits until the boxes exist.

`id` and `field` need a `@opendaw/plugin-kit` newer than 0.0.13.
