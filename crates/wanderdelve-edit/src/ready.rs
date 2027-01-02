//! What on a Land isn't ready: there, but can't work as it is, after the old editor's not-ready
//! list (`model/notReady.js`, `create/notReadyView.js`).
//!
//! - A road or trail is too steep, or crosses a gap it can't bridge.
//! - A placed mob or NPC can't be what it's set to be, stands where it can't, such as under the
//!   ground or in the wrong place for a creature of water, or has a patrol it can't walk.
//! - A cave network has spots you can't get out of, or to.
//! - A zone has no locations, so play's map fogs it whole.
//! - A portal's end isn't joined to one other, cuts through a wall, or stands near a doorway but
//!   not in it.
//! - A dungeon has no way in, or has a room, mob or NPC you can't walk to from any.
//! - A dungeon's graph has a route that goes between two spaces no path joins.
//! - A switch's condition names something the Land hasn't got, or a unit or object goes by a
//!   switch or fight it hasn't got.
//!
//! And of the package, whatever its Land: a note, a lore entry or something shown to players names
//! a lore entry there isn't, or shows one changed since it was checked against it, the World's
//! origins can't be played as they're offered, or one of its joins can't be.

use serde::Serialize;

use crate::Editing;
use crate::catalog::Catalog;
use crate::outlines::inside;
use crate::roads::Why;

/// A dungeon's design stages, in order, then play: the ways through it, portals and the like.
pub const STAGES: [&str; 6] = ["graph", "masses", "floor-plans", "groups", "units", "play"];

/// How wide or deep an instanced Land's boundary can be before it's noted as unusually big, in feet:
/// one ground chunk.
pub const BIG_FT: f64 = 4096.0;

/// `found`, each put in `stage`.
fn staged(stage: &'static str, found: Vec<Found>) -> impl Iterator<Item = Found> {
    found.into_iter().map(move |f| Found { stage, ..f })
}

/// Something wrong, to list, go to and draw.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    /// What kind of thing it is: road, unit, cave, cave-join, zone, portal, linkstone, ladder, dungeon, room, route, space, mass, path, mark, structure, group, switch, object, lore, origin, join, boundary, or in a zone's review also
    /// hub, quest or object.
    pub kind: &'static str,
    /// Of a dungeon, the design stage it belongs to: one of STAGES.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub stage: &'static str,
    /// On a Land, the flow whose stage it's in, by id.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub flow: String,
    pub id: String,
    pub name: String,
    /// What's wrong, in a word.
    pub why: String,
    /// And in a sentence.
    pub say: String,
    /// What to do about it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fixes: Vec<String>,
    /// Where to go to it, [x, z] ft.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// The lines to draw it by, [x, z] ft.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Vec<[f64; 2]>>,
    /// The spots to ring, [x, y, z] ft.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spots: Vec<[f64; 3]>,
}

impl Editing {
    /// What on the Land isn't ready: its roads, units, caves and their regions, their joins, structures standing
    /// partly in a cave's rock, zones, portals and
    /// Linkstones, in that order, then the mobs that could attack players where they arrive, on an
    /// instanced Land the ways through it, and units naming a group no flow has. Last comes each
    /// flow's design stages in turn, marked with its flow.
    pub fn not_ready(&mut self) -> Result<Vec<Found>, String> {
        let mut out = self.roads_not_ready()?;
        out.extend(self.units_not_ready());
        out.extend(self.switches_not_ready());
        out.extend(self.caves_not_ready());
        out.extend(self.regions_not_ready());
        out.extend(self.joins_not_ready());
        out.extend(self.sunk_not_ready());
        out.extend(self.zones_not_ready());
        out.extend(self.portals_not_ready());
        out.extend(self.portal_places_not_ready());
        out.extend(self.linkstones_not_ready());
        out.extend(self.ladders_not_ready()?);
        out.extend(self.arrivals_not_ready()?);
        out.extend(staged("play", self.dungeon_not_ready()?));
        let groups = self.taken(crate::groups::GROUPS);
        out.extend(staged("units", self.units_in_no_group(&groups)));
        out.extend(self.in_each_flow(|e| {
            let (mut out, units) = e.design_not_ready();
            out.extend(units);
            out
        })?);
        Ok(out)
    }

