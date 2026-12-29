//! What pathing asks of the ground, and the grounds walkers walk: a world's ground as one that
//! strides walks it (StrideGround), kept in or out of water (KeptGround), or watched for the dips it
//! steps across (DipWatch). Each wrapper says what it wraps (NavGround::wraps), as the Go server's
//! type switches look through its strideGround, keptGround and dipWatch.

use std::any::Any;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wanderdelve_ground::{
    Entrance, Ground, MeshEntry, MeshPiece, MeshSpot, MeshStep, Result, SWIM_DEPTH, Sample, Way,
};

/// Something kept with the ground (Keeper).
pub type KeptThing = Arc<dyn Any + Send + Sync>;

/// The ground of the continent a walker is on, as pathing and moves ask about it (the Go server's
/// game.Ground), and what more it has: its meshes, its structures and a place to keep what's worked
/// out about it. A wrapper says what it wraps, and has none of these itself.
pub trait NavGround: Send + Sync {
    /// The ground at (x, z), or None off the land.
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>>;
    /// What the straight move from a to b runs into, or None.
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>>;
    /// Whether someone with their feet at from can see what has its feet at to.
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool>;
    /// `at`, `enters` and `sees` for a character with `flags`, which finds the placed objects there
    /// only for those with them; a ground with none is the same for everyone.
    fn at_for(&self, x: f64, z: f64, _flags: &BTreeSet<String>) -> Result<Option<Sample>> {
        self.at(x, z)
    }
    fn enters_for(&self, a: [f64; 3], b: [f64; 3], _flags: &BTreeSet<String>) -> Result<Option<String>> {
        self.enters(a, b)
    }
    fn sees_for(&self, from: [f64; 3], to: [f64; 3], _flags: &BTreeSet<String>) -> Result<bool> {
        self.sees(from, to)
    }
    /// Whether placed object `id`, standing at `at`, is there for a character with `flags`.
    fn has_for(&self, _id: &str, _at: [f64; 2], _flags: &BTreeSet<String>) -> Result<bool> {
        Ok(true)
    }
    /// The ground this one wraps, and how, or None for one that wraps none.
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        None
    }
    /// Where what's worked out about the ground is kept, if it keeps any (keeper in the Go server).
    fn keeper(&self) -> Option<&dyn Keeper> {
        None
    }
    /// Its caves' and slabs' meshes, if it has them (meshGround and pieceGround).
    fn meshes(&self) -> Option<&dyn MeshGround> {
        None
    }
    /// The structures on it, if it has them (structureGround).
    fn structures(&self) -> Option<&dyn StructureGround> {
        None
    }
    /// Whether finding a way from a to b can start without waiting for the ground to be made.
    /// The ground under the way is asked for when it isn't.
    fn ready(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.wraps().is_none_or(|(g, _)| g.ready(a, b))
    }
}

/// How a ground wraps another.
#[derive(Debug, Clone, Copy)]
pub enum Wrap<'a> {
    /// As a walker that strides walks it (StrideGround).
    Stride { stride: f64, radius: f64, mob: bool },
    /// Kept in water or out of it (KeptGround).
    Kept { aquatic: bool },
    /// Noting when its walker steps across a dip (DipWatch).
    DipWatch(&'a AtomicBool),
}

/// Ground that keeps what's worked out about it (Ground::keep).
pub trait Keeper {
    /// What's kept under `name`, made by start the first time it's asked for.
    fn keep(&self, name: &str, start: &mut dyn FnMut() -> KeptThing) -> KeptThing;
}

