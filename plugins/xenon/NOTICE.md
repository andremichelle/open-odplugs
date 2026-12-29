# Xenon

The WebCLAP Xenon by André Michelle, rewritten in Rust as an odPlug.

- Xenon, the WebCLAP: https://github.com/andremichelle/opendaw-commons/tree/main/wclaps/xenon, MIT
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/xenon, MIT ([LICENSE](LICENSE))

## What is taken over

- The grains, their windows, filters and places around the head, the room, the envelopes and LFOs, all parameters with
  their ranges, and the order of the random numbers. With the same sample and notes both sound alike.

## What is different

- Four grains are computed at a time, and the windows are read from a table.
- The filter of the head's shadow comes before the delay between the ears, not after it. That differs only while a grain moves.
- An odPlug gets no modulation wheel and no pressure. Both are parameters: a right click on MW or AT automates them.
- The sample is a file of the project, of any length. The original kept up to 60 seconds in its own state.
- A choked voice fades within 5 ms.
- The panel is the original page, with its look and its gestures. LOAD opens the studio's sample browser instead of a file
  dialog, and a right click opens the studio's menus.
