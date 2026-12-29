//! Finding ways over a continent's ground: round what a walker can't walk straight through, over the
//! ground, caves' floors and slabs, and into and through structures by their navmeshes, for walkers of
//! each stride and width, climbing as characters do or as mobs do. A port of the Go server's
//! `internal/game` pathing (pathing.go and the path*.go files beside it) and the movement checks
//! they share with forced moves (moves.go).
//!
//! A search asks the ground what pathing needs of it through NavGround, which wanderdelve_ground's Ground
//! is, and which a walker's own ground wraps (StrideGround, KeptGround), as the Go server's
//! strideGround and keptGround wrap its Ground.

mod clearing;
pub mod cover;
#[cfg(test)]
mod cover_tests;
mod ground;
mod heap;
mod moves;
mod pathahead;
mod pathchunks;
mod pathcoarse;
mod pathdoors;
mod pathguide;
mod pathing;
mod pathkept;
mod pathmeshes;
mod pathsteps;
#[cfg(test)]
mod pathtemplates_tests;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use clearing::{clear_place, ladder_landing};
pub use ground::{
    Keeper, KeptGround, KeptThing, MeshGround, NavGround, SeenBy, StrideGround, StructureGround, Wrap,
};
pub use moves::{
    DIP_FT, MOB_STAND_OVER_FT, MOVE_STAND_FT, MOVE_STEP_FT, RISER_FT, RUN_FT, SLOPE_RISE, SWIM_FT, distance,
    horizontal, standing_on, step_along, stopping_at, swim_at, swims_at,
};
pub use pathahead::{PATH_AHEAD_EVERY, PATH_AHEAD_FT, PathAhead, PathAround};
pub use pathing::{
    PATH_BLOCK_FT, PATH_CELL_FT, PATH_EAGER, PATH_FAR_FT, PATH_LEVEL_FT, PATH_LOOK_FT, PATH_MOST_WORK,
    RADIUS_SHARE, STRIDE_SHARE, find_path, goes_straight, reaches, same_level, walk_line,
};
