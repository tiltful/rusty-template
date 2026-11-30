//! Small process-local TTL cache, modeled after the guild-config cache in keqing-rs.
//!
//! Values are shared through `Arc`; cache operations are async and use a Tokio
//! `RwLock`. Expired values behave as misses. Call `invalidate` after updating
//! the source of truth so the next lookup reloads fresh data.

use std::{
    collections::HashMap,
    hash::Hash,
    sync::Arc,
    time::Duration,
};

use tokio::{sync::RwLock, time::Instant};

#[derive(Debug)]
struct Entry<V> {
    value: Arc<V>,
    expires_at: Instant,
}

/// A cloneable, in-process cache with a fixed time-to-live.
#[derive(Debug, Clone)]
pub struct Cache<K, V> {
    ttl: Duration,
    entries: Arc<RwLock<HashMap<K, Entry<V>>>>,
}

impl<K, V> Cache<K, V>
where
    K: Eq + Hash,
{
    /// Creates an empty cache. A typical TTL is 15 minutes.
    #[must_use]
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Returns a shared cached value if it has not expired.
    pub async fn get(&self, key: &K) -> Option<Arc<V>> {
        let entries = self.entries.read().await;
        let entry = entries.get(key)?;
        (entry.expires_at > Instant::now()).then(|| Arc::clone(&entry.value))
    }

    /// Inserts or replaces a value and starts its TTL.
    pub async fn insert(&self, key: K, value: V) {
        self.entries.write().await.insert(
            key,
            Entry {
                value: Arc::new(value),
                expires_at: Instant::now() + self.ttl,
            },
        );
    }

    /// Removes one entry so the next lookup can reload it.
    pub async fn invalidate(&self, key: &K) {
        self.entries.write().await.remove(key);
    }

    /// Removes every entry.
    pub async fn clear(&self) {
        self.entries.write().await.clear();
    }

    /// Returns the number of stored entries, including expired entries not yet replaced.
    pub async fn len(&self) -> usize {
        self.entries.read().await.len()
    }

    /// Returns whether the cache currently stores no entries.
    pub async fn is_empty(&self) -> bool {
        self.entries.read().await.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Cache;
    use std::time::Duration;

    #[tokio::test]
    async fn inserted_value_is_shared_and_retrievable() {
        let cache = Cache::new(Duration::from_secs(60));
        cache.insert("guild", String::from("config")).await;

        let value = cache.get(&"guild").await.expect("cache hit");
        assert_eq!(&*value, "config");
    }

    #[tokio::test]
    async fn expired_entry_is_a_miss() {
        let cache = Cache::new(Duration::ZERO);
        cache.insert("guild", String::from("config")).await;

        assert!(cache.get(&"guild").await.is_none());
    }

    #[tokio::test]
    async fn invalidate_and_clear_remove_entries() {
        let cache = Cache::new(Duration::from_secs(60));
        cache.insert(1, "one").await;
        cache.insert(2, "two").await;

        cache.invalidate(&1).await;
        assert!(cache.get(&1).await.is_none());
        assert_eq!(cache.len().await, 1);

        cache.clear().await;
        assert!(cache.is_empty().await);
    }
}
