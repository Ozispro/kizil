// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Yerleşim: stil ağacından kutu ağacı kurar, her kutunun yerini ve boyunu hesaplar.
use crate::dom::Embed;
use crate::{
    css::{Env, Len, Rgba},
    dom::{Data, Dom, Id},
    style::*,
    text::Shaper,
};
use std::{collections::HashMap, sync::Arc};
#[path = "mat.rs"]
mod mat;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Block,
    Flex,
    Grid,
    Table,
    Row,
    Cell,
    /// Resim: anahtar
    Image(Arc<str>),
    /// Form öğesi ya da içeriği olmayan gömülü öğe
    Control,
    /// Formül öğesi (`mat.rs`) ya da okunuşuyla birlikte yazılan harfler
    Math,
}

#[derive(Debug, Clone)]
pub enum Inl {
    Text(String, Arc<Style>, Id),
    Br(Arc<Style>),
    Atom(usize),
    Open(Arc<Style>, Id),
    Close,
}

#[derive(Debug, Clone)]
pub enum Frag {
    /// (x, taban çizgisi, genişlik)
    Text { x: f32, base: f32, w: f32, text: String, s: Arc<Style>, node: Id },
    Box { x: f32, y: f32, w: f32, h: f32, s: Arc<Style>, node: Id, first: bool, last: bool },
}

/// Bundan az çocuklu kutu parça parça değil bütünüyle yeniden kurulur. Sınamada o yol küçük kutularla da denensin
const FEW: usize = if cfg!(test) { 1 } else { 4 };
/// Reklam engeli açıkken aynı sınır: boşalan reklam kutuları her kuruluşta yeniden aranır
const MANY: usize = if cfg!(test) { 1 } else { 16 };
#[cfg(test)]
pub static PATCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Üst ızgaradan alınan bölümler (eksi: boyu daha belli değil), aralarındaki boşluk, çizgilerin adları
type Cut = (Vec<f32>, f32, Vec<(usize, String)>);
#[derive(Debug, Clone)]
pub struct Bx {
    pub node: Option<Id>,
    pub s: Arc<Style>,
    pub k: Kind,
    pub kids: Vec<Bx>,
    pub inl: Vec<Inl>,
    pub frags: Vec<Frag>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// ilk ve son satırın taban çizgisi (kutunun üstünden)
    pub base: Option<(f32, f32)>,
    pub mark: Option<(Option<String>, Arc<str>)>,
    /// `subgrid`: üst ızgaranın bu öğeye düşen sütunları ve satırları, aralarındaki boşluklarla
    cut: Option<Box<(Option<Cut>, Option<Cut>)>>,
    /// `subgrid`: içindekilerin satırlardan istedikleri; üst ızgara satırlarını bunlara göre ölçer
    asks: Vec<Need>,
    pub span: (usize, usize),
    /// Tablonun `<col>` öğelerinde yazılı genişlikler
    posts: Vec<Len>,
    /// Tablo başlığının üstte ve altta tuttuğu yer: çerçeve ve zemin onu kapsamaz
    pub caps: [f32; 2],
    pub label: Option<(String, bool)>,
    pub hint: Option<Rgba>,
    /// Üst katmandaki öğenin örtüsü
    pub back: Option<Arc<Style>>,
    /// Öğenin kutusu hangi biçimlerle kuruldu (`::before` gibi parçalarda ve adsız kutularda yok). Biçim ve içerik
    /// değişmedikçe kutu, içindekilerle birlikte sonraki yerleşimde olduğu gibi kullanılır
    made: Option<Arc<Look>>,
    /// Kutunun kurulması CSS sayaçlarına baktı ya da onları değiştirdi
    tally: bool,
    /// İçeride duran liste işaretinin yazısı
    inner: Option<String>,
    /// Flex/grid öğesi: içindeki boşluklar dışarı taşmaz
    fc: bool,
    size: Option<(f32, f32)>,
    /// `size` içinde yüzdeyle yazılmış resim boyu varsa hangi alan boyuna göre bulunduğu
    tied: Option<f32>,
    /// Resmin dosyasındaki piksellerin sayfadakine oranı (`srcset` içindeki `2x`)
    pub dense: f32,
    /// Izgaranın bulunan sütun genişlikleri ve satır boyları (`getComputedStyle` sorar)
    pub lines: Option<Box<(Vec<f32>, Vec<f32>)>>,
    /// Birleşen dikey boşluklar (bkz. `Layouter::seam`)
    seam: std::cell::Cell<Option<Seam>>,
    /// Ölçülerin geçerli olduğu yazı tipleri
    gen: u32,
    /// En son istenen ölçüler; içindekilerin şu an hangi ölçülere göre durduğu; daha önce sorulanların sonuçları
    want: Key,
    seen: Option<Key>,
    done: Vec<Done>,
    /// Tablo hücresinde içeriğin dikey hizalama için ne kadar indirildiği
    sunk: f32,
    /// Akıştaki yeri: göreli kayma ve konumlanma bunun üstüne hesaplanır
    spot: Option<(f32, f32)>,
    /// Göreli kaydırılmış satır içi parçaların asıl yerleri
    nudged: Vec<(usize, f32, f32)>,
    /// İçindekiler yerlerine oturdu; oturduğu alan ve sonucun bu alana bağlı olup olmadığı
    placed: bool,
    held: (f32, f32, f32, f32),
    hangs: bool,
    /// İçeriğin kutunun üstünden ulaştığı en alt nokta
    deep: f32,
    /// Görünen içeriğin kutunun köşesine göre ulaştığı en uzak yer
    pub reach: (f32, f32),
}
/// Üst ve alt boşluk; `cw`: sonuç yüzdeyle yazılmış bir ölçüye bağlıysa hangi en için bulunduğu; `sure`: yüzdeyle yazılmış bir boya bağlıysa üstünün boyu belli miydi; `bare`: içinden boşluk geçer
#[derive(Debug, Clone, Copy)]
struct Seam { gen: u32, cw: Option<f32>, sure: Option<bool>, top: f32, bot: f32, bare: bool }
/// (alanın eni, boyu, dayatılan en, boy); -1: belirsiz
type Key = [f32; 4];
/// Bir ölçüyle yapılmış yerleşimin sonucu; `left`: arkasında bıraktığı float'lar
#[derive(Debug, Clone)]
struct Done { key: Key, w: f32, h: f32, base: Option<(f32, f32)>, left: Vec<(i8, f32, f32, f32, f32)> }

impl Bx {
    /// Öğenin kutusu; yalnızca `on` içindeki öğelere inilir
    pub fn of(&self, n: Id, on: &std::collections::HashSet<Id>) -> Option<&Bx> {
        if self.node == Some(n) { return Some(self) }
        if self.node.is_some_and(|x| !on.contains(&x)) { return None }
        self.kids.iter().find_map(|k| k.of(n, on))
    }
    fn new(node: Option<Id>, s: Arc<Style>, k: Kind) -> Self {
        Bx { node, s, k, kids: vec![], inl: vec![], frags: vec![], x: 0.0, y: 0.0, w: 0.0, h: 0.0, base: None, mark: None, cut: None, asks: vec![], span: (1, 1), posts: vec![], caps: [0.0; 2], label: None, hint: None, back: None, made: None, tally: false, inner: None, fc: false, size: None, tied: None, dense: 1.0, lines: None, seam: Default::default(), gen: 0, want: [-1.0; 4], seen: None, done: vec![], sunk: 0.0, spot: None, nudged: vec![], placed: false, held: (0.0, 0.0, 0.0, 0.0), hangs: false, deep: 0.0, reach: (0.0, 0.0) }
    }
    /// İçeriği aşağı kaydırır
    fn sink(&mut self, d: f32) {
        if d == 0.0 { return }
        self.placed = false;
        self.kids.iter_mut().for_each(|c| { c.y += d; if let Some(s) = &mut c.spot { s.1 += d } });
        self.nudged.iter_mut().for_each(|n| n.2 += d);
        for f in &mut self.frags {
            match f { Frag::Text { base, .. } => *base += d, Frag::Box { y, .. } => *y += d }
        }
    }
    /// `<fieldset>`in adı hangi kutuda?
    pub fn legend(&self, d: &Dom) -> Option<usize> { self.kids.iter().position(|k| k.flow() && k.node.is_some_and(|n| d.tag(n) == "legend")) }
    /// İçinde kaydırılabilen kutu
    pub fn rolls(&self) -> bool {
        self.s.roll.0 || self.s.roll.1
    }
    pub fn out(&self) -> bool {
        matches!(self.s.pos, Pos::Absolute | Pos::Fixed)
    }
    fn flow(&self) -> bool {
        !self.out() && self.s.float == 0
    }
    /// Saklanan ölçüleri bırakır
    fn renew(&mut self) {
        (self.size, self.seen) = (None, None);
        self.done.clear();
    }
    /// İçindekiler, istenen ölçülere göre mi duruyor?
    fn settled(&self) -> bool { self.out() || self.seen == Some(self.want) }
    fn whole(&self) -> bool {
        self.kids.iter().all(|k| if self.k == Kind::Table && k.k == Kind::Row { k.kids.iter().all(|c| c.k != Kind::Cell || c.settled()) } else { k.settled() })
    }
    /// Yeniden yerleştirilecek: içindekiler akıştaki yerlerine döner
    fn loosen(&mut self) {
        self.placed = false;
        for k in &mut self.kids { if let Some(p) = k.spot.take() { (k.x, k.y) = p } }
    }
    /// Kendi float alanını kuran kutu
    fn root(&self) -> bool {
        !matches!(self.k, Kind::Block) || self.fc || self.s.clip || self.rolls() || self.s.float != 0 || self.out() || self.s.multicol != (0, None) || matches!(self.s.display, Display::FlowRoot | Display::InlineBlock | Display::Cell | Display::Caption)
    }
}

pub struct Natural {
    pub w: f32,
    pub h: f32,
    /// Boyunu söylemeyen SVG dosyası: yalnızca oranı belli, eni kabı belirler
    pub loose: bool,
}

/// Simge dosyası anahtarlarının öneki
pub const SPRITE: &str = "simge:";

/// Boşluktan sonraki ilk harf
fn ahead(it: &(impl Iterator<Item = char> + Clone)) -> Option<char> { it.clone().find(|c| !matches!(c, ' ' | '\n' | '\t' | '\r' | '\u{c}')).filter(|c| *c != '\0') }

pub struct Layouter<'a> {
    pub dom: &'a Dom,
    pub css: &'a Cascade,
    /// Son bölünen yazının satır sayısı ve satırların enden ne kadar dar bölüneceği
    pub rows: usize,
    pub trim: f32,
    pub looks: &'a mut Looks,
    /// Önceki yerleşimden kalan, yeniden kullanılabilecek kutular
    pub kept: HashMap<Id, Bx>,
    /// Hangi resmi hangi öğeler gösteriyor; başka öğelere bakan (`<use>`) simgeler
    pub shows: &'a mut HashMap<Arc<str>, std::collections::HashSet<Id>>,
    pub uses: &'a mut std::collections::HashSet<Id>,
    /// Yazı tipleri değişince artar: kutular kalır, ölçüleri yeniden hesaplanır
    pub gen: u32,
    /// Yalnızca ölçü soruluyor: içindekiler son yerlerine sonra oturur
    pub light: bool,
    /// İçindekilerin yüzdeyle yazılan boylarının tabanı (belirsizse -1) ve en son ölçünün buna bağlı çıkıp çıkmadığı
    pub tall: (f32, bool),
    /// Sıradaki ölçü, satır boyunca uzayan bir esnek öğe için
    pub grown: bool,
    /// Sayaçlara kaç kez dokunuldu
    pub tally: u32,
    pub sh: &'a mut Shaper,
    pub env: Env,
    /// Bir CSS pikseli ekranda kaç piksel
    pub dpr: f32,
    /// Yüklenmiş resimlerin gerçek boyutu
    pub images: &'a HashMap<Arc<str>, Natural>,
    /// `<img src>` → tam adres anahtarı
    pub key: &'a dyn Fn(&str) -> Arc<str>,
    /// Düzenlenen form değerleri
    pub values: &'a HashMap<Id, String>,
    pub dark: bool,
    pub dark_page: bool,
    pub budget: u32,
    /// Kötü niyetli iç içe yapıların işlemciyi kilitlemesini önleyen iş sınırı
    pub work: u32,
    pub tr: bool,
    pub wanted: Vec<Arc<str>>,
    /// <svg> öğeleri metne çevrilmeden, canlı çizilir
    pub live: bool,
    /// Reklam engelleyici açıksa
    pub ads: Option<crate::ads::Ads<'a>>,
    /// İnmiş simge dosyaları
    pub sprites: &'a HashMap<Arc<str>, Arc<Dom>>,
    /// CSS sayaçları ve kapsam bitince dönecek eski değerleri
    pub counts: HashMap<String, i32>,
    pub held: Vec<(String, Option<i32>)>,
}

#[derive(Default)]
struct Floats(Vec<(i8, f32, f32, f32, f32)>);
impl Floats {
    /// y..y+h aralığında kullanılabilir [sol, sağ]; yuvarlama payı kadar değmek çakışma sayılmaz
    fn band(&self, y: f32, h: f32, mut l: f32, mut r: f32) -> (f32, f32) {
        for (s, x0, y0, x1, y1) in &self.0 {
            if *y0 < y + h.max(1.0) - 0.02 && *y1 > y + 0.02 {
                if *s < 0 { l = l.max(*x1) } else { r = r.min(*x0) }
            }
        }
        (l, r)
    }
    fn clear(&self, y: f32, which: u8) -> f32 {
        self.0.iter().filter(|f| which & if f.0 < 0 { 1 } else { 2 } != 0).fold(y, |a, f| a.max(f.4))
    }
    /// En yakın alt sınır; satır sığmadığında oradan devam edilir
    fn next(&self, y: f32) -> Option<f32> {
        self.0.iter().map(|f| f.4).filter(|b| *b > y + 0.02).min_by(f32::total_cmp)
    }
}

/// Yazı satırının üstü ve altı, taban çizgisinden
fn row_of(base: f32, s: &Style) -> (f32, f32) { let lh = s.line_height(); let top = (base - lh / 2.0 - s.size * 0.35).round(); (top, top + lh) }
/// İçi başka sütuna taşabilen kutu
fn splits(k: &Bx) -> bool { matches!(k.k, Kind::Block) && !k.root() && !k.s.solid && (!k.inl.is_empty() || !k.kids.is_empty()) }
/// Sütunlara bölünürken bir arada kalan parçalar: yazı satırları ve bölünmeyen kutular
/// Üçüncüsü: 1 birden çok satırın ilki, 2 dört ve daha çok satırın sonuncusu
fn pieces(b: &Bx, y: f32, out: &mut Vec<(f32, f32, u8)>) {
    let mut rows: Vec<(f32, f32, u8)> = b.frags.iter().filter_map(|f| if let Frag::Text { base, s, .. } = f { let r = row_of(y + base, s); Some((r.0, r.1, 0)) } else { None }).collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.dedup_by(|a, b| a.0 < b.1 - 2.0 && { b.1 = b.1.max(a.1); true });
    let n = rows.len();
    if n > 1 { rows[0].2 = 1 }
    if n > 3 { rows[n - 1].2 = 2 }
    out.append(&mut rows);
   
    for k in b.kids.iter().filter(|k| k.flow()) { if splits(k) { pieces(k, y + k.y, out) } else if k.h > 0.0 { out.push((y + k.y, y + k.y + k.h, 0)) } }
}
/// Parçaları, başları `tops` olan sütunlara taşır. `at`: kutunun kendisinin durduğu sütun
fn spill(b: &mut Bx, y: f32, at: usize, tops: &[f32], step: f32) {
    let of = |y: f32| tops.iter().rposition(|t| y >= *t - 0.5).unwrap_or(0);
    let go = |i: usize| ((i as f32 - at as f32) * step, tops[at] - tops[i]);
    for f in &mut b.frags {
        match f {
            Frag::Text { x, base, s, .. } => { let d = go(of(row_of(y + *base, s).0)); (*x, *base) = (*x + d.0, *base + d.1) }
            Frag::Box { x, y: v, h, .. } => { let d = go(of(y + *v + *h * 0.3)); (*x, *v) = (*x + d.0, *v + d.1) }
        }
    }
    for k in &mut b.kids {
        let top = y + k.y;
        let i = of(top + 0.5);
        if splits(k) && of(top + k.h - 1.0) != i {
            spill(k, top, i, tops, step);
            // İçi değişti: bir dahaki yerleşimde baştan dizilir
            k.done.clear();
            k.seen = None;
        }
        let d = go(i);
        (k.x, k.y) = (k.x + d.0, k.y + d.1);
    }
}

/// `border-collapse: collapse`: komşu iki kenardan kalın olanı bir kez çizilir. Satırın ve tablonun kenarları da hücrelere geçer
fn fuse(b: &mut Bx) {
    type Edge = (f32, u8, Rgba);
    let edge = |s: &Style, i: usize| -> Edge { (s.border(i), s.bk[i], s.bc[i].unwrap_or(s.color)) };
    // Eşitlikte önce yazılan kazanır
    let best = |l: &[Edge]| l.iter().copied().reduce(|a, b| if b.0 > a.0 { b } else { a }).unwrap_or((0.0, 0, Rgba(0, 0, 0, 0)));
    let ts = b.s.clone();
    // Hangi yerde hangi hücre var: (satır, sütun) → (satırdaki kutu sırası)
    let mut at: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    let (mut cells, mut rows, mut wide) = (vec![], vec![], 0);
    for (i, r) in b.kids.iter().enumerate().filter(|(_, r)| r.k == Kind::Row) {
        let (y, mut x) = (rows.len(), 0);
        for (j, k) in r.kids.iter().enumerate().filter(|(_, k)| k.k == Kind::Cell && !k.out()) {
            while at.contains_key(&(y, x)) { x += 1 }
            if x + k.span.0 > 1000 { break }
            for v in y..y + k.span.1.min(1000) { for u in x..x + k.span.0 { at.insert((v, u), (i, j)); } }
            cells.push((i, j, x, y, k.span.0, k.span.1));
            x += k.span.0;
            wide = wide.max(x);
        }
        rows.push(i);
    }
    let high = rows.len();
    let row = |b: &Bx, y: usize, i: usize| rows.get(y).map_or((0.0, 0, Rgba(0, 0, 0, 0)), |r| edge(&b.kids[*r].s, i));
    let new: Vec<_> = cells.iter().map(|&(i, j, x, y, n, m)| {
        let s = &b.kids[i].kids[j].s;
        let (right, low) = (x + n, (y + m).min(high));
        let none = (0.0, 0, Rgba(0, 0, 0, 0));
        // İçerideki çizgi soldaki ve üstteki hücrenindir
        let top = if y == 0 { best(&[edge(s, 0), row(b, 0, 0), edge(&ts, 0)]) } else { none };
        let left = if x == 0 { best(&[edge(s, 3), row(b, y, 3), edge(&ts, 3)]) } else { none };
        let near = |p: Vec<(usize, usize)>, side: usize| { let mut l = vec![]; for q in p { if let Some((i, j)) = at.get(&q) { l.push(edge(&b.kids[*i].kids[*j].s, side)) } } best(&l) };
        let r = if right >= wide { best(&[edge(s, 1), row(b, y, 1), edge(&ts, 1)]) } else { best(&[edge(s, 1), near((y..low).map(|v| (v, right)).collect(), 3)]) };
        let d = if low >= high { best(&[edge(s, 2), row(b, low - 1, 2), edge(&ts, 2)]) } else { best(&[edge(s, 2), near((x..right).map(|u| (low, u)).collect(), 0), row(b, low - 1, 2), row(b, low, 0)]) };
        [top, r, d, left]
    }).collect();
    for ((i, j, ..), e) in cells.iter().zip(new) {
        let k = &mut b.kids[*i].kids[*j];
        if (0..4).all(|i| { let o = edge(&k.s, i); o.0 == e[i].0 && (o.0 == 0.0 || o == e[i]) }) { continue }
        let s = Arc::make_mut(&mut k.s);
        for i in 0..4 { (s.bw[i], s.bs[i], s.bk[i], s.bc[i]) = (e[i].0, e[i].0 > 0.0, e[i].1, Some(e[i].2)) }
        k.renew();
    }
    for i in rows { if b.kids[i].s.bs != [false; 4] { Arc::make_mut(&mut b.kids[i].s).bs = [false; 4] } }
    let s = Arc::make_mut(&mut b.s);
    if high > 0 { s.bs = [false; 4] }
    s.p = [const { crate::css::ZERO }; 4];
}

/// Resim seçerken bakılanlar: sayfanın ölçüleri, görünümü ve bir CSS pikselinin ekrandaki boyu
#[derive(Clone, Copy)]
pub struct View { pub env: Env, pub dark: bool, pub k: f32 }

const KNOWN: &[&str] = &["image/jpeg", "image/jpg", "image/pjpeg", "image/png", "image/apng", "image/gif", "image/webp", "image/svg+xml", "image/bmp", "image/x-icon", "image/vnd.microsoft.icon"];
fn known(t: &str) -> bool { let t = t.split(';').next().unwrap_or("").trim().to_ascii_lowercase(); t.is_empty() || KNOWN.contains(&&*t) }
/// `<picture>` içindeki resmin koşulları tutan kaynakları, sırayla
pub fn sources<'a>(d: &'a Dom, n: Id, m: crate::css::Media) -> impl Iterator<Item = Id> + 'a {
    let p = d.nodes[n].parent.filter(|p| d.tag(*p) == "picture");
    p.into_iter().flat_map(move |p| d.elem_kids(p).take_while(move |k| *k != n)).filter(move |s| d.tag(*s) == "source" && d.attr(*s, "srcset").is_some() && known(d.attr(*s, "type").unwrap_or("")) && d.attr(*s, "media").is_none_or(|q| crate::css::media(q, m)))
}
/// Resmin yükleneceği adres ve yoğunluğu: iki kat yoğun dosya yarı boyunda görünür. `<picture>`, `srcset` ve `sizes`
/// arasından ekrana yeten en küçük dosya seçilir; hem görüntü doğru olur hem bellek boşa gitmez
pub fn img_pick(d: &Dom, n: Id, v: View) -> Option<(String, f32)> {
    let mask = |s: &str| s.starts_with("data:") && s.len() < 200;
    let src = d.attr(n, "src").map(str::trim).filter(|s| !s.is_empty());
    let m = crate::css::Media { w: v.env.vw, h: v.env.vh, dark: v.dark };
    for s in sources(d, n, m) {
        if let Some(r) = d.attr(s, "srcset").and_then(|set| from_set(set, d.attr(s, "sizes"), None, v)).filter(|r| !mask(&r.0)) { return Some(r) }
    }
    if let Some(r) = d.attr(n, "srcset").and_then(|set| from_set(set, d.attr(n, "sizes"), src.filter(|s| !mask(s)), v)).filter(|r| !mask(&r.0)) { return Some(r) }
    // Tembel yüklenen resimler gerçek adresi başka öznitelikte taşır
    src.filter(|s| !mask(s)).or_else(|| ["data-src", "data-original", "data-lazy-src"].iter().find_map(|a| d.attr(n, a))).map(|s| (s.to_string(), 1.0))
        .or_else(|| d.attr(n, "data-srcset").and_then(|s| from_set(s, d.attr(n, "data-sizes").or(d.attr(n, "sizes")), None, v)))
        .or_else(|| src.map(|s| (s.to_string(), 1.0)))
}
fn from_set(set: &str, sizes: Option<&str>, src: Option<&str>, v: View) -> Option<(String, f32)> {
    let mut l: Vec<(&str, f32)> = vec![];
    let (mut r, mut wide, mut size) = (set, false, None);
    loop {
        r = r.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        if r.is_empty() || l.len() > 200 { break }
        let e = r.find(|c: char| c.is_ascii_whitespace()).unwrap_or(r.len());
        let (url, rest) = r.split_at(e);
        let own = url.trim_end_matches(',');
        // Adres virgülle bittiyse yoğunluğu yazılmamıştır
        let (desc, next) = if own.len() < url.len() { ("", rest) } else { let e = rest.find(',').unwrap_or(rest.len()); (rest[..e].trim(), &rest[e..]) };
        r = next;
        let (mut k, mut ok) = (1.0, !own.is_empty());
        for w in desc.split_ascii_whitespace() {
            let num = |s: &str| s.parse::<f32>().ok().filter(|v| *v > 0.0 && v.is_finite());
            if let Some(x) = w.strip_suffix('x') { match num(x) { Some(x) => k = x, None => ok = false } }
            else if let Some(x) = w.strip_suffix('w') { match num(x) { Some(x) => { wide = true; k = x / *size.get_or_insert_with(|| slot(sizes, v)) }, None => ok = false } }
            else if !w.ends_with('h') { ok = false }
        }
        if ok && !l.iter().any(|x| x.1 == k) { l.push((own, k)) }
    }
    if let Some(s) = src.filter(|_| !wide && !l.iter().any(|x| x.1 == 1.0)) { l.push((s, 1.0)) }
    l.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut i = 0;
    while i + 1 < l.len() {
        let (a, b) = (l[i].1, l[i + 1].1);
        if b >= v.k {
            if v.k <= 1.0 && v.k > a || v.k >= (a * b).sqrt() { i += 1 }
            break;
        }
        i += 1;
    }
    l.get(i).map(|x| (x.0.to_string(), x.1))
}
/// `sizes`: resmin sayfada kaplayacağı en
fn slot(sizes: Option<&str>, v: View) -> f32 {
    let m = crate::css::Media { w: v.env.vw, h: v.env.vh, dark: v.dark };
    for x in crate::css::commas(sizes.unwrap_or("")) {
        let w = crate::css::words(x);
        let Some((last, q)) = w.split_last() else { continue };
        if !q.is_empty() && !crate::css::media(&q.join(" "), m) { continue }
        if last.eq_ignore_ascii_case("auto") { break }
        if let Some(p) = crate::css::len(last).and_then(|l| l.px(16.0, None, Env { rem: 16.0, ..v.env })).filter(|p| *p >= 0.0) { return p.max(1.0) }
    }
    v.env.vw.max(1.0)
}

fn join(a: f32, b: f32) -> f32 {
    if a >= 0.0 && b >= 0.0 { a.max(b) } else if a < 0.0 && b < 0.0 { a.min(b) } else { a + b }
}

struct Piece {
    k: P,
    x: f32,
    w: f32,
    /// taban çizgisinin üstü ve altı
    a: f32,
    d: f32,
    shift: f32,
}
enum P {
    Word(String, Arc<Style>, Id),
    Space(Arc<Style>, Id),
    Atom(usize),
    Open(Arc<Style>, Id),
    Close,
}

