import css from "./NotFoundPage.sass?inline"
import {createElement, LocalLink, PageFactory} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"

const className = Html.adoptStyleSheet(css, "NotFoundPage")

export const NotFoundPage: PageFactory<null> = ({path}) => (
    <div className={className}>
        <span className="code">404</span>
        <span>No plugin at {path}. <LocalLink href="/">All plugins</LocalLink></span>
    </div>
)
