//! The commands that shape the ground and its water.

use super::{Among, InFlow, OnLand, Printed, editing, opened_among, opened_among_in, place, saved};
use crate::ops::Op;
use crate::river::River;
use crate::water::{Kind, Lake};
use anyhow::{Result, anyhow};
use clap::Subcommand;
use serde_json::{Value, json};

/// What `water` does.
#[derive(Subcommand, Debug)]
pub enum WaterCommand {
    /// Floods still water at LEVEL feet out from a point, over each cell joined to it whose lowest
    /// corner is under the level, and saves the Land. Refuses water that would spill off the
    /// ground, spread more than a mile, or share a 64 ft square with water at another level.
    /// Prints the cells changed.
    Fill {
        #[command(flatten)]
        land: OnLand,
        /// Where it starts, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its surface, feet.
        #[arg(long, allow_hyphen_values = true)]
        level: f64,
        #[arg(long, value_enum, default_value_t)]
        kind: Kind,
    },
    /// Takes away the water joined to a point, and saves the Land.
    Drain {
        #[command(flatten)]
        land: OnLand,
        /// A point in the water, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
    },
    /// Sets a stretch of river along a line drawn downstream, and saves the Land. Its water stands
    /// at one level within reach of the line, where the ground's lower, and runs along it. It stops
    /// at the edge of each 64 ft square with other water or the sea in it, so draw it on into the
    /// lake it leaves and the water it ends in. Make a river of stretches, each a little lower than
    /// the one before. Prints the corners and cells changed and how it measures up.
    River {
        #[command(flatten)]
        land: OnLand,
        /// A point down its middle, X,Z in feet, from upstream. Give two or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// How far from the line its water can be, feet, 8 to 400.
        #[arg(long, default_value_t = crate::river::REACH_FT)]
        reach: f64,
        /// Its surface, feet; 4 ft over the lowest ground within reach without it.
        #[arg(long, allow_hyphen_values = true)]
        level: Option<f64>,
        /// How fast it runs in the middle, feet a second, 15.75 at most.
        #[arg(long, default_value_t = crate::river::SPEED)]
        speed: f64,
        /// Digs its bed along the line first, this many feet under its level, 20 at most.
        #[arg(long)]
        bed: Option<f64>,
        /// Where its water starts from, X,Z in feet; the lowest ground within reach without it.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Dries the river within reach in place of setting it, and no other water.
        #[arg(long, conflicts_with_all = ["level", "bed", "at", "plan"])]
        dry: bool,
        /// Places a waterfall of this shape, such as plunge or curtain, where it drops to the water
        /// at its foot, scaled to the drop. Needs --packages.
        #[arg(long, requires = "packages", conflicts_with = "dry")]
        fall: Option<String>,
        #[command(flatten)]
        among: Among,
        /// Says how it would measure up and changes nothing.
        #[arg(long)]
        plan: bool,
    },
    /// Sets still water inside an outline, and saves the Land: the ground inside lower than its
    /// level, joined to where it starts, goes wet, and other water inside dries but the sea. Refuses
    /// water that would share a 64 ft square with the sea, or with other water outside the outline.
    /// Prints the cells changed and how it measures up.
    Lake {
        #[command(flatten)]
        land: OnLand,
        /// A point round where it can be, X,Z in feet. Give three or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// Its surface, feet.
        #[arg(long, allow_hyphen_values = true, required_unless_present_any = ["dry", "plan"])]
        level: Option<f64>,
        #[arg(long, value_enum, default_value_t)]
        kind: Kind,
        /// Where it starts from, X,Z in feet; the lowest ground inside without it.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: Option<[f64; 2]>,
        /// Dries the water inside in place of setting it, but for the sea.
        #[arg(long, conflicts_with_all = ["level", "at", "plan"])]
        dry: bool,
        /// Says how it would measure up and changes nothing. Without --level, it's how high the
        /// ground inside is.
        #[arg(long)]
        plan: bool,
    },
    /// Wets the dry cells in an area at the level of the water in their 64 ft square, or with --dry
    /// dries the wet ones, and saves the Land. Never the sea.
    Wet {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        area: WaterArea,
        #[arg(long)]
        dry: bool,
    },
    /// Sets how the water in an area runs, and saves the Land. Never the sea.
    Flow {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        area: WaterArea,
        /// The way it runs, degrees from east toward south.
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        direction: f64,
        /// How fast, feet a second, 0 for still and 15.75 at most.
        #[arg(long)]
        speed: f64,
    },
    /// Digs small pools scattered in a circle, for swamps and marshes, fills them, and saves the
    /// Land. They keep off steep ground, water and each other.
    Pools {
        #[command(flatten)]
        land: OnLand,
        /// The circle's middle, X,Z in feet.
        #[arg(long, value_parser = place, allow_hyphen_values = true)]
        at: [f64; 2],
        /// Its radius, feet.
        #[arg(long)]
        radius: f64,
        /// The most it digs.
        #[arg(long, default_value_t = crate::pools::COUNT)]
        count: u32,
        /// About how wide each is, feet, 32 to 240.
        #[arg(long, default_value_t = crate::pools::SIZE_FT)]
        size: f64,
        /// Picks where they go.
        #[arg(long, default_value_t = 1)]
        seed: u32,
        /// Their kind of water. Without it, they're swamp where most of the circle has a biome for
        /// wet ground, which needs --packages, and otherwise ponds.
        #[arg(long, value_enum)]
        kind: Option<Kind>,
        #[command(flatten)]
        among: Among,
    },
    /// Shelves the sea floor up toward the shore in an area, and saves the Land. Only raises ground
    /// under the sea, never out of it, so the coast stays put.
    Shallows {
        #[command(flatten)]
        land: OnLand,
        #[command(flatten)]
        area: WaterArea,
        /// How far out from the shore they reach, feet.
        #[arg(long, default_value_t = crate::shallows::WIDTH_FT)]
        width: f64,
        /// How deep they are at the shore, feet.
        #[arg(long, default_value_t = crate::shallows::DEPTH_FT)]
        depth: f64,
        /// How far they ease out over at the area's edge, feet.
        #[arg(long, default_value_t = crate::shallows::FADE_FT)]
        fade: f64,
    },
    /// Digs a channel for water to follow along a line, from upstream, and saves the Land. Its floor
    /// follows the ground down, runs level through rises and never climbs, with 45° banks.
    Dig {
        #[command(flatten)]
        land: OnLand,
        /// A point along it, X,Z in feet, from upstream. Give two or more.
        #[arg(long = "point", value_parser = place, allow_hyphen_values = true, required = true)]
        points: Vec<[f64; 2]>,
        /// How wide its floor is, feet.
        #[arg(long, default_value_t = crate::ops::DIG_WIDTH_FT)]
        width: f64,
        /// How far under the ground its floor runs, feet.
        #[arg(long, default_value_t = crate::ops::DIG_DEPTH_FT)]
        depth: f64,
        /// Refuses to cut further than this under the ground, feet.
        #[arg(long, default_value_t = crate::ops::DIG_MOST_FT)]
        max_depth: f64,
    },
}

