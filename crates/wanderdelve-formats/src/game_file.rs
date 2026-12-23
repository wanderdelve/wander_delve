//! Upgrades a Game's `game.toml` from an older format to this app's.
//!
//! A `game.toml` says its format in `format`, a whole number, and one from before it had one is
//! format 1. Each format after the first comes with a step from the one before, kept for good,
//! with a fixture in `testdata/games/`. A step works on the file's TOML table, never the app's
//! own types.

use crate::Error;

/// The format of `game.toml` this app reads and writes. Bump it whenever its fields change, which
/// `the_game_file_format_moves_with_its_fields` in wanderdelve-game checks.
pub const GAME_FORMAT: u32 = 1;

/// A step from format `from` of `game.toml` to `from + 1`.
pub struct GameStep {
    pub from: u32,
    pub apply: fn(&mut toml::Table) -> Result<(), String>,
}

/// Every step there is, in order of `from`. None yet: format 1 is the first.
pub const GAME_STEPS: &[GameStep] = &[];

/// The format a `game.toml`'s table says it's in: 1 where it says none.
pub fn game_format_of(table: &toml::Table) -> Result<u32, Error> {
    match table.get("format") {
        None => Ok(1),
        Some(toml::Value::Integer(n)) if *n >= 1 => {
            u32::try_from(*n).map_err(|_| Error::Invalid("game.toml".into(), format!("format {n} isn't one")))
        }
        Some(other) => Err(Error::Invalid(
            "game.toml".into(),
            format!("format {other} isn't one"),
        )),
    }
}

/// A `game.toml`'s table, upgraded to this app's format, its `format` set. One newer than this
/// app is refused.
pub fn upgrade_game_file(table: toml::Table) -> Result<toml::Table, Error> {
    run_game_steps(table, GAME_STEPS, GAME_FORMAT)
}

pub(crate) fn run_game_steps(
    mut table: toml::Table,
    steps: &[GameStep],
    to: u32,
) -> Result<toml::Table, Error> {
    let mut format = game_format_of(&table)?;
    if format > to {
        return Err(Error::Invalid(
            "game.toml".into(),
            format!("is in format {format}, newer than this app's {to}: upgrade the app to open it"),
        ));
    }
    while format < to {
        let step = steps
            .iter()
            .find(|s| s.from == format)
            .ok_or_else(|| Error::Invalid("game.toml".into(), format!("nothing upgrades format {format}")))?;
        (step.apply)(&mut table).map_err(|why| Error::Step(format, why))?;
        format += 1;
    }
    table.insert("format".into(), toml::Value::Integer(i64::from(to)));
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> toml::Table {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn a_game_file_without_a_format_is_the_first() {
        assert_eq!(game_format_of(&table("name = \"x\"")).unwrap(), 1);
        assert_eq!(game_format_of(&table("format = 3")).unwrap(), 3);
        for bad in ["format = 0", "format = \"1\"", "format = -2"] {
            assert!(game_format_of(&table(bad)).is_err(), "{bad}");
        }
        let up = upgrade_game_file(table("name = \"x\"")).unwrap();
        assert_eq!(up["format"].as_integer(), Some(i64::from(GAME_FORMAT)));
        assert_eq!(up["name"].as_str(), Some("x"));
    }

    #[test]
    fn game_file_steps_run_in_order_and_a_newer_one_is_refused() {
        let steps = [
            GameStep {
                from: 2,
                apply: |t| {
                    let was = t.remove("title").ok_or("no title")?;
                    t.insert("name".into(), was);
                    Ok(())
                },
            },
            GameStep {
                from: 1,
                apply: |t| {
                    let was = t.remove("label").ok_or("no label")?;
                    t.insert("title".into(), was);
                    Ok(())
                },
            },
        ];
        let up = run_game_steps(table("label = \"x\""), &steps, 3).unwrap();
        assert_eq!(up["name"].as_str(), Some("x"));
        assert_eq!(up["format"].as_integer(), Some(3));
        let e = run_game_steps(table("format = 1"), &steps, 3).unwrap_err();
        assert_eq!(e.to_string(), "upgrading from format 1: no label");
        assert!(run_game_steps(table("format = 1"), &[], 2).is_err());
        let newer = run_game_steps(table("format = 9"), &[], 3)
            .unwrap_err()
            .to_string();
        assert!(newer.contains("upgrade the app"), "{newer}");
    }
}
