// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Bir sekme: motorun işçisi, gezinme geçmişi, son sahne ve dokunuşların sayfadaki karşılığı.
//! Ekranı ve kaydırmayı Swift yönetir; buradaki ölçüler css pikselidir (iOS'ta "point" ile aynı).
use crate::{
    dom::Id,
    net::{Kind, Net, Req},
    page::{self, html_escape, Act, Cmd, Ctx, Ev, Key, Mouse, Press, Scene},
    paint::{Canvas, R},
    siteler,
    text::{Fonts, Shaper},
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex, OnceLock},
};
use url::Url;

/// Bütün sekmelerin ortak ağı, yazı tipleri ve iş parçacıkları
struct Core { open: Arc<Ctx>, quiet: Arc<Ctx>, _rt: tokio::runtime::Runtime }

fn core() -> &'static Core {
    static C: OnceLock<Core> = OnceLock::new();
    C.get_or_init(|| {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("iş parçacığı");
        let (net, fonts) = (Net::new("cloudflare"), Fonts::load());
        let ctx = |net| Arc::new(Ctx { net, fonts: fonts.clone(), rt: rt.handle().clone(), js: AtomicBool::new(true), shelf: Default::default(), kutu: false });
        Core { quiet: ctx(net.quiet("cloudflare")), open: ctx(net), _rt: rt }
    })
}
/// Reklam engelleyici bütün sekmeler için açılır ya da kapanır
pub fn blocker(on: bool) {
    core().open.net.adblock.store(on, Relaxed);
    core().quiet.net.adblock.store(on, Relaxed);
}
/// Gizli sekmelerin (`all` ise hepsinin) çerezleri ve site verileri silinir
pub fn forget(all: bool) {
    for c in [Some(&core().quiet), Some(&core().open).filter(|_| all)].into_iter().flatten() {
        c.net.forget();
        if let Ok(mut s) = c.shelf.lock() { s.clear() }
    }
}
/// Bu adres kendi motorumuzun henüz kaldıramadığı bilinen sitelerden mi?
pub fn heavy(u: &str) -> bool { Url::parse(u).is_ok_and(|u| siteler::heavy(&u)) }
/// Motor seçiminin hatırlandığı ad
pub fn key(u: &str) -> String { Url::parse(u).map_or(String::new(), |u| siteler::key(&u)) }

struct Past { url: String, y: f32, doc: u64 }
enum Nav { New, Same, To(usize) }
struct Roll { at: [f32; 2], seq: u32 }

pub struct Sekme {
    w: page::Worker,
    inbox: Arc<Mutex<Vec<Ev>>>,
    sh: Shaper,
    cv: Canvas,
    scene: Option<Arc<Scene>>,
    rolls: HashMap<Id, Roll>,
    hist: Vec<Past>,
    pos: usize,
    docs: u64,
    nav: Nav,
    /// Geri dönülen sayfada kalınan yer; sayfa o kadar uzayınca kaydırılır
    back_to: Option<f32>,
    /// Aynısı, ama sayfa daha açılmadı: önceki sayfanın geç gelen sahnesi bunu harcamasın
    next: Option<f32>,
    size: (f32, f32),
    y: f32,
    seen: f32,
    load: f32,
    posted: bool,
}

impl Sekme {
    /// `wake`: yeni ileti geldi; motorun iş parçacığından çağrılır
    pub fn new(quiet: bool, wake: impl Fn() + Send + Clone + 'static) -> Self {
        let ctx = if quiet { &core().quiet } else { &core().open };
        let inbox: Arc<Mutex<Vec<Ev>>> = Arc::default();
        let put = inbox.clone();
        let w = page::start(ctx.clone(), true, move |e| {
            let Ok(mut l) = put.lock() else { return };
            // Çizilmemiş eski sahnenin yerine yenisi geçer
            if matches!(e, Ev::Scene(_)) { l.retain(|o| !matches!(o, Ev::Scene(_))) }
            let first = l.is_empty();
            l.push(e);
            drop(l);
            if first { wake() }
        });
        Self { w, inbox, sh: Shaper::new(ctx.fonts.clone()), cv: Canvas::new(1, 1), scene: None, rolls: HashMap::new(), hist: vec![], pos: 0, docs: 0, nav: Nav::New, back_to: None, next: None, size: (0.0, 0.0), y: 0.0, seen: 0.0, load: 1.0, posted: false }
    }
    fn send(&self, c: Cmd) { let _ = self.w.send(c); }

