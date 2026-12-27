// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sayfa daha inerken içindeki stil ve betikleri bulup istemeye başlar. Sayfa açılınca aynı dosyaları isteyince
//! hazır ya da yolda bulur (`Net::early`).
use crate::net::{Kind, Net, Req};
use std::{collections::HashMap, io::Write, sync::{Arc, Mutex}};
use url::Url;

/// Sayfanın bu kadarına bakılır
const FAR: usize = 2 << 20;
const MANY: usize = 60;

enum Open { Plain(Vec<u8>), Gzip(flate2::write::MultiGzDecoder<Vec<u8>>), Brotli(Box<brotli_decompressor::DecompressorWriter<Vec<u8>>>) }
impl Open {
    fn new(enc: &str) -> Option<Self> {
        Some(match enc.trim().to_ascii_lowercase().as_str() {
            "" | "identity" => Self::Plain(vec![]),
            "gzip" | "x-gzip" => Self::Gzip(flate2::write::MultiGzDecoder::new(vec![])),
            "br" => Self::Brotli(Box::new(brotli_decompressor::DecompressorWriter::new(vec![], 4096))),
            _ => return None,
        })
    }
    fn put(&mut self, b: &[u8]) -> bool {
        match self { Self::Plain(v) => { v.extend(b); true } Self::Gzip(d) => d.write_all(b).and_then(|_| d.flush()).is_ok(), Self::Brotli(d) => d.write_all(b).and_then(|_| d.flush()).is_ok() }
    }
    fn text(&self) -> &[u8] { match self { Self::Plain(v) => v, Self::Gzip(d) => d.get_ref(), Self::Brotli(d) => d.get_ref() } }
}

#[derive(Default)]
struct State { open: Option<Open>, look: Look, sent: usize, over: bool }
pub struct Scout { net: Arc<Net>, scripts: bool, state: Mutex<State> }
impl Scout {
    pub fn new(net: Arc<Net>, scripts: bool) -> Self { Self { net, scripts, state: Mutex::default() } }
    /// Sayfanın yeni inen parçası
    pub fn feed(&self, u: &Url, h: &HashMap<String, String>, part: &[u8]) {
        let mut s = self.state.lock().unwrap();
        if s.over { return }
        if s.open.is_none() {
            if h.get("content-type").is_some_and(|t| t.to_ascii_lowercase().contains("html")) { s.open = Open::new(h.get("content-encoding").map_or("", String::as_str)) }
        }
        let State { open, look, sent, over } = &mut *s;
        // Çok sıkışmış küçük bir parça belleği doldurmasın: parça parça açılır, sınır her adımda bakılır
        let found = match open {
            Some(o) => { *over = part.chunks(4096).any(|p| !o.put(p) || o.text().len() > FAR); look.scan(o.text(), self.scripts) }
            None => { *over = true; return }
        };
        *over |= look.stop;
        if *over { *open = None }
        for (kind, a) in found {
            if *sent >= MANY || !a.is_ascii() { continue }
            let Some(x) = u.join(a.trim()).ok().filter(|x| matches!(x.scheme(), "http" | "https")) else { continue };
            *sent += 1;
            self.net.clone().early(Req::new(x, kind, Some(u.clone())));
        }
    }
}

