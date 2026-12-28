// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Tel: kutudaki sayfa ile pencere arasındaki borudan geçen değerlerin baytlara çevrilişi.
//! Okuyan taraf gelen hiçbir şeye güvenmez: eksik ya da bozuk ileti `None` olur, uzunluklar eldeki bayta göre sınırlanır.
use crate::{
    cerceve::{Down, Nest, Perch, Up},
    css::{Fun, Len, Rgba, Unit},
    eklenti::{Guest, Script},
    net::{Extra, Flow, Kind, Req, Resp, Within},
    page::{Act, Cmd, Doc, Ev, Key, Mouse, Press, CURSORS},
    paint::{Area, Group, It, List, Stick, R},
    style::{Grad, Shadow},
    vault::Login,
};
use std::{collections::HashMap, hash::Hash, sync::Arc};
use url::Url;

/// Okunmamış baytlar
pub struct In<'a> { left: &'a [u8], /** iç içe kaçıncı değer */ deep: u8 }
impl<'a> In<'a> {
    pub fn new(b: &'a [u8]) -> Self { Self { left: b, deep: 0 } }
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.left.split_at_checked(n)?;
        self.left = b;
        Some(a)
    }
    pub fn rest(&mut self) -> &'a [u8] { std::mem::take(&mut self.left) }
}

pub trait Tel: Sized {
    fn put(&self, o: &mut Vec<u8>);
    fn get(i: &mut In) -> Option<Self>;
    // Bayt dizileri tek tek değil, topluca kopyalanır
    fn put_all(l: &[Self], o: &mut Vec<u8>) { l.iter().for_each(|x| x.put(o)) }
    fn get_all(i: &mut In, n: usize) -> Option<Vec<Self>> {
        // Uydurma bir uzunluk bellek ayırtamaz: her öğe en az bir bayttır
        if n > i.left.len() { return None }
        let mut l = Vec::with_capacity(n.min(4096));
        for _ in 0..n { l.push(Self::get(i)?) }
        Some(l)
    }
}

