//! The cave tools on the screen: Caves picks entrances, Cave entrance places them, and a panel names,
//! dresses and moves the cave you're in, or were last in.

use egui::{Color32, Key, Modifiers, Slider, Stroke};
use serde_json::{Value, json};
use std::sync::Arc;
use wanderdelve_edit::cave_near::cave_slug;
use wanderdelve_edit::drawn_caves::DrawnCave;
use wanderdelve_render::camera::Camera;
use wanderdelve_render::ground::caves::CavesAs;
use wanderdelve_render::shapes::Shape;

use super::looks::pick_look;
use super::overlay::{details, turn_keys};
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::cave_tool::{Details, LENGTHS, Place, dot_at, entrance_dots, entrance_lines};
use crate::editor::view::View;
use crate::screens::widgets;
use crate::theme;

pub(super) const OPENING: Color32 = Color32::from_rgb(115, 255, 230);
pub(super) const PICKED: Color32 = Color32::from_rgb(255, 224, 77);
const LOCKED: Color32 = Color32::from_rgb(130, 140, 160);
pub(super) const REFUSED: Color32 = Color32::from_rgb(255, 80, 64);
/// How far C and V turn an entrance, degrees.
const TURN_DEG: f64 = 15.0;
/// How far outside a mouth, and over its floor, Go outside stands you, feet.
const OUTSIDE_FT: f64 = 40.0;
const OVER_FT: f64 = 12.0;

impl EditScreen {
    pub(super) fn drawn_caves(&self) -> Arc<Vec<Arc<DrawnCave>>> {
        self.editing
            .as_ref()
            .map(|e| e.terrain().caves())
            .unwrap_or_default()
    }

    /// The cave being worked on, while there is one.
    pub(super) fn current_cave(&self) -> Option<Arc<DrawnCave>> {
        let name = self.caves.current.as_ref()?;
        self.drawn_caves().iter().find(|c| c.slug == *name).cloned()
    }

    /// Does cave operation `op` as one change to undo, saying why where it's refused.
    pub(super) fn do_cave(&mut self, op: &Value) -> Option<Value> {
        let editing = self.editing.as_mut()?;
        let done = editing.cave_op(op);
        editing.end_stroke();
        match done {
            Ok(done) => {
                self.caves.say("");
                Some(done)
            }
            Err(why) => {
                self.caves.refuse(why);
                None
            }
        }
    }

    /// The entrance picked's details, or the next one's with Cave entrance.
    fn entrance_details(&mut self, ui: &mut egui::Ui) {
        let caves = self.drawn_caves();
        let picked = self.caves.picked.as_ref().and_then(|id| {
            let find = |c: &Arc<DrawnCave>| Some((c.clone(), c.laid.iter().find(|l| l.id == *id)?.clone()));
            caves.iter().find_map(find)
        });
        if picked.is_none() && self.brush.tool == Tool::Caves {
            return;
        }
        let was = picked
            .as_ref()
            .map_or_else(|| self.caves.details.clone(), |(_, l)| Details::from(&l.entrance));
        let locked = picked.as_ref().is_some_and(|(_, l)| l.locked);
        let mut now = was.clone();
        ui.strong(match &picked {
            Some((cave, l)) => format!("Entrance {} into {}", l.id, cave.slug),
            None => "The next entrance".to_string(),
        });
        ui.add_enabled_ui(!locked, |ui| {
            ui.horizontal(|ui| {
                for (style, name) in [("natural", "Natural"), ("mine", "Mine")] {
                    ui.selectable_value(&mut now.style, style.into(), name);
                }
            });
            ui.horizontal(|ui| {
                for (slope, name) in [("level", "Level"), ("down", "Sloping down")] {
                    ui.selectable_value(&mut now.slope, slope.into(), name);
                }
            });
            egui::ComboBox::from_label("Length")
                .selected_text(format!("{} ft", now.length))
                .show_ui(ui, |ui| {
                    for length in LENGTHS {
                        ui.selectable_value(&mut now.length, length, format!("{length} ft"));
                    }
                });
        });
        // Carved as a slider's let go, not all along the way.
        let held = egui::Id::unique("entrance width");
        let mut width = ui.data(|d| d.get_temp(held)).unwrap_or(was.width);
        let slider = Slider::new(&mut width, 16.0..=24.0)
            .step_by(1.0)
            .text("Width (ft)");
        let slider = ui.add_enabled(!locked, slider);
        if slider.dragged() {
            ui.data_mut(|d| d.insert_temp(held, width));
        } else {
            ui.data_mut(|d| d.remove::<f64>(held));
            now.width = width;
        }
        match picked {
            Some((cave, l)) => {
                if now != was {
                    let fields = json!({"style": now.style, "width": now.width, "length": now.length, "slope": now.slope});
                    self.do_cave(&json!({"op": "caveSet", "id": l.id, "fields": fields}));
                }
                self.picked_entrance(ui, &cave, &l.id, l.locked);
            }
            None => {
                self.caves.details = now;
                self.joining(ui);
            }
        }
    }

