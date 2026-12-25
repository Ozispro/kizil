// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! CSS geçişleri (`transition`) ve canlandırmaları (`@keyframes`): öğenin iki biçimi arasındaki ara kareler

use crate::css::{commas, func, words, Decl, Len, Rgba, ZERO};
use crate::dom::Id;
use crate::style::{angle, onto, ratio, Bend, Cascade, Display, Shadow, Style};
use std::collections::HashMap;
use std::sync::Arc;

/// Zamanın eğrisi
#[derive(Debug, Clone, PartialEq)]
pub enum Ease { Curve([f32; 4]), /// (basamak sayısı, konumu: 0 başta, 1 sonda, 2 hiçbirinde, 3 ikisinde)
    Steps(f32, u8), Points(Arc<[(f32, f32)]>) }
const EASE: Ease = Ease::Curve([0.25, 0.1, 0.25, 1.0]);
impl Ease {
    pub fn read(s: &str) -> Option<Ease> {
        let c = |a, b, c, d| Some(Ease::Curve([a, b, c, d]));
        match s.trim() {
            "linear" => return c(0.0, 0.0, 1.0, 1.0),
            "ease" => return Some(EASE),
            "ease-in" => return c(0.42, 0.0, 1.0, 1.0),
            "ease-out" => return c(0.0, 0.0, 0.58, 1.0),
            "ease-in-out" => return c(0.42, 0.0, 0.58, 1.0),
            "step-start" => return Some(Ease::Steps(1.0, 0)),
            "step-end" => return Some(Ease::Steps(1.0, 1)),
            _ => {}
        }
        let (n, a) = func(s.trim())?;
        let a = commas(a);
        match n {
            "cubic-bezier" => { let v: Vec<f32> = a.iter().filter_map(|x| x.trim().parse().ok()).collect(); (v.len() == 4 && v.iter().all(|x| x.is_finite())).then(|| Ease::Curve([v[0].clamp(0.0, 1.0), v[1], v[2].clamp(0.0, 1.0), v[3]])) }
            "steps" => {
                let n: f32 = a.first()?.trim().parse().ok().filter(|n| *n >= 1.0 && *n < 1e6)?;
                Some(Ease::Steps(n, match a.get(1).map(|x| x.trim()) { Some("start" | "jump-start") => 0, Some("jump-none") => 2, Some("jump-both") => 3, _ => 1 }))
            }
            "linear" => {
                let mut l: Vec<(Option<f32>, f32)> = vec![];
                for p in &a {
                    let w = words(p);
                    let v: f32 = w.iter().find(|x| !x.ends_with('%'))?.parse().ok()?;
                    let at: Vec<f32> = w.iter().filter_map(|x| Some(x.strip_suffix('%')?.parse::<f32>().ok()? / 100.0)).collect();
                    if at.is_empty() { l.push((None, v)) }
                    l.extend(at.into_iter().map(|t| (Some(t), v)));
                }
                if l.len() < 2 { return None }
                let n = l.len() - 1;
                (l[0].0, l[n].0) = (l[0].0.or(Some(0.0)), l[n].0.or(Some(1.0)));
                let mut out: Vec<(f32, f32)> = vec![];
                for i in 0..=n {
                    let t = l[i].0.unwrap_or_else(|| {
                        let (a, b) = ((0..i).rev().find(|j| l[*j].0.is_some()).unwrap_or(0), (i..=n).find(|j| l[*j].0.is_some()).unwrap_or(n));
                        let (p, q) = (l[a].0.unwrap_or(0.0), l[b].0.unwrap_or(1.0));
                        p + (q - p) * (i - a) as f32 / (b - a).max(1) as f32
                    });
                    out.push((out.last().map_or(t, |o| t.max(o.0)), l[i].1));
                }
                Some(Ease::Points(out.into()))
            }
            _ => None,
        }
    }
    pub fn at(&self, x: f32) -> f32 {
        match self {
            Ease::Curve([a, b, c, d]) => {
                if (a, c) == (b, d) { return x }
                if x <= 0.0 { return 0.0 }
                if x >= 1.0 { return 1.0 }
                let f = |p: f32, q: f32, t: f32| { let u = 1.0 - t; 3.0 * u * u * t * p + 3.0 * u * t * t * q + t * t * t };
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..20 { let m = (lo + hi) / 2.0; if f(*a, *c, m) < x { lo = m } else { hi = m } }
                f(*b, *d, (lo + hi) / 2.0)
            }
            Ease::Steps(n, k) => {
                let s = (x * n).floor() + matches!(k, 0 | 3) as u8 as f32;
                let all = match k { 2 => (n - 1.0).max(1.0), 3 => n + 1.0, _ => *n };
                (s / all).clamp(0.0, 1.0)
            }
            Ease::Points(l) => {
                let i = l.iter().rposition(|p| p.0 <= x).unwrap_or(0).min(l.len() - 2);
                let ((a, p), (b, q)) = (l[i], l[i + 1]);
                if b <= a { q } else { p + (q - p) * (x - a) / (b - a) }
            }
        }
    }
}

