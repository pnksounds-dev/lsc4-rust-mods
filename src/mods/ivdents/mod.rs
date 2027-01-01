//! PNK-IVDents (LocalDentIV 1.2.3 tuning layer) for the LSC4 viewer — a mod in
//! `src/mods/`; the folder is the toggle (see `src/mods/mod.rs`).
//!
//! The viewer already runs the game's own dent system (`gta4_data::deformation`,
//! the 822855E8 dent map, applied to the body meshes each frame). That native
//! stamp always runs untouched — `Enabled = 0` is bit-for-bit vanilla. An
//! accepted hit adds a second, tuned stamp on top, the same way the ASI layered
//! its panel bend over the game's own deformation: hit filtering (grazing /
//! tangential / soft-hit rejection), burst coalescing, per-panel bend budgets
//! in millimetres, rear gain, damage scaling, test-bend keys and the hood
//! retention load — all driven by `ivdents.ini` beside the exe or the MODS tab.

mod config;

pub use config::{IvDentsConfig, CONFIG};

use bevy::prelude::*;
use std::time::Instant;

/// Per-car bend state (the ASI's `LDCarState`, reduced to what the port uses).
/// `Car` owns one; created and reset by the viewer.
#[derive(Default)]
pub struct CarDents {
    /// Accumulated bend per panel (0 = front/bonnet, 1 = rear/boot), mm.
    mm: [f32; 2],
    /// Burst coalescing: strongest request in the window and when it started.
    burst: [(f32, Option<Instant>); 2],
    /// Hood retention load (front bend total, capped), mm.
    bonnet_load: f32,
    /// A severe frontal hit (strength >= severe_strength) within this instant.
    severe_since: Option<Instant>,
}

/// The ASI's hit record (`r[8]`): impulse, radius and direction, car-local.
/// Ours is built in `gate` from `Car::crash`'s model-space impulse `j` at `q`
/// — the merged contact total, so strengths land in the ASI's 0.2..1.5 band
/// (the deformation internals saturate at the same 1.5).
///
/// Returns the multiplier on `mult` for the mod's own `Deformation::impact`,
/// or `None` when this hit adds no bend — including when the mod is off, so
/// `Enabled = 0` leaves exactly the native stamp.
pub fn gate(st: &mut CarDents, j: Vec3, q: Vec3, mass: f32, mult: f32, bound_radius: f32) -> Option<f32> {
    let cfg = cfg();
    if !cfg.enabled {
        return None;
    }
    if !j.is_finite() || !q.is_finite() || mass <= 0.0 || mult <= 0.0 {
        return None;
    }
    // The dent system's axis weights (deformation.rs): sideways .1, forward
    // .08 (front hits push back: j.y < 0) or .06, up .1 or .12.
    let w = Vec3::new(0.10, if j.y >= 0.0 { 0.08 } else { 0.06 }, if j.z >= 0.0 { 0.10 } else { 0.12 });
    let jw = j * w * (mult / mass);
    let strength = jw.length();
    let norm = j.length();
    if norm <= 0.0 || strength <= 0.0 {
        return None;
    }
    let dir = j / norm;
    // Filters (ld_accept_collision_at_location): soft hits, hits not along the
    // car's front/back axis, and tangential scrapes never bend.
    if strength > cfg.strength_max || strength < cfg.impact_min_strength {
        return None;
    }
    if dir.y.abs() < cfg.impact_side_axis {
        return None;
    }
    if jw.y.abs() < cfg.impact_min_longitudinal || jw.y.abs() < strength * cfg.tangential_ratio {
        return None;
    }
    // Hit radius like the queue record's: min(.5, m * .3), bounded.
    if (strength * 0.3).min(0.5) > cfg.radius_max {
        return None;
    }
    let panel = usize::from(q.y <= 0.0); // front half = bonnet, rear = boot
    let mut requested = cfg.bend_hit_cap.min(cfg.bend_per_strength * (strength - cfg.impact_min_strength))
        * 1000.0 * cfg.damage_scale;
    if panel == 1 {
        requested *= cfg.rear_gain_percent / 100.0;
    }
    if requested < 1.0 {
        return None;
    }
    // A short contact burst contributes its strongest event, not a sum.
    let now = Instant::now();
    let burst = &mut st.burst[panel];
    if burst.1.is_none_or(|t| now.duration_since(t).as_millis() as f32 >= cfg.burst_window_ms) {
        *burst = (0.0, Some(now));
    }
    let add = (requested - burst.0).max(0.0);
    if add <= 0.0 {
        return None;
    }
    burst.0 = requested;
    if panel == 0 && strength >= cfg.severe_strength {
        st.severe_since = Some(now);
    }
    let cap = if panel == 0 { cfg.cap_front_mm } else { cfg.cap_rear_mm };
    let allowed = add.min((cap - st.mm[panel]).max(0.0));
    if allowed <= 0.0 {
        return None;
    }
    st.mm[panel] += allowed;
    if panel == 0 {
        st.bonnet_load = (st.bonnet_load + allowed).min(cfg.bonnet_load_cap_mm);
    }
    // Millimetres of depth -> the dent magnitude that produces it: displacement
    // at p is texel * .5 * min(|p|/radius, 1) and the stamp's f(m) is m for
    // m <= .5 else m/2 + .25 (cap 1.5). Invert for the m this hit needs.
    let edge = (q.length() / bound_radius).clamp(0.1, 1.0);
    let f = (2.0 * allowed / 1000.0 / edge).min(1.5);
    let m_target = if f <= 0.5 { f } else { 2.0 * f - 0.5 };
    Some(m_target / strength)
}

