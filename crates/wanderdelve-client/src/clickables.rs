//! What in the world a right-click uses: the objects for your quests, readables, lootable
//! objects, gathering nodes, mailboxes, Linkstones, ladders and your bobber, as the old client's `play/questObjects.js` and those
//! beside it have them. The pointer over one says what a right-click does and whether you're near
//! enough, with its label by it.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use wanderdelve_ground::{Ground, ObjectPlacement};
use wanderdelve_nav::SeenBy;
use wanderdelve_render::Camera;
use wanderdelve_world::linkstones::{Linkstone, MIDDLE_FT, RADIUS_FT};

use crate::cursors::Kind;
use crate::loot::{LOOT_REACH_FT, Loot};
use crate::mail::{MAILBOX_REACH_FT, Mail};
use crate::objects::{Objects, USE_REACH_FT};
use crate::professions::Crafts;

/// How near one on screen the pointer has to be, in points, far off; up close, as far as it's
/// tall, between these, in feet, from its middle.
const PICK_PX: f32 = 36.0;
const PICK_FT: [f64; 2] = [2.5, 6.0];
/// How far off one can still be clicked, and is still worth standing, in feet.
const CLICK_FT: f64 = 200.0;
const SHOW_FT: f64 = 450.0;
/// How tall one is taken to be where the ground has no object for it.
const PLAIN_FT: f64 = 3.0;
/// How near a ladder's foot or top you climb it from, in feet, as the server has it.
pub const LADDER_REACH_FT: f64 = 8.0;

/// What a right-click on one does.
#[derive(Debug, Clone, PartialEq)]
pub enum Does {
    /// Uses, reads or gathers it, or opens its quests, your mail or where it goes, by its key.
    Use(String),
    /// Opens what it holds, by its key.
    Loot(String),
    /// Reels in your line.
    Reel,
}

impl Does {
    fn key(&self) -> &str {
        match self {
            Does::Use(key) | Does::Loot(key) => key,
            Does::Reel => "",
        }
    }
}

/// What one stands as.
#[derive(Debug, Clone, PartialEq)]
pub enum Stands {
    /// An object placed in the Land.
    Placed,
    /// An object drawn only for you.
    Shown(ObjectPlacement),
    /// Something else, its foot this high and so tall, in feet.
    Other(f64, f64),
}

/// Something in the world to right-click.
#[derive(Debug, Clone, PartialEq)]
pub struct Clickable {
    pub does: Does,
    /// The pointer over it, or None for the plain one.
    pub pointer: Option<Kind>,
    /// What its label says.
    pub words: String,
    pub at: [f64; 2],
    pub stands: Stands,
    /// How near its middle you have to be, across the ground.
    pub reach: f64,
    /// It's for your quests, so it glows for you.
    pub glows: bool,
    /// What it has for you as a quest giver, as a quest mark's word: offer, active or ready.
    pub mark: Option<String>,
}

