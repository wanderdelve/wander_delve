//! `delvedit floor-plan`: a dungeon's floor plan view, its third stage seen whole: every structure
//! placed in it, each floor's plan at its height with its rooms labelled, as pictures and as a page
//! to turn round in a browser.

use super::{OnLand, Printed, editing};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

#[derive(Subcommand, Debug)]
pub enum FloorPlanCommand {
    /// Draws the dungeon's floor plans whole, from above at each corner and from straight over
    /// them, each room labelled. Prints the files. Changes nothing.
    Overview {
        #[command(flatten)]
        land: OnLand,
        /// The folder the pictures go in, one for each view.
        #[arg(long)]
        out: std::path::PathBuf,
        /// The pictures' size, WIDTHxHEIGHT.
        #[arg(long, default_value = "1600x1000", value_parser = super::size)]
        size: (u32, u32),
        /// The installed packages it's drawn among: the newest of each it depends on.
        #[arg(long, default_value = "packages")]
        packages: std::path::PathBuf,
    },
    /// Writes a page that shows the dungeon's floor plans whole, each room labelled, to turn, pan and
    /// zoom round in a browser: one file that downloads nothing. Prints the file.
    Viewer {
        #[command(flatten)]
        land: OnLand,
        /// The page's file, such as castle-plans.html.
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Draws the dungeon's structures empty, from behind a person standing at a pin: their floors,
    /// walls, stairs and roofs, and nothing in them, neither objects nor masses. Prints the file.
    /// Changes nothing.
    Picture(super::masses::PinArgs),
}

/// The open dungeon's floor plans, its id, and the plans it couldn't read.
fn read(land: &OnLand) -> Result<(wanderdelve_render::plans::Plans, String, Vec<String>)> {
    let editing = editing(land)?;
    let id = editing
        .dungeon()
        .ok_or_else(|| anyhow::anyhow!("only a dungeon has a floor plan view: open one with --dungeon"))?
        .to_string();
    let (plans, unread) = editing.dungeon_plans();
    if plans.floors.is_empty() {
        anyhow::bail!("the dungeon has no structures to draw: draft them with mass draft");
    }
    Ok((plans, id, unread))
}

pub fn floor_plan(command: FloorPlanCommand) -> Result<Printed> {
    match command {
        FloorPlanCommand::Picture(pin) => {
            let land = &pin.land.land;
            let (plans, id, unread) = read(land)?;
            let world = wanderdelve_world::World::open_among(&land.folder, &pin.packages)
                .map_err(|e| anyhow::anyhow!("couldn't read {}: {e}", land.folder.display()))?;
            let layer = wanderdelve_ground::Layer::Structures;
            let drawn = super::masses::from_behind(&pin, &world, &id, (Vec::new(), Vec::new()), layer)?;
            Printed::json(&json!({ "out": drawn, "floors": plans.floors.len(), "unread": unread }))
        }
        FloorPlanCommand::Viewer { land, out } => {
            let (plans, id, unread) = read(&land)?;
            let title = crate::dungeons::dungeons(&land.folder)
                .ok()
                .and_then(|all| all.into_iter().find(|d| d.id == id))
                .map_or(id, |d| d.name);
            let mut scene = crate::plan_views::scene(&plans);
            let editing = editing(&land)?;
            let masses = editing.masses().map_err(anyhow::Error::msg)?;
            let groups = editing.groups().map_err(anyhow::Error::msg)?;
            let name = |id: &str| crate::mass_views::mass_name(&masses, id);
            crate::group_views::add_groups(&mut scene, &groups, name);
            std::fs::write(
                &out,
                crate::scene_page::page(&format!("{title}: floor plans"), &scene),
            )?;
            Printed::json(&json!({ "out": out, "unread": unread }))
        }
        FloorPlanCommand::Overview {
            land,
            out,
            size,
            packages,
        } => {
            use wanderdelve_render::views::{Drawing, Shown};
            let (plans, id, unread) = read(&land)?;
            let world = wanderdelve_world::World::open_among(&land.folder, &packages)
                .map_err(|e| anyhow::anyhow!("couldn't read {}: {e}", land.folder.display()))?;
            let aspect = size.0 as f32 / size.1 as f32;
            let views = crate::mass_views::overview_of(&crate::plan_views::points(&plans), aspect);
            let how = Drawing {
                size,
                fogged: false,
                night: false,
                settings: Default::default(),
            };
            let shown = Shown {
                figures: Vec::new(),
                shapes: wanderdelve_render::plans::shapes(&plans),
                layer: wanderdelve_ground::Layer::Bare,
                floors: Vec::new(),
            };
            let gpu = wanderdelve_render::Gpu::headless()?;
            let drawn = wanderdelve_render::views::draw_shown(&gpu, &world, &id, &views, &out, how, shown)?;
            let spots = crate::plan_views::label_spots(&plans);
            for (file, view) in drawn.iter().zip(&views) {
                let camera = view.camera(aspect, |_, _| 0.0);
                let on = crate::mass_views::spots_on(&spots, &camera, size);
                let image = image::open(file)?.to_rgba8();
                crate::mass_views::labelled(image, &on).save(file)?;
            }
            Printed::json(&json!({ "drawn": drawn, "unread": unread }))
        }
    }
}
