//! Crafting (game/crafting.go, breakdown.go): you make a recipe you know from its profession's
//! crafting window, some number of times, one after another. Each takes the recipe's time, shown
//! as a bar, and moving stops it. Each needs the recipe's reagents in your backpack, its tool
//! there too, and its station within STATION_FT, and uses up the reagents as it finishes. Each
//! made can raise your skill by one, up to your rank's most: a recipe is orange, yellow, green or
//! gray by your skill against its `learn` and `gray`, which split evenly in three. Orange always
//! raises it, gray never, and yellow and green by (gray - skill) / (gray - yellow). A recipe that
//! `breaksDown` turns gear in your backpack into materials, by the first of its entries whose
//! qualities and item levels fit the gear.

use wanderdelve_protocol::messages::{
    CraftBreak, CraftReagent, CraftRecipe, CraftingFromServer, ObjectUsingFromServer, ServerMessage,
};
use wanderdelve_rules::items::{Entry, Item};
use wanderdelve_world::gathering::{Station, station_near};
use wanderdelve_world::professions::{Breakdown, Profession, Recipe};

use crate::bags::bag_slot;
use crate::combat::Combat;
use crate::lore::Using;
use crate::professions::{CraftJob, INSPIRATION_MAX, duration_words};
use crate::state::CombatState;
use crate::time::{seconds, secs};

/// How far past a breakdown's skill it can still raise yours.
pub const BREAKDOWN_SKILL_SPAN: i64 = 50;

/// A recipe's color for a skill, which says how likely making it is to raise it.
pub fn craft_color(r: &Recipe, skill: i64) -> &'static str {
    let (yellow, green) = craft_bands(r);
    let s = skill as f64;
    if s < yellow {
        "orange"
    } else if s < green {
        "yellow"
    } else if skill < r.gray {
        "green"
    } else {
        "gray"
    }
}

/// The skill a recipe turns yellow and green at.
fn craft_bands(r: &Recipe) -> (f64, f64) {
    let span = (r.gray - r.learn) as f64;
    (r.learn as f64 + span / 3.0, r.learn as f64 + 2.0 * span / 3.0)
}

/// The chance making a recipe raises a skill.
pub fn skill_up_chance(r: &Recipe, skill: i64) -> f64 {
    match craft_color(r, skill) {
        "orange" => 1.0,
        "gray" => 0.0,
        _ => {
            let (yellow, _) = craft_bands(r);
            ((r.gray - skill) as f64 / (r.gray as f64 - yellow)).min(1.0)
        }
    }
}

/// The entry of a recipe that fits gear, if any.
fn breakdown_of<'a>(r: &'a Recipe, it: &Item) -> Option<&'a Breakdown> {
    if it.slot.is_empty() {
        return None;
    }
    r.breaks_down.iter().find(|b| {
        b.qualities.contains(&it.quality) && it.item_level >= b.levels[0] && it.item_level <= b.levels[1]
    })
}

/// A breakdown entry as a recipe, for its color and skill.
fn breakdown_recipe(b: &Breakdown) -> Recipe {
    let learn = b.skill.max(1);
    Recipe {
        learn,
        gray: learn + BREAKDOWN_SKILL_SPAN,
        ..Recipe::default()
    }
}

impl<S: CombatState> Combat<S> {
    fn item_of(&self, id: &str) -> (Item, bool) {
        self.loot.items.resolve(&Entry {
            item: id.to_string(),
            ..Entry::default()
        })
    }

    /// Opens a profession's crafting window, or closes it for "" (craftOpen).
    pub fn open_crafting(&mut self, id: i64, profession: &str) {
        if !self.present(id) {
            return;
        }
        self.crafter_mut(id).crafting.clear();
        if profession.is_empty() {
            return;
        }
        let has = self.crafter(id).is_some_and(|c| c.known.contains_key(profession));
        if !has || !self.crafts.world.professions.contains_key(profession) {
            self.answer(id, "error", "You don't have that profession.");
            return;
        }
        self.crafter_mut(id).crafting = profession.to_string();
        self.send_crafting(id);
    }

