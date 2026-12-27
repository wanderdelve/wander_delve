//! The commands for a dungeon's graph: its sections, spaces, paths and routes, the first stage of
//! designing a dungeon.

use super::{InFlow, Printed, editing_in, saved};
use crate::graph::{PathChange, RouteChange, SectionChange, SpaceChange, SpaceKind};
use anyhow::Result;
use clap::Subcommand;
use serde_json::json;

/// What `graph` does, in the dungeon `--dungeon` names.
#[derive(Subcommand, Debug)]
pub enum GraphCommand {
    /// Prints the dungeon's graph as an outline: its sections in order, the spaces in each, the
    /// paths from them, and its routes. Changes nothing.
    Show {
        #[command(flatten)]
        land: InFlow,
        /// Prints its records as JSON in place of the outline.
        #[arg(long)]
        json: bool,
    },
    /// Draws the dungeon's graph as a PNG: a box for each section, side by side in order, holding its
    /// spaces, coloured by kind, with the paths between them, dashed where gated, and a colour for
    /// each route. Prints where it went and its size. Changes nothing.
    Picture {
        #[command(flatten)]
        land: InFlow,
        /// The PNG to write.
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Sections, which hold spaces in order.
    #[command(subcommand)]
    Section(SectionCommand),
    /// Spaces: rooms, clearings, ledges or caverns, each in one section.
    #[command(subcommand)]
    Space(SpaceCommand),
    /// Paths, each joining two spaces.
    #[command(subcommand)]
    Path(PathCommand),
    /// Routes, the ways through that are meant, each its spaces in order.
    #[command(subcommand)]
    Route(RouteCommand),
}

/// What `graph section` does. A section is picked by its id.
#[derive(Subcommand, Debug)]
pub enum SectionCommand {
    /// Adds a section after the others, and saves the dungeon. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        name: String,
        #[arg(long)]
        note: Option<String>,
        /// Where it comes among the sections, from 1. Left out, it comes last.
        #[arg(long)]
        order: Option<u32>,
    },
    /// Changes what's given of a section, and saves the dungeon. Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// Empty takes it away.
        #[arg(long)]
        note: Option<String>,
        /// Where it comes among the sections, from 1.
        #[arg(long)]
        order: Option<u32>,
    },
    /// Takes a section that holds no spaces away, and saves the dungeon.
    Remove {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
    },
}

/// What to set of a space.
#[derive(clap::Args, Debug)]
pub struct SpaceSettings {
    /// What it's for in the run: plain, boss, rest or event.
    #[arg(long, value_parser = SpaceKind::named)]
    kind: Option<SpaceKind>,
    /// How many groups it's to hold.
    #[arg(long)]
    encounters: Option<u32>,
    /// Empty takes it away.
    #[arg(long)]
    note: Option<String>,
    /// The space in its section it comes after; empty puts it first. Left out, a new one goes last.
    #[arg(long)]
    after: Option<String>,
}

impl SpaceSettings {
    fn change(self, name: Option<String>, section: Option<String>) -> SpaceChange {
        SpaceChange {
            name,
            kind: self.kind,
            encounters: self.encounters,
            note: self.note,
            section,
            after: self.after,
        }
    }
}

/// What `graph space` does. A space is picked by its id.
#[derive(Subcommand, Debug)]
pub enum SpaceCommand {
    /// Adds a space to a section, and saves the dungeon. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        /// The section's id.
        #[arg(long)]
        section: String,
        #[arg(long)]
        name: String,
        #[command(flatten)]
        settings: SpaceSettings,
    },
    /// Changes what's given of a space, moving it to another section with --section, and saves the
    /// dungeon. Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// The section it moves to, at its end unless --after says where.
        #[arg(long)]
        section: Option<String>,
        #[command(flatten)]
        settings: SpaceSettings,
    },
    /// Takes a space away, with its paths, out of its section and routes, and saves the dungeon.
    Remove {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
    },
}

/// What `graph path` does. A path is picked by its id.
#[derive(Subcommand, Debug)]
pub enum PathCommand {
    /// Adds a path between two spaces, and saves the dungeon. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        /// The two spaces' ids, A,B.
        #[arg(long, value_parser = two)]
        between: [String; 2],
        /// It starts out not traversable, as behind a portcullis or a locked door.
        #[arg(long)]
        gate: bool,
        #[arg(long)]
        note: Option<String>,
    },
    /// Changes what's given of a path, and saves the dungeon. Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
        /// true when it starts out not traversable, false when it doesn't.
        #[arg(long)]
        gate: Option<bool>,
        /// Empty takes it away.
        #[arg(long)]
        note: Option<String>,
    },
    /// Takes a path away, and saves the dungeon. A route that went by it is left broken there.
    Remove {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
    },
}

