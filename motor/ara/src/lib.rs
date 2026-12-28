// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! İki video karesinin arasına yeni kare üretir.
//!
//! Ağ, karelerin küçültülmüş parlaklığına bakar ve her nokta için iki şey söyler: nesnenin hangi yöne ne kadar gittiği
//! ve ara karede hangi kareye daha çok güvenileceği. Kareler bu harekete göre ortada buluşturulur. Ağ bizimdir:
//! CC BY lisanslı videolarla sıfırdan eğitildi (`motor/ara/egitim`). Ekran kartı gerektirmez.
mod ag;
mod boya;
mod kaydir;
mod duz;
mod net;
pub use boya::{blend, rgb, Cols};
pub use net::{Net, SHARP};
use ag::{Area, Conv, Map};

/// Bir karenin renk düzlemleri: parlaklık tam, renkler yarı boyda
#[derive(Clone, Copy)]
pub struct Pic<'a> { pub w: usize, pub h: usize, pub y: &'a [u8], pub u: &'a [u8], pub v: &'a [u8], pub sy: usize, pub suv: usize }

/// Ağın baktığı en çok nokta; büyük kareler tam sayı katıyla küçültülür
const WORK: usize = 480 * 272 * 5 / 4;
/// Karelerin buluşturulduktan sonraki ortalama farkı bunu aşıyorsa (0-255) ara kare üretilmez: sahne değişmiştir
const CUT: f32 = 26.0;
/// Eğitilmiş ağ
pub static NET: &[u8] = include_bytes!("../ag.bin");

/// 8 bitlik parlaklık; kareler hep 32'nin katı boydadır
#[derive(Default)]
struct Gray { w: usize, h: usize, d: Vec<u8> }

/// `r`: denenen hareketin yarıçapı, `sharp`: en iyi tutan harekete ne kadar güvenileceği
struct Level { r: usize, sharp: f32, first: Conv, mid: Vec<Conv>, last: Conv }

pub struct Ara {
    net: Vec<Level>,
    /// Küçültme katı
    n: usize,
    /// İki karenin küçülen halleri: 1/8, 1/4, 1/2, 1
    pics: [[Gray; 4]; 2],
    /// `pics` hangi karelere ait
    ids: [u64; 2],
    maps: [Map; 4],
    /// Hareket, ağın noktası cinsinden; yarı boyda
    flow: Vec<[f32; 2]>,
    /// İkinci karenin payı (0-1), tam boyda
    mask: Vec<f32>,
    grid: (usize, usize),
    work: Vec<f32>,
    /// Her düzeyde hesaplanacak yerler
    area: [Area; 4],
    /// Ağın kendi söyledikleri: hareket, ikinci karenin payı (sigmoid öncesi), hangi kareler için ve hangi an için
    raw: (Vec<[f32; 2]>, Vec<f32>),
    done: Option<([u64; 2], f32)>,
    /// Aynı iki karenin arasına birden çok kare girecek: ağ ortadaki an için bir kez çalışır, öteki anlar ondan bulunur
    pub many: bool,
    pub threads: usize,
    /// Zayıf bilgisayar: kareler daha çok küçültülür. Ağ yaklaşık iki kat hızlanır, küçük nesnelerin hareketi kaçabilir
    pub light: bool,
}

struct Read<'a>(&'a [u8]);
impl Read<'_> {
    fn u16(&mut self) -> usize { let v = u16::from_le_bytes([self.0[0], self.0[1]]); self.0 = &self.0[2..]; v as usize }
    /// 16 bitlik ondalık sayı
    fn half(&mut self) -> f32 {
        let v = self.u16() as u32;
        let (e, m) = (v >> 10 & 31, v & 1023);
        let a = if e == 0 { m as f32 * 2f32.powi(-24) } else { f32::from_bits((e + 112) << 23 | m << 13) };
        if v >> 15 == 1 { -a } else { a }
    }
    fn conv(&mut self) -> Conv {
        let (side, from, to) = (self.u16(), self.u16(), self.u16());
        let w: Vec<f32> = (0..side * side * from * to).map(|_| self.half()).collect();
        let b: Vec<f32> = (0..to).map(|_| self.half()).collect();
        Conv::new(side, from, to, &w, &b)
    }
}

