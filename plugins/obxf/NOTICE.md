# OB-Xf for openDAW

OB-Xf by the Surge Synth Team, a virtual analog synthesizer after the big polyphonic ones of the early eighties, rewritten in
Rust as an odPlug. This is not an official release of OB-Xf.

- OB-Xf: https://github.com/surge-synthesizer/OB-Xf (commit b08ffb6), GPL-3.0-or-later
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/obxf, GPL-3.0-or-later, changed in December 2026

Copyright 2013-2025 the authors of OB-Xd (Vadim Filatov, 2DaT, discoDSP) and of OB-Xf (Surge Synth Team), as its git log names
them. Both are under the GNU General Public License, version 3 or later ([LICENSE](LICENSE)).

## What is taken over

- The oscillators with sync, crossmod and brightness, ring modulation, noise, the filter with two and four poles, push and the
  modes of the Xpander, both LFOs, vibrato, both envelopes, glide, unison, legato, note priority, how voices are chosen, and the
  small differences between the voices.
- The panel of the synthesizer as the window, with the graphics of its default theme, Copyright the Surge Synth Team,
  GPL-3.0-or-later. `assets.py` makes `editor/assets.ts` from them.

## What is different

- Four voices are computed at once.
- An odPlug gets no pitch bend and no modulation wheel. Bend and Wheel are knobs, they can be automated, and stand where Menu
  and Learn were. Their names are set from the letters of the panel. MPE, its modulation matrix, the sustain pedal, MIDI learn
  and MTS-ESP tunings are left out.
- The patch bar and the factory patches are left out, openDAW has presets of its own.
- An LFO has one rate in Hz and one in note lengths, Sync switches between them. The note lengths tell what is heard: the original
  calls 3/1 4/1, for example. LFOs that are in sync start where the song is. The lowest rate is 0.01 Hz.
- Volumes are shown in dB. 0 dB of the master volume is the middle of the original's knob.
- The random differences between the voices are the same in each instance, so an export sounds the same each time.
- When a key is held twice, its note ends with the last of them.
