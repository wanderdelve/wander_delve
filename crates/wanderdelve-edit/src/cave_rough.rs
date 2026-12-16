//! Roughs out a cave network from a description, after the old editor's `roughOut.js`: its caverns,
//! and a passage for each connection, routed through the rock, with side pockets and dead ends by
//! its density. The description isn't kept; only the air is.
use crate::{
    cave_caverns::{self, Cavern, edge_distance, ray_to_edge},
    cave_ops::Point,
    cave_passage::{Spot, line, offshoots, pieces, size},
    cave_route::{LAYER, Style, route},
    cave_shapes::Piece,
    outlines::inside,
};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap};

/// A cave to rough out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    pub net: String,
    #[serde(default = "one")]
    pub seed: i64,
    /// How many side pockets and dead ends the passages get, 0 to 1.
    #[serde(default = "some")]
    pub density: f64,
    #[serde(default)]
    pub caverns: Vec<Cavern>,
    #[serde(default)]
    pub connections: Vec<Connection>,
}
fn one() -> i64 {
    1
}
fn some() -> f64 {
    0.3
}

/// A passage between two of the caverns, or one of the network's entrances or points, by id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub style: Style,
}

/// How a connection came out.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Passage {
    pub from: String,
    pub to: String,
    pub style: Style,
    /// False where there's no way, and nothing's carved for it.
    pub found: bool,
    /// Feet along it.
    pub length: f64,
    pub offshoots: usize,
}

/// How a connection's passage will run, to draw before it's carved.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub passage: Passage,
    /// Its floor's middle and walls, and its offshoots' middles; none where there's no way.
    pub lines: Vec<Vec<Point>>,
}

/// What a description carves.
#[derive(Debug)]
pub struct Rough {
    /// The air of its caverns, then of its passages.
    pub(crate) air: Vec<Piece>,
    /// Where the passages' starts in `air`.
    pub(crate) passages_from: usize,
    /// The rock left standing in its caverns, as pillars and bridges.
    pub(crate) rock: Vec<Piece>,
    pub passages: Vec<Planned>,
}

/// The lines `line`, a passage, and `shoots` off it are drawn with.
fn lines(line: &[Spot], shoots: &[Vec<Spot>]) -> Vec<Vec<Point>> {
    let side = |by: f64| {
        let off = move |s: &Spot| {
            let (sin, cos) = s.yaw.sin_cos();
            [
                s.at[0] + cos * s.width / 2. * by,
                s.at[1],
                s.at[2] - sin * s.width / 2. * by,
            ]
        };
        line.iter().map(off).collect()
    };
    let mut out: Vec<Vec<Point>> = vec![side(0.), side(1.), side(-1.)];
    out.extend(shoots.iter().map(|shoot| shoot.iter().map(|s| s.at).collect()));
    out
}

/// The longest a squeeze should run, feet.
pub const SQUEEZE_MOST_FT: f64 = 64.;
const MOST_APART: f64 = 8192.; // how far apart a connection's ends may be
const BELOW: f64 = 30.; // how far under a cavern's floor a passage keeps off it

/// A 32-bit hash of `text`, as the old editor's.
fn hash(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261, |h: u32, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    })
}

