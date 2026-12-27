// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Temalar: renkler, cam, köşeler ve arka plan. Hazır tema ile kullanıcının değiştirdikleri birleşir (`load`);
//! pencere ve programın kendi sayfaları renklerini buradan alır. "Klasik" hiçbir rengi değiştirmez.
use crate::{css::Rgba, page::html_escape as e, store::Store, surum};
use std::{collections::HashMap, fmt::Write, path::PathBuf, sync::RwLock};

/// Klasik görünümün zemini ve yazısı; bütün koyu griler bu ikisinin arasındadır
const GROUND: [u8; 3] = [13, 13, 18];
const INK: [u8; 3] = [236, 236, 242];

#[derive(Clone, PartialEq, Debug)]
pub struct Tema {
    pub id: &'static str,
    pub ground: [u8; 3],
    pub ink: [u8; 3],
    pub accent: [u8; 3],
    /// Yüzdeler: camın saydamlığı, bulanıklığı, köşelerin yuvarlaklığı (100: klasik), cam kenarının ışığı, arka planın sönüklüğü
    pub clear: u8,
    pub blur: u8,
    pub round: u8,
    pub rim: u8,
    pub dim: u8,
    /// Arka plan: boş, hazır desenin adı ya da `MINE`
    pub paper: String,
    /// Cam nasıl çizilsin: `""` bilgisayara göre, `"evet"` hep hafif, `"hayir"` hep tam
    pub lite: String,
    /// Her değişiklikte artar
    pub rev: u32,
}
/// Kullanıcının kendi resmi
pub const MINE: &str = "resmim";
pub fn mine() -> PathBuf { crate::store::data().join("arkaplan.jpg") }

struct Ready { id: &'static str, name: &'static str, say: &'static str, ground: [u8; 3], ink: [u8; 3], accent: [u8; 3], nums: [u8; 5], paper: &'static str }
const fn ready(id: &'static str, name: &'static str, say: &'static str, ground: [u8; 3], accent: [u8; 3], nums: [u8; 5], paper: &'static str) -> Ready {
    let light = ground[0] as u32 + ground[1] as u32 + ground[2] as u32 > 380;
    Ready { id, name, say, ground, ink: if light { [24, 25, 34] } else { INK }, accent, nums, paper }
}
/// Hazır temalar: saydamlık, bulanıklık, köşe, ışık, sönüklük
const READY: [Ready; 10] = [
    ready("", "Klasik", "Bildiğin Kızıl", GROUND, [255, 51, 85], [0, 40, 100, 0, 0], ""),
    ready("cam", "Sıvı Cam", "Işığı kıran saydam cam", [14, 16, 28], [255, 62, 108], [62, 45, 165, 80, 0], "isik"),
    ready("buz", "Buzlu Cam", "Aydınlık, buğulu cam", [240, 243, 250], [226, 40, 84], [55, 65, 165, 90, 0], "bulut"),
    ready("mat", "Mat", "Düz, parlamayan, sakin", [32, 31, 33], [201, 84, 88], [0, 40, 60, 0, 0], ""),
    ready("gece", "Simsiyah", "OLED ekran için tam siyah", [0, 0, 0], [255, 51, 85], [0, 40, 100, 0, 0], ""),
    ready("gunduz", "Aydınlık", "Beyaz ve ferah", [244, 244, 248], [222, 34, 72], [0, 40, 110, 0, 0], ""),
    ready("tepe", "Kızıl Tepeler", "Akşam güneşi ve tepeler", [30, 12, 20], [255, 84, 72], [55, 40, 130, 50, 0], "tepe"),
    ready("dalga", "Derin Deniz", "Lacivert dalgalar", [8, 20, 38], [44, 132, 246], [55, 45, 140, 55, 0], "dalga"),
    ready("orman", "Sisli Orman", "Yeşil ve dingin", [12, 26, 22], [26, 152, 102], [50, 45, 130, 40, 0], "orman"),
    ready("neon", "Neon", "Gece, ızgara ve ışık", [16, 8, 32], [240, 48, 168], [55, 35, 90, 70, 0], "neon"),
];
/// Arka planlar: hepsi programın içinde çizilir
pub const PAPERS: [(&str, &str); 8] = [("isik", "Kuzey Işığı"), ("tepe", "Kızıl Tepeler"), ("halka", "Halkalar"), ("dalga", "Derin Deniz"), ("orman", "Sisli Orman"), ("gunes", "Gün Batımı"), ("neon", "Neon Izgara"), ("bulut", "Bulut")];
/// Tek basışla seçilen vurgu renkleri. Mor yok: o gizli sekmenin rengi
const SWATCH: [(&str, [u8; 3]); 12] = [
    ("Kızıl", [255, 51, 85]), ("Mercan", [240, 96, 72]), ("Turuncu", [214, 92, 24]), ("Altın", [176, 124, 16]), ("Yeşil", [22, 146, 92]), ("Turkuaz", [12, 138, 158]),
    ("Gök", [36, 146, 220]), ("Mavi", [47, 116, 240]), ("Çivit", [84, 92, 232]), ("Pembe", [214, 56, 142]), ("Gül", [196, 84, 112]), ("Gri", [104, 108, 128]),
];
/// Ayarlanabilen sayılar: anahtar, ad, açıklama, en az, en çok
const NUMS: [(&str, &str, &str, u8, u8); 5] = [
    ("saydam", "Saydamlık", "Menülerin ve çubukların arkasını ne kadar göstereceği. 0: cam kapalı", 0, 90),
    ("bulanik", "Bulanıklık", "Camın arkasındaki görüntü ne kadar buğulu olsun", 0, 100),
    ("kose", "Köşe yuvarlaklığı", "Düğmelerin, menülerin ve kutuların köşeleri", 0, 200),
    ("isilti", "Cam kenarı ışığı", "Kenarlarda parlayan ince ışık", 0, 100),
    ("sonuk", "Arka planı söndür", "Resim göz yoruyorsa artır", 0, 85),
];

