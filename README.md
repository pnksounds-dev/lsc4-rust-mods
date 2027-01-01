# LSC4 Rust Mods — work in progress

Native gameplay mods for the **Rust build of GTA IV / Large Steal Car 4 (LSC4)**.

These mods are a **work in progress**. They were built during development of the initial Rust port, so they are experimental, incomplete, and may conflict with changes in the game as the port evolves. If you hit a bug, please [open an issue](https://github.com/pnksounds-dev/lsc4-rust-mods/issues/new/choose) with reproduction steps.

## Important limitations

- This is a **source-only mod package**. It does not include a compiled viewer, GTA IV game files, or the LSC4 viewer source.
- These are **native Rust modules compiled into the LSC4 viewer**, not drop-in ASI/DLL mods for the retail PC version of GTA IV.
- The Project IV6 minimap reads the original mod's baked `VIMinimap` asset folder at runtime. Those assets are **not included** because they are the original mod author's work. Without that folder beside `gta4-viewer.exe`, the 3D minimap simply does not appear.
- No game assets are included or required in this repository.
- This is a fan/development project and is not affiliated with or endorsed by Rockstar Games or Take-Two Interactive.

## Included mods

### Project IV6 — partial native port

A native Rust port-in-progress inspired by the Project IV6 ScriptHookDotNet suite.

Ported so far:

- **Per-car fuel** — fuel tanks drain while driving or idling, empty cars stall, and fuel stations refill the tank for cash.
- **Fuel HUD** — fuel percentage and refill prompts.
- **Slung long guns** — carried long weapons can appear on Niko's body while walking.
- **Trunk weapon stash** — long guns can be stored, taken, or swapped at a car's rear.
- **3D minimap** — a slanted GTA-VI-style map drawn into the radar slot when the external `VIMinimap` data folder is present.

The in-game MODS menu also shows the wider Project IV6 feature matrix. Rows marked **Soon** are not implemented yet; that includes the phone, most gunplay systems, character switching, garages, banking, street systems, body simulation, and the other advertised suite features.

### PNK-IVDents

A tuning layer over GTA IV's own deformation system:

- hit filtering for soft, grazing, tangential, or corrupt impacts
- contact-burst grouping
- per-panel bend limits
- rear-damage gain
- configurable damage scaling
- bonnet latch retention and severe-hit latch failure
- bumper-detachment tuning
- F8/F9 test dents and F10 reset
- hot-reloaded `ivdents.ini`

`Enabled = 0` leaves the stock GTA IV dent behaviour untouched.

### Mods framework and MODS pause-menu tab

The shared mod framework used by both mods:

- compile-time mod folders under `src/mods/`
- a MODS tab in the pause menu
- live toggles and sliders
- plain-English rows plus advanced tuning rows
- INI hot-reload and writing menu edits back to disk

## Configuration

Example stock configuration files are in [`configs/`](configs/):

- `iv6.ini`
- `ivdents.ini`

The viewer normally creates these beside `gta4-viewer.exe` on first run. Editing them while the game runs hot-reloads most values. Changes made in the MODS menu are written back to the INI files.

## Controls

- **MODS menu:** open the pause menu and select the MODS tab.
- **Fuel refill:** stop at a fuel station and hold the interact button.
- **Trunk:** stand near the rear of a car and use the interact prompt.
- **Minimap peek:** tap or hold **Z** while on foot.
- **Dent tests:** **F8** bonnet test dent, **F9** boot test dent, **F10** reset the test car's dents.

Controller labels can differ because this is still wired through the Rust viewer's development input layer.

## Installation status

There is **no one-click installer yet**. Integration currently requires a compatible LSC4 Rust viewer checkout and source-level integration. See [`docs/integration.md`](docs/integration.md) for the current integration notes.

## Reporting bugs

Please use the GitHub issue tracker: [report a bug](https://github.com/pnksounds-dev/lsc4-rust-mods/issues/new/choose).

Include:

1. which mod and feature misbehaved
2. what you expected and what happened
3. exact reproduction steps
4. the viewer build or commit you used
5. whether the INI files were stock or modified
6. relevant log output, screenshots, or video if available

Feature requests are welcome, but remember this package is a development snapshot rather than a maintained final release.

## License

The Rust mod code in this repository is distributed under GPL-3.0-only, matching the LSC4 codebase it is built for. See [`LICENSE`](LICENSE).

The original Project IV6 assets, GTA IV assets, and the LSC4 viewer source are not part of this repository.
