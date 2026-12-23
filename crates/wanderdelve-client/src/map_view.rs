//! The map (M) and the minimap, as the old client's `map.js` and `minimap.js` draw them: the
//! continent's picture (map.rs) under an arrow for you and a dot for each party member near you.
//! The map opens fitted to the zone you're in, drags to pan and zooms with the wheel, with buttons
//! to fit it to your zone or the whole continent. The minimap stays in the top right corner round
//! you, with your zone's name over it, and marks the gathering nodes near you of the professions
//! you track. A phone has no minimap but a quick map: the land round you over the whole screen at
//! half the minimap's scale, which any touch shuts. Both mark the nodes a status reveals to you. The pictures are made on a thread of their own as you arrive on a continent and as
//! you discover places, so play never waits on them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use egui::{Color32, ColorImage, Pos2, Rect, Shape, Stroke, TextureHandle, vec2};
use wanderdelve_ground::Ground;
use wanderdelve_protocol::messages::{GatherNode, ServerMessage, ShownProfession};
use wanderdelve_world::zones::Zone;

use crate::map::{self, FOG_FT, PLATTER_FT, Road, View};

/// The minimap's side, in points, and how near it looks, in pixels a foot.
pub const MINIMAP_PX: f32 = 180.0;
pub const MINIMAP_SCALE: f32 = 0.25;
/// The quick map's scale, half the minimap's, and how far in from the screen's edges it keeps.
pub const QUICK_SCALE: f32 = MINIMAP_SCALE / 2.0;
const QUICK_IN: f32 = 6.0;
/// How much a wheel's notch zooms the map.
const WHEEL_ZOOM: f32 = 1.0015;

const WATER: Color32 = Color32::from_rgb(0x8c, 0xb2, 0xce);
const SHORE: Color32 = Color32::from_rgb(0x6f, 0x93, 0xae);
const LAND: Color32 = Color32::from_rgb(0xe9, 0xe2, 0xce);
const SOLID: Color32 = Color32::from_rgb(0xa8, 0x99, 0x8a);
const YOU: Color32 = Color32::from_rgb(0xff, 0xd3, 0x4d);
const PARTY: Color32 = Color32::from_rgb(0x50, 0xb0, 0xff);
const PIN: Color32 = Color32::from_rgb(0xb8, 0x32, 0x2a);
pub(crate) const ROAD: Color32 = Color32::from_rgb(0x9a, 0x6a, 0x3a);

/// What a thread made of a continent: its zones and pictures.
struct Made {
    zones: Vec<Zone>,
    roads: Vec<Road>,
    spawns: Vec<[f64; 2]>,
    shapes: crate::map_shapes::Shapes,
    bounds: Option<([f64; 2], [f64; 2])>,
    pictures: Vec<((i64, i64), ColorImage)>,
}

/// The map and minimap's state between frames.
#[derive(Default)]
pub struct Maps {
    /// The map's open, and where it looks.
    pub open: bool,
    /// The quick map's showing.
    pub quick: bool,
    view: Option<View>,
    /// How near the minimap looks.
    minimap_scale: Option<f32>,
    /// The locations you've discovered, and the zone you're in, as the server says them.
    pub found: BTreeSet<String>,
    pub zone: String,
    pub zone_name: String,
    /// The location you're in, inside its outline, or empty.
    pub location: String,
    /// The professions whose nodes the minimap doesn't mark, by id.
    pub untracked: BTreeSet<String>,
    /// What the pictures were made for, the continent's zones, and the pictures.
    made_for: Option<(String, BTreeSet<String>)>,
    zones: Vec<Zone>,
    /// The continent's footpaths, trails and roads.
    pub roads: Vec<Road>,
    /// Where new characters start on the continent, and your home, by continent, as the server
    /// says it.
    pub spawns: Vec<[f64; 2]>,
    pub home: Option<(String, [f64; 2])>,
    /// The ground's shapes, and the feet the continent's platters cover.
    shapes: crate::map_shapes::Shapes,
    bounds: Option<([f64; 2], [f64; 2])>,
    pictures: Vec<((i64, i64), TextureHandle)>,
    making: Option<Receiver<Made>>,
    /// The zone name shown large as you come into it, and since when.
    banner: Option<(String, std::time::Instant)>,
}

/// How long a zone's name stays up as you come into it, and how long it fades in and out over,
/// in seconds.
pub const BANNER_S: f32 = 3.5;
const BANNER_IN_S: f32 = 0.3;
const BANNER_OUT_S: f32 = 1.2;

