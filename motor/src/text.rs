// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Yazı tipleri: bulma, yedek yazı tipi seçimi, genişlik ölçümü ve harf çizimi.
use ab_glyph::{Font, GlyphId, VariableFont};
use crate::css::Rgba;
use kutu::Type;
/// Küçük anahtarlar için hızlı karma; dışarıdan gelen veriyle anahtar üretilmediğinden güvenlidir
#[derive(Default, Clone, Copy)]
pub struct Fast(u64);
impl std::hash::Hasher for Fast {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|b| self.write_u64(*b as u64));
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64);
    }
    fn write_u16(&mut self, v: u16) {
        self.write_u64(v as u64);
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
}
type Build = std::hash::BuildHasherDefault<Fast>;

use std::{
    collections::HashMap,
    sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc, Mutex, RwLock},
};

pub struct Face {
    font: Arc<Type>,
    units: f32,
    pub asc: f32,
    pub desc: f32,
    /// Satırlar arasına eklenen boşluk (yazı tipinin kendi önerisi)
    pub gap: f32,
    /// Kalın kesimi olmayan yazı tipinde harfler bir piksel kalınlaştırılır
    pub fake: bool,
    /// Harf bu yüzde yoksa sırayla bakılacak yüzler (web yazı tiplerinin alfabe parçaları)
    more: Vec<u16>,
    /// Simge yazı tipi: "menu" gibi bir adın yerine geçen harf
    icons: Icons,
    src: Src,
    /// Harf çiftlerinin aralık bilgisi nerede; ilk soruluşta bulunur
    pairs: std::sync::OnceLock<Pairs>,
    /// Yazı kutusunun enini belirleyen iki ölçü: ortalama harf eni, en geniş harfin yeri
    cols: std::sync::OnceLock<(f32, f32)>,
}
enum Pairs { None, Kern, Gpos(Vec<u16>) }
/// Yüz nereden geldi: (bilgisayardaki yazı tipi, kalınlık) ya da (sayfanın indirdiği dosya, kalınlık)
#[derive(Clone)]
enum Src { Sys(fontdb::ID, u16), Web(Arc<Vec<u8>>, u16, Axes) }
/// Değişken yazı tipinin eksenleri ve binle çarpılmış değerleri: ("opsz", 48000)
pub type Axes = Vec<(u32, i32)>;

/// Bir sayfanın yüklediği yazı tipi. Kullanan son sayfa ve görüntü kapanınca belleği geri verilir.
pub struct Web { id: u16, fonts: Arc<Fonts> }
impl Drop for Web {
    fn drop(&mut self) {
        if let Ok(mut v) = self.fonts.faces.write() { v[self.id as usize] = None }
        if let Ok(mut v) = self.fonts.free.lock() { v.push(self.id) }
        self.fonts.gen.fetch_add(1, Relaxed);
    }
}

pub struct Fonts {
    pub db: Arc<fontdb::Database>,
    faces: RwLock<Vec<Option<Arc<Face>>>>,
    free: Mutex<Vec<u16>>,
    /// Bir yüz bırakıldıkça artar; önbellekler buna bakıp eskiyi atar
    gen: AtomicU32,
    byid: Mutex<HashMap<(fontdb::ID, u16), u16>>,
    names: Mutex<HashMap<(Arc<str>, u16, bool), u16>>,
    /// Yedek aranırken: harf → bulunan yazı tipi, yazı tipi → içerdiği harfler (sıralı)
    found: Mutex<HashMap<(char, u16), Option<fontdb::ID>>>,
    letters: Mutex<HashMap<fontdb::ID, Arc<Vec<u32>>>>,
    /// Renkli emoji yazı tipi; ilk emojide aranır
    emoji: std::sync::OnceLock<Option<fontdb::ID>>,
}

const SANS: [&str; 5] = ["Arial", "Helvetica Neue", "Liberation Sans", "Noto Sans", "DejaVu Sans"];
const UI: [&str; 6] = ["Segoe UI", "SF Pro Text", "Helvetica Neue", "Inter", "Noto Sans", "DejaVu Sans"];
const SERIF: [&str; 5] = ["Times New Roman", "Georgia", "Liberation Serif", "Noto Serif", "DejaVu Serif"];
const MONO: [&str; 5] = ["Consolas", "Cascadia Mono", "Menlo", "Liberation Mono", "DejaVu Sans Mono"];
const REST: [&str; 14] = [
    "Segoe UI", "Segoe UI Symbol", "Segoe UI Emoji", "Arial", "Microsoft YaHei", "Yu Gothic", "Malgun Gothic", "Nirmala UI", "Leelawadee UI", "DejaVu Sans", "Noto Sans CJK SC", "Droid Sans Fallback", "Noto Sans Symbols2", "Symbola",
];

const EMOJI: [&str; 5] = ["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", "Twemoji", "JoyPixels"];
/// Kendiliğinden renkli gösterilen işaretler (Unicode Emoji_Presentation); 1F300 sonrası bütünüyle sayılır
fn emoji(c: char) -> bool {
    matches!(c as u32, 0x231a..=0x231b | 0x23e9..=0x23ec | 0x23f0 | 0x23f3 | 0x25fd..=0x25fe | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267f | 0x2693 | 0x26a1 | 0x26aa..=0x26ab | 0x26bd..=0x26be | 0x26c4..=0x26c5 | 0x26ce | 0x26d4 | 0x26ea
        | 0x26f2..=0x26f3 | 0x26f5 | 0x26fa | 0x26fd | 0x2705 | 0x270a..=0x270b | 0x2728 | 0x274c | 0x274e | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27b0 | 0x27bf | 0x2b1b..=0x2b1c | 0x2b50 | 0x2b55
        | 0x1f004 | 0x1f0cf | 0x1f18e | 0x1f191..=0x1f19a | 0x1f201 | 0x1f21a | 0x1f22f | 0x1f232..=0x1f236 | 0x1f238..=0x1f23a | 0x1f250..=0x1f251 | 0x1f300..=0x1f64f | 0x1f680..=0x1f6ff | 0x1f7e0..=0x1f7eb | 0x1f90c..=0x1f9ff | 0x1fa70..=0x1faff)
}

