# Porting a Plugin

How to turn an existing plugin (VST, CLAP, WebCLAP, or a DSP library in C or C++) into an odPlug. The concepts are mapped
in [For VST and CLAP Developers](./02-for-vst-and-clap-developers.md). This page is the order of work, taken from the
port of [Coopiano](https://github.com/andremichelle/open-odplugs/tree/main/plugins/coopiano), a modelled piano in C++.

## Before you start

1. **The license.** A port is a derived work. Read the original's license, keep it, and name the author in a
   `NOTICE.md` in the folder. Without a license there is no permission to port.
2. **What allocates, what blocks.** List everything the original does in its constructor, in `activate` and on a
   note-on. Tables, impulse responses and simulations that take longer than a fraction of a block go into a
   [worker](./09-workers.md). An odPlug has no heap, every other buffer is part of the state.
3. **The parameters.** Every parameter becomes a field in schema.json, with keys from 10 and units as the user reads
   them. State the original keeps in a chunk becomes fields too.
4. **The interface.** A port keeps the interface its users know: the sections, their order and names, the drawings and the
   way a value is changed. If the original already has a page, like a WebCLAP, bring that page over whole, with its
   title, patches and meter. Do not design a new one.
   - The window (`ui.window`) is the original's page. Sections, names and places stay, bad proportions do not: knobs up to
     about 64 pixels, headlines about 20 pixels high, text of about 11 pixels, space between a value and the next title.
   - The device panel has 176 pixels of height. Take the sections that are played with from the same page, unchanged, and a
     button that opens the window. A page that fits into the panel needs no window.
   - If the original draws with pictures and a font whose license allows it, ship them and put them where its layout has them,
     instead of building something similar. Put the frames of a knob into one picture ([assets.py](https://github.com/andremichelle/open-odplugs/blob/main/plugins/odin2/assets.py)),
     as WebP the whole of Odin 2 takes 1 MB.
   - Put a picture of the original next to one of the port before you show it. Who knows the original must recognise it at
     once.
   - Pictures at rest are not enough. Run both pages, do the same clicks and drags in both and compare text, place and colour
     of every element: a picked modulation source, a menu, a dragged knob, Escape, a loaded patch, a held note. A control that
     is disabled in the original stays disabled, one that it does not have is not added, and a value is written the same way
     ("54.8 %" does not become "-10.5 dB"). What differs in the end stands in NOTICE.md.

   [Helm](https://github.com/andremichelle/open-odplugs/tree/main/plugins/helm/editor) builds its panel and its window from
   the same sections.

5. **The presets.** The original's factory presets come along when their license allows it, converted once by a script into one
   file: [Presets](./23-presets.md).

## A reference first

Build the original as a small command line program that renders a scene to a file of raw floats, before you write a line
of Rust. Scenes: single notes from low to high, soft and loud, and a short piece with the pedal and many voices. Every
step of the port is compared with these files.

1. Render at the original's own sample rate first, then at the others.
2. Freeze what is random. `std::mt19937_64` is the same everywhere, but the distributions of the standard library are
   not: libc++ and libstdc++ give different numbers. Rebuild the distribution of the library the reference was built
   with, or seed both sides from the same table.
3. Compare peak, level and the level of the difference in dB. Also look at the difference while notes sound: a late
   click hides in an average over silence. Never compare normalised signals, that hides level errors.
4. Compare the parts before the whole: one table, one string, one filter. An error in the last decimal of a table is
   easy to find there and impossible to find in the mix.

Coopiano ended with a difference 115 to 150 dB below full scale in six scenes.

## From f64 to f32

The DSP is fastest in `f32` with SIMD, most originals compute in `f64`.

1. A resonator that decays slowly multiplies by a number very close to 1, which `f32` cannot hold exactly: the pitch and
   the decay drift. Store the step minus one and write `z += z * d` instead of `z = z * a`. This kept Coopiano's strings
   80 to 90 dB below audible difference in `f32`.
2. Compute the tables and coefficients in `f64` in the worker or in `init` and round only the result.
3. Keep phases and song positions in `f64`.
4. Work in groups of 4 or 8 over fixed size arrays. The compiler turns them into SIMD. When a filter length is no
   multiple of the group, pad it, or the last values are dropped without an error.

## Load

1. Skip what is silent: voices that have ended, a reverb whose tail is gone, the whole device when nothing sounds. Test
   that the first note after the sleep still sounds the same.
2. Convolve long impulse responses in partitions, and spread the work of large partitions over the blocks. The longest
   block decides about dropouts, not the mean.
3. Measure the original and the port with the same scene: mean and longest block.

## Differences you decide on

A port may differ from the original where the format asks for it. Coopiano takes the noise of the hammers from 32
computed variants instead of computing it anew on the audio thread, and plays the closest computed velocity until the
exact one is there. Tell the user about every such difference.
