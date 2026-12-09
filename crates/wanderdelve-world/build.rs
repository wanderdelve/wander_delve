//! Lists the stock creatures, kits and professions the game ships, from `data/stock/creatures/`,
//! `kits/` and `professions/`, so the world reader embeds every one of them.

use std::fmt::Write;
use std::path::Path;

fn main() {
    let stock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/stock");
    let mut out = String::new();
    for (name, dir) in [
        ("STOCK_CREATURE_FILES", "creatures"),
        ("KIT_FILES", "kits"),
        ("STOCK_PROFESSION_FILES", "professions"),
    ] {
        let path = stock.join(dir);
        println!("cargo:rerun-if-changed={}", path.display());
        let mut files: Vec<String> = std::fs::read_dir(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .filter_map(|e| e.ok()?.file_name().to_str().map(String::from))
            .filter(|n| n.ends_with(".json"))
            .collect();
        files.sort();
        writeln!(out, "pub(crate) const {name}: &[(&str, &str)] = &[").unwrap();
        for f in files {
            let full = path.join(&f);
            writeln!(
                out,
                "    ({:?}, include_str!({:?})),",
                f.trim_end_matches(".json"),
                full.display().to_string()
            )
            .unwrap();
        }
        writeln!(out, "];").unwrap();
    }
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("shipped.rs");
    std::fs::write(dest, out).unwrap();
}