    /// What isn't ready of the open flow's design stages, staged: its graph,
    /// masses, floor plans and groups, then apart the units its groups find wrong.
    fn design_not_ready(&mut self) -> (Vec<Found>, Vec<Found>) {
        let mut out: Vec<Found> = staged("graph", self.graph_not_ready()).collect();
        out.extend(staged("masses", self.masses_not_ready()));
        out.extend(staged("floor-plans", self.floor_plans_not_ready()));
        let (units, groups): (Vec<Found>, Vec<Found>) = self
            .groups_not_ready()
            .into_iter()
            .partition(|f| f.kind == "unit");
        out.extend(staged("groups", groups));
        (out, staged("units", units).collect())
    }

    /// What `found` finds in each of the Land's flows in turn, each marked with its flow. The flow
    /// picked before is picked again after.
    fn in_each_flow(&mut self, mut found: impl FnMut(&mut Self) -> Vec<Found>) -> Result<Vec<Found>, String> {
        let picked = self.flow().map(str::to_string);
        let mut out = Vec::new();
        for flow in self.flows() {
            self.pick_flow(Some(&flow.id))?;
            let id = &flow.id;
            out.extend(found(self).into_iter().map(|f| Found {
                flow: id.clone(),
                ..f
            }));
        }
        self.pick_flow(picked.as_deref())?;
        Ok(out)
    }

    /// What on the Land is worth a look but doesn't keep it from being ready: of a flow, the
    /// creatures whose group's tags leave them out; of an instanced Land, a boundary unusually
    /// big, and mobs mostly not elite; off one, elites that aren't solo pulls.
    pub fn noted(&mut self) -> Vec<Found> {
        let mut out: Vec<Found> = self.boundary_noted().into_iter().collect();
        out.extend(self.elites_noted());
        out.extend(self.field_elites_noted());
        out.extend(self.units_noted());
        let units = self.in_each_flow(|e| {
            let mut out: Vec<Found> = staged("units", e.groups_noted()).collect();
            out.extend(staged("units", e.tuning_noted()));
            out
        });
        out.extend(units.unwrap_or_default());
        out
    }

    /// Of an instanced Land, a boundary wider or deeper than `BIG_FT`.
    fn boundary_noted(&self) -> Option<Found> {
        let settings = &self.package.lands.get(&self.land)?.settings;
        if !wanderdelve_world::source::is_instanced(settings) {
            return None;
        }
        let boundary = wanderdelve_world::boundary::of_land(settings)?;
        let [x0, z0, x1, z1] = boundary.bounds();
        let (wide, deep) = (x1 - x0, z1 - z0);
        (wide > BIG_FT || deep > BIG_FT).then(|| {
            let mut ring = boundary.points.clone();
            ring.push(boundary.points[0]);
            Found {
                kind: "boundary",
                id: "boundary".into(),
                name: "its boundary".into(),
                why: "big".into(),
                say: format!("it's {wide:.0} by {deep:.0} ft, bigger than most dungeons need"),
                at: Some([(x0 + x1) / 2.0, (z0 + z1) / 2.0]),
                lines: vec![ring],
                ..Found::default()
            }
        })
    }