/// The zone banner's opacity `age` seconds after it went up: fading in, whole, then fading away.
pub fn banner_opacity(age: f32) -> f32 {
    (age / BANNER_IN_S)
        .min((BANNER_S + BANNER_OUT_S - age) / BANNER_OUT_S)
        .clamp(0.0, 1.0)
}

impl Maps {
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Discovered(m) => {
                if m.name.is_empty() {
                    self.found = m.locations.iter().cloned().collect();
                } else {
                    self.found.extend(m.locations.iter().cloned());
                }
            }
            ServerMessage::Zone(m) => {
                // A zone come to while another's name is up takes its place at once.
                if m.zone != self.zone && !m.name.is_empty() {
                    self.banner = Some((m.name.clone(), std::time::Instant::now()));
                }
                self.zone = m.zone.clone();
                self.zone_name = m.name.clone();
                self.location = m.location.clone();
            }
            ServerMessage::Home(m) => {
                self.home = (!m.home.is_empty()).then(|| (m.continent.clone(), [m.at[0], m.at[2]]));
            }
            _ => {}
        }
    }

    /// The pins the map shows on the continent it's made for: where new characters start, your
    /// home, and `more`.
    pub(crate) fn pins(&self, more: &[(String, [f64; 2])]) -> Vec<(String, [f64; 2])> {
        let continent = self.made_for.as_ref().map(|(c, _)| c.as_str());
        let spawns = self.spawns.iter().map(|at| ("Spawn".to_string(), *at));
        let home = self
            .home
            .iter()
            .filter(|(c, _)| Some(c.as_str()) == continent)
            .map(|(_, at)| ("Home".to_string(), *at));
        spawns.chain(home).chain(more.iter().cloned()).collect()
    }

    /// Keeps the pictures in step with `continent` and what you've found: starts making them
    /// again when either changes, and takes them in once made.
    pub fn keep(&mut self, ctx: &egui::Context, continent: &str, ground: &Arc<Ground>, at: [f64; 2]) {
        if let Some(made) = self.making.as_ref().and_then(|r| r.try_recv().ok()) {
            self.making = None;
            self.zones = made.zones;
            self.roads = made.roads;
            self.spawns = made.spawns;
            self.shapes = made.shapes;
            self.bounds = made.bounds;
            self.cover(ctx, made.pictures);
        }
        let want = (continent.to_string(), self.found.clone());
        if self.making.is_some() || self.made_for.as_ref() == Some(&want) {
            return;
        }
        self.made_for = Some(want);
        let (send, receive) = channel();
        self.making = Some(receive);
        let (continent, found, ground, ctx) = (
            continent.to_string(),
            self.found.clone(),
            ground.clone(),
            ctx.clone(),
        );
        let home = self.home.clone();
        std::thread::spawn(move || {
            let source = ground.source();
            let (zones, locations) = wanderdelve_world::World::zones_in(source, &continent);
            let roads = map::roads_of(source, &continent);
            let spawns = map::spawns_of(source, &continent);
            let platters = ground.platters().unwrap_or_else(|e| {
                tracing::warn!("map: the continent's platters don't read: {e}");
                Vec::new()
            });
            let fog = map::fog(&zones, &locations, &found, FOG_FT);
            let pictures = fog.as_ref().map_or_else(Vec::new, map::fog_pictures);
            // The ground's reached from where you are, where characters start and your home.
            let mut seeds = vec![at];
            seeds.extend(&spawns);
            seeds.extend(home.iter().filter(|(c, _)| *c == continent).map(|(_, at)| *at));
            let borrowed: Vec<((i64, i64), &wanderdelve_ground::platter::Platter)> =
                platters.iter().map(|(at, p)| (*at, p.as_ref())).collect();
            let shapes = crate::map_shapes::shapes(&borrowed, &seeds);
            let corners: Vec<[f64; 2]> = platters
                .iter()
                .flat_map(|((px, pz), _)| {
                    let (x, z) = (*px as f64 * PLATTER_FT, *pz as f64 * PLATTER_FT);
                    [[x, z], [x + PLATTER_FT, z + PLATTER_FT]]
                })
                .collect();
            let _ = send.send(Made {
                zones,
                roads,
                spawns,
                shapes,
                bounds: map::bounds(&corners),
                pictures,
            });
            ctx.request_repaint();
        });
    }

    /// Takes in the fog's pictures, by platter.
    pub(crate) fn cover(&mut self, ctx: &egui::Context, pictures: Vec<((i64, i64), ColorImage)>) {
        self.pictures = pictures
            .into_iter()
            .map(|(at, image)| {
                let name = format!("map {} {}", at.0, at.1);
                (at, ctx.load_texture(name, image, egui::TextureOptions::LINEAR))
            })
            .collect();
    }

    /// Draws the zone's name large across the upper middle of `screen` as you come into it, or
    /// smaller on a phone, next down its `column` of alerts.
    pub fn banner(&mut self, ctx: &egui::Context, screen: Rect, column: Option<&mut f32>) {
        let Some((name, from)) = &self.banner else {
            return;
        };
        let age = from.elapsed().as_secs_f32();
        if age > BANNER_S + BANNER_OUT_S {
            self.banner = None;
            return;
        }
        let alpha = banner_opacity(age);
        let size = if column.is_some() { 26.0 } else { 40.0 };
        let area = egui::Area::new(egui::Id::unique("zone banner"))
            .interactable(false)
            .order(egui::Order::Background);
        let shown = crate::phone_hud::placed(area, screen, column.as_deref(), |a| {
            a.anchor(egui::Align2::CENTER_TOP, [0.0, screen.height() * 0.16])
        })
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(name)
                    .size(size)
                    .color(crate::theme::ACCENT.gamma_multiply(alpha)),
            );
        });
        crate::phone_hud::took(column, shown.response.rect);
        ctx.request_repaint();
    }

    /// How many platters' fog pictures it has, and whether it's drawn the ground's shapes.
    pub fn pictured(&self) -> usize {
        self.pictures.len()
    }

    pub fn shaped(&self) -> bool {
        self.bounds.is_some()
    }

    /// The zone you're in, of the continent's; None till they're read.
    pub fn your_zone(&self) -> Option<&Zone> {
        self.zones.iter().find(|z| z.id == self.zone)
    }

    /// The feet the continent's pictures cover, [lo, hi].
    fn continent_bounds(&self) -> Option<([f64; 2], [f64; 2])> {
        self.bounds
    }

    /// Draws the pictures, you and your party in `rect`, seen through `view`.
    fn paint(&self, painter: &egui::Painter, rect: Rect, view: &View, you: &Marks) {
        painter.rect_filled(rect, 0.0, WATER);
        let s = &self.shapes;
        painter.add(fill_shape(&s.land, LAND, rect, view));
        for shore in &s.shore {
            let points = shore.iter().map(|p| view.to_screen(rect, p[0], p[1])).collect();
            painter.add(Shape::closed_line(points, Stroke::new(1.0, SHORE)));
        }
        painter.add(fill_shape(&s.solid, SOLID, rect, view));
        painter.add(fill_shape(&s.thin, SOLID, rect, view));
        // Roads draw as wide as they are, but never thinner than a line; footpaths dashed.
        for road in &self.roads {
            let least = if road.kind == "road" { 2.5 } else { 1.5 };
            let width = (road.points[0][2] as f32 * view.scale).max(least);
            let points: Vec<Pos2> = road
                .points
                .iter()
                .map(|p| view.to_screen(rect, p[0], p[1]))
                .collect();
            let stroke = Stroke::new(width, ROAD);
            if road.kind == "footpath" {
                painter.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
            } else {
                painter.add(Shape::line(points, stroke));
            }
        }
        // The fog hides the roads with the ground, till you've found the place.
        for ((px, pz), texture) in &self.pictures {
            let (x, z) = (*px as f64 * PLATTER_FT, *pz as f64 * PLATTER_FT);
            let at = Rect::from_two_pos(
                view.to_screen(rect, x, z),
                view.to_screen(rect, x + PLATTER_FT, z + PLATTER_FT),
            );
            if at.intersects(rect) {
                painter.image(
                    texture.id(),
                    at,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        quest_marks(painter, rect, view, &you.quests);
        for (glyph, color, at) in &you.givers {
            let p = view.to_screen(rect, at[0], at[1]);
            let font = egui::FontId::proportional(15.0);
            for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
                painter.text(
                    p + d,
                    egui::Align2::CENTER_CENTER,
                    *glyph,
                    font.clone(),
                    Color32::BLACK,
                );
            }
            painter.text(p, egui::Align2::CENTER_CENTER, *glyph, font, *color);
        }
        for (label, at) in self.pins(&you.pins) {
            pin(painter, view.to_screen(rect, at[0], at[1]), &label);
        }
        for (_, at) in &you.party {
            painter.circle(
                view.to_screen(rect, at[0], at[1]),
                4.0,
                PARTY,
                Stroke::new(1.0, Color32::BLACK),
            );
        }
        arrow(painter, view.to_screen(rect, you.at[0], you.at[1]), you.yaw, YOU);
    }

    /// Draws the quick map while it shows: the land round you over the whole screen, your zone's
    /// name over it, with those of `nodes` a status reveals to you. Any touch shuts it.
    pub fn show_quick(&mut self, ctx: &egui::Context, you: &Marks, nodes: &[GatherNode]) {
        if !self.quick {
            return;
        }
        let rect = ctx.content_rect().shrink(QUICK_IN);
        egui::Area::new(egui::Id::unique("quick map"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(rect.size(), egui::Sense::click());
                let view = View {
                    center: you.at,
                    scale: QUICK_SCALE,
                };
                let painter = ui.painter_at(rect);
                self.paint(&painter, rect, &view, you);
                let shown: Vec<(&GatherNode, Pos2)> = nodes
                    .iter()
                    .filter(|n| n.revealed)
                    .map(|n| (n, view.to_screen(rect, n.at[0], n.at[1])))
                    .filter(|(_, p)| rect.contains(*p))
                    .collect();
                draw_nodes(&painter, &shown);
                painter.rect_stroke(
                    rect,
                    4.0,
                    Stroke::new(2.0, Color32::from_gray(20)),
                    egui::StrokeKind::Inside,
                );
                if !self.zone_name.is_empty() {
                    let at = rect.center_top() + vec2(0.0, 10.0);
                    let font = egui::FontId::proportional(18.0);
                    for d in [vec2(1.0, 1.0), vec2(-1.0, -1.0)] {
                        painter.text(
                            at + d,
                            egui::Align2::CENTER_TOP,
                            &self.zone_name,
                            font.clone(),
                            Color32::BLACK,
                        );
                    }
                    painter.text(
                        at,
                        egui::Align2::CENTER_TOP,
                        &self.zone_name,
                        font,
                        Color32::WHITE,
                    );
                }
            });
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.quick = false;
        }
    }

    /// Draws the map while it's open, with those of `nodes` a status reveals to you. On a
    /// `phone` it fills the screen, and two fingers pinch it.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        you: &Marks,
        nodes: &[GatherNode],
        professions: &[ShownProfession],
        phone: bool,
    ) {
        if !self.open {
            return;
        }
        let size = ctx.content_rect().size() * vec2(0.8, 0.75);
        let mut open = true;
        let mut window = egui::Window::new("Map").open(&mut open).default_size(size);
        if phone {
            window = window
                .fixed_rect(crate::phone_windows::room(ctx))
                .collapsible(false);
        }
        window.show(ctx, |ui| {
            let mut fit = None;
            ui.horizontal(|ui| {
                if !self.zone_name.is_empty() {
                    ui.strong(&self.zone_name);
                }
                if ui.button("Fit to zone").clicked() {
                    fit = Some(true);
                }
                if ui.button("Whole continent").clicked() {
                    fit = Some(false);
                }
            });
            let (response, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
            let rect = response.rect;
            let zone_fit = || {
                self.your_zone()
                    .and_then(|z| map::bounds(&z.points))
                    .map(|(lo, hi)| View::fit(lo, hi, rect.size()))
            };
            let whole = || {
                self.continent_bounds()
                    .map(|(lo, hi)| View::fit(lo, hi, rect.size()))
            };
            let mut view = match fit {
                Some(true) => zone_fit(),
                Some(false) => whole(),
                None => self.view,
            }
            .or_else(zone_fit)
            .unwrap_or(View {
                center: you.at,
                scale: 0.125,
            });
            if response.dragged() {
                view.pan(response.drag_delta());
            }
            if let Some(p) = response.hover_pos() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    view.zoom_at(rect, p, WHEEL_ZOOM.powf(scroll));
                }
            }
            // Two fingers pinch it, round the point between them.
            if let Some(touch) = ui.input(|i| i.multi_touch())
                && touch.zoom_delta != 1.0
                && rect.contains(touch.center_pos)
            {
                view.zoom_at(rect, touch.center_pos, touch.zoom_delta);
            }
            self.view = Some(view);
            self.paint(&painter, rect, &view, you);
            let shown: Vec<(&GatherNode, Pos2)> = nodes
                .iter()
                .filter(|n| n.revealed)
                .map(|n| (n, view.to_screen(rect, n.at[0], n.at[1])))
                .filter(|(_, p)| rect.contains(*p))
                .collect();
            draw_nodes(&painter, &shown);
            if let Some(words) = node_under(&response, &shown, professions) {
                response.on_hover_text(words);
            } else {
                name_quests(response, rect, &view, &you.quests);
            }
        });
        if !open {
            self.open = false;
            self.view = None;
        }
    }

    /// Draws the minimap in the top right corner of `screen`, round you, with the nodes of the
    /// professions you track and those a status reveals to you. Gives where it is, its buttons too.
    pub fn minimap(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        you: &Marks,
        nodes: &[GatherNode],
        professions: &[ShownProfession],
    ) -> Rect {
        let trackable: Vec<&ShownProfession> = professions
            .iter()
            .filter(|p| p.gathers == "node" || p.gathers == "water")
            .collect();
        egui::Area::new(egui::Id::unique("minimap"))
            .fixed_pos(screen.right_top() + vec2(-MINIMAP_PX - 12.0, 8.0))
            .show(ctx, |ui| {
                ui.set_width(MINIMAP_PX);
                ui.vertical_centered(|ui| {
                    let name = if self.zone_name.is_empty() {
                        " "
                    } else {
                        &self.zone_name
                    };
                    ui.label(egui::RichText::new(name).strong().color(Color32::WHITE));
                });
                let (rect, response) =
                    ui.allocate_exact_size(vec2(MINIMAP_PX, MINIMAP_PX), egui::Sense::click());
                let scale = self.minimap_scale.unwrap_or(MINIMAP_SCALE);
                let view = View {
                    center: you.at,
                    scale,
                };
                let painter = ui.painter_at(rect);
                self.paint(&painter, rect, &view, you);
                if let Some((at, color)) = nearest_offer(rect, &view, you) {
                    pointer_to(&painter, at, color);
                }
                let shown: Vec<(&GatherNode, Pos2)> = nodes
                    .iter()
                    .filter(|n| {
                        n.revealed
                            || trackable.iter().any(|p| p.id == n.profession)
                                && !self.untracked.contains(&n.profession)
                    })
                    .map(|n| (n, view.to_screen(rect, n.at[0], n.at[1])))
                    .filter(|(_, p)| rect.contains(*p))
                    .collect();
                draw_nodes(&painter, &shown);
                painter.rect_stroke(
                    rect,
                    2.0,
                    Stroke::new(2.0, Color32::from_gray(20)),
                    egui::StrokeKind::Inside,
                );
                if let Some(words) = node_under(&response, &shown, professions) {
                    response.on_hover_text(words);
                } else {
                    name_quests(response, rect, &view, &you.quests);
                }
                ui.horizontal(|ui| {
                    if ui
                        .small_button("−")
                        .on_hover_text("Zoom the minimap out")
                        .clicked()
                    {
                        self.minimap_scale = Some((scale / 1.5).max(0.05));
                    }
                    if ui
                        .small_button("+")
                        .on_hover_text("Zoom the minimap in")
                        .clicked()
                    {
                        self.minimap_scale = Some((scale * 1.5).min(2.0));
                    }
                    if !trackable.is_empty() {
                        ui.menu_button("Track", |ui| {
                            for p in &trackable {
                                let mut on = !self.untracked.contains(&p.id);
                                if ui.checkbox(&mut on, &p.name).changed() {
                                    if on {
                                        self.untracked.remove(&p.id);
                                    } else {
                                        self.untracked.insert(p.id.clone());
                                    }
                                }
                            }
                        });
                    }
                });
            })
            .response
            .rect
    }
}

