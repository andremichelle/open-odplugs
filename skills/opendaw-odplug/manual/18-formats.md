# Formats

Written from the source of openDAW for `@opendaw/plugin-kit` 0.0.10.

## The common device fields per kind

Copy these into the device box of a schema.json as they are, with the box's `pointerRules` and `tags`. `name` is the
plugin's box type. The plugin's own fields start at key 10.

### audio-effect

```json
{
  "type": "box",
  "class": {
    "name": "",
    "fields": {
      "1": {
        "type": "pointer",
        "name": "host",
        "pointerType": "AudioEffectHost",
        "mandatory": true
      },
      "2": {
        "type": "int32",
        "name": "index",
        "constraints": "index",
        "unit": ""
      },
      "3": {
        "type": "string",
        "name": "label"
      },
      "4": {
        "type": "boolean",
        "name": "enabled",
        "value": true
      },
      "5": {
        "type": "boolean",
        "name": "minimized",
        "value": false
      }
    }
  },
  "pointerRules": {
    "accepts": [
      "Device",
      "Selection",
      "MetaData",
      "SideChain"
    ],
    "mandatory": false
  },
  "tags": {
    "type": "device",
    "device-type": "audio-effect"
  }
}
```

### midi-effect

```json
{
  "type": "box",
  "class": {
    "name": "",
    "fields": {
      "1": {
        "type": "pointer",
        "name": "host",
        "pointerType": "MIDIEffectHost",
        "mandatory": true
      },
      "2": {
        "type": "int32",
        "name": "index",
        "constraints": "index",
        "unit": ""
      },
      "3": {
        "type": "string",
        "name": "label"
      },
      "4": {
        "type": "boolean",
        "name": "enabled",
        "value": true
      },
      "5": {
        "type": "boolean",
        "name": "minimized",
        "value": false
      }
    }
  },
  "pointerRules": {
    "accepts": [
      "Device",
      "Selection",
      "MetaData"
    ],
    "mandatory": false
  },
  "tags": {
    "type": "device",
    "device-type": "midi-effect"
  }
}
```

### instrument

```json
{
  "type": "box",
  "class": {
    "name": "",
    "fields": {
      "1": {
        "type": "pointer",
        "name": "host",
        "pointerType": "InstrumentHost",
        "mandatory": true
      },
      "2": {
        "type": "string",
        "name": "label"
      },
      "3": {
        "type": "string",
        "name": "icon"
      },
      "4": {
        "type": "boolean",
        "name": "enabled",
        "value": true
      },
      "5": {
        "type": "boolean",
        "name": "minimized",
        "value": false
      }
    }
  },
  "pointerRules": {
    "accepts": [
      "Device",
      "Selection",
      "MetaData",
      "SideChain"
    ],
    "mandatory": false
  },
  "tags": {
    "type": "device",
    "device-type": "instrument",
    "content": "notes"
  }
}
```

## The pointer rules of a parameter

A field with these rules is automatable and becomes a parameter:

```json
{"accepts":["Modulation","Automation","MIDIControl","MacroMapping"],"mandatory":false}
```

## Pointer types

The names a schema.json uses in `pointerType` and in `pointerRules.accepts`:

`MetaData`, `AudioBusses`, `AudioConnection`, `AudioEffectHost`, `AudioFile`, `AudioOutput`, `AudioPlayMode`, `AudioUnit`, `AudioUnits`, `Automation`, `AuxSend`, `Capture`, `ClipCollection`, `ConnectionCollection`, `Device`, `DeviceUserInterface`, `Editing`, `FileUploadState`, `Groove`, `InstrumentHost`, `MarkerEvents`, `MarkerTrack`, `MIDIControl`, `MIDIControllers`, `MIDIDevice`, `MIDIEffectHost`, `ModularSetup`, `Modulation`, `ModuleCollection`, `NoteEventCollection`, `NoteEventFeature`, `NoteEvents`, `NotesConnection`, `Parameter`, `ParameterController`, `PianoMode`, `ProjectMeta`, `RegionCollection`, `Sample`, `Selection`, `Shadertoy`, `SideChain`, `SignatureAutomation`, `SoundfontFile`, `StepAutomation`, `Timeline`, `TrackCollection`, `TransientMarkers`, `User`, `ValueEventCollection`, `ValueEvents`, `ValueInterpolation`, `VoltageConnection`, `WarpMarkers`, `NeuralAmpModel`, `InstrumentCompositeCell`, `AudioEffectCompositeCell`, `Pattern`, `ModulatorCollection`, `ModulatorSource`, `ScriptSideChain`, `ScriptRecord`, `ScriptValue`, `ScriptBuffer`, `ScriptBufferChunk`, `MasteringHost`, `GrooveCollection`, `GrooveStackEntries`, `KeyTrack`, `ChordTrack`, `ViewState`, `SamplerZone`, `SamplerGroup`, `SamplerGroupZone`, `SamplerModulation`, `EuclidLane`, `NoteEventChance`, `NoteEventGroup`, `NoteEventRepeat`, `FxBundlerMacro`, `FxBundlerMapping`, `MacroMapping`

## The schema format

The types of a schema.json (`packages/lib/box/src/schema.ts`). In a schema.json `E`, a pointer type, is its name.