    /// Sends the crafting window a player has open, if any.
    pub(crate) fn send_crafting(&mut self, id: i64) {
        let w = self.crafts.world.clone();
        let Some(c) = self.crafter(id) else { return };
        let (Some(pr), Some(k)) = (w.professions.get(&c.crafting), c.known.get(&c.crafting)) else {
            return;
        };
        let k = k.clone();
        let mut recipes: Vec<CraftRecipe> = pr
            .recipes
            .iter()
            .filter(|r| k.recipes.contains(&r.id) && (r.makes.is_some() || !r.breaks_down.is_empty()))
            .map(|r| self.shown_recipe(id, pr, r, k.skill))
            .collect();
        recipes.sort_by(|a, b| a.name.cmp(&b.name));
        let now = self.now();
        let k = self.crafter_mut(id).known.get_mut(&pr.id).expect("known");
        let started = k.start_inspiring(pr, now); // known from before there were moments of inspiration
        let msg = CraftingFromServer {
            profession: pr.id.clone(),
            name: pr.name.clone(),
            skill: k.skill,
            max: pr.rank_at(&k.rank).map_or(0, |i| pr.ranks[i].max),
            recipes,
            inspiration: k.inspired(now),
            inspiration_max: INSPIRATION_MAX,
            next_inspiration: secs(k.next_inspiration(now)),
        };
        if started {
            self.save_profession(id, &pr.id);
        }
        self.send(id, &ServerMessage::Crafting(msg));
    }

    /// A recipe as a player's crafting window shows it.
    fn shown_recipe(&self, id: i64, pr: &Profession, r: &Recipe, skill: i64) -> CraftRecipe {
        let Some(m) = &r.makes else {
            return self.shown_breakdown(id, pr, r, skill);
        };
        let b = self.bags(id);
        let (made, _) = self.item_of(&m.item);
        let mut out = CraftRecipe {
            id: r.id.clone(),
            name: self.recipe_name(r),
            icon: made.icon.clone(),
            quality: made.quality.clone(),
            description: made.description.clone(),
            makes: m.amount(),
            color: craft_color(r, skill).into(),
            can: i64::from(i32::MAX),
            inspiration: r.inspiration,
            ..CraftRecipe::default()
        };
        for u in &r.reagents {
            let (it, _) = self.item_of(&u.item);
            let have = b.holding(&u.item);
            out.reagents.push(CraftReagent {
                name: it.name,
                icon: it.icon,
                count: u.amount(),
                have,
            });
            out.can = out.can.min(have / u.amount());
        }
        if r.reagents.is_empty() {
            out.can = 0;
        }
        if r.inspiration
            && let Some(mut k) = self.crafter(id).and_then(|c| c.known.get(&pr.id)).cloned()
        {
            out.can = out.can.min(k.inspired(self.now()));
        }
        self.show_tool_and_station(id, r, &mut out);
        out
    }

    fn show_tool_and_station(&self, id: i64, r: &Recipe, out: &mut CraftRecipe) {
        if !r.tool.is_empty() {
            out.tool = self.item_of(&r.tool).0.name;
            out.tool_have = self.bags(id).holding(&r.tool) > 0;
        }
        if !r.station.is_empty() {
            out.station = r.station.clone();
            out.station_near = self.station_near(id, &r.station);
        }
    }

