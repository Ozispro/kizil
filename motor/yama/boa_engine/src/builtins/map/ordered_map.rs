//! The list behind `Map` and `Set`: entries in the order in which they were added.
//!
//! Kızıl için yeniden yazıldı. The original kept the entries in an `IndexMap`
//! and moved everything behind a removed entry, so a cache that drops its
//! oldest entry walked its whole list each time. Here a removed entry leaves an
//! empty place, and the gaps are closed once they are more than half of the
//! list, which costs a few steps for each removal however long the list is.

use crate::{JsData, JsValue};
use boa_gc::{Finalize, Trace, custom_trace};
use hashbrown::{HashTable, hash_table};
use rustc_hash::FxHasher;
use std::{
    cell::{Cell, RefCell},
    fmt::Debug,
    hash::{Hash, Hasher},
    mem,
    rc::{Rc, Weak},
};

/// One place of the list.
#[derive(Clone)]
enum Place<V> {
    /// The entry that stood here was removed.
    Empty,
    Entry {
        hash: u32,
        key: JsValue,
        value: V,
    },
}

impl<V> Place<V> {
    fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// The hash of the entry, in the form the table wants.
    fn hash(&self) -> u64 {
        match self {
            Self::Empty => 0,
            Self::Entry { hash, .. } => wide(*hash),
        }
    }

    fn holds(&self, wanted: u32, key: &JsValue) -> bool {
        matches!(self, Self::Entry { hash, key: own, .. } if *hash == wanted && own == key)
    }
}

/// The hash of a key.
///
/// Numbers are hashed by their bits, and those of small whole numbers differ
/// only near the top. The last steps spread the difference over all bits.
fn hash_of(key: &JsValue) -> u32 {
    let mut hasher = FxHasher::default();
    key.hash(&mut hasher);
    let hash = hasher.finish().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (hash ^ (hash >> 32)) as u32
}

/// The table looks at both ends of the 64 bits.
fn wide(hash: u32) -> u64 {
    u64::from(hash) << 32 | u64::from(hash)
}

/// How far a walk over an [`OrderedMap`] has come.
///
/// The map knows its walks and corrects them when places move. Each walk
/// therefore sees every entry once, whatever is added or removed meanwhile.
#[derive(Debug)]
pub(crate) struct Walk(Rc<Cell<usize>>);

/// A map that keeps the order in which its entries were added.
#[derive(Finalize, JsData)]
pub struct OrderedMap<V> {
    places: Vec<Place<V>>,
    /// Finds the place of a key.
    table: HashTable<u32>,
    /// All places before this one are empty.
    first: usize,
    walks: RefCell<Vec<Weak<Cell<usize>>>>,
}

unsafe impl<V: Trace> Trace for OrderedMap<V> {
    custom_trace!(this, mark, {
        for place in &this.places {
            if let Place::Entry { key, value, .. } = place {
                mark(key);
                mark(value);
            }
        }
    });
}

