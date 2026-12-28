// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sıvı cam ve arka plan. `ui.rs`nin parçasıdır.
//!
//! Arka plan ve buğulusu pencerenin boyu ya da tema değişince bir kez hazırlanır; çubuklar her çizimde yalnızca kopyalanır.
//! Menü ve kutuların camı, arkasındaki görüntü değişmedikçe yeniden hesaplanmaz. Hesap uzun sürüyorsa (zayıf tahta) hafif
//! cama geçilir: hazır buğulu arka plan kullanılır.
use super::*;
use crate::tema;

/// Bir cam parçasının ayarları; ölçüler piksel
#[derive(Clone, Copy)]
struct Glass { ground: [f32; 3], tint: f32, blur: f32, rim: f32, /** Kenarda ışığın kırıldığı bölge */ edge: f32, /** Kenar çizgisinin kalınlığı */ k: f32 }

/// Koyu camın ulaşabileceği en parlak ton (açık camda en koyusu) ve kısılmanın başladığı yer
const CAP: f32 = 84.0;
const KNEE: f32 = 48.0;
/// Üç geçişli kutu bulanıklığı; `n`: yarıçap
fn haze(p: &mut [[f32; 3]], w: usize, h: usize, n: usize) {
    if n == 0 || w == 0 || h == 0 { return }
    let mut line = vec![];
    let mut pass = |p: &mut [[f32; 3]], at: usize, step: usize, len: usize| {
        line.clear();
        line.extend((0..len).map(|i| p[at + i * step]));
        let get = |i: isize| line[i.clamp(0, len as isize - 1) as usize];
        let n = n as isize;
        let mut sum = [0f32; 3];
        for i in -n..=n { let c = get(i); for q in 0..3 { sum[q] += c[q] } }
        let all = (2 * n + 1) as f32;
        for i in 0..len as isize {
            p[at + i as usize * step] = sum.map(|v| v / all);
            let (a, b) = (get(i - n), get(i + n + 1));
            for q in 0..3 { sum[q] += b[q] - a[q] }
        }
    };
    for _ in 0..3 {
        for y in 0..h { pass(p, y * w, 1, w) }
        for x in 0..w { pass(p, x, w, h) }
    }
}
/// Satırları doldurur; büyük görüntüde işi çekirdeklere böler
fn rows(o: &mut [u32], w: usize, row: impl Fn(usize, &mut [u32]) + Sync) {
    let n = if o.len() > 260_000 { std::thread::available_parallelism().map_or(1, |n| n.get()).min(4) } else { 1 };
    let each = (o.len() / w.max(1)).div_ceil(n).max(1);
    std::thread::scope(|s| {
        let row = &row;
        for (i, part) in o.chunks_mut(each * w.max(1)).enumerate() {
            let mut go = move || for (j, l) in part.chunks_mut(w).enumerate() { row(i * each + j, l) };
            if n == 1 { go() } else { s.spawn(go); }
        }
    });
}
/// Desenin resmi: her çekirdek bir şeridini çizer.
fn draw(d: &str, w: usize, h: usize, db: &Arc<fontdb::Database>) -> Option<Vec<u32>> {
    let t = paint::svg(d.as_bytes(), db, Some((w as u32, h as u32)))?;
    let (sx, sy) = (w as f32 / t.size().width(), h as f32 / t.size().height());
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
    let each = h.div_ceil(n).max(1);
    let mut o = vec![0u32; w * h];
    std::thread::scope(|s| {
        for (i, part) in o.chunks_mut(each * w).enumerate() {
            let t = &t;
            s.spawn(move || {
                let Some(mut m) = resvg::tiny_skia::Pixmap::new(w as u32, (part.len() / w) as u32) else { return };
                resvg::render(t, resvg::tiny_skia::Transform::from_scale(sx, sy).post_translate(0.0, -((i * each) as f32)), &mut m.as_mut());
                for (o, p) in part.iter_mut().zip(m.pixels()) { *o = (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32 }
            });
        }
    });
    Some(o)
}
/// `src` (`w`×`h`) görüntüsünün camın arkasından görünüşü. Köşelerin dışı kesilmez, onu `paste` yapar
fn glass(src: &[u32], w: usize, h: usize, rad: f32, g: &Glass) -> Vec<u32> {
    let mut o = vec![0u32; w * h];
    if o.is_empty() || src.len() < o.len() { return o }
    // Bulanıklık küçültülmüş görüntüde yapılır
    let z = ((g.blur / 3.0) as usize).clamp(1, 8);
    let (sw, sh) = (w.div_ceil(z), h.div_ceil(z));
    let mut p = vec![[0f32; 3]; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let (mut c, mut n) = ([0u32; 3], 0);
            for v in y * z..((y + 1) * z).min(h) { for q in &src[v * w + x * z..v * w + ((x + 1) * z).min(w)] { c[0] += q >> 16 & 255; c[1] += q >> 8 & 255; c[2] += q & 255; n += 1 } }
            p[y * sw + x] = c.map(|c| c as f32 / n as f32);
        }
    }
    haze(&mut p, sw, sh, (g.blur * 0.5 / z as f32).round() as usize);
    let day = g.ground[0] + g.ground[1] + g.ground[2] > 382.0;
    // Renkler canlanır, zeminin rengi karışır; parlak sayfanın üstünde de yazı okunsun diye koyu camın ışığı sınırlanır
    let tone = |c: [f32; 3]| {
        let gray = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        let v: [f32; 3] = std::array::from_fn(|i| { let v = gray + (c[i] - gray) * 1.3; v + (g.ground[i] - v) * g.tint });
        let l = (v[0] * 0.3 + v[1] * 0.59 + v[2] * 0.11).clamp(1.0, 254.0);
        let (far, to) = if day { (255.0 - l, 255.0) } else { (l, 0.0) };
        let hold = if far > KNEE { (KNEE + (CAP - KNEE) * (1.0 - (-(far - KNEE) / (CAP - KNEE)).exp())) / far } else { 1.0 };
        v.map(|v| to + (v - to) * hold)
    };
    if g.edge == 0.0 && g.rim == 0.0 {
        // Işıksız, kenarsız düz buğu (pencerenin arka planı): renkler küçük görüntüde hesaplanır, büyütürken yalnızca karıştırılır
        let p: Vec<[u32; 3]> = p.into_iter().map(|c| tone(c).map(|v| (v.clamp(0.0, 255.0) * 256.0) as u32)).collect();
        let spot = |x: usize, n: usize| { let v = ((x as f32 + 0.5) / z as f32 - 0.5).clamp(0.0, (n - 1) as f32); (v as usize, (v.fract() * 256.0) as u32) };
        let xs: Vec<(usize, u32)> = (0..w).map(|x| spot(x, sw)).collect();
        rows(&mut o, w, |y, o| {
            let (j, fy) = spot(y, sh);
            let j1 = (j + 1).min(sh - 1);
            // Bu satırın dikine karışmış hâli
            let l: Vec<[u32; 3]> = (0..sw).map(|i| std::array::from_fn(|q| (p[j * sw + i][q] * (256 - fy) + p[j1 * sw + i][q] * fy) >> 8)).collect();
            for (x, (o, &(i, fx))) in o.iter_mut().zip(&xs).enumerate() {
                let (a, b) = (l[i], l[(i + 1).min(sw - 1)]);
                let grain = ((x * 7 + y * 13) % 16) as u32 * 16;
                let q = |q: usize| ((((a[q] * (256 - fx) + b[q] * fx) >> 8) + grain) >> 8).min(255);
                *o = q(0) << 16 | q(1) << 8 | q(2);
            }
        });
        return o;
    }
    let at = |x: f32, y: f32| {
        let (x, y) = ((x / z as f32 - 0.5).clamp(0.0, (sw - 1) as f32), (y / z as f32 - 0.5).clamp(0.0, (sh - 1) as f32));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (i1, j1) = ((i + 1).min(sw - 1), (j + 1).min(sh - 1));
        let (a, b, c, d) = (p[j * sw + i], p[j * sw + i1], p[j1 * sw + i], p[j1 * sw + i1]);
        std::array::from_fn::<f32, 3, _>(|q| (a[q] * (1.0 - fx) + b[q] * fx) * (1.0 - fy) + (c[q] * (1.0 - fx) + d[q] * fx) * fy)
    };
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let rad = rad.min(hw).min(hh);
    rows(&mut o, w, |y, o| {
        let sheen = g.rim * 13.0 * (1.0 - y as f32 / h as f32);
        for (x, o) in o.iter_mut().enumerate() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (fx - hw, fy - hh);
            let (qx, qy) = (dx.abs() - hw + rad, dy.abs() - hh + rad);
            let (mut sx, mut sy, mut shine) = (fx, fy, sheen);
            if g.edge > 0.0 && (qx > rad - g.edge || qy > rad - g.edge || qx > 0.0 && qy > 0.0) {
                // Kenara uzaklık ve dışarı bakan yön
                let (d, nx, ny) = if qx > 0.0 && qy > 0.0 { let l = qx.hypot(qy).max(1e-3); (rad - l, qx / l, qy / l) } else if qx > qy { (rad - qx, 1.0, 0.0) } else { (rad - qy, 0.0, 1.0) };
                let (nx, ny) = (nx * dx.signum(), ny * dy.signum());
                let t = (1.0 - d / g.edge).clamp(0.0, 1.0);
                // Mercek: kenarda görüntü içeriden bükülerek gelir
                let bend = t * t * g.edge * 1.6;
                (sx, sy) = (fx - nx * bend, fy - ny * bend);
                let face = (nx * -0.55 + ny * -0.83).abs();
                shine += g.rim * (t * t * 22.0 + (1.0 - d / g.k).clamp(0.0, 1.0) * (34.0 + 150.0 * face * face));
            }
            let v = tone(at(sx, sy));
            // Renk geçişlerinde basamak görünmesin
            let grain = ((x * 7 + y * 13) % 16) as f32 / 16.0;
            let q = |i: usize| ((v[i] + (255.0 - v[i]) * (shine / 255.0).min(1.0) + grain).clamp(0.0, 255.0)) as u32;
            *o = q(0) << 16 | q(1) << 8 | q(2);
        }
    });
    o
}