/// An area of water: inside an outline, or a circle.
#[derive(clap::Args, Debug)]
pub struct WaterArea {
    /// A point round the area, X,Z in feet. Give three or more, or --at and --radius.
    #[arg(long = "point", value_parser = place, allow_hyphen_values = true, conflicts_with = "at")]
    points: Vec<[f64; 2]>,
    /// A circle's middle, X,Z in feet.
    #[arg(long, value_parser = place, allow_hyphen_values = true, requires = "radius", required_unless_present = "points")]
    at: Option<[f64; 2]>,
    /// Its radius, feet.
    #[arg(long, requires = "at")]
    radius: Option<f64>,
}

impl WaterArea {
    fn points(&self) -> Option<Vec<[f64; 2]>> {
        (!self.points.is_empty()).then(|| self.points.clone())
    }
}

/// Erodes `area` of the Land, or all of it, in `pass` for `amount` steps, saying how far along it
/// is, and saves it.
pub(super) fn erode(
    land: &OnLand,
    area: Option<Vec<[f64; 2]>>,
    pass: crate::erosion::Pass,
    amount: u32,
) -> anyhow::Result<Printed> {
    crate::erosion::check(area.as_deref(), amount).map_err(anyhow::Error::msg)?;
    let mut editing = editing(land)?;
    let mut said = -1;
    let mut changes = editing
        .terrain()
        .read(|ground| {
            crate::erosion::changes(ground, area.as_deref(), pass, amount, &mut |p| {
                let now = (p * 20.0).floor() as i32;
                if now > said {
                    said = now;
                    eprintln!("eroding: {}%", now * 5);
                }
                true
            })
        })
        .map_err(anyhow::Error::msg)?
        .unwrap_or_default();
    editing.spare_caves(&mut changes);
    let changed = editing.apply_changes(&changes).map_err(anyhow::Error::msg)?;
    saved(editing, json!({ "changed": changed }))
}

