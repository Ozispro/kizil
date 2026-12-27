// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ayarlar, yer imleri, geçmiş ve oturum (tek JSON dosyası). Çerezler (hatir.rs) ve parolalar (vault.rs) burada durmaz.
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

/// Açık programın kapı numarası ve anahtarı
const OPEN: &str = "acik.txt";

pub struct Store {
    dir: PathBuf,
    pub v: Value,
    /// Bu açılışta değişen varsayılanlar; kullanıcıya bir kez söylenir
    pub moved: Option<&'static str>,
}
/// Varsayılan arama motoru. DuckDuckGo okul ağlarında engellendiği için Google
pub const SEARCH: &str = "google";
/// Şifreli DNS kapalı gelir; siteler bilgisayarın kendi DNS'iyle açılır
pub const DNS: &str = "system";
pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}
fn base() -> PathBuf {
    let b = if cfg!(windows) { std::env::var_os("LOCALAPPDATA").map(PathBuf::from) } else if cfg!(target_os = "macos") { Some(home().join("Library/Application Support")) } else { Some(home().join(".local/share")) };
    b.unwrap_or_else(std::env::temp_dir)
}
pub fn data() -> PathBuf {
    std::env::var_os("KIZIL_DATA").map_or_else(|| base().join(crate::surum::data()), PathBuf::from)
}
/// İndirme klasörü. Linux'ta adı dile göre değişir (Pardus'ta "İndirilenler"), ayar dosyasından okunur.
pub fn downloads() -> PathBuf {
    if cfg!(target_os = "linux") {
        let conf = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home().join(".config"), PathBuf::from).join("user-dirs.dirs");
        let t = fs::read_to_string(conf).unwrap_or_default();
        if let Some(p) = t.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR=")) {
            let p = p.trim_matches('"');
            let p = p.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(p), |r| home().join(r));
            if p.is_absolute() && p != home() { return p }
        }
    }
    home().join("Downloads")
}
/// Klasörde kullanılmayan bir ad: "dosya (1).pdf"
pub fn unused(dir: &std::path::Path, name: &str) -> PathBuf {
    let (stem, ext) = name.rsplit_once('.').map_or((name.to_string(), String::new()), |(s, e)| (s.into(), format!(".{e}")));
    let mut path = dir.join(name);
    for n in 1..1000 {
        if !path.exists() { break }
        path = dir.join(format!("{stem} ({n}){ext}"));
    }
    path
}
/// Hata kaydı (`hata.txt`); 200 KB'ı geçince baştan başlar
pub fn log(m: &str) {
    use std::io::Write;
    if cfg!(feature = "cek") { eprintln!("{m}") }
    let p = data().join("hata.txt");
    let big = fs::metadata(&p).is_ok_and(|m| m.len() > 200_000);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(!big).write(true).truncate(big).open(p) {
        let _ = writeln!(f, "{} {m}", crate::VERSION);
    }
}
/// Program zaten açıksa adresi ona iletir; ikinci bir pencere aynı veri dosyasını bozardı.
pub fn pass(url: &str) -> bool {
    use std::{io::{Read, Write}, net::{SocketAddr, TcpStream}, time::Duration};
    let go = || {
        let t = fs::read_to_string(data().join(OPEN)).ok()?;
        let (port, key) = t.split_once(' ')?;
        let mut c = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port.parse().ok()?)), Duration::from_millis(300)).ok()?;
        c.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
        c.write_all(format!("{key} {}\n", url.replace('\n', "")).as_bytes()).ok()?;
        let mut b = [0; 2];
        c.read_exact(&mut b).ok()?;
        (&b == b"ok").then_some(())
    };
    go().is_some()
}
/// Sonradan açılan Kızıl'ların adreslerini dinler. Yalnızca bu bilgisayardan ve dosyadaki anahtarla konuşulur.
pub fn listen(rt: &tokio::runtime::Handle, f: impl Fn(String) + Send + 'static) {
    use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener, time::{sleep, timeout, Duration}};
    let mut k = [0u8; 16];
    if ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).is_err() { return }
    let key: String = k.iter().map(|b| format!("{b:02x}")).collect();
    rt.spawn(async move {
        let Ok(l) = TcpListener::bind(("127.0.0.1", 0)).await else { return };
        let Ok(at) = l.local_addr() else { return };
        let mut o = fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        let p = data().join(OPEN);
        let _ = fs::remove_file(&p);
        if o.open(p).and_then(|mut f| std::io::Write::write_all(&mut f, format!("{} {key}", at.port()).as_bytes())).is_err() { return }
        loop {
            let Ok((mut c, _)) = l.accept().await else { sleep(Duration::from_secs(1)).await; continue };
            let mut b = vec![];
            let _ = timeout(Duration::from_secs(1), async {
                let mut t = [0u8; 2048];
                while b.len() < 20_000 && !b.ends_with(b"\n") {
                    match c.read(&mut t).await { Ok(n) if n > 0 => b.extend_from_slice(&t[..n]), _ => break }
                }
            }).await;
            if let Some(u) = String::from_utf8_lossy(&b).strip_prefix(&key) {
                let _ = c.write_all(b"ok").await;
                f(u.trim().to_string());
            }
        }
    });
}
/// Kapanırken dinleme adresi silinir
pub fn closed() {
    let _ = fs::remove_file(data().join(OPEN));
}
impl Store {
    pub fn open() -> Self {
        let dir = data();
        let _ = fs::create_dir_all(&dir);
        let v = fs::read(dir.join("kizil.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        let mut s = Self { dir, v, moved: None };
        // İlk açılışta öteki Kızıl'ın hızlı erişimi ve yer imleri alınır
        let fresh = s.v.get("marks").is_none();
        if fresh {
            let lib: Value = fs::read(base().join("Kizil").join("bookmarks.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            let mut out = vec![];
            fn walk(v: &Value, out: &mut Vec<Value>) {
                for n in v.as_array().into_iter().flatten() {
                    if let Some(u) = n["url"].as_str().filter(|u| u.starts_with("http")) {
                        if out.len() < 3000 && !out.iter().any(|o| o[0] == u) {
                            out.push(json!([u, n["name"].as_str().unwrap_or(u)]));
                        }
                    }
                    walk(&n["children"], out);
                }
            }
            walk(&lib["dial"], &mut out);
            walk(&lib["marks"], &mut out);
            if out.is_empty() {
out = [["https://www.youtube.com/", "YouTube"], ["https://www.google.com/", "Google"], ["https://mail.google.com/", "Gmail"], ["https://web.whatsapp.com/", "WhatsApp"], ["https://www.instagram.com/", "Instagram"], ["https://tr.wikipedia.org/wiki/Anasayfa", "Vikipedi"], ["https://phet.colorado.edu/tr/", "PhET"], ["https://github.com/Ozispro/kizil", "Kızıl"]].iter().map(|x| json!(x)).collect();
            }
            s.v["marks"] = json!(out);
        }
        s.renew();
        s.tube();
        s.moved = match (s.settle("arama_kaydi", "search", "ddg"), s.settle("dns_kaydi", "dns", "cloudflare")) {
            _ if fresh => None,
            (true, true) => Some("Arama motoru artık Google, şifreli DNS kapalı. Ayarlar'dan değiştirebilirsin"),
            (true, false) => Some("Arama motoru artık Google. Ayarlar'dan değiştirebilirsin"),
            (false, true) => Some("Şifreli DNS artık kapalı geliyor. Ayarlar'dan açabilirsin"),
            _ => None,
        };
        s
    }
    pub fn save(&self) {
        let t = self.dir.join("kizil.json.yeni");
        // Önce yanına yaz, sonra değiştir: elektrik kesilse de eski dosya bozulmaz
        if fs::write(&t, self.v.to_string()).is_ok() {
            let _ = fs::rename(&t, self.dir.join("kizil.json"));
        }
    }
    pub fn str(&self, k: &str, d: &str) -> String {
        self.v[k].as_str().unwrap_or(d).to_string()
    }
    pub fn on(&self, k: &str, d: bool) -> bool {
        self.v[k].as_bool().unwrap_or(d)
    }
    /// Site için seçilen motor: "own" ya da "web"
    pub fn engine(&self, site: &str) -> Option<&str> {
        self.v["sites"][site].as_str()
    }
    pub fn set_engine(&mut self, site: &str, e: Option<&str>) {
        if !self.v["sites"].is_object() { self.v["sites"] = json!({}) }
        if let Some(m) = self.v["sites"].as_object_mut() {
            match e { Some(e) if m.len() < 1000 => { m.insert(site.into(), json!(e)); } _ => { m.remove(site); } }
        }
    }
    /// 0.4.0, kendiliğinden geçtiği siteleri kullanıcının seçimi gibi kalıcı yazıyordu; motor artık daha çok siteyi
    /// açtığı için o kayıtlar bir kez silinir
    fn renew(&mut self) {
        if self.v["motor_kaydi"] == 2 { return }
        if let Some(m) = self.v["sites"].as_object_mut() { m.retain(|_, v| v != "web") }
        self.v["motor_kaydi"] = json!(2);
    }
    pub fn search(&self) -> String { self.str("search", SEARCH) }
    pub fn dns(&self) -> String { self.str("dns", DNS) }
    /// Varsayılanı değişen ayar (0.4.7'de arama motoru, sonra DNS). Eski sürümler, Ayarlar'da ne değiştirilirse değiştirilsin
    /// eski varsayılanı (`old`) da seçilmiş gibi yazıyordu. O kayıt bir kez silinir; başka bir seçime dokunulmaz. Değiştiyse true
    fn settle(&mut self, mark: &str, k: &str, old: &str) -> bool {
        if self.v[mark] == 1 { return false }
        self.v[mark] = json!(1);
        if self.v[k].as_str().is_some_and(|x| x != old) { return false }
        if let Some(m) = self.v.as_object_mut() { m.remove(k); }
        true
    }
    /// 0.4.x takılan videoda YouTube'u öteki motora kendiliğinden yazıyordu; artık KızılFire'da açılır. Bir kez silinir,
    /// kullanıcının sonradan seçtiği motor kalır
    fn tube(&mut self) {
        if self.v["youtube_kaydi"] == 1 { return }
        self.v["youtube_kaydi"] = json!(1);
        for k in ["youtube.com", "youtube-nocookie.com", "youtu.be"] { if self.engine(k).as_deref() == Some("web") { self.set_engine(k, None) } }
    }
    /// (adres, ad)
    pub fn list(&self, k: &str) -> Vec<(String, String)> {
        self.v[k].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_str().unwrap_or("").to_string()))).collect()
    }
    pub fn marked(&self, u: &str) -> bool {
        self.v["marks"].as_array().is_some_and(|l| l.iter().any(|x| x[0] == u))
    }
    pub fn mark(&mut self, u: &str, name: &str) -> bool {
        let on = !self.marked(u);
        if let Some(l) = self.v["marks"].as_array_mut() {
            if on { l.push(json!([u, name])) } else { l.retain(|x| x[0] != u) }
        }
        self.save();
        on
    }
    /// Yer imleri, favoriler (kalpliler) başta: (adres, ad, favori mi)
    pub fn marks(&self) -> Vec<(String, String, bool)> {
        let mut l: Vec<_> = self.v["marks"].as_array().into_iter().flatten().filter_map(|x| Some((x[0].as_str()?.to_string(), x[1].as_str().unwrap_or("").to_string(), x[2] == true))).collect();
        l.sort_by_key(|x| !x.2);
        l
    }
    pub fn loved(&self, u: &str) -> bool {
        self.v["marks"].as_array().is_some_and(|l| l.iter().any(|x| x[0] == u && x[2] == true))
    }
    /// Kalbi açar ya da kapatır. Yer iminde olmayan sayfa önce oraya eklenir; kalp kalkınca yer imi durur
    pub fn love(&mut self, u: &str, name: &str) -> bool {
        let on = !self.loved(u);
        if !self.marked(u) { self.mark(u, name); }
        if let Some(x) = self.v["marks"].as_array_mut().and_then(|l| l.iter_mut().find(|x| x[0] == u)) { *x = if on { json!([u, x[1], true]) } else { json!([u, x[1]]) } }
        self.save();
        on
    }
    /// Başka tarayıcıdan gelenleri var olanların arkasına ekler; kaç yeni kayıt geldiğini döndürür
    pub fn merge(&mut self, k: &str, l: Vec<(String, String)>, max: usize) -> usize {
        let old = self.list(k);
        let mut seen: std::collections::HashSet<&str> = old.iter().map(|x| x.0.as_str()).collect();
        let new: Vec<Value> = l.iter().filter(|x| seen.insert(&x.0)).take(max.saturating_sub(old.len())).map(|(u, n)| json!([u, n])).collect();
        if !self.v[k].is_array() { self.v[k] = json!([]) }
        let n = new.len();
        if let Some(a) = self.v[k].as_array_mut() { a.extend(new) }
        n
    }
    pub fn visit(&mut self, u: &str, name: &str) {
        if !self.on("history", true) || !u.starts_with("http") {
            return;
        }
        if !self.v["visits"].is_array() {
            self.v["visits"] = json!([]);
        }
        if let Some(l) = self.v["visits"].as_array_mut() {
            l.retain(|x| x[0] != u);
            l.insert(0, json!([u, name]));
            l.truncate(1500);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hearts_come_first() {
        let dir = std::env::temp_dir().join(format!("kizil-kalp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Store { dir: dir.clone(), v: json!({"marks": [["a", "A"], ["b", "B"]]}), moved: None };
        let names = |s: &Store| s.marks().iter().map(|m| format!("{}{}", m.0, if m.2 { "*" } else { "" })).collect::<Vec<_>>().join(" ");
        assert!(s.love("b", "") && s.love("c", "C") && s.marked("c"));
        assert_eq!(names(&s), "b* c* a");
        // Kalp kalkınca adıyla birlikte yer iminde kalır, yıldız kalkınca ikisi de gider
        assert!(!s.love("b", "") && s.marked("b") && s.list("marks")[1].1 == "B");
        assert!(!s.mark("c", "") && !s.loved("c"));
        assert_eq!(names(&s), "a b");
        let _ = std::fs::remove_dir_all(dir);
    }
    /// Eski varsayılan bir kez değişir; seçilmiş motor ve sonradan yeniden seçilen DuckDuckGo korunur
    #[test]
    fn search_default() {
        let at = |v: Value| Store { dir: PathBuf::new(), v, moved: None };
        for (v, w, told) in [(json!({}), "google", true), (json!({"search": "ddg"}), "google", true), (json!({"search": "mojeek"}), "mojeek", false), (json!({"search": "google"}), "google", false)] {
            let mut s = at(v);
            assert_eq!((s.settle("arama_kaydi", "search", "ddg"), s.search().as_str()), (told, w));
            s.v["search"] = json!("ddg");
            assert_eq!((s.settle("arama_kaydi", "search", "ddg"), s.search().as_str()), (false, "ddg"));
        }
    }
    #[test]
    fn dns_default() {
        for (v, w, told) in [(json!({}), "system", true), (json!({"dns": "cloudflare"}), "system", true), (json!({"dns": "adguard"}), "adguard", false), (json!({"dns": "system"}), "system", false)] {
            let mut s = Store { dir: PathBuf::new(), v, moved: None };
            assert_eq!((s.settle("dns_kaydi", "dns", "cloudflare"), s.dns().as_str()), (told, w));
            s.v["dns"] = json!("cloudflare");
            assert_eq!((s.settle("dns_kaydi", "dns", "cloudflare"), s.dns().as_str()), (false, "cloudflare"), "sonradan açılan DNS açık kalır");
        }
    }
}
