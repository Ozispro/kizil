// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Hangi öğe nasıl görünecek: kuralların öncelik sırası, miras ve hesaplanmış değerler.
use crate::{
    css::*,
    dom::{Data, Dom, Id, Log, SHADE},
    hareket::{Motion, Moves, Raw},
};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display { None, Block, Inline, InlineBlock, Flex, InlineFlex, Grid, InlineGrid, ListItem, Table, RowGroup, Row, Cell, Caption, Contents, FlowRoot }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pos { Static, Relative, Absolute, Fixed, Sticky }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align { Start, Center, End, Stretch, Between, Around, Evenly, Baseline, Auto }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum White { Normal, Nowrap, Pre, PreWrap, PreLine }
#[derive(Debug, Clone, PartialEq)]
pub enum VAlign { Base, Top, Middle, Bottom, TextTop, TextBottom, Sub, Super, Shift(Len) }
#[derive(Debug, Clone, PartialEq)]
pub enum LineH { Normal, Num(f32), Px(f32) }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grad {
    pub angle: f32, pub stops: Vec<(Rgba, Option<Len>)>, pub radial: bool, pub conic: bool, pub repeat: bool,
    /// Dairesel ve açısal geçişin ortası; biçimi: çember mi, nereye kadar (0 uzak köşe, 1 yakın kenar, 2 yakın köşe, 3 uzak kenar) ya da yazılı yarıçapları
    pub at: Option<(Len, Len)>, pub circle: bool, pub reach: u8, pub wide: Option<(Len, Len)>,
    /// Zeminde küçük parçalar hâlinde: kutuya göre yeri ve boyu, hangi yönlerde yinelendiği
    pub tile: Option<([f32; 4], (bool, bool))>,
}
/// Bir zemin katmanının resmi
#[derive(Debug, Clone, PartialEq)]
pub enum Pic { None, Url(Arc<str>), Grad(Arc<Grad>) }
/// Zemin katmanları, en üstteki başta. Her özellik kendi listesini tutar; kısa kalan liste başa döner
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Back { pub pics: Vec<Pic>, pub sizes: Vec<BgSize>, pub at: Vec<(Len, Len)>, pub reps: Vec<(bool, bool)>, /** mask-clip: 0 kenarlıkla, 1 iç boşlukla, 2 yalnız içerik */ pub cuts: Vec<u8>, /** mask-composite: katman altındakilerle nasıl birleşir (0 add, 1 subtract, 2 intersect, 3 exclude) */ pub mixes: Vec<u8> }
impl Back {
    pub fn cut(&self, i: usize) -> u8 { if self.cuts.is_empty() { 0 } else { self.cuts[i % self.cuts.len()] } }
    pub fn mix(&self, i: usize) -> u8 { if self.mixes.is_empty() { 0 } else { self.mixes[i % self.mixes.len()] } }
    pub fn size(&self, i: usize) -> &BgSize { if self.sizes.is_empty() { &BgSize::Auto } else { &self.sizes[i % self.sizes.len()] } }
    pub fn place(&self, i: usize) -> &(Len, Len) { if self.at.is_empty() { &(ZERO, ZERO) } else { &self.at[i % self.at.len()] } }
    pub fn rep(&self, i: usize) -> (bool, bool) { if self.reps.is_empty() { (true, true) } else { self.reps[i % self.reps.len()] } }
    pub fn url(&self) -> Option<&Arc<str>> { self.pics.iter().find_map(|p| match p { Pic::Url(u) => Some(u), _ => None }) }
    pub fn grad(&self) -> Option<&Arc<Grad>> { self.pics.iter().find_map(|p| match p { Pic::Grad(g) => Some(g), _ => None }) }
}
/// `clip-path` biçimi: içe çekilmiş dikdörtgen (kenarlar, köşeler), elips (yarıçaplar, orta) ya da çokgen
#[derive(Debug, Clone, PartialEq)]
pub enum Path { Inset([Len; 4], [Len; 4]), Oval(Option<(Len, Len)>, bool, (Len, Len)), Poly(Vec<(Len, Len)>), /// Eski `clip: rect(üst, sağ, alt, sol)`: yalnız akıştan çıkan öğeyi kırpar
    Rect([Len; 4]) }
#[derive(Debug, Clone, PartialEq)]
pub enum BgSize { Auto, Cover, Contain, Fixed(Len, Len) }
#[derive(Debug, Clone, PartialEq)]
pub struct Shadow { pub x: f32, pub y: f32, pub blur: f32, pub spread: f32, pub color: Rgba, pub inset: bool, /** Kutunun altı da boyansın mı */ pub under: bool }
#[derive(Debug, Clone, PartialEq)]
pub enum Track { Len(Len), MinMax(Len, Len), /** fit-content(…) */ Fit(Len) }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tracks { pub list: Vec<Track>, /// repeat(auto-fill|auto-fit, …) ve listedeki yeri
    pub auto: Option<Vec<Track>>, pub fit: bool, pub auto_at: usize,
    /// Çizgi adları: (kaçıncı çizgi, kendini çoğaltan bölümden sonra mı, ad)
    pub names: Vec<(usize, bool, String)>, /// Üst ızgaranın çizgileri kullanılır
    pub sub: bool }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line { pub at: Option<i32>, pub span: i32, pub name: Option<String> }

/// `@container` sorgularının baktığı kutu; boyu son yerleşimden bilinir
#[derive(Debug, Clone, PartialEq)]
pub struct Cont { up: Option<Arc<Cont>>, names: Option<Arc<str>>, kind: u8, size: Option<(f32, f32)> }

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    // miras alınanlar
    pub color: Rgba,
    pub size: f32,
    /// Üstteki kapsayıcılar (`container-type`), en yakını önce
    pub inside: Option<Arc<Cont>>,
    /// Kendisi kapsayıcıysa: türü (1 en, 2 en ve boy) ve adları
    pub cont: (u8, Option<Arc<str>>),
    /// Akıştan çıkmadan önce satır içiydi: yeri yazılmadıysa satırda kaldığı noktadır
    pub flowy: bool,
    /// Yazı boyu piksel ya da rem ile yazıldı: `monospace` yazıda küçülmez
    pub fixed: bool,
    pub family: Arc<str>,
    pub weight: u16,
    pub italic: bool,
    pub lh: LineH,
    pub align: Align,
    /// `<center>` ve `align=center`: yazıyla birlikte içindeki kutular da ortalanır (1), sağa yaslanır (2)
    pub mid: u8, /// `text-align: left|right` diye mi yazıldı (`start|end` değil)
    pub side: bool,
    pub white: White,
    pub spacing: f32,
    /// word-spacing
    pub gapw: f32,
    /// accent-color: işaret kutularının rengi
    pub accent: Option<Rgba>,
    /// `appearance: none`: form öğesini site kendisi çizer (miras alınmaz)
    pub raw: bool,
    /// `break-inside: avoid`: sütunlar arasında bölünmez
    pub solid: bool,
    pub upper: u8,
    pub list: Arc<str>,
    pub list_inside: bool,
    pub visible: bool,
    /// `pointer-events: none`: fare ve parmak altındakine geçer
    pub ghost: bool,
    /// `inert` öğenin içinde: tıklanmaz, içeriden `pointer-events` ile geri açılamaz
    pub inert: bool,
    pub indent: f32,
    /// `direction: rtl`: yazı sağdan sola akar
    pub rtl: bool,
    pub collapse: bool,
    /// Tablo başlığı altta
    pub low: bool,
    pub bspace: f32,
    /// `table-layout: fixed`: sütunlar içeriğe bakmaz (miras alınmaz)
    pub rigid: bool,
    pub glow: Option<Arc<Vec<Shadow>>>,
    pub breaks: bool,
    /// `text-wrap: balance`: satırlar birbirine yakın uzunlukta
    pub balance: bool,
    /// `text-box-trim`: ilk satırın üstü (1) ve son satırın altı (2) kırpılır; `text-box-edge`: üstte 1 büyük harf, 2 `x` boyu, altta 1 taban çizgisi
    pub trim: u8,
    pub edge: (u8, u8),
    /// `zoom`: üsttekilerle çarpılmış büyütme; mutlak uzunluklar okunurken bununla çarpılır
    pub zoom: f32,
    pub vars: Arc<HashMap<Arc<str>, Arc<str>>>,
    /// `font-variation-settings`
    pub axes: Option<Arc<crate::text::Axes>>,
    /// `vars` içinde içtekilere geçmeyen (@property … inherits: false) bir değer var
    pub loose: bool,
    // alınmayanlar
    pub display: Display,
    pub pos: Pos,
    pub float: i8,
    pub clear: u8,
    pub w: Len, pub h: Len, pub minw: Len, pub minh: Len, pub maxw: Len, pub maxh: Len,
    pub aspect: Option<f32>,
    pub m: [Len; 4],
    pub p: [Len; 4],
    pub bw: [f32; 4],
    pub bs: [bool; 4],
    /// 0 düz, 1 kesikli, 2 noktalı, 3 çift
    pub bk: [u8; 4],
    pub bc: [Option<Rgba>; 4],
    pub radius: [Len; 4],
    pub inset: [Len; 4],
    pub border_box: bool,
    pub bg: Rgba,
    pub back: Option<Arc<Back>>,
    /// mask-image: simge yazı tipleri yerine kullanılan tek renkli simgeler ve kenarı eriyen kutular
    pub mask: Option<Arc<Back>>,
    pub path: Option<Arc<Path>>,
    /// mix-blend-mode: `BLENDS` içindeki sırası
    pub blend: u8,
    /// `filter: drop-shadow()`
    pub drops: Option<Arc<[Shadow]>>,
    /// `backdrop-filter: blur()`
    pub frost: f32,
    /// background-clip: 1 padding-box, 2 content-box
    pub inner: u8,
    /// border-image: renk geçişli kenarlık
    pub rim: Option<Arc<Grad>>,
    /// İlk yazılan en üsttedir
    pub shadow: Option<Arc<[Shadow]>>,
    /// outline: kalınlık, kutudan uzaklık, renk, kesikli mi
    pub ring: Option<(f32, f32, Rgba, bool)>,
    /// `field-sizing: content`: yazı kutusu içindeki kadar büyür
    pub snug: bool,
    pub opacity: f32,
    pub clip: bool,
    /// overflow'un yazılan değerleri (yatay, dikey): 0 visible, 1 hidden, 2 clip, 3 scroll, 4 auto
    pub over: [u8; 2],
    /// overflow görünür değil
    pub scroll: bool,
    /// Yatay kaydırılan bir kutunun içinde: satırlar kesilmek yerine kırılır
    pub soft: bool,
    /// Kullanıcının kaydırabildiği eksenler (yatay, dikey) ve çubuğu gizli mi
    pub roll: (bool, bool),
    pub bare: bool,
    pub z: Option<i32>,
    pub valign: VAlign,
    pub deco: u8,
    pub deco_color: Option<Rgba>,
    /// Altı çizginin biçimi (0 düz, 1 kesikli, 2 noktalı, 3 çift, 4 dalgalı), kalınlığı ve uzaklığı (eksi: kendiliğinden)
    pub deco_line: (u8, f32, f32),
    pub shift: Option<(Len, Len)>,
    /// `transform` büyütmesi ve sabit kalan noktası
    pub stretch: Option<(f32, f32)>,
    /// Döndürme, eğme ve aynalama: sütunları (a, b) ve (c, d) olan dönüşüm. `stretch` ile birlikte olmaz
    pub turn: Option<[f32; 4]>,
    /// Üç boyutlu dönüşle arkası bize dönmüş
    pub flip: bool,
    /// `isolation`, `will-change`, `filter` gibi, tek başına katman bağlamı kuran özellikler (her biri bir bit)
    pub alone: u16,
    /// `-webkit-line-clamp`: en çok satır (0: sınırsız); yalnızca `display: -webkit-box` kutularda işler
    pub clamp: u16, pub boxy: bool,
    /// `filter`in renk değiştiren kısmı (gri, parlak, ters çevrilmiş): 3 satır 4 sütunluk dönüşüm, resimlere uygulanır
    pub sieve: Option<Arc<[f32; 12]>>,
    /// `backface-visibility: hidden`
    pub thin: bool,
    /// Dönüşümün yazıldığı biçimi
    pub tf: Option<Arc<Bend>>,
    pub pin: (Len, Len),
    pub ellipsis: bool,
    pub column: bool,
    pub reverse: bool,
    pub wrap: bool,
    /// `wrap-reverse`
    pub turned: bool,
    pub grow: f32, pub shrink: f32, pub basis: Len,
    pub order: i32,
    pub justify: Align, pub items: Align, pub content: Align, pub selfa: Align, pub justify_items: Align, pub justify_self: Align,
    pub gap: (Len, Len),
    pub cols: Arc<Tracks>, pub rows: Arc<Tracks>, pub auto_rows: Option<Track>, pub auto_cols: Option<Track>,
    pub areas: Option<Arc<Vec<Vec<String>>>>,
    pub gc: (Line, Line), pub gr: (Line, Line),
    pub flow_col: bool, pub dense: bool,
    pub content_str: Option<Arc<str>>,
    /// Sayaçlar: (ad, değer, sıfırla mı)
    pub counts: Option<Arc<Vec<(String, i32, bool)>>>,
    /// `-webkit-text-fill-color`
    pub fill: Option<Rgba>,
    /// `background-clip:text`: zemin yazının içine boyanır; geçiş, içindeki yazılara miras kalır
    pub cut: bool,
    pub ink: Option<Arc<Grad>>,
    /// `filter:blur()`
    pub blur: f32,
    pub fit: u8,
    /// columns: sütun sayısı ve en az genişliği
    pub multicol: (u8, Option<Len>),
    pub link: bool,
    /// color-scheme: 1 açık, 2 koyu destekli
    pub scheme: u8,
    /// SVG: dolgu, çizgi, yazı hizası
    pub svg: [Option<Arc<str>>; 3],
    /// Miras alınmayan bir özelliği üstünden açıkça istedi (`width:inherit`)
    pub tied: bool,
    /// Geçişleri ve canlandırmaları (src/hareket.rs)
    pub motion: Option<Arc<Motion>>,
}

impl Style {
    /// Ölçeği sıfır: yer tutar ama görünmez
    pub fn gone(&self) -> bool { self.stretch.is_some_and(|z| z.0 == 0.0 || z.1 == 0.0) }
    /// `position: absolute` olan içindekilere kap olur mu (`will-change: transform`, `contain`, `filter`)
    pub fn holds(&self) -> bool { self.alone & (2 | 4 | 32 | 64 | 128) != 0 }
    pub fn root() -> Self {
        Style {
            color: BLACK, inside: None, cont: (0, None), flowy: false, size: 16.0, fixed: false, family: "serif".into(), weight: 400, italic: false, lh: LineH::Normal, align: Align::Start, mid: 0, side: false, white: White::Normal, spacing: 0.0, gapw: 0.0, accent: None, raw: false, solid: false, upper: 0, list: "disc".into(), list_inside: false,
            visible: true, ghost: false, inert: false, indent: 0.0, rtl: false, collapse: false, low: false, bspace: 0.0, rigid: false, glow: None, breaks: false, balance: false, trim: 0, edge: (0, 0), zoom: 1.0, vars: Arc::default(), axes: None, loose: false,
            display: Display::Inline, pos: Pos::Static, float: 0, clear: 0, w: Len::Auto, h: Len::Auto, minw: Len::Auto, minh: Len::Auto, maxw: Len::Auto, maxh: Len::Auto, aspect: None,
            m: [ZERO; 4], p: [ZERO; 4], bw: [3.0; 4], bs: [false; 4], bk: [0; 4], bc: [None; 4], radius: [ZERO; 4], inset: [const { Len::Auto }; 4], border_box: false,
            bg: CLEAR, back: None, mask: None, path: None, blend: 0, drops: None, frost: 0.0, inner: 0, rim: None, shadow: None, ring: None, snug: false, over: [0; 2], opacity: 1.0, roll: (false, false), bare: false, clip: false, scroll: false, soft: false, z: None, valign: VAlign::Base, deco: 0, deco_color: None, deco_line: (0, -1.0, -1.0),
            shift: None, stretch: None, turn: None, flip: false, alone: 0, clamp: 0, boxy: false, sieve: None, thin: false, tf: None, pin: (Len::Pct(50.0), Len::Pct(50.0)), ellipsis: false, column: false, reverse: false, wrap: false, turned: false, grow: 0.0, shrink: 1.0, basis: Len::Auto, order: 0,
            justify: Align::Auto, items: Align::Stretch, content: Align::Stretch, selfa: Align::Auto, justify_items: Align::Stretch, justify_self: Align::Auto, gap: (ZERO, ZERO),
            cols: Arc::default(), rows: Arc::default(), auto_rows: None, auto_cols: None, areas: None, gc: Default::default(), gr: Default::default(), flow_col: false, dense: false, content_str: None, counts: None, fill: None, cut: false, ink: None, blur: 0.0, fit: 0, multicol: (0, None), link: false, scheme: 0, svg: [None, None, None], tied: false, motion: None,
        }
    }
    pub fn child(&self) -> Self {
        // Aktarılmayan özellikler ortak bir örnekten gelir; her öğe için yeniden kurulmaz
        static BASE: std::sync::OnceLock<Style> = std::sync::OnceLock::new();
        let r = BASE.get_or_init(Style::root).clone();
        Style {
            color: self.color, inside: self.inside.clone(), size: self.size, fixed: self.fixed, family: self.family.clone(), weight: self.weight, italic: self.italic, lh: self.lh.clone(), align: self.align, mid: self.mid, side: self.side, white: self.white, spacing: self.spacing, gapw: self.gapw, accent: self.accent, deco_line: (0, -1.0, self.deco_line.2), upper: self.upper,
            list: self.list.clone(), list_inside: self.list_inside, visible: self.visible, ghost: self.ghost, inert: self.inert, indent: self.indent, rtl: self.rtl, collapse: self.collapse, low: self.low, bspace: self.bspace, glow: self.glow.clone(), breaks: self.breaks, balance: self.balance, edge: self.edge, zoom: self.zoom, vars: self.vars.clone(), loose: self.loose, axes: self.axes.clone(), link: self.link, svg: self.svg.clone(), soft: self.soft, fill: self.fill, ink: self.ink.clone(),
            ..r
        }
    }
    /// Çocukları esnek kutu ya da ızgara öğesi mi?
    fn lays(&self) -> bool { matches!(self.display, Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid) }
    /// İçindekilere `o` ile aynı şeyi mi aktarır?
    pub fn passes(&self, o: &Style) -> bool {
        macro_rules! same { ($($f:ident)*) => { $(self.$f == o.$f)&&* } }
        self.lays() == o.lays() && same!(color inside size fixed weight italic lh align mid white spacing gapw accent deco_line upper list_inside visible ghost inert indent rtl collapse low bspace breaks zoom edge link soft fill deco deco_color opacity sieve family list glow svg ink vars axes)
    }
    /// Üstün yazısına çekilen çizgi satır içindekilere de çizilir, saydamlığı içindekilerle çarpılır. `free`: üst katmandaki öğe
    fn drawn(&mut self, up: &Style, free: bool) {
        if up.deco != 0 && self.float == 0 && !matches!(self.pos, Pos::Absolute | Pos::Fixed) && !matches!(self.display, Display::InlineBlock | Display::InlineFlex | Display::InlineGrid) {
            if self.deco == 0 { self.deco_line = up.deco_line }
            self.deco |= up.deco;
            self.deco_color = self.deco_color.or(up.deco_color).or(Some(up.color));
        }
        if up.opacity < 1.0 && !free { self.opacity *= up.opacity }
        if let Some(u) = up.sieve.as_ref().filter(|_| !free) { self.sieve = Some(self.sieve.as_ref().map_or(u.clone(), |s| sift(u, s).into())) }
    }
    pub fn line_height(&self) -> f32 {
        match self.lh {
            LineH::Normal => self.size * 1.2,
            LineH::Num(n) => self.size * n,
            LineH::Px(p) => p,
        }
    }
    fn backs(&mut self) -> &mut Back { Arc::make_mut(self.back.get_or_insert_default()) }
    /// Zemininde resim ya da renk geçişi var mı?
    pub fn pictured(&self) -> bool { self.back.as_ref().is_some_and(|b| b.pics.iter().any(|p| *p != Pic::None)) }
    /// Boşluksuz, dolgusuz ve kenarlıksız kutu
    pub fn bare_edges() -> ([Len; 4], [Len; 4], [bool; 4]) { ([ZERO; 4], [ZERO; 4], [false; 4]) }
    pub fn border(&self, i: usize) -> f32 {
        if self.bs[i] { self.bw[i] } else { 0.0 }
    }
}

pub struct Cascade {
    pub dark: bool,
    /// Kapsayıcıların son yerleşimdeki iç boyu
    pub boxes: HashMap<Id, (f32, f32)>,
    /// Belge betikler açıkken ayrıştırıldı: <noscript> gizlenir
    /// Eski kipte açılan belge: birimsiz uzunluklar ve işaretsiz renkler geçerlidir, tablo üstünün yazı biçimini almaz
    pub quirks: bool,
    pub scripts: bool,
    /// Kural takımları; ilki belgenin kendisinindir
    sets: Vec<Arc<Set>>,
    /// Gölge kökü → takımının sırası
    shades: HashMap<Id, u32>,
    pub env: Env,
    /// Seçicilerin düğümlere bıraktığı izler
    pub marks: Marks,
    /// Son bakılan öğenin üstündekiler ve adları; belge değişince düşer
    chain: RefCell<(u64, Vec<(Id, Sieve)>)>,
}
/// Kuralın yeri: takımı ve sırası
type At = (u32, u32);