/// Everything there is to right-click, `stones` the Linkstones where you are. Where two are the same object, the first is clicked.
pub fn clickables(
    objects: &Objects,
    crafts: &Crafts,
    loot: &Loot,
    mail: &Mail,
    stones: &[Linkstone],
) -> Vec<Clickable> {
    let one = |does: Does, pointer: Kind, words: String, at: [f64; 2], reach: f64| Clickable {
        does,
        pointer: Some(pointer),
        words,
        at,
        stands: Stands::Placed,
        reach,
        glows: false,
        mark: None,
    };
    let holding = loot.spots_holding().map(|s| {
        let does = Does::Loot(s.key.clone());
        one(does, Kind::Loot, "Loot".into(), s.at, LOOT_REACH_FT)
    });
    let readables = objects.readables.iter().map(|r| {
        let does = Does::Use(r.key.clone());
        one(does, Kind::Use, "Read".into(), r.at, USE_REACH_FT)
    });
    let quest = objects.quest.iter().map(|o| Clickable {
        stands: match objects.pooled.iter().find(|p| p.key == o.key) {
            Some(p) => Stands::Shown(crate::objects::pooled_placement(p)),
            None => Stands::Placed,
        },
        // One with quests to give or take shows their mark over it, as an NPC does, not motes.
        glows: o.quests.is_empty(),
        mark: o.quests.first().map(|q| q.state.clone()),
        ..one(
            Does::Use(o.key.clone()),
            Kind::Use,
            crate::objects::use_words(o),
            o.at,
            if o.reach > 0.0 { o.reach } else { USE_REACH_FT },
        )
    });
    // A node of a profession you haven't got shows the plain pointer.
    let nodes = crafts.nodes.iter().map(|n| Clickable {
        stands: Stands::Shown(crate::objects::node_placement(n)),
        pointer: crafts
            .professions
            .iter()
            .any(|p| p.id == n.profession)
            .then_some(Kind::Gather),
        ..one(
            Does::Use(n.key.clone()),
            Kind::Gather,
            format!("Gather {}", n.name),
            n.at,
            n.reach,
        )
    });
    let letters = match mail.unread {
        ..=0 => "Check mail".to_string(),
        n => format!("Check mail ({n} unread)"),
    };
    let mailboxes = mail.mailboxes.iter().map(|b| {
        let does = Does::Use(b.key.clone());
        one(does, Kind::Use, letters.clone(), b.at, MAILBOX_REACH_FT)
    });
    // A dormant stone goes nowhere, so there's nothing to click.
    let stones = stones.iter().filter(|s| !s.dormant).map(|s| {
        let [x, y, z] = s.at;
        let does = Does::Use(crate::travel::key_of(s));
        Clickable {
            stands: Stands::Other(y, MIDDLE_FT + RADIUS_FT),
            ..one(does, Kind::Use, "Travel".into(), [x, z], crate::travel::REACH_FT)
        }
    });
    // Across the ground from its middle, a ladder's reached from as near either end.
    let ladders = objects.ladders.iter().map(|l| {
        let (low, high) = (l.foot[1].min(l.top[1]), l.foot[1].max(l.top[1]));
        let middle = [(l.foot[0] + l.top[0]) / 2.0, (l.foot[2] + l.top[2]) / 2.0];
        let half = (l.top[0] - l.foot[0]).hypot(l.top[2] - l.foot[2]) / 2.0;
        let does = Does::Use(l.key.clone());
        Clickable {
            stands: Stands::Other(low, high - low),
            ..one(does, Kind::Use, "Climb".into(), middle, LADDER_REACH_FT + half)
        }
    });
    let bobber = crafts.fishing.iter().filter_map(|f| {
        let [x, y, z] = f.at?;
        let words = if f.bite { "Reel in: a bite!" } else { "Reel in" };
        Some(Clickable {
            stands: Stands::Other(y, crate::bobber::BOBBER_FT),
            ..one(Does::Reel, Kind::Use, words.into(), [x, z], f64::INFINITY)
        })
    });
    bobber
        .chain(holding)
        .chain(readables)
        .chain(quest)
        .chain(nodes)
        .chain(mailboxes)
        .chain(stones)
        .chain(ladders)
        .collect()
}

/// A clickable where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    pub clickable: Clickable,
    pub middle: [f64; 3],
    pub height: f64,
}

impl Standing {
    /// Whether you, at `you`, are near enough to use it.
    pub fn near(&self, you: [f64; 3]) -> bool {
        (self.middle[0] - you[0]).hypot(self.middle[2] - you[2]) <= self.clickable.reach
    }
}

/// Where one's foot is and how tall it is, or None for one that isn't there for you.
type Seat = Option<(f64, f64)>;

/// Where each clickable's foot is and how tall it is, kept as they're found.
#[derive(Debug, Default)]
pub struct Seats {
    /// By its key, where each was and its seat there.
    kept: HashMap<String, ([f64; 2], Seat)>,
    /// The flags you had as they were found.
    flags: Option<Arc<BTreeSet<String>>>,
}

