//! The placed objects quests use (worlds/quests.go's readQuestObjects): those used, dropping
//! items, giving or taking quests, or acted at, and those items have to be made near, with each
//! quest's pools' objects.

use std::collections::BTreeMap;

use wanderdelve_world::World;
use wanderdelve_world::quests::{QuestObject, object_needs, pool_objects};

use crate::Ground;

/// The objects quests use on each continent, by continent: each quest's pools' and the placed
/// ones quests or items name.
pub fn read_quest_objects(
    world: &World,
    grounds: &BTreeMap<String, &Ground>,
) -> BTreeMap<String, Vec<QuestObject>> {
    let mut out: BTreeMap<String, Vec<QuestObject>> = BTreeMap::new();
    let makes = world
        .items
        .items
        .values()
        .filter_map(|it| it.makes.as_ref().map(|m| m.near.clone()));
    let (ids, kinds) = object_needs(&world.quests, makes);
    for q in world.quests.by_id.values() {
        let edge = |kind: &str, scale: f64| {
            grounds
                .get(&q.continent)
                .map_or(0.0, |g| g.kind_edge(kind, scale))
        };
        out.entry(q.continent.clone())
            .or_default()
            .extend(pool_objects(q, edge));
    }
    if ids.is_empty() && kinds.is_empty() {
        return out;
    }
    for (continent, ground) in grounds {
        for p in ground.tile_objects() {
            let kind = ground.kind_key(&p.kind);
            if ids.contains(&p.id) || kinds.contains(&kind) {
                out.entry(continent.clone()).or_default().push(QuestObject {
                    id: p.id.clone(),
                    r#type: kind,
                    x: p.x,
                    z: p.z,
                    edge: ground.kind_edge(&p.kind, p.scale),
                    ..QuestObject::default()
                });
            }
        }
    }
    out
}
