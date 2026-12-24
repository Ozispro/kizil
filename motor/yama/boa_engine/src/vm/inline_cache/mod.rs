use arrayvec::ArrayVec;
use itertools::Itertools;
use std::{cell::Cell, fmt};

use boa_gc::GcRefCell;
use boa_macros::{Finalize, Trace};

use crate::{
    JsString,
    object::shape::{
        Shape, WeakShape,
        slot::{Slot, SlotAttributes},
    },
};

#[cfg(test)]
mod tests;

pub(crate) const PIC_CAPACITY: usize = 4;

/// A cached shape-to-slot mapping for a polymorphic inline cache.
#[derive(Clone, Debug, Trace, Finalize)]
pub(crate) struct CacheEntry {
    /// A weak reference is kept to the shape to avoid the shape preventing deallocation.
    pub(crate) shape: WeakShape,
    #[unsafe_ignore_trace]
    pub(crate) slot: Slot,

    /// Kızıl için eklendi: biçimin o sıradaki sürümü
    #[unsafe_ignore_trace]
    pub(crate) version: u32,

    /// Kızıl için eklendi: özellik prototipteyse prototipin biçimi ve sürümü. Prototip sonradan
    /// değişince eski yer okunuyordu: yanlış değer, bazen de "index out of bounds" ile çökme
    pub(crate) holder: Option<WeakShape>,
    #[unsafe_ignore_trace]
    pub(crate) holder_version: u32,
}

impl CacheEntry {
    fn new(shape: &Shape, slot: Slot) -> Self {
        let holder = if slot.attributes.contains(SlotAttributes::PROTOTYPE) {
            shape.prototype().map(|p| {
                let p = p.borrow();
                (WeakShape::from(p.shape()), p.shape().stamp().1)
            })
        } else {
            None
        };
        let (holder, holder_version) = holder.map_or((None, 0), |(s, v)| (Some(s), v));
        Self {
            shape: shape.into(),
            slot,
            version: shape.stamp().1,
            holder,
            holder_version,
        }
    }

    /// Özellik hâlâ hatırlanan yerde mi?
    fn fresh(&self, shape: &Shape) -> bool {
        self.version == shape.stamp().1
            && (!self.slot.attributes.contains(SlotAttributes::PROTOTYPE)
                || self.holder.as_ref().and_then(WeakShape::upgrade).is_some_and(|h| {
                    shape.prototype().is_some_and(|p| {
                        p.borrow().shape().stamp() == (h.to_addr_usize(), self.holder_version)
                    })
                }))
    }
}

/// An inline cache entry for a property access.
#[derive(Clone, Debug, Trace, Finalize)]
pub(crate) struct InlineCache {
    /// The property that is accessed.
    pub(crate) name: JsString,

    /// Multiple cached shape-to-slot entries.
    pub(crate) entries: GcRefCell<ArrayVec<CacheEntry, PIC_CAPACITY>>,

    /// Whether this access site has seen too many shapes and should no longer be cached.
    #[unsafe_ignore_trace]
    pub(crate) megamorphic: Cell<bool>,
}

impl fmt::Display for InlineCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "(name:{} entries:", self.name.display_escaped())?;

        if self.megamorphic.get() {
            return write!(f, "(megamorphic))");
        }

        let entries = self.entries.borrow();
        let entries = entries.iter().map(|e| e.shape.to_addr_usize()).format(", ");

        write!(f, "({entries:#x}))")
    }
}

impl InlineCache {
    pub(crate) fn new(name: JsString) -> Self {
        Self {
            name,
            entries: GcRefCell::new(ArrayVec::new()),
            megamorphic: Cell::new(false),
        }
    }

    pub(crate) fn set(&self, shape: &Shape, slot: Slot) {
        if self.megamorphic.get() {
            return;
        }

        let mut entries = self.entries.borrow_mut();

        // Add a new entry if there's space.
        if entries
            .try_push(CacheEntry::new(shape, slot))
            .is_err()
        {
            // Polymorphic cache is full, transition to megamorphic.
            self.megamorphic.set(true);
            entries.clear();
        }
    }

    /// Returns the cached `(Shape, Slot)` if a matching shape exists in the inline cache.
    ///
    /// Opportunistically cleans up stale weak shape references during lookup.
    pub(crate) fn get(&self, shape: &Shape) -> Option<(Shape, Slot)> {
        if self.megamorphic.get() {
            return None;
        }

        let mut entries = self.entries.borrow_mut();
        let mut i = 0;
        let mut result = None;
        let shape_addr = shape.to_addr_usize();

        while i < entries.len() {
            if let Some(upgraded) = entries[i].shape.upgrade() {
                if upgraded.to_addr_usize() == shape_addr {
                    if entries[i].fresh(&upgraded) {
                        result = Some((upgraded, entries[i].slot));
                    } else {
                        entries.swap_remove(i);
                    }
                    break;
                }
                i += 1;
            } else {
                // Opportunistically clean up stale weak shapes.
                entries.swap_remove(i);
            }
        }

        result
    }
}
