# Problems and Their Causes

Symptoms seen while building odPlugs, what caused them and what helps.

## Build and tests

| Symptom | Cause | Fix |
|---|---|---|
| the build asks for the target `wasm32-unknown-unknown` | a worker builds with your default Rust toolchain, the DSP does not | `rustup target add wasm32-unknown-unknown` |
| the build warns about `wasm-opt` | binaryen is not installed | the plugin works, `brew install binaryen` makes the module smaller and faster |
| tests in `tests/` do not find the crate | the crate is only a `cdylib` | `crate-type = ["cdylib", "lib"]` |
| tests with workers pass alone and fail together | all test threads share 256 native job slots | run them one after the other behind a `static Mutex` |
| two fresh instances differ in a test | statics of the worker crate keep a cache from the first run, or `init` leaves a field unset | run each render in a thread of its own when the cache is thread local, set every field in `init` |

## Sound

| Symptom | Cause | Fix |
|---|---|---|
| a dropout when the device is added | heavy work in `init`, or a state so large that zeroing it takes a whole block | move the work to a [worker](./09-workers.md), keep the state below about 30 MB |
| a dropout some time after adding | a large worker result copied in one block | fetch it in parts of about 128 KB, one per block |
| the first note of bar 1 or after a loop is missing | voices are ended on `DISCONTINUOUS` or on a transport change | end a voice only on its note-off, a choke or `reset` |
| a note-off ends the wrong note | matched by pitch | match by `id` |
| the first notes of an exported file are missing | the results of the worker were not taken over yet | while a note waits, take over all parts that are done |
| an export takes much longer than before | background jobs that fill a cache, the export waits for each | stop filling when jobs come back within one block |
| two exports of a project differ | a random seed from outside the project, or sound that depends on when a job was done | seed from the device's uuid or a field, wait for the exact result when it comes at once |
| `reset` or `init` takes far longer than a block in a port of a circuit model | the original runs the circuit for a while until its capacitors are charged | run it once in a native build, store the settled state as constants and copy it, and test that it plays like a warmed up one |
| the sound stops and the engine restarts | a panic, for example an index out of bounds, or `float_value` on an `int32` field | clamp and return early, use the resolver of the field's type |
| pitch or decay drift against an `f64` original | a factor close to 1 in `f32` | store the step minus one, see [Porting](./20-porting.md#from-f64-to-f32) |
| `sqrt` costs far more than it should | `math::sqrt` and `libm::sqrt` compute the root step by step in wasm | `f64x2_extract_lane::<0>(f64x2_sqrt(f64x2_splat(x)))` from `core::arch::wasm32`, two roots for the price of one |

## The panel

| Symptom | Cause | Fix |
|---|---|---|
| the panel shows an error in openDAW and works on the testing site: `The plugin declares no shortcut '…'`, though plugin.json declares it | openDAW up to December 2026 hands a panel the shortcuts of its stock plugins only, `context.shortcuts.on` throws for an installed odPlug | catch it and listen to `keydown` on the element instead, as [Ro Mono 303](https://github.com/andremichelle/open-odplugs/blob/main/plugins/ro-mono-303/editor/keyboard.ts) does |
| a knob's title ends in an ellipsis | the column is narrower than the title | 56 pixel columns, wider when there is only one |
| the device's name in the header is cut or missing | the editor is narrower than 66 pixels plus the name | a wider column, see [House Design](./11-house-design.md#the-body) |
| `grid-row` on a control has no effect | some controls draw no box of their own | wrap the control in a `div` and place the `div` |
| a drop-down is too large | its default size is that of a dialog | `font-size: 12px` on its `button`, see [House Design](./11-house-design.md#controls) |
| `instanceof` is false for an object of the project | the editor bundles its own copy of the class | use the context's API, `import type` only |
| elements with `position: absolute` sit up and left of a canvas that fills the panel, its lower edge is cut | the root has a padding of 8 and 4 pixels, which moves the canvas but not them | `padding: 0` on `component` when the panel draws its own background |
| a control given to `ui.parameter` does not react, or sits in the wrong place | `ui.parameter` returns a new element around the one it gets | put the returned element into the panel |
| a slider of your own runs ahead of the pointer | `ui.parameter` drags 1.5 times as fast as `trackLength` says | `guide: {trackLength: <travel in px>, ratio: 1.0}` |
| after a drag that ends in `context.revert()` the device is gone or silent, or something else is undone | `revert` drops every edit of the project that is still open, also those from before the drag | write the old values back inside `edit(..., false)` and call `context.mark()` |
| the hint of `ui.tooltip` and the value of a knob or slider cover each other | the studio shows both right below the element | leave the hint out where `ui.parameter` shows a value, or pass it `flyout: false` |
| the panel loads no image or font from an address | the sandbox has no network | bundle it as a `data:` url |

## Installing

| Symptom | Cause | Fix |
|---|---|---|
| openDAW refuses the new version | the fields of a loaded box type changed | remove the plugin, reload openDAW, install the new file |
| openDAW refuses the plugin | a box type does not start with the id, or fields 1 to 5 are not those of the kind | compare schema.json with [Formats](./18-formats.md) |
| settings of older projects are gone or wrong | a field key was reused or got another type | never do it, add a key and write a [migration](./15-migrations.md) |

A problem that is not listed here and took you a while belongs into this list: symptom, cause, fix.
