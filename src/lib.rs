//! X-Ray: Sunrise native client mod, pinned to SDK 814d486.
//!
//! Press X in a world to toggle. While on, the `section_visibility` hook hides
//! every cell of every chunk section that is not an ore (and not air), so only
//! ores stay drawn and everything behind them shows through. The toggle calls
//! `ClientHost::refresh_render_visibility` to remesh the loaded sections.
//! Collision, light and the server are untouched: it is render-only.

use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{
    BlockMetadata, CellVisibility, ClientHost, HostBlockStates, Hooks, InputKeyEvent, KeyAction,
    SectionCell, SectionVisibility, SectionVisibilityEvent,
};

/// Whether X-Ray is on.
static XRAY_ON: AtomicBool = AtomicBool::new(false);

/// Blocks kept visible while X-Ray is on: every block id ending in `_ore`,
/// plus ancient debris.
fn is_kept(name: &str) -> bool {
    name.ends_with("_ore") || name == "minecraft:ancient_debris"
}

fn is_air_name(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    /// X toggles X-Ray while in a world and remeshes the loaded sections.
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.action == KeyAction::Press && event.key == "key.keyboard.x" && host.playing() {
            let on = !XRAY_ON.load(Ordering::Relaxed);
            XRAY_ON.store(on, Ordering::Relaxed);
            host.refresh_render_visibility();
        }
    }

    /// While X-Ray is on, hide every non-ore cell of each chunk section.
    fn section_visibility(
        &self,
        host: &dyn ClientHost,
        event: &mut SectionVisibilityEvent<'_>,
    ) -> Option<SectionVisibility> {
        if !XRAY_ON.load(Ordering::Relaxed) {
            return None;
        }
        let states = host.block_states();
        let meta = states.metadata()?;
        let mut cells: Vec<CellVisibility> = Vec::new();
        for y in 0..16i32 {
            for z in 0..16i32 {
                for x in 0..16i32 {
                    let state = match event.input.cell([x, y, z]) {
                        Ok(SectionCell::State(s)) => s,
                        _ => continue,
                    };
                    let Ok(name) = meta.name(state.block()) else {
                        continue;
                    };
                    if is_kept(name) || is_air_name(name) {
                        continue;
                    }
                    cells.push(CellVisibility::hidden([x as u8, y as u8, z as u8]));
                }
            }
        }
        if cells.is_empty() {
            return None;
        }
        SectionVisibility::keep(cells).ok()
    }
}
