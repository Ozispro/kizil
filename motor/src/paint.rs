// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Çizim: kutu ağacını çizim listesine, listeyi piksellere çevirir.
use crate::{
    css::{Env, Len, Rgba},
    dom::{Dom, Id},
    layout::*,
    shot::{self, Shot},
    style::*,
    svg::Art,
    text::Shaper,
};
use resvg::tiny_skia;
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self { R { x, y, w, h } }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    pub fn and(&self, o: &R) -> R {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        R { x, y, w: ((self.x + self.w).min(o.x + o.w) - x).max(0.0), h: ((self.y + self.h).min(o.y + o.h) - y).max(0.0) }
    }
}
/// Köşelerin yarıçapı. Eksi değer yüzdeyle yazılmış demektir: köşe kutunun en-boy oranında yatık bir elips olur
type Rad = [f32; 4];
/// Köşenin (yatay, dikey) yarıçapı
fn oval(r: &R, v: f32) -> (f32, f32) { if v < 0.0 { (-v, -v * r.h / r.w.max(0.01)) } else { (v, v) } }
/// Köşelerin kutunun içine en çok ne kadar girdiği
fn deep(r: &R, rad: &Rad) -> f32 { rad.iter().map(|v| { let o = oval(r, *v); o.0.max(o.1) }).fold(0f32, f32::max) }
/// Yarıçapı `d` kadar küçültür ya da büyütür, türünü korur
fn less(v: f32, d: f32) -> f32 { (v.abs() - d).max(0.0).copysign(v) }

#[derive(Debug, Clone, PartialEq)]
pub enum It {
    Rect(R, Rgba, Rad),
    Grad(R, Arc<Grad>, Rad),
    Border(R, [f32; 4], [Rgba; 4], Rad),
    /// Kesikli, noktalı ya da çift çizgili kenarlık
    Dash(R, [f32; 4], [Rgba; 4], [u8; 4], Rad),
    Shadow(R, Rad, Arc<Shadow>),
    /// (yer, anahtar, görünür alan, köşe, opaklık)
    Img(R, Arc<str>, R, Rad, f32),
    Text { x: f32, base: f32, w: f32, text: Arc<str>, face: u16, size: f32, spacing: f32, c: Rgba, node: Id },
    /// Yazının gölgesi; seçme, arama ve kopyalama bunu görmez
    Glow { x: f32, base: f32, text: Arc<str>, face: u16, size: f32, spacing: f32, c: Rgba, blur: f32 },
    Clip(R, Rad),
    Unclip,
    /// Bundan önceki kırpma alanının içi kaydırılmış; `Unclip` ile biter
    Roll(Arc<Area>),
    /// Kaydırınca kenara yapışan öğe; `Unstick` ile biter
    Stick(Stick),
    Unstick,
    /// `Unwarp`'a kadar olanlar bir noktanın çevresinde döndürülür ya da aynalanır: (sayfada kapladığı yer, dönüşüm, yerinde kalan nokta)
    Warp(R, [f32; 4], (f32, f32)),
    Unwarp,
    /// `Ungroup`'a kadar olanlar ayrı bir yere çizilir, sonra biçimi, maskesi ve karışımıyla yerine konur: (kapladığı yer, nasıl).
    /// Maskesi varsa önce maskenin parçaları gelir, `Masked` ile biter
    Group(R, Arc<Group>),
    Masked,
    Ungroup,
    /// Arkasındakileri bulanıklaştırır (`backdrop-filter`)
    Frost(R, Rad, f32),
}

/// Ayrı çizilen parçanın yerine konuşu. `path` köşeleri `at` kutusuna orantılıdır
#[derive(Debug, Clone, PartialEq)]
pub struct Group { pub at: R, pub path: Vec<(f32, f32)>, pub masked: bool, pub blend: u8, pub drops: Vec<Shadow> }

/// Sayfanın içinde kendi kendine kayan alan
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub node: Id,
    pub r: R,
    /// Kırpmalardan sonra ekranda kalan bölüm
    pub vis: R,
    pub fixed: bool,
    /// Listenin çizildiği andaki yer ve gidilebilecek en uzak yer
    pub at: (f32, f32),
    pub max: (f32, f32),
    /// Kullanıcı bu eksende kaydırabilir mi
    pub user: (bool, bool),
    pub bare: bool,
    /// Betik yeri her değiştirdiğinde artar
    pub seq: u32,
}
/// `position:sticky`: doğal yeri, yapışacağı kenarlar ve oynayabileceği pay
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stick { pub y: f32, pub h: f32, pub top: Option<f32>, pub bottom: Option<f32>, pub up: f32, pub down: f32, pub area: Option<usize> }
impl Stick {
    /// Görünen aralık `lo..hi` iken ne kadar kayar
    fn shift(&self, y: f32, k: f32, lo: f32, hi: f32) -> f32 {
        let d = self.top.map_or(0.0, |t| (lo + t * k - y).clamp(0.0, self.down * k));
        if d > 0.0 { d } else { self.bottom.map_or(0.0, |b| -(y + self.h * k - hi + b * k).clamp(0.0, self.up * k)) }
    }
    /// Görünen aralık `lo..hi` iken sayfadaki yerinden ne kadar uzaktadır
    pub fn slip(&self, (lo, hi): (f32, f32)) -> f32 { self.shift(self.y, 1.0, lo, hi) }
}

pub type Held = (Stick, Option<(f32, f32)>);

#[derive(Default, Debug, Clone)]
pub struct List {
    pub items: Vec<It>,
    /// Kaydırmayla oynamayan öğeler
    pub fixed: Vec<It>,
    /// (yer, düğüm, sabit mi, yapışkan mı)
    pub hits: Vec<(R, Id, bool, Option<usize>)>,
    /// Kipli pencereler: `hits` içindeki yerleri, arkalarındaki bağlantıları örter
    pub veils: Vec<Id>,
    pub areas: Vec<Arc<Area>>,
    pub sticks: Vec<Stick>,
    pub canvas: Option<Rgba>,
    /// id → sayfadaki yeri (#bölüm bağlantıları için)
    pub anchors: HashMap<String, f32>,
    /// İlk iki ekrandaki yazının (gizli, görünen) uzunluğu; açılır menüler sayılmaz
    pub veil: (usize, usize),
    /// Canlı SVG'ler: (öğe, eni, boyu, CSS görünümü)
    pub lives: Vec<(Id, f32, f32, Arc<Style>)>,
}

/// (anahtar, en, boy) → ekrana hazır pikseller
pub type Shots = HashMap<(Arc<str>, u32, u32), Arc<Shot>>;
/// Sahnenin resimleri: hazır pikseller ve betiğin çizdiği canlı SVG'ler ("canli:düğüm")
#[derive(Clone, Default)]
pub struct Pics { pub shots: Shots, pub arts: HashMap<Arc<str>, Arc<Art>>, /** videolar: "film:düğüm" */ pub films: HashMap<Arc<str>, crate::film::Screen>, /** içteki sayfalar: "cerceve:düğüm" */ pub frames: crate::cerceve::Panes }
/// Canlı SVG'nin anahtarı
pub const LIVE: &str = "canli:";
/// Videonun anahtarı
pub const FILM: &str = "film:";
/// İçteki sayfanın (iframe) anahtarı
pub const FRAME: &str = "cerceve:";
pub fn pixels(r: &R) -> (u32, u32) {
    (r.w.round().clamp(1.0, 6000.0) as u32, r.h.round().clamp(1.0, 6000.0) as u32)
}

pub fn is_svg(d: &[u8]) -> bool {
    let h = String::from_utf8_lossy(&d[..d.len().min(1024)]).to_ascii_lowercase();
    h.contains("<svg") || h.contains("<!doctype svg")
}
pub fn svg(d: &[u8], db: &Arc<fontdb::Database>, size: Option<(u32, u32)>) -> Option<resvg::usvg::Tree> {
    let mut o = resvg::usvg::Options { fontdb: db.clone(), ..Default::default() };
    // Boyu ve viewBox'ı olmayan SVG'nin çizim alanı, resmin sayfadaki boyudur
    let (w, h) = size.unwrap_or((300, 150));
    if let Some(s) = resvg::usvg::Size::from_wh(w as f32, h as f32) {
        o.default_size = s;
    }
    let mut own = vec![];
    if let Some(i) = d.windows(4).position(|x| x.eq_ignore_ascii_case(b"<svg")) {
        let head = d[i..].split(|b| *b == b'>').next().unwrap_or(&[]).to_ascii_lowercase();
        let has = |k: &[u8]| head.windows(k.len()).any(|x| x == k);
        if !has(b"viewbox") && !has(b" width=") && !has(b" height=") {
            own.extend(&d[..i + 4]);
            own.extend(format!(" width=\"{w}\" height=\"{h}\"").as_bytes());
            own.extend(&d[i + 4..]);
        }
    }
    let d = if own.is_empty() { d } else { &own[..] };
    // SVG içinden dosya ya da ağ adresi yüklenemez; içine konmuş resim (data:) de boyut sınırını aşamaz
    o.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let open = resvg::usvg::ImageHrefResolver::default_data_resolver();
    o.image_href_resolver.resolve_data = Box::new(move |_, d, o| if is_svg(&d) || measure(&d).is_some() { open("text/plain", d, o) } else { None });
    resvg::usvg::Tree::from_data(d, &o).ok()
}
const MAX_SIDE: u32 = 16_000;
/// SVG dosyasının kökünde ne en ne boy yazıyor
fn loose(d: &[u8]) -> bool {
    let t = String::from_utf8_lossy(&d[..d.len().min(8192)]);
    let Some(r) = t.find("<svg").and_then(|i| t[i..].split('>').next()) else { return false };
    let has = |k: &str| r.split(|c: char| c.is_ascii_whitespace() || c == '"' || c == '\'').any(|w| w.strip_prefix(k).is_some_and(|x| x.starts_with('=')) || w == k);
    r.contains("viewBox") && !has("width") && !has("height")
}
/// Resmin kendi boyutu; bozuk ya da aşırı büyükse None
pub fn natural(d: &[u8], db: &Arc<fontdb::Database>) -> Option<Natural> {
    if is_svg(d) {
        let s = svg(d, db, None)?.size();
        return Some(Natural { w: s.width(), h: s.height(), loose: loose(d) });
    }
    measure(d).map(|(w, h)| Natural { w: w as f32, h: h as f32, loose: false })
}
/// Fare imleci dosyası (CUR), türü ve tıklama noktası dışında simge dosyasıyla (ICO) aynıdır: öyle okunur. PhET'in eski
/// simülasyonları imleçlerini resim olarak yükler ve hepsi yüklenmeden açılmaz
fn cursor(d: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    if !d.starts_with(&[0, 0, 2, 0]) || d.len() < 22 { return d.into() }
    let mut o = d.to_vec();
    o[2] = 1;
    let n = u16::from_le_bytes([d[4], d[5]]) as usize;
    for e in o[6..].chunks_exact_mut(16).take(n) { e[4..8].fill(0) }
    o.into()
}
fn measure(d: &[u8]) -> Option<(u32, u32)> {
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(cursor(d))).with_guessed_format().ok()?.into_dimensions().ok()?;
    (w > 0 && h > 0 && w <= MAX_SIDE && h <= MAX_SIDE && w as u64 * h as u64 <= 60_000_000).then_some((w, h))
}
/// Resmi istenen piksel boyutunda açar
pub fn decode(d: &[u8], w: u32, h: u32, db: &Arc<fontdb::Database>) -> Option<Vec<[u8; 4]>> {
    if is_svg(d) {
        let t = svg(d, db, Some((w, h)))?;
        let mut m = resvg::tiny_skia::Pixmap::new(w, h)?;
        let s = t.size();
        resvg::render(&t, resvg::tiny_skia::Transform::from_scale(w as f32 / s.width(), h as f32 / s.height()), &mut m.as_mut());
        return Some(m.pixels().iter().map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect());
    }
    natural(d, db)?;
    let mut r = image::ImageReader::new(std::io::Cursor::new(cursor(d))).with_guessed_format().ok()?;
    let mut l = image::Limits::default();
    l.max_alloc = Some(400 << 20);
    r.limits(l);
    let i = r.decode().ok()?;
    let i = if (i.width(), i.height()) == (w, h) { i.to_rgba8() } else if w * 2 <= i.width() || h * 2 <= i.height() { i.thumbnail_exact(w, h).to_rgba8() } else { i.resize_exact(w, h, image::imageops::FilterType::Triangle).to_rgba8() };
    Some(i.pixels().map(|p| p.0).collect())
}

/// Tek renge boyanmış simge anahtarı: "boya:rrggbb:adres"
pub const TINT: &str = "boya:";
/// `filter` ile rengi değişen resmin anahtarı: "süz:12 sayı:adres"
const SIFT: &str = "süz:";
/// Resmin pikselleri çizilmeden önce nasıl değişir
pub enum Tone { Flat([u8; 3]), Mix([f32; 12]) }
impl Tone {
    pub fn apply(&self, p: &mut [[u8; 4]]) {
        match self {
            Tone::Flat(c) => p.iter_mut().for_each(|x| x[..3].copy_from_slice(c)),
            Tone::Mix(m) => p.iter_mut().filter(|x| x[3] > 0).for_each(|x| {
                let c = [x[0] as f32, x[1] as f32, x[2] as f32];
                for i in 0..3 { x[i] = (m[i * 4] * c[0] + m[i * 4 + 1] * c[1] + m[i * 4 + 2] * c[2] + m[i * 4 + 3] * 255.0).round().clamp(0.0, 255.0) as u8 }
            }),
        }
    }
}
/// Boyalı anahtarı (değişim, asıl adres) olarak ayırır
pub fn tint(k: &str) -> (Option<Tone>, &str) {
    if let Some((m, u)) = k.strip_prefix(SIFT).and_then(|x| x.split_once(':')) {
        let mut n = m.split(' ').map(|x| x.parse().unwrap_or(0.0));
        return (Some(Tone::Mix(std::array::from_fn(|_| n.next().unwrap_or(0.0)))), u);
    }
    let Some((c, u)) = k.strip_prefix(TINT).and_then(|x| x.split_once(':')) else { return (None, k) };
    let h = |i: usize| c.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(0);
    (Some(Tone::Flat([h(0), h(2), h(4)])), u)
}
/// Öğenin renk süzgeci varsa resmin anahtarına eklenir
fn tone(s: &Style, k: &Arc<str>) -> Arc<str> {
    match &s.sieve {
        Some(m) if !k.is_empty() && ![LIVE, FILM, FRAME, "tuval:"].iter().any(|p| k.starts_with(p)) => format!("{SIFT}{}:{k}", m.iter().map(|v| ((v * 1e4).round() / 1e4).to_string()).collect::<Vec<_>>().join(" ")).into(),
        _ => k.clone(),
    }
}
/// Zemin resminin ölçüsü
fn sized(z: &BgSize, n: &Natural, r: &R, em: f32, env: Env) -> (f32, f32) {
    let px = |l: &Len, b: f32| l.px(em, Some(b), env);
    match z {
        BgSize::Auto => (n.w, n.h),
        BgSize::Cover => { let f = (r.w / n.w).max(r.h / n.h); (n.w * f, n.h * f) }
        BgSize::Contain => { let f = (r.w / n.w).min(r.h / n.h); (n.w * f, n.h * f) }
        BgSize::Fixed(a, b) => match (px(a, r.w), px(b, r.h)) { (Some(a), Some(b)) => (a, b), (Some(a), None) => (a, a * n.h / n.w), (None, Some(b)) => (b * n.w / n.h, b), _ => (n.w, n.h) },
    }
}

/// Yazı kutusunda seçilen yerin zemini; açık ve koyu kutuda da okunur
const PICK: Rgba = Rgba(60, 130, 246, 110);
pub struct Builder<'a> {
    pub dom: &'a Dom,
    pub sh: &'a mut Shaper,
    pub env: Env,
    pub focus: Option<(Id, usize)>,
    /// Odaktaki yazı kutusunda seçimin öteki ucu
    pub tail: Option<usize>,
    pub values: &'a HashMap<Id, String>,
    pub sizes: &'a HashMap<Arc<str>, Natural>,
    pub key: &'a dyn Fn(&str) -> Arc<str>,
    pub wanted: Vec<Arc<str>>,
    pub list: List,
    /// Betikler için her öğenin yeri
    pub all: Option<Vec<Place>>,
    /// Bir öğenin yeri soruldu: yalnızca bu düğümlere (öğe ve üstündekiler) inilir, hiçbir şey çizilmez
    pub only: Option<&'a std::collections::HashSet<Id>>,
    /// Kaydırılmış alanların yeri ve sıra sayısı
    pub rolls: HashMap<Id, (f32, f32, u32)>,
    area: Option<usize>,
    stick: Option<usize>,
    clips: Vec<Cut>,
    /// Üstteki katmanların kırpma alanı
    /// `position: absolute` öğenin kabındaki kesme sayısı, kayan alan ve ondan sonra kaydırılan miktar: arada kalan, konumlanmamış
    /// `overflow: hidden` kutular o öğeyi kesmez
    hold: (usize, Option<usize>, f32, f32),
    outer: Option<R>,
    /// Akıştan çıkarılmış bir kutunun içinde
    away: bool,
    /// Üst öğelerin üç boyutlu dönüşüyle arkası görünüyor
    back: bool,
    /// Şu an dizilenin üstüne, sayfayla kayan başka bir şey de çizilecek
    over: bool,
    /// Dönüşümün, maskenin ya da kırpılmış bir biçimin içindeyiz
    deep: bool,
    /// En üst katmandaki öğelerin bağlantıları ve yerleri; tıklama sırasında da en sona eklenir
    high: (Vec<(R, Id, bool, Option<usize>)>, Vec<Place>),
}
pub struct Place {
    pub r: R,
    pub node: Id,
    pub fixed: bool,
    /// Tıklanabilir bölümü
    pub seen: Option<R>,
    pub stick: Option<usize>,
    /// Büyütülmüşse kendi ölçüsü
    pub size: Option<(f32, f32)>,
    /// `::before` ya da `::after`: tıklanır, öğenin ölçüsüne katılmaz
    pub extra: bool,
    /// Kipli pencerenin örtüsü: yalnızca tıklamayı keser
    pub veil: bool,
}
/// Kırpma alanı; içi kaydırılmışsa kaçıncı alan olduğu
type Cut = (R, Rad, Option<usize>);

