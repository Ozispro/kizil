// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! CSS okuyucu: kurallar, seçiciler, ortam sorguları ve değerler.
use crate::dom::SHADE;
use crate::dom::{Dom, Id};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

// ---- değerler ----

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);
pub const CLEAR: Rgba = Rgba(0, 0, 0, 0);
pub const BLACK: Rgba = Rgba(0, 0, 0, 255);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Unit { Em, Rem, Vw, Vh, Vmin, Vmax, Ch }

/// Sayılara ve uzunluklara uygulanan CSS işlevleri
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fun { Near, Up, Down, Zero, Mod, Rem, Abs, Hypot, Sign, Sqrt, Pow, Exp, Log, Sin, Cos, Tan }
impl Fun {
    fn named(s: &str) -> Option<Fun> {
        Some(match s {
            "round" => Fun::Near, "mod" => Fun::Mod, "rem" => Fun::Rem, "abs" => Fun::Abs, "hypot" => Fun::Hypot, "sign" => Fun::Sign, "sqrt" => Fun::Sqrt,
            "pow" => Fun::Pow, "exp" => Fun::Exp, "log" => Fun::Log, "sin" => Fun::Sin, "cos" => Fun::Cos, "tan" => Fun::Tan,
            _ => return None,
        })
    }
    fn of(self, v: &[f32]) -> Option<f32> {
        let (a, b) = (*v.first()?, v.get(1).copied());
        let step = b.unwrap_or(1.0);
        let r = match self {
            Fun::Near => (a / step + 0.5).floor() * step,
            Fun::Up => (a / step).ceil() * step,
            Fun::Down => (a / step).floor() * step,
            Fun::Zero => (a / step).trunc() * step,
            Fun::Mod => a - (a / b?).floor() * b?,
            Fun::Rem => a % b?,
            Fun::Abs => a.abs(),
            Fun::Hypot => v.iter().map(|x| x * x).sum::<f32>().sqrt(),
            Fun::Sign => if a == 0.0 { 0.0 } else { a.signum() },
            Fun::Sqrt => a.sqrt(),
            Fun::Pow => a.powf(b?),
            Fun::Exp => a.exp(),
            Fun::Log => b.map_or(a.ln(), |b| a.log(b)),
            Fun::Sin => a.sin(),
            Fun::Cos => a.cos(),
            Fun::Tan => a.tan(),
        };
        r.is_finite().then_some(r)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Len {
    #[default]
    Auto,
    Px(f32),
    Pct(f32),
    U(f32, Unit),
    // Listeler kutulanır: biçimlerin çoğunda boş duran otuz uzunluğun her biri 32 değil 16 bayttır
    Sum(Box<Vec<Len>>),
    Mul(f32, Box<Len>),
    Min(Box<Vec<Len>>),
    Max(Box<Vec<Len>>),
    /// `round()`, `mod()`, `rem()`, `abs()`, `hypot()`
    Fun(Fun, Box<Vec<Len>>),
    MinC,
    MaxC,
    Fit,
    Fr(f32),
}
pub const ZERO: Len = Len::Px(0.0);

/// Uzunlukları piksele çevirmek için gereken ortam
#[derive(Clone, Copy, Debug)]
pub struct Env { pub rem: f32, pub vw: f32, pub vh: f32, /// `0` harfinin yazı boyuna oranı
    pub ch: f32 }

impl Len {
    /// None: auto ya da yüzdenin dayanağı belli değil
    pub fn px(&self, em: f32, base: Option<f32>, e: Env) -> Option<f32> {
        let f = |l: &Len| l.px(em, base, e);
        Some(match self {
            Len::Px(v) => *v,
            Len::Pct(p) => base? * p / 100.0,
            Len::U(v, u) => v * match u {
                Unit::Em => em,
                Unit::Rem => e.rem,
                Unit::Ch => em * e.ch,
                Unit::Vw => e.vw / 100.0,
                Unit::Vh => e.vh / 100.0,
                Unit::Vmin => e.vw.min(e.vh) / 100.0,
                Unit::Vmax => e.vw.max(e.vh) / 100.0,
            },
            Len::Sum(v) => v.iter().map(f).sum::<Option<f32>>()?,
            Len::Mul(k, l) => k * f(l)?,
            Len::Min(v) => v.iter().map(f).collect::<Option<Vec<_>>>()?.into_iter().fold(f32::INFINITY, f32::min),
            Len::Max(v) => v.iter().map(f).collect::<Option<Vec<_>>>()?.into_iter().fold(f32::NEG_INFINITY, f32::max),
            Len::Fun(k, v) => k.of(&v.iter().map(f).collect::<Option<Vec<_>>>()?)?,
            _ => return None,
        })
    }
    /// Yüzdeyle mi yazıldı ya da içinde yüzde var mı?
    pub fn part(&self) -> bool {
        match self { Len::Pct(_) => true, Len::Sum(v) | Len::Min(v) | Len::Max(v) | Len::Fun(_, v) => v.iter().any(Len::part), Len::Mul(_, l) => l.part(), _ => false }
    }
    /// `0` harfinin enine bağlı mı?
    pub fn zero(&self) -> bool {
        match self { Len::U(_, Unit::Ch) => true, Len::Sum(v) | Len::Min(v) | Len::Max(v) | Len::Fun(_, v) => v.iter().any(Len::zero), Len::Mul(_, l) => l.zero(), _ => false }
    }
}

/// Üst düzey boşluk/virgülden böler; parantez ve tırnak içine girmez.
pub fn split(s: &str, sep: impl Fn(char) -> bool) -> Vec<&str> {
    let (mut out, mut depth, mut q, mut start) = (vec![], 0i32, None, 0);
    for (i, c) in s.char_indices() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => q = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, c) if depth <= 0 && sep(c) => {
                out.push(s[start..i].trim());
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out.retain(|x| !x.is_empty());
    out
}
pub fn words(s: &str) -> Vec<&str> {
    split(s, char::is_whitespace)
}
pub fn commas(s: &str) -> Vec<&str> {
    split(s, |c| c == ',')
}
/// `ad(içerik)` → (ad, içerik)
pub fn func(s: &str) -> Option<(&str, &str)> {
    let i = s.find('(')?;
    Some((&s[..i], s[i + 1..].strip_suffix(')')?))
}

pub fn len(s: &str) -> Option<Len> {
    let s = s.trim();
    let low = s.to_ascii_lowercase();
    match low.as_str() {
        "auto" | "none" => return Some(Len::Auto),
        "0" => return Some(ZERO),
        "min-content" => return Some(Len::MinC),
        "max-content" => return Some(Len::MaxC),
        "fit-content" => return Some(Len::Fit),
        "thin" => return Some(Len::Px(1.0)),
        "medium" => return Some(Len::Px(3.0)),
        "thick" => return Some(Len::Px(5.0)),
        _ => {}
    }
    if let Some((f, a)) = func(&low) {
        let all = || commas(a).into_iter().map(|x| calc(x, 0).map(|v| v.0)).collect::<Option<Vec<_>>>();
        return match f {
            "calc" | "-webkit-calc" => calc(a, 0).map(|v| v.0),
            "min" => Some(Len::Min(all()?.into())),
            "max" => Some(Len::Max(all()?.into())),
            "clamp" => {
                let v = all()?;
                (v.len() == 3).then(|| Len::Max(vec![v[0].clone(), Len::Min(vec![v[1].clone(), v[2].clone()].into())].into()))
            }
            "fit-content" => Some(Len::Fit),
            "env" => Some(ZERO),
            _ => apply(f, a, 0).map(|v| v.0),
        };
    }
    let mut i = low.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))?;
    // "3.40282e38px" sonsuz demektir (Tailwind'in yuvarlak köşesi); "1em" ise üslü sayı değildir
    if let Some(e) = low[i..].strip_prefix('e') {
        let n = e.strip_prefix(['+', '-']).unwrap_or(e);
        let k = n.bytes().take_while(u8::is_ascii_digit).count();
        if k > 0 { i = low.len() - n.len() + k }
    }
    let v: f32 = low[..i].parse().ok().filter(|v: &f32| !v.is_nan())?;
    let v = v.clamp(-3e7, 3e7);
    Some(match &low[i..] {
        "px" => Len::Px(v),
        "%" => Len::Pct(v),
        "em" => Len::U(v, Unit::Em),
        "rem" => Len::U(v, Unit::Rem),
        "vw" | "svw" | "dvw" | "lvw" | "vi" => Len::U(v, Unit::Vw),
        "vh" | "svh" | "dvh" | "lvh" | "vb" => Len::U(v, Unit::Vh),
        "vmin" => Len::U(v, Unit::Vmin),
        "vmax" => Len::U(v, Unit::Vmax),
        "ch" => Len::U(v, Unit::Ch), "ex" => Len::U(v * 0.5, Unit::Em), "ic" => Len::U(v, Unit::Em),
        "lh" | "rlh" => Len::U(v * 1.4, Unit::Em),
        "pt" => Len::Px(v * 4.0 / 3.0),
        "pc" => Len::Px(v * 16.0),
        "in" => Len::Px(v * 96.0),
        "cm" => Len::Px(v * 37.795),
        "mm" => Len::Px(v * 3.7795),
        "fr" => Len::Fr(v),
        _ => return None,
    })
}

/// `calc(1.25 / .875)` gibi birimsiz sonuç
pub fn number(s: &str) -> Option<f32> {
    let s = s.trim();
    s.parse().ok().or_else(|| func(s).and_then(|_| match calc(s, 0) { Some((Len::Px(v), true)) => Some(v), _ => None }))
}
/// (uzunluk, birimsiz mi). Birimsiz sayı Px içinde taşınır.
/// Matematik işlevleri. Girdilerin hepsi sayıysa sonuç da sayıdır
fn apply(f: &str, a: &str, depth: u32) -> Option<(Len, bool)> {
    let mut l = commas(a);
    let mut k = Fun::named(f);
    if k == Some(Fun::Near) {
        k = match l.first()?.trim() { "nearest" => Some(Fun::Near), "up" => Some(Fun::Up), "down" => Some(Fun::Down), "to-zero" => Some(Fun::Zero), _ => None };
        if k.is_some() { l.remove(0); } else { k = Some(Fun::Near) }
    }
    // Açılar radyana çevrilir
    let turn = |x: &str| { let x = x.trim(); [("deg", 180.0), ("grad", 200.0), ("rad", std::f32::consts::PI), ("turn", 0.5)].iter().find_map(|(u, n)| Some((Len::Px(x.strip_suffix(u)?.parse::<f32>().ok()? * std::f32::consts::PI / n), true))) };
    let angle = matches!(k, Some(Fun::Sin | Fun::Cos | Fun::Tan));
    let v = l.into_iter().map(|x| if angle { turn(x) } else { None }.or_else(|| calc(x, depth + 1))).collect::<Option<Vec<_>>>()?;
    let plain = v.iter().all(|x| x.1);
    let l: Vec<Len> = v.into_iter().map(|x| x.0).collect();
    let n: Option<Vec<f32>> = l.iter().map(|x| if let Len::Px(v) = x { Some(*v) } else { None }).collect();
    let edge = |v: &[Len]| Len::Max(vec![v[0].clone(), Len::Min(vec![v[1].clone(), v[2].clone()].into())].into());
    if f == "clamp" && l.len() != 3 { return None }
    if let Some(n) = n.filter(|n| !n.is_empty()) {
        let r = match f { "min" => n.iter().copied().fold(f32::INFINITY, f32::min), "max" => n.iter().copied().fold(f32::NEG_INFINITY, f32::max), "clamp" => n[1].min(n[2]).max(n[0]), _ => k?.of(&n)? };
        return Some((Len::Px(r), plain || f == "sign"));
    }
    Some((match f { "min" => Len::Min(l.into()), "max" => Len::Max(l.into()), "clamp" => edge(&l), _ => Len::Fun(k?, l.into()) }, false))
}

fn calc(s: &str, depth: u32) -> Option<(Len, bool)> {
    if depth > 24 {
        return None;
    }
    let s = s.trim();
    // + ve - iki yanında boşluk ister; en sağdakinden böl
    let (mut d, mut add, mut mul) = (0, None, None);
    let b = s.as_bytes();
    for i in 0..b.len() {
        match b[i] {
            b'(' => d += 1,
            b')' => d -= 1,
            b'+' | b'-' if d == 0 && i > 0 && b[i - 1] == b' ' && b.get(i + 1) == Some(&b' ') => add = Some(i),
            b'*' | b'/' if d == 0 => mul = Some(i),
            _ => {}
        }
    }
    if let Some(i) = add {
        let (l, r) = (calc(&s[..i], depth + 1)?, calc(&s[i + 1..], depth + 1)?);
        let k = if b[i] == b'-' { -1.0 } else { 1.0 };
        return Some(match (l, r) {
            ((Len::Px(x), n), (Len::Px(y), m)) if n == m => (Len::Px(x + k * y), n),
            (l, r) => (Len::Sum(vec![l.0, if k < 0.0 { Len::Mul(-1.0, Box::new(r.0)) } else { r.0 }].into()), false),
        });
    }
    if let Some(i) = mul {
        let (l, r) = (calc(&s[..i], depth + 1)?, calc(&s[i + 1..], depth + 1)?);
        let (k, x, n) = match (l, r, b[i]) {
            ((Len::Px(a), true), (Len::Px(c), true), b'/') if c != 0.0 => return Some((Len::Px(a / c), true)),
            (x, (Len::Px(k), true), b'/') if k != 0.0 => (1.0 / k, x.0, x.1),
            (x, (Len::Px(k), true), b'*') => (k, x.0, x.1),
            ((Len::Px(k), true), x, b'*') => (k, x.0, x.1),
            _ => return None,
        };
        return Some((if let Len::Px(v) = x { Len::Px(v * k) } else { Len::Mul(k, Box::new(x)) }, n));
    }
    if let Some(x) = s.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        return calc(x, depth + 1);
    }
    // İç içe `calc()` ayraç gibidir: birimsiz sonuç birimsiz kalır (`calc(calc(max(0, 1)) * 48px)`)
    if let Some((_, a)) = func(s).filter(|(f, _)| matches!(*f, "calc" | "-webkit-calc")) { return calc(a, depth + 1) }
    if let Some((f, a)) = func(s).filter(|(f, _)| matches!(*f, "min" | "max" | "clamp") || Fun::named(f).is_some()) { return apply(f, a, depth + 1) }
    match s { "pi" => return Some((Len::Px(std::f32::consts::PI), true)), "e" => return Some((Len::Px(std::f32::consts::E), true)), _ => {} }
    // Tailwind yuvarlak köşeyi `calc(infinity * 1px)` diye yazar
    if let "infinity" | "-infinity" = s { return Some((Len::Px(if s.starts_with('-') { -1e6 } else { 1e6 }), true)) }
    if let Ok(v) = s.parse::<f32>() {
        return Some((Len::Px(v), true));
    }
    // Renklerdeki açı, derece olarak sayıya döner
    if let Some(v) = [("deg", 1.0), ("grad", 0.9), ("rad", 180.0 / std::f32::consts::PI), ("turn", 360.0)].iter().find_map(|(u, k)| Some(s.strip_suffix(u)?.parse::<f32>().ok()? * k)) { return Some((Len::Px(v), true)) }
    len(s).map(|l| (l, false))
}
/// Yalnız yüzdelerden oluşan hesabın sonucu
fn share(l: &Len) -> Option<f32> {
    Some(match l {
        Len::Pct(v) => *v,
        Len::Px(v) => *v,
        Len::Sum(l) => l.iter().map(share).sum::<Option<f32>>()?,
        Len::Mul(k, l) => k * share(l)?,
        Len::Min(l) => l.iter().map(share).try_fold(f32::INFINITY, |a, b| Some(a.min(b?)))?,
        Len::Max(l) => l.iter().map(share).try_fold(f32::NEG_INFINITY, |a, b| Some(a.max(b?)))?,
        _ => return None,
    })
}

