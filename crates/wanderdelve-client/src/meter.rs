//! The combat meter, as the old client's `play/combatMeter.js` has it: how your last few fights
//! went, for checking a few kills by eye. The server only sends fight summaries when it runs its
//! meter, so most of the time there's nothing and the meter never shows.

use std::collections::VecDeque;

use wanderdelve_protocol::messages::{FightSource, FightSummaryFromServer, ServerMessage};

/// How many fights it keeps.
pub const FIGHTS: usize = 5;

/// The fights, newest first, and whether its list is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meter {
    pub fights: VecDeque<FightSummaryFromServer>,
    pub open: bool,
}

impl Meter {
    pub fn hear(&mut self, message: &ServerMessage) {
        if let ServerMessage::FightSummary(m) = message {
            self.fights.push_front(m.clone());
            self.fights.truncate(FIGHTS);
        }
    }

    /// What its toggle says.
    pub fn toggle_text(&self) -> String {
        if self.open {
            "hide meter".into()
        } else {
            format!("meter ({})", self.fights.len())
        }
    }
}

/// A fight summary's lines: the fight, its time, damage dealt and taken with their top sources,
/// health and resources from start to end, and the downtime before it.
pub fn fight_lines(s: &FightSummaryFromServer) -> Vec<String> {
    let n = |v: f64| v.round();
    let against = if s.mobs.is_empty() {
        "nothing".to_string()
    } else {
        s.mobs.join(", ")
    };
    let sources = |list: &[FightSource]| {
        if list.is_empty() {
            String::new()
        } else {
            let each: Vec<String> = list
                .iter()
                .map(|x| format!("{} {}", x.name, n(x.amount)))
                .collect();
            format!(" ({})", each.join(", "))
        }
    };
    let resources: Vec<String> = s
        .resources_start
        .iter()
        .map(|(k, v)| {
            format!(
                "{k} {} to {}",
                n(*v),
                n(s.resources_end.get(k).copied().unwrap_or(0.0))
            )
        })
        .collect();
    let mut lines = vec![
        format!(
            "{against}: {} in {:.1} s",
            if s.why == "killed" { "killed" } else { "reset" },
            s.seconds
        ),
        format!("dealt {}{}", n(s.dealt), sources(&s.dealt_with)),
        format!("taken {}{}", n(s.taken), sources(&s.taken_from)),
        format!(
            "health {} to {} of {}{}",
            n(s.health_start),
            n(s.health_end),
            n(s.max_health),
            if resources.is_empty() {
                String::new()
            } else {
                format!("; {}", resources.join(", "))
            }
        ),
    ];
    if s.downtime > 0.0 {
        lines.push(format!("{:.1} s since the fight before", s.downtime));
    }
    lines
}

/// The meter over the log: a toggle, and the fights' lines while it's open. Nothing with no fights.
pub fn show(ui: &mut egui::Ui, meter: &mut Meter) {
    if meter.fights.is_empty() {
        return;
    }
    if ui.small_button(meter.toggle_text()).clicked() {
        meter.open = !meter.open;
    }
    if meter.open {
        for fight in &meter.fights {
            for line in fight_lines(fight) {
                ui.label(egui::RichText::new(line).size(12.0));
            }
            ui.add_space(4.0);
        }
    }
}