impl Seats {
    /// Those of `clickables` there for you and near enough `you` to see, where they stand on
    /// `ground`.
    pub fn stand(
        &mut self,
        clickables: Vec<Clickable>,
        ground: &SeenBy<Arc<Ground>>,
        you: [f64; 3],
    ) -> Vec<Standing> {
        if self.flags != ground.flags {
            self.kept.clear();
            self.flags.clone_from(&ground.flags);
        }
        clickables
            .into_iter()
            .filter(|c| (c.at[0] - you[0]).hypot(c.at[1] - you[2]) <= SHOW_FT)
            .filter_map(|c| {
                let (foot, height) = self.seat(&c, ground)?;
                Some(Standing {
                    middle: [c.at[0], foot + height / 2.0, c.at[1]],
                    height,
                    clickable: c,
                })
            })
            .collect()
    }

    fn seat(&mut self, c: &Clickable, ground: &SeenBy<Arc<Ground>>) -> Seat {
        if let Stands::Other(foot, height) = c.stands {
            return Some((foot, height));
        }
        let key = c.does.key();
        if let Some(&(at, seat)) = self.kept.get(key)
            && at == c.at
        {
            return seat;
        }
        let [x, z] = c.at;
        let seat = if there(c, ground) {
            let found = match (&c.stands, &ground.flags) {
                (Stands::Shown(p), _) => ground.ground.stood(p),
                (_, Some(flags)) => ground.ground.placed_at_for(x, z, flags),
                (_, None) => ground.ground.placed_at(x, z),
            };
            Some(match found {
                Ok(Some(thing)) => (thing.bottom, thing.height),
                _ => (ground.ground.height_at(x, z).ok()??, PLAIN_FT),
            })
        } else {
            None
        };
        self.kept.insert(key.to_string(), (c.at, seat));
        seat
    }
}

/// Whether the placed object `c` is there for you: by its id, which most keys end in, and for a
/// mailbox, whose key has none, by whether anything where it stands is.
fn there(c: &Clickable, ground: &SeenBy<Arc<Ground>>) -> bool {
    let (Stands::Placed, Some(flags)) = (&c.stands, &ground.flags) else {
        return true;
    };
    let ground = &ground.ground;
    let [x, z] = c.at;
    let id = c.does.key().rsplit(':').next().unwrap_or_default();
    let gone = || {
        let found = ground.placed_at(x, z).ok().flatten();
        found.is_some() && matches!(ground.placed_at_for(x, z, flags), Ok(None))
    };
    ground.has_for(id, c.at, flags).unwrap_or(true) && !gone()
}

/// The one of `standing` under the pointer at (`x`, `y`) in a view `size` points across, its top
/// left at `corner`, seen from `camera`, and how far off its middle that is, 0 on it to 1 at the
/// edge of what picks it.
pub fn under<'a>(
    standing: &'a [Standing],
    camera: &Camera,
    corner: [f32; 2],
    size: [f32; 2],
    [x, y]: [f32; 2],
) -> Option<(&'a Standing, f32)> {
    let mut best: Option<(&Standing, f32)> = None;
    for s in standing {
        let middle = glam::DVec3::from(s.middle).as_vec3();
        let gap = middle.distance(camera.at);
        if f64::from(gap) > CLICK_FT {
            continue;
        }
        let Some(p) = camera.to_screen(middle) else {
            continue;
        };
        let at = [
            corner[0] + (p.x + 1.0) / 2.0 * size[0],
            corner[1] + (1.0 - p.y) / 2.0 * size[1],
        ];
        let picks =
            (s.height * 0.6).clamp(PICK_FT[0], PICK_FT[1]) as f32 * points_a_foot(camera, size[1], gap);
        let share = (at[0] - x).hypot(at[1] - y) / picks.max(PICK_PX);
        if share <= 1.0 && best.is_none_or(|(_, b)| share < b) {
            best = Some((s, share));
        }
    }
    best
}

/// How many points a foot spans, `gap` feet from `camera`, in a view `height` points high.
pub fn points_a_foot(camera: &Camera, height: f32, gap: f32) -> f32 {
    height / 2.0 / (camera.fov.to_radians() / 2.0).tan() / gap.max(1.0)
}
