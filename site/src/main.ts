import "./main.sass"
import {initializeColors} from "@opendaw/studio-enums"
import {replaceChildren} from "@opendaw/lib-jsx"
import {AnimationFrame} from "@opendaw/lib-dom"
import {App} from "@/ui/App"
import {Isolation} from "@/opendaw/Isolation"
import {Catalogue} from "@/opendaw/Catalogue"

initializeColors(document.documentElement)

// GitHub Pages sends no COOP/COEP headers: a service worker adds them, the first visit reloads once it is in charge
Isolation.recover().then(async isolated => {
    if (!isolated) {
        document.body.textContent = "Reload to enable audio (the page needs cross-origin isolation)."
        return
    }
    await Catalogue.load()
    replaceChildren(document.body, App())
    AnimationFrame.start(window)
})