```typescript
export const reserved = Object.freeze({type: "reserved", name: ""} as const)

export type ReservedType = typeof reserved

export type FieldName = {
    name: string
}
export type Referencable<E extends PointerTypes> = {
    pointerRules?: PointerRules<E>
}
export type FieldRecord<E extends PointerTypes> = {
    [K in FieldKey]: AnyField<E> & FieldName
}
export type ClassSchema<E extends PointerTypes> = {
    name: string
    fields: FieldRecord<E>
}
export type BoxSchema<E extends PointerTypes> = Referencable<E> & {
    type: "box"
    class: ClassSchema<E>
    ephemeral?: boolean
    resource?: ResourceType
    tags?: Record<string, string | number | boolean>
}
export type ObjectSchema<E extends PointerTypes> = {
    type: "object"
    class: ClassSchema<E>
    description?: string // the doc text of the generated script and SDK declarations
    script?: false // the plugin's script module composes it
}
export type ArrayFieldSchema<E extends PointerTypes> = {
    type: "array",
    element: AnyField<E>
    length: int
    description?: string // the doc text of the generated script and SDK declarations
    script?: string | false // the name a script reaches the list by, false when the plugin's script module composes it
}
export type PointerFieldSchema<E extends PointerTypes> = {
    type: "pointer"
    pointerType: E
    mandatory: boolean
    description?: string // the doc text of the generated script and SDK declarations
    script?: string // the name a script reaches the pointer by, when it differs from the field name
    fallback?: false // a deleted target leaves it pointing nowhere instead of at a replacement (a pattern's groove)
}
// what a field's constraints cannot say about it as a parameter (automation, knobs, menus): the rest derives from them
export type ParameterReset = float | boolean | "-Infinity"

export type ParameterSchema = {
    readonly name?: string // the display name, else the field name; in a list "#" stands for the element's number
    readonly curve?: { readonly type: "power", readonly exponent: number } | { readonly type: "center", readonly center: number }
    readonly labels?: ReadonlyArray<string> // stepped values shown as names, a float steps through 0 to the last index
    readonly off?: int // the value shown and typed as "Off"
    readonly offset?: int // added to an integer to show it (1 shows 0 as "1")
    readonly range?: { readonly min: int, readonly max: int } // the knob's range of an integer without one ("any")
    // "frequency": Hz below 1 kHz, kHz above, "bipolar-percent": -100 to 100 %, "note": 60 is C3, "octaves": semitones in octaves
    readonly format?: "frequency" | "bipolar-percent" | "note" | "octaves"
    readonly unitPrefix?: boolean // a number shown and typed with metric prefixes (ms, kHz)
    readonly fractionDigits?: int
    readonly anchor?: float // the unit value a bipolar knob grows from
    // what Reset restores when it is not the field's default, one per list element, "-Infinity" for a silent decibel value
    readonly reset?: ParameterReset | ReadonlyArray<ParameterReset>
    // no parameter of an automatable field, as the device had none (Vaporisateur's LFO sync)
    readonly omit?: true
    readonly unit?: string // the unit shown, when it differs from the field's
    readonly description?: string // the doc text of the generated script and SDK declarations
    readonly script?: string // the name a script reaches the field by, when the field's own is taken ("key")
}

export type Int32FieldSchema<E extends PointerTypes> = Referencable<E> & {
    type: "int32"
    value?: int
    unit: string
    constraints: Constraints.Int32
    script?: false // scripts do not reach the field (a migration's version)
    description?: string // the doc text of the generated script and SDK declarations
    parameter?: ParameterSchema
}
// constraints: "decibel" is the default decibel mapping decibel(-72.0, -12.0, 0.0), see lib-std value-mapping
export type Float32FieldSchema<E extends PointerTypes> = Referencable<E> & {
    type: "float32"
    value?: float | "-Infinity" // the string for a silent decibel default, JSON writes no infinity
    unit: string
    constraints: Constraints.Float32
    script?: false // scripts do not reach the field (a migration's version)
    description?: string // the doc text of the generated script and SDK declarations
    parameter?: ParameterSchema
}
export type BooleanFieldSchema<E extends PointerTypes> = Referencable<E> & {
    type: "boolean"
    value?: boolean
    script?: false // scripts do not reach the field (a migration's version)
    description?: string // the doc text of the generated script and SDK declarations
    parameter?: ParameterSchema
}
export type StringFieldSchema<E extends PointerTypes> = Referencable<E> & {
    type: "string"
    value?: string
    values?: ReadonlyArray<string> // the only values it takes, chosen from a list
    script?: false // scripts do not reach the field
    description?: string // the doc text of the generated script and SDK declarations
}
export type BytesFieldSchema<E extends PointerTypes> = Referencable<E> & {
    type: "bytes"
    value?: Int8Array
}
export type PrimitiveFieldSchema<E extends PointerTypes> =
    | Int32FieldSchema<E>
    | Float32FieldSchema<E>
    | BooleanFieldSchema<E>
    | StringFieldSchema<E>
    | BytesFieldSchema<E>
export type FieldSchema<E extends PointerTypes> = Required<Referencable<E>> & {
    type: "field"
    description?: string // the doc text of the generated script and SDK declarations
}
export type AnyField<E extends PointerTypes> = (
        | FieldSchema<E>
        | PointerFieldSchema<E>
        | PrimitiveFieldSchema<E>
        | ArrayFieldSchema<E>
        | ObjectSchema<E>
        | ReservedType)
    & { deprecated?: true }
```

The constraints of numbers (`packages/lib/box/src/constraints.ts`):

```typescript
export namespace Constraints {
    export type Int32 =
        | { min: int, max: int }
        | { length: int }
        | { values: Array<int> }
        | "non-negative"
        | "positive"
        | "index"
        | "any"

    export type Float32 =
        | { min: float, max: float, scaling: "linear" | "exponential" }
        | { min: float, mid: float, max: float, scaling: "decibel" }
        | "unipolar" | "bipolar" | "decibel" | "non-negative" | "positive" | "any"
}
```

## Icon names

The values of plugin.json `icon`, `factory.icon` and the `icon` options of the house controls:

