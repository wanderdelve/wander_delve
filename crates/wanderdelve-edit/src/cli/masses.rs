//! The commands for a flow's or old dungeon's masses, the second stage of designing a dungeon: plain
//! boxes and rounds made from its graph's spaces, and markings where doors, stairs, ladders and holes
//! between them will go.

use super::dungeon_flows::{At, at};
use super::placing::point;
use super::{InFlow, Printed, editing_in, saved};
use crate::masses::{Cut, MarkChange, MarkEnd, MarkKind, MassChange, MassType};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

/// What `mass` does, in the flow `--flow` names on a Land, or in the old dungeon `--dungeon` names.
/// A mass is picked by its id.
#[derive(Subcommand, Debug)]
pub enum MassCommand {
    /// Lists the masses and markings as JSON. Changes nothing.
    List {
        #[command(flatten)]
        land: InFlow,
    },
    /// Adds a mass, a box with --size or a round with --radius, and saves. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        name: String,
        #[command(flatten)]
        settings: MassSettings,
    },
    /// Changes what's given of a mass, and saves. --size makes it a box and --radius a round.
    /// Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        settings: MassSettings,
    },
    /// Takes a mass away, with the markings to and from it, and saves.
    Remove {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
    },
    /// Markings, each where a door, stairs, a hole or a gap between two masses will go.
    #[command(subcommand)]
    Mark(MarkCommand),
    /// Drafts structure plans from the structure masses, a plan for each structure they name, and
    /// places each new one where its masses are. Prints each plan, and what the draft couldn't
    /// settle. A structure already drafted is left alone unless `--replace` is given.
    Draft {
        #[command(flatten)]
        land: InFlow,
        /// Drafts again the structures already drafted, losing what's changed in them since.
        #[arg(long)]
        replace: bool,
    },
    /// Takes what the draft couldn't settle about a mass, marking or structure off the not-ready
    /// list, once it's been seen to by hand in the plan.
    Settled {
        #[command(flatten)]
        land: InFlow,
        /// The mass, marking or structure it's about.
        #[arg(long)]
        id: String,
    },
    /// Writes a page that shows the masses whole, labelled, to turn, pan and zoom round in a
    /// browser: one file that downloads nothing. Prints the file.
    Viewer {
        #[command(flatten)]
        land: InFlow,
        /// The page's file, such as castle.html.
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Draws the masses whole, from above at each corner and from straight over them, each mass
    /// labelled with its name. On a Land they stand on its ground. Prints the files. Changes nothing.
    Overview(OverviewArgs),
    /// Draws the masses as play does, from behind a person standing at a pin, to see their size
    /// round someone. On a Land the person stands on its ground or a mass's floor. Prints the file.
    /// Changes nothing.
    Picture(PinArgs),
}

/// Where a picture from behind a person is drawn from, and what it's drawn among.
#[derive(clap::Args, Debug)]
pub struct PinArgs {
    #[command(flatten)]
    pub land: InFlow,
    /// Where the person stands, X,Y,Z in feet.
    #[arg(long, value_parser = point, allow_hyphen_values = true)]
    pub at: [f64; 3],
    /// Which way they and the camera face, degrees: 0 looks toward +z, 90 toward +x.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub yaw: f64,
    /// How far behind them the camera stands, feet.
    #[arg(long, default_value_t = BACK_FT)]
    pub back: f64,
    /// The PNG to write.
    #[arg(long)]
    pub out: std::path::PathBuf,
    /// The picture's size, WIDTHxHEIGHT.
    #[arg(long, default_value = "1280x720", value_parser = super::size)]
    pub size: (u32, u32),
    /// The installed packages it's drawn among: the newest of each it depends on.
    #[arg(long, default_value = "packages")]
    pub packages: std::path::PathBuf,
}

/// What `mass overview` draws: views of the masses whole.
#[derive(clap::Args, Debug)]
pub struct OverviewArgs {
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
}

/// How far behind the person a picture's camera stands, and how far over their feet, ft, and how
/// far it looks down, degrees: about where play's camera starts.
const BACK_FT: f64 = 18.0;
const OVER_FT: f64 = 9.0;
const DOWN_DEG: f32 = 15.0;

