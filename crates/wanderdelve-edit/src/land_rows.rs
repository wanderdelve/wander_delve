//! The open Land's records of a kind, read as the types the editor changes them as, and put back
//! in the stroke.

use std::collections::BTreeSet;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::Editing;

/// A record with an id of its own.
pub(crate) trait Identified {
    fn id(&self) -> &str;
}

impl Identified for Map<String, Value> {
    fn id(&self) -> &str {
        self.get("id").and_then(Value::as_str).unwrap_or_default()
    }
}

macro_rules! identified {
    ($($kind:ty),* $(,)?) => {
        $(impl Identified for $kind {
            fn id(&self) -> &str {
                &self.id
            }
        })*
    };
}

identified!(
    crate::arrivals::Arrival,
    crate::flows::Flow,
    crate::building::StructurePlacement,
    crate::gathering::GatherPoint,
    crate::gathering::GatherTarget,
    crate::graph::Path,
    crate::graph::Route,
    crate::graph::Section,
    crate::graph::Space,
    crate::graveyards::Graveyard,
    crate::groups::Group,
    crate::masses::Mark,
    crate::masses::Mass,
    crate::linkstones::Linkstone,
    crate::locations::Location,
    crate::portals::Portal,
    crate::roads::Road,
    crate::sketch::Pin,
    crate::sketch::Route,
    crate::spawn_areas::SpawnArea,
    crate::units::Unit,
    wanderdelve_world::switches::Switch,
    crate::worn::Worn,
    crate::zones::Zone,
);

/// Record `id` as a `T`, or None where it can't be one.
fn read<T: DeserializeOwned>(id: &str, r: &Map<String, Value>) -> Option<T> {
    let mut r = r.clone();
    r.insert("id".into(), Value::String(id.to_string()));
    serde_json::from_value(Value::Object(r)).ok()
}

impl Editing {
    /// Records as they stand in the open Land, including unsaved edits. A flow's stages are only
    /// those of the flow being worked in.
    pub fn land_rows(&self, kind: &str) -> impl Iterator<Item = (&str, &Map<String, Value>)> {
        let flow = crate::flows::is_stage(kind).then_some(self.flow.as_deref());
        let theirs = move |r: &Map<String, Value>| match flow {
            Some(flow) => r.get(crate::flows::FIELD).and_then(Value::as_str) == flow,
            None => true,
        };
        self.package.lands[&self.land]
            .records
            .of(kind)
            .filter(move |(_, r)| theirs(r))
    }

    /// The Land's records of kind `kind`, in id order, leaving out any that can't be read as `T`s.
    pub(crate) fn rows<T: DeserializeOwned>(&self, kind: &str) -> Vec<T> {
        self.land_rows(kind).filter_map(|(id, r)| read(id, r)).collect()
    }

    /// The Land's record `id` of kind `kind`, or None where there's none that can be read, or it's
    /// a stage of another flow.
    pub(crate) fn row<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Option<T> {
        let r = self.package.lands[&self.land].records.get(kind, id)?;
        let flow = r.get(crate::flows::FIELD).and_then(Value::as_str);
        if crate::flows::is_stage(kind) && flow != self.flow.as_deref() {
            return None;
        }
        read(id, r)
    }

    /// The ids the Land's records of kind `kind` have, which a new one can't, in every flow.
    pub(crate) fn taken(&self, kind: &str) -> BTreeSet<String> {
        let records = &self.package.lands[&self.land].records;
        records.of(kind).map(|(id, _)| id.to_string()).collect()
    }

    /// Refuses a spot the Land has no ground at.
    pub(crate) fn on_ground(&self, [x, z]: [f64; 2]) -> Result<(), String> {
        if !x.is_finite() || !z.is_finite() || self.terrain.height_at(x, z).is_none() {
            return Err(format!("there's no ground at {x},{z}"));
        }
        Ok(())
    }

    /// Sets the Land's records of kind `kind` to `now`, in place of any with their ids, and takes
    /// `gone` away, in the stroke, showing what's drawn of that kind as it then stands.
    pub(crate) fn put_rows<T: Serialize + Identified>(
        &mut self,
        kind: &str,
        now: &[T],
        gone: &[T],
    ) -> Result<(), String> {
        self.keeps(kind)?;
        let rows: Vec<(String, Option<Map<String, Value>>)> = gone
            .iter()
            .map(|p| (p.id().to_string(), None))
            .chain(now.iter().map(|p| {
                let Ok(Value::Object(mut r)) = serde_json::to_value(p) else {
                    unreachable!("a record is an object")
                };
                if let Some(flow) = self.flow.as_ref().filter(|_| crate::flows::is_stage(kind)) {
                    r.insert(crate::flows::FIELD.into(), Value::from(flow.as_str()));
                }
                (p.id().to_string(), Some(r))
            }))
            .collect();
        let stroke = self.stroke.get_or_insert_with(Default::default);
        let records = &mut self
            .package
            .lands
            .get_mut(&self.land)
            .expect("the Land being edited")
            .records;
        for (id, row) in rows {
            stroke
                .set_row(records, kind, &id, row)
                .map_err(|e| e.to_string())?;
        }
        self.rows_edited();
        match kind {
            crate::building::KIND => self.show_structures(),
            crate::templates::SLABS => self.show_slabs(),
            crate::roads::KIND | crate::roads::WORN => self.show_roads(),
            _ => {}
        }
        Ok(())
    }

    /// Sets the Land's record `id` of kind `kind` to `row`, or takes it away, in the stroke. For
    /// records nothing draws from.
    pub(crate) fn put_row(
        &mut self,
        kind: &str,
        id: &str,
        row: Option<Map<String, Value>>,
    ) -> Result<(), String> {
        self.keeps(kind)?;
        let land = self.package.lands.get_mut(&self.land);
        let records = &mut land.expect("the Land being edited").records;
        self.stroke
            .get_or_insert_with(Default::default)
            .set_row(records, kind, id, row)
            .map_err(|e| e.to_string())?;
        self.rows_edited();
        Ok(())
    }
}
