//! Reading and setting the fields of records as JSON.

use serde_json::{Map, Value};

/// JSON with fields.
pub trait Fielded {
    fn field(&self, key: &str) -> Option<&Value>;
}

impl Fielded for Value {
    fn field(&self, key: &str) -> Option<&Value> {
        self.get(key)
    }
}

impl Fielded for Map<String, Value> {
    fn field(&self, key: &str) -> Option<&Value> {
        self.get(key)
    }
}

impl<T: Fielded> Fielded for &T {
    fn field(&self, key: &str) -> Option<&Value> {
        (*self).field(key)
    }
}

impl<T: Fielded> Fielded for &mut T {
    fn field(&self, key: &str) -> Option<&Value> {
        (**self).field(key)
    }
}

/// The text in field `key`, empty where there's none.
pub fn text<'a>(v: &'a impl Fielded, key: &str) -> &'a str {
    v.field(key).and_then(Value::as_str).unwrap_or("")
}

/// The list in field `key`, empty where there's none.
pub(crate) fn list<'a>(v: &'a impl Fielded, key: &str) -> &'a [Value] {
    v.field(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Sets field `key` to `value`, or with null takes it away.
pub(crate) fn set_field(r: &mut Map<String, Value>, key: &str, value: &Value) {
    if value.is_null() {
        r.remove(key);
    } else {
        r.insert(key.to_string(), value.clone());
    }
}
