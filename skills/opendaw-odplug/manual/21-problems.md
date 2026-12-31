# Problems and Their Causes

Symptoms seen while building odPlugs, what caused them and what helps.

## Build and tests

| Symptom | Cause | Fix |
|---|---|---|
| the build asks for the target `wasm32-unknown-unknown` | a worker builds with your default Rust toolchain, the DSP does not | `rustup target add wasm32-unknown-unknown` |
| the build warns about `wasm-opt` | binaryen is not installed | the plugin works, `brew install binaryen` makes the module smaller and faster |
| tests in `tests/` do not find the crate | the crate is only a `cdylib` | `crate-type = ["cdylib", "lib"]` |
| `npm run new` refuses a name | names have letters, digits and spaces only | make it with a plain name, then write the real one, such as "OB-Xf", into plugin.json |
| a new instrument gets audio and plays no notes | `npm run new` makes an audio effect | `"kind": "instrument"` in plugin.json, `abi::export_instrument!` in `lib.rs` |
| `presets: 'Pads/Warm' names 'cutof', which is no value of ...` | a path in the preset file that schema.json does not have | the names of schema.json, joined with `.` ([Presets](./23-presets.md)) |
| the preset menu lists nothing of the plugin | `presets` is missing in plugin.json, or the installed kit is 0.0.10 or older and left the file out | name the file, `npm update` in the plugin's folder |
| tests with workers pass alone and fail together | all test threads share 256 native job slots | run them one after the other behind a `static Mutex` |
| two fresh instances differ in a test | statics of the worker crate keep a cache from the first run, or `init` leaves a field unset | run each render in a thread of its own when the cache is thread local, set every field in `init` |
| `'surge_worker.wasm' is in the plugin twice` when packing | the same file is in `"workers"` and `"editorWorkers"` | a crate for each. The linker drops what one does not call, so the second can be small |
| `'name' is no field name` when the testing site loads the plugin | some names are reserved in a box, `name` among them, also in nested objects | another name (`title`) |
| `No loader is configured for ".woff2" files` | the build bundles `.json`, `.sass` and code only | the bytes as base64 in a `.json`, see the font of [Surge XT](https://github.com/andremichelle/open-odplugs/blob/main/plugins/surge-xt/editor/skin.ts) |
| linking C++ objects into a worker fails with a feature that is `used by … but is not allowed` | the objects of Emscripten name features the Rust target does not | `cargo:rustc-link-arg=--no-check-features` in `build.rs` |
| a C++ engine in a worker traps at its first call, or its tables are zero | nothing runs the constructors of its statics | call `__wasm_call_ctors()` once before anything else |
| two devices with a C++ engine disturb each other, or the second traps once the first is removed | a `static` inside a function was made in the memory of the first device | make those before the first device, in memory that all share |

## Sound

| Symptom | Cause | Fix |
|---|---|---|
| a dropout when the device is added | heavy work in `init`, or a state so large that zeroing it takes a whole block | move the work to a [worker](./09-workers.md), keep the state below about 30 MB |
| a dropout some time after adding | a large worker result copied in one block | fetch it in parts of about 128 KB, one per block |
| presets of a port sound right one by one in the tests of the parameters, and a few are far off | a setting only presets use: a rate of 0, a value older versions stored in another way | render every preset with the original too ([Presets](./23-presets.md)) |
| the first note of bar 1 or after a loop is missing | voices are ended on `DISCONTINUOUS` or on a transport change | end a voice only on its note-off, a choke or `reset` |
| a note-off ends the wrong note | matched by pitch | match by `id` |
| the first notes of an exported file are missing | the results of the worker were not taken over yet | while a note waits, take over all parts that are done |
| an export takes much longer than before | background jobs that fill a cache, the export waits for each | stop filling when jobs come back within one block |
| two exports of a project differ | a random seed from outside the project, or sound that depends on when a job was done | seed from the device's uuid or a field, wait for the exact result when it comes at once |
| `reset` or `init` takes far longer than a block in a port of a circuit model | the original runs the circuit for a while until its capacitors are charged | run it once in a native build, store the settled state as constants and copy it, and test that it plays like a warmed up one |
| silent or wrong in the studio, right in the tests and in an own host | parameters and fields are counted apart, an id of one is also an id of the other, but both were kept in one list | a list for `bind_parameter` and one for `observe_field`, and listen on the testing site before a port is called done |
| single notes of a port are duller than the original, at the lowest key of a wave table | the table's limit and the note's frequency are rounded differently | compare with a small tolerance, and test every key |
| a filter or another setting of a loaded preset has no effect until some value moves | values that arrive while nothing sounds are taken up on a silent path that does not tell every stage about it | let each path that takes values up report the change, and test a setting that was made before the first note, with a signal that it must change |
| the elements of an array should start with values of their own | an array has one default for all its elements | make them named objects, `op1`, `op2`, each with its own defaults |
| the sound stops and the engine restarts | a panic, for example an index out of bounds, or `float_value` on an `int32` field | clamp and return early, use the resolver of the field's type |
| pitch or decay drift against an `f64` original | a factor close to 1 in `f32` | store the step minus one, see [Porting](./20-porting.md#from-f64-to-f32) |
| `sqrt` costs far more than it should | `math::sqrt` and `libm::sqrt` compute the root step by step in wasm | `f64x2_extract_lane::<0>(f64x2_sqrt(f64x2_splat(x)))` from `core::arch::wasm32`, two roots for the price of one |

## The panel

| Symptom | Cause | Fix |
|---|---|---|
| variables or colours set on `component` itself have no effect | a character like `▶` in the Sass file: Sass puts a byte-order mark in front, which spoils the first rule | keep Sass files ASCII, draw the shape with borders |
| a button of several choices does nothing when clicked | `ui.parameter` around the buttons takes the clicks | `factory.radioGroup`, or `ui.parameter` with `{change: false}` and `onclick` on the button |
| a control sits in the wrong cell of a grid | some children have a fixed `grid-row`, the others fill the gaps | place all children or none |
| titles in `h3` and `h5` are capitalised or spaced out | the studio's styles for headings | `text-transform: none` and `letter-spacing: normal` |
| a note does not react to the wheel, pressure or pitch bend | odPlugs receive none of them | give each a parameter |
| a switch does nothing | `ui.parameter` switches a boolean on a click, an own `onclick` switches it back | leave the click to `ui.parameter` |
| `format: "bipolar-percent"` shows wrong values | it expects a value from 0 to 1 | use it with `"constraints": "unipolar"` only |
| the panel shows an error in openDAW and works on the testing site: `The plugin declares no shortcut '…'`, though plugin.json declares it | openDAW up to December 2026 hands a panel the shortcuts of its stock plugins only, `context.shortcuts.on` throws for an installed odPlug | catch it and listen to `keydown` on the element instead, as [Ro Mono 303](https://github.com/andremichelle/open-odplugs/blob/main/plugins/ro-mono-303/editor/keyboard.ts) does |
| labels look off-centre in their fields: more space below than above, or a menu's value larger than the others | the rows of title and value are stretched over the field, and a menu's label takes its size from its button | rows of one text line with `align-content: center`, `font-size: calc(8px / 0.75)` on the button, see [House Design](./11-house-design.md#controls), then `npm run look` |
| a screenshot of the panel shows only its upper left part | Chrome paints a sandboxed frame partly when only the page is scaled | start it with `--force-device-scale-factor` |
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
| `align-self`, a class or a `style` on what `ui.parameter` returns does nothing | that element is `display: contents`, it has no box | style the element inside, `.cell .knob` instead of `.cell > :first-child` |
| a button that removes the sample does nothing, the page reports `Target _AudioFileBox … requires an edge` | the pointer was deferred and the project's audio file stayed without a user | inside the same edit read `boxes.targetOf(pointer)` first, defer the pointer, then call `boxes.releaseSample(uuid)` |
| a button opens a window on the testing site, in openDAW nothing happens | it calls `ui.window` on `pointerdown`. openDAW opens windows, menus, dialogs and file pickers only once the browser counts the press as the user's, a moment later | call them on `click` |
| elements of the panel or the window do not react to the pointer, or fill everything | the frame has styles of its own for a few class names, `layer` is one of them (`pointer-events: none`, the size of the frame) | use another class name |
| after a value was typed, the window's shortcuts do nothing | the input of `ui.floatingInput` took the focus along when it closed | focus the root again when the promise settles, it needs a `tabIndex` |
| an int field of a table at -1 acts like its default | -1 has the same bits as `TABLE_NONE`, the DSP took it for a missing field | read int columns with `int`, and compare with `TABLE_NONE` only where -1 is no value |
| in a live room two people load presets at once and the plugin is empty afterwards | the patch box sits in an `exclusive` field, each side deletes the other's | let the device point at the patch box, see [Presets with boxes](./23-presets.md#presets-with-boxes) |
| a new build of the plugin does not show in openDAW, the old one runs | the version is the same, and the dialog after the import was not confirmed | confirm it, or raise `version` |
| a window with `resizable: true` cannot be made smaller by a test that drives Chrome | the remote control sends the mouse to the frame's own process, a real mouse stays with the grip | start Chrome with `--disable-site-isolation-trials --disable-features=IsolateSandboxedIframes` |
| a window opens and stays empty | an exception while it was built, often a field name that the schema does not have | the testing site lists it under Messages |
| the arrow to the next preset is disabled on a new device | an "Init" preset without values fits a new device, and as one without a group it is the last of the list | give it a group of its own and name it first in the file, see [Presets](./23-presets.md#buttons-for-the-previous-and-the-next-preset) |
| the panel loads no image or font from an address | the sandbox has no network | bundle it as a `data:` url |

## Installing

| Symptom | Cause | Fix |
|---|---|---|
| openDAW refuses the new version | the fields of a loaded box type changed | remove the plugin, reload openDAW, install the new file |
| the text of an editor is not in its font, the console says that loading it was refused | the sandbox lets an editor load no font, not even from a `data:` url | bundle the bytes: `document.fonts.add(new FontFace("Name", bytes))`. Images from `data:` urls work |
| openDAW refuses the plugin | a box type does not start with the id, or fields 1 to 5 are not those of the kind | compare schema.json with [Formats](./18-formats.md) |
| settings of older projects are gone or wrong | a field key was reused or got another type | never do it, add a key and write a [migration](./15-migrations.md) |

A problem that is not listed here and took you a while belongs into this list: symptom, cause, fix.
