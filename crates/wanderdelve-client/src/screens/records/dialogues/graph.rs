//! A dialogue as a graph, as the old browser editor drew it: each line a card dragged by its top,
//! with its choices under it and an arrow from each to the line it goes to. Dragging where it's
//! empty, or scrolling, moves the view, pinching or scrolling with Ctrl zooms it, and a double
//! click there adds a line.

use std::collections::BTreeMap;

use egui::emath::TSTransform;
use egui::epaint::CubicBezierShape;
use egui::{Color32, LayerId, Pos2, Rangef, Rect, Sense, Shape, Stroke, UiBuilder, Vec2, vec2};
use serde_json::{Map, Value};
use wanderdelve_edit::catalog_dialogues::{Aim, ChoiceChange, DOES, unreachable};

use super::when::{Quests, new_when, when_editor};
use super::{Change, aim_of};
use crate::screens::records::{RecordsScreen, red};
use crate::theme;

/// How wide a card is, and about how tall one that's just been added.
const CARD: Vec2 = vec2(330.0, 220.0);
/// How far apart cards are put.
const GAP: f32 = 30.0;
/// Where the start shows as a dialogue's opened.
const START: Vec2 = vec2(GAP, GAP);
const ARROW: Color32 = Color32::from_rgb(214, 178, 94);

/// How far it zooms out and in.
const ZOOM: Rangef = Rangef { min: 0.2, max: 1.5 };

/// How the graph is looked at.
pub(super) struct Graph {
    /// The dialogue shown, to look at its start when that changes.
    of: String,
    /// Where the graph's 0, 0 is in the view, before it's zoomed.
    pan: Vec2,
    /// How big it's drawn, 1 for full size.
    zoom: f32,
    /// How big the view was when last drawn.
    view: Vec2,
    /// Bring every card into view once they're drawn.
    fit: bool,
    /// Where that was as the view was pressed, while it's dragged.
    held: Option<Vec2>,
    /// The card being dragged, and how far.
    dragging: Option<(String, Vec2)>,
    /// A line just added, to bring into view and type in.
    pub added: Option<String>,
}

/// What a choice that does something says it does.
fn does(what: &str) -> &str {
    match what {
        "close" => "ends the talk",
        "vendor" => "opens the shop",
        "train" => "opens training",
        "mail" => "opens their mail",
        "home" => "makes this place your home",
        other => other,
    }
}

fn aim_words(aim: &Aim) -> String {
    match aim {
        Aim::Line(key) => format!("to {key}"),
        Aim::Do(what) => does(what).to_string(),
    }
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// Where a line says it goes in the graph.
fn placed(line: &Value) -> Option<Vec2> {
    let at: [f32; 2] = serde_json::from_value(line.get("at")?.clone()).ok()?;
    Some(at.into())
}

/// An arrow from a choice, out of its card's right side at `from`, to the card `to`: into its left
/// side when that's ahead, or else its top.
fn arrow(from: Pos2, to: Rect) -> Shape {
    let back = to.left() < from.x;
    let end = if back {
        to.center_top()
    } else {
        to.left_top() + vec2(0.0, 16.0)
    };
    let bend = ((end.x - from.x).abs() / 2.0).max(60.0);
    let (pull, along) = if back {
        (vec2(0.0, -(end.y - from.y).abs().max(80.0)), vec2(0.0, 1.0))
    } else {
        (vec2(-bend, 0.0), vec2(1.0, 0.0))
    };
    let stroke = Stroke::new(2.0, ARROW);
    let points = [from, from + vec2(bend, 0.0), end + pull, end];
    let line = CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke);
    let (base, side) = (end - along * 9.0, along.rot90() * 5.0);
    let head = Shape::convex_polygon(vec![end, base + side, base - side], ARROW, Stroke::NONE);
    Shape::Vec(vec![line.into(), head])
}

impl Default for Graph {
    fn default() -> Graph {
        Graph {
            of: String::new(),
            pan: Vec2::ZERO,
            zoom: 1.0,
            view: Vec2::ZERO,
            fit: false,
            held: None,
            dragging: None,
            added: None,
        }
    }
}

