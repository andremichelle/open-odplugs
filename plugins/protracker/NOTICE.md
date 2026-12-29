# ProTracker

The WebCLAP ProTracker by André Michelle, rewritten in Rust as an odPlug.

- ProTracker, the WebCLAP: https://github.com/andremichelle/ProTracker, MIT
- This port: https://github.com/andremichelle/open-odplugs/tree/main/plugins/protracker, MIT ([LICENSE](LICENSE))

## What is taken over

- The replay routine is a translation of ProTracker 2.3A's playroutine, by Peter "Crayon" Hanning / Mushroom
  Studios, 1992, public domain. `src/routine.rs` keeps its quirks. After every tick the registers of the sound chip
  equal those of the original 68000 code, checked with 24 generated modules and the four examples (`tests/reference.rs`).
- The model of the Paula chip, of the A500's filters and of the mixer, and the rules of the editors come from the WebCLAP.
- The example modules in `assets` come with the WebCLAP and are CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/,
  as its README says. Their authors, as the modules name them: 8-bit Castle (2022), Heatwave Cruise (2024) and Highway Encounter
  (2025, "aka h3xafli3ht") by Jam, DancinOnAmiga by KC.

## What is different

- The WebCLAP runs the original program on an emulated 68000 (Musashi). This port has the routine in Rust and no emulator.
- A jump of the transport starts from machine states kept while a scan runs ahead, instead of from a replay within one block.
- A note that plays a sample without data is silent. The original plays what lies at the start of the Amiga's memory.
- Loading, saving and the editors are written anew, a device panel is added.
- The project holds the header, each pattern and each sample in a field of its own. An edit is one undo step.
