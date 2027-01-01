# Integration notes

These notes describe how the packaged mods were wired into the LSC4 Rust viewer during development. They are reference notes, not a complete supported patch series.

## Source provenance

The files under `src/mods/` were extracted verbatim from the LSC4 development play build at play-branch commit `97fdc5632d268787d99174da91e9d858832d5844` (merged with main on 2026-12-30). That build booted in free roam and reached the first story mission in smoke tests, but these mods remain experimental.

## Compile-time module layout

The mod framework expects this layout inside the viewer crate:

```text
rust/crates/gta4-viewer/src/mods/
├── mod.rs
├── menu.rs
├── iv6/
│   ├── mod.rs
│   ├── config.rs
│   ├── fuel.rs
│   ├── sling.rs
│   ├── trunk.rs
│   └── minimap.rs
└── ivdents/
    ├── mod.rs
    └── config.rs
```

Each direct child folder containing `mod.rs` is one compile-time mod. Removing a folder removes that mod from the build.

`integration/mods_modules.rs` contains the small build-script helper used during development. The viewer's `build.rs` calls it before the rest of the build setup. It scans `src/mods/` and writes `mods_gen.rs` with:

- one generated `pub mod` declaration per mod folder
- a `register_all` function
- an `entries` function used by the MODS menu

A mod's `mod.rs` exports:

- `pub fn register(app: &mut bevy::app::App)`
- `pub fn entry() -> crate::mods::Entry`

## Viewer integration points

The framework is not standalone. During development it was connected at these seams:

- `main.rs` — declares `mod mods;` and adds `mods::ModsPlugin` to the Bevy app.
- `frontend.rs` — appends the MODS tab and detail screens, routes left/right adjustment input, renders field values, descriptions, sections, and greyed `Soon` rows.
- `vehicle.rs` — gives each car its IVDents state, calls the IVDents gate after the stock dent stamp, and exposes the test/reset helpers.
- `vehicle/doors.rs` — consults IVDents bonnet-latch retention before releasing a bonnet.
- `build.rs` — runs the module generator described above.

Project IV6 additionally reads existing viewer systems for player weapons, vehicle state, cash, HUD font rendering, game input, cameras, time of day, and the radar layout. Those are integration seams in the host viewer rather than files in this package.

## Runtime files

`iv6.ini` and `ivdents.ini` live beside `gta4-viewer.exe`. Missing files are created from built-in stock templates on first run. File edits hot-reload; MODS-menu edits write back to the same files.

The IV6 minimap additionally looks for this folder beside the exe or in the current directory:

```text
VIMinimap/
├── buildings.bin
├── tiles.txt
├── tiles_g6/
├── tiles_g6n/
├── ui.png
└── ui.txt
```

That data belongs to the original Project IV6 mod and is deliberately not distributed here. If it is absent, the rest of IV6 still loads and the minimap stays hidden.

## Development status

This is a snapshot for issue reporting and continued experimentation. It is not yet a stable public modding API, and future LSC4 viewer changes may require updates to the integration seams.
