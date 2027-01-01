//! Drafting: turning a flow's masses and markings into what the game walks, structure plans and
//! cave networks. It's kept apart from the editor so the game server can draft too, for the
//! dungeons it makes itself. The editor's own operations wrap it.

pub mod cave_air;
pub mod cave_caverns;
pub mod cave_dig;
pub mod cave_draft;
pub mod cave_passage;
pub mod cave_rough;
pub mod cave_route;
pub mod cave_shapes;
pub mod cave_stamps;
pub mod caves;
pub mod floor_draft;
pub mod json;
pub mod noise;
pub mod outlines;
pub mod plan_hull;
pub mod plan_shapes;
pub mod plan_walls;
pub mod polygons;

#[cfg(test)]
mod outlines_tests;
#[cfg(test)]
mod polygons_tests;
