//! Reading Rails' character export: a character's JSON a line, as the internal API sends one.

use anyhow::{Context, bail};
use wanderdelve_protocol::rails::Character;

/// The export's characters, in order. Blank lines are skipped; a line that isn't a character is an
/// error naming it.
pub fn parse_export(text: &str) -> anyhow::Result<Vec<Character>> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let c: Character = serde_json::from_str(line).with_context(|| format!("line {}", i + 1))?;
        if c.id == 0 || c.name.is_empty() {
            bail!("line {}: a character needs an id and a name", i + 1);
        }
        out.push(c);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_character_a_line() {
        let text = "{\"id\": 1, \"name\": \"Ada\", \"level\": 3}\n\n{\"id\": 2, \"name\": \"Bob\"}\n";
        let cs = parse_export(text).unwrap();
        assert_eq!(cs.len(), 2);
        assert_eq!(cs[0].level, 3);
    }

    #[test]
    fn names_the_line_that_isnt_a_character() {
        let err = parse_export("{\"id\": 1, \"name\": \"Ada\"}\nnope\n").unwrap_err();
        assert!(err.to_string().contains("line 2"), "{err}");
        let err = parse_export("{\"name\": \"Ada\"}").unwrap_err();
        assert!(err.to_string().contains("needs an id"), "{err}");
    }
}
