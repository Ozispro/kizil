// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Formüller (`<math>`) ve okunuş yazıları (`<ruby>`). Her parça bir kutudur: harflerin gerçek boyu ölçülür, kesir
//! çizgisi ve kök işareti ona göre yerleşir. Boya göre uzayan ayraçlar küçük bir SVG olarak çizilir.
use super::*;

const AXIS: f32 = 0.25;

/// Kendi yerleşimi olan formül öğesi mi?
pub(super) fn math(tag: &str) -> bool {
    matches!(tag, "math" | "mrow" | "mstyle" | "mpadded" | "merror" | "mphantom" | "menclose" | "mfenced" | "maction" | "semantics" | "mfrac" | "msqrt" | "mroot" | "msub" | "msup" | "msubsup" | "mmultiscripts"
        | "mprescripts" | "none" | "munder" | "mover" | "munderover" | "mspace") || token(tag)
}
fn token(tag: &str) -> bool { matches!(tag, "mi" | "mn" | "mo" | "ms" | "mtext") }

/// `0.5em`, `3px`, `thickmathspace`
fn unit(v: &str, em: f32) -> Option<f32> {
    let v = v.trim();
    let named = |n: f32| Some(n / 18.0 * em);
    match v { "veryverythinmathspace" => return named(1.0), "verythinmathspace" => return named(2.0), "thinmathspace" => return named(3.0), "mediummathspace" => return named(4.0), "thickmathspace" => return named(5.0), "verythickmathspace" => return named(6.0), "veryverythickmathspace" => return named(7.0), _ => {} }
    let i = v.find(|c: char| !matches!(c, '0'..='9' | '.' | '-' | '+')).unwrap_or(v.len());
    let n: f32 = v[..i].parse().ok()?;
    Some(n * match v[i..].trim() { "em" => em, "ex" => em * 0.5, "px" => 1.0, "pt" => 4.0 / 3.0, "cm" => 37.8, "mm" => 3.78, "in" => 96.0, "" if n == 0.0 => 0.0, _ => return None }).filter(|v| v.abs() < 10_000.0)
}

/// İşaretin davranışı: solundaki ve sağındaki boşluk (em), boya göre uzar mı, büyük işaret mi, sınırları satırda yanına mı geçer
#[derive(Clone, Copy, Default)]
struct Op { l: f32, r: f32, tall: bool, big: bool, moves: bool }
fn op(t: &str, first: bool, last: bool) -> Op {
    let o = |l: f32, r: f32| Op { l, r, ..Op::default() };
    if matches!(t, "lim" | "max" | "min" | "sup" | "inf" | "lim sup" | "lim inf" | "limsup" | "liminf") { return Op { moves: true, ..o(0.0, 0.1667) } }
    let mut c = t.chars();
    let (a, one) = (c.next().unwrap_or('\0'), c.next().is_none());
    match a {
        '\0' | '\u{2061}'..='\u{2064}' | '!' | '\'' | '′' | '″' | '%' | '.' | '/' | '∂' | '∇' | '√' | '¬' | '°' | '…' | '⋯' | '⋮' | '⋱' | '¯' | '‾' | '^' | 'ˆ' | '~' | '˜' | '_' | '⏞' | '⏟' | '∠' | '∀' | '∃' if one => o(0.0, 0.0),
        '(' | ')' | '[' | ']' | '{' | '}' | '⟨' | '⟩' | '〈' | '〉' | '⌈' | '⌉' | '⌊' | '⌋' => Op { tall: true, ..o(0.0, 0.0) },
        '|' | '‖' | '∥' | '∣' if first || last => Op { tall: true, ..o(0.0, 0.0) },
        '|' => Op { tall: true, ..o(0.0, 0.0) },
        ',' | ';' => o(0.0, 0.1667),
        '∑' | '∏' | '∐' | '⋃' | '⋂' | '⋁' | '⋀' | '⨁' | '⨂' | '⨀' => Op { big: true, moves: true, ..o(0.1667, 0.1667) },
        '∫'..='∳' => Op { big: true, ..o(0.1667, 0.1667) },
        '+' | '-' | '−' | '±' | '∓' if first => o(0.0, 0.0),
        '+' | '-' | '−' | '±' | '∓' | '×' | '÷' | '·' | '⋅' | '∗' | '*' | '∘' | '∪' | '∩' | '∧' | '∨' | '⊕' | '⊖' | '⊗' | '∖' => o(0.2222, 0.2222),
        _ if first || last => o(0.0, 0.0),
        _ => o(0.2778, 0.2778),
    }
}