    // ---- gezinme ----

    pub fn go(&mut self, u: &str) -> bool {
        let Ok(u) = Url::parse(u) else { return false };
        if !matches!(u.scheme(), "http" | "https") { return false }
        (self.load, self.posted, self.next) = (0.05, false, None);
        self.send(Cmd::Go(Req::new(u, Kind::Page, None)));
        true
    }
    pub fn reload(&mut self) {
        let Some(u) = self.hist.get(self.pos).map(|h| h.url.clone()) else { return };
        self.nav = Nav::Same;
        self.go(&u);
        self.next = Some(self.y);
    }
    /// Boş kalan sayfanın yerine nedenini yazar
    pub fn explain(&mut self, why: &str) {
        let Some(u) = self.hist.get(self.pos).and_then(|h| Url::parse(&h.url).ok()) else { return };
        self.nav = Nav::Same;
        let h = failed(u.as_str(), why);
        self.send(Cmd::Own(u, h));
    }
    pub fn stop(&self) { self.send(Cmd::Stop) }
    pub fn can(&self, d: i32) -> bool { self.pos.checked_add_signed(d as isize).is_some_and(|p| p < self.hist.len()) }
    pub fn hop(&mut self, d: i32) {
        let Some(p) = self.pos.checked_add_signed(d as isize).filter(|p| *p < self.hist.len() && d != 0) else { return };
        self.hist[self.pos].y = self.y;
        let (u, doc) = (self.hist[p].url.clone(), self.hist[p].doc);
        if doc == self.hist[self.pos].doc {
            // Aynı belge: yeniden yüklenmez, sayfaya haber verilir
            self.pos = p;
            if let Ok(u) = Url::parse(&u) { self.send(Cmd::Pop(u)) }
            return;
        }
        self.nav = Nav::To(p);
        self.go(&u);
        self.next = Some(self.hist[p].y);
    }
    /// Sayfa açıldı: geçmişe yeni kayıt, ya da var olanın yerine
    fn commit(&mut self, url: String, swap: bool) {
        self.docs += 1;
        if let Some(h) = self.hist.get_mut(self.pos).filter(|_| matches!(self.nav, Nav::New)) { h.y = self.y }
        let new = Past { url, y: 0.0, doc: self.docs };
        match std::mem::replace(&mut self.nav, Nav::New) {
            Nav::To(p) if p < self.hist.len() => { self.pos = p; self.hist[p] = new }
            Nav::Same if !self.hist.is_empty() => self.hist[self.pos] = new,
            _ if !self.hist.is_empty() && (swap || self.hist[self.pos].url == new.url) => self.hist[self.pos] = new,
            _ => self.push(new),
        }
        (self.scene, self.y, self.seen, self.back_to) = (None, 0.0, 0.0, self.next.take());
        self.rolls.clear();
    }
    fn push(&mut self, p: Past) {
        if !self.hist.is_empty() { self.hist.truncate(self.pos + 1) }
        self.hist.push(p);
        if self.hist.len() > 100 { self.hist.remove(0); }
        self.pos = self.hist.len() - 1;
    }

    // ---- görünüm ----

