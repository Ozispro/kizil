// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Canlı SVG. Betiklerin her karede değiştirdiği çizimler (PhET, oynatıcı simgeleri) metne çevrilip yeniden okunmaz:
//! belge doğrudan çizim komutlarına dönüşür, değişmeyen yollar saklanır, ekranda da yalnızca değişen yer yenilenir.
use crate::{
    css::{self, Rgba},
    dom::{Data, Dom, Id},
    paint::R,
    style::{Cascade, Style},
    text::Shaper,
};
use resvg::tiny_skia::{self as sk, Path, PathBuilder, Pixmap, Transform};
use std::{collections::HashMap, rc::Rc, sync::Arc};

/// Boya
#[derive(Clone, Debug)]
pub enum Ink {
    Flat(Rgba),
    Fade(Arc<Fade>, Transform, f32),
    /// Yinelenen karo
    Tile(Arc<Pixmap>, Transform, f32),
}
#[derive(Debug, PartialEq)]
pub struct Fade { radial: bool, g: [f32; 6], stops: Vec<(f32, Rgba)>, spread: u8 }
impl Ink {
    fn same(&self, o: &Ink) -> bool {
        match (self, o) {
            (Ink::Flat(a), Ink::Flat(b)) => a == b,
            (Ink::Fade(a, m, k), Ink::Fade(b, n, l)) => Arc::ptr_eq(a, b) && m == n && k == l,
            (Ink::Tile(a, m, k), Ink::Tile(b, n, l)) => Arc::ptr_eq(a, b) && m == n && k == l,
            _ => false,
        }
    }
    fn paint(&self) -> Option<sk::Paint<'_>> {
        let mut p = sk::Paint { anti_alias: true, ..Default::default() };
        let c = |c: Rgba, k: f32| sk::Color::from_rgba8(c.0, c.1, c.2, (c.3 as f32 * k).round().clamp(0.0, 255.0) as u8);
        match self {
            Ink::Flat(v) => p.set_color(c(*v, 1.0)),
            Ink::Fade(f, m, k) => {
                let last = f.stops.last()?.1;
                let g = f.g;
                let spread = match f.spread { 1 => sk::SpreadMode::Reflect, 2 => sk::SpreadMode::Repeat, _ => sk::SpreadMode::Pad };
                let r = g[2].max(0.0);
                // İç çemberin yarıçapı durakları kaydırarak karşılanır
                let f0 = if f.radial && r > 0.0 { (g[5] / r).clamp(0.0, 1.0) } else { 0.0 };
                let stops = f.stops.iter().map(|s| sk::GradientStop::new(f0 + s.0 * (1.0 - f0), c(s.1, *k))).collect();
                let pt = sk::Point::from_xy;
                let s = if f.radial { sk::RadialGradient::new(pt(g[3], g[4]), pt(g[0], g[1]), r, stops, spread, *m) } else { sk::LinearGradient::new(pt(g[0], g[1]), pt(g[2], g[3]), stops, spread, *m) };
                p.shader = s.unwrap_or(sk::Shader::SolidColor(c(last, *k)));
            }
            Ink::Tile(t, m, k) => p.shader = sk::Pattern::new((**t).as_ref(), sk::SpreadMode::Repeat, sk::FilterQuality::Bilinear, *k, *m),
        }
        Some(p)
    }
}

/// Resim ve küçültülmüş hâlleri (yarı, çeyrek …)
#[derive(Debug)]
pub struct Sprite { pub w: f32, pub h: f32, pub mips: Vec<Pixmap> }
impl Sprite {
    pub fn new(p: Pixmap) -> Self {
        let (w, h) = (p.width() as f32, p.height() as f32);
        let mut mips = vec![p];
        while let Some(p) = mips.last().filter(|p| p.width() > 32 && p.height() > 32) {
            let (w, h) = (p.width() / 2, p.height() / 2);
            let Some(mut q) = Pixmap::new(w, h) else { break };
            let (src, sw) = (p.data(), p.width() as usize * 4);
            for (y, row) in q.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
                let (a, b) = (&src[2 * y * sw..], &src[(2 * y + 1) * sw..]);
                for (x, o) in row.iter_mut().enumerate() {
                    let i = x / 4 * 8 + x % 4;
                    *o = ((a[i] as u16 + a[i + 4] as u16 + b[i] as u16 + b[i + 4] as u16 + 2) / 4) as u8;
                }
            }
            mips.push(q);
        }
        Self { w, h, mips }
    }
    /// `scale`: resim pikselinin ekrandaki boyu
    fn level(&self, scale: f32) -> &Pixmap {
        let n = (1.0 / scale.max(1e-4)).log2().floor().clamp(0.0, self.mips.len() as f32 - 1.0) as usize;
        &self.mips[n]
    }
}

