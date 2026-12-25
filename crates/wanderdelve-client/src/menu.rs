//! The play menu, logging off and Escape, as the old client's `cornerMenu.js`, `leaving.js` and
//! `escape.js` have them.
//!
//! The menu opens from its button in the bottom right corner, or Escape. Its entries are in
//! groups, You, Journey and Company, down its left, and Multiplayer where a Game can be opened to
//! others, with Options…, Key settings and Report a problem… under them; a click on a group shows
//! its entries to its right. Each entry opens a window as its key does, with the key beside it.
//! What play adds, such as that the world's paused, goes under them, and it all scrolls in a window
//! too short for it, with Log off and Leave now always under it. Logging off asks the server, which makes you wait out of combat, standing still, and says when you're done; Stay
//! or Escape calls it off. Leave now goes at once, and a server keeps your character in the world a
//! while. Escape closes the windows that are open, or with none, lets go of your target, or with no
//! target either, opens the menu. A text field that has the keys takes Escape itself.
//! Playing alone, the world's paused while the menu or the full map is open, and leaving the window opens it.
//!
//! On a phone the button is small, over shift right of the stick, and the menu a grid of big tiles
//! in the middle over the dimmed world, the groups and the rest; a tap on a group shows its entries
//! in their place, with Back, and a tap outside closes it. Holding the button shows the
//! quest tracker till you let go.

use egui::RichText;
use wanderdelve_protocol::messages::{
    CancelLogOffFromClient, ClientMessage, LogOffFromClient, ServerMessage,
};

use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// Some of the menu's entries, under a name of their own: what each says, and the action it runs,
/// as its key does. No group's named as one of its entries.
pub struct Group {
    pub name: &'static str,
    pub entries: &'static [(&'static str, &'static str)],
}

/// The menu's groups.
pub const GROUPS: [Group; 3] = [
    Group {
        name: "You",
        entries: &[
            ("Character", "character"),
            ("Bags", "bags"),
            ("Spellbook", "spellbook"),
            ("Talents", "talents"),
            ("Professions", "professions"),
            ("Reputation", "reputation"),
        ],
    },
    Group {
        name: "Journey",
        entries: &[
            ("Quest log", "quests"),
            ("Map", "map"),
            ("Library", "library"),
            ("Secrets found", "secretsFound"),
            ("Dungeons", "dungeons"),
            ("Achievements", "achievements"),
        ],
    },
    Group {
        name: "Company",
        entries: &[("Social", "social")],
    },
];

/// The entries under the groups, which act at once.
pub const ACTS: [(&str, &str); 3] = [
    ("Options…", "options"),
    ("Key settings", "keySettings"),
    ("Report a problem…", "reportProblem"),
];

/// The group for opening a Game to others, where play can.
pub const MULTIPLAYER: &str = "Multiplayer";

/// A phone's groups: chat with the company, and the windows but bags, which the utility register
/// opens.
pub const PHONE_GROUPS: [Group; 3] = [
    Group {
        name: "You",
        entries: &[
            ("Character", "character"),
            ("Abilities", "spellbook"),
            ("Talents", "talents"),
            ("Professions", "professions"),
            ("Reputation", "reputation"),
        ],
    },
    Group {
        name: "Journey",
        entries: &[
            ("Quests", "quests"),
            ("Map", "map"),
            ("Library", "library"),
            ("Secrets found", "secretsFound"),
            ("Dungeons", "dungeons"),
            ("Achievements", "achievements"),
        ],
    },
    Group {
        name: "Company",
        entries: &[("Chat", "chat"), ("Social", "social")],
    },
];

/// A phone's entries under its groups. A phone has no keys to set.
pub const PHONE_ACTS: [(&str, &str); 2] = [("Options", "options"), ("Report a problem", "reportProblem")];

/// A phone's button: how big. It sits over shift, as `touch::Layout` places it.
const PHONE_BUTTON_PX: f32 = 2.0 * crate::touch::MENU_HALF;
/// How long a hold on it is before the tracker shows, in seconds.
const HOLD_SECS: f64 = 0.3;
/// A phone's menu entries: how many to a row, the least each is wide, how tall, and the gap.
const PHONE_COLUMNS: usize = 3;
const PHONE_ENTRY: egui::Vec2 = egui::vec2(110.0, 44.0);
const PHONE_GAP: f32 = 8.0;