fn to_lab(c: Rgba) -> [f32; 3] {
    let l = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let (r, g, b) = (l(c.0), l(c.1), l(c.2));
    let x = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let y = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let z = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * x + 0.793_617_8 * y - 0.004_072_047 * z, 1.977_998_5 * x - 2.428_592_2 * y + 0.450_593_7 * z, 0.025_904_037 * x + 0.782_771_77 * y - 0.808_675_77 * z]
}
fn from_lab([l, a, b]: [f32; 3], al: u8) -> Rgba {
    let (x, y, z) = (l + 0.396_337_78 * a + 0.215_803_76 * b, l - 0.105_561_346 * a - 0.063_854_17 * b, l - 0.089_484_18 * a - 1.291_485_5 * b);
    let (x, y, z) = (x * x * x, y * y * y, z * z * z);
    let g = |v: f32| ((if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgba(g(4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z), g(-1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z), g(-0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z), al)
}
/// Doğrusal ışıktan renge
fn from_light(c: [f32; 3], al: u8) -> Rgba {
    let g = |v: f32| ((if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgba(g(c[0]), g(c[1]), g(c[2]), al)
}
/// color-mix(in uzay, renk1 %, renk2 %)
fn blend(a: &str) -> Option<Rgba> {
    let v = commas(a);
    let [space, x, y] = v[..] else { return None };
    let part = |s: &str| -> Option<(Rgba, Option<f32>)> {
        let w = words(s);
        let p = w.iter().find_map(|w| w.strip_suffix('%')?.parse::<f32>().ok());
        Some((w.iter().find_map(|w| color(w))?, p.map(|p| (p / 100.0).clamp(0.0, 1.0))))
    };
    let ((c1, p1), (c2, p2)) = (part(x)?, part(y)?);
    let (p, q) = match (p1, p2) { (Some(a), Some(b)) => (a, b), (Some(a), None) => (a, 1.0 - a), (None, Some(b)) => (1.0 - b, b), _ => (0.5, 0.5) };
    let sum = p + q;
    if sum <= 0.0 {
        return None;
    }
    let (p, q, less) = (p / sum, q / sum, sum.min(1.0));
    let (a1, a2) = (c1.3 as f32 / 255.0 * p, c2.3 as f32 / 255.0 * q);
    let al = a1 + a2;
    if al <= 0.0 {
        return Some(CLEAR);
    }
    let out = (al * less * 255.0).round() as u8;
    // Saydamlık payı kadar ağırlık: saydam renkle karışım rengi kirletmez
    if space.contains("ok") {
        let (l, m) = (to_lab(c1), to_lab(c2));
        return Some(from_lab(std::array::from_fn(|i| (l[i] * a1 + m[i] * a2) / al), out));
    }
    let g = |x: u8, y: u8| ((x as f32 * a1 + y as f32 * a2) / al).round() as u8;
    Some(Rgba(g(c1.0, c2.0), g(c1.1, c2.1), g(c1.2, c2.2), out))
}
pub fn color(s: &str) -> Option<Rgba> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        if !h.is_ascii() {
            return None;
        }
        let d: Vec<u8> = h.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
        return Some(match d.len() {
            3 | 4 => Rgba(d[0] * 17, d[1] * 17, d[2] * 17, d.get(3).map_or(255, |a| a * 17)),
            6 | 8 => Rgba(d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], if d.len() == 8 { d[6] * 16 + d[7] } else { 255 }),
            _ => return None,
        });
    }
    if let Some((f, a)) = func(&s) {
        if f == "color-mix" {
            return blend(a);
        }
        if f == "light-dark" {
            return color(commas(a).first()?);
        }
        // Göreli renk: "from <renk> l c h / .5"; bileşen adları `calc()` içinde de geçebilir
        let (mut rel, mut veil) = (String::new(), 255);
        let a = if let Some(r) = a.strip_prefix("from ") {
            let r = r.trim_start();
            let c = color(words(r).first()?)?;
            veil = c.3;
            let u = [c.0, c.1, c.2].map(|v| v as f32 / 255.0);
            let (top, low) = (u[0].max(u[1]).max(u[2]), u[0].min(u[1]).min(u[2]));
            let d = top - low;
            let hue = 60.0 * if d <= 0.0 { 0.0 } else if top == u[0] { ((u[1] - u[2]) / d).rem_euclid(6.0) } else if top == u[1] { (u[2] - u[0]) / d + 2.0 } else { (u[0] - u[1]) / d + 4.0 };
            let l = to_lab(c);
            let v = |t: &str| Some(match (t, f) {
                ("alpha", _) => c.3 as f32 / 255.0,
                ("l", "oklch" | "oklab") => l[0], ("a", "oklab") => l[1], ("b", "oklab") => l[2], ("c", "oklch") => l[1].hypot(l[2]), ("h", "oklch") => l[2].atan2(l[1]).to_degrees().rem_euclid(360.0),
                ("r", "rgb" | "rgba") => c.0 as f32, ("g", "rgb" | "rgba") => c.1 as f32, ("b", "rgb" | "rgba") => c.2 as f32,
                ("r", "color") => u[0], ("g", "color") => u[1], ("b", "color") => u[2],
                ("h", "hsl" | "hsla" | "hwb") => hue, ("w", "hwb") => low * 100.0, ("b", "hwb") => 100.0 - top * 100.0,
                ("l", "hsl" | "hsla") => (top + low) * 50.0,
                ("s", "hsl" | "hsla") => if d <= 0.0 { 0.0 } else { d / (1.0 - (top + low - 1.0).abs()) * 100.0 },
                _ => return None,
            });
            let r = &r[words(r)[0].len()..];
            let mut at = 0;
            while at < r.len() {
                let n = r[at..].find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '%' | '-' | '_'))).unwrap_or(r.len() - at);
                match v(&r[at..at + n]) { Some(x) => rel.push_str(&x.to_string()), None => rel.push_str(&r[at..at + n]) }
                at += n;
                if let Some(c) = r[at..].chars().next() { rel.push(c); at += c.len_utf8() }
            }
            rel.as_str()
        } else { a };
        // `calc()` içindeki bölme işareti ayraç değildir
        let mut p = split(a, |c| c.is_whitespace() || matches!(c, '/' | ','));
        let space = if f == "color" && !p.is_empty() { p.remove(0) } else { "" };
        let num = |i: usize, full: f32| -> Option<f32> {
            let x = *p.get(i)?;
            match x.strip_suffix('%') {
                Some(v) => v.parse::<f32>().ok().map(|v| v / 100.0 * full),
                None if x == "none" => Some(0.0),
                None => match calc(x.strip_prefix("calc").unwrap_or(x), 0)? { (Len::Px(v), true) => Some(v), (l, _) => Some(share(&l)? / 100.0 * full) },
            }
        };
        let al = if p.len() > 3 { (num(3, 1.0)? * 255.0).round() as u8 } else { veil };
        return match f {
            "rgb" | "rgba" => Some(Rgba(num(0, 255.0)?.round() as u8, num(1, 255.0)?.round() as u8, num(2, 255.0)?.round() as u8, al)),
            "hsl" | "hsla" => {
                let (h, s, l) = (num(0, 360.0)?.rem_euclid(360.0) as f64 / 30.0, num(1, 1.0)?, num(2, 1.0)?);
                let (s, l) = (if s > 1.0 { s / 100.0 } else { s }, if l > 1.0 { l / 100.0 } else { l });
                // 25,5 gibi yarımlar küçük sayı türünde aşağı kayar
                let [s, l] = [s, l].map(|v| (v as f64 * 1e6).round() / 1e6);
                let a = s * l.min(1.0 - l);
                let c = |n: f64| {
                    let k = (n + h) % 12.0;
                    (((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255e6).round() / 1e6).round() as u8
                };
                Some(Rgba(c(0.0), c(8.0), c(4.0), al))
            }
            "hwb" => {
                let [w, b] = [num(1, 1.0)?, num(2, 1.0)?].map(|v| if v > 1.0 { v / 100.0 } else { v });
                let (w, b) = if w + b > 1.0 { (w / (w + b), b / (w + b)) } else { (w, b) };
                let c = color(&format!("hsl({} 100% 50%)", num(0, 360.0)?))?;
                let k = |v: u8| (v as f32 * (1.0 - w - b) + w * 255.0).round() as u8;
                Some(Rgba(k(c.0), k(c.1), k(c.2), al))
            }
            "lab" | "lch" => {
                let l = num(0, 100.0)?.clamp(0.0, 100.0);
                let (a, b) = if f == "lab" { (num(1, 125.0)?, num(2, 125.0)?) } else { let (c, h) = (num(1, 150.0)?, num(2, 360.0)?.to_radians()); (c * h.cos(), c * h.sin()) };
                let y = (l + 16.0) / 116.0;
                let k = |t: f32| if t > 6.0 / 29.0 { t * t * t } else { (116.0 * t - 16.0) / 903.296_3 };
                let (x, y, z) = (0.964_295_7 * k(y + a / 500.0), k(y), 0.825_104_6 * k(y - b / 200.0));
                Some(from_light([3.134_136 * x - 1.617_386_3 * y - 0.490_661_95 * z, -0.978_795_5 * x + 1.916_254_6 * y + 0.033_442_73 * z, 0.071_955_38 * x - 0.228_976_83 * y + 1.405_386 * z], al))
            }
            "color" => {
                let c = [num(0, 1.0)?, num(1, 1.0)?, num(2, 1.0)?];
                let light = c.map(|v| if v.abs() <= 0.040_45 { v / 12.92 } else { ((v.abs() + 0.055) / 1.055).powf(2.4) * v.signum() });
                match space {
                    "srgb" => Some(from_light(light, al)),
                    "srgb-linear" => Some(from_light(c, al)),
                    "display-p3" => { let [r, g, b] = light; Some(from_light([1.224_940_2 * r - 0.224_940_18 * g, -0.042_056_955 * r + 1.042_056_9 * g, -0.019_637_555 * r - 0.078_636_04 * g + 1.098_273_6 * b], al)) }
                    _ => None,
                }
            }
            "oklch" | "oklab" => {
                let l = num(0, 1.0)?;
                let (a, b) = if f == "oklab" { (num(1, 0.4)?, num(2, 0.4)?) } else { let (c, h) = (num(1, 0.4)?, num(2, 360.0)?.to_radians()); (c * h.cos(), c * h.sin()) };
                Some(from_lab([l, a, b], al))
            }
            _ => None,
        };
    }
    if s == "transparent" {
        return Some(CLEAR);
    }
    const N: &str = "black 000000 silver c0c0c0 gray 808080 grey 808080 white ffffff maroon 800000 red ff0000 purple 800080 fuchsia ff00ff magenta ff00ff green 008000 lime 00ff00 olive 808000 yellow ffff00 navy 000080 blue 0000ff teal 008080 aqua 00ffff cyan 00ffff orange ffa500 aliceblue f0f8ff antiquewhite faebd7 aquamarine 7fffd4 azure f0ffff beige f5f5dc bisque ffe4c4 blanchedalmond ffebcd blueviolet 8a2be2 brown a52a2a burlywood deb887 cadetblue 5f9ea0 chartreuse 7fff00 chocolate d2691e coral ff7f50 cornflowerblue 6495ed cornsilk fff8dc crimson dc143c darkblue 00008b darkcyan 008b8b darkgoldenrod b8860b darkgray a9a9a9 darkgrey a9a9a9 darkgreen 006400 darkkhaki bdb76b darkmagenta 8b008b darkolivegreen 556b2f darkorange ff8c00 darkorchid 9932cc darkred 8b0000 darksalmon e9967a darkseagreen 8fbc8f darkslateblue 483d8b darkslategray 2f4f4f darkslategrey 2f4f4f darkturquoise 00ced1 darkviolet 9400d3 deeppink ff1493 deepskyblue 00bfff dimgray 696969 dimgrey 696969 dodgerblue 1e90ff firebrick b22222 floralwhite fffaf0 forestgreen 228b22 gainsboro dcdcdc ghostwhite f8f8ff gold ffd700 goldenrod daa520 greenyellow adff2f honeydew f0fff0 hotpink ff69b4 indianred cd5c5c indigo 4b0082 ivory fffff0 khaki f0e68c lavender e6e6fa lavenderblush fff0f5 lawngreen 7cfc00 lemonchiffon fffacd lightblue add8e6 lightcoral f08080 lightcyan e0ffff lightgray d3d3d3 lightgrey d3d3d3 lightgreen 90ee90 lightpink ffb6c1 lightsalmon ffa07a lightseagreen 20b2aa lightskyblue 87cefa lightslategray 778899 lightsteelblue b0c4de lightyellow ffffe0 limegreen 32cd32 linen faf0e6 mediumblue 0000cd mediumpurple 9370db mediumseagreen 3cb371 mediumslateblue 7b68ee mediumvioletred c71585 midnightblue 191970 mintcream f5fffa mistyrose ffe4e1 moccasin ffe4b5 navajowhite ffdead oldlace fdf5e6 olivedrab 6b8e23 orangered ff4500 orchid da70d6 palegoldenrod eee8aa palegreen 98fb98 paleturquoise afeeee palevioletred db7093 papayawhip ffefd5 peachpuff ffdab9 peru cd853f pink ffc0cb plum dda0dd powderblue b0e0e6 rebeccapurple 663399 rosybrown bc8f8f royalblue 4169e1 saddlebrown 8b4513 salmon fa8072 sandybrown f4a460 seagreen 2e8b57 seashell fff5ee sienna a0522d skyblue 87ceeb slateblue 6a5acd slategray 708090 slategrey 708090 snow fffafa springgreen 00ff7f steelblue 4682b4 tan d2b48c thistle d8bfd8 tomato ff6347 turquoise 40e0d0 violet ee82ee wheat f5deb3 whitesmoke f5f5f5 yellowgreen 9acd32 canvas ffffff canvastext 000000 buttonface efefef buttontext 000000 linktext 0000ee field ffffff fieldtext 000000 graytext 808080";
    let mut it = N.split(' ');
    while let (Some(n), Some(h)) = (it.next(), it.next()) {
        if n == s {
            return color(&format!("#{h}"));
        }
    }
    None
}

// ---- seçiciler ----