/// Ground with caves' and slabs' meshes, and the pieces in them (wanderdelve_ground's platemesh.rs).
pub trait MeshGround {
    fn mesh_at(&self, x: f64, y: f64, z: f64) -> Result<Option<MeshSpot>>;
    fn mesh_floor(&self, s: MeshSpot, x: f64, z: f64) -> Result<f64>;
    fn mesh_steps(&self, s: MeshSpot) -> Result<Vec<MeshStep>>;
    fn mesh_entries(&self, x: f64, z: f64, within: f64, every: f64, inset: f64) -> Result<Vec<MeshEntry>>;
    fn mesh_pieces(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>>;
    fn mesh_pieces_over(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>>;
    fn mesh_middle(&self, s: MeshSpot) -> Result<[f64; 3]>;
}

/// Ground that finds ways into and through the structures on it (wanderdelve_ground's navsearch.rs).
pub trait StructureGround {
    fn way_inside(&self, from: [f64; 3], to: [f64; 3], radius: f64) -> Result<(Way, bool)>;
    fn entrances_near(&self, x: f64, z: f64, by: f64) -> Result<Vec<Entrance>>;
    fn in_structure(&self, x: f64, z: f64) -> Result<bool>;
}

impl NavGround for Ground {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        Ground::at(self, x, z).map(Some) // off the tiles is sea
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        Ground::enters(self, a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        Ground::sees(self, from, to)
    }
    fn at_for(&self, x: f64, z: f64, flags: &BTreeSet<String>) -> Result<Option<Sample>> {
        Ground::at_for(self, x, z, flags).map(Some)
    }
    fn enters_for(&self, a: [f64; 3], b: [f64; 3], flags: &BTreeSet<String>) -> Result<Option<String>> {
        Ground::enters_for(self, a, b, flags)
    }
    fn sees_for(&self, from: [f64; 3], to: [f64; 3], flags: &BTreeSet<String>) -> Result<bool> {
        Ground::sees_for(self, from, to, flags)
    }
    fn has_for(&self, id: &str, at: [f64; 2], flags: &BTreeSet<String>) -> Result<bool> {
        Ground::has_for(self, id, at, flags)
    }
    fn keeper(&self) -> Option<&dyn Keeper> {
        Some(self)
    }
    fn meshes(&self) -> Option<&dyn MeshGround> {
        Some(self)
    }
    fn structures(&self) -> Option<&dyn StructureGround> {
        Some(self)
    }
    fn ready(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        Ground::mesh_ready(self, a, b)
    }
}

impl Keeper for Ground {
    fn keep(&self, name: &str, start: &mut dyn FnMut() -> KeptThing) -> KeptThing {
        Ground::keep(self, name, || start())
    }
}

impl MeshGround for Ground {
    fn mesh_at(&self, x: f64, y: f64, z: f64) -> Result<Option<MeshSpot>> {
        Ground::mesh_at(self, x, y, z)
    }
    fn mesh_floor(&self, s: MeshSpot, x: f64, z: f64) -> Result<f64> {
        Ground::mesh_floor(self, s, x, z)
    }
    fn mesh_steps(&self, s: MeshSpot) -> Result<Vec<MeshStep>> {
        Ground::mesh_steps(self, s)
    }
    fn mesh_entries(&self, x: f64, z: f64, within: f64, every: f64, inset: f64) -> Result<Vec<MeshEntry>> {
        Ground::mesh_entries(self, x, z, within, every, inset)
    }
    fn mesh_pieces(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>> {
        Ground::mesh_pieces(self, x0, z0, x1, z1)
    }
    fn mesh_pieces_over(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> Result<Vec<MeshPiece>> {
        Ground::mesh_pieces_over(self, x0, z0, x1, z1)
    }
    fn mesh_middle(&self, s: MeshSpot) -> Result<[f64; 3]> {
        Ground::mesh_middle(self, s)
    }
}

impl StructureGround for Ground {
    fn way_inside(&self, from: [f64; 3], to: [f64; 3], radius: f64) -> Result<(Way, bool)> {
        Ground::way_inside(self, from, to, radius)
    }
    fn entrances_near(&self, x: f64, z: f64, by: f64) -> Result<Vec<Entrance>> {
        Ground::entrances_near(self, x, z, by)
    }
    fn in_structure(&self, x: f64, z: f64) -> Result<bool> {
        Ground::in_structure(self, x, z)
    }
}

/// A reference to ground is that ground.
impl<T: NavGround + ?Sized> NavGround for &T {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        (**self).at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        (**self).enters(a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        (**self).sees(from, to)
    }
    fn at_for(&self, x: f64, z: f64, flags: &BTreeSet<String>) -> Result<Option<Sample>> {
        (**self).at_for(x, z, flags)
    }
    fn enters_for(&self, a: [f64; 3], b: [f64; 3], flags: &BTreeSet<String>) -> Result<Option<String>> {
        (**self).enters_for(a, b, flags)
    }
    fn sees_for(&self, from: [f64; 3], to: [f64; 3], flags: &BTreeSet<String>) -> Result<bool> {
        (**self).sees_for(from, to, flags)
    }
    fn has_for(&self, id: &str, at: [f64; 2], flags: &BTreeSet<String>) -> Result<bool> {
        (**self).has_for(id, at, flags)
    }
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        (**self).wraps()
    }
    fn keeper(&self) -> Option<&dyn Keeper> {
        (**self).keeper()
    }
    fn meshes(&self) -> Option<&dyn MeshGround> {
        (**self).meshes()
    }
    fn structures(&self) -> Option<&dyn StructureGround> {
        (**self).structures()
    }
    fn ready(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        (**self).ready(a, b)
    }
}

/// Shared ground is that ground.
impl<T: NavGround + ?Sized> NavGround for Arc<T> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        (**self).at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        (**self).enters(a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        (**self).sees(from, to)
    }
    fn at_for(&self, x: f64, z: f64, flags: &BTreeSet<String>) -> Result<Option<Sample>> {
        (**self).at_for(x, z, flags)
    }
    fn enters_for(&self, a: [f64; 3], b: [f64; 3], flags: &BTreeSet<String>) -> Result<Option<String>> {
        (**self).enters_for(a, b, flags)
    }
    fn sees_for(&self, from: [f64; 3], to: [f64; 3], flags: &BTreeSet<String>) -> Result<bool> {
        (**self).sees_for(from, to, flags)
    }
    fn has_for(&self, id: &str, at: [f64; 2], flags: &BTreeSet<String>) -> Result<bool> {
        (**self).has_for(id, at, flags)
    }
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        (**self).wraps()
    }
    fn keeper(&self) -> Option<&dyn Keeper> {
        (**self).keeper()
    }
    fn meshes(&self) -> Option<&dyn MeshGround> {
        (**self).meshes()
    }
    fn structures(&self) -> Option<&dyn StructureGround> {
        (**self).structures()
    }
    fn ready(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        (**self).ready(a, b)
    }
}

/// Ground as someone finds it: a character with `flags`, or with None anything else, for which the
/// placed objects there only for some characters aren't there. It's for straight moves and sight:
/// paths are found on the ground itself.
#[derive(Debug, Clone)]
pub struct SeenBy<G> {
    pub ground: G,
    pub flags: Option<Arc<BTreeSet<String>>>,
}

impl<G: NavGround> NavGround for SeenBy<G> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        match &self.flags {
            Some(flags) => self.ground.at_for(x, z, flags),
            None => self.ground.at(x, z),
        }
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        match &self.flags {
            Some(flags) => self.ground.enters_for(a, b, flags),
            None => self.ground.enters(a, b),
        }
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        match &self.flags {
            Some(flags) => self.ground.sees_for(from, to, flags),
            None => self.ground.sees(from, to),
        }
    }
}

