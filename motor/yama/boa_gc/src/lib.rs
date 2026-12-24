//! Boa's **`boa_gc`** crate implements a garbage collector.
//!
//! # Crate Overview
//! **`boa_gc`** is a mark-sweep garbage collector that implements a [`Trace`] and [`Finalize`] trait
//! for garbage collected values.
#![doc = include_str!("../ABOUT.md")]
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/boa-dev/boa/main/assets/logo_black.svg",
    html_favicon_url = "https://raw.githubusercontent.com/boa-dev/boa/main/assets/logo_black.svg"
)]
#![cfg_attr(not(test), forbid(clippy::unwrap_used))]
#![allow(
    clippy::module_name_repetitions,
    clippy::redundant_pub_crate,
    clippy::let_unit_value
)]

extern crate self as boa_gc;

mod cell;
mod pointers;
mod trace;

pub(crate) mod internals;

use internals::{EphemeronBox, ErasedEphemeronBox, ErasedWeakMapBox, WeakMapBox};
use pointers::{NonTraceable, RawWeakMap};
use std::{
    cell::{Cell, RefCell},
    mem,
    ptr::NonNull,
};

pub use crate::trace::{Finalize, Trace, Tracer};
pub use boa_macros::{Finalize, Trace};
pub use cell::{GcRef, GcRefCell, GcRefMut};
pub use internals::GcBox;
pub use pointers::{Ephemeron, Gc, GcErased, WeakGc, WeakMap};

type GcErasedPointer = NonNull<GcBox<NonTraceable>>;
type EphemeronPointer = NonNull<dyn ErasedEphemeronBox>;
type ErasedWeakMapBoxPointer = NonNull<dyn ErasedWeakMapBox>;

thread_local!(static GC_DROPPING: Cell<bool> = const { Cell::new(false) });
// Kızıl için eklendi: süren toplama
thread_local!(static GC_RUNNING: Cell<Run> = const { Cell::new(Run::None) });
// Kızıl için eklendi: son bağı kopan, bırakılmayı bekleyen nesneler
thread_local!(static FALLEN: RefCell<Vec<GcErasedPointer>> = const { RefCell::new(Vec::new()) });
thread_local!(static BOA_GC: RefCell<BoaGc> = RefCell::new( BoaGc {
    config: GcConfig::default(),
    runtime: GcRuntimeData::default(),
    spare: Vec::default(),
    young: Vec::default(),
    strongs: Vec::default(),
    weaks: Vec::default(),
    weak_maps: Vec::default(),
}));

#[derive(Debug, Clone, Copy)]
struct GcConfig {
    /// The threshold at which the garbage collector will trigger a collection.
    threshold: usize,
}

// Setting the defaults to an arbitrary value currently.
//
// TODO: Add a configure later
impl Default for GcConfig {
    fn default() -> Self {
        Self {
            // Start at 1MB, the nursary size for V8 is ~1-8MB and SM can be up to 16MB
            threshold: 1_048_576,
        }
    }
}

#[derive(Default, Debug, Clone, Copy)]
struct GcRuntimeData {
    collections: usize,
    bytes_allocated: usize,
}

#[derive(Debug)]
struct BoaGc {
    config: GcConfig,
    runtime: GcRuntimeData,
    /// Kızıl için eklendi: değeri bırakılmış kutular, 8 baytlık adımlarla boylarına göre
    spare: Vec<Vec<GcErasedPointer>>,
    /// Kızıl için eklendi: son toplamadan beri değer konan kutular. Her kutu `strongs` içinde de vardır
    young: Vec<GcErasedPointer>,
    strongs: Vec<GcErasedPointer>,
    weaks: Vec<EphemeronPointer>,
    weak_maps: Vec<ErasedWeakMapBoxPointer>,
}

impl Drop for BoaGc {
    fn drop(&mut self) {
        Collector::dump(self);
    }
}

// Whether or not the thread is currently in the sweep phase of garbage collection.
// During this phase, attempts to dereference a `Gc<T>` pointer will trigger a panic.
/// `DropGuard` flags whether the Collector is currently running `Collector::sweep()` or `Collector::dump()`
///
/// While the `DropGuard` is active, all `GcBox`s must not be dereferenced or accessed as it could cause Undefined Behavior
#[derive(Debug, Clone)]
struct DropGuard;