#[derive(Debug, Clone, PartialEq)]
pub enum Pseudo {
    /** Tam ekran gösterilen öğe */ Full, /** `:popover-open` */ Popped, /** `:modal` */ Modal, /** `:open` */ Open,
    First, Last, Only, FirstT, LastT, OnlyT, Root, Link, Empty, Checked, Disabled, Enabled, Never, /** `:hover` */ Hover, /** `:focus` */ Focus, /** `:focus-visible` */ Caret, /** `:focus-within` */ Near, /** `:target` */ Aim, /** `:valid` mi, `:invalid` mi */ Valid(bool), /** `:placeholder-shown` */ Hint, Always, Required, Optional, Editable, ReadOnly,
    Lang(Vec<String>), /** :dir(rtl) mi */ Dir(bool),
    Nth(i32, i32), NthLast(i32, i32), NthT(i32, i32), NthLastT(i32, i32),
    Not(Vec<Selector>), Is(Vec<Selector>), Has(Vec<Selector>),
    /// Gölge ağacının ev sahibi; boş liste koşulsuzdur
    Host(Vec<Selector>), HostIn(Vec<Selector>),
}
#[derive(Debug, Clone, PartialEq)]
pub struct Attr { name: Arc<str>, op: char, val: Arc<str>, nocase: bool }
/// Çoğu zaman boş olan liste: boşken tek bir işaretçi kadar yer tutar
#[derive(Debug, Clone, PartialEq)]
pub struct Few<T>(Option<Box<Vec<T>>>);
impl<T> Default for Few<T> { fn default() -> Self { Self(None) } }
impl<T> std::ops::Deref for Few<T> { type Target = [T]; fn deref(&self) -> &[T] { self.0.as_ref().map_or(&[], |v| v) } }
impl<T> From<Vec<T>> for Few<T> { fn from(mut v: Vec<T>) -> Self { v.shrink_to_fit(); Self((!v.is_empty()).then(|| Box::new(v))) } }
impl<T> Few<T> { fn push(&mut self, t: T) { self.0.get_or_insert_with(|| Box::new(Vec::with_capacity(1))).push(t) } }
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Compound { pub tag: Option<Arc<str>>, pub id: Option<Arc<str>>, pub classes: Vec<Arc<str>>, attrs: Few<Attr>, pseudos: Few<Pseudo>, /// `::slotted(…)`
    pub slotted: Few<Selector>, /// `::part(…)`
    pub part: Few<Arc<str>> }

thread_local! {
    /// Stil sayfası okunurken geçen adlar ve kısa değerler. Aynı sınıf ve özellik yüzlerce kuralda yinelenir; bellekte bir kez durur
    /// Yeri addan bulunur; aynı yere düşen yeni ad eskisinin yerini alır
    static WORDS: RefCell<Vec<Option<Arc<str>>>> = const { RefCell::new(vec![]) };
}
fn word(s: &str) -> Arc<str> {
    if s.len() > 64 { return s.into() }
    WORDS.with_borrow_mut(|w| {
        if w.is_empty() { return s.into() }
        let mut h = s.len() as u64;
        for c in s.as_bytes().chunks(8) { let mut b = [0; 8]; b[..c.len()].copy_from_slice(c); h = (h.rotate_left(5) ^ u64::from_le_bytes(b)).wrapping_mul(0x9e37_79b9_7f4a_7c15); }
        let at = &mut w[(h >> 51) as usize];
        if let Some(a) = at.as_ref().filter(|a| ***a == *s) { return a.clone() }
        let a: Arc<str> = s.into();
        *at = Some(a.clone());
        a
    })
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum El { None, Before, After, Marker, Placeholder, Backdrop }
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    /// Sağdan sola; bağlaç bir sonrakiyle (soldakiyle) ilişkiyi verir
    pub parts: Vec<(Compound, char)>,
    pub spec: u32,
    pub el: El,
}

fn ident(s: &str) -> usize {
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c == '\\' {
            // Onaltılık kaçış ("\32 xl" = "2xl") ardındaki boşluğu da içerir
            let mut n = 0;
            while n < 6 && it.next_if(|x| x.1.is_ascii_hexdigit()).is_some() {
                n += 1;
            }
            if n == 0 { it.next(); } else { it.next_if(|x| x.1.is_whitespace()); }
        } else if !(c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii()) {
            return i;
        }
    }
    s.len()
}
pub fn unesc(s: &str) -> String {
    if !s.contains('\\') {
        return s.into();
    }
    let mut out = String::new();
    let mut it = s.chars().peekable();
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
            out.extend(it.next());
        } else {
            out.push(u32::from_str_radix(&h, 16).ok().and_then(char::from_u32).unwrap_or('\u{FFFD}'));
            it.next_if(|c| c.is_whitespace());
        }
    }
    out
}
fn nth(s: &str) -> Option<(i32, i32)> {
    let s = s.split(" of ").next()?.replace(' ', "").to_ascii_lowercase();
    match s.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    match s.split_once('n') {
        Some((a, b)) => Some((match a { "" | "+" => 1, "-" => -1, a => a.parse().ok()? }, if b.is_empty() { 0 } else { b.parse().ok()? })),
        None => Some((0, s.parse().ok()?)),
    }
}

pub fn selectors(s: &str, depth: u32) -> Option<Vec<Selector>> {
    let l = commas(s);
    if l.is_empty() || depth > 6 {
        return None;
    }
    l.into_iter().map(|x| selector(x, depth)).collect()
}

fn selector(s: &str, depth: u32) -> Option<Selector> {
    let mut parts: Vec<(Compound, char)> = vec![];
    let (mut c, mut any, mut spec, mut el) = (Compound::default(), false, 0u32, El::None);
    let mut r = s.trim();
    let mut comb = ' ';
    while !r.is_empty() {
        let ch = r.chars().next()?;
        if ch.is_whitespace() || matches!(ch, '>' | '+' | '~') {
            let t = r.trim_start();
            let k = t.chars().next()?;
            let (k, rest) = if matches!(k, '>' | '+' | '~') { (k, t[1..].trim_start()) } else { (' ', t) };
            if any {
                parts.push((std::mem::take(&mut c), comb));
            } else if !parts.is_empty() || depth == 0 {
                return None;
            }
            any = false;
            comb = k;
            r = rest;
            continue;
        }
        any = true;
        match ch {
            '*' => r = &r[1..],
            '#' | '.' => {
                let n = ident(&r[1..]);
                if n == 0 {
                    return None;
                }
                let v = word(&unesc(&r[1..1 + n]));
                if ch == '#' {
                    c.id = Some(v);
                    spec += 1 << 16;
                } else {
                    if c.classes.is_empty() { c.classes.reserve_exact(1) }
                    c.classes.push(v);
                    spec += 1 << 8;
                }
                r = &r[1 + n..];
            }
            '[' => {
                let e = split(r, |c| c == '\0').first().and_then(|_| {
                    let mut q = None;
                    r.char_indices().find(|(_, c)| match q { Some(x) => { if *c == x { q = None } false } None => { if matches!(c, '"' | '\'') { q = Some(*c) } *c == ']' } }).map(|x| x.0)
                })?;
                let body = r[1..e].trim();
                r = &r[e + 1..];
                let i = body.find('=');
                let (name, op, val) = match i {
                    None => (body, 'e', ""),
                    Some(i) => {
                        let p = body[..i].chars().last().filter(|c| "~|^$*".contains(*c));
                        (&body[..i - p.map_or(0, |_| 1)], p.unwrap_or('='), body[i + 1..].trim())
                    }
                };
                let (val, nocase) = val.strip_suffix(" i").map_or((val, false), |v| (v.trim(), true));
                let val = val.strip_suffix(" s").unwrap_or(val).trim();
                let val = val.strip_prefix(['"', '\'']).and_then(|v| v.strip_suffix(['"', '\''])).unwrap_or(val);
                c.attrs.push(Attr { name: word(&name.trim().to_ascii_lowercase()), op, val: word(&unesc(val)), nocase });
                spec += 1 << 8;
            }
            ':' => {
                let two = r.starts_with("::");
                let r2 = &r[1 + two as usize..];
                let n = ident(r2);
                let name = r2[..n].to_ascii_lowercase();
                r = &r2[n..];
                let mut arg = "";
                if r.starts_with('(') {
                    let mut d = 0;
                    let e = r.char_indices().find(|(_, c)| { d += match c { '(' => 1, ')' => -1, _ => 0 }; d == 0 })?.0;
                    arg = r[1..e].trim();
                    r = &r[e + 1..];
                }
                let sub = |spec: &mut u32| -> Option<Vec<Selector>> {
                    // Tanımadığımız parçalar listeyi bozmasın
                    let v: Vec<_> = commas(arg).into_iter().filter_map(|x| selector(x, depth + 1)).collect();
                    *spec += v.iter().map(|s| s.spec).max().unwrap_or(0);
                    (depth < 6).then_some(v)
                };
                // `:not()` ile `:has()` öyle değildir: tek tanınmayan parça kuralı düşürür
                let all = |spec: &mut u32| sub(spec).filter(|v| v.len() == commas(arg).len());
                let p = match name.as_str() {
                    "before" => { el = El::Before; continue }
                    "after" => { el = El::After; continue }
                    "marker" => { el = El::Marker; continue }
                    "placeholder" => { el = El::Placeholder; continue }
                    "backdrop" => { el = El::Backdrop; continue }
                    "slotted" if two => { c.slotted = sub(&mut spec)?.into(); if c.slotted.is_empty() { return None } spec += 1; continue }
                    "part" if two => { c.part = arg.split_whitespace().map(word).collect::<Vec<_>>().into(); if c.part.is_empty() { return None } spec += 1; continue }
                    // Geçerli ama çizmediğimiz sözde öğeler listeyi bozmaz, yalnızca eşleşmez
                    n if two && (n.starts_with("-webkit-") || matches!(n, "selection" | "file-selector-button" | "first-line" | "first-letter" | "cue" | "details-content" | "highlight" | "target-text" | "spelling-error" | "grammar-error" | "view-transition" | "scroll-marker" | "scroll-button" | "checkmark" | "picker-icon")) => Pseudo::Never,
                    _ if two => return None,
                    "first-child" => Pseudo::First,
                    "last-child" => Pseudo::Last,
                    "only-child" => Pseudo::Only,
                    "first-of-type" => Pseudo::FirstT,
                    "last-of-type" => Pseudo::LastT,
                    "only-of-type" => Pseudo::OnlyT,
                    "root" | "scope" => Pseudo::Root,
                    "link" | "any-link" | "-webkit-any-link" => Pseudo::Link,
                    "empty" => Pseudo::Empty,
                    "checked" => Pseudo::Checked,
                    "fullscreen" | "-webkit-full-screen" => Pseudo::Full,
                    "popover-open" => Pseudo::Popped,
                    "modal" => Pseudo::Modal,
                    "open" => Pseudo::Open,
                    "disabled" => Pseudo::Disabled,
                    "enabled" => Pseudo::Enabled,
                    "defined" => Pseudo::Always,
                    "required" => Pseudo::Required,
                    "optional" => Pseudo::Optional,
                    "read-write" => Pseudo::Editable,
                    "read-only" => Pseudo::ReadOnly,
                    "lang" if !arg.is_empty() => Pseudo::Lang(commas(arg).into_iter().map(|x| x.trim_matches(['"', '\'']).to_ascii_lowercase()).collect()),
                    "dir" => Pseudo::Dir(arg.trim().eq_ignore_ascii_case("rtl")),
                    "nth-child" => { let (a, b) = nth(arg)?; Pseudo::Nth(a, b) }
                    "nth-last-child" => { let (a, b) = nth(arg)?; Pseudo::NthLast(a, b) }
                    "nth-of-type" => { let (a, b) = nth(arg)?; Pseudo::NthT(a, b) }
                    "nth-last-of-type" => { let (a, b) = nth(arg)?; Pseudo::NthLastT(a, b) }
                    "not" => Pseudo::Not(all(&mut spec)?),
                    "is" | "matches" | "-webkit-any" => Pseudo::Is(sub(&mut spec)?),
                    "where" => Pseudo::Is(sub(&mut 0)?),
                    "has" => Pseudo::Has(all(&mut spec)?),
                    "host" => Pseudo::Host(if arg.is_empty() { vec![] } else { sub(&mut spec)? }),
                    "host-context" => Pseudo::HostIn(sub(&mut spec)?),
                    "hover" => Pseudo::Hover,
                    "focus" => Pseudo::Focus,
                    "focus-visible" => Pseudo::Caret,
                    "focus-within" => Pseudo::Near,
                    "target" => Pseudo::Aim,
                    "valid" => Pseudo::Valid(true),
                    "invalid" => Pseudo::Valid(false),
                    "placeholder-shown" => Pseudo::Hint,
                    "local-link" | "past" | "future" | "playing" | "paused" | "buffering" | "stalled" | "seeking" | "muted" | "picture-in-picture" | "user-valid" | "state" | "has-slotted" | "blank" | "active-view-transition" | "active" | "visited" | "indeterminate" | "user-invalid" | "autofill" | "-webkit-autofill" | "target-within" | "default" | "in-range" | "out-of-range" | "current" => Pseudo::Never,
                    _ => return None,
                };
                if !matches!(p, Pseudo::Not(_) | Pseudo::Is(_) | Pseudo::Has(_)) {
                    spec += 1 << 8;
                }
                c.pseudos.push(p);
            }
            '&' => r = &r[1..],
            _ => {
                let n = ident(r);
                if n == 0 || c.tag.is_some() {
                    return None;
                }
                c.tag = Some(word(&unesc(&r[..n]).to_ascii_lowercase()));
                spec += 1;
                r = r[n..].strip_prefix('|').unwrap_or(&r[n..]);
            }
        }
    }
    if !any {
        return None;
    }
    parts.push((c, comb));
    parts.shrink_to_fit();
    parts.reverse();
    Some(Selector { parts, spec: spec + (el != El::None) as u32, el })
}

/// Adın hızlı karşılaştırılan özeti. `k`: `.` sınıf, `#` kimlik, `<` etiket, `[` öznitelik. Sıfır "yok" demektir
pub fn hash(k: u8, s: &str) -> u32 {
    let low = matches!(k, b'<' | b'[');
    s.bytes().fold(0x811c_9dc5 ^ k as u32 * 0x0101_0101, |h, b| (h ^ if low { b.to_ascii_lowercase() } else { b } as u32).wrapping_mul(0x0100_0193)).max(1)
}
/// Öğenin adları: etiketi, kimliği, sınıfları; istenirse öznitelikleri
pub fn names(d: &Dom, n: Id, attrs: bool, f: &mut dyn FnMut(u32)) {
    let crate::dom::Data::Elem { tag, attrs: l } = &d.nodes[n].data else { return };
    f(hash(b'<', tag));
    for (k, v) in l {
        match k.as_str() { "class" => v.split_ascii_whitespace().for_each(|c| f(hash(b'.', c))), "id" => f(hash(b'#', v)), _ => {} }
        if attrs { f(hash(b'[', k)) }
    }
}
/// Bir öğenin üstünde bulunabilecek adlar (Bloom süzgeci): "yok" cevabı kesindir, "var" cevabına ayrıca bakılır
#[derive(Clone, Default)]
pub struct Sieve([u64; 16]);
impl Sieve {
    pub fn add(&mut self, h: u32) { for b in [h & 1023, h >> 11 & 1023] { self.0[b as usize / 64] |= 1 << (b % 64) } }
    pub fn has(&self, h: u32) -> bool { [h & 1023, h >> 11 & 1023].iter().all(|b| self.0[*b as usize / 64] >> (b % 64) & 1 == 1) }
}