/// What the map marks: you, the way you face, and each member of your party near you.
#[derive(Debug, Clone, Default)]
pub struct Marks {
    pub at: [f64; 2],
    pub yaw: f64,
    pub party: Vec<(String, [f64; 2])>,
    /// Pins of your own, as for your body while you're a ghost.
    pub pins: Vec<(String, [f64; 2])>,
    /// The NPCs near you with a quest to offer or hand in, and those in your zone with one to
    /// offer: their mark, its colour, and where.
    pub givers: Vec<(&'static str, Color32, [f64; 2])>,
    /// The quests the map shows.
    pub quests: Vec<crate::quest_map::Shown>,
}

impl Marks {
    /// The marks for you standing at `at` on `continent`, facing `yaw`: your party near you, the NPCs near you with quests for you and those
    /// in `zone`, the one you're in, with one to offer, and the quests tracked or `picked`.
    pub fn of(
        scene: &crate::scene::Scene,
        continent: &str,
        at: [f64; 2],
        yaw: f64,
        quests: &crate::quests::Quests,
        picked: Option<&str>,
        zone: Option<&Zone>,
    ) -> Marks {
        let party = scene.party.as_ref().map_or_else(Vec::new, |p| {
            p.members
                .iter()
                .filter_map(|m| {
                    scene
                        .near
                        .get(&m.id)
                        .map(|c| (m.name.clone(), [c.at[0], c.at[2]]))
                })
                .collect()
        });
        let near: BTreeMap<i64, _> = scene
            .near
            .values()
            .filter(|c| !c.dead && (c.at[0] - at[0]).hypot(c.at[2] - at[1]) <= GIVERS_FT)
            .filter_map(|c| {
                let (glyph, color) = map_mark(&quests.marks.get(&c.id)?.mark)?;
                Some((c.id, (glyph, color, [c.at[0], c.at[2]])))
            })
            .collect();
        let further = quests
            .marks
            .values()
            .filter(|m| m.continent == continent && !near.contains_key(&m.npc))
            .filter_map(|m| {
                let (glyph, color) = map_mark(&m.mark).filter(|(glyph, _)| *glyph == "!")?;
                zone?.holds(m.at[0], m.at[1]).then_some((glyph, color, m.at))
            });
        let givers = near.values().copied().chain(further).collect();
        // A quest ready to hand in to an NPC in sight is marked where the NPC is, not again where
        // it's handed in.
        let handed_in_near: std::collections::BTreeSet<&str> = near
            .keys()
            .filter_map(|id| quests.marks.get(id))
            .flat_map(|m| &m.quests)
            .filter(|q| q.state == "ready")
            .map(|q| q.id.as_str())
            .collect();
        let mut shown = crate::quest_map::on_map(&quests.log, crate::quest_view::TRACKED, picked, continent);
        for q in &mut shown {
            if handed_in_near.contains(q.id.as_str()) {
                q.spots.clear();
            }
        }
        shown.retain(|q| !q.areas.is_empty() || !q.spots.is_empty());
        Marks {
            at,
            yaw,
            party,
            pins: Vec::new(),
            givers,
            quests: shown,
        }
    }

