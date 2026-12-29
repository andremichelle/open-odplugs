import css from "./PresetControls.sass?inline"
import {Lifecycle, Option, Terminable} from "@opendaw/lib-std"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {IconSymbol} from "@opendaw/studio-enums"
import {PluginPreset, PluginPresets} from "@opendaw/studio-adapters"
import {FrameProtocol} from "@vendor/FrameProtocol"
import {DevicePresets} from "@/opendaw/DevicePresets"
import {Menu} from "@/ui/components/Menu"

const className = Html.adoptStyleSheet(css, "PresetControls")

type Construct = { lifecycle: Lifecycle, presets: DevicePresets }

// The preset menu openDAW has in a device's header, with the name of the current preset. The arrows show once the editor
// calls `ui.presetSteps()`
export const PresetControls = ({lifecycle, presets}: Construct): { readonly element: HTMLElement, readonly showSteps: () => void } => {
    const state: { menu: Option<Terminable> } = {menu: Option.None}
    const close = (): void => {
        state.menu.ifSome(menu => menu.terminate())
        state.menu = Option.None
    }
    const open = (): void => presets.file.ifSome(file => {
        close()
        const list = PluginPresets.ordered(file)
        const chosen = presets.current().mapOr<PluginPreset | undefined>(({preset}) => preset, undefined)
        const entryOf = (preset: PluginPreset, index: number, separatorBefore: boolean = false): FrameProtocol.MenuData =>
            ({label: preset.name, checked: preset === chosen, separatorBefore, action: index})
        const groups = PluginPresets.groups(file)
        const entries: ReadonlyArray<FrameProtocol.MenuData> = [
            {label: "Presets", header: {icon: "Folder", color: "green"}},
            ...groups.map((group): FrameProtocol.MenuData => ({
                label: group.name, icon: "Folder", children: group.presets.map(preset => entryOf(preset, list.indexOf(preset)))
            })),
            ...PluginPresets.ungrouped(file).map((preset, index) =>
                entryOf(preset, list.indexOf(preset), index === 0 && groups.length > 0))
        ]
        const {left, bottom} = folder.getBoundingClientRect()
        state.menu = Option.wrap(Menu.open(entries, left, bottom + Menu.Padding, {
            choose: index => Option.wrap(list[index]).ifSome(preset => presets.apply(preset)),
            closed: () => state.menu = Option.None,
            shortcutOf: () => undefined
        }))
    })
    const step = (direction: -1 | 1) => () => presets.next(direction).ifSome(preset => presets.apply(preset))
    const name: HTMLElement = <span className="name"/>
    const previous: HTMLButtonElement = (
        <button type="button" className="hidden" title="Previous preset" onclick={step(-1)}>
            <svg viewBox="0 0 7 8"><path d="M7 0V8L0 4Z"/></svg>
        </button>
    )
    const next: HTMLButtonElement = (
        <button type="button" className="hidden" title="Next preset" onclick={step(1)}>
            <svg viewBox="0 0 7 8"><path d="M0 0V8L7 4Z"/></svg>
        </button>
    )
    const folder: HTMLButtonElement = (
        <button type="button" title="Load preset" onclick={open}>
            <svg classList="folder"><use href={`#${IconSymbol.toName(IconSymbol.Folder)}`}/></svg>
        </button>
    )
    lifecycle.ownAll(
        presets.catchupAndSubscribe(() => {
            name.textContent = presets.current().mapOr(({preset, changed}) => changed ? `${preset.name} *` : preset.name, "")
            previous.disabled = presets.next(-1).isEmpty()
            next.disabled = presets.next(1).isEmpty()
        }),
        {terminate: close})
    return {
        element: <div className={className}>{name}{previous}{next}{folder}</div>,
        showSteps: () => [previous, next].forEach(button => button.classList.remove("hidden"))
    }
}