/// Runs a list of operations in order. The ground, location and cave operations work on one copy
/// of the Land, saved once after every one has succeeded. Any other command runs as it would on
/// its own and saves as it goes, so the copy is saved before one runs and read again after. One
/// that fails stops the list: what each saved before it did is printed, with those whose copy
/// went unsaved, then which failed and why.
pub(super) fn run_ops(at: &InFlow, among: &Among, list: Vec<Value>) -> Result<Printed> {
    let folder = at.land.folder.to_string_lossy().into_owned();
    let packages = among.packages.as_ref().map(|p| p.to_string_lossy().into_owned());
    let given = super::batch::Given {
        folder: &folder,
        land: at.land.key.as_deref(),
        flow: at.flow.as_deref(),
        packages: packages.as_deref(),
    };
    let mut open: Option<(crate::Editing, crate::locations::LocationBatch)> = None;
    let close = |open: &mut Option<(crate::Editing, crate::locations::LocationBatch)>| -> Result<()> {
        if let Some((mut e, batch)) = open.take() {
            batch.finish(&mut e).map_err(anyhow::Error::msg)?;
            e.save().map_err(anyhow::Error::msg)?;
        }
        Ok(())
    };
    let mut changed = vec![];
    // How many of `changed` are saved: those before the open copy.
    let mut saved = 0;
    for (i, v) in list.into_iter().enumerate() {
        let apply = || -> Result<Value> {
            let action = v["op"].as_str().ok_or_else(|| anyhow!("give an op"))?;
            if !ground_op(action) && !crate::cave_ops::OPS.contains(&action) && !location_op(action, &v) {
                let words = super::batch::command_words(action)
                    .ok_or_else(|| anyhow!("there's no operation or command {action:?}"))?;
                close(&mut open)?;
                saved = i;
                return super::batch::command(&words, &v, &given);
            }
            if open.is_none() {
                open = Some((opened_among_in(at, among)?, Default::default()));
            }
            let (e, batch) = open.as_mut().expect("opened");
            if location_op(action, &v) {
                return Ok(json!({"location":batch.apply(e,&v).map_err(anyhow::Error::msg)?}));
            }
            if crate::cave_ops::OPS.contains(&action) {
                let done = e
                    .cave_op(&super::clockwise::cave_op(v))
                    .map_err(anyhow::Error::msg)?;
                return Ok(super::clockwise::caves(done));
            }
            let op: Op = serde_json::from_value(ridge_words(v)?)?;
            op.check().map_err(anyhow::Error::msg)?;
            Ok(json!(e.apply(&op).map_err(anyhow::Error::msg)?))
        };
        match apply() {
            Ok(done) => {
                changed.push(done);
                if open.is_none() {
                    saved = changed.len();
                }
            }
            Err(err) => return Err(stopped(&changed, saved, format!("operation {}: {err:#}", i + 1))),
        }
    }
    if let Err(err) = close(&mut open) {
        let why = format!("saving operations {} to {}: {err:#}", saved + 1, changed.len());
        return Err(stopped(&changed, saved, why));
    }
    let value = if changed.len() == 1 {
        changed.remove(0)
    } else {
        Value::Array(changed)
    };
    Printed::json(&json!({"changed":value}))
}

