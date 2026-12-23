// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Belge ağacı. Düğümler tek bir dizide durur; işaretçi yerine sıra numarası kullanılır,
//! böylece serbest bırakılmış belleğe erişim (tarayıcı açıklarının en yaygın türü) baştan mümkün olmaz.
pub type Id = usize;

#[derive(Debug, Clone)]
pub enum Data {
    Doc,
    Elem { tag: String, attrs: Vec<(String, String)> },
    Text(String),
}

#[derive(Debug, Clone)]
pub struct Node {
    pub parent: Option<Id>,
    pub kids: Vec<Id>,
    pub data: Data,
}

#[derive(Debug, Clone)]
pub struct Dom {
    pub nodes: Vec<Node>,
    /// Yeniden kullanılacak boş yerler
    free: Vec<Id>,
}

pub const MAX_NODES: usize = 250_000;
pub const DEEPEST: usize = 260;

impl Dom {
    pub fn new() -> Self {
        Self { nodes: vec![Node { parent: None, kids: vec![], data: Data::Doc }], free: vec![] }
    }
    pub fn make(&mut self, data: Data) -> Id {
        if let Some(i) = self.free.pop() {
            self.nodes[i] = Node { parent: None, kids: vec![], data };
            return i;
        }
        self.nodes.push(Node { parent: None, kids: vec![], data });
        self.nodes.len() - 1
    }
    pub fn full(&self) -> bool {
        self.nodes.len() - self.free.len() >= MAX_NODES
    }
    /// Belgeden çıkmış, kimsenin elinde olmayan alt ağacın yerini geri kazanır
    pub fn release(&mut self, n: Id, gone: &mut dyn FnMut(Id)) {
        let mut l = vec![];
        self.walk(n, &mut |_, x| { l.push(x); true });
        for x in l {
            gone(x);
            self.nodes[x] = Node { parent: None, kids: vec![], data: Data::Text(String::new()) };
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
        let r = self.make(self.nodes[n].data.clone());
        let mut st = if deep { vec![(n, r)] } else { vec![] };
        while let Some((from, to)) = st.pop() {
            for k in self.nodes[from].kids.clone() {
                if self.full() { return None }
                let x = self.make(self.nodes[k].data.clone());
                self.append(to, x);
                st.push((k, x));
            }
        }
        Some(r)
    }
    pub fn detach(&mut self, n: Id) {
        if let Some(p) = self.nodes[n].parent.take() {
            self.nodes[p].kids.retain(|k| *k != n);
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
    }
    pub fn append(&mut self, parent: Id, n: Id) {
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
    /// Belge sırasıyla gezer; `f` false dönerse alt ağaca inilmez. Özyineleme yok: derin belge yığını taşıramaz.
    pub fn walk(&self, n: Id, f: &mut dyn FnMut(&Dom, Id) -> bool) {
        let mut st = vec![n];
        while let Some(x) = st.pop() {
            if f(self, x) {
                st.extend(self.nodes[x].kids.iter().rev());
            }
        }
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
    pub fn by_id(&self, id: &str) -> Option<Id> {
        (0..self.nodes.len()).find(|n| self.attr(*n, "id") == Some(id))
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
