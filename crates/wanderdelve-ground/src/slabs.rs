//! Slabs, as client/src/world/slabs.js lays them out (.agents/formats.md): where you can stand on
//! them, and whether a move runs into one.

use serde::Deserialize;

use crate::geom::{Vec3, add3, crossing, in_polygon, sub3, turn_point};
use crate::{Result, bail};

/// How far a slab's corners can be from its home corner.
pub const SLAB_REACH_FT: f64 = 256.0;

/// The version of the placed files read.
const PLACED_VERSION: i64 = 2;

/// A slab as a placed file holds it.
#[derive(Debug, Clone, Deserialize)]
pub struct Slab {
    pub at: Vec3,
    pub turn: Vec3,
    pub outline: Vec<[f64; 2]>,
    #[serde(default, deserialize_with = "null_is_empty")]
    pub holes: Vec<Vec<[f64; 2]>>,
    pub thickness: f64,
    /// Whether the space over the slab's top face is dry: no water there (hull_top).
    #[serde(default)]
    pub hull: bool,
    /// What it wears: a preset's name, or an object saying its colour and preset, pattern or tile.
    #[serde(default)]
    pub surface: serde_json::Value,
    /// "stairs" for a flight drawn as `steps` treads and risers, else None.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub steps: u32,
    /// A flight's risers' surface: None for the treads', Some(null) for none, open.
    #[serde(default, deserialize_with = "present")]
    pub risers: Option<serde_json::Value>,
    /// The corners' least and greatest x, y and z.
    #[serde(skip)]
    pub(crate) low: Vec3,
    #[serde(skip)]
    pub(crate) high: Vec3,
}

/// A field that's there, null or not, as Some.
fn present<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<serde_json::Value>, D::Error> {
    Ok(Some(serde_json::Value::deserialize(d)?))
}

fn null_is_empty<'de, D: serde::Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> std::result::Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// A stretch of a line inside a slab, from and to along it; by_face when it comes out through the
/// top or bottom face rather than a side.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    from: f64,
    to: f64,
    by_face: bool,
}

/// Reads a placed file's slabs (.agents/formats.md). One with objects in it is from before they
/// were placed in the tiles, and is refused.
pub fn read_placed(data: &[u8]) -> Result<Vec<Slab>> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        version: i64,
        #[serde(default, deserialize_with = "null_is_empty")]
        objects: Vec<serde_json::Value>,
        #[serde(default, deserialize_with = "null_is_empty")]
        slabs: Vec<serde_json::Value>,
    }
    let file: File = serde_json::from_slice(data).map_err(|e| crate::Error::new(e.to_string()))?;
    if file.version != PLACED_VERSION {
        bail!(
            "version {}, and only version {PLACED_VERSION} is read",
            file.version
        );
    }
    if !file.objects.is_empty() {
        bail!("it has objects in it, and objects are placed in the tiles now");
    }
    file.slabs.into_iter().map(Slab::read).collect()
}

impl Slab {
    /// Reads a slab's JSON.
    pub fn read(value: serde_json::Value) -> Result<Slab> {
        let mut s: Slab = serde_json::from_value(value).map_err(|e| crate::Error::new(e.to_string()))?;
        s.low = [f64::INFINITY; 3];
        s.high = [f64::NEG_INFINITY; 3];
        let down = turn_point([0.0, -s.thickness, 0.0], s.turn);
        for p in &s.outline {
            let top = add3(s.at, turn_point([p[0], 0.0, p[1]], s.turn));
            for c in [top, add3(top, down)] {
                for k in 0..3 {
                    s.low[k] = s.low[k].min(c[k]);
                    s.high[k] = s.high[k].max(c[k]);
                }
            }
        }
        Ok(s)
    }

    /// Points across its top face, [u, v] each, in continent feet.
    pub fn face(&self, points: &[[f64; 2]]) -> Vec<Vec3> {
        points
            .iter()
            .map(|p| add3(self.at, turn_point([p[0], 0.0, p[1]], self.turn)))
            .collect()
    }

    /// Which way its top face faces, a unit vector.
    pub fn up(&self) -> Vec3 {
        turn_point([0.0, 1.0, 0.0], self.turn)
    }

    /// Whether the slab's corners come within `by` feet of (x, z) across the ground.
    pub fn near(&self, x: f64, z: f64, by: f64) -> bool {
        x >= self.low[0] - by && x <= self.high[0] + by && z >= self.low[2] - by && z <= self.high[2] + by
    }