/// Bir kutunun camı: arkasındaki görüntü ve ondan hesaplanan
struct Sheet { at: (usize, usize, usize, usize), rev: u32, back: Vec<u32>, done: Vec<u32> }
#[derive(Default)]
pub(super) struct Cam {
    /// Arka planın asıl resmi: adı, vurgu rengi, eni, boyu, pikselleri
    whole: Option<(String, [u8; 3], usize, usize, Vec<u32>)>,
    /// Pencere boyundaki arka plan ve buğulusu: eni, boyu, temanın sayacı
    key: (usize, usize, u32),
    paper: Vec<u32>,
    misty: Vec<u32>,
    sheets: HashMap<u8, Sheet>,
    /// Tam cam üst üste kaç kez geç kaldı
    slow: u8,
}
/// Bundan uzun süren cam akıcılığı bozar
const LATE: Duration = Duration::from_millis(40);

impl Cam {
    /// Kendi resmi değişti
    pub(super) fn forget(&mut self) { *self = Cam { slow: self.slow, ..Cam::default() } }
    pub(super) fn has(&self) -> bool { !self.paper.is_empty() }
    fn lite(&self) -> bool { tema::with(|t| match t.lite.as_str() { "evet" => true, "hayir" => false, _ => self.slow > 2 }) }
    /// Arka planı pencereye uydurur
    fn fit(&mut self, w: usize, h: usize, k: f32, db: &Arc<fontdb::Database>) {
        let (rev, id, accent, dim, ground, g) = tema::with(|t| (t.rev, t.paper.clone(), t.accent, t.dim, t.ground, glass_of(t, k, false)));
        if self.key == (w, h, rev) { return }
        self.key = (w, h, rev);
        self.sheets.clear();
        if id.is_empty() || w * h == 0 { (self.whole, self.paper, self.misty) = (None, vec![], vec![]); return }
        // Desen, pencere belirgin büyüyünce yeniden çizilir
        let want = w.max(h * 8 / 5).clamp(1440, 3840);
        if !self.whole.as_ref().is_some_and(|m| m.0 == id && m.1 == accent && (id == tema::MINE || m.2 * 13 / 10 >= want)) {
            self.whole = if id == tema::MINE { image::open(tema::mine()).ok().map(|i| { let i = i.into_rgb8(); (i.width() as usize, i.height() as usize, i.pixels().map(|p| (p.0[0] as u32) << 16 | (p.0[1] as u32) << 8 | p.0[2] as u32).collect()) }) } else {
                tema::drawing(&id, accent).and_then(|d| draw(&d, want, want * 5 / 8, db)).map(|p| (want, want * 5 / 8, p))
            }.filter(|m: &(usize, usize, Vec<u32>)| m.0 * m.1 > 0 && m.2.len() == m.0 * m.1).map(|(a, b, p)| (id, accent, a, b, p));
        }
        let Some((_, _, mw, mh, m)) = &self.whole else { (self.paper, self.misty) = (vec![], vec![]); return };
        // Kaplama: kısa kenar sığana kadar büyür, ortası görünür
        let s = (*mw as f32 / w as f32).min(*mh as f32 / h as f32);
        let (ox, oy) = ((*mw as f32 - w as f32 * s) / 2.0, (*mh as f32 - h as f32 * s) / 2.0);
        let xs: Vec<(usize, u32)> = (0..w).map(|x| { let v = (ox + (x as f32 + 0.5) * s - 0.5).clamp(0.0, (*mw - 1) as f32); (v as usize, (v.fract() * 256.0) as u32) }).collect();
        let d = dim as u32 * 256 / 100;
        self.paper = vec![0; w * h];
        rows(&mut self.paper, w, |y, row| {
            let v = (oy + (y as f32 + 0.5) * s - 0.5).clamp(0.0, (*mh - 1) as f32);
            let (j, fy) = (v as usize, (v.fract() * 256.0) as u32);
            let j1 = (j + 1).min(*mh - 1);
            for (o, (i, fx)) in row.iter_mut().zip(&xs) {
                let i1 = (i + 1).min(*mw - 1);
                let (a, b, c, e) = (m[j * mw + i], m[j * mw + i1], m[j1 * mw + i], m[j1 * mw + i1]);
                let q = |s: u32, g: u8| {
                    let f = |p: u32| p >> s & 255;
                    let v = ((f(a) * (256 - fx) + f(b) * fx) * (256 - fy) + (f(c) * (256 - fx) + f(e) * fx) * fy + 32768) >> 16;
                    (v * (256 - d) + g as u32 * d) >> 8
                };
                *o = q(16, ground[0]) << 16 | q(8, ground[1]) << 8 | q(0, ground[2]);
            }
        });
        self.misty = glass(&self.paper, w, h, 0.0, &Glass { edge: 0.0, rim: 0.0, blur: g.blur * 1.4, ..g });
    }
}
fn glass_of(t: &tema::Tema, k: f32, sheet: bool) -> Glass {
    // Kutuların üstünde çok yazı var: cam onlarda biraz daha dolu
    let clear = t.clear as f32 / 100.0 * if sheet { 0.82 } else { 1.0 };
    Glass { ground: t.tone(Rgba(23, 23, 31, 255)).rgb(), tint: 1.0 - clear, blur: (2.0 + t.blur as f32 * 0.36) * k, rim: t.rim as f32 / 100.0, edge: (6.0 + t.rim as f32 * 0.12) * k, k: 1.5 * k }
}
trait Rgb { fn rgb(self) -> [f32; 3]; }
impl Rgb for Rgba { fn rgb(self) -> [f32; 3] { [self.0 as f32, self.1 as f32, self.2 as f32] } }