    pub fn resize(&mut self, w: f32, h: f32, k: f32) {
        if w < 1.0 || h < 1.0 { return }
        self.size = (w, h);
        self.send(Cmd::Size(w, h, k));
    }
    pub fn show(&self, on: bool) { self.send(Cmd::Show(on)) }
    /// Swift kaydırdı
    pub fn scroll(&mut self, y: f32) {
        self.y = y.max(0.0);
        let live = self.scene.as_ref().is_some_and(|s| s.live & 8 != 0);
        if (self.y - self.seen).abs() > if live { 6.0 } else { self.size.1 * 0.4 } { self.seen = self.y; self.send(Cmd::View(self.y)) }
    }
    /// Görünen bölümü çizer. Pikseller 0x00RRGGBB; bir sonraki çağrıya kadar geçerlidir
    pub fn draw(&mut self, w: usize, h: usize, x: f32, y: f32, k: f32) -> &[u32] {
        self.cv.resize(w, h);
        let all = R::new(0.0, 0.0, w as f32, h as f32);
        let Some(s) = self.scene.clone() else {
            self.cv.rect(all, crate::css::Rgba(14, 11, 18, 255), [0.0; 4]);
            return &self.cv.px;
        };
        self.cv.rect(all, s.back, [0.0; 4]);
        self.cv.rolls = self.rolls.iter().map(|(n, r)| (*n, (r.at[0], r.at[1]))).collect();
        self.cv.draw(&s.list.items, &mut self.sh, &s.pics, k, (-x * k).round(), (-y * k).round());
        self.cv.draw(&s.list.fixed, &mut self.sh, &s.pics, k, 0.0, 0.0);
        &self.cv.px
    }
    /// Son sahne ekranda: betik bir sonraki kareyi hazırlayabilir
    pub fn drawn(&self) { self.send(Cmd::Drawn) }

    // ---- dokunuş ve klavye; `x`,`y` ekrandaki yer, `sx` yatay kaydırma ----

    fn hit(&self, x: f32, y: f32, sx: f32) -> Option<Id> {
        let s = self.scene.as_ref()?;
        let find = |fx: bool, (px, py): (f32, f32)| s.list.hits.iter().rev().find(|h| h.2 == fx && h.0.has(px, py - s.list.stuck(h.3, if fx { 0.0 } else { self.y }, self.size.1))).map(|h| h.1);
        find(true, (x, y)).or_else(|| find(false, (x + sx, y + self.y))).filter(|n| !s.list.veils.contains(n))
    }
    pub fn tap(&self, x: f32, y: f32, sx: f32) {
        let Some(s) = &self.scene else { return };
        let node = self.hit(x, y, sx);
        if node.is_some() || s.live & 1 != 0 || s.focus.is_some() { self.send(Cmd::Click { node, x: x + sx, y: y + self.y, new: false }) }
    }
    pub fn link(&self, x: f32, y: f32, sx: f32) -> Option<String> {
        let n = self.hit(x, y, sx)?;
        self.scene.as_ref()?.links.get(&n).filter(|u| u.starts_with("http")).cloned()
    }
    /// Sürükleme ve çizim yapan sayfalar parmağın ham hareketini ister. `kind`: 0 bastı, 1 oynadı, 2 kalktı, 3 iptal
    pub fn finger(&self, kind: u8, n: u32, x: f32, y: f32, sx: f32) {
        let kind = match kind { 0 => Act::Down, 1 => Act::Move, 2 => Act::Up, _ => Act::Leave };
        self.send(Cmd::Mouse(Mouse { kind, x: x + sx, y: y + self.y, button: 0, held: matches!(kind, Act::Down | Act::Move) as u8, mods: 0, by: (0.0, 0.0), finger: n.max(1) }));
    }
    fn raw(&self) -> bool { self.scene.as_ref().is_some_and(|s| s.raw) }
    pub fn text(&self, t: &str) {
        if t.is_empty() { return }
        if self.raw() { self.press(t, None, Some(t)) } else { self.send(Cmd::Text(t.into())) }
    }
    /// 0 sil, 1 gir, 2 kapat
    pub fn key(&self, k: u8) {
        let (k, name) = match k { 0 => (Key::Back, "Backspace"), 1 => (Key::Enter, "Enter"), _ => (Key::Esc, "Escape") };
        if self.raw() { self.press(name, Some(k), None) } else { self.send(Cmd::Key(k)) }
    }
    fn press(&self, name: &str, edit: Option<Key>, text: Option<&str>) {
        let num = match edit { Some(Key::Back) => 8, Some(Key::Enter) => 13, Some(Key::Esc) => 27, _ => 0 };
        let code = if edit.is_some() { name } else { "" };
        for down in [true, false] {
            let (edit, text) = if down { (edit, text.map(String::from)) } else { (None, None) };
            self.send(Cmd::Press(Press { down, name: name.into(), code: code.into(), num, edit, text, ..Default::default() }));
        }
    }
    pub fn choose(&self, node: usize, v: &str) { self.send(Cmd::Choose(node, v.into())) }

