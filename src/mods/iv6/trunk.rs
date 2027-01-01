//! Long guns in the car's trunk — a first port of Project IV6's `VITrunk.cs`.
//! On foot at a car's rear, the pad's A (Cross on a PlayStation pad; V on the
//! keyboard) opens the trunk: a small menu floats at the lid offering
//! Store weapons, Change outfit — the original's wardrobe row, sitting greyed
//! until the player has an outfit — and Close. The stash swap keeps the guns'
//! ammo; pistols, melee and thrown stay on you.
//!
//! Runs in PreUpdate before `gamecontrols::update` so the pad bits the menu
//! consumes are cleared off the merged pad — the game never sees its A (jump)
//! or D-pad presses while the trunk is open.
//!
//! Simplifications vs the original: no automatic carry limit (its LongGuns=2
//! overflow into the car you drive), no real outfit choice, the rear reach is
//! a fixed distance behind the car's centre rather than its real boot door,
//! and the menu is plain HUD text anchored to the trunk's screen position,
//! not a 3D lid/card.

use bevy::prelude::*;
use std::collections::HashMap;

use crate::{frontend::Frontend, gamefont::GameFonts, vehicle::{Car, Driving}, weapons::Arsenal, Walking};

use super::{cfg, draw_line, hide_line, Lines};

/// The slots the trunk holds (the same long-gun set the sling draws).
const LONG: &[&str] = &["SHOTGUN", "SMG", "RIFLE", "SNIPER", "HEAVY"];
/// How far behind the car's centre its rear is read at (a normal car's
/// half-length is ~2.2 m; a little extra covers vans).
const REAR: f32 = 2.4;
/// How close to the rear you must stand for the interact button.
const REACH: f32 = 2.6;
/// The pad's menu buttons: A opens and picks, B closes, the D-pad moves the
/// highlight. (Keyboard stands-ins: V, Enter and the arrows.)
const PAD_A: u32 = 0x40;
const PAD_B: u32 = 0x20;
const PAD_UP: u32 = 0x1000;
const PAD_DOWN: u32 = 0x4000;
const MENU_BITS: u32 = PAD_A | PAD_B | PAD_UP | PAD_DOWN;

#[derive(Resource, Default)]
pub struct Trunk {
    /// Each car's stash: the guns put away, as (gun index, its ammo) pairs.
    stash: HashMap<Entity, Vec<(usize, u32)>>,
    /// The open trunk: its car and the lit row.
    open: Option<(Entity, usize)>,
    /// Last frame's menu button bits, so each press edges once.
    pad_was: u32,
}