impl Default for Ara { fn default() -> Self { Self::new() } }
impl Ara {
    pub fn new() -> Self { Self::with(NET) }
    pub fn with(net: &[u8]) -> Self {
        let mut r = Read(net);
        let n = r.u16();
        let net = (0..n).map(|_| { let (r0, k) = (r.u16(), r.u16()); Level { r: r0, sharp: r.half(), first: r.conv(), mid: (0..k).map(|_| r.conv()).collect(), last: r.conv() } }).collect();
        Ara { net, n: 1, pics: Default::default(), ids: [0; 2], maps: Default::default(), flow: vec![], mask: vec![], grid: (0, 0), work: vec![], area: Default::default(), raw: Default::default(), done: None, many: false, threads: 1, light: false }
    }
    /// `a` ile `b` arasındaki `t` (0-1) anının karesini `out` düzlemlerine yazar. `ids`: karelerin değişmeyen numaraları,
    /// aynı kare yeniden küçültülmesin diye. `false`: kareler birbirinin devamı değil, ara kare üretilmedi
    pub fn make(&mut self, a: &Pic, b: &Pic, ids: [u64; 2], t: f32, out: [&mut Vec<u8>; 3]) -> bool {
        if (a.w, a.h) != (b.w, b.h) || a.w < 128 || a.h < 96 { return false }
        cpu(#[inline(always)] |c| match c { Cpu::Best => self.look::<true, true>(a, b, ids, t), Cpu::Avx => self.look::<false, true>(a, b, ids, t), Cpu::Any => self.look::<false, false>(a, b, ids, t) })
            && { self.meet(a, b, t, out); true }
    }
    #[inline(always)]
    fn look<const FMA: bool, const WIDE: bool>(&mut self, a: &Pic, b: &Pic, ids: [u64; 2], t: f32) -> bool {
        let n = (1..).find(|n| (a.w / n) * (a.h / n) <= WORK).unwrap_or(1);
        let n = if self.light { n + usize::div_ceil(n, 3) } else { n };
        let size = ((a.w / n).next_multiple_of(32), (a.h / n).next_multiple_of(32));
        if (n, size) != (self.n, self.grid) { (self.n, self.grid, self.ids, self.done) = (n, size, [0; 2], None) }
        let at = if self.many { 0.5 } else { t };
        if ids[0] == 0 || self.done != Some((ids, at)) {
            self.done = None;
            if !self.think::<FMA, WIDE>(a, b, ids, at) { return false }
            self.done = Some((ids, at));
        }
        self.place(at, t);
        true
    }
    /// Ağı çalıştırır: `t` anındaki ham hareket ve pay `raw`a yazılır
    #[inline(always)]
    fn think<const FMA: bool, const WIDE: bool>(&mut self, a: &Pic, b: &Pic, ids: [u64; 2], t: f32) -> bool {
        let (n, size) = (self.n, self.grid);
        // Bir önceki ara karenin ikinci karesi şimdi birincidir
        if self.ids[1] == ids[0] && self.ids[0] != ids[0] { self.pics.swap(0, 1); self.ids.swap(0, 1) }
        for (k, p) in [a, b].into_iter().enumerate() { if self.ids[k] != ids[k] || ids[k] == 0 { shrink(p, n, size, &mut self.pics[k]); self.ids[k] = ids[k] } }
        busy(&self.pics, &mut self.area);
        let (w, h) = (size.0 / 32, size.1 / 32);
        let (mut gw, mut gh) = (w, h);
        let mut flow = vec![[0f32; 2]; gw * gh];
        let [x, m, prev, tmp] = &mut self.maps;
        let mut off = 0f32;
        for (i, l) in self.net.iter().enumerate() {
            if i > 0 {
                (gw, gh) = (gw * 2, gh * 2);
                flow = (0..gw * gh).map(|c| { let v = flow[c / gw / 2 * (gw / 2) + c % gw / 2]; [v[0] * 2.0, v[1] * 2.0] }).collect();
            }
            let fine = i + 1 == self.net.len();
            x.fit(gw, gh, l.first.from);
            // Küçük düzeylerde iş parçacığı açmak hesaptan uzun sürer
            let k = if gw * gh < 1500 { 1 } else { self.threads.clamp(1, 4) };
            let area = &self.area[i];
            let e = costs([&self.pics[0][i], &self.pics[1][i]], l, area, t, &mut flow, fine, (i > 0).then_some(&*prev), x, k);
            if fine { off = e }
            l.first.run::<FMA, WIDE>(x, m, area, true, false, k);
            for (j, c) in l.mid.iter().enumerate() { c.run::<FMA, WIDE>(m, tmp, area, true, j == 1, k); std::mem::swap(m, tmp) }
            l.last.run::<FMA, WIDE>(m, tmp, area, false, false, k);
            if !fine { for (y, l) in area.iter().enumerate() { for c in l.iter().flat_map(|l| l.0..l.1) { let (o, v) = (tmp.px(c, y), &mut flow[y * gw + c]); *v = [v[0] + o[0], v[1] + o[1]] } } }
            std::mem::swap(m, prev);
        }
        if off > CUT { return false }
        // Son katman hareketi iki, payı dört kat ince verir
        let (fw, mw) = (gw * 2, gw * 4);
        let (flows, masks) = &mut self.raw;
        flows.clear();
        flows.resize(fw * gh * 2, [0.0; 2]);
        masks.clear();
        masks.resize(mw * gh * 4, 0.0);
        for (y, l) in self.area[3].iter().enumerate() { for c in l.iter().flat_map(|l| l.0..l.1) {
            let (o, v) = (tmp.px(c, y), flow[y * gw + c]);
            for k in 0..4 { flows[(y * 2 + k / 2) * fw + c * 2 + k % 2] = [v[0] + o[k], v[1] + o[4 + k]] }
            for k in 0..16 { masks[(y * 4 + k / 4) * mw + c * 4 + k % 4] = o[8 + k] }
        } }
        duz::calm(flows, fw, &mut self.work);
        true
    }
    /// `at` anı için bulunan hareketi `t` anına taşır, duran yerleri ayıklar
    #[inline(always)]
    fn place(&mut self, at: f32, t: f32) {
        let ((flows, masks), (mw, mh)) = (&self.raw, self.grid);
        let (fw, fh, d, lean) = (mw / 2, mh / 2, at - t, (t / (1.0 - t)).ln());
        self.flow.clear();
        self.mask.clear();
        if d == 0.0 {
            self.flow.extend_from_slice(flows);
            self.mask.extend(masks.iter().map(|m| sigmoid(m + lean)));
        } else {
            // Nesne o an hareketi kadar ileride ya da geridedir. Yeri iki adımda aranır
            for y in 0..fh { for x in 0..fw {
                let mut v = flows[y * fw + x];
                for _ in 0..2 { v = flows[((y as f32 + d * v[1] * 0.5 + 0.5) as usize).min(fh - 1) * fw + ((x as f32 + d * v[0] * 0.5 + 0.5) as usize).min(fw - 1)] }
                self.flow.push(v);
            } }
            for y in 0..mh { for x in 0..mw {
                let v = self.flow[y / 2 * fw + x / 2];
                self.mask.push(sigmoid(masks[((y as f32 + d * v[1] + 0.5) as usize).min(mh - 1) * mw + ((x as f32 + d * v[0] + 0.5) as usize).min(mw - 1)] + lean));
            } }
        }
        duz::still(&mut self.flow, fw, &self.pics[0][3].d, &self.pics[1][3].d, t, &mut self.work);
    }
    /// Kareleri harekete göre ortada buluşturur
    fn meet(&self, a: &Pic, b: &Pic, t: f32, out: [&mut Vec<u8>; 3]) {
        let (cw, ch) = (a.w.div_ceil(2), a.h.div_ceil(2));
        let [y, u, v] = out;
        for (d, n) in [(&mut *y, a.w * a.h), (&mut *u, cw * ch), (&mut *v, cw * ch)] { d.resize(n, 0) }
        let f = kaydir::Field { flow: &self.flow, mask: &self.mask, w: self.grid.0, n: self.n, t };
        // Satır çiftleri iş parçacıklarına bölünür
        let k = if a.w * a.h < 500_000 { 1 } else { self.threads.clamp(1, 4) };
        let part = ch.div_ceil(k);
        std::thread::scope(|s| {
            let mut l = y.chunks_mut(part * 2 * a.w).zip(u.chunks_mut(part * cw)).zip(v.chunks_mut(part * cw)).enumerate();
            let first = l.next();
            for (i, ((y, u), v)) in l { let f = &f; s.spawn(move || f.rows(a, b, i * part, [y, u, v])); }
            if let Some((_, ((y, u), v))) = first { f.rows(a, b, 0, [y, u, v]) }
        });
    }
}
#[inline(always)]
fn sigmoid(x: f32) -> f32 { 1.0 / (1.0 + (-x).exp()) }

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Cpu { /** AVX2 ve FMA */ Best, /** Yalnızca AVX (2011-2012 işlemcileri) */ Avx, Any }
pub(crate) fn kind() -> Cpu {
    #[cfg(target_arch = "x86_64")]
    {
        if std::env::var_os("ARA_CPU").is_none() || !cfg!(debug_assertions) {
            if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") { return Cpu::Best }
            if is_x86_feature_detected!("avx") { return Cpu::Avx }
        }
    }
    Cpu::Any
}
/// İşi, işlemcinin bildiği en geniş komutlarla derlenmiş haliyle yapar
#[inline(always)]
pub(crate) fn cpu<T>(f: impl FnOnce(Cpu) -> T) -> T {
    #[cfg(target_arch = "x86_64")]
    {
        #[target_feature(enable = "avx2,fma")]
        fn best<T>(f: impl FnOnce(Cpu) -> T) -> T { f(Cpu::Best) }
        #[target_feature(enable = "avx")]
        fn avx<T>(f: impl FnOnce(Cpu) -> T) -> T { f(Cpu::Avx) }
        match kind() {
            // Komutların varlığı `kind` içinde denetlendi
            Cpu::Best => return unsafe { best(f) },
            Cpu::Avx => return unsafe { avx(f) },
            Cpu::Any => {}
        }
    }
    f(Cpu::Any)
}

/// Parçaları iş parçacıklarına dağıtır; ilki çağıranın kendisindedir
#[inline(always)]
pub(crate) fn split<T: Send>(mut l: impl Iterator<Item = T>, f: impl Fn(T) + Sync) {
    let Some(first) = l.next() else { return };
    let Some(second) = l.next() else { return f(first) };
    std::thread::scope(|s| {
        for x in std::iter::once(second).chain(l) { let f = &f; s.spawn(move || cpu(#[inline(always)] |_| f(x))); }
        f(first)
    })
}

/// Parlaklığı `n` kat küçültür, kenarları 32'nin katına kadar uzatır, sonra üç kez yarıya indirir
#[inline(always)]
fn shrink(p: &Pic, n: usize, (w, h): (usize, usize), out: &mut [Gray; 4]) {
    let (iw, ih) = (p.w / n, p.h / n);
    let half = (n * n / 2) as u32;
    let q = (1u32 << 16).div_ceil((n * n) as u32);
    let g = &mut out[3];
    (g.w, g.h) = (w, h);
    g.d.resize(w * h, 0);
    let mut sum = vec![0u16; p.w];
    for y in 0..h {
        if y >= ih { g.d.copy_within((ih - 1) * w..ih * w, y * w); continue }
        let o = &mut g.d[y * w..(y + 1) * w];
        if n == 1 { o[..iw].copy_from_slice(&p.y[y * p.sy..][..iw]) } else {
            sum.fill(0);
            for k in 0..n { for (s, v) in sum.iter_mut().zip(&p.y[(y * n + k) * p.sy..][..p.w]) { *s += *v as u16 } }
            for (o, s) in o.iter_mut().zip(sum.chunks_exact(n)) { *o = ((s.iter().map(|v| *v as u32).sum::<u32>() + half) * q >> 16).min(255) as u8 }
        }
        let last = o[iw - 1];
        o[iw..].fill(last);
    }
    for i in (0..3).rev() {
        let (l, r) = out.split_at_mut(i + 1);
        let (d, s) = (&mut l[i], &r[0]);
        (d.w, d.h) = (s.w / 2, s.h / 2);
        d.d.resize(d.w * d.h, 0);
        for (y, o) in d.d.chunks_exact_mut(d.w).enumerate() {
            let (a, b) = s.d[y * 2 * s.w..][..2 * s.w].split_at(s.w);
            for ((o, a), b) in o.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) { *o = ((a[0] as u16 + a[1] as u16 + b[0] as u16 + b[1] as u16 + 2) >> 2) as u8 }
        }
    }
}

/// İki karenin değiştiği hücreler ve ağın onlar için baktığı çevre (`AROUND` hücre), her düzeyde. Değişmeyen yerde hareket
/// zaten sıfırlanır (`duz::still`), orada ağı çalıştırmak boşunadır: sabit arka planda işin çoğu budur
#[inline(always)]
fn busy(p: &[[Gray; 4]; 2], out: &mut [Area; 4]) {
    let (a, b) = (&p[0][3], &p[1][3]);
    let (mut w, mut h) = (a.w / 4, a.h / 4);
    let mut on: Vec<bool> = vec![false; w * h];
    for (y, on) in on.chunks_exact_mut(w).enumerate() {
        let rows = |g: &'_ Gray| -> [std::ops::Range<usize>; 4] { std::array::from_fn(|k| (y * 4 + k) * g.w..(y * 4 + k + 1) * g.w) };
        for pair in rows(a).chunks_exact(2) {
            let ([a0, a1], [b0, b1]) = ([&a.d[pair[0].clone()], &a.d[pair[1].clone()]], [&b.d[pair[0].clone()], &b.d[pair[1].clone()]]);
            for (i, on) in on.iter_mut().enumerate() { for x in [i * 4, i * 4 + 2] {
                let d = a0[x].abs_diff(b0[x]) as u32 + a0[x + 1].abs_diff(b0[x + 1]) as u32 + a1[x].abs_diff(b1[x]) as u32 + a1[x + 1].abs_diff(b1[x + 1]) as u32;
                *on |= d as f32 > duz::SAME * 4.0;
            } }
        }
    }
    for i in (0..4).rev() {
        // Yatay sonra dikey genişletme
        let wide: Vec<bool> = (0..w * h).map(|c| { let (x, y) = (c % w, c / w * w); on[y + x.saturating_sub(AROUND)..y + (x + AROUND + 1).min(w)].contains(&true) }).collect();
        on.fill(false);
        for y in 0..h { for r in y.saturating_sub(AROUND)..(y + AROUND + 1).min(h) { for x in 0..w { on[y * w + x] |= wide[r * w + x] } } }
        out[i] = on.chunks_exact(w).map(|l| {
            let mut o: Vec<(usize, usize)> = vec![];
            for (x, _) in l.iter().enumerate().filter(|v| *v.1) { match o.last_mut() { Some(e) if e.1 == x => e.1 = x + 1, _ => o.push((x, x + 1)) } }
            o
        }).collect();
        if i == 0 { break }
        on = (0..w * h / 4).map(|c| { let (x, y) = (c % (w / 2) * 2, c / (w / 2) * 2); on[y * w + x] || on[y * w + x + 1] || on[(y + 1) * w + x] || on[(y + 1) * w + x + 1] }).collect();
        (w, h) = (w / 2, h / 2);
    }
}
const AROUND: usize = 4;

/// Bir hücrenin (4x4 nokta) kaydırılmış yeri
#[inline(always)]
fn cell(g: &Gray, x: i32, y: i32) -> [u8; 16] {
    let mut o = [0; 16];
    if x >= 0 && y >= 0 && x as usize + 4 <= g.w && y as usize + 4 <= g.h {
        let (x, y) = (x as usize, y as usize);
        for (k, o) in o.chunks_exact_mut(4).enumerate() { o.copy_from_slice(&g.d[(y + k) * g.w + x..][..4]) }
    } else {
        for (k, o) in o.iter_mut().enumerate() { let k = k as i32; *o = g.d[(y + k / 4).clamp(0, g.h as i32 - 1) as usize * g.w + (x + k % 4).clamp(0, g.w as i32 - 1) as usize] }
    }
    o
}
/// Hücre resmin içindeyse ilk noktasının sırası
#[inline(always)]
fn inside(g: &Gray, x: i32, y: i32) -> Option<usize> { (x >= 0 && y >= 0 && x as usize + 4 <= g.w && y as usize + 4 <= g.h).then(|| y as usize * g.w + x as usize) }
/// İçerideki iki hücrenin mutlak farklarının toplamı
#[inline(always)]
fn near(a: &Gray, i: usize, b: &Gray, j: usize) -> u32 {
    let end = 3 * a.w + 4;
    let (p, q) = (&a.d[i..i + end], &b.d[j..j + end]);
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        // SSE2 her x86-64 işlemcide vardır; okunan dört satır yukarıdaki dilimlerin içindedir
        unsafe {
            let load = |d: &[u8]| {
                let r = |k: usize| (d.as_ptr().add(k * a.w) as *const i32).read_unaligned();
                _mm_set_epi32(r(3), r(2), r(1), r(0))
            };
            let s = _mm_sad_epu8(load(p), load(q));
            (_mm_cvtsi128_si32(s) + _mm_cvtsi128_si32(_mm_srli_si128::<8>(s))) as u32
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    { (0..4).map(|k| p[k * a.w..][..4].iter().zip(&q[k * a.w..][..4]).map(|(p, q)| p.abs_diff(*q) as u32).sum::<u32>()).sum() }
}
/// Her hücre için denenen hareketlerin tutma derecesi: ağın girişinin başı. `flow` en iyi tutanların ağırlıklı ortalamasına
/// çekilir, ağ onu düzeltir. Sonuç: en iyi tahminle kalan ortalama fark
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn costs(p: [&Gray; 2], l: &Level, area: &Area, t: f32, flow: &mut [[f32; 2]], fine: bool, prev: Option<&Map>, x: &mut Map, k: usize) -> f32 {
    let (w, h, n) = (x.w, x.h, x.c);
    let (part, line) = (h.div_ceil(k), (w + 2) * n);
    let total = std::sync::atomic::AtomicU64::new(0);
    split(flow.chunks_mut(part * w).zip(x.d[line..][..h * line].chunks_mut(part * line)).enumerate(), #[inline(always)] |(i, (flow, x))| {
        total.fetch_add(tries(p, l, area, t, flow, fine, prev, x, (w, n), i * part), std::sync::atomic::Ordering::Relaxed);
    });
    total.into_inner() as f32 / (w * h * 16) as f32
}
/// `costs`un `from` satırından başlayan bölümü. `(w, n)`: satırdaki hücre, hücredeki değer
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn tries([a, b]: [&Gray; 2], l: &Level, area: &Area, t: f32, flow: &mut [[f32; 2]], fine: bool, prev: Option<&Map>, x: &mut [f32], (w, n): (usize, usize), from: usize) -> u64 {
    let (side, r, sharp) = (2 * l.r + 1, l.r as i32, l.sharp);
    let count = side * side;
    let mut total = 0u64;
    let part = |d: i32| (d as f32 * t + 0.5).floor() as i32;
    for (row, x) in x.chunks_exact_mut((w + 2) * n).enumerate() { for c in area[from + row].iter().flat_map(|l| l.0..l.1) {
        let y = from + row;
        let v = flow[row * w + c];
        let (bx, by) = ((v[0] + 0.5).floor(), (v[1] + 0.5).floor());
        let (px, py) = (c as i32 * 4, y as i32 * 4);
        let o = &mut x[(c + 1) * n..][..n];
        // Bir önceki düzeyin söyledikleri
        if let Some(p) = prev { let at = n - p.c - if fine { 16 } else { 0 }; o[at..at + p.c].copy_from_slice(p.px(c / 2, y / 2)) }
        let mut sum = 0u32;
        for k in 0..count {
            let (dx, dy) = (bx as i32 + (k % side) as i32 - r, by as i32 + (k / side) as i32 - r);
            let (ax, ay) = (part(dx), part(dy));
            let (ua, va, ub, vb) = (px - ax, py - ay, px + dx - ax, py + dy - ay);
            let s = match (inside(a, ua, va), inside(b, ub, vb)) { (Some(i), Some(j)) => near(a, i, b, j), _ => cell(a, ua, va).iter().zip(&cell(b, ub, vb)).map(|(p, q)| p.abs_diff(*q) as u32).sum() };
            sum += s;
            o[k] = s as f32;
            if k == count / 2 {
                total += s as u64;
                if fine { for ((o, p), q) in o[n - 16..].iter_mut().zip(&cell(a, ua, va)).zip(&cell(b, ub, vb)) { *o = (*p as f32 - *q as f32) * (4.0 / 255.0) } }
            }
        }
        let mean = sum as f32 / (count as f32 * 16.0 * 255.0);
        let k = 1.0 / (16.0 * 255.0) / (mean + 0.02);
        for v in &mut o[..count] { *v *= k }
        o[count] = mean * 8.0;
        let best = o[..count].iter().copied().fold(f32::MAX, f32::min);
        let (mut all, mut mx, mut my) = (0f32, 0f32, 0f32);
        for (i, v) in o[..count].iter().enumerate() {
            // Payı yüz binde birden küçük olanlar hesaba katılmaz
            let e = (best - v) * sharp;
            if e < -12.0 { continue }
            let p = e.exp();
            all += p;
            mx += p * ((i % side) as i32 - r) as f32;
            my += p * ((i / side) as i32 - r) as f32;
        }
        let d = [mx / all, my / all];
        flow[row * w + c] = [bx + d[0], by + d[1]];
        (o[count + 1], o[count + 2], o[count + 3]) = (d[0], d[1], t);
    } }
    total
}
