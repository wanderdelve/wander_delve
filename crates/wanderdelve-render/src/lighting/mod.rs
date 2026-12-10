//! Placed lights, as the old client's `lighting/` has them: what shines and from where
//! (`sources`), what each sees (`records`), and the channels
//! they're kept in (`channels`).

pub mod channels;
pub mod records;
pub mod sources;

#[cfg(test)]
mod tests;
