//! The mods folder (local, play branch only — not for `main`): each subfolder holding a `mod.rs` is a mod.
//! Folder presence IS the on/off switch — the build script writes the module list into OUT_DIR at compile
//! time, so moving a folder out of `src/mods/` (or dropping a new one in) needs no code change: the game
//! never compiles what's not here. The only permanent wiring is `mod mods;` + `.add_plugins(mods::ModsPlugin)`
//! in main.rs — delete `src/mods/` and those two lines and nothing remains.
//!
//! A mod's `mod.rs` exports:
//!   `pub fn register(app: &mut bevy::app::App)` — add its systems/resources/plugins (runs in ModsPlugin::build)
//!   `pub fn entry() -> Entry`                  — its row in the pause-menu MODS tab (empty fields = info only)
include!(concat!(env!("OUT_DIR"), "/mods_gen.rs"));

pub mod menu;

/// Adds every mod present in `src/mods/` — one app line in main.rs covers them all.
pub struct ModsPlugin;
impl bevy::prelude::Plugin for ModsPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        register_all(app);
    }
}

/// A mod's entry in the MODS pause-menu tab: its name and the fields its rows adjust live.
pub struct Entry {
    /// What the list row shows ("IV Dents").
    pub name: &'static str,
    /// The adjustable fields; an empty list still shows the mod (its rows are just "on").
    pub fields: &'static [Field],
}

/// What a row on a mod's screen is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An adjustable value (slider or toggle).
    Value,
    /// A heading ("— Advanced —"): drawn dim, skipped by the cursor, no value.
    Section,
    /// A feature not ported yet: the cursor can sit on it to read its line, it adjusts nothing,
    /// draws grey and its value column reads "Soon".
    Soon,
}

/// One field on a mod's menu screen: label, kind, a numeric range stepped by ←/→, a one-line what-it-does
/// shown over the live view while the row is selected, and the get/set hooks into the mod's own config (the mod
/// owns validation, clamping and persistence).
pub struct Field {
    pub label: &'static str,
    /// Plain-English line drawn over the right-hand view while this row is highlighted.
    pub desc: &'static str,
    pub kind: Kind,
    pub min: f32,
    pub max: f32,
    /// One ←/→ press moves the value by this much.
    pub step: f32,
    pub get: fn() -> f32,
    pub set: fn(f32),
}

impl Field {
    /// A yes/no row (`min`/`max`/`step` are 0/1/1 by definition).
    pub const fn toggle(label: &'static str, get: fn() -> f32, set: fn(f32)) -> Self {
        Self { label, desc: "", kind: Kind::Value, min: 0.0, max: 1.0, step: 1.0, get, set }
    }
    pub const fn slider(label: &'static str, min: f32, max: f32, step: f32, get: fn() -> f32, set: fn(f32)) -> Self {
        Self { label, desc: "", kind: Kind::Value, min, max, step, get, set }
    }
    /// The tooltip line for the right-hand view.
    pub const fn desc(mut self, d: &'static str) -> Self {
        self.desc = d;
        self
    }
    /// A section heading row ("Advanced"): drawn dim, never adjustable, skipped by the cursor.
    pub const fn section(label: &'static str) -> Self {
        Self { label, desc: "", kind: Kind::Section, min: 0.0, max: 0.0, step: 0.0, get: noop_get, set: noop_set }
    }
    /// A feature that isn't ported yet: greyed, its value column reads "Soon", the cursor can sit on it
    /// for its tooltip but no key changes it.
    pub const fn soon(label: &'static str, desc: &'static str) -> Self {
        Self { label, desc, kind: Kind::Soon, min: 0.0, max: 0.0, step: 0.0, get: noop_get, set: noop_set }
    }
    pub fn is_section(&self) -> bool {
        self.kind == Kind::Section
    }
    pub fn is_soon(&self) -> bool {
        self.kind == Kind::Soon
    }
    /// What the row's value column shows; toggles read Off/On, sections nothing, placeholders "Soon".
    pub fn display(&self) -> String {
        match self.kind {
            Kind::Section => return String::new(),
            Kind::Soon => return "Soon".into(),
            Kind::Value => {}
        }
        let v = (self.get)();
        if self.is_toggle() {
            if v >= 0.5 { "On".into() } else { "Off".into() }
        } else {
            format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }
    pub fn is_toggle(&self) -> bool {
        self.min == 0.0 && self.max == 1.0 && self.step == 1.0
    }
    /// One ←/→ press: step, clamp, store.
    pub fn adjust(&self, dir: f32) {
        (self.set)(((self.get)() + dir * self.step).clamp(self.min, self.max));
    }
}

fn noop_get() -> f32 {
    0.0
}
fn noop_set(_: f32) {}
