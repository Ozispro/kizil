// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kareleri ağın bulduğu harekete göre kaydırıp karıştırır. Hareket ve pay seyrek noktalardadır, arası düz çizgiyle doldurulur.
use crate::Pic;

pub struct Field<'a> { pub flow: &'a [[f32; 2]], pub mask: &'a [f32], /** ağın baktığı resmin eni */ pub w: usize, /** küçültme katı */ pub n: usize, pub t: f32 }

/// `src`: seyrek noktalar, her biri `n` çıkış noktasına karşılık gelir ve onların ortasındadır
#[inline(always)]
fn spread(src: &[f32], n: usize, out: &mut [f32]) {
    // Sık görülen boylar kendi uzunluklarıyla derlenir, döngüleri açılır
    match n { 2 => step::<2>(src, out), 3 => step::<3>(src, out), 4 => step::<4>(src, out), 6 => step::<6>(src, out), 8 => step::<8>(src, out), 12 => step::<12>(src, out), 16 => step::<16>(src, out), _ => slow(src, n, out) }
}
#[inline(always)]
fn step<const N: usize>(src: &[f32], out: &mut [f32]) {
    let half = N / 2;
    let start = if N % 2 == 0 { 0.5 } else { 0.0 };
    let k: [f32; N] = std::array::from_fn(|j| (j as f32 + start) / N as f32);
    if out.len() < half + N || src.len() < 2 { return slow(src, N, out) }
    let (first, rest) = out.split_at_mut(half);
    first.fill(src[0]);
    let mut l = rest.chunks_exact_mut(N);
    let mut n = 0;
    for (o, p) in (&mut l).zip(src.windows(2)) {
        let o: &mut [f32; N] = o.try_into().unwrap_or_else(|_| unreachable!());
        let d = p[1] - p[0];
        for (o, k) in o.iter_mut().zip(&k) { *o = p[0] + d * k }
        n += 1;
    }
    // Son yarım aralık düzdür
    if n * N < rest.len() { let a = src[n]; let d = src[(n + 1).min(src.len() - 1)] - a; for (j, o) in rest[n * N..].iter_mut().enumerate() { *o = a + d * k[j % N] * (j < N) as u8 as f32 } }
}
#[inline(always)]
fn slow(src: &[f32], n: usize, out: &mut [f32]) {
    let last = src.len() - 1;
    for (x, o) in out.iter_mut().enumerate() {
        let p = ((x as f32 + 0.5) / n as f32 - 0.5).clamp(0.0, last as f32);
        let (i, f) = (p as usize, p.fract());
        *o = src[i] + (src[(i + 1).min(last)] - src[i]) * f;
    }
}

struct Line { x: Vec<f32>, y: Vec<f32>, m: Vec<f32>, t: Vec<f32> }

