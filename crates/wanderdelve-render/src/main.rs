//! `wanderdelve-render views`: draws views of a world into pictures, from the same views file the
//! old client's `delvedit render` reads.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use wanderdelve_render::{Gpu, Settings, views};
use wanderdelve_world::World;

#[derive(Parser)]
#[command(about = "Draws a world with the game's renderer")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Draws each view in a views file into a PNG.
    Views {
        /// The world: a folder or a zip.
        world: PathBuf,
        /// A JSON list of views, as `delvedit render` takes them.
        views: PathBuf,
        /// Where the pictures go.
        #[arg(long)]
        out: PathBuf,
        /// The pictures' size, WIDTHxHEIGHT.
        #[arg(long, default_value = "1280x720", value_parser = size)]
        size: (u32, u32),
        /// The continent or dungeon, or the world's first continent.
        #[arg(long)]
        continent: Option<String>,
        /// Leaves the fog out.
        #[arg(long)]
        no_fog: bool,
        /// Draws the views at midnight, not midday.
        #[arg(long)]
        night: bool,
        /// The graphics settings that aren't the High quality's, as JSON, such as
        /// '{"flat_ground": true, "render_scale": 0.35}'.
        #[arg(long, value_parser = settings)]
        settings: Option<Settings>,
        /// Says how long each part of a frame takes on the GPU at each view, in milliseconds.
        #[arg(long)]
        times: bool,
        /// Draws the views with the old client too, from its repo here, and puts each beside
        /// ours as `<name>.beside.png`: ours on the left.
        #[arg(long, env = "DELVE_RAILS_REPO", value_name = "OLD_REPO")]
        beside: Option<PathBuf>,
        /// A folder of packages, such as stock-objects, whose objects the world places.
        #[arg(long, env = "DELVE_PACKAGES")]
        packages: Option<PathBuf>,
    },
    /// Writes every character body and weapon as a glTF model, from the bodies and clips in a
    /// package such as stock-models.
    Models {
        /// The package, a folder.
        package: PathBuf,
        /// Where the models go: a package's `assets` folder.
        #[arg(long)]
        out: PathBuf,
    },
    /// Writes every creature as model source files: plain glTF in meters, with its colorations
    /// as material variants, into `models/<family>/<body>.glb` with a `.json` beside each, and a
    /// `manifest.json` listing them.
    Sources {
        /// The packages whose bodies are written, folders or zips; later ones win.
        packages: Vec<PathBuf>,
        /// Where the files go, such as the model source repository.
        #[arg(long)]
        out: PathBuf,
    },
    /// Writes every person as model source files, as modular pieces: a body for each body type
    /// in `bodies/`, a piece for each armor slot and type on each in `pieces/`, each weapon in
    /// `weapons/`, and `manifest.json` listing them.
    People {
        /// The packages whose clips the bodies carry, folders or zips; later ones win.
        packages: Vec<PathBuf>,
        /// A folder of origin records, whose looks are the bodies' presets.
        #[arg(long)]
        origins: PathBuf,
        /// Where the files go, such as the model source repository.
        #[arg(long)]
        out: PathBuf,
    },
    /// Makes package models from model source files, as `sources` and `people` write them: each
    /// body the source folder's `manifest.json` lists becomes `models/<body>.glb` in folder `out`,
    /// and with a `people` folder each person's body and pieces become `models/person-<body>.glb`
    /// and each weapon's style `weapons/<kind>-<style>.glb`, each with a `.json` beside it.
    Import {
        /// The model source folder, such as the model source repository.
        from: PathBuf,
        /// A package's `assets` folder.
        #[arg(long)]
        out: PathBuf,
    },
}

fn settings(text: &str) -> Result<Settings, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

fn size(text: &str) -> Result<(u32, u32), String> {
    let (w, h) = text.split_once('x').ok_or("give a size as WIDTHxHEIGHT")?;
    let parse = |v: &str| v.parse::<u32>().ok().filter(|&v| v > 0);
    Ok((
        parse(w).ok_or("a width in pixels")?,
        parse(h).ok_or("a height in pixels")?,
    ))
}

/// A view's times as a line, those too short to show left out.
fn times_line(view: &str, times: &[(&str, f64)]) -> String {
    let shown = times.iter().filter(|(_, ms)| *ms >= 0.005);
    let each: Vec<String> = shown.map(|(name, ms)| format!("{name} {ms:.2}")).collect();
    format!("{view}, in ms: {}", each.join(", "))
}

