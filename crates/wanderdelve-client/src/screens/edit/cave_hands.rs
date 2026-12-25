//! The tools that work a cave's rock by hand on the screen (`editor::cave_hands`): Blocks, Sculpt,
//! Smooth rock, Flatten rock and Stamp, all from inside the cave.

use egui::{Color32, Key, Modifiers, Slider, Stroke};
use wanderdelve_edit::cave_stamps::{KINDS, SIZE_FT};
use wanderdelve_render::camera::Camera;

use super::caves::path;
use super::{EditScreen, Seen};
use crate::editor::brush::Tool;
use crate::editor::cave_draft::shown_name;
use crate::editor::cave_hands::{
    Corners, Drag, Outlines, REACH_FT, SIZES, TURN_DEG, Tip, VOXEL_FT, box_lines, face_lines, ring, tip_lines,
};
use crate::editor::cave_tool::Place;

const OPENS: Color32 = Color32::from_rgb(127, 255, 230);
const FILLS: Color32 = Color32::from_rgb(255, 160, 64);
const FACE: Color32 = Color32::from_rgb(90, 160, 255);
const AIM: &str = "aim at a cave's rock within 64 ft, from inside it";

impl EditScreen {
    /// The panel: the tool's settings.
    pub(super) fn hands_panel(&mut self, ui: &mut egui::Ui) {
        let tool = self.brush.tool;
        ui.strong(tool.name());
        let hands = &mut self.caves.hands;
        if matches!(tool, Tool::Blocks | Tool::Sculpt) {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut hands.fills, false, "Dig out");
                ui.selectable_value(&mut hands.fills, true, "Fill in");
            });
        }
        if tool == Tool::Sculpt {
            let was = hands.tip;
            ui.horizontal_wrapped(|ui| {
                for tip in Tip::ALL {
                    ui.selectable_value(&mut hands.tip, tip, tip.name());
                }
            });
            if hands.tip != was {
                hands.corners = None;
            }
        }
        let boxed = tool == Tool::Sculpt && hands.tip == Tip::Box;
        if tool == Tool::Stamp {
            self.stamp_settings(ui);
        } else if boxed {
            self.box_settings(ui);
        } else if tool != Tool::Blocks {
            ui.label("How far it reaches");
            ui.horizontal_wrapped(|ui| {
                for size in SIZES {
                    let feet = f64::from(size) * VOXEL_FT;
                    ui.selectable_value(&mut hands.size, size, format!("{feet} ft"));
                }
            });
        }
        ui.separator();
        ui.checkbox(&mut self.caves.hands.as_blocks, "Show the rock as blocks")
            .on_hover_text("The 4 ft blocks these tools work in, in place of the rock as it's played");
    }

    fn box_settings(&mut self, ui: &mut egui::Ui) {
        let Some(corners) = &self.caves.hands.corners else {
            ui.label("Click the block at one end of it.");
            return;
        };
        let Some([low, high]) = corners.span() else {
            ui.label("Click the block at its other end.");
            return;
        };
        let [w, h, d] = std::array::from_fn(|k| high[k] - low[k]);
        ui.label(format!("{w} ft across, {h} ft high, {d} ft deep"));
        ui.label(crate::theme::muted("[ and ] move the side facing you"));
        ui.horizontal(|ui| {
            let fills = self.caves.hands.fills;
            let name = if fills {
                "Fill it (Enter)"
            } else {
                "Dig it (Enter)"
            };
            if ui.button(name).clicked() {
                self.work_box();
            }
            if ui.button("Drop it").clicked() {
                self.caves.hands.corners = None;
            }
        });
    }

    fn stamp_settings(&mut self, ui: &mut egui::Ui) {
        let stamp = &mut self.caves.hands.stamp;
        let mut kind = stamp.kind.clone();
        egui::ComboBox::from_label("Kind")
            .selected_text(shown_name(&kind))
            .show_ui(ui, |ui| {
                for k in &KINDS {
                    ui.selectable_value(&mut kind, k.name.into(), shown_name(k.name))
                        .on_hover_text(k.title);
                }
            });
        if kind != stamp.kind {
            stamp.take_kind(&kind);
        }
        if let Some(k) = KINDS.iter().find(|k| k.name == kind) {
            ui.label(crate::theme::muted(k.title));
        }
        let [least, most] = SIZE_FT;
        for (n, label) in ["Wide (ft)", "High (ft)", "Deep (ft)"].into_iter().enumerate() {
            ui.add(
                Slider::new(&mut stamp.size[n], least..=most)
                    .step_by(2.0)
                    .logarithmic(true)
                    .fixed_decimals(0)
                    .text(label),
            );
        }
        let mut shown = crate::editor::placing::turn_shown(stamp.turn);
        let turned = ui.add(
            Slider::new(&mut shown, 0.0..=345.0)
                .step_by(TURN_DEG)
                .text("Turn (°)"),
        );
        if turned
            .on_hover_text("Clockwise from above; 0 faces south")
            .changed()
        {
            stamp.turn = crate::editor::placing::turn_shown(shown);
        }
        ui.checkbox(&mut stamp.mirror, "Mirror it");
    }

    /// Works the box marked, as one change, and lets it go.
    fn work_box(&mut self) {
        if let Some(op) = self.caves.hands.box_op()
            && self.do_cave(&op).is_some()
        {
            self.caves.hands.corners = None;
        }
    }

    /// C and V turn a stamp, [ and ] size the brush or move the box's side facing you, and Enter
    /// works the box.
    pub(super) fn hands_keys(&mut self, ui: &egui::Ui) {
        let [c, v, less, more, enter] = ui.input_mut(|i| {
            [Key::C, Key::V, Key::OpenBracket, Key::CloseBracket, Key::Enter]
                .map(|key| i.consume_key(Modifiers::NONE, key))
        });
        let hands = &mut self.caves.hands;
        let turn = TURN_DEG * (f64::from(u8::from(c)) - f64::from(u8::from(v)));
        hands.stamp.turn = (hands.stamp.turn + turn).rem_euclid(360.0);
        let by = i32::from(more) - i32::from(less);
        match (&mut hands.corners, &self.fly) {
            (Some(corners), Some(fly)) if by != 0 => {
                let way = fly.camera(1.0).forward().to_array().map(f64::from);
                corners.grow(way, i64::from(by));
            }
            _ if by != 0 => hands.resize(by),
            _ => {}
        }
        if enter {
            self.work_box();
        }
    }

    /// Lets go of what another tool had under way: its drag, kept as it is, and Sculpt's box.
    pub(super) fn drop_hands(&mut self) {
        let hands = &mut self.caves.hands;
        if self.brush.tool != Tool::Sculpt {
            hands.corners = None;
        }
        if !self.brush.tool.works_rock()
            && hands.drag.take().is_some()
            && let Some(editing) = self.editing.as_mut()
        {
            editing.end_stroke();
        }
    }

    /// Escape drops the box being marked. False when there was none.
    pub(super) fn hands_escape(&mut self) -> bool {
        self.caves.hands.corners.take().is_some()
    }

    /// The tools' presses and drags over the view; a right click does the other of digging
    /// and filling with Blocks.
    pub(super) fn hands_input(&mut self, camera: &Camera, rect: egui::Rect, pointer: &super::pick::Pointer) {
        let tool = self.brush.tool;
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        let hands = &mut self.caves.hands;
        let ray = pointer.at.map(|at| {
            let shown = crate::editor::view::Shown { camera, rect };
            shown.ray(at).to_array().map(f64::from)
        });
        let from = camera.at.to_array().map(f64::from);
        let terrain = editing.terrain().clone();
        let hit = ray.and_then(|way| Some((terrain.cave_hit(from, way, REACH_FT)?, way)));
        self.caves.aimed = hit
            .as_ref()
            .map(|(hit, _)| hit.clone())
            .filter(|_| pointer.hovered);

        if !pointer.down
            && let Some(drag) = hands.drag.take()
        {
            editing.end_stroke();
            if let Some(why) = drag.problem {
                self.caves.refuse(why);
            }
            return;
        }
        let pressed = pointer.pressed;
        let Some((hit, way)) = hit else {
            hands.shown = None;
            if pressed || pointer.back {
                self.caves.refuse(AIM);
            }
            return;
        };
        if pointer.back && tool == Tool::Blocks {
            let op = hands.block(&hit, !hands.fills);
            self.do_cave(&op);
            return;
        }
        if tool == Tool::Sculpt && hands.tip == Tip::Box {
            if pressed {
                match &mut hands.corners {
                    Some(c) if c.b.is_none() && c.net == hit.net => c.b = Some(hit.rock),
                    corners => {
                        *corners = Some(Corners {
                            net: hit.net,
                            a: hit.rock,
                            b: None,
                        });
                    }
                }
            }
            return;
        }
        if pressed && matches!(tool, Tool::Blocks | Tool::Stamp) {
            let op = hands.op(tool, &hit, way, None);
            hands.shown = None;
            self.do_cave(&op);
            return;
        }
        if pressed {
            hands.drag = Some(Drag::new(&hit, way));
            hands.shown = None;
            self.caves.say("");
        }
        let hands = &mut self.caves.hands;
        if let Some(mut drag) = hands.drag.take() {
            if hit.net == drag.net && drag.works(hit.at, hands.radius()) {
                let op = hands.op(tool, &hit, way, Some(&drag));
                drag.last = Some(hit.at);
                drag.problem = editing.cave_op(&op).err();
            }
            hands.drag = Some(drag);
            return;
        }
        // What smoothing or a stamp would change here, worked out as the aim moves on.
        if matches!(tool, Tool::SmoothRock | Tool::Stamp) && pointer.hovered {
            let aimed = (hands.op(tool, &hit, way, None), terrain.caves_version());
            if hands.shown.as_ref().is_none_or(|(for_, ..)| *for_ != aimed) {
                let (lines, problem) = match editing.cave_preview(&aimed.0) {
                    Ok(preview) => (Outlines::from(&preview), None),
                    Err(why) => (Outlines::default(), Some(why)),
                };
                hands.shown = Some((aimed, lines, problem));
            }
        } else {
            hands.shown = None;
        }
    }

    /// Outlines over the view what the tool would work where it's aimed.
    pub(super) fn draw_hands(&self, painter: &egui::Painter, view: &Seen) {
        let hands = &self.caves.hands;
        let colour = if hands.fills { FILLS } else { OPENS };
        let draw = |lines: &[Vec<Place>], colour| {
            for line in lines {
                path(painter, view, line, Stroke::new(1.5, colour));
            }
        };
        let tool = self.brush.tool;
        if let (Tool::Sculpt, Some(corners)) = (tool, &hands.corners) {
            let one = Corners {
                b: Some(corners.a),
                ..corners.clone()
            };
            draw(
                &box_lines(corners.span().or(one.span()).expect("both ends")),
                colour,
            );
        }
        if let Some((_, lines, _)) = &hands.shown {
            for (lines, colour) in [(&lines.opened, OPENS), (&lines.filled, FILLS)] {
                for line in lines {
                    path(painter, view, line, Stroke::new(1.5, colour));
                }
            }
        }
        let Some(hit) = &self.caves.aimed else { return };
        match tool {
            Tool::Sculpt if hands.tip != Tip::Box => {
                draw(&tip_lines(hands.tip, hit.at, hands.radius()), colour)
            }
            Tool::SmoothRock | Tool::FlattenRock => {
                let axis = (0..3).find(|&k| hit.out[k] != 0).unwrap_or(1);
                draw(&[ring(hit.at, hands.radius(), axis)], FACE);
            }
            _ => path(painter, view, &face_lines(hit), Stroke::new(2.5, FACE)),
        }
    }
}

#[cfg(test)]
mod tests;
