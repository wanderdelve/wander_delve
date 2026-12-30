//! The world view: steering, targeting and using abilities in it, what you hear, and its picture.

use std::sync::Arc;
use std::time::Instant;

use egui::PointerButton;
use wanderdelve_protocol::messages::{
    AttackFromClient, ClientMessage, ReelFromClient, TargetFromClient, UseFromClient, UseObjectFromClient,
};
use wanderdelve_render::Camera;
use wanderdelve_render::day_night::sky_at;
use wanderdelve_render::sky::Sky;

use crate::camera_rig::Drag;
use crate::clickables::{Does, Standing};
use crate::keys::KeyBindings;
use crate::scene::{Answer, Scene};
use crate::walking::{Walking, held_in};
use crate::{Shared, WorldView, death, hud, targeting, theme};

use super::session::Session;
use super::windows::start_talk;

const TOO_FAR: &str = "You're too far away.";
/// How often a phone logs where you and the camera are.
const PLACED_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// Logs where you and the camera are, and what's drawn of you and everyone, to find out from a
/// phone's log why something isn't seen.
fn log_placed(walking: &Walking, you: Option<&wanderdelve_protocol::messages::Character>) {
    let figures = walking.figures.lock().map_or(0, |f| f.len());
    // The figure standing nearest you, and how far off: yours, if you're drawn.
    let mine = walking.figures.lock().ok().and_then(|f| {
        let at = walking.walker.at;
        f.iter()
            .map(|figure| {
                let foot = figure.foot;
                let off = (f64::from(foot[0]) - at[0]).hypot(f64::from(foot[2]) - at[2]);
                (foot, off, figure.mesh.vertices.len(), figure.mesh.bones)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    });
    tracing::info!(
        you = ?walking.walker.at,
        ground = ?walking.ground.height_at(walking.walker.at[0], walking.walker.at[2]).ok().flatten(),
        camera = ?walking.last_camera().map(|c| c.at),
        zoomed = walking.rig.distance,
        eyes = walking.rig.first_person(),
        look = you.map_or(0, |y| y.look.to_string().len()),
        stealth = you.map_or("", |y| y.stealth.as_str()),
        figures,
        nearest_figure = ?mine,
        "placed"
    );
}

/// How long an alert shows near the top of the screen, in seconds.
const ALERT_S: f64 = 4.0;

/// How far a ghost's world goes grey and pale.
const GHOST_GREY: f32 = 0.85;

impl Session {
    /// Plays a frame in the view `rect`, you `walking` in it: steering, targeting and using
    /// abilities, what you hear, the world's picture, and the HUD over it.
    pub(super) fn view(
        &mut self,
        ui: &mut egui::Ui,
        shared: &mut Shared,
        rect: egui::Rect,
        response: &egui::Response,
        walking: &mut Walking,
    ) {
        let now = Instant::now();
        let since = self.last_frame.map_or(0.0, |at| (now - at).as_secs_f64());
        // Paused, the world stands still, though the music plays on.
        let paused = self.paused.is_some();
        let dt = if paused { 0.0 } else { since };
        self.last_frame = Some(now);
        self.scene.stand_at(walking.walker.at);
        crate::log_view::open_on_keys(ui.ctx(), &mut self.log);
        // A drag that starts on a slot picks its ability up, rather than swinging the camera.
        if self.carry.is_none()
            && crate::arrange::can_pick_up(shared.options.interface.lock_bars, self.spellbook.open)
            && response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && let Some(from) = hud::slot_under(rect, &self.slot_views, origin)
            && let Some(v) = self.slot_views.iter().find(|v| (v.bar, v.slot) == from)
            && !v.ability.is_empty()
        {
            self.carry = Some(crate::arrange::Carry {
                id: v.ability.clone(),
                from: Some(from),
            });
        }
        let phone = shared.options.interface.phone_mode();
        if phone && self.placed_told.is_none_or(|at| now - at >= PLACED_EVERY) {
            self.placed_told = Some(now);
            log_placed(walking, self.scene.you.as_ref());
        }
        let swimming = walking.walker.motion.swimming;
        let layout = crate::touch::Layout::in_window(ui.ctx());
        if !self.spellbook.open {
            self.bind_held = None;
        }
        self.touch.binding = self.spellbook.open;
        self.touch.shift_shown = self.spellbook.shifted;
        self.touch.cells = match self.party_frames.grid {
            Some(grid) if phone && shared.options.interface.grid_flicks => {
                let on_grid = |(r, _): &&(egui::Rect, i64)| grid.contains(r.center());
                self.party_frames
                    .targets
                    .iter()
                    .filter(on_grid)
                    .copied()
                    .collect()
            }
            _ => Vec::new(),
        };
        self.touch.unhelpful = if self.touch.cells.is_empty() {
            Vec::new()
        } else {
            let bars = hud::your_phone_bars(&self.scene, &self.book);
            crate::registers::WAYS
                .map(crate::registers::cell_slot)
                .into_iter()
                .filter(|(b, s)| {
                    let id = bars.get(*b).and_then(|bar| bar.get(*s));
                    !id.is_some_and(|id| self.helpful(id))
                })
                .collect()
        };
        let mut fingers = phone.then(|| {
            let mouse = !cfg!(target_os = "android");
            let ctx = ui.ctx().clone();
            // A window, or a button over the view, has its own fingers.
            let covered = |at| {
                ctx.layer_id_at(at)
                    .is_some_and(|l| l.order != egui::Order::Background)
            };
            // Read out of the input first: asking what's under a finger takes egui's lock again,
            // which freezes for good if another thread is waiting on it meanwhile.
            let (events, time) = ui.input(|i| (i.events.clone(), i.time));
            self.touch.feed(&events, &layout, swimming, mouse, time, covered);
            let mut moves = self.touch.take(&layout, swimming);
            let speed = shared.options.interface.drag_speed;
            moves.turn = moves.turn.map(|by| by * speed);
            moves
        });
        // Slots tapped while you arrange the bars take what's chosen, or move.
        for at in fingers
            .as_mut()
            .map_or_else(Vec::new, |f| std::mem::take(&mut f.tapped))
        {
            let bars = hud::your_phone_bars(&self.scene, &self.book);
            if let Some(bars) =
                crate::arrange::tapped(&bars, &mut self.spellbook.chosen, &mut self.bind_held, at)
            {
                self.scene.phone_bars = Some(bars.clone());
                self.conn.send(ClientMessage::Bars(
                    wanderdelve_protocol::messages::BarsFromClient { bars, phone: true },
                ));
            }
        }
        // What the registers fired, from a phone's bars.
        let fired: Vec<String> = fingers.as_mut().map_or_else(Vec::new, |f| {
            let bars = hud::your_phone_bars(&self.scene, &self.book);
            std::mem::take(&mut f.fired)
                .into_iter()
                .filter_map(|(b, s)| bars.get(b)?.get(s).filter(|id| !id.is_empty()).cloned())
                .collect()
        });
        // What the party grid's cells cast, each on its member.
        for (member, (b, s)) in fingers
            .as_mut()
            .map_or_else(Vec::new, |f| std::mem::take(&mut f.cast))
        {
            let bars = hud::your_phone_bars(&self.scene, &self.book);
            let id = bars.get(b).and_then(|bar| bar.get(s));
            if let Some(id) = id.filter(|id| self.helpful(id)) {
                self.use_abilities(vec![id.clone()], member);
            }
        }
        let swiped = fingers.as_ref().and_then(|f| f.swiped);
        let mut pressed = steer(
            ui,
            response,
            walking,
            self.keys.bindings(&shared.options.keys),
            self.carry.is_some(),
            fingers,
        );
        if phone {
            // Under the windows, which have the fingers that touch them, but over the quick map,
            // which lets them through.
            let order = if self.maps.quick {
                egui::Order::Foreground
            } else {
                egui::Order::Background
            };
            let painter = ui
                .ctx()
                .layer_painter(egui::LayerId::new(order, egui::Id::unique("touch controls")));
            let bars = hud::your_phone_bars(&self.scene, &self.book);
            let class = self.scene.you.as_ref().map_or("", |you| you.class.as_str());
            let book = &self.book;
            self.touch.draw(
                &painter,
                &layout,
                swimming,
                |b, s| {
                    let id = bars.get(b).and_then(|bar| bar.get(s)).map_or("", String::as_str);
                    if id.is_empty() {
                        String::new()
                    } else {
                        book.ability(class, id).0
                    }
                },
                |b| {
                    let ids = bars.get(b).map_or(&[][..], Vec::as_slice);
                    crate::phone_hud::register_waits(ids, &self.scene, book)
                },
                self.bind_held,
            );
        }
        // What's picked from the menu, or two fingers swiping open, runs as its key does.
        pressed.extend(swiped);
        pressed.extend(self.menu.take_picked());
        self.toggle_windows(&pressed);
        // Paused, keys only open and close windows.
        if paused {
            pressed.clear();
        }
        let timed = wanderdelve_render::timing::part("seeing what's near");
        let shown = self.seen(walking, rect);
        drop(timed);
        let timed = wanderdelve_render::timing::part("standing things to click");
        walking.set_flags(&self.objects.flags);
        let footing = walking.footing();
        let around = crate::clickables::clickables(
            &self.objects,
            &self.crafts,
            &self.loot,
            &self.mail,
            &walking.linkstones,
        );
        let standing = walking.seats.stand(around, &footing, walking.walker.at);
        drop(timed);
        let target = self.scene.you.as_ref().map_or(0, |you| you.target);
        let mut pick = self.scene.lets_go(target).then_some(0);
        // Abilities to use: those whose slots' keys were pressed, or whose slot was clicked.
        let mut uses: Vec<String> = fired;
        for action in &pressed {
            if let Some(id) = slot_of(action).and_then(|(b, s)| slot_at(&self.scene, &self.book, b, s)) {
                uses.push(id);
            }
        }
        if let Some(picked) = self.escape(ui, target) {
            pick = Some(picked);
        }
        self.targets(&pressed, &shown, &mut pick);
        self.marking(&pressed);
        // A click on the world, clear of the bars and frames, closes the windows open over it, and
        // does nothing else.
        let binding = self.touch.binding;
        let outside = response
            .interact_pointer_pos()
            .filter(|pos| response.clicked() && !(phone && layout.covers(*pos, swimming, binding)))
            .filter(|pos| !self.slots.iter().any(|(r, _)| r.contains(*pos)))
            .filter(|pos| !self.party_frames.targets.iter().any(|(r, _)| r.contains(*pos)))
            .filter(|pos| {
                !self
                    .party_frames
                    .hireling_buttons
                    .iter()
                    .any(|b| b.0.contains(*pos))
            })
            .filter(|pos| hud::status_under(&self.party_frames, *pos).is_none());
        let clicked = response.clicked() && !(outside.is_some() && self.close_from_outside());
        // A click or tap on the target frame's mark button opens the marker menu, and does
        // nothing else.
        let badge = response
            .interact_pointer_pos()
            .filter(|_| clicked)
            .and_then(|pos| {
                let (button, id) = self.party_frames.mark_button?;
                button.contains(pos).then_some((id, pos))
            });
        if let Some((id, at)) = badge {
            self.open_marker_menu(id, at);
        }
        let clicked = clicked && badge.is_none();
        // A click on a hireling's bar presses it, and with a pick armed the next click picks for
        // it, and does nothing else.
        let ordered = response
            .interact_pointer_pos()
            .filter(|_| clicked)
            .is_some_and(|pos| self.hireling_click(pos, rect, &shown, &standing, walking));
        let clicked = clicked && !ordered;
        if let Some(pos) = response.hover_pos()
            && let Some((_, _, _, words)) = self
                .party_frames
                .hireling_buttons
                .iter()
                .find(|b| b.0.contains(pos))
        {
            let words = words.clone();
            response.clone().on_hover_text_at_pointer(words);
        } else if let Some(pick) = self.hireling_pick {
            response.clone().on_hover_text_at_pointer(pick.prompt());
        }
        // On a phone a tap on a status says what it does, and a tap on something you can use
        // uses it, as a right-click does.
        let tap = response
            .interact_pointer_pos()
            .filter(|pos| phone && clicked && !layout.covers(*pos, swimming, binding));
        let tapped_status = tap.and_then(|pos| hud::status_under(&self.party_frames, pos));
        let tapped_thing = tap
            .filter(|_| tapped_status.is_none())
            .and_then(|pos| self.thing_at(pos, rect, &shown, &standing, walking));
        if let Some(s) = tapped_status {
            let description = self
                .looks
                .status(&s.class, &s.id)
                .map_or("", |l| l.description.as_str());
            let text = if description.is_empty() {
                s.name.clone()
            } else {
                format!("{}: {}", s.name, description)
            };
            self.notice.show(text, self.scene.now());
        } else if let Some(thing) = tapped_thing {
            let near = thing.near(walking.walker.at);
            self.use_thing(shared, &thing.clickable.does, near);
        } else if clicked
            && let Some(pos) = response.interact_pointer_pos()
            && !(phone && layout.covers(pos, swimming, binding))
            && let Some(picked) = self.click(shared, rect, pos, walking, &shown, &mut uses)
        {
            pick = Some(picked);
        }
        // A right-click, a two-finger tap, or on a phone a held touch, on something you can use
        // uses it, and on someone deals with them as a click does, and on a mob you can fight,
        // attacks it.
        let mut attack = None;
        let held = phone && response.long_touched();
        let right = response
            .interact_pointer_pos()
            .filter(|pos| response.secondary_clicked() || (held && !layout.covers(*pos, swimming, binding)));
        // On a phone a held touch on a frame opens its unit's menu.
        let framed = right.filter(|_| held).and_then(|pos| {
            let (_, id) = self.party_frames.targets.iter().find(|(r, _)| r.contains(pos))?;
            Some((*id, pos))
        });
        if let Some((id, at)) = framed {
            self.open_unit_menu(id, at);
            self.touch.let_go();
        } else if let Some(thing) = right.and_then(|pos| self.thing_at(pos, rect, &shown, &standing, walking))
        {
            let near = thing.near(walking.walker.at);
            self.use_thing(shared, &thing.clickable.does, near);
        } else if let Some(picked) = right.and_then(|pos| self.unit_at(pos, &shown)) {
            self.interact(shared, picked, walking);
            if self.beyond(picked, walking) {
                self.log.add(TOO_FAR, "error", "");
            }
            pick = Some(picked);
            attack = self
                .scene
                .unit(picked)
                .filter(|c| targeting::can_fight(c) && self.scene.attacking != picked)
                .map(|c| c.id);
        }
        // The cursor over something or someone says what a click on it does, and something's label
        // shows by it.
        let hover = response
            .hover_pos()
            .filter(|_| self.carry.is_none() && response.hovered());
        let over = hover.and_then(|pos| self.thing_at(pos, rect, &shown, &standing, walking));
        self.hovered_thing = over.map(|s| s.clickable.words.clone());
        if let Some(over) = over {
            if let Some(kind) = over.clickable.pointer {
                let near = over.near(walking.walker.at);
                let cursor = crate::cursors::Pointer { kind, near };
                ui.ctx().set_cursor_image(Some(crate::cursors::image(cursor)));
            }
        } else if let Some(pos) = hover
            && let Some(you) = self.scene.you.as_ref()
            && let Some(unit) = targeting::pick_nearest(&shown, pos.x, pos.y)
                .filter(|id| *id != you.id)
                .and_then(|id| self.scene.unit(id))
            && let Some(cursor) = crate::cursors::pointer(crate::cursors::Under {
                unit,
                gap: crate::usable::distance(you.at, unit.at),
                lootable: self.loot.bodies.contains(&unit.id),
                skinnable: self.crafts.skinnable.contains(&unit.id),
                enemy: targeting::can_fight(unit),
                melee_ft: crate::usable::melee_reach(you, unit),
            })
        {
            ui.ctx().set_cursor_image(Some(crate::cursors::image(cursor)));
        }
        // System actions on slots run as their keys do.
        let system: Vec<&'static str> = uses
            .iter()
            .filter_map(|id| crate::system_actions::action_of(id))
            .collect();
        uses.retain(|id| !crate::system_actions::is_system(id));
        if !system.is_empty() {
            self.toggle_windows(&system);
            for action in &system {
                walking.pressed(action);
            }
            self.targets(&system, &shown, &mut pick);
            self.marking(&system);
            self.ahead(shared, &system, walking, &standing, &mut pick);
        }
        if let Some(picked) = pick
            && picked != target
            && let Some(you) = self.scene.you.as_mut()
        {
            you.target = picked;
            self.conn
                .send(ClientMessage::Target(TargetFromClient { target: picked }));
        }
        if let Some(target) = attack.filter(|_| !paused) {
            self.conn.send(ClientMessage::Attack(AttackFromClient { target }));
        }
        let target = self.scene.you.as_ref().map_or(0, |you| you.target);
        self.use_abilities(uses, target);
        let timed = wanderdelve_render::timing::part("walking");
        walking
            .walk_to
            .set(shared.options.gameplay.walk_to_click, &mut walking.walker);
        let report = if paused { None } else { walking.step(dt) };
        drop(timed);
        if let Some(report) = report {
            self.conn.send(report);
        }
        if let Some(why) = walking.refused() {
            self.log.add(why.clone(), "error", "");
            self.alert = Some((why, self.scene.now() + ALERT_S));
            self.erred = true;
        }
        let pixels = ui.ctx().pixels_per_point();
        let size = (
            (rect.width() * pixels).round().max(1.0) as u32,
            (rect.height() * pixels).round().max(1.0) as u32,
        );
        let timed = wanderdelve_render::timing::part("placing the camera");
        let camera = walking.camera(dt, rect.width() / rect.height().max(1.0));
        drop(timed);
        // Where everyone's drawn this frame, for what's placed over them.
        self.scene.shown = walking
            .others
            .drawn
            .iter()
            .map(|(id, d)| (*id, d.shown))
            .collect();
        if let Some(you) = self.scene.you.as_ref() {
            self.scene.shown.insert(you.id, walking.walker.at);
        }
        // Everyone sees the same sky: the server's time of day, run on by this clock, or the time a
        // dungeon keeps.
        let world_time = self
            .day
            .as_ref()
            .map(|(clock, said)| clock.cycles(self.moment().duration_since(*said).as_secs_f64()));
        let cycles = walking
            .dungeon
            .as_ref()
            .and_then(|d| wanderdelve_render::day_night::at_time(d.sky.time))
            .or(world_time);
        self.show_icons(ui.ctx(), shared);
        // Nothing's heard, nor the music begun, till the sounds are listed.
        if self.heard(shared) {
            let _timed = wanderdelve_render::timing::part("sounds");
            self.sounds(shared, walking, &camera, (dt, since), cycles);
        }
        let mut sky = cycles.map_or_else(Sky::day, |cycles| Sky::at(&sky_at(cycles)));
        if walking
            .dungeon
            .as_ref()
            .is_some_and(|d| d.sky.kind == wanderdelve_world::dungeons::SkyKind::Overcast)
        {
            sky = sky.overcast();
        }
        // A ghost sees the world grey and pale, so it knows it's one.
        if self.scene.death.as_ref().is_some_and(|(d, _)| d.state == "ghost") {
            sky.ghost = GHOST_GREY;
        }
        let motes = crate::node_lights::motes(&standing, &camera, self.scene.now());
        let air_now = self.atmospheres.now();
        let off_bodies =
            crate::motes::off_bodies(&self.loot.bodies, &self.scene.shown, &camera, self.scene.now());
        let ground = &walking.ground;
        let shimmer = self.secrets.shimmer(
            walking.walker.at,
            |x, z| ground.height_at(x, z).ok().flatten(),
            &camera,
            self.scene.now(),
        );
        let bobber = self.crafts.fishing.as_ref().and_then(|f| Some((f.at?, f.bite)));
        let bobber =
            bobber.map(|(at, bite)| crate::bobber::shapes(at, bite, walking.walker.at, self.scene.now()));
        let timed = wanderdelve_render::timing::part("effect areas");
        let areas = {
            let scene = &self.scene;
            let unit_at = |id: i64| scene.unit(id).map(|c| c.at);
            let surfaces = |x: f64, z: f64| match wanderdelve_nav::NavGround::at(&**ground, x, z) {
                Ok(Some(s)) => wanderdelve_nav::cover::surfaces(&s),
                _ => Vec::new(),
            };
            self.ground_areas
                .shapes(walking.walker.at, scene.now(), &unit_at, &surfaces)
        };
        drop(timed);
        let timed = wanderdelve_render::timing::part("the target ring");
        let ring = crate::target_ring::target_ring(&self.scene, &walking.footing());
        drop(timed);
        let shapes = motes
            .into_iter()
            .chain(off_bodies)
            .chain(shimmer)
            .chain(bobber.into_iter().flatten())
            .chain(ring)
            .chain(areas)
            .chain(crate::portals::shapes(&walking.portals))
            .chain(crate::linkstones::shapes(&walking.linkstones, self.scene.now()))
            .chain(ground.boundary().and_then(|b| {
                let height = |x: f64, z: f64| ground.height_at(x, z).ok().flatten();
                crate::fog_line::shapes(b, walking.walker.at, &height, self.scene.now() as f32, &air_now)
            }));
        self.stage.shapes.lock().expect("shapes").extend(shapes);
        let marks = crate::quest_view::marks(rect.height(), &self.scene, &self.quests, &standing, &camera);
        self.picture(shared, walking, dt, size, camera, sky, marks);
        if walking.veil.hides(&mut shared.view_ready, Instant::now()) {
            shared.ready_at = Some([walking.walker.at[0], walking.walker.at[2]]);
            ui.painter().rect_filled(rect, 0.0, ui.visuals().panel_fill);
            ui.put(rect, |ui: &mut egui::Ui| {
                ui.centered_and_justified(|ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(theme::muted("Arriving…"));
                    })
                })
                .response
            });
            ui.ctx().request_repaint();
            return;
        }
        match shared.view_texture {
            Some(texture) => {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
            }
            None => {
                ui.painter().rect_filled(rect, 8.0, theme::PANEL);
            }
        }
        let timed = wanderdelve_render::timing::part("the HUD");
        let shown_slots = self.hud(ui, shared, rect, response, walking);
        drop(timed);
        let (bars_left, bars_top) = hud::bottom_bars(rect, &shown_slots);
        let phone_mode = shared.options.interface.phone_mode();
        self.pet_bar(ui.ctx(), rect, bars_left, &shown_slots, phone_mode);
        let timed = wanderdelve_render::timing::part("chat");
        self.log_area(ui.ctx(), shared, rect, bars_left, bars_top);
        drop(timed);
        // The log's look and the meter's state are kept once you let go of them.
        if self.interface_changed && !ui.input(|i| i.pointer.any_down()) {
            self.interface_changed = false;
            if let Err(e) = shared.save_options() {
                self.log
                    .add(format!("Couldn't keep the log's look: {e}"), "error", "");
            }
        }
        if let Some(panel) = death::panel(&self.scene, walking.walker.at, walking.body(&self.scene).as_ref())
        {
            for ask in super::overlay::death_panel(ui, rect, &panel, self.alerts.as_ref()) {
                if matches!(ask, ClientMessage::AcceptResurrect(_)) {
                    self.scene.offer = None;
                }
                self.conn.send(ask);
            }
        }
        // The world moves on every frame.
        ui.ctx().request_repaint();
    }

    /// The targets `pressed` picks, as Tab, focusing and targeting your focus do.
    fn targets(&mut self, pressed: &[&str], shown: &[targeting::Seen], pick: &mut Option<i64>) {
        let target = self.scene.you.as_ref().map_or(0, |you| you.target);
        if pressed.contains(&"target") {
            *pick = Some(targeting::next_target(shown, target).unwrap_or(0));
        }
        if pressed.contains(&"focus") {
            self.scene.toggle_focus();
        }
        if pressed.contains(&"targetFocus") && self.scene.focus != 0 {
            *pick = Some(self.scene.focus);
        }
    }

    /// Does what `pressed` asks of what's ahead of you: targets the enemy there, talks to who's
    /// there, or uses what is; and opens chat.
    fn ahead(
        &mut self,
        shared: &Shared,
        pressed: &[&str],
        walking: &Walking,
        standing: &[Standing],
        pick: &mut Option<i64>,
    ) {
        let (at, yaw) = (walking.walker.at, walking.walker.yaw);
        if pressed.contains(&"chat") && self.log.typing.is_none() {
            self.log.typing = Some(String::new());
        }
        if pressed.contains(&"targetAhead")
            && let Some(found) = crate::ahead::enemy(self.scene.near.values(), at, yaw)
        {
            *pick = Some(found);
        }
        if pressed.contains(&"talkAhead") {
            match crate::ahead::friend(self.scene.near.values(), at, yaw) {
                Some(id) => {
                    *pick = Some(id);
                    self.interact(shared, id, walking);
                }
                None => self.log.add("There's no one ahead to talk to.", "error", ""),
            }
        }
        if pressed.contains(&"useAhead") {
            self.use_ahead(shared, walking, standing, pick);
        }
    }

    /// Uses what's nearest ahead of you and near: reels in your line while you fish, or opens a
    /// body, skins it, or uses something there, as a right-click on it does.
    fn use_ahead(
        &mut self,
        shared: &Shared,
        walking: &Walking,
        standing: &[Standing],
        pick: &mut Option<i64>,
    ) {
        if let Some(reel) = standing.iter().find(|s| s.clickable.does == Does::Reel) {
            return self.use_thing(shared, &reel.clickable.does, true);
        }
        let (at, yaw) = (walking.walker.at, walking.walker.yaw);
        let bodies = self
            .scene
            .near
            .values()
            .filter(|c| self.loot.bodies.contains(&c.id) || self.crafts.skinnable.contains(&c.id))
            .map(|c| (Err(c.id), [c.at[0], c.at[2]]));
        let things = standing
            .iter()
            .filter(|s| s.near(at))
            .map(|s| (Ok(&s.clickable.does), [s.middle[0], s.middle[2]]));
        match crate::ahead::nearest(bodies.chain(things), at, yaw, crate::ahead::NEAR_FT) {
            Some(Ok(does)) => self.use_thing(shared, &does.clone(), true),
            Some(Err(body)) => {
                *pick = Some(body);
                self.interact(shared, body, walking);
            }
            None => self.log.add("There's nothing ahead to use.", "error", ""),
        }
    }

    /// Who shows where in the view `rect`, for picking a target.
    fn seen(&self, walking: &Walking, rect: egui::Rect) -> Vec<targeting::Seen> {
        let scene = &self.scene;
        match (walking.last_camera(), scene.you.as_ref()) {
            (Some(camera), Some(_)) => targeting::seen(
                scene.near.values().map(|c| (c, scene.shown_at(c))),
                camera,
                [rect.left(), rect.top()],
                [rect.width(), rect.height()],
                walking.walker.at,
            ),
            _ => Vec::new(),
        }
    }

    /// A click at `pos` on the view `rect`. While you're picking a spot for your pet, it sends
    /// the pet there. Otherwise a click on a slot uses it, and one on someone targets them,
    /// opening the body or talking to the NPC; elsewhere it lets go of your target, and walks
    /// there where walking to a click is on, unless it `uses` something. Gives the target to
    /// pick, if it picks one.
    fn click(
        &mut self,
        shared: &Shared,
        rect: egui::Rect,
        pos: egui::Pos2,
        walking: &mut Walking,
        shown: &[targeting::Seen],
        uses: &mut Vec<String>,
    ) -> Option<i64> {
        // Move To: a click on the ground sends your pet there.
        if self.picking_pet_spot {
            self.picking_pet_spot = false;
            let [x, y] = view_point(rect, pos);
            match walking.ground_at(x, y) {
                Some(spot) => {
                    self.conn.send(crate::pets::move_to(spot));
                    if let Some(pet) = self.scene.pets.first_mut() {
                        pet.order = "moveTo".into();
                    }
                }
                None => self.log.add("Your pet can't go there.", "error", ""),
            }
            return None;
        }
        let on_slot = self
            .slots
            .iter()
            .find(|(r, _)| r.contains(pos))
            .map(|(_, id)| id.clone());
        let picked = self.unit_at(pos, shown);
        let mut pick = None;
        if let Some(id) = on_slot {
            uses.push(id);
        } else {
            pick = Some(picked.unwrap_or(0));
            if let Some(picked) = picked {
                self.interact(shared, picked, walking);
            }
        }
        if picked.is_none() && uses.is_empty() {
            let [x, y] = view_point(rect, pos);
            if let Some(ask) = walking.click(x, y) {
                self.conn.send(ask);
            }
        }
        pick
    }

    /// A click at `pos` for your hirelings: on a button of a hireling's bar, it presses it; with
    /// a pick armed, it picks the spot, object or mob for it, or says it can't. Gives whether it
    /// was one.
    fn hireling_click(
        &mut self,
        pos: egui::Pos2,
        rect: egui::Rect,
        shown: &[targeting::Seen],
        standing: &[Standing],
        walking: &Walking,
    ) -> bool {
        use crate::hireling_bars::{Asked, Pick, picked, press};
        let button = self
            .party_frames
            .hireling_buttons
            .iter()
            .find(|b| b.0.contains(pos))
            .map(|(_, v, b, _)| (v.clone(), *b));
        if let Some((view, button)) = button {
            match press(button, &view) {
                Asked::Send(m) => {
                    self.hireling_pick = None;
                    self.conn.send(m);
                }
                Asked::Pick(pick) => self.hireling_pick = Some(pick),
            }
            return true;
        }
        let Some(pick) = self.hireling_pick.take() else {
            return false;
        };
        let sent = match pick {
            Pick::Spot(_) => {
                let [x, y] = view_point(rect, pos);
                walking.ground_at(x, y).map(|spot| picked(pick, spot, "", 0))
            }
            Pick::Use(_) => self
                .thing_at(pos, rect, shown, standing, walking)
                .and_then(|thing| match &thing.clickable.does {
                    Does::Use(key) => {
                        let [x, y, z] = thing.middle;
                        Some(picked(pick, [x, y - thing.height / 2.0, z], key, 0))
                    }
                    _ => None,
                }),
            Pick::Attack(_) | Pick::Cc(_) => self
                .unit_at(pos, shown)
                .filter(|id| *id < 0)
                .map(|id| picked(pick, [0.0; 3], "", id)),
        };
        match sent {
            Some(m) => self.conn.send(m),
            None => {
                let why = match pick {
                    Pick::Spot(_) => "Your hireling can't go there.",
                    Pick::Use(_) => "Your hireling can't use that.",
                    Pick::Attack(_) | Pick::Cc(_) => "Pick a mob for your hireling.",
                };
                self.log.add(why, "error", "");
            }
        }
        true
    }

    /// Opens the menu for unit `id`, from its frame held at `at`, named as it shows or as your
    /// party has it.
    fn open_unit_menu(&mut self, id: i64, at: egui::Pos2) {
        let party = self.scene.party.iter().flat_map(|p| &p.members);
        let name = match self.scene.unit(id) {
            Some(unit) => unit.name.clone(),
            None => party
                .into_iter()
                .find(|m| m.id == id)
                .map(|m| m.name.clone())
                .unwrap_or_default(),
        };
        self.unit_menu = Some(crate::unit_menu::UnitMenu { id, name, at });
    }

    /// The unit under `pos`: a party frame's member, or the one in reach nearest it.
    fn unit_at(&self, pos: egui::Pos2, shown: &[targeting::Seen]) -> Option<i64> {
        self.party_frames
            .targets
            .iter()
            .find(|(r, _)| r.contains(pos))
            .map(|(_, id)| *id)
            .or_else(|| targeting::pick_nearest(shown, pos.x, pos.y))
    }

    /// The one of `standing` under `pos`, unless a slot, a party frame or a unit nearer the
    /// pointer is.
    fn thing_at<'a>(
        &self,
        pos: egui::Pos2,
        rect: egui::Rect,
        shown: &[targeting::Seen],
        standing: &'a [Standing],
        walking: &Walking,
    ) -> Option<&'a Standing> {
        let frames = self.party_frames.targets.iter().map(|(r, _)| r);
        if self
            .slots
            .iter()
            .map(|(r, _)| r)
            .chain(frames)
            .any(|r| r.contains(pos))
        {
            return None;
        }
        let (thing, share) = crate::clickables::under(
            standing,
            walking.last_camera()?,
            [rect.left(), rect.top()],
            [rect.width(), rect.height()],
            [pos.x, pos.y],
        )?;
        let unit = targeting::pick_nearest(shown, pos.x, pos.y)
            .and_then(|id| shown.iter().find(|u| u.id == id))
            .map(|u| (u.x - pos.x).hypot(u.y - pos.y) / targeting::PICK_PX);
        unit.is_none_or(|unit| share <= unit).then_some(thing)
    }

    /// Does what a right-click on something does, or says you're too far away.
    fn use_thing(&mut self, shared: &Shared, does: &Does, near: bool) {
        if !near {
            self.log.add(TOO_FAR, "error", "");
            return;
        }
        let ask = match does {
            Does::Use(key) => ClientMessage::UseObject(UseObjectFromClient { key: key.clone() }),
            Does::Loot(key) => self
                .loot
                .opening(0, key.clone(), shared.options.gameplay.auto_loot),
            Does::Reel => ClientMessage::Reel(ReelFromClient::default()),
        };
        self.conn.send(ask);
    }

    /// Whether `id` is an NPC you could talk to, or a body you could skin, but for how far away
    /// it is.
    fn beyond(&self, id: i64, walking: &Walking) -> bool {
        self.scene.unit(id).is_some_and(|c| {
            let at = walking.walker.at;
            let talks = c.talk.is_some() && !c.dead && !crate::talk::can_talk(c, at);
            let skins = !self.loot.bodies.contains(&id)
                && self.crafts.skinnable.contains(&id)
                && !crate::professions::can_skin(c, at);
            talks || skins
        })
    }

    /// Deals with `id`, clicked on: a body that holds something for you opens, or else one in
    /// reach you can skin is skinned, and an NPC in reach that talks, talks to you.
    fn interact(&mut self, shared: &Shared, id: i64, walking: &Walking) {
        if self.loot.bodies.contains(&id) {
            self.conn.send(
                self.loot
                    .opening(id, String::new(), shared.options.gameplay.auto_loot),
            );
        } else if self.crafts.skinnable.contains(&id)
            && self
                .scene
                .unit(id)
                .is_some_and(|c| crate::professions::can_skin(c, walking.walker.at))
        {
            self.conn.send(ClientMessage::UseObject(UseObjectFromClient {
                key: format!("{}{id}", crate::professions::SKIN_PREFIX),
            }));
        }
        if let Some(npc) = self
            .scene
            .unit(id)
            .filter(|c| crate::talk::can_talk(c, walking.walker.at))
            // Starting over with someone you're talking to would end the talk you're in.
            .filter(|c| self.talking.as_ref().is_none_or(|t| t.npc != c.id))
            .cloned()
        {
            start_talk(&npc, &self.dialogues, &self.quests, &mut self.talking, &self.conn);
        }
    }

    /// Whether `id` is an ability of yours for a friend, which a party grid cell can cast.
    fn helpful(&self, id: &str) -> bool {
        let class = self.scene.you.as_ref().map_or("", |you| you.class.as_str());
        self.book
            .class(class)
            .and_then(|c| c.ability(id))
            .is_some_and(|a| matches!(a.target.as_str(), "ally" | "any"))
    }

    /// Uses the abilities `uses` on `target`: attacking, an item from your bags, or an ability.
    fn use_abilities(&mut self, uses: Vec<String>, target: i64) {
        if self.paused.is_some() {
            return;
        }
        for ability in uses {
            self.scene.answered(&ability, Answer::Pressed);
            if ability == crate::bars::ATTACK {
                match crate::bars::attack_toggle(self.scene.attacking, target) {
                    Ok(target) => self.conn.send(ClientMessage::Attack(AttackFromClient { target })),
                    Err(why) => {
                        self.scene.answered(&ability, Answer::Refused);
                        self.log.add(why, "error", "");
                    }
                }
                continue;
            }
            // An item on a bar is used from your bags.
            if crate::items::is_item_use(&ability) {
                match self.inventory.carrying_use(&ability) {
                    Some(slot) => self.conn.send(ClientMessage::UseItem(
                        wanderdelve_protocol::messages::UseItemFromClient {
                            slot: slot.to_string(),
                            target,
                        },
                    )),
                    None => {
                        self.scene.answered(&ability, Answer::Refused);
                        self.log.add("You have none left.", "error", "");
                    }
                }
                continue;
            }
            self.conn.send(ClientMessage::Use(UseFromClient {
                ability,
                target,
                spot: None,
            }));
        }
    }

    /// What you hear this frame, from where you stand and the way the `camera` looks: everyone's
    /// footfalls, the abilities, as their effects run on, and the score for where you are, its
    /// night pieces once `cycles` into the day it's mostly dark.
    fn sounds(
        &mut self,
        shared: &mut Shared,
        walking: &Walking,
        camera: &Camera,
        (dt, music_dt): (f64, f64),
        cycles: Option<f64>,
    ) {
        shared
            .audio
            .hear_from(crate::audio::Ears::of(walking.walker.at, camera));
        for step in self
            .footsteps
            .frame(dt, &crate::cast::bodies(&self.scene, walking))
        {
            let how = crate::audio::How {
                at: Some(step.at),
                mine: step.mine,
                ..Default::default()
            };
            crate::splashes::splash(
                &mut self.stage.particles.lock().expect("particles"),
                &step,
                walking.walker.at,
            );
            // In water it splashes, or steps where the World has no splash.
            let splashed = step.wet > 0.0
                && shared
                    .audio
                    .start(crate::audio::Bus::Effects, &step.sound(&self.sounds.splash), how);
            if !splashed {
                shared.audio.start(
                    crate::audio::Bus::Effects,
                    &step.sound(&self.sounds.footstep),
                    how,
                );
            }
        }
        self.stage.auras(&self.scene, &self.looks);
        self.stage.frame(&self.scene);
        // What abilities sound like, and what their casts held fading as they end.
        for heard in std::mem::take(&mut self.stage.heard) {
            let how = crate::audio::How {
                at: Some(heard.at),
                mine: heard.mine,
                looped: heard.looped,
                delay: heard.delay,
                held_by: heard.held_by,
            };
            shared.audio.start(crate::audio::Bus::Effects, &heard.sound, how);
        }
        for run in std::mem::take(&mut self.stage.hushed) {
            shared.audio.hush(run);
        }
        let [x, y, z] = walking.walker.at;
        let timed = wanderdelve_render::timing::part("the cave you are in");
        let cave = walking.ground.cave_net(x, y, z).ok().flatten();
        drop(timed);
        let land = walking.land();
        let here = self.source.as_ref().map(|source| crate::music_places::Here {
            source,
            continent: &land,
            zone: &self.maps.zone,
            location: &self.maps.location,
            cave: cave.as_deref(),
            at: [x, z],
            night: cycles.is_some_and(|c| wanderdelve_render::day_night::darkness(c) > 0.5),
        });
        self.music.frame(music_dt, here, &mut shared.audio);
        for kind in std::mem::take(&mut self.stingers) {
            self.music.sting(kind, &mut shared.audio);
        }
    }

    /// Has icons drawn from the packages this world plays from.
    fn show_icons(&self, ctx: &egui::Context, shared: &Shared) {
        let packages = crate::packages::of(
            self.source.as_deref(),
            &crate::packages::folder(&shared.folders.packages()),
        );
        let world = self.source.as_deref().map(|s| s.slug.as_str());
        crate::icons::show_from(ctx, Some(packages), world);
    }

    /// Whether the sounds and music this world plays are ready, listing them first if not.
    fn heard(&self, shared: &mut Shared) -> bool {
        let packages = crate::packages::of(
            self.source.as_deref(),
            &crate::packages::folder(&shared.folders.packages()),
        );
        let world = self.source.as_deref().map(|s| s.slug.as_str());
        crate::packages::hear_from(&mut shared.audio, &packages, world)
    }

    /// Hands the renderer the world's picture of `size` pixels: you and everyone near, posed as
    /// you move, and the ground with the packages' objects and the world's own on it.
    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        shared: &mut Shared,
        walking: &mut Walking,
        dt: f64,
        size: (u32, u32),
        camera: Camera,
        sky: Sky,
        marks: Vec<wanderdelve_render::passes::marks::Mark>,
    ) {
        let packages = crate::packages::of(
            self.source.as_deref(),
            &crate::packages::folder(&shared.folders.packages()),
        );
        let kit = crate::packages::kit(&packages);
        let figures = {
            let _timed = wanderdelve_render::timing::part("bodies");
            let mut units = crate::cast::units(&self.scene, walking, &self.stage);
            let yours = self.scene.you.as_ref().map(|you| you.id);
            crate::cast::by_need(&mut units, yours, &camera);
            let mut cast = std::mem::take(&mut walking.cast);
            let figures = cast.frame_shared(&kit, &units, dt);
            walking.cast = cast;
            figures
        };
        *walking.figures.lock().expect("the figures' lock") = figures;
        let _timed = wanderdelve_render::timing::part("your own objects");
        walking
            .yours
            .set(self.objects.shown(&self.crafts.nodes), self.objects.out());
        let timed = wanderdelve_render::timing::part("the world's objects and ground");
        let sight_ft = walking.sight_ft();
        let land = walking.land();
        let here = self.source.as_ref().map(|source| crate::atmosphere_places::Here {
            source,
            land: &land,
            ground: &walking.ground,
            own: walking.dungeon.as_ref().and_then(|d| d.atmosphere.as_ref()),
            zone: &self.maps.zone,
            location: &self.maps.location,
            you: walking.walker.at,
            at: [f64::from(camera.at.x), f64::from(camera.at.z)],
            black: walking
                .dungeon
                .as_ref()
                .is_some_and(|d| d.sky.kind == wanderdelve_world::dungeons::SkyKind::Black),
        });
        let air = self.atmospheres.frame(dt, here);
        let drawn = walking.drawn.get_or_insert_with(|| {
            Arc::new(wanderdelve_render::objects::WithObjects {
                inner: walking.ground.clone(),
                catalogue: match self.source.as_deref() {
                    Some(world) => Arc::new(crate::packages::catalogue(&packages).owned_by(&world.slug)),
                    None => crate::packages::catalogue(&packages),
                },
                grounds: crate::packages::ground_textures(&packages),
                yours: Some(walking.yours.clone()),
                caves_as: Default::default(),
            })
        });
        drop(timed);
        shared.view = Some(WorldView {
            size,
            camera,
            sky,
            fogged: true,
            sight_ft,
            backdrop: None,
            behind: true,
            within: Default::default(),
            air,
            ground: Some(drawn.clone()),
            particles: Some(self.stage.particles.clone()),
            shapes: Some(self.stage.shapes.clone()),
            figures: Some(walking.figures.clone()),
            marks,
            left_out: Vec::new(),
        });
    }
}