impl Graph {
    /// Looks at the start again, full size.
    pub fn show_start(&mut self) {
        self.of.clear();
    }

    /// Zooms to `zoom`, what's at `about` in the view staying there.
    fn zoom_to(&mut self, zoom: f32, about: Vec2) {
        let zoom = ZOOM.clamp(zoom);
        self.pan += about / zoom - about / self.zoom;
        self.zoom = zoom;
    }

    /// The buttons that zoom it, and the size it's at, which goes back to full size.
    pub fn zoom_buttons(&mut self, ui: &mut egui::Ui) {
        let middle = self.view / 2.0;
        let out = ui.add_enabled(self.zoom > ZOOM.min, egui::Button::new("−"));
        if out
            .on_hover_text("Zoom out, as Ctrl and scrolling does")
            .clicked()
        {
            self.zoom_to(self.zoom / 1.25, middle);
        }
        let size = ui.button(format!("{:.0}%", self.zoom * 100.0));
        if size.on_hover_text("Back to full size").clicked() {
            self.zoom_to(1.0, middle);
        }
        let closer = ui.add_enabled(self.zoom < ZOOM.max, egui::Button::new("+"));
        if closer
            .on_hover_text("Zoom in, as Ctrl and scrolling does")
            .clicked()
        {
            self.zoom_to(self.zoom * 1.25, middle);
        }
        self.fit |= ui.button("Show all").clicked();
    }
}

impl RecordsScreen {
    /// Dialogue `id`, `d`, as a graph over the rest of `ui`. Gives what's changed in it, in order.
    pub(super) fn dialogue_graph(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        d: &Map<String, Value>,
        quests: &Quests,
        add: bool,
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        let none = Map::new();
        let lines = d.get("lines").and_then(Value::as_object).unwrap_or(&none);
        let start = d.get("start").and_then(Value::as_str).unwrap_or_default();
        let view = ui.available_rect_before_wrap();
        let behind = ui.allocate_rect(view, Sense::click_and_drag());
        let graph = &mut self.dialogues.graph;
        if graph.of != id {
            *graph = Graph {
                of: id.to_string(),
                pan: START - lines.get(start).and_then(placed).unwrap_or_default(),
                added: graph.added.take(),
                ..Graph::default()
            };
        }
        graph.view = view.size();
        // The graph's on a layer of its own, which is zoomed about the view's corner.
        let layer = LayerId::new(ui.layer_id().order, ui.scope_id().with("dialogue graph"));
        ui.ctx().set_sublayer(ui.layer_id(), layer);
        // From where it was pressed, so a press that comes with a jump doesn't count the jump.
        if let Some(by) = behind.total_drag_delta() {
            graph.pan = *graph.held.get_or_insert(graph.pan) + by / graph.zoom;
        } else {
            graph.held = None;
        }
        let over_it = ui.input(|i| i.pointer.hover_pos()).filter(|at| {
            let on = ui.ctx().layer_id_at(*at);
            view.contains(*at) && on.is_none_or(|on| on == ui.layer_id() || on == layer)
        });
        if let (None, Some(at)) = (graph.held, over_it) {
            let (by, scrolled) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
            if by != 1.0 {
                graph.zoom_to(graph.zoom * by, at - view.min);
            }
            graph.pan += scrolled / graph.zoom;
        }
        let corner = view.min.to_vec2();
        let drawn_as = TSTransform::new(corner * (1.0 - graph.zoom), graph.zoom);
        ui.ctx().set_transform_layer(layer, drawn_as);
        // What's in view of the graph, as its cards are laid out.
        let seen = drawn_as.inverse() * view;
        let origin = view.min + graph.pan;

        let mut over = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(seen).id_salt("graph"));
        over.set_clip_rect(drawn_as.inverse() * view.intersect(ui.clip_rect()));
        // The arrows go under the cards, whose places are known once they're drawn.
        let under = over.painter().add(Shape::Noop);
        let mut cards: BTreeMap<&str, Rect> = BTreeMap::new();
        let mut arrows: Vec<Link> = Vec::new();
        // Lines with no place of their own stand in a column to the right of the rest.
        let right = lines.values().filter_map(placed).map(|at| at.x + CARD.x + GAP);
        let mut loose = vec2(right.fold(0.0, f32::max), 0.0);
        let lost = unreachable(d);
        for (key, line) in lines {
            let own = placed(line);
            let mut at = own.unwrap_or(loose);
            if let Some((dragged, by)) = &self.dialogues.graph.dragging
                && dragged == key
            {
                at += *by;
            }
            let room = Rect::from_min_size(origin + at, vec2(CARD.x, f32::INFINITY));
            let mut card = over.new_child(UiBuilder::new().max_rect(room).id_salt(key));
            let drawn = egui::Frame::window(card.style()).show(&mut card, |ui| {
                ui.set_width(ui.available_width());
                let of = Card {
                    id,
                    key,
                    d,
                    lost: lost.contains(key),
                    quests,
                };
                self.dialogue_card(ui, &of, at, &mut arrows, &mut changes);
            });
            let rect = drawn.response.rect;
            if own.is_none() {
                loose.y += rect.height() + GAP;
            }
            cards.insert(key, rect);
        }
        let joined = arrows.iter().filter_map(|link| {
            let from = egui::pos2(cards.get(link.from.as_str())?.right(), link.y);
            Some(arrow(from, *cards.get(link.to.as_str())?))
        });
        over.painter().set(under, Shape::Vec(joined.collect()));

