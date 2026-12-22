// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Yazı tipleri: bulma, yedek yazı tipi seçimi, genişlik ölçümü ve harf çizimi.
use ab_glyph::{Font, FontVec, GlyphId, VariableFont};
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
    sync::{Arc, Mutex, RwLock},
};

pub struct Face {
    font: FontVec,
    units: f32,
    pub asc: f32,
    pub desc: f32,
    /// Kalın kesimi olmayan yazı tipinde harfler bir piksel kalınlaştırılır
    pub fake: bool,
}

pub struct Fonts {
    pub db: Arc<fontdb::Database>,
    faces: RwLock<Vec<Arc<Face>>>,
    byid: Mutex<HashMap<(fontdb::ID, u16), u16>>,
    names: Mutex<HashMap<(Arc<str>, u16, bool), u16>>,
}

const SANS: [&str; 5] = ["Arial", "Helvetica Neue", "Liberation Sans", "Noto Sans", "DejaVu Sans"];
const UI: [&str; 6] = ["Segoe UI", "SF Pro Text", "Helvetica Neue", "Inter", "Noto Sans", "DejaVu Sans"];
const SERIF: [&str; 5] = ["Times New Roman", "Georgia", "Liberation Serif", "Noto Serif", "DejaVu Serif"];
const MONO: [&str; 5] = ["Consolas", "Cascadia Mono", "Menlo", "Liberation Mono", "DejaVu Sans Mono"];
const REST: [&str; 14] = [
    "Segoe UI", "Segoe UI Symbol", "Segoe UI Emoji", "Arial", "Microsoft YaHei", "Yu Gothic", "Malgun Gothic", "Nirmala UI", "Leelawadee UI", "DejaVu Sans", "Noto Sans CJK SC", "Droid Sans Fallback", "Noto Sans Symbols2", "Symbola",
];

