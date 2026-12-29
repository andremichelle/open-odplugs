# Radar

Radar by André Michelle, first shown at Flash on the Beach in 2009, rewritten in Rust as an odPlug.

- radar, the original in TypeScript: https://github.com/andremichelle/radar, MIT
- Radar, the WebCLAP: https://github.com/andremichelle/open-webclap/tree/main/ports/radar. This port contains nothing of the
  framework the WebCLAP was built with
- Inter, the font of the window, in `editor/fonts.ts`: https://github.com/rsms/inter, SIL Open Font License 1.1
  ([LICENSE-FONTS.txt](LICENSE-FONTS.txt))
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/radar, MIT ([LICENSE](LICENSE))

## What is taken over

- The ray and its segments, the two read heads that take turns, the search for the place where both fit best, the twelve
  patterns, the notes that pick a pattern or a pitch.
- The window and the panel: their layout, colours, icons, knobs, texts, gestures and keys, drawn anew after the WebCLAP.

## What is different

- The search for the best place compares four places at a time, all of them in the same time. The ray is computed in 64
  bits throughout. Where two places fit equally well this port may pick the other one.
- A change of Grain keeps the fade between the heads where it is. In the WebCLAP it could jump.
- Attack starts at 0.1 ms. Velocity is not rounded to 127 steps.
- The sample is a file of the project. Each pattern is a text field of the project, an edit is one undo step
  of openDAW too, beside the Undo of the window.
- A right click on a control opens the menu of openDAW. "Load…" opens the sample browser of openDAW.
- A ray that hits exactly the end of a segment may pass it in one of the two and be reflected in the other.