fn main() -> anyhow::Result<()> {
    match Args::parse().command {
        Command::Models { package, out } => {
            use wanderdelve_render::characters::{cast::Kit, export};
            let set = wanderdelve_source::PackageSet::open(&[package])?;
            let kit = Kit::read(&set)?;
            let written = wanderdelve_render::characters::beast_export::write_all(
                &kit.bodies,
                kit.baked.as_ref(),
                &export::choices(),
                &out,
            )?;
            let bytes: u64 = written
                .iter()
                .filter_map(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .sum();
            println!(
                "{} models, {:.1} MB, in {}",
                written.len(),
                bytes as f64 / 1e6,
                out.display()
            );
            Ok(())
        }
        Command::Sources { packages, out } => {
            use wanderdelve_render::characters::cast::Kit;
            let set = wanderdelve_source::PackageSet::open(&packages)?;
            let kit = Kit::read(&set)?;
            let written = wanderdelve_render::characters::creature_source::write_all(
                &kit.bodies,
                kit.baked.as_ref(),
                &out,
            )?;
            println!("{} models in {}", written, out.display());
            Ok(())
        }
        Command::People {
            packages,
            origins,
            out,
        } => {
            use wanderdelve_render::characters::{cast::Kit, people};
            let set = wanderdelve_source::PackageSet::open(&packages)?;
            let kit = Kit::read(&set)?;
            let mut records = Vec::new();
            for entry in std::fs::read_dir(&origins)? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == "json") {
                    records.push(serde_json::from_slice(&std::fs::read(&path)?)?);
                }
            }
            records.sort_by(|a: &serde_json::Value, b| a["id"].as_str().cmp(&b["id"].as_str()));
            let origins = people::origins_of(&records);
            let written = people::write(&kit.bodies, kit.baked.as_ref(), &origins, &out)?;
            println!("{} models in {}", written, out.display());
            Ok(())
        }
        Command::Import { from, out } => {
            let written = wanderdelve_render::characters::import::write_all(&from, &out)?;
            println!("{} models in {}", written.len(), out.display());
            Ok(())
        }
        Command::Views {
            world,
            views,
            out,
            size,
            continent,
            no_fog,
            night,
            settings,
            times,
            beside,
            packages,
        } => {
            let text = std::fs::read_to_string(&views)
                .with_context(|| format!("couldn't read {}", views.display()))?;
            let list = views::read(&text).map_err(anyhow::Error::msg)?;
            let world_path = world;
            let world = match &packages {
                Some(dir) => World::open_among(&world_path, dir),
                None => World::open(&world_path),
            }
            .with_context(|| format!("couldn't open the world at {}", world_path.display()))?;
            let continent = match continent {
                Some(key) => key,
                None => match world.continents.first() {
                    Some(first) => first.key.clone(),
                    None => bail!("the world has no continents"),
                },
            };
            let gpu = Gpu::headless()?;
            println!("drawing {}, continent {continent}, on {}", world.name, gpu.name());
            let how = views::Drawing {
                size,
                fogged: !no_fog,
                time: night.then_some(wanderdelve_world::dungeons::SkyTime::Midnight),
                sky: None,
                own: true,
                settings: settings.unwrap_or_default(),
                caves_as: Default::default(),
            };
            for file in views::draw(&gpu, &world, &continent, &list, &out, how)? {
                println!("{}", file.display());
            }
            if times {
                match views::time(&gpu, &world, &continent, &list, how)? {
                    Some(all) => {
                        for (n, (view, parts)) in list.iter().zip(all).enumerate() {
                            println!("{}", times_line(&view.file_name(n), &parts));
                        }
                    }
                    None => println!("this GPU takes no timestamps"),
                }
            }
            if let Some(repo) = beside {
                let old = Old {
                    repo: &repo,
                    world: &world_path,
                    views: &views,
                    continent: &continent,
                };
                draw_beside(&old, &out, size, no_fog, &list)?;
            }
            Ok(())
        }
    }
}

/// What the old client's `delvedit render` is asked to draw: in its repo, the world, the views
/// file and the continent.
struct Old<'a> {
    repo: &'a Path,
    world: &'a Path,
    views: &'a Path,
    continent: &'a str,
}

/// Draws the views with the old client's `delvedit render` into `out/old/`, and puts each beside
/// ours.
fn draw_beside(
    Old {
        repo,
        world,
        views,
        continent,
    }: &Old<'_>,
    out: &Path,
    (width, height): (u32, u32),
    no_fog: bool,
    list: &[views::View],
) -> anyhow::Result<()> {
    let old = out.join("old");
    let absolute = |path: &Path| std::path::absolute(path).expect("a path from here");
    let mut command = std::process::Command::new(repo.join("bin/delvedit"));
    command
        .current_dir(repo)
        .arg("render")
        .arg(absolute(world))
        .arg(absolute(views))
        .arg("--out")
        .arg(absolute(&old))
        .arg("--size")
        .arg(format!("{width}x{height}"))
        .arg("--continent")
        .arg(continent);
    if no_fog {
        command.arg("--no-fog");
    }
    println!("drawing them with the old client in {}", repo.display());
    let status = command
        .status()
        .with_context(|| format!("couldn't run delvedit in {}", repo.display()))?;
    if !status.success() {
        bail!("the old client's delvedit render failed");
    }
    for (n, view) in list.iter().enumerate() {
        let name = view.file_name(n);
        let ours = image::open(out.join(&name))?.to_rgba8();
        let theirs = image::open(old.join(&name))
            .with_context(|| format!("the old client drew no {name}"))?
            .to_rgba8();
        let file = out.join(name.replace(".png", ".beside.png"));
        side_by_side(&ours, &theirs).save(&file)?;
        println!("{}", file.display());
    }
    Ok(())
}

/// Two pictures side by side, `left` first, with a dark gap between.
fn side_by_side(left: &image::RgbaImage, right: &image::RgbaImage) -> image::RgbaImage {
    const GAP: u32 = 8;
    let height = left.height().max(right.height());
    let mut both = image::RgbaImage::from_pixel(
        left.width() + GAP + right.width(),
        height,
        image::Rgba([18, 20, 24, 255]),
    );
    image::imageops::replace(&mut both, left, 0, 0);
    image::imageops::replace(&mut both, right, i64::from(left.width() + GAP), 0);
    both
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_views_times_leave_out_what_takes_next_to_nothing() {
        assert_eq!(
            super::times_line("ford.png", &[("frame", 7.126), ("sky", 2.5), ("moving", 0.001)]),
            "ford.png, in ms: frame 7.13, sky 2.50"
        );
    }
}
