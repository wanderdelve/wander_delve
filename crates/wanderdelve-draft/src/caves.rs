//! What cave drafting shares: a point in a continent, and the Land records a cave network keeps.

/// A point, [x, y, z] continent feet.
pub type Point = [f64; 3];
/// The records of a Land's cave networks, their entrances and their points.
pub const NET: &str = "cave-networks";
pub const ENTRY: &str = "cave-entrances";
pub const POINT: &str = "cave-points";
