# Odin2 for openDAW

Odin 2 by TheWaveWarden, a semi-modular synthesizer, rewritten in Rust as an odPlug. This is not an official release of Odin 2.

- Odin 2: https://github.com/TheWaveWarden/odin2 (version 2.4.1, commit 265e9e2), GPL-3.0-or-later, Copyright TheWaveWarden
- The reverb follows zita-rev1 by Fons Adriaensen, GPL-2.0-or-later, as Odin 2's does
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/odin2, GPL-3.0-or-later, changed in December 2026

The port as a whole is under the GNU General Public License, version 3 or later ([LICENSE](LICENSE)), as its original is.

The graphics in `editor/assets.ts` are those of Odin 2, Copyright TheWaveWarden, GPL-3.0-or-later. `assets.py` makes that file from the
original's repository. It holds the unchanged font Aldrich too, Copyright 2011 Matthew Desmond, under the SIL Open Font License 1.1
([OFL.txt](OFL.txt)).

## What is taken over

- The eleven oscillators with their waves and the three drawn ones, the filters, the amplifier with the distortion, four envelopes,
  four LFOs, the five effects in any order, the arpeggiator with its two modulation lanes, the matrix of nine rows, unison, legato,
  retrigger and glide.
- The window with its graphics, everything where the original has it, and its knobs in the device panel.
- The 260 factory patches in `presets.json`, converted by `presets.mjs`. They come with Odin 2 under its license. Who made one wrote so
  at the end of its name, and so it stands in the file: Photonic (36), RS (30), psylion (20), RM (10), XR (9), tx (6), Projektor (4),
  yellowmix (4), 4T (3), 4T-RS (2). 136 name nobody.

## What is different

- Four voices are computed at once.
- The two knobs of the vector oscillator have their titles the right way round.
- Tuning files, the patch browser, MIDI learn and the zoom are left out. The factory patches are in the preset menu of the device's header.
- An odPlug gets no pitch bend, modulation wheel, breath, pressure or pedals. Pitch Bend and Modwheel are parameters and can be
  automated, the others are no sources. Eleven factory patches lose the part that pressure or a pedal moves: Sound of Paradise and
  Sound of Paradise2 [psylion], Hi-Hat [RS], Suitcase n Amp [yellowmix], and by Photonic Chello, DistGuit, Flute, PhasClavi, LeadPuls,
  Strings and VangBrass.
- Which kind an oscillator or a filter is, a wave and what a row of the matrix leads to can be set but not automated.
- Random phases and noises are others than in the original.
- A comb filter at exactly full resonance rings by up to about 1 dB louder or quieter, as rounding decides there.
