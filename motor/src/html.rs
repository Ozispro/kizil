// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! HTML okuyucu. Gerçek sayfalar kurallara uymaz; eksik kapanışları tarayıcıların yaptığı gibi tamamlar.
use crate::dom::{Data, Dom, Id, Ns};
use std::{borrow::Cow, collections::HashMap, sync::OnceLock};

const VOID: [&str; 18] = ["basefont", "bgsound", "frame", "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr", "keygen"];
const MAX_DEPTH: usize = 220;
/// Windows-1252 kalıntıları: `&#128;` ile `&#159;` arası bu harfler demektir (0: olduğu gibi kalır)
const CP1252: [u32; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017D, 0,
    0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

fn entities() -> &'static HashMap<&'static str, (String, bool)> {
    static T: OnceLock<HashMap<&'static str, (String, bool)>> = OnceLock::new();
    T.get_or_init(|| {
        include_str!("../assets/entities.txt")
            .lines()
            .filter_map(|l| {
                let mut p = l.split('\t');
                let (k, v) = (p.next()?, p.next()?);
                Some((k, (v.split(' ').filter_map(|h| char::from_u32(u32::from_str_radix(h, 16).ok()?)).collect(), p.next().is_some())))
            })
            .collect()
    })
}

pub fn unescape(s: &str, attr: bool) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut out = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        out.push_str(&r[..i]);
        r = &r[i + 1..];
        if let Some(n) = r.strip_prefix('#') {
            let (hex, d) = n.strip_prefix(['x', 'X']).map_or((false, n), |d| (true, d));
            let len = d.bytes().take_while(|b| if hex { b.is_ascii_hexdigit() } else { b.is_ascii_digit() }).count();
            if len > 0 {
                // Sığmayan sayı da, yalnızca sıfırlardan oluşan da geçersizdir
                let v = u32::from_str_radix(d[..len].trim_start_matches('0'), if hex { 16 } else { 10 }).unwrap_or(0xFFFD);
                let v = match v {
                    0x80..=0x9F if CP1252[v as usize - 0x80] != 0 => CP1252[v as usize - 0x80],
                    v => v,
                };
                out.push(char::from_u32(v).filter(|c| *c != '\0').unwrap_or('\u{FFFD}'));
                r = d[len..].strip_prefix(';').unwrap_or(&d[len..]);
                continue;
            }
        }
        let len = r.bytes().take(33).take_while(|b| b.is_ascii_alphanumeric()).count();
        let semi = r[len..].starts_with(';');
        if let Some((v, _)) = semi.then(|| entities().get(&r[..len])).flatten() {
            out.push_str(v);
            r = &r[len + 1..];
            continue;
        }
        // Noktalı virgülsüz eski yazımlar (&amp &nbsp gibi); en uzun eşleşme
        let hit = (2..=len).rev().find_map(|n| entities().get(&r[..n]).filter(|e| e.1).map(|e| (n, &e.0)));
        match hit {
            Some((n, v)) if !(attr && (n < len || r[n..].starts_with('='))) => {
                out.push_str(v);
                r = &r[n..];
            }
            _ => out.push('&'),
        }
    }
    out.push_str(r);
    out
}