    /// A breakdown recipe in the crafting window: the gear in your backpack it can break down,
    /// each with the skill it needs.
    fn shown_breakdown(&self, id: i64, pr: &Profession, r: &Recipe, skill: i64) -> CraftRecipe {
        let mut out = CraftRecipe {
            id: r.id.clone(),
            name: self.recipe_name(r),
            icon: pr.icon.clone(),
            quality: "common".into(),
            description: "Breaks gear you carry down into materials.".into(),
            color: "gray".into(),
            breaks_down: true,
            ..CraftRecipe::default()
        };
        self.show_tool_and_station(id, r, &mut out);
        let order = ["gray", "green", "yellow", "orange"];
        let rank = |c: &str| order.iter().position(|o| *o == c).unwrap_or(0);
        let mut best = "gray";
        for (i, e) in self.bags(id).carried().enumerate() {
            let Some(e) = e else { continue };
            let (it, known) = self.loot.items.resolve(e);
            let Some(b) = breakdown_of(r, &it).filter(|_| known) else {
                continue;
            };
            let color = craft_color(&breakdown_recipe(b), skill);
            let ready = skill >= b.skill.max(1);
            out.breaks.push(CraftBreak {
                at: format!("bag:{i}"),
                name: it.name.clone(),
                icon: it.icon.clone(),
                quality: it.quality.clone(),
                skill: b.skill.max(1),
                ready,
                color: color.into(),
            });
            if ready {
                out.can += 1;
                if rank(color) > rank(best) {
                    best = color;
                }
            }
        }
        out.color = best.into();
        out
    }

    /// Whether a station with a tag is near a player: a status with a `station` effect counts as
    /// every station.
    pub(crate) fn station_near(&self, id: i64, tag: &str) -> bool {
        if self.has_effect(id, "station") {
            return true;
        }
        let Some(u) = self.units.get(&id) else {
            return false;
        };
        let stations = self.crafts.world.stations.get(&u.body.continent);
        let there = |s: &&Station| self.object_there(id, &s.id, [s.x, s.z]);
        stations.is_some_and(|all| {
            all.iter()
                .filter(there)
                .any(|s| station_near(std::slice::from_ref(s), tag, u.body.at[0], u.body.at[2]))
        })
    }

    /// Why a player can't make a recipe now, or "".
    fn cant_craft(&self, id: i64, r: &Recipe) -> String {
        if self.fallen(id) {
            return self.dead_message(id).to_string();
        }
        let b = self.bags(id);
        for u in &r.reagents {
            if b.holding(&u.item) < u.amount() {
                return format!("You need {} {}.", u.amount(), self.item_of(&u.item).0.name);
            }
        }
        if !r.tool.is_empty() && b.holding(&r.tool) == 0 {
            return format!("You need a {}.", self.item_of(&r.tool).0.name);
        }
        if !r.station.is_empty() && !self.station_near(id, &r.station) {
            let station = r.station.replace('-', " ");
            let article = if station.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            return format!("You need to be near {article} {station}.");
        }
        String::new()
    }

    /// Why a player can't do a job now, or "": for a breakdown, the gear it breaks down has to
    /// be there and fit, and the skill enough.
    fn cant_craft_job(&mut self, id: i64, r: &Recipe, job: &CraftJob) -> String {
        let now = self.now();
        if r.inspiration
            && let Some(k) = self.crafter_mut(id).known.get_mut(&job.profession)
            && k.inspired(now) < 1
        {
            let next = duration_words(k.next_inspiration(now));
            return format!("You need a moment of inspiration. The next comes in {next}.");
        }
        let why = self.cant_craft(id, r);
        if !why.is_empty() || r.makes.is_some() {
            return why;
        }
        let e = self.bags(id).at(&job.from);
        let Some(e) = e.filter(|_| bag_slot(&job.from).is_some()) else {
            return "There's nothing there to break down.".into();
        };
        let (it, known) = self.loot.items.resolve(&e);
        let Some(b) = breakdown_of(r, &it).filter(|_| known) else {
            return format!("You can't break down {}.", it.name);
        };
        if self.skill_in(id, &job.profession) < b.skill.max(1) {
            let name = self.profession_name(&job.profession);
            return format!("You need {} {name} to break down {}.", b.skill.max(1), it.name);
        }
        String::new()
    }

