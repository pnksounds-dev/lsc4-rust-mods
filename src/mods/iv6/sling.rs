//! Carried guns on show — a first port of Project IV6's `VISling.cs`: the SMG
//! he carries lies on his right thigh and the rifle lies across his back,
//! while he's on foot. Every other weapon stays hidden, and they all hide
//! while he drives (the original's `HideInCars`).
//!
//! Simplifications vs the original: no outfit-measured back surface (fixed
//! offsets instead — `BackSurface`/`Gap` from its ini don't apply), no straps
//! or sway, no per-gun relief and no stacked rows. The places live in ped
//! space (X right, Y front, Z up) and are worth an in-game tuning pass.

use bevy::prelude::*;
use std::collections::HashMap;

use crate::{player::Player, vehicle::Driving, weapons::Arsenal};

use super::cfg;

/// His spine1 bone's tag (player.rs: "his spine (0x4B2)") and right thigh's
/// (`R_THIGH` in actiontable.rs) — the anchors the guns hang off so they move
/// with his torso and leg.
const SPINE: u16 = 0x4B2;
const THIGH: u16 = 0x1A7;

/// Where each showing slot hangs: the SMG slot on the right thigh, the RIFLE
/// slot across his back. The offsets are authored in ped space (+X his right,
/// +Y his front, +Z up); `muzzle`/`top` are the gun model's muzzle (+X) and
/// top (+Z) directions in that space.
struct Place {
    slot: &'static str,
    bone: u16,
    pos: Vec3,
    muzzle: Vec3,
    top: Vec3,
}

const PLACES: [Place; 2] = [
    // The SMG hangs muzzle-down on the outside of his right thigh.
    Place { slot: "SMG", bone: THIGH, pos: Vec3::new(0.16, 0.02, 0.52),
            muzzle: Vec3::new(0.0, 0.25, -0.97), top: Vec3::new(1.0, 0.0, 0.2) },
    // The rifle lies flat over his shoulder blades (VISling's `HeavyPlace` 3),
    // muzzle up over his left shoulder.
    Place { slot: "RIFLE", bone: SPINE, pos: Vec3::new(0.04, -0.17, 0.45),
            muzzle: Vec3::new(-0.45, 0.0, 0.89), top: Vec3::new(0.0, -0.92, 0.39) },
];

#[derive(Resource, Default)]
pub struct Slung {
    /// The slung model entity per gun index (a child of its place's bone).
    on: HashMap<usize, Entity>,
}

/// Reconcile the slung set with the arsenal: despawn guns dropped or now in
/// hand, spawn new carriers. Hidden while driving or the feature's off.
pub fn tick(
    mut commands: Commands,
    mut state: ResMut<Slung>,
    arsenal: Option<Res<Arsenal>>,
    players: Query<(&Player, &GlobalTransform)>,
    globals: Query<&GlobalTransform>,
    driving: Res<Driving>,
) {
    let c = cfg();
    let show = c.enabled && c.carried && !driving.0;
    let Some(a) = arsenal else { return };
    let clear = |commands: &mut Commands, state: &mut Slung| {
        for (_, e) in state.on.drain() {
            commands.entity(e).despawn();
        }
    };
    if !show {
        clear(&mut commands, &mut state);
        return;
    }
    let Some((p, root)) = players.iter().next() else { return };

    // The guns that should show: one per place, carried with ammo and not in hand.
    let mut want = vec![];
    for pl in &PLACES {
        if let Some(i) = (0..a.guns.len()).find(|&i| {
            i != a.pick && a.guns[i].slot.as_str() == pl.slot && a.clip[i] + a.spare[i] > 0 && a.guns[i].model.is_some()
        }) {
            want.push((pl, i));
        }
    }
    state.on.retain(|i, e| {
        let keep = want.iter().any(|(_, j)| j == i);
        if !keep {
            commands.entity(*e).despawn();
        }
        keep
    });
    for (pl, i) in want {
        if state.on.contains_key(&i) {
            continue;
        }
        let Some(bone) = p.tagged.iter().find(|t| t.0 == pl.bone).map(|t| t.1) else { continue };
        let Some(bone_g) = globals.get(bone).ok().copied() else { continue };
        let at = sling_transform(root.to_matrix(), bone_g.to_matrix(), pl);
        if let Some(e) = a.spawn_slung(&mut commands, a.guns[i].model.as_deref().unwrap_or_default(), bone, at) {
            state.on.insert(i, e);
        }
    }
}

/// A slung gun's transform in its bone's space. The place's offsets are
/// authored in ped space (+X his right, +Y his front, +Z up) and brought into
/// the bone's frame through its global transform at spawn — so they read like
/// the original's measurements, not bone-local guesses.
fn sling_transform(root: Mat4, bone: Mat4, place: &Place) -> Transform {
    // The gun model's frame (VISling.guns): +X the muzzle, +Y its left, +Z its top.
    let muzzle = place.muzzle.normalize();
    let mut top = place.top.normalize();
    let left = top.cross(muzzle).normalize();
    top = muzzle.cross(left).normalize();
    let want = Mat4::from_cols(muzzle.extend(0.0), left.extend(0.0), top.extend(0.0), place.pos.extend(1.0));
    Transform::from_matrix(bone.inverse() * root * want)
}