/// The trunk menu: at a rear, A opens; inside, the D-pad moves and A picks
/// (V/arrows/Enter on the keyboard). The used pad bits are cleared before the
/// controls update maps them, so the menu doesn't leak into the game.
pub fn tick(
    mut commands: Commands,
    mut state: ResMut<Trunk>,
    mut lines: ResMut<Lines>,
    mut arsenal: Option<ResMut<Arsenal>>,
    walking: Res<Walking>,
    cars: Query<(Entity, &Car)>,
    cam: Query<(&Camera, &GlobalTransform), With<crate::MainCamera>>,
    driving: Res<Driving>,
    keys: Res<ButtonInput<KeyCode>>,
    mut gc: ResMut<crate::gamecontrols::GameControls>,
    fonts: Option<Res<GameFonts>>,
    fe: Option<Res<Frontend>>,
) {
    let c = cfg();
    let buttons = gc.input.pads[0].buttons;
    let edge = |bit: u32| buttons & bit != 0 && state.pad_was & bit == 0;
    let keys = crate::gamecontrols::gate(&keys);
    let open_edge = edge(PAD_A) || keys.just_pressed(KeyCode::KeyV);
    let sel_edge = edge(PAD_A) || keys.just_pressed(KeyCode::Enter);
    let close_edge = edge(PAD_B);
    let up_edge = edge(PAD_UP) || keys.just_pressed(KeyCode::ArrowUp);
    let down_edge = edge(PAD_DOWN) || keys.just_pressed(KeyCode::ArrowDown);
    state.pad_was = buttons & MENU_BITS;

    let menu = fe.as_deref().is_some_and(|fe| fe.open);
    if !c.enabled || !c.trunk || driving.0 || menu {
        state.open = None;
        hide_line(&mut commands, &mut lines.prompt);
        for row in &mut lines.ui {
            hide_line(&mut commands, row);
        }
        return;
    }

    // The nearest car's rear within reach of where he stands.
    let near = walking.0.as_ref().and_then(|w| {
        cars.iter()
            .filter_map(|(e, car)| {
                let d = w.feet.distance(car.pos - car.rot * Vec3::Y * REAR);
                (d < REACH).then_some((e, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| e)
    });

    if let Some((e, mut pick)) = state.open {
        // The open trunk — held while he's still at its rear.
        let rear = cars.get(e).ok().map(|(_, car)| car.pos - car.rot * Vec3::Y * REAR);
        let in_reach = walking.0.as_ref().zip(rear).is_some_and(|(w, r)| w.feet.distance(r) < REACH + 1.0);
        if !in_reach {
            state.open = None;
        } else {
            let a = arsenal.as_deref();
            let carried = a.map_or(0, |a| {
                (0..a.guns.len()).filter(|&i| LONG.contains(&a.guns[i].slot.as_str()) && a.clip[i] + a.spare[i] > 0).count()
            });
            let stowed = state.stash.get(&e).map_or(0, |s| s.len());
            // The three rows: the swap (labelled by which way the guns go), the
            // wardrobe row the original gates on an owned outfit, and close.
            let swap = match (carried, stowed) {
                (0, 0) => "Trunk is empty".to_string(),
                (n, 0) => format!("Store {n} long gun{}", if n == 1 { "" } else { "s" }),
                (0, n) => format!("Take {n} long gun{}", if n == 1 { "" } else { "s" }),
                (n, m) => format!("Swap — take {m}, store {n}"),
            };
            let rows: [(String, bool); 3] = [
                (swap, carried + stowed > 0),
                ("Change outfit (must have one unlocked)".to_string(), false),
                ("Close".to_string(), true),
            ];
            if up_edge {
                pick = (pick + rows.len() - 1) % rows.len();
            }
            if down_edge {
                pick = (pick + 1) % rows.len();
            }
            state.open = Some((e, pick));
            gc.input.pads[0].buttons &= !MENU_BITS;
            if sel_edge && rows[pick].1 {
                match pick {
                    0 => {
                        if let Some(a) = arsenal.as_deref_mut() {
                            let stash = state.stash.entry(e).or_default();
                            // Yours in first, theirs back out: a swap, so the
                            // same row both stores and retrieves.
                            let carried: Vec<(usize, u32)> = (0..a.guns.len())
                                .filter(|&i| LONG.contains(&a.guns[i].slot.as_str()) && a.clip[i] + a.spare[i] > 0)
                                .map(|i| (i, a.clip[i] + a.spare[i]))
                                .collect();
                            for (gi, n) in carried {
                                stash.push((gi, n));
                                a.remove(Some(gi));
                            }
                            let stored: Vec<(usize, u32)> = stash.drain(..).collect();
                            for (gi, n) in stored {
                                crate::pickups::give(a, gi, n);
                            }
                        }
                    }
                    2 => state.open = None,
                    _ => {}
                }
            }
            if close_edge {
                state.open = None;
            }
            // The rows float at the trunk lid on screen.
            let Ok((cam, cam_g)) = cam.single() else { return };
            let at = rear.unwrap() + Vec3::new(0.0, 0.0, 1.1);
            if let Ok(px) = cam.world_to_viewport(cam_g, at) {
                if let Some(size) = cam.logical_viewport_size() {
                    let (x, mut y) = (px.x / size.x, px.y / size.y);
                    let x = x.clamp(0.15, 0.85);
                    y = (y - 0.09).clamp(0.05, 0.80);
                    for (i, (label, on)) in rows.iter().enumerate() {
                        let (mark, tint) = if i == pick { ("> ", [0xFF, 0xFF, 0xC8, 0x46]) } else { ("  ", [0xFF; 4]) };
                        let tint = if *on { tint } else { [0xFF, 0x90, 0x90, 0x90] };
                        draw_line(&mut commands, fonts.as_deref(), &mut lines.ui[i], &format!("{mark}{label}"), x, y, 1, tint);
                        y += 0.042;
                    }
                }
            } else {
                for row in &mut lines.ui {
                    hide_line(&mut commands, row);
                }
            }
            draw_line(&mut commands, fonts.as_deref(), &mut lines.prompt,
                      "D-pad / arrows — pick    A / Enter — use    B — close", 0.5, 0.92, 1, [0xFF; 4]);
            return;
        }
    }

    for row in &mut lines.ui {
        hide_line(&mut commands, row);
    }
    if let Some(e) = near {
        let stowed = state.stash.get(&e).map_or(0, |s| s.len());
        draw_line(&mut commands, fonts.as_deref(), &mut lines.prompt,
                  &format!("A — open the trunk ({stowed} stored)"), 0.5, 0.92, 1, [0xFF; 4]);
        if open_edge {
            state.open = Some((e, 0));
            gc.input.pads[0].buttons &= !PAD_A;
        }
    } else {
        hide_line(&mut commands, &mut lines.prompt);
    }
}