    /// The height of a hull slab's top face over (x, z), inside its outline (holes don't let the
    /// water in), or None for a slab that isn't a hull, misses, or stands near enough upright that
    /// nothing's over it.
    pub fn hull_top(&self, x: f64, z: f64) -> Option<f64> {
        if !self.hull {
            return None;
        }
        let n = turn_point([0.0, 1.0, 0.0], self.turn);
        if n[1].abs() < 0.05 {
            return None;
        }
        let y = self.at[1] - (n[0] * (x - self.at[0]) + n[2] * (z - self.at[2])) / n[1];
        let p = self.local([x, y, z]);
        in_polygon(&self.outline, [p[0], p[2]]).then_some(y)
    }

    /// The tops of the slab you could stand on along the upright line through (x, z): where each
    /// stretch of the line inside it comes out through a face tilting no more than `steepest` (rise
    /// over run). Heights in feet, lowest first. Holes go right through.
    pub fn footholds(&self, x: f64, z: f64, steepest: f64) -> Vec<f64> {
        self.foothold_slopes(x, z, steepest).0
    }

    /// footholds, and how steep each one's face is, rise over run.
    pub fn foothold_slopes(&self, x: f64, z: f64, steepest: f64) -> (Vec<f64>, Vec<f64>) {
        let least = 1.0 / 1f64.hypot(steepest); // the least upward share of a face's normal
        let p = self.local([x, 0.0, z]);
        let d = sub3(self.local([x, 1.0, z]), p);
        let (mut tops, mut slopes) = (Vec::new(), Vec::new());
        for st in self.stretches(p, d, f64::NEG_INFINITY, f64::INFINITY) {
            let up = if st.by_face {
                d[1].abs()
            } else {
                let point = [p[0] + d[0] * st.to, p[2] + d[2] * st.to];
                let (a, b) = self.nearest_edge(point);
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                let mut normal = [(b[1] - a[1]) / length, -(b[0] - a[0]) / length];
                if self.inside([point[0] + normal[0] * 0.01, point[1] + normal[1] * 0.01]) {
                    normal = [-normal[0], -normal[1]];
                }
                turn_point([normal[0], 0.0, normal[1]], self.turn)[1]
            };
            if up >= least - 1e-9 && st.to < 1e5 {
                tops.push(st.to);
                slopes.push(slope_of_up(up));
            }
        }
        (tops, slopes)
    }

    /// Whether the straight move from a to b goes into the slab: past its start, into a part of it
    /// the start isn't already in.
    pub fn enters(&self, a: Vec3, b: Vec3) -> bool {
        let p = self.local(a);
        let d = sub3(self.local(b), p);
        self.stretches(p, d, 0.0, 1.0).iter().any(|st| st.from > 1e-6)
    }

