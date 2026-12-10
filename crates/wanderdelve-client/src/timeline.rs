//! What's seen when an ability's used, in order, a port of the old client's
//! `abilities/timeline.js`: a pure list of events worked out from how the ability looks and how
//! far off its target is. The server decides what an ability does; this is only how it looks.
//! Clips, lunges and pauses wait for bodies to be drawn, and sounds for audio.

use egui::Color32;

use crate::looks::{AbilityLook, Visual, school_colors};

/// How far into its swing a melee hit lands, how far off a melee target stands, and how long the
/// scene carries on after the last thing happens.
const MELEE_STRIKE_S: f64 = 0.3;
pub const MELEE_FT: f64 = 5.0;
const AFTER_S: f64 = 1.2;

/// Who a visual plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    Caster,
    Target,
    Ground,
}

impl On {
    fn of(name: &str) -> Option<On> {
        Some(match name {
            "caster" => On::Caster,
            "target" => On::Target,
            "ground" => On::Ground,
            _ => return None,
        })
    }
}

/// Something seen when an ability's used.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A stock visual on someone or the ground, lasting `duration` seconds where it's set (the
    /// cast's or channel's own when it's held by it), else as long as its stock one.
    Visual {
        on: On,
        colors: [Color32; 2],
        scale: f64,
        duration: Option<f64>,
        visual: Visual,
    },
    /// What's thrown, flying from the caster to the target till `until`, with its trails.
    Projectile {
        colors: [Color32; 2],
        scale: f64,
        until: f64,
        visual: Visual,
        trails: Vec<(Visual, [Color32; 2])>,
    },
    /// What an area effect covers, around the caster, the target or the ground.
    Area {
        radius: f64,
        cone: Option<f64>,
        around: String,
        colors: [Color32; 2],
    },
    /// The camera of whoever used it shaking, by `strength` feet.
    Shake { strength: f64 },
    /// A stock sound from someone or the ground, `delay` seconds on. One that loops plays over
    /// and over, and one held by the cast or channel fades as it ends.
    Sound {
        sound: crate::sounds::Sound,
        on: On,
        delay: f64,
        looped: bool,
        held: bool,
    },
}

/// An event and when it happens, in seconds from when the ability's used.
#[derive(Debug, Clone, PartialEq)]
pub struct Timed {
    pub at: f64,
    pub event: Event,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    pub events: Vec<Timed>,
    pub duration: f64,
    pub cast_ends: f64,
}

/// The nearest swing a body has for an ability's `animation`: an attack, a big attack, or none
/// that swings.
fn swing_of(a: &AbilityLook) -> Option<&'static str> {
    match a.animation.as_str() {
        "attack" | "offhandAttack" | "dualAttack" | "stab" | "kick" | "spinningKick" | "punch" => {
            Some("attack")
        }
        "bigAttack" | "spinningAttack" | "shieldBash" | "groundSlam" => Some("bigAttack"),
        "" if a.melee() => Some("attack"),
        _ => None,
    }
}

/// Where a visual goes if it doesn't say: impacts on the target, the rest on the caster.
fn default_on(when: &str, a: &AbilityLook) -> On {
    if when != "impact" {
        return On::Caster;
    }
    match a.target.as_str() {
        "ground" => On::Ground,
        "self" | "none" => On::Caster,
        _ => On::Target,
    }
}

fn targets_one(a: &AbilityLook) -> bool {
    matches!(a.target.as_str(), "enemy" | "ally" | "any")
}