    /// Which cave the next entrance joins: one near where it'd go, or a new one.
    fn joining(&mut self, ui: &mut egui::Ui) {
        let at = match (&self.caves.hover, self.here()) {
            (Some((e, _)), _) => [e.mouth[0], e.mouth[2]],
            (None, Some([x, _, z])) => [x, z],
            _ => return,
        };
        let near = self
            .editing
            .as_ref()
            .map(|e| e.caves_near(at))
            .unwrap_or_default();
        let joining = &mut self.caves.joining;
        let shown = joining.clone().filter(|j| near.contains(j));
        egui::ComboBox::from_label("Into")
            .selected_text(shown.as_deref().unwrap_or("a new cave"))
            .show_ui(ui, |ui| {
                ui.selectable_value(joining, None, "a new cave");
                for net in near {
                    ui.selectable_value(joining, Some(net.clone()), net);
                }
            });
    }

    /// What's done to the entrance picked: its mouth locked and dressed, and it deleted.
    fn picked_entrance(&mut self, ui: &mut egui::Ui, cave: &DrawnCave, id: &str, locked: bool) {
        let opens = cave.mouths.iter().any(|m| m.entrance == id);
        let mut lock = locked;
        ui.add_enabled(opens, egui::Checkbox::new(&mut lock, "Lock its mouth"))
            .on_hover_text("Keeps the ground round it as it is under every tool")
            .on_disabled_hover_text("Its mouth doesn't open through the ground");
        if lock != locked {
            self.do_cave(&json!({"op": "caveLock", "id": id, "locked": lock}));
        }
        if ui
            .add_enabled(opens, egui::Button::new("Dress its mouth"))
            .on_hover_text("Stands the stones or timbers round it that suit its style and slope")
            .clicked()
            && let Some(done) = self.do_cave(&json!({"op": "caveDress", "id": id}))
        {
            let named = done["template"].as_str().unwrap_or_default();
            self.caves
                .say(format!("Dressed with {named}: {} objects.", done["objects"]));
        }
        ui.add_enabled_ui(opens, |ui| {
            ui.menu_button("Dress it with…", |ui| {
                let editing = self.editing.as_ref().expect("open");
                let templates = editing.mouth_templates().unwrap_or_default();
                if templates.is_empty() {
                    ui.label("There are no templates tagged mouth.");
                }
                for t in templates {
                    if ui.button(&t.id).clicked() {
                        self.do_cave(&json!({"op": "caveDress", "id": id, "template": t.id}));
                        ui.close();
                    }
                }
            });
        });
        if ui.button("Delete entrance").clicked() {
            self.delete_entrance(id);
        }
    }

