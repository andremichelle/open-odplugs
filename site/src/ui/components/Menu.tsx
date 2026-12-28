import css from "./Menu.sass?inline"
import {Exec, Func, int, isDefined, Option, Optional, Procedure, Terminable, Terminator} from "@opendaw/lib-std"
import {createElement, Frag} from "@opendaw/lib-jsx"
import {AnimationFrame, Events, Html} from "@opendaw/lib-dom"
import {Colors, IconSymbol} from "@opendaw/studio-enums"
import {FrameProtocol} from "@vendor/FrameProtocol"

const className = Html.adoptStyleSheet(css, "menu")

type Options = {
    readonly choose: Procedure<number>
    readonly closed: Exec
    readonly shortcutOf: Func<string, Optional<ReadonlyArray<string>>>
}

const isColorName = (name: string): name is keyof typeof Colors => name in Colors

const Icon = ({name}: { name: string }) => (
    <svg classList="icon"><use href={`#${IconSymbol.toName(IconSymbol.fromName(name))}`}/></svg>
)

// The studio's menu (openDAW, packages/app/studio/src/ui/components/Menu.tsx) for the entries of an editor's frame
export class Menu implements Terminable {
    static readonly Padding = 4 // the invisible hit area around the menu, it joins the menu to its button
    static readonly ContextOffset = -2 // a context menu opens under the pointer
    static readonly MinTime = 250 // ms, a menu placed under the pointer takes no accidental click

