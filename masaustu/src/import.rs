// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Başka bir Chromium tabanlı tarayıcının profilinden aktarma. O tarayıcının dosyaları yalnızca OKUNUR.
//! Şifreler ve çerezler bilerek aktarılmaz: tarayıcılar onları Windows hesabına bağlı şifreler.
use crate::store::{walk, Library, Node, Settings, Store};
use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Serialize, Clone)]
pub struct Profile {
    pub name: String,
    pub path: String,
    pub bookmarks: usize,
    pub dial: usize,
    pub history: i64,
    pub tabs: usize,
    pub extensions: usize,
    pub settings: bool,
}

#[derive(Default, Debug, PartialEq, Clone)]
pub struct OldTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
}

fn is_profile(p: &Path) -> bool {
    p.join("Preferences").is_file() || p.join("Bookmarks").is_file()
}

/// Verilen klasörün kendisi, `Default` alt klasörü ve yan profiller.
fn profiles_in(root: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    let mut add = |p: PathBuf| {
        if is_profile(&p) {
            v.push(p)
        }
    };
    add(root.join("Default"));
    add(root.into());
    if let Ok(rd) = fs::read_dir(root.join("_side_profiles")) {
        for e in rd.flatten() {
            add(e.path().join("Default"));
            add(e.path());
        }
    }
    v
}

/// Uygulama verileri içindeki Chromium tabanlı tarayıcı profilleri. Ada göre değil, dosya düzenine göre bulunur.
fn nearby(base: &Path) -> Vec<(String, PathBuf)> {
    let dirs = |p: &Path| fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).take(400).collect::<Vec<_>>();
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().trim_end_matches(" Stable").to_string();
    let mut found = vec![];
    for a in dirs(base) {
        if name(&a).starts_with("Kizil") {
            continue;
        }
        let mut roots = vec![(name(&a), a.clone())];
        for b in dirs(&a) {
            roots.push((name(&b), b.join("User Data")));
            roots.push((name(&b), b));
        }
        for (n, r) in roots {
            // Yer imi dosyası olmayanlar tarayıcı değil, aynı altyapıyı kullanan başka uygulamalardır
            found.extend(profiles_in(&r).into_iter().filter(|q| q.join("Bookmarks").is_file() && q.join("Preferences").is_file()).map(|q| (n.clone(), q)));
        }
    }
    found
}

pub fn scan(extra: Option<&str>) -> Vec<Profile> {
    let mut found: Vec<(String, PathBuf)> = vec![];
    if let Some(p) = extra.map(str::trim).filter(|p| !p.is_empty()) {
        let p = Path::new(p.trim_matches('"'));
        found.extend(profiles_in(p).into_iter().map(|q| ("Seçilen klasör".to_string(), q)));
    } else {
        for var in ["APPDATA", "LOCALAPPDATA", "KIZIL_PROFIL"] {
            let Some(base) = env::var_os(var) else { continue };
            found.extend(nearby(Path::new(&base)));
        }
        #[cfg(target_os = "macos")]
        found.extend(nearby(&Path::new(&env::var_os("HOME").unwrap_or_default()).join("Library/Application Support")));
    }
    found.into_iter().map(|(name, p)| describe(name, &p)).collect()
}

fn describe(name: String, p: &Path) -> Profile {
    let (dial, marks) = bookmarks(p);
    let count = |v: &[Node]| {
        let mut n = 0;
        walk(v, &mut |x| n += x.url.is_some() as usize);
        n
    };
    Profile {
        name,
        path: p.to_string_lossy().into(),
        bookmarks: count(&marks),
        dial: count(&dial),
        history: history(p, |db| db.query_row("SELECT count(*) FROM urls WHERE hidden=0", [], |r| r.get(0))).unwrap_or(0),
        tabs: open_tabs(p).len(),
        extensions: extensions(p).len(),
        settings: p.join("Preferences").is_file(),
    }
}

