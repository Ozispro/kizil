// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Geliştirme: ham yuv420p kareleri okur, aralarına üretilenleri koyar, süreleri yazar.
//! ffmpeg -i film.mp4 -f rawvideo -pix_fmt yuv420p - | ciftle EN BOY [KAT] [İŞ PARÇACIĞI] [AĞ DOSYASI] > cikti.yuv
use ara::{Ara, Pic};
use std::io::{Read, Write};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, d: usize| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h, k) = (n(1, 0), n(2, 0), n(3, 2));
    let mut g = match a.get(5) { Some(p) => Ara::with(&std::fs::read(p).expect("ağ okunamadı")), None => Ara::new() };
    (g.threads, g.light, g.many) = (n(4, 1), std::env::var_os("HAFIF").is_some(), k > 2 && std::env::var_os("TEK").is_none());
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    let size = w * h + 2 * cw * ch;
    let pic = |d: &'_ [u8]| -> Pic<'static> { let d: &'static [u8] = unsafe { std::mem::transmute(d) }; Pic { w, h, y: &d[..w * h], u: &d[w * h..][..cw * ch], v: &d[w * h + cw * ch..], sy: w, suv: cw } };
    let (mut i, mut o) = (std::io::stdin().lock(), std::io::stdout().lock());
    let (mut old, mut new) = (vec![], vec![0u8; size]);
    let mut out = [vec![], vec![], vec![]];
    let (mut id, mut times, mut cuts) = (0u64, vec![], 0);
    while i.read_exact(&mut new).is_ok() {
        id += 1;
        if !old.is_empty() {
            for j in 1..k {
                let t = std::time::Instant::now();
                let [y, u, v] = &mut out;
                let ok = g.make(&pic(&old), &pic(&new), [id - 1, id], j as f32 / k as f32, [y, u, v]);
                times.push(t.elapsed().as_secs_f64() * 1e3);
                if ok { for p in &out { o.write_all(p).unwrap() } } else { cuts += 1; o.write_all(if j * 2 < k { &old } else { &new }).unwrap() }
            }
        }
        o.write_all(&new).unwrap();
        std::mem::swap(&mut old, &mut new);
        new.resize(size, 0);
    }
    times.sort_by(f64::total_cmp);
    if let Some(m) = times.get(times.len() / 2) { eprintln!("{} ara kare, ortanca {m:.2} ms, en uzun {:.2} ms, {cuts} kesme", times.len(), times.last().unwrap()) }
}