impl Field<'_> {
    /// `from`: ilk satır çifti. `out`: parlaklık ve iki renk düzleminin o bölümü
    pub fn rows(&self, a: &Pic, b: &Pic, from: usize, out: [&mut [u8]; 3]) { crate::cpu(#[inline(always)] |c| self.go(a, b, from, out, c == crate::Cpu::Best)) }
    #[inline(always)]
    fn go(&self, a: &Pic, b: &Pic, from: usize, out: [&mut [u8]; 3], best: bool) {
        let [oy, ou, ov] = out;
        let (w, cw, ch) = (a.w, a.w.div_ceil(2), a.h.div_ceil(2));
        let mut l = Line { x: vec![0.0; w], y: vec![0.0; w], m: vec![0.0; w], t: vec![] };
        let mut half = [vec![0.0; cw], vec![0.0; cw], vec![0.0; cw]];
        for (i, o) in oy.chunks_exact_mut(w).enumerate() {
            let y = from * 2 + i;
            self.line(y, &mut l);
            mix::<true>(a.y, b.y, a.sy, w, a.h, y, self.t, [&l.x, &l.y, &l.m], o, best);
            if i % 2 == 0 {
                for (h, s) in half.iter_mut().zip([&l.x, &l.y, &l.m]) { for (h, s) in h.iter_mut().zip(s.chunks(2)) { *h = s[0] } }
                for v in half[..2].iter_mut().flat_map(|h| h.iter_mut()) { *v *= 0.5 }
                let [x, y, m] = &half;
                for (pa, pb, o) in [(a.u, b.u, &mut *ou), (a.v, b.v, &mut *ov)] { mix::<false>(pa, pb, a.suv, cw, ch, from + i / 2, self.t, [x, y, m], &mut o[i / 2 * cw..][..cw], best) }
            }
        }
    }
    /// Satırdaki her noktanın hareketi (tam boyda nokta) ve ikinci karenin payı
    #[inline(always)]
    fn line(&self, y: usize, l: &mut Line) {
        let fw = self.w / 2;
        let k = self.n as f32;
        let (fh, mh) = (self.flow.len() / fw, self.mask.len() / self.w);
        let at = |n: usize, h: usize| { let p = ((y as f32 + 0.5) / n as f32 - 0.5).clamp(0.0, (h - 1) as f32); (p as usize, (p as usize + 1).min(h - 1), p.fract()) };
        let (i, j, f) = at(self.n * 2, fh);
        let (r0, r1) = (&self.flow[i * fw..][..fw], &self.flow[j * fw..][..fw]);
        for c in 0..2 {
            l.t.clear();
            l.t.extend(r0.iter().zip(r1).map(|(a, b)| (a[c] + (b[c] - a[c]) * f) * k));
            spread(&l.t, self.n * 2, if c == 0 { &mut l.x } else { &mut l.y });
        }
        let (i, j, f) = at(self.n, mh);
        l.t.clear();
        l.t.extend(self.mask[i * self.w..][..self.w].iter().zip(&self.mask[j * self.w..][..self.w]).map(|(a, b)| a + (b - a) * f));
        if self.n == 1 { let n = l.m.len(); l.m.copy_from_slice(&l.t[..n]) } else { spread(&l.t, self.n, &mut l.m) }
    }
}

/// İki noktanın arasındaki değer dört komşudan bulunur (kübik); iki komşunun ortalaması görüntüyü bulandırır.
/// 1/64'lük her yer için dört ağırlık, toplamları 64
const CUBIC: [[i8; 4]; 64] = {
    let mut o = [[0i8; 4]; 64];
    let mut i = 0;
    while i < 64 {
        // Ağırlıklar -0.75 katsayılı kübik eğriden, 64'ün küpüyle tam sayı olarak
        let (u, n) = (i as i64, 64i64);
        let near = 5 * (n - u) * (n - u) * (n - u) - 9 * (n - u) * (n - u) * n + 4 * n * n * n;
        let v = n + u;
        let z = n + n - u;
        let out = [-3 * v * v * v + 15 * v * v * n - 24 * v * n * n + 12 * n * n * n, -3 * z * z * z + 15 * z * z * n - 24 * z * n * n + 12 * n * n * n];
        // Hepsi 4 * 64² ile bölünür, en yakına yuvarlanır
        let d = 4 * n * n;
        let (a, c, e) = ((out[0] - d / 2) / d, (near + d / 2) / d, (out[1] - d / 2) / d);
        o[i] = [a as i8, (64 - a - c - e) as i8, c as i8, e as i8];
        i += 1;
    }
    o
};
/// Bir satır: iki kare de hareket yolundaki yerlerinden okunur, paya göre karıştırılır. `FINE`: kübik okuma
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn mix<const FINE: bool>(a: &[u8], b: &[u8], s: usize, w: usize, h: usize, y: usize, t: f32, f: [&[f32]; 3], out: &mut [u8], best: bool) {
    let mut x = 0;
    #[cfg(target_arch = "x86_64")]
    if best && a.len() >= s * (h - 1) + w && b.len() >= s * (h - 1) + w && s <= 1 << 15 && h <= 1 << 15 { x = unsafe { wide::mix::<FINE>(a, b, s, w, h, y, t, f, out) } }
    let _ = best;
    let [vx, vy, m] = f;
    let near = (w as f32 - 1.0, h as f32 - 1.0);
    let read = |d: &[u8], px: f32, py: f32| {
        let (px, py) = ((px.clamp(0.0, near.0) * 64.0 + 0.5) as usize, (py.clamp(0.0, near.1) * 64.0 + 0.5) as usize);
        let (i, j, u, v) = (px >> 6, py >> 6, (px & 63) as u32, (py & 63) as u32);
        let (i1, j1) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
        if FINE && i > 0 && j > 0 && i + 2 < w && j + 2 < h {
            let (kx, ky) = (&CUBIC[u as usize], &CUBIC[v as usize]);
            return (0..4).map(|r| { let l = &d[(j + r - 1) * s + i - 1..][..4]; (0..4).map(|c| l[c] as i32 * kx[c] as i32).sum::<i32>() * ky[r] as i32 }).sum()
        }
        let g = |i: usize, j: usize| d[j * s + i] as i32;
        let (u, v) = (u as i32, v as i32);
        (g(i, j) * (64 - u) + g(i1, j) * u) * (64 - v) + (g(i, j1) * (64 - u) + g(i1, j1) * u) * v
    };
    while x < w {
        let (fx, fy) = (x as f32, y as f32);
        let k = (m[x] * 256.0 + 0.5) as i32;
        let (p, q) = (read(a, fx - t * vx[x], fy - t * vy[x]), read(b, fx + (1.0 - t) * vx[x], fy + (1.0 - t) * vy[x]));
        out[x] = ((p * (256 - k) + q * k + (1 << 19)) >> 20).clamp(0, 255) as u8;
        x += 1;
    }
}

#[cfg(target_arch = "x86_64")]
mod wide {
    use super::CUBIC;
    use std::arch::x86_64::*;
    /// Dört noktanın hareketi en çok bu kadar ayrıysa (nokta) ortalaması kullanılır; okuma yeri en çok bunun yarısı kadar kayar
    const FLAT: f32 = 0.5;
    /// Yan yana sekiz nokta, dörderli iki takım; her takımın kendi yeri var (`px`, `py`: takımların ilk noktası). Resmin
    /// kenarına değiyorsa yok. Sonuç `read` ile aynı ölçektedir (64 x 64)
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn row8(d: &[u8], s: usize, w: usize, h: usize, px: [f32; 2], py: [f32; 2]) -> Option<__m256i> {
        if !(px[0] >= 0.0 && py[0] >= 0.0 && px[1] >= 0.0 && py[1] >= 0.0) { return None }
        let four = |px: f32, py: f32| {
            let (px, py) = ((px * 64.0 + 0.5) as usize, (py * 64.0 + 0.5) as usize);
            let (i, j, u, v) = (px >> 6, py >> 6, (px & 63) as i16, (py & 63) as i32);
            if i + 5 > w || j + 2 > h { return None }
            let l = &d[j * s + i..][..s + 5];
            let get = |k: usize| { let b: [u8; 4] = l[k..k + 4].try_into().unwrap_or_default(); _mm_cvtsi32_si128(i32::from_le_bytes(b)) };
            let k = _mm_set1_epi16(u << 8 | (64 - u));
            let (r0, r1) = (_mm_maddubs_epi16(_mm_unpacklo_epi8(get(0), get(1)), k), _mm_maddubs_epi16(_mm_unpacklo_epi8(get(s), get(s + 1)), k));
            Some(_mm_madd_epi16(_mm_unpacklo_epi16(r0, r1), _mm_set1_epi32(v << 16 | (64 - v))))
        };
        Some(_mm256_set_m128i(four(px[1], py[1])?, four(px[0], py[0])?))
    }
    /// Dört satırın dörder komşusundan kübik değer; ölçek `row8` ile aynı. `kx`, `ky`: nokta başına dört ağırlık
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn cubic(l: [__m256i; 4], kx: __m256i, ky: __m256i) -> __m256i {
        let one = _mm256_set1_epi16(1);
        let row = |p: __m256i| _mm256_madd_epi16(_mm256_maddubs_epi16(p, kx), one);
        let ky = [_mm256_srai_epi32::<24>(_mm256_slli_epi32::<24>(ky)), _mm256_srai_epi32::<24>(_mm256_slli_epi32::<16>(ky)), _mm256_srai_epi32::<24>(_mm256_slli_epi32::<8>(ky)), _mm256_srai_epi32::<24>(ky)];
        let [a, b, c, d] = std::array::from_fn(|i| _mm256_mullo_epi32(row(l[i]), ky[i]));
        _mm256_add_epi32(_mm256_add_epi32(a, b), _mm256_add_epi32(c, d))
    }
    /// `row8`in kübik hali
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn cubic8(d: &[u8], s: usize, w: usize, h: usize, px: [f32; 2], py: [f32; 2]) -> Option<__m256i> {
        if !(px[0] >= 1.0 && py[0] >= 1.0 && px[1] >= 1.0 && py[1] >= 1.0) { return None }
        let fix = |p: f32| _mm_cvtss_si32(_mm_set_ss(p * 64.0)) as usize;
        let ((x0, y0), (x1, y1)) = ((fix(px[0]), fix(py[0])), (fix(px[1]), fix(py[1])));
        if (x0.max(x1) >> 6) + 16 > w || (y0.max(y1) >> 6) + 3 > h { return None }
        let at = |x: usize, y: usize| &d[((y >> 6) - 1) * s + (x >> 6) - 1..][..3 * s + 16];
        let (l0, l1) = (at(x0, y0), at(x1, y1));
        let (kx0, kx1, ky0, ky1) = (&WIDE.0[x0 & 63], &WIDE.0[x1 & 63], &WIDE.1[y0 & 63], &WIDE.1[y1 & 63]);
        // Dilimler satır başına en az 16 bayttır, tablonun her yarısı da 16 bayttır
        let get = |r: usize| unsafe { _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_loadl_epi64(l0.as_ptr().add(r * s) as *const __m128i)), _mm_loadl_epi64(l1.as_ptr().add(r * s) as *const __m128i)) };
        let k = |a: &[[u8; 16]; 2], b: &[[u8; 16]; 2], c: usize| unsafe { _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_loadu_si128(a[c].as_ptr() as *const __m128i)), _mm_loadu_si128(b[c].as_ptr() as *const __m128i)) };
        // Önce dört satır dikey toplanır (yedi sütun, 16 bit), sonra komşu sütunlar
        let v = _mm256_add_epi16(_mm256_maddubs_epi16(_mm256_unpacklo_epi8(get(0), get(1)), k(ky0, ky1, 0)), _mm256_maddubs_epi16(_mm256_unpacklo_epi8(get(2), get(3)), k(ky0, ky1, 1)));
        let (one, two) = (_mm256_broadcastsi128_si256(_mm_setr_epi8(0, 1, 2, 3, 2, 3, 4, 5, 4, 5, 6, 7, 6, 7, 8, 9)), _mm256_broadcastsi128_si256(_mm_setr_epi8(4, 5, 6, 7, 6, 7, 8, 9, 8, 9, 10, 11, 10, 11, 12, 13)));
        Some(_mm256_add_epi32(_mm256_madd_epi16(_mm256_shuffle_epi8(v, one), k(kx0, kx1, 0)), _mm256_madd_epi16(_mm256_shuffle_epi8(v, two), k(kx0, kx1, 1))))
    }
    /// `CUBIC`in yan yana çoğaltılmış hali: önce 16 bitlik (yatay), sonra 8 bitlik (dikey) çiftler; her birinde ilk ve son iki ağırlık
    static WIDE: ([[[u8; 16]; 2]; 64], [[[u8; 16]; 2]; 64]) = {
        let mut o = ([[[0; 16]; 2]; 64], [[[0; 16]; 2]; 64]);
        let mut i = 0;
        while i < 128 * 16 {
            let (v, half, b) = (i / 32, i / 16 % 2, i % 16);
            let k = (CUBIC[v][half * 2 + b / 2 % 2] as i16).to_le_bytes();
            o.0[v][half][b] = k[b % 2];
            o.1[v][half][b] = CUBIC[v][half * 2 + b % 2] as u8;
            i += 1;
        }
        o
    };
    /// Sekiz ayrı yerden dörder bayt. Bunun tek komutu (gather), güvenlik yaması almış Intel işlemcilerde kat kat yavaştır
    /// Çağıran: `d + i * N`den başlayan dört bayt okunabilir
    #[inline]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn pick<const N: usize>(d: *const u8, i: __m256i) -> __m256i {
        let mut l = [0i32; 8];
        unsafe {
            _mm256_storeu_si256(l.as_mut_ptr() as *mut __m256i, i);
            let g = |k: usize| (d.add(l[k] as usize * N) as *const i32).read_unaligned();
            let four = |k: usize| _mm_unpacklo_epi64(_mm_insert_epi32::<1>(_mm_cvtsi32_si128(g(k)), g(k + 1)), _mm_insert_epi32::<1>(_mm_cvtsi32_si128(g(k + 2)), g(k + 3)));
            _mm256_set_m128i(four(4), four(0))
        }
    }
    /// `mix`in sekizerli hali; işlediği nokta sayısını döndürür. Çağıran: düzlemler en az `s * (h - 1) + w` bayt
    #[allow(clippy::too_many_arguments)]
    #[target_feature(enable = "avx2,fma")]
    pub unsafe fn mix<const FINE: bool>(a: &[u8], b: &[u8], s: usize, w: usize, h: usize, y: usize, t: f32, f: [&[f32]; 3], out: &mut [u8]) -> usize {
        let [vx, vy, m] = f;
        assert!(vx.len() >= w && vy.len() >= w && m.len() >= w && out.len() >= w);
        // Komut dört bayt okur: düzlemin son satırlarında taşmasın diye son okuma yeri sınırlanır
        let room = |d: &[u8]| _mm256_set1_epi32(d.len() as i32 - 4);
        let (ra, rb) = (room(a), room(b));
        let one = _mm256_set1_ps(1.0);
        let step = _mm256_setr_ps(0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0);
        let (ex, ey) = (_mm256_set1_ps(w as f32 - 1.0), _mm256_set1_ps(h as f32 - 1.0));
        let zero = _mm256_setzero_ps();
        let (s64, half) = (_mm256_set1_ps(64.0), _mm256_set1_ps(0.5));
        let stride = _mm256_set1_epi32(s as i32);
        let (wi, hi) = (_mm256_set1_epi32(w as i32 - 2), _mm256_set1_epi32(h as i32 - 2));
        let read = |d: &[u8], room: __m256i, px: __m256, py: __m256| -> __m256i {
            let fix = |p: __m256, most: __m256| _mm256_cvttps_epi32(_mm256_fmadd_ps(_mm256_min_ps(_mm256_max_ps(p, zero), most), s64, half));
            let (px, py) = (fix(px, ex), fix(py, ey));
            // Son sütun ve satırda bir geriden okunur, pay 64 olur
            let ix = _mm256_min_epi32(_mm256_srli_epi32::<6>(px), wi);
            let iy = _mm256_min_epi32(_mm256_srli_epi32::<6>(py), hi);
            let u = _mm256_sub_epi32(px, _mm256_slli_epi32::<6>(ix));
            let v = _mm256_sub_epi32(py, _mm256_slli_epi32::<6>(iy));
            let at = _mm256_add_epi32(_mm256_mullo_epi32(iy, stride), ix);
            if FINE {
                // Dört komşusu da resmin içinde olan noktalar; değilse aşağıdaki ikili okuma
                let (lo, hx, hy) = (_mm256_set1_epi32(63), _mm256_set1_epi32((w as i32 - 2) << 6), _mm256_set1_epi32((h as i32 - 2) << 6));
                let ok = _mm256_and_si256(_mm256_and_si256(_mm256_cmpgt_epi32(px, lo), _mm256_cmpgt_epi32(py, lo)), _mm256_and_si256(_mm256_cmpgt_epi32(hx, px), _mm256_cmpgt_epi32(hy, py)));
                if _mm256_movemask_epi8(ok) == -1 {
                    let first = _mm256_sub_epi32(at, _mm256_set1_epi32(s as i32 + 1));
                    let get = |r: i32| unsafe { pick::<1>(d.as_ptr(), _mm256_add_epi32(first, _mm256_set1_epi32(s as i32 * r))) };
                    let k = |v: __m256i| unsafe { pick::<4>(CUBIC.as_ptr() as *const u8, _mm256_and_si256(v, lo)) };
                    return cubic([get(0), get(1), get(2), get(3)], k(px), k(py))
                }
            }
            let two = |at: __m256i| {
                // Taşan okuma geriden yapılır, baytlar yerine kaydırılır
                let ok = _mm256_min_epi32(at, room);
                let g = unsafe { pick::<1>(d.as_ptr(), ok) };
                _mm256_and_si256(_mm256_srlv_epi32(g, _mm256_slli_epi32::<3>(_mm256_sub_epi32(at, ok))), _mm256_set1_epi32(0xffff))
            };
            let k = _mm256_or_si256(_mm256_sub_epi32(_mm256_set1_epi32(64), u), _mm256_slli_epi32::<8>(u));
            let (r0, r1) = (_mm256_maddubs_epi16(two(at), k), _mm256_maddubs_epi16(two(_mm256_add_epi32(at, stride)), k));
            let q = _mm256_or_si256(_mm256_sub_epi32(_mm256_set1_epi32(64), v), _mm256_slli_epi32::<16>(v));
            _mm256_madd_epi16(_mm256_or_si256(r0, _mm256_slli_epi32::<16>(r1)), q)
        };
        let (ta, tb) = (_mm256_set1_ps(-t), _mm256_sub_ps(one, _mm256_set1_ps(t)));
        let row = _mm256_set1_ps(y as f32);
        let (sign, calm) = (_mm256_castsi256_ps(_mm256_set1_epi32(0x7fff_ffff)), _mm256_set1_ps(0.06));
        let mut x = 0;
        while x + 8 <= w {
            let (fx, fy, k) = unsafe { (_mm256_loadu_ps(vx.as_ptr().add(x)), _mm256_loadu_ps(vy.as_ptr().add(x)), _mm256_loadu_ps(m.as_ptr().add(x))) };
            let k = _mm256_cvttps_epi32(_mm256_fmadd_ps(k, _mm256_set1_ps(256.0), half));
            // Duran yerler (ders videolarının çoğu) kaydırılmadan karıştırılır
            let still = _mm256_cmp_ps::<_CMP_LT_OQ>(_mm256_and_ps(_mm256_or_ps(_mm256_and_ps(fx, sign), _mm256_and_ps(fy, sign)), sign), calm);
            let v = if _mm256_movemask_ps(still) == 255 {
                let get = |d: &[u8]| { let i = y * s + x; let l: [u8; 8] = d[i..i + 8].try_into().unwrap_or_default(); _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(i64::from_le_bytes(l))) };
                let (p, q) = (get(a), get(b));
                _mm256_srli_epi32::<8>(_mm256_add_epi32(_mm256_add_epi32(_mm256_mullo_epi32(p, _mm256_sub_epi32(_mm256_set1_epi32(256), k)), _mm256_mullo_epi32(q, k)), _mm256_set1_epi32(128)))
            } else {
            let gx = _mm256_add_ps(_mm256_set1_ps(x as f32), step);
            // Hareketin neredeyse aynı olduğu dört nokta tek seferde okunur
            let (x0, x3, x4, x7) = (vx[x], vx[x + 3], vx[x + 4], vx[x + 7]);
            let (y0, y3, y4, y7) = (vy[x], vy[x + 3], vy[x + 4], vy[x + 7]);
            let flat = (x0 - x3).abs().max((x4 - x7).abs()).max((y0 - y3).abs()).max((y4 - y7).abs()) < FLAT;
            let (mx, my) = ([(x0 + x3) * 0.5, (x4 + x7) * 0.5], [(y0 + y3) * 0.5, (y4 + y7) * 0.5]);
            let get = |d: &[u8], room: __m256i, k: f32, kv: __m256| {
                if flat {
                    let (px, py) = ([x as f32 + k * mx[0], x as f32 + 4.0 + k * mx[1]], [y as f32 + k * my[0], y as f32 + k * my[1]]);
                    if let Some(v) = if FINE { cubic8(d, s, w, h, px, py) } else { row8(d, s, w, h, px, py) } { return v }
                }
                read(d, room, _mm256_fmadd_ps(kv, fx, gx), _mm256_fmadd_ps(kv, fy, row))
            };
            let (p, q) = (get(a, ra, -t, ta), get(b, rb, 1.0 - t, tb));
            let v = _mm256_add_epi32(_mm256_mullo_epi32(p, _mm256_sub_epi32(_mm256_set1_epi32(256), k)), _mm256_mullo_epi32(q, k));
            _mm256_min_epi32(_mm256_max_epi32(_mm256_srai_epi32::<20>(_mm256_add_epi32(v, _mm256_set1_epi32(1 << 19))), _mm256_setzero_si256()), _mm256_set1_epi32(255))
            };
            let v = _mm256_shuffle_epi8(v, _mm256_setr_epi8(0, 4, 8, 12, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 0, 4, 8, 12, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1));
            let (lo, hi) = (_mm_cvtsi128_si32(_mm256_castsi256_si128(v)), _mm_cvtsi128_si32(_mm256_extracti128_si256::<1>(v)));
            out[x..x + 4].copy_from_slice(&lo.to_le_bytes());
            out[x + 4..x + 8].copy_from_slice(&hi.to_le_bytes());
            x += 8;
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Ağırlıkların toplamı 64'tür ve eğri bakışımlıdır; sekizerli yol tek tek okumayla aynı sonucu verir
    #[test]
    fn reads_agree() {
        for (i, k) in CUBIC.iter().enumerate() { assert_eq!(k.iter().map(|&v| v as i32).sum::<i32>(), 64, "{i} {k:?}"); if i > 0 { let r = CUBIC[64 - i]; for c in 0..4 { assert!((k[c] - r[3 - c]).abs() <= 1, "{i} {k:?} {r:?}") } } }
        let (w, h) = (96, 40);
        let pic = |z: u32| -> Vec<u8> { (0..(w * h) as u32).map(|i| (i.wrapping_mul(2654435761).wrapping_add(z) >> 24) as u8).collect() };
        let (a, b) = (pic(1), pic(77));
        for y in 0..h { for near in [0.0, 3.0] {
            let vx: Vec<f32> = (0..w).map(|x| 5.3 + near * (x % 5) as f32).collect();
            let vy: Vec<f32> = (0..w).map(|x| -3.6 + near * (x % 3) as f32).collect();
            let m: Vec<f32> = (0..w).map(|x| (x % 9) as f32 / 8.0).collect();
            let run = |best| { let mut o = vec![0; w]; mix::<true>(&a, &b, w, w, h, y, 0.5, [&vx, &vy, &m], &mut o, best); o };
            let (p, q) = (run(false), run(crate::kind() == crate::Cpu::Best));
            // Kenarda sekizi birden ikili okunur
            if (6..h - 6).contains(&y) { for x in 16..w - 24 { assert!(p[x].abs_diff(q[x]) <= 14, "{x} {y} {} {}", p[x], q[x]) } }
        } }
    }
    #[test]
    fn spreads_evenly() {
        let src: Vec<f32> = (0..9).map(|i| ((i * 37) % 11) as f32).collect();
        for n in 1..=17 { for len in [1, 5, n * 8, n * 9 - 1, n * 9] {
            let (mut a, mut b) = (vec![0.0; len], vec![0.0; len]);
            spread(&src, n, &mut a);
            slow(&src, n, &mut b);
            for (x, (a, b)) in a.iter().zip(&b).enumerate() { assert!((a - b).abs() < 1e-3, "{n} {len} {x}: {a} {b}") }
        } }
    }
}
