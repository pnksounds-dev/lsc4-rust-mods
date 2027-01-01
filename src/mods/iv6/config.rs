//! Project IV6's own ini — the ported systems' switches and tunables. The
//! numbers' names stay close to the original scripts' (`VIFuel`'s
//! MinutesPerTank / FullTankCost) so an ini that comes over means the same.
//!
//! Layout note: the loader is key-based, not section-based — `[IV6]` lines are
//! skipped and every key below is global.

use std::sync::RwLock;

/// Live config; `iv6::poll` is the only writer.
pub static CONFIG: RwLock<Iv6Config> = RwLock::new(Iv6Config {
    enabled: true,
    fuel: true,
    carried: true,
    trunk: true,
    minimap: true,
    minimap_foot: false,
    minimap_zoom: 1.0,
    fuel_minutes: 45.0,
    fuel_cost: 90.0,
});

#[derive(Clone, Copy, Debug)]
pub struct Iv6Config {
    /// Master on/off for every IV6 system.
    pub enabled: bool,
    /// Per-car fuel: a tank drains while driving, an empty car stalls, stations
    /// refill it for cash (fuel.rs — VIFuel.cs's port).
    pub fuel: bool,
    /// Carried long guns worn on his back while he walks (sling.rs).
    pub carried: bool,
    /// Long guns stash in a car's trunk — V at its rear swaps them (trunk.rs).
    pub trunk: bool,
    /// The GTA 6-style slanted world map over the radar's slot (minimap.rs —
    /// VIMinimap's port).
    pub minimap: bool,
    /// The minimap on foot even without a route or a wanted level (the
    /// original's `OnFoot`: GTA 6 shows it only with one).
    pub minimap_foot: bool,
    /// Extra zoom on the minimap's slanted view (the original's `Zoom` —
    /// it multiplies the camera's height and distance).
    pub minimap_zoom: f32,
    /// Minutes of driving a full tank lasts; idling burns a quarter of that rate
    /// (VIFuel's MinutesPerTank).
    pub fuel_minutes: f32,
    /// Dollars a full tank costs (VIFuel's FullTankCost).
    pub fuel_cost: f32,
}

impl Iv6Config {
    fn apply_line(&mut self, line: &str) -> bool {
        let line = line.split(';').next().unwrap_or("").split("//").next().unwrap_or("").trim_end();
        if line.is_empty() || line.starts_with('[') {
            return false;
        }
        let Some((key, value)) = line.split_once('=') else { return false };
        let Ok(v) = value.trim().parse::<f32>() else { return false };
        match key.trim().to_ascii_lowercase().as_str() {
            "enabled" => self.enabled = v != 0.0,
            "fuel" => self.fuel = v != 0.0,
            "carried" => self.carried = v != 0.0,
            "trunk" => self.trunk = v != 0.0,
            "minimap" => self.minimap = v != 0.0,
            "minimapfoot" => self.minimap_foot = v != 0.0,
            "minimapzoom" => self.minimap_zoom = v.clamp(0.4, 4.0),
            "fuelminutespertank" => self.fuel_minutes = v.clamp(5.0, 240.0),
            "fulltankcost" => self.fuel_cost = v.clamp(0.0, 2000.0),
            _ => return false,
        }
        true
    }

    pub fn load(&mut self, text: &str) -> usize {
        let mut applied = 0;
        for line in text.lines() {
            applied += self.apply_line(line) as usize;
        }
        applied
    }

    pub fn to_ini(&self) -> String {
        format!("; Project IV6 runtime configuration — the systems ported so far.\r\n\
                 ; Each switch is the matching system; unlisted features are still Soon (see the MODS tab).\r\n\
                 \r\n\
                 Enabled = {}                ; master on/off for every IV6 system\r\n\
                 \r\n\
                 Fuel = {}                   ; per-car fuel, a HUD gauge, stations refill (hold E)\r\n\
                 FuelMinutesPerTank = {:.0}  ; how long a tank lasts driving (idling burns a quarter)\r\n\
                 FullTankCost = {:.0}        ; dollars a full tank costs\r\n\
                 \r\n\
                 Carried = {}                ; long guns he carries show slung on his back\r\n\
                 Trunk = {}                  ; V at a car's rear swaps long guns with its trunk\r\n\
                 \r\n\
                 Minimap = {}                ; the GTA 6 slanted map over the radar's slot\r\n\
                 MinimapFoot = {}            ; 1 = also on foot without a route or wanted level\r\n\
                 MinimapZoom = {:.2}         ; extra zoom on the map's view\r\n",
                self.enabled as u8,
                self.fuel as u8, self.fuel_minutes, self.fuel_cost,
                self.carried as u8, self.trunk as u8,
                self.minimap as u8, self.minimap_foot as u8, self.minimap_zoom)
    }

    pub fn template() -> &'static str {
        "; Project IV6 runtime configuration — the systems ported so far.\r\n\
         ; Each switch is the matching system; unlisted features are still Soon (see the MODS tab).\r\n\
         \r\n\
         Enabled = 1                ; master on/off for every IV6 system\r\n\
         \r\n\
         Fuel = 1                   ; per-car fuel, a HUD gauge, stations refill (hold E)\r\n\
         FuelMinutesPerTank = 45    ; how long a tank lasts driving (idling burns a quarter)\r\n\
         FullTankCost = 90          ; dollars a full tank costs\r\n\
         \r\n\
         Carried = 1                ; long guns he carries show slung on his back\r\n\
         Trunk = 1                  ; V at a car's rear swaps long guns with its trunk\r\n\
         \r\n\
         Minimap = 1                ; the GTA 6 slanted map over the radar's slot\r\n\
         MinimapFoot = 0            ; 1 = also on foot without a route or wanted level\r\n\
         MinimapZoom = 1.0          ; extra zoom on the map's view\r\n"
    }
}

/// `iv6.ini` beside the exe (current dir as fallback).
pub fn ini_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("iv6.ini")))
        .unwrap_or_else(|| std::path::PathBuf::from("iv6.ini"))
}