    fn delete_entrance(&mut self, id: &str) {
        if let Some(done) = self.do_cave(&json!({"op": "caveRemove", "id": id})) {
            self.caves.picked = None;
            self.caves.say(match done["tubeRetained"] == true {
                true => "Its tube stays, as the cave was roughed out through it. Fill it by hand.",
                false => "It's filled in. Whatever it led to is still there.",
            });
        }
    }

    /// The cave you're in or last picked: its name, look and music, its entrances, and the ways in
    /// and out of it.
    pub(super) fn cave_window(&mut self, ctx: &egui::Context) {
        let Some(view) = self.view_rect.filter(|_| self.brush.tool.caves()) else {
            return;
        };
        details(ctx, "Cave", view, |ui| self.cave_panel(ui));
    }

    fn cave_panel(&mut self, ui: &mut egui::Ui) {
        let caves = self.drawn_caves();
        ui.set_max_width(280.0);
        match self.brush.tool {
            tool if tool.drafts_caves() => self.draft_panel(ui),
            tool if tool.works_rock() => self.hands_panel(ui),
            Tool::Entrance => self.entrance_details(ui),
            Tool::Join => self.join_details(ui),
            _ => self.caves_panel(ui, &caves),
        }
        self.floors_box(ui);
        if !self.caves.says.is_empty() {
            let said = egui::RichText::new(&self.caves.says);
            ui.separator();
            ui.label(if self.caves.refused {
                said.color(REFUSED)
            } else {
                said
            });
        }
    }

    /// How the caves are drawn while a cave tool's chosen: as played, or only their floors.
    pub(super) fn caves_shown(&self) -> CavesAs {
        match self.brush.tool.caves() {
            true => self.caves.floors.shown,
            false => CavesAs::Played,
        }
    }

    /// Whether the caves are shown as only their floors, and coloured by who walks there.
    fn floors_box(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let floors = &mut self.caves.floors;
        let mut only = floors.floors();
        ui.checkbox(&mut only, "Show only the floors").on_hover_text(
            "The floors you stand on, with the ground left out, so the caves read as a plan from over them",
        );
        if !only {
            floors.shown = CavesAs::Played;
            return;
        }
        let mut walkable = floors.shown == CavesAs::Walkable;
        ui.checkbox(&mut walkable, "Colour them by who walks there").on_hover_text(
            "Green where a character walks, amber where only a mob climbs, and red along each lip a character drops off and can't walk back up",
        );
        floors.shown = if walkable {
            CavesAs::Walkable
        } else {
            CavesAs::Floors
        };
        if walkable && floors.finding() {
            ui.label(crate::theme::muted("Finding the lips..."));
        } else if let Some(why) = floors.failed.as_ref().filter(|_| walkable) {
            ui.label(crate::theme::muted(format!("The lips can't be found: {why}.")));
        }
    }

    /// The lips over the caves' floors, while they're coloured by who walks there.
    pub(super) fn lip_shapes(&mut self, ctx: &egui::Context) -> Vec<Shape> {
        let Some(editing) = self.editing.as_ref().filter(|_| self.brush.tool.caves()) else {
            return Vec::new();
        };
        let version = editing.terrain().caves_version();
        let shapes = self.caves.floors.lips(version, || match editing.cave_ground() {
            Ok(ground) => Box::new(move || {
                let lips = wanderdelve_edit::cave_lips::cave_lips(&ground).map_err(|e| e.to_string())?;
                Ok(wanderdelve_edit::cave_lips::lip_shapes(&lips))
            }),
            Err(why) => Box::new(move || Err(why)),
        });
        if self.caves.floors.finding() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        shapes
    }