/// Hands the keys and mouse to `walking`: moving keys held, toggles pressed, the view dragged
/// with the left button to swing the camera, unless it drags what you carry, or the right to
/// turn, and the wheel over it to zoom. Keys go to a text field instead while one has them.
/// Gives the actions whose keys were pressed this frame. In phone mode, the `fingers` move you
/// too, and turn you in place of dragging the view.
fn steer(
    ui: &egui::Ui,
    view: &egui::Response,
    walking: &mut Walking,
    keys: &KeyBindings,
    carrying: bool,
    fingers: Option<crate::touch::Moves>,
) -> Vec<&'static str> {
    let mut actions = Vec::new();
    // Tab moves egui's focus on to the next widget. Pressed with nothing focused, it's play's
    // key, so play takes the focus back.
    let focused = ui.memory(|m| m.focused());
    if walking.focused.is_none()
        && let Some(id) = focused
        && ui.input(|i| i.key_pressed(egui::Key::Tab))
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    walking.focused = ui.memory(|m| m.focused());
    if ui.ctx().egui_wants_keyboard_input() {
        walking.held.clear();
    } else {
        let (held, pressed) = ui.input(|i| {
            let pressed: Vec<&'static str> = i
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } => crate::keys::combo_of(*key, *modifiers),
                    _ => None,
                })
                .filter_map(|combo| keys.action_for(&combo))
                .map(|action| action.id.as_str())
                .collect();
            (held_in(i, keys), pressed)
        });
        walking.held = held;
        for action in pressed {
            walking.pressed(action);
            actions.push(action);
        }
    }
    if let Some(fingers) = fingers {
        walking.held.extend(fingers.held);
        let turn = fingers.turn.unwrap_or_default();
        let turning = fingers
            .turning
            .then_some((Drag::Turn, f64::from(turn.x), f64::from(turn.y)));
        walking.drag(turning);
        if let Some((from, to)) = fingers.pinch {
            walking.pinch(from.into(), to.into());
        }
    } else {
        let drag = if view.dragged_by(PointerButton::Secondary) {
            Some(Drag::Turn)
        } else if view.dragged_by(PointerButton::Primary) && !carrying {
            Some(Drag::Swing)
        } else {
            None
        };
        let delta = view.drag_delta();
        walking.drag(drag.map(|d| (d, f64::from(delta.x), f64::from(delta.y))));
    }
    if view.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            walking.wheel(f64::from(wheel));
        }
    }
    actions
}

/// Where `pos` is in the view `rect`, from -1 at the left to 1 at the right, and from -1 at the
/// bottom to 1 at the top.
fn view_point(rect: egui::Rect, pos: egui::Pos2) -> [f32; 2] {
    [
        (pos.x - rect.left()) / rect.width() * 2.0 - 1.0,
        1.0 - (pos.y - rect.top()) / rect.height() * 2.0,
    ]
}

/// The bar and slot, from 0, of a slot's key action, such as `bar2.3`.
fn slot_of(action: &str) -> Option<(usize, usize)> {
    let (bar, slot) = action.strip_prefix("bar")?.split_once('.')?;
    Some((
        bar.parse::<usize>().ok()?.checked_sub(1)?,
        slot.parse::<usize>().ok()?.checked_sub(1)?,
    ))
}

/// The ability in your bar `bar`'s slot `slot`, if one is.
fn slot_at(scene: &Scene, book: &hud::Book, bar: usize, slot: usize) -> Option<String> {
    scene.you.as_ref()?;
    hud::your_bars(scene, book)
        .get(bar)?
        .get(slot)
        .filter(|id| !id.is_empty())
        .cloned()
}
