//! The Linkstones tool: the stones on the Land or in the dungeon that's open, each drawn in its holder
//! with its light as it is in play. A click adds one, a click on one picks it, dragging moves it and
//! its handle turns it, and the one picked is named, given its look and connected to others here.

use crate::editor::placing::facing_shown;
use wanderdelve_edit::linkstones::{Linkstone, LinkstoneChange, PackageStone};
use wanderdelve_render::camera::Camera;
use wanderdelve_render::shapes::Shape;
use wanderdelve_source::Placement;
use wanderdelve_world::dungeons::Pattern;
use wanderdelve_world::linkstones::{Flow, Holder, MIDDLE_FT};

use super::overlay::{PICKED, RED, take_away};
use super::portals::words_of;
use super::tool_panel::next_row;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::markers::{Act, Marker, Markers};
use crate::editor::view::View as _;

#[derive(Default)]
pub(super) struct Linking {
    pub markers: Markers,
    /// The name being typed for the one picked.
    naming: Option<String>,
    /// The title being typed for it.
    titling: Option<String>,
    /// A field's being dragged, so what it changes is one change to undo once it's let go.
    changing: bool,
}

/// What a stone's connected to, in a few words.
fn connected(stone: &PackageStone) -> String {
    let name = &stone.stone.name;
    match stone.connected.len() + elsewhere(stone).count() {
        0 => format!("{name} · connected to nothing"),
        1 => format!("{name} · 1 connection"),
        n => format!("{name} · {n} connections"),
    }
}

/// The stones of other packages it's connected to.
fn elsewhere(stone: &PackageStone) -> impl Iterator<Item = &String> {
    stone.stone.links.iter().filter(|l| l.contains(':'))
}

/// What's done to the picked one's connections.
enum Link {
    Connect(String),
    Disconnect(String),
}

/// A menu of `all` by name, showing `now`; the name of one newly chosen.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    all: &[(T, &'static str)],
    now: T,
) -> Option<String> {
    let name = all.iter().find(|(t, _)| *t == now).map_or("", |(_, n)| n);
    let mut chosen = None;
    egui::ComboBox::from_label(label)
        .selected_text(words_of(name))
        .show_ui(ui, |ui| {
            for (t, name) in all {
                if ui.selectable_label(*t == now, words_of(name)).clicked() && *t != now {
                    chosen = Some(name.to_string());
                }
            }
        });
    chosen
}

impl EditScreen {
    /// The stones here, with what each is connected to.
    fn stones_here(&self) -> Vec<PackageStone> {
        let Some(editing) = &self.editing else {
            return Vec::new();
        };
        if editing.linkstones().is_empty() {
            return Vec::new();
        }
        let mut all = editing.package_linkstones();
        all.retain(|s| editing.linkstone_here(s));
        all
    }

    fn linkstone_markers_of(stones: &[PackageStone]) -> Vec<Marker> {
        let marker = |s: &PackageStone| Marker {
            name: connected(s),
            at: [s.stone.at[0], s.stone.at[2]],
            y: Some(s.stone.at[1]),
            yaw: Some(s.stone.yaw),
            id: s.stone.id.clone(),
        };
        stones.iter().map(marker).collect()
    }

    pub(super) fn linkstone_markers(&self) -> Vec<Marker> {
        Self::linkstone_markers_of(&self.stones_here())
    }