#[derive(Clone, Debug)]
pub enum What {
    Fill(Arc<Path>, Ink, bool),
    /// Bir pikselden ince çizgiler çizilirken kalınlaştırılır
    Line(Arc<Path>, Ink, sk::Stroke),
    Text { t: Arc<str>, face: u16, size: f32, spacing: f32, c: Rgba },
    Image(Arc<Sprite>, [f32; 4], f32, bool),
    /// Kırpma ve saydamlık öbeği; `Pop` ile biter
    Push(Option<(Arc<Path>, bool, bool)>, f32),
    Pop,
}
/// Bir çizim komutu. `b`: svg'nin alanında kapladığı yer
#[derive(Clone, Debug)]
pub struct Op { pub id: (Id, u8), pub at: Transform, pub b: R, pub what: What }
impl Op {
    fn same(&self, o: &Op) -> bool {
        self.id == o.id && self.at == o.at && match (&self.what, &o.what) {
            (What::Fill(a, i, e), What::Fill(b, j, f)) => Arc::ptr_eq(a, b) && e == f && i.same(j),
            (What::Line(a, i, e), What::Line(b, j, f)) => Arc::ptr_eq(a, b) && e == f && i.same(j),
            (What::Text { t, face, size, spacing, c }, What::Text { t: t2, face: f2, size: s2, spacing: p2, c: c2 }) => t == t2 && face == f2 && size == s2 && spacing == p2 && c == c2,
            (What::Image(a, r, k, s), What::Image(b, q, l, z)) => Arc::ptr_eq(a, b) && r == q && k == l && s == z,
            (What::Push(a, k), What::Push(b, l)) => k == l && match (a, b) { (None, None) => true, (Some(a), Some(b)) => Arc::ptr_eq(&a.0, &b.0) && a.1 == b.1, _ => false },
            (What::Pop, What::Pop) => true,
            _ => false,
        }
    }
}
/// Bir <svg> öğesinin çizimi; `w`, `h`: css pikseli olarak alanı
#[derive(Debug, Default)]
pub struct Art { pub ops: Vec<Op>, pub w: f32, pub h: f32 }
impl Art {
    /// Eskisinden farklı görünen yerler (svg alanında)
    pub fn diff(&self, old: &Art, f: &mut dyn FnMut(R)) {
        if (self.w, self.h) != (old.w, old.h) { return f(R::new(0.0, 0.0, self.w.max(old.w), self.h.max(old.h))) }
        let (a, b) = (&old.ops, &self.ops);
        let mut i = 0;
        while i < a.len().min(b.len()) && a[i].same(&b[i]) { i += 1 }
        if i == a.len() && i == b.len() { return }
        let (mut e, mut g) = (a.len(), b.len());
        while e > i && g > i && a[e - 1].same(&b[g - 1]) { e -= 1; g -= 1 }
        let (a, b) = (&a[i..e], &b[i..g]);
        // Öbek değişince içindekilerin hepsi yenilenir: sınırı içindekilerin toplamıdır
        if a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.id == y.id) {
            for (x, y) in a.iter().zip(b) { if !x.same(y) { f(x.b); f(y.b) } }
            return;
        }
        let (ka, kb): (HashMap<_, _>, HashMap<_, _>) = (a.iter().enumerate().map(|(i, o)| (o.id, i)).collect(), b.iter().enumerate().map(|(i, o)| (o.id, i)).collect());
        let mut last = 0;
        for o in a {
            match kb.get(&o.id) {
                None => f(o.b),
                Some(j) => { if !o.same(&b[*j]) { f(o.b); f(b[*j].b) } else if *j < last { f(o.b) } last = last.max(*j) }
            }
        }
        for o in b { if !ka.contains_key(&o.id) { f(o.b) } }
    }
    /// Noktadaki öğeler, en üstteki başta
    pub fn hits(&self, x: f32, y: f32) -> Vec<Id> {
        // Şekil, nokta tek bir pikselin ortasına gelecek biçimde çizilip bakılır
        let on = |p: &Path, at: Transform, line: Option<&sk::Stroke>, even: bool| Pixmap::new(1, 1).is_some_and(|mut q| {
            let (t, ink) = (at.post_translate(0.5 - x, 0.5 - y), sk::Paint::default());
            match line { Some(s) => q.stroke_path(p, &ink, s, t, None), None => q.fill_path(p, &ink, rule(even), t, None) }
            q.data()[3] > 40
        });
        let (mut out, mut skip) = (vec![], 0u32);
        for o in &self.ops {
            match &o.what {
                What::Push(c, _) => if skip > 0 || !o.b.has(x, y) || c.as_ref().is_some_and(|c| !on(&c.0, o.at, None, c.1)) { skip += 1 },
                What::Pop => skip = skip.saturating_sub(1),
                _ if skip > 0 || !o.b.has(x, y) => {}
                What::Fill(p, _, even) => if on(p, o.at, None, *even) { out.push(o.id.0) },
                What::Line(p, _, s) => if on(p, o.at, Some(s), false) { out.push(o.id.0) },
                _ => out.push(o.id.0),
            }
        }
        out.reverse();
        out
    }
    /// `pm`: ekranın bir bölümü; `m`: svg alanından o bölümün piksellerine
    pub fn draw(&self, pm: &mut Pixmap, m: Transform, sh: &mut Shaper) {
        struct Layer { pm: Option<(Pixmap, i32, i32, bool)>, mask: Option<sk::Mask>, m: Transform, op: f32 }
        let mut st: Vec<Layer> = vec![];
        let mut skip = 0u32;
        for o in &self.ops {
            if skip > 0 { match o.what { What::Push(..) => skip += 1, What::Pop => skip -= 1, _ => {} } continue }
            let base = st.last().map_or(m, |l| l.m);
            let (cw, ch) = { let p = st.iter().rev().find_map(|l| l.pm.as_ref()).map_or(&*pm, |p| &p.0); (p.width() as f32, p.height() as f32) };
            let b = moved(&o.b, &base);
            let seen = b.x < cw && b.y < ch && b.x + b.w > 0.0 && b.y + b.h > 0.0;
            match &o.what {
                What::Push(clip, op) => {
                    if !seen { skip = 1; continue }
                    let q = b.and(&R::new(0.0, 0.0, cw, ch));
                    let (x0, y0, x1, y1) = (q.x.floor(), q.y.floor(), (q.x + q.w).ceil(), (q.y + q.h).ceil());
                    let (w, h) = ((x1 - x0).max(1.0) as u32, (y1 - y0).max(1.0) as u32);
                    let old = st.last().and_then(|l| l.mask.clone());
                    let mut l = Layer { pm: None, mask: old, m: base, op: *op };
                    let rect = clip.as_ref().is_none_or(|c| c.2);
                    if *op < 0.999 || rect && clip.is_some() {
                        // Dik dörtgen kırpma ve saydam öbek kendi küçük tuvaline çizilir
                        let Some(mut n) = Pixmap::new(w, h) else { skip = 1; continue };
                        let solid = *op >= 0.999;
                        if solid {
                            let src = st.iter().rev().find_map(|l| l.pm.as_ref()).map_or(&*pm, |p| &p.0);
                            copy(src, &mut n, x0 as i32, y0 as i32);
                        }
                        l.pm = Some((n, x0 as i32, y0 as i32, solid));
                        l.m = base.post_translate(-x0, -y0);
                        l.mask = l.mask.and_then(|m| { let mut n = sk::Mask::new(w, h)?; for y in 0..h as usize { let s = (y + y0 as usize) * m.width() as usize + x0 as usize; n.data_mut()[y * w as usize..(y + 1) * w as usize].copy_from_slice(&m.data()[s..s + w as usize]); } Some(n) });
                    }
                    if let Some((p, even, _)) = clip.as_ref().filter(|_| !rect) {
                        let (w, h) = l.pm.as_ref().map_or((cw as u32, ch as u32), |p| (p.0.width(), p.0.height()));
                        let (rule, t) = (rule(*even), o.at.post_concat(l.m));
                        match &mut l.mask {
                            Some(m) => m.intersect_path(p, rule, true, t),
                            None => { let Some(mut m) = sk::Mask::new(w, h) else { skip = 1; continue }; m.fill_path(p, rule, true, t); l.mask = Some(m) }
                        }
                    }
                    st.push(l);
                }
                What::Pop => {
                    let Some(l) = st.pop() else { continue };
                    let Some((n, x, y, solid)) = l.pm else { continue };
                    let mask = st.last().and_then(|l| l.mask.clone());
                    let to = st.iter_mut().rev().find_map(|l| l.pm.as_mut()).map_or(&mut *pm, |p| &mut p.0);
                    if solid { paste(&n, to, x, y) } else {
                        let q = sk::PixmapPaint { opacity: l.op, ..Default::default() };
                        to.draw_pixmap(x, y, n.as_ref(), &q, Transform::identity(), mask.as_ref());
                    }
                }
                _ if !seen => {}
                what => {
                    let t = o.at.post_concat(base);
                    let mask = st.last().and_then(|l| l.mask.as_ref()).cloned();
                    let to = st.iter_mut().rev().find_map(|l| l.pm.as_mut()).map_or(&mut *pm, |p| &mut p.0);
                    match what {
                        What::Fill(p, ink, even) => if let Some(q) = ink.paint() { to.fill_path(p, &q, rule(*even), t, mask.as_ref()) },
                        What::Line(p, ink, s) => if let Some(q) = ink.paint() { to.stroke_path(p, &q, s, t, mask.as_ref()) },
                        What::Text { t: x, face, size, spacing, c } => {
                            if t.kx.abs() + t.ky.abs() < 1e-4 && t.sx > 0.0 && (t.sx - t.sy).abs() < 1e-3 * t.sx && size * t.sx < 400.0 {
                                glyphs(to, sh, x, *face, size * t.sx, spacing * t.sx, t.tx, t.ty, *c, mask.as_ref());
                            } else if let (Some(p), Some(q)) = (sh.outline(*face, *size, x), Ink::Flat(*c).paint()) { to.fill_path(&p, &q, sk::FillRule::Winding, t, mask.as_ref()) }
                        }
                        What::Image(s, r, op, smooth) => {
                            let (kx, ky) = (r[2] / s.w, r[3] / s.h);
                            let z = scale_of(&t);
                            let p = s.level((kx.abs().max(ky.abs())) * z);
                            let (mx, my) = (s.w / p.width() as f32, s.h / p.height() as f32);
                            let quality = if *smooth { sk::FilterQuality::Bilinear } else { sk::FilterQuality::Nearest };
                            let q = sk::Paint { shader: sk::Pattern::new(p.as_ref(), sk::SpreadMode::Pad, quality, *op, Transform::from_row(kx * mx, 0.0, 0.0, ky * my, r[0], r[1])), anti_alias: true, ..Default::default() };
                            if let Some(b) = sk::Rect::from_xywh(r[0], r[1], r[2], r[3]) { to.fill_path(&PathBuilder::from_rect(b), &q, sk::FillRule::Winding, t, mask.as_ref()) }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
fn rule(even: bool) -> sk::FillRule {
    if even { sk::FillRule::EvenOdd } else { sk::FillRule::Winding }
}
fn copy(src: &Pixmap, to: &mut Pixmap, x: i32, y: i32) {
    let (w, h, sw) = (to.width() as usize * 4, to.height() as usize, src.width() as usize * 4);
    for i in 0..h { let s = (i + y as usize) * sw + x as usize * 4; to.data_mut()[i * w..(i + 1) * w].copy_from_slice(&src.data()[s..s + w]) }
}
fn paste(src: &Pixmap, to: &mut Pixmap, x: i32, y: i32) {
    let (w, h, tw) = (src.width() as usize * 4, src.height() as usize, to.width() as usize * 4);
    for i in 0..h { let s = (i + y as usize) * tw + x as usize * 4; to.data_mut()[s..s + w].copy_from_slice(&src.data()[i * w..(i + 1) * w]) }
}
/// Harfleri hazır şekillerinden basar
#[allow(clippy::too_many_arguments)]
fn glyphs(pm: &mut Pixmap, sh: &mut Shaper, t: &str, face: u16, px: f32, spacing: f32, x: f32, y: f32, c: Rgba, mask: Option<&sk::Mask>) {
    if px < 1.0 || c.3 == 0 { return }
    let (w, h) = (pm.width() as i64, pm.height() as i64);
    let (by, mut x) = (y.round() as i64, x);
    let d = pm.data_mut();
    let mut last = None;
    for ch in t.chars() {
        let g = sh.glyph(face, ch);
        x += sh.near(last.replace(g), g) * px;
        if g.id != 0 && ch != ' ' && x < w as f32 + px && x > -px * 3.0 {
            let q = (x * 4.0).round() as i64;
            let b = sh.bitmap(g, px, q.rem_euclid(4) as u8);
            let (gx, gy) = (q.div_euclid(4) + b.x as i64, by + b.y as i64);
            for row in 0..b.h as i64 {
                let yy = gy + row;
                if yy < 0 || yy >= h { continue }
                for col in 0..b.w as i64 {
                    let xx = gx + col;
                    let at = (row * b.w as i64 + col) as usize;
                    let a = b.a[at] as u32;
                    if a == 0 || xx < 0 || xx >= w { continue }
                    let i = (yy * w + xx) as usize;
                    let a = a * c.3 as u32 / 255 * mask.map_or(255, |m| m.data()[i] as u32) / 255;
                    let p = &mut d[i * 4..i * 4 + 4];
                    let c = b.ink(at, c);
                    for (v, s) in p.iter_mut().zip([c.0, c.1, c.2, 255]) { *v = ((s as u32 * a + *v as u32 * (255 - a) + 127) / 255) as u8 }
                }
            }
        }
        x += g.adv * px + spacing;
    }
}
/// Dönüşümün ortalama büyütmesi
pub fn scale_of(t: &Transform) -> f32 {
    (t.sx * t.sy - t.kx * t.ky).abs().sqrt()
}
/// Kutunun dönüşümden sonra kapladığı yer
pub fn moved(r: &R, t: &Transform) -> R {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (x, y) in [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)] {
        let (a, b) = (t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty);
        (x0, y0, x1, y1) = (x0.min(a), y0.min(b), x1.max(a), y1.max(b));
    }
    if x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite() { R::new(x0, y0, x1 - x0, y1 - y0) } else { R::default() }
}
fn join(a: Option<R>, b: R) -> Option<R> {
    let Some(a) = a else { return Some(b) };
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Some(R::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y))
}

// ---- okuma ----

/// Sayılar; ayraç boşluk, virgül ya da işaret olabilir
struct Nums<'a> { s: &'a [u8], i: usize }
impl<'a> Nums<'a> {
    fn new(s: &'a str) -> Self { Self { s: s.as_bytes(), i: 0 } }
    fn skip(&mut self) { while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') { self.i += 1 } }
    fn next(&mut self) -> Option<f32> {
        self.skip();
        let (s, a) = (self.s, self.i);
        let mut i = a;
        if matches!(s.get(i), Some(b'+' | b'-')) { i += 1 }
        let d = i;
        while s.get(i).is_some_and(u8::is_ascii_digit) { i += 1 }
        if s.get(i) == Some(&b'.') { i += 1; while s.get(i).is_some_and(u8::is_ascii_digit) { i += 1 } }
        if i == d || i == d + 1 && s[d] == b'.' { return None }
        if matches!(s.get(i), Some(b'e' | b'E')) {
            let mut j = i + 1;
            if matches!(s.get(j), Some(b'+' | b'-')) { j += 1 }
            if s.get(j).is_some_and(u8::is_ascii_digit) { while s.get(j).is_some_and(u8::is_ascii_digit) { j += 1 } i = j }
        }
        self.i = i;
        std::str::from_utf8(&s[a..i]).ok()?.parse().ok().filter(|v: &f32| v.is_finite())
    }
    /// Yay bayrağı: "0" ya da "1", ayraçsız da yazılabilir
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c { b'0' => Some(false), b'1' => Some(true), _ => None }
    }
}
pub fn list(s: &str) -> Vec<f32> {
    let mut n = Nums::new(s);
    std::iter::from_fn(|| n.next()).collect()
}
/// `d` özniteliği. Bozuk yerde durur, oraya kadarı çizilir.
pub fn path(d: &str) -> Option<Path> {
    let mut p = PathBuilder::new();
    let mut n = Nums::new(d);
    let (mut x, mut y, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32);
    let (mut last, mut cx, mut cy) = (b' ', 0f32, 0f32);
    let mut open = false;
    loop {
        n.skip();
        let Some(c) = d.as_bytes().get(n.i).copied() else { break };
        let c = if c.is_ascii_alphabetic() { n.i += 1; c } else { match last { b'm' => b'l', b'M' => b'L', b'z' | b'Z' | b' ' => break, c => c } };
        let rel = c.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        macro_rules! g { () => { match n.next() { Some(v) => v, None => break } } }
        // Kapanıştan sonra taşımasız devam eden yol yeni bir parça başlatır
        if !open && !matches!(c, b'm' | b'M' | b'z' | b'Z') { p.move_to(x, y); (sx, sy) = (x, y); open = true }
        match c.to_ascii_uppercase() {
            b'M' => { (x, y) = (ox + g!(), oy + g!()); (sx, sy) = (x, y); p.move_to(x, y); open = true }
            b'L' => { (x, y) = (ox + g!(), oy + g!()); p.line_to(x, y) }
            b'H' => { x = ox + g!(); p.line_to(x, y) }
            b'V' => { y = oy + g!(); p.line_to(x, y) }
            b'C' => { let (a, b, e, f) = (ox + g!(), oy + g!(), ox + g!(), oy + g!()); (x, y) = (ox + g!(), oy + g!()); p.cubic_to(a, b, e, f, x, y); (cx, cy) = (e, f) }
            b'S' => {
                let (a, b) = if matches!(last.to_ascii_uppercase(), b'C' | b'S') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) };
                let (e, f) = (ox + g!(), oy + g!());
                (x, y) = (ox + g!(), oy + g!());
                p.cubic_to(a, b, e, f, x, y);
                (cx, cy) = (e, f)
            }
            b'Q' => { let (a, b) = (ox + g!(), oy + g!()); (x, y) = (ox + g!(), oy + g!()); p.quad_to(a, b, x, y); (cx, cy) = (a, b) }
            b'T' => {
                let (a, b) = if matches!(last.to_ascii_uppercase(), b'Q' | b'T') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) };
                (x, y) = (ox + g!(), oy + g!());
                p.quad_to(a, b, x, y);
                (cx, cy) = (a, b)
            }
            b'A' => {
                let (rx, ry, rot) = (g!(), g!(), g!());
                let (Some(big), Some(sweep)) = (n.flag(), n.flag()) else { break };
                let (tx, ty) = (ox + g!(), oy + g!());
                arc(&mut p, (x, y), (rx, ry), rot, big, sweep, (tx, ty));
                (x, y) = (tx, ty)
            }
            b'Z' => { if open { p.close(); (x, y) = (sx, sy); open = false } }
            _ => break,
        }
        last = c;
    }
    p.finish()
}
/// SVG yayı, üçüncü derece eğrilerle (çeyrek çember başına bir eğri)
fn arc(p: &mut PathBuilder, a: (f32, f32), r: (f32, f32), rot: f32, big: bool, sweep: bool, b: (f32, f32)) {
    let (ax, ay, bx, by) = (a.0 as f64, a.1 as f64, b.0 as f64, b.1 as f64);
    let (mut rx, mut ry) = (r.0.abs() as f64, r.1.abs() as f64);
    if rx < 1e-9 || ry < 1e-9 || (ax, ay) == (bx, by) { if (ax, ay) != (bx, by) { p.line_to(b.0, b.1) } return }
    let (s, c) = (rot as f64).to_radians().sin_cos();
    let (dx, dy) = ((ax - bx) / 2.0, (ay - by) / 2.0);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let l = (x1 / rx).powi(2) + (y1 / ry).powi(2);
    if l > 1.0 { rx *= l.sqrt(); ry *= l.sqrt() }
    let q = ((rx * ry).powi(2) - (rx * y1).powi(2) - (ry * x1).powi(2)) / ((rx * y1).powi(2) + (ry * x1).powi(2));
    let q = q.max(0.0).sqrt() * if big == sweep { -1.0 } else { 1.0 };
    let (cx1, cy1) = (q * rx * y1 / ry, -q * ry * x1 / rx);
    let (cx, cy) = (c * cx1 - s * cy1 + (ax + bx) / 2.0, s * cx1 + c * cy1 + (ay + by) / 2.0);
    let t0 = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx);
    let mut d = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx) - t0;
    let tau = std::f64::consts::TAU;
    if sweep && d < 0.0 { d += tau } else if !sweep && d > 0.0 { d -= tau }
    let n = (d.abs() / (tau / 4.0) - 1e-6).ceil().max(1.0) as usize;
    let h = d / n as f64;
    let k = 4.0 / 3.0 * (h / 4.0).tan();
    let at = |x: f64, y: f64| ((cx + c * rx * x - s * ry * y) as f32, (cy + s * rx * x + c * ry * y) as f32);
    for i in 0..n {
        let (t, u) = (t0 + h * i as f64, t0 + h * (i + 1) as f64);
        let ((s0, c0), (s1, c1)) = (t.sin_cos(), u.sin_cos());
        let (m, o) = (at(c0 - k * s0, s0 + k * c0), at(c1 + k * s1, s1 - k * c1));
        let e = if i + 1 == n { b } else { at(c1, s1) };
        p.cubic_to(m.0, m.1, o.0, o.1, e.0, e.1);
    }
}
/// `transform` özniteliği ve CSS dönüşümü
pub fn transform(s: &str) -> Transform {
    let mut t = Transform::identity();
    let mut r = s;
    while let Some((f, rest)) = r.split_once('(') {
        let Some((a, rest)) = rest.split_once(')') else { break };
        r = rest;
        // CSS'te açı birimleri de yazılabilir
        let turn = |x: &str| if x.contains("turn") { 360.0 } else if x.contains("grad") { 0.9 } else if x.contains("rad") { 180.0 / std::f32::consts::PI } else { 1.0 };
        let v: Vec<f32> = a.split([',', ' ']).filter(|x| !x.is_empty()).filter_map(|x| Nums::new(x).next().map(|v| v * turn(x))).collect();
        let g = |i: usize| v.get(i).copied();
        let m = match f.trim().trim_start_matches(',').trim() {
            "matrix" if v.len() >= 6 => Transform::from_row(v[0], v[1], v[2], v[3], v[4], v[5]),
            "translate" | "translate3d" => Transform::from_translate(g(0).unwrap_or(0.0), g(1).unwrap_or(0.0)),
            "translateX" => Transform::from_translate(g(0).unwrap_or(0.0), 0.0),
            "translateY" => Transform::from_translate(0.0, g(0).unwrap_or(0.0)),
            "scale" | "scale3d" => { let x = g(0).unwrap_or(1.0); Transform::from_scale(x, g(1).unwrap_or(x)) }
            "scaleX" => Transform::from_scale(g(0).unwrap_or(1.0), 1.0),
            "scaleY" => Transform::from_scale(1.0, g(0).unwrap_or(1.0)),
            "rotate" | "rotateZ" => { let (a, x, y) = (g(0).unwrap_or(0.0), g(1).unwrap_or(0.0), g(2).unwrap_or(0.0)); let (s, c) = a.to_radians().sin_cos(); Transform::from_translate(x, y).pre_concat(Transform::from_row(c, s, -s, c, 0.0, 0.0)).pre_translate(-x, -y) }
            "skewX" => Transform::from_row(1.0, 0.0, g(0).unwrap_or(0.0).to_radians().tan(), 1.0, 0.0, 0.0),
            "skewY" => Transform::from_row(1.0, g(0).unwrap_or(0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0),
            _ => continue,
        };
        t = t.pre_concat(m);
    }
    t
}
/// Uzunluk; `base`: yüzdenin karşılığı, `em`: yazı boyu
fn len(s: &str, base: f32, em: f32) -> Option<f32> {
    let mut n = Nums::new(s);
    let v = n.next()?;
    Some(match s[n.i..].trim() { "%" => v * base / 100.0, "em" => v * em, "ex" => v * em / 2.0, "rem" => v * 16.0, "pt" => v * 4.0 / 3.0, "pc" => v * 16.0, "mm" => v * 96.0 / 25.4, "cm" => v * 96.0 / 2.54, "in" => v * 96.0, _ => v })
}
/// `url(#ad)` içindeki ad
fn link(s: &str) -> Option<&str> {
    let i = s.find("url(")? + 4;
    let v = s[i..].split(')').next()?.trim().trim_matches(['"', '\'']);
    Some(&v[v.find('#')? + 1..])
}
/// viewBox ve preserveAspectRatio: iç ölçüden (w, h) alanına
fn fit(vb: Option<&str>, par: Option<&str>, w: f32, h: f32) -> Transform {
    let v = vb.map(list).unwrap_or_default();
    if v.len() < 4 || v[2] <= 0.0 || v[3] <= 0.0 { return Transform::identity() }
    let (mut kx, mut ky) = (w / v[2], h / v[3]);
    let p = par.unwrap_or("xMidYMid");
    let (mut dx, mut dy) = (0.0, 0.0);
    if !p.contains("none") {
        let k = if p.contains("slice") { kx.max(ky) } else { kx.min(ky) };
        (kx, ky) = (k, k);
        let f = |min: bool, max: bool, free: f32| if min { 0.0 } else if max { free } else { free / 2.0 };
        (dx, dy) = (f(p.contains("xMin"), p.contains("xMax"), w - v[2] * k), f(p.contains("YMin"), p.contains("YMax"), h - v[3] * k));
    }
    Transform::from_row(kx, 0.0, 0.0, ky, dx - v[0] * kx, dy - v[1] * ky)
}
/// <svg> öğesinin kendi ölçüsü (en, boy); yüzdeyle verilen yön belirsizdir
pub fn natural(d: &Dom, n: Id) -> (f32, f32) { let r = shape(d, n); (r.0, r.1) }
/// Boyu ve oranı: oranı yoksa 0, boyu belliyse 1, yalnızca oranı belliyse (eni kabı belirler) 2
pub fn shape(d: &Dom, n: Id) -> (f32, f32, u8) {
    let g = |k: &str| d.attr(n, k).filter(|v| !v.contains('%')).and_then(|v| len(v, 0.0, 16.0)).filter(|v| *v > 0.0);
    let v = d.attr(n, "viewBox").or_else(|| d.attr(n, "viewbox")).map(list).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    match (g("width"), g("height"), v) {
        (Some(w), Some(h), _) => (w, h, 1),
        (Some(w), None, Some(v)) => (w, w * v[3] / v[2], 1),
        (None, Some(h), Some(v)) => (h * v[2] / v[3], h, 1),
        (w, h, None) => (w.unwrap_or(300.0), h.unwrap_or(150.0), 0),
        (None, None, Some(v)) => (300.0, v[3] * 300.0 / v[2], 2),
    }
}

// ---- belgeden çizime ----

#[derive(Clone, Debug, PartialEq)]
enum Paint { None, Now, Flat(Rgba), Url(Arc<str>, Option<Rgba>) }
fn paint(v: &str) -> Option<Paint> {
    let v = v.trim();
    Some(match v {
        "none" | "transparent" => Paint::None,
        "currentColor" | "currentcolor" | "context-fill" | "context-stroke" => Paint::Now,
        v if v.contains("url(") => Paint::Url(link(v)?.into(), v.split_once(')').and_then(|x| css::color(x.1))),
        v => Paint::Flat(css::color(v)?),
    })
}
/// Alt öğelere geçen özellikler
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    color: Rgba, fill: Paint, stroke: Paint, fo: f32, so: f32, sw: f32, cap: u8, join: u8, miter: f32, dash: Arc<[f32]>, off: f32,
    even: bool, ceven: bool, visible: bool, anchor: u8, base: u8, size: f32, family: Arc<str>, weight: u16, italic: bool, spacing: f32, first: bool,
}
impl Look {
    /// Sayfanın CSS'inin <svg> öğesine verdiği görünüm
    pub fn from(s: &Style) -> Self {
        let p = |i: usize| s.svg[i].as_deref().and_then(paint);
        Self {
            color: s.color, fill: p(0).unwrap_or(Paint::Flat(Rgba(0, 0, 0, 255))), stroke: p(1).unwrap_or(Paint::None), fo: 1.0, so: 1.0, sw: 1.0, cap: 0, join: 0, miter: 4.0, dash: [].into(), off: 0.0,
            even: false, ceven: false, visible: s.visible, anchor: s.svg[2].as_deref().map_or(0, anchor), base: 0, size: s.size, family: s.family.clone(), weight: s.weight, italic: s.italic, spacing: s.spacing, first: false,
        }
    }
}
fn anchor(v: &str) -> u8 {
    match v.trim() { "middle" => 1, "end" => 2, _ => 0 }
}
/// Yalnızca öğenin kendisini ilgilendirenler
#[derive(Clone, Debug, PartialEq)]
struct Own { at: Transform, op: f32, shown: bool, clip: Option<Arc<str>>, stop: (Rgba, f32) }