`Add`, `Adsr`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `ArrowUp`, `AudioBus`, `AudioDevice`, `AudioFile`, `AutoGain`, `Automation`, `BassGuitar`, `Book`, `Box`, `Browse`, `Bug`, `Capture`, `Chain`, `ChatEmpty`, `ChatMessage`, `Copy`, `Maximizer`, `Fold`, `Folder`, `Charts`, `Checkbox`, `Clips`, `Close`, `CloudFolder`, `Code`, `CollapseDown`, `Compressor`, `Connected`, `Cube`, `Cursor`, `Curve`, `Dattorro`, `Delete`, `Dial`, `DinSlot`, `Disconnected`, `Divide`, `DragConnections`, `Dropdown`, `Dropbox`, `DrumSet`, `Tidal`, `Duration`, `EditBox`, `Effects`, `Embed`, `EQ`, `Eraser`, `Exclude`, `Exit`, `ExpandWidth`, `FileList`, `Film`, `Flask`, `Focus`, `Fullscreen`, `Gate`, `Generator`, `GoogleDrive`, `Nextcloud`, `Groove`, `Guitar`, `GuitarTab`, `Headphone`, `Heart`, `Help`, `HighPass`, `HighShelf`, `Insert`, `InsertDown`, `Invert`, `Info`, `Lock`, `Loop`, `LoopEnd`, `LoopStart`, `LowPass`, `LowShelf`, `Magnet`, `MainMenu`, `Maximized`, `Menu`, `Merge`, `Metronome`, `Microphone`, `Midi`, `Minimized`, `Mix`, `Mixing`, `Mute`, `NanoWave`, `NeuralAmp`, `New`, `NoAudio`, `Note`, `NotePad`, `Notification`, `OpenDAW`, `Panel`, `Paste`, `Peak`, `Pencil`, `Piano`, `Play`, `Playfield`, `PlayOnce`, `PlayRepeat`, `PlayAlternate`, `Pointer`, `Popout`, `Primary`, `Random`, `Record`, `Rectangle`, `Redo`, `Region`, `Robot`, `RoundDown`, `RoundUp`, `Run`, `Sawtooth`, `Saxophone`, `Scissors`, `Search`, `Share`, `SelectDown`, `SelectUp`, `Shadertoy`, `Shutdown`, `Signalsmith`, `Sine`, `Solo`, `SoundFont`, `Speaker`, `SpeakerHeadphone`, `Square`, `Stack`, `Start`, `Stereo`, `Stop`, `Subtract`, `Sun`, `Swap`, `System`, `Table`, `Tape`, `TapeReel`, `Time`, `Timeline`, `Tone3000`, `Tool`, `Triangle`, `Undo`, `Unknown`, `UserFolder`, `Velocity`, `Vinyl`, `Vocoder`, `Volume`, `VUMeter`, `Warning`, `Waveform`, `Zeitgeist`, `Github`, `Discord`, `Instagram`, `LinkedIn`, `Neon`, `Ring`, `Noise`, `Vaporisateur`, `FolderOpen`, `FolderAdd`, `FolderTrash`, `Modulation`, `Alternate`, `PingPong`, `Forward`, `Backward`, `Bipolar`, `Convolver`, `StereoSplit`, `Tubular`, `Algorithm`, `WebClap`, `ZoomFit`, `CodeClose`, `CallMic`, `CallMicOff`, `CallCamera`, `CallCameraOff`, `CallScreen`, `CallHand`, `CallPhone`, `CallHangup`, `Broadcast`, `Surgeon`, `RecordStudio`, `PencilStep`, `TimeSelection`, `Server`, `Click`, `DoubleClick`, `Drag`, `MidSideSplit`, `CompositeOverview`, `CompositeOverviewClose`, `OpenDrum`, `CommunityFolder`, `Bell`, `toName`, `fromName`

## Colour names

The values of the `color` options of the house controls:

`white`, `blue`, `green`, `yellow`, `cream`, `orange`, `red`, `purple`, `menuActive`, `bright`, `gray`, `dark`, `shadow`, `black`, `background`, `panelBackground`, `panelBackgroundBright`, `panelBackgroundDark`, `headerBackground`, `footerBackground`

## The reference plugin

