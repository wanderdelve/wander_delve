//! Tooltips over what's under the pointer in play: a status's and an action slot's ability's, as
//! the old client's `play/statusTooltip.js` and `play/abilityTooltip.js` word them, drawn as one
//! box by the pointer.

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use wanderdelve_protocol::messages::AbilityNumber;
use wanderdelve_rules::combat::Ability;
use wanderdelve_rules::combat::Cost;

use crate::hud::StatusView;

/// What a tooltip says: a name, rows of two sides each (the left in red when it's short), lines
/// of their own colours, and what it does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tip {
    pub name: String,
    pub rows: Vec<(String, String, bool)>,
    pub lines: Vec<(String, Color32)>,
    pub words: String,
}

/// An item's tooltip, as its slot on a bar shows it, for a character at `level`.
pub fn item_tip(item: &wanderdelve_protocol::messages::ShownItem, level: i64) -> Tip {
    let lines = crate::items::item_lines(item, level)
        .into_iter()
        .map(|line| {
            let mut text = if line.right.is_empty() {
                line.left
            } else {
                format!("{}  {}", line.left, line.right)
            };
            if !line.aside.is_empty() {
                text = format!("{text} {}", line.aside);
            }
            (text, crate::items_view::look_color(line.look))
        })
        .collect();
    Tip {
        name: item.name.clone(),
        lines,
        ..Default::default()
    }
}

const NAME: Color32 = Color32::from_rgb(0xff, 0xd0, 0x70);
const ROW: Color32 = Color32::from_gray(210);
const SHORT: Color32 = Color32::from_rgb(0xff, 0x60, 0x60);
const NUMBERS: Color32 = Color32::from_rgb(0x9c, 0xe0, 0x8c);
const WORDS: Color32 = Color32::from_rgb(0xff, 0xd8, 0x80);
/// Nearly opaque, so what's under it doesn't show through.
const FILL: Color32 = Color32::from_rgba_premultiplied(16, 14, 19, 245);
const EDGE: Color32 = Color32::from_rgba_premultiplied(89, 89, 89, 89);
const W: f32 = 260.0;
const PAD: f32 = 6.0;

/// A status's tooltip: its name, how many stacks it has and how long it has left, and what it
/// does.
pub fn status_tip(s: &StatusView, description: &str) -> Tip {
    let stacks = if s.stacks > 1 {
        format!("{} stacks", s.stacks)
    } else {
        String::new()
    };
    let left = s
        .left
        .map_or(String::new(), |l| format!("{} left", crate::death::clock(l)));
    Tip {
        name: s.name.clone(),
        rows: if stacks.is_empty() && left.is_empty() {
            Vec::new()
        } else {
            vec![(stacks, left, false)]
        },
        lines: Vec::new(),
        words: description.to_string(),
    }
}

/// Attack's tooltip.
pub fn attack_tip() -> Tip {
    Tip {
        name: "Attack".into(),
        words: "Auto-attack your target, or stop.".into(),
        ..Tip::default()
    }
}

/// The tooltip for one of your abilities, by id, as it comes to for you now, and whether to ask
/// the server for its numbers again.
pub fn your_ability_tip(
    id: &str,
    scene: &crate::scene::Scene,
    book: &crate::hud::Book,
    numbers: &mut Numbers,
) -> Option<(Tip, bool)> {
    if id == crate::bars::ATTACK {
        return Some((attack_tip(), false));
    }
    let you = scene.you.as_ref()?;
    let ability = book.class(&you.class)?.ability(id)?;
    let ask = numbers.ask(id, scene.now());
    let facts = Facts {
        resources: Some(&scene.resources),
        cooldown_left: scene
            .cooldowns
            .get(id)
            .map_or(0.0, |(_, until)| until - scene.now()),
        numbers: numbers.of(id),
    };
    Some((ability_tip(ability, &ability.description, &facts), ask))
}

/// Seconds as a tooltip says them: "1.5 sec", or "2 min" from a minute.
pub fn seconds(s: f64) -> String {
    let short = |v: f64| format!("{}", (v * 10.0).round() / 10.0);
    if s >= 60.0 {
        format!("{} min", short(s / 60.0))
    } else {
        format!("{} sec", short(s))
    }
}

