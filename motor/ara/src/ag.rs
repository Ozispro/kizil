// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sinir ağının hesabı. Yalnızca 3x3 ve 1x1 evrişim vardır; kanallar yan yana durur, böylece sekizerli toplanır.
//! Aynı kod işlemcinin bildiği en geniş komutlarla ayrı ayrı derlenir (`crate::cpu`).

type Eight = [f32; 8];

/// Bir katmanın çıktısı: `c` kanallı `w`x`h` nokta, çevresinde bir noktalık sıfır pay
#[derive(Default)]
pub struct Map { pub w: usize, pub h: usize, pub c: usize, pub d: Vec<f32> }
impl Map {
    pub fn fit(&mut self, w: usize, h: usize, c: usize) {
        if (self.w, self.h, self.c) != (w, h, c) { (self.w, self.h, self.c) = (w, h, c); self.d.clear(); self.d.resize((w + 2) * (h + 2) * c, 0.0) }
    }
    #[inline(always)]
    pub fn at(&self, x: usize, y: usize) -> usize { ((y + 1) * (self.w + 2) + x + 1) * self.c }
    #[inline(always)]
    pub fn px(&self, x: usize, y: usize) -> &[f32] { &self.d[self.at(x, y)..][..self.c] }
    #[inline(always)]
    pub fn px_mut(&mut self, x: usize, y: usize) -> &mut [f32] { let i = self.at(x, y); &mut self.d[i..i + self.c] }
}