/// What to set of a mass.
#[derive(clap::Args, Debug)]
pub struct MassSettings {
    /// What it is: structure, cave or surface. A surface mass, such as a clearing, is open to the
    /// sky and has no height. A new one is a structure unless it says.
    #[arg(long = "type", value_name = "TYPE", value_parser = MassType::named)]
    kind: Option<MassType>,
    /// The graph space it's made from; empty takes it away.
    #[arg(long)]
    space: Option<String>,
    /// The name of the structure its draft floor plan goes in; empty puts it back in the dungeon's
    /// usual one.
    #[arg(long)]
    structure: Option<String>,
    /// The middle of its floor, in feet: X,Z on the ground there, or X,Y,Z. A surface mass given a
    /// Y is lifted to it, which says the ground is to come up there; X,Z puts it back on the ground.
    #[arg(long, value_parser = at, allow_hyphen_values = true)]
    at: Option<At>,
    /// A box's width along x and depth along z before it turns, W,D in feet.
    #[arg(long, value_parser = size)]
    size: Option<[f64; 2]>,
    /// A round's radius, in feet.
    #[arg(long)]
    radius: Option<f64>,
    /// From its floor up to its ceiling, in feet. Not for a surface mass.
    #[arg(long)]
    height: Option<f64>,
    /// Degrees it's turned about its middle.
    #[arg(long)]
    turn: Option<f64>,
    /// A straight cut across it, TOWARD,AT: it keeps what's no further than AT feet from its middle
    /// toward TOWARD degrees (0 toward +z, 90 toward +x), so a negative AT keeps only the far strip.
    /// Empty takes it away.
    #[arg(long, value_parser = cut, allow_hyphen_values = true)]
    cut: Option<CutArg>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
}

impl MassSettings {
    fn change(self, name: Option<String>) -> MassChange {
        MassChange {
            name,
            kind: self.kind,
            space: self.space,
            structure: self.structure,
            at: self.at.map(|a| a.0),
            size: self.size,
            radius: self.radius,
            height: self.height,
            turn: self.turn,
            cut: self.cut.map(|c| c.0),
            note: self.note,
        }
    }
}

/// What `mass mark` does. A marking is picked by its id.
#[derive(Subcommand, Debug)]
pub enum MarkCommand {
    /// Adds a marking from a point in one mass to a point in another, and saves. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        /// Its first end, MASS:X,Y,Z: a mass's id, and a point in it or on its wall, floor or ceiling.
        #[arg(long, value_parser = mark_end)]
        from: MarkEnd,
        /// Its other end, MASS:X,Y,Z.
        #[arg(long, value_parser = mark_end)]
        to: MarkEnd,
        #[command(flatten)]
        settings: MarkSettings,
    },
    /// Changes what's given of a marking, and saves. Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
        /// Its first end, MASS:X,Y,Z.
        #[arg(long, value_parser = mark_end)]
        from: Option<MarkEnd>,
        /// Its other end, MASS:X,Y,Z.
        #[arg(long, value_parser = mark_end)]
        to: Option<MarkEnd>,
        #[command(flatten)]
        settings: MarkSettings,
    },
    /// Takes a marking away, and saves.
    Remove {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
    },
}

/// What to set of a marking.
#[derive(clap::Args, Debug)]
pub struct MarkSettings {
    /// What will go there: door, stairs, ladder, hole or gap. A new one is a door unless it says.
    #[arg(long, value_parser = MarkKind::named)]
    kind: Option<MarkKind>,
    /// The graph path it stands for; empty takes it away.
    #[arg(long)]
    path: Option<String>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
}

impl MarkSettings {
    fn change(self, from: Option<MarkEnd>, to: Option<MarkEnd>) -> MarkChange {
        MarkChange {
            kind: self.kind,
            path: self.path,
            from,
            to,
            note: self.note,
        }
    }
}

/// A box's size given as W,D, in feet.
fn size(text: &str) -> Result<[f64; 2], String> {
    let bad = || "give a size as W,D in feet".to_string();
    let (w, d) = text.split_once(',').ok_or_else(bad)?;
    let parse = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Ok([parse(w).ok_or_else(bad)?, parse(d).ok_or_else(bad)?])
}