    static open(entries: ReadonlyArray<FrameProtocol.MenuData>, x: number, y: number, options: Options): Menu {
        const oldFocus = document.activeElement
        const menu = new Menu(Option.None, entries, options)
        menu.#terminator.own({
            terminate: () => {
                if (menu.#focused && oldFocus instanceof HTMLElement) {oldFocus.focus()}
                options.closed()
            }
        })
        menu.#moveTo(x, y)
        menu.#attach(document.body)
        return menu
    }

    readonly #terminator = new Terminator()
    readonly #parent: Option<Menu>
    readonly #options: Options
    readonly #scrollUp: HTMLElement = <div className="scroll up"><Icon name="RoundUp"/></div>
    readonly #scrollDown: HTMLElement = <div className="scroll down"><Icon name="RoundDown"/></div>
    readonly #container: HTMLElement
    readonly #element: HTMLElement
    readonly #openTime: number = Date.now()

    #child: Option<{ readonly menu: Menu, readonly owner: HTMLElement }> = Option.None
    #open: boolean = true
    #focused: boolean = false
    #x: int = 0
    #y: int = 0

    private constructor(parent: Option<Menu>, entries: ReadonlyArray<FrameProtocol.MenuData>, options: Options) {
        this.#parent = parent
        this.#options = options
        this.#container = <div className="container">{entries.map((entry, index) => this.#createItem(entry, index))}</div>
        this.#element = (
            <nav className={className} tabIndex={-1} data-close-on-blur={true}>
                {this.#scrollUp}
                {this.#container}
                {this.#scrollDown}
            </nav>
        )
        this.#element.onblur = ({relatedTarget}: FocusEvent) => {
            if (!(relatedTarget instanceof HTMLElement && isDefined(relatedTarget.dataset.closeOnBlur))) {this.#root.terminate()}
        }
        this.#element.onkeydown = (event: KeyboardEvent) => {
            if (event.key !== "Escape") {return}
            event.stopPropagation()
            this.#root.terminate()
        }
        this.#element.oncontextmenu = event => event.preventDefault()
    }

    terminate(): void {
        if (!this.#open) {return}
        this.#open = false
        this.#focused = this.#element.contains(document.activeElement)
        this.#child.ifSome(({menu}) => menu.terminate())
        this.#child = Option.None
        this.#element.onblur = null
        this.#element.remove()
        this.#terminator.terminate()
    }

    get #root(): Menu {return this.#parent.mapOr(parent => parent.#root, this)}

    #moveTo(x: number, y: number): void {
        this.#x = x | 0
        this.#y = y | 0
        this.#element.style.transform = `translate(${this.#x}px, ${this.#y}px)`
    }

    #attach(target: HTMLElement): void {
        target.append(this.#element)
        const {right, bottom, width, height} = this.#element.getBoundingClientRect()
        const offset = this.#fontSize() / 4
        if (right > innerWidth) {this.#moveTo(this.#parent.isEmpty() ? innerWidth - width - offset : offset - width, this.#y)}
        if (height > innerHeight) {
            this.#setupScrolling()
            this.#moveTo(this.#x, this.#parent.isEmpty() ? 0 : -target.getBoundingClientRect().top)
        } else if (bottom > innerHeight) {
            this.#moveTo(this.#x, this.#y - bottom + innerHeight)
        }
        AnimationFrame.once(() => {if (this.#open) {this.#element.focus()}})
    }

    #createItem(entry: FrameProtocol.MenuData, index: int): Element {
        const {label, checked, selectable, separatorBefore, shortcut, icon, header, children, action} = entry
        const item: HTMLElement = isDefined(header) ? (
            <div className="item">
                <div className="header" style={{"--color": (isColorName(header.color) ? Colors[header.color] : Colors.gray).toString()}}>
                    <Icon name={header.icon}/>
                    <div className="label">{label}</div>
                </div>
            </div>
        ) : (
            <div className={Html.buildClassList("item", selectable !== false && "selectable", isDefined(children) && "has-children")}>
                <div className={Html.buildClassList("default", checked === true && "checked")}>
                    <svg classList="check-icon" viewBox="0 0 12 12"><path d="M2 7L5 10L10 3"/></svg>
                    {isDefined(icon) && <Icon name={icon}/>}
                    <div className="label">{label}</div>
                    <div className="shortcut">{(isDefined(shortcut) ? this.#options.shortcutOf(shortcut) ?? [] : [])
                        .map(part => <span>{part}</span>)}</div>
                    <svg classList="children-icon" viewBox="0 0 12 12"><path d="M4 2L8 6L4 10"/></svg>
                </div>
            </div>
        )
        item.onpointerenter = () => {
            this.#select(item)
            if (this.#child.mapOr(({owner}) => owner === item, false)) {return}
            this.#closeChild()
            if (isDefined(children)) {this.#openChild(item, children)}
        }
        item.onpointerleave = ({pointerType, relatedTarget}: PointerEvent) => {
            if (pointerType === "touch") {return} // touch emits a synthetic leave right after release
            if (relatedTarget instanceof Node && this.#child.mapOr(({menu}) => menu.#element.contains(relatedTarget), false)) {return}
            item.classList.remove("selected")
            this.#closeChild()
        }
        item.onpointerup = (event: PointerEvent) => {
            // a submenu is a child of this menu's element, its own items bubble no further
            event.stopPropagation()
            if (Date.now() - this.#openTime < Menu.MinTime) {return}
            event.preventDefault()
            if (this.#child.nonEmpty()) {return}
            this.#root.terminate()
            if (isDefined(action)) {this.#options.choose(action)}
        }
        return <Frag>{separatorBefore === true && index > 0 && <hr/>}{item}</Frag>
    }

    #select(item: HTMLElement): void {
        this.#container.querySelector(":scope > .selected")?.classList.remove("selected")
        item.classList.add("selected")
    }

    #openChild(item: HTMLElement, entries: ReadonlyArray<FrameProtocol.MenuData>): void {
        const menu = new Menu(Option.wrap<Menu>(this), entries, this.#options)
        const {top, width} = this.#element.getBoundingClientRect()
        const em = this.#fontSize()
        menu.#moveTo(width - em / 4, item.getBoundingClientRect().top - top - em)
        menu.#attach(this.#element)
        this.#child = Option.wrap({menu, owner: item})
    }

    #closeChild(): void {
        this.#child.ifSome(({menu}) => {
            this.#element.focus()
            menu.terminate()
        })
        this.#child = Option.None
    }

    #setupScrolling(): void {
        this.#element.classList.add("overflowing")
        const scroll = (direction: number) => this.#container.scrollTop += direction * this.#fontSize() / 3
        this.#terminator.own(Events.subscribe(this.#element, "wheel", (event: WheelEvent) => {
            event.preventDefault()
            scroll(Math.sign(event.deltaY) * this.#fontSize() * 1.5)
        }, {passive: false}))
        const setup = (button: HTMLElement, direction: number): void => {
            const scrolling = this.#terminator.own(new Terminator())
            button.onpointerenter = () => scrolling.own(AnimationFrame.add(() => scroll(direction)))
            button.onpointerleave = () => scrolling.terminate()
        }
        setup(this.#scrollUp, -1)
        setup(this.#scrollDown, 1)
    }

    #fontSize(): number {return parseFloat(getComputedStyle(this.#element).fontSize)}
}
