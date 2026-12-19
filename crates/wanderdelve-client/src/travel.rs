//! The list a Linkstone opens: where it goes, each with what's there, and why you can't go when you
//! can't. Picking one takes you there. It closes as you go, or as you walk away from the stone.

use egui::RichText;
use wanderdelve_protocol::messages::{ClientMessage, LinkstoneFromServer, ServerMessage, TravelFromClient};
use wanderdelve_world::linkstones::Linkstone;

use crate::phone_windows::{OnPhone, Side};
use crate::theme;

/// What a Linkstone's key starts with, before its name.
const PREFIX: &str = "linkstone:";
/// How near a Linkstone's middle you have to stand to use it, in feet: the server lets you a little
/// farther.
pub const REACH_FT: f64 = 15.0;

/// The key the server knows a Linkstone by.
pub fn key_of(stone: &Linkstone) -> String {
    format!("{PREFIX}{}", stone.name)
}

/// The list that's open, if one is.
#[derive(Debug, Default)]
pub struct Travel {
    pub open: Option<LinkstoneFromServer>,
}

impl Travel {
    /// Takes in what the server said.
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::Linkstone(m) => self.open = Some(m.clone()),
            ServerMessage::Teleport(_) | ServerMessage::Welcome(_) => self.open = None,
            _ => {}
        }
    }

    /// Closes the list once you, at `you`, are out of reach of its stone, one of `stones`.
    pub fn keep_by(&mut self, stones: &[Linkstone], you: [f64; 3]) {
        let near = |s: &Linkstone| (s.at[0] - you[0]).hypot(s.at[2] - you[2]) <= REACH_FT;
        self.open
            .take_if(|m| !stones.iter().any(|s| key_of(s) == m.key && near(s)));
    }

    /// Shows the list, giving what to send when you pick from it.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<ClientMessage> {
        let list = self.open.as_ref()?;
        let (mut open, mut to) = (true, None);
        egui::Window::new("Travel")
            .open(&mut open)
            .resizable(false)
            .default_width(300.0)
            .on_phone(ctx, Side::Middle)
            .show(ctx, |ui| {
                if !list.why.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &list.why);
                }
                if list.places.is_empty() {
                    ui.label(theme::muted("No available destinations"));
                }
                for place in &list.places {
                    let name = RichText::new(&place.name).color(theme::ACCENT);
                    let button = egui::Button::new(name);
                    if ui.add_enabled(place.why.is_empty(), button).clicked() {
                        to = Some(place.key.clone());
                    }
                    if !place.about.is_empty() {
                        ui.label(theme::muted(&place.about));
                    }
                    if !place.why.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &place.why);
                    }
                    ui.add_space(4.0);
                }
            });
        let from = list.key.clone();
        if !open {
            self.open = None;
        }
        to.map(|to| ClientMessage::Travel(TravelFromClient { from, to }))
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use wanderdelve_protocol::messages::LinkPlace;

    use super::*;

    fn list(places: &[(&str, &str, &str)], why: &str) -> ServerMessage {
        let place = |(name, about, why): &(&str, &str, &str)| LinkPlace {
            key: format!("linkstone:{name}"),
            name: name.to_string(),
            about: about.to_string(),
            why: why.to_string(),
        };
        ServerMessage::Linkstone(LinkstoneFromServer {
            key: "linkstone:town".into(),
            places: places.iter().map(place).collect(),
            why: why.into(),
        })
    }

    type Shown = (Travel, Option<ClientMessage>);

    fn shown(message: &ServerMessage) -> Harness<'static, Shown> {
        let mut travel = Travel::default();
        travel.hear(message);
        let mut h = Harness::new_ui_state(
            |ui, (travel, sent): &mut Shown| {
                crate::theme::install(ui.ctx());
                if let Some(m) = travel.show(ui.ctx()) {
                    *sent = Some(m);
                }
            },
            (travel, None),
        );
        h.run();
        h
    }

    #[test]
    fn the_list_says_where_a_stone_goes_and_why_not_and_picking_one_asks_to_go() {
        let low = "You need to be level 5 to enter The Crypt.";
        let places = [
            ("The Cellar", "Levels 1 to 3, solo", ""),
            ("The Crypt", "Level 5, solo", low),
        ];
        let mut h = shown(&list(&places, ""));
        h.get_by_label("Levels 1 to 3, solo");
        h.get_by_label(low);
        assert!(h.get_by_label("The Crypt").accesskit_node().is_disabled());
        h.get_by_label("The Cellar").click();
        h.run();
        assert_eq!(
            h.state().1,
            Some(ClientMessage::Travel(TravelFromClient {
                from: "linkstone:town".into(),
                to: "linkstone:The Cellar".into(),
            }))
        );
    }

    #[test]
    fn a_stone_that_goes_nowhere_says_so_in_the_same_list() {
        let h = shown(&list(&[], ""));
        h.get_by_label("No available destinations");
        let h = shown(&list(
            &[("The Hill", "", "")],
            "You can't travel while you're in combat.",
        ));
        h.get_by_label("You can't travel while you're in combat.");
    }

    #[test]
    fn the_list_closes_as_you_walk_away() {
        let mut package = wanderdelve_source::testing::dungeon_world();
        let town = serde_json::json!({"id": "town", "name": "town", "at": [40, 10, 40]});
        let land = package.lands.get_mut("main").unwrap();
        land.records
            .insert("linkstones", "town", town.as_object().unwrap().clone())
            .unwrap();
        let (_dir, _, set) = wanderdelve_source::testing::set_with(&mut package);
        let source = wanderdelve_world::source::Source::package(set, &package.manifest.slug).unwrap();
        let stones = crate::linkstones::here(&source, "main", None);
        let mut travel = Travel::default();
        travel.hear(&list(&[], ""));
        travel.keep_by(&stones, [40.0, 10.0, 50.0]);
        assert!(travel.open.is_some());
        travel.keep_by(&stones, [40.0, 10.0, 60.0]);
        assert!(travel.open.is_none());
    }
}
