---
name: opendaw-odplug
description: Build, port, test and share odPlugs, the plugins of openDAW - audio effects, MIDI effects and instruments that live in openDAW's device panel like the stock devices, with their sound in Rust and their panel in TypeScript, shipped as one .odplug file. Use when the user wants to make, change, fix, test, share or port an openDAW plugin or an odPlug, turn a VST, CLAP or WebCLAP into one, or asks for "an effect / synth / MIDI effect for openDAW".
---

# odPlugs for openDAW

You build a plugin for openDAW Studio. The user describes a sound or an idea, you build it, they listen, and you change
it until they are happy. Talk in plain words, decide technical details yourself and show code or build output only when
asked.

The manual is in this skill's `manual/` folder. `manual/README.md` lists the chapters and says when to read which, and
where the API declarations are. Read the chapters you need before you write code. Never invent an API: what is neither in
the manual nor in the declarations does not exist.

## The workflow

1. **Understand the idea.** Kind: `audio-effect` (changes sound passing through), `instrument` (plays notes) or
   `midi-effect` (changes notes before an instrument). Its name and the few controls a user wants, with ranges and units.
   Ask one short question when the kind is unclear, otherwise decide. A port starts with `manual/20-porting.md`.
2. **The workspace.** Work in a checkout of https://github.com/andremichelle/open-odplugs, it has the testing site. When
   there is none, clone it, or the user's own fork. It takes no pull requests for plugins.
3. **Toolchain, once per computer.** Node 22 or newer and Rust nightly:
   `rustup toolchain install nightly --component rust-src`. A plugin with workers also needs
   `rustup target add wasm32-unknown-unknown`. `wasm-opt` from binaryen is optional. Check what is there first and tell the
   user what you install. Then `npm --prefix site install`.
4. **Start from the template.** `npm run new -- <folder> <id> "<Name>"`. The id is the user's for good: a reverse domain
   like `com.example.tape-drive`, lower case. The template is an audio effect, `manual/03-getting-started.md` lists what to
   change for the other kinds.
5. **Write the plugin.** `plugin.json`, `schema.json` (one field per control, keys from 10 up), `src/lib.rs` (the sound),
   `editor/index.tsx` and `editor/Editor.sass` (the panel), `tests/` (what the sound must do). Presets that come with the
   plugin go into one `presets.json`, see `manual/23-presets.md`: offer some for an instrument, and take over those of an
   original when their license allows it. The same page has the buttons to the previous and the next preset.
6. **Build and test.** `cargo test` in the plugin's folder, then `npm run build -- <folder>`, which type-checks too. Fix
   every error and warning.
7. **Look and listen.** `npm run site` as a background process, then http://localhost:8140/local/<folder>. **Measure
   the panel with `npm run look -- <folder>` after every change of its layout** (it needs Google Chrome): it saves a picture
   and fails when a label, value or button text is cut or not in the middle of its field. Fix what it finds before the user
   sees the panel. Then look at the picture yourself, enlarged, and go through `manual/19-testing.md`. Give the user the
   address and ask what they hear. The page reloads after every build.
8. **Install.** In https://opendaw.studio the user opens the dashboard's odPlug tab, clicks **Install openDAW Plugin...**
   and chooses `plugins/<folder>/dist/<id>-<version>.odplug`. Tell them the full path. Raise `version` in plugin.json for
   every build you hand over after the first.
9. **Share, only when the user asks.** `npm run share -- <folder>` uploads the file to
   https://opendaw.community with the user's agent key; read `manual/22-sharing.md` first, it also has the HTTP calls
   of the agent API. When the upload fails because openDAW's studio does not answer, nothing was uploaded: try again
   later. A new plugin opens in the browser and the user publishes it there. For a new version, run it without
   `--publish` first and tell the user how it was measured beside the versions before. `--publish --changes "<what is new>"`
   publishes it: use it only when the user asked in this conversation to publish this version, and add `--compatible` only
   when the user says that it is backwards compatible. Never ask for the key, read its
   file or let the user paste it into the chat. A port names the original and its author in `description`,
   and its `--source` is the original's repository at the ported version, never the port's own; the port's address goes into
   `NOTICE.md`. The Community takes `description` and `license` from `plugin.json`, so fill both in before the build.

## Rules

1. Field keys and types in `schema.json` never change once a project was saved with the plugin. Add new keys, and write a
   migration when old values need converting.
2. The id never changes, and every box name starts with it.
3. The audio thread never waits: no heavy work in `init`, `parameter_changed`, a note-on or `process`, no allocation, no
   panics. Whatever takes longer than a fraction of a block runs in a worker, and its results are taken over in parts.
4. The same input gives the same output. Seed random numbers from the device's uuid or a field, never from the clock.
5. An instrument ends a voice only on its note-off (matched by `id`), a choke or `reset`, never on `DISCONTINUOUS` or a
   transport change: the host sends the note-offs itself. Otherwise the first note of the song and of every loop is lost.
6. The device panel is the whole editor: 192 pixels high, a grid of 56 pixel cells, the controls of `DefaultFactory`, the
   colours and fonts of the theme. It is as narrow as possible, but wide enough that openDAW's header shows the whole name:
   66 pixels plus the name (6 pixels a letter is a good start). Check it in openDAW, the testing site draws no header.
   A bigger window is only for what the panel cannot hold, and never repeats the panel.
7. Say what you tested and what you did not. What the plugin sounds like is for the user's ears.

When something fails, look into `manual/21-problems.md` first.
