# Rules of development
* Commit whenever you make verified progress, document the features added/changed - then commit and push.
* This mod is NOT to be published on the horizon registry, only manual installs.
* You must make any assets you need that minecraft does not provide, or find CC0 assets online for them.
* Abstract as much code into systems/behaviors that do not depend on the horizon code, to make updating this mod to new versions as easy as possible
    * write unit tests for these systems

## Docs to reference:
Fetch these only as needed

github mirror (main repo is unavailable temporarily)
* https://github.com/rdbtCVS/horizon

* https://playhorizon.dev/docs/make-a-mod
* https://playhorizon.dev/docs/mod-manifest
* https://playhorizon.dev/docs/mod-code
* https://playhorizon.dev/docs/content-mods
* https://playhorizon.dev/docs/test-a-mod
* https://playhorizon.dev/docs/apis
## Project state
* Resume from `docs/PROGRESS.md` (where we left off), plan in `docs/DESIGN.md`, build/test in `docs/DEVELOPMENT.md`.
* Record every asset's origin in `ASSETS.md`.
