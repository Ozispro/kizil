// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sitelerin stil, betik, resim ve yazı tipi dosyaları diskte saklanır; aynı site yeniden açılınca bir daha indirilmez.
//! Yalnızca sitenin saklanmasına izin verdiği dosyalar tutulur, sayfaların kendisi tutulmaz. Kayıtlar açan siteye göre
//! ayrıdır: bir site, başka bir siteye girilip girilmediğini buradan anlayamaz. Gizli sekmeler hiçbir şey yazmaz.
use crate::net::{date, site, unix, Kind, Req, Resp};
use std::{collections::HashMap, fs, io::{Read, Write}, path::PathBuf, sync::{atomic::{AtomicU64, Ordering::Relaxed}, Mutex}, time::{Duration, SystemTime}};
use url::Url;

/// Diskte en çok bu kadar yer tutar; dolunca en uzun süredir kullanılmayanlar silinir
const MOST: u64 = 200 << 20;
/// Bundan büyük dosya saklanmaz
const ONE: usize = 12 << 20;
/// Sitenin süre vermediği dosya en çok bu kadar sorulmadan kullanılır
const GUESS: i64 = 86_400;

#[derive(Default)]
struct Shelf { dir: Option<PathBuf>, files: HashMap<String, (u64, SystemTime)>, total: u64 }
#[derive(Default)]
pub struct Store {
    shelf: Mutex<Shelf>, turn: AtomicU64,
    /// Kalıcı yönlendirmeler (site.com → www.site.com): adres → (yenisi, ne zamana kadar). Diske yazılmaz, gizli sekmede tutulmaz
    moves: Mutex<HashMap<String, (Url, i64)>>,
}

/// Saklanan dosya
pub struct Kept {
    pub resp: Resp,
    /// Siteye sorulmadan kullanılabilir
    pub fresh: bool,
    /// Değişip değişmediğini sormak için gönderilecek başlıklar
    pub ask: Vec<(String, String)>,
}

/// Saklanabilecek isteğin adı: açan site, istek türü ve adres
pub fn name(r: &Req, u: &Url) -> Option<String> {
    let plain = r.extra.as_ref().is_none_or(|e| e.method == "GET" && e.heads.is_empty() && e.live.is_none() && e.pipe.is_none());
    if r.kind == Kind::Page || r.body.is_some() || !plain || !u.scheme().starts_with("http") { return None }
    let from = r.from.as_ref()?;
    let who = if r.kind == Kind::Fetch { from.origin().ascii_serialization() } else { format!("{} {}", from.scheme(), site(from.host_str()?)) };
    let k = format!("{:?}\n{who}\n{}\n{}", r.kind, r.within.part.as_deref().unwrap_or(""), &u[..url::Position::AfterQuery]);
    Some(ring::digest::digest(&ring::digest::SHA256, k.as_bytes()).as_ref()[..20].iter().map(|b| format!("{b:02x}")).collect())
}

/// Yanıt ne zamana kadar sorulmadan kullanılabilir? None: saklanamaz
fn until(h: &HashMap<String, String>, now: i64) -> Option<i64> {
    let get = |k: &str| h.get(k).map(String::as_str);
    let cc = get("cache-control").unwrap_or("").to_ascii_lowercase();
    let has = |k: &str| cc.split(',').any(|d| d.trim().split('=').next() == Some(k));
    // Çerezine göre değişen yanıt başka oturumda yanlış olur
    let vary = get("vary").unwrap_or("").to_ascii_lowercase();
    if has("no-store") || !vary.split(',').all(|v| matches!(v.trim(), "" | "accept-encoding" | "accept" | "user-agent" | "origin" | "referer" | "accept-language") || v.trim().starts_with("sec-")) { return None }
    let known = get("etag").is_some() || get("last-modified").is_some();
    let at = get("date").and_then(date).unwrap_or(now);
    let age = get("age").and_then(|a| a.trim().parse::<i64>().ok()).unwrap_or(0).max(0);
    let left = if has("no-cache") { 0 } else if let Some(s) = cc.split(',').find_map(|d| d.trim().strip_prefix("max-age=")?.trim_matches('"').parse::<i64>().ok()) { s.clamp(0, 366 * 86_400) - age }
        else if let Some(e) = get("expires") { date(e).map_or(0, |e| (e - at).min(366 * 86_400)) - age }
        else { get("last-modified").and_then(date).map_or(0, |m| ((at - m) / 10).clamp(0, GUESS)) };
    if left <= 0 && !known { return None }
    Some(now + left.max(0))
}