    /// The tool's settings: every stone, and those of the one picked.
    pub(super) fn linkstone_tools(&mut self, ui: &mut egui::Ui) {
        let stones = self.stones_here();
        let id = self.linking.markers.picked.clone();
        let picked = stones.iter().find(|s| Some(&s.stone.id) == id.as_ref());
        ui.label(match stones.len() {
            0 => "No Linkstones yet".to_string(),
            1 => "1 Linkstone".to_string(),
            n => format!("{n} Linkstones"),
        });
        egui::ComboBox::from_label("Picked")
            .selected_text(picked.map_or("none", |s| &s.stone.name))
            .show_ui(ui, |ui| {
                for s in &stones {
                    let picked = &mut self.linking.markers.picked;
                    ui.selectable_value(picked, Some(s.stone.id.clone()), connected(s));
                }
            });
        if let Some(stone) = picked {
            self.linkstone_settings(ui, &stone.stone);
            self.linkstone_links(ui, stone);
            next_row(ui);
            if ui.button("Remove").clicked() {
                self.take_linkstone(&stone.stone.id);
            }
        }
        if self.linking.changing && !ui.input(|i| i.pointer.any_down()) {
            self.linking.changing = false;
            if let Some(editing) = &mut self.editing {
                editing.end_stroke();
            }
        }
    }

