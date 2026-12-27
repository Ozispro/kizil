// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Menü, kutu ve düğmelerin yumuşak geçişi; inen dosyanın yanında akan noktalar. `ui.rs`nin parçasıdır.
//!
//! Zayıf bilgisayarda da akıcı kalsın diye geçiş sırasında hiçbir şey yeniden çizilmez: değişen yerin eski
//! görüntüsü saklanır, pencereye verilirken yenisiyle karıştırılır. Tuvalde hep son görüntü durur.
use super::*;

const OPEN: f32 = 0.2;
const SHUT: f32 = 0.15;
const HOVER: f32 = 0.11;
/// Açılan kutunun kaydığı yol
const RISE: f32 = 9.0;
/// Üç noktanın yolu bir uçtan öbür uca bu kadar sürer (saniye)
pub(super) const FLOW: f32 = 1.6;
/// Bundan büyük yerlerde (adres kutusu gibi) fareyle gelen renk geçişi yapılmaz
const WIDE: (f32, f32) = (420.0, 70.0);

/// Eski görüntüsünden yenisine geçen yer; ölçüler pencerenin pikselleri
struct Veil {
    r: R,
    was: Vec<u32>,
    /// İlk karesi verilince başlar: yavaş çizilen pencerede geçişin başı atlanmaz
    at: Option<Instant>,
    len: f32,
    /// Açılan (`true`) ya da kapanan kutunun kayma payı; eksi: alttan gelir
    rise: Option<(bool, f32)>,
}
/// Noktaların aktığı şerit
struct Lane { id: u64, r: R, k: f32, c: Rgba }

pub(super) struct Smooth {
    veils: Vec<Veil>,
    lanes: Vec<Lane>,
    /// Son çizimde açık olan kutular ve farenin üstünde durduğu düğme
    boxes: Vec<(u8, R)>,
    over: Option<R>,
    mouse: (f32, f32),
    start: Instant,
    /// Yalnızca geçişin sıradaki karesi istendi
    pub(super) tick: bool,
    /// Pencerenin bütünü en son ne zaman verildi
    full: Instant,
}
impl Default for Smooth {
    fn default() -> Self {
        let now = Instant::now();
        Smooth { veils: vec![], lanes: vec![], boxes: vec![], over: None, mouse: (0.0, 0.0), start: now, tick: false, full: now }
    }
}

/// `a`: yeninin payı, 0-256
fn mix(was: u32, new: u32, a: u32) -> u32 {
    let b = 256 - a;
    let rb = ((was & 0xff00ff) * b + (new & 0xff00ff) * a) >> 8;
    let g = ((was & 0xff00) * b + (new & 0xff00) * a) >> 8;
    (rb & 0xff00ff) | (g & 0xff00)
}
fn close(a: &R, b: &R) -> bool {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 0.5
}
fn union(a: &R, b: &R) -> R {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    R::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y)
}

