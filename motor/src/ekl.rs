// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Eklentilerin penceredeki yüzü: kurulu olanları tutar, `chrome.…` komutlarını yerine getirir, arka plan sayfalarını gerektiğinde
//! başlatıp boş kalınca kapatır. Kendisi hiçbir pencereye ve sayfaya dokunmaz: yapılacakları `Out` olarak söyler, `ui.rs` yapar.
//! Sayfa tarafı assets/eklenti.js'dir; oradan gelen her istek, izinlere göre burada yeniden denetlenir.
use crate::eklenti::{self, Kit, Pack, Rule};
use crate::page::Cmd;
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;

/// İşi kalmayan arka plan sayfası bu kadar bekleyip kapanır
const NAP: Duration = Duration::from_secs(45);
/// Yanıt vermeyen sayfadan vazgeçilir
const LATE: Duration = Duration::from_secs(30);
/// Eklentinin saklayabileceği en çok bilgi
const ROOM: usize = 10 << 20;
const NOBODY: &str = "Could not establish connection. Receiving end does not exist.";

/// Belgenin durduğu yer
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place { Tab(u64), /** eklentinin görünmeyen arka plan sayfası */ Back(String) }
/// Pencerenin yapacağı iş
pub enum Out {
    Send(Place, Cmd),
    /// Yeni sekme: adres, öne gelsin mi
    Open(Url, bool),
    Go(u64, Url),
    Hop(u64, i32),
    Reload(u64),
    Show(u64),
    Shut(Place),
    /// Arka plan sayfası başlasın
    Back(String, Url),
    Popup(String),
    Tell(String),
    /// Açık eklentiler ya da kuralları değişti: ağa yeni `kit()` verilsin
    Kit,
}
/// Eklentilerin görebileceği sekme; gizli sekmeler buraya hiç konmaz
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tab { pub id: u64, pub url: String, pub title: String, pub active: bool, pub loading: bool, pub pinned: bool }

struct Doc { ext: String, place: Place, url: String, kind: String, frame: u64 }
struct Say { ext: String, from: String, n: u64, left: HashSet<String>, back: bool, heard: bool, until: Instant }
struct Port { ext: String, a: String, b: Vec<String>, wait: HashSet<String>, back: bool }
struct Run { ext: String, from: String, n: u64, all: bool, plain: bool, got: Vec<Value>, until: Instant }
enum Late { Ev(Value), Say(u64, Value), Port(String, Value) }
#[derive(Default)]
struct Back { up: bool, ready: bool, last: Option<Instant>, queue: Vec<Late>, /** dinlediği olaylar; ilk açılışa kadar bilinmez */ hears: Option<HashSet<String>> }
/// Kurulu eklenti ve onun tuttukları
pub struct Item { pub pack: Arc<Pack>, pub on: bool, data: Map<String, Value>, session: Map<String, Value>, back: Back, more: Vec<(Rule, Value)>, pub badge: String, title: Option<String>, popup: Option<String>, dirty: Option<Instant> }

pub struct Hub {
    root: PathBuf,
    /// Bütün eklentilerin düğmesi; kapalı gelir
    pub on: bool,
    pub items: Vec<Item>,
    pub tabs: Vec<Tab>,
    docs: HashMap<String, Doc>,
    says: HashMap<u64, Say>,
    ports: HashMap<String, Port>,
    runs: HashMap<u64, Run>,
    /// Kullanıcının eklentiyi çalıştırdığı sekmeler (`activeTab`)
    grants: HashSet<(String, u64)>,
    out: Vec<Out>,
    no: u64,
}

fn now() -> f64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0) }
fn int(v: &Value) -> Option<u64> { v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)) }
fn text(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }

impl Item {
    fn new(pack: Pack, on: bool, root: &Path) -> Self {
        let data = std::fs::read(file(root, &pack.id)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| match v { Value::Object(m) => Some(m), _ => None }).unwrap_or_default();
        Self { pack: pack.into(), on, data, session: Map::new(), back: Back::default(), more: vec![], badge: String::new(), title: None, popup: None, dirty: None }
    }
    fn part(&mut self, k: &str) -> &mut Value { self.data.entry(k).or_insert_with(|| json!({})) }
    /// Kalıcı liste: sağ tık öğeleri, zamanlayıcılar
    fn list(&mut self, k: &str) -> &mut Vec<Value> {
        let v = self.data.entry(k).or_insert_with(|| json!([]));
        if !v.is_array() { *v = json!([]) }
        v.as_array_mut().expect("liste")
    }
    fn touch(&mut self) { self.dirty.get_or_insert_with(Instant::now); }
    /// Küçük penceresinin adresi
    pub fn popup(&self) -> Option<String> { match &self.popup { Some(p) => (!p.is_empty()).then(|| self.pack.url(p)), None => self.pack.popup().map(|p| self.pack.url(p)) } }
}
fn file(root: &Path, id: &str) -> PathBuf { root.join("veri").join(format!("{id}.json")) }
fn write(p: &Path, b: &[u8]) {
    let tmp = p.with_extension("yeni");
    let r = p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&tmp, b)).and_then(|()| std::fs::rename(&tmp, p));
    if let Err(e) = r { crate::store::log(&format!("eklenti kaydı yazılamadı: {e}")) }
}

impl Hub {
    pub fn open(root: PathBuf) -> Self {
        let v: Value = std::fs::read(root.join("liste.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let items = v["list"].as_array().into_iter().flatten().filter_map(|x| {
            let id = x["id"].as_str().filter(|i| eklenti::is_id(i))?;
            Some(Item::new(Pack::read(id, &root.join(id)).map_err(|e| crate::store::log(&format!("eklenti {id}: {e}"))).ok()?, x["on"] == true, &root))
        }).collect();
        Self { root, on: v["on"] == true, items, tabs: vec![], docs: HashMap::new(), says: HashMap::new(), ports: HashMap::new(), runs: HashMap::new(), grants: HashSet::new(), out: vec![], no: 1 }
    }
    fn save(&self) { write(&self.root.join("liste.json"), json!({ "on": self.on, "list": self.items.iter().map(|i| json!({ "id": i.pack.id, "on": i.on })).collect::<Vec<_>>() }).to_string().as_bytes()) }
    /// Ağın ve sayfaların göreceği eklentiler
    pub fn kit(&self) -> Kit {
        if !self.on { return Kit::default() }
        let l = || self.items.iter().filter(|i| i.on);
        Kit { packs: l().map(|i| i.pack.clone()).collect(), more: l().flat_map(|i| i.more.iter().map(|r| (i.pack.id.clone(), r.0.clone()))).collect() }
    }
    pub fn item(&mut self, id: &str) -> Option<&mut Item> { self.items.iter_mut().find(|i| i.pack.id == id) }
    fn live(&self, id: &str) -> bool { self.on && self.items.iter().any(|i| i.on && i.pack.id == id) }
    fn pack(&self, id: &str) -> Option<Arc<Pack>> { self.items.iter().find(|i| i.pack.id == id).map(|i| i.pack.clone()) }
    pub fn take(&mut self) -> Vec<Out> { std::mem::take(&mut self.out) }

