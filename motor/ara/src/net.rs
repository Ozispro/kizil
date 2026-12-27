// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Görüntüyü iki kat büyütür: düz büyütmenin üstüne, ağın tahmin ettiği ayrıntıyı ekler. Yalnızca parlaklığa bakar;
//! göz renkteki ayrıntıyı ayırt etmez. Hesap 16 bitlik tam sayılarladır, ondalıklıdan birkaç kat hızlıdır.
//! Eğitimi: `egitim/net.py`
use crate::Read;

/// Eğitilmiş ağ
pub static SHARP: &[u8] = include_bytes!("../net.bin");
/// Kanal sayısı; ağın komşulara baktığı uzaklık
const C: usize = 8;
const EDGE: usize = 3;
/// Bir seferde hesaplanan bölge ve düz sayılma sınırı: gökyüzü, duvar gibi yerlerde eklenecek ayrıntı yoktur
const TILE: usize = 32;
/// Birlikte hesaplanan en geniş bölge: ara değerler işlemcinin yakın belleğinde kalır
const SPAN: usize = 4 * TILE;
/// Ağın çıkışından kullanılan: iki katına çıkan noktanın dört parçası
const OUT: usize = 4;
const ROWS: usize = 16;
const FLAT: u8 = 5;
/// Giriş ve ara değerlerin birimi (1,0 karşılığı). Çıkış 1/16 ton birimindedir: iki katı
const ONE: f32 = 2040.0;