/// Öğenin `transition-*` ve `animation-*` değerleri; kısa listeler başa döner
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Motion {
    prop: Vec<Arc<str>>, dur: Vec<f32>, wait: Vec<f32>, ease: Vec<Ease>,
    names: Vec<Arc<str>>, adur: Vec<f32>, await_: Vec<f32>, aease: Vec<Ease>, count: Vec<f32>,
    /// 0 düz, 1 ters, 2 gidip gelen, 3 tersten başlayıp gidip gelen
    dir: Vec<u8>,
    /// 1 öncesinde, 2 sonrasında da geçerli
    fill: Vec<u8>, held: Vec<bool>,
}
fn secs(s: &str) -> Option<f32> {
    let s = s.trim();
    let v = if let Some(v) = s.strip_suffix("ms") { v.parse::<f32>().ok()? / 1000.0 } else { s.strip_suffix('s')?.parse::<f32>().ok()? };
    v.is_finite().then_some(v)
}
fn way(s: &str) -> Option<u8> { ["normal", "reverse", "alternate", "alternate-reverse"].iter().position(|x| *x == s).map(|i| i as u8) }
fn fills(s: &str) -> Option<u8> { ["none", "backwards", "forwards", "both"].iter().position(|x| *x == s).map(|i| i as u8) }
fn times(s: &str) -> Option<f32> { if s == "infinite" { Some(f32::INFINITY) } else { s.parse().ok().filter(|v: &f32| *v >= 0.0) } }
impl Motion {
    /// Bildirimi işler; tanınmayan özellikte false
    pub fn set(&mut self, k: &str, v: &str) -> bool {
        let l = commas(v);
        let l: Vec<&str> = l.iter().map(|x| x.trim()).collect();
        fn all<T>(l: &[&str], to: &mut Vec<T>, f: impl Fn(&str) -> Option<T>) { if let Some(v) = l.iter().map(|x| f(x)).collect::<Option<Vec<T>>>() { *to = v } }
        let name = |s: &str| Some(Arc::<str>::from(s.trim_matches(['"', '\''])));
        match k {
            "transition-property" => all(&l, &mut self.prop, |s| Some(s.to_ascii_lowercase().into())),
            "transition-duration" => all(&l, &mut self.dur, secs),
            "transition-delay" => all(&l, &mut self.wait, secs),
            "transition-timing-function" => all(&l, &mut self.ease, Ease::read),
            "animation-name" => all(&l, &mut self.names, name),
            "animation-duration" => all(&l, &mut self.adur, |s| if s == "auto" { Some(0.0) } else { secs(s) }),
            "animation-delay" => all(&l, &mut self.await_, secs),
            "animation-timing-function" => all(&l, &mut self.aease, Ease::read),
            "animation-iteration-count" => all(&l, &mut self.count, times),
            "animation-direction" => all(&l, &mut self.dir, way),
            "animation-fill-mode" => all(&l, &mut self.fill, fills),
            "animation-play-state" => all(&l, &mut self.held, |s| Some(s == "paused")),
            "transition" => {
                (self.prop, self.dur, self.wait, self.ease) = Default::default();
                for t in l {
                    let (mut p, mut d, mut e) = (None, vec![], None);
                    for w in words(t) { if let Some(s) = secs(w) { d.push(s) } else if let Some(x) = Ease::read(w) { e = Some(x) } else if !matches!(w, "allow-discrete" | "normal") { p = Some(w) } }
                    self.prop.push(p.unwrap_or("all").to_ascii_lowercase().into());
                    self.dur.push(d.first().copied().unwrap_or(0.0));
                    self.wait.push(d.get(1).copied().unwrap_or(0.0));
                    self.ease.push(e.unwrap_or(EASE));
                }
            }
            "animation" => {
                let old = std::mem::take(self);
                (self.prop, self.dur, self.wait, self.ease) = (old.prop, old.dur, old.wait, old.ease);
                for t in l {
                    let (mut n, mut d, mut e, mut c, mut r, mut f, mut h) = (None, vec![], None, None, None, None, false);
                    for w in words(t) {
                        if let Some(s) = secs(w) { d.push(s) } else if let (None, Some(x)) = (&e, Ease::read(w)) { e = Some(x) } else if let (None, Some(x)) = (c, times(w)) { c = Some(x) } else if let (None, Some(x)) = (r, way(w)) { r = Some(x) } else if let (None, Some(x)) = (f, fills(w)) { f = Some(x) } else if w == "paused" { h = true } else if !matches!(w, "running" | "auto") { n = Some(w) }
                    }
                    self.names.push(n.unwrap_or("none").trim_matches(['"', '\'']).into());
                    self.adur.push(d.first().copied().unwrap_or(0.0));
                    self.await_.push(d.get(1).copied().unwrap_or(0.0));
                    self.aease.push(e.unwrap_or(EASE));
                    self.count.push(c.unwrap_or(1.0));
                    self.dir.push(r.unwrap_or(0));
                    self.fill.push(f.unwrap_or(0));
                    self.held.push(h);
                }
            }
            _ => return false,
        }
        true
    }
    /// Hesaplanmış değerin yazılışı
    pub fn text(&self, k: &str) -> Option<String> {
        fn all<T>(l: &[T], or: &str, f: impl Fn(&T) -> String) -> Option<String> { Some(if l.is_empty() { or.into() } else { l.iter().map(f).collect::<Vec<_>>().join(", ") }) }
        let sec = |v: &f32| format!("{v}s");
        let pick = |l: &'static [&'static str]| move |v: &u8| l.get(*v as usize).copied().unwrap_or(l[0]).to_string();
        let ease = |e: &Ease| match e {
            e if *e == EASE => "ease".into(),
            Ease::Curve([a, b, c, d]) => match (a, b, c, d) { _ if (a, c) == (b, d) => "linear".into(), _ => format!("cubic-bezier({a}, {b}, {c}, {d})") },
            Ease::Steps(n, k) => format!("steps({n}{})", [", start", "", ", jump-none", ", jump-both"][*k as usize % 4]),
            Ease::Points(l) => format!("linear({})", l.iter().map(|p| format!("{} {}%", p.1, p.0 * 100.0)).collect::<Vec<_>>().join(", ")),
        };
        match k {
            "transition-property" => all(&self.prop, "all", |s| s.to_string()),
            "transition-duration" => all(&self.dur, "0s", sec), "transition-delay" => all(&self.wait, "0s", sec),
            "animation-duration" => all(&self.adur, "0s", sec), "animation-delay" => all(&self.await_, "0s", sec),
            "transition-timing-function" => all(&self.ease, "ease", ease), "animation-timing-function" => all(&self.aease, "ease", ease),
            "animation-name" => all(&self.names, "none", |s| s.to_string()),
            "animation-iteration-count" => all(&self.count, "1", |c| if c.is_infinite() { "infinite".into() } else { c.to_string() }),
            "animation-direction" => all(&self.dir, "normal", pick(&["normal", "reverse", "alternate", "alternate-reverse"])),
            "animation-fill-mode" => all(&self.fill, "none", pick(&["none", "backwards", "forwards", "both"])),
            "animation-play-state" => all(&self.held, "running", |h| if *h { "paused" } else { "running" }.into()),
            _ => None,
        }
    }
    /// Hiçbir şeyi hareket ettirmiyor
    pub fn idle(&self) -> bool { !self.plays() && !self.shifts() }
    fn plays(&self) -> bool { self.names.iter().any(|n| &**n != "none") }
    fn shifts(&self) -> bool { self.dur.iter().any(|d| *d > 0.0) || self.wait.iter().any(|d| *d > 0.0) }
}
fn nth<T: Clone>(l: &[T], i: usize, or: T) -> T { if l.is_empty() { or } else { l[i % l.len()].clone() } }

