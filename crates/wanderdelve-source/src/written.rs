//! What a record says of who last wrote it: `"$written": {"build": ..., "at": ...}`, the last
//! field of its JSON in a package's source, and a column beside it in a release. The program
//! writing sets its build as it starts (`set_build`); one that doesn't writes `unknown`.

use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use serde_json::{Map, Value};

static BUILD: OnceLock<String> = OnceLock::new();

/// The field a record's JSON keeps it in, last.
pub const FIELD: &str = "$written";

/// A record's stamp as it was read, none where it had none, with a hash of the record's content
/// then, so writing knows whether the record's changed since.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub stamp: Option<Map<String, Value>>,
    of: u64,
}

impl Written {
    /// `stamp`, read with `record`.
    pub fn of(stamp: Option<Map<String, Value>>, record: &Map<String, Value>) -> Written {
        Written {
            stamp,
            of: content(record),
        }
    }
}

/// Takes the stamp out of a record read, giving it back.
pub fn take(record: &mut Map<String, Value>) -> Option<Map<String, Value>> {
    match record.remove(FIELD)? {
        Value::Object(stamp) => Some(stamp),
        _ => None,
    }
}

/// A stamp for what's written now: this build, and the time.
pub fn fresh() -> Map<String, Value> {
    let mut stamp = Map::new();
    stamp.insert("build".into(), Value::String(build().into()));
    stamp.insert("at".into(), Value::String(now()));
    stamp
}

/// The JSON to write for `record`: its stamp kept where it hasn't changed, from the file there
/// now (`on_disk`) or as it was read (`held`); a fresh one where it has. A record that had no
/// stamp and hasn't changed still has none.
pub fn to_write(record: &Map<String, Value>, on_disk: Option<&[u8]>, held: Option<&Written>) -> Value {
    let disk = on_disk.and_then(|bytes| match serde_json::from_slice(bytes) {
        Ok(Value::Object(mut m)) => {
            let stamp = take(&mut m);
            Some((m, stamp))
        }
        _ => None,
    });
    let stamp = match disk {
        Some((was, stamp)) if &was == record => stamp,
        Some(_) => Some(fresh()),
        None => match held {
            Some(held) if held.of == content(record) => held.stamp.clone(),
            _ => Some(fresh()),
        },
    };
    let mut out = record.clone();
    out.remove(FIELD);
    if let Some(stamp) = stamp {
        out.insert(FIELD.into(), Value::Object(stamp));
    }
    Value::Object(out)
}

/// A hash of a record's content, its fields in any order.
fn content(record: &Map<String, Value>) -> u64 {
    let mut fields: Vec<(&String, String)> = record.iter().map(|(k, v)| (k, v.to_string())).collect();
    fields.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    fields.hash(&mut h);
    h.finish()
}

/// Now, as RFC 3339 in UTC to the second.
fn now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (days, s) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days to a civil date, from Howard Hinnant's algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// Sets the build this program stamps what it writes with, such as `0.1.0+abc1234`. Only the
/// first call counts.
pub fn set_build(build: &str) {
    let _ = BUILD.set(build.to_string());
}

/// The build this program stamps what it writes with.
pub fn build() -> &'static str {
    BUILD.get().map_or("unknown", String::as_str)
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::*;

    fn map(v: Value) -> Map<String, Value> {
        let Value::Object(m) = v else { unreachable!() };
        m
    }

    #[test]
    fn a_stamp_is_kept_while_the_record_is_the_same_and_made_fresh_once_it_changes() {
        let record = map(json!({"name": "Oak", "size": 3}));
        let old = map(json!({"build": "0.0.1+old", "at": "2026-01-01T00:00:00Z"}));
        let mut on_disk = record.clone();
        on_disk.insert(FIELD.into(), Value::Object(old.clone()));
        let disk = serde_json::to_vec(&on_disk).unwrap();

        let same = map(json!({"size": 3, "name": "Oak"}));
        assert_eq!(
            to_write(&same, Some(&disk), None)[FIELD],
            Value::Object(old.clone())
        );
        let changed = map(json!({"name": "Oak", "size": 4}));
        let fresh = to_write(&changed, Some(&disk), None);
        assert_eq!(fresh[FIELD]["build"], build());
        assert_eq!(
            fresh.as_object().unwrap().keys().next_back().unwrap(),
            FIELD,
            "it's last"
        );

        // Nothing on disk: the stamp it was read with, while it's the same.
        let held = Written::of(Some(old.clone()), &record);
        assert_eq!(to_write(&record, None, Some(&held))[FIELD], Value::Object(old));
        assert_ne!(to_write(&changed, None, Some(&held))[FIELD]["build"], "0.0.1+old");

        // A record from before stamps stays without one till it changes.
        let unstamped = serde_json::to_vec(&record).unwrap();
        assert!(to_write(&record, Some(&unstamped), None).get(FIELD).is_none());
        assert!(to_write(&changed, Some(&unstamped), None).get(FIELD).is_some());
    }

    #[test]
    fn take_leaves_the_record_as_the_game_reads_it() {
        let mut record = map(json!({"name": "Oak", "$written": {"build": "b", "at": "t"}}));
        assert_eq!(take(&mut record).unwrap()["build"], "b");
        assert_eq!(record, map(json!({"name": "Oak"})));
    }

    #[test]
    fn now_is_rfc_3339() {
        let at = now();
        assert_eq!(
            (at.len(), &at[4..5], &at[10..11], &at[19..]),
            (20, "-", "T", "Z"),
            "{at}"
        );
    }

    #[test]
    fn the_build_is_set_once() {
        super::set_build("0.1.0+abc1234");
        super::set_build("0.2.0+later");
        assert_eq!(super::build(), "0.1.0+abc1234");
    }
}
