//! The World's joins: each connects two open portal ends, or two open Linkstones, of the packages
//! it plays, by their names, another package's as `<package>:<name>`. `check ready` says which
//! can't be.

use serde_json::Value;
use wanderdelve_world::joins::JOINS;

use crate::catalog::Catalog;

impl Catalog {
    /// The World's joins, each two names as they're kept.
    pub fn joins(&self) -> Result<Vec<[String; 2]>, String> {
        let world = self.world_settings()?;
        let pairs = world.get(JOINS).and_then(Value::as_array);
        let pair = |v: &Value| {
            let [a, b] = v.as_array()?.as_slice() else {
                return None;
            };
            Some([a.as_str()?.to_string(), b.as_str()?.to_string()])
        };
        Ok(pairs.into_iter().flatten().filter_map(pair).collect())
    }

    /// Joins `a` to `b`, in the step. Gives the joins as they are then. Refused, changing nothing,
    /// for a name that's empty, an end joined to itself or a join that's there already.
    pub fn add_join(&mut self, a: &str, b: &str) -> Result<Vec<[String; 2]>, String> {
        let (a, b) = (a.trim(), b.trim());
        if a.is_empty() || b.is_empty() {
            return Err("a join is two names, of portal ends or Linkstones".into());
        }
        if a == b {
            return Err(format!("{a} can't be joined to itself"));
        }
        let mut joins = self.joins()?;
        if joins.iter().any(|j| same(j, a, b)) {
            return Err(format!("{a} is joined to {b} already"));
        }
        joins.push([a.into(), b.into()]);
        self.keep_joins(joins)
    }

    /// Takes the join of `a` and `b` away, either way round, in the step. Gives the joins as they
    /// are then.
    pub fn remove_join(&mut self, a: &str, b: &str) -> Result<Vec<[String; 2]>, String> {
        let mut joins = self.joins()?;
        let had = joins.len();
        joins.retain(|j| !same(j, a, b));
        if joins.len() == had {
            return Err(format!("{a} isn't joined to {b}"));
        }
        self.keep_joins(joins)
    }

    fn keep_joins(&mut self, joins: Vec<[String; 2]>) -> Result<Vec<[String; 2]>, String> {
        self.change_world(|world| {
            match joins.is_empty() {
                true => world.remove(JOINS),
                false => world.insert(JOINS.into(), serde_json::json!(joins)),
            };
            Ok(())
        })?;
        self.joins()
    }
}

/// Whether join `j` joins `a` and `b`, either way round.
fn same(j: &[String; 2], a: &str, b: &str) -> bool {
    (j[0] == a && j[1] == b) || (j[0] == b && j[1] == a)
}