impl Veil {
    fn part(&self) -> f32 { self.at.map_or(0.0, |t| (t.elapsed().as_secs_f32() / self.len).min(1.0)) }
    /// Sol üst köşesi `o` olan görüntüye geçişin şu anki karesini işler
    fn lay(&self, px: &mut [u32], w: usize, o: (f32, f32)) {
        let p = 1.0 - (1.0 - self.part()).powi(3);
        if p >= 1.0 || w == 0 { return }
        let q = self.r.and(&R::new(o.0, o.1, w as f32, (px.len() / w) as f32));
        if q.w < 1.0 || q.h < 1.0 { return }
        let (a, n) = ((p * 256.0) as u32, q.w as usize);
        // Hedefteki ve eskisindeki ilk piksel
        let (x, y) = ((q.x - o.0) as usize, (q.y - o.1) as usize);
        let (u, v, uw, uh) = ((q.x - self.r.x) as usize, (q.y - self.r.y) as usize, self.r.w as usize, self.r.h as usize);
        let rows = q.h as usize;
        let (new, old) = match self.rise {
            Some((true, d)) => ((d * (1.0 - p)).round() as isize, 0),
            Some((false, d)) => (0, (d * p).round() as isize),
            None => (0, 0),
        };
        let at = |i: usize, d: isize, n: usize| (i as isize + d).clamp(0, n as isize - 1) as usize;
        for j in 0..rows {
            // Kayan görüntü yerinde okunur: henüz yazılmamış satırdan başlanır
            let j = if new >= 0 { j } else { rows - 1 - j };
            let (to, from) = ((y + j) * w + x, (y + at(j, new, rows)) * w + x);
            if to != from { px.copy_within(from..from + n, to) }
            let s = at(v + j, old, uh) * uw + u;
            for (t, f) in px[to..to + n].iter_mut().zip(&self.was[s..s + n]) { *t = mix(*f, *t, a) }
        }
    }
}
impl Lane {
    /// Soldan çıkıp sağda sönen üç nokta
    fn lay(&self, px: &mut [u32], w: usize, o: (f32, f32), t: f32) {
        if w == 0 { return }
        let h = px.len() / w;
        let (size, c) = (2.3 * self.k, u32::from(self.c.0) << 16 | u32::from(self.c.1) << 8 | u32::from(self.c.2));
        for i in 0..3 {
            let p = (t / FLOW + i as f32 / 3.0).fract();
            let light = (p.min(1.0 - p) * 5.0).min(1.0);
            let (cx, cy) = (self.r.x - o.0 + size + 1.0 + p * (self.r.w - size * 2.0 - 2.0), self.r.y - o.1 + self.r.h / 2.0);
            for y in (cy - size - 1.0).max(0.0) as usize..((cy + size + 2.0).max(0.0) as usize).min(h) {
                for x in (cx - size - 1.0).max(0.0) as usize..((cx + size + 2.0).max(0.0) as usize).min(w) {
                    let far = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                    let a = (size + 0.5 - far).clamp(0.0, 1.0) * light;
                    if a > 0.0 { let q = &mut px[y * w + x]; *q = mix(*q, c, (a * 256.0) as u32) }
                }
            }
        }
    }
}

impl Smooth {
    pub(super) fn clear(&mut self) {
        self.veils.clear();
        self.lanes.clear();
        self.boxes.clear();
        self.over = None;
    }
    pub(super) fn rests(&self) -> bool { self.veils.is_empty() && self.lanes.is_empty() }
    /// Bu kareyle değişecek yerler
    pub(super) fn areas(&self) -> impl Iterator<Item = R> + '_ {
        self.veils.iter().map(|v| R::new(v.r.x, v.r.y, v.r.w, v.r.h)).chain(self.lanes.iter().map(|l| R::new(l.r.x.floor(), l.r.y.floor(), l.r.w.ceil() + 1.0, l.r.h.ceil() + 1.0)))
    }
    /// Başka pencerenin açtığı boşluk kapansın diye arada bir bütün pencere verilir
    pub(super) fn whole_due(&mut self) -> bool {
        let due = self.full.elapsed() > Duration::from_secs(1);
        if due { self.full = Instant::now() }
        due
    }
    pub(super) fn lay(&self, px: &mut [u32], w: usize, o: (f32, f32)) {
        let t = self.start.elapsed().as_secs_f32();
        for l in &self.lanes { l.lay(px, w, o, t) }
        for v in &self.veils { v.lay(px, w, o) }
    }
    /// Yeni geçişler ilk karelerinde de biraz ilerlemiş görünür, basışa hemen karşılık gelir
    pub(super) fn begin(&mut self) {
        let t = Instant::now().checked_sub(Duration::from_millis(12));
        for v in self.veils.iter_mut().filter(|v| v.at.is_none()) { v.at = t.or_else(|| Some(Instant::now())) }
    }
    /// Son karesi verilen geçişler biter
    pub(super) fn settle(&mut self) { self.veils.retain(|v| v.part() < 1.0) }
    pub(super) fn no_lanes(&mut self) { self.lanes.clear() }
    /// `r` (pencerenin pikselleri) içinde kalan noktalar gizlenir: üstlerine menü açıldı
    pub(super) fn cover(&mut self, r: &R) { self.lanes.retain(|l| { let q = l.r.and(r); q.w <= 0.0 || q.h <= 0.0 }) }
    /// Şu an ekranda görünen `r`den başlayan geçiş
    fn veil(&mut self, cv: &Canvas, r: R, len: f32, rise: Option<(bool, f32)>) {
        let (x, y) = (r.x.floor(), r.y.floor());
        let r = R::new(x, y, (r.x + r.w).ceil() - x, (r.y + r.h).ceil() - y).and(&R::new(0.0, 0.0, cv.w as f32, cv.h as f32));
        if r.w < 1.0 || r.h < 1.0 { return }
        let (x, y, w, h) = (r.x as usize, r.y as usize, r.w as usize, r.h as usize);
        let mut was = Vec::with_capacity(w * h);
        for j in y..y + h { was.extend_from_slice(&cv.px[j * cv.w + x..j * cv.w + x + w]) }
        self.lay(&mut was, w, (r.x, r.y));
        // Bütünüyle altta kalan eski geçiş artık görünmez
        self.veils.retain(|v| !close(&v.r.and(&r), &v.r));
        self.veils.push(Veil { r, was, at: None, len, rise });
    }
}