impl Fonts {
    /// Renkli emoji yazı tipinde `c` harfinin yeri; harf orada renkli değilse yok sayılır
    fn colored(&self, c: char) -> Option<(fontdb::ID, u16)> {
        let id = (*self.emoji.get_or_init(|| EMOJI.iter().find_map(|n| self.db.query(&fontdb::Query { families: &[fontdb::Family::Name(n)], ..Default::default() }))))?;
        self.db.with_face_data(id, |d, i| {
            let f = ttf_parser::Face::parse(d, i).ok()?;
            let g = f.glyph_index(c)?;
            (f.is_color_glyph(g) || f.glyph_raster_image(g, 128).is_some() || f.glyph_svg_image(g).is_some()).then_some((id, g.0))
        })?
    }
    pub fn load() -> Arc<Self> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(Self { db: Arc::new(db), faces: RwLock::default(), free: Mutex::default(), gen: AtomicU32::new(0), byid: Mutex::default(), names: Mutex::default(), found: Mutex::default(), letters: Mutex::default(), emoji: Default::default() })
    }
    pub fn face(&self, i: u16) -> Arc<Face> {
        let v = self.faces.read().unwrap();
        v.get(i as usize).cloned().flatten().or_else(|| v.iter().flatten().next().cloned()).expect("yazı tipi yok")
    }
    fn put(self: &Arc<Self>, f: Face) -> Option<Arc<Web>> {
        let mut v = self.faces.write().unwrap();
        let id = match self.free.lock().unwrap().pop() {
            Some(i) => { v[i as usize] = Some(Arc::new(f)); i }
            None => { if v.len() >= 60_000 { return None } v.push(Some(Arc::new(f))); (v.len() - 1) as u16 }
        };
        Some(Arc::new(Web { id, fonts: self.clone() }))
    }
    fn open(&self, id: fontdb::ID, weight: u16) -> Option<u16> {
        if let Some(i) = self.byid.lock().unwrap().get(&(id, weight)) {
            return Some(*i);
        }
        let mut f = match self.db.face_source(id)? {
            // Kutuda dosyalar zaten belleğe eşlidir
            (fontdb::Source::Binary(b), i) => Type::new(b, i)?,
            // Pencere, açık kaldığı sürede değişebilecek dosyayı eşlemez, okur
            _ => self.db.with_face_data(id, |d, i| Type::new(Arc::new(d.to_vec()), i))??,
        };
        let own = self.db.face(id).map_or(400, |f| f.weight.0);
        // Tek dosyada bütün kalınlıkları taşıyan (değişken) yazı tipleri
        let var = f.set(b"wght", weight as f32);
        let (units, a, d, gap) = metrics(&f)?;
        let mut v = self.faces.write().unwrap();
        v.push(Some(Arc::new(Face { font: Arc::new(f), units, asc: a, desc: d, gap, fake: weight >= 600 && own < 600 && !var, more: vec![], icons: None, src: Src::Sys(id, weight), pairs: Default::default(), cols: Default::default() })));
        let i = (v.len() - 1) as u16;
        self.byid.lock().unwrap().insert((id, weight), i);
        Some(i)
    }
    fn query(&self, name: &str, weight: u16, italic: bool) -> Option<u16> {
        let q = fontdb::Query {
            families: &[fontdb::Family::Name(name)],
            weight: fontdb::Weight(weight),
            stretch: fontdb::Stretch::Normal,
            style: if italic { fontdb::Style::Italic } else { fontdb::Style::Normal },
        };
        self.open(self.db.query(&q)?, weight)
    }
    /// `c` harfini içeren ilk yedek yazı tipi. Yalnızca bulunan dosya belleğe alınır.
    fn cover(&self, c: char, weight: u16) -> Option<u16> {
        let known = self.found.lock().unwrap().get(&(c, weight)).copied();
        let id = known.unwrap_or_else(|| {
            // Her harfte bütün yazı tiplerini yeniden okumak çok sürer: her birinin harf listesi bir kez çıkarılır
            let has = |id| self.letters(id).binary_search(&(c as u32)).is_ok() && self.db.with_face_data(id, |d, i| ttf_parser::Face::parse(d, i).is_ok_and(|f| f.glyph_index(c).is_some_and(|g| f.glyph_bounding_box(g).is_some()))).unwrap_or(false);
            let named = REST.iter().filter_map(|n| self.db.query(&fontdb::Query { families: &[fontdb::Family::Name(n)], weight: fontdb::Weight(weight), ..Default::default() }));
            let id = named.into_iter().find(|id| has(*id)).or_else(|| self.db.faces().map(|f| f.id).find(|id| has(*id)));
            self.found.lock().unwrap().insert((c, weight), id);
            id
        });
        self.open(id?, weight)
    }
    fn letters(&self, id: fontdb::ID) -> Arc<Vec<u32>> {
        if let Some(l) = self.letters.lock().unwrap().get(&id) { return l.clone() }
        let mut all = vec![];
        self.db.with_face_data(id, |d, i| {
            let Ok(f) = ttf_parser::Face::parse(d, i) else { return };
            for t in f.tables().cmap.into_iter().flat_map(|m| m.subtables).filter(|t| t.is_unicode()) { t.codepoints(|c| all.push(c)) }
        });
        all.sort_unstable();
        all.dedup();
        let all = Arc::new(all);
        self.letters.lock().unwrap().insert(id, all.clone());
        all
    }
    pub fn pick(&self, family: &Arc<str>, weight: u16, italic: bool) -> Option<u16> {
        let key = (family.clone(), weight, italic);
        if let Some(i) = self.names.lock().unwrap().get(&key) {
            return Some(*i);
        }
        let mut hit = None;
        for f in crate::css::commas(family).into_iter().chain(["serif", "sans-serif"]) {
            let f = f.trim_matches(['"', '\'']);
            let list: &[&str] = match f.to_ascii_lowercase().as_str() {
                "sans-serif" | "ui-sans-serif" => &SANS,
                "system-ui" => &UI,
                // Yalnız Mac'te vardır; ötekilerde sıradaki ada geçilir
                "blinkmacsystemfont" | "-apple-system" if cfg!(target_os = "macos") => &UI,
                "arial" => &["Arial", "Liberation Sans"],
                "times new roman" => &["Times New Roman", "Liberation Serif"],
                "courier new" => &["Courier New", "Liberation Mono"],
                "serif" | "ui-serif" | "times" => &SERIF,
                "monospace" | "ui-monospace" | "courier" => &MONO,
                "helvetica" => &["Helvetica", "Arial", "Liberation Sans"],
                _ => &[],
            };
            hit = if list.is_empty() { self.query(f, weight, italic) } else { list.iter().find_map(|n| self.query(n, weight, italic)) };
            if hit.is_some() {
                break;
            }
        }
        // Hiçbiri yoksa sistemdeki ilk okunabilir yazı tipi
        let hit = hit.or_else(|| self.db.faces().map(|f| f.id).collect::<Vec<_>>().into_iter().find_map(|id| self.open(id, weight)))?;
        self.names.lock().unwrap().insert(key, hit);
        Some(hit)
    }
}

// ---- kutudaki sayfanın yazı tipleri ----

/// Bilgisayardaki yazı tiplerinin listesi: dosyalar ve sırasıyla yüzler (dosyası, içindeki yeri, adları, eğikliği, kalınlığı, genişliği, eş aralıklı mı)
pub type Table = (Vec<String>, Vec<((u32, u32), Vec<String>, (u8, u16, u16, bool))>);
/// Yüzün öteki süreçte yeniden kurulabilen tanımı
pub struct Def { /** sayfanın indirdiği dosya mı */ pub file: bool, /** dosyanın numarası ya da listedeki yeri */ pub at: u32, pub weight: u16, pub fake: bool, pub more: Vec<u16>, pub axes: Axes }
/// Kutunun gönderdiği yüzlerin buradaki karşılıkları
#[derive(Default)]
pub struct Guests { files: HashMap<u32, Arc<Vec<u8>>>, faces: HashMap<u16, (u16, Option<Arc<Web>>)> }