fn align(v: &str) -> Option<Align> {
    let v = v.trim_start_matches("safe ").trim_start_matches("unsafe ").trim_start_matches("first ");
    Some(match v {
        "center" | "-webkit-center" => Align::Center,
        "flex-start" | "start" | "left" | "self-start" | "-webkit-left" => Align::Start,
        "flex-end" | "end" | "right" | "self-end" | "-webkit-right" => Align::End,
        "stretch" => Align::Stretch,
        "space-between" => Align::Between,
        "space-around" => Align::Around,
        "space-evenly" => Align::Evenly,
        "baseline" => Align::Baseline,
        "normal" | "auto" => Align::Auto,
        "justify" => Align::Start,
        _ => return None,
    })
}
/// 1-4 değerli kısa yazımı [üst, sağ, alt, sol] yapar.
fn four<T: Clone>(v: Vec<T>) -> Option<[T; 4]> {
    let g = |i: usize| v[i].clone();
    Some(match v.len() {
        1 => [g(0), g(0), g(0), g(0)],
        2 => [g(0), g(1), g(0), g(1)],
        3 => [g(0), g(1), g(2), g(1)],
        4 => [g(0), g(1), g(2), g(3)],
        _ => return None,
    })
}
fn is_style(w: &str) -> bool {
    matches!(w, "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset" | "-kizil")
}
fn line_kind(w: &str) -> u8 {
    match w { "dashed" => 1, "dotted" => 2, "double" => 3, "-kizil" => 4, _ => 0 }
}
fn track(s: &str) -> Option<Track> {
    if let Some(("minmax", a)) = func(s) {
        let v = commas(a);
        return Some(Track::MinMax(len(v.first()?)?, len(v.get(1)?)?));
    }
    if let Some(("fit-content", a)) = func(s) {
        return len(a.trim()).map(Track::Fit);
    }
    len(s).map(Track::Len)
}
fn tracks(s: &str) -> Option<Tracks> {
    let mut t = Tracks::default();
    if s == "none" {
        return Some(t);
    }
    if let Some(r) = s.strip_prefix("subgrid") {
        t.sub = true;
        for (i, w) in words(r).into_iter().filter(|w| w.starts_with('[')).enumerate().take(500) { t.names.extend(w.trim_matches(['[', ']']).split_ascii_whitespace().map(|n| (i, false, n.to_string()))) }
        return Some(t);
    }
    fn name(t: &mut Tracks, w: &str) {
        let at = (t.list.len(), t.auto.is_some());
        t.names.extend(w.trim_matches(['[', ']']).split_ascii_whitespace().map(|n| (at.0, at.1, n.to_string())));
    }
    for w in words(s) {
        if w.starts_with('[') {
            name(&mut t, w);
        } else if let Some(("repeat", a)) = func(w) {
            let (n, r) = a.split_once(',')?;
            let r = words(r);
            match n.trim() {
                "auto-fill" | "auto-fit" => {
                    t.fit = n.trim() == "auto-fit";
                    t.auto_at = t.list.len();
                    t.auto = Some(r.into_iter().filter(|w| !w.starts_with('[')).map(track).collect::<Option<_>>()?);
                }
                n => for _ in 0..n.parse::<usize>().ok()?.min(200) {
                    for w in &r {
                        if w.starts_with('[') { name(&mut t, w) } else { t.list.push(track(w)?) }
                    }
                }
            }
        } else {
            t.list.push(track(w)?);
        }
    }
    t.list.truncate(500);
    t.names.truncate(1000);
    Some(t)
}
/// `grid-column-start` ve benzerleri: `at` çizgi numarası, 0 ise `span`
fn line(s: &str) -> Line {
    let mut l = Line { at: None, span: 1, name: None };
    let w = words(s);
    let span = w.contains(&"span");
    let n = w.iter().find_map(|n| n.parse::<i32>().ok());
    if span {
        l.span = n.unwrap_or(1).clamp(1, 500);
        l.at = Some(0);
        return l;
    }
    if let Some(n) = n.filter(|n| *n != 0) {
        l.at = Some(n.clamp(-500, 500));
        l.span = 0;
    }
    l.name = w.iter().find(|n| **n != "auto" && n.parse::<i32>().is_err()).map(|n| n.to_string());
    l
}
/// Sayı ya da yüzde
pub fn ratio(a: &str) -> Option<f32> { a.strip_suffix('%').map_or_else(|| a.parse().ok(), |a| a.parse::<f32>().ok().map(|a| a / 100.0)) }
/// Hesapta kalan küçük artık, tam değerine çekilir
fn near(v: f32) -> f32 { let r = v.round(); if (v - r).abs() < 1e-5 { r } else { v } }
fn spin(a: f32) -> [f32; 4] { let (s, c) = (near(a.sin()), near(a.cos())); [c, s, -s, c] }
/// İki dönüşümün çarpımı; sütunlar (a, b) ve (c, d)
pub fn onto(m: &[f32; 4], n: &[f32; 4]) -> [f32; 4] {
    [m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3]].map(near_zero)
}
fn near_zero(v: f32) -> f32 { if v.abs() < 1e-6 { 0.0 } else { v } }
const ONE: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
/// `translate`, `rotate`, `scale` ve `transform`: hepsi bu sırayla uygulanır
#[derive(Debug, Clone, PartialEq)]
pub struct Bend { pub go: (Len, Len), pub rot: f32, pub sc: (f32, f32), pub main: Option<(Len, Len, [f32; 4], bool)> }
impl Style {
    pub fn bend(&mut self, f: impl FnOnce(&mut Bend)) {
        let mut t = self.tf.take().map_or(Bend { go: (ZERO, ZERO), rot: 0.0, sc: (1.0, 1.0), main: None }, |t| (*t).clone());
        f(&mut t);
        let own = onto(&spin(t.rot.to_radians()), &[t.sc.0, 0.0, 0.0, t.sc.1]);
        let bare = t.main.is_none() && own == ONE && t.go == (ZERO, ZERO);
        let (x, y, m, flip) = t.main.clone().unwrap_or((ZERO, ZERO, ONE, false));
        let all = onto(&own, &m);
        let add = |g: &Len, p: f32, q: f32| {
            let mut l: Vec<Len> = [(g, 1.0), (&x, p), (&y, q)].into_iter().filter(|(a, z)| **a != ZERO && *z != 0.0).map(|(a, z)| if z == 1.0 { a.clone() } else { Len::Mul(z, a.clone().into()) }).collect();
            match l.len() { 0 => ZERO, 1 => l.remove(0), _ => Len::Sum(l.into()) }
        };
        self.shift = (!bare).then(|| (add(&t.go.0, own[0], own[2]), add(&t.go.1, own[1], own[3])));
        let plain = all[1] == 0.0 && all[2] == 0.0 && all[0] >= 0.0 && all[3] >= 0.0 || all[0] * all[3] == all[1] * all[2];
        self.stretch = (plain && all != ONE).then_some(if all[0] * all[3] == all[1] * all[2] { (0.0, 0.0) } else { (all[0], all[3]) });
        self.turn = (!plain).then_some(all);
        self.flip = flip;
        self.tf = (!bare).then(|| t.into());
    }
}
/// Açı, derece olarak
pub fn angle(s: &str) -> Option<f32> {
    [("deg", 1.0), ("grad", 0.9), ("rad", 180.0 / std::f32::consts::PI), ("turn", 360.0)].into_iter().find_map(|(u, k)| Some(s.strip_suffix(u)?.parse::<f32>().ok()? * k))
}
/// Zemin katmanının sözcükleri: `/` ayrı sözcüktür, kapanan parantezin ardı da yeni sözcüktür (`url(a.png)no-repeat`)
fn parts(s: &str) -> Vec<&str> {
    let (mut l, mut depth, mut quote, mut from) = (vec![], 0, None, 0);
    for (i, c) in s.char_indices() {
        let cut = match (quote, c) {
            (Some(q), c) => { if c == q { quote = None } false }
            (_, '"' | '\'') => { quote = Some(c); false }
            (_, '(') => { depth += 1; false }
            (_, ')') => { depth -= 1; if depth <= 0 { depth = 0; l.push(&s[from..=i]); from = i + 1 } false }
            (_, c) => depth == 0 && (c == '/' || c.is_whitespace()),
        };
        if cut { l.push(&s[from..i]); if c == '/' { l.push("/") } from = i + c.len_utf8() }
    }
    l.push(&s[from..]);
    l.retain(|x| !x.trim().is_empty());
    l
}
/// background-position'ın bir katmanı: "right 12px center" gibi kenardan uzaklıklar da olur
fn place(w: &[&str]) -> Option<(Len, Len)> {
    let far = |l: Len| Len::Sum(vec![Len::Pct(100.0), Len::Mul(-1.0, Box::new(l))].into());
    let half = Len::Pct(50.0);
    let (mut x, mut y, mut i) = (None, None, 0);
    while i < w.len() {
        let off = w.get(i + 1).filter(|_| w.len() > 2).and_then(|l| len(l));
        let took = off.is_some() && matches!(w[i], "left" | "right" | "top" | "bottom");
        match w[i] {
            "left" => x = Some(off.unwrap_or(ZERO)),
            "right" => x = Some(off.map_or(Len::Pct(100.0), far)),
            "top" => y = Some(off.unwrap_or(ZERO)),
            "bottom" => y = Some(off.map_or(Len::Pct(100.0), far)),
            "center" => if x.is_none() && !w[i + 1..].iter().any(|n| matches!(*n, "left" | "right")) { x = Some(half.clone()) } else if y.is_none() { y = Some(half.clone()) },
            n => { let l = len(n)?; if x.is_none() { x = Some(l) } else if y.is_none() { y = Some(l) } }
        }
        i += 1 + took as usize;
    }
    (x.is_some() || y.is_some()).then(|| (x.unwrap_or(half.clone()), y.unwrap_or(half)))
}
/// Karışım biçimleri, `Style::blend` sırasıyla
fn mask_box(w: &str) -> Option<u8> { Some(match w { "border-box" => 0, "padding-box" | "padding" => 1, "content-box" | "content" => 2, _ => return None }) }
fn mask_mix(w: &str) -> Option<u8> { Some(match w { "add" | "source-over" => 0, "subtract" | "source-out" => 1, "intersect" | "source-in" => 2, "exclude" | "xor" => 3, _ => return None }) }
pub const BLENDS: [&str; 16] = ["normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity"];
fn decor(w: &str) -> Option<u8> { ["solid", "dashed", "dotted", "double", "wavy"].iter().position(|x| *x == w).map(|i| i as u8) }
fn path(v: &str) -> Option<Path> {
    let (f, a) = words(v).into_iter().find_map(func)?;
    let half = || (Len::Pct(50.0), Len::Pct(50.0));
    Some(match f {
        "inset" => {
            let w = words(a);
            let i = w.iter().position(|x| *x == "round").unwrap_or(w.len());
            let round = w.get(i + 1..).unwrap_or(&[]).iter().take_while(|x| **x != "/").map(|x| len(x)).collect::<Option<Vec<_>>>()?;
            Path::Inset(four(w[..i].iter().map(|x| len(x)).collect::<Option<Vec<_>>>()?)?, four(round).unwrap_or([ZERO; 4]))
        }
        "circle" | "ellipse" => {
            let w = words(a);
            let i = w.iter().position(|x| *x == "at").unwrap_or(w.len());
            let r: Vec<Len> = w[..i].iter().filter_map(|x| len(x)).collect();
            Path::Oval(r.first().map(|x| (x.clone(), r.get(1).unwrap_or(x).clone())), f == "circle", w.get(i + 1..).and_then(place).unwrap_or_else(half))
        }
        "polygon" => {
            let l: Vec<_> = commas(a).into_iter().take(500).filter_map(|p| { let w = words(p); Some((len(w.first()?)?, len(w.get(1)?)?)) }).collect();
            // Alanı olmayan çokgen (`polygon(0 0, 0 0)`) öğeyi bütünüyle gizler
            if l.is_empty() { return None }
            Path::Poly(l)
        }
        _ => return None,
    })
}
fn bg_size(w: &[&str]) -> Option<BgSize> {
    Some(match *w.first()? { "cover" => BgSize::Cover, "contain" => BgSize::Contain, "auto" if w.len() == 1 => BgSize::Auto, a => BgSize::Fixed(len(a)?, w.get(1).and_then(|b| len(b)).unwrap_or(Len::Auto)) })
}
fn repeat(w: &[&str]) -> (bool, bool) {
    match (w.first().copied().unwrap_or("repeat"), w.get(1)) { ("repeat-x", _) => (true, false), ("repeat-y", _) => (false, true), (a, b) => (a != "no-repeat", *b.unwrap_or(&a) != "no-repeat") }
}
fn gradient(s: &str) -> Option<Grad> {
    let (f, a) = func(s)?;
    let radial = f.contains("radial");
    let conic = f.contains("conic");
    if !(radial || conic || f.contains("linear")) {
        return None;
    }
    let p = commas(a);
    let mut g = Grad { angle: if conic { 0.0 } else { 180.0 }, radial, conic, repeat: f.contains("repeating"), ..Default::default() };
    for (i, x) in p.iter().enumerate() {
        let w = words(x);
        if i == 0 && conic && matches!(w.first(), Some(&("from" | "at"))) {
            g.angle = w.iter().position(|x| *x == "from").and_then(|i| angle(w.get(i + 1)?)).unwrap_or(0.0);
            g.at = w.iter().position(|x| *x == "at").and_then(|i| place(&w[i + 1..]));
            continue;
        }
        if i == 0 && radial && w.first().is_some_and(|c| color(c).is_none()) {
            let k = w.iter().position(|x| *x == "at").unwrap_or(w.len());
            g.at = w.get(k + 1..).and_then(place);
            let l: Vec<Len> = w[..k].iter().filter_map(|x| len(x)).collect();
            for x in &w[..k] { match *x { "circle" => g.circle = true, "closest-side" | "contain" => g.reach = 1, "closest-corner" => g.reach = 2, "farthest-side" => g.reach = 3, _ => {} } }
            g.circle |= l.len() == 1;
            g.wide = l.first().map(|a| (a.clone(), l.get(1).unwrap_or(a).clone()));
            continue;
        }
        if i == 0 && !radial {
            if let Some(d) = w.first().and_then(|x| angle(x)) {
                g.angle = d;
                continue;
            }
            if let Some(t) = x.strip_prefix("to ") {
                let h = |k: &str| t.contains(k);
                g.angle = match (h("top"), h("right"), h("bottom"), h("left")) {
                    (true, true, ..) => 45.0,
                    (_, true, true, _) => 135.0,
                    (_, _, true, true) => 225.0,
                    (true, _, _, true) => 315.0,
                    (true, ..) => 0.0,
                    (_, true, ..) => 90.0,
                    (_, _, _, true) => 270.0,
                    _ => 180.0,
                };
                continue;
            }
        }
        if let Some(c) = w.first().and_then(|c| color(c)) {
            // Bir renk iki konum alabilir: `red 0 25%`
            let at: Vec<Len> = w.iter().skip(1).filter_map(|l| if conic { angle(l).map(|a| Len::Pct(a / 3.6)).or_else(|| len(l)) } else { len(l) }).take(2).collect();
            if at.is_empty() {
                g.stops.push((c, None));
            }
            g.stops.extend(at.into_iter().map(|l| (c, Some(l))));
        }
    }
    (g.stops.len() > 1).then_some(g)
}
pub fn counter(kind: &str, n: i32) -> String {
    let abc = |base: u8| {
        let (mut n, mut s) = (n, String::new());
        while n > 0 {
            s.insert(0, (base + ((n - 1) % 26) as u8) as char);
            n = (n - 1) / 26;
        }
        s
    };
    match kind {
        "lower-alpha" | "lower-latin" => abc(b'a'),
        "upper-alpha" | "upper-latin" => abc(b'A'),
        "lower-roman" | "upper-roman" => {
            let (mut n, mut s) = (n.clamp(0, 3999), String::new());
            for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
                while n >= v {
                    s.push_str(r);
                    n -= v;
                }
            }
            if kind == "upper-roman" { s.to_uppercase() } else { s }
        }
        "decimal-leading-zero" => format!("{n:02}"),
        _ => n.to_string(),
    }
}
/// Liste işareti yazısı; daire ve kare için None (çizilir).
pub fn marker(kind: &str, n: i32) -> Option<String> {
    match kind {
        "disc" | "circle" | "square" => None,
        "disclosure-closed" => Some("▸".into()),
        "disclosure-open" => Some("▾".into()),
        k if k.starts_with(['"', '\'']) => Some(unquote(k)),
        k => Some(counter(k, n) + "."),
    }
}
fn unquote(s: &str) -> String {
    let s = s.trim();
    let Some(q) = s.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return String::new() };
    let body = s[1..].strip_suffix(q).unwrap_or(&s[1..]);
    let mut out = String::new();
    let mut it = body.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let mut h = String::new();
        while h.len() < 6 && it.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            h.push(it.next().unwrap());
        }
        if h.is_empty() {
            out.extend(it.next().filter(|c| *c != '\n'));
        } else {
            out.extend(u32::from_str_radix(&h, 16).ok().and_then(char::from_u32));
            it.next_if(|c| *c == ' ');
        }
    }
    out
}

/// Anahtarı zaten özet olan tablo
#[derive(Default, Clone, Copy)]
pub struct Plain(u64);
impl std::hash::Hasher for Plain {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) { for x in b { self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100_0000_01b3) } }
    fn write_u32(&mut self, v: u32) { self.0 = (v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) }
    fn write_u64(&mut self, v: u64) { self.0 = v.wrapping_mul(0x9E37_79B9_7F4A_7C15) }
    fn write_usize(&mut self, v: usize) { self.write_u64(v as u64) }
}
type By<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Plain>>;

/// Bir adın geçtiği kurallar, ad değişince kime dokunduklarına göre. Listeler dokunulan kuralların anahtarlarıdır;
/// içinde 0 varsa anahtar aranmaz, oradaki her öğeye bakılır
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Uses { pub own: bool, pub has: bool, pub all: bool, pub down: Vec<u32>, pub beside: Vec<u32> }
impl Uses {
    fn join(&mut self, o: &Uses) {
        (self.own, self.has, self.all) = (self.own | o.own, self.has | o.has, self.all | o.all);
        self.down.extend(&o.down);
        self.beside.extend(&o.beside);
    }
}

/// Bir sayfanın kurallarından çıkarılanlar; sayfa değişmedikçe yeniden hesaplanmaz
#[derive(Default, Clone, Debug)]
pub struct Digest {
    uses: Arc<By<u32, Uses>>,
    /// `:has()` kullanılıyor
    has: bool,
    /// Kapsayıcının boyuna bağlı kural var
    asks: bool,
    /// SVG parçalarını boyayan kural var (`fill` ve `stroke` dışında)
    paints: bool,
}
impl Digest {
    fn of(s: &Sheet) -> Self {
        let mut uses: By<u32, Uses> = By::default();
        let live = || s.rules.iter().filter(|r| !r.never);
        for r in live() {
            let key = r.key;
            r.sel.uses(&mut |h, r| {
                let u = uses.entry(h).or_default();
                match r {
                    Reach::Own => u.own = true,
                    Reach::Has => u.has = true,
                    Reach::All => u.all = true,
                    Reach::Down => if !u.down.contains(&key) { u.down.push(key) },
                    Reach::Beside => if !u.beside.contains(&key) { u.beside.push(key) },
                }
            });
        }
        let has = uses.values().any(|u| u.has);
        let paints = live().any(|r| r.decls.iter().any(|d| PAINTS[..12].contains(&&*d.0)));
        let asks = live().any(|r| r.asks.is_some() || r.decls.iter().any(|d| cq(&d.1)));
        Self { uses: uses.into(), has, asks, paints }
    }
}

/// Bir belgenin ya da gölge ağacının kuralları, hızlı aranacak biçimde
#[derive(Default)]
pub struct Set {
    /// (köken: 0 tarayıcı, 1 site; sıra; kural; katmanının gücü). Geçerlilik sırasıyla dizilidir: sonraki öncekini yener
    rules: Vec<(u8, u32, Arc<Rule>, u32)>,
    /// Kuralın anahtarı (kimlik, sınıf, etiket ya da öznitelik) → kurallar
    by: By<u32, Vec<u32>>,
    any: Vec<u32>,
    slotted: Vec<u32>,
    part: Vec<u32>,
    /// Sayfaların adları kullanışları
    uses: Vec<Arc<By<u32, Uses>>>,
    has: bool,
    asks: bool,
    /// @property kuralları: içtekilere geçer mi, ilk değeri
    props: HashMap<Arc<str>, (bool, Option<Arc<str>>)>,
    paints: bool,
    /// @keyframes, adlarıyla
    frames: HashMap<Arc<str>, Arc<crate::hareket::Frames>>,
}
/// Satır içi SVG'nin parçalarına sayfanın kurallarından geçen özellikler
pub const PAINTS: [&str; 15] = ["stroke-width", "stroke-linecap", "stroke-linejoin", "stroke-dasharray", "stroke-dashoffset", "stroke-miterlimit", "stroke-opacity", "fill-opacity", "fill-rule", "clip-rule", "stop-color", "stop-opacity", "opacity", "display", "visibility"];
type Hit<'a> = &'a (u8, u32, Arc<Rule>, u32);
/// Kuralların katmanları (@layer): sonra adı geçen güçlüdür, içteki katman dıştakinin kendi kurallarından zayıftır
struct Layers { at: HashMap<String, usize>, kids: Vec<Vec<usize>> }
impl Layers {
    fn add(&mut self, name: &str) -> usize {
        if name.is_empty() { return 0 }
        if let Some(i) = self.at.get(name) { return *i }
        let up = self.add(name.rsplit_once('.').map_or("", |n| n.0));
        let i = self.kids.len();
        self.kids.push(vec![]);
        self.kids[up].push(i);
        self.at.insert(name.into(), i);
        i
    }
    /// Her katmanın gücü; en dış katman (0) hepsinden güçlüdür
    fn force(&self) -> Vec<u32> {
        let (mut f, mut next, mut todo) = (vec![FREE; self.kids.len()], 0, vec![(0, 0)]);
        while let Some((i, k)) = todo.pop() {
            match self.kids[i].get(k) {
                Some(x) => todo.extend([(i, k + 1), (*x, 0)]),
                None if i > 0 => { f[i] = next; next += 1 }
                None => {}
            }
        }
        f
    }
}
/// Belgenin kuralları değişti: eskilerin yeni yerleri (`GONE`: kalktı), yeni gelenler ve eski takım
pub struct Shift { to: Vec<u32>, new: Vec<u32>, old: Arc<Set> }
const GONE: u32 = u32::MAX;
/// Sayfa: kökeni (0 tarayıcı, 1 site), kuralları, içine aktarıldığı katman, kendisinden önce adı geçmiş katmanlar
pub type Part<'a> = (u8, &'a Sheet, &'a str, &'a [String]);
impl Set {
    pub fn new(sheets: &[Part]) -> Self {
        let mut c = Self::default();
        let mut l = Layers { at: HashMap::new(), kids: vec![vec![]] };
        let own: Vec<(usize, Vec<usize>)> = sheets.iter().map(|(_, s, lay, before)| {
            for b in *before { l.add(b); }
            (l.add(lay), s.layers.iter().map(|n| l.add(&crate::css::sublayer(lay, n))).collect())
        }).collect();
        let force = l.force();
        for ((origin, s, ..), (top, own)) in sheets.iter().zip(own) {
            for r in s.rules.iter().filter(|r| !r.never) {
                c.rules.push((*origin, c.rules.len() as u32, r.clone(), force[own.get(r.layer as usize).copied().unwrap_or(top)]));
            }
        }
        c.props = sheets.iter().flat_map(|p| p.1.props.iter()).map(|p| (p.0.clone(), (p.1, p.2.clone()))).collect();
        c.frames = sheets.iter().flat_map(|p| p.1.frames.iter().cloned()).collect();
        c.rules.sort_by_key(|r| (r.0, r.3, r.2.sel.spec, r.1));
        for (i, (_, _, r, _)) in c.rules.iter().enumerate() {
            let (i, k) = (i as u32, &r.sel.parts[0].0);
            if !k.slotted.is_empty() { c.slotted.push(i) } else if !k.part.is_empty() { c.part.push(i) } else if r.key == 0 { c.any.push(i) } else { c.by.entry(r.key).or_default().push(i) }
        }
        for (origin, s, ..) in sheets {
            let g = s.digest.get_or_init(|| Digest::of(s));
            c.uses.push(g.uses.clone());
            (c.has, c.asks, c.paints) = (c.has | g.has, c.asks | g.asks, c.paints | (g.paints && *origin > 0));
        }
        c
    }
    /// Eski takımdaki kuralların bu takımdaki yerleri ve bu takımda yeni olanlar. Yerini koruyan kuralların kendi aralarındaki
    /// sıra değişmez; sırası değişen kural hem gitmiş hem gelmiş sayılır. None: ayıklanamaz
    fn since(&self, old: &Set) -> Option<(Vec<u32>, Vec<u32>)> {
        if self.props != old.props { return None }
        let same = |a: Hit, b: Hit| a.0 == b.0 && a.3 == b.3 && (Arc::ptr_eq(&a.2, &b.2) || a.2 == b.2);
        let (mut to, mut kept, mut last) = (vec![GONE; old.rules.len()], vec![false; self.rules.len()], 0);
        // Baştaki ve sondaki ortak bölüm çoğunlukla hemen hepsidir
        let head = old.rules.iter().zip(&self.rules).take_while(|(a, b)| same(a, b)).count();
        let tail = old.rules[head..].iter().rev().zip(self.rules[head..].iter().rev()).take_while(|(a, b)| same(a, b)).count();
        let (oe, ne) = (old.rules.len() - tail, self.rules.len() - tail);
        for i in 0..head { (to[i], kept[i]) = (i as u32, true) }
        for i in 0..tail { (to[oe + i], kept[ne + i]) = ((ne + i) as u32, true) }
        let mut at: By<u32, Vec<usize>> = By::default();
        for i in (head..ne).rev() { at.entry(self.rules[i].2.key).or_default().push(i) }
        for i in head..oe {
            let Some(l) = at.get_mut(&old.rules[i].2.key) else { continue };
            while l.last().is_some_and(|x| *x < last) { l.pop(); }
            let Some(x) = l.iter().rev().take(64).copied().find(|x| same(&old.rules[i], &self.rules[*x])) else { continue };
            (to[i], kept[x], last) = (x as u32, true, x + 1);
        }
        let new: Vec<u32> = (head..ne).filter(|i| !kept[*i]).map(|i| i as u32).collect();
        let odd = |r: Hit| r.0 == 0 || r.2.sel.parts.iter().any(|(c, _)| !c.slotted.is_empty() || !c.part.is_empty());
        (!new.iter().any(|i| odd(&self.rules[*i as usize])) && !(head..oe).any(|i| to[i] == GONE && odd(&old.rules[i]))).then_some((to, new))
    }
    /// `!important` bildirimlerde katmanların sırası terstir; katman yoksa None
    fn urgent<'a>(m: &[Hit<'a>]) -> Option<Vec<Hit<'a>>> {
        m.iter().any(|r| r.3 != FREE && r.2.decls.iter().any(|d| d.2)).then(|| { let mut m = m.to_vec(); m.sort_by_key(|r| (r.0, std::cmp::Reverse(r.3))); m })
    }
    /// Öğeye uyan kuralların sıraları. `ua`: yalnızca tarayıcının kuralları; `up`: üstteki adlar
    fn matched(&self, d: &Dom, n: Id, ua: bool, up: &Sieve, marks: &Marks) -> Vec<u32> {
        let mut v: Vec<u32> = vec![];
        let c = Ctx { marks: Some(marks), ..Ctx::default() };
        let mut look = |l: &[u32]| for i in l {
            let r = &self.rules[*i as usize];
            if (!ua || r.0 == 0) && r.2.needs.iter().all(|h| *h == 0 || up.has(*h)) && r.2.sel.fits(d, n, c) { v.push(*i) }
        };
        look(&self.any);
        names(d, n, true, &mut |h| if let Some(l) = self.by.get(&h) { look(l) });
        v.sort_unstable();
        v.dedup();
        v
    }
}
/// Akıştan çıkan öğe blok gibi davranır
fn blockify(s: &mut Style) {
    s.flowy = matches!(s.display, Display::Inline | Display::InlineBlock | Display::InlineFlex | Display::InlineGrid);
    s.display = match s.display {
        Display::Inline | Display::InlineBlock | Display::Row | Display::RowGroup | Display::Cell | Display::Caption => Display::Block,
        Display::InlineFlex => Display::Flex,
        Display::InlineGrid => Display::Grid,
        x => x,
    };
    if matches!(s.pos, Pos::Absolute | Pos::Fixed) { s.float = 0 }
}

