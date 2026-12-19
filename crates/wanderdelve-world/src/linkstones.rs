//! Linkstones: glowing spheres you travel between, each in a holder.

/// How far over a stone's foot its middle is, and how big it is, in feet.
pub const MIDDLE_FT: f64 = 3.9;
pub const RADIUS_FT: f64 = 1.25;

/// What a Linkstone stands or hangs in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Holder {
    #[default]
    StonePlinth,
    IronClaws,
    GraspingRoots,
    BrassRings,
    StandingStone,
    Chains,
}

impl Holder {
    /// Every holder and its name.
    pub const ALL: [(Holder, &str); 6] = [
        (Holder::StonePlinth, "stone-plinth"),
        (Holder::IronClaws, "iron-claws"),
        (Holder::GraspingRoots, "grasping-roots"),
        (Holder::BrassRings, "brass-rings"),
        (Holder::StandingStone, "standing-stone"),
        (Holder::Chains, "chains"),
    ];

    /// The object kind it's drawn and walked into as, one built into the game. No package's slug has
    /// a space, so none is ever a package's.
    pub fn kind(self) -> &'static str {
        match self {
            Holder::StonePlinth => "linkstone holder:stone-plinth",
            Holder::IronClaws => "linkstone holder:iron-claws",
            Holder::GraspingRoots => "linkstone holder:grasping-roots",
            Holder::BrassRings => "linkstone holder:brass-rings",
            Holder::StandingStone => "linkstone holder:standing-stone",
            Holder::Chains => "linkstone holder:chains",
        }
    }

    /// The holder that's object kind `kind`, if one is.
    pub fn of_kind(kind: &str) -> Option<Holder> {
        let mut all = Holder::ALL.into_iter();
        all.find(|(h, _)| h.kind() == kind).map(|(h, _)| h)
    }

    /// Its object definition (`schema/object.schema.json`), with its solid and the stone's. It's
    /// built at four times its size, so its tubes' points, which go by tenths of a foot, are fine
    /// enough to fit the stone.
    pub fn definition(self) -> &'static str {
        match self {
            Holder::StonePlinth => include_str!("holders/plinth.json"),
            Holder::IronClaws => include_str!("holders/claws.json"),
            Holder::GraspingRoots => include_str!("holders/roots.json"),
            Holder::BrassRings => include_str!("holders/brass.json"),
            Holder::StandingStone => include_str!("holders/standing.json"),
            Holder::Chains => include_str!("holders/chains.json"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_holder_is_a_kind_of_its_own_that_no_package_can_have() {
        for (holder, name) in Holder::ALL {
            assert_eq!(Holder::of_kind(holder.kind()), Some(holder));
            assert!(holder.kind().ends_with(name));
            let slug = wanderdelve_source::names::package_of(holder.kind()).unwrap();
            assert!(!wanderdelve_source::manifest::is_slug(slug), "{slug}");
        }
        assert_eq!(Holder::of_kind("stock-objects:barrel"), None);
    }
}
