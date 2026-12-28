//! `delvedit floor-plan`: a flow's or old dungeon's floor plan view, its third stage seen whole:
//! every structure drafted for the flow or placed in the old dungeon, each floor's plan at its
//! height with its rooms labelled, as pictures and as a page to turn round in a browser.

use super::{InFlow, Printed, editing_in};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

#[derive(Subcommand, Debug)]
pub enum FloorPlanCommand {
    /// Draws the floor plans whole, from above at each corner and from straight over them, each room
    /// labelled. Prints the files. Changes nothing.
    Overview {
        #[command(flatten)]
        land: InFlow,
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
    /// Writes a page that shows the floor plans whole, each room labelled, to turn, pan and zoom round
    /// in a browser: one file that downloads nothing. Prints the file.
    Viewer {
        #[command(flatten)]
        land: InFlow,
        /// The page's file, such as castle-plans.html.
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Draws the structures from behind a person standing at a pin: in an old dungeon empty, their
    /// floors, walls, stairs and roofs and nothing in them, neither objects nor masses; in a flow on
    /// its Land as it stands. Prints the file. Changes nothing.
    Picture(super::masses::PinArgs),
}

/// The floor plans `land` opens, of an old dungeon or a flow; the id of the place they're drawn in;
/// its name; what of it's drawn; and the plans it couldn't read.
struct Read {
    plans: wanderdelve_render::plans::Plans,
    id: String,
    title: String,
    layer: wanderdelve_ground::Layer,
    unread: Vec<String>,
}

fn read(land: &InFlow, structures: wanderdelve_ground::Layer) -> Result<Read> {
    let editing = editing_in(land)?;
    let (id, title, layer) = match (editing.dungeon(), editing.flow()) {
        (Some(id), _) => {
            let title = crate::dungeons::dungeons(&land.land.folder)
                .ok()
                .and_then(|all| all.into_iter().find(|d| d.id == id))
                .map_or(id.to_string(), |d| d.name);
            (id.to_string(), title, structures)
        }
        (None, Some(flow)) => {
            let named = editing.flows().into_iter().find(|f| f.id == flow);
            let title = named.map_or(flow.to_string(), |f| f.name);
            (editing.land().to_string(), title, wanderdelve_ground::Layer::Play)
        }
        _ => anyhow::bail!("a floor plan view is of a flow: pick one with --flow"),
    };
    let (plans, unread) = editing.dungeon_plans();
    if plans.floors.is_empty() {
        anyhow::bail!("there are no structures to draw: draft them with mass draft");
    }
    Ok(Read {
        plans,
        id,
        title,
        layer,
        unread,
    })
}

pub fn floor_plan(command: FloorPlanCommand) -> Result<Printed> {
    use wanderdelve_ground::Layer;
    match command {
        FloorPlanCommand::Picture(pin) => {
            let r = read(&pin.land, Layer::Structures)?;
            let folder = &pin.land.land.folder;
            let world = wanderdelve_world::World::open_among(folder, &pin.packages)
                .map_err(|e| anyhow::anyhow!("couldn't read {}: {e}", folder.display()))?;
            let drawn = super::masses::from_behind(&pin, &world, &r.id, (Vec::new(), Vec::new()), r.layer)?;
            Printed::json(&json!({ "out": drawn, "floors": r.plans.floors.len(), "unread": r.unread }))
        }
        FloorPlanCommand::Viewer { land, out } => {
            let r = read(&land, Layer::Bare)?;
            let mut scene = crate::plan_views::scene(&r.plans);
            let editing = editing_in(&land)?;
            let masses = editing.masses().map_err(anyhow::Error::msg)?;
            let groups = editing.groups().map_err(anyhow::Error::msg)?;
            let name = |id: &str| crate::mass_views::mass_name(&masses, id);
            crate::group_views::add_groups(&mut scene, &groups, name);
            let title = format!("{}: floor plans", r.title);
            std::fs::write(&out, crate::scene_page::page(&title, &scene))?;
            Printed::json(&json!({ "out": out, "unread": r.unread }))
        }
        FloorPlanCommand::Overview {
            land,
            out,
            size,
            packages,
        } => {
            use wanderdelve_render::views::{Drawing, Shown};
            let r = read(&land, Layer::Bare)?;
            let folder = &land.land.folder;
            let world = wanderdelve_world::World::open_among(folder, &packages)
                .map_err(|e| anyhow::anyhow!("couldn't read {}: {e}", folder.display()))?;
            let aspect = size.0 as f32 / size.1 as f32;
            let views = crate::mass_views::overview_of(&crate::plan_views::points(&r.plans), aspect);
            let how = Drawing {
                size,
                fogged: false,
                time: None,
                sky: None,
                own: false,
                settings: Default::default(),
            };
            let shown = Shown {
                figures: Vec::new(),
                shapes: wanderdelve_render::plans::shapes(&r.plans),
                layer: r.layer,
                floors: Vec::new(),
            };
            let gpu = wanderdelve_render::Gpu::headless()?;
            let drawn = wanderdelve_render::views::draw_shown(&gpu, &world, &r.id, &views, &out, how, shown)?;
            let spots = crate::plan_views::label_spots(&r.plans);
            for (file, view) in drawn.iter().zip(&views) {
                let camera = view.camera(aspect, |_, _| 0.0);
                let on = crate::mass_views::spots_on(&spots, &camera, size);
                let image = image::open(file)?.to_rgba8();
                crate::mass_views::labelled(image, &on).save(file)?;
            }
            Printed::json(&json!({ "drawn": drawn, "unread": r.unread }))
        }
    }
}
