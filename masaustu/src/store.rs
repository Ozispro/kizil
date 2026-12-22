// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kalıcı veriler: ayarlar, oturum, yer imleri (JSON) ve geçmiş (SQLite).
use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub first_run: bool,
    pub accent: String,
    pub theme: String,
    pub wallpaper: bool,
    pub search_name: String,
    pub search_url: String,
    /// "session" | "start"
    pub on_start: String,
    pub download_dir: String,
    pub bookmarks_bar: bool,
    pub gestures: bool,
    pub force_dark: bool,
    pub default_zoom: f64,
    pub zoom: HashMap<String, f64>,
    pub adblock: bool,
    pub adblock_off: Vec<String>,
    pub adblock_extra: Vec<String>,
    /// Filtre listelerinin son derlenme zamanı (unix sn), kaynağı ve kural sayısı
    pub filters_at: u64,
    pub filters_rules: u32,
    pub filters_app: String,
    /// http bağlantılarını önce https ile dene
    pub https_first: bool,
    /// Genel adların yerel ağa yönlenmesini engelle (DNS rebinding)
    pub dns_guard: bool,
    /// "balanced" | "strict" | "off"
    pub tracking: String,
    /// "save" | "balanced" | "keep"
    pub mem_mode: String,
    /// Opera'nın site simgeleri alındı mı
    pub icons_done: bool,
    pub ext_loaded: Vec<String>,
    pub ram_limit_on: bool,
    pub ram_limit_mb: u32,
    /// Yüzde (0 = kapalı)
    pub cpu_limit: u32,
    /// KB/sn (0 = kapalı)
    pub net_limit: u32,
    pub proxy: String,
    pub relay_port: u16,
    /// "system", hazır sunucu kimliği ya da https:// ile başlayan DoH adresi
    pub dns: String,
    /// Bağlantılardaki utm_*, fbclid gibi takip parametrelerini temizle
    pub clean_links: bool,
    pub notes: String,
    pub apps: Vec<SideApp>,
    /// Opera'dan aktarılan site izinleri: (tür, köken, izin verildi mi)
    pub permissions: Vec<(String, String, bool)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SideApp {
    pub name: String,
    pub url: String,
}

impl Default for Settings {
    fn default() -> Self {
        let app = |n: &str, u: &str| SideApp { name: n.into(), url: u.into() };
        Self {
            first_run: true,
            accent: "#ff3355".into(),
            theme: "dark".into(),
            wallpaper: false,
            search_name: "Google".into(),
            search_url: "https://www.google.com/search?q=%s".into(),
            on_start: "session".into(),
            download_dir: String::new(),
            bookmarks_bar: false,
            gestures: true,
            force_dark: false,
            default_zoom: 1.0,
            zoom: HashMap::new(),
            adblock: true,
            adblock_off: vec![],
            adblock_extra: vec![],
            filters_at: 0,
            filters_rules: 0,
            filters_app: String::new(),
            https_first: true,
            dns_guard: true,
            tracking: "balanced".into(),
            mem_mode: "save".into(),
            icons_done: false,
            ext_loaded: vec![],
            ram_limit_on: false,
            ram_limit_mb: 2048,
            cpu_limit: 0,
            net_limit: 0,
            proxy: String::new(),
            relay_port: 0,
            dns: "auto".into(),
            clean_links: true,
            notes: String::new(),
            apps: vec![
                app("WhatsApp", "https://web.whatsapp.com/"),
                app("Discord", "https://discord.com/app"),
                app("Telegram", "https://web.telegram.org/"),
            ],
            permissions: vec![],
        }
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Node {
    pub id: u64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub next: u64,
    /// Hızlı erişim kutucukları
    pub dial: Vec<Node>,
    /// Yer imleri; ilk düğüm yer imleri çubuğudur
    pub marks: Vec<Node>,
}

pub fn find<'a>(v: &'a mut Vec<Node>, id: u64) -> Option<&'a mut Node> {
    for n in v {
        if n.id == id {
            return Some(n);
        }
        if let Some(x) = find(&mut n.children, id) {
            return Some(x);
        }
    }
    None
}

pub fn remove(v: &mut Vec<Node>, id: u64) -> Option<Node> {
    if let Some(i) = v.iter().position(|n| n.id == id) {
        return Some(v.remove(i));
    }
    v.iter_mut().find_map(|n| remove(&mut n.children, id))
}

pub fn walk(v: &[Node], f: &mut dyn FnMut(&Node)) {
    for n in v {
        f(n);
        walk(&n.children, f);
    }
}