    /// Of an instanced Land, its mobs that come for players, bosses aside, when fewer than half are
    /// elite: a dungeon's pulls are elite, and the mobs that aren't only dress it. Rings those
    /// that aren't.
    fn elites_noted(&mut self) -> Option<Found> {
        let settings = &self.package.lands.get(&self.land)?.settings;
        if !wanderdelve_world::source::is_instanced(settings) {
            return None;
        }
        let (mut elites, mut others) = (0, Vec::new());
        for u in self.units() {
            if u.is_npc() {
                continue;
            }
            let Some(kind) = self.unit_kind(false, &u.creature) else {
                continue;
            };
            let own = u
                .settings
                .get("classification")
                .and_then(serde_json::Value::as_str);
            let class = own.unwrap_or(&kind.classification);
            if kind.aggro <= 0.0 || class == "boss" {
                continue;
            }
            if class == "elite" {
                elites += 1;
            } else {
                let (x, y, z) = u.at;
                let y = y.or_else(|| self.terrain().height_at(x, z)).unwrap_or(0.0);
                others.push([x, y, z]);
            }
        }
        let all = elites + others.len();
        (elites * 2 < all).then(|| Found {
            kind: "dungeon",
            stage: "units",
            id: "elites".into(),
            name: "its mobs".into(),
            why: "few-elites".into(),
            say: format!(
                "only {elites} of its {all} mobs that come for players are elite: a dungeon's pulls \
                 are elite, and the mobs that aren't only dress it"
            ),
            fixes: vec!["set the mobs in its pulls to elite, with Classification".into()],
            at: others.first().map(|p| [p[0], p[2]]),
            spots: others,
            ..Found::default()
        })
    }

    /// Off an instanced Land, its elites that aren't solo pulls: built for one, they're made for a
    /// dungeon's pulls, and half as tough as a field elite fought alone.
    fn field_elites_noted(&mut self) -> Vec<Found> {
        let Some(land) = self.package.lands.get(&self.land) else {
            return Vec::new();
        };
        if wanderdelve_world::source::is_instanced(&land.settings) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for u in self.units() {
            if u.is_npc() || u.solo_pull() {
                continue;
            }
            let Some(kind) = self.unit_kind(false, &u.creature) else {
                continue;
            };
            if u.classification(&kind) != "elite" {
                continue;
            }
            out.push(Found {
                kind: "unit",
                id: u.id.clone(),
                name: kind.name.clone(),
                why: "not-solo-pull".into(),
                say: "an elite out of a dungeon that isn't a solo pull, so it's made for a pull and half \
                      as tough as a field elite"
                    .into(),
                fixes: vec!["tick Solo pull, or place it in a dungeon's pull".into()],
                at: Some([u.at.0, u.at.2]),
                ..Found::default()
            });
        }
        out
    }

    /// The units whose notes (unit_notes) say something's worth a look.
    fn units_noted(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        for u in self.units() {
            for n in self.unit_notes(&u) {
                out.push(Found {
                    kind: "unit",
                    id: u.id.clone(),
                    name: self.unit_name(&u),
                    why: n.code.into(),
                    say: n.say,
                    at: Some([u.at.0, u.at.2]),
                    ..Found::default()
                });
            }
        }
        out
    }

    /// The package's lore, origins and World's joins that aren't ready, with the Land's records as
    /// they stand.
    pub fn package_not_ready(&self, catalog: &mut Catalog) -> Result<Vec<Found>, String> {
        let mut out = catalog.with_land_records(self, |c| c.not_ready())?;
        out.extend(self.world_joins_not_ready(catalog));
        Ok(out)
    }

    /// The World's joins that can't be, as the World stands in `catalog`, among the packages read.
    fn world_joins_not_ready(&self, catalog: &Catalog) -> Vec<Found> {
        let (Ok(mut source), Some(world)) = (self.source_as_edited(), catalog.world()) else {
            return Vec::new();
        };
        source.settings = world.clone();
        let problems = wanderdelve_world::joins::problems(&source);
        let joins = catalog.joins().unwrap_or_default();
        let found = |p: wanderdelve_world::joins::Problem| Found {
            kind: "join",
            id: p.join.map(|n| n.to_string()).unwrap_or_default(),
            name: match p.join.and_then(|n| joins.get(n)) {
                Some([a, b]) => format!("the join of {a} and {b}"),
                None => "the World's joins".into(),
            },
            why: "join".into(),
            say: p.why,
            fixes: vec!["mark both ends open, or change or remove it with `world join`".into()],
            ..Found::default()
        };
        problems.into_iter().map(found).collect()
    }