    /// Noktanın altında, parmağın gittiği yönde kayabilen en içteki alan
    pub fn area(&self, x: f32, y: f32, sx: f32, (dx, dy): (f32, f32)) -> Option<Id> {
        let s = self.scene.as_ref()?;
        s.list.areas.iter().rev().filter(|a| if a.fixed { a.vis.has(x, y) } else { a.vis.has(x + sx, y + self.y) }).find(|a| {
            let Some(r) = self.rolls.get(&a.node) else { return false };
            let can = |on: bool, i: usize, d: f32, max: f32| on && max > 0.0 && (d < 0.0 && r.at[i] < max - 0.5 || d > 0.0 && r.at[i] > 0.5);
            if dx.abs() > dy.abs() { can(a.user.0, 0, dx, a.max.0) } else { can(a.user.1, 1, dy, a.max.1) }
        }).map(|a| a.node)
    }
    pub fn roll(&mut self, n: Id, dx: f32, dy: f32) {
        let Some(a) = self.scene.as_ref().and_then(|s| s.list.areas.iter().find(|a| a.node == n)) else { return };
        let Some(r) = self.rolls.get_mut(&n) else { return };
        r.at = [(r.at[0] - if a.user.0 { dx } else { 0.0 }).clamp(0.0, a.max.0), (r.at[1] - if a.user.1 { dy } else { 0.0 }).clamp(0.0, a.max.1)];
        let at = r.at;
        self.send(Cmd::Roll(n, at[0], at[1]));
    }

    // ---- motorun iletileri ----

