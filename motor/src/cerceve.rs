// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Çerçeve: sayfanın içindeki sayfalar (iframe). Her biri kendi işçisinde, betikliyse kendi kutusunda çalışan ayrı bir
//! sayfadır. Dıştaki sayfa yalnızca yerini bilir: çizimleri pencerede onun yerine konur, fare ve klavye onun üstünden
//! geçer, iletileri (`postMessage`) buradan geçerken gerçek gönderenin adresiyle damgalanır.
use crate::{
    dom::Id,
    net::{self, Req, Resp, Within},
    page::{self, html_escape, Cmd, Ctx, Ev, Scene, Worker},
    paint::{Area, FRAME, R},
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::Sender,
        Arc, Mutex, MutexGuard, Weak,
    },
    time::{Duration, Instant},
};
use url::Url;

/// Bir sayfanın içinde aynı anda açık sayfa ve en çok kaç kat iç içe
pub const MOST: usize = 10;
const DEEP: usize = 3;

/// Sayfadan kendi içindeki sayfaya
pub enum Nest {
    /// `req` ya da `html`; `lone`: sayfanın kaynağından sayılmaz (data:), `sandbox`: özniteliğin değeri
    Open { req: Option<Req>, html: Option<String>, lone: bool, name: String, sandbox: Option<String>, size: (f32, f32) },
    Size(f32, f32),
    Shut,
    /// Fare ya da klavye; yer, çerçevenin sol üst köşesine göre
    Input(Box<Cmd>),
    Say { to: String, body: Vec<u8> },
}
/// Sayfadan onu içine alana
pub enum Up {
    Load,
    /// `from` yolda yazılır, sayfanın söylediğine bakılmaz
    Say { from: String, to: String, body: Vec<u8>, top: bool },
    /// Dıştaki sayfa bu adrese gitsin (`target=_top`); true: en dıştaki
    Go(Req, bool),
    /// Bu adres, adı verilen çerçevede açılsın
    Aim(Req, String),
    /// Dıştakinin içindeki başka bir sayfaya ileti. `from` yolda yazılır
    Beside { from: String, to: String, body: Vec<u8>, who: Id },
}
/// İçteki sayfadan haber
pub enum Down {
    /// Yüklendi; boyu
    Load(f32),
    Say { from: String, body: Vec<u8> },
    Full(bool),
    Aim(Req, String),
}
/// İçteki sayfanın betiklerinin bildiği
#[derive(Clone)]
pub struct Perch { pub name: String, /** dıştakilerin kaynakları, en yakını başta */ pub above: Vec<String>, pub lone: bool, /** dıştaki sayfadaki numarası */ pub me: Id, /** oradaki öteki sayfalar: numarası, adı, kaynağı bununkiyle aynı mı */ pub kin: Vec<(Id, String, bool)> }

