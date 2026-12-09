//! Writes wanderdelve-protocol's generated modules from schema/: `cargo run -p wanderdelve-codegen`.

fn main() -> anyhow::Result<()> {
    for target in wanderdelve_codegen::TARGETS {
        let out = target.generate()?;
        std::fs::write(target.output_path(), out)?;
        println!("wrote {}", target.output);
    }
    Ok(())
}