    /// Starts making `count` of a recipe, `<profession>/<recipe id>`, or breaks down the gear at
    /// `from` with a recipe that breaks gear down (craft).
    pub fn craft(&mut self, id: i64, reference: &str, count: i64, from: &str) {
        if !self.present(id) {
            return;
        }
        let w = self.crafts.world.clone();
        let known = w.recipe(reference).filter(|(pr, r)| {
            self.crafter(id)
                .and_then(|c| c.known.get(&pr.id))
                .is_some_and(|k| k.recipes.contains(&r.id))
        });
        let Some((pr, r)) = known else {
            self.answer(id, "error", "You don't know that recipe.");
            return;
        };
        let mut job = CraftJob {
            profession: pr.id.clone(),
            recipe: r.id.clone(),
            left: count.max(1) - 1,
            from: String::new(),
        };
        if r.makes.is_none() {
            job.left = 0;
            job.from = from.to_string();
        }
        if self.lore(id).using.is_some() {
            self.stop_using(id);
        }
        self.start_craft(id, job);
    }

    /// Starts making one of a recipe, finishing it at once if it takes no time.
    fn start_craft(&mut self, id: i64, mut job: CraftJob) {
        let w = self.crafts.world.clone();
        loop {
            let Some((_, r)) = w.recipe(&format!("{}/{}", job.profession, job.recipe)) else {
                return;
            };
            let why = self.cant_craft_job(id, r, &job);
            if !why.is_empty() {
                self.answer(id, "error", &why);
                return;
            }
            if r.time > 0.0 {
                let took = self.knack_time(id, &job.profession, r.time);
                let until = self.now().add(seconds(took));
                let label = self.recipe_name(r);
                self.lore_mut(id).using = Some(Using {
                    until,
                    craft: Some(job),
                    ..Using::default()
                });
                self.send(
                    id,
                    &ServerMessage::ObjectUsing(ObjectUsingFromServer { label, time: took }),
                );
                return;
            }
            if !self.make_one(id, &job) || job.left == 0 {
                return;
            }
            job.left -= 1;
        }
    }

    /// Finishes making one of a recipe, and starts the next if there's more.
    pub(crate) fn craft_done(&mut self, id: i64, mut job: CraftJob) {
        let m = ObjectUsingFromServer {
            label: String::new(),
            time: 0.0,
        };
        self.send(id, &ServerMessage::ObjectUsing(m));
        if !self.make_one(id, &job) || job.left == 0 {
            return;
        }
        job.left -= 1;
        self.start_craft(id, job);
    }

    /// Makes one of a recipe, if the player still can: uses up its reagents, gives what it
    /// makes, and maybe raises the skill. It says whether it made it.
    fn make_one(&mut self, id: i64, job: &CraftJob) -> bool {
        let w = self.crafts.world.clone();
        let Some((pr, r)) = w.recipe(&format!("{}/{}", job.profession, job.recipe)) else {
            return false;
        };
        if !self.crafter(id).is_some_and(|c| c.known.contains_key(&pr.id)) {
            return false;
        }
        let why = self.cant_craft_job(id, r, job);
        if !why.is_empty() {
            self.answer(id, "error", &why);
            return false;
        }
        let Some(m) = &r.makes else {
            return self.break_down(id, pr, r, &job.from);
        };
        let (made, _) = self.item_of(&m.item);
        let entry = |item: &str| Entry {
            item: item.to_string(),
            ..Entry::default()
        };
        let reagents: Vec<(Item, String, i64)> = r
            .reagents
            .iter()
            .map(|u| (self.item_of(&u.item).0, u.item.clone(), u.amount()))
            .collect();
        let Some(b) = self.loot.bags.get_mut(&id) else {
            return false;
        };
        for (_, item, n) in &reagents {
            b.take_item(item, *n);
        }
        if !b.carry(&made, &entry(&m.item), m.amount()) {
            for (it, item, n) in &reagents {
                b.carry(it, &entry(item), *n); // fits: it was just taken
            }
            self.answer(id, "error", "Your bags are full.");
            return false;
        }
        if r.inspiration {
            let now = self.now();
            if let Some(k) = self.crafter_mut(id).known.get_mut(&pr.id) {
                k.spend_inspiration(now);
            }
            self.save_profession(id, &pr.id);
        }
        self.state.worked(id, "craft", &pr.id, "");
        let text = if m.amount() > 1 {
            format!("You create {} {}.", m.amount(), made.name)
        } else {
            format!("You create {}.", made.name)
        };
        self.answer(id, "status", &text);
        let skill = self
            .crafter(id)
            .and_then(|c| c.known.get(&pr.id))
            .map_or(0, |k| k.skill);
        self.raise_skill(id, pr, skill_up_chance(r, skill));
        self.bags_changed(id);
        true
    }

