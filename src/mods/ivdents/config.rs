//! PNK-IVDents configuration, a 1:1 port of the ASI's `ld_config.h`: the same
//! 20 keys, stock values, clamp ranges and `Key = Value` INI syntax (`;` and
//! `//` comments, unknown keys ignored, no sections), hot-reloaded on change.
//! `ivdents.ini` sits beside the exe and is created from the template when
//! missing. `Enabled` and `Preset` are additions over the ASI's set.

use std::sync::RwLock;

/// Live config. `crash` reads it through here so the physics path never sees
/// Bevy resources; `ivdents::poll` is the only writer.
pub static CONFIG: RwLock<IvDentsConfig> = RwLock::new(IvDentsConfig::STOCK);

#[derive(Clone, Copy, Debug)]
pub struct IvDentsConfig {
    /// Master on/off: off passes every impact through untouched (vanilla).
    pub enabled: bool,
    /// Menu preset 0..10 (0 = custom; anchors are ours, see plan.md).
    pub preset: u32,
    /// Hits below this strength (dent units, ~= |impulse|*mult/mass) never bend.
    pub impact_min_strength: f32,    // stock .20
    /// Minimum along-car component of the hit, grazing filter.
    pub impact_min_longitudinal: f32,// stock .16
    /// |dir.y| needed to accept the hit (front/rear hits only).
    pub impact_side_axis: f32,       // stock .60
    /// Longitudinal must exceed strength times this ratio, else tangential.
    pub tangential_ratio: f32,       // stock .65
    /// Bend millimetres per unit of strength above the minimum.
    pub bend_per_strength: f32,      // stock .30
    /// Maximum bend one impact can contribute, metres before scaling.
    pub bend_hit_cap: f32,           // stock .12
    /// Rear (boot) gain over the front, percent.
    pub rear_gain_percent: f32,      // stock 150
    /// Contact burst coalescing window, ms: one burst contributes its peak.
    pub burst_window_ms: f32,        // stock 300
    /// Per-panel accumulated bend caps, millimetres.
    pub cap_front_mm: f32,           // stock 350
    pub cap_rear_mm: f32,            // stock 330
    /// Scales every millimetre of bend added by impacts.
    pub damage_scale: f32,           // stock 1.0
    /// Frontal hit strength counting as severe (latch damage).
    pub severe_strength: f32,        // stock 1.1
    /// Hood retention load accumulation cap, millimetres.
    pub bonnet_load_cap_mm: f32,     // stock 2000
    /// Upper validity bounds; hits outside are rejected as corrupt.
    pub strength_max: f32,           // stock 1.51
    pub radius_max: f32,             // stock .51
    /// Manual F8/F9 test bend depths, metres.
    pub test_bonnet: f32,            // stock .25
    pub test_boot: f32,              // stock .18
    /// Bumper fragment impulse needed before detachment counts.
    pub bumper_load_threshold: f32,  // stock .85
    /// Hood latch retention travel budget, millimetres.
    pub latch_budget_mm: f32,        // stock 420
    /// Wind-driven detach delay after latch release, ms.
    pub wind_delay_ms: f32,          // stock 1500
}

impl IvDentsConfig {
    pub const STOCK: Self = IvDentsConfig {
        enabled: true, preset: 0,
        impact_min_strength: 0.20, impact_min_longitudinal: 0.16,
        impact_side_axis: 0.60, tangential_ratio: 0.65,
        bend_per_strength: 0.30, bend_hit_cap: 0.12,
        rear_gain_percent: 150.0, burst_window_ms: 300.0,
        cap_front_mm: 350.0, cap_rear_mm: 330.0,
        damage_scale: 1.0, severe_strength: 1.1, bonnet_load_cap_mm: 2000.0,
        strength_max: 1.51, radius_max: 0.51,
        test_bonnet: 0.25, test_boot: 0.18,
        bumper_load_threshold: 0.85, latch_budget_mm: 420.0, wind_delay_ms: 1500.0,
    };

    fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
        if !v.is_finite() { lo } else { v.clamp(lo, hi) }
    }

    /// ld_cfg_sanitize: same ranges as the ASI.
    pub fn sanitize(&mut self) {
        self.preset = self.preset.min(10);
        self.impact_min_strength = Self::clamp(self.impact_min_strength, 0.0, 1.5);
        self.impact_min_longitudinal = Self::clamp(self.impact_min_longitudinal, 0.0, 1.5);
        self.impact_side_axis = Self::clamp(self.impact_side_axis, 0.0, 2.0);
        self.tangential_ratio = Self::clamp(self.tangential_ratio, 0.0, 1.0);
        self.bend_per_strength = Self::clamp(self.bend_per_strength, 0.01, 3.0);
        self.bend_hit_cap = Self::clamp(self.bend_hit_cap, 0.005, 1.0);
        self.rear_gain_percent = Self::clamp(self.rear_gain_percent, 0.0, 500.0);
        self.burst_window_ms = Self::clamp(self.burst_window_ms, 30.0, 5000.0);
        self.cap_front_mm = Self::clamp(self.cap_front_mm, 10.0, 2000.0);
        self.cap_rear_mm = Self::clamp(self.cap_rear_mm, 10.0, 2000.0);
        self.damage_scale = Self::clamp(self.damage_scale, 0.0, 20.0);
        self.severe_strength = Self::clamp(self.severe_strength, 0.2, 8.0);
        self.bonnet_load_cap_mm = Self::clamp(self.bonnet_load_cap_mm, 100.0, 20000.0);
        self.strength_max = Self::clamp(self.strength_max, 0.3, 8.0);
        self.radius_max = Self::clamp(self.radius_max, 0.05, 2.0);
        self.test_bonnet = Self::clamp(self.test_bonnet, 0.0, 1.0);
        self.test_boot = Self::clamp(self.test_boot, 0.0, 1.0);
        self.bumper_load_threshold = Self::clamp(self.bumper_load_threshold, 0.05, 8.0);
        self.latch_budget_mm = Self::clamp(self.latch_budget_mm, 0.0, 2000.0);
        self.wind_delay_ms = Self::clamp(self.wind_delay_ms, 0.0, 30000.0);
    }

    /// Menu presets 1..10: 1 is stock, 10 is maximum carnage. The anchors are
    /// ours (the ASI's ScriptHookDotNet menu interpolates its own table);
    /// roughly linear gains on the damage cluster.
    pub fn apply_preset(&mut self) {
        if self.preset == 0 {
            return;
        }
        let t = (self.preset as f32 - 1.0) / 9.0;
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        self.impact_min_strength = lerp(0.20, 0.05);
        self.bend_per_strength = lerp(0.30, 1.20);
        self.damage_scale = lerp(1.0, 4.0);
        self.cap_front_mm = lerp(350.0, 1200.0);
        self.cap_rear_mm = lerp(330.0, 1100.0);
        self.latch_budget_mm = lerp(420.0, 60.0);
        self.bumper_load_threshold = lerp(0.85, 0.15);
    }

    /// ld_cfg_apply_line: one `Key = Value` line; 1 when the key was ours.
    fn apply_line(&mut self, line: &str) -> bool {
        let line = line.split(';').next().unwrap_or("").split("//").next().unwrap_or("").trim_end();
        if line.is_empty() || line.starts_with('[') {
            return false;
        }
        let Some((key, value)) = line.split_once('=') else { return false };
        let key = key.trim();
        let Ok(v) = value.trim().parse::<f32>() else { return false };
        let field = match key.to_ascii_lowercase().as_str() {
            "enabled" => { self.enabled = v != 0.0; return true }
            "preset" => { self.preset = v as u32; return true }
            "impactminstrength" => &mut self.impact_min_strength,
            "impactminlongitudinal" => &mut self.impact_min_longitudinal,
            "impactsideaxis" => &mut self.impact_side_axis,
            "tangentialratio" => &mut self.tangential_ratio,
            "bendperstrength" => &mut self.bend_per_strength,
            "bendhitcap" => &mut self.bend_hit_cap,
            "reargainpercent" => &mut self.rear_gain_percent,
            "burstwindowms" => &mut self.burst_window_ms,
            "capfrontmm" => &mut self.cap_front_mm,
            "capreamm" => &mut self.cap_rear_mm,
            "damagescale" => &mut self.damage_scale,
            "severestrength" => &mut self.severe_strength,
            "bonnetloadcapmm" => &mut self.bonnet_load_cap_mm,
            "strengthmax" => &mut self.strength_max,
            "radiusmax" => &mut self.radius_max,
            "testbonnetheight" => &mut self.test_bonnet,
            "testbootheight" => &mut self.test_boot,
            "bumperloadthreshold" => &mut self.bumper_load_threshold,
            "latchbudgetmm" => &mut self.latch_budget_mm,
            "winddelayms" => &mut self.wind_delay_ms,
            _ => return false,
        };
        *field = v;
        true
    }

    pub fn load(&mut self, text: &str) -> usize {
        *self = Self::STOCK;
        let mut applied = 0;
        for line in text.lines() {
            applied += self.apply_line(line) as usize;
        }
        self.apply_preset();
        self.sanitize();
        applied
    }

    /// The file's text with this config's values (the template's layout and
    /// comments kept): what the MODS tab writes back.
    pub fn to_ini(&self) -> String {
        let f = |v: f32| format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').to_string();
        format!("; PNK-IVDents runtime configuration (LSC4 port of PNKIVDents.ini).\r\n\
                 ; Values hot-reload while the game runs; delete a line to use its stock value.\r\n\
                 \r\n\
                 Enabled = {}                ; master on/off for the whole feature\r\n\
                 Preset = {}                 ; 0 = custom values below, 1 = stock .. 10 = max carnage\r\n\
                 \r\n\
                 ImpactMinStrength = {}     ; minimum hit strength that can bend panels\r\n\
                 ImpactMinLongitudinal = {} ; minimum along-car force component (grazing filter)\r\n\
                 ImpactSideAxis = {}        ; |dir.y| needed to accept a hit (front/rear only)\r\n\
                 TangentialRatio = {}       ; longitudinal must exceed strength times this\r\n\
                 BendPerStrength = {}       ; millimetres of bend per unit of impact strength\r\n\
                 BendHitCap = {}            ; maximum bend one impact can contribute, metres\r\n\
                 RearGainPercent = {}        ; boot lid bend gain over the bonnet, percent\r\n\
                 BurstWindowMs = {}          ; scraping contact burst coalescing window\r\n\
                 CapFrontMm = {}             ; maximum accumulated bonnet bend, millimetres\r\n\
                 CapRearMm = {}              ; maximum accumulated boot bend, millimetres\r\n\
                 DamageScale = {}            ; multiplier on all impact bend amounts\r\n\
                 SevereStrength = {}         ; frontal hit strength counting as severe\r\n\
                 BonnetLoadCapMm = {}       ; hood retention load accumulation cap\r\n\
                 StrengthMax = {}           ; upper validity bound, corrupt-hit rejection\r\n\
                 RadiusMax = {}             ; upper validity bound for hit radius\r\n\
                 TestBonnetHeight = {}      ; manual F8 test bend depth, metres\r\n\
                 TestBootHeight = {}        ; manual F9 test bend depth, metres\r\n\
                 BumperLoadThreshold = {}   ; impulse before bumper detachment counts\r\n\
                 LatchBudgetMm = {}          ; hood latch travel budget before release\r\n\
                 WindDelayMs = {}           ; wind-driven hood detach delay\r\n",
                self.enabled as u8, self.preset, f(self.impact_min_strength), f(self.impact_min_longitudinal),
                f(self.impact_side_axis), f(self.tangential_ratio), f(self.bend_per_strength), f(self.bend_hit_cap),
                f(self.rear_gain_percent), f(self.burst_window_ms), f(self.cap_front_mm), f(self.cap_rear_mm),
                f(self.damage_scale), f(self.severe_strength), f(self.bonnet_load_cap_mm), f(self.strength_max),
                f(self.radius_max), f(self.test_bonnet), f(self.test_boot), f(self.bumper_load_threshold),
                f(self.latch_budget_mm), f(self.wind_delay_ms))
    }

    pub fn template() -> &'static str {
        "; PNK-IVDents runtime configuration (LSC4 port of PNKIVDents.ini).\r\n\
         ; Values hot-reload while the game runs; delete a line to use its stock value.\r\n\
         \r\n\
         Enabled = 1                ; master on/off for the whole feature\r\n\
         Preset = 0                 ; 0 = custom values below, 1 = stock .. 10 = max carnage\r\n\
         \r\n\
         ImpactMinStrength = 0.20     ; minimum hit strength that can bend panels\r\n\
         ImpactMinLongitudinal = 0.16 ; minimum along-car force component (grazing filter)\r\n\
         ImpactSideAxis = 0.60        ; |dir.y| needed to accept a hit (front/rear only)\r\n\
         TangentialRatio = 0.65       ; longitudinal must exceed strength times this\r\n\
         BendPerStrength = 0.30       ; millimetres of bend per unit of impact strength\r\n\
         BendHitCap = 0.12            ; maximum bend one impact can contribute, metres\r\n\
         RearGainPercent = 150        ; boot lid bend gain over the bonnet, percent\r\n\
         BurstWindowMs = 300          ; scraping contact burst coalescing window\r\n\
         CapFrontMm = 350             ; maximum accumulated bonnet bend, millimetres\r\n\
         CapRearMm = 330              ; maximum accumulated boot bend, millimetres\r\n\
         DamageScale = 1.0            ; multiplier on all impact bend amounts\r\n\
         SevereStrength = 1.1         ; frontal hit strength counting as severe\r\n\
         BonnetLoadCapMm = 2000       ; hood retention load accumulation cap\r\n\
         StrengthMax = 1.51           ; upper validity bound, corrupt-hit rejection\r\n\
         RadiusMax = 0.51             ; upper validity bound for hit radius\r\n\
         TestBonnetHeight = 0.25      ; manual F8 test bend depth, metres\r\n\
         TestBootHeight = 0.18        ; manual F9 test bend depth, metres\r\n\
         BumperLoadThreshold = 0.85   ; impulse before bumper detachment counts\r\n\
         LatchBudgetMm = 420          ; hood latch travel budget before release\r\n\
         WindDelayMs = 1500           ; wind-driven hood detach delay\r\n"
    }
}

/// `ivdents.ini` beside the exe (current dir as fallback).
pub fn ini_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("ivdents.ini")))
        .unwrap_or_else(|| std::path::PathBuf::from("ivdents.ini"))
}