/// Okunan parçalar
enum Tok<'a> {
    Text(Cow<'a, str>),
    Start(String, Vec<(String, String)>, bool),
    End(String),
    Comment(Cow<'a, str>),
    /// Ad, genel ve sistem kimliği, bozuk mu
    Doctype(String, Option<String>, Option<String>, bool),
    Eof,
}

/// Ağaç kurucunun durakları; adlar HTML standardındakilerin karşılığıdır
#[derive(Clone, Copy, PartialEq, Debug)]
enum At { Initial, BeforeHtml, BeforeHead, Head, HeadNoscript, AfterHead, Body, Table, Caption, Columns, Rows, Row, Cell, Template, AfterBody, Frames, AfterFrames, AfterAll, AfterAllFrames }

/// Açık öğe
#[derive(Clone, Copy)]
struct Open { n: Id, ns: Ns, k: u32 }

// Öğe türlerinin işaretleri
const SPECIAL: u32 = 1;
/// Arama sınırları: genel, liste (`ul ol`), düğme, tablo
const WALL: u32 = 2;
const WALL_LIST: u32 = 4;
const WALL_BUTTON: u32 = 8;
const WALL_TABLE: u32 = 16;
/// Kapanışı yazılmadan kapanabilenler
const LOOSE: u32 = 32;
const HEADING: u32 = 64;
/// İçine doğrudan yazı ve öğe yazılamayan tablo parçaları
const GRID: u32 = 128;
const VOIDS: u32 = 256;

fn kind(ns: Ns, t: &str) -> u32 {
    match ns {
        Ns::Svg => return if matches!(t, "foreignObject" | "desc" | "title") { SPECIAL | WALL } else { 0 },
        Ns::Math => return if matches!(t, "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml") { SPECIAL | WALL } else { 0 },
        Ns::Other => return 0,
        Ns::Html => {}
    }
    match t {
        "table" => SPECIAL | WALL | WALL_TABLE | GRID,
        "html" | "template" => SPECIAL | WALL | WALL_TABLE,
        "td" | "th" | "caption" | "applet" | "marquee" | "object" | "select" => SPECIAL | WALL,
        "tbody" | "tfoot" | "thead" | "tr" => SPECIAL | GRID,
        "ul" | "ol" => SPECIAL | WALL_LIST,
        "button" => SPECIAL | WALL_BUTTON,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => SPECIAL | HEADING,
        "dd" | "dt" | "li" | "p" => SPECIAL | LOOSE,
        "option" | "optgroup" | "rb" | "rp" | "rt" | "rtc" => LOOSE,
        "area" | "base" | "basefont" | "bgsound" | "br" | "col" | "embed" | "frame" | "hr" | "img" | "input" | "keygen" | "link" | "meta" | "param" | "source" | "track" | "wbr" => SPECIAL | VOIDS,
        "address" | "article" | "aside" | "blockquote" | "body" | "center" | "colgroup" | "details" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "form" | "frameset" | "head" | "header"
        | "hgroup" | "iframe" | "listing" | "main" | "menu" | "nav" | "noembed" | "noframes" | "noscript" | "plaintext" | "pre" | "script" | "search" | "section" | "style" | "summary" | "textarea" | "title" | "xmp" => SPECIAL,
        _ => 0,
    }
}
fn formats(t: &str) -> bool { matches!(t, "a" | "b" | "big" | "code" | "em" | "font" | "i" | "nobr" | "s" | "small" | "strike" | "strong" | "tt" | "u") }

/// Okuyucuda küçük harfe çevrilen SVG adlarının asılları
const SVG_TAGS: [&str; 37] = [
    "altGlyph", "altGlyphDef", "altGlyphItem", "animateColor", "animateMotion", "animateTransform", "clipPath", "feBlend", "feColorMatrix", "feComponentTransfer", "feComposite", "feConvolveMatrix", "feDiffuseLighting",
    "feDisplacementMap", "feDistantLight", "feDropShadow", "feFlood", "feFuncA", "feFuncB", "feFuncG", "feFuncR", "feGaussianBlur", "feImage", "feMerge", "feMergeNode", "feMorphology", "feOffset", "fePointLight",
    "feSpecularLighting", "feSpotLight", "feTile", "feTurbulence", "foreignObject", "glyphRef", "linearGradient", "radialGradient", "textPath",
];
const SVG_ATTRS: [&str; 58] = [
    "attributeName", "attributeType", "baseFrequency", "baseProfile", "calcMode", "clipPathUnits", "diffuseConstant", "edgeMode", "filterUnits", "glyphRef", "gradientTransform", "gradientUnits", "kernelMatrix",
    "kernelUnitLength", "keyPoints", "keySplines", "keyTimes", "lengthAdjust", "limitingConeAngle", "markerHeight", "markerUnits", "markerWidth", "maskContentUnits", "maskUnits", "numOctaves", "pathLength",
    "patternContentUnits", "patternTransform", "patternUnits", "pointsAtX", "pointsAtY", "pointsAtZ", "preserveAlpha", "preserveAspectRatio", "primitiveUnits", "refX", "refY", "repeatCount", "repeatDur",
    "requiredExtensions", "requiredFeatures", "specularConstant", "specularExponent", "spreadMethod", "startOffset", "stdDeviation", "stitchTiles", "surfaceScale", "systemLanguage", "tableValues", "targetX", "targetY",
    "textLength", "viewBox", "viewTarget", "xChannelSelector", "yChannelSelector", "zoomAndPan",
];
fn cased(l: &[&'static str], t: &mut String) {
    if let Some(x) = l.iter().find(|x| x.len() == t.len() && x.eq_ignore_ascii_case(t)) { *t = (*x).into() }
}
/// SVG ve MathML içinde yazılınca oradan çıkaran HTML öğeleri
fn escapes(t: &str) -> bool {
    matches!(t, "b" | "big" | "blockquote" | "body" | "br" | "center" | "code" | "dd" | "div" | "dl" | "dt" | "em" | "embed" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "head" | "hr" | "i" | "img" | "li" | "listing"
        | "menu" | "meta" | "nobr" | "ol" | "p" | "pre" | "ruby" | "s" | "small" | "span" | "strong" | "strike" | "sub" | "sup" | "table" | "tt" | "u" | "ul" | "var")
}
/// Biçim listesine giremeyecek kadar derin yerde açılan öğeler yalnızca bunlarda yığına konur: içleri işaretleme değildir
fn raw(t: &str) -> bool { matches!(t, "script" | "style" | "textarea" | "title" | "iframe" | "noembed" | "xmp" | "noframes" | "noscript") }

/// Belge türü eski tarayıcıların kurallarını ister mi?
fn quirky(name: &str, public: Option<&str>, system: Option<&str>) -> bool {
    const OLD: [&str; 24] = [
        "+//silmaril//dtd html pro v0r11 19970101//", "-//as//dtd html 3.0 aswedit + extensions//", "-//advasoft ltd//dtd html 3.0 aswedit + extensions//", "-//ietf//dtd html", "-//metrius//dtd metrius presentational//",
        "-//microsoft//dtd internet explorer", "-//netscape comm. corp.//dtd", "-//o'reilly and associates//dtd html", "-//sq//dtd html 2.0 hotmetal + extensions//", "-//softquad", "-//spyglass//dtd html 2.0 extended//",
        "-//sun microsystems corp.//dtd hotjava", "-//w3c//dtd html 3 1995-03-24//", "-//w3c//dtd html 3.2 draft//", "-//w3c//dtd html 3.2 final//", "-//w3c//dtd html 3.2//", "-//w3c//dtd html 3.2s draft//",
        "-//w3c//dtd html 4.0 frameset//", "-//w3c//dtd html 4.0 transitional//", "-//w3c//dtd html experimental", "-//w3c//dtd w3 html//", "-//w3o//dtd w3 html 3.0//", "-//webtechs//dtd mozilla html", "-//o'reilly",
    ];
    let p = public.unwrap_or("").to_ascii_lowercase();
    name != "html" || matches!(&*p, "-//w3o//dtd w3 html strict 3.0//en//" | "-/w3c/dtd html 4.0 transitional/en" | "html") || OLD.iter().any(|o| p.starts_with(o))
        || system.is_some_and(|s| s.eq_ignore_ascii_case("http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd"))
        || system.is_none() && (p.starts_with("-//w3c//dtd html 4.01 frameset//") || p.starts_with("-//w3c//dtd html 4.01 transitional//"))
}

struct Builder {
    dom: Dom,
    stack: Vec<Open>,
    /// Açık biçim öğeleri (`<b> <i> <a>` …); `None` sınırdır
    marks: Vec<Option<Id>>,
    at: At,
    /// İç içe şablonların durakları
    temps: Vec<At>,
    html: Option<Id>,
    head: Option<Id>,
    body: Option<Id>,
    form: Option<Id>,
    /// Parça okunurken içine yazılacağı öğe
    ctx: Option<(String, Ns, bool)>,
    scripts: bool,
    /// Yorumlar ve çizilmeyen boşluklar da saklanır
    whole: bool,
    /// Yanlış yere yazılan içerik tablonun önüne taşınıyor
    foster: bool,
    /// `<frameset>` hâlâ gövdenin yerini alabilir
    frames: bool,
}

impl Builder {
    fn new(scripts: bool) -> Self {
        Self { dom: Dom::new(), stack: vec![], marks: vec![], at: At::Initial, temps: vec![], html: None, head: None, body: None, form: None, ctx: None, scripts, whole: scripts, foster: false, frames: true }
    }
    fn cur(&self) -> Id { self.stack.last().map_or(0, |o| o.n) }
    fn name(&self, i: usize) -> &str { self.dom.tag(self.stack[i].n) }
    fn is(&self, i: usize, t: &str) -> bool { self.stack[i].ns == Ns::Html && self.name(i) == t }
    /// En içteki açık öğe `t` mi?
    fn on(&self, t: &str) -> bool { !self.stack.is_empty() && self.is(self.stack.len() - 1, t) }
    /// Sınırlara takılmadan ulaşılabilen en yakın açık öğe
    fn reach(&self, wall: u32, f: impl Fn(&str) -> bool) -> Option<usize> {
        for i in (0..self.stack.len()).rev() {
            let o = self.stack[i];
            if o.ns == Ns::Html && f(self.name(i)) { return Some(i) }
            if o.k & wall != 0 { return None }
        }
        None
    }
    fn scope(&self, t: &str) -> bool { self.reach(WALL, |x| x == t).is_some() }
    fn table_scope(&self, t: &str) -> bool { self.reach(WALL_TABLE, |x| x == t).is_some() }
    fn open_at(&self, t: &str) -> Option<usize> { (0..self.stack.len()).rev().find(|i| self.is(*i, t)) }
    /// `t` kapanana dek açık öğeleri kapatır
    fn pop_to(&mut self, t: &str) {
        while !self.stack.is_empty() { let hit = self.on(t); self.stack.pop(); if hit { return } }
    }
    fn pop_while(&mut self, f: impl Fn(&Self) -> bool) { while self.stack.len() > 1 && f(self) { self.stack.pop(); } }
    fn implied(&mut self, but: &str) {
        while let Some(o) = self.stack.last() { if o.k & LOOSE == 0 || self.on(but) { return } self.stack.pop(); }
    }
    fn close_p(&mut self) {
        if self.reach(WALL | WALL_BUTTON, |x| x == "p").is_some() { self.implied("p"); self.pop_to("p") }
    }

    /// Yeni düğümün yeri: (üst öğe, önüne geleceği düğüm)
    fn place(&self, over: Option<Id>) -> (Id, Option<Id>) {
        let to = over.unwrap_or_else(|| self.cur());
        if !self.foster || kind(Ns::Html, self.dom.tag(to)) & GRID == 0 { return (to, None) }
        let table = self.open_at("table");
        if let Some(t) = self.open_at("template").filter(|t| table.is_none_or(|b| *t > b)) { return (self.stack[t].n, None) }
        let Some(t) = table else { return (self.stack[0].n, None) };
        match self.dom.nodes[self.stack[t].n].parent {
            Some(p) => (p, Some(self.stack[t].n)),
            None => (self.stack[t.saturating_sub(1)].n, None),
        }
    }
    fn put(&mut self, n: Id, at: (Id, Option<Id>)) {
        match at { (p, None) => self.dom.append(p, n), (p, b) => self.dom.insert(p, n, b) }
    }
    fn write(&mut self, t: &str) {
        if t.is_empty() || self.dom.full() { return }
        let at = self.place(None);
        if at.0 == 0 { return }
        let kids = &self.dom.nodes[at.0].kids;
        let near = match at.1 { None => kids.last().copied(), Some(b) => kids.iter().rposition(|k| *k == b).and_then(|i| i.checked_sub(1)).map(|i| kids[i]) };
        if let Some(Data::Text(p)) = near.map(|n| &mut self.dom.nodes[n].data) { p.push_str(t); return }
        let n = self.dom.make(Data::Text(t.into()));
        self.put(n, at);
    }
    /// Sayfa yazısı; NUL harfleri atılır
    fn text(&mut self, t: &str) { if t.contains('\0') { self.write(&t.replace('\0', "")) } else { self.write(t) } }
    fn comment(&mut self, t: &str, to: Option<Id>) {
        // Betik çalışmayacaksa yorum bellekte yer tutmasın
        if !self.whole || self.dom.full() { return }
        let t = if t.contains('\0') { t.replace('\0', "\u{fffd}") } else { t.into() };
        let n = self.dom.make(Data::Comment(t));
        let at = to.map_or_else(|| self.place(None), |p| (p, None));
        self.put(n, at);
    }
    /// Öğeyi yerine koyar ve açık bırakır
    fn elem(&mut self, tag: &str, attrs: Vec<(String, String)>, ns: Ns) -> Id {
        let at = self.place(None);
        let n = self.dom.make(Data::Elem { tag: tag.into(), attrs });
        self.dom.nodes[n].ns = ns;
        self.put(n, at);
        // Tabloya sıkışmış formlarda alanlar formun içinde değildir ama ona aittir
        if let Some(f) = self.form.filter(|_| ns == Ns::Html && matches!(tag, "button" | "fieldset" | "input" | "object" | "output" | "select" | "textarea" | "img")) {
            if self.open_at("template").is_none() && !self.stack.iter().any(|o| o.n == f) { self.dom.owners.insert(n, f); }
        }
        // Aşırı iç içe belgeler yerleşimde yığını taşırmasın diye derinlik sınırlıdır
        let k = kind(ns, tag);
        if self.stack.len() < MAX_DEPTH || ns == Ns::Html && raw(tag) { self.stack.push(Open { n, ns, k }) }
        n
    }
    fn html(&mut self, tag: &str, attrs: Vec<(String, String)>) -> Id { self.elem(tag, attrs, Ns::Html) }
    /// Kapanışı olmayan öğe
    fn void(&mut self, tag: &str, attrs: Vec<(String, String)>) {
        let n = self.html(tag, attrs);
        if self.cur() == n { self.stack.pop(); }
    }
    /// Açık öğede olmayan öznitelikleri ekler
    fn merge(&mut self, n: Option<Id>, attrs: Vec<(String, String)>) {
        let Some(n) = n else { return };
        for (k, v) in attrs { if self.dom.attr(n, &k).is_none() { self.dom.set_attr(n, &k, Some(&v)) } }
    }

    // --- Açık biçim öğeleri ---
    fn mark(&mut self, n: Id) {
        if self.cur() != n { return }
        // Birbirinin aynı en çok üç öğe tutulur
        let same: Vec<usize> = (0..self.marks.len()).rev().map_while(|i| self.marks[i].map(|m| (i, m))).filter(|(_, m)| self.twins(*m, n)).map(|x| x.0).collect();
        if same.len() >= 3 { self.marks.remove(same[same.len() - 1]); }
        self.marks.push(Some(n));
    }
    fn twins(&self, a: Id, b: Id) -> bool {
        match (&self.dom.nodes[a].data, &self.dom.nodes[b].data) {
            (Data::Elem { tag: t, attrs: x }, Data::Elem { tag: u, attrs: y }) => t == u && x.len() == y.len() && x.iter().all(|p| y.contains(p)),
            _ => false,
        }
    }
    fn clear_marks(&mut self) { while let Some(m) = self.marks.pop() { if m.is_none() { return } } }
    fn marked(&self, t: &str) -> Option<usize> {
        (0..self.marks.len()).rev().map_while(|i| self.marks[i].map(|m| (i, m))).find(|(_, m)| self.dom.tag(*m) == t).map(|x| x.0)
    }
    /// Blok kapanınca kapanan ama yazıda hâlâ süren biçimleri yeniden açar
    fn revive(&mut self) {
        let open = |s: &Self, i: usize| s.marks[i].is_none_or(|m| s.stack.iter().rev().any(|o| o.n == m));
        if self.marks.is_empty() || open(self, self.marks.len() - 1) { return }
        let mut i = self.marks.len() - 1;
        while i > 0 && !open(self, i - 1) { i -= 1 }
        while i < self.marks.len() && self.stack.len() < MAX_DEPTH && !self.dom.full() {
            let Some(m) = self.marks[i] else { return };
            let Data::Elem { tag, attrs } = self.dom.nodes[m].data.clone() else { return };
            self.marks[i] = Some(self.html(&tag, attrs));
            i += 1;
        }
    }
    /// Yanlış sırada kapanan biçim öğeleri (`<b><p></b></p>`): tarayıcıların ortak "evlat edinme" yöntemi
    fn adopt(&mut self, t: &str) {
        if self.on(t) && !self.marks.contains(&Some(self.cur())) { self.stack.pop(); return }
        for _ in 0..8 {
            let Some(mi) = self.marked(t) else { return self.end_other(t) };
            let fe = self.marks[mi].unwrap_or(0);
            let Some(si) = self.stack.iter().position(|o| o.n == fe) else { self.marks.remove(mi); return };
            if self.stack[si + 1..].iter().any(|o| o.k & WALL != 0) { return }
            let Some(mut fi) = (si + 1..self.stack.len()).find(|i| self.stack[*i].k & SPECIAL != 0) else {
                self.stack.truncate(si);
                self.marks.remove(mi);
                return;
            };
            if self.dom.full() { return }
            let (far, above) = (self.stack[fi].n, self.stack[si.saturating_sub(1)].n);
            let (mut mark, mut last, mut i, mut turn) = (mi, far, fi, 0);
            loop {
                (turn, i) = (turn + 1, i - 1);
                let n = self.stack[i].n;
                if n == fe { break }
                let mut a = self.marks.iter().position(|m| *m == Some(n));
                if let Some(x) = a.filter(|_| turn > 3) { self.marks.remove(x); if x < mark { mark -= 1 } a = None }
                let Some(a) = a else { self.stack.remove(i); fi -= 1; continue };
                let new = self.dom.twin(n);
                (self.marks[a], self.stack[i].n) = (Some(new), new);
                if last == far { mark = a + 1 }
                self.dom.insert(new, last, None);
                last = new;
            }
            let was = std::mem::replace(&mut self.foster, true);
            let at = self.place(Some(above));
            self.foster = was;
            self.dom.insert(at.0, last, at.1);
            let new = self.dom.twin(fe);
            let kids = std::mem::take(&mut self.dom.nodes[far].kids);
            for k in &kids { self.dom.nodes[*k].parent = Some(new) }
            self.dom.nodes[new].kids = kids;
            self.dom.append(far, new);
            if let Some(x) = self.marks.iter().position(|m| *m == Some(fe)) { self.marks.remove(x); if x < mark { mark -= 1 } }
            self.marks.insert(mark.min(self.marks.len()), Some(new));
            let k = self.stack[si].k;
            self.stack.insert(fi + 1, Open { n: new, ns: Ns::Html, k });
            self.stack.remove(si);
        }
    }

    // --- Duraklar ---
    /// Açık öğelere bakıp nerede olduğunu bulur
    fn reset(&mut self) {
        for i in (0..self.stack.len()).rev() {
            let last = i == 0;
            let o = self.stack[i];
            let (t, ns) = match &self.ctx { Some(c) if last => (c.0.clone(), c.1), _ => (self.dom.tag(o.n).to_string(), o.ns) };
            if ns != Ns::Html { if last { self.at = At::Body; return } continue }
            self.at = match &*t {
                "td" | "th" if !last => At::Cell,
                "tr" => At::Row,
                "tbody" | "thead" | "tfoot" => At::Rows,
                "caption" => At::Caption,
                "colgroup" => At::Columns,
                "table" => At::Table,
                "template" => self.temps.last().copied().unwrap_or(At::Body),
                "head" if !last => At::Head,
                "body" => At::Body,
                "frameset" => At::Frames,
                "html" => if self.head.is_none() { At::BeforeHead } else { At::AfterHead },
                _ if last => At::Body,
                _ => continue,
            };
            return;
        }
    }
    /// Parçayı işler; ardından okuyucunun içeriği nasıl okuyacağını söyleyen öğeyi verir
    fn feed(&mut self, mut t: Tok) {
        loop {
            let again = if self.alien(&t) { self.foreign(&mut t) } else { self.step(self.at, &mut t) };
            if !again { return }
        }
    }
    /// SVG ya da MathML içinde mi okunacak?
    fn alien(&self, t: &Tok) -> bool {
        let Some(o) = self.stack.last() else { return false };
        let (name, ns, html) = match &self.ctx {
            Some(c) if self.stack.len() == 1 => (c.0.as_str(), c.1, c.2),
            _ => (self.dom.tag(o.n), o.ns, o.ns == Ns::Math && self.dom.tag(o.n) == "annotation-xml" && self.dom.attr(o.n, "encoding").is_some_and(|e| e.eq_ignore_ascii_case("text/html") || e.eq_ignore_ascii_case("application/xhtml+xml"))),
        };
        if ns == Ns::Html || matches!(t, Tok::Eof) { return false }
        let html = html || ns == Ns::Svg && matches!(name, "foreignObject" | "desc" | "title");
        let math = ns == Ns::Math && matches!(name, "mi" | "mo" | "mn" | "ms" | "mtext");
        match t {
            Tok::Start(n, ..) => !(html || math && !matches!(n.as_str(), "mglyph" | "malignmark") || ns == Ns::Math && name == "annotation-xml" && n == "svg"),
            Tok::Text(_) => !(html || math),
            _ => true,
        }
    }
    fn foreign(&mut self, t: &mut Tok) -> bool {
        match t {
            Tok::Text(x) => {
                if x.bytes().any(|c| !c.is_ascii_whitespace() && c != 0) { self.frames = false }
                if x.contains('\0') { self.write(&x.replace('\0', "\u{fffd}")) } else { self.write(x) }
            }
            Tok::Comment(c) => self.comment(c, None),
            Tok::Start(n, a, shut) => {
                if escapes(n) || n == "font" && a.iter().any(|x| matches!(x.0.as_str(), "color" | "face" | "size")) { return self.leave(t) }
                let ns = match &self.ctx { Some(c) if self.stack.len() == 1 => c.1, _ => self.stack.last().map_or(Ns::Html, |o| o.ns) };
                self.strange(n.clone(), std::mem::take(a), *shut, ns);
            }
            Tok::End(n) => {
                if matches!(n.as_str(), "br" | "p") { return self.leave(t) }
                for i in (1..self.stack.len()).rev() {
                    if self.stack[i].ns == Ns::Html { return self.step(self.at, t) }
                    if self.name(i).eq_ignore_ascii_case(n) { self.stack.truncate(i); return false }
                }
            }
            _ => {}
        }
        false
    }
    /// HTML öğesi görülünce SVG'den çıkar
    fn leave(&mut self, t: &mut Tok) -> bool {
        self.pop_while(|s| {
            let i = s.stack.len() - 1;
            let o = s.stack[i];
            let t = s.name(i);
            o.ns == Ns::Svg && !matches!(t, "foreignObject" | "desc" | "title") || o.ns == Ns::Math && !matches!(t, "mi" | "mo" | "mn" | "ms" | "mtext") && !(t == "annotation-xml" && s.dom.attr(o.n, "encoding").is_some_and(|e| e.eq_ignore_ascii_case("text/html") || e.eq_ignore_ascii_case("application/xhtml+xml")))
        });
        // Kök de yabancıysa (SVG içine yazılan parça) öğe HTML gibi işlenir
        let was = self.ctx.clone().filter(|_| self.stack.len() == 1);
        if was.is_some() { self.ctx = Some(("body".into(), Ns::Html, false)) }
        let again = self.step(self.at, t);
        if was.is_some() { self.ctx = was }
        again
    }
    fn strange(&mut self, mut n: String, mut a: Vec<(String, String)>, shut: bool, ns: Ns) {
        if ns == Ns::Svg { cased(&SVG_TAGS, &mut n); a.iter_mut().for_each(|x| cased(&SVG_ATTRS, &mut x.0)) } else if let Some(x) = a.iter_mut().find(|x| x.0 == "definitionurl") { x.0 = "definitionURL".into() }
        let e = self.elem(&n, a, ns);
        if shut && self.cur() == e { self.stack.pop(); }
    }

    /// Parçayı verilen durağın kurallarıyla işler; `true`: durak değişti, yeniden işlenecek
    fn step(&mut self, at: At, t: &mut Tok) -> bool {
        const NONE: Vec<(String, String)> = vec![];
        match at {
            At::Initial => match t {
                Tok::Text(x) if halves(x).1.is_empty() => false,
                Tok::Comment(c) => { self.comment(c, Some(0)); false }
                Tok::Doctype(n, p, s, bad) => {
                    self.dom.quirks = *bad || quirky(n, p.as_deref(), s.as_deref());
                    self.dom.doctype = Some([std::mem::take(n), p.take().unwrap_or_default(), s.take().unwrap_or_default()]);
                    self.at = At::BeforeHtml;
                    false
                }
                _ => { trim(t); self.dom.quirks = true; self.at = At::BeforeHtml; true }
            },
            At::BeforeHtml => match t {
                Tok::Text(x) if halves(x).1.is_empty() => false,
                Tok::Doctype(..) => false,
                Tok::Comment(c) => { self.comment(c, Some(0)); false }
                Tok::End(n) if !matches!(n.as_str(), "head" | "body" | "html" | "br") => false,
                _ => {
                    trim(t);
                    let own = if let Tok::Start(n, a, _) = t { (n == "html").then(|| std::mem::take(a)) } else { None };
                    let done = own.is_some();
                    self.html = Some(self.html("html", own.unwrap_or(NONE)));
                    self.at = At::BeforeHead;
                    !done
                }
            },
            At::BeforeHead => match t {
                Tok::Text(x) if halves(x).1.is_empty() => false,
                Tok::Doctype(..) => false,
                Tok::Comment(c) => { self.comment(c, None); false }
                Tok::Start(n, ..) if n == "html" => self.step(At::Body, t),
                Tok::End(n) if !matches!(n.as_str(), "head" | "body" | "html" | "br") => false,
                _ => {
                    trim(t);
                    let own = if let Tok::Start(n, a, _) = t { (n == "head").then(|| std::mem::take(a)) } else { None };
                    let done = own.is_some();
                    self.head = Some(self.html("head", own.unwrap_or(NONE)));
                    self.at = At::Head;
                    !done
                }
            },
            At::Head => match t {
                Tok::Text(x) => {
                    let (a, b) = halves(x);
                    if self.whole { self.write(a) }
                    if b.is_empty() { return false }
                    *x = Cow::Owned(b.to_string());
                    self.stack.pop();
                    self.at = At::AfterHead;
                    true
                }
                Tok::Comment(c) => { self.comment(c, None); false }
                Tok::Doctype(..) => false,
                Tok::Start(n, a, _) => match n.as_str() {
                    "html" => self.step(At::Body, t),
                    "base" | "basefont" | "bgsound" | "link" | "meta" => { self.void(n, std::mem::take(a)); false }
                    "noscript" if !self.scripts => { self.html(n, std::mem::take(a)); self.at = At::HeadNoscript; false }
                    "title" | "style" | "script" | "noscript" | "noframes" => { self.html(n, std::mem::take(a)); false }
                    "template" => {
                        self.html(n, std::mem::take(a));
                        self.marks.push(None);
                        (self.frames, self.at) = (false, At::Template);
                        self.temps.push(At::Template);
                        false
                    }
                    "head" => false,
                    _ => { self.stack.pop(); self.at = At::AfterHead; true }
                },
                Tok::End(n) => match n.as_str() {
                    "head" => { self.stack.pop(); self.at = At::AfterHead; false }
                    "body" | "html" | "br" => { self.stack.pop(); self.at = At::AfterHead; true }
                    "template" => {
                        if self.open_at("template").is_none() { return false }
                        while self.stack.last().is_some_and(|o| o.k & (LOOSE | GRID) != 0 && o.ns == Ns::Html && !self.on("table")) || self.on("caption") || self.on("colgroup") || self.on("td") || self.on("th") { self.stack.pop(); }
                        self.pop_to("template");
                        self.clear_marks();
                        self.temps.pop();
                        self.reset();
                        false
                    }
                    _ => false,
                },
                Tok::Eof => { self.stack.pop(); self.at = At::AfterHead; true }
            },
            At::HeadNoscript => match t {
                Tok::Doctype(..) => false,
                Tok::Start(n, ..) if n == "html" => self.step(At::Body, t),
                Tok::End(n) if n == "noscript" => { self.stack.pop(); self.at = At::Head; false }
                Tok::Comment(_) => self.step(At::Head, t),
                Tok::Text(x) if halves(x).1.is_empty() => self.step(At::Head, t),
                Tok::Start(n, ..) if matches!(n.as_str(), "basefont" | "bgsound" | "link" | "meta" | "noframes" | "style") => self.step(At::Head, t),
                Tok::Start(n, ..) if matches!(n.as_str(), "head" | "noscript") => false,
                Tok::End(n) if n != "br" => false,
                _ => { self.stack.pop(); self.at = At::Head; true }
            },
            At::AfterHead => match t {
                Tok::Text(x) if halves(x).1.is_empty() => { if self.whole { self.write(x) } false }
                Tok::Comment(c) => { self.comment(c, None); false }
                Tok::Doctype(..) => false,
                Tok::Start(n, ..) if n == "html" => self.step(At::Body, t),
                Tok::Start(n, a, _) if n == "body" => { self.body = Some(self.html("body", std::mem::take(a))); (self.frames, self.at) = (false, At::Body); false }
                Tok::Start(n, a, _) if n == "frameset" => { self.html("frameset", std::mem::take(a)); self.at = At::Frames; false }
                Tok::Start(n, ..) if matches!(n.as_str(), "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style" | "template" | "title") => {
                    let Some(h) = self.head else { return false };
                    self.stack.push(Open { n: h, ns: Ns::Html, k: SPECIAL });
                    self.step(At::Head, t);
                    if let Some(i) = self.stack.iter().rposition(|o| o.n == h) { self.stack.remove(i); }
                    false
                }
                Tok::End(n) if n == "template" => self.step(At::Head, t),
                Tok::Start(n, ..) if n == "head" => false,
                Tok::End(n) if !matches!(n.as_str(), "body" | "html" | "br") => false,
                _ => {
                    if let Tok::Text(x) = t { let (a, b) = halves(x); if self.whole { self.write(a) } if a.len() > 0 { *x = Cow::Owned(b.to_string()) } }
                    self.body = Some(self.html("body", NONE));
                    self.at = At::Body;
                    true
                }
            },
            At::Body => self.in_body(t),
            At::Table | At::Rows | At::Row if matches!(t, Tok::Text(_)) => {
                let Tok::Text(x) = t else { return false };
                if self.stack.last().is_none_or(|o| o.k & GRID == 0) { return self.step(At::Body, t) }
                if halves(x).1.trim_matches('\0').is_empty() { if self.whole { self.text(x) } return false }
                self.astray(t)
            }
            At::Table => match t {
                Tok::Comment(c) => { self.comment(c, None); false }
                Tok::Doctype(..) => false,
                Tok::Start(n, a, _) => match n.as_str() {
                    "caption" => { self.strip(WALL_TABLE, "table"); self.marks.push(None); self.html(n, std::mem::take(a)); self.at = At::Caption; false }
                    "colgroup" => { self.strip(WALL_TABLE, "table"); self.html(n, std::mem::take(a)); self.at = At::Columns; false }
                    "col" => { self.strip(WALL_TABLE, "table"); self.html("colgroup", NONE); self.at = At::Columns; true }
                    "tbody" | "tfoot" | "thead" => { self.strip(WALL_TABLE, "table"); self.html(n, std::mem::take(a)); self.at = At::Rows; false }
                    // Yazılmasa da satırlar bir <tbody>'nin içindedir
                    "td" | "th" | "tr" => { self.strip(WALL_TABLE, "table"); self.html("tbody", NONE); self.at = At::Rows; true }
                    "table" => { if !self.table_scope("table") { return false } self.pop_to("table"); self.reset(); true }
                    "style" | "script" | "template" => self.step(At::Head, t),
                    "input" if a.iter().any(|x| x.0 == "type" && x.1.eq_ignore_ascii_case("hidden")) => { self.void("input", std::mem::take(a)); false }
                    "form" => {
                        if self.form.is_some() || self.open_at("template").is_some() { return false }
                        self.form = Some(self.html("form", std::mem::take(a)));
                        if self.on("form") { self.stack.pop(); }
                        false
                    }
                    _ => self.astray(t),
                },
                Tok::End(n) => match n.as_str() {
                    "table" => { if self.table_scope("table") { self.pop_to("table"); self.reset() } false }
                    "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => false,
                    "template" => self.step(At::Head, t),
                    _ => self.astray(t),
                },
                _ => self.step(At::Body, t),
            },
            At::Caption => match t {
                Tok::Start(n, ..) if matches!(n.as_str(), "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr") => self.uncaption(),
                Tok::End(n) if n == "caption" => { self.uncaption(); false }
                Tok::End(n) if n == "table" => self.uncaption(),
                Tok::End(n) if matches!(n.as_str(), "body" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr") => false,
                _ => self.step(At::Body, t),
            },
            At::Columns => match t {
                Tok::Text(x) if halves(x).1.is_empty() => { if self.whole { self.write(x) } false }
                Tok::Comment(c) => { self.comment(c, None); false }
                Tok::Doctype(..) => false,
                Tok::Start(n, ..) if n == "html" => self.step(At::Body, t),
                Tok::Start(n, a, _) if n == "col" => { self.void("col", std::mem::take(a)); false }
                Tok::Start(n, ..) | Tok::End(n) if n == "template" => self.step(At::Head, t),
                Tok::End(n) if n == "col" => false,
                Tok::Eof => self.step(At::Body, t),
                _ => {
                    if let Tok::Text(x) = t { let (a, b) = halves(x); if !a.is_empty() { if self.whole { self.write(a) } *x = Cow::Owned(b.to_string()) } }
                    if !self.on("colgroup") {
                        if let Tok::Text(x) = t { let s: String = x.chars().filter(char::is_ascii_whitespace).collect(); self.write(&s) }
                        return false;
                    }
                    self.stack.pop();
                    self.at = At::Table;
                    !matches!(t, Tok::End(n) if n == "colgroup")
                }
            },
            At::Rows => match t {
                Tok::Start(n, a, _) => match n.as_str() {
                    "tr" => { self.strip_rows(); self.html("tr", std::mem::take(a)); self.at = At::Row; false }
                    "td" | "th" => { self.strip_rows(); self.html("tr", NONE); self.at = At::Row; true }
                    "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => self.unrow(),
                    _ => self.step(At::Table, t),
                },
                Tok::End(n) => match n.as_str() {
                    "tbody" | "tfoot" | "thead" => { if self.table_scope(n) { self.strip_rows(); self.stack.pop(); self.at = At::Table } false }
                    "table" => self.unrow(),
                    "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" | "tr" => false,
                    _ => self.step(At::Table, t),
                },
                _ => self.step(At::Table, t),
            },
            At::Row => match t {
                Tok::Start(n, a, _) => match n.as_str() {
                    "td" | "th" => { self.strip(WALL_TABLE, "tr"); self.html(n, std::mem::take(a)); self.at = At::Cell; self.marks.push(None); false }
                    "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => self.uncell_row(),
                    _ => self.step(At::Table, t),
                },
                Tok::End(n) => match n.as_str() {
                    "tr" => { self.uncell_row(); false }
                    "table" => self.uncell_row(),
                    "tbody" | "tfoot" | "thead" => if self.table_scope(n) { self.uncell_row() } else { false },
                    "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" => false,
                    _ => self.step(At::Table, t),
                },
                _ => self.step(At::Table, t),
            },
            At::Cell => match t {
                Tok::Start(n, ..) if matches!(n.as_str(), "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr") => self.uncell(),
                Tok::End(n) => match n.as_str() {
                    "td" | "th" => { if self.table_scope(n) { self.implied(""); self.pop_to(n); self.clear_marks(); self.at = At::Row } false }
                    "body" | "caption" | "col" | "colgroup" | "html" => false,
                    "table" | "tbody" | "tfoot" | "thead" | "tr" => if self.table_scope(n) { self.uncell() } else { false },
                    _ => self.step(At::Body, t),
                },
                _ => self.step(At::Body, t),
            },
            At::Template => match t {
                Tok::Start(n, ..) => {
                    let to = match n.as_str() {
                        "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style" | "template" | "title" => return self.step(At::Head, t),
                        "caption" | "colgroup" | "tbody" | "tfoot" | "thead" => At::Table,
                        "col" => At::Columns,
                        "tr" => At::Rows,
                        "td" | "th" => At::Row,
                        _ => At::Body,
                    };
                    self.temps.pop();
                    self.temps.push(to);
                    self.at = to;
                    true
                }
                Tok::End(n) => if n == "template" { self.step(At::Head, t) } else { false },
                Tok::Eof => {
                    if self.open_at("template").is_none() { return false }
                    self.pop_to("template");
                    self.clear_marks();
                    self.temps.pop();
                    self.reset();
                    true
                }
                _ => self.step(At::Body, t),
            },
            At::AfterBody => match t {
                Tok::Text(x) if halves(x).1.is_empty() => self.step(At::Body, t),
                Tok::Comment(c) => { let h = self.stack.first().map(|o| o.n); self.comment(c, h); false }
                Tok::Doctype(..) | Tok::Eof => false,
                Tok::Start(n, ..) if n == "html" => self.step(At::Body, t),
                Tok::End(n) if n == "html" => { if self.ctx.is_none() { self.at = At::AfterAll } false }
                _ => { self.at = At::Body; true }
            },
            At::AfterAll => match t {
                Tok::Text(x) if halves(x).1.is_empty() => self.step(At::Body, t),
                Tok::Comment(c) => { self.comment(c, Some(0)); false }
                Tok::Doctype(..) | Tok::Eof => false,
                Tok::Start(n, ..) if n == "html" => self.step(At::Body, t),
                _ => { self.at = At::Body; true }
            },
            At::Frames | At::AfterFrames | At::AfterAllFrames => match t {
                Tok::Text(x) => { let s: String = x.chars().filter(char::is_ascii_whitespace).collect(); if self.whole { self.write(&s) } false }
                Tok::Comment(c) => { self.comment(c, (at == At::AfterAllFrames).then_some(0)); false }
                Tok::Start(n, a, _) => match n.as_str() {
                    "html" => self.step(At::Body, t),
                    "noframes" => self.step(At::Head, t),
                    "frameset" if at == At::Frames => { self.html(n, std::mem::take(a)); false }
                    "frame" if at == At::Frames => { self.void(n, std::mem::take(a)); false }
                    _ => false,
                },
                Tok::End(n) => {
                    if n == "frameset" && at == At::Frames && self.stack.len() > 1 {
                        self.stack.pop();
                        if self.ctx.is_none() && !self.on("frameset") { self.at = At::AfterFrames }
                    } else if n == "html" && at == At::AfterFrames { self.at = At::AfterAllFrames }
                    false
                }
                _ => false,
            },
        }
    }
    /// Tablonun içine yazılmış ama oraya ait olmayan içerik tablonun önüne geçer
    fn astray(&mut self, t: &mut Tok) -> bool {
        self.foster = true;
        let r = self.step(At::Body, t);
        self.foster = false;
        r
    }
    fn strip(&mut self, wall: u32, t: &str) { self.pop_while(|s| s.stack.last().is_some_and(|o| o.k & wall == 0) && !s.on(t)) }
    fn strip_rows(&mut self) { self.pop_while(|s| s.stack.last().is_some_and(|o| o.k & WALL_TABLE == 0 || s.on("table")) && !s.on("tbody") && !s.on("thead") && !s.on("tfoot")) }
    fn uncaption(&mut self) -> bool {
        if !self.table_scope("caption") { return false }
        self.implied("");
        self.pop_to("caption");
        self.clear_marks();
        self.at = At::Table;
        true
    }
    fn unrow(&mut self) -> bool {
        if !["tbody", "thead", "tfoot"].iter().any(|t| self.table_scope(t)) { return false }
        self.strip_rows();
        self.stack.pop();
        self.at = At::Table;
        true
    }
    fn uncell_row(&mut self) -> bool {
        if !self.table_scope("tr") { return false }
        self.strip(WALL_TABLE, "tr");
        self.stack.pop();
        self.at = At::Rows;
        true
    }
    fn uncell(&mut self) -> bool {
        let Some(i) = self.reach(WALL_TABLE, |x| matches!(x, "td" | "th")) else { return false };
        self.stack.truncate(i);
        self.clear_marks();
        self.at = At::Row;
        true
    }

    fn in_body(&mut self, t: &mut Tok) -> bool {
        match t {
            Tok::Text(x) => {
                if x.bytes().all(|c| c == 0) { return false }
                self.revive();
                self.text(x);
                if self.frames && !x.bytes().all(|c| c.is_ascii_whitespace() || c == 0) { self.frames = false }
                false
            }
            Tok::Comment(c) => { self.comment(c, None); false }
            Tok::Doctype(..) => false,
            Tok::Eof => if self.temps.is_empty() { false } else { self.step(At::Template, t) },
            Tok::Start(n, a, shut) => { let (n, a) = (std::mem::take(n), std::mem::take(a)); self.start(n, a, *shut) }
            Tok::End(n) => { let n = std::mem::take(n); self.end(&n, t) }
        }
    }
    fn start(&mut self, n: String, a: Vec<(String, String)>, shut: bool) -> bool {
        match n.as_str() {
            "html" => { if self.open_at("template").is_none() { self.merge(self.stack.first().map(|o| o.n), a) } }
            "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style" | "template" | "title" => { self.step(At::Head, &mut Tok::Start(n, a, shut)); }
            "body" => {
                if self.stack.len() < 2 || !self.is(1, "body") || self.open_at("template").is_some() { return false }
                self.frames = false;
                self.merge(Some(self.stack[1].n), a);
            }
            "frameset" => {
                if self.stack.len() < 2 || !self.is(1, "body") || !self.frames { return false }
                self.dom.detach(self.stack[1].n);
                self.body = None;
                self.stack.truncate(1);
                self.html("frameset", a);
                self.at = At::Frames;
            }
            "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dialog" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "header" | "hgroup" | "main" | "menu" | "nav" | "ol" | "p"
            | "search" | "section" | "summary" | "ul" => { self.close_p(); self.html(&n, a); }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.close_p();
                if self.stack.last().is_some_and(|o| o.k & HEADING != 0) { self.stack.pop(); }
                self.html(&n, a);
            }
            "pre" | "listing" => { self.close_p(); self.html(&n, a); self.frames = false; }
            "form" => {
                let inner = self.open_at("template").is_some();
                if self.form.is_some() && !inner { return false }
                self.close_p();
                let f = self.html("form", a);
                if !inner { self.form = Some(f) }
            }
            "li" | "dd" | "dt" => {
                self.frames = false;
                for i in (0..self.stack.len()).rev() {
                    let x = self.name(i).to_string();
                    if self.stack[i].ns == Ns::Html && if n == "li" { x == "li" } else { matches!(&*x, "dd" | "dt") } { self.implied(&x); self.pop_to(&x); break }
                    if self.stack[i].k & SPECIAL != 0 && !matches!(&*x, "address" | "div" | "p") { break }
                }
                self.close_p();
                self.html(&n, a);
            }
            "plaintext" => { self.close_p(); self.html(&n, a); }
            "button" => {
                if self.scope("button") { self.implied(""); self.pop_to("button") }
                self.revive();
                self.html(&n, a);
                self.frames = false;
            }
            "a" => {
                if let Some(i) = self.marked("a") {
                    let old = self.marks[i];
                    self.adopt("a");
                    if let Some(i) = self.marks.iter().position(|m| *m == old) { self.marks.remove(i); }
                    if let Some(i) = self.stack.iter().position(|o| Some(o.n) == old) { self.stack.remove(i); }
                }
                self.revive();
                let e = self.html(&n, a);
                self.mark(e);
            }
            "nobr" => {
                self.revive();
                if self.scope("nobr") { self.adopt("nobr"); self.revive() }
                let e = self.html(&n, a);
                self.mark(e);
            }
            t if formats(t) => { self.revive(); let e = self.html(&n, a); self.mark(e); }
            "applet" | "marquee" | "object" => { self.revive(); self.html(&n, a); self.marks.push(None); self.frames = false; }
            "table" => {
                if !self.dom.quirks { self.close_p() }
                self.html(&n, a);
                (self.frames, self.at) = (false, At::Table);
            }
            "area" | "br" | "embed" | "img" | "keygen" | "wbr" => { self.revive(); self.void(&n, a); self.frames = false; }
            "image" => return self.start("img".into(), a, shut),
            "input" => {
                if self.scope("select") { self.pop_to("select") }
                self.revive();
                if !a.iter().any(|x| x.0 == "type" && x.1.eq_ignore_ascii_case("hidden")) { self.frames = false }
                self.void(&n, a);
            }
            "param" | "source" | "track" => self.void(&n, a),
            "hr" => {
                self.close_p();
                if self.scope("select") { self.implied("") }
                self.void(&n, a);
                self.frames = false;
            }
            "textarea" => { self.html(&n, a); self.frames = false; }
            "xmp" => { self.close_p(); self.revive(); self.frames = false; self.html(&n, a); }
            "iframe" => { self.frames = false; self.html(&n, a); }
            "noembed" => { self.html(&n, a); }
            "noscript" if self.scripts => { self.html(&n, a); }
            "select" => {
                if self.ctx.as_ref().is_some_and(|c| c.0 == "select") { return false }
                if self.scope("select") { self.pop_to("select"); return false }
                self.revive();
                self.html(&n, a);
                self.frames = false;
            }
            "option" => {
                if self.scope("select") { self.implied("optgroup") } else if self.on("option") { self.stack.pop(); }
                self.revive();
                self.html(&n, a);
            }
            "optgroup" => {
                if self.scope("select") { self.implied("") } else if self.on("option") { self.stack.pop(); }
                self.revive();
                self.html(&n, a);
            }
            "rb" | "rtc" => { if self.scope("ruby") { self.implied("") } self.html(&n, a); }
            "rp" | "rt" => { if self.scope("ruby") { self.implied("rtc") } self.html(&n, a); }
            "math" => { self.revive(); self.strange(n, a, shut, Ns::Math); }
            "svg" => { self.revive(); self.strange(n, a, shut, Ns::Svg); }
            "caption" | "col" | "colgroup" | "frame" | "head" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {}
            _ => { self.revive(); self.html(&n, a); }
        }
        false
    }
    fn end(&mut self, n: &str, t: &mut Tok) -> bool {
        match n {
            "template" => return self.step(At::Head, &mut Tok::End(n.into())),
            "body" | "html" => {
                if !self.scope("body") { return false }
                self.at = At::AfterBody;
                if n == "html" { *t = Tok::End(n.into()); return true }
            }
            "address" | "article" | "aside" | "blockquote" | "button" | "center" | "details" | "dialog" | "dir" | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "header" | "hgroup" | "listing" | "main" | "menu" | "nav"
            | "ol" | "pre" | "search" | "section" | "select" | "summary" | "ul" => if self.scope(n) { self.implied(""); self.pop_to(n) },
            "form" => {
                if self.open_at("template").is_some() { if self.scope("form") { self.implied(""); self.pop_to("form") } return false }
                let Some(f) = self.form.take() else { return false };
                let Some(i) = self.stack.iter().rposition(|o| o.n == f) else { return false };
                if self.stack[i + 1..].iter().any(|o| o.k & WALL != 0) { return false }
                self.implied("");
                if let Some(i) = self.stack.iter().rposition(|o| o.n == f) { self.stack.remove(i); }
            }
            "p" => {
                if self.reach(WALL | WALL_BUTTON, |x| x == "p").is_none() { self.html("p", vec![]); }
                self.implied("p");
                self.pop_to("p");
            }
            "li" => if self.reach(WALL | WALL_LIST, |x| x == "li").is_some() { self.implied("li"); self.pop_to("li") },
            "dd" | "dt" => if self.scope(n) { self.implied(n); self.pop_to(n) },
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => if let Some(i) = self.reach(WALL, |x| kind(Ns::Html, x) & HEADING != 0) { self.stack.truncate(i) },
            t if formats(t) => self.adopt(t),
            "applet" | "marquee" | "object" => if self.scope(n) { self.implied(""); self.pop_to(n); self.clear_marks() },
            "br" => return self.start("br".into(), vec![], false),
            _ => self.end_other(n),
        }
        false
    }
    fn end_other(&mut self, n: &str) {
        for i in (1..self.stack.len()).rev() {
            if self.is(i, n) { self.stack.truncate(i); return }
            if self.stack[i].k & SPECIAL != 0 { return }
        }
    }
}
/// Baştaki boşluğu atar
fn trim(t: &mut Tok) { if let Tok::Text(x) = t { let (a, b) = halves(x); if !a.is_empty() { *x = Cow::Owned(b.to_string()) } } }
/// Baştaki boşluklar ve gerisi
fn halves(x: &str) -> (&str, &str) { x.split_at(x.len() - x.trim_start_matches(|c: char| c.is_ascii_whitespace()).len()) }

/// `scripts`: betikler çalışacaksa `<noscript>` içeriği atlanır.
pub fn parse(src: &str, scripts: bool) -> Dom { read(src, scripts, scripts) }
fn read(src: &str, scripts: bool, whole: bool) -> Dom {
    let mut b = Builder::new(scripts);
    b.whole = whole;
    run(&mut b, src);
    b.feed(Tok::Eof);
    // Yer kalmadan kesilen belgede de gövde bulunur
    for t in ["head", "body"] { if b.dom.find(t).is_none() && (t == "head" || b.dom.find("frameset").is_none()) { let (n, h) = (b.dom.make(Data::Elem { tag: t.into(), attrs: vec![] }), b.html.unwrap_or(0)); b.dom.append(h, n) } }
    b.dom
}

/// Okunan ağacı sayfanınkine taşır
fn copy(from: &mut Dom, n: Id, to: &mut Dom, p: Id, depth: usize, twin: &mut HashMap<Id, Id>) {
    for k in std::mem::take(&mut from.nodes[n].kids) {
        if to.full() || depth > MAX_DEPTH {
            return;
        }
        let x = to.make(std::mem::replace(&mut from.nodes[k].data, Data::Doc));
        to.nodes[x].ns = from.nodes[k].ns;
        if !from.owners.is_empty() { twin.insert(k, x); }
        if depth == 0 { to.append(p, x) } else { to.graft(p, x) }
        copy(from, k, to, x, depth + 1, twin);
    }
}
/// Ayrı bir belge okur ve `into` parçasına koyar (DOMParser)
pub fn parse_page(dom: &mut Dom, into: Id, src: &str) -> (bool, Option<[String; 3]>) {
    let mut d = read(src, false, true);
    let mut twin = HashMap::new();
    copy(&mut d, 0, dom, into, 0, &mut twin);
    for (e, f) in &d.owners { if let (Some(e), Some(f)) = (twin.get(e), twin.get(f)) { dom.owners.insert(*e, *f); } }
    (d.quirks, d.doctype)
}

/// XML okur; bozuksa `false`
pub fn parse_xml(dom: &mut Dom, into: Id, src: &str) -> bool {
    let named = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || matches!(c, ':' | '_' | '-' | '.' | '\u{b7}')) && !s.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '.'));
    // Açık öğeler: düğüm ve o adın çocuklarda geçerli olan ad alanları
    let mut open: Vec<(Id, Vec<(String, Ns)>)> = vec![(into, vec![])];
    let (mut r, mut rooted) = (src.trim_start_matches('\u{feff}'), false);
    while !r.is_empty() {
        if dom.full() { return false }
        let at = open[open.len() - 1].0;
        let lt = r.find('<').unwrap_or(r.len());
        if lt > 0 {
            let t = &r[..lt];
            if open.len() > 1 {
                let t = unescape(t, false);
                match dom.nodes[at].kids.last().copied().map(|k| (k, &dom.nodes[k].data)) { Some((k, Data::Text(o))) => { let o = format!("{o}{t}"); dom.nodes[k].data = Data::Text(o) } _ => { let n = dom.make(Data::Text(t)); dom.graft(at, n) } }
            } else if !t.trim().is_empty() { return false }
            r = &r[lt..];
            continue;
        }
        let skip = |a: &str, z: &str| r.strip_prefix(a).map(|x| x.find(z).map(|i| (&x[..i], &x[i + z.len()..])));
        if let Some(x) = skip("<!--", "-->") {
            let Some((c, rest)) = x else { return false };
            let n = dom.make(Data::Comment(c.into()));
            dom.graft(at, n);
            r = rest;
        } else if let Some(x) = skip("<![CDATA[", "]]>") {
            let Some((c, rest)) = x.filter(|_| open.len() > 1) else { return false };
            let n = dom.make(Data::Text(c.into()));
            dom.graft(at, n);
            r = rest;
        } else if let Some(x) = skip("<?", "?>") {
            let Some((_, rest)) = x else { return false };
            r = rest;
        } else if r.starts_with("<!") {
            // Belge türü; içindeki tanımlar okunmaz
            let (mut deep, mut end) = (0, None);
            for (i, c) in r.char_indices() { match c { '[' => deep += 1, ']' => deep -= 1, '>' if deep <= 0 => { end = Some(i + 1); break } _ => {} } }
            let Some(e) = end.filter(|_| !rooted) else { return false };
            r = &r[e..];
        } else if let Some(x) = skip("</", ">") {
            let Some((name, rest)) = x else { return false };
            if open.len() < 2 || dom.tag(at) != name.trim_end() { return false }
            open.pop();
            r = rest;
        } else {
            let len = r[1..].find(|c: char| c.is_ascii_whitespace() || matches!(c, '>' | '/')).unwrap_or(r.len() - 1);
            let name = &r[1..1 + len];
            if !named(name) || open.len() == 1 && rooted { return false }
            r = &r[1 + len..];
            let (mut attrs, mut spaces): (Vec<(String, String)>, _) = (vec![], open[open.len() - 1].1.clone());
            let shut = loop {
                let t = r.trim_start();
                if let Some(x) = t.strip_prefix("/>") { r = x; break true }
                if let Some(x) = t.strip_prefix('>') { r = x; break false }
                let Some((k, v)) = t.split_once('=') else { return false };
                let (k, v) = (k.trim_end(), v.trim_start());
                let Some(q) = v.chars().next().filter(|c| matches!(c, '"' | '\'')) else { return false };
                let Some(e) = v[1..].find(q) else { return false };
                if !named(k) || attrs.iter().any(|a| a.0 == k) || v[1..1 + e].contains('<') { return false }
                let val = unescape(&v[1..1 + e], true);
                if let Some(p) = k.strip_prefix("xmlns").filter(|p| p.is_empty() || p.starts_with(':')) {
                    let ns = match &*val { "http://www.w3.org/1999/xhtml" => Ns::Html, "http://www.w3.org/2000/svg" => Ns::Svg, "http://www.w3.org/1998/Math/MathML" => Ns::Math, _ => Ns::Other };
                    spaces.push((p.trim_start_matches(':').into(), ns));
                }
                attrs.push((k.into(), val));
                r = &v[e + 2..];
            };
            let prefix = name.split_once(':').map_or("", |p| p.0);
            let ns = spaces.iter().rev().find(|s| s.0 == prefix).map_or(Ns::Other, |s| s.1);
            let n = dom.make(Data::Elem { tag: name.into(), attrs });
            dom.nodes[n].ns = ns;
            dom.graft(at, n);
            rooted = true;
            if !shut { if open.len() > MAX_DEPTH { return false } open.push((n, spaces)) }
        }
    }
    rooted && open.len() == 1
}