impl Description {
    /// Checks it. `is_end` says whether an id is an entrance or point of the network's.
    pub(crate) fn check(&self, is_end: impl Fn(&str) -> bool) -> Result<(), String> {
        if !(0. ..=1.).contains(&self.density) {
            return Err("density is 0 to 1".into());
        }
        if self.caverns.is_empty() && self.connections.is_empty() {
            return Err("give caverns or connections".into());
        }
        let known = |id: &str| self.caverns.iter().any(|c| c.id == id);
        for (n, c) in self.caverns.iter().enumerate() {
            let id = &c.id;
            let word = id.starts_with(|c: char| c.is_ascii_lowercase())
                && id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
            if !word || is_end(id) || self.caverns[..n].iter().any(|o| o.id == *id) {
                return Err(format!(
                    "a cavern needs an id of its own, lowercase letters, digits and hyphens, not an entrance's or a point's: {id}"
                ));
            }
            if !cave_caverns::KINDS.iter().any(|k| k.name == c.shape) {
                let names = cave_caverns::KINDS.map(|k| k.name).join(", ");
                return Err(format!("cavern {id}'s shape is one of {names}"));
            }
            let [least, most] = cave_caverns::SIZE_FT;
            if !c.size.iter().all(|v| (least..=most).contains(v)) {
                return Err(format!(
                    "cavern {id}'s size is [width, height, depth], each {least} to {most} ft"
                ));
            }
            if c.at.iter().any(|v| v.abs() > 1e7) {
                return Err(format!("cavern {id} is outside the Land"));
            }
        }
        for Connection { from, to, .. } in &self.connections {
            for end in [from, to] {
                if !known(end) && !is_end(end) {
                    return Err(format!(
                        "a connection joins caverns and the network's entrances and points, not {end}"
                    ));
                }
            }
            if from == to {
                return Err(format!("a connection joins two places, not {from} to itself"));
            }
        }
        Ok(())
    }

    /// Roughs it out. `end_of` gives where an entrance or point is, `ground` the ground's height, and
    /// `others` the other networks' boxes, low corner and high.
    pub(crate) fn carve(
        &self,
        end_of: impl Fn(&str) -> Option<Point>,
        ground: impl Fn(f64, f64) -> Option<f64>,
        others: &[[f64; 6]],
    ) -> Result<Rough, String> {
        let cavern = |id: &str| self.caverns.iter().find(|c| c.id == id);
        let spot = |id: &str| cavern(id).map(|c| c.at).or_else(|| end_of(id));
        let mut used: HashMap<&str, Vec<&str>> = HashMap::new();
        let mut ends = vec![];
        for Connection { from, to, .. } in &self.connections {
            let a = spot(from).ok_or_else(|| format!("there's no {from}"))?;
            let b = spot(to).ok_or_else(|| format!("there's no {to}"))?;
            if (a[0] - b[0]).hypot(a[2] - b[2]) > MOST_APART {
                return Err(format!("{from} and {to} are more than {MOST_APART} ft apart"));
            }
            // a cavern's end is where a passage toward the other leaves it
            let mut joins = |id, toward, at| match cavern(id) {
                None => at,
                Some(c) => {
                    let (at, stub) = port(c, toward);
                    if let Some(stub) = stub {
                        used.entry(c.id.as_str()).or_default().push(stub);
                    }
                    at
                }
            };
            ends.push((joins(from, b, a), joins(to, a, b)));
        }
        let mut out = Rough {
            air: vec![],
            passages_from: 0,
            rock: vec![],
            passages: vec![],
        };
        for c in &self.caverns {
            let seed = c.seed.unwrap_or_else(|| hash(&format!("{}:{}", self.seed, c.id)));
            let (air, rock) = c.carve(seed, used.get(c.id.as_str()).map_or(&[], Vec::as_slice));
            out.air.extend(air);
            out.rock.extend(rock);
        }
        out.passages_from = out.air.len();
        let avoid = Avoid::new(&self.caverns);
        // a passage's widest half and the rock networks keep between them
        let keep = 12. + size(Style::Wide).width[1] / 2.;
        for (Connection { from, to, style }, (a, b)) in self.connections.iter().zip(ends) {
            let seed = hash(&format!("{}:{from}:{to}", self.seed));
            let tall = size(*style).height[1];
            let free = |p: Point| {
                ground(p[0], p[2]).is_some_and(|g| p[1] <= g - 4. - tall)
                    && !others
                        .iter()
                        .any(|b| (0..3).all(|k| p[k] >= b[k] - keep && p[k] <= b[k + 3] + keep))
                    && !avoid.holds(p)
            };
            let way = route(a, b, *style, free);
            let mut shoots = vec![];
            let mut drawn = vec![];
            if let Some(way) = &way {
                let line = line(&way.points, *style, seed);
                shoots = offshoots(&line, self.density, seed, *style);
                drawn = lines(&line, &shoots);
                out.air.extend(pieces(&line, seed));
                for shoot in &shoots {
                    out.air.extend(pieces(shoot, seed.wrapping_add(1)));
                }
            }
            out.passages.push(Planned {
                passage: Passage {
                    from: from.clone(),
                    to: to.clone(),
                    style: *style,
                    found: way.is_some(),
                    length: way.map_or(0., |w| w.length.round()),
                    offshoots: shoots.len(),
                },
                lines: drawn,
            });
        }
        Ok(out)
    }
}

