// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Başka tarayıcıdan aktarma: Chromium tabanlılar (Chrome, Edge, Opera, Brave…) ve Firefox.
//! O tarayıcının dosyaları yalnızca okunur. Şifreler buradan alınmaz; tarayıcılar onları kendileri şifreler.
use crate::store;
use rusqlite::Connection;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

type Links = Vec<(String, String)>;

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub path: PathBuf,
}
#[derive(Default, Debug)]
pub struct Taken {
    pub name: String,
    pub marks: Links,
    /// En yeni ziyaret başta
    pub visits: Links,
    pub tabs: Links,
}

fn web(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}
fn dirs(p: &Path) -> Vec<PathBuf> {
    fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).take(400).collect()
}
fn chromium(p: &Path) -> bool {
    p.join("Bookmarks").is_file() && p.join("Preferences").is_file()
}
fn firefox(p: &Path) -> bool {
    p.join("places.sqlite").is_file()
}

/// Uygulama verileri içindeki profiller. Chromium tabanlılar ada göre değil, dosya düzenine göre bulunur.
fn nearby(base: &Path) -> Vec<Profile> {
    let name = |p: &Path| match p.file_name().unwrap_or_default().to_string_lossy().trim_end_matches(" Stable") { "google-chrome" => "Chrome", "chromium" => "Chromium", "microsoft-edge" => "Edge", "Brave-Browser" => "Brave", n => n }.to_string();
    let mut out = vec![];
    for a in dirs(base).into_iter().filter(|a| !name(a).starts_with("Kizil")) {
        let mut roots = vec![(name(&a), a.clone())];
        for b in dirs(&a) {
            roots.push((name(&b), b.join("User Data")));
            roots.push((name(&b), b));
        }
        for (n, r) in roots {
            let mut l: Vec<PathBuf> = dirs(&r).into_iter().filter(|p| { let n = name(p); n == "Default" || n.starts_with("Profile ") }).collect();
            l.sort();
            l.push(r);
            for p in l.into_iter().filter(|p| chromium(p)) {
                let side = name(&p);
                let n = if side.starts_with("Profile ") { format!("{n} ({side})") } else { n.clone() };
                if !out.iter().any(|o: &Profile| o.path == p) { out.push(Profile { name: n, path: p }) }
            }
        }
    }
    out
}
fn foxes(base: &Path) -> Vec<Profile> {
    let mut l: Vec<PathBuf> = dirs(base).into_iter().filter(|p| firefox(p)).collect();
    l.sort();
    let many = l.len() > 1;
    l.into_iter().map(|p| Profile { name: if many { format!("Firefox ({})", p.extension().unwrap_or_default().to_string_lossy()) } else { "Firefox".into() }, path: p }).collect()
}
pub fn scan() -> Vec<Profile> {
    let h = store::home();
    let (bases, fox): (Vec<PathBuf>, Vec<PathBuf>) = if cfg!(windows) {
        let v = |k: &str| env::var_os(k).map(PathBuf::from);
        (["LOCALAPPDATA", "APPDATA"].into_iter().filter_map(v).collect(), v("APPDATA").map(|a| a.join("Mozilla/Firefox/Profiles")).into_iter().collect())
    } else if cfg!(target_os = "macos") {
        let a = h.join("Library/Application Support");
        (vec![a.clone()], vec![a.join("Firefox/Profiles")])
    } else {
        let flat = |id: &str, p: &str| h.join(".var/app").join(id).join(p);
        let mut b = vec![h.join(".config"), h.join("snap/chromium/common")];
        b.extend(dirs(&h.join(".var/app")).into_iter().map(|p| p.join("config")));
        (b, vec![h.join(".mozilla/firefox"), h.join(".config/mozilla/firefox"), h.join("snap/firefox/common/.mozilla/firefox"), flat("org.mozilla.firefox", ".mozilla/firefox")])
    };
    let mut out: Vec<Profile> = bases.iter().flat_map(|b| nearby(b)).collect();
    out.extend(fox.iter().flat_map(|b| foxes(b)));
    out.truncate(30);
    out
}

