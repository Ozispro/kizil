// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sağdan sola yazılar: Arap harflerinin bitişme biçimleri ve satırın görünüş sırası.
//! Yazı düzeneğimiz harfleri tek tek, soldan sağa çizer; bu yüzden harfler yerleşimden önce
//! hazır biçimlerine (Unicode "sunum biçimleri") çevrilir, sağdan sola parçalar da ters dizilir.

use unicode_bidi::{BidiInfo, Level};

/// Sağdan sola bir harf olabilir mi? Türkçe ve Latin yazılarda ilk bakışta "hayır" der
pub fn may(t: &str) -> bool { t.bytes().any(|b| b >= 0xd6) && t.chars().any(rtl) }
fn rtl(c: char) -> bool { matches!(c as u32, 0x590..=0x8ff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff | 0x1_0800..=0x1_0fff | 0x1_e800..=0x1_efff | 0x200f | 0x202b | 0x202e | 0x2067) }

/// Harfin yalın biçiminin yeri ve kaç biçimi olduğu (4: iki yana, 2: yalnız sağına bağlanır, 1: bağlanmaz)
fn letter(c: char) -> Option<(u32, u8)> {
    Some(match c as u32 {
        0x621 => (0xfe80, 1), 0x622 => (0xfe81, 2), 0x623 => (0xfe83, 2), 0x624 => (0xfe85, 2), 0x625 => (0xfe87, 2), 0x626 => (0xfe89, 4), 0x627 => (0xfe8d, 2),
        0x628 => (0xfe8f, 4), 0x629 => (0xfe93, 2), n @ 0x62a..=0x62e => (0xfe95 + (n - 0x62a) * 4, 4), n @ 0x62f..=0x632 => (0xfea9 + (n - 0x62f) * 2, 2),
        n @ 0x633..=0x63a => (0xfeb1 + (n - 0x633) * 4, 4), n @ 0x641..=0x647 => (0xfed1 + (n - 0x641) * 4, 4), 0x648 => (0xfeed, 2), 0x649 => (0xfeef, 2), 0x64a => (0xfef1, 4),
        // Farsça, Urduca, Uygurca ve Osmanlıca harfler
        0x679 => (0xfb66, 4), 0x67e => (0xfb56, 4), 0x686 => (0xfb7a, 4), 0x688 => (0xfb88, 2), 0x691 => (0xfb8c, 2), 0x698 => (0xfb8a, 2), 0x6a9 => (0xfb8e, 4), 0x6ad => (0xfbd3, 4), 0x6af => (0xfb92, 4),
        0x6ba => (0xfb9e, 2), 0x6be => (0xfbaa, 4), 0x6c1 => (0xfba6, 4), 0x6c6 => (0xfbd9, 2), 0x6c7 => (0xfbd7, 2), 0x6c8 => (0xfbdb, 2), 0x6cb => (0xfbde, 2), 0x6cc => (0xfbfc, 4), 0x6d0 => (0xfbe4, 4), 0x6d2 => (0xfbae, 2),
        _ => return None,
    })
}
/// Harfin üstüne altına konan im: komşuların bağlanmasını engellemez
fn sign(c: char) -> bool { matches!(c as u32, 0x610..=0x61a | 0x64b..=0x65f | 0x670 | 0x6d6..=0x6dc | 0x6df..=0x6e4 | 0x6e7 | 0x6e8 | 0x6ea..=0x6ed) }

/// Arap harflerini komşularına göre başta, ortada, sonda ya da yalın biçimine çevirir
pub fn join(t: String) -> String {
    if !t.bytes().any(|b| (0xd8..=0xdb).contains(&b)) { return t }
    let l: Vec<char> = t.chars().collect();
    // Soluna uzanabilenler (iki yana bağlananlar, uzatma çizgisi, görünmez bağlayıcı); sağından tutulabilenler
    let (gives, takes) = (|c: char| matches!(c, '\u{640}' | '\u{200d}') || letter(c).is_some_and(|x| x.1 == 4), |c: char| matches!(c, '\u{640}' | '\u{200d}') || letter(c).is_some_and(|x| x.1 > 1));
    let next = |i: usize| (i + 1..l.len()).find(|j| !sign(l[*j]));
    let mut o = String::with_capacity(t.len() + 8);
    let (mut tied, mut i) = (false, 0);
    while i < l.len() {
        let c = l[i];
        i += 1;
        if sign(c) { o.push(c); continue }
        let Some((at, n)) = letter(c) else { tied = gives(c); o.push(c); continue };
        // Lam ile elif tek harf gibi yazılır
        if let Some(k) = l.get(i).filter(|_| c == '\u{644}').and_then(|a| match a { '\u{622}' => Some(0xfef5), '\u{623}' => Some(0xfef7), '\u{625}' => Some(0xfef9), '\u{627}' => Some(0xfefb), _ => None }) {
            o.extend(char::from_u32(k + tied as u32));
            i += 1;
            tied = false;
            continue;
        }
        let on = n == 4 && next(i - 1).is_some_and(|j| takes(l[j]));
        o.extend(char::from_u32(at + match (tied && n > 1, on) { (false, false) => 0, (true, false) => 1, (false, true) => 2, (true, true) => 3 }));
        tied = on;
    }
    o
}