/// `transform` büyütmesi: oranlar ve yerinde kalan nokta
struct Grow { k: (f32, f32), at: (f32, f32) }
/// Döndürme: (a, b, c, d) ve yerinde kalan nokta
struct Turn { m: [f32; 4], at: (f32, f32) }
impl Turn {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y, m) = (x - self.at.0, y - self.at.1, &self.m);
        (m[0] * x + m[2] * y + self.at.0, m[1] * x + m[3] * y + self.at.1)
    }
    /// Dönen dikdörtgeni içine alan en küçük dikdörtgen
    fn r(&self, r: R) -> R {
        let l = [self.p(r.x, r.y), self.p(r.x + r.w, r.y), self.p(r.x, r.y + r.h), self.p(r.x + r.w, r.y + r.h)];
        let (x0, y0) = l.iter().fold((f32::MAX, f32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
        let (x1, y1) = l.iter().fold((f32::MIN, f32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
        R::new(x0, y0, x1 - x0, y1 - y0)
    }
    fn back(&self) -> Turn {
        let m = &self.m;
        let d = m[0] * m[3] - m[1] * m[2];
        Turn { m: [m[3] / d, -m[1] / d, -m[2] / d, m[0] / d], at: self.at }
    }
}
/// Listedekilerin boyadığı yerlerin hepsi
fn reach(l: &[It]) -> R {
    let mut o: Option<R> = None;
    let mut skip = 0;
    for i in l {
        let r = match i { It::Warp(r, ..) | It::Group(r, _) => { skip += 1; if skip > 1 { continue } *r } It::Unwarp | It::Ungroup => { skip -= 1; continue } _ if skip > 0 => continue, i => match inked(i) { Some(r) => r, None => continue } };
        if r.w <= 0.0 || r.h <= 0.0 { continue }
        o = Some(o.map_or(r, |a| { let (x, y) = (a.x.min(r.x), a.y.min(r.y)); R::new(x, y, (a.x + a.w).max(r.x + r.w) - x, (a.y + a.h).max(r.y + r.h) - y) }));
    }
    o.unwrap_or_default()
}
impl Grow {
    fn r(&self, r: R) -> R {
        let (a, b) = ((r.x - self.at.0) * self.k.0 + self.at.0, (r.y - self.at.1) * self.k.1 + self.at.1);
        let (w, h) = (r.w * self.k.0, r.h * self.k.1);
        R { x: a.min(a + w), y: b.min(b + h), w: w.abs(), h: h.abs() }
    }
    fn item(&self, i: It) -> It {
        let (kx, ky) = (self.k.0.abs(), self.k.1.abs());
        let k = kx.min(ky);
        let rad = |r: Rad| r.map(|v| v * k);
        let edge = |b: [f32; 4]| [b[0] * ky, b[1] * kx, b[2] * ky, b[3] * kx];
        // Yazı aynalanmaz: ters çevrilen öğede kutusunun yeni yerine yazılır
        let text = |x: f32, base: f32, w: f32| { let r = self.r(R::new(x, base, w, 0.0)); (r.x, r.y, r.w) };
        match i {
            It::Rect(r, c, q) => It::Rect(self.r(r), c, rad(q)),
            It::Grad(r, mut g, q) => { if let Some(t) = g.tile { Arc::make_mut(&mut g).tile = Some(([t.0[0] * kx, t.0[1] * ky, t.0[2] * kx, t.0[3] * ky], t.1)) } It::Grad(self.r(r), g, rad(q)) }
            It::Border(r, b, c, q) => It::Border(self.r(r), edge(b), c, rad(q)),
            It::Dash(r, b, c, d, q) => It::Dash(self.r(r), edge(b), c, d, rad(q)),
            It::Shadow(r, q, s) => It::Shadow(self.r(r), rad(q), Arc::new(Shadow { x: s.x * kx, y: s.y * ky, blur: s.blur * k, spread: s.spread * k, ..*s })),
            It::Img(r, key, v, q, o) => It::Img(self.r(r), key, self.r(v), rad(q), o),
            It::Text { x, base, w, text: t, face, size, spacing, c, node } => { let (x, base, w) = text(x, base, w); It::Text { x, base, w, text: t, face, size: size * k, spacing: spacing * k, c, node } }
            It::Glow { x, base, text: t, face, size, spacing, c, blur } => { let (x, base, _) = text(x, base, 0.0); It::Glow { x, base, text: t, face, size: size * k, spacing: spacing * k, c, blur: blur * k } }
            It::Clip(r, q) => It::Clip(self.r(r), rad(q)),
            It::Roll(a) => It::Roll(Arc::new(Area { r: self.r(a.r), vis: self.r(a.vis), at: (a.at.0 * kx, a.at.1 * ky), max: (a.max.0 * kx, a.max.1 * ky), ..(*a).clone() })),
            It::Warp(r, m, (x, y)) => { let p = self.r(R::new(x, y, 0.0, 0.0)); It::Warp(self.r(r), [m[0], m[1] * ky / kx, m[2] * kx / ky, m[3]], (p.x, p.y)) }
            It::Group(r, g) => {
                let flip = |v: f32, k: f32| if k < 0.0 { 1.0 - v } else { v };
                let path = g.path.iter().map(|p| (flip(p.0, self.k.0), flip(p.1, self.k.1))).collect();
                It::Group(self.r(r), Arc::new(Group { at: self.r(g.at), path, drops: g.drops.iter().map(|s| Shadow { x: s.x * kx, y: s.y * ky, blur: s.blur * k, ..s.clone() }).collect(), ..*g }))
            }
            It::Frost(r, q, b) => It::Frost(self.r(r), rad(q), b * k),
            i => i,
        }
    }
}

/// Sonra çizilecek öğe. `whole` olan kendi katman bağlamını kurar, içindekiler onunla birlikte sıralanır. Olmayanın (z-index'i
/// yazılmamış `position: relative` gibi) içindeki konumlu öğeler ise dıştaki bağlamın sırasına katılır
struct Late<'b> { z: i32, k: &'b Bx, x: f32, y: f32, clips: Vec<Cut>, area: Option<usize>, stick: Option<usize>, away: bool, whole: bool, drawn: Option<Drawn> }
/// Önceden dizilen öğenin çizimi, içindekilerin yerleri ve bağlantıları; sırası gelince listelere eklenir
type Drawn = (Vec<It>, Vec<Place>, Vec<(R, Id, bool, Option<usize>)>);
type Later<'b> = Vec<Late<'b>>;

/// Kutuda ya da içinde, sayfayla kayan ve yer tutan bir şey var mı
fn solid(b: &Bx) -> bool { b.s.pos != Pos::Fixed && (b.w > 0.0 && b.h > 0.0 || !b.inl.is_empty() || b.kids.iter().any(solid)) }

/// Düğümün kutusu ve içinde durduğu kutunun köşesi
pub fn seek(b: &Bx, n: Id, x: f32, y: f32) -> Option<(&Bx, f32, f32)> {
    let (x, y) = (x + b.x, y + b.y);
    b.kids.iter().find_map(|k| if k.node == Some(n) { Some((k, x, y)) } else { seek(k, n, x, y) })
}

/// Kutunun içindekilerin, kenarlığın içinden ölçülen eni ve boyu
pub fn extent(b: &Bx, env: Env) -> (f32, f32) {
    let s = &b.s;
    let (w, mut h) = b.reach;
    if let Some(k) = b.kids.iter().rev().find(|k| !k.out() && k.s.float == 0) { h = h.max(k.y + k.h + k.s.m[2].px(k.s.size, Some(b.w), env).unwrap_or(0.0)) }
    (w - s.border(3), h - s.border(0) + if s.scroll { s.p[2].px(s.size, Some(b.w), env).unwrap_or(0.0) } else { 0.0 })
}

fn fade(c: Rgba, o: f32) -> Rgba {
    Rgba(c.0, c.1, c.2, (c.3 as f32 * o) as u8)
}

fn frame(s: &Style, r: R, bw: [f32; 4], rad: Rad) -> It {
    let c = std::array::from_fn(|i| fade(s.bc[i].unwrap_or(s.color), s.opacity));
    // Tarayıcının kendi form çizgisi iki nokta yer tutar, ince çizilir
    if s.bk == [4; 4] { let q = R::new(r.x + 0.5, r.y + 0.5, (r.w - 1.0).max(0.0), (r.h - 1.0).max(0.0)); return It::Border(q, bw.map(|w| w.min(1.0)), c, rad) }
    if s.bk == [0; 4] { It::Border(r, bw, c, rad) } else { It::Dash(r, bw, c, s.bk, rad) }
}

impl<'a> Builder<'a> {
    pub fn new(dom: &'a Dom, sh: &'a mut Shaper, env: Env, focus: Option<(Id, usize)>, values: &'a HashMap<Id, String>, sizes: &'a HashMap<Arc<str>, Natural>, key: &'a dyn Fn(&str) -> Arc<str>) -> Self {
        Self { dom, sh, env, focus, tail: None, values, sizes, key, wanted: vec![], list: List::default(), all: None, only: None, rolls: HashMap::new(), area: None, stick: None, clips: vec![], outer: None, hold: (0, None, 0.0, 0.0), away: false, back: false, over: false, deep: false, high: (vec![], vec![]) }
    }

    pub fn run(mut self, root: &Bx) -> (List, Vec<Arc<str>>, Option<Vec<Place>>) {
        // Kök ya da body arka planı bütün pencereyi kaplar
        let body = root.kids.iter().find(|k| k.node.is_some_and(|n| self.dom.tag(n) == "body"));
        let src = if root.s.bg.3 > 0 || root.s.pictured() { Some(root) } else { body };
        if let Some(b) = src {
            self.list.canvas = (b.s.bg.3 > 0).then_some(b.s.bg);
        }
        let mut items = vec![];
        self.stack(root, 0.0, 0.0, &mut items, false);
        self.list.hits.append(&mut self.high.0);
        if let Some(a) = &mut self.all { a.append(&mut self.high.1) }
        // Üst katman: nerede durursa dursun her şeyin üstüne, açılış sırasıyla çizilir
        for &(n, modal) in &self.dom.tops {
            if self.only.is_some_and(|o| !o.contains(&n)) { continue }
            let Some((b, x, y)) = seek(root, n, 0.0, 0.0) else { continue };
            (self.clips, self.outer, self.area, self.stick, self.away) = (vec![], None, None, None, true);
            let fixed = b.s.pos == Pos::Fixed;
            let all = R::new(0.0, 0.0, self.env.vw, if fixed { self.env.vh } else { root.h.max(self.env.vh) });
            let mut l = vec![];
            if modal {
                if let Some(p) = &mut self.all { p.push(Place { r: all, node: n, fixed, seen: Some(all), stick: None, size: None, extra: false, veil: true }) }
                self.list.hits.push((all, n, fixed, None));
                self.list.veils.push(n);
            }
            if let Some(s) = &b.back { self.ground(s, all, [0.0; 4], &mut l, false, false) }
            self.stack(b, if fixed { 0.0 } else { x }, if fixed { 0.0 } else { y }, &mut l, fixed);
            if fixed { self.list.fixed.append(&mut l) } else { items.append(&mut l) }
        }
        self.list.items = items;
        (self.list, self.wanted, self.all)
    }
    /// Kırpma alanlarından sonra görünen bölüm
    fn seen(&self, r: R) -> Option<R> {
        let q = self.clips.iter().fold(self.outer.map_or(r, |o| r.and(&o)), |a, c| a.and(&c.0));
        (q.w > 0.0 && q.h > 0.0).then_some(q)
    }
    fn place(&mut self, r: R, node: Id, fixed: bool, on: bool, extra: bool) {
        let seen = if on { self.seen(r) } else { None };
        if let Some(l) = &mut self.all { l.push(Place { r, node, fixed, seen, stick: self.stick, size: None, extra, veil: false }) }
    }

    /// Büyütülen öğe kendi ölçüsünde dizilir, çıkan liste sonra büyütülür. Ölçeği sıfır olan yer tutar, çizilmez
    fn stack(&mut self, b: &Bx, ox: f32, oy: f32, out: &mut Vec<It>, fixed: bool) {
        // Arkası bize dönük kart görünmez, yer tutar
        let away = self.back;
        self.back ^= b.s.flip;
        if self.back && b.s.thin { self.grown(b, (0.0, 0.0), ox, oy, out, fixed) } else if let Some(m) = b.s.turn { self.turned(b, m, ox, oy, out, fixed) } else if let Some(k) = b.s.stretch { self.grown(b, k, ox, oy, out, fixed) } else { self.layer(b, ox, oy, out, fixed) }
        self.back = away;
    }
    /// Dönen öğe düz dizilir ve düz çizilir, resmi sonra döndürülür
    fn turned(&mut self, b: &Bx, m: [f32; 4], ox: f32, oy: f32, out: &mut Vec<It>, fixed: bool) {
        let px = |l: &Len, base: f32| l.px(b.s.size, Some(base), self.env).unwrap_or(0.0);
        let (dx, dy) = b.s.shift.as_ref().map_or((0.0, 0.0), |s| (px(&s.0, b.w), px(&s.1, b.h)));
        let g = Turn { m, at: (ox + b.x + dx + px(&b.s.pin.0, b.w), oy + b.y + dy + px(&b.s.pin.1, b.h)) };
        let clips = std::mem::take(&mut self.clips);
        let outer = self.outer;
        self.outer = clips.iter().fold(outer, |a, c| Some(a.map_or(c.0, |a| a.and(&c.0)))).map(|o| g.back().r(o));
        let (places, hits) = (self.all.as_ref().map_or(0, |l| l.len()), self.list.hits.len());
        let mut l = vec![];
        let deep = std::mem::replace(&mut self.deep, true);
        self.layer(b, ox, oy, &mut l, fixed);
        self.deep = deep;
        (self.clips, self.outer) = (clips, outer);
        for p in self.all.iter_mut().flatten().skip(places) { (p.r, p.seen, p.size) = (g.r(p.r), p.seen.map(|r| g.r(r)), p.size.or(Some((p.r.w, p.r.h)))) }
        for h in &mut self.list.hits[hits..] { h.0 = g.r(h.0) }
        let r = g.r(reach(&l));
        if r.w > 0.0 && r.h > 0.0 {
            out.push(It::Warp(r, m, g.at));
            out.append(&mut l);
            out.push(It::Unwarp);
        }
    }
    fn grown(&mut self, b: &Bx, k: (f32, f32), ox: f32, oy: f32, out: &mut Vec<It>, fixed: bool) {
        let px = |l: &Len, base: f32| l.px(b.s.size, Some(base), self.env).unwrap_or(0.0);
        let (dx, dy) = b.s.shift.as_ref().map_or((0.0, 0.0), |s| (px(&s.0, b.w), px(&s.1, b.h)));
        let g = Grow { k, at: (ox + b.x + dx + px(&b.s.pin.0, b.w), oy + b.y + dy + px(&b.s.pin.1, b.h)) };
        let clips = std::mem::take(&mut self.clips);
        let (outer, gone) = (self.outer, k.0 == 0.0 || k.1 == 0.0);
        self.outer = if gone { Some(R::default()) } else { clips.iter().fold(outer, |a, c| Some(a.map_or(c.0, |a| a.and(&c.0)))).map(|o| Grow { k: (1.0 / k.0, 1.0 / k.1), at: g.at }.r(o)) };
        let (places, hits, fixes, areas) = (self.all.as_ref().map_or(0, |l| l.len()), self.list.hits.len(), self.list.fixed.len(), self.list.areas.len());
        let high = (self.high.0.len(), self.high.1.len());
        let mut l = vec![];
        let deep = std::mem::replace(&mut self.deep, true);
        self.layer(b, ox, oy, &mut l, fixed);
        self.deep = deep;
        (self.clips, self.outer) = (clips, outer);
        for p in self.all.iter_mut().flatten().skip(places) { (p.r, p.seen, p.size) = (g.r(p.r), p.seen.filter(|_| !gone).map(|r| g.r(r)), p.size.or(Some((p.r.w, p.r.h)))) }
        if gone {
            drop(l);
            for a in &mut self.list.areas[areas..] { if let Some(a) = Arc::get_mut(a) { a.vis = R::default() } }
            self.list.hits.truncate(hits);
            self.high.0.truncate(high.0);
            for p in &mut self.high.1[high.1..] { p.seen = None }
            return self.list.fixed.truncate(fixes)
        }
        out.extend(l.into_iter().map(|i| g.item(i)));
        for h in &mut self.list.hits[hits..] { h.0 = g.r(h.0) }
    }
    /// Katmanı çizer; kırpılmış biçimi, maskesi, karışımı ya da şekline uyan gölgesi varsa parçalarını bir araya toplar
    fn layer(&mut self, b: &Bx, ox: f32, oy: f32, out: &mut Vec<It>, fixed: bool) {
        let s = b.s.clone();
        let simple = |b: &Bx| b.kids.is_empty() && b.inl.is_empty() && !b.s.pictured() && !matches!(b.k, Kind::Image(_) | Kind::Control);
        let mask = s.mask.as_ref().filter(|m| m.pics.iter().any(|p| *p != Pic::None) && (!simple(b) || m.url().is_none()));
        if s.path.is_none() && mask.is_none() && s.blend == 0 && s.drops.is_none() || self.only.is_some() { return self.strata(b, ox, oy, out, fixed) }
        let env = self.env;
        let em = |l: &Len, base: f32| l.px(s.size, Some(base), env).unwrap_or(0.0);
        let (dx, dy) = s.shift.as_ref().map_or((0.0, 0.0), |m| (em(&m.0, b.w), em(&m.1, b.h)));
        let at = R::new(ox + b.x + dx, oy + b.y + dy, b.w, b.h);
        // Dikdörtgen ve elips, sıradan kırpmadır
        let (mut path, mut cut) = (vec![], None);
        match s.path.as_deref() {
            Some(Path::Inset(e, q)) => {
                let e: [f32; 4] = std::array::from_fn(|i| em(&e[i], if i % 2 == 0 { at.h } else { at.w }));
                let r = R::new(at.x + e[3], at.y + e[0], (at.w - e[1] - e[3]).max(0.0), (at.h - e[0] - e[2]).max(0.0));
                let most = r.w.min(r.h) / 2.0;
                cut = Some((r, q.each_ref().map(|l| em(l, at.w).clamp(0.0, most))));
            }
            Some(Path::Oval(q, circle, c)) => {
                let (cx, cy) = (em(&c.0, at.w), em(&c.1, at.h));
                let near = |a: f32, w: f32| a.abs().min((w - a).abs());
                let (a, d) = match q {
                    Some((a, _)) if *circle => { let v = em(a, at.w.hypot(at.h) / 2f32.sqrt()); (v, v) }
                    Some((a, d)) => (em(a, at.w), em(d, at.h)),
                    None if *circle => { let v = near(cx, at.w).min(near(cy, at.h)); (v, v) }
                    None => (near(cx, at.w), near(cy, at.h)),
                };
                cut = Some((R::new(at.x + cx - a, at.y + cy - d, 2.0 * a, 2.0 * d), [if (a - d).abs() < 0.01 { a } else { -a }; 4]));
            }
            Some(Path::Rect(e)) if b.out() => {
                let q = |i: usize, auto: f32| if e[i] == Len::Auto { auto } else { em(&e[i], 0.0) };
                let (t, r, d, l) = (q(0, -1e5), q(1, 1e5), q(2, 1e5), q(3, -1e5));
                cut = Some((R::new(at.x + l, at.y + t, (r - l).max(0.0), (d - t).max(0.0)), [0.0; 4]));
            }
            Some(Path::Rect(_)) => {}
            Some(Path::Poly(l)) => path = l.iter().map(|p| (em(&p.0, at.w) / at.w.max(0.01), em(&p.1, at.h) / at.h.max(0.01))).collect(),
            None => {}
        }
        if let Some(c) = cut { out.push(It::Clip(c.0, c.1)) }
        let mut l = vec![];
        let deep = std::mem::replace(&mut self.deep, true);
        self.strata(b, ox, oy, &mut l, fixed);
        self.deep = deep;
        if path.is_empty() && mask.is_none() && s.blend == 0 && s.drops.is_none() { out.append(&mut l) } else {
            let r = reach(&l);
            let mut veil = vec![];
            if let Some(m) = mask {
                let plain = Style { opacity: 1.0, sieve: None, ..(*s).clone() };
                let round = self.radius(b);
                for i in (0..m.pics.len()).rev() {
                    // Her katman kendi kutusunu doldurur: kenarlıkla, iç boşlukla ya da yalnız içerik kadar
                    let d: [f32; 4] = std::array::from_fn(|j| match m.cut(i) { 0 => 0.0, c => s.border(j) + if c == 2 { em(&s.p[j], at.w) } else { 0.0 } });
                    let to = R::new(at.x + d[3], at.y + d[0], (at.w - d[1] - d[3]).max(0.0), (at.h - d[0] - d[2]).max(0.0));
                    let rad = if m.cut(i) == 0 { [0.0; 4] } else { std::array::from_fn(|j| less(round[j], d[j].max(d[(j + 3) % 4]))) };
                    let from = veil.len();
                    match &m.pics[i] {
                        Pic::None => {}
                        Pic::Grad(g) => { let mut g = g.clone(); Arc::make_mut(&mut g).stops.iter_mut().for_each(|x| x.0 = Rgba(255, 255, 255, x.0.3)); self.wash(&plain, &g, m.size(i), m.place(i), m.rep(i), to, rad, &mut veil) }
                        Pic::Url(u) => { self.tiles(&plain, u, m.size(i), m.place(i), m.rep(i), to, rad, &mut veil); for i in &mut veil[from..] { if let It::Img(_, k, ..) = i { *k = format!("{TINT}ffffff:{k}").into() } } }
                    }
                    // Altındaki katmanlarla birleşme: pay beyazlıktır; dışarma `exclusion`, kesişme siyah zeminle `multiply`
                    if i + 1 < m.pics.len() && m.mix(i) > 0 {
                        let top = veil.split_off(from);
                        let all = |c: u8| It::Rect(at, Rgba(c, c, c, 255), [0.0; 4]);
                        let group = |blend, l: Vec<It>| std::iter::once(It::Group(at, Arc::new(Group { at, path: vec![], masked: false, blend, drops: vec![] }))).chain(l).chain([It::Ungroup]);
                        if m.mix(i) == 1 { veil.extend(group(11, vec![all(255)])) }
                        if m.mix(i) == 3 { veil.extend(group(11, top)) } else { veil.extend(group(1, std::iter::once(all(0)).chain(top).collect())) }
                    }
                }
            }
            if r.w > 0.0 && r.h > 0.0 {
                out.push(It::Group(r, Arc::new(Group { at, path, masked: mask.is_some(), blend: s.blend, drops: s.drops.as_deref().unwrap_or(&[]).to_vec() })));
                if mask.is_some() { out.append(&mut veil); out.push(It::Masked) }
                out.append(&mut l);
                out.push(It::Ungroup);
            }
        }
        if cut.is_some() { out.push(It::Unclip) }
    }
    fn strata(&mut self, b: &Bx, ox: f32, oy: f32, out: &mut Vec<It>, fixed: bool) {
        let mut later: Later = vec![];
        let hold = std::mem::replace(&mut self.hold, (self.clips.len(), self.area, 0.0, 0.0));
        self.own(b, ox, oy, out, fixed);
        let mut inner = vec![];
        self.inside(b, ox, oy, &mut inner, &mut later, fixed);
        let away = self.away;
        let (area, held) = (self.area, self.stick);
        // Bağlam kurmayan öğeler açılır: içlerindeki konumlu öğeler bu bağlamda, belgedeki sıralarıyla yer alır
        let mut i = 0;
        while i < later.len() {
            if !later[i].whole {
                let (k, x, y) = (later[i].k, later[i].x, later[i].y);
                (self.area, self.away) = (later[i].area, later[i].away);
                let keep = std::mem::replace(&mut self.clips, later[i].clips.clone());
                let (places, hits) = (self.all.as_ref().map_or(0, |l| l.len()), self.list.hits.len());
                let (mut l, mut more) = (vec![], vec![]);
                self.own(k, x, y, &mut l, fixed);
                self.inside(k, x, y, &mut l, &mut more, fixed);
                self.clips = keep;
                later[i].drawn = Some((l, self.all.as_mut().map_or(vec![], |l| l.split_off(places)), self.list.hits.split_off(hits)));
                later.splice(i + 1..i + 1, more);
            }
            i += 1;
        }
        later.sort_by_key(|l| l.z);
        let mut done = false;
        // Kendisinden sonra akan bir şey çizilen sabit öğe en üst katmana çıkamaz
        let (over, last) = (self.over, later.iter().rposition(|l| solid(l.k)));
        for (i, Late { z, k, x, y, clips, area, stick, away, drawn, .. }) in later.into_iter().enumerate() {
            self.over = over || last.is_some_and(|l| l > i) || z < 0 && !inner.is_empty();
            (self.area, self.stick) = (area, stick.or(held));
            self.away = away;
            if z >= 0 && !done {
                out.append(&mut inner);
                done = true;
            }
            if k.s.pos == Pos::Fixed && !fixed {
                let mut f = vec![];
                let keep = std::mem::take(&mut self.clips);
                let o = self.outer.take();
                let (places, hits) = (self.all.as_ref().map_or(0, |l| l.len()), self.list.hits.len());
                self.stack(k, 0.0, 0.0, &mut f, true);
                (self.clips, self.outer) = (keep, o);
                if self.over && !self.deep && o.is_none() && self.stick.is_none() {
                    // Kendi sırasında çizilir, kaydırıldıkça pencereye yapışık kalır
                    out.push(It::Stick(Stick { y: 0.0, h: 0.0, top: Some(0.0), bottom: None, up: 0.0, down: 9e7, area: None }));
                    out.append(&mut f);
                    out.push(It::Unstick);
                    continue;
                }
                self.list.fixed.append(&mut f);
                self.high.0.extend(self.list.hits.split_off(hits));
                if let Some(a) = &mut self.all { let l = a.split_off(places); self.high.1.extend(l) }
                continue;
            }
            for c in &clips {
                out.push(It::Clip(c.0, c.1));
                if let Some(i) = c.2 { out.push(It::Roll(self.list.areas[i].clone())) }
            }
            if let Some(i) = stick { out.push(It::Stick(self.list.sticks[i])) }
            let n = clips.len();
            let keep = std::mem::replace(&mut self.clips, vec![]);
            let o = self.outer;
            self.outer = clips.iter().fold(o, |a, c| Some(a.map_or(c.0, |a| a.and(&c.0))));
            match drawn {
                Some((mut l, places, hits)) => { out.append(&mut l); if let Some(a) = &mut self.all { a.extend(places) } self.list.hits.extend(hits) }
                None => self.stack(k, x, y, out, fixed),
            }
            (self.clips, self.outer) = (keep, o);
            if stick.is_some() { out.push(It::Unstick) }
            (0..n).for_each(|_| out.push(It::Unclip));
        }
        (self.area, self.stick) = (area, held);
        (self.away, self.over) = (away, over);
        self.hold = hold;
        out.append(&mut inner);
    }

    fn radius(&self, b: &Bx) -> Rad {
        // Tarayıcının kendi form kutusu; site kenarını değiştirince köşeleri sivridir
        if b.s.bk == [4; 4] && b.s.bs == [true; 4] && b.s.radius.iter().all(|r| *r == crate::css::ZERO) { return [3.0; 4] }
        let r: Rad = std::array::from_fn(|i| {
            let v = b.s.radius[i].px(b.s.size, Some(b.w), self.env).unwrap_or(0.0).max(0.0);
            if matches!(b.s.radius[i], Len::Pct(_)) && (b.w - b.h).abs() > 0.5 && v > 0.0 { -v } else { v }
        });
        // Komşu iki köşe kenara sığmıyorsa hepsi aynı oranda küçülür
        let o = r.map(|v| oval(&R::new(0.0, 0.0, b.w, b.h), v));
        let f = [(b.w, o[0].0 + o[1].0), (b.h, o[1].1 + o[2].1), (b.w, o[2].0 + o[3].0), (b.h, o[3].1 + o[0].1)].into_iter().filter(|x| x.1 > x.0).map(|x| x.0 / x.1).fold(1.0, f32::min);
        r.map(|v| v * f.max(0.0))
    }

    /// Kutunun kendi zemini, kenarlığı, resmi ve işareti
    fn own(&mut self, b: &Bx, ox: f32, oy: f32, out: &mut Vec<It>, fixed: bool) {
        let s = &b.s;
        let (mut x, mut y) = (ox + b.x, oy + b.y);
        if let Some((dx, dy)) = &s.shift {
            x += dx.px(s.size, Some(b.w), self.env).unwrap_or(0.0);
            y += dy.px(s.size, Some(b.h), self.env).unwrap_or(0.0);
        }
        if let Some(id) = b.node.and_then(|n| self.dom.attr(n, "id").or_else(|| self.dom.attr(n, "name"))) {
            self.list.anchors.entry(id.into()).or_insert(y);
        }
        // Tablo satırının iki ucundaki hücre aralığı satırdan sayılmaz
        let sp = if b.k == Kind::Row && !s.collapse { s.bspace.min(b.w / 2.0) } else { 0.0 };
        let r = R::new(x + sp, y, b.w - 2.0 * sp, b.h);
        if let Some(n) = b.node { self.place(r, n, fixed, s.visible && !s.ghost, s.content_str.is_some()) }
        // Başlık tablonun kutusundan sayılır, çerçevesinin dışında kalır
        let r = R::new(r.x, r.y + b.caps[0], r.w, r.h - b.caps[0] - b.caps[1]);
        if !s.visible || s.opacity <= 0.01 || self.only.is_some() {
            return;
        }
        let rad = self.radius(b);
        if let Some(n) = b.node.filter(|_| matches!(b.k, Kind::Image(_) | Kind::Control) || s.link || matches!(s.display, Display::Block | Display::ListItem | Display::Flex | Display::InlineBlock | Display::InlineFlex)) {
            if let Some(t) = target(self.dom, n) {
                if let Some(r) = self.seen(r).filter(|_| !s.ghost) { self.list.hits.push((r, t, fixed, self.stick)) }
            }
        }
        let shade = |inset: bool| s.shadow.iter().flat_map(|l| l.iter().rev()).filter(move |x| x.inset == inset && x.color.3 > 0 && [x.x, x.y, x.blur, x.spread].iter().any(|v| *v != 0.0)).map(move |x| It::Shadow(r, rad, Arc::new(Shadow { color: fade(x.color, s.opacity), ..x.clone() })));
        out.extend(shade(false));
        let root = b.node.is_some_and(|n| matches!(self.dom.tag(n), "html" | "body")) && self.list.canvas == Some(s.bg);
        if s.frost > 0.5 && !root { out.push(It::Frost(r, rad, s.frost)) }
        let lone = b.kids.is_empty() && b.inl.is_empty() && !matches!(b.k, Kind::Image(_) | Kind::Control);
        self.ground(s, r, rad, out, root, lone);
        out.extend(shade(true));
        let bw: [f32; 4] = std::array::from_fn(|i| s.border(i));
        if let Some(g) = s.rim.as_ref().filter(|_| bw.iter().any(|w| *w > 0.0)) {
            // Renk geçişli kenarlık: geçiş bütün kutuya yayılır, yalnızca kenarları görünür
            let inn = (r.h - bw[0] - bw[2]).max(0.0);
            for q in [R::new(r.x, r.y, r.w, bw[0]), R::new(r.x, r.y + r.h - bw[2], r.w, bw[2]), R::new(r.x, r.y + bw[0], bw[3], inn), R::new(r.x + r.w - bw[1], r.y + bw[0], bw[1], inn)] {
                if q.w > 0.0 && q.h > 0.0 { out.push(It::Clip(q, [0.0; 4])); self.wash(s, g, &BgSize::Auto, &(crate::css::ZERO, crate::css::ZERO), (false, false), r, [0.0; 4], out); out.push(It::Unclip) }
            }
        } else if bw.iter().any(|w| *w > 0.0) {
            let it = frame(s, r, bw, rad);
            match b.node.filter(|n| bw[0] > 0.0 && self.dom.tag(*n) == "fieldset").and_then(|_| b.legend(self.dom)).map(|i| &b.kids[i]) {
                // Alanın adı çerçevenin üst çizgisini böler
                Some(l) => {
                    let (a, z, top) = (x + l.x, x + l.x + l.w, bw[0].max(rad[0]).max(rad[1]).min(r.h));
                    for q in [R::new(r.x, r.y, a - r.x, top), R::new(z, r.y, r.x + r.w - z, top), R::new(r.x, r.y + top, r.w, r.h - top)] {
                        if q.w > 0.0 && q.h > 0.0 { out.extend([It::Clip(q, [0.0; 4]), it.clone(), It::Unclip]) }
                    }
                }
                None => out.push(it),
            }
        }
        if let Some((w, gap, c, dash)) = s.ring {
            // `outline`: kutunun dışında, yer kaplamadan
            let d = (w + gap).max(-r.w.min(r.h) / 2.0);
            let q = R::new(r.x - d, r.y - d, r.w + 2.0 * d, r.h + 2.0 * d);
            let (c, rad) = ([fade(c, s.opacity); 4], rad.map(|v| if v != 0.0 { less(v, -d) } else { 0.0 }));
            out.push(if dash { It::Dash(q, [w; 4], c, [1; 4], rad) } else { It::Border(q, [w; 4], c, rad) });
        }
        let e: [f32; 4] = std::array::from_fn(|i| s.p[i].px(s.size, Some(b.w), self.env).unwrap_or(0.0) + bw[i]);
        let inn = R::new(x + e[3], y + e[0], (b.w - e[1] - e[3]).max(0.0), (b.h - e[0] - e[2]).max(0.0));
        match &b.k {
            Kind::Image(k) if k.starts_with(LIVE) => if let Some(n) = b.node.filter(|_| inn.w > 0.0 && inn.h > 0.0) {
                self.list.lives.push((n, inn.w, inn.h, s.clone()));
                out.push(It::Img(inn, k.clone(), inn, if e == [0.0; 4] { rad } else { [0.0; 4] }, s.opacity));
            },
            Kind::Image(k) if k.starts_with(FRAME) => if let Some(node) = b.node.filter(|_| inn.w > 0.0 && inn.h > 0.0) {
                out.push(It::Img(inn, k.clone(), inn, if e == [0.0; 4] { rad } else { [0.0; 4] }, s.opacity));
                // İçindeki sayfanın boyu sonradan bilinir (src/cerceve.rs)
                let roll = self.dom.attr(node, "scrolling").is_none_or(|v| !v.eq_ignore_ascii_case("no"));
                if let Some(vis) = self.seen(inn) { self.list.areas.push(Arc::new(Area { node, r: inn, vis, fixed, at: (0.0, 0.0), max: (0.0, 0.0), user: (roll, roll), bare: false, seq: 0 })) }
            },
            Kind::Image(k) => match self.sizes.get(k) {
                Some(n) if n.w > 0.0 => {
                    let mut q = inn;
                    if s.fit > 0 && n.h > 0.0 {
                        let n = Natural { w: n.w / b.dense, h: n.h / b.dense, loose: n.loose };
                        let f = match s.fit { 1 => (inn.w / n.w).min(inn.h / n.h), 2 => (inn.w / n.w).max(inn.h / n.h), _ => 1.0 };
                        q = R::new(inn.x + (inn.w - n.w * f) / 2.0, inn.y + (inn.h - n.h * f) / 2.0, n.w * f, n.h * f);
                    }
                    out.push(It::Img(q, tone(s, k), inn, if e == [0.0; 4] { rad } else { [0.0; 4] }, s.opacity));
                    if !k.starts_with(FILM) && b.node.is_some_and(|n| self.dom.tag(n) == "video") && inn.w > 60.0 && inn.h > 60.0 {
                        // Oynat düğmesi: KızılFire video açamaz, basınca sistem motoru oynatır
                        let d = 56.0;
                        let c = R::new(inn.x + (inn.w - d) / 2.0, inn.y + (inn.h - d) / 2.0, d, d);
                        out.push(It::Rect(c, Rgba(0, 0, 0, 170), [d / 2.0; 4]));
                        for i in 0..22 { let h = 22.0 - i as f32; out.push(It::Rect(R::new(c.x + 19.0 + i as f32, c.y + (d - h) / 2.0, 1.0, h), Rgba(255, 255, 255, 255), [0.0; 4])) }
                    }
                }
                _ => {
                    if let Some((t, _)) = b.label.as_ref().filter(|l| !l.0.is_empty() && inn.w > 8.0) {
                        self.label(s, t, inn, s.color, Align::Start, out, b.node.unwrap_or(0));
                    }
                }
            },
            Kind::Control => self.control(b, inn, out),
            _ => {}
        }
        if let Some((t, kind)) = &b.mark {
            let base = b.base.map_or(y + s.line_height() * 0.8, |l| y + l.0);
            let c = fade(s.color, s.opacity);
            match t {
                Some(t) => {
                    let f = self.sh.suit(&s);
                    let w = self.sh.width(f, s.size, 0.0, t);
                    let t = if s.rtl { crate::yon::line(t, true) } else { t.clone() };
                    let t = if s.rtl { t.strip_suffix(". ").or(t.strip_suffix('.')).map_or(t.clone(), |n| format!(".{n}")) } else { t };
                    out.push(It::Text { x: if s.rtl { x + b.w + s.size * 0.4 } else { x - w - s.size * 0.4 }, base, w, text: t.as_str().into(), face: f, size: s.size, spacing: 0.0, c, node: 0 });
                }
                None => {
                    let d = s.size * 0.32;
                    let q = R::new(if s.rtl { x + b.w + s.size * 0.95 - d } else { x - s.size * 0.95 }, base - s.size * 0.42, d, d);
                    match &**kind {
                        "circle" => out.push(It::Border(q, [1.0; 4], [c; 4], [d / 2.0; 4])),
                        "square" => out.push(It::Rect(q, c, [0.0; 4])),
                        _ => out.push(It::Rect(q, c, [d / 2.0; 4])),
                    }
                }
            }
        }
    }

    fn ground(&mut self, s: &Style, r: R, rad: Rad, out: &mut Vec<It>, skip: bool, lone: bool) {
        if let Some((m, u)) = s.mask.as_ref().filter(|_| !s.pictured()).and_then(|m| m.url().map(|u| (m, u))).filter(|_| lone) {
            // Zemin rengi, simgenin biçiminde boyanır
            let k = (self.key)(u);
            let Some(n) = self.sizes.get(&k) else { self.wanted.push(k); return };
            if n.w > 0.0 && n.h > 0.0 && r.w > 0.0 && r.h > 0.0 && s.bg.3 > 0 && !k.is_empty() {
                let (w, h) = sized(m.size(0), n, &r, s.size, self.env);
                let at = |l: &Len, room: f32| l.px(s.size, Some(room), self.env).unwrap_or(0.0);
                let q = R::new(r.x + at(&m.place(0).0, r.w - w), r.y + at(&m.place(0).1, r.h - h), w, h);
                let c = s.bg;
                out.push(It::Img(q, format!("{TINT}{:02x}{:02x}{:02x}:{k}", c.0, c.1, c.2).into(), r, rad, s.opacity * c.3 as f32 / 255.0));
            }
            return;
        }
        if s.blur > 2.0 && s.bg.3 > 0 && !skip {
            // Bulanık zemin, aynı biçimde bir gölge gibi çizilir
            out.push(It::Shadow(r, rad, Arc::new(Shadow { x: 0.0, y: 0.0, blur: s.blur * 2.0, spread: 0.0, color: fade(s.bg, s.opacity), inset: false, under: true })));
        } else if s.bg.3 > 0 && !skip {
            // background-clip: zemin rengi kenarlığın ya da iç boşluğun içinde kalır
            let d: [f32; 4] = std::array::from_fn(|i| if s.inner == 0 { 0.0 } else { s.border(i) + if s.inner == 2 { s.p[i].px(s.size, Some(r.w), self.env).unwrap_or(0.0) } else { 0.0 } });
            let q = R::new(r.x + d[3], r.y + d[0], (r.w - d[1] - d[3]).max(0.0), (r.h - d[0] - d[2]).max(0.0));
            out.push(It::Rect(q, fade(s.bg, s.opacity), if s.inner == 0 { rad } else { std::array::from_fn(|i| less(rad[i], d[i].max(d[(i + 3) % 4]))) }));
        }
        let Some(b) = &s.back else { return };
        for i in (0..b.pics.len()).rev() {
            match &b.pics[i] {
                Pic::None => {}
                Pic::Grad(g) => self.wash(s, g, b.size(i), b.place(i), b.rep(i), r, rad, out),
                Pic::Url(u) => self.tiles(s, u, b.size(i), b.place(i), b.rep(i), r, rad, out),
            }
        }
    }
    /// Renk geçişi katmanı. Boyu yazılmışsa küçük parçalar hâlinde dizilir: noktalı zeminler, alt çizgiler
    #[allow(clippy::too_many_arguments)]
    fn wash(&mut self, s: &Style, g: &Arc<Grad>, size: &BgSize, at: &(Len, Len), rep: (bool, bool), r: R, rad: Rad, out: &mut Vec<It>) {
        let mut g = g.clone();
        if s.opacity < 1.0 { Arc::make_mut(&mut g).stops.iter_mut().for_each(|x| x.0 = fade(x.0, s.opacity)) }
        if let BgSize::Fixed(a, b) = size {
            let px = |l: &Len, b: f32| l.px(s.size, Some(b), self.env);
            let (w, h) = (px(a, r.w).unwrap_or(r.w), px(b, r.h).unwrap_or(r.h));
            if w < 0.05 || h < 0.05 { return }
            let (x, y) = (px(&at.0, r.w - w).unwrap_or(0.0), px(&at.1, r.h - h).unwrap_or(0.0));
            if x > 0.0 || y > 0.0 || x + w < r.w - 0.01 || y + h < r.h - 0.01 { Arc::make_mut(&mut g).tile = Some(([x, y, w, h], rep)) }
        }
        out.push(It::Grad(r, g, rad));
    }
    #[allow(clippy::too_many_arguments)]
    fn tiles(&mut self, s: &Style, u: &Arc<str>, size: &BgSize, place: &(Len, Len), rep: (bool, bool), r: R, rad: Rad, out: &mut Vec<It>) {
        let k = (self.key)(u);
        let Some(n) = self.sizes.get(&k) else {
            self.wanted.push(k);
            return;
        };
        if n.w <= 0.0 || n.h <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let px = |l: &Len, b: f32| l.px(s.size, Some(b), self.env);
        let (w, h) = sized(size, n, &r, s.size, self.env);
        if w < 0.5 || h < 0.5 {
            return;
        }
        let at = |l: &Len, room: f32| px(l, room).unwrap_or(0.0);
        let (x0, y0) = (r.x + at(&place.0, r.w - w), r.y + at(&place.1, r.h - h));
        let run = |start: f32, step: f32, lo: f32, hi: f32, rep: bool| -> Vec<f32> {
            if !rep { return vec![start] }
            let first = start - ((start - lo) / step).ceil() * step;
            (0..1000).map(|i| first + i as f32 * step).take_while(|v| *v < hi).collect()
        };
        // Tek noktalık resim yan yana dizilmez, uzatılır: oynatıcı düğmelerinin arkasındaki karartma böyledir
        let (wide, tall) = (rep.0 && n.w <= 1.0, rep.1 && n.h <= 1.0);
        let (xs, w) = if wide { (vec![r.x], r.w) } else { (run(x0, w, r.x, r.x + r.w, rep.0), w) };
        let (ys, h) = if tall { (vec![r.y], r.h) } else { (run(y0, h, r.y, r.y + r.h, rep.1), h) };
        for x in xs {
            for y in &ys {
                out.push(It::Img(R::new(x, *y, w, h), tone(s, &k), r, rad, s.opacity));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn label(&mut self, s: &Style, t: &str, r: R, c: Rgba, a: Align, out: &mut Vec<It>, node: Id) {
        let f = self.sh.suit(&s);
        let fc = self.sh.face(f).clone();
        let w = self.sh.width(f, s.size, s.spacing, t);
        let x = r.x + match a { Align::Center => ((r.w - w) / 2.0).max(0.0), Align::End => (r.w - w).max(0.0), _ => 0.0 };
        let base = r.y + r.h / 2.0 + (fc.asc - fc.desc) * s.size / 2.0;
        out.push(It::Text { x, base, w, text: t.into(), face: f, size: s.size, spacing: s.spacing, c: fade(c, s.opacity), node });
    }

    fn control(&mut self, b: &Bx, r: R, out: &mut Vec<It>) {
        let (Some(n), s) = (b.node, &b.s) else { return };
        let tag = self.dom.tag(n);
        let ty = self.dom.attr(n, "type").unwrap_or("");
        let ink = fade(s.color, s.opacity);
        match (tag, ty) {
            ("input", "checkbox" | "radio") => {
                let on = self.values.get(&n).map_or(self.dom.attr(n, "checked").is_some(), |v| v == "1");
                // `appearance: none` kutusunu site kendisi çizer
                if on && !s.raw {
                    let c = fade(s.accent.unwrap_or(RED), s.opacity);
                    let q = R::new(r.x - s.border(3), r.y - s.border(0), r.w + s.border(1) + s.border(3), r.h + s.border(0) + s.border(2));
                    if ty == "radio" {
                        let (m, d) = (q.w.min(q.h) / 2.0, q.w * 0.23);
                        out.push(It::Rect(q, Rgba(255, 255, 255, 255), [m; 4]));
                        out.push(It::Border(q, [(q.w / 13.0).max(1.0); 4], [c; 4], [m; 4]));
                        out.push(It::Rect(R::new(q.x + d, q.y + d, q.w - 2.0 * d, q.h - 2.0 * d), c, [m - d; 4]));
                    } else {
                        out.push(It::Rect(q, c, [q.w * 0.15; 4]));
                        let tick = vec![(0.2, 0.52), (0.3, 0.42), (0.43, 0.56), (0.72, 0.23), (0.82, 0.33), (0.43, 0.77)];
                        let w = Rgba(255, 255, 255, c.3);
                        out.extend([It::Group(q, Arc::new(Group { at: q, path: tick, masked: false, blend: 0, drops: vec![] })), It::Rect(q, w, [0.0; 4]), It::Ungroup]);
                    }
                }
                return;
            }
            ("input", k) if !s.raw && !matches!(k, "color" | "") && crate::page::dated(k, "").is_some() && r.w > 60.0 => {
                // Sağda küçük takvim ya da saat: basınca seçme penceresi açılır
                let q = R::new(r.x + r.w - 14.0, r.y + (r.h - 12.0) / 2.0, 12.0, 12.0);
                let c = Rgba(ink.0, ink.1, ink.2, (ink.3 as f32 * 0.7) as u8);
                if k == "time" {
                    out.push(It::Border(q, [1.3; 4], [c; 4], [6.0; 4]));
                    out.push(It::Rect(R::new(q.x + 5.4, q.y + 3.0, 1.2, 3.8), c, [0.0; 4]));
                    out.push(It::Rect(R::new(q.x + 5.4, q.y + 5.6, 3.4, 1.2), c, [0.0; 4]));
                } else {
                    out.push(It::Border(q, [4.0, 1.3, 1.3, 1.3], [c; 4], [1.5; 4]));
                    for x in [3.6, 7.0] { out.push(It::Rect(R::new(q.x + x, q.y + 6.4, 1.6, 1.6), c, [0.0; 4])) }
                }
            }
            ("input", "range") => {
                if s.raw { return }
                let f = slide(self.dom, n, self.values.get(&n)).0;
                let (c, d) = (fade(s.accent.unwrap_or(RED), s.opacity), r.h.min(16.0));
                let (x, mid) = (r.x + (r.w - d).max(0.0) * f, r.y + r.h / 2.0);
                out.push(It::Rect(R::new(r.x, mid - 3.0, r.w, 6.0), fade(Rgba(208, 208, 216, 255), s.opacity), [3.0; 4]));
                out.push(It::Rect(R::new(r.x, mid - 3.0, x - r.x + d / 2.0, 6.0), c, [3.0; 4]));
                out.push(It::Rect(R::new(x, mid - d / 2.0, d, d), c, [d / 2.0; 4]));
                return;
            }
            ("input", "color") => {
                let v = self.values.get(&n).map(String::as_str).or(self.dom.attr(n, "value")).and_then(crate::css::color).unwrap_or(Rgba(0, 0, 0, 255));
                out.push(It::Rect(R::new(r.x + 3.0, r.y + 3.0, (r.w - 6.0).max(0.0), (r.h - 6.0).max(0.0)), fade(v, s.opacity), [0.0; 4]));
                return;
            }
            ("progress" | "meter", _) => {
                let g = |a: &str, d: f32| self.dom.attr(n, a).and_then(|v| v.parse().ok()).unwrap_or(d);
                let f = (g("value", 0.0) / g("max", 1.0).max(0.001)).clamp(0.0, 1.0);
                if !s.raw { out.push(It::Rect(R::new(r.x, r.y, r.w * f, r.h), fade(s.accent.unwrap_or(if tag == "meter" { Rgba(16, 124, 16, 255) } else { RED }), s.opacity), [r.h / 2.0; 4])) }
                return;
            }
            _ => {}
        }
        out.push(It::Clip(R::new(r.x - 1.0, r.y - 2.0, r.w + 2.0, r.h + 4.0), [0.0; 4]));
        let focus = self.focus.filter(|f| f.0 == n && crate::page::dated(ty, "").is_none());
        if let Some((t, hint)) = &b.label {
            let c = if *hint { b.hint.map_or(fade(ink, 0.55), |c| fade(c, s.opacity)) } else { ink };
            let f = self.sh.suit(&s);
            if tag == "textarea" {
                let fc = self.sh.face(f).clone();
                let lh = s.line_height();
                let mut y = r.y + fc.asc * s.size;
                let mut left = focus.map(|f| f.1).filter(|p| self.tail.is_none_or(|t| t == *p));
                let pick = focus.and_then(|f| self.tail.map(|t| (f.1.min(t), f.1.max(t)))).filter(|q| q.0 < q.1 && !hint);
                let mut from = 0;
                let rows = self.sh.rows(f, s.size, s.spacing, t, if self.dom.attr(n, "wrap").is_some_and(|w| w.eq_ignore_ascii_case("off")) || matches!(s.white, White::Pre | White::Nowrap) { f32::MAX } else { r.w });
                for (l, soft) in rows {
                    let long = l.chars().count();
                    if let Some((a, b)) = pick.map(|(a, b)| (a.saturating_sub(from), b.saturating_sub(from).min(long + 1))).filter(|(a, b)| a < b && *a <= long) {
                        let mut at = |i: usize| self.sh.width(f, s.size, s.spacing, &l.chars().take(i).collect::<String>());
                        // Seçilen satır sonu dar bir şerit olarak görünür
                        let (p, q) = (at(a), at(b) + if b > long { s.size * 0.3 } else { 0.0 });
                        out.push(It::Rect(R::new(r.x + p, y - fc.asc * s.size, q - p, lh), PICK, [0.0; 4]));
                    }
                    from += long + !soft as usize;
                    if let Some(p) = left {
                        let len = l.chars().count();
                        if (p < len || p == len && !soft) && !hint {
                            let x = self.sh.width(f, s.size, s.spacing, &l.chars().take(p).collect::<String>());
                            out.push(It::Rect(R::new(r.x + x, y - fc.asc * s.size, 1.2, lh), ink, [0.0; 4]));
                            left = None;
                        } else {
                            left = p.checked_sub(len + !soft as usize);
                        }
                    }
                    let (x, l) = if s.rtl || crate::yon::may(l) { let l = crate::yon::line(l, s.rtl); (if s.rtl { r.x + r.w - self.sh.width(f, s.size, s.spacing, &l) } else { r.x }, l) } else { (r.x, l.into()) };
                    out.push(It::Text { x, base: y, w: r.w, text: l.as_str().into(), face: f, size: s.size, spacing: s.spacing, c, node: 0 });
                    y += lh;
                }
            } else {
                let button = tag == "button" || matches!(ty, "submit" | "button" | "reset" | "file");
                // Uzun metinde imleç görünür kalsın
                let mut q = r;
                if let Some((_, p)) = focus {
                    let x = if *hint { 0.0 } else { self.sh.width(f, s.size, s.spacing, &t.chars().take(p).collect::<String>()) };
                    q.x -= (x - r.w + 2.0).max(0.0);
                    let bar = |x: f32, w: f32, c| It::Rect(R::new(q.x + x, r.y + r.h / 2.0 - s.size * 0.6, w, s.size * 1.2), c, [0.0; 4]);
                    match self.tail.filter(|t| *t != p && !hint) {
                        Some(o) => { let z = self.sh.width(f, s.size, s.spacing, &t.chars().take(o).collect::<String>()); out.push(bar(x.min(z), (x - z).abs(), PICK)) }
                        None => out.push(bar(x, 1.2, ink)),
                    }
                }
                let al = match s.align { Align::Start if s.rtl && !s.side => Align::End, Align::End if s.rtl && !s.side => Align::Start, a => a };
                self.label(s, &crate::yon::line(t, s.rtl), q, c, if button { Align::Center } else { al }, out, 0);
            }
        }
        out.push(It::Unclip);
        if tag == "select" && !s.pictured() && !s.raw {
            let (x, y) = (r.x + r.w + 7.0, r.y + r.h / 2.0 - 2.0);
            for i in 0..4 {
                out.push(It::Rect(R::new(x + i as f32, y + i as f32, 8.0 - 2.0 * i as f32, 1.0), ink, [0.0; 4]));
            }
        }
    }

    fn inside<'b>(&mut self, b: &'b Bx, ox: f32, oy: f32, out: &mut Vec<It>, later: &mut Later<'b>, fixed: bool) {
        let s = &b.s;
        let (mut x, mut y) = (ox + b.x, oy + b.y);
        if let Some((dx, dy)) = &s.shift {
            x += dx.px(s.size, Some(b.w), self.env).unwrap_or(0.0);
            y += dy.px(s.size, Some(b.h), self.env).unwrap_or(0.0);
        }
        let (held, hold) = (self.area, self.hold);
        // Yapışkan öğenin gezebileceği boy: kayan alanda içeriğin tamamı
        let mut tall = b.h;
        let clip = (s.clip || b.rolls()) && !b.node.is_some_and(|n| self.dom.tag(n) == "html");
        if clip {
            let c = (R::new(x + s.border(3), y + s.border(0), b.w - s.border(1) - s.border(3), b.h - s.border(0) - s.border(2)), self.radius(b), None);
            let mut c: Cut = c;
            out.push(It::Clip(c.0, c.1));
            let (w, h) = extent(b, self.env);
            let far = |v: f32| if v > 0.9 { v.ceil() } else { 0.0 };
            let max = (far(w - c.0.w), far(h - c.0.h));
            if let Some(node) = b.node.filter(|_| max.0 > 0.0 || max.1 > 0.0) {
                let (ax, ay, seq) = self.rolls.get(&node).copied().unwrap_or_default();
                let at = (ax.clamp(0.0, max.0), ay.clamp(0.0, max.1));
                // Bir yönü kesilen kutunun belirtilmeyen öteki yönü kendiliğinden kayar (`visible` → `auto`)
                let own = |i: usize| s.over[i] == 0 && matches!(s.over[1 - i], 1 | 3 | 4);
                let user = (s.roll.0 || own(0), s.roll.1 || own(1));
                let a = Arc::new(Area { node, r: c.0, vis: self.seen(c.0).unwrap_or(R::new(0.0, 0.0, 0.0, 0.0)), fixed, at, max, user, bare: s.bare, seq });
                out.push(It::Roll(a.clone()));
                c.2 = Some(self.list.areas.len());
                self.area = c.2;
                self.list.areas.push(a);
                (x, y) = (x - at.0, y - at.1);
                (self.hold.2, self.hold.3) = (self.hold.2 + at.0, self.hold.3 + at.1);
                tall += max.1;
            }
            self.clips.push(c);
        }
        if s.pos != Pos::Static || s.shift.is_some() || s.holds() { self.hold = (self.clips.len(), self.area, 0.0, 0.0) }
        // Önce bloklar, sonra float'lar, en üstte metin
        let order = |k: &Bx| (k.s.float != 0) as u8;
        for pass in 0..2 {
            for k in b.kids.iter().filter(|k| order(k) == pass) {
                if self.only.is_some_and(|o| k.node.is_some_and(|n| !o.contains(&n))) { continue }
                let (put, cell) = (k.s.pos != Pos::Static, matches!(b.k, Kind::Flex | Kind::Grid));
                let whole = k.s.z.is_some() && (put || cell) || matches!(k.s.pos, Pos::Fixed | Pos::Sticky) || k.s.opacity < s.opacity || k.s.shift.is_some() || k.s.stretch.is_some() || k.s.turn.is_some() || k.s.thin || k.s.alone != 0;
                if put || whole {
                    // Üst katmandaki öğe ayrıca çizilir
                    if k.node.is_some_and(|n| self.dom.tops.iter().any(|t| t.0 == n)) { continue }
                    let stick = (k.s.pos == Pos::Sticky).then(|| {
                        let at = |i: usize| k.s.inset[i].px(k.s.size, Some(self.env.vh), self.env);
                        let e = |i: usize| s.border(i) + s.p[i].px(s.size, Some(b.w), self.env).unwrap_or(0.0);
                        Stick { y: y + k.y, h: k.h, top: at(0), bottom: at(2), up: (k.y - e(0)).max(0.0), down: (tall - e(2) - k.y - k.h).max(0.0), area: self.area }
                    }).filter(|s| s.top.is_some() || s.bottom.is_some());
                    let stick = stick.map(|s| { self.list.sticks.push(s); self.list.sticks.len() - 1 });
                    let free = k.s.pos == Pos::Absolute && self.hold.0 < self.clips.len();
                    let (x, y, cuts, area) = if free { (x + self.hold.2, y + self.hold.3, self.hold.0, self.hold.1) } else { (x, y, self.clips.len(), self.area) };
                    later.push(Late { z: k.s.z.filter(|_| put || cell).unwrap_or(0), k, x, y, clips: self.clips[..cuts].to_vec(), area, stick, away: self.away || matches!(k.s.pos, Pos::Absolute | Pos::Fixed), whole, drawn: None });
                    continue;
                }
                self.own(k, x, y, out, fixed);
                self.inside(k, x, y, out, later, fixed);
            }
        }
        for f in &b.frags {
            if let Some(o) = self.only {
                if let Frag::Box { x: fx, y: fy, w, h, s, node, .. } = f { if s.visible && o.contains(node) { self.place(R::new(x + fx, y + fy, *w, *h), *node, fixed, !s.ghost, s.content_str.is_some()) } }
                continue;
            }
            if let (Frag::Text { base, text, s, .. }, false) = (f, self.away) {
                if y + base < self.env.vh * 2.0 {
                    let v = &mut self.list.veil;
                    *(if !s.visible || s.opacity < 0.05 { &mut v.0 } else { &mut v.1 }) += text.trim().len();
                }
            }
            match f {
                Frag::Box { x: fx, y: fy, w, h, s, node, first, last } if s.visible => {
                    if let Some(id) = self.dom.attr(*node, "id").or_else(|| self.dom.attr(*node, "name")).filter(|_| *first) {
                        self.list.anchors.entry(id.into()).or_insert(y + fy);
                    }
                    let r = R::new(x + fx, y + fy, *w, *h);
                    self.place(r, *node, fixed, !s.ghost, s.content_str.is_some());
                    let m = r.w.min(r.h) / 2.0;
                    let g = |i: usize| s.radius[i].px(s.size, Some(r.w), self.env).unwrap_or(0.0).clamp(0.0, m.max(0.0));
                    let rad = [if *first { g(0) } else { 0.0 }, if *last { g(1) } else { 0.0 }, if *last { g(2) } else { 0.0 }, if *first { g(3) } else { 0.0 }];
                    self.ground(s, r, rad, out, false, true);
                    let bw = [s.border(0), if *last { s.border(1) } else { 0.0 }, s.border(2), if *first { s.border(3) } else { 0.0 }];
                    if bw.iter().any(|w| *w > 0.0) {
                        out.push(frame(s, r, bw, rad));
                    }
                    if let Some(t) = target(self.dom, *node) {
                        if let Some(r) = self.seen(r).filter(|_| !s.ghost) { self.list.hits.push((r, t, fixed, self.stick)) }
                    }
                }
                Frag::Text { x: fx, base, w, text, s, node } if s.visible => {
                    let c = fade(s.fill.unwrap_or(s.color), s.opacity);
                    let f = self.sh.suit(&s);
                    let (tx, ty) = (x + fx, y + base);
                    let dc = fade(s.deco_color.unwrap_or(s.color), s.opacity);
                    let t = (s.size / 14.0).max(1.0).round();
                    // İlk yazılan gölge en üsttedir
                    for g in s.glow.iter().flat_map(|g| g.iter().rev()) {
                        out.push(It::Glow { x: tx + g.x, base: ty + g.y, text: text.as_str().into(), face: f, size: s.size, spacing: s.spacing, c: fade(g.color, s.opacity), blur: g.blur });
                    }
                    let t = if s.deco_line.1 >= 0.0 { s.deco_line.1.max(1.0) } else { t };
                    let line = |y: f32, out: &mut Vec<It>| match s.deco_line.0 {
                        0 => out.push(It::Rect(R::new(tx, y, *w, t), dc, [0.0; 4])),
                        4 => {
                            // Dalga, birer noktalık dikey parçalardan
                            let n = (w.ceil() as usize).min(1500);
                            for i in 0..n { let d = (i as f32 * std::f32::consts::PI / (2.0 + t)).sin() * (1.0 + t * 0.5); out.push(It::Rect(R::new(tx + i as f32, y + d + 1.0, 1.0, t), dc, [0.0; 4])) }
                        }
                        k => { let h = if k == 3 { t * 3.0 } else { t }; out.push(It::Dash(R::new(tx, y, *w, h), [h, 0.0, 0.0, 0.0], [dc; 4], [k; 4], [0.0; 4])) }
                    };
                    if s.deco & 1 != 0 {
                        line(ty + if s.deco_line.2 >= 0.0 { s.deco_line.2 } else { (s.size * 0.12).max(1.5) }, out);
                    }
                    if s.deco & 4 != 0 {
                        line(ty - s.size * 0.95, out);
                    }
                    if let Some(g) = s.ink.as_ref().filter(|_| c.3 < 128) {
                        // Geçişli yazı: her harf, kutudaki yerinin rengini alır
                        let a = g.angle.to_radians();
                        let (l, py, mut dx) = ((a.sin().abs() * b.w + a.cos().abs() * b.h).max(1.0), base - s.size * 0.35 - b.h / 2.0, 0.0);
                        for ch in text.chars() {
                            let mut one = [0; 4];
                            let one = &*ch.encode_utf8(&mut one);
                            let cw = self.sh.width(f, s.size, s.spacing, one);
                            let t = if g.radial || g.conic { 0.5 } else { ((fx + dx + cw / 2.0 - b.w / 2.0) * a.sin() - py * a.cos()) / l + 0.5 };
                            out.push(It::Text { x: tx + dx, base: ty, w: cw, text: one.into(), face: f, size: s.size, spacing: s.spacing, c: fade(along(g, t), s.opacity), node: *node });
                            dx += cw;
                        }
                    } else {
                        out.push(It::Text { x: tx, base: ty, w: *w, text: text.as_str().into(), face: f, size: s.size, spacing: s.spacing, c, node: *node });
                    }
                    if s.deco & 2 != 0 {
                        line(ty - s.size * 0.3, out);
                    }
                }
                _ => {}
            }
        }
        if clip {
            out.push(It::Unclip);
            self.clips.pop();
            self.area = held;
        }
        self.hold = hold;
    }
}

const RED: Rgba = Rgba(255, 51, 85, 255);
/// `input type=range`: (0..1 arası yeri, en az, en çok, adım)
pub fn slide(d: &Dom, n: Id, v: Option<&String>) -> (f32, f64, f64, f64) {
    let g = |a: &str| d.attr(n, a).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
    let lo = g("min").unwrap_or(0.0);
    let hi = g("max").unwrap_or(100.0).max(lo);
    let v = v.and_then(|v| v.trim().parse().ok()).or(g("value")).filter(|v: &f64| v.is_finite()).unwrap_or((lo + hi) / 2.0);
    let step = if d.attr(n, "step").is_some_and(|s| s.eq_ignore_ascii_case("any")) { 0.0 } else { g("step").filter(|s| *s > 0.0).unwrap_or(1.0) };
    (if hi > lo { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 } else { 0.0 }, lo, hi, step)
}

/// Kayan alanın çubukları (dikey, yatay)
pub fn thumbs(a: &Area, at: (f32, f32)) -> [Option<R>; 2] {
    let r = &a.r;
    let len = |view: f32, max: f32| (view * view / (view + max)).max(24.0).min(view);
    let v = (a.user.1 && a.max.1 > 0.0 && r.h > 30.0).then(|| { let l = len(r.h, a.max.1); R::new(r.x + r.w - 6.0, r.y + (r.h - l) * at.1 / a.max.1, 4.0, l) });
    let h = (a.user.0 && a.max.0 > 0.0 && r.w > 30.0).then(|| { let l = len(r.w, a.max.0); R::new(r.x + (r.w - l) * at.0 / a.max.0, r.y + r.h - 6.0, l, 4.0) });
    [v, h]
}
impl List {
    /// Yapışkan öğenin gezdiği aralık: içinde kaydığı alan ya da görünen sayfa
    fn span(&self, s: &Stick) -> Option<(f32, f32)> { s.area.and_then(|a| self.areas.get(a)).map(|a| (a.r.y, a.r.y + a.r.h)) }
    /// Yapışkan öğenin, görünen aralık `y..y+vh` iken kayması
    pub fn stuck(&self, i: Option<usize>, y: f32, vh: f32) -> f32 {
        i.and_then(|i| self.sticks.get(i)).map_or(0.0, |s| s.slip(self.span(s).unwrap_or((y, y + vh))))
    }
    /// Noktanın altında en son çizilen yer; `a` sabit öğelere, `b` sayfayla kayanlara göre noktadır
    pub fn hit(&self, a: (f32, f32), b: (f32, f32), y: f32, vh: f32) -> Option<Id> {
        self.hits.iter().rev().find(|h| {
            let (p, y) = if h.2 { (a, 0.0) } else { (b, y) };
            h.0.has(p.0, p.1 - self.stuck(h.3, y, vh))
        }).map(|h| h.1)
    }
    /// Bütün yapışkan öğeler, gezdikleri aralıklarla (sayfayla gezende yok)
    pub fn sticky(&self) -> impl Iterator<Item = Held> + '_ { self.sticks.iter().map(|s| (*s, self.span(s))) }
}

/// Geçişin `t` (0-1) konumundaki rengi
fn along(g: &Grad, t: f32) -> Rgba {
    let n = (g.stops.len() - 1).max(1) as f32;
    let at = |i: usize| match &g.stops[i].1 { Some(Len::Pct(p)) => p / 100.0, _ => i as f32 / n };
    let Some(i) = (1..g.stops.len()).find(|i| t <= at(*i)) else { return g.stops[g.stops.len() - 1].0 };
    let (a, b) = (g.stops[i - 1].0, g.stops[i].0);
    let k = ((t - at(i - 1)) / (at(i) - at(i - 1)).max(0.001)).clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k) as u8;
    Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), m(a.3, b.3))
}

/// Tıklanabilir en yakın ata
pub fn target(d: &Dom, n: Id) -> Option<Id> {
    d.up(n, |d, x| match d.tag(x) {
        "a" => d.attr(x, "href").is_some(),
        "input" => d.attr(x, "type") != Some("hidden"),
        "button" | "select" | "textarea" | "summary" | "label" | "video" | "option" => true,
        _ => false,
    })
}

// ---- pikseller ----

pub struct Canvas {
    /// Kayan alanların şu anki yeri; liste bundan farklı bir yerde çizilmişse fark uygulanır
    pub rolls: HashMap<Id, (f32, f32)>,
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// (alan, köşeleri bu alana giren yuvarlak kutular)
    clip: Vec<(R, Vec<(R, Rad)>)>,
    /// İçteki sayfa çizilirken onun görünen aralığı: yapışkan öğeler buna yapışır
    /// Sayfanın göründüğü üst ve alt sınır; yalnızca bir parça çizilirken yapışkan öğeler buna göre durur
    pub span: Option<(f32, f32)>,
    /// Canlı SVG'lerin çizildiği geçici alan
    spare: Vec<u8>,
    /// Kaç kat ayrı çizimin içinde
    deep: u8,
}

#[inline]
fn mix(d: &mut u32, c: Rgba, cov: u32) {
    let a = c.3 as u32 * cov / 255;
    if a == 0 {
        return;
    }
    if a >= 255 {
        *d = (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32;
        return;
    }
    let ia = 255 - a;
    let f = |s: u32, sh: u32| ((s * a + (*d >> sh & 255) * ia + 127) / 255) << sh;
    *d = f(c.0 as u32, 16) | f(c.1 as u32, 8) | f(c.2 as u32, 0);
}

/// Yuvarlatılmış dikdörtgene işaretli uzaklık (içeride eksi)
fn sdf(r: &R, rad: &Rad, x: f32, y: f32) -> f32 {
    let (cx, cy) = (x - r.x - r.w / 2.0, y - r.y - r.h / 2.0);
    if rad.iter().any(|v| *v < 0.0) {
        let (a, b, c, d) = (x - r.x, y - r.y, r.x + r.w - x, r.y + r.h - y);
        for (v, dx, dy) in [(rad[0], a, b), (rad[1], c, b), (rad[2], c, d), (rad[3], a, d)] {
            let (rx, ry) = oval(r, v);
            if dx < rx && dy < ry {
                let (px, py) = ((rx - dx) / rx, (ry - dy) / ry);
                let k = px.hypot(py);
                return k * (k - 1.0) / (px / rx).hypot(py / ry).max(1e-6);
            }
        }
        let (dx, dy) = (cx.abs() - r.w / 2.0, cy.abs() - r.h / 2.0);
        return dx.max(dy).min(0.0) + dx.max(0.0).hypot(dy.max(0.0));
    }
    let mut q = match (cx < 0.0, cy < 0.0) { (true, true) => rad[0], (false, true) => rad[1], (false, false) => rad[2], _ => rad[3] };
    // Kutunun yarısını geçen köşe (dilim, yaprak) ortadan öteye taşar
    let half = (r.w.min(r.h) / 2.0) + 0.01;
    if rad.iter().any(|v| *v > half) {
        let (a, b, c, d) = (x - r.x, y - r.y, r.x + r.w - x, r.y + r.h - y);
        q = 0.0;
        for (v, dx, dy) in [(rad[0], a, b), (rad[1], c, b), (rad[2], c, d), (rad[3], a, d)] {
            if dx < v && dy < v { return (v - dx).hypot(v - dy) - v }
        }
    }
    let (dx, dy) = (cx.abs() - r.w / 2.0 + q, cy.abs() - r.h / 2.0 + q);
    // Köşe bölgesinin dışında uzaklık tek eksendedir; karekök yalnızca köşede gerekir
    if dx > 0.0 && dy > 0.0 { dx.hypot(dy) - q } else { dx.max(dy) - q }
}

/// Yuvarlak köşeli kutunun `y` satırında köşe hesabı gerektirmeyen iç aralık
fn core(r: &R, m: f32, b: &[f32; 4], y: usize) -> (usize, usize) {
    let y = y as f32 + 0.5;
    let (a, z) = if y > r.y + m && y < r.y + r.h - m { (r.x + b[3] + 1.0, r.x + r.w - b[1] - 1.0) } else if y > r.y + b[0] + 1.0 && y < r.y + r.h - b[2] - 1.0 { (r.x + m, r.x + r.w - m) } else { return (0, 0) };
    let (a, z) = (a.max(0.0).ceil() as usize, z.max(0.0).floor() as usize);
    if a < z { (a, z) } else { (0, 0) }
}

/// Üç kez kutu ortalaması, Gauss bulanıklığına yakındır; süresi yarıçapa bağlı değildir
/// `soften` gibi, ama dizinin dışını sıfır saymaz: kenarlardaki payda içeride kalan kadardır
fn smooth(a: &mut [u8], w: usize, h: usize, r: usize) {
    let mut line = vec![0u32; w.max(h)];
    let mut pass = |start: usize, step: usize, n: usize| for _ in 0..3 {
        for i in 0..n { line[i] = a[start + i * step] as u32 }
        let (mut sum, mut k): (u32, u32) = (line[..r.min(n)].iter().sum(), r.min(n) as u32);
        for i in 0..n {
            if i + r < n { sum += line[i + r]; k += 1 }
            a[start + i * step] = ((sum + k / 2) / k) as u8;
            if i >= r { sum -= line[i - r]; k -= 1 }
        }
    };
    (0..h).for_each(|y| pass(y * w, 1, w));
    (0..w).for_each(|x| pass(x, w, h));
}
/// mix-blend-mode formülleri: alttaki ve üstteki renk 0..1 arasında
fn blend(mode: u8, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let lum = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    let (low, high) = (|c: [f32; 3]| c.iter().fold(1f32, |a, v| a.min(*v)), |c: [f32; 3]| c.iter().fold(0f32, |a, v| a.max(*v)));
    let sat = |c: [f32; 3]| high(c) - low(c);
    let with_lum = |c: [f32; 3], l: f32| {
        let d = l - lum(c);
        let c = c.map(|v| v + d);
        let (n, x) = (c.iter().fold(f32::MAX, |a, v| a.min(*v)), c.iter().fold(f32::MIN, |a, v| a.max(*v)));
        let c = if n < 0.0 { c.map(|v| l + (v - l) * l / (l - n).max(1e-6)) } else { c };
        if x > 1.0 { c.map(|v| l + (v - l) * (1.0 - l) / (x - l).max(1e-6)) } else { c }
    };
    let with_sat = |c: [f32; 3], k: f32| { let (n, x) = (low(c), high(c)); c.map(|v| if x > n { (v - n) * k / (x - n) } else { 0.0 }) };
    match mode {
        12 => return with_lum(with_sat(s, sat(b)), lum(b)),
        13 => return with_lum(with_sat(b, sat(s)), lum(b)),
        14 => return with_lum(s, lum(b)),
        15 => return with_lum(b, lum(s)),
        _ => {}
    }
    let hard = |b: f32, s: f32| if s <= 0.5 { b * 2.0 * s } else { b + 2.0 * s - 1.0 - b * (2.0 * s - 1.0) };
    std::array::from_fn(|i| {
        let (b, s) = (b[i], s[i]);
        match mode {
            1 => b * s,
            2 => b + s - b * s,
            3 => hard(s, b),
            4 => b.min(s),
            5 => b.max(s),
            6 => if b <= 0.0 { 0.0 } else if s >= 1.0 { 1.0 } else { (b / (1.0 - s)).min(1.0) },
            7 => if b >= 1.0 { 1.0 } else if s <= 0.0 { 0.0 } else { 1.0 - ((1.0 - b) / s).min(1.0) },
            8 => hard(b, s),
            9 => if s <= 0.5 { b - (1.0 - 2.0 * s) * b * (1.0 - b) } else { let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() }; b + (2.0 * s - 1.0) * (d - b) },
            10 => (b - s).abs(),
            11 => b + s - 2.0 * b * s,
            _ => s,
        }
    })
}
fn soften(a: &mut [u8], w: usize, h: usize, r: usize) {
    let mut line = vec![0u32; w.max(h)];
    let mut pass = |start: usize, step: usize, n: usize| {
        for _ in 0..3 {
            for i in 0..n {
                line[i] = a[start + i * step] as u32;
            }
            let mut sum: u32 = line[..r.min(n)].iter().sum();
            for i in 0..n {
                sum += if i + r < n { line[i + r] } else { 0 };
                a[start + i * step] = ((sum + r as u32) / (2 * r as u32 + 1)) as u8;
                sum -= if i >= r { line[i - r] } else { 0 };
            }
        }
    };
    (0..h).for_each(|y| pass(y * w, 1, w));
    (0..w).for_each(|x| pass(x, w, h));
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self { rolls: HashMap::new(), w, h, px: vec![0xffffff; w * h], clip: vec![], span: None, spare: vec![], deep: 0 }
    }
    pub fn resize(&mut self, w: usize, h: usize) {
        if (w, h) != (self.w, self.h) {
            (self.w, self.h) = (w, h);
            self.px = vec![0xffffff; w * h];
        }
    }
    /// Resim baştan sona tek renk mi? Üç pikselden birine bakılır, tek tük fark sayılmaz
    pub fn flat(&self) -> bool {
        let (mut n, mut all): (HashMap<u32, usize>, usize) = (HashMap::new(), 0);
        for p in self.px.iter().step_by(3) { *n.entry(p & 0xf8f8f8).or_default() += 1; all += 1 }
        n.values().max().is_none_or(|m| all - m <= all / 5000)
    }
    fn bounds(&self, r: &R) -> Option<(usize, usize, usize, usize)> {
        let c = self.clip.last().map_or(R::new(0.0, 0.0, self.w as f32, self.h as f32), |c| c.0);
        let r = r.and(&c);
        let (x0, y0) = (r.x.floor().max(0.0) as usize, r.y.floor().max(0.0) as usize);
        let (x1, y1) = (((r.x + r.w).ceil().max(0.0) as usize).min(self.w), ((r.y + r.h).ceil().max(0.0) as usize).min(self.h));
        (x0 < x1 && y0 < y1).then_some((x0, y0, x1, y1))
    }
    /// Etkin yuvarlak köşeli kırpmanın bu pikseldeki payı
    #[inline]
    fn cover(&self, x: usize, y: usize) -> u32 {
        let Some((_, l)) = self.clip.last() else { return 255 };
        l.iter().fold(255, |k, (r, rad)| (k as f32 * (0.5 - sdf(r, rad, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0)) as u32)
    }
    /// Kırpma alanı ekler. Yuvarlak köşeler alanın kendi köşeleridir: yalnızca bir parçası çizilirken de yerleri değişmez
    pub fn push(&mut self, r: R, rad: Rad) {
        let (in_, mut l) = self.clip.last().map_or((r.and(&R::new(0.0, 0.0, self.w as f32, self.h as f32)), vec![]), |c| (r.and(&c.0), c.1.clone()));
        if rad != [0.0; 4] { l.push((r, rad)) }
        // Çizilecek yer köşelerin uzağındaysa hesap gerekmez
        l.retain(|(s, rad)| {
            let m = deep(s, rad) + 1.0;
            let far = |a: f32, b: f32| in_.x >= s.x + a && in_.x + in_.w <= s.x + s.w - a && in_.y >= s.y + b && in_.y + in_.h <= s.y + s.h - b;
            !far(m, 1.0) && !far(1.0, m)
        });
        self.clip.push((in_, l));
    }
    pub fn pop(&mut self) {
        self.clip.pop();
    }
    /// Verilen yerdeki görüntüyü `d` piksel aşağı (eksiyse yukarı) taşır; açılan yer eskisi gibi kalır
    pub fn slide(&mut self, r: R, d: isize) {
        let (x0, x1) = ((r.x.max(0.0) as usize).min(self.w), ((r.x + r.w).max(0.0) as usize).min(self.w));
        let (y0, y1) = ((r.y.max(0.0) as usize).min(self.h), ((r.y + r.h).max(0.0) as usize).min(self.h));
        let n = d.unsigned_abs();
        if x0 >= x1 || y0 + n >= y1 { return }
        let mut row = |from: usize, to: usize| self.px.copy_within(from * self.w + x0..from * self.w + x1, to * self.w + x0);
        if d > 0 { for y in (y0..y1 - n).rev() { row(y, y + n) } } else { for y in y0 + n..y1 { row(y, y - n) } }
    }
    pub fn rect(&mut self, r: R, c: Rgba, rad: Rad) {
        if c.3 == 0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        if rad == [0.0; 4] {
            // Keskin kenar: piksele oturt, en az bir piksel kalınlık bırak
            let (x0, y0) = (r.x.round(), r.y.round());
            let q = R::new(x0, y0, ((r.x + r.w).round() - x0).max(1.0), ((r.y + r.h).round() - y0).max(1.0));
            let Some((x0, y0, x1, y1)) = self.bounds(&q) else { return };
            let round = self.clip.last().is_some_and(|c| !c.1.is_empty());
            for y in y0..y1 {
                if round {
                    for x in x0..x1 {
                        let k = self.cover(x, y);
                        mix(&mut self.px[y * self.w + x], c, k);
                    }
                } else {
                    let row = &mut self.px[y * self.w + x0..y * self.w + x1];
                    if c.3 == 255 { row.fill((c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32) } else { row.iter_mut().for_each(|d| mix(d, c, 255)) }
                }
            }
            return;
        }
        let Some((x0, y0, x1, y1)) = self.bounds(&r) else { return };
        let m = deep(&r, &rad) + 1.0;
        let plain = self.clip.last().is_none_or(|c| c.1.is_empty());
        let solid = (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32;
        for y in y0..y1 {
            let (i0, i1) = if plain { core(&r, m, &[0.0; 4], y) } else { (0, 0) };
            let (i0, i1) = (i0.clamp(x0, x1), i1.clamp(x0, x1));
            if i0 < i1 {
                let row = &mut self.px[y * self.w + i0..y * self.w + i1];
                if c.3 == 255 { row.fill(solid) } else { row.iter_mut().for_each(|d| mix(d, c, 255)) }
            }
            let edge = if i0 < i1 { (x0..i0).chain(i1..x1) } else { (x0..x1).chain(0..0) };
            for x in edge {
                let a = (0.5 - sdf(&r, &rad, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if a > 0.0 {
                    let k = (a * self.cover(x, y) as f32) as u32;
                    mix(&mut self.px[y * self.w + x], c, k);
                }
            }
        }
    }
    #[inline(never)]
    fn border(&mut self, r: R, w: [f32; 4], c: [Rgba; 4], rad: Rad) {
        if rad == [0.0; 4] {
            let p = |v: f32| if v > 0.0 { v.max(1.0).round() } else { 0.0 };
            let (x0, y0, x1, y1) = (r.x.round(), r.y.round(), (r.x + r.w).round(), (r.y + r.h).round());
            let w = w.map(p);
            if (0..4).any(|i| w[i] > 0.0 && c[i] != c[(i + 1) % 4] && w[(i + 1) % 4] > 0.0) && w.iter().any(|w| *w > 1.0) {
                // Farklı renkli kenarlar köşede çapraz birleşir (CSS üçgenleri böyle çizilir)
                let q = R::new(x0, y0, x1 - x0, y1 - y0);
                let Some((a0, b0, a1, b1)) = self.bounds(&q) else { return };
                for y in b0..b1 {
                    for x in a0..a1 {
                        // Noktanın bir yerinde hangi kenar görünür
                        let side = |fx: f32, fy: f32| {
                            let d = [fy - y0, x1 - fx, y1 - fy, fx - x0];
                            if (0..4).all(|i| d[i] > w[i]) { return None }
                            (0..4).filter(|i| w[*i] > 0.0).min_by(|a, b| (d[*a] / w[*a]).total_cmp(&(d[*b] / w[*b])))
                        };
                        let (fx, fy) = (x as f32, y as f32);
                        let one = side(fx + 0.05, fy + 0.05);
                        let k = self.cover(x, y);
                        if [(0.95, 0.05), (0.05, 0.95), (0.95, 0.95)].iter().all(|p| side(fx + p.0, fy + p.1) == one) {
                            if let Some(i) = one { mix(&mut self.px[y * self.w + x], c[i], k) }
                            continue;
                        }
                        // Çaprazın geçtiği nokta: kenarların payı on altı yerden sayılır
                        let mut n = [0u32; 4];
                        for s in 0..16 { if let Some(i) = side(fx + (s % 4) as f32 * 0.25 + 0.125, fy + (s / 4) as f32 * 0.25 + 0.125) { n[i] += 1 } }
                        let p = self.px[y * self.w + x];
                        let mut sum = [(p >> 16 & 255) * (16 - n.iter().sum::<u32>()), (p >> 8 & 255) * (16 - n.iter().sum::<u32>()), (p & 255) * (16 - n.iter().sum::<u32>())];
                        for i in (0..4).filter(|i| n[*i] > 0) { let mut q = p; mix(&mut q, c[i], k); for (v, s) in sum.iter_mut().zip([16, 8, 0]) { *v += (q >> s & 255) * n[i] } }
                        self.px[y * self.w + x] = (sum[0] + 8) / 16 << 16 | (sum[1] + 8) / 16 << 8 | (sum[2] + 8) / 16;
                    }
                }
                return;
            }
            self.edge(R::new(x0, y0, x1 - x0, w[0]), c[0]);
            self.edge(R::new(x0, y1 - w[2], x1 - x0, w[2]), c[2]);
            self.edge(R::new(x0, y0 + w[0], w[3], y1 - y0 - w[0] - w[2]), c[3]);
            self.edge(R::new(x1 - w[1], y0 + w[0], w[1], y1 - y0 - w[0] - w[2]), c[1]);
            return;
        }
        let inn = R::new(r.x + w[3], r.y + w[0], (r.w - w[1] - w[3]).max(0.0), (r.h - w[0] - w[2]).max(0.0));
        let ir = [less(rad[0], w[0].max(w[3])), less(rad[1], w[0].max(w[1])), less(rad[2], w[2].max(w[1])), less(rad[3], w[2].max(w[3]))];
        let Some((x0, y0, x1, y1)) = self.bounds(&r) else { return };
        let m = deep(&r, &rad) + 1.0 + w.iter().fold(0f32, |a, b| a.max(*b));
        for y in y0..y1 {
            // Kutunun içi boştur, yalnızca kenarlar taranır
            let (i0, i1) = core(&r, m, &w, y);
            let (i0, i1) = (i0.clamp(x0, x1), i1.clamp(x0, x1));
            let edge = if i0 < i1 { (x0..i0).chain(i1..x1) } else { (x0..x1).chain(0..0) };
            for x in edge {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let a = (0.5 - sdf(&r, &rad, fx, fy)).clamp(0.0, 1.0) - (0.5 - sdf(&inn, &ir, fx, fy)).clamp(0.0, 1.0);
                if a > 0.0 {
                    // En yakın kenarın rengi
                    let d = [(fy - r.y, 0), (r.x + r.w - fx, 1), (r.y + r.h - fy, 2), (fx - r.x, 3)];
                    let i = d.iter().filter(|d| w[d.1] > 0.0).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |d| d.1);
                    let k = (a * self.cover(x, y) as f32) as u32;
                    mix(&mut self.px[y * self.w + x], c[i], k);
                }
            }
        }
    }
    fn dashed(&mut self, r: R, w: [f32; 4], c: [Rgba; 4], kd: [u8; 4], rad: Rad) {
        // Elips köşeli kutunun kesikli kenarı düz çizilir
        if rad.iter().any(|v| *v < 0.0) { return self.border(r, w, c, rad) }
        let two = |i: usize| kd[i] == 3 && w[i] >= 3.0;
        if (0..4).any(two) {
            let t: [f32; 4] = std::array::from_fn(|i| if two(i) { (w[i] / 3.0).round().max(1.0) } else { 0.0 });
            let g: [f32; 4] = std::array::from_fn(|i| if two(i) { w[i] - t[i] } else { 0.0 });
            self.border(r, t, c, rad);
            let q = R::new(r.x + g[3], r.y + g[0], (r.w - g[1] - g[3]).max(0.0), (r.h - g[0] - g[2]).max(0.0));
            self.border(q, t, c, std::array::from_fn(|i| less(rad[i], g[i].max(g[(i + 3) % 4]))));
        }
        let one: [f32; 4] = std::array::from_fn(|i| if two(i) { 0.0 } else { w[i] });
        let th = one.map(|v| if v > 0.0 { v.max(1.0).round() } else { 0.0 });
        if th == [0.0; 4] {
            return;
        }
        let (x0, y0, x1, y1) = (r.x.round(), r.y.round(), (r.x + r.w).round(), (r.y + r.h).round());
        let flat = rad == [0.0; 4];
        // Yuvarlak köşeler düz çizilir, kesikler köşelerin arasında başlar
        for (i, d) in rad.map(f32::ceil).into_iter().enumerate().filter(|x| x.1 > 0.0) {
            let q = match i { 0 => R::new(x0, y0, d, d), 1 => R::new(x1 - d, y0, d, d), 2 => R::new(x1 - d, y1 - d, d, d), _ => R::new(x0, y1 - d, d, d) };
            self.push(q, [0.0; 4]);
            self.border(r, one, c, rad);
            self.pop();
        }
        let area = self.clip.last().map_or(R::new(0.0, 0.0, self.w as f32, self.h as f32), |c| c.0);
        for i in 0..4 {
            let (t, across) = (th[i], i % 2 == 0);
            let (a, b) = match i { 0 => (x0 + rad[0].ceil(), x1 - rad[1].ceil()), 1 => (y0 + rad[1].ceil(), y1 - rad[2].ceil()), 2 => (x0 + rad[3].ceil(), x1 - rad[2].ceil()), _ => (y0 + rad[0].ceil(), y1 - rad[3].ceil()) };
            let len = b - a;
            if t <= 0.0 || len.is_nan() || len <= 0.0 {
                continue;
            }
            let (d, gap) = match kd[i] { 1 if t < 3.0 => (3.0 * t, 2.0 * t), 1 => (2.0 * t, t), 2 => (t, t), _ => (len, 0.0) };
            let n = ((len + gap) / (d + gap)).floor().max(1.0);
            // Aralık, çizginin iki ucu da dolu bitecek kadar açılır
            let step = if n < 2.0 { len } else { (len - d) / (n - 1.0) };
            let (lo, hi) = if across { (area.x, area.x + area.w) } else { (area.y, area.y + area.h) };
            let first = ((lo - a - d) / step).floor().max(0.0);
            let last = ((hi - a) / step).ceil().min(n - 1.0);
            for j in (0..20_000).map(|j| first + j as f32).take_while(|j| *j <= last) {
                let (mut p, mut q) = ((a + j * step).round(), (a + j * step + d).round().min(b));
                let dot = kd[i] == 2 && t >= 2.0;
                if !across && flat {
                    // Köşeyi yatay kenar çizdi
                    if dot && (j == 0.0 && th[0] > 0.0 || j == n - 1.0 && th[2] > 0.0) {
                        continue;
                    }
                    (p, q) = (p.max(y0 + th[0]), q.min(y1 - th[2]));
                }
                if q <= p {
                    continue;
                }
                let s = match i { 0 => R::new(p, y0, q - p, t), 1 => R::new(x1 - t, p, t, q - p), 2 => R::new(p, y1 - t, q - p, t), _ => R::new(x0, p, t, q - p) };
                if dot || flat {
                    self.rect(s, c[i], if dot { [t / 2.0; 4] } else { [0.0; 4] });
                } else {
                    self.push(s, [0.0; 4]);
                    self.border(r, one, c, rad);
                    self.pop();
                }
            }
        }
    }
    fn edge(&mut self, r: R, c: Rgba) {
        if r.w > 0.0 && r.h > 0.0 {
            self.rect(r, c, [0.0; 4]);
        }
    }
    #[inline(never)]
    fn shadow(&mut self, r: R, rad: Rad, s: &Shadow, k: f32) {
        let (b, sp) = (s.blur * k, s.spread * k);
        if s.inset {
            let q = R::new(r.x + s.x * k + sp, r.y + s.y * k + sp, (r.w - 2.0 * sp).max(0.0), (r.h - 2.0 * sp).max(0.0));
            let all = q.w <= 0.0 || q.h <= 0.0;
            // Köşeler, kenarlığın içi gibi, içeri doğru küçülür
            let turn = rad.map(|v| if v < 0.0 { less(v, sp) } else { (v - sp).clamp(0.0, (q.w.min(q.h) / 2.0).max(0.0)) });
            let Some((x0, y0, x1, y1)) = self.bounds(&r) else { return };
            for y in y0..y1 {
                for x in x0..x1 {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let a = if all { 1.0 } else { (0.5 + sdf(&q, &turn, fx, fy) / (2.0 * b.max(0.5))).clamp(0.0, 1.0) };
                    if a > 0.0 {
                        let e = (0.5 - sdf(&r, &rad, fx, fy)).clamp(0.0, 1.0);
                        let c = (a * e * self.cover(x, y) as f32) as u32;
                        mix(&mut self.px[y * self.w + x], s.color, c);
                    }
                }
            }
            return;
        }
        let q = R::new(r.x + s.x * k - sp, r.y + s.y * k - sp, r.w + 2.0 * sp, r.h + 2.0 * sp);
        // Yayılan gölgenin köşesi de büyür; sivri köşe sivri kalır
        let turn = |v: f32| if sp <= 0.0 || v <= 0.0 { (v + sp).max(0.0).min(v) } else if v < sp { v + sp * (1.0 + (v / sp - 1.0).powi(3)) } else { v + sp };
        let own = rad;
        let soften = if s.under { 0.0 } else { b * 0.3 };
        let rad = rad.map(|v| if v < 0.0 { less(v, -sp - soften).max(-q.w / 2.0) } else { (turn(v) + soften).min(q.w.min(q.h) / 2.0) });
        let big = R::new(q.x - b, q.y - b, q.w + 2.0 * b, q.h + 2.0 * b);
        let round = deep(&r, &own) + 1.0;
        let Some((x0, y0, x1, y1)) = self.bounds(&big) else { return };
        // Köşelerden uzakta gölge yalnızca tek yönde değişir: her satırın ortası tek renk, ortadaki satırlar birbirinin aynıdır
        let m = b.max(0.5) + round + rad.iter().fold(0f32, |a, v| a.max(v.abs())) + 2.0;
        let plain = !s.under && own.iter().chain(&rad).all(|v| *v >= 0.0) && self.clip.last().is_none_or(|c| c.1.is_empty());
        let mid = |a: f32, l: f32, a2: f32, l2: f32| { let (p, q) = (a.max(a2) + m, (a + l).min(a2 + l2) - m); if p + 4.0 < q { (p.max(0.0).ceil() as usize, q.max(0.0).floor() as usize) } else { (0, 0) } };
        let (across, down) = if plain { (mid(q.x, q.w, r.x, r.w), mid(q.y, q.h, r.y, r.h)) } else { ((0, 0), (0, 0)) };
        let across = (across.0.clamp(x0, x1), across.1.clamp(x0, x1));
        let mut same: Option<Vec<u32>> = None;
        for y in y0..y1 {
            // Kutunun altı görünmez; bulanık zeminde (`under`) içi de boyanır
            let (i0, i1) = if s.under { (0, 0) } else { core(&r, round, &[0.0; 4], y) };
            let (i0, i1) = (i0.clamp(x0, x1), i1.clamp(x0, x1));
            let edge = if i0 < i1 { (x0..i0).chain(i1..x1) } else { (x0..x1).chain(0..0) };
            let copied = y >= down.0 && y < down.1;
            if let Some(l) = same.as_ref().filter(|_| copied) {
                for (x, k) in edge.zip(l) { mix(&mut self.px[y * self.w + x], s.color, *k) }
                continue;
            }
            let mut keep: Vec<u32> = vec![];
            let mut middle: Option<u32> = None;
            for x in edge {
                if x >= across.0 && x < across.1 { if let Some(k) = middle { mix(&mut self.px[y * self.w + x], s.color, k); if copied { keep.push(k) } continue } }
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let soft = |d: f32| { let t = (0.5 - d / (2.0 * b.max(0.5))).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
                let a = if s.under && rad[0].abs() < q.w.min(q.h) * 0.3 {
                    // Bulanık dikdörtgen iki yönde ayrı ayrı yumuşar
                    soft(q.x - fx) * soft(fx - q.x - q.w) * soft(q.y - fy) * soft(fy - q.y - q.h)
                } else if s.under { soft(sdf(&q, &rad, fx, fy)) } else {
                    // Saydam kutunun içinden gölgesi görünmez
                    soft(sdf(&q, &rad, fx, fy)) * (0.5 + sdf(&r, &own, fx, fy)).clamp(0.0, 1.0)
                };
                let k = (a * self.cover(x, y) as f32) as u32;
                mix(&mut self.px[y * self.w + x], s.color, k);
                if x >= across.0 && x < across.1 { middle = Some(k) }
                if copied { keep.push(k) }
            }
            if copied { same = Some(keep) }
        }
    }
    #[inline(never)]
    fn grad(&mut self, r: R, g: &Grad, rad: Rad, k: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(&r) else { return };
        // Geçişin yayıldığı alan: bütün kutu ya da dizilen parça. Yinelenmeyen parça tam piksele oturur, ince çizgi bulanmaz
        let (q, rep2) = match g.tile {
            Some(([x, y, w, h], rep)) => {
                let fit = |a: f32, l: f32, rep: bool| if rep { (a, l) } else { (a.round(), (a + l).round().max(a.round() + 1.0) - a.round()) };
                let ((x, w), (y, h)) = (fit(r.x + x * k, w * k, rep.0), fit(r.y + y * k, h * k, rep.1));
                (R::new(x, y, w.max(0.05), h.max(0.05)), Some(rep))
            }
            None => (r, None),
        };
        let env = Env { rem: 16.0, vw: 0.0, vh: 0.0, ch: 0.5 };
        let a = g.angle.to_radians();
        let (dx, dy) = (a.sin(), -a.cos());
        // Dairesel ve açısal geçişin ortası, alanın ortasına göre
        let mid = g.at.as_ref().map_or((0.0, 0.0), |at| { let p = |l: &Len, b: f32| l.px(16.0, Some(b / k), env).unwrap_or(b / k / 2.0) * k - b / 2.0; (p(&at.0, q.w), p(&at.1, q.h)) });
        let (rx, ry) = if g.radial {
            let ((l, r), (t, b)) = ((q.w / 2.0 + mid.0, q.w / 2.0 - mid.0), (q.h / 2.0 + mid.1, q.h / 2.0 - mid.1));
            let (l, r, t, b) = (l.abs(), r.abs(), t.abs(), b.abs());
            let far = matches!(g.reach, 0 | 3);
            let (sx, sy) = if far { (l.max(r), t.max(b)) } else { (l.min(r), t.min(b)) };
            let corner = g.reach % 2 == 0;
            let (x, y) = match (&g.wide, g.circle) {
                (Some(w), _) => (w.0.px(16.0, Some(q.w / k), env).unwrap_or(0.0) * k, w.1.px(16.0, Some(q.h / k), env).unwrap_or(0.0) * k),
                (_, true) => { let v = if corner { sx.hypot(sy) } else if far { sx.max(sy) } else { sx.min(sy) }; (v, v) }
                _ => { let f = if corner { std::f32::consts::SQRT_2 } else { 1.0 }; (sx * f, sy * f) }
            };
            (x.max(0.01), y.max(0.01))
        } else { (1.0, 1.0) };
        let len = if g.conic { 1.0 } else if g.radial { rx } else { (q.w * dx.abs() + q.h * dy.abs()).max(if rep2.is_some() { 0.01 } else { 1.0 }) };
        let n = g.stops.len();
        let mut at: Vec<Option<f32>> = g.stops.iter().map(|s| s.1.as_ref().and_then(|l| l.px(16.0, Some(len / k), Env { rem: 16.0, vw: 0.0, vh: 0.0, ch: 0.5 })).map(|v| v * k / len)).collect();
        at[0] = at[0].or(Some(0.0));
        at[n - 1] = at[n - 1].or(Some(1.0));
        let mut pos = vec![0f32; n];
        for i in 0..n {
            pos[i] = at[i].unwrap_or_else(|| {
                let l = (0..i).rev().find(|j| at[*j].is_some()).unwrap_or(0);
                let h = (i..n).find(|j| at[*j].is_some()).unwrap_or(n - 1);
                at[l].unwrap() + (at[h].unwrap() - at[l].unwrap()) * (i - l) as f32 / (h - l).max(1) as f32
            });
            if i > 0 {
                pos[i] = pos[i].max(pos[i - 1]);
            }
        }
        // Renkler önceden tabloya konur; piksel başına yalnızca konum hesaplanır
        const N: usize = 1024;
        let at = |t: f32| {
            let i = pos.iter().position(|p| *p > t).unwrap_or(n);
            if i == 0 { return g.stops[0].0 }
            if i == n { return g.stops[n - 1].0 }
            let f = (t - pos[i - 1]) / (pos[i] - pos[i - 1]).max(1e-5);
            let (a, b) = (g.stops[i - 1].0, g.stops[i].0);
            // Saydama geçişte rengin kararmaması için öteki ucun rengi kullanılır
            let (a, b) = (if a.3 == 0 { Rgba(b.0, b.1, b.2, 0) } else { a }, if b.3 == 0 { Rgba(a.0, a.1, a.2, 0) } else { b });
            let m = |p: u8, q: u8| (p as f32 + (q as f32 - p as f32) * f) as u8;
            Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), m(a.3, b.3))
        };
        // Yinelenen geçişte tablo tek bir döneme yayılır
        let (from, span) = (pos[0], pos[n - 1] - pos[0]);
        let rep = g.repeat && span > 1e-6;
        let fold = |t: f32| if rep { ((t - from) / span).rem_euclid(1.0) } else { t };
        let at = |t: f32| at(if rep { from + t * span } else { t });
        let lut: Vec<Rgba> = (0..=N).map(|i| at(i as f32 / N as f32)).collect();
        let plain = rad == [0.0; 4] && self.clip.last().is_none_or(|c| c.1.is_empty());
        let line = rep2.is_none() && !g.radial && !g.conic;
        let full = lut.iter().all(|c| c.3 == 255);
        let flat = plain && line && full;
        // Yuvarlak köşeli kutunun içinde köşe hesabı gerekmez
        let inner = (line && !rep && full && self.clip.last().is_none_or(|c| c.1.is_empty())).then(|| deep(&r, &rad) + 1.0);
        let solid: Vec<u32> = lut.iter().map(|c| (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32).collect();
        for y in y0..y1 {
            let mut fy = y as f32 + 0.5 - q.y;
            match rep2 { Some((_, true)) => fy = fy.rem_euclid(q.h), Some(_) if !(0.0..q.h).contains(&fy) => continue, _ => {} }
            fy -= q.h / 2.0;
            let row = fy * dy / len + 0.5;
            if !g.radial && !g.conic && dx.abs() < 1e-4 && plain && rep2.is_none() {
                // Dikey geçişte satır tek renktir
                let c = at(fold(row));
                let px = &mut self.px[y * self.w + x0..y * self.w + x1];
                if c.3 == 255 { px.fill((c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32) } else { px.iter_mut().for_each(|d| mix(d, c, 255)) }
                continue;
            }
            if let (true, false) = (flat, rep) {
                // Eğik ama saydamsız geçiş: karıştırma ve köşe hesabı gerekmez
                let (step, start) = (dx / len * N as f32, ((x0 as f32 + 0.5 - r.x - r.w / 2.0) * dx / len + row) * N as f32);
                for (i, d) in self.px[y * self.w + x0..y * self.w + x1].iter_mut().enumerate() { *d = solid[(start + i as f32 * step).clamp(0.0, N as f32) as usize] }
                continue;
            }
            let (i0, i1) = inner.map_or((0, 0), |m| core(&r, m, &[0.0; 4], y));
            let (i0, i1) = (i0.clamp(x0, x1), i1.clamp(x0, x1));
            if i0 < i1 {
                let (step, start) = (dx / len * N as f32, ((i0 as f32 + 0.5 - r.x - r.w / 2.0) * dx / len + row) * N as f32);
                for (i, d) in self.px[y * self.w + i0..y * self.w + i1].iter_mut().enumerate() { *d = solid[(start + i as f32 * step).clamp(0.0, N as f32) as usize] }
            }
            for x in if i0 < i1 { (x0..i0).chain(i1..x1) } else { (x0..x1).chain(0..0) } {
                let mut fx = x as f32 + 0.5 - q.x;
                match rep2 { Some((true, _)) => fx = fx.rem_euclid(q.w), Some(_) if !(0.0..q.w).contains(&fx) => continue, _ => {} }
                fx -= q.w / 2.0;
                let t = if g.conic { (((fx - mid.0).atan2(mid.1 - fy).to_degrees() - g.angle) / 360.0).rem_euclid(1.0) } else if g.radial { ((fx - mid.0) / rx).hypot((fy - mid.1) / ry) } else { fx * dx / len + row };
                let c = lut[(fold(t).clamp(0.0, 1.0) * N as f32) as usize];
                let k = if plain { 255 } else {
                    let e = if rad == [0.0; 4] { 1.0 } else { (0.5 - sdf(&r, &rad, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) };
                    (e * self.cover(x, y) as f32) as u32
                };
                mix(&mut self.px[y * self.w + x], c, k);
            }
        }
    }
    /// Canlı SVG: ekranın ilgili parçası alınır, üstüne çizilir ve geri konur
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn art(&mut self, a: &Art, r: R, vis: R, rad: Rad, op: f32, k: f32, sh: &mut Shaper) {
        let Some((x0, y0, x1, y1)) = self.bounds(&vis.and(&r)) else { return };
        let (w, h) = (x1 - x0, y1 - y0);
        let solid = op >= 0.999;
        let mut d = std::mem::take(&mut self.spare);
        d.clear();
        d.resize(w * h * 4, 0);
        if solid { for y in 0..h { for (o, p) in d[y * w * 4..(y + 1) * w * 4].chunks_exact_mut(4).zip(&self.px[(y0 + y) * self.w + x0..]) { o.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]) } } }
        let Some(mut pm) = tiny_skia::Pixmap::from_vec(d, tiny_skia::IntSize::from_wh(w as u32, h as u32).expect("boy")) else { return };
        // Sayfa ölçeğine ek olarak sığdırma: alan, çizimin kendi alanından farklı olabilir
        let (kx, ky) = if a.w > 0.0 && a.h > 0.0 { (r.w / a.w, r.h / a.h) } else { (k, k) };
        a.draw(&mut pm, tiny_skia::Transform::from_row(kx, 0.0, 0.0, ky, r.x - x0 as f32, r.y - y0 as f32), sh);
        let plain = rad == [0.0; 4] && self.clip.last().is_none_or(|c| c.1.is_empty());
        for y in 0..h {
            let row = &pm.data()[y * w * 4..(y + 1) * w * 4];
            let at = (y0 + y) * self.w + x0;
            if solid && plain { for (p, s) in self.px[at..at + w].iter_mut().zip(row.chunks_exact(4)) { *p = (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32 } continue }
            for (x, s) in row.chunks_exact(4).enumerate() {
                if s[3] == 0 { continue }
                let e = if rad == [0.0; 4] { 1.0 } else { (0.5 - sdf(&vis, &rad, (x0 + x) as f32 + 0.5, (y0 + y) as f32 + 0.5)).clamp(0.0, 1.0) };
                let k = (e * op * self.cover(x0 + x, y0 + y) as f32) as u32;
                // Tuval önçarpımlı renk tutar
                let f = |v: u8| (v as u32 * 255 / s[3] as u32).min(255) as u8;
                mix(&mut self.px[at + x], Rgba(f(s[0]), f(s[1]), f(s[2]), s[3]), k);
            }
        }
        self.spare = pm.take();
    }
    #[inline(never)]
    fn image(&mut self, r: R, key: &Arc<str>, vis: R, rad: Rad, op: f32, pics: &Pics) {
        let (w, h) = pixels(&r);
        let Some((x0, y0, x1, y1)) = self.bounds(&vis.and(&r)) else { return };
        if let Some(f) = pics.films.get(key).and_then(|f| f.shot(w, h)) { return self.film(r, &f.px, w as usize, vis, rad, op) }
        let Some(img) = pics.shots.get(&(key.clone(), w, h)) else { return };
        let (ox, oy) = (r.x.round() as i64, r.y.round() as i64);
        let (x0, x1) = ((x0 as i64).max(ox), (x1 as i64).min(ox + w.min(img.wide() as u32) as i64));
        if x0 >= x1 { return }
        let plain = rad == [0.0; 4] && op > 0.996 && self.clip.last().is_none_or(|c| c.1.is_empty());
            let mut b = vec![];
        for y in y0..y1 {
            let Some(sy) = usize::try_from(y as i64 - oy).ok().filter(|s| *s < h as usize) else { continue };
            let (s0, s1, at) = ((x0 - ox) as usize, (x1 - ox) as usize, y * self.w + x0 as usize);
            if plain { img.lay(sy, s0, s1, &mut self.px[at..at + s1 - s0]); continue }
            let Some(row) = img.line(sy, s0, s1, &mut b) else { continue };
            for (i, c) in row.iter().enumerate().filter(|c| c.1[3] != 0) {
                let x = x0 as usize + i;
                let e = if rad == [0.0; 4] { 1.0 } else { (0.5 - sdf(&vis, &rad, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) };
                let k = (e * op * self.cover(x, y) as f32) as u32;
                let c = if k >= 255 { *c } else { c.map(|v| ((v as u32 * k + 127) / 255) as u8) };
                let d = &mut self.px[at + i];
                *d = shot::over(*d, c);
            }
        }
    }
    /// Videonun karesi: saydam noktası yoktur, düz yerlerde olduğu gibi kopyalanır
    #[inline(never)]
    fn film(&mut self, r: R, px: &[u32], w: usize, vis: R, rad: Rad, op: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(&vis.and(&r)) else { return };
        let (ox, oy) = (r.x.round() as i64, r.y.round() as i64);
        let (x0, x1) = ((x0 as i64).max(ox), (x1 as i64).min(ox + w as i64));
        if x0 >= x1 { return }
        let plain = rad == [0.0; 4] && op > 0.996 && self.clip.last().is_none_or(|c| c.1.is_empty());
        for y in y0..y1 {
            let Some(row) = usize::try_from(y as i64 - oy).ok().and_then(|j| px.get(j * w..(j + 1) * w)) else { continue };
            let s = &row[(x0 - ox) as usize..(x1 - ox) as usize];
            let at = y * self.w + x0 as usize;
            if plain { self.px[at..at + s.len()].copy_from_slice(s); continue }
            for (i, c) in s.iter().enumerate() {
                let x = x0 as usize + i;
                let e = if rad == [0.0; 4] { 1.0 } else { (0.5 - sdf(&vis, &rad, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) };
                let k = (e * op * self.cover(x, y) as f32) as u32;
                mix(&mut self.px[at + i], Rgba((c >> 16) as u8, (c >> 8) as u8, *c as u8, 255), k);
            }
        }
    }
    /// Videonun sol üst köşesinde istatistik panosu; sığmadığı küçük videoda görünmez
    #[inline(never)]
    fn meter(&mut self, r: &R, l: &[String], k: f32, sh: &mut Shaper) {
        let (px, step, pad) = (12.0 * k, 17.0 * k, 8.0 * k);
        let f = sh.pick(&"sans-serif".into(), 400, false);
        let w = l.iter().map(|t| sh.width(f, px, 0.0, t)).fold(0f32, f32::max) + 2.0 * pad;
        let q = R::new(r.x + pad, r.y + pad, w, l.len() as f32 * step + 2.0 * pad);
        if q.w + 2.0 * pad > r.w || q.h + 2.0 * pad > r.h { return }
        self.rect(q, Rgba(0, 0, 0, 170), [6.0 * k; 4]);
        for (i, t) in l.iter().enumerate() { self.text(sh, q.x + pad, q.y + pad + step * (i as f32 + 0.75), t, f, px, 0.0, Rgba(255, 255, 255, 255)) }
    }
    /// Tuvalle aynı boydaki `src`nin bir yerini olduğu gibi kopyalar
    pub fn blit(&mut self, src: &[u32], r: &R) {
        let q = R::new(r.x.round(), r.y.round(), (r.x + r.w).round() - r.x.round(), (r.y + r.h).round() - r.y.round());
        let Some((x0, y0, x1, y1)) = self.bounds(&q).filter(|_| src.len() == self.px.len()) else { return };
        for y in y0..y1 { let i = y * self.w; self.px[i + x0..i + x1].copy_from_slice(&src[i + x0..i + x1]) }
    }
    /// `at` (sol, üst, en, boy) yerindeki görüntüyü `to`ya alır; `all` değilse yalnızca kırpma alanının içini. Değişen varsa true
    pub fn lift(&self, to: &mut [u32], at: (usize, usize, usize, usize), all: bool) -> bool {
        let r = R::new(at.0 as f32, at.1 as f32, at.2 as f32, at.3 as f32);
        let Some((x0, y0, x1, y1)) = (if all { Some((at.0, at.1, (at.0 + at.2).min(self.w), (at.1 + at.3).min(self.h))) } else { self.bounds(&r) }) else { return false };
        let mut moved = false;
        for y in y0..y1 {
            let (i, j) = (y * self.w, (y - at.1) * at.2);
            let (from, to) = (&self.px[i + x0..i + x1], &mut to[j + x0 - at.0..j + x1 - at.0]);
            if from != to { to.copy_from_slice(from); moved = true }
        }
        moved
    }
    /// Eni `w` olan ve sol üst köşesi `o`da duran görüntüyü `r`nin içine, köşelerini yuvarlatarak koyar
    pub fn paste(&mut self, src: &[u32], w: usize, o: (usize, usize), r: &R, rad: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(r) else { return };
        let corner = |a: usize, from: f32, to: f32| (a as f32) < from + rad + 1.0 || a as f32 + 1.0 > to - rad - 1.0;
        for y in y0..y1 {
            let (i, j) = (y * self.w, (y - o.1) * w);
            let Some(s) = src.get(j + x0 - o.0..j + x1 - o.0) else { return };
            if !corner(y, r.y, r.y + r.h) { self.px[i + x0..i + x1].copy_from_slice(s); continue }
            for (x, s) in (x0..x1).zip(s) {
                let a = if corner(x, r.x, r.x + r.w) { (0.5 - sdf(r, &[rad; 4], x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) } else { 1.0 };
                if a > 0.0 { mix(&mut self.px[i + x], Rgba((s >> 16) as u8, (s >> 8) as u8, *s as u8, 255), (a * 255.0) as u32) }
            }
        }
    }
    /// Kutunun iç kenarında ince ışık: sol üstte ve sağ altta parlak. `t`: kalınlık, `a`: gücü
    pub fn rim(&mut self, r: &R, rad: f32, t: f32, a: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(r) else { return };
        let deep = rad.max(t) + 1.0;
        for y in y0..y1 {
            let side = (y as f32) < r.y + deep || y as f32 + 1.0 > r.y + r.h - deep;
            let mut x = x0;
            while x < x1 {
                // Kenardan uzak iç bölüm atlanır
                if !side && x as f32 > r.x + t + 1.0 { let to = (r.x + r.w - t - 2.0) as usize; if to > x { x = to.min(x1); continue } }
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = -sdf(r, &[rad; 4], fx, fy);
                if d > -0.5 && d < t + 0.5 {
                    let (dx, dy) = (fx - r.x - r.w / 2.0, fy - r.y - r.h / 2.0);
                    let (qx, qy) = (dx.abs() - r.w / 2.0 + rad, dy.abs() - r.h / 2.0 + rad);
                    let (nx, ny) = if qx > 0.0 && qy > 0.0 { let l = qx.hypot(qy).max(1e-3); (qx / l, qy / l) } else if qx > qy { (1.0, 0.0) } else { (0.0, 1.0) };
                    let face = (nx * dx.signum() * -0.55 + ny * dy.signum() * -0.83).abs();
                    let k = (d + 0.5).min(1.0) * (t + 0.5 - d).min(1.0) * a * (0.12 + 0.5 * face * face);
                    mix(&mut self.px[y * self.w + x], Rgba(255, 255, 255, 255), (k.clamp(0.0, 1.0) * 255.0) as u32);
                }
                x += 1;
            }
        }
    }
    pub fn stamp(&mut self, p: &[[u8; 4]], w: usize, x: i64, y: i64) {
        // Simge de kırpma alanının dışına taşmaz
        let Some((x0, y0, x1, y1)) = self.bounds(&R::new(x as f32, y as f32, w as f32, p.len().div_ceil(w.max(1)) as f32)) else { return };
        for (i, c) in p.iter().enumerate() {
            let (a, b) = (x + (i % w) as i64, y + (i / w) as i64);
            if a >= x0 as i64 && b >= y0 as i64 && a < x1 as i64 && b < y1 as i64 {
                mix(&mut self.px[b as usize * self.w + a as usize], Rgba(c[0], c[1], c[2], c[3]), 255);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, sh: &mut Shaper, x: f32, base: f32, t: &str, face: u16, px: f32, spacing: f32, c: Rgba) {
        if px < 1.0 || c.3 == 0 {
            return;
        }
        let clip = self.clip.last().map_or(R::new(0.0, 0.0, self.w as f32, self.h as f32), |c| c.0);
        if base + px < clip.y || base - px * 1.5 > clip.y + clip.h {
            return;
        }
        let (cx0, cy0, cx1, cy1) = (clip.x.floor().max(0.0) as i64, clip.y.floor().max(0.0) as i64, ((clip.x + clip.w).ceil() as i64).min(self.w as i64), ((clip.y + clip.h).ceil() as i64).min(self.h as i64));
        let by = base.round() as i64;
        let round = self.clip.last().is_some_and(|c| !c.1.is_empty());
        let (mut x, mut last) = (x, None);
        for ch in t.chars() {
            let g = sh.glyph(face, ch);
            x += sh.near(last.replace(g), g) * px;
            if g.id != 0 && ch != ' ' && x < cx1 as f32 + px && x > cx0 as f32 - px * 3.0 {
                let q = (x * 4.0).round() as i64;
                let b = sh.bitmap(g, px, q.rem_euclid(4) as u8);
                let gx = q.div_euclid(4) + b.x as i64;
                let gy = by + b.y as i64;
                // Kırpma sınırı satır satır değil, harf başına bir kez hesaplanır
                let (r0, r1) = ((cy0 - gy).max(0), (cy1 - gy).min(b.h as i64));
                let (k0, k1) = ((cx0 - gx).max(0), (cx1 - gx).min(b.w as i64));
                if r0 < r1 && k0 < k1 {
                    for row in r0..r1 {
                        let y = (gy + row) as usize;
                        let from = (row * b.w as i64 + k0) as usize;
                        let at = y * self.w + (gx + k0) as usize;
                        let n = (k1 - k0) as usize;
                        if round {
                            for (i, a) in b.a[from..from + n].iter().enumerate() {
                                let k = *a as u32 * self.cover((gx + k0) as usize + i, y) / 255;
                                mix(&mut self.px[at + i], b.ink(from + i, c), k);
                            }
                        } else {
                            for (i, (d, a)) in self.px[at..at + n].iter_mut().zip(&b.a[from..from + n]).enumerate() {
                                if *a > 0 {
                                    mix(d, b.ink(from + i, c), *a as u32);
                                }
                            }
                        }
                    }
                }
            }
            x += g.adv * px + spacing;
        }
    }

    /// Bulanık yazı: harfler ayrı bir maskeye çizilir, maske yumuşatılıp renkle basılır
    #[allow(clippy::too_many_arguments)]
    fn glow(&mut self, sh: &mut Shaper, x: f32, base: f32, t: &str, face: u16, px: f32, spacing: f32, c: Rgba, blur: f32) {
        if px < 1.0 || c.3 == 0 {
            return;
        }
        if blur < 0.5 {
            return self.text(sh, x, base, t, face, px, spacing, c);
        }
        let r = ((blur * 0.47).round() as usize).clamp(1, 200);
        let pad = (3 * r + 1) as f32;
        let clip = self.clip.last().map_or(R::new(0.0, 0.0, self.w as f32, self.h as f32), |c| c.0);
        if base + px + pad < clip.y || base - px * 1.5 - pad > clip.y + clip.h {
            return;
        }
        let wide = sh.width(face, px, spacing, t);
        let area = R::new(x - pad, base - px * 1.5 - pad, wide + px + 2.0 * pad, px * 2.5 + 2.0 * pad).and(&R::new(clip.x - pad, clip.y - pad, clip.w + 2.0 * pad, clip.h + 2.0 * pad));
        if area.w.is_nan() || area.h.is_nan() || area.w < 1.0 || area.h < 1.0 {
            return;
        }
        let Some((x0, y0, x1, y1)) = self.bounds(&area) else { return };
        let (ax, ay) = (area.x.floor(), area.y.floor());
        let (w, h) = (area.w.ceil() as usize + 1, area.h.ceil() as usize + 1);
        let mut m = Canvas::new(w, h);
        m.text(sh, x - ax, base - ay, t, face, px, spacing, Rgba(0, 0, 0, 255));
        let mut a: Vec<u8> = m.px.iter().map(|p| (255 - (p & 255)) as u8).collect();
        soften(&mut a, w, h, r);
        for y in y0..y1 {
            for x in x0..x1 {
                let (u, v) = ((x as i64 - ax as i64) as usize, (y as i64 - ay as i64) as usize);
                if u >= w || v >= h || a[v * w + u] == 0 {
                    continue;
                }
                let k = a[v * w + u] as u32 * self.cover(x, y) / 255;
                mix(&mut self.px[y * self.w + x], c, k);
            }
        }
    }

    /// `k`: ekran ölçeği, (dx, dy): sayfanın ekrandaki konumu (piksel)
    pub fn draw(&mut self, items: &[It], sh: &mut Shaper, pics: &Pics, k: f32, dx: f32, dy: f32) {
        let depth = self.clip.len();
        let (mut dx, mut dy) = (dx, dy);
        // İç içe kaydırma ve yapışma: (dx, dy, görünen üst, alt, kapanınca çubuğu çizilecek alan)
        type Frame = (f32, f32, f32, f32, Option<(Arc<Area>, (f32, f32))>);
        let mut frames: Vec<Frame> = vec![];
        let c = self.clip.last().map_or(R::new(0.0, 0.0, self.w as f32, self.h as f32), |c| c.0);
        let (top, bottom) = (c.y, c.y + c.h);
        let seen = |r: &R| r.y < bottom && r.y + r.h > top && r.x < c.x + c.w && r.x + r.w > c.x;
        let (mut lo, mut hi) = self.span.take().unwrap_or((top, bottom));
        let mut skip = 0;
        for (at, i) in items.iter().enumerate() {
            if at < skip { continue }
            let m = |r: &R| R::new(r.x * k + dx, r.y * k + dy, r.w * k, r.h * k);
            match i {
                It::Rect(r, c, rad) => { let r = m(r); if seen(&r) { self.rect(r, *c, rad.map(|v| v * k)) } }
                It::Grad(r, g, rad) => { let r = m(r); if seen(&r) { self.grad(r, g, rad.map(|v| v * k), k) } }
                It::Border(r, w, c, rad) => { let r = m(r); if seen(&r) { self.border(r, w.map(|v| v * k), *c, rad.map(|v| v * k)) } }
                It::Dash(r, w, c, kd, rad) => { let r = m(r); if seen(&r) { self.dashed(r, w.map(|v| v * k), *c, *kd, rad.map(|v| v * k)) } }
                It::Shadow(r, rad, s) => self.shadow(m(r), rad.map(|v| v * k), s, k),
                It::Img(r, key, vis, rad, op) => {
                    let r = m(r);
                    if !seen(&r) { continue }
                    if let Some(p) = pics.frames.get(key) { self.nested(key, p, r, m(vis), rad.map(|v| v * k), k, sh); continue }
                    match pics.arts.get(key) { Some(a) => self.art(a, r, m(vis), rad.map(|v| v * k), *op, k, sh), None => self.image(r, key, m(vis), rad.map(|v| v * k), *op, pics) }
                    if key.starts_with(FILM) && crate::film::WISH.stats.load(std::sync::atomic::Ordering::Relaxed) { if let Some(f) = pics.films.get(key) { self.meter(&r, &crate::film::board(&f.meter()), k, sh) } }
                }
                It::Text { x, base, text, face, size, spacing, c, .. } => self.text(sh, x * k + dx, base * k + dy, text, *face, size * k, spacing * k, *c),
                It::Glow { x, base, text, face, size, spacing, c, blur } => self.glow(sh, x * k + dx, base * k + dy, text, *face, size * k, spacing * k, *c, blur * k),
                It::Clip(r, rad) => { frames.push((dx, dy, lo, hi, None)); self.push(m(r), rad.map(|v| v * k)) }
                It::Unclip => if self.clip.len() > depth {
                    let f = frames.pop();
                    if let Some((x, y, a, b, bar)) = f {
                        (dx, dy, lo, hi) = (x, y, a, b);
                        if let Some((a, at)) = bar { for r in thumbs(&a, at).into_iter().flatten() { self.rect(R::new(r.x * k + dx, r.y * k + dy, r.w * k, r.h * k), Rgba(130, 130, 150, 150), [2.0 * k; 4]) } }
                    }
                    self.pop();
                },
                It::Roll(a) => {
                    let r = m(&a.r);
                    let at = self.rolls.get(&a.node).copied().unwrap_or(a.at);
                    (dx, dy, lo, hi) = ((dx + (a.at.0 - at.0) * k).round(), (dy + (a.at.1 - at.1) * k).round(), r.y, r.y + r.h);
                    if let Some(f) = frames.last_mut().filter(|_| !a.bare) { f.4 = Some((a.clone(), at)) }
                }
                It::Stick(s) => { frames.push((dx, dy, lo, hi, None)); dy += s.shift(s.y * k + dy, k, lo, hi).round() }
                It::Unstick => if let Some(f) = frames.pop() { (dx, dy, lo, hi) = (f.0, f.1, f.2, f.3) },
                It::Warp(r, w, p) => {
                    let mut deep = 0;
                    let n = items[at..].iter().position(|i| { match i { It::Warp(..) => deep += 1, It::Unwarp => deep -= 1, _ => {} } deep == 0 }).unwrap_or(items.len() - at);
                    skip = at + n + 1;
                    let r = m(r);
                    if seen(&r) { self.warp(&items[at + 1..at + n], r, &Turn { m: *w, at: (p.0 * k + dx, p.1 * k + dy) }, sh, pics, k, dx, dy) }
                }
                It::Group(r, g) => {
                    let mut deep = 0;
                    let n = items[at..].iter().position(|i| { match i { It::Group(..) => deep += 1, It::Ungroup => deep -= 1, _ => {} } deep == 0 }).unwrap_or(items.len() - at);
                    skip = at + n + 1;
                    let (far, up) = g.drops.iter().fold((0f32, 0f32), |a, s| (a.0.max((s.x.abs() + s.blur) * k), a.1.max((s.y.abs() + s.blur) * k)));
                    let r = m(r);
                    let r = R::new(r.x - far, r.y - up, r.w + 2.0 * far, r.h + 2.0 * up);
                    if seen(&r) { self.group(&items[at + 1..at + n], r, g, m(&g.at), (far, up), sh, pics, k, dx, dy) }
                }
                It::Frost(r, rad, b) => { let r = m(r); if seen(&r) { self.frost(r, rad.map(|v| v * k), b * k) } }
                It::Unwarp | It::Masked | It::Ungroup => {}
            }
        }
        self.clip.truncate(depth);
    }
    /// Çokgenin bir bölgedeki örtmesi: dörder alt satırla, yatayda tam payla
    fn poly(p: &[(f32, f32)], x0: usize, y0: usize, w: usize, h: usize) -> Vec<u8> {
        let mut o = vec![0u8; w * h];
        let mut row = vec![0f32; w];
        let mut cuts: Vec<(f32, i32)> = vec![];
        for y in 0..h {
            row.fill(0.0);
            for s in 0..4 {
                let fy = (y0 + y) as f32 + 0.125 + s as f32 * 0.25;
                cuts.clear();
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    if (a.1 <= fy) != (b.1 <= fy) { cuts.push((a.0 + (fy - a.1) * (b.0 - a.0) / (b.1 - a.1) - x0 as f32, if a.1 < b.1 { 1 } else { -1 })) }
                }
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (mut wind, mut from) = (0, 0f32);
                for c in &cuts {
                    if wind == 0 { from = c.0 }
                    wind += c.1;
                    if wind != 0 { continue }
                    let (a, b) = (from.clamp(0.0, w as f32), c.0.clamp(0.0, w as f32));
                    for x in a as usize..(b.ceil() as usize).min(w) { row[x] += (b.min(x as f32 + 1.0) - a.max(x as f32)).max(0.0) }
                }
            }
            for x in 0..w { o[y * w + x] = (row[x] * 63.75).min(255.0) as u8 }
        }
        o
    }
    /// Bir bölümü ayrı yere çizer: (saydamlıkla çarpılmış renk, saydamlık)
    #[allow(clippy::too_many_arguments)]
    fn apart(&self, items: &[It], (x0, y0, w, h): (usize, usize, usize, usize), sh: &mut Shaper, pics: &Pics, k: f32, dx: f32, dy: f32) -> (Vec<u32>, Vec<u8>) {
        let mut on = |c: u32| { let mut b = Canvas::new(w, h); b.px.fill(c); b.rolls = self.rolls.clone(); b.deep = self.deep + 1; b.draw(items, sh, pics, k, dx - x0 as f32, dy - y0 as f32); b.px };
        let (dark, light) = (on(0), on(0xffffff));
        let a = dark.iter().zip(&light).map(|(d, l)| 255 - ((l >> 8 & 255) as i32 - (d >> 8 & 255) as i32).clamp(0, 255) as u8).collect();
        (dark, a)
    }
    #[allow(clippy::too_many_arguments)]
    fn group(&mut self, items: &[It], r: R, g: &Group, at: R, (far, up): (f32, f32), sh: &mut Shaper, pics: &Pics, k: f32, dx: f32, dy: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(&r) else { return };
        // Görünen yerin dışında kalan parçanın gölgesi görünen yere düşebilir
        let (far, up) = (far.ceil() as usize, up.ceil() as usize);
        let (bx, by) = (x0.saturating_sub(far).max(r.x.max(0.0) as usize), y0.saturating_sub(up).max(r.y.max(0.0) as usize));
        let (w, h) = (((x1 + far).min((r.x + r.w).ceil() as usize)).max(x1) - bx, ((y1 + up).min((r.y + r.h).ceil() as usize)).max(y1) - by);
        // Her kat iki kez çizilir: iç içe çok kat, sıradan çizilir
        if w * h > 12_000_000 || self.deep > 4 { return self.draw(items, sh, pics, k, dx, dy) }
        let area = (bx, by, w, h);
        let mut deep = 0;
        let cut = if g.masked { items.iter().position(|i| { match i { It::Group(..) => deep += 1, It::Ungroup => deep -= 1, _ => {} } deep == 0 && *i == It::Masked }) } else { None };
        let (mut c, mut a) = self.apart(&items[cut.map_or(0, |i| i + 1)..], area, sh, pics, k, dx, dy);
        // Gölge, parçanın kendi biçiminin arkasına düşer
        for s in &g.drops {
            let mut b = vec![0u8; w * h];
            let (sx, sy) = ((s.x * k).round() as i64, (s.y * k).round() as i64);
            for y in 0..h {
                let q = y as i64 - sy;
                if q < 0 || q >= h as i64 { continue }
                for x in 0..w { let p = x as i64 - sx; if p >= 0 && p < w as i64 { b[y * w + x] = a[q as usize * w + p as usize] } }
            }
            let n = (s.blur * k * 0.94).round() as usize;
            if n > 0 { soften(&mut b, w, h, n) }
            for i in 0..w * h {
                let left = (255 - a[i] as u32) * b[i] as u32 * s.color.3 as u32 / 65025;
                if left == 0 { continue }
                let add = |sh: u32, v: u8| ((c[i] >> sh & 255) + (v as u32 * left + 127) / 255).min(255) << sh;
                c[i] = add(16, s.color.0) | add(8, s.color.1) | add(0, s.color.2);
                a[i] = (a[i] as u32 + left).min(255) as u8;
            }
        }
        let shape = (!g.path.is_empty()).then(|| Self::poly(&g.path.iter().map(|p| (at.x + p.0 * at.w, at.y + p.1 * at.h)).collect::<Vec<_>>(), bx, by, w, h));
        // Maske beyazla siyah zemine çizilir: parlaklığı payıdır
        let veil = cut.map(|i| { let mut b = Canvas::new(w, h); b.px.fill(0); b.deep = self.deep + 1; b.draw(&items[..i], sh, pics, k, dx - bx as f32, dy - by as f32); b.px });
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y - by) * w + x - bx;
                if a[i] == 0 { continue }
                let mut part = self.cover(x, y) as f32 / 255.0;
                if let Some(s) = &shape { part *= s[i] as f32 / 255.0 }
                if let Some(v) = &veil { part *= (v[i] >> 8 & 255) as f32 / 255.0 }
                if part <= 0.0 { continue }
                let d = &mut self.px[y * self.w + x];
                let own = a[i] as f32 / 255.0;
                let keep = 1.0 - own * part;
                let of = |v: u32| [16, 8, 0].map(|s| (v >> s & 255) as f32);
                let (under, mut top) = (of(*d), of(c[i]));
                if g.blend > 0 {
                    let m = blend(g.blend, under.map(|v| v / 255.0), top.map(|v| (v / 255.0 / own).min(1.0)));
                    top = m.map(|v| v * 255.0 * own);
                }
                *d = [16, 8, 0].into_iter().enumerate().fold(0, |o, (j, s)| o | ((top[j] * part + under[j] * keep + 0.5).clamp(0.0, 255.0) as u32) << s);
            }
        }
    }
    /// Kutunun arkasındaki görüntüyü yerinde bulanıklaştırır
    fn frost(&mut self, r: R, rad: Rad, blur: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(&r) else { return };
        let (w, h, n) = (x1 - x0, y1 - y0, (blur * 0.94).round() as usize);
        if n == 0 || w * h > 12_000_000 { return }
        // Geniş bulanıklık küçültülmüş görüntüde yapılır: hızlı ve az bellekle
        let z = (n / 3).clamp(1, 6);
        let (sw, sh) = (w.div_ceil(z), h.div_ceil(z));
        let mut p = [vec![0u8; sw * sh], vec![0u8; sw * sh], vec![0u8; sw * sh]];
        for y in 0..sh {
            for x in 0..sw {
                let (mut c, mut k) = ([0u32; 3], 0);
                for v in y * z..((y + 1) * z).min(h) { for u in x * z..((x + 1) * z).min(w) { let q = self.px[(y0 + v) * self.w + x0 + u]; for (i, s) in [16, 8, 0].into_iter().enumerate() { c[i] += q >> s & 255 } k += 1 } }
                for i in 0..3 { p[i][y * sw + x] = (c[i] / k.max(1)) as u8 }
            }
        }
        // Kenarların dışı, kenardaki renkle dolu sayılır
        let n = (n / z).max(1);
        let (bw, bh) = (sw + 2 * n, sh + 2 * n);
        for c in &mut p {
            let mut b = vec![0u8; bw * bh];
            for y in 0..bh { for x in 0..bw { b[y * bw + x] = c[y.saturating_sub(n).min(sh - 1) * sw + x.saturating_sub(n).min(sw - 1)] } }
            smooth(&mut b, bw, bh, n);
            for y in 0..sh { for x in 0..sw { c[y * sw + x] = b[(y + n) * bw + x + n] } }
        }
        for y in 0..h {
            for x in 0..w {
                let a = (0.5 - sdf(&r, &rad, (x0 + x) as f32 + 0.5, (y0 + y) as f32 + 0.5)).clamp(0.0, 1.0) * self.cover(x0 + x, y0 + y) as f32 / 255.0;
                if a <= 0.0 { continue }
                let (fx, fy) = (((x as f32 + 0.5) / z as f32 - 0.5).max(0.0), ((y as f32 + 0.5) / z as f32 - 0.5).max(0.0));
                let (ix, iy) = ((fx as usize).min(sw - 1), (fy as usize).min(sh - 1));
                let (jx, jy, fx, fy) = ((ix + 1).min(sw - 1), (iy + 1).min(sh - 1), fx - ix as f32, fy - iy as f32);
                let d = &mut self.px[(y0 + y) * self.w + x0 + x];
                *d = [16, 8, 0].into_iter().enumerate().fold(0, |o, (i, s)| {
                    let g = |x: usize, y: usize| p[i][y * sw + x] as f32;
                    let v = (g(ix, iy) * (1.0 - fx) + g(jx, iy) * fx) * (1.0 - fy) + (g(ix, jy) * (1.0 - fx) + g(jx, jy) * fx) * fy;
                    o | ((v * a + (*d >> s & 255) as f32 * (1.0 - a) + 0.5) as u32) << s
                });
            }
        }
    }
    /// Döndürülen parça ayrı bir yere çizilir, sonra nokta nokta yerine taşınır. Beyaz ve siyah zemindeki farkı saydamlığını verir
    #[allow(clippy::too_many_arguments)]
    fn warp(&mut self, items: &[It], r: R, t: &Turn, sh: &mut Shaper, pics: &Pics, k: f32, dx: f32, dy: f32) {
        let Some((x0, y0, x1, y1)) = self.bounds(&R::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0)) else { return };
        let det = t.m[0] * t.m[3] - t.m[1] * t.m[2];
        if !det.is_finite() || det.abs() < 1e-6 { return }
        let back = t.back();
        let from = back.r(R::new(x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32));
        let all = reach(items);
        let from = from.and(&R::new(all.x * k + dx - 1.0, all.y * k + dy - 1.0, all.w * k + 2.0, all.h * k + 2.0));
        let (ax, ay) = (from.x.floor(), from.y.floor());
        // Büyüyerek dönen parça büyük çizilir, kenarları bulanmaz
        // Resimler yalnızca kendi boylarında hazır durur
        let fixed = items.iter().any(|i| matches!(i, It::Img(_, key, ..) if !pics.arts.contains_key(key)));
        let z = if fixed || (det.abs() - 1.0).abs() < 0.02 { 1.0 } else { det.abs().sqrt().clamp(0.5, 3.0).min(2400.0 / from.w.max(from.h).max(1.0)) };
        let (w, h) = (((from.x + from.w - ax) * z).ceil() as usize + 2, ((from.y + from.h - ay) * z).ceil() as usize + 2);
        if from.w <= 0.0 || from.h <= 0.0 || w * h > 6_000_000 || self.deep > 5 { return }
        let mut on = |c: u32| { let mut b = Canvas::new(w, h); b.px.fill(c); b.rolls = self.rolls.clone(); b.deep = self.deep + 1; b.draw(items, sh, pics, k * z, (dx - ax) * z, (dy - ay) * z); b.px };
        let (dark, light) = (on(0), on(0xffffff));
        for y in y0..y1 {
            for x in x0..x1 {
                let (u, v) = back.p(x as f32 + 0.5, y as f32 + 0.5);
                let (u, v) = ((u - ax) * z - 0.5, (v - ay) * z - 0.5);
                if u <= -1.0 || v <= -1.0 || u >= w as f32 || v >= h as f32 { continue }
                let (iu, iv) = (u.floor(), v.floor());
                let (fu, fv) = (u - iu, v - iv);
                // Renk, saydamlıkla çarpılmış durumdadır
                let (mut c, mut a) = ([0f32; 3], 0f32);
                for (i, j, f) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                    let (p, q) = (iu as i64 + i, iv as i64 + j);
                    if f <= 0.0 || p < 0 || q < 0 || p >= w as i64 || q >= h as i64 { continue }
                    let n = q as usize * w + p as usize;
                    let (d, l) = (dark[n], light[n]);
                    a += f * (255 - ((l >> 8 & 255) as i32 - (d >> 8 & 255) as i32).clamp(0, 255)) as f32;
                    for (i, s) in [16, 8, 0].into_iter().enumerate() { c[i] += f * (d >> s & 255) as f32 }
                }
                if a < 0.5 { continue }
                let part = self.cover(x, y) as f32 / 255.0;
                let d = &mut self.px[y * self.w + x];
                let keep = 1.0 - a * part / 255.0;
                *d = [16, 8, 0].into_iter().enumerate().fold(0, |o, (i, s)| o | ((c[i] * part + (*d >> s & 255) as f32 * keep + 0.5).clamp(0.0, 255.0) as u32) << s);
            }
        }
    }
    /// İçteki sayfayı yerine çizer
    fn nested(&mut self, key: &str, pane: &std::sync::Mutex<crate::cerceve::Pane>, r: R, vis: R, rad: Rad, k: f32, sh: &mut Shaper) {
        let p = crate::cerceve::hold(pane);
        let (Some(s), Some(n)) = (&p.scene, key[FRAME.len()..].parse::<Id>().ok()) else { return };
        let at = self.rolls.get(&n).copied().unwrap_or(p.at);
        let own: HashMap<_, _> = p.ids.iter().filter_map(|(i, v)| self.rolls.get(v).map(|a| (*i, *a))).collect();
        let rolls = std::mem::replace(&mut self.rolls, own);
        self.push(vis, rad);
        if s.back.3 > 0 { self.rect(r, s.back, [0.0; 4]) }
        let span = Some((r.y, r.y + r.h));
        self.span = span;
        self.draw(&s.list.items, sh, &s.pics, k, (r.x - at.0 * k).round(), (r.y - at.1 * k).round());
        self.span = span;
        self.draw(&s.list.fixed, sh, &s.pics, k, r.x.round(), r.y.round());
        let max = ((s.w - r.w / k).max(0.0), (s.h - r.h / k).max(0.0));
        let a = Area { node: n, r: R::new(0.0, 0.0, r.w / k, r.h / k), vis, fixed: false, at, max, user: (true, max.1 > 1.0), bare: false, seq: 0 };
        for t in thumbs(&a, at).into_iter().flatten() { self.rect(R::new(r.x + t.x * k, r.y + t.y * k, t.w * k, t.h * k), Rgba(130, 130, 150, 150), [2.0 * k; 4]) }
        self.pop();
        self.rolls = rolls;
    }
}

/// Ayrı çizilen parçanın gölgeleriyle birlikte kapladığı yer
fn spread(r: &R, g: &Group) -> R {
    let (x, y) = g.drops.iter().fold((0f32, 0f32), |a, s| (a.0.max(s.x.abs() + s.blur + 1.0), a.1.max(s.y.abs() + s.blur + 1.0)));
    R::new(r.x - x, r.y - y, r.w + 2.0 * x, r.h + 2.0 * y)
}
/// Bir öğenin boyadığı yer; içindekileri etkileyen öğeler (`Clip`, `Stick`…) için None
fn inked(i: &It) -> Option<R> {
    let grow = |r: &R, d: f32| R::new(r.x - d, r.y - d, r.w + 2.0 * d, r.h + 2.0 * d);
    Some(match i {
        It::Rect(r, ..) | It::Grad(r, ..) | It::Border(r, ..) | It::Dash(r, ..) => *r,
        It::Shadow(r, _, s) => { let q = grow(r, s.blur + s.spread.abs() + 1.0); R::new(q.x + s.x.min(0.0), q.y + s.y.min(0.0), q.w + s.x.abs(), q.h + s.y.abs()) }
        It::Img(r, _, vis, ..) => r.and(vis),
        It::Frost(r, ..) => *r,
        It::Text { x, base, w, size, .. } => R::new(x - size * 0.3, base - size * 1.4, w + size * 0.6, size * 2.0),
        It::Glow { x, base, text, size, spacing, blur, .. } => grow(&R::new(x - size * 0.3, base - size * 1.4, text.chars().count() as f32 * (size * 1.1 + spacing.max(0.0)) + size, size * 2.0), blur + 1.0),
        _ => return None,
    })
}
/// İki sahnenin farklı görünen yerleri: (yer, sabit katmanda mı). None: bütünü yenilenmeli
pub fn changed(old: (&Arc<List>, &Pics), new: (&Arc<List>, &Pics)) -> Option<Vec<(R, bool)>> {
    let mut out = vec![];
    let ((a, p), (b, q)) = (old, new);
    // Resmi yenilenen anahtarlar
    let mut fresh: Vec<&Arc<str>> = vec![];
    // Hangi parçası değiştiği bilinen çizim alanları; her birinin tek boyu vardır
    let mut parts: HashMap<&Arc<str>, (&Shot, &Shot)> = HashMap::new();
    for (k, v) in &q.shots {
        let o = p.shots.get(k);
        if o.is_some_and(|o| Arc::ptr_eq(o, v)) { continue }
        fresh.push(&k.0);
        if let Some(o) = o.filter(|o| k.0.starts_with("tuval:") && v.diff(o).is_some()) { parts.insert(&k.0, (o, v)); }
    }
    for k in p.shots.keys() { if !q.shots.contains_key(k) { fresh.push(&k.0) } }
    for (k, v) in &q.films { if p.films.get(k) != Some(v) { fresh.push(k) } }
    for (k, v) in &q.frames { if !p.frames.get(k).is_some_and(|o| Arc::ptr_eq(o, v)) { fresh.push(k) } }
    for k in p.frames.keys() { if !q.frames.contains_key(k) { fresh.push(k) } }
    let still = |k: &Arc<str>| !fresh.contains(&k) && match (p.arts.get(k), q.arts.get(k)) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (None, None) => true, _ => false };
    for (l, m, fixed) in [(&a.items, &b.items, false), (&a.fixed, &b.fixed, true)] {
        let one = Arc::ptr_eq(a, b);
        let same = |x: &It, y: &It| (one || x == y) && if let It::Img(_, k, ..) = y { still(k) } else { true };
        // İçinde bulunulan kırpma alanları: (görünen yer, kayan alan mı, yapışkan mı)
        let mut open: Vec<(R, bool, bool)> = vec![];
        let all = R::new(-1e6, -1e6, 2e7, 2e7);
        let step = |open: &mut Vec<(R, bool, bool)>, i: &It| match i {
            It::Clip(r, _) => { let o = open.last().copied().unwrap_or((all, false, false)); open.push((if o.1 { o.0 } else { o.0.and(r) }, o.1, o.2)) }
            It::Roll(a) => if let Some(o) = open.last_mut() { o.0 = if o.1 { o.0 } else { o.0.and(&a.vis) }; o.1 = true },
            It::Stick(_) => { let o = open.last().copied().unwrap_or((all, false, false)); open.push((o.0, o.1, true)) }
            It::Warp(r, ..) => { let o = open.last().copied().unwrap_or((all, false, false)); open.push((if o.1 { o.0 } else { o.0.and(r) }, true, o.2)) }
            It::Group(r, g) => { let o = open.last().copied().unwrap_or((all, false, false)); open.push((if o.1 { o.0 } else { o.0.and(&spread(r, g)) }, true, o.2)) }
            It::Unclip | It::Unstick | It::Unwarp | It::Ungroup => drop(open.pop()),
            _ => {}
        };
        let head = l.iter().zip(m).take_while(|(x, y)| same(x, y)).count();
        if head == l.len() && head == m.len() { continue }
        let tail = l[head..].iter().rev().zip(m[head..].iter().rev()).take_while(|(x, y)| same(x, y)).count();
        for i in &m[..head] { step(&mut open, i) }
        let pair = l.len() == m.len();
        let hurt = |out: &mut Vec<(R, bool)>, o: Option<&(R, bool, bool)>, i: &It| -> Option<()> {
            let (cut, rolls, sticks) = o.copied().unwrap_or((all, false, false));
            if sticks { return None }
            let r = match i { It::Clip(r, _) => *r, It::Roll(a) => a.vis, It::Warp(r, ..) => *r, It::Group(r, g) => spread(r, g), It::Unclip | It::Unwarp | It::Masked | It::Ungroup => return Some(()), It::Stick(_) | It::Unstick => return None, i => inked(i)? };
            // Kayan alanın içindekilerin ekrandaki yeri başkadır: alanın bütünü yenilenir
            out.push((if rolls { cut } else { cut.and(&r) }, fixed));
            Some(())
        };
        if pair {
            for (x, y) in l[head..l.len() - tail].iter().zip(&m[head..m.len() - tail]) {
                if !same(x, y) {
                    match (x, y) {
                        // Yalnızca içi değişen canlı SVG: değişen parçaları
                        (It::Img(r, k, vis, ..), It::Img(..)) if x == y && matches!((p.arts.get(k), q.arts.get(k)), (Some(_), Some(_))) && !open.last().is_some_and(|o| o.1 || o.2) => {
                            let (was, now) = (&p.arts[k], &q.arts[k]);
                            let cut = open.last().map_or(all, |o| o.0).and(vis);
                            let (sx, sy) = (r.w / now.w.max(0.01), r.h / now.h.max(0.01));
                            now.diff(was, &mut |d| out.push((R::new(r.x + d.x * sx, r.y + d.y * sy, d.w * sx, d.h * sy).and(&cut), fixed)));
                        }
                        (It::Img(r, k, vis, ..), It::Img(..)) if x == y && parts.contains_key(k) && !open.last().is_some_and(|o| o.1 || o.2) => {
                            let (was, now) = parts[k];
                            let cut = open.last().map_or(all, |o| o.0).and(vis);
                            let (sx, sy) = (r.w / now.width().max(1) as f32, r.h / (now.px.len() / now.width().max(1)).max(1) as f32);
                            out.extend(now.diff(was).into_iter().flatten().map(|d| (R::new(r.x + d.x * sx, r.y + d.y * sy, d.w * sx, d.h * sy).and(&cut), fixed)));
                        }
                        _ => { if x != y { hurt(&mut out, open.last(), x)? } hurt(&mut out, open.last(), y)? }
                    }
                }
                step(&mut open, y);
            }
        } else {
            let mut was = open.clone();
            for x in &l[head..l.len() - tail] { hurt(&mut out, was.last(), x)?; step(&mut was, x) }
            for y in &m[head..m.len() - tail] { hurt(&mut out, open.last(), y)?; step(&mut open, y) }
        }
    }
    out.retain(|r| r.0.w > 0.0 && r.0.h > 0.0);
    Some(out)
}
/// Sayfa `was`tan `now`a kayınca (pencere pikseli) onunla birlikte kaymayan yerler: sabit ve yapışkan öğeler ile
/// arkasını bulanıklaştıranlar. Yer değiştiren öğenin kaydırılan görüntüde kalan izi de listeye girer
pub fn moored(l: &List, k: f32, dx: f32, (was, now): (f32, f32), view: &R) -> Vec<R> {
    let mut out: Vec<R> = vec![];
    let d = now - was;
    // (kırpma, eski ve yeni ek kayma, içi tek parça mı, kayan alanın içinde mi)
    type Open = (R, f32, f32, bool, bool);
    let mut add = |r: R| {
        let r = R::new(r.x.floor() - 1.0, r.y.floor() - 1.0, r.w.ceil() + 3.0, r.h.ceil() + 3.0).and(view);
        if r.w > 0.0 && r.h > 0.0 { out.push(r) }
    };
    for (items, fixed) in [(&l.items, false), (&l.fixed, true)] {
        let mut open: Vec<Open> = vec![];
        let all = (R::new(-1e6, -1e6, 2e7, 2e7), 0.0, 0.0, false, false);
        for i in items {
            let o = open.last().copied().unwrap_or(all);
            let r = match i {
                It::Unclip | It::Unstick | It::Unwarp | It::Ungroup => { open.pop(); continue }
                It::Clip(r, _) => { open.push((if o.3 { o.0 } else { o.0.and(r) }, o.1, o.2, o.3, o.4)); continue }
                It::Roll(a) => { if let Some(o) = open.last_mut() { (o.3, o.4) = (true, true) } Some(a.vis) }
                It::Stick(s) => {
                    let at = |y: f32, e: f32| if o.4 { e } else { e + s.shift(s.y * k + y + e, k, view.y, view.y + view.h).round() };
                    open.push((o.0, at(was, o.1), at(now, o.2), o.3, o.4));
                    continue;
                }
                It::Warp(r, ..) => { open.push((o.0, o.1, o.2, true, o.4)); Some(*r) }
                It::Group(r, g) => { open.push((o.0, o.1, o.2, true, o.4)); Some(spread(r, g)) }
                It::Masked => None,
                _ => inked(i),
            };
            let Some(r) = r.filter(|_| !o.3) else { continue };
            let r = o.0.and(&r);
            let at = |y: f32| R::new(r.x * k + if fixed { view.x } else { dx }, r.y * k + y, r.w * k, r.h * k);
            if fixed { add(at(view.y)); add(at(view.y + d)) } else if o.1 != o.2 { add(at(now + o.2)); add(at(now + o.1)) } else if matches!(i, It::Frost(..)) { add(at(now + o.2)) }
        }
    }
    out
}
/// Üst üste gelen ya da birleşince az büyüyen yerleri birleştirir
pub fn merged(l: impl IntoIterator<Item = R>, most: usize) -> Vec<R> {
    let mut v: Vec<R> = vec![];
    let both = |a: &R, b: &R| { let (x, y) = (a.x.min(b.x), a.y.min(b.y)); R::new(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y) };
    let size = |r: &R| r.w * r.h;
    for mut r in l {
        while let Some(i) = v.iter().position(|q| { let u = both(q, &r); size(&u) <= (size(q) + size(&r)) * 1.15 + 1500.0 }) { r = both(&v.swap_remove(i), &r) }
        v.push(r);
        while v.len() > most {
            let (mut best, mut at) = (f32::MAX, (0, 1));
            for i in 0..v.len() { for j in i + 1..v.len() { let d = size(&both(&v[i], &v[j])) - size(&v[i]) - size(&v[j]); if d < best { (best, at) = (d, (i, j)) } } }
            let b = v.swap_remove(at.1);
            let a = v.swap_remove(at.0);
            v.push(both(&a, &b));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Yuvarlak köşeli kutunun içindeki küçük bir yer yeniden çizilince (video oynarken ilerleme çubuğu) köşeler yerinde kalır
    #[test]
    fn corners_stay_when_a_part_is_drawn_again() {
        let mut sh = Shaper::new(crate::text::Fonts::load());
        let (red, blue) = (Rgba(255, 0, 0, 255), Rgba(0, 0, 255, 255));
        let l = [It::Clip(R::new(5.0, 5.0, 90.0, 70.0), [12.0; 4]), It::Rect(R::new(0.0, 0.0, 100.0, 80.0), red, [0.0; 4]), It::Clip(R::new(0.0, 40.0, 60.0, 60.0), [0.0, 0.0, 20.0, 0.0]), It::Rect(R::new(0.0, 0.0, 100.0, 100.0), blue, [0.0; 4]), It::Unclip, It::Unclip];
        let mut all = Canvas::new(100, 80);
        all.draw(&l, &mut sh, &Pics::default(), 1.0, 0.0, 0.0);
        assert_eq!((all.px[5 * 100 + 5], all.px[40 * 100 + 50]), (0xffffff, 0xff));
        for (x, y) in [(40.0, 30.0), (0.0, 0.0), (80.0, 60.0), (30.0, 45.0), (4.0, 60.0), (50.0, 66.0), (50.0, 3.0)] {
            let mut c = Canvas::new(100, 80);
            c.px.clone_from(&all.px);
            let r = R::new(x, y, 20.0, 14.0);
            c.push(r, [0.0; 4]);
            for y in y as usize..(y as usize + 14).min(80) { c.px[y * 100 + x as usize..][..20].fill(0xffffff) }
            c.draw(&l, &mut sh, &Pics::default(), 1.0, 0.0, 0.0);
            c.pop();
            assert!(c.px == all.px, "{x} {y}");
        }
    }
    const INK: Rgba = Rgba(0, 0, 0, 255);
    fn dark(c: &Canvas, x: usize, y: usize) -> bool { c.px[y * c.w + x] & 255 < 128 }
    /// Satırda renk kaç kez değişiyor
    fn turns(c: &Canvas, y: usize) -> usize { (1..c.w).filter(|x| dark(c, *x, y) != dark(c, x - 1, y)).count() }

    /// Fare imleci dosyası da resimdir; tıklama noktası sayfanın verdiği herhangi bir sayı olabilir
    #[test]
    fn cursor_file() {
        let mut d = vec![0, 0, 2, 0, 1, 0, 1, 1, 0, 0, 0xff, 0xff, 7, 0, 48, 0, 0, 0, 22, 0, 0, 0];
        for n in [40u32, 1, 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { d.extend(n.to_le_bytes()) }
        d.extend([10, 20, 30, 255, 0, 0, 0, 0]);
        let db = Arc::new(fontdb::Database::new());
        assert_eq!(decode(&d, 1, 1, &db), Some(vec![[30, 20, 10, 255]]));
        for n in 0..d.len() { decode(&d[..n], 1, 1, &db); }
    }

    /// Değişmeyen öğeler yeniden çizilmez; kayan ve yapışan alanlarda bütünü yenilenir
    #[test]
    fn damage() {
        let r = |x: f32| It::Rect(R::new(x, 10.0, 20.0, 20.0), INK, [0.0; 4]);
        let clip = It::Clip(R::new(0.0, 0.0, 100.0, 25.0), [0.0; 4]);
        let stick = It::Stick(Stick { y: 0.0, h: 5.0, top: Some(0.0), bottom: None, up: 0.0, down: 9.0, area: None });
        let l = |v: Vec<It>| Arc::new(List { items: v, ..List::default() });
        let p = Pics::default();
        let go = |a: Vec<It>, b: Vec<It>| changed((&l(a), &p), (&l(b), &p)).map(|v| v.into_iter().map(|x| (x.0.x, x.0.h)).collect::<Vec<_>>());
        assert_eq!(go(vec![r(1.0), r(50.0)], vec![r(1.0), r(50.0)]), Some(vec![]));
        assert_eq!(go(vec![r(1.0), r(50.0), r(80.0)], vec![r(1.0), r(60.0), r(80.0)]), Some(vec![(50.0, 20.0), (60.0, 20.0)]));
        assert_eq!(go(vec![clip.clone(), r(1.0), It::Unclip], vec![clip.clone(), r(1.0), r(30.0), It::Unclip]), Some(vec![(30.0, 15.0)]));
        assert_eq!(go(vec![stick.clone(), r(1.0), It::Unstick], vec![stick, r(2.0), It::Unstick]), None);
        // Aynı listede yalnızca bir resmin içeriği değişti
        let a = l(vec![It::Img(R::new(5.0, 5.0, 40.0, 30.0), "a".into(), R::new(0.0, 0.0, 30.0, 90.0), [0.0; 4], 1.0), It::Img(R::new(50.0, 5.0, 40.0, 30.0), "b".into(), R::new(0.0, 0.0, 99.0, 90.0), [0.0; 4], 1.0)]);
        let shot = |v: u8| Pics { shots: [(("a".into(), 40, 30), Arc::new(Shot::new(vec![[v; 4]; 1200], 40)))].into(), ..Default::default() };
        assert_eq!(changed((&a, &shot(1)), (&a, &shot(1))), Some(vec![(R::new(5.0, 5.0, 25.0, 30.0), false)]));
        assert_eq!(merged([R::new(0.0, 0.0, 10.0, 10.0), R::new(12.0, 0.0, 10.0, 10.0), R::new(500.0, 500.0, 50.0, 50.0)], 6).len(), 2);
        assert_eq!(merged((0..9).map(|i| R::new(i as f32 * 300.0, 0.0, 9.0, 90.0)), 4).len(), 4);
    }
    #[test]
    fn blur() {
        let mut a = vec![0u8; 41 * 41];
        for y in 15..26 { for x in 15..26 { a[y * 41 + x] = 255 } }
        let sum = |a: &[u8]| a.iter().map(|v| *v as f32).sum::<f32>();
        let before = sum(&a);
        soften(&mut a, 41, 41, 3);
        assert!((sum(&a) / before - 1.0).abs() < 0.05, "{} {before}", sum(&a));
        assert!(a[20 * 41 + 20] > 180 && (1..250).contains(&a[20 * 41 + 12]) && a[0] == 0);
        assert_eq!(a[20 * 41 + 12], a[20 * 41 + 28]);
        soften(&mut [9], 1, 1, 50);
    }
    #[test]
    fn gradients() {
        let (a, b) = (INK, Rgba(255, 255, 255, 255));
        let p = |x: f32| Some(Len::Pct(x));
        let mut c = Canvas::new(80, 80);
        let all = R::new(0.0, 0.0, 80.0, 80.0);
        // Dörtte biri dolu pasta: yalnızca sağ üst
        let g = Grad { angle: 0.0, stops: vec![(a, p(0.0)), (a, p(25.0)), (b, p(25.0)), (b, p(100.0))], conic: true, ..Default::default() };
        c.grad(all, &g, [0.0; 4], 1.0);
        assert_eq!([(60, 20), (60, 60), (20, 60), (20, 20)].map(|(x, y)| dark(&c, x, y)), [true, false, false, false]);
        // 10 piksel dolu, 10 piksel boş; her iki yönde
        let stops = vec![(a, Some(Len::Px(0.0))), (a, Some(Len::Px(10.0))), (b, Some(Len::Px(10.0))), (b, Some(Len::Px(20.0)))];
        for angle in [90.0, 180.0] {
            c.grad(all, &Grad { angle, stops: stops.clone(), repeat: true, ..Default::default() }, [0.0; 4], 1.0);
            let at = |i: usize| if angle == 90.0 { dark(&c, i, 40) } else { dark(&c, 40, i) };
            assert_eq!([5, 15, 25, 35, 65, 75].map(at), [true, false, true, false, true, false], "{angle}");
        }
    }
    /// Kayan görüntüyü taşıyıp yalnızca gereken yerleri çizmek, bütününü baştan çizmekle aynı sonucu verir
    #[test]
    fn sliding() {
        let mut sh = Shaper::new(crate::text::Fonts::load());
        let hue = |i: usize| Rgba((i * 37 % 256) as u8, (i * 91 % 256) as u8, (i * 53 % 256) as u8, 255);
        let drop: Arc<Shadow> = Shadow { x: 0.0, y: 4.0, blur: 9.0, spread: 1.0, color: Rgba(0, 0, 0, 90), inset: false, under: false }.into();
        let mut items = vec![It::Rect(R::new(0.0, 0.0, 200.0, 2000.0), Rgba(240, 240, 250, 255), [0.0; 4])];
        for i in 0..40 {
            let r = R::new(10.0 + (i % 3) as f32 * 55.0, 20.0 + i as f32 * 47.0, 90.0, 40.0);
            items.extend([It::Shadow(r, [8.0; 4], drop.clone()), It::Rect(r, hue(i), [8.0; 4])]);
        }
        let head = R::new(0.0, 60.0, 200.0, 24.0);
        items.extend([It::Stick(Stick { y: 60.0, h: 24.0, top: Some(5.0), bottom: None, up: 0.0, down: 900.0, area: None }), It::Shadow(head, [0.0; 4], drop.clone()), It::Rect(head, Rgba(250, 10, 10, 200), [0.0; 4]), It::Frost(head, [0.0; 4], 3.0), It::Unstick]);
        let l = List { items, fixed: vec![It::Rect(R::new(150.0, 100.0, 30.0, 30.0), Rgba(0, 200, 0, 128), [15.0; 4])], ..List::default() };
        let view = R::new(0.0, 10.0, 200.0, 170.0);
        let mut draw = |c: &mut Canvas, y: f32, clip: R| {
            c.push(clip, [0.0; 4]);
            c.push(view, [0.0; 4]);
            for (l, y) in [(&l.items, y), (&l.fixed, view.y)] { c.span = Some((view.y, view.y + view.h)); c.draw(l, &mut sh, &Pics::default(), 1.0, 0.0, y) }
            (c.pop(), c.pop());
        };
        let (mut a, mut y) = (Canvas::new(200, 200), 10.0);
        draw(&mut a, y, view);
        for d in [-7.0, -60.0, -120.0, -31.0, 44.0, -300.0f32, 90.0, 384.0] {
            a.slide(view, d as isize);
            let mut hurt = moored(&l, 1.0, 0.0, (y, y + d), &view);
            hurt.push(if d < 0.0 { R::new(0.0, view.y + view.h + d, 200.0, -d) } else { R::new(0.0, view.y, 200.0, d) }.and(&view));
            y += d;
            if d.abs() >= view.h { hurt = vec![view] }
            for r in merged(hurt, 6) { draw(&mut a, y, r) }
            let mut b = Canvas::new(200, 200);
            draw(&mut b, y, view);
            let far = a.px.iter().zip(&b.px).map(|(p, q)| [16, 8, 0].into_iter().map(|s| (p >> s & 255).abs_diff(q >> s & 255)).max().unwrap_or(0)).filter(|d| *d > 2).count();
            assert_eq!(far, 0, "{d} kayınca");
        }
    }
    #[test]
    fn groups() {
        let mut sh = Shaper::new(crate::text::Fonts::load());
        let (red, r) = (Rgba(255, 0, 0, 255), R::new(0.0, 0.0, 20.0, 20.0));
        let mut on = |g: Group, l: Vec<It>, at: &[(usize, usize)]| {
            let mut c = Canvas::new(40, 40);
            c.px.fill(0xffff00);
            let l: Vec<It> = [It::Group(r, g.into())].into_iter().chain(l).chain([It::Ungroup]).collect();
            c.draw(&l, &mut sh, &Pics::default(), 1.0, 0.0, 0.0);
            at.iter().map(|p| c.px[p.1 * 40 + p.0]).collect::<Vec<_>>()
        };
        let g = || Group { at: r, path: vec![], masked: false, blend: 0, drops: vec![] };
        let all = || It::Rect(r, red, [0.0; 4]);
        // Üçgenin içi, dışı
        assert_eq!(on(Group { path: vec![(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)], ..g() }, vec![all()], &[(3, 3), (17, 17)]), [0xff0000, 0xffff00]);
        // Maskenin yalnızca sol yarısı dolu
        assert_eq!(on(Group { masked: true, ..g() }, vec![It::Rect(R::new(0.0, 0.0, 10.0, 20.0), Rgba(255, 255, 255, 255), [0.0; 4]), It::Masked, all()], &[(5, 5), (15, 5)]), [0xff0000, 0xffff00]);
        // Çarpma: sarı × camgöbeği = yeşil
        assert_eq!(on(Group { blend: 1, ..g() }, vec![It::Rect(r, Rgba(0, 255, 255, 255), [0.0; 4])], &[(5, 5), (25, 5)]), [0x00ff00, 0xffff00]);
        // Gölge, parçanın dışına düşer, kendisini örtmez
        let s = Shadow { x: 10.0, y: 0.0, blur: 0.0, spread: 0.0, color: Rgba(0, 0, 255, 255), inset: false, under: false };
        assert_eq!(on(Group { drops: vec![s], ..g() }, vec![all()], &[(5, 5), (25, 5), (33, 5)]), [0xff0000, 0x0000ff, 0xffff00]);
        // Bulanıklık: iki renk birbirine karışır, tek renk olduğu gibi kalır
        let mut c = Canvas::new(40, 40);
        for (i, p) in c.px.iter_mut().enumerate() { *p = if i % 40 < 20 { 0 } else { 0xffffff } }
        c.frost(R::new(0.0, 0.0, 40.0, 40.0), [0.0; 4], 4.0);
        assert!((100..156).contains(&(c.px[20 * 40 + 20] & 255)) && c.px[20 * 40 + 1] & 255 < 5 && c.px[20 * 40 + 38] & 255 > 250);
    }

    #[test]
    fn border_lines() {
        let draw = |w: f32, kind: u8, rad: f32| {
            let mut c = Canvas::new(120, 60);
            c.dashed(R::new(0.0, 0.0, 120.0, 60.0), [w; 4], [INK; 4], [kind; 4], [rad; 4]);
            c
        };
        for kind in [1, 2] {
            for rad in [0.0, 12.0] {
                let c = draw(4.0, kind, rad);
                assert!(turns(&c, 2) >= 14, "çeşit {kind} köşe {rad}: {}", turns(&c, 2));
                assert!((8..52).any(|y| dark(&c, 2, y)) && (8..52).any(|y| !dark(&c, 2, y)));
                assert!(!dark(&c, 60, 30));
            }
        }
        let c = draw(4.0, 1, 0.0);
        assert!([(1, 1), (118, 1), (1, 58), (118, 58)].into_iter().all(|(x, y)| dark(&c, x, y)));
        for rad in [0.0, 12.0] {
            let c = draw(6.0, 3, rad);
            assert_eq!([0, 1, 2, 3, 4, 5, 6].map(|y| dark(&c, 60, y)), [true, true, false, false, true, true, false]);
        }
        // Uçuk boylar da sınırlı sürede biter
        let t = std::time::Instant::now();
        for w in [0.1, 1.0, 1e30, f32::INFINITY] {
            Canvas::new(300, 300).dashed(R::new(-1e30, -5.0, 1e38, 1e38), [w; 4], [INK; 4], [1, 2, 3, 1], [0.0, 5.0, 1e30, 0.0]);
        }
        assert!(t.elapsed().as_secs() < 2);
    }
}