/// A mass's cut as given, or None to take it away.
#[derive(Clone, Debug)]
struct CutArg(Option<Cut>);

/// A mass's cut given as TOWARD,AT, or nothing to take it away.
fn cut(text: &str) -> Result<CutArg, String> {
    if text.trim().is_empty() {
        return Ok(CutArg(None));
    }
    let bad = || "give a cut as TOWARD,AT: degrees, and feet from its middle".to_string();
    let (toward, at) = text.split_once(',').ok_or_else(bad)?;
    let parse = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    Ok(CutArg(Some(Cut {
        toward: parse(toward).ok_or_else(bad)?,
        at: parse(at).ok_or_else(bad)?,
    })))
}

/// A marking's end given as MASS:X,Y,Z.
fn mark_end(text: &str) -> Result<MarkEnd, String> {
    let (mass, at) = text
        .split_once(':')
        .ok_or("give an end as MASS:X,Y,Z, a mass's id and a point in it")?;
    Ok(MarkEnd {
        mass: mass.trim().to_string(),
        at: point(at)?,
    })
}

/// Runs a `mass` command.
pub(super) fn mass(command: MassCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        MassCommand::List { land } => {
            let editing = editing_in(&land)?;
            let masses = editing.masses().map_err(msg)?;
            let marks = editing.marks().map_err(msg)?;
            Printed::json(&json!({ "masses": masses, "marks": marks }))
        }
        MassCommand::Add { land, name, settings } => {
            let mut editing = editing_in(&land)?;
            let m = editing.add_mass(&name, &settings.change(None)).map_err(msg)?;
            saved(editing, serde_json::to_value(m)?)
        }
        MassCommand::Change {
            land,
            id,
            name,
            settings,
        } => {
            let mut editing = editing_in(&land)?;
            let m = editing.change_mass(&id, &settings.change(name)).map_err(msg)?;
            saved(editing, serde_json::to_value(m)?)
        }
        MassCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_mass(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
        MassCommand::Mark(c) => mark(c),
        MassCommand::Picture(pin) => {
            let seen = read_masses(&pin.land, &pin.packages)?;
            let (masses, marks) = (seen.masses.len(), seen.marks.len());
            let drawn = from_behind(
                &pin,
                &seen.world,
                &seen.id,
                (seen.shapes, seen.floors),
                seen.layer,
            )?;
            Printed::json(&json!({ "out": drawn, "masses": masses, "marks": marks }))
        }
        MassCommand::Overview(args) => overview(&args),
        MassCommand::Draft { land, replace } => draft(&land, replace),
        MassCommand::Settled { land, id } => settled(&land, &id),
        MassCommand::Viewer { land, out } => {
            let editing = editing_in(&land)?;
            let masses = editing.masses().map_err(msg)?;
            if masses.is_empty() {
                anyhow::bail!("there are no masses to show");
            }
            let marks = editing.marks().map_err(msg)?;
            let title = match (editing.dungeon(), editing.flow()) {
                (Some(id), _) => crate::dungeons::dungeons(&land.land.folder)
                    .ok()
                    .and_then(|all| all.into_iter().find(|d| d.id == id))
                    .map_or(id.to_string(), |d| d.name),
                (None, flow) => {
                    let flow = flow.unwrap_or_default();
                    let named = editing.flows().into_iter().find(|f| f.id == flow);
                    named.map_or(flow.to_string(), |f| f.name)
                }
            };
            let groups = editing.groups().map_err(msg)?;
            let page = crate::mass_views::viewer(&title, &masses, &marks, &groups);
            std::fs::write(&out, page)?;
            Printed::json(&json!(out))
        }
    }
}

/// What the masses' pictures draw: the place, as a World among the packages sees it, by the id it's
/// drawn by; the masses and markings; the shapes they're drawn with; the floors to stand on that the
/// place doesn't keep, as slabs' records; and what of the place is drawn.
struct Seen {
    world: wanderdelve_world::World,
    id: String,
    masses: Vec<crate::masses::Mass>,
    marks: Vec<crate::masses::Mark>,
    shapes: Vec<wanderdelve_render::shapes::Shape>,
    floors: Vec<serde_json::Value>,
    layer: wanderdelve_ground::Layer,
}