/// Bir öğenin saklanan hâli. Görünümü `seen` eskiyince yeniden okunur; yolu ancak biçimi değişince
struct Known { seen: u32, up: Rc<Look>, look: Rc<Look>, own: Rc<Own>, path: Option<Option<Arc<Path>>>, wide: Option<(Vec<f32>, Arc<Path>)>, img: Option<Arc<Sprite>>, runs: Option<(Rc<Look>, Rc<Vec<Run>>)> }
type Clip = Option<(Arc<Path>, bool, bool)>;
/// Sayfanın bütün <svg> öğeleri için saklananlar
#[derive(Default)]
pub struct Memo {
    now: u32,
    known: HashMap<Id, Known>,
    fades: HashMap<Id, Option<(Arc<Fade>, Transform, bool)>>,
    tiles: HashMap<Id, Option<(Arc<Pixmap>, Transform)>>,
    clips: HashMap<Id, (Transform, Clip)>,
}
impl Memo {
    /// Sayfanın CSS'i ya da svg dışındaki belge değişmiş olabilir: görünümler yeniden okunur
    pub fn age(&mut self) {
        self.now += 1;
    }
    /// Düğüm değişti. `attr`: yalnızca bu özniteliği
    pub fn forget(&mut self, d: &Dom, n: Id, attr: Option<&str>) {
        let shape = |a: &str| matches!(a, "d" | "x" | "y" | "width" | "height" | "r" | "rx" | "ry" | "cx" | "cy" | "x1" | "y1" | "x2" | "y2" | "points" | "href" | "xlink:href");
        match attr {
            None => drop(self.known.remove(&n)),
            Some(a) => if let Some(k) = self.known.get_mut(&n) {
                k.seen = 0;
                if shape(a) { (k.path, k.wide, k.img) = (None, None, None) }
            },
        }
        // Yazının parçaları üstteki <text> öğesinde, geçiş ve kırpmanınkiler kendi öğesinde saklanır
        let mut x = Some(n);
        while let Some(i) = x {
            match d.tag(i) {
                "svg" => break,
                "text" => if let Some(k) = self.known.get_mut(&i) { k.runs = None },
                "stop" | "linearGradient" | "radialGradient" => self.fades.clear(),
                "clipPath" => drop(self.clips.remove(&i)),
                "pattern" => drop(self.tiles.remove(&i)),
                _ => {}
            }
            x = d.nodes[i].parent;
        }
    }
    pub fn gone(&mut self, n: Id) {
        self.known.remove(&n);
        self.fades.remove(&n);
        self.clips.remove(&n);
        self.tiles.remove(&n);
    }
}

