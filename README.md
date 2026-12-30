# open-odplugs

Make plugins for [openDAW](https://opendaw.studio) and test them on your computer.

An odPlug is an instrument, audio effect or MIDI effect in one `.odplug` file: the sound is written in Rust and runs
inside openDAW's audio engine, the panel is written in TypeScript. This repository holds

1. a testing site, which runs a plugin in openDAW's engine without the studio around it,
2. the scripts to start and build a plugin,
3. the [manual](skills/opendaw-odplug/manual/README.md) and a skill for AI agents,
4. openDAW's own ports, in [`plugins/`](plugins).

**This repository takes no pull requests for plugins.** Fork it, build your plugin in your fork and share the finished
file on the [openDAW Community](https://opendaw.community). The site lists every odPlug shared there and is online at
[odplugs.opendaw.studio](https://odplugs.opendaw.studio). Your own builds show up only in the site on your computer.

## Requirements

1. Node 22 or newer.
2. Rust nightly: `rustup toolchain install nightly --component rust-src`. A plugin with workers also needs
   `rustup target add wasm32-unknown-unknown`.
3. Optional: `wasm-opt` (`brew install binaryen`), it makes the plugin smaller and faster.

## Make a plugin

Fork this repository, clone your fork, then:

```sh
npm --prefix site install                          # once
npm run new -- my-gain com.example.gain "My Gain"  # folder, id, name
npm run build -- my-gain                           # writes plugins/my-gain/dist/com.example.gain-1.0.0.odplug
npm run site                                       # http://localhost:8140
npm run look -- my-gain                            # measures the panel on the running site: labels cut or off-centre
```

`npm run new` starts with an audio effect that has one parameter. The id never changes once you have shared the plugin,
so choose one that is yours. `npm run build` without a name builds every plugin.

The [manual](skills/opendaw-odplug/manual/README.md) explains every file of a plugin, testing, porting and the problems
others ran into.

## Let an AI agent make it

An agent that works in this folder finds [AGENTS.md](AGENTS.md) and the manual by itself. Describe the plugin you want.
To teach an agent for every folder, install the skill once:

```sh
npx skills add andremichelle/open-odplugs -g
```

## Test it

The site lists the plugins of your checkout above the ones from the Community. A plugin's page shows

- its panel, in the same sandboxed frame openDAW uses, with its window. A right-click on
  the title above it opens the plugin's entries of the device menu,
- a keyboard for instruments and MIDI effects (mouse, computer keys, MIDI keyboard),
- the input of an audio effect: microphone, audio file, test tone or noise,
- a test kick, which you do not hear, as the source of a sidechain,
- every parameter as openDAW sees it, and the messages and errors of the panel.

The page reloads after every build. **Open…** in the header shows any `.odplug` file from your disk.

Some things exist only in openDAW: the sample and soundfont browsers, presets, file pickers, dialogs,
modulation and automation. A panel that asks for one of the first gets a refusal, and the page's
messages name it. Before you share a plugin, install it in openDAW as well (dashboard, **odPlug**, **Install openDAW
Plugin...**), save a project with it and open it again.

## Share it

1. Sign in to the [openDAW Community](https://opendaw.community) and choose **New plugin**.
2. Pick the `.odplug` file from your plugin's `dist` folder.
3. Its description and license come from `plugin.json`, the form asks only for what is missing there. Add the address
   of its source code: for a port the original's repository, for a plugin of your own your fork.
4. Confirm that you built it, or ported it as its license allows, and publish.

For a new version, raise `version` in `plugin.json`, build, and choose **Upload new version** on your plugin's page.

Or let your agent upload it: make an agent key on the Community (Settings → Publishing), run `npm run share -- key` in your
own terminal and paste it there. Then `npm run share -- <folder>` uploads the build. You publish a new plugin yourself in the
browser, new versions go up with `--publish`. Any other program can use the same agent API over HTTPS.
More in [Sharing](skills/opendaw-odplug/manual/22-sharing.md).

## Plugins in this repository

| Plugin | Description | License |
|---|---|---|
| [Tremolo](plugins/tremolo) | The example: two parameters, a panel with a display, a migration from an older version | MIT |
| [Coopiano](plugins/coopiano) | A modelled piano, ported from Peter Cooper's C++ original. A worker computes the strings and the soundboard | MIT |
| [Ro Mono 303](plugins/ro-mono-303) | The voice of a TB-303, computed from its circuit, ported from ro-mono-303 of Lemus. With a pattern sequencer, a window with the whole machine, grooves, a clipboard, shortcuts and a script module | AGPL-3.0 |
| [Ro Mono 101](plugins/ro-mono-101) | The synth board of an SH-101, computed from its circuit, ported from ro-mono-101 of Lemus. The whole synth is in the device panel, with a bender and 13 presets | AGPL-3.0 |
| [ProTracker](plugins/protracker) | Plays Amiga modules as ProTracker 2.3A does, ported from the WebCLAP. With a window for the positions, steps and samples | MIT |
| [Xenon](plugins/xenon) | A granular synthesizer, ported from the WebCLAP. Grains around the head, ten sources of modulation, the sample shown with its grains | MIT |
| [Helm](plugins/helm) | The polyphonic synthesizer of Matt Tytel, ported from Helm 0.9. Two oscillators with unison, a sub oscillator, filters, stutter, formant filter and effects, thirteen sources that move nearly every value | GPL-3.0-or-later |
| [Radar](plugins/radar) | A loop sampler, ported from the WebCLAP. A ray reflects off segments drawn into a circle and picks the place in the sample | MIT |
| [OB-Xf](plugins/obxf) | A virtual analog synthesizer with up to 32 voices that are all a little different, ported from OB-Xf of the Surge Synth Team, with 492 of its factory presets. Two- and four-pole filters, the modes of the Xpander, two LFOs, and the original's front as its window | GPL-3.0-or-later |
| [Six Sines](plugins/six-sines) | A synthesizer with audio rate modulation, ported from Six Sines of Paul Walker. Six operators in a matrix, an envelope, an LFO and routes for each of its nodes, up to 64 voices, the 216 factory patches and the original's window | GPL-3.0-or-later |
| [Odin 2](plugins/odin2) | A hybrid synthesizer with 24 voices, ported from Odin 2 of TheWaveWarden. Three oscillators of eleven kinds, three filters, a modulation matrix, an arpeggiator with a step sequencer, five effects in any order, and the original's front as its window | GPL-3.0-or-later |
| [Oxo Synth2](plugins/oxo-synth2) | A recreation of Synth1, ported from Oxo Synth2 of Francois Chabloz. Two oscillators with FM, sync and ring modulation, five filters, two LFOs, unison, an arpeggiator, ten effects, an equalizer, a delay and a chorus, with 186 presets | MIT |
| [Pro54](plugins/pro54) | The Pro-53 of Native Instruments, ported from Pro54 of Cmajor Software. Two oscillators with sync, poly and wheel modulation, a filter in three versions, unison, up to 32 voices, a delay with four moving taps, the 512 programs and the original's front as its window | GPL-3.0 |
| [Surge XT](plugins/surge-xt) | The hybrid synthesizer of the Surge Synth Team with its own engine and dark skin. Two scenes, twelve oscillator types, MSEG and formula modulators, sixteen effects, with 611 presets | GPL-3.0-or-later |

## License

The site, the scripts, Tremolo, Coopiano, ProTracker, Xenon, Radar and Oxo Synth2 are MIT ([LICENSE](LICENSE)). Ro Mono 303 and Ro Mono 101
are AGPL-3.0 ([LICENSE](plugins/ro-mono-303/LICENSE)), Helm, OB-Xf, Six Sines, Odin 2 and Surge XT are GPL-3.0-or-later
([LICENSE](plugins/helm/LICENSE)). The files in [`site/vendor`](site/vendor) and the
manual with its skill in [`skills`](skills) come from openDAW and are LGPL-3.0-or-later. The site runs on the [openDAW SDK](https://www.npmjs.com/package/@opendaw/studio-sdk), whose
studio packages are AGPL-3.0-or-later, so a hosted copy of the site falls under it too. The Rubik font is OFL-1.1. A port keeps the license of its original, named in its folder.
