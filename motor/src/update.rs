// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Güncelleme: her açılışta GitHub'daki son sürüme bakar, dosyayı indirir, doğrular ve kurar. Yeni sürüm yeniden başlatınca açılır.
//! - Windows: yeni exe programın yerine konur.
//! - Linux: .deb'in kurduğu dosyayı değiştirmek yönetici parolası ister. Yeni sürüm kullanıcının kendi klasörüne açılır,
//!   sistemdeki program sonraki açılışta işi ona devreder (`hand_over`).
//! - macOS: yalnızca haber verilir.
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
/// GitHub'ın istek sınırı (ağ başına saatte 60) dolunca bakılan yer: aynı bilgi, yayınla birlikte yüklenen dosyada
const SPARE: &str = "https://github.com/Ozispro/kizil/releases/latest/download/guncelleme.json";
/// Özel sürümler birbirinin dosyasını almasın diye: açılan sürümün klasör adı ve yayın dosyasının sonu
const EDITION: &str = "kizil";
const END: &str = if cfg!(windows) { "Windows.exe" } else if cfg!(target_os = "macos") { "Mac.zip" } else { "Linux.tar.gz" };
/// Yönetici bu dosyayı koyarsa program kendini güncellemez (okul ve iş yerleri için)
const LOCK: &str = "/etc/kizil/guncelleme-yok";
/// Program dosyası bundan büyük olamaz
const MAX: u64 = 300 << 20;