fn quarter(p: Point) -> Point {
    p.map(|v| (v * 4. + 0.5).floor() / 4.)
}
fn apart(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// Where a passage toward `toward` joins cavern `c`: on its floor or at a stub, whichever is nearer,
/// with the stub's id.
fn port(c: &Cavern, toward: Point) -> (Point, Option<&'static str>) {
    let floor = floor_of(c, toward);
    let mut best = (floor, None);
    let mut far = apart(floor, toward);
    for stub in c.stubs() {
        let d = apart(stub.end, toward);
        if d < far {
            (best, far) = ((quarter(stub.end), Some(stub.id)), d);
        }
    }
    best
}

/// On its floor, from the anchor nearest where it's going, three quarters of the way out to its wall
/// that way, so a passage climbs or falls only once it's past the cavern's low edge.
fn floor_of(c: &Cavern, toward: Point) -> Point {
    let off = |p: &[f64; 2]| (p[0] - toward[0]).hypot(p[1] - toward[2]);
    let [ax, az] = c
        .anchors()
        .into_iter()
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("every cavern has an anchor");
    let far = off(&[ax, az]);
    if far == 0. {
        return [ax, c.floor_at([ax, az]), az];
    }
    let way = [(toward[0] - ax) / far, (toward[2] - az) / far];
    let mut out = (ray_to_edge(&c.footprint(), [ax, az], way) * 0.75).min(far);
    let spot = |by: f64| {
        let (x, z) = (ax + way[0] * by, az + way[1] * by);
        [x, c.floor_at([x, z]), z]
    };
    // not as far as anywhere it keeps passages off, as its ledges
    while out > 0. && c.keeps_clear(spot(out)) {
        out = (out - 4.).max(0.);
    }
    quarter(spot(out))
}

/// Where passages keep off the caverns: over or just under a cavern's floor, out as far as its lumps
/// reach, but at its floor's own level. So one crossing a cavern does so on its floor, and no cavern
/// ends in a step.
struct Avoid<'a> {
    caverns: Vec<(&'a Cavern, Vec<[f64; 2]>)>,
    /// Which are over each column asked about.
    over: RefCell<HashMap<[u64; 2], Vec<usize>>>,
}
impl<'a> Avoid<'a> {
    fn new(caverns: &'a [Cavern]) -> Avoid<'a> {
        Avoid {
            caverns: caverns.iter().map(|c| (c, c.footprint())).collect(),
            over: RefCell::default(),
        }
    }
    fn holds(&self, [x, y, z]: Point) -> bool {
        let mut over = self.over.borrow_mut();
        let over = over.entry([x.to_bits(), z.to_bits()]).or_insert_with(|| {
            (0..self.caverns.len())
                .filter(|&n| {
                    let (c, footprint) = &self.caverns[n];
                    inside(footprint, [x, z]) || edge_distance(footprint, [x, z]) < c.lumps()
                })
                .collect()
        });
        over.iter().any(|&n| {
            let c = self.caverns[n].0;
            y >= c.at[1] - BELOW
                && y <= c.at[1] + c.size[1]
                && ((y - c.floor_at([x, z])).abs() > LAYER / 2. || c.keeps_clear([x, y, z]))
        })
    }
}
