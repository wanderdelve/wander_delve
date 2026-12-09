//! `wanderdelve-render views`: draws views of a world into pictures, from the same views file the
//! old client's `delvedit render` reads.

use std::path::PathBuf;

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use wanderdelve_ground::Ground;
use wanderdelve_render::{Fog, Gpu, Offscreen, Renderer, views};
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
        Command::Views {
            world,
            views,
            out,
            size,
            continent,
            no_fog,
        } => {
            let text = std::fs::read_to_string(&views)
                .with_context(|| format!("couldn't read {}", views.display()))?;
            let list = views::read(&text).map_err(anyhow::Error::msg)?;
            let world = World::open(&world)
                .with_context(|| format!("couldn't open the world at {}", world.display()))?;
            let continent = match continent {
                Some(key) => key,
                None => match world.continents.first() {
                    Some(first) => first.key.clone(),
                    None => bail!("the world has no continents"),
                },
            };
            let ground = Ground::new(world.files.clone(), &continent);
            let height = |x: f64, z: f64| ground.height_at(x, z).ok().flatten().unwrap_or(views::EMPTY_FT);
            std::fs::create_dir_all(&out)?;
            let gpu = Gpu::headless()?;
            println!("drawing {}, continent {continent}, on {}", world.name, gpu.name());
            let mut renderer = Renderer::new(&gpu);
            if no_fog {
                renderer.fog = Fog::NONE;
            }
            let picture = Offscreen::new(&gpu, size.0, size.1);
            for (n, view) in list.iter().enumerate() {
                let camera = view.camera(size.0 as f32 / size.1 as f32, height);
                renderer.draw(&gpu, &camera, &picture.view(), size);
                let file = out.join(view.file_name(n));
                picture.read(&gpu).save(&file)?;
                println!("{}", file.display());
            }
            Ok(())
        }
    }
}