/// Seçici aranırken düğümlere bırakılan izler: çocuklar değişince kuralların nerede yeniden aranacağını söyler
#[derive(Default)]
pub struct Marks(std::cell::RefCell<Vec<u8>>);
impl Marks {
    /// Çocukların kaçıncı olduğuna ya da kardeşine bakıldı: yalnızca kendileri, içlerindekiler de
    pub const ROW: u8 = 1;
    pub const ROWS: u8 = 2;
    /// `:empty`: kendisi, içindekiler
    pub const VOID: u8 = 4;
    pub const VOIDS: u8 = 8;
    /// `:has()`: içinde ne değişse kendisine, içindekilere yeniden bakılır
    pub const HAS: u8 = 16;
    pub const HASS: u8 = 32;
    /// `:empty + p`: içi değişince sonraki kardeşlere ve içlerindekilere yeniden bakılır
    pub const WIDE: u8 = 64;
    pub fn get(&self, n: Id) -> u8 { self.0.borrow().get(n).copied().unwrap_or(0) }
    fn put(&self, n: Id, m: u8) {
        let mut l = self.0.borrow_mut();
        if l.len() <= n { l.resize(n + n / 4 + 16, 0) }
        l[n] |= m;
    }
}
/// Aramanın yeri: iz bırakılacak mı ve bakılan öğe, kuralın uygulanacağı öğenin kendisi mi, üstü mü (`over`) yoksa
/// onun ya da bir üstünün kardeşi mi (`side`)
#[derive(Clone, Copy, Default)]
pub struct Ctx<'a> { pub marks: Option<&'a Marks>, pub over: bool, pub side: bool }
impl Ctx<'_> {
    fn up(self) -> Self { Ctx { over: true, side: false, ..self } }
    fn beside(self) -> Self { Ctx { side: true, ..self } }
    fn put(&self, n: Option<Id>, own: u8) { if let (Some(m), Some(n)) = (self.marks, n) { m.put(n, if self.over { own << 1 } else { own }) } }
}

type Places = HashMap<(Id, bool, bool), i32>;
thread_local! {
    /// Kardeş sıraları. Yalnızca belge değişmezken (`Steady` yaşarken) tutulur.
    static PLACES: std::cell::RefCell<Option<Places>> = const { std::cell::RefCell::new(None) };
}
/// Yaşadığı sürece belge değişmeyecek demektir: `:nth-child` sıraları bir kez sayılır.
/// Bu olmadan uzun listelerde her öğe için bütün kardeşler baştan sayılır.
pub struct Steady(());
impl Steady {
    pub fn new() -> Self {
        PLACES.with(|p| *p.borrow_mut() = Some(HashMap::new()));
        Steady(())
    }
}
impl Drop for Steady {
    fn drop(&mut self) {
        PLACES.with(|p| *p.borrow_mut() = None);
    }
}

fn index(d: &Dom, n: Id, same: bool, last: bool) -> i32 {
    let Some(p) = d.nodes[n].parent else { return 1 };
    let cached = PLACES.with(|m| {
        let mut m = m.borrow_mut();
        let m = m.as_mut()?;
        if let Some(i) = m.get(&(n, same, last)) {
            return Some(*i);
        }
        // Bir kardeş sorulunca hepsi birden sayılır
        let mut seen: HashMap<&str, i32> = HashMap::new();
        let mut put = |k: Id| {
            let c = seen.entry(if same { d.tag(k) } else { "" }).or_insert(0);
            *c += 1;
            m.insert((k, same, last), *c);
        };
        if last { d.elem_kids(p).rev().for_each(&mut put) } else { d.elem_kids(p).for_each(&mut put) }
        m.get(&(n, same, last)).copied()
    });
    if let Some(i) = cached {
        return i;
    }
    let ok = |k: &Id| !same || d.tag(*k) == d.tag(n);
    let c = if last { d.elem_kids(p).rev().filter(ok).position(|k| k == n) } else { d.elem_kids(p).filter(ok).position(|k| k == n) };
    c.map_or(1, |x| x as i32 + 1)
}

fn field(d: &Dom, n: Id) -> bool {
    matches!(d.tag(n), "input" | "select" | "textarea")
}
fn control(d: &Dom, n: Id) -> bool {
    field(d, n) || d.tag(n) == "button"
}
/// Kendisi ya da içinde bulunduğu `<fieldset disabled>` kapalı; ilk `<legend>` içindekiler açık kalır
fn disabled(d: &Dom, n: Id) -> bool {
    if d.attr(n, "disabled").is_some() {
        return true;
    }
    let up = |f: &dyn Fn(&Dom, Id) -> bool| d.nodes[n].parent.and_then(|p| d.up(p, |d, x| f(d, x)));
    let Some(set) = up(&|d, x| d.tag(x) == "fieldset" && d.attr(x, "disabled").is_some()).filter(|_| control(d, n)) else { return false };
    let legend = d.elem_kids(set).find(|k| d.tag(*k) == "legend");
    legend.is_none() || up(&|_, x| Some(x) == legend).is_none()
}
/// Alanın içindeki yazı: kullanıcının yazdığı, yoksa sayfada yazılı olan
fn worth(d: &Dom, n: Id) -> std::borrow::Cow<'_, str> {
    if let Some(v) = d.vals.get(&n).filter(|_| d.tag(n) != "select") { return v.as_str().into() }
    match d.tag(n) {
        "textarea" => d.text(n).into(),
        "select" => d.picked(n).first().map(|x| crate::layout::option_value(d, *x)).unwrap_or_default().into(),
        _ => d.attr(n, "value").unwrap_or("").into(),
    }
}
/// Kutu ya da seçenek düğmesi işaretli mi
fn marked(d: &Dom, n: Id) -> bool {
    d.attr(n, "type").is_some_and(|t| t.eq_ignore_ascii_case("checkbox") || t.eq_ignore_ascii_case("radio")) && d.vals.get(&n).map_or(d.attr(n, "checked").is_some(), |v| v == "1")
}
/// Listenin seçili seçeneği mi; hiçbiri seçilmemişse ilki seçilidir
fn chosen(d: &Dom, n: Id) -> bool {
    match d.up(n, |d, x| d.tag(x) == "select") {
        Some(s) if d.attr(s, "multiple").is_none() => d.picked(s).first() == Some(&n),
        _ => d.vals.get(&n).map_or(d.attr(n, "selected").is_some(), |v| v == "1"),
    }
}
/// Alan kurallarına uyuyor mu (`required`, `type=email` …). Denetlenmeyen öğede `None`
pub fn sound(d: &Dom, n: Id) -> Option<bool> {
    let tag = d.tag(n);
    if matches!(tag, "form" | "fieldset") {
        let mut ok = true;
        d.walk(n, &mut |d, x| { ok &= !control(d, x) || sound(d, x) != Some(false); ok });
        for x in d.owners.iter().filter(|x| *x.1 == n && d.owner(*x.0) == Some(n)) { ok &= !control(d, *x.0) || sound(d, *x.0) != Some(false) }
        return Some(ok);
    }
    if !control(d, n) || disabled(d, n) || d.attr(n, "readonly").is_some() { return None }
    let kind = d.attr(n, "type").unwrap_or("").to_ascii_lowercase();
    if tag == "button" { return (!matches!(kind.as_str(), "button" | "reset")).then_some(true) }
    if tag == "input" && matches!(kind.as_str(), "hidden" | "button" | "reset") { return None }
    let need = d.attr(n, "required").is_some();
    if tag == "input" && matches!(kind.as_str(), "checkbox" | "radio") {
        let Some(name) = d.attr(n, "name").filter(|_| kind == "radio") else { return Some(!need || marked(d, n)) };
        // Seçenek düğmelerinden biri gerekliyse hepsi gereklidir; biri seçiliyse hepsi doğrudur
        let (mut hit, mut need, form) = (false, need, d.owner(n));
        d.walk(form.unwrap_or(0), &mut |d, x| { if d.tag(x) == "input" && d.attr(x, "name") == Some(name) { hit |= marked(d, x); need |= d.attr(x, "required").is_some() } !hit });
        return Some(hit || !need);
    }
    let v = worth(d, n);
    if v.is_empty() { return Some(!need) }
    if tag != "input" { return Some(true) }
    let num = |a: &str| d.attr(n, a).and_then(|v| v.trim().parse::<f64>().ok());
    Some(match kind.as_str() {
        "email" => v.split(',').take(if d.attr(n, "multiple").is_some() { usize::MAX } else { 1 }).all(|m| mail(m.trim())) && (d.attr(n, "multiple").is_some() || !v.contains(',')),
        "url" => url::Url::parse(v.trim()).is_ok(),
        "number" | "range" => v.trim().parse::<f64>().is_ok_and(|x| {
            let whole = |s: f64| { let q = (x - num("min").unwrap_or(0.0)) / s; (q - q.round()).abs() < 1e-6 };
            num("min").is_none_or(|m| x >= m) && num("max").is_none_or(|m| x <= m) && (kind == "range" || match d.attr(n, "step") { Some(s) if s.eq_ignore_ascii_case("any") => true, s => whole(s.and_then(|s| s.trim().parse().ok()).filter(|s: &f64| *s > 0.0).unwrap_or(1.0)) })
        }),
        "date" | "month" | "week" | "time" | "datetime-local" => d.attr(n, "min").is_none_or(|m| &*v >= m) && d.attr(n, "max").is_none_or(|m| &*v <= m),
        _ => true,
    })
}
fn mail(v: &str) -> bool {
    let Some((a, b)) = v.split_once('@') else { return false };
    let part = |p: &str| !p.is_empty() && p.len() < 64 && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    !a.is_empty() && a.bytes().all(|c| c.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&c)) && b.split('.').all(part)
}
/// İçine yazı yazılabilen alan
fn editable(d: &Dom, n: Id) -> bool {
    let kind = d.attr(n, "type").unwrap_or("").to_ascii_lowercase();
    (d.tag(n) == "textarea" || d.tag(n) == "input" && !matches!(kind.as_str(), "checkbox" | "radio" | "file" | "hidden" | "range" | "color" | "submit" | "button" | "reset" | "image"))
        && d.attr(n, "readonly").is_none()
        && !disabled(d, n)
}

/// Sınıf listesinde bu ad var mı
fn has_class(l: &str, x: &str) -> bool {
    match l.len().cmp(&x.len()) {
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => l == x,
        _ => l.split_ascii_whitespace().any(|y| x == y),
    }
}
impl Compound {
    fn matches(&self, d: &Dom, n: Id, c: Ctx) -> bool {
        self.slotted.is_empty() && self.part.is_empty() && self.bare(d, n, c)
    }
    /// Gölge kökü yalnızca `:host` ile seçilir; o da ev sahibine bakar
    fn host(&self, d: &Dom, n: Id, c: Ctx) -> bool {
        let Some(h) = d.nodes[n].parent else { return false };
        self.tag.is_none() && self.id.is_none() && self.classes.is_empty() && self.attrs.is_empty() && !self.pseudos.is_empty() && self.pseudos.iter().all(|p| match p {
            Pseudo::Host(l) => l.is_empty() || l.iter().any(|s| s.fits(d, h, c.up())),
            Pseudo::HostIn(l) => { let mut x = Some(h); while let Some(k) = x { if d.is_elem(k) && l.iter().any(|s| s.fits(d, k, c.up())) { return true } x = d.over(k) } false }
            Pseudo::Is(l) => l.iter().any(|s| s.fits(d, n, c.up())),
            Pseudo::Not(l) => !l.iter().any(|s| s.fits(d, h, c.up())),
            Pseudo::Always => true,
            _ => false,
        })
    }
    /// `::slotted` ve `::part` dışındaki koşullar
    fn bare(&self, d: &Dom, n: Id, c: Ctx) -> bool {
        if d.tag(n) == SHADE { return self.host(d, n, c) }
        if self.tag.as_ref().is_some_and(|t| &**t != d.tag(n) && !d.tag(n).eq_ignore_ascii_case(t)) || self.id.as_ref().is_some_and(|i| d.attr(n, "id") != Some(i)) {
            return false;
        }
        if !self.classes.is_empty() {
            let Some(l) = d.attr(n, "class") else { return false };
            if !self.classes.iter().all(|x| has_class(l, x)) {
                return false;
            }
        }
        let at = |a: &Attr| {
            let Some(v) = d.attr(n, &a.name) else { return false };
            let (lv, lw);
            let (v, w) = if a.nocase { (lv, lw) = (v.to_lowercase(), a.val.to_lowercase()); (lv.as_str(), lw.as_str()) } else { (v, &*a.val) };
            match a.op {
                'e' => true,
                '=' => v == w,
                '~' => v.split_ascii_whitespace().any(|x| x == w),
                '|' => v == w || v.strip_prefix(w).is_some_and(|r| r.starts_with('-')),
                '^' => !w.is_empty() && v.starts_with(w),
                '$' => !w.is_empty() && v.ends_with(w),
                _ => !w.is_empty() && v.contains(w),
            }
        };
        let hit = |i: i32, a: i32, b: i32| if a == 0 { i == b } else { (i - b) % a == 0 && (i - b) / a >= 0 };
        let index = |d: &Dom, n: Id, same: bool, last: bool| { c.put(d.nodes[n].parent, Marks::ROW); index(d, n, same, last) };
        self.attrs.iter().all(at)
            && self.pseudos.iter().all(|p| match p {
                Pseudo::First => index(d, n, false, false) == 1,
                Pseudo::Last => index(d, n, false, true) == 1,
                Pseudo::Only => index(d, n, false, false) == 1 && index(d, n, false, true) == 1,
                Pseudo::FirstT => index(d, n, true, false) == 1,
                Pseudo::LastT => index(d, n, true, true) == 1,
                Pseudo::OnlyT => index(d, n, true, false) == 1 && index(d, n, true, true) == 1,
                Pseudo::Nth(a, b) => hit(index(d, n, false, false), *a, *b),
                Pseudo::NthLast(a, b) => hit(index(d, n, false, true), *a, *b),
                Pseudo::NthT(a, b) => hit(index(d, n, true, false), *a, *b),
                Pseudo::NthLastT(a, b) => hit(index(d, n, true, true), *a, *b),
                Pseudo::Root => d.tag(n) == "html",
                Pseudo::Link => matches!(d.tag(n), "a" | "area") && d.attr(n, "href").is_some(),
                Pseudo::Empty => ({ if c.side { Ctx { over: false, ..c }.put(Some(n), Marks::WIDE) } else { c.put(Some(n), Marks::VOID) } true }) && d.nodes[n].kids.iter().all(|k| matches!(&d.nodes[*k].data, crate::dom::Data::Comment(_)) || matches!(&d.nodes[*k].data, crate::dom::Data::Text(t) if t.is_empty())),
                Pseudo::Full => d.full == Some(n),
                Pseudo::Popped => d.tops.contains(&(n, false)),
                Pseudo::Modal => d.tops.contains(&(n, true)) || d.full == Some(n),
                Pseudo::Open => matches!(d.tag(n), "details" | "dialog") && d.attr(n, "open").is_some(),
                Pseudo::Checked => match d.tag(n) { "option" => chosen(d, n), "input" => marked(d, n), _ => false },
                Pseudo::Hover => d.hot.contains(&n),
                Pseudo::Focus => d.near.first() == Some(&n),
                Pseudo::Caret => d.near.first() == Some(&n) && editable(d, n),
                Pseudo::Near => d.near.contains(&n),
                Pseudo::Aim => d.aim == Some(n),
                Pseudo::Valid(v) => sound(d, n) == Some(*v),
                Pseudo::Hint => editable(d, n) && d.attr(n, "placeholder").is_some() && worth(d, n).is_empty(),
                Pseudo::Disabled => disabled(d, n),
                Pseudo::Enabled => control(d, n) && !disabled(d, n),
                Pseudo::Required => field(d, n) && d.attr(n, "required").is_some(),
                Pseudo::Optional => field(d, n) && d.attr(n, "required").is_none(),
                Pseudo::Editable => editable(d, n),
                Pseudo::ReadOnly => !editable(d, n),
                // En yakın `lang`; `tr`, `tr-TR` ile de eşleşir
                Pseudo::Dir(rtl) => *rtl == d.up(n, |d, x| d.attr(x, "dir").is_some_and(|v| v.eq_ignore_ascii_case("rtl") || v.eq_ignore_ascii_case("ltr"))).and_then(|x| d.attr(x, "dir")).is_some_and(|v| v.eq_ignore_ascii_case("rtl")),
                Pseudo::Lang(l) => d.up(n, |d, x| d.attr(x, "lang").is_some()).and_then(|x| d.attr(x, "lang")).is_some_and(|v| {
                    let v = v.trim().to_ascii_lowercase();
                    l.iter().any(|w| !w.is_empty() && v.strip_prefix(w.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('-')))
                }),
                Pseudo::Never | Pseudo::Host(_) | Pseudo::HostIn(_) => false,
                Pseudo::Always => true,
                Pseudo::Not(l) => !l.iter().any(|s| s.fits(d, n, c)),
                Pseudo::Is(l) => l.iter().any(|s| s.fits(d, n, c)),
                Pseudo::Has(l) => {
                    if c.side { c.up().put(d.nodes[n].parent, Marks::HAS) } else { c.put(Some(n), Marks::HAS) }
                    let (mut found, mut left) = (false, 400);
                    let mut look = |at: Id| d.walk(at, &mut |d, x| {
                        left -= 1;
                        found |= x != n && d.is_elem(x) && l.iter().any(|s| s.matches_from(d, x, n));
                        !found && left > 0
                    });
                    look(n);
                    // `:has(+ p)` ve `:has(~ p)` sonraki kardeşlere bakar
                    if l.iter().any(|s| matches!(s.parts.last(), Some((_, '+' | '~')))) {
                        if let Some(p) = d.nodes[n].parent {
                            c.up().put(Some(p), Marks::ROW);
                            c.up().put(Some(p), Marks::HAS);
                            d.elem_kids(p).skip_while(|k| *k != n).skip(1).for_each(look);
                        }
                    }
                    found
                }
            })
    }
}

