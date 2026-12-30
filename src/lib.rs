//! X-Ray: Sunrise native client mod, pinned to SDK 814d486.
//!
//! Press X in a world to toggle. While on, the `section_visibility` hook hides
//! every cell that is not an enabled ore, and `add_section_geometry` draws a
//! black wireframe box around every ore that stays visible. Which ore groups
//! are shown and whether outlines are drawn are toggles on the mod's page in
//! Options > Mods. Collision, light and the server are untouched: render-only.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use mod_api::{
    AddSectionGeometryEvent, BlockState, CellVisibility, ClientHost, ClientTickPreEvent,
    HostBlockStates, Hooks, InputKeyEvent, KeyAction, Registrar, RegistrationContext,
    SectionCell, SectionGeometry, SectionGeometryContext, SectionQuad, SectionVisibility,
    SectionVisibilityEvent, SettingKey, SettingSpec,
};

/// Ore groups: setting key, label, and the block ids each one controls.
const ORES: &[(&str, &str, &[&str])] = &[
    (
        "ore_coal",
        "Coal",
        &["minecraft:coal_ore", "minecraft:deepslate_coal_ore"],
    ),
    (
        "ore_iron",
        "Iron",
        &["minecraft:iron_ore", "minecraft:deepslate_iron_ore"],
    ),
    (
        "ore_copper",
        "Copper",
        &["minecraft:copper_ore", "minecraft:deepslate_copper_ore"],
    ),
    (
        "ore_gold",
        "Gold",
        &[
            "minecraft:gold_ore",
            "minecraft:deepslate_gold_ore",
            "minecraft:nether_gold_ore",
        ],
    ),
    (
        "ore_redstone",
        "Redstone",
        &["minecraft:redstone_ore", "minecraft:deepslate_redstone_ore"],
    ),
    (
        "ore_emerald",
        "Emerald",
        &["minecraft:emerald_ore", "minecraft:deepslate_emerald_ore"],
    ),
    (
        "ore_lapis",
        "Lapis",
        &["minecraft:lapis_ore", "minecraft:deepslate_lapis_ore"],
    ),
    (
        "ore_diamond",
        "Diamond",
        &["minecraft:diamond_ore", "minecraft:deepslate_diamond_ore"],
    ),
    (
        "ore_quartz",
        "Nether quartz",
        &["minecraft:nether_quartz_ore"],
    ),
    (
        "ancient_debris",
        "Ancient debris",
        &["minecraft:ancient_debris"],
    ),
];

const ALL_ORES: u32 = (1 << ORES.len()) - 1;

static XRAY_ON: AtomicBool = AtomicBool::new(false);
static OUTLINE_ON: AtomicBool = AtomicBool::new(true);
static OTHER_ORES: AtomicBool = AtomicBool::new(true);
static ORE_MASK: AtomicU32 = AtomicU32::new(ALL_ORES);
static ENABLED: RwLock<Vec<BlockState>> = RwLock::new(Vec::new());