impl DropGuard {
    fn new() -> Self {
        GC_DROPPING.with(|dropping| dropping.set(true));
        Self
    }
}

impl Drop for DropGuard {
    fn drop(&mut self) {
        GC_DROPPING.with(|dropping| dropping.set(false));
    }
}

/// Returns `true` if it is safe for a type to run [`Finalize::finalize`].
#[must_use]
#[inline]
pub fn finalizer_safe() -> bool {
    GC_DROPPING.with(|dropping| !dropping.get())
}

/// Kızıl için eklendi: hangi toplama sürüyor?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    None,
    /// Yalnızca son toplamadan beri kurulan nesneler taranıyor
    Young,
    Full,
}

impl Run {
    fn start(self) -> RunGuard {
        GC_RUNNING.set(self);
        RunGuard
    }
}

/// Kızıl için eklendi: toplama yarıda kalsa da (panik) işaret geri alınır
struct RunGuard;

impl Drop for RunGuard {
    fn drop(&mut self) {
        GC_RUNNING.set(Run::None);
    }
}

/// Kızıl için eklendi
#[inline]
fn only_young() -> bool {
    GC_RUNNING.get() == Run::Young
}

/// Kızıl için eklendi: son bağı kopan nesneyi sıraya koyar, bir sonraki nesne kurulurken bırakılır
///
/// Boa her nesnenin kaç bağı olduğunu zaten sayar. Birbirini tutmayan nesneler (çöplerin çoğu) böylece
/// bütün belleği tarayan toplayıcıyı beklemez. Hemen burada bırakmak güvenli değildir: bağı koparan kod
/// o sırada başka bir nesneyi değiştiriyor olabilir.
#[inline(never)]
fn fallen(node: GcErasedPointer) {
    // SAFETY: The allocation outlives its last handle, only the allocator or the collector frees it.
    let header = &unsafe { node.as_ref() }.header;
    // Toplayıcının o an bıraktığı nesneler onundur; genç toplama yaşlı bir nesnenin son bağını koparabilir
    let taken = match GC_RUNNING.get() {
        Run::None => false,
        Run::Young => header.is_young(),
        Run::Full => true,
    };
    if !taken && !header.is_weakly_held() {
        // İş parçacığı kapanırken liste gitmiş olabilir
        let _ = FALLEN.try_with(|l| l.borrow_mut().push(node));
    }
}

/// Kızıl için eklendi: bırakılırken başka nesneleri değiştiren türler
#[inline]
fn careful<T>() -> bool {
    let name = std::any::type_name::<T>();
    name.ends_with("::MapIterator>") || name.ends_with("::SetIterator>")
}

/// Kızıl için eklendi: yalnızca bu hizadaki kutular yeniden kullanılır (Boa'nınkilerin hepsi böyle)
const SPARE_ALIGN: usize = 8;
/// Kızıl için eklendi: bu kadar yeni nesne birikince yalnızca onlar taranır
const YOUNG_LIMIT: usize = if cfg!(test) { 500 } else { 65_536 };

/// The Allocator handles allocation of garbage collected values.
///
/// The allocator can trigger a garbage collection.
#[derive(Debug, Clone, Copy)]
struct Allocator;