    /// Breaks the gear in a carried slot down, giving its materials, and maybe raises the skill.
    /// It says whether it did.
    fn break_down(&mut self, id: i64, pr: &Profession, r: &Recipe, from: &str) -> bool {
        let Some(e) = self.bags(id).at(from) else {
            return false;
        };
        let (it, _) = self.loot.items.resolve(&e);
        let Some(b) = breakdown_of(r, &it).cloned() else {
            return false;
        };
        let rolled = self.roll_breakdown(&b);
        let made: Vec<(Item, Entry)> = rolled
            .into_iter()
            .filter_map(|g| {
                let (m, ok) = self.loot.items.resolve(&g);
                ok.then_some((m, g))
            })
            .collect();
        let Some(bags) = self.loot.bags.get_mut(&id) else {
            return false;
        };
        let before = bags.clone();
        bags.put(from, None);
        let mut got = Vec::new();
        for (m, g) in &made {
            let n = g.count.max(1);
            let one = Entry {
                item: g.item.clone(),
                ..Entry::default()
            };
            if !bags.carry(m, &one, n) {
                *bags = before;
                self.answer(id, "error", "Your bags are full.");
                return false;
            }
            got.push(if n > 1 {
                format!("{n} {}", m.name)
            } else {
                m.name.clone()
            });
        }
        let text = if got.is_empty() {
            format!("You break down {}, and get nothing from it.", it.name)
        } else {
            format!("You break down {} into {}.", it.name, got.join(", "))
        };
        self.answer(id, "status", &text);
        let skill = self
            .crafter(id)
            .and_then(|c| c.known.get(&pr.id))
            .map_or(0, |k| k.skill);
        self.raise_skill(id, pr, skill_up_chance(&breakdown_recipe(&b), skill));
        self.bags_changed(id);
        true
    }

    /// What breaking gear down by an entry gives this time: its loot without a chance always,
    /// and of the loot with one, a single roll gives at most one.
    fn roll_breakdown(&mut self, b: &Breakdown) -> Vec<Entry> {
        let mut out = Vec::new();
        let dice = (self.roll)();
        let mut past = 0.0;
        for g in &b.loot {
            if g.chance > 0.0 {
                past += g.chance;
                if dice >= past || dice < past - g.chance {
                    continue;
                }
            }
            let n = self.gathered_count(g.count);
            if n > 0 {
                out.push(Entry {
                    item: self.loot.items.item_id(&g.item).to_string(),
                    count: n,
                    ..Entry::default()
                });
            }
        }
        out
    }

    /// How many of a gathered range comes this time, 1 without one.
    pub(crate) fn gathered_count(&mut self, count: Option<[i64; 2]>) -> i64 {
        let Some([lo, hi]) = count else { return 1 };
        let hi = hi.max(lo);
        lo + (((self.roll)() * (hi - lo + 1) as f64) as i64).min(hi - lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recipes_color_and_chance_follow_the_skill() {
        let r = Recipe {
            learn: 10,
            gray: 40,
            ..Recipe::default()
        };
        assert_eq!(
            [5, 19, 20, 29, 30, 39, 40].map(|s| craft_color(&r, s)),
            ["orange", "orange", "yellow", "yellow", "green", "green", "gray"]
        );
        assert_eq!(skill_up_chance(&r, 15), 1.0);
        assert_eq!(skill_up_chance(&r, 20), 1.0);
        assert_eq!(skill_up_chance(&r, 30), 0.5);
        assert_eq!(skill_up_chance(&r, 40), 0.0);
    }
}