/// Impulse for the F8/F9 test bends: enough that the stamp's depth lands near
/// `depth` metres at the panel edge (inverse of the mapping in `gate`).
pub fn test_impulse(front: bool, depth: f32, mass: f32, mult: f32) -> (Vec3, Vec3) {
    let f = (2.0 * depth).clamp(0.05, 1.5);
    let m = if f <= 0.5 { f } else { 2.0 * f - 0.5 };
    // y-axis weight: back-pushed (front) .06, forward-pushed (rear) .08.
    let w = if front { 0.06 } else { 0.08 };
    let impulse = Vec3::new(0.0, if front { -1.0 } else { 1.0 } * m * mass / (w * mult), 0.0);
    (impulse, Vec3::new(0.0, if front { 1.0 } else { -1.0 }, 0.0))
}

/// The ASI's hood retention: the bonnet latch holds while its accumulated
/// bend load is under `latch_budget_mm`, unless a severe frontal hit within
/// the last second tore the latch (retention.h's `latch_budget_mm` + severe
/// flag; the wind's post-release delay is the game's own hinge physics).
pub fn latch_held(st: &CarDents) -> bool {
    let cfg = cfg();
    if !cfg.enabled {
        return false;
    }
    st.bonnet_load < cfg.latch_budget_mm
        && st.severe_since.is_none_or(|t| t.elapsed().as_secs_f32() > 1.0)
}

/// The mods contract (`src/mods/mod.rs`): systems registration.
pub fn register(app: &mut App) {
    app.add_systems(Update, (poll_ini, keys));
}

/// The mods contract: this mod's rows on the pause-menu MODS tab.
pub fn entry() -> crate::mods::Entry {
    crate::mods::Entry { name: "IV Dents", fields: &FIELDS }
}

/// A live config read.
fn cfg() -> IvDentsConfig {
    *CONFIG.read().unwrap_or_else(|e| e.into_inner())
}

/// Menu edits pending write-back to `ivdents.ini` (the next `poll_ini` writes
/// them; a file save still wins on the next reload).
static DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A live config write (menu fields go through here; sanitize like `load`).
fn edit(f: impl FnOnce(&mut IvDentsConfig)) {
    let mut c = cfg();
    f(&mut c);
    c.sanitize();
    *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = c;
    DIRTY.store(true, std::sync::atomic::Ordering::Relaxed);
}

use crate::mods::Field;
macro_rules! num {
    ($label:literal, $min:expr, $max:expr, $step:expr, $desc:literal, $f:ident) => {
        Field::slider($label, $min, $max, $step, || cfg().$f, |v| edit(|c| c.$f = v)).desc($desc)
    };
}

