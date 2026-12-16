//! Closed outlines that never overlap, as zones and locations are, from the old browser editor's
//! `v2/zonePieces.js`: clipping one back to where its neighbours end, snapping its points onto
//! theirs, finding where a spot is round one, tracing along one between two spots, and the
//! stretches of one's edge that run along a neighbour.

use solidmesh_clipper::clipper6::{
    ClipType, Clipper, IntPoint, Path, Paths, PolyFillType, PolyType, area, orientation,
};

/// Outline points per foot, for clipping.
const SCALE: f64 = 100.0;
/// How near a neighbour's corner or edge an outline's point is snapped onto it, ft.
pub const SNAP_FT: f64 = 4.0;
/// How near a neighbour an edge runs along it, ft.
const ALONG_FT: f64 = 2.0;
/// How finely an edge is walked to find where it runs along a neighbour, ft.
const STEP_FT: f64 = 8.0;

/// An outline's corners, [x, z] ft, closed back to the first.
pub type Outline = Vec<[f64; 2]>;

/// An outline for clipping, wound the way Clipper winds one that isn't a hole.
fn path(points: &[[f64; 2]]) -> Path {
    let mut p: Path = points
        .iter()
        .map(|q| IntPoint::new((q[0] * SCALE).round() as i64, (q[1] * SCALE).round() as i64))
        .collect();
    if !orientation(&p) {
        p.reverse();
    }
    p
}

/// An outline from Clipper's path.
pub(crate) fn points_of(p: &Path) -> Outline {
    p.iter()
        .map(|q| [q.x as f64 / SCALE, q.y as f64 / SCALE])
        .collect()
}

/// `subject` and `clips` put through Clipper: the rings left, holes wound the other way.
pub(crate) fn clip(kind: ClipType, subject: &[Outline], clips: &[Outline]) -> Paths {
    let mut c = Clipper::new();
    let subject: Paths = subject.iter().map(|o| path(o)).collect();
    let clips: Paths = clips.iter().map(|o| path(o)).collect();
    let _ = c.add_paths(&subject, PolyType::Subject, true);
    let _ = c.add_paths(&clips, PolyType::Clip, true);
    let mut out = Paths::new();
    let _ = c.execute(kind, &mut out, PolyFillType::NonZero, PolyFillType::NonZero);
    out
}

/// The area these rings cover, holes taken away, square feet.
pub(crate) fn covered(paths: &Paths) -> f64 {
    paths.iter().map(|p| area(p)).sum::<f64>() / (SCALE * SCALE)
}