/// XML olarak gelen sayfa. XHTML ise aynı belgenin HTML yazılışı: `<div/>` ve `<script src="…"/>` orada kapanmış sayılır.
/// Değilse belgenin ağacı (haber akışı, site haritası). Bozuk XML için `None`
pub fn from_xml(src: &str) -> Option<String> {
    let mut d = Dom::new();
    if !parse_xml(&mut d, 0, src) { return None }
    let root = d.elem_kids(0).next()?;
    let mut o = String::new();
    if d.nodes[root].ns == Ns::Html && d.tag(root) == "html" {
        o.push_str("<!DOCTYPE html>");
        write(&d, root, &mut o, 0);
        return Some(o);
    }
    o.push_str("<!DOCTYPE html><style>body{font:14px/1.5 monospace;margin:12px}details,div{margin-left:18px}summary{margin-left:-18px}i{font-style:normal;color:#a33}b{font-weight:400;color:#36c}s{text-decoration:none;color:#777}</style>");
    twig(&d, root, &mut o, 0);
    Some(o)
}
fn twig(d: &Dom, n: Id, o: &mut String, depth: usize) {
    use crate::page::html_escape as esc;
    if o.len() > 8 << 20 || depth > MAX_DEPTH { return }
    match &d.nodes[n].data {
        Data::Text(t) if !t.trim().is_empty() => *o += &format!("<div>{}</div>", esc(t.trim())),
        Data::Comment(c) => *o += &format!("<div><s>&lt;!--{}--&gt;</s></div>", esc(c)),
        Data::Elem { tag, attrs } => {
            let head = format!("<i>&lt;{}</i>{}", esc(tag), attrs.iter().map(|(k, v)| format!(" <b>{}</b>=\"{}\"", esc(k), esc(v))).collect::<String>());
            let end = format!("<i>&lt;/{}&gt;</i>", esc(tag));
            let kids = &d.nodes[n].kids;
            let only = if let [k] = kids[..] { if let Data::Text(t) = &d.nodes[k].data { Some(t) } else { None } } else { None };
            if kids.is_empty() { *o += &format!("<div>{head}<i>/&gt;</i></div>") }
            else if let Some(t) = only { *o += &format!("<div>{head}<i>&gt;</i>{}{end}</div>", esc(t)) }
            else {
                *o += &format!("<details open><summary>{head}<i>&gt;</i></summary>");
                for k in kids { twig(d, *k, o, depth + 1) }
                *o += &format!("<span style=\"margin-left:-18px\">{end}</span></details>");
            }
        }
        _ => {}
    }
}