/// Evrişim katmanı. Ağırlıklar çıkış kanallarının sekizerli grupları için ardışık durur
pub struct Conv { pub side: usize, pub from: usize, pub to: usize, w: Vec<Eight>, bias: Vec<f32> }
impl Conv {
    /// `w`: [çıkış][giriş][satır][sütun]
    pub fn new(side: usize, from: usize, to: usize, w: &[f32], bias: &[f32]) -> Self {
        let (n, g) = (from * side * side, group(to));
        let mut l = vec![[0.0; 8]; n * to / 8];
        for (i, e) in l.iter_mut().enumerate() {
            // Sıra: grup, satır, sütun, giriş, grubun içindeki sekizli
            let (big, rest) = (i / (n * g), i % (n * g));
            let (k, r) = (rest / g, rest % g);
            let (y, x, c) = (k / (side * from), k / from % side, k % from);
            for (j, v) in e.iter_mut().enumerate() { *v = w[(((big * g + r) * 8 + j) * from + c) * side * side + y * side + x] }
        }
        Conv { side, from, to, w: l, bias: bias.to_vec() }
    }
    /// `add`: girişin kendisi de eklenir (kanal sayıları eşitse). `relu`: sonra eksi değerler sıfırlanır
    #[inline(always)]
    pub fn run<const FMA: bool, const WIDE: bool>(&self, a: &Map, o: &mut Map, relu: bool, add: bool) {
        assert!(a.c == self.from);
        o.fit(a.w, a.h, self.to);
        match (group(self.to), WIDE) {
            (4, true) => self.go::<FMA, 3, 4>(a, o, relu, add),
            (3, true) => self.go::<FMA, 4, 3>(a, o, relu, add),
            (2, true) => self.go::<FMA, 6, 2>(a, o, relu, add),
            (4, false) => self.go::<FMA, 1, 4>(a, o, relu, add),
            (3, false) => self.go::<FMA, 2, 3>(a, o, relu, add),
            (2, false) => self.go::<FMA, 3, 2>(a, o, relu, add),
            _ => self.go::<FMA, 4, 1>(a, o, relu, add),
        }
    }
    #[inline(always)]
    fn go<const FMA: bool, const P: usize, const R: usize>(&self, a: &Map, o: &mut Map, relu: bool, add: bool) {
        let n = self.from * self.side;
        let edge = self.side / 2;
        for y in 0..a.h {
            for (g, w) in self.w.chunks_exact(n * self.side * R).enumerate() {
                let mut x = 0;
                while x < a.w {
                    // Son grupta kalan noktalar tek tek
                    if x + P <= a.w { self.dots::<FMA, P, R>(a, o, x, y, g, w, n, edge, relu, add); x += P } else { self.dots::<FMA, 1, R>(a, o, x, y, g, w, n, edge, relu, add); x += 1 }
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn dots<const FMA: bool, const P: usize, const R: usize>(&self, a: &Map, o: &mut Map, x: usize, y: usize, g: usize, w: &[Eight], n: usize, edge: usize, relu: bool, add: bool) {
        let c = self.from;
        let i = ((y + 1 - edge) * (a.w + 2) + x + 1 - edge) * c;
        let sum = sums::<FMA, P, R>(&a.d[i..], (a.w + 2) * c, w, n, c);
        for (p, s) in sum.iter().enumerate() {
            let from = o.at(x + p, y) + g * R * 8;
            let at = a.at(x + p, y) + g * R * 8;
            for r in 0..R {
                let b = &self.bias[(g * R + r) * 8..][..8];
                let out = &mut o.d[from + r * 8..][..8];
                for j in 0..8 { out[j] = s[r][j] + b[j] }
                if add { for (v, e) in out.iter_mut().zip(&a.d[at + r * 8..][..8]) { *v += e } }
                if relu { for v in out.iter_mut() { *v = v.max(0.0) } }
            }
        }
    }
}
/// Bir turda birlikte hesaplanan sekizli sayısı
fn group(to: usize) -> usize { match to / 8 { n if n % 4 == 0 => 4, n if n % 3 == 0 => 3, n if n % 2 == 0 => 2, _ => 1 } }

/// `P` yan yana nokta için `R` sekizli çıkışın toplamı. `d`: ilk noktanın sol üst komşusu, `line`: satır boyu,
/// `n`: bir satırdan okunan değer, `c`: noktalar arası uzaklık
#[inline(always)]
fn sums<const FMA: bool, const P: usize, const R: usize>(d: &[f32], line: usize, w: &[Eight], n: usize, c: usize) -> [[Eight; R]; P] {
    let rows = w.len() / (n * R);
    assert!(w.len() == rows * n * R && d.len() >= (rows - 1) * line + n + (P - 1) * c);
    #[cfg(target_arch = "x86_64")]
    if FMA { return unsafe { wide::sums::<P, R>(d, line, w, rows, n, c) } }
    #[cfg(target_arch = "aarch64")]
    if FMA { return unsafe { neon::sums::<P, R>(d, line, w, rows, n, c) } }
    let mut s = [[[0.0f32; 8]; R]; P];
    for (row, w) in w.chunks_exact(n * R).enumerate() {
        let d = &d[row * line..][..n + (P - 1) * c];
        for (k, w) in w.chunks_exact(R).enumerate() {
            for (p, s) in s.iter_mut().enumerate() {
                let v = d[k + p * c];
                for (s, w) in s.iter_mut().zip(w) { for (s, w) in s.iter_mut().zip(w) { *s += v * w } }
            }
        }
    }
    s
}
/// Apple ve öteki 64 bitlik ARM işlemcileri: NEON hepsinde vardır
#[cfg(target_arch = "aarch64")]
mod neon {
    use super::Eight;
    use std::arch::aarch64::*;
    /// Boylar çağıranda denetlenir
    #[inline]
    #[target_feature(enable = "neon")]
    pub unsafe fn sums<const P: usize, const R: usize>(d: &[f32], line: usize, w: &[Eight], rows: usize, n: usize, c: usize) -> [[Eight; R]; P] {
        let mut s = [[[vdupq_n_f32(0.0); 2]; R]; P];
        let mut w = w.as_ptr() as *const f32;
        for row in 0..rows {
            let mut d = unsafe { d.as_ptr().add(row * line) };
            for _ in 0..n {
                for (p, s) in s.iter_mut().enumerate() {
                    let v = unsafe { *d.add(p * c) };
                    for (r, s) in s.iter_mut().enumerate() { for (i, s) in s.iter_mut().enumerate() { *s = vfmaq_n_f32(*s, unsafe { vld1q_f32(w.add(r * 8 + i * 4)) }, v) } }
                }
                unsafe { d = d.add(1); w = w.add(R * 8) }
            }
        }
        let mut o = [[[0.0; 8]; R]; P];
        for (o, s) in o.iter_mut().flatten().zip(s.iter().flatten()) { unsafe { vst1q_f32(o.as_mut_ptr(), s[0]); vst1q_f32(o.as_mut_ptr().add(4), s[1]) } }
        o
    }
}
#[cfg(target_arch = "x86_64")]
mod wide {
    use super::Eight;
    use std::arch::x86_64::*;
    /// Boylar çağıranda denetlenir
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn sums<const P: usize, const R: usize>(d: &[f32], line: usize, w: &[Eight], rows: usize, n: usize, c: usize) -> [[Eight; R]; P] {
        let mut s = [[_mm256_setzero_ps(); R]; P];
        let mut w = w.as_ptr() as *const f32;
        for row in 0..rows {
            let mut d = unsafe { d.as_ptr().add(row * line) };
            for _ in 0..n {
                for (p, s) in s.iter_mut().enumerate() {
                    let v = unsafe { _mm256_broadcast_ss(&*d.add(p * c)) };
                    for (r, s) in s.iter_mut().enumerate() { *s = _mm256_fmadd_ps(v, unsafe { _mm256_loadu_ps(w.add(r * 8)) }, *s) }
                }
                unsafe { d = d.add(1); w = w.add(R * 8) }
            }
        }
        let mut o = [[[0.0; 8]; R]; P];
        for (o, s) in o.iter_mut().flatten().zip(s.iter().flatten()) { unsafe { _mm256_storeu_ps(o.as_mut_ptr(), *s) } }
        o
    }
}