impl Fonts {
    /// Kutu dosya açamaz: listeyi pencere verir, dosyalar kutu kapanmadan önce belleğe eşlenir
    pub fn table(&self) -> Table {
        let (mut files, mut faces): (Vec<String>, Vec<_>) = (vec![], vec![]);
        for f in self.db.faces() {
            let p = match &f.source { fontdb::Source::File(p) | fontdb::Source::SharedFile(p, _) => p.to_str().unwrap_or(""), _ => "" };
            // Aynı dosyanın yüzleri art arda gelir
            if files.last().is_none_or(|l| l != p) { files.push(p.into()) }
            let style = match f.style { fontdb::Style::Normal => 0, fontdb::Style::Italic => 1, fontdb::Style::Oblique => 2 };
            faces.push(((files.len() as u32 - 1, f.index), f.families.iter().map(|n| n.0.clone()).collect(), (style, f.weight.0, f.stretch.to_number(), f.monospaced)));
        }
        (files, faces)
    }
    pub fn from_table((files, faces): Table) -> Arc<Self> {
        use fontdb::{FaceInfo, Language, Source, Stretch::*, Style, Weight, ID};
        let none: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(vec![]);
        let maps: Vec<_> = files.iter().map(|p| kutu::map(p).unwrap_or_else(|| none.clone())).collect();
        let mut db = fontdb::Database::new();
        for ((file, index), names, (style, weight, wide, monospaced)) in faces {
            db.push_face_info(FaceInfo {
                id: ID::dummy(), source: Source::Binary(maps.get(file as usize).unwrap_or(&none).clone()), index, post_script_name: String::new(), monospaced,
                families: names.into_iter().map(|n| (n, Language::English_UnitedStates)).collect(),
                style: [Style::Normal, Style::Italic, Style::Oblique][style.min(2) as usize], weight: Weight(weight),
                stretch: [UltraCondensed, ExtraCondensed, Condensed, SemiCondensed, Normal, SemiExpanded, Expanded, ExtraExpanded, UltraExpanded][(wide.clamp(1, 9) - 1) as usize],
            });
        }
        Arc::new(Self { db: Arc::new(db), faces: RwLock::default(), free: Mutex::default(), gen: AtomicU32::new(0), byid: Mutex::default(), names: Mutex::default(), found: Mutex::default(), letters: Mutex::default(), emoji: Default::default() })
    }
    pub fn peek(&self, i: u16) -> Option<Arc<Face>> { self.faces.read().unwrap().get(i as usize).cloned().flatten() }
    /// `f` yüzünün tanımı; sayfanın dosyasıysa numarasını `file` verir
    pub fn define(&self, f: &Face, file: &mut dyn FnMut(&Arc<Vec<u8>>) -> u32) -> Option<Def> {
        let (file, at, weight, axes) = match &f.src { Src::Sys(id, w) => (false, self.db.faces().position(|x| x.id == *id)? as u32, *w, vec![]), Src::Web(b, w, x) => (true, file(b), *w, x.clone()) };
        Some(Def { file, at, weight, fake: f.fake, more: f.more.clone(), axes })
    }
}
impl Guests {
    pub fn file(&mut self, n: u32, b: Vec<u8>) { if self.files.len() < 200 { self.files.insert(n, Arc::new(b)); } }
    /// Kutudaki `i` numaralı yüzü burada kurar
    pub fn face(&mut self, fonts: &Arc<Fonts>, i: u16, d: Def) {
        let more: Vec<u16> = d.more.iter().filter_map(|m| self.faces.get(m)).map(|m| m.0).collect();
        let sys = if d.file { None } else { fonts.db.faces().nth(d.at as usize).map(|f| f.id).and_then(|id| fonts.open(id, d.weight)) };
        if let (Some(p), true) = (sys, more.is_empty()) { self.faces.insert(i, (p, None)); return }
        let base = match sys {
            Some(p) => fonts.peek(p).map(|f| Face { font: f.font.clone(), units: f.units, asc: f.asc, desc: f.desc, gap: f.gap, fake: d.fake, more, icons: None, src: f.src.clone(), pairs: Default::default(), cols: Default::default() }),
            None => self.files.get(&d.at).filter(|_| d.file).and_then(|b| {
                let mut f = Type::new(b.clone(), 0)?;
                f.set(b"wght", d.weight as f32);
                turn(&mut f, &d.axes);
                let (units, asc, desc, gap) = metrics(&f)?;
                Some(Face { font: Arc::new(f), units, asc, desc, gap, fake: d.fake, more, icons: None, src: Src::Web(b.clone(), d.weight, d.axes), pairs: Default::default(), cols: Default::default() })
            }),
        };
        if let Some(w) = base.and_then(|f| fonts.put(f)) { self.faces.insert(i, (w.id, Some(w))); }
    }
    pub fn local(&self, i: u16) -> u16 { self.faces.get(&i).map_or(0, |f| f.0) }
    /// Görüntü bunları elinde tuttukça yüzler bırakılmaz
    pub fn held(&self) -> Vec<Arc<Web>> { self.faces.values().filter_map(|f| f.1.clone()).collect() }
}

fn turn(f: &mut Type, axes: &[(u32, i32)]) { for (k, v) in axes.iter().take(16) { f.set(&k.to_be_bytes(), *v as f32 / 1000.0); } }
fn metrics(f: &Type) -> Option<(f32, f32, f32, f32)> {
    let f = f.font();
    let units = f.units_per_em().filter(|u| *u > 0.0)?;
    let (a, d) = (f.ascent_unscaled() / units, -f.descent_unscaled() / units);
    Some(if !(a + d).is_finite() || a + d <= 0.1 || a + d > 4.0 { (units, 0.93, 0.25, 0.0) } else { (units, a, d, (f.line_gap_unscaled() / units).clamp(0.0, 1.0)) })
}

/// Stil sayfasındaki @font-face
#[derive(Debug, Clone, PartialEq)]
pub struct FaceRule {
    /// Küçük harfle
    pub family: String,
    /// Sayfanın yazdığı gibi
    pub name: String,
    pub weight: (u16, u16),
    pub italic: bool,
    pub ranges: Vec<(u32, u32)>,
    pub urls: Vec<String>,
    /// local("…"): bilgisayarda kurulu yazı tipi
    pub local: Vec<String>,
}
enum Load { Idle, Asked, Bad, Ready(Arc<Vec<u8>>, Icons, Vec<((u16, Axes), Arc<Web>)>) }
/// Simge adları ve en uzun adın boyu
pub type Icons = Option<Arc<(HashMap<String, char>, usize)>>;
pub struct WebFace { rule: FaceRule, load: Load }

/// woff ve woff2 dosyasını açar, okunabilir bir yazı tipi mi diye bakar
pub fn unwrap(b: Vec<u8>) -> Option<(Vec<u8>, Icons)> {
    const MOST: u32 = 24 << 20;
    let size = |b: &[u8]| b.get(16..20).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let b = match b.get(..4)? {
        b"wOF2" => { if size(&b)? > MOST { return None } wuff::decompress_woff2(&b).ok()? }
        b"wOFF" => { if size(&b)? > MOST { return None } wuff::decompress_woff1(&b).ok()? }
        _ => b,
    };
    let b = Arc::new(b);
    metrics(&Type::new(b.clone(), 0)?)?;
    let icons = icons(&b);
    Some((Arc::unwrap_or_clone(b), icons))
}
/// Kendi harfi olmayan bağlı simgeler (Swiper'ın okları) buradan başlayarak yazı tipindeki sırasıyla anılır
const UNNAMED: u32 = 0x10_0000;

