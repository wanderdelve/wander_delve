//! Placed lights, as the old client's `lighting/` has them: what shines and from where
//! (`sources`), what each sees (`records`), the channels they're kept in (`channels`), those
//! left without one of their own (`crowding`), and their colours as they are each moment (`palette`). Then the light they shed: on the ground
//! (`ground`), on slab faces (`faces`, `atlas`), in the air over the ground for what stands
//! there (`air`), and through cave air (`caves`, `cave_field`), with lava lakes in the open lighting round them (`lava_lakes`). All of it round the camera as
//! the shaders take it (`window`), on the GPU (`gpu`), with the lights' glows (`halos`) and
//! which of them the camera sees (`sight`).

pub mod air;
pub mod atlas;
pub mod cave_field;
pub mod caves;
pub mod channels;
pub mod crowding;
pub mod faces;
pub mod gpu;
pub mod ground;
pub mod halos;
pub mod lava_lakes;
pub mod palette;
pub mod records;
pub mod sight;
pub mod sources;
pub mod window;

#[cfg(test)]
mod crowding_tests;
#[cfg(test)]
mod tests;