pub struct Maker<'a> {
    pub dom: &'a Dom,
    pub css: &'a Cascade,
    pub vars: Arc<HashMap<Arc<str>, Arc<str>>>,
    pub sh: &'a mut Shaper,
    pub memo: &'a mut Memo,
    pub byid: &'a mut dyn FnMut(&str) -> Option<Id>,
    /// Resim (adres); None: daha yüklenmedi, istendi
    pub pic: &'a mut dyn FnMut(&str) -> Option<Arc<Sprite>>,
    /// Bir svg biriminin ekrandaki pikseli (yaklaşık)
    pub k: f32,
    /// <svg> öğesinin sayfadan aldığı görünüm
    pub base: Rc<Look>,
    ops: Vec<Op>,
    left: u32,
    uses: Vec<Id>,
}
const QUIET: [&str; 16] = ["defs", "symbol", "clipPath", "mask", "pattern", "marker", "linearGradient", "radialGradient", "filter", "title", "desc", "metadata", "style", "script", "stop", "foreignObject"];

impl<'a> Maker<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(dom: &'a Dom, css: &'a Cascade, vars: Arc<HashMap<Arc<str>, Arc<str>>>, sh: &'a mut Shaper, memo: &'a mut Memo, byid: &'a mut dyn FnMut(&str) -> Option<Id>, pic: &'a mut dyn FnMut(&str) -> Option<Arc<Sprite>>, k: f32, base: Rc<Look>) -> Self {
        Self { dom, css, vars, sh, memo, byid, pic, k, base, ops: vec![], left: 40_000, uses: vec![] }
    }
    /// <svg> öğesinin çizimi. `w`, `h`: sayfadaki boyu. Kendi saydamlığını ve yerini sayfadaki kutusu uygular
    pub fn art(mut self, n: Id, w: f32, h: f32) -> Art {
        let base = self.base.clone();
        let look = self.known(n, &base).0;
        let t = fit(self.dom.attr(n, "viewBox").or_else(|| self.dom.attr(n, "viewbox")), self.dom.attr(n, "preserveAspectRatio"), w, h);
        let vb = self.dom.attr(n, "viewBox").map(list).filter(|v| v.len() == 4).map_or((w, h), |v| (v[2], v[3]));
        self.kids(n, &look, t, vb, 1.0, 0);
        Art { ops: self.ops, w, h }
    }

    fn known(&mut self, n: Id, up: &Rc<Look>) -> (Rc<Look>, Rc<Own>) {
        let now = self.memo.now + 1;
        if let Some(k) = self.memo.known.get(&n) { if k.seen == now && (Rc::ptr_eq(&k.up, up) || *k.up == **up) { return (k.look.clone(), k.own.clone()) } }
        let d = self.dom;
        let mut l = (**up).clone();
        let mut o = Own { at: Transform::identity(), op: 1.0, shown: true, clip: None, stop: (Rgba(0, 0, 0, 255), 1.0) };
        if let Data::Elem { attrs, .. } = &d.nodes[n].data {
            let style = attrs.iter().find(|a| a.0 == "style").map(|a| css::declarations(&a.1)).unwrap_or_default();
            // Yazı boyu önce: em birimleri ona bağlı
            let rules = self.css.raw(d, n);
            let all: Vec<(&str, &str, bool)> = attrs.iter().filter(|a| a.0 != "style").map(|a| (a.0.as_str(), a.1.as_str(), false)).chain(rules.iter().map(|r| (&*r.0, &*r.1, true))).chain(style.iter().map(|r| (&*r.0, &*r.1, true))).collect();
            for size in [true, false] {
                for (k, v, css) in &all {
                    if (matches!(*k, "font-size" | "font")) != size { continue }
                    if matches!(*k, "d" | "points" | "href" | "xlink:href") { continue }
                    if v.contains("var(") { if let Some(v) = css::vars(v, &self.vars) { put(&mut l, &mut o, up, k, v.trim(), *css) } } else { put(&mut l, &mut o, up, k, v.trim(), *css) }
                }
            }
        }
        // Aynı görünüm aynı nesneyle sürer: alt öğeler yeniden hesaplanmaz
        let k = match self.memo.known.entry(n) {
            std::collections::hash_map::Entry::Occupied(e) => { let k = e.into_mut(); if *k.look != l { k.look = Rc::new(l) } if *k.own != o { k.own = Rc::new(o) } k }
            std::collections::hash_map::Entry::Vacant(e) => e.insert(Known { seen: 0, up: up.clone(), look: Rc::new(l), own: Rc::new(o), path: None, wide: None, img: None, runs: None }),
        };
        (k.up, k.seen) = (up.clone(), now);
        (k.look.clone(), k.own.clone())
    }

    fn kids(&mut self, n: Id, l: &Rc<Look>, at: Transform, vp: (f32, f32), op: f32, depth: u32) {
        let d = self.dom;
        for k in &d.nodes[n].kids { if d.is_elem(*k) { self.node(*k, l, at, vp, op, depth + 1) } }
    }

    fn node(&mut self, n: Id, up: &Rc<Look>, at: Transform, vp: (f32, f32), fade: f32, depth: u32) {
        let d = self.dom;
        let tag = d.tag(n);
        if self.left == 0 || depth > 200 || QUIET.contains(&tag) { return }
        self.left -= 1;
        let (l, o) = self.known(n, up);
        if !o.shown || o.op <= 0.001 { return }
        let at = at.pre_concat(o.at);
        let solid = o.op >= 0.999;
        let group = matches!(tag, "g" | "a" | "svg" | "use" | "switch" | "text");
        // Tek parçalı öbeğin saydamlığı doğrudan rengine işlenir
        let one = !group || tag == "text" || group && self.single(n);
        let clip = o.clip.clone().and_then(|c| self.clip(&c, n, &l));
        let push = clip.is_some() || !solid && !one;
        let from = self.ops.len();
        if push { self.ops.push(Op { id: (n, 0), at, b: R::default(), what: What::Push(clip.clone().flatten(), if one { 1.0 } else { o.op }) }) }
        // Boş kırpma alanı her şeyi gizler
        if clip.as_ref().is_some_and(|c| c.is_none()) { self.ops.truncate(from); return }
        let op = if one { fade * o.op } else { fade };
        match tag {
            "g" | "a" | "switch" => self.kids(n, &l, at, vp, op, depth),
            "svg" => {
                let g = |k: &str, b: f32, z: f32| d.attr(n, k).and_then(|v| len(v, b, l.size)).unwrap_or(z);
                let (w, h) = (g("width", vp.0, vp.0), g("height", vp.1, vp.1));
                let t = at.pre_translate(g("x", vp.0, 0.0), g("y", vp.1, 0.0)).pre_concat(fit(d.attr(n, "viewBox"), d.attr(n, "preserveAspectRatio"), w, h));
                self.kids(n, &l, t, (w, h), op, depth);
            }
            "use" => {
                let to = d.attr(n, "href").or_else(|| d.attr(n, "xlink:href")).and_then(|h| h.strip_prefix('#')).and_then(|h| (self.byid)(h));
                if let Some(t) = to.filter(|t| !self.uses.contains(t) && self.uses.len() < 8) {
                    self.uses.push(t);
                    let g = |k: &str, b: f32| d.attr(n, k).and_then(|v| len(v, b, l.size));
                    let at = at.pre_translate(g("x", vp.0).unwrap_or(0.0), g("y", vp.1).unwrap_or(0.0));
                    if matches!(d.tag(t), "symbol" | "svg") {
                        let (l, _) = self.known(t, &l);
                        let (w, h) = (g("width", vp.0).unwrap_or(vp.0), g("height", vp.1).unwrap_or(vp.1));
                        self.kids(t, &l, at.pre_concat(fit(d.attr(t, "viewBox"), d.attr(t, "preserveAspectRatio"), w, h)), (w, h), op, depth);
                    } else { self.node(t, &l, at, vp, op, depth + 1) }
                    self.uses.pop();
                }
            }
            "text" => self.text(n, &l, at, vp, op),
            "image" => self.image(n, &l, at, vp, op),
            _ => if l.visible { if let Some(p) = self.shape(n, &l, vp) { self.draw(n, &p, &l, at, op) } },
        }
        if push {
            // Öbeğin kapladığı yer: içindekilerin toplamı, kırpma alanıyla sınırlı
            let mut b = self.ops[from + 1..].iter().fold(None, |a, o| join(a, o.b));
            if let (Some(r), Some(Some(c))) = (&mut b, &clip) { let q = c.0.bounds(); *r = r.and(&moved(&R::new(q.x(), q.y(), q.width(), q.height()), &at)) }
            match b {
                Some(b) if b.w > 0.0 && b.h > 0.0 => {
                    self.ops[from].b = b;
                    // İçindeki parçalar kırpma alanının dışını yenilemesin
                    for o in &mut self.ops[from + 1..] { o.b = o.b.and(&b) }
                    self.ops.push(Op { id: (n, 1), at, b: R::default(), what: What::Pop });
                }
                _ => self.ops.truncate(from),
            }
        }
    }
    /// Öbeğin çizilecek tek bir parçası mı var
    fn single(&self, n: Id) -> bool {
        let d = self.dom;
        let mut l = d.elem_kids(n).filter(|k| !QUIET.contains(&d.tag(*k)));
        match (l.next(), l.next()) {
            (None, _) => true,
            // Hem dolgusu hem çizgisi olan şeklin iki parçası üst üste biner
            (Some(k), None) => if matches!(d.tag(k), "g" | "a") { self.single(k) } else { matches!(d.tag(k), "image" | "text") },
            _ => false,
        }
    }

    fn shape(&mut self, n: Id, l: &Look, vp: (f32, f32)) -> Option<Arc<Path>> {
        if let Some(Some(p)) = self.memo.known.get(&n).map(|k| &k.path) { return p.clone() }
        let d = self.dom;
        let diag = (vp.0 * vp.0 + vp.1 * vp.1).sqrt() / std::f32::consts::SQRT_2;
        let g = |k: &str, b: f32| d.attr(n, k).and_then(|v| len(v, b, l.size));
        let (x, y) = (|k: &str| g(k, vp.0).unwrap_or(0.0), |k: &str| g(k, vp.1).unwrap_or(0.0));
        let p = match d.tag(n) {
            "path" => d.attr(n, "d").and_then(path),
            "rect" => {
                let (a, b, w, h) = (x("x"), y("y"), x("width"), y("height"));
                let (rx, ry) = (g("rx", vp.0), g("ry", vp.1));
                let (rx, ry) = (rx.or(ry).unwrap_or(0.0).clamp(0.0, w.max(0.0) / 2.0), ry.or(rx).unwrap_or(0.0).clamp(0.0, h.max(0.0) / 2.0));
                if w <= 0.0 || h <= 0.0 { None } else if rx > 0.0 && ry > 0.0 { rounded(a, b, w, h, rx, ry) } else { sk::Rect::from_xywh(a, b, w, h).map(PathBuilder::from_rect) }
            }
            "circle" => { let r = g("r", diag).unwrap_or(0.0); if r > 0.0 { rounded(x("cx") - r, y("cy") - r, 2.0 * r, 2.0 * r, r, r) } else { None } }
            "ellipse" => { let (a, b) = (g("rx", vp.0), g("ry", vp.1)); let (a, b) = (a.or(b).unwrap_or(0.0), b.or(a).unwrap_or(0.0)); if a > 0.0 && b > 0.0 { rounded(x("cx") - a, y("cy") - b, 2.0 * a, 2.0 * b, a, b) } else { None } }
            "line" => { let mut p = PathBuilder::new(); p.move_to(x("x1"), y("y1")); p.line_to(x("x2"), y("y2")); p.finish() }
            "polyline" | "polygon" => {
                let v = list(d.attr(n, "points").unwrap_or(""));
                let mut p = PathBuilder::new();
                for (i, c) in v.chunks_exact(2).enumerate() { if i == 0 { p.move_to(c[0], c[1]) } else { p.line_to(c[0], c[1]) } }
                if d.tag(n) == "polygon" && v.len() >= 4 { p.close() }
                if v.len() >= 4 { p.finish() } else { None }
            }
            _ => None,
        }.map(Arc::new);
        // Yüzdeyle verilen ölçü alanın boyuna bağlıdır, saklanmaz
        let loose = !matches!(d.tag(n), "path" | "polygon" | "polyline") && matches!(&d.nodes[n].data, Data::Elem { attrs, .. } if attrs.iter().any(|a| a.1.ends_with('%')));
        if let Some(k) = self.memo.known.get_mut(&n).filter(|_| !loose) { k.path = Some(p.clone()) }
        p
    }

    /// Yolu dolgusu ve çizgisiyle listeye koyar
    fn draw(&mut self, n: Id, p: &Arc<Path>, l: &Look, at: Transform, op: f32) {
        let q = p.bounds();
        let b = R::new(q.x(), q.y(), q.width(), q.height());
        for part in if l.first { [2u8, 1] } else { [1, 2] } {
            if part == 1 {
                if q.width() <= 0.0 && q.height() <= 0.0 { continue }
                let Some(ink) = self.ink(&l.fill, l, l.fo * op, &b) else { continue };
                self.ops.push(Op { id: (n, 2), at, b: grown(moved(&b, &at), 1.0 / self.k), what: What::Fill(p.clone(), ink, l.even) });
            } else if l.sw > 0.0 {
                let Some(ink) = self.ink(&l.stroke, l, l.so * op, &b) else { continue };
                let s = sk::Stroke { width: l.sw, miter_limit: l.miter.max(1.0), line_cap: match l.cap { 1 => sk::LineCap::Round, 2 => sk::LineCap::Square, _ => sk::LineCap::Butt }, line_join: match l.join { 1 => sk::LineJoin::Round, 2 => sk::LineJoin::Bevel, _ => sk::LineJoin::Miter }, dash: if l.dash.is_empty() { None } else { sk::StrokeDash::new(l.dash.to_vec(), l.off) } };
                let z = scale_of(&at) * self.k;
                let far = l.sw / 2.0 * if l.join == 0 { l.miter.clamp(1.0, 4.0) } else { 1.5 };
                let b = grown(moved(&grown(b, far), &at), 1.0 / self.k);
                // Kalın çizginin dış hattı bir kez çıkarılır, sonra düz dolgu gibi çizilir
                if l.sw * z >= 1.0 {
                    if let Some(w) = self.wide(n, p, &s, l, z) { self.ops.push(Op { id: (n, 3), at, b, what: What::Fill(w, ink, false) }); }
                } else { self.ops.push(Op { id: (n, 3), at, b, what: What::Line(p.clone(), ink, s) }) }
            }
        }
    }
    fn wide(&mut self, n: Id, p: &Arc<Path>, s: &sk::Stroke, l: &Look, z: f32) -> Option<Arc<Path>> {
        // Yakınlaştırma iki katına çıkana dek aynı hat yeterince pürüzsüzdür
        let mut key = vec![l.sw, l.cap as f32, l.join as f32, l.miter, l.off, z.max(1e-3).log2().ceil(), Arc::as_ptr(p) as usize as f32];
        key.extend(l.dash.iter());
        if let Some(w) = self.memo.known.get(&n).and_then(|k| k.wide.as_ref()).filter(|w| w.0 == key) { return Some(w.1.clone()) }
        let q;
        let src = match &s.dash { Some(d) => { q = p.dash(d, z)?; &q } None => &**p };
        let w = Arc::new(src.stroke(&sk::Stroke { dash: None, ..s.clone() }, (z * 1.5).clamp(0.05, 64.0))?);
        if let Some(k) = self.memo.known.get_mut(&n) { k.wide = Some((key, w.clone())) }
        Some(w)
    }
    fn ink(&mut self, p: &Paint, l: &Look, op: f32, b: &R) -> Option<Ink> {
        let fade = |c: Rgba| Rgba(c.0, c.1, c.2, (c.3 as f32 * op.clamp(0.0, 1.0)).round() as u8);
        let flat = |c: Rgba| { let c = fade(c); (c.3 > 0).then_some(Ink::Flat(c)) };
        match p {
            Paint::None => None,
            Paint::Now => flat(l.color),
            Paint::Flat(c) => flat(*c),
            Paint::Url(id, other) => {
                let Some(t) = (self.byid)(id) else { return other.and_then(flat) };
                if op <= 0.001 { return None }
                if self.dom.tag(t) == "pattern" { return self.tile(t, l).map(|(p, m)| Ink::Tile(p, m, op.min(1.0))) }
                let (f, m, boxed) = self.fade(t)?;
                if f.stops.len() == 1 { return flat(f.stops[0].1) }
                let m = if boxed { if b.w <= 0.0 || b.h <= 0.0 { return flat(f.stops.last()?.1) } Transform::from_row(b.w, 0.0, 0.0, b.h, b.x, b.y).pre_concat(m) } else { m };
                Some(Ink::Fade(f, m, op.min(1.0)))
            }
        }
    }
    /// Geçiş: (duraklar ve yerler, dönüşüm, kutuya göre mi)
    fn fade(&mut self, n: Id) -> Option<(Arc<Fade>, Transform, bool)> {
        if let Some(f) = self.memo.fades.get(&n) { return f.clone() }
        let d = self.dom;
        let radial = match d.tag(n) { "radialGradient" => true, "linearGradient" => false, _ => return None };
        // Eksik olanlar bağlantılı geçişten alınır
        let mut chain = vec![n];
        while let Some(h) = chain.last().and_then(|n| d.attr(*n, "href").or_else(|| d.attr(*n, "xlink:href"))).and_then(|h| h.strip_prefix('#')).filter(|_| chain.len() < 8) {
            match (self.byid)(h) { Some(t) if !chain.contains(&t) => chain.push(t), _ => break }
        }
        let get = |k: &str| chain.iter().find_map(|n| d.attr(*n, k));
        let boxed = get("gradientUnits") != Some("userSpaceOnUse");
        let g = |k: &str, z: f32| get(k).and_then(|v| len(v, 1.0, 16.0)).unwrap_or(z);
        let v = if radial { let (cx, cy) = (g("cx", 0.5), g("cy", 0.5)); [cx, cy, g("r", 0.5), g("fx", cx), g("fy", cy), g("fr", 0.0)] } else { [g("x1", 0.0), g("y1", 0.0), g("x2", if boxed { 1.0 } else { 100.0 }), g("y2", 0.0), 0.0, 0.0] };
        let base = Rc::new(Look::from(&Style::root()));
        let mut stops: Vec<(f32, Rgba)> = vec![];
        if let Some(t) = chain.iter().copied().find(|n| d.elem_kids(*n).any(|k| d.tag(k) == "stop")) {
            for k in d.elem_kids(t).filter(|k| d.tag(*k) == "stop").collect::<Vec<_>>() {
                let (_, o) = self.known(k, &base);
                let at = d.attr(k, "offset").and_then(|v| len(v, 1.0, 16.0)).unwrap_or(0.0).clamp(0.0, 1.0).max(stops.last().map_or(0.0, |s| s.0));
                let c = o.stop.0;
                stops.push((at, Rgba(c.0, c.1, c.2, (c.3 as f32 * o.stop.1).round() as u8)));
            }
        }
        let r = (!stops.is_empty()).then(|| (Arc::new(Fade { radial, g: v, stops, spread: match get("spreadMethod") { Some("reflect") => 1, Some("repeat") => 2, _ => 0 } }), get("gradientTransform").map_or(Transform::identity(), transform), boxed));
        self.memo.fades.insert(n, r.clone());
        r
    }
    fn tile(&mut self, n: Id, l: &Look) -> Option<(Arc<Pixmap>, Transform)> {
        if let Some(t) = self.memo.tiles.get(&n) { return t.clone() }
        if self.uses.contains(&n) { return None }
        let d = self.dom;
        let g = |k: &str| d.attr(n, k).and_then(|v| len(v, 0.0, l.size)).unwrap_or(0.0);
        let (x, y, w, h) = (g("x"), g("y"), g("width"), g("height"));
        let t = d.attr(n, "patternTransform").map_or(Transform::identity(), transform);
        let z = (scale_of(&t) * self.k).clamp(0.25, 4.0);
        let (pw, ph) = ((w * z).round().clamp(1.0, 2048.0), (h * z).round().clamp(1.0, 2048.0));
        if w <= 0.0 || h <= 0.0 { return None }
        let ops = std::mem::take(&mut self.ops);
        self.uses.push(n);
        let base = Rc::new(l.clone());
        let vb = d.attr(n, "viewBox").map(|v| fit(Some(v), d.attr(n, "preserveAspectRatio"), w, h));
        self.kids(n, &base, vb.unwrap_or(Transform::from_translate(-x, -y)), (w, h), 1.0, 0);
        self.uses.pop();
        let a = Art { ops: std::mem::replace(&mut self.ops, ops), w, h };
        let mut pm = Pixmap::new(pw as u32, ph as u32)?;
        a.draw(&mut pm, Transform::from_scale(pw / w, ph / h), self.sh);
        let r = Some((Arc::new(pm), t.pre_translate(x, y).pre_scale(w / pw, h / ph)));
        self.memo.tiles.insert(n, r.clone());
        r
    }
    /// Dış None: kırpma öğesi yok, uygulanmaz; iç None: boş alan
    fn clip(&mut self, id: &str, by: Id, l: &Rc<Look>) -> Option<Clip> {
        let n = (self.byid)(id).filter(|n| self.dom.tag(*n) == "clipPath")?;
        let d = self.dom;
        let boxed = d.attr(n, "clipPathUnits") == Some("objectBoundingBox");
        if let Some(c) = self.memo.clips.get(&n).filter(|_| !boxed) { return Some(c.1.clone()) }
        let (_, o) = self.known(n, l);
        let mut p = PathBuilder::new();
        let (mut count, mut plain, mut even) = (0, true, false);
        for mut k in d.elem_kids(n).collect::<Vec<_>>() {
            let (kl, ko) = self.known(k, l);
            let mut t = o.at.pre_concat(ko.at);
            if d.tag(k) == "use" {
                let g = |a: &str| d.attr(k, a).and_then(|v| len(v, 0.0, 16.0)).unwrap_or(0.0);
                t = t.pre_translate(g("x"), g("y"));
                match d.attr(k, "href").or_else(|| d.attr(k, "xlink:href")).and_then(|h| h.strip_prefix('#')).and_then(|h| (self.byid)(h)) { Some(x) => { k = x; let (_, o) = self.known(k, l); t = t.pre_concat(o.at) } None => continue }
            }
            if !ko.shown { continue }
            let Some(s) = self.shape(k, &kl, (100.0, 100.0)).and_then(|s| (*s).clone().transform(t)) else { continue };
            plain &= t.kx == 0.0 && t.ky == 0.0 && square(&s);
            even |= kl.ceven;
            p.push_path(&s);
            count += 1;
        }
        let mut c = p.finish();
        if boxed { let b = self.bbox(by); c = c.and_then(|p| p.transform(Transform::from_row(b.w, 0.0, 0.0, b.h, b.x, b.y))) }
        let c = c.map(|p| (Arc::new(p), even, plain && count == 1));
        if !boxed { self.memo.clips.insert(n, (o.at, c.clone())); }
        Some(c)
    }

    fn image(&mut self, n: Id, l: &Look, at: Transform, vp: (f32, f32), op: f32) {
        if !l.visible { return }
        let d = self.dom;
        let Some(h) = d.attr(n, "href").or_else(|| d.attr(n, "xlink:href")).filter(|h| !h.is_empty()) else { return };
        let s = match self.memo.known.get(&n).and_then(|k| k.img.clone()) {
            Some(s) => s,
            None => { let Some(s) = (self.pic)(h) else { return }; if let Some(k) = self.memo.known.get_mut(&n) { k.img = Some(s.clone()) } s }
        };
        let g = |k: &str, b: f32| d.attr(n, k).and_then(|v| len(v, b, l.size));
        let (w, h) = match (g("width", vp.0), g("height", vp.1)) { (Some(w), Some(h)) => (w, h), (Some(w), None) => (w, w * s.h / s.w), (None, Some(h)) => (h * s.w / s.h, h), _ => (s.w, s.h) };
        let (x, y) = (g("x", vp.0).unwrap_or(0.0), g("y", vp.1).unwrap_or(0.0));
        if w <= 0.0 || h <= 0.0 { return }
        let par = d.attr(n, "preserveAspectRatio");
        let mut r = [x, y, w, h];
        if !par.is_some_and(|p| p.contains("none")) {
            let t = fit(Some(&format!("0 0 {} {}", s.w, s.h)), par, w, h);
            r = [x + t.tx, y + t.ty, s.w * t.sx, s.h * t.sy];
        }
        let b = grown(moved(&R::new(r[0], r[1], r[2], r[3]), &at), 1.0 / self.k);
        self.ops.push(Op { id: (n, 2), at, b, what: What::Image(s, r, op, true) });
    }

    /// Yazının parçaları: (düğüm, görünüm, metin, x, y, uzunluğa sığdırma)
    fn runs(&mut self, n: Id, l: &Rc<Look>, vp: (f32, f32)) -> Rc<Vec<Run>> {
        let d = self.dom;
        if let Some((k, r)) = self.memo.known.get(&n).and_then(|k| k.runs.as_ref()) { if k == l { return r.clone() } }
        let mut out: Vec<Run> = vec![];
        let mut pen = (0.0, 0.0);
        let mut chunk = 0;
        self.spans(n, n, l, vp, &mut pen, &mut chunk, &mut out, 0);
        // Hizalama her mutlak konumla başlayan parça için ayrıdır
        let most = d.attr(n, "textLength").and_then(|v| len(v, vp.0, l.size)).filter(|v| *v > 0.0 && chunk == 1);
        for c in 0..=chunk {
            let w: f32 = out.iter().filter(|r| r.chunk == c).map(|r| r.w).sum();
            if w <= 0.0 { continue }
            let k = if let Some(m) = most { m / w } else { 1.0 };
            let x0 = out.iter().find(|r| r.chunk == c).map_or(0.0, |r| r.x);
            let shift = match l.anchor { 1 => -w * k / 2.0, 2 => -w * k, _ => 0.0 };
            for r in out.iter_mut().filter(|r| r.chunk == c) { r.x = x0 + (r.x - x0) * k + shift; r.k = k }
        }
        let out = Rc::new(out);
        // Parçalı yazıda her <tspan> kendi biçimini de taşıyabilir; yalnızca düz yazı saklanır
        if d.elem_kids(n).next().is_none() { if let Some(k) = self.memo.known.get_mut(&n) { k.runs = Some((l.clone(), out.clone())) } }
        out
    }
    /// Yazının uzunluğu (getComputedTextLength)
    pub fn length(&mut self, n: Id) -> f32 {
        let l = self.above(n);
        let l = self.known(n, &l).0;
        self.runs(n, &l, (0.0, 0.0)).iter().map(|r| r.w * r.k).sum()
    }
    /// Öğenin üstündekilerden aldığı görünüm
    fn above(&mut self, n: Id) -> Rc<Look> {
        let mut up = vec![];
        let mut x = self.dom.nodes[n].parent;
        while let Some(i) = x { if self.dom.is_elem(i) { up.push(i) } if self.dom.tag(i) == "svg" { break } x = self.dom.nodes[i].parent }
        let base = self.base.clone();
        up.into_iter().rev().fold(base, |l, i| self.known(i, &l).0)
    }
    #[allow(clippy::too_many_arguments)]
    fn spans(&mut self, root: Id, n: Id, l: &Rc<Look>, vp: (f32, f32), pen: &mut (f32, f32), chunk: &mut u32, out: &mut Vec<Run>, depth: u32) {
        let d = self.dom;
        if depth > 20 { return }
        let g = |k: &str, b: f32| d.attr(n, k).and_then(|v| v.split([' ', ',']).find(|x| !x.is_empty())).and_then(|v| len(v, b, l.size));
        let (x, y) = (g("x", vp.0), g("y", vp.1));
        if x.is_some() || y.is_some() || depth == 0 { *chunk += 1 }
        if let Some(x) = x { pen.0 = x }
        if let Some(y) = y { pen.1 = y }
        pen.0 += g("dx", vp.0).unwrap_or(0.0);
        pen.1 += g("dy", vp.1).unwrap_or(0.0);
        let keep = d.attr(root, "xml:space") == Some("preserve") || d.attr(root, "style").is_some_and(|s| s.contains("white-space") && s.contains("pre"));
        for (i, k) in d.nodes[n].kids.iter().enumerate() {
            match &d.nodes[*k].data {
                Data::Text(t) => {
                    let mut t: String = if keep { t.replace(['\n', '\t', '\r'], " ") } else {
                        let mut o = String::with_capacity(t.len());
                        for c in t.chars() { if matches!(c, ' ' | '\n' | '\t' | '\r') { if !o.ends_with(' ') { o.push(' ') } } else { o.push(c) } }
                        o
                    };
                    if !keep && i == 0 && depth == 0 { t = t.trim_start().into() }
                    if !keep && i + 1 == d.nodes[n].kids.len() && depth == 0 { t = t.trim_end().into() }
                    if t.is_empty() { continue }
                    let face = self.sh.pick(&l.family, l.weight, l.italic);
                    let w = self.sh.width(face, l.size, l.spacing, &t);
                    let f = self.sh.face(face).clone();
                    let base = match l.base { 1 => (f.asc - f.desc) / 2.0, 2 => f.asc * 0.8, 3 => f.asc, 4 => -f.desc, _ => 0.0 } * l.size;
                    out.push(Run { n: *k, by: n, look: l.clone(), t: t.into(), face, x: pen.0, y: pen.1 + base, w, k: 1.0, chunk: *chunk, asc: f.asc * l.size, desc: f.desc * l.size });
                    pen.0 += w;
                }
                Data::Elem { tag, .. } if matches!(tag.as_str(), "tspan" | "a" | "textPath") => {
                    let (kl, o) = self.known(*k, l);
                    if o.shown { self.spans(root, *k, &kl, vp, pen, chunk, out, depth + 1) }
                }
                _ => {}
            }
        }
    }
    fn text(&mut self, n: Id, l: &Rc<Look>, at: Transform, vp: (f32, f32), op: f32) {
        for r in self.runs(n, l, vp).iter() {
            let l = r.look.clone();
            if !l.visible { continue }
            let t = at.pre_translate(r.x, r.y).pre_scale(r.k, 1.0);
            let fit = (r.k - 1.0).abs() > 0.02;
            let flat = match &l.fill { Paint::None => None, Paint::Now => Some(l.color), Paint::Flat(c) => Some(*c), Paint::Url(..) => None };
            let b = grown(moved(&R::new(0.0, -r.asc, r.w, r.asc + r.desc), &t), 2.0 / self.k + l.size * 0.15 * scale_of(&at));
            match flat {
                Some(c) if l.stroke == Paint::None && !fit => {
                    let c = Rgba(c.0, c.1, c.2, (c.3 as f32 * (l.fo * op).clamp(0.0, 1.0)).round() as u8);
                    // Aynı yazı aynı nesneyle sürer; karşılaştırma ucuzlar
                    self.ops.push(Op { id: (r.n, 4), at: at.pre_translate(r.x, r.y), b, what: What::Text { t: r.t.clone(), face: r.face, size: l.size, spacing: l.spacing, c } });
                }
                _ => if let Some(p) = self.sh.outline(r.face, l.size, &r.t) { let p = Arc::new(p); self.draw(r.by, &p, &l, t, op) },
            }
        }
    }

    /// Dönüşümsüz kutu (getBBox): çizgi kalınlığı katılmaz
    pub fn bbox(&mut self, n: Id) -> R {
        let l = self.above(n);
        self.reach(n, &l, Transform::identity(), 0).unwrap_or_default()
    }
    fn reach(&mut self, n: Id, up: &Rc<Look>, at: Transform, depth: u32) -> Option<R> {
        let d = self.dom;
        if depth > 60 || QUIET.contains(&d.tag(n)) { return None }
        let (l, o) = self.known(n, up);
        if !o.shown { return None }
        let at = if depth == 0 { at } else { at.pre_concat(o.at) };
        match d.tag(n) {
            "g" | "a" | "svg" | "switch" => { let mut b = None; for k in d.elem_kids(n).collect::<Vec<_>>() { if let Some(r) = self.reach(k, &l, at, depth + 1) { b = join(b, r) } } b }
            "use" => { let t = d.attr(n, "href").or_else(|| d.attr(n, "xlink:href")).and_then(|h| h.strip_prefix('#')).and_then(|h| (self.byid)(h))?; if t == n { return None } self.reach(t, &l, at, depth + 10) }
            "text" | "tspan" => { let mut b = None; for r in self.runs(n, &l, (0.0, 0.0)).iter() { b = join(b, moved(&R::new(r.x, r.y - r.asc, r.w * r.k, r.asc + r.desc), &at)) } b }
            "image" => { let g = |k: &str| d.attr(n, k).and_then(|v| len(v, 0.0, 16.0)).unwrap_or(0.0); Some(moved(&R::new(g("x"), g("y"), g("width"), g("height")), &at)) }
            _ => { let q = self.shape(n, &l, (0.0, 0.0))?.bounds(); Some(moved(&R::new(q.x(), q.y(), q.width(), q.height()), &at)) }
        }
    }
    /// Öğenin kendi biriminden `root` svg'sinin alanına dönüşüm
    pub fn matrix(&mut self, n: Id, root: Id, w: f32, h: f32) -> Transform {
        let mut up = vec![];
        let mut x = Some(n);
        while let Some(i) = x { if i == root { break } up.push(i); x = self.dom.nodes[i].parent }
        let l = self.base.clone();
        let t = fit(self.dom.attr(root, "viewBox"), self.dom.attr(root, "preserveAspectRatio"), w, h);
        up.into_iter().rev().fold(t, |t, i| if self.dom.is_elem(i) { t.pre_concat(self.known(i, &l).1.at) } else { t })
    }
}
struct Run { n: Id, by: Id, look: Rc<Look>, t: Arc<str>, face: u16, x: f32, y: f32, w: f32, k: f32, chunk: u32, asc: f32, desc: f32 }

