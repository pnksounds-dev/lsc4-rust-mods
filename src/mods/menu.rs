//! The pause-menu MODS tab (local, play branch only): two screens appended to the game's own menu data —
//! `SCR_MODS`, a tab after GAME listing the mods in `src/mods/` (folder presence = compiled presence), and
//! `SCR_MOD`, the selected mod's live field rows rebuilt on entry. frontend.rs drives them through its
//! ordinary list code: A on a mod row jumps here, ←/→ steps the field's value (frontend calls
//! `Field::adjust`), B returns through the BACK row. Labels carry the `LSCM_` prefix `menu_text` strips —
//! the game's text table is untouched.
use crate::mods::{entries, Field};
use gta4_data::frontend::{Item, Menus, Names, Screen};

/// The screens' indices: appended past the game's own `SCREENS`.
pub const SCR_MODS: i32 = gta4_data::frontend::SCREENS as i32;
pub const SCR_MOD: i32 = SCR_MODS + 1;

/// Appends the two screens to `menus` (once) and names them in `names` (`menu=SCR_MODS` works).
pub fn install(menus: &mut Menus, names: &mut Names) {
    if menus.screens.len() != SCR_MODS as usize {
        return;
    }
    let (jump, end) = (names.value("MENUOPT_JUMP") as u8, menus.end);
    let mut items: Vec<Item> = entries()
        .iter()
        .map(|e| Item { action: jump, label: format!("LSCM_{}", e.name), value: SCR_MOD as u16, scaler: 0, display: 100 })
        .collect();
    items.push(Item { action: end, ..Default::default() });
    menus.screens.push(Screen { header: "LSC_MODS".into(), items });
    menus.screens.push(Screen { header: "LSC_MOD".into(), items: vec![Item { action: end, ..Default::default() }] });
    names.scr.insert("SCR_MODS".into(), SCR_MODS);
    names.scr.insert("SCR_MOD".into(), SCR_MOD);
}

/// Fills SCR_MOD's rows from mod `sel`'s fields (a row per field, then Back): called by `open_screen`.
pub fn open_detail(menus: &mut Menus, names: &Names, sel: usize) {
    let (adjust, back, end) = (names.value("MENUOPT_ADJUST") as u8, names.value("MENUOPT_BACK") as u8, menus.end);
    let mut items: Vec<Item> = entries()
        .get(sel)
        .map(|e| {
            e.fields
                .iter()
                .enumerate()
                .map(|(i, f)| Item {
                    action: adjust,
                    label: format!("LSCM_{}", f.label),
                    // A section row: u16::MAX marks it so the cursor passes it and nothing adjusts it.
                    value: if f.is_section() { u16::MAX } else { i as u16 },
                    scaler: 2,
                    display: if f.is_section() || f.is_toggle() { 0 } else { 101 },
                })
                .collect()
        })
        .unwrap_or_default();
    items.push(Item { action: back, label: "LSC_BACK".into(), value: SCR_MODS as u16, scaler: 0, display: 100 });
    items.push(Item { action: end, ..Default::default() });
    if let Some(s) = menus.screens.get_mut(SCR_MOD as usize) {
        s.items = items;
        s.header = entries().get(sel).map_or("LSC_MOD".into(), |e| format!("LSCM_{}", e.name));
    }
}

/// The field under `row` on the open detail screen, for adjust/value (BACK and past-the-end give `None`).
pub fn field(sel: usize, row: usize) -> Option<&'static Field> {
    entries().get(sel).and_then(|e| e.fields.get(row))
}

/// The picked mod's name, for the heading over the live view.
pub fn name(sel: usize) -> &'static str {
    entries().get(sel).map_or("", |e| e.name)
}

/// Text for the labels the game table has no key for: the `LSCM_` prefix holds the text itself; the rest
/// are the tab and row names.
pub fn menu_text<'a>(key: &'a str) -> Option<&'a str> {
    if let Some(t) = key.strip_prefix("LSCM_") {
        return Some(t);
    }
    Some(match key {
        "LSC_MODS" => "Mods",
        "LSC_BACK" => "Back",
        _ => return None,
    })
}