/// Google simgeleri adlarını bağlı harflerle (ligature) simgeye çevirir; ad → simge tablosu çıkarır
fn icons(b: &[u8]) -> Icons {
    use ttf_parser::gsub::SubstitutionSubtable as Sub;
    let f = ttf_parser::Face::parse(b, 0).ok()?;
    // Harfleri görünen sıradan yazı tiplerinde gerek yok
    if f.glyph_index('a').and_then(|g| f.glyph_bounding_box(g)).is_some_and(|b| b.x_max > b.x_min && b.y_max > b.y_min) { return None }
    let (mut letter, mut sign) = (HashMap::new(), HashMap::new());
    for t in f.tables().cmap?.subtables.into_iter().filter(|t| t.is_unicode()) {
        t.codepoints(|c| if let (Some(g), Some(c)) = (t.glyph_index(c), char::from_u32(c)) {
            if c.is_ascii_graphic() || c == ' ' { letter.insert(g, c); } else { sign.insert(g, c); }
        });
    }
    let mut o = HashMap::new();
    for t in f.tables().gsub?.lookups.into_iter().flat_map(|l| l.subtables.into_iter::<Sub>()) {
        let Sub::Ligature(l) = t else { continue };
        for (g, first) in &letter {
            let Some(set) = l.coverage.get(*g).and_then(|i| l.ligature_sets.get(i)) else { continue };
            for x in set {
                let c = sign.get(&x.glyph).copied().or_else(|| char::from_u32(UNNAMED + x.glyph.0 as u32).filter(|c| f.glyph_index(*c).is_none()));
                let Some(c) = c else { continue };
                let name: Option<String> = std::iter::once(Some(*first)).chain(x.components.into_iter().map(|g| letter.get(&g).copied())).collect();
                if let Some(n) = name { o.insert(n, c); }
            }
        }
    }
    let most = o.keys().map(String::len).max()?;
    Some(Arc::new((o, most)))
}

impl Face {
    /// Büyük harfin ve `x` harfinin yüksekliği, yazı boyuna oranla (`text-box`)
    pub fn caps(&self) -> (f32, f32) {
        let f = ttf_parser::Face::parse(self.font.data(), 0).ok();
        let of = |v: Option<i16>, d: f32| v.filter(|v| *v > 0).map_or(d, |v| v as f32 / self.units);
        f.map_or((0.7, 0.5), |f| (of(f.capital_height(), 0.7), of(f.x_height(), 0.5)))
    }
    fn columns(&self, index: u32) -> (f32, f32) {
        let zero = self.font.font().h_advance_unscaled(self.font.font().glyph_id('0')) / self.units;
        let Ok(f) = ttf_parser::Face::parse(self.font.data(), index) else { return (zero, zero) };
        let avg = f.raw_face().table(ttf_parser::Tag::from_bytes(b"OS/2")).and_then(|t| t.get(2..4)).map_or(0.0, |b| i16::from_be_bytes([b[0], b[1]]) as f32 / self.units);
        let b = f.global_bounding_box();
        (if avg > 0.0 { avg } else { zero }, (b.x_max as f32 - b.x_min as f32) / self.units)
    }
    /// Yazı tipinin iki harf için verdiği aralık (`index`: dosyadaki kaçıncı yazı tipi)
    fn pair(&self, index: u32, a: u16, b: u16) -> f32 {
        use ttf_parser::gpos::{PairAdjustment, PositioningSubtable as Sub};
        if matches!(self.pairs.get(), Some(Pairs::None)) { return 0.0 }
        let Ok(f) = ttf_parser::Face::parse(self.font.data(), index) else { return 0.0 };
        let (a, b) = (ttf_parser::GlyphId(a), ttf_parser::GlyphId(b));
        let v = match self.pairs.get_or_init(|| pairs(&f)) {
            Pairs::None => 0,
            Pairs::Kern => f.tables().kern.map_or(0, |k| k.subtables.into_iter().filter(|s| s.horizontal && !s.variable && !s.has_cross_stream && !s.has_state_machine).filter_map(|s| s.glyphs_kerning(a, b)).map(i32::from).sum()),
            Pairs::Gpos(l) => f.tables().gpos.map_or(0, |t| l.iter().filter_map(|i| {
                // Her listede çifti tanıyan ilk bölüm geçerlidir
                let l = t.lookups.get(*i)?;
                (0..l.subtables.len()).find_map(|i| {
                    let Some(Sub::Pair(p)) = l.subtables.get::<Sub>(i) else { return None };
                    let at = p.coverage().get(a)?;
                    match p {
                        PairAdjustment::Format1 { sets, .. } => sets.get(at)?.get(b),
                        PairAdjustment::Format2 { classes, matrix, .. } => matrix.get((classes.0.get(a), classes.1.get(b))),
                    }.map(|v| v.0.x_advance as i32)
                })
            }).sum()),
        };
        v as f32 / self.units
    }
}
/// Latin yazısının çift aralıkları hangi tabloda: önce GPOS'un "kern" özelliği, yoksa eski kern tablosu
fn pairs(f: &ttf_parser::Face) -> Pairs {
    let tag = |t: &[u8; 4]| ttf_parser::Tag::from_bytes(t);
    if let Some(t) = f.tables().gpos {
        let s = t.scripts.find(tag(b"latn")).or_else(|| t.scripts.find(tag(b"DFLT"))).or_else(|| t.scripts.get(0));
        let mut l: Vec<u16> = s.and_then(|s| s.default_language.or_else(|| s.languages.get(0))).into_iter().flat_map(|l| l.feature_indices).filter_map(|i| t.features.get(i)).filter(|x| x.tag == tag(b"kern")).flat_map(|x| x.lookup_indices).collect();
        l.sort_unstable();
        l.dedup();
        if !l.is_empty() { return Pairs::Gpos(l) }
    }
    if f.tables().kern.is_some_and(|k| !k.subtables.is_empty()) { Pairs::Kern } else { Pairs::None }
}

#[derive(Clone, Copy)]
pub struct Glyph {
    pub face: u16,
    pub id: u16,
    pub adv: f32,
}
pub struct Bitmap {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
    /// Emojinin kendi renkleri; öteki harflerde boştur, onlar yazının rengiyle basılır
    pub tint: Vec<[u8; 3]>,
}
impl Bitmap {
    pub fn ink(&self, i: usize, c: Rgba) -> Rgba { self.tint.get(i).map_or(c, |t| Rgba(t[0], t[1], t[2], c.3)) }
}

/// Her iş parçacığının kendi önbelleği vardır; ölçüm sırasında kilit beklenmez.
pub struct Shaper {
    pub fonts: Arc<Fonts>,
    glyphs: HashMap<(u16, char), Glyph, Build>,
    faces: HashMap<u16, Arc<Face>>,
    picks: HashMap<(Arc<str>, u16, bool), u16>,
    bitmaps: HashMap<(u16, u16, u32, u8), Arc<Bitmap>, Build>,
    /// Renkli basılacak harfler: (yüz, harfin sırası) → harf
    bright: HashMap<(u16, u16), char>,
    gen: u32,
    // ---- sayfanın kendi yazı tipleri ----
    web: Vec<WebFace>,
    made: Vec<Arc<Web>>,
    wish: HashMap<u16, Vec<usize>>,
    wanted: Vec<usize>,
    /// Sayfanın yazı tiplerinden birinin kalınlıktan başka ekseni var
    varied: bool,
    suits: HashMap<(Arc<str>, u16, bool, u16, Option<Arc<Axes>>), u16>,
    /// `ch` birimi: `0` harfinin yazı boyuna oranı
    zeros: HashMap<(Arc<str>, u16, bool), f32>,
    /// Harf çiftlerinin aralığı: yeri çiftten bulunan, dolunca büyümeyen küçük bir önbellek
    pairs: Vec<(u64, f32)>,
}

