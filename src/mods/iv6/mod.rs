//! Project IV6 for the LSC4 viewer — a mod in `src/mods/`; the folder is the
//! toggle (see `src/mods/mod.rs`).
//!
//! The original is one ScriptHookDotNet suite that brings GTA 6's systems to
//! IV: the iFruit phone, the 3D VI HUD minimap, Gunplay cameras and wheel,
//! Character Switch, slung guns and trunks, WAiNK car theft, garages and the
//! street extras. Its C# scripts can't run here — each system needs a native
//! port — so this mod is the feature matrix: the MODS tab lists every part,
//! the ported ones adjust live, and the rest read "Soon" so we can see what
//! to bring over next.
//!
//! Ported so far (`config`'s switches gate each): `fuel` (VIFuel.cs — per-car
//! tanks, the gauge, stations), `sling` (VISling.cs — carried long guns on
//! his back) and `trunk` (VITrunk.cs — long guns stashed at a car's rear).

mod config;
mod fuel;
mod minimap;
mod sling;
mod trunk;

pub use config::{Iv6Config, CONFIG};

use bevy::prelude::*;
use std::time::Instant;

/// The mods contract (`src/mods/mod.rs`): systems registration — the ini poll
/// plus the ported systems (each gates itself on the config).
pub fn register(app: &mut App) {
    app.init_resource::<Lines>()
        .init_resource::<fuel::Fuel>()
        .init_resource::<sling::Slung>()
        .init_resource::<trunk::Trunk>()
        .init_resource::<minimap::Mini>()
        // Fuel and trunk run before the pad's controls update so the buttons
        // they take (X at a pump, the trunk's menu keys) never reach the game.
        .add_systems(PreUpdate, (fuel::tick, trunk::tick).before(crate::gamecontrols::update))
        .add_systems(Update, (poll_ini, sling::tick, minimap::tick));
}

/// The HUD text lines the IV6 systems draw (each `Some` once spawned). Fuel's
/// gauge is its own; the prompt is shared by the fuel fill line (while
/// driving) and the trunk's swap line (on foot) — never both at once.
#[derive(Resource, Default)]
pub struct Lines {
    /// The fuel gauge, bottom-right under the HUD's column.
    pub gauge: Option<Entity>,
    /// The one-line prompt (fill-up / trunk hints), pinned bottom centre.
    pub prompt: Option<Entity>,
    /// The floating menu rows (the open trunk's option list), at the anchor.
    pub ui: [Option<Entity>; 4],
}

/// A HUD line's bundle (hud.rs's `text_holder` shape, kept private there).
fn line_holder() -> impl Bundle {
    (Node { position_type: PositionType::Absolute, width: percent(100.0), height: percent(100.0), ..default() },
     crate::gamefont::GameString::new(b"", gta4_data::fonts::FontState::default(), 0.0, 0.0),
     crate::gamefont::Drawn::default(), Visibility::Hidden, Pickable::IGNORE)
}

/// Show `text` on HUD line `slot` (spawning it on first use) at `x`,`y`
/// (normalized screen place), `align` 0 left-at-x / 1 centred-at-x / 2 right-
/// ending-at-x, `tint` the [A,R,G,B] bytes (the FontState's colour word).
/// Mirrors hud.rs's `item_string` setup, minus the hud.dat row. The real
/// align meanings are the FontState's: 0 centres at x, 1 starts at x, 2 ends
/// at x — so a centred line rides the full wrap, not a box around zero.
pub(crate) fn draw_line(
    commands: &mut Commands, fonts: Option<&crate::gamefont::GameFonts>, slot: &mut Option<Entity>,
    text: &str, x: f32, y: f32, align: u32, tint: [u8; 4],
) {
    let Some(fonts) = fonts else { return };
    let mut st = gta4_data::fonts::FontState::reset_on(fonts.wide);
    st.proportional = true;
    st.set_font(0);
    st.underscores = false;
    st.set_edge(1.0, &fonts.fonts);
    let (mut x, mut wrap) = (x, [0.0f32, 1.0]);
    st.align = match align {
        1 => 0,
        2 => {
            wrap = [0.0, x];
            2
        }
        _ => 1,
    };
    if fonts.wide {
        // The hud.dat right-column squeeze (item_string's): the right third pulls in.
        let f = |v: f32| v * 0.75 + if x == 0.5 { 0.125 } else if x < 0.5 { 0.0 } else { 0.25 };
        wrap = [f(wrap[0]), f(wrap[1])];
        x = f(x);
    }
    st.wrap = wrap;
    st.set_scale_on(0.34, 0.42, fonts.wide);
    st.set_shadow_colour(0x3F00_0000);
    st.set_colour(u32::from_be_bytes(tint));
    let s = crate::gamefont::GameString::new(text.as_bytes(), st, x, y);
    match slot {
        Some(e) => {
            commands.entity(*e).insert((s, Visibility::Inherited));
        }
        None => {
            *slot = Some(commands.spawn(line_holder()).insert(s).id());
        }
    }
}

