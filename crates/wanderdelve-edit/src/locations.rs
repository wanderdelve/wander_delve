//! Locations, as the old browser editor's Locations tool drew them (`create/locationTool.js`,
//! `model/locationRegions.js`): named places in a zone, the Land's locations records, each holding
//! its own outline and its region's (`regions.rs`). Locations never overlap: one drawn or reshaped
//! over another is cut back to where that one ends. Whenever a location or its zone changes, the
//! regions of the zones it was and is in grow again, unless a zone keeps its regions
//! (`regionsProtected`), as it does once they're edited by hand. Then a new location takes its
//! region out of the one it's put down in, and a location taken away gives its region to the
//! neighbour it shares the longest edge with.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Editing;
use crate::building::{Identified, new_id};
use crate::outlines::{Outline, clip_outline, inside, snap_outline};
use crate::regions::{
    Regions, add_boundary, cut_out, grow_regions, longest_neighbour, move_boundary, regions_trouble,
    remove_boundary, share_points, union_ring,
};
use crate::zones::Zone;

/// The Land records locations are.
pub const KIND: &str = "locations";
/// The field a zone keeps its regions as they are with.
pub const PROTECTED: &str = "regionsProtected";

/// A location, as its record holds it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Location {
    pub id: String,
    /// What play calls it as you walk into it.
    #[serde(default)]
    pub name: String,
    /// Its outline's corners, [x, z] ft.
    pub points: Outline,
    /// Its region's, grown round it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub region: Outline,
    /// Its scores, lore and anything else, as they are.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Identified for Location {
    fn id(&self) -> &str {
        &self.id
    }
}

/// The middle of an outline's corners.
fn middle(points: &[[f64; 2]]) -> [f64; 2] {
    let n = points.len().max(1) as f64;
    [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    ]
}

fn protected(zone: &Zone) -> bool {
    zone.rest.get(PROTECTED).and_then(Value::as_bool) == Some(true)
}

impl Editing {
    /// The Land's locations, in id order.
    pub fn locations(&self) -> Vec<Location> {
        self.package.lands[&self.land]
            .records
            .of(KIND)
            .filter_map(|(id, r)| {
                let mut l: Location = serde_json::from_value(Value::Object(r.clone())).ok()?;
                l.id = id.to_string();
                Some(l)
            })
            .collect()
    }

    /// The location with id `id`.
    pub fn location(&self, id: &str) -> Result<Location, String> {
        self.locations()
            .into_iter()
            .find(|l| l.id == id)
            .ok_or_else(|| format!("there's no location {id}"))
    }

    /// The zone a location's in: the one its outline's middle is inside.
    pub fn zone_of(&self, points: &[[f64; 2]]) -> Option<Zone> {
        let at = middle(points);
        self.zones().into_iter().find(|z| inside(&z.points, at))
    }

    /// The locations in zone `zone`.
    pub fn locations_in(&self, zone: &Zone) -> Vec<Location> {
        self.locations()
            .into_iter()
            .filter(|l| l.points.len() >= 3 && inside(&zone.points, middle(&l.points)))
            .collect()
    }

    fn fit_location(&self, points: &[[f64; 2]], except: Option<&str>) -> Result<Outline, String> {
        if points.len() < 3 || points.iter().flatten().any(|v| !v.is_finite()) {
            return Err("a location's outline needs three corners or more, [x, z] each".into());
        }
        let others: Vec<Outline> = self
            .locations()
            .into_iter()
            .filter(|l| Some(l.id.as_str()) != except && l.points.len() >= 3)
            .map(|l| l.points)
            .collect();
        let snapped = snap_outline(points, &others);
        Ok(clip_outline(&snapped, &others, "location")?.0)
    }