/// Belgenin nereye kadar okunduğu
#[derive(Default)]
struct Look { at: usize, /** içi yazı sayılan öğe */ raw: Option<String>, stop: bool }
fn find(t: &[u8], from: usize, w: &str) -> Option<usize> { t.get(from..)?.windows(w.len()).position(|x| x.eq_ignore_ascii_case(w.as_bytes())).map(|i| from + i) }
impl Look {
    /// Baştan sona gelmiş yeni öğelere bakar; yarım kalanı bir dahaki sefere bırakır
    fn scan(&mut self, t: &[u8], scripts: bool) -> Vec<(Kind, String)> {
        let mut l = vec![];
        while !self.stop {
            if let Some(n) = &self.raw {
                let end = format!("</{n}");
                match find(t, self.at, &end) { Some(i) => { self.at = i + end.len(); self.raw = None } None => { self.at = self.at.max(t.len().saturating_sub(end.len())); break } }
            }
            let Some(i) = t[self.at.min(t.len())..].iter().position(|b| *b == b'<').map(|i| self.at + i) else { self.at = t.len(); break };
            self.at = i;
            if t.len() < i + 4 { break }
            if t[i..].starts_with(b"<!--") { match find(t, i + 4, "-->") { Some(e) => { self.at = e + 3; continue } None => break } }
            if !t[i + 1].is_ascii_alphabetic() { self.at = i + 1; continue }
            let Some((name, attrs, end)) = tag(t, i + 1) else { break };
            self.at = end;
            let get = |k: &str| attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str());
            match name.as_str() {
                "base" => self.stop = true,
                "script" => {
                    let kind = get("type").unwrap_or("").trim().to_ascii_lowercase();
                    if let Some(s) = get("src").filter(|s| scripts && !s.trim().is_empty() && (kind.is_empty() || kind.contains("javascript") || kind.contains("ecmascript")) && get("nomodule").is_none()) { l.push((Kind::Script, s.into())) }
                }
                "link" => {
                    let rel = get("rel").unwrap_or("").to_ascii_lowercase();
                    let media = get("media").unwrap_or("").trim().to_ascii_lowercase();
                    if rel.split_whitespace().any(|r| r == "stylesheet") && !rel.contains("alternate") && get("disabled").is_none() && (media.is_empty() || media == "all" || media.contains("screen") || media.contains("width")) {
                        if let Some(h) = get("href").filter(|h| !h.trim().is_empty()) { l.push((Kind::Style, h.into())) }
                    }
                }
                _ => {}
            }
            if matches!(name.as_str(), "script" | "style" | "template" | "textarea" | "title" | "iframe" | "xmp") || name == "noscript" && scripts { self.raw = Some(name) }
        }
        l
    }
}
/// Adı, öznitelikleri ve bittiği yer; sonu gelmediyse None
fn tag(t: &[u8], mut i: usize) -> Option<(String, Vec<(String, String)>, usize)> {
    let word = |a: usize, b: usize| String::from_utf8_lossy(&t[a..b]).into_owned();
    let gap = |b: u8| b.is_ascii_whitespace() || b == b'/';
    let a = i;
    while !gap(*t.get(i)?) && t[i] != b'>' { i += 1 }
    let name = word(a, i).to_ascii_lowercase();
    let mut l = vec![];
    loop {
        while gap(*t.get(i)?) { i += 1 }
        if t[i] == b'>' { return Some((name, l, i + 1)) }
        let a = i;
        i += 1;
        while !gap(*t.get(i)?) && !matches!(t[i], b'>' | b'=') { i += 1 }
        let k = word(a, i).to_ascii_lowercase();
        let mut j = i;
        while t.get(j)?.is_ascii_whitespace() { j += 1 }
        let mut v = String::new();
        if t[j] == b'=' {
            j += 1;
            while t.get(j)?.is_ascii_whitespace() { j += 1 }
            let q = t[j];
            let a = if matches!(q, b'"' | b'\'') { j + 1 } else { j };
            i = a;
            if a > j { while *t.get(i)? != q { i += 1 } } else { while !t.get(i)?.is_ascii_whitespace() && t[i] != b'>' { i += 1 } }
            v = word(a, i).replace("&amp;", "&").replace("&#38;", "&");
            if a > j { i += 1 }
        }
        l.push((k, v));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAGE: &str = "<!doctype html><html><head><!-- <link rel=stylesheet href=yok.css> --><title><script src=yok.js></title><LINK Rel='stylesheet' href=\"a.css?x=1&amp;y=2\"><link rel=stylesheet media=print href=yok.css><link href=b.css rel=stylesheet />\
        <script>document.write('<script src=yok.js><\\/script>')</script><script async src=//cdn.test/c.js></script><script type=module src=yok.mjs></script><script type='text/template' src=yok></script><noscript><link rel=stylesheet href=n.css></noscript><script defer src = 'd.js'></script></head><body a='<script src=yok.js>'>ş</body>";
    #[test]
    fn finds() {
        let want = "a.css?x=1&y=2 b.css //cdn.test/c.js d.js";
        // Nereden bölünürse bölünsün aynı dosyalar, her biri bir kez bulunur
        for step in [1, 7, 64, 5000] {
            let (mut l, mut got) = (Look::default(), vec![]);
            let b = PAGE.as_bytes();
            for e in (step..b.len()).step_by(step).chain([b.len()]) { got.extend(l.scan(&b[..e], true).into_iter().map(|x| x.1)) }
            assert_eq!(got.join(" "), want, "{step}");
        }
        let got: Vec<_> = Look::default().scan(PAGE.as_bytes(), false).into_iter().map(|x| x.1).collect();
        assert_eq!(got.join(" "), "a.css?x=1&y=2 b.css n.css");
        assert!(Look::default().scan(b"<base href=/x/><script src=a.js></script>", true).is_empty());
    }
    #[test]
    fn unpacks_as_it_comes() {
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
        z.write_all(PAGE.as_bytes()).unwrap();
        z.flush().unwrap();
        let mut o = Open::new("gzip").unwrap();
        // Sonu gelmeden de okunur
        assert!(z.get_ref().chunks(9).all(|c| o.put(c)));
        assert_eq!(o.text(), PAGE.as_bytes());
    }
}
