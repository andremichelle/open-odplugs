# Helm

Helm by Matt Tytel, rewritten in Rust as an odPlug.

- Helm 0.9.0: https://github.com/mtytel/helm (commit abdedd5), Copyright 2013-2017 Matt Tytel, GPL-3.0-or-later
- The WebCLAP it was compared with: https://github.com/andremichelle/open-webclap/tree/main/ports/helm, GPL-3.0-or-later
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/helm, GPL-3.0-or-later ([LICENSE](LICENSE))

## What is taken over

- The oscillators with unison and cross modulation, the sub oscillator, noise, feedback, filter, stutter, formant filter, envelopes,
  LFOs, step sequencer, arpeggiator, distortion, delay and reverb, the routing of 13 sources, all controls with their ranges, and the
  order in which voices are stolen. Notes that depend on no random number sound alike.
- The page of the WebCLAP: its sections, knobs, drawings, and texts.
- The 274 factory patches of Helm in `presets.json`, converted by `presets.mjs`: Cris Owl Alvarez (130), SF (57), Matt Tytel (39),
  Mikolis (24), Ones & Zeros (24), the author of each stands with it in the file. They are licensed under CC BY 4.0
  (https://creativecommons.org/licenses/by/4.0/), five of Cris Owl Alvarez under GPL-3.0-or-later: COA Hard Bass 10, COA Sub-Layer for Trap
  Kick 5, COA Trap Bass 7, 8 and 9. One of SF has no author in the original, its name begins with theirs.

## What is different

- Four samples or four voices are computed at a time, in single precision.
- An odPlug gets no modulation wheel, no pitch bend and no pressure: the sources Aftertouch, Mod Wheel and Pitch Wheel cannot be picked
  and stay at zero, as in the WebCLAP while the host sends none.
- The tempo is the one of the project, there is no parameter for it.
- The LFOs and the steps that follow the playhead are right after a pause too, and a restart comes with the note.
- The stutter repeats two seconds at most, at 48 kHz.
- The window is the page of the WebCLAP without its patch menu: the patches are in the preset menu of the device's header. The device panel shows the sections that are played with most.
