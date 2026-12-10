//! `wanderdelve-render views`: draws views of a world into pictures, from the same views file the
//! old client's `delvedit render` reads.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use std::sync::Arc;

use wanderdelve_ground::Ground;
use wanderdelve_render::objects::{Catalogue, WithObjects};
use wanderdelve_render::{Gpu, Offscreen, Renderer, views};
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
        /// The continent, or the world's first.
        #[arg(long)]
        continent: Option<String>,
        /// Leaves the fog out.
        #[arg(long)]
        no_fog: bool,
        /// Draws the views at midnight, not midday.
        #[arg(long)]
        night: bool,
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
}

fn size(text: &str) -> Result<(u32, u32), String> {
    let (w, h) = text.split_once('x').ok_or("give a size as WIDTHxHEIGHT")?;
    let parse = |v: &str| v.parse::<u32>().ok().filter(|&v| v > 0);
    Ok((
        parse(w).ok_or("a width in pixels")?,
        parse(h).ok_or("a height in pixels")?,
    ))
}

fn main() -> anyhow::Result<()> {
    match Args::parse().command {
        Command::Models { package, out } => {
            use wanderdelve_render::characters::{cast::Kit, export};
            let set = wanderdelve_source::PackageSet::open(&[package])?;
            let kit = Kit::read(&set)?;
            let written = export::write_all(&kit.bodies, kit.baked.as_ref(), &export::choices(), &out)?;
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
        Command::Views {
            world,
            views,
            out,
            size,
            continent,
            no_fog,
            night,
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
            if let Some(dir) = &packages {
                let set = wanderdelve_source::PackageSet::in_folder(dir)?;
                wanderdelve_ground::biome_assets::use_for_world_files(&set);
            }
            let ground = Arc::new(Ground::of(world.source.clone(), &continent));
            let height = |x: f64, z: f64| ground.height_at(x, z).ok().flatten().unwrap_or(views::EMPTY_FT);
            std::fs::create_dir_all(&out)?;
            let gpu = Gpu::headless()?;
            println!("drawing {}, continent {continent}, on {}", world.name, gpu.name());
            let mut renderer = Renderer::new(&gpu);
            renderer.fogged = !no_fog;
            if night {
                use wanderdelve_render::day_night::{MIDNIGHT, sky_at};
                renderer.sky = wanderdelve_render::sky::Sky::at(&sky_at(MIDNIGHT));
            }
            renderer.ground = Some(match &packages {
                Some(dir) => {
                    let set = wanderdelve_source::PackageSet::in_folder(dir)?;
                    let catalogue = Catalogue::read(&set)?.with_world(&world.files)?;
                    let grounds = wanderdelve_render::ground::textures::GroundTextures::read(&set)?;
                    println!(
                        "{} kinds of object from {}",
                        catalogue.recipes.len(),
                        dir.display()
                    );
                    Arc::new(WithObjects {
                        inner: ground.clone(),
                        catalogue: Arc::new(catalogue),
                        grounds: Arc::new(grounds),
                    })
                }
                None => ground.clone(),
            });
            let picture = Offscreen::new(&gpu, size.0, size.1);
            for (n, view) in list.iter().enumerate() {
                let camera = view.camera(size.0 as f32 / size.1 as f32, height);
                renderer.settle(&gpu, &camera);
                renderer.draw(&gpu, &camera, &picture.view(), size);
                let file = out.join(view.file_name(n));
                picture.read(&gpu).save(&file)?;
                println!("{}", file.display());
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