impl<V: Debug> Debug for OrderedMap<V> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> Result<(), std::fmt::Error> {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

/// The copy has no gaps, and no walks.
impl<V: Clone> Clone for OrderedMap<V> {
    fn clone(&self) -> Self {
        let mut copy = Self::with_capacity(self.len());
        copy.places
            .extend(self.places.iter().filter(|place| !place.is_empty()).cloned());
        copy.fill_table();
        copy
    }
}

impl<V> OrderedMap<V> {
    /// Creates a new empty `OrderedMap`.
    #[must_use]
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    /// Creates a new empty `OrderedMap` with the specified capacity.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            places: Vec::with_capacity(capacity),
            table: HashTable::with_capacity(capacity),
            first: 0,
            walks: RefCell::default(),
        }
    }

    /// Gets the number of key-value pairs in the map.
    ///
    /// Computes in **O(1)** time.
    #[must_use]
    pub fn len(&self) -> usize {
        self.table.len()
    }

    /// Returns true if the map contains no elements.
    ///
    /// Computes in **O(1)** time.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    /// Insert a key-value pair in the map.
    ///
    /// If an equivalent key already exists in the map: the key remains and
    /// retains in its place in the order, its corresponding value is updated
    /// with `value` and the older value is returned inside `Some(_)`.
    ///
    /// If no equivalent key existed in the map: the new key-value pair is
    /// inserted, last in order, and `None` is returned.
    ///
    /// Computes in **O(1)** time (amortized average).
    ///
    /// # Panics
    ///
    /// Panics if the map would need more than `u32::MAX` places.
    pub fn insert(&mut self, key: JsValue, value: V) -> Option<V> {
        let hash = hash_of(&key);
        let places = &mut self.places;
        let entry = self.table.entry(
            wide(hash),
            |&place| places[place as usize].holds(hash, &key),
            |&place| places[place as usize].hash(),
        );
        match entry {
            hash_table::Entry::Occupied(entry) => {
                let place = *entry.get() as usize;
                match &mut places[place] {
                    Place::Entry { value: old, .. } => Some(mem::replace(old, value)),
                    Place::Empty => None,
                }
            }
            hash_table::Entry::Vacant(entry) => {
                entry.insert(u32::try_from(places.len()).expect("too many entries in a map"));
                places.push(Place::Entry { hash, key, value });
                None
            }
        }
    }

    /// Remove the key-value pair equivalent to `key` and return
    /// its value. The order of the other pairs stays as it is.
    ///
    /// Return `None` if `key` is not in map.
    ///
    /// Computes in **O(1)** time (amortized average).
    pub fn remove(&mut self, key: &JsValue) -> Option<V> {
        let hash = hash_of(key);
        let places = &self.places;
        let (place, _) = self
            .table
            .find_entry(wide(hash), |&place| {
                places[place as usize].holds(hash, key)
            })
            .ok()?
            .remove();
        let place = place as usize;
        let removed = mem::replace(&mut self.places[place], Place::Empty);
        if place == self.first {
            let more = &self.places[place..];
            self.first += more.iter().take_while(|place| place.is_empty()).count();
        }
        if self.places.len() > 2 * self.len() + 8 {
            self.close_gaps();
        }
        match removed {
            Place::Entry { value, .. } => Some(value),
            Place::Empty => None,
        }
    }

    /// Moves the entries together. Every walk goes on at the entry it was at.
    fn close_gaps(&mut self) {
        for walk in self.walks.get_mut().iter().filter_map(Weak::upgrade) {
            let done = &self.places[..walk.get()];
            walk.set(done.iter().filter(|place| !place.is_empty()).count());
        }
        self.places.retain(|place| !place.is_empty());
        self.first = 0;
        let enough = 2 * self.places.len() + 16;
        if self.places.capacity() > 2 * enough {
            self.places.shrink_to(enough);
            self.table = HashTable::with_capacity(enough);
        } else {
            self.table.clear();
        }
        self.fill_table();
    }

    /// Fills the empty table from a list without gaps.
    fn fill_table(&mut self) {
        let places = &self.places;
        for (place, entry) in (0..).zip(places) {
            self.table
                .insert_unique(entry.hash(), place, |&place| places[place as usize].hash());
        }
    }

    /// Removes all elements from the map. Walks see what is added afterwards.
    pub fn clear(&mut self) {
        self.places = Vec::new();
        self.table = HashTable::new();
        self.first = 0;
        for walk in self.walks.get_mut().iter().filter_map(Weak::upgrade) {
            walk.set(0);
        }
    }

    /// Return a reference to the value stored for `key`, if it is present,
    /// else `None`.
    ///
    /// Computes in **O(1)** time (average).
    pub fn get(&self, key: &JsValue) -> Option<&V> {
        if self.is_empty() {
            return None;
        }
        let hash = hash_of(key);
        let place = self.table.find(wide(hash), |&place| {
            self.places[place as usize].holds(hash, key)
        })?;
        match &self.places[*place as usize] {
            Place::Entry { value, .. } => Some(value),
            Place::Empty => None,
        }
    }

    /// Return `true` if an equivalent to `key` exists in the map.
    ///
    /// Computes in **O(1)** time (average).
    #[must_use]
    pub fn contains_key(&self, key: &JsValue) -> bool {
        self.get(key).is_some()
    }

    /// Return an iterator over the key-value pairs of the map, in their order
    pub fn iter(&self) -> impl Iterator<Item = (&JsValue, &V)> {
        self.places[self.first..]
            .iter()
            .filter_map(|place| match place {
                Place::Entry { key, value, .. } => Some((key, value)),
                Place::Empty => None,
            })
    }

    /// Starts a walk over the map during which the map may change.
    pub(crate) fn walk(&self) -> Walk {
        let walk = Rc::new(Cell::new(0));
        let mut walks = self.walks.borrow_mut();
        if walks.len() == walks.capacity() {
            walks.retain(|walk| walk.strong_count() > 0);
        }
        walks.push(Rc::downgrade(&walk));
        Walk(walk)
    }

    /// The next entry of a walk that this map started.
    ///
    /// After `None` a later call finds entries that were added in between.
    pub(crate) fn step(&self, walk: &Walk) -> Option<(&JsValue, &V)> {
        let mut at = walk.0.get().max(self.first);
        let entry = loop {
            match self.places.get(at) {
                Some(Place::Entry { key, value, .. }) => {
                    at += 1;
                    break Some((key, value));
                }
                Some(Place::Empty) => at += 1,
                None => break None,
            }
        };
        walk.0.set(at);
        entry
    }
}