    /// The settings of `s`, the one picked, but for its connections.
    fn linkstone_settings(&mut self, ui: &mut egui::Ui, s: &Linkstone) {
        let (holder, pattern, color, flow) = s.look();
        let mut change = LinkstoneChange::default();
        next_row(ui);
        let label = ui
            .label("Name")
            .on_hover_text("What other Linkstones connect to it by; no two in a package share one");
        let mut name = self.linking.naming.take().unwrap_or_else(|| s.name.clone());
        let field = ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(140.0))
            .labelled_by(label.id);
        if field.lost_focus() && name != s.name {
            change.name = Some(name);
        } else if field.has_focus() {
            self.linking.naming = Some(name);
        }
        next_row(ui);
        let label = ui
            .label("Title")
            .on_hover_text("What players choosing where to go see it called");
        let own = s.title.clone().unwrap_or_default();
        let mut title = self.linking.titling.take().unwrap_or_else(|| own.clone());
        let field = egui::TextEdit::singleline(&mut title)
            .desired_width(180.0)
            .hint_text("its place's name");
        let field = ui.add(field).labelled_by(label.id);
        if field.lost_focus() && title != own {
            change.title = Some(title);
        } else if field.has_focus() {
            self.linking.titling = Some(title);
        }
        next_row(ui);
        change.holder = choice(ui, "Holder", &Holder::ALL, holder);
        next_row(ui);
        let label = ui.label("Foot's height");
        let mut y = s.at[1];
        let drag = egui::DragValue::new(&mut y).speed(0.1).suffix(" ft");
        if ui.add(drag).labelled_by(label.id).changed() {
            change.y = Some(y);
        }
        let label = ui
            .label("Faces")
            .on_hover_text("Clockwise from above; 0 is south");
        let mut deg = facing_shown(s.yaw);
        let drag = egui::DragValue::new(&mut deg).max_decimals(0).suffix("°");
        if ui.add(drag).labelled_by(label.id).changed() {
            change.yaw = Some(-deg.to_radians());
        }
        next_row(ui);
        let mut turns = s.arrive.is_some();
        let check = ui.checkbox(&mut turns, "Turns those who arrive");
        let check = check.on_hover_text("Otherwise they face the way they did before");
        if check.changed() {
            change.arrive = Some(turns.then_some(s.yaw));
        }
        if let Some(arrive) = s.arrive {
            let label = ui
                .label("to face")
                .on_hover_text("Clockwise from above; 0 is south");
            let mut deg = facing_shown(arrive);
            let drag = egui::DragValue::new(&mut deg).max_decimals(0).suffix("°");
            if ui.add(drag).labelled_by(label.id).changed() {
                change.arrive = Some(Some(-deg.to_radians()));
            }
        }
        next_row(ui);
        change.pattern = choice(ui, "Pattern", &Pattern::ALL, pattern);
        next_row(ui);
        change.flow = choice(ui, "Fog runs", &Flow::ALL, flow);
        let label = ui.label("Color");
        let mut rgb = color.0;
        if ui
            .color_edit_button_srgb(&mut rgb)
            .labelled_by(label.id)
            .changed()
        {
            let [r, g, b] = rgb;
            change.color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
        }
        if change != LinkstoneChange::default() {
            let done = self.editing.as_mut().map(|e| e.change_linkstone(&s.id, &change));
            self.problem = done.and_then(Result::err);
            self.linking.changing = true;
        }
    }

    /// What `stone`, the one picked, is connected to, each with a button to take it away, and the
    /// package's others to connect it to.
    fn linkstone_links(&mut self, ui: &mut egui::Ui, stone: &PackageStone) {
        let all = self.editing.as_ref().map(|e| e.package_linkstones());
        let all = all.unwrap_or_default();
        let mut link = None;
        next_row(ui);
        let mut row = |ui: &mut egui::Ui, name: &str, words: String, color: Option<egui::Color32>| {
            match color {
                Some(color) => ui.colored_label(color, words),
                None => ui.label(words),
            };
            let button = ui.button("Disconnect").on_hover_text(format!("From {name}"));
            if button.clicked() {
                link = Some(Link::Disconnect(name.to_string()));
            }
            next_row(ui);
        };
        for name in &stone.connected {
            let place = all
                .iter()
                .find(|s| s.stone.name == *name)
                .map_or("", |s| s.place());
            row(ui, name, format!("Connected to {name} in {place}"), None);
        }
        for name in elsewhere(stone) {
            row(ui, name, format!("Connected to {name}"), None);
        }
        for name in &stone.missing {
            row(ui, name, format!("There's no Linkstone named {name}"), Some(RED));
        }
        if stone.stone.links.is_empty() && stone.connected.is_empty() {
            ui.colored_label(RED, "Connected to nothing");
            next_row(ui);
        }
        let free =
            |s: &&PackageStone| s.stone.name != stone.stone.name && !stone.connected.contains(&s.stone.name);
        let others: Vec<&PackageStone> = all.iter().filter(free).collect();
        if !others.is_empty() {
            egui::ComboBox::from_label("Connect to")
                .selected_text("choose a Linkstone")
                .show_ui(ui, |ui| {
                    for o in &others {
                        let words = format!("{} in {}", o.stone.name, o.place());
                        if ui.selectable_label(false, words).clicked() {
                            link = Some(Link::Connect(o.stone.name.clone()));
                        }
                    }
                });
        }
        let (Some(link), Some(editing)) = (link, &mut self.editing) else {
            return;
        };
        let id = &stone.stone.id;
        let done = match link {
            Link::Connect(to) => editing.connect_linkstone(id, &to),
            Link::Disconnect(from) => editing.disconnect_linkstone(id, &from),
        };
        self.keep(done.map(drop));
    }

    /// Takes stone `id` away, as one change to undo.
    fn take_linkstone(&mut self, id: &str) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let done = editing.remove_linkstone(id);
        if done.is_ok() {
            self.linking.markers.picked = None;
        }
        self.keep(done);
    }

    /// The tool's keys: Delete, Backspace or X takes away the one picked.
    pub(super) fn linkstone_keys(&mut self, ui: &egui::Ui) {
        let gone = ui.input_mut(take_away);
        if let (true, Some(id)) = (gone, self.linking.markers.picked.clone()) {
            self.take_linkstone(&id);
        }
    }

    /// A name no Linkstone in the package has.
    fn new_linkstone_name(&self) -> String {
        let all = self.editing.as_ref().map(|e| e.package_linkstones());
        let all = all.unwrap_or_default();
        let free = |name: &String| !all.iter().any(|s| &s.stone.name == name);
        let mut names = (1..).map(|n| format!("linkstone-{n}"));
        names.find(free).expect("there's always another")
    }

    /// The tool's presses and drags over the view.
    pub(super) fn linkstone_input(
        &mut self,
        camera: &Camera,
        rect: egui::Rect,
        pointer: &super::pick::Pointer,
    ) {
        if self.brush.tool != Tool::Linkstone || self.busy() {
            return;
        }
        let Some(editing) = self.editing.as_ref() else {
            return;
        };
        let markers = self.linkstone_markers();
        let view = Seen::of(camera, rect, editing);
        let Some(act) = pointer.mark(&mut self.linking.markers, &markers, &view) else {
            return;
        };
        let (floor, name) = (self.floor_under(), self.new_linkstone_name());
        let editing = self.editing.as_mut().expect("open");
        let done = match act {
            Act::Add(at) => {
                // It faces you as you place it, to the degree.
                let way = camera.forward();
                let facing = f64::from((-way.x).atan2(-way.z)).to_degrees().round();
                let set = LinkstoneChange {
                    y: floor,
                    yaw: Some(facing.to_radians()),
                    ..Default::default()
                };
                editing.add_linkstone(&name, at, &set).map(|s| {
                    self.linking.markers.picked = Some(s.id);
                    editing.end_stroke();
                })
            }
            Act::Move(id, to) => {
                let change = LinkstoneChange {
                    at: Some(to),
                    y: floor,
                    ..Default::default()
                };
                editing.change_linkstone(&id, &change).map(drop)
            }
            Act::Face(id, yaw) => {
                let change = LinkstoneChange {
                    yaw: Some(yaw),
                    ..Default::default()
                };
                editing.change_linkstone(&id, &change).map(drop)
            }
            Act::Done => {
                editing.end_stroke();
                Ok(())
            }
        };
        self.problem = done.err();
    }

    /// The holders of the stones here, to show whichever tool's chosen: they aren't objects, so the
    /// Land's own don't have them.
    pub(super) fn linkstone_holders(&self) -> Vec<Placement> {
        let stones = self.editing.as_ref().map(|e| e.linkstones()).unwrap_or_default();
        let holder = |s: Linkstone| {
            let [x, y, z] = s.at;
            let mut p = Placement::new(s.look().0.kind(), x, z);
            p.at = vec![x, y, z];
            p.turn = s.yaw.to_degrees();
            p
        };
        stones.into_iter().map(holder).collect()
    }

    /// The light in each stone, as it moves in play, whichever tool's chosen.
    pub(super) fn linkstone_shapes(&self, ctx: &egui::Context) -> Vec<Shape> {
        let stones = self.editing.as_ref().map(|e| e.linkstones()).unwrap_or_default();
        if !stones.is_empty() {
            ctx.request_repaint();
        }
        let clock = ctx.input(|i| i.time);
        let light = |s: Linkstone| {
            let (_, pattern, color, flow) = s.look();
            let middle = [s.at[0], s.at[1] + MIDDLE_FT, s.at[2]];
            crate::linkstones::light(middle, (pattern, color), flow == Flow::Down, clock)
        };
        stones.into_iter().map(light).collect()
    }

    /// The stones over the view while the tool's chosen: each a ring with its name and how many it's
    /// connected to, the one picked lit, red where it's connected to nothing or to one that isn't
    /// there, and a handle the way it faces.
    pub(super) fn draw_linkstones(&self, painter: &egui::Painter, camera: &Camera, rect: egui::Rect) {
        let (Tool::Linkstone, Some(editing)) = (self.brush.tool, &self.editing) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let stones = self.stones_here();
        for (m, s) in Self::linkstone_markers_of(&stones).into_iter().zip(&stones) {
            let y = m.height(&view);
            let Some(at) = view.screen(m.at, y).map(egui::Pos2::from) else {
                continue;
            };
            let alone = s.connected.is_empty() && elsewhere(s).next().is_none();
            let picked = self.linking.markers.picked.as_ref() == Some(&m.id);
            let color = match (picked, alone || !s.missing.is_empty()) {
                (true, _) => PICKED,
                (false, true) => RED,
                (false, false) => egui::Color32::from_rgb(220, 220, 255),
            };
            super::portals::draw_mark(painter, &view, &m, at, color);
        }
    }
}
