// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Eklenti çevirici (BETA): Chrome için yazılmış eklentiyi KızılFire'ın anlayacağı hâle getirir. Paketi açar (.crx, .zip ya da
//! klasör), imzasını ve bildirimini (manifest.json) okur, neyinin çalışıp neyinin çalışmayacağını söyler, dosyalarını ve
//! sayfalara giren betiklerini motora verir. `chrome.…` komutlarının sayfadaki yüzü assets/eklenti.js, penceredeki yüzü src/ekl.rs.
//! Eklentinin dosyaları motorun içinde `https://<kimlik>.eklenti/` adresindedir: ağa hiç çıkmaz, her eklenti ayrı bir site sayılır.
use crate::net::{Kind, Req, Resp};
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use url::Url;

const HOST: &str = ".eklenti";
/// Arka plan betiğinin koştuğu, eklentide olmayan sayfa
pub const BACK: &str = "/_arka.html";
/// Bir paketin açılmış hâli ve dosya sayısı en çok bu kadar olur
const MOST: u64 = 300 << 20;
const FILES: usize = 20_000;

/// Eklentinin sayfadaki kimliği ve orada çalışacakları
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guest {
    pub id: String,
    /// eklenti.js'nin okuduğu bilgiler (JSON): bildirim, yazılar, tür
    pub kin: String,
    pub js: Vec<Script>,
    pub css: Vec<String>,
    /// Sayfanın kendisi bu eklentinin: `chrome` sayfanın kendi dünyasındadır
    pub page: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script { pub at: String, pub src: String, /** 0 belge okununca, 1 belge hazırken, 2 biraz sonra */ pub when: u8, /** sayfanın kendi dünyasında */ pub main: bool }

impl Guest {
    /// Betiği var mı (yalnızca biçim ekleyen için kutu gerekmez)
    pub fn acts(&self) -> bool { self.page || !self.js.is_empty() || self.css.is_empty() }
}

/// İçerik betiği kuralı (manifest.json `content_scripts`, `scripting.registerContentScripts`)
#[derive(Clone, Debug, Default)]
pub struct Rule { pub name: String, hit: Vec<String>, miss: Vec<String>, globs: Vec<String>, not: Vec<String>, js: Vec<String>, css: Vec<String>, when: u8, frames: bool, main: bool }
impl Rule {
    pub fn new(v: &Value) -> Self {
        let l = |a: &str, b: &str| texts(v.get(a).or_else(|| v.get(b)).unwrap_or(&Value::Null));
        Self {
            name: v["id"].as_str().unwrap_or("").into(), hit: l("matches", ""), miss: l("exclude_matches", "excludeMatches"), globs: l("include_globs", ""), not: l("exclude_globs", ""), js: l("js", ""), css: l("css", ""),
            when: match v.get("run_at").or_else(|| v.get("runAt")).and_then(Value::as_str) { Some("document_start") => 0, Some("document_end") => 1, _ => 2 },
            frames: v.get("all_frames").or_else(|| v.get("allFrames")).and_then(Value::as_bool).unwrap_or(false), main: v["world"] == "MAIN",
        }
    }
    fn fits(&self, u: &Url, top: bool) -> bool {
        let s = u.as_str();
        (top || self.frames) && self.hit.iter().any(|p| matches(p, u)) && !self.miss.iter().any(|p| matches(p, u))
            && (self.globs.is_empty() || self.globs.iter().any(|g| glob(g.as_bytes(), s.as_bytes()))) && !self.not.iter().any(|g| glob(g.as_bytes(), s.as_bytes()))
    }
}

/// Kurulu bir eklenti
#[derive(Debug)]
pub struct Pack { pub id: String, dir: PathBuf, pub man: Value, msgs: Value, rules: Vec<Rule>, /** izin verilen siteler */ hosts: Vec<String> }

fn texts(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
/// `*` herhangi bir yazı, `?` tek harf
fn glob(p: &[u8], s: &[u8]) -> bool {
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < s.len() {
        if i < p.len() && p[i] == b'*' { star = Some((i, j)); i += 1 } else if i < p.len() && (p[i] == s[j] || p[i] == b'?') { i += 1; j += 1 } else if let Some((a, b)) = star { star = Some((a, b + 1)); i = a + 1; j = b + 1 } else { return false }
    }
    p[i..].iter().all(|c| *c == b'*')
}
/// Chrome'un adres kalıbı: `<all_urls>`, `*://*.ornek.com/yol*`
pub fn matches(p: &str, u: &Url) -> bool {
    if ours(u) || !matches!(u.scheme(), "http" | "https") { return false }
    if p == "<all_urls>" { return true }
    let Some((scheme, rest)) = p.split_once("://") else { return false };
    if scheme != "*" && scheme != u.scheme() { return false }
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = host.rsplit_once(':').filter(|x| x.1 == "*" || x.1.parse::<u16>().ok() == u.port_or_known_default()).map_or(host, |x| x.0);
    let h = u.host_str().unwrap_or("");
    let fine = host == "*" || host.eq_ignore_ascii_case(h) || host.strip_prefix("*.").is_some_and(|d| h.eq_ignore_ascii_case(d) || h.len() > d.len() && h.to_ascii_lowercase().ends_with(&format!(".{}", d.to_ascii_lowercase())));
    let q = match u.query() { Some(q) => format!("{}?{q}", u.path()), None => u.path().into() };
    fine && (path.is_empty() || glob(path.as_bytes(), q.as_bytes()))
}

pub fn is_id(s: &str) -> bool { s.len() == 32 && s.bytes().all(|c| (b'a'..=b'p').contains(&c)) }
/// Adres bir eklentinin dosyası mı
pub fn ours(u: &Url) -> bool { owner(u).is_some() }
/// Dosyanın ait olduğu eklenti
pub fn owner(u: &Url) -> Option<&str> { u.host_str()?.strip_suffix(HOST).filter(|i| is_id(i)) }
pub fn home(id: &str) -> String { format!("https://{id}{HOST}") }

/// Bildirimdeki `__MSG_ad__` yazıları
fn said(t: &str, msgs: &Value, id: &str) -> String {
    let (mut o, mut s) = (String::new(), t);
    while let Some(i) = s.find("__MSG_") {
        o.push_str(&s[..i]);
        let r = &s[i + 6..];
        let Some(j) = r.find("__") else { o.push_str(&s[i..]); return o };
        let k = r[..j].to_lowercase();
        match &*k {
            "@@extension_id" => o.push_str(&format!("{id}{HOST}")),
            "@@ui_locale" => o.push_str("tr"), "@@bidi_dir" => o.push_str("ltr"), "@@bidi_reversed_dir" => o.push_str("rtl"), "@@bidi_start_edge" => o.push_str("left"), "@@bidi_end_edge" => o.push_str("right"),
            _ => o.push_str(msgs[&k]["message"].as_str().unwrap_or("")),
        }
        s = &r[j + 2..];
    }
    o.push_str(s);
    o
}
fn translate(v: &mut Value, msgs: &Value, id: &str) {
    match v {
        Value::String(s) if s.contains("__MSG_") => *s = said(s, msgs, id),
        Value::Array(l) => l.iter_mut().for_each(|v| translate(v, msgs, id)),
        Value::Object(m) => m.values_mut().for_each(|v| translate(v, msgs, id)),
        _ => {}
    }
}
/// Yorumlu ve başında işaret olan JSON da okunur: Chrome bildirimdeki `//` satırlarına izin verir
fn loose(b: &[u8]) -> Option<Value> {
    let t = String::from_utf8_lossy(b);
    let t = t.trim_start_matches('\u{feff}');
    if let Ok(v) = serde_json::from_str(t) { return Some(v) }
    let (mut o, mut c, mut quote) = (String::new(), t.chars().peekable(), false);
    while let Some(x) = c.next() {
        match x {
            '\\' if quote => { o.push(x); o.extend(c.next()) }
            '"' => { quote = !quote; o.push(x) }
            '/' if !quote && c.peek() == Some(&'/') => { while c.next_if(|x| *x != '\n').is_some() {} }
            '/' if !quote && c.peek() == Some(&'*') => { c.next(); let mut last = ' '; for x in c.by_ref() { if last == '*' && x == '/' { break } last = x } }
            _ => o.push(x),
        }
    }
    serde_json::from_str(&o).ok()
}

impl Pack {
    pub fn read(id: &str, dir: &Path) -> Result<Self, String> {
        let man = std::fs::read(dir.join("manifest.json")).map_err(|_| "Pakette manifest.json yok: bu bir Chrome eklentisi değil.".to_string())?;
        let mut man = loose(&man).filter(Value::is_object).ok_or("Eklentinin bildirimi (manifest.json) okunamadı.")?;
        let mut msgs = Map::new();
        for l in [man["default_locale"].as_str().unwrap_or("en"), "tr"] {
            if !l.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') { continue }
            let v = std::fs::read(dir.join("_locales").join(l).join("messages.json")).ok().and_then(|b| loose(&b));
            for (k, v) in v.iter().filter_map(Value::as_object).flatten() { msgs.insert(k.to_lowercase(), v.clone()); }
        }
        let msgs = Value::Object(msgs);
        translate(&mut man, &msgs, id);
        let rules = man["content_scripts"].as_array().into_iter().flatten().map(Rule::new).collect();
        let hosts = texts(&man["host_permissions"]).into_iter().chain(texts(&man["permissions"])).filter(|p| p == "<all_urls>" || p.contains("://")).collect();
        Ok(Self { id: id.into(), dir: dir.into(), man, msgs, rules, hosts })
    }
    pub fn name(&self) -> &str { self.man["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Adsız eklenti") }
    pub fn version(&self) -> &str { self.man["version"].as_str().unwrap_or("") }
    pub fn may(&self, p: &str) -> bool { texts(&self.man["permissions"]).iter().any(|x| x == p) }
    /// Eklenti bu sitede çalışabilir mi
    pub fn reaches(&self, u: &Url) -> bool { self.hosts.iter().any(|p| matches(p, u)) }
    /// Çalışırken açık sayfaya betik koyabilir mi
    fn visits(&self, u: &Url) -> bool { self.may("activeTab") || (self.may("scripting") || self.man["manifest_version"] == 2) && self.reaches(u) }
    pub fn action(&self) -> &Value { ["action", "browser_action", "page_action"].iter().map(|k| &self.man[*k]).find(|v| v.is_object()).unwrap_or(&Value::Null) }
    /// Küçük penceresinin sayfası
    pub fn popup(&self) -> Option<&str> { self.action()["default_popup"].as_str().filter(|p| !p.is_empty()) }
    pub fn options(&self) -> Option<&str> { self.man["options_ui"]["page"].as_str().or_else(|| self.man["options_page"].as_str()).filter(|p| !p.is_empty()) }
    pub fn has_back(&self) -> bool { let b = &self.man["background"]; b["service_worker"].is_string() || b["page"].is_string() || b["scripts"].is_array() }
    /// Arka planı boş durunca kapatılabilir mi: eski biçimdeki kalıcı sayfalar hep açık kalır
    pub fn naps(&self) -> bool { let b = &self.man["background"]; b["service_worker"].is_string() || b["persistent"] == false }
    pub fn url(&self, path: &str) -> String { let p = path.trim_start_matches('/'); format!("{}/{p}", home(&self.id)) }
    pub fn back(&self) -> Option<String> { let b = &self.man["background"]; b["page"].as_str().map(|p| self.url(p)).or_else(|| self.has_back().then(|| self.url(BACK))) }
    pub fn icon(&self) -> Option<String> {
        let m = self.man["icons"].as_object()?;
        m.iter().filter_map(|(k, v)| Some((k.parse::<u32>().ok()?, v.as_str()?))).min_by_key(|(k, _)| (*k < 48, k.abs_diff(48))).map(|x| x.1.to_string())
    }

    fn kin(&self, kind: &str) -> String {
        json!({ "id": self.id, "man": self.man, "msgs": self.msgs, "home": home(&self.id), "kind": kind, "os": if cfg!(windows) { "win" } else if cfg!(target_os = "macos") { "mac" } else { "linux" } }).to_string()
    }
    /// Paketteki dosya; klasörden dışarı çıkılamaz
    pub fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        let p = safe(path.trim_start_matches('/'))?;
        let f = self.dir.join(p).canonicalize().ok()?;
        if !f.starts_with(self.dir.canonicalize().ok()?) || !f.is_file() || f.metadata().ok()?.len() > 64 << 20 { return None }
        std::fs::read(f).ok()
    }
    /// Betikte ve biçimde geçen `chrome-extension://kimlik` adresleri bizimkine çevrilir
    pub fn text(&self, path: &str) -> Option<String> {
        let t = self.bytes(path)?;
        let t = String::from_utf8_lossy(&t);
        let mut t = t.trim_start_matches('\u{feff}').replace(&format!("chrome-extension://{}", self.id), &home(&self.id));
        if path.ends_with(".css") { t = said(&t.replace("chrome-extension://", "https://"), &self.msgs, &self.id) }
        Some(t)
    }
    fn background(&self) -> String {
        let b = &self.man["background"];
        let kind = if b["type"] == "module" { " type=\"module\"" } else { "" };
        let l = b["service_worker"].as_str().map(|s| vec![s.to_string()]).unwrap_or_else(|| texts(&b["scripts"]));
        l.iter().map(|s| format!("<script{kind} src=\"/{}\"></script>", crate::page::html_escape(s.trim_start_matches('/')))).collect::<Vec<_>>().join("\n")
    }
    /// Sayfaya dışarıdan sunulan dosya mı (`web_accessible_resources`)
    fn shares(&self, path: &str, to: &Url) -> bool {
        let p = path.trim_start_matches('/');
        let hit = |g: &str| glob(g.trim_start_matches('/').as_bytes(), p.as_bytes());
        self.man["web_accessible_resources"].as_array().into_iter().flatten().any(|r| match r {
            Value::String(g) => hit(g),
            r => texts(&r["resources"]).iter().any(|g| hit(g)) && texts(&r["matches"]).iter().any(|m| matches(m, to)),
        })
    }
    fn serve(&self, r: &Req) -> Result<Resp, String> {
        let path = crate::net::unpercent(r.url.path());
        // Betiğin istediği dosya: içerik betiği de sayfanın adına ister, bu yüzden paylaşılmayanlar ona da kapalıdır
        if let Some(f) = r.from.as_ref().filter(|f| owner(f) != Some(&self.id)) { if !self.shares(&path, f) { return Err("Eklenti bu dosyayı sitelere açmıyor.".into()) } }
        let body = if path == BACK && self.has_back() { self.background().into_bytes() } else if [".js", ".mjs", ".css"].iter().any(|e| path.ends_with(e)) { self.text(&path).ok_or("Eklentide böyle bir dosya yok.")?.into_bytes() } else { self.bytes(&path).ok_or("Eklentide böyle bir dosya yok.")? };
        let mime = match crate::net::type_of(&path) { "" => match path.rsplit('.').next().unwrap_or("") { "wasm" => "application/wasm", "woff2" => "font/woff2", "woff" => "font/woff", "ttf" => "font/ttf", "otf" => "font/otf", "map" => "application/json", _ => "application/octet-stream" }, m => m };
        let text = mime.starts_with("text/") || mime.contains("json");
        let mut head: HashMap<String, String> = [("content-type".to_string(), if text { format!("{mime}; charset=utf-8") } else { mime.into() }), ("access-control-allow-origin".into(), "*".into()), ("cache-control".into(), "no-store".into())].into();
        if mime == "text/html" {
            let p = &self.man["content_security_policy"];
            head.insert("content-security-policy".into(), p.as_str().or_else(|| p["extension_pages"].as_str()).unwrap_or("script-src 'self' 'wasm-unsafe-eval'; object-src 'self'").into());
        }
        Ok(Resp { url: r.url.clone(), status: 200, head, body, file: None })
    }
}

/// Açık olan eklentiler; ağ (`Net`) taşır. Gizli sekmelerinki hep boştur
#[derive(Debug, Default)]
pub struct Kit { pub packs: Vec<Arc<Pack>>, /** çalışırken eklenen içerik betikleri */ pub more: Vec<(String, Rule)> }
impl Kit {
    pub fn get(&self, id: &str) -> Option<&Arc<Pack>> { self.packs.iter().find(|p| p.id == id) }
    /// Bu sayfaya girecek eklentiler
    pub fn guests(&self, u: &Url, top: bool) -> Vec<Guest> {
        if let Some(id) = owner(u) {
            let Some(p) = self.get(id) else { return vec![] };
            let b = &p.man["background"];
            let kind = if u.path() != BACK { "page" } else if b["service_worker"].is_string() { "worker" } else { "back" };
            return vec![Guest { id: p.id.clone(), kin: p.kin(kind), page: true, ..Guest::default() }];
        }
        self.packs.iter().filter_map(|p| {
            let l: Vec<&Rule> = p.rules.iter().chain(self.more.iter().filter(|m| m.0 == p.id).map(|m| &m.1)).filter(|r| r.fits(u, top)).collect();
            // Kullanıcı istediğinde açık sayfaya girebilen eklenti için sayfa hazır tutulur
            if l.is_empty() && !p.visits(u) { return None }
            let js = l.iter().flat_map(|r| r.js.iter().filter_map(|f| p.script(f, r.when, r.main))).collect();
            let css = l.iter().flat_map(|r| r.css.iter().filter_map(|f| p.text(f))).collect();
            Some(Guest { js, css, ..p.guest() })
        }).collect()
    }
    pub fn serve(&self, r: &Req) -> Result<Resp, String> {
        owner(&r.url).and_then(|id| self.get(id)).ok_or("Bu eklenti kurulu değil ya da kapalı.")?.serve(r)
    }
    /// Eklentinin sayfası, izni olan siteye kendi sayfası gibi istek yapabilir
    pub fn grants(&self, from: &Url, to: &Url) -> bool { owner(from).and_then(|id| self.get(id)).is_some_and(|p| p.reaches(to)) }
}
impl Pack {
    pub fn guest(&self) -> Guest { Guest { id: self.id.clone(), kin: self.kin("content"), ..Guest::default() } }
    pub fn script(&self, file: &str, when: u8, main: bool) -> Option<Script> { Some(Script { at: self.url(file), src: self.text(file)?, when, main }) }
}

// ---- ne çalışır, ne çalışmaz ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level { Works, Partly, No }
pub struct Verdict { pub level: Level, /** çalışmayanlar */ pub lacks: Vec<&'static str>, /** neye erişecek */ pub sees: Vec<String> }

/// Karşılığı olmayan izinler: (izin, ne eksik kalır, onsuz eklentinin işi kalmaz mı)
const LACKS: &[(&str, &str, bool)] = &[
    ("declarativeNetRequest", "Reklam ve istek engelleme (Kızıl'ın kendi engelleyicisi var)", false), ("declarativeNetRequestWithHostAccess", "Reklam ve istek engelleme (Kızıl'ın kendi engelleyicisi var)", false),
    ("webRequest", "Sitelerin isteklerini izleme ve değiştirme", false), ("webRequestBlocking", "Sitelerin isteklerini izleme ve değiştirme", false),
    ("proxy", "VPN ve vekil sunucu", true), ("vpnProvider", "VPN ve vekil sunucu", true), ("debugger", "Hata ayıklayıcı", true), ("nativeMessaging", "Bilgisayardaki başka programla konuşma", false),
    ("tabCapture", "Sekmenin görüntüsünü ve sesini kaydetme", true), ("desktopCapture", "Ekran kaydı", true), ("pageCapture", "Sayfayı dosya olarak saklama", true),
    ("bookmarks", "Yer imleri", false), ("history", "Geçmiş", false), ("cookies", "Çerez yönetimi", false), ("downloads", "İndirmeleri yönetme", false), ("identity", "Google hesabıyla giriş", false), ("identity.email", "Google hesabıyla giriş", false),
    ("management", "Öteki eklentileri yönetme", false), ("sessions", "Kapanan sekmeler", false), ("topSites", "Sık girilen siteler", false), ("tabGroups", "Sekme grupları", false), ("sidePanel", "Yan panel", false), ("offscreen", "Gizli yardımcı sayfa", false),
    ("tts", "Sesli okuma", false), ("ttsEngine", "Sesli okuma", true), ("privacy", "Tarayıcının gizlilik ayarları", false), ("contentSettings", "Sitelerin ayarları", false), ("fontSettings", "Yazı tipi ayarları", true), ("browsingData", "Tarama verilerini silme", false),
];
pub fn verdict(man: &Value) -> Verdict {
    let perms = texts(&man["permissions"]);
    let (mut lacks, mut dead) = (vec![], false);
    let mut miss = |t: &'static str, d: bool| { if !lacks.contains(&t) { lacks.push(t) } dead |= d };
    for (p, t, d) in LACKS { if perms.iter().any(|x| x == p) { miss(t, *d) } }
    if man["theme"].is_object() { miss("Tarayıcı teması", true) }
    if man["app"].is_object() { miss("Chrome uygulaması", true) }
    let body = man["content_scripts"].is_array() || man["background"].is_object() || ["action", "browser_action", "page_action", "options_ui", "options_page"].iter().any(|k| !man[*k].is_null());
    if man["devtools_page"].is_string() { miss("Geliştirici araçları paneli", !man["content_scripts"].is_array() && man["action"].is_null() && man["browser_action"].is_null()) }
    if man["chrome_url_overrides"].is_object() { miss("Yeni sekme sayfasını değiştirme", !body) }
    if man["declarative_net_request"].is_object() { miss("Reklam ve istek engelleme (Kızıl'ın kendi engelleyicisi var)", !man["content_scripts"].is_array()) }
    if man["omnibox"].is_object() { miss("Adres çubuğu komutu", false) }
    if man["commands"].is_object() { miss("Klavye kısayolları", false) }
    if !body { dead = true }
    let mut sees = vec![];
    let sites: Vec<String> = texts(&man["host_permissions"]).into_iter().chain(perms.iter().cloned()).chain(man["content_scripts"].as_array().into_iter().flatten().flat_map(|c| texts(&c["matches"]))).filter(|p| p == "<all_urls>" || p.contains("://")).collect();
    let host = |p: &str| p.split_once("://").map_or("*", |x| x.1).split('/').next().unwrap_or("*").trim_start_matches("*.").to_string();
    if sites.iter().any(|p| host(p) == "*") { sees.push("Girdiğin bütün siteleri okuyup değiştirebilir".into()) } else if !sites.is_empty() {
        let mut l: Vec<String> = sites.iter().map(|p| host(p)).collect();
        l.sort();
        l.dedup();
        let n = l.len();
        l.truncate(5);
        sees.push(format!("Şu siteleri okuyup değiştirebilir: {}{}", l.join(", "), if n > 5 { format!(" ve {} site daha", n - 5) } else { String::new() }))
    }
    if perms.iter().any(|p| p == "tabs") { sees.push("Açık sekmelerinin adreslerini görebilir".into()) }
    if perms.iter().any(|p| p == "clipboardWrite") { sees.push("Panoya yazabilir".into()) }
    if perms.iter().any(|p| p == "notifications") { sees.push("Bildirim gösterebilir".into()) }
    Verdict { level: if dead { Level::No } else if lacks.is_empty() { Level::Works } else { Level::Partly }, lacks, sees }
}

// ---- paket ----

/// Paketteki ad güvenli bir yola çevrilir; üst klasöre çıkan, sürücü ya da aygıt adı olan geri çevrilir
fn safe(n: &str) -> Option<PathBuf> {
    let mut p = PathBuf::new();
    for s in n.split('/') {
        if s.is_empty() || s == "." { continue }
        let base = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        let device = matches!(&*base, "CON" | "PRN" | "AUX" | "NUL") || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit();
        if s == ".." || device || s.len() > 200 || s.ends_with(['.', ' ']) || s.chars().any(|c| c.is_control() || matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')) { return None }
        p.push(s);
    }
    (!p.as_os_str().is_empty()).then_some(p)
}
fn le(b: &[u8], i: usize, n: usize) -> Option<usize> { Some(b.get(i..i.checked_add(n)?)?.iter().rev().fold(0, |a, x| a << 8 | *x as usize)) }
/// Zip dosyasındaki bütün dosyalar
fn unzip(b: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let bad = || "Paket açılamadı: dosya bozuk.".to_string();
    let end = (b.len().saturating_sub(66_000)..=b.len().saturating_sub(22)).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (n, mut at) = (le(b, end + 10, 2).ok_or_else(bad)?, le(b, end + 16, 4).ok_or_else(bad)?);
    let (mut l, mut all) = (vec![], 0u64);
    if n > FILES { return Err("Eklenti çok büyük.".into()) }
    for _ in 0..n {
        let f = |o, k| le(b, at + o, k).ok_or_else(bad);
        if !b.get(at..).is_some_and(|x| x.starts_with(b"PK\x01\x02")) { return Err(bad()) }
        let (flags, how, packed, name, extra, note, head) = (f(8, 2)?, f(10, 2)?, f(20, 4)?, f(28, 2)?, f(30, 2)?, f(32, 2)?, f(42, 4)?);
        let name_ = String::from_utf8_lossy(b.get(at + 46..at + 46 + name).ok_or_else(bad)?).into_owned();
        at += 46 + name + extra + note;
        if name_.ends_with('/') { continue }
        if flags & 1 != 0 { return Err("Paket şifreli.".into()) }
        let from = head + 30 + le(b, head + 26, 2).ok_or_else(bad)? + le(b, head + 28, 2).ok_or_else(bad)?;
        let raw = b.get(from..from.checked_add(packed).ok_or_else(bad)?).ok_or_else(bad)?;
        let mut o = vec![];
        match how { 0 => o.extend_from_slice(raw), 8 => { flate2::read::DeflateDecoder::new(raw).take(MOST - all + 1).read_to_end(&mut o).map_err(|_| bad())?; } _ => return Err(bad()) }
        all += o.len() as u64;
        if all > MOST { return Err("Eklenti çok büyük.".into()) }
        l.push((name_, o));
    }
    Ok(l)
}

fn varint(b: &mut &[u8]) -> Option<u64> { let mut v = 0; for i in 0..10 { let (x, r) = b.split_first()?; *b = r; v |= ((x & 127) as u64) << (7 * i); if x & 128 == 0 { return Some(v) } } None }
/// Protobuf iletisindeki bayt alanları: (numara, içerik)
fn fields(mut b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut l = vec![];
    while !b.is_empty() {
        let k = varint(&mut b)?;
        if k & 7 != 2 { return None }
        let n = varint(&mut b)? as usize;
        l.push((k >> 3, b.get(..n)?));
        b = &b[n..];
    }
    Some(l)
}
/// Anahtarın özetinden Chrome'daki kimlik: 32 harf, a…p
fn name_of(hash: &[u8]) -> String { hash[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect() }
fn sum(b: &[u8]) -> Vec<u8> { ring::digest::digest(&ring::digest::SHA256, b).as_ref().to_vec() }
/// Anahtarın SPKI sarmalından içindeki RSA anahtarı
fn bare(spki: &[u8]) -> Option<&[u8]> {
    fn part(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
        let (t, l) = (*b.first()?, *b.get(1)? as usize);
        let (n, h) = if l < 128 { (l, 2) } else { let k = l & 127; if k == 0 || k > 4 { return None } (b.get(2..2 + k)?.iter().fold(0, |a, x| a << 8 | *x as usize), 2 + k) };
        Some((t, b.get(h..h.checked_add(n)?)?, &b[h + n..]))
    }
    let (_, seq, _) = part(spki)?;
    let (_, _, rest) = part(seq)?;
    let (t, bits, _) = part(rest)?;
    (t == 3 && bits.first() == Some(&0)).then(|| &bits[1..])
}
/// .crx: (kimlik, içindeki zip). İmza eklentinin kimliğine ait anahtarla tutmalıdır
fn crx(b: &[u8]) -> Result<(String, &[u8]), String> {
    let bad = || "Eklentinin imzası tutmuyor: dosya bozuk ya da değiştirilmiş.".to_string();
    if le(b, 4, 4) != Some(3) { return Err("Bu paket Chrome'un eski biçiminde (CRX2), açılamıyor.".into()) }
    let n = le(b, 8, 4).ok_or_else(bad)?;
    let (head, zip) = (b.get(12..12usize.checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?, b.get(12 + n..).ok_or_else(bad)?);
    let l = fields(head).ok_or_else(bad)?;
    let signed = l.iter().find(|f| f.0 == 10000).ok_or_else(bad)?.1;
    let id = fields(signed).and_then(|l| l.iter().find(|f| f.0 == 1).map(|f| f.1.to_vec())).filter(|i| i.len() == 16).ok_or_else(bad)?;
    let mut msg = b"CRX3 SignedData\0".to_vec();
    msg.extend((signed.len() as u32).to_le_bytes());
    msg.extend(signed);
    msg.extend(zip);
    let fine = l.iter().filter(|f| f.0 == 2).filter_map(|f| { let p = fields(f.1)?; let g = |n| p.iter().find(|x| x.0 == n).map(|x| x.1); Some((g(1)?, g(2)?)) }).any(|(key, sig)| {
        sum(key)[..16] == id[..] && bare(key).is_some_and(|k| ring::signature::UnparsedPublicKey::new(&ring::signature::RSA_PKCS1_2048_8192_SHA256, k).verify(&msg, sig).is_ok())
    });
    if fine { Ok((name_of(&id), zip)) } else { Err(bad()) }
}
fn unbase(s: &str) -> Vec<u8> {
    let (mut o, mut a, mut n) = (vec![], 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        a = a << 6 | v as u32; n += 6;
        if n >= 8 { n -= 8; o.push((a >> n) as u8) }
    }
    o
}

/// Paketi `root` altına kurar; kimliği döner. Eskisinin yerini ancak her şey yazılınca alır
pub fn install(b: &[u8], root: &Path) -> Result<Pack, String> {
    let (id, zip) = if b.starts_with(b"Cr24") { let (i, z) = crx(b)?; (Some(i), z) } else { (None, b) };
    let mut l = unzip(zip)?;
    // Klasörüyle birlikte sıkıştırılmış paket (GitHub'dan indirilenler)
    let Some(at) = l.iter().map(|f| f.0.as_str()).filter(|n| *n == "manifest.json" || n.ends_with("/manifest.json")).min_by_key(|n| n.matches('/').count()).map(|n| n[..n.len() - 13].to_string()) else { return Err("Pakette manifest.json yok: bu bir Chrome eklentisi değil.".into()) };
    l.retain_mut(|f| f.0.strip_prefix(&at).map(String::from).map(|n| f.0 = n).is_some());
    let man = l.iter().find(|f| f.0 == "manifest.json").and_then(|f| loose(&f.1)).ok_or("Eklentinin bildirimi (manifest.json) okunamadı.")?;
    let id = id.unwrap_or_else(|| name_of(&sum(&man["key"].as_str().map(unbase).unwrap_or_else(|| man["name"].as_str().unwrap_or("").as_bytes().to_vec()))));
    let (to, tmp) = (root.join(&id), root.join(format!("{id}.yeni")));
    let io = |e: std::io::Error| format!("Eklenti diske yazılamadı: {e}");
    let _ = std::fs::remove_dir_all(&tmp);
    for (n, d) in &l {
        if n.starts_with("_metadata/") { continue }
        let p = tmp.join(safe(n).ok_or("Pakette güvenli olmayan bir dosya adı var.")?);
        std::fs::create_dir_all(p.parent().unwrap_or(&tmp)).and_then(|()| std::fs::write(&p, d)).map_err(io)?;
    }
    if let Err(e) = Pack::read(&id, &tmp) { let _ = std::fs::remove_dir_all(&tmp); return Err(e) }
    if to.exists() { std::fs::remove_dir_all(&to).map_err(io)? }
    std::fs::rename(&tmp, &to).map_err(io)?;
    Pack::read(&id, &to)
}
/// Diskteki paket; klasörse içindekiler paket yapılır
pub fn load(p: &Path) -> Result<Vec<u8>, String> {
    let io = |e: std::io::Error| format!("Dosya okunamadı: {e}");
    if p.is_file() { if p.metadata().map_err(io)?.len() > MOST { return Err("Eklenti çok büyük.".into()) } return std::fs::read(p).map_err(io) }
    if !p.join("manifest.json").is_file() { return Err("Bu klasörde manifest.json yok: bir Chrome eklentisi değil.".into()) }
    let (mut l, mut todo, mut all) = (vec![], vec![p.to_path_buf()], 0);
    while let Some(d) = todo.pop() {
        for f in std::fs::read_dir(&d).map_err(io)?.flatten() {
            let (t, n) = (f.file_type().map_err(io)?, f.file_name().to_string_lossy().into_owned());
            // Kısayollar izlenmez, gizli klasörler (.git) alınmaz
            if t.is_symlink() || n.starts_with('.') { continue }
            if t.is_dir() { todo.push(f.path()); continue }
            all += f.metadata().map_err(io)?.len();
            if all > MOST || l.len() >= FILES { return Err("Eklenti çok büyük.".into()) }
            let at = f.path().strip_prefix(p).map_err(|e| e.to_string())?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
            l.push((at, std::fs::read(f.path()).map_err(io)?));
        }
    }
    Ok(zip(&l))
}
/// Sıkıştırılmamış zip
fn zip(l: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut o, mut c) = (vec![], vec![]);
    for (n, d) in l {
        let at = o.len() as u32;
        let rest = |o: &mut Vec<u8>| { o.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]); o.extend((d.len() as u32).to_le_bytes()); o.extend((d.len() as u32).to_le_bytes()); o.extend((n.len() as u16).to_le_bytes()); o.extend([0, 0]) };
        o.extend(b"PK\x03\x04"); rest(&mut o); o.extend(n.as_bytes()); o.extend(d);
        c.extend(b"PK\x01\x02\x14\0"); rest(&mut c); c.extend([0; 10]); c.extend(at.to_le_bytes()); c.extend(n.as_bytes());
    }
    let (at, n) = (o.len() as u32, l.len() as u16);
    o.extend(&c);
    o.extend(b"PK\x05\x06\0\0\0\0"); o.extend(n.to_le_bytes()); o.extend(n.to_le_bytes()); o.extend((c.len() as u32).to_le_bytes()); o.extend(at.to_le_bytes()); o.extend([0, 0]);
    o
}
/// Chrome Web Mağazası bağlantısındaki ya da tek başına yazılmış kimlik
pub fn store_id(t: &str) -> Option<String> {
    let t = t.trim();
    if is_id(t) { return Some(t.into()) }
    let u = Url::parse(t).or_else(|_| Url::parse(&format!("https://{t}"))).ok()?;
    if !matches!(u.host_str()?, "chromewebstore.google.com" | "chrome.google.com") { return None }
    u.path_segments()?.find(|s| is_id(s)).map(String::from)
}
/// Paketin mağazadaki adresi
pub fn store_url(id: &str) -> Url {
    let v = ates::chrome();
    Url::parse(&format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion={v}.0.0.0&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc")).expect("adres")
}

/// Yalnızca sayfaya ait istekler eklentinin dosyasına gidebilir
pub fn wants(r: &Req) -> bool { ours(&r.url) && matches!(r.kind, Kind::Page | Kind::Style | Kind::Image | Kind::Script | Kind::Fetch) }

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn zip(l: &[(&str, &str)]) -> Vec<u8> { super::zip(&l.iter().map(|(n, d)| (n.to_string(), d.as_bytes().to_vec())).collect::<Vec<_>>()) }
    pub fn room(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kizil-ekl-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn u(s: &str) -> Url { Url::parse(s).unwrap() }

    #[test]
    fn patterns() {
        for (p, s, ok) in [
            ("<all_urls>", "https://a.com/", true), ("*://*/*", "http://a.com/x", true), ("https://*/*", "http://a.com/", false), ("*://*.a.com/*", "https://a.com/", true), ("*://*.a.com/*", "https://b.a.com/x?y", true),
            ("*://*.a.com/*", "https://ba.com/", false), ("https://a.com/x*", "https://a.com/xy?z", true), ("https://a.com/x", "https://a.com/xy", false), ("<all_urls>", "https://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.eklenti/", false), ("https://a.com:*/*", "https://a.com/", true),
        ] { assert_eq!(matches(p, &u(s)), ok, "{p} {s}") }
        assert!(glob(b"*a*b?", b"xxaybz") && !glob(b"a", b"ab") && glob(b"**", b""));
        assert_eq!(store_id("https://chromewebstore.google.com/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh?hl=tr").as_deref(), Some("eimadpbcbfnmbkopoojfekhnkhdbieeh"));
        assert!(store_id("https://kotu.test/detail/eimadpbcbfnmbkopoojfekhnkhdbieeh").is_none());
    }
    #[test]
    fn packages() {
        let d = room("paket");
        let man = r#"{ // yorum
            "manifest_version": 3, "name": "__MSG_ad__", "version": "1.2", "default_locale": "en", "permissions": ["storage", "tabs"], "host_permissions": ["https://api.test/*"],
            "content_scripts": [{ "matches": ["*://*.site.test/*"], "js": ["a.js"], "css": ["a.css"], "run_at": "document_start" }, { "matches": ["<all_urls>"], "js": ["b.js"], "all_frames": true, "world": "MAIN" }],
            "web_accessible_resources": [{ "resources": ["resim/*"], "matches": ["https://site.test/*"] }] }"#;
        let z = zip(&[("depo-1/manifest.json", man), ("depo-1/_locales/en/messages.json", r#"{"Ad":{"message":"Name"},"x":{"message":"X"}}"#), ("depo-1/_locales/tr/messages.json", r#"{"ad":{"message":"Adı"}}"#), ("depo-1/a.js", "1"), ("depo-1/b.js", "2"), ("depo-1/a.css", "a{background:url(chrome-extension://__MSG_@@extension_id__/resim/x.png)}"), ("depo-1/resim/x.png", "png")]);
        let p = install(&z, &d).unwrap();
        assert_eq!((p.name(), p.version()), ("Adı", "1.2"));
        let id = p.id.clone();
        assert!(p.text("a.css").unwrap().contains(&format!("url({}/resim/x.png)", home(&id))));
        let v = verdict(&p.man);
        assert!(v.level == Level::Works && v.sees[0].contains("bütün siteleri"), "{:?}", v.lacks);
        let k = Kit { packs: vec![p.into()], more: vec![] };
        let g = k.guests(&u("https://www.site.test/"), true);
        assert_eq!(g[0].js.iter().map(|j| (j.src.as_str(), j.when, j.main)).collect::<Vec<_>>(), [("1", 0, false), ("2", 2, true)]);
        assert_eq!(k.guests(&u("https://www.site.test/"), false)[0].js.len(), 1);
        // Siteye yalnızca paylaşılan dosyalar açıktır; kendi sayfasına hepsi
        let ask = |path: &str, from: Option<&str>| k.serve(&Req::new(u(&format!("{}/{path}", home(&id))), Kind::Image, from.map(u))).is_ok();
        assert!(ask("resim/x.png", Some("https://site.test/")) && !ask("resim/x.png", Some("https://baska.test/")) && !ask("a.js", Some("https://site.test/")) && ask("a.js", Some(&home(&id))) && ask("a.js", None));
        assert!(!ask("../../../etc/passwd", None) && !ask("%2e%2e/%2e%2e/x", None) && !ask("yok.js", None));
        assert!(k.grants(&u(&home(&id)), &u("https://api.test/x")) && !k.grants(&u(&home(&id)), &u("https://site.test/")) && !k.grants(&u("https://site.test/"), &u("https://api.test/x")));
        for n in ["../x", "a/../../x", "C:/x", "a\\b", "nul.txt", "x."] { assert!(safe(n).is_none(), "{n}") }
        assert!(install(&zip(&[("manifest.json", r#"{"name":"k"}"#), ("../kacti", "x")]), &d).is_err() && !d.join("../kacti").exists());
        assert!(install(b"Cr24\x03\0\0\0\x02\0\0\0xxPK", &d).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn verdicts() {
        let v = |s: &str| { let v = verdict(&serde_json::from_str(s).unwrap()); (v.level, v.lacks.len()) };
        assert_eq!(v(r#"{"theme":{}}"#), (Level::No, 1));
        assert_eq!(v(r#"{"content_scripts":[{"matches":["*://a.com/*"]}]}"#), (Level::Works, 0));
        assert_eq!(v(r#"{"action":{},"permissions":["declarativeNetRequest","webRequest"]}"#), (Level::Partly, 2));
        assert_eq!(v(r#"{"action":{},"permissions":["proxy"]}"#).0, Level::No);
    }
}
