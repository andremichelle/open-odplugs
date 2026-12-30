import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Parts} from "./parts"

const className = Html.adoptStyleSheet(css, "OxoSynth2Window")
export const WindowSize = {width: 1020, height: 488} as const

const EffectNames = ["analog 1", "analog 2", "digital", "decimator", "ring mod", "compressor", "phaser 2", "phaser 4", "phaser 8", "phaser 12"]
const Destinations = ["osc 2", "osc 1+2", "filter", "amp", "p/w", "FM", "pan"]

// The panel of the original with its sections in their places. Each choice is there once
export const OxoSynth2Window = (context: PluginEditorContext): HTMLElement => {
    const {text, badge, knob, toggle, waves, lights, digits, choice, destination, section} = Parts(context)
    const lfo = (index: int, x: (left: number) => number): ReadonlyArray<HTMLElement> => [
        toggle(x(32), 46, 46, String(index), `lfo${index}On`, `LFO ${index} on or off`), waves(x(100), 46, `lfo${index}Shape`),
        knob(x(30), 90, "speed", `lfo${index}Speed`), knob(x(76), 90, "depth", `lfo${index}Depth`),
        toggle(x(124), 85, 48, "tempo", `lfo${index}Tempo`, "The speed is a note length"),
        toggle(x(124), 107, 48, "key", `lfo${index}Key`, "The first key restarts the LFO")
    ]
    return (
        <div className={`${className} window`}>
            <div className="columns">
                <div className="column">
                    {section("Oscillators", 404, 264,
                        badge(20, 50, "1"), waves(62, 50, "osc1Shape"),
                        knob(120, 46, "detune", "osc1Detune"), knob(168, 46, "FM", "osc1Fm"),
                        text(222, 46, "sub"), waves(262, 50, "subShape"), knob(318, 46, "level", "subGain"),
                        toggle(369, 46, 54, "-1 oct", "subOctave", "The sub oscillator an octave below"),
                        badge(20, 110, "2"), waves(62, 110, "osc2Shape"),
                        knob(120, 106, "pitch", "osc2Pitch"), knob(168, 106, "fine", "osc2Fine"),
                        toggle(243, 106, 54, "track", "osc2Track", "Oscillator 2 follows the keys"),
                        toggle(306, 106, 54, "sync", "osc2Sync", "Oscillator 1 restarts oscillator 2"),
                        toggle(369, 106, 54, "ring", "osc2Ring", "Oscillator 2 is multiplied by oscillator 1"),
                        knob(62, 166, "mix", "oscMix"), knob(120, 166, "p/w", "pulseWidth"), knob(168, 166, "phase", "oscPhase"),
                        knob(243, 166, "tune", "oscTune"), digits(306, 166, 54, "key shift", "keyShift"),
                        toggle(48, 226, 64, "m.env", "modEnvOn", "Envelope on the pitch, the FM or the pulse width"),
                        knob(120, 226, "A", "modEnvAttack"), knob(168, 226, "D", "modEnvDecay"), knob(216, 226, "amount", "modEnvAmount"),
                        lights(250, 230, 16, "modEnvDest", ["osc 2", "FM", "p/w"], true))}
                    {section("LFO", 404, 130,
                        ...lfo(1, left => left), ...lfo(2, left => 404 - left),
                        ...Destinations.map((name, index) => text(202, 34 + index * 14, name)),
                        lights(164, 76, 14, "lfo1Dest", Destinations.map(() => "")), lights(228, 76, 14, "lfo2Dest", Destinations.map(() => "")))}
                </div>
                <div className="column">
                    {section("Amplifier", 288, 82,
                        knob(29, 44, "A", "ampAttack"), knob(75, 44, "D", "ampDecay"), knob(121, 44, "S", "ampSustain"),
                        knob(167, 44, "R", "ampRelease"), knob(213, 44, "gain", "ampGain"), knob(259, 44, "velocity", "ampVelocity"))}
                    {section("Filter", 288, 176,
                        knob(29, 54, "A", "filterAttack"), knob(73, 54, "D", "filterDecay"), knob(117, 54, "S", "filterSustain"),
                        knob(161, 54, "R", "filterRelease"), knob(205, 54, "amount", "filterAmount"),
                        knob(29, 124, "freq", "filterCutoff"), knob(73, 124, "res", "filterResonance"), knob(117, 124, "sat", "filterSaturation"),
                        knob(161, 124, "track", "filterTrack"),
                        toggle(207, 124, 44, "vel", "filterVelocity", "The velocity scales the envelope"),
                        lights(236, 96, 22, "filterType", ["LP12", "LP24", "HP12", "BP12", "diode"]))}
                    {section("Arpeggiator", 288, 130,
                        toggle(37, 38, 46, "ON", "arpOn", "Arpeggiator on or off"),
                        lights(16, 88, 16, "arpType", ["up & down", "up", "down", "random"]),
                        lights(114, 88, 16, "arpRange", ["1 oct", "2 oct", "3 oct", "4 oct"]),
                        knob(203, 78, "beat", "arpBeat"), knob(253, 78, "gate", "arpGate"))}
                </div>
            </div>
            <div className="side">
                {section("Effect", 304, 82,
                    toggle(46, 37, 76, "ON", "effectOn", "Effect on or off"), choice(46, 61, 76, "effectType", EffectNames),
                    knob(126, 44, "", "effectControl1"), knob(195, 44, "", "effectControl2"), knob(264, 44, "", "effectLevel"))}
                {section("Equalizer / Pan / Volume", 304, 76,
                    knob(27, 42, "freq", "eqFrequency"), knob(77, 42, "level", "eqLevel"), knob(127, 42, "Q", "eqQ"),
                    knob(177, 42, "tone", "eqTone"), knob(227, 42, "L-R", "pan"), knob(277, 42, "volume", "volume"))}
                {section("Tempo Delay", 304, 76,
                    toggle(46, 34, 76, "ON", "delayOn", "Delay on or off"), choice(46, 57, 76, "delayType", ["stereo", "cross", "ping pong"]),
                    knob(112, 42, "time", "delayTime"), knob(154, 42, "spread", "delaySpread"), knob(196, 42, "fdbk", "delayFeedback"),
                    knob(238, 42, "tone", "delayTone"), knob(280, 42, "mix", "delayMix"))}
                {section("Chorus / Flanger", 304, 76,
                    toggle(46, 34, 76, "ON", "chorusOn", "Chorus on or off"), choice(46, 57, 76, "chorusType", ["1 phase", "2 phases", "4 phases"]),
                    knob(112, 42, "time", "chorusTime"), knob(154, 42, "depth", "chorusDepth"), knob(196, 42, "rate", "chorusRate"),
                    knob(238, 42, "fdbk", "chorusFeedback"), knob(280, 42, "level", "chorusLevel"))}
                {section("Voice", 304, 142,
                    lights(16, 50, 16, "playMode", ["poly", "mono", "legato"]), digits(112, 44, 40, "voices", "polyphony"),
                    knob(196, 44, "portamento", "portaTime"),
                    toggle(264, 44, 54, "auto", "portaAuto", "Glides only while a key is held, in mono and legato"),
                    toggle(46, 106, 64, "unison", "unisonOn", "Several voices for a key"), digits(112, 106, 40, "count", "unisonVoices"),
                    knob(154, 106, "detune", "unisonDetune"), knob(196, 106, "phase", "unisonPhase"), knob(238, 106, "spread", "unisonSpread"),
                    knob(280, 106, "pitch", "unisonPitch"))}
            </div>
            {section("Wheels", 698, 70,
                knob(34, 38, "bend", "bend"), digits(92, 38, 54, "range", "bendRange"), knob(180, 38, "wheel", "wheel"),
                text(222, 38, "moves"), destination(330, 38, 156, "wheelTarget1"), knob(438, 38, "amount", "wheelAmount1"),
                destination(562, 38, 156, "wheelTarget2"), knob(670, 38, "amount", "wheelAmount2"))}
        </div>
    )
}