    /// The same with your `body` marked, or the portal to where it is.
    pub fn with_body(mut self, body: Option<&crate::death::Body>) -> Marks {
        use crate::death::Body;
        let (name, at) = match body {
            Some(Body::Here(at)) => ("Your body".to_string(), at),
            Some(Body::Through { door, name }) => (format!("To your body, in {name}"), door),
            Some(Body::Away) | None => return self,
        };
        self.pins.push((name, [at[0], at[2]]));
        self
    }
}

const AREA_FILL: Color32 = Color32::from_rgba_unmultiplied_const(232, 178, 32, 72);
const AREA_EDGE: Color32 = Color32::from_rgb(0xb0, 0x7d, 0x0c);
const MARK: Color32 = Color32::from_rgb(0xf2, 0xc4, 0x18);
const MARK_EDGE: Color32 = Color32::from_rgb(0x3a, 0x2a, 0x00);
const ACTIVE_MARK: Color32 = Color32::from_rgb(0xa8, 0xa8, 0xa8);
const ACTIVE_EDGE: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);
/// How long an arrow's head is, in points.
const ARROW_PX: f32 = 14.0;

/// Draws quests on the map in `rect`: every quest's areas first, so none hides another's marks,
/// then the marks, then arrows at the edge for what's off it.
fn quest_marks(painter: &egui::Painter, rect: Rect, view: &View, quests: &[crate::quest_map::Shown]) {
    let mut arrows = Vec::new();
    for area in quests.iter().flat_map(|q| &q.areas) {
        let points: Vec<Pos2> = area.iter().map(|p| view.to_screen(rect, p[0], p[1])).collect();
        painter.add(fill(&points, AREA_FILL));
        painter.add(Shape::closed_line(points.clone(), Stroke::new(2.0, AREA_EDGE)));
        let shown = map::bounds(
            &points
                .iter()
                .map(|p| [p.x as f64, p.y as f64])
                .collect::<Vec<_>>(),
        )
        .is_some_and(|(lo, hi)| {
            Rect::from_min_max(
                egui::pos2(lo[0] as f32, lo[1] as f32),
                egui::pos2(hi[0] as f32, hi[1] as f32),
            )
            .intersects(rect)
        });
        if !shown {
            let middle = points.iter().fold(Pos2::ZERO, |a, p| a + p.to_vec2()) / points.len().max(1) as f32;
            arrows.extend(crate::quest_map::edge_arrow(rect, middle).map(|a| (a, None)));
        }
    }
    for (at, ready) in quests.iter().flat_map(|q| &q.spots) {
        let p = view.to_screen(rect, at[0], at[1]);
        match crate::quest_map::edge_arrow(rect, p) {
            Some(arrow) => arrows.push((arrow, Some(*ready))),
            None => hand_in(painter, p, *ready),
        }
    }
    for ((at, angle), kind) in arrows {
        arrow_head(painter, at, angle, MARK);
        let icon = at - vec2(angle.cos(), angle.sin()) * 6.0;
        match kind {
            Some(ready) => hand_in(painter, icon + vec2(0.0, 8.0), ready),
            None => {
                painter.circle(
                    icon,
                    7.0,
                    AREA_FILL.gamma_multiply(2.8),
                    Stroke::new(2.0, AREA_EDGE),
                );
            }
        }
    }
}