impl Shaper {
    pub fn new(fonts: Arc<Fonts>) -> Self {
        Self { fonts, glyphs: HashMap::default(), faces: HashMap::new(), picks: HashMap::new(), bitmaps: HashMap::default(), bright: HashMap::new(), gen: 0, web: vec![], made: vec![], wish: HashMap::new(), wanted: vec![], varied: false, suits: HashMap::new(), zeros: HashMap::new(), pairs: vec![] }
    }
    /// Önbellekleri boşaltır, sayfanın indirdiği yazı tiplerini korur
    pub fn slim(&mut self) {
        let web = std::mem::take(&mut self.web);
        *self = Self::new(self.fonts.clone());
        self.web = web;
    }
    /// Bırakılmış yüzlerin numaraları yeniden kullanılabilir; onlara ait her şey atılır
    fn purge(&mut self) {
        self.gen = self.fonts.gen.load(Relaxed);
        let dead: Vec<u16> = { let v = self.fonts.faces.read().unwrap(); self.faces.iter().filter(|(i, f)| !v.get(**i as usize).is_some_and(|x| x.as_ref().is_some_and(|x| Arc::ptr_eq(x, f)))).map(|x| *x.0).collect() };
        if dead.is_empty() { return }
        self.faces.retain(|i, _| !dead.contains(i));
        self.glyphs.retain(|k, g| !dead.contains(&k.0) && !dead.contains(&g.face));
        self.bitmaps.retain(|k, _| !dead.contains(&k.0));
        self.pairs.clear();
    }
    /// Sayfanın @font-face kuralları; değişmeyenlerin dosyası yeniden indirilmez
    /// true: sayfanın yazı tipleri değişti
    pub fn set_web(&mut self, l: Vec<FaceRule>) -> bool {
        if self.web.len() == l.len() && self.web.iter().zip(&l).all(|(a, b)| a.rule == *b) { return false }
        let mut old = std::mem::take(&mut self.web);
        // Aynı dosya başka adla da kullanılabilir (`FontFace.load()` sonra `fonts.add()`): yeniden indirilmez
        let got: Vec<(Vec<String>, Load)> = old.iter().filter_map(|w| match &w.load { Load::Ready(b, i, _) => Some((w.rule.urls.clone(), Load::Ready(b.clone(), i.clone(), vec![]))), Load::Asked => Some((w.rule.urls.clone(), Load::Asked)), _ => None }).collect();
        self.web = l.into_iter().map(|r| match old.iter().position(|w| w.rule == r) {
            Some(i) => old.swap_remove(i),
            None => { let load = got.iter().find(|g| g.0 == r.urls).map_or(Load::Idle, |g| match &g.1 { Load::Ready(b, i, _) => Load::Ready(b.clone(), i.clone(), vec![]), _ => Load::Asked }); WebFace { rule: r, load } }
        }).collect();
        self.repick();
        true
    }
    fn repick(&mut self) {
        (self.picks, self.wish, self.wanted) = (HashMap::new(), HashMap::new(), vec![]);
        self.made.clear();
        self.suits.clear();
        self.varied = self.web.iter().any(|w| matches!(&w.load, Load::Ready(b, ..) if ttf_parser::Face::parse(b, 0).is_ok_and(|f| f.variation_axes().into_iter().any(|a| a.tag != ttf_parser::Tag::from_bytes(b"wght")))));
    }
    /// Yazılarda geçen ama henüz indirilmemiş dosyaların adresleri
    pub fn wants(&mut self) -> Vec<Vec<String>> {
        let l = std::mem::take(&mut self.wanted);
        l.into_iter().filter_map(|i| { let w = self.web.get_mut(i)?; if !matches!(w.load, Load::Idle) { return None } w.load = Load::Asked; Some(w.rule.urls.clone()) }).collect()
    }
    /// Betiğin gördüğü yüzler, satır satır: adı, en ince ve en kalın hâli, eğik mi, durumu (0 istenmedi, 1 yolda, 2 hazır, 3 gelmedi)
    pub fn roll_call(&self) -> String {
        self.web.iter().map(|w| {
            let state = match &w.load { _ if w.rule.urls.is_empty() => 2, Load::Idle => 0, Load::Asked => 1, Load::Ready(..) => 2, Load::Bad => 3 };
            format!("{}\t{}\t{}\t{}\t{state}\n", w.rule.name, w.rule.weight.0, w.rule.weight.1, w.rule.italic as u8)
        }).collect()
    }
    /// Yazıda geçmese de indirilsin
    pub fn ask(&mut self, i: usize) { if i < self.web.len() && !self.web[i].rule.urls.is_empty() && !self.wanted.contains(&i) { self.wanted.push(i) } }
    pub fn arrived(&mut self, urls: &[String], got: Option<(Vec<u8>, Icons)>) {
        let got = got.map(|g| (Arc::new(g.0), g.1));
        for w in self.web.iter_mut().filter(|w| w.rule.urls == urls) { w.load = match &got { Some((b, i)) => Load::Ready(b.clone(), i.clone(), vec![]), None => Load::Bad } }
        self.repick();
    }
    /// Sahne bu yüzleri elinde tutar; pencere çizerken bırakılmasınlar
    pub fn held(&self) -> Vec<Arc<Web>> {
        self.made.iter().cloned().chain(self.web.iter().flat_map(|w| if let Load::Ready(_, _, l) = &w.load { l.iter().map(|x| x.1.clone()).collect() } else { vec![] })).collect()
    }
    /// İndirilen dosyanın bu kalınlıktaki yüzü
    fn instance(&mut self, i: usize, weight: u16, suit: Option<(f32, &Axes)>) -> Option<u16> {
        let w = self.web.get_mut(i)?;
        let Load::Ready(b, icons, made) = &mut w.load else { return None };
        let (lo, hi) = w.rule.weight;
        let at = weight.clamp(lo, hi);
        let fake = weight >= 600 && hi < 600;
        let mut f = Type::new(b.clone(), 0)?;
        // Yazı boyuna göre değişen harfler ("opsz") ve font-variation-settings; aralığın dışındaki değer uca çekilir
        let mut axes: Axes = suit.map_or(vec![], |(size, own)| f.font().variations().into_iter().filter_map(|a| {
            let tag = u32::from_be_bytes(a.tag);
            let v = own.iter().rev().find(|x| x.0 == tag).map(|x| x.1 as f32 / 1000.0).or((&a.tag == b"opsz" && !own.iter().any(|x| x.0 == 0)).then_some(size))?.clamp(a.min_value, a.max_value);
            (v != a.default_value || &a.tag == b"wght").then_some((tag, (v * 1000.0) as i32))
        }).collect());
        // Boydan boya küçük farklar için ayrı kesim açılmaz
        if made.len() > 24 { axes.clear() }
        let key = (if fake { at + 1 } else { at }, axes);
        if let Some(m) = made.iter().find(|m| m.0 == key) { return Some(m.1.id) }
        f.set(b"wght", at as f32);
        turn(&mut f, &key.1);
        let (units, asc, desc, gap) = metrics(&f)?;
        let m = self.fonts.put(Face { font: Arc::new(f), units, asc, desc, gap, fake, more: vec![], icons: icons.clone(), src: Src::Web(b.clone(), at, key.1.clone()), pairs: Default::default(), cols: Default::default() })?;
        made.push((key, m.clone()));
        Some(m.id)
    }
    /// Listede sayfanın kendi yazı tipi varsa: yüklenmiş parçalardan ve sistem yedeğinden bir yüz kurar
    fn compose(&mut self, family: &Arc<str>, weight: u16, italic: bool, suit: Option<(f32, &Axes)>) -> Option<u16> {
        let names: Vec<String> = crate::css::commas(family).into_iter().map(|n| n.trim().trim_matches(['"', '\'']).to_lowercase()).collect();
        if !names.iter().any(|n| self.web.iter().any(|w| w.rule.family == *n)) { return None }
        let (mut chain, mut wish, mut rest) = (vec![], vec![], vec![]);
        for n in &names {
            let far = |r: &FaceRule| {
                let (lo, hi) = r.weight;
                let d = if weight < lo { (lo - weight) * 2 - (weight >= 500) as u16 } else if weight > hi { (weight - hi) * 2 - (weight < 500) as u16 } else { 0 };
                (r.italic != italic, d)
            };
            let Some(best) = self.web.iter().filter(|w| w.rule.family == *n).map(|w| far(&w.rule)).min() else { rest.push(n.as_str()); continue };
            // Sonra yazılan kural önce gelir
            let l: Vec<usize> = (0..self.web.len()).rev().filter(|i| self.web[*i].rule.family == *n && far(&self.web[*i].rule) == best).collect();
            for i in l {
                if self.web[i].rule.urls.is_empty() { chain.extend(self.web[i].rule.local.iter().find_map(|n| self.fonts.query(n, weight, italic))); continue }
                match self.web[i].load { Load::Idle | Load::Asked => wish.push(i), Load::Ready(..) => chain.extend(self.instance(i, weight, suit)), Load::Bad => {} }
            }
        }
        chain.extend(self.fonts.pick(&rest.join(",").into(), weight, italic));
        let f = self.fonts.face(*chain.first()?);
        let m = self.fonts.put(Face { font: f.font.clone(), units: f.units, asc: f.asc, desc: f.desc, gap: f.gap, fake: f.fake, more: chain[1..].to_vec(), icons: f.icons.clone(), src: f.src.clone(), pairs: Default::default(), cols: Default::default() })?;
        let id = m.id;
        self.made.push(m);
        if !wish.is_empty() { self.wish.insert(id, wish); }
        Some(id)
    }
    /// Simge yazı tipinde "menu" gibi adları simgenin harfine çevirir; en uzun ad önce gelir
    pub fn sign(&mut self, face: u16, t: &str) -> Option<String> {
        let m = self.face(face).icons.clone()?;
        let (mut o, mut r, mut hit) = (String::new(), t, false);
        while let Some(c) = r.chars().next() {
            let n = (1..=m.1.min(r.len())).rev().find_map(|n| m.0.get(r.get(..n)?).map(|c| (n, *c)));
            hit |= n.is_some();
            let (n, c) = n.unwrap_or((c.len_utf8(), c));
            o.push(c);
            r = &r[n..];
        }
        hit.then_some(o)
    }
    pub fn face(&mut self, i: u16) -> &Arc<Face> {
        if self.gen != self.fonts.gen.load(Relaxed) { self.purge() }
        let f = &self.fonts;
        self.faces.entry(i).or_insert_with(|| f.face(i))
    }
    pub fn pick(&mut self, family: &Arc<str>, weight: u16, italic: bool) -> u16 {
        let key = (family.clone(), weight, italic);
        if let Some(i) = self.picks.get(&key) {
            return *i;
        }
        let i = if self.web.is_empty() { None } else { self.compose(family, weight, italic, None) }.or_else(|| self.fonts.pick(family, weight, italic)).unwrap_or(0);
        self.picks.insert(key, i);
        i
    }
    /// Biçimin yazı tipi: sayfanın değişken yazı tipleri varsa boyuna ve eksen ayarlarına göre seçilir
    pub fn suit(&mut self, s: &crate::style::Style) -> u16 {
        if !self.varied { return self.pick(&s.family, s.weight, s.italic) }
        let size = s.size.round().clamp(1.0, 400.0);
        let key = (s.family.clone(), s.weight, s.italic, size as u16, s.axes.clone());
        if let Some(i) = self.suits.get(&key) { return *i }
        let none = Axes::new();
        let i = self.compose(&s.family, s.weight, s.italic, Some((size, s.axes.as_deref().unwrap_or(&none)))).unwrap_or_else(|| self.pick(&s.family, s.weight, s.italic));
        self.suits.insert(key, i);
        i
    }
    pub fn zero(&mut self, family: &Arc<str>, weight: u16, italic: bool) -> f32 {
        let f = self.pick(family, weight, italic);
        let v = Some(self.glyph(f, '0').adv).filter(|v| *v > 0.0).unwrap_or(0.5);
        self.zeros.insert((family.clone(), weight, italic), v);
        v
    }
    /// Daha önce `zero` ile sorulmuş oran
    pub fn zeroed(&self, family: &Arc<str>, weight: u16, italic: bool) -> f32 { self.zeros.get(&(family.clone(), weight, italic)).copied().unwrap_or(0.5) }
    /// Yazı tipleri değişmiş olabilir: bilinen oranlar yeniden ölçülür
    pub fn rezero(&mut self) { for (f, w, i) in self.zeros.keys().cloned().collect::<Vec<_>>() { self.zero(&f, w, i); } }
    pub fn glyph(&mut self, face: u16, c: char) -> Glyph {
        if self.gen != self.fonts.gen.load(Relaxed) { self.purge() }
        if let Some(g) = self.glyphs.get(&(face, c)) {
            return *g;
        }
        let silent = matches!(c, '\u{200b}'..='\u{200f}' | '\u{ad}' | '\u{fe00}'..='\u{fe0f}' | '\u{2060}' | '\u{feff}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') || c.is_control();
        let look = if c == '\u{a0}' || c == '\u{202f}' { ' ' } else { c };
        let mut g = Glyph { face, id: 0, adv: 0.0 };
        if !silent {
            let mut take = |i: u16, me: &mut Self| {
                let f = me.face(i);
                let mut id = f.font.font().glyph_id(look);
                if let Some(n) = (look as u32).checked_sub(UNNAMED).filter(|n| id.0 == 0 && f.icons.is_some() && (*n as usize) < f.font.font().glyph_count()) { id = GlyphId(n as u16) }
                let ok = id.0 != 0;
                g = Glyph { face: i, id: id.0, adv: f.font.font().h_advance_unscaled(id) / f.units };
                ok
            };
            // Bu harfi taşıyan ve henüz indirilmemiş parça istenir
            let due = self.wish.get(&face).and_then(|l| l.iter().copied().find(|i| { let r = &self.web[*i].rule.ranges; r.is_empty() || r.iter().any(|r| (r.0..=r.1).contains(&(look as u32))) }));
            if let Some(i) = due.filter(|i| !self.wanted.contains(i)) { self.wanted.push(i) }
            // Emoji önce renkli aranır; sayfanın kendi yazı tipi ise olduğu gibi kullanılır
            let vivid = |me: &mut Self, take: &mut dyn FnMut(u16, &mut Self) -> bool| me.fonts.colored(look).and_then(|(id, n)| Some((me.fonts.open(id, 400)?, n))).is_some_and(|(i, n)| { me.bright.insert((i, n), look); take(i, me) });
            let first = emoji(look) && matches!(self.face(face).src, Src::Sys(..)) && vivid(self, &mut take);
            let found = first || take(face, self) || { let more = self.face(face).more.clone(); more.into_iter().any(|i| take(i, self)) };
            // Simge harfinin yazı tipi yoksa ya da yoldaysa yerine başka bir şekil konmaz
            if !found && matches!(look, '\u{e000}'..='\u{f8ff}') { g = Glyph { face, id: 0, adv: 1.0 } }
            else if !found {
                match self.fonts.cover(look, 400).filter(|_| !emoji(look) || !vivid(self, &mut take)) {
                    Some(i) => drop(take(i, self)),
                    None => if !vivid(self, &mut take) { take(face, self); },
                }
            }
        }
        self.glyphs.insert((face, c), g);
        g
    }
    /// Yan yana iki harfin arasına eklenen (çoğunlukla eksi) aralık, yazı boyuna oranla: "AV", "To"
    pub fn near(&mut self, a: Option<Glyph>, b: Glyph) -> f32 {
        const N: usize = 4096;
        let Some(a) = a.filter(|a| a.face == b.face && a.id != 0 && b.id != 0) else { return 0.0 };
        let key = (a.face as u64) << 32 | (a.id as u64) << 16 | b.id as u64;
        let at = (key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 52) as usize;
        if self.pairs.is_empty() { self.pairs = vec![(u64::MAX, 0.0); N] }
        if self.pairs[at].0 == key { return self.pairs[at].1 }
        let f = self.face(a.face).clone();
        let n = self.index(&f);
        let v = f.pair(n, a.id, b.id);
        // `face` o arada kapanan başka bir sayfanın yazı tiplerini atarken bu listeyi de boşaltmış olabilir
        if let Some(p) = self.pairs.get_mut(at) { *p = (key, v) }
        v
    }
    /// `n` harflik yazı kutusunun eni; `wide`: tek satırlık kutuda en geniş harfe de yer kalır
    pub fn cols(&mut self, face: u16, size: f32, n: f32, wide: bool) -> f32 {
        let f = self.face(face).clone();
        let index = self.index(&f);
        let (avg, most) = *f.cols.get_or_init(|| f.columns(index));
        // Tarayıcılar Linux'ta bu iki ölçüyü tam piksele yuvarlar
        let fit = |v: f32| if cfg!(target_os = "linux") { v.round() } else { v };
        fit(avg * size) * n + if wide { (fit(most * size) - fit(avg * size)).max(0.0) } else { 0.0 }
    }
    fn index(&self, f: &Face) -> u32 { match f.src { Src::Sys(id, _) => self.fonts.db.face(id).map_or(0, |f| f.index), Src::Web(..) => 0 } }
    /// Boşluğun iki yanındaki harflerle arasındaki aralık
    pub fn gap(&mut self, face: u16, a: Option<char>, b: Option<char>) -> f32 {
        let s = self.glyph(face, ' ');
        let a = a.map(|c| self.glyph(face, c));
        let l = self.near(a, s);
        l + b.map_or(0.0, |c| { let g = self.glyph(face, c); self.near(Some(s), g) })
    }
    pub fn width(&mut self, face: u16, size: f32, spacing: f32, s: &str) -> f32 {
        let (mut x, mut last) = (0.0, None);
        for c in s.chars() {
            let g = self.glyph(face, c);
            x += (g.adv + self.near(last, g)) * size + spacing;
            last = Some(g);
        }
        x
    }
    /// Yazı kutusundaki metnin satırları; `true` olanlar sığmadığı için bölünmüştür
    pub fn rows<'t>(&mut self, face: u16, size: f32, spacing: f32, t: &'t str, w: f32) -> Vec<(&'t str, bool)> {
        let mut o = vec![];
        for l in t.split('\n') {
            let (mut from, mut gap, mut x, mut since) = (0, 0, 0f32, 0f32);
            let mut prev = None;
            for (i, c) in l.char_indices() {
                let g = self.glyph(face, c);
                let a = (g.adv + self.near(prev.replace(g), g)) * size + spacing;
                if c == ' ' || c == '\t' { (x, since, gap) = (x + a, 0.0, i + 1); continue }
                if x + a > w && i > from {
                    // Sığmayan sözcük alt satıra iner, tek başına sığmayan sözcük ortasından bölünür
                    let (at, rest) = if gap > from { (gap, since) } else { (i, 0.0) };
                    o.push((&l[from..at], true));
                    (from, x) = (at, rest);
                }
                x += a;
                since += a;
            }
            o.push((&l[from..], false));
        }
        o
    }
    /// Yazının dış çizgisi (canvas için), taban çizgisi 0
    pub fn outline(&mut self, face: u16, px: f32, t: &str) -> Option<resvg::tiny_skia::Path> {
        use ab_glyph::OutlineCurve as C;
        let mut p = resvg::tiny_skia::PathBuilder::new();
        let (mut x, mut last) = (0.0, None);
        for c in t.chars() {
            let g = self.glyph(face, c);
            x += self.near(last.replace(g), g) * px;
            let f = self.face(g.face).clone();
            let k = px / f.units;
            let at = |p: &ab_glyph::Point| (x + p.x * k, -p.y * k);
            let mut last = None;
            for c in f.font.font().outline(GlyphId(g.id)).filter(|_| g.id != 0).into_iter().flat_map(|o| o.curves) {
                let (a, b) = match &c { C::Line(a, b) => (a, b), C::Quad(a, _, b) => (a, b), C::Cubic(a, _, _, b) => (a, b) };
                if last != Some((a.x, a.y)) { if last.is_some() { p.close() } let s = at(a); p.move_to(s.0, s.1) }
                last = Some((b.x, b.y));
                let e = at(b);
                match &c {
                    C::Line(..) => p.line_to(e.0, e.1),
                    C::Quad(_, m, _) => { let m = at(m); p.quad_to(m.0, m.1, e.0, e.1) }
                    C::Cubic(_, m, n, _) => { let (m, n) = (at(m), at(n)); p.cubic_to(m.0, m.1, n.0, n.1, e.0, e.1) }
                }
            }
            if last.is_some() { p.close() }
            x += g.adv * px;
        }
        p.finish()
    }
    /// Emoji: yazı tipindeki resim ya da renkli katmanlar SVG çizicisiyle büyükçe basılır, sonra ortalaması alınarak küçültülür
    fn vivid(&mut self, g: Glyph, c: char, px: f32) -> Option<Bitmap> {
        let Src::Sys(id, _) = self.face(g.face).src else { return None };
        let name = crate::page::html_escape(&self.fonts.db.face(id)?.families.first()?.0);
        let px = px.min(400.0);
        let k = (128.0 / px).ceil().clamp(1.0, 16.0) as usize;
        let (w, h) = ((g.adv * px).ceil() as usize + 2, (px * 1.5).ceil() as usize);
        let up = (px * 1.15).round() as i32;
        let z = k as f32;
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\"><text x=\"{z}\" y=\"{}\" font-family=\"{name}\" font-size=\"{}\">{c}</text></svg>", w * k, h * k, up as f32 * z, px * z);
        let big = crate::paint::decode(svg.as_bytes(), (w * k) as u32, (h * k) as u32, &self.fonts.db)?;
        let (mut a, mut tint) = (vec![0; w * h], vec![[0; 3]; w * h]);
        for y in 0..h {
            for x in 0..w {
                let mut s = [0u32; 4];
                for p in (0..k).flat_map(|j| &big[(y * k + j) * w * k + x * k..][..k]) {
                    for i in 0..3 { s[i] += p[i] as u32 * p[3] as u32 }
                    s[3] += p[3] as u32;
                }
                if s[3] > 0 { (a[y * w + x], tint[y * w + x]) = ((s[3] / (k * k) as u32) as u8, std::array::from_fn(|i| (s[i] / s[3]) as u8)) }
            }
        }
        a.iter().any(|v| *v > 0).then_some(Bitmap { x: -1, y: -up, w, h, a, tint })
    }
    pub fn bitmap(&mut self, g: Glyph, px: f32, sub: u8) -> Arc<Bitmap> {
        let key = (g.face, g.id, (px * 8.0) as u32, sub);
        if let Some(b) = self.bitmaps.get(&key) {
            return b.clone();
        }
        if self.bitmaps.len() > 6000 {
            self.bitmaps.clear();
        }
        if let Some(b) = self.bright.get(&(g.face, g.id)).copied().and_then(|c| self.vivid(g, c, px)) {
            let b = Arc::new(b);
            self.bitmaps.insert(key, b.clone());
            return b;
        }
        let f = self.face(g.face).clone();
        // ab_glyph ölçeği satır yüksekliğine göredir; em boyuna çevir
        let scale = px * f.font.font().height_unscaled() / f.units;
        let gl = GlyphId(g.id).with_scale_and_position(scale, ab_glyph::point(sub as f32 / 4.0, 0.0));
        let mut b = Bitmap { x: 0, y: 0, w: 0, h: 0, a: vec![], tint: vec![] };
        if let Some(o) = f.font.font().outline_glyph(gl) {
            let r = o.px_bounds();
            let (w, h) = (r.width().ceil().min(1200.0) as usize, r.height().ceil().min(1200.0) as usize);
            b = Bitmap { x: r.min.x as i32, y: r.min.y as i32, w, h, a: vec![0; w * h], tint: vec![] };
            o.draw(|x, y, c| {
                let i = y as usize * w + x as usize;
                if (x as usize) < w && i < b.a.len() {
                    b.a[i] = (c.clamp(0.0, 1.0) * 255.0) as u8;
                }
            });
        }
        if f.fake && b.w > 0 {
            // Sahte kalın: harfi bir piksel sağa kaydırıp üst üste bindir
            let w = b.w + 1;
            let mut a = vec![0u8; w * b.h];
            for y in 0..b.h {
                for x in 0..w {
                    let at = |x: usize| if x < b.w { b.a[y * b.w + x] } else { 0 };
                    a[y * w + x] = at(x).max(if x > 0 { at(x - 1) } else { 0 });
                }
            }
            (b.w, b.a) = (w, a);
        }
        let b = Arc::new(b);
        self.bitmaps.insert(key, b.clone());
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Emoji kendi renkleriyle basılır; yazının rakamı ve harfi emoji yazı tipinden alınmaz
    #[test]
    fn colour_emoji() {
        let fonts = Fonts::load();
        if fonts.colored('📱').is_none() { return }
        let mut sh = Shaper::new(fonts);
        let f = sh.pick(&"Arial".into(), 700, false);
        let g = sh.glyph(f, '🍎');
        assert!(g.id != 0 && g.adv > 0.5);
        let b = sh.bitmap(g, 20.0, 0);
        let red = (0..b.a.len()).filter(|i| b.a[*i] > 200 && b.tint[*i][0] as i32 - b.tint[*i][2] as i32 > 80).count();
        assert!(b.tint.len() == b.w * b.h && red > 40, "{red}");
        for c in ['1', 'a', '©'] { let g = sh.glyph(f, c); assert!(sh.bitmap(g, 20.0, 0).tint.is_empty(), "{c}") }
    }
    /// Başka bir sayfa kapanıp yazı tipini bırakırken yazı ölçülebilir
    #[test]
    fn fonts_leave_midway() {
        let fonts = Fonts::load();
        let mut sh = Shaper::new(fonts.clone());
        let f = sh.pick(&"Arial".into(), 400, false);
        let (a, v) = (sh.glyph(f, 'A'), sh.glyph(f, 'V'));
        let gap = sh.near(Some(a), v);
        let x = fonts.face(f);
        let web = fonts.put(Face { font: x.font.clone(), units: x.units, asc: x.asc, desc: x.desc, gap: x.gap, fake: x.fake, more: vec![], icons: x.icons.clone(), src: x.src.clone(), pairs: Default::default(), cols: Default::default() }).unwrap();
        sh.glyph(web.id, 'A');
        drop(web);
        let w = sh.glyphs[&(f, 'V')];
        assert!(sh.near(Some(w), a).is_finite());
        assert_eq!(sh.near(Some(a), v), gap);
    }
    /// Harf çiftlerinin aralığı ölçüye ve satır bölmeye aynı girer; boşluğun iki yanı da sayılır
    #[test]
    fn letter_pairs() {
        let mut sh = Shaper::new(Fonts::load());
        let f = sh.pick(&"Arial".into(), 400, false);
        let w = |sh: &mut Shaper, t: &str| sh.width(f, 100.0, 0.0, t);
        let (a, v, s) = (w(&mut sh, "A"), w(&mut sh, "V"), w(&mut sh, " "));
        let near = w(&mut sh, "AV") - a - v;
        // Arial ve Liberation Sans bu çifti yaklaştırır, bilgisayarda ikisi de yoksa aralık sıfır kalabilir
        assert!((-12.0..=0.0).contains(&near), "{near}");
        assert_eq!(near, w(&mut sh, "AV") - a - v);
        let gap = sh.gap(f, Some('A'), Some('V')) * 100.0;
        assert!((w(&mut sh, "A V") - a - s - v - gap).abs() < 0.01);
        assert_eq!(sh.rows(f, 100.0, 0.0, "AV", a + v + near + 0.1).len(), 1);
    }

    /// Swiper'ın ok yazı tipi (MIT, Vladimir Kharlampidi). Simgelerinin kendi harfi yok, harfleri de tek noktadan ibaret
    const ARROWS: &str = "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";

    #[test]
    fn signs_without_letters() {
        // Haber sitelerinde bu adres boşlukla başlar
        let got = unwrap(crate::page::data_url(&format!("data:application/font-woff;charset=utf-8;base64, {ARROWS}")).unwrap()).unwrap();
        let mut sh = Shaper::new(Fonts::load());
        let urls = vec!["oklar".to_string()];
        sh.set_web(vec![FaceRule { family: "oklar".into(), name: "oklar".into(), weight: (400, 400), italic: false, ranges: vec![], urls: urls.clone(), local: vec![] }]);
        sh.arrived(&urls, Some(got));
        let f = sh.pick(&"oklar".into(), 400, false);
        assert_eq!(sh.sign(f, "nex"), None);
        let t: Vec<char> = sh.sign(f, "next prev").unwrap().chars().collect();
        assert_eq!((t.len(), t[1]), (3, ' '));
        let (a, b) = (sh.glyph(f, t[0]), sh.glyph(f, t[2]));
        assert!(a.id != 0 && b.id != 0 && a.id != b.id && a.adv > 0.1, "{} {}", a.id, b.id);
        assert!(!sh.outline(f, 44.0, &t[0].to_string()).unwrap().is_empty());
    }
}