    // ---- kurma, açma, kapama ----

    /// Paketi kurar. Yeni eklenti kapalı gelir: kullanıcı neye eriştiğini görüp kendisi açar
    pub fn install(&mut self, b: &[u8]) -> Result<String, String> {
        let p = eklenti::install(b, &self.root)?;
        let id = p.id.clone();
        match self.items.iter().position(|i| i.pack.id == id) {
            Some(k) => {
                let (old, on) = (self.items[k].pack.version().to_string(), self.items[k].on);
                self.halt(&id);
                self.flush(true);
                self.items[k] = Item::new(p, on, &self.root);
                self.items[k].back.queue.push(Late::Ev(json!({ "k": "ev", "e": "runtime.onInstalled", "a": [{ "reason": "update", "previousVersion": old }] })));
                if self.live(&id) { self.wake(&id) }
            }
            None => { self.items.push(Item::new(p, false, &self.root)); let i = self.items.last_mut().expect("eklenti"); i.data.insert("yeni".into(), true.into()); i.touch() }
        }
        self.save();
        self.out.push(Out::Kit);
        Ok(id)
    }
    pub fn remove(&mut self, id: &str) {
        self.halt(id);
        self.items.retain(|i| i.pack.id != id);
        self.save();
        if eklenti::is_id(id) { let _ = std::fs::remove_dir_all(self.root.join(id)); let _ = std::fs::remove_file(file(&self.root, id)); }
        self.out.push(Out::Kit);
    }
    /// Bütün eklentilerin düğmesi
    pub fn switch(&mut self, on: bool) {
        if self.on == on { return }
        self.on = on;
        self.save();
        self.out.push(Out::Kit);
        if on { self.begin() } else { for i in self.ids() { self.halt(&i) } }
    }
    pub fn turn(&mut self, id: &str, on: bool) {
        let Some(i) = self.item(id).filter(|i| i.on != on) else { return };
        i.on = on;
        self.save();
        self.out.push(Out::Kit);
        if !on { self.halt(id) } else if self.on { self.wake(id) }
    }
    fn ids(&self) -> Vec<String> { self.items.iter().map(|i| i.pack.id.clone()).collect() }
    /// Tarayıcı açıldı: arka plan sayfaları bir kez başlar ki neyi dinledikleri öğrenilsin
    pub fn begin(&mut self) {
        for id in self.ids() { if self.live(&id) { if let Some(i) = self.item(&id) { i.back.queue.push(Late::Ev(json!({ "k": "ev", "e": "runtime.onStartup", "a": [] }))) } self.wake(&id) } }
    }
    /// Eklentinin açık olan her şeyi kapanır
    fn halt(&mut self, id: &str) {
        let Some(i) = self.item(id) else { return };
        let up = std::mem::take(&mut i.back).up;
        (i.session, i.more, i.badge, i.title, i.popup) = Default::default();
        if up { self.out.push(Out::Shut(Place::Back(id.into()))) }
        let l: Vec<(String, Place, String)> = self.docs.iter().filter(|d| d.1.ext == id).map(|(k, d)| (k.clone(), d.place.clone(), d.kind.clone())).collect();
        for (k, place, kind) in l { self.gone(&k); if kind == "page" && matches!(place, Place::Tab(_)) { self.out.push(Out::Shut(place)) } }
        self.grants.retain(|g| g.0 != id);
    }
    fn wake(&mut self, id: &str) {
        let Some(i) = self.item(id).filter(|i| !i.back.up) else { return };
        let Some(u) = i.pack.back().and_then(|u| Url::parse(&u).ok()) else { i.back.queue.clear(); return };
        (i.back.up, i.back.ready, i.back.last) = (true, false, Some(Instant::now()));
        // Kalıcı arka plan sayfası sağ tık öğelerini her açılışta baştan kurar
        if !i.pack.naps() { i.list("menus").clear() }
        if i.data.remove("yeni").is_some() { i.back.queue.insert(0, Late::Ev(json!({ "k": "ev", "e": "runtime.onInstalled", "a": [{ "reason": "install" }] }))); i.touch() }
        self.out.push(Out::Back(id.into(), u));
    }
    /// Arka plan sayfasına; uyuyorsa ve bunu dinliyorsa uyandırır. false: arka planı bunu beklemiyor
    fn rouse(&mut self, id: &str, what: &str, l: Late) -> bool {
        let Some(i) = self.item(id).filter(|i| i.pack.has_back()) else { return false };
        if i.back.ready || i.back.hears.as_ref().is_some_and(|h| !h.contains(what)) { return false }
        i.back.queue.push(l);
        self.wake(id);
        true
    }

    // ---- belgeler ----