fn grown(r: R, d: f32) -> R {
    R::new(r.x - d, r.y - d, r.w + 2.0 * d, r.h + 2.0 * d)
}
/// Yol, kenarları eksenlere paralel bir dikdörtgen mi
fn square(p: &Path) -> bool {
    let q = p.points();
    let b = p.bounds();
    (4..=5).contains(&q.len()) && p.segments().all(|v| !matches!(v, sk::PathSegment::QuadTo(..) | sk::PathSegment::CubicTo(..))) && q.iter().all(|p| (p.x == b.left() || p.x == b.right()) && (p.y == b.top() || p.y == b.bottom()))
}
fn rounded(x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32) -> Option<Path> {
    const K: f32 = 0.552_284_8;
    let (kx, ky, r, b) = (rx * (1.0 - K), ry * (1.0 - K), x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + rx, y);
    if w > 2.0 * rx { p.line_to(r - rx, y) }
    p.cubic_to(r - kx, y, r, y + ky, r, y + ry);
    if h > 2.0 * ry { p.line_to(r, b - ry) }
    p.cubic_to(r, b - ky, r - kx, b, r - rx, b);
    if w > 2.0 * rx { p.line_to(x + rx, b) }
    p.cubic_to(x + kx, b, x, b - ky, x, b - ry);
    if h > 2.0 * ry { p.line_to(x, y + ry) }
    p.cubic_to(x, y + ky, x + kx, y, x + rx, y);
    p.close();
    p.finish()
}

