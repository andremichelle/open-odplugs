declare module "*.sass?inline" {
    const css: string
    export default css
}
declare module "*/skin.json" {
    const skin: unknown
    export default skin
}
declare module "*/library.json" {
    const library: unknown
    export default library
}