    fn doc(&mut self, d: &str, v: Value) {
        let Some(x) = self.docs.get(d) else { return };
        let mut v = v;
        v["d"] = d.into();
        self.out.push(Out::Send(x.place.clone(), Cmd::Ext(x.ext.clone(), v.to_string())));
    }
    fn reply(&mut self, d: &str, n: u64, r: Result<Value, String>) {
        if n == 0 { return }
        let v = match r { Ok(v) => json!({ "k": "r", "n": n, "v": v }), Err(e) => json!({ "k": "r", "n": n, "e": e }) };
        self.doc(d, v)
    }
    /// Eklentinin kendi sayfaları (içerik betikleri değil)
    fn pages(&self, id: &str, but: &str) -> Vec<String> { self.docs.iter().filter(|(k, d)| d.ext == id && d.kind != "content" && *k != but).map(|d| d.0.clone()).collect() }
    fn within(&self, id: &str, tab: u64, frame: Option<u64>, but: &str) -> Vec<String> { self.docs.iter().filter(|(k, d)| d.ext == id && d.place == Place::Tab(tab) && frame.is_none_or(|f| f == d.frame) && *k != but).map(|d| d.0.clone()).collect() }
    /// Olay: eklentinin bütün sayfalarına, gerekirse uyuyan arka planına
    fn event(&mut self, id: &str, name: &str, a: Value) {
        let v = json!({ "k": "ev", "e": name, "a": a });
        self.rouse(id, name, Late::Ev(v.clone()));
        for d in self.pages(id, "") { self.doc(&d, v.clone()) }
        if name == "store" { let l: Vec<String> = self.docs.iter().filter(|d| d.1.ext == id && d.1.kind == "content").map(|d| d.0.clone()).collect(); for d in l { self.doc(&d, v.clone()) } }
    }
    /// Belge kapandı: ondan beklenen yanıtlar ve kapıları da biter
    fn gone(&mut self, d: &str) {
        let Some(x) = self.docs.remove(d) else { return };
        self.says.retain(|_, s| s.from != d);
        let l: Vec<u64> = self.says.iter().filter(|s| s.1.left.contains(d)).map(|s| *s.0).collect();
        for m in l { if let Some(s) = self.says.get_mut(&m) { s.left.remove(d); } self.heard_out(m) }
        let l: Vec<String> = self.ports.iter().filter(|p| p.1.ext == x.ext && (p.1.a == d || p.1.b.iter().any(|b| b == d) || p.1.wait.contains(d))).map(|p| p.0.clone()).collect();
        for p in l { self.unplug(&p, d) }
        self.runs.retain(|_, r| r.from != d);
    }
    /// Sekmedeki (ya da arka plandaki) sayfa değişti veya kapandı
    pub fn left(&mut self, place: &Place) {
        let l: Vec<String> = self.docs.iter().filter(|d| d.1.place == *place).map(|d| d.0.clone()).collect();
        for d in l { self.gone(&d) }
        match place {
            Place::Tab(t) => self.grants.retain(|g| g.1 != *t),
            Place::Back(id) => if let Some(i) = self.item(id) { (i.back.up, i.back.ready) = (false, false) },
        }
    }
    /// Kimseden yanıt beklenmiyorsa soran bilgilendirilir
    fn heard_out(&mut self, m: u64) {
        if self.says.get(&m).is_some_and(|s| s.left.is_empty() && !s.back) { let s = self.says.remove(&m).expect("ileti"); self.reply(&s.from, s.n, if s.heard { Ok(Value::Null) } else { Err(NOBODY.into()) }) }
    }
    fn unplug(&mut self, p: &str, d: &str) {
        let Some(x) = self.ports.get_mut(p) else { return };
        if x.a == d {
            let x = self.ports.remove(p).expect("kapı");
            for b in x.b.iter().chain(&x.wait) { self.doc(b, json!({ "k": "dis", "p": p })) }
        } else {
            x.wait.remove(d);
            x.b.retain(|b| b != d);
            self.spare(p)
        }
    }
    /// Karşısında kimse kalmayan kapı kapanır
    fn spare(&mut self, p: &str) {
        if self.ports.get(p).is_some_and(|x| x.b.is_empty() && x.wait.is_empty() && !x.back) { let x = self.ports.remove(p).expect("kapı"); self.doc(&x.a, json!({ "k": "dis", "p": p })) }
    }

    // ---- sekmeler ----

    /// Eklentinin gördüğü sekme: adresi ve başlığı yalnızca izin varsa
    fn seen(&self, p: &Pack, t: &Tab) -> Value {
        let at = self.tabs.iter().position(|x| x.id == t.id).unwrap_or(0);
        let mut v = json!({ "id": t.id, "index": at, "windowId": 1, "active": t.active, "highlighted": t.active, "selected": t.active, "pinned": t.pinned, "incognito": false, "status": if t.loading { "loading" } else { "complete" }, "audible": false, "discarded": false, "autoDiscardable": true, "groupId": -1, "mutedInfo": { "muted": false } });
        if p.may("tabs") || self.may_enter(p, t.id, &t.url) || Url::parse(&t.url).is_ok_and(|u| eklenti::owner(&u) == Some(&p.id)) { (v["url"], v["title"]) = (t.url.clone().into(), t.title.clone().into()) }
        v
    }
    fn may_enter(&self, p: &Pack, tab: u64, url: &str) -> bool { Url::parse(url).is_ok_and(|u| p.reaches(&u) || matches!(u.scheme(), "http" | "https") && !eklenti::ours(&u) && self.grants.contains(&(p.id.clone(), tab))) }
    fn tab(&self, id: u64) -> Result<&Tab, String> { self.tabs.iter().find(|t| t.id == id).ok_or(format!("No tab with id: {id}.")) }
    /// Sekmelerin son hâli; değişenler eklentilere olay olur
    pub fn sync(&mut self, l: Vec<Tab>) {
        if self.tabs == l { return }
        let old = std::mem::replace(&mut self.tabs, l);
        if !self.on { return }
        let new = self.tabs.clone();
        for id in self.ids() {
            let Some(p) = self.pack(&id).filter(|_| self.live(&id)) else { continue };
            for t in &old { if !new.iter().any(|x| x.id == t.id) { self.event(&id, "tabs.onRemoved", json!([t.id, { "windowId": 1, "isWindowClosing": false }])) } }
            for t in &new {
                let v = self.seen(&p, t);
                let was = old.iter().find(|x| x.id == t.id);
                if was.is_none() { self.event(&id, "tabs.onCreated", json!([v])) }
                if t.active && !was.is_some_and(|w| w.active) { self.event(&id, "tabs.onActivated", json!([{ "tabId": t.id, "windowId": 1 }])) }
                let (moved, step) = (was.is_none_or(|w| w.url != t.url), was.is_none_or(|w| w.loading != t.loading));
                let mut c = Map::new();
                if step || moved && t.loading { c.insert("status".into(), v["status"].clone()); }
                if moved && v["url"].is_string() { c.insert("url".into(), v["url"].clone()); }
                if was.is_some_and(|w| w.title != t.title) && v["title"].is_string() { c.insert("title".into(), v["title"].clone()); }
                if !c.is_empty() { self.event(&id, "tabs.onUpdated", json!([t.id, c, v])) }
                if p.may("webNavigation") && t.url.starts_with("http") {
                    let d = json!([{ "tabId": t.id, "frameId": 0, "parentFrameId": -1, "url": t.url, "timeStamp": now(), "transitionType": "link", "transitionQualifiers": [] }]);
                    if moved { self.event(&id, if t.loading || was.is_none_or(|w| w.loading) { "webNavigation.onCommitted" } else { "webNavigation.onHistoryStateUpdated" }, d.clone()) }
                    if step && !t.loading { self.event(&id, "webNavigation.onDOMContentLoaded", d.clone()); self.event(&id, "webNavigation.onCompleted", d) }
                }
            }
        }
    }

    // ---- kullanıcının seçtikleri ----