/// Hide HUD line `slot` (the entity stays, the text clears).
pub(crate) fn hide_line(commands: &mut Commands, slot: &mut Option<Entity>) {
    if let Some(e) = slot.take() {
        commands.entity(e).despawn();
    }
}

/// The mods contract: this mod's rows on the pause-menu MODS tab.
pub fn entry() -> crate::mods::Entry {
    crate::mods::Entry { name: "Project IV6", fields: &FIELDS }
}

/// A live config read.
fn cfg() -> Iv6Config {
    *CONFIG.read().unwrap_or_else(|e| e.into_inner())
}

/// Menu edits pending write-back to `iv6.ini` (the next `poll_ini` writes them).
static DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A live config write (menu fields go through here).
fn edit(f: impl FnOnce(&mut Iv6Config)) {
    let mut c = cfg();
    f(&mut c);
    *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = c;
    DIRTY.store(true, std::sync::atomic::Ordering::Relaxed);
}

use crate::mods::Field;

/// The IV6 feature matrix, grouped like the suite's parts. Everything not yet
/// ported is a `Field::soon` row: greyed, its value reads "Soon", and the
/// cursor can still sit on it to read what it does — the working list of what
/// the port still owes. As systems land their row swaps to a real field.
static FIELDS: &[Field] = &[
    Field::toggle("IV6 on/off", || cfg().enabled as u8 as f32, |v| edit(|c| c.enabled = v >= 0.5))
        .desc("Master switch for the whole suite — every system below is off while this is Off."),

    Field::section("— Phone —")
        .desc("The GTA 6 phone that replaces IV's own."),
    Field::soon("iFruit home + apps", "GTA 6's home screen: Messages, Contacts, Camera, Maps, BuckMe, WAiNK, RydeMe and more."),
    Field::soon("Phone in hand", "The phone model in his palm, thumb on the edge — first-person in cars, on-screen on bikes."),

    Field::section("— VI HUD —")
        .desc("GTA 6's heads-up display in IV's colours."),
    Field::toggle("Fuel", || cfg().fuel as u8 as f32, |v| edit(|c| c.fuel = v >= 0.5))
        .desc("Your car burns fuel — gauge on the HUD; stop at a gas station and hold E to fill up."),
    Field::slider("Tank drive time", 10.0, 120.0, 5.0, || cfg().fuel_minutes, |v| edit(|c| c.fuel_minutes = v))
        .desc("Minutes of driving a full tank lasts (idling burns a quarter of it)."),
    Field::slider("Full tank price", 0.0, 300.0, 10.0, || cfg().fuel_cost, |v| edit(|c| c.fuel_cost = v))
        .desc("Dollars a full tank costs at the pump."),
    Field::toggle("3D minimap", || cfg().minimap as u8 as f32, |v| edit(|c| c.minimap = v >= 0.5))
        .desc("GTA 6's slanted world map over the radar's slot — buildings stand up, the view turns with your heading."),
    Field::toggle("Minimap on foot", || cfg().minimap_foot as u8 as f32, |v| edit(|c| c.minimap_foot = v >= 0.5))
        .desc("Show the map on foot too — Off is GTA 6's way: only while wanted or with a waypoint set. Z peeks it."),
    Field::slider("Minimap zoom", 0.4, 2.5, 0.1, || cfg().minimap_zoom, |v| edit(|c| c.minimap_zoom = v))
        .desc("Extra zoom on the map's slanted view (hold Z on foot to see twice as far)."),
    Field::soon("Interior floor plans", "Walk inside a building and the map cuts to its real floor plan with its name."),
    Field::soon("Wanted intel stars", "Stars that show what the police have actually seen, not just the wanted level."),
    Field::soon("Money + bank HUD", "Cash and bank balance on the HUD with GTA 6 pop-ups."),
    Field::soon("Radio strip", "The station-name strip when the radio changes."),
    Field::soon("Binoculars", "B on foot raises zoom binoculars."),
    Field::soon("Skills + honor", "Driving, shooting and stamina skills plus an honor meter."),
    Field::soon("Wasted / Busted", "GTA 6's full-screen WASTED and BUSTED."),

    Field::section("— Gunplay —")
        .desc("GTA 6's shooting feel and weapon flow."),
    Field::soon("Aim + walk cameras", "GTA 6's aim camera and weighted on-foot camera."),
    Field::soon("Reticles + hit marks", "Dynamic reticles plus hit and kill markers."),
    Field::soon("Kill camera", "Slow-mo close-up on the last hit of a fight."),
    Field::soon("Focus slow-mo", "L3+R3 bullet-time that marks weak spots."),
    Field::soon("Weapon wheel", "The wheel with its items tab — snacks and drinks."),
    Field::soon("Shoulder switch", "Tap to swap which shoulder the camera sits on."),

    Field::section("— Characters —")
        .desc("GTA 5/6-style live protagonist switching."),
    Field::soon("Live switch", "Niko, Johnny and Luis on the switch wheel — needs a per-protagonist save model."),

    Field::section("— Carried + trunk —")
        .desc("What he carries and where the rest lives."),
    Field::toggle("Slung long guns", || cfg().carried as u8 as f32, |v| edit(|c| c.carried = v >= 0.5))
        .desc("The long guns he carries lie slung across his back while he walks; hidden in cars."),
    Field::toggle("Trunk loadout", || cfg().trunk as u8 as f32, |v| edit(|c| c.trunk = v >= 0.5))
        .desc("Stand at a car's rear and press V — your long guns swap with whatever its trunk holds."),

    Field::section("— Street —")
        .desc("The city systems: theft, storage, rides and people."),
    Field::soon("WAiNK car theft", "Break-ins, hotwiring, trackers, Pay 'n' Sprays, the chop shop, Exotic Exports."),
    Field::soon("Garages + RydeMe", "Owned garages that store cars; RydeMe rideshare pickups."),
    Field::soon("ATMs + bank", "ATMs around the city feeding a bank balance."),
    Field::soon("Greet / antagonize", "G and H on foot to talk to peds."),
    Field::soon("Traffic stops", "Police can pull you over while wanted."),

    Field::section("— Body + drive —")
        .desc("How he feels and how the chase cam rides."),
    Field::soon("Body: tired, meals, weight", "VI Body — sleep, meals and weight change him over days."),
    Field::soon("Weighted drive cam", "An inertia-weighted chase camera."),
];

