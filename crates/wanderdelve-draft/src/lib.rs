//! Drafting: turning a flow's masses and markings into what the game walks, structure plans and
//! cave networks. It's kept apart from the editor so the game server can draft too, for the
//! dungeons it makes itself. The editor's own operations wrap it.

pub mod floor_draft;
pub mod json;
pub mod plan_hull;
pub mod plan_shapes;
pub mod plan_walls;
pub mod polygons;

#[cfg(test)]
mod polygons_tests;
