//! A small cache that survives restarts, so repeated questions are instant.

use std::path::PathBuf;

use indexmap::IndexMap;
use serde::{Serialize, de::DeserializeOwned};

use super::file;

/// Remembers the most recently used entries, on disk.
#[derive(Debug)]
pub struct DiskCache<V> {
    path: PathBuf,
    limit: usize,
    entries: IndexMap<String, V>, // least recently used first
}

impl<V: Serialize + DeserializeOwned> DiskCache<V> {
    /// Opens the cache at `path`, holding at most `limit` entries.
    pub fn open(path: PathBuf, limit: usize) -> Self {
        let entries = file::load(&path).unwrap_or_default();
        Self { path, limit, entries }
    }

    /// Forgets entries whose key isn't wanted, such as ones from an older format.
    pub fn retain(&mut self, wanted: impl Fn(&str) -> bool) {
        self.entries.retain(|key, _| wanted(key));
    }

    /// Looks up an entry and marks it as just used.
    pub fn get(&mut self, key: &str) -> Option<&V> {
        let index = self.entries.get_index_of(key)?;
        let newest = self.entries.len() - 1;
        self.entries.move_index(index, newest);
        self.entries.get(key)
    }

    /// Adds an entry, dropping the least recently used one when full.
    pub fn put(&mut self, key: String, value: V) {
        self.entries.shift_remove(&key);
        self.entries.insert(key, value);
        while self.entries.len() > self.limit {
            self.entries.shift_remove_index(0);
        }
        if let Err(error) = file::save(&self.path, &self.entries) {
            log::warn!("couldn't save {}: {error}", self.path.display()); // still works, unsaved
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_was_used_last_and_survives_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("t.json");
        let mut cache = DiskCache::open(path.clone(), 2);
        cache.put("a".into(), 1);
        cache.put("b".into(), 2);
        assert_eq!(cache.get("a"), Some(&1));
        cache.put("c".into(), 3);
        assert_eq!(cache.get("b"), None);
        let mut reopened = DiskCache::<i32>::open(path, 2);
        assert_eq!(reopened.entries.len(), 2);
        assert_eq!(reopened.get("a"), Some(&1));
    }
}