/// innerHTML için: `into` altına ekler.
pub fn parse_into(dom: &mut Dom, into: Id, src: &str) {
    // Bu öğelerin içi işaretleme değildir
    let tag = dom.tag(into);
    let ns = dom.nodes[into].ns;
    if ns == Ns::Html && (raw(tag) || tag == "plaintext") {
        let t = if matches!(tag, "textarea" | "title") { unescape(src, false) } else { src.to_string() };
        if !t.is_empty() {
            let n = dom.make(Data::Text(t));
            dom.append(into, n);
        }
        return;
    }
    let mut b = Builder::new(true);
    let root = b.html("html", vec![]);
    b.html = Some(root);
    b.dom.quirks = dom.quirks;
    let html = ns == Ns::Math && tag == "annotation-xml" && dom.attr(into, "encoding").is_some_and(|e| e.eq_ignore_ascii_case("text/html") || e.eq_ignore_ascii_case("application/xhtml+xml"));
    let tag = if tag.starts_with('#') && dom.inside.values().any(|v| *v == into) { "template" } else { tag };
    b.ctx = Some((if tag.is_empty() || tag.starts_with('#') { "body".into() } else { tag.into() }, ns, html));
    if tag == "template" && ns == Ns::Html { b.temps.push(At::Template) }
    b.reset();
    // Formun içine yazılan parçada ikinci form açılmaz
    if dom.up(into, |d, n| d.tag(n) == "form").is_some() { b.form = Some(root) }
    run(&mut b, src);
    b.feed(Tok::Eof);
    let mut twin = HashMap::new();
    copy(&mut b.dom, root, dom, into, 0, &mut twin);
    for (e, f) in &b.dom.owners { if let (Some(e), Some(f)) = (twin.get(e), twin.get(f)) { dom.owners.insert(*e, *f); } }
}