impl Library {
    pub fn normalize(&mut self) {
        if self.marks.is_empty() {
            self.marks.push(Node { name: "Yer imleri çubuğu".into(), ..Default::default() });
            self.marks.push(Node { name: "Diğer yer imleri".into(), ..Default::default() });
        }
        fn max(v: &[Node]) -> u64 {
            v.iter().map(|n| n.id.max(max(&n.children))).max().unwrap_or(0)
        }
        fn fill(v: &mut [Node], next: &mut u64) {
            for n in v {
                if n.id == 0 {
                    *next += 1;
                    n.id = *next;
                }
                fill(&mut n.children, next);
            }
        }
        self.next = self.next.max(max(&self.dial)).max(max(&self.marks));
        fill(&mut self.dial, &mut self.next);
        fill(&mut self.marks, &mut self.next);
    }
    pub fn is_marked(&self, url: &str) -> bool {
        let mut hit = false;
        walk(&self.marks, &mut |n| hit |= n.url.as_deref() == Some(url));
        hit
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTab {
    pub url: String,
    pub title: String,
    pub icon: String,
    pub pinned: bool,
    pub muted: bool,
    pub ws: u32,
    pub scroll: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: u32,
    pub name: String,
    pub icon: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<SavedTab>,
    pub active: usize,
    pub ws: u32,
    pub workspaces: Vec<Workspace>,
    pub size: Option<(f64, f64)>,
    pub maximized: bool,
}

pub struct Store {
    pub dir: PathBuf,
    pub db: Connection,
}

impl Store {
    pub fn open(dir: PathBuf) -> rusqlite::Result<Self> {
        let _ = fs::create_dir_all(&dir);
        let db = Connection::open(dir.join("history.db"))?;
        Self::init(dir, db)
    }
    pub fn init(dir: PathBuf, db: Connection) -> rusqlite::Result<Self> {
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA busy_timeout=4000; PRAGMA synchronous=NORMAL; PRAGMA cache_size=-1024;
             CREATE TABLE IF NOT EXISTS hist(url TEXT PRIMARY KEY, title TEXT, n INTEGER, t INTEGER);
             CREATE INDEX IF NOT EXISTS hist_t ON hist(t);
             CREATE TABLE IF NOT EXISTS icons(host TEXT PRIMARY KEY, png BLOB) WITHOUT ROWID;",
        )?;
        Ok(Self { dir, db })
    }
    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        serde_json::from_slice(&fs::read(self.dir.join(name)).ok()?).ok()
    }
    /// Önce geçici dosyaya yazar; elektrik kesilse bile eski dosya bozulmaz.
    pub fn save<T: Serialize>(&self, name: &str, v: &T) {
        let tmp = self.dir.join(format!("{name}.tmp"));
        if let Ok(s) = serde_json::to_vec(v) {
            if fs::write(&tmp, s).is_ok() {
                let _ = fs::rename(&tmp, self.dir.join(name));
            }
        }
    }
    /// Simge değiştiyse true
    pub fn set_icon(&self, host: &str, png: &[u8]) -> bool {
        self.db.execute("INSERT INTO icons VALUES(?1,?2) ON CONFLICT(host) DO UPDATE SET png=excluded.png WHERE png<>excluded.png", params![host, png]).unwrap_or(0) > 0
    }
    pub fn visit(&self, url: &str, title: &str) {
        let _ = self.db.execute(
            "INSERT INTO hist VALUES(?1,?2,1,strftime('%s','now')) ON CONFLICT(url) DO UPDATE SET
             n=n+1, t=excluded.t, title=CASE WHEN excluded.title='' THEN title ELSE excluded.title END",
            params![url, title],
        );
    }
    pub fn retitle(&self, url: &str, title: &str) {
        let _ = self.db.execute("UPDATE hist SET title=?2 WHERE url=?1", params![url, title]);
    }
    pub fn forget(&self, url: &str) {
        let _ = self.db.execute("DELETE FROM hist WHERE url=?1", [url]);
    }
    pub fn clear(&self) {
        let _ = self.db.execute_batch("DELETE FROM hist; VACUUM;");
    }
    pub fn search(&self, q: &str, by_time: bool, limit: u32) -> Vec<Value> {
        let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let sql = format!(
            "SELECT url,title,n,t FROM hist WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\' ORDER BY {} LIMIT ?2",
            if by_time { "t DESC" } else { "n DESC, t DESC" }
        );
        let Ok(mut st) = self.db.prepare_cached(&sql) else { return vec![] };
        let rows = st.query_map(params![like, limit], |r| {
            Ok(json!({"url": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?,
                      "n": r.get::<_, i64>(2)?, "t": r.get::<_, i64>(3)?}))
        });
        rows.map(|r| r.flatten().collect()).unwrap_or_default()
    }
}

