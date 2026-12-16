//! The draft of a cave: caverns laid out under the ground and the passages joining them, drawn as
//! they'll be carved but not carved or saved till the Cavern and Passage tools' Carve. Where its
//! passages run is worked out on a thread of its own as the draft changes.

use std::collections::HashMap;

use wanderdelve_edit::cave_caverns::{Cavern, KINDS};
use wanderdelve_edit::cave_rough::{Connection, Description, Planned, Rough, SQUEEZE_MOST_FT};
use wanderdelve_edit::cave_route::Style;

use super::cave_tool::Place;
use crate::loading::Loading;

/// How much rock a cavern can be given over it, feet.
pub const COVER_FT: [f64; 2] = [4.0, 200.0];

/// A cavern laid out, or the next one's details, and how much rock is over it, feet.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub cavern: Cavern,
    pub cover: f64,
}

impl Default for Placed {
    fn default() -> Placed {
        let mut placed = Placed {
            cavern: Cavern {
                id: String::new(),
                shape: String::new(),
                at: [0.0; 3],
                size: [0.0; 3],
                yaw: 0.0,
                mirror: false,
                seed: None,
            },
            cover: 24.0,
        };
        placed.take_shape(KINDS[0].name);
        placed
    }
}

impl Placed {
    /// Takes the shape named `shape`, at the size that suits it.
    pub fn take_shape(&mut self, shape: &str) {
        if let Some(kind) = KINDS.iter().find(|k| k.name == shape) {
            (self.cavern.shape, self.cavern.size) = (kind.name.into(), kind.size);
        }
    }

    /// Puts it under (x, z), its rock over it, where the ground's `ground` ft up.
    pub fn put(&mut self, [x, z]: [f64; 2], ground: f64) {
        let y = ground - self.cover - self.cavern.size[1];
        self.cavern.at = [x.round(), y.round(), z.round()];
    }
}

/// Two places joined by a passage, by their ids.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub id: String,
    pub to_carve: Connection,
}

/// Which cave the draft's carved into.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Into {
    #[default]
    Nearest,
    New,
    Cave(String),
}

/// What a plan was made from: the draft, and how many times the ground and the caves had changed.
pub type Made = (Description, u64, u64);
type Plan = (Made, Result<Rough, String>);

pub struct CaveDraft {
    /// The cave it's carved into, once it has anything in it.
    pub net: String,
    pub into: Into,
    pub caverns: Vec<Placed>,
    pub links: Vec<Link>,
    pub seed: i64,
    pub density: f64,
    /// The next cavern's details, and the next passage's style.
    pub next: Placed,
    pub style: Style,
    /// The cavern being dragged, and the place a passage is being dragged from.
    pub dragging: Option<String>,
    pub linking: Option<String>,
    count: usize,
    plan: Option<Plan>,
    planning: Option<Loading<Plan>>,
    /// Why each cavern that can't go where it is can't, and what that was worked out from.
    red: HashMap<String, String>,
    red_for: Option<(Vec<Placed>, u64)>,
}

impl Default for CaveDraft {
    fn default() -> CaveDraft {
        CaveDraft {
            net: String::new(),
            into: Into::default(),
            caverns: Vec::new(),
            links: Vec::new(),
            seed: 1,
            density: 0.3,
            next: Placed::default(),
            style: Style::default(),
            dragging: None,
            linking: None,
            count: 0,
            plan: None,
            planning: None,
            red: HashMap::new(),
            red_for: None,
        }
    }
}

impl CaveDraft {
    pub fn is_empty(&self) -> bool {
        self.caverns.is_empty() && self.links.is_empty()
    }

    /// Takes away all that's laid out, keeping the settings.
    pub fn clear(&mut self) {
        *self = CaveDraft {
            into: self.into.clone(),
            density: self.density,
            next: self.next.clone(),
            style: self.style,
            ..CaveDraft::default()
        };
    }

    /// An id starting with `prefix` nothing in it has, nor anything `taken` says is.
    fn fresh(&mut self, prefix: &str, taken: impl Fn(&str) -> bool) -> String {
        loop {
            self.count += 1;
            let id = format!("{prefix}{}", self.count);
            if !taken(&id) {
                return id;
            }
        }
    }