/// Where an arrow at the edge of the map in `rect` points to the nearest NPC with a quest for you,
/// and its mark's colour; None while one's in view, or there's none.
pub fn nearest_offer(rect: Rect, view: &View, you: &Marks) -> Option<((Pos2, f32), Color32)> {
    let far = |at: &[f64; 2]| (at[0] - you.at[0]).hypot(at[1] - you.at[1]);
    let (_, color, at) = you
        .givers
        .iter()
        .filter(|(glyph, _, _)| *glyph == "!")
        .min_by(|a, b| far(&a.2).total_cmp(&far(&b.2)))?;
    let arrow = crate::quest_map::edge_arrow(rect, view.to_screen(rect, at[0], at[1]))?;
    Some((arrow, *color))
}

/// Draws the head of an arrow at the map's edge, from `at` the way `angle` points.
fn arrow_head(painter: &egui::Painter, at: Pos2, angle: f32, color: Color32) {
    let (f, s) = (vec2(angle.cos(), angle.sin()), vec2(-angle.sin(), angle.cos()));
    painter.add(Shape::convex_polygon(
        vec![
            at + f * (ARROW_PX + 6.0),
            at + f * 6.0 + s * ARROW_PX * 0.45,
            at + f * 6.0 - s * ARROW_PX * 0.45,
        ],
        color,
        Stroke::new(2.0, MARK_EDGE),
    ));
}