    /// The roads and trails in trouble, each once, with the stretches that are.
    pub(crate) fn roads_not_ready(&self) -> Result<Vec<Found>, String> {
        let checks = self.check_roads(&[])?;
        Ok(checks
            .into_iter()
            .filter_map(|c| {
                let first = c.trouble.first()?;
                let (why, say, fix) = match first.why {
                    Why::Steep => (
                        "steep",
                        "it's too steep",
                        "move it round the slope, or ease the ground under it",
                    ),
                    Why::Gap => (
                        "gap",
                        "it crosses a gap it needs a bridge for",
                        "put a bridge there, or fill the gap in",
                    ),
                    Why::Wide => (
                        "wide",
                        "it crosses a gap too wide to bridge",
                        "move it round the gap, or fill the gap in",
                    ),
                };
                let road = self.road(&c.id).ok()?;
                Some(Found {
                    kind: "road",
                    stage: "",
                    flow: String::new(),
                    name: format!("a {}", c.kind),
                    why: why.into(),
                    say: say.into(),
                    fixes: vec![fix.into()],
                    at: Some(first.at),
                    lines: c.trouble.iter().map(|t| road.stretch(t.from, t.to)).collect(),
                    spots: vec![],
                    id: c.id,
                })
            })
            .collect())
    }

