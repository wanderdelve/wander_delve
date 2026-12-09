use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [world, dump, out, slug] = args.as_slice() else {
        eprintln!("usage: wanderdelve-convert <world folder> <dump folder> <out folder> <slug>");
        return ExitCode::from(2);
    };
    match wanderdelve_convert::convert(
        &PathBuf::from(world),
        &PathBuf::from(dump),
        &PathBuf::from(out),
        slug,
    ) {
        Ok((package, report)) => {
            let records: usize = package.lands.values().map(|l| l.records.len()).sum();
            println!(
                "{}: {} records, {} Lands with {records} records",
                package.manifest.slug,
                package.records.len(),
                package.lands.len()
            );
            for (key, seams) in &report.seams {
                let chunks = package.lands[key].ground.chunks().count();
                let land = &package.lands[key];
                println!(
                    "{key}: {} placements, {} cave networks",
                    land.placements.len(),
                    land.caves.nets().count()
                );
                println!(
                    "{key}: {chunks} chunks; {} corners differed between a plate's tiles, {} between plates",
                    seams.in_plates, seams.between_plates
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}
