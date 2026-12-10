//! Placed lights, as the old client's `lighting/` has them: what shines and from where
//! (`sources`), what each sees (`records`), the channels
//! they're kept in (`channels`), their colours as they are each moment (`palette`), the
//! light they shed on the ground (`ground`), all of it round the camera as the shaders take
//! it (`window`), and on the GPU (`gpu`).

pub mod air;
pub mod atlas;
pub mod cave_field;
pub mod caves;
pub mod channels;
pub mod faces;
pub mod gpu;
pub mod ground;
pub mod halos;
pub mod palette;
pub mod records;
pub mod sources;
pub mod window;

#[cfg(test)]
mod tests;
