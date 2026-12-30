# Oxo Synth2

Oxo Synth2 by Francois Chabloz, rewritten in Rust as an odPlug. It is a recreation of Synth1 by Daichi Laboratory and
not affiliated with it.

- Oxo Synth2 1.1.13: https://github.com/chab/oxo_synth2 (commit 8e7fa0c9), Copyright 2026 Francois Chabloz, sl23 (Windows version),
  Eufex (Linux version), MIT ([LICENSE](LICENSE))
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/oxo-synth2, MIT

The license covers the code. The names "Oxo", "Oxo Music" and "Oxo Synth2" and the icons of the original are not part of it.
No icon or picture of the original is used here.

## What is taken over

- The whole sound: oscillators, sub oscillator, unison, filters, envelopes, LFOs, arpeggiator, effects, equalizer, delay and chorus, with
  the tables measured from Synth1.
- The 99 parameters with their ranges.
- The panel: its colours, sections and their places, knobs, buttons, displays, lights and wave icons, redrawn after the page of the WebCLAP
  (https://github.com/andremichelle/open-webclap/tree/main/ports/oxo-synth2).
- 186 patches in `presets.json`, converted by `presets.mjs`: the 58 factory patches of Francois Chabloz and the 128 of the starter bank
  of Madame Eljay, as the repository of the original ships them. The groups of the starter bank are made for this port.

## What is different

- Notes start and end at their exact sample, the original moves them to a grid of 16 samples.
- The pitch wheel and the modulation wheel are parameters, no other controller, pressure or sustain pedal reaches the plugin. The
  two controllers of the original with their destinations became one wheel with two destinations.
- No MTS-ESP. The tuning is that of the project.
- The chorus types x1, x2 and x4 count from 0, Synth1 has a fourth that sounds as x2.
- Each choice is in the window once, not as a button and as a list of lights. Its title, display, level meter and menu are gone, the
  value of a knob shows below it. The patches are in the preset menu of the device's header. The device panel shows a part of it.