impl Allocator {
    /// Allocate a new garbage collected value to the Garbage Collector's heap.
    fn alloc_gc<T: Trace>(value: GcBox<T>) -> NonNull<GcBox<T>> {
        let element_size = size_of_val::<GcBox<T>>(&value);
        BOA_GC.with(|st| {
            let mut gc = st.borrow_mut();

            Self::manage_state(&mut gc);

            // Kızıl için eklendi: yarım kalmış bir Map ya da Set gezgini bırakılırken gezdiği nesneyi
            // değiştirir; çalışan kod o sırada nesneye bakıyor olabilir. Bunlar tam toplamayı bekler
            if careful::<T>() {
                value.header.hold_weakly();
            }

            // Kızıl için eklendi: aynı boyda boş kutu varsa o kullanılır
            if align_of::<GcBox<T>>() == SPARE_ALIGN
                && let Some(node) = gc
                    .spare
                    .get_mut(element_size / SPARE_ALIGN)
                    .and_then(Vec::pop)
            {
                // SAFETY: The box is still allocated and listed in `strongs`.
                let listed = unsafe { node.as_ref() }.header.is_young();
                let ptr = node.cast::<GcBox<T>>();
                // SAFETY: The value of this box is already dropped, and the box was allocated with the
                // same size and alignment.
                unsafe { ptr.write(value) };
                // SAFETY: Initialized above.
                unsafe { ptr.as_ref() }.header.set_young(true);
                if !listed {
                    gc.young.push(node);
                }
                gc.runtime.bytes_allocated += element_size;

                return ptr;
            }

            // Safety: value cannot be a null pointer, since `Box` cannot return null pointers.
            let ptr = unsafe { NonNull::new_unchecked(Box::into_raw(Box::new(value))) };
            let erased: NonNull<GcBox<NonTraceable>> = ptr.cast();

            gc.strongs.push(erased);
            // Kızıl için eklendi
            //
            // SAFETY: Allocated above.
            unsafe { ptr.as_ref() }.header.set_young(true);
            gc.young.push(erased);
            gc.runtime.bytes_allocated += element_size;

            ptr
        })
    }

    fn alloc_ephemeron<K: Trace + ?Sized, V: Trace>(
        value: EphemeronBox<K, V>,
    ) -> NonNull<EphemeronBox<K, V>> {
        let element_size = size_of_val::<EphemeronBox<K, V>>(&value);
        BOA_GC.with(|st| {
            let mut gc = st.borrow_mut();

            Self::manage_state(&mut gc);
            // Safety: value cannot be a null pointer, since `Box` cannot return null pointers.
            let ptr = unsafe { NonNull::new_unchecked(Box::into_raw(Box::new(value))) };
            let erased: NonNull<dyn ErasedEphemeronBox> = ptr;

            gc.weaks.push(erased);
            gc.runtime.bytes_allocated += element_size;

            ptr
        })
    }

    fn alloc_weak_map<K: Trace + ?Sized, V: Trace>() -> WeakMap<K, V> {
        let weak_map = WeakMap {
            inner: Gc::new(GcRefCell::new(RawWeakMap::new())),
        };
        let weak = WeakGc::new(&weak_map.inner);

        BOA_GC.with(|st| {
            let mut gc = st.borrow_mut();

            let weak_box = WeakMapBox { map: weak };

            // Safety: value cannot be a null pointer, since `Box` cannot return null pointers.
            let ptr = unsafe { NonNull::new_unchecked(Box::into_raw(Box::new(weak_box))) };
            let erased: ErasedWeakMapBoxPointer = ptr;

            gc.weak_maps.push(erased);

            weak_map
        })
    }

    /// Kızıl için eklendi: son bağı kopan nesneleri bırakır; onlarla birlikte bağı kopanlar da gider
    fn settle(gc: &mut BoaGc) {
        while let Some(node) = FALLEN.with(|l| l.borrow_mut().pop()) {
            // SAFETY: No handle to this node is left, strong or weak, so nothing can reach its value.
            unsafe { Self::empty(gc, node) };
        }
    }

    /// Kızıl için eklendi: değeri bırakır, kutuyu yeniden kullanılmak üzere ayırır
    ///
    /// # Safety
    ///
    /// `node` must be listed in `strongs`, and its value must not be reachable anymore.
    unsafe fn empty(gc: &mut BoaGc, node: GcErasedPointer) {
        // SAFETY: The caller ensures that the box is allocated.
        let node_ref = unsafe { node.as_ref() };
        let (size, align) = (node_ref.size(), node_ref.vtable.align());
        let drop_value_fn = node_ref.vtable.drop_value_fn();

        // SAFETY: The function pointer is appropriate for this node type because we extract it from it's VTable.
        unsafe { drop_value_fn(node) };
        node_ref.header.set_free();
        gc.runtime.bytes_allocated -= size;

        if align == SPARE_ALIGN {
            let class = size / SPARE_ALIGN;
            if gc.spare.len() <= class {
                gc.spare.resize_with(class + 1, Vec::new);
            }
            gc.spare[class].push(node);
        }
    }

