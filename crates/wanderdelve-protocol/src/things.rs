//! The kinds of thing a character has that a World defines, as a save names them.

/// A kind of thing a character has that a World defines: what a save's hidden row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThingKind {
    Item,
    Quest,
    Flag,
    Profession,
    Recipe,
    Standing,
    Secret,
    Achievement,
    Title,
}

impl ThingKind {
    /// Every kind there is.
    pub const ALL: [ThingKind; 9] = [
        ThingKind::Item,
        ThingKind::Quest,
        ThingKind::Flag,
        ThingKind::Profession,
        ThingKind::Recipe,
        ThingKind::Standing,
        ThingKind::Secret,
        ThingKind::Achievement,
        ThingKind::Title,
    ];

    /// Its name, as a save keeps it.
    pub fn as_str(self) -> &'static str {
        match self {
            ThingKind::Item => "item",
            ThingKind::Quest => "quest",
            ThingKind::Flag => "flag",
            ThingKind::Profession => "profession",
            ThingKind::Recipe => "recipe",
            ThingKind::Standing => "standing",
            ThingKind::Secret => "secret",
            ThingKind::Achievement => "achievement",
            ThingKind::Title => "title",
        }
    }
}

impl std::fmt::Display for ThingKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for ThingKind {
    type Err = String;

    fn from_str(s: &str) -> Result<ThingKind, String> {
        ThingKind::ALL
            .into_iter()
            .find(|k| k.as_str() == s)
            .ok_or_else(|| format!("{s} isn't a kind of thing a character has"))
    }
}

#[cfg(test)]
mod tests {
    use super::ThingKind;

    #[test]
    fn each_kind_reads_back_from_its_name() {
        for kind in ThingKind::ALL {
            assert_eq!(kind.as_str().parse::<ThingKind>(), Ok(kind));
            assert_eq!(kind.to_string(), kind.as_str());
        }
        assert!("pet".parse::<ThingKind>().is_err());
    }
}
