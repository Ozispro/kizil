// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ağın bulduğu hareketi düzeltir: tek başına kalan yanlış hareketler görüntüyü büker. Önce her noktaya 3x3 komşusunun
//! ortancası konur, sonra 5x5 ağırlıklı ortalama alınır. Ölçüm: `egitim/README.md`.
//! Eşleri: `egitim/ag.py` ve `assets/akis.js`

/// Kenarları son noktayla uzatılmış satır: `p` noktalık pay
#[inline(always)]
fn pad(o: &mut [f32], d: &[[f32; 2]], p: usize) {
    let w = d.len();
    for (o, v) in o[p * 2..].chunks_exact_mut(2).zip(d) { o.copy_from_slice(v) }
    for i in 0..p { o[i * 2..][..2].copy_from_slice(&d[0]); o[(p + w + i) * 2..][..2].copy_from_slice(&d[w - 1]) }
}
/// Aynı anda ortancası bulunan sayı
const L: usize = 16;
#[inline(always)]
fn median(mut v: [[f32; L]; 9]) -> [f32; L] {
    for (a, b) in [(1, 2), (4, 5), (7, 8), (0, 1), (3, 4), (6, 7), (1, 2), (4, 5), (7, 8), (0, 3), (5, 8), (4, 7), (3, 6), (1, 4), (2, 5), (4, 7), (4, 2), (6, 4), (4, 2)] {
        let (x, y) = (v[a], v[b]);
        for i in 0..L { v[a][i] = if x[i] < y[i] { x[i] } else { y[i] } }
        for i in 0..L { v[b][i] = if x[i] < y[i] { y[i] } else { x[i] } }
    }
    v[4]
}
/// `w`: satırdaki nokta, `t`: ara bellek
#[inline(always)]
pub fn calm(flow: &mut [[f32; 2]], w: usize, t: &mut Vec<f32>) {
    let (h, n) = (flow.len() / w, 2 * w);
    let line = n + 4;
    // Ortanca; sonuç `t` içinde aralıksız durur
    t.clear();
    t.resize(n * h + line * 3, 0.0);
    let (out, rows) = t.split_at_mut(n * h);
    for (y, o) in out.chunks_exact_mut(n).enumerate() {
        for (k, r) in rows.chunks_exact_mut(line).enumerate() { let i = (y + k).saturating_sub(1).min(h - 1); pad(r, &flow[i * w..][..w], 1) }
        let (a, r) = rows.split_at(line);
        let (b, c) = r.split_at(line);
        for (k, o) in o.chunks_mut(L).enumerate() {
            let at = |r: &[f32], d: usize| { let i = k * L + d; let mut v = [0f32; L]; if let Some(r) = r.get(i..i + L) { v.copy_from_slice(r) } else { let r = &r[i..]; v[..r.len()].copy_from_slice(r) } v };
            let m = median([at(a, 0), at(a, 2), at(a, 4), at(b, 0), at(b, 2), at(b, 4), at(c, 0), at(c, 2), at(c, 4)]);
            o.copy_from_slice(&m[..o.len()]);
        }
    }
    // Ortalama: önce dikey, sonra yatay
    let mut mid = vec![[0f32; 2]; w];
    let mut r = vec![0f32; n + 8];
    for (y, o) in flow.chunks_exact_mut(w).enumerate() {
        let l: [&[f32]; 5] = std::array::from_fn(|k| &out[(y + k).saturating_sub(2).min(h - 1) * n..][..n]);
        for (i, m) in mid.as_flattened_mut().iter_mut().enumerate() { *m = (l[0][i] + l[4][i] + 2.0 * (l[1][i] + l[3][i]) + 3.0 * l[2][i]) / 9.0 }
        pad(&mut r, &mid, 2);
        for (i, o) in o.as_flattened_mut().iter_mut().enumerate() { *o = (r[i] + r[i + 8] + 2.0 * (r[i + 2] + r[i + 6]) + 3.0 * r[i + 4]) / 9.0 }
    }
}

