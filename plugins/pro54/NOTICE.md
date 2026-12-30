# Pro54 for openDAW

Pro54 by Cmajor Software, a port of the Pro-53 by Native Instruments, rewritten in Rust as an odPlug. This is not an official
release of Cmajor Software or of Native Instruments.

- Pro54: https://github.com/cmajor-lang/cmajor/tree/main/examples/patches/Pro54 (commit 9cac3f4), GPL-3.0
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/pro54, GPL-3.0, changed in December 2026

Copyright 2024 Cmajor Software Ltd, under the GNU General Public License, version 3 ([LICENSE](LICENSE)). Pro-53 is a product
name of Native Instruments.

## What is taken over

- The sound: both oscillators with sync, noise, the filter in its three versions, both envelopes, the LFO, poly mod and wheel
  mod, glide, unison, repeat, hold, the small differences between the voices, how voices are chosen, and the delay.
- The panel as the window, with the graphics of the original. Its readme calls them "mostly salvaged low-res bitmaps".
  `assets.py` makes `editor/assets.ts` from them.
- Its 512 programs as the presets of the device, in 8 folders of 64. The original does not name their authors. `presets.mjs` makes
  `presets.json` from them. A name that comes twice in a folder has a 2 behind it.

## What is different

- Four voices are computed at once.
- The Programmer is left out, the programs are in the preset menu of the device. The about box is left out.
- The knobs show Hz, milliseconds, semitones and cents.
- The cutoff moves without steps. The original goes in semitones, and so do the values of its programs.
- The three shapes of the LFO together are sample and hold and nothing else. The original adds the pulse to it, depending on
  which button was pressed last. Four programs use it: Space FX1, Space FX2, Dog and N.Y.C.
- LFO and delay follow the tempo of the song, the LFO its position too.
- Ext In listens to an output of the project. A click on the words below its knob chooses it.
- A click on a line of the filter takes that filter. In the original each click takes the next.
- An odPlug gets no MIDI controllers. The wheels are parameters, they can be automated. The sustain pedal and MPE are left out.
- A note ends by itself when the same key is held twice.