static NOW: RwLock<Option<Tema>> = RwLock::new(None);
fn plain() -> Tema { build(&serde_json::Value::Null, "", "") }
/// Şu anki temaya bakar; kopyalamaz
pub fn with<T>(f: impl FnOnce(&Tema) -> T) -> T {
    match NOW.read() {
        Ok(g) if g.is_some() => f(g.as_ref().unwrap()),
        _ => f(&plain()),
    }
}
pub fn load(s: &Store) {
    let mut t = build(&s.v["tema"], &s.str("renk", ""), &s.str("hafif", ""));
    if let Ok(mut g) = NOW.write() { t.rev = g.as_ref().map_or(1, |o| o.rev + 1); *g = Some(t); }
}
fn light(c: [u8; 3]) -> f32 { (c[0] as f32 * 0.299 + c[1] as f32 * 0.587 + c[2] as f32 * 0.114) / 255.0 }
pub fn hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() { return None }
    let b = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}
fn build(v: &serde_json::Value, renk: &str, lite: &str) -> Tema {
    let r = READY.iter().find(|r| v["id"] == r.id).unwrap_or(&READY[0]);
    let col = |k: &str| v[k].as_str().and_then(hex);
    let ground = col("zemin").unwrap_or(r.ground);
    let num = |i: usize| v[NUMS[i].0].as_u64().map_or(r.nums[i], |n| n.clamp(NUMS[i].3 as u64, NUMS[i].4 as u64) as u8);
    let paper = v["resim"].as_str().unwrap_or(r.paper);
    let known = paper == MINE || PAPERS.iter().any(|p| p.0 == paper);
    // Seçilen zemin temanınkinden ayrı bir tondaysa yazı rengi de ona göre seçilir
    let (l, was) = (light(ground), light(r.ground));
    let ink = col("yazi").filter(|c| (light(*c) - l).abs() > 0.25).unwrap_or(if (l > 0.5) == (was > 0.5) { r.ink } else if l > 0.5 { [24, 25, 34] } else { INK });
    Tema {
        id: r.id, ground, ink,
        accent: col("vurgu").unwrap_or(if r.id.is_empty() { surum::COLORS.iter().find(|c| c.0 == renk).map_or(r.accent, |c| c.2) } else { r.accent }),
        clear: num(0), blur: num(1), round: num(2), rim: num(3), dim: num(4), paper: if known { paper.into() } else { String::new() },
        lite: lite.into(), rev: 0,
    }
}

impl Tema {
    /// Zemini açık renk
    pub fn day(&self) -> bool { light(self.ground) > 0.5 }
    /// Koyu griler olduğu gibi kalır
    fn same(&self) -> bool { self.ground == GROUND && self.ink == INK }
    pub fn glassy(&self) -> bool { self.clear > 0 }
    /// Klasik görünümün rengini bu temaya çevirir. Griler zeminle yazı arasında aynı uzaklıkta kalır; renkler açık zeminde okunacak kadar koyulaşır
    pub fn tone(&self, c: Rgba) -> Rgba {
        if self.same() { return c }
        let (hi, lo) = (c.0.max(c.1).max(c.2), c.0.min(c.1).min(c.2));
        if hi - lo <= 20 {
            let v = (c.0 as f32 + c.1 as f32 + c.2 as f32) / 3.0;
            let t = ((v - 14.7) / (238.0 - 14.7)).clamp(0.0, 1.0);
            let m = |i: usize| (self.ground[i] as f32 + (self.ink[i] as f32 - self.ground[i] as f32) * t).round() as u8;
            return Rgba(m(0), m(1), m(2), c.3);
        }
        if !self.day() { return c }
        // Koyu zeminin rengi açılır, soluk yazının rengi koyulaşır
        let l = (hi as f32 + lo as f32) / 510.0;
        let to = if l < 0.27 { 1.0 - l * 0.7 } else if l > 0.56 { 0.36 } else { return c };
        let k = |v: u8| { let d = v as f32 / 255.0 - l; let room = if l < 0.27 { 0.5 } else { 0.62 }; ((to + d * room).clamp(0.0, 1.0) * 255.0) as u8 };
        Rgba(k(c.0), k(c.1), k(c.2), c.3)
    }
    /// Camın üstündeki kutuların rengi: arkası görünsün diye yarı saydam
    fn film(&self, a: u8, day: Rgba) -> Rgba { if self.day() { day } else { Rgba(self.ink[0], self.ink[1], self.ink[2], a) } }
    pub fn field(&self) -> Rgba { if self.glassy() { self.film(26, Rgba(255, 255, 255, 130)) } else { self.tone(Rgba(32, 32, 43, 255)) } }
    pub fn line(&self) -> Rgba { if self.glassy() { self.film(46, Rgba(20, 24, 40, 34)) } else { self.tone(Rgba(44, 44, 57, 255)) } }
    /// Cam üstünde soluk yazı biraz daha belirgin
    pub fn dim(&self) -> Rgba { self.tone(if self.glassy() { Rgba(176, 176, 190, 255) } else { Rgba(143, 143, 160, 255) }) }
    /// Vurgu renginin üstündeki yazı
    pub fn on_accent(&self) -> Rgba { if light(self.accent) > 0.66 { Rgba(20, 20, 26, 255) } else if self.same() { Rgba(INK[0], INK[1], INK[2], 255) } else { Rgba(255, 255, 255, 255) } }
    /// Köşe yarıçapı; tam yuvarlak olanlar (nokta, hap) yuvarlak kalır
    pub fn bend(&self, rad: f32, side: f32) -> f32 {
        if self.round == 100 || rad <= 0.0 || rad * 2.0 >= side - 0.6 { rad } else { (rad * self.round as f32 / 100.0).min(side / 2.0) }
    }
}

