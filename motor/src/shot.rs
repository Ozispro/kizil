// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ekrana hazır resim. Pikseller önçarpımlıdır; hangi satırın nereden nereye dolu olduğu ve bir önceki hâlinden farkı da
//! bilinir. Böylece boş yerler atlanır, dolu yerler kopyalanır, çizim alanının yalnızca değişen yeri yeniden çizilir.
use crate::paint::R;
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc};

/// Kırmızı, yeşil, mavi, saydamlık; renkler saydamlıkla çarpılmış
pub type Dot = [u8; 4];
/// Farklar bu kadar satırlık kuşaklar hâlinde toplanır
const BAND: usize = 32;

pub struct Shot {
    pub px: Vec<Dot>,
    w: usize,
    /// Satırın dolu aralığı ve orada hiç saydamlık olup olmadığı
    rows: Vec<(u32, u32, bool)>,
    id: u64,
    /// `hurt` hangi resme göre
    was: u64,
    hurt: Vec<[u32; 4]>,
    /// Öncekinden farklı satırlar
    fresh: Vec<bool>,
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

impl Shot {
    pub fn new(px: Vec<Dot>, w: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let rows = if w > 0 { px.chunks_exact(w).map(row).collect() } else { vec![] };
        Shot { px, w, rows, id: NEXT.fetch_add(1, Relaxed), was: 0, hurt: vec![], fresh: vec![] }
    }
    /// Çizim alanının yeni hâli. `old` ekrandaki, `spare` ondan önceki (artık kullanılmayan) hâli: yalnızca değişen satırlar yazılır
    pub fn next(src: &[Dot], w: usize, old: Option<&Shot>, spare: Option<Shot>) -> Self {
        let Some(old) = old.filter(|o| o.w == w && w > 0 && o.px.len() == src.len()) else { return Shot::new(src.to_vec(), w) };
        let mut s = match spare {
            Some(s) if old.was == s.id && s.px.len() == src.len() => {
                let id = Shot::new(vec![], 0).id;
                // Yedek bir adım geridedir: öncekinin değiştirdiği satırlar da yazılır
                let mut s = Shot { id, ..s };
                for (y, _) in old.fresh.iter().enumerate().filter(|f| *f.1) { s.px[y * w..(y + 1) * w].copy_from_slice(&old.px[y * w..(y + 1) * w]); s.rows[y] = old.rows[y] }
                s
            }
            _ => { let mut s = Shot::new(vec![], 0); (s.px, s.w, s.rows) = (old.px.clone(), w, old.rows.clone()); s }
        };
        let (mut hurt, mut fresh): (Vec<[u32; 4]>, Vec<bool>) = (vec![], vec![false; s.rows.len()]);
        for (y, (a, b)) in s.px.chunks_exact_mut(w).zip(src.chunks_exact(w)).enumerate() {
            if a == b { continue }
            fresh[y] = true;
            Self::mark(&mut hurt, y, a, b);
            a.copy_from_slice(b);
            s.rows[y] = row(b);
        }
        (s.was, s.hurt, s.fresh) = (old.id, hurt, fresh);
        s
    }
    /// Bütünü yeni gelen resmin öncekinden farkı
    pub fn since(mut self, old: &Shot) -> Self {
        if self.w == 0 || old.w != self.w || old.px.len() != self.px.len() { return self }
        let mut hurt = vec![];
        for (y, (a, b)) in old.px.chunks_exact(self.w).zip(self.px.chunks_exact(self.w)).enumerate() { if a != b { Self::mark(&mut hurt, y, a, b) } }
        (self.was, self.hurt) = (old.id, hurt);
        self
    }
    fn mark(hurt: &mut Vec<[u32; 4]>, y: usize, a: &[Dot], b: &[Dot]) {
        let x0 = a.iter().zip(b).position(|(a, b)| a != b).unwrap_or(0) as u32;
        let x1 = a.iter().zip(b).rposition(|(a, b)| a != b).unwrap_or(0) as u32 + 1;
        match hurt.last_mut() {
            Some(l) if l[1] as usize / BAND == y / BAND => { l[3] = y as u32 + 1; l[0] = l[0].min(x0); l[2] = l[2].max(x1) }
            _ => hurt.push([x0, y as u32, x1, y as u32 + 1]),
        }
    }
    /// `old` hâlinden farklı yerler, resmin kendi pikselleriyle. Bilinmiyorsa yok
    pub fn diff(&self, old: &Shot) -> Option<impl Iterator<Item = R> + '_> {
        (self.was == old.id).then(|| self.hurt.iter().map(|h| R::new(h[0] as f32, h[1] as f32, (h[2] - h[0]) as f32, (h[3] - h[1]) as f32)))
    }
    pub fn width(&self) -> usize { self.w }
    /// `y` satırının [x0, x1) aralığını `d`nin üstüne çizer; `d[0]` x0'a denk gelir
    pub fn lay(&self, y: usize, x0: usize, x1: usize, d: &mut [u32]) {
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
            let whole = Shot::new(src.clone(), w).since(&old);
            assert_eq!(whole.diff(&old).unwrap().collect::<Vec<_>>(), l);
            older = Some(std::mem::replace(&mut old, Arc::new(new)));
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
