//! What stands in the tiles: the trees and objects placed in them (client/src/v2/standing.js), each
//! at the height it stands at, and the objects placed by hand that structures bring, found near a
//! place by the bins they're sorted into (things.rs).

use std::f64::consts::PI;
use std::sync::Arc;

use crate::kinds::{KINDS_PATH, KindEntry, Kinds, STOCK_KINDS, read_kinds_file};
use crate::placements::{Placement, placement_blocking};
use crate::slabs::SLAB_REACH_FT;
use crate::solids::{GroundAt, PlacedSolid, SolidPlacement, low_ceiling};
use crate::things::{Blocking, Thing, ThingBins};
use crate::{EMPTY_FT, Ground, Result, STEP_FT, TILE_FT, max_climb};
use wanderdelve_world::source::Source;

/// How tall a walker is, for what's in their way.
pub const HEAD_FT: f64 = 6.0;

/// A package World's object: its size and solid, as its definition keeps them, and its tags.
pub(crate) type PackageObject = (Arc<KindEntry>, Arc<Vec<String>>);

impl Ground {
    /// The world's own objects' sizes, by type, from its objects/kinds.json, none where it hasn't
    /// one.
    fn world_kinds(&self) -> Result<Arc<Kinds>> {
        self.kinds.get(&(), || match self.source.asset(KINDS_PATH) {
            Some(data) => Ok(Arc::new(read_kinds_file(&data)?)),
            None => Ok(Arc::default()),
        })
    }

    /// The key an object kind is known by in this world. In a package World it's `<slug>:<id>`,
    /// the package that has the object and its id there: from `<slug>:<id>` itself, a bare id
    /// (the World's own), or `built:<id>`, as world files and the built-in data name an object,
    /// in whichever of its packages has it. In world files it's the kind as it is. None where a
    /// package World has no such object.
    pub fn object_key(&self, kind: &str) -> Option<String> {
        let Source::Package(world) = &*self.source else {
            return Some(kind.to_string());
        };
        let found = self.object_keys.get(&kind.to_string(), || {
            let has = |slug: &str, id: &str| {
                world.set.get(slug).is_some_and(|m| {
                    matches!(
                        wanderdelve_source::assets::meta(&m.folder, "objects", id),
                        Ok(Some(_))
                    )
                })
            };
            let found = match kind.strip_prefix("built:") {
                Some(id) => world
                    .set
                    .members()
                    .iter()
                    .find(|m| has(m.slug(), id))
                    .map(|m| (m.slug(), id)),
                None => world
                    .set
                    .resolve(&world.slug, kind)
                    .ok()
                    .filter(|(slug, id)| has(slug, id)),
            };
            Ok(found.map(|(slug, id)| format!("{slug}:{id}")))
        });
        found.ok().flatten()
    }

