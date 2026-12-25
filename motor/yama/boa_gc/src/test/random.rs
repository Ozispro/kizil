//! Kızıl için eklendi: rastgele kurulan, bağlanan ve bırakılan nesneler. Yaşayan hiçbir nesne
//! bırakılmamalı, tam toplamadan sonra da çöp kalmamalı.
use super::{Harness, run_test};
use crate::{
    Ephemeron, Finalize, Gc, GcRefCell, Trace, WeakGc, WeakMap, custom_trace, force_collect,
};
use std::{cell::Cell, collections::HashSet, rc::Rc};

const ALIVE: u64 = 0xA11CE;

/// Kaç değer yaşıyor? Bırakılan değer bir daha kullanılırsa ya da bırakılırsa yakalanır
struct Alive(Rc<Cell<usize>>, u64);

impl Alive {
    fn new(count: &Rc<Cell<usize>>) -> Self {
        count.set(count.get() + 1);
        Self(count.clone(), ALIVE)
    }
    fn check(&self) {
        assert_eq!(self.1, ALIVE, "a freed value was used");
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        self.check();
        self.1 = 0;
        self.0.set(self.0.get() - 1);
    }
}

/// `JsValue` gibi: toplayıcı bakarken de bağı kopyalayıp bırakır
#[derive(Clone)]
struct Value(Gc<Node>);

impl Finalize for Value {
    fn finalize(&self) {
        drop(self.0.clone());
    }
}

// SAFETY: Every handle is marked.
unsafe impl Trace for Value {
    custom_trace!(this, mark, {
        let copy = this.0.clone();
        mark(&copy);
    });
}

#[derive(Trace, Finalize)]
struct Node {
    id: usize,
    #[unsafe_ignore_trace]
    alive: Alive,
    links: GcRefCell<Vec<Value>>,
    other: GcRefCell<Option<Gc<Other>>>,
    weak: GcRefCell<Option<WeakGc<Node>>>,
}

/// Başka boyda bir nesne: boş kutular yalnızca kendi boylarında kullanılır
#[derive(Trace, Finalize)]
struct Other {
    pad: [u64; 9],
    #[unsafe_ignore_trace]
    alive: Alive,
    back: Option<Gc<Node>>,
    pair: Option<Ephemeron<Node, Gc<Node>>>,
}

fn node(id: usize, count: &Rc<Cell<usize>>) -> Gc<Node> {
    Gc::new(Node {
        id,
        alive: Alive::new(count),
        links: GcRefCell::default(),
        other: GcRefCell::default(),
        weak: GcRefCell::default(),
    })
}

/// Köklerden ulaşılan her nesneye bakar, sayılarını verir
fn walk(roots: &[Gc<Node>]) -> usize {
    let mut seen = HashSet::new();
    let mut l = roots.to_vec();
    while let Some(n) = l.pop() {
        if !seen.insert(n.id) {
            continue;
        }
        n.alive.check();
        l.extend(n.links.borrow().iter().map(|v| v.0.clone()));
        if let Some(o) = &*n.other.borrow() {
            o.alive.check();
            assert_eq!(o.pad, [n.id as u64; 9]);
            l.extend(o.back.iter().cloned());
            if let Some(v) = o.pair.as_ref().and_then(Ephemeron::value) {
                v.alive.check();
            }
        }
        if let Some(w) = n.weak.borrow().as_ref().and_then(WeakGc::upgrade) {
            w.alive.check();
        }
    }
    seen.len()
}

