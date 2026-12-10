//! Leafsets: a piece of type "leafset", flat strips each swept along its points, such as grass
//! blades, reeds, stems, fern fronds and vine leaves. Each point gives the strip's width there and
//! its twist, in degrees, about the way it runs. The twist is counted from a frame carried along
//! the strip as tube sets carry their rings (`tubes::carried`), so 0 is no roll of its own and a
//! strip can follow any path without flipping: one starting level lies flat, facing up, and one
//! starting straight up faces east, wide north to south. A strip is drawn both ways round, each
//! side facing its own way, so it's lit right from either.

use glam::{DQuat, DVec3};

use super::tubes::carried;

/// One corner: where it is, which way it faces, and where it is on a picture: across the strip
/// from 0 to 1, and along it by distance from its start, 0 to 1 at its end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripCorner {
    pub at: DVec3,
    pub out: DVec3,
    pub uv: [f64; 2],
}

/// A leafset's strips as triangles, three corners each, in the piece's own feet: each strip's
/// points [x, y, z, width, twist], front then back.
pub fn leafset_geometry(strips: &[Vec<[f64; 5]>]) -> Vec<StripCorner> {
    let mut out = Vec::new();
    for points in strips {
        if points.len() < 2 {
            continue;
        }
        let v = |i: usize| DVec3::new(points[i][0], points[i][1], points[i][2]);
        let mut distance = vec![0.0];
        for i in 1..points.len() {
            distance.push(distance[i - 1] + v(i).distance(v(i - 1)));
        }
        let length = distance[points.len() - 1].max(1e-9);
        // Each point's two edges and the way its face faces.
        let mut across: Option<DVec3> = None;
        let mut rows: Vec<(StripCorner, StripCorner)> = Vec::new();
        for (i, p) in points.iter().enumerate() {
            let (i0, i1) = (i.saturating_sub(1), (i + 1).min(points.len() - 1));
            let along = (v(i1) - v(i0)).normalize_or(DVec3::Y);
            let up = carried(across, along);
            across = Some(up);
            let twist = DQuat::from_axis_angle(along, p[4].to_radians());
            let (face, wide) = (twist * up, twist * along.cross(up));
            let half = wide * (p[3] / 2.0);
            let v_at = distance[i] / length;
            let corner = |at: DVec3, u: f64| StripCorner {
                at,
                out: face,
                uv: [u, v_at],
            };
            rows.push((corner(v(i) - half, 0.0), corner(v(i) + half, 1.0)));
        }
        for pair in rows.windows(2) {
            let [(a, b), (c, d)] = [pair[0], pair[1]];
            // Wound so the front faces `out`: from the left edge to the right, then on along.
            out.extend([a, b, d, a, d, c]);
        }
        let back = |c: StripCorner| StripCorner { out: -c.out, ..c };
        for pair in rows.windows(2) {
            let [(a, b), (c, d)] = [pair[0], pair[1]];
            out.extend([a, d, b, a, c, d].map(back));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fronts(corners: &[StripCorner]) -> &[StripCorner] {
        &corners[..corners.len() / 2]
    }

    #[test]
    fn a_level_strip_lies_flat_facing_up_as_wide_as_its_points_say() {
        let strip = vec![
            [0.0, 0.0, 0.0, 0.4, 0.0],
            [1.0, 0.0, 0.0, 0.2, 0.0],
            [2.0, 0.0, 0.0, 0.0, 0.0],
        ];
        let corners = leafset_geometry(&[strip]);
        assert_eq!(
            corners.len(),
            2 * 2 * 6,
            "two spans, two triangles each, both ways round"
        );
        for c in fronts(&corners) {
            assert!(c.out.y > 0.999 && c.at.y.abs() < 1e-9, "{c:?}");
        }
        assert!(corners[corners.len() / 2..].iter().all(|c| c.out.y < -0.999));
        let first: Vec<f64> = corners.iter().filter(|c| c.at.x == 0.0).map(|c| c.at.z).collect();
        assert!(first.iter().all(|z| (z.abs() - 0.2).abs() < 1e-9), "{first:?}");
        // Each triangle wound to face its corners' way.
        for t in corners.chunks(3) {
            let face = (t[1].at - t[0].at).cross(t[2].at - t[0].at);
            assert!(face.length() < 1e-9 || face.dot(t[0].out) > 0.0);
        }
    }

    #[test]
    fn an_upright_strip_faces_east_and_twist_turns_it_about_its_run() {
        let up = |twist: f64| vec![[0.0, 0.0, 0.0, 0.2, twist], [0.0, 1.0, 0.0, 0.2, twist]];
        let plain = leafset_geometry(&[up(0.0)]);
        assert!(fronts(&plain).iter().all(|c| c.out.x > 0.999), "faces east");
        assert!(plain.iter().all(|c| c.at.x.abs() < 1e-9), "wide north to south");
        let turned = leafset_geometry(&[up(90.0)]);
        assert!(fronts(&turned).iter().all(|c| c.out.z.abs() > 0.999));
        assert!(turned.iter().all(|c| c.at.z.abs() < 1e-9), "wide east to west");
    }

    #[test]
    fn a_strip_bending_over_and_back_down_never_flips() {
        // Up, over the top and down the far side, as a drooping frond does, and a corkscrew.
        let arch: Vec<[f64; 5]> = (0..=12)
            .map(|i| {
                let a = f64::from(i) / 12.0 * std::f64::consts::PI;
                [1.0 - a.cos(), a.sin(), 0.0, 0.1, 0.0]
            })
            .collect();
        let screw: Vec<[f64; 5]> = (0..=24)
            .map(|i| {
                let a = f64::from(i) / 4.0;
                [a.cos(), f64::from(i) * 0.1, a.sin(), 0.1, 0.0]
            })
            .collect();
        for strip in [arch, screw] {
            let corners = leafset_geometry(&[strip]);
            let faces: Vec<DVec3> = fronts(&corners).chunks(6).map(|q| q[0].out).collect();
            for pair in faces.windows(2) {
                assert!(pair[0].dot(pair[1]) > 0.7, "{pair:?}");
            }
        }
    }

    #[test]
    fn pictures_run_along_a_strip_by_distance_and_across_its_width() {
        let strip = vec![
            [0.0, 0.0, 0.0, 0.2, 0.0],
            [0.5, 0.0, 0.0, 0.2, 0.0],
            [2.0, 0.0, 0.0, 0.2, 0.0],
        ];
        let corners = leafset_geometry(&[strip]);
        for c in &corners {
            assert!((c.uv[1] - c.at.x / 2.0).abs() < 1e-9, "{c:?}");
            assert_eq!(c.uv[0], if c.at.z < 0.0 { 0.0 } else { 1.0 });
        }
    }

    #[test]
    fn a_strip_of_fewer_than_two_points_draws_nothing() {
        assert!(leafset_geometry(&[vec![[0.0; 5]], Vec::new()]).is_empty());
    }
}