/// A list stopped for `why`, with what its operations did, the first `saved` of them saved.
fn stopped(changed: &[Value], saved: usize, why: String) -> anyhow::Error {
    let number = |(i, changed): (usize, &Value)| json!({"operation": i + 1, "changed": changed});
    let done: Vec<Value> = changed.iter().enumerate().take(saved).map(number).collect();
    let unsaved: Vec<Value> = changed.iter().enumerate().skip(saved).map(number).collect();
    let mut printed = json!({ "done": done });
    if !unsaved.is_empty() {
        printed["unsaved"] = Value::Array(unsaved);
    }
    let done = serde_json::to_string_pretty(&printed).unwrap_or_default();
    super::Stopped { done, why }.into()
}

/// A ridge operation with the `ridge` command's `point` words, each as `--point` takes it, turned
/// into the points the operation reads. Any other is as it was.
fn ridge_words(mut v: Value) -> Result<Value> {
    if v["op"] != "ridge" {
        return Ok(v);
    }
    let Some(words) = v.as_object_mut().and_then(|o| o.remove("point")) else {
        return Ok(v);
    };
    let words = match words {
        Value::Array(list) => list,
        one => vec![one],
    };
    let points = words
        .iter()
        .map(|w| {
            let w = w
                .as_str()
                .ok_or_else(|| anyhow!("give each point as the ridge command does"))?;
            super::peak(w).map_err(anyhow::Error::msg)
        })
        .collect::<Result<Vec<_>>>()?;
    v["points"] = serde_json::to_value(points)?;
    Ok(v)
}

/// Whether `action` with options `v` is one of the locations' operations.
fn location_op(action: &str, v: &Value) -> bool {
    matches!(action, "locationSet" | "locationAdd" | "locationRemove")
        || (matches!(action, "set" | "add" | "remove") && v["table"] == "locations")
}

/// Whether `action` names one of the ground's brush operations, as `Op` reads them. A command of
/// the same name is that command instead, unless it's the same operation.
pub(super) fn ground_op(action: &str) -> bool {
    use clap::CommandFactory;
    let command = super::Cli::command().find_subcommand(action).is_some();
    if command && !super::batch::SAME_AS_COMMANDS.contains(&action) {
        return false;
    }
    match serde_json::from_value::<Op>(json!({ "op": action })) {
        Ok(_) => true,
        Err(e) => !e.to_string().contains("unknown variant"),
    }
}

/// Runs brush operation `op` on the Land, and saves it.
pub(super) fn apply_op(land: &OnLand, op: Op) -> Result<Printed> {
    let refused = |e: String| anyhow!("operation 1: {e}");
    op.check().map_err(refused)?;
    let mut editing = editing(land)?;
    let changed = editing.apply(&op).map_err(refused)?;
    saved(editing, json!({ "changed": changed }))
}