/// `@keyframes`: (yeri 0..1, bildirimleri, eğrisi), sıralı
pub type Frames = Vec<(f32, Vec<Decl>, Option<Ease>)>;
/// `@keyframes` gövdesini okur
pub fn frames(l: Vec<(String, Vec<Decl>)>) -> Frames {
    let mut out: Frames = vec![];
    for (head, decls) in l {
        for p in head.split(',') {
            let p = p.trim().to_ascii_lowercase();
            let Some(at) = (match p.as_str() { "from" => Some(0.0), "to" => Some(1.0), p => p.strip_suffix('%').and_then(|v| v.trim().parse::<f32>().ok()).map(|v| v / 100.0) }).filter(|v| (0.0..=1.0).contains(v)) else { continue };
            let ease = decls.iter().rev().find(|d| &*d.0 == "animation-timing-function").and_then(|d| Ease::read(&d.1));
            let own = decls.iter().filter(|d| !d.2 && !d.0.starts_with("animation") && !d.0.starts_with("transition")).cloned();
            match out.iter_mut().find(|f| f.0 == at) { Some(f) => { f.1.extend(own); f.2 = ease.or(f.2.take()) } None => out.push((at, own.collect(), ease)) }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Ara değeri hesaplanan özellikler
const ALL: [&str; 47] = ["opacity", "transform", "translate", "rotate", "scale", "color", "background-color", "border-top-color", "border-right-color", "border-bottom-color", "border-left-color", "box-shadow", "width", "height", "min-width", "min-height", "max-width", "max-height",
    "margin-top", "margin-right", "margin-bottom", "margin-left", "padding-top", "padding-right", "padding-bottom", "padding-left", "top", "right", "bottom", "left", "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius",
    "border-top-width", "border-right-width", "border-bottom-width", "border-left-width", "font-size", "letter-spacing", "visibility", "flex-grow", "flex-basis", "filter", "background-position", "row-gap", "column-gap"];
/// Kısaltmanın uzunları; tanınmayan ad boş liste verir
fn longs(k: &str) -> &'static [&'static str] {
    match k {
        "all" => &ALL,
        "border-color" => &ALL[7..11],
        "margin" => &ALL[18..22],
        "padding" => &ALL[22..26],
        "inset" => &ALL[26..30],
        "border-radius" => &ALL[30..34],
        "border-width" => &ALL[34..38],
        "gap" => &ALL[45..47],
        "flex" => &ALL[41..43],
        "background" => &["background-color", "background-position"],
        "background-position-x" | "background-position-y" => &["background-position"],
        "border" => &["border-top-color", "border-right-color", "border-bottom-color", "border-left-color", "border-top-width", "border-right-width", "border-bottom-width", "border-left-width"],
        "border-top" => &["border-top-color", "border-top-width"],
        "border-right" => &["border-right-color", "border-right-width"],
        "border-bottom" => &["border-bottom-color", "border-bottom-width"],
        "border-left" => &["border-left-color", "border-left-width"],
        "margin-inline" => &["margin-left", "margin-right"], "margin-block" => &["margin-top", "margin-bottom"],
        "padding-inline" => &["padding-left", "padding-right"], "padding-block" => &["padding-top", "padding-bottom"],
        "margin-inline-start" => &["margin-left"], "margin-inline-end" => &["margin-right"], "inset-inline-start" => &["left"], "inset-inline-end" => &["right"],
        "inline-size" => &["width"], "block-size" => &["height"],
        k => ALL.iter().position(|x| *x == k).map_or(&[], |i| &ALL[i..i + 1]),
    }
}
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];
/// Kenar özelliğinin sırası: `margin-left` → 3
fn side(k: &str, a: &str, b: &str) -> Option<usize> { let k = k.strip_prefix(a)?.strip_suffix(b)?; SIDES.iter().position(|x| *x == k) }

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn numeric(l: &Len) -> bool { !matches!(l, Len::Auto | Len::MinC | Len::MaxC | Len::Fit | Len::Fr(_)) }
fn mix_len(a: &Len, b: &Len, t: f32) -> Option<Len> {
    if a == b { return Some(a.clone()) }
    if !numeric(a) || !numeric(b) { return None }
    Some(match (a, b) {
        (Len::Px(a), Len::Px(b)) => Len::Px(mix(*a, *b, t)),
        (Len::Pct(a), Len::Pct(b)) => Len::Pct(mix(*a, *b, t)),
        (Len::Px(z), Len::Pct(p)) if *z == 0.0 => Len::Pct(p * t),
        (Len::Pct(p), Len::Px(z)) if *z == 0.0 => Len::Pct(p * (1.0 - t)),
        _ => Len::Sum(vec![Len::Mul(1.0 - t, a.clone().into()), Len::Mul(t, b.clone().into())].into()),
    })
}
/// Renkler saydamlıklarıyla çarpılı karışır: saydama geçerken kararmaz
fn mix_color(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let (p, q) = (a.3 as f32 * (1.0 - t), b.3 as f32 * t);
    let al = p + q;
    if al < 0.5 { return Rgba(b.0, b.1, b.2, 0) }
    let m = |x: u8, y: u8| ((x as f32 * p + y as f32 * q) / al).round().clamp(0.0, 255.0) as u8;
    Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), al.round().clamp(0.0, 255.0) as u8)
}
fn mix_shadows(a: &[Shadow], b: &[Shadow], t: f32) -> Option<Vec<Shadow>> {
    let none = |o: &Shadow| Shadow { x: 0.0, y: 0.0, blur: 0.0, spread: 0.0, color: Rgba(o.color.0, o.color.1, o.color.2, 0), ..o.clone() };
    (0..a.len().max(b.len())).map(|i| {
        let (x, y) = match (a.get(i), b.get(i)) { (Some(x), Some(y)) => (x.clone(), y.clone()), (Some(x), None) => (x.clone(), none(x)), (None, Some(y)) => (none(y), y.clone()), _ => return None };
        (x.inset == y.inset).then(|| Shadow { x: mix(x.x, y.x, t), y: mix(x.y, y.y, t), blur: mix(x.blur, y.blur, t).max(0.0), spread: mix(x.spread, y.spread, t), color: mix_color(x.color, y.color, t), ..y })
    }).collect()
}
/// Dönüşümün parçaları: dönme, büyütme, eğme. Dönme kısa yoldan yapılır
fn mix_matrix(a: &[f32; 4], b: &[f32; 4], t: f32) -> [f32; 4] {
    if a[1] == 0.0 && a[2] == 0.0 && b[1] == 0.0 && b[2] == 0.0 { return std::array::from_fn(|i| mix(a[i], b[i], t)) }
    let split = |m: &[f32; 4]| {
        let sx = m[0].hypot(m[1]).max(1e-6);
        let (c, s) = (m[0] / sx, m[1] / sx);
        (s.atan2(c), sx, c * m[2] + s * m[3], c * m[3] - s * m[2])
    };
    let (p, q) = (split(a), split(b));
    let mut turn = q.0 - p.0;
    if turn > std::f32::consts::PI + 1e-3 { turn -= std::f32::consts::TAU } else if turn < -std::f32::consts::PI - 1e-3 { turn += std::f32::consts::TAU }
    let (s, c) = (p.0 + turn * t).sin_cos();
    onto(&[c, s, -s, c], &[mix(p.1, q.1, t), 0.0, mix(p.2, q.2, t), mix(p.3, q.3, t)])
}
const ONE: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
fn bend(s: &Style) -> Bend { s.tf.as_ref().map_or(Bend { go: (ZERO, ZERO), rot: 0.0, sc: (1.0, 1.0), main: None }, |t| (**t).clone()) }