/// Uzayan işaretin çizimi
fn drawn(c: char, w: f32, h: f32, t: f32) -> Option<String> {
    let (m, y, r) = (t / 2.0, h / 2.0, (h * 0.2).min(w * 0.8));
    let d = match c {
        '(' => format!("M{} {m}C{} {} {} {} {} {}", w * 0.88, w * 0.1, h * 0.25, w * 0.1, h * 0.75, w * 0.88, h - m),
        ')' => format!("M{} {m}C{} {} {} {} {} {}", w * 0.12, w * 0.9, h * 0.25, w * 0.9, h * 0.75, w * 0.12, h - m),
        '[' => format!("M{} {m}H{}V{}H{0}", w * 0.85, w * 0.35, h - m),
        ']' => format!("M{} {m}H{}V{}H{0}", w * 0.15, w * 0.65, h - m),
        '⌈' => format!("M{} {m}H{}V{h}", w * 0.85, w * 0.35),
        '⌉' => format!("M{} {m}H{}V{h}", w * 0.15, w * 0.65),
        '⌊' => format!("M{} 0V{}H{}", w * 0.35, h - m, w * 0.85),
        '⌋' => format!("M{} 0V{}H{}", w * 0.65, h - m, w * 0.15),
        '{' => format!("M{a} {m}Q{b} {m} {b} {r}V{}Q{b} {y} {} {y}Q{b} {y} {b} {}V{}Q{b} {z} {a} {z}", y - r, w * 0.12, y + r, h - r, a = w * 0.88, b = w * 0.5, z = h - m),
        '}' => format!("M{a} {m}Q{b} {m} {b} {r}V{}Q{b} {y} {} {y}Q{b} {y} {b} {}V{}Q{b} {z} {a} {z}", y - r, w * 0.88, y + r, h - r, a = w * 0.12, b = w * 0.5, z = h - m),
        '|' | '∣' => format!("M{} 0V{h}", w * 0.5),
        '‖' | '∥' => format!("M{} 0V{h}M{} 0V{h}", w * 0.3, w * 0.7),
        '⟨' | '〈' => format!("M{} 0L{} {y}L{0} {h}", w * 0.85, w * 0.2),
        '⟩' | '〉' => format!("M{} 0L{} {y}L{0} {h}", w * 0.15, w * 0.8),
        '√' => { let k = h - (h * 0.45).min(w); format!("M{m} {}L{} {k}L{} {}L{w} {m}", k + w * 0.12, w * 0.24, w * 0.5, h - t) }
        '→' | '⟶' | '⃗' => format!("M0 {y}H{}M{} {m}L{} {y}L{1} {}", w - t, w - h * 0.7, w - m, h - m),
        '←' | '⟵' => format!("M{t} {y}H{w}M{} {m}L{m} {y}L{0} {}", h * 0.7, h - m),
        '↔' | '⟷' => format!("M{t} {y}H{}M{} {m}L{m} {y}L{1} {z}M{} {m}L{} {y}L{2} {z}", w - t, h * 0.7, w - h * 0.7, w - m, z = h - m),
        '^' | 'ˆ' | '\u{302}' => format!("M{m} {}L{} {m}L{} {0}", h - m, w * 0.5, w - m),
        '~' | '˜' | '\u{303}' => format!("M{m} {}C{} {} {} {} {} {}", h - m, w * 0.3, -h * 0.6, w * 0.7, h * 1.6, w - m, m),
        '⏞' | '︷' => format!("M{m} {h}Q{m} {y} {h} {y}H{}Q{x} {y} {x} 0Q{x} {y} {} {y}H{}Q{e} {y} {e} {h}", w / 2.0 - h, w / 2.0 + h, w - h, x = w / 2.0, e = w - m),
        '⏟' | '︸' => format!("M{m} 0Q{m} {y} {h} {y}H{}Q{x} {y} {x} {h}Q{x} {y} {} {y}H{}Q{e} {y} {e} 0", w / 2.0 - h, w / 2.0 + h, w - h, x = w / 2.0, e = w - m),
        _ => return None,
    };
    Some(d)
}