        let graph = &mut self.dialogues.graph;
        if let Some(rect) = graph.added.as_ref().and_then(|key| cards.get(key.as_str())) {
            let room = seen.shrink(GAP.min(seen.width() / 4.0));
            // Its top left shows, whatever of the rest doesn't fit.
            let into = |from: f32, to: f32, least: f32, most: f32| {
                let by = (most - to).min(0.0);
                by.max(least - from)
            };
            graph.pan.x += into(rect.left(), rect.right(), room.left(), room.right());
            graph.pan.y += into(rect.top(), rect.bottom(), room.top(), room.bottom());
            let typing = field_id(id, graph.added.as_deref().unwrap_or_default(), "text");
            ui.memory_mut(|m| m.request_focus(typing));
            graph.added = None;
            ui.ctx().request_repaint();
        }
        if std::mem::take(&mut graph.fit) && !cards.is_empty() {
            let all = cards.values().fold(Rect::NOTHING, |all, card| all.union(*card));
            let least = (view.size() / all.expand(GAP).size()).min_elem();
            graph.zoom = ZOOM.clamp(least.min(1.0));
            graph.pan += view.min + view.size() / (2.0 * graph.zoom) - all.center();
            ui.ctx().request_repaint();
        }
        let spot = match behind.interact_pointer_pos() {
            Some(at) if behind.double_clicked() => Some(drawn_as.inverse() * at),
            _ if add => Some(free_spot(seen, &cards)),
            _ => None,
        };
        if let Some(at) = spot {
            let at = at - origin;
            changes.push(Change::AddLine([at.x as f64, at.y as f64]));
        }
        changes
    }

    /// A line's card, at `at` in the graph: its name to drag it by, how the talk gets to it, what
    /// it says and its choices. Adds each choice that goes to a line to `arrows`.
    fn dialogue_card(
        &mut self,
        ui: &mut egui::Ui,
        of: &Card<'_>,
        at: Vec2,
        arrows: &mut Vec<Link>,
        changes: &mut Vec<Change>,
    ) {
        let (key, line) = (of.key, &of.d["lines"][of.key]);
        let is_start = of.d.get("start").and_then(Value::as_str) == Some(key);
        let (top, grip) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::drag());
        let grip = grip.on_hover_cursor(egui::CursorIcon::Grab);
        let mut head = ui.new_child(
            UiBuilder::new()
                .max_rect(top)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        head.add(egui::Label::new(egui::RichText::new(key).strong()).selectable(false));
        let openings = of.d.get("openings").and_then(Value::as_array);
        if is_start {
            let words = match openings {
                Some(all) if !all.is_empty() => "starts here otherwise",
                _ => "starts here",
            };
            head.add(egui::Label::new(theme::muted(words)).selectable(false));
        } else {
            if head.small_button(format!("Start at {key}")).clicked() {
                changes.push(Change::Start(key.into()));
            }
            if head.small_button(format!("Remove {key}")).clicked() {
                changes.push(Change::RemoveLine(key.into()));
            }
        }
        if let Some(by) = grip.total_drag_delta().filter(|_| grip.dragged()) {
            self.dialogues.graph.dragging = Some((key.into(), by));
        }
        if grip.drag_stopped() && self.dialogues.graph.dragging.take().is_some() {
            changes.push(Change::Place(key.into(), [at.x as f64, at.y as f64]));
        }
        if of.lost {
            ui.label(red("nothing leads here"));
        }

        let opening = openings.and_then(|all| all.iter().position(|o| text(o, "line") == key));
        if let (Some(n), Some(all)) = (opening, openings) {
            ui.horizontal(|ui| {
                ui.label("Opens the talk when");
                if n > 0 {
                    let earlier = ui.small_button(format!("Check {key} earlier"));
                    if earlier
                        .on_hover_text(format!(
                            "{n} checked before it. The first that holds opens the talk"
                        ))
                        .clicked()
                    {
                        changes.push(Change::OpenEarlier(key.into()));
                    }
                }
            });
            let salt = field_id(of.id, key, "opens");
            if let Some(when) = ui
                .indent("opens", |ui| when_editor(ui, salt, &all[n]["when"], of.quests))
                .inner
            {
                changes.push(Change::Opening(key.into(), when));
            }
        } else if !is_start && let Some(when) = new_when(ui, &format!("Open at {key} when…"), of.quests) {
            changes.push(Change::Opening(key.into(), when));
        }

        let says = format!("{key} says");
        let wide = ui.available_width();
        let typing = field_id(of.id, key, "text");
        if let Some(t) = self.sized_field(ui, typing, &says, text(line, "text"), "What they say", (wide, 3)) {
            changes.push(Change::Text(key.into(), t));
        }
        let choices = line.get("choices").and_then(Value::as_array);
        for (n, choice) in choices.into_iter().flatten().enumerate() {
            ui.separator();
            ui.push_id(n, |ui| {
                let y = ui.cursor().top() + 10.0;
                if let Some(next) = choice.get("next").and_then(Value::as_str) {
                    arrows.push(Link {
                        from: key.into(),
                        y,
                        to: next.into(),
                    });
                }
                self.dialogue_choice(ui, of, n, choice, at, changes);
            });
        }
        ui.separator();
        if ui.small_button(format!("Add choice to {key}")).clicked() {
            changes.push(Change::AddChoice(key.into()));
        }
    }

    /// Choice `n` of a card: what you say, where it goes, and when it's offered.
    fn dialogue_choice(
        &mut self,
        ui: &mut egui::Ui,
        of: &Card<'_>,
        n: usize,
        choice: &Value,
        at: Vec2,
        changes: &mut Vec<Change>,
    ) {
        let key = of.key;
        let name = format!("{key} choice {}", n + 1);
        let mut change = |c: ChoiceChange| changes.push(Change::Choice(key.into(), n, c));
        let typing = field_id(of.id, key, &format!("{n}/text"));
        let wide = ui.available_width();
        if let Some(t) = self.sized_field(ui, typing, &name, text(choice, "text"), "What you say", (wide, 1))
        {
            change(ChoiceChange {
                text: Some(t),
                ..ChoiceChange::default()
            });
        }
        let aim = aim_of(choice);
        let mut picked = Some(aim.clone());
        ui.horizontal(|ui| {
            let label = ui.label("goes");
            egui::ComboBox::from_id_salt("aim")
                .height(360.0)
                .selected_text(aim_words(&aim))
                .show_ui(ui, |ui| {
                    for what in DOES {
                        ui.selectable_value(&mut picked, Some(Aim::Do(what.into())), does(what));
                    }
                    for k in of.d["lines"].as_object().into_iter().flat_map(Map::keys) {
                        let to = Aim::Line(k.clone());
                        let words = aim_words(&to);
                        ui.selectable_value(&mut picked, Some(to), words);
                    }
                    ui.selectable_value(&mut picked, None, "to a new line");
                })
                .response
                .labelled_by(label.id);
        });
        ui.horizontal(|ui| {
            let mut restore = choice["restore"].as_bool().unwrap_or(false);
            let check = ui.checkbox(&mut restore, "restores you");
            if check
                .on_hover_text("They fully restore your health and mana first")
                .changed()
            {
                change(ChoiceChange {
                    restore: Some(restore),
                    ..ChoiceChange::default()
                });
            }
            if choice.get("when").is_none()
                && let Some(when) = new_when(ui, "Only when…", of.quests)
            {
                change(ChoiceChange {
                    when: Some(when),
                    ..ChoiceChange::default()
                });
            }
        });
        if let Some(when) = choice.get("when") {
            ui.label("Offered only when");
            let salt = field_id(of.id, key, &format!("{n}/when"));
            let when = ui.indent("when", |ui| when_editor(ui, salt, when, of.quests));
            if let Some(when) = when.inner {
                change(ChoiceChange {
                    when: Some(when),
                    ..ChoiceChange::default()
                });
            }
        }
        match picked {
            None => {
                let beside = at + vec2(CARD.x + 3.0 * GAP, n as f32 * 80.0);
                changes.push(Change::NewLine(key.into(), n, [beside.x as f64, beside.y as f64]));
            }
            Some(picked) if picked != aim => change(ChoiceChange {
                aim: Some(picked),
                ..ChoiceChange::default()
            }),
            Some(_) => {}
        }
        ui.horizontal(|ui| {
            if n > 0 && ui.small_button("↑").on_hover_text("Offer it earlier").clicked() {
                changes.push(Change::MoveChoice(key.into(), n, Some(n - 1)));
            }
            if ui.small_button(format!("Take away {name}")).clicked() {
                changes.push(Change::MoveChoice(key.into(), n, None));
            }
        });
    }
}