/// Draws an arrow at the map's edge with a `!` behind it, for a quest off the map.
fn pointer_to(painter: &egui::Painter, (at, angle): (Pos2, f32), color: Color32) {
    arrow_head(painter, at, angle, color);
    let (icon, font) = (
        at - vec2(angle.cos(), angle.sin()) * 4.0,
        egui::FontId::proportional(20.0),
    );
    for d in [vec2(-1.5, 0.0), vec2(1.5, 0.0), vec2(0.0, -1.5), vec2(0.0, 1.5)] {
        painter.text(
            icon + d,
            egui::Align2::CENTER_CENTER,
            "!",
            font.clone(),
            MARK_EDGE,
        );
    }
    painter.text(icon, egui::Align2::CENTER_CENTER, "!", font, color);
}

/// A fill of the ground's shapes, in `color`, on the map in `rect` seen through `view`.
fn fill_shape(fill: &crate::map_shapes::Fill, color: Color32, rect: Rect, view: &View) -> Shape {
    let mut mesh = egui::Mesh::default();
    for [x, z] in &fill.corners {
        mesh.colored_vertex(view.to_screen(rect, f64::from(*x), f64::from(*z)), color);
    }
    mesh.indices.clone_from(&fill.triangles);
    Shape::mesh(mesh)
}