    /// Bekleyen iletileri işler; Swift'in yapacağı işler listesi döner
    pub fn events(&mut self) -> Value {
        let l = self.inbox.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
        Value::Array(l.into_iter().filter_map(|e| self.event(e)).collect())
    }
    fn event(&mut self, e: Ev) -> Option<Value> {
        Some(match e {
            Ev::Commit { url, own, swap } => {
                // Hata sayfası, açılamayan adresin yerindedir
                self.commit(url.to_string(), swap);
                json!({ "t": "acildi", "u": url.as_str(), "bizim": own })
            }
            Ev::Moved(u, new) => {
                let doc = self.hist.get(self.pos)?.doc;
                self.hist[self.pos].y = self.y;
                if new && self.hist[self.pos].url != u.as_str() { let y = self.y; self.push(Past { url: u.to_string(), y, doc }) } else { self.hist[self.pos].url = u.to_string() }
                json!({ "t": "adres", "u": u.as_str() })
            }
            Ev::Title(n) => json!({ "t": "baslik", "s": n }),
            Ev::Progress(p) => { self.load = p; json!({ "t": "yuzde", "n": p }) }
            Ev::Scene(s) => {
                let max = (s.h - self.size.1).max(0.0);
                let to = self.back_to.filter(|y| *y <= max || self.load >= 1.0).map(|y| y.min(max));
                if to.is_some() { self.back_to = None }
                self.rolls.retain(|n, _| s.list.areas.iter().any(|a| a.node == *n));
                for a in &s.list.areas {
                    let new = Roll { at: [a.at.0, a.at.1], seq: a.seq };
                    // Betik kaydırdıysa yeni yer geçerli, yoksa ekrandaki yer korunur
                    match self.rolls.get_mut(&a.node) {
                        Some(r) if r.seq == a.seq => r.at = [r.at[0].min(a.max.0), r.at[1].min(a.max.1)],
                        _ => { self.rolls.insert(a.node, new); }
                    }
                }
                let v = json!({ "t": "sahne", "en": s.w, "boy": s.h, "ham": s.raw, "yazi": s.focus.is_some(), "y": to });
                self.scene = Some(s);
                v
            }
            // Bunları motorun işçisi kendisi kullanır (motor/src/cerceve.rs)
            Ev::Nest(..) | Ev::Up(_) => return None,
            Ev::Pick { .. } => json!({ "t": "soyle", "s": "Dosya yükleme KızılFire'da henüz yok; menüden \"WebKit ile aç\" diyebilirsin" }),
            Ev::Film(_) => json!({ "t": "ciz" }),
            Ev::Scroll(y) => json!({ "t": "kaydir", "y": (y - 8.0).max(0.0) }),
            Ev::Hop(d) => { self.hop(d); return None }
            Ev::Error(u, m) => {
                self.load = 1.0;
                self.send(Cmd::Own(u.clone(), failed(u.as_str(), &m)));
                json!({ "t": "hata", "u": u.as_str(), "s": m })
            }
            Ev::Crash => {
                self.load = 1.0;
                if let Some(u) = self.hist.get(self.pos).and_then(|h| Url::parse(&h.url).ok()) {
                    self.nav = Nav::Same;
                    let h = failed(u.as_str(), "Bu sayfa motorda bir hataya yol açtı ve durduruldu. Öteki sekmelerin etkilenmedi.");
                    self.send(Cmd::Own(u, h));
                }
                json!({ "t": "coktu" })
            }
            Ev::Need(why, must) => {
                // Bu ikisinde gösterilecek bir sayfa yoktur; ötekilerde sayfa eksik de olsa okunur
                let empty = why.contains("robot denetimi") || why.contains("boş kaldı");
                json!({ "t": "gerek", "s": why, "sart": must && !self.posted, "bos": empty })
            }
            Ev::File { name, req, view, .. } => { self.load = 1.0; json!({ "t": "dosya", "ad": name, "u": req.url.as_str(), "goster": view && !self.posted }) }
            Ev::Keep { name, data } => {
                let p = std::env::temp_dir().join(crate::net::clean_name(&name));
                match std::fs::write(&p, data) { Ok(()) => json!({ "t": "sakla", "yol": p.to_string_lossy() }), Err(e) => json!({ "t": "soyle", "s": format!("Dosya yazılamadı: {e}") }) }
            }
            Ev::Menu { node, opts, .. } => json!({ "t": "menu", "n": node, "l": opts }),
            Ev::Open(r, true) => json!({ "t": "yeni", "u": r.url.as_str() }),
            Ev::Open(r, false) => {
                // Ağır siteler için motoru Swift seçer; formlar burada sürer
                if r.body.is_none() { return Some(json!({ "t": "git", "u": r.url.as_str() })) }
                (self.load, self.posted) = (0.05, true);
                self.send(Cmd::Go(r));
                return None;
            }
            Ev::Own(u, _) => {
                let to = u.query_pairs().find(|q| q.0 == "u").map(|q| q.1.into_owned()).unwrap_or_default();
                match u.path() { "git" => json!({ "t": "git", "u": to }), "webkit" => json!({ "t": "webkit", "u": to }), _ => return None }
            }
            Ev::Say(t) => json!({ "t": "soyle", "s": t }),
            Ev::Copy(t) => json!({ "t": "kopya", "s": t }),
            Ev::Full(on) => { if on { self.send(Cmd::Full(false)) } return None }
            Ev::Mine(_) => json!({ "t": "parmak" }),
            // Bunlar yalnızca ayrı süreçteki sayfalardan gelir; iOS'ta yoktur
            Ev::Load(..) | Ev::Pic(..) | Ev::Bare => return None,
            Ev::Icon(_) | Ev::Cursor(_) | Ev::Context | Ev::Turn(..) | Ev::Spare(..) => return None,
        })
    }
}

