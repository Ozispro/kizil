// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! <canvas> 2B çizim alanı. Betik tarafı çizim komutlarını biriktirir, burada toplu olarak uygulanır.
//! Yollar betikte dönüştürülmüş (alan pikseli) olarak gelir.
use crate::{css::{self, Rgba}, text::Shaper};
use resvg::tiny_skia::{self as sk, BlendMode, FillRule, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Transform};
use serde_json::Value;
use std::{collections::HashMap, sync::Arc};

/// Bir sayfanın bütün çizim alanlarının toplam pikseli
pub const MOST: usize = 48_000_000;

pub struct Board {
    pub pix: Pixmap,
    clip: Option<Mask>,
    /// Başka siteden resim çizildi: pikselleri betiğe verilmez
    pub taint: bool,
    pub dirty: bool,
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
        Some(Self { pix: Pixmap::new(w.clamp(1, 16384), h.clamp(1, 16384))?, clip: None, taint: false, dirty: true })
    }
    pub fn len(&self) -> usize {
        self.pix.width() as usize * self.pix.height() as usize
    }
    /// Komutları uygular. `pic`: resim kaynağı (öğe) → (pikseller, başka siteden mi)
    pub fn run(&mut self, cmds: &Value, sh: &mut Shaper, pic: &mut dyn FnMut(usize) -> Option<(Arc<Pixmap>, bool)>) {
        self.dirty = true;
        for c in cmds.as_array().into_iter().flatten() {
            // Çizim kitaplığını şaşırtan bir komut yalnızca kendisi atlanır
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.one(c, sh, pic)));
        }
    }
    fn one(&mut self, c: &Value, sh: &mut Shaper, pic: &mut dyn FnMut(usize) -> Option<(Arc<Pixmap>, bool)>) -> Option<()> {
        let id = Transform::identity();
        let rule = |v: &Value| if v.as_str() == Some("evenodd") { FillRule::EvenOdd } else { FillRule::Winding };
        match c[0].as_str()? {
            // ["f", yol, boya, opaklık, karışım, kural]
            "f" => {
                let p = path(&c[1])?;
                let img = self.pattern(&c[2], pic);
                let mut q = paint(&c[2], n(&c[3]), img.as_ref())?;
                q.blend_mode = blend(c[4].as_str().unwrap_or(""));
                self.pix.fill_path(&p, &q, rule(&c[5]), id, self.clip.as_ref());
            }
            // ["s", yol, boya, opaklık, karışım, kalınlık, uç, köşe, sınır, kesik, kayma]
            "s" => {
                let p = path(&c[1])?;
                let img = self.pattern(&c[2], pic);
                let mut q = paint(&c[2], n(&c[3]), img.as_ref())?;
                q.blend_mode = blend(c[4].as_str().unwrap_or(""));
                self.pix.stroke_path(&p, &q, &stroke(c.as_array()?.get(5..)?), id, self.clip.as_ref());
            }
            // ["c", yol]: sil
            "c" => {
                let q = Paint { blend_mode: BlendMode::Clear, ..Paint::default() };
                self.pix.fill_path(&path(&c[1])?, &q, FillRule::Winding, id, self.clip.as_ref());
            }
            // ["k", [[yol, kural], …]]: kırpma alanı
            "k" => {
                self.clip = None;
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
                if c[12].is_array() { self.pix.stroke_path(&p, &q, &stroke(c[12].as_array()?), id, self.clip.as_ref()) } else { self.pix.fill_path(&p, &q, FillRule::Winding, id, self.clip.as_ref()) }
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
                let quality = if c[7].as_bool() == Some(false) { sk::FilterQuality::Nearest } else { sk::FilterQuality::Bilinear };
                let q = Paint { shader: sk::Pattern::new((*src).as_ref(), sk::SpreadMode::Pad, quality, n(&c[5]), Transform::from_row(kx, 0.0, 0.0, ky, d[0] - s[0] * kx, d[1] - s[1] * ky)), blend_mode: blend(c[6].as_str().unwrap_or("")), anti_alias: true, force_hq_pipeline: false };
                let (x, y) = (d[0].min(d[0] + d[2]), d[1].min(d[1] + d[3]));
                self.pix.fill_path(&PathBuilder::from_rect(sk::Rect::from_xywh(x, y, d[2].abs(), d[3].abs())?), &q, FillRule::Winding, at(&c[4]), self.clip.as_ref());
            }
            _ => {}
        }
        Some(())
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
        let px = self.pix.pixels_mut();
        for (i, c) in d.chunks_exact(4).enumerate() {
            let (a, b) = (x.saturating_add((i % w.max(1) as usize) as i32), y.saturating_add((i / w.max(1) as usize) as i32));
            if a >= 0 && b >= 0 && a < pw && b < ph { px[(b * pw + a) as usize] = sk::ColorU8::from_rgba(c[0], c[1], c[2], c[3]).premultiply() }
        }
    }
    /// Ekrandaki boyutta, çizime hazır pikseller
    pub fn shot(&self, w: u32, h: u32) -> Option<Vec<[u8; 4]>> {
        // Bütünüyle dolu satırlar olduğu gibi alınır
        let flat = |p: &Pixmap| {
            let mut o = p.data().as_chunks::<4>().0.to_vec();
            for r in o.chunks_exact_mut(p.width() as usize) {
                if r.iter().fold(255, |a, c| a & c[3]) == 255 { continue }
                for c in r.iter_mut().filter(|c| c[3] != 255) {
                    let d = sk::PremultipliedColorU8::from_rgba(c[0], c[1], c[2], c[3]).unwrap_or(sk::PremultipliedColorU8::TRANSPARENT).demultiply();
                    *c = [d.red(), d.green(), d.blue(), d.alpha()];
                }
            }
            o
        };
        if (w, h) == (self.pix.width(), self.pix.height()) { return Some(flat(&self.pix)) }
        let mut o = Pixmap::new(w, h)?;
        let q = PixmapPaint { quality: sk::FilterQuality::Bilinear, ..PixmapPaint::default() };
        o.draw_pixmap(0, 0, self.pix.as_ref(), &q, Transform::from_scale(w as f32 / self.pix.width() as f32, h as f32 / self.pix.height() as f32), None);
        Some(flat(&o))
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
    #[test]
    fn draws() {
        let mut sh = Shaper::new(crate::text::Fonts::load());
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