    /// Grows the regions of the locations in each zone with ids `zones` again, but those that keep
    /// theirs, and takes away the region of a location in no zone.
    pub fn grow_regions(&mut self, zones: &[String]) -> Result<(), String> {
        let all = self.zones();
        let mut changed = Vec::new();
        for zone in all.iter().filter(|z| zones.contains(&z.id) && !protected(z)) {
            let mine = self.locations_in(zone);
            let outlines: Vec<(String, Outline)> =
                mine.iter().map(|l| (l.id.clone(), l.points.clone())).collect();
            let terrain = self.terrain.clone();
            let sample = move |x: f64, z: f64| {
                (
                    terrain.height_at(x, z).unwrap_or(0.0),
                    terrain.water_at(x, z).is_some(),
                )
            };
            let grown = grow_regions(&zone.points, &outlines, &sample);
            for mut l in mine {
                let region = grown.get(&l.id).cloned().unwrap_or_default();
                if region != l.region {
                    l.region = region;
                    changed.push(l);
                }
            }
        }
        for mut l in self.locations() {
            if !l.region.is_empty() && !all.iter().any(|z| inside(&z.points, middle(&l.points))) {
                l.region.clear();
                changed.push(l);
            }
        }
        if changed.is_empty() {
            return Ok(());
        }
        self.put_rows(KIND, &changed, &[])
    }

    /// Draws a location named `name` round `points`, cut back to where the locations there end,
    /// and grows its zone's regions again; in a zone that keeps its regions, its region's its
    /// outline, taken out of the one it's put down in. Gives it as drawn.
    pub fn add_location(&mut self, name: &str, points: &[[f64; 2]]) -> Result<Location, String> {
        let points = self.fit_location(points, None)?;
        let mut taken: BTreeSet<String> = self.locations().into_iter().map(|l| l.id).collect();
        let m = middle(&points);
        let mut location = Location {
            id: new_id(name, [m[0], 0.0, m[1]], &mut taken),
            name: name.trim().to_string(),
            points,
            region: Vec::new(),
            rest: Map::new(),
        };
        let zone = self.zone_of(&location.points);
        match &zone {
            Some(z) if protected(z) => {
                self.make_room(z, &mut location)?;
                self.put_rows(KIND, std::slice::from_ref(&location), &[])?;
            }
            _ => {
                self.put_rows(KIND, std::slice::from_ref(&location), &[])?;
                if let Some(z) = zone {
                    self.grow_regions(&[z.id])?;
                }
            }
        }
        self.location(&location.id)
    }

    fn make_room(&mut self, z: &Zone, location: &mut Location) -> Result<(), String> {
        let m = middle(&location.points);
        location.region.clone_from(&location.points);
        let mut regions: Regions = self
            .locations_in(z)
            .into_iter()
            .filter(|l| l.id != location.id && l.region.len() >= 3)
            .map(|l| (l.id, l.region))
            .collect();
        if let Some((host, _)) = regions
            .iter()
            .find(|(_, r)| inside(r, m))
            .map(|(i, r)| (i.clone(), r.clone()))
            && let Some(rest) = cut_out(&regions[&host], &location.points)
        {
            regions.insert(host, rest);
        }
        regions.insert(location.id.clone(), location.region.clone());
        share_points(&mut regions);
        location.region = regions.remove(&location.id).unwrap_or_default();
        self.put_regions(&regions)
    }

    /// Renames location `id` or gives it a new outline, cut back to where the others end, growing
    /// the regions of the zones it was and is in again.
    pub fn change_location(
        &mut self,
        id: &str,
        name: Option<&str>,
        points: Option<&[[f64; 2]]>,
    ) -> Result<Location, String> {
        let mut location = self.location(id)?;
        let was = self.zone_of(&location.points).map(|z| z.id);
        if let Some(name) = name {
            location.name = name.trim().to_string();
        }
        if let Some(points) = points {
            location.points = self.fit_location(points, Some(id))?;
        }
        self.put_rows(KIND, std::slice::from_ref(&location), &[])?;
        let now = self.zone_of(&location.points).map(|z| z.id);
        let zones: Vec<String> = was.into_iter().chain(now).collect();
        self.grow_regions(&zones)?;
        self.location(id)
    }

