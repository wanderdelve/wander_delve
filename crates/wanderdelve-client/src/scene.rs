//! What you know of the game around you, as the server tells it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use wanderdelve_protocol::messages::{
    Character, DeathFromServer, NamedSpot, PartyFromServer, PartyStatusFromServer, ServerMessage, ShownStatus,
};

/// A cast or channel of yours under way.
#[derive(Debug, Clone, PartialEq)]
pub struct Cast {
    pub class: String,
    pub ability: String,
    /// When it began and how long it takes, in the scene's seconds.
    pub from: f64,
    pub length: f64,
    /// Whether it's a channel, whose bar drains rather than fills.
    pub channel: bool,
}

/// What became of an ability you pressed, as its slot shows: pressed and not answered yet, gone
/// off, or refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Pressed,
    Went,
    Refused,
}

impl Answer {
    /// How long a slot shows it, in seconds.
    fn lasts(self) -> f64 {
        match self {
            Answer::Pressed => 0.25,
            Answer::Went | Answer::Refused => 0.45,
        }
    }
}

/// You and everyone near you.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Scene {
    /// You, once welcomed.
    pub you: Option<Character>,
    /// Everyone else near you, by id.
    pub near: BTreeMap<i64, Character>,
    /// The classes you may pick from, when the server asks you to pick one.
    pub classes: Vec<String>,
    /// Your resources, such as mana or rage, and their most, by name.
    pub resources: BTreeMap<String, f64>,
    pub max_resources: BTreeMap<String, f64>,
    /// Where you stand with death, once the server's said, and when it said it.
    pub death: Option<(DeathFromServer, f64)>,
    /// Your party, while you're in one, and how each of its members last was, by id.
    pub party: Option<PartyFromServer>,
    pub party_status: BTreeMap<i64, PartyStatusFromServer>,
    /// The marks over targets your party sees, or you alone, by target.
    pub marks: BTreeMap<i64, String>,
    /// The statuses you picked for the spots round each party grid cell.
    pub grid_spots: Vec<wanderdelve_protocol::messages::GridSpot>,
    /// The summons that obey you, the first on the pet frame and bar.
    pub pets: Vec<wanderdelve_protocol::messages::ShownPet>,
    /// Your breath under water and fatigue at sea while either isn't full, by kind: as the
    /// server last said, and when.
    pub breath: BTreeMap<String, (wanderdelve_protocol::messages::BreathFromServer, f64)>,
    /// Your experience, as the server last said it.
    pub xp: Option<wanderdelve_protocol::messages::XpFromServer>,
    /// Your build, the quest-taught abilities you know when the server's said, and your bars
    /// once it's said you've set them.
    pub build: wanderdelve_rules::combat::Build,
    pub learned: Option<BTreeSet<String>>,
    pub bars: Option<Vec<Vec<String>>>,
    /// A phone's own bars, as its registers fire them, if it's set them.
    pub phone_bars: Option<Vec<Vec<String>>>,
    /// Your abilities' cooldowns by id, your lockouts by school, and your global cooldown, each
    /// from when it began to when it ends.
    pub cooldowns: HashMap<String, crate::bars::Wait>,
    pub lockouts: HashMap<String, crate::bars::Wait>,
    pub gcd: crate::bars::Wait,
    /// Where ghosts on your continent can be brought back by a spirit healer, and someone's offer
    /// to bring you back, by their name, with when it runs out.
    pub graveyards: Vec<NamedSpot>,
    pub offer: Option<(String, f64)>,
    /// What you're casting or channelling, while you are.
    pub casting: Option<Cast>,
    /// Where each unit is drawn this frame, by id, as walking eases it along: where things over
    /// them are placed. One not here is where the server last put it.
    pub shown: HashMap<i64, [f64; 3]>,
    /// Your focus, a second unit you keep an eye on beside your target, or 0 for none. It stays
    /// while you target other things and through your own death, and goes when its unit does: a
    /// mob dying, or anyone leaving your area or the game.
    pub focus: i64,
    /// The ability you pressed that waits to fire as soon as it can, or "" for none.
    pub queued: String,
    /// Who you're auto-attacking, or 0 for no one.
    pub attacking: i64,
    /// What last became of each ability you pressed, and when, for its slot to show.
    answers: HashMap<String, (Answer, f64)>,
    /// The time now, in seconds on the caller's clock (`advance`), for what runs out.
    now: f64,
    /// When each unit's status was last heard of, by unit, status and who put it on, for how long
    /// it has left.
    heard: HashMap<(i64, String, i64), f64>,
}