fn json_file(p: PathBuf) -> Value {
    fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

pub fn web(u: &str) -> bool {
    u.starts_with("http://") || u.starts_with("https://")
}

/// (hızlı erişim, yer imleri)
pub fn bookmarks(p: &Path) -> (Vec<Node>, Vec<Node>) {
    fn conv(v: &Value) -> Option<Node> {
        let name = v["name"].as_str().unwrap_or("").to_string();
        if v["type"] == "url" {
            let url = v["url"].as_str().filter(|u| web(u) || u.starts_with("file:"))?.to_string();
            return Some(Node { name, url: Some(url), ..Default::default() });
        }
        let children: Vec<_> = v["children"].as_array()?.iter().filter_map(conv).collect();
        (!children.is_empty()).then_some(Node { name, children, ..Default::default() })
    }
    let roots = &json_file(p.join("Bookmarks"))["roots"];
    let (mut dial, mut marks) = (vec![], vec![]);
    // Bazı tarayıcıların kendi kökleri "custom_root" altında durur; sürüme göre doğrudan "roots" altında da olabilir.
    let mut all: BTreeMap<String, &Value> = BTreeMap::new();
    if let Some(o) = roots.as_object() {
        for (k, v) in o {
            if k == "custom_root" {
                if let Some(c) = v.as_object() {
                    all.extend(c.iter().map(|(k, v)| (k.clone(), v)));
                }
            } else {
                all.insert(k.clone(), v);
            }
        }
    }
    for (k, v) in all {
        if k == "trash" {
            continue;
        }
        let Some(mut n) = conv(v) else { continue };
        if k == "speedDial" {
            dial = n.children;
            continue;
        }
        n.name = match k.as_str() {
            "bookmark_bar" => "Yer imleri çubuğu".into(),
            "other" => "Diğer yer imleri".into(),
            "unsorted" => "Sıralanmamış".into(),
            "pinboard" => "Panolar".into(),
            "synced" => "Mobil".into(),
            _ if n.name.is_empty() => k,
            _ => n.name,
        };
        marks.push(n);
    }
    (dial, marks)
}

/// Tarayıcı açıkken Geçmiş dosyası kilitlidir; önce kopyalayıp kopyayı okuruz.
fn history<T>(p: &Path, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Option<T> {
    let src = p.join("History");
    let tmp = env::temp_dir().join(format!("kizil-history-{}", std::process::id()));
    fs::copy(&src, &tmp).ok()?;
    let r = Connection::open_with_flags(&tmp, OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|db| f(&db)).ok();
    let _ = fs::remove_file(&tmp);
    r
}

/// En yeni oturum dosyasından açık sekmeler (Chromium "SNSS" biçimi).
pub fn open_tabs(p: &Path) -> Vec<OldTab> {
    let mut files: Vec<PathBuf> = fs::read_dir(p.join("Sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Session_")))
        .collect();
    files.sort();
    files.push(p.join("Last Session"));
    files.push(p.join("Current Session"));
    // Son oturum dosyası henüz boşsa bir öncekine düşer
    let (mut named, old) = files.split_at(files.len() - 2);
    let mut order = vec![];
    while let Some((l, rest)) = named.split_last() {
        order.push(l);
        named = rest;
    }
    order.extend(old);
    order.into_iter().filter_map(|f| fs::read(f).ok()).map(|b| parse_snss(&b)).find(|t| !t.is_empty()).unwrap_or_default()
}

struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn padded(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.take(n)?;
        let pad = (4 - n % 4) % 4;
        let _ = self.take(pad);
        Some(s)
    }
}

