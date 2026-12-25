// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! HTML okuyucu. Gerçek sayfalar kurallara uymaz; eksik kapanışları tarayıcıların yaptığı gibi tamamlar.
use crate::dom::{Data, Dom, Id};
use std::{collections::HashMap, sync::OnceLock};

const VOID: [&str; 15] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr", "keygen"];
const HEAD: [&str; 9] = ["title", "meta", "link", "style", "script", "base", "noscript", "template", "noframes"];
const BLOCK: [&str; 36] = [
    "address", "article", "aside", "blockquote", "center", "details", "dialog", "dir", "div", "dl", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header",
    "hgroup", "hr", "main", "menu", "nav", "ol", "p", "pre", "search", "section", "summary", "table", "ul", "listing",
];
/// Kapanış etiketi bu sınırların dışına taşamaz
const SCOPE: [&str; 9] = ["table", "td", "th", "caption", "template", "html", "button", "svg", "object"];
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

struct Builder {
    dom: Dom,
    stack: Vec<Id>,
    html: Id,
    head: Id,
    body: Id,
    in_body: bool,
    scripts: bool,
    /// Yorumların belgede duracağı yer
    spot: Spot,
}

/// React gibi kitaplıklar yorumları işaret olarak kullanır: hepsi yazıldığı yerde durmalıdır
#[derive(Clone, Copy, PartialEq)]
enum Spot { BeforeHtml, BeforeHead, Inside, AfterHead, AfterBody, AfterHtml }

