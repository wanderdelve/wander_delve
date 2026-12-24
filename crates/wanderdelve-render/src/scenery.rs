//! What's seen round a dungeon under its sky: scenery standing past its structures out to where
//! it fades into the sky, drawn and never walked (`passes/scenery.rs`).

pub use wanderdelve_world::dungeons::Scenery;

/// The scenery round a dungeon, and where: round the box its structures stand in, `x0, z0, x1, z1`
/// across the ground, from the foot of the lowest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Backdrop {
    pub scenery: Scenery,
    pub extent: [f32; 4],
    pub foot_ft: f32,
}

impl Backdrop {
    /// Its middle, across the ground.
    pub fn middle(&self) -> [f32; 2] {
        let e = self.extent;
        [(e[0] + e[2]) / 2.0, (e[1] + e[3]) / 2.0]
    }

    /// How far its structures reach from its middle, the scenery standing clear past that.
    pub fn inner_ft(&self) -> f32 {
        let e = self.extent;
        (e[2] - e[0]).hypot(e[3] - e[1]) / 2.0
    }
}