/// İçteki sayfanın dıştakilere göre yeri ve izinleri
pub struct Role { pub name: String, pub above: Vec<Url>, /** kaynağı kimseninkiyle aynı sayılmaz: çerezleri ve kayıtları da ayrıdır */ lone: Option<Arc<str>>, pub scripts: bool, popups: bool, top: bool, me: Id, kin: Kin }
/// Bir sayfanın içindekiler: numarası, adı, kaynağı (kaynağı kimseninkiyle aynı sayılmıyorsa yok)
type Kin = Arc<Mutex<Vec<(Id, String, Option<String>)>>>;
impl Role {
    fn new(above: Vec<Url>, name: String, lone: bool, sandbox: Option<&str>, me: Id, kin: Kin) -> Self {
        static LAST: AtomicU64 = AtomicU64::new(1);
        let may = |w: &str| sandbox.is_none_or(|s| s.split_ascii_whitespace().any(|x| x.eq_ignore_ascii_case(w)));
        let lone = lone || !may("allow-same-origin");
        Self {
            name, above, me, kin,
            lone: lone.then(|| format!("tek {}", LAST.fetch_add(1, Relaxed)).into()),
            scripts: may("allow-scripts"), popups: may("allow-popups"), top: may("allow-top-navigation") || may("allow-top-navigation-by-user-activation"),
        }
    }
    /// Çerezlerin ve kayıtların bölümü; en dıştakiyle aynı sitedeyse yok
    pub fn part(&self, u: Option<&Url>) -> Option<Arc<str>> {
        let site = |u: &Url| net::site(u.host_str().unwrap_or(""));
        let top = self.above.last().map(site).unwrap_or_default();
        self.lone.clone().or_else(|| (u.map(site).as_deref() != Some(&*top)).then(|| top.into()))
    }
    /// `u`: sayfanın adresi
    pub fn perch(&self, u: &Url) -> Perch {
        let mine = self.lone.is_none().then(|| u.origin().ascii_serialization());
        let kin = hold(&self.kin).iter().filter(|k| k.0 != self.me).map(|k| (k.0, k.1.clone(), mine.is_some() && k.2 == mine)).collect();
        Perch { me: self.me, kin, name: self.name.clone(), above: self.above.iter().map(|u| u.origin().ascii_serialization()).collect(), lone: self.lone.is_some() }
    }
    /// Site bu sayfanın başka sayfaların içinde gösterilmesine izin veriyor mu
    pub fn welcome(&self, r: &Resp) -> bool {
        let h = |k: &str| r.head.get(k).map(|v| v.to_ascii_lowercase());
        let rule = h("content-security-policy").and_then(|v| v.split([';', ',']).find_map(|d| d.trim().strip_prefix("frame-ancestors").map(|l| l.split_whitespace().map(String::from).collect::<Vec<_>>())));
        if let Some(l) = rule { return self.above.iter().all(|u| l.iter().any(|w| page::fits(w, u, &r.url))) }
        match h("x-frame-options").as_deref().map(|v| v.split(',').next().unwrap_or("").trim()) {
            Some("deny") => false,
            Some("sameorigin") => self.above.iter().all(|u| u.origin() == r.url.origin()),
            _ => true,
        }
    }
}

/// Çizimin gördüğü yüzü
#[derive(Default)]
pub struct Pane { pub scene: Option<Arc<Scene>>, pub at: (f32, f32), /** içindeki kayan alanlar → dıştaki sayfadaki numaraları */ pub ids: HashMap<Id, Id> }
pub type Panes = HashMap<Arc<str>, Arc<Mutex<Pane>>>;
pub fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

struct Kid { to: Worker, pane: Arc<Mutex<Pane>>, role: Arc<Role>, url: Url, size: (f32, f32), seq: u32, full: bool }
struct State {
    me: Weak<Mutex<State>>,
    ctx: Arc<Ctx>,
    /// Sayfanın kendi işçisi ve penceresi (içteyse dıştaki sayfanınki)
    back: Sender<Cmd>,
    out: Box<dyn Fn(Ev) + Send>,
    role: Option<Arc<Role>>,
    url: Url,
    kids: HashMap<Id, Kid>,
    kin: Kin,
    /// Sayfanın son görüntüsü, içindekiler konmadan
    last: Option<Arc<Scene>>,
    /// İçteki alanlara dıştaki sayfada verilen numaralar
    names: HashMap<Id, (Id, Id)>,
    next: Id,
    k: f32,
    dark: bool,
    shown: bool,
    /// Kullanıcının sayfaya son dokunuşu: sayfa yalnızca gerçek fare ve klavyeyi içeri geçirebilir
    felt: Instant,
    /// Kutunun içindeyiz: içteki sayfaları penceredeki uç açar
    boxed: bool,
}

/// Penceredeki işçinin elindeki uç
#[derive(Clone)]
pub struct Nests(Arc<Mutex<State>>);
impl Nests {
    pub fn new(ctx: Arc<Ctx>, back: Sender<Cmd>, dark: bool, role: Option<Arc<Role>>, out: Box<dyn Fn(Ev) + Send>) -> Self {
        let boxed = ctx.net.link().is_some();
        Self(Arc::new_cyclic(|me| Mutex::new(State {
            boxed,
            me: me.clone(), ctx, back, out, role, url: Url::parse("about:blank").expect("adres"), kids: HashMap::new(), kin: Kin::default(), last: None, names: HashMap::new(), next: 1 << 40, k: 1.0, dark, shown: true,
            felt: Instant::now() - Duration::from_secs(60),
        })))
    }
    /// Sayfanın kendi olayı
    pub fn hear(&self, e: Ev) { let s = hold(&self.0); if s.boxed { (s.out)(e) } else { let mut s = s; s.hear(e) } }
    /// Pencereden sayfaya giden; true: içteki sayfanın işiydi
    pub fn relay(&self, c: &Cmd) -> bool { hold(&self.0).relay(c) }
}

