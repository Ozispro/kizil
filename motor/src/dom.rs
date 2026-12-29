// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Belge ağacı. Düğümler tek bir dizide durur; işaretçi yerine sıra numarası kullanılır,
//! böylece serbest bırakılmış belleğe erişim (tarayıcı açıklarının en yaygın türü) baştan mümkün olmaz.
use std::collections::{HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

pub type Id = usize;
/// Öğenin ad alanı
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Ns { #[default] Html, Svg, Math, Other }
/// Gölge kökünün etiketi. Üst düğümü ev sahibidir, ama onun çocukları arasında yer almaz.
pub const SHADE: &str = "#gölge";

#[derive(Debug, Clone)]
pub enum Data {
    Doc,
    Elem { tag: String, attrs: Vec<(String, String)> },
    Text(String),
    /// Çizilmez; ama Lit, Vue ve React gibi kitaplıklar yerlerini yorumlarla işaretler
    Comment(String),
}

/// Bir düğümün çocuk listesi. Liste her değiştiğinde başka hiçbir listenin taşımadığı bir damga alır: damgası aynı olan liste aynıdır,
/// betiğin elindeki `childNodes` ve `children` baştan kurulmadan kullanılır
#[derive(Debug, Clone)]
pub struct Kids { list: Vec<Id>, stamp: u64 }

fn stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Kids { pub fn stamp(&self) -> u64 { self.stamp } }
impl Default for Kids { fn default() -> Self { Kids { list: vec![], stamp: stamp() } } }
impl Deref for Kids { type Target = Vec<Id>; fn deref(&self) -> &Vec<Id> { &self.list } }
impl DerefMut for Kids { fn deref_mut(&mut self) -> &mut Vec<Id> { self.stamp = stamp(); &mut self.list } }
impl IntoIterator for Kids { type Item = Id; type IntoIter = std::vec::IntoIter<Id>; fn into_iter(self) -> Self::IntoIter { self.list.into_iter() } }
impl<'a> IntoIterator for &'a Kids { type Item = &'a Id; type IntoIter = std::slice::Iter<'a, Id>; fn into_iter(self) -> Self::IntoIter { self.list.iter() } }

#[derive(Debug, Clone)]
pub struct Node {
    pub parent: Option<Id>,
    pub kids: Kids,
    pub data: Data,
    pub ns: Ns,
}

/// Okuma modundaki bölümlerin türleri
pub const HEAD: u8 = 0;
pub const SMALL: u8 = 1;
pub const TEXT: u8 = 2;
pub const ITEM: u8 = 3;
pub const QUOTE: u8 = 4;
pub const CODE: u8 = 5;
pub const PICTURE: u8 = 6;

#[derive(Debug, Clone)]
pub struct Dom {
    pub nodes: Vec<Node>,
    /// Yeniden kullanılacak boş yerler
    free: Vec<Id>,
    /// Ev sahibi → gölge kökü
    pub shades: HashMap<Id, Id>,
    /// `<template>` → betiğin aldığı içeriğinin durduğu parça
    pub inside: HashMap<Id, Id>,
    /// Özel öğelerin kurulmadığı parçalar: şablon içerikleri, yan belgeler
    pub calm: HashSet<Id>,
    /// Tam ekran gösterilen öğe
    pub full: Option<Id>,
    /// Üst katman: açık popover'lar ve kipli (modal) pencereler, açılış sırasıyla (öğe, kipli mi)
    pub tops: Vec<(Id, bool)>,
    /// Farenin üstünde durduğu öğe ve üstündekiler (`:hover`)
    pub hot: Vec<Id>,
    /// Odaktaki öğe ve üstündekiler (`:focus`, `:focus-within`)
    pub near: Vec<Id>,
    /// Adresin `#` ile gösterdiği öğenin kimliği (`:target`)
    pub aim: Option<Id>,
    /// Kullanıcının ya da betiğin değiştirdiği alanların değerleri; kutularda "1" işaretli, "0" boş
    pub vals: HashMap<Id, String>,
    /// Formun içinde durmayan ama okunurken ona bağlanan alanlar (`<table><form><tr><td><input>`)
    pub owners: HashMap<Id, Id>,
    /// Belge türü: ad, genel ve sistem kimliği
    pub doctype: Option<[String; 3]>,
    /// Belge türü yok ya da çok eski: eski tarayıcıların kuralları geçer
    pub quirks: bool,
    pub log: Log,
    /// Öğelere verilmiş bütün `name` değerleri; silinenler de kalır
    pub names: HashSet<String>,
    /// Kimlik → onu bir ara taşımış öğeler; hâlâ taşıyıp taşımadığına bakılırken karar verilir
    ids: HashMap<String, Vec<Id>>,
    /// Ağaç, sınıf ya da kimlik her değiştiğinde artar
    pub ver: u64,
}

/// Son yerleşimden bu yana değişenler: yerleşim yalnızca bunların dokunduğu yeri yeniden hesaplar
#[derive(Debug, Clone, Default)]
pub struct Log {
    /// (düğüm, öznitelik) → ilk eski değeri
    pub attrs: HashMap<(Id, String), Option<String>>,
    /// Çocukları değişen düğümler
    pub kids: HashSet<Id>,
    /// Yeni eklenen ya da yeri değişen düğümler
    pub fresh: HashSet<Id>,
    /// Yazısı değişen düğümler
    pub texts: HashSet<Id>,
    /// Belge baştan hesaplanacak
    pub all: bool,
}
impl Log {
    /// Tutulamayacak kadar çok değişiklik, belgenin tamamı demektir
    fn full(&mut self) -> bool {
        if !self.all && self.attrs.len() + self.kids.len() + self.fresh.len() + self.texts.len() > 60_000 { *self = Log { all: true, ..Log::default() } }
        self.all
    }
}

pub const MAX_NODES: usize = 250_000;
pub const DEEPEST: usize = 260;

fn has_id(n: &Node, k: &str) -> bool { matches!(&n.data, Data::Elem { attrs, .. } if attrs.iter().any(|a| a.0 == "id" && a.1 == k)) }

impl Dom {
    pub fn new() -> Self {
        Self { nodes: vec![Node { parent: None, kids: Kids::default(), data: Data::Doc, ns: Ns::Html }], free: vec![], shades: HashMap::new(), inside: HashMap::new(), calm: HashSet::new(), full: None, tops: vec![], hot: vec![], near: vec![], aim: None, vals: HashMap::new(), owners: HashMap::new(), doctype: None, quirks: false, log: Log { all: true, ..Log::default() }, names: HashSet::new(), ids: HashMap::new(), ver: 0 }
    }
    pub fn make(&mut self, data: Data) -> Id {
        let i = self.free.pop().unwrap_or(self.nodes.len());
        if let Data::Elem { attrs, .. } = &data { for a in attrs { match a.0.as_str() { "name" => self.name(&a.1), "id" => self.known(&a.1, i), _ => {} } } }
        let n = Node { parent: None, kids: Kids::default(), data, ns: Ns::Html };
        if i < self.nodes.len() { self.nodes[i] = n } else { self.nodes.push(n) }
        i
    }
    fn known(&mut self, k: &str, n: Id) {
        let Some(l) = self.ids.get_mut(k) else { self.ids.insert(k.into(), vec![n]); return };
        if l.len() >= 16 && l.len().is_power_of_two() { let nodes = &self.nodes; l.retain(|x| has_id(&nodes[*x], k)) }
        if l.last() != Some(&n) && (l.len() > 64 || !l.contains(&n)) { l.push(n) }
    }
    fn name(&mut self, v: &str) { if !self.names.contains(v) { self.names.insert(v.into()); } }
    /// Düğümün çocuksuz eşi
    pub fn twin(&mut self, n: Id) -> Id {
        let r = self.make(self.nodes[n].data.clone());
        self.nodes[r].ns = self.nodes[n].ns;
        r
    }
    pub fn full(&self) -> bool {
        self.nodes.len() - self.free.len() >= MAX_NODES
    }
    /// Belgeden çıkmış, kimsenin elinde olmayan alt ağacın yerini geri kazanır
    pub fn release(&mut self, n: Id, gone: &mut dyn FnMut(Id)) {
        let mut l = vec![];
        self.deep(n, &mut |_, x| { l.push(x); true });
        for x in l {
            gone(x);
            self.shades.remove(&x);
            self.inside.remove(&x);
            self.owners.remove(&x);
            self.calm.remove(&x);
            self.tops.retain(|t| t.0 != x);
            self.nodes[x] = Node { parent: None, kids: Kids::default(), data: Data::Text(String::new()), ns: Ns::Html };
            self.free.push(x);
        }
    }
    pub fn live(&self, mut n: Id) -> bool {
        while let Some(p) = self.nodes[n].parent { n = p }
        n == 0
    }
    /// Kökten düğüme sıra numaraları: belge sırası karşılaştırması için
    pub fn path(&self, mut n: Id) -> Vec<usize> {
        let mut v = vec![];
        while let Some(p) = self.nodes[n].parent {
            v.push(self.nodes[p].kids.iter().position(|k| *k == n).unwrap_or(0));
            n = p;
        }
        v.push(n);
        v.reverse();
        v
    }
    /// `n`, `p` altına girerse derinlik sınırı aşılır mı? (Yerleşim özyinelemelidir.)
    pub fn fits(&self, p: Id, n: Id) -> bool {
        let (mut up, mut a) = (0, p);
        while let Some(x) = self.nodes[a].parent { (a, up) = (x, up + 1) }
        let (mut st, mut most) = (vec![(n, 1)], 0);
        while let Some((x, d)) = st.pop() {
            most = most.max(d);
            st.extend(self.nodes[x].kids.iter().map(|k| (*k, d + 1)));
        }
        up + most <= DEEPEST
    }
    pub fn copy(&mut self, n: Id, deep: bool) -> Option<Id> {
        if self.full() { return None }
        let r = self.twin(n);
        let mut st = if deep { vec![(n, r)] } else { vec![] };
        while let Some((from, to)) = st.pop() {
            for k in self.nodes[self.inside.get(&from).copied().unwrap_or(from)].kids.clone() {
                if self.full() { return None }
                let x = self.twin(k);
                self.graft(to, x);
                st.push((k, x));
            }
        }
        Some(r)
    }
    pub fn detach(&mut self, n: Id) {
        if let Some(p) = self.nodes[n].parent.take() {
            self.nodes[p].kids.retain(|k| *k != n);
            self.ver += 1;
            if !self.log.full() { self.log.kids.insert(p); }
        }
    }
    /// `n`, `p` altına girdi
    fn moved(&mut self, p: Id, n: Id) {
        self.ver += 1;
        if !self.log.full() { self.log.kids.insert(p); self.log.fresh.insert(n); }
    }
    pub fn set_text(&mut self, n: Id, t: String) {
        if let Data::Text(x) | Data::Comment(x) = &mut self.nodes[n].data {
            *x = t;
            if !self.log.full() { self.log.texts.insert(n); }
        }
    }
    /// Döngü oluşturacak eklemeyi reddeder.
    pub fn insert(&mut self, parent: Id, n: Id, before: Option<Id>) {
        let mut a = Some(parent);
        while let Some(x) = a {
            if x == n {
                return;
            }
            a = self.nodes[x].parent;
        }
        self.detach(n);
        let kids = &mut self.nodes[parent].kids;
        let at = before.and_then(|b| kids.iter().position(|k| *k == b)).unwrap_or(kids.len());
        kids.insert(at, n);
        self.nodes[n].parent = Some(parent);
        self.moved(parent, n);
    }
    pub fn append(&mut self, parent: Id, n: Id) {
        self.graft(parent, n);
        self.moved(parent, n);
    }
    /// Kendisi de yeni olan bir ağaca düğüm ekler: ağacın kökü bildirildiği için ayrıca bildirilmez
    pub fn graft(&mut self, parent: Id, n: Id) {
        self.nodes[parent].kids.push(n);
        self.nodes[n].parent = Some(parent);
    }
    pub fn tag(&self, n: Id) -> &str {
        match &self.nodes[n].data {
            Data::Elem { tag, .. } => tag,
            _ => "",
        }
    }
    pub fn is_elem(&self, n: Id) -> bool {
        matches!(self.nodes[n].data, Data::Elem { .. })
    }
    pub fn attr(&self, n: Id, name: &str) -> Option<&str> {
        match &self.nodes[n].data {
            Data::Elem { attrs, .. } => attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str()),
            _ => None,
        }
    }
    pub fn set_attr(&mut self, n: Id, name: &str, v: Option<&str>) {
        if matches!(name, "class" | "id") { self.ver += 1 }
        match (name, v) { ("name", Some(v)) => self.name(v), ("id", Some(v)) => self.known(v, n), _ => {} }
        if !self.log.full() {
            let old = self.attr(n, name).map(String::from);
            self.log.attrs.entry((n, name.into())).or_insert(old);
        }
        if let Data::Elem { attrs, .. } = &mut self.nodes[n].data {
            attrs.retain(|a| a.0 != name || v.is_some());
            if let Some(v) = v {
                match attrs.iter_mut().find(|a| a.0 == name) {
                    Some(a) => a.1 = v.into(),
                    None => attrs.push((name.into(), v.into())),
                }
            }
        }
    }
    /// Öğenin öznitelikle yazılmayan bir hâli değişti (`:hover`, `:focus`, `:checked`): ona bakan kurallar yeniden aranır
    pub fn mood(&mut self, n: Id, what: &str) {
        if n < self.nodes.len() && !self.log.full() { self.log.attrs.entry((n, what.into())).or_insert(Some(String::new())); }
    }
    /// Alanın bağlı olduğu form: `form` özniteliği, içinde durduğu ya da okunurken bağlandığı
    pub fn owner(&self, n: Id) -> Option<Id> {
        if let Some(f) = self.attr(n, "form").filter(|_| !matches!(self.tag(n), "option" | "optgroup" | "label" | "legend")) { return self.by_id(f).filter(|f| self.tag(*f) == "form") }
        self.up(n, |d, x| d.tag(x) == "form").or_else(|| self.owners.get(&n).copied().filter(|f| self.tag(*f) == "form" && self.live(*f)))
    }
    /// Formun alanları, belge sırasıyla
    pub fn members(&self, f: Id) -> Vec<Id> {
        let listed = |d: &Dom, x: Id| matches!(d.tag(x), "button" | "fieldset" | "input" | "object" | "output" | "select" | "textarea");
        let mut l = vec![];
        self.walk(f, &mut |d, x| { if listed(d, x) && (d.attr(x, "form").is_none() || d.owner(x) == Some(f)) { l.push(x) } true });
        let mut far: Vec<Id> = self.owners.iter().filter(|(n, x)| **x == f && self.owner(**n) == Some(f) && !l.contains(n) && self.live(**n)).map(|x| *x.0).collect();
        if let Some(id) = self.attr(f, "id").filter(|i| !i.is_empty()) { self.walk(0, &mut |d, x| { if d.attr(x, "form") == Some(id) && listed(d, x) && !l.contains(&x) && !far.contains(&x) { far.push(x) } true }) }
        if !far.is_empty() { l.extend(far); l.sort_by_cached_key(|n| self.path(*n)); }
        l
    }
    /// Seçim kutusunun seçenekleri. İçine betikle konmuş başka bir kutununkiler ona aittir
    pub fn options(&self, s: Id) -> Vec<Id> {
        let mut l = vec![];
        self.walk(s, &mut |d, x| { if d.tag(x) == "option" { l.push(x) } x == s || d.tag(x) != "select" });
        l
    }
    /// Açılır kutu değil, satırları görünen liste mi?
    pub fn rows(&self, s: Id) -> Option<usize> {
        let many = self.attr(s, "multiple").is_some();
        let n = self.attr(s, "size").and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| *n > 0).unwrap_or(if many { 4 } else { 1 });
        (many || n > 1).then_some(n)
    }
    /// Seçili seçenekler. Tekli açılır kutuda hiçbiri seçilmediyse ilk açık olan geçerlidir
    pub fn picked(&self, s: Id) -> Vec<Id> {
        let l = self.options(s);
        let on = |x: &Id| self.vals.get(x).map_or_else(|| self.attr(*x, "selected").is_some(), |v| v == "1");
        if self.tag(s) == "option" { return Some(s).filter(on).into_iter().collect() }
        if self.attr(s, "multiple").is_some() { return l.into_iter().filter(on).collect() }
        if let Some(x) = l.iter().rev().find(|x| on(x)) { return vec![*x] }
        // Betik olmayan bir değer verdiyse, seçenekler değişene dek boş kalır
        if self.rows(s).is_some() || self.vals.get(&s).is_some_and(|v| *v == l.len().to_string()) { return vec![] }
        l.iter().find(|x| self.attr(**x, "disabled").is_none() && !self.nodes[**x].parent.is_some_and(|p| self.tag(p) == "optgroup" && self.attr(p, "disabled").is_some())).copied().into_iter().collect()
    }
    /// Seçeneğin listede görünen yazısı
    pub fn caption(&self, o: Id) -> String {
        self.attr(o, "label").filter(|l| !l.is_empty()).map(String::from).unwrap_or_else(|| self.text(o)).split_whitespace().collect::<Vec<_>>().join(" ")
    }
    /// Alan kurallarına uyuyor mu; denetlenmeyen öğede `None`
    pub fn sound(&self, n: Id) -> Option<bool> { crate::css::sound(self, n) }
    /// Öğe ve üstündekiler, içten dışa
    pub fn line(&self, n: Option<Id>) -> Vec<Id> {
        let (mut l, mut x) = (vec![], n.filter(|n| *n < self.nodes.len()));
        while let Some(i) = x { if self.is_elem(i) { l.push(i) } x = self.over(i); }
        l
    }
    /// Alanın şimdiki değeri değişti; `None`: ilk hâline döndü
    pub fn fill(&mut self, n: Id, v: Option<String>) {
        if self.vals.get(&n) == v.as_ref() { return }
        match v { Some(v) => { self.vals.insert(n, v); } None => { self.vals.remove(&n); } }
        // Formun ve alan kümesinin geçerliliği içindekilere, seçeneğin hâli listesine bağlıdır
        for i in self.line(Some(n)) { if i == n || matches!(self.tag(i), "form" | "fieldset") { self.mood(i, ":value") } }
        if matches!(self.tag(n), "select" | "option") { if let Some(s) = self.up(n, |d, x| d.tag(x) == "select") { self.mood(s, "selected") } }
    }
    pub fn text(&self, n: Id) -> String {
        let mut out = String::new();
        self.walk(n, &mut |d, x| {
            if let Data::Text(t) = &d.nodes[x].data {
                out.push_str(t);
            }
            true
        });
        out
    }
    /// Betiğin `innerText` ile aldığı yazı: betik, biçim ve gizli bölümler okunmaz, bloklar ayrı satıra düşer
    pub fn shown(&self, n: Id) -> String {
        const MUTE: [&str; 15] = ["script", "style", "noscript", "template", "head", "title", "textarea", "select", "iframe", "svg", "canvas", "video", "audio", "object", "datalist"];
        const ROWS: [&str; 33] = ["address", "article", "aside", "blockquote", "dd", "details", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "main", "nav", "ol", "pre", "section", "summary", "table", "tr", "ul", "body"];
        enum Step { In(Id, bool), Gap(usize), Tab }
        let style = |x: Id, k: &str, v: &str| self.attr(x, "style").is_some_and(|s| s.split(';').any(|d| d.split_once(':').is_some_and(|(a, b)| a.trim().eq_ignore_ascii_case(k) && b.trim().starts_with(v))));
        let raw = |x: Id| self.tag(x) == "pre" || style(x, "white-space", "pre");
        let mut up = Some(n);
        let pre = loop { match up { Some(x) if raw(x) => break true, Some(x) => up = self.nodes[x].parent, None => break false } };
        let (mut out, mut gap) = (String::new(), 0);
        let mut put = |gap: &mut usize, t: &str| {
            let t = if *gap > 0 || out.is_empty() || out.ends_with([' ', '\n']) { t.trim_start_matches(' ') } else { t };
            if t.is_empty() { return }
            if *gap > 0 && !out.is_empty() { out.truncate(out.trim_end_matches(' ').len()); for _ in 0..*gap { out.push('\n') } }
            *gap = 0;
            out.push_str(t);
        };
        let mut st: Vec<Step> = self.nodes[n].kids.iter().rev().map(|k| Step::In(*k, pre)).collect();
        while let Some(s) = st.pop() {
            match s {
                Step::Gap(g) => gap = gap.max(g),
                Step::Tab => put(&mut gap, "\t"),
                Step::In(x, pre) => match &self.nodes[x].data {
                    Data::Text(t) if pre => put(&mut gap, t),
                    Data::Text(t) => {
                        let mut one = String::with_capacity(t.len());
                        for c in t.chars() { if !c.is_ascii_whitespace() { one.push(c) } else if !one.ends_with(' ') { one.push(' ') } }
                        put(&mut gap, &one)
                    }
                    Data::Elem { tag, .. } if !MUTE.contains(&tag.as_str()) && self.attr(x, "hidden").is_none() && !style(x, "display", "none") => {
                        if tag == "br" { put(&mut gap, "\n"); continue }
                        let b = if tag == "p" { 2 } else { ROWS.contains(&tag.as_str()) as usize };
                        if b > 0 { gap = gap.max(b); st.push(Step::Gap(b)) } else if matches!(tag.as_str(), "td" | "th") { st.push(Step::Tab) }
                        let pre = pre || raw(x);
                        st.extend(self.nodes[x].kids.iter().rev().map(|k| Step::In(*k, pre)));
                    }
                    _ => {}
                },
            }
        }
        out.truncate(out.trim_end_matches(' ').len());
        out
    }
    /// Sayfanın asıl yazısı: başlığı ve sırayla bölümleri (tür, yazı). Yazı bulunamazsa bölüm yoktur.
    /// En çok paragraf yazısı taşıyan öğe aranır; paragrafın uzunluğu üst öğelerine azalarak eklenir
    pub fn article(&self) -> (String, Vec<(u8, String)>) {
        const SKIP: [&str; 20] = ["nav", "aside", "footer", "form", "script", "style", "noscript", "template", "button", "select", "textarea", "iframe", "svg", "canvas", "video", "audio", "object", "input", "dialog", "head"];
        let one = |n: Id| self.shown(n).split_whitespace().collect::<Vec<_>>().join(" ");
        let gone = |n: Id| SKIP.contains(&self.tag(n)) || self.attr(n, "hidden").is_some() || self.attr(n, "aria-hidden") == Some("true") || matches!(self.attr(n, "role"), Some("navigation" | "banner" | "complementary" | "contentinfo"));
        let mut score: HashMap<Id, f32> = HashMap::new();
        let mut first = None;
        self.walk(0, &mut |d, n| {
            if n != 0 && gone(n) { return false }
            if d.tag(n) == "h1" && first.is_none() { first = Some(one(n)).filter(|t| !t.is_empty()) }
            if d.tag(n) != "p" { return true }
            let len = one(n).chars().count();
            let (mut up, mut share) = (d.nodes[n].parent, 1.0);
            while let Some(x) = up.filter(|_| len >= 40 && share > 0.2) {
                *score.entry(x).or_default() += len as f32 * share;
                (up, share) = (d.nodes[x].parent, share / 2.0);
            }
            false
        });
        let title = first.or_else(|| self.find("title").map(|n| one(n))).unwrap_or_default();
        // Eşitlikte belgede önce gelen seçilir
        let Some(best) = score.into_iter().filter(|s| s.1 >= 200.0).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|s| s.0) else { return (title, vec![]) };
        let (mut out, mut size) = (vec![], 0);
        self.walk(best, &mut |d, n| {
            if gone(n) || out.len() >= 5000 || size > 2 << 20 { return false }
            let tag = d.tag(n);
            let kind = match tag { "h1" | "h2" => HEAD, "h3" | "h4" | "h5" | "h6" => SMALL, "p" | "figcaption" | "tr" | "dt" | "dd" => TEXT, "li" => ITEM, "blockquote" => QUOTE, "pre" => CODE, "img" => PICTURE, _ => return true };
            // İçinde yine bölümler olan madde ve alıntı parça parça alınır
            let mut deep = false;
            if matches!(kind, ITEM | QUOTE) { d.walk(n, &mut |d, x| { deep |= x != n && matches!(d.tag(x), "p" | "ul" | "ol" | "pre" | "h2" | "h3" | "h4"); !deep }) }
            if deep { return true }
            let t = match kind {
                PICTURE => {
                    let small = ["width", "height"].iter().any(|k| d.attr(n, k).and_then(|v| v.trim_end_matches("px").parse::<f32>().ok()).is_some_and(|v| v < 80.0));
                    let src = d.attr(n, "data-src").or(d.attr(n, "src")).unwrap_or("");
                    if small || src.starts_with("data:") { String::new() } else { src.into() }
                }
                CODE => d.shown(n),
                _ => one(n),
            };
            if !t.is_empty() && !(kind == HEAD && t == title) { size += t.len(); out.push((kind, t)) }
            // Paragrafın içindeki resimler de kalsın
            if kind == TEXT { d.walk(n, &mut |d, x| { if let Some(s) = d.attr(x, "src").filter(|s| d.tag(x) == "img" && !s.starts_with("data:")) { if d.attr(x, "width").and_then(|v| v.parse::<f32>().ok()).is_none_or(|v| v >= 80.0) { out.push((PICTURE, s.into())) } } true }) }
            false
        });
        (title, out)
    }
    /// Belge sırasıyla gezer; `f` false dönerse alt ağaca inilmez. Özyineleme yok: derin belge yığını taşıramaz.
    pub fn walk(&self, n: Id, f: &mut dyn FnMut(&Dom, Id) -> bool) {
        let mut st = vec![n];
        while let Some(x) = st.pop() {
            if f(self, x) {
                st.extend(self.nodes[x].kids.iter().rev());
            }
        }
    }
    /// `walk` gibi, ama gölge ağaçlarına da iner
    pub fn deep(&self, n: Id, f: &mut dyn FnMut(&Dom, Id) -> bool) {
        let mut st = vec![n];
        while let Some(x) = st.pop() {
            if f(self, x) {
                st.extend(self.nodes[x].kids.iter().rev());
                st.extend(self.shades.get(&x));
            }
        }
    }
    /// Öğeye gölge kökü takar; varsa olanı verir
    pub fn attach(&mut self, host: Id) -> Id {
        if let Some(s) = self.shades.get(&host) { return *s }
        let s = self.make(Data::Elem { tag: SHADE.into(), attrs: vec![] });
        self.nodes[s].parent = Some(host);
        self.shades.insert(host, s);
        self.ver += 1;
        if !self.log.full() { self.log.fresh.insert(host); }
        s
    }
    /// `<template shadowrootmode>`: belgede hazır yazılmış gölge ağaçları
    pub fn declared(&mut self) {
        let mut l = vec![];
        self.walk(0, &mut |d, x| { if d.tag(x) == "template" && d.attr(x, "shadowrootmode").is_some() { l.push(x) } true });
        for t in l {
            let Some(host) = self.nodes[t].parent.filter(|p| self.is_elem(*p) && !self.shades.contains_key(p)) else { continue };
            let s = self.attach(host);
            for k in std::mem::take(&mut self.nodes[t].kids) { self.append(s, k) }
            self.detach(t);
        }
    }
    /// Düğümün içinde bulunduğu gölge kökü
    pub fn scope(&self, mut n: Id) -> Option<Id> {
        if self.shades.is_empty() { return None }
        while let Some(p) = self.nodes[n].parent {
            if self.tag(p) == SHADE { return Some(p) }
            n = p;
        }
        None
    }
    /// Gölge ağacında `name` adlı ilk yuva
    fn slot(&self, shade: Id, name: &str) -> Option<Id> {
        let mut r = None;
        self.walk(shade, &mut |d, x| { if r.is_none() && d.tag(x) == "slot" && d.attr(x, "name").unwrap_or("") == name { r = Some(x) } r.is_none() });
        r
    }
    /// Ev sahibinin çocuğu hangi yuvada görünür?
    pub fn slot_of(&self, n: Id) -> Option<Id> {
        let s = *self.shades.get(&self.nodes[n].parent?)?;
        self.slot(s, self.attr(n, "slot").unwrap_or(""))
    }
    /// Yuvaya yerleşen düğümler
    pub fn assigned(&self, slot: Id) -> Vec<Id> {
        let Some(s) = self.scope(slot).filter(|_| self.tag(slot) == "slot") else { return vec![] };
        let name = self.attr(slot, "name").unwrap_or("");
        let Some(host) = self.nodes[s].parent.filter(|_| self.slot(s, name) == Some(slot)) else { return vec![] };
        self.nodes[host].kids.iter().copied().filter(|k| self.attr(*k, "slot").unwrap_or("") == name).collect()
    }
    /// Çizilen ağaçtaki çocuklar: gölge kökü ev sahibinin, yuvaya konanlar yuvanın içinde görünür
    pub fn flat(&self, n: Id) -> Vec<Id> {
        if !self.shades.is_empty() {
            if let Some(s) = self.shades.get(&n) { return self.nodes[*s].kids.to_vec() }
            if self.tag(n) == "slot" {
                let l = self.assigned(n);
                if !l.is_empty() { return l }
            }
        }
        self.nodes[n].kids.to_vec()
    }
    /// Çizilen ağaçtaki üst öğe
    pub fn over(&self, n: Id) -> Option<Id> {
        let p = self.nodes[n].parent?;
        if self.shades.is_empty() || self.tag(n) == SHADE { return Some(p) }
        if self.tag(p) == SHADE { return self.nodes[p].parent }
        self.slot_of(n).or(Some(p))
    }
    pub fn find(&self, tag: &str) -> Option<Id> {
        let mut r = None;
        self.walk(0, &mut |d, x| {
            if r.is_none() && d.tag(x) == tag {
                r = Some(x);
            }
            r.is_none()
        });
        r
    }
    /// Belgede bu kimliği taşıyan ilk öğe; gölge ağaçları ve ağaca takılmamış öğeler sayılmaz
    pub fn id(&self, id: &str) -> Option<Id> {
        let mut l = self.ids.get(id)?.iter().copied().filter(|n| has_id(&self.nodes[*n], id) && self.live(*n));
        let a = l.next()?;
        // Aynı kimlik birden çok öğedeyse belge sırası geçerlidir
        let rest: Vec<Id> = l.filter(|b| *b != a).collect();
        if rest.is_empty() { Some(a) } else { rest.into_iter().chain([a]).min_by_key(|n| self.path(*n)) }
    }
    /// `id` gibi, ama belgede yoksa ağaca takılmamış olanı da verir
    pub fn by_id(&self, id: &str) -> Option<Id> {
        self.id(id).or_else(|| self.ids.get(id)?.iter().copied().filter(|n| has_id(&self.nodes[*n], id)).min())
    }
    pub fn up(&self, mut n: Id, f: impl Fn(&Dom, Id) -> bool) -> Option<Id> {
        loop {
            if f(self, n) {
                return Some(n);
            }
            n = self.nodes[n].parent?;
        }
    }
    pub fn elem_kids(&self, n: Id) -> impl DoubleEndedIterator<Item = Id> + '_ {
        self.nodes[n].kids.iter().copied().filter(|k| self.is_elem(*k))
    }
    /// SVG çözücüye vermek için alt ağacı yazıya çevirir.
    pub fn xml(&self, n: Id, out: &mut String, depth: usize) {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        match &self.nodes[n].data {
            Data::Text(t) => out.push_str(&esc(t)),
            Data::Elem { tag, attrs } if depth < 60 => {
                out.push('<');
                out.push_str(tag);
                if tag == "svg" && !attrs.iter().any(|a| a.0 == "xmlns") {
                    out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
                }
                for (k, v) in attrs.iter().filter(|a| !a.0.contains([':', '@', '<', '"', '\'']) || a.0 == "xlink:href") {
                    if k == "xlink:href" {
                        out.push_str(&format!(" href=\"{}\"", esc(v)));
                    } else {
                        out.push_str(&format!(" {k}=\"{}\"", esc(v)));
                    }
                }
                out.push('>');
                for k in &self.nodes[n].kids {
                    self.xml(*k, out, depth + 1);
                }
                out.push_str(&format!("</{tag}>"));
            }
            _ => {}
        }
    }
}
/// `<object>` ve `<embed>` ne gösterir?
pub enum Embed { Image(String), Page, /** gösterilemez: `<object>`in içindeki yedek görünür */ Empty }
pub fn embed(d: &Dom, n: Id) -> Embed {
    let own = d.tag(n) == "embed";
    let src = d.attr(n, if own { "src" } else { "data" }).unwrap_or("").trim();
    if src.is_empty() { return Embed::Empty }
    let kind = d.attr(n, "type").unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let ext = src.split(['?', '#']).next().and_then(|p| p.rsplit('/').next()).and_then(|f| f.rsplit_once('.')).map_or(String::new(), |e| e.1.to_ascii_lowercase());
    let pic = if kind.is_empty() { src.starts_with("data:image/") || matches!(&*ext, "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif") } else { kind.starts_with("image/") };
    if pic { return Embed::Image(src.into()) }
    // Flash, Java gibi eklentiler hiçbir tarayıcıda yok artık
    let known = if kind.is_empty() { !matches!(&*ext, "swf" | "class" | "jar" | "dcr" | "mp3" | "mid" | "midi" | "wav" | "ogg" | "mp4" | "avi" | "wmv" | "mov") } else { matches!(&*kind, "text/html" | "application/xhtml+xml" | "text/plain" | "text/xml" | "application/xml" | "application/pdf") };
    if known { Embed::Page } else { Embed::Empty }
}