impl Selector {
    pub fn matches(&self, d: &Dom, n: Id) -> bool { self.fits(d, n, Ctx::default()) }
    /// `matches`, izleriyle
    pub fn fits(&self, d: &Dom, n: Id, c: Ctx) -> bool {
        self.parts[0].0.matches(d, n, c) && self.rest(d, n, 0, None, c)
    }
    /// Yalnızca `#kimlik` ise o kimlik
    pub fn plain_id(&self) -> Option<&str> {
        let [(c, _)] = &self.parts[..] else { return None };
        c.id.as_deref().filter(|_| c.tag.is_none() && c.classes.is_empty() && c.attrs.is_empty() && c.pseudos.is_empty() && c.slotted.is_empty() && c.part.is_empty())
    }
    /// Bu seçici hiçbir zaman tutmaz (`:active`, `::selection` …)
    pub fn never(&self) -> bool { self.parts.iter().any(|(c, _)| c.pseudos.contains(&Pseudo::Never)) }
    /// Kuralın aranacağı ad: kimliği, ilk sınıfı, etiketi ya da ilk özniteliği; hiçbiri yoksa 0
    pub fn key(&self) -> u32 {
        let c = &self.parts[0].0;
        if let Some(i) = &c.id { hash(b'#', i) } else if let Some(k) = c.classes.first() { hash(b'.', k) } else if let Some(t) = &c.tag { hash(b'<', t) } else { c.attrs.first().map_or(0, |a| hash(b'[', &a.name)) }
    }
    /// Öğenin üstünde bulunması gereken adlar; boş kalan yerler 0
    pub fn needs(&self) -> [u32; 4] {
        let (mut out, mut n) = ([0; 4], 0);
        for i in 1..self.parts.len() {
            // Kardeşin üstündekiler öğenin de üstündedir, kardeşin kendisi değildir
            if matches!(self.parts[i - 1].1, '+' | '~') { continue }
            let c = &self.parts[i].0;
            for h in c.classes.iter().map(|k| hash(b'.', k)).chain(c.id.iter().map(|k| hash(b'#', k))).chain(c.tag.iter().map(|k| hash(b'<', k))) {
                if n < 4 { out[n] = h; n += 1 }
            }
        }
        out
    }
    /// Seçicide geçen her ad, değişince kime dokunduğuyla
    pub fn uses(&self, f: &mut dyn FnMut(u32, Reach)) { self.spread(Reach::Own, f) }
    fn spread(&self, from: Reach, f: &mut dyn FnMut(u32, Reach)) {
        let mut r = from;
        for (i, (c, _)) in self.parts.iter().enumerate() {
            if i > 0 {
                let beside = matches!(self.parts[i - 1].1, '+' | '~');
                r = match r { Reach::Own | Reach::Down if !beside => Reach::Down, Reach::Has | Reach::All => r, _ => Reach::Beside };
            }
            c.spread(r, f);
        }
    }
}

/// Bir ad değişince kuralı yeniden aranacak öğeler: kendisi, içindekiler, sonraki kardeşler ve içindekiler,
/// içinde bu ada bakan (`:has`) üst öğeler, bütün belge
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach { Own, Down, Beside, Has, All }

impl Compound {
    fn spread(&self, r: Reach, f: &mut dyn FnMut(u32, Reach)) {
        // Gölge sınırını aşan seçicilerde kimin etkileneceği aranmaz
        let r = if self.slotted.is_empty() && self.part.is_empty() { r } else { Reach::All };
        if let Some(i) = &self.id { f(hash(b'#', i), r) }
        for c in &self.classes { f(hash(b'.', c), r) }
        for a in &*self.attrs { f(hash(b'[', &a.name), r) }
        for s in &*self.slotted { s.spread(Reach::All, f) }
        if !self.part.is_empty() { f(hash(b'[', "part"), Reach::Own) }
        let mut say = |l: &[&str], r: Reach| l.iter().for_each(|a| f(hash(b'[', a), r));
        // Durumu üst öğesinden de gelebilen sözde sınıflar içindekilere de dokunur
        let down = if r == Reach::Own { Reach::Down } else { r };
        for p in &*self.pseudos {
            match p {
                Pseudo::Checked => say(&["checked", "selected", ":value"], r),
                Pseudo::Hover => say(&[":hover"], r),
                Pseudo::Focus | Pseudo::Caret => say(&[":focus"], r),
                Pseudo::Near => say(&[":near"], r),
                Pseudo::Aim => say(&[":target", "id"], r),
                Pseudo::Hint => say(&["placeholder", "value", ":value", "type"], r),
                Pseudo::Valid(_) => say(&["required", "value", ":value", "checked", "type", "min", "max", "step", "disabled", "readonly"], r),
                Pseudo::Link => say(&["href"], r),
                Pseudo::Open => say(&["open"], r),
                Pseudo::Required | Pseudo::Optional => say(&["required"], r),
                Pseudo::Disabled | Pseudo::Enabled => { say(&["disabled"], r); say(&["disabled"], down) }
                Pseudo::Editable | Pseudo::ReadOnly => { say(&["readonly", "type", "disabled"], r); say(&["disabled"], down) }
                Pseudo::Dir(_) => { say(&["dir"], r); say(&["dir"], down) }
                Pseudo::Lang(_) => { say(&["lang"], r); say(&["lang"], down) }
                _ => {}
            }
        }
        for p in &*self.pseudos {
            match p {
                Pseudo::Not(l) | Pseudo::Is(l) => l.iter().for_each(|s| s.spread(r, f)),
                // Ev sahibi hem kendisidir hem de gölge ağacındaki her şeyin üstündedir
                Pseudo::Host(l) | Pseudo::HostIn(l) => l.iter().for_each(|s| { s.spread(r, f); if r == Reach::Own { s.spread(Reach::Down, f) } }),
                Pseudo::Has(l) => l.iter().for_each(|s| s.spread(if r == Reach::Beside || s.parts.iter().any(|p| matches!(p.1, '+' | '~')) { Reach::All } else { Reach::Has }, f)),
                _ => {}
            }
        }
    }
}

impl Selector {
    /// `::slotted`: `slot` yuvasına konmuş `n`
    pub fn slots(&self, d: &Dom, slot: Id, n: Id) -> bool {
        let (c, x) = (&self.parts[0].0, Ctx::default());
        c.slotted.iter().any(|s| s.matches(d, n)) && c.bare(d, slot, x) && self.rest(d, slot, 0, None, x)
    }
    /// `::part`: `host` öğesinin gölgesinde bu adları taşıyan parça
    pub fn parts_of(&self, d: &Dom, host: Id, names: &[&str]) -> bool {
        let (c, z) = (&self.parts[0].0, Ctx::default());
        c.part.iter().all(|p| names.contains(&&**p)) && c.bare(d, host, z) && self.rest(d, host, 0, None, z)
    }
    /// `:has()` içi: en soldaki parça `from` öğesine baştaki bağlaçla (`>`, `+`, `~` ya da boşluk) bağlı olmalı
    fn matches_from(&self, d: &Dom, n: Id, from: Id) -> bool {
        self.parts[0].0.matches(d, n, Ctx::default()) && self.rest(d, n, 0, Some(from), Ctx::default())
    }
    fn rest(&self, d: &Dom, n: Id, i: usize, from: Option<Id>, c: Ctx) -> bool {
        let prev = |n: Id| -> Option<Id> {
            let p = d.nodes[n].parent?;
            let mut last = None;
            for k in d.elem_kids(p) {
                if k == n {
                    return last;
                }
                last = Some(k);
            }
            None
        };
        let Some((next, _)) = self.parts.get(i + 1) else {
            let Some(from) = from else { return true };
            return match self.parts[i].1 {
                '>' => d.nodes[n].parent == Some(from),
                '+' => prev(n) == Some(from),
                '~' => n != from && d.nodes[n].parent.is_some_and(|p| d.elem_kids(p).skip_while(|k| *k != from).any(|k| k == n)),
                _ => d.nodes[n].parent.and_then(|p| d.up(p, |_, x| x == from)).is_some(),
            };
        };
        match self.parts[i].1 {
            '>' => d.nodes[n].parent.is_some_and(|p| d.is_elem(p) && d.tag(n) != SHADE && next.matches(d, p, c.up()) && self.rest(d, p, i + 1, from, c.up())),
            '+' => {
                c.put(d.nodes[n].parent, Marks::ROW);
                prev(n).is_some_and(|p| next.matches(d, p, c.beside()) && self.rest(d, p, i + 1, from, c))
            }
            '~' => {
                c.put(d.nodes[n].parent, Marks::ROW);
                d.nodes[n].parent.is_some_and(|p| d.elem_kids(p).take_while(|k| *k != n).any(|x| next.matches(d, x, c.beside()) && self.rest(d, x, i + 1, from, c)))
            }
            _ => {
                let mut p = d.nodes[n].parent.filter(|_| d.tag(n) != SHADE);
                while let Some(x) = p.filter(|x| d.is_elem(*x)) {
                    if next.matches(d, x, c.up()) && self.rest(d, x, i + 1, from, c.up()) {
                        return true;
                    }
                    // Seçici gölge sınırını aşmaz
                    p = d.nodes[x].parent.filter(|_| d.tag(x) != SHADE);
                }
                false
            }
        }
    }
}

// ---- stil sayfası ----

pub type Decl = (Arc<str>, Arc<str>, bool);

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub sel: Selector,
    pub decls: Arc<Vec<Decl>>,
    /// `Sheet::layers` içindeki yeri; katmanda değilse `FREE`
    pub layer: u32,
    /// İçinde bulunduğu `@container` sorguları: (kapsayıcının adı, koşul). Hepsi sağlanmalıdır
    pub asks: Option<Arc<Vec<(String, String)>>>,
    /// Seçicinin `key`, `needs` ve `never` sonuçları: takım her kurulduğunda yeniden hesaplanmaz
    pub key: u32,
    pub needs: [u32; 4],
    pub never: bool,
}
/// Katmana konmamış kural bütün katmanlardan güçlüdür
pub const FREE: u32 = u32::MAX;