type Ver = [u32; 3];

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Açılışta bakılıyor
    Look,
    /// Daha yeni sürüm yok
    Latest,
    /// Yeni sürüm var; kullanıcı isterse kurulur
    Offer(String),
    /// İniyor (yüzde)
    Load(String, u64),
    /// İndi; doğrulanıp yerine konuyor
    Set(String),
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
    seen: Notify,
    asked: AtomicBool,
    install: AtomicBool,
}
impl Switch {
    /// "Şimdi denetle"
    pub fn check(&self) {
        self.asked.store(true, Relaxed);
        self.now.notify_one();
    }
    /// Kızıl açıkken simgesine yeniden basıldı: kullanıcı için bu da açılıştır
    pub fn again(&self) {
        self.now.notify_one();
    }
    /// Pencere çizildi, açılış animasyonu da bitti: ileti artık görünür. Her çizimde çağrılabilir
    pub fn seen(&self) {
        self.seen.notify_one();
    }
    /// Kullanıcı "Yükle" dedi
    pub fn install(&self) {
        self.install.store(true, Relaxed);
        self.check();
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
pub fn page(ver: &str) -> String {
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

/// Linux: kullanıcının klasörüne açılan sürümler. `surum/kizil-0.4.5/kizil`
#[derive(Clone)]
struct Shelf(PathBuf);
impl Shelf {
    fn home() -> Self {
        Self(crate::store::data().join("surum"))
    }
    fn at(&self, v: Ver) -> PathBuf {
        self.0.join(format!("{EDITION}-{}", show(v)))
    }
    fn all(&self) -> Vec<Ver> {
        fs::read_dir(&self.0).into_iter().flatten().flatten().filter_map(|e| version(e.file_name().to_str()?.strip_prefix(EDITION)?.strip_prefix('-')?)).collect()
    }
    /// Bu bilgisayarda açılamayan sürüm bir daha denenmez
    fn bad(&self) -> Option<Ver> {
        version(fs::read_to_string(self.0.join("olmadi")).ok()?.trim())
    }
    fn reject(&self, v: Ver) {
        let _ = fs::write(self.0.join("olmadi"), show(v));
        let _ = fs::remove_dir_all(self.at(v));
    }
    /// Eskiyen sürümler silinir
    fn clean(&self, own: Ver) {
        for v in self.all().into_iter().filter(|v| *v < own) { let _ = fs::remove_dir_all(self.at(v)); }
    }
    /// Açılacak yeni sürüm. İki kez üst üste daha açılırken kapanan sürüm bırakılır, sistemdeki program çalışır.
    fn pick(&self, own: Ver) -> Option<PathBuf> {
        let v = self.all().into_iter().filter(|v| *v > own && Some(*v) != self.bad()).max()?;
        let mark = self.0.join("aciliyor");
        let tries = fs::read_to_string(&mark).ok().and_then(|t| { let (a, n) = t.split_once(' ')?; (version(a)? == v).then(|| n.trim().parse::<u32>().ok())? }).unwrap_or(0);
        if tries >= 2 {
            crate::store::log(&format!("güncelleme: {} açılamadı, bırakıldı", show(v)));
            self.reject(v);
            let _ = fs::remove_file(mark);
            return None;
        }
        let _ = fs::write(mark, format!("{} {}", show(v), tries + 1));
        Some(self.at(v).join("kizil"))
    }
    /// Sürüm düzgün çalıştı
    fn fine(&self) {
        let _ = fs::remove_file(self.0.join("aciliyor"));
    }
    /// Doğrulanmış arşivdeki programı yerine koyar. Önce çalışıp çalışmadığı denenir: eksik kütüphane ya da
    /// program çalıştırmaya kapalı klasör burada anlaşılır, eldeki sürüm bozulmaz.
    fn put(&self, tar: &Path, v: Ver) -> io::Result<bool> {
        let mut raw = vec![];
        io::Read::read_to_end(&mut io::Read::take(flate2::read::GzDecoder::new(fs::File::open(tar)?), 1 << 30), &mut raw)?;
        let b = untar(&raw, "/kizil").ok_or_else(|| io::Error::other("arşivde program yok"))?;
        let new = self.0.join("yeni");
        let _ = fs::remove_dir_all(&new);
        fs::create_dir_all(&new)?;
        let exe = new.join("kizil");
        {
            let mut o = fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o755);
            let mut f = o.open(&exe)?;
            io::Write::write_all(&mut f, b)?;
            f.sync_all()?;
        }
        crate::surum::carry(&std::env::current_exe()?, &exe)?;
        if !runs(&exe, v) {
            let _ = fs::remove_dir_all(&new);
            self.reject(v);
            return Ok(false);
        }
        let to = self.at(v);
        let _ = fs::remove_dir_all(&to);
        fs::rename(&new, &to)?;
        Ok(true)
    }
}
/// Arşivde adı `end` ile biten dosyanın içeriği (ustar)
fn untar<'a>(t: &'a [u8], end: &str) -> Option<&'a [u8]> {
    let text = |b: &'a [u8]| std::str::from_utf8(b.split(|c| *c == 0).next().unwrap_or(b)).ok();
    let mut i = 0;
    while let Some(h) = t.get(i..i + 512) {
        if h[0] == 0 { return None }
        let n = usize::from_str_radix(text(&h[124..136])?.trim(), 8).ok()?;
        let body = t.get(i + 512..(i + 512).checked_add(n)?)?;
        if matches!(h[156], b'0' | 0) && text(&h[..100])?.ends_with(end) { return Some(body) }
        i = (i + 512).checked_add(n.div_ceil(512) * 512)?;
    }
    None
}
/// Program `--surum` ile kendi sürümünü yazıp kapanıyor mu
fn runs(exe: &Path, v: Ver) -> bool {
    use std::process::{Command, Stdio};
    for _ in 0..10 {
        match Command::new(exe).arg("--surum").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
            Ok(mut c) => {
                for _ in 0..100 {
                    if let Ok(Some(s)) = c.try_wait() {
                        let mut t = String::new();
                        let _ = c.stdout.take().map(|o| io::Read::read_to_string(&mut io::Read::take(o, 100), &mut t));
                        return s.success() && t.trim() == show(v);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = c.kill();
                let _ = c.wait();
                return false;
            }
            // Yeni yazılan dosya, aynı anda başka bir süreç açılıyorsa bir an meşgul görünür
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return false,
        }
    }
    false
}
/// Yöneticinin izni var mı
fn allowed() -> bool {
    !cfg!(unix) || !Path::new(LOCK).exists()
}
/// Linux: kullanıcının klasöründe daha yeni bir sürüm varsa bu süreç ona dönüşür. Yoksa geri döner.
pub fn hand_over(args: &[String]) {
    #[cfg(target_os = "linux")]
    if let (Some(own), Some(_), true) = (version(env!("CARGO_PKG_VERSION")), exe(), allowed()) {
        while let Some(x) = Shelf::home().pick(own) {
            let e = std::os::unix::process::CommandExt::exec(std::process::Command::new(&x).args(args));
            crate::store::log(&format!("güncelleme: {} açılamadı: {e}", x.display()));
        }
    }
    let _ = args;
}
/// Pencere sorunsuz kapandı ya da bir süre çalıştı
pub fn settled() {
    if cfg!(target_os = "linux") { Shelf::home().fine() }
}

/// Yeni sürümün konacağı yer
#[derive(Clone)]
enum Place {
    /// Program dosyasının yerine
    Swap(PathBuf),
    /// Kullanıcının klasörüne
    Shelf(Shelf),
    /// Elle kurulur
    Hand,
}

struct Job {
    net: Arc<Net>,
    api: String,
    spare: String,
    files: String,
    place: Place,
    /// Yerinde duran sürüm
    have: Ver,
    swapped: bool,
    /// Son denemede sürüm bilgisi alınabildi mi
    met: bool,
}
impl Job {
    /// Yalnızca bakar, bir şey indirmez
    async fn check(&self) -> News {
        match self.find().await { Ok(Ok((r, _))) => News::Offer(show(r.ver)), Ok(Err(n)) => n, Err(e) => News::Failed(e) }
    }
    async fn ask(&self, at: &str) -> Result<Value, String> {
        // Fetch türü çerez göndermez: GitHub oturumu açıksa bile istek kimliksizdir
        let ask = Req::new(Url::parse(at).map_err(|e| e.to_string())?, Kind::Fetch, None);
        let r = self.net.get(ask).await?;
        if r.status != 200 { return Err(format!("GitHub {} yanıtı verdi", r.status)) }
        if r.url.scheme() != "https" { return Err("yanıt güvenli bağlantıdan gelmedi".into()) }
        serde_json::from_slice(&r.body).map_err(|_| "GitHub yanıtı anlaşılamadı".into())
    }
    /// Kurulabilecek yeni sürümü bulur (sürüm, geçici dosya); yoksa haberi verir
    async fn find(&self) -> Result<Result<(Release, PathBuf), News>, String> {
        let v = match self.ask(&self.api).await { Ok(v) => v, Err(e) => self.ask(&self.spare).await.map_err(|_| e)? };
        let Some(new) = newer(&v, self.have)? else {
            return Ok(Err(if self.swapped { News::Ready(show(self.have)) } else { News::Latest }));
        };
        let ver = show(new.ver);
        let part = match &self.place {
            Place::Swap(x) => beside(x, ".yeni"),
            Place::Shelf(s) if s.bad() != Some(new.ver) => { let _ = fs::create_dir_all(&s.0); s.0.join("inen") }
            _ => return Ok(Err(News::Manual(ver))),
        };
        // Program yönetici izni isteyen bir klasördeyse elle kurulur
        if let Err(e) = fs::File::create(&part) {
            crate::store::log(&format!("güncelleme: klasöre yazılamıyor: {e}"));
            return Ok(Err(News::Manual(ver)));
        }
        let _ = fs::remove_file(&part);
        Ok(Ok((new, part)))
    }
    async fn install(&mut self, tell: &(dyn Fn(News) + Send + Sync)) -> News {
        self.run(tell).await.unwrap_or_else(News::Failed)
    }
    async fn run(&mut self, tell: &(dyn Fn(News) + Send + Sync)) -> Result<News, String> {
        // Soru ekranda beklerken dosyalar değişmiş olabilir; bilgi yeniden alınır
        self.met = false;
        let found = self.find().await?;
        self.met = true;
        let (new, part) = match found { Ok(x) => x, Err(n) => return Ok(n) };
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
        if got.is_ok() { tell(News::Set(ver.clone())) }
        let (running, place, file) = (!self.swapped, self.place.clone(), part.clone());
        let end = match got {
            Err(e) => Err(e),
            Ok(_) => tokio::task::spawn_blocking(move || {
                let bad = |e: io::Error| format!("dosya yerine konamadı: {e}");
                if !genuine(&file, &new).map_err(bad)? { return Err("indirilen dosya doğrulanamadı, kurulmadı".to_string()) }
                fs::OpenOptions::new().write(true).open(&file).and_then(|f| f.sync_all()).map_err(bad)?;
                match place {
                    Place::Swap(x) => crate::surum::carry(&x, &file).and_then(|_| swap(&x, running)).map(|_| true).map_err(bad),
                    Place::Shelf(s) => { let r = s.put(&file, new.ver).map_err(bad); let _ = fs::remove_file(&file); r }
                    Place::Hand => Ok(false),
                }
            }).await.unwrap_or_else(|e| Err(e.to_string())),
        };
        match end {
            Ok(true) => {}
            // Bu bilgisayarda çalışmıyor (eksik kütüphane gibi): elle kurulmalı
            Ok(false) => return Ok(News::Manual(ver)),
            Err(e) => { let _ = fs::remove_file(&part); return Err(e) }
        }
        (self.have, self.swapped) = (version(&ver).unwrap_or(self.have), true);
        Ok(News::Ready(ver))
    }
}

/// Kendini güncelleyebilen program dosyası. Geliştirme derlemesi (cargo klasörü) değiştirilmez.
pub fn exe() -> Option<PathBuf> {
    std::env::current_exe().ok().filter(|p| cfg!(all(any(windows, target_os = "linux"), target_arch = "x86_64")) && !cfg!(debug_assertions) && !p.with_file_name(".cargo-lock").exists())
}

/// Bilgi alınamadıysa (bilgisayar yeni açılmış, ağ daha bağlanmamış olabilir) kaç saniye sonra yeniden bakılır; sonra saatte bir
const RETRY: [u64; 4] = [15, 45, 120, 600];
fn retry(misses: usize) -> Duration { Duration::from_secs(RETRY.get(misses).copied().unwrap_or(3600)) }

/// Her açılışta ve 6 saatte bir bakar; ayar açıksa yeni sürümü sormadan kurar. `f(haber, kullanıcı mı istedi)`
pub fn start(rt: &tokio::runtime::Handle, net: Arc<Net>, sw: Arc<Switch>, f: impl Fn(News, bool) + Send + Sync + 'static) {
    let place = match exe() { Some(x) if cfg!(windows) => Place::Swap(x), Some(_) => Place::Shelf(Shelf::home()), None => Place::Hand };
    let Some(have) = version(env!("CARGO_PKG_VERSION")) else { return };
    rt.spawn(async {
        tokio::time::sleep(Duration::from_secs(12)).await;
        settled();
    });
    rt.spawn(async move {
        // Önce açılan sayfa yüklensin
        let mut wait = Duration::from_millis(1500);
        let mut job = Job { net, api: API.into(), spare: SPARE.into(), files: FILES.into(), place, have, swapped: false, met: false };
        let mut first = true;
        let (mut last, mut misses) = (None::<std::time::Instant>, 0);
        // Tarama yazısı animasyonun arkasında kalmasın. Pencere hiç çizilmese de (küçültülmüş olabilir) denetim atlanmaz
        let _ = timeout(Duration::from_secs(8), sw.seen.notified()).await;
        if sw.on.load(Relaxed) && allowed() { f(News::Look, false) }
        loop {
            let called = timeout(wait, sw.now.notified()).await.is_ok();
            let asked = sw.asked.swap(false, Relaxed);
            // Yeni sürüm açılıp çalıştığına göre eskisi silinebilir
            if std::mem::take(&mut first) {
                match &job.place {
                    Place::Swap(x) => for end in [".eski", ".yeni"] { let _ = fs::remove_file(beside(x, end)); },
                    Place::Shelf(s) => s.clean(have),
                    Place::Hand => {}
                }
            }
            // Art arda basılınca GitHub'a her seferinde sorulmaz
            let again = called && !asked;
            if again && last.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { continue }
            wait = Duration::from_secs(6 * 3600);
            let install = sw.install.swap(false, Relaxed);
            let on = sw.on.load(Relaxed);
            if !asked && !(on && allowed()) { continue }
            if again && last.is_some() {
                f(News::Look, false);
                // Yanıt çok çabuk gelir, yazı okunabilsin
                tokio::time::sleep(Duration::from_millis(1200)).await;
            }
            let n = if !allowed() { News::Failed("bu bilgisayarın yöneticisi kapatmış".into()) } else if install || on { job.install(&|n| f(n, asked)).await } else { job.check().await };
            if let News::Failed(e) = &n {
                // İndirme ya da kurulum bozulduysa sık denemek boşuna veri harcar
                wait = if job.met { Duration::from_secs(3600) } else { retry(misses) };
                misses += 1;
                crate::store::log(&format!("güncelleme: {e}"));
            } else { misses = 0 }
            last = Some(std::time::Instant::now());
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
        let mut j = Job { net: Net::with_roots("system", roots), api: format!("{at}/sahte"), spare: format!("{at}/yok"), files: at.clone(), place: Place::Swap(exe.clone()), have: [0, 4, 1], swapped: false, met: false };
        let told = std::sync::Mutex::new(vec![]);
        let go = |j: &mut Job, a: &str| { j.api = format!("{at}/{a}"); told.lock().unwrap().clear(); rt.block_on(j.install(&|n| told.lock().unwrap().push(n))) };
        assert!(matches!(go(&mut j, "sahte"), News::Failed(e) if e.contains("doğrulanamadı")));
        assert!(j.met, "bozuk indirme sık sık yinelenmez");
        assert_eq!(fs::read(&exe).unwrap(), b"eski program");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "sahte dosya silinir");
        // Sormadan hiçbir şey inmez
        j.api = format!("{at}/iyi");
        assert_eq!(rt.block_on(j.check()), News::Offer("9.0.1".into()));
        assert_eq!((fs::read(&exe).unwrap(), fs::read_dir(&d).unwrap().count()), (b"eski program".to_vec(), 1));
        assert_eq!(go(&mut j, "iyi"), News::Ready("9.0.1".into()));
        { let t = told.lock().unwrap(); assert_eq!((&t[0], &t[t.len() - 2..]), (&News::Load("9.0.1".into(), 0), &[News::Load("9.0.1".into(), 100), News::Set("9.0.1".into())][..])); }
        assert_eq!(fs::read(&exe).unwrap(), b"yeni program");
        assert_eq!(fs::read(beside(&exe, ".eski")).unwrap(), b"eski program");
        assert_eq!(go(&mut j, "iyi"), News::Ready("9.0.1".into()), "ikinci kez indirilmez");
        assert_eq!(go(&mut j, "sonraki"), News::Ready("9.0.2".into()));
        assert_eq!(fs::read(&exe).unwrap(), b"daha yeni");
        assert_eq!(fs::read(beside(&exe, ".eski")).unwrap(), b"eski program");
        // Yazılamayan klasör ve Linux/macOS: yalnızca haber verilir
        for x in [Place::Swap(d.join("yok").join("Kizil.exe")), Place::Hand] {
            (j.place, j.have) = (x, [0, 4, 1]);
            assert_eq!(go(&mut j, "iyi"), News::Manual("9.0.1".into()));
        }
        // İstek sınırı dolunca yedek yere bakılır
        j.spare = format!("{at}/iyi");
        assert_eq!(go(&mut j, "dolu"), News::Manual("9.0.1".into()));
        // Tanınmayan sertifika: hiçbir şey indirilmez
        j.net = Net::new("system");
        assert!(matches!(go(&mut j, "iyi"), News::Failed(_)));
        assert!(!j.met, "ağ yoksa az sonra yeniden bakılır");
        assert_eq!([0, 3, 4, 90].map(|n| retry(n).as_secs()), [15, 600, 3600, 3600]);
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
        let mut j = Job { net: Net::new("system"), api: API.into(), spare: SPARE.into(), files: FILES.into(), place: Place::Swap(exe.clone()), have: [0, 0, 1], swapped: false, met: false };
        let n = rt.block_on(j.install(&|_| {}));
        assert!(matches!(n, News::Ready(_)), "{n:?}");
        assert!(fs::metadata(&exe).unwrap().len() > 1 << 20);
        let _ = fs::remove_dir_all(d);
    }

    /// Bir dosyalık ustar arşivi, gzip'li
    #[cfg(unix)]
    fn archive(name: &str, body: &[u8]) -> Vec<u8> {
        let mut t = vec![];
        for (n, b, k) in [("Kizil V.9/", &b""[..], b'5'), ("Kizil V.9/kizil.png", &b"resim"[..], b'0'), (name, body, b'0')] {
            let mut h = [0u8; 512];
            h[..n.len()].copy_from_slice(n.as_bytes());
            h[124..135].copy_from_slice(format!("{:011o}", b.len()).as_bytes());
            h[156] = k;
            t.extend(h);
            t.extend(b);
            t.resize(t.len().div_ceil(512) * 512, 0);
        }
        t.extend([0; 1024]);
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(&t).unwrap();
        z.finish().unwrap()
    }
    /// Linux: sürüm kullanıcının klasörüne açılır, denenir ve sonraki açılışta seçilir
    #[cfg(unix)]
    #[test]
    fn shelf() {
        let d = folder("raf");
        let s = Shelf(d.join("surum"));
        fs::create_dir_all(&s.0).unwrap();
        let tar = d.join("inen");
        let put = |v: Ver, says: &str| { fs::write(&tar, archive("Kizil V.9/kizil", format!("#!/bin/sh\necho {says}\n").as_bytes())).unwrap(); s.put(&tar, v) };
        let own = [0, 4, 4];
        assert_eq!(s.pick(own), None);
        assert!(put([0, 4, 5], "0.4.5").unwrap());
        assert!(put([0, 4, 10], "0.4.10").unwrap());
        fs::create_dir_all(s.0.join("baska-9.9.9")).unwrap();
        fs::create_dir_all(s.0.join("kizil-ozel-9.9.9")).unwrap();
        assert_eq!(s.pick(own), Some(s.at([0, 4, 10]).join("kizil")), "en yenisi; başka sürümün klasörü sayılmaz");
        s.fine();
        assert_eq!(s.pick([0, 5, 0]), None, "sistemdeki daha yeniyse o çalışır");
        // Çalışmayan ya da başka sürüm söyleyen program yerine konmaz, bir daha denenmez
        assert!(!put([0, 4, 11], "0.4.9").unwrap());
        assert_eq!(s.bad(), Some([0, 4, 11]));
        assert!(!s.at([0, 4, 11]).exists());
        fs::write(&tar, archive("Kizil V.9/baska", b"x")).unwrap();
        assert!(s.put(&tar, [0, 4, 12]).is_err());
        fs::write(&tar, b"arsiv degil").unwrap();
        assert!(s.put(&tar, [0, 4, 12]).is_err());
        // Açılırken iki kez kapanan sürümden vazgeçilir, bir öncekine dönülür
        for _ in 0..2 { assert!(s.pick(own).is_some()) }
        assert_eq!(s.pick(own), None);
        assert_eq!(s.pick(own), Some(s.at([0, 4, 5]).join("kizil")));
        s.clean([0, 4, 6]);
        assert!(s.all().is_empty() && s.0.join("baska-9.9.9").exists());
        // Bozuk arşiv çökertmez
        assert_eq!(untar(&[b'a'; 700], "/kizil"), None);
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