struct Layer { side: usize, from: usize, /** satır başına giriş ikilisi */ pairs: usize, /** [satır][ikili][çıkış][iki giriş] */ w: Vec<[i16; 16]>, bias: [i32; C], shift: i32 }
impl Layer {
    fn read(r: &mut Read, gain: f32) -> Self {
        let (side, from, to) = (r.u16(), r.u16(), r.u16());
        assert!(to == C && matches!((side, from), (5, 1) | (3, 8) | (1, 8)));
        let w: Vec<f32> = (0..side * side * from * to).map(|_| r.half() * gain).collect();
        let b: Vec<f32> = (0..to).map(|_| r.half() * gain).collect();
        // Toplam hiçbir girişte 32 biti aşmasın
        let most = w.iter().fold(0f32, |a, v| a.max(v.abs()));
        let sum = w.chunks_exact(side * side * from).zip(&b).map(|(w, b)| w.iter().map(|v| v.abs()).sum::<f32>() + b.abs()).fold(0f32, f32::max);
        let shift = (0..=14).rev().find(|k| most * (1 << k) as f32 <= 32000.0 && sum * (1 << k) as f32 <= 60000.0).unwrap_or(0);
        let k = (1 << shift) as f32;
        let pairs = (side * from).div_ceil(2);
        let mut l = vec![[0i16; 16]; side * pairs];
        for y in 0..side { for i in 0..side * from { for o in 0..C {
            let (x, c) = (i / from, i % from);
            l[y * pairs + i / 2][o * 2 + i % 2] = (w[((o * from + c) * side + y) * side + x] * k).round() as i16;
        } } }
        Layer { side, from, pairs, w: l, bias: std::array::from_fn(|o| (b[o] * ONE * k).round() as i32 + (1 << shift >> 1)), shift }
    }
    /// `a`: `line` uzunluğunda satırlar, `o`: `w`x`h` nokta. Kenarlar girişte hazırdır
    fn run(&self, a: &[i16], line: usize, w: usize, h: usize, o: &mut [i16], relu: bool) {
        // Tek kanallı girişte ikilinin ikincisi satırın dışını okuyabilir, payı vardır
        assert!(a.len() >= (h + self.side - 1) * line && line >= (w - 1) * self.from + self.pairs * 2 && o.len() >= w * h * C);
        #[cfg(target_arch = "x86_64")]
        // Boylar yukarıda denetlendi; SSE2 her x86-64 işlemcide vardır
        unsafe {
            match (is_x86_feature_detected!("avx2"), self.side, self.from) {
                (true, 5, _) => wide::run::<5, 3, 1>(self, a, line, w, h, o, relu),
                (true, 3, _) => wide::run::<3, 12, 8>(self, a, line, w, h, o, relu),
                (true, ..) => wide::run::<1, 4, 8>(self, a, line, w, h, o, relu),
                (false, 5, _) => old::run::<5, 3, 1>(self, a, line, w, h, o, relu),
                (false, 3, _) => old::run::<3, 12, 8>(self, a, line, w, h, o, relu),
                (false, ..) => old::run::<1, 4, 8>(self, a, line, w, h, o, relu),
            }
        }
        #[cfg(target_arch = "aarch64")]
        // Boylar yukarıda denetlendi; NEON her 64 bitlik ARM işlemcide vardır
        unsafe {
            match self.side {
                5 => neon::run::<5, 3, 1>(self, a, line, w, h, o, relu),
                3 => neon::run::<3, 12, 8>(self, a, line, w, h, o, relu),
                _ => neon::run::<1, 4, 8>(self, a, line, w, h, o, relu),
            }
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        self.plain(a, line, w, h, o, relu);
    }
    #[cfg(any(test, not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
    fn plain(&self, a: &[i16], line: usize, w: usize, h: usize, o: &mut [i16], relu: bool) {
        for (i, o) in o.chunks_exact_mut(C).take(w * h).enumerate() {
            let (x, y) = (i % w, i / w);
            let mut s = self.bias;
            for (k, w) in self.w.iter().enumerate() {
                let d = &a[(y + k / self.pairs) * line + x * self.from + k % self.pairs * 2..][..2];
                for (s, w) in s.iter_mut().zip(w.chunks_exact(2)) { *s += d[0] as i32 * w[0] as i32 + d[1] as i32 * w[1] as i32 }
            }
            for (o, s) in o.iter_mut().zip(s) { *o = (s >> self.shift).clamp(if relu { 0 } else { -32768 }, 32767) as i16 }
        }
    }
}
/// Aşağıdaki `kernel` ile aynı döngü, ARM'ın NEON komutlarıyla
#[cfg(target_arch = "aarch64")]
mod neon {
    use super::{Layer, C};
    use std::arch::aarch64::*;
    /// Boylar `Layer::run` içinde denetlenir
    #[target_feature(enable = "neon")]
    pub unsafe fn run<const S: usize, const P: usize, const F: usize>(l: &Layer, a: &[i16], line: usize, w: usize, h: usize, o: &mut [i16], relu: bool) {
        assert!(l.w.len() == S * P);
        for y in 0..h {
            let mut x = 0;
            while x < w {
                let n = if w - x >= 4 { 4 } else { 1 };
                unsafe {
                    let (a, o) = (a.as_ptr().add(y * line + x * F), o.as_mut_ptr().add((y * w + x) * C));
                    if n == 4 { dots::<S, P, F, 4>(l, a, line, relu, o) } else { dots::<S, P, F, 1>(l, a, line, relu, o) }
                }
                x += n;
            }
        }
    }
    #[inline]
    #[target_feature(enable = "neon")]
    unsafe fn dots<const S: usize, const P: usize, const F: usize, const N: usize>(l: &Layer, a: *const i16, line: usize, relu: bool, o: *mut i16) {
        unsafe {
            let b = l.bias.as_ptr();
            let mut s = [[vld1q_s32(b), vld1q_s32(b.add(4))]; N];
            let mut k = l.w.as_ptr() as *const i16;
            for r in 0..S {
                let d = a.add(r * line);
                for p in 0..P {
                    // Ağırlıklar ikişer ikişer dizilidir: çiftlerin ilkleri ve ikincileri ayrılır
                    let q = vld2q_s16(k);
                    for (i, s) in s.iter_mut().enumerate() {
                        let d = two(d.add(i * F + p * 2));
                        s[0] = vmlal_lane_s16::<1>(vmlal_lane_s16::<0>(s[0], vget_low_s16(q.0), d), vget_low_s16(q.1), d);
                        s[1] = vmlal_high_lane_s16::<1>(vmlal_high_lane_s16::<0>(s[1], q.0, d), q.1, d);
                    }
                    k = k.add(C * 2);
                }
            }
            let (shift, low) = (vdupq_n_s32(-l.shift), vdupq_n_s16(if relu { 0 } else { i16::MIN }));
            for (i, s) in s.into_iter().enumerate() {
                let v = vqmovn_high_s32(vqmovn_s32(vshlq_s32(s[0], shift)), vshlq_s32(s[1], shift));
                vst1q_s16(o.add(i * C), vmaxq_s16(v, low));
            }
        }
    }
    /// Yan yana iki sayı, bütün şeritlere
    #[inline]
    #[target_feature(enable = "neon")]
    unsafe fn two(p: *const i16) -> int16x4_t { vreinterpret_s16_s32(vdup_n_s32(unsafe { (p as *const i32).read_unaligned() })) }
}
/// Aynı döngünün iki genişlikte hali. `S`: satır, `P`: satırdaki ikili, `F`: noktalar arası uzaklık
#[cfg(target_arch = "x86_64")]
macro_rules! kernel { ($name:ident, $feature:literal, $sums:expr, $load:expr, $add:expr, $pack:expr) => {
    mod $name {
        use super::{Layer, C};
        use std::arch::x86_64::*;
        /// Boylar `Layer::run` içinde denetlenir
        #[target_feature(enable = $feature)]
        pub unsafe fn run<const S: usize, const P: usize, const F: usize>(l: &Layer, a: &[i16], line: usize, w: usize, h: usize, o: &mut [i16], relu: bool) {
            assert!(l.w.len() == S * P);
            let low = if relu { _mm_setzero_si128() } else { _mm_set1_epi16(i16::MIN) };
            let shift = _mm_cvtsi32_si128(l.shift);
            for y in 0..h {
                // Dört nokta birlikte: toplamlar birbirini beklemez, ağırlıklar bir kez okunur
                let mut x = 0;
                while x < w {
                    let n = if w - x >= 4 { 4 } else { 1 };
                    unsafe {
                        if n == 4 { dots::<S, P, F, 4>(l, a.as_ptr().add(y * line + x * F), line, shift, low, o.as_mut_ptr().add((y * w + x) * C)) }
                        else { dots::<S, P, F, 1>(l, a.as_ptr().add(y * line + x * F), line, shift, low, o.as_mut_ptr().add((y * w + x) * C)) }
                    }
                    x += n;
                }
            }
        }
        #[inline]
        #[target_feature(enable = $feature)]
        unsafe fn dots<const S: usize, const P: usize, const F: usize, const N: usize>(l: &Layer, a: *const i16, line: usize, shift: __m128i, low: __m128i, o: *mut i16) {
            unsafe {
                let mut s = [$sums(l.bias.as_ptr()); N];
                let mut k = l.w.as_ptr();
                for r in 0..S {
                    let d = a.add(r * line);
                    for p in 0..P {
                        let q = $load(k);
                        for (i, s) in s.iter_mut().enumerate() { *s = $add(*s, (d.add(i * F) as *const i32).add(p).read_unaligned(), q) }
                        k = k.add(1);
                    }
                }
                for (i, s) in s.into_iter().enumerate() { _mm_storeu_si128(o.add(i * C) as *mut __m128i, _mm_max_epi16($pack(s, shift), low)) }
            }
        }
    }
} }
#[cfg(target_arch = "x86_64")]
kernel!(wide, "avx2",
    |b: *const i32| _mm256_loadu_si256(b as *const __m256i),
    |k: *const [i16; 16]| _mm256_loadu_si256(k as *const __m256i),
    |s, d: i32, k| _mm256_add_epi32(s, _mm256_madd_epi16(_mm256_set1_epi32(d), k)),
    |s, n| { let s = _mm256_sra_epi32(s, n); _mm_packs_epi32(_mm256_castsi256_si128(s), _mm256_extracti128_si256::<1>(s)) });
#[cfg(target_arch = "x86_64")]
kernel!(old, "sse2",
    |b: *const i32| (_mm_loadu_si128(b as *const __m128i), _mm_loadu_si128(b.add(4) as *const __m128i)),
    |k: *const [i16; 16]| (_mm_loadu_si128(k as *const __m128i), _mm_loadu_si128((k as *const __m128i).add(1))),
    |s: (__m128i, __m128i), d: i32, k: (__m128i, __m128i)| { let d = _mm_set1_epi32(d); (_mm_add_epi32(s.0, _mm_madd_epi16(d, k.0)), _mm_add_epi32(s.1, _mm_madd_epi16(d, k.1))) },
    |s: (__m128i, __m128i), n| _mm_packs_epi32(_mm_sra_epi32(s.0, n), _mm_sra_epi32(s.1, n)));

/// Bir iş parçacığının ara değerleri
#[derive(Default)]
struct Room { a: Vec<i16>, b: Vec<i16>, c: Vec<i16>, d: Vec<i16>, line: Vec<u16> }
pub struct Net { l: [Layer; 3], rooms: Vec<Room>, pub threads: usize }
impl Default for Net { fn default() -> Self { Self::new() } }
#[derive(Clone, Copy)]
struct Src<'a> { y: &'a [u8], w: usize, h: usize, s: usize }
impl Src<'_> { fn row(&self, i: isize) -> &[u8] { &self.y[i.clamp(0, self.h as isize - 1) as usize * self.s..][..self.w] } }