/// An outline's area, square feet.
pub fn area_of(points: &[[f64; 2]]) -> f64 {
    let twice: f64 = (0..points.len())
        .map(|k| {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// The length round an outline, ft.
pub fn perimeter(points: &[[f64; 2]]) -> f64 {
    (0..points.len())
        .map(|k| {
            let (a, b) = (points[k], points[(k + 1) % points.len()]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum()
}

/// Whether (x, z) is inside an outline.
pub fn inside(points: &[[f64; 2]], at: [f64; 2]) -> bool {
    wanderdelve_world::areas::in_polygon(points, at)
}

/// The middle of an outline's corners.
pub fn middle(points: &[[f64; 2]]) -> [f64; 2] {
    let n = points.len().max(1) as f64;
    [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    ]
}

/// The box round `points`: west, north, east and south, ft.
pub fn bounds(points: &[[f64; 2]]) -> [f64; 4] {
    points
        .iter()
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
            [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
        })
}

/// How far (x, z) is from an outline's nearest edge, ft.
pub fn to_edge(points: &[[f64; 2]], [x, z]: [f64; 2]) -> f64 {
    let mut best = f64::INFINITY;
    for (k, &a) in points.iter().enumerate() {
        let b = points[(k + 1) % points.len()];
        let t = share_along([x, z], a, b);
        best = best.min((x - a[0] - (b[0] - a[0]) * t).hypot(z - a[1] - (b[1] - a[1]) * t));
    }
    best
}

/// An outline less its neighbours `others`, so it overlaps none: the largest part left when they
/// cut it in two, and whether they did. Refused when they cover it, or it would close round one.
/// `noun` is what the outlines are, such as "zone".
pub fn clip_outline(points: &[[f64; 2]], others: &[Outline], noun: &str) -> Result<(Outline, bool), String> {
    if others.is_empty() {
        return Ok((points.to_vec(), false));
    }
    let left = clip(ClipType::Difference, &[points.to_vec()], others);
    let outers: Vec<&Path> = left.iter().filter(|p| orientation(p)).collect();
    let Some(largest) = outers
        .iter()
        .max_by(|a, b| area(a).abs().total_cmp(&area(b).abs()))
    else {
        return Err(format!("the {noun}s next to it cover it all"));
    };
    if left.iter().any(|p| !orientation(p)) {
        return Err(format!("a {noun} can't close round another"));
    }
    Ok((points_of(largest), outers.len() > 1))
}

/// How far along segment a-b, 0 to 1, the nearest spot on it to `p` is.
pub fn share_along(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dz * dz;
    if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The nearest spot to `p` on segment a-b, and how far it is.
pub fn nearest_on(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> ([f64; 2], f64) {
    let t = share_along(p, a, b);
    let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    (at, (at[0] - p[0]).hypot(at[1] - p[1]))
}

/// An outline fitted to its neighbours, so outlines meant to share an edge do: a point within
/// SNAP_FT of a neighbour's corner moves onto it, or else one within it of a neighbour's edge onto
/// the nearest spot on that edge, and points that land on each other become one. What still
/// overlaps a neighbour by no more than SNAP_FT across is clipped off. A deeper overlap is left.
pub fn snap_outline(points: &[[f64; 2]], others: &[Outline]) -> Outline {
    if others.is_empty() {
        return points.to_vec();
    }
    let corners: Vec<[f64; 2]> = others.iter().flatten().copied().collect();
    let mut moved = false;
    let mut out: Outline = points
        .iter()
        .map(|&p| {
            let near = |c: &&[f64; 2]| (c[0] - p[0]).hypot(c[1] - p[1]);
            let best = corners
                .iter()
                .filter(|c| near(c) <= SNAP_FT)
                .min_by(|a, b| near(a).total_cmp(&near(b)))
                .copied()
                .or_else(|| {
                    others
                        .iter()
                        .flat_map(|o| (0..o.len()).map(move |k| nearest_on(p, o[k], o[(k + 1) % o.len()])))
                        .filter(|(_, off)| *off <= SNAP_FT)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(at, _)| at)
                });
            match best {
                Some(b) if b != p => {
                    moved = true;
                    b
                }
                _ => p,
            }
        })
        .collect();
    out.dedup();
    if out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    let touching: Vec<Outline> = others
        .iter()
        .filter(|o| {
            clip(
                ClipType::Intersection,
                std::slice::from_ref(&out),
                std::slice::from_ref(o),
            )
            .iter()
            .any(|p| area(p).abs() > 0.0)
        })
        .cloned()
        .collect();
    let shallow = touching.iter().all(|o| {
        clip(
            ClipType::Intersection,
            std::slice::from_ref(&out),
            std::slice::from_ref(o),
        )
        .iter()
        .all(|p| {
            let pts = points_of(p);
            2.0 * area_of(&pts) / perimeter(&pts).max(1e-9) <= SNAP_FT
        })
    });
    if !touching.is_empty()
        && shallow
        && let Ok((clipped, false)) = clip_outline(&out, &touching, "outline")
    {
        out = clipped;
        moved = true;
    }
    if moved && out.len() >= 3 {
        out
    } else {
        points.to_vec()
    }
}

/// Which of `others` an outline overlaps by more than a square foot, the first.
pub fn overlapping(points: &[[f64; 2]], others: &[Outline]) -> Option<usize> {
    let own = [points.to_vec()];
    others
        .iter()
        .position(|o| covered(&clip(ClipType::Intersection, &own, std::slice::from_ref(o))) > 1.0)
}

/// Where a spot is round an outline: the nearest spot on it, on the side from point `segment` to
/// the next, `t` of the way along, `along` ft round from the first point, and `off` ft from the spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnOutline {
    pub segment: usize,
    pub t: f64,
    pub at: [f64; 2],
    pub along: f64,
    pub off: f64,
}

/// Where (x, z) is round an outline.
pub fn on_outline(points: &[[f64; 2]], p: [f64; 2]) -> OnOutline {
    let mut best: Option<OnOutline> = None;
    let mut along = 0.0;
    for k in 0..points.len() {
        let (a, b) = (points[k], points[(k + 1) % points.len()]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (at, off) = nearest_on(p, a, b);
        let t = if length > 0.0 {
            (at[0] - a[0]).hypot(at[1] - a[1]) / length
        } else {
            0.0
        };
        if best.is_none_or(|b| off < b.off) {
            best = Some(OnOutline {
                segment: k,
                t,
                at,
                along: along + length * t,
                off,
            });
        }
        along += length;
    }
    best.expect("an outline has points")
}

/// The points round an outline from spot `from` to spot `to`, each taken to the nearest spot on
/// it, going the way its points run.
pub fn stretch_of(points: &[[f64; 2]], from: [f64; 2], to: [f64; 2]) -> Outline {
    let (a, b) = (on_outline(points, from), on_outline(points, to));
    let mut out = vec![a.at];
    if !(b.segment == a.segment && b.t >= a.t) {
        let mut k = a.segment;
        loop {
            k = (k + 1) % points.len();
            out.push(points[k]);
            if k == b.segment {
                break;
            }
        }
    }
    out.push(b.at);
    out
}

/// The points along an outline from spot `from` to spot `to` the shorter way round, leaving out
/// the first: what an outline being drawn follows when two of its points are on a neighbour's edge.
pub fn trace_along(points: &[[f64; 2]], from: [f64; 2], to: [f64; 2]) -> Outline {
    let round = perimeter(points);
    let forward =
        (on_outline(points, to).along - on_outline(points, from).along + round) % round <= round / 2.0;
    let mut out = if forward {
        stretch_of(points, from, to)
    } else {
        let mut back = stretch_of(points, to, from);
        back.reverse();
        back
    };
    out.remove(0);
    out
}

/// A stretch of an outline's edge along a neighbour: which of the others, and its ends, running
/// the way the edge's points do. `whole` when the whole edge runs along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Along {
    pub other: usize,
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub whole: bool,
}

/// The stretches of an outline's edge that run along `others`.
pub fn along_others(points: &[[f64; 2]], others: &[Outline]) -> Vec<Along> {
    let mut spots = Vec::new();
    for k in 0..points.len() {
        let (a, b) = (points[k], points[(k + 1) % points.len()]);
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / STEP_FT).ceil().max(1.0) as usize;
        for s in 0..steps {
            let u = s as f64 / steps as f64;
            spots.push([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]);
        }
    }
    let n = spots.len();
    let mut out = Vec::new();
    for (o, other) in others.iter().enumerate() {
        if other.len() < 3 {
            continue;
        }
        let on: Vec<bool> = spots
            .iter()
            .map(|&s| on_outline(other, s).off <= ALONG_FT)
            .collect();
        if !on.iter().any(|&b| b) {
            continue;
        }
        if on.iter().all(|&b| b) {
            out.push(Along {
                other: o,
                from: spots[0],
                to: spots[0],
                whole: true,
            });
            continue;
        }
        // Runs along it, each starting after a spot that isn't, so one over the first point is whole.
        let first = on.iter().position(|&b| !b).expect("a spot off it");
        for k in 0..n {
            let i = (first + k) % n;
            if !on[i] || on[(i + n - 1) % n] {
                continue;
            }
            let mut j = i;
            while on[(j + 1) % n] {
                j = (j + 1) % n;
            }
            if j != i {
                out.push(Along {
                    other: o,
                    from: spots[i],
                    to: spots[j],
                    whole: false,
                });
            }
        }
    }
    out
}
