// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ekrana hazır resim. Pikseller önçarpımlıdır; hangi satırın nereden nereye dolu olduğu ve bir önceki hâlinden farkı da
//! bilinir. Böylece boş yerler atlanır, dolu yerler kopyalanır, çizim alanının yalnızca değişen yeri yeniden çizilir.
use crate::paint::R;
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc};

/// Kırmızı, yeşil, mavi, saydamlık; renkler saydamlıkla çarpılmış
pub type Dot = [u8; 4];
/// Satır, değişen yerin başı ve sonu
pub type Line = (u32, u32, u32);
/// Büyütme bu kadar piksellik parçalarla yapılır
const WIDE: usize = 256;
/// Farklar bu kadar satırlık kuşaklar hâlinde toplanır
const BAND: usize = 32;

pub struct Shot {
    pub px: Vec<Dot>,
    w: usize,
    /// Ekrandaki eni ve boyu bunun iki katı: çizilirken yumuşatılarak büyütülür
    half: bool,
    /// Satırın dolu aralığı ve orada hiç saydamlık olup olmadığı
    rows: Vec<(u32, u32, bool)>,
    id: u64,
    /// `hurt` hangi resme göre
    was: u64,
    hurt: Vec<[u32; 4]>,
    /// Her satırın öncekinden farklı aralığı; boşsa satır aynı
    fresh: Vec<(u32, u32)>,
}

