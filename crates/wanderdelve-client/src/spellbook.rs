//! The spellbook: a window of every ability you know, Attack first, each a tile like a slot's with
//! its name and level beside it, for reading their tooltips and dragging them onto your bars. Its
//! other page, Interface actions, has the system actions, such as opening your bags, to put on
//! bars the same way. On a phone you tap one to choose it, then a slot beside a register, and a
//! page of Items has what you carry that you can use.

use egui::{Color32, CornerRadius, FontId, Sense, Stroke, StrokeKind, vec2};

use crate::hud::{Book, initials};
use crate::phone_windows::{OnPhone, Side};
use crate::scene::Scene;

/// An ability as the spellbook lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub letters: String,
    /// The icon it shows in place of its letters, if any: an item's.
    pub icon: String,
    pub tint: crate::icons::Tint,
    /// The level it's learned at, 0 for Attack.
    pub level: i64,
}

/// What you know, as the spellbook lists it: Attack, then your class's abilities and your
/// origin's, in the order your level reached them.
pub fn entries(scene: &Scene, book: &Book) -> Vec<Entry> {
    let Some(you) = scene.you.as_ref() else {
        return Vec::new();
    };
    let known = book
        .class(&you.class)
        .map(|c| crate::bars::known(c, you.level, &scene.build, scene.learned.as_ref()))
        .unwrap_or_default();
    std::iter::once(crate::bars::ATTACK)
        .chain(known)
        .map(|id| {
            let (name, _) = book.ability(&you.class, id);
            let level = book
                .class(&you.class)
                .and_then(|c| c.ability(id))
                .map_or(0, |a| a.level);
            let (icon, tint) = book.icon(&you.class, id);
            Entry {
                id: id.to_string(),
                letters: initials(&name),
                icon,
                tint,
                name,
                level,
            }
        })
        .collect()
}

/// The Interface actions page: the system actions.
pub fn interface_actions() -> Vec<Entry> {
    crate::system_actions::ACTIONS
        .iter()
        .map(|(id, name, _, _)| Entry {
            id: id.to_string(),
            name: name.to_string(),
            letters: initials(name),
            icon: String::new(),
            tint: Color32::WHITE.into(),
            level: 0,
        })
        .collect()
}