/// A closed loop filled, any shape, as triangles.
fn fill(points: &[Pos2], color: Color32) -> Shape {
    let flat: Vec<f64> = points.iter().flat_map(|p| [p.x as f64, p.y as f64]).collect();
    let mut mesh = egui::Mesh::default();
    for p in points {
        mesh.colored_vertex(*p, color);
    }
    mesh.indices = earcutr::earcut(&flat, &[], 2)
        .unwrap_or_default()
        .into_iter()
        .map(|k| k as u32)
        .collect();
    Shape::mesh(mesh)
}

/// A hand-in's ?, standing on `at`: yellow once the quest's ready, grey till then.
fn hand_in(painter: &egui::Painter, at: Pos2, ready: bool) {
    let (ink, edge) = if ready {
        (MARK, MARK_EDGE)
    } else {
        (ACTIVE_MARK, ACTIVE_EDGE)
    };
    let font = egui::FontId::proportional(22.0);
    for d in [vec2(-2.0, 0.0), vec2(2.0, 0.0), vec2(0.0, -2.0), vec2(0.0, 2.0)] {
        painter.text(at + d, egui::Align2::CENTER_BOTTOM, "?", font.clone(), edge);
    }
    painter.text(at, egui::Align2::CENTER_BOTTOM, "?", font, ink);
}

