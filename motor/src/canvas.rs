// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! <canvas> 2B çizim alanı. Betik tarafı çizim komutlarını biriktirir, burada toplu olarak uygulanır.
//! Yollar betikte dönüştürülmüş (alan pikseli) olarak gelir.
use crate::{css::{self, Rgba}, shot::Shot, text::Shaper};
use resvg::tiny_skia::{self as sk, BlendMode, FillRule, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Transform};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc, time::{Duration, Instant}};

/// Bir sayfanın bütün çizim alanlarının toplam pikseli
pub const MOST: usize = 48_000_000;
/// Ancak bundan büyük alanların çözünürlüğü düşürülebilir (2560×1200 dolayı)
const LARGE: usize = 3_000_000;

pub struct Board {
    pub pix: Arc<Pixmap>,
    clip: Option<Mask>,
    /// Başka siteden resim çizildi: pikselleri betiğe verilmez
    pub taint: bool,
    pub dirty: bool,
    /// Betiğin gördüğü boyut; `half` ise pikseller bunun yarısı kadardır
    w: u32,
    h: u32,
    half: bool,
    /// Pikselleri okunan ya da başka yerde kullanılan alan hep tam boyda kalır
    whole: bool,
    /// Yürürlükteki kırpma komutu
    cut: Option<Value>,
    /// Son resimden beri çizime harcanan süre
    pub toil: Duration,
}

fn n(v: &Value) -> f32 {
    v.as_f64().map_or(0.0, |v| v.clamp(-1e7, 1e7) as f32)
}
fn at(v: &Value) -> Transform {
    let a: [f32; 6] = std::array::from_fn(|i| n(&v[i]));
    Transform::from_row(a[0], a[1], a[2], a[3], a[4], a[5])
}
fn rgba(c: Rgba, k: f32) -> sk::Color {
    sk::Color::from_rgba8(c.0, c.1, c.2, (c.3 as f32 * k).round().clamp(0.0, 255.0) as u8)
}
fn rule(v: &Value) -> FillRule { if v.as_str() == Some("evenodd") { FillRule::EvenOdd } else { FillRule::Winding } }
/// [0,x,y] taşı, [1,x,y] çizgi, [2,…4] ve [3,…6] eğri, [4] kapat
fn path(v: &Value) -> Option<Path> {
    let l: Vec<f32> = v.as_array()?.iter().map(n).collect();
    let mut p = PathBuilder::new();
    let mut i = 0;
    while i < l.len() {
        let g = |k: usize| l.get(i + k).copied().unwrap_or(0.0);
        i += match l[i] as u8 {
            0 => { p.move_to(g(1), g(2)); 3 }
            1 => { p.line_to(g(1), g(2)); 3 }
            2 => { p.quad_to(g(1), g(2), g(3), g(4)); 5 }
            3 => { p.cubic_to(g(1), g(2), g(3), g(4), g(5), g(6)); 7 }
            _ => { p.close(); 1 }
        };
    }
    p.finish()
}
fn blend(s: &str) -> BlendMode {
    match s {
        "source-in" => BlendMode::SourceIn, "source-out" => BlendMode::SourceOut, "source-atop" => BlendMode::SourceAtop,
        "destination-over" => BlendMode::DestinationOver, "destination-in" => BlendMode::DestinationIn, "destination-out" => BlendMode::DestinationOut, "destination-atop" => BlendMode::DestinationAtop,
        "lighter" => BlendMode::Plus, "copy" => BlendMode::Source, "xor" => BlendMode::Xor,
        "multiply" => BlendMode::Multiply, "screen" => BlendMode::Screen, "overlay" => BlendMode::Overlay, "darken" => BlendMode::Darken, "lighten" => BlendMode::Lighten,
        "color-dodge" => BlendMode::ColorDodge, "color-burn" => BlendMode::ColorBurn, "hard-light" => BlendMode::HardLight, "soft-light" => BlendMode::SoftLight,
        "difference" => BlendMode::Difference, "exclusion" => BlendMode::Exclusion, "hue" => BlendMode::Hue, "saturation" => BlendMode::Saturation, "color" => BlendMode::Color, "luminosity" => BlendMode::Luminosity,
        _ => BlendMode::SourceOver,
    }
}
/// Yazı biçimi: "italic bold 12px/1.2 Inter, sans-serif" → (aile, kalınlık, eğik, boy)
pub fn font(s: &str) -> (Arc<str>, u16, bool, f32) {
    let (mut weight, mut italic, mut size, mut family) = (400, false, 10.0, "sans-serif".to_string());
    let mut rest = s.trim();
    while let Some(w) = rest.split_whitespace().next() {
        rest = rest[w.len()..].trim_start();
        let z = w.split('/').next().unwrap_or(w);
        let num = |u: &str, k: f32| z.strip_suffix(u).and_then(|x| x.parse::<f32>().ok()).map(|x| x * k);
        if let Some(px) = num("px", 1.0).or_else(|| num("pt", 4.0 / 3.0)).or_else(|| num("rem", 16.0)).or_else(|| num("em", 16.0)) {
            size = px.clamp(0.0, 2000.0);
            if !rest.is_empty() { family = rest.trim_start_matches(|c: char| c == '/' || c.is_ascii_digit() || c == '.').trim().into() }
            break;
        }
        match w { "italic" | "oblique" => italic = true, "bold" | "bolder" => weight = 700, w => if let Ok(x) = w.parse::<u16>() { weight = x.clamp(1, 1000) } }
    }
    (family.into(), weight, italic, size)
}
/// Yazının ölçüsü: en, taban çizgisinin üstü ve altı
pub fn measure(sh: &mut Shaper, f: &str, t: &str) -> [f32; 3] {
    let (fam, w, i, size) = font(f);
    let face = sh.pick(&fam, w, i);
    let fc = sh.face(face).clone();
    [sh.width(face, size, 0.0, t), fc.asc * size, fc.desc * size]
}

