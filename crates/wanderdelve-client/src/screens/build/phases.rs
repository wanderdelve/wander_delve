//! A boss's phases and intermissions, each a form of its own in a list: what starts it, and for an
//! intermission what ends it and how often it comes again, how long it lasts at least, the
//! ability it starts with, its tactics, and the spot of its placement it fights from.

use super::{Obj, Value, json};
use crate::form::{self, Field, Opts, check, group, list, multi, number, opts, select, text, whole};

/// The triggers that start or end one: whichever comes first.
fn triggers() -> Vec<Field> {
    vec![
        number("healthBelow").min(1.).max(99.).label("Health below %"),
        number("fightSeconds").min(0.1).label("Seconds into the fight"),
        number("phaseSeconds").min(0.1).label("Seconds into the phase"),
        check("addsDead").label("Its adds are dead"),
    ]
}

/// How it picks its abilities while it lasts: a kind, and the abilities in order.
fn tactics(abilities: Opts) -> Field {
    group("tactics", move || {
        let abilities = abilities.clone();
        vec![
            select("type", opts(&["random", "priority", "rotation"])),
            list(
                "abilities",
                "ability",
                move || vec![select("id", abilities.clone())],
                |_| Some(Obj::new()),
            )
            .ordered()
            .list_read_write(
                |v| {
                    v.and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|id| json!({"id": id}).as_object().cloned().unwrap_or_default())
                        .collect()
                },
                |rows| json!(rows.iter().filter_map(|r| r.get("id")).collect::<Vec<_>>()),
            ),
        ]
    })
    .collapsed()
}

/// A phase's fields, or with `intermission` an intermission's, picking from `abilities`.
pub(super) fn fields(abilities: Opts, intermission: bool) -> Vec<Field> {
    let mut out = vec![text("name"), group("starts", triggers)];
    if intermission {
        out.push(group("ends", triggers));
        out.push(number("every").min(1.).label("Comes again after seconds"));
        out.push(select("leave", abilities.clone()).none("None").label("Ends with"));
    }
    out.extend([
        number("minSeconds").min(0.).label("Lasts at least seconds"),
        select("enter", abilities.clone())
            .none("None")
            .label("Starts with"),
        tactics(abilities),
        text("spot").hint("one of its placement's spots, which it fights from"),
        check("away").label("Out of reach at its spot"),
        number("untouchable")
            .min(0.1)
            .label("Untouchable for seconds as it starts"),
    ]);
    out
}

/// Draws a creature's phases and intermissions, picking from `abilities`.
pub(super) fn draw(ui: &mut egui::Ui, v: &mut Value, abilities: Opts) {
    let (main, breaks) = (abilities.clone(), abilities);
    let fields = [
        list(
            "phases",
            "phase",
            move || fields(main.clone(), false),
            |_| new_one(),
        )
        .ordered(),
        list(
            "intermissions",
            "intermission",
            move || fields(breaks.clone(), true),
            |_| new_one(),
        ),
    ];
    if let Some(o) = v.as_object_mut() {
        form::draw(ui, ui.scope_id().with("phases"), &fields, o);
    }
}

/// A layer's fields, picking from `abilities`: its name and levels, the abilities it adds and
/// puts first in tactics, and its phases, each put before one of the creature's if it names one,
/// and intermissions.
pub(super) fn layer_fields(abilities: Opts) -> Vec<Field> {
    let (main, breaks, own) = (abilities.clone(), abilities.clone(), abilities);
    vec![
        text("name"),
        whole("minLevel").min(1.).label("From level"),
        whole("maxLevel").min(1.).label("To level"),
        multi("abilities", own.clone()).label("Adds abilities"),
        multi("tactics", own).label("Puts first in tactics"),
        list(
            "phases",
            "phase",
            move || {
                let mut f = fields(main.clone(), false);
                f.push(text("before").hint("the name of the creature's phase it comes before"));
                f
            },
            |_| new_one(),
        )
        .ordered(),
        list(
            "intermissions",
            "intermission",
            move || fields(breaks.clone(), true),
            |_| new_one(),
        ),
    ]
}

/// Draws a creature's layers, picking from `abilities`.
pub(super) fn draw_layers(ui: &mut egui::Ui, v: &mut Value, abilities: Opts) {
    let fields = [list(
        "layers",
        "layer",
        move || layer_fields(abilities.clone()),
        |_| json!({"name": "layer", "minLevel": 20}).as_object().cloned(),
    )
    .ordered()];
    if let Some(o) = v.as_object_mut() {
        form::draw(ui, ui.scope_id().with("layers"), &fields, o);
    }
}

/// A new one, which starts when its health is under half.
fn new_one() -> Option<Obj> {
    json!({"starts": {"healthBelow": 50}}).as_object().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_has_its_levels_abilities_and_phases_and_its_phases_what_they_come_before() {
        let layer = layer_fields(opts(&["bite"]));
        let keys: Vec<&str> = layer.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "name",
                "minLevel",
                "maxLevel",
                "abilities",
                "tactics",
                "phases",
                "intermissions"
            ]
        );
    }

    #[test]
    fn an_intermission_has_what_ends_it_and_a_phase_does_not() {
        let keys = |f: Vec<Field>| f.iter().map(|f| f.key.clone()).collect::<Vec<_>>();
        let phase = keys(fields(opts(&["bite"]), false));
        let intermission = keys(fields(opts(&["bite"]), true));
        assert!(!phase.contains(&"ends".to_string()) && !phase.contains(&"every".to_string()));
        assert!(intermission.contains(&"ends".to_string()) && intermission.contains(&"every".to_string()));
        assert!(intermission.contains(&"leave".to_string()) && !phase.contains(&"leave".to_string()));
        for k in [
            "starts",
            "minSeconds",
            "enter",
            "tactics",
            "spot",
            "away",
            "untouchable",
        ] {
            assert!(phase.contains(&k.to_string()), "{k}");
        }
        assert_eq!(new_one().unwrap()["starts"]["healthBelow"], 50);
    }

    #[test]
    fn a_phase_s_health_share_is_edited_and_an_intermission_is_added() {
        use egui_kittest::{Harness, kittest::Queryable};
        let v = json!({"phases": [{"starts": {"healthBelow": 50}}]});
        let mut h = Harness::builder()
            .with_size(egui::vec2(700., 2400.))
            .build_ui_state(
                |ui, v: &mut Value| {
                    crate::theme::install(ui.ctx());
                    draw(ui, v, opts(&["bite", "howl"]));
                },
                v,
            );
        h.get_by_label("Health below %").click();
        h.run();
        h.get_by_label("Health below %").type_text("0");
        h.run();
        h.key_press(egui::Key::Tab);
        h.run();
        assert_eq!(
            h.state()["phases"][0]["starts"]["healthBelow"],
            json!(99),
            "500 is held to a share under 100"
        );
        h.get_by_label("Add intermission").click();
        h.run();
        assert_eq!(
            h.state()["intermissions"],
            json!([{"starts": {"healthBelow": 50}}])
        );
    }
}