/// Names the quests under the pointer on the map in `rect`, seen through `view`.
fn name_quests(response: egui::Response, rect: Rect, view: &View, quests: &[crate::quest_map::Shown]) {
    let Some(p) = response.hover_pos() else {
        return;
    };
    let names = crate::quest_map::under(quests, p, |at| view.to_screen(rect, at[0], at[1]));
    if !names.is_empty() {
        response.on_hover_text(names.join("\n"));
    }
}

/// How near an NPC with a quest for you has to be for the map to mark it, in feet.
pub const GIVERS_FT: f64 = 300.0;

/// The marks over NPCs' heads the map shows too: those with a quest to offer or hand in.
pub fn map_mark(mark: &str) -> Option<(&'static str, Color32)> {
    match mark {
        "offer" | "ready" | "repeat" | "repeatReady" => crate::quests::mark_of(mark),
        _ => None,
    }
}

/// A pin standing on `at`, with its label over it.
fn pin(painter: &egui::Painter, at: Pos2, label: &str) {
    let head = at - vec2(0.0, 14.0);
    painter.add(Shape::convex_polygon(
        vec![at - vec2(4.0, 10.0), at, at + vec2(4.0, -10.0)],
        PIN,
        Stroke::new(1.0, Color32::WHITE),
    ));
    painter.circle(head, 6.0, PIN, Stroke::new(2.0, Color32::WHITE));
    let font = egui::FontId::proportional(13.0);
    let over = at - vec2(0.0, 24.0);
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
        painter.text(
            over + d,
            egui::Align2::CENTER_BOTTOM,
            label,
            font.clone(),
            Color32::WHITE,
        );
    }
    painter.text(
        over,
        egui::Align2::CENTER_BOTTOM,
        label,
        font,
        Color32::from_gray(0x22),
    );
}

/// An arrow at `at`, pointing the way `yaw` faces on the map.
fn arrow(painter: &egui::Painter, at: Pos2, yaw: f64, color: Color32) {
    let (s, c) = (yaw.sin() as f32, yaw.cos() as f32);
    let ahead = vec2(s, c);
    let side = vec2(c, -s);
    let points = vec![
        at + ahead * 9.0,
        at - ahead * 5.0 + side * 6.0,
        at - ahead * 2.0,
        at - ahead * 5.0 - side * 6.0,
    ];
    painter.add(Shape::convex_polygon(
        points,
        color,
        Stroke::new(1.0, Color32::BLACK),
    ));
}

/// Marks `nodes` where they are on the screen.
fn draw_nodes(painter: &egui::Painter, nodes: &[(&GatherNode, Pos2)]) {
    for (n, p) in nodes {
        let edge = Stroke::new(1.0, Color32::BLACK);
        painter.circle(*p, 3.5, node_color(&n.profession), edge);
    }
}

/// What the one of `nodes` under the pointer is, and the skill it needs if yours is short.
fn node_under(
    response: &egui::Response,
    nodes: &[(&GatherNode, Pos2)],
    professions: &[ShownProfession],
) -> Option<String> {
    let pointer = response.hover_pos()?;
    let (n, _) = nodes.iter().find(|(_, p)| p.distance(pointer) <= 7.0)?;
    let short = professions
        .iter()
        .find(|p| p.id == n.profession && p.skill < n.need);
    Some(match short {
        Some(p) => format!("{} (needs {} {})", n.name, n.need, p.name),
        None => n.name.clone(),
    })
}

/// A node's mark, by its profession, as the old client's colours.
pub fn node_color(profession: &str) -> Color32 {
    match profession {
        "mining" => Color32::from_rgb(0xd0, 0x8a, 0x3c),
        "herbalism" => Color32::from_rgb(0x5f, 0xcf, 0x5a),
        "fishing" => Color32::from_rgb(0x4f, 0xb3, 0xe8),
        _ => Color32::from_rgb(0xe8, 0xd4, 0x4f),
    }
}
