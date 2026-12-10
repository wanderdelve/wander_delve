//! What play keeps of your records as the server says them: your achievements as the panel last
//! asked for them, those you've just earned to show one at a time, your standing with each
//! faction you've met, the secrets you've found, and the server's warning that it's restarting.

use std::collections::VecDeque;

use egui::Color32;
use wanderdelve_protocol::messages::{
    AchievementsFromServer, FoundSecretsFromServer, ServerMessage, ShownAchievement, ShownStanding,
};
use wanderdelve_world::factions::{MAX_POINTS, STANDINGS, standing_at};

/// How long an achievement's toast shows, in seconds.
pub const TOAST_S: f64 = 5.0;

/// An achievement just earned, to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Records {
    pub achievements: Option<AchievementsFromServer>,
    /// Achievements earned and not yet shown, and the one showing, till when.
    pub toasts: VecDeque<Toast>,
    pub showing: Option<(Toast, f64)>,
    pub standings: Vec<ShownStanding>,
    pub found: Option<FoundSecretsFromServer>,
    /// The seconds the server said it restarts in, and when it said it.
    pub restarting: Option<(i64, f64)>,
}

impl Records {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::Achievements(m) => self.achievements = Some(m.clone()),
            ServerMessage::Achievement(m) => self.toasts.push_back(Toast {
                name: m.name.clone(),
                text: m.text.clone(),
            }),
            ServerMessage::Standings(m) => self.standings = m.standings.clone(),
            ServerMessage::Standing(m) => match self.standings.iter_mut().find(|s| s.id == m.standing.id) {
                Some(s) => *s = m.standing.clone(),
                None => self.standings.push(m.standing.clone()),
            },
            ServerMessage::FoundSecrets(m) => self.found = Some(m.clone()),
            ServerMessage::Restarting(m) => self.restarting = Some((m.r#in, now)),
            _ => {}
        }
    }

    /// The toast showing at `now`, taking the next once the last's had its time.
    pub fn toast_at(&mut self, now: f64) -> Option<&Toast> {
        if self.showing.as_ref().is_none_or(|(_, until)| *until <= now) {
            self.showing = self.toasts.pop_front().map(|t| (t, now + TOAST_S));
        }
        self.showing.as_ref().map(|(t, _)| t)
    }

    /// The seconds till the server restarts, at `now`, while it's said it will.
    pub fn restarts_in(&self, now: f64) -> Option<i64> {
        let (seconds, said) = self.restarting?;
        Some((seconds as f64 - (now - said)).ceil().max(0.0) as i64)
    }
}

/// What the restart notice says with `seconds` left.
pub fn restart_words(seconds: i64) -> String {
    match seconds {
        0 => "The server is restarting now.".into(),
        1 => "The server restarts in 1 second.".into(),
        60 => "The server restarts in 1 minute.".into(),
        n if n > 60 && n % 60 == 0 => format!("The server restarts in {} minutes.", n / 60),
        n => format!("The server restarts in {n} seconds."),
    }
}

/// The achievements by category, in the order each first comes, each with how many are earned.
pub fn categories(list: &[ShownAchievement]) -> Vec<(String, usize, Vec<&ShownAchievement>)> {
    let mut out: Vec<(String, usize, Vec<&ShownAchievement>)> = Vec::new();
    for a in list {
        let name = if a.category.is_empty() {
            "General"
        } else {
            &a.category
        };
        let earned = usize::from(!a.earned_at.is_empty());
        match out.iter_mut().find(|(c, _, _)| c == name) {
            Some((_, n, items)) => {
                *n += earned;
                items.push(a);
            }
            None => out.push((name.to_string(), earned, vec![a])),
        }
    }
    out
}

/// The titles a character can pick: those of the achievements it's earned, as (id, title).
pub fn titles(list: &[ShownAchievement]) -> Vec<(String, String)> {
    list.iter()
        .filter(|a| !a.earned_at.is_empty() && !a.title.is_empty())
        .map(|a| (a.id.clone(), a.title.clone()))
        .collect()
}

/// What a row says of how far it's got: when, and in the account view by whom, it was earned, or
/// a count toward a goal over 1, or nothing.
pub fn progress_words(a: &ShownAchievement, account: bool) -> String {
    if !a.earned_at.is_empty() {
        let day = a.earned_at.get(..10).unwrap_or(&a.earned_at);
        return if account && !a.by.is_empty() {
            format!("Earned {day} by {}", a.by)
        } else {
            format!("Earned {day}")
        };
    }
    if a.goal > 1 {
        format!("{} / {}", a.have.min(a.goal), a.goal)
    } else {
        String::new()
    }
}

/// The headings and the factions under each, in order: each group where its first faction comes,
/// Other after them, and Inactive last.
pub fn grouped(list: &[ShownStanding]) -> Vec<(String, Vec<&ShownStanding>)> {
    let heading = |s: &ShownStanding| -> (u8, String) {
        if s.inactive {
            (2, "Inactive".into())
        } else if s.group.is_empty() {
            (1, "Other".into())
        } else {
            (0, s.group.clone())
        }
    };
    let mut out: Vec<(u8, String, Vec<&ShownStanding>)> = Vec::new();
    for s in list {
        let (rank, h) = heading(s);
        match out.iter_mut().find(|(_, o, _)| *o == h) {
            Some((_, _, v)) => v.push(s),
            None => out.push((rank, h, vec![s])),
        }
    }
    // Groups where their first faction comes, then Other, then Inactive.
    out.sort_by_key(|(rank, _, _)| *rank);
    out.into_iter().map(|(_, h, v)| (h, v)).collect()
}

/// How far through its standing `points` are: its name, the points into it, and its width.
/// Exalted's are out of 999.
pub fn progress_of(points: i64) -> (&'static str, i64, i64) {
    let at = standing_at(points);
    let top = STANDINGS.get(at + 1).map_or(MAX_POINTS, |s| s.from);
    let into = points - STANDINGS[at].from;
    (STANDINGS[at].name, into, top - STANDINGS[at].from)
}

/// What a faction's bar says: its standing, and the points into it of its width.
pub fn bar_words(points: i64) -> String {
    let (name, into, of) = progress_of(points);
    format!("{name} {into} / {of}")
}

/// A standing's colour, red for Hated through to cyan for Exalted.
pub fn standing_color(id: &str) -> Color32 {
    match id {
        "hated" => Color32::from_rgb(0xb8, 0x18, 0x18),
        "hostile" => Color32::from_rgb(0xd2, 0x3a, 0x1e),
        "unfriendly" => Color32::from_rgb(0xd8, 0x78, 0x1e),
        "neutral" => Color32::from_rgb(0xd8, 0xc4, 0x1e),
        "friendly" => Color32::from_rgb(0x3e, 0xa8, 0x3e),
        "honored" => Color32::from_rgb(0x2f, 0xb0, 0x6b),
        "revered" => Color32::from_rgb(0x2f, 0xb0, 0xa0),
        _ => Color32::from_rgb(0x28, 0xc8, 0xd8),
    }
}

/// What a placed object with no label is called, by its kind: `old-chest` as `Old chest`.
pub fn kind_words(kind: &str) -> String {
    crate::professions::station_words(kind)
}