/// Ground as a walker that strides walks it: it steps across a dip whose sides are too steep to
/// climb, when the far side is within its stride (stepsOver), and in a structure goes only where it's
/// wide enough for its body's radius. One that climbs as a mob walks steeper ground than a character
/// and steps up higher (wanderdelve_ground::mob_climb, wanderdelve_ground::MOB_STEP_FT). A walker's stride and
/// radius are its body's reach times STRIDE_SHARE and RADIUS_SHARE.
#[derive(Debug, Clone)]
pub struct StrideGround<G> {
    pub ground: G,
    pub stride: f64,
    pub radius: f64,
    pub mob: bool,
}

impl<G: NavGround> NavGround for StrideGround<G> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        self.ground.at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.ground.enters(a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        self.ground.sees(from, to)
    }
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        Some((
            &self.ground,
            Wrap::Stride {
                stride: self.stride,
                radius: self.radius,
                mob: self.mob,
            },
        ))
    }
}

/// Ground a walker keeps in water on, where it's aquatic, or out of it: the rest is as the edge of
/// the land to it (the Go server's keptGround, for mobs).
#[derive(Debug, Clone)]
pub struct KeptGround<G> {
    pub ground: G,
    pub aquatic: bool,
}

impl<G: NavGround> NavGround for KeptGround<G> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        let Some(s) = self.ground.at(x, z)? else {
            return Ok(None);
        };
        // No mob wades into a cave's lava.
        let mut s = s;
        if !s.pools.is_empty() {
            let burning = s.footholds.iter().any(|&h| s.lava_for(h).is_some());
            if burning {
                let footholds: Vec<f64> = s
                    .footholds
                    .iter()
                    .copied()
                    .filter(|&h| s.lava_for(h).is_none())
                    .collect();
                let kept: Vec<usize> = (0..s.floors.len())
                    .filter(|&n| s.lava_for(s.floors[n]).is_none())
                    .collect();
                s.floor_slopes = kept
                    .iter()
                    .filter_map(|&n| s.floor_slopes.get(n).copied())
                    .collect();
                s.floors = kept.iter().map(|&n| s.floors[n]).collect();
                s.footholds = footholds;
            }
        }
        let deep = !s.water.is_nan() && s.water - SWIM_DEPTH > s.ground;
        // A cave's pools, each deep where its floor is.
        let pool_deep = |s: &Sample| s.floors.iter().any(|&f| s.pool_for(f).is_some() && s.deep_for(f));
        if self.aquatic {
            return Ok((deep || pool_deep(&s)).then_some(s));
        }
        if deep {
            return Ok(None);
        }
        // Out of the water, keeping out of deep pools too: their floors and water left out.
        if pool_deep(&s) {
            let swum = |f: f64| s.pool_for(f).is_some() && s.deep_for(f);
            let deep_pools: Vec<_> = s
                .floors
                .iter()
                .filter(|&&f| swum(f))
                .filter_map(|&f| s.pool_for(f).copied())
                .collect();
            let kept: Vec<usize> = (0..s.floors.len()).filter(|&n| !swum(s.floors[n])).collect();
            s.floor_slopes = kept
                .iter()
                .filter_map(|&n| s.floor_slopes.get(n).copied())
                .collect();
            s.floors = kept.iter().map(|&n| s.floors[n]).collect();
            s.pools.retain(|w| !deep_pools.contains(w));
        }
        Ok(Some(s))
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.ground.enters(a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        self.ground.sees(from, to)
    }
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        Some((
            &self.ground,
            Wrap::Kept {
                aquatic: self.aquatic,
            },
        ))
    }
}

/// Ground that notes when a walker on it steps across a dip (stepsOver).
pub(crate) struct DipWatch<'a, G> {
    pub(crate) ground: G,
    pub(crate) dips: &'a AtomicBool,
}

impl<G: NavGround> NavGround for DipWatch<'_, G> {
    fn at(&self, x: f64, z: f64) -> Result<Option<Sample>> {
        self.ground.at(x, z)
    }
    fn enters(&self, a: [f64; 3], b: [f64; 3]) -> Result<Option<String>> {
        self.ground.enters(a, b)
    }
    fn sees(&self, from: [f64; 3], to: [f64; 3]) -> Result<bool> {
        self.ground.sees(from, to)
    }
    fn wraps(&self) -> Option<(&dyn NavGround, Wrap<'_>)> {
        Some((&self.ground, Wrap::DipWatch(self.dips)))
    }
}
