# X-Ray (Sunrise native mod)

Pinned to Sunrise `814d486a73389a36d02a4e5b1e04e43edd13a439`, game 26.3, `side = "client"`.

## Download

https://github.com/Archiv3s/X-ray-sun/releases/latest/download/xray.smod

Every push to `main` rebuilds and replaces that file. Drop the `.smod` into Starling.

## Use

Press **X** in a world. X-Ray turns on: every block that is not an ore is hidden from the terrain mesh, so only ores (any block id ending in `_ore`, plus ancient debris) stay drawn and the world behind them shows through. Press **X** again to turn it off.

It is render-only: collision, lighting and the server are untouched.

## How it works

- `section_visibility` (client hook): while on, returns `SectionVisibility::keep` listing every non-ore, non-air cell of the section as `CellVisibility::hidden`. Hidden cells stop occluding, so neighbouring ore faces draw.
- `input_key`: `key.keyboard.x` press toggles the flag and calls `ClientHost::refresh_render_visibility()`, which remeshes the loaded sections.

## Build

GitHub Actions (`Build SMOD`) runs `cargo sunrise-mod check` then `build` and uploads `xray-smod`; `Publish latest build` copies it to the `latest` release.