    /// Adds the next cavern as it's put, giving its id. `taken` says whether an id's already one of
    /// the caves' entrances or points.
    pub fn add(&mut self, mut placed: Placed, taken: impl Fn(&str) -> bool) -> String {
        let id = self.fresh("c", taken);
        placed.cavern.id.clone_from(&id);
        self.caverns.push(placed);
        id
    }

    pub fn cavern(&self, id: &str) -> Option<&Placed> {
        self.caverns.iter().find(|p| p.cavern.id == id)
    }

    pub fn cavern_mut(&mut self, id: &str) -> Option<&mut Placed> {
        self.caverns.iter_mut().find(|p| p.cavern.id == id)
    }

    pub fn link(&self, id: &str) -> Option<&Link> {
        self.links.iter().find(|l| l.id == id)
    }

    /// Joins `from` and `to` by a passage of the style picked, giving its id; None where they're
    /// joined already.
    pub fn join(&mut self, from: &str, to: &str) -> Option<String> {
        let same = |c: &Connection| {
            let ends = (c.from.as_str(), c.to.as_str());
            ends == (from, to) || ends == (to, from)
        };
        if from == to || self.links.iter().any(|l| same(&l.to_carve)) {
            return None;
        }
        let id = self.fresh("passage ", |_| false);
        let to_carve = Connection {
            from: from.into(),
            to: to.into(),
            style: self.style,
        };
        self.links.push(Link {
            id: id.clone(),
            to_carve,
        });
        Some(id)
    }

    /// Takes away cavern or passage `id`, and the passages to a cavern taken away. False where it
    /// has neither.
    pub fn remove(&mut self, id: &str) -> bool {
        let count = self.caverns.len() + self.links.len();
        let had = self.cavern(id).is_some();
        self.caverns.retain(|p| p.cavern.id != id);
        self.links
            .retain(|l| l.id != id && !(had && (l.to_carve.from == id || l.to_carve.to == id)));
        self.caverns.len() + self.links.len() < count
    }

    pub fn description(&self) -> Description {
        Description {
            net: self.net.clone(),
            seed: self.seed,
            density: self.density,
            caverns: self.caverns.iter().map(|p| p.cavern.clone()).collect(),
            connections: self.links.iter().map(|l| l.to_carve.clone()).collect(),
        }
    }

    /// Works out why caverns can't go where they are, as they and the ground, changed `edits`
    /// times, change.
    pub fn check(&mut self, edits: u64, ground: impl Fn(f64, f64) -> Option<f64>) {
        let now = (self.caverns.clone(), edits);
        if self.red_for.as_ref() == Some(&now) {
            return;
        }
        let problem = |p: &Placed| Some((p.cavern.id.clone(), p.cavern.problem(&ground)?));
        self.red = self.caverns.iter().filter_map(problem).collect();
        self.red_for = Some(now);
    }

    /// Why cavern `id` can't go where it is, if it can't.
    pub fn problem(&self, id: &str) -> Option<&String> {
        self.red.get(id)
    }

    /// Takes the plan being made once it's done, and starts another with `start` where the draft,
    /// `made`, isn't as it was planned. One's made at a time.
    pub fn keep_planned(&mut self, made: Made, start: impl FnOnce(Made) -> Loading<Plan>) {
        if let Some(plan) = self.planning.as_ref().and_then(Loading::take) {
            self.planning = None;
            self.plan = Some(plan);
        }
        if self.is_empty() {
            self.plan = None;
        } else if self.planning.is_none() && self.plan.as_ref().is_none_or(|(m, _)| *m != made) {
            self.planning = Some(start(made));
        }
    }

    /// Takes the plan to carve, where it's of the draft as it is, `made`.
    pub fn take_plan(&mut self, made: &Made) -> Option<Result<Rough, String>> {
        self.plan.take_if(|(m, _)| m == made).map(|(_, rough)| rough)
    }

