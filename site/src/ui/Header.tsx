import css from "./Header.sass?inline"
import {isDefined, Lifecycle} from "@opendaw/lib-std"
import {createElement, JsxValue, LocalLink, replaceChildren, RouteLocation} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {Catalogue, PluginKind} from "@/opendaw/Catalogue"
import {NavMenu} from "@/ui/components/NavMenu"
import {Presentation} from "@/ui/Presentation"
import {Button} from "@/ui/components/Button"
import {Imports} from "@/opendaw/Imports"

const className = Html.adoptStyleSheet(css, "Header")

const linksOf = (kind: PluginKind) => [
    ...Catalogue.local().filter(plugin => plugin.kind === kind)
        .map(({folder, name}) => ({href: `/local/${folder}`, label: `${name} (this checkout)`})),
    ...Catalogue.community().filter(plugin => plugin.kind === kind)
        .map(({id, name}) => ({href: `/community/${id}`, label: name}))
]

// What a page shows in the header, after the menus (a plugin page: its name, id and links)
export namespace HeaderTitle {
    export const element: HTMLElement = <div className="title"/>

    // The router builds the next page before it tears the previous one down: a page only clears its own title
    export const show = (lifecycle: Lifecycle, content: JsxValue): void => {
        const holder: HTMLElement = <div className="holder">{content}</div>
        replaceChildren(element, holder)
        lifecycle.own({terminate: () => {if (holder.parentElement === element) {holder.remove()}}})
    }
}

export const Header = ({lifecycle}: { lifecycle: Lifecycle }) => {
    // only on a plugin page, there is nothing to present elsewhere
    const present: HTMLButtonElement = (
        <button type="button" className="present"
                title="Presentation mode: only the plugin, over the whole screen (Escape leaves it)"
                onclick={() => Presentation.toggle()}>
            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <path d="M16 3H22V9H20V5H16V3ZM2 3H8V5H4V9H2V3ZM20 19V15H22V21H16V19H20ZM4 19H8V21H2V15H4V19Z"/>
            </svg>
        </button>
    )
    lifecycle.own(Presentation.isAvailable.catchupAndSubscribe(owner =>
        present.classList.toggle("hidden", !owner.getValue())))
    const file: HTMLInputElement = (
        <input type="file" accept=".odplug" hidden onchange={() => {
            const chosen = file.files?.item(0)
            file.value = ""
            if (isDefined(chosen)) {RouteLocation.get().navigateTo(`/imported/${Imports.add(chosen)}`)}
        }}/>
    )
    return (
        <header className={className}>
            <h5><LocalLink href="/">open-odplugs</LocalLink></h5>
            <hr/>
            <nav>
                <NavMenu lifecycle={lifecycle} label="Instruments" color={Catalogue.KindColors["instrument"]} links={linksOf("instrument")}/>
                <NavMenu lifecycle={lifecycle} label="Audio FX" color={Catalogue.KindColors["audio-effect"]} links={linksOf("audio-effect")}/>
                <NavMenu lifecycle={lifecycle} label="MIDI FX" color={Catalogue.KindColors["midi-effect"]} links={linksOf("midi-effect")}/>
            </nav>
            <hr/>
            {present}
            {HeaderTitle.element}
            <div className="space"/>
            <Button lifecycle={lifecycle} onClick={() => file.click()} tooltip="Open an .odplug file and show it">Open…</Button>
            {file}
            <a className="github" href={Catalogue.CommunityUrl} target="_blank" rel="noopener noreferrer">Community</a>
            <a className="github" href="https://github.com/andremichelle/open-odplugs" target="_blank" rel="noopener noreferrer">GitHub</a>
        </header>
    )
}
