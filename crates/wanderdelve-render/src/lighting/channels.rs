//! Light channels, as the old client's `lighting/channels.js` gives them. A surface keeps light
//! in CHANNELS channels, and each AREA_FT area of the world says which light settings (palette
//! entry) each channel means there. Each light gets a channel that, in every area it reaches, is
//! free or already means its settings, preferring one that does, so like lights share. The
//! brightest go first. A light with no such channel borrows the one whose lights there look most
//! like it. Lights that had channels last time go first and keep theirs where they still fit, so
//! lights joining don't move the others.

use std::collections::{BTreeMap, HashMap};

/// How many lights with different settings can reach one area.
pub const CHANNELS: usize = 8;
/// How wide an area is, in feet.
pub const AREA_FT: f64 = 32.0;

/// A light, as channels see it: an id, where it is, how far it reaches (its radius, or `reach`
/// where it lights further), how bright, its settings' palette entry (1 and on), and its colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Lit {
    pub id: String,
    pub at: [f64; 3],
    pub radius: f64,
    pub reach: Option<f64>,
    pub strength: f64,
    pub palette: super::palette::Index,
    pub color: [f64; 3],
}

/// Each light's channel, in the order given, whether it borrowed it, and each area's palette
/// entry in each channel (0 for none), by area (ax, az).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Channels {
    pub channel: Vec<usize>,
    pub borrowed: Vec<bool>,
    pub areas: BTreeMap<(i64, i64), [super::palette::Index; CHANNELS]>,
}

/// The areas `light` reaches, and the spot it blends into past it.
pub(super) fn areas_of(light: &Lit) -> Vec<(i64, i64)> {
    let [x, _, z] = light.at;
    let reach = light.reach.unwrap_or(light.radius) + 4.0;
    let mut out = Vec::new();
    for az in ((z - reach) / AREA_FT).floor() as i64..=((z + reach) / AREA_FT).floor() as i64 {
        for ax in ((x - reach) / AREA_FT).floor() as i64..=((x + reach) / AREA_FT).floor() as i64 {
            let dx = (ax as f64 * AREA_FT - x)
                .max(0.0)
                .max(x - (ax + 1) as f64 * AREA_FT);
            let dz = (az as f64 * AREA_FT - z)
                .max(0.0)
                .max(z - (az + 1) as f64 * AREA_FT);
            if dx.hypot(dz) < reach {
                out.push((ax, az));
            }
        }
    }
    out
}

/// Gives `lights` channels, those in `before` (light id to the channel it had) first.
/// `color_of` gives a palette entry's colour.
pub fn assign_channels(
    lights: &[Lit],
    color_of: &dyn Fn(super::palette::Index) -> Option<[f64; 3]>,
    before: &HashMap<String, usize>,
) -> Channels {
    let mut out = Channels {
        channel: vec![0; lights.len()],
        borrowed: vec![false; lights.len()],
        areas: BTreeMap::new(),
    };
    let had = |l: &Lit| before.get(&l.id).copied();
    let mut order: Vec<usize> = (0..lights.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&lights[a], &lights[b]);
        had(b)
            .is_some()
            .cmp(&had(a).is_some())
            .then((b.strength * b.radius).total_cmp(&(a.strength * a.radius)))
    });
    for k in order {
        let light = &lights[k];
        let own = areas_of(light);
        for a in &own {
            out.areas.entry(*a).or_insert([0; CHANNELS]);
        }
        let areas = &out.areas;
        let fits = |c: usize| {
            own.iter()
                .all(|a| areas[a][c] == 0 || areas[a][c] == light.palette)
        };
        let shared = |c: usize| own.iter().any(|a| areas[a][c] == light.palette);
        let channel = had(light)
            .filter(|&c| fits(c))
            .or_else(|| (0..CHANNELS).find(|&c| fits(c) && shared(c)))
            .or_else(|| (0..CHANNELS).find(|&c| fits(c)));
        let channel = channel.unwrap_or_else(|| {
            out.borrowed[k] = true;
            let unlike = |c: usize| {
                own.iter()
                    .map(|a| {
                        color_of(areas[a][c]).map_or(0.0, |o| {
                            ((o[0] - light.color[0]).powi(2)
                                + (o[1] - light.color[1]).powi(2)
                                + (o[2] - light.color[2]).powi(2))
                            .sqrt()
                        })
                    })
                    .sum::<f64>()
            };
            let mut best = (f64::INFINITY, 0);
            for c in 0..CHANNELS {
                let u = unlike(c);
                if u < best.0 {
                    best = (u, c);
                }
            }
            best.1
        });
        for a in &own {
            let area = out.areas.get_mut(a).expect("made above");
            if area[channel] == 0 {
                area[channel] = light.palette;
            }
        }
        out.channel[k] = channel;
    }
    out
}
