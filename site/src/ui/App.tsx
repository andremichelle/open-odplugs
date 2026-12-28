import {Terminator} from "@opendaw/lib-std"
import {createElement, Frag, Router} from "@opendaw/lib-jsx"
import {IconLibrary} from "@vendor/icon-library.js"
import {Header} from "@/ui/Header"
import {HomePage} from "@/ui/pages/HomePage"
import {CommunityPage, ImportedPage, LocalPage} from "@/ui/pages/PluginPage"
import {NotFoundPage} from "@/ui/pages/NotFoundPage"
import {Catalogue} from "@/opendaw/Catalogue"

export const App = () => {
    const terminator = new Terminator()
    return (
        <Frag>
            <svg width="0" height="0" style={{position: "absolute"}}><IconLibrary/></svg>
            <Header lifecycle={terminator}/>
            <Router<null>
                runtime={terminator}
                service={null}
                fallback={NotFoundPage}
                routes={[
                    {path: "/", factory: HomePage},
                    ...Catalogue.community().map(plugin => ({path: `/community/${plugin.id}`, factory: CommunityPage(plugin)})),
                    ...Catalogue.local().map(plugin => ({path: `/local/${plugin.folder}`, factory: LocalPage(plugin)})),
                    {path: "/imported/*", factory: ImportedPage}
                ]}
            />
        </Frag>
    )
}
