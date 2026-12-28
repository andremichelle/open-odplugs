# Ro Mono 303 for openDAW

ro-mono-303 of Lemus by lemus-dev, a model of the Roland TB-303's circuit, rewritten in Rust as an odPlug. This is not an
official Lemus release.

- ro-mono-303 0.5.1: https://github.com/lemus-dev/lemus/tree/ro-mono-303-v0.5.1 (commit cbbfb92), AGPL-3.0
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/ro-mono-303, AGPL-3.0, changed in December 2026

Both are under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)).

## What is taken over

- The voice board (`core/voice.cpp`): oscillator, square shaper, filter, envelopes, accent, VCA and its output, in `f64` and
  at the original's internal rates.
- The five units with their measured parts and trims.
- How notes become gate, accent and slide without the sequencer (`core/midi.h`).
- The drawing of the panel (`plugin/HardwareView.cpp`) and its measures (`plugin/PanelData.h`, `editor/print.ts` is made from it).

## What is different

- The sequencer is a new one (`src/sequencer.rs`) with eight patterns of its own. The original runs its sequencer with the
  ROM of the TB-303's CPU, which is Roland's and cannot be shipped. A step plays for half its length, not with the timing of
  the hardware.
- The keys write the patterns much like the hardware's, but not the same way in everything. In place of TEMPO, PATT. GROUP
  and MODE the panel has LENGTH, PATTERN and STEP. There are no tracks, the tempo and RUN are openDAW's.
- The circuit starts from a stored settled state (`src/settled.rs`). The original computes 0.6 seconds to get there.
- The square shaper pauses while the saw is chosen.
- The device panel shows the upper part of the machine with PATTERN, WAVEFORM and three lamps for gate, accent and slide.
  The whole machine is in the plugin's window, with a view of all steps below it. UNIT is a menu.
- TUNING is shown in semitones. There is no SERVICE view.

TB-303 and Roland are names of their owner and tell which instrument is modelled. Neither Lemus nor this port is affiliated
with or endorsed by Roland.
