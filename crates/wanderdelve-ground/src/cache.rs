use std::collections::HashMap;
use std::hash::Hash;
use std::sync::RwLock;

use crate::Result;

/// What a world's files say, kept once read, for many to ask at once. Asking takes a read lock.
/// What's missing is read with no lock held, so reading one thing can ask for another; when two read
/// the same thing at once, the first one's is kept. Errors aren't kept, so the next ask reads again.
pub struct Cache<K, V> {
    kept: RwLock<HashMap<K, V>>,
}

impl<K, V> Default for Cache<K, V> {
    fn default() -> Self {
        Cache {
            kept: RwLock::new(HashMap::new()),
        }
    }
}

impl<K: Eq + Hash + Clone, V: Clone> Cache<K, V> {
    /// What's kept for k, if it's been read.
    pub fn peek(&self, k: &K) -> Option<V> {
        self.kept
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(k)
            .cloned()
    }

    /// What's kept for k, read with `read` the first time it's asked for.
    pub fn get(&self, k: &K, read: impl FnOnce() -> Result<V>) -> Result<V> {
        if let Some(v) = self.kept.read().unwrap_or_else(|e| e.into_inner()).get(k) {
            return Ok(v.clone());
        }
        let v = read()?;
        let mut kept = self.kept.write().unwrap_or_else(|e| e.into_inner());
        Ok(kept.entry(k.clone()).or_insert(v).clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn keeps_the_first_and_not_errors() {
        let c: Cache<i32, i32> = Cache::default();
        assert!(c.get(&1, || Err(Error::new("no"))).is_err());
        assert_eq!(c.get(&1, || Ok(5)).unwrap(), 5);
        assert_eq!(c.get(&1, || Ok(6)).unwrap(), 5);
    }
}
