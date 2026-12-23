import css from "./HomePage.sass?inline"
import {isDefined} from "@opendaw/lib-std"
import {createElement, Frag, JsxValue, LocalLink, PageFactory} from "@opendaw/lib-jsx"
import {Html} from "@opendaw/lib-dom"
import {Catalogue, PluginKind} from "@/opendaw/Catalogue"

const className = Html.adoptStyleSheet(css, "HomePage")

type CardConstruct = { href: string, name: string, kind: PluginKind, description: string }

const Card = ({href, name, kind, description}: CardConstruct, footer: JsxValue) => (
    <article>
        <header>
            <h2><LocalLink href={href}>{name}</LocalLink></h2>
            <span className={Html.buildClassList("kind", kind)}>{Catalogue.KindLabels[kind]}</span>
        </header>
        <p>{description}</p>
        <footer>{footer}</footer>
    </article>
)

const Local = () => (
    <Frag>
        <h2>Plugins of this checkout</h2>
        <p className="note">From <code>plugins/</code> on this computer. An open plugin page reloads after every build.</p>
        <div className="grid">
            {Catalogue.local().map(({folder, name, kind, description, version, built}) => (
                <Card href={`/local/${folder}`} name={name} kind={kind} description={description}>
                    <span>{built ? `${version} · plugins/${folder}` : `not built yet: npm run build -- ${folder}`}</span>
                </Card>
            ))}
        </div>
    </Frag>
)

export const HomePage: PageFactory<null> = () => {
    const community = Catalogue.community()
    const error = Catalogue.communityError()
    document.title = "open-odplugs"
    return (
        <div className={className}>
            <h1>open-odplugs</h1>
            <p className="intro">
                odPlugs are plugins for <a href="https://opendaw.studio" target="_blank" rel="noopener noreferrer">openDAW</a>.
                This page lists every odPlug shared on
                the <a href={Catalogue.CommunityUrl} target="_blank" rel="noopener noreferrer">openDAW Community</a>. Each one
                has a page that runs it in openDAW's engine. To make your own,
                fork <a href="https://github.com/andremichelle/open-odplugs" target="_blank" rel="noopener noreferrer">the
                repository</a>, test your plugin here on your computer and upload the build to the Community.
            </p>
            {Catalogue.local().length > 0 && <Local/>}
            <h2>Shared on the Community</h2>
            {isDefined(error) && <p className="note">The Community's list could not be loaded ({error}). Reload to try again.</p>}
            <div className="grid">
                {community.map(({id, name, kind, description, version, vendor, url, license}) => (
                    <Card href={`/community/${id}`} name={name} kind={kind} description={description}>
                        <a href={url} target="_blank" rel="noopener noreferrer">Community page</a>
                        <span>{`${version} · ${vendor} · ${license}`}</span>
                    </Card>
                ))}
            </div>
        </div>
    )
}