    /// Where the line p + t d (in the slab's own [u, h, v]) is inside the slab, for t between from
    /// and to.
    fn stretches(&self, p: Vec3, d: Vec3, from: f64, to: f64) -> Vec<Stretch> {
        let (mut lo, mut hi) = (from.max(-1e5), to.min(1e5));
        let mut face_end = false;
        if d[1].abs() > 1e-9 {
            let (a, b) = ((-self.thickness - p[1]) / d[1], -p[1] / d[1]);
            let top = a.max(b);
            lo = lo.max(a.min(b));
            hi = hi.min(top);
            face_end = hi == top;
        } else if p[1] > 0.0 || p[1] < -self.thickness {
            return Vec::new();
        }
        if hi - lo < 1e-9 {
            return Vec::new();
        }
        let mut cuts = vec![lo, hi];
        if d[0].hypot(d[2]) > 1e-9 {
            for ring in self.rings() {
                for i in 0..ring.len() {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    if let Some(t) = crossing(p, d, a, b)
                        && t > lo
                        && t < hi
                    {
                        cuts.push(t);
                    }
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let at = |t: f64| [p[0] + d[0] * t, p[2] + d[2] * t];
        let mut out: Vec<Stretch> = Vec::new();
        for w in cuts.windows(2) {
            let (t0, t1) = (w[0], w[1]);
            if t1 - t0 < 1e-6 || !self.inside(at((t0 + t1) / 2.0)) {
                continue;
            }
            match out.last_mut() {
                Some(last) if (last.to - t0).abs() < 1e-6 => last.to = t1,
                _ => out.push(Stretch {
                    from: t0,
                    to: t1,
                    by_face: false,
                }),
            }
        }
        for st in &mut out {
            st.by_face = face_end && (st.to - hi).abs() < 1e-6;
        }
        out
    }

    /// A continent point in the slab's own [u, h, v]: across its top face from `at`, and up from it.
    fn local(&self, q: Vec3) -> Vec3 {
        let (yaw, pitch, roll) = (
            -self.turn[0].to_radians(),
            -self.turn[1].to_radians(),
            -self.turn[2].to_radians(),
        );
        let (u, h, v) = (q[0] - self.at[0], q[1] - self.at[1], q[2] - self.at[2]);
        let (u, v) = (u * yaw.cos() + v * yaw.sin(), -u * yaw.sin() + v * yaw.cos());
        let (h, v) = (
            h * pitch.cos() - v * pitch.sin(),
            h * pitch.sin() + v * pitch.cos(),
        );
        let (u, h) = (u * roll.cos() - h * roll.sin(), u * roll.sin() + h * roll.cos());
        [u, h, v]
    }

    pub(crate) fn rings(&self) -> impl Iterator<Item = &Vec<[f64; 2]>> {
        std::iter::once(&self.outline).chain(&self.holes)
    }

    /// Whether [u, v] is in the outline and none of the holes.
    pub(crate) fn inside(&self, point: [f64; 2]) -> bool {
        in_polygon(&self.outline, point) && !self.holes.iter().any(|h| in_polygon(h, point))
    }

    /// The edge of the outline or a hole nearest a point.
    fn nearest_edge(&self, point: [f64; 2]) -> ([f64; 2], [f64; 2]) {
        let mut near = f64::INFINITY;
        let mut best = ([0.0; 2], [0.0; 2]);
        for ring in self.rings() {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let (dx, dv) = (b[0] - a[0], b[1] - a[1]);
                let t = (((point[0] - a[0]) * dx + (point[1] - a[1]) * dv) / (dx * dx + dv * dv).max(1e-12))
                    .clamp(0.0, 1.0);
                let dist = (point[0] - a[0] - t * dx).hypot(point[1] - a[1] - t * dv);
                if dist < near {
                    near = dist;
                    best = (a, b);
                }
            }
        }
        best
    }
}

/// How steep a face is, rise over run, whose normal has `up` as its upward share.
pub fn slope_of_up(up: f64) -> f64 {
    (1.0 - up * up).max(0.0).sqrt() / up
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(json: &str) -> Slab {
        Slab::read(serde_json::from_str(json).unwrap()).unwrap()
    }

    #[test]
    fn hull_top() {
        // A floor, and a side tipped 30° up out of the water, both hulls; and a floor that isn't.
        let floor = slab(
            r#"{"at":[0,-6,0],"turn":[0,0,0],"outline":[[0,0],[10,0],[10,20],[0,20]],"thickness":1,"hull":true}"#,
        );
        assert!((floor.hull_top(5.0, 5.0).unwrap() + 6.0).abs() < 1e-9);
        assert_eq!(floor.hull_top(15.0, 5.0), None);
        let side = slab(
            r#"{"at":[0,-6,0],"turn":[0,0,30],"outline":[[0,0],[10,0],[10,20],[0,20]],"thickness":1,"hull":true}"#,
        );
        let want = -6.0 + 5.0 * (std::f64::consts::PI / 6.0).tan();
        assert!((side.hull_top(5.0, 5.0).unwrap() - want).abs() < 1e-6);
        let plain =
            slab(r#"{"at":[0,-6,0],"turn":[0,0,0],"outline":[[0,0],[10,0],[10,20],[0,20]],"thickness":1}"#);
        assert_eq!(plain.hull_top(5.0, 5.0), None);
    }

    #[test]
    fn a_placed_file_of_another_version_or_with_objects_is_refused() {
        assert!(read_placed(br#"{"version":1,"slabs":[]}"#).is_err());
        assert!(
            read_placed(br#"{"version":2,"objects":[{"id":"obj00001","type":"boulder","at":[1,1],"yaw":0,"scale":2}],"slabs":[]}"#)
                .is_err()
        );
        assert!(
            read_placed(br#"{"version":2,"objects":[],"slabs":[]}"#)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn stands_on_a_floor_and_stops_at_a_wall() {
        let floor = slab(
            r#"{"at":[0,10,0],"turn":[0,0,0],"outline":[[0,0],[10,0],[10,10],[0,10]],"holes":null,"thickness":1}"#,
        );
        assert_eq!(floor.footholds(5.0, 5.0, 1.0), vec![10.0]);
        assert!(floor.footholds(15.0, 5.0, 1.0).is_empty());
        assert!(floor.enters([-2.0, 9.5, 5.0], [2.0, 9.5, 5.0]));
        assert!(!floor.enters([-2.0, 11.0, 5.0], [2.0, 11.0, 5.0]));
        assert!(
            !floor.enters([2.0, 9.5, 5.0], [4.0, 9.5, 5.0]),
            "out of one it's in"
        );
    }
}