/// The masses `land` opens, in its flow on a Land or in an old dungeon, as the World among
/// `packages` sees them. An old dungeon is drawn as its masses' floors only; a Land is drawn whole,
/// with its flow's masses' floors to stand on too.
fn read_masses(land: &InFlow, packages: &std::path::Path) -> Result<Seen> {
    use anyhow::Context;
    let editing = editing_in(land)?;
    let masses = editing.masses().map_err(anyhow::Error::msg)?;
    let masses: Vec<_> = masses.into_iter().filter(|m| m.refusal().is_none()).collect();
    let marks = editing.marks().map_err(anyhow::Error::msg)?;
    let folder = &land.land.folder;
    let world = wanderdelve_world::World::open_among(folder, packages)
        .with_context(|| format!("couldn't read {}", folder.display()))?;
    let mut shapes = wanderdelve_render::masses::shapes(&masses, &marks);
    let (id, floors, layer) = match editing.dungeon() {
        Some(id) => (id.to_string(), Vec::new(), wanderdelve_ground::Layer::Masses),
        None => {
            let ground = |x: f64, z: f64| editing.terrain.height_at(x, z);
            shapes.extend(wanderdelve_render::masses::outlines(&masses, ground));
            let floors = masses.iter().filter_map(|m| m.floor_slab()).collect();
            (
                editing.land().to_string(),
                floors,
                wanderdelve_ground::Layer::Play,
            )
        }
    };
    Ok(Seen {
        world,
        id,
        masses,
        marks,
        shapes,
        floors,
        layer,
    })
}

/// Views of the masses whole, labelled, into `args.out`.
fn overview(args: &OverviewArgs) -> Result<Printed> {
    use wanderdelve_render::views::{Drawing, Shown};
    let seen = read_masses(&args.land, &args.packages)?;
    if seen.masses.is_empty() {
        anyhow::bail!("there are no masses to draw");
    }
    let (w, h) = args.size;
    let aspect = w as f32 / h as f32;
    let views = crate::mass_views::overview(&seen.masses, aspect);
    let how = Drawing {
        size: args.size,
        fogged: false,
        night: false,
        settings: Default::default(),
    };
    let shown = Shown {
        figures: Vec::new(),
        shapes: seen.shapes,
        layer: seen.layer,
        floors: seen.floors,
    };
    let gpu = wanderdelve_render::Gpu::headless()?;
    let drawn =
        wanderdelve_render::views::draw_shown(&gpu, &seen.world, &seen.id, &views, &args.out, how, shown)?;
    for (file, view) in drawn.iter().zip(&views) {
        let camera = view.camera(aspect, |_, _| 0.0);
        let spots = crate::mass_views::label_spots(&seen.masses, &camera, args.size);
        let image = image::open(file)?.to_rgba8();
        crate::mass_views::labelled(image, &spots).save(file)?;
    }
    Printed::json(&json!(drawn))
}

/// The picture `pin` asks for, drawn from behind a person in place `id` of `world`, showing `layer`
/// of it, and `shapes` and `floors` to stand on that it doesn't keep. Gives the file written.
pub(super) fn from_behind(
    pin: &PinArgs,
    world: &wanderdelve_world::World,
    id: &str,
    (shapes, floors): (Vec<wanderdelve_render::shapes::Shape>, Vec<serde_json::Value>),
    layer: wanderdelve_ground::Layer,
) -> Result<std::path::PathBuf> {
    use anyhow::Context;
    use wanderdelve_render::characters::cast::{Cast, Kit, Unit};
    use wanderdelve_render::views::{Drawing, Shown, View};
    let PinArgs {
        at, yaw, back, size, ..
    } = *pin;
    let out = &pin.out;
    let kit = Kit::read(&world.source.set).context("the packages' models")?;
    let look = json!({});
    let person = Unit {
        id: 1,
        look: &look,
        npc: false,
        variants: 0,
        at,
        yaw: yaw.to_radians(),
        stance: Default::default(),
        act: None,
        hidden: false,
        stealthed: false,
    };
    let figures = Cast::default().frame(&kit, &[person], 0.0);
    let (sin, cos) = yaw.to_radians().sin_cos();
    let view = View {
        name: out.file_stem().map(|s| s.to_string_lossy().into_owned()),
        at: vec![at[0] - sin * back, at[1] + OVER_FT, at[2] - cos * back],
        above: 0.0,
        heading: yaw as f32,
        tilt: -DOWN_DEG,
        fov: 60.0,
    };
    let how = Drawing {
        size,
        fogged: false,
        night: false,
        settings: Default::default(),
    };
    let shown = Shown {
        figures,
        shapes,
        layer,
        floors,
    };
    let gpu = wanderdelve_render::Gpu::headless()?;
    let dir = out.parent().filter(|d| !d.as_os_str().is_empty());
    let dir = dir.unwrap_or(std::path::Path::new("."));
    let drawn = wanderdelve_render::views::draw_shown(&gpu, world, id, &[view], dir, how, shown)?;
    drawn.into_iter().next().context("nothing was drawn")
}