#[derive(Default, Debug)]
pub struct Sheet {
    pub rules: Vec<Arc<Rule>>,
    pub imports: Vec<Import>,
    pub faces: Vec<crate::text::FaceRule>,
    /// @property: değişkenin adı, içtekilere geçip geçmediği, ilk değeri
    pub props: Vec<Prop>,
    /// @keyframes: adı ve kareleri
    pub frames: Vec<(Arc<str>, Arc<crate::hareket::Frames>)>,
    /// Katmanların (@layer) adları, ilk geçtikleri sırayla: "temel", "bilesen.dugme" …
    pub layers: Vec<String>,
    /// Okunmakta olan yerin `@container` sorguları
    asks: Vec<(String, String)>,
    /// Okunurken sorulan `@media` koşulları ve yanıtları
    seen: HashMap<String, bool>,
    /// Kuralların özeti, ilk sorulduğunda çıkarılır
    pub digest: std::sync::OnceLock<crate::style::Digest>,
}
impl Sheet {
    fn view(&mut self, q: &str, m: Media) -> bool {
        if let Some(r) = self.seen.get(q) { return *r }
        let r = media(q, m);
        self.seen.insert(q.into(), r);
        r
    }
    /// Yeni pencere boyunda da aynı kurallar geçer mi? Geçiyorsa sayfa yeniden okunmaz
    pub fn suits(&self, m: Media) -> bool { self.seen.iter().all(|(q, r)| media(q, m) == *r) }
}
pub type Prop = (Arc<str>, bool, Option<Arc<str>>);
/// @import: adresi, içine konduğu katman ve bu satırdan önce adı geçmiş katmanlar
#[derive(Clone, Debug, PartialEq)]
pub struct Import { pub url: String, pub layer: String, pub before: Vec<String> }
/// İç katmanın tam adı
pub fn sublayer(up: &str, name: &str) -> String { if up.is_empty() || name.is_empty() { format!("{up}{name}") } else { format!("{up}.{name}") } }
/// Adsız katmanın adı: her biri ayrı bir katmandır
fn nameless() -> String {
    static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    format!("\u{1}{}", LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

#[derive(Clone, Copy, Debug)]
pub struct Media { pub w: f32, pub h: f32, pub dark: bool }

pub fn media(q: &str, m: Media) -> bool {
    // Sıkıştırılmış dosyada boşluk düşebilir: (min-width:1px)and (max-width:2px)
    let q = q.trim().to_ascii_lowercase().replace(")and", ") and").replace("and(", "and (").replace(")or", ") or");
    q.is_empty() || commas(&q).iter().any(|x| clause(x, m, 0))
}
fn clause(q: &str, m: Media, depth: u32) -> bool {
    let q = q.trim();
    if depth > 8 {
        return false;
    }
    if let Some(r) = q.strip_prefix("not ") {
        return !clause(r, m, depth + 1);
    }
    let q = q.strip_prefix("only ").unwrap_or(q);
    let w = words(q);
    if w.contains(&"or") {
        return q.split(" or ").any(|x| clause(x, m, depth + 1));
    }
    if w.len() > 1 {
        return split(&q.replace(" and ", " \u{1} "), |c| c == '\u{1}').iter().all(|x| clause(x, m, depth + 1));
    }
    let Some(f) = q.strip_prefix('(').and_then(|x| x.strip_suffix(')')) else { return matches!(q, "all" | "screen") };
    let f = f.trim();
    if f.starts_with('(') || f.starts_with("not ") {
        return clause(f, m, depth + 1);
    }
    let e = Env { rem: 16.0, vw: m.w, vh: m.h, ch: 0.5 };
    let px = |s: &str| len(s).and_then(|l| l.px(16.0, None, e));
    let feat = |s: &str| match s.trim() { "width" | "device-width" => Some(m.w), "height" | "device-height" => Some(m.h), _ => None };
    if f.contains(['<', '>']) {
        // (400px <= width < 800px)
        let mut ok = true;
        let t: Vec<&str> = f.split(['<', '>']).map(|x| x.trim_start_matches('=').trim()).collect();
        let ops: Vec<(char, bool)> = f.char_indices().filter(|x| matches!(x.1, '<' | '>')).map(|(i, c)| (c, f[i + 1..].starts_with('='))).collect();
        for (i, (c, eq)) in ops.iter().enumerate() {
            let v = |s: &str| feat(s).or_else(|| px(s));
            let (Some(a), Some(b)) = (v(t[i]), v(t[i + 1])) else { return false };
            ok &= if a == b { *eq } else if *c == '<' { a < b } else { a > b };
        }
        return ok;
    }
    let (k, v) = f.split_once(':').map_or((f, ""), |(a, b)| (a.trim(), b.trim()));
    let ratio = || { let (a, b) = v.split_once('/').unwrap_or((v, "1")); Some(a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?) };
    let dots = || [("dppx", 1.0), ("dpi", 1.0 / 96.0), ("dpcm", 2.54 / 96.0), ("x", 1.0), ("", 1.0)].into_iter().find_map(|(u, k)| Some(v.strip_suffix(u)?.trim().parse::<f32>().ok()? * k));
    let num = |f: fn(f32, f32) -> bool, x: f32| px(v).is_some_and(|p| f(x, p));
    match k {
        "min-width" | "min-device-width" => num(|a, b| a >= b, m.w),
        "max-width" | "max-device-width" => num(|a, b| a <= b, m.w),
        "min-height" => num(|a, b| a >= b, m.h),
        "max-height" => num(|a, b| a <= b, m.h),
        "width" => v.is_empty() || num(|a, b| a == b, m.w),
        "height" => v.is_empty() || num(|a, b| a == b, m.h),
        "min-aspect-ratio" => ratio().is_some_and(|x| m.w / m.h >= x),
        "max-aspect-ratio" => ratio().is_some_and(|x| m.w / m.h <= x),
        "aspect-ratio" => ratio().is_some_and(|x| (m.w / m.h - x).abs() < 0.001),
        "prefers-contrast" | "prefers-reduced-transparency" | "prefers-reduced-data" => v == "no-preference",
        "forced-colors" | "inverted-colors" => v == "none",
        "display-mode" => v == "browser",
        "orientation" => (v == "landscape") == (m.w >= m.h),
        "prefers-color-scheme" => (v == "dark") == m.dark,
        "prefers-reduced-motion" => v != "no-preference",
        "hover" | "any-hover" => v != "none",
        "pointer" | "any-pointer" => v == "fine",
        "color" | "min-color" | "grid" => k != "grid",
        "-webkit-min-device-pixel-ratio" | "min-resolution" => dots().is_some_and(|x| x <= 1.0),
        "-webkit-max-device-pixel-ratio" | "max-resolution" => dots().is_some_and(|x| x >= 1.0),
        "scripting" => v != "none",
        _ => false,
    }
}

/// Bu adda bir CSS özelliği var mı?
pub fn knows(k: &str) -> bool {
    static ALL: std::sync::OnceLock<std::collections::HashSet<&str>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| include_str!("../assets/ozellikler.txt").split_whitespace().collect()).contains(k)
}
/// `@supports` ve `CSS.supports`: özelliğin adı tanınıyor, değeri de bilinen eksiklerden değilse
pub fn supports(q: &str) -> bool {
    let q = q.trim();
    // En dıştaki " and " ve " or "lardan böler
    let split = |w: &str| {
        let (mut l, mut from, mut deep) = (vec![], 0, 0i32);
        for (i, c) in q.char_indices() {
            match c { '(' => deep += 1, ')' => deep -= 1, ' ' if deep == 0 && i >= from && q[i..].get(..w.len()).is_some_and(|x| x.eq_ignore_ascii_case(w)) => { l.push(&q[from..i]); from = i + w.len(); } _ => {} }
        }
        l.push(&q[from..]);
        l
    };
    let l = split(" or ");
    if l.len() > 1 { return l.into_iter().any(supports) }
    let l = split(" and ");
    if l.len() > 1 { return l.into_iter().all(supports) }
    if let Some(r) = q.get(..4).filter(|x| x.eq_ignore_ascii_case("not ") || x.eq_ignore_ascii_case("not(")).map(|_| &q[3..]) { return !supports(r) }
    let inner = |s: &str| q.get(..s.len()).filter(|x| x.eq_ignore_ascii_case(s)).and_then(|_| q[s.len()..].strip_suffix(')')).map(|x| x.trim().to_string());
    if let Some(s) = inner("selector(") { return !s.is_empty() && selectors(&s, 0).is_some() }
    if let Some(s) = inner("font-format(") { return ["woff2", "woff", "truetype", "opentype"].contains(&s.trim_matches(['"', '\''])) }
    if inner("font-tech(").is_some() { return false }
    let q = match q.strip_prefix('(') { Some(r) => match r.strip_suffix(')') { Some(r) => r.trim(), None => return false }, None => q };
    if q.starts_with('(') || q.get(..4).is_some_and(|x| x.eq_ignore_ascii_case("not ")) || q.get(..9).is_some_and(|x| x.eq_ignore_ascii_case("selector(")) { return supports(q) }
    let Some((k, v)) = q.split_once(':') else { return false };
    let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
    if v.is_empty() { return false }
    if k.starts_with("--") { return true }
    if !knows(&k) { return false }
    if ["inherit", "initial", "unset", "revert", "revert-layer"].contains(&&*v) || v.contains("var(") { return true }
    match &*k {
        "color" | "background-color" => v == "currentcolor" || color(&v).is_some(),
        "display" => ["none", "block", "inline", "inline-block", "flex", "inline-flex", "grid", "inline-grid", "list-item", "table", "inline-table", "table-row", "table-cell", "table-caption", "table-row-group", "contents", "flow-root"].contains(&&*v),
        "position" => ["static", "relative", "absolute", "fixed", "sticky"].contains(&&*v),
        _ => !v.contains("masonry") && !v.starts_with("-moz-") && !v.contains("anchor("),
    }
}

pub fn strip_comments(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut from, mut i) = (String::with_capacity(s.len()), 0, 0);
    while i < b.len() {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            out.push_str(&s[from..i]);
            i = s[i + 2..].find("*/").map_or(s.len(), |e| i + e + 4);
            from = i;
        } else { i = lump(b, i) }
    }
    out + s.get(from..).unwrap_or("")
}
/// `i` konumundaki parçanın bittiği yer: tırnaklı yazı, tırnaksız `url(…)`, kaçışlı ya da tek harf. Yazının ve adresin içindeki
/// `/*`, `{`, `;` ve tırnak anlamsızdır: `[accept="image/*"]`, `url(data:image/svg+xml,<svg xmlns='…'>)`
fn lump(b: &[u8], i: usize) -> usize {
    let end = |mut i: usize, q: u8, line: bool| {
        while i < b.len() && b[i] != q && !(line && b[i] == b'\n') { i += 1 + (b[i] == b'\\') as usize }
        (i + 1).min(b.len())
    };
    match b[i] {
        b'\\' => (i + 2).min(b.len()),
        q @ (b'"' | b'\'') => end(i + 1, q, true),
        b'u' | b'U' if b.len() > i + 4 && b[i..i + 4].eq_ignore_ascii_case(b"url(") => {
            let j = i + 4 + b[i + 4..].iter().take_while(|c| c.is_ascii_whitespace()).count();
            // Tırnaklı adres sıradan bir işlev gibi okunur
            if matches!(b.get(j), Some(b'"' | b'\'')) { i + 3 } else { end(j, b')', false) }
        }
        _ => i + 1,
    }
}

/// `{`, `;` ya da `}` konumunu bulur; tırnak ve parantezleri atlar.
fn scan(s: &str, stop: &[u8]) -> Option<usize> {
    let (b, mut i, mut d) = (s.as_bytes(), 0, 0);
    while i < b.len() {
        match b[i] {
            b'(' => d += 1,
            b')' => d = (d - 1).max(0),
            c if d == 0 && stop.contains(&c) => return Some(i),
            _ => {}
        }
        i = lump(b, i);
    }
    None
}
fn block(s: &str) -> usize {
    // `{`'den sonraki eşleşen `}` konumu
    let (mut i, mut d) = (0, 1);
    while let Some(x) = scan(&s[i..], b"{}") {
        i += x;
        d += if s.as_bytes()[i] == b'{' { 1 } else { -1 };
        if d == 0 {
            return i;
        }
        i += 1;
    }
    s.len()
}

/// `-webkit-` ile de yazılabilen, anlamı aynı özellikler
const SAME: [&str; 60] = [
    "transform", "transform-origin", "transform-style", "backface-visibility", "perspective", "perspective-origin", "transition", "transition-property", "transition-duration",
    "transition-delay", "transition-timing-function", "animation", "animation-name", "animation-duration", "animation-delay", "animation-iteration-count", "animation-direction", "animation-fill-mode",
    "animation-play-state", "animation-timing-function", "box-sizing", "box-shadow", "border-radius", "border-top-left-radius", "border-top-right-radius", "border-bottom-left-radius", "border-bottom-right-radius",
    "background-size", "background-origin", "background-clip", "mask", "mask-image", "mask-size", "mask-position", "mask-repeat", "mask-origin",
    "mask-clip", "mask-composite", "filter", "clip-path", "opacity", "order", "flex", "flex-basis", "flex-direction",
    "flex-flow", "flex-grow", "flex-shrink", "flex-wrap", "align-content", "align-items", "align-self", "justify-content", "appearance",
    "user-select", "column-count", "column-gap", "column-width", "columns", "shape-outside",
];
pub fn declarations(s: &str) -> Vec<Decl> {
    let mut out = vec![];
    let mut r = s;
    while !r.trim().is_empty() {
        let e = scan(r, b";{").unwrap_or(r.len());
        if r.as_bytes().get(e) == Some(&b'{') {
            // iç içe kural: burada atlanır, `sheet` ayrıca işler
            r = &r[(e + 1 + block(&r[e + 1..]) + 1).min(r.len())..];
            continue;
        }
        if let Some((k, v)) = r[..e].split_once(':') {
            let k = k.trim();
            let (v, imp) = match v.rfind('!') {
                Some(i) if v[i + 1..].trim().eq_ignore_ascii_case("important") => (v[..i].trim(), true),
                _ => (v.trim(), false),
            };
            let mut k = if k.starts_with("--") { k.to_string() } else { k.to_ascii_lowercase() };
            if let Some(r) = k.strip_prefix("-webkit-").filter(|r| SAME.contains(r)) { k = r.to_string() }
            // Sayfanın içine gömülü yazı tipi ve resim uzun olabilir.
            // Boş değişken geçerlidir: `--koyu: ;` ile `var(--koyu, #000)` hiçbir şey yazmaz (Lightning CSS, Tailwind)
            if (!v.is_empty() || k.starts_with("--")) && k.len() < 80 && v.len() < if v.contains("data:") { 16 << 20 } else { 60_000 } {
                out.push((word(&k), word(v), imp));
            }
        }
        r = &r[(e + 1).min(r.len())..];
    }
    out.shrink_to_fit();
    out
}

pub const MAX_RULES: usize = 60_000;

pub fn sheet(src: &str, m: Media, out: &mut Sheet) {
    let s = strip_comments(src);
    WORDS.set(vec![None; 1 << 13]);
    inner(&s, m, out, In { parent: None, layer: "", scope: None }, 0);
    WORDS.set(vec![]);
    out.rules.shrink_to_fit();
}
/// Kuralın içinde bulunduğu yer: üst kuralın seçicisi, katmanın adı, `@scope` kökü ve sınırı
#[derive(Clone, Copy)]
struct In<'a> { parent: Option<&'a str>, layer: &'a str, scope: Option<(&'a str, &'a str)> }