impl Board {
    pub fn new(w: u32, h: u32) -> Option<Self> {
        let (w, h) = (w.clamp(1, 16384), h.clamp(1, 16384));
        Some(Self { pix: Pixmap::new(w, h)?.into(), clip: None, taint: false, dirty: true, w, h, half: false, whole: false, cut: None, toil: Duration::ZERO })
    }
    pub fn sides(&self) -> (u32, u32) { (self.w, self.h) }
    /// Büyük alanı yarı çözünürlüğe indirir: işlemci ekranın karelerine yetişemiyorsa. Çizim komutları aynı kalır
    pub fn halve(&mut self) {
        if self.half || self.whole || self.len() < LARGE { return }
        self.scaled(self.w.div_ceil(2), self.h.div_ceil(2), true);
    }
    /// Alanı tam boya döndürür ve orada tutar
    pub fn full(&mut self) -> &mut Self {
        self.whole = true;
        if self.half { self.scaled(self.w, self.h, false) }
        self
    }
    /// Her karesi baştan yazılan (WebGL) alanın boyu; çözünürlüğüne WebGL karar verir
    pub fn fit(&mut self, half: bool) {
        self.whole = true;
        if self.half == half { return }
        let (w, h) = if half { (self.w.div_ceil(2), self.h.div_ceil(2)) } else { (self.w, self.h) };
        if let Some(p) = Pixmap::new(w, h) { (self.pix, self.half) = (p.into(), half) }
    }
    fn scaled(&mut self, w: u32, h: u32, half: bool) {
        let Some(mut o) = Pixmap::new(w, h) else { return };
        let k = if half { 0.5 } else { 2.0 };
        o.draw_pixmap(0, 0, (*self.pix).as_ref(), &PixmapPaint { quality: sk::FilterQuality::Bilinear, ..PixmapPaint::default() }, Transform::from_scale(k, k), None);
        (self.pix, self.half, self.dirty) = (o.into(), half, true);
        if let Some(c) = self.cut.take() { self.cut(&c); }
    }
    fn zoom(&self) -> Transform { if self.half { Transform::from_scale(0.5, 0.5) } else { Transform::identity() } }
    pub fn len(&self) -> usize {
        self.w as usize * self.h as usize
    }
    /// Komutları uygular. `pic`: resim kaynağı (öğe) → (pikseller, başka siteden mi)
    pub fn run(&mut self, cmds: &Value, sh: &mut Shaper, pic: &mut dyn FnMut(usize) -> Option<(Arc<Pixmap>, bool)>) {
        self.dirty = true;
        let t = Instant::now();
        for c in cmds.as_array().into_iter().flatten() {
            // Çizim kitaplığını şaşırtan bir komut yalnızca kendisi atlanır
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.one(c, sh, pic)));
        }
        self.toil += t.elapsed();
    }
    fn one(&mut self, c: &Value, sh: &mut Shaper, pic: &mut dyn FnMut(usize) -> Option<(Arc<Pixmap>, bool)>) -> Option<()> {
        let id = self.zoom();
        match c[0].as_str()? {
            // ["f", yol, boya, opaklık, karışım, kural]
            "f" => {
                let p = path(&c[1])?;
                if c[4].as_str().is_none_or(|b| matches!(b, "" | "source-over")) && n(&c[3]) >= 1.0 {
                    if let Some(k) = c[2].as_str().and_then(css::color).filter(|k| k.3 == 255) { if self.block(&p, [k.0, k.1, k.2, 255]) { return Some(()) } }
                }
                let img = self.pattern(&c[2], pic);
                let mut q = paint(&c[2], n(&c[3]), img.as_ref())?;
                q.blend_mode = blend(c[4].as_str().unwrap_or(""));
                Arc::make_mut(&mut self.pix).fill_path(&p, &q, rule(&c[5]), id, self.clip.as_ref());
            }
            // ["s", yol, boya, opaklık, karışım, kalınlık, uç, köşe, sınır, kesik, kayma]
            "s" => {
                let p = path(&c[1])?;
                let img = self.pattern(&c[2], pic);
                let mut q = paint(&c[2], n(&c[3]), img.as_ref())?;
                q.blend_mode = blend(c[4].as_str().unwrap_or(""));
                Arc::make_mut(&mut self.pix).stroke_path(&p, &q, &stroke(c.as_array()?.get(5..)?), id, self.clip.as_ref());
            }
            // ["c", yol]: sil
            "c" => {
                let p = path(&c[1])?;
                if self.block(&p, [0; 4]) { return Some(()) }
                let q = Paint { blend_mode: BlendMode::Clear, ..Paint::default() };
                Arc::make_mut(&mut self.pix).fill_path(&p, &q, FillRule::Winding, id, self.clip.as_ref());
            }
            // ["k", [[yol, kural], …]]: kırpma alanı
            "k" => {
                self.cut(c)?;
            }
            // ["t", yazı, biçim, x, y, dönüşüm, boya, opaklık, karışım, hiza, taban, en çok en, çizgi]
            "t" => {
                let t: String = c[1].as_str()?.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).take(5000).collect();
                let (fam, w, i, size) = font(c[2].as_str()?);
                let face = sh.pick(&fam, w, i);
                let fc = sh.face(face).clone();
                let wide = sh.width(face, size, 0.0, &t);
                let y = match c[10].as_str()? { "top" => fc.asc * size, "hanging" => fc.asc * size * 0.8, "middle" => (fc.asc - fc.desc) * size / 2.0, "bottom" | "ideographic" => -fc.desc * size, _ => 0.0 };
                let most = n(&c[11]);
                let sx = if most > 0.0 && wide > most { most / wide } else { 1.0 };
                let x = match c[9].as_str()? { "center" => -wide * sx / 2.0, "right" | "end" => -wide * sx, _ => 0.0 };
                let m = at(&c[5]).pre_concat(Transform::from_row(sx, 0.0, 0.0, 1.0, n(&c[3]) + x, n(&c[4]) + y));
                let p = sh.outline(face, size, &t)?.transform(m)?;
                let img = self.pattern(&c[6], pic);
                let mut q = paint(&c[6], n(&c[7]), img.as_ref())?;
                q.blend_mode = blend(c[8].as_str().unwrap_or(""));
                if c[12].is_array() { Arc::make_mut(&mut self.pix).stroke_path(&p, &q, &stroke(c[12].as_array()?), id, self.clip.as_ref()) } else { Arc::make_mut(&mut self.pix).fill_path(&p, &q, FillRule::Winding, id, self.clip.as_ref()) }
            }
            // ["i", öğe, kaynak kutusu | null, hedef kutusu, dönüşüm, opaklık, karışım, yumuşak]
            "i" => {
                let (src, far) = pic(c[1].as_u64()? as usize)?;
                self.taint |= far;
                let (w, h) = (src.width() as f32, src.height() as f32);
                let s: [f32; 4] = if c[2].is_array() { std::array::from_fn(|i| n(&c[2][i])) } else { [0.0, 0.0, w, h] };
                let d: [f32; 4] = std::array::from_fn(|i| n(&c[3][i]));
                if s[2] == 0.0 || s[3] == 0.0 || d[2] == 0.0 || d[3] == 0.0 { return None }
                let (kx, ky) = (d[2] / s[2], d[3] / s[3]);
                let m = at(&c[4]).post_concat(id);
                if m.kx == 0.0 && m.ky == 0.0 && c[6].as_str().is_none_or(|b| matches!(b, "" | "source-over")) {
                    let to = [d[0] * m.sx + m.tx, d[1] * m.sy + m.ty, d[2] * m.sx, d[3] * m.sy];
                    if s[2] > 0.0 && s[3] > 0.0 && to[2] > 0.0 && to[3] > 0.0 { self.lay(&src, s, to, n(&c[5]), c[7].as_bool() != Some(false)); return Some(()) }
                }
                let quality = if c[7].as_bool() == Some(false) { sk::FilterQuality::Nearest } else { sk::FilterQuality::Bilinear };
                let q = Paint { shader: sk::Pattern::new((*src).as_ref(), sk::SpreadMode::Pad, quality, n(&c[5]), Transform::from_row(kx, 0.0, 0.0, ky, d[0] - s[0] * kx, d[1] - s[1] * ky)), blend_mode: blend(c[6].as_str().unwrap_or("")), anti_alias: true, force_hq_pipeline: false };
                let (x, y) = (d[0].min(d[0] + d[2]), d[1].min(d[1] + d[3]));
                Arc::make_mut(&mut self.pix).fill_path(&PathBuilder::from_rect(sk::Rect::from_xywh(x, y, d[2].abs(), d[3].abs())?), &q, FillRule::Winding, m, self.clip.as_ref());
            }
            _ => {}
        }
        Some(())
    }
    fn cut(&mut self, c: &Value) -> Option<()> {
        let id = self.zoom();
        self.clip = None;
        self.cut = c[1].as_array().filter(|l| !l.is_empty()).map(|_| c.clone());
        for x in c[1].as_array()? {
            let p = path(&x[0]);
            let mut m = self.clip.take();
            match (&mut m, p) {
                (Some(m), Some(p)) => m.intersect_path(&p, rule(&x[1]), true, id),
                (None, Some(p)) => { let mut a = Mask::new(self.pix.width(), self.pix.height())?; a.fill_path(&p, rule(&x[1]), true, id); m = Some(a) }
                // Boş yolla kırpma her şeyi gizler
                _ => m = Mask::new(self.pix.width(), self.pix.height()),
            }
            self.clip = m;
        }
        Some(())
    }
    /// Tam piksellere oturan dikdörtgeni doğrudan boyar; öyle değilse false
    fn block(&mut self, p: &Path, c: [u8; 4]) -> bool {
        if self.clip.is_some() { return false }
        let (r, l) = (p.bounds(), p.points());
        let (w, h) = (self.pix.width() as f32, self.pix.height() as f32);
        let straight = matches!(l.len(), 4 | 5) && (l.len() == 4 || l[0] == l[4]) && p.segments().enumerate().all(|(i, s)| matches!((i, s), (0, sk::PathSegment::MoveTo(_)) | (1.., sk::PathSegment::LineTo(_) | sk::PathSegment::Close) | (5.., sk::PathSegment::MoveTo(_))));
        // Köşeler sırayla yatay ve dik kenarlarla bağlanır
        let boxed = straight && (0..4).all(|i| { let (a, b) = (l[i], l[(i + 1) % 4]); (a.x == b.x) != (a.y == b.y) }) && l[0].x != l[2].x && l[0].y != l[2].y;
        let z = if self.half { 0.5 } else { 1.0 };
        // Yarı boydaki alanın son sütunu ve satırı yarım kalabilir
        let whole = |v: f32, m: f32| { let v = v * z; (v - v.round()).abs() < 0.002 || v < 0.0 || v > m - (1.0 - z) - 0.01 };
        if !boxed || !(whole(r.left(), w) && whole(r.right(), w) && whole(r.top(), h) && whole(r.bottom(), h)) { return false }
        let at = |v: f32, m: f32| (v * z).round().clamp(0.0, m) as usize;
        let (x0, x1, y0, y1, w) = (at(r.left(), w), at(r.right(), w), at(r.top(), h), at(r.bottom(), h), w as usize);
        let px = Arc::make_mut(&mut self.pix).data_mut().as_chunks_mut::<4>().0;
        if x0 == 0 && x1 == w { px[y0 * w..y1 * w].fill(c) } else { for y in y0..y1 { px[y * w + x0..y * w + x1].fill(c) } }
        true
    }
    /// Dönmeyen, aynalanmayan resim: `s` kaynaktaki, `d` alandaki yer (x, y, en, boy). Genel yol bunun birkaç katı sürer
    fn lay(&mut self, src: &Pixmap, s: [f32; 4], d: [f32; 4], op: f32, soft: bool) {
        // Bir eksende: her piksel için kaynaktaki iki komşu, ikincinin payı (0..=256) ve pikselin kaplanan payı (0..=255)
        let axis = |s0: f32, sn: f32, max: u32, d0: f32, dn: f32, side: u32| -> (usize, Vec<(u32, u32, u32, u32)>) {
            let (lo, hi) = (d0.floor().clamp(0.0, side as f32) as u32, (d0 + dn).ceil().clamp(0.0, side as f32) as u32);
            let (a, b) = (s0.floor().clamp(0.0, max as f32 - 1.0), ((s0 + sn).ceil() - 1.0).clamp(0.0, max as f32 - 1.0));
            (lo as usize, (lo..hi).map(|x| {
                let cov = ((x as f32 + 1.0).min(d0 + dn) - (x as f32).max(d0)).clamp(0.0, 1.0);
                let u = s0 + (x as f32 + 0.5 - d0) * sn / dn;
                if !soft { let i = u.floor().clamp(a, b) as u32; return (i, i, 0, (cov * 255.0).round() as u32) }
                let (i, f) = ((u - 0.5).floor(), (u - 0.5) - (u - 0.5).floor());
                (i.clamp(a, b) as u32, (i + 1.0).clamp(a, b) as u32, (f * 256.0) as u32, (cov * 255.0).round() as u32)
            }).collect())
        };
        let (w, side) = (src.width(), self.pix.width() as usize);
        let (x0, cols) = axis(s[0], s[2], w, d[0], d[2], self.pix.width());
        let (y0, rows) = axis(s[1], s[3], src.height(), d[1], d[3], self.pix.height());
        let op = (op.clamp(0.0, 1.0) * 255.0).round() as u32;
        if cols.is_empty() || op == 0 { return }
        let from = src.data().as_chunks::<4>().0;
        let clip = self.clip.as_ref().map(|m| m.data());
        let to = Arc::make_mut(&mut self.pix).data_mut().as_chunks_mut::<4>().0;
        // İki rengin karışımı, kanal çiftleri hâlinde
        let mix = |a: u32, b: u32, f: u32| {
            let g = |s: u32| ((a >> s & 0xff_00ff) * (256 - f) + (b >> s & 0xff_00ff) * f) >> 8 & 0xff_00ff;
            g(0) | g(8) << 8
        };
        let part = |c: u32, k: u32| {
            let g = |s: u32| { let v = (c >> s & 0xff_00ff) * k + 0x80_0080; (v + (v >> 8 & 0xff_00ff)) >> 8 & 0xff_00ff };
            g(0) | g(8) << 8
        };
        // Kaynağın yatayda ölçeklenmiş son iki satırı; büyütürken birçok satırda yeniden kullanılır
        let mut held: [(u32, Vec<u32>); 2] = [(u32::MAX, vec![0; cols.len()]), (u32::MAX, vec![0; cols.len()])];
        let full = cols.iter().position(|c| c.3 == 255).map_or(0..0, |a| a..cols.iter().rposition(|c| c.3 == 255).map_or(a, |b| b + 1));
        let mut row = vec![0u32; cols.len()];
        for (y, &(r0, r1, f, cy)) in rows.iter().enumerate() {
            for (i, r) in [r0, r1].into_iter().enumerate() {
                if held[i].0 == r { continue }
                if i == 0 && held[1].0 == r { held.swap(0, 1); continue }
                let l = &from[(r * w) as usize..][..w as usize];
                for (o, c) in held[i].1.iter_mut().zip(&cols) {
                    let a = u32::from_le_bytes(l[c.0 as usize]);
                    *o = if c.2 == 0 { a } else { mix(a, u32::from_le_bytes(l[c.1 as usize]), c.2) };
                }
                held[i].0 = r;
            }
            let at = (y0 + y) * side + x0;
            let mask = clip.map(|m| &m[at..at + cols.len()]);
            let to = &mut to[at..at + cols.len()];
            let (l0, l1) = (&held[0].1[..], &held[1].1[..]);
            // Kenarları dışında bütünüyle örtülen satır, işlemcinin bir kerede birçok piksel işleyebileceği yoldan geçer
            let wide = if cy == 255 && op == 255 && mask.is_none() { full.clone() } else { 0..0 };
            if !wide.is_empty() {
                let row = &mut row[wide.clone()];
                if f == 0 { row.copy_from_slice(&l0[wide.clone()]) } else { for ((o, a), b) in row.iter_mut().zip(&l0[wide.clone()]).zip(&l1[wide.clone()]) { *o = mix(*a, *b, f) } }
                let to = &mut to[wide.clone()];
                if row.iter().fold(u32::MAX, |a, c| a & c) >> 24 == 255 {
                    for (p, c) in to.iter_mut().zip(row) { *p = c.to_le_bytes() }
                } else {
                    for (p, c) in to.iter_mut().zip(row) { *p = c.wrapping_add(part(u32::from_le_bytes(*p), 255 - (*c >> 24))).to_le_bytes() }
                }
            }
            for x in (0..wide.start).chain(wide.end..cols.len()) {
                let p = &mut to[x];
                let mut c = if f == 0 { l0[x] } else { mix(l0[x], l1[x], f) };
                if c == 0 { continue }
                let mut k = cols[x].3;
                if cy != 255 { k = k * cy / 255 }
                if op != 255 { k = k * op / 255 }
                if let Some(m) = mask { k = k * m[x] as u32 / 255 }
                if k != 255 { c = part(c, k) }
                let a = c >> 24;
                *p = if a == 255 { c } else { c.wrapping_add(part(u32::from_le_bytes(*p), 255 - a)) }.to_le_bytes();
            }
        }
    }
    fn pattern(&mut self, p: &Value, pic: &mut dyn FnMut(usize) -> Option<(Arc<Pixmap>, bool)>) -> Option<Arc<Pixmap>> {
        if p[0].as_str()? != "p" { return None }
        let (x, far) = pic(p[1].as_u64()? as usize)?;
        self.taint |= far;
        Some(x)
    }
    /// getImageData: düz (önçarpımsız) RGBA
    pub fn read(&self, x: i32, y: i32, w: u32, h: u32) -> Vec<u8> {
        let mut o = vec![0; w as usize * h as usize * 4];
        for r in 0..h as i32 {
            for c in 0..w as i32 {
                let (a, b) = (x.saturating_add(c), y.saturating_add(r));
                if a < 0 || b < 0 { continue }
                if let Some(p) = self.pix.pixel(a as u32, b as u32) {
                    let p = p.demultiply();
                    let i = (r as usize * w as usize + c as usize) * 4;
                    o[i..i + 4].copy_from_slice(&[p.red(), p.green(), p.blue(), p.alpha()]);
                }
            }
        }
        o
    }
    /// putImageData
    pub fn write(&mut self, d: &[u8], w: u32, x: i32, y: i32) {
        self.dirty = true;
        let (pw, ph) = (self.pix.width() as i32, self.pix.height() as i32);
        let px = Arc::make_mut(&mut self.pix).pixels_mut();
        for (i, c) in d.chunks_exact(4).enumerate() {
            let (a, b) = (x.saturating_add((i % w.max(1) as usize) as i32), y.saturating_add((i / w.max(1) as usize) as i32));
            if a >= 0 && b >= 0 && a < pw && b < ph { px[(b * pw + a) as usize] = sk::ColorU8::from_rgba(c[0], c[1], c[2], c[3]).premultiply() }
        }
    }
    /// Ekrandaki boyutta, çizime hazır pikseller. `old`: ekrandaki hâli, `spare`: ondan önceki
    pub fn shot(&self, w: u32, h: u32, old: Option<&Shot>, spare: Option<Shot>) -> Option<Shot> {
        let p = self.sized(w, h)?;
        Some(Shot::next(p.data().as_chunks::<4>().0, p.width() as usize, old, spare).half(p.width() < w))
    }
    /// Alanın ekrandaki boyuta getirilmiş hâli; boyutu zaten oysa kendisi
    pub fn sized(&self, w: u32, h: u32) -> Option<Arc<Pixmap>> {
        if (w, h) == (self.w, self.h) { return Some(self.pix.clone()) }
        let mut o = Pixmap::new(w, h)?;
        let q = PixmapPaint { quality: sk::FilterQuality::Bilinear, ..PixmapPaint::default() };
        o.draw_pixmap(0, 0, (*self.pix).as_ref(), &q, Transform::from_scale(w as f32 / self.pix.width() as f32, h as f32 / self.pix.height() as f32), None);
        Some(Arc::new(o))
    }
    /// toDataURL
    pub fn png(&self) -> Option<String> {
        let mut b = vec![];
        let i = image::RgbaImage::from_raw(self.pix.width(), self.pix.height(), self.read(0, 0, self.pix.width(), self.pix.height()))?;
        i.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).ok()?;
        Some(format!("data:image/png;base64,{}", base64(&b)))
    }
}