    // Kızıl için değiştirildi: çoğu zaman yalnızca yeni nesneler taranır. Bütün bellek ancak son tam
    // toplamadan kalanın iki katına (en az 8, en çok 64 MB fazlasına) çıkınca taranır; önceden %43
    // fazlası yetiyordu ve büyük sayfalarda sürenin yarısı buna gidiyordu
    fn manage_state(gc: &mut BoaGc) {
        Self::settle(gc);
        if gc.young.len() >= YOUNG_LIMIT && gc.runtime.bytes_allocated <= gc.config.threshold {
            Collector::collect_young(gc);
            Self::settle(gc);
        }
        if gc.runtime.bytes_allocated > gc.config.threshold {
            Collector::collect(gc);

            let live = gc.runtime.bytes_allocated;
            let more = (live + (8 << 20)).min(64 << 20).max(live / 100 * 43);
            gc.config.threshold = live + more;
        }
    }
}

struct Unreachables {
    strong: Vec<GcErasedPointer>,
    weak: Vec<NonNull<dyn ErasedEphemeronBox>>,
}

/// This collector currently functions in four main phases
///
/// Mark -> Finalize -> Mark -> Sweep
///
/// 1. Mark nodes as reachable.
/// 2. Finalize the unreachable nodes.
/// 3. Mark again because `Finalize::finalize` can potentially resurrect dead nodes.
/// 4. Sweep and drop all dead nodes.
///
/// A better approach in a more concurrent structure may be to reorder.
///
/// Mark -> Sweep -> Finalize
struct Collector;

impl Collector {
    /// Run a collection on the full heap.
    fn collect(gc: &mut BoaGc) {
        gc.runtime.collections += 1;
        // Kızıl için eklendi
        debug_assert!(FALLEN.with_borrow(Vec::is_empty), "`settle` comes first");
        let _run = Run::Full.start();
        Self::discard_free(gc);

        Self::trace_non_roots(gc);

        let mut tracer = Tracer::new();

        let unreachables = Self::mark_heap(&mut tracer, &gc.strongs, &gc.weaks, &gc.weak_maps);

        assert!(tracer.is_empty(), "The queue should be empty");

        // Only finalize if there are any unreachable nodes.
        if !unreachables.strong.is_empty() || !unreachables.weak.is_empty() {
            // Finalize all the unreachable nodes.
            // SAFETY: All passed pointers are valid, since we won't deallocate until `Self::sweep`.
            unsafe { Self::finalize(unreachables) };

            // Reuse the tracer's already allocated capacity.
            let _final_unreachables =
                Self::mark_heap(&mut tracer, &gc.strongs, &gc.weaks, &gc.weak_maps);
        }

        // SAFETY: The head of our linked list is always valid per the invariants of our GC.
        unsafe {
            Self::sweep(
                &mut gc.strongs,
                &mut gc.weaks,
                &mut gc.runtime.bytes_allocated,
            );
        }

        // Weak maps have to be cleared after the sweep, since the process dereferences GcBoxes.
        gc.weak_maps.retain(|w| {
            // SAFETY: The caller must ensure the validity of every node of `heap_start`.
            let node_ref = unsafe { w.as_ref() };

            if node_ref.is_live() {
                node_ref.clear_dead_entries();

                true
            } else {
                // SAFETY:
                // The `Allocator` must always ensure its start node is a valid, non-null pointer that
                // was allocated by `Box::from_raw(Box::new(..))`.
                let _unmarked_node = unsafe { Box::from_raw(w.as_ptr()) };

                false
            }
        });

        gc.strongs.shrink_to(gc.strongs.len() >> 2);
        gc.weaks.shrink_to(gc.weaks.len() >> 2);
        gc.weak_maps.shrink_to(gc.weak_maps.len() >> 2);
    }

    /// Kızıl için eklendi: boş kutuları geri verir
    fn discard_free(gc: &mut BoaGc) {
        gc.young.clear();
        gc.spare.iter_mut().for_each(Vec::clear);
        gc.strongs.retain(|node| {
            // SAFETY: Every listed box is allocated.
            let node_ref = unsafe { node.as_ref() };
            if !node_ref.header.is_free() {
                return true;
            }
            // SAFETY: Size and alignment come from a `GcBox` type.
            let layout = unsafe {
                std::alloc::Layout::from_size_align_unchecked(
                    node_ref.size(),
                    node_ref.vtable.align(),
                )
            };
            // SAFETY: The value is already dropped, and `Box::new` allocated the box with this layout.
            unsafe { std::alloc::dealloc(node.as_ptr().cast(), layout) };
            false
        });
    }