impl App {
    /// Sayfanın üstünde duran kutular
    fn boxes(&self, w: f32, h: f32) -> Vec<(u8, R)> {
        let mut l = vec![];
        let grow = |r: R, d: f32| R::new(r.x - d, r.y - d, r.w + d * 2.0, r.h + d * 2.0);
        if let Some(m) = &self.menu { l.push((0, grow(menu_at(m, w, h), 9.0))) }
        if self.addr.is_some() && !self.sugg.is_empty() { l.push((1, grow(self.sugg_at(w), 1.0))) }
        if self.find.is_some() { l.push((2, grow(find_at(w), 1.0))) }
        if let Some(r) = self.card_at(w) { l.push((3, grow(r, 1.0))) }
        if let Some(r) = self.note_at() { l.push((4, grow(r, 1.0))) }
        let eng = self.webby();
        let mut y = h;
        if !self.asks.is_empty() {
            y = if eng { top_h() } else { h - 62.0 };
            l.push((if eng { 5 } else { 10 }, R::new(0.0, y - 1.0, w, 63.0)));
        } else if self.offers() {
            y -= 54.0;
            let r = self.pane(self.cur);
            l.push((11, R::new(r.x, y - 1.0, r.w, 55.0)));
        }
        if !eng && self.downs.iter().any(|d| d.end.is_none()) { l.push((12, R::new(w - 300.0, y - 52.0, 286.0, 40.0))) }
        l
    }
    /// Çizimden hemen önce: açılan, kapanan ya da yer değiştiren kutuların ve düğmelerin eski görüntüsü saklanır.
    /// `still`: pencerenin boyu aynı, sekmeler de kaymıyor
    pub(super) fn soften(&mut self, w: f32, h: f32, same: bool, still: bool) {
        let now = self.boxes(w, h);
        let k = self.k;
        let px = |r: &R| R::new(r.x * k, r.y * k, r.w * k, r.h * k);
        let was = std::mem::take(&mut self.fx.boxes);
        let over = self.hot.iter().rev().find(|q| q.0.has(self.mouse.0, self.mouse.1)).map(|q| R::new(q.0.x, q.0.y, q.0.w, q.0.h)).filter(|r| r.w <= WIDE.0 && r.h <= WIDE.1);
        let left = std::mem::replace(&mut self.fx.over, over.as_ref().map(|r| R::new(r.x, r.y, r.w, r.h)));
        let moved = std::mem::replace(&mut self.fx.mouse, self.mouse) != self.mouse;
        if !same || self.intro.is_some() || self.film().is_some() || !self.s.on("akis", true) {
            self.fx.veils.clear();
            self.fx.boxes = now;
            return;
        }
        let mut calm = true;
        for id in was.iter().chain(&now).map(|b| b.0).collect::<std::collections::BTreeSet<_>>() {
            let find = |l: &[(u8, R)]| l.iter().find(|b| b.0 == id).map(|b| px(&b.1));
            let d = RISE * k * if id >= 10 { -1.0 } else { 1.0 };
            let (r, len, rise) = match (find(&was), find(&now)) {
                (None, Some(r)) => (r, OPEN, Some((true, d))),
                (Some(r), None) => (r, SHUT, Some((false, d))),
                (Some(a), Some(b)) if !close(&a, &b) => (union(&a, &b), SHUT, None),
                _ => continue,
            };
            calm = false;
            self.fx.veil(&self.cv, r, len, rise);
        }
        self.fx.boxes = now;
        if calm && moved && still && !matches!((&left, &over), (Some(a), Some(b)) if close(a, b)) {
            // Bırakılan düğme hâlâ yerindeyse söner, yenisi belirir
            let left = left.filter(|r| self.hot.iter().any(|q| close(&q.0, r)));
            for r in left.into_iter().chain(over) { let r = px(&r); self.fx.veil(&self.cv, r, HOVER, None) }
        }
    }
    /// Noktaların akacağı şeridi bildirir; aynı `id` yenisiyle değişir
    pub(super) fn lane(&mut self, id: u64, r: R) {
        self.fx.lanes.retain(|l| l.id != id);
        if r.w < 30.0 || !self.s.on("akis", true) { return }
        let k = self.k;
        self.fx.lanes.push(Lane { id, r: R::new(r.x * k, r.y * k, r.w * k, r.h * k), k, c: red() });
    }
    /// Geçiş sürüyorsa sıradaki kareyi ister; ne zaman uyanılacağını verir
    pub(super) fn flow(&mut self) -> Option<Instant> {
        if self.fx.rests() { return None }
        // Sistem motorunun sayfası açıkken küçük pencere de yenilenir, noktalara daha az kare yeter
        let next = self.last + Duration::from_millis(if self.webby() && self.fx.veils.is_empty() { 33 } else { 15 });
        let now = Instant::now();
        if next <= now { self.fx.tick = true; self.redraw() }
        Some(next.max(now + Duration::from_millis(2)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn veil(rise: Option<(bool, f32)>, ago: f32) -> Veil {
        Veil { r: R::new(2.0, 2.0, 4.0, 6.0), was: vec![0x000000; 24], at: Some(Instant::now() - Duration::from_secs_f32(ago)), len: 1.0, rise }
    }

    #[test]
    fn blends_ends_exactly() {
        for (a, b) in [(0x123456, 0xfedcba), (0xffffff, 0), (0, 0xffffff)] { assert_eq!((mix(a, b, 0), mix(a, b, 256)), (a, b)) }
        assert_eq!(mix(0, 0xffffff, 128), 0x7f7f7f);
    }
    #[test]
    fn veil_stays_inside() {
        for rise in [None, Some((true, 9.0)), Some((true, -9.0)), Some((false, 9.0)), Some((false, -9.0))] {
            // Pencerenin bütünü ve yalnızca bir bölümü (küçük pencere)
            for (w, h, o) in [(10, 10, (0.0, 0.0)), (3, 3, (4.0, 5.0)), (3, 3, (0.0, 0.0)), (2, 2, (20.0, 20.0))] {
                let mut px = vec![0xffffff; w * h];
                veil(rise, 0.3).lay(&mut px, w, o);
                for (i, p) in px.iter().enumerate() {
                    let (x, y) = ((i % w) as f32 + o.0, (i / w) as f32 + o.1);
                    let inside = (2.0..6.0).contains(&x) && (2.0..8.0).contains(&y);
                    assert_eq!(*p != 0xffffff, inside, "{rise:?} {x} {y}");
                }
            }
        }
        // Süresi dolan geçiş görüntüyü olduğu gibi bırakır
        let mut px = vec![0xffffff; 100];
        veil(Some((true, 9.0)), 2.0).lay(&mut px, 10, (0.0, 0.0));
        assert!(px.iter().all(|p| *p == 0xffffff));
    }
    #[test]
    fn dots_run_to_the_right() {
        let l = Lane { id: 1, r: R::new(5.0, 4.0, 90.0, 8.0), k: 1.0, c: Rgba(255, 0, 0, 255) };
        let seen = |t: f32| {
            let mut px = vec![0u32; 100 * 16];
            l.lay(&mut px, 100, (0.0, 0.0), t);
            let mut n = vec![];
            for x in 0..100 { if (0..16).any(|y| px[y * 100 + x] >> 16 > 100) && n.last().is_none_or(|p| x - p > 8) { n.push(x) } }
            assert!(px.iter().enumerate().all(|(i, p)| *p == 0 || (5..95).contains(&(i % 100)) && (4..12).contains(&(i / 100))));
            n
        };
        let (a, b) = (seen(FLOW * 0.14), seen(FLOW * 0.18));
        assert!(a.len() == 3 && b.len() == 3 && b.iter().zip(&a).all(|(b, a)| b > a), "{a:?} {b:?}");
        // Şerit pencerenin dışında kalsa da taşmaz
        l.lay(&mut [0; 4], 2, (90.0, 5.0), 0.3);
    }
}