/// Kapsayıcının boyuyla ölçülen birim (`cqw`, `cqi` …) geçiyor mu?
/// Hesaplanmış değer `zoom` uygulanmamış gibi söylenir
pub fn unzoom(v: String, z: f32) -> String { if z == 1.0 || !v.contains("px") { v } else { swell(&v, 1.0 / z, 1.0) } }
/// `zoom`: değerdeki uzunlukları `z` ile, yazı boyuna bağlı olanları `em` ile çarpar
fn swell(v: &str, z: f32, em: f32) -> String {
    let (b, mut o, mut i) = (v.as_bytes(), String::with_capacity(v.len() + 8), 0);
    let mut quote = 0;
    while i < b.len() {
        let c = b[i];
        if quote != 0 { if c == quote { quote = 0 } } else if matches!(c, b'"' | b'\'') { quote = c } else if v[i..].starts_with("url(") { quote = b')' }
        let fresh = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || matches!(b[i - 1], b'_' | b'#' | b'.') || b[i - 1] >= 128 || b[i - 1] == b'-' && i > 1 && (b[i - 2].is_ascii_alphanumeric() || b[i - 2] == b'-'));
        if quote == 0 && fresh && (c.is_ascii_digit() || c == b'.') {
            let j = b[i..].iter().position(|c| !(c.is_ascii_digit() || *c == b'.')).map_or(b.len(), |k| i + k);
            let e = b[j..].iter().position(|c| !(c.is_ascii_alphabetic() || *c == b'%')).map_or(b.len(), |k| j + k);
            let k = match &v[j..e] { "px" | "rem" | "vw" | "vh" | "dvh" | "svh" | "lvh" | "dvw" | "svw" | "lvw" | "vi" | "vb" | "vmin" | "vmax" | "pt" | "pc" | "in" | "cm" | "mm" => z, "em" | "%" => em, _ => 1.0 };
            match v[i..j].parse::<f32>() { Ok(n) if k != 1.0 => { o += &((n * k * 1000.0).round() / 1000.0).to_string(); o += &v[j..e] } _ => o += &v[i..e] }
            i = e;
            continue;
        }
        let n = v[i..].chars().next().map_or(1, char::len_utf8);
        o += &v[i..i + n];
        i += n;
    }
    o
}
fn cq(v: &str) -> bool { v.contains("cq") && v.as_bytes().windows(3).any(|w| (w[0].is_ascii_digit() || w[0] == b'.') && &w[1..] == b"cq") }
impl Style {
    /// Kapsayıcı sorgusu: adı uyan en yakın kapsayıcı koşulu sağlıyor mu?
    fn meets(&self, name: &str, q: &str) -> bool {
        // style(--ad: değer): bakılan, üst öğenin değişkenidir. Yerine her boyda doğru ya da yanlış olan bir koşul konur
        let styled;
        let q = if let Some(mut i) = q.find("style(") {
            let mut t = q.to_string();
            loop {
                let mut d = 0;
                let Some(e) = t[i..].char_indices().find(|(_, c)| { d += match c { '(' => 1, ')' => -1, _ => 0 }; *c == ')' && d == 0 }).map(|x| i + x.0) else { return false };
                let f = t[i + 6..e].trim();
                let (k, v) = f.split_once(':').map_or((f, None), |(k, v)| (k.trim(), Some(v.trim())));
                let now = self.vars.get(k).map(|x| x.trim());
                let same = |v: &str| { let v = vars(v, &self.vars); match (v, now) { (Some(v), Some(n)) => v.trim() == n, (None, None) => true, _ => false } };
                let ok = k.starts_with("--") && match v { None => now.is_some(), Some("initial") => now.is_none(), Some(v) => same(v) };
                t.replace_range(i..=e, if ok { "(min-width:0px)" } else { "(min-width:9999999px)" });
                match t.find("style(") { Some(x) => i = x, None => break }
            }
            if t.matches("width").count() == q.matches("style(").count() && !t.contains("height") { return crate::css::media(&t, crate::css::Media { w: 1.0, h: 1.0, dark: false }) }
            styled = t;
            styled.as_str()
        } else { q };
        let tall = q.contains("height") || q.contains("aspect") || q.contains("orientation");
        let mut c = self.inside.as_ref();
        while let Some(x) = c {
            if x.kind > tall as u8 && (name.is_empty() || x.names.as_ref().is_some_and(|n| n.split_whitespace().any(|n| n == name))) {
                return q.is_empty() || x.size.is_some_and(|(w, h)| crate::css::media(q, crate::css::Media { w, h, dark: false }));
            }
            c = x.up.as_ref();
        }
        false
    }
    /// Boylarından biri `ch` ile mi yazılmış?
    pub fn zero(&self) -> bool { [&self.w, &self.h, &self.minw, &self.minh, &self.maxw, &self.maxh, &self.basis].into_iter().chain(&self.p).chain(&self.m).chain(&self.inset).any(Len::zero) }
    /// `12cqw` gibi uzunlukları piksele çevirir; kapsayıcı yoksa pencereye göredir
    fn in_box(&self, v: &str, e: Env) -> String {
        let find = |k: u8| { let mut c = self.inside.as_ref(); while let Some(x) = c { if x.kind >= k { return x.size } c = x.up.as_ref() } None };
        let (w, h) = (find(1).map_or(e.vw, |z| z.0), find(2).map_or(e.vh, |z| z.1));
        let b = v.as_bytes();
        let (mut o, mut i) = (String::with_capacity(v.len()), 0);
        while let Some(j) = v[i..].find("cq").map(|j| i + j) {
            let from = b[i..j].iter().rposition(|c| !(c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+'))).map_or(i, |k| i + k + 1);
            let r = &v[j + 2..];
            let (len, base) = if r.starts_with("min") { (5, w.min(h)) } else if r.starts_with("max") { (5, w.max(h)) } else { match r.bytes().next() { Some(b'w' | b'i') => (3, w), Some(b'h' | b'b') => (3, h), _ => (2, 0.0) } };
            match v[from..j].parse::<f32>() { Ok(n) if len > 2 => { o += &v[i..from]; o += &format!("{}px", n * base / 100.0) } _ => o += &v[i..j + len] }
            i = j + len;
        }
        o + &v[i..]
    }
}

impl Cascade {
    /// Kuralların bir bölümü kapsayıcının boyuna bağlı mı?
    pub fn paints(&self) -> bool { self.sets.iter().any(|s| s.paints) }
    pub fn asks(&self) -> bool { self.sets.iter().any(|s| s.asks) }
    pub fn new(base: Arc<Set>, shades: HashMap<Id, Arc<Set>>, env: Env) -> Self {
        let mut sets = vec![base];
        let shades = shades.into_iter().map(|(n, s)| { let i = sets.iter().position(|x| Arc::ptr_eq(x, &s)).unwrap_or_else(|| { sets.push(s); sets.len() - 1 }); (n, i as u32) }).collect();
        Self { sets, shades, env, boxes: HashMap::new(), dark: false, quirks: false, scripts: false, marks: Marks::default(), chain: Default::default() }
    }
    /// Biçim sayfaları yeniden dizildi. None: hiçbir biçim saklanamaz; yoksa kuralları değişen gölge kökleri ve belgenin
    /// kurallarındaki değişiklik. Saklanan biçimler kurallarını takımın sırasıyla andığı için eski takımlar yerinde kalır
    pub fn reset(&mut self, base: Arc<Set>, shades: HashMap<Id, Arc<Set>>) -> Option<(Vec<Id>, Option<Shift>)> {
        let shift = if Arc::ptr_eq(&self.sets[0], &base) { Some(None) } else { base.since(&self.sets[0]).map(|(to, new)| Some(Shift { to, new, old: self.sets[0].clone() })) };
        if let Some(shift) = shift.filter(|_| self.sets.len() + shades.len() < 64 + shades.len() * 3) {
            let (mut l, mut next) = (vec![], HashMap::new());
            self.sets[0] = base;
            for (n, s) in &shades {
                let i = self.sets.iter().position(|x| Arc::ptr_eq(x, s)).unwrap_or_else(|| { self.sets.push(s.clone()); self.sets.len() - 1 }) as u32;
                if self.shades.get(n) != Some(&i) { l.push(*n) }
                next.insert(*n, i);
            }
            l.extend(self.shades.keys().filter(|n| !next.contains_key(n)));
            self.shades = next;
            return Some((l, shift))
        }
        *self = Self { boxes: std::mem::take(&mut self.boxes), dark: self.dark, scripts: self.scripts, quirks: self.quirks, ..Self::new(base, shades, self.env) };
        None
    }
    /// `n` öğesinin üstündeki adlar. Art arda sorulan öğeler çoğunlukla aynı yerdedir: zincirin ortak bölümü saklanır
    fn above(&self, d: &Dom, n: Id) -> Sieve {
        let mut c = self.chain.borrow_mut();
        if c.0 != d.ver { *c = (d.ver, vec![]) }
        let (mut l, mut x, mut at) = (vec![], d.nodes[n].parent, 0);
        while let Some(p) = x {
            if let Some(i) = c.1.iter().rposition(|q| q.0 == p) { at = i + 1; break }
            l.push(p);
            x = d.nodes[p].parent;
        }
        c.1.truncate(at);
        for p in l.into_iter().rev() {
            let mut s = c.1.last().map_or(Sieve::default(), |q| q.1.clone());
            names(d, p, false, &mut |h| s.add(h));
            c.1.push((p, s));
        }
        c.1.last().map_or(Sieve::default(), |q| q.1.clone())
    }

    /// Öğeye uyan kurallar, zayıftan güçlüye. Gölge ağacına yalnızca kendi kuralları işler; dışarıdaki kural,
    /// ev sahibinde ve `::part` öğelerinde içeridekini yener.
    fn matched(&self, d: &Dom, n: Id) -> Vec<At> {
        let up = self.above(d, n);
        let of = |s: u32, n: Id, ua: bool| self.sets[s as usize].matched(d, n, ua, &up, &self.marks).into_iter().map(move |i| (s, i));
        if d.shades.is_empty() { return of(0, n, false).collect() }
        let scope = d.scope(n);
        let mut m: Vec<At> = of(0, n, scope.is_some()).collect();
        let at = m.iter().position(|r| self.hit(*r).0 > 0).unwrap_or(m.len());
        let mut own = m.split_off(at);
        if let Some(s) = d.shades.get(&n) {
            if let Some(c) = self.shades.get(s) { m.extend(of(*c, *s, false)) }
        }
        let some = |m: &mut Vec<At>, s: u32, l: &[u32], f: &dyn Fn(&Rule) -> bool| m.extend(l.iter().filter(|i| f(&self.sets[s as usize].rules[**i as usize].2)).map(|i| (s, *i)));
        // Yuva da başka bir gölgenin yuvasına konmuş olabilir; en içtekinin kuralı en zayıfıdır
        let mut chain = vec![];
        let mut at = n;
        while let Some(sl) = d.slot_of(at).filter(|_| chain.len() < 32) { chain.push(sl); at = sl }
        for sl in chain.into_iter().rev() {
            if let Some(c) = d.scope(sl).and_then(|s| self.shades.get(&s)) { some(&mut m, *c, &self.sets[*c as usize].slotted, &|r| r.sel.slots(d, sl, n)) }
        }
        m.append(&mut own);
        if let Some(s) = scope {
            let names: Vec<&str> = d.attr(n, "part").map_or(vec![], |p| p.split_ascii_whitespace().collect());
            if let Some(c) = self.shades.get(&s) {
                m.extend(of(*c, n, false));
                // `:host::part(…)`: bileşenin kendi parçalarına yazdığı kural
                if !names.is_empty() { some(&mut m, *c, &self.sets[*c as usize].part, &|r| r.sel.parts_of(d, s, &names)) }
            }
            // Ev sahibi parçayı `exportparts` ile kendi dışına da açabilir ("a, b: dıştaki-ad")
            let (mut names, mut s, mut deep) = (names, s, 0);
            while let Some(h) = d.nodes[s].parent.filter(|_| !names.is_empty() && deep < 32) {
                let o = d.scope(h);
                let c = match o { None => Some(&0), Some(o) => self.shades.get(&o) };
                if let Some(c) = c { some(&mut m, *c, &self.sets[*c as usize].part, &|r| r.sel.parts_of(d, h, &names)) }
                let (Some(o), Some(x)) = (o, d.attr(h, "exportparts")) else { break };
                names = x.split(',').filter_map(|p| { let (a, b) = p.split_once(':').unwrap_or((p, p)); names.contains(&a.trim()).then(|| b.trim()) }).collect();
                (s, deep) = (o, deep + 1);
            }
        }
        m
    }
    fn hit(&self, at: At) -> Hit<'_> { &self.sets[at.0 as usize].rules[at.1 as usize] }
    fn hits(&self, l: &[At]) -> Vec<Hit<'_>> { l.iter().map(|a| self.hit(*a)).collect() }
    /// Bu ad değişince kimlere bakılacak
    /// Kuralların arasında bu ada bakan var mı (`:hover`)
    pub fn knows(&self, what: &str) -> bool { let h = hash(b'[', what); self.sets.iter().flat_map(|s| &s.uses).any(|s| s.contains_key(&h)) }
    fn uses(&self, h: u32, to: &mut Uses) { self.sets.iter().flat_map(|s| &s.uses).filter_map(|s| s.get(&h)).for_each(|u| to.join(u)) }

    /// (öğenin stili, ::before, ::after)
    /// Sitenin bu öğeye verdiği bildirimler, geçerlilik sırasıyla (SVG parçaları ve imleç için)
    pub fn raw(&self, d: &Dom, n: Id) -> Vec<(Arc<str>, Arc<str>)> {
        let m = self.hits(&self.matched(d, n));
        let urgent = Set::urgent(&m);
        let all = |m: &[Hit], imp: bool| -> Vec<_> { m.iter().filter(|r| r.0 > 0 && r.2.asks.is_none() && r.2.sel.el == El::None).flat_map(|r| r.2.decls.iter()).filter(|x| x.2 == imp).map(|x| (x.0.clone(), x.1.clone())).collect() };
        let mut l = all(&m, false);
        l.extend(all(urgent.as_ref().unwrap_or(&m), true));
        l
    }
    /// Geliştirici günlüğü: siteden gelen, uyan kuralların bildirimleri
    pub fn told(&self, d: &Dom, n: Id) -> Vec<String> {
        self.hits(&self.matched(d, n)).iter().filter(|r| r.0 > 0 && r.2.sel.el == El::None).map(|r| r.2.decls.iter().map(|d| format!("{}:{}", d.0, d.1)).collect::<Vec<_>>().join(";")).collect()
    }
    fn view(&self) -> crate::css::Media { crate::css::Media { w: self.env.vw, h: self.env.vh, dark: self.dark } }
    pub fn style(&self, d: &Dom, n: Id, parent: &Style) -> (Style, Option<Style>, Option<Style>) {
        self.work(d, n, parent, &self.hits(&self.matched(d, n)), &hints(d, n, self.view()), &d.attr(n, "style").map(declarations).unwrap_or_default())
    }
    /// Uyan kurallardan öğenin ve `::before`, `::after` parçalarının biçimi
    fn work(&self, d: &Dom, n: Id, parent: &Style, m: &[Hit], hints: &[Decl], inline: &[Decl]) -> (Style, Option<Style>, Option<Style>) {
        let mut s = parent.child();
        s.link |= d.tag(n) == "a" && d.attr(n, "href").is_some();
        if self.quirks && d.tag(n) == "table" { let r = Style::root(); (s.size, s.fixed, s.weight, s.italic, s.lh, s.white, s.align, s.side) = (r.size, false, r.weight, r.italic, r.lh, r.white, r.align, r.side) }
        self.apply(&mut s, parent, m, El::None, hints, inline);
        // Tarayıcıların eski kuralı: boyu yazılmamış `monospace` yazı 16 değil 13 pikseldir
        let mono = |s: &Style| s.family.trim().eq_ignore_ascii_case("monospace");
        if !s.fixed && !Arc::ptr_eq(&s.family, &parent.family) { match (mono(parent), mono(&s)) { (false, true) => s.size *= 0.8125, (true, false) => s.size /= 0.8125, _ => {} } }
        if self.scripts && d.tag(n) == "noscript" { s.display = Display::None }
        // Üst katmandaki öğe akışta yer tutmaz
        if let Some((_, modal)) = d.tops.iter().find(|t| t.0 == n) {
            if !matches!(s.pos, Pos::Absolute | Pos::Fixed) { s.pos = Pos::Absolute; blockify(&mut s) }
            if *modal { (s.inert, s.ghost) = (false, false) }
        }
        if s.inert || d.attr(n, "inert").is_some() { (s.inert, s.ghost) = (true, true) }
        let pseudo = |el: El| {
            m.iter().any(|r| r.2.sel.el == el).then(|| {
                let mut p = s.child();
                self.apply(&mut p, &s, m, el, &[], &[]);
                p
            }).filter(|p| p.content_str.is_some() && p.display != Display::None)
        };
        let (b, a) = (pseudo(El::Before), pseudo(El::After));
        (s, b, a)
    }
    /// Öğenin bütün biçimleri; çizilecek olanlara üstün çizgisi ve saydamlığı işlenmiştir
    fn finish(&self, d: &Dom, n: Id, up: &Arc<Style>, (mut own, b, a): Raw) -> Look {
        if own.cont.0 > 0 { own.inside = Some(Cont { up: own.inside.take(), names: own.cont.1.clone(), kind: own.cont.0, size: self.boxes.get(&n).copied() }.into()) }
        let own = Arc::new(own);
        let free = d.tops.iter().any(|t| t.0 == n);
        let s = if up.deco != 0 || (up.opacity < 1.0 || up.sieve.is_some()) && !free { let mut t = (*own).clone(); t.drawn(up, free); if t == *own { own.clone() } else { t.into() } } else { own.clone() };
        let part = |p: Option<Style>| p.map(|mut p| { p.drawn(&s, false); Arc::new(p) });
        Look { before: part(b), after: part(a), up: up.clone(), own, s }
    }

    pub fn frames(&self, name: &str) -> Option<Arc<crate::hareket::Frames>> { self.sets.iter().find_map(|s| s.frames.get(name).cloned()) }
    /// Tek bildirimi biçime işler (`@keyframes` içinden)
    pub fn put(&self, s: &mut Style, up: &Style, k: &str, v: &str) {
        if k.starts_with("--") { return }
        if v.contains("var(") { let v = vars(v, &s.vars); if let Some(v) = v { self.set(s, up, k, v.trim()) } } else { self.set(s, up, k, v) }
    }
    /// Üst katmandaki öğenin arkasındaki örtü (`::backdrop`)
    pub fn backdrop(&self, d: &Dom, n: Id, s: &Style) -> Option<Style> {
        let m = self.hits(&self.matched(d, n));
        let mut p = s.child();
        self.apply(&mut p, s, &m, El::Backdrop, &[], &[]);
        (p.display != Display::None).then_some(p)
    }

    /// `::placeholder` rengi
    pub fn hint(&self, d: &Dom, n: Id, s: &Style) -> Option<Rgba> {
        let m = self.hits(&self.matched(d, n));
        m.iter().any(|r| r.2.sel.el == El::Placeholder).then(|| { let mut p = s.child(); self.apply(&mut p, s, &m, El::Placeholder, &[], &[]); let c = p.color; Rgba(c.0, c.1, c.2, (c.3 as f32 * p.opacity) as u8) })
    }
    fn apply<'a>(&self, s: &mut Style, parent: &Style, m: &[Hit<'a>], el: El, hints: &'a [Decl], inline: &'a [Decl]) {
        let met: Vec<Hit<'a>>;
        let m = if m.iter().any(|r| r.2.asks.is_some()) { met = m.iter().copied().filter(|r| r.2.asks.as_ref().is_none_or(|q| q.iter().all(|q| parent.meets(&q.0, &q.1)))).collect(); &met[..] } else { m };
        let from = |m: &[Hit<'a>], ua: bool| m.iter().filter(|r| (r.0 == 0) == ua && r.2.sel.el == el).flat_map(|r| r.2.decls.iter()).collect::<Vec<&'a Decl>>();
        let list = |m: &[Hit<'a>]| -> Vec<&'a Decl> { from(m, true).into_iter().chain(hints).chain(from(m, false)).chain(inline).collect() };
        let all = list(m);
        let urgent = Set::urgent(m).map(|m| list(&m));
        let all = |imp: bool| if imp { urgent.as_ref().unwrap_or(&all) } else { &all };
        // Önce değişkenler: sırası ne olursa olsun bütün bildirimler onları görür
        let own = [false, true].into_iter().flat_map(|imp| all(imp).iter().filter(move |x| x.2 == imp && x.0.starts_with("--")).map(|x| (&x.0, &x.1)));
        s.vars = crate::css::settle(own, &parent.vars, &self.sets[0].props, &mut s.loose);
        let own = [false, true].into_iter().flat_map(|imp| all(imp).iter().filter(move |x| x.2 == imp && &*x.0 == "zoom")).last();
        if let Some((_, v, _)) = own {
            let v = vars(v, &s.vars).unwrap_or_default();
            let z = match v.trim().strip_suffix('%') { Some(v) => v.parse().ok().map(|v: f32| v / 100.0), None => crate::css::number(&v) };
            if let Some(z) = z.filter(|z| *z > 0.0 && *z != 1.0) { s.zoom = (parent.zoom * z).clamp(0.05, 20.0); s.size *= z; s.spacing *= z; s.gapw *= z; s.indent *= z; s.bspace *= z; if let LineH::Px(h) = &mut s.lh { *h *= z } }
        }
        let run = |s: &mut Style, only: Option<&str>, imp: bool, fixed: Option<f32>| {
            for (k, v, i) in all(imp) {
                if *i != imp || k.starts_with("--") || only.is_none() && &**k == "font-size" || only.is_some_and(|o| o != &**k && !(o == "font-size" && matches!(&**k, "font" | "direction"))) {
                    continue;
                }
                if v.contains("var(") {
                    // Değeri bulunamayan bildirim, önceki bildirimlere değil "unset"e döner
                    let v = vars(v, &s.vars);
                    self.set(s, parent, k, v.as_ref().map_or("unset", |v| v.trim()));
                } else {
                    self.set(s, parent, k, v);
                }
                // İkinci geçişte boy artık bellidir; "font" kısaltması onu bozamaz
                if let (None, Some(z)) = (only, fixed) {
                    s.size = z;
                }
            }
        };
        // em birimleri yazı boyuna, `margin-inline-start` gibi adlar yöne bağlı olduğundan ikisi en önce kesinleşir
        for imp in [false, true] {
            run(s, Some("font-size"), imp, None);
        }
        let size = s.size;
        for imp in [false, true] {
            run(s, None, imp, Some(size));
        }
        s.size = size;
        // Izgaranın ve esnek kutunun içindeki tablo parçası sıradan kutu olur (`tr` ızgara yapılmış tablolar)
        if s.float != 0 || matches!(s.pos, Pos::Absolute | Pos::Fixed) || parent.lays() && matches!(s.display, Display::Row | Display::RowGroup | Display::Cell | Display::Caption) { blockify(s) }
        if s.cut { s.ink = s.back.take().and_then(|b| b.grad().cloned()); s.bg = CLEAR }
        // Ortalanmış bölümdeki tablo ortalanır ama yazıları soldan başlar
        if s.display == Display::Table && s.mid != 0 { (s.mid, s.align) = (0, Align::Start) }
    }

    fn set(&self, s: &mut Style, parent: &Style, k: &str, v0: &str) {
        let low;
        let picked;
        // Sağdan sola yazıda satırın başı sağ kenardır
        let (side, pairs);
        let k = if s.rtl && k.contains("-inline-") { side = if k.contains("-start") { k.replace("-start", "-end") } else { k.replace("-end", "-start") }; side.as_str() }
            else if s.rtl && k.ends_with("-start-radius") { side = k.replace("-start-radius", "-end-radius"); side.as_str() } else if s.rtl && k.ends_with("-end-radius") { side = k.replace("-end-radius", "-start-radius"); side.as_str() } else { k };
        let v0 = if s.rtl && matches!(k, "margin-inline" | "padding-inline" | "inset-inline") && words(v0).len() == 2 { let w = words(v0); pairs = format!("{} {}", w[1], w[0]); pairs.as_str() } else { v0 };
        let v0 = if v0.contains("light-dark(") {
            // light-dark(açık, koyu): görünüme uyan değer yerine konur
            let mut t = v0.to_string();
            for _ in 0..8 {
                let Some(i) = t.find("light-dark(") else { break };
                let mut d = 0;
                let Some(e) = t[i..].char_indices().find(|(_, c)| { d += match c { '(' => 1, ')' => -1, _ => 0 }; *c == ')' && d == 0 }).map(|x| i + x.0) else { break };
                let p = commas(&t[i + 11..e]);
                let r = p.get(self.dark as usize).or(p.first()).unwrap_or(&"").to_string();
                t.replace_range(i..=e, &r);
            }
            picked = t;
            picked.as_str()
        } else { v0 };
        let old;
        let v0 = if self.quirks { match quirk(k, v0) { Some(v) => { old = v; old.as_str() } None => v0 } } else { v0 };
        let sized;
        let v0 = if cq(v0) { sized = s.in_box(v0, self.env); sized.as_str() } else { v0 };
        let grown;
        let v0 = if s.zoom != 1.0 && k != "content" && v0.bytes().any(|b| b.is_ascii_digit()) { grown = swell(v0, s.zoom, if k == "font-size" { s.zoom / parent.zoom } else { 1.0 }); grown.as_str() } else { v0 };
        let v = if v0.bytes().any(|b| b.is_ascii_uppercase()) && !v0.contains(['"', '\'', '(']) { low = v0.to_ascii_lowercase(); low.as_str() } else { v0 };
        let e = self.env;
        let em = s.size;
        // Küçültülmüş CSS'te bitişik yazılan "a b""c d"1fr parçalarını ayır
        let spaced;
        let (v0, v) = if k.starts_with("grid-template") && v0.contains('"') {
            let mut q = false;
            spaced = v0.chars().fold(String::new(), |mut o, c| { if c == '"' { if !q { o.push(' ') } o.push(c); if q { o.push(' ') } q = !q } else { o.push(c) } o });
            (spaced.trim(), spaced.trim())
        } else { (v0, v) };
        let px = |x: &str| len(x).and_then(|l| l.px(em, None, e));
        if matches!(v, "inherit" | "initial" | "unset" | "revert" | "revert-layer") {
            let r = Style::root();
            let inh = matches!(k, "color" | "font-size" | "font-family" | "font-weight" | "font-style" | "line-height" | "text-align" | "white-space" | "letter-spacing" | "word-spacing" | "accent-color" | "text-transform" | "list-style" | "list-style-type" | "visibility" | "pointer-events" | "font" | "text-indent" | "border-collapse" | "caption-side" | "direction" | "text-shadow");
            if v.starts_with("revert") {
                return;
            }
            let from = if v == "inherit" || (v == "unset" && inh) { parent } else { &r };
            s.tied |= v == "inherit" && !inh;
            macro_rules! cp { ($($n:literal => $($f:ident),+;)*) => { match k { $($n => { $(s.$f = from.$f.clone();)+ })* _ => {} } } }
            cp! {
                "color" => color; "font-size" => size, fixed; "font-family" => family; "font-weight" => weight; "font-style" => italic; "line-height" => lh; "text-align" => align, mid, side; "white-space" => white;
                "letter-spacing" => spacing; "word-spacing" => gapw; "accent-color" => accent; "text-transform" => upper; "list-style" => list; "list-style-type" => list; "visibility" => visible; "pointer-events" => ghost; "font" => size, fixed, family, weight, italic, lh; "font-variation-settings" => axes;
                "background" => bg, back; "background-color" => bg; "background-image" => back; "display" => display; "position" => pos; "width" => w; "height" => h; "min-width" => minw; "min-height" => minh;
                "max-width" => maxw; "max-height" => maxh; "margin" => m; "padding" => p; "border" => bs, bk, bw, bc; "border-radius" => radius; "border-color" => bc; "text-decoration" => deco; "float" => float; "overflow" => clip, over;
                "vertical-align" => valign; "opacity" => opacity; "box-shadow" => shadow; "text-shadow" => glow; "z-index" => z; "text-indent" => indent; "border-collapse" => collapse; "caption-side" => low; "direction" => rtl; "box-sizing" => border_box; "transform" => shift, stretch, turn, flip, tf; "transform-origin" => pin;
                "flex-wrap" => wrap; "flex-direction" => column, reverse; "justify-content" => justify; "align-items" => items; "align-content" => content; "align-self" => selfa; "gap" => gap; "flex-grow" => grow; "flex-shrink" => shrink; "flex-basis" => basis; "order" => order;
                "background-size" => back; "background-position" => back; "background-repeat" => back; "object-fit" => fit; "aspect-ratio" => aspect; "grid-template-columns" => cols; "grid-template-rows" => rows; "text-overflow" => ellipsis; "border-width" => bw; "border-style" => bs, bk;
            }
            let at = |p: &str, t: &str| k.strip_prefix(p).and_then(|x| x.strip_suffix(t)).and_then(|x| ["top", "right", "bottom", "left"].iter().position(|y| *y == x));
            if let Some(i) = at("margin-", "") { s.m[i] = from.m[i].clone() }
            if let Some(i) = at("padding-", "") { s.p[i] = from.p[i].clone() }
            if let Some(i) = at("", "") { s.inset[i] = from.inset[i].clone() }
            if let Some(i) = at("border-", "-width") { s.bw[i] = from.bw[i] }
            if let Some(i) = at("border-", "-color") { s.bc[i] = from.bc[i] }
            if k == "all" {
                let (d, vars, loose) = (s.display, s.vars.clone(), s.loose);
                *s = if v == "inherit" { Style { tied: true, ..parent.clone() } } else { parent.child() };
                if v.starts_with("revert") { s.display = d }
                (s.vars, s.loose) = (vars, loose);
            }
            return;
        }
        let side = |x: &str| ["top", "right", "bottom", "left"].iter().position(|y| *y == x);
        macro_rules! l { ($f:expr) => { if let Some(x) = len(v) { $f = x } } }
        match k {
            "color" => if v == "currentcolor" { s.color = parent.color } else if let Some(c) = color(v) { s.color = c },
            "font-size" => {
                let r = parent.size;
                let n = match v {
                    "xx-small" => 9.0, "x-small" => 10.0, "small" => 13.0, "medium" => 16.0, "large" => 18.0, "x-large" => 24.0, "xx-large" => 32.0, "xxx-large" => 48.0,
                    "smaller" => r / 1.2, "larger" => r * 1.2,
                    _ => match len(v).and_then(|l| l.px(r, Some(r), e)) { Some(x) => x, None => return },
                };
                s.fixed = match v { "smaller" | "larger" => parent.fixed, _ if v.ends_with('%') || v.ends_with("em") && !v.ends_with("rem") => parent.fixed, _ => v.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '+')) || v.contains('(') };
                s.size = n.clamp(0.0, 400.0);
            }
            "font-family" => s.family = if v0.contains('\\') { crate::css::unesc(v0).into() } else { v0.into() },
            "font-weight" => s.weight = match v { "normal" => 400, "bold" => 700, "bolder" => (parent.weight + 300).min(900), "lighter" => 300, n => match n.parse::<f32>() { Ok(n) => n.clamp(1.0, 1000.0) as u16, _ => return } },
            "font-style" => s.italic = v.starts_with("italic") || v.starts_with("oblique"),
            "font" => {
                let w = words(v0);
                let Some(i) = w.iter().position(|x| x.starts_with(|c: char| c.is_ascii_digit() || c == '.') && !x.chars().all(|c| c.is_ascii_digit()) || ["calc(", "clamp(", "min(", "max(", "round("].iter().any(|f| x.starts_with(f)) || matches!(*x, "xx-small" | "x-small" | "xx-large" | "small" | "medium" | "large" | "x-large" | "smaller" | "larger")) else { return };
                // `font: 12px inherit` geçersizdir
                if w.len() > 1 && w.iter().any(|x| matches!(*x, "inherit" | "initial" | "unset" | "revert")) { return }
                (s.weight, s.italic, s.lh, s.axes) = (400, false, LineH::Normal, None);
                for x in &w[..i] {
                    match *x { "italic" | "oblique" => s.italic = true, "bold" => s.weight = 700, "bolder" => s.weight = 700, n => if let Ok(n) = n.parse() { s.weight = n } }
                }
                // Ayraç içindeki bölme işareti satır boyunu başlatmaz
                let (a, b) = match crate::css::split(w[i], |c| c == '/')[..] { [a, b] => (a, b), _ if w[i].ends_with('/') => (w[i].trim_end_matches('/'), ""), _ => (w[i], "") };
                self.set(s, parent, "font-size", a);
                let mut j = i + 1;
                let mut lh = b.to_string();
                if lh.is_empty() && w.get(j) == Some(&"/") {
                    lh = w.get(j + 1).unwrap_or(&"").to_string();
                    j += 2;
                } else if lh.is_empty() && w[i].ends_with('/') {
                    lh = w.get(j).unwrap_or(&"").to_string();
                    j += 1;
                }
                if !lh.is_empty() {
                    self.set(s, parent, "line-height", &lh);
                }
                if j < w.len() {
                    self.set(s, parent, "font-family", &w[j..].join(" "));
                }
            }
            "line-height" => s.lh = match number(v) { Some(n) => LineH::Num(n.max(0.0)), _ if v == "normal" => LineH::Normal, _ => match len(v).and_then(|l| l.px(em, Some(em), e)) { Some(p) => LineH::Px(p.max(0.0)), None => return } },
            "text-align" => if v == "justify" { (s.align, s.mid) = (Align::Between, 0) } else if let Some(a) = align(v) { s.side = matches!(v, "left" | "right" | "-webkit-left" | "-webkit-right"); (s.align, s.mid) = (a, match v { "-webkit-center" => 1, "-webkit-right" => 2, _ => 0 }) },
            "text-wrap-style" => s.balance = v == "balance",
            "text-wrap" if matches!(v, "balance" | "pretty" | "stable" | "wrap" | "auto") => { s.balance = v == "balance"; if s.white == White::Nowrap { s.white = White::Normal } }
            "white-space" | "white-space-collapse" | "text-wrap" | "text-wrap-mode" => s.white = match v { "nowrap" => White::Nowrap, "pre" => White::Pre, "pre-wrap" | "break-spaces" | "preserve" => White::PreWrap, "pre-line" => White::PreLine, "normal" | "wrap" | "balance" | "pretty" | "collapse" => White::Normal, _ => return },
            "text-box" | "text-box-trim" | "text-box-edge" => {
                let l: Vec<&str> = v.split_ascii_whitespace().collect();
                if k != "text-box-edge" { s.trim = l.iter().find_map(|w| match *w { "none" | "normal" => Some(0), "trim-start" => Some(1), "trim-end" => Some(2), "trim-both" => Some(3), _ => None }).unwrap_or(if k == "text-box" { 3 } else { 0 }) }
                if k != "text-box-trim" { s.edge = (l.iter().find_map(|w| match *w { "cap" => Some(1), "ex" => Some(2), _ => None }).unwrap_or(0), l.contains(&"alphabetic") as u8) }
            }
            "overflow-wrap" | "word-wrap" | "word-break" => s.breaks = matches!(v, "break-word" | "anywhere" | "break-all"),
            "letter-spacing" => s.spacing = if v == "normal" { 0.0 } else { len(v).and_then(|l| l.px(em, Some(em), e)).unwrap_or(0.0) },
            // Eksen adı 0: harfler yazı boyuna göre seçilmesin
            "font-optical-sizing" => {
                let mut l = s.axes.as_deref().cloned().unwrap_or_default();
                l.retain(|x| x.0 != 0);
                if v == "none" { l.push((0, 0)) }
                s.axes = (!l.is_empty()).then(|| l.into());
            }
            "font-variation-settings" => s.axes = (v != "normal").then(|| commas(v0).iter().filter_map(|x| {
                let (k, n) = x.trim().rsplit_once([' ', '"', '\''])?;
                let k = k.trim().trim_matches(['"', '\'']).as_bytes();
                Some((u32::from_be_bytes(k.try_into().ok()?), (n.trim().parse::<f32>().ok()?.clamp(-100_000.0, 100_000.0) * 1000.0) as i32))
            }).take(16).collect::<Vec<_>>()).filter(|l| !l.is_empty()).map(Arc::new),
            "text-transform" => s.upper = match v { "uppercase" => 1, "lowercase" => 2, "capitalize" => 3, _ => 0 },
            "text-indent" => s.indent = len(v).and_then(|l| l.px(em, Some(0.0), e)).unwrap_or(0.0),
            "list-style-type" => s.list = v0.into(),
            "list-style-position" => s.list_inside = v == "inside",
            "list-style" => for w in words(v0) {
                match w { "inside" => s.list_inside = true, "outside" => s.list_inside = false, w if w.starts_with("url(") => {} w => s.list = w.into() }
            },
            "visibility" => s.visible = v == "visible",
            "pointer-events" => s.ghost = v == "none",
            "border-collapse" => s.collapse = v == "collapse",
            "direction" => s.rtl = match v { "rtl" => true, "ltr" => false, _ => return },
            "caption-side" => s.low = v == "bottom",
            "table-layout" => s.rigid = v == "fixed",
            "text-shadow" => {
                let l: Vec<Shadow> = commas(v).into_iter().filter_map(|x| {
                    let w = words(x);
                    let n: Vec<f32> = w.iter().filter_map(|x| px(x)).collect();
                    let c = w.iter().find_map(|x| color(x)).unwrap_or(s.color);
                    (n.len() >= 2).then(|| Shadow { x: n[0], y: n[1], blur: n.get(2).copied().unwrap_or(0.0).clamp(0.0, 60.0), spread: 0.0, color: c, inset: false, under: false })
                }).take(8).collect();
                s.glow = (!l.is_empty()).then(|| Arc::new(l));
            }
            "appearance" | "-webkit-appearance" | "-moz-appearance" => s.raw = v == "none",
            "break-inside" | "page-break-inside" | "-webkit-column-break-inside" => s.solid = v.starts_with("avoid"),
            "word-spacing" => s.gapw = px(v).unwrap_or(0.0),
            "accent-color" => s.accent = if v == "auto" { None } else { color(v).or(s.accent) },
            "container-type" => s.cont.0 = match v { "inline-size" => 1, "size" => 2, _ => 0 },
            "container-name" => s.cont.1 = (v != "none").then(|| v0.into()),
            "container" => { let (n, t) = v0.split_once('/').unwrap_or((v0, "")); self.set(s, parent, "container-name", n.trim()); self.set(s, parent, "container-type", t.trim()) }
            "border-spacing" => s.bspace = words(v).first().and_then(|x| px(x)).unwrap_or(0.0),
            "-webkit-line-clamp" | "line-clamp" => s.clamp = v.parse().unwrap_or(0),
            "display" => { s.boxy = matches!(v, "-webkit-box" | "-webkit-inline-box"); s.display = match v {
                "none" => Display::None, "block" | "flow" => Display::Block, "-webkit-box" => Display::FlowRoot, "-webkit-inline-box" => Display::InlineBlock, "inline" => Display::Inline, "inline-block" => Display::InlineBlock, "flex" | "-webkit-flex" | "block flex" => Display::Flex,
                "inline-flex" => Display::InlineFlex, "grid" => Display::Grid, "inline-grid" => Display::InlineGrid, "list-item" => Display::ListItem, "table" => Display::Table, "inline-table" => Display::InlineBlock,
                "table-row-group" | "table-header-group" | "table-footer-group" => Display::RowGroup, "table-row" => Display::Row, "table-cell" => Display::Cell, "table-caption" => Display::Caption, "contents" => Display::Contents, "flow-root" => Display::FlowRoot,
                "ruby" => Display::Inline, "table-column" | "table-column-group" => Display::None,
                _ => return,
            } }
            "position" => s.pos = match v { "static" => Pos::Static, "relative" => Pos::Relative, "absolute" => Pos::Absolute, "fixed" => Pos::Fixed, "sticky" | "-webkit-sticky" => Pos::Sticky, _ => return },
            "float" => s.float = match v { "left" => -1, "right" => 1, "inline-start" => if s.rtl { 1 } else { -1 }, "inline-end" => if s.rtl { -1 } else { 1 }, _ => 0 },
            "clear" => s.clear = match v { "left" => 1, "right" => 2, "both" => 3, _ => 0 },
            "width" | "inline-size" => l!(s.w),
            "height" | "block-size" => l!(s.h),
            "min-width" | "min-inline-size" => l!(s.minw),
            "min-height" | "min-block-size" => l!(s.minh),
            "max-width" | "max-inline-size" => l!(s.maxw),
            "max-height" | "max-block-size" => l!(s.maxh),
            "aspect-ratio" => s.aspect = { let p: Vec<f32> = v.split('/').filter_map(|x| x.trim().trim_start_matches("auto").trim().parse().ok()).collect(); match p[..] { [a, b] if a > 0.0 && b > 0.0 => Some(a / b), [a] if a > 0.0 => Some(a), _ => None } },
            "margin" => if let Some(x) = words(v).into_iter().map(len).collect::<Option<Vec<_>>>().and_then(four) { s.m = x },
            "padding" => if let Some(x) = words(v).into_iter().map(len).collect::<Option<Vec<_>>>().and_then(four) { s.p = x },
            "inset" => if let Some(x) = words(v).into_iter().map(len).collect::<Option<Vec<_>>>().and_then(four) { s.inset = x },
            "margin-inline" | "margin-block" | "padding-inline" | "padding-block" | "inset-inline" | "inset-block" => {
                let x: Vec<_> = words(v).into_iter().filter_map(len).collect();
                if let Some(a) = x.first() {
                    let b = x.get(1).unwrap_or(a).clone();
                    let t = if k.starts_with('m') { &mut s.m } else if k.starts_with('p') { &mut s.p } else { &mut s.inset };
                    let (i, j) = if k.ends_with("inline") { (3, 1) } else { (0, 2) };
                    (t[i], t[j]) = (a.clone(), b);
                }
            }
            "margin-inline-start" => l!(s.m[3]), "margin-inline-end" => l!(s.m[1]), "margin-block-start" => l!(s.m[0]), "margin-block-end" => l!(s.m[2]),
            "padding-inline-start" => l!(s.p[3]), "padding-inline-end" => l!(s.p[1]), "padding-block-start" => l!(s.p[0]), "padding-block-end" => l!(s.p[2]),
            "inset-inline-start" => l!(s.inset[3]), "inset-inline-end" => l!(s.inset[1]), "inset-block-start" => l!(s.inset[0]), "inset-block-end" => l!(s.inset[2]),
            "top" => l!(s.inset[0]), "right" => l!(s.inset[1]), "bottom" => l!(s.inset[2]), "left" => l!(s.inset[3]),
            "border" | "border-top" | "border-right" | "border-bottom" | "border-left" | "border-block" | "border-inline" | "border-inline-start" | "border-inline-end" | "border-block-start" | "border-block-end" => {
                let which: &[usize] = match k { "border" => &[0, 1, 2, 3], "border-top" | "border-block-start" => &[0], "border-right" | "border-inline-end" => &[1], "border-bottom" | "border-block-end" => &[2], "border-left" | "border-inline-start" => &[3], "border-block" => &[0, 2], _ => &[1, 3] };
                let (mut w, mut st, mut kd, mut c) = (3.0, false, 0, None);
                for x in words(v) {
                    if is_style(x) { (st, kd) = (true, line_kind(x)) } else if matches!(x, "none" | "hidden") { st = false } else if let Some(y) = color(x) { c = Some(y) } else if let Some(y) = px(x) { w = y }
                }
                for i in which {
                    (s.bw[*i], s.bs[*i], s.bk[*i], s.bc[*i]) = (w.max(0.0), st, kd, c);
                }
            }
            // Rengi yazılmamış ya da `auto` olan çizgi: tarayıcının odak çizgisi, onu biz çizmeyiz
            "outline" => {
                let (mut w, mut st, mut c) = (3.0, false, None);
                for x in words(v) { if is_style(x) { st = true } else if matches!(x, "none" | "hidden" | "auto") { st = false } else if let Some(y) = color(x) { c = Some(y) } else if let Some(y) = px(x) { w = y } }
                let gap = s.ring.map_or(0.0, |r| r.1);
                let dash = words(v).iter().any(|x| matches!(*x, "dashed" | "dotted"));
                s.ring = (st && w > 0.0).then_some((w, gap, c.unwrap_or(s.color), dash));
            }
            "outline-offset" => if let (Some(r), Some(x)) = (&mut s.ring, px(v)) { r.1 = x },
            "outline-color" => if let (Some(r), Some(x)) = (&mut s.ring, color(v)) { r.2 = x },
            "outline-width" => if let Some(x) = px(v) { if x <= 0.0 { s.ring = None } else if let Some(r) = &mut s.ring { r.0 = x } },
            "outline-style" => if is_style(v) { s.ring.get_or_insert((3.0, 0.0, s.color, false)).3 = matches!(v, "dashed" | "dotted"); } else { s.ring = None },
            "field-sizing" => s.snug = v == "content",
            "border-width" => if let Some(x) = words(v).into_iter().map(px).collect::<Option<Vec<_>>>().and_then(four) { s.bw = x },
            "border-style" => if let Some(x) = four(words(v).into_iter().map(is_style).collect()) { s.bs = x; s.bk = four(words(v).into_iter().map(line_kind).collect()).unwrap_or_default() },
            "border-color" => if let Some(x) = four(words(v).into_iter().map(color).collect()) { s.bc = x },
            "border-radius" => if let Some(x) = words(v.split('/').next().unwrap_or("")).into_iter().map(len).collect::<Option<Vec<_>>>().and_then(four) { s.radius = x },
            "border-start-start-radius" => l!(s.radius[0]), "border-start-end-radius" => l!(s.radius[1]), "border-end-end-radius" => l!(s.radius[2]), "border-end-start-radius" => l!(s.radius[3]),
            "border-top-left-radius" => l!(s.radius[0]), "border-top-right-radius" => l!(s.radius[1]), "border-bottom-right-radius" => l!(s.radius[2]), "border-bottom-left-radius" => l!(s.radius[3]),
            _ if k.starts_with("border-inline-") || k.starts_with("border-block-") => {
                let p: Vec<&str> = k.split('-').skip(1).collect();
                let on: &[usize] = match p[..] { ["inline", "start", _] => &[3], ["inline", "end", _] => &[1], ["block", "start", _] => &[0], ["block", "end", _] => &[2], ["inline", _] => &[3, 1], ["block", _] => &[0, 2], _ => return };
                let l = words(v);
                for (n, i) in on.iter().enumerate() {
                    let Some(v) = l.get(n).or(l.first()) else { return };
                    match p[p.len() - 1] { "width" => if let Some(x) = px(v) { s.bw[*i] = x.max(0.0) }, "style" => (s.bs[*i], s.bk[*i]) = (is_style(v), line_kind(v)), "color" => s.bc[*i] = color(v), _ => {} }
                }
            }
            _ if k.starts_with("border-") && k.matches('-').count() == 2 => {
                let mut p = k.split('-').skip(1);
                if let (Some(i), Some(w)) = (p.next().and_then(side), p.next()) {
                    match w { "width" => if let Some(x) = px(v) { s.bw[i] = x.max(0.0) }, "style" => (s.bs[i], s.bk[i]) = (is_style(v), line_kind(v)), "color" => s.bc[i] = color(v), _ => {} }
                }
            }
            _ if k.starts_with("margin-") => if let Some(i) = side(&k[7..]) { l!(s.m[i]) },
            _ if k.starts_with("padding-") => if let Some(i) = side(&k[8..]) { l!(s.p[i]) },
            "box-sizing" | "-moz-box-sizing" | "-webkit-box-sizing" => s.border_box = v == "border-box",
            "background-color" => if v == "currentcolor" { s.bg = s.color } else if let Some(c) = color(v) { s.bg = c },
            "background" | "background-image" => {
                let (full, lays) = (k == "background", commas(v0));
                let mut b = Back::default();
                if full { (s.bg, s.cut, s.inner) = (CLEAR, false, 0) }
                for lay in lays.iter().take(24) {
                    let (mut pic, mut pos, mut size, mut dim, mut reps) = (Pic::None, vec![], false, vec![], vec![]);
                    for w in parts(lay) {
                        let lw = w.to_ascii_lowercase();
                        if lw.starts_with("url(") || lw.contains("image-set(") {
                            let at = lw.find("url(").unwrap_or(0);
                            let u = if at > 0 { w[at..].split_inclusive(')').next().unwrap_or("") } else { w };
                            pic = Pic::Url(url_of(u).into());
                        } else if lw.contains("gradient(") {
                            let lw = if lw.contains("currentcolor") { let c = s.color; lw.replace("currentcolor", &format!("rgba({},{},{},{})", c.0, c.1, c.2, c.3 as f32 / 255.0)) } else { lw };
                            if let Some(g) = gradient(&lw) { pic = Pic::Grad(g.into()) }
                        } else if !full { continue }
                        else if lw == "/" { size = true }
                        else if matches!(lw.as_str(), "no-repeat" | "repeat" | "repeat-x" | "repeat-y" | "space" | "round") { reps.push(lw) }
                        else if size && dim.len() < 2 && (len(&lw).is_some() || matches!(lw.as_str(), "auto" | "cover" | "contain")) { dim.push(lw) }
                        else if lw == "text" { s.cut = true }
                        else if let Some(b) = ["border-box", "padding-box", "content-box"].iter().position(|x| *x == lw) { s.inner = b as u8 }
                        else if let Some(c) = color(&lw).or_else(|| (lw == "currentcolor").then_some(s.color)) { s.bg = c }
                        else if len(&lw).is_some() && lw != "none" && lw != "auto" || matches!(lw.as_str(), "center" | "top" | "left" | "right" | "bottom") { pos.push(lw) }
                    }
                    b.pics.push(pic);
                    if full {
                        b.at.push(place(&pos.iter().map(String::as_str).collect::<Vec<_>>()).unwrap_or((ZERO, ZERO)));
                        b.sizes.push(bg_size(&dim.iter().map(String::as_str).collect::<Vec<_>>()).unwrap_or(BgSize::Auto));
                        b.reps.push(repeat(&reps.iter().map(String::as_str).collect::<Vec<_>>()));
                    }
                }
                if !full { if let Some(o) = &s.back { (b.sizes, b.at, b.reps) = (o.sizes.clone(), o.at.clone(), o.reps.clone()) } }
                else if b.pics.iter().all(|p| *p == Pic::None) { s.back = None; return }
                s.back = Some(b.into());
            }
            "mask" | "mask-image" | "mask-size" | "mask-position" | "mask-repeat" | "-webkit-mask" | "-webkit-mask-image" | "-webkit-mask-size" | "-webkit-mask-position" | "-webkit-mask-repeat" => {
                // Zeminle aynı söz dizimi: geçici bir stile yazdırılıp oradan alınır
                let mut x = Style::root();
                (x.size, x.back) = (s.size, s.mask.take());
                let mut kept = x.back.as_ref().map(|b| (b.cuts.clone(), b.mixes.clone())).unwrap_or_default();
                let k = k.trim_start_matches("-webkit-").replace("mask", "background");
                self.set(&mut x, parent, &k, v0);
                if k == "background" {
                    let l: Vec<Vec<String>> = commas(v).into_iter().map(|l| parts(l).into_iter().map(|w| w.to_ascii_lowercase()).collect()).collect();
                    kept = (l.iter().map(|l| l.iter().rev().find_map(|w| mask_box(w)).unwrap_or(0)).collect(), l.iter().map(|l| l.iter().find_map(|w| mask_mix(w)).unwrap_or(0)).collect());
                }
                if let Some(b) = x.back.as_mut().filter(|_| kept.0.iter().chain(&kept.1).any(|v| *v > 0)) { let b = Arc::make_mut(b); (b.cuts, b.mixes) = kept }
                s.mask = x.back.filter(|b| !b.pics.is_empty() || !b.sizes.is_empty() || !b.at.is_empty() || !b.reps.is_empty());
                let on = s.mask.as_ref().is_some_and(|b| b.pics.iter().any(|p| *p != Pic::None));
                s.alone = s.alone & !512 | if on { 512 } else { 0 };
            }
            "mask-clip" | "-webkit-mask-clip" => { let l = commas(v).into_iter().map(|x| mask_box(x.trim()).unwrap_or(0)).collect(); Arc::make_mut(s.mask.get_or_insert_default()).cuts = l }
            "mask-composite" | "-webkit-mask-composite" => { let l = commas(v).into_iter().map(|x| mask_mix(x.trim()).unwrap_or(0)).collect(); Arc::make_mut(s.mask.get_or_insert_default()).mixes = l }
            "background-repeat" => { let l = commas(v).into_iter().map(|x| repeat(&words(x))).collect(); s.backs().reps = l }
            "background-size" => { let l: Vec<_> = commas(v).into_iter().filter_map(|x| bg_size(&words(x))).collect(); if !l.is_empty() { s.backs().sizes = l } }
            "background-position" => { let l: Vec<_> = commas(v).into_iter().filter_map(|x| place(&words(x))).collect(); if !l.is_empty() { s.backs().at = l } }
            "background-position-x" | "background-position-y" => {
                let l: Vec<_> = commas(v).into_iter().filter_map(|x| place(&if k.ends_with('x') { vec![x, "0"] } else { vec!["0", x] })).collect();
                let b = s.backs();
                let was = std::mem::take(&mut b.at);
                b.at = (0..l.len().max(was.len())).filter_map(|i| { let mut o = if was.is_empty() { (ZERO, ZERO) } else { was[i % was.len()].clone() }; let n = l.get(i % l.len().max(1))?; if k.ends_with('x') { o.0 = n.0.clone() } else { o.1 = n.1.clone() } Some(o) }).collect();
            }
            "box-shadow" => {
                let l: Vec<Shadow> = commas(v).into_iter().take(16).filter_map(|x| {
                    let w = words(x);
                    let n: Vec<f32> = w.iter().filter_map(|x| px(x)).collect();
                    let c = w.iter().find_map(|x| color(x)).unwrap_or(s.color);
                    let l = |i: usize| n.get(i).copied().unwrap_or(0.0);
                    (n.len() >= 2).then(|| Shadow { x: l(0), y: l(1), blur: l(2).clamp(0.0, 80.0), spread: l(3), color: c, inset: w.contains(&"inset"), under: false })
                }).collect();
                s.shadow = (!l.is_empty()).then(|| l.into());
            }
            "opacity" => s.opacity = v.strip_suffix('%').map_or_else(|| v.parse().ok(), |p| p.parse::<f32>().ok().map(|p| p / 100.0)).unwrap_or(1.0f32).clamp(0.0, 1.0),
            "overflow" | "overflow-x" | "overflow-y" if {
                let w = words(v);
                let to = |i: usize| w.get(i).or(w.first()).map_or(0, |x| match *x { "hidden" => 1, "clip" => 2, "scroll" => 3, "auto" | "overlay" => 4, _ => 0 });
                match k { "overflow" => s.over = [to(0), to(1)], "overflow-x" => s.over[0] = to(0), _ => s.over[1] = to(0) }
                false
            } => {}
            "overflow" | "overflow-x" | "overflow-y" if { s.scroll = s.over != [0, 0]; let w = words(v); let on = |i: usize| w.get(i).or(w.first()).is_some_and(|x| matches!(*x, "auto" | "scroll" | "overlay")); match k { "overflow" => s.roll = (on(0), on(1)), "overflow-x" => s.roll.0 = on(0), _ => s.roll.1 = on(0) } if k != "overflow-y" && v.split(' ').any(|x| matches!(x, "auto" | "scroll")) { s.soft = true } false } => {}
            "overflow" | "overflow-x" | "overflow-y" => s.clip = s.over.iter().any(|o| matches!(o, 1 | 2)),
            "scrollbar-width" => s.bare = v == "none",
            "clip" => {
                let r = func(v).filter(|f| f.0 == "rect").and_then(|f| { let w: Vec<_> = f.1.split([',', ' ']).filter(|x| !x.is_empty()).map(len).collect::<Option<_>>()?; <[Len; 4]>::try_from(w).ok() });
                match r {
                    Some(r) => (s.path, s.alone) = (Some(Arc::new(Path::Rect(r))), s.alone | 8),
                    None if matches!(s.path.as_deref(), Some(Path::Rect(_))) => (s.path, s.alone) = (None, s.alone & !8),
                    None => {}
                }
            }
            "z-index" => s.z = v.parse().ok().or_else(|| number(v).map(|n| n as i32)),
            "vertical-align" => s.valign = match v { "baseline" => VAlign::Base, "top" => VAlign::Top, "text-top" => VAlign::TextTop, "middle" => VAlign::Middle, "bottom" => VAlign::Bottom, "text-bottom" => VAlign::TextBottom, "sub" => VAlign::Sub, "super" => VAlign::Super, _ => match len(v) { Some(l) => VAlign::Shift(l), None => return } },
            "text-decoration" | "text-decoration-line" => {
                (s.deco, s.deco_color) = (0, None);
                if k == "text-decoration" { (s.deco_line.0, s.deco_line.1) = (0, -1.0) }
                for w in words(v) {
                    match w { "underline" => s.deco |= 1, "line-through" => s.deco |= 2, "overline" => s.deco |= 4, "from-font" | "auto" | "none" => {}, w => if let Some(t) = decor(w) { s.deco_line.0 = t } else if let Some(c) = color(w) { s.deco_color = Some(c) } else if let Some(t) = len(w).and_then(|l| l.px(em, Some(em), e)) { s.deco_line.1 = t.max(0.0) } }
                }
            }
            "text-decoration-color" => s.deco_color = color(v),
            "text-decoration-style" => s.deco_line.0 = decor(v).unwrap_or(0),
            "text-decoration-thickness" => s.deco_line.1 = len(v).and_then(|l| l.px(em, Some(em), e)).unwrap_or(-1.0),
            "text-underline-offset" => s.deco_line.2 = len(v).and_then(|l| l.px(em, Some(em), e)).unwrap_or(-1.0),
            "text-overflow" => s.ellipsis = v == "ellipsis",
            k if k.starts_with("transition") || k.starts_with("animation") => { let mut m = s.motion.take().map_or_else(Motion::default, |m| (*m).clone()); m.set(k, v0); s.motion = (m != Motion::default()).then(|| m.into()) }
            "translate" => { let w: Vec<_> = words(v).into_iter().filter_map(len).collect(); let to = w.first().map_or((ZERO, ZERO), |a| (a.clone(), w.get(1).cloned().unwrap_or(ZERO))); s.bend(|t| t.go = to) }
            "rotate" => { let w = words(v); let a = w.last().and_then(|a| angle(a)).unwrap_or(0.0); if w.len() < 2 || w[0] == "z" { s.bend(|t| t.rot = a) } }
            "scale" => { let w: Vec<f32> = words(v).into_iter().filter_map(ratio).collect(); let z = w.first().map_or((1.0, 1.0), |a| (*a, w.get(1).copied().unwrap_or(*a))); s.bend(|t| t.sc = z) }
            "transform" => {
                let (mut x, mut y, mut m, mut flip) = (vec![], vec![], ONE, false);
                let mut any = false;
                for f in words(v0) {
                    let Some((n, a)) = func(f) else { continue };
                    let a = commas(a);
                    let l: Vec<_> = a.iter().filter_map(|a| len(a)).collect();
                    let v: Vec<f32> = a.iter().filter_map(|a| ratio(a)).collect();
                    let g = |i: usize| l.get(i).cloned().unwrap_or(ZERO);
                    // Kaydırma, kendinden önce yazılmış döndürme ve büyütmenin yönünde olur
                    let mut mv = |a: Len, b: Len, m: &[f32; 4]| for (l, p, q) in [(&mut x, m[0], m[2]), (&mut y, m[1], m[3])] { for (a, z) in [(&a, p), (&b, q)] { if *a != ZERO && z != 0.0 { l.push(if z == 1.0 { a.clone() } else { Len::Mul(z, a.clone().into()) }) } } };
                    let one = v.first().copied().unwrap_or(1.0);
                    let turn = |i: usize| a.get(i).and_then(|a| angle(a)).unwrap_or(0.0).to_radians();
                    any = true;
                    match n.to_ascii_lowercase().as_str() {
                        "translate" | "translate3d" => mv(g(0), g(1), &m),
                        "translatex" => mv(g(0), ZERO, &m),
                        "translatey" => mv(ZERO, g(0), &m),
                        "scale" | "scale3d" => m = onto(&m, &[one, 0.0, 0.0, v.get(1).copied().unwrap_or(one)]),
                        "scalex" => m = onto(&m, &[one, 0.0, 0.0, 1.0]),
                        "scaley" => m = onto(&m, &[1.0, 0.0, 0.0, one]),
                        "rotate" | "rotatez" => m = onto(&m, &spin(turn(0))),
                        "rotate3d" if v.len() >= 3 && v[0] == 0.0 && v[1] == 0.0 => m = onto(&m, &spin(turn(3) * v[2].signum())),
                        // Sayfadan öne ya da arkaya dönen öğe yandan görünür: daralır, yarım dönünce arkası gelir
                        "rotatey" => { let c = turn(0).cos(); flip ^= c < 0.0; m = onto(&m, &[near(c), 0.0, 0.0, 1.0]) }
                        "rotatex" => { let c = turn(0).cos(); flip ^= c < 0.0; m = onto(&m, &[1.0, 0.0, 0.0, near(c)]) }
                        "skew" => m = onto(&m, &[1.0, turn(1).tan(), turn(0).tan(), 1.0]),
                        "skewx" => m = onto(&m, &[1.0, 0.0, turn(0).tan(), 1.0]),
                        "skewy" => m = onto(&m, &[1.0, turn(0).tan(), 0.0, 1.0]),
                        "matrix" | "matrix3d" if v.len() == 6 || v.len() == 16 => {
                            let (n, e, f) = if v.len() == 6 { ([v[0], v[1], v[2], v[3]], v[4], v[5]) } else { flip ^= v[10] < 0.0; ([v[0], v[1], v[4], v[5]], v[12], v[13]) };
                            mv(Len::Px(e), Len::Px(f), &m);
                            m = onto(&m, &n);
                        }
                        _ => any = !matches!(n, "none"),
                    }
                }
                if !any || !m.iter().all(|v| v.is_finite()) { return s.bend(|t| t.main = None) }
                let sum = |mut l: Vec<Len>| match l.len() { 0 => ZERO, 1 => l.remove(0), _ => Len::Sum(l.into()) };
                s.bend(|t| t.main = Some((sum(x), sum(y), m, flip)));
            }
            "backface-visibility" | "-webkit-backface-visibility" => s.thin = v == "hidden",
            "transform-origin" => {
                let w = words(v);
                let side = |w: &str| match w { "left" | "top" => Some(ZERO), "center" => Some(Len::Pct(50.0)), "right" | "bottom" => Some(Len::Pct(100.0)), w => len(w) };
                let (mut a, mut b) = (w.first().copied().unwrap_or("center"), w.get(1).copied().unwrap_or("center"));
                if matches!(a, "top" | "bottom") || matches!(b, "left" | "right") { (a, b) = (b, a) }
                if let (Some(a), Some(b)) = (side(a), side(b)) { s.pin = (a, b) }
            }
            "flex-direction" => (s.column, s.reverse) = (v.starts_with("column"), v.ends_with("reverse")),
            "flex-wrap" => (s.wrap, s.turned) = (v.starts_with("wrap"), v == "wrap-reverse"),
            "flex-flow" => { (s.wrap, s.turned) = (Default::default(), Default::default()); self.set(s, parent, "flex-direction", "row"); for w in words(v) { self.set(s, parent, if w.contains("wrap") { "flex-wrap" } else { "flex-direction" }, w) } }
            "flex" => {
                if v == "none" { (s.grow, s.shrink, s.basis) = (0.0, 0.0, Len::Auto); return }
                if v == "auto" { (s.grow, s.shrink, s.basis) = (1.0, 1.0, Len::Auto); return }
                let (mut n, mut b) = (vec![], None);
                for w in words(v) {
                    match w.parse::<f32>() { Ok(x) if n.len() < 2 => n.push(x), _ => b = len(w).or(if w == "content" { Some(Len::Auto) } else { None }) }
                }
                (s.grow, s.shrink, s.basis) = (n.first().copied().unwrap_or(1.0).max(0.0), n.get(1).copied().unwrap_or(1.0).max(0.0), b.unwrap_or(Len::Pct(0.0)));
            }
            "flex-grow" => s.grow = v.parse::<f32>().unwrap_or(0.0).max(0.0),
            "flex-shrink" => s.shrink = v.parse::<f32>().unwrap_or(1.0).max(0.0),
            "flex-basis" => l!(s.basis),
            "order" => s.order = v.parse().unwrap_or(0),
            "justify-content" => if let Some(a) = align(v) { s.justify = a },
            "align-items" => if let Some(a) = align(v) { s.items = if a == Align::Auto { Align::Stretch } else { a } },
            "align-content" => if let Some(a) = align(v) { s.content = if a == Align::Auto { Align::Stretch } else { a } },
            "align-self" => if let Some(a) = align(v) { s.selfa = a },
            "justify-items" => if let Some(a) = align(v) { s.justify_items = if a == Align::Auto { Align::Stretch } else { a } },
            "justify-self" => if let Some(a) = align(v) { s.justify_self = a },
            "place-items" => { let w = words(v); if let Some(a) = w.first().and_then(|x| align(x)) { s.items = a; s.justify_items = w.get(1).and_then(|x| align(x)).unwrap_or(a) } }
            "place-self" => { let w = words(v); if let Some(a) = w.first().and_then(|x| align(x)) { s.selfa = a; s.justify_self = w.get(1).and_then(|x| align(x)).unwrap_or(a) } }
            "place-content" => { let w = words(v); if let Some(a) = w.first().and_then(|x| align(x)) { s.content = a; s.justify = w.get(1).and_then(|x| align(x)).unwrap_or(a) } }
            "gap" | "grid-gap" => { let w: Vec<_> = words(v).into_iter().filter_map(len).collect(); if let Some(a) = w.first() { s.gap = (a.clone(), w.get(1).unwrap_or(a).clone()) } }
            "row-gap" | "grid-row-gap" => l!(s.gap.0),
            "column-gap" | "grid-column-gap" => l!(s.gap.1),
            "grid-template-columns" => if let Some(t) = tracks(v) { s.cols = Arc::new(t) },
            "grid-template-rows" => if let Some(t) = tracks(v) { s.rows = Arc::new(t) },
            "grid-auto-rows" => s.auto_rows = words(v).first().and_then(|x| track(x)),
            "grid-auto-columns" => s.auto_cols = words(v).first().and_then(|x| track(x)),
            "grid-auto-flow" => (s.flow_col, s.dense) = (v.contains("column"), v.contains("dense")),
            "grid-template-areas" => s.areas = areas(v0),
            "grid-template" => {
                if let Some(a) = areas(v0) {
                    s.areas = Some(a);
                    // "a b" 40px "c d" 1fr / 1fr 2fr
                    let (rows, cols) = split(v0, |c| c == '/').split_first().map(|(a, b)| (a.to_string(), b.join(""))).unwrap_or_default();
                    let mut t = vec![];
                    for w in words(&rows) {
                        if w.starts_with(['"', '\'']) { t.push(Track::Len(Len::Auto)) } else if let (Some(x), Some(l)) = (track(w), t.last_mut()) { *l = x }
                    }
                    s.rows = Arc::new(Tracks { list: t, ..Default::default() });
                    if let Some(t) = tracks(&cols) { s.cols = Arc::new(t) }
                } else if let [r, c] = split(v, |c| c == '/')[..] {
                    if let (Some(r), Some(c)) = (tracks(r), tracks(c)) { (s.rows, s.cols) = (Arc::new(r), Arc::new(c)) }
                }
            }
            "grid-area" => {
                let p: Vec<Line> = v0.split('/').map(|x| line(x.trim())).collect();
                let g = |i: usize, j: usize| p.get(i).or_else(|| p.get(j).filter(|l| l.name.is_some() && l.at.is_none())).cloned().unwrap_or(Line { at: None, span: 1, name: None });
                (s.gr.0, s.gc.0, s.gr.1, s.gc.1) = (g(0, 0), g(1, 0), g(2, 0), g(3, if p.len() == 1 { 0 } else { 1 }));
            }
            "grid-column" | "grid-row" => {
                let p: Vec<Line> = v0.split('/').map(|x| line(x.trim())).collect();
                let a = p[0].clone();
                let b = p.get(1).cloned().unwrap_or(if a.name.is_some() && a.at.is_none() { a.clone() } else { Line { at: None, span: 1, name: None } });
                if k == "grid-column" { s.gc = (a, b) } else { s.gr = (a, b) }
            }
            "grid-column-start" => s.gc.0 = line(v0), "grid-column-end" => s.gc.1 = line(v0), "grid-row-start" => s.gr.0 = line(v0), "grid-row-end" => s.gr.1 = line(v0),
            "content" => {
                let mut t = String::new();
                let mut any = false;
                // `/` sonrası ekran okuyucu içindir, çizilmez
                let mut w0 = words(v0);
                // Küçültülmüş yazım: `"\f06d"/""`
                for w in &mut w0 {
                    let Some(q) = w.chars().next().filter(|c| matches!(c, '"' | '\'')) else { continue };
                    let mut back = false;
                    let end = w[1..].char_indices().find(|(_, c)| { let hit = *c == q && !back; back = *c == '\\' && !back; hit });
                    if let Some((i, _)) = end { if w[i + 2..].starts_with('/') { *w = &w[..i + 2] } }
                }
                for w in w0.into_iter().take_while(|w| *w != "/") {
                    if w.starts_with(['"', '\'']) { t += &unquote(w); any = true } else if w.starts_with("url(") { any = true } else if let Some((f @ ("counter" | "counters"), a)) = func(w) { let a = commas(a); t += &format!("\u{1}{}\u{2}{}\u{2}{}\u{1}", a.first().copied().unwrap_or(""), a.get(if f == "counter" { 1 } else { 2 }).copied().unwrap_or("decimal"), if f == "counters" { a.get(1).map_or(".", |x| x.trim_matches(['"', '\''])) } else { "" }); any = true } else if let Some(("attr", a)) = func(w) { t += &format!("\u{1}\u{3}{}\u{2}{}\u{1}", words(commas(a).first().copied().unwrap_or("")).first().copied().unwrap_or(""), commas(a).get(1).map_or(String::new(), |x| unquote(x))); any = true } else if w == "open-quote" { t.push('“'); any = true } else if w == "close-quote" { t.push('”'); any = true }
                }
                s.content_str = any.then(|| t.into());
            }
            "counter-reset" | "counter-set" | "counter-increment" => {
                let (reset, w) = (k != "counter-increment", words(v0));
                let mut l: Vec<_> = s.counts.iter().flat_map(|c| c.iter().filter(|x| x.2 != reset).cloned()).collect();
                if v != "none" { for (i, n) in w.iter().enumerate().filter(|(_, n)| n.parse::<i32>().is_err()).take(8) { l.push((n.to_string(), w.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(!reset as i32), reset)) } }
                l.sort_by_key(|x| !x.2);
                s.counts = (!l.is_empty()).then(|| l.into());
            }
            "-webkit-text-fill-color" => s.fill = if v == "currentcolor" { None } else { color(v).or(s.fill) },
            "background-clip" | "-webkit-background-clip" => { let l = commas(v); s.cut = l.contains(&"text"); s.inner = match l.last() { Some(&"padding-box") => 1, Some(&"content-box") => 2, _ => 0 } }
            "will-change" => {
                let l = commas(v);
                let bends = l.iter().any(|x| matches!(*x, "transform" | "filter" | "translate" | "scale" | "rotate" | "perspective" | "contain" | "position"));
                s.alone = s.alone & !(2 | 256) | if bends { 2 } else if l.iter().any(|x| matches!(*x, "opacity" | "z-index")) { 256 } else { 0 };
            }
            "isolation" | "contain" | "backdrop-filter" | "-webkit-backdrop-filter" | "clip-path" | "mix-blend-mode" | "perspective" => {
                let on = match k {
                    "isolation" => v == "isolate",
                    "contain" => words(v).iter().any(|x| matches!(*x, "paint" | "layout" | "strict" | "content")),
                    "mix-blend-mode" => v != "normal",
                    _ => v != "none",
                } && !matches!(v, "initial" | "unset" | "revert" | "inherit");
                match k {
                    "clip-path" => s.path = path(v).map(Arc::new),
                    "mix-blend-mode" => s.blend = BLENDS.iter().position(|b| *b == v).unwrap_or(0) as u8,
                    "backdrop-filter" | "-webkit-backdrop-filter" => s.frost = words(v).iter().find_map(|w| match func(w) { Some(("blur", a)) => len(a)?.px(em, None, e), _ => None }).unwrap_or(0.0).clamp(0.0, 100.0),
                    _ => {}
                }
                let bit = match k { "isolation" => 1, "contain" => 4, "clip-path" => 8, "mix-blend-mode" => 16, "perspective" => 32, _ => 64 };
                s.alone = s.alone & !bit | if on { bit } else { 0 };
            }
            "filter" => {
                s.blur = words(v).iter().find_map(|w| match func(w) { Some(("blur", a)) => len(a)?.px(em, None, e), _ => None }).unwrap_or(0.0).clamp(0.0, 200.0);
                s.alone = s.alone & !128 | if v.contains('(') { 128 } else { 0 };
                s.sieve = sieve(v).map(Arc::new);
                let l: Vec<Shadow> = words(v).iter().filter_map(|w| match func(w) {
                    Some(("drop-shadow", a)) => { let w = words(a); let n: Vec<f32> = w.iter().filter_map(|x| px(x)).collect(); let c = w.iter().find_map(|x| color(x)).unwrap_or(s.color); (n.len() >= 2 && c.3 > 0).then(|| Shadow { x: n[0], y: n[1], blur: n.get(2).copied().unwrap_or(0.0).clamp(0.0, 80.0), spread: 0.0, color: c, inset: false, under: false }) }
                    _ => None,
                }).take(4).collect();
                s.drops = (!l.is_empty()).then(|| l.into());
            }
            "fill" => s.svg[0] = Some(v0.into()), "stroke" => s.svg[1] = Some(v0.into()), "text-anchor" => s.svg[2] = Some(v0.into()),
            "color-scheme" => s.scheme = v.contains("light") as u8 | (v.contains("dark") as u8) << 1,
            "object-fit" => s.fit = match v { "contain" => 1, "cover" => 2, "none" => 3, "scale-down" => 1, _ => 0 },
            "column-count" | "-webkit-column-count" => s.multicol.0 = v.parse().unwrap_or(0),
            "column-width" | "-webkit-column-width" => s.multicol.1 = len(v).filter(|l| *l != Len::Auto),
            "columns" | "-webkit-columns" => { let w = words(v); s.multicol = (w.iter().find_map(|x| x.parse().ok()).unwrap_or(0), w.iter().filter(|x| x.parse::<f32>().is_err()).find_map(|x| len(x)).filter(|l| *l != Len::Auto)) }
            "border-image" | "border-image-source" | "-webkit-border-image" => s.rim = parts(v).into_iter().find(|w| w.contains("gradient(")).and_then(gradient).map(Arc::new),
            _ => {}
        }
    }
}