fn failed(url: &str, msg: &str) -> String {
    let u: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
    format!("<!doctype html><html lang=\"tr\"><title>Sayfa açılamadı</title><style>body{{margin:0;padding:72px 24px;background:#0e0b12;color:#f0eaf5;font:17px/1.5 system-ui,sans-serif}}h1{{font-size:26px;margin:0 0 12px}}p{{color:#a294b3;overflow-wrap:anywhere}}a{{display:block;text-align:center;margin-top:14px;padding:13px;border-radius:12px;background:#ff3355;color:#fff;text-decoration:none}}a.i{{background:#231b2d}}</style><body><h1>Sayfa açılamadı</h1><p>{}</p><p>{}</p><a href=\"kizil:git?u={u}\">Yeniden dene</a><a class=\"i\" href=\"kizil:webkit?u={u}\">WebKit ile aç</a>", html_escape(msg), html_escape(url))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, sync::mpsc, time::{Duration, Instant}};

    /// Küçük bir site: her bağlantıya, yoluna göre bir sayfa verir
    fn site() -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for s in l.incoming().flatten() {
            let mut s = s;
            let mut b = [0; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let r = String::from_utf8_lossy(&b[..n]).into_owned();
            let body = if r.starts_with("GET /iki") { "<title>iki</title><body><p>ikinci" } else if r.starts_with("GET /odak") { "<title>odak</title><style>*{margin:0;padding:0}button,input{display:block;width:200px;height:40px}</style><button id=b>Ara</button><input id=k><script>b.onclick=()=>{k.focus();location.href=location.href='#ara'};k.oninput=()=>document.title='yazdı:'+k.value</script>" } else { "<title>bir</title><style>body{margin:0}a{display:block;height:50px}input{display:block;margin:0;width:200px;height:40px}#u{height:3000px}</style><a href=/iki>git</a><input id=k><p id=o></p><div id=u></div><script>k.oninput=()=>document.title='yazdı:'+k.value</script>" };
            let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        });
        at
    }
    fn until(s: &mut Sekme, rx: &mpsc::Receiver<()>, mut f: impl FnMut(&Value) -> bool) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(20) {
            for e in s.events().as_array().unwrap() { if f(e) { return } }
            let _ = rx.recv_timeout(Duration::from_millis(200));
        }
        panic!("beklenen ileti gelmedi");
    }

    #[test]
    fn browse() {
        let at = site();
        let (tx, rx) = mpsc::channel();
        let mut s = Sekme::new(false, move || drop(tx.send(())));
        s.resize(390.0, 700.0, 2.0);
        assert!(!s.go("javascript:1"));
        assert!(s.go(&format!("{at}/")));
        until(&mut s, &rx, |e| e["t"] == "sahne" && e["boy"].as_f64().unwrap() > 3000.0);
        assert_eq!(s.draw(780, 1400, 0.0, 0.0, 2.0).len(), 780 * 1400);
        assert!(!s.can(-1) && !s.can(1));

        // Yazı alanına dokununca klavye istenir, yazılan sayfaya gider
        s.tap(50.0, 70.0, 0.0);
        until(&mut s, &rx, |e| e["t"] == "sahne" && e["yazi"] == true);
        s.text("ığ");
        until(&mut s, &rx, |e| e["t"] == "baslik" && e["s"] == "yazdı:ığ");

        // Bağlantı: motoru Swift seçer, sonra sayfa açılır; geri dönünce kalınan yere gelinir
        assert_eq!(s.link(20.0, 20.0, 0.0), Some(format!("{at}/iki")));
        s.scroll(30.0);
        s.tap(20.0, 5.0, 0.0);
        let mut to = String::new();
        until(&mut s, &rx, |e| { if e["t"] == "git" { to = e["u"].as_str().unwrap().into() } e["t"] == "git" });
        s.go(&to);
        until(&mut s, &rx, |e| e["t"] == "baslik" && e["s"] == "iki");
        assert!(s.can(-1));
        s.hop(-1);
        until(&mut s, &rx, |e| e["t"] == "sahne" && e["y"] == 30.0);
        assert!(!s.can(-1) && s.can(1));

        // Düğmenin betiği kutuyu odağa alır: klavye açık kalır, aynı `#` adresi sayfayı yeniden açmaz
        s.go(&format!("{at}/odak"));
        until(&mut s, &rx, |e| e["t"] == "baslik" && e["s"] == "odak");
        until(&mut s, &rx, |e| e["t"] == "sahne");
        s.tap(50.0, 20.0, 0.0);
        until(&mut s, &rx, |e| { assert_ne!(e["t"], "git"); e["t"] == "sahne" && e["yazi"] == true });
        std::thread::sleep(Duration::from_millis(300));
        s.text("ş");
        until(&mut s, &rx, |e| { assert_ne!(e["t"], "git"); e["t"] == "baslik" && e["s"] == "yazdı:ş" });
    }

    #[test]
    fn engines() {
        assert!(heavy("https://www.youtube.com/") && !heavy("https://tr.wikipedia.org/"));
        assert_eq!(key("https://www.bbc.com/turkce"), "bbc.com");
    }

    /// Geliştirme: gerçek bir siteyi telefon boyunda açar. ADRES=https://ornek.com cargo test --features cek bak -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bak() {
        let (tx, rx) = mpsc::channel();
        let mut s = Sekme::new(false, move || drop(tx.send(())));
        s.resize(390.0, 740.0, 2.0);
        s.go(&std::env::var("ADRES").unwrap());
        let t = Instant::now();
        let mut n = 0;
        // DOKUN="5:195,300 8:yaz=ankara 9:tus=1": saniyesi gelince dokunur, yazar
        let mut todo: Vec<(f32, String)> = std::env::var("DOKUN").unwrap_or_default().split(' ').filter_map(|x| x.split_once(':').map(|(a, b)| (a.parse().unwrap(), b.replace('+', " ")))).collect();
        let (mut y, mut snap) = (0.0, Instant::now());
        while t.elapsed() < Duration::from_secs(std::env::var("SURE").ok().and_then(|s| s.parse().ok()).unwrap_or(30)) {
            while todo.first().is_some_and(|x| t.elapsed().as_secs_f32() > x.0) {
                let x = todo.remove(0).1;
                eprintln!("{:.1} DOKUN {x}", t.elapsed().as_secs_f32());
                if let Some(x) = x.strip_prefix("yaz=") { s.text(x) } else if let Some(x) = x.strip_prefix("js=") { s.send(Cmd::Text(format!("\u{1}{}", std::fs::read_to_string(x).unwrap()))) } else if let Some(x) = x.strip_prefix("tus=") { s.key(x.parse().unwrap()) } else if let Some(x) = x.strip_prefix("kay=") { y = x.parse().unwrap(); s.scroll(y) } else {
                    let (a, b) = x.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse::<f32>().unwrap())).unwrap();
                    if s.raw() { s.finger(0, 1, a, b, 0.0); s.finger(2, 1, a, b, 0.0) } else { s.tap(a, b, 0.0) }
                }
            }
            for e in s.events().as_array().unwrap() {
                if !matches!(e["t"].as_str(), Some("ciz" | "yuzde")) { eprintln!("{:.1} {e}", t.elapsed().as_secs_f32()) }
                if e["t"] == "git" { s.go(e["u"].as_str().unwrap()); }
                if e["t"] == "ciz" { s.drawn() }
                if e["t"] == "sahne" || e["t"] == "ciz" && snap.elapsed().as_secs_f32() > 1.0 {
                    (n, snap) = (n + 1, Instant::now());
                    let px: Vec<u8> = s.draw(780, 1480, 0.0, y * 2.0, 2.0).iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
                    s.drawn();
                    if n < 60 { image::RgbImage::from_raw(780, 1480, px).unwrap().save(std::env::temp_dir().join(format!("bak-{n:02}.png"))).unwrap() }
                }
            }
            let _ = rx.recv_timeout(Duration::from_millis(200));
        }
    }
}