fn inner(s: &str, m: Media, out: &mut Sheet, at: In, depth: u32) {
    let parent = at.parent;
    let mut r = s;
    if depth > 12 {
        return;
    }
    while out.rules.len() < MAX_RULES {
        r = r.trim_start_matches(|c: char| c.is_whitespace() || c == ';' || c == '}').trim_start_matches("<!--").trim_start_matches("-->").trim_start();
        let Some(e) = scan(r, b"{;") else { return };
        let head = r[..e].trim();
        if r.as_bytes()[e] == b';' {
            if let Some(i) = head.strip_prefix("@import") {
                let w = words(i);
                let u = w.first().map(|u| url_of(u)).unwrap_or_default();
                let rest = w.get(1..).unwrap_or_default();
                let cond = rest.iter().filter(|x| !x.starts_with("layer") && !x.starts_with("supports")).copied().collect::<Vec<_>>().join(" ");
                if !u.is_empty() && out.imports.len() < 30 && out.view(&cond, m) {
                    let layer = rest.iter().find_map(|x| if *x == "layer" { Some(nameless()) } else { Some(x.strip_prefix("layer(")?.trim_end_matches(')').trim().to_string()) }).unwrap_or_default();
                    out.imports.push(Import { url: u, layer, before: out.layers.clone() });
                }
            }
            // @layer temel, bilesen; yalnızca sırayı belirler
            if let Some(l) = head.strip_prefix("@layer") { for n in l.split(',').map(str::trim).filter(|n| !n.is_empty()) { layer(out, sublayer(at.layer, n)); } }
            r = &r[e + 1..];
            continue;
        }
        let b = &r[e + 1..];
        let n = block(b);
        let body = &b[..n];
        r = &b[(n + 1).min(b.len())..];
        if let Some(rule) = head.strip_prefix('@') {
            let i = ident(rule);
            let (name, q) = (rule[..i].to_ascii_lowercase(), rule[i..].trim());
            if name == "font-face" { if out.faces.len() < 2000 { out.faces.extend(face(body)) } continue }
            if name.ends_with("keyframes") {
                if out.frames.len() < 5000 && !q.is_empty() {
                    let (mut l, mut b) = (vec![], body);
                    while let Some(e) = scan(b, b"{") {
                        let r = &b[e + 1..];
                        let n = block(r);
                        l.push((b[..e].trim_matches(|c: char| c.is_whitespace() || matches!(c, ';' | '}')).to_string(), declarations(&r[..n])));
                        b = &r[(n + 1).min(r.len())..];
                    }
                    out.frames.push((q.trim_matches(['"', '\'']).into(), crate::hareket::frames(l).into()));
                }
                continue
            }
            if name == "property" {
                if q.starts_with("--") && out.props.len() < 5000 {
                    let l = declarations(body);
                    let get = |k: &str| l.iter().rev().find(|d| &*d.0 == k).map(|d| d.1.trim());
                    // "*" dışındaki türlerde ilk değer şarttır; yoksa kural geçersizdir
                    if let (Some(i @ ("true" | "false")), Some(t)) = (get("inherits"), get("syntax")) {
                        let first = get("initial-value");
                        if first.is_some() || t.trim_matches(['"', '\'']).trim() == "*" { out.props.push((q.into(), i == "true", first.map(Arc::from))) }
                    }
                }
                continue
            }
            let go = match name.as_str() {
                "media" => out.view(q, m),
                "supports" => supports(q),
                "container" => !q.contains("scroll-state("),
                "layer" | "scope" => true,
                _ => false,
            };
            if go {
                let (asked, scoped) = (name == "container", name == "scope");
                if asked {
                    let i = if q.starts_with('(') || q.starts_with("style(") || q.starts_with("not") && !q[3..].starts_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_')) { 0 } else { ident(q) };
                    out.asks.push((q[..i].to_string(), {
                        let t = q[i..].trim();
                        // Değişkenlerin adında ve değerinde büyük küçük harf ayrıdır
                        if t.contains("style(") { t.to_string() } else { t.to_ascii_lowercase() }.replace("inline-size", "width").replace("block-size", "height")
                    }));
                }
                let name = if name == "layer" { sublayer(at.layer, &if q.is_empty() { nameless() } else { q.to_string() }) } else { at.layer.into() };
                if name != at.layer { layer(out, name.clone()); }
                match parent {
                    Some(p) => nested(p, body, m, out, &name, depth),
                    None => inner(body, m, out, In { parent: None, layer: &name, scope: if scoped { limits(q).or(at.scope) } else { at.scope } }, depth + 1),
                }
                if asked { out.asks.pop(); }
            }
            continue;
        }
        let full = match parent {
            Some(p) if head.contains('&') => head.replace('&', &format!(":is({p})")),
            Some(p) => commas(head).iter().map(|h| format!(":is({p}) {h}")).collect::<Vec<_>>().join(","),
            None => match at.scope { Some(s) => within(head, s), None => head.to_string() },
        };
        nested(&full, body, m, out, at.layer, depth);
    }
}
/// `@scope (kök) to (sınır)`
fn limits(q: &str) -> Option<(&str, &str)> {
    let q = q.strip_prefix('(')?;
    let root = &q[..closing(q)];
    let rest = q[(root.len() + 1).min(q.len())..].trim_start();
    let edge = rest.strip_prefix("to").map(str::trim_start).and_then(|r| r.strip_prefix('(')).map_or("", |r| &r[..closing(r)]);
    (!root.trim().is_empty()).then_some((root.trim(), edge.trim()))
}
/// Açılmış ayracın kapandığı yer
fn closing(s: &str) -> usize {
    let mut deep = 0;
    s.char_indices().find(|(_, c)| match c { '(' => { deep += 1; false } ')' if deep == 0 => true, ')' => { deep -= 1; false } _ => false }).map_or(s.len(), |x| x.0)
}
/// `@scope` içindeki seçici, aynı anlama gelen sıradan seçici olarak
fn within(head: &str, (root, edge): (&str, &str)) -> String {
    let short = root.strip_prefix('.').is_some_and(|r| r.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')));
    // `:scope` bir sınıf kadar ağırdır, kökün kendi seçicisi ağırlık katmaz
    let own = if short { root.to_string() } else { format!(":where({root}):nth-child(n)") };
    let every = |s: &str, tail: &str| commas(s).iter().map(|r| format!("{}{tail}", r.trim())).collect::<Vec<_>>().join(",");
    let edge = if edge.is_empty() { String::new() } else {
        let l = if edge.contains(":scope") { edge.replace(":scope", &format!(":where({root})")) } else { commas(edge).iter().map(|e| format!(":where({root}) {e}")).collect::<Vec<_>>().join(",") };
        format!(":not(:where({l},{}))", every(&l, " *"))
    };
    commas(head).iter().map(|h| {
        let h = h.trim();
        let free = !h.contains(":scope") && !h.contains('&');
        let h = h.replace(":scope", &own).replace('&', &format!(":where({root})"));
        let last = h.rfind(|c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~')).map_or(0, |i| i + 1);
        let at = h[last..].find("::").or_else(|| h[last..].find(":before")).or_else(|| h[last..].find(":after")).map_or(h.len(), |i| last + i);
        format!("{}{}{edge}{}", &h[..at], if free { format!(":where({root},{})", every(root, " *")) } else { String::new() }, &h[at..])
    }).collect::<Vec<_>>().join(",")
}
/// Katmanın sayfadaki numarası
fn layer(out: &mut Sheet, name: String) -> u32 {
    if name.is_empty() { return FREE }
    let i = out.layers.iter().position(|l| *l == name).unwrap_or_else(|| { out.layers.push(name); out.layers.len() - 1 });
    i as u32
}
/// @font-face
fn face(body: &str) -> Option<crate::text::FaceRule> {
    let mut f = crate::text::FaceRule { family: String::new(), name: String::new(), weight: (400, 400), italic: false, ranges: vec![], urls: vec![], local: vec![] };
    for (k, v, _) in declarations(body) {
        match &*k {
            "font-family" => { f.name = unesc(v.trim().trim_matches(['"', '\''])); f.family = f.name.to_lowercase() }
            "font-style" => f.italic = v.trim_start().starts_with("italic") || v.trim_start().starts_with("oblique"),
            "font-weight" => {
                let n: Vec<u16> = v.split_whitespace().filter_map(|w| match w { "normal" => Some(400), "bold" => Some(700), w => w.parse::<f32>().ok().filter(|n| (1.0..=1000.0).contains(n)).map(|n| n as u16) }).collect();
                if let (Some(a), Some(b)) = (n.first(), n.last()) { f.weight = (*a.min(b), *a.max(b)) }
            }
            "unicode-range" => f.ranges = v.split(',').filter_map(|r| {
                let r = r.trim().trim_start_matches(['U', 'u']).strip_prefix('+')?;
                let (a, b) = r.split_once('-').map_or_else(|| (r.replace('?', "0"), r.replace('?', "f")), |(a, b)| (a.into(), b.into()));
                Some((u32::from_str_radix(&a, 16).ok()?, u32::from_str_radix(&b, 16).ok()?))
            }).take(300).collect(),
            // Birden çok src satırında sonuncusu geçerlidir
            "src" => {
                (f.urls, f.local) = (vec![], vec![]);
                for x in commas(&v) {
                    let x = x.trim();
                    let low = x.to_ascii_lowercase();
                    if low.starts_with("local(") { f.local.push(x[6..].split(')').next().unwrap_or("").trim().trim_matches(['"', '\'']).into()); continue }
                    if !low.starts_with("url(") || low.contains("embedded-opentype") || low.contains("format(\"svg") || low.contains("format('svg") || low.contains(".eot") { continue }
                    let q = x[4..].trim_start();
                    let u = match q.chars().next() { Some(c @ ('"' | '\'')) => q[1..].split(c).next(), _ => q.split(')').next() };
                    if let Some(u) = u.map(str::trim).filter(|u| !u.is_empty() && f.urls.len() < 4) { f.urls.push(unesc(u)) }
                }
            }
            _ => {}
        }
    }
    (!f.family.is_empty() && !(f.urls.is_empty() && f.local.is_empty())).then_some(f)
}
fn nested(sel: &str, body: &str, m: Media, out: &mut Sheet, lay: &str, depth: u32) {
    let d = declarations(body);
    if !d.is_empty() {
        if let Some(l) = selectors(sel, 0) {
            let (d, n) = (Arc::new(d), layer(out, lay.into()));
            let asks = (!out.asks.is_empty()).then(|| Arc::new(out.asks.clone()));
            out.rules.extend(l.into_iter().map(|sel| Arc::new(Rule { key: sel.key(), needs: sel.needs(), never: sel.never(), sel, decls: d.clone(), layer: n, asks: asks.clone() })));
        }
    }
    if body.contains('{') {
        inner_nested(body, m, out, In { parent: Some(sel), layer: lay, scope: None }, depth + 1);
    }
}
fn inner_nested(body: &str, m: Media, out: &mut Sheet, at: In, depth: u32) {
    // Yalnızca iç içe blokları ayıkla
    let mut r = body;
    let mut only = String::new();
    while let Some(e) = scan(r, b"{;") {
        if r.as_bytes()[e] == b';' {
            r = &r[e + 1..];
            continue;
        }
        let n = block(&r[e + 1..]);
        only.push_str(&r[..(e + 1 + n + 1).min(r.len())]);
        r = &r[(e + 1 + n + 1).min(r.len())..];
    }
    inner(&only, m, out, at, depth);
}

pub fn url_of(s: &str) -> String {
    let s = s.trim();
    let s = if s.len() > 4 && s[..4].eq_ignore_ascii_case("url(") { s[4..].trim_end_matches(')').trim() } else { s };
    unesc(s.trim_matches(['"', '\'']))
}

/// `var(--x, yedek)` yerine değeri koyar. Öğelerin değişkenleri `settle` ile çözülmüş durur
pub fn vars(v: &str, get: &Vars) -> Option<String> { fill(v, &mut |k| get.get(k).cloned(), 0) }
/// Uzunluk ve derinlik sınırları, katlanarak büyüyen tanımları durdurur.
fn fill(v: &str, get: &mut dyn FnMut(&str) -> Option<Arc<str>>, depth: u32) -> Option<String> {
    let (mut out, mut r) = (String::new(), v);
    while let Some(i) = r.find("var(") {
        out.push_str(&r[..i]);
        // "--my-var(" gibi başka bir adın sonu
        if r[..i].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '-' | '_')) { out.push_str("var("); r = &r[i + 4..]; continue }
        r = &r[i + 4..];
        let mut d = 1;
        let e = r.char_indices().find(|(_, c)| { d += match c { '(' => 1, ')' => -1, _ => 0 }; d == 0 })?.0;
        let (name, alt) = r[..e].split_once(',').map_or((r[..e].trim(), None), |(a, b)| (a.trim(), Some(b)));
        match get(name) {
            Some(x) => out.push_str(x.trim()),
            None if depth < 32 => out.push_str(fill(alt?, get, depth + 1)?.trim()),
            None => return None,
        }
        r = &r[e + 1..];
        if out.len() > 40_000 { return None }
    }
    out.push_str(r);
    Some(out)
}
/// Öğenin değişkenleri
pub type Vars = HashMap<Arc<str>, Arc<str>>;
/// Öğenin kendi tanımları (sonraki öncekini yener) ve üstünün değişkenlerinden öğenin değişkenleri.
/// `props`: @property kuralları; `loose`: üstte içeri geçmeyen bir değer var. Hiçbir şey değişmiyorsa üstünki paylaşılır.
pub fn settle<'a>(own: impl Iterator<Item = (&'a Arc<str>, &'a Arc<str>)>, up: &Arc<Vars>, props: &HashMap<Arc<str>, (bool, Option<Arc<str>>)>, loose: &mut bool) -> Arc<Vars> {
    struct Work<'a, 'b> { own: HashMap<&'a str, (&'a Arc<str>, &'a Arc<str>)>, up: &'b Vars, props: &'b HashMap<Arc<str>, (bool, Option<Arc<str>>)>, done: HashMap<&'a str, Option<Arc<str>>>, path: Vec<(&'a str, bool)>, left: usize }
    impl<'a> Work<'a, '_> {
        fn first(&self, k: &str) -> Option<Arc<str>> { self.props.get(k)?.1.clone() }
        /// Tanımı olmayan ya da "unset" yazılan değişken
        fn plain(&self, k: &str) -> Option<Arc<str>> { if self.props.get(k).is_some_and(|p| !p.0) { self.first(k) } else { self.up.get(k).cloned() } }
        fn get(&mut self, k: &str) -> Option<Arc<str>> {
            let Some(&(name, v)) = self.own.get(k) else { return self.plain(k) };
            if let Some(x) = self.done.get(k) { return x.clone() }
            // Birbirini çağıran tanımların hepsi geçersizdir
            if let Some(i) = self.path.iter().position(|p| p.0 == k) { self.path[i..].iter_mut().for_each(|p| p.1 = true); return None }
            if self.path.len() > 100 { return None }
            let t = v.trim();
            let x = match t {
                "initial" => self.first(k),
                "inherit" => self.up.get(k).cloned(),
                "unset" | "revert" | "revert-layer" => self.plain(k),
                _ if !t.contains("var(") => Some(v.clone()),
                _ => {
                    self.path.push((name, false));
                    let r = fill(t, &mut |k| self.get(k), 0);
                    let ring = self.path.pop().is_some_and(|p| p.1);
                    let r = r.filter(|r| !ring && r.len() <= self.left);
                    if let Some(r) = &r { self.left -= r.len() }
                    r.map(Arc::from).or_else(|| self.first(k))
                }
            };
            self.done.insert(name, x.clone());
            x
        }
    }
    let mut w = Work { own: own.take(20_000).map(|(k, v)| (&**k, (k, v))).collect(), up, props, done: HashMap::new(), path: vec![], left: 4_000_000 };
    let fresh = up.is_empty() && !props.is_empty();
    if w.own.is_empty() && !fresh && !*loose { return up.clone() }
    let mut new: Option<Vars> = None;
    let mut put = |k: &Arc<str>, v: Option<Arc<str>>| if up.get(k) != v.as_ref() {
        let m = new.get_or_insert_with(|| (**up).clone());
        match v { Some(v) if m.len() < 5000 || m.contains_key(k) => { m.insert(k.clone(), v); } Some(_) => {} None => { m.remove(k); } }
    };
    if fresh || *loose { for (k, p) in props { if (fresh || !p.0) && !w.own.contains_key(&**k) { put(k, p.1.clone()) } } }
    *loose = false;
    let names: Vec<&Arc<str>> = w.own.values().map(|v| v.0).collect();
    for k in names {
        let v = w.get(k);
        *loose |= props.get(k).is_some_and(|p| !p.0 && p.1 != v);
        put(k, v);
    }
    new.map_or_else(|| up.clone(), Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settled_vars() {
        let l = |t: &str| declarations(t);
        let go = |own: &str, up: &Arc<Vars>, props: &HashMap<_, _>, loose: &mut bool| { let d = l(own); settle(d.iter().map(|x| (&x.0, &x.1)), up, props, loose) };
        let (none, mut loose) = (HashMap::new(), false);
        let up = go("--a:var(--b);--b:red;--c:var(--yok);--d:var(--yok, teal);--x:var(--x,1);--y:var(--z);--z:var(--y)", &Arc::default(), &none, &mut loose);
        let get = |m: &Vars, k: &str| m.get(k).map(|v| v.trim().to_string());
        assert_eq!((get(&up, "--a"), get(&up, "--c"), get(&up, "--d"), get(&up, "--x"), get(&up, "--y")), (Some("red".into()), None, Some("teal".into()), None, None));
        // Üstteki değer kendi yerinde hesaplanmıştır; aynı değerler üsttekiyle ortaktır
        assert_eq!(get(&go("--b:blue", &up, &none, &mut loose), "--a"), Some("red".into()));
        assert!(Arc::ptr_eq(&go("--b:red;--d:inherit", &up, &none, &mut loose), &up));
        assert_eq!(get(&go("--b:initial", &up, &none, &mut loose), "--b"), None);
        // İçeri geçmeyen kayıtlı değişken
        let props = HashMap::from([(Arc::from("--s"), (false, Some(Arc::from("solid"))))]);
        let top = go("", &Arc::default(), &props, &mut loose);
        let mid = go("--s:dashed", &top, &props, &mut loose);
        assert_eq!((get(&top, "--s"), get(&mid, "--s"), loose), (Some("solid".into()), Some("dashed".into()), true));
        assert_eq!((get(&go("", &mid, &props, &mut loose), "--s"), loose), (Some("solid".into()), false));
        // Katlanarak büyüyen tanımlar bitmek zorundadır
        let bomb = (0..60).map(|i| format!("--k{}:var(--k{i})var(--k{i})var(--k{i});", i + 1)).collect::<String>() + "--k0:xxxxxxxxxx";
        assert!(go(&bomb, &Arc::default(), &none, &mut loose).len() < 60);
    }
    const M: Media = Media { w: 1000.0, h: 700.0, dark: false };
    fn px(s: &str) -> Option<f32> {
        len(s)?.px(10.0, Some(200.0), Env { rem: 16.0, vw: 1000.0, vh: 700.0, ch: 0.5 })
    }
    #[test]
    fn values() {
        for (s, v) in [("12px", 12.0), ("50%", 100.0), ("2em", 20.0), ("calc(100% - 2 * 1.5rem)", 152.0), ("calc((10px + 2em)*2)", 60.0), ("min(50%, 3em)", 30.0), ("clamp(1rem, 10vw, 40px)", 40.0), ("calc(100%/4 - 5px)", 45.0), ("-.5em", -5.0), ("3.40282e38px", 3e7), ("1.5E+1px", 15.0), ("2e-1em", 2.0),
            ("calc(calc(max(0, 1 - (5 - 5) * (5 - 5)))*48px + calc(max(0, 1 - (5 - 3) * (5 - 3)))*9px)", 48.0)] {
            assert_eq!(px(s), Some(v), "{s}");
        }
        assert_eq!((px("auto"), px("12"), len("foo")), (None, None, None));
        for (s, c) in [("#f00", Rgba(255, 0, 0, 255)), ("#11223344", Rgba(17, 34, 51, 68)), ("rgb(1 2 3 / 50%)", Rgba(1, 2, 3, 128)), ("rgba(1,2,3,.5)", Rgba(1, 2, 3, 128)), ("hsl(120, 100%, 50%)", Rgba(0, 255, 0, 255)), ("RebeccaPurple", Rgba(102, 51, 153, 255))] {
            assert_eq!(color(s), Some(c), "{s}");
        }
        assert!(color("#ğüş").is_none());
    }
    #[test]
    fn modern_colors() {
        assert_eq!(color("color-mix(in srgb, red 50%, blue)"), Some(Rgba(128, 0, 128, 255)));
        assert_eq!(color("color-mix(in oklab, red 40%, transparent)"), Some(Rgba(255, 0, 0, 102)));
        assert_eq!(color("oklch(from #ff0000 l c h / 0.5)"), Some(Rgba(255, 0, 0, 128)));
        assert_eq!(color("oklch(62.8% 0.2577 29.23)"), Some(Rgba(255, 0, 0, 255)));
        // Hesaplı ve göreli bileşenler (Bulma, shadcn)
        for (c, w) in [("hsl(221,14%,calc(90% + 0%))", Rgba(226, 228, 233, 255)), ("hsla(200,100%,65%,calc(1 - .5))", Rgba(77, 196, 255, 128)), ("rgb(calc(1 + 2),4,5)", Rgba(3, 4, 5, 255)),
            ("rgb(0 0 0 / calc(1 / 4))", Rgba(0, 0, 0, 64)), ("hsl(0.5turn 50% 50%)", Rgba(64, 191, 191, 255)), ("hsl(from red h s calc(l - 20))", Rgba(153, 0, 0, 255)), ("rgb(from #11223344 r g b)", Rgba(17, 34, 51, 68)), ("hwb(from #336699 h w b)", Rgba(51, 102, 153, 255))] {
            assert_eq!(color(c), Some(w), "{c}");
        }
        assert_eq!(color("color-mix(in srgb, red)"), None);
    }
    #[test]
    fn select() {
        let d = crate::html::parse("<div id=a class='x y'><p>1</p><p class=k title='Merhaba Dünya'>2</p><ul><li>a<li>b<li>c</ul></div><p>z</p>", false);
        let count = |s: &str| {
            let l = selectors(s, 0).unwrap_or_else(|| panic!("{s}"));
            (0..d.nodes.len()).filter(|n| d.is_elem(*n) && l.iter().any(|x| x.matches(&d, *n))).count()
        };
        for (s, n) in [("p", 3), ("div p", 2), ("div > p.k", 1), ("#a.x.y li:nth-child(odd)", 2), ("p + p", 1), ("p ~ ul", 1), ("li:not(:first-child)", 2), ("[title*='Dünya']", 1), ("[title^=mer i]", 1), (":is(.k, li:last-child)", 2), ("p, li", 6), ("div:has(li)", 1), ("li:hover", 0), ("div:has(> li)", 0), ("ul:has(> li)", 1), ("p:has(+ p)", 1), ("p:has(+ ul)", 1), ("p:has(~ ul)", 2), ("ul:has(+ p)", 0), ("ul:has(div li)", 0), ("div:has(ul > li)", 1), ("*:root", 1), ("li:nth-last-child(-n+2)", 2)] {
            assert_eq!(count(s), n, "{s}");
        }
        assert!(selectors("a:bilinmeyen", 0).is_none() && selectors("> a", 0).is_none() && selectors("a >", 0).is_none());
        assert_eq!(selectors("#a .b c", 0).unwrap()[0].spec, 0x10101);
        assert_eq!(selectors(".\\32 xl\\:a", 0).unwrap()[0].parts[0].0.classes[0].as_ref(), "2xl:a");
        assert!(selectors(":root,:host", 0).is_some() && selectors("a::-webkit-x,b", 0).is_some());
        assert_eq!(selectors(".sm\\:flex", 0).unwrap()[0].parts[0].0.classes[0].as_ref(), "sm:flex");
    }
    /// Sıra önbelleği sonucu değiştirmemeli
    #[test]
    fn steady_order() {
        let d = crate::html::parse("<div><p>a</p><b>b</b><p>c</p><i>d</i><p>e</p></div><ul><li>a<li>b<li>c</ul>", false);
        for s in ["p:nth-child(odd)", "p:nth-of-type(2)", "p:nth-last-of-type(1)", "li:nth-last-child(2n)", ":only-of-type", "b:first-of-type", "li:last-child"] {
            let l = selectors(s, 0).unwrap_or_else(|| panic!("{s}"));
            let all = || (0..d.nodes.len()).filter(|n| d.is_elem(*n) && l[0].matches(&d, *n)).collect::<Vec<_>>();
            let slow = all();
            let _steady = Steady::new();
            assert_eq!((all(), all()), (slow.clone(), slow), "{s}");
        }
    }
    #[test]
    fn select_forms_and_language() {
        let d = crate::html::parse("<html lang=tr-TR><body><p>a</p><p lang=en>b <i>c</i></p><p lang=trx>d</p><input required><input readonly><input type=checkbox><textarea></textarea><select required></select>", false);
        for (s, n) in [("p:lang(tr)", 1), ("p:lang('EN')", 1), ("i:lang(en)", 1), ("p:lang(tr, en)", 2), ("p:lang(de)", 0), (":required", 2), ("input:optional", 2), ("input:read-only", 2), (":read-write", 2), ("p:read-only", 3)] {
            let l = selectors(s, 0).unwrap_or_else(|| panic!("{s}"));
            assert_eq!((0..d.nodes.len()).filter(|n| d.is_elem(*n) && l.iter().any(|x| x.matches(&d, *n))).count(), n, "{s}");
        }
    }
    #[test]
    fn select_disabled() {
        let d = crate::html::parse("<fieldset disabled><legend><input></legend><input><p><button>a</button></p></fieldset><input><input disabled>", false);
        for (s, n) in [("input:disabled", 2), ("button:disabled", 1), ("input:enabled", 2), ("legend input:enabled", 1), ("fieldset:disabled", 1), ("p:disabled", 0), ("input:read-write", 2)] {
            let l = selectors(s, 0).unwrap();
            assert_eq!((0..d.nodes.len()).filter(|n| d.is_elem(*n) && l.iter().any(|x| x.matches(&d, *n))).count(), n, "{s}");
        }
    }
    #[test]
    fn sheets() {
        let mut s = Sheet::default();
        sheet("@charset 'x'; @import url(a.css) screen; /* } */ a{color:red;background:url('x;y}')} @media (min-width:900px) and (max-width: 1100px){b{x:1}} @media print{c{x:1}} @media (width < 500px){d{x:1}} .k{color:blue; &:first-child{x:1} .z{y:2} @media screen{w:3}} @font-face{x:y} e{--A:1px !important}", M, &mut s);
        assert_eq!(s.imports, [Import { url: "a.css".into(), layer: String::new(), before: vec![] }]);
        assert_eq!(s.rules.len(), 7, "{:#?}", s.rules);
        // Yazının ve tırnaksız adresin içindeki yorum başı, ayraç ve tırnak kuralı bozmaz
        for t in ["a[b=\"image/*\"]{x:y}", "a{b:url(data:x,<svg a='>)}", "a{b:url(//x/*.png)}", "a{b:c)}", "a{b:url( \"x)y\" )}/* ' */", "a{b:\"}\\\"\"}"] {
            let mut o = Sheet::default();
            sheet(&format!("{t}@media (max-width:1px){{p{{c:d}}}}q{{e:f}}/*son*/"), Media { w: 9.0, h: 9.0, dark: false }, &mut o);
            assert_eq!(o.rules.len(), 2, "{t}");
        }
        // Sayfaya gömülü uzun yazı tipi atılmaz, adı yazıldığı gibi de saklanır
        let mut t = Sheet::default();
        sheet(&format!("@font-face{{font-family:'Ab C';src:url(data:font/ttf;base64,{})}}", "A".repeat(90_000)), Media { w: 9.0, h: 9.0, dark: false }, &mut t);
        assert_eq!((t.faces[0].name.as_str(), t.faces[0].family.as_str(), t.faces[0].urls[0].len()), ("Ab C", "ab c", 90_021));
        assert_eq!(&*s.rules[0].decls[1].1, "url('x;y}')");
        assert!(s.rules[6].decls[0].2 && &*s.rules[6].decls[0].0 == "--A");
        for (q, r) in [("screen", true), ("print", false), ("not print", true), ("(prefers-color-scheme: dark)", false), ("(400px <= width <= 1000px)", true), ("print, (min-width:1px)", true), ("(min-aspect-ratio: 4/3)", true), ("(max-aspect-ratio: 1/1)", false), ("(min-resolution: 2dppx)", false), ("(min-resolution: 192dpi)", false), ("(min-resolution: 96dpi)", true), ("(max-resolution: 1.5x)", true), ("(forced-colors: active)", false), ("(prefers-contrast: no-preference)", true), ("(display-mode: standalone)", false), ("only screen and (max-width:999px)", false)] {
            assert_eq!(media(q, M), r, "{q}");
        }
        let v: HashMap<Arc<str>, Arc<str>> = [("--a", "1px"), ("--b", "var(--a) var(--yok, 2px)"), ("--d", "var(--d)")].map(|(a, b)| (a.into(), b.into())).into();
        let settled = |v: &Vars| settle(v.iter(), &Arc::default(), &HashMap::new(), &mut false);
        let v = settled(&v);
        assert_eq!(vars("x var(--b) y", &v).as_deref(), Some("x 1px 2px y"));
        assert!(vars("var(--d)", &v).is_none() && vars("var(--yok)", &v).is_none());
        let mut s = Sheet::default();
        sheet(".a{--acik:initial;--koyu: ;--b:var(--acik,#fff)var(--koyu,#000)}", M, &mut s);
        let v: HashMap<Arc<str>, Arc<str>> = s.rules[0].decls.iter().map(|d| (d.0.clone(), d.1.clone())).collect();
        let v = settled(&v);
        assert_eq!(vars("var(--b)", &v).as_deref(), Some("#fff"));
        for x in ["a{", "}", "{", "a{b", "@media{", "a{b:'", "@import", "&", "a{&{&{&{"] {
            sheet(x, M, &mut Sheet::default());
        }
    }
    /// Pencere boyu değişince yalnızca yanıtı değişen koşulu olan sayfa yeniden okunur
    #[test]
    fn sheets_that_suit() {
        let mut s = Sheet::default();
        sheet("p{a:b}@media (min-width:900px){p{c:d}}@media (max-width:500px){p{e:f}}", M, &mut s);
        let at = |w: f32| Media { w, ..M };
        assert!(s.suits(at(901.0)) && s.suits(at(5000.0)) && !s.suits(at(899.0)) && !s.suits(at(400.0)));
        let mut s = Sheet::default();
        sheet("@media (min-width:900px){@media (prefers-color-scheme:dark){p{c:d}}}", M, &mut s);
        assert!(!s.suits(at(100.0)) && !s.suits(Media { dark: true, ..M }));
    }
}