/// Bir satırın bölmeleri. Noktalar addan boşluksuz da ayrılır: ". .main. ." beş bölmedir, "..." tek boş bölme
fn cells(w: &str) -> Vec<String> {
    let mut l: Vec<String> = vec![];
    let mut was = ' ';
    for c in w.chars() {
        if !c.is_ascii_whitespace() && !(c == '.' && was == '.') { if c == '.' || was == '.' || was.is_ascii_whitespace() { l.push(c.into()) } else if let Some(x) = l.last_mut() { x.push(c) } }
        was = c;
    }
    l
}
fn areas(v: &str) -> Option<Arc<Vec<Vec<String>>>> {
    let r: Vec<Vec<String>> = words(v).into_iter().filter(|w| w.starts_with(['"', '\''])).map(|w| cells(w.trim_matches(['"', '\'']))).collect();
    (!r.is_empty()).then(|| Arc::new(r))
}

/// Eski kipteki belgede `width:100` piksel, `color:ffcc00` renk sayılır
fn quirk(k: &str, v: &str) -> Option<String> {
    if k == "color" || k.ends_with("-color") {
        let v = v.trim();
        return (matches!(v.len(), 3 | 6) && v.bytes().all(|b| b.is_ascii_hexdigit()) && v.bytes().any(|b| b.is_ascii_digit())).then(|| format!("#{v}"));
    }
    let long = matches!(k, "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" | "top" | "right" | "bottom" | "left" | "font-size" | "text-indent" | "letter-spacing" | "word-spacing" | "margin" | "padding" | "border-width" | "border-spacing")
        || k.starts_with("margin-") || k.starts_with("padding-") || k.starts_with("border-") && k.ends_with("-width");
    let bare = |w: &str| w.parse::<f32>().is_ok_and(|n| n != 0.0 && n.is_finite());
    (long && v.split_whitespace().any(bare)).then(|| v.split_whitespace().map(|w| if bare(w) { format!("{w}px") } else { w.into() }).collect::<Vec<_>>().join(" "))
}
/// Eski renk yazımı: adlar, `#abc`, işaretsiz `ffcc00`. Tanınmayan harfler sıfır sayılır, yazı üç eşit parçaya bölünür
fn tint(v: &str) -> String {
    let v = v.trim();
    if v.is_empty() || v.eq_ignore_ascii_case("transparent") { return String::new() }
    if !v.contains('(') && (v.starts_with('#') && matches!(v.len(), 4 | 7) || !v.starts_with('#')) && color(v).is_some() { return v.into() }
    let mut l: Vec<u8> = v.trim_start_matches('#').chars().take(128).flat_map(|c| if (c as u32) > 0xffff { vec![b'0', b'0'] } else if c.is_ascii_hexdigit() { vec![c as u8] } else { vec![b'0'] }).collect();
    while l.is_empty() || l.len() % 3 != 0 { l.push(b'0') }
    let n = l.len() / 3;
    let mut p: Vec<&[u8]> = l.chunks(n).map(|c| if n > 8 { &c[n - 8..] } else { c }).collect();
    while p[0].len() > 2 && p.iter().all(|c| c[0] == b'0') { p.iter_mut().for_each(|c| *c = &c[1..]) }
    let two = |c: &[u8]| { let s = String::from_utf8_lossy(&c[..c.len().min(2)]).into_owned(); if s.len() < 2 { format!("0{s}") } else { s } };
    format!("#{}{}{}", two(p[0]), two(p[1]), two(p[2]))
}
/// `<font size>`: 1 ile 7 arası; `+2` ve `-1` üçün üstüne eklenir
fn letters(v: &str) -> Option<&'static str> {
    let v = v.trim();
    let n = v.trim_start_matches(['+', '-']);
    let n: i32 = n[..n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len())].parse().ok()?;
    let n = if v.starts_with('+') { 3 + n.min(9) } else if v.starts_with('-') { 3 - n.min(9) } else { n };
    Some(["10px", "13px", "16px", "18px", "24px", "32px", "48px"][n.clamp(1, 7) as usize - 1])
}
/// `<frameset cols="150,20%,*">`: yıldızlar kalanı paylaşır; yıldız yoksa hepsi oranlarınca büyür ya da küçülür
fn panes(v: &str) -> String {
    let l: Vec<(f32, char)> = v.split(',').take(100).map(|p| {
        let p = p.trim();
        let n = p[..p.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(p.len())].parse::<f32>().ok();
        match p.chars().last() { Some('*') => (n.unwrap_or(1.0).max(0.01), '*'), Some('%') => (n.unwrap_or(0.0), '%'), _ => (n.unwrap_or(0.0), 'p') }
    }).collect();
    let star = l.iter().any(|x| x.1 == '*');
    let soft = !star && !l.iter().any(|x| x.1 == '%');
    l.iter().map(|(n, k)| match k {
        '*' => format!("minmax(0,{n}fr)"),
        '%' if star => format!("{n}%"),
        '%' => format!("minmax(0,{}fr)", n.max(0.01)),
        _ if soft => format!("minmax(0,{}fr)", n.max(0.01)),
        _ => format!("{n}px"),
    }).collect::<Vec<_>>().join(" ")
}