fn run(seed: u64, steps: usize) {
    let mut x = seed;
    let mut rnd = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 20) as usize % n.max(1)
    };
    let count = Rc::new(Cell::new(0));
    let mut roots = vec![node(usize::MAX, &count)];
    let mut map = WeakMap::<Node, Gc<Node>>::new();

    for i in 0..steps {
        let mut any = |l: &[Gc<Node>]| l[rnd(l.len())].clone();
        let (a, b) = (any(&roots), any(&roots));
        match rnd(20) {
            0..=7 => {
                let n = node(i, &count);
                if rnd(2) == 0 {
                    n.links.borrow_mut().push(Value(a));
                } else {
                    a.links.borrow_mut().push(Value(n.clone()));
                }
                if rnd(3) == 0 {
                    roots.push(n);
                }
            }
            8 | 9 => a.links.borrow_mut().push(Value(b)),
            // Birbirini ve kendini tutan küçük halkalar
            10 | 11 => {
                let (n, m) = (node(i, &count), node(i + steps, &count));
                n.links
                    .borrow_mut()
                    .extend([Value(m.clone()), Value(n.clone())]);
                m.links.borrow_mut().push(Value(n));
                if rnd(4) == 0 {
                    a.links.borrow_mut().push(Value(m));
                }
            }
            12 | 13 if roots.len() > 1 => {
                let k = rnd(roots.len());
                roots.swap_remove(k);
            }
            14 => {
                let k = a.links.borrow().len();
                a.links.borrow_mut().truncate(rnd(k));
            }
            15 | 16 => {
                let pair = (rnd(3) == 0).then(|| Ephemeron::new(&b, node(i, &count)));
                *a.other.borrow_mut() = Some(Gc::new(Other {
                    pad: [a.id as u64; 9],
                    alive: Alive::new(&count),
                    back: (rnd(2) == 0).then_some(b),
                    pair,
                }));
            }
            17 => *a.weak.borrow_mut() = Some(WeakGc::new(&b)),
            18 => drop(map.insert(&a, b)),
            _ => {
                if let Some(v) = map.get(&a) {
                    v.value().expect("the key is alive").alive.check();
                }
            }
        }
        if roots.len() > 400 {
            roots.truncate(1 + rnd(300));
        }
        if i % 997 == 0 {
            walk(&roots);
        }
    }
    walk(&roots);
    drop(map);

    // `other` yaşayan düğümleri çoğaltabilir; sayım yalnızca bağlarla ulaşılanlardır
    let mut seen = HashSet::new();
    let mut l = roots.clone();
    while let Some(n) = l.pop() {
        if seen.insert(n.id) {
            *n.other.borrow_mut() = None;
            l.extend(n.links.borrow().iter().map(|v| v.0.clone()));
        }
    }
    // Birbirine bağlı zayıf çiftler her turda bir halka çözülür
    for _ in 0..8 {
        force_collect();
    }
    assert_eq!(count.get(), walk(&roots));

    drop(roots);
    for _ in 0..3 {
        force_collect();
    }
    assert_eq!(count.get(), 0);
    Harness::assert_empty_gc();
}

#[test]
fn random_graph() {
    for seed in [0x9E37_79B9_7F4A_7C15, 12345, 777_777_777, 0xDEAD_BEEF] {
        run_test(move || run(seed, if cfg!(miri) { 2_000 } else { 60_000 }));
    }
}

/// Kendisini tutmayan nesne toplayıcıyı beklemez, kutusu yeniden kullanılır
#[test]
fn freed_without_collection() {
    run_test(|| {
        let count = Rc::new(Cell::new(0));
        for i in 0..100_000 {
            let n = node(i, &count);
            n.links.borrow_mut().push(Value(node(i, &count)));
            assert!(count.get() <= 4);
        }
        Harness::assert_collections(0);
    });
}

/// Halkalar yalnızca yeni nesneleri tarayan toplamada gider
#[test]
fn young_cycles_are_collected() {
    run_test(|| {
        let count = Rc::new(Cell::new(0));
        for i in 0..20_000 {
            let n = node(i, &count);
            let itself = n.clone();
            n.links.borrow_mut().push(Value(itself));
            assert!(count.get() <= crate::YOUNG_LIMIT + 1);
        }
        assert!(count.get() > 0);
    });
}