fn row(r: &[Dot]) -> (u32, u32, bool) {
    if r.iter().fold(255, |a, c| a & c[3]) == 255 { return (0, r.len() as u32, true) }
    let Some(a) = r.iter().position(|c| c[3] != 0) else { return (0, 0, false) };
    let b = r.iter().rposition(|c| c[3] != 0).unwrap_or(a) + 1;
    (a as u32, b as u32, r[a..b].iter().fold(255, |a, c| a & c[3]) == 255)
}
/// Düz rengi saydamlığıyla çarpar
pub fn premul(p: &mut [Dot]) {
    for c in p.iter_mut().filter(|c| c[3] != 255) {
        let a = c[3] as u32;
        for v in &mut c[..3] { *v = ((*v as u32 * a + 127) / 255) as u8 }
    }
}
/// Pencerenin pikseli (0x00RRGGBB) üstüne önçarpımlı renk
#[inline(always)]
pub fn over(d: u32, s: Dot) -> u32 {
    let k = 255 - s[3] as u32;
    let half = |v: u32| { let v = v * k + 0x80_0080; (v + (v >> 8 & 0xff_00ff)) >> 8 & 0xff_00ff };
    let (rb, g) = (half(d & 0xff_00ff), half(d >> 8 & 0xff) << 8);
    ((s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32).wrapping_add(rb | g & 0xff00) & 0xff_ffff
}

/// Son gönderilen resmin özeti. Resmin ikinci kopyası tutulmadan hangi satırın neresinin değiştiği bulunur
#[derive(Default)]
pub struct Sums(Vec<u64>, (usize, usize));
/// Özet, satırın bu kadar pikseline bir tanedir
const CELL: usize = 64;
fn sum(p: &[Dot]) -> u64 {
    // Dört ayrı toplam: işlemci hepsini birlikte yürütür
    let mut h = [0x9E37_79B9_7F4A_7C15u64, 0xC2B2_AE3D_27D4_EB4F, 0x1656_67B1_9E37_79F9, 0x27D4_EB2F_1656_67C5];
    let (l, rest) = p.as_flattened().as_chunks::<32>();
    for c in l { for (h, v) in h.iter_mut().zip(c.as_chunks::<8>().0) { *h = (*h ^ u64::from_le_bytes(*v)).wrapping_mul(0x9FB2_1C65_1E98_DF25).rotate_left(29) } }
    for c in rest { h[0] = (h[0] ^ *c as u64).wrapping_mul(0x9FB2_1C65_1E98_DF25).rotate_left(29) }
    let x = h.into_iter().fold(0, |a: u64, v| (a.rotate_left(17) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x ^ x >> 32
}
impl Sums {
    /// Bir önceki çağrıdan beri değişen yerler; o zamanki boyut başkaysa yok
    pub fn changes(&mut self, px: &[Dot], w: usize) -> Option<Vec<Line>> {
        let mut o = vec![];
        let same = std::mem::replace(&mut self.1, (px.len(), w)) == self.1;
        if w == 0 { return None }
        let n = w.div_ceil(CELL);
        self.0.resize(px.len() / w * n, 0);
        for (y, (r, old)) in px.chunks_exact(w).zip(self.0.chunks_exact_mut(n)).enumerate() {
            let mut at: Option<(usize, usize)> = None;
            for (x, (c, old)) in r.chunks(CELL).zip(old).enumerate() {
                let new = sum(c);
                if std::mem::replace(old, new) != new { at = Some((at.map_or(x, |a| a.0), x + 1)) }
            }
            if let Some((a, b)) = at { o.push((y as u32, (a * CELL) as u32, (b * CELL).min(w) as u32)) }
        }
        same.then_some(o)
    }
}

impl Shot {
    pub fn new(px: Vec<Dot>, w: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let rows = if w > 0 { px.chunks_exact(w).map(row).collect() } else { vec![] };
        Shot { px, w, half: false, rows, id: NEXT.fetch_add(1, Relaxed), was: 0, hurt: vec![], fresh: vec![] }
    }
    /// Çizim alanının yeni hâli. `old` ekrandaki, `spare` ondan önceki (artık kullanılmayan) hâli: yalnızca değişen satırlar yazılır
    pub fn next(src: &[Dot], w: usize, old: Option<&Shot>, spare: Option<Shot>) -> Self {
        let Some(old) = old.filter(|o| o.w == w && w > 0 && o.px.len() == src.len()) else { return Shot::new(src.to_vec(), w) };
        let mut s = match spare {
            Some(s) if old.was == s.id && s.px.len() == src.len() => {
                let id = Shot::new(vec![], 0).id;
                // Yedek bir adım geridedir: öncekinin değiştirdiği satırlar da yazılır
                let mut s = Shot { id, ..s };
                for (y, _) in old.fresh.iter().enumerate().filter(|f| f.1.0 < f.1.1) { s.px[y * w..(y + 1) * w].copy_from_slice(&old.px[y * w..(y + 1) * w]); s.rows[y] = old.rows[y] }
                s
            }
            _ => { let mut s = Shot::new(vec![], 0); (s.px, s.w, s.rows) = (old.px.clone(), w, old.rows.clone()); s }
        };
        let (mut hurt, mut fresh): (Vec<[u32; 4]>, Vec<(u32, u32)>) = (vec![], vec![(0, 0); s.rows.len()]);
        for (y, (a, b)) in s.px.chunks_exact_mut(w).zip(src.chunks_exact(w)).enumerate() {
            if a == b { continue }
            fresh[y] = (0, w as u32);
            Self::mark(&mut hurt, y, a, b);
            a.copy_from_slice(b);
            s.rows[y] = row(b);
        }
        (s.was, s.hurt, s.fresh) = (old.id, hurt, fresh);
        s
    }
    /// Yalnızca değişen yerleri gelen resim. `lines`: (satır, baş, son), yukarıdan aşağıya; pikselleri sırayla `fill` yazar
    pub fn patch(old: &Shot, spare: Option<Shot>, lines: &[Line], mut fill: impl FnMut(&mut [u8]) -> Option<()>) -> Option<Self> {
        let (w, h) = (old.w, old.rows.len());
        if !lines.iter().all(|l| l.1 < l.2 && l.2 as usize <= w && (l.0 as usize) < h) || !lines.windows(2).all(|l| l[0].0 < l[1].0) { return None }
        let id = Shot::new(vec![], 0).id;
        let mut s = match spare {
            Some(s) if old.was == s.id && s.px.len() == old.px.len() => {
                let mut s = Shot { id, ..s };
                let mut l = lines.iter().peekable();
                for (y, &(a, b)) in old.fresh.iter().enumerate().filter(|f| f.1.0 < f.1.1) {
                    while l.next_if(|l| (l.0 as usize) < y).is_some() {}
                    s.rows[y] = old.rows[y];
                    // Birazdan zaten yazılacak yer boşuna kopyalanmaz
                    if l.peek().is_some_and(|l| l.0 as usize == y && l.1 <= a && b <= l.2) { continue }
                    let at = y * w + a as usize..y * w + b as usize;
                    s.px[at.clone()].copy_from_slice(&old.px[at]);
                }
                s
            }
            _ => Shot { px: old.px.clone(), w, half: old.half, rows: old.rows.clone(), id, was: 0, hurt: vec![], fresh: vec![] },
        };
        let (mut hurt, mut fresh) = (vec![], vec![(0, 0); h]);
        for &(y, a, b) in lines {
            let r = &mut s.px[y as usize * w..][..w];
            let new = &mut r[a as usize..b as usize];
            fill(new.as_flattened_mut())?;
            // Saydam yeri olmayan satır, yeni parçası da öyleyse öyle kalır
            let full = s.rows[y as usize] == (0, w as u32, true) && new.iter().fold(255, |a, c| a & c[3]) == 255;
            if !full { s.rows[y as usize] = row(r) }
            fresh[y as usize] = (a, b);
            Self::widen(&mut hurt, y as usize, a, b);
        }
        (s.was, s.hurt, s.fresh) = (old.id, hurt, fresh);
        Some(s)
    }
    fn mark(hurt: &mut Vec<[u32; 4]>, y: usize, a: &[Dot], b: &[Dot]) {
        let x0 = a.iter().zip(b).position(|(a, b)| a != b).unwrap_or(0) as u32;
        let x1 = a.iter().zip(b).rposition(|(a, b)| a != b).unwrap_or(0) as u32 + 1;
        Self::widen(hurt, y, x0, x1);
    }
    fn widen(hurt: &mut Vec<[u32; 4]>, y: usize, x0: u32, x1: u32) {
        match hurt.last_mut() {
            Some(l) if l[1] as usize / BAND == y / BAND => { l[3] = y as u32 + 1; l[0] = l[0].min(x0); l[2] = l[2].max(x1) }
            _ => hurt.push([x0, y as u32, x1, y as u32 + 1]),
        }
    }
    pub fn half(mut self, on: bool) -> Self { self.half = on; self }
    /// `old` hâlinden farklı yerler, resmin kendi pikselleriyle. Bilinmiyorsa yok
    pub fn diff(&self, old: &Shot) -> Option<impl Iterator<Item = R> + '_> {
        // Büyütülen resimde her nokta komşularına da değer
        let e = if self.half { 1.0 } else { 0.0 };
        (self.was == old.id && self.half == old.half).then(|| self.hurt.iter().map(move |h| R::new(h[0] as f32 - e, h[1] as f32 - e, (h[2] - h[0]) as f32 + 2.0 * e, (h[3] - h[1]) as f32 + 2.0 * e)))
    }
    pub fn width(&self) -> usize { self.w }
    /// Ekrandaki eni
    pub fn wide(&self) -> usize { self.w * if self.half { 2 } else { 1 } }
    /// Ekrandaki `y` satırının [x0, x1) aralığı; `x1` ekrandaki eni aşmaz
    pub fn line<'a>(&'a self, y: usize, x0: usize, x1: usize, b: &'a mut Vec<Dot>) -> Option<&'a [Dot]> {
        if !self.half { return self.px.get(y * self.w + x0..y * self.w + x1) }
        if y / 2 >= self.rows.len() || x0 >= x1 || x1 > self.w * 2 { return None }
        b.clear();
        for x in (x0..x1).step_by(WIDE) { let mut t = [0; WIDE]; let n = WIDE.min(x1 - x); self.grow(y, x, &mut t[..n]); b.extend(t[..n].iter().map(|c| c.to_le_bytes())) }
        Some(b)
    }
    /// Yarı boydaki resmin ekrandaki `y` satırından bir parça: her nokta en yakın dört noktanın karışımıdır
    fn grow(&self, y: usize, x0: usize, out: &mut [u32]) {
        let (w, h) = (self.w, self.rows.len());
        // Dörtte üçü yakın, dörtte biri uzak noktadan
        let mix = |a: u32, b: u32| { let g = |s: u32| ((a >> s & 0xff_00ff) * 3 + (b >> s & 0xff_00ff) + 0x2_0002) >> 2 & 0xff_00ff; g(0) | g(8) << 8 };
        let next = |i: usize, most: usize| if i % 2 == 1 { (i / 2 + 1).min(most - 1) } else { (i / 2).saturating_sub(1) };
        // Yatayda iki yandan birer komşu daha gerekir
        let lo = (x0 / 2).saturating_sub(1);
        let hi = ((x0 + out.len()).div_ceil(2) + 1).min(w);
        let (a, b) = (&self.px[y / 2 * w..][lo..hi], &self.px[next(y, h) * w..][lo..hi]);
        let mut t = [0u32; WIDE / 2 + 6];
        for ((t, a), b) in t[1..].iter_mut().zip(a).zip(b) { *t = mix(u32::from_le_bytes(*a), u32::from_le_bytes(*b)) }
        // Kenarda komşunun yerini noktanın kendisi alır
        t[0] = t[1];
        t[hi - lo + 1] = t[hi - lo];
        let at = |x: usize| x / 2 + 1 - lo;
        let mut x = x0;
        let mut out = out;
        if x % 2 == 1 { let i = at(x); out[0] = mix(t[i], t[i + 1]); out = &mut out[1..]; x += 1 }
        let i = at(x);
        let n = out.len() / 2;
        let (two, rest) = out.as_chunks_mut::<2>();
        for ((o, l), r) in two.iter_mut().zip(t[i - 1..].windows(2)).zip(&t[i + 1..]) { *o = [mix(l[1], l[0]), mix(l[1], *r)] }
        if let [o] = rest { *o = mix(t[i + n], t[i + n - 1]) }
    }
    /// `y` satırının [x0, x1) aralığını `d`nin üstüne çizer; `d[0]` x0'a denk gelir
    pub fn lay(&self, y: usize, x0: usize, x1: usize, d: &mut [u32]) {
        if self.half {
            let h = self.rows.len();
            let (a, b) = (y / 2, if y % 2 == 1 { (y / 2 + 1).min(h.max(1) - 1) } else { (y / 2).saturating_sub(1) });
            let (Some(&p), Some(&q)) = (self.rows.get(a), self.rows.get(b)) else { return };
            if p.0 >= p.1 && q.0 >= q.1 { return }
            // Boş satırın aralığı ötekini genişletmez; komşu payı iki yandan birer noktadır
            let (lo, hi) = if p.0 >= p.1 { (q.0, q.1) } else if q.0 >= q.1 { (p.0, p.1) } else { (p.0.min(q.0), p.1.max(q.1)) };
            let (s, e) = (x0.max((lo as usize * 2).saturating_sub(1)), x1.min(hi as usize * 2 + 1).min(self.w * 2));
            let full = (0, self.w as u32, true);
            let solid = p == full && q == full;
            for x in (s..e).step_by(WIDE) {
                let mut t = [0u32; WIDE];
                let t = &mut t[..WIDE.min(e - x)];
                self.grow(y, x, t);
                let d = &mut d[x - x0..][..t.len()];
                if solid { for (d, c) in d.iter_mut().zip(t) { *d = c.swap_bytes() >> 8 } } else { for (d, c) in d.iter_mut().zip(t) { *d = over(*d, c.to_le_bytes()) } }
            }
            return
        }
        let Some(&(a, b, solid)) = self.rows.get(y) else { return };
        let (a, b) = (x0.max(a as usize), x1.min(b as usize));
        if a >= b { return }
        let s = &self.px[y * self.w..][a..b];
        let d = &mut d[a - x0..b - x0];
        if solid { for (d, c) in d.iter_mut().zip(s) { *d = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32 } } else { for (d, c) in d.iter_mut().zip(s) { *d = over(*d, *c) } }
    }
}
/// Kullanılmayan eski hâl geri alınabiliyorsa verir
pub fn back(s: Option<Arc<Shot>>) -> Option<Shot> { s.and_then(|s| Arc::try_unwrap(s).ok()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn follows_changes() {
        let (w, h) = (90, 70);
        let mut src = vec![[0u8; 4]; w * h];
        let mut old = Arc::new(Shot::new(src.clone(), w));
        let mut older: Option<Arc<Shot>> = None;
        let (mut sums, mut far, mut farther) = (Sums::default(), Arc::new(Shot::new(src.clone(), w)), None);
        assert!(sums.changes(&src, w).is_none());
        for bad in [(70, 0, 1), (0, 0, 91), (0, 5, 5)] { assert!(Shot::patch(&far, None, &[bad], |_| Some(())).is_none()) }
        assert!(Shot::patch(&far, None, &[(3, 0, 1), (3, 1, 2)], |_| Some(())).is_none());
        for i in 0..40usize {
            // Her adımda bir nokta konur, bazılarında öncekiler silinir
            if i % 7 == 6 { src.fill([0; 4]) }
            let p = (i * 37 % h) * w + i * 53 % w;
            src[p] = [i as u8, 0, 9, 200];
            let new = Shot::next(&src, w, Some(&old), back(older.take()));
            assert!(new.px == src, "adım {i}");
            assert!(new.rows == Shot::new(src.clone(), w).rows, "adım {i}");
            let l: Vec<R> = new.diff(&old).unwrap().collect();
            for (j, (a, b)) in old.px.iter().zip(&src).enumerate() { if a != b { assert!(l.iter().any(|r| r.has((j % w) as f32, (j / w) as f32)), "adım {i}") } }
            // Yalnızca değişen yerleri gönderilen resim de aynı sonuca varır
            let lines = sums.changes(&src, w).unwrap();
            let mut l = lines.iter().flat_map(|l| src[l.0 as usize * w..][l.1 as usize..l.2 as usize].as_flattened().iter().copied());
            let p = Shot::patch(&far, back(farther.take()), &lines, |b| { b.iter_mut().for_each(|b| *b = l.next().unwrap()); Some(()) }).unwrap();
            assert!(p.px == src && p.rows == new.rows, "adım {i}");
            let l: Vec<R> = p.diff(&far).unwrap().collect();
            for (j, (a, b)) in far.px.iter().zip(&src).enumerate() { if a != b { assert!(l.iter().any(|r| r.has((j % w) as f32, (j / w) as f32)), "adım {i}") } }
            farther = Some(std::mem::replace(&mut far, Arc::new(p)));
            older = Some(std::mem::replace(&mut old, Arc::new(new)));
        }
        // Yarı boydaki resim: parça parça çizilen satır, tek seferde çizilenle ve tanımla aynıdır
        let half = Shot::new((0..35 * 300).map(|i| [(i * 7 % 251) as u8, (i * 13 % 241) as u8, (i % 256) as u8, 255]).collect(), 300).half(true);
        for y in [0, 1, 33, 69] {
            let mut all = vec![0u32; 600];
            half.lay(y, 0, 600, &mut all);
            for (a, b) in [(0, 1), (1, 2), (5, 262), (299, 600), (599, 600), (0, 257)] {
                let mut part = vec![0u32; b - a];
                half.lay(y, a, b, &mut part);
                assert!(part[..] == all[a..b], "{y} {a} {b}");
                let mut l = vec![];
                assert!(half.line(y, a, b, &mut l).unwrap().iter().zip(&part).all(|(c, p)| over(0, *c) == *p));
            }
            let far = |i: usize, m: usize| if i % 2 == 1 { (i / 2 + 1).min(m - 1) } else { (i / 2).saturating_sub(1) };
            for x in 0..600 {
                let q = |x: usize, c: usize| (half.px[y / 2 * 300 + x][c] as u32 * 3 + half.px[far(y, 35) * 300 + x][c] as u32 + 2) / 4;
                let c = (q(x / 2, 0) * 3 + q(far(x, 300), 0) + 2) / 4;
                assert_eq!(all[x] >> 16, c, "{x} {y}");
            }
        }
        let mut d = vec![0xffffffu32 & 0x102030; w];
        let mut p = vec![[10, 20, 30, 128], [0; 4], [1, 2, 3, 255]];
        premul(&mut p);
        Shot::new(p, 3).lay(0, 0, 3, &mut d[..3]);
        assert_eq!(d[1..3], [0x102030, 0x010203]);
        for (v, want) in [(d[0] >> 16 & 255, (10 * 128 + 16 * 127) / 255), (d[0] & 255, (30 * 128 + 48 * 127) / 255)] { assert!(v.abs_diff(want) <= 1) }
        for a in 0..=255u8 { for v in [0u32, 1, 127, 254, 255] { let c = over(v * 0x10101, [0, 0, 0, a]); assert!((c & 255).abs_diff((v * (255 - a as u32) + 127) / 255) <= 1 && c == (c & 255) * 0x10101) } }
    }
}