pub fn parse_snss(b: &[u8]) -> Vec<OldTab> {
    #[derive(Default)]
    struct T {
        nav: BTreeMap<i32, (String, String)>,
        sel: Option<i32>,
        win: i32,
        pos: i32,
        pinned: bool,
        closed: bool,
    }
    let mut r = Rd(b);
    if r.take(4) != Some(b"SNSS") || !matches!(r.i32(), Some(1 | 3)) {
        return vec![];
    }
    let mut tabs: BTreeMap<i32, T> = BTreeMap::new();
    let mut dead = HashSet::new();
    while let Some(sz) = r.take(2) {
        let n = u16::from_le_bytes([sz[0], sz[1]]) as usize;
        let Some(c) = r.take(n) else { break };
        let Some((&id, body)) = c.split_first() else { continue };
        let mut q = Rd(body);
        let _ = (|| -> Option<()> {
            match id {
                0 => {
                    let (w, t) = (q.i32()?, q.i32()?);
                    tabs.entry(t).or_default().win = w;
                }
                2 => {
                    let (t, i) = (q.i32()?, q.i32()?);
                    tabs.entry(t).or_default().pos = i;
                }
                6 => {
                    q.i32()?;
                    let (t, i, ul) = (q.i32()?, q.i32()?, q.i32()?);
                    let url = String::from_utf8_lossy(q.padded(ul.try_into().ok()?)?).into_owned();
                    let tl: usize = q.i32()?.try_into().ok()?;
                    let raw = q.padded(tl.checked_mul(2)?)?;
                    let u16s: Vec<u16> = raw.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    tabs.entry(t).or_default().nav.insert(i, (url, String::from_utf16_lossy(&u16s)));
                }
                7 => {
                    let (t, i) = (q.i32()?, q.i32()?);
                    tabs.entry(t).or_default().sel = Some(i);
                }
                12 => {
                    let t = q.i32()?;
                    tabs.entry(t).or_default().pinned = q.take(1)?[0] != 0;
                }
                16 => tabs.entry(q.i32()?).or_default().closed = true,
                17 => {
                    dead.insert(q.i32()?);
                }
                _ => {}
            }
            Some(())
        })();
    }
    let mut v: Vec<_> = tabs.into_values().filter(|t| !t.closed && !dead.contains(&t.win)).collect();
    v.sort_by_key(|t| (t.win, t.pos));
    v.into_iter()
        .filter_map(|t| {
            let (url, title) = t.sel.and_then(|s| t.nav.get(&s)).or_else(|| t.nav.values().last())?.clone();
            web(&url).then_some(OldTab { url, title, pinned: t.pinned })
        })
        .collect()
}

/// (kimlik, en yeni sürüm klasörü, ad)
pub fn extensions(p: &Path) -> Vec<(String, PathBuf, String)> {
    let mut out = vec![];
    for e in fs::read_dir(p.join("Extensions")).into_iter().flatten().flatten() {
        let mut vers: Vec<_> = fs::read_dir(e.path()).into_iter().flatten().flatten().map(|v| v.path()).filter(|v| v.join("manifest.json").is_file()).collect();
        vers.sort_by_key(|v| {
            let n = v.file_name().unwrap_or_default().to_string_lossy().to_string();
            n.split(['.', '_']).map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>()
        });
        let Some(dir) = vers.pop() else { continue };
        let m = json_file(dir.join("manifest.json"));
        if !m["theme"].is_null() || !m["app"].is_null() {
            continue;
        }
        out.push((e.file_name().to_string_lossy().into(), dir.clone(), ext_name(&dir, &m)));
    }
    out
}

pub fn ext_name(dir: &Path, m: &Value) -> String {
    let n = m["name"].as_str().unwrap_or("Uzantı");
    let Some(key) = n.strip_prefix("__MSG_").and_then(|k| k.strip_suffix("__")) else { return n.into() };
    for loc in ["tr", m["default_locale"].as_str().unwrap_or("en"), "en"] {
        let msgs = json_file(dir.join("_locales").join(loc).join("messages.json"));
        if let Some(o) = msgs.as_object() {
            if let Some(v) = o.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).and_then(|(_, v)| v["message"].as_str()) {
                return v.into();
            }
        }
    }
    key.into()
}