/// Every INI key as a menu row: the handful most players want first (plain-English names), then an
/// ADVANCED divider over the fine-tuning rows. Preset applies its anchors, like `load` does.
static FIELDS: &[Field] = &[
    Field::toggle("Dents on/off", || cfg().enabled as u8 as f32, |v| edit(|c| c.enabled = v >= 0.5))
        .desc("Master switch for the whole mod — Off is stock GTA IV denting."),
    Field::slider("Preset", 0.0, 10.0, 1.0, || cfg().preset as f32, |v| edit(|c| { c.preset = v as u32; c.apply_preset(); }))
        .desc("Ready-made tuning: 1 = stock feel up to 10 = maximum carnage."),
    num!("Dent strength", 0.0, 20.0, 0.1, "Multiplies how deep every crash pushes the panels.", damage_scale),
    num!("Max bonnet dent", 10.0, 2000.0, 10.0, "How dented the bonnet can get, millimetres, before new hits add nothing.", cap_front_mm),
    num!("Max boot dent", 10.0, 2000.0, 10.0, "How dented the boot lid can get, millimetres, before new hits add nothing.", cap_rear_mm),
    num!("Rear dent bonus", 0.0, 500.0, 5.0, "Rear hits bend this percent more than the same hit up front.", rear_gain_percent),
    num!("Hood holds under", 0.0, 2000.0, 10.0, "The bonnet stays latched while its bend, millimetres, is under this.", latch_budget_mm),
    Field::section("— Advanced —")
        .desc("Fine-tuning: which hits count, how they shape the dent, latch and bumper limits."),
    num!("Gentlest hit", 0.0, 1.5, 0.02, "Crashes softer than this leave the panels untouched.", impact_min_strength),
    num!("Head-on force", 0.0, 1.5, 0.02, "How much of a hit must run along the car; lower allows glancing blows.", impact_min_longitudinal),
    num!("Front/rear only", 0.0, 2.0, 0.05, "Hits must come from ahead or behind — side-on hits are ignored.", impact_side_axis),
    num!("Scrape rejection", 0.0, 1.0, 0.05, "Higher ignores more brushing and scraping along the bodywork.", tangential_ratio),
    num!("Depth per hit", 0.01, 3.0, 0.02, "How much metal a hit pushes in for its strength.", bend_per_strength),
    num!("Deepest one dent", 0.005, 1.0, 0.005, "The most one impact can push a panel in, metres.", bend_hit_cap),
    num!("Scrape grouping", 30.0, 5000.0, 10.0, "Contacts this many milliseconds apart count as one bigger hit.", burst_window_ms),
    num!("Hardest valid hit", 0.3, 8.0, 0.1, "Hits above this are treated as glitches and ignored.", strength_max),
    num!("Widest dent area", 0.05, 2.0, 0.01, "Caps how broad an area one hit can bend.", radius_max),
    num!("Latch-break hit", 0.2, 8.0, 0.1, "A front hit this hard tears the bonnet latch.", severe_strength),
    num!("Bonnet strain cap", 100.0, 20000.0, 100.0, "The most bend, millimetres, the hood tracks toward latch damage.", bonnet_load_cap_mm),
    num!("Bumper drop force", 0.05, 8.0, 0.05, "How hard a hit must be before a bumper can drop.", bumper_load_threshold),
    num!("Hood fly-off wait", 0.0, 30000.0, 100.0, "Milliseconds after the latch fails before wind can tear the hood.", wind_delay_ms),
    num!("F8 test dent", 0.0, 1.0, 0.01, "Depth of the bonnet test dent the F8 key stamps, metres.", test_bonnet),
    num!("F9 test dent", 0.0, 1.0, 0.01, "Depth of the boot test dent the F9 key stamps, metres.", test_boot),
];

/// First run writes the template, then the file is re-read whenever its
/// timestamp changes (the ASI's observer-thread poll).
fn poll_ini(mut watch: Local<Option<(std::path::PathBuf, std::time::SystemTime, Instant)>>) {
    if let Some((_, _, t)) = watch.as_ref() {
        if t.elapsed() < std::time::Duration::from_millis(500) {
            return;
        }
    }
    let path = watch.as_ref().map(|w| w.0.clone()).unwrap_or_else(config::ini_path);
    let mut mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    if watch.is_none() && mtime.is_none() && std::fs::write(&path, IvDentsConfig::template()).is_ok() {
        info!("ivdents: wrote {}", path.display());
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
                let mut cfg = *CONFIG.read().unwrap_or_else(|e| e.into_inner());
                let n = cfg.load(&text);
                *CONFIG.write().unwrap_or_else(|e| e.into_inner()) = cfg;
                info!("ivdents: {} ({n} keys){}", path.display(), if cfg.enabled { "" } else { ", disabled" });
            }
            Err(e) => warn!("ivdents: can't read {}: {e}", path.display()),
        }
        DIRTY.store(false, std::sync::atomic::Ordering::Relaxed);
    } else if DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed) {
        // MODS tab edits persist: the file gets the live values next poll. Re-stat after the write or the
        // next poll reads our own write as an external change and reloads over the pending edit (values
        // would visibly flip back to the file's while tuning).
        if std::fs::write(&path, cfg().to_ini()).is_ok() {
            mtime = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()).or(mtime);
            info!("ivdents: {} written from the MODS tab", path.display());
        } else {
            warn!("ivdents: can't write {}", path.display());
        }
    }
    *watch = Some((path, mtime.unwrap_or(std::time::SystemTime::UNIX_EPOCH), Instant::now()));
}

/// F8 / F9 test bends and F10 reset on the player's car (the ASI's poll of
/// the same keys; they do nothing while the feature is off).
fn keys(keys: Res<ButtonInput<KeyCode>>, mut cars: Query<&mut crate::vehicle::Car>) {
    let (f8, f9, f10) = (keys.just_pressed(KeyCode::F8), keys.just_pressed(KeyCode::F9), keys.just_pressed(KeyCode::F10));
    if !(f8 || f9 || f10) {
        return;
    }
    let c = cfg();
    if !c.enabled {
        return;
    }
    for mut car in cars.iter_mut().filter(|c| c.player) {
        if f10 {
            car.ivdents_reset();
        } else {
            if f8 {
                car.ivdents_test(true, c.test_bonnet);
            }
            if f9 {
                car.ivdents_test(false, c.test_boot);
            }
        }
    }
}