/// What else a phone's abilities list, to put on its registers: each thing you carry that has a
/// use, once.
pub fn carried(inventory: &crate::items::Inventory) -> Vec<Entry> {
    let mut seen = std::collections::BTreeSet::new();
    inventory
        .items
        .iter()
        .filter(|(at, item)| at.starts_with("bag:") && !item.r#use.is_empty())
        .filter(|(_, item)| seen.insert(item.r#use.clone()))
        .map(|(_, item)| Entry {
            id: item.r#use.clone(),
            name: item.name.clone(),
            letters: initials(&item.name),
            icon: item.icon.clone(),
            tint: crate::items::icon_tint(item),
            level: 0,
        })
        .collect()
}

const TILE_PX: f32 = 40.0;
/// What's chosen to put on a slot is ringed in this.
const CHOSEN: Color32 = Color32::from_rgb(224, 164, 58);

/// The spellbook window, and the ability under the pointer in it, for its tooltip.
#[derive(Debug, Clone, Default)]
pub struct Spellbook {
    pub open: bool,
    pub hovered: Option<String>,
    /// The ability you started dragging out of it this frame, to put on a slot.
    pub picked: Option<String>,
    /// On a phone, what you've tapped to put on the next slot you tap.
    pub chosen: Option<String>,
    /// The page it shows.
    pub page: Page,
    /// On a phone, whether the registers show their shifted bars to arrange.
    pub shifted: bool,
}

/// A page of the spellbook.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Abilities,
    /// On a phone, what you carry that has a use, to put on its registers.
    Items,
    Interface,
}

impl Spellbook {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.chosen = None;
    }

    /// Shows it, if it's open. On a phone, with what you carry in `phone`, the abilities list that
    /// too, and a tap chooses one.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        scene: &Scene,
        book: &Book,
        phone: Option<&crate::items::Inventory>,
    ) {
        self.hovered = None;
        if !self.open {
            self.chosen = None;
            return;
        }
        if phone.is_none() && self.page == Page::Items {
            self.page = Page::Abilities;
        }
        let list = match self.page {
            Page::Abilities => entries(scene, book),
            Page::Items => phone.map(carried).unwrap_or_default(),
            Page::Interface => interface_actions(),
        };
        let mut open = true;
        let mut window = egui::Window::new("Spellbook")
            .open(&mut open)
            .default_size([420.0, 360.0]);
        // On a phone it keeps left, clear of the registers' slots, a tile to a row.
        let columns = if phone.is_some() {
            window = window.on_phone(ctx, Side::ByBars);
            1
        } else {
            2
        };
        window.show(ctx, |ui| {
            ui.horizontal(|ui| {
                let abilities = if phone.is_some() { "Abilities" } else { "Spellbook" };
                let mut pages = vec![(Page::Abilities, abilities)];
                if phone.is_some() {
                    pages.push((Page::Items, "Items"));
                }
                // A phone's narrow window has room for a short name only.
                let interface = if phone.is_some() {
                    "Interface"
                } else {
                    "Interface actions"
                };
                pages.push((Page::Interface, interface));
                for (page, name) in pages {
                    if ui.selectable_label(self.page == page, name).clicked() {
                        self.page = page;
                    }
                }
            });
            if phone.is_some() {
                ui.checkbox(&mut self.shifted, "Shifted bars");
            }
            ui.separator();
            if list.is_empty() && self.page == Page::Items {
                ui.label(crate::theme::muted("You carry nothing with a use."));
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Grid::new("spellbook")
                    .num_columns(columns)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for (k, e) in list.iter().enumerate() {
                            let tile = self.tile(ui, e);
                            // A finger held past a tap stops counting as hovering, so on a
                            // phone it's where the held finger is that counts.
                            let under = match phone {
                                None => tile.hovered(),
                                Some(_) => tile.contains_pointer() && crate::phone_windows::held(ctx),
                            };
                            if under {
                                self.hovered = Some(e.id.clone());
                            }
                            if tile.drag_started() {
                                self.picked = Some(e.id.clone());
                            }
                            if phone.is_some() && tile.clicked() {
                                self.chosen = (self.chosen.as_ref() != Some(&e.id)).then(|| e.id.clone());
                            }
                            if k % columns == columns - 1 {
                                ui.end_row();
                            }
                        }
                    });
            });
        });
        self.open = open;
    }

    /// One ability's tile and name, dragged to put it on a slot.
    fn tile(&mut self, ui: &mut egui::Ui, e: &Entry) -> egui::Response {
        // On a phone a finger dragged across one scrolls the list.
        let sense = if crate::phone_windows::on(ui.ctx()) {
            Sense::click()
        } else {
            Sense::click_and_drag()
        };
        ui.horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(vec2(TILE_PX, TILE_PX), sense);
            let chosen = self.chosen.as_ref() == Some(&e.id);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tile for {}", e.name))
            });
            let painter = ui.painter();
            painter.rect_filled(
                rect,
                CornerRadius::same(4),
                Color32::from_rgba_premultiplied(17, 15, 20, 217),
            );
            let font = FontId::proportional(14.0);
            let color = Color32::from_gray(0xee);
            crate::icons::paint_or_letters(painter, rect, &e.icon, e.tint, &e.letters, font, color);
            painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                if chosen {
                    Stroke::new(2.0, CHOSEN)
                } else {
                    Stroke::new(1.0, Color32::from_gray(89))
                },
                StrokeKind::Inside,
            );
            ui.vertical(|ui| {
                ui.set_width(130.0);
                ui.label(&e.name);
                if e.level > 0 {
                    ui.label(crate::theme::muted(format!("Level {}", e.level)));
                }
            });
            response.on_hover_cursor(egui::CursorIcon::Grab)
        })
        .inner
    }
}
