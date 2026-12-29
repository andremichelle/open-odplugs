import {createElement} from "@opendaw/lib-jsx"
import {clamp, int} from "@opendaw/lib-std"
import type {PluginEditorContext} from "@opendaw/studio-adapters"
import {DefaultFactory} from "@opendaw/plugin-ui"

const Channels = [0, 1, 2, 3] as const

// The mixer of ProTracker's page: pan, volume, mute and solo of each channel, the separation and the switches of the output
export const Mixer = (context: PluginEditorContext): HTMLElement => {
    const {lifecycle, parameters, ui} = context
    const factory = DefaultFactory.of(context)
    const mutes = Channels.map(channel => parameters.boolean(`channel${channel + 1}.mute`))
    const fader = (path: string, name: string): HTMLElement => {
        const parameter = parameters.number(path)
        const dot: HTMLElement = <i/>
        const track: HTMLElement = <div className="track">{dot}</div>
        const place = (event: PointerEvent): void => {
            const {left, width} = track.getBoundingClientRect()
            const unit = Math.round(clamp((event.clientX - left) / width, 0.0, 1.0) * 200.0) / 200.0
            context.edit(() => parameter.setUnitValue(unit), false)
        }
        track.onpointerdown = event => {
            if (event.button !== 0 || event.ctrlKey) {return}
            track.setPointerCapture(event.pointerId)
            place(event)
        }
        track.onpointermove = event => {if (track.hasPointerCapture(event.pointerId)) {place(event)}}
        track.onpointerup = track.onpointercancel = () => context.mark()
        lifecycle.own(parameter.catchupAndSubscribe(owner => {dot.style.left = `${owner.getControlledUnitValue() * 100.0}%`}))
        return <div className="fader"><span className="name">{name}</span>{track}{factory.parameterLabel(parameter, {align: "end"})}</div>
    }
    // ui.parameter switches it on a click
    const toggle = (path: string, label: string, tooltip: string): HTMLElement => {
        const parameter = parameters.boolean(path)
        const button: HTMLElement = <div className="switch">{label}</div>
        lifecycle.ownAll(
            parameter.catchupAndSubscribe(owner => button.classList.toggle("on", owner.getControlledValue())),
            ui.tooltip(button, () => tooltip))
        return ui.parameter(button, parameter)
    }
    const alone = (channel: int): boolean => mutes.every((mute, index) => mute.getValue() === (index !== channel))
    const solo = (channel: int): HTMLElement => {
        const button: HTMLElement = <div className="switch solo">S</div>
        button.onclick = () => {
            const release = alone(channel)
            context.edit(() => mutes.forEach((mute, index) => mute.setValue(!release && index !== channel)))
        }
        lifecycle.ownAll(
            ui.tooltip(button, () => "Solo"),
            ...mutes.map(mute => mute.catchupAndSubscribe(() => button.classList.toggle("on", alone(channel)))))
        return button
    }
    return (
        <div className="mixer">
            {Channels.map(channel => (
                <div className="strip">
                    <div className="name"><span>{`ch ${channel + 1}`}</span>{toggle(`channel${channel + 1}.mute`, "M", "Mute")}{solo(channel)}</div>
                    {fader(`channel${channel + 1}.pan`, "pan")}
                    {fader(`channel${channel + 1}.volume`, "vol")}
                </div>
            ))}
            <div className="strip master">
                <div className="name">
                    <span>out</span>
                    {toggle("filter", "A500", "A500 output filter")}
                    {toggle("declick", "Declick", "Ramps volume changes and note starts")}
                </div>
                {fader("separation", "sep")}
            </div>
        </div>
    )
}
