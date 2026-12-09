use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: wanderdelve-convert <world folder> <dump folder> <out folder> <slug>\n       wanderdelve-convert check <world folder> <package folder>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.as_slice() {
        [check, world, package] if check == "check" => check_package(world, package),
        [world, dump, out, slug] => convert(world, dump, out, slug),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

fn convert(world: &str, dump: &str, out: &str, slug: &str) -> anyhow::Result<bool> {
    let (package, report) = wanderdelve_convert::convert(
        &PathBuf::from(world),
        &PathBuf::from(dump),
        &PathBuf::from(out),
        slug,
    )?;
    let records: usize = package.lands.values().map(|l| l.records.len()).sum();
    println!(
        "{}: {} records, {} Lands with {records} records",
        package.manifest.slug,
        package.records.len(),
        package.lands.len()
    );
    for (key, seams) in &report.seams {
        let land = &package.lands[key];
        println!(
            "{key}: {} chunks, {} placements, {} cave networks; {} corners differed between a plate's tiles, {} between plates",
            land.ground.chunks().count(),
            land.placements.len(),
            land.caves.nets().count(),
            seams.in_plates,
            seams.between_plates
        );
    }
    Ok(true)
}

fn check_package(world: &str, package: &str) -> anyhow::Result<bool> {
    let mut same = true;
    for (key, found) in wanderdelve_convert::check::check(&PathBuf::from(world), &PathBuf::from(package))? {
        println!(
            "{key}: {} tiles, {} corners, {} cells, {} placements checked",
            found.tiles, found.corners, found.cells, found.placements
        );
        for (kind, count, told) in &found.differences {
            same = false;
            println!("  {count} differ in {kind}");
            for t in told {
                println!("    {t}");
            }
        }
    }
    Ok(same)
}