/// `k` iki biçimde farklı mı?
fn differs(a: &Style, b: &Style, k: &str) -> bool {
    if let Some(i) = side(k, "margin-", "") { return a.m[i] != b.m[i] }
    if let Some(i) = side(k, "padding-", "") { return a.p[i] != b.p[i] }
    if let Some(i) = side(k, "", "") { return a.inset[i] != b.inset[i] }
    if let Some(i) = side(k, "border-", "-color") { return a.bc[i].unwrap_or(a.color) != b.bc[i].unwrap_or(b.color) && (a.border(i) > 0.0 || b.border(i) > 0.0) }
    if let Some(i) = side(k, "border-", "-width") { return a.border(i) != b.border(i) }
    match k {
        "opacity" => a.opacity != b.opacity,
        "transform" => a.tf.as_ref().map(|t| &t.main).unwrap_or(&None) != b.tf.as_ref().map(|t| &t.main).unwrap_or(&None),
        "translate" => bend(a).go != bend(b).go,
        "rotate" => bend(a).rot != bend(b).rot,
        "scale" => bend(a).sc != bend(b).sc,
        "color" => a.color != b.color,
        "background-color" => a.bg != b.bg,
        "box-shadow" => a.shadow != b.shadow,
        "width" => a.w != b.w, "height" => a.h != b.h, "min-width" => a.minw != b.minw, "min-height" => a.minh != b.minh, "max-width" => a.maxw != b.maxw, "max-height" => a.maxh != b.maxh,
        "border-top-left-radius" => a.radius[0] != b.radius[0], "border-top-right-radius" => a.radius[1] != b.radius[1], "border-bottom-right-radius" => a.radius[2] != b.radius[2], "border-bottom-left-radius" => a.radius[3] != b.radius[3],
        "font-size" => a.size != b.size,
        "letter-spacing" => a.spacing != b.spacing,
        "visibility" => a.visible != b.visible,
        "flex-grow" => a.grow != b.grow, "flex-basis" => a.basis != b.basis,
        "filter" => a.sieve != b.sieve || a.blur != b.blur,
        "background-position" => a.back.as_ref().map(|b| &b.at) != b.back.as_ref().map(|b| &b.at),
        "row-gap" => a.gap.0 != b.gap.0, "column-gap" => a.gap.1 != b.gap.1,
        _ => false,
    }
}
/// `k`nin `a` ile `b` arasındaki `t` anındaki değerini `o`ya yazar. false: arası yok, değer birden değişir
fn tween(o: &mut Style, a: &Style, b: &Style, k: &str, t: f32) -> bool {
    macro_rules! len { ($($f:tt)+) => { match mix_len(&a.$($f)+, &b.$($f)+, t) { Some(l) => { o.$($f)+ = l; true } None => false } } }
    // Eksi olamayan uzunluklar, eğri aşsa da sıfırın altına inmez
    macro_rules! size { ($($f:tt)+) => { match mix_len(&a.$($f)+, &b.$($f)+, t) { Some(l) => { o.$($f)+ = if let Len::Px(v) = l { Len::Px(v.max(0.0)) } else { l }; true } None => false } } }
    if let Some(i) = side(k, "margin-", "") { return len!(m[i]) }
    if let Some(i) = side(k, "padding-", "") { return size!(p[i]) }
    if let Some(i) = side(k, "", "") { return len!(inset[i]) }
    if let Some(i) = side(k, "border-", "-color") { o.bc[i] = Some(mix_color(a.bc[i].unwrap_or(a.color), b.bc[i].unwrap_or(b.color), t)); return true }
    if let Some(i) = side(k, "border-", "-width") { o.bs[i] = a.bs[i] || b.bs[i]; o.bw[i] = mix(a.border(i), b.border(i), t).max(0.0); return true }
    match k {
        "opacity" => o.opacity = mix(a.opacity, b.opacity, t).clamp(0.0, 1.0),
        "transform" => {
            let (p, q) = (bend(a).main, bend(b).main);
            let (p, q) = (p.unwrap_or((ZERO, ZERO, ONE, false)), q.unwrap_or((ZERO, ZERO, ONE, false)));
            let (Some(x), Some(y)) = (mix_len(&p.0, &q.0, t), mix_len(&p.1, &q.1, t)) else { return false };
            let m = mix_matrix(&p.2, &q.2, t);
            o.bend(|z| z.main = Some((x, y, m, if t < 0.5 { p.3 } else { q.3 })));
        }
        "translate" => { let (p, q) = (bend(a).go, bend(b).go); let (Some(x), Some(y)) = (mix_len(&p.0, &q.0, t), mix_len(&p.1, &q.1, t)) else { return false }; o.bend(|z| z.go = (x, y)) }
        "rotate" => { let v = mix(bend(a).rot, bend(b).rot, t); o.bend(|z| z.rot = v) }
        "scale" => { let (p, q) = (bend(a).sc, bend(b).sc); o.bend(|z| z.sc = (mix(p.0, q.0, t), mix(p.1, q.1, t))) }
        "color" => o.color = mix_color(a.color, b.color, t),
        "background-color" => o.bg = mix_color(a.bg, b.bg, t),
        "box-shadow" => match mix_shadows(a.shadow.as_deref().unwrap_or(&[]), b.shadow.as_deref().unwrap_or(&[]), t) { Some(l) => o.shadow = (!l.is_empty()).then(|| l.into()), None => return false },
        "width" => return size!(w), "height" => return size!(h), "min-width" => return size!(minw), "min-height" => return size!(minh), "max-width" => return size!(maxw), "max-height" => return size!(maxh),
        "border-top-left-radius" => return size!(radius[0]), "border-top-right-radius" => return size!(radius[1]), "border-bottom-right-radius" => return size!(radius[2]), "border-bottom-left-radius" => return size!(radius[3]),
        "font-size" => o.size = mix(a.size, b.size, t).max(0.0),
        "letter-spacing" => o.spacing = mix(a.spacing, b.spacing, t),
        "visibility" => o.visible = if t <= 0.0 { a.visible } else if t >= 1.0 { b.visible } else { a.visible || b.visible },
        "flex-grow" => o.grow = mix(a.grow, b.grow, t).max(0.0),
        "flex-basis" => return size!(basis),
        "filter" => {
            const SAME: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
            o.blur = mix(a.blur, b.blur, t).max(0.0);
            if a.sieve.is_some() || b.sieve.is_some() { let (p, q) = (a.sieve.as_deref().unwrap_or(&SAME), b.sieve.as_deref().unwrap_or(&SAME)); o.sieve = Some(Arc::new(std::array::from_fn(|i| mix(p[i], q[i], t)))) }
        }
        "background-position" => {
            let (Some(p), Some(q)) = (&a.back, &b.back) else { return false };
            let first = vec![(ZERO, ZERO)];
            let (p, q) = (if p.at.is_empty() { &first } else { &p.at }, if q.at.is_empty() { &first } else { &q.at });
            let l: Option<Vec<(Len, Len)>> = (0..p.len().max(q.len())).map(|i| { let (x, y) = (&p[i % p.len()], &q[i % q.len()]); Some((mix_len(&x.0, &y.0, t)?, mix_len(&x.1, &y.1, t)?)) }).collect();
            let (Some(l), Some(back)) = (l, &mut o.back) else { return false };
            Arc::make_mut(back).at = l;
        }
        "row-gap" => return size!(gap.0), "column-gap" => return size!(gap.1),
        _ => return false,
    }
    true
}