impl Tel for u8 {
    fn put(&self, o: &mut Vec<u8>) { o.push(*self) }
    fn get(i: &mut In) -> Option<Self> { Some(i.take(1)?[0]) }
    fn put_all(l: &[u8], o: &mut Vec<u8>) { o.extend_from_slice(l) }
    fn get_all(i: &mut In, n: usize) -> Option<Vec<u8>> { i.take(n).map(<[u8]>::to_vec) }
}
macro_rules! number {
    ($($t:ty)*) => { $(impl Tel for $t {
        fn put(&self, o: &mut Vec<u8>) { o.extend_from_slice(&self.to_le_bytes()) }
        fn get(i: &mut In) -> Option<Self> { i.take(size_of::<$t>())?.try_into().ok().map(<$t>::from_le_bytes) }
    })* };
}
number!(u16 u32 u64 i32 f32 f64);
impl Tel for usize {
    fn put(&self, o: &mut Vec<u8>) { (*self as u64).put(o) }
    fn get(i: &mut In) -> Option<Self> { u64::get(i)?.try_into().ok() }
}
impl Tel for bool {
    fn put(&self, o: &mut Vec<u8>) { o.push(*self as u8) }
    fn get(i: &mut In) -> Option<Self> { match u8::get(i)? { 0 => Some(false), 1 => Some(true), _ => None } }
}
impl Tel for () {
    fn put(&self, _: &mut Vec<u8>) {}
    fn get(_: &mut In) -> Option<Self> { Some(()) }
}
fn count(n: usize, o: &mut Vec<u8>) { (n as u32).put(o) }
fn text<'a>(i: &mut In<'a>) -> Option<&'a str> { let n = u32::get(i)? as usize; std::str::from_utf8(i.take(n)?).ok() }
impl Tel for String {
    fn put(&self, o: &mut Vec<u8>) { count(self.len(), o); o.extend_from_slice(self.as_bytes()) }
    fn get(i: &mut In) -> Option<Self> { text(i).map(String::from) }
}
impl Tel for Arc<str> {
    fn put(&self, o: &mut Vec<u8>) { count(self.len(), o); o.extend_from_slice(self.as_bytes()) }
    fn get(i: &mut In) -> Option<Self> { text(i).map(Arc::from) }
}
impl Tel for Url {
    fn put(&self, o: &mut Vec<u8>) { count(self.as_str().len(), o); o.extend_from_slice(self.as_str().as_bytes()) }
    fn get(i: &mut In) -> Option<Self> { Url::parse(text(i)?).ok() }
}
impl<T: Tel> Tel for Option<T> {
    fn put(&self, o: &mut Vec<u8>) { self.is_some().put(o); if let Some(x) = self { x.put(o) } }
    fn get(i: &mut In) -> Option<Self> { Some(if bool::get(i)? { Some(T::get(i)?) } else { None }) }
}
impl<T: Tel> Tel for Result<T, String> {
    fn put(&self, o: &mut Vec<u8>) { self.is_ok().put(o); match self { Ok(x) => x.put(o), Err(e) => e.put(o) } }
    fn get(i: &mut In) -> Option<Self> { Some(if bool::get(i)? { Ok(T::get(i)?) } else { Err(String::get(i)?) }) }
}
impl<T: Tel> Tel for Vec<T> {
    fn put(&self, o: &mut Vec<u8>) { count(self.len(), o); T::put_all(self, o) }
    fn get(i: &mut In) -> Option<Self> { let n = u32::get(i)? as usize; T::get_all(i, n) }
}
impl<T: Tel + Copy, const N: usize> Tel for [T; N] {
    fn put(&self, o: &mut Vec<u8>) { T::put_all(self, o) }
    fn get(i: &mut In) -> Option<Self> { T::get_all(i, N)?.try_into().ok() }
    fn put_all(l: &[Self], o: &mut Vec<u8>) { T::put_all(l.as_flattened(), o) }
    fn get_all(i: &mut In, n: usize) -> Option<Vec<Self>> { Some(T::get_all(i, n.checked_mul(N)?)?.as_chunks::<N>().0.to_vec()) }
}
impl<K: Tel + Eq + Hash, V: Tel> Tel for HashMap<K, V> {
    fn put(&self, o: &mut Vec<u8>) { count(self.len(), o); self.iter().for_each(|(k, v)| { k.put(o); v.put(o) }) }
    fn get(i: &mut In) -> Option<Self> { Some(Vec::<(K, V)>::get(i)?.into_iter().collect()) }
}
impl<T: Tel> Tel for Arc<T> {
    fn put(&self, o: &mut Vec<u8>) { (**self).put(o) }
    fn get(i: &mut In) -> Option<Self> { T::get(i).map(Arc::new) }
}
impl<T: Tel> Tel for Box<T> {
    fn put(&self, o: &mut Vec<u8>) { (**self).put(o) }
    fn get(i: &mut In) -> Option<Self> { T::get(i).map(Box::new) }
}
macro_rules! several {
    ($($($n:ident)+;)*) => { $(impl<$($n: Tel),+> Tel for ($($n,)+) {
        #[allow(non_snake_case)]
        fn put(&self, o: &mut Vec<u8>) { let ($($n,)+) = self; $($n.put(o);)+ }
        fn get(i: &mut In) -> Option<Self> { Some(($($n::get(i)?,)+)) }
    })* };
}
several! { A B; A B C; A B C D; A B C D E; }

/// Yapılar alan alan, seçenekler numarasıyla yazılır. `else` bölümündekiler telden geçmez
macro_rules! tel {
    (struct $t:ty { $($f:ident),* } $($g:ident: $d:expr),*) => { impl Tel for $t {
        fn put(&self, o: &mut Vec<u8>) { $(self.$f.put(o);)* }
        fn get(i: &mut In) -> Option<Self> { $(let $f = Tel::get(i)?;)* Some(Self { $($f,)* $($g: $d,)* }) }
    } };
    (enum $t:ident { $($n:literal $v:ident $(($($a:ident),*))? $({$($f:ident),*})?),* } $(else $($p:pat_param)|+)?) => { impl Tel for $t {
        fn put(&self, o: &mut Vec<u8>) { match self {
            $(Self::$v $(($($a),*))? $({$($f),*})? => { o.push($n); $($($a.put(o);)*)? $($($f.put(o);)*)? })*
            $($($p)|+ => o.push(255),)?
        } }
        fn get(i: &mut In) -> Option<Self> {
            // İç içe değerler (Len) okuyanın yığınını taşıramaz
            i.deep = i.deep.checked_add(8)?;
            let x = match u8::get(i)? {
                $($n => { $($(let $a = Tel::get(i)?;)*)? $($(let $f = Tel::get(i)?;)*)? Self::$v $(($($a),*))? $({$($f),*})? })*
                _ => return None,
            };
            i.deep -= 8;
            Some(x)
        }
    } };
}

