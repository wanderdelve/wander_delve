//! A cave network's theme with its regions' (`wanderdelve_source::caves::Region`): what each spot of
//! its rock is drawn in. A spot takes the last region it's in, blending into what's under that
//! region over `BLEND_FT` at its edge, and the network's own theme where it's in none.

use wanderdelve_source::caves::{Prism, Region, Sphere};

use crate::cave_themes::CaveTheme;

/// How wide a region's edge blends into what's round it, feet, half in it and half out.
pub const BLEND_FT: f64 = 8.0;

/// A region where it is on the Land, with the theme it's drawn in.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemedRegion {
    pub region: Region,
    pub theme: CaveTheme,
}

/// A network's theme, and its regions' in the order they were added.
#[derive(Debug, Clone, PartialEq)]
pub struct Themed {
    pub theme: CaveTheme,
    pub regions: Vec<ThemedRegion>,
}

/// Region `r`, kept from a network's origin `origin`, where it is on the Land.
pub fn on_land(r: &Region, origin: [f64; 3]) -> Region {
    let mut r = r.clone();
    if let Some(s) = r.sphere.as_mut() {
        s.at = std::array::from_fn(|i| s.at[i] + origin[i]);
    }
    if let Some(p) = r.prism.as_mut() {
        p.points = p
            .points
            .iter()
            .map(|q| [q[0] + origin[0], q[1] + origin[2]])
            .collect();
        (p.low, p.high) = (p.low + origin[1], p.high + origin[1]);
    }
    r
}

/// How far into region `r` spot `p` is, feet: under 0 outside it.
pub fn inside_ft(r: &Region, p: [f64; 3]) -> f64 {
    if let Some(Sphere { at, radius }) = &r.sphere {
        let d = (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f64>().sqrt();
        return radius - d;
    }
    let Some(Prism { points, low, high }) = &r.prism else {
        return f64::NEG_INFINITY;
    };
    let (x, z) = (p[0], p[2]);
    let mut nearest = f64::INFINITY;
    let mut inside = false;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        if (a[1] > z) != (b[1] > z) && x < a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            inside = !inside;
        }
        let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
        let t = (((x - a[0]) * ex + (z - a[1]) * ez) / (ex * ex + ez * ez).max(1e-12)).clamp(0.0, 1.0);
        nearest = nearest.min((x - a[0] - t * ex).hypot(z - a[1] - t * ez));
    }
    let across = if inside { nearest } else { -nearest };
    across.min(p[1] - low).min(high - p[1])
}