    /// Kızıl için eklendi: yalnızca son toplamadan beri kurulan nesneleri tarar
    ///
    /// Nesnelerin çoğu kurulduktan az sonra işini bitirir. Bir genç nesnenin bağlarından genç
    /// nesnelerdekiler çıkarılınca geriye kalan varsa onu yaşlı bir nesne ya da çalışan kod tutuyordur:
    /// kendisi ve ondan ulaşılan gençler yaşar ve yaşlanır, ötekiler bırakılır. Yaşlı nesnelere hiç
    /// bakılmaz. Zayıf bağla tutulmuş nesneler yaşar, onlara tam toplama bakar.
    fn collect_young(gc: &mut BoaGc) {
        let _run = Run::Young.start();

        gc.young.retain(|node| {
            // SAFETY: Every listed box is allocated.
            let header = &unsafe { node.as_ref() }.header;
            if header.is_free() {
                header.set_young(false);
            }
            !header.is_free()
        });

        for node in &gc.young {
            // SAFETY: Same as in `trace_non_roots`.
            unsafe { node.as_ref().trace_non_roots_fn()(*node) };
        }

        let mut tracer = Tracer::only_young();
        for node in &gc.young {
            // SAFETY: Every listed box is allocated.
            let node_ref = unsafe { node.as_ref() };
            if node_ref.is_rooted() || node_ref.header.is_weakly_held() {
                tracer.enqueue(*node);
                // SAFETY: All nodes are valid, as this phase cannot drop any node.
                unsafe { tracer.trace_until_empty() };
            }
        }

        for node in &gc.young {
            // SAFETY: Every listed box is allocated, no value is dropped yet.
            let node_ref = unsafe { node.as_ref() };
            if !node_ref.is_marked() {
                // SAFETY: The function pointer is appropriate for this node type because we extract it from it's VTable.
                unsafe { node_ref.run_finalizer_fn()(*node) };
            }
        }

        let _guard = DropGuard::new();
        let mut young = mem::take(&mut gc.young);
        for node in young.drain(..) {
            // SAFETY: Every listed box stays allocated during a young collection.
            let node_ref = unsafe { node.as_ref() };
            node_ref.header.set_young(false);
            if node_ref.is_marked() {
                node_ref.header.unmark();
                node_ref.reset_non_root_count();
            } else {
                debug_assert_eq!(node_ref.header.ref_count(), 0, "`Trace` misses a handle");
                // SAFETY: Every handle of this node was in an unmarked node, and those are all dropped here.
                unsafe { Allocator::empty(gc, node) };
            }
        }
        gc.young = young;
    }

    fn trace_non_roots(gc: &BoaGc) {
        // Count all the handles located in GC heap.
        // Then, we can find whether there is a reference from other places, and they are the roots.
        for node in &gc.strongs {
            // SAFETY: node must be valid as this phase cannot drop any node.
            let trace_non_roots_fn = unsafe { node.as_ref() }.trace_non_roots_fn();

            // SAFETY: The function pointer is appropriate for this node type because we extract it from it's VTable.
            unsafe {
                trace_non_roots_fn(*node);
            }
        }

        for eph in &gc.weaks {
            // SAFETY: node must be valid as this phase cannot drop any node.
            let eph_ref = unsafe { eph.as_ref() };
            eph_ref.trace_non_roots();
        }
    }