impl State {
    fn hear(&mut self, e: Ev) {
        match e {
            Ev::Commit { ref url, .. } => {
                (self.url, self.last) = (url.clone(), None);
                self.kids.clear();
                self.names.clear();
                self.kin = Kin::default();
                (self.out)(e)
            }
            Ev::Moved(ref u, _) => { self.url = u.clone(); (self.out)(e) }
            Ev::Scene(s) if self.kids.is_empty() => (self.out)(Ev::Scene(s)),
            Ev::Scene(s) => { self.last = Some(s); self.emit() }
            Ev::Nest(n, x) => self.nest(n, x),
            Ev::Up(_) if self.role.is_none() => {}
            Ev::Up(Up::Say { to, body, top, .. }) => if self.role.is_some() {
                let from = if self.role.as_ref().is_some_and(|r| r.lone.is_some()) { "null".into() } else { self.url.origin().ascii_serialization() };
                (self.out)(Ev::Up(Up::Say { from, to, body, top }))
            },
            Ev::Up(Up::Beside { to, body, who, .. }) => {
                let from = if self.role.as_ref().is_some_and(|r| r.lone.is_some()) { "null".into() } else { self.url.origin().ascii_serialization() };
                (self.out)(Ev::Up(Up::Beside { from, to, body, who }))
            }
            e => { if matches!(e, Ev::Crash) { self.kids.clear() } (self.out)(e) }
        }
    }

    /// İçteki sayfalara birbirlerini bildirir
    fn meet(&self) {
        *hold(&self.kin) = self.kids.iter().map(|(n, q)| (*n, q.role.name.clone(), q.role.lone.is_none().then(|| q.url.origin().ascii_serialization()))).collect();
        if self.kids.len() > 1 { for q in self.kids.values() { let _ = q.to.send(Cmd::Perch(Some(q.role.perch(&q.url)))); } }
    }

    fn nest(&mut self, n: Id, x: Nest) {
        match x {
            Nest::Open { req, html, lone, name, sandbox, size } => {
                let old = self.kids.remove(&n);
                let deep = self.role.as_ref().map_or(0, |r| r.above.len());
                if old.is_none() && self.kids.len() >= MOST || deep >= DEEP { return }
                let mut above = vec![self.url.clone()];
                above.extend(self.role.iter().flat_map(|r| r.above.iter().cloned()));
                let mine = html.is_some();
                let mut role = Role::new(above, name, lone, sandbox.as_deref(), n, self.kin.clone());
                // Kaynağı olmayan sayfanın içine yazdığı da onunla aynı yerdedir
                if let Some(l) = self.role.as_ref().and_then(|r| r.lone.clone()).filter(|_| mine) { role.lone = Some(l) }
                let (role, me) = (Arc::new(role), self.me.clone());
                let to = page::launch(self.ctx.clone(), self.dark, move |e| if let Some(m) = me.upgrade() { hold(&m).from(n, e) }, Some(role.clone()));
                let _ = to.send(Cmd::Size(size.0, size.1, self.k));
                if !self.shown { let _ = to.send(Cmd::Show(false)); }
                let mut url = self.url.clone();
                if let Some(h) = html {
                    let head = [("content-type".to_string(), "text/html; charset=utf-8".to_string())].into();
                    let _ = to.send(Cmd::Take(Resp { url: url.clone(), status: 200, head, body: h.into_bytes(), file: None }, true, 0));
                } else if let Some(r) = req {
                    url = r.url.clone();
                    let _ = to.send(Cmd::Go(r));
                }
                let seq = old.map_or(0, |o| o.seq + 1);
                self.kids.insert(n, Kid { to, pane: Arc::default(), role, url, size, seq, full: false });
                self.names.retain(|_, v| v.0 != n);
                self.meet();
                self.emit();
            }
            Nest::Shut => if self.kids.remove(&n).is_some() { self.meet(); self.names.retain(|_, v| v.0 != n); self.emit() },
            Nest::Size(w, h) => { let k = self.k; if let Some(q) = self.kids.get_mut(&n).filter(|q| q.size != (w, h)) { q.size = (w, h); let _ = q.to.send(Cmd::Size(w, h, k)); } }
            Nest::Input(c) => {
                let Some(q) = self.kids.get(&n).filter(|_| self.felt.elapsed() < Duration::from_secs(3)) else { return };
                let at = hold(&q.pane).at;
                let _ = q.to.send(match *c {
                    Cmd::Mouse(mut m) => { (m.x, m.y) = (m.x + at.0, m.y + at.1); Cmd::Mouse(m) }
                    c @ (Cmd::Press(_) | Cmd::Key(_) | Cmd::Text(_)) => c,
                    _ => return,
                });
            }
            Nest::Say { to, body } => if let Some(q) = self.kids.get(&n) {
                let lone = q.role.lone.is_some();
                let from = if self.role.as_ref().is_some_and(|r| r.lone.is_some()) { "null".into() } else { self.url.origin().ascii_serialization() };
                if to == "*" || !lone && origin(&to, &self.url) == Some(q.url.origin().ascii_serialization()) { let _ = q.to.send(Cmd::Above(from, body)); }
            },
        }
    }