/// Aynı işlevlerden kurulu iki `transform` arasındaki; tam tur dönmeler böylece korunur
fn between(a: &str, b: &str, t: f32) -> Option<String> {
    let read = |s: &str| -> Option<Vec<(String, Vec<String>)>> {
        if s.trim() == "none" { return Some(vec![]) }
        words(s).into_iter().map(|f| {
            let (n, a) = func(f)?;
            let (n, a) = (n.to_ascii_lowercase(), commas(a).into_iter().map(|x| x.trim().to_string()).collect::<Vec<_>>());
            let one = |i: usize, or: &str| a.get(i).cloned().unwrap_or(or.into());
            Some(match n.as_str() {
                "translatex" => ("translate".into(), vec![one(0, "0px"), "0px".into()]),
                "translatey" => ("translate".into(), vec!["0px".into(), one(0, "0px")]),
                "translate" | "translate3d" => ("translate".into(), vec![one(0, "0px"), one(1, "0px")]),
                "scalex" => ("scale".into(), vec![one(0, "1"), "1".into()]),
                "scaley" => ("scale".into(), vec!["1".into(), one(0, "1")]),
                "scale" | "scale3d" => ("scale".into(), vec![one(0, "1"), one(1, &one(0, "1"))]),
                "rotatez" => ("rotate".into(), a),
                _ => (n, a),
            })
        }).collect()
    };
    let (mut p, mut q) = (read(a)?, read(b)?);
    let still = |l: &[(String, Vec<String>)]| l.iter().map(|(n, a)| (n.clone(), a.iter().map(|_| match n.as_str() { "scale" => "1", "translate" => "0px", _ => "0deg" }.to_string()).collect::<Vec<_>>())).collect::<Vec<_>>();
    // Biri ötekinin başlangıcıysa eksik işlevler etkisiz sayılır
    if p.len() < q.len() { p.extend(still(&q[p.len()..])) } else if q.len() < p.len() { q.extend(still(&p[q.len()..])) }
    if p.iter().zip(&q).any(|(x, y)| x.0 != y.0 || x.1.len() != y.1.len()) { return None }
    let mut out = String::new();
    for ((n, a), (_, b)) in p.iter().zip(&q) {
        let l = a.iter().zip(b).map(|(a, b)| Some(match n.as_str() {
            "translate" => if a == b { a.clone() } else { format!("calc(({a}) * {} + ({b}) * {t})", 1.0 - t) },
            "scale" => mix(ratio(a)?, ratio(b)?, t).to_string(),
            "rotate" | "rotatex" | "rotatey" | "skew" | "skewx" | "skewy" => { let f = |s: &str| if s == "0" { Some(0.0) } else { angle(s) }; format!("{}deg", mix(f(a)?, f(b)?, t)) }
            _ if a == b => a.clone(),
            _ => return None,
        })).collect::<Option<Vec<_>>>()?;
        out += &format!("{n}({}) ", l.join(","));
    }
    Some(if out.is_empty() { "none".into() } else { out })
}

