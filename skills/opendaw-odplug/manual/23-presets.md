# Presets

A plugin can bring its own presets along, a handful or many hundreds. They come in one file inside the `.odplug` and show in
the preset menu of the device's header (the folder icon), a submenu for each group. A click sets the device to the preset.

[OB-Xf](https://github.com/andremichelle/open-odplugs/tree/main/plugins/obxf) ships 492 presets in 18 groups this way.

## Adding them

1. Write `presets.json` next to plugin.json.
2. Name it in plugin.json: `"presets": "presets.json"`.
3. Build. The kit checks every preset against schema.json and packs the file. It needs a `@opendaw/plugin-kit` newer than
   0.0.10. The older ones leave the file out, `npm run build` in this repository says so.

```json
{
    "license": "CC0-1.0",
    "keep": ["wheel"],
    "presets": [
        {"name": "Warm Pad", "group": "Pads", "author": "Ada", "values": {"cutoff": 820.5, "attack": 900}},
        {"name": "Sync Lead", "group": "Leads", "author": "Ada", "values": {"oscSync": true, "steps.3.velocity": 0.5}}
    ]
}
```

| Key | Required | Meaning |
|---|---|---|
| `presets` | yes | the presets, in the order of the menu |
| `keep` | no | fields no preset touches |
| `license` | no | the license of the presets, when it is not the plugin's |

| Key of a preset | Required | Meaning |
|---|---|---|
| `name` | yes | shown in the menu, once per group |
| `group` | no | the submenu. The groups come in the order the file names them first, presets without one below them |
| `author` | no | who made it. It is kept in the file and not shown yet, so credit the authors in `NOTICE.md` too |
| `values` | yes | the values by field path, written as in `create` of [plugin.json](./04-plugin-json.md#create) |
| `boxes` | no | the plugin's other boxes, see [Presets with boxes](#presets-with-boxes) |
| `pointers` | no | the device's own pointers to those boxes |

## Values

1. A value is what the field holds, not a position of a knob from 0 to 1: `820.5` for a cutoff in Hz, `true` for a switch,
   `2` for the third entry of a menu.
2. A path joins the names of schema.json with `.`, the elements of a list by their index: `steps.3.velocity`.
3. A decibel field that is silent holds `"-Infinity"`, a string, because JSON has no infinity.
4. **A field a preset leaves out goes to its default in schema.json.** So a preset sounds the same whatever was set before, and
   the file stays small. It also means that a new field needs a default that leaves the old presets as they were.
5. `keep` names what belongs to the performance and not to the sound: the position of a wheel, a bend, a tempo, an output level
   the user has set in the mix. A path also covers everything below it. A preset cannot set what `keep` names.

## What a preset changes

It sets the device's own fields (keys from 10) that hold a number, a switch or a text, all in one undo step. These stay:

- the device's name, whether it is on, and its place in the project,
- automation, modulation and MIDI control. An automated field follows its automation again as soon as the song plays,
- pointers: a chosen sample, a sidechain, the groove,
- the plugin's own other boxes (a list of lanes, the modules of a synth), unless the preset has `boxes`.

So the presets of a plugin whose sound lies in samples cannot be shipped this way yet.

## Presets with boxes

A sound that is built of boxes, the modules and cables of a modular synth, brings them in `boxes`: by their uuid, each with
its name and its fields by key, the way `BoxGraph.toJSON` writes them. A pointer is an address, the uuid and the keys of the
field joined with `/`. A uuid that is not in the list means the device:

```json
{"name": "One Tone", "group": "Lessons", "values": {}, "boxes": {
    "0b0e5c3a-5a52-4d6e-8f0a-000000000001": {"name": "com.example.patch:OscillatorBox",
        "fields": {"1": "0b0e5c3a-5a52-4d6e-8f0a-000000000000/10", "2": 0, "30": 440}}
}}
```

1. They take the place of all other boxes of the plugin, in one undo step. The device stays, with its window and its automation.
2. Every box gets a new uuid when the preset is chosen. Pointers to boxes of the preset follow.
3. A field that is left out takes its default. A mandatory pointer has to be there, the kit checks it.
4. Presets the user saves hold the boxes by themselves.

Nobody writes this by hand, a script does. `presets.mjs` of
[Synthkit](https://github.com/andremichelle/open-odplugs/tree/main/plugins/synthkit) turns a short list of modules and cables into it.

**Live rooms.** When two people choose a preset at the same moment, the boxes of both arrive. So that one whole preset stays
and not a mixture or nothing, give the plugin one box for the patch and let the device point at it:

- the device has a pointer, `patch`, that is not mandatory,
- the patch box has a field that must be pointed at, `owner` with `"mandatory": true` in its `pointerRules`,
- every other box has a mandatory pointer to the patch box.

A live room keeps the same one of two pointers for everybody. The patch box nothing points at any more is deleted, and with it
everything that belongs to it. An `exclusive` field instead is not enough: with several presets in a row, each side can delete
the last one of the other. The preset names the target in `pointers`, by the path of the device's field:

```json
{"name": "One Tone", "group": "Lessons", "values": {}, "boxes": {...}, "pointers": {"patch": "0b0e5c3a-5a52-4d6e-8f0a-000000000002/6"}}
```

A new device gets it by `create` in [plugin.json](./04-plugin-json.md#createboxes).

`boxes` and `pointers` need a `@opendaw/plugin-kit` newer than 0.0.13.

## Many presets

openDAW reads the file once, when the plugin loads: with its first device, or with a project that uses it. So the menu shows
all presets at once. They do not show in the device browser or in the search.

The file is compressed inside the `.odplug`. The 492 presets of OB-Xf, 108 fields each, add 62 KB to it. Two things keep it
small: leave out values that are the default, and round numbers to six digits, which nobody hears.

A submenu with more than about 30 entries has to be scrolled on a small screen. Sort presets into groups by what they are for
(Basses, Pads, Drums), and sort the names in a group the way they are to be read: the menu does not sort.

## Buttons for the previous and the next preset

One call in the editor shows two arrows in the device's header, beside the preset menu:

```tsx
context.ui.presetSteps()
```

1. The studio draws them. Their tooltip names the current preset, with a star once a value was changed.
2. The order is that of the menu: the user's presets, group after group, then the presets without one. At an end of the list the
   arrow that leads nowhere is disabled. A device without a current preset starts with the first. Each step is one undo step.
3. The presets the user saved for the device come first, as in the menu, then the plugin's own. openDAW up to December 2026
   steps through the plugin's own only.
   Users share theirs on the openDAW Community once the plugin is published there. Those of others come with the user's.
4. Without any preset they are not shown. A window needs no call: openDAW puts the name of the current preset, the arrows and
   the preset menu into the middle of its title bar. A call in a window or a dialog does nothing.
5. Presets have their place in the header. Leave the preset or patch bar of an original out, in the panel and in the window.
6. It needs `@opendaw/studio-adapters` 0.7.9 or newer, and a studio that knows it.

The testing site (`npm run site`) shows the preset menu, the name of the current preset and these arrows above the device panel, so
the presets inside an `.odplug` can be heard there before it is published.

## Taking over the presets of an original

1. **The license.** Presets are works of their own. Look for a license in each one, it can differ from that of the plugin, and leave
   out what has none. Name the authors with the license in `NOTICE.md`.
2. **A script** converts them, and is kept next to the file so it can run again
   ([presets.mjs](https://github.com/andremichelle/open-odplugs/blob/main/plugins/obxf/presets.mjs) of OB-Xf). Most originals store a
   parameter as 0 to 1: put it through the curve the original uses, to the unit of the field.
3. **Read how the original loads a preset**, not only how it saves one. It often corrects those of older versions there. What a
   preset leaves out takes the original's default, so compare it with that of your field.
4. **Names.** The name inside a file is not always the one the original lists, and can be there twice.
5. **Listen with numbers.** Render the same notes with the original and its preset, and with the port and yours. Compare level and
   spectrum for all of them, not for a few: presets reach settings no test of single parameters does. In OB-Xf they showed an
   LFO at rate 0, which stands still in the original and did not in the port. An original with random voices does not sound the
   same twice either, so measure how far it is from itself first.
6. Say in `NOTICE.md` which presets rely on something the port leaves out.