/// Açılmış resmi çizim alanında kullanılacak biçime çevirir
pub fn from_pixels(p: &[[u8; 4]], w: u32, h: u32) -> Option<Pixmap> {
    let mut o = Pixmap::new(w, h)?;
    for (a, b) in o.pixels_mut().iter_mut().zip(p) { *a = sk::ColorU8::from_rgba(b[0], b[1], b[2], b[3]).premultiply() }
    Some(o)
}

fn stroke(v: &[Value]) -> sk::Stroke {
    let g = |i: usize| v.get(i).unwrap_or(&Value::Null);
    sk::Stroke {
        width: n(g(0)).max(0.01),
        line_cap: match g(1).as_str() { Some("round") => sk::LineCap::Round, Some("square") => sk::LineCap::Square, _ => sk::LineCap::Butt },
        line_join: match g(2).as_str() { Some("round") => sk::LineJoin::Round, Some("bevel") => sk::LineJoin::Bevel, _ => sk::LineJoin::Miter },
        miter_limit: n(g(3)).max(1.0),
        dash: g(4).as_array().filter(|l| !l.is_empty() && l.len() <= 64).and_then(|l| sk::StrokeDash::new(l.iter().map(n).collect(), n(g(5)))),
    }
}

/// Renk ya da ["l"|"r", …sayılar, dönüşüm, [[yer, renk], …]] ya da ["p", öğe, yineleme, dönüşüm]
fn paint<'a>(v: &Value, k: f32, img: Option<&'a Arc<Pixmap>>) -> Option<Paint<'a>> {
    let mut p = Paint { anti_alias: true, ..Paint::default() };
    if let Some(c) = v.as_str() {
        p.set_color(rgba(css::color(c)?, k));
        return Some(p);
    }
    if v[0] == "p" {
        p.shader = sk::Pattern::new((**img?).as_ref(), if v[2] == "no-repeat" { sk::SpreadMode::Pad } else { sk::SpreadMode::Repeat }, sk::FilterQuality::Bilinear, k, at(&v[3]));
        return Some(p);
    }
    let g: [f32; 6] = std::array::from_fn(|i| n(&v[1][i]));
    let mut l: Vec<(f32, sk::Color)> = v[3].as_array()?.iter().filter_map(|s| Some((n(&s[0]).clamp(0.0, 1.0), rgba(css::color(s[1].as_str()?)?, k)))).collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = l.last()?.1;
    // Dıştaki çember sıfırsa ya da uçlar üst üsteyse son renk kalır
    let radial = v[0] == "r";
    let r1 = g[5].max(0.0);
    if radial && r1 > 0.0 {
        // İç çemberin yarıçapı durakları kaydırarak karşılanır
        let f = (g[2] / r1).clamp(0.0, 1.0);
        l.iter_mut().for_each(|s| s.0 = f + s.0 * (1.0 - f));
    }
    let stops = l.into_iter().map(|s| sk::GradientStop::new(s.0, s.1)).collect();
    let point = sk::Point::from_xy;
    let s = if radial { sk::RadialGradient::new(point(g[0], g[1]), point(g[3], g[4]), r1, stops, sk::SpreadMode::Pad, at(&v[2])) } else { sk::LinearGradient::new(point(g[0], g[1]), point(g[2], g[3]), stops, sk::SpreadMode::Pad, at(&v[2])) };
    p.shader = s.unwrap_or(sk::Shader::SolidColor(last));
    Some(p)
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { o.push(if i <= c.len() { T[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' }) }
    }
    o
}

/// Betikten resmi istenen öğelerin açılmış hâli
pub type Stock = HashMap<Arc<str>, Arc<Pixmap>>;

#[cfg(test)]
mod tests {
    use super::*;
    /// Hızlı yollar genel yolla aynı resmi vermeli
    #[test]
    fn quick_paths() {
        let mut sh = Shaper::new(crate::text::Fonts::load());
        let mut src = Pixmap::new(9, 7).unwrap();
        for (i, p) in src.pixels_mut().iter_mut().enumerate() { let a = [255, 255, 120, 0][i % 4]; *p = sk::ColorU8::from_rgba((i * 37 % 256) as u8, (i * 91 % 256) as u8, (i * 13 % 256) as u8, a).premultiply() }
        let src = Arc::new(src);
        for (d, m, op, clip) in [([3.0, 2.0, 9.0, 7.0], [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 1.0, false), ([0.0, 0.0, 9.0, 7.0], [6.67, 0.0, 0.0, 6.67, 4.3, -5.2], 1.0, false), ([1.5, 1.5, 9.0, 7.0], [2.2, 0.0, 0.0, 1.7, 3.1, 4.6], 0.6, true), ([0.0, 0.0, 9.0, 7.0], [0.7, 0.0, 0.0, 0.8, 30.0, 30.0], 1.0, false)] {
            // Çok küçük bir eğim genel yolu seçtirir
            let all: Vec<Board> = [0.0, 1e-7].map(|skew| {
                let mut b = Board::new(70, 50).unwrap();
                let v = serde_json::json!([["f", [0, 0, 0, 1, 70, 0, 1, 70, 25, 1, 0, 25, 4, 0, 0, 0], "#336699", 1, "", ""], if clip { serde_json::json!(["k", [[[0, 5, 5, 1, 40, 9, 1, 20, 45, 4], ""]]]) } else { Value::Null }, ["i", 1, null, d, [m[0], skew, skew, m[3], m[4], m[5]], op, "source-over", true]]);
                b.run(&v, &mut sh, &mut |_| Some((src.clone(), false)));
                b
            }).into();
            let far = all[0].pix.data().iter().zip(all[1].pix.data()).map(|(a, b)| a.abs_diff(*b)).collect::<Vec<_>>();
            let worst = *far.iter().max().unwrap();
            // Kenar pikselinin payını genel yol dörtte birlere yuvarlar
            assert!(worst <= 26 && far.iter().filter(|v| **v > 3).count() < far.len() / 50, "{d:?} {m:?}: en çok {worst}, {}", far.iter().filter(|v| **v > 3).count());
        }
        let mut b = Board::new(8, 8).unwrap();
        b.pix = { let mut p = Pixmap::new(8, 8).unwrap(); p.fill(sk::Color::WHITE); p.into() };
        b.run(&serde_json::json!([["c", [0, 1, 2, 1, 4, 2, 1, 4, 6, 1, 1, 6, 4, 0, 1, 2]], ["f", [0, 0, 0, 1, 1, 0, 1, 1, 9, 1, 0, 9, 4], "#ff0000", 1, "source-over", ""]]), &mut sh, &mut |_| None);
        assert!((0..64).all(|i| { let (x, y) = (i % 8, i / 8); b.read(x, y, 1, 1) == if x == 0 { [255, 0, 0, 255] } else if (1..4).contains(&x) && (2..6).contains(&y) { [0; 4] } else { [255; 4] } }));
    }
    #[test]
    fn draws() {
        let mut sh = Shaper::new(crate::text::Fonts::load());
        // Yarı boydaki alana da aynı komutlar gider; sonuç yarısı kadardır, büyütülünce yerine oturur
        let mut b = Board::new(2001, 1601).unwrap();
        b.halve();
        assert_eq!((b.half, b.pix.width(), b.pix.height(), b.sides()), (true, 1001, 801, (2001, 1601)));
        b.run(&serde_json::json!([["f", [0, 0, 0, 1, 2001, 0, 1, 2001, 1601, 1, 0, 1601, 4], "#ffffff", 1, "source-over", ""], ["f", [0, 400, 400, 1, 800, 400, 1, 800, 800, 1, 400, 800, 4], "#ff0000", 1, "source-over", ""]]), &mut sh, &mut |_| None);
        let s = b.shot(2001, 1601, None, None).unwrap();
        let mut row = vec![0u32; 2001];
        s.lay(600, 0, 2001, &mut row);
        assert!(row[..399].iter().chain(&row[801..]).all(|c| *c == 0xffffff) && row[401..799].iter().all(|c| *c == 0xff0000), "{:x?}", &row[396..404]);
        s.lay(1600, 0, 2001, &mut row);
        assert!(row.iter().all(|c| *c == 0xffffff));
        assert_eq!(b.full().read(600, 600, 1, 1), [255, 0, 0, 255]);
        b.halve();
        assert!(!b.half && b.pix.width() == 2001);
        let mut b = Board::new(20, 20).unwrap();
        let v: Value = serde_json::from_str(r##"[["f",[0,0,0,1,10,0,1,10,10,1,0,10,4],"#ff0000",1,"",""],["c",[0,0,0,1,5,0,1,5,5,1,0,5,4]],["k",[[[0,0,0,1,20,0,1,20,12,1,0,12,4],""]]],["f",[0,10,10,1,20,10,1,20,20,1,10,20,4],["l",[10,0,20,0],[1,0,0,1,0,0],[[0,"blue"],[1,"lime"]]],1,"",""],["x"],["f",null,3]]"##).unwrap();
        b.run(&v, &mut sh, &mut |_| None);
        let at = |x, y| { let c = b.read(x, y, 1, 1); [c[0], c[1], c[2], c[3]] };
        assert_eq!((at(7, 7), at(2, 2), at(15, 15)), ([255, 0, 0, 255], [0; 4], [0; 4]));
        assert!(at(10, 11)[2] > 200 && at(19, 11)[1] > 200, "{:?}", at(10, 11));
        assert_eq!(base64(b"Merhaba"), "TWVyaGFiYQ==");
        assert_eq!(font("italic 700 12px/1.5 \"Open Sans\", serif"), ("\"Open Sans\", serif".into(), 700, true, 12.0));
    }
}