struct Settings {
    ores: Vec<Option<SettingKey>>,
    other_ores: Option<SettingKey>,
    outlines: Option<SettingKey>,
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();

const OUTLINE_SPRITE: &str = "minecraft:block/white_concrete";
const OUTLINE_WIDTH: f32 = 0.0625;
const OUTLINE_PAD: f32 = 0.004;

fn is_air_name(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

/// Whether a block stays visible while X-Ray is on.
fn is_kept(name: &str, mask: u32, other: bool) -> bool {
    if is_air_name(name) {
        return true;
    }
    for (i, (_, _, ids)) in ORES.iter().enumerate() {
        if ids.iter().any(|id| *id == name) {
            return mask & (1 << i) != 0;
        }
    }
    name.ends_with("_ore") && other
}

fn span(center: f32, w: f32) -> (f32, f32) {
    let mut lo = center - w * 0.5;
    let mut hi = center + w * 0.5;
    if hi > 16.0 {
        lo -= hi - 16.0;
        hi = 16.0;
    }
    if lo < 0.0 {
        hi = (hi - lo).min(16.0);
        lo = 0.0;
    }
    (lo, hi)
}

fn point(axis_a: usize, axis_b: usize, axis_c: usize, a: f32, b: f32, c: f32) -> [f32; 3] {
    let mut v = [0.0f32; 3];
    v[axis_a] = a;
    v[axis_b] = b;
    v[axis_c] = c;
    v
}

fn outline_quad(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3]) -> SectionQuad {
    SectionQuad {
        positions: [p0, p1, p2, p3],
        uvs: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        color: 0xFF00_0000,
        light: [15, 15],
        translucent: false,
    }
}

/// One thin double-sided strip running along axis `axis_a` from a0 to a1, centred on b0
/// around the c0 plane.
fn ribbon(
    context: &mut dyn SectionGeometryContext,
    axis_a: usize,
    axis_b: usize,
    axis_c: usize,
    a0: f32,
    a1: f32,
    b0: f32,
    c0: f32,
) {
    let a0 = a0.clamp(0.0, 16.0);
    let a1 = a1.clamp(0.0, 16.0);
    let c0 = c0.clamp(0.0, 16.0);
    if (a1 - a0).abs() < 0.01 {
        return;
    }
    let (b_lo, b_hi) = span(b0, OUTLINE_WIDTH);
    let p0 = point(axis_a, axis_b, axis_c, a0, b_lo, c0);
    let p1 = point(axis_a, axis_b, axis_c, a1, b_lo, c0);
    let p2 = point(axis_a, axis_b, axis_c, a1, b_hi, c0);
    let p3 = point(axis_a, axis_b, axis_c, a0, b_hi, c0);
    if context.add(OUTLINE_SPRITE, outline_quad(p0, p1, p2, p3)) {
        context.add(OUTLINE_SPRITE, outline_quad(p3, p2, p1, p0));
    }
}

struct OreOutlines;

impl SectionGeometry for OreOutlines {
    fn add(&self, origin: [i32; 3], context: &mut dyn SectionGeometryContext) {
        if !XRAY_ON.load(Ordering::Relaxed) || !OUTLINE_ON.load(Ordering::Relaxed) {
            return;
        }
        let Ok(enabled) = ENABLED.read() else {
            return;
        };
        if enabled.is_empty() {
            return;
        }
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    let state =
                        context
                            .level()
                            .block_state([origin[0] + x, origin[1] + y, origin[2] + z]);
                    if !enabled.contains(&state) {
                        continue;
                    }
                    let x = x as f32;
                    let y = y as f32;
                    let z = z as f32;
                    let lo = [
                        (x - OUTLINE_PAD).max(0.0),
                        (y - OUTLINE_PAD).max(0.0),
                        (z - OUTLINE_PAD).max(0.0),
                    ];
                    let hi = [
                        (x + 1.0 + OUTLINE_PAD).min(16.0),
                        (y + 1.0 + OUTLINE_PAD).min(16.0),
                        (z + 1.0 + OUTLINE_PAD).min(16.0),
                    ];
                    for &(cx, cz) in &[
                        (lo[0], lo[2]),
                        (hi[0], lo[2]),
                        (lo[0], hi[2]),
                        (hi[0], hi[2]),
                    ] {
                        ribbon(context, 1, 0, 2, lo[1], hi[1], cx, cz);
                        ribbon(context, 1, 2, 0, lo[1], hi[1], cz, cx);
                    }
                    for &yy in &[lo[1], hi[1]] {
                        for &zz in &[lo[2], hi[2]] {
                            ribbon(context, 0, 1, 2, lo[0], hi[0], yy, zz);
                            ribbon(context, 0, 2, 1, lo[0], hi[0], zz, yy);
                        }
                        for &xx in &[lo[0], hi[0]] {
                            ribbon(context, 2, 1, 0, lo[2], hi[2], yy, xx);
                            ribbon(context, 2, 0, 1, lo[2], hi[2], xx, yy);
                        }
                    }
                }
            }
        }
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _context: &RegistrationContext) {
        let mut ores = Vec::with_capacity(ORES.len());
        for (key, label, _) in ORES {
            ores.push(
                registrar
                    .register_setting(SettingSpec::toggle(*key, *label, true))
                    .ok(),
            );
        }
        let other_ores = registrar
            .register_setting(SettingSpec::toggle("other_ores", "Other / modded ores", true))
            .ok();
        let outlines = registrar
            .register_setting(SettingSpec::toggle("outlines", "Block outlines", true))
            .ok();
        let _ = SETTINGS.set(Settings {
            ores,
            other_ores,
            outlines,
        });
    }

    fn add_section_geometry(
        &self,
        _context: &RegistrationContext,
        event: &mut AddSectionGeometryEvent<'_>,
    ) {
        event.renderers.register(Arc::new(OreOutlines));
    }

    /// Reads the Options > Mods toggles once per tick and remeshes when one changed.
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        let Some(settings) = SETTINGS.get() else {
            return;
        };
        let mut mask = 0u32;
        for (i, key) in settings.ores.iter().enumerate() {
            if key.and_then(|k| host.setting_bool(k).ok()).unwrap_or(true) {
                mask |= 1 << i;
            }
        }
        let other = settings
            .other_ores
            .and_then(|k| host.setting_bool(k).ok())
            .unwrap_or(true);
        let outlines = settings
            .outlines
            .and_then(|k| host.setting_bool(k).ok())
            .unwrap_or(true);

        let mut enabled: Vec<BlockState> = Vec::new();
        for (i, (_, _, ids)) in ORES.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            for id in ids.iter().copied() {
                if let Some(state) = host.block_state_id(id) {
                    enabled.push(state);
                }
            }
        }

        let mask_changed = ORE_MASK.swap(mask, Ordering::Relaxed) != mask;
        let other_changed = OTHER_ORES.swap(other, Ordering::Relaxed) != other;
        let outline_changed = OUTLINE_ON.swap(outlines, Ordering::Relaxed) != outlines;
        let enabled_changed = match ENABLED.write() {
            Ok(mut guard) => {
                if *guard == enabled {
                    false
                } else {
                    *guard = enabled;
                    true
                }
            }
            Err(_) => false,
        };
        if (mask_changed || other_changed || outline_changed || enabled_changed)
            && XRAY_ON.load(Ordering::Relaxed)
            && host.playing()
        {
            host.refresh_render_visibility();
        }
    }

    /// X toggles X-Ray while in a world and remeshes the loaded sections.
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.action == KeyAction::Press && event.key == "key.keyboard.x" && host.playing() {
            let on = !XRAY_ON.load(Ordering::Relaxed);
            XRAY_ON.store(on, Ordering::Relaxed);
            host.refresh_render_visibility();
        }
    }

    /// While X-Ray is on, hide every cell of each chunk section that is not an enabled ore or air.
    fn section_visibility(
        &self,
        host: &dyn ClientHost,
        event: &mut SectionVisibilityEvent<'_>,
    ) -> Option<SectionVisibility> {
        if !XRAY_ON.load(Ordering::Relaxed) {
            return None;
        }
        let mask = ORE_MASK.load(Ordering::Relaxed);
        let other = OTHER_ORES.load(Ordering::Relaxed);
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
                    if is_kept(name, mask, other) {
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