impl Net {
    pub fn new() -> Self { Self::with(SHARP) }
    pub fn with(net: &[u8]) -> Self {
        let mut r = Read(net);
        assert!(r.u16() == 3);
        Net { l: [Layer::read(&mut r, 1.0), Layer::read(&mut r, 1.0), Layer::read(&mut r, 2.0)], rooms: vec![], threads: 1 }
    }
    /// `y`: `w`x`h` parlaklık, satır boyu `s`. `out`: `2w`x`2h`, aralıksız
    pub fn make(&mut self, y: &[u8], w: usize, h: usize, s: usize, out: &mut Vec<u8>) {
        out.resize(w * h * 4, 0);
        if w == 0 || h == 0 { return }
        let k = self.threads.clamp(1, 4);
        self.rooms.resize_with(k, Room::default);
        let (l, src) = (&self.l, Src { y, w, h, s });
        // Şeritler iş bittikçe alınır: düz yerler çabuk biter
        let jobs = std::sync::Mutex::new(out.chunks_mut(ROWS * 4 * w).enumerate());
        let work = |r: &mut Room| loop {
            let Some((i, o)) = jobs.lock().unwrap_or_else(|e| e.into_inner()).next() else { return };
            strip(l, r, src, i * ROWS, o);
        };
        std::thread::scope(|t| {
            let (first, rest) = self.rooms.split_at_mut(1);
            for r in rest { let work = &work; t.spawn(move || work(r)); }
            work(&mut first[0]);
        });
    }
}
/// `at` satırından başlayan şerit
fn strip(l: &[Layer; 3], r: &mut Room, src: Src, at: usize, out: &mut [u8]) {
    let (w, n) = (src.w, out.len() / (4 * src.w));
    r.d.clear();
    r.d.resize(w * n * OUT, 0);
    // Ayrıntılı bölgelerin yan yana olanları birlikte hesaplanır
    let mut from = None;
    for x in (0..w + TILE).step_by(TILE) {
        let busy = x < w && {
            let (a, b) = (x.saturating_sub(2), (x + TILE + 2).min(w));
            let (mut lo, mut hi) = (255u8, 0u8);
            for i in 0..n + 4 { for v in &src.row((at + i) as isize - 2)[a..b] { lo = lo.min(*v); hi = hi.max(*v) } }
            hi - lo > FLAT
        };
        match (busy, from) { (true, None) => from = Some(x), (true, Some(a)) if x - a >= SPAN => { block(l, r, src, a, x, at, n); from = Some(x) } (false, Some(a)) => { block(l, r, src, a, x.min(w), at, n); from = None } _ => {} }
    }
    r.line.resize(w + 2, 0);
    for (i, o) in out.chunks_exact_mut(4 * w).enumerate() {
        let d = &r.d[i * w * OUT..][..w * OUT];
        let mid = src.row((at + i) as isize);
        for (k, o) in o.chunks_exact_mut(2 * w).enumerate() {
            let far = src.row((at + i) as isize + if k == 0 { -1 } else { 1 });
            for ((o, a), b) in r.line[1..=w].iter_mut().zip(mid).zip(far) { *o = *a as u16 * 3 + *b as u16 }
            (r.line[0], r.line[w + 1]) = (r.line[1], r.line[w]);
            for ((o, l), d) in o.chunks_exact_mut(2).zip(r.line.windows(3)).zip(d.chunks_exact(OUT)) {
                let m = l[1] as i32 * 3 + 8;
                o[0] = (m + l[0] as i32 + d[k * 2] as i32 >> 4).clamp(0, 255) as u8;
                o[1] = (m + l[2] as i32 + d[k * 2 + 1] as i32 >> 4).clamp(0, 255) as u8;
            }
        }
    }
}
/// Şeridin `x0`..`x1` arasındaki ayrıntısını `r.d` içine yazar
fn block(l: &[Layer; 3], r: &mut Room, src: Src, x0: usize, x1: usize, at: usize, n: usize) {
    let w = x1 - x0;
    let line = w + 2 * EDGE + 1;
    r.a.resize(line * (n + 2 * EDGE), 0);
    for (i, o) in r.a.chunks_exact_mut(line).take(n + 2 * EDGE).enumerate() {
        let d = src.row((at + i) as isize - EDGE as isize);
        let v = |v: u8| (v as i16 * 2 - 255) * 4;
        // Görüntünün kenarında son nokta yinelenir
        let (a, b) = (x0.saturating_sub(EDGE), (x1 + EDGE).min(src.w));
        let p = EDGE + a - x0;
        for (o, d) in o[p..].iter_mut().zip(&d[a..b]) { *o = v(*d) }
        o[..p].fill(v(d[0]));
        o[p + b - a..].fill(v(d[src.w - 1]));
    }
    let (bw, bh) = (w + 2, n + 2);
    r.b.resize(bw * bh * C, 0);
    r.c.resize(w * n * C, 0);
    l[0].run(&r.a, line, bw, bh, &mut r.b, true);
    l[1].run(&r.b, bw * C, w, n, &mut r.c, true);
    r.a.resize((w * n * C).max(r.a.len()), 0);
    l[2].run(&r.c, w * C, w, n, &mut r.a, false);
    for (o, i) in r.d.chunks_exact_mut(src.w * OUT).zip(r.a.chunks_exact(w * C)) { for (o, i) in o[x0 * OUT..x1 * OUT].chunks_exact_mut(OUT).zip(i.chunks_exact(C)) { o.copy_from_slice(&i[..OUT]) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn noise(n: usize) -> Vec<u8> { let mut s = 7u32; (0..n).map(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 24) as u8 }).collect() }
    /// Şeritlere ve iş parçacıklarına bölmek sonucu değiştirmez; düz yer düz kalır
    #[test]
    fn strips_agree() {
        let (w, h, s) = (67, 75, 70);
        let y = noise(s * h);
        let (mut a, mut b) = (vec![], vec![]);
        let mut n = Net::new();
        n.make(&y, w, h, s, &mut a);
        n.threads = 3;
        n.make(&y, w, h, s, &mut b);
        assert!(a == b && a.len() == w * h * 4);
        // Bir satır aşağıdan başlayınca şeritler başka yerden bölünür, görüntü aynı kalır
        n.make(&y[s..], w, h - 1, s, &mut b);
        assert!(a[2 * w * 10..2 * w * 140] == b[2 * w * 8..2 * w * 138]);
        n.make(&vec![120; w * h], w, h, w, &mut a);
        assert!(a.iter().all(|v| *v == 120));
    }
    /// Geniş komutlu hesaplar yalın olanla birebir aynıdır
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[test]
    fn kernels_agree() {
        let n = Net::new();
        for l in &n.l {
            let (w, h) = (13, 5);
            let line = (w + l.side) * l.from + 1;
            let a: Vec<i16> = noise(line * (h + l.side) * 2).chunks(2).map(|v| i16::from_le_bytes([v[0], v[1]]) / 8).collect();
            let mut o = [vec![0; w * h * C], vec![0; w * h * C]];
            l.plain(&a, line, w, h, &mut o[0], true);
            l.run(&a, line, w, h, &mut o[1], true);
            assert!(o[0] == o[1], "{}", l.side);
            #[cfg(target_arch = "x86_64")]
            unsafe { match l.side { 5 => old::run::<5, 3, 1>(l, &a, line, w, h, &mut o[1], true), 3 => old::run::<3, 12, 8>(l, &a, line, w, h, &mut o[1], true), _ => old::run::<1, 4, 8>(l, &a, line, w, h, &mut o[1], true) } }
            assert!(o[0] == o[1], "{}", l.side);
        }
    }
}