/// Sets `river`, with a fall at its foot if asked, and saves the Land, or with `plan` only
/// measures it.
pub(super) fn river(
    land: &OnLand,
    among: &Among,
    fall: Option<&str>,
    river: River,
    plan: bool,
) -> Result<Printed> {
    river.check().map_err(anyhow::Error::msg)?;
    let mut editing = if fall.is_some() {
        opened_among(land, among)?
    } else {
        editing(land)?
    };
    if river.dry {
        let changed = editing.apply(&Op::River(river)).map_err(anyhow::Error::msg)?;
        editing.save().map_err(anyhow::Error::msg)?;
        return Printed::json(&json!({ "changed": changed }));
    }
    let measured = editing.measure_river(&river).map_err(anyhow::Error::msg)?;
    let fall = fall.map(|shape| editing.fall_at(&river, shape)).transpose();
    let fall = fall.map_err(anyhow::Error::msg)?;
    let mut said = json!({ "river": measured });
    if !plan {
        said["changed"] = json!(editing.apply(&Op::River(river)).map_err(anyhow::Error::msg)?);
    }
    if let Some(mut falls) = fall {
        if !plan {
            falls = falls
                .into_iter()
                .map(|f| editing.place_object(f))
                .collect::<Result<_, _>>()
                .map_err(anyhow::Error::msg)?;
        }
        said["falls"] = json!(falls);
    }
    if !plan {
        editing.save().map_err(anyhow::Error::msg)?;
    }
    Printed::json(&said)
}

/// Runs a `water` command.
pub(super) fn water(command: WaterCommand) -> Result<Printed> {
    match command {
        WaterCommand::Fill {
            land,
            at,
            level,
            kind,
        } => apply_op(&land, Op::Fill { at, level, kind }),
        WaterCommand::Drain { land, at } => apply_op(&land, Op::Drain { at }),
        WaterCommand::River {
            land,
            points,
            reach,
            level,
            speed,
            bed,
            at,
            dry,
            fall,
            among,
            plan,
        } => river(
            &land,
            &among,
            fall.as_deref(),
            River {
                points,
                reach,
                level,
                speed,
                bed,
                at,
                dry,
            },
            plan,
        ),
        WaterCommand::Lake {
            land,
            points,
            level,
            kind,
            at,
            dry,
            plan,
        } => {
            let lake = Lake {
                points,
                level,
                kind,
                at,
                dry,
            };
            let mut e = editing(&land)?;
            let measured = if dry {
                None
            } else {
                Some(e.measure_lake(&lake).map_err(anyhow::Error::msg)?)
            };
            if plan {
                return Printed::json(&json!({ "lake": measured }));
            }
            let changed = e.apply(&Op::Lake(lake)).map_err(anyhow::Error::msg)?;
            e.save().map_err(anyhow::Error::msg)?;
            match measured {
                Some(m) => Printed::json(&json!({ "changed": changed, "lake": m })),
                None => Printed::json(&json!({ "changed": changed })),
            }
        }
        WaterCommand::Wet { land, area, dry } => apply_op(
            &land,
            Op::Wet {
                points: area.points(),
                at: area.at,
                radius: area.radius,
                wet: !dry,
            },
        ),
        WaterCommand::Flow {
            land,
            area,
            direction,
            speed,
        } => apply_op(
            &land,
            Op::WaterFlow {
                points: area.points(),
                at: area.at,
                radius: area.radius,
                direction,
                speed,
            },
        ),
        WaterCommand::Pools {
            land,
            at,
            radius,
            count,
            size,
            seed,
            kind,
            among,
        } => {
            let mut e = opened_among(&land, &among)?;
            let op = Op::Pools {
                at,
                radius,
                count,
                size,
                seed,
                kind,
            };
            let changed = e.apply(&op).map_err(anyhow::Error::msg)?;
            saved(e, json!({ "changed": changed }))
        }
        WaterCommand::Shallows {
            land,
            area,
            width,
            depth,
            fade,
        } => apply_op(
            &land,
            Op::Shallows {
                points: area.points(),
                at: area.at,
                radius: area.radius,
                width,
                depth,
                fade,
            },
        ),
        WaterCommand::Dig {
            land,
            points,
            width,
            depth,
            max_depth,
        } => apply_op(
            &land,
            Op::Dig {
                points,
                width,
                depth,
                max_depth,
            },
        ),
    }
}
