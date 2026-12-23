import type {PluginSandboxMigrations} from "@opendaw/studio-adapters"

// 1.1.0 caps the depth at 90 %, a deeper tremolo of 1.0.0 is lowered once
const migrate: PluginSandboxMigrations.Migrate = (context, box) => {
    const depth = context.field(box, "depth")
    const value = depth.getValue()
    if (typeof value === "number" && value > 0.9) {depth.setValue(0.9)}
}

export default migrate
