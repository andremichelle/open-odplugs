# For AI agents

This repository is a workspace for odPlugs, the plugins of openDAW.

1. To make, port or change a plugin, follow [skills/opendaw-odplug/SKILL.md](skills/opendaw-odplug/SKILL.md). The manual is
   in [skills/opendaw-odplug/manual](skills/opendaw-odplug/manual/README.md).
2. `plugins/<folder>` holds one plugin each. [Tremolo](plugins/tremolo) is a small effect with a display and a migration,
   [Coopiano](plugins/coopiano) an instrument with a worker.
3. `npm run new`, `npm run build` and `npm run site` start, build and show a plugin. `site/` is the testing site.
4. When you solve a problem that is not in the manual, add it to
   [21-problems.md](skills/opendaw-odplug/manual/21-problems.md): symptom, cause, fix.
