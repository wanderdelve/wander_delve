//! Writes delve-protocol's generated modules from schema/: `cargo run -p delve-codegen`.

fn main() -> anyhow::Result<()> {
    for target in delve_codegen::TARGETS {
        let out = target.generate()?;
        std::fs::write(target.output_path(), out)?;
        println!("wrote {}", target.output);
    }
    Ok(())
}
