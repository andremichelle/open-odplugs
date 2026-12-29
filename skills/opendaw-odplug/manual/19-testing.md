# Testing

Three stages, each finds what the one before cannot: native tests, the testing site, openDAW itself.

## Native tests

`cargo test` in the plugin's folder runs the DSP on your machine, see [The DSP](./06-dsp.md#testing-natively). It needs
`crate-type = ["cdylib", "lib"]`. A heavy DSP gets `[profile.test] opt-level = 3` in Cargo.toml.

What every plugin is tested for:

1. **Silence stays silence.** An effect without input and an instrument without notes give exactly 0 or decay to it.
2. **Every sample rate.** 44100, 48000 and 96000 at least: the same pitch, level and times.
3. **Split blocks.** 128 frames at once and the same 128 frames as 1, 60, 3 and 64 sound the same. Events and automation
   split blocks at any sample.
4. **The same input gives the same output.** Two fresh instances render identical samples. Exports depend on it.
5. **`reset` silences at once**, and the next note sounds as from a fresh instance.
6. **Extremes.** Every parameter at both ends, more notes than voices, the lowest and highest pitch, velocity 1. The
   output stays finite.
7. **Notes** (instruments): a note-off ends only the note with its `id`, a pitch played twice sounds twice, a choke ends
   the sound.

Write a check so that it can fail. A comparison that also passes for silence proves nothing: assert the level first.
Change the DSP wrongly once and see the test go red.

## The testing site

```
npm run build -- my-gain
npm run site
```

`http://localhost:8140/local/my-gain` shows the plugin of your checkout in openDAW's engine, in the same sandboxed frame
openDAW uses. It reloads after every build. It has a keyboard for instruments and MIDI effects, an input for audio
effects, a test kick (not audible itself) for sidechains, the parameters as openDAW sees them, and the messages and
errors of the panel. The audio starts with the first click.

Look at the panel, not only at the code. First measure it, after every change of the layout and before you show the panel
to anyone:

```
npm run look -- my-gain
```

It opens the plugin on the running testing site in Google Chrome without a window, saves the picture as
`plugins/my-gain/dist/panel.png` and measures the pixels of the text in it. It fails when a text is cut, when the text on
a background (a button, a field) is not in the middle of its height, and when a value or a knob is not centred below its
title (`h3` and `h5`). It cannot measure what you draw in a canvas, radio groups and groups with a common title, and it
says so when it found nothing to measure. Then look at the picture, enlarged:

1. No title ends in an ellipsis, nothing is cut, nothing scrolls.
2. The list in [House Design](./11-house-design.md#before-you-publish) is done, next to the stock device that does the
   same job.
3. The list of messages is empty.

For other states of the panel an agent uses a headless browser of its own: open the page, wait for
`iframe[data-ready="true"]`, take a screenshot and look at it. The panel is in the iframe. Start Chrome with
`--force-device-scale-factor` for an enlarged picture, scaling the page alone paints the frame only partly.

A sample field takes an audio file: drop one on it or click it to choose one. The site has no recorder, soundfont browser, presets, file pickers, dialogs, modulation or automation. Test those in openDAW.

## Dropouts and load

A dropout has two causes, and timing `process` finds only one of them:

1. a block that computes longer than it lasts, 2.7 ms for 128 frames at 48 kHz,
2. work on the audio thread between two blocks: loading, `init`, zeroing the state, copying results.

Measure the time inside `process` and the gap between two calls. In a browser test, wrap `registerProcessor` before the
engine loads its module:

```js
const patch = `
  const register = globalThis.registerProcessor
  const log = globalThis.__log = {blocks: 0, late: [], gaps: [], last: 0}
  globalThis.registerProcessor = (name, Type) => {
    const process = Type.prototype.process
    Type.prototype.process = function (...args) {
      const start = Date.now()
      if (log.last > 0 && start - log.last >= 15) {log.gaps.push([log.blocks, start - log.last])}
      log.last = start
      try {return process.apply(this, args)} finally {
        const spent = Date.now() - start
        log.blocks++
        if (spent >= 2) {log.late.push([log.blocks, spent])}
      }
    }
    return register(name, Type)
  }`
```

Add it with `audioWorklet.addModule("data:text/javascript," + encodeURIComponent(patch))` before the first module of the
engine, by wrapping `AudioWorklet.prototype.addModule` in an init script. A second processor in the same worklet scope
posts `globalThis.__log` back to the page. An `AudioWorkletGlobalScope` has no `performance.now()`, so the times are
whole milliseconds. Measure a small plugin like Tremolo the same way and compare: the engine itself takes time while it
starts.

## In openDAW

Before you share a plugin:

1. Install the `.odplug` in the dashboard's odPlug tab and add the device to a project.
2. Play an instrument from bar 1 beat 1 and over a loop. The first note sounds both times.
3. Automate a parameter, undo, copy and paste the device.
4. Save the project, reload openDAW, open it: the device has its settings.
5. Export the project to a file and listen to the start of it. An export runs faster than real time and starts with a
   fresh device, so it finds what depends on time passing.
