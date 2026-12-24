//! Implements a set type that preserves insertion order.
//!
//! Kızıl için değiştirildi: it shares the list of `Map`, see [`OrderedMap`].

use crate::{
    JsData, JsValue,
    builtins::map::ordered_map::{OrderedMap, Walk},
};
use boa_gc::{Finalize, Trace};
use std::fmt::Debug;

/// A set that keeps the order in which its values were added.
#[derive(Default, Clone, Trace, Finalize, JsData)]
pub struct OrderedSet {
    inner: OrderedMap<()>,
}

impl Debug for OrderedSet {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> Result<(), std::fmt::Error> {
        formatter.debug_set().entries(self.iter()).finish()
    }
}

impl OrderedSet {
    /// Creates a new empty `OrderedSet`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new empty `OrderedSet` with the specified capacity.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            inner: OrderedMap::with_capacity(capacity),
        }
    }

    /// Return the number of elements in the set.
    ///
    /// Computes in **O(1)** time.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns true if the set contains no elements.
    ///
    /// Computes in **O(1)** time.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Insert a value pair in the set.
    ///
    /// If an equivalent value already exists in the set, returns `false` leaving
    /// original value in the set and without altering its insertion order.
    ///
    /// If no equivalent value existed in the set, returns `true` and inserts
    /// the new value at the end of the set.
    ///
    /// Computes in **O(1)** time (amortized average).
    pub fn add(&mut self, value: JsValue) -> bool {
        self.inner.insert(value, ()).is_none()
    }

    /// Delete the `value` from the set and return true if successful
    ///
    /// Return `false` if `value` is not in set.
    ///
    /// Computes in **O(1)** time (amortized average).
    pub fn delete(&mut self, value: &JsValue) -> bool {
        self.inner.remove(value).is_some()
    }

    /// Removes all elements in the set. Walks see what is added afterwards.
    #[inline]
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Checks if a given value is present in the set
    ///
    /// Return `true` if `value` is present in set, false otherwise.
    ///
    /// Computes in **O(1)** time (average).
    #[must_use]
    pub fn contains(&self, value: &JsValue) -> bool {
        self.inner.contains_key(value)
    }

    /// Return an iterator over the values of the set, in their order
    pub fn iter(&self) -> impl Iterator<Item = &JsValue> {
        self.inner.iter().map(|(value, ())| value)
    }

    /// Starts a walk over the set during which the set may change.
    pub(crate) fn walk(&self) -> Walk {
        self.inner.walk()
    }

    /// The next value of a walk that this set started.
    pub(crate) fn step(&self, walk: &Walk) -> Option<&JsValue> {
        self.inner.step(walk).map(|(value, ())| value)
    }
}
