//! Placed lights, as the old client's `lighting/` has them: what shines and from where
//! (`sources`), and what each sees (`records`).

pub mod records;
pub mod sources;

#[cfg(test)]
mod tests;
