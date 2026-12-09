//! Prints what wanderdelve-world reads of a world: `cargo run -p wanderdelve-world --example summary -- <world>`.

fn main() {
    let path = std::env::args().nth(1).expect("give a world folder or zip");
    let w = wanderdelve_world::World::open(std::path::Path::new(&path)).unwrap();
    println!(
        "{}: {} continents, level cap {}",
        w.name,
        w.continents.len(),
        w.level_cap
    );
    for o in &w.origins {
        println!("  {} starts at {:?}", o.origin, o.spawns);
    }
}
