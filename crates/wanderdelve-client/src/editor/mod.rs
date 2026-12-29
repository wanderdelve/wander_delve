//! The app's side of the editor: its camera (`fly`), its terrain as the renderer draws it
//! (`tiles`), finding the ground under the cursor (`pick`), the ground brushes as the view runs
//! them (`brush`), the ridge being shaped (`ridge`) and the tool's clicks and drags on it
//! (`ridge_tool`), where water runs (`flow`), a polygon laid on the ground for tools that work on
//! an area (`polygon`), what the tools on the screen need of the view (`view`), and the overlay
//! over ground too steep to walk (`steep`), the Biome tool (`biome_tool`), the Paint tool (`paint_tool`), the Grow tool (`grow_tool`), the Object tool (`object_tool`), one placed object's settings (`object_settings`) and its loot (`object_loot`), the grid placing snaps to (`snap`), the Structure tool (`structure_tool`), the Template tool (`template_tool`), the Slab tool (`slab_tool`), markers on the ground for the Graveyards and Arrivals tools (`markers`), things picked on the screen (`selection`), objects, structures and slabs among them (`picked`), and the handles that move and turn them (`handles`) or move, turn and size one piece along its own axes (`frame_handles`), where brushes held down dab
//! (`dabs`), what's worked out again as the Land changes (`checked`), you, building, on foot and flying
//! (`builder`), the ground you're on
//! (`footing`), what the Measure tool says (`ruler`), where a search for a way has reached (`spread`), and the water tools' settings (`water_tool`). The editor's model is `wanderdelve_edit`'s.

pub mod biome_tool;
#[cfg(test)]
mod biome_tool_tests;
pub mod brush;
#[cfg(test)]
mod brush_tests;
pub mod builder;
#[cfg(test)]
mod builder_tests;
pub mod cave_draft;
#[cfg(test)]
mod cave_draft_tests;
pub mod cave_floors;
pub mod cave_hands;
#[cfg(test)]
mod cave_hands_tests;
pub mod cave_tool;
pub mod checked;
#[cfg(test)]
mod checked_tests;
pub mod dabs;
pub mod flow;
#[cfg(test)]
mod flow_tests;
pub mod fly;
#[cfg(test)]
mod fly_tests;
pub mod footing;
#[cfg(test)]
mod footing_tests;
pub mod frame_handles;
#[cfg(test)]
mod frame_handles_tests;
pub mod grow_tool;
pub mod handles;
#[cfg(test)]
mod handles_tests;
pub mod markers;
#[cfg(test)]
mod markers_tests;
pub mod object_loot;
#[cfg(test)]
mod object_loot_tests;
pub mod object_settings;
#[cfg(test)]
mod object_settings_tests;
pub mod object_tool;
#[cfg(test)]
mod object_tool_tests;
pub mod outline_tool;
#[cfg(test)]
mod outline_tool_tests;
pub mod paint_tool;
#[cfg(test)]
mod paint_tool_tests;
pub mod pick;
#[cfg(test)]
mod pick_tests;
pub mod picked;
pub mod placing;
pub mod polygon;
#[cfg(test)]
mod polygon_tests;
pub mod ridge;
#[cfg(test)]
mod ridge_tests;
pub mod ridge_tool;
#[cfg(test)]
mod ridge_tool_tests;
pub mod road_tool;
#[cfg(test)]
mod road_tool_tests;
pub mod ruler;
#[cfg(test)]
mod ruler_tests;
pub mod selection;
#[cfg(test)]
mod selection_tests;
pub mod slab_tool;
#[cfg(test)]
mod slab_tool_tests;
pub mod snap;
#[cfg(test)]
mod snap_tests;
pub mod spread;
#[cfg(test)]
mod spread_tests;
pub mod steep;
#[cfg(test)]
mod steep_tests;
pub mod structure_tool;
#[cfg(test)]
mod structure_tool_tests;
pub mod template_diff;
#[cfg(test)]
mod template_diff_tests;
pub mod template_tool;
#[cfg(test)]
mod template_tool_tests;
pub mod tiles;
#[cfg(test)]
mod tiles_tests;
pub mod view;
#[cfg(test)]
mod view_tests;
pub mod water_tool;
#[cfg(test)]
mod water_tool_tests;
