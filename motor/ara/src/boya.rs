// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Satırı yatayda istenen boya getirir. Oynayan videonun her karesinin her satırında çalışır.

/// Çıkıştaki her nokta için soldaki komşunun yeri ve iki komşunun payları (toplam 256; sağdaki üst 16 bitte)
#[derive(Default)]
pub struct Cols { at: Vec<i32>, k: Vec<i32>, /** her sekiz noktanın komşu çiftlerinin, ilkinin yerine göre sırası */ near: Vec<[u8; 16]>, from: usize }
impl Cols {
    /// `from` noktalık satırdan `to` noktalık satıra
    pub fn new(from: usize, to: usize) -> Self {
        let k = from as f32 / to as f32;
        let (at, k) = (0..to).map(|x| { let p = ((x as f32 + 0.5) * k - 0.5).clamp(0.0, from.saturating_sub(1) as f32); let f = (p.fract() * 256.0) as i32; (p as i32, f << 16 | (256 - f)) }).unzip::<i32, i32, Vec<_>, Vec<_>>();
        let near = at.chunks_exact(8).map(|l| std::array::from_fn(|b| (l[b / 2] - l[0]) as u8 + b as u8 % 2)).collect();
        Cols { at, k, near, from }
    }
    pub fn is_empty(&self) -> bool { self.at.is_empty() }
    pub fn run(&self, line: &[u8], out: &mut [u8]) {
        assert!(line.len() == self.from && out.len() == self.at.len());
        let mut x = 0;
        #[cfg(target_arch = "x86_64")]
        if crate::kind() == crate::Cpu::Best { x = unsafe { wide(line, self, out) } }
        let last = self.from - 1;
        while x < out.len() {
            let (i, k) = (self.at[x] as usize, self.k[x] as u32);
            out[x] = ((line[i] as u32 * (k & 0xffff) + line[(i + 1).min(last)] as u32 * (k >> 16)) >> 8) as u8;
            x += 1;
        }
    }
}
/// Sekizerli hali, işlediği nokta sayısını döndürür. Toplu okuma komutu (gather) kullanılmaz: güvenlik yaması almış Intel
/// işlemcilerde çok yavaştır. Çağıran: `line` ile `out` tablonun boylarındadır
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn wide(line: &[u8], c: &Cols, out: &mut [u8]) -> usize {
    use std::arch::x86_64::*;
    let mut x = 0;
    for near in &c.near {
        // Sekiz noktanın komşuları 16 bayta sığmıyorsa ya da satır bitiyorsa kalanı çağıran yapar
        let i = c.at[x] as usize;
        if near[15] > 15 || i + 16 > line.len() { break }
        let v = unsafe {
            let l = _mm_shuffle_epi8(_mm_loadu_si128(line.as_ptr().add(i) as *const __m128i), _mm_loadu_si128(near.as_ptr() as *const __m128i));
            _mm256_srli_epi32::<8>(_mm256_madd_epi16(_mm256_cvtepu8_epi16(l), _mm256_loadu_si256(c.k.as_ptr().add(x) as *const __m256i)))
        };
        let v = _mm_packus_epi32(_mm256_castsi256_si128(v), _mm256_extracti128_si256::<1>(v));
        out[x..x + 8].copy_from_slice(&_mm_cvtsi128_si64(_mm_packus_epi16(v, v)).to_le_bytes());
        x += 8;
    }
    x
}
/// İki satırın karışımı; `f`: ikincinin payı (0-255)
pub fn blend(a: &[u8], b: &[u8], f: u16, out: &mut [u8]) {
    crate::cpu(#[inline(always)] |_| for ((o, a), b) in out.iter_mut().zip(a).zip(b) { *o = ((*a as u16 * (256 - f) + *b as u16 * f) >> 8) as u8 })
}
/// Bir satırı 0x00RRGGBB yapar. `hd`: BT.709, değilse BT.601
pub fn rgb(y: &[u8], u: &[u8], v: &[u8], hd: bool, out: &mut [u32]) {
    assert!(y.len() == out.len() && u.len() == out.len() && v.len() == out.len());
    let k = if hd { [115i16, 14, 34, 135] } else { [102, 25, 52, 129] };
    let mut x = 0;
    #[cfg(target_arch = "x86_64")]
    if crate::kind() == crate::Cpu::Best { x = unsafe { wide_rgb(y, u, v, k, out) } }
    let [rv, gu, gv, bu] = k;
    while x < out.len() {
        let (y, u, v) = ((y[x] as i16 - 16) * 75 + 32, u[x] as i16 - 128, v[x] as i16 - 128);
        let f = |c: i16| (c >> 6).clamp(0, 255) as u32;
        out[x] = f(y.saturating_add(rv * v)) << 16 | f(y.saturating_sub(gu * u).saturating_sub(gv * v)) << 8 | f(y.saturating_add(bu * u));
        x += 1;
    }
}
/// On altışarlı hali, işlediği nokta sayısını döndürür. Çağıran: dört dizi eşit boydadır
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn wide_rgb(y: &[u8], u: &[u8], v: &[u8], k: [i16; 4], out: &mut [u32]) -> usize {
    use std::arch::x86_64::*;
    let [rv, gu, gv, bu] = k.map(|k| _mm256_set1_epi16(k));
    let mut x = 0;
    while x + 16 <= out.len() {
        let get = |d: &[u8], less: i16| unsafe { _mm256_sub_epi16(_mm256_cvtepu8_epi16(_mm_loadu_si128(d.as_ptr().add(x) as *const __m128i)), _mm256_set1_epi16(less)) };
        let (y, u, v) = (_mm256_add_epi16(_mm256_mullo_epi16(get(y, 16), _mm256_set1_epi16(75)), _mm256_set1_epi16(32)), get(u, 128), get(v, 128));
        let r = _mm256_srai_epi16::<6>(_mm256_adds_epi16(y, _mm256_mullo_epi16(rv, v)));
        let g = _mm256_srai_epi16::<6>(_mm256_subs_epi16(_mm256_subs_epi16(y, _mm256_mullo_epi16(gu, u)), _mm256_mullo_epi16(gv, v)));
        let b = _mm256_srai_epi16::<6>(_mm256_adds_epi16(y, _mm256_mullo_epi16(bu, u)));
        // 0-255'e kırpılıp mavi, yeşil, kırmızı, sıfır diye dizilir
        let (bg, r0) = (_mm256_packus_epi16(b, g), _mm256_packus_epi16(r, _mm256_setzero_si256()));
        let bg = _mm256_unpacklo_epi8(bg, _mm256_unpackhi_epi64(bg, bg));
        let r0 = _mm256_unpacklo_epi8(r0, _mm256_setzero_si256());
        let (lo, hi) = (_mm256_unpacklo_epi16(bg, r0), _mm256_unpackhi_epi16(bg, r0));
        unsafe {
            _mm256_storeu_si256(out.as_mut_ptr().add(x) as *mut __m256i, _mm256_permute2x128_si256::<0x20>(lo, hi));
            _mm256_storeu_si256(out.as_mut_ptr().add(x + 8) as *mut __m256i, _mm256_permute2x128_si256::<0x31>(lo, hi));
        }
        x += 16;
    }
    x
}

#[cfg(test)]
mod tests {
    /// On altışarlı renk çevirme tek tek hesapla aynıdır
    #[test]
    fn colours_agree() {
        let n = 256 * 16 + 5;
        let d = |k: u32| -> Vec<u8> { (0..n as u32).map(|i| (i.wrapping_mul(k) >> 11) as u8).collect() };
        let (y, u, v) = (d(2654435761), d(1103515245), d(22695477));
        for hd in [false, true] {
            let mut a = vec![0; n];
            super::rgb(&y, &u, &v, hd, &mut a);
            for x in 0..n { let mut o = [0]; super::rgb(&y[x..=x], &u[x..=x], &v[x..=x], hd, &mut o); assert_eq!(a[x], o[0], "{x}") }
        }
        let mut o = [0];
        super::rgb(&[235], &[128], &[128], true, &mut o);
        assert_eq!(o[0], 0xffffff);
    }
    /// Sekizerli yol tek tek hesapla aynı sonucu verir, satırın sonu da doğrudur
    #[test]
    fn stretches() {
        for (from, to) in [(1, 9), (5, 40), (640, 1920), (1280, 1920), (960, 1919), (1920, 1300)] {
            let line: Vec<u8> = (0..from as u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
            let mut o = vec![0; to];
            super::Cols::new(from, to).run(&line, &mut o);
            for (x, o) in o.iter().enumerate() {
                let p = ((x as f32 + 0.5) * (from as f32 / to as f32) - 0.5).clamp(0.0, (from - 1) as f32);
                let (i, f) = (p as usize, (p.fract() * 256.0) as u32);
                assert_eq!(*o as u32, (line[i] as u32 * (256 - f) + line[(i + 1).min(from - 1)] as u32 * f) >> 8, "{from} {to} {x}");
            }
        }
    }
}
