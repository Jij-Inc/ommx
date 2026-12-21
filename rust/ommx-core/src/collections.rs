//! Ordered maps and sets keyed by [`IdKey`], backed by `std::collections::BTreeMap`
//! and `std::collections::BTreeSet`.
//!
//! This module is extracted as an opaque boundary (`--opaque=ommx_core::collections`)
//! and given an explicit, axiom-free sorted-list model in `lean/Spec/BTreeModel.lean`
//! (see `lean/TRUST.md`).

use crate::IdKey;
use core::marker::PhantomData;
use std::collections::{btree_map, btree_set, BTreeMap, BTreeSet};

/// An ordered associative map keyed by [`IdKey`], backed by `std::collections::BTreeMap`.
///
/// Keys are stored by their `u64` raw representation so lookup, insertion, and
/// removal run in `O(log n)` time with zero `Ord` trait-dictionary overhead in
/// Aeneas extraction.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct OrderedMap<K, V> {
    inner: BTreeMap<u64, V>,
    _key: PhantomData<K>,
}

/// Streaming read-only iterator over an [`OrderedMap`] in strictly ascending key order.
///
/// Wraps `std::collections::btree_map::Iter<'a, u64, V>` for zero-allocation,
/// zero-clone `O(n)` traversal.
pub struct MapIter<'a, K, V> {
    inner: btree_map::Iter<'a, u64, V>,
    _key: PhantomData<K>,
}

impl<K: IdKey, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: IdKey, V> OrderedMap<K, V> {
    /// Construct an empty map.
    #[inline]
    pub fn new() -> Self {
        Self {
            inner: BTreeMap::new(),
            _key: PhantomData,
        }
    }

    /// Number of entries in the map.
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` iff the map contains no entries.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Look up the value associated with `key` in `O(log n)` time.
    #[inline]
    pub fn get(&self, key: K) -> Option<&V> {
        self.inner.get(&key.raw_id())
    }

    /// Mutably borrow the value associated with `key` in `O(log n)` time.
    #[inline]
    pub fn get_mut(&mut self, key: K) -> Option<&mut V> {
        self.inner.get_mut(&key.raw_id())
    }

    /// Returns `true` iff `key` is present in the map.
    #[inline]
    pub fn contains_key(&self, key: K) -> bool {
        self.inner.contains_key(&key.raw_id())
    }

    /// Insert `(key, value)`, returning the previous value if `key` was present.
    #[inline]
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.inner.insert(key.raw_id(), value)
    }

    /// Remove `key` from the map, returning its associated value if present.
    #[inline]
    pub fn remove(&mut self, key: K) -> Option<V> {
        self.inner.remove(&key.raw_id())
    }

    /// Return the greatest key in the map, or `None` if empty.
    #[inline]
    pub fn last_key(&self) -> Option<K> {
        self.inner.last_key_value().map(|(&k, _)| K::from_raw(k))
    }

    /// Return all keys in strictly ascending order.
    #[inline]
    pub fn keys(&self) -> Vec<K> {
        self.inner.keys().map(|&k| K::from_raw(k)).collect()
    }

    /// Create a zero-clone streaming iterator over `(key, &value)` pairs in
    /// strictly ascending key order.
    #[inline]
    pub fn iter(&self) -> MapIter<'_, K, V> {
        MapIter {
            inner: self.inner.iter(),
            _key: PhantomData,
        }
    }

    /// Borrow the underlying raw `BTreeMap<u64, V>`.
    #[inline]
    pub fn as_raw_btreemap(&self) -> &BTreeMap<u64, V> {
        &self.inner
    }

    /// Unwrap the underlying raw `BTreeMap<u64, V>`.
    #[inline]
    pub fn into_raw_btreemap(self) -> BTreeMap<u64, V> {
        self.inner
    }

    /// Wrap an existing raw `BTreeMap<u64, V>` without copying.
    #[inline]
    pub fn from_raw_btreemap(inner: BTreeMap<u64, V>) -> Self {
        Self {
            inner,
            _key: PhantomData,
        }
    }
}

impl<'a, K: IdKey, V> MapIter<'a, K, V> {
    /// Advance the iterator and return the next `(key, &value)` pair, or `None`.
    #[inline]
    #[allow(clippy::should_implement_trait)] // Inherent method extracted directly by Aeneas without Iterator trait machinery.
    pub fn next(&mut self) -> Option<(K, &'a V)> {
        self.inner.next().map(|(&k, v)| (K::from_raw(k), v))
    }
}

/// An ordered set of [`IdKey`]s, backed by `std::collections::BTreeSet`.
#[derive(Clone)]
#[cfg_attr(any(test, feature = "std-fmt"), derive(Debug, PartialEq, Eq))]
pub struct OrderedSet<K> {
    inner: BTreeSet<u64>,
    _key: PhantomData<K>,
}

/// Streaming read-only iterator over an [`OrderedSet`] in strictly ascending key order.
pub struct SetIter<'a, K> {
    inner: btree_set::Iter<'a, u64>,
    _key: PhantomData<K>,
}

impl<K: IdKey> Default for OrderedSet<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: IdKey> OrderedSet<K> {
    /// Construct an empty set.
    #[inline]
    pub fn new() -> Self {
        Self {
            inner: BTreeSet::new(),
            _key: PhantomData,
        }
    }

    /// Number of elements in the set.
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` iff the set contains no elements.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Returns `true` iff `key` is present in the set.
    #[inline]
    pub fn contains(&self, key: K) -> bool {
        self.inner.contains(&key.raw_id())
    }

    /// Insert `key` into the set. Returns `true` if newly inserted.
    #[inline]
    pub fn insert(&mut self, key: K) -> bool {
        self.inner.insert(key.raw_id())
    }

    /// Remove `key` from the set. Returns `true` if it was present.
    #[inline]
    pub fn remove(&mut self, key: K) -> bool {
        self.inner.remove(&key.raw_id())
    }

    /// Return the greatest key in the set, or `None` if empty.
    #[inline]
    pub fn last(&self) -> Option<K> {
        self.inner.last().map(|&k| K::from_raw(k))
    }

    /// Create a zero-allocation streaming iterator over keys in strictly
    /// ascending order.
    #[inline]
    pub fn iter(&self) -> SetIter<'_, K> {
        SetIter {
            inner: self.inner.iter(),
            _key: PhantomData,
        }
    }

    /// Borrow the underlying raw `BTreeSet<u64>`.
    #[inline]
    pub fn as_raw_btreeset(&self) -> &BTreeSet<u64> {
        &self.inner
    }

    /// Unwrap the underlying raw `BTreeSet<u64>`.
    #[inline]
    pub fn into_raw_btreeset(self) -> BTreeSet<u64> {
        self.inner
    }

    /// Wrap an existing raw `BTreeSet<u64>` without copying.
    #[inline]
    pub fn from_raw_btreeset(inner: BTreeSet<u64>) -> Self {
        Self {
            inner,
            _key: PhantomData,
        }
    }
}

impl<'a, K: IdKey> SetIter<'a, K> {
    /// Advance the iterator and return the next key, or `None`.
    #[inline]
    #[allow(clippy::should_implement_trait)] // Inherent method extracted directly by Aeneas without Iterator trait machinery.
    pub fn next(&mut self) -> Option<K> {
        self.inner.next().map(|&k| K::from_raw(k))
    }
}