/// Kalıcı yönlendirme (301, 308) ne zamana kadar sorulmadan izlenir? Site süre vermediyse bir gün.
fn moved(h: &HashMap<String, String>) -> Option<i64> {
    let timed = h.contains_key("expires") || h.get("cache-control").is_some_and(|c| { let c = c.to_ascii_lowercase(); c.contains("max-age") || c.contains("no-") });
    let end = if timed { until(h, unix())? } else { let mut h = h.clone(); h.insert("cache-control".into(), format!("max-age={GUESS}")); until(&h, unix())? };
    Some(end.min(unix() + GUESS)).filter(|e| *e > unix())
}

impl Store {
    /// Dosyaların duracağı yer. Söylenmezse hiçbir şey saklanmaz
    pub fn open(&self, dir: PathBuf) {
        let mut b = fs::DirBuilder::new();
        b.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        if b.create(&dir).is_err() { return }
        let (mut files, mut total) = (HashMap::new(), 0);
        for f in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (n, Ok(m)) = (f.file_name().to_string_lossy().into_owned(), f.metadata()) else { continue };
            // Yarım kalmış yazma
            if n.len() != 40 { let _ = fs::remove_file(f.path()); continue }
            total += m.len();
            files.insert(n, (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
        }
        *self.shelf.lock().unwrap() = Shelf { dir: Some(dir), files, total };
    }
    pub fn gone(&self, u: &Url) -> Option<Url> { self.moves.lock().unwrap().get(u.as_str()).filter(|m| m.1 > unix()).map(|m| m.0.clone()) }
    pub fn went(&self, u: &Url, to: &Url, h: &HashMap<String, String>) {
        let Some(end) = moved(h).filter(|_| self.on()) else { return };
        let mut m = self.moves.lock().unwrap();
        if m.len() >= 500 { m.clear() }
        m.insert(u.as_str().into(), (to.clone(), end));
    }
    pub fn clear(&self) {
        self.moves.lock().unwrap().clear();
        let mut s = self.shelf.lock().unwrap();
        if let Some(d) = &s.dir { for n in s.files.keys() { let _ = fs::remove_file(d.join(n)); } }
        s.files.clear();
        s.total = 0;
    }
    pub fn on(&self) -> bool { self.shelf.lock().unwrap().dir.is_some() }
    fn has(&self, n: &str) -> Option<PathBuf> {
        let s = self.shelf.lock().unwrap();
        s.files.contains_key(n).then(|| s.dir.as_ref().map(|d| d.join(n)))?
    }
    fn lose(&self, n: &str) {
        let mut s = self.shelf.lock().unwrap();
        if let Some(f) = s.files.remove(n) { s.total = s.total.saturating_sub(f.0) }
        if let Some(d) = &s.dir { let _ = fs::remove_file(d.join(n)); }
    }
    /// Dosya: başlığın boyu, başlık (JSON), içerik
    fn read(&self, n: &str) -> Option<Kept> {
        let p = self.has(n)?;
        let got = (|| {
            let mut f = fs::File::open(&p).ok()?;
            let mut l = [0; 4];
            f.read_exact(&mut l).ok()?;
            let l = u32::from_le_bytes(l) as usize;
            if l > 1 << 20 { return None }
            let mut h = vec![0; l];
            f.read_exact(&mut h).ok()?;
            let (url, end, len, head): (String, i64, usize, HashMap<String, String>) = serde_json::from_slice(&h).ok()?;
            let mut body = Vec::with_capacity(len.min(ONE));
            f.read_to_end(&mut body).ok()?;
            if body.len() != len { return None }
            let now = unix();
            let mut ask = vec![];
            for (k, a) in [("etag", "If-None-Match"), ("last-modified", "If-Modified-Since")] { if let Some(v) = head.get(k) { ask.push((a.to_string(), v.clone())) } }
            // Saat geri alındıysa süreye güvenilmez
            Some(Kept { fresh: now < end && end - now < 367 * 86_400, ask, resp: Resp { url: Url::parse(&url).ok()?, status: 200, head, body, file: None } })
        })();
        match &got {
            Some(_) => {
                let now = SystemTime::now();
                let old = self.shelf.lock().unwrap().files.get_mut(n).map(|f| std::mem::replace(&mut f.1, now));
                if old.is_some_and(|o| now.duration_since(o).is_ok_and(|d| d > Duration::from_secs(3600))) { let _ = fs::File::options().append(true).open(&p).and_then(|f| f.set_modified(now)); }
            }
            None => self.lose(n),
        }
        got
    }
    /// Yanıtı saklar; saklanamıyorsa eskisini de siler
    fn write(&self, n: &str, url: &Url, head: &HashMap<String, String>, body: &[u8]) {
        let end = if body.len() <= ONE { until(head, unix()) } else { None };
        let Some(end) = end else { return self.lose(n) };
        let Ok(h) = serde_json::to_vec(&(url.as_str(), end, body.len(), head)) else { return };
        self.put(n, &[&(h.len() as u32).to_le_bytes(), &h, body]);
    }
    /// Büyük betiğin adı ve derlenmiş hâli. İçeriğinden adlandırılır: değişen betiğin eski derlemesi kullanılmaz
    pub fn code(&self, src: &str) -> Option<(String, Option<Vec<u8>>)> {
        if !self.on() { return None }
        let mut d = ring::digest::Context::new(&ring::digest::SHA256);
        d.update(b"derlenmis\n");
        d.update(src.as_bytes());
        let n: String = d.finish().as_ref()[..20].iter().map(|b| format!("{b:02x}")).collect();
        // V8 içeriği denetlemez: dosyanın sonundaki özet tutmuyorsa kullanılmaz
        let old = self.has(&n).and_then(|p| fs::read(p).ok()).and_then(|mut b| {
            let sum = b.split_off(b.len().checked_sub(32)?);
            (ring::digest::digest(&ring::digest::SHA256, &b).as_ref() == sum).then_some(b)
        });
        if old.is_some() { if let Some(f) = self.shelf.lock().unwrap().files.get_mut(&n) { f.1 = SystemTime::now() } }
        Some((n, old))
    }
    pub fn code_put(&self, n: &str, b: &[u8]) { if b.len() <= ONE { self.put(n, &[b, ring::digest::digest(&ring::digest::SHA256, b).as_ref()]) } }
    fn put(&self, n: &str, l: &[&[u8]]) {
        let Some(dir) = self.shelf.lock().unwrap().dir.clone() else { return };
        let t = dir.join(format!("{}.yeni", self.turn.fetch_add(1, Relaxed)));
        let put = || { let mut f = fs::File::create(&t)?; for b in l { f.write_all(b)? } drop(f); fs::rename(&t, dir.join(n)) };
        if put().is_err() { let _ = fs::remove_file(&t); return }
        let size = l.iter().map(|b| b.len() as u64).sum::<u64>();
        let mut s = self.shelf.lock().unwrap();
        if let Some(o) = s.files.insert(n.into(), (size, SystemTime::now())) { s.total = s.total.saturating_sub(o.0) }
        s.total += size;
        if s.total > MOST {
            let mut l: Vec<_> = s.files.iter().map(|(n, f)| (f.1, n.clone(), f.0)).collect();
            l.sort();
            for (_, n, z) in l {
                if s.total <= MOST / 5 * 4 { break }
                let _ = fs::remove_file(dir.join(&n));
                s.files.remove(&n);
                s.total = s.total.saturating_sub(z);
            }
        }
    }
}

type Shared = std::sync::Arc<Store>;
pub async fn find(s: &Shared, n: &str) -> Option<Kept> {
    s.has(n)?;
    let (s, n) = (s.clone(), n.to_string());
    tokio::task::spawn_blocking(move || s.read(&n)).await.ok()?
}
/// Yazma sayfayı bekletmez
pub fn keep(s: &Shared, n: String, r: &Resp) {
    // Saklanamayacak yanıtın içeriği boşuna çoğaltılmaz
    if !s.on() || until(&r.head, unix()).is_none() && s.has(&n).is_none() || r.body.len() > ONE { return }
    let (s, url, head, body) = (s.clone(), r.url.clone(), r.head.clone(), r.body.clone());
    tokio::task::spawn_blocking(move || s.write(&n, &url, &head, &body));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn h(l: &[(&str, &str)]) -> HashMap<String, String> { l.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    #[test]
    fn rules() {
        let u = |l: &[(&str, &str)]| until(&h(l), 1000);
        assert_eq!(u(&[("cache-control", "public, max-age=60"), ("age", "10")]), Some(1050));
        assert_eq!(u(&[("cache-control", "max-age=60, no-store")]), None);
        assert_eq!(u(&[("cache-control", "max-age=60"), ("vary", "Accept-Encoding, Cookie")]), None);
        assert_eq!(u(&[("cache-control", "max-age=60"), ("vary", "Accept-Encoding, Origin")]), Some(1060));
        assert_eq!(u(&[("cache-control", "no-cache"), ("etag", "\"a\"")]), Some(1000));
        assert_eq!((u(&[]), u(&[("cache-control", "max-age=0")])), (None, None));
        assert_eq!(u(&[("date", "Thu, 01 Jan 2026 00:00:00 GMT"), ("last-modified", "Wed, 31 Dec 2025 23:43:20 GMT")]), Some(1100));
        assert_eq!(u(&[("expires", "0"), ("etag", "a")]), Some(1000));
    }
    #[test]
    fn lasting_moves() {
        let m = |l: &[(&str, &str)]| moved(&h(l)).map(|e| e - unix());
        assert!(m(&[]).is_some_and(|s| s > GUESS - 5) && m(&[("cache-control", "max-age=60")]).is_some_and(|s| (50..=60).contains(&s)));
        assert!(m(&[("cache-control", "public, max-age=99999999")]).is_some_and(|s| s <= GUESS));
        for l in [("cache-control", "no-store"), ("cache-control", "no-cache"), ("cache-control", "max-age=0"), ("vary", "Cookie")] { assert_eq!(m(&[l]), None, "{l:?}") }
    }
    #[test]
    fn shelf() {
        let d = std::env::temp_dir().join(format!("kizil-onbellek-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let s = Store::default();
        let page = |p: &str| Some(Url::parse(p).unwrap());
        let r = |from: &str, kind| Req::new(Url::parse("https://cdn.test/a.js?v=1").unwrap(), kind, page(from));
        let n = |r: &Req| name(r, &r.url);
        let (a, b) = (n(&r("https://bir.test/x", Kind::Script)).unwrap(), n(&r("https://iki.test/", Kind::Script)).unwrap());
        assert!(a != b && Some(&a) == n(&r("https://www.bir.test/y", Kind::Script)).as_ref() && n(&r("https://bir.test/", Kind::Page)).is_none());
        let u = Url::parse("https://cdn.test/a.js?v=1").unwrap();
        s.write(&a, &u, &h(&[("cache-control", "max-age=60")]), b"bir");
        assert!(s.read(&a).is_none());
        s.open(d.clone());
        s.write(&a, &u, &h(&[("cache-control", "max-age=60")]), b"bir");
        s.write(&b, &u, &h(&[("cache-control", "no-cache"), ("etag", "\"z\"")]), b"iki");
        // Program yeniden açılınca da durur
        let s = Store::default();
        s.open(d.clone());
        let (x, y) = (s.read(&a).unwrap(), s.read(&b).unwrap());
        assert!(x.fresh && x.resp.body == b"bir" && x.resp.url == u && !y.fresh && y.ask == [("If-None-Match".to_string(), "\"z\"".to_string())]);
        // Bozulan dosya kullanılmaz
        fs::write(d.join(&a), b"\x05\0\0\0bozuk").unwrap();
        assert!(s.read(&a).is_none() && s.has(&a).is_none());
        // Derlenmiş betik içeriğinden bulunur; saklama kapalıysa hiç sorulmaz
        assert!(Store::default().code("bir").is_none());
        let (n, old) = s.code("bir").unwrap();
        assert!(old.is_none());
        s.code_put(&n, b"derlenmis");
        assert!(s.code("bir").unwrap().1.as_deref() == Some(b"derlenmis") && s.code("iki").unwrap().1.is_none());
        fs::write(d.join(&n), b"bozuk").unwrap();
        assert!(s.code("bir").unwrap().1.is_none());
        let to = Url::parse("https://www.cdn.test/").unwrap();
        s.went(&u, &to, &h(&[]));
        assert!(s.gone(&u) == Some(to.clone()) && s.gone(&to).is_none());
        s.clear();
        assert!(s.gone(&u).is_none());
        assert!(s.read(&b).is_none() && fs::read_dir(&d).unwrap().count() == 0);
        let _ = fs::remove_dir_all(&d);
    }
}
