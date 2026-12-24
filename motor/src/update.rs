// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Güncelleme: GitHub'daki son sürüme bakar, kullanıcı isterse dosyayı indirir, doğrular ve programın yerine koyar.
//! Windows'ta kurulum kendiliğindendir; ötekilerde yalnızca haber verilir (.deb için yönetici izni gerekir).
use crate::net::{Kind, Net, Req};
use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
    time::Duration,
};
use tokio::{sync::Notify, time::timeout};
use url::Url;

const API: &str = "https://api.github.com/repos/Ozispro/kizil/releases/latest";
const FILES: &str = "https://github.com/Ozispro/kizil/releases/download";
/// Yayındaki dosyalardan bu sürüme ait olanın adının sonu. TYPHOON yalnızca TYPHOON'a güncellenir
const END: &str = if crate::surum::TYPHOON { "Pardus-TYPHOON.deb" } else if cfg!(windows) { "Windows.exe" } else if cfg!(target_os = "macos") { "Mac.zip" } else { "Pardus.deb" };
/// Program dosyası bundan büyük olamaz
const MAX: u64 = 300 << 20;

type Ver = [u32; 3];

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Daha yeni sürüm yok
    Latest,
    /// Yeni sürüm var; kullanıcı isterse kurulur
    Offer(String),
    /// İniyor (yüzde)
    Load(String, u64),
    /// Yeni sürüm yerine kondu; yeniden başlatınca açılır
    Ready(String),
    /// Yeni sürüm var ama elle kurulmalı
    Manual(String),
    Failed(String),
}

/// Ayar penceresiyle arka plandaki iş arasında ortak
#[derive(Default)]
pub struct Switch {
    pub on: AtomicBool,
    now: Notify,
    install: AtomicBool,
}
impl Switch {
    /// "Şimdi denetle"
    pub fn check(&self) {
        self.now.notify_one();
    }
    /// Kullanıcı "Yükle" dedi
    pub fn install(&self) {
        self.install.store(true, Relaxed);
        self.now.notify_one();
    }
}

#[derive(Debug, PartialEq)]
struct Release { ver: Ver, name: String, size: u64, sha: String }

fn version(s: &str) -> Option<Ver> {
    let mut p = s.split('.').map(|n| n.parse().ok().filter(|_| n.bytes().all(|b| b.is_ascii_digit())));
    let v = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(v)
}
fn show(v: Ver) -> String {
    format!("{}.{}.{}", v[0], v[1], v[2])
}
/// Yeni sürümün sayfası; TYPHOON'da doğrudan kendi paketi, yanlışlıkla öteki kurulmasın
pub fn page(ver: &str) -> String {
    if crate::surum::TYPHOON { return format!("{FILES}/v{ver}/Kizil-V.{ver}-{END}") }
    format!("https://github.com/Ozispro/kizil/releases/tag/v{ver}")
}

/// GitHub yanıtındaki sürüm `have`den yeniyse onu verir. Dosya henüz yüklenmemişse hata döner, sonra yeniden bakılır.
fn newer(v: &Value, have: Ver) -> Result<Option<Release>, String> {
    let ver = v["tag_name"].as_str().and_then(|t| version(t.strip_prefix('v')?)).ok_or("GitHub yanıtı anlaşılamadı")?;
    if ver <= have || v["draft"] == true || v["prerelease"] == true { return Ok(None) }
    let name = format!("Kizil-V.{}-{END}", show(ver));
    let a = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name.as_str() && a["state"] == "uploaded").ok_or("yeni sürümün dosyası henüz hazır değil")?;
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("yeni sürümün doğrulama kodu yok")?;
    let size = a["size"].as_u64().filter(|n| (1..=MAX).contains(n)).ok_or("yeni sürümün boyutu geçersiz")?;
    Ok(Some(Release { ver, name, size, sha: sha.to_ascii_lowercase() }))
}

/// "Kizil.exe" → "Kizil.exe.yeni"
fn beside(exe: &Path, end: &str) -> PathBuf {
    let mut n = exe.as_os_str().to_owned();
    n.push(end);
    n.into()
}
/// Virüs programı dosyayı bir an kilitleyebilir; kısa aralıklarla yeniden denenir
fn rename(a: &Path, b: &Path) -> io::Result<()> {
    let mut r = fs::rename(a, b);
    for _ in 0..8 {
        if r.is_ok() { break }
        std::thread::sleep(Duration::from_millis(250));
        r = fs::rename(a, b);
    }
    r
}
/// Yeni dosyayı programın yerine koyar. Windows çalışan dosyayı sildirmez ama adını değiştirtir.
/// `running`: `exe` şu an çalışan dosya mı (aynı oturumda ikinci güncellemede değildir)
fn swap(exe: &Path, running: bool) -> io::Result<()> {
    let new = beside(exe, ".yeni");
    if !running { return rename(&new, exe) }
    let old = beside(exe, ".eski");
    let _ = fs::remove_file(&old);
    rename(exe, &old)?;
    rename(&new, exe).inspect_err(|_| {
        // Program dosyasız kalmasın
        let _ = rename(&old, exe);
    })
}
fn genuine(p: &Path, r: &Release) -> io::Result<bool> {
    let b = fs::read(p)?;
    let sum: String = ring::digest::digest(&ring::digest::SHA256, &b).as_ref().iter().map(|b| format!("{b:02x}")).collect();
    Ok(b.len() as u64 == r.size && sum == r.sha)
}