/// HTML'in eski görünüm öznitelikleri (`width=`, `bgcolor=` …)
fn hints(d: &Dom, n: Id, m: crate::css::Media) -> Vec<Decl> {
    let Data::Elem { tag, attrs } = &d.nodes[n].data else { return vec![] };
    let (mut out, mut late): (Vec<Decl>, Vec<Decl>) = (vec![], vec![]);
    let mut put = |k: &str, v: String| out.push((k.into(), v.into(), false));
    let size = |v: &str| { let v = v.trim(); if v.ends_with('%') || len(v).is_some_and(|l| matches!(l, Len::U(..))) { v.to_string() } else { format!("{}px", v.trim_end_matches("px").split(|c: char| !(c.is_ascii_digit() || c == '.')).next().unwrap_or("")) } };
    let t = tag.as_str();
    let cellish = matches!(t, "td" | "th");
    if cellish {
        if let Some(tb) = d.up(n, |d, x| d.tag(x) == "table") {
            if let Some(p) = d.attr(tb, "cellpadding") {
                put("padding", size(p));
            }
            if d.attr(tb, "border").is_some_and(|b| b != "0") {
                put("border", "1px solid gray".into());
                if let Some(c) = d.attr(tb, "bordercolor") { put("border-color", tint(c)) }
            }
            // `rules`: yalnız istenen iç çizgiler
            let rule = d.attr(tb, "rules").map(str::to_ascii_lowercase);
            match rule.as_deref() {
                Some("all") => put("border", "1px solid gray".into()),
                Some("rows") => put("border-width", "1px 0".into()),
                Some("cols") => put("border-width", "0 1px".into()),
                Some("none" | "groups") => put("border", "0".into()),
                _ => {}
            }
            if matches!(rule.as_deref(), Some("rows" | "cols")) { put("border-style", "solid".into()); put("border-color", "gray".into()) }
        }
    }
    if let Some(v) = d.attr(n, "frame").filter(|_| t == "table") {
        let on = match &*v.to_ascii_lowercase() { "void" => "none", "above" => "solid none none", "below" => "none none solid", "hsides" => "solid none", "lhs" => "none none none solid", "rhs" => "none solid none none", "vsides" => "none solid", "box" | "border" => "solid", _ => "" };
        if !on.is_empty() {
            if d.attr(n, "border").is_none() { put("border", "1px solid gray".into()) }
            late.push(("border-style".into(), on.into(), false));
        }
    }
    if matches!(t, "frameset") {
        let line = |x: Id| d.attr(x, "frameborder").map(|v| matches!(v.trim(), "0" | "no" | "NO" | "No"));
        let (mut off, mut gap) = (None, None);
        let mut at = Some(n);
        while let Some(x) = at.filter(|x| d.tag(*x) == "frameset") {
            off = off.or_else(|| line(x));
            gap = gap.or_else(|| d.attr(x, "border").or_else(|| d.attr(x, "framespacing")).and_then(|v| v.trim().parse::<u32>().ok()));
            at = d.nodes[x].parent;
        }
        put("gap", format!("{}px", if off == Some(true) { gap.unwrap_or(0).min(0) } else { gap.unwrap_or(6).min(50) }));
        put("background-color", d.attr(n, "bordercolor").map_or("#d9d9d9".into(), tint));
    }
    // `<picture>`: seçilen kaynağın ölçüleri resminkilerin yerine geçer
    let from = (t == "img").then(|| crate::layout::sources(d, n, m).next()).flatten().filter(|s| d.attr(*s, "width").is_some() || d.attr(*s, "height").is_some());
    if let Some(s) = from { for k in ["width", "height"] { if let Some(v) = d.attr(s, k) { put(k, size(v)) } } }
    for (k, v) in attrs {
        match k.as_str() {
            "width" | "height" if from.is_some() => {}
            "mathcolor" => put("color", v.into()), "mathbackground" => put("background-color", v.into()), "mathsize" if v.ends_with(|c: char| c.is_ascii_alphabetic() || c == '%') => put("font-size", v.into()),
            "width" if matches!(t, "table" | "td" | "th" | "img" | "video" | "iframe" | "hr" | "svg" | "embed" | "object" | "col" | "marquee" | "tr") || t == "input" && d.attr(n, "type").is_some_and(|t| t.eq_ignore_ascii_case("image")) => put("width", size(v)),
            "height" if matches!(t, "table" | "td" | "th" | "tr" | "img" | "video" | "iframe" | "svg" | "embed" | "object" | "marquee") || t == "input" && d.attr(n, "type").is_some_and(|t| t.eq_ignore_ascii_case("image")) => put("height", size(v)),
            "bgcolor" => put("background-color", tint(v)),
            "frameborder" if t == "iframe" && matches!(v.trim(), "0" | "no") => put("border", "0".into()),
            "background" if t == "body" || t == "table" || cellish => put("background-image", format!("url(\"{}\")", v.replace('"', ""))),
            "text" if t == "body" => put("color", tint(v)),
            "marginwidth" | "leftmargin" | "rightmargin" if t == "body" => { let e = size(v); if k != "rightmargin" { put("margin-left", e.clone()) } if k != "leftmargin" { put("margin-right", e) } }
            "marginheight" | "topmargin" | "bottommargin" if t == "body" => { let e = size(v); if k != "bottommargin" { put("margin-top", e.clone()) } if k != "topmargin" { put("margin-bottom", e) } }
            "color" if matches!(t, "svg" | "g" | "path" | "circle" | "rect" | "polygon" | "polyline" | "line" | "ellipse" | "text" | "use") => put("color", v.clone()),
            "color" if t == "font" => put("color", tint(v)),
            "color" | "noshade" if t == "hr" => {
                put("border-style", "solid".into());
                if let Some(c) = d.attr(n, "color").map(tint).or_else(|| (k == "noshade").then(|| "darkgray".into())) { put("border-color", c.clone()); put("background-color", c) }
            }
            "face" if t == "font" => put("font-family", v.clone()),
            "size" if t == "font" => if let Some(z) = letters(v) { put("font-size", z.into()) },
            "size" if t == "hr" => match v.trim().parse::<u32>() { Ok(h @ 2..) => put("height", format!("{}px", h - 2)), Ok(_) => put("border-bottom-width", "0".into()), _ => {} },
            "size" if t == "select" => if let Some(l) = d.rows(n) { put("height", format!("calc({l} * (1.2em + 1px) + 2px)")) },
            "multiple" if t == "select" && d.attr(n, "size").is_none() => put("height", "calc(4 * (1.2em + 1px) + 2px)".into()),
            "cols" | "rows" if t == "frameset" => put(if k == "cols" { "grid-template-columns" } else { "grid-template-rows" }, panes(v)),
            "clear" if t == "br" => put("clear", match v.to_ascii_lowercase().as_str() { "all" => "both".into(), x => x.into() }),
            "wrap" if t == "textarea" && v.eq_ignore_ascii_case("off") => put("white-space", "pre".into()),
            "wrap" if t == "pre" => put("white-space", "pre-wrap".into()),
            "bordercolor" if t == "table" || cellish || t == "frame" => put("border-color", tint(v)),
            "rules" if t == "table" && matches!(&*v.to_ascii_lowercase(), "none" | "groups" | "rows" | "cols" | "all") => put("border-collapse", "collapse".into()),
            "dir" => match &*v.trim().to_ascii_lowercase() { x @ ("rtl" | "ltr") => put("direction", x.into()), "auto" => put("direction", if crate::yon::first(&d.text(n)) { "rtl" } else { "ltr" }.into()), _ => {} },
            "align" => match (t, v.to_ascii_lowercase().as_str()) {
                ("img" | "table" | "iframe" | "object" | "embed" | "applet" | "input", x @ ("left" | "right")) => put("float", x.into()),
                ("table" | "hr", "center") => { put("margin-left", "auto".into()); put("margin-right", "auto".into()) }
                ("hr", x) => put(if x == "right" { "margin-right" } else { "margin-left" }, "0".into()),
                ("legend", "center") => { put("margin-left", "auto".into()); put("margin-right", "auto".into()) }
                ("legend", "right") => put("margin-left", "auto".into()),
                ("caption", "bottom") => put("caption-side", "bottom".into()),
                ("img" | "iframe" | "object" | "embed" | "input" | "applet", x) => put("vertical-align", match x { "absmiddle" | "abscenter" | "middle" | "center" => "middle", "absbottom" => "bottom", "texttop" => "text-top", x => x }.into()),
                ("table", _) => {}
                ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", x) => put("text-align", x.into()),
                (_, "center" | "middle") => put("text-align", "-webkit-center".into()),
                (_, "right") => put("text-align", "-webkit-right".into()),
                (_, x) => put("text-align", x.into()),
            },
            "valign" => put("vertical-align", v.to_ascii_lowercase()),
            "clear" if t == "br" => put("clear", match &*v.to_ascii_lowercase() { x @ ("left" | "right") => x.into(), _ => "both".into() }),
            "nowrap" if cellish => put("white-space", "nowrap".into()),
            "cellspacing" if t == "table" => put("border-spacing", size(v)),
            "border" if t == "table" && v != "0" => put("border", format!("{} solid gray", size(if v.is_empty() { "1" } else { v }))),
            "border" if t == "img" => put("border", format!("{} solid", size(v))),
            "hspace" => { put("margin-left", size(v)); put("margin-right", size(v)) }
            "vspace" => { put("margin-top", size(v)); put("margin-bottom", size(v)) }
            "type" if matches!(t, "ol" | "ul" | "li") => if let Some(x) = match v.as_str() { "1" => Some("decimal"), "a" => Some("lower-alpha"), "A" => Some("upper-alpha"), "i" => Some("lower-roman"), "I" => Some("upper-roman"), v => ["disc", "circle", "square", "none"].into_iter().find(|x| v.eq_ignore_ascii_case(x)) } { put("list-style-type", x.into()) },
            _ => {}
        }
    }
    out.append(&mut late);
    out
}