fn put(l: &mut Look, o: &mut Own, up: &Look, k: &str, v: &str, css: bool) {
    let num = |v: &str| len(v, 1.0, up.size);
    if v == "inherit" {
        match k { "fill" => l.fill = up.fill.clone(), "stroke" => l.stroke = up.stroke.clone(), "color" => l.color = up.color, "stroke-width" => l.sw = up.sw, _ => {} }
        return;
    }
    match k {
        "color" => if let Some(c) = css::color(v) { l.color = c },
        "fill" => if let Some(p) = paint(v) { l.fill = p },
        "stroke" => if let Some(p) = paint(v) { l.stroke = p },
        "fill-opacity" => l.fo = num(v).unwrap_or(1.0).clamp(0.0, 1.0),
        "stroke-opacity" => l.so = num(v).unwrap_or(1.0).clamp(0.0, 1.0),
        "stroke-width" => l.sw = len(v, 100.0, l.size).unwrap_or(1.0).max(0.0),
        "stroke-linecap" => l.cap = match v { "round" => 1, "square" => 2, _ => 0 },
        "stroke-linejoin" => l.join = match v { "round" => 1, "bevel" => 2, _ => 0 },
        "stroke-miterlimit" => l.miter = num(v).unwrap_or(4.0),
        "stroke-dasharray" => {
            let mut d: Vec<f32> = v.split([',', ' ']).filter_map(|x| len(x, 100.0, l.size)).take(64).collect();
            if d.len() % 2 == 1 { d.extend(d.clone()) }
            l.dash = if d.iter().sum::<f32>() > 0.0 && d.iter().all(|v| *v >= 0.0) { d.into() } else { [].into() };
        }
        "stroke-dashoffset" => l.off = num(v).unwrap_or(0.0),
        "fill-rule" => l.even = v == "evenodd",
        "clip-rule" => l.ceven = v == "evenodd",
        "visibility" => l.visible = v == "visible",
        "text-anchor" => l.anchor = anchor(v),
        "dominant-baseline" | "alignment-baseline" => l.base = match v { "middle" | "central" => 1, "hanging" => 2, "text-before-edge" | "text-top" => 3, "text-after-edge" | "text-bottom" | "ideographic" => 4, _ => 0 },
        "font-size" => if let Some(s) = len(v, up.size, up.size).or(match v { "small" => Some(13.0), "medium" => Some(16.0), "large" => Some(18.0), _ => None }) { l.size = s.clamp(0.0, 4000.0) },
        "font-family" => l.family = v.into(),
        "font-weight" => l.weight = match v { "bold" => 700, "bolder" => (up.weight + 300).min(900), "lighter" => 300, "normal" => 400, v => v.parse().unwrap_or(400) },
        "font-style" => l.italic = matches!(v, "italic" | "oblique"),
        "font" => { let (f, w, i, s) = crate::canvas::font(v); (l.family, l.weight, l.italic, l.size) = (f, w, i, s) }
        "letter-spacing" => l.spacing = num(v).unwrap_or(0.0),
        "paint-order" => l.first = v.trim_start().starts_with("stroke"),
        "opacity" => o.op = num(v.trim_end_matches('%')).map_or(1.0, |x| if v.ends_with('%') { x / 100.0 } else { x }).clamp(0.0, 1.0),
        "display" => o.shown = v != "none",
        "clip-path" => o.clip = link(v).map(Arc::from),
        "transform" if css && v == "none" => o.at = Transform::identity(),
        "transform" => o.at = transform(v),
        "stop-color" => o.stop.0 = if v.eq_ignore_ascii_case("currentcolor") { l.color } else { css::color(v).unwrap_or(o.stop.0) },
        "stop-opacity" => o.stop.1 = num(v).unwrap_or(1.0).clamp(0.0, 1.0),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn art(html: &str) -> (Art, Dom) {
        let d = crate::html::parse(html, false);
        let n = d.find("svg").unwrap();
        let mut sh = Shaper::new(crate::text::Fonts::load());
        let css = Cascade::new(Arc::default(), HashMap::new(), crate::css::Env { rem: 16.0, vw: 800.0, vh: 600.0, ch: 0.5 });
        let mut memo = Memo::default();
        let mut byid = |i: &str| d.by_id(i);
        let mut pic = |_: &str| None;
        let a = Maker::new(&d, &css, Arc::default(), &mut sh, &mut memo, &mut byid, &mut pic, 1.0, Rc::new(Look::from(&Style::root()))).art(n, 100.0, 100.0);
        (a, d.clone())
    }
    fn shot(a: &Art) -> impl Fn(u32, u32) -> [u8; 4] {
        let mut p = Pixmap::new(100, 100).unwrap();
        p.fill(sk::Color::WHITE);
        a.draw(&mut p, Transform::identity(), &mut Shaper::new(crate::text::Fonts::load()));
        move |x, y| { let c = p.pixel(x, y).unwrap(); [c.red(), c.green(), c.blue(), c.alpha()] }
    }
    #[test]
    fn paths() {
        assert_eq!(list("1-2.5.5,3e1 +4"), vec![1.0, -2.5, 0.5, 30.0, 4.0]);
        let b = |d: &str| { let b = path(d).unwrap().bounds(); [b.left(), b.top(), b.right(), b.bottom()].map(|v| (v * 100.0).round() / 100.0) };
        assert_eq!(b("M10 10h20v20H10z"), [10.0, 10.0, 30.0, 30.0]);
        assert_eq!(b("m1,2 3,4 5,6"), [1.0, 2.0, 9.0, 12.0]);
        // Yarım çember; bayraklar ayraçsız
        assert_eq!(b("M0 50a50 50 0 01100 0"), [0.0, 0.0, 100.0, 50.0]);
        assert!(path("").is_none() && path("M0 0 L").is_none());
        assert!(path("M0 0 L5 5 X 3").is_some());
    }
    #[test]
    fn transforms() {
        let t = transform("translate(10, 20) scale(2) rotate(90)");
        let p = moved(&R::new(1.0, 0.0, 0.0, 0.0), &t);
        assert!((p.x - 10.0).abs() < 1e-4 && (p.y - 22.0).abs() < 1e-4);
        assert_eq!(transform("matrix(1,0,0,1,3,4)"), Transform::from_translate(3.0, 4.0));
        assert_eq!(transform("bozuk(1) "), Transform::identity());
        assert!((transform("rotate(0.25turn)").ky - 1.0).abs() < 1e-5);
    }
    #[test]
    fn draws() {
        let (a, _) = art("<svg viewBox='0 0 50 50'><defs><linearGradient id=g gradientUnits=userSpaceOnUse x1=0 y1=0 x2=50 y2=0><stop offset=0 stop-color=red /><stop offset=1 stop-color=blue /></linearGradient><clipPath id=c><rect width=10 height=10 /></clipPath></defs><rect width=50 height=20 fill='url(#g)'/><g clip-path='url(#c)' transform='translate(0 30)'><circle cx=5 cy=5 r=40 style='fill:#0f0'/></g><g opacity=.5><rect x=30 y=30 width=10 height=10 /><rect x=30 y=30 width=10 height=10 /></g><g visibility=hidden><rect width=50 height=50 /></g></svg>");
        let p = shot(&a);
        assert!(p(4, 10)[0] > 230 && p(95, 10)[2] > 230, "{:?} {:?}", p(4, 10), p(95, 10));
        assert_eq!((p(5, 65), p(25, 65)), ([0, 255, 0, 255], [255; 4]));
        // Öbek saydamlığı üst üste binen parçalara bir kez uygulanır
        assert!((p(70, 70)[0] as i32 - 128).abs() < 3, "{:?}", p(70, 70));
        assert_eq!(p(50, 50), [255; 4]);
    }
    #[test]
    fn text_and_box() {
        let (a, d) = art("<svg><text x=50 y=50 text-anchor=middle font-size=20>Merhaba</text><g id=k transform='scale(3)'><rect x=5 y=6 width=7 height=8 stroke=red stroke-width=4 /></g></svg>");
        assert!(matches!(&a.ops[0].what, What::Text { t, .. } if &**t == "Merhaba"));
        assert!(a.ops[0].at.tx < 40.0);
        let mut sh = Shaper::new(crate::text::Fonts::load());
        let css = Cascade::new(Arc::default(), HashMap::new(), crate::css::Env { rem: 16.0, vw: 800.0, vh: 600.0, ch: 0.5 });
        let (mut memo, mut byid, mut pic) = (Memo::default(), |i: &str| d.by_id(i), |_: &str| None);
        let mut m = Maker::new(&d, &css, Arc::default(), &mut sh, &mut memo, &mut byid, &mut pic, 1.0, Rc::new(Look::from(&Style::root())));
        assert_eq!(m.bbox(d.by_id("k").unwrap()), R::new(5.0, 6.0, 7.0, 8.0));
        let t = d.find("text").unwrap();
        let b = m.bbox(t);
        assert!(b.w > 50.0 && b.h > 15.0 && (b.x + b.w / 2.0 - 50.0).abs() < 0.5, "{b:?}");
    }
    #[test]
    fn only_changes() {
        let (a, _) = art("<svg><rect width=10 height=10 /><rect x=50 width=10 height=10 /></svg>");
        let mut b = Art { ops: a.ops.clone(), w: a.w, h: a.h };
        let mut hurt = vec![];
        b.diff(&a, &mut |r| hurt.push(r));
        assert!(hurt.is_empty());
        b.ops[1].at = Transform::from_translate(0.0, 30.0);
        b.ops[1].b.y += 30.0;
        b.diff(&a, &mut |r| hurt.push(r));
        assert!(hurt.len() == 2 && hurt.iter().all(|r| r.x > 40.0), "{hurt:?}");
        hurt.clear();
        b.ops.pop();
        b.diff(&a, &mut |r| hurt.push(r));
        assert!(hurt.len() == 1);
    }
}
