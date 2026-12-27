//! What stands in the tiles: the trees and objects placed in them (client/src/v2/standing.js), each
//! at the height it stands at, and the objects placed by hand that structures bring, found near a
//! place by the bins they're sorted into (things.rs).

use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::sync::Arc;

use crate::grid_tiles::placement_of;
use crate::kinds::KindEntry;
use crate::placements::{Looks, Placement, placement_blocking};
use crate::slabs::SLAB_REACH_FT;
use crate::solids::{GroundAt, PlacedSolid, SolidBody, SolidPlacement, low_ceiling};
use crate::things::{Blocking, OnlyFor, Thing, ThingBins, Who};
use crate::{EMPTY_FT, Ground, Result, SIGHT_EYE_FT, STEP_FT, TILE_FT, max_climb};

/// How tall a walker is, for what's in their way.
pub const HEAD_FT: f64 = 6.0;

/// The longest chain a Linkstone hangs by, in feet: with a ceiling further up than this it has only its
/// own.
const LONGEST_CHAIN_FT: f64 = 60.0;

/// A World's object: its size and solid, as its definition keeps them, and its tags.
pub(crate) type PackageObject = (Arc<KindEntry>, Arc<Vec<String>>);

impl Ground {
    /// The key an object kind is known by in this world, `<slug>:<id>`, the package that has the
    /// object and its id there: from `<slug>:<id>` itself or a bare id (the World's own).
    /// None where the World has no such object.
    pub fn object_key(&self, kind: &str) -> Option<String> {
        let found = self.object_keys.get(&kind.to_string(), || {
            Ok(self.source.object_key_from(&self.at.slug, kind))
        });
        found.ok().flatten()
    }

    /// The key object kind `kind` is known by here, as `object_key` gives it, or the kind as it
    /// is for an object a World hasn't: what its placements are told apart by.
    pub fn kind_key(&self, kind: &str) -> String {
        self.object_key(kind).unwrap_or_else(|| kind.to_string())
    }