/// How wide the groups' column is, and their entries' beside it.
const GROUPS_PX: f32 = 160.0;
const COLUMN_PX: f32 = 300.0;
/// How much of the screen's height its title, Log off and Leave now, and a little room take.
const ROUND_PX: f32 = 112.0;
/// The most its groups, entries and play's own take, which scroll past it.
const MENU_PX: f32 = 420.0;

/// What Escape does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    /// Something that takes Escape itself has it.
    Nothing,
    /// Calls off logging off.
    Stay,
    /// Closes the windows that are open.
    Close,
    /// Lets go of your target.
    Untarget,
    /// Opens the menu, or closes it when it's open.
    Menu,
}

/// What Escape does: nothing while a text field has the keys, calls off logging off, closes the
/// windows, lets go of your target, or opens the menu, the first that applies.
pub fn escape(taken: bool, logging_off: bool, windows: bool, targeting: bool) -> Escape {
    if taken {
        Escape::Nothing
    } else if logging_off {
        Escape::Stay
    } else if windows {
        Escape::Close
    } else if targeting {
        Escape::Untarget
    } else {
        Escape::Menu
    }
}

/// What the countdown shows with `seconds` to go.
pub fn seconds_left(seconds: f64) -> i64 {
    seconds.max(0.0).ceil() as i64
}

#[derive(Debug, Default)]
pub struct Menu {
    pub open: bool,
    /// When logging off ends, in the scene's seconds, while you're logging off.
    pub logging_off: Option<f64>,
    /// You've logged off, or chosen to leave now: play leaves.
    pub leave: bool,
    /// The actions picked from the menu this frame, run as if their keys were pressed.
    picked: Vec<&'static str>,
    /// On a phone, whether the button's held long enough to show the quest tracker.
    pub tracker: bool,
    /// The group whose entries show, by its place in the groups, Multiplayer after them.
    pub group: usize,
    /// On a phone, the group whose entries show in place of the groups.
    pub phone_group: Option<usize>,
}

impl Menu {
    /// Takes in what the server said, at `now` in seconds.
    pub fn hear(&mut self, message: &ServerMessage, now: f64) {
        match message {
            ServerMessage::LoggingOff(m) => self.logging_off = Some(now + m.seconds),
            ServerMessage::LogOffStopped(_) => self.logging_off = None,
            ServerMessage::LoggedOff(_) => {
                self.logging_off = None;
                self.leave = true;
            }
            _ => {}
        }
    }

