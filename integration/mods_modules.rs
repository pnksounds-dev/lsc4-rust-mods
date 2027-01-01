/// `src/mods/`: every subfolder holding a `mod.rs` is a mod. Writes `mods_gen.rs` to OUT_DIR with a `pub mod`
/// line per folder and the `register_all` / `entries` aggregators, so moving a folder out of `src/mods/` (or
/// adding one) is the whole toggle — the game simply never compiles it. A mod's `mod.rs` must export
/// `register(app: &mut bevy::app::App)` and `entry() -> crate::mods::Entry`.
fn mods_modules() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("src/mods");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut mods = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) && e.path().join("mod.rs").is_file() {
                mods.push(e.file_name().to_string_lossy().to_string());
            }
        }
    }
    mods.sort();
    let mut out = String::new();
    for m in &mods {
        let p = dir.join(m).join("mod.rs").to_string_lossy().replace('\\', "/");
        out += &format!("#[path = \"{p}\"]\npub mod {m};\n");
    }
    out += "pub fn register_all(app: &mut bevy::app::App) {\n";
    for m in &mods {
        out += &format!("    {m}::register(app);\n");
    }
    out += "}\npub fn entries() -> Vec<Entry> {\n    vec![";
    out += &mods.iter().map(|m| format!("{m}::entry()")).collect::<Vec<_>>().join(", ");
    out += "]\n}\n";
    let out_path = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("mods_gen.rs");
    std::fs::write(&out_path, out).expect("write mods_gen.rs");
}