    /// Takes away the locations with ids `ids`. Their zones' regions grow again; in a zone that
    /// keeps its regions, each one's region goes to the neighbour it shares the longest edge with.
    pub fn remove_locations(&mut self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() {
            return Err("pick a location".into());
        }
        let gone: Vec<Location> = ids.iter().map(|id| self.location(id)).collect::<Result<_, _>>()?;
        let mut zones = Vec::new();
        for (n, l) in gone.iter().enumerate() {
            let Some(zone) = self.zone_of(&l.points) else {
                continue;
            };
            if !protected(&zone) {
                zones.push(zone.id);
                continue;
            }
            let mut regions: Regions = self
                .locations_in(&zone)
                .into_iter()
                .filter(|o| o.region.len() >= 3 && !gone[..n].iter().any(|g| g.id == o.id))
                .map(|o| (o.id, o.region))
                .collect();
            // One that stays is its heir, or else one still to go, which hands both on in turn.
            let staying: Regions = regions
                .iter()
                .filter(|(id, _)| **id == l.id || !gone.iter().any(|g| g.id == **id))
                .map(|(id, r)| (id.clone(), r.clone()))
                .collect();
            if let Some(heir) =
                longest_neighbour(&staying, &l.id).or_else(|| longest_neighbour(&regions, &l.id))
                && let Some(merged) = union_ring(&[regions[&heir].clone(), regions[&l.id].clone()])
            {
                regions.remove(&l.id);
                regions.insert(heir, merged);
                share_points(&mut regions);
                self.put_regions(&regions)?;
            }
        }
        self.put_rows(KIND, &[], &gone)?;
        self.grow_regions(&zones)
    }

    /// Sets each location's region to its own in `regions`.
    fn put_regions(&mut self, regions: &Regions) -> Result<(), String> {
        let changed: Vec<Location> = self
            .locations()
            .into_iter()
            .filter_map(|mut l| {
                let r = regions.get(&l.id)?;
                (*r != l.region).then(|| {
                    l.region.clone_from(r);
                    l
                })
            })
            .collect();
        if changed.is_empty() {
            return Ok(());
        }
        self.put_rows(KIND, &changed, &[])
    }

    /// Zone `zone_id`'s regions, by location id.
    pub fn zone_regions(&self, zone_id: &str) -> Result<Regions, String> {
        let zone = self.zone(zone_id)?;
        Ok(self
            .locations_in(&zone)
            .into_iter()
            .filter(|l| l.region.len() >= 3)
            .map(|l| (l.id, l.region))
            .collect())
    }

    /// Changes zone `zone_id`'s regions by hand, by `edit` on them, keeping the zone's regions as
    /// they are from then on. Refused where that leaves a region crossing itself, a location
    /// outside its own, or two overlapping.
    fn edit_regions(
        &mut self,
        zone_id: &str,
        edit: impl FnOnce(&Outline, &Regions) -> Result<Regions, String>,
    ) -> Result<Regions, String> {
        let mut zone = self.zone(zone_id)?;
        let regions = self.zone_regions(zone_id)?;
        let changed = edit(&zone.points, &regions)?;
        let mut after = regions.clone();
        after.extend(changed.clone());
        let entries: Vec<(String, Outline, Outline)> = self
            .locations_in(&zone)
            .into_iter()
            .map(|l| {
                (
                    l.name.clone(),
                    l.points.clone(),
                    after.get(&l.id).cloned().unwrap_or_default(),
                )
            })
            .collect();
        if let Some(why) = regions_trouble(&entries) {
            return Err(why);
        }
        self.put_regions(&changed)?;
        if !protected(&zone) {
            zone.rest.insert(PROTECTED.into(), Value::Bool(true));
            self.put_rows(crate::zones::KIND, std::slice::from_ref(&zone), &[])?;
        }
        Ok(changed)
    }

    /// Moves the region boundary point at `from` to `to` in zone `zone_id`, in every region that
    /// has it. Gives the regions it changed.
    pub fn move_region_point(
        &mut self,
        zone_id: &str,
        from: [f64; 2],
        to: [f64; 2],
    ) -> Result<Regions, String> {
        self.edit_regions(zone_id, |zone, regions| move_boundary(zone, regions, from, to))
    }

    /// Adds a boundary point at `at` on the region edge from `a` to `b` in zone `zone_id`.
    pub fn add_region_point(
        &mut self,
        zone_id: &str,
        a: [f64; 2],
        b: [f64; 2],
        at: [f64; 2],
    ) -> Result<Regions, String> {
        self.edit_regions(zone_id, |_, regions| add_boundary(regions, a, b, at))
    }

    /// Takes the boundary point at `at` out of zone `zone_id`'s regions.
    pub fn remove_region_point(&mut self, zone_id: &str, at: [f64; 2]) -> Result<Regions, String> {
        self.edit_regions(zone_id, |zone, regions| remove_boundary(zone, regions, at))
    }