    /// İçteki sayfadan gelen
    fn from(&mut self, n: Id, e: Ev) {
        let key: Arc<str> = format!("{FRAME}{n}").into();
        let Some(q) = self.kids.get_mut(&n) else { return };
        match e {
            Ev::Scene(s) => {
                let mut p = hold(&q.pane);
                let same = p.scene.as_ref().is_some_and(|o| (o.w, o.h, o.live) == (s.w, s.h, s.live) && o.list.areas == s.list.areas);
                p.scene = Some(s);
                drop(p);
                if same { (self.out)(Ev::Film(key)) } else { self.emit() }
            }
            Ev::Film(_) => (self.out)(Ev::Film(key)),
            Ev::Commit { url, .. } => {
                q.url = url;
                q.seq += 1;
                *hold(&q.pane) = Pane::default();
                self.names.retain(|_, v| v.0 != n);
                self.meet();
                self.emit()
            }
            Ev::Moved(u, _) => q.url = u,
            Ev::Scroll(y) => {
                let y = { let mut p = hold(&q.pane); let most = p.scene.as_ref().map_or(0.0, |s| (s.h - q.size.1).max(0.0)); p.at.1 = (y - 8.0).clamp(0.0, most); p.at.1 };
                q.seq += 1;
                let _ = q.to.send(Cmd::View(y));
                self.emit()
            }
            Ev::Open(r, true) => if q.role.popups { (self.out)(Ev::Open(r, true)) },
            Ev::Open(r, false) => drop(q.to.send(Cmd::Go(r))),
            Ev::Error(u, _) => drop(q.to.send(Cmd::Own(u, note("Bu bölüm açılamadı.", None)))),
            Ev::File { name, req, .. } => drop(q.to.send(Cmd::Own(req.url.clone(), note(&name, Some(&req.url))))),
            Ev::Crash => { *hold(&q.pane) = Pane::default(); self.emit() }
            Ev::Menu { node, at, opts } => {
                let o = hold(&q.pane).at;
                let node = self.name(n, node);
                if let Some(a) = self.last.as_ref().and_then(|s| s.list.areas.iter().find(|a| a.node == n)) { (self.out)(Ev::Menu { node, at: R::new(at.x + a.r.x - o.0, at.y + a.r.y - o.1, at.w, at.h), opts }) }
            }
            Ev::Pick { node, accept, multi } => { let node = self.name(n, node); (self.out)(Ev::Pick { node, accept, multi }) }
            Ev::Full(b) => { q.full = b; let _ = self.back.send(Cmd::Nest(n, Down::Full(b))); }
            Ev::Up(Up::Load) => { let h = hold(&q.pane).scene.as_ref().map_or(0.0, |s| s.h); let _ = self.back.send(Cmd::Nest(n, Down::Load(h))); }
            Ev::Up(Up::Say { from, to, body, top }) => {
                if top && self.role.is_some() { return (self.out)(Ev::Up(Up::Say { from, to, body, top })) }
                let lone = self.role.as_ref().is_some_and(|r| r.lone.is_some());
                if to == "*" || !lone && origin(&to, &q.url) == Some(self.url.origin().ascii_serialization()) { let _ = self.back.send(Cmd::Nest(n, Down::Say { from, body })); }
            }
            // Kardeşler: iletiyi dıştaki sayfa görmez, gönderenin adresini kendisi değil biz yazarız
            Ev::Up(Up::Beside { from, to, body, who }) => {
                let own = q.url.clone();
                let Some(w) = self.kids.get(&who).filter(|_| who != n) else { return };
                if to == "*" || w.role.lone.is_none() && origin(&to, &own).filter(|_| to != "/" || from != "null") == Some(w.url.origin().ascii_serialization()) { let _ = w.to.send(Cmd::Beside(n, from, body)); }
            }
            // Yalnız aynı sitenin çerçeveleri birbirini açabilir; başkasının istediği yeni sekmedir
            Ev::Up(Up::Aim(r, name)) => {
                if self.role.as_ref().is_none_or(|r| r.lone.is_none()) && q.url.origin() == self.url.origin() { let _ = self.back.send(Cmd::Nest(n, Down::Aim(r, name))); }
                else if q.role.popups { (self.out)(Ev::Open(r, true)) }
            }
            Ev::Up(Up::Go(r, top)) => {
                if !q.role.top { return }
                match (&self.role, top) { (None, _) => (self.out)(Ev::Open(r, false)), (_, true) => (self.out)(Ev::Up(Up::Go(r, true))), _ => drop(self.back.send(Cmd::Go(r))) }
            }
            e @ (Ev::Cursor(_) | Ev::Context | Ev::Mine(_) | Ev::Turn(..) | Ev::Copy(_) | Ev::Keep { .. } | Ev::Say(_) | Ev::Spare(..) | Ev::Ext(..)) => (self.out)(e),
            // Başlık, simge, geçmiş ve motor önerisi yalnızca en dıştaki sayfanındır
            _ => {}
        }
    }

