# X-Ray (Sunrise native mod)

Pinned to Sunrise `814d486a73389a36d02a4e5b1e04e43edd13a439`, game 26.3, `side = "client"`.

## Download

https://github.com/Archiv3s/X-ray-sun/releases/latest/download/xray.smod

Every push to `main` rebuilds and replaces that file. Drop the `.smod` into Starling.

## Use

Press **X** in a world. X-Ray turns on: every block that is not an enabled ore is hidden from the terrain mesh, and a black wireframe box is drawn around every ore that stays visible, so the world behind them shows through. Press **X** again to turn it off.

Settings live on the mod's page in **Options > Mods**:

- one toggle per ore group: Coal, Iron, Copper, Gold, Redstone, Emerald, Lapis, Diamond, Nether quartz, Ancient debris
- **Other / modded ores**: any block id ending in `_ore` that is not in the named groups
- **Block outlines**: the black wireframe box around visible ores (on by default)

Changing a toggle takes effect on the next client tick and remeshes the loaded sections while X-Ray is on.

It is render-only: collision, lighting and the server are untouched.

## How it works

- `register` declares the toggles as settings with `SettingSpec::toggle` and `Registrar::register_setting`.
- `client_tick_pre` reads them with `ClientHost::setting_bool`, updates the shared filter state, and calls `ClientHost::refresh_render_visibility()` when something changed.
- `section_visibility` (client hook): while on, returns `SectionVisibility::keep` listing every cell that is not an enabled ore or air as `CellVisibility::hidden`, so hidden cells stop occluding and neighbouring ore faces draw.
- `add_section_geometry` registers an `OreOutlines` `SectionGeometry` that adds black double-sided strips along the 12 edges of every visible ore block in the section's mesh.
- `input_key`: `key.keyboard.x` press toggles X-Ray and remeshes the loaded sections.

## Build

GitHub Actions (`Build SMOD`) runs `cargo sunrise-mod check` then `build` and uploads `xray-smod`; `Publish latest build` copies it to the `latest` release.