    /// A package World's object of kind `kind`: its size and solid, as its definition keeps them,
    /// and its tags, as its metadata has them. None in world files, or for an object it hasn't.
    pub(crate) fn package_object(&self, kind: &str) -> Result<Option<PackageObject>> {
        let Source::Package(world) = &*self.source else {
            return Ok(None);
        };
        let Some(key) = self.object_key(kind) else {
            return Ok(None);
        };
        self.objects.get(&key, || {
            let Some((slug, id)) = key.split_once(':') else {
                return Ok(None);
            };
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

    /// A package World's object of kind `kind`'s tags, as its metadata has them; None in world
    /// files, where the stock objects' tags are built in, or for an object it hasn't.
    pub fn package_object_tags(&self, kind: &str) -> Option<Vec<String>> {
        let (_, tags) = self.package_object(kind).ok()??;
        Some(tags.to_vec())
    }

    /// Object kind `kind`'s size: a package's object's, in a package World; else a built-in one's,
    /// or the world's own, if either has it.
    pub(crate) fn built_kind(&self, kind: &str) -> Result<Option<Arc<KindEntry>>> {
        if matches!(&*self.source, Source::Package(_)) {
            return Ok(self.package_object(kind)?.map(|(entry, _)| entry));
        }
        if let Some(k) = STOCK_KINDS.get(kind) {
            return Ok(Some(k.clone()));
        }
        Ok(self.world_kinds()?.get(kind).cloned())
    }

    /// The object, trees among them, a placement is (client/src/v2/standing.js placedThing), or
    /// None for a kind this server doesn't know: its footprint and height at its scale, from its
    /// kind's (kinds.rs).
    pub(crate) fn placed_thing(&self, p: &Placement) -> Result<Option<Thing>> {
        let Some(kind) = self.built_kind(&p.kind)? else {
            return Ok(None);
        };
        Ok(Some(Thing {
            kind: p.kind.clone(),
            x: p.x,
            z: p.z,
            yaw: p.yaw,
            scale: p.scale,
            footprint: kind.footprint.scaled(p.scale),
            height: kind.height * p.scale,
            y: if p.absolute { p.y } else { 0.0 },
            lift: if p.absolute { 0.0 } else { p.y },
            absolute: p.absolute,
            solid: kind.solid(),
            blocking: placement_blocking(p, kind.solid.as_ref()),
            looks: p.looks().map(Arc::new),
            night: p.night_light(),
            ..Default::default()
        }))
    }

    /// What's placed in tile (tx, tz) (client/src/v2/standing.js standingIn). What's under slabs,
    /// on roads and at caves' mouths was taken away as they were placed
    /// (client/src/model/givingWay.js).
    pub(crate) fn fill(&self, tx: i64, tz: i64) -> Result<Arc<ThingBins>> {
        self.filled.get(&(tx, tz), || {
            let Some(placed) = self.with_tile(tx, tz, |t| t.placed.clone())? else {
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

    /// What fill finds in a tile the first time it's asked: the trees and objects placed in it, and
    /// those placed in cave networks that stand in it, `caved`, each at its height.
    fn fill_tile(&self, placed: &[Placement], caved: &[Placement]) -> Result<Vec<Thing>> {
        let mut things = Vec::new();
        for (n, p) in placed.iter().chain(caved).enumerate() {
            let Some(mut th) = self.placed_thing(p)? else {
                continue;
            };
            th.in_tile = true;
            th.bottom = self.placed_bottom(&th)?;
            th.seated = true;
            if th.blocking == Blocking::Low
                && let Some(solid) = &th.solid
            {
                // One in a cave has none of the continent's ground under it: its floor's where it
                // stands.
                let ground = |x: f64, z: f64| self.height_at(x, z);
                let ground: Option<&GroundAt> = if n < placed.len() { Some(&ground) } else { None };
                th.ceiling = low_ceiling(th.x, th.z, solid.reach * th.scale_or_one(), th.bottom, ground)?;
            }
            things.push(th);
        }
        Ok(things)
    }

    /// The height a tree or object placed in a tile stands at: its own when it's absolute, or else
    /// the lowest ground round its trunk or footprint, each lifted by its lift
    /// (client/src/create/scatter.js fill). Ground off the tiles, past the world's edge, isn't
    /// counted, so one on the edge stands on the ground there is.
    pub(crate) fn placed_bottom(&self, t: &Thing) -> Result<f64> {
        if t.seated {
            return Ok(t.bottom);
        }
        if t.absolute {
            return Ok(t.y);
        }
        Ok(self.ground_bottom(t)? + t.lift)
    }

    /// Where placed_bottom stands a thing on the ground, before its lift: the lowest ground there
    /// is round it, or 0 with none.
    fn ground_bottom(&self, t: &Thing) -> Result<f64> {
        let reach = t.footprint.seat_reach();
        let mut low = f64::INFINITY;
        for k in 0..=8 {
            let (mut px, mut pz) = (t.x, t.z);
            if k > 0 {
                let a = (k - 1) as f64 * PI / 4.0;
                px += a.cos() * reach;
                pz += a.sin() * reach;
            }
            if let Some(h) = self.height_at(px, pz)? {
                low = low.min(h);
            }
        }
        Ok(if low.is_finite() { low } else { 0.0 })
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

    /// The trees and objects within `by` feet of (x, z): all those placed in tiles, and those
    /// placed by hand that `keep` wants, told the height they stand at.
    pub(crate) fn things_around(
        &self,
        x: f64,
        z: f64,
        by: f64,
        keep: impl Fn(&Thing, f64) -> bool,
    ) -> Result<Vec<Thing>> {
        let mut out = Vec::new();
        let near = |t: &Thing| {
            let r = t.footprint.reach();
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
                    if near(t) {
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
        let in_reach = |t: &Thing, bottom: f64| bottom < high + HEAD_FT && bottom + t.height > low + STEP_FT;
        let mut out = Vec::new();
        for t in self.things_around(x, z, by, in_reach)? {
            if t.in_tile && !in_reach(&t, self.placed_bottom(&t)?) {
                continue;
            }
            out.push(t);
        }
        Ok(out)
    }

    /// The solids of the things round (x, z) reaching over it, each standing where it does, for
    /// `f` to look at.
    pub(crate) fn each_solid_at(&self, x: f64, z: f64, mut f: impl FnMut(&PlacedSolid)) -> Result<()> {
        for t in self.things_around(x, z, 0.0, |t, _| t.solid.is_some())? {
            let Some(solid) = &t.solid else { continue };
            if (t.x - x).hypot(t.z - z) > solid.reach * t.scale_or_one() {
                continue;
            }
            let bottom = self.thing_bottom(&t)?;
            f(&t.standing(solid, bottom));
        }
        Ok(())
    }
}

impl Thing {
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
                scale: self.scale,
                through: self.blocking == Blocking::None,
                ceiling: (self.blocking == Blocking::Low && self.seated).then_some(self.ceiling),
                ..Default::default()
            },
        )
    }
}
