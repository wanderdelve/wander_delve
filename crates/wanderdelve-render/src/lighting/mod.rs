//! Placed lights, as the old client's `lighting/` has them: what shines and from where
//! (`sources`), what each sees (`records`), the channels
//! they're kept in (`channels`), their colours as they are each moment (`palette`), and
//! the light they shed on the ground (`ground`).

pub mod channels;
pub mod ground;
pub mod palette;
pub mod records;
pub mod sources;

#[cfg(test)]
mod tests;
