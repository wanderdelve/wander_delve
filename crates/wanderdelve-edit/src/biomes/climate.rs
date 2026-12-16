//! A Land's climates: cold, temperate, hot or dry. Each has a biome for each kind of ground,
//! which ground nobody painted takes. A Land has a climate throughout, and areas of others drawn
//! over it.

/// A climate.
#[derive(clap::ValueEnum, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Climate {
    Cold,
    Temperate,
    Hot,
    Dry,
}

impl Climate {
    pub const ALL: [Climate; 4] = [Climate::Cold, Climate::Temperate, Climate::Hot, Climate::Dry];

    /// Its name, as biomes' tags have it.
    pub fn name(self) -> &'static str {
        match self {
            Climate::Cold => "cold",
            Climate::Temperate => "temperate",
            Climate::Hot => "hot",
            Climate::Dry => "dry",
        }
    }

    /// The climate named `name`.
    pub fn named(name: &str) -> Option<Climate> {
        Climate::ALL.into_iter().find(|c| c.name() == name)
    }

    /// Its place in ALL.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// An area of a climate: an outline of points in feet from the Land's origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub climate: Climate,
    pub points: Vec<(f64, f64)>,
}

impl Area {
    /// Whether (x, z) is inside the outline.
    pub fn holds(&self, x: f64, z: f64) -> bool {
        let p = &self.points;
        let mut inside = false;
        let mut m = p.len().wrapping_sub(1);
        for k in 0..p.len() {
            let ((ax, az), (bx, bz)) = (p[k], p[m]);
            if (az > z) != (bz > z) && x < (bx - ax) * (z - az) / (bz - az) + ax {
                inside = !inside;
            }
            m = k;
        }
        inside
    }
}

/// The climate of each 64 ft square from (sx0, sz0) to before (sx1, sz1), row by row: the last of
/// `areas` that holds its middle, or `default`.
pub fn climates(
    areas: &[Area],
    default: Climate,
    (sx0, sz0): (i64, i64),
    (sx1, sz1): (i64, i64),
) -> Vec<Climate> {
    let mut out = Vec::with_capacity(((sx1 - sx0) * (sz1 - sz0)).max(0) as usize);
    for sz in sz0..sz1 {
        for sx in sx0..sx1 {
            let (x, z) = ((sx as f64 + 0.5) * 64.0, (sz as f64 + 0.5) * 64.0);
            let c = areas
                .iter()
                .rev()
                .find(|a| a.holds(x, z))
                .map_or(default, |a| a.climate);
            out.push(c);
        }
    }
    out
}