/// Öğenin biçimi (0) ile `::before` (1) ve `::after` (2) parçalarınınki, hareketler katılmadan
pub type Raw = (Style, Option<Style>, Option<Style>);
fn piece(r: &Raw, p: u8) -> Option<&Style> { match p { 0 => Some(&r.0), 1 => r.1.as_ref(), _ => r.2.as_ref() } }

enum What {
    /// (özellik, eski biçim, varılacak biçim)
    Shift(&'static str, Arc<Style>, Arc<Style>),
    Play { name: Arc<str>, frames: Arc<Frames>, count: f32, dir: u8, fill: u8, /** her karenin biçimi ve neye göre kurulduğu */ cells: Option<(Arc<Raw>, Vec<Style>)> },
}
struct Move { part: u8, what: What, /// Başladığı an (gecikmesi sayılmadan) ve durdurulduysa durduğu an
    from: f64, held: Option<f64>, wait: f32, dur: f32, ease: Ease, /// Betiğe bildirilenler: başladı mı, kaçıncı turda, bitti mi
    begun: bool, round: f32, over: bool }
impl Move {
    fn local(&self, now: f64) -> f32 { (self.held.unwrap_or(now) - self.from) as f32 - self.wait }
    fn whole(&self) -> f32 { match &self.what { What::Shift(..) => self.dur, What::Play { count, .. } => if self.dur > 0.0 { self.dur * count } else { 0.0 } } }
    /// Bu andaki yeri (0..1, tur sayısı); etkisi yoksa None
    fn place(&self, now: f64) -> Option<(f32, f32)> {
        let (t, whole) = (self.local(now), self.whole());
        match &self.what {
            What::Shift(..) => if t >= whole { None } else { Some((if self.dur > 0.0 { (t / self.dur).clamp(0.0, 1.0) } else { 0.0 }, 0.0)) },
            What::Play { count, dir, fill, .. } => {
                let (x, round) = if t < 0.0 { if fill & 1 == 0 { return None } (0.0, 0.0) } else if t >= whole {
                    if fill & 2 == 0 { return None }
                    let n = if count.is_finite() { *count } else { 1.0 };
                    let f = n.fract();
                    if n == 0.0 { (0.0, 0.0) } else if f == 0.0 { (1.0, n - 1.0) } else { (f, n.floor()) }
                } else { let r = t / self.dur; (r.fract(), r.floor()) };
                let odd = round as i64 % 2 == 1;
                Some((if match dir { 0 => false, 1 => true, 2 => odd, _ => !odd } { 1.0 - x } else { x }, round))
            }
        }
    }
}
/// Betiğe gidecek olay: (öğe, parça, olay, özellik ya da canlandırma adı, geçen saniye)
pub type News = (Id, u8, &'static str, Arc<str>, f32);

/// Sayfadaki bütün hareketler
#[derive(Default)]
pub struct Moves {
    by: HashMap<Id, Vec<Move>>,
    /// Sayfanın saati (saniye); bir kare boyunca durur
    pub now: f64,
    /// Sayfa göründü: biçim değişiklikleri artık geçişle olur
    pub live: bool,
    pub news: Vec<News>,
}
impl Moves {
    pub fn has(&self, n: Id) -> bool { self.by.contains_key(&n) }
    /// Betiğin canlandırması; aynı numaralı eskisinin yerine geçer. `t`: süre, bekleme, tekrar, şimdiki yeri
    pub fn add(&mut self, n: Id, i: f64, frames: Arc<Frames>, [dur, wait, count, at]: [f32; 4], (dir, fill, ease): (&str, &str, &str), held: bool) {
        let name: Arc<str> = format!("\u{1}{i}").into();
        let l = self.by.entry(n).or_default();
        l.retain(|m| !matches!(&m.what, What::Play { name: o, .. } if *o == name));
        if l.len() > 200 { return }
        let what = What::Play { name, frames, count: if count < 0.0 { f32::INFINITY } else { count }, dir: way(dir).unwrap_or(0), fill: fills(fill).unwrap_or(0), cells: None };
        l.push(Move { part: 0, what, from: self.now - at as f64, held: held.then_some(self.now), wait, dur: dur.max(0.0), ease: Ease::read(ease).unwrap_or(Ease::Curve([0.0, 0.0, 1.0, 1.0])), begun: false, round: 0.0, over: false });
    }
    pub fn end(&mut self, n: Id, i: f64) -> bool {
        let name = format!("\u{1}{i}");
        let Some(l) = self.by.get_mut(&n) else { return false };
        l.retain(|m| !matches!(&m.what, What::Play { name: o, .. } if **o == *name));
        if l.is_empty() { self.by.remove(&n); }
        true
    }
    pub fn drop(&mut self, n: Id) { self.by.remove(&n); }
    /// Öğenin yeni biçimine göre hareketleri başlatır, değiştirir ya da bitirir. `was`: önceki biçimi; `seen`: hareketleriyle birlikte ekranda duran
    pub fn update(&mut self, n: Id, c: &Cascade, was: Option<(&Raw, &Raw)>, new: &Arc<Raw>) {
        let mut l = self.by.remove(&n).unwrap_or_default();
        let now = self.now;
        for part in 0..3u8 {
            let Some(s) = piece(new, part).filter(|s| s.display != Display::None && new.0.display != Display::None) else { l.retain(|m| m.part != part || matches!(&m.what, What::Play { name, .. } if name.starts_with('\u{1}'))); continue };
            let m = s.motion.as_deref();
            // @keyframes
            let names: Vec<(usize, &Arc<str>)> = m.map_or(vec![], |m| m.names.iter().enumerate().filter(|n| &**n.1 != "none").take(16).collect());
            l.retain(|x| x.part != part || match &x.what { What::Play { name, .. } => name.starts_with('\u{1}') || names.iter().any(|n| n.1 == name), _ => true });
            for (i, name) in names {
                let Some(m) = m else { break };
                let Some(frames) = c.frames(name) else { continue };
                let (wait, dur, ease, held) = (nth(&m.await_, i, 0.0), nth(&m.adur, i, 0.0).max(0.0), nth(&m.aease, i, EASE), nth(&m.held, i, false));
                let (count, dir, fill) = (nth(&m.count, i, 1.0), nth(&m.dir, i, 0), nth(&m.fill, i, 0));
                match l.iter_mut().find(|x| x.part == part && matches!(&x.what, What::Play { name: o, .. } if o == name)) {
                    Some(x) => {
                        (x.wait, x.dur, x.ease) = (wait, dur, ease);
                        match (held, x.held) { (true, None) => x.held = Some(now), (false, Some(t)) => { x.from += now - t; x.held = None } _ => {} }
                        let What::Play { frames: f, count: c0, dir: d0, fill: f0, cells, .. } = &mut x.what else { continue };
                        (*c0, *d0, *f0) = (count, dir, fill);
                        if !Arc::ptr_eq(f, &frames) { *f = frames; *cells = None }
                    }
                    None => l.push(Move { part, what: What::Play { name: name.clone(), frames, count, dir, fill, cells: None }, from: now, held: held.then_some(now), wait, dur, ease, begun: false, round: 0.0, over: false }),
                }
            }
            // transition
            let old = was.and_then(|w| Some((piece(w.0, part)?, piece(w.1, part)?))).filter(|o| o.0.display != Display::None);
            let shifts = m.filter(|m| m.shifts());
            if shifts.is_none() && !l.iter().any(|x| x.part == part && matches!(x.what, What::Shift(..))) { continue }
            let (mut seen, mut target): (Option<Arc<Style>>, Option<Arc<Style>>) = (None, None);
            // Aynı özellik birkaç kez yazıldıysa sonuncusu geçerlidir
            let mut want: Vec<(&'static str, usize)> = vec![];
            if let Some(m) = shifts { for (i, p) in m.prop.iter().enumerate() { for k in longs(p) { want.retain(|w| w.0 != *k); want.push((*k, i)) } } if m.prop.is_empty() { want = ALL.iter().map(|k| (*k, 0)).collect() } }
            l.retain(|x| x.part != part || match &x.what { What::Shift(k, ..) => want.iter().any(|w| w.0 == *k), _ => true });
            let (Some((base, shown)), Some(m)) = (old, shifts) else { continue };
            for (k, i) in want {
                let at = l.iter().position(|x| x.part == part && matches!(&x.what, What::Shift(p, ..) if *p == k));
                let end = match at { Some(i) => match &l[i].what { What::Shift(_, _, to) => to.clone(), _ => continue }, None => { if !differs(base, s, k) { continue } if !self.live { continue } Arc::new(Style::clone(base)) } };
                if at.is_some() && !differs(&end, s, k) { continue }
                if let Some(i) = at { l.remove(i); self.news.push((n, part, "transitioncancel", k.into(), 0.0)) }
                let (dur, wait) = (nth(&m.dur, i, 0.0).max(0.0), nth(&m.wait, i, 0.0));
                if dur + wait <= 0.0 || !differs(shown, s, k) || !tween(&mut s.clone(), shown, s, k, 0.5) { continue }
                let from = seen.get_or_insert_with(|| Arc::new(shown.clone())).clone();
                let to = target.get_or_insert_with(|| Arc::new(s.clone())).clone();
                self.news.push((n, part, "transitionrun", k.into(), 0.0));
                l.push(Move { part, what: What::Shift(k, from, to), from: now, held: None, wait, dur, ease: nth(&m.ease, i, EASE), begun: false, round: 0.0, over: false });
            }
        }
        if !l.is_empty() { self.by.insert(n, l); }
    }
    /// Hareketlerin bu andaki hâli katılmış biçim; etkileri yoksa None
    pub fn dress(&mut self, n: Id, c: &Cascade, up: &Style, base: &Arc<Raw>) -> Option<Raw> {
        let now = self.now;
        let l = self.by.get_mut(&n)?;
        let mut out: Option<Raw> = None;
        // Geçişler canlandırmaların üstündedir
        for shift in [false, true] {
            for m in l.iter_mut().filter(|m| matches!(m.what, What::Shift(..)) == shift) {
                let Some((x, _)) = m.place(now) else { continue };
                if piece(base, m.part).is_none() { continue }
                let own = out.get_or_insert_with(|| (**base).clone());
                let parent = if m.part == 0 { up } else { &base.0 };
                let Some(o) = (match m.part { 0 => Some(&mut own.0), 1 => own.1.as_mut(), _ => own.2.as_mut() }) else { continue };
                match &mut m.what {
                    What::Shift(k, a, b) => { tween(o, a, b, k, m.ease.at(x)); }
                    What::Play { frames, cells, .. } => {
                        if !cells.as_ref().is_some_and(|c| Arc::ptr_eq(&c.0, base)) {
                            let Some(s) = piece(base, m.part) else { continue };
                            let l = frames.iter().map(|f| { let mut s = s.clone(); for d in &f.1 { c.put(&mut s, parent, &d.0, &d.1) } s }).collect();
                            *cells = Some((base.clone(), l));
                        }
                        let (Some((_, cells)), Some(s)) = (cells, piece(base, m.part)) else { continue };
                        play(o, s, parent, frames, cells, c, &m.ease, x);
                    }
                }
            }
        }
        out
    }
    /// Zamanı ilerletir: yeni karesi gereken öğeler. Biten geçişler kalkar, olaylar birikir
    pub fn tick(&mut self, now: f64) -> Vec<Id> {
        self.now = now;
        let mut out = vec![];
        let news = &mut self.news;
        self.by.retain(|n, l| {
            let mut go = false;
            l.retain_mut(|m| {
                if m.over { return true }
                let (t, whole) = (m.local(now), m.whole());
                if t < 0.0 { return true }
                go = true;
                let (kind, name): (_, Arc<str>) = match &m.what { What::Shift(k, ..) => (0, (*k).into()), What::Play { name, .. } => (1, name.clone()) };
                if !m.begun { m.begun = true; news.push((*n, m.part, ["transitionstart", "animationstart"][kind], name.clone(), (-m.wait).max(0.0))) }
                if t >= whole { m.over = true; news.push((*n, m.part, ["transitionend", "animationend"][kind], name, whole)); return kind == 1 }
                let round = if m.dur > 0.0 { (t / m.dur).floor() } else { 0.0 };
                if kind == 1 && round > m.round { m.round = round; news.push((*n, m.part, "animationiteration", name, round * m.dur)) }
                true
            });
            if go { out.push(*n) }
            !l.is_empty() || go
        });
        self.by.retain(|_, l| !l.is_empty());
        out
    }
    /// Bir sonraki karenin en erken anı (saniye)
    pub fn next(&self, last: f64, beat: f64, seen: impl Fn(Id) -> bool) -> Option<f64> {
        self.by.iter().flat_map(|(n, l)| l.iter().map(move |m| (n, m))).filter(|(_, m)| !m.over && m.held.is_none()).map(|(n, m)| {
            let start = m.from + m.wait as f64;
            // Ekranda olmayan sonsuz canlandırma seyrek yoklanır
            start.max(last + if matches!(m.what, What::Play { count, .. } if count.is_infinite()) && !seen(*n) { 0.5 } else { beat })
        }).min_by(f64::total_cmp)
    }
}
/// Canlandırmanın `x` (0..1) anını `o`ya yazar
#[allow(clippy::too_many_arguments)]
fn play(o: &mut Style, base: &Style, parent: &Style, frames: &Frames, cells: &[Style], c: &Cascade, ease: &Ease, x: f32) {
    let names = |i: usize| frames[i].1.iter().map(|d| &*d.0);
    // Bir özelliği yazan önceki ve sonraki kareler
    let around = |has: &dyn Fn(usize) -> bool| {
        let a = (0..frames.len()).rev().find(|i| frames[*i].0 <= x && has(*i));
        let b = (0..frames.len()).find(|i| frames[*i].0 > x && has(*i));
        let (p, q) = (a.map_or(0.0, |i| frames[i].0), b.map_or(1.0, |i| frames[i].0));
        // Son karedeyken ya da karesi yazılmamış uçta öğenin kendi değeri kullanılır
        let b = if b.is_none() && p >= 1.0 { a } else { b };
        let t = if q > p { ((x - p) / (q - p)).clamp(0.0, 1.0) } else { 1.0 };
        (a, b, a.and_then(|i| frames[i].2.as_ref()).unwrap_or(ease).at(t))
    };
    let mut done: Vec<&str> = vec![];
    for i in 0..frames.len() {
        for k in names(i) {
            if done.contains(&k) || k.starts_with("--") { continue }
            done.push(k);
            let l = longs(k);
            let text = |i: Option<usize>, k: &str| i.and_then(|i| frames[i].1.iter().rev().find(|d| &*d.0 == k)).map(|d| &d.1);
            for p in l {
                if *p != k && done.contains(p) { continue }
                if *p != k { done.push(p) }
                let (a, b, t) = around(&|i| names(i).any(|n| n == *p || longs(n).contains(p)));
                if k == "transform" {
                    // Kare yazılmamış uçta öğenin kendi dönüşümü yoksa "none" sayılır
                    let bare = base.tf.as_ref().is_none_or(|t| t.main.is_none());
                    let none: Arc<str> = "none".into();
                    let end = |i: Option<usize>| if i.is_none() && bare { Some(&none) } else { text(i, k) };
                    if let (Some(p), Some(q)) = (end(a), end(b)) {
                        if !p.contains("var(") && !q.contains("var(") { if let Some(v) = between(p, q, t) { c.put(o, parent, k, &v); continue } }
                    }
                }
                let (s, e) = (a.map_or(base, |i| &cells[i]), b.map_or(base, |i| &cells[i]));
                if !tween(o, s, e, p, t) { tween(o, if t < 0.5 { s } else { e }, if t < 0.5 { s } else { e }, p, 0.0); }
            }
            // Ara değeri olmayan özellik yarı yolda değişir
            if l.is_empty() || matches!(k, "background" | "filter") {
                let (a, b, t) = around(&|i| names(i).any(|n| n == k));
                let i = if t < 0.5 { a } else { b };
                if let (true, Some(v)) = (l.is_empty(), text(i, k)) { c.put(o, parent, k, v) }
            }
        }
    }
}