fn mark(command: MarkCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        MarkCommand::Add {
            land,
            from,
            to,
            settings,
        } => {
            let mut editing = editing_in(&land)?;
            let k = editing
                .add_mark(from, to, &settings.change(None, None))
                .map_err(msg)?;
            saved(editing, serde_json::to_value(k)?)
        }
        MarkCommand::Change {
            land,
            id,
            from,
            to,
            settings,
        } => {
            let mut editing = editing_in(&land)?;
            let k = editing
                .change_mark(&id, &settings.change(from, to))
                .map_err(msg)?;
            saved(editing, serde_json::to_value(k)?)
        }
        MarkCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_mark(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

/// The field a drafted plan keeps whom and which structure it was drafted for in.
const DRAFT: &str = "draft";

/// Drafts structure plans from the structure masses `land` opens, in a flow or an old dungeon,
/// writes them, and places the new ones.
fn draft(land: &InFlow, replace: bool) -> Result<Printed> {
    use crate::catalog_definitions::Definition;
    use serde_json::Value;
    let msg = anyhow::Error::msg;
    let first = editing_in(land)?;
    let masses = first.masses().map_err(msg)?;
    let owner = owner(&first)?;
    if masses.is_empty() {
        anyhow::bail!("there are no masses to draft from");
    }
    let marks = first.marks().map_err(msg)?;
    let (wall, usual) = match (first.dungeon(), first.flow()) {
        (Some(id), _) => {
            let row = crate::dungeons::dungeons(&land.land.folder)
                .map_err(msg)?
                .into_iter()
                .find(|d| d.id == id)
                .ok_or_else(|| anyhow::anyhow!("there's no dungeon {id}"))?;
            (row.wall_width, row.name)
        }
        (None, flow) => {
            let flow = flow.unwrap_or_default();
            let named = first.flows().into_iter().find(|f| f.id == flow);
            let name = named.map_or(flow.to_string(), |f| f.name);
            (wanderdelve_world::masses::WALL_WIDTH_FT, name)
        }
    };
    drop(first);
    let (drafts, unsettled) = crate::floor_draft::draft(&masses, &marks, wall, &usual);
    let mark_of = |d: &crate::floor_draft::Draft| {
        let mut mark = owner.clone();
        mark["structure"] = json!(d.structure);
        mark
    };
    // The plans drafted before, each refused unless they're to be drafted again.
    let mut catalog = crate::catalog::Catalog::open(&land.land.folder).map_err(msg)?;
    let mut before = Vec::new();
    for d in &drafts {
        let mark = mark_of(d);
        let found = catalog
            .definitions(Definition::Structure)
            .map_err(msg)?
            .into_iter()
            .find(|n| {
                catalog.definition(Definition::Structure, &n.id).is_ok_and(|f| {
                    f.get(DRAFT)
                        .is_some_and(|d| crate::floor_draft::drafted_for(d, &mark))
                })
            });
        if let Some(n) = &found
            && !replace
        {
            anyhow::bail!(
                "{} is drafted already, as {}: --replace drafts it again, losing what's changed in it since",
                d.structure,
                n.id
            );
        }
        before.push(found.map(|n| n.id));
    }
    // A plan drafted again stands where its anchor now is. It's taken down first, or changing a plan
    // in use would keep the old one standing as a frozen revision.
    let redrafted: Vec<&String> = before.iter().flatten().collect();
    if !redrafted.is_empty() {
        let mut editing = editing_in(land)?;
        let slug = format!("{}:", editing.slug());
        let standing: Vec<String> = editing
            .structures()
            .into_iter()
            .filter(|p| {
                redrafted
                    .iter()
                    .any(|id| p.structure.strip_prefix(&slug).unwrap_or(&p.structure) == id.as_str())
            })
            .map(|p| p.id)
            .collect();
        if !standing.is_empty() {
            editing.remove_structures(&standing).map_err(msg)?;
            editing.save().map_err(msg)?;
        }
        catalog = crate::catalog::Catalog::open(&land.land.folder).map_err(msg)?;
    }
    let mut written = Vec::new();
    let all_unsettled: Vec<Value> = unsettled
        .iter()
        .map(|u| json!({"kind": u.kind, "id": u.id, "why": u.why, "say": u.say}))
        .collect();
    for (d, before) in drafts.iter().zip(&before) {
        let mut fields = d.plan.as_object().cloned().unwrap_or_default();
        let mut kept = mark_of(d);
        // Each draft keeps what wasn't settled in it, till it's settled.
        let own: Vec<Value> = unsettled
            .iter()
            .filter(|u| u.structure == d.structure)
            .map(|u| json!({"kind": u.kind, "id": u.id, "why": u.why, "say": u.say}))
            .collect();
        kept["unsettled"] = json!(own);
        fields.insert(DRAFT.into(), kept);
        let plan = match before {
            Some(id) => catalog.change_definition(Definition::Structure, id, &fields),
            None => catalog.add_definition(Definition::Structure, &d.structure, &fields),
        }
        .map_err(msg)?;
        written.push(plan["id"].as_str().unwrap_or_default().to_string());
    }
    catalog.save().map_err(msg)?;
    let mut editing = editing_in(land)?;
    let mut out = Vec::new();
    for (d, plan) in drafts.iter().zip(&written) {
        let placed = editing.place_structure(plan, &d.at, 0.0).map_err(msg)?;
        out.push(json!({"structure": d.structure, "plan": plan, "placed": placed.id, "at": placed.at}));
    }
    saved(editing, json!({"drafted": out, "unsettled": all_unsettled}))
}

/// Takes what the draft couldn't settle about `id` off the plans drafted for the flow or old
/// dungeon `land` opens, once it's been seen to by hand.
fn settled(land: &InFlow, id: &str) -> Result<Printed> {
    use crate::catalog_definitions::Definition;
    let msg = anyhow::Error::msg;
    let owner = owner(&editing_in(land)?)?;
    let mut catalog = crate::catalog::Catalog::open(&land.land.folder).map_err(msg)?;
    let mut taken = 0;
    for n in catalog.definitions(Definition::Structure).map_err(msg)? {
        let fields = catalog.definition(Definition::Structure, &n.id).map_err(msg)?;
        let Some(draft) = fields
            .get(DRAFT)
            .filter(|d| crate::floor_draft::drafted_for(d, &owner))
        else {
            continue;
        };
        let list = draft["unsettled"].as_array().cloned().unwrap_or_default();
        let kept: Vec<serde_json::Value> = list.iter().filter(|u| u["id"] != json!(id)).cloned().collect();
        if kept.len() == list.len() {
            continue;
        }
        taken += list.len() - kept.len();
        let mut draft = draft.clone();
        draft["unsettled"] = json!(kept);
        let change = serde_json::Map::from_iter([(DRAFT.to_string(), draft)]);
        catalog
            .change_definition(Definition::Structure, &n.id, &change)
            .map_err(msg)?;
    }
    if taken == 0 {
        anyhow::bail!("nothing unsettled is about {id}");
    }
    catalog.save().map_err(msg)?;
    Printed::json(&json!({ "settled": id, "taken": taken }))
}

/// Whom plans are drafted for in `editing`: its old dungeon, or its Land and flow.
fn owner(editing: &crate::Editing) -> Result<serde_json::Value> {
    editing
        .draft_owner()
        .ok_or_else(|| anyhow::anyhow!("masses are in a flow: pick one with --flow"))
}