    /// Passage `link` as it was last planned, where nothing that bends it has changed since.
    pub fn planned(&self, link: &Link) -> Option<&Planned> {
        let ((was, ..), Ok(rough)) = self.plan.as_ref()? else {
            return None;
        };
        let end = |id: &str| {
            let then = was.caverns.iter().find(|c| c.id == id);
            then == self.cavern(id).map(|p| &p.cavern)
        };
        let n = was.connections.iter().position(|c| *c == link.to_carve)?;
        let kept = was.seed == self.seed && was.density == self.density;
        let kept = kept && end(&link.to_carve.from) && end(&link.to_carve.to);
        rough.passages.get(n).filter(|_| kept)
    }

    /// How it stands: what's wrong with it, or what it's waiting for, and whether it can be carved.
    pub fn says(&self, made: &Made) -> (String, bool) {
        if self.is_empty() {
            return ("Nothing laid out yet".into(), false);
        }
        if let Some(p) = self.caverns.iter().find(|p| self.red.contains_key(&p.cavern.id)) {
            let id = &p.cavern.id;
            return (format!("Cavern {id} can't go there: {}", self.red[id]), false);
        }
        let rough = match &self.plan {
            Some((m, Ok(rough))) if m == made => rough,
            Some((m, Err(why))) if m == made => return (format!("It can't: {why}"), false),
            _ => return ("Working out where its passages run…".into(), false),
        };
        let count = |n: usize, one: &str, many: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        let passages = || rough.passages.iter().map(|p| &p.passage);
        let lost = passages().filter(|p| !p.found).count();
        let long = |p: &&wanderdelve_edit::cave_rough::Passage| {
            p.style == Style::Squeeze && p.length > SQUEEZE_MOST_FT
        };
        let long = passages().filter(long).count();
        let said = if lost > 0 {
            let has = count(lost, "passage has", "passages have");
            format!("{has} no way through under the ground, clear of other caves")
        } else if long > 0 {
            let runs = count(long, "squeeze runs", "squeezes run");
            format!("{runs} over {SQUEEZE_MOST_FT} ft: put its ends nearer, or pick another style")
        } else {
            let caverns = count(self.caverns.len(), "cavern", "caverns");
            format!("{caverns} and {}", count(self.links.len(), "passage", "passages"))
        };
        (said, true)
    }
}

/// A name like `hewnShaft` as it's shown, `Hewn shaft`.
pub fn shown_name(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        match c {
            c if i == 0 => out.extend(c.to_uppercase()),
            c if c.is_uppercase() => {
                out.push(' ');
                out.extend(c.to_lowercase());
            }
            '-' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// What a passage style's called, and what it's like.
pub fn style_name(style: Style) -> (&'static str, &'static str) {
    match style {
        Style::Winding => ("Winding", "40 to 48 ft wide, in S-curves"),
        Style::Wide => ("Wide", "56 to 72 ft wide, climbing gently"),
        Style::Squeeze => ("Squeeze", "8 to 10 ft wide, best no more than 64 ft long"),
        Style::Ramped => ("Ramped", "Straight at it, climbing up to 1 in 2"),
        Style::Hewn => ("Hewn", "A mine's drift, square-cut and gently sloped"),
    }
}

/// The one of `lines`, each with its id, that comes nearest `pointer` on the screen, within `most`
/// points.
pub fn line_at(
    lines: impl Iterator<Item = (String, Vec<Place>)>,
    screen: impl Fn(&Place) -> Option<[f32; 2]>,
    pointer: [f32; 2],
    most: f32,
) -> Option<String> {
    let off = |line: &[Place]| {
        let seen: Vec<_> = line.iter().map(&screen).collect();
        let pairs = seen.windows(2).filter_map(|w| Some((w[0]?, w[1]?)));
        pairs
            .map(|(a, b)| from_line(pointer, a, b))
            .fold(f32::INFINITY, f32::min)
    };
    let near = lines
        .map(|(id, line)| (off(&line), id))
        .filter(|(d, _)| *d <= most);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

/// How far `p` is from the segment from `a` to `b`.
pub(super) fn from_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = (dx * dx + dy * dy).max(1e-6);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / long).clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}
