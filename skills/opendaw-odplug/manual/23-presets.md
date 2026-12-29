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
- the plugin's own other boxes (a list of lanes, the slots of a sampler).

So the presets of a plugin whose sound lies in samples or in other boxes cannot be shipped this way yet.

## Many presets

openDAW reads the file once, when the plugin loads: with its first device, or with a project that uses it. So the menu shows
all presets at once. They do not show in the device browser or in the search.

The file is compressed inside the `.odplug`. The 492 presets of OB-Xf, 108 fields each, add 62 KB to it. Two things keep it
small: leave out values that are the default, and round numbers to six digits, which nobody hears.

A submenu with more than about 30 entries has to be scrolled on a small screen. Sort presets into groups by what they are for
(Basses, Pads, Drums), and sort the names in a group the way they are to be read: the menu does not sort.

## Buttons for the previous and the next preset

An editor or a window can show buttons that walk through the plugin's presets. `ui.presetSteps()` returns the finished control:
an arrow to each side and the name of the current preset between them. It is hidden when the plugin has no presets.

```tsx
<header>{context.ui.presetSteps()}</header>
```

For buttons in the plugin's own look, `context.presets` has the same as functions:

```tsx
const {lifecycle, presets} = context
const name: HTMLElement = <span/>
lifecycle.own(presets.catchupAndSubscribe(current =>
    name.textContent = current.mapOr(preset => preset.changed ? `${preset.name} *` : preset.name, "Init")))
return <div><button onclick={() => presets.step(-1)}>PREV</button>{name}<button onclick={() => presets.step(1)}>NEXT</button></div>
```

| Member | Meaning |
|---|---|
| `count()` | how many presets there are, 0 without a file |
| `current()` | the preset the device has: `name`, `group`, `author`, and `changed` once a value differs from it. None before one is chosen |
| `step(1)`, `step(-1)` | takes the next or the previous one as one undo step |
| `catchupAndSubscribe(observer)` | tells the current preset now and whenever it changes, also when it was chosen in the header's menu |

1. The order is that of the menu: group after group, then the presets without one. After the last comes the first. A device
   without a current preset starts with the first, or with the last when it steps back.
2. Only the plugin's own presets take part, not those the user saved.
3. The current preset is found by its values, so it is known again after a project was opened. A changed one is only known until
   the studio closes.
4. It needs `@opendaw/studio-adapters` newer than 0.7.7, and a studio and a testing site that know it. In older ones `context.presets`
   is missing and the editor fails, so do not use it before the packages are updated.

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