    /// The units in the wrong place or that can't be, but for those whose levels are far from their
    /// zone's, which a zone's review judges.
    fn units_not_ready(&mut self) -> Vec<Found> {
        let mut out = Vec::new();
        for u in self.units() {
            let problems = self.unit_problems(&u);
            let mut problems = problems.iter().filter(|p| !p.code.starts_with("zone-"));
            let Some(first) = problems.next() else { continue };
            out.push(Found {
                kind: "unit",
                id: u.id.clone(),
                name: self.unit_name(&u),
                why: first.code.into(),
                say: std::iter::once(first)
                    .chain(problems)
                    .map(|p| p.say.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
                at: Some([u.at.0, u.at.2]),
                ..Found::default()
            });
        }
        out
    }

    /// The cave networks someone can be stuck in, or with parts nobody can get to.
    pub(crate) fn caves_not_ready(&self) -> Vec<Found> {
        let caves = &self.package.lands[&self.land].caves;
        // Who's stuck goes by the floors the game walks, where the ground can be read.
        let floors = self.cave_stuck_on_floors();
        let mut out = Vec::new();
        for net in caves.nets() {
            let Some(ways) = self.cave_ways(net) else { continue };
            let places = floors.as_ref().and_then(|f| f.get(net));
            if let Some(places) = places.filter(|p| !p.is_empty()) {
                out.push(stuck_found(net, places));
            }
            let stuck = if places.is_some() {
                &Vec::new()
            } else {
                &ways.stuck
            };
            let wrong = [("stuck", stuck), ("unreached", &ways.unreached)];
            for (why, spots) in wrong.into_iter().filter(|(_, s)| !s.is_empty()) {
                let count = match spots.len() {
                    1 => "1 spot".to_string(),
                    n => format!("{n} spots"),
                };
                out.push(Found {
                    kind: "cave",
                    stage: "",
                    flow: String::new(),
                    id: net.to_string(),
                    name: net.to_string(),
                    why: why.into(),
                    say: match why {
                        "stuck" => format!("{count} you can get to but not back out of"),
                        _ => format!("{count} you can't get to"),
                    },
                    fixes: vec![
                        "clear the ringed spots, so each reaches the rest and gets out, or fill them in"
                            .into(),
                    ],
                    at: Some([spots[0][0], spots[0][2]]),
                    lines: vec![],
                    spots: spots.clone(),
                });
            }
        }
        out
    }

    /// The cave regions naming a theme no package has, judged once the packages are read.
    fn regions_not_ready(&mut self) -> Vec<Found> {
        let Some(set) = self.surface().ok().and_then(|s| s.set.clone()) else {
            return Vec::new();
        };
        let caves = &self.package.lands[&self.land].caves;
        let mut out = Vec::new();
        for net in caves.nets() {
            let Some(cave) = caves.get(net) else { continue };
            let origin = cave.voxels.origin.map(f64::from);
            for r in &cave.regions {
                let found = wanderdelve_ground::cave_themes::find(&set, self.slug(), &r.theme);
                if matches!(found, Ok(Some(_))) {
                    continue;
                }
                let at = r.sphere.as_ref().map_or_else(
                    || {
                        r.prism
                            .as_ref()
                            .and_then(|p| p.points.first().copied())
                            .unwrap_or([0.0; 2])
                    },
                    |s| [s.at[0], s.at[2]],
                );
                out.push(Found {
                    kind: "cave",
                    stage: "",
                    flow: String::new(),
                    id: net.to_string(),
                    name: net.to_string(),
                    why: "region-theme".into(),
                    say: format!(
                        "region {} is drawn in cave theme {}, which isn't there",
                        r.id, r.theme
                    ),
                    fixes: vec!["name a theme the packages have, or take the region away".into()],
                    at: Some([at[0] + origin[0], at[1] + origin[2]]),
                    lines: vec![],
                    spots: vec![],
                });
            }
        }
        out
    }

    /// The zones with no locations.
    fn zones_not_ready(&self) -> Vec<Found> {
        let middle = |points: &[[f64; 2]]| {
            let n = points.len().max(1) as f64;
            [0, 1].map(|d| points.iter().map(|p| p[d]).sum::<f64>() / n)
        };
        let spots: Vec<[f64; 2]> = self
            .locations()
            .iter()
            .filter(|l| !l.points.is_empty())
            .map(|l| middle(&l.points))
            .collect();
        self.zones()
            .into_iter()
            .filter(|z| z.points.len() >= 3 && !spots.iter().any(|&at| inside(&z.points, at)))
            .map(|z| Found {
                kind: "zone",
                stage: "",
                flow: String::new(),
                name: if z.name.is_empty() {
                    "a zone".into()
                } else {
                    z.name
                },
                id: z.id,
                why: "nolocations".into(),
                say: "it has no locations, so play's map fogs it whole".into(),
                fixes: vec!["draw its locations".into()],
                at: Some(middle(&z.points)),
                lines: vec![z.points.iter().chain(z.points.first()).copied().collect()],
                spots: vec![],
            })
            .collect()
    }
}

impl Catalog {
    /// What's wrong with the package's lore, as it's named, and with the World's origins.
    pub fn not_ready(&mut self) -> Result<Vec<Found>, String> {
        let mut out = self.lore_not_ready()?;
        out.extend(self.origins_not_ready()?);
        Ok(out)
    }
}

/// Cave network `net`'s places you can get into and not walk out of, judged on its floors: each
/// ringed where you land, with a line from where you come in, and the biggest said.
fn stuck_found(net: &str, places: &[crate::cave_floors::Stuck]) -> Found {
    let biggest = places
        .iter()
        .max_by(|a, b| a.area.total_cmp(&b.area))
        .expect("a place");
    let [x, y, z] = biggest.from.map(f64::round);
    let [lx, ly, lz] = biggest.at.map(f64::round);
    let place = format!(
        "{} sq ft you get into from {x},{y},{z} at {lx},{ly},{lz} and can't walk back out of",
        biggest.area
    );
    let say = match places.len() {
        1 => format!("a place of {place}"),
        n => format!("{n} places you can get to but not back out of, the biggest {place}"),
    };
    Found {
        kind: "cave",
        stage: "",
        flow: String::new(),
        id: net.to_string(),
        name: net.to_string(),
        why: "stuck".into(),
        say,
        fixes: vec![
            "build a ramp or steps no steeper than 50° up beside the drop, each step 4 ft or less".into(),
            "or give it a ladder or lift back up, or fill it in to the height of its edge".into(),
            "check a way out with `check path --from` a spot inside `--to` one past the edge".into(),
        ],
        at: Some([biggest.at[0], biggest.at[2]]),
        lines: places
            .iter()
            .map(|p| vec![[p.from[0], p.from[2]], [p.at[0], p.at[2]]])
            .collect(),
        spots: places.iter().map(|p| p.at).collect(),
    }
}