pub fn take(p: &Profile) -> Taken {
    let mut t = if firefox(&p.path) { fox(&p.path) } else { Taken { marks: bookmarks(&p.path), visits: history(&p.path), tabs: open_tabs(&p.path), ..Default::default() } };
    t.name = p.name.clone();
    t
}

/// Açık tarayıcı dosyasını kilitler; kopyası okunur ve hemen silinir
fn db<T>(src: &Path, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    let d = store::data().join(format!("aktarim-{}-{:?}", std::process::id(), std::thread::current().id()));
    fs::create_dir_all(&d).ok()?;
    let to = d.join("kopya");
    let r = fs::copy(src, &to).ok().and_then(|_| {
        // Son değişiklikler henüz yan dosyada olabilir
        let mut w = src.as_os_str().to_owned();
        w.push("-wal");
        let _ = fs::copy(w, d.join("kopya-wal"));
        Connection::open(&to).and_then(|c| f(&c)).ok()
    });
    let _ = fs::remove_dir_all(&d);
    r
}
fn links(c: &Connection, q: &str) -> rusqlite::Result<Links> {
    let mut st = c.prepare(q)?;
    let l = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?.flatten().filter(|x| web(&x.0)).collect();
    Ok(l)
}
fn history(p: &Path) -> Links {
    db(&p.join("History"), |c| links(c, "SELECT url,title FROM urls WHERE hidden=0 ORDER BY last_visit_time DESC LIMIT 1500")).unwrap_or_default()
}
fn fox(p: &Path) -> Taken {
    db(&p.join("places.sqlite"), |c| Ok(Taken {
        marks: links(c, "SELECT p.url, coalesce(b.title,p.title) FROM moz_bookmarks b JOIN moz_places p ON p.id=b.fk WHERE b.type=1 ORDER BY b.parent,b.position LIMIT 3000")?,
        visits: links(c, "SELECT url,title FROM moz_places WHERE hidden=0 AND last_visit_date IS NOT NULL ORDER BY last_visit_date DESC LIMIT 1500")?,
        ..Default::default()
    })).unwrap_or_default()
}

/// Hızlı erişim önce, sonra yer imleri; klasörler düzleştirilir
fn bookmarks(p: &Path) -> Links {
    fn walk(v: &Value, out: &mut Links) {
        if v["type"] == "url" {
            if let Some(u) = v["url"].as_str().filter(|u| web(u)) { out.push((u.into(), v["name"].as_str().unwrap_or("").into())) }
        }
        for c in v["children"].as_array().into_iter().flatten() { walk(c, out) }
    }
    let v: Value = fs::read(p.join("Bookmarks")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let mut all: BTreeMap<&str, &Value> = BTreeMap::new();
    for (k, v) in v["roots"].as_object().into_iter().flatten() {
        // Bazı tarayıcıların kendi kökleri "custom_root" altında durur
        if k == "custom_root" { all.extend(v.as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v))) } else { all.insert(k, v); }
    }
    let mut out = vec![];
    if let Some(d) = all.remove("speedDial") { walk(d, &mut out) }
    for (k, v) in all { if k != "trash" { walk(v, &mut out) } }
    let mut seen = HashSet::new();
    out.retain(|x| seen.insert(x.0.clone()));
    out
}