/// First run writes the template, then the file is re-read whenever its
/// timestamp changes (same poll as ivdents).
fn poll_ini(mut watch: Local<Option<(std::path::PathBuf, std::time::SystemTime, Instant)>>) {
    if let Some((_, _, t)) = watch.as_ref() {
        if t.elapsed() < std::time::Duration::from_millis(500) {
            return;
        }
    }
    let path = watch.as_ref().map(|w| w.0.clone()).unwrap_or_else(config::ini_path);
    let mut mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    if watch.is_none() && mtime.is_none() && std::fs::write(&path, Iv6Config::template()).is_ok() {
        info!("iv6: wrote {}", path.display());
        mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    }
    let reload = match (watch.as_ref(), mtime) {
        (None, Some(_)) => true,
        (Some((_, old, _)), Some(m)) => m != *old,
        _ => false,
    };
    if reload {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let mut c = cfg();
                let n = c.load(&text);
                *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = c;
                info!("iv6: {} ({n} keys){}", path.display(), if c.enabled { "" } else { ", disabled" });
            }
            Err(e) => warn!("iv6: can't read {}: {e}", path.display()),
        }
        DIRTY.store(false, std::sync::atomic::Ordering::Relaxed);
    } else if DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed) {
        // Re-stat after the write (ivdents' poll_ini explains the flip-back bug this avoids).
        if std::fs::write(&path, cfg().to_ini()).is_ok() {
            mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).or(mtime);
            info!("iv6: {} written from the MODS tab", path.display());
        } else {
            warn!("iv6: can't write {}", path.display());
        }
    }
    *watch = Some((path, mtime.unwrap_or(std::time::SystemTime::UNIX_EPOCH), Instant::now()));
}