/// Yönüne göre ters çevrilen ayraçlar
fn mirror(c: char) -> char {
    match c { '(' => ')', ')' => '(', '[' => ']', ']' => '[', '{' => '}', '}' => '{', '<' => '>', '>' => '<', '«' => '»', '»' => '«', '‹' => '›', '›' => '‹', '≤' => '≥', '≥' => '≤', c => c }
}
fn unseen(c: char) -> bool { matches!(c as u32, 0x200c..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069) }
/// Sağdan sola parçanın soldan sağa çizilecek hâli
pub fn flip(t: &str) -> String { t.chars().rev().filter(|c| !unseen(*c)).map(mirror).collect() }

/// Yazının her baytının düzeyi: tek sayı sağdan sola
pub fn levels(t: &str, back: bool) -> Vec<u8> {
    BidiInfo::new(t, Some(if back { Level::rtl() } else { Level::ltr() })).levels.iter().map(|l| l.number()).collect()
}
/// Düzeyleri verilen parçaların soldan sağa sırası
pub fn order(l: &[u8]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..l.len()).collect();
    let (top, low) = (l.iter().copied().max().unwrap_or(0), l.iter().copied().filter(|x| x % 2 == 1).min().unwrap_or(u8::MAX));
    for v in (low..=top).rev() {
        let mut i = 0;
        while i < o.len() {
            let mut j = i;
            while j < o.len() && l[o[j]] >= v { j += 1 }
            o[i..j].reverse();
            i = j.max(i + 1);
        }
    }
    o
}
/// Tek satırlık yazının (yazı kutusu, düğme) görünüşü
pub fn line(t: &str, back: bool) -> String {
    if !may(t) { return t.into() }
    let t = join(t.into());
    let l = levels(&t, back);
    let mut runs: Vec<(u8, usize, usize)> = vec![];
    for (i, c) in t.char_indices() {
        match runs.last_mut() { Some(r) if r.0 == l[i] => r.2 = i + c.len_utf8(), _ => runs.push((l[i], i, i + c.len_utf8())) }
    }
    order(&runs.iter().map(|r| r.0).collect::<Vec<_>>()).into_iter().map(|i| { let (v, a, b) = runs[i]; if v % 2 == 1 { flip(&t[a..b]) } else { t[a..b].into() } }).collect()
}
/// Çizilmiş parçanın okunuş sırasındaki asıl harfleri: kopyalama ve arama için
pub fn plain(t: &str) -> std::borrow::Cow<'_, str> {
    if !may(t) { return t.into() }
    let mut o = String::with_capacity(t.len());
    for c in t.chars().rev().map(mirror) {
        let n = c as u32;
        if !(0xfb50..=0xfeff).contains(&n) { o.push(c); continue }
        if let 0xfef5..=0xfefc = n { o.push('\u{644}'); o.push(['\u{622}', '\u{623}', '\u{625}', '\u{627}'][(n - 0xfef5) as usize / 2]); continue }
        o.push((0x621..0x6d3).filter_map(char::from_u32).find(|b| letter(*b).is_some_and(|(at, k)| (at..at + k as u32).contains(&n))).unwrap_or(c));
    }
    o.into()
}
/// `dir=auto`: ilk yön belirten harf sağdan sola mı?
pub fn first(t: &str) -> bool { t.chars().find(|c| c.is_alphabetic()).is_some_and(rtl) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arabic_letters_join_and_flip() {
        assert_eq!(join("Kızıl motor".into()), "Kızıl motor");
        // سلام: sin başta, lam-elif sonda, mim yalın
        assert_eq!(join("سلام".into()), "\u{feb3}\u{fefc}\u{fee1}");
        assert_eq!(join("كتاب".into()), "\u{fedb}\u{fe98}\u{fe8e}\u{fe8f}");
        // Hareke bağlanmayı bozmaz, boşluk bozar
        assert_eq!(join("بَب ب".into()), "\u{fe91}\u{64e}\u{fe90} \u{fe8f}");
        for w in ["سلام", "كتاب", "پرچم", "القسطنطينية"] { assert_eq!(plain(&flip(&join(w.into()))), w) }
        assert_eq!(line("abc (אב) 12", false), "abc (בא) 12");
        assert_eq!(line("אב (12) abc", true), "abc (12) בא");
        assert_eq!(order(&[0, 1, 1, 2, 1, 0]), [0, 4, 3, 2, 1, 5]);
    }
}