The plugin `init my-gain com.example.gain "My Gain"` writes, file by file.

### plugin.json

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
    "manual": "",
    "tags": ["utility"],
    "boxType": "com.example.gain:MyGainDeviceBox",
    "module": "com_example_gain.wasm",
    "editor": "editor.js"
}
```

### schema.json

```json
[
    {
        "type": "box",
        "class": {
            "name": "com.example.gain:MyGainDeviceBox",
            "fields": {
                "1": {"type": "pointer", "name": "host", "pointerType": "AudioEffectHost", "mandatory": true},
                "2": {"type": "int32", "name": "index", "constraints": "index", "unit": ""},
                "3": {"type": "string", "name": "label"},
                "4": {"type": "boolean", "name": "enabled", "value": true},
                "5": {"type": "boolean", "name": "minimized", "value": false},
                "10": {
                    "type": "float32", "name": "gain",
                    "pointerRules": {"accepts": ["Modulation", "Automation", "MIDIControl", "MacroMapping"], "mandatory": false},
                    "value": 0, "constraints": {"min": -24, "max": 24, "scaling": "linear"}, "unit": "dB",
                    "parameter": {"unit": "db", "fractionDigits": 1, "anchor": 0.5, "description": "Gain in dB (-24 to 24, default 0)"}
                }
            }
        },
        "pointerRules": {"accepts": ["Device", "Selection", "MetaData", "SideChain"], "mandatory": false},
        "tags": {"type": "device", "device-type": "audio-effect"}
    }
]
```

### Cargo.toml

```toml
[package]
name = "com-example-gain"
version = "1.0.0"
edition = "2021"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
abi = {path = "node_modules/@opendaw/plugin-kit/crates/abi"}
math = {path = "node_modules/@opendaw/plugin-kit/crates/math"}
dsp = {path = "node_modules/@opendaw/plugin-kit/crates/dsp"}

[workspace]

[profile.release]
opt-level = 3
lto = true
panic = "abort"
strip = true
```

### src/lib.rs

```rust
#![cfg_attr(target_family = "wasm", no_std)]

use abi::{float_value, AudioEffect, Block, ParamValue};
use dsp::db_to_gain;
use math::value_mapping::Linear;

// the field key of `gain` in schema.json and its mapping from the knob's 0..1 to dB
const GAIN_FIELD: [u16; 1] = [10];
const GAIN_MAPPING: Linear = Linear {min: -24.0, max: 24.0};

pub struct State {
    gain: f32,
    gain_id: u32
}

pub struct Effect;

impl AudioEffect for Effect {
    type State = State;

    fn init(state: &mut State, _sample_rate: f32) {
        state.gain = 1.0;
        state.gain_id = abi::bind_parameter(&GAIN_FIELD);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        if id == state.gain_id {state.gain = db_to_gain(float_value(value, &GAIN_MAPPING))}
    }

    fn process_audio(state: &mut State, output: [&mut [f32]; 2], block: &Block) {
        let Some(input) = abi::resolve_input(abi::MAIN_INPUT) else {return};
        let [in_left, in_right] = input.channels();
        let [out_left, out_right] = output;
        for index in block.s0 as usize..block.s1 as usize {
            out_left[index] = in_left[index] * state.gain;
            out_right[index] = in_right[index] * state.gain;
        }
    }
}

abi::export_audio_effect!(Effect);
```

### editor/index.tsx

```tsx
import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"

const className = Html.adoptStyleSheet(css, "MyGainEditor")

export default (context: PluginEditorContext): HTMLElement => {
    const factory = DefaultFactory.of(context)
    const gain = context.parameters.number("gain")
    return (
        <div className={className}>
            <div className="gain">{factory.knob(gain)}</div>
        </div>
    )
}
```

### editor/Editor.sass

```sass
component
  display: grid
  grid-template: repeat(3, 56px) / 56px
  row-gap: 4px

  > div.gain
    grid-row: 2
```