    /// The actions picked since last asked.
    pub fn take_picked(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.picked)
    }

    /// Draws the menu's button in the bottom right of `screen`, the menu while it's open, and the
    /// countdown while you log off, at `now`, or on a `phone` the phone's button and menu.
    /// `key_of(action)` is the label of its key. `more` draws what play adds to the menu, under
    /// its entries, and `multiplayer`, where play can open its Game to others, the Multiplayer
    /// group's own, which a phone never has. Gives what to send.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        now: f64,
        phone: bool,
        key_of: impl Fn(&str) -> String,
        more: impl FnOnce(&mut egui::Ui),
        multiplayer: Option<impl FnOnce(&mut egui::Ui)>,
    ) -> Vec<ClientMessage> {
        let mut send = Vec::new();
        if phone {
            self.show_phone(ctx, screen, &mut send, more);
        } else {
            self.show_desktop(ctx, screen, &mut send, key_of, more, multiplayer);
        }
        self.countdown(ctx, now, &mut send);
        send
    }

    /// The desktop's button, and its menu in a window.
    fn show_desktop(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        send: &mut Vec<ClientMessage>,
        key_of: impl Fn(&str) -> String,
        more: impl FnOnce(&mut egui::Ui),
        multiplayer: Option<impl FnOnce(&mut egui::Ui)>,
    ) {
        egui::Area::new(egui::Id::unique("menu button"))
            .fixed_pos(screen.right_bottom() + egui::vec2(-70.0, -40.0))
            .show(ctx, |ui| {
                if ui.button("Menu").clicked() {
                    self.open = !self.open;
                }
            });
        if self.open {
            let mut open = true;
            egui::Window::new("Menu")
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    // As tall as it needs at once, so nothing moves as it opens.
                    let most = (screen.height() - ROUND_PX).clamp(60.0, MENU_PX);
                    egui::ScrollArea::vertical()
                        .max_height(most)
                        .min_scrolled_height(most)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let groups = GROUPS.len() + usize::from(multiplayer.is_some());
                            self.group = self.group.min(groups - 1);
                            ui.horizontal_top(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(GROUPS_PX);
                                    let names = GROUPS.iter().map(|g| g.name).chain([MULTIPLAYER]);
                                    for (at, name) in names.take(groups).enumerate() {
                                        let text = RichText::new(name).strong();
                                        if ui.selectable_label(self.group == at, text).clicked() {
                                            self.group = at;
                                        }
                                    }
                                    ui.add_space(8.0);
                                    for (label, action) in ACTS {
                                        self.entry(ui, label, action, &key_of);
                                    }
                                });
                                ui.separator();
                                ui.vertical(|ui| {
                                    ui.set_width(COLUMN_PX);
                                    match GROUPS.get(self.group) {
                                        Some(group) => {
                                            for (label, action) in group.entries {
                                                self.entry(ui, label, action, &key_of);
                                            }
                                        }
                                        None => {
                                            if let Some(multiplayer) = multiplayer {
                                                multiplayer(ui);
                                            }
                                        }
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            more(ui);
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Log off").clicked() {
                            send.push(ClientMessage::LogOff(LogOffFromClient {}));
                            self.open = false;
                        }
                        if ui.button("Leave now").clicked() {
                            self.leave = true;
                        }
                    });
                });
            self.open &= open;
        }
    }

    /// An entry that runs `action`, with its key beside it, and shuts the menu.
    fn entry(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        action: &'static str,
        key_of: &impl Fn(&str) -> String,
    ) {
        ui.horizontal(|ui| {
            if ui.button(label).clicked() {
                self.picked.push(action);
                self.open = false;
            }
            let key = key_of(action);
            if !key.is_empty() {
                ui.label(theme::muted(key));
            }
        });
    }

    /// A phone's button in the bottom left corner, a hold on it showing the tracker, and its menu,
    /// a grid of big entries in the middle over the dimmed world.
    fn show_phone(
        &mut self,
        ctx: &egui::Context,
        screen: egui::Rect,
        send: &mut Vec<ClientMessage>,
        more: impl FnOnce(&mut egui::Ui),
    ) {
        let layout = crate::touch::Layout::in_window(ctx);
        let (middle, size) = (layout.menu, PHONE_BUTTON_PX * layout.scale);
        // Under the windows, as the touch controls are, so one open over it covers it.
        egui::Area::new(egui::Id::unique("phone menu button"))
            .fixed_pos(middle)
            .pivot(egui::Align2::CENTER_CENTER)
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                let sense = egui::Sense::click();
                let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), sense);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "menu"));
                let blue = egui::Color32::from_rgba_unmultiplied(143, 183, 217, 178);
                ui.painter().rect(
                    rect,
                    8.0,
                    egui::Color32::from_black_alpha(140),
                    egui::Stroke::new(1.5, blue),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "menu",
                    egui::FontId::proportional(9.0),
                    theme::TEXT,
                );
                // From the pointer itself, not the button's own state: egui takes a long touch for
                // a context menu's press and hold, and lets go of the button.
                let (down, from, held_for) = ui.input(|i| {
                    let held_for = i.pointer.press_start_time().map(|t| i.time - t);
                    (
                        i.pointer.any_down() || i.any_touches(),
                        i.pointer.press_origin(),
                        held_for,
                    )
                });
                let on_it = down && from.is_some_and(|at| rect.contains(at));
                let held = on_it && held_for.is_some_and(|secs| secs >= HOLD_SECS);
                if on_it && !held {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                // A tap opens or shuts the menu; a hold only shows the tracker.
                if response.clicked() && !self.tracker {
                    self.open = !self.open;
                    self.phone_group = None;
                }
                self.tracker = held || (self.tracker && on_it);
            });
        if !self.open {
            return;
        }
        // The dimmed world behind it, a tap on which shuts it.
        egui::Area::new(egui::Id::unique("phone menu backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(89));
                if response.clicked() {
                    self.open = false;
                    self.phone_group = None;
                }
            });
        let room = crate::phone_windows::room(ctx);
        egui::Area::new(egui::Id::unique("phone menu"))
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(room.center())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::splat(PHONE_GAP);
                let entry = |ui: &mut egui::Ui, label: &str| {
                    let text = RichText::new(label).size(14.0).strong();
                    ui.add(egui::Button::new(text).min_size(PHONE_ENTRY).corner_radius(8.0))
                        .clicked()
                };
                // The entries fit, with the top of play's own under them to show there's more.
                egui::ScrollArea::vertical()
                    .max_height(room.height())
                    .min_scrolled_height(room.height())
                    .show(ui, |ui| {
                        egui::Grid::new("phone menu entries")
                            .spacing(egui::Vec2::splat(PHONE_GAP))
                            .show(ui, |ui| {
                                // A group's entries with Back, or the groups and the rest.
                                let tiles: Vec<(&str, Tap)> = match self.phone_group {
                                    Some(at) => std::iter::once(("‹ Back", Tap::Back))
                                        .chain(
                                            PHONE_GROUPS[at].entries.iter().map(|(l, a)| (*l, Tap::Act(a))),
                                        )
                                        .collect(),
                                    None => (PHONE_GROUPS.iter().enumerate())
                                        .map(|(at, g)| (g.name, Tap::Group(at)))
                                        .chain(PHONE_ACTS.iter().map(|(l, a)| (*l, Tap::Act(a))))
                                        .chain([("Log off", Tap::LogOff), ("Leave now", Tap::Leave)])
                                        .collect(),
                                };
                                for (k, (label, tap)) in tiles.into_iter().enumerate() {
                                    if entry(ui, label) {
                                        match tap {
                                            Tap::Group(at) => self.phone_group = Some(at),
                                            Tap::Back => self.phone_group = None,
                                            Tap::Act(action) => {
                                                self.picked.push(action);
                                                self.open = false;
                                                self.phone_group = None;
                                            }
                                            Tap::LogOff => {
                                                send.push(ClientMessage::LogOff(LogOffFromClient {}));
                                                self.open = false;
                                            }
                                            Tap::Leave => self.leave = true,
                                        }
                                    }
                                    if k % PHONE_COLUMNS == PHONE_COLUMNS - 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                        egui::Frame::popup(ui.style()).show(ui, more);
                    });
            });
    }

    /// While you log off, how long's left, with Stay and Leave now.
    fn countdown(&mut self, ctx: &egui::Context, now: f64, send: &mut Vec<ClientMessage>) {
        if let Some(ends) = self.logging_off {
            egui::Area::new(egui::Id::unique("logging off"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, -120.0])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Logging off in {}", seconds_left(ends - now))).strong(),
                        );
                        ui.horizontal(|ui| {
                            if ui.button("Stay").clicked() {
                                send.push(stay());
                            }
                            if ui.button("Leave now").clicked() {
                                self.leave = true;
                            }
                        });
                    });
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }
}

/// What a phone's menu tile does.
#[derive(Clone, Copy)]
enum Tap {
    Group(usize),
    Back,
    Act(&'static str),
    LogOff,
    Leave,
}

/// While the character has no class, a window in the middle to pick one from `classes`. Gives
/// the one picked.
pub fn pick_a_class(ctx: &egui::Context, classes: &[String]) -> Option<String> {
    if classes.is_empty() {
        return None;
    }
    let mut picked = None;
    egui::Window::new("Pick a class")
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .on_phone(ctx, Side::Middle)
        .show(ctx, |ui| {
            for class in classes {
                if ui.button(class).clicked() {
                    picked = Some(class.clone());
                }
            }
        });
    picked
}

/// Calls off logging off.
pub fn stay() -> ClientMessage {
    ClientMessage::CancelLogOff(CancelLogOffFromClient {})
}