/// How much of spot `p` region `r` covers, 0 to 1, over `BLEND_FT` at its edge.
pub fn cover(r: &Region, p: [f64; 3]) -> f64 {
    let t = ((inside_ft(r, p) + BLEND_FT / 2.0) / BLEND_FT).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Themed {
    /// A network drawn all in `theme`.
    pub fn plain(theme: CaveTheme) -> Self {
        Themed {
            theme,
            regions: Vec::new(),
        }
    }

    /// Layer `layer`'s theme: a region's, by its number, or the network's for None.
    pub fn theme(&self, layer: Option<usize>) -> &CaveTheme {
        layer.map_or(&self.theme, |n| &self.regions[n].theme)
    }

    /// The theme spot `p` is mostly drawn in: the last region covering half of it or more, or the
    /// network's.
    pub fn theme_at(&self, p: [f64; 3]) -> &CaveTheme {
        let n = self.regions.iter().rposition(|r| cover(&r.region, p) >= 0.5);
        self.theme(n)
    }

    /// For a patch of rock at `spots`, the two layers it's drawn in: the last region reaching any
    /// of them, over the layer under it at their middle, the network's where there's none. Both
    /// are None where no region reaches it.
    pub fn layers(&self, spots: &[[f64; 3]]) -> (Option<usize>, Option<usize>) {
        let touches = |r: &ThemedRegion| spots.iter().any(|&p| cover(&r.region, p) > 0.0);
        let Some(top) = self.regions.iter().rposition(touches) else {
            return (None, None);
        };
        let n = spots.len().max(1) as f64;
        let mid: [f64; 3] = std::array::from_fn(|k| spots.iter().map(|p| p[k]).sum::<f64>() / n);
        let under = self.regions[..top]
            .iter()
            .rposition(|r| cover(&r.region, mid) >= 0.5);
        (under, Some(top))
    }

    /// How much of spot `p` layer `top`'s region covers, 0 for the network's own.
    pub fn cover(&self, top: Option<usize>, p: [f64; 3]) -> f64 {
        top.map_or(0.0, |n| cover(&self.regions[n].region, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere(id: &str, at: [f64; 3], radius: f64) -> Region {
        Region {
            id: id.into(),
            theme: "t".into(),
            sphere: Some(Sphere { at, radius }),
            prism: None,
        }
    }

    fn themed(regions: Vec<Region>) -> Themed {
        let tinted = |n: u8| CaveTheme {
            rock: [n; 3],
            ..CaveTheme::plain(false)
        };
        Themed {
            theme: tinted(0),
            regions: regions
                .into_iter()
                .enumerate()
                .map(|(i, region)| ThemedRegion {
                    region,
                    theme: tinted(i as u8 + 1),
                })
                .collect(),
        }
    }

    #[test]
    fn a_region_covers_what_it_holds_blending_out_over_its_edge() {
        let ball = sphere("a", [0.0, 0.0, 0.0], 20.0);
        assert_eq!(cover(&ball, [0.0; 3]), 1.0);
        assert_eq!(cover(&ball, [16.0, 0.0, 0.0]), 1.0);
        assert!(
            (cover(&ball, [20.0, 0.0, 0.0]) - 0.5).abs() < 1e-9,
            "half at its edge"
        );
        assert_eq!(cover(&ball, [24.0, 0.0, 0.0]), 0.0);
        let prism = Region {
            sphere: None,
            prism: Some(Prism {
                points: vec![[0.0, 0.0], [40.0, 0.0], [40.0, 40.0], [0.0, 40.0]],
                low: 0.0,
                high: 20.0,
            }),
            ..ball.clone()
        };
        assert_eq!(
            inside_ft(&prism, [20.0, 10.0, 20.0]),
            10.0,
            "nearest its top and floor"
        );
        assert_eq!(inside_ft(&prism, [5.0, 10.0, 20.0]), 5.0);
        assert_eq!(inside_ft(&prism, [-3.0, 10.0, 20.0]), -3.0);
        assert!(inside_ft(&prism, [20.0, 30.0, 20.0]) < 0.0, "over it");
        let moved = on_land(&prism, [100.0, 5.0, 200.0]);
        assert_eq!(inside_ft(&moved, [120.0, 15.0, 220.0]), 10.0);
    }

    #[test]
    fn the_last_region_is_drawn_over_those_before_it_and_the_networks_own() {
        let t = themed(vec![
            sphere("big", [0.0, 0.0, 0.0], 40.0),
            sphere("small", [10.0, 0.0, 0.0], 8.0),
        ]);
        assert_eq!(t.theme_at([100.0, 0.0, 0.0]).rock, [0; 3]);
        assert_eq!(t.theme_at([-20.0, 0.0, 0.0]).rock, [1; 3]);
        assert_eq!(t.theme_at([10.0, 0.0, 0.0]).rock, [2; 3]);
        assert_eq!(t.layers(&[[100.0, 0.0, 0.0]]), (None, None));
        assert_eq!(t.layers(&[[10.0, 0.0, 0.0]]), (Some(0), Some(1)));
        assert_eq!(t.layers(&[[-20.0, 0.0, 0.0]]), (None, Some(0)));
        assert_eq!(t.cover(Some(1), [10.0, 0.0, 0.0]), 1.0);
        assert_eq!(t.cover(None, [10.0, 0.0, 0.0]), 0.0);
    }
}
