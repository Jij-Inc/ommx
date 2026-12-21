//! Strictly sorted `Vec`-backed maps and sets keyed by [`IdKey`].
//!
//! All operations are written with explicit `while` loops and `Vec::push` so
//! Aeneas extracts them cleanly without requiring `BTreeMap`/`HashMap` models.

use crate::IdKey;

/// An associative map keyed by [`IdKey`], backed by a strictly sorted `Vec`.
///
/// # Invariants
/// - `entries` is strictly ascending by `key.raw_id()`: for all `i < j < entries.len()`,
///   `entries[i].0.raw_id() < entries[j].0.raw_id()`.
/// - Consequently, all keys are unique and iteration order via [`Self::as_slice`]
///   is canonical.
///
/// Enforced by [`SortedVecMap::new`], [`SortedVecMap::insert`], and
/// [`SortedVecMap::remove`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct SortedVecMap<K, V> {
    entries: Vec<(K, V)>,
}

impl<K: IdKey, V> Default for SortedVecMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: IdKey, V> SortedVecMap<K, V> {
    /// Construct an empty map.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Number of entries in the map.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` iff the map contains no entries.
    #[allow(clippy::len_zero)] // Aeneas Std models Vec::len directly (not Vec::is_empty).
    pub fn is_empty(&self) -> bool {
        self.entries.len() == 0
    }

    /// Borrow all `(key, value)` pairs in strictly ascending key order.
    pub fn as_slice(&self) -> &[(K, V)] {
        &self.entries
    }

    /// Look up the value associated with `key`.
    pub fn get(&self, key: K) -> Option<&V> {
        let target = key.raw_id();
        let mut i: usize = 0;
        while i < self.entries.len() {
            let entry_key = self.entries[i].0.raw_id();
            if entry_key == target {
                return Some(&self.entries[i].1);
            }
            if entry_key > target {
                return None;
            }
            i += 1;
        }
        None
    }

    /// Returns `true` iff `key` is present in the map.
    pub fn contains_key(&self, key: K) -> bool {
        self.get(key).is_some()
    }

    /// Return the greatest key in the map, or `None` if empty.
    pub fn last_key(&self) -> Option<K> {
        let len = self.entries.len();
        if len == 0 {
            None
        } else {
            Some(self.entries[len - 1].0)
        }
    }

    /// Append `(key, value)` if the map is empty or `key` is strictly greater
    /// than the current greatest key.
    ///
    /// Returns `true` if appended, or `false` (leaving the map unchanged) if
    /// `key` is not strictly greater than [`Self::last_key`]. Preserves the
    /// strict ascending invariant in `O(1)` time for merge/transform loops.
    pub fn try_push_ascending(&mut self, key: K, value: V) -> bool {
        let len = self.entries.len();
        if len > 0 && self.entries[len - 1].0.raw_id() >= key.raw_id() {
            return false;
        }
        self.entries.push((key, value));
        true
    }
}

impl<K: IdKey, V: Clone> SortedVecMap<K, V> {
    /// Insert `(key, value)`, preserving strict ascending key order.
    ///
    /// If `key` was already present, replaces its value and returns the old
    /// value; otherwise inserts the new entry and returns `None`.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        let target = key.raw_id();
        let len = self.entries.len();
        let mut next: Vec<(K, V)> = Vec::with_capacity(len + 1);
        let mut i: usize = 0;
        let mut inserted = false;
        let mut replaced: Option<V> = None;

        while i < len {
            let (cur_k, cur_v) = &self.entries[i];
            let cur_id = cur_k.raw_id();
            if cur_id < target {
                next.push((*cur_k, cur_v.clone()));
            } else if cur_id == target {
                replaced = Some(cur_v.clone());
                next.push((key, value.clone()));
                inserted = true;
            } else {
                if !inserted {
                    next.push((key, value.clone()));
                    inserted = true;
                }
                next.push((*cur_k, cur_v.clone()));
            }
            i += 1;
        }

        if !inserted {
            next.push((key, value));
        }

        self.entries = next;
        replaced
    }

    /// Remove `key` from the map, returning its associated value if present.
    pub fn remove(&mut self, key: K) -> Option<V> {
        let target = key.raw_id();
        let len = self.entries.len();
        let mut next: Vec<(K, V)> = Vec::with_capacity(len);
        let mut i: usize = 0;
        let mut removed: Option<V> = None;

        while i < len {
            let (cur_k, cur_v) = &self.entries[i];
            if cur_k.raw_id() == target {
                removed = Some(cur_v.clone());
            } else {
                next.push((*cur_k, cur_v.clone()));
            }
            i += 1;
        }

        self.entries = next;
        removed
    }
}

/// A set of [`IdKey`]s backed by a strictly sorted `Vec`.
///
/// # Invariants
/// - `items` is strictly ascending by `key.raw_id()`: for all `i < j < items.len()`,
///   `items[i].raw_id() < items[j].raw_id()`.
/// - Consequently, all keys are unique and [`Self::as_slice`] is in canonical order.
///
/// Enforced by [`SortedVecSet::new`], [`SortedVecSet::insert`], and
/// [`SortedVecSet::remove`].
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct SortedVecSet<K> {
    items: Vec<K>,
}

impl<K: IdKey> Default for SortedVecSet<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: IdKey> SortedVecSet<K> {
    /// Construct an empty set.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Number of elements in the set.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` iff the set contains no elements.
    #[allow(clippy::len_zero)] // Aeneas Std models Vec::len directly (not Vec::is_empty).
    pub fn is_empty(&self) -> bool {
        self.items.len() == 0
    }

    /// Borrow all keys in strictly ascending order.
    pub fn as_slice(&self) -> &[K] {
        &self.items
    }

    /// Returns `true` iff `key` is in the set.
    pub fn contains(&self, key: K) -> bool {
        let target = key.raw_id();
        let mut i: usize = 0;
        while i < self.items.len() {
            let cur_id = self.items[i].raw_id();
            if cur_id == target {
                return true;
            }
            if cur_id > target {
                return false;
            }
            i += 1;
        }
        false
    }

    /// Return the greatest key in the set, or `None` if empty.
    pub fn last(&self) -> Option<K> {
        let len = self.items.len();
        if len == 0 {
            None
        } else {
            Some(self.items[len - 1])
        }
    }

    /// Insert `key`, preserving strict ascending order.
    ///
    /// Returns `true` if `key` was newly inserted, or `false` if already present.
    pub fn insert(&mut self, key: K) -> bool {
        let target = key.raw_id();
        let len = self.items.len();
        let mut next: Vec<K> = Vec::with_capacity(len + 1);
        let mut i: usize = 0;
        let mut inserted = false;
        let mut existed = false;

        while i < len {
            let cur = self.items[i];
            let cur_id = cur.raw_id();
            if cur_id < target {
                next.push(cur);
            } else if cur_id == target {
                next.push(cur);
                inserted = true;
                existed = true;
            } else {
                if !inserted {
                    next.push(key);
                    inserted = true;
                }
                next.push(cur);
            }
            i += 1;
        }

        if !inserted {
            next.push(key);
        }

        self.items = next;
        !existed
    }

    /// Remove `key` from the set. Returns `true` iff `key` was present.
    pub fn remove(&mut self, key: K) -> bool {
        let target = key.raw_id();
        let len = self.items.len();
        let mut next: Vec<K> = Vec::with_capacity(len);
        let mut i: usize = 0;
        let mut removed = false;

        while i < len {
            let cur = self.items[i];
            if cur.raw_id() == target {
                removed = true;
            } else {
                next.push(cur);
            }
            i += 1;
        }

        self.items = next;
        removed
    }
}
