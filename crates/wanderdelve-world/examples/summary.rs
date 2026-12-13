//! Prints what wanderdelve-world reads of a world: `cargo run -p wanderdelve-world --example
//! summary -- <world>`, a folder or zip read alone, or `-- <slug> <packages>`, World `slug` read
//! among the packages in that folder.

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args
        .next()
        .expect("give a world folder or zip, or a slug and a packages folder");
    let w = match args.next() {
        Some(packages) => {
            let set = wanderdelve_source::PackageSet::in_folder(std::path::Path::new(&packages)).unwrap();
            wanderdelve_world::World::read_package(std::sync::Arc::new(set), &first).unwrap()
        }
        None => wanderdelve_world::World::open(std::path::Path::new(&first)).unwrap(),
    };
    println!(
        "{}: {} continents, level cap {}",
        w.name,
        w.continents.len(),
        w.level_cap
    );
    for o in &w.origins {
        println!("  {} starts at {:?}", o.origin, o.starts);
    }
}