impl Tel for Rgba {
    fn put(&self, o: &mut Vec<u8>) { o.extend_from_slice(&[self.0, self.1, self.2, self.3]) }
    fn get(i: &mut In) -> Option<Self> { let c = i.take(4)?; Some(Rgba(c[0], c[1], c[2], c[3])) }
}

// ---- çizim listesi ----

tel!(struct R { x, y, w, h });
tel!(enum Unit { 0 Em, 1 Rem, 2 Vw, 3 Vh, 4 Vmin, 5 Vmax, 6 Ch });
tel!(enum Fun { 0 Near, 1 Up, 2 Down, 3 Zero, 4 Mod, 5 Rem, 6 Abs, 7 Hypot, 8 Sign, 9 Sqrt, 10 Pow, 11 Exp, 12 Log, 13 Sin, 14 Cos, 15 Tan });
tel!(enum Len { 0 Auto, 1 Px(a), 2 Pct(a), 3 U(a, b), 4 Sum(a), 5 Mul(a, b), 6 Min(a), 7 Max(a), 8 MinC, 9 MaxC, 10 Fit, 11 Fr(a), 12 Fun(a, b) });
tel!(struct Grad { angle, stops, radial, conic, repeat, at, circle, reach, wide, tile });
tel!(struct Shadow { x, y, blur, spread, color, inset, under });
tel!(struct Area { node, r, vis, fixed, at, max, user, bare, seq });
tel!(struct Stick { y, h, top, bottom, up, down, area });
tel!(struct Group { at, path, masked, blend, drops });
tel!(enum It {
    0 Rect(a, b, c), 1 Grad(a, b, c), 2 Border(a, b, c, d), 3 Dash(a, b, c, d, e), 4 Shadow(a, b, c), 5 Img(a, b, c, d, e),
    6 Text { x, base, w, text, face, size, spacing, c, node }, 7 Glow { x, base, text, face, size, spacing, c, blur },
    8 Clip(a, b), 9 Unclip, 10 Roll(a), 11 Stick(a), 12 Unstick, 13 Warp(a, b, c), 14 Unwarp, 15 Group(a, b), 16 Masked, 17 Ungroup, 18 Frost(a, b, c)
});
tel!(struct List { items, fixed, hits, veils, areas, sticks, canvas, anchors, veil } lives: vec![]);

// ---- pencereden sayfaya ----

// Go, Own, Bye, Net ve Kutu pencerenin kendi işçisinin işidir, telden geçmez

tel!(enum Key { 0 Back, 1 Del, 2 Left, 3 Right, 4 Up, 5 Down, 6 Home, 7 End, 8 Enter, 9 Tab, 10 BackTab, 11 Esc });
use crate::page::Sweep;
tel!(enum Sweep { 0 Down, 1 Drag, 2 Word, 3 All, 4 Shift, 5 Right });
tel!(enum Act { 0 Move, 1 Down, 2 Up, 3 Wheel, 4 Leave });
tel!(struct Mouse { kind, x, y, button, held, mods, by, finger });
tel!(struct Press { down, name, code, num, mods, again, side, edit, text });
tel!(struct Login { host, https, user, pass });
tel!(struct Doc { name, kind, time, data });
tel!(enum Cmd {
    0 Take(a, b, c), 1 Leave, 2 Size(a, b, c), 3 View(a), 4 Roll(a, b, c), 5 Click { node, x, y, new }, 6 Hover(a, b), 7 Mouse(a), 8 Drawn, 9 Press(a),
    10 Pop(a, b), 11 Settle, 12 Key(a), 13 Text(a), 14 Choose(a, b), 15 Fill(a), 16 Dark(a), 17 Show(a), 18 Full(a), 19 Stop, 20 Nest(a, b), 21 Above(a, b), 22 Perch(a), 23 Files(a, b), 24 Read, 25 Guests(a), 26 Visit(a, b, c), 27 Ext(a, b), 28 Paint(a, b, c), 29 Beside(a, b, c), 30 Sweep(a, b, c)
} else _);

// ---- eklentiler ----

tel!(struct Script { at, src, when, main });
tel!(struct Guest { id, kin, js, css, page });

// ---- sayfanın içindeki sayfalar ----