impl Builder {
    fn cur(&self) -> Id {
        *self.stack.last().unwrap_or(&self.body)
    }
    fn elem(&mut self, tag: &str, attrs: Vec<(String, String)>) -> Id {
        self.dom.make(Data::Elem { tag: tag.into(), attrs })
    }
    fn body_mode(&mut self) {
        if !self.in_body {
            self.in_body = true;
            self.stack = vec![self.body];
        }
    }
    /// `tags` içinden en yakın açık öğeyi, sınırları aşmadan kapatır.
    fn close(&mut self, tags: &[&str], stop: &[&str]) -> bool {
        for i in (1..self.stack.len()).rev() {
            let t = self.dom.tag(self.stack[i]);
            if tags.contains(&t) {
                self.stack.truncate(i);
                return true;
            }
            if stop.contains(&t) {
                return false;
            }
        }
        false
    }
    fn text(&mut self, t: &str) {
        if t.is_empty() || self.dom.full() {
            return;
        }
        let blank = t.chars().all(|c| c.is_ascii_whitespace());
        if !blank { self.spot = Spot::Inside }
        if !self.in_body {
            if blank {
                return;
            }
            self.body_mode();
        }
        let mut to = self.cur();
        // Tablo içine doğrudan yazılan metin tablonun önüne taşınır
        let mut before = None;
        if matches!(self.dom.tag(to), "table" | "tbody" | "thead" | "tfoot" | "tr" | "colgroup") {
            if blank {
                return;
            }
            if let Some(tb) = self.dom.up(to, |d, n| d.tag(n) == "table") {
                (to, before) = (self.dom.nodes[tb].parent.unwrap_or(self.body), Some(tb));
            }
        }
        if before.is_none() {
            if let Some(l) = self.dom.nodes[to].kids.last().copied() {
                if let Data::Text(p) = &mut self.dom.nodes[l].data {
                    p.push_str(t);
                    return;
                }
            }
        }
        let n = self.dom.make(Data::Text(t.into()));
        self.dom.insert(to, n, before);
    }
    fn comment(&mut self, t: &str) {
        // Betik çalışmayacaksa yorum bellekte yer tutmasın
        if !self.scripts || self.dom.full() { return }
        let n = self.dom.make(Data::Comment(if matches!(t, ">" | "->") { String::new() } else { t.into() }));
        let (p, before) = match self.spot {
            Spot::BeforeHtml => (0, Some(self.html)),
            Spot::BeforeHead => (self.html, Some(self.head)),
            Spot::Inside => (self.cur(), None),
            Spot::AfterHead => (self.html, Some(self.body)),
            Spot::AfterBody => (self.html, None),
            Spot::AfterHtml => (0, None),
        };
        self.dom.insert(p, n, before);
    }
    fn open(&mut self, tag: &str, attrs: Vec<(String, String)>, selfclose: bool) {
        if self.dom.full() {
            return;
        }
        self.spot = if tag == "html" && self.spot == Spot::BeforeHtml { Spot::BeforeHead } else { Spot::Inside };
        match tag {
            "html" | "body" | "head" => {
                let n = match tag { "html" => self.html, "body" => self.body, _ => self.head };
                for (k, v) in attrs {
                    if self.dom.attr(n, &k).is_none() {
                        self.dom.set_attr(n, &k, Some(&v));
                    }
                }
                if tag == "body" {
                    self.body_mode();
                }
                return;
            }
            "frameset" | "frame" => return,
            _ => {}
        }
        if !self.in_body {
            if HEAD.contains(&tag) {
                let n = self.elem(tag, attrs);
                self.dom.append(self.head, n);
                if !VOID.contains(&tag) {
                    self.stack = vec![self.head, n];
                }
                return;
            }
            self.body_mode();
        }
        let in_svg = self.stack.iter().any(|n| self.dom.tag(*n) == "svg");
        let mut before = None;
        if !in_svg {
            const T: [&str; 3] = ["table", "template", "html"];
            if BLOCK.contains(&tag) {
                self.close(&["p"], &SCOPE);
            }
            match tag {
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if matches!(self.dom.tag(self.cur()), "h1" | "h2" | "h3" | "h4" | "h5" | "h6") => drop(self.stack.pop()),
                "li" => drop(self.close(&["li"], &["ul", "ol", "menu", "table", "td", "th", "div", "section", "template"])),
                "dt" | "dd" => drop(self.close(&["dt", "dd"], &["dl", "table", "td", "th", "template"])),
                "option" | "optgroup" => {
                    self.close(&["option"], &["select"]);
                    if tag == "optgroup" {
                        self.close(&["optgroup"], &["select"]);
                    }
                }
                "a" => drop(self.close(&["a"], &SCOPE)),
                "button" => drop(self.close(&["button"], &["table", "td", "th", "form"])),
                "tr" => {
                    self.close(&["td", "th"], &T);
                    self.close(&["tr"], &T);
                    self.close(&["caption", "colgroup"], &T);
                    // Yazılmasa da satırlar bir <tbody>'nin içindedir
                    if self.dom.tag(self.cur()) == "table" { self.open("tbody", vec![], false) }
                }
                "td" | "th" => {
                    self.close(&["td", "th"], &["tr", "table", "template"]);
                    if matches!(self.dom.tag(self.cur()), "table" | "tbody" | "thead" | "tfoot") {
                        self.open("tr", vec![], false);
                    }
                }
                "tbody" | "thead" | "tfoot" | "caption" | "colgroup" => {
                    self.close(&["td", "th"], &T);
                    self.close(&["tr"], &T);
                    self.close(&["tbody", "thead", "tfoot", "caption", "colgroup"], &T);
                }
                "col" | "script" | "style" | "template" | "form" => {}
                _ if matches!(self.dom.tag(self.cur()), "table" | "tbody" | "thead" | "tfoot" | "tr") => {
                    before = self.dom.up(self.cur(), |d, n| d.tag(n) == "table");
                }
                _ => {}
            }
        }
        let n = self.elem(tag, attrs);
        match before {
            Some(tb) => {
                let p = self.dom.nodes[tb].parent.unwrap_or(self.body);
                self.dom.insert(p, n, before);
            }
            None => {
                // Aşırı iç içe belgeler yerleşimde yığını taşırmasın diye derinlik sınırlıdır
                let p = self.cur();
                self.dom.append(p, n);
            }
        }
        if !VOID.contains(&tag) && !(selfclose && in_svg) && (self.stack.len() < MAX_DEPTH || matches!(tag, "script" | "style" | "textarea" | "title" | "iframe" | "noembed" | "xmp" | "noframes" | "noscript")) {
            self.stack.push(n);
        }
    }
    fn end(&mut self, tag: &str) {
        match tag {
            "head" => {
                if !self.in_body { self.spot = Spot::AfterHead }
                return self.body_mode();
            }
            "body" => { self.spot = Spot::AfterBody; return }
            "html" => { self.spot = Spot::AfterHtml; return }
            "br" => return self.open("br", vec![], false),
            _ => {}
        }
        if !self.in_body {
            if self.stack.len() > 1 {
                self.stack.pop();
            }
            return;
        }
        let stop: &[&str] = match tag {
            "table" | "tbody" | "thead" | "tfoot" | "tr" | "td" | "th" | "caption" => &["template"],
            _ if SCOPE.contains(&tag) => &["template", "td", "th"],
            _ => &SCOPE,
        };
        let hit = match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => self.close(&["h1", "h2", "h3", "h4", "h5", "h6"], stop),
            t => self.close(&[t], stop),
        };
        if !hit && tag == "p" {
            self.open("p", vec![], false);
            self.stack.pop();
        }
    }
}

