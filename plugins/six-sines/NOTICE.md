# Six Sines for openDAW

Six Sines by Paul Walker (baconpaul), a synthesizer with audio rate modulation, rewritten in Rust as an odPlug. This is not an
official release of Six Sines.

- Six Sines: https://github.com/baconpaul/six-sines (commit 03f3b9a), MIT, Copyright 2024-2025, Paul Walker and Various authors
- sst-jucegui: https://github.com/surge-synthesizer/sst-jucegui, MIT, Copyright the Surge Synth Team
- sst-basic-blocks and sst-filters: https://github.com/surge-synthesizer, GPL-3.0-or-later, Copyright the Surge Synth Team
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/six-sines, GPL-3.0-or-later, changed in December 2026

Envelopes, LFOs, noises, saturation and filters follow the two libraries, so the port as a whole is under the GNU General Public
License, version 3 or later ([LICENSE](LICENSE)), as its original is.

## What is taken over

- Six operators with 21 waveforms, the matrix with phase, ring, linear and exponential modulation, feedback, phase maps, resonant
  sweeps and noises, the mixer, the macros, an envelope, an LFO and three routes for each of the 42 nodes, unison, portamento, piano
  mode, the switch for the sound of version 1.2, and the output stage with its rates, saturation, filters and reductions.
- The window, drawn anew after the source of Six Sines and sst-jucegui: every part at its place, with its menus, texts, colours and
  ways of dragging, the analyzer and the page about it.
- The 216 factory patches in `presets.json`, converted by `presets.mjs`, the author of each stands with it in the file: Jacky Ligon (74),
  Kinsey Dulcet (51), ZULU MATRIX - Tommy Gerencser (24), SiL3NC3 (15), James Alan Nguyen (14), Metamyther (14), baconpaul (9),
  Videco (5), A.Liv (3), 0.5° (3), Trinitou (3). One names nobody. They are under the MIT license as Six Sines is.
- Files of the original (.sxsnp) are read and written.

## What is different

- The bar for patches is left out: the factory patches are in the preset menu of the device's header. What else its menu held (files,
  the author, a reset) is in the menu a right-click opens.
- Four voices are computed at once.
- User wavetables, the audio input, MPE, MTS-ESP, the other outputs, themes, the zoom, the order of the panels, the design mode, the
  folder of user patches and the display of the load are left out. MPE and the two smoothing times are shown dimmed under Settings.
- An odPlug gets no pitch bend, modulation wheel, pressure or controllers. They can be chosen as sources, as patches name them, and stay silent.
- MIDI controllers are assigned at the knobs of the device panel, the menus of the window have the automation.
- A choice that changes how a note sounds acts at once, in the original at the next note.
- The panel of the device is new, the original has none. The studio shows ratios as a factor, times in ms, rates in Hz and levels in dB.
- The noises and random phases are others than in the original, they are the same in each instance. The picture of a noise only looks alike.
- A second press on the gear closes the settings, in the original they stay until a node is chosen.
- The meters of the mixer show one level for both sides. The unison menu has no entries for the outputs of single operators, "Sound Off" is dimmed.

## Fonts

The window holds the characters it shows of two fonts under the SIL Open Font License 1.1 ([LICENSE-FONTS.txt](LICENSE-FONTS.txt)):

- Manrope: https://github.com/sharanda/manrope, Copyright 2018 The Manrope Project Authors
- Anonymous Pro: https://www.marksimonson.com/fonts/view/anonymous-pro, Copyright 2009, Mark Simonson

## The license of Six Sines

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