/// İki renk dönüşümü art arda: önce `b`, sonra `a`
fn sift(a: &[f32; 12], b: &[f32; 12]) -> [f32; 12] {
    std::array::from_fn(|i| { let (r, c) = (i / 4 * 4, i % 4); (0..3).map(|k| a[r + k] * b[k * 4 + c]).sum::<f32>() + if c == 3 { a[r + 3] } else { 0.0 } })
}
/// `filter` içindeki renk işlevleri
fn sieve(v: &str) -> Option<[f32; 12]> {
    let one = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut m = one;
    for w in words(v) {
        let Some((f, a)) = func(w) else { continue };
        let n = a.trim().strip_suffix('%').map_or_else(|| a.trim().parse::<f32>().ok(), |p| p.trim().parse::<f32>().ok().map(|p| p / 100.0)).unwrap_or(1.0).clamp(0.0, 100.0);
        // Rengi griye doğru çeken karışım: `k` rengin, 1 - k grinin payı
        let gray = |k: f32| -> [f32; 12] { let l = [0.2126, 0.7152, 0.0722]; std::array::from_fn(|i| if i % 4 == 3 { 0.0 } else { l[i % 4] * (1.0 - k) + if i % 5 == 0 { k } else { 0.0 } }) };
        let flat = |k: f32, c: f32| -> [f32; 12] { std::array::from_fn(|i| if i % 4 == 3 { c } else if i % 5 == 0 { k } else { 0.0 }) };
        let step = match f {
            "grayscale" => gray(1.0 - n.min(1.0)),
            "saturate" => gray(n),
            "brightness" => flat(n, 0.0),
            "contrast" => flat(n, 0.5 - n / 2.0),
            "invert" => { let n = n.min(1.0); flat(1.0 - 2.0 * n, n) }
            "sepia" => { let k = 1.0 - n.min(1.0); let s = [0.393, 0.769, 0.189, 0.0, 0.349, 0.686, 0.168, 0.0, 0.272, 0.534, 0.131, 0.0]; std::array::from_fn(|i| s[i] * (1.0 - k) + one[i] * k) }
            "hue-rotate" => {
                let (s, c) = angle(a).unwrap_or(0.0).to_radians().sin_cos();
                [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928, 0.0,
                 0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283, 0.0,
                 0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072, 0.0]
            }
            _ => continue,
        };
        m = sift(&step, &m);
    }
    (m != one).then_some(m)
}