/// innerHTML / outerHTML
pub fn write(d: &Dom, n: Id, o: &mut String, depth: usize) {
    let esc = |s: &str, q: bool| { let s = s.replace('&', "&amp;").replace('\u{a0}', "&nbsp;"); if q { s.replace('"', "&quot;") } else { s.replace('<', "&lt;").replace('>', "&gt;") } };
    match &d.nodes[n].data {
        Data::Text(t) => {
            let raw = d.nodes[n].parent.is_some_and(|p| d.nodes[p].ns == Ns::Html && matches!(d.tag(p), "script" | "style" | "noscript" | "iframe" | "xmp" | "noembed" | "noframes" | "plaintext"));
            if raw { o.push_str(t) } else { o.push_str(&esc(t, false)) }
        }
        Data::Comment(t) => { o.push_str("<!--"); o.push_str(t); o.push_str("-->") }
        Data::Doc => d.nodes[n].kids.iter().for_each(|k| write(d, *k, o, depth + 1)),
        Data::Elem { tag, attrs } if depth <= crate::dom::DEEPEST => {
            let frag = tag.starts_with('#');
            if !frag {
                o.push('<');
                o.push_str(tag);
                for (k, v) in attrs { o.push_str(&format!(" {k}=\"{}\"", esc(v, true))) }
                o.push('>');
            }
            if d.nodes[n].ns == Ns::Html && VOID.contains(&tag.as_str()) { return }
            d.nodes[d.inside.get(&n).copied().unwrap_or(n)].kids.iter().for_each(|k| write(d, *k, o, depth + 1));
            if !frag { o.push_str(&format!("</{tag}>")) }
        }
        _ => {}
    }
}