    /// İçteki öğeye dıştaki sayfada bir numara verir
    fn name(&mut self, n: Id, i: Id) -> Id {
        if let Some(v) = self.names.iter().find(|v| *v.1 == (n, i)) { return *v.0 }
        self.next += 1;
        self.names.insert(self.next, (n, i));
        self.next
    }

    /// Sayfanın görüntüsünü, içindekilerin yerleri ve kayan alanlarıyla pencereye verir
    fn emit(&mut self) {
        let Some(s) = self.last.clone() else { return };
        let (mut list, mut live, mut more) = ((*s.list).clone(), s.live, vec![]);
        let mut panes = Panes::new();
        for a in &mut list.areas {
            let Some(q) = self.kids.get(&a.node) else { continue };
            let (pane, n, seq) = (q.pane.clone(), a.node, q.seq);
            panes.insert(format!("{FRAME}{n}").into(), pane.clone());
            let (scene, at) = { let p = hold(&pane); (p.scene.clone(), p.at) };
            let Some(c) = scene else { continue };
            live |= c.live;
            *a = Arc::new(Area { at, seq, max: ((c.w - a.r.w).max(0.0), (c.h - a.r.h).max(0.0)), ..(**a).clone() });
            let mut ids = HashMap::new();
            for b in &c.list.areas {
                let v = self.name(n, b.node);
                ids.insert(b.node, v);
                let (dx, dy) = (a.r.x - if b.fixed { 0.0 } else { at.0 }, a.r.y - if b.fixed { 0.0 } else { at.1 });
                let go = |r: &R| R::new(r.x + dx, r.y + dy, r.w, r.h);
                more.push(Arc::new(Area { node: v, r: go(&b.r), vis: go(&b.vis).and(&a.vis), fixed: a.fixed, ..(**b).clone() }));
            }
            hold(&pane).ids = ids;
        }
        // Sıraları değişmez: yapışkan öğeler kendi alanlarını sırasıyla gösterir
        list.areas.extend(more);
        let mut pics = s.pics.clone();
        pics.frames = panes;
        (self.out)(Ev::Scene(Arc::new(Scene { list: list.into(), pics, links: s.links.clone(), faces: s.faces.clone(), live, raw: true, ..*s })))
    }