    /// Walk the heap and mark any nodes deemed reachable
    fn mark_heap(
        tracer: &mut Tracer,
        strongs: &[GcErasedPointer],
        weaks: &[EphemeronPointer],
        weak_maps: &[ErasedWeakMapBoxPointer],
    ) -> Unreachables {
        // Walk the list, tracing and marking the nodes
        let mut strong_dead = Vec::new();
        let mut pending_ephemerons = Vec::new();

        // === Preliminary mark phase ===
        //
        // 0. Get the naive list of possibly dead nodes.
        for node in strongs {
            // SAFETY: node must be valid as this phase cannot drop any node.
            let node_ref = unsafe { node.as_ref() };
            if node_ref.is_rooted() {
                tracer.enqueue(*node);

                // SAFETY: all nodes must be valid as this phase cannot drop any node.
                unsafe {
                    tracer.trace_until_empty();
                }
            } else if !node_ref.is_marked() {
                strong_dead.push(*node);
            }
        }

        // 0.1. Early return if there are no ephemerons in the GC
        if weaks.is_empty() {
            strong_dead.retain_mut(|node| {
                // SAFETY: node must be valid as this phase cannot drop any node.
                unsafe { !node.as_ref().is_marked() }
            });
            return Unreachables {
                strong: strong_dead,
                weak: Vec::new(),
            };
        }

        // === Weak mark phase ===
        //
        //
        // 1. Get the naive list of ephemerons that are supposedly dead or their key is dead and
        // trace all the ephemerons that have roots and their keys are live. Also remove from
        // this list the ephemerons that are marked but their value is dead.
        for eph in weaks {
            // SAFETY: node must be valid as this phase cannot drop any node.
            let eph_ref = unsafe { eph.as_ref() };
            let header = eph_ref.header();
            if header.is_rooted() {
                header.mark();
            }
            // SAFETY: the garbage collector ensures `eph_ref` always points to valid data.
            if unsafe { !eph_ref.trace(tracer) } {
                pending_ephemerons.push(*eph);
            }

            // SAFETY: all nodes must be valid as this phase cannot drop any node.
            unsafe {
                tracer.trace_until_empty();
            }
        }

        // 2. Trace all the weak pointers in the live weak maps to make sure they do not get swept.
        for w in weak_maps {
            // SAFETY: node must be valid as this phase cannot drop any node.
            let node_ref = unsafe { w.as_ref() };

            // SAFETY: The garbage collector ensures that all nodes are valid.
            unsafe { node_ref.trace(tracer) };

            // SAFETY: all nodes must be valid as this phase cannot drop any node.
            unsafe {
                tracer.trace_until_empty();
            }
        }

        // 3. Iterate through all pending ephemerons, removing the ones which have been successfully
        // traced. If there are no changes in the pending ephemerons list, it means that there are no
        // more reachable ephemerons from the remaining ephemeron values.
        let mut previous_len = pending_ephemerons.len();
        loop {
            pending_ephemerons.retain_mut(|eph| {
                // SAFETY: node must be valid as this phase cannot drop any node.
                let eph_ref = unsafe { eph.as_ref() };
                // SAFETY: the garbage collector ensures `eph_ref` always points to valid data.
                let is_key_marked = unsafe { !eph_ref.trace(tracer) };

                // SAFETY: all nodes must be valid as this phase cannot drop any node.
                unsafe {
                    tracer.trace_until_empty();
                }

                is_key_marked
            });

            if previous_len == pending_ephemerons.len() {
                break;
            }

            previous_len = pending_ephemerons.len();
        }

        // 4. The remaining list should contain the ephemerons that are either unreachable or its key
        // is dead. Cleanup the strong pointers since this procedure could have marked some more strong
        // pointers.
        strong_dead.retain_mut(|node| {
            // SAFETY: node must be valid as this phase cannot drop any node.
            unsafe { !node.as_ref().is_marked() }
        });

        Unreachables {
            strong: strong_dead,
            weak: pending_ephemerons,
        }
    }

    /// # Safety
    ///
    /// Passing a `strong` or a `weak` vec with invalid pointers will result in Undefined Behaviour.
    unsafe fn finalize(unreachables: Unreachables) {
        for node in unreachables.strong {
            // SAFETY: The caller must ensure all pointers inside `unreachables.strong` are valid.
            let node_ref = unsafe { node.as_ref() };
            let run_finalizer_fn = node_ref.run_finalizer_fn();

            // SAFETY: The function pointer is appropriate for this node type because we extract it from it's VTable.
            unsafe {
                run_finalizer_fn(node);
            }
        }
        for node in unreachables.weak {
            // SAFETY: The caller must ensure all pointers inside `unreachables.weak` are valid.
            let node = unsafe { node.as_ref() };
            node.finalize_and_clear();
        }
    }