    /// The cave picked, its details and those of the entrance picked.
    fn caves_panel(&mut self, ui: &mut egui::Ui, caves: &[Arc<DrawnCave>]) {
        if caves.is_empty() {
            ui.label("No caves yet. Start one with the Cave entrance tool.");
        } else {
            let current = &mut self.caves.current;
            egui::ComboBox::from_label("Cave")
                .selected_text(current.as_deref().unwrap_or("none"))
                .show_ui(ui, |ui| {
                    for c in caves.iter() {
                        ui.selectable_value(current, Some(c.slug.clone()), &c.slug);
                    }
                });
        }
        if let Some(cave) = self.current_cave() {
            self.ways_in(ui, &cave);
            if self.caves.picked.is_some() {
                ui.separator();
                self.entrance_details(ui);
                ui.separator();
            }
            self.cave_details(ui, &cave);
        }
    }

    /// How many entrances `cave` has, and the buttons that take you in and out of it.
    fn ways_in(&mut self, ui: &mut egui::Ui, cave: &DrawnCave) {
        let count = cave.laid.len();
        let joins = self
            .editing
            .as_ref()
            .map(|e| e.terrain().cave_joins())
            .unwrap_or_default();
        let joined = joins
            .iter()
            .filter(|j| j.piece.join.nets().any(|n| n == cave.slug))
            .count();
        ui.label(format!(
            "{}, {}",
            widgets::count(count, "entrance"),
            widgets::count(joined, "join")
        ));
        ui.horizontal(|ui| {
            if ui.button("Go inside").clicked()
                && let (Some((at, heading)), Some(fly)) = (cave.spot(), &mut self.fly)
            {
                (fly.at, fly.heading, fly.tilt) = (at.map(|v| v as f32).into(), heading as f32, 0.0);
            }
            let way_out = cave.laid.first().map(|l| &l.entrance);
            if ui
                .add_enabled(way_out.is_some(), egui::Button::new("Go outside"))
                .clicked()
                && let (Some(e), Some(fly), Some(editing)) = (way_out, &mut self.fly, &self.editing)
            {
                let [x, y, z] = e.along(-OUTSIDE_FT);
                let ground = editing.terrain().height_at(x, z).unwrap_or(y);
                let y = y.max(ground) + OVER_FT;
                (fly.at, fly.heading, fly.tilt) = ([x, y, z].map(|v| v as f32).into(), e.yaw as f32, -8.0);
            }
        });
    }

    /// Filling the cave with what its theme scatters, from a seed, which can be rolled again.
    fn scatter_row(&mut self, ui: &mut egui::Ui, net: &str, themed: bool) {
        ui.horizontal(|ui| {
            let fill = ui
                .add_enabled(themed, egui::Button::new("Scatter its theme's things"))
                .on_hover_text(
                    "Places what its theme scatters over its floors, ledges, walls and ceilings, \
                     in place of what was scattered before. What you placed yourself stays",
                )
                .on_disabled_hover_text("It needs a theme to scatter");
            let seed = ui.label("Seed");
            ui.add(egui::DragValue::new(&mut self.caves.scatter_seed))
                .labelled_by(seed.id);
            let again = ui
                .add_enabled(themed, egui::Button::new("Another"))
                .on_hover_text("Scatters again from the next seed");
            if again.clicked() {
                self.caves.scatter_seed = self.caves.scatter_seed.wrapping_add(1);
            }
            if fill.clicked() || again.clicked() {
                let op = json!({"op": "caveScatter", "net": net, "seed": self.caves.scatter_seed});
                if let Some(done) = self.do_cave(&op) {
                    self.caves.say(format!(
                        "Scattered {}: {} on floors, {} on ledges, {} on walls and {} on ceilings, and laid {} decals.",
                        done["placed"],
                        done["floors"],
                        done["ledges"],
                        done["walls"],
                        done["ceilings"],
                        done["decals"]
                    ));
                }
            }
        });
    }