/// What `graph route` does. A route is picked by its id.
#[derive(Subcommand, Debug)]
pub enum RouteCommand {
    /// Adds a route, and saves the dungeon. Prints it.
    Add {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        name: String,
        /// Its spaces' ids in order, A,B,C, each step along a path.
        #[arg(long, value_delimiter = ',')]
        spaces: Vec<String>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Changes what's given of a route, and saves the dungeon. Prints it as changed.
    Change {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: Option<String>,
        /// Its spaces' ids in order, A,B,C.
        #[arg(long, value_delimiter = ',')]
        spaces: Option<Vec<String>>,
        /// Empty takes it away.
        #[arg(long)]
        note: Option<String>,
    },
    /// Takes a route away, and saves the dungeon.
    Remove {
        #[command(flatten)]
        land: InFlow,
        #[arg(long)]
        id: String,
    },
}

/// Two ids given as A,B.
fn two(text: &str) -> Result<[String; 2], String> {
    let (a, b) = text.split_once(',').ok_or("give two spaces' ids as A,B")?;
    Ok([a.trim().to_string(), b.trim().to_string()])
}

/// Runs a `graph` command.
pub(super) fn graph(command: GraphCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        GraphCommand::Show { land, json } => {
            let editing = editing_in(&land)?;
            let graph = editing.graph().map_err(msg)?;
            // Masses come to a flow with #736; till then a flow's graph shows without them.
            let masses = editing.masses().unwrap_or_default();
            match json {
                true => Printed::json(&serde_json::to_value(&graph)?),
                false => Ok(Printed {
                    text: crate::graph::outline(&graph, editing.place_name(), &masses),
                    wanting: false,
                }),
            }
        }
        GraphCommand::Picture { land, out } => {
            let editing = editing_in(&land)?;
            let graph = editing.graph().map_err(msg)?;
            let spare = match editing.dungeon() {
                Some(_) => crate::graph_picture::spares(
                    &editing.masses().map_err(msg)?,
                    &editing.marks().map_err(msg)?,
                ),
                None => Vec::new(),
            };
            let image = crate::graph_picture::picture(&graph, editing.place_name(), &spare);
            image.save(&out)?;
            let (width, height) = image.dimensions();
            Printed::json(&json!({ "out": out, "width": width, "height": height }))
        }
        GraphCommand::Section(c) => section(c),
        GraphCommand::Space(c) => space(c),
        GraphCommand::Path(c) => path(c),
        GraphCommand::Route(c) => route(c),
    }
}

fn section(command: SectionCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        SectionCommand::Add {
            land,
            name,
            note,
            order,
        } => {
            let mut editing = editing_in(&land)?;
            let change = SectionChange {
                name: None,
                note,
                order,
            };
            let s = editing.add_graph_section(&name, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(s)?)
        }
        SectionCommand::Change {
            land,
            id,
            name,
            note,
            order,
        } => {
            let mut editing = editing_in(&land)?;
            let change = SectionChange { name, note, order };
            let s = editing.change_graph_section(&id, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(s)?)
        }
        SectionCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_graph_section(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

fn space(command: SpaceCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        SpaceCommand::Add {
            land,
            section,
            name,
            settings,
        } => {
            let mut editing = editing_in(&land)?;
            let change = settings.change(None, None);
            let s = editing.add_graph_space(&section, &name, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(s)?)
        }
        SpaceCommand::Change {
            land,
            id,
            name,
            section,
            settings,
        } => {
            let mut editing = editing_in(&land)?;
            let change = settings.change(name, section);
            let s = editing.change_graph_space(&id, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(s)?)
        }
        SpaceCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_graph_space(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

fn path(command: PathCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        PathCommand::Add {
            land,
            between: [a, b],
            gate,
            note,
        } => {
            let mut editing = editing_in(&land)?;
            let change = PathChange {
                gate: Some(gate),
                note,
            };
            let p = editing.add_graph_path(&a, &b, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        PathCommand::Change { land, id, gate, note } => {
            let mut editing = editing_in(&land)?;
            let p = editing
                .change_graph_path(&id, &PathChange { gate, note })
                .map_err(msg)?;
            saved(editing, serde_json::to_value(p)?)
        }
        PathCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_graph_path(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}

fn route(command: RouteCommand) -> Result<Printed> {
    let msg = anyhow::Error::msg;
    match command {
        RouteCommand::Add {
            land,
            name,
            spaces,
            note,
        } => {
            let mut editing = editing_in(&land)?;
            let change = RouteChange {
                note,
                ..RouteChange::default()
            };
            let r = editing.add_graph_route(&name, &spaces, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(r)?)
        }
        RouteCommand::Change {
            land,
            id,
            name,
            spaces,
            note,
        } => {
            let mut editing = editing_in(&land)?;
            let change = RouteChange { name, spaces, note };
            let r = editing.change_graph_route(&id, &change).map_err(msg)?;
            saved(editing, serde_json::to_value(r)?)
        }
        RouteCommand::Remove { land, id } => {
            let mut editing = editing_in(&land)?;
            editing.remove_graph_route(&id).map_err(msg)?;
            saved(editing, json!({ "removed": id }))
        }
    }
}