/// Betiğin bittiği yer: `<!--` içinde açılan `<script>`, kendi kapanışıyla eşleşir
fn script_end(src: &str, from: usize) -> usize {
    let by = src.as_bytes();
    let tag = |x: usize, t: &[u8]| by.len() > x + t.len() && by[x..x + t.len()].eq_ignore_ascii_case(t) && (by[x + t.len()].is_ascii_whitespace() || matches!(by[x + t.len()], b'/' | b'>'));
    let (mut j, mut hidden, mut twice) = (from, false, false);
    while let Some(x) = src.get(j..).and_then(|r| r.find(['<', if hidden { '-' } else { '<' }])).map(|x| x + j) {
        j = x + 1;
        if by[x] == b'-' { if by[x..].starts_with(b"-->") { (hidden, twice, j) = (false, false, x + 3) } continue }
        if tag(x, b"</script") { if !twice { return x } twice = false; j = x + 9 }
        else if hidden && tag(x, b"<script") { twice = true; j = x + 8 }
        else if !hidden && by[x..].starts_with(b"<!--") { (hidden, j) = (true, x + 2) }
    }
    by.len()
}

fn run(b: &mut Builder, src: &str) {
    // Satır sonları tek türe iner
    let src = &*if src.contains('\r') { Cow::Owned(src.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(src) };
    let by = src.as_bytes();
    let (mut i, mut text) = (0, Cow::Borrowed(""));
    let more = |t: &mut Cow<str>, s: &str| if !s.is_empty() { t.to_mut().push_str(s) };
    while i < by.len() && !b.dom.full() {
        // Etiketle bölünmeyen yazı tek parçadır
        let lt = src[i..].find('<').map_or(by.len(), |x| x + i);
        let next = by.get(lt + 1).copied().unwrap_or(0);
        let part = if src[i..lt].contains('&') { Cow::Owned(unescape(&src[i..lt], false)) } else { Cow::Borrowed(&src[i..lt]) };
        if text.is_empty() { text = part } else { more(&mut text, &part) }
        i = lt;
        if lt >= by.len() { break }
        if !(next.is_ascii_alphabetic() || matches!(next, b'!' | b'?') || next == b'/' && by.len() > lt + 2) {
            more(&mut text, "<");
            i += 1;
            continue;
        }
        if src[i..].starts_with("</>") { i += 3; continue }
        if !text.is_empty() { b.feed(Tok::Text(std::mem::take(&mut text))) }
        if src[i..].starts_with("<!--") {
            // `<!-->` ve `<!--->` boş yorumdur, sonraki `-->` aranmaz
            let r = &src[i + 4..];
            let (len, all) = if r.starts_with('>') { (0, 1) } else if r.starts_with("->") { (0, 2) } else {
                let (a, z) = (r.find("-->"), r.find("--!>"));
                match (a, z) {
                    (Some(a), z) if z.is_none_or(|z| a < z) => (a, a + 3),
                    (_, Some(z)) => (z, z + 4),
                    _ => { let t = r.strip_suffix("--!").or(r.strip_suffix("--")).or(r.strip_suffix('-')).unwrap_or(r); (t.len(), r.len()) }
                }
            };
            b.feed(Tok::Comment(Cow::Borrowed(&r[..len])));
            i += 4 + all;
            continue;
        }
        if next == b'!' && by.len() >= i + 9 && by[i + 2..i + 9].eq_ignore_ascii_case(b"doctype") {
            let to = src[i..].find('>').map_or(by.len(), |x| i + x);
            b.feed(doctype(&src[i + 9..to], to == by.len()));
            i = (to + 1).min(by.len());
            continue;
        }
        if src[i..].starts_with("<![CDATA[") && (match &b.ctx { Some(c) if b.stack.len() == 1 => c.1, _ => b.stack.last().map_or(Ns::Html, |o| o.ns) }) != Ns::Html {
            let r = &src[i + 9..];
            let n = r.find("]]>");
            b.feed(Tok::Text(Cow::Borrowed(&r[..n.unwrap_or(r.len())])));
            i += 9 + n.map_or(r.len(), |n| n + 3);
            continue;
        }
        if matches!(next, b'!' | b'?') || next == b'/' && !by[i + 2].is_ascii_alphabetic() {
            let from = i + if next == b'?' { 1 } else { 2 };
            let to = src[i..].find('>').map_or(by.len(), |x| i + x);
            b.feed(Tok::Comment(Cow::Borrowed(&src[from..to])));
            i = (to + 1).min(by.len());
            continue;
        }
        let close = next == b'/';
        let start = i + 1 + close as usize;
        let len = by[start..].iter().take_while(|c| !c.is_ascii_whitespace() && **c != b'>' && **c != b'/').count();
        let mut name = src[start..start + len].to_ascii_lowercase();
        if name.contains('\0') { name = name.replace('\0', "\u{fffd}") }
        // Yarım kalan son etiket atılır
        let Some((attrs, shut, end)) = attributes(src, start + len) else { return };
        i = end;
        if close { b.feed(Tok::End(name)); continue }
        let was = b.cur();
        b.feed(Tok::Start(name.clone(), attrs, shut));
        let Some(o) = b.stack.last().copied().filter(|o| o.n != was && o.ns == Ns::Html && b.dom.tag(o.n) == name && b.dom.nodes[o.n].kids.is_empty()) else { continue };
        // Bu öğelerin hemen ardındaki satır sonu içerikten sayılmaz
        if matches!(name.as_str(), "pre" | "listing" | "textarea") && by.get(i) == Some(&b'\n') { i += 1 }
        // İçi işaretleme olarak okunmayan öğeler
        if !(raw(&name) || name == "plaintext") || name == "noscript" && !b.scripts { continue }
        let stop = match name.as_str() {
            "plaintext" => by.len(),
            "script" => script_end(src, i),
            _ => {
                let low = format!("</{name}");
                let mut j = i;
                loop {
                    match src[j..].find("</").map(|x| x + j) {
                        None => break by.len(),
                        // `</titles>` başlığı kapatmaz
                        Some(x) if by.len() > x + low.len() && by[x..x + low.len()].eq_ignore_ascii_case(low.as_bytes()) && (by[x + low.len()].is_ascii_whitespace() || matches!(by[x + low.len()], b'/' | b'>')) => break x,
                        Some(x) => j = x + 2,
                    }
                }
            }
        };
        let t = &src[i..stop];
        let mut t = if matches!(name.as_str(), "textarea" | "title") { unescape(t, false) } else { t.to_string() };
        if t.contains('\0') { t = t.replace('\0', "\u{fffd}") }
        if !t.is_empty() { let n = b.dom.make(Data::Text(t)); b.dom.append(o.n, n) }
        b.stack.pop();
        i = if stop < by.len() { attributes(src, stop + 2 + name.len()).map_or(by.len(), |x| x.2) } else { stop };
    }
    if !text.is_empty() { b.feed(Tok::Text(text)) }
}

/// `<!DOCTYPE` ardından gelenler
fn doctype(r: &str, cut: bool) -> Tok<'static> {
    let r = r.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (name, r) = r.split_at(r.find(|c: char| c.is_ascii_whitespace()).unwrap_or(r.len()));
    let name = name.to_ascii_lowercase();
    let r = r.trim_matches(|c: char| c.is_ascii_whitespace());
    // Tırnaklı kimlik: (kimlik, gerisi, kapandı mı)
    let id = |r: &str| -> Option<(String, String, bool)> {
        let r = r.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let q = r.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let e = r[1..].find(q);
        Some((r[1..].get(..e.unwrap_or(r.len() - 1))?.into(), e.map_or("", |e| &r[e + 2..]).into(), e.is_some()))
    };
    let mut bad = cut || name.is_empty();
    let (mut public, mut system) = (None, None);
    let word = r.get(..6).unwrap_or("").to_ascii_lowercase();
    if word == "public" {
        match id(&r[6..]) {
            Some((p, rest, shut)) => {
                (public, bad) = (Some(p), bad || !shut);
                match id(&rest) { Some((s, _, shut)) => (system, bad) = (Some(s), bad || !shut), None => bad |= !rest.trim().is_empty() }
            }
            None => bad = true,
        }
    } else if word == "system" {
        match id(&r[6..]) { Some((s, _, shut)) => (system, bad) = (Some(s), bad || !shut), None => bad = true }
    } else { bad |= !r.is_empty() }
    Tok::Doctype(name, public, system, bad)
}