impl Layouter<'_> {
    fn view(&self) -> View { View { env: self.env, dark: self.dark, k: self.dpr } }
    fn px(&self, s: &Style, l: &Len, base: Option<f32>) -> Option<f32> {
        let env = if l.zero() { Env { ch: self.sh.zeroed(&s.family, s.weight, s.italic), ..self.env } } else { self.env };
        l.px(s.size, base, env).filter(|v| v.is_finite()).map(|v| v.clamp(-1e6, 1e6))
    }
    fn or0(&self, s: &Style, l: &Len, base: f32) -> f32 {
        self.px(s, l, Some(base)).unwrap_or(0.0)
    }
    /// [üst, sağ, alt, sol] dolgu + kenarlık
    fn edges(&self, s: &Style, cw: f32) -> [f32; 4] {
        std::array::from_fn(|i| self.or0(s, &s.p[i], cw).max(0.0) + s.border(i))
    }

    // ---- kutu ağacı ----

    /// Kutu ağacı. `old`: önceki yerleşimin ağacı; değişmeyen bölümleri olduğu gibi yeni ağaca geçer
    pub fn tree(&mut self, old: Option<Bx>) -> Bx {
        // Kutu ağacı kurulurken belge değişmez
        let _steady = crate::css::Steady::new();
        let html = self.dom.nodes[0].kids.iter().copied().find(|k| self.dom.is_elem(*k)).unwrap_or(0);
        let base = self.looks.root(false);
        let mut look = self.looks.get(self.css, self.dom, html, &base);
        // Sayfa koyu görünümü desteklediğini söylüyorsa varsayılan renkler de koyu olur
        let meta = self.dom.elem_kids(html).flat_map(|h| self.dom.elem_kids(h)).filter(|k| self.dom.tag(*k) == "meta" && self.dom.attr(*k, "name") == Some("color-scheme")).find_map(|k| self.dom.attr(k, "content").map(|c| c.contains("light") as u8 | (c.contains("dark") as u8) << 1)).unwrap_or(0);
        let sc = if look.s.scheme > 0 { look.s.scheme } else { meta };
        if sc == 2 || sc == 3 && self.dark {
            self.dark_page = true;
            let base = self.looks.root(true);
            look = self.looks.get(self.css, self.dom, html, &base);
        }
        self.env.rem = look.s.size;
        if let Some(o) = old {
            if self.looks.clean(html) && o.made.as_ref().is_some_and(|m| m.same(&look)) { return o }
            self.open(o);
        }
        let mut s = look.s.clone();
        if s.display == Display::Inline || s.display == Display::None { Arc::make_mut(&mut s).display = Display::Block }
        let kind = if s.display == Display::Flex { Kind::Flex } else if s.display == Display::Grid { Kind::Grid } else { Kind::Block };
        let flex = matches!(kind, Kind::Flex | Kind::Grid);
        let mut b = Bx::new(Some(html), s.clone(), kind);
        b.made = Some(look);
        // Sayfanın kökü: içindekilerin dikey boşluğu dışına taşmaz
        b.fc = true;
        let kids = self.children(html, &s, None, None, 0, flex);
        self.fill(&mut b, kids);
        // <html> kendi taşmasını belirtmemişse gövdenin kaydırması da sayfanındır (YouTube: `body{overflow-y:scroll}`); belirtmişse gövde içinde kaydırılan bir kutudur
        if b.rolls() || b.s.clip { let s = Arc::make_mut(&mut b.s); (s.roll, s.clip) = ((false, false), false) }
        let still = !s.scroll && !s.clip;
        for k in b.kids.iter_mut().filter(|k| k.node.is_some_and(|n| self.dom.tag(n) == "body")) {
            // Sayfanın olan kırpma da gövdeyi kesmez: boyu ekran kadar olan gövdeden taşan içerik kaydırılır
            let (roll, clip) = k.made.as_ref().filter(|_| !still).map_or(((false, false), false), |m| (m.s.roll, m.s.clip));
            if k.s.roll != roll || k.s.clip != clip { let s = Arc::make_mut(&mut k.s); (s.roll, s.clip) = (roll, clip); k.renew() }
        }
        b
    }
    /// Kutunun içindekiler tek tek yeniden kullanılmak üzere ayrılır
    fn open(&mut self, b: Bx) {
        for k in b.kids { match k.node.filter(|_| k.made.is_some()) { Some(n) => { self.kept.insert(n, k); } None => self.open(k) } }
    }
    /// Öğenin önceki kutusu hâlâ geçerliyse o. `inner`: içeride duran liste işareti; `flex`: esnek bir kutunun içinde
    fn keep(&mut self, n: Id, look: &Arc<Look>, inner: &Option<String>, flex: bool, depth: u32) -> Option<Bx> {
        let mut b = self.kept.remove(&n)?;
        // Form öğesinin yazısının rengi başka bir kuraldan (`::placeholder`) gelir: kuralları değiştiyse yeniden kurulur
        let same = |m: &Arc<Look>| if b.k == Kind::Control { Arc::ptr_eq(m, look) } else { m.same(look) };
        if !b.tally && b.fc == flex && b.made.as_ref().is_some_and(same) && b.inner == *inner && (self.looks.clean(n) || self.patch(n, &mut b, look, depth + 1)) { return Some(b) }
        self.open(b);
        None
    }

    fn count(&mut self, s: &Style) {
        if s.counts.is_some() { self.tally += 1 }
        for (n, v, reset) in s.counts.iter().flat_map(|c| c.iter()) {
            if *reset { let old = self.counts.insert(n.clone(), *v); self.held.push((n.clone(), old)) } else { let c = self.counts.entry(n.clone()).or_insert(0); *c = c.saturating_add(*v) }
        }
    }
    /// `flex`: çocuklar esnek bir kutunun doğrudan içine girecek
    fn children(&mut self, n: Id, s: &Arc<Style>, before: Option<Arc<Style>>, after: Option<Arc<Style>>, depth: u32, flex: bool) -> Vec<Node> {
        let mut out = vec![];
        if depth > 230 {
            return out;
        }
        let pseudo = |me: &mut Self, p: Arc<Style>, out: &mut Vec<Node>| {
            me.count(&p);
            let t = p.content_str.clone().unwrap_or_default().to_string();
            if t.split('\u{1}').skip(1).step_by(2).any(|x| !x.starts_with('\u{3}')) { me.tally += 1 }
            let t = if t.contains('\u{1}') { t.split('\u{1}').enumerate().map(|(i, x)| if i % 2 == 0 { x.to_string() } else { 
                let mut p = x.split('\u{2}');
                if let Some(x) = x.strip_prefix('\u{3}') { let (k, no) = x.split_once('\u{2}').unwrap_or((x, "")); return me.dom.attr(n, &k.to_ascii_lowercase()).unwrap_or(no).to_string() }
                let (n, k, sep) = (p.next().unwrap_or(""), p.next().unwrap_or("decimal"), p.next().unwrap_or(""));
                // counters(): dıştaki listelerin sayıları da yazılır
                let mut v: Vec<i32> = if sep.is_empty() { vec![] } else { me.held.iter().filter(|h| h.0 == n).filter_map(|h| h.1).collect() };
                v.push(me.counts.get(n).copied().unwrap_or(0));
                v.into_iter().map(|v| crate::style::counter(k, v)).collect::<Vec<_>>().join(sep)
            }).collect() } else { t };
            let inner = if t.is_empty() { vec![] } else { vec![Node::Text(t, p.clone(), n)] };
            me.wrap(n, p, inner, out, None);
        };
        // Bu öğenin içinde sıfırlanan sayaçlar çıkışta eski değerine döner
        let held = self.held.len();
        if let Some(b) = before {
            pseudo(self, b, &mut out);
        }
        let mut no = numbering(self.dom, n);
        for k in self.dom.flat(n) {
            if self.budget == 0 {
                break;
            }
            self.child(n, s, k, &mut no, depth, flex, &mut out);
        }
        if let Some(a) = after {
            pseudo(self, a, &mut out);
        }
        for (n, v) in self.held.split_off(held).into_iter().rev() {
            match v { Some(v) => self.counts.insert(n, v), None => self.counts.remove(&n) };
        }
        out
    }

    /// Tek çocuk. `at`: sıradaki liste numarası ve artışı
    #[allow(clippy::too_many_arguments)]
    fn child(&mut self, n: Id, s: &Arc<Style>, k: Id, at: &mut (i32, i32), depth: u32, flex: bool, out: &mut Vec<Node>) {
        self.budget -= 1;
        match &self.dom.nodes[k].data {
            // Kapalı <details> içindeki çıplak yazı da gizlidir
            Data::Text(_) if self.dom.tag(n) == "details" && self.dom.attr(n, "open").is_none() => {}
            Data::Text(t) => out.push(Node::Text(t.clone(), s.clone(), n)),
            Data::Elem { tag, .. } => {
                let tag = tag.clone();
                if tag == "br" {
                    let own = self.looks.get(self.css, self.dom, k, s).s.clone();
                    if own.display == Display::None { return }
                    // `<br clear=all>`: sonraki satır yandaki resmin altından başlar
                    let mut t = s.clone();
                    if t.clear != own.clear { Arc::make_mut(&mut t).clear = own.clear }
                    out.push(Node::Br(t));
                    return;
                }
                if tag == "wbr" {
                    out.push(Node::Text("\u{200b}".into(), s.clone(), n));
                    return;
                }
                let look = self.looks.get(self.css, self.dom, k, s);
                let st = look.s.clone();
                if st.zero() { self.sh.zero(&st.family, st.weight, st.italic); }
                if st.display == Display::None {
                    return;
                }
                let mut mark = None;
                if st.display == Display::ListItem {
                    if let Some(v) = self.dom.attr(k, "value").and_then(|v| v.parse().ok()) {
                        at.0 = v;
                    }
                    if &*st.list != "none" { mark = Some(marker(&st.list, at.0)) }
                    at.0 = at.0.saturating_add(at.1);
                }
                let inner = mark.as_ref().filter(|_| st.list_inside).map(|m| m.clone().unwrap_or("•".into()) + "\u{a0}");
                if let Some(mut b) = self.keep(k, &look, &inner, flex, depth) {
                    if let Some(m) = mark.filter(|_| !st.list_inside) { b.mark = Some((m, st.list.clone())) }
                    out.push(Node::Box(b));
                    return;
                }
                if self.ads.as_ref().is_some_and(|a| a.gone(self.dom, k, &|i| img_pick(self.dom, i, self.view()).map(|s| (self.key)(&s.0)))) {
                    return;
                }
                let tally = self.tally;
                self.count(&st);
                if let Some(mut b) = self.special(k, &tag, &st) {
                    if b.k == Kind::Control && b.label.as_ref().is_some_and(|l| l.1) {
                        b.hint = self.css.hint(self.dom, k, &st);
                    }
                    (b.made, b.tally) = (Some(look), self.tally != tally);
                    out.push(Node::Box(b));
                    return;
                }
                let open = st.display == Display::Contents;
                let mut kids = self.children(k, &st, look.before.clone(), look.after.clone(), depth + 1, if open { flex } else { matches!(st.display, Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid) });
                if open {
                    out.append(&mut kids);
                    return;
                }
                let at = out.len();
                let st = if flex { st } else { self.outer(st, &mut kids) };
                self.wrap(k, st.clone(), kids, out, Some(look));
                if let Some(Node::Inline(.., t)) = out.get_mut(at) { *t = self.tally != tally }
                if let Some(Node::Box(b)) = out.get_mut(at) {
                    b.tally = self.tally != tally;
                    if self.dom.tops.iter().any(|t| t.0 == k) { b.back = self.css.backdrop(self.dom, k, &st).map(Arc::new) }
                    if let Some(t) = &inner {
                        let t = Inl::Text(t.clone(), st.clone(), k);
                        // İçi bloklardan oluşan satırda işaret kendi satırında durur
                        if b.inl.is_empty() && !b.kids.is_empty() {
                            let mut s = st.child();
                            (s.display, s.opacity) = (Display::Block, st.opacity);
                            let mut a = Bx::new(None, s.into(), Kind::Block);
                            a.inl.push(t);
                            b.kids.insert(0, a);
                        } else { b.inl.insert(0, t) }
                    } else if let Some(m) = mark {
                        b.mark = Some((m, st.list.clone()));
                    }
                    b.inner = inner;
                }
            }
            Data::Doc | Data::Comment(_) => {}
        }
    }
    /// İçinde yalnızca birkaç öğesi değişen kutu: değişenler yeniden kurulur, ötekiler yerinden oynamaz. Kutunun
    /// çocukları belgedekilerle bire bir eşleşmiyorsa false; o zaman bütünü yeniden kurulur
    fn patch(&mut self, n: Id, b: &mut Bx, look: &Arc<Look>, depth: u32) -> bool {
        let plain = matches!(b.k, Kind::Block | Kind::Flex | Kind::Grid) && b.inl.is_empty() && b.mark.is_none() && b.back.is_none() && look.before.is_none() && look.after.is_none();
        if depth > 220 || !plain || b.kids.len() < FEW || self.ads.is_some() && b.kids.len() < MANY || !(n == 0 || Arc::ptr_eq(&b.s, &look.s)) || self.dom.tops.iter().any(|t| t.0 == n) { return false }
        let flex = matches!(b.k, Kind::Flex | Kind::Grid);
        if matches!(self.dom.tag(n), "details" | "select" | "fieldset" | "object" | "ruby") { return false }
        let fit = |k: &Bx| !k.tally && k.mark.is_none() && k.inner.is_none() && blockish(&k.s) && !matches!(k.k, Kind::Row | Kind::Cell);
        let (mut i, mut todo) = (0, vec![]);
        for k in self.dom.flat(n) {
            match &self.dom.nodes[k].data {
                Data::Text(t) => if !t.trim_matches([' ', '\n', '\t', '\r', '\u{c}']).is_empty() || !flex && matches!(b.s.white, White::Pre | White::PreWrap) { return false },
                Data::Elem { tag, .. } => {
                    if tag == "br" || tag == "wbr" { return false }
                    let l = self.looks.get(self.css, self.dom, k, &b.s);
                    let old = b.kids.get(i).filter(|x| x.node == Some(k));
                    if l.s.display == Display::None { if old.is_some() { return false } continue }
                    let Some(old) = old.filter(|x| fit(x) && x.fc == flex) else { return false };
                    if l.s.display == Display::ListItem || l.s.counts.is_some() { return false }
                    if l.s.zero() { self.sh.zero(&l.s.family, l.s.weight, l.s.italic); }
                    // Yazısı ayrı bir kuraldan renk alan form öğesi `keep`te sorulur
                    if old.k == Kind::Control || !self.looks.clean(k) || !old.made.as_ref().is_some_and(|m| m.same(&l)) { todo.push((i, k)) }
                    i += 1;
                }
                Data::Doc | Data::Comment(_) => {}
            }
        }
        if i != b.kids.len() || todo.len() > 8 + i / 4 || (self.budget as usize) <= i { return false }
        let (counts, tally, held) = (self.counts.clone(), self.tally, self.held.len());
        for (i, k) in todo {
            let old = std::mem::replace(&mut b.kids[i], Bx::new(None, b.s.clone(), Kind::Block));
            self.kept.insert(k, old);
            let mut out = vec![];
            self.child(n, &b.s, k, &mut (1, 1), depth, flex, &mut out);
            let new = match (out.pop(), out.is_empty()) { (Some(Node::Box(x)), true) if self.tally == tally => Some(x), _ => None };
            let new = new.map(|mut x| { if flex && !x.fc { blockify(&mut x) } x }).filter(|x| fit(x) && x.node == Some(k));
            let Some(mut x) = new else {
                self.held.truncate(held);
                (self.counts, self.tally) = (counts, tally);
                return false;
            };
            x.fc = flex;
            b.kids[i] = x;
        }
        // Akışta tek blok bile kalmadıysa içindekiler satıra dizilir
        if !flex && !b.kids.iter().any(Bx::flow) { return false }
        let mut f = Bx::new(b.node, b.s.clone(), b.k.clone());
        (f.made, f.fc, f.span, f.kids) = (b.made.take(), b.fc, b.span, std::mem::take(&mut b.kids));
        *b = f;
        #[cfg(test)]
        PATCHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        true
    }

    /// Blok içeren satır içi öğe (`<a><div>…`) blok gibi yerleşir. Eni, boyu, zemini ve kenarları ise o bloğa değil,
    /// yanındaki yazı satırlarına aittir: yan boşluğu varsa bloktan önce ve sonra birer boş satır açılır
    fn outer(&mut self, s: Arc<Style>, kids: &mut Vec<Node>) -> Arc<Style> {
        let block = |k: &Node| matches!(k, Node::Box(b) if b.flow() && blockish(&b.s));
        if s.display != Display::Inline || s.float != 0 || matches!(s.pos, Pos::Absolute | Pos::Fixed) || !kids.iter().any(block) { return s }
        let e = self.edges(&s, 0.0);
        let side = |me: &Self, i: usize| e[i] + me.or0(&s, &s.m[i], 0.0) != 0.0;
        let full = |k: &Node| !matches!(k, Node::Text(t, ..) if t.trim().is_empty()) && !matches!(k, Node::Box(b) if !b.flow());
        let line = || { let mut t = s.child(); (t.display, t.opacity, t.h) = (Display::Block, s.opacity, Len::Px(s.line_height())); Node::Box(Bx::new(None, t.into(), Kind::Block)) };
        if side(self, 1) && kids.iter().rev().find(|k| full(k)).is_some_and(block) { kids.push(line()) }
        if side(self, 3) && kids.iter().find(|k| full(k)).is_some_and(block) { kids.insert(0, line()) }
        let mut t = (*s).clone();
        (t.w, t.h, t.minw, t.minh, t.maxw, t.maxh, t.aspect) = Default::default();
        (t.m, t.p, t.bs) = Style::bare_edges();
        (t.clip, t.scroll, t.roll) = (false, false, (false, false));
        if !kids.iter().any(|k| full(k) && !block(k)) { (t.bg, t.back, t.shadow) = (crate::css::CLEAR, None, None) }
        t.into()
    }
    /// `look`: öğenin kendisiyse biçimleri; `::before` ve `::after` parçalarında yok
    fn wrap(&mut self, n: Id, s: Arc<Style>, kids: Vec<Node>, out: &mut Vec<Node>, look: Option<Arc<Look>>) {
        let k = match s.display {
            Display::Inline => {
                // Satır içi öğe blok içeriyorsa blok gibi davranır (<a><div>…)
                if !kids.iter().any(|k| matches!(k, Node::Box(b) if b.flow() && blockish(&b.s))) {
                    let kids = if look.is_some() && self.dom.tag(n) == "ruby" { self.ruby(&s, kids) } else { kids };
                    out.push(Node::Inline(s, n, kids, look, false));
                    return;
                }
                Kind::Block
            }
            Display::Flex | Display::InlineFlex => Kind::Flex,
            Display::Grid | Display::InlineGrid => Kind::Grid,
            Display::Table => Kind::Table,
            Display::RowGroup => {
                // Satırlar doğrudan tabloya girer; grubun rengi, kendi zemini olmayan satıra boyanır
                let mut kids = kids;
                for k in &mut kids {
                    if let Node::Box(x) = k { if x.k == Kind::Row {
                        if let Some(m) = &x.made { x.s = m.s.clone() }
                        if s.bg.3 > 0 && x.s.bg.3 == 0 && !x.s.pictured() { Arc::make_mut(&mut x.s).bg = s.bg }
                    } }
                }
                out.extend(kids.into_iter().filter(|k| !matches!(k, Node::Text(t, ..) if t.trim().is_empty())));
                return;
            }
            Display::Row => Kind::Row,
            Display::Cell => Kind::Cell,
            Display::InlineBlock | Display::Block if look.is_some() && mat::math(self.dom.tag(n)) && !(self.dom.tag(n) == "mtext" && self.dom.elem_kids(n).next().is_some()) => Kind::Math,
            _ => Kind::Block,
        };
        let mut b = Bx::new(Some(n), if s.display == Display::Inline { let mut t = (*s).clone(); t.display = Display::Block; Arc::new(t) } else { s }, k);
        b.made = look;
        if b.k == Kind::Cell {
            let g = |a: &str| self.dom.attr(n, a).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 200);
            b.span = (g("colspan"), g("rowspan"));
        }
        if b.k == Kind::Table { self.posts(&mut b, n) }
        self.fill(&mut b, kids);
        out.push(Node::Box(b));
    }
    /// `<col>` ve `<colgroup>` genişlikleri
    fn posts(&mut self, b: &mut Bx, n: Id) {
        let d = self.dom;
        let many = |k: Id| d.attr(k, "span").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, 1000);
        for g in d.elem_kids(n).take_while(|k| matches!(d.tag(*k), "caption" | "col" | "colgroup")).filter(|k| d.tag(*k) != "caption") {
            let gs = self.looks.get(self.css, d, g, &b.s).s.clone();
            let own: Vec<Id> = d.elem_kids(g).filter(|k| d.tag(*k) == "col").collect();
            if own.is_empty() { b.posts.extend(std::iter::repeat_n(gs.w.clone(), many(g))); }
            for c in own {
                let w = match &self.looks.get(self.css, d, c, &gs).s.w { Len::Auto => gs.w.clone(), w => w.clone() };
                b.posts.extend(std::iter::repeat_n(w, many(c)));
            }
        }
        b.posts.truncate(1000);
    }

    /// İçeriği kutuya yerleştirir; satır içi ve blok karışıksa adsız bloklar açar.
    fn fill(&mut self, b: &mut Bx, kids: Vec<Node>) {
        let anon = |s: &Arc<Style>, d: Display| {
            let mut t = s.child();
            t.display = d;
            t.opacity = s.opacity;
            Arc::new(t)
        };
        if b.k == Kind::Math { return self.formula(b, kids) }
        let blank = |k: &Node| matches!(k, Node::Text(t, s, _) if t.trim_matches([' ', '\n', '\t', '\r', '\u{c}']).is_empty() && !matches!(s.white, White::Pre | White::PreWrap));
        // Tablosuz satır ve hücreler adsız bir tablonun içine girer
        let part = |k: &Node| matches!(k, Node::Box(x) if matches!(x.k, Kind::Row | Kind::Cell) && !x.out());
        let kids = if !matches!(b.k, Kind::Table | Kind::Row) && kids.iter().any(part) {
            let (mut l, mut run): (Vec<Node>, Vec<Node>) = (vec![], vec![]);
            // Yazının arasındaki hücre satırda kalır
            let inline = kids.iter().any(|k| !part(k) && !blank(k) && !matches!(k, Node::Box(x) if x.out() || blockish(&x.s)));
            for k in kids.into_iter().map(Some).chain([None]) {
                if k.as_ref().is_some_and(|k| part(k) || !run.is_empty() && blank(k)) { run.extend(k); continue }
                if !run.is_empty() {
                    let mut a = Bx::new(None, anon(&b.s, if inline { Display::InlineBlock } else { Display::Table }), Kind::Table);
                    self.fill(&mut a, std::mem::take(&mut run));
                    l.push(Node::Box(a));
                }
                l.extend(k);
            }
            l
        } else { kids };
        match b.k {
            Kind::Flex | Kind::Grid => {
                // Esnek kutuda yalnızca boşluktan oluşan yazı `pre` olsa da kutu açmaz
                let blank = |k: &Node| matches!(k, Node::Text(t, ..) if t.trim_matches([' ', '\n', '\t', '\r', '\u{c}']).is_empty());
                let mut run = vec![];
                let flush = |me: &mut Self, run: &mut Vec<Node>, b: &mut Bx| {
                    if run.iter().any(|k| !blank(k)) {
                        let mut a = Bx::new(None, anon(&b.s, Display::Block), Kind::Block);
                        me.fill(&mut a, std::mem::take(run));
                        b.kids.push(a);
                    }
                    run.clear();
                };
                for k in kids {
                    match k {
                        Node::Box(mut x) => {
                            flush(self, &mut run, b);
                            if !x.fc { blockify(&mut x) }
                            b.kids.push(x);
                        }
                        Node::Inline(s, n, kk, look, tally) => {
                            flush(self, &mut run, b);
                            let mut t = (*s).clone();
                            t.display = Display::Block;
                            let mut a = Bx::new(Some(n), Arc::new(t), Kind::Block);
                            (a.made, a.tally) = (look, tally);
                            self.fill(&mut a, kk);
                            b.kids.push(a);
                        }
                        k => run.push(k),
                    }
                }
                flush(self, &mut run, b);
                b.kids.iter_mut().for_each(|k| k.fc = true);
            }
            Kind::Table | Kind::Row => {
                let want = if b.k == Kind::Table { Kind::Row } else { Kind::Cell };
                let disp = if b.k == Kind::Table { Display::Row } else { Display::Cell };
                let mut run: Vec<Node> = vec![];
                for k in kids {
                    match k {
                        Node::Box(x) if x.k == want || (want == Kind::Row && x.s.display == Display::Caption) || x.out() => {
                            if run.iter().any(|k| !blank(k)) {
                                let mut a = Bx::new(None, anon(&b.s, disp), want.clone());
                                self.fill(&mut a, std::mem::take(&mut run));
                                b.kids.push(a);
                            }
                            run.clear();
                            b.kids.push(x);
                        }
                        k => run.push(k),
                    }
                }
                if run.iter().any(|k| !blank(k)) {
                    let mut a = Bx::new(None, anon(&b.s, disp), want);
                    self.fill(&mut a, run);
                    b.kids.push(a);
                }
                if b.k == Kind::Table && b.s.collapse { fuse(b) }
            }
            _ => {
                let has = |k: &Node| matches!(k, Node::Box(x) if x.flow() && blockish(&x.s));
                if !kids.iter().any(has) {
                    for k in kids {
                        flat(k, b);
                    }
                    return;
                }
                let mut run: Vec<Node> = vec![];
                let flush = |run: &mut Vec<Node>, b: &mut Bx| {
                    if run.iter().any(|k| !blank(k)) {
                        let mut a = Bx::new(None, anon(&b.s, Display::Block), Kind::Block);
                        run.drain(..).for_each(|k| flat(k, &mut a));
                        b.kids.push(a);
                    }
                    run.clear();
                };
                for k in kids {
                    match k {
                        // Float ve konumlanmış kutular bloklar arasında kendi başına durur
                        Node::Box(x) if blockish(&x.s) && (x.flow() || run.iter().all(blank)) => {
                            flush(&mut run, b);
                            b.kids.push(x);
                        }
                        k => run.push(k),
                    }
                }
                flush(&mut run, b);
            }
        }
    }

    /// Resim, form öğesi gibi kendi içeriğini kendisi çizen öğeler
    fn special(&mut self, n: Id, tag: &str, s: &Arc<Style>) -> Option<Bx> {
        let d = self.dom;
        let image = |me: &mut Self, src: &str| {
            let k = (me.key)(src);
            if !me.images.contains_key(&k) {
                me.wanted.push(k.clone());
            }
            if !k.starts_with("svg:") { me.shows.entry(k.clone()).or_default().insert(n); }
            Bx::new(Some(n), s.clone(), Kind::Image(k))
        };
        let control = |t: String, hint: bool| {
            let mut b = Bx::new(Some(n), s.clone(), Kind::Control);
            b.label = Some((t, hint));
            b
        };
        Some(match tag {
            "img" => {
                // Adresi olmayan resim de yer tutar: sayfa ölçüyü yazmış, adresi sonra verecektir
                let (src, k) = img_pick(d, n, self.view()).unwrap_or_default();
                let mut b = image(self, &src);
                b.dense = if k > 0.0 { k } else { 1.0 };
                b.label = d.attr(n, "alt").map(|a| (a.to_string(), true));
                b
            }
            "svg" if self.live => image(self, &format!("{}{n}", crate::paint::LIVE)),
            "svg" => {
                let mut x = String::new();
                // Sayfanın CSS'i satır içi SVG'nin parçalarını da boyar
                let mut n_left = 400;
                self.svg_paint(n, s, None, &mut x, &mut n_left, 0);
                let mut defs = String::new();
                d.walk(n, &mut |d, u| {
                    if d.tag(u) == "use" {
                        self.uses.insert(n);
                        let h = d.attr(u, "href").or_else(|| d.attr(u, "xlink:href")).unwrap_or("");
                        // Başka dosyadaki simge: <use href="/simgeler.svg#ara">
                        if let Some((file, id)) = h.split_once('#').filter(|f| !f.0.is_empty()) {
                            let k: Arc<str> = format!("{SPRITE}{}", (self.key)(file)).into();
                            match self.sprites.get(&k) {
                                Some(f) => {
                                    if let Some(t) = f.by_id(id).filter(|_| defs.len() < 200_000) { f.xml(t, &mut defs, 0) }
                                    x = x.replace(&format!("\"{}#", crate::page::html_escape(file)), "\"#");
                                }
                                None => self.wanted.push(k),
                            }
                        } else if let Some(id) = h.strip_prefix('#') {
                            if let Some(t) = d.by_id(id).filter(|_| defs.len() < 200_000) {
                                d.xml(t, &mut defs, 0);
                            }
                        }
                    }
                    true
                });
                if let (false, Some(i)) = (defs.is_empty(), x.find('>')) {
                    x.insert_str(i + 1, &format!("<defs>{defs}</defs>"));
                }
                let c = s.color;
                for w in ["currentColor", "currentcolor"] {
                    if x.contains(w) {
                        x = x.replace(w, &format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2));
                    }
                }
                image(self, &format!("svg:{x}"))
            }
            "video" if self.images.contains_key(&*format!("{}{n}", crate::paint::FILM)) => image(self, &format!("{}{n}", crate::paint::FILM)),
            "video" => match d.attr(n, "poster") {
                Some(p) => image(self, &p.to_string()),
                None => control("▶ Videoyu oynat".into(), true),
            },
            "canvas" => image(self, &format!("tuval:{n}")),
            "iframe" | "frame" => image(self, &format!("{}{n}", crate::paint::FRAME)),
            "embed" | "object" => match crate::dom::embed(d, n) {
                // Gelmeyen resmin yerine `<object>`in içindeki yedek görünür
                Embed::Image(k) if tag == "object" && self.images.get(&(self.key)(&k)).is_some_and(|n| n.w <= 0.0 && !n.loose) => return None,
                Embed::Image(k) => image(self, &k),
                Embed::Page => image(self, &format!("{}{n}", crate::paint::FRAME)),
                Embed::Empty => return None,
            },
            "input" => {
                let ty = d.attr(n, "type").unwrap_or("text").to_ascii_lowercase();
                let v = self.values.get(&n).cloned().or_else(|| d.attr(n, "value").map(String::from));
                match ty.as_str() {
                    "submit" => control(v.unwrap_or("Gönder".into()), false),
                    "reset" => control(v.unwrap_or("Sıfırla".into()), false),
                    "button" => control(v.unwrap_or_default(), false),
                    "file" => control(self.values.get(&n).cloned().unwrap_or_else(|| if d.attr(n, "multiple").is_some() { "Dosyaları seç" } else { "Dosya seç" }.into()), false),
                    "checkbox" | "radio" | "range" | "color" => control(String::new(), false),
                    "image" => image(self, &d.attr(n, "src").unwrap_or("").to_string()),
                    "password" if v.as_ref().is_some_and(|v| !v.is_empty()) => control("•".repeat(v.unwrap_or_default().chars().count()), false),
                    k if crate::page::dated(k, "").is_some() => { let (t, no) = crate::page::dated(k, &v.unwrap_or_default()).unwrap_or_default(); let mut b = control(t, false); if no { b.hint = Some(s.color) } b }
                    _ => match v.filter(|v| !v.is_empty()) {
                        Some(v) => control(v, false),
                        None => control(d.attr(n, "placeholder").unwrap_or("").into(), true),
                    },
                }
            }
            "textarea" => {
                let v = self.values.get(&n).cloned().unwrap_or_else(|| d.text(n));
                if v.is_empty() { control(d.attr(n, "placeholder").unwrap_or("").into(), true) } else { control(v, false) }
            }
            "select" => {
                // Satırları görünen liste sıradan bir kutudur
                if d.rows(n).is_some() { return None }
                control(d.picked(n).first().map(|o| d.caption(*o)).unwrap_or_default(), false)
            }
            "progress" | "meter" => control(String::new(), false),
            _ => return None,
        })
    }

    fn svg_paint(&mut self, n: Id, s: &Arc<Style>, up: Option<&Style>, out: &mut String, left: &mut u32, depth: usize) {
        let d = self.dom;
        let Data::Elem { tag, attrs } = &d.nodes[n].data else {
            return d.xml(n, out, depth);
        };
        if *left == 0 || depth > 40 || matches!(tag.as_str(), "style" | "script" | "foreignobject" | "foreignObject") {
            return;
        }
        *left -= 1;
        *out += &format!("<{tag}");
        if depth == 0 {
            if !attrs.iter().any(|a| a.0 == "xmlns") {
                *out += " xmlns=\"http://www.w3.org/2000/svg\"";
            }
            if attrs.iter().any(|a| a.1.contains("xlink")) || !attrs.iter().any(|a| a.0 == "xmlns:xlink") {
                *out += " xmlns:xlink=\"http://www.w3.org/1999/xlink\"";
            }
            *out += &format!(" font-family=\"{}\" font-size=\"{}\"", crate::page::html_escape(&s.family), s.size);
        }
        // Yalnızca bu öğeye yazılmış kurallar; üstten gelen zaten SVG içinde miras kalır
        let css: Vec<(&str, &Arc<str>)> = ["fill", "stroke", "text-anchor"].into_iter().enumerate().filter(|(i, _)| up.is_none_or(|u| u.svg[*i] != s.svg[*i] || u.color != s.color && s.svg[*i].as_ref().is_some_and(|v| v.eq_ignore_ascii_case("currentcolor")))).filter_map(|(i, k)| Some((k, s.svg[i].as_ref()?))).collect();
        // `currentColor` ve değişkenler öğenin kendi değerleriyle yazılır
        let color = format!("#{:02x}{:02x}{:02x}", s.color.0, s.color.1, s.color.2);
        let real = |v: &str| -> String {
            let v = if v.contains("var(") { crate::css::vars(v, &s.vars).unwrap_or_default() } else { v.to_string() };
            if v.trim().eq_ignore_ascii_case("currentcolor") { color.clone() } else { v }
        };
        let mut more = if up.is_some() && self.css.paints() { self.css.raw(d, n) } else { vec![] };
        more.retain(|r| crate::style::PAINTS.contains(&&*r.0));
        for (k, v) in attrs {
            // Çizim alanı belirtilmemişse boyu sayfadaki yeri belirler
            let free = depth == 0 && matches!(k.as_str(), "width" | "height") && !attrs.iter().any(|a| a.0.eq_ignore_ascii_case("viewbox"));
            let skip = free || k.starts_with("on") || k == "xmlns:xlink" || k == "class" || depth == 0 && matches!(k.as_str(), "font-family" | "font-size") || css.iter().any(|c| c.0 == k);
            if !skip && k.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b':' | b'_')) {
                if more.iter().any(|r| &*r.0 == k) { continue }
                *out += &format!(" {k}=\"{}\"", crate::page::html_escape(&real(v)));
            }
        }
        for (k, v) in css {
            *out += &format!(" {k}=\"{}\"", crate::page::html_escape(&real(v)));
        }
        for (i, (k, v)) in more.iter().enumerate() {
            // Aynı özellikten sonuncusu geçerlidir
            if !more[i + 1..].iter().any(|r| r.0 == *k) { *out += &format!(" {k}=\"{}\"", crate::page::html_escape(real(v).trim().trim_end_matches("px"))) }
        }
        out.push('>');
        for k in &d.nodes[n].kids {
            match &d.nodes[*k].data {
                Data::Elem { .. } => {
                    let c = self.looks.get(self.css, d, *k, s).s.clone();
                    self.svg_paint(*k, &c, Some(s), out, left, depth + 1);
                }
                _ => d.xml(*k, out, depth + 1),
            }
        }
        *out += &format!("</{tag}>");
    }

    // ---- iç genişlikler ----

    /// (en dar, en geniş) kenar kutusu genişliği, kenar boşlukları dahil
    fn intrinsic(&mut self, b: &mut Bx) -> (f32, f32) {
        self.stamp(b);
        let tall = self.tall.0;
        let grown = std::mem::take(&mut self.grown) && tall >= 0.0 && matches!(b.s.h, Len::Auto) && matches!(b.s.selfa, Align::Auto | Align::Stretch);
        if let Some(s) = b.size.filter(|_| b.tied.is_none_or(|t| t == tall)) {
            self.tall.1 |= b.tied.is_some();
            return s;
        }
        let s = b.s.clone();
        let e = self.edges(&s, 0.0);
        let pad = e[1] + e[3];
        let outer = std::mem::replace(&mut self.tall.1, false);
        // Kendi boyu belli olan kutunun içindekiler ona, belli olmayanınki hiçbir şeye bağlıdır
        let own = self.px(&s, &s.h, (tall >= 0.0).then_some(tall)).map(|v| if s.border_box { (v - e[0] - e[2]).max(0.0) } else { v }).or_else(|| grown.then(|| (tall - e[0] - e[2]).max(0.0)));
        let m = self.or0(&s, &s.m[1], 0.0) + self.or0(&s, &s.m[3], 0.0);
        let fixed = |me: &Self, l: &Len| me.px(&s, l, None).map(|v| if s.border_box { v.max(pad) } else { v + pad });
        // Alanın yüzdesiyle sınırlanan resim, alanı kendi genişliğine zorlamaz
        let soft = matches!(b.k, Kind::Image(_) | Kind::Control) && s.maxw.part();
        let r = if let Some(w) = fixed(self, &s.w) {
            let w = if b.k == Kind::Table { w.max(self.content(b).0 + pad) } else { w };
            (if soft { pad } else { w }, w)
        } else {
            if !matches!(b.k, Kind::Image(_) | Kind::Control) { self.tall.0 = own.unwrap_or(-1.0) }
            let (mut lo, mut hi) = self.content(b);
            self.tall.0 = tall;
            match s.w { Len::MinC => hi = lo, Len::MaxC => lo = hi, _ => {} }
            // Boyu ve oranı yazılı kutunun eni bunlardan çıkar
            if let (Some(a), false) = (s.aspect, matches!(b.k, Kind::Image(_) | Kind::Control | Kind::Table)) {
                let side = if s.border_box { e[0] + e[2] } else { 0.0 };
                let of = |h: f32| if s.border_box { ((h + side) * a - pad).max(0.0) } else { h * a };
                if let Some(h) = own.filter(|_| !matches!(s.h, Len::Auto)) { let w = if s.scroll { of(h) } else { of(h).max(lo) }; (lo, hi) = (w, w) }
                else if let Some(h) = self.px(&s, &s.minh, None).map(|v| of((v - side).max(0.0))) { (lo, hi) = (lo.max(h), hi.max(h)) }
            }
            lo += pad;
            hi += pad;
            if soft || s.w.part() && matches!(b.k, Kind::Image(_) | Kind::Control) {
                lo = pad;
            }
            (lo, hi)
        };
        let lo = fixed(self, &s.minw).unwrap_or(0.0);
        let hi = fixed(self, &s.maxw).unwrap_or(f32::INFINITY);
        let r = (r.0.min(hi).max(lo) + m, r.1.min(hi).max(lo) + m);
        b.size = Some(r);
        let ties = self.tall.1 && (matches!(b.k, Kind::Image(_) | Kind::Control) || s.h.part() || grown);
        b.tied = ties.then_some(tall);
        self.tall.1 = outer || ties;
        r
    }

    /// Boyu yazılmış esnek öğenin içeriğine göre en dar eni (kenar boşlukları dahil)
    fn least(&mut self, k: &mut Bx) -> f32 {
        let mut t = (*k.s).clone();
        t.w = Len::Auto;
        let (own, kept) = (std::mem::replace(&mut k.s, t.into()), (k.size.take(), k.tied.take()));
        let v = self.intrinsic(k).0;
        (k.size, k.tied, k.s) = (kept.0, kept.1, own);
        v
    }
    /// Boyu yazılmış esnek öğenin içeriğinin boyu
    fn natural_tall(&mut self, k: &mut Bx, iw: f32, fw: Option<f32>) -> f32 {
        let mut t = (*k.s).clone();
        t.h = Len::Auto;
        let own = std::mem::replace(&mut k.s, t.into());
        k.done.clear();
        k.seen = None;
        self.item(k, iw, None, fw, None);
        k.s = own;
        // Bu ölçü öğenin gerçek boyu değildir, saklanmaz
        k.done.clear();
        k.seen = None;
        k.h
    }

    fn content(&mut self, b: &mut Bx) -> (f32, f32) {
        // Sorgulanan kapsayıcının eni içindekilere bakmaz
        if b.s.cont.0 > 0 { return (0.0, 0.0) }
        match &b.k {
            Kind::Image(_) if self.vast(b) => return (0.0, 0.0),
            Kind::Image(_) | Kind::Control => {
                let ch = self.tall.0;
                let (w, _) = self.natural(b, None, (ch >= 0.0).then_some(ch));
                return (w, w);
            }
            Kind::Math => { let w = self.math(b, 0.0, &[0.0; 4]).0; return (w, w) }
            Kind::Flex if !b.s.column => {
                let gap = self.or0(&b.s, &b.s.gap.1, 0.0);
                let (mut lo, mut hi, mut n) = (0f32, 0f32, 0);
                for k in b.kids.iter_mut().filter(|k| !k.out()) {
                    self.grown = !b.s.wrap && matches!(b.s.items, Align::Auto | Align::Stretch);
                    let (mut a, mut c) = self.intrinsic(k);
                    if let Some(f) = if matches!(k.s.basis, Len::Auto) { None } else { self.px(&k.s, &k.s.basis, None) } {
                        // Büyümeyen öğe verilen boydan (`flex-basis`) geniş, daralmayan da ondan dar olamaz
                        let ks = k.s.clone();
                        let e = self.edges(&ks, 0.0);
                        let (pad, m) = (e[1] + e[3], self.or0(&ks, &ks.m[1], 0.0) + self.or0(&ks, &ks.m[3], 0.0));
                        let side = |v: f32| if ks.border_box { v.max(pad) } else { v + pad } + m;
                        let least = match &ks.minw {
                            Len::Auto if ks.scroll => pad + m,
                            Len::Auto if ks.grow == 0.0 && !matches!(ks.w, Len::Auto) => self.least(k).min(a),
                            Len::Auto => a,
                            l => side(self.px(&ks, l, None).unwrap_or(0.0)),
                        };
                        let go = |mut v: f32| { if ks.grow == 0.0 { v = v.min(side(f)) } if ks.shrink == 0.0 { v = v.max(side(f)) } v.max(least) };
                        (a, c) = (go(a), go(c));
                    }
                    lo = if b.s.wrap { lo.max(a) } else { lo + a };
                    hi += c;
                    n += 1;
                }
                let g = gap * (n as f32 - 1.0).max(0.0);
                return (lo + if b.s.wrap { 0.0 } else { g }, hi + g);
            }
            Kind::Grid => {
                let s = b.s.clone();
                let gap = self.or0(&s, &s.gap.1, 0.0).max(0.0);
                let mut kids = std::mem::take(&mut b.kids);
                kids.sort_by_key(|k| k.s.order);
                let (cols, _, pos) = self.cells(&s, &kids, None, None, (0.0, gap));
                let needs = self.needs(&cols, &mut kids, &pos);
                b.kids = kids;
                let sum = |r: Room| self.tracks(&s, &cols, &needs, r, gap, false).iter().sum::<f32>() + gap * (cols.len() as f32 - 1.0).max(0.0);
                let (lo, hi) = (sum(Room::Min), sum(Room::Max));
                return (lo, hi.max(lo));
            }
            Kind::Table => {
                let sp = if b.s.collapse { 0.0 } else { b.s.bspace };
                if b.s.rigid && b.s.w != Len::Auto {
                    let w = self.rigid(b, 0.0, sp);
                    let lo = w.iter().sum::<f32>() + sp * (w.len() as f32 + 1.0);
                    return (lo, lo);
                }
                let (mut c, want) = self.columns(b);
                let n = c.len() as f32 + 1.0;
                // Yüzdeli sütun, içeriği o orana sığacak kadar geniş bir tablo ister
                let (mut full, mut part, mut rest) = (0f32, 0f32, 0f32);
                for (x, w) in c.iter().zip(&want) {
                    if let Some(Len::Pct(p)) = w { full = full.max(x.1 * 100.0 / p.max(0.5)); part += p } else { rest += x.1 }
                }
                if part > 0.0 {
                    if rest > 0.0 { full = full.max(rest * 100.0 / (100.0 - part).max(0.5)) }
                    let more = full.min(20_000.0) - c.iter().map(|x| x.1).sum::<f32>();
                    if let Some(x) = c.last_mut() { x.1 += more.max(0.0) }
                }
                return (c.iter().map(|x| x.0).sum::<f32>() + sp * n, c.iter().map(|x| x.1).sum::<f32>() + sp * n);
            }
            _ => {}
        }
        let (mut lo, mut hi) = (0f32, 0f32);
        if !b.inl.is_empty() {
            let (mut line, mut word) = (0f32, 0f32);
            let inl = std::mem::take(&mut b.inl);
            let mut sp = 0f32;
            let mut ends = vec![];
            for i in &inl {
                match i {
                    Inl::Text(t, s, _) => {
                        let f = self.sh.suit(&s);
                        let keep = matches!(s.white, White::Pre | White::PreWrap);
                        let brk = !matches!(s.white, White::Nowrap | White::Pre);
                        let mut cur = String::new();
                        let t = crate::yon::join(case(self.sh.sign(f, t).as_deref().unwrap_or(t), s.upper, self.tr));
                        let (mut it, mut prev) = (t.chars().chain(['\u{0}']), None);
                        while let Some(c) = it.next() {
                            if c == '\n' && keep || c == '\n' && s.white == White::PreLine || matches!(c, ' ' | '\n' | '\t' | '\r' | '\0' | '\u{200b}') {
                                if !cur.is_empty() {
                                    let w = self.sh.width(f, s.size, s.spacing, &cur);
                                    line += sp + w;
                                    word += w + if brk { 0.0 } else { sp };
                                    sp = 0.0;
                                    cur.clear();
                                }
                                if c == '\0' {
                                    break;
                                }
                                if c == '\n' && (keep || s.white == White::PreLine) {
                                    hi = hi.max(line);
                                    lo = lo.max(word);
                                    (line, word, sp) = (0.0, 0.0, 0.0);
                                    continue;
                                }
                                if brk {
                                    lo = lo.max(word);
                                    word = 0.0;
                                }
                                if c != '\u{200b}' {
                                    let near = if sp == 0.0 { self.sh.gap(f, prev, ahead(&it)) } else { 0.0 };
                                    let w = (self.sh.glyph(f, ' ').adv + near) * s.size + s.spacing + s.gapw;
                                    prev = None;
                                    sp = if keep { sp + w } else if line > 0.0 { w } else { 0.0 };
                                }
                            } else {
                                cur.push(c);
                                prev = Some(c);
                            }
                        }
                    }
                    Inl::Br(_) => {
                        hi = hi.max(line);
                        lo = lo.max(word);
                        (line, word, sp) = (0.0, 0.0, 0.0);
                    }
                    Inl::Atom(k) => {
                        let out = b.kids[*k].out();
                        let (a, c) = if out { (0.0, 0.0) } else { self.intrinsic(&mut b.kids[*k]) };
                        line += sp + c;
                        // `nowrap` içinde kutuların arası da bölünmez: en dar en, hepsinin toplamıdır
                        let whole = matches!(ends.last().map_or(b.s.white, |e: &(f32, White)| e.1), White::Nowrap | White::Pre);
                        if whole { word += sp + c } else { lo = lo.max(word).max(a); word = 0.0 }
                        sp = 0.0;
                    }
                    // Satır içi öğenin iki yanındaki boşluk da yer tutar
                    Inl::Open(s, _) => {
                        let e = self.edges(s, 0.0);
                        ends.push((e[1] + self.or0(s, &s.m[1], 0.0), s.white));
                        let e = e[3] + self.or0(s, &s.m[3], 0.0);
                        line += e;
                        word += e;
                    }
                    Inl::Close => {
                        let e = ends.pop().map_or(0.0, |e| e.0);
                        line += e;
                        word += e;
                    }
                }
            }
            // Yazı yukarı yuvarlanır ki küsurat yüzünden kırılmasın. Blokların genişliği olduğu gibi kalır: yan yana tam sığan sütunlar alta kaymaz
            hi = (hi.max(line) * 64.0).ceil() / 64.0;
            lo = (lo.max(word) * 64.0).ceil() / 64.0;
            b.inl = inl;
        } else {
            let mut fl = 0f32;
            for k in b.kids.iter_mut().filter(|k| !k.out()) {
                let (a, c) = self.intrinsic(k);
                lo = lo.max(a);
                if k.s.float != 0 {
                    fl += c;
                    hi = hi.max(fl);
                } else {
                    if k.s.clear != 0 { fl = 0.0 }
                    hi = hi.max(if c > 0.0 && (k.node.is_none() || k.root()) { fl + c } else { c });
                }
            }
        }
        (lo, hi.max(lo))
    }

    /// Yalnızca oranı belli çizim (SVG): eni kabı belirler, içeriğin eni sorulunca yer istemez
    fn loose(&self, b: &Bx) -> bool {
        let Kind::Image(k) = &b.k else { return false };
        match b.node.filter(|n| self.dom.tag(*n) == "svg") { Some(n) => crate::svg::shape(self.dom, n).2 == 2, None => self.images.get(k).is_some_and(|n| n.loose) }
    }
    fn vast(&self, b: &Bx) -> bool { matches!(b.s.w, Len::Auto) && matches!(b.s.h, Len::Auto) && self.loose(b) }
    /// Resim ve form öğelerinin kendi içerik boyutu
    fn natural(&mut self, b: &Bx, cw: Option<f32>, ch: Option<f32>) -> (f32, f32) {
        let s = b.s.clone();
        self.tall.1 |= [&s.h, &s.maxh, &s.minh].iter().any(|l| l.part());
        let e = self.edges(&s, cw.unwrap_or(0.0));
        let (px, py) = (e[1] + e[3], e[0] + e[2]);
        let fix = |v: f32, p: f32| (if s.border_box { v - p } else { v }).max(0.0);
        let mut w = self.px(&s, &s.w, cw).map(|v| fix(v, px));
        let mut h = self.px(&s, &s.h, ch).map(|v| fix(v, py));
        // Satır içi SVG'nin boyu özniteliklerindedir, çizilmesi beklenmez
        let vec = b.node.filter(|n| matches!(b.k, Kind::Image(_)) && self.dom.tag(*n) == "svg").map(|n| crate::svg::shape(self.dom, n));
        let loose = self.loose(b);
        let (nw, nh) = match &b.k {
            _ if vec.is_some() => vec.map_or((0.0, 0.0), |v| (v.0 * s.zoom, v.1 * s.zoom)),
            Kind::Image(k) => match self.images.get(k) {
                // Gelmeyen resmin yerine açıklaması yazılır
                Some(n) if n.w <= 0.0 && b.label.as_ref().is_some_and(|l| !l.0.is_empty()) => { let t = b.label.as_ref().map(|l| l.0.clone()).unwrap_or_default(); (self.width(&s, &t) + 16.0, s.line_height()) }
                Some(n) => (n.w / b.dense * s.zoom, n.h / b.dense * s.zoom),
                None if k.starts_with(crate::paint::FRAME) => (300.0 * s.zoom, 150.0 * s.zoom),
                None => {
                    // Henüz gelmemiş resim: öznitelikteki oran korunur, sayfa sonradan zıplamaz
                    let g = |a: &str| b.node.and_then(|n| self.dom.attr(n, a)).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok());
                    match (g("width"), g("height")) {
                        (Some(a), Some(c)) => (a, c),
                        _ => match &b.label {
                            Some((t, _)) if !t.is_empty() => (self.width(&s, t).min(300.0), s.line_height()),
                            _ => (0.0, 0.0),
                        },
                    }
                }
            },
            _ if b.node.is_some_and(|n| matches!(self.dom.tag(n), "video" | "iframe" | "frame" | "embed" | "object")) => (300.0 * s.zoom, 150.0 * s.zoom),
            _ => {
                let t = b.label.as_ref().map(|l| l.0.clone()).unwrap_or_default();
                let n = b.node.unwrap_or(0);
                // Metin kutusunun boyu içindekine bağlı değildir
                let f = self.sh.suit(&s);
                let (a, d) = self.strut(&s, f);
                let lh = a + d;
                let box_ = self.dom.tag(n) == "input" && !matches!(self.dom.attr(n, "type").unwrap_or(""), "submit" | "button" | "reset" | "file" | "checkbox" | "radio");
                if self.dom.tag(n) == "textarea" {
                    let g = |a: &str, d: f32| self.dom.attr(n, a).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| *v >= 1.0).unwrap_or(d);
                    let (cols, rows) = (g("cols", 20.0), g("rows", 2.0));
                    let nw = w.unwrap_or_else(|| self.sh.cols(f, s.size, cols, false) + if s.snug { 0.0 } else { 15.0 });
                    let rows = if s.snug { let f = self.sh.suit(&s); self.sh.rows(f, s.size, s.spacing, &t, nw).len() as f32 } else { rows };
                    (nw, lh * rows)
                } else { if self.dom.tag(n) == "select" {
                    let mut w = 0f32;
                    let mut l = vec![];
                    self.dom.walk(n, &mut |d, x| { if d.tag(x) == "option" && l.len() < 400 { l.push(d.caption(x)) } true });
                    for o in l { w = w.max(self.width(&s, &o)) }
                    (w, lh)
                } else { (if box_ { self.sh.cols(f, s.size, self.dom.attr(n, "size").and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| *v >= 1.0).unwrap_or(20.0), true) } else { self.width(&s, &t) }, lh) } }
            }
        };
        let ratio = s.aspect.or((nw > 0.0 && nh > 0.0 && (vec.map_or(matches!(b.k, Kind::Image(_)), |v| v.2 > 0) || b.node.is_some_and(|n| self.dom.tag(n) == "video"))).then(|| nw / nh));
        // Gelmeyen resmin oranı özniteliklerindedir: `<img width=200 height=100>` 150 pikselde 75 yer tutar
        let ratio = ratio.or_else(|| {
            let n = b.node.filter(|n| (nw <= 0.0 || matches!(&b.k, Kind::Image(k) if self.images.get(k).is_none_or(|n| n.w <= 0.0))) && matches!(b.k, Kind::Image(_)) && self.dom.tag(*n) == "img")?;
            let g = |a: &str| self.dom.attr(n, a).and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok()).filter(|v| *v > 0.0 && v.is_finite());
            Some(g("width")? / g("height")?)
        });
        if let Some(r) = ratio {
            if loose && w.is_none() && h.is_none() { w = Some(cw.map_or(300.0, |c| (c - px - self.or0(&s, &s.m[1], c) - self.or0(&s, &s.m[3], c)).max(0.0))) }
            match (w, h) {
                (Some(x), None) => h = Some(x / r),
                (None, Some(y)) => w = Some(y * r),
                _ => {}
            }
        }
        let (mut w, mut h2) = (w.unwrap_or(nw), h.unwrap_or(nh));
        let lim = |me: &Self, l: &Len, base: Option<f32>, p: f32| me.px(&s, l, base).map(|v| fix(v, p));
        if let Some(m) = lim(self, &s.maxw, cw, px).filter(|m| w > *m) {
            w = m;
            if let (Some(r), true) = (ratio, h.is_none() || matches!(s.h, Len::Auto)) {
                h2 = w / r;
            }
        }
        if let Some(m) = lim(self, &s.maxh, ch, py).filter(|m| h2 > *m) {
            h2 = m;
            if let (Some(r), true) = (ratio, matches!(s.w, Len::Auto)) {
                w = h2 * r;
            }
        }
        (w.max(lim(self, &s.minw, cw, px).unwrap_or(0.0)), h2.max(lim(self, &s.minh, ch, py).unwrap_or(0.0)))
    }
    fn width(&mut self, s: &Style, t: &str) -> f32 {
        let f = self.sh.suit(&s);
        self.sh.width(f, s.size, s.spacing, t)
    }

    // ---- yerleştirme ----

    fn stamp(&self, b: &mut Bx) { if b.gen != self.gen { b.gen = self.gen; b.renew() } }

    fn mtop(&self, b: &Bx, cw: f32, sure: bool) -> f32 { self.seam(b, cw, sure).top }
    fn mbot(&self, b: &Bx, cw: f32, sure: bool) -> f32 { self.seam(b, cw, sure).bot }
    /// `clear` ile yanındaki float'ın altına inen kutu boşlukları ayırır
    fn parted(l: &[Bx], i: usize) -> bool { l[i].s.clear != 0 && l[..i].iter().any(|k| k.s.float != 0 && !k.out()) }
    /// İçinden boşluk geçen kutu mu: boyu yok, yazısı yok; üstündeki, altındaki ve kendi boşlukları birleşir
    fn hollow(&self, l: &[Bx], i: usize, cw: f32, sure: bool) -> bool { self.seam(&l[i], cw, sure).bare && !Self::parted(l, i) }
    /// Kutunun üst ve alt boşluğu, içindekilerin taşan boşluklarıyla birlikte. Derin sayfada her kutu bir kez hesaplanır
    fn seam(&self, b: &Bx, cw: f32, sure: bool) -> Seam {
        if let Some(s) = b.seam.get().filter(|s| s.gen == self.gen && s.cw.is_none_or(|w| w == cw) && s.sure.is_none_or(|v| v == sure)) { return s }
        let (s, e) = (&b.s, self.edges(&b.s, cw));
        let open = !b.root() && self.void(b);
        // Boyu belli olmayan kutunun içindeki yüzde, `auto` sayılır
        let pct = s.h.part();
        let auto = matches!(s.h, Len::Auto) || pct && !sure;
        let zero = |h: &Len| self.px(s, h, None).is_none_or(|v| v == 0.0);
        let mut hangs = pct;
        let mut part = [&s.m[0], &s.m[2], &s.p[0], &s.p[2]].iter().any(|l| l.part());
        let mut kid = |k: &Bx| { let s = self.seam(k, cw, !auto); part |= s.cw.is_some(); hangs |= pct && s.sure.is_some(); s };
        let (mut top, mut bot) = (self.or0(s, &s.m[0], cw), self.or0(s, &s.m[2], cw));
        if open && e[0] == 0.0 {
            for (i, k) in b.kids.iter().enumerate().filter(|(_, k)| k.flow()) {
                if Self::parted(&b.kids, i) { break }
                let k = kid(k);
                top = join(top, k.top);
                if !k.bare { break }
                top = join(top, k.bot);
            }
        }
        if open && e[2] == 0.0 && auto && s.aspect.is_none() && zero(&s.minh) {
            for (i, k) in b.kids.iter().enumerate().rev().filter(|(_, k)| k.flow()) {
                let k = kid(k);
                bot = join(bot, k.bot);
                if !k.bare || Self::parted(&b.kids, i) { break }
                bot = join(bot, k.top);
            }
        }
        let bare = open && b.k == Kind::Block && b.mark.is_none() && (auto || !pct && zero(&s.h)) && zero(&s.minh) && s.aspect.is_none() && e[0] == 0.0 && e[2] == 0.0
            && b.kids.iter().enumerate().filter(|(_, k)| k.flow()).all(|(i, k)| kid(k).bare && !Self::parted(&b.kids, i));
        let r = Seam { gen: self.gen, cw: part.then_some(cw), sure: hangs.then_some(sure), top, bot, bare };
        b.seam.set(Some(r));
        r
    }

    /// Satırında hiçbir şey olmayan kutu (boş `<span>`): satır açmaz, boşluklar içinden geçer
    fn void(&self, b: &Bx) -> bool {
        b.inl.iter().all(|i| match i {
            Inl::Open(s, _) => (1..4).step_by(2).all(|i| self.edges(s, 0.0)[i] + self.or0(s, &s.m[i], 0.0) == 0.0),
            Inl::Close => true,
            Inl::Text(t, s, _) => !matches!(s.white, White::Pre | White::PreWrap | White::PreLine) && t.trim_matches([' ', '\n', '\t', '\r', '\u{c}']).is_empty(),
            _ => false,
        })
    }

    pub fn page(&mut self, b: &mut Bx) -> f32 {
        self.sh.rezero();
        let (vw, vh) = (self.env.vw, self.env.vh);
        let mut f = Floats::default();
        self.block(b, vw, Some(vh), None, None, &mut f, 0.0, 0.0);
        b.y = self.mtop(b, vw, true).max(0.0);
        // <html> kendi kenar boşluğu kadar içeridedir; `margin: auto` ile ortalanır
        let hs = b.s.clone();
        let side = |me: &Self, i: usize| me.px(&hs, &hs.m[i], Some(vw));
        b.x = match (side(self, 3), side(self, 1)) { (None, None) => (vw - b.w) / 2.0, (None, Some(r)) => vw - b.w - r, (Some(l), _) => l };
        self.place(b, (0.0, 0.0, vw, vh));
        b.y + b.h.max(b.deep)
    }

    /// Kutuyu `cw` genişliğindeki alana yerleştirir. `fw`/`fh`: kenar kutusu için dayatılan boyut.
    #[allow(clippy::too_many_arguments)]
    fn block(&mut self, b: &mut Bx, cw: f32, ch: Option<f32>, fw: Option<f32>, fh: Option<f32>, fl: &mut Floats, ox: f32, oy: f32) {
        if self.work == 0 {
            return;
        }
        self.work -= 1;
        self.stamp(b);
        let root = b.root();
        let key = [cw, ch.unwrap_or(-1.0), fw.unwrap_or(-1.0), fh.unwrap_or(-1.0)];
        // Yanında float olmayan bloğun içi de yalnızca bu ölçülere bağlıdır
        let alone = root || fl.0.is_empty();
        b.want = key;
        if let Some(d) = b.done.iter().find(|d| alone && d.key == key).filter(|_| self.light || b.seen == Some(key)) {
            (b.w, b.h, b.base) = (d.w, d.h, d.base);
            fl.0.extend(d.left.iter().map(|f| (f.0, f.1 + ox, f.2 + oy, f.3 + ox, f.4 + oy)));
            return;
        }
        b.loosen();
        b.sunk = 0.0;
        b.seen = None;
        let s = b.s.clone();
        let e = self.edges(&s, cw);
        let (px, py) = (e[1] + e[3], e[0] + e[2]);
        let side = |v: f32, p: f32| if s.border_box { v.max(p) } else { v + p };
        let (ml, mr) = (self.or0(&s, &s.m[3], cw), self.or0(&s, &s.m[1], cw));
        // Kutu, dolgusundan ve kenarlığından küçük olamaz
        let (fw, fh) = (fw.map(|v| v.max(px)), fh.map(|v| v.max(py)));
        if matches!(b.k, Kind::Image(_) | Kind::Control) {
            let (w, h) = self.natural(b, Some(cw), ch);
            b.w = fw.unwrap_or(w + px);
            b.h = fh.unwrap_or_else(|| {
                // Genişlik dayatıldıysa resmin oranı korunur
                match &b.k { Kind::Image(_) if w > 0.0 && fw.is_some() && matches!(s.h, Len::Auto) => (b.w - px) * h / w + py, _ => h + py }
            });
            b.seen = Some(key);
            b.done = vec![Done { key, w: b.w, h: b.h, base: b.base, left: vec![] }];
            return;
        }
        let minw = self.px(&s, &s.minw, Some(cw)).map_or(px, |v| side(v, px));
        let maxw = self.px(&s, &s.maxw, Some(cw)).map_or(f32::INFINITY, |v| side(v, px));
        // Düğme, `display: flex` olsa da içeriği kadar geniştir
        let button = b.node.is_some_and(|n| self.dom.tag(n) == "button");
        let mut w = match (fw, self.px(&s, &s.w, Some(cw))) {
            (Some(w), _) => w,
            // Tablo yazılı genişliğinden taşan sütunlarla birlikte genişler
            (_, Some(w)) if b.k == Kind::Table => side(w, px).max(self.content(b).0 + px),
            (_, Some(w)) => side(w, px),
            (_, None) if b.k == Kind::Table || matches!(s.w, Len::Fit | Len::MaxC | Len::MinC) || matches!(s.display, Display::InlineBlock | Display::InlineFlex | Display::InlineGrid) || s.float != 0 || b.out() || button => {
                let was = std::mem::replace(&mut self.tall.0, ch.unwrap_or(-1.0));
                let (lo, hi) = self.intrinsic(b);
                self.tall.0 = was;
                let m = ml + mr;
                match s.w { Len::MinC => lo - m, Len::MaxC => hi - m, _ => (hi - m).min((cw - m).max(lo - m)) }
            }
            // Boyu ve oranı yazılı kutunun eni bunlardan çıkar
            (_, None) if s.aspect.is_some() && b.k != Kind::Table && !matches!(s.h, Len::Auto) && self.px(&s, &s.h, ch).is_some() => {
                let (a, h) = (s.aspect.unwrap_or(1.0), side(self.px(&s, &s.h, ch).unwrap_or(0.0), py));
                let w = if s.border_box { (h * a).max(px) } else { (h - py) * a + px };
                if s.scroll || !matches!(s.minw, Len::Auto) { w } else { w.max(self.intrinsic(b).0 - ml - mr) }
            }
            _ => cw - ml - mr,
        };
        if fw.is_none() {
            w = w.min(maxw).max(minw);
            // İçeriği daha geniş olan tablo üst sınırı da aşar
            if b.k == Kind::Table && maxw < f32::INFINITY { w = w.max(self.content(b).0 + px) }
        }
        b.w = w;
        let iw = (w - px).max(0.0);
        let minh = self.px(&s, &s.minh, ch).map_or(py, |v| side(v, py));
        let maxh = self.px(&s, &s.maxh, ch).map_or(f32::INFINITY, |v| side(v, py));
        let fixed = fh.or_else(|| self.px(&s, &s.h, ch).map(|v| side(v, py))).or_else(|| s.aspect.map(|a| if s.border_box { w / a } else { iw / a + py })).map(|h| if fh.is_some() { h } else { h.min(maxh).max(minh) });
        let free = s.aspect.is_some() && fh.is_none() && self.px(&s, &s.h, ch).is_none() && !s.clip && !s.scroll;
        // Oranı yazılı esnek kutu, içeriği daha uzunsa onun boyunu alır
        let fixed = if free && matches!(b.k, Kind::Flex | Kind::Grid) && !b.kids.is_empty() {
            let was = std::mem::replace(&mut self.tall.0, -1.0);
            let h = if b.k == Kind::Flex { self.flex(b, iw, None, (minh - py).max(0.0), &e) } else { self.grid(b, iw, None, &e) } + py;
            self.tall.0 = was;
            fixed.map(|f| f.max(h.min(maxh)))
        } else { fixed };
        let ih = fixed.map(|h| (h - py).max(0.0));
        // Eski kipte yüzdeyle yazılan boy, boyu belli olmayan üstleri atlayıp ekrana dayanır
        let ih0 = ih;
        let ih = if self.dom.quirks && ih.is_none() && matches!(b.k, Kind::Block) && !b.out() && s.float == 0 && matches!(s.display, Display::Block | Display::ListItem) { ch.map(|h| (h - py - if b.node.is_some_and(|n| self.dom.tag(n) == "body") { self.or0(&s, &s.m[0], cw) + self.or0(&s, &s.m[2], cw) } else { 0.0 }).max(0.0)) } else { ih };
        b.frags.clear();
        b.nudged.clear();
        b.base = None;
        let was = std::mem::replace(&mut self.tall.0, ih0.unwrap_or(-1.0));
        let inner = match b.k {
            Kind::Flex => self.flex(b, iw, ih, (minh - py).max(0.0), &e),
            Kind::Grid => self.grid(b, iw, ih, &e),
            Kind::Table => self.table(b, iw, ih, &e),
            Kind::Math => self.math(b, iw, &e).1,
            _ if root && s.multicol != (0, None) => self.multicol(b, iw, &e, cw),
            _ if root => {
                let mut f = Floats::default();
                let h = self.flow(b, iw, ih, &mut f, 0.0, 0.0, &e, cw);
                h.max(f.clear(0.0, 3))
            }
            _ => self.flow(b, iw, ih, fl, ox + e[3], oy + e[0], &e, cw),
        };
        let inner = if s.clamp > 0 && s.boxy && matches!(b.k, Kind::Block) { self.clamp(b, inner, iw, &e) } else { inner };
        // Boş maddenin de imi kadar satırı vardır
        let inner = if b.mark.is_some() && b.kids.is_empty() && b.inl.is_empty() { let f = self.sh.suit(&s); let (a, d) = self.strut(&s, f); inner.max(a + d) } else { inner };
        // max-height'a dayanan esnek kutu, içindekileri o boya göre yeniden paylaştırır
        let inner = if fixed.is_none() && inner + py > maxh.max(minh) + 0.5 && matches!(b.k, Kind::Flex | Kind::Grid) {
            let ih = Some((maxh.max(minh) - py).max(0.0));
            if b.k == Kind::Flex { self.flex(b, iw, ih, 0.0, &e) } else { self.grid(b, iw, ih, &e) }
        } else { inner };
        // min-height'tan artan yer de satırlara dağılır
        let inner = if fixed.is_none() && b.k == Kind::Grid && inner + py < minh - 0.5 { self.grid(b, iw, Some(minh - py), &e) } else { inner };
        self.tall.0 = was;
        if s.rtl { match b.k { Kind::Flex => self.mirror(b, iw, &e, !s.column), Kind::Grid | Kind::Table => self.mirror(b, iw, &e, false), _ => {} } }
        // aspect-ratio içerik daha uzunsa büyür
        b.h = match fixed {
            Some(h) if free => h.max(inner + py),
            // Tablonun yazılı boyu alt sınırdır
            Some(h) if b.k == Kind::Table => h.max(inner + py),
            Some(h) => h,
            None => (inner + py).min(maxh).max(minh),
        };
        // Çerçeve, alanın adının ortasından geçer
        if b.k == Kind::Block && b.node.is_some_and(|n| self.dom.tag(n) == "fieldset") {
            b.caps[0] = 0.0;
            if let Some(i) = b.legend(self.dom) {
                let (h, line) = (b.kids[i].h, s.border(0));
                b.kids[i].y = 0.0;
                b.kids.iter_mut().enumerate().filter(|k| k.0 != i).for_each(|k| k.1.y -= line.min(h));
                b.caps[0] = ((h - line) / 2.0).max(0.0);
                if fixed.is_none() { b.h = (b.h - line.min(h)).max(minh) }
            }
        }
        // Düğmenin içeriği dikeyde ortalanır
        let d = (b.h - inner - py) / 2.0;
        if d > 0.0 && button && b.k == Kind::Block {
            b.sink(d);
            b.base = b.base.map(|(x, y)| (x + d, y + d));
        }
        if alone {
            let left = if root { vec![] } else { fl.0.iter().map(|f| (f.0, f.1 - ox, f.2 - oy, f.3 - ox, f.4 - oy)).collect() };
            b.done.retain(|d| d.key != key);
            if b.done.len() > 3 { b.done.remove(0); }
            b.done.push(Done { key, w: b.w, h: b.h, base: b.base, left });
            if !self.light || b.whole() { b.seen = Some(key) }
        }
    }
    /// `columns`: içerik dar bir sütuna dizilir, sonra satır satır (ya da blok blok) eşit boylu sütunlara dağıtılır
    fn multicol(&mut self, b: &mut Bx, iw: f32, e: &[f32; 4], cw: f32) -> f32 {
        let s = b.s.clone();
        let gap = if s.gap.1 == crate::css::ZERO { s.size } else { self.or0(&s, &s.gap.1, iw) };
        let least = s.multicol.1.as_ref().and_then(|l| self.px(&s, l, None)).filter(|w| *w > 0.0);
        let fit = least.map_or(f32::MAX, |w| ((iw + gap) / (w.min(iw) + gap)).floor().max(1.0));
        let n = if s.multicol.0 > 0 { (s.multicol.0 as f32).min(fit) } else { fit }.clamp(1.0, 100.0);
        let w = ((iw - gap * (n - 1.0)) / n).max(1.0);
        let mut f = Floats::default();
        let h = self.flow(b, w, None, &mut f, 0.0, 0.0, e, cw);
        let h = h.max(f.clear(0.0, 3));
        // Bölünmeyen parçalar: (üstü, altı)
        let mut l = vec![];
        pieces(b, -e[0], &mut l);
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        if n < 2.0 || l.is_empty() { return h }
        // Verilen boyda her parçanın kaçıncı sütuna düştüğü ve sütunların başları
        let fill = |tall: f32| {
            let mut tops = vec![0f32];
            for (i, p) in l.iter().enumerate() {
                let last = tops[tops.len() - 1];
                if p.1 - last <= tall + 1.5 || p.0 <= last + 0.5 { continue }
                // Paragrafın ilk satırı dipte, son satırı tepede yalnız kalmaz
                let q = if i > 0 && (l[i - 1].2 == 1 || p.2 == 2) && l[i - 1].0 > last + 0.5 { l[i - 1].0 } else { p.0 };
                tops.push(q);
            }
            tops
        };
        let (mut lo, mut hi) = (l.iter().map(|p| p.1 - p.0).fold(0f32, f32::max).max(h / n), h);
        for _ in 0..24 { let m = (lo + hi) / 2.0; if fill(m).len() as f32 <= n { hi = m } else { lo = m } }
        let tops = fill(hi);
        let of = |y: f32| tops.iter().rposition(|t| y >= *t - 0.5).unwrap_or(0);
        let mut tall = 0f32;
        for p in &l { tall = tall.max(p.1 - tops[of(p.0)]) }
        spill(b, -e[0], 0, &tops, w + gap);
        tall
    }
    /// `-webkit-line-clamp`: kutu son izin verilen satırda biter, o satıra üç nokta konur
    fn clamp(&mut self, b: &mut Bx, inner: f32, iw: f32, e: &[f32; 4]) -> f32 {
        // İçerideki bütün satırlar: (kutuya giden yol, kutunun yeri, taban çizgisi)
        fn gather(b: &Bx, at: &mut Vec<usize>, x: f32, y: f32, out: &mut Vec<(Vec<usize>, f32, f32, f32)>) {
            let mut last = f32::MIN;
            for f in &b.frags { if let Frag::Text { base, .. } = f { if *base > last + 1.0 { out.push((at.clone(), x, y, *base)); last = *base } } }
            for (i, k) in b.kids.iter().enumerate().filter(|(_, k)| k.flow() && matches!(k.k, Kind::Block)) { at.push(i); gather(k, at, x + k.x, y + k.y, out); at.pop(); }
        }
        let (mut l, most) = (vec![], b.s.clamp as usize);
        gather(b, &mut vec![], 0.0, 0.0, &mut l);
        if l.len() <= most { return inner }
        let (path, x, y, line) = l.swap_remove(most - 1);
        let own = path.is_empty();
        let mut k = &mut *b;
        for i in path { k = &mut k.kids[i] }
        let s = k.s.clone();
        let f = self.sh.suit(&s);
        let low = y + line + self.strut(&s, f).1;
        if own { k.frags.retain(|f| match f { Frag::Text { base, .. } => *base <= line + 1.0, Frag::Box { y, .. } => *y < line }) }
        // Satırın sonundan, üç nokta sığana dek harf silinir
        let right = e[3] + iw - x;
        while let Some(i) = k.frags.iter().rposition(|f| matches!(f, Frag::Text { base, .. } if (*base - line).abs() <= 1.0)) {
            let first = !k.frags[..i].iter().any(|f| matches!(f, Frag::Text { base, .. } if (*base - line).abs() <= 1.0));
            let Frag::Text { x, w, text, s, .. } = &mut k.frags[i] else { break };
            if text.ends_with('…') { break }
            let f = self.sh.suit(&s);
            let dots = self.sh.width(f, s.size, s.spacing, "…");
            let mut t = text.trim_end().to_string();
            let mut wide = self.sh.width(f, s.size, s.spacing, &t);
            while !t.is_empty() && *x + wide + dots > right + 0.5 { t.pop(); wide = self.sh.width(f, s.size, s.spacing, &t) }
            if t.is_empty() && !first { k.frags.remove(i); continue }
            (*w, *text) = (wide + dots, t + "…");
            break;
        }
        low - e[0]
    }
    /// Ölçüsü sorulmuş kutunun içindekiler, son istenen ölçülere göre yerlerine oturur
    fn settle(&mut self, k: &mut Bx) {
        if k.settled() { return }
        let ([cw, ch, fw, fh], o) = (k.want, |v: f32| (v != -1.0).then_some(v));
        self.block(k, cw, o(ch), o(fw), o(fh), &mut Floats::default(), 0.0, 0.0);
    }
    /// Esnek kutu, öğelerini birkaç kez ölçer; hepsi bitince, sonuç gerekliyse içleri yerleştirilir
    fn tidy(&mut self, light: bool, kids: &mut [Bx]) {
        self.light = light;
        if !light { for k in kids { self.settle(k) } }
    }

    #[allow(clippy::too_many_arguments)]
    fn flow(&mut self, b: &mut Bx, iw: f32, ih: Option<f32>, fl: &mut Floats, ox: f32, oy: f32, e: &[f32; 4], cw: f32) -> f32 {
        if !b.inl.is_empty() {
            if b.s.trim == 0 { return self.even(b, iw, ih, fl, ox, oy, e) }
            // Satırın harflerin üstünde ve altında bıraktığı boşluk kırpılır
            let s = b.s.clone();
            let f = self.sh.suit(&s);
            let (a, d) = self.strut(&s, f);
            let fc = self.sh.face(f).clone();
            let caps = fc.caps();
            let top = if s.trim & 1 > 0 { a - s.size * match s.edge.0 { 1 => caps.0, 2 => caps.1, _ => fc.asc } } else { 0.0 };
            let low = if s.trim & 2 > 0 { d - s.size * if s.edge.1 == 1 { 0.0 } else { fc.desc } } else { 0.0 };
            return (self.even(b, iw, ih, fl, ox, oy - top, e) - top - low).max(0.0);
        }
        // İlk/son çocuğun boşluğu dışarı taşıyorsa burada sayılmaz
        let (open_t, open_b) = (e[0] == 0.0 && !b.root(), e[2] == 0.0 && !b.root() && (matches!(b.s.h, Len::Auto) || b.s.h.part() && ih.is_none()) && b.s.aspect.is_none() && self.px(&b.s, &b.s.minh, None).is_none_or(|v| v == 0.0));
        let (_, sure) = (cw, ih.is_some());
        let (mut y, mut pend, mut first) = (0f32, 0f32, true);
        let mut kids = std::mem::take(&mut b.kids);
        let bare: Vec<bool> = (0..kids.len()).map(|i| kids[i].flow() && self.hollow(&kids, i, iw, sure)).collect();
        let cut: Vec<bool> = (0..kids.len()).map(|i| Self::parted(&kids, i)).collect();
        let last = (0..kids.len()).rev().find(|i| kids[*i].flow() && !bare[*i]);
        for (i, c) in kids.iter_mut().enumerate() {
            let s = c.s.clone();
            if c.out() {
                (c.x, c.y) = (e[3], e[0] + y + pend.max(0.0));
                continue;
            }
            if s.float != 0 {
                self.float(c, iw, ih, fl, ox, oy + y + pend.max(0.0), e, oy);
                continue;
            }
            let over = first && open_t && !cut[i];
            let mt = if over || open_b && last.is_none_or(|l| i > l) { 0.0 } else { self.mtop(c, iw, sure) };
            let mb = if over && bare[i] || open_b && last.is_none_or(|l| i >= l) { 0.0 } else { self.mbot(c, iw, sure) };
            let mut top = y + join(pend, mt);
            if first {
                top = y + pend + mt;
            }
            if s.clear != 0 {
                top = top.max(fl.clear(oy + top, s.clear) - oy);
            }
            let (mut x, mut avail, mut wide) = (0f32, iw, None);
            if c.root() && !fl.0.is_empty() {
                // Kendi alanını kuran kutu float'ın yanına sığar, sığmazsa altına iner
                let e = self.edges(&s, iw);
                let known = !matches!(c.k, Kind::Image(_) | Kind::Control) && !matches!(s.w, Len::Fit | Len::MaxC | Len::MinC);
                wide = self.px(&s, &s.w, Some(iw)).filter(|_| known).map(|w| if s.border_box { w.max(e[1] + e[3]) } else { w + e[1] + e[3] });
                let sides = self.or0(&s, &s.m[3], iw) + self.or0(&s, &s.m[1], iw);
                let need = match wide { Some(w) if c.k != Kind::Table => w + sides, w => self.intrinsic(c).0.min(iw).max(w.map_or(0.0, |w| w + sides)) };
                loop {
                    let (l, r) = fl.band(oy + top, 1.0, ox, ox + iw);
                    if r - l >= need - 0.5 {
                        (x, avail) = (l - ox, r - l);
                        break;
                    }
                    match fl.next(oy + top) {
                        Some(n) => top = n - oy,
                        None => break,
                    }
                }
            }
            let ml = self.or0(&s, &s.m[3], iw);
            // Yazılı genişliğin yüzdesi float'ın yanında kalan yere değil, içinde bulunduğu kutuya göredir
            self.block(c, if wide.is_some() { iw } else { avail }, ih, None, None, fl, ox + x + ml, oy + top);
            let (al, ar) = (matches!(s.m[3], Len::Auto), matches!(s.m[1], Len::Auto));
            let mr = self.or0(&s, &s.m[1], iw);
            let free = avail - c.w - ml - mr;
            c.x = e[3] + x + ml + if al && ar { (free / 2.0).max(0.0) } else if al { free.max(0.0) } else if b.s.mid > 0 && !ar { if b.s.mid == 1 { free / 2.0 } else { free }.max(0.0) } else if b.s.rtl && !ar && b.s.mid == 0 { free } else { 0.0 };
            c.y = e[0] + top + if bare[i] && !over && mt == 0.0 { join(pend, self.mtop(c, iw, sure)) - pend } else { 0.0 };
            if c.s.scroll && c.k == Kind::Block {
                // Kendi içinde kayan bloğun yazı çizgisi dışarıya görünmez
            } else if b.base.is_none() {
                b.base = c.base.map(|x| (x.0 + c.y, x.1 + c.y));
            } else if let (Some(a), Some(l)) = (b.base.as_mut(), c.base) {
                a.1 = l.1 + c.y;
            }
            if c.h == 0.0 && bare[i] {
                pend = join(pend, join(mt, mb));
            } else {
                y = top + c.h;
                pend = mb;
                first = false;
            }
        }
        b.kids = kids;
        (y + if open_b { 0.0 } else { pend }).max(0.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn float(&mut self, c: &mut Bx, iw: f32, ih: Option<f32>, fl: &mut Floats, ox: f32, y: f32, e: &[f32; 4], oy: f32) {
        let s = c.s.clone();
        let m: [f32; 4] = std::array::from_fn(|i| self.or0(&s, &s.m[i], iw));
        self.block(c, iw, ih, None, None, &mut Floats::default(), 0.0, 0.0);
        let (w, h) = (c.w + m[1] + m[3], c.h + m[0] + m[2]);
        // Sonraki float öncekinden yukarı çıkamaz
        let mut y = fl.0.last().map_or(y, |f| y.max(f.2));
        if s.clear != 0 {
            y = fl.clear(y, s.clear);
        }
        let (l, r) = loop {
            let (l, r) = fl.band(y, h, ox, ox + iw);
            if r - l >= w - 0.5 {
                break (l, r);
            }
            match fl.next(y) {
                Some(n) => y = n,
                None => break (l, r),
            }
        };
        let x = if s.float < 0 { l } else { r - w };
        fl.0.push((s.float, x, y, x + w, y + h));
        c.x = e[3] + x - ox + m[3];
        c.y = e[0] + y - oy + m[0];
    }

    /// `text-wrap: balance`: satır sayısını artırmayan en dar enle yeniden bölünür. Uzun yazıda ve float'ların yanında uygulanmaz
    #[allow(clippy::too_many_arguments)]
    fn even(&mut self, b: &mut Bx, iw: f32, ih: Option<f32>, fl: &mut Floats, ox: f32, oy: f32, e: &[f32; 4]) -> f32 {
        let (marks, base) = (b.frags.len(), b.base);
        let h = self.lines(b, iw, ih, fl, ox, oy, e);
        let n = self.rows;
        if !b.s.balance || self.light || !(2..=6).contains(&n) || !fl.0.is_empty() || b.inl.iter().any(|i| matches!(i, Inl::Atom(_))) { return h }
        let mut go = |me: &mut Self, w: f32| {
            b.frags.truncate(marks);
            b.base = base;
            me.trim = iw - w;
            let h = me.lines(b, iw, ih, fl, ox, oy, e);
            me.trim = 0.0;
            h
        };
        let (mut lo, mut hi) = (iw / n as f32, iw);
        while hi - lo > 1.0 {
            let w = (lo + hi) / 2.0;
            go(self, w);
            if self.rows > n { lo = w } else { hi = w }
        }
        go(self, hi)
    }

    /// Satır içi içerik: kelimeleri satırlara böler, taban çizgisine oturtur.
    #[allow(clippy::too_many_arguments)]
    fn lines(&mut self, b: &mut Bx, iw: f32, ih: Option<f32>, fl: &mut Floats, ox: f32, oy: f32, e: &[f32; 4]) -> f32 {
        let inl = std::mem::take(&mut b.inl);
        let bs = b.s.clone();
        let mut st = Lines { y: 0.0, cur: vec![], x: 0.0, brk: None, open: vec![], first: true, count: 0, keep: vec![], wait: vec![] };
        let mut space = false; // önceki karakter boşluk mu (boşluklar birleşir)
        for i in &inl {
            match i {
                Inl::Text(t, s, n) => {
                    let f = self.sh.suit(&s);
                    let t = crate::yon::join(case(self.sh.sign(f, t).as_deref().unwrap_or(t), s.upper, self.tr));
                    let (a, d) = self.strut(s, f);
                    let shift = self.shift(s);
                    let keep = matches!(s.white, White::Pre | White::PreWrap);
                    let wrap = !matches!(s.white, White::Nowrap | White::Pre);
                    let sw = self.sh.glyph(f, ' ').adv * s.size + s.spacing + s.gapw;
                    let mut word = String::new();
                    let mut col = 0;
                    let (mut it, mut prev) = (t.chars().chain(['\u{0}']), None);
                    while let Some(c) = it.next() {
                        let nl = c == '\n' && !matches!(s.white, White::Normal | White::Nowrap);
                        let ws = matches!(c, ' ' | '\n' | '\t' | '\r' | '\u{c}');
                        let cjk = matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}');
                        if ws || c == '\0' || c == '\u{200b}' || cjk {
                            if !word.is_empty() {
                                let w = self.sh.width(f, s.size, s.spacing, &word);
                                self.word(&mut st, b, Piece { k: P::Word(std::mem::take(&mut word), s.clone(), *n), x: 0.0, w, a, d, shift }, wrap, f, iw, fl, ox, oy, e);
                                space = false;
                            }
                            if c == '\0' {
                                break;
                            }
                        }
                        if nl {
                            self.finish(&mut st, b, iw, fl, ox, oy, e, true);
                            space = true;
                            col = 0;
                        } else if ws {
                            let n2 = if keep && c == '\t' { 8 - col % 8 } else { 1 };
                            col += n2;
                            if keep || !space {
                                if !keep && st.cur.iter().all(|p| matches!(p.k, P::Open(..) | P::Close)) {
                                    // satır başındaki boşluk
                                    if wrap { st.brk = Some(st.cur.len()) }
                                    space = true;
                                    continue;
                                }
                                let near = self.sh.gap(f, prev.take(), ahead(&it)) * s.size;
                                for i in 0..n2 {
                                    st.push(Piece { k: P::Space(s.clone(), *n), x: 0.0, w: if i == 0 { sw + near } else { sw }, a, d, shift });
                                }
                            }
                            if wrap {
                                st.brk = Some(st.cur.len());
                            }
                            space = !keep;
                        } else if c == '\u{200b}' {
                            st.brk = Some(st.cur.len());
                        } else {
                            col += 1;
                            word.push(c);
                            prev = Some(c);
                            if cjk || (matches!(c, '-' | '–' | '—') && word.chars().nth(1).is_some()) && wrap || s.breaks && word.len() >= 400 {
                                let w = self.sh.width(f, s.size, s.spacing, &word);
                                self.word(&mut st, b, Piece { k: P::Word(std::mem::take(&mut word), s.clone(), *n), x: 0.0, w, a, d, shift }, wrap, f, iw, fl, ox, oy, e);
                                st.brk = Some(st.cur.len());
                                space = false;
                            }
                        }
                    }
                }
                Inl::Br(s) => {
                    let f = self.sh.suit(&s);
                    let (a, d) = self.strut(s, f);
                    st.push(Piece { k: P::Word(String::new(), s.clone(), 0), x: 0.0, w: 0.0, a, d, shift: 0.0 });
                    self.finish(&mut st, b, iw, fl, ox, oy, e, true);
                    if s.clear > 0 { st.y = st.y.max(fl.clear(oy + st.y, s.clear) - oy) }
                    space = true;
                }
                Inl::Atom(k) => {
                    let mut c = std::mem::replace(&mut b.kids[*k], Bx::new(None, bs.clone(), Kind::Block));
                    let s = c.s.clone();
                    if c.out() {
                        // Blok, satırda yazı varsa altına iner
                        let down = if !s.flowy && !st.cur.is_empty() { s.line_height().max(bs.line_height()) } else { 0.0 };
                        (c.x, c.y) = (e[3] + if s.flowy { st.x } else { 0.0 }, e[0] + st.y + down);
                    } else if s.float != 0 {
                        // Satırda yer yoksa float, satır bittikten sonra bir alta yerleşir
                        let (l, r) = fl.band(oy + st.y, 1.0, ox, ox + iw);
                        if !st.wait.is_empty() || st.x > 0.0 && st.x + self.px(&s, &s.w, Some(iw)).map_or_else(|| self.intrinsic(&mut c).1.min(iw), |w| w) > r - l {
                            st.wait.push(*k);
                        } else {
                            self.float(&mut c, iw, ih, fl, ox, oy + st.y, e, oy);
                        }
                    } else {
                        self.block(&mut c, iw, ih, None, None, &mut Floats::default(), 0.0, 0.0);
                        let m: [f32; 4] = std::array::from_fn(|i| self.or0(&s, &s.m[i], iw));
                        let full = c.h + m[0] + m[2];
                        let base = match (&c.k, c.base) {
                            (Kind::Image(_), _) => full,
                            // İşaret kutusu satırın çizgisine oturur
                            (Kind::Control, _) if c.node.is_some_and(|n| self.dom.tag(n) == "input" && matches!(self.dom.attr(n, "type").unwrap_or(""), "checkbox" | "radio")) => m[0] + c.h,
                            (Kind::Control, _) => {
                                let f = self.sh.suit(&s);
                                let fc = self.sh.face(f).clone();
                                m[0] + c.h / 2.0 + (fc.asc - fc.desc) * s.size / 2.0
                            }
                            (_, Some(l)) if !s.clip && !s.scroll => m[0] + l.1,
                            _ => full,
                        };
                        let shift = self.shift(&s);
                        let w = c.w + m[1] + m[3];
                        b.kids[*k] = c;
                        if bs.white != White::Nowrap && !st.cur.is_empty() {
                            st.brk = Some(st.cur.len());
                        }
                        self.word(&mut st, b, Piece { k: P::Atom(*k), x: 0.0, w, a: base, d: full - base, shift }, true, 0, iw, fl, ox, oy, e);
                        if bs.white != White::Nowrap {
                            st.brk = Some(st.cur.len());
                        }
                        space = false;
                        continue;
                    }
                    b.kids[*k] = c;
                }
                Inl::Open(s, n) => {
                    let w = self.edges(s, iw)[3] + self.or0(s, &s.m[3], iw);
                    st.push(Piece { k: P::Open(s.clone(), *n), x: 0.0, w, a: 0.0, d: 0.0, shift: 0.0 });
                    st.open.push((s.clone(), *n));
                }
                Inl::Close => {
                    let w = st.open.pop().map_or(0.0, |(s, _)| self.edges(&s, iw)[1] + self.or0(&s, &s.m[1], iw));
                    st.push(Piece { k: P::Close, x: 0.0, w, a: 0.0, d: 0.0, shift: 0.0 });
                }
            }
        }
        // Satırı olmayan boş `<span>`in de bir yeri vardır
        if st.cur.iter().all(|p| p.w == 0.0 && matches!(p.k, P::Open(..) | P::Close | P::Space(..))) {
            for p in &st.cur { if let P::Open(s, n) = &p.k { b.frags.push(Frag::Box { x: e[3] + match bs.align { Align::Center => iw / 2.0, Align::End => iw, _ => 0.0 }, y: e[0] + st.y, w: 0.0, h: 0.0, s: s.clone(), node: *n, first: true, last: true }) } }
        }
        st.open.clear();
        if st.cur.iter().any(|p| !matches!(p.k, P::Open(..) | P::Close | P::Space(..)) || p.w > 0.0 && matches!(p.k, P::Open(..))) {
            self.finish(&mut st, b, iw, fl, ox, oy, e, true);
        }
        for k in std::mem::take(&mut st.wait) {
            let mut c = std::mem::replace(&mut b.kids[k], Bx::new(None, bs.clone(), Kind::Block));
            self.float(&mut c, iw, ih, fl, ox, oy + st.y, e, oy);
            b.kids[k] = c;
        }
        b.inl = inl;
        self.rows = st.count;
        st.y
    }

    /// Satırın bu yazı için taban çizgisinin üstü/altı (yarı aralık dahil)
    fn strut(&mut self, s: &Style, f: u16) -> (f32, f32) {
        let fc = self.sh.face(f).clone();
        let (a, d) = ((fc.asc * s.size).round(), (fc.desc * s.size).round());
        // Yazı tipinin satır aralığı satırın altına eklenir
        if s.lh == LineH::Normal { return (a, d + (fc.gap * s.size).round()) }
        let lh = s.line_height();
        let a = a + (lh - a - d) / 2.0;
        (a, lh - a)
    }
    fn shift(&self, s: &Style) -> f32 {
        match &s.valign {
            VAlign::Sub => -0.2 * s.size,
            VAlign::Super => 0.4 * s.size,
            VAlign::Shift(l) => self.px(s, l, Some(s.line_height())).unwrap_or(0.0),
            _ => 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn word(&mut self, st: &mut Lines, b: &mut Bx, mut p: Piece, wrap: bool, face: u16, iw: f32, fl: &mut Floats, ox: f32, oy: f32, e: &[f32; 4]) {
        for _ in 0..10_000 {
            let (l, r) = fl.band(oy + st.y, p.a + p.d, ox, ox + iw);
            let avail = (r - l) - self.trim - if st.count == 0 { b.s.indent } else { 0.0 };
            if st.x + p.w <= avail + 0.1 || !wrap && st.brk.is_none() {
                break;
            }
            let any = st.cur.iter().any(|q| !matches!(q.k, P::Open(..) | P::Close));
            if let Some(i) = st.brk.filter(|_| any) {
                // Son kırılabilir yerden sonrası yeni satıra geçer
                let rest = st.cur.split_off(i.min(st.cur.len()));
                st.x = st.cur.iter().map(|q| q.w).sum();
                self.finish(st, b, iw, fl, ox, oy, e, false);
                for q in rest {
                    st.push(q);
                }
                st.brk = None;
                continue;
            }
            if avail + self.trim < iw - 0.5 && !any {
                // Float'ın yanına sığmadı: altına in
                if let Some(n) = fl.next(oy + st.y) {
                    st.y = n - oy;
                    continue;
                }
            }
            // Tek başına bile sığmayan kelime
            if let P::Word(t, s, n) = &p.k {
                if s.breaks && t.chars().nth(1).is_some() && avail > s.size {
                    let (mut w, mut cut) = (st.x, 0);
                    for (i, c) in t.char_indices() {
                        let cwid = self.sh.glyph(face, c).adv * s.size + s.spacing;
                        if w + cwid > avail && i > 0 {
                            break;
                        }
                        w += cwid;
                        cut = i + c.len_utf8();
                    }
                    if cut < t.len() {
                        let (h, tl) = (t[..cut].to_string(), t[cut..].to_string());
                        let (s, n) = (s.clone(), *n);
                        let hw = self.sh.width(face, s.size, s.spacing, &h);
                        st.push(Piece { k: P::Word(h, s.clone(), n), x: 0.0, w: hw, a: p.a, d: p.d, shift: p.shift });
                        self.finish(st, b, iw, fl, ox, oy, e, false);
                        let tw = self.sh.width(face, s.size, s.spacing, &tl);
                        p = Piece { k: P::Word(tl, s, n), w: tw, ..p };
                        continue;
                    }
                }
            }
            break;
        }
        st.push(p);
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(&mut self, st: &mut Lines, b: &mut Bx, iw: f32, fl: &mut Floats, ox: f32, oy: f32, e: &[f32; 4], forced: bool) {
        let mut cur = std::mem::take(&mut st.cur);
        let s = b.s.clone();
        // Satır sonundaki boşluk yer kaplamaz
        for p in cur.iter_mut().rev() {
            match &p.k {
                P::Space(s, _) if !matches!(s.white, White::Pre) => p.w = 0.0,
                P::Open(..) | P::Close => {}
                _ => break,
            }
        }
        let f = self.sh.suit(&s);
        let (mut a, mut d) = self.strut(&s, f);
        if !cur.iter().any(|p| matches!(p.k, P::Word(..) | P::Space(..))) && cur.iter().any(|p| matches!(p.k, P::Atom(_))) && self.dom.nodes.len() < 3 {
            (a, d) = (0.0, 0.0);
        }
        let mid = 0.25 * s.size;
        let own = { let c = self.sh.face(f); (c.asc * s.size, c.desc * s.size) };
        let (mut tall, mut deep) = (0f32, 0f32);
        for p in &mut cur {
            if let P::Atom(k) = p.k {
                let va = &b.kids[k].s.valign;
                let h = p.a + p.d;
                match va {
                    VAlign::Middle => (p.a, p.d) = (h / 2.0 + mid, h / 2.0 - mid),
                    VAlign::TextTop => (p.a, p.d) = (own.0, h - own.0),
                    VAlign::TextBottom => (p.a, p.d) = (h - own.1, own.1),
                    VAlign::Top => { tall = tall.max(h); continue }
                    VAlign::Bottom => { deep = deep.max(h); continue }
                    _ => {}
                }
            }
            if matches!(p.k, P::Word(..) | P::Atom(_)) {
                a = a.max(p.a + p.shift);
                d = d.max(p.d - p.shift);
            }
        }
        // Alta yaslanan uzun kutu satırı yukarı, üste yaslanan aşağı uzatır
        if a + d < deep { a = deep - d }
        if a + d < tall { d = tall - a }
        let h = a + d;
        let (l, r) = fl.band(oy + st.y, h, ox, ox + iw);
        let indent = if st.count == 0 { s.indent } else { 0.0 };
        let total: f32 = cur.iter().map(|p| p.w).sum();
        let avail = r - l - indent;
        if s.ellipsis && s.clip && total > avail + 0.5 {
            self.ellipsis(&mut cur, avail);
        }
        // İki yana yaslı satırda artan yer boşluklara dağılır; paragrafın son satırı ve `br`den önceki satır olduğu gibi kalır
        let mut total = total;
        let gaps = cur.iter().filter(|p| matches!(p.k, P::Space(..)) && p.w > 0.0).count();
        let spread = s.align == Align::Between && !forced && gaps > 0 && total < avail - 0.01;
        if spread {
            let more = (avail - total) / gaps as f32;
            for p in &mut cur { if matches!(p.k, P::Space(..)) && p.w > 0.0 { p.w += more } }
            total = avail;
        }
        // Genişliği yazı tipininkinden başka olan boşluktan sonra yeni parça başlar
        let mut apart = false;
        let turn = s.rtl || cur.iter().any(|p| match &p.k { P::Word(t, ..) => crate::yon::may(t), P::Open(_, n) => self.dom.attr(*n, "dir").is_some(), _ => false });
        let al = match s.align { Align::Start if s.rtl && !s.side => Align::End, Align::End if s.rtl && !s.side => Align::Start, Align::Between if s.rtl && !spread => Align::End, a => a };
        let mut x = l - ox + e[3] + if s.rtl { 0.0 } else { indent } + match al { Align::Center => ((avail - total) / 2.0).max(0.0), Align::End => (avail - total).max(0.0), _ => 0.0 };
        let base = e[0] + st.y + a;
        let top = e[0] + st.y;
        let mut open: Vec<(f32, Arc<Style>, Id, bool, usize)> = st.carry(b);
        for o in &mut open {
            o.0 = x;
        }
        let marks = b.frags.len();
        let mut boxes = vec![];
        if turn { x = self.weave(b, std::mem::take(&mut cur), x, iw, (base, top, h, spread), &mut open, &mut boxes) }
        for p in cur {
            let w = p.w;
            match p.k {
                P::Word(t, s, n) if !t.is_empty() => {
                    // Aynı biçimdeki komşu kelimeleri tek parçada topla
                    if let Some(Frag::Text { x: x0, w: w0, text, s: s0, node, base: b0 }) = b.frags[marks..].last_mut() {
                        if !std::mem::take(&mut apart) && Arc::ptr_eq(s0, &s) && *node == n && (*x0 + *w0 - x).abs() < 0.01 && *b0 == base - p.shift {
                            text.push_str(&t);
                            *w0 += w;
                            x += w;
                            continue;
                        }
                    }
                    b.frags.push(Frag::Text { x, base: base - p.shift, w, text: t, s, node: n });
                }
                P::Space(s, n) if w > 0.0 && (spread || s.gapw != 0.0) => {
                    b.frags.push(Frag::Text { x, base: base - p.shift, w, text: " ".into(), s, node: n });
                    apart = true;
                }
                P::Space(s, n) if w > 0.0 => {
                    if let Some(Frag::Text { x: x0, w: w0, text, s: s0, .. }) = b.frags[marks..].last_mut() {
                        if Arc::ptr_eq(s0, &s) && (*x0 + *w0 - x).abs() < 0.01 {
                            text.push(' ');
                            *w0 += w;
                            x += w;
                            continue;
                        }
                    }
                    if s.deco != 0 || s.white == White::Pre {
                        b.frags.push(Frag::Text { x, base, w, text: " ".into(), s, node: n });
                    }
                }
                P::Atom(k) => {
                    let c = &mut b.kids[k];
                    let m0 = self.or0(&c.s, &c.s.m[0], iw);
                    c.x = x + self.or0(&c.s, &c.s.m[3], iw);
                    c.y = m0 + match c.s.valign { VAlign::Top => top, VAlign::Bottom => top + h - (p.a + p.d), _ => base - p.shift - p.a };
                }
                P::Open(s, n) => {
                    let m = self.or0(&s, &s.m[3], iw);
                    open.push((x + m, s, n, true, 0));
                }
                P::Close => {
                    if let Some((x0, s, n, first, _)) = open.pop() {
                        let m = self.or0(&s, &s.m[1], iw);
                        boxes.push((x0, x + w - m, s, n, first, true));
                    }
                }
                _ => {}
            }
            x += w;
        }
        for (x0, s, n, first, _) in open.iter().filter(|_| !turn) {
            boxes.push((*x0, x, s.clone(), *n, *first, false));
        }
        st.keep = open.into_iter().map(|o| (o.1, o.2)).collect();
        for (x0, x1, s, n, first, last) in boxes {
            let f = self.sh.suit(&s);
            let fc = self.sh.face(f).clone();
            let ed = self.edges(&s, iw);
            let (y0, y1) = (base - (fc.asc * s.size).round() - ed[0], base + (fc.desc * s.size).round() + ed[2]);
            b.frags.insert(marks, Frag::Box { x: x0, y: y0, w: x1 - x0, h: y1 - y0, s, node: n, first, last });
        }
        b.base = Some((b.base.map_or(base, |x| x.0), base));
        st.y += h;
        st.x = 0.0;
        st.brk = None;
        st.first = false;
        st.count += 1;
        for k in std::mem::take(&mut st.wait) {
            let mut c = std::mem::replace(&mut b.kids[k], Bx::new(None, s.clone(), Kind::Block));
            self.float(&mut c, iw, None, fl, ox, oy + st.y, e, oy);
            b.kids[k] = c;
        }
    }

    /// Sağdan sola yazı bulunan satır: parçalar okunuş sırasıyla gelir, görünüş sırasıyla yerlerine konur
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn weave(&mut self, b: &mut Bx, cur: Vec<Piece>, x: f32, iw: f32, (base, top, h, spread): (f32, f32, f32, bool), open: &mut Vec<(f32, Arc<Style>, Id, bool, usize)>, boxes: &mut Vec<(f32, f32, Arc<Style>, Id, bool, bool)>) -> f32 {
        let (mut text, mut at, mut held) = (String::new(), vec![], vec![]);
        // Kendi yönü yazılmış öğenin içi dışındakilerle karışmaz
        let gate = |d: &Dom, n: Id| match d.attr(n, "dir").map(str::to_ascii_lowercase).as_deref() { Some("rtl") => "\u{2067}", Some("ltr") => "\u{2066}", Some(_) => "\u{2068}", None if d.tag(n) == "bdi" => "\u{2068}", None => "" };
        for o in open.iter() { let g = gate(self.dom, o.2); held.push(!g.is_empty()); text += g }
        for p in &cur {
            let a = text.len();
            match &p.k {
                P::Word(t, ..) => text.extend(t.chars().map(|c| if matches!(c, '\n' | '\r' | '\u{2029}') { ' ' } else { c })),
                P::Space(..) => text.push(' '),
                P::Atom(_) => text.push('\u{fffc}'),
                P::Open(_, n) => { let g = gate(self.dom, *n); held.push(!g.is_empty()); text += g }
                P::Close => if held.pop() == Some(true) { text.push('\u{2069}') },
            }
            at.push((a, text.len()));
        }
        let lv = crate::yon::levels(&text, b.s.rtl);
        // İçinde yön değişen kelime bölünür
        let mut l: Vec<(Piece, u8)> = vec![];
        for (p, (from, to)) in cur.into_iter().zip(at) {
            let P::Word(t, s, n) = &p.k else {
                let v = if from < to { lv[from] } else { u8::MAX };
                l.push((p, v));
                continue;
            };
            if from == to { continue }
            let f = self.sh.suit(s);
            let mut i = from;
            while i < to {
                let j = (i..to).find(|j| lv[*j] != lv[i]).unwrap_or(to);
                let (word, v) = (&t[i - from..j - from], lv[i]);
                let w = if (i, j) == (from, to) { p.w } else { self.sh.width(f, s.size, s.spacing, word) };
                l.push((Piece { k: P::Word(if v % 2 == 1 { crate::yon::flip(word) } else { word.into() }, s.clone(), *n), x: 0.0, w, ..p }, v));
                i = j;
            }
        }
        // Öğenin başı ve sonu, bitişiğindeki içerikle birlikte gider
        let own = b.s.rtl as u8;
        for i in (0..l.len()).rev() { if l[i].1 == u8::MAX && matches!(l[i].0.k, P::Open(..)) { l[i].1 = l.get(i + 1).map_or(own, |x| if x.1 == u8::MAX { own } else { x.1 }) } }
        for i in 0..l.len() { if l[i].1 == u8::MAX { l[i].1 = if i > 0 { l[i - 1].1 } else { own } } }
        let mut end = x;
        for i in crate::yon::order(&l.iter().map(|x| x.1).collect::<Vec<_>>()) { l[i].0.x = end; end += l[i].0.w; }
        type Span = (f32, f32, Arc<Style>, Id, bool);
        let mut spans: Vec<Span> = open.iter().map(|o| (f32::MAX, f32::MIN, o.1.clone(), o.2, o.3)).collect();
        let back = b.s.rtl;
        let mut seal = |me: &Self, (x0, x1, s, n, first): Span, last: bool| if x0 <= x1 {
            // Kenar boşluğu öğenin kutusundan sayılmaz
            let (ml, mr) = (me.or0(&s, &s.m[3], iw), me.or0(&s, &s.m[1], iw));
            let (left, right) = if back { (last, first) } else { (first, last) };
            boxes.push((x0 + if left { ml } else { 0.0 }, x1 - if right { mr } else { 0.0 }, s, n, left, right));
        };
        for (p, _) in l {
            let (x, w) = (p.x, p.w);
            if let P::Open(s, n) = &p.k { spans.push((f32::MAX, f32::MIN, s.clone(), *n, true)) }
            for o in &mut spans { (o.0, o.1) = (o.0.min(x), o.1.max(x + w)) }
            match p.k {
                P::Word(text, s, node) => b.frags.push(Frag::Text { x, base: base - p.shift, w, text, s, node }),
                P::Space(s, node) if w > 0.0 && (spread || s.deco != 0) => b.frags.push(Frag::Text { x, base: base - p.shift, w, text: " ".into(), s, node }),
                P::Atom(k) => {
                    let c = &mut b.kids[k];
                    c.x = x + self.or0(&c.s, &c.s.m[3], iw);
                    c.y = self.or0(&c.s, &c.s.m[0], iw) + match c.s.valign { VAlign::Top => top, VAlign::Bottom => top + h - (p.a + p.d), _ => base - p.shift - p.a };
                }
                P::Close => if let Some(o) = spans.pop() { seal(self, o, true) },
                _ => {}
            }
        }
        *open = spans.iter().map(|o| (0.0, o.2.clone(), o.3, o.4, 0)).collect();
        for o in spans { seal(self, o, false) }
        end
    }
    /// Sağdan sola akan kutuda yerler düz bulunur, sonra enlemesine aynalanır. `edge`: satırın baş boşluğu zaten sağdakidir
    fn mirror(&mut self, b: &mut Bx, iw: f32, e: &[f32; 4], edge: bool) {
        for k in b.kids.iter_mut().filter(|k| !k.out() && k.s.display != Display::Caption) {
            if matches!(k.k, Kind::Row) { for c in k.kids.iter_mut().filter(|c| !c.out()) { c.x = k.w - c.x - c.w } continue }
            let m = if edge { 0.0 } else { self.or0(&k.s, &k.s.m[3], iw) - self.or0(&k.s, &k.s.m[1], iw) };
            k.x = 2.0 * e[3] + iw - k.x - k.w + m;
        }
    }

    fn ellipsis(&mut self, cur: &mut Vec<Piece>, avail: f32) {
        let mut x = 0.0;
        for i in 0..cur.len() {
            let w = cur[i].w;
            if let P::Word(t, s, _) = &mut cur[i].k {
                let f = self.sh.suit(&s);
                let dots = self.sh.width(f, s.size, s.spacing, "…");
                if x + w + dots > avail {
                    let mut n = x;
                    let mut out = String::new();
                    for c in t.chars() {
                        let cw = self.sh.glyph(f, c).adv * s.size + s.spacing;
                        if n + cw + dots > avail {
                            break;
                        }
                        n += cw;
                        out.push(c);
                    }
                    *t = out + "…";
                    cur[i].w = n - x + dots;
                    cur.truncate(i + 1);
                    return;
                }
            }
            x += w;
        }
    }

    // ---- flex ----

    fn flex(&mut self, b: &mut Bx, iw: f32, ih: Option<f32>, minh: f32, e: &[f32; 4]) -> f32 {
        let s = b.s.clone();
        let col = s.column;
        let (rg, cg) = (self.or0(&s, &s.gap.0, ih.unwrap_or(0.0)), self.or0(&s, &s.gap.1, iw));
        let (gap, cgap) = if col { (rg, cg) } else { (cg, rg) };
        let main = if col { ih } else { Some(iw) };
        let light = std::mem::replace(&mut self.light, true);
        let mut kids = std::mem::take(&mut b.kids);
        kids.sort_by_key(|k| k.s.order);
        /// `tall`: sütunda öğenin ölçülmüş kendi boyu; `firm`: boyu yazılmış, en azı içeriğinden bulunacak
        struct It { i: usize, base: f32, min: f32, max: f32, size: f32, m: [f32; 4], pad: f32, done: bool, tall: Option<f32>, firm: bool }
        let mut items: Vec<It> = vec![];
        let stretch = |k: &Bx| matches!(if k.s.selfa == Align::Auto { s.items } else { k.s.selfa }, Align::Stretch);
        for (i, k) in kids.iter_mut().enumerate() {
            if k.out() {
                (k.x, k.y) = (e[3], e[0]);
                continue;
            }
            let ks = k.s.clone();
            let m: [f32; 4] = std::array::from_fn(|i| self.or0(&ks, &ks.m[i], iw));
            let ke = self.edges(&ks, iw);
            let pm = if col { ke[0] + ke[2] } else { ke[1] + ke[3] };
            let side = |v: f32| if ks.border_box { v.max(pm) } else { v + pm };
            let (pw, lo, hi) = if col { (&ks.h, &ks.minh, &ks.maxh) } else { (&ks.w, &ks.minw, &ks.maxw) };
            let set = self.px(&ks, pw, main);
            let basis = match &ks.basis { Len::Auto => set, l => self.px(&ks, l, main) };
            // Verilen boydan (`flex-basis`) büyük yazılmış en ya da boy (`flex: 1; width: 200px`) alt sınır olmaz, içerik olur
            let low = matches!(lo, Len::Auto) && !ks.scroll && !matches!(k.k, Kind::Image(_) | Kind::Control) && set.zip(basis).is_some_and(|(s, b)| b < s);
            // Kabın boyu belli değilken yüzde (`flex: 1`), içeriğin boyu demektir
            let own_only = col && basis.is_none() && set.is_some();
            let mut tall = None;
            let (base, auto_min) = if col {
                let fw = self.across(k, iw, stretch(k) && !s.wrap, &m);
                let natural = if basis.is_none() || matches!(lo, Len::Auto) && set.is_none() { self.item(k, iw, None, fw, None); tall = Some(k.h); k.h } else { 0.0 };
                let own = if low || own_only { self.natural_tall(k, iw, fw) } else { f32::INFINITY };
                (basis.map_or(if own_only { own } else { natural }, side), if ks.scroll { 0.0 } else { set.map_or(natural, side).min(own) })
            } else {
                self.grown = !col && !s.wrap && matches!(s.items, Align::Auto | Align::Stretch);
                let (mi, mut ma) = self.intrinsic(k);
                // `max-content` gibi yazılmış en, daralmanın sınırı değildir
                let mi = if matches!(ks.w, Len::MaxC | Len::Fit) { self.least(k) } else { mi };
                // Taban boy, en az ve en çok sınırlarından önceki boydur
                if basis.is_none() && !matches!((lo, hi), (Len::Auto, Len::Auto)) && !matches!(k.k, Kind::Image(_) | Kind::Control) {
                    let mut t = (*ks).clone();
                    (t.minw, t.maxw) = (Len::Auto, Len::Auto);
                    let kept = (std::mem::replace(&mut k.s, t.into()), k.size.take(), k.tied.take());
                    ma = self.intrinsic(k).1;
                    (k.s, k.size, k.tied) = kept;
                }
                if self.vast(k) { ma = iw }
                if basis.is_none() && matches!(ks.w, Len::Fit) { ma = ma.min(iw.max(mi)) }
                // Boyu kaba göre gerilen kutunun eni oranından çıkar
                if let (Some(a), Some(h), true, false) = (ks.aspect, ih, stretch(k) && matches!(ks.h, Len::Auto), s.wrap) { ma = (h - m[0] - m[2]).max(0.0) * a + m[1] + m[3] }
                let mm = m[1] + m[3];
                // Resim, yazılı eninden küçük olan kendi enine kadar daralabilir
                let own = if matches!(k.k, Kind::Image(_)) && set.is_some() && matches!(lo, Len::Auto) && !self.loose(k) {
                    let mut t = (*ks).clone();
                    (t.w, t.maxw) = (Len::Auto, Len::Auto);
                    let old = std::mem::replace(&mut k.s, t.into());
                    let (w, _) = self.natural(k, Some(iw), ih);
                    k.s = old;
                    if w > 0.0 { w + pm } else { f32::INFINITY }
                } else { f32::INFINITY };
                (basis.map_or(ma - mm, side), if ks.scroll { 0.0 } else { (if low { self.least(k) } else { mi } - mm).min(set.map_or(f32::INFINITY, side)).min(own) })
            };
            // Kendiliğinden en az boy, yazılmış en çok boyu geçemez (`max-width: 70%` sütunun içi geniş olsa da)
            let cap = self.px(&ks, hi, main).map_or(f32::INFINITY, side);
            let min = self.px(&ks, lo, main).map_or(auto_min.min(cap), side).max(pm);
            let max = cap.max(min);
            items.push(It { i, base, min, max, size: base.clamp(min, max), m, pad: pm, done: false, tall, firm: set.is_some() && (col || !matches!(k.k, Kind::Image(_) | Kind::Control)) && !ks.scroll && matches!(lo, Len::Auto) });
        }
        let mm = |m: &[f32; 4]| if col { m[0] + m[2] } else { m[1] + m[3] };
        // Satırlara böl
        let mut lines: Vec<std::ops::Range<usize>> = vec![];
        let (mut a, mut x) = (0, 0.0);
        for (n, it) in items.iter().enumerate() {
            let w = it.size + mm(&it.m);
            if s.wrap && n > a && main.is_some_and(|mx| x + w > mx + 0.5) {
                lines.push(a..n);
                (a, x) = (n, 0.0);
            }
            x += w + gap;
        }
        if a < items.len() {
            lines.push(a..items.len());
        }
        let mut cross = 0f32;
        let mut main_used = 0f32;
        /// Esnek satır: öğeleri, çapraz boyu, ortak yazı çizgisi, ana eksendeki yeri ve kenar boşluklarının tuttuğu
        struct Run { r: std::ops::Range<usize>, c: f32, based: f32, total: f32, taken: f32 }
        let mut rows: Vec<Run> = vec![];
        for r in lines {
            let l = &mut items[r.clone()];
            let gaps = gap * (l.len() as f32 - 1.0);
            let taken: f32 = l.iter().map(|i| mm(&i.m)).sum::<f32>() + gaps;
            let total = main.unwrap_or_else(|| (l.iter().map(|i| i.size).sum::<f32>() + taken).max(if col { minh } else { 0.0 }));
            // Büyüme mi daralma mı: sınırlanmış boylar belirler
            let grow = l.iter().map(|i| i.size).sum::<f32>() + taken < total;
            if !grow && main.is_some() {
                // Boyu yazılmış öğe de sığmayınca içeriğine kadar küçülür
                for it in l.iter_mut().filter(|i| i.firm) {
                    let k = &mut kids[it.i];
                    if k.s.shrink == 0.0 { continue }
                    let least = if col { let fw = self.across(k, iw, stretch(k) && !s.wrap, &it.m); self.natural_tall(k, iw, fw) } else { self.least(k) - it.m[1] - it.m[3] };
                    it.min = it.min.min(least).max(0.0);
                }
            }
            for it in l.iter_mut() {
                it.size = it.base;
                let k = &kids[it.i].s;
                if (if grow { k.grow } else { k.shrink }) == 0.0 || grow && it.base > it.max || !grow && it.base < it.min {
                    it.size = it.base.clamp(it.min, it.max);
                    it.done = true;
                }
            }
            for _ in 0..l.len() + 1 {
                let used: f32 = l.iter().map(|i| if i.done { i.size } else { i.base }).sum::<f32>() + taken;
                let mut free = total - used;
                let sum: f32 = l.iter().filter(|i| !i.done).map(|i| { let k = &kids[i.i].s; if grow { k.grow } else { k.shrink * (i.base - i.pad) } }).sum();
                if sum <= 0.0 {
                    break;
                }
                if grow && sum < 1.0 {
                    free *= sum;
                }
                let mut bad = 0f32;
                let mut hit = vec![];
                for (n, it) in l.iter_mut().enumerate().filter(|(_, i)| !i.done) {
                    let k = &kids[it.i].s;
                    let want = it.base + free * if grow { k.grow } else { k.shrink * (it.base - it.pad) } / sum;
                    it.size = want.clamp(it.min, it.max);
                    bad += it.size - want;
                    if it.size != want {
                        hit.push((n, it.size > want));
                    }
                }
                if hit.is_empty() {
                    break;
                }
                for (n, up) in hit {
                    if bad == 0.0 || (bad > 0.0) == up {
                        l[n].done = true;
                    }
                }
            }
            let mut c = 0f32;
            let (mut based, mut under) = (0f32, 0f32);
            for it in l.iter() {
                let k = &mut kids[it.i];
                let ks = k.s.clone();
                if col {
                    let fw = self.across(k, iw, stretch(k) && !s.wrap, &it.m);
                    // Yükseklik değişmediyse yeniden yerleştirme
                    let same = it.tall.is_some_and(|h| (h - it.size).abs() < 0.5) && matches!(ks.h, Len::Auto);
                    self.item(k, iw, ih, fw, if same { None } else { Some(it.size) });
                    c = c.max(k.w + it.m[1] + it.m[3]);
                } else {
                    self.item(k, iw, ih, Some(it.size), None);
                    c = c.max(k.h + it.m[0] + it.m[2]);
                    if ks.selfa == Align::Baseline || ks.selfa == Align::Auto && s.items == Align::Baseline {
                        let f = self.footing(k).0;
                        (based, under) = (based.max(f + it.m[0]), under.max(k.h - f + it.m[2]));
                    }
                }
            }
            rows.push(Run { r, c: c.max(based + under), based, total, taken });
        }
        // Tek satırlı kutuda satır kutuyu doldurur; `flex-wrap` varsa artan yer `align-content`e göre paylaşılır
        let (mut lead, mut apart) = (0f32, 0f32);
        let gaps = cgap * (rows.len() as f32 - 1.0).max(0.0);
        if !s.wrap { rows.iter_mut().for_each(|r| r.c = if col { iw } else { ih.unwrap_or(r.c.max(minh)) }) }
        else if let (Some(h), false) = (if col { Some(iw) } else { ih.or((minh > 0.0).then_some(minh)) }, rows.is_empty()) {
            let n = rows.len() as f32;
            let free = h - rows.iter().map(|r| r.c).sum::<f32>() - gaps;
            let more = free.max(0.0);
            (lead, apart) = match s.content {
                Align::Center if col || ih.is_some() => (free / 2.0, 0.0),
                Align::End if col || ih.is_some() => (free, 0.0),
                Align::Center => (more / 2.0, 0.0),
                Align::End => (more, 0.0),
                Align::Between => (0.0, if n > 1.0 { more / (n - 1.0) } else { 0.0 }),
                Align::Around => (more / n / 2.0, more / n),
                Align::Evenly => (more / (n + 1.0), more / (n + 1.0)),
                Align::Start => (0.0, 0.0),
                _ => { rows.iter_mut().for_each(|r| r.c += more / n); (0.0, 0.0) }
            };
        }
        let count = rows.len() as f32;
        let whole = if col { iw } else { ih.unwrap_or((rows.iter().map(|r| r.c).sum::<f32>() + gaps).max(minh)) };
        for Run { r, c, based, total, taken } in rows {
            let l = &mut items[r];
            let used = l.iter().map(|i| i.size).sum::<f32>() + taken;
            main_used = main_used.max(used);
            let free = (total - used).max(0.0);
            let n = l.len() as f32;
            // Otomatik kenar boşlukları kalan yeri yutar
            let autos: usize = l.iter().map(|i| { let m = &kids[i.i].s.m; (if col { [&m[0], &m[2]] } else { [&m[3], &m[1]] }).iter().filter(|x| matches!(x, Len::Auto)).count() }).sum();
            let (mut p, between) = if autos > 0 { (0.0, 0.0) } else {
                let over = total - used;
                match s.justify {
                    Align::Center => (over / 2.0, 0.0),
                    Align::End if s.reverse => (0.0, 0.0),
                    Align::End => (over, 0.0),
                    Align::Between if n > 1.0 => (0.0, free / (n - 1.0)),
                    Align::Around => (free / n / 2.0, free / n),
                    Align::Evenly => (free / (n + 1.0), free / (n + 1.0)),
                    _ => (0.0, 0.0),
                }
            };
            if s.reverse && (autos == 0 || total < used) && (matches!(s.justify, Align::Auto | Align::Start) || s.justify == Align::Between && n <= 1.0) {
                p = total - used;
            }
            let share = if autos > 0 { free / autos as f32 } else { 0.0 };
            let order: Vec<usize> = if s.reverse { (0..l.len()).rev().collect() } else { (0..l.len()).collect() };
            for n in order {
                let it = &l[n];
                let k = &mut kids[it.i];
                let ks = k.s.clone();
                // Sağdan sola satırda baş boşluğu sağdakidir (yerler sonra aynalanır)
                let (first, last) = if col { (0, 2) } else if s.rtl { (1, 3) } else { (3, 1) };
                let (a0, a1) = (&ks.m[first], &ks.m[last]);
                p += if matches!(a0, Len::Auto) { share } else { it.m[first] };
                let al = if ks.selfa == Align::Auto { s.items } else { ks.selfa };
                if !col && al == Align::Stretch && matches!(ks.h, Len::Auto) && !matches!((&ks.m[0], &ks.m[2]), (Len::Auto, _) | (_, Len::Auto)) && ((c - it.m[0] - it.m[2] - k.h).abs() > 0.5 || ih.is_none() && Self::asks_tall(k, 4)) {
                    // Uzun içerik de satırın boyuna iner: taşan bölüm alanın içinde kayar
                    let ke = self.edges(&ks, iw);
                    let side = |v: f32| if ks.border_box { v } else { v + ke[0] + ke[2] };
                    let mh = self.px(&ks, &ks.maxh, ih).map_or(f32::INFINITY, side);
                    let ml = self.px(&ks, &ks.minh, ih).map_or(0.0, side);
                    self.item(k, iw, ih, Some(it.size), Some((c - it.m[0] - it.m[2]).min(mh).max(ml)));
                }
                if col && s.wrap && al == Align::Stretch && matches!(ks.w, Len::Auto) && !self.stiff(k) && !matches!((&ks.m[1], &ks.m[3]), (Len::Auto, _) | (_, Len::Auto)) {
                    if let Some(w) = self.across(k, c, true, &it.m).filter(|w| (w - k.w).abs() > 0.5) { self.item(k, iw, ih, Some(w), Some(it.size)) }
                }
                let (cs, mut m0, mut m1) = if col { (k.w, it.m[3], it.m[1]) } else { (k.h, it.m[0], it.m[2]) };
                let (mut c0, mut c1) = if col { (&ks.m[3], &ks.m[1]) } else { (&ks.m[0], &ks.m[2]) };
                // `wrap-reverse`: çapraz eksen tersten işler; yerler düz bulunur, sonra aynalanır
                if s.turned { ((m0, m1), (c0, c1)) = ((m1, m0), (c1, c0)) }
                let room = c - cs - m0 - m1;
                let q = m0 + match (matches!(c0, Len::Auto), matches!(c1, Len::Auto)) {
                    (true, true) => room.max(0.0) / 2.0,
                    (true, false) => room.max(0.0),
                    (false, true) => 0.0,
                    _ => match al { Align::Center => room / 2.0, Align::End => room, Align::Baseline if !col => based - self.footing(k).0 - m0, _ => 0.0 },
                };
                let at = lead + cross + q;
                let at = if s.turned { whole - at - cs } else { at };
                (k.x, k.y) = if col { (e[3] + at, e[0] + p) } else { (e[3] + p, e[0] + at) };
                p += it.size + if matches!(a1, Len::Auto) { share } else { it.m[last] } + gap + between;
            }
            cross += c + cgap + apart;
        }
        let cross = (cross - cgap - apart).max(0.0) - if cross > 0.0 { apart * (count - 1.0).max(0.0) } else { 0.0 };
        b.base = kids.iter().find(|k| !k.out()).map(|k| { let x = self.footing(k); (x.0 + k.y, x.1 + k.y) });
        self.tidy(light, &mut kids);
        b.kids = kids;
        if col { main_used } else { cross }
    }

    /// Esnek öğenin içinde yüzdeyle yazılmış boy var mı: gerilen öğenin boyu belli sayılır, içindeki yüzde ona göre bulunur
    fn asks_tall(k: &Bx, deep: u8) -> bool {
        k.kids.iter().any(|c| !c.out() && (c.s.h.part() || deep > 0 && matches!(c.s.h, Len::Auto) && matches!((&k.k, k.s.column), (Kind::Flex, false) | (Kind::Grid, _)) && Self::asks_tall(c, deep - 1)))
    }
    /// Öğenin ilk ve son yazı çizgisi; yazısı yoksa alt kenarı
    fn footing(&mut self, k: &Bx) -> (f32, f32) {
        if let Some(b) = k.base { return b }
        let flat = k.k != Kind::Control || k.node.is_some_and(|n| self.dom.tag(n) == "textarea" || self.dom.tag(n) == "input" && matches!(self.dom.attr(n, "type").unwrap_or(""), "checkbox" | "radio"));
        if flat { return (k.h, k.h) }
        let f = self.sh.suit(&k.s);
        let fc = self.sh.face(f);
        let y = k.h / 2.0 + (fc.asc - fc.desc) * k.s.size / 2.0;
        (y, y)
    }
    /// Boyu kendinden gelen öğe: resim ve gömülü pencere. Metin kutusu, seçim listesi ve düğme ise bulunduğu yere gerilir
    fn stiff(&self, k: &Bx) -> bool {
        match k.k { Kind::Image(_) => true, Kind::Control => !k.node.is_some_and(|n| matches!(self.dom.tag(n), "input" | "select" | "textarea")), _ => false }
    }
    /// Sütun yönlü flex'te öğenin eni: gerilir ya da içeriği kadar olur
    fn across(&mut self, k: &mut Bx, iw: f32, stretch: bool, m: &[f32; 4]) -> Option<f32> {
        let image = matches!(k.k, Kind::Image(_));
        if !matches!(k.s.w, Len::Auto) || self.stiff(k) && !image || image && !stretch { return None }
        let (mm, room) = (m[1] + m[3], iw - m[1] - m[3]);
        let w = if stretch && !matches!(k.s.m[1], Len::Auto) && !matches!(k.s.m[3], Len::Auto) { room } else if image { return None } else {
            let (lo, hi) = self.intrinsic(k);
            (hi - mm).min(room.max(lo - mm))
        };
        let s = k.s.clone();
        let e = self.edges(&s, iw);
        let side = |v: f32| if s.border_box { v.max(e[1] + e[3]) } else { v + e[1] + e[3] };
        Some(w.min(self.px(&s, &s.maxw, Some(iw)).map_or(f32::INFINITY, side)).max(self.px(&s, &s.minw, Some(iw)).map_or(e[1] + e[3], side)))
    }
    fn item(&mut self, k: &mut Bx, cw: f32, ch: Option<f32>, fw: Option<f32>, fh: Option<f32>) {
        // Flex ve grid öğeleri float alanını paylaşmaz
        self.block(k, cw, ch, fw, fh, &mut Floats::default(), 0.0, 0.0);
    }

    // ---- grid ----

    /// Sütun ya da satır tanımının açılmış hâli ve çizgi adları. `room`: yer belliyse; `count`: auto-fit için içindekilerin sayısı
    fn unroll<'a>(&self, s: &Style, t: &'a Tracks, room: Option<f32>, gap: f32, count: usize) -> (Vec<Track>, Vec<(usize, &'a str)>) {
        let mut l = t.list.clone();
        let mut more = 0;
        if let Some(rep) = t.auto.as_ref().filter(|r| !r.is_empty()) {
            let one = |t: &Track| match t { Track::Len(l) | Track::Fit(l) => self.px(s, l, room), Track::MinMax(a, z) => match (self.px(s, a, room), self.px(s, z, room)) { (Some(a), Some(z)) => Some(a.max(z)), (a, z) => z.or(a) } }.unwrap_or(100.0).max(1.0);
            let each: f32 = rep.iter().map(one).sum::<f32>() + gap * rep.len() as f32;
            let rest: f32 = l.iter().map(|t| one(t) + gap).sum();
            let mut n = room.map_or(1.0, |w| ((w + gap - rest + 0.01) / each.max(1.0)).floor().clamp(1.0, 200.0)) as usize;
            if t.fit { n = n.min(count.div_ceil(rep.len()).max(1)) }
            more = (n * rep.len()).min(500);
            let at = t.auto_at.min(l.len());
            l.splice(at..at, (0..more).map(|i| rep[i % rep.len()].clone()));
        }
        (l, t.names.iter().map(|(i, late, n)| (i + if *late { more } else { 0 }, n.as_str())).collect())
    }

    /// Izgaranın sütunları, satırları ve her öğenin yeri: (sütun, satır, sütun sayısı, satır sayısı). `kids` sıraya dizilmiş olmalı
    /// `subgrid` öğeye düşen çizgilerin adları; `axis`: 0 sütun, 1 satır
    fn marks_of(&self, s: &Style, axis: usize, room: Option<f32>, gap: f32, at: usize, n: usize) -> Vec<(usize, String)> {
        let (_, l) = self.unroll(s, if axis == 0 { &s.cols } else { &s.rows }, room, gap, 0);
        let mut out: Vec<(usize, String)> = l.into_iter().map(|x| (x.0, x.1.to_string())).collect();
        // Adlı alanlar da çizgi adı verir: "a" → "a-start", "a-end"
        let mut seen: HashMap<&str, (usize, usize)> = HashMap::new();
        for (r, row) in s.areas.iter().flat_map(|a| a.iter().enumerate()) {
            for (c, a) in row.iter().enumerate().filter(|x| x.1 != ".") { let v = if axis == 0 { c } else { r }; let e = seen.entry(a).or_insert((v, v + 1)); *e = (e.0.min(v), e.1.max(v + 1)); }
        }
        for (a, (x, y)) in seen { out.push((x, format!("{a}-start"))); out.push((y, format!("{a}-end"))) }
        out.retain(|x| (at..=at + n).contains(&x.0));
        out.iter_mut().for_each(|x| x.0 -= at);
        out.sort();
        out
    }
    fn cells(&self, s: &Style, kids: &[Bx], iw: Option<f32>, ih: Option<f32>, (rg, cg): (f32, f32)) -> (Vec<Track>, Vec<Track>, Vec<Option<Cell>>) {
        let count = kids.iter().filter(|k| !k.out()).map(|k| if k.s.gc.1.at == Some(0) { k.s.gc.1.span } else { k.s.gc.0.span }.max(1) as usize).sum();
        let (mut cols, cname) = self.unroll(s, &s.cols, iw, cg, count);
        let (mut rows, rname) = self.unroll(s, &s.rows, ih, rg, count);
        let areas = s.areas.as_ref();
        let auto = |t: &Option<Track>| t.clone().unwrap_or(Track::Len(Len::Auto));
        let n = areas.map_or(0, |a| a.iter().map(|r| r.len()).max().unwrap_or(0)).min(500);
        while cols.len() < n { cols.push(auto(&s.auto_cols)) }
        let n = areas.map_or(0, |a| a.len()).min(500);
        while rows.len() < n { rows.push(auto(&s.auto_rows)) }
        let area = |name: &str, axis: usize| {
            let (mut lo, mut hi) = (usize::MAX, 0);
            for (r, row) in areas.into_iter().flat_map(|a| a.iter().enumerate()) {
                for (c, _) in row.iter().enumerate().filter(|x| x.1 == name) {
                    let v = if axis == 0 { c } else { r };
                    (lo, hi) = (lo.min(v), hi.max(v + 1));
                }
            }
            (lo != usize::MAX).then_some([lo, hi])
        };
        // Bir ucun hangi çizgiye geldiği; `end`: bitiş ucu
        let edge = |l: &Line, axis: usize, end: usize| -> Option<i32> {
            let n = if axis == 0 { cols.len() } else { rows.len() } as i32;
            let k = l.at.filter(|x| *x != 0);
            let Some(name) = l.name.as_deref() else { return k.map(|v| if v > 0 { v - 1 } else { (n + 1 + v).max(0) }) };
            let names = if axis == 0 { &cname } else { &rname };
            if let Some(a) = area(name, axis).filter(|_| k.is_none()) { return Some(a[end] as i32) }
            let nth = |w: &str| { let mut it = names.iter().filter(|x| x.1 == w).map(|x| x.0 as i32); match k { Some(k) if k < 0 => it.rev().nth(-k as usize - 1), k => it.nth(k.unwrap_or(1) as usize - 1) } };
            if let Some(v) = nth(&format!("{name}-{}", ["start", "end"][end])).filter(|_| k.is_none()) { return Some(v) }
            nth(name).or_else(|| name.strip_suffix("-start").and_then(|a| area(a, axis)).map(|a| a[0] as i32)).or_else(|| name.strip_suffix("-end").and_then(|a| area(a, axis)).map(|a| a[1] as i32)).or(Some(n + 1))
        };
        let find = |l: &(Line, Line), axis: usize| -> (Option<usize>, usize) {
            let (a, z) = (edge(&l.0, axis, 0), edge(&l.1, axis, 1));
            let sp = if l.0.at == Some(0) { l.0.span } else if l.1.at == Some(0) { l.1.span } else { 1 }.max(1);
            match (a, z) {
                (Some(a), Some(z)) => (Some(a.min(z) as usize), (a - z).unsigned_abs().max(1) as usize),
                (Some(a), None) => (Some(a as usize), sp as usize),
                (None, Some(z)) => (Some((z - sp).max(0) as usize), sp as usize),
                _ => (None, sp as usize),
            }
        };
        let nrows = rows.len();
        let mut used: std::collections::HashSet<(usize, usize)> = Default::default();
        let mut pos: Vec<Option<Cell>> = vec![None; kids.len()];
        let wants: Vec<_> = kids.iter().map(|k| (find(&k.s.gc, 0), find(&k.s.gr, 1))).collect();
        let mut width = cols.len().max(1);
        for (w, k) in wants.iter().zip(kids) {
            if !k.out() { width = width.max((w.0 .0.unwrap_or(0) + if s.flow_col { 0 } else { w.0 .1 }).min(500)) }
        }
        let mark = |used: &mut std::collections::HashSet<(usize, usize)>, p: Cell| (0..p.2).for_each(|x| (0..p.3).for_each(|y| { used.insert((p.0 + x, p.1 + y)); }));
        let free = |used: &std::collections::HashSet<(usize, usize)>, x: usize, y: usize, cs: usize, rs: usize| (0..cs).all(|a| (0..rs).all(|b| !used.contains(&(x + a, y + b))));
        for (i, k) in kids.iter().enumerate() {
            if let ((Some(c), cs), (Some(r), rs), false) = (wants[i].0, wants[i].1, k.out()) {
                let p = (c.min(499), r.min(2000), cs.min(500), rs.min(500));
                mark(&mut used, p);
                pos[i] = Some(p);
            }
        }
        // Akış yönündeki çizgisi belli olanlar, sırası gelenlerden önce yerleşir
        let mut last: HashMap<usize, usize> = HashMap::new();
        for (i, k) in kids.iter().enumerate() {
            if k.out() || pos[i].is_some() { continue }
            let ((c, cs), (r, rs)) = wants[i];
            let (cs, rs) = (cs.min(500), rs.min(500));
            let p = match (c, r) {
                (None, Some(r)) if !s.flow_col => {
                    let (r, mut x) = (r.min(2000), if s.dense { 0 } else { last.get(&r).copied().unwrap_or(0) });
                    while x < 500 && !free(&used, x, r, cs, rs) { x += 1 }
                    last.insert(r, x);
                    width = width.max(x + cs);
                    (x, r, cs, rs)
                }
                (Some(c), None) if s.flow_col => {
                    let (c, mut y) = (c.min(499), if s.dense { 0 } else { last.get(&c).copied().unwrap_or(0) });
                    while y < 2000 && !free(&used, c, y, cs, rs) { y += 1 }
                    last.insert(c, y);
                    (c, y, cs, rs)
                }
                _ => continue,
            };
            mark(&mut used, p);
            pos[i] = Some(p);
        }
        let (mut cx, mut cy) = (0, 0);
        let lim = pos.iter().flatten().map(|p| p.1 + p.3).chain(kids.iter().zip(&wants).filter(|(k, _)| s.flow_col && !k.out()).map(|(_, w)| w.1 .1.min(500))).max().unwrap_or(0).max(nrows).max(1);
        for (i, k) in kids.iter().enumerate() {
            if k.out() || pos[i].is_some() { continue }
            let ((c, cs), (r, rs)) = wants[i];
            let rs = rs.min(500);
            if s.dense { (cx, cy) = (0, 0) }
            let p = if s.flow_col {
                let cs = cs.min(500);
                let (mut x, mut y) = (cx, r.unwrap_or(cy).min(2000));
                if r.is_some_and(|r| r < cy) { x += 1 }
                while !free(&used, x, y, cs, rs) || r.is_none() && y + rs > lim {
                    y += 1;
                    if y + rs > lim || r.is_some() { y = r.unwrap_or(0).min(2000); x += 1 }
                    if x > 2000 { break }
                }
                (cx, cy) = (x, y);
                width = width.max(x + cs);
                (x, y, cs, rs)
            } else {
                let cs = cs.min(width);
                let (mut x, mut y) = (c.unwrap_or(cx).min(499), cy);
                if c.is_some_and(|c| c < cx) { y += 1 }
                while x + cs > width || !free(&used, x, y, cs, rs) {
                    if c.is_some() { y += 1 } else { x += 1; if x + cs > width { (x, y) = (0, y + 1) } }
                    if y > 20_000 { break }
                }
                (cx, cy) = (x, y);
                (x, y, cs, rs)
            };
            mark(&mut used, p);
            pos[i] = Some(p);
        }
        let nr = pos.iter().flatten().map(|p| p.1 + p.3).max().unwrap_or(0).min(20_000);
        while cols.len() < width.min(2600) { cols.push(auto(&s.auto_cols)) }
        while rows.len() < nr { rows.push(auto(&s.auto_rows)) }
        (cols, rows, pos)
    }

    /// Öğelerin sütunlardan istediği yer
    fn needs(&mut self, cols: &[Track], kids: &mut [Bx], pos: &[Option<Cell>]) -> Vec<Need> {
        let mut inner = vec![];
        let mut l: Vec<Need> = kids.iter_mut().zip(pos).filter_map(|(k, p)| {
            let p = (*p)?;
            // Sütunları paylaşan ızgaranın içindekiler doğrudan bu sütunlardan yer ister
            if k.k == Kind::Grid && k.s.cols.sub {
                let mut s = (*k.s).clone();
                s.cols = Arc::new(Tracks { list: vec![Track::Len(Len::Auto); p.2], ..Default::default() });
                let (_, _, at) = self.cells(&s, &k.kids, None, None, (0.0, 0.0));
                let e = self.edges(&s, 0.0);
                let m = [self.or0(&s, &s.m[3], 0.0) + e[3], self.or0(&s, &s.m[1], 0.0) + e[1]];
                let mut ks = std::mem::take(&mut k.kids);
                for mut n in self.needs(&cols[p.0.min(cols.len())..], &mut ks, &at) {
                    let more = if n.at == 0 { m[0] } else { 0.0 } + if n.at + n.n >= p.2 { m[1] } else { 0.0 };
                    (n.at, n.least, n.lo, n.hi) = (n.at + p.0, n.least + more, n.lo + more, n.hi + more);
                    inner.push(n);
                }
                k.kids = ks;
                return None;
            }
            let was = std::mem::replace(&mut self.tall.0, -1.0);
            let (lo, hi) = self.intrinsic(k);
            self.tall.0 = was;
            let (mut least, mut soft) = (lo, false);
            if self.px(&k.s, &k.s.w, None).is_none() {
                let pad = { let e = self.edges(&k.s, 0.0); e[1] + e[3] };
                let m = self.or0(&k.s, &k.s.m[1], 0.0) + self.or0(&k.s, &k.s.m[3], 0.0);
                least = match (!matches!(k.s.minw, Len::Auto)).then(|| self.px(&k.s, &k.s.minw, None).unwrap_or(0.0)) {
                    Some(v) => (if k.s.border_box { v.max(pad) } else { v + pad } + m).min(lo),
                    None if k.s.scroll || !loose(cols, p.0, p.2) => pad + m,
                    None => { soft = true; lo }
                };
            }
            Some(Need { at: p.0, n: p.2, least, lo, hi, soft })
        }).collect();
        l.append(&mut inner);
        l
    }

    fn grid(&mut self, b: &mut Bx, iw: f32, ih: Option<f32>, e: &[f32; 4]) -> f32 {
        let mut s = b.s.clone();
        if let Some(c) = &b.cut {
            let m = Arc::make_mut(&mut s);
            // Çizgilerin hem üstteki hem bu ızgaradaki adları geçer
            let fix = |(l, g, names): &Cut, own: &Tracks, a: f32, z: f32| {
                let n = l.len();
                let list = l.iter().enumerate().map(|(i, v)| Track::Len(if *v < 0.0 { Len::Auto } else { Len::Px((v - if i == 0 { a } else { 0.0 } - if i + 1 == n { z } else { 0.0 }).max(0.0)) })).collect();
                let mut names: Vec<_> = names.iter().map(|x| (x.0, false, x.1.clone())).chain(own.names.iter().filter(|x| x.0 <= n).cloned()).collect();
                names.sort_by_key(|x| x.0);
                (Arc::new(Tracks { list, names, ..Default::default() }), Len::Px(*g))
            };
            if let Some(l) = &c.0 { (m.cols, m.gap.1) = fix(l, &m.cols, e[3], e[1]) }
            if let Some(l) = &c.1 { (m.rows, m.gap.0) = fix(l, &m.rows, e[0], e[2]) }
        }
        let (rg, cg) = (self.or0(&s, &s.gap.0, ih.unwrap_or(0.0)).max(0.0), self.or0(&s, &s.gap.1, iw).max(0.0));
        let light = std::mem::replace(&mut self.light, true);
        let mut kids = std::mem::take(&mut b.kids);
        kids.sort_by_key(|k| k.s.order);
        let (cols, rows, pos) = self.cells(&s, &kids, Some(iw), ih, (rg, cg));
        let needs = self.needs(&cols, &mut kids, &pos);
        let cw = self.tracks(&s, &cols, &needs, Room::Px(iw), cg, matches!(s.justify, Align::Auto | Align::Stretch));
        let mut xs = offsets(&cw, cg);
        let wtot = (xs.last().copied().unwrap_or(0.0) - cg).max(0.0);
        // Artan yer: başlangıç payı ve sütunların arasına eklenen
        let share = |a: Align, free: f32, n: f32| match a {
            Align::Center => (free / 2.0, 0.0),
            Align::End => (free, 0.0),
            Align::Between if free > 0.0 && n > 1.0 => (0.0, free / (n - 1.0)),
            Align::Around if free > 0.0 => (free / n / 2.0, free / n),
            Align::Evenly if free > 0.0 => (free / (n + 1.0), free / (n + 1.0)),
            _ => (0.0, 0.0),
        };
        let (gx, ax) = share(s.justify, iw - wtot, cw.len().max(1) as f32);
        xs.iter_mut().enumerate().for_each(|(i, x)| *x += ax * i as f32);
        let wide = |p: &Cell| xs[(p.0 + p.2).min(xs.len() - 1)] - xs[p.0.min(xs.len() - 1)] - cg - ax;
        let mut tall: Vec<Need> = vec![];
        let js = |k: &Bx| if k.s.justify_self == Align::Auto { s.justify_items } else { k.s.justify_self };
        let mut margins = vec![[0f32; 4]; kids.len()];
        for (i, k) in kids.iter_mut().enumerate() {
            if k.out() {
                (k.x, k.y) = (e[3], e[0]);
                continue;
            }
            let Some(p) = pos[i] else { continue };
            let w = wide(&p);
            let ks = k.s.clone();
            margins[i] = std::array::from_fn(|j| self.or0(&ks, &ks.m[j], w));
            let m = margins[i];
            let fill = js(k) == Align::Stretch && matches!(ks.w, Len::Auto) && !self.stiff(k) && !(matches!(ks.m[1], Len::Auto) || matches!(ks.m[3], Len::Auto)) && (ks.aspect.is_none() || matches!(ks.h, Len::Auto));
            let sides = { let e = self.edges(&ks, w); e[1] + e[3] };
            let side = |v: f32| if ks.border_box { v.max(sides) } else { v + sides };
            let (mx, mn) = (self.px(&ks, &ks.maxw, Some(w)).map_or(f32::INFINITY, side), self.px(&ks, &ks.minw, Some(w)).map_or(0.0, side));
            let fw = if fill { Some((w - m[1] - m[3]).min(mx).max(mn)) } else if matches!(ks.w, Len::Auto) && !matches!(k.k, Kind::Image(_) | Kind::Control) { let (lo, hi) = self.intrinsic(k); Some((hi - m[1] - m[3]).min((w - m[1] - m[3]).max(lo - m[1] - m[3])).min(mx).max(mn)) } else { None };
            let share = k.k == Kind::Grid && ks.rows.sub;
            if share || k.k == Kind::Grid && ks.cols.sub {
                let cut = (ks.cols.sub.then(|| (cw[p.0.min(cw.len())..(p.0 + p.2).min(cw.len())].to_vec(), cg + ax, self.marks_of(&s, 0, Some(iw), cg, p.0, p.2))), share.then(|| (vec![-1.0; p.3], rg, self.marks_of(&s, 1, ih, rg, p.1, p.3))));
                if k.cut.as_deref() != Some(&cut) { (k.cut, k.placed) = (Some(cut.into()), false); k.renew() }
            } else if k.cut.is_some() { k.cut = None; k.renew() }
            self.item(k, w, None, fw, None);
            if share {
                let e = self.edges(&ks, w);
                for q in &k.asks {
                    let at = q.at.min(p.3.max(1) - 1);
                    let n = q.n.min(p.3.max(1) - at);
                    let more = if at == 0 { m[0] + e[0] } else { 0.0 } + if at + n == p.3 { m[2] + e[2] } else { 0.0 };
                    tall.push(Need { at: p.1 + at, n, least: q.least + more, lo: q.lo + more, hi: q.hi + more, soft: false });
                }
                if k.asks.is_empty() { let h = m[0] + e[0] + m[2] + e[2]; tall.push(Need { at: p.1, n: p.3, least: h, lo: h, hi: h, soft: false }) }
                continue;
            }
            let h = k.h + m[0] + m[2];
            // Kendi içinde kayan ya da en küçük boyu yazılı öğe, satırı içeriği kadar uzatmaz
            let least = if self.px(&ks, &ks.h, None).is_some() { h } else {
                let e = self.edges(&ks, w);
                let pad = e[0] + e[2];
                match (!matches!(ks.minh, Len::Auto)).then(|| self.px(&ks, &ks.minh, None).unwrap_or(0.0)) {
                    Some(v) => (if ks.border_box { v.max(pad) } else { v + pad } + m[0] + m[2]).min(h),
                    None if ks.scroll || !loose(&rows, p.1, p.3) => (pad + m[0] + m[2]).min(h),
                    None => h,
                }
            };
            tall.push(Need { at: p.1, n: p.3, least, lo: h, hi: h, soft: false });
        }
        if b.cut.as_ref().and_then(|c| c.1.as_ref()).is_some_and(|l| l.0.first().is_some_and(|v| *v < 0.0)) { b.asks = tall.clone() }
        let rh = self.tracks(&s, &rows, &tall, ih.map_or(Room::Free, Room::Px), rg, matches!(s.content, Align::Auto | Align::Stretch));
        let mut ys = offsets(&rh, rg);
        let tall = (ys.last().copied().unwrap_or(0.0) - rg).max(0.0);
        let off = |a: Align, free: f32| match a { Align::Center => free / 2.0, Align::End => free, _ => 0.0 };
        let (gy, ay) = share(s.content, ih.map_or(0.0, |h| h - tall), rh.len().max(1) as f32);
        ys.iter_mut().enumerate().for_each(|(i, y)| *y += ay * i as f32);
        let rg = rg + ay;
        for (i, k) in kids.iter_mut().enumerate() {
            let Some(p) = pos[i] else { continue };
            let (w, h) = (wide(&p), ys[(p.1 + p.3).min(ys.len() - 1)] - ys[p.1.min(ys.len() - 1)] - rg);
            let ks = k.s.clone();
            let m = margins[i];
            let al = if ks.selfa == Align::Auto { s.items } else { ks.selfa };
            if k.k == Kind::Grid && ks.rows.sub {
                let cut = (k.cut.take().and_then(|c| c.0), Some((rh[p.1.min(rh.len())..(p.1 + p.3).min(rh.len())].to_vec(), rg, self.marks_of(&s, 1, ih, rg, p.1, p.3))));
                (k.cut, k.placed) = (Some(cut.into()), false);
                k.renew();
                let kw = k.w;
                self.item(k, w, Some(h), Some(kw), Some(h - m[0] - m[2]));
            } else if al == Align::Stretch && matches!(ks.h, Len::Auto) && !matches!((&ks.m[0], &ks.m[2]), (Len::Auto, _) | (_, Len::Auto)) && ((h - m[0] - m[2] - k.h).abs() > 0.5 || Self::asks_tall(k, 4)) && !self.stiff(k) && ks.aspect.is_none() {
                let kw = k.w;
                self.item(k, w, Some(h), Some(kw), Some(h - m[0] - m[2]));
            } else if matches!(ks.h, Len::Pct(_)) {
                let kw = k.w;
                self.item(k, w, Some(h), Some(kw), None);
            }
            let auto = |i: usize| matches!(ks.m[i], Len::Auto);
            let fx = w - k.w - m[1] - m[3];
            let fy = h - k.h - m[0] - m[2];
            k.x = e[3] + gx + xs[p.0.min(xs.len() - 1)] + m[3] + if auto(1) && auto(3) { fx.max(0.0) / 2.0 } else if auto(3) { fx.max(0.0) } else { off(js(k), fx) };
            k.y = e[0] + gy + ys[p.1.min(ys.len() - 1)] + m[0] + if auto(0) && auto(2) { fy.max(0.0) / 2.0 } else if auto(0) { fy.max(0.0) } else { off(al, fy) };
        }
        b.base = kids.iter().filter(|k| !k.out()).find_map(|k| k.base.map(|x| (x.0 + k.y, x.1 + k.y)));
        b.lines = Some(Box::new((cw, rh)));
        self.tidy(light, &mut kids);
        b.kids = kids;
        tall
    }

    /// CSS Grid'in ölçü yöntemi (§12): sütunların genişliği ya da satırların boyu
    fn tracks(&self, s: &Style, t: &[Track], items: &[Need], room: Room, gap: f32, stretch: bool) -> Vec<f32> {
        #[derive(Clone, Copy, PartialEq)]
        enum B { Px(f32), Auto, Min, Max, Fr(f32), Fit(f32) }
        let total = if let Room::Px(v) = room { Some(v) } else { None };
        let one = |l: &Len| match l { Len::MinC => B::Min, Len::MaxC => B::Max, Len::Fr(f) => B::Fr(f.max(0.0)), l => self.px(s, l, total).map_or(B::Auto, |v| B::Px(v.max(0.0))) };
        let kind: Vec<(B, B)> = t.iter().map(|x| match x {
            Track::Len(l) => match one(l) { B::Fr(f) => (B::Auto, B::Fr(f)), k => (k, k) },
            Track::MinMax(a, z) => (match one(a) { B::Fr(_) => B::Auto, k => k }, one(z)),
            Track::Fit(l) => (B::Auto, match one(l) { B::Px(v) => B::Fit(v), _ => B::Max }),
        }).collect();
        let n = t.len();
        let fr = |i: usize| if let B::Fr(f) = kind[i].1 { Some(f) } else { None };
        let mut base: Vec<f32> = kind.iter().map(|k| if let B::Px(v) = k.0 { v } else { 0.0 }).collect();
        let mut cap: Vec<f32> = kind.iter().zip(&base).map(|(k, b)| if let B::Px(v) = k.1 { v.max(*b) } else { f32::INFINITY }).collect();
        let range = |w: &Need| w.at.min(n)..(w.at + w.n).min(n);
        let gaps = |w: &Need| gap * (range(w).len() as f32 - 1.0).max(0.0);
        // Yalnız sabit üst sınırlı sütunlara yayılan öğe, onların toplamından fazlasını isteyemez
        let bound = |w: &Need| range(w).map(|i| match kind[i].1 { B::Px(v) => v, _ => f32::INFINITY }).sum::<f32>() + gaps(w);
        let mut order: Vec<(bool, usize, usize)> = items.iter().enumerate().filter(|(_, w)| !range(w).is_empty()).map(|(i, w)| { let x = range(w).any(|i| fr(i).is_some()); (x, if x { 0 } else { w.n }, i) }).collect();
        order.sort_unstable();
        for g in order.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            let flex = g[0].0;
            // Her adım: hangi sütunlar büyür, öğe ne kadar ister, büyüyen taban mı üst sınır mı
            for step in 0..5 {
                if flex && step > 2 { break }
                let sel = |i: usize| (!flex || fr(i).is_some()) && match step {
                    0 => matches!(kind[i].0, B::Auto | B::Min | B::Max),
                    1 => matches!(kind[i].0, B::Min | B::Max),
                    2 => kind[i].0 == B::Max || room == Room::Max && kind[i].0 == B::Auto,
                    3 => matches!(kind[i].1, B::Auto | B::Min | B::Max | B::Fit(_)),
                    _ => matches!(kind[i].1, B::Auto | B::Max | B::Fit(_)),
                };
                let mut plan = vec![0f32; n];
                let mut hit = vec![false; n];
                for (_, _, w) in g {
                    let w = &items[*w];
                    let idx: Vec<usize> = range(w).filter(|i| sel(*i)).collect();
                    if idx.is_empty() { continue }
                    let want = match step { 0 if w.soft => w.least.min(bound(w)), 0 => w.least, 1 | 3 => w.lo, 2 if idx.iter().all(|i| kind[*i].0 != B::Max) => w.hi.min(bound(w)), _ => w.hi };
                    let size = |i: usize| if step > 2 && cap[i].is_finite() { cap[i] } else { base[i] };
                    let mut left = want - range(w).map(size).sum::<f32>() - gaps(w);
                    idx.iter().for_each(|i| hit[*i] = true);
                    if left <= 0.0 { continue }
                    if let [i] = idx[..] { plan[i] = plan[i].max(left); continue }
                    let sum: f32 = idx.iter().filter_map(|i| fr(*i)).sum();
                    if flex && sum > 0.0 {
                        idx.iter().for_each(|i| plan[*i] = plan[*i].max(left * fr(*i).unwrap_or(0.0) / sum));
                        continue;
                    }
                    let mut add = vec![0f32; idx.len()];
                    if step < 3 {
                        for _ in 0..idx.len() {
                            let open: Vec<usize> = (0..idx.len()).filter(|j| base[idx[*j]] + add[*j] < cap[idx[*j]] - 0.01).collect();
                            if open.is_empty() || left < 0.01 { break }
                            let each = left / open.len() as f32;
                            for j in open {
                                let x = each.min(cap[idx[j]] - base[idx[j]] - add[j]);
                                add[j] += x;
                                left -= x;
                            }
                        }
                    }
                    if left > 0.01 {
                        let soft: Vec<usize> = (0..idx.len()).filter(|j| !matches!(kind[idx[*j]].1, B::Px(_))).collect();
                        let to = if soft.is_empty() { (0..idx.len()).collect() } else { soft };
                        to.iter().for_each(|j| add[*j] += left / to.len() as f32);
                    }
                    idx.iter().zip(&add).for_each(|(i, a)| plan[*i] = plan[*i].max(*a));
                }
                for i in (0..n).filter(|i| hit[*i]) {
                    if step < 3 {
                        base[i] += plan[i];
                        cap[i] = cap[i].max(base[i]);
                    } else {
                        cap[i] = if cap[i].is_finite() { cap[i] } else { base[i] } + plan[i];
                        if let B::Fit(v) = kind[i].1 { cap[i] = cap[i].min(v).max(base[i]) }
                    }
                }
            }
        }
        for i in 0..n {
            if !cap[i].is_finite() || fr(i).is_some() { cap[i] = base[i] }
        }
        let allgaps = gap * (n as f32 - 1.0).max(0.0);
        // İçerikle büyüyen sütunlar en geniş hâllerine yaklaşır
        match room {
            Room::Max | Room::Free => base.clone_from(&cap),
            Room::Min => {}
            Room::Px(total) => for _ in 0..n {
                let free = total - allgaps - base.iter().sum::<f32>();
                let open: Vec<usize> = (0..n).filter(|i| base[*i] < cap[*i] - 0.01).collect();
                if free <= 0.05 || open.is_empty() { break }
                let each = free / open.len() as f32;
                open.into_iter().for_each(|i| base[i] = (base[i] + each).min(cap[i]));
            },
        }
        // fr: payından büyük içeriği olan sütun payın dışına alınır
        let share = |base: &[f32], r: std::ops::Range<usize>, space: f32| {
            let mut live: Vec<(usize, f32)> = r.clone().filter_map(|i| fr(i).map(|f| (i, f))).collect();
            loop {
                let fixed: f32 = r.clone().filter(|i| !live.iter().any(|l| l.0 == *i)).map(|i| base[i]).sum();
                let one = ((space - fixed) / live.iter().map(|l| l.1).sum::<f32>().max(1.0)).max(0.0);
                let n = live.len();
                live.retain(|(i, f)| one * f >= base[*i] - 0.01);
                if live.len() == n || live.is_empty() { return one }
            }
        };
        if (0..n).any(|i| fr(i).is_some()) {
            let one = match room {
                Room::Min => 0.0,
                Room::Px(total) => share(&base, 0..n, total - allgaps),
                Room::Max | Room::Free => {
                    let a = (0..n).filter_map(|i| fr(i).map(|f| base[i] / f.max(1.0))).fold(0f32, f32::max);
                    items.iter().filter(|w| range(w).any(|i| fr(i).is_some())).map(|w| share(&base, range(w), w.hi - gaps(w))).fold(a, f32::max)
                }
            };
            (0..n).for_each(|i| if let Some(f) = fr(i) { base[i] = base[i].max(one * f) });
        }
        if let (Some(total), true) = (total, stretch) {
            let free = total - allgaps - base.iter().sum::<f32>();
            let autos: Vec<usize> = (0..n).filter(|i| kind[*i].1 == B::Auto).collect();
            if free > 0.0 { autos.iter().for_each(|i| base[*i] += free / autos.len() as f32) }
        }
        base
    }

    // ---- tablo ----

    /// Hücre ızgarası ve sütunların (en dar, en geniş) genişliği; yanında istenen sabit/yüzde genişlik
    fn columns(&mut self, b: &mut Bx) -> (Vec<(f32, f32)>, Vec<Option<Len>>) {
        let mut cols: Vec<(f32, f32)> = vec![];
        let mut want: Vec<Option<Len>> = vec![];
        let mut wide = vec![];
        let mut busy: Vec<usize> = vec![];
        for r in b.kids.iter_mut().filter(|r| r.k == Kind::Row) {
            let mut c = 0;
            for k in r.kids.iter_mut().filter(|k| k.k == Kind::Cell && !k.out()) {
                while busy.get(c).is_some_and(|n| *n > 0) {
                    c += 1;
                }
                let n = k.span.0;
                if c + n > 1000 {
                    break;
                }
                if cols.len() < c + n {
                    cols.resize(c + n, (0.0, 0.0));
                    want.resize(c + n, None);
                    busy.resize(c + n, 0);
                }
                let saved = k.s.clone();
                if matches!(k.s.w, Len::Pct(_)) {
                    let mut t = (*k.s).clone();
                    t.w = Len::Auto;
                    k.s = Arc::new(t);
                }
                let (mut lo, hi) = self.intrinsic(k);
                if !matches!(saved.w, Len::Auto | Len::Pct(_)) {
                    // Belirtilen genişlik içeriğin altına inemez
                    lo = lo.min(self.content(k).0 + self.edges(&saved, 0.0)[1] + self.edges(&saved, 0.0)[3]);
                }
                k.s = saved;
                if n == 1 {
                    cols[c] = (cols[c].0.max(lo), cols[c].1.max(hi));
                    if !matches!(k.s.w, Len::Auto) {
                        want[c] = Some(k.s.w.clone());
                    }
                } else {
                    wide.push((c, n, lo, hi));
                }
                for x in &mut busy[c..c + n] {
                    *x = k.span.1;
                }
                c += n;
            }
            busy.iter_mut().for_each(|x| *x = x.saturating_sub(1));
        }
        for (i, l) in b.posts.iter().enumerate().take(cols.len()) {
            if *l == Len::Auto || want[i].is_some() { continue }
            if let Some(w) = self.px(&b.s, l, None) { cols[i].1 = cols[i].0.max(w) }
            want[i] = Some(l.clone());
        }
        for (c, n, lo, hi) in wide {
            let have = cols[c..c + n].iter().fold((0.0, 0.0), |a, x| (a.0 + x.0, a.1 + x.1));
            for x in &mut cols[c..c + n] {
                x.0 += (lo - have.0).max(0.0) / n as f32;
                x.1 = (x.1 + (hi - have.1).max(0.0) / n as f32).max(x.0);
            }
        }
        (cols, want)
    }

    /// `table-layout: fixed`: sütunları `<col>` öğeleri ve ilk satır belirler, kalan yer eşit bölünür
    fn rigid(&self, b: &Bx, iw: f32, sp: f32) -> Vec<f32> {
        let rows: Vec<&Bx> = b.kids.iter().filter(|r| r.k == Kind::Row).collect();
        let cells = |r: &Bx| r.kids.iter().filter(|k| k.k == Kind::Cell && !k.out()).map(|k| k.span.0).sum::<usize>();
        let n = rows.iter().map(|r| cells(r)).max().unwrap_or(0).max(if rows.is_empty() { 0 } else { b.posts.len() }).min(1000);
        let room = (iw - sp * (n as f32 + 1.0)).max(0.0);
        let mut w: Vec<Option<f32>> = (0..n).map(|i| b.posts.get(i).and_then(|l| self.px(&b.s, l, Some(room)))).collect();
        let mut c = 0;
        for k in rows.first().into_iter().flat_map(|r| &r.kids).filter(|k| k.k == Kind::Cell && !k.out()) {
            let m = k.span.0.min(n - c);
            if let Some(v) = self.px(&k.s, &k.s.w, Some(room)) {
                let e = self.edges(&k.s, room);
                let v = if k.s.border_box || matches!(k.s.w, Len::Pct(_)) { v.max(e[1] + e[3]) } else { v + e[1] + e[3] };
                for x in w[c..c + m].iter_mut().filter(|x| x.is_none()) { *x = Some((v - sp * (m as f32 - 1.0)).max(0.0) / m as f32) }
            }
            c += m;
        }
        let sum: f32 = w.iter().flatten().sum();
        let open = w.iter().filter(|x| x.is_none()).count();
        let grow = if open == 0 && sum > 0.0 { (room / sum).max(1.0) } else { 1.0 };
        w.into_iter().map(|x| x.map_or((room - sum).max(0.0) / open.max(1) as f32, |x| x * grow)).collect()
    }
    fn table(&mut self, b: &mut Bx, iw: f32, ih: Option<f32>, e: &[f32; 4]) -> f32 {
        let s = b.s.clone();
        let sp = if s.collapse { 0.0 } else { s.bspace };
        let firm = s.rigid && s.w != Len::Auto;
        let (cols, want) = if firm { (vec![], vec![]) } else { self.columns(b) };
        let n = cols.len();
        let room = (iw - sp * (n as f32 + 1.0)).max(0.0);
        let mut w: Vec<f32> = cols.iter().zip(&want).map(|(c, l)| match l { Some(Len::Pct(p)) => (room * p / 100.0).max(c.0), _ => c.1 }).collect();
        let sum: f32 = w.iter().sum();
        if sum > room {
            let lo: f32 = cols.iter().map(|c| c.0).sum();
            let k = if sum > lo { ((room - lo) / (sum - lo)).max(0.0) } else { 0.0 };
            for (x, c) in w.iter_mut().zip(&cols) {
                *x = c.0 + (*x - c.0) * k;
            }
        } else if room > sum {
            // Fazla yer genişliği belirtilmemiş sütunlara dağılır
            let open: Vec<usize> = (0..n).filter(|i| want[*i].is_none()).collect();
            let pick = if open.is_empty() { (0..n).collect() } else { open };
            let base: f32 = pick.iter().map(|i| w[*i].max(1.0)).sum();
            for i in pick {
                w[i] += (room - sum) * w[i].max(1.0) / base;
            }
        }
        if firm { w = self.rigid(b, iw, sp) }
        let n = w.len();
        let xs = offsets(&w, sp);
        let mut y = 0f32;
        let mut busy: Vec<(usize, f32)> = vec![(0, 0.0); n]; // (kalan satır, başlangıç y)
        let mut kids = std::mem::take(&mut b.kids);
        for c in kids.iter_mut().filter(|k| k.s.display == Display::Caption && !k.s.low) {
            self.item(c, b.w, None, Some(b.w), None);
            (c.x, c.y) = (0.0, y);
            y += c.h;
        }
        let head = y;
        y += sp;
        let mut spans: Vec<(usize, usize, usize, f32)> = vec![];
        let ri: Vec<usize> = (0..kids.len()).filter(|i| kids[*i].k == Kind::Row).collect();
        let mut tops: Vec<(f32, f32)> = vec![];
        for (rn, i) in ri.iter().enumerate() {
            let r = &mut kids[*i];
            r.loosen();
            let mut c = 0;
            let mut h = self.px(&r.s, &r.s.h.clone(), None).unwrap_or(0.0);
            let mut cells = vec![];
            for (j, k) in r.kids.iter_mut().enumerate() {
                if k.k != Kind::Cell || k.out() {
                    continue;
                }
                while c < n && busy[c].0 > 0 {
                    c += 1;
                }
                if c >= n {
                    break;
                }
                let m = k.span.0.min(n - c);
                let cw = xs[c + m] - xs[c] - sp;
                let set = self.px(&k.s, &k.s.h.clone(), None).map(|v| if k.s.border_box { v } else { v + self.edges(&k.s, cw)[0] + self.edges(&k.s, cw)[2] });
                // Yükseklik hücrede alt sınırdır
                let mut st = (*k.s).clone();
                st.h = Len::Auto;
                let keep = std::mem::replace(&mut k.s, Arc::new(st));
                self.item(k, cw, None, Some(cw), None);
                k.s = keep;
                (k.x, k.y) = (xs[c] + sp, 0.0);
                if k.span.1 == 1 { h = h.max(k.h).max(set.unwrap_or(0.0)) } else { spans.push((*i, j, rn, k.h)) }
                busy[c..c + m].iter_mut().for_each(|x| *x = (k.span.1, y));
                cells.push(j);
                c += m;
            }
            busy.iter_mut().for_each(|x| x.0 = x.0.saturating_sub(1));
            (r.x, r.y, r.w, r.h) = (e[3], e[0] + y, iw, h);
            tops.push((y, h));
            y += h + sp;
        }
        for (i, j, rn, need) in spans {
            let span = kids[i].kids[j].span.1.min(ri.len() - rn);
            let last = rn + span - 1;
            let have = tops[last].0 + tops[last].1 - tops[rn].0;
            if need > have {
                let d = need - have;
                tops[last].1 += d;
                kids[ri[last]].h += d;
                for q in last + 1..ri.len() {
                    tops[q].0 += d;
                    kids[ri[q]].y += d;
                }
                y += d;
            }
        }
        // Tablonun yazılı boyundan artan yer, boyu yazılmamış satırlara boylarınca dağılır
        let more = ih.map_or(0.0, |h| h - (y - head));
        if more > 0.0 && !tops.is_empty() {
            let mut soft: Vec<usize> = (0..ri.len()).filter(|r| kids[ri[*r]].s.h == Len::Auto && kids[ri[*r]].kids.iter().all(|k| k.k != Kind::Cell || !matches!(k.s.h, Len::Px(_)))).collect();
            if soft.is_empty() { soft = (0..ri.len()).collect() }
            let sum: f32 = soft.iter().map(|r| tops[*r].1).sum();
            let mut d = 0.0;
            for r in 0..ri.len() {
                tops[r].0 += d;
                kids[ri[r]].y += d;
                if soft.contains(&r) {
                    let x = if sum > 0.0 { more * tops[r].1 / sum } else { more / soft.len() as f32 };
                    tops[r].1 += x;
                    kids[ri[r]].h += x;
                    d += x;
                }
            }
            y += more;
        }
        // Hücreler satır yüksekliğini doldurur, içerik dikey hizalanır
        for (rn, i) in ri.iter().enumerate() {
            let base = kids[*i].kids.iter().filter(|k| k.k == Kind::Cell && k.s.valign == VAlign::Base).filter_map(|k| k.base.map(|b| b.0)).fold(0f32, f32::max);
            for k in kids[*i].kids.iter_mut().filter(|k| k.k == Kind::Cell && !k.out()) {
                let last = (rn + k.span.1 - 1).min(ri.len() - 1);
                let h = tops[last].0 + tops[last].1 - tops[rn].0;
                let d = (h - k.h).max(0.0);
                let d = match k.s.valign { VAlign::Middle => d / 2.0, VAlign::Bottom => d, VAlign::Base => k.base.map_or(0.0, |b| (base - b.0).clamp(0.0, d)), _ => 0.0 };
                k.h = h;
                k.sink(d - k.sunk);
                k.sunk = d;
            }
        }
        let foot = y;
        for c in kids.iter_mut().filter(|k| k.s.display == Display::Caption && k.s.low) {
            self.item(c, b.w, None, Some(b.w), None);
            (c.x, c.y) = (0.0, e[0] + y + e[2]);
            y += c.h;
        }
        b.caps = [head, y - foot];
        b.kids = kids;
        y
    }

    // ---- konumlandırma ----

    /// `cb`: bu kutunun köşesine göre, konumlanmış en yakın atanın alanı
    fn place(&mut self, b: &mut Bx, cb: (f32, f32, f32, f32)) {
        if b.placed && (!b.hangs || b.held == cb) { return }
        let s = b.s.clone();
        let own = s.pos != Pos::Static || s.shift.is_some() || s.holds();
        let (mut hangs, mut deep, mut far) = (false, 0f32, (0f32, 0f32));
        for (i, x0, y0) in std::mem::take(&mut b.nudged) { match &mut b.frags[i] { Frag::Text { x, base, .. } => (*x, *base) = (x0, y0), Frag::Box { x, y, .. } => (*x, *y) = (x0, y0) } }
        let mine = if own || b.node.is_some_and(|n| self.dom.tag(n) == "html") && cb.0 == 0.0 && b.x == 0.0 && s.pos != Pos::Static {
            (s.border(3), s.border(0), b.w - s.border(1) - s.border(3), b.h - s.border(0) - s.border(2))
        } else {
            cb
        };
        let flex = matches!(b.k, Kind::Flex | Kind::Grid);
        let e = self.edges(&s, cb.2);
        let (w0, h0) = (b.w - e[1] - e[3], b.h - e[0] - e[2]);
        let side = |a: Align| if a == Align::Auto { s.items } else { a };
        let free = |a: Align, room: f32| match a { Align::Center | Align::Around | Align::Evenly => room / 2.0, Align::End => room, _ => 0.0 };
        // Boyu içeriğine bağlı kutuda yüzdeyle yazılmış dikey kayma yok sayılır
        let firm = (b.want[3] >= 0.0 || self.px(&s, &s.h, Some(b.want[1]).filter(|h| *h >= 0.0)).is_some()).then_some(h0);
        // Satır içi `position:relative`
        for (i, f) in b.frags.iter_mut().enumerate() {
            let (Frag::Text { s, .. } | Frag::Box { s, .. }) = &*f;
            if s.pos != Pos::Relative { continue }
            b.nudged.push(match &*f { Frag::Text { x, base, .. } => (i, *x, *base), Frag::Box { x, y, .. } => (i, *x, *y) });
            hangs = true;
            let g = |i: usize, base: Option<f32>| s.inset[i].px(s.size, base, self.env);
            let dx = g(3, Some(w0)).or_else(|| g(1, Some(w0)).map(|v| -v)).unwrap_or(0.0);
            let dy = g(0, firm).or_else(|| g(2, firm).map(|v| -v)).unwrap_or(0.0);
            match f { Frag::Text { x, base, .. } => { *x += dx; *base += dy } Frag::Box { x, y, .. } => { *x += dx; *y += dy } }
        }
        for k in &mut b.kids {
            let ks = k.s.clone();
            match k.spot { Some(p) => (k.x, k.y) = p, None => k.spot = Some((k.x, k.y)) }
            match ks.pos {
                Pos::Relative | Pos::Sticky => {
                    if ks.pos == Pos::Relative {
                        // Yüzdeler konumlanmış ataya göre değil, içinde durduğu kutuya göredir
                        let (cw, ch) = (Some(k.want[0]), Some(k.want[1]).filter(|h| *h >= 0.0));
                        let g = |i: usize, base: Option<f32>| ks.inset[i].px(ks.size, base, self.env);
                        k.x += g(3, cw).or_else(|| g(1, cw).map(|v| -v)).unwrap_or(0.0);
                        k.y += g(0, ch).or_else(|| g(2, ch).map(|v| -v)).unwrap_or(0.0);
                    }
                }
                Pos::Absolute | Pos::Fixed => {
                    let c = if ks.pos == Pos::Fixed { (0.0, 0.0, self.env.vw, self.env.vh) } else { mine };
                    let g = |i: usize| ks.inset[i].px(ks.size, Some(if i % 2 == 1 { c.2 } else { c.3 }), self.env);
                    let (t, r, bo, l) = (g(0), g(1), g(2), g(3));
                    let m: [f32; 4] = std::array::from_fn(|i| self.or0(&ks, &ks.m[i], c.2));
                    let rep = matches!(k.k, Kind::Image(_) | Kind::Control);
                    let fw = match (l, r) { (Some(l), Some(r)) if matches!(ks.w, Len::Auto) && !rep => { let mx = self.px(&ks, &ks.maxw, Some(c.2)).unwrap_or(f32::INFINITY); Some((c.2 - l - r - m[1] - m[3]).max(0.0).min(mx)) }
                        // Yazılı kenarla öteki uç arasına sığar
                        _ if matches!(ks.w, Len::Auto) && !rep => {
                            let room = c.2 - l.unwrap_or(if r.is_some() { 0.0 } else { (k.x - c.0).max(0.0) }) - r.unwrap_or(0.0) - m[1] - m[3];
                            if room < c.2 - m[1] - m[3] - 0.01 {
                                let e = self.edges(&ks, c.2);
                                let side = |v: f32| if ks.border_box { v.max(e[1] + e[3]) } else { v + e[1] + e[3] };
                                let (mn, mx) = (self.px(&ks, &ks.minw, Some(c.2)).map_or(0.0, side), self.px(&ks, &ks.maxw, Some(c.2)).map_or(f32::INFINITY, side));
                                let (lo, hi) = self.intrinsic(k);
                                Some((hi - m[1] - m[3]).min(room.max(lo - m[1] - m[3])).min(mx).max(mn))
                            } else { None }
                        }
                        _ => None };
                    let fh = match (t, bo) { (Some(t), Some(b)) if matches!(ks.h, Len::Auto) && !rep && !(ks.aspect.is_some() && !matches!(ks.w, Len::Auto)) => Some((c.3 - t - b - m[0] - m[2]).max(0.0)), _ => None };
                    self.item(k, c.2, Some(c.3), fw, fh);
                    let (ax, ay) = (matches!(ks.m[1], Len::Auto) && matches!(ks.m[3], Len::Auto), matches!(ks.m[0], Len::Auto) && matches!(ks.m[2], Len::Auto));
                    k.x = match (l, r) {
                        (Some(l), Some(r)) if ax => c.0 + l + (c.2 - l - r - k.w) / 2.0,
                        // Yalnız soldaki boşluk "auto": öğe sağa yaslanır
                        (Some(_), Some(r)) if matches!(ks.m[3], Len::Auto) => c.0 + c.2 - r - k.w - m[1],
                        (Some(_), Some(r)) if b.s.rtl && !matches!(ks.m[1], Len::Auto) => c.0 + c.2 - r - k.w - m[1],
                        (Some(l), _) => c.0 + l + m[3],
                        (_, Some(r)) => c.0 + c.2 - r - k.w - m[1],
                        // Yeri verilmemiş öğe, esnek kutuda hizalamaya uyar
                        _ => k.x + m[3] + if flex { free(if s.column { side(ks.selfa) } else { s.justify }, w0 - k.w - m[1] - m[3]) } else { 0.0 },
                    };
                    k.y = match (t, bo) {
                        (Some(t), Some(b)) if ay => c.1 + t + (c.3 - t - b - k.h) / 2.0,
                        (Some(_), Some(b)) if matches!(ks.m[0], Len::Auto) => c.1 + c.3 - b - k.h - m[2],
                        (Some(t), _) => c.1 + t + m[0],
                        (_, Some(b)) => c.1 + c.3 - b - k.h - m[2],
                        _ => k.y + m[0] + if flex { free(if s.column { s.justify } else { side(ks.selfa) }, h0 - k.h - m[0] - m[2]) } else { 0.0 },
                    };
                }
                Pos::Static => {}
            }
            let (x, y) = (k.x, k.y);
            self.place(k, (mine.0 - x, mine.1 - y, mine.2, mine.3));
            hangs |= ks.pos != Pos::Static || k.hangs;
            if ks.pos != Pos::Fixed {
                deep = deep.max(y + k.h.max(k.deep));
                if ks.visible && !ks.gone() {
                    let r = if ks.clip || k.rolls() { (0.0, 0.0) } else { k.reach };
                    far = (far.0.max(x + k.w.max(r.0)), far.1.max(y + k.h.max(r.1)));
                }
            }
        }
        for f in &b.frags {
            let (x, y) = match f { Frag::Text { x, base, w, s, .. } => (x + w, base + s.size * 0.25), Frag::Box { x, y, w, h, .. } => (x + w, y + h) };
            far = (far.0.max(x), far.1.max(y));
        }
        b.reach = far;
        // Konumlanmış kutunun içindekiler ona göre durur; esnek kutuda yüzdeli dolgu dışarıya da bakar
        b.hangs = hangs && (!own || flex);
        (b.placed, b.held) = (true, cb);
        b.deep = if s.clip || b.rolls() { 0.0 } else { deep };
    }
}

struct Lines {
    y: f32,
    cur: Vec<Piece>,
    x: f32,
    brk: Option<usize>,
    open: Vec<(Arc<Style>, Id)>,
    first: bool,
    count: usize,
    keep: Vec<(Arc<Style>, Id)>,
    /// Sonraki satıra bırakılan float'lar
    wait: Vec<usize>,
}
impl Lines {
    fn push(&mut self, mut p: Piece) {
        p.x = self.x;
        self.x += p.w;
        self.cur.push(p);
    }
    /// Önceki satırdan devam eden satır içi kutular
    fn carry(&mut self, _: &Bx) -> Vec<(f32, Arc<Style>, Id, bool, usize)> {
        std::mem::take(&mut self.keep).into_iter().map(|(s, n)| (0.0, s, n, false, 0)).collect()
    }
}

pub enum Node {
    Text(String, Arc<Style>, Id),
    Br(Arc<Style>),
    /// Son ikisi: öğenin biçimleri; içinde CSS sayaçlarına dokunuldu mu
    Inline(Arc<Style>, Id, Vec<Node>, Option<Arc<Look>>, bool),
    Box(Bx),
}
fn flat(n: Node, b: &mut Bx) {
    match n {
        Node::Text(t, s, n) => b.inl.push(Inl::Text(t, s, n)),
        Node::Br(s) => b.inl.push(Inl::Br(s)),
        Node::Inline(s, n, kids, ..) => {
            b.inl.push(Inl::Open(s, n));
            kids.into_iter().for_each(|k| flat(k, b));
            b.inl.push(Inl::Close);
        }
        Node::Box(x) => {
            b.inl.push(Inl::Atom(b.kids.len()));
            b.kids.push(x);
        }
    }
}
pub fn option_value(d: &Dom, o: Id) -> String {
    d.attr(o, "value").map(String::from).unwrap_or_else(|| d.text(o).trim().to_string())
}
fn blockish(s: &Style) -> bool {
    !matches!(s.display, Display::Inline | Display::InlineBlock | Display::InlineFlex | Display::InlineGrid)
}
fn blockify(b: &mut Bx) {
    let d = match b.s.display {
        Display::Inline | Display::InlineBlock => Display::Block,
        Display::InlineFlex => Display::Flex,
        Display::InlineGrid => Display::Grid,
        d => d,
    };
    if d != b.s.display || b.s.float != 0 {
        let mut t = (*b.s).clone();
        (t.display, t.float) = (d, 0);
        b.s = Arc::new(t);
    }
}
/// Izgarada bir öğenin yeri: (sütun, satır, sütun sayısı, satır sayısı)
type Cell = (usize, usize, usize, usize);
/// Bir öğenin yayıldığı sütunlardan (`at`, `n`) istediği: en az, en dar ve en geniş hâli
#[derive(Debug, Clone)]
struct Need { at: usize, n: usize, least: f32, lo: f32, hi: f32, /** `least` içerikten geldi: sütunların üst sınırını aşamaz */ soft: bool }
/// Izgaraya ayrılan yer: belli ya da içeriğe göre (en dar, en geniş)
#[derive(Clone, Copy, PartialEq)]
enum Room { Px(f32), Min, Max, /// Boyu belirsiz ızgaranın satırları
    Free }
/// Öğe içeriğinden küçük olamaz mı: yayıldığı sütunlardan biri içeriğe göre olmalı, birden çoksa hiçbiri `fr` olmamalı
fn loose(t: &[Track], at: usize, n: usize) -> bool {
    let auto = |x: &Track| matches!(x, Track::Len(Len::Auto | Len::Fr(_) | Len::Pct(_)) | Track::MinMax(Len::Auto | Len::Pct(_), _) | Track::Fit(_));
    let fr = |x: &Track| matches!(x, Track::Len(Len::Fr(_)) | Track::MinMax(_, Len::Fr(_)));
    let t = &t[at.min(t.len())..(at + n).min(t.len())];
    t.iter().any(auto) && (n == 1 || !t.iter().any(fr))
}
fn offsets(v: &[f32], gap: f32) -> Vec<f32> {
    let mut out = vec![0.0];
    for x in v {
        out.push(out[out.len() - 1] + x + gap);
    }
    out
}
pub fn case(t: &str, k: u8, tr: bool) -> String {
    match k {
        // Türkçe sayfada i → İ
        1 if tr => t.replace('i', "İ").to_uppercase(),
        1 => t.to_uppercase(),
        // I → ı, İ → i
        2 if tr => t.replace('I', "ı").replace('İ', "i").to_lowercase(),
        2 => t.to_lowercase(),
        3 => {
            let up = |c: char| if tr && c == 'i' { 'İ' } else { c.to_uppercase().next().unwrap_or(c) };
            let mut p = ' ';
            t.chars().map(|c| { let r = if !p.is_alphanumeric() && !matches!(p, '\'' | '’') { up(c) } else { c }; p = c; r }).collect()
        }
        _ => t.into(),
    }
}
/// Listenin ilk numarası ve adımı (`<ol reversed>` geriye sayar)
fn numbering(d: &Dom, n: Id) -> (i32, i32) {
    let back = d.tag(n) == "ol" && d.attr(n, "reversed").is_some();
    let first = d.attr(n, "start").and_then(|s| s.trim().parse().ok());
    (first.unwrap_or_else(|| if back { d.elem_kids(n).filter(|k| d.tag(*k) == "li").count() as i32 } else { 1 }), if back { -1 } else { 1 })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_numbers() {
        let of = |s: &str| {
            let d = crate::html::parse(s, false);
            numbering(&d, d.find("ol").unwrap())
        };
        assert_eq!(of("<ol><li>a<li>b</ol>"), (1, 1));
        assert_eq!(of("<ol start=5><li>a</ol>"), (5, 1));
        assert_eq!(of("<ol reversed><li>a<li>b<li>c<ol><li>x</ol></ol>"), (3, -1));
        assert_eq!(of("<ol reversed start=10><li>a</ol>"), (10, -1));
    }
    #[test]
    fn turkish_case() {
        assert_eq!(case("ışık istanbul", 1, true), "IŞIK İSTANBUL");
        assert_eq!(case("IŞIK İSTANBUL", 2, true), "ışık istanbul");
        assert_eq!(case("istanbul ılık iğde'nin izmir’in", 3, true), "İstanbul Ilık İğde'nin İzmir’in");
        assert_eq!((case("title", 1, false), case("TITLE", 2, false), case("in it", 3, false)), ("TITLE".into(), "title".into(), "In It".into()));
    }
}

/// Kapsayıcı sorgularına konu olan kutuların iç eni ve boyu; yalnız enine bakılanın boyu 0 yazılır
pub fn boxes(b: &Bx, env: Env, out: &mut Vec<(Id, f32, f32)>) {
    if let (Some(n), true) = (b.node, b.s.cont.0 > 0) {
        let p = |i: usize| b.s.border(i) + b.s.p[i].px(b.s.size, Some(b.w), env).unwrap_or(0.0);
        out.push((n, (b.w - p(1) - p(3)).max(0.0), if b.s.cont.0 > 1 { (b.h - p(0) - p(2)).max(0.0) } else { 0.0 }));
    }
    for k in &b.kids { boxes(k, env, out) }
}