/// Duran yazı, logo, şekil: kareleri olduğu yerde karıştırmak bulunan hareketten daha iyi tutuyorsa ya da orada iki kare
/// aynıysa hareket sıfırlanır. `a` ile `b` ağın baktığı kareler (en `2 * w`), hareketin her noktası onların 2x2 noktasıdır
#[inline(always)]
pub fn still(flow: &mut [[f32; 2]], w: usize, a: &[u8], b: &[u8], t: f32, work: &mut Vec<f32>) {
    let (h, side) = (flow.len() / w, w * 2);
    let most = [side as f32 - 1.001, (h * 2) as f32 - 1.001];
    let read = |d: &[u8], x: f32, y: f32| {
        let (x, y) = (x.max(0.0).min(most[0]), y.max(0.0).min(most[1]));
        let (i, j) = (x as usize, y as usize);
        let (u, v, k) = (x - i as f32, y - j as f32, j * side + i);
        let (p, q) = (&d[k..k + 2], &d[k + side..k + side + 2]);
        let (p, q) = (p[0] as f32 + (p[1] as f32 - p[0] as f32) * u, q[0] as f32 + (q[1] as f32 - q[0] as f32) * u);
        p + (q - p) * v
    };
    // Çevresi bir sıra uzatılmış iki resim: hareketle ve olduğu yerde kalan fark
    let line = w + 2;
    work.clear();
    work.resize(line * (h + 2) * 2, 0.0);
    let (moved, same) = work.split_at_mut(line * (h + 2));
    for y in 0..h {
        for x in 0..w {
            let v = flow[y * w + x];
            let k = y * 2 * side + x * 2;
            let d: u32 = [k, k + 1, k + side, k + side + 1].iter().map(|&k| a[k].abs_diff(b[k]) as u32).sum();
            let at = (y + 1) * line + x + 1;
            same[at] = d as f32 / 4.0;
            moved[at] = if v[0].abs() + v[1].abs() < 0.05 { same[at] } else {
                (0..4).map(|i| { let (px, py) = ((x * 2 + i % 2) as f32, (y * 2 + i / 2) as f32); (read(a, px - t * v[0], py - t * v[1]) - read(b, px + (1.0 - t) * v[0], py + (1.0 - t) * v[1])).abs() }).sum::<f32>() / 4.0
            };
        }
        for d in [&mut *moved, &mut *same] { let r = &mut d[(y + 1) * line..][..line]; r[0] = r[1]; r[w + 1] = r[w] }
    }
    for d in [&mut *moved, &mut *same] { d.copy_within(line..line * 2, 0); d.copy_within(h * line..(h + 1) * line, (h + 1) * line) }
    for y in 0..h { for x in 0..w {
        let sum = |d: &[f32]| { let mut s = 0.0; for r in 0..3 { let l = &d[(y + r) * line + x..][..3]; s += l[0] + l[1] + l[2] } s / 9.0 };
        let mut top = 0f32;
        for r in 0..3 { let l = &same[(y + r) * line + x..][..3]; top = top.max(l[0]).max(l[1]).max(l[2]) }
        let keep = (1.0 - ((sum(moved) - sum(same) - LEAD) / (2.0 * LEAD)).max(1.0 - (top - SAME).max(0.0) / SAME)).max(0.0).min(1.0);
        let v = &mut flow[y * w + x];
        *v = [v[0] * keep, v[1] * keep];
    } }
}
/// Olduğu yerde karıştırmanın üstün sayılması için gereken fark, iki karenin aynı sayıldığı fark (0-255)
const LEAD: f32 = 2.55;
pub const SAME: f32 = 2.0;

#[cfg(test)]
mod tests {
    /// Duran yazıya yanlış hareket verilirse silinir, gerçekten kayan doku hareketini korur
    #[test]
    fn keeps_still_things() {
        let (w, h) = (32, 24);
        let dots = |x: usize, y: usize| (x * 7919 + y * 104729).wrapping_mul(2654435761) as u32 >> 24;
        let pic = |shift: usize| -> Vec<u8> { (0..w * h * 4).map(|i| { let (x, y) = (i % (w * 2), i / (w * 2)); dots(if x < w { x } else { x + shift }, y) as u8 }).collect() };
        // Sol yarı durur, sağ yarı bir karede dört nokta sola kayar; hareket her yerde dört nokta sola denmiş
        let (a, b) = (pic(0), pic(4));
        let mut f = vec![[-4.0, 0.0]; w * h];
        super::still(&mut f, w, &a, &b, 0.5, &mut vec![]);
        for y in 2..h - 2 {
            for x in 2..w / 2 - 2 { assert_eq!(f[y * w + x], [0.0; 2], "{x} {y}") }
            for x in w / 2 + 3..w - 4 { assert_eq!(f[y * w + x], [-4.0, 0.0], "{x} {y}") }
        }
    }
    /// Tek başına kalan yanlış hareket silinir, düz ve eğimli hareket değişmez
    #[test]
    fn removes_outliers() {
        let w = 20;
        let real = |i: usize| [3.0 + (i % w) as f32 * 0.5, -2.0 + (i / w) as f32 * 0.25];
        let mut f: Vec<[f32; 2]> = (0..w * 12).map(real).collect();
        f[5 * w + 9] = [-40.0, 30.0];
        super::calm(&mut f, w, &mut vec![]);
        for y in 3..9 { for x in 3..w - 3 { let (v, r) = (f[y * w + x], real(y * w + x)); assert!((v[0] - r[0]).abs() < 0.12 && (v[1] - r[1]).abs() < 0.12, "{x} {y} {v:?} {r:?}") } }
    }
}