/// Paket imza klasörü `_metadata` dışında her şeyi kopyalar (açık uzantı olarak yüklenebilmesi için).
pub fn copy_ext(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            if e.file_name() != "_metadata" {
                copy_ext(&e.path(), &to)?;
            }
        } else {
            fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// `Preferences` dosyasındaki karşılığı olan ayarları uygular; ne değiştiğini döndürür.
pub fn preferences(p: &Path, s: &mut Settings) -> Vec<String> {
    let v = json_file(p.join("Preferences"));
    let mut done = vec![];
    let zoom = |l: f64| (1.2f64.powf(l) * 100.0).round() / 100.0;

    let t = &v["default_search_provider_data"]["template_url_data"];
    if let Some(u) = t["url"].as_str().filter(|u| u.contains("{searchTerms}")) {
        // {google:...} gibi Chromium yer tutucularını temizle
        let mut u = u.replace("{google:baseURL}", "https://www.google.com/").replace("{searchTerms}", "%s");
        while let (Some(a), Some(b)) = (u.find('{'), u.find('}')) {
            if a > b {
                break;
            }
            u.replace_range(a..=b, "");
        }
        if web(&u) {
            s.search_url = u;
            s.search_name = t["short_name"].as_str().unwrap_or("Aktarılan arama").into();
            done.push(format!("Arama motoru: {}", s.search_name));
        }
    }
    if let Some(d) = v["download"]["default_directory"].as_str().filter(|d| Path::new(d).is_dir()) {
        s.download_dir = d.into();
        done.push("İndirme klasörü".into());
    }
    match v["session"]["restore_on_startup"].as_i64() {
        Some(1) => {
            s.on_start = "session".into();
            done.push("Açılış: kaldığım yerden devam".into());
        }
        Some(4 | 5) => {
            s.on_start = "start".into();
            done.push("Açılış: başlangıç sayfası".into());
        }
        _ => {}
    }
    if let Some(b) = v["bookmark_bar"]["show_on_all_tabs"].as_bool() {
        s.bookmarks_bar = b;
        done.push("Yer imleri çubuğu görünürlüğü".into());
    }
    let first = |v: &Value| v.as_object().and_then(|o| o.values().next().cloned());
    let part = &v["partition"];
    if let Some(l) = part["default_zoom_level"].as_f64().or_else(|| first(&part["default_zoom_level"])?.as_f64()) {
        s.default_zoom = zoom(l).clamp(0.3, 3.0);
        done.push("Varsayılan yakınlaştırma".into());
    }
    if let Some(Value::Object(o)) = first(&part["per_host_zoom_levels"]) {
        let mut n = 0;
        for (h, z) in o {
            if let Some(l) = z.as_f64().or_else(|| z["zoom_level"].as_f64()) {
                s.zoom.insert(h.trim_start_matches("www.").into(), zoom(l).clamp(0.3, 3.0));
                n += 1;
            }
        }
        if n > 0 {
            done.push(format!("{n} sitenin yakınlaştırma ayarı"));
        }
    }
    let ex = &v["profile"]["content_settings"]["exceptions"];
    let before = s.permissions.len();
    for (key, kind) in [("notifications", "notifications"), ("geolocation", "geolocation"), ("media_stream_camera", "camera"), ("media_stream_mic", "microphone")] {
        for (pat, e) in ex[key].as_object().into_iter().flatten() {
            let origin = pat.split(',').next().unwrap_or("").to_string();
            let allow = match e["setting"].as_i64() {
                Some(1) => true,
                Some(2) => false,
                _ => continue,
            };
            if web(&origin) && !origin.contains('*') && !s.permissions.iter().any(|x| x.0 == kind && x.1 == origin) {
                s.permissions.push((kind.into(), origin, allow));
            }
        }
    }
    let n = s.permissions.len() - before;
    if n > 0 {
        done.push(format!("{n} site izni"));
    }
    done
}

pub fn import_history(p: &Path, store: &Store) -> usize {
    history(p, |db| {
        let mut st = db.prepare("SELECT url,title,visit_count,last_visit_time/1000000-11644473600 FROM urls WHERE hidden=0")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?;
        let tx = store.db.unchecked_transaction()?;
        let mut n = 0;
        for (u, t, c, at) in rows.flatten().filter(|r| web(&r.0)) {
            n += 1;
            tx.execute(
                "INSERT INTO hist VALUES(?1,?2,?3,?4) ON CONFLICT(url) DO UPDATE SET n=max(n,excluded.n), t=max(t,excluded.t)",
                params![u, t, c.max(1), at.max(0)],
            )?;
        }
        tx.commit()?;
        Ok(n)
    })
    .unwrap_or(0)
}

/// Tarayıcının sakladığı site simgeleri: alan adı → görüntü. 32 piksele en yakın boyut seçilir.
pub fn icons(p: &Path) -> Vec<(String, Vec<u8>)> {
    let tmp = env::temp_dir().join(format!("kizil-icons-{}", std::process::id()));
    if fs::copy(p.join("Favicons"), &tmp).is_err() {
        return vec![];
    }
    let read = || -> rusqlite::Result<BTreeMap<String, Vec<u8>>> {
        let db = Connection::open_with_flags(&tmp, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut st = db.prepare("SELECT m.page_url, b.image_data FROM icon_mapping m JOIN favicon_bitmaps b ON b.icon_id=m.icon_id WHERE length(b.image_data) BETWEEN 60 AND 60000 ORDER BY length(m.page_url), abs(b.width-32)")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))?;
        let mut out = BTreeMap::new();
        for (u, b) in rows.flatten() {
            let h = crate::store::host(&u);
            if !h.is_empty() {
                out.entry(h).or_insert(b);
            }
        }
        Ok(out)
    };
    let r = read().unwrap_or_default();
    let _ = fs::remove_file(&tmp);
    r.into_iter().collect()
}