    /// The World's object of kind `kind`: its size and solid, as its definition keeps them, and
    /// its tags, as its metadata has them. None for an object it hasn't.
    pub(crate) fn package_object(&self, kind: &str) -> Result<Option<PackageObject>> {
        let world = &*self.source;
        let Some(key) = self.object_key(kind) else {
            return Ok(None);
        };
        self.objects.get(&key, || {
            if let Some(definition) = wanderdelve_world::linkstones::built_in(&key) {
                let entry: KindEntry =
                    serde_json::from_str(definition).map_err(|e| crate::Error::new(format!("{key}: {e}")))?;
                return Ok(Some((Arc::new(entry), Arc::default())));
            }
            let Some(slug) = wanderdelve_source::names::package_of(&key) else {
                return Ok(None);
            };
            let id = wanderdelve_source::names::own_id(&key);
            let Some(member) = world.set.get(slug) else {
                return Ok(None);
            };
            let Some(asset) = wanderdelve_source::assets::read_one(&member.folder, "objects", id)? else {
                return Ok(None);
            };
            let entry: KindEntry = serde_json::from_slice(&asset.bytes)
                .map_err(|e| crate::Error::new(format!("object {key}: {e}")))?;
            let tags = asset
                .meta
                .get("tags")
                .and_then(|t| t.as_array())
                .map(|t| t.iter().filter_map(|t| t.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            Ok(Some((Arc::new(entry), Arc::new(tags))))
        })
    }

    /// The World's object of kind `kind`'s tags, as its metadata has them; None for an object it
    /// hasn't.
    pub fn package_object_tags(&self, kind: &str) -> Option<Vec<String>> {
        let (_, tags) = self.package_object(kind).ok()??;
        Some(tags.to_vec())
    }

    /// Object kind `kind`'s size, as the package that has it defines it.
    pub(crate) fn built_kind(&self, kind: &str) -> Result<Option<Arc<KindEntry>>> {
        Ok(self.package_object(kind)?.map(|(entry, _)| entry))
    }

    /// The object, trees among them, a placement is (client/src/v2/standing.js placedThing), or
    /// None for a kind this server doesn't know: its footprint and height at its scale, from its
    /// kind's (kinds.rs), its scale its placement's times its kind's size where it stands.
    pub(crate) fn placed_thing(&self, p: &Placement) -> Result<Option<Thing>> {
        let Some(kind) = self.built_kind(&p.kind)? else {
            return Ok(None);
        };
        let mut t = Thing::of(p, &kind);
        t.only_for = p.present().map(|mut present| {
            // Its flags as the World names them.
            for flag in present.having.iter_mut().chain(&mut present.unless) {
                *flag = self.source.as_seen(&self.at.slug, flag);
            }
            Arc::new(OnlyFor {
                id: p.id.clone(),
                present,
            })
        });
        Ok(Some(t))
    }

    /// The object `p` is, stood where it would be placed by hand: at its own height when it's
    /// absolute, or else on the slab or ground under it. None for a kind there's none of.
    pub fn stood(&self, p: &Placement) -> Result<Option<Thing>> {
        let Some(mut t) = self.placed_thing(p)? else {
            return Ok(None);
        };
        if !p.absolute {
            t.y = f64::NAN;
        }
        t.bottom = self.object_y(&t)? + t.lift;
        t.seated = true;
        Ok(Some(t))
    }

    /// The object standing at (x, z), placed in a tile or brought by a structure, stood at its
    /// bottom, or None where there's none.
    pub fn placed_at(&self, x: f64, z: f64) -> Result<Option<Thing>> {
        self.standing_at(x, z, Who::Anyone)
    }

    /// As `placed_at`, of the objects there for a character with `flags`.
    pub fn placed_at_for(&self, x: f64, z: f64, flags: &BTreeSet<String>) -> Result<Option<Thing>> {
        self.standing_at(x, z, Who::With(flags))
    }

    fn standing_at(&self, x: f64, z: f64, who: Who) -> Result<Option<Thing>> {
        const SAME_FT: f64 = 0.05;
        let here = |t: &Thing| (t.x - x).abs() <= SAME_FT && (t.z - z).abs() <= SAME_FT;
        let Some(mut t) = self
            .things_around(x, z, 1.0, who, |_, _| true)?
            .into_iter()
            .find(here)
        else {
            return Ok(None);
        };
        t.bottom = self.thing_bottom(&t)?;
        Ok(Some(t))
    }

    /// Whether placed object `id`, standing at (x, z), is there for a character with `flags`.
    pub fn has_for(&self, id: &str, [x, z]: [f64; 2], flags: &BTreeSet<String>) -> Result<bool> {
        let near = self.things_around(x, z, 1.0, Who::Anyone, |_, _| true)?;
        let found = near
            .iter()
            .find(|t| t.only_for.as_ref().is_some_and(|o| o.id == id));
        Ok(found.is_none_or(|t| Who::With(flags).finds(t)))
    }

    /// What's placed in tile (tx, tz) (client/src/v2/standing.js standingIn). What's under slabs,
    /// on roads and at caves' mouths was taken away as they were placed
    /// (client/src/model/givingWay.js).
    pub(crate) fn fill(&self, tx: i64, tz: i64) -> Result<Arc<ThingBins>> {
        self.filled.get(&(tx, tz), || {
            let Some(placed) = self.placed_in_tile(tx, tz)? else {
                return Ok(Arc::default());
            };
            let caved = self.cave_objects_in(tx, tz)?;
            Ok(Arc::new(ThingBins::new(self.fill_tile(&placed, &caved)?)))
        })
    }

    /// The trees and objects standing in tile (tx, tz), each seated at its bottom.
    pub fn things_in_tile(&self, tx: i64, tz: i64) -> Result<Vec<Thing>> {
        Ok(self.fill(tx, tz)?.things.clone())
    }

    /// What's placed in tile (tx, tz): its trees and objects, and the holders of its Linkstones with
    /// the stones in them, each at its height. None for no tile with nothing in it.
    pub(crate) fn placed_in_tile(&self, tx: i64, tz: i64) -> Result<Option<Vec<Placement>>> {
        let placed = self.with_tile(tx, tz, |t| t.placed.clone())?;
        let stones = self
            .linkstones
            .get(&(), || Ok(Arc::new(self.read_linkstones()?)))?;
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        let mut here = stones
            .iter()
            .filter(|p| (tile(p.x), tile(p.z)) == (tx, tz))
            .peekable();
        if placed.is_none() && here.peek().is_none() {
            return Ok(None);
        }
        let mut out = placed.unwrap_or_default();
        out.extend(here.cloned());
        Ok(Some(out))
    }

    /// The holders of the Linkstones here, as placements, and the chains of those hung from a ceiling.
    fn read_linkstones(&self) -> Result<Vec<Placement>> {
        use wanderdelve_world::dungeons::Place;
        use wanderdelve_world::linkstones::{CHAIN, CHAIN_FROM_FT, CHAIN_FT, Holder};
        let here = match &self.dungeon {
            Some(dungeon) => Place::Dungeon(dungeon.id.clone()),
            None => Place::of_land(&self.source, &self.continent),
        };
        if self.layer() != crate::Layer::Play {
            return Ok(Vec::new());
        }
        let all = wanderdelve_world::linkstones::linkstones(&self.source);
        let stones = all.into_iter().filter(|s| s.place == here);
        let mut out = Vec::new();
        for s in stones {
            let [x, y, z] = s.at;
            let at = |kind: &str, y: f64| Placement {
                kind: kind.into(),
                x,
                y,
                z,
                yaw: s.yaw,
                scale: 1.0,
                absolute: true,
                ..Default::default()
            };
            out.push(at(s.holder.kind(), y));
            let from = y + CHAIN_FROM_FT;
            let ceiling = match s.holder {
                Holder::Chains => self.ceiling_over([x, from, z], LONGEST_CHAIN_FT)?,
                _ => None,
            };
            if let Some(top) = ceiling {
                // Down from the ceiling, so the last length, not the first, is the one that overlaps.
                let lengths = ((top - from) / CHAIN_FT).ceil().max(0.0) as usize;
                out.extend((1..=lengths).map(|n| at(CHAIN, (top - CHAIN_FT * n as f64).max(from))));
            }
        }
        Ok(out)
    }

    /// What fill finds in a tile the first time it's asked: the trees and objects placed in it, and
    /// those placed in cave networks that stand in it, `caved`, each at its height.
    fn fill_tile(&self, placed: &[Placement], caved: &[Placement]) -> Result<Vec<Thing>> {
        let mut things = Vec::new();
        for (n, p) in placed.iter().chain(caved).enumerate() {
            let Some(mut th) = self.placed_thing(p)? else {
                continue;
            };
            th.seat(&|x, z| self.height_at(x, z), n >= placed.len())?;
            things.push(th);
        }
        Ok(things)
    }

    /// The height a tree or object placed in a tile stands at (Thing::bottom_on).
    pub(crate) fn placed_bottom(&self, t: &Thing) -> Result<f64> {
        t.bottom_on(&|x, z| self.height_at(x, z))
    }

    /// The height an object placed by hand stands at: its own, or on the slab under it, or on the
    /// lowest ground under it (client/src/create/things.js objectY).
    pub(crate) fn object_y(&self, t: &Thing) -> Result<f64> {
        if !t.y.is_nan() {
            return Ok(t.y);
        }
        let ground = |x: f64, z: f64| -> Result<f64> { Ok(self.height_at(x, z)?.unwrap_or(EMPTY_FT)) };
        let here = ground(t.x, t.z)?;
        let mut stand = here;
        self.each_slab_near(t.x, t.z, 0.0, |slab| {
            for top in slab.footholds(t.x, t.z, max_climb()) {
                stand = stand.max(top);
            }
        })?;
        if stand > here {
            return Ok(stand);
        }
        let reach = t.footprint.seat_reach();
        let mut low = here;
        for d in [[reach, 0.0], [-reach, 0.0], [0.0, reach], [0.0, -reach]] {
            low = low.min(ground(t.x + d[0], t.z + d[1])?);
        }
        Ok(low)
    }

    /// The height a thing stands at: one placed in a tile as placed_bottom has it, one placed by
    /// hand as object_y does.
    pub(crate) fn thing_bottom(&self, t: &Thing) -> Result<f64> {
        if t.in_tile {
            self.placed_bottom(t)
        } else {
            self.object_y(t)
        }
    }

    /// The trees and objects within `by` feet of (x, z) that `who` finds there: all those placed in
    /// tiles, and those placed by hand that `keep` wants, told the height they stand at.
    pub(crate) fn things_around(
        &self,
        x: f64,
        z: f64,
        by: f64,
        who: Who,
        keep: impl Fn(&Thing, f64) -> bool,
    ) -> Result<Vec<Thing>> {
        let mut out = Vec::new();
        let near = |t: &Thing| {
            let r = t.reach();
            (t.x - x).abs() <= by + r && (t.z - z).abs() <= by + r
        };
        // A tile's things stand in it, but can reach into the next, and an object can stand up to
        // SLAB_REACH_FT from the plate it's placed in. Bins find just those that come near.
        let tile = |v: f64| (v / TILE_FT).floor() as i64;
        for tz in tile(z - by) - 1..=tile(z + by) + 1 {
            for tx in tile(x - by) - 1..=tile(x + by) + 1 {
                let filled = self.fill(tx, tz)?;
                for i in filled.near(x, z, by) {
                    let t = &filled.things[i as usize];
                    if near(t) && who.finds(t) {
                        out.push(t.clone());
                    }
                }
            }
        }
        for p in self.plates_near(x, z, by + SLAB_REACH_FT)? {
            for i in p.objects.near(x, z, by) {
                let t = &p.objects.things[i as usize];
                if !near(t) || t.footprint.open > 0.0 {
                    continue;
                }
                let bottom = p.bottoms.get(&i, || self.object_y(t))?;
                if keep(t, bottom) {
                    out.push(t.clone());
                }
            }
        }
        Ok(out)
    }

    /// The trees and objects within `by` feet of (x, z) in the way of a walker whose feet are
    /// anywhere from low to high: those reaching over a step above the lowest feet and under the
    /// highest head, so what grows in a gorge doesn't hold back who crosses the bridge over it.
    pub(crate) fn things_between(&self, x: f64, z: f64, by: f64, low: f64, high: f64) -> Result<Vec<Thing>> {
        self.things_between_for(x, z, by, [low, high], Who::NoOne)
    }

    /// The same, as `who` finds them.
    pub(crate) fn things_between_for(
        &self,
        x: f64,
        z: f64,
        by: f64,
        [low, high]: [f64; 2],
        who: Who,
    ) -> Result<Vec<Thing>> {
        let in_reach = |t: &Thing, bottom: f64| t.in_reach(bottom, low, high);
        let mut out = Vec::new();
        for t in self.things_around(x, z, by, who, in_reach)? {
            if t.in_tile && !in_reach(&t, self.placed_bottom(&t)?) {
                continue;
            }
            out.push(t);
        }
        Ok(out)
    }

    /// The solids of the things round (x, z) that `who` finds there, reaching over it, each standing where it does, for
    /// `f` to look at.
    pub(crate) fn each_solid_at(
        &self,
        x: f64,
        z: f64,
        who: Who,
        mut f: impl FnMut(&PlacedSolid),
    ) -> Result<()> {
        for t in self.things_around(x, z, 0.0, who, |t, _| t.solid.is_some())? {
            let Some(solid) = &t.solid else { continue };
            if (t.x - x).hypot(t.z - z) > t.leaning(solid.reach * t.scale_or_one()) {
                continue;
            }
            let bottom = self.thing_bottom(&t)?;
            f(&t.standing(solid, bottom));
        }
        Ok(())
    }
}

/// The lowest ground at (x, z) and at eight spots `reach` ft round it, which is what a tree or
/// object stands on, or None where there's none at any.
pub fn lowest_round(x: f64, z: f64, reach: f64, ground: &GroundAt) -> Result<Option<f64>> {
    let mut low = f64::INFINITY;
    for k in 0..=8 {
        let (mut px, mut pz) = (x, z);
        if k > 0 {
            let a = (k - 1) as f64 * PI / 4.0;
            px += a.cos() * reach;
            pz += a.sin() * reach;
        }
        if let Some(h) = ground(px, pz)? {
            low = low.min(h);
        }
    }
    Ok(low.is_finite().then_some(low))
}

/// For a tilted object without a solid, its footprint pushed up its height as one, so it stands
/// in the way as it leans; None for one upright, which its footprint does as well and sooner.
pub(crate) fn tilted_footprint(
    tilt: f64,
    footprint: &crate::things::Footprint,
    height: f64,
) -> Option<Arc<crate::solids::ObjectSolid>> {
    (tilt != 0.0)
        .then(|| crate::solids::ObjectSolid::from_footprint(footprint, height))
        .flatten()
        .map(Arc::new)
}

impl Thing {
    /// What placement `p` of an object of `kind` is: its footprint and height at its scale, its
    /// placement's times its kind's size where it stands, for as many segments as it has.
    fn of(p: &Placement, kind: &KindEntry) -> Thing {
        let scale = p.scale * kind.size_at(p.x, p.z);
        let (footprint, height) = (kind.footprint_of(p.segments), kind.height_of(p.segments));
        Thing {
            kind: p.kind.clone(),
            x: p.x,
            z: p.z,
            yaw: p.yaw,
            tilt: p.tilt,
            spin: p.spin,
            scale,
            footprint: footprint.scaled(scale),
            height: height * scale,
            y: if p.absolute { p.y } else { 0.0 },
            lift: if p.absolute { 0.0 } else { p.y },
            absolute: p.absolute,
            solid: kind
                .solid_of(p.segments)
                .or_else(|| tilted_footprint(p.tilt, &footprint, height)),
            blocking: placement_blocking(p, kind.solid.as_ref()),
            looks: p.looks().map(Arc::new),
            night: p.night_light(),
            ..Default::default()
        }
        .upright_spin_in_yaw()
    }

    /// How a package's placement `p` says it looks beyond its kind, and whether its light shines only
    /// at night.
    pub fn own_looks(p: &wanderdelve_source::Placement) -> (Option<Arc<Looks>>, Option<bool>) {
        let p = placement_of(p);
        (p.looks().map(Arc::new), p.night_light())
    }

    /// What a package's placement `p` of an object of `kind` is, standing on the ground `ground`
    /// gives, or in a cave.
    pub fn standing_on(
        p: &wanderdelve_source::Placement,
        kind: &KindEntry,
        ground: &GroundAt,
        in_cave: bool,
    ) -> Result<Thing> {
        let mut t = Thing::of(&placement_of(p), kind);
        t.seat(ground, in_cave)?;
        Ok(t)
    }

    /// Stands one placed in a tile on `ground`, and works out how high a low-blocking one is in the
    /// way.
    fn seat(&mut self, ground: &GroundAt, in_cave: bool) -> Result<()> {
        self.in_tile = true;
        self.bottom = self.bottom_on(ground)?;
        self.seated = true;
        if self.blocking == Blocking::Low
            && let Some(solid) = &self.solid
        {
            // One in a cave has none of the continent's ground under it: its floor's where it
            // stands.
            let ground = (!in_cave).then_some(ground);
            let reach = solid.reach * self.scale_or_one();
            self.ceiling = low_ceiling(self.x, self.z, reach, self.bottom, ground)?;
        }
        Ok(())
    }

    /// The height a tree or object placed in a tile stands at on `ground`: its own when it's
    /// absolute, or else the lowest ground round its trunk or footprint, each lifted by its lift
    /// (client/src/create/scatter.js fill). Ground off the tiles, past the world's edge, isn't
    /// counted, so one on the edge stands on the ground there is, or at 0 with none.
    fn bottom_on(&self, ground: &GroundAt) -> Result<f64> {
        if self.seated {
            return Ok(self.bottom);
        }
        if self.absolute {
            return Ok(self.y);
        }
        let low = lowest_round(self.x, self.z, self.footprint.seat_reach(), ground)?;
        Ok(low.unwrap_or(0.0) + self.lift)
    }

    /// Whether, its bottom at `bottom`, it's in the way of a walker whose feet are anywhere from
    /// low to high.
    fn in_reach(&self, bottom: f64, low: f64, high: f64) -> bool {
        bottom < high + HEAD_FT && bottom + self.height > low + STEP_FT
    }

    /// Whether the move from a to b runs into it, its bottom at `bottom`, looked at every half
    /// foot, or finer for a solid with a part thinner than a foot, so it's never stepped through.
    /// One starting in it can walk out.
    pub(crate) fn stops(&self, bottom: f64, a: [f64; 3], b: [f64; 3]) -> bool {
        let thin = self
            .solid
            .as_ref()
            .map_or(0.0, |s| s.thinnest * self.scale_or_one());
        let look = if thin > 0.0 {
            (thin / 2.0).clamp(0.05, 0.5)
        } else {
            0.5
        };
        let steps = ((b[0] - a[0]).hypot(b[2] - a[2]) / look).ceil() as usize;
        let along = |u: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * u);
        let mut on_the_way = (1..=steps).map(|n| along(n as f64 / steps as f64));
        let Some(solid) = &self.solid else {
            return !self.inside(a[0], a[2])
                && (self.crosses(a[0], a[2], b[0], b[2]) || on_the_way.any(|[x, _, z]| self.inside(x, z)));
        };
        // From a step over the feet up to the eyes.
        let placed = self.standing(solid, bottom);
        let body = |[x, y, z]: [f64; 3]| SolidBody {
            x,
            z,
            radius: 0.0,
            ground: y + STEP_FT,
            top: y + SIGHT_EYE_FT,
        };
        let from = body(a);
        on_the_way.any(|p| !placed.moves_into(from, body(p)).is_empty())
    }

    /// Its solid standing where it does, its bottom at `bottom`, as its blocking says: none of it
    /// in a walker's way, or a low-blocking one's only up to its ceiling.
    pub(crate) fn standing<'a>(&self, solid: &'a crate::solids::ObjectSolid, bottom: f64) -> PlacedSolid<'a> {
        PlacedSolid::new(
            solid,
            SolidPlacement {
                x: self.x,
                y: bottom,
                z: self.z,
                yaw: self.yaw,
                tilt: self.tilt,
                spin: self.spin,
                scale: self.scale,
                through: self.blocking == Blocking::None,
                ceiling: (self.blocking == Blocking::Low && self.seated).then_some(self.ceiling),
                ..Default::default()
            },
        )
    }
}

/// Things round a place that isn't read from a world's files, each standing where it does, to find
/// those in a walker's way as the game does.
#[derive(Debug, Default)]
pub struct Standing(ThingBins);

impl Standing {
    /// `things`, each from `Thing::standing_on`, or a structure's own from `PlacedStructure::objects`.
    pub fn new(things: Vec<Thing>) -> Standing {
        Standing(ThingBins::new(things))
    }

    /// The kind of the first that stops the move from a to b, feet, or None.
    pub fn stops(&self, a: [f64; 3], b: [f64; 3]) -> Option<&str> {
        let (x, z) = ((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0);
        let by = (b[0] - a[0]).hypot(b[2] - a[2]) / 2.0;
        let near = self.0.near(x, z, by);
        let mut things = near.iter().map(|&i| &self.0.things[i as usize]);
        let stops = |t: &&Thing| {
            let bottom = if t.seated { t.bottom } else { t.y };
            t.in_reach(bottom, b[1], b[1]) && t.stops(bottom, a, b)
        };
        things.find(stops).map(|t| t.kind.as_str())
    }
}