    fn relay(&mut self, c: &Cmd) -> bool {
        match c {
            Cmd::Mouse(_) | Cmd::Press(_) | Cmd::Click { .. } | Cmd::Key(_) | Cmd::Text(_) => self.felt = Instant::now(),
            Cmd::Size(_, _, k) => if *k != self.k { self.k = *k; for q in self.kids.values() { let _ = q.to.send(Cmd::Size(q.size.0, q.size.1, *k)); } },
            Cmd::Dark(d) => { self.dark = *d; for q in self.kids.values() { let _ = q.to.send(Cmd::Dark(*d)); } }
            Cmd::Show(b) => {
                self.shown = *b;
                if !*b { self.last = None }
                for q in self.kids.values() { if !*b { hold(&q.pane).scene = None } let _ = q.to.send(Cmd::Show(*b)); }
            }
            Cmd::Drawn => for q in self.kids.values() { let _ = q.to.send(Cmd::Drawn); },
            Cmd::Ext(..) | Cmd::Visit(_, _, true) | Cmd::Paint(_, _, true) => for q in self.kids.values() { let _ = q.to.send(match c { Cmd::Ext(i, t) => Cmd::Ext(i.clone(), t.clone()), Cmd::Visit(g, t, _) => Cmd::Visit(g.clone(), t.clone(), true), Cmd::Paint(t, on, _) => Cmd::Paint(t.clone(), *on, true), _ => return false }); },
            Cmd::Stop => for q in self.kids.values() { let _ = q.to.send(Cmd::Stop); },
            Cmd::Full(b) => for q in self.kids.values_mut().filter(|q| q.full) { q.full = *b; let _ = q.to.send(Cmd::Full(*b)); },
            Cmd::Roll(n, x, y) => {
                if let Some(q) = self.kids.get(n) {
                    hold(&q.pane).at = (*x, *y);
                    let _ = q.to.send(Cmd::View(*y));
                    // İçindeki alanlar da onunla birlikte yer değiştirir
                    if self.names.values().any(|v| v.0 == *n) { self.emit() }
                    return true;
                }
                if let Some((q, i)) = self.names.get(n).and_then(|v| Some((self.kids.get(&v.0)?, v.1))) { let _ = q.to.send(Cmd::Roll(i, *x, *y)); return true }
            }
            Cmd::Files(n, l) => if let Some((q, i)) = self.names.get(n).and_then(|v| Some((self.kids.get(&v.0)?, v.1))) { let _ = q.to.send(Cmd::Files(i, l.clone())); return true },
            Cmd::Choose(n, v) => if let Some((q, i)) = self.names.get(n).and_then(|v| Some((self.kids.get(&v.0)?, v.1))) { let _ = q.to.send(Cmd::Choose(i, v.clone())); return true },
            _ => {}
        }
        false
    }
}

/// `postMessage`ın ikinci değeri: "/" kendi kaynağıdır
fn origin(t: &str, own: &Url) -> Option<String> {
    if t == "/" { return Some(own.origin().ascii_serialization()) }
    Url::parse(t).ok().map(|u| u.origin().ascii_serialization())
}
/// Açılamayan bölümün yerindeki yazı
pub fn note(t: &str, link: Option<&Url>) -> String {
    let l = link.map_or(String::new(), |u| format!(" <a href=\"{}\" target=_blank>Yeni sekmede aç</a>", html_escape(u.as_str())));
    format!("<body style=\"margin:0;background:#f3f3f6;color:#444;font:14px sans-serif;display:flex;align-items:center;justify-content:center;min-height:100vh\"><p style=\"margin:8px;text-align:center\">{}{l}</p>", html_escape(t))
}
/// İçteki sayfanın ilk isteği; bölümü ağ, yönlendirmelerin her adımında adrese göre uygular
pub fn within(role: &Role) -> Within { Within { frame: true, part: role.part(None) } }