impl Fonts {
    pub fn load() -> Arc<Self> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(Self { db: Arc::new(db), faces: RwLock::default(), byid: Mutex::default(), names: Mutex::default() })
    }
    pub fn face(&self, i: u16) -> Arc<Face> {
        self.faces.read().unwrap()[i as usize].clone()
    }
    fn open(&self, id: fontdb::ID, weight: u16) -> Option<u16> {
        if let Some(i) = self.byid.lock().unwrap().get(&(id, weight)) {
            return Some(*i);
        }
        let mut f = self.db.with_face_data(id, |d, i| FontVec::try_from_vec_and_index(d.to_vec(), i).ok())??;
        let own = self.db.face(id).map_or(400, |f| f.weight.0);
        // Tek dosyada bütün kalınlıkları taşıyan (değişken) yazı tipleri
        let var = f.set_variation(b"wght", weight as f32);
        let units = f.units_per_em().filter(|u| *u > 0.0)?;
        let (mut a, mut d) = (f.ascent_unscaled() / units, -f.descent_unscaled() / units);
        if !(a + d).is_finite() || a + d <= 0.1 || a + d > 4.0 {
            (a, d) = (0.93, 0.25);
        }
        let mut v = self.faces.write().unwrap();
        v.push(Arc::new(Face { font: f, units, asc: a, desc: d, fake: weight >= 600 && own < 600 && !var }));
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
        let has = |id| self.db.with_face_data(id, |d, i| ttf_parser::Face::parse(d, i).is_ok_and(|f| f.glyph_index(c).is_some_and(|g| f.glyph_bounding_box(g).is_some()))).unwrap_or(false);
        let named = REST.iter().filter_map(|n| self.db.query(&fontdb::Query { families: &[fontdb::Family::Name(n)], weight: fontdb::Weight(weight), ..Default::default() }));
        let id = named.into_iter().find(|id| has(*id)).or_else(|| self.db.faces().map(|f| f.id).find(|id| has(*id)))?;
        self.open(id, weight)
    }
    pub fn pick(&self, family: &Arc<str>, weight: u16, italic: bool) -> Option<u16> {
        let key = (family.clone(), weight, italic);
        if let Some(i) = self.names.lock().unwrap().get(&key) {
            return Some(*i);
        }
        let mut hit = None;
        for f in crate::css::commas(family).into_iter().chain(["sans-serif"]) {
            let f = f.trim_matches(['"', '\'']);
            let list: &[&str] = match f.to_ascii_lowercase().as_str() {
                "sans-serif" | "ui-sans-serif" => &SANS,
                "system-ui" => &UI,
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
}

/// Her iş parçacığının kendi önbelleği vardır; ölçüm sırasında kilit beklenmez.
pub struct Shaper {
    pub fonts: Arc<Fonts>,
    glyphs: HashMap<(u16, char), Glyph, Build>,
    faces: HashMap<u16, Arc<Face>>,
    picks: HashMap<(Arc<str>, u16, bool), u16>,
    bitmaps: HashMap<(u16, u16, u32, u8), Arc<Bitmap>, Build>,
}

impl Shaper {
    pub fn new(fonts: Arc<Fonts>) -> Self {
        Self { fonts, glyphs: HashMap::default(), faces: HashMap::new(), picks: HashMap::new(), bitmaps: HashMap::default() }
    }
    pub fn face(&mut self, i: u16) -> &Arc<Face> {
        let f = &self.fonts;
        self.faces.entry(i).or_insert_with(|| f.face(i))
    }
    pub fn pick(&mut self, family: &Arc<str>, weight: u16, italic: bool) -> u16 {
        let key = (family.clone(), weight, italic);
        if let Some(i) = self.picks.get(&key) {
            return *i;
        }
        let i = self.fonts.pick(family, weight, italic).unwrap_or(0);
        self.picks.insert(key, i);
        i
    }
    pub fn glyph(&mut self, face: u16, c: char) -> Glyph {
        if let Some(g) = self.glyphs.get(&(face, c)) {
            return *g;
        }
        let silent = matches!(c, '\u{200b}'..='\u{200f}' | '\u{ad}' | '\u{fe00}'..='\u{fe0f}' | '\u{2060}' | '\u{feff}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') || c.is_control();
        let look = if c == '\u{a0}' || c == '\u{202f}' { ' ' } else { c };
        let mut g = Glyph { face, id: 0, adv: 0.0 };
        if !silent {
            let mut take = |i: u16, me: &mut Self| {
                let f = me.face(i);
                let id = f.font.glyph_id(look);
                let ok = id.0 != 0;
                g = Glyph { face: i, id: id.0, adv: f.font.h_advance_unscaled(id) / f.units };
                ok
            };
            if !take(face, self) {
                match self.fonts.cover(look, 400) {
                    Some(i) => drop(take(i, self)),
                    None => drop(take(face, self)),
                }
            }
        }
        self.glyphs.insert((face, c), g);
        g
    }
    pub fn width(&mut self, face: u16, size: f32, spacing: f32, s: &str) -> f32 {
        s.chars().map(|c| self.glyph(face, c).adv * size + spacing).sum()
    }
    pub fn bitmap(&mut self, g: Glyph, px: f32, sub: u8) -> Arc<Bitmap> {
        let key = (g.face, g.id, (px * 8.0) as u32, sub);
        if let Some(b) = self.bitmaps.get(&key) {
            return b.clone();
        }
        if self.bitmaps.len() > 6000 {
            self.bitmaps.clear();
        }
        let f = self.face(g.face).clone();
        // ab_glyph ölçeği satır yüksekliğine göredir; em boyuna çevir
        let scale = px * f.font.height_unscaled() / f.units;
        let gl = GlyphId(g.id).with_scale_and_position(scale, ab_glyph::point(sub as f32 / 4.0, 0.0));
        let mut b = Bitmap { x: 0, y: 0, w: 0, h: 0, a: vec![] };
        if let Some(o) = f.font.outline_glyph(gl) {
            let r = o.px_bounds();
            let (w, h) = (r.width().ceil().min(1200.0) as usize, r.height().ceil().min(1200.0) as usize);
            b = Bitmap { x: r.min.x as i32, y: r.min.y as i32, w, h, a: vec![0; w * h] };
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