    /// Eklentinin düğmesi: açılacak küçük pencere; yoksa eklentiye haber verilir
    pub fn press(&mut self, id: &str, tab: Option<u64>) -> Option<String> {
        if !self.live(id) { return None }
        if let Some(t) = tab { self.grants.insert((id.into(), t)); }
        let (p, pop) = { let i = self.item(id)?; (i.pack.clone(), i.popup()) };
        if pop.is_none() { let v = tab.and_then(|t| self.tab(t).ok().cloned()).map_or(Value::Null, |t| self.seen(&p, &t)); self.event(id, "action.onClicked", json!([v])) }
        pop
    }
    /// Sağ tık menüsüne eklenenler: (eklenti, öğe, yazısı). `on`: page, link, image…
    pub fn menu(&self, url: &str, on: &[&str]) -> Vec<(String, Value, String)> {
        let u = Url::parse(url).ok();
        let mut l = vec![];
        for i in self.items.iter().filter(|i| self.on && i.on) {
            let all: Vec<&Value> = i.data.get("menus").and_then(Value::as_array).into_iter().flatten().collect();
            for m in &all {
                if m["visible"] == false || m["enabled"] == false || m["type"] == "separator" || all.iter().any(|c| c["parentId"] == m["id"] && !c["parentId"].is_null()) { continue }
                let c: Vec<&str> = m["contexts"].as_array().map(|c| c.iter().filter_map(Value::as_str).collect()).unwrap_or(vec!["page"]);
                let at = m["documentUrlPatterns"].as_array().is_none_or(|p| p.iter().filter_map(Value::as_str).any(|p| u.as_ref().is_some_and(|u| eklenti::matches(p, u))));
                if at && c.iter().any(|c| *c == "all" || on.contains(c)) { l.push((i.pack.id.clone(), m["id"].clone(), text(&m["title"]).replace("%s", "").replace('&', ""))) }
            }
        }
        l
    }
    pub fn pick(&mut self, id: &str, item: &Value, tab: u64, mut info: Value) {
        if !self.live(id) { return }
        self.grants.insert((id.into(), tab));
        let (Some(p), Ok(t)) = (self.pack(id), self.tab(tab).cloned()) else { return };
        info["menuItemId"] = item.clone();
        info["pageUrl"] = t.url.clone().into();
        info["editable"] = false.into();
        let v = self.seen(&p, &t);
        self.event(id, "contextMenus.onClicked", json!([info, v]))
    }

    // ---- sayfadan gelen ----

    /// `url`: belgenin gerçek adresi; kutunun söylediği değil, pencerenin bildiği
    pub fn hear(&mut self, place: Place, id: &str, url: &str, t: &str) {
        let Ok(v) = serde_json::from_str::<Value>(t) else { return };
        if !self.live(id) { return }
        let (d, n, k) = (text(&v["d"]), int(&v["n"]).unwrap_or(0), text(&v["k"]));
        let a: Vec<Value> = v["a"].as_array().cloned().unwrap_or_default();
        let at = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        // Betiksiz sayfanın yanıtı bir belgeden gelmez
        if k == "did" && d.is_empty() { return self.did(id, n, Value::Null, Some(text(&v["e"])), 0) }
        if d.len() != 24 { return }
        // Yetki, belgenin adresinden anlaşılır: içerik betiği kendini eklentinin sayfası gibi gösteremez
        let own = Url::parse(url).is_ok_and(|u| eklenti::owner(&u) == Some(id));
        if k == "hello" {
            if self.docs.contains_key(&d) || self.docs.len() > 2000 { return }
            let kind = if !own { "content".into() } else if matches!(place, Place::Back(_)) { "back".to_string() } else { "page".into() };
            self.no += 1;
            let frame = if at(1) == true { 0 } else { self.no };
            self.docs.insert(d, Doc { ext: id.into(), place, url: url.into(), kind, frame });
            return;
        }
        let Some(x) = self.docs.get_mut(&d).filter(|x| x.ext == id && x.place == place) else { return };
        if x.kind == "content" && own { return }
        x.url = url.into();
        let (content, back) = (x.kind == "content", x.kind == "back");
        if let Some(i) = self.item(id) { if back || i.back.ready && matches!(&*k, "msg" | "post" | "con") { i.back.last = Some(Instant::now()) } }
        match &*k {
            "ready" if back => return self.ready(id, &d, at(0)),
            "msg" => return self.say(id, &d, n, at(0), at(1), at(2), content),
            "ans" | "non" => {
                let Some(m) = int(&at(0)) else { return };
                let Some(s) = self.says.get_mut(&m).filter(|s| s.left.contains(&d)) else { return };
                if k == "ans" { let s = self.says.remove(&m).expect("ileti"); return self.reply(&s.from, s.n, Ok(at(1))) }
                s.left.remove(&d);
                s.heard |= at(2) == true;
                if let Some(e) = at(1).as_str() { let s = self.says.remove(&m).expect("ileti"); return self.reply(&s.from, s.n, Err(e.into())) }
                return self.heard_out(m);
            }
            "con" => return self.connect(id, &d, text(&at(0)), at(1), at(2), at(3), content),
            "acc" | "noc" | "post" | "dis" => return self.port(&d, &k, &text(&at(0)), at(1)),
            "did" => { let f = self.docs.get(&d).map_or(0, |x| x.frame); return self.did(id, int(&at(0)).unwrap_or(0), at(1), at(2).as_str().map(String::from), f) }
            _ => {}
        }
        let r = if k.starts_with("store.") { Some(self.store(id, &k, &text(&at(0)), at(1))) } else if content { Some(Err("Bu komut içerik betiğinde kullanılamaz.".into())) } else { self.call(id, &d, n, &k, &a) };
        if let Some(r) = r { self.reply(&d, n, r) }
    }
    fn sender(&self, id: &str, d: &str) -> Value {
        let Some(x) = self.docs.get(d) else { return json!({ "id": id }) };
        let mut v = json!({ "id": id, "url": x.url, "origin": Url::parse(&x.url).map_or(String::new(), |u| u.origin().ascii_serialization()), "documentId": d, "documentLifecycle": "active" });
        if let (Place::Tab(t), Some(p)) = (&x.place, self.pack(id)) {
            v["frameId"] = x.frame.into();
            // İçerik betiğinin sekmesinin adresini eklenti zaten bilir
            if let Ok(t) = self.tab(*t) { let mut s = self.seen(&p, t); (s["url"], s["title"]) = (t.url.clone().into(), t.title.clone().into()); v["tab"] = s }
        }
        v
    }
    fn ready(&mut self, id: &str, d: &str, l: Value) {
        let Some(i) = self.item(id) else { return };
        i.back.ready = true;
        i.back.hears = Some(l.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect());
        for q in std::mem::take(&mut i.back.queue) {
            match q {
                Late::Ev(v) => self.doc(d, v),
                Late::Say(m, v) => if let Some(s) = self.says.get_mut(&m) { s.back = false; s.left.insert(d.into()); self.doc(d, v) },
                Late::Port(p, v) => if let Some(x) = self.ports.get_mut(&p) { x.back = false; if v["k"] == "con" { x.wait.insert(d.into()); } self.doc(d, v) },
            }
        }
    }
    fn say(&mut self, id: &str, d: &str, n: u64, tab: Value, v: Value, frame: Value, content: bool) {
        if content && !tab.is_null() { return self.reply(d, n, Err("Bu komut içerik betiğinde kullanılamaz.".into())) }
        let to = match int(&tab) { Some(t) => self.within(id, t, int(&frame), d), None => self.pages(id, d) };
        self.no += 1;
        let m = self.no;
        let x = json!({ "k": "msg", "m": m, "v": v, "s": self.sender(id, d) });
        self.says.insert(m, Say { ext: id.into(), from: d.into(), n, left: to.iter().cloned().collect(), back: true, heard: false, until: Instant::now() + 10 * LATE });
        let back = tab.is_null() && self.docs.get(d).is_some_and(|x| x.kind != "back") && self.rouse(id, "msg", Late::Say(m, x.clone()));
        if let Some(s) = self.says.get_mut(&m) { s.back = back }
        for t in to { self.doc(&t, x.clone()) }
        self.heard_out(m)
    }
    fn connect(&mut self, id: &str, d: &str, p: String, name: Value, tab: Value, frame: Value, content: bool) {
        if content && !tab.is_null() || !p.starts_with(d) || self.ports.contains_key(&p) || self.ports.len() > 2000 { return }
        let to = match int(&tab) { Some(t) => self.within(id, t, int(&frame), d), None => self.pages(id, d) };
        let x = json!({ "k": "con", "p": p, "name": name, "s": self.sender(id, d) });
        self.ports.insert(p.clone(), Port { ext: id.into(), a: d.into(), b: vec![], wait: to.iter().cloned().collect(), back: true });
        let back = tab.is_null() && self.rouse(id, "con", Late::Port(p.clone(), x.clone()));
        if let Some(x) = self.ports.get_mut(&p) { x.back = back }
        for t in &to { self.doc(t, x.clone()) }
        if to.is_empty() && !back { self.ports.remove(&p); self.doc(d, json!({ "k": "dis", "p": p, "e": NOBODY })) }
    }
    fn port(&mut self, d: &str, k: &str, p: &str, v: Value) {
        let Some(x) = self.ports.get_mut(p) else { return };
        let (a, known) = (x.a == d, x.wait.contains(d) || x.b.iter().any(|b| b == d));
        if !a && !known { return }
        match k {
            "acc" if !a => { x.wait.remove(d); x.b.push(d.into()) }
            "noc" if !a => { x.wait.remove(d); self.spare(p) }
            "post" => {
                let m = json!({ "k": "post", "p": p, "v": v });
                if !a { let to = x.a.clone(); return self.doc(&to, m) }
                let (to, back, id): (Vec<String>, _, _) = (x.b.iter().chain(&x.wait).cloned().collect(), x.back, x.ext.clone());
                if back { if let Some(i) = self.item(&id) { i.back.queue.push(Late::Port(p.into(), m.clone())) } }
                for t in to { self.doc(&t, m.clone()) }
            }
            "dis" => self.unplug(p, d),
            _ => {}
        }
    }

