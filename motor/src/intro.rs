// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Yeni sürümün ilk açılışındaki animasyon: ışıklar çarpışır, logo parçalardan birleşir, perde açılır.
use crate::{css::Rgba, paint::{self, Canvas, R}, tema, text::Shaper};
use std::{sync::Arc, time::Instant};

/// Süre (saniye)
const END: f32 = 3.0;
const BG: Rgba = Rgba(11, 11, 16, 255);
type Pic = Vec<[u8; 4]>;

pub struct Intro {
    line: String,
    /// İlk karede başlar; pencere geç açılırsa animasyon kaçmaz
    from: Option<Instant>,
    /// Logonun halka, gövde ve ok parçaları (kenar pikseli, resimler)
    parts: (u32, Vec<Pic>),
}

/// `t` anının a..b aralığındaki payı, 0..1
fn part(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}
fn out(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}
/// Yerini biraz geçip geri oturur
fn back(x: f32) -> f32 {
    let y = x - 1.0;
    1.0 + 2.4 * y * y * y + 1.4 * y * y
}
fn fade(c: Rgba, a: f32) -> Rgba {
    Rgba(c.0, c.1, c.2, (c.3 as f32 * a.clamp(0.0, 1.0)) as u8)
}

impl Intro {
    pub fn new(line: String) -> Self {
        Self { line, from: None, parts: (0, vec![]) }
    }
    fn load(&mut self, size: u32, db: &Arc<fontdb::Database>) {
        if self.parts.0 == size { return }
        let l: Vec<&str> = crate::surum::logo().lines().collect();
        let pics = [&l[1..2], &l[2..3], &l[3..5]].map(|p| paint::decode(format!("{}{}</svg>", l[0], p.concat()).as_bytes(), size, size, db).unwrap_or_default());
        self.parts = (size, pics.into());
    }
    /// Bir kare çizer. false: bitti
    pub fn draw(&mut self, cv: &mut Canvas, sh: &mut Shaper, db: &Arc<fontdb::Database>, k: f32) -> bool {
        let (w, h) = (cv.w as f32, cv.h as f32);
        let size = (190.0 * k).min(h * 0.36).max(16.0).round() as u32;
        self.load(size, db);
        let t = self.from.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if t < END { self.frame(cv, sh, k, w, h, t) }
        t < END
    }
    fn frame(&self, cv: &mut Canvas, sh: &mut Shaper, k: f32, w: f32, h: f32, t: f32) {
        let size = self.parts.0 as f32;
        let (cx, cy) = (w / 2.0, h / 2.0 - 34.0 * k);
        let red = Rgba(255, 51, 85, 255);
        let round = |cv: &mut Canvas, x: f32, y: f32, r: f32, c: Rgba| cv.rect(R::new(x - r, y - r, 2.0 * r, 2.0 * r), c, [r; 4]);
        // Perde: iki yarı, kırmızı kenarlarıyla yukarı ve aşağı çekilir
        let open = part(t, 2.3, END).powi(3) * (h / 2.0 + 4.0 * k);
        let half = (h / 2.0).round();
        cv.rect(R::new(0.0, -open, w, half), BG, [0.0; 4]);
        cv.rect(R::new(0.0, half + open, w, h - half), BG, [0.0; 4]);
        if t > 2.3 {
            cv.rect(R::new(0.0, half - open - 2.0 * k, w, 2.0 * k), red, [0.0; 4]);
            cv.rect(R::new(0.0, half + open, w, 2.0 * k), red, [0.0; 4]);
        }
        let hide = 1.0 - part(t, 2.0, 2.35);
        if hide <= 0.0 { return }
        // Logonun arkasındaki ışıma
        let glow = part(t, 0.4, 1.0) * hide;
        for i in 0..9 { round(cv, cx, cy, size * (0.35 + 0.075 * i as f32), fade(red, 0.022 * glow)) }
        // İki yandan gelen ışıklar ortada çarpışır
        let go = part(t, 0.0, 0.5).powi(2);
        let end = 1.0 - part(t, 0.5, 0.75);
        if end > 0.0 {
            let len = w * 0.32;
            for i in 0..24 {
                let (x, a) = (len * i as f32 / 24.0, (1.0 - i as f32 / 24.0).powi(2) * end);
                let (seg, th) = (len / 24.0 + 1.0, 3.0 * k);
                cv.rect(R::new(cx * go - x - seg, cy - th / 2.0, seg, th), fade(Rgba(255, 145, 72, 255), a), [0.0; 4]);
                cv.rect(R::new(w - cx * go + x, cy - th / 2.0, seg, th), fade(red, a), [0.0; 4]);
            }
        }
        // Kıvılcımlar
        let s = part(t, 0.5, 1.25);
        if s > 0.0 && s < 1.0 {
            for i in 0..28 {
                let a = i as f32 * 2.399;
                let d = size * (0.3 + 0.1 * ((i * 37) % 11) as f32) * out(s) * 1.5;
                round(cv, cx + a.cos() * d, cy + a.sin() * d, (1.4 + (i % 3) as f32) * k * (1.0 - s * 0.6), fade(if i % 2 == 0 { red } else { Rgba(255, 170, 100, 255) }, 1.0 - s));
            }
        }
        // Logo parçaları yerine oturur
        for (i, (p, (dx, dy))) in self.parts.1.iter().zip([(-1.6, 0.35), (0.0, -1.5), (1.6, -0.5)]).enumerate() {
            let at = 0.4 + 0.1 * i as f32;
            let x = part(t, at, at + 0.6);
            let (far, a) = ((1.0 - back(x)) * size, part(x, 0.0, 0.5) * hide);
            if a <= 0.0 || p.is_empty() { continue }
            let (x, y) = ((cx - size / 2.0 + dx * far).round() as i64, (cy - size / 2.0 + dy * far).round() as i64);
            if a >= 1.0 { cv.stamp(p, self.parts.0 as usize, x, y) } else {
                let q: Pic = p.iter().map(|c| [c[0], c[1], c[2], (c[3] as f32 * a) as u8]).collect();
                cv.stamp(&q, self.parts.0 as usize, x, y);
            }
        }
        // Yazı harf harf yükselir
        let f = sh.pick(&"system-ui".into(), 600, false);
        let (px, gap) = (34.0 * k, 12.0 * k);
        let word = ["K", "I", "Z", "I", "L"];
        let wide: Vec<f32> = word.iter().map(|c| sh.width(f, px, 0.0, c)).collect();
        let mut x = cx - (wide.iter().sum::<f32>() + gap * 4.0) / 2.0;
        let base = cy + size / 2.0 + 58.0 * k;
        for (i, c) in word.iter().enumerate() {
            let a = out(part(t, 0.95 + 0.07 * i as f32, 1.35 + 0.07 * i as f32));
            cv.text(sh, x, base + (1.0 - a) * 22.0 * k, c, f, px, 0.0, fade(Rgba(240, 240, 246, 255), a * hide));
            x += wide[i] + gap;
        }
        let f = sh.pick(&"system-ui".into(), 400, false);
        let engine = crate::surum::engine();
        for (i, (s, px, c)) in [(self.line.as_str(), 15.0 * k, Rgba(160, 160, 178, 255)), (&engine, 13.0 * k, Rgba(255, 107, 132, 255))].into_iter().enumerate() {
            let (l, at) = (sh.width(f, px, 0.0, s), 1.4 + 0.12 * i as f32);
            let (x, y, a) = (cx - l / 2.0, base + (34.0 + 24.0 * i as f32) * k, part(t, at, at + 0.3) * hide);
            // Motorun adındaki "Colors"un her harfi ayrı renkte ve sırayla belirir
            let Some(head) = s.strip_suffix(tema::WORD) else { cv.text(sh, x, y, s, f, px, 0.0, fade(c, a)); continue };
            cv.text(sh, x, y, head, f, px, 0.0, fade(c, a));
            let mut x = x + sh.width(f, px, 0.0, head);
            for (n, (ch, [r, g, b])) in tema::LETTERS.iter().enumerate() {
                let (ch, a) = (ch.to_string(), part(t, at + 0.05 * n as f32, at + 0.3 + 0.05 * n as f32) * hide);
                cv.text(sh, x, y - (1.0 - a) * 6.0 * k, &ch, f, px, 0.0, fade(Rgba(*r, *g, *b, 255), a));
                x += sh.width(f, px, 0.0, &ch);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames() {
        let fonts = crate::text::Fonts::load();
        let mut sh = Shaper::new(fonts.clone());
        // Çok küçük ve büyük pencerede her an çizilebilir
        for (w, h, k) in [(3, 2, 1.0), (640, 400, 1.0), (1500, 900, 2.0)] {
            let mut i = Intro::new("Kizil V.0.0.0".into());
            i.load(((h as f32 * 0.36) as u32).max(16), &fonts.db);
            assert!(i.parts.1.len() == 3 && i.parts.1.iter().all(|p| p.iter().any(|c| c[3] > 0)), "logonun üç parçası da çizilir");
            for n in 0..30 {
                let mut cv = Canvas::new(w, h);
                i.frame(&mut cv, &mut sh, k, w as f32, h as f32, n as f32 * 0.1);
                // Perde açılana kadar arkadaki pencere görünmez
                if n < 6 { assert!(!cv.px.contains(&0xffffff), "{n}") }
                #[cfg(feature = "cek")]
                if w == 640 && n % 3 == 0 {
                    let f = std::env::temp_dir().join(format!("acilis-{n:02}.png"));
                    image::RgbImage::from_fn(640, 400, |x, y| { let p = cv.px[(y * 640 + x) as usize]; image::Rgb([(p >> 16) as u8, (p >> 8) as u8, p as u8]) }).save(f).unwrap();
                }
            }
        }
        let mut i = Intro::new(String::new());
        i.from = Instant::now().checked_sub(std::time::Duration::from_secs(4));
        assert!(!i.draw(&mut Canvas::new(300, 200), &mut sh, &fonts.db, 1.0), "biter");
    }
}