struct Job {
    net: Arc<Net>,
    api: String,
    files: String,
    /// Kendiliğinden değiştirilecek program dosyası; None ise yalnızca haber verilir
    exe: Option<PathBuf>,
    /// Yerinde duran sürüm
    have: Ver,
    swapped: bool,
}
impl Job {
    /// Yalnızca bakar, bir şey indirmez
    async fn check(&self) -> News {
        match self.find().await { Ok(Ok((_, r, _))) => News::Offer(show(r.ver)), Ok(Err(n)) => n, Err(e) => News::Failed(e) }
    }
    /// Kurulabilecek yeni sürümü bulur (program dosyası, sürüm, geçici dosya); yoksa haberi verir
    async fn find(&self) -> Result<Result<(PathBuf, Release, PathBuf), News>, String> {
        let url = |s: &str| Url::parse(s).map_err(|e| e.to_string());
        // Fetch türü çerez göndermez: GitHub oturumu açıksa bile istek kimliksizdir
        let ask = Req::new(url(&self.api)?, Kind::Fetch, None);
        let host = ask.url.host_str().map(String::from);
        let r = self.net.get(ask).await?;
        if r.status != 200 { return Err(format!("GitHub {} yanıtı verdi", r.status)) }
        if r.url.scheme() != "https" || r.url.host_str().map(String::from) != host { return Err("yanıt başka adresten geldi".into()) }
        let v: Value = serde_json::from_slice(&r.body).map_err(|_| "GitHub yanıtı anlaşılamadı")?;
        let Some(new) = newer(&v, self.have)? else {
            return Ok(Err(if self.swapped { News::Ready(show(self.have)) } else { News::Latest }));
        };
        let ver = show(new.ver);
        let Some(exe) = self.exe.clone() else { return Ok(Err(News::Manual(ver))) };
        let part = beside(&exe, ".yeni");
        // Program yönetici izni isteyen bir klasördeyse elle kurulur
        if let Err(e) = fs::File::create(&part) {
            crate::store::log(&format!("güncelleme: klasöre yazılamıyor: {e}"));
            return Ok(Err(News::Manual(ver)));
        }
        let _ = fs::remove_file(&part);
        Ok(Ok((exe, new, part)))
    }
    async fn install(&mut self, tell: &(dyn Fn(News) + Send + Sync)) -> News {
        self.run(tell).await.unwrap_or_else(News::Failed)
    }
    async fn run(&mut self, tell: &(dyn Fn(News) + Send + Sync)) -> Result<News, String> {
        // Soru ekranda beklerken dosyalar değişmiş olabilir; bilgi yeniden alınır
        let (exe, new, part) = match self.find().await? { Ok(x) => x, Err(n) => return Ok(n) };
        let ver = show(new.ver);
        tell(News::Load(ver.clone(), 0));
        let from = Req::new(Url::parse(&format!("{}/v{ver}/{}", self.files, new.name)).map_err(|e| e.to_string())?, Kind::Page, None);
        let size = new.size;
        let last = AtomicU64::new(0);
        let got = timeout(Duration::from_secs(1800), self.net.save(from, &part, |n, _| {
            let p = n * 100 / size;
            if last.swap(p, Relaxed) != p { tell(News::Load(ver.clone(), p.min(100))) }
            n <= size
        })).await.unwrap_or_else(|_| Err("indirme çok uzun sürdü".into()));
        let running = !self.swapped;
        let end = match got {
            Err(e) => Err(e),
            Ok(_) => tokio::task::spawn_blocking(move || {
                let part = beside(&exe, ".yeni");
                let bad = |e: io::Error| format!("dosya yerine konamadı: {e}");
                if !genuine(&part, &new).map_err(bad)? { return Err("indirilen dosya doğrulanamadı, kurulmadı".to_string()) }
                fs::OpenOptions::new().write(true).open(&part).and_then(|f| f.sync_all()).map_err(bad)?;
                swap(&exe, running).map_err(bad)
            }).await.unwrap_or_else(|e| Err(e.to_string())),
        };
        if let Err(e) = end {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
        (self.have, self.swapped) = (version(&ver).unwrap_or(self.have), true);
        Ok(News::Ready(ver))
    }
}

/// Güncellenecek program dosyası. Geliştirme derlemesi (cargo klasörü) değiştirilmez.
pub fn exe() -> Option<PathBuf> {
    std::env::current_exe().ok().filter(|p| cfg!(all(windows, target_arch = "x86_64")) && !cfg!(debug_assertions) && !p.with_file_name(".cargo-lock").exists())
}

/// Açılıştan biraz sonra ve 6 saatte bir bakar. `f(haber, kullanıcı mı istedi)`
pub fn start(rt: &tokio::runtime::Handle, net: Arc<Net>, sw: Arc<Switch>, f: impl Fn(News, bool) + Send + Sync + 'static) {
    let exe = exe();
    let Some(have) = version(env!("CARGO_PKG_VERSION")) else { return };
    rt.spawn(async move {
        let mut wait = Duration::from_secs(12);
        let mut job = Job { net, api: API.into(), files: FILES.into(), exe, have, swapped: false };
        let mut first = true;
        loop {
            let asked = timeout(wait, sw.now.notified()).await.is_ok();
            // Yeni sürüm açılıp çalıştığına göre eskisi silinebilir
            if let Some(x) = job.exe.as_ref().filter(|_| std::mem::take(&mut first)) {
                for end in [".eski", ".yeni"] { let _ = fs::remove_file(beside(x, end)); }
            }
            wait = Duration::from_secs(6 * 3600);
            let install = sw.install.swap(false, Relaxed);
            if !asked && !sw.on.load(Relaxed) { continue }
            let n = if install { job.install(&|n| f(n, true)).await } else { job.check().await };
            if let News::Failed(e) = &n {
                wait = Duration::from_secs(3600);
                crate::store::log(&format!("güncelleme: {e}"));
            }
            f(n, asked);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{io::{Read, Write}, process::Command};
    use tokio_rustls::rustls;

    fn hex(b: &[u8]) -> String {
        ring::digest::digest(&ring::digest::SHA256, b).as_ref().iter().map(|b| format!("{b:02x}")).collect()
    }
    fn reply(ver: &str, body: &[u8]) -> Value {
        json!({ "tag_name": format!("v{ver}"), "draft": false, "prerelease": false, "assets": [{ "name": format!("Kizil-V.{ver}-{END}"), "state": "uploaded", "size": body.len(), "digest": format!("sha256:{}", hex(body)) }] })
    }
    fn folder(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kizil-guncelle-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn versions() {
        assert_eq!(version("0.4.10"), Some([0, 4, 10]));
        for t in ["", "0.4", "0.4.1.2", "0.4.x", "0.+4.1", "-1.0.0"] { assert_eq!(version(t), None, "{t}") }
        let v = reply("0.4.10", b"abc");
        assert_eq!(newer(&v, [0, 4, 9]).unwrap().unwrap().ver, [0, 4, 10]);
        assert_eq!(newer(&v, [0, 4, 10]), Ok(None));
        assert_eq!(newer(&v, [0, 5, 0]), Ok(None), "eski sürüme dönülmez");
        for (k, x) in [("state", json!("starter")), ("digest", Value::Null), ("digest", json!("sha256:12")), ("size", json!(MAX + 1)), ("name", json!("baska.exe"))] {
            let mut b = v.clone();
            b["assets"][0][k] = x;
            assert!(newer(&b, [0, 4, 0]).is_err(), "{k}");
        }
        let mut b = v.clone();
        b["prerelease"] = json!(true);
        assert_eq!(newer(&b, [0, 4, 0]), Ok(None));
        assert!(newer(&json!({"message": "rate limit"}), [0, 4, 0]).is_err());
    }

    /// Denetim, indirme, doğrulama ve yerine koyma: yerel TLS sunucusuyla baştan sona
    #[test]
    fn whole_way() {
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let cert = ck.cert.der().clone();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let cfg = Arc::new(rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert.clone()], key).unwrap());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || for s in l.incoming() {
            let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(cfg.clone()).unwrap(), s.unwrap());
            let mut b = [0; 4096];
            let Ok(n) = t.read(&mut b) else { continue };
            let q = String::from_utf8_lossy(&b[..n]).into_owned();
            let path = q.split(' ').nth(1).unwrap_or("");
            let body = match path {
                "/iyi" => reply("9.0.1", b"yeni program").to_string().into_bytes(),
                "/sonraki" => reply("9.0.2", b"daha yeni").to_string().into_bytes(),
                // Duyurulan koda uymayan dosya
                "/sahte" => reply("9.0.3", b"gercek").to_string().into_bytes(),
                x if x.starts_with("/v9.0.1/Kizil-V.9.0.1-") => b"yeni program".to_vec(),
                x if x.starts_with("/v9.0.2/") => b"daha yeni".to_vec(),
                x if x.starts_with("/v9.0.3/") => b"sahte!".to_vec(),
                _ => vec![],
            };
            let _ = t.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).and_then(|_| t.write_all(&body));
            t.conn.send_close_notify();
            let _ = t.flush();
        });
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert).unwrap();
        let at = format!("https://localhost:{p}");
        let d = folder("yol");
        let exe = d.join("Kizil.exe");
        fs::write(&exe, "eski program").unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut j = Job { net: Net::with_roots("system", roots), api: format!("{at}/sahte"), files: at.clone(), exe: Some(exe.clone()), have: [0, 4, 1], swapped: false };
        let go = |j: &mut Job, a: &str| { j.api = format!("{at}/{a}"); rt.block_on(j.install(&|_| {})) };
        assert!(matches!(go(&mut j, "sahte"), News::Failed(e) if e.contains("doğrulanamadı")));
        assert_eq!(fs::read(&exe).unwrap(), b"eski program");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "sahte dosya silinir");
        // Sormadan hiçbir şey inmez
        j.api = format!("{at}/iyi");
        assert_eq!(rt.block_on(j.check()), News::Offer("9.0.1".into()));
        assert_eq!((fs::read(&exe).unwrap(), fs::read_dir(&d).unwrap().count()), (b"eski program".to_vec(), 1));
        assert_eq!(go(&mut j, "iyi"), News::Ready("9.0.1".into()));
        assert_eq!(fs::read(&exe).unwrap(), b"yeni program");
        assert_eq!(fs::read(beside(&exe, ".eski")).unwrap(), b"eski program");
        assert_eq!(go(&mut j, "iyi"), News::Ready("9.0.1".into()), "ikinci kez indirilmez");
        assert_eq!(go(&mut j, "sonraki"), News::Ready("9.0.2".into()));
        assert_eq!(fs::read(&exe).unwrap(), b"daha yeni");
        assert_eq!(fs::read(beside(&exe, ".eski")).unwrap(), b"eski program");
        // Yazılamayan klasör ve Linux/macOS: yalnızca haber verilir
        for x in [Some(d.join("yok").join("Kizil.exe")), None] {
            (j.exe, j.have) = (x, [0, 4, 1]);
            assert_eq!(go(&mut j, "iyi"), News::Manual("9.0.1".into()));
        }
        // Tanınmayan sertifika: hiçbir şey indirilmez
        j.net = Net::new("system");
        assert!(matches!(go(&mut j, "iyi"), News::Failed(_)));
        let _ = fs::remove_dir_all(d);
    }

    /// Gerçek GitHub'daki son sürümü indirir, doğrular ve sahte bir programın yerine koyar
    #[test]
    #[ignore = "internet ister"]
    fn github() {
        let d = folder("github");
        let exe = d.join("Kizil.exe");
        fs::write(&exe, "eski").unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let mut j = Job { net: Net::new("system"), api: API.into(), files: FILES.into(), exe: Some(exe.clone()), have: [0, 0, 1], swapped: false };
        let n = rt.block_on(j.install(&|_| {}));
        assert!(matches!(n, News::Ready(_)), "{n:?}");
        assert!(fs::metadata(&exe).unwrap().len() > 1 << 20);
        let _ = fs::remove_dir_all(d);
    }

    /// Aşağıdaki deneme için kendini bekleten süreç
    #[test]
    #[ignore = "running_file tarafından çalıştırılır"]
    fn sleeper() {
        std::thread::sleep(Duration::from_secs(20));
    }
    /// Çalışan program dosyası değiştirilebilir (Windows'ta silmek yasaktır, adını değiştirmek değil)
    #[test]
    fn running_file() {
        let d = folder("calisan");
        let exe = d.join(if cfg!(windows) { "Kizil V.exe" } else { "kizil v" });
        fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let mut c = Command::new(&exe).args(["--ignored", "--exact", "update::tests::sleeper"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(700));
        assert!(c.try_wait().unwrap().is_none());
        fs::write(beside(&exe, ".yeni"), "yeni").unwrap();
        let r = swap(&exe, true);
        let alive = c.try_wait().unwrap().is_none();
        let _ = c.kill();
        let _ = c.wait();
        r.unwrap();
        assert!(alive, "eski program çalışmayı sürdürür");
        assert_eq!(fs::read(&exe).unwrap(), b"yeni");
        // Yeni dosya yoksa eskisi yerinde kalır
        assert!(swap(&exe, true).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"yeni");
        let _ = fs::remove_dir_all(d);
    }
}