/// Yerleşen parçaların toplam eni, taban çizgisinin üstü ve altı
type Size = (f32, f32, f32);

impl Layouter<'_> {
    /// Büyük yazılan formül mü (`display=block`)? İçteki kesirler ve üsler küçüktür
    fn showy(&self, n: Id) -> bool {
        let d = self.dom;
        let mut c = n;
        for _ in 0..60 {
            let p = d.nodes[c].parent;
            if let Some(v) = d.attr(c, "displaystyle") { return v.eq_ignore_ascii_case("true") }
            if d.tag(c) == "math" { return d.attr(c, "display").is_some_and(|v| v.eq_ignore_ascii_case("block")) }
            let Some(p) = p else { return false };
            let base = d.elem_kids(p).next() == Some(c);
            if d.tag(p) == "mfrac" || !base && matches!(d.tag(p), "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mmultiscripts" | "mroot") || d.tag(p) == "mtable" { return false }
            c = p;
        }
        false
    }
    /// Öğenin özündeki işaret: `<munderover><mo>∑</mo>…`
    fn core(&self, n: Id) -> Option<Id> {
        let (d, mut c) = (self.dom, n);
        for _ in 0..20 {
            match d.tag(c) {
                "mo" => return Some(c),
                "msub" | "msup" | "msubsup" | "munder" | "mover" | "munderover" | "mmultiscripts" => {}
                "mrow" | "mstyle" | "mpadded" | "mphantom" | "semantics" if d.elem_kids(c).nth(1).is_none() => {}
                _ => return None,
            }
            c = d.elem_kids(c).next()?;
        }
        None
    }
    fn word_of(&self, n: Id) -> String { self.dom.text(n).split_whitespace().collect::<Vec<_>>().join(" ") }

    /// Formül öğesinin içi: harfler ya da yalnızca kutular
    pub(super) fn formula(&mut self, b: &mut Bx, kids: Vec<Node>) {
        let n = b.node.unwrap_or(0);
        if token(self.dom.tag(n)) {
            let t = self.word_of(n);
            let mut s = b.s.clone();
            let own = self.dom.attr(n, "mathvariant");
            if self.dom.tag(n) == "mi" && t.chars().nth(1).is_none() && own.is_none() || own.is_some_and(|v| v.contains("italic")) { Arc::make_mut(&mut s).italic = true }
            if self.dom.tag(n) == "mo" && op(&t, false, false).big && self.showy(n) { Arc::make_mut(&mut s).size *= 1.5 }
            let t = if self.dom.tag(n) == "mo" && t == "-" { "−".into() } else { t };
            b.inl.push(Inl::Text(t, s, n));
            return;
        }
        for k in kids {
            match k {
                Node::Box(x) => b.kids.push(x),
                Node::Inline(s, n, kk, look, tally) => {
                    let mut t = (*s).clone();
                    t.display = Display::InlineBlock;
                    let mut a = Bx::new(Some(n), t.into(), Kind::Block);
                    (a.made, a.tally) = (look, tally);
                    self.fill(&mut a, kk);
                    b.kids.push(a);
                }
                _ => {}
            }
        }
    }
    /// `<ruby>`: her yazı, okunuşuyla birlikte bölünmeyen bir kutu olur
    pub(super) fn ruby(&mut self, s: &Arc<Style>, kids: Vec<Node>) -> Vec<Node> {
        let tag = |me: &Self, k: &Node| match k { Node::Inline(_, n, ..) => me.dom.tag(*n).to_string(), Node::Box(b) => b.node.map(|n| me.dom.tag(n).to_string()).unwrap_or_default(), _ => String::new() };
        let (mut out, mut base) = (vec![], vec![]);
        let mut kids: std::collections::VecDeque<Node> = kids.into();
        while let Some(k) = kids.pop_front() {
            match (&*tag(self, &k), k) {
                ("rtc", Node::Inline(.., kk, _, _)) => for k in kk.into_iter().rev() { kids.push_front(k) },
                ("rt", Node::Inline(rs, n, kk, ..)) => {
                    let boxed = |s: &Style| { let mut t = s.clone(); (t.display, t.lh, t.indent) = (Display::InlineBlock, LineH::Normal, 0.0); Arc::new(t) };
                    let mut a = Bx::new(None, boxed(&s.child()), Kind::Block);
                    self.fill(&mut a, std::mem::take(&mut base));
                    let mut r = Bx::new(Some(n), boxed(&rs), Kind::Block);
                    self.fill(&mut r, kk);
                    let mut p = Bx::new(None, boxed(&s.child()), Kind::Math);
                    p.kids = vec![a, r];
                    out.push(Node::Box(p));
                }
                (_, k) => base.push(k),
            }
        }
        out.append(&mut base);
        out
    }

    fn tick(size: f32) -> f32 { (size * 0.06).round().max(1.0) }
    /// Parçanın eni, taban çizgisinin üstü ve altı
    fn part(&mut self, k: &mut Bx) -> Size {
        // Uzamış ayraç asıl boyuna döner
        if k.k == Kind::Math && !k.inl.is_empty() { k.done.clear(); k.seen = None; k.kids.clear(); }
        self.item(k, f32::from(u16::MAX), None, None, None);
        if k.k == Kind::Table { let a = k.h / 2.0 + AXIS * k.s.size; return (k.w, a, k.h - a) }
        let a = self.footing(k).0;
        (k.w, a, k.h - a)
    }
    fn piece(&mut self, s: &Style, k: Kind, x: f32, y: f32, w: f32, h: f32, fill: bool) -> Bx {
        let mut t = s.child();
        t.display = Display::InlineBlock;
        if fill { t.bg = s.color }
        let mut b = Bx::new(None, t.into(), k);
        self.item(&mut b, w, None, Some(w), Some(h));
        (b.x, b.y) = (x, y);
        b
    }
    fn sketch(&mut self, s: &Style, c: char, x: f32, y: f32, w: f32, h: f32) -> Option<Bx> {
        let t = Self::tick(s.size);
        // Aynı boydaki işaretler aynı resmi kullansın diye boy tam sayıdır
        let (w, h) = (w.ceil().clamp(1.0, 4000.0), h.ceil().clamp(1.0, 4000.0));
        let q = s.color;
        let k: Arc<str> = format!("svg:<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><path fill=\"none\" stroke=\"#{:02x}{:02x}{:02x}\" stroke-opacity=\"{}\" stroke-width=\"{t}\" d=\"{}\"/></svg>", q.0, q.1, q.2, q.3 as f32 / 255.0, drawn(c, w, h, t)?).into();
        if !self.images.contains_key(&k) && !self.wanted.contains(&k) { self.wanted.push(k.clone()) }
        Some(self.piece(s, Kind::Image(k), x, y, w, h, false))
    }
    /// İşareti istenen boya uzatır
    fn stretch(&mut self, k: &mut Bx, w: Option<f32>, h: f32) -> bool {
        let Some(c) = k.node.map(|n| self.word_of(n)).filter(|t| t.chars().nth(1).is_none()).and_then(|t| t.chars().next()) else { return false };
        let s = k.s.clone();
        let w = w.unwrap_or(if matches!(c, '|' | '∣') { s.size * 0.28 } else { (s.size * 0.36 + h * 0.03).min(s.size * 0.8) });
        // Düz çizgi resim değil, dolu bir kutudur
        let line = matches!(c, '¯' | '‾' | '_' | '―' | '─' | '\u{304}' | '\u{305}' | '\u{332}');
        let p = if line { let t = Self::tick(s.size); Some(self.piece(&s, Kind::Block, 0.0, 0.0, w, t, true)) } else { self.sketch(&s, c, 0.0, 0.0, w, h) };
        let Some(p) = p else { return false };
        (k.w, k.h) = (p.w, p.h);
        k.frags.clear();
        k.kids = vec![p];
        true
    }
    /// Yan yana dizer; taban çizgisi 0'dır, sonra `settle_at` ile indirilir
    fn row(&mut self, kids: &mut [Bx], inside: bool) -> Size {
        let n = kids.iter().filter(|k| !k.out()).count();
        let (mut asc, mut desc) = (0f32, 0f32);
        let mut l: Vec<(Size, Op, bool)> = vec![];
        for (i, k) in kids.iter_mut().filter(|k| !k.out()).enumerate() {
            let z = self.part(k);
            let mut o = Op::default();
            let mut tall = false;
            if let Some(m) = k.node.and_then(|x| self.core(x)) {
                let t = self.word_of(m);
                let form = self.dom.attr(m, "form").unwrap_or("");
                o = op(&t, form == "prefix" || form.is_empty() && i == 0 && n > 1, form == "postfix" || form.is_empty() && i + 1 == n && n > 1);
                let em = k.s.size;
                (o.l, o.r) = (o.l * em, o.r * em);
                // Üs ve indis içinde aralar kapanır
                if inside || n == 1 { (o.l, o.r) = (0.0, 0.0) }
                if let Some(v) = self.dom.attr(m, "lspace").and_then(|v| unit(v, em)) { o.l = v }
                if let Some(v) = self.dom.attr(m, "rspace").and_then(|v| unit(v, em)) { o.r = v }
                tall = self.dom.tag(k.node.unwrap_or(0)) == "mo" && match self.dom.attr(m, "stretchy") { Some(v) => v == "true", None => o.tall };
            }
            if !tall { (asc, desc) = (asc.max(z.1), desc.max(z.2)) }
            l.push((z, o, tall));
        }
        let mut x = 0f32;
        let (mut top, mut low) = (asc, desc);
        for (k, (mut z, o, tall)) in kids.iter_mut().filter(|k| !k.out()).zip(l) {
            let axis = AXIS * k.s.size;
            let half = (asc - axis).max(desc + axis);
            if tall && half * 2.0 > (z.1 + z.2) * 1.1 && self.stretch(k, None, half * 2.0) { z = (k.w, k.h / 2.0 + axis, k.h / 2.0 - axis) }
            (top, low) = (top.max(z.1), low.max(z.2));
            x += o.l;
            (k.x, k.y) = (x, -z.1);
            x += z.0 + o.r;
        }
        (x.max(0.0), top, low)
    }
    fn scripts(&mut self, b: &mut Bx, base: Size, post: &[(Option<usize>, Option<usize>)], pre: &[(Option<usize>, Option<usize>)]) -> Size {
        let em = b.s.size;
        let mut sizes = HashMap::new();
        for i in post.iter().chain(pre).flat_map(|p| [p.0, p.1]).flatten() { let z = self.part(&mut b.kids[i]); sizes.insert(i, z); }
        let (mut up, mut down) = (0f32, 0f32);
        for (lo, hi) in post.iter().chain(pre) {
            let (lo, hi) = (lo.and_then(|i| sizes.get(&i)), hi.and_then(|i| sizes.get(&i)));
            if let Some(z) = hi { up = up.max(em * 0.38).max(base.1 - em * 0.28).max(z.2 + em * 0.12) }
            if let Some(z) = lo { down = down.max(em * 0.16).max(base.2 + em * 0.08).max(z.1 - em * 0.36) }
            if let (Some(a), Some(c)) = (lo, hi) { let gap = up - c.2 + down - a.1; if gap < em * 0.15 { down += em * 0.15 - gap } }
        }
        let (mut asc, mut desc, mut x) = (base.1, base.2, 0f32);
        let mut put = |me: &mut Bx, l: &[(Option<usize>, Option<usize>)], x: &mut f32, left: bool| for (lo, hi) in l {
            let of = |i: &Option<usize>| i.and_then(|i| sizes.get(&i).copied()).unwrap_or_default();
            let w = of(lo).0.max(of(hi).0);
            for (i, y) in [(lo, down), (hi, -up)] {
                let Some(i) = *i else { continue };
                let z = sizes[&i];
                (me.kids[i].x, me.kids[i].y) = (*x + if left { w - z.0 } else { 0.0 }, y - z.1);
                (asc, desc) = (asc.max(z.1 - y), desc.max(z.2 + y));
            }
            *x += w + em * 0.05;
        };
        put(b, pre, &mut x, true);
        (b.kids[0].x, b.kids[0].y) = (x, -base.1);
        x += base.0;
        put(b, post, &mut x, false);
        (x, asc, desc)
    }
    /// Formül öğesini yerleştirir; içeriğin boyunu döndürür
    pub(super) fn math(&mut self, b: &mut Bx, iw: f32, e: &[f32; 4]) -> (f32, f32) {
        b.frags.clear();
        let (n, s) = (b.node, b.s.clone());
        let em = s.size;
        let t = Self::tick(em);
        let tag = n.map_or("ruby", |n| self.dom.tag(n));
        if let Some(Inl::Text(x, ts, n)) = b.inl.first() {
            let (x, ts, n) = (x.clone(), ts.clone(), *n);
            b.kids.clear();
            let f = self.sh.suit(&ts);
            let ink = self.sh.outline(f, ts.size, &x).map(|p| p.bounds());
            let (mut a, mut d) = ink.map_or((0.0, 0.0), |r| (-r.top(), r.bottom()));
            // İtalik harfin ucu yanındakine değmez
            let w = self.sh.width(f, ts.size, ts.spacing, &x).max(ink.map_or(0.0, |r| if ts.italic { r.right() } else { 0.0 }));
            let mut low = 0.0;
            if ts.size > em { let (h, x) = (a + d, AXIS * em); low = d - (h / 2.0 - x); (a, d) = (h / 2.0 + x, h / 2.0 - x) }
            b.base = Some((e[0] + a, e[0] + a));
            b.frags.push(Frag::Text { x: e[3], base: e[0] + a - low, w, text: x, s: ts, node: n });
            return (w, a + d);
        }
        // Kendi eklediğimiz çizgiler her seferinde yeniden çizilir
        if tag != "ruby" { b.kids.retain(|k| k.node.is_some()) }
        let many = b.kids.len();
        let z = match tag {
            "ruby" => {
                let (a, r) = (self.part(&mut b.kids[0]), self.part(&mut b.kids[1]));
                let w = a.0.max(r.0);
                let rh = r.1 + r.2;
                (b.kids[0].x, b.kids[0].y) = ((w - a.0) / 2.0, -a.1);
                (b.kids[1].x, b.kids[1].y) = ((w - r.0) / 2.0, -a.1 - rh);
                (w, a.1 + rh, a.2)
            }
            "mspace" => {
                let g = |a: &str| n.and_then(|n| self.dom.attr(n, a)).and_then(|v| unit(v, em)).unwrap_or(0.0);
                (g("width").max(0.0), g("height").max(0.0), g("depth").max(0.0))
            }
            "mfrac" if many >= 2 => {
                let line = match n.and_then(|n| self.dom.attr(n, "linethickness")) { Some("thin") => t, Some("thick") => t * 2.0, Some("medium") | None => t, Some(v) => unit(v, em).unwrap_or(t).max(0.0) };
                let gap = if n.is_some_and(|n| self.showy(n)) { em * 0.2 } else { em * 0.1 };
                let (u, v) = (self.part(&mut b.kids[0]), self.part(&mut b.kids[1]));
                let pad = em * 0.08;
                let w = u.0.max(v.0) + pad * 2.0;
                let axis = (AXIS * em).round();
                let (yu, yv) = (-axis - line / 2.0 - gap - u.2, -axis + line / 2.0 + gap + v.1);
                (b.kids[0].x, b.kids[0].y) = ((w - u.0) / 2.0, yu - u.1);
                (b.kids[1].x, b.kids[1].y) = ((w - v.0) / 2.0, yv - v.1);
                if line > 0.0 { let p = self.piece(&s, Kind::Block, 0.0, -axis - line / 2.0, w, line, true); b.kids.push(p) }
                (w + pad, u.1 - yu, v.2 + yv)
            }
            "msqrt" | "mroot" => {
                let index = tag == "mroot" && many >= 2;
                let cut = if index { 1 } else { many };
                let mut l = std::mem::take(&mut b.kids);
                let c = self.row(&mut l[..cut], false);
                let c = (c.0, c.1.max(em * 0.45), c.2);
                let gap = em * 0.12;
                let h = (c.1 + c.2 + gap + t * 2.0).ceil();
                let w = (em * 0.5 + h * 0.06).min(em * 0.9).ceil();
                let top = c.1 + gap + t;
                let mut at = 0.0;
                let mut asc = top;
                if index {
                    let z = self.part(&mut l[1]);
                    at = (z.0 - w * 0.4).max(0.0);
                    let y = top - h * 0.55 - z.2;
                    (l[1].x, l[1].y) = ((w * 0.4 - z.0).max(0.0), -(y.max(-c.2) + z.2 + z.1));
                    asc = asc.max(-l[1].y);
                }
                for k in &mut l[..cut] { k.x += at + w }
                l.extend(self.sketch(&s, '√', at, -top, w, h));
                l.push(self.piece(&s, Kind::Block, at + w - 0.5, -top, c.0 + 1.0, t, true));
                b.kids = l;
                (at + w + c.0 + em * 0.08, asc, h - top)
            }
            "msub" | "msup" | "msubsup" | "mmultiscripts" if many >= 1 => {
                let base = self.part(&mut b.kids[0]);
                let one = |i: usize| (i < many).then_some(i);
                let (post, pre) = match tag {
                    "msub" => (vec![(one(1), None)], vec![]),
                    "msup" => (vec![(None, one(1))], vec![]),
                    "msubsup" => (vec![(one(1), one(2))], vec![]),
                    _ => {
                        let mid = b.kids.iter().position(|k| k.node.is_some_and(|n| self.dom.tag(n) == "mprescripts"));
                        let pairs = |a: usize, z: usize| (a..z).step_by(2).map(|i| (Some(i), Some(i + 1).filter(|i| *i < z))).collect::<Vec<_>>();
                        if let Some(m) = mid { self.part(&mut b.kids[m]); }
                        (pairs(1, mid.unwrap_or(many)), mid.map(|m| pairs(m + 1, many)).unwrap_or_default())
                    }
                };
                self.scripts(b, base, &post, &pre)
            }
            "munder" | "mover" | "munderover" if many >= 2 => {
                let mut c = self.part(&mut b.kids[0]);
                let (lo, hi) = match tag { "munder" => (Some(1), None), "mover" => (None, Some(1)), _ => (Some(1), Some(2).filter(|i| *i < many)) };
                let moves = b.kids[0].node.and_then(|n| self.core(n)).is_some_and(|m| self.dom.attr(m, "movablelimits").map_or_else(|| op(&self.word_of(m), false, false).moves, |v| v == "true"));
                if moves && !n.is_some_and(|n| self.showy(n)) { self.scripts(b, c, &[(lo, hi)], &[]) } else {
                    let sizes: Vec<Size> = (0..many).map(|i| if i == 0 { c } else { self.part(&mut b.kids[i]) }).collect();
                    let mark = |me: &Self, b: &Bx, i: usize| b.kids[i].node.is_some_and(|n| me.dom.tag(n) == "mo" && me.dom.attr(n, "stretchy") != Some("false")) ;
                    // Altındaki ya da üstündeki yazı kadar uzayan ok
                    let wide = sizes[1..].iter().map(|z| z.0).fold(0.0, f32::max);
                    if mark(self, b, 0) && wide > c.0 && matches!(&*self.word_of(b.kids[0].node.unwrap_or(0)), "→" | "←" | "↔" | "⟶" | "⟵" | "⟷") && self.stretch(&mut b.kids[0], Some(wide + em * 0.6), em * 0.45) { let h = b.kids[0].h; c = (b.kids[0].w, h / 2.0 + AXIS * em, h / 2.0 - AXIS * em) }
                    let mut w = c.0;
                    let mut put = vec![];
                    for i in [lo, hi].into_iter().flatten() {
                        let mut z = sizes[i];
                        let m = mark(self, b, i);
                        if m {
                            let h = match &*self.word_of(b.kids[i].node.unwrap_or(0)) { "¯" | "‾" | "_" | "―" | "─" => t, "⏞" | "⏟" | "︷" | "︸" => em * 0.35, "^" | "ˆ" | "~" | "˜" => em * 0.2, _ => em * 0.4 };
                            if c.0 > z.0 * 0.9 && self.stretch(&mut b.kids[i], Some(c.0), h) { z = (b.kids[i].w, b.kids[i].h, 0.0) }
                        }
                        w = w.max(z.0);
                        put.push((i, z, if m { em * 0.08 } else { em * 0.16 }));
                    }
                    (b.kids[0].x, b.kids[0].y) = ((w - c.0) / 2.0, -c.1);
                    let (mut asc, mut desc) = (c.1, c.2);
                    for (i, z, gap) in put {
                        let k = &mut b.kids[i];
                        k.x = (w - z.0) / 2.0;
                        if Some(i) == lo { k.y = c.2 + gap; desc = k.y + z.1 + z.2 } else { asc = c.1 + gap + z.1 + z.2; k.y = -asc }
                    }
                    (w, asc, desc)
                }
            }
            _ => {
                let small = n.and_then(|n| self.dom.nodes[n].parent).is_some_and(|p| matches!(self.dom.tag(p), "msub" | "msup" | "msubsup" | "mmultiscripts") && self.dom.elem_kids(p).next() != n);
                let shown = if tag == "semantics" || tag == "maction" { many.min(1) } else { many };
                b.kids.truncate(shown.max(1));
                let mut l = std::mem::take(&mut b.kids);
                let z = self.row(&mut l, small);
                b.kids = l;
                z
            }
        };
        let x = if tag == "math" && !matches!(s.display, Display::InlineBlock) { match s.align { Align::Center => ((iw - z.0) / 2.0).max(0.0), Align::End => (iw - z.0).max(0.0), _ => 0.0 } } else { 0.0 };
        for k in b.kids.iter_mut().filter(|k| !k.out()) { k.x += e[3] + x; k.y += e[0] + z.1; }
        b.base = Some((e[0] + z.1, e[0] + z.1));
        (z.0, z.1 + z.2)
    }
}