/// getComputedStyle: betiklerin en çok sorduğu özellikler
pub fn text(s: &Style, k: &str, size: Option<(f32, f32)>, env: Env) -> Option<String> {
    let px = |v: f32| { let v = (v * 1000.0).round() / 1000.0; format!("{v}px") };
    let col = |c: Rgba| if c.3 == 255 { format!("rgb({}, {}, {})", c.0, c.1, c.2) } else {
        // İki basamak aynı saydamlığı geri veriyorsa yeter, yoksa üç basamak
        let a = c.3 as f32 / 255.0;
        let two = (a * 100.0).round() / 100.0;
        format!("rgba({}, {}, {}, {})", c.0, c.1, c.2, if (two * 255.0).round() as u8 == c.3 { two } else { (a * 1000.0).round() / 1000.0 })
    };
    let base = size.map(|z| z.0);
    let len = |l: &Len, auto: &str| l.px(s.size, base, env).map_or(auto.to_string(), px);
    // Yüzdeyle yazılan sınır yüzde kalır
    let part = |l: &Len, auto: &str| if let Len::Pct(p) = l { format!("{p}%") } else { len(l, auto) };
    let gap = |l: &Len| if *l == ZERO { "normal".to_string() } else { len(l, "normal") };
    let al = |a: Align| match a { Align::Center => "center", Align::End => "flex-end", Align::Stretch => "stretch", Align::Between => "space-between", Align::Around => "space-around", Align::Evenly => "space-evenly", Align::Baseline => "baseline", Align::Start => "flex-start", Align::Auto => "normal" };
    if k.starts_with("--") { return Some(s.vars.get(k).map_or(String::new(), |v| v.trim().to_string())) }
    let side = |p: &str| ["top", "right", "bottom", "left"].iter().position(|x| p == *x);
    if let Some(p) = physical(k) { return text(s, &p, size, env) }
    // Kısaltmalar uzun yazılanlardan kurulur
    let of = |k: &str| text(s, k, size, env).unwrap_or_default();
    let four = |a: &str, b: &str| {
        let v = ["top", "right", "bottom", "left"].map(|x| of(&format!("{a}{x}{b}")));
        let n = if v[3] != v[1] { 4 } else if v[2] != v[0] { 3 } else if v[1] != v[0] { 2 } else { 1 };
        v[..n].join(" ")
    };
    let pair = |a: String, b: String| if a == b { a } else { format!("{a} {b}") };
    match k {
        "margin" | "padding" => return Some(four(&format!("{k}-"), "")),
        "inset" => return Some(four("", "")),
        "border-width" | "border-style" | "border-color" => return Some(four("border-", &k[6..])),
        "border-top" | "border-right" | "border-bottom" | "border-left" => return Some(format!("{} {} {}", of(&format!("{k}-width")), of(&format!("{k}-style")), of(&format!("{k}-color")))),
        "border" => { let v = ["top", "right", "bottom", "left"].map(|x| of(&format!("border-{x}"))); return Some(if v.iter().all(|x| *x == v[0]) { v[0].clone() } else { String::new() }) }
        "border-radius" => {
            let v = ["top-left", "top-right", "bottom-right", "bottom-left"].map(|x| of(&format!("border-{x}-radius")));
            let n = if v[3] != v[1] { 4 } else if v[2] != v[0] { 3 } else if v[1] != v[0] { 2 } else { 1 };
            return Some(v[..n].join(" "));
        }
        "margin-block" | "margin-inline" | "padding-block" | "padding-inline" | "inset-block" | "inset-inline" => return Some(pair(of(&format!("{k}-start")), of(&format!("{k}-end")))),
        "flex" => return Some(format!("{} {} {}", s.grow, s.shrink, of("flex-basis"))),
        "flex-flow" => return Some(format!("{} {}", of("flex-direction"), of("flex-wrap"))),
        "gap" | "grid-gap" => return Some(pair(of("row-gap"), of("column-gap"))),
        "grid-row-gap" | "grid-column-gap" => return Some(of(&k[5..])),
        "list-style" => return Some(format!("{} none {}", of("list-style-position"), of("list-style-type"))),
        "font" => { let w = of("font-weight"); let l = of("line-height"); return Some([if s.italic { "italic " } else { "" }, &if w == "400" { String::new() } else { w + " " }, &of("font-size"), &if l == "normal" { l.replace("normal", "") } else { format!(" / {l}") }, " ", &s.family].concat()) }
        "background" => return Some(format!("{} {} {} scroll {} / {} padding-box border-box", of("background-color"), of("background-image"), of("background-repeat"), of("background-position"), of("background-size"))),
        "background-position-x" | "background-position-y" => { let v = of("background-position"); return v.split(' ').nth(k.ends_with('y') as usize).map(String::from) }
        "outline" => return Some(format!("{} {} {}", of("outline-width"), of("outline-style"), of("outline-color"))),
        "outline-width" => return Some(px(s.ring.map_or(3.0, |r| r.0))),
        "outline-style" => return Some(if s.ring.is_some() { "solid" } else { "none" }.into()),
        "outline-offset" => return Some(px(s.ring.map_or(0.0, |r| r.1))),
        "outline-color" => return Some(col(s.ring.map_or(s.color, |r| r.2))),
        "text-decoration" | "text-decoration-line" => { let l: Vec<_> = [(1, "underline"), (4, "overline"), (2, "line-through")].iter().filter(|x| s.deco & x.0 != 0).map(|x| x.1).collect(); return Some(if l.is_empty() { "none".into() } else { l.join(" ") }) }
        "text-decoration-color" => return Some(col(s.deco_color.unwrap_or(s.color))),
        "-webkit-text-fill-color" => return Some(col(s.fill.unwrap_or(s.color))),
        "border-spacing" => return Some(px(s.bspace)),
        "aspect-ratio" => if s.aspect.is_none() { return Some("auto".into()) },
        _ => {}
    }
    if let Some(i) = k.strip_prefix("margin-").and_then(side) { return Some(len(&s.m[i], "0px")) }
    if let Some(i) = k.strip_prefix("padding-").and_then(side) { return Some(len(&s.p[i], "0px")) }
    if let Some(i) = k.strip_prefix("border-").and_then(|k| k.strip_suffix("-width")).and_then(side) { return Some(px(s.border(i))) }
    if let Some(i) = k.strip_prefix("border-").and_then(|k| k.strip_suffix("-color")).and_then(side) { return Some(col(s.bc[i].unwrap_or(s.color))) }
    if let Some(i) = k.strip_prefix("border-").and_then(|k| k.strip_suffix("-style")).and_then(side) { return Some(if s.bs[i] { ["solid", "dashed", "dotted", "double", "inset"][s.bk[i].min(4) as usize] } else { "none" }.into()) }
    if let Some(i) = k.strip_prefix("border-").and_then(|k| k.strip_suffix("-radius")).and_then(|k| ["top-left", "top-right", "bottom-right", "bottom-left"].iter().position(|x| k == *x)) { return Some(len(&s.radius[i], "0px")) }
    if let Some(i) = side(k) { return Some(len(&s.inset[i], "auto")) }
    Some(match k {
        "display" => match s.display { Display::None => "none", _ if s.boxy && s.clamp == 0 => "-webkit-box", Display::Block => "block", Display::Inline => "inline", Display::InlineBlock => "inline-block", Display::Flex => "flex", Display::InlineFlex => "inline-flex", Display::Grid => "grid", Display::InlineGrid => "inline-grid", Display::ListItem => "list-item", Display::Table => "table", Display::RowGroup => "table-row-group", Display::Row => "table-row", Display::Cell => "table-cell", Display::Caption => "table-caption", Display::Contents => "contents", Display::FlowRoot => "flow-root" }.into(),
        "position" => match s.pos { Pos::Static => "static", Pos::Relative => "relative", Pos::Absolute => "absolute", Pos::Fixed => "fixed", Pos::Sticky => "sticky" }.into(),
        "visibility" => if s.visible { "visible" } else { "hidden" }.into(),
        "opacity" => format!("{}", (s.opacity * 1000.0).round() / 1000.0),
        "color" => col(s.color),
        "background-color" => col(s.bg),
"background-image" => s.back.as_ref().filter(|b| b.pics.iter().any(|p| *p != Pic::None)).map_or("none".into(), |b| b.pics.iter().map(|p| match p {
            Pic::None => "none".into(), Pic::Url(u) => format!("url(\"{u}\")"),
            Pic::Grad(g) => {
                let c: Vec<_> = g.stops.iter().map(|c| { let Rgba(r, g, b, a) = c.0; let k = if a == 255 { format!("rgb({r}, {g}, {b})") } else { format!("rgba({r}, {g}, {b}, {})", (a as f32 / 255.0 * 1000.0).round() / 1000.0) }; match &c.1 { Some(Len::Pct(p)) => format!("{k} {p}%"), Some(l) => format!("{k} {}", len(l, "0px")), None => k } }).collect();
                format!("{}{}-gradient({}{})", if g.repeat { "repeating-" } else { "" }, if g.radial { "radial" } else if g.conic { "conic" } else { "linear" }, if g.radial || g.conic || g.angle == 180.0 { String::new() } else { format!("{}deg, ", g.angle) }, c.join(", "))
            }
        }).collect::<Vec<_>>().join(", ")),
        "font-size" => px(s.size),
        "font-family" => {
            // Adlar ayrı ayrı yazılır: boşluk içermeyen adın tırnağı düşer
            s.family.split(',').map(|f| { let f = f.trim().trim_matches(['"', '\'']); if f.contains(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')) || f.starts_with(|c: char| c.is_ascii_digit()) { format!("\"{f}\"") } else { f.into() } }).collect::<Vec<_>>().join(", ")
        }
        "font-weight" => s.weight.to_string(),
        "font-style" => if s.italic { "italic" } else { "normal" }.into(),
        "line-height" => if matches!(s.lh, LineH::Normal) { "normal".into() } else { px(s.line_height()) },
        "text-align" => match s.align { Align::Center => "center", Align::End if s.side => "right", Align::End => "end", Align::Start if s.side => "left", Align::Between => "justify", _ => "start" }.into(),
        "width" | "height" | "inline-size" | "block-size" => {
            let i = matches!(k, "height" | "block-size") as usize;
            match size {
                Some(z) if s.display != Display::Inline => {
                    let e = |a: usize, b: usize| s.border(a) + s.border(b) + [a, b].iter().map(|x| s.p[*x].px(s.size, base, env).unwrap_or(0.0)).sum::<f32>();
                    px(([z.0, z.1][i] - if s.border_box { 0.0 } else if i == 0 { e(1, 3) } else { e(0, 2) }).max(0.0))
                }
                _ => len(if i == 0 { &s.w } else { &s.h }, "auto"),
            }
        }
        "min-width" => part(&s.minw, "0px"), "min-height" => part(&s.minh, "0px"), "max-width" => part(&s.maxw, "none"), "max-height" => part(&s.maxh, "none"),
        "z-index" => s.z.map_or("auto".into(), |z| z.to_string()),
        "float" | "css-float" => match s.float { 0 => "none", x if x < 0 => "left", _ => "right" }.into(),
        "overflow" | "overflow-x" | "overflow-y" => {
            // Bir yönü kesilen kutunun öteki yönü de görünür kalamaz
            let cut = s.over.iter().any(|v| matches!(v, 1 | 3 | 4));
            let name = |i: usize| match s.over[i] { 1 => "hidden", 2 if cut => "hidden", 2 => "clip", 3 => "scroll", 4 => "auto", _ if cut => "auto", _ => "visible" };
            match k { "overflow-x" => name(0).into(), "overflow-y" => name(1).into(), _ if name(0) == name(1) => name(0).into(), _ => format!("{} {}", name(0), name(1)) }
        }
        "box-sizing" => if s.border_box { "border-box" } else { "content-box" }.into(),
        "flex-direction" => format!("{}{}", if s.column { "column" } else { "row" }, if s.reverse { "-reverse" } else { "" }),
        "flex-wrap" => if s.turned { "wrap-reverse" } else if s.wrap { "wrap" } else { "nowrap" }.into(),
        "flex-grow" => s.grow.to_string(), "flex-shrink" => s.shrink.to_string(), "flex-basis" => part(&s.basis, "auto"), "order" => s.order.to_string(),
        "letter-spacing" => if s.spacing == 0.0 { "normal".into() } else { px(s.spacing) },
        "text-indent" => px(s.indent),
        "container-type" => ["normal", "inline-size", "size"][s.cont.0.min(2) as usize].into(),
        "container-name" => s.cont.1.as_deref().unwrap_or("none").into(),
        "white-space" => match s.white { White::Normal => "normal", White::Nowrap => "nowrap", White::Pre => "pre", White::PreWrap => "pre-wrap", White::PreLine => "pre-line" }.into(),
        "text-transform" => ["none", "uppercase", "lowercase", "capitalize"][s.upper.min(3) as usize].into(),
        "text-overflow" => if s.ellipsis { "ellipsis" } else { "clip" }.into(),
        "vertical-align" => match &s.valign { VAlign::Base => "baseline".into(), VAlign::Top => "top".into(), VAlign::Middle => "middle".into(), VAlign::Bottom => "bottom".into(), VAlign::TextTop => "text-top".into(), VAlign::TextBottom => "text-bottom".into(), VAlign::Sub => "sub".into(), VAlign::Super => "super".into(), VAlign::Shift(l) => len(l, "baseline") },
        "table-layout" => if s.rigid { "fixed" } else { "auto" }.into(),
        "direction" => if s.rtl { "rtl" } else { "ltr" }.into(),
        "caption-side" => if s.low { "bottom" } else { "top" }.into(),
        "border-collapse" => if s.collapse { "collapse" } else { "separate" }.into(),
        "list-style-type" => s.list.to_string(), "list-style-position" => if s.list_inside { "inside" } else { "outside" }.into(),
        "clear" => ["none", "left", "right", "both"][s.clear.min(3) as usize].into(),
        "object-fit" => ["fill", "contain", "cover", "none"][s.fit.min(3) as usize].into(),
        "background-repeat" => match s.back.as_ref().map_or((true, true), |b| b.rep(0)) { (true, true) => "repeat", (true, false) => "repeat-x", (false, true) => "repeat-y", _ => "no-repeat" }.into(),
        "background-size" => match s.back.as_ref().map_or(&BgSize::Auto, |b| b.size(0)) { BgSize::Auto => "auto".into(), BgSize::Cover => "cover".into(), BgSize::Contain => "contain".into(), BgSize::Fixed(a, b) => match (len(a, "auto"), len(b, "auto")) { (a, b) if b == "auto" => a, (a, b) => format!("{a} {b}") } },
        "background-position" => { let o = |l: &Len| match l { Len::Pct(p) => format!("{p}%"), Len::Px(0.0) => "0%".into(), l => len(l, "0%") }; let (x, y) = s.back.as_ref().map_or((ZERO, ZERO), |b| b.place(0).clone()); format!("{} {}", o(&x), o(&y)) }
        "align-content" => if s.content == Align::Stretch { "normal" } else { al(s.content) }.into(), "align-self" => if s.selfa == Align::Auto { "auto" } else { al(s.selfa) }.into(),
        "box-shadow" => s.shadow.as_ref().map_or("none".into(), |l| l.iter().map(|x| format!("{} {} {} {} {}{}", col(x.color), px(x.x), px(x.y), px(x.blur), px(x.spread), if x.inset { " inset" } else { "" })).collect::<Vec<_>>().join(", ")),
        "text-shadow" if s.glow.is_none() => "none".into(),
        "justify-content" => al(s.justify).into(), "align-items" => if s.items == Align::Stretch { "normal" } else { al(s.items) }.into(),
        "gap" | "column-gap" => gap(&s.gap.1), "row-gap" => gap(&s.gap.0),
        "content" => s.content_str.as_ref().map_or("none".into(), |c| format!("\"{c}\"")),
        "transform" => match &s.shift { Some((x, y)) => {
            let z = s.stretch.unwrap_or((1.0, 1.0));
            let t = s.turn.unwrap_or([z.0, 0.0, 0.0, z.1]).map(|v| (v as f64 * 1e6).round() / 1e6 + 0.0);
            format!("matrix({}, {}, {}, {}, {}, {})", t[0], t[1], t[2], t[3], x.px(s.size, base, env).unwrap_or(0.0), y.px(s.size, size.map(|z| z.1), env).unwrap_or(0.0))
        }, None => "none".into() },
        "transform-origin" | "perspective-origin" => { let o = |l: &Len, b: Option<f32>| l.px(s.size, b, env).map_or("50%".into(), px); format!("{} {}", o(&s.pin.0, base), o(&s.pin.1, size.map(|z| z.1))) }
        k if k.starts_with("transition-") || k.starts_with("animation-") => return s.motion.as_deref().unwrap_or(&Motion::default()).text(k),
        "pointer-events" => if s.ghost { "none" } else { "auto" }.into(),
        _ => return None,
    })
}

/// Yazı yönüne göre adlandırılan özelliğin ekrandaki karşılığı: `margin-inline-start` → `margin-left`
fn physical(k: &str) -> Option<String> {
    let k = if let Some(r) = k.strip_prefix("border-").and_then(|k| k.strip_suffix("-radius")) {
        return Some(format!("border-{}-radius", match r { "start-start" => "top-left", "start-end" => "top-right", "end-end" => "bottom-right", "end-start" => "bottom-left", _ => return None }));
    } else { k };
    if let Some(r) = k.strip_prefix("overflow-") { return Some(match r { "inline" => "overflow-x", "block" => "overflow-y", _ => return None }.into()) }
    if let Some(m) = k.strip_suffix("-inline-size").or(k.strip_suffix("-block-size")).filter(|m| matches!(*m, "min" | "max")) { return Some(format!("{m}-{}", if k.ends_with("inline-size") { "width" } else { "height" })) }
    if !["margin-", "padding-", "border-", "inset-"].iter().any(|p| k.starts_with(p)) { return None }
    for (a, b) in [("inline-start", "left"), ("inline-end", "right"), ("block-start", "top"), ("block-end", "bottom")] {
        if k.contains(a) { return Some(k.replace(a, b).replace("inset-", "")) }
    }
    None
}

/// Tarayıcının bildiği özelliklerin ilk değerleri: (uzun ad mı, miras alınır mı, değer)
fn initial(k: &str) -> Option<&'static (bool, bool, &'static str)> { initials().1.get(k) }
fn initials() -> &'static (String, HashMap<&'static str, (bool, bool, &'static str)>) {
    static ALL: std::sync::OnceLock<(String, HashMap<&str, (bool, bool, &str)>)> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let m: Vec<_> = include_str!("../assets/ilkdeger.txt").lines().filter_map(|l| {
            let (k, v) = l.split_once(' ')?;
            Some((k.trim_start_matches(['*', '^']), (k.starts_with('*'), k.contains('^'), v)))
        }).collect();
        (m.iter().filter(|x| x.1.0).map(|x| x.0).collect::<Vec<_>>().join(" "), m.into_iter().collect())
    })
}
pub fn named(k: &str) -> bool { initial(k).is_some() }
/// Hesaplanmış biçimde sıralanan uzun adlar
pub fn longs() -> &'static str { &initials().0 }
/// Yerleşimde ve çizimde kullanılmayan özellik: sayfanın yazdığı değer, yazmadıysa ilk değeri. `written` öğeye yazılanı
/// (ikinci değer doğruysa üstlerine yazılanı da) verir
pub fn plain(s: &Style, k: &str, env: Env, written: impl Fn(&str, bool) -> Option<String>) -> Option<String> {
    let (_, down, first) = *initial(k)?;
    if first == "currentcolor" || k.ends_with("-color") {
        let c = written(k, down).and_then(|v| color(&v)).or_else(|| if first == "currentcolor" { Some(s.color) } else { None });
        if let Some(c) = c { return Some(if c.3 == 255 { format!("rgb({}, {}, {})", c.0, c.1, c.2) } else { format!("rgba({}, {}, {}, {})", c.0, c.1, c.2, (c.3 as f32 / 2.55).round() / 100.0) }) }
        return Some(first.into());
    }
    let v = written(k, down).and_then(|v| crate::css::vars(&v, &s.vars)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && !matches!(&**v, "initial" | "inherit" | "unset" | "revert" | "revert-layer"));
    // Tek uzunluk piksele çevrilir
    Some(v.map_or(first.into(), |v| if v.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-')) && v.ends_with("em") { crate::css::len(&v).and_then(|l| l.px(s.size, None, env)).map_or(v, |p| format!("{}px", (p * 1000.0).round() / 1000.0)) } else { v }))
}

/// Bu özelliğin hesaplanmış değeri öğenin sayfadaki boyuna bağlı olabilir mi? Değilse yerleşim beklenmez
pub fn sized(k: &str) -> bool {
    !(["--", "font", "transition", "animation", "overflow", "text-", "list-style", "outline", "touch-", "scroll", "resize", "appearance", "contain", "isolation", "mix-", "backdrop", "caret", "accent", "clip-", "hyphens", "writing-", "image-", "counter-", "quotes", "unicode-", "word-", "tab-", "-webkit-", "grid-auto", "zoom", "flex-d", "flex-w", "flex-g", "flex-s", "align-", "justify-"].iter().any(|p| k.starts_with(p) && k != "text-indent")
        || matches!(k, "display" | "position" | "visibility" | "opacity" | "color" | "background-color" | "line-height" | "z-index" | "float" | "css-float" | "box-sizing" | "order" | "letter-spacing" | "white-space" | "border-collapse" | "table-layout" | "clear" | "object-fit" | "content" | "cursor" | "pointer-events" | "direction" | "user-select" | "will-change" | "filter"))
}

/// Öğenin hesaplanmış biçimleri
#[derive(Debug, Clone)]
pub struct Look {
    /// Miras alınan biçim
    up: Arc<Style>,
    /// Öğenin kendi biçimi (`getComputedStyle`) ve çizilecek hâli
    pub own: Arc<Style>,
    pub s: Arc<Style>,
    pub before: Option<Arc<Style>>,
    pub after: Option<Arc<Style>>,
}
impl Look {
    /// Değişmeyen biçimler eskisinin kendisi olur
    fn keep(&mut self, o: &Look) {
        let keep = |a: &mut Arc<Style>, b: &Arc<Style>| if **a == **b { *a = b.clone() };
        keep(&mut self.own, &o.own);
        keep(&mut self.s, &o.s);
        for (a, b) in [(&mut self.before, &o.before), (&mut self.after, &o.after)] { if let (Some(a), Some(b)) = (a, b) { keep(a, b) } }
    }
    /// Çizimi aynı biçimlerle mi yapılır?
    pub fn same(&self, o: &Look) -> bool {
        let eq = |a: &Option<Arc<Style>>, b: &Option<Arc<Style>>| match (a, b) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (None, None) => true, _ => false };
        Arc::ptr_eq(&self.s, &o.s) && eq(&self.before, &o.before) && eq(&self.after, &o.after)
    }
}

/// Bütün öğelerin biçimleri ve belgenin son yerleşimden bu yana kirlenen yerleri. Değişiklik, dokunduğu öğelerin
/// biçimini düşürür; öğenin üstündekiler işaretlenir ki yerleşim yalnızca o yola insin
#[derive(Default)]
pub struct Looks {
    by: Vec<Option<Box<Seen>>>,
    /// Aynı üst biçim ve aynı kurallar aynı sonucu verir: listelerin satırları tek biçim paylaşır
    memo: By<u64, (Box<[At]>, u8, Arc<Look>, Option<Arc<Raw>>)>,
    dirt: Vec<u8>,
    soiled: Vec<Id>,
    /// Son yerleşimden beri biçimi eskiyenler
    aged: Vec<Id>,
    /// Belgenin en üstündeki biçim, açık ve koyu görünümde
    roots: [Option<Arc<Style>>; 2],
    pub moves: Moves,
}
/// `base`: hareketi olan öğenin hareketler katılmadan önceki biçimi
struct Seen { look: Arc<Look>, hits: Box<[At]>, stale: u8, base: Option<Arc<Raw>> }
/// Biçimi eskiten: satır içi biçim ya da öznitelik; kuralları da eskiten değişiklik
const SELF: u8 = 1;
const RULES: u8 = 2;
/// Yalnızca hareketinin yeni karesi gerekli
const MOVE: u8 = 4;
/// Düğümün kutusu yeniden kurulacak; içindekilerden birine bakılacak
const BODY: u8 = 1;
const BELOW: u8 = 2;

impl Looks {
    pub fn root(&mut self, dark: bool) -> Arc<Style> {
        self.roots[dark as usize].get_or_insert_with(|| { let mut s = Style::root(); if dark { s.color = Rgba(232, 232, 236, 255) } s.into() }).clone()
    }
    /// Her şey baştan; yalnızca süren hareketler kalır
    pub fn renew(&mut self) { *self = Looks { moves: std::mem::take(&mut self.moves), ..Looks::default() } }
    /// Belgenin tamamına yeniden bakılacak; aynı kuralların sonuçları geçerliliğini korur
    pub fn clear(&mut self) { self.by.clear(); self.dirt.clear(); self.soiled.clear(); self.aged.clear() }
    /// Öğenin biçimleri; geçerliyse saklanandan
    pub fn get(&mut self, c: &Cascade, d: &Dom, n: Id, up: &Arc<Style>) -> Arc<Look> {
        if self.by.len() <= n { self.by.resize_with(d.nodes.len().max(n + 1), || None) }
        let old = self.by[n].take();
        if let Some(mut o) = old {
            if o.stale == 0 {
                if !Arc::ptr_eq(&o.look.up, up) {
                    if o.look.own.tied || !o.look.up.passes(up) { return self.make(c, d, n, up, Some(o)) }
                    o.look = Look { up: up.clone(), ..(*o.look).clone() }.into();
                }
                let l = o.look.clone();
                self.by[n] = Some(o);
                return l;
            }
            return self.make(c, d, n, up, Some(o));
        }
        self.make(c, d, n, up, None)
    }
    fn make(&mut self, c: &Cascade, d: &Dom, n: Id, up: &Arc<Style>, old: Option<Box<Seen>>) -> Arc<Look> {
        // Yalnızca yeni kare gerekiyorsa kurallara bakılmaz
        if let Some((o, base)) = old.as_ref().filter(|o| o.stale == MOVE && Arc::ptr_eq(&o.look.up, up)).and_then(|o| Some((o, o.base.clone()?))) {
            let raw = self.moves.dress(n, c, up, &base).unwrap_or_else(|| (*base).clone());
            let mut l = c.finish(d, n, up, raw);
            l.keep(&o.look);
            let (l, hits) = (Arc::new(l), o.hits.clone());
            self.by[n] = Some(Seen { look: l.clone(), hits, stale: 0, base: Some(base) }.into());
            return l;
        }
        let hits = match &old { Some(o) if o.stale & RULES == 0 => o.hits.clone(), _ => c.matched(d, n).into_boxed_slice() };
        let (hints, inline) = (hints(d, n, c.view()), d.attr(n, "style").map(declarations).unwrap_or_default());
        let kind = (d.tag(n) == "a" && d.attr(n, "href").is_some()) as u8 | (d.attr(n, "inert").is_some() as u8) << 1 | ((c.scripts && d.tag(n) == "noscript") as u8) << 2;
        let plain = hints.is_empty() && inline.is_empty() && !d.tops.iter().any(|t| t.0 == n) && !self.moves.has(n);
        let key = hits.iter().fold(Arc::as_ptr(up) as usize as u64 ^ kind as u64, |h, a| (h.rotate_left(5) ^ ((a.0 as u64) << 32 | a.1 as u64)).wrapping_mul(0x517c_c1b7_2722_0a95));
        // Hareketi olan öğelerin hareketsiz hâli paylaşılır
        let known = self.memo.get(&key).filter(|(h, k, l, _)| plain && *k == kind && Arc::ptr_eq(&l.up, up) && *h == hits).map(|m| (m.2.clone(), m.3.clone()));
        let (still, base) = match known {
            Some((l, None)) => {
                self.by[n] = Some(Seen { look: l.clone(), hits, stale: 0, base: None }.into());
                return l;
            }
            Some((l, base)) => (Some(l), base),
            None => {
                let raw = c.work(d, n, up, &c.hits(&hits), &hints, &inline);
                let moving = self.moves.has(n) || [Some(&raw.0), raw.1.as_ref(), raw.2.as_ref()].into_iter().flatten().any(|s| s.motion.as_ref().is_some_and(|m| !m.idle()));
                if moving { (None, Some(Arc::new(raw))) } else {
                    let mut l = c.finish(d, n, up, raw);
                    if let Some(o) = &old { l.keep(&o.look) }
                    (Some(l.into()), None)
                }
            }
        };
        let mut dressed = None;
        if let Some(base) = &base {
            // Eski biçim yalnızca değiştiyse karşılaştırılır
            let was = old.as_ref().filter(|o| !o.base.as_ref().is_some_and(|b| Arc::ptr_eq(b, base) || **b == **base)).map(|o| { let part = |p: &Option<Arc<Style>>| p.as_ref().map(|p| (**p).clone()); ((*o.look.own).clone(), part(&o.look.before), part(&o.look.after)) });
            let from = was.as_ref().zip(old.as_ref()).map(|(w, o)| (o.base.as_deref().unwrap_or(w), w));
            self.moves.update(n, c, from, base);
            dressed = self.moves.dress(n, c, up, base);
        }
        let own = dressed.is_some();
        let l = match (still, dressed, &base) {
            (Some(l), None, _) => l,
            (_, raw, Some(base)) => {
                let mut l = c.finish(d, n, up, raw.unwrap_or_else(|| (**base).clone()));
                // Sonuç değişmediyse eski biçim kalır: ona bağlı kutular ve içindekiler de geçerlidir
                if let Some(o) = &old { l.keep(&o.look) }
                l.into()
            }
            _ => unreachable!("biçim"),
        };
        if plain && !own {
            if self.memo.len() > 8000 { self.memo.clear() }
            self.memo.insert(key, (hits.clone(), kind, l.clone(), base.clone()));
        }
        self.by[n] = Some(Seen { look: l.clone(), hits, stale: 0, base }.into());
        l
    }
    /// Öğenin biçimine yeniden bakılacak
    pub fn nudge(&mut self, d: &Dom, n: Id) { self.stale(d, n, SELF) }
    /// Hareketleri `now` anına getirir; yeni karesi gereken öğe var mı?
    pub fn advance(&mut self, d: &Dom, now: f64) -> bool {
        let l = self.moves.tick(now);
        for n in &l { if d.live(*n) { self.stale(d, *n, MOVE) } else { self.moves.drop(*n) } }
        !l.is_empty()
    }
    /// Öğenin kutusu, içindekilerle birlikte olduğu gibi kullanılabilir mi?
    pub fn clean(&self, n: Id) -> bool { self.dirt.get(n).is_none_or(|d| *d == 0) }
    /// Yerleşim bitti
    pub fn settle(&mut self) { self.aged.clear(); for n in self.soiled.drain(..) { self.dirt[n] = 0 } }
    /// Eskiyen biçimlere bakılır: hepsine yine aynı kurallar uyuyorsa yerleşim ve çizim olduğu gibi kalır. Fare her
    /// öğenin üstüne geldiğinde sorulur
    pub fn moot(&mut self, c: &Cascade, d: &Dom) -> bool {
        if self.aged.len() > 3000 || self.soiled.iter().any(|n| self.dirt[*n] & BODY != 0) { return false }
        for i in 0..self.aged.len() {
            let n = self.aged[i];
            let Some(Some(s)) = self.by.get_mut(n) else { continue };
            if s.stale == 0 { continue }
            if s.stale != RULES || *c.matched(d, n) != *s.hits { return false }
            s.stale = 0;
        }
        self.settle();
        true
    }
    pub fn forget(&mut self, n: Id) { if let Some(l) = self.by.get_mut(n) { *l = None } }
    /// Öğenin saklanan biçimi geçerli mi?
    pub fn valid(&self, n: Id) -> bool { self.by.get(n).is_some_and(|s| s.as_ref().is_some_and(|s| s.stale == 0)) }
    /// Gölge ağacının kuralları değişti: içindekilere, ev sahibine ve yuvalara düşenlere yeniden bakılır
    pub fn rescope(&mut self, d: &Dom, s: Id) {
        if d.nodes.len() <= s || d.tag(s) != SHADE { return }
        self.sweep(d, s, &[0], true);
        let Some(h) = d.nodes[s].parent else { return };
        self.stale(d, h, RULES);
        for k in d.elem_kids(h).collect::<Vec<_>>() { self.stale(d, k, RULES) }
    }
    /// Belgenin kuralları değişti: yalnızca kalkan kurala uyanlar ile yeni kurala uyanlar yeniden hesaplanır
    pub fn shift(&mut self, c: &Cascade, d: &Dom, s: &Shift) {
        self.memo.clear();
        let set = &c.sets[0];
        let table = |set: &Set, l: &[u32]| { let mut t: By<u32, Vec<Arc<Rule>>> = By::default(); for i in l { t.entry(set.rules[*i as usize].2.key).or_default().push(set.rules[*i as usize].2.clone()) } t };
        let new = table(set, &s.new);
        let gone: Vec<u32> = (0..s.to.len() as u32).filter(|i| s.to[*i as usize] == GONE).collect();
        let old = table(&s.old, &gone);
        let x = Ctx { marks: Some(&c.marks), ..Ctx::default() };
        let hit = |t: &By<u32, Vec<Arc<Rule>>>, n: Id| {
            let mut hit = false;
            let mut look = |h: u32| if !hit { if let Some(l) = t.get(&h) { hit = l.iter().any(|r| r.sel.fits(d, n, x)) } };
            look(0);
            names(d, n, true, &mut look);
            hit
        };
        let mut l = vec![];
        for (n, o) in self.by.iter_mut().enumerate().take(d.nodes.len()) {
            let Some(o) = o else { continue };
            if !d.is_elem(n) { continue }
            let mut lost = false;
            if o.stale & RULES == 0 { for h in o.hits.iter_mut().filter(|h| h.0 == 0) { let i = s.to[h.1 as usize]; lost |= i == GONE; h.1 = i } }
            if lost || !new.is_empty() && d.scope(n).is_none() && hit(&new, n) { l.push((n, false)) }
            // Çizimin parçalarının saklanan biçimi yoktur; kural onlara dokunuyorsa çizim yenilenir
            if d.tag(n) == "svg" { let mut inner = false; d.walk(n, &mut |_, x| { inner |= d.is_elem(x) && (hit(&new, x) || hit(&old, x)); !inner }); if inner { l.push((n, true)) } }
        }
        for (n, drawn) in l { if drawn { self.soil(d, n, true) } else { self.stale(d, n, RULES) } }
    }
    fn put(&mut self, n: Id, m: u8) {
        if self.dirt.len() <= n { self.dirt.resize(n + n / 4 + 64, 0) }
        if self.dirt[n] == 0 { self.soiled.push(n) }
        self.dirt[n] |= m;
    }
    /// Düğüme ve üstündekilere bakılacak; `body`: kutusu da yeniden kurulacak
    pub fn soil(&mut self, d: &Dom, n: Id, body: bool) {
        if body { self.put(n, BODY) }
        let mut x = d.over(n);
        while let Some(p) = x {
            if self.dirt.get(p).is_some_and(|m| m & BELOW != 0) { break }
            self.put(p, BELOW);
            x = d.over(p);
        }
    }
    /// Kapsayıcının boyu değişti: kendi biçimi, ona bağlı olarak da içindekilerinki yenilenir
    pub fn resized(&mut self, d: &Dom, n: Id) { self.memo.clear(); self.stale(d, n, SELF) }
    fn stale(&mut self, d: &Dom, n: Id, m: u8) {
        if let Some(Some(s)) = self.by.get_mut(n) { if s.stale & m != m { s.stale |= m; self.aged.push(n); self.soil(d, n, false) } }
    }
    /// Alt ağaçta (kendisi dışında) anahtarı uyan öğelerin kuralları yeniden aranır
    fn sweep(&mut self, d: &Dom, n: Id, keys: &[u32], me: bool) {
        let all = keys.contains(&0);
        let mut l = vec![];
        d.deep(n, &mut |d, x| {
            if (me || x != n) && d.is_elem(x) {
                let mut hit = all;
                if !hit { names(d, x, true, &mut |h| hit |= keys.contains(&h)) }
                if hit { l.push(x) }
            }
            true
        });
        for x in l { self.stale(d, x, RULES) }
    }
    /// Boşalan ya da dolan düğüme bağlı `:empty` kuralları
    fn voids(&mut self, d: &Dom, p: Id, m: u8) {
        if let Some(u) = d.nodes[p].parent.filter(|_| m & Marks::WIDE != 0) { self.sweep(d, u, &[0], false) }
        if m & Marks::VOIDS != 0 { self.sweep(d, p, &[0], true) } else if m & Marks::VOID != 0 { self.stale(d, p, RULES) }
    }
    /// İçinde bir şey değişen düğümün üstündeki `:has()` kuralları
    fn above(&mut self, c: &Cascade, d: &Dom, n: Id) {
        let mut x = Some(n);
        while let Some(p) = x {
            let m = c.marks.get(p);
            if m & Marks::HASS != 0 { self.sweep(d, p, &[0], true) } else if m & Marks::HAS != 0 { self.stale(d, p, RULES) }
            x = d.nodes[p].parent;
        }
    }
    /// Değişiklikleri işler. false: ayıklanamadı, belge baştan hesaplanmalı
    pub fn absorb(&mut self, c: &Cascade, d: &Dom, log: Log) -> bool {
        if log.all { return false }
        let has = c.sets.iter().any(|s| s.has);
        for &x in &log.fresh {
            if d.nodes[x].parent.is_some_and(|p| log.fresh.contains(&p)) { continue }
            let mut l = vec![];
            d.deep(x, &mut |_, y| { l.push(y); true });
            for y in l { self.forget(y); self.put(y, BODY) }
            self.soil(d, x, true);
        }
        // Listeye giren, çıkan ya da özniteliği değişen seçenek, ötekilerin seçili olup olmadığını da değiştirir
        let mut lists: Vec<Id> = log.attrs.keys().filter(|k| matches!(&*k.1, "selected" | "disabled" | "multiple" | "size")).map(|k| &k.0)
            .filter(|n| matches!(d.tag(**n), "select" | "optgroup" | "option")).chain(&log.kids).filter_map(|n| d.up(*n, |d, x| d.tag(x) == "select")).collect();
        lists.sort_unstable();
        lists.dedup();
        for s in lists {
            let mut last = None;
            for o in d.options(s) {
                self.stale(d, o, RULES);
                // `:has(:checked)` üsttekileri de ilgilendirir; aynı üstteki seçenekler için bir kez sorulur
                let p = d.nodes[o].parent;
                if has && p != last { self.above(c, d, p.unwrap_or(o)) }
                last = p;
            }
        }
        let mut hosts = vec![];
        for &p in &log.kids {
            self.soil(d, p, true);
            let m = c.marks.get(p);
            if m & Marks::ROWS != 0 { self.sweep(d, p, &[0], false) } else if m & Marks::ROW != 0 { for k in d.elem_kids(p) { self.stale(d, k, RULES) } }
            self.voids(d, p, m);
            if has { self.above(c, d, p) }
            if !d.shades.is_empty() { hosts.extend(if d.shades.contains_key(&p) { Some(p) } else { d.scope(p).and_then(|s| d.nodes[s].parent) }) }
        }
        for &t in &log.texts {
            let Some(p) = d.nodes[t].parent.filter(|_| !d.is_elem(t)) else { continue };
            // Gölgeli öğenin yazısı kendisinde değil, düştüğü yuvada görünür
            self.soil(d, t, false);
            self.soil(d, p, true);
            let m = c.marks.get(p);
            self.voids(d, p, m);
        }
        // Aynı öğenin bütün değişiklikleri birlikte: içindekiler bir kez gezilir
        let mut by: HashMap<Id, Uses> = HashMap::new();
        for ((n, k), old) in &log.attrs {
            let (n, new) = (*n, d.attr(*n, k));
            if new == old.as_deref() || !d.is_elem(n) { continue }
            let u = by.entry(n).or_default();
            c.uses(hash(b'[', k), u);
            match k.as_str() {
                k if k.starts_with(':') => {}
                "class" => {
                    let (a, b) = (old.as_deref().unwrap_or(""), new.unwrap_or(""));
                    let only = |a: &str, b: &str, u: &mut Uses| a.split_ascii_whitespace().filter(|x| !b.split_ascii_whitespace().any(|y| y == *x)).for_each(|x| c.uses(hash(b'.', x), u));
                    only(a, b, u);
                    only(b, a, u);
                }
                "id" => for i in [old.as_deref(), new].into_iter().flatten() { c.uses(hash(b'#', i), u) },
                "style" => self.stale(d, n, SELF),
                "slot" | "name" if !d.shades.is_empty() => hosts.extend(if k == "slot" { d.nodes[n].parent } else { d.scope(n).and_then(|s| d.nodes[s].parent) }),
                // `content: attr(data-…)` ile yazılan öznitelik
                k if quiet(k) => if self.by.get(n).and_then(|o| o.as_ref()).is_some_and(|o| [&o.look.before, &o.look.after].into_iter().flatten().any(|s| s.content_str.as_ref().is_some_and(|c| c.contains('\u{3}')))) { self.soil(d, n, true) },
                _ => {
                    self.stale(d, n, SELF);
                    self.soil(d, n, true);
                    match (d.tag(n), k.as_str()) {
                        // Hücreler tablonun, resim kardeşi <source> öğelerinin, satır numaraları listenin özniteliğine bakar
                        ("table", "cellpadding" | "border") => { let mut l = vec![]; d.walk(n, &mut |d, x| { if matches!(d.tag(x), "td" | "th") { l.push(x) } true }); for x in l { self.stale(d, x, SELF) } }
                        ("source", _) => if let Some(p) = d.nodes[n].parent { for k in d.elem_kids(p) { self.soil(d, k, true) } },
                        ("li", _) => if let Some(p) = d.over(n) { self.soil(d, p, true) },
                        _ => {}
                    }
                }
            }
        }
        for (n, u) in by {
            if u.all { return false }
            if u.own { self.stale(d, n, RULES) }
            if !u.down.is_empty() { self.sweep(d, n, &u.down, false) }
            if !u.beside.is_empty() { if let Some(p) = d.nodes[n].parent { for k in d.elem_kids(p).skip_while(|k| *k != n).skip(1).collect::<Vec<_>>() { self.sweep(d, k, &u.beside, true) } } }
            if u.has { self.above(c, d, n) }
        }
        // Yuvalara kimin düştüğü değişmiş olabilir
        hosts.sort_unstable();
        hosts.dedup();
        for h in hosts {
            let Some(&s) = d.shades.get(&h) else { continue };
            let mut l = vec![];
            d.walk(s, &mut |d, x| { if d.tag(x) == "slot" { l.push(x) } true });
            for x in l { self.soil(d, x, true) }
            for k in d.elem_kids(h).collect::<Vec<_>>() { self.stale(d, k, RULES) }
        }
        true
    }
}
/// Çizimi doğrudan etkilemeyen öznitelik; bir seçicide geçiyorsa ona ayrıca bakılır
fn quiet(k: &str) -> bool {
    k == "role" || k == "tabindex" || k == "title" || k == "kizil-kapsam" || k.starts_with("aria-") || k.starts_with("on") || k.starts_with("data-") && !matches!(k, "data-src" | "data-srcset" | "data-original" | "data-lazy-src")
}

/// Tarayıcının kendi biçimleri. `fire`: +Fire sayfasında video gerçek boyunda durur
pub fn ua(fire: bool) -> &'static Sheet {
    static UA: [std::sync::OnceLock<Sheet>; 2] = [const { std::sync::OnceLock::new() }; 2];
    UA[fire as usize].get_or_init(|| {
        let mut s = Sheet::default();
        let m = Media { w: 1000.0, h: 700.0, dark: false };
        sheet(include_str!("../assets/ua.css"), m, &mut s);
        if fire { sheet("video{width:auto;height:auto;object-fit:contain}audio:not([controls]){display:none}:not(:root):fullscreen{position:fixed!important;top:0!important;right:0!important;bottom:0!important;left:0!important;margin:0!important;box-sizing:border-box!important;min-width:0!important;max-width:none!important;min-height:0!important;max-height:none!important;width:100%!important;height:100%!important;transform:none!important;z-index:2147483647!important}video:fullscreen{background:#000}", m, &mut s) }
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(html: &str, css: &str, id: &str) -> Style {
        let d = crate::html::parse(html, false);
        let env = Env { rem: 16.0, vw: 1000.0, vh: 700.0, ch: 0.5 };
        let mut a = Sheet::default();
        sheet(css, Media { w: 1000.0, h: 700.0, dark: false }, &mut a);
        let c = Cascade::new(Set::new(&[(0, ua(false), "", &[]), (1, &a, "", &[])]).into(), HashMap::new(), env);
        fn go(c: &Cascade, d: &Dom, n: Id, p: &Style, id: &str) -> Option<Style> {
            let s = if d.is_elem(n) { c.style(d, n, p).0 } else { p.clone() };
            if d.attr(n, "id") == Some(id) { return Some(s) }
            d.nodes[n].kids.iter().find_map(|k| go(c, d, *k, &s, id))
        }
        go(&c, &d, 0, &Style::root(), id).unwrap()
    }
    #[test]
    fn gradient_angles() {
        for (s, a) in [("45deg", 45.0), ("0.25turn", 90.0), ("200grad", 180.0), ("3.14159265rad", 180.0), ("90deg in oklab", 90.0), ("to left", 270.0)] {
            let g = gradient(&format!("linear-gradient({s}, red, blue)")).unwrap();
            assert!((g.angle - a).abs() < 0.01 && g.stops.len() == 2, "{s}: {}", g.angle);
        }
    }
    #[test]
    fn gradient_stops() {
        let g = gradient("repeating-linear-gradient(45deg, red 0 10px, blue 10px 20px)").unwrap();
        assert_eq!((g.repeat, g.stops.len(), g.stops[1].1.clone()), (true, 4, Some(Len::Px(10.0))));
        let g = gradient("conic-gradient(from 90deg at 50% 50%, red 0 90deg, blue 50%)").unwrap();
        assert_eq!((g.conic, g.angle, g.stops.len(), g.stops[1].1.clone()), (true, 90.0, 3, Some(Len::Pct(25.0))));
        assert_eq!(gradient("linear-gradient(red, blue)").unwrap().stops[0].1, None);
        let g = gradient("radial-gradient(circle 30px at 10px 25%, red, blue)").unwrap();
        assert_eq!((g.circle, g.wide, g.at, g.stops.len()), (true, Some((Len::Px(30.0), Len::Px(30.0))), Some((Len::Px(10.0), Len::Pct(25.0))), 2));
        let g = gradient("radial-gradient(at right, red, blue)").unwrap();
        assert_eq!((g.circle, g.wide, g.at), (false, None, Some((Len::Pct(100.0), Len::Pct(50.0)))));
    }
    /// Üst üste zeminler: her özellik kendi listesinden, sırayla
    #[test]
    fn backgrounds() {
        let b = |css: &str| of("<div id=x>", &format!("div{{color:red;{css}}}"), "x");
        let s = b("background:linear-gradient(#0008,#0008),url(\"a(1).png\")no-repeat right 10px top/cover,#eee");
        let k = s.back.clone().unwrap();
        assert_eq!((k.pics.len(), k.url().map(|u| &**u), k.size(1), k.rep(0), k.rep(1), s.bg), (3, Some("a(1).png"), &BgSize::Cover, (true, true), (false, false), Rgba(238, 238, 238, 255)));
        assert!(matches!(k.pics[0], Pic::Grad(_)) && k.place(1).0.px(16.0, Some(100.0), Env { rem: 16.0, vw: 0.0, vh: 0.0, ch: 0.5 }) == Some(90.0) && k.place(1).1 == ZERO);
        let k = b("background-image:url(a.png),url(b.png),url(c.png);background-size:10px,contain;background-position-x:5px;background-position-y:bottom").back.unwrap();
        assert_eq!((k.size(0), k.size(1), k.size(2), k.place(2).clone()), (&BgSize::Fixed(Len::Px(10.0), Len::Auto), &BgSize::Contain, &BgSize::Fixed(Len::Px(10.0), Len::Auto), (Len::Px(5.0), Len::Pct(100.0))));
        // Yazının içine boyanan zemin ve yazı rengindeki alt çizgi
        let s = b("background:linear-gradient(90deg,currentColor,blue) text");
        assert!(s.cut && s.back.is_none() && s.ink.unwrap().stops[0].0 == Rgba(255, 0, 0, 255));
        assert!(!b("background:#fff").pictured() && b("background:red;background:none").bg == CLEAR);
        let l = b("box-shadow:0 0 #0000,0 0 0 0 red,0 2px 4px -1px blue,inset 0 1px red").shadow.unwrap();
        assert_eq!((l.len(), l[2].spread, l[3].inset), (4, -1.0, true));
        // <center> içindeki tablo ortalanır, yazısı soldan başlar
        assert_eq!((of("<center><table><tr><td id=x>", "", "x").align, of("<center><div id=x>", "", "x").mid, of("<div align=center><p style='text-align:left' id=x>", "", "x").mid), (Align::Start, 1, 0));
    }
    #[test]
    fn quotes() {
        let d = crate::html::parse("<q>a</q>", false);
        let c = Cascade::new(Set::new(&[(0, ua(false), "", &[])]).into(), HashMap::new(), Env { rem: 16.0, vw: 1000.0, vh: 700.0, ch: 0.5 });
        let (_, b, a) = c.style(&d, d.find("q").unwrap(), &Style::root());
        assert_eq!((b.unwrap().content_str.as_deref(), a.unwrap().content_str.as_deref()), (Some("“"), Some("”")));
    }
    #[test]
    fn border_kinds() {
        let s = of("<div id=x>", "div{border:2px dashed red;border-left:4px double;border-bottom-style:dotted}", "x");
        assert_eq!((s.bk, s.bs), ([1, 1, 2, 3], [true; 4]));
        assert_eq!(of("<div id=x>", "div{border-style:dotted solid}", "x").bk, [2, 0, 2, 0]);
        assert_eq!(of("<div id=x>", "div{border:1px dashed;border:1px solid}", "x").bk, [0; 4]);
    }
    #[test]
    fn cascade() {
        let s = of("<div class=a style='color:blue'><p id=x class=b>", ".b{color:red!important;margin:1px 2px} p.b{color:green;margin-left:3em;font-size:2em} #x{color:black} div p{padding:var(--k,4px)}", "x");
        assert_eq!((s.color, s.size, s.m[3].clone(), s.m[1].clone(), s.p[0].clone()), (Rgba(255, 0, 0, 255), 32.0, Len::U(3.0, Unit::Em), Len::Px(2.0), Len::Px(4.0)));
        let s = of("<h1 id=x>", "html{font-size:10px} h1{border:solid red;font:italic bold 2em/1.5 'Segoe UI',sans-serif;background:#eee url( a.png ) no-repeat center/cover}", "x");
        assert_eq!((s.size, s.weight, s.italic, s.lh, s.bs[0], s.bw[0], s.bg, s.back.as_ref().unwrap().size(0).clone(), s.back.as_ref().unwrap().rep(0)), (20.0, 700, true, LineH::Num(1.5), true, 3.0, Rgba(238, 238, 238, 255), BgSize::Cover, (false, false)));
        assert_eq!(s.back.unwrap().url().map(|u| &**u), Some("a.png"));
        let s = of("<div id=x>", ":root{--c:#123456;--p:calc(var(--q)*2);--q:5px} div{color:var(--c);width:var(--p);display:grid;grid-template-columns:repeat(2,1fr) minmax(0,3fr);flex:1;grid-area:2/1/3/span 2}", "x");
        assert_eq!((s.color, s.cols.list.len(), s.grow, s.basis.clone()), (Rgba(0x12, 0x34, 0x56, 255), 3, 1.0, Len::Pct(0.0)));
        assert_eq!(s.w.px(16.0, None, Env { rem: 16.0, vw: 0.0, vh: 0.0, ch: 0.5 }), Some(10.0));
        assert_eq!((s.gr.0.at, s.gc.1.span), (Some(2), 2));
        assert_eq!(of("<div style='background:url(https://a.com/b.png?x=1) 10px 0'><b id=x>", "", "x").weight, 700);
        assert_eq!(of("<div id=x style='background:url(https://a.com/b.png?x=1) 10px 0'>", "", "x").back.unwrap().url().map(|u| &**u), Some("https://a.com/b.png?x=1"));
        assert_eq!(marker("lower-roman", 14).as_deref(), Some("xiv."));
        assert_eq!(of("<a href=x><span id=x>", "a{color:red} span{color:inherit;background:linear-gradient(to right,red,blue 80%)}", "x").back.unwrap().grad().unwrap().stops.len(), 2);
    }
}