impl App {
    /// Çizimden önce: arka plan hazır olsun, kapanan kutuların camı bırakılsın
    pub(super) fn cam_ready(&mut self) {
        self.cam.fit(self.cv.w, self.cv.h, self.k, &self.ctx.fonts.db);
        if self.menu.is_none() && self.find.is_none() && self.sugg.is_empty() { self.cam.sheets.retain(|k, _| *k > 2) }
    }
    /// Arka planın bir yeri; `soft`: buğulu. Arka plan yoksa `c` ile doldurur
    pub(super) fn ground(&mut self, r: R, soft: bool, c: Rgba) {
        if !self.cam.has() { return self.rect(r, c, 0.0) }
        let k = self.k;
        self.cv.blit(if soft { &self.cam.misty } else { &self.cam.paper }, &R::new(r.x * k, r.y * k, r.w * k, r.h * k));
    }
    /// Kendi sayfamızın arkası
    pub(super) fn page_ground(&mut self, view: R, soft: bool) {
        if !self.cam.has() { return self.cv.rect(view, bg(), [0.0; 4]) }
        self.cv.blit(if soft { &self.cam.misty } else { &self.cam.paper }, &view);
        // Yazı dolu sayfada arka plan geride kalır
        if soft { let c = bg(); self.cv.rect(view, Rgba(c.0, c.1, c.2, 110), [0.0; 4]) }
    }
    /// Sayfanın üstünde duran kutunun zemini: camsa arkasını buğulu gösterir, değilse çizgili düz kutu
    pub(super) fn sheet(&mut self, id: u8, r: R, rad: f32, c: Rgba) {
        let side = r.w.min(r.h);
        let (clear, rev, g, bend) = tema::with(|t| (t.glassy(), t.rev, glass_of(t, self.k, true), t.bend(rad, side)));
        if !clear {
            self.rect(R::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0), line(), rad + 1.0);
            return self.rect(r, c, rad);
        }
        let k = self.k;
        let q = R::new((r.x * k).round(), (r.y * k).round(), (r.w * k).round(), (r.h * k).round()).and(&R::new(0.0, 0.0, self.cv.w as f32, self.cv.h as f32));
        if q.w < 2.0 || q.h < 2.0 { return }
        if self.cam.lite() {
            if self.cam.has() { self.cv.paste(&self.cam.misty, self.cv.w, (0, 0), &q, bend * k) }
            let c = shade(c);
            self.rect(r, Rgba(c.0, c.1, c.2, if self.cam.has() { 130 } else { 244 }), rad);
            return self.rim(r, rad);
        }
        let at = (q.x as usize, q.y as usize, q.w as usize, q.h as usize);
        let old = self.cam.sheets.remove(&id).filter(|s| s.at == at && s.rev == rev);
        let fresh = old.is_none();
        let mut s = old.unwrap_or_else(|| Sheet { at, rev, back: vec![0; at.2 * at.3], done: vec![] });
        // Pencerenin yalnızca bir parçası çiziliyorsa camın altındaki görüntü de yalnızca orada yenidir
        let moved = self.cv.lift(&mut s.back, at, fresh);
        if moved || s.done.is_empty() {
            let t = Instant::now();
            s.done = glass(&s.back, at.2, at.3, bend * k, &g);
            self.cam.slow = if t.elapsed() > LATE { self.cam.slow + 1 } else { self.cam.slow.saturating_sub(1) };
            if self.cam.slow > 2 { self.cam.slow = u8::MAX - 1 }
        }
        for (d, a) in [(7.0, 12), (4.0, 18), (2.0, 24)] { self.rect(R::new(r.x - d, r.y - d + 3.0, r.w + d * 2.0, r.h + d * 2.0), Rgba(0, 0, 0, a), rad + d) }
        self.cv.paste(&s.done, at.2, (at.0, at.1), &q, bend * k);
        self.cam.sheets.insert(id, s);
    }
    /// Cam düğmenin kenarındaki ince ışık
    pub(super) fn rim(&mut self, r: R, rad: f32) {
        let (rim, rad) = tema::with(|t| (if t.glassy() { t.rim } else { 0 }, t.bend(rad, r.w.min(r.h))));
        if rim == 0 { return }
        let k = self.k;
        self.cv.rim(&R::new(r.x * k, r.y * k, r.w * k, r.h * k), rad * k, k.max(1.0), rim as f32 / 100.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const G: Glass = Glass { ground: [20.0; 3], tint: 0.4, blur: 14.0, rim: 0.8, edge: 14.0, k: 1.5 };

    #[test]
    fn glass_blurs_and_keeps_flat_colors() {
        // Yarısı siyah yarısı beyaz görüntü ortada yumuşar
        let (w, h) = (120, 60);
        let src: Vec<u32> = (0..w * h).map(|i| if i % w < 60 { 0 } else { 0xffffff }).collect();
        let o = glass(&src, w, h, 12.0, &G);
        let v = |x: usize| o[30 * w + x] & 255;
        assert!(v(25) < v(56) && v(56) < v(64) && v(64) < v(95), "{} {} {} {}", v(25), v(56), v(64), v(95));
        // Işıksız, tek renk zemin aynı renkte kalır
        let o = glass(&vec![0x808080; w * h], w, h, 12.0, &Glass { tint: 0.0, rim: 0.0, ..G });
        assert!(o.iter().all(|p| (p & 255).abs_diff(o[0] & 255) <= 1));
        // Bembeyaz sayfanın üstündeki koyu camda açık yazı, simsiyah sayfanın üstündeki açık camda koyu yazı okunur
        let mid = |c: u32, ground: f32| glass(&vec![c; w * h], w, h, 12.0, &Glass { ground: [ground; 3], tint: 0.1, rim: 0.0, ..G })[30 * w + 60] & 255;
        assert!(mid(0xffffff, 20.0) < 90 && mid(0, 240.0) > 165);
        for (w, h) in [(0, 0), (1, 1), (3, 2), (1, 40), (900, 400)] { assert_eq!(glass(&vec![0; w * h], w, h, 9.0, &G).len(), w * h) }
    }
    /// Kenarsız kısa yol, kenarlı hesabın ortasıyla aynı rengi verir
    #[test]
    fn plain_haze_matches_the_glass() {
        let (w, h) = (300, 200);
        let src: Vec<u32> = (0..w * h).map(|i| ((i % w * 255 / w) << 16 | (i / w * 255 / h) << 8 | 0x60) as u32).collect();
        for ground in [20.0, 240.0] {
            let g = Glass { ground: [ground; 3], rim: 0.0, ..G };
            let (a, b) = (glass(&src, w, h, 0.0, &g), glass(&src, w, h, 0.0, &Glass { edge: 0.0, ..g }));
            for y in 30..h - 30 { for x in 30..w - 30 { for s in [0, 8, 16] { let i = y * w + x; assert!((a[i] >> s & 255).abs_diff(b[i] >> s & 255) <= 2, "{x} {y}") } } }
        }
    }
    #[test]
    fn papers_cover_the_window() {
        let db = Default::default();
        for (id, _) in tema::PAPERS {
            let d = tema::drawing(id, [255, 51, 85]).unwrap();
            let p = paint::decode(d.as_bytes(), 1440, 900, &db).unwrap_or_else(|| panic!("{id}"));
            assert!(p.iter().all(|p| p[3] == 255), "{id}");
            // Şerit şerit çizilen, tek parça çizilenle aynı (eğri kenarlarında yuvarlama farkı olur)
            let q = draw(&d, 1440, 900, &db).unwrap();
            let far: Vec<u32> = p.iter().zip(&q).map(|(p, q)| (0..3).map(|i| (p[i] as u32).abs_diff(q >> (16 - 8 * i) & 255)).max().unwrap()).collect();
            assert!(far.iter().all(|d| *d < 40) && far.iter().filter(|d| **d > 2).count() * 200 < far.len(), "{id} {:?}", far.iter().max());
            assert!(p.iter().collect::<std::collections::HashSet<_>>().len() > 200, "{id}");
        }
    }
}
