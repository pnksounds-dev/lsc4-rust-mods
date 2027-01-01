//! Per-car fuel — the port of Project IV6's `VIFuel.cs`. Every car the player
//! takes gets a tank (0..1; a found car has at least 35%), driving drains it
//! (45 real minutes a tank, idling a quarter of that rate), an empty tank
//! stalls the engine, and stopping at a gas station and holding the interact
//! button (E on the keyboard, the pad's X) fills it
//! while the pump charges. Its numbers — the rates, the fill time, the price —
//! and the station list are the original's.
//!
//! Not ported from the original: the on-foot nozzle prop, the blips (they need
//! VI Minimap's map), the mission hold, the per-prop pump check (the station
//! middles stand in for the pumps) and boats/helis being exempt.

use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::{frontend::Frontend, gamefont::GameFonts, money::Cash, vehicle::{Car, Driving}};

use super::{cfg, draw_line, hide_line, Lines};

/// The gas stations' middles, x/y/z — VIFuel.cs's STATIONS (Terroil, RON and
/// Globe Oil), the same table GTAMEN00's fuel used.
const STATIONS: [[f32; 3]; 12] = [
    [108.61, 1136.13, 13.80], [-1312.78, 1735.26, 26.90], [-1390.74, 29.49, 6.11],
    [-434.83, -19.16, 9.20], [-479.82, -209.48, 7.00], [1454.15, 1711.66, 15.89],
    [1771.47, 837.28, 15.63], [1124.02, 329.54, 28.85], [1129.32, -359.83, 17.98],
    [774.12, 195.45, 5.18], [1331.34, 899.72, 12.87], [-1316.57, 273.35, 9.78],
];

/// A stopped car within this of a station middle can fill up (VIFuel checks
/// the BM_gaspump props within 6 m of the car; the centre stands in for them).
const STATION_RANGE: f32 = 25.0;
/// A car you find has at least this much fuel (VIFuel's FoundCarMinimum).
const FOUND_MIN: f32 = 0.35;
/// Under this the tank counts as empty (VIFuel's 0.0005).
const EMPTY: f32 = 0.0005;
/// Holding E this long fills the tank (VIFuel's SecondsPerTank).
const FILL_SECONDS: f32 = 20.0;
/// The idle burn's share of the driving rate (VIFuel's IdleShare).
const IDLE_SHARE: f32 = 0.25;
/// "Stopped" for the pump check and the driving rate (VIFuel's speed < 1.5).
const STILL: f32 = 1.5;

#[derive(Resource, Default)]
pub struct Fuel {
    /// Each car's tank (0..1), first seen at FOUND_MIN..full.
    tanks: HashMap<Entity, f32>,
    /// Cars whose engine this holds off (empty tank or mid-fill): re-asserted
    /// each tick so the drive code's own crank doesn't restart them; released
    /// when the tank has fuel again (VIFuel's `engineOffBy`).
    held_off: HashSet<Entity>,
    /// Fractional dollars owed the pump (VIFuel's payOwed — whole dollars come
    /// off `Cash` as they add up).
    owed: f32,
}

/// The driver's tank this frame: burn, the empty stall, the pump fill, and its
/// HUD gauge and prompt lines.
pub fn tick(
    mut commands: Commands,
    time: Res<Time>,
    fonts: Option<Res<GameFonts>>,
    mut state: ResMut<Fuel>,
    mut lines: ResMut<Lines>,
    mut cars: Query<(Entity, &mut Car)>,
    driving: Res<Driving>,
    mut cash: Option<ResMut<Cash>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut gc: ResMut<crate::gamecontrols::GameControls>,
    fe: Option<Res<Frontend>>,
) {
    let c = cfg();
    let menu = fe.as_deref().is_some_and(|fe| fe.open);
    if !c.enabled || !c.fuel || menu {
        if lines.gauge.is_some() {
            hide_line(&mut commands, &mut lines.gauge);
            hide_line(&mut commands, &mut lines.prompt);
        }
        return;
    }
    let Some((e, mut car)) = cars.iter_mut().find(|(_, car)| car.player && driving.0) else {
        hide_line(&mut commands, &mut lines.gauge);
        return;
    };
    let mut tank = *state.tanks.entry(e).or_insert_with(|| crate::rand().float_in_range(FOUND_MIN, 1.0));
    let dt = time.delta_secs().min(0.1);
    let speed = car.speed;
    let mut prompt: Option<String> = None;

    // The burn — VIFuel drains only while the player drives, at the drive rate
    // over ~1.5 m/s and a quarter of it idling.
    if tank > EMPTY {
        let share = if speed > STILL { 1.0 } else { IDLE_SHARE };
        tank = (tank - dt * share / (c.fuel_minutes.max(1.0) * 60.0)).max(0.0);
    }

    // A station's pumps: stop in range and hold the interact button — E on the
    // keyboard or the pad's X (the `West` button, Square on a PlayStation pad;
    // the keyboard's L feeds the same bit through the merged pad).
    let at_pump = speed < STILL && STATIONS.iter().any(|s| car.pos.distance(Vec3::from_array(*s)) < STATION_RANGE);
    let interact = crate::gamecontrols::gate(&keys).pressed(KeyCode::KeyE) || gc.input.pads[0].buttons & 0x80 != 0;
    if at_pump {
        // The pump's X is ours (this tick runs before the controls update):
        // in-car it would also toggle the headlight and friends.
        gc.input.pads[0].buttons &= !0x80;
    }
    let filling = at_pump && interact && tank < 0.999;
    if filling {
        // The pump's off while fuel goes in (VIFuel's SET_CAR_ENGINE_ON false).
        car.engine_off = true;
        state.held_off.insert(e);
        let add = (dt / FILL_SECONDS).min(1.0 - tank);
        let due = state.owed + add * c.fuel_cost;
        let whole = due.floor() as u32;
        if whole == 0 || cash.as_deref().is_some_and(|m| m.dollars >= whole) {
            if let Some(m) = cash.as_deref_mut() {
                m.dollars -= whole;
            }
            state.owed = due - whole as f32;
            tank = (tank + add).min(1.0);
            prompt = Some(format!("Filling up  {:.0}%", tank * 100.0));
        } else {
            prompt = Some("You can't pay for more fuel".to_string());
        }
    } else if at_pump {
        prompt = Some(if tank >= 0.999 {
            "The tank is full".to_string()
        } else {
            format!("Hold E / X to fill up  (${:.0} for a full tank)", (1.0 - tank) * c.fuel_cost)
        });
    } else if tank <= EMPTY {
        prompt = Some("Out of fuel".to_string());
    }

    // The empty stall — held off every tick, like VIFuel's 4-a-second re-assert.
    if tank <= EMPTY {
        car.engine_off = true;
        state.held_off.insert(e);
    } else if !filling && state.held_off.remove(&e) {
        // Fuel back (or the pump let go): the engine runs again.
        car.engine_off = false;
    }
    state.tanks.insert(e, tank);

    // The gauge sits under the HUD's right column; the prompt is pinned bottom
    // centre (the shared line with the trunk's — exclusive: this only drives).
    draw_line(&mut commands, fonts.as_deref(), &mut lines.gauge,
              &format!("FUEL {:.0}%", tank * 100.0), 0.90, 0.76, 2, [0xFF; 4]);
    match prompt {
        Some(p) => draw_line(&mut commands, fonts.as_deref(), &mut lines.prompt, &p, 0.5, 0.92, 1, [0xFF; 4]),
        None => hide_line(&mut commands, &mut lines.prompt),
    }
}