impl Scene {
    /// Where unit `c` is drawn.
    pub fn shown_at(&self, c: &Character) -> [f64; 3] {
        self.shown.get(&c.id).copied().unwrap_or(c.at)
    }

    /// The time now, in seconds on the scene's clock.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// Moves the scene's clock on to `now`, in seconds.
    pub fn advance(&mut self, now: f64) {
        self.now = now;
    }

    /// The breath and fatigue bars to show, by kind, each how full, 0 to 1, run on from what the
    /// server last said.
    pub fn breath_bars(&self) -> Vec<(&str, f32)> {
        self.breath
            .iter()
            .map(|(kind, (m, said))| {
                let full = if m.most > 0.0 {
                    ((m.left + m.rate * (self.now - said)) / m.most).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (kind.as_str(), full as f32)
            })
            .collect()
    }

    /// How many seconds unit `id`'s status `s` has left, or None for one that doesn't run out.
    pub fn left(&self, id: i64, s: &ShownStatus) -> Option<f64> {
        if s.lasts <= 0.0 {
            return None;
        }
        let heard = self
            .heard
            .get(&(id, s.status.clone(), s.from))
            .copied()
            .unwrap_or(self.now);
        Some((s.lasts - (self.now - heard)).max(0.0))
    }

    /// Notes what became of `ability` just now, for its slot to show.
    pub fn answered(&mut self, ability: &str, answer: Answer) {
        self.answers.insert(ability.to_string(), (answer, self.now));
    }

    /// What became of `ability`, while its slot shows it, and how much of that's left, 1 to 0.
    pub fn answer_to(&self, ability: &str) -> Option<(Answer, f32)> {
        let &(answer, at) = self.answers.get(ability)?;
        let left = 1.0 - (self.now - at) / answer.lasts();
        (left > 0.0).then_some((answer, left.min(1.0) as f32))
    }

    /// Whether you're casting or channelling `ability`.
    pub fn casting_now(&self, ability: &str) -> bool {
        self.cast_share().is_some() && self.casting.as_ref().is_some_and(|c| c.ability == ability)
    }

    /// How far through your cast or channel you are, 0 to 1, as its bar fills or drains, while
    /// you're in one.
    pub fn cast_share(&self) -> Option<f32> {
        let cast = self.casting.as_ref()?;
        let done = (self.now - cast.from) / cast.length.max(1e-9);
        if done >= 1.0 {
            return None;
        }
        let done = done.clamp(0.0, 1.0) as f32;
        Some(if cast.channel { 1.0 - done } else { done })
    }

    /// How many seconds until you're let go of your body anyway, while you lie dead.
    pub fn release_in(&self) -> Option<f64> {
        let (death, heard) = self.death.as_ref()?;
        (death.state == "dead" && death.release_in > 0.0)
            .then(|| (death.release_in - (self.now - heard)).max(0.0))
    }

    /// The Focus action: your target becomes your focus. With no target, or your focus targeted,
    /// it clears.
    pub fn toggle_focus(&mut self) {
        let target = self.you.as_ref().map_or(0, |you| you.target);
        self.focus = if target == self.focus { 0 } else { target };
    }

    /// You're standing at `at`: you walk yourself, and the server tells only others.
    pub fn stand_at(&mut self, at: [f64; 3]) {
        if let Some(you) = self.you.as_mut() {
            you.at = at;
        }
    }

    /// Whether you let go of your `target`, as it's gone too far from you and isn't in your party.
    pub fn lets_go(&self, target: i64) -> bool {
        let Some(you) = self.you.as_ref().filter(|_| target != 0) else {
            return false;
        };
        let gap = self.unit(target).map(|c| crate::usable::distance(c.at, you.at));
        let in_party = self
            .party
            .as_ref()
            .is_some_and(|p| p.members.iter().any(|m| m.id == target));
        crate::targeting::drops_target(gap, in_party)
    }

    /// The unit with id `id`, you or another.
    pub fn unit(&self, id: i64) -> Option<&Character> {
        if self.you_id() == Some(id) {
            return self.you.as_ref();
        }
        self.near.get(&id)
    }

    /// Notes when a unit's statuses were heard, as it comes in whole.
    fn heard_whole(&mut self, c: &Character) {
        self.heard.retain(|k, _| k.0 != c.id);
        for s in &c.statuses {
            self.heard.insert((c.id, s.status.clone(), s.from), self.now);
        }
    }

    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::PickClass(m) => self.classes = m.classes.clone(),
            ServerMessage::Welcome(m) => {
                self.classes.clear();
                self.heard_whole(&m.you);
                self.you = Some(m.you.clone());
            }
            ServerMessage::Snapshot(m) => {
                let you = self.you_id();
                self.heard.retain(|k, _| Some(k.0) == you);
                self.near = m
                    .characters
                    .iter()
                    .filter(|c| Some(c.id) != you)
                    .map(|c| (c.id, c.clone()))
                    .collect();
                for c in m.characters.iter().filter(|c| Some(c.id) != you) {
                    self.heard_whole(c);
                }
            }
            ServerMessage::Appear(m) if Some(m.character.id) != self.you_id() => {
                self.heard_whole(&m.character);
                self.near.insert(m.character.id, m.character.clone());
            }
            ServerMessage::Health(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.health = m.health;
                    c.max_health = m.max_health;
                }
            }
            ServerMessage::Hit(m) if m.max_health > 0.0 => {
                if let Some(c) = self.character_mut(m.on) {
                    c.health = m.health;
                    c.max_health = m.max_health;
                }
            }
            ServerMessage::Level(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.level = m.level;
                }
            }
            ServerMessage::Absorb(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.absorb = m.absorb;
                }
            }
            ServerMessage::Targeted(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.target = m.target;
                }
            }
            ServerMessage::Targetable(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.untargetable = !m.targetable;
                }
            }
            ServerMessage::Stealth(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.stealth = if m.shown == "none" {
                        String::new()
                    } else {
                        m.shown.clone()
                    };
                }
            }
            ServerMessage::Using(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.using = m.using;
                }
            }
            ServerMessage::StatusOn(m) => {
                let now = self.now;
                if let Some(c) = self.character_mut(m.id) {
                    c.statuses.retain(|s| !(s.status == m.status && s.from == m.from));
                    c.statuses.push(ShownStatus {
                        status: m.status.clone(),
                        from: m.from,
                        class: m.class.clone(),
                        stacks: m.stacks,
                        lasts: m.lasts,
                    });
                    self.heard.insert((m.id, m.status.clone(), m.from), now);
                }
            }
            ServerMessage::StatusChanged(m) => {
                let now = self.now;
                if let Some(c) = self.character_mut(m.id)
                    && let Some(s) = c
                        .statuses
                        .iter_mut()
                        .find(|s| s.status == m.status && s.from == m.from)
                {
                    s.stacks = m.stacks;
                    s.lasts = m.lasts;
                    self.heard.insert((m.id, m.status.clone(), m.from), now);
                }
            }
            ServerMessage::StatusGone(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.statuses.retain(|s| !(s.status == m.status && s.from == m.from));
                }
                self.heard.remove(&(m.id, m.status.clone(), m.from));
            }
            ServerMessage::Died(m) if m.id == self.focus && m.id < 0 => {
                self.focus = 0;
                self.hear(message);
            }
            ServerMessage::Died(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.dead = true;
                    c.yielded = m.yielded;
                    c.health = 0.0;
                    c.statuses.clear();
                }
            }
            ServerMessage::Death(m) => {
                if let Some(you) = self.you.as_mut() {
                    you.dead = m.state == "dead";
                    you.ghost = m.state == "ghost";
                }
                if m.state == "alive" {
                    self.offer = None;
                }
                self.death = Some((m.clone(), self.now));
            }
            ServerMessage::Party(m) => {
                self.party_status
                    .retain(|id, _| m.members.iter().any(|p| p.id == *id));
                self.party = (!m.members.is_empty()).then(|| m.clone());
            }
            ServerMessage::Marks(m) => {
                self.marks = m.marks.iter().map(|k| (k.target, k.mark.clone())).collect();
            }
            ServerMessage::PartyStatus(m) => {
                self.party_status.insert(m.id, m.clone());
            }
            ServerMessage::Build(m) => {
                self.build = wanderdelve_rules::combat::Build {
                    specialization: m.specialization.clone(),
                    talents: m.talents.clone(),
                };
            }
            ServerMessage::Learned(m) => self.learned = Some(m.abilities.iter().cloned().collect()),
            ServerMessage::Bars(m) if m.phone => self.phone_bars = Some(m.bars.clone()),
            ServerMessage::Bars(m) => self.bars = Some(m.bars.clone()),
            ServerMessage::GridSpots(m) => self.grid_spots = m.spots.clone(),
            ServerMessage::Pets(m) => self.pets = m.pets.clone(),
            ServerMessage::Xp(m) => self.xp = Some(m.clone()),
            ServerMessage::Breath(m) => {
                if m.rate == 0.0 && m.left >= m.most {
                    self.breath.remove(&m.kind);
                } else {
                    self.breath.insert(m.kind.clone(), (m.clone(), self.now));
                }
            }
            ServerMessage::Queued(m) => self.queued = m.ability.clone(),
            ServerMessage::Attacking(m) => {
                if m.target != 0 && self.attacking != m.target {
                    self.answered(crate::bars::ATTACK, Answer::Went);
                }
                self.attacking = m.target;
            }
            ServerMessage::Refused(m) if !m.ability.is_empty() => {
                self.answered(&m.ability, Answer::Refused);
            }
            ServerMessage::Cooldown(m) => {
                if m.seconds > 0.0 {
                    self.cooldowns
                        .insert(m.ability.clone(), (self.now, self.now + m.seconds));
                } else {
                    self.cooldowns.remove(&m.ability);
                }
            }
            ServerMessage::Lockout(m) => {
                self.lockouts
                    .insert(m.school.clone(), (self.now, self.now + m.seconds));
            }
            ServerMessage::Used(m) if Some(m.id) == self.you_id() => {
                self.answered(&m.ability, Answer::Went);
                if m.gcd > 0.0 {
                    self.gcd = (self.now, self.now + m.gcd);
                }
                let (length, channel) = match &m.channel {
                    Some(c) if c.duration > 0.0 => (c.duration, true),
                    _ => (m.cast_time, false),
                };
                if length > 0.0 {
                    self.casting = Some(Cast {
                        class: m.class.clone(),
                        ability: m.ability.clone(),
                        from: self.now,
                        length,
                        channel,
                    });
                }
            }
            ServerMessage::Stopped(m) if Some(m.id) == self.you_id() => self.casting = None,
            ServerMessage::PushedBack(m) if Some(m.id) == self.you_id() => {
                let now = self.now;
                if let Some(c) = self.casting.as_mut() {
                    if c.channel {
                        c.length = (c.length - m.seconds).max(now - c.from);
                    } else {
                        c.length += m.seconds;
                    }
                }
            }
            ServerMessage::Graveyards(m) => self.graveyards = m.graveyards.clone(),
            ServerMessage::ResurrectOffer(m) => self.offer = Some((m.name.clone(), self.now + m.expires_in)),
            ServerMessage::Resources(m) => {
                self.resources = m.resources.clone();
                self.max_resources = m.max.clone();
            }
            ServerMessage::Look(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.form = m.look.clone();
                }
            }
            ServerMessage::Size(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.size = m.size;
                }
            }
            ServerMessage::Moved(m) => {
                if let Some(c) = self.character_mut(m.id) {
                    c.at = m.at;
                    c.yaw = m.yaw;
                }
            }
            ServerMessage::Vanish(m) if m.id == self.focus => {
                self.focus = 0;
                self.hear(message);
            }
            ServerMessage::Vanish(m) => {
                self.near.remove(&m.id);
            }
            _ => {}
        }
    }

    fn you_id(&self) -> Option<i64> {
        self.you.as_ref().map(|c| c.id)
    }

    fn character_mut(&mut self, id: i64) -> Option<&mut Character> {
        if self.you_id() == Some(id) {
            return self.you.as_mut();
        }
        self.near.get_mut(&id)
    }
}