/// `scripts`: betikler çalışacaksa `<noscript>` içeriği atlanır.
pub fn parse(src: &str, scripts: bool) -> Dom {
    let mut dom = Dom::new();
    let mut mk = |t: &str| dom.make(Data::Elem { tag: t.into(), attrs: vec![] });
    let (html, head, body) = (mk("html"), mk("head"), mk("body"));
    dom.append(0, html);
    dom.append(html, head);
    dom.append(html, body);
    let mut b = Builder { dom, stack: vec![head], html, head, body, in_body: false, scripts, spot: Spot::BeforeHtml };
    run(&mut b, src);
    b.dom
}

/// innerHTML için: `into` altına ekler.
pub fn parse_into(dom: &mut Dom, into: Id, src: &str) {
    // Bu öğelerin içi işaretleme değildir
    let tag = dom.tag(into);
    if matches!(tag, "script" | "style" | "textarea" | "title" | "iframe" | "noembed" | "xmp" | "noframes" | "noscript") {
        let t = if matches!(tag, "textarea" | "title") { unescape(src, false) } else { src.to_string() };
        if !t.is_empty() {
            let n = dom.make(Data::Text(t));
            dom.append(into, n);
        }
        return;
    }
    // Tablonun içine yazılan satırlar da bir <tbody>'nin içinde durur; SVG'nin içinde `<path/>` kapanmış sayılır
    let svg = tag != "foreignObject" && dom.up(into, |d, n| matches!(d.tag(n), "svg" | "foreignObject")).is_some_and(|n| dom.tag(n) == "svg");
    let shell = if svg { "svg" } else if tag == "table" { "table" } else { "" };
    let frag = parse(&format!("<body>{}{src}", if shell.is_empty() { String::new() } else { format!("<{shell}>") }), true);
    let body = frag.find(if shell.is_empty() { "body" } else { shell }).unwrap_or(0);
    fn copy(from: &Dom, n: Id, to: &mut Dom, p: Id, depth: usize) {
        for k in &from.nodes[n].kids {
            if to.full() || depth > MAX_DEPTH {
                return;
            }
            let x = to.make(from.nodes[*k].data.clone());
            if depth == 0 { to.append(p, x) } else { to.graft(p, x) }
            copy(from, *k, to, x, depth + 1);
        }
    }
    copy(&frag, body, dom, into, 0);
}

/// innerHTML / outerHTML
pub fn write(d: &Dom, n: Id, o: &mut String, depth: usize) {
    let esc = |s: &str, q: bool| { let s = s.replace('&', "&amp;").replace('\u{a0}', "&nbsp;"); if q { s.replace('"', "&quot;") } else { s.replace('<', "&lt;").replace('>', "&gt;") } };
    match &d.nodes[n].data {
        Data::Text(t) => {
            let raw = d.nodes[n].parent.is_some_and(|p| matches!(d.tag(p), "script" | "style" | "noscript" | "iframe" | "xmp"));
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
            if VOID.contains(&tag.as_str()) { return }
            d.nodes[d.inside.get(&n).copied().unwrap_or(n)].kids.iter().for_each(|k| write(d, *k, o, depth + 1));
            if !frag { o.push_str(&format!("</{tag}>")) }
        }
        _ => {}
    }
}