    /// Its water and lava: a pool put in where the camera is, and each pool's liquid, level and
    /// flow, and taking it away.
    fn pools_box(&mut self, ui: &mut egui::Ui, cave: &DrawnCave) {
        let net = cave.slug.as_str();
        ui.horizontal(|ui| {
            ui.label("Water");
            let flood = ui.button("Flood from here").on_hover_text(
                "Puts a pool in where you are in the cave, 3 ft deep. Raise its level to fill more",
            );
            if !flood.clicked() {
                return;
            }
            let floor = self.caves.eye.and_then(|[x, y, z]| {
                let spans = cave.air.spans_at(x, z);
                let under = spans.iter().filter(|s| s.floor as f64 <= y + 1.0 && !s.open);
                under
                    .map(|s| (s.floor as f64, [x, z]))
                    .max_by(|a, b| a.0.total_cmp(&b.0))
            });
            let Some((floor, [x, z])) = floor else {
                return self.caves.say("Fly into the cave's air to flood it from there.");
            };
            let op = json!({"op": "cavePool", "net": net, "at": [x, floor + 1.0, z], "level": floor + 3.0});
            if let Some(done) = self.do_cave(&op) {
                self.caves.say(format!(
                    "Pool {} floods {} sq ft.",
                    done["id"].as_str().unwrap_or(""),
                    done["floodsFt2"]
                ));
            }
        });
        for (id, r) in cave.pool_records() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Pool {id}"));
                let lava = r.get("liquid").and_then(Value::as_str) == Some("lava");
                let mut liquid = if lava { "lava" } else { "water" };
                egui::ComboBox::new(("pool liquid", id), "Holds")
                    .selected_text(liquid)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut liquid, "water", "water");
                        ui.selectable_value(&mut liquid, "lava", "lava");
                    });
                if (liquid == "lava") != lava {
                    self.do_cave(&json!({"op": "cavePool", "id": id, "liquid": liquid}));
                }
                let mut level = r.get("level").and_then(Value::as_f64).unwrap_or(0.0);
                let named = ui.label("Level");
                let changed = ui
                    .add(egui::DragValue::new(&mut level).speed(0.5).suffix(" ft"))
                    .labelled_by(named.id)
                    .on_hover_text("The height it floods to: over a passage's ceiling, it fills it")
                    .changed();
                if changed {
                    self.do_cave(&json!({"op": "cavePool", "id": id, "level": level}));
                }
                let flow = r.get("flow");
                let mut flows = flow.is_some();
                if ui
                    .checkbox(&mut flows, "Moving")
                    .on_hover_text("Drawn moving, the way and speed you set")
                    .changed()
                {
                    let to = if flows {
                        json!({"way": 0, "speed": 3})
                    } else {
                        Value::Null
                    };
                    self.do_cave(&json!({"op": "cavePool", "id": id, "flow": to}));
                }
                if let Some(f) = flow {
                    let mut way = f["way"].as_f64().unwrap_or(0.0);
                    let mut speed = f["speed"].as_f64().unwrap_or(3.0);
                    let named = ui.label("Way");
                    let a = ui
                        .add(egui::DragValue::new(&mut way).range(0.0..=359.0).suffix("°"))
                        .labelled_by(named.id)
                        .changed();
                    let named = ui.label("Speed");
                    let b = ui
                        .add(
                            egui::DragValue::new(&mut speed)
                                .range(0.5..=30.0)
                                .speed(0.25)
                                .suffix(" ft/s"),
                        )
                        .labelled_by(named.id)
                        .changed();
                    if a || b {
                        let flow = json!({"way": way, "speed": speed});
                        self.do_cave(&json!({"op": "cavePool", "id": id, "flow": flow}));
                    }
                }
                if lava {
                    self.pool_light(ui, id, r.get("light"));
                }
                if ui.button("Drain").on_hover_text("Takes the pool away").clicked() {
                    self.do_cave(&json!({"op": "cavePool", "id": id, "remove": true}));
                }
            });
        }
    }

    /// Whether lava pool `id` lights the cave round it, and whether it rolls or holds steady.
    fn pool_light(&mut self, ui: &mut egui::Ui, id: &str, light: Option<&Value>) {
        let mut light = light.cloned().unwrap_or_else(|| json!({}));
        let flag = |l: &Value, key: &str, or: bool| l.get(key).and_then(Value::as_bool).unwrap_or(or);
        let (mut on, mut steady) = (flag(&light, "on", true), flag(&light, "steady", false));
        let lit = ui
            .checkbox(&mut on, "Lights the cave")
            .on_hover_text("It lights the rock and what's round it, as far as its size reaches")
            .changed();
        let held = ui
            .add_enabled(on, egui::Checkbox::new(&mut steady, "Steady"))
            .on_hover_text(
                "Holds its light steady, rather than rolling brighter and dimmer patches over the rock",
            )
            .changed();
        if lit || held {
            light["on"] = json!(on);
            light["steady"] = json!(steady);
            self.do_cave(&json!({"op": "cavePool", "id": id, "light": light}));
        }
    }

    fn cave_details(&mut self, ui: &mut egui::Ui, cave: &DrawnCave) {
        let net = cave.slug.as_str();
        let typed = ui
            .horizontal(|ui| self.zone_field(ui, egui::Id::unique(("cave", net)), "Cave name", net, ""))
            .inner;
        if let Some(to) = typed.map(|t| cave_slug(&t)).filter(|t| t != net)
            && self
                .do_cave(&json!({"op": "caveRename", "net": net, "to": to}))
                .is_some()
        {
            self.caves.current = Some(to);
            return;
        }
        let mut hewn = cave.record.get("hewn") == Some(&Value::Bool(true));
        if ui
            .checkbox(&mut hewn, "Hewn")
            .on_hover_text("Its rock looks cut by hand, where it has no theme")
            .changed()
        {
            self.do_cave(&json!({"op": "caveHewn", "net": net, "hewn": hewn}));
        }
        let [themes, scores] = self.looks();
        let named = |key: &str| cave.record.get(key).and_then(Value::as_str);
        if let Some(to) = pick_look(ui, "Theme", &themes, named("theme"), "none", false) {
            self.do_cave(&json!({"op": "caveTheme", "net": net, "theme": to}));
        }
        self.scatter_row(ui, net, named("theme").is_some());
        self.regions_box(ui, cave);
        self.pools_box(ui, cave);
        let unset = "from the place above";
        if let Some(to) = pick_look(ui, "Music", &scores, named("score"), unset, true) {
            self.do_cave(&json!({"op": "caveScore", "net": net, "score": to}));
        }
        self.cave_atmosphere_box(ui, net, cave.record.get("atmosphere"));
        ui.horizontal_wrapped(|ui| {
            ui.label("Move");
            let ways = [
                ("West", [-8, 0, 0]),
                ("East", [8, 0, 0]),
                ("North", [0, 0, -8]),
                ("South", [0, 0, 8]),
                ("Up", [0, 4, 0]),
                ("Down", [0, -4, 0]),
            ];
            for (name, by) in ways {
                if ui
                    .button(name)
                    .on_hover_text("Moves the whole cave, and the ground at its mouths with it")
                    .clicked()
                    && let Some(done) = self.do_cave(&json!({"op": "caveMove", "net": net, "by": by}))
                {
                    let mut says = said(&done["warnings"]);
                    for j in done["unjoined"].as_array().into_iter().flatten() {
                        let (id, why) = (
                            j["id"].as_str().unwrap_or_default(),
                            j["why"].as_str().unwrap_or_default(),
                        );
                        says.push_str(&format!(" Join {id} is gone, as {why}."));
                    }
                    self.caves.say(says.trim());
                }
            }
        });
        if ui
            .button("Delete cave")
            .on_hover_text("Takes away the whole cave and what's placed in it")
            .clicked()
        {
            self.do_cave(&json!({"op": "caveRemove", "net": net}));
            self.caves.current = None;
        }
    }

    /// C and V turn the next entrance; Delete takes away the one picked.
    pub(super) fn cave_keys(&mut self, ui: &egui::Ui) {
        if self.brush.tool.works_rock() {
            return self.hands_keys(ui);
        }
        let (way, delete) = ui.input_mut(|i| {
            (
                turn_keys(i),
                i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace),
            )
        });
        let by = TURN_DEG * way;
        match self.brush.tool {
            Tool::Cavern => self.turn_cavern(by),
            _ => self.caves.turn += by,
        }
        if delete
            && self.brush.tool == Tool::Join
            && let Some(id) = self.caves.join.clone()
        {
            return self.delete_join(&id);
        }
        if delete
            && let Some(id) = self.caves.picked.clone()
            && !self.delete_drafted(&id)
        {
            self.delete_entrance(&id);
        }
    }

    /// Escape lets go of what's picked. False when nothing was.
    pub(super) fn cave_escape(&mut self) -> bool {
        self.hands_escape()
            || self.caves.join.take().is_some()
            || self.caves.draft.linking.take().is_some()
            || self.caves.picked.take().is_some()
    }

    /// The tool's presses over the view: one on a dot picks it, and with Cave entrance one on the
    /// ground places one.
    pub(super) fn cave_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        self.caves.hover = None;
        self.caves.aimed = None;
        let tool = self.brush.tool;
        if tool != Tool::Join {
            self.caves.join_hover = None;
        }
        if let Some(tiles) = &self.tiles {
            tiles.show_blocks(tool.works_rock() && self.caves.hands.as_blocks);
            tiles.show_floors(self.caves_shown());
        }
        self.drop_hands();
        let Some(editing) = self.editing.as_ref().filter(|_| tool.caves()) else {
            return;
        };
        let terrain = editing.terrain();
        let caves = terrain.caves();
        self.caves.eye = Some(camera.at.to_array().map(f64::from));
        if let Some(inside) = terrain.cave_at(camera.at.to_array().map(f64::from)) {
            self.caves.current = Some(inside);
        }
        let current = self.caves.current.as_ref();
        if current.is_some_and(|name| caves.iter().all(|c| c.slug != *name)) {
            self.caves.current = None;
        }
        if tool.works_rock() {
            return self.hands_input(camera, rect, pointer);
        }
        if tool.drafts_caves() {
            return self.draft_input(camera, rect, pointer);
        }
        if tool == Tool::Join {
            return self.join_input(camera, rect, pointer);
        }
        let Some(at) = pointer.at.filter(|_| pointer.hovered) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        let dot = dot_at(&view, &entrance_dots(&caves), [at.x, at.y]);
        if tool == Tool::Entrance && dot.is_none() {
            self.caves.hover = pointer.ground.map(|g| {
                let heading = f64::from(camera.heading);
                let e = self.caves.entrance(g.to_array().map(f64::from), heading);
                let problem = e.problem(&terrain.heights());
                (e, problem)
            });
        }
        if !pointer.pressed {
            return;
        }
        if dot.is_some() || tool == Tool::Caves {
            let holds = |c: &&Arc<DrawnCave>| c.laid.iter().any(|l| Some(&l.id) == dot.as_ref());
            if let Some(cave) = caves.iter().find(holds) {
                self.caves.current = Some(cave.slug.clone());
            }
            self.caves.picked = dot;
            return;
        }
        let Some((e, problem)) = self.caves.hover.clone() else {
            return;
        };
        if let Some(why) = problem {
            return self.caves.refuse(why);
        }
        let place = [e.mouth[0], e.mouth[2]];
        let near = editing.caves_near(place);
        let joined = self.caves.joining.clone().filter(|j| near.contains(j));
        let net = joined.unwrap_or_else(|| editing.new_cave_name(place));
        let op = json!({"op": "caveEntrance", "net": net, "mouth": e.mouth, "yaw": e.yaw, "width": e.width,
            "length": e.length, "style": e.style, "slope": e.slope});
        if let Some(done) = self.do_cave(&op) {
            self.caves.picked = done["added"].as_str().map(String::from);
            self.caves.current = Some(net);
        }
    }

    /// Draws the entrances over the view, each a dot at its mouth and a line along its tube, with
    /// the one picked or under the pointer's ring and tube, their mouths' edges, and the entrance
    /// the pointer would place, red where it can't go.
    pub(super) fn draw_caves(
        &self,
        painter: &egui::Painter,
        camera: &Camera,
        rect: egui::Rect,
        pointer: Option<egui::Pos2>,
    ) {
        let Some(editing) = self.editing.as_ref().filter(|_| self.brush.tool.caves()) else {
            return;
        };
        let view = Seen::of(camera, rect, editing);
        if self.brush.tool.works_rock() {
            return self.draw_hands(painter, &view);
        }
        let caves = editing.terrain().caves();
        let over = pointer.and_then(|p| dot_at(&view, &entrance_dots(&caves), [p.x, p.y]));
        for cave in caves.iter() {
            for m in &cave.mouths {
                let heights = m.heights.iter().copied();
                let points = m.points.iter().zip(heights);
                let mut edge: Vec<Place> = points
                    .map(|(&[i, j], h)| [i as f64 * 4.0, h + 0.2, j as f64 * 4.0])
                    .collect();
                edge.extend(edge.first().copied());
                let colour = match m.locked {
                    _ if self.caves.picked.as_ref() == Some(&m.entrance) => PICKED,
                    true => LOCKED,
                    false => OPENING,
                };
                path(painter, &view, &edge, Stroke::new(2.0, colour));
            }
            for l in &cave.laid {
                let (e, picked) = (&l.entrance, self.caves.picked.as_ref() == Some(&l.id));
                let colour = if picked { PICKED } else { OPENING };
                let faint = Stroke::new(1.5, colour.gamma_multiply(0.5));
                path(painter, &view, &[e.mouth, e.end()], faint);
                if picked || over.as_ref() == Some(&l.id) {
                    for line in entrance_lines(e) {
                        path(painter, &view, &line, faint);
                    }
                }
                dot(painter, &view, e.mouth, colour);
            }
        }
        self.draw_joins(painter, &view, pointer);
        // The draft shows with every cave tool, so it isn't lost sight of.
        self.draw_draft(painter, &view, pointer);
        if let Some((e, problem)) = &self.caves.hover {
            let colour = if problem.is_some() { REFUSED } else { OPENING };
            for line in entrance_lines(e) {
                path(painter, &view, &line, Stroke::new(2.0, colour));
            }
        }
    }
}

/// A list of things said, as one line.
pub(super) fn said(list: &Value) -> String {
    let each = list.as_array().into_iter().flatten().filter_map(Value::as_str);
    each.collect::<Vec<_>>().join(". ")
}

/// A line through `points`, where it's in sight.
pub(super) fn path(painter: &egui::Painter, view: &Seen, points: &[Place], stroke: Stroke) {
    let seen = |p: &Place| view.screen([p[0], p[2]], p[1]).map(|s| egui::pos2(s[0], s[1]));
    let spots: Vec<_> = points.iter().map(seen).collect();
    for pair in spots.windows(2) {
        if let [Some(a), Some(b)] = pair {
            painter.line_segment([*a, *b], stroke);
        }
    }
}

/// A dot to pick something by.
pub(super) fn dot(painter: &egui::Painter, view: &Seen, at: Place, colour: Color32) {
    if let Some([x, y]) = view.screen([at[0], at[2]], at[1]) {
        let dark = Stroke::new(1.5, theme::PANEL);
        painter.circle(egui::pos2(x, y), 6.0, colour, dark);
    }
}

#[cfg(test)]
pub(super) mod tests;