/// What an ability costs, as "30 mana, 2 combo".
pub fn cost_words(costs: &[Cost]) -> String {
    costs
        .iter()
        .map(|c| {
            let r = &c.resource;
            if c.per_second > 0.0 {
                return format!("{} {r} a second", c.per_second);
            }
            let least = if c.percent > 0.0 {
                format!("{}%", c.percent)
            } else {
                format!("{}", c.amount)
            };
            if c.all {
                format!("{least}+ {r}, spends it all")
            } else if c.up_to > 0.0 {
                format!("{least} to {} {r}", c.up_to)
            } else {
                format!("{least} {r}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn title(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

fn span(min: f64, max: f64) -> String {
    let n = |v: f64| format!("{}", v.round());
    if min.round() == max.round() {
        n(min)
    } else {
        format!("{} to {}", n(min), n(max))
    }
}

fn kind_words(school: &str, does: &str) -> String {
    [title(school), does.to_string()]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What one of an ability's numbers says by itself, as a line, and as the value a description
/// names it by.
pub fn number_words(n: &AbilityNumber) -> (String, String) {
    let value = span(n.min, n.max);
    match n.kind.as_str() {
        "damage" => (format!("{value} {}", kind_words(&n.school, "damage")), value),
        "heal" => (format!("Heals {value}"), value),
        "absorb" => (format!("Absorbs {value}"), value),
        "periodic" => {
            let what = if n.does == "heal" {
                format!("Heals {value}")
            } else {
                format!("{value} {}", kind_words(&n.school, "damage"))
            };
            let total = if n.ticks > 0 {
                format!(
                    ", {} in all",
                    span(n.min * n.ticks as f64, n.max * n.ticks as f64)
                )
            } else {
                String::new()
            };
            (format!("{what} every {}{total}", seconds(n.every)), value)
        }
        "status" if n.duration > 0.0 => (
            format!("{}: {}", n.name, seconds(n.duration)),
            seconds(n.duration),
        ),
        "status" => (String::new(), n.name.clone()),
        _ => (String::new(), String::new()),
    }
}

/// A description with each `{param}` it names put in from `numbers`, and the lines of the
/// numbers it doesn't name. Till the numbers come, a named one shows as "...".
pub fn described(description: &str, numbers: Option<&[AbilityNumber]>) -> (String, Vec<String>) {
    let mut named = Vec::new();
    let mut text = String::new();
    let mut rest = description;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}').map(|c| open + c) else {
            break;
        };
        let param = &rest[open + 1..close];
        let fits = param.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && param
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        text.push_str(&rest[..open]);
        match (fits, numbers) {
            (true, None) => text.push_str("..."),
            (true, Some(numbers)) => match numbers.iter().position(|n| n.param == param) {
                Some(k) => {
                    named.push(k);
                    text.push_str(&number_words(&numbers[k]).1);
                }
                None => text.push_str(&rest[open..=close]),
            },
            (false, _) => text.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    text.push_str(rest);
    let lines = numbers
        .unwrap_or_default()
        .iter()
        .enumerate()
        .filter(|(k, _)| !named.contains(k))
        .map(|(_, n)| number_words(n).0)
        .filter(|l| !l.is_empty())
        .collect();
    (text, lines)
}

/// What you have now that an ability's tooltip tells against: your resources, the seconds left
/// on its cooldown, and its numbers as the server's worked them out for you, if it has yet.
#[derive(Debug, Clone, Default)]
pub struct Facts<'a> {
    pub resources: Option<&'a std::collections::BTreeMap<String, f64>>,
    pub cooldown_left: f64,
    pub numbers: Option<&'a [AbilityNumber]>,
}

/// An ability's tooltip: its cost (red when you're short) and range, its cast and cooldown, what
/// it needs in hand, the cooldown left, its numbers and what it does.
pub fn ability_tip(a: &Ability, description: &str, facts: &Facts<'_>) -> Tip {
    let short = facts.resources.is_some_and(|have| {
        a.cost.iter().any(|c| {
            c.percent == 0.0 && c.amount > 0.0 && have.get(&c.resource).copied().unwrap_or(0.0) < c.amount
        })
    });
    let range = if a.range.melee {
        "Melee Range".to_string()
    } else if a.range.feet > 0.0 {
        format!("{} ft range", a.range.feet)
    } else {
        String::new()
    };
    let cast = if a.channel.as_ref().is_some_and(|c| c.duration > 0.0) {
        "Channeled".to_string()
    } else if a.cast_time > 0.0 {
        format!("{} cast", seconds(a.cast_time))
    } else {
        "Instant".to_string()
    };
    let cooldown = match (a.cooldown > 0.0, a.charges > 1) {
        (false, _) => String::new(),
        (true, true) => format!("{} cooldown, {} charges", seconds(a.cooldown), a.charges),
        (true, false) => format!("{} cooldown", seconds(a.cooldown)),
    };
    let rows = [(cost_words(&a.cost), range, short), (cast, cooldown, false)]
        .into_iter()
        .filter(|(l, r, _)| !l.is_empty() || !r.is_empty())
        .collect();
    let mut lines = Vec::new();
    let wielding = a
        .requires
        .iter()
        .find(|c| !c.wielding.is_empty())
        .map(|c| c.wielding.as_str());
    let held = match wielding {
        Some("shield") => Some("Shield"),
        Some("oneHanded") => Some("One-Handed Weapon"),
        Some("twoHanded") => Some("Two-Handed Weapon"),
        Some("dual") => Some("Two Weapons"),
        _ => None,
    };
    if let Some(held) = held {
        lines.push((format!("Requires {held}"), ROW));
    }
    if facts.cooldown_left > 0.0 {
        lines.push((
            format!("Cooldown remaining: {}", seconds(facts.cooldown_left.ceil())),
            Color32::WHITE,
        ));
    }
    let (words, numbers) = described(description, facts.numbers);
    lines.extend(numbers.into_iter().map(|l| (l, NUMBERS)));
    Tip {
        name: if a.name.is_empty() {
            a.id.clone()
        } else {
            a.name.clone()
        },
        rows,
        lines,
        words,
    }
}

/// Draws a tooltip's box by `pointer`, kept inside `view`.
pub fn draw(painter: &Painter, view: Rect, pointer: Pos2, tip: &Tip) {
    let ink = |text: &str, size: f32, color: Color32| {
        painter.layout(text.to_string(), FontId::proportional(size), color, W - 2.0 * PAD)
    };
    let name = ink(&tip.name, 14.0, NAME);
    let lines: Vec<_> = tip.lines.iter().map(|(l, c)| ink(l, 12.0, *c)).collect();
    let words = (!tip.words.is_empty()).then(|| ink(&tip.words, 12.0, WORDS));
    const ROW_H: f32 = 16.0;
    let height = PAD * 2.0
        + name.size().y
        + tip.rows.len() as f32 * ROW_H
        + lines.iter().map(|g| g.size().y).sum::<f32>()
        + words.as_ref().map_or(0.0, |g| g.size().y + 4.0);
    let mut at = pointer + vec2(16.0, 16.0);
    at.x = at.x.min(view.right() - W - PAD).max(view.left());
    // One that won't fit below the pointer goes above it, clear of what it's about.
    if at.y + height + PAD > view.bottom() {
        at.y = pointer.y - 16.0 - height;
    }
    at.y = at.y.max(view.top());
    let rect = Rect::from_min_size(at, vec2(W, height));
    painter.rect(
        rect,
        CornerRadius::same(4),
        FILL,
        Stroke::new(1.0, EDGE),
        StrokeKind::Inside,
    );
    let (left, right) = (rect.left() + PAD, rect.right() - PAD);
    let mut y = rect.top() + PAD;
    let h = name.size().y;
    painter.galley(pos2(left, y), name, Color32::WHITE);
    y += h;
    for (l, r, short) in &tip.rows {
        let font = FontId::proportional(12.0);
        painter.text(
            pos2(left, y),
            Align2::LEFT_TOP,
            l,
            font.clone(),
            if *short { SHORT } else { ROW },
        );
        painter.text(pos2(right, y), Align2::RIGHT_TOP, r, font, ROW);
        y += ROW_H;
    }
    for line in lines {
        let h = line.size().y;
        painter.galley(pos2(left, y), line, Color32::WHITE);
        y += h;
    }
    if let Some(words) = words {
        painter.galley(pos2(left, y + 4.0), words, Color32::WHITE);
    }
}

/// How old an ability's numbers get before its tooltip asks for them again, in seconds, since
/// what you have on you changes them.
pub const NUMBERS_S: f64 = 2.0;

/// What your abilities come to for you, as the server's worked them out for their tooltips, by
/// id, with when each was last asked for.
#[derive(Debug, Clone, Default)]
pub struct Numbers {
    by: std::collections::HashMap<String, (f64, Option<Vec<AbilityNumber>>)>,
}

impl Numbers {
    /// Whether to ask for `id`'s numbers at `now`: never asked, or asked over NUMBERS_S ago. A
    /// yes counts as asking.
    pub fn ask(&mut self, id: &str, now: f64) -> bool {
        match self.by.get_mut(id) {
            Some((asked, _)) if now - *asked < NUMBERS_S => false,
            Some((asked, _)) => {
                *asked = now;
                true
            }
            None => {
                self.by.insert(id.to_string(), (now, None));
                true
            }
        }
    }

    /// Keeps what the server says an ability comes to.
    pub fn heard(&mut self, id: &str, numbers: &[AbilityNumber], now: f64) {
        let entry = self.by.entry(id.to_string()).or_insert((now, None));
        entry.1 = Some(numbers.to_vec());
    }

    /// An ability's numbers, the last the server said, if it has.
    pub fn of(&self, id: &str) -> Option<&[AbilityNumber]> {
        self.by.get(id).and_then(|(_, n)| n.as_deref())
    }

    /// Forgets them all, as your level or build changes.
    pub fn clear(&mut self) {
        self.by.clear();
    }
}