    /// Sets whether zone `zone_id` keeps its regions as they are. Letting them go grows them again.
    pub fn keep_regions(&mut self, zone_id: &str, keep: bool) -> Result<(), String> {
        let mut zone = self.zone(zone_id)?;
        if keep {
            zone.rest.insert(PROTECTED.into(), Value::Bool(true));
        } else {
            zone.rest.remove(PROTECTED);
        }
        self.put_rows(crate::zones::KIND, std::slice::from_ref(&zone), &[])?;
        if !keep {
            self.grow_regions(&[zone.id])?;
        }
        Ok(())
    }
}

/// The CLI's private, unsaved Land allows neighbouring outlines to cross during a run.
/// Only the final outlines take part in overlap checks and region growth.
#[derive(Default)]
pub(crate) struct LocationBatch {
    added: BTreeSet<String>,
    edited: BTreeSet<String>,
    zones: BTreeSet<String>,
}
impl LocationBatch {
    pub fn apply(&mut self, e: &mut Editing, op: &Value) -> Result<String, String> {
        let action = op["op"].as_str().ok_or("expected a location operation")?;
        let add = matches!(action, "add" | "locationAdd");
        let id = op["id"].as_str();
        let fields = match action {
            "add" => &op["record"],
            "set" => &op["fields"],
            _ => op.get("fields").unwrap_or(op),
        };
        let inline = op.get("fields").is_none() && action != "add";
        let mut location = if add {
            let name = fields["name"].as_str().ok_or("give a location name")?;
            let points: Outline =
                serde_json::from_value(fields["points"].clone()).map_err(|_| "give location points")?;
            let at = middle(&points);
            let mut taken = e.locations().into_iter().map(|l| l.id).collect::<BTreeSet<_>>();
            let id = if let Some(id) = id.or_else(|| fields["id"].as_str()) {
                if taken.contains(id) {
                    return Err(format!("location {id} already exists"));
                }
                id.to_string()
            } else {
                new_id(name, [at[0], 0., at[1]], &mut taken)
            };
            Location {
                id,
                name: name.into(),
                points,
                region: vec![],
                rest: Map::new(),
            }
        } else {
            let l = e.location(id.ok_or("give a location id")?)?;
            if let Some(z) = e.zone_of(&l.points) {
                self.zones.insert(z.id);
            }
            l
        };
        let id = location.id.clone();
        if matches!(action, "remove" | "locationRemove") {
            e.remove_locations(std::slice::from_ref(&id))?;
            return Ok(id);
        }
        for (field, v) in fields.as_object().ok_or("give location fields")? {
            match field.as_str() {
                "name" => location.name = v.as_str().ok_or("give a name")?.trim().into(),
                "points" => {
                    location.points =
                        serde_json::from_value(v.clone()).map_err(|_| "expected [x,z] points")?
                }
                "id" if add || inline => {}
                "op" | "table" if inline => {}
                _ => return Err(format!("unsupported location field {field}")),
            }
        }
        if let Some(z) = e.zone_of(&location.points) {
            self.zones.insert(z.id.clone());
        }
        if add {
            self.added.insert(id.clone());
        }
        self.edited.insert(id.clone());
        e.put_rows(KIND, &[location], &[])?;
        Ok(id)
    }
    pub fn finish(self, e: &mut Editing) -> Result<(), String> {
        let all = e.locations();
        for l in all.iter().filter(|l| self.edited.contains(&l.id)) {
            if l.points.len() < 3
                || crate::outlines::area_of(&l.points) < 1.
                || crate::slab_shapes::crosses(&l.points)
            {
                return Err(format!("invalid outline for location {}", l.id));
            }
            for other in all.iter().filter(|o| o.id != l.id) {
                if crate::outlines::overlapping(&l.points, std::slice::from_ref(&other.points)).is_some() {
                    return Err(format!(
                        "location {} overlaps {} ({})",
                        l.id, other.name, other.id
                    ));
                }
            }
        }
        for mut l in all.into_iter().filter(|l| self.added.contains(&l.id)) {
            if let Some(z) = e.zone_of(&l.points)
                && protected(&z)
            {
                e.make_room(&z, &mut l)?;
                e.put_rows(KIND, &[l], &[])?;
            }
        }
        if !self.zones.is_empty() || !self.edited.is_empty() {
            e.grow_regions(&self.zones.into_iter().collect::<Vec<_>>())?;
        }
        Ok(())
    }
}
