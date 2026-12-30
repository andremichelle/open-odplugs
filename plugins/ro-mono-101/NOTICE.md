# Ro Mono 101 for openDAW

ro-mono-101 of Lemus by lemus-dev, a model of the Roland SH-101's circuit, rewritten in Rust as an odPlug. This is not an
official Lemus release.

- ro-mono-101 0.1.11: https://github.com/lemus-dev/lemus/tree/ro-mono-101-v0.1.11, AGPL-3.0
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/ro-mono-101, AGPL-3.0, changed in December 2026

Both are under the GNU Affero General Public License, version 3 ([LICENSE](LICENSE)).

## What is taken over

- The synth board (`core/voice.cpp`): portamento, bender, oscillator, sub-oscillator, noise, mixer, modulator, filter,
  envelope, VCA and output, in `f64` and at the original's internal rates, with the parts and trims of its "real unit".
- How notes become pitch and gate without the ROM (`core/voice_keys.h`).
- The measures of the panel (`docs/panel.json`, `plugin/HardwareView.cpp`), drawn anew and closer together.

## Presets

The 13 presets in `presets.json` are patches by Walter Cruz for D16's LuSH-101, converted by `presets.mjs`:
https://github.com/waltercruz/lush-sh101-presets. That repository states no license, and says its patches are conversions of
patches from the demo of Roland's SH-101 plugin. They are not covered by the license of this port.

They are not the same sounds as in LuSH-101: its second envelope, high-pass, EQ and effects are left out, and the curves of its
knobs are assumed, because D16 does not document them.

## What is different

- There is no arpeggio, no sequencer, no keyboard, no HOLD pedal and no POWER switch. The original runs the first two with
  the ROM of the SH-101's CPU, which is Roland's and cannot be shipped.
- RANDOM steps to a new value with every cycle of the modulator. In the original it stands still without the ROM. The
  values are not the ROM's.
- Notes below and above the hardware's keys play at their own pitch. The original folds them into its range by octaves.
- Notes may lie between the keys: a note's cents and openDAW's tuning reach the oscillator.
- After a start the first note begins at its own pitch. The original glides there from its lowest one.
- The coupling capacitor in front of the filter starts charged. The original takes 0.2 seconds to get there.
- A moved slider takes some milliseconds to arrive, and the voice sleeps once it falls below -100 dBFS.
- The mute that opens the output after the power goes on is left out, what its transistor does to loud peaks is not.

SH-101 and Roland are names of their owner and tell which instrument is modelled. Neither Lemus nor this port is affiliated
with or endorsed by Roland.
