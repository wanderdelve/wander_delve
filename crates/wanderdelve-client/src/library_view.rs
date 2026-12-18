//! The Library window (J), what you've read by zone with each set's progress, read again in the
//! reading window; and the Inspect window, what another player near you wears, as /inspect asks.

use egui::RichText;
use wanderdelve_protocol::messages::{ClientMessage, LibraryFromClient};

use crate::items::{EQUIPMENT_SLOTS, slot_name};
use crate::items_view::slot_cell;
use crate::library::{self, Library};
use crate::objects::Objects;
use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// The windows' state between frames.
#[derive(Debug, Default)]
pub struct LibraryWindows {
    pub library_open: bool,
}

/// What the Library window asks of play besides messages.
#[derive(Debug, Default, PartialEq)]
pub struct Asked {
    pub send: Vec<ClientMessage>,
    /// Open the Secrets found window.
    pub secrets: bool,
}

impl LibraryWindows {
    /// Opens or closes the Library, asking for it as it opens.
    pub fn toggle(&mut self) -> Vec<ClientMessage> {
        self.library_open = !self.library_open;
        if self.library_open {
            vec![ClientMessage::Library(LibraryFromClient {})]
        } else {
            Vec::new()
        }
    }

    /// Draws the Library while it's open and the Inspect window while you've inspected someone.
    /// A readable picked opens in `objects`' reading window. `level` is yours, for tooltips.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &mut Library,
        objects: &mut Objects,
        level: i64,
    ) -> Asked {
        let mut asked = Asked::default();
        if self.library_open {
            let mut open = true;
            egui::Window::new("Library")
                .open(&mut open)
                .default_size([380.0, 420.0])
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| {
                    if ui.button("Secrets found").clicked() {
                        asked.secrets = true;
                    }
                    let Some(lib) = &library.library else {
                        ui.label(theme::muted("Asking…"));
                        return;
                    };
                    if lib.readables.is_empty() {
                        ui.label(theme::muted("You haven't read anything worth keeping yet."));
                        return;
                    }
                    for set in &lib.sets {
                        ui.label(theme::muted(format!("{}: {} of {}", set.name, set.read, set.of)));
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (zone, list) in library::by_zone(&lib.readables) {
                            ui.label(RichText::new(&zone).strong().color(theme::ACCENT));
                            for e in list {
                                if ui.link(library::entry_name(e)).clicked() {
                                    objects.reading = Some(library::to_read(e));
                                    objects.page = 0;
                                }
                            }
                            ui.add_space(6.0);
                        }
                    });
                });
            self.library_open = open;
        }
        if let Some(i) = library.inspected.clone() {
            let mut open = true;
            egui::Window::new(format!("Inspect {}", i.name))
                .id(egui::Id::unique("inspect window"))
                .open(&mut open)
                .resizable(false)
                .on_phone(ctx, Side::Middle)
                .show(ctx, |ui| {
                    ui.label(RichText::new(&i.name).strong().size(16.0));
                    ui.label(theme::muted(library::inspected_line(&i)));
                    ui.add_space(4.0);
                    egui::Grid::new("inspected gear").num_columns(2).show(ui, |ui| {
                        for slot in EQUIPMENT_SLOTS {
                            let item = i.items.iter().find(|it| it.at == slot);
                            slot_cell(ui, slot, item, false, level);
                            ui.label(match item {
                                Some(it) => {
                                    RichText::new(&it.name).color(crate::items::quality_color(&it.quality))
                                }
                                None => theme::muted(slot_name(slot)),
                            });
                            ui.end_row();
                        }
                    });
                });
            if !open {
                library.inspected = None;
            }
        }
        asked
    }
}