/// Aynı profil ikinci kez aktarılırsa kopya oluşmaz.
pub fn import_bookmarks(p: &Path, lib: &mut Library) -> (usize, usize) {
    let (dial, marks) = bookmarks(p);
    lib.normalize();
    let mut have = HashSet::new();
    walk(&lib.dial, &mut |n| {
        have.extend(n.url.clone());
    });
    fn fresh(v: Vec<Node>, have: &HashSet<String>, n: &mut usize) -> Vec<Node> {
        v.into_iter()
            .filter_map(|mut x| {
                if let Some(u) = &x.url {
                    if have.contains(u) {
                        return None;
                    }
                    *n += 1;
                    return Some(x);
                }
                x.children = fresh(x.children, have, n);
                (!x.children.is_empty()).then_some(x)
            })
            .collect()
    }
    let (mut nd, mut nm) = (0, 0);
    lib.dial.extend(fresh(dial, &have, &mut nd));
    have.clear();
    walk(&lib.marks, &mut |n| {
        have.extend(n.url.clone());
    });
    for m in fresh(marks, &have, &mut nm) {
        match lib.marks.iter_mut().find(|x| x.name == m.name) {
            Some(x) => x.children.extend(m.children),
            None => lib.marks.push(m),
        }
    }
    lib.normalize();
    (nd, nm)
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
        let mut p = ints(&[tab, idx, url.len() as i32]);
        p.extend(url.as_bytes());
        while p.len() % 4 != 0 {
            p.push(0);
        }
        let t: Vec<u16> = title.encode_utf16().collect();
        p.extend((t.len() as i32).to_le_bytes());
        p.extend(t.iter().flat_map(|c| c.to_le_bytes()));
        while p.len() % 4 != 0 {
            p.push(0);
        }
        let mut b = (p.len() as i32).to_le_bytes().to_vec();
        b.extend(p);
        cmd(6, &b)
    }
    pub fn session() -> Vec<u8> {
        let mut f = b"SNSS".to_vec();
        f.extend(3i32.to_le_bytes());
        f.extend(cmd(0, &ints(&[1, 10])));
        f.extend(cmd(0, &ints(&[1, 11])));
        f.extend(cmd(0, &ints(&[2, 12])));
        f.extend(cmd(2, &ints(&[10, 1])));
        f.extend(cmd(2, &ints(&[11, 0])));
        f.extend(nav(10, 0, "https://eski.com/", "Eski"));
        f.extend(nav(10, 1, "https://yeni.com/a", "Yeni şey"));
        f.extend(nav(10, 2, "https://ileri.com/", "İleri"));
        f.extend(cmd(7, &ints(&[10, 1])));
        f.extend(nav(11, 0, "https://sabit.com/", "Sabit"));
        f.extend(cmd(12, &[11, 0, 0, 0, 1, 0, 0, 0]));
        f.extend(nav(12, 0, "https://kapali.com/", "x"));
        f.extend(cmd(17, &ints(&[2, 0, 0, 0])));
        f.extend(nav(13, 0, "chrome://startpage/", "x"));
        f.extend(nav(14, 0, "https://kapandi.com/", "x"));
        f.extend(cmd(16, &ints(&[14, 0, 0, 0])));
        f.extend([99, 0, 1]); // yarım kalmış son kayıt
        f
    }

    /// Bir tarayıcının dosya düzenini taklit eden örnek profil
    pub fn fixture(root: &Path) -> PathBuf {
        let p = root.join("Ornek Software/Ornek GX Stable/Default");
        let _ = fs::remove_dir_all(root);
        fs::create_dir_all(p.join("Sessions")).unwrap();
        fs::write(p.join("Sessions/Session_13300000000000001"), session()).unwrap();
        fs::write(p.join("Sessions/Session_13300000000000002"), b"SNSS\x03\0\0\0").unwrap();
        let u = |n: &str, u: &str| json!({"type":"url","name":n,"url":u});
        fs::write(p.join("Bookmarks"), json!({"roots":{
            "bookmark_bar":{"type":"folder","name":"Bookmarks bar","children":[u("Rust","https://www.rust-lang.org/"),
                {"type":"folder","name":"Oyun","children":[u("Steam","https://store.steampowered.com/")]}]},
            "other":{"type":"folder","name":"Other","children":[]},
            "custom_root":{
                "speedDial":{"type":"folder","name":"Speed Dials","children":[u("YouTube","https://www.youtube.com/"),u("GitHub","https://github.com/"),
                    {"type":"folder","name":"Haber","children":[u("NTV","https://www.ntv.com.tr/")]}]},
                "trash":{"type":"folder","name":"Trash","children":[u("çöp","https://cop.com/")]},
                "unsorted":{"type":"folder","name":"Unsorted","children":[u("Wiki","https://tr.wikipedia.org/"),u("js","javascript:alert(1)")]}}}}).to_string()).unwrap();
        fs::write(p.join("Preferences"), json!({
            "default_search_provider_data":{"template_url_data":{"short_name":"Yandex","url":"https://yandex.com.tr/search/?text={searchTerms}&{google:RLZ}x=1"}},
            "session":{"restore_on_startup":1},"bookmark_bar":{"show_on_all_tabs":true},
            "download":{"default_directory":root.to_string_lossy()},
            "partition":{"per_host_zoom_levels":{"x":{"www.site.com":{"zoom_level":1.0}}},"default_zoom_level":{"x":0.0}},
            "profile":{"content_settings":{"exceptions":{"notifications":{"https://a.com:443,*":{"setting":2},"https://b.com:443,*":{"setting":1},"https://[*.]c.com:443,*":{"setting":1}}}}}
        }).to_string()).unwrap();
        let db = Connection::open(p.join("History")).unwrap();
        db.execute_batch("CREATE TABLE urls(id INTEGER PRIMARY KEY,url,title,visit_count,typed_count,last_visit_time,hidden);
            INSERT INTO urls VALUES(1,'https://github.com/rust','Rust',7,1,13380000000000000,0),(2,'https://gizli.com/','x',1,1,1,1),(3,'chrome://x','x',1,1,1,0);").unwrap();
        let db = Connection::open(p.join("Favicons")).unwrap();
        db.execute_batch("CREATE TABLE icon_mapping(id INTEGER PRIMARY KEY,page_url,icon_id); CREATE TABLE favicon_bitmaps(id INTEGER PRIMARY KEY,icon_id,image_data,width);
            INSERT INTO icon_mapping VALUES(1,'https://github.com/a/b',1),(2,'https://www.youtube.com/',2);").unwrap();
        for (icon, w) in [(1, 16), (1, 32), (2, 32)] {
            let png: &[u8] = if icon == 1 { include_bytes!("../assets/test-dark.png") } else { include_bytes!("../assets/test-red.png") };
            db.execute("INSERT INTO favicon_bitmaps(icon_id,image_data,width) VALUES(?1,?2,?3)", params![icon, png, w]).unwrap();
        }
        for v in ["1.9.0_0", "1.10.0_0"] {
            let e = p.join("Extensions/abcdefgh").join(v);
            fs::create_dir_all(e.join("_locales/en")).unwrap();
            fs::create_dir_all(e.join("_metadata")).unwrap();
            fs::write(e.join("manifest.json"), json!({"name":"__MSG_appName__","default_locale":"en","version":v}).to_string()).unwrap();
            fs::write(e.join("_locales/en/messages.json"), r#"{"appname":{"message":"Engelleyici"}}"#).unwrap();
        }
        p
    }

    #[test]
    fn whole_profile() {
        let root = env::temp_dir().join("kizil-test-profil");
        let p = fixture(&root);
        let found = scan(Some(root.join("Ornek Software/Ornek GX Stable").to_str().unwrap()));
        assert_eq!(found.len(), 1);
        // Klasör adı verilmeden de dosya düzeninden bulunur
        assert_eq!(nearby(&root).iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Ornek GX"]);
        let f = &found[0];
        assert_eq!((f.bookmarks, f.dial, f.history, f.tabs, f.extensions), (3, 3, 2, 2, 1));

        let tabs = open_tabs(&p);
        assert_eq!(tabs[0], OldTab { url: "https://sabit.com/".into(), title: "Sabit".into(), pinned: true });
        assert_eq!(tabs[1].url, "https://yeni.com/a");
        assert_eq!(tabs[1].title, "Yeni şey");

        let mut lib = Library::default();
        assert_eq!(import_bookmarks(&p, &mut lib), (3, 3));
        assert_eq!(import_bookmarks(&p, &mut lib), (0, 0));
        assert_eq!(lib.dial.len(), 3);
        assert!(lib.is_marked("https://www.rust-lang.org/") && !lib.is_marked("https://cop.com/"));

        let mut s = Settings::default();
        preferences(&p, &mut s);
        assert_eq!(s.search_url, "https://yandex.com.tr/search/?text=%s&x=1");
        assert_eq!(s.zoom["site.com"], 1.2);
        assert!(s.bookmarks_bar);
        assert_eq!(s.permissions.len(), 2);

        let st = Store::init(root.clone(), Connection::open_in_memory().unwrap()).unwrap();
        assert_eq!(import_history(&p, &st), 1);
        assert_eq!(st.search("rust", true, 5)[0]["t"], 13380000000i64 - 11644473600);

        let ic = icons(&p);
        assert_eq!(ic.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["github.com", "youtube.com"]);
        assert!(st.set_icon(&ic[0].0, &ic[0].1) && !st.set_icon(&ic[0].0, &ic[0].1));
        let ex = extensions(&p);
        assert_eq!(ex[0].2, "Engelleyici");
        assert!(ex[0].1.ends_with("1.10.0_0"));
        copy_ext(&ex[0].1, &root.join("out")).unwrap();
        assert!(root.join("out/manifest.json").exists() && !root.join("out/_metadata").exists());
    }
    #[test]
    fn garbage() {
        assert!(parse_snss(b"").is_empty() && parse_snss(b"SNSS\x03\0\0\0\xff\xffx").is_empty());
        let mut s = session();
        for i in 8..s.len() {
            s[i] ^= 0x5a;
            parse_snss(&s);
            s[i] ^= 0x5a;
        }
    }
}