/// What's seen as `a` is used on a target `distance` feet off.
pub fn timeline(a: &AbilityLook, distance: f64) -> Timeline {
    let school = if a.school.is_empty() {
        a.schools.first().map_or("", String::as_str)
    } else {
        a.school.as_str()
    };
    let school = school_colors(school);
    let colors_of = |v: &Visual| match v.colors.as_slice() {
        [main, trim] => [crate::looks::color(main), crate::looks::color(trim)],
        _ => school,
    };
    let channel = a.channel.as_ref().filter(|c| c.duration > 0.0);
    let ticks = channel.map_or(0, |c| c.ticks.max(1));
    let launch = a.cast_time.max(0.0);
    let melee = a.melee();
    let strike = if melee { launch + MELEE_STRIKE_S } else { launch };
    let flight = if a.speed > 0.0 { distance / a.speed } else { 0.0 };
    let impact = strike + flight;
    let end = channel.map_or(impact, |c| launch + c.duration);
    let cast_ends = if channel.is_some() { end } else { launch };
    let tick_times = || -> Vec<f64> {
        channel.map_or(Vec::new(), |c| {
            (0..ticks)
                .map(|n| launch + (n + 1) as f64 * c.duration / ticks as f64)
                .collect()
        })
    };
    let times = |when: &str| -> Vec<f64> {
        match when {
            "cast" => vec![0.0],
            "launch" => vec![launch],
            "flight" => vec![],
            "channel" => tick_times(),
            _ if channel.is_some() => tick_times(),
            _ => vec![impact],
        }
    };

    let mut events = Vec::new();
    let swing = if channel.is_none() && melee {
        swing_of(a)
    } else {
        None
    };
    let shake = a
        .shake
        .unwrap_or(if swing == Some("bigAttack") { 0.1 } else { 0.0 });
    if shake > 0.0 {
        events.push(Timed {
            at: impact,
            event: Event::Shake { strength: shake },
        });
    }
    // A weapon swing leaves a trail, unless the ability says how its own should look.
    if swing.is_some() && !a.visuals.iter().any(|v| v.effect == "ribbon") {
        events.push(Timed {
            at: launch,
            event: Event::Visual {
                on: On::Caster,
                colors: school,
                scale: 1.0,
                duration: None,
                visual: Visual {
                    effect: "ribbon".into(),
                    ..Default::default()
                },
            },
        });
    }
    let thrown =
        |v: &Visual| a.speed > 0.0 && v.when == "launch" && matches!(v.effect.as_str(), "bolt" | "arrow");
    for v in a.visuals.iter().filter(|v| !thrown(v)) {
        for at in times(&v.when) {
            let duration = match &v.duration {
                serde_json::Value::String(s) if s == "cast" => Some((cast_ends - at).max(0.0)),
                d => d.as_f64(),
            };
            events.push(Timed {
                at,
                event: Event::Visual {
                    on: v
                        .on
                        .as_deref()
                        .and_then(On::of)
                        .unwrap_or_else(|| default_on(&v.when, a)),
                    colors: colors_of(v),
                    scale: v.scale.unwrap_or(1.0),
                    duration,
                    visual: v.clone(),
                },
            });
        }
    }
    if a.speed > 0.0 && targets_one(a) {
        let own = a.visuals.iter().find(|v| thrown(v));
        let visual = own.cloned().unwrap_or(Visual {
            effect: "bolt".into(),
            ..Default::default()
        });
        events.push(Timed {
            at: launch,
            event: Event::Projectile {
                colors: own.map_or(school, &colors_of),
                scale: own.and_then(|v| v.scale).unwrap_or(1.0),
                until: impact,
                visual,
                trails: a
                    .visuals
                    .iter()
                    .filter(|v| v.when == "flight")
                    .map(|v| (v.clone(), colors_of(v)))
                    .collect(),
            },
        });
    }
    // A cast's sounds, and one that loops, last only as long as the cast or channel: a windup gives
    // way to the release however long the cast turns out. An instant's play out. A sound with a
    // condition waits for the client to judge it.
    let casts = a.cast_time > 0.0 || channel.is_some();
    for s in a.sounds.iter().filter(|s| !s.conditional()) {
        // One that loops starts once, a channel's as it begins.
        let at = match (s.looped, s.when.as_str()) {
            (true, "channel") if channel.is_some() => vec![launch],
            (true, "channel") => vec![],
            (true, when) => times(when).into_iter().take(1).collect(),
            (false, when) => times(when),
        };
        for at in at {
            events.push(Timed {
                at,
                event: Event::Sound {
                    sound: s.sound.clone(),
                    on: s
                        .on
                        .as_deref()
                        .and_then(On::of)
                        .unwrap_or_else(|| default_on(&s.when, a)),
                    delay: s.delay.max(0.0),
                    looped: s.looped,
                    held: casts && (s.when == "cast" || s.looped),
                },
            });
        }
    }
    for effect in &a.effects {
        if !matches!(effect.affects.as_str(), "enemies" | "allies") || effect.radius <= 0.0 {
            continue;
        }
        // An area lands as the ability's let go, on each tick of a channel.
        let beats = if channel.is_some() {
            tick_times()
        } else {
            vec![strike]
        };
        for at in beats {
            events.push(Timed {
                at,
                event: Event::Area {
                    radius: effect.radius,
                    cone: effect.cone,
                    around: effect.around.clone().unwrap_or_else(|| "self".into()),
                    colors: school,
                },
            });
        }
    }
    events.sort_by(|x, y| x.at.total_cmp(&y.at));
    let last = events
        .iter()
        .map(|e| match &e.event {
            Event::Projectile { until, .. } => e.at.max(*until),
            _ => e.at,
        })
        .fold(end, f64::max);
    Timeline {
        events,
        duration: last + AFTER_S,
        cast_ends,
    }
}