/// En yeni oturum dosyasından açık sekmeler (Chromium "SNSS" biçimi)
fn open_tabs(p: &Path) -> Links {
    let mut f: Vec<PathBuf> = fs::read_dir(p.join("Sessions")).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Session_"))).collect();
    f.sort();
    f.reverse();
    f.extend([p.join("Last Session"), p.join("Current Session")]);
    // Son oturum dosyası henüz boşsa bir öncekine düşer
    f.into_iter().filter_map(|f| fs::read(f).ok()).map(|b| snss(&b)).find(|t| !t.is_empty()).unwrap_or_default()
}
struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn padded(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.take(n)?;
        let _ = self.take((4 - n % 4) % 4);
        Some(s)
    }
}
fn snss(b: &[u8]) -> Links {
    #[derive(Default)]
    struct T { nav: BTreeMap<i32, (String, String)>, sel: Option<i32>, win: i32, pos: i32, closed: bool }
    let mut r = Rd(b);
    if r.take(4) != Some(b"SNSS") || !matches!(r.i32(), Some(1 | 3)) { return vec![] }
    let mut tabs: BTreeMap<i32, T> = BTreeMap::new();
    let mut dead = HashSet::new();
    while let Some(sz) = r.take(2) {
        let Some(c) = r.take(u16::from_le_bytes([sz[0], sz[1]]) as usize) else { break };
        let Some((&id, body)) = c.split_first() else { continue };
        let mut q = Rd(body);
        let _ = (|| -> Option<()> {
            match id {
                0 => { let (w, t) = (q.i32()?, q.i32()?); tabs.entry(t).or_default().win = w }
                2 => { let (t, i) = (q.i32()?, q.i32()?); tabs.entry(t).or_default().pos = i }
                6 => {
                    q.i32()?;
                    let (t, i, ul) = (q.i32()?, q.i32()?, q.i32()?);
                    let url = String::from_utf8_lossy(q.padded(ul.try_into().ok()?)?).into_owned();
                    let tl: usize = q.i32()?.try_into().ok()?;
                    let u: Vec<u16> = q.padded(tl.checked_mul(2)?)?.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    tabs.entry(t).or_default().nav.insert(i, (url, String::from_utf16_lossy(&u)));
                }
                7 => { let (t, i) = (q.i32()?, q.i32()?); tabs.entry(t).or_default().sel = Some(i) }
                16 => tabs.entry(q.i32()?).or_default().closed = true,
                17 => { dead.insert(q.i32()?); }
                _ => {}
            }
            Some(())
        })();
    }
    let mut v: Vec<_> = tabs.into_values().filter(|t| !t.closed && !dead.contains(&t.win)).collect();
    v.sort_by_key(|t| (t.win, t.pos));
    v.into_iter().filter_map(|t| t.sel.and_then(|s| t.nav.get(&s)).or_else(|| t.nav.values().last()).cloned()).filter(|x| web(&x.0)).take(100).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cmd(id: u8, body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 1) as u16).to_le_bytes().to_vec();
        v.push(id);
        v.extend(body);
        v
    }
    fn ints(v: &[i32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }
    fn nav(tab: i32, idx: i32, url: &str, title: &str) -> Vec<u8> {
        let pad = |p: &mut Vec<u8>| while p.len() % 4 != 0 { p.push(0) };
        let mut p = ints(&[tab, idx, url.len() as i32]);
        p.extend(url.as_bytes());
        pad(&mut p);
        let t: Vec<u16> = title.encode_utf16().collect();
        p.extend((t.len() as i32).to_le_bytes());
        p.extend(t.iter().flat_map(|c| c.to_le_bytes()));
        pad(&mut p);
        let mut b = (p.len() as i32).to_le_bytes().to_vec();
        b.extend(p);
        cmd(6, &b)
    }
    fn session() -> Vec<u8> {
        let mut f = b"SNSS\x03\0\0\0".to_vec();
        for c in [cmd(0, &ints(&[1, 10])), cmd(0, &ints(&[1, 11])), cmd(0, &ints(&[2, 12])), cmd(2, &ints(&[10, 1])), cmd(2, &ints(&[11, 0])), nav(10, 0, "https://eski.com/", "Eski"), nav(10, 1, "https://yeni.com/a", "Yeni şey"), nav(10, 2, "https://ileri.com/", "İleri"), cmd(7, &ints(&[10, 1])), nav(11, 0, "https://sabit.com/", "Sabit"), nav(12, 0, "https://kapali.com/", "x"), cmd(17, &ints(&[2, 0, 0, 0])), nav(13, 0, "chrome://startpage/", "x"), nav(14, 0, "https://kapandi.com/", "x"), cmd(16, &ints(&[14, 0, 0, 0]))] { f.extend(c) }
        f.extend([99, 0, 1]); // yarım kalmış son kayıt
        f
    }
    fn l(v: &[(&str, &str)]) -> Links {
        v.iter().map(|x| (x.0.into(), x.1.into())).collect()
    }

    #[test]
    fn chromium_profile() {
        let root = env::temp_dir().join(format!("kizil-aktar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let p = root.join("Ornek Software/Ornek GX Stable/Default");
        fs::create_dir_all(p.join("Sessions")).unwrap();
        fs::write(p.join("Sessions/Session_1"), session()).unwrap();
        fs::write(p.join("Sessions/Session_2"), b"SNSS\x03\0\0\0").unwrap();
        fs::write(p.join("Preferences"), "{}").unwrap();
        let u = |n: &str, u: &str| json!({"type":"url","name":n,"url":u});
        fs::write(p.join("Bookmarks"), json!({"roots":{
            "bookmark_bar":{"type":"folder","children":[u("Rust","https://www.rust-lang.org/"),{"type":"folder","name":"Oyun","children":[u("Steam","https://store.steampowered.com/"),u("yine","https://www.rust-lang.org/")]}]},
            "custom_root":{"speedDial":{"type":"folder","children":[u("GitHub","https://github.com/")]},"trash":{"type":"folder","children":[u("çöp","https://cop.com/")]},"unsorted":{"type":"folder","children":[u("js","javascript:alert(1)")]}}}}).to_string()).unwrap();
        let c = Connection::open(p.join("History")).unwrap();
        c.execute_batch("CREATE TABLE urls(id INTEGER PRIMARY KEY,url,title,last_visit_time,hidden); INSERT INTO urls VALUES(1,'https://eski.com/','Eski',5,0),(2,'https://gizli.com/','x',9,1),(3,'chrome://x','x',9,0),(4,'https://yeni.com/',NULL,8,0);").unwrap();
        // Tarayıcı açık ve dosya kullanımdayken de okunur
        let f = nearby(&root);
        assert_eq!(f, [Profile { name: "Ornek GX".into(), path: p.clone() }]);
        let t = take(&f[0]);
        assert_eq!(t.marks, l(&[("https://github.com/", "GitHub"), ("https://www.rust-lang.org/", "Rust"), ("https://store.steampowered.com/", "Steam")]));
        assert_eq!(t.visits, l(&[("https://yeni.com/", ""), ("https://eski.com/", "Eski")]));
        assert_eq!(t.tabs, l(&[("https://sabit.com/", "Sabit"), ("https://yeni.com/a", "Yeni şey")]));
        drop(c);
        let _ = fs::remove_dir_all(&root);
    }
    #[test]
    fn firefox_profile() {
        let root = env::temp_dir().join(format!("kizil-tilki-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let p = root.join("ab12.default-release");
        fs::create_dir_all(&p).unwrap();
        let c = Connection::open(p.join("places.sqlite")).unwrap();
        // Kayıtlar yan dosyada (-wal) dururken
        c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE moz_places(id INTEGER PRIMARY KEY,url,title,hidden,last_visit_date); CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY,type,fk,parent,position,title);
            INSERT INTO moz_places VALUES(1,'https://a.com/','A sayfası',0,5),(2,'https://b.com/','B',0,9),(3,'about:config','x',0,9),(4,'https://hic.com/','x',0,NULL);
            INSERT INTO moz_bookmarks VALUES(1,2,NULL,0,0,'menu'),(2,1,1,1,1,NULL),(3,1,2,1,0,'Benim B');").unwrap();
        let f = foxes(&root);
        assert_eq!(f[0].name, "Firefox");
        let t = take(&f[0]);
        assert_eq!(t.marks, l(&[("https://b.com/", "Benim B"), ("https://a.com/", "A sayfası")]));
        assert_eq!(t.visits, l(&[("https://b.com/", "B"), ("https://a.com/", "A sayfası")]));
        drop(c);
        let _ = fs::remove_dir_all(&root);
    }
    #[test]
    fn garbage() {
        assert!(snss(b"").is_empty() && snss(b"SNSS\x03\0\0\0\xff\xffx").is_empty());
        let mut s = session();
        for i in 8..s.len() { s[i] ^= 0x5a; snss(&s); s[i] ^= 0x5a }
    }
}