    // ---- saklama ----

    fn store(&mut self, id: &str, k: &str, area: &str, a: Value) -> Result<Value, String> {
        let most = if self.pack(id).is_some_and(|p| p.may("unlimitedStorage")) { 10 * ROOM } else { ROOM };
        let i = self.item(id).ok_or("Eklenti kapalı.")?;
        if area == "managed" { return if k == "store.get" { Ok(json!({})) } else { Err("This is a read-only store.".into()) } }
        if !matches!(area, "local" | "sync" | "session") { return Err("Bilinmeyen alan.".into()) }
        let m = if area == "session" { &mut i.session } else { let v = i.part(area); if !v.is_object() { *v = json!({}) } v.as_object_mut().expect("alan") };
        let keys = |m: &Map<String, Value>| a.as_array().map(|l| l.iter().filter_map(|k| k.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_else(|| m.keys().cloned().collect());
        if k == "store.get" { let l = keys(m); return Ok(Value::Object(l.into_iter().filter_map(|k| { let v = m.get(&k)?.clone(); Some((k, v)) }).collect())) }
        let mut change = Map::new();
        if k == "store.set" {
            let Value::Object(n) = a else { return Err("Nesne bekleniyordu.".into()) };
            let (all, add) = (Value::Object(m.clone()).to_string().len(), n.values().map(|v| v.to_string().len()).sum::<usize>());
            if all + add > most { return Err("QUOTA_BYTES quota exceeded".into()) }
            for (k, v) in n {
                let old = m.insert(k.clone(), v.clone());
                if old.as_ref() == Some(&v) { continue }
                change.insert(k, match old { Some(o) => json!({ "oldValue": o, "newValue": v }), None => json!({ "newValue": v }) });
            }
        } else { for k in keys(m) { if let Some(o) = m.remove(&k) { change.insert(k, json!({ "oldValue": o })); } } }
        if area != "session" { i.touch() }
        if !change.is_empty() { self.event(id, "store", json!([area, change])) }
        Ok(Value::Null)
    }

    // ---- komutlar ----

    /// None: yanıt sonra gelecek
    fn call(&mut self, id: &str, d: &str, n: u64, k: &str, a: &[Value]) -> Option<Result<Value, String>> {
        let p = self.pack(id)?;
        let at = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
        let done = Some(Ok(Value::Null));
        let front = self.tabs.iter().find(|t| t.active).cloned();
        let web = |u: &str| -> Result<Url, String> { let u = Url::parse(&p.url("")).and_then(|b| b.join(u)).map_err(|_| "Invalid url.")?; if matches!(u.scheme(), "http" | "https") && (!eklenti::ours(&u) || eklenti::owner(&u) == Some(&p.id)) { Ok(u) } else { Err("Bu adres eklentiden açılamaz.".into()) } };
        macro_rules! ok { ($e:expr) => { match $e { Ok(v) => v, Err(e) => return Some(Err(e.to_string())) } } }
        Some(match k {
            "tabs.active" => Ok(front.map_or(Value::Null, |t| self.seen(&p, &t))),
            "tabs.query" => {
                let q = at(0);
                let flag = |k: &str, v: bool| q[k].as_bool().is_none_or(|x| x == v);
                let urls: Option<Vec<String>> = match &q["url"] { Value::String(s) => Some(vec![s.clone()]), Value::Array(l) => Some(l.iter().map(text).collect()), _ => None };
                Ok(self.tabs.iter().enumerate().filter(|(i, t)| {
                    flag("active", t.active) && flag("highlighted", t.active) && flag("pinned", t.pinned) && flag("currentWindow", true) && flag("lastFocusedWindow", true) && flag("audible", false)
                        && int(&q["windowId"]).is_none_or(|w| w == 1) && int(&q["index"]).is_none_or(|x| x == *i as u64) && q["status"].as_str().is_none_or(|s| (s == "loading") == t.loading)
                        && urls.as_ref().is_none_or(|l| Url::parse(&t.url).is_ok_and(|u| l.iter().any(|p| eklenti::matches(p, &u)))) && q["title"].as_str().is_none_or(|x| x == t.title)
                }).map(|(_, t)| self.seen(&p, t)).filter(|v| q["url"].is_null() || v["url"].is_string()).collect())
            }
            "tabs.get" => { let t = ok!(self.tab(int(&at(0)).unwrap_or(0))); Ok(self.seen(&p, t)) }
            "tabs.current" => Ok(match &self.docs.get(d)?.place { Place::Tab(t) => self.tab(*t).map_or(Value::Null, |t| self.seen(&p, t)), _ => Value::Null }),
            "tabs.create" => { let o = at(0); let u = ok!(web(o["url"].as_str().unwrap_or("https://www.google.com/"))); self.out.push(Out::Open(u.clone(), o["active"] != false)); Ok(json!({ "id": -1, "index": self.tabs.len(), "windowId": 1, "active": o["active"] != false, "pendingUrl": u.as_str(), "status": "loading" })) }
            "tabs.update" => {
                let (t, o) = if at(0).is_object() { (front.map(|t| t.id), at(0)) } else { (int(&at(0)).or(front.map(|t| t.id)), at(1)) };
                let t = ok!(self.tab(t.unwrap_or(0))).clone();
                if let Some(u) = o["url"].as_str() { let u = ok!(web(u)); self.out.push(Out::Go(t.id, u)) }
                if o["active"] == true || o["highlighted"] == true { self.out.push(Out::Show(t.id)) }
                Ok(self.seen(&p, &t))
            }
            "tabs.remove" => { let l = at(0); for t in l.as_array().cloned().unwrap_or(vec![l]) { let t = ok!(self.tab(int(&t).unwrap_or(0))).id; self.out.push(Out::Shut(Place::Tab(t))) } return done }
            "tabs.reload" => { let t = ok!(self.tab(int(&at(0)).unwrap_or(0))).id; self.out.push(Out::Reload(t)); return done }
            "tabs.goBack" | "tabs.goForward" => { let t = int(&at(0)).or(front.map(|t| t.id)).unwrap_or(0); ok!(self.tab(t)); self.out.push(Out::Hop(t, if k.ends_with('k') { -1 } else { 1 })); return done }
            "tabs.duplicate" => { let u = ok!(self.tab(int(&at(0)).unwrap_or(0))).url.clone(); let u = ok!(web(&u)); self.out.push(Out::Open(u, true)); return done }
            "options" => { let Some(o) = p.options() else { return Some(Err("Could not create an options page.".into())) }; let u = ok!(web(&p.url(o))); self.out.push(Out::Open(u, true)); return done }
            "popup" => { self.out.push(Out::Popup(id.into())); return done }
            "close" => { let l = self.docs.get(d)?.place.clone(); self.out.push(Out::Shut(l)); return done }
            "reload" => { self.halt(id); self.wake(id); return done }
            "notify" => { self.out.push(Out::Tell(format!("{}: {}", p.name(), [text(&at(1)), text(&at(2))].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" · ").chars().take(200).collect::<String>()))); return done }
            "action.setBadgeText" => { self.item(id)?.badge = text(&at(0)["text"]).chars().take(6).collect(); return done }
            "action.getBadgeText" => Ok(self.item(id)?.badge.clone().into()),
            "action.setTitle" => { self.item(id)?.title = at(0)["title"].as_str().map(String::from); return done }
            "action.getTitle" => { let i = self.item(id)?; Ok(i.title.clone().unwrap_or_else(|| i.pack.action()["default_title"].as_str().unwrap_or(i.pack.name()).into()).into()) }
            "action.setPopup" => { self.item(id)?.popup = at(0)["popup"].as_str().map(|t| t.strip_prefix(&*eklenti::home(id)).unwrap_or(t).to_string()); return done }
            "action.getPopup" => Ok(self.item(id)?.popup().unwrap_or_default().into()),
            "menu.add" => {
                let (m, l) = (at(0), self.item(id)?.list("menus"));
                if l.iter().any(|x| x["id"] == m["id"]) { return Some(Err(format!("Cannot create item with duplicate id {}", m["id"]))) }
                if l.len() < 1000 { l.push(m) }
                self.item(id)?.touch();
                return done;
            }
            "menu.set" => { let i = self.item(id)?; if let (Some(m), Value::Object(o)) = (i.list("menus").iter_mut().find(|x| x["id"] == at(0)), at(1)) { for (k, v) in o { m[k] = v } } i.touch(); return done }
            "menu.del" => { let i = self.item(id)?; let w = at(0); i.list("menus").retain(|x| !w.is_null() && x["id"] != w && x["parentId"] != w); i.touch(); return done }
            "alarm.add" => {
                let (o, name) = (at(1), at(0));
                let (delay, period) = (o["delay"].as_f64(), o["period"].as_f64().map(|m| m.max(0.5)));
                let when = o["when"].as_f64().unwrap_or_else(|| now() + delay.or(period).unwrap_or(0.0).max(0.0) * 60_000.0);
                let i = self.item(id)?;
                i.list("alarms").retain(|x| x["name"] != name);
                if i.list("alarms").len() < 500 { let mut v = json!({ "name": name, "scheduledTime": when }); if let Some(m) = period { v["periodInMinutes"] = m.into() } i.list("alarms").push(v) }
                i.touch();
                return done;
            }
            "alarm.get" => { let (w, l) = (at(0), self.item(id)?.list("alarms")); if w.is_null() { Ok(l.clone().into()) } else { Ok(l.iter().find(|x| x["name"] == w).cloned().unwrap_or(Value::Null)) } }
            "alarm.del" => { let i = self.item(id)?; let (w, n) = (at(0), i.list("alarms").len()); i.list("alarms").retain(|x| !w.is_null() && x["name"] != w); i.touch(); Ok((i.list("alarms").len() < n).into()) }
            "reg.add" => {
                let i = self.item(id)?;
                for v in at(0).as_array().cloned().unwrap_or_default() { let r = Rule::new(&v); i.more.retain(|x| x.0.name != r.name); if i.more.len() < 500 { i.more.push((r, v)) } }
                self.out.push(Out::Kit);
                return done;
            }
            "reg.del" => { let l = at(0); self.item(id)?.more.retain(|x| l.as_array().is_some_and(|l| !l.iter().any(|i| i == &*x.0.name))); self.out.push(Out::Kit); return done }
            "reg.get" => { let l = at(0); Ok(self.item(id)?.more.iter().filter(|x| l.as_array().is_none_or(|l| l.iter().any(|i| i == &*x.0.name))).map(|x| x.1.clone()).collect()) }
            "run2" | "run3" => {
                let (t, o) = (ok!(self.tab(int(&at(0)).unwrap_or(0))).clone(), at(1));
                if !self.may_enter(&p, t.id, &t.url) { return Some(Err(format!("Cannot access contents of the page. Extension manifest must request permission to access the respective host. ({})", p.name()))) }
                let files: Vec<String> = o["files"].as_array().map(|l| l.iter().map(text).collect()).or(o["file"].as_str().map(|f| vec![f.into()])).unwrap_or_default();
                let mut code = vec![];
                for f in &files { let Some(t) = p.text(f) else { return Some(Err(format!("Could not load file: '{f}'."))) }; code.push(json!([p.url(f), t])) }
                if let Some(c) = o["func"].as_str().or(o["code"].as_str()) { code.push(json!(["", c])) }
                self.no += 1;
                let all = o["all"] == true;
                let args = if o["func"].is_string() { o["args"].as_array().cloned().unwrap_or_default().into() } else { Value::Null };
                self.runs.insert(self.no, Run { ext: id.into(), from: d.into(), n, all, plain: k == "run2", got: vec![], until: Instant::now() + LATE });
                let v = json!({ "k": "run", "n": self.no, "code": code, "main": o["main"] == true, "args": args });
                self.out.push(Out::Send(Place::Tab(t.id), Cmd::Visit(Box::new(p.guest()), v.to_string(), all)));
                return None;
            }
            "css2" | "css3" => {
                let (t, o) = (ok!(self.tab(int(&at(0)).unwrap_or(0))).clone(), at(1));
                if !self.may_enter(&p, t.id, &t.url) { return Some(Err("Cannot access contents of the page.".into())) }
                let files: Vec<String> = o["files"].as_array().map(|l| l.iter().map(text).collect()).or(o["file"].as_str().map(|f| vec![f.into()])).unwrap_or_default();
                for c in files.iter().filter_map(|f| p.text(f)).chain(o["css"].as_str().or(o["code"].as_str()).map(String::from)) { self.out.push(Out::Send(Place::Tab(t.id), Cmd::Paint(c, at(2) != false, o["all"] == true))) }
                return done;
            }
            _ => Err(format!("{k} Kızıl'da yok.")),
        })
    }
    /// Sayfada çalıştırılan kodun sonucu
    fn did(&mut self, id: &str, m: u64, v: Value, e: Option<String>, frame: u64) {
        let Some(r) = self.runs.get_mut(&m).filter(|r| r.ext == id) else { return };
        if let (Some(e), true) = (e, r.got.is_empty() && (!r.all || frame == 0)) { let r = self.runs.remove(&m).expect("iş"); return self.reply(&r.from, r.n, Err(e)) }
        let x = if r.plain { v } else { json!({ "frameId": frame, "result": v, "documentId": "" }) };
        if frame == 0 { r.got.insert(0, x) } else { r.got.push(x) }
        // İçteki sayfaların yanıtı biraz sonra gelir
        if r.all { r.until = r.until.min(Instant::now() + Duration::from_millis(250)) } else { self.ran(m) }
    }
    fn ran(&mut self, m: u64) { if let Some(r) = self.runs.remove(&m) { self.reply(&r.from, r.n, if r.got.is_empty() { Err("Sayfa yanıt vermedi.".into()) } else { Ok(r.got.into()) }) } }

    // ---- zaman ----

    fn busy(&self, id: &str) -> bool { self.says.values().any(|s| s.ext == id) || self.ports.values().any(|p| p.ext == id) || self.runs.values().any(|r| r.ext == id) }
    /// Bir sonraki bakılacak an
    pub fn due(&self) -> Option<Instant> {
        if !self.on { return self.items.iter().filter_map(|i| i.dirty).min().map(|t| t + Duration::from_millis(700)) }
        let (t, i) = (now(), Instant::now());
        let bells = self.items.iter().filter(|i| i.on).flat_map(|i| i.data.get("alarms").and_then(Value::as_array).into_iter().flatten()).filter_map(|a| a["scheduledTime"].as_f64()).map(|w| i + Duration::from_millis((w - t).clamp(0.0, 864e5) as u64));
        self.runs.values().map(|r| r.until).chain(self.says.values().map(|s| s.until)).chain(bells).chain(self.items.iter().filter_map(|i| i.dirty).map(|t| t + Duration::from_millis(700)))
            .chain(self.items.iter().filter(|x| x.back.up && x.pack.naps()).filter_map(|x| x.back.last).map(|l| (l + NAP).max(i + Duration::from_millis(500)))).min()
    }
    pub fn tick(&mut self) {
        let (t, i) = (now(), Instant::now());
        for m in self.runs.iter().filter(|r| r.1.until <= i).map(|r| *r.0).collect::<Vec<_>>() { self.ran(m) }
        for m in self.says.iter().filter(|r| r.1.until <= i).map(|r| *r.0).collect::<Vec<_>>() { if let Some(s) = self.says.remove(&m) { self.reply(&s.from, s.n, Ok(Value::Null)) } }
        for id in self.ids() {
            if !self.live(&id) { continue }
            let mut rung = vec![];
            if let Some(x) = self.item(&id) {
                x.list("alarms").retain_mut(|a| {
                    let w = a["scheduledTime"].as_f64().unwrap_or(0.0);
                    if w > t { return true }
                    rung.push(a.clone());
                    // Bilgisayar uyurken kaçan çalışlar birikmez
                    a["periodInMinutes"].as_f64().is_some_and(|p| { a["scheduledTime"] = (w + p * 60_000.0).max(t + 1000.0).into(); true })
                });
                if !rung.is_empty() { x.touch() }
            }
            for a in rung { self.event(&id, "alarms.onAlarm", json!([a])) }
            let idle = !self.busy(&id);
            let Some(x) = self.item(&id) else { continue };
            if x.back.up && x.pack.naps() && x.back.last.is_some_and(|l| l + NAP <= i) {
                if idle { self.left(&Place::Back(id.clone())); self.out.push(Out::Shut(Place::Back(id))) } else { x.back.last = Some(i) }
            }
        }
        self.flush(false)
    }
    /// Değişen kayıtları diske yazar
    pub fn flush(&mut self, all: bool) {
        for i in &mut self.items {
            if i.dirty.is_some_and(|t| all || t.elapsed() > Duration::from_millis(600)) { i.dirty = None; write(&file(&self.root, &i.pack.id), Value::Object(i.data.clone()).to_string().as_bytes()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eklenti::tests::{room, zip};

    const D: [&str; 3] = ["aaaaaaaaaaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbbbbbbbbbb", "cccccccccccccccccccccccc"];
    fn sent(h: &mut Hub) -> Vec<Value> { h.take().into_iter().filter_map(|o| match o { Out::Send(_, Cmd::Ext(_, t)) => serde_json::from_str(&t).ok(), _ => None }).collect() }

    /// İçerik betiğinden gelen ileti uyuyan arka planı uyandırır, yanıt geri döner; yetkisiz istek geri çevrilir
    #[test]
    fn talk() {
        let dir = room("merkez");
        let mut h = Hub::open(dir.clone());
        let id = h.install(&zip(&[("manifest.json", r#"{"manifest_version":3,"name":"Deneme","version":"1","permissions":["storage","activeTab","scripting","alarms"],"background":{"service_worker":"s.js"},"action":{},"content_scripts":[{"matches":["https://a.test/*"],"js":["i.js"]}]}"#), ("s.js", ""), ("i.js", "")])).unwrap();
        assert!(!h.on && !h.items[0].on && h.kit().packs.is_empty(), "eklentiler kapalı gelir");
        h.turn(&id, true);
        assert!(h.kit().packs.is_empty());
        h.switch(true);
        assert!(h.kit().packs.len() == 1 && h.take().iter().any(|o| matches!(o, Out::Back(..))));
        h.sync(vec![Tab { id: 7, url: "https://a.test/x".into(), title: "A".into(), active: true, ..Default::default() }]);
        let say = |h: &mut Hub, p: Place, d: usize, n: u64, k: &str, a: Value| { let u = if p == Place::Tab(7) { "https://a.test/x".into() } else { eklenti::home(&id) + eklenti::BACK }; h.hear(p, &id, &u, &json!({ "d": D[d], "n": n, "k": k, "a": a }).to_string()) };
        let (tab, back) = (|| Place::Tab(7), || Place::Back(id.clone()));
        say(&mut h, tab(), 0, 0, "hello", json!(["page", true]));
        say(&mut h, tab(), 0, 1, "msg", json!([null, { "x": 1 }, null]));
        assert!(sent(&mut h).is_empty(), "arka plan hazır değil");
        say(&mut h, back(), 1, 0, "hello", json!(["worker", true]));
        say(&mut h, back(), 1, 0, "ready", json!([["msg", "runtime.onInstalled"]]));
        let l = sent(&mut h);
        let m = l.iter().find(|v| v["k"] == "msg").unwrap();
        assert!(l.iter().any(|v| v["e"] == "runtime.onInstalled") && m["v"]["x"] == 1 && m["s"]["tab"]["id"] == 7 && m["d"] == D[1]);
        say(&mut h, back(), 1, 0, "ans", json!([m["m"], "tamam"]));
        assert_eq!(sent(&mut h), [json!({ "k": "r", "n": 1, "v": "tamam", "d": D[0] })]);
        // Kendini eklenti sayfası sanan içerik betiği sekmelere dokunamaz
        say(&mut h, tab(), 0, 2, "tabs.query", json!([{}]));
        assert!(sent(&mut h)[0]["e"].is_string());
        // Sekmenin adresi izinsiz görünmez, betik konamaz; kullanıcı düğmeye basınca ikisi de olur
        say(&mut h, back(), 1, 3, "tabs.query", json!([{ "active": true }]));
        assert!(sent(&mut h)[0]["v"][0]["url"].is_null());
        say(&mut h, back(), 1, 4, "run3", json!([7, { "func": "() => 1" }]));
        assert!(sent(&mut h)[0]["e"].is_string());
        h.press(&id, Some(7));
        h.take();
        say(&mut h, back(), 1, 5, "run3", json!([7, { "func": "() => 1" }]));
        let n = h.take().into_iter().find_map(|o| match o { Out::Send(Place::Tab(7), Cmd::Visit(_, t, false)) => Some(serde_json::from_str::<Value>(&t).unwrap()["n"].clone()), _ => None }).unwrap();
        say(&mut h, tab(), 0, 0, "did", json!([n, 1, null]));
        assert_eq!(sent(&mut h)[0]["v"][0]["result"], 1);
        // Saklama: değişiklik herkese duyurulur ve diskten geri gelir
        say(&mut h, tab(), 0, 6, "store.set", json!(["local", { "a": [1] }]));
        let l = sent(&mut h);
        assert!(l.iter().filter(|v| v["e"] == "store").count() == 2 && l.iter().any(|v| v["n"] == 6));
        say(&mut h, back(), 1, 7, "alarm.add", json!(["z", { "when": 1.0 }]));
        h.take();
        h.tick();
        assert!(sent(&mut h).iter().any(|v| v["e"] == "alarms.onAlarm"));
        // Kapı: karşıda dinleyen yoksa kapanır
        say(&mut h, tab(), 0, 0, "con", json!([format!("{}-1", D[0]), "k", null, null]));
        say(&mut h, back(), 1, 0, "acc", json!([format!("{}-1", D[0])]));
        say(&mut h, tab(), 0, 0, "post", json!([format!("{}-1", D[0]), 5]));
        assert!(sent(&mut h).iter().any(|v| v["k"] == "post" && v["v"] == 5));
        h.left(&tab());
        assert!(sent(&mut h).iter().any(|v| v["k"] == "dis" && v["d"] == D[1]));
        h.flush(true);
        let mut h = Hub::open(dir.clone());
        assert!(h.on && h.items[0].on && h.items[0].data["local"]["a"][0] == 1);
        h.switch(false);
        assert!(h.kit().packs.is_empty());
        h.remove(&id);
        assert!(!dir.join(&id).exists() && Hub::open(dir.clone()).items.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