    /// # Safety
    ///
    /// - Providing an invalid pointer in the `heap_start` or in any of the headers of each
    ///   node will result in Undefined Behaviour.
    /// - Providing a list of pointers that weren't allocated by `Box::into_raw(Box::new(..))`
    ///   will result in Undefined Behaviour.
    unsafe fn sweep(
        strong: &mut Vec<GcErasedPointer>,
        weak: &mut Vec<EphemeronPointer>,
        total_allocated: &mut usize,
    ) {
        let _guard = DropGuard::new();

        strong.retain(|node| {
            // SAFETY: The caller must ensure the validity of every node of `heap_start`.
            let node_ref = unsafe { node.as_ref() };
            if node_ref.is_marked() {
                node_ref.header.unmark();
                node_ref.reset_non_root_count();
                // Kızıl için eklendi
                node_ref.header.set_young(false);

                true
            } else {
                // SAFETY: The algorithm ensures only unmarked/unreachable pointers are dropped.
                // The caller must ensure all pointers were allocated by `Box::into_raw(Box::new(..))`.
                let drop_fn = node_ref.drop_fn();
                let size = node_ref.size();
                *total_allocated -= size;

                // SAFETY: The function pointer is appropriate for this node type because we extract it from it's VTable.
                unsafe {
                    drop_fn(*node);
                }

                false
            }
        });

        weak.retain(|eph| {
            // SAFETY: The caller must ensure the validity of every node of `heap_start`.
            let eph_ref = unsafe { eph.as_ref() };
            let header = eph_ref.header();
            if header.is_marked() {
                header.unmark();
                header.reset_non_root_count();

                true
            } else {
                // SAFETY: The algorithm ensures only unmarked/unreachable pointers are dropped.
                // The caller must ensure all pointers were allocated by `Box::into_raw(Box::new(..))`.
                let unmarked_eph = unsafe { Box::from_raw(eph.as_ptr()) };
                let unallocated_bytes = size_of_val(&*unmarked_eph);
                *total_allocated -= unallocated_bytes;

                false
            }
        });
    }

    // Clean up the heap when BoaGc is dropped
    fn dump(gc: &mut BoaGc) {
        // Weak maps have to be dropped first, since the process dereferences GcBoxes.
        // This can be done without initializing a dropguard since no GcBox's are being dropped.
        for node in mem::take(&mut gc.weak_maps) {
            // SAFETY:
            // The `Allocator` must always ensure its start node is a valid, non-null pointer that
            // was allocated by `Box::from_raw(Box::new(..))`.
            let _unmarked_node = unsafe { Box::from_raw(node.as_ptr()) };
        }

        // Not initializing a dropguard since this should only be invoked when BOA_GC is being dropped.
        let _guard = DropGuard::new();

        // Kızıl için eklendi: boş kutuların değeri zaten bırakılmıştı
        Self::discard_free(gc);

        for node in mem::take(&mut gc.strongs) {
            // SAFETY:
            // The `Allocator` must always ensure its start node is a valid, non-null pointer that
            // was allocated by `Box::from_raw(Box::new(..))`.
            let drop_fn = unsafe { node.as_ref() }.drop_fn();

            // SAFETY: The function pointer is appropriate for this node type because we extract it from it's VTable.
            unsafe {
                drop_fn(node);
            }
        }

        for node in mem::take(&mut gc.weaks) {
            // SAFETY:
            // The `Allocator` must always ensure its start node is a valid, non-null pointer that
            // was allocated by `Box::from_raw(Box::new(..))`.
            let _unmarked_node = unsafe { Box::from_raw(node.as_ptr()) };
        }
    }
}

/// Forcefully runs a garbage collection of all inaccessible nodes.
pub fn force_collect() {
    BOA_GC.with(|current| {
        let mut gc = current.borrow_mut();
        // Kızıl için eklendi
        Allocator::settle(&mut gc);

        // Kızıl için değiştirildi: yalnızca boş kutu kalmış da olabilir
        if !gc.strongs.is_empty() || gc.runtime.bytes_allocated > 0 {
            Collector::collect(&mut gc);
        }
    });
}

#[cfg(test)]
mod test;

/// Returns `true` is any weak maps are currently allocated.
#[cfg(test)]
#[must_use]
pub fn has_weak_maps() -> bool {
    BOA_GC.with(|current| {
        let gc = current.borrow();

        !gc.weak_maps.is_empty()
    })
}