fn run(b: &mut Builder, src: &str) {
    let by = src.as_bytes();
    let mut i = 0;
    while i < by.len() {
        let Some(lt) = src[i..].find('<').map(|x| x + i) else {
            b.text(&unescape(&src[i..], false));
            break;
        };
        let next = by.get(lt + 1).copied().unwrap_or(0);
        if !(next.is_ascii_alphabetic() || next == b'/' || next == b'!' || next == b'?') {
            b.text(&unescape(&src[i..lt], false));
            b.text("<");
            i = lt + 1;
            continue;
        }
        b.text(&unescape(&src[i..lt], false));
        i = lt;
        if src[i..].starts_with("<!--") {
            // `<!-->` ve `<!--->` boş yorumdur, sonraki `-->` aranmaz
            let r = &src[i + 4..];
            let n = if r.starts_with('>') { Some(1) } else if r.starts_with("->") { Some(2) } else { r.find("-->").map(|x| x + 3) };
            let to = n.map_or(by.len(), |n| i + 4 + n);
            b.comment(&src[(i + 4).min(to)..if n.is_some_and(|n| n > 2) { to - 3 } else { to }]);
            i = to;
            continue;
        }
        if next == b'!' || next == b'?' {
            let to = src[i..].find('>').map_or(by.len(), |x| i + x + 1);
            if next == b'?' { b.comment(src[i + 1..to].trim_end_matches('>')) }
            i = to;
            continue;
        }
        let close = next == b'/';
        let start = i + 1 + close as usize;
        let len = by[start..].iter().take_while(|c| !c.is_ascii_whitespace() && **c != b'>' && **c != b'/').count();
        let raw = &src[start..start + len];
        let in_svg = b.stack.iter().any(|n| b.dom.tag(*n) == "svg");
        let name = if in_svg { raw.to_string() } else { raw.to_ascii_lowercase() };
        i = start + len;
        let (attrs, selfclose, end) = attributes(src, i, in_svg || name == "svg");
        i = end;
        if name.is_empty() {
            continue;
        }
        if close {
            b.end(&if in_svg && raw.eq_ignore_ascii_case("svg") { "svg".into() } else { name });
            continue;
        }
        b.open(&name, attrs, selfclose);
        // Bu öğelerin hemen ardındaki satır sonu içerikten sayılmaz
        if matches!(name.as_str(), "pre" | "listing" | "textarea") {
            i += if src[i..].starts_with("\r\n") { 2 } else { src[i..].starts_with('\n') as usize };
        }
        // İçi işaretleme olarak okunmayan öğeler
        let rawtext = matches!(name.as_str(), "script" | "style" | "textarea" | "title" | "iframe" | "noembed" | "xmp" | "noframes") || (name == "noscript" && b.scripts);
        if rawtext && !in_svg && !b.dom.full() {
            let low = format!("</{name}");
            let mut j = i;
            let stop = loop {
                match src[j..].find("</").map(|x| x + j) {
                    None => break by.len(),
                    // `</titles>` başlığı kapatmaz
                    Some(x) if by.len() >= x + low.len() && by[x..x + low.len()].eq_ignore_ascii_case(low.as_bytes()) && by.get(x + low.len()).is_none_or(|c| c.is_ascii_whitespace() || matches!(c, b'/' | b'>')) => break x,
                    Some(x) => j = x + 2,
                }
            };
            let t = &src[i..stop];
            let t = if matches!(name.as_str(), "textarea" | "title") { unescape(t, false) } else { t.to_string() };
            let n = b.dom.make(Data::Text(t));
            let c = b.cur();
            b.dom.append(c, n);
            if b.stack.len() > 1 {
                b.stack.pop();
            }
            i = src[stop..].find('>').map_or(by.len(), |x| stop + x + 1);
        }
    }
}

fn attributes(src: &str, mut i: usize, keep_case: bool) -> (Vec<(String, String)>, bool, usize) {
    let by = src.as_bytes();
    let mut out: Vec<(String, String)> = vec![];
    let mut selfclose = false;
    loop {
        while i < by.len() && (by[i].is_ascii_whitespace() || by[i] == b'/') {
            selfclose = by[i] == b'/';
            i += 1;
        }
        if i >= by.len() {
            return (out, selfclose, i);
        }
        if by[i] == b'>' {
            return (out, selfclose, i + 1);
        }
        selfclose = false;
        let s = i;
        i += 1;
        while i < by.len() && !by[i].is_ascii_whitespace() && !matches!(by[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = if keep_case { src[s..i].to_string() } else { src[s..i].to_ascii_lowercase() };
        while i < by.len() && by[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut val = "";
        if i < by.len() && by[i] == b'=' {
            i += 1;
            while i < by.len() && by[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < by.len() && matches!(by[i], b'"' | b'\'') {
                let q = by[i] as char;
                let e = src[i + 1..].find(q).map_or(by.len(), |x| i + 1 + x);
                val = &src[i + 1..e];
                i = (e + 1).min(by.len());
            } else {
                let s = i;
                while i < by.len() && !by[i].is_ascii_whitespace() && by[i] != b'>' {
                    i += 1;
                }
                val = &src[s..i];
            }
        }
        if out.len() < 200 && !out.iter().any(|a| a.0 == name) {
            out.push((name, unescape(val, true)));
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
