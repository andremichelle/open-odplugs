import css from "./Editor.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import type {int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {Pans, Parts} from "./parts"
import {className as skin} from "./skin"
import {OBXfWindow, WindowSize} from "./window"

export {OBXfWindow}

const className = Html.adoptStyleSheet(css, "OBXfEditor")
// the words of the window are a little smaller here
const Letters = 0.82

// What is played with, made of the parts and the words of OB-Xf's panel. The button opens the whole panel
export default (context: PluginEditorContext): HTMLElement => {
    const {knob, button, voices, word} = Parts(context)
    context.ui.presetSteps()
    const open = (): void => context.ui.window({title: "OB-Xf", icon: "Piano", ...WindowSize}, OBXfWindow)
    const cell = (label: string, control: HTMLElement): HTMLElement => <div className="cell">{control}{word(label, Letters)}</div>
    const dial = (label: string, name: string): HTMLElement => cell(label, knob(name))
    const section = (title: string, middle: HTMLElement, ...knobs: ReadonlyArray<HTMLElement>): HTMLElement => (
        <section className="i-plate"><div className="title">{word(title, Letters)}</div>{knobs[0]}{knobs[1]}{middle}{knobs[2]}{knobs[3]}</section>
    )
    const waves = (index: int): HTMLElement => (
        <div className="middle">
            <svg viewBox="0 0 16 11"><path d="M1.5 9.5V1.5L14.5 9.5"/></svg>{button(`osc${index}Saw`)}
            {button(`osc${index}Pulse`)}<svg viewBox="0 0 16 11"><path d="M1.5 9.5V1.5H8V9.5H14.5"/></svg>
        </div>
    )
    return (
        <div className={`${className} ${skin}`}>
            {section("OSCILLATOR 1", waves(1), dial("PITCH", "osc1Pitch"), dial("VOLUME", "osc1Volume"), dial("PW", "oscPw"), dial("CROSSMOD", "crossmod"))}
            {section("OSCILLATOR 2", waves(2), dial("PITCH", "osc2Pitch"), dial("VOLUME", "osc2Volume"), dial("DETUNE", "osc2Detune"), dial("RING MOD", "ringModVolume"))}
            {section("FILTER", <div className="middle pair">{cell("4-POLE", button("filter4Pole", "slim1"))}{cell("PUSH", button("filterPush", "slim1"))}</div>,
                dial("CUTOFF", "cutoff"), dial("RESONANCE", "resonance"), dial("MODE", "filterMode"), dial("ENV AMT", "filterEnvAmount"))}
            {section("AMPLIFIER", <div className="middle lights">{Array.from({length: Pans}, (_, pan) => <div className="voices">{voices(pan)}</div>)}</div>,
                dial("ATTACK", "ampAttack"), dial("DECAY", "ampDecay"), dial("SUSTAIN", "ampSustain"), dial("RELEASE", "ampRelease"))}
            <section className="i-plate side">
                <div className="open" onclick={open}>{word("EDITOR", Letters)}</div>
                {dial("GLIDE", "portamento")}
                {cell("UNISON", button("unison"))}
                {dial("VOLUME", "volume")}
            </section>
        </div>
    )
}