// ---- programın kendi sayfaları ----

/// Sayfanın zemininin saydam kalacağını pencereye söyleyen renkler: arkaya arka planın kendisi ya da buğulusu çizilir
pub const CLEAR: Rgba = Rgba(1, 2, 3, 1);
pub const MISTY: Rgba = Rgba(1, 2, 3, 2);
/// Sayfanın zemini için ek kural; `start`: başlangıç sayfası arka planı net gösterir
pub fn ground_css(start: bool) -> &'static str {
    with(|t| if t.paper.is_empty() { "" } else if start { "<style>html{background:#01020301!important}</style>" } else { "<style>html{background:#01020302}</style>" })
}
/// Sayfanın biçemlerindeki renkleri ve köşeleri temaya çevirir. Yazılara, adreslere ve logoya dokunmaz
pub fn dress(html: String) -> String { with(|t| if t.same() && t.round == 100 && !t.glassy() { html } else { retone(t, &html) }) }
fn retone(t: &Tema, html: &str) -> String {
    let b = html.as_bytes();
    let mut o = String::with_capacity(html.len() + 64);
    let (mut i, mut from, mut tag, mut css) = (0, 0, false, false);
    while i < b.len() {
        match b[i] {
            b'<' => {
                let rest = &html[i..];
                // Logo ve resimler kendi renklerinde kalır; tek renkli simgeler çevrilir
                if rest.starts_with("<svg") && !rest[..rest.find('>').unwrap_or(0)].contains("0 0 24 24") {
                    i += rest.find("</svg>").unwrap_or(rest.len());
                    continue;
                }
                if rest.starts_with("<style") { css = true } else if rest.starts_with("</style") { css = false }
                tag = true;
            }
            b'>' => tag = false,
            b'#' if (tag || css) && i > 0 && (matches!(b[i - 1], b':' | b' ' | b'(' | b',') || html[..i].ends_with("fill=\"") || html[..i].ends_with("stroke=\"")) => {
                let n = b[i + 1..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
                if let (6, Some([r, g, bl])) = (n, html.get(i..i + 7).and_then(hex)) {
                    let fill = ["background:", "background-color:"].iter().any(|k| html[..i].ends_with(k));
                    let gray = r.max(g).max(bl) - r.min(g).min(bl) <= 20 && r < 60;
                    // Zemindeki parlak renk (site kutucuğu, düğme) olduğu gibi kalır, yalnızca yazıların rengi koyulaşır
                    let c = if fill && r.max(g).max(bl) > 120 { Rgba(r, g, bl, 255) } else { t.tone(Rgba(r, g, bl, 255)) };
                    let glass = t.glassy() && !t.paper.is_empty() && fill && gray;
                    let c = if glass && t.day() { Rgba(255, 255, 255, 255) } else { c };
                    o.push_str(&html[from..i]);
                    let _ = write!(o, "#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
                    // Kutuların zemini cam gibi arkasını gösterir
                    if glass { let _ = write!(o, "{:02x}", 255 - (t.clear as u32 * 255 / 100 * 7 / 10) as u8); }
                    from = i + 7;
                    i += 7;
                    continue;
                }
            }
            b'b' if (tag || css) && t.round != 100 && html[i..].starts_with("border-radius:") => {
                let at = i + 14;
                let n = b[at..].iter().take_while(|c| c.is_ascii_digit()).count();
                if let Some(v) = html[at..at + n].parse::<u32>().ok().filter(|v| (6..=16).contains(v) && html[at + n..].starts_with("px")) {
                    o.push_str(&html[from..at]);
                    let _ = write!(o, "{}", v * t.round as u32 / 100);
                    from = at + n;
                }
                i = at + n;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    o.push_str(&html[from..]);
    o
}
/// "Colors" yazısının harfleri, hepsi ayrı renkte
pub const LETTERS: [(char, [u8; 3]); 6] = [('C', [255, 77, 94]), ('o', [255, 152, 28]), ('l', [222, 178, 16]), ('o', [40, 190, 120]), ('r', [47, 148, 255]), ('s', [178, 104, 255])];
pub const WORD: &str = "Colors";
/// Motorun adındaki "Colors" sayfalarda da renkli yazılır
pub fn colors(html: String) -> String {
    let word: String = LETTERS.iter().map(|(c, k)| format!("<span style=\"color:rgb({},{},{})\">{c}</span>", k[0], k[1], k[2])).collect();
    html.replace(&format!("Kızıl&amp;{WORD}"), &format!("Kızıl&amp;{word}"))
}

// ---- arka planlar ----

/// Hazır desenin çizimi; `a`: vurgu rengi (yalnızca "Halkalar" kullanır)
pub fn drawing(id: &str, a: [u8; 3]) -> Option<String> {
    let mut d = String::new(); // tanımlar
    let mut s = String::new(); // şekiller
    let glow = |d: &mut String, n: usize, c: &str, o: f32| { let _ = write!(d, "<radialGradient id=\"g{n}\"><stop offset=\"0\" stop-color=\"{c}\" stop-opacity=\"{o}\"/><stop offset=\".35\" stop-color=\"{c}\" stop-opacity=\"{:.3}\"/><stop offset=\".7\" stop-color=\"{c}\" stop-opacity=\"{:.3}\"/><stop offset=\"1\" stop-color=\"{c}\" stop-opacity=\"0\"/></radialGradient>", o * 0.62, o * 0.16); };
    let blob = |s: &mut String, n: usize, x: i32, y: i32, rx: i32, ry: i32, turn: i32| { let _ = write!(s, "<ellipse cx=\"{x}\" cy=\"{y}\" rx=\"{rx}\" ry=\"{ry}\" fill=\"url(#g{n})\" transform=\"rotate({turn} {x} {y})\"/>"); };
    let sky = |d: &mut String, l: &[(f32, &str)]| { d.push_str("<linearGradient id=\"sky\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">"); for (o, c) in l { let _ = write!(d, "<stop offset=\"{o}\" stop-color=\"{c}\"/>"); } d.push_str("</linearGradient>"); };
    // Dalgalı sırt: birkaç sinüsün toplamı; altı kenara kadar dolu
    let ridge = |base: f32, tall: f32, seed: f32| { let mut p = String::from("M-10 910"); for i in 0..=73 { let x = i as f32 * 20.0 - 10.0; let y = base - tall * ((x / 310.0 + seed).sin() * 0.55 + (x / 137.0 + seed * 2.7).sin() * 0.28 + (x / 71.0 + seed * 5.1).sin() * 0.1); let _ = write!(p, "L{x:.0} {y:.1}"); } p + "L1460 910Z" };
    match id {
        "isik" => {
            sky(&mut d, &[(0.0, "#0a0c1f"), (0.55, "#14123a"), (1.0, "#0c1030")]);
            for (n, (c, o)) in [("#ff2e74", 0.85), ("#3f6bff", 0.85), ("#12d6c0", 0.7), ("#ff8a3c", 0.65), ("#9a4dff", 0.75)].into_iter().enumerate() { glow(&mut d, n, c, o) }
            blob(&mut s, 1, 1130, 190, 760, 300, -24); blob(&mut s, 4, 640, 120, 620, 230, 14); blob(&mut s, 0, 230, 420, 700, 260, -34);
            blob(&mut s, 2, 1120, 760, 720, 230, -18); blob(&mut s, 3, 420, 860, 520, 200, 8); blob(&mut s, 0, 900, 470, 420, 120, -28);
        }
        "bulut" => {
            sky(&mut d, &[(0.0, "#e9eefb"), (0.6, "#f6eef6"), (1.0, "#fdeee6")]);
            for (n, (c, o)) in [("#9fc4ff", 0.95), ("#ffb3c8", 0.95), ("#ffd9a6", 0.9), ("#c3b6ff", 0.9), ("#a6ecdf", 0.9)].into_iter().enumerate() { glow(&mut d, n, c, o) }
            blob(&mut s, 0, 1160, 160, 640, 330, -18); blob(&mut s, 3, 520, 120, 560, 260, 12); blob(&mut s, 1, 200, 520, 620, 330, -28);
            blob(&mut s, 2, 760, 860, 660, 280, 6); blob(&mut s, 4, 1280, 720, 560, 280, -14);
        }
        "tepe" | "gunes" => {
            let hill = id == "tepe";
            sky(&mut d, if hill { &[(0.0, "#2a0f26"), (0.38, "#7c1f3b"), (0.62, "#e2503c"), (0.8, "#ffa257")] } else { &[(0.0, "#1d1440"), (0.35, "#6a2a78"), (0.6, "#e65a72"), (0.74, "#ffb26b")] });
            glow(&mut d, 0, "#ffd9a0", 0.9);
            let _ = write!(d, "<linearGradient id=\"sun\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#fff0c4\"/><stop offset=\"1\" stop-color=\"#ff8a55\"/></linearGradient>");
            let (x, y, r) = if hill { (1010, 520, 92) } else { (720, 600, 130) };
            blob(&mut s, 0, x, y, 560, 360, 0);
            let _ = write!(s, "<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"url(#sun)\"/>");
            if hill {
                for (b, t, q, c) in [(610.0, 74.0, 0.4, "#b23a45"), (680.0, 84.0, 2.1, "#84263d"), (752.0, 78.0, 4.4, "#561a33"), (832.0, 62.0, 1.3, "#2e1024")] { let _ = write!(s, "<path d=\"{}\" fill=\"{c}\"/>", ridge(b, t, q)); }
            } else {
                let _ = write!(d, "<linearGradient id=\"sea\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#a8406e\"/><stop offset=\"1\" stop-color=\"#1a1238\"/></linearGradient>");
                s.push_str("<path d=\"M0 640H1440V900H0Z\" fill=\"url(#sea)\"/>");
                for i in 0..9 { let (w, y) = (250.0 - 17.0 * i as f32, 654.0 + 24.0 * i as f32); let _ = write!(s, "<rect x=\"{:.0}\" y=\"{y:.0}\" width=\"{w:.0}\" height=\"{}\" rx=\"4\" fill=\"#ffc48a\" opacity=\"{:.2}\"/>", 720.0 - w / 2.0 + if i % 2 == 0 { 16.0 } else { -14.0 }, 9 - i / 2, 0.75 - 0.075 * i as f32); }
            }
        }
        "dalga" => {
            sky(&mut d, &[(0.0, "#071427"), (0.5, "#0c2c55"), (1.0, "#0a4a78")]);
            glow(&mut d, 0, "#3aa0ff", 0.55); glow(&mut d, 1, "#19d3c5", 0.4);
            blob(&mut s, 0, 1080, 200, 640, 360, -12); blob(&mut s, 1, 260, 360, 520, 240, 14);
            for (b, t, q, c) in [(500.0, 58.0, 0.2, "#11508c"), (580.0, 66.0, 2.6, "#0f447b"), (664.0, 62.0, 4.9, "#0c3767"), (748.0, 56.0, 1.4, "#0a2a52"), (828.0, 46.0, 3.3, "#081e3d")] {
                let p = ridge(b, t, q);
                let _ = write!(s, "<path d=\"{p}\" fill=\"{c}\" stroke=\"#7cc6ff\" stroke-opacity=\".28\" stroke-width=\"2\"/>");
            }
        }
        "orman" => {
            sky(&mut d, &[(0.0, "#10292a"), (0.45, "#2b5a50"), (0.8, "#7fa891")]);
            glow(&mut d, 0, "#dff2d8", 0.6);
            blob(&mut s, 0, 1020, 330, 620, 330, 0);
            for (n, (b, c)) in [(560.0, "#54857a"), (640.0, "#37655a"), (730.0, "#1f463e"), (830.0, "#0f2a26")].into_iter().enumerate() {
                let q = n as f32 * 1.9 + 0.5;
                let mut p = ridge(b, 40.0, q);
                // Çam ağaçları sırtın üstünde durur
                let step = 34.0 + 12.0 * n as f32;
                for i in 0..(1500.0 / step) as i32 {
                    let x = i as f32 * step + ((i * 37 + n as i32 * 11) % 17) as f32;
                    let y = b - 40.0 * ((x / 310.0 + q).sin() * 0.55 + (x / 137.0 + q * 2.7).sin() * 0.28 + (x / 71.0 + q * 5.1).sin() * 0.1) + 10.0;
                    let h = (46.0 + 20.0 * n as f32) * (0.7 + ((i * 53 + n as i32 * 7) % 10) as f32 * 0.055);
                    let w = h * 0.22;
                    let _ = write!(p, "M{x:.0} {:.0}L{:.0} {:.0}L{:.0} {:.0}L{:.0} {y:.0}H{:.0}L{:.0} {:.0}L{:.0} {:.0}Z", y - h, x + w * 0.62, y - h * 0.5, x + w * 0.4, y - h * 0.5, x + w, x - w, x - w * 0.4, y - h * 0.5, x - w * 0.62, y - h * 0.5);
                }
                let _ = write!(s, "<path d=\"{p}\" fill=\"{c}\" fill-rule=\"nonzero\"/>");
            }
        }
        "neon" => {
            sky(&mut d, &[(0.0, "#0c0420"), (0.45, "#2a0a52"), (0.6, "#7a1580")]);
            glow(&mut d, 0, "#ff3fb4", 0.7); glow(&mut d, 1, "#28e0ff", 0.4);
            let _ = write!(d, "<linearGradient id=\"sun\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0\" stop-color=\"#ffd35c\"/><stop offset=\"1\" stop-color=\"#ff2f9a\"/></linearGradient>");
            d.push_str("<clipPath id=\"cut\"><circle cx=\"1040\" cy=\"430\" r=\"151\"/></clipPath>");
            blob(&mut s, 0, 1000, 540, 860, 320, 0); blob(&mut s, 1, 180, 160, 460, 240, 20);
            s.push_str("<circle cx=\"1040\" cy=\"430\" r=\"150\" fill=\"url(#sun)\"/>");
            for i in 0..5 { let _ = write!(s, "<rect clip-path=\"url(#cut)\" x=\"880\" y=\"{}\" width=\"320\" height=\"{}\" fill=\"#4d0f69\"/>", 430 + i * 26, 5 + i * 2); }
            s.push_str("<path d=\"M0 560H1440V900H0Z\" fill=\"#120428\"/><g stroke=\"#ff4fc3\" stroke-opacity=\".75\" stroke-width=\"2\">");
            for i in -14..=14 { let _ = write!(s, "<path d=\"M{} 560L{} 900\"/>", 720 + i * 60, 720 + i * 250); }
            for i in 0..9 { let y = 560.0 + 340.0 * (i as f32 / 8.5).powf(2.1); let _ = write!(s, "<path d=\"M0 {y:.1}H1440\"/>"); }
            s.push_str("</g>");
        }
        "halka" => {
            let h = surum::hex(a);
            let k = |p: f32| surum::hex(a.map(|v| (v as f32 * p + 12.0 * (1.0 - p)) as u8));
            sky(&mut d, &[(0.0, &k(0.1)), (1.0, &k(0.24))]);
            glow(&mut d, 0, &h, 0.5);
            blob(&mut s, 0, 1090, 450, 620, 520, 0);
            // Logodaki halka gibi: kalın yaylar ortadan dışarı incelir
            for i in 0..9 {
                let r = 90.0 + 74.0 * i as f32;
                let round = std::f32::consts::TAU * r;
                let _ = write!(s, "<circle cx=\"1090\" cy=\"450\" r=\"{r:.0}\" fill=\"none\" stroke=\"{h}\" stroke-opacity=\"{:.2}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-dasharray=\"{:.0} {:.0}\" transform=\"rotate({} 1090 450)\"/>", 0.62 - 0.06 * i as f32, 26 - 2 * i, round * 0.72, round * 0.28, i * 47);
            }
        }
        _ => return None,
    }
    Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1440\" height=\"900\" viewBox=\"0 0 1440 900\"><defs>{d}</defs><rect width=\"1440\" height=\"900\" fill=\"url(#sky)\"/>{s}</svg>"))
}

// ---- ayar sayfası ----

/// `kizil:temalar` altındaki işler; ayar değiştiyse true
pub fn change(s: &mut Store, what: &str, q: &HashMap<String, String>) -> bool {
    let get = |k: &str| q.get(k).map_or("", |v| v.as_str());
    if !s.v["tema"].is_object() { s.v["tema"] = serde_json::json!({}) }
    match what {
        "tema-sec" => {
            let Some(r) = READY.iter().find(|r| r.id == get("t")) else { return false };
            s.v["tema"] = serde_json::json!({ "id": r.id });
            s.v["renk"] = serde_json::json!("");
        }
        "tema-vurgu" => { let Some(c) = hex(get("c")) else { return false }; s.v["tema"]["vurgu"] = surum::hex(c).into() }
        "tema-resim" => {
            let p = get("r");
            if !p.is_empty() && p != MINE && !PAPERS.iter().any(|x| x.0 == p) { return false }
            s.v["tema"]["resim"] = p.into();
        }
        "tema-ayar" => {
            let now = build(&s.v["tema"], &s.str("renk", ""), "");
            // Değişmeyen renk seçilmiş sayılmaz: yazı rengi zemine uymayı sürdürür
            for (k, was) in [("zemin", now.ground), ("vurgu", now.accent), ("yazi", now.ink)] {
                if let Some(c) = hex(get(k)).filter(|c| *c != was) { s.v["tema"][k] = surum::hex(c).into() }
            }
            for (i, n) in NUMS.iter().enumerate() {
                let was = [now.clear, now.blur, now.round, now.rim, now.dim][i];
                if let Some(v) = get(n.0).parse::<f32>().ok().map(|v| v.clamp(n.3 as f32, n.4 as f32) as u8).filter(|v| *v != was) { s.v["tema"][n.0] = v.into() }
            }
            if q.contains_key("hafif") { s.v["hafif"] = get("hafif").into() }
        }
        "tema-sifirla" => {
            let id = s.v["tema"]["id"].as_str().unwrap_or("").to_string();
            s.v["tema"] = serde_json::json!({ "id": id });
        }
        _ => return false,
    }
    s.save();
    load(s);
    true
}
/// Kutucuklardaki küçük resim
fn small(id: &str, a: [u8; 3]) -> String { drawing(id, a).map_or(String::new(), |d| format!("url(data:image/svg+xml;base64,{})", crate::canvas::base64(d.as_bytes()))) }
pub fn page(s: &Store) -> String {
    let t = build(&s.v["tema"], &s.str("renk", ""), &s.str("hafif", ""));
    // Kutucuklardaki renkler `rgb()` ile yazılır: `retone` onları şu anki temaya çevirmez
    let rgb = |c: [u8; 3]| format!("rgb({},{},{})", c[0], c[1], c[2]);
    let rgba = |c: [u8; 3], a: f32| format!("rgba({},{},{},{a})", c[0], c[1], c[2]);
    let cards: String = READY.iter().map(|r| {
        let back = if r.paper.is_empty() { rgb(r.ground) } else { format!("{} {} center/cover", rgb(r.ground), small(r.paper, r.accent)) };
        let a = if r.nums[0] > 0 { 0.42 } else { 1.0 };
        let up = r.ground.map(|v| if light(r.ground) > 0.5 { v.saturating_sub(14) } else { v.saturating_add(16) });
        let rad = 9 * r.nums[2] as u32 / 100;
        let edge = if r.nums[0] > 0 { "rgba(255,255,255,.45)".into() } else { rgba(r.ink, 0.12) };
        format!("<a class=\"t{}\" href=\"kizil:tema-sec?t={}\"><span class=\"w\" style=\"background:{back}\"><i style=\"left:0;top:0;right:0;height:26px;background:{}\"></i><i style=\"left:8px;top:7px;width:44px;height:12px;border-radius:{}.0px;background:{}\"></i><i style=\"left:60px;top:7px;right:10px;height:12px;border-radius:{}.0px;background:{}\"></i><i style=\"right:12px;top:34px;width:74px;height:52px;border-radius:{rad}.0px;background:{};border:1px solid {edge}\"></i><i style=\"right:46px;top:44px;width:30px;height:5px;border-radius:3px;background:{}\"></i><i style=\"right:24px;top:56px;width:52px;height:5px;border-radius:3px;background:{}\"></i><i style=\"right:34px;top:68px;width:42px;height:5px;border-radius:3px;background:{}\"></i></span><b>{}</b><small>{}</small></a>",
            if r.id == t.id { " on" } else { "" }, r.id, rgba(up, a), rad.min(6), rgb(r.accent), rad.min(6), rgba(r.ink, 0.14), rgba(up, a), rgb(r.accent), rgba(r.ink, 0.6), rgba(r.ink, 0.6), r.name, r.say)
    }).collect();
    let dots: String = SWATCH.iter().map(|(n, c)| format!("<a class=\"c{}\" title=\"{n}\" href=\"kizil:tema-vurgu?c={}\" style=\"background:{}\"></a>", if *c == t.accent { " on" } else { "" }, surum::hex(*c).trim_start_matches('#'), rgb(*c))).collect();
    let pic = |id: &str, name: &str, back: String| format!("<a class=\"p{}\" href=\"kizil:tema-resim?r={id}\"><span style=\"background:{back}\"></span>{name}</a>", if id == t.paper { " on" } else { "" });
    let own = if mine().is_file() { pic(MINE, "Kendi resmim", rgb(t.accent)) } else { String::new() };
    let papers: String = PAPERS.iter().map(|(id, n)| pic(id, n, format!("{} center/cover", small(id, t.accent)))).collect();
    let color = |k: &str, n: &str, d: &str, c: [u8; 3]| format!("<label class=\"set\"><div>{n}<p>{d}</p></div><input type=\"color\" name=\"{k}\" value=\"{}\"></label>", surum::hex(c));
    let vals = [t.clear, t.blur, t.round, t.rim, t.dim];
    let bars: String = NUMS.iter().zip(vals).map(|((k, n, d, lo, hi), v)| format!("<label class=\"set\"><div>{n}<p>{d}</p></div><b class=\"n\">%{v}</b><input type=\"range\" name=\"{k}\" min=\"{lo}\" max=\"{hi}\" step=\"1\" value=\"{v}\"></label>")).collect();
    let lite: String = [("", "Bilgisayara göre (önerilen)"), ("evet", "Hafif"), ("hayir", "Hep tam cam")].map(|(v, n)| format!("<option value=\"{v}\"{}>{n}</option>", if v == t.lite { " selected" } else { "" })).concat();
    crate::own::shell("Temalar", &format!("<style>.wrap{{max-width:960px}}.ts{{display:grid;grid-template-columns:repeat(auto-fill,minmax(168px,1fr));gap:14px;margin:14px 0 8px}}.t{{display:block;background:#17171f;border:2px solid #22222d;border-radius:14px;padding:8px 8px 10px;color:#ececf2}}.t:hover,.p:hover{{border-color:#55556a}}.t.on,.p.on{{border-color:#ff3355}}.t b{{display:block;margin:9px 4px 0;font-size:15px}}.t small{{display:block;margin:0 4px;color:#8f8fa0;font-size:12.5px}}
.w{{display:block;position:relative;height:96px;border-radius:9px;overflow:hidden}}.w i{{position:absolute;display:block}}.cs{{display:flex;flex-wrap:wrap;gap:12px;margin:12px 0}}.c{{display:block;width:38px;height:38px;border-radius:19px;border:3px solid transparent}}.c.on{{border-color:#ececf2}}
.ps{{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:12px;margin:12px 0}}.p{{display:block;background:#17171f;border:2px solid #22222d;border-radius:12px;padding:6px 6px 8px;color:#ececf2;font-size:13.5px;text-align:center}}.p span{{display:block;height:76px;border-radius:8px;margin-bottom:6px}}
input[type=range]{{width:230px;accent-color:#ff3355}}input[type=color]{{width:64px;height:36px}}.n{{width:48px;text-align:right;font-weight:600;color:#a9a9b8}}.go{{display:flex;gap:12px;margin:18px 0}}</style>
<div class=\"wrap\"><h1>Temalar ve renkler</h1><p>Temaya basınca hemen değişir. Sonra rengini, camını ve arka planını istediğin gibi ayarla.</p><div class=\"ts\">{cards}</div>
<h2>Vurgu rengi</h2><div class=\"cs\">{dots}</div>
<h2>Arka plan</h2><div class=\"ps\">{}{papers}{own}</div><p><a class=\"btn g\" href=\"kizil:tema-dosya\">Kendi resmini seç</a></p>
<h2>İnce ayar</h2><form action=\"kizil:tema-ayar\">{}{}{}{bars}<div class=\"set\"><div>Cam çizimi<p>Zayıf bilgisayarda ve akıllı tahtada hafif cam kullanılır: görünüş yakın, yük çok az</p></div><select name=\"hafif\">{lite}</select></div>
<div class=\"go\"><button>Uygula</button><a class=\"btn g\" href=\"kizil:tema-sifirla\">Bu temanın ilk hâline dön</a></div></form><p><a href=\"kizil:ayarlar\">Bütün ayarlar</a></p></div>",
        pic("", "Yok", rgb(t.ground)), color("zemin", "Zemin rengi", "Çubukların, menülerin ve sayfaların rengi", t.ground), color("vurgu", "Vurgu rengi", "Düğmelerin ve çizgilerin rengi", t.accent), color("yazi", "Yazı rengi", "Zeminde okunmayan renk kabul edilmez", t.ink)))
}
/// Seçilen resmi küçültüp saklar. Telefon resimleri yan yatmasın diye çekim yönü uygulanır
pub fn keep(p: &std::path::Path) -> Result<(), String> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let bad = |_| e("Bu dosya resim olarak açılamadı.").to_string();
    let mut r = ImageReader::open(p).map_err(|_| "Dosya okunamadı.".to_string())?.with_guessed_format().map_err(|_| "Dosya okunamadı.".to_string())?;
    let mut l = image::Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(16_000), Some(16_000), Some(600 << 20));
    r.limits(l);
    let mut d = r.into_decoder().map_err(bad)?;
    let turn = d.orientation().ok();
    let mut i = DynamicImage::from_decoder(d).map_err(bad)?;
    if let Some(o) = turn { i.apply_orientation(o) }
    if i.width().max(i.height()) > 2560 { i = i.thumbnail(2560, 2560) }
    let to = mine();
    let tmp = to.with_extension("yeni");
    let f = std::fs::File::create(&tmp).map_err(|_| "Resim saklanamadı.".to_string())?;
    let mut f = std::io::BufWriter::new(f);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 90).encode_image(&i.to_rgb8()).map_err(|_| "Resim saklanamadı.".to_string())?;
    drop(f);
    std::fs::rename(&tmp, &to).map_err(|_| "Resim saklanamadı.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn of(v: serde_json::Value) -> Tema { build(&v, "", "") }

    #[test]
    fn classic_is_untouched() {
        let t = of(json!(null));
        for c in [Rgba(13, 13, 18, 255), Rgba(200, 200, 214, 90), Rgba(255, 170, 60, 255)] { assert_eq!(t.tone(c), c) }
        assert_eq!((t.field(), t.line(), t.dim(), t.accent), (Rgba(32, 32, 43, 255), Rgba(44, 44, 57, 255), Rgba(143, 143, 160, 255), [255, 51, 85]));
        assert_eq!(build(&json!(null), "mavi", "").accent, [47, 116, 240], "eski sürümde seçilen renk kalır");
        assert_eq!(of(json!({"id": "yok", "resim": "../x", "saydam": 9999, "zemin": "kırık"})), Tema { clear: 90, ..of(json!(null)) });
    }
    #[test]
    fn readable_everywhere() {
        let far = |a: Rgba, b: Rgba| {
            let l = |c: Rgba| { let f = |v: u8| { let v = v as f32 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }; 0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2) };
            let (a, b) = (l(a) + 0.05, l(b) + 0.05);
            a.max(b) / a.min(b)
        };
        for r in &READY {
            let t = of(json!({"id": r.id}));
            let panel = t.tone(Rgba(23, 23, 31, 255));
            for c in [Rgba(236, 236, 242, 255), Rgba(143, 143, 160, 255), Rgba(255, 107, 132, 255), Rgba(255, 170, 60, 255)] { assert!(far(t.tone(c), panel) > 3.6, "{} {c:?} {:?} {}", r.id, t.tone(c), far(t.tone(c), panel)) }
            assert!(far(t.on_accent(), Rgba(t.accent[0], t.accent[1], t.accent[2], 255)) > 2.9, "{}", r.id);
            assert!(r.paper.is_empty() || drawing(r.paper, r.accent).is_some());
        }
        // Koyu temada açık zemin seçilince yazı kendiliğinden koyulaşır; okunmayan yazı rengi kabul edilmez
        let t = of(json!({"id": "cam", "zemin": "#fafafa", "yazi": "#f0f0f0"}));
        assert!(t.day() && light(t.ink) < 0.2);
    }
    #[test]
    fn retones_styles_only() {
        let t = of(json!({"id": "gunduz"}));
        let h = "<style>a{color:#ececf2;border-radius:10px}</style><p title=\"#ececf2x\" style=\"background:#0d0d12\">renk #0d0d12 <a href=\"https://x/#0d0d12\">x</a><svg viewBox=\"0 0 9 9\"><path fill=\"#0d0d12\"/></svg>";
        assert_eq!(retone(&t, h), "<style>a{color:#181922;border-radius:11px}</style><p title=\"#ececf2x\" style=\"background:#f4f4f8\">renk #0d0d12 <a href=\"https://x/#0d0d12\">x</a><svg viewBox=\"0 0 9 9\"><path fill=\"#0d0d12\"/></svg>");
        assert!(retone(&of(json!({"id": "cam"})), "<p style=\"background:#17171f;color:#17171f\">").matches(|c: char| c == '#').count() == 2);
        for h in ["<", "<svg", "<style>#12", "<p style=\"color:#ç12345\">", "<p style=\"border-radius:"] { assert_eq!(retone(&t, h), h) }
    }
    #[test]
    fn letters_are_all_different() {
        assert_eq!(LETTERS.iter().map(|l| l.0).collect::<String>(), WORD);
        assert_eq!(LETTERS.iter().map(|l| l.1).collect::<std::collections::HashSet<_>>().len(), 6);
        assert!(crate::ENGINE.ends_with(WORD) && colors(e(crate::ENGINE).to_string()).matches("<span").count() == 6);
    }
}