/// A choice that goes to a line, and how far down the view it shows.
struct Link {
    from: String,
    y: f32,
    to: String,
}

/// A line's card, and what it's drawn from.
struct Card<'a> {
    id: &'a str,
    key: &'a str,
    d: &'a Map<String, Value>,
    /// Nothing leads to it.
    lost: bool,
    quests: &'a Quests,
}

/// A field's id, for part `part` of line `key` of dialogue `id`.
fn field_id(id: &str, key: &str, part: &str) -> egui::Id {
    egui::Id::unique(("dialogue", id.to_string(), key.to_string(), part.to_string()))
}

/// Somewhere in `view` a new card covers none of `cards`, or its middle when there's nowhere.
fn free_spot(view: Rect, cards: &BTreeMap<&str, Rect>) -> Pos2 {
    let across = (0..).map(|i| view.left() + GAP + i as f32 * GAP);
    let across = across.take_while(|x| x + CARD.x <= view.right());
    for x in across {
        let down = (0..).map(|i| view.top() + GAP + i as f32 * GAP);
        for y in down.take_while(|y| y + CARD.y <= view.bottom()) {
            let spot = Rect::from_min_size(egui::pos2(x, y), CARD).expand(GAP / 2.0);
            if !cards.values().any(|card| card.intersects(spot)) {
                return egui::pos2(x, y);
            }
        }
    }
    view.center() - CARD / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_card_goes_where_none_is_or_in_the_middle() {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let card = |x, y| Rect::from_min_size(egui::pos2(x, y), CARD);
        assert_eq!(free_spot(view, &BTreeMap::new()), egui::pos2(GAP, GAP));
        let one = BTreeMap::from([("a", card(30.0, 30.0))]);
        let at = free_spot(view, &one);
        assert!(!one["a"].intersects(Rect::from_min_size(at, CARD)));
        let full = BTreeMap::from([("a", view)]);
        assert_eq!(free_spot(view, &full), view.center() - CARD / 2.0);
    }
}