tel!(struct Perch { name, above, lone, me, kin });
tel!(enum Down { 0 Load(a), 1 Say { from, body }, 2 Full(a), 3 Aim(a, b) });
tel!(enum Up { 0 Load, 1 Say { from, to, body, top }, 2 Go(a, b), 3 Aim(a, b), 4 Beside { from, to, body, who } });
tel!(enum Nest { 0 Open { req, html, lone, name, sandbox, size }, 1 Size(a, b), 2 Shut, 3 Input(a), 4 Say { to, body } });

// ---- ağ ----

tel!(enum Kind { 0 Page, 1 Style, 2 Image, 3 Script, 4 Fetch });
tel!(struct Extra { method, heads, ctype } live: None, pipe: None);
tel!(struct Req { url, kind, body, from, extra } within: Within::default());
tel!(struct Resp { url, status, head, body, file });
tel!(enum Flow { 0 Head(a, b, c), 1 Data(a), 2 End(a) });

// ---- sayfadan pencereye ----

/// İmleç adı: bilinmeyen ad boş okunur
impl Tel for &'static str {
    fn put(&self, o: &mut Vec<u8>) { count(self.len(), o); o.extend_from_slice(self.as_bytes()) }
    fn get(i: &mut In) -> Option<Self> { let t = text(i)?; Some(CURSORS.iter().find(|c| **c == t).copied().unwrap_or("")) }
}
tel!(enum Ev {
    0 Commit { url, own, swap }, 1 Title(a), 2 Icon(a), 3 Progress(a), 4 Scroll(a), 5 Error(a, b), 6 File { name, size, req, view }, 7 Keep { name, data },
    8 Menu { node, at, opts }, 9 Open(a, b), 10 Own(a, b), 11 Say(a), 12 Copy(a), 13 Moved(a, b), 14 Hop(a), 15 Need(a, b), 16 Film(a), 17 Full(a), 18 Cursor(a),
    19 Context, 20 Mine(a), 21 Turn(a, b), 22 Spare(a, b), 23 Crash, 24 Load(a, b, c), 25 Pic(a, b), 26 Bare, 27 Nest(a, b), 28 Up(a), 29 Pick { node, accept, multi }, 30 Article(a, b), 31 Ext(a, b, c)
} else Self::Scene(_) | Self::Pid(_) | Self::Patch { .. });

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn pack<T: Tel>(x: &T) -> Vec<u8> { let mut o = vec![]; x.put(&mut o); o }
    /// Yazılan değer okunup yeniden yazılınca aynı baytlar çıkar; eksik ya da bozuk olanı okumak kimseyi düşürmez
    fn check<T: Tel>(x: T) {
        let b = pack(&x);
        let mut i = In::new(&b);
        let y = T::get(&mut i).expect("okunamadı");
        assert!(i.rest().is_empty() && pack(&y) == b);
        for n in 0..b.len().min(300) { assert!(T::get(&mut In::new(&b[..n])).is_none(), "{n}/{}", b.len()) }
        for k in 0..b.len().min(2000) { for v in [0, 1, 255, b[k] ^ 0x40] { let mut c = b.clone(); c[k] = v; let _ = T::get(&mut In::new(&c)); } }
    }

    #[test]
    fn round_trip() {
        let u = || Url::parse("https://deneme.test/a?b=ç").unwrap();
        let r = R { x: 1.5, y: -2.0, w: 3e5, h: 0.0 };
        let c = Rgba(1, 2, 3, 255);
        let area = Area { node: 7, r, vis: r, fixed: true, at: (1.0, 2.0), max: (3.0, 4.0), user: (true, false), bare: false, seq: 9 };
        let len = Len::Sum(vec![Len::Px(1.0), Len::Mul(2.0, Box::new(Len::Min(vec![Len::U(3.0, Unit::Vw), Len::Pct(50.0)].into()))), Len::Auto].into());
        check(List {
            items: vec![
                It::Rect(r, c, [1.0; 4]), It::Grad(r, Grad { angle: 90.0, stops: vec![(c, Some(len.clone()))], repeat: true, at: Some((len.clone(), len.clone())), circle: true, reach: 2, wide: Some((len.clone(), len)), tile: Some(([1.0, 2.0, 3.0, 4.0], (true, false))), ..Default::default() }.into(), [0.0; 4]),
                It::Border(r, [1.0; 4], [c; 4], [2.0; 4]), It::Shadow(r, [0.0; 4], Shadow { x: 1.0, y: 2.0, blur: 3.0, spread: 4.0, color: c, inset: true, under: false }.into()),
                It::Text { x: 1.0, base: 2.0, w: 3.0, text: "Merhaba ğüşiöç".into(), face: 3, size: 16.0, spacing: 0.0, c, node: 5 },
                It::Clip(r, [0.0; 4]), It::Roll(area.clone().into()), It::Unclip, It::Unstick, It::Warp(r, [0.0, 1.0, -1.0, 0.0], (1.0, 2.0)), It::Unwarp,
                It::Group(r, crate::paint::Group { at: r, path: vec![(0.0, 0.5), (1.0, 0.0), (1.0, 1.0)], masked: true, blend: 3, drops: vec![] }.into()), It::Masked, It::Ungroup, It::Frost(r, [1.0; 4], 8.0),
            ],
            areas: vec![area.into()], ..Default::default()
        });
        check(HashMap::from([(3usize, "https://deneme.test/".to_string())]));
        let resp = Resp { url: u(), status: 200, head: HashMap::from([("content-type".into(), "text/html".into())]), body: vec![0, 1, 2, 255], file: None };
        for c in [
            Cmd::Take(resp, true, 3), Cmd::Leave, Cmd::Pop(u(), -2), Cmd::Size(900.0, 600.0, 1.25), Cmd::Roll(4, 1.0, -2.0), Cmd::Click { node: Some(8), x: 1.0, y: 2.0, new: true },
            Cmd::Text("yazı".into()), Cmd::Key(Key::Enter), Cmd::Sweep(1.0, 2.0, Sweep::Word), Cmd::Files(3, vec![Doc { name: "a.txt".into(), kind: "text/plain".into(), time: 5.0, data: vec![1, 0, 255] }]), Cmd::Fill(Box::new(Login { host: "deneme.test".into(), https: true, user: "ali".into(), pass: "gizli".into() })), Cmd::Stop,
            Cmd::Ext("a".repeat(32), "{}".into()), Cmd::Paint("b{}".into(), true, false), Cmd::Guests(vec![crate::eklenti::Guest { id: "b".repeat(32), kin: "{}".into(), ..Default::default() }]),
        ] { check(c) }
        let req = Req { url: u(), kind: Kind::Fetch, body: Some(vec![9; 40]), from: Some(u()), extra: Some(Box::new(Extra { method: "POST".into(), heads: vec![("x-a".into(), "b".into())], ctype: "text/plain".into(), live: None, pipe: None })), within: Within::default() };
        for e in [
            Ev::Commit { url: u(), own: false, swap: true }, Ev::Title("Başlık".into()), Ev::Load(req, false, 1), Ev::Pic(("https://deneme.test/r.png".into(), 2, 2), vec![[1, 2, 3, 4]; 4]),
            Ev::Menu { node: 3, at: r, opts: vec![("a".into(), "b".into())] }, Ev::Cursor("pointer"), Ev::Copy("x".into()), Ev::Article("Başlık".into(), vec![(1, "a".into()), (3, "ç".into())]), Ev::Pick { node: 4, accept: "image/*".into(), multi: true }, Ev::Bare, Ev::Ext("a".repeat(32), "https://deneme.test/".into(), "{}".into()),
        ] { check(e) }
        check(Flow::Head(206, "https://deneme.test/v".into(), HashMap::new()));
    }

    #[test]
    fn lies_are_refused() {
        // Dört milyar öğelik dizi sözü bellek ayırtmaz
        let mut b = u32::MAX.to_le_bytes().to_vec();
        b.extend([0; 64]);
        let t = std::time::Instant::now();
        assert!(Vec::<u8>::get(&mut In::new(&b)).is_none() && Vec::<[u8; 4]>::get(&mut In::new(&b)).is_none() && String::get(&mut In::new(&b)).is_none() && Vec::<It>::get(&mut In::new(&b)).is_none());
        // İç içe yüz bin değer yığını taşırmaz: Mul(1, Mul(1, …
        let deep: Vec<u8> = [5, 0, 0, 128, 63].repeat(100_000);
        assert!(Len::get(&mut In::new(&deep)).is_none());
        assert!(t.elapsed() < Duration::from_secs(1));
        // Bilinmeyen imleç
        assert_eq!(<&'static str>::get(&mut In::new(&pack(&String::from("url(x)")))), Some(""));
        assert!(bool::get(&mut In::new(&[2])).is_none() && Key::get(&mut In::new(&[99])).is_none());
    }
}