/// Adres çubuğuna yazılanı adrese ya da aramaya çevirir.
pub fn resolve(input: &str, search: &str) -> String {
    let s = input.trim();
    let low = s.to_lowercase();
    if s.is_empty() {
        return "kizil:start".into();
    }
    for p in ["http://", "https://", "file://", "kizil:", "chrome-extension://", "about:", "view-source:"] {
        if low.starts_with(p) {
            return s.into();
        }
    }
    if let Some((k, q)) = s.split_once(' ') {
        let to = match k {
            "yt" => "https://www.youtube.com/results?search_query=",
            "wiki" => "https://tr.wikipedia.org/w/index.php?search=",
            "gh" => "https://github.com/search?q=",
            "harita" => "https://www.google.com/maps?q=",
            _ => "",
        };
        if !to.is_empty() && !q.trim().is_empty() {
            return format!("{to}{}", encode(q.trim()));
        }
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let name = host.split(':').next().unwrap_or("");
    let port_ok = host.split_once(':').is_none_or(|(_, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    let is_ip = name.split('.').count() == 4 && name.split('.').all(|p| p.parse::<u8>().is_ok());
    if !s.contains(char::is_whitespace) && port_ok {
        if name == "localhost" || is_ip {
            return format!("http://{s}");
        }
        let tld = name.rsplit('.').next().unwrap_or("");
        if name.contains('.') && !name.starts_with('.') && tld.len() >= 2 && !tld.chars().any(|c| c.is_ascii_digit()) {
            return format!("https://{s}");
        }
    }
    search.replace("%s", &encode(s))
}

pub const TRACKERS: [&str; 22] = [
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "utm_id", "utm_name", "utm_social", "fbclid", "gclid", "gbraid", "wbraid", "dclid", "msclkid", "yclid", "twclid", "ttclid", "igshid", "igsh", "mc_eid", "_openstat", "srsltid",
];

/// Yalnızca bilinen takip parametrelerini çıkarır; adresin geri kalanına dokunmaz.
pub fn clean(url: &str) -> String {
    let (base, frag) = url.split_once('#').map_or((url, None), |(a, b)| (a, Some(b)));
    let Some((path, q)) = base.split_once('?').filter(|_| url.starts_with("http")) else { return url.into() };
    let keep: Vec<_> = q
        .split('&')
        .filter(|p| {
            let k = p.split('=').next().unwrap_or("").to_lowercase();
            !k.starts_with("utm_") && !TRACKERS.contains(&k.as_str())
        })
        .collect();
    let mut out = path.to_string();
    if !keep.is_empty() {
        out += "?";
        out += &keep.join("&");
    }
    if let Some(f) = frag {
        out += "#";
        out += f;
    }
    out
}

pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn host(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return String::new() };
    if scheme != "http" && scheme != "https" {
        return String::new();
    }
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let h = auth.rsplit('@').next().unwrap_or("");
    let h = if h.starts_with('[') { h } else { h.split(':').next().unwrap_or("") };
    h.trim_start_matches("www.").to_lowercase()
}

pub fn unique(p: &Path) -> PathBuf {
    if !p.exists() {
        return p.into();
    }
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..).map(|i| p.with_file_name(format!("{stem} ({i}){ext}"))).find(|q| !q.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    const G: &str = "https://g.co/?q=%s";
    #[test]
    fn omnibox() {
        assert_eq!(resolve("github.com/a b", G), "https://g.co/?q=github.com%2Fa+b");
        assert_eq!(resolve("github.com/a", G), "https://github.com/a");
        assert_eq!(resolve("localhost:3000", G), "http://localhost:3000");
        assert_eq!(resolve("192.168.1.1", G), "http://192.168.1.1");
        assert_eq!(resolve("hava durumu", G), "https://g.co/?q=hava+durumu");
        assert_eq!(resolve("ığ", G), "https://g.co/?q=%C4%B1%C4%9F");
        assert_eq!(resolve("javascript:alert(1)", G), "https://g.co/?q=javascript%3Aalert%281%29");
        assert_eq!(resolve("3.14", G), "https://g.co/?q=3.14");
        assert_eq!(host("https://u@www.Site.com:8/x"), "site.com");
    }
    #[test]
    fn links() {
        assert_eq!(clean("https://a.com/x?utm_source=t&id=5&fbclid=z#son"), "https://a.com/x?id=5#son");
        assert_eq!(clean("https://a.com/?gclid=1"), "https://a.com/");
        assert_eq!(clean("https://a.com/?a=1&b"), "https://a.com/?a=1&b");
        assert_eq!(resolve("yt kedi videosu", G), "https://www.youtube.com/results?search_query=kedi+videosu");
        assert_eq!(resolve("yt", G), "https://g.co/?q=yt");
    }
    #[test]
    fn history() {
        let s = Store::init(".".into(), Connection::open_in_memory().unwrap()).unwrap();
        s.visit("https://a.com/", "A");
        s.visit("https://a.com/", "");
        s.visit("https://b.com/x_y", "B");
        assert_eq!(s.search("a.com", false, 9)[0]["n"], 2);
        assert_eq!(s.search("a.com", false, 9)[0]["title"], "A");
        assert_eq!(s.search("x_y", true, 9).len(), 1);
        assert_eq!(s.search("a_com", true, 9).len(), 0);
    }
}