/// Etiketin öznitelikleri, `/>` ile bitip bitmediği ve bittiği yer; belge ortasında kesildiyse `None`
fn attributes(src: &str, mut i: usize) -> Option<(Vec<(String, String)>, bool, usize)> {
    let by = src.as_bytes();
    let mut out: Vec<(String, String)> = vec![];
    let mut selfclose = false;
    loop {
        while i < by.len() && (by[i].is_ascii_whitespace() || by[i] == b'/') {
            selfclose = by[i] == b'/';
            i += 1;
        }
        if i >= by.len() { return None }
        if by[i] == b'>' { return Some((out, selfclose, i + 1)) }
        selfclose = false;
        let s = i;
        i += 1;
        while i < by.len() && !by[i].is_ascii_whitespace() && !matches!(by[i], b'=' | b'>' | b'/') { i += 1 }
        let mut name = src[s..i].to_ascii_lowercase();
        if name.contains('\0') { name = name.replace('\0', "\u{fffd}") }
        while i < by.len() && by[i].is_ascii_whitespace() { i += 1 }
        let mut val = "";
        if i < by.len() && by[i] == b'=' {
            i += 1;
            while i < by.len() && by[i].is_ascii_whitespace() { i += 1 }
            if i < by.len() && matches!(by[i], b'"' | b'\'') {
                let q = by[i] as char;
                let e = i + 1 + src[i + 1..].find(q)?;
                val = &src[i + 1..e];
                i = e + 1;
            } else {
                let s = i;
                while i < by.len() && !by[i].is_ascii_whitespace() && by[i] != b'>' { i += 1 }
                val = &src[s..i];
            }
        }
        if out.len() < 200 && !out.iter().any(|a| a.0 == name) {
            let v = unescape(val, true);
            out.push((name, if v.contains('\0') { v.replace('\0', "\u{fffd}") } else { v }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn show(d: &Dom, n: Id) -> String {
        match &d.nodes[n].data {
            Data::Text(t) => t.clone(),
            Data::Comment(_) => String::new(),
            Data::Doc => d.nodes[n].kids.iter().map(|k| show(d, *k)).collect(),
            Data::Elem { tag, .. } => format!("<{tag}>{}</{tag}>", d.nodes[n].kids.iter().map(|k| show(d, *k)).collect::<String>()),
        }
    }
    fn body(s: &str) -> String {
        let d = parse(s, false);
        d.nodes[d.find("body").unwrap()].kids.iter().map(|k| show(&d, *k)).collect()
    }
    #[test]
    fn tree() {
        assert_eq!(body("<p>bir<p>iki<div>x</div>"), "<p>bir</p><p>iki</p><div>x</div>");
        assert_eq!(body("<ul><li>a<li>b<ul><li>c</ul><li>d</ul>"), "<ul><li>a</li><li>b<ul><li>c</li></ul></li><li>d</li></ul>");
        assert_eq!(body("<table><td>1<td>2<tr><td>3</table>son"), "<table><tbody><tr><td>1</td><td>2</td></tr><tr><td>3</td></tr></tbody></table>son");
        assert_eq!(body("<table>kaçak<tr><td>x</table>"), "kaçak<table><tbody><tr><td>x</td></tr></tbody></table>");
        assert_eq!(body("a < b && c &lt; d &amp;&copy;&#8364;&#x41; &ampx &notit;"), "a < b && c < d &©€A &x ¬it;");
        assert_eq!(body("y<script>if(a<b)'</p>'</script>x"), "y<script>if(a<b)'</p>'</script>x");
        assert_eq!(body("<!-- <p> --><a href=x>1<a>2</a></div></b>"), "<a>1</a><a>2</a>");
        let d = parse("<title>A &amp; B</title><meta charset=utf-8><body class=k><input DISABLED value='a\"b'>", false);
        assert_eq!(d.text(d.find("title").unwrap()), "A & B");
        assert_eq!(d.attr(d.find("body").unwrap(), "class"), Some("k"));
        let i = d.find("input").unwrap();
        assert_eq!((d.attr(i, "disabled"), d.attr(i, "value")), (Some(""), Some("a\"b")));
        assert!(body("<svg viewBox='0 0 1 1'><path d=x /><g/></svg>y").contains("<path></path><g></g></svg>y"));
    }
    #[test]
    fn numeric_entities() {
        assert_eq!(body("&#132;x&#148; &#138;&#154;&#156;&#159;&#x8c;"), "„x” ŠšœŸŒ");
        assert_eq!(body("&#0000000065;&#x000000000041;&#0;&#99999999999;"), "AA\u{FFFD}\u{FFFD}");
    }
    #[test]
    fn empty_comments() {
        assert_eq!(body("a<!-->b<!-- x -->c"), "abc");
        assert_eq!(body("a<!--->b<!---->c<!-- -- > -->d"), "abcd");
    }
    #[test]
    fn comments_stay_put() {
        let full = |s: &str| { let (d, mut o) = (parse(s, true), String::new()); write(&d, 0, &mut o, 0); o };
        let s = "<!--$--><html lang=\"tr\"><!--a--><head><!--b--><title>x</title><!--c--></head><!--d--><body><!--e--><p>y<!--f--></p></body><!--g--></html><!--/$-->";
        assert_eq!(full(&format!("<!doctype html>{s}")), s);
        assert_eq!(full("<p>x</p><!--a-->"), "<html><head></head><body><p>x</p><!--a--></body></html>");
        assert_eq!(full("<body>x</body></html><p>y</p><!--a-->"), "<html><head></head><body>x<p>y</p><!--a--></body></html>");
    }
    #[test]
    fn raw_text_end() {
        assert_eq!(body("<textarea>a</textareas>b</textarea>c"), "<textarea>a</textareas>b</textarea>c");
        assert_eq!(body("w<script>'</scripts>'</SCRIPT >x<textarea>y</textarea/>z"), "w<script>'</scripts>'</script>x<textarea>y</textarea>z");
    }
    #[test]
    fn hostile() {
        for s in ["<", "</", "<a", "<a b", "<a b=", "<a b='", "<!--", "<!", "&#", "&#x110000;", "&", "<script>", "</script", "<table><tr", "\u{0}<p\u{fffd}ş="] {
            parse(s, true);
            parse(s, false);
        }
        let deep = "<div>".repeat(50_000) + "x";
        let d = parse(&deep, false);
        let mut n = 0;
        let mut at = d.nodes.len() - 1;
        while let Some(p) = d.nodes[at].parent {
            at = p;
            n += 1;
        }
        assert!(n <= MAX_DEPTH + 5);
        assert!(parse(&"<b>".repeat(400_000), false).nodes.len() <= crate::dom::MAX_NODES + 5);
    }
}
