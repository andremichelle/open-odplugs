import css from "./Messages.sass?inline"
import {createElement} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"

const className = Html.adoptStyleSheet(css, "Messages")

const MAX_MESSAGES = 200

// What the editor's frame and the page report, newest last
export class Messages {
    readonly element: HTMLElement = <div className={className}/>

    readonly add = (text: string): void => {
        this.element.append(<p>{text}</p>)
        if (this.element.childElementCount > MAX_MESSAGES) {this.element.firstElementChild?.remove()}
        this.element.scrollTop = this.element.scrollHeight
    }
}
