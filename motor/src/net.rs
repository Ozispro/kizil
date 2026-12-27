// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ağ: şifreli DNS, HTTP/1.1, HTTP/2, TLS ve güvenlik kuralları. Bütün bağlantılar buradan geçer.
use crate::{eklenti::{self, Kit}, onbellek, oncu::Scout};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Read},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc, LazyLock, Mutex, RwLock,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{client::TlsStream, rustls, TlsConnector};
use url::Url;

type R<T> = io::Result<T>;
fn err(m: impl Into<String>) -> io::Error {
    io::Error::other(m.into())
}

// ---- DNS ----

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    host: String,
    path: String,
    ips: Vec<IpAddr>,
}
/// Kimlikten ya da https:// adresinden sunucu üretir. "system" ve geçersiz değerler None.
pub fn server(id: &str) -> Option<Server> {
    let s = |h: &str, a: [u8; 4], b: [u8; 4]| Some(Server { host: h.into(), path: "/dns-query".into(), ips: vec![a.into(), b.into()] });
    match id {
        "cloudflare" | "auto" => s("cloudflare-dns.com", [1, 1, 1, 1], [1, 0, 0, 1]),
        "guard" => s("security.cloudflare-dns.com", [1, 1, 1, 2], [1, 0, 0, 2]),
        "google" => s("dns.google", [8, 8, 8, 8], [8, 8, 4, 4]),
        "quad9" => s("dns.quad9.net", [9, 9, 9, 9], [149, 112, 112, 112]),
        "adguard" => s("dns.adguard-dns.com", [94, 140, 14, 14], [94, 140, 15, 15]),
        _ => {
            let r = id.strip_prefix("https://")?;
            let (host, path) = r.split_once('/').map_or((r, "dns-query"), |x| x);
            let ok = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic());
            (ok(host) && ok(path) && !host.contains(':')).then(|| Server { host: host.into(), path: format!("/{path}"), ips: vec![] })
        }
    }
}

fn query(name: &str, kind: u16) -> R<Vec<u8>> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1];
    for l in name.trim_end_matches('.').split('.') {
        if l.is_empty() || l.len() > 63 {
            return Err(err("geçersiz ad"));
        }
        q.push(l.len() as u8);
        q.extend(l.as_bytes());
    }
    q.push(0);
    q.extend(kind.to_be_bytes());
    q.extend([0, 1]);
    if q.len() > 271 {
        return Err(err("ad çok uzun"));
    }
    // Dolgu: her sorgu aynı boya yuvarlanır, uzunluğundan hangi site olduğu anlaşılmaz (RFC 8467)
    let pad = (128 - (q.len() + 15) % 128) % 128;
    q.extend([0, 0, 41, 4, 208, 0, 0, 0, 0]);
    q.extend((pad as u16 + 4).to_be_bytes());
    q.extend([0, 12]);
    q.extend((pad as u16).to_be_bytes());
    q.resize(q.len() + pad, 0);
    Ok(q)
}

/// (adresler, en kısa TTL). Ad yoksa boş liste; sunucu hatası Err.
fn parse(b: &[u8]) -> R<(Vec<IpAddr>, u32)> {
    let bad = || err("bozuk DNS yanıtı");
    let u16at = |i: usize| b.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]])).ok_or_else(bad);
    let skip = |mut i: usize| -> R<usize> {
        loop {
            match *b.get(i).ok_or_else(bad)? {
                0 => return Ok(i + 1),
                n if n & 0xC0 == 0xC0 => return Ok(i + 2),
                n => i += n as usize + 1,
            }
        }
    };
    if b.len() < 12 || b[2] & 0x80 == 0 {
        return Err(bad());
    }
    match b[3] & 15 {
        0 | 3 => {}
        c => return Err(err(format!("DNS hatası {c}"))),
    }
    let mut i = 12;
    for _ in 0..u16at(4)? {
        i = skip(i)? + 4;
    }
    let (mut out, mut ttl) = (vec![], 300);
    for _ in 0..u16at(6)? {
        i = skip(i)?;
        let (k, n) = (u16at(i)?, u16at(i + 8)? as usize);
        let t = (u16at(i + 4)? as u32) << 16 | u16at(i + 6)? as u32;
        let d = b.get(i + 10..i + 10 + n).ok_or_else(bad)?;
        match (k, n) {
            (1, 4) => out.push(IpAddr::V4(Ipv4Addr::new(d[0], d[1], d[2], d[3]))),
            (28, 16) => out.push(IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(d).map_err(|_| bad())?))),
            _ => {}
        }
        ttl = ttl.min(t);
        i += 10 + n;
    }
    Ok((out, ttl))
}

/// Yerel ağ, bu bilgisayar ya da ayrılmış adres mi?
pub fn private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || o[0] == 0 || (o[0] == 100 && o[1] & 0xC0 == 64)
        }
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or(a.is_loopback() || a.is_unspecified() || a.segments()[0] & 0xfe00 == 0xfc00 || a.segments()[0] & 0xffc0 == 0xfe80, |v| private(&IpAddr::V4(v))),
    }
}
/// Başka cihazların bulunduğu yerel ağ adresi (bu bilgisayarın kendisi değil)
fn lan(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => a.is_private() || (a.octets()[0] == 100 && a.octets()[1] & 0xC0 == 64),
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or(a.segments()[0] & 0xfe00 == 0xfc00, |v| lan(&IpAddr::V4(v))),
    }
}
fn local_name(n: &str) -> bool {
    !n.contains('.') || [".local", ".lan", ".home", ".internal", ".localhost", ".home.arpa"].iter().any(|s| n.ends_with(s))
}

async fn system(name: &str) -> R<Vec<IpAddr>> {
    tokio::net::lookup_host((name, 0)).await.map(|l| l.map(|a| a.ip()).collect()).map_err(|_| err(format!("{name} bulunamadı. Adresi doğru yazdığından ve internete bağlı olduğundan emin ol.")))
}

/// İki işten önce biteni verir, ötekini bırakır
pub async fn either<T>(a: impl std::future::Future<Output = T>, b: impl std::future::Future<Output = T>) -> T {
    let (mut a, mut b) = (std::pin::pin!(a), std::pin::pin!(b));
    std::future::poll_fn(|cx| match a.as_mut().poll(cx) { std::task::Poll::Pending => b.as_mut().poll(cx), x => x }).await
}
/// Bu bilgisayarın internete açılan bir IPv6 yolu var mı? Yalnızca yol tablosuna bakılır, hiçbir şey gönderilmez
fn six() -> bool {
    std::net::UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).is_ok_and(|s| {
        s.connect((Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888), 443)).is_ok()
            // Windows'un eski IPv6 tüneli (Teredo) yavaştır, sayılmaz
            && s.local_addr().is_ok_and(|a| matches!(a.ip(), IpAddr::V6(i) if !private(&a.ip()) && i.segments()[..2] != [0x2001, 0]))
    })
}
/// Adreslerin deneneceği sıra (RFC 8305): iki tür dönüşümlü dizilir. `six`: IPv6 yolu var, `four`: önce IPv4 denensin
fn arrange(v: Vec<IpAddr>, six: bool, four: bool) -> Vec<IpAddr> {
    let (a, mut b): (Vec<IpAddr>, Vec<IpAddr>) = v.into_iter().partition(|i| i.is_ipv4() == four);
    let mut a = a;
    // Yolu olmayan IPv6 adresleri boşuna denenmez
    if !six && a.iter().chain(&b).any(IpAddr::is_ipv4) { a.retain(IpAddr::is_ipv4); b.retain(IpAddr::is_ipv4) }
    let (mut a, mut b, mut out) = (a.into_iter(), b.into_iter(), vec![]);
    loop {
        let (x, y) = (a.next(), b.next());
        if x.is_none() && y.is_none() { return out }
        out.extend(x.into_iter().chain(y));
    }
}
/// Adresleri sırayla dener, ilk bağlananı kullanır. Sıradaki, önceki 250 ms içinde bağlanmazsa ya da hata verir vermez başlar.
async fn race(ips: Vec<IpAddr>, port: u16) -> Option<TcpStream> {
    let (mut set, mut left) = (tokio::task::JoinSet::new(), ips.into_iter().take(4));
    loop {
        match left.next() {
            Some(ip) => drop(set.spawn(async move { timeout(Duration::from_secs(8), TcpStream::connect(SocketAddr::new(ip, port))).await.ok()?.ok() })),
            None if set.is_empty() => return None,
            None => {}
        }
        let r = if left.len() > 0 { timeout(Duration::from_millis(250), set.join_next()).await.ok().flatten() } else { set.join_next().await };
        if let Some(Ok(Some(s))) = r {
            let _ = s.set_nodelay(true);
            return Some(s);
        }
    }
}

/// Yalnızca geliştirme derlemesinde: VEKIL=ip:kapı verilirse bağlantılar o HTTP vekilinden geçer. Yayınlanan programda yoktur.
#[cfg(feature = "cek")]
async fn test_tunnel(host: &str, port: u16) -> Option<TcpStream> {
    let at = std::env::var("VEKIL").ok()?;
    if local_name(host) || host.parse::<IpAddr>().is_ok() { return None }
    let mut s = TcpStream::connect(at).await.ok()?;
    s.write_all(format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n").as_bytes()).await.ok()?;
    let mut b = vec![];
    while !b.ends_with(b"\r\n\r\n") && b.len() < 8192 { b.push(s.read_u8().await.ok()?) }
    b.starts_with(b"HTTP/1.1 200").then_some(s)
}

// ---- engelleyici ----

/// Engelleyicinin durdurduğu isteğin hata yazısı
pub const BLOCKED: &str = "engellendi";

#[derive(Default)]
pub struct Block {
    hosts: HashSet<Box<str>>,
    allow: HashSet<Box<str>>,
    pats: Vec<Box<str>>,
}
fn under<'a>(set: &HashSet<Box<str>>, mut h: &'a str) -> Option<&'a str> {
    loop {
        if set.contains(h) {
            return Some(h);
        }
        h = h.split_once('.')?.1;
    }
}
/// `||site^`, `|baş`, `*`, `^` kurallı reklam kalıbı
pub fn pattern(p: &str, url: &str, host_at: usize) -> bool {
    fn at(p: &[u8], u: &[u8]) -> bool {
        let (mut i, mut j, mut star) = (0, 0, None);
        loop {
            if i == p.len() {
                return true;
            }
            if p[i] == b'*' {
                star = Some((i + 1, j));
                i += 1;
                continue;
            }
            if p[i] == b'|' && i + 1 == p.len() {
                if j == u.len() {
                    return true;
                }
            } else if j < u.len() && (p[i] == u[j] || p[i] == b'^' && !(u[j].is_ascii_alphanumeric() || matches!(u[j], b'_' | b'-' | b'.' | b'%'))) {
                i += 1;
                j += 1;
                continue;
            } else if j == u.len() && p[i] == b'^' && i + 1 == p.len() {
                return true;
            }
            match star {
                Some((pi, uj)) if uj < u.len() => {
                    star = Some((pi, uj + 1));
                    (i, j) = (pi, uj + 1);
                }
                _ => return false,
            }
        }
    }
    let u = url.as_bytes();
    if let Some(r) = p.strip_prefix("||") {
        let end = url[host_at..].find('/').map_or(url.len(), |i| i + host_at);
        return at(r.as_bytes(), &u[host_at..]) || (host_at..end).any(|i| u[i] == b'.' && at(r.as_bytes(), &u[i + 1..]));
    }
    match p.strip_prefix('|') {
        Some(r) => at(r.as_bytes(), u),
        None => {
            let first = p.as_bytes()[0];
            (0..u.len()).any(|i| (first == u[i] || matches!(first, b'*' | b'^')) && at(p.as_bytes(), &u[i..]))
        }
    }
}
impl Block {
    pub fn load() -> Self {
        let mut s = String::new();
        let _ = flate2::read::GzDecoder::new(&include_bytes!("../assets/engel.gz")[..]).read_to_string(&mut s);
        let mut p = s.splitn(3, "\n@\n");
        let mut set = || p.next().unwrap_or("").lines().filter(|l| !l.is_empty()).map(Box::from).collect::<Vec<Box<str>>>();
        let (h, a, pats) = (set(), set(), set());
        Self { hosts: h.into_iter().collect(), allow: a.into_iter().collect(), pats }
    }
    /// Yalnızca sunucu adına bakar (Linux'ta sistem motorunun bağlantıları için)
    pub fn server(&self, h: &str) -> bool {
        under(&self.allow, h).is_none() && under(&self.hosts, h).is_some()
    }
    /// Sayfa içi istek engellensin mi? `top`: sayfanın adresi
    pub fn hit(&self, u: &Url, top: &Url) -> bool {
        let Some(h) = u.host_str() else { return false };
        if site(h) == top.host_str().map(site).unwrap_or_default() || under(&self.allow, h).is_some() {
            return false;
        }
        if under(&self.hosts, h).is_some() {
            return true;
        }
        let s = u.as_str().to_ascii_lowercase();
        let at = s.find("://").map_or(0, |i| i + 3);
        self.pats.iter().any(|p| pattern(p, &s, at))
    }
}

/// Kayıtlı alan adı (`a.b.ornek.com.tr` → `ornek.com.tr`)
pub fn site(h: &str) -> String {
    if h.parse::<IpAddr>().is_ok() || h.starts_with('[') {
        return h.into();
    }
    psl::domain_str(h).unwrap_or(h).to_string()
}

// ---- çerezler ----

#[derive(Clone, Debug)]
struct Cookie {
    name: String,
    value: String,
    domain: String,
    exact: bool,
    path: String,
    secure: bool,
    /// Betikler bu çerezi göremez
    hidden: bool,
    /// 0 yok/None, 1 Lax, 2 Strict
    same: u8,
    end: Option<Instant>,
}
/// Çerez ya da localStorage her değişince artar: diske yazılacak yeni bir şey var (hatir.rs)
pub static KEPT: AtomicU64 = AtomicU64::new(0);
/// 1970'ten beri geçen saniye
pub fn unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// Çerezin Expires tarihi (RFC 6265 5.1.1), 1970'ten beri saniye olarak
pub(crate) fn date(s: &str) -> Option<i64> {
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    for t in s.split(|c: char| !(c.is_ascii_alphanumeric() || c == ':')).filter(|t| !t.is_empty()) {
        let n = t.parse::<i64>().ok();
        if time.is_none() && t.contains(':') {
            let mut p = t.split(':').map(|x| x.parse::<i64>().ok());
            time = match (p.next()?, p.next()?, p.next().flatten()) { (Some(h @ 0..24), Some(m @ 0..60), Some(s @ 0..60)) => Some(h * 3600 + m * 60 + s), _ => return None };
        } else if let (None, Some(d @ 1..=31), true) = (day, n, t.len() < 3) { day = Some(d) }
        else if let (None, Some(m)) = (month, t.get(..3).and_then(|m| "janfebmaraprmayjunjulaugsepoctnovdec".find(&m.to_ascii_lowercase()).filter(|i| i % 3 == 0))) { month = Some(m as i64 / 3 + 1) }
        else if let (None, Some(y)) = (year, n) { year = Some(match y { 0..70 => y + 2000, 70..100 => y + 1900, _ => y }) }
    }
    let (t, d, m, y) = (time?, day?, month?, year.filter(|y| (1601..10_000).contains(y))?);
    // Mart'la başlayan yılda artık gün en sona düşer
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some((365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468) * 86_400 + t)
}
#[derive(Default)]
pub struct Jar(HashMap<String, Vec<Cookie>>);
impl Jar {
    pub fn set(&mut self, u: &Url, line: &str) {
        let Some(host) = u.host_str().map(|h| h.to_ascii_lowercase()) else { return };
        let mut it = line.split(';');
        // Adsız çerez: `document.cookie = "deneme"`. Adlı bir çerez gibi görünemez
        let (n, v) = it.next().map_or(("", ""), |p| p.split_once('=').unwrap_or(("", p)));
        let (n, v) = (n.trim(), v.trim());
        if n.is_empty() && (v.is_empty() || v.contains('=') || v.starts_with("__")) || n.len() + v.len() > 4096 || line.len() > 8192 || line.bytes().any(|b| b < 32 && b != b'\t') {
            return;
        }
        let dir = u.path().rsplit_once('/').map_or("/", |x| if x.0.is_empty() { "/" } else { x.0 });
        let mut c = Cookie { name: n.into(), value: v.into(), domain: host.clone(), exact: true, path: dir.into(), secure: false, hidden: false, same: 1, end: None };
        let mut aged = false;
        for a in it {
            let (k, v) = a.split_once('=').unwrap_or((a, ""));
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "domain" => {
                    let d = v.trim_start_matches('.').to_ascii_lowercase();
                    if d.is_empty() {
                        continue;
                    }
                    // Başka sitenin ya da ".com.tr" gibi ortak uzantının çerezi yazılamaz
                    if !(host == d || host.ends_with(&format!(".{d}"))) || psl::domain_str(&d).is_none() && host != d {
                        return;
                    }
                    (c.domain, c.exact) = (d, false);
                }
                "path" if v.starts_with('/') => c.path = v.into(),
                "secure" => c.secure = true,
                "httponly" => c.hidden = true,
                "samesite" => c.same = match v.to_ascii_lowercase().as_str() { "none" => 0, "strict" => 2, _ => 1 },
                "max-age" => {
                    if let Ok(s) = v.parse::<i64>() {
                        aged = true;
                        c.end = Some(Instant::now() + Duration::from_secs(s.clamp(0, 34_560_000) as u64));
                    }
                }
                // Geçmiş tarih silme demektir. Max-Age varsa o geçerlidir
                "expires" if !aged => {
                    if let Some(t) = date(v) { c.end = Some(Instant::now() + Duration::from_secs((t - unix()).clamp(0, 34_560_000) as u64)) }
                }
                _ => {}
            }
        }
        let tls = u.scheme() == "https";
        if c.secure && !tls || c.same == 0 && !c.secure || n.starts_with("__Secure-") && !c.secure || n.starts_with("__Host-") && !(c.secure && c.exact && c.path == "/") {
            return;
        }
        let v = self.0.entry(site(&host)).or_default();
        // Şifresiz bağlantı güvenli çerezin üstüne yazamaz
        if !tls && v.iter().any(|o| o.name == c.name && o.secure) {
            return;
        }
        v.retain(|o| !(o.name == c.name && o.domain == c.domain && o.path == c.path) && o.end.is_none_or(|e| e > Instant::now()));
        if c.end.is_none_or(|e| e > Instant::now()) && v.len() < 150 {
            v.push(c);
        }
        KEPT.fetch_add(1, Relaxed);
    }
    /// Süresi belli çerezler: `set` ile geri verilecek adres ve satır, bittiği an (1970'ten beri saniye). Oturumluklar burada yoktur
    pub fn dump(&self) -> Vec<(String, String, i64)> {
        let (now, at) = (Instant::now(), unix());
        self.0.values().flatten().filter_map(|c| {
            let left = c.end?.checked_duration_since(now).filter(|d| d.as_secs() > 0)?;
            let l = [format!("{}={}; Path={}; SameSite={}", c.name, c.value, c.path, ["None", "Lax", "Strict"][c.same as usize]).as_str(), if c.exact { "" } else { "; Domain=" }, if c.exact { "" } else { &c.domain }, if c.secure { "; Secure" } else { "" }, if c.hidden { "; HttpOnly" } else { "" }].concat();
            Some((format!("https://{}/", c.domain), l, at + left.as_secs() as i64))
        }).collect()
    }
    /// document.cookie: HttpOnly çerezler görünmez
    pub fn script(&self, u: &Url) -> String {
        self.list(u, false, false, true)
    }
    pub fn from_script(&mut self, u: &Url, line: &str) {
        let n = line.split(';').next().and_then(|p| p.split_once('=')).map_or("", |p| p.0.trim());
        let own = u.host_str().is_some_and(|h| self.0.get(&site(h)).into_iter().flatten().any(|c| c.hidden && c.name == n));
        // Betik HttpOnly çerezin üstüne yazamaz, böyle bir çerez de oluşturamaz
        if !own && !line.split(';').skip(1).any(|a| a.trim().eq_ignore_ascii_case("httponly")) { self.set(u, line) }
    }
    /// `cross`: isteği başka bir site mi başlattı, `post`: gövdeli mi
    pub fn get(&self, u: &Url, cross: bool, post: bool) -> String {
        self.list(u, cross, post, false)
    }
    fn list(&self, u: &Url, cross: bool, post: bool, script: bool) -> String {
        let Some(host) = u.host_str() else { return String::new() };
        let now = Instant::now();
        let mut v: Vec<&Cookie> = self.0.get(&site(host)).into_iter().flatten().filter(|c| {
            (host == c.domain || !c.exact && host.ends_with(&format!(".{}", c.domain)))
                && (u.path() == c.path || u.path().starts_with(&c.path) && (c.path.ends_with('/') || u.path().as_bytes().get(c.path.len()) == Some(&b'/')))
                && (!c.secure || u.scheme() == "https")
                && c.end.is_none_or(|e| e > now)
                && !(script && c.hidden)
                && !(cross && (c.same == 2 || c.same == 1 && post))
        }).collect();
        v.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
        v.iter().map(|c| if c.name.is_empty() { c.value.clone() } else { format!("{}={}", c.name, c.value) }).collect::<Vec<_>>().join("; ")
    }
    pub fn clear(&mut self) {
        self.0.clear();
        KEPT.fetch_add(1, Relaxed);
    }
    /// Sitenin çerezlerini siler; kaç tane olduğunu döndürür
    pub fn forget(&mut self, site: &str) -> usize {
        KEPT.fetch_add(1, Relaxed);
        self.0.remove(site).map_or(0, |l| l.len())
    }
    pub fn count(&self) -> usize {
        self.0.values().map(|v| v.len()).sum()
    }
}

// ---- istemci ----

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}
type Stream = Box<dyn Io>;
/// HTTP/2 bağlantısı: aynı anda pek çok istek taşır
type Many = h2::client::SendRequest<bytes::Bytes>;
/// İsteğin gideceği bağlantı
enum Line { One(Stream), Many(Many) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Page,
    Style,
    Image,
    Script,
    /// Betiğin kendi isteği (fetch, XMLHttpRequest)
    Fetch,
}
/// Parça parça gelen yanıt
pub enum Flow { Head(u16, String, HashMap<String, String>), Data(Vec<u8>), /** hata nedeni */ End(Option<String>) }
/// Yanıtın parçaları geldikçe buraya verilir; sıkıştırılmış yanıtlar bütün olarak döner
#[derive(Clone)]
pub struct Live(pub Arc<dyn Fn(Flow) + Send + Sync>);
impl std::fmt::Debug for Live { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Live") } }
/// Betik isteğinin ayrıntıları
#[derive(Clone, Debug, Default)]
pub struct Extra {
    pub method: String,
    pub heads: Vec<(String, String)>,
    pub ctype: String,
    pub live: Option<Live>,
    /// Canlı bağlantıya (WebSocket) sayfanın sonradan söyledikleri: ilk bayt iletinin türü
    pub pipe: Option<Pipe>,
}
#[derive(Clone)]
pub struct Pipe { pub to: tokio::sync::mpsc::UnboundedSender<Vec<u8>>, from: Arc<Mutex<Option<tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>>>> }
impl Pipe {
    pub fn new() -> Self { let (to, from) = tokio::sync::mpsc::unbounded_channel(); Self { to, from: Arc::new(Mutex::new(Some(from))) } }
    pub fn take(&self) -> Option<tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>> { self.from.lock().unwrap().take() }
}
impl std::fmt::Debug for Pipe { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Pipe") } }
#[derive(Clone, Debug)]
pub struct Req {
    pub url: Url,
    pub kind: Kind,
    /// Form gövdesi (POST)
    pub body: Option<Vec<u8>>,
    /// İsteği başlatan sayfa
    pub from: Option<Url>,
    pub extra: Option<Box<Extra>>,
    pub within: Within,
}
/// Başka sitenin sayfasında duran sayfanın (iframe) çerezleri ve kayıtları, dıştaki siteye göre ayrı tutulur:
/// aynı içeriği (video, reklam, beğen düğmesi) koyan siteler kullanıcıyı birbirinin üstünden tanıyamaz
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Within {
    /// iframe'in kendisi açılıyor
    pub frame: bool,
    /// Dıştaki site
    pub part: Option<Arc<str>>,
}
impl Req {
    pub fn new(url: Url, kind: Kind, from: Option<Url>) -> Self {
        Self { url, kind, body: None, from, extra: None, within: Within::default() }
    }
}
/// Sayfanın geldiği adres: aynı siteye sorgusuyla, başkasına yalnız kökü söylenir; https'ten http'ye hiçbir şey söylenmez
pub fn referrer(from: &Url, to: &Url) -> Option<String> {
    if !from.scheme().starts_with("http") || from.scheme() == "https" && to.scheme() != "https" { return None }
    Some(if from.origin() == to.origin() { from[..url::Position::AfterQuery].to_string() } else { format!("{}/", from.origin().ascii_serialization()) })
}
/// Yanıta bizim yazdığımız: `document.referrer`
pub const CAME: &str = "kizil-gelinen";
#[derive(Debug)]
pub struct Resp {
    pub url: Url,
    pub status: u16,
    pub head: HashMap<String, String>,
    pub body: Vec<u8>,
    /// Gövde indirilmedi: gösterilemeyen dosya
    pub file: Option<(String, u64)>,
}
impl Resp {
    /// Sayfa istenmişken adı da eki de olmayan küçük bir dosya geldi: site bizi tarayıcı saymamış olabilir (ups.com).
    /// İçeriğe bakıp sayfa saymak güvenli olmaz; başka adla ya da sistem motoruyla yeniden sorulur
    pub fn odd(&self) -> bool {
        self.file.as_ref().is_some_and(|f| f.1 < 64 << 10) && !self.head.contains_key("content-disposition") && !self.url.path().rsplit('/').next().unwrap_or("").contains('.')
            && matches!(self.mime().as_str(), "application/octet-stream" | "binary/octet-stream" | "application/x-binary" | "application/x-unknown-content-type" | "application/force-download")
    }
    pub fn mime(&self) -> String { mime_of(self.head.get("content-type").map_or("", String::as_str)).0 }
}

pub struct Net {
    server: RwLock<Option<Server>>,
    cache: Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>,
    /// IPv6'sı geciken siteler: bu ana dek önce IPv4 denenir
    four: Mutex<HashMap<String, Instant>>,
    /// Şifreli DNS'e art arda kaç kez ulaşılamadı, ne zamana kadar denenmeyecek
    down: Mutex<(u32, Option<Instant>)>,
    tls: TlsConnector,
    /// Sitelerle kurulan bağlantılar HTTP/2 de konuşabilir
    tls2: TlsConnector,
    /// Açık HTTP/2 bağlantıları: yeri → kendisi, yerel ağda mı, son kullanıldığı an
    many: Mutex<HashMap<String, (Many, bool, Instant)>>,
    /// HTTP/2 istemeyen siteler
    single: Mutex<HashSet<String>>,
    /// Boştaki bağlantılar: yeri, boşaldığı an, kendisi, yerel ağdaki bir cihaza mı
    idle: Mutex<Vec<(String, Instant, Stream, bool)>>,
    /// Bir bağlantı boşalınca haber verir
    fresh: tokio::sync::Notify,
    /// Her siteye aynı anda açılan bağlantıların sırası: hepsi, içinden resimler
    lanes: Mutex<HashMap<String, Arc<(tokio::sync::Semaphore, tokio::sync::Semaphore)>>>,
    pub jar: Mutex<Jar>,
    /// Başka sitelerin içindeki sayfaların çerezleri: dıştaki site → çerezler
    parts: Mutex<HashMap<Arc<str>, Jar>>,
    hsts: Mutex<HashSet<String>>,
    /// https desteklemediği görülen siteler
    plain: Mutex<HashSet<String>>,
    /// Kısa ad söylenen siteler: uzun adı robot sanıp geri çevirdiler
    short: Mutex<HashSet<String>>,
    /// Diskte saklanan dosyalar
    pub kept: Arc<onbellek::Store>,
    /// Sayfa inerken istenmeye başlanan dosyalar
    early: Mutex<HashMap<String, (Instant, tokio::sync::oneshot::Receiver<Result<Resp, String>>)>>,
    /// Gizli sekmelerin ağı aynı listeyi kullanır
    pub block: Arc<RwLock<Block>>,
    pub adblock: AtomicBool,
    pub https_only: AtomicBool,
    pub blocked: AtomicU64,
    /// Aktarıcı reklam sunucularına bağlanmasın (eklenti çalışmayan görünümler için)
    strict: bool,
    /// Açık eklentiler; gizli sekmelerin ağında ve kutuda hep boş
    kit: RwLock<Arc<Kit>>,
    limit: tokio::sync::Semaphore,
    /// HTTP/2 isteklerinin sınırı
    broad: tokio::sync::Semaphore,
    /// Kutudaki sayfanın ağı: her şey pencereden istenir
    far: Option<Arc<crate::uzak::Link>>,
}

#[cfg(windows)]
macro_rules! wide { () => { "Windows NT 10.0; Win64; x64" } }
#[cfg(target_os = "macos")]
macro_rules! wide { () => { "Macintosh; Intel Mac OS X 10_15_7" } }
#[cfg(not(any(windows, target_os = "macos")))]
macro_rules! wide { () => { "X11; Linux x86_64" } }
macro_rules! own { () => { concat!("KizilFire/", env!("CARGO_PKG_VERSION"), " Kizil/", env!("CARGO_PKG_VERSION")) } }
/// Sitelere giden ad. Çok site tarayıcının yeteneğini adından anlar, tanımadığına yarım ya da boş sayfa verir (ups.com,
/// microsoft.com, duolingo.com). Bu yüzden öteki tarayıcılardaki gibi, betik motorunun geldiği Chrome sürümü de yazar
static WIDE: LazyLock<String> = LazyLock::new(|| format!("Mozilla/5.0 ({}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{}.0.0.0 Safari/537.36 {}", wide!(), ates::chrome(), own!()));
/// Yalnızca kendi adımız
const BRIEF: &str = concat!("Mozilla/5.0 (compatible) ", own!());
/// Kısa adla açılan sayfanın yanıtına konan başlık: kutudaki sayfa da kendini aynı adla tanıtsın
const NAMED: &str = "kizil-kisa-ad";

/// Bir siteye aynı anda en çok bu kadar bağlantı açılır, öteki tarayıcılardaki gibi: fazlasını bekleten ya da kesen siteler var (meb.gov.tr, mgm.gov.tr)
const LANES: usize = 6;
/// Betiğin bundan uzun süren isteği (canlı akış gibi hiç bitmeyebilir) arkasındakilerin sırasını tutmaz. Resim, stil ve betik
/// dosyaları tutar: yavaş internette sıra genişlerse hepsi birden yavaşlar
const HOLD: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
fn place(u: &Url) -> String { format!("{} {} {}", u.scheme(), u.host_str().unwrap_or(""), u.port_or_known_default().unwrap_or(80)) }

/// Sunucunun yanıta başlaması için beklenen süre. Başlayan indirme, veri geldiği sürece kesilmez: yavaş okul
/// internetinde birkaç megabaytlık bir simülasyon dakikalar sürebilir
fn patience(k: Kind) -> Duration { Duration::from_secs(match k { Kind::Page | Kind::Fetch => 60, _ => 20 }) }
/// Başlayan yanıtta hiç veri gelmeden geçebilecek süre
const LULL: Duration = Duration::from_secs(30);
/// Bir yanıtın tamamı en çok bu kadar sürer
const WHOLE: Duration = Duration::from_secs(1800);

/// Yanıtın açılmış hâli en çok bu kadar olur. YouTube'un ve Scratch'in tek betiği 4 MB'tan büyüktür
fn limits(k: Kind) -> usize {
    match k { Kind::Page => 16 << 20, Kind::Style => 6 << 20, Kind::Image | Kind::Script => 24 << 20, Kind::Fetch => 32 << 20 }
}

/// Güvenilen sertifika kurumları. Linux'ta sisteme eklenenler de sayılır: okul ve iş yeri ağları kendi
/// sertifikasını oraya kurar, sistem motoru da aynı listeyi kullanır
fn trusted() -> rustls::RootCertStore {
    let mut roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    #[cfg(target_os = "linux")]
    if let Ok(l) = <rustls::pki_types::CertificateDer as rustls::pki_types::pem::PemObject>::pem_file_iter("/etc/ssl/certs/ca-certificates.crt") {
        l.flatten().for_each(|c| drop(roots.add(c)));
    }
    roots
}

impl Net {
    pub fn new(dns: &str) -> Arc<Self> {
        #[allow(unused_mut)]
        let mut roots = trusted();
        #[cfg(feature = "cek")]
        if let Some(l) = std::env::var_os("KOK").and_then(|p| <rustls::pki_types::CertificateDer as rustls::pki_types::pem::PemObject>::pem_file_iter(p).ok()) {
            l.flatten().for_each(|c| drop(roots.add(c)));
        }
        Self::with_roots(dns, roots)
    }
    /// Kutudaki sayfanın ağı: kendisi hiçbir yere bağlanmaz
    pub fn far(l: Arc<crate::uzak::Link>) -> Arc<Self> {
        let mut n = Self::with_roots("", rustls::RootCertStore::empty());
        if let Some(n) = Arc::get_mut(&mut n) { n.far = Some(l) }
        n
    }
    /// Açık eklentiler
    pub fn kit(&self) -> Arc<Kit> { self.kit.read().unwrap().clone() }
    pub fn equip(&self, k: Kit) { *self.kit.write().unwrap() = k.into() }
    pub fn link(&self) -> Option<&Arc<crate::uzak::Link>> { self.far.as_ref() }
    /// Gizli sekmelerin ağı: çerezi, bağlantısı ve belleği ayrıdır, yalnızca reklam listesi ortaktır
    pub fn quiet(&self, dns: &str) -> Arc<Self> {
        Self::make(dns, trusted(), self.block.clone(), true)
    }
    /// Gizli sekmeler kapandı: gezinmeden kalan her şey silinir
    pub fn forget(&self) {
        self.clear_cookies();
        self.cache.lock().unwrap().clear();
        self.four.lock().unwrap().clear();
        self.idle.lock().unwrap().clear();
        self.many.lock().unwrap().clear();
        self.single.lock().unwrap().clear();
        self.hsts.lock().unwrap().clear();
        self.plain.lock().unwrap().clear();
        self.short.lock().unwrap().clear();
        self.early.lock().unwrap().clear();
    }
    pub(crate) fn with_roots(dns: &str, roots: rustls::RootCertStore) -> Arc<Self> {
        Self::make(dns, roots, Arc::default(), cfg!(target_os = "linux"))
    }
    fn make(dns: &str, roots: rustls::RootCertStore, block: Arc<RwLock<Block>>, strict: bool) -> Arc<Self> {
        // Sertifika doğrulaması her zaman açıktır; kapatan bir ayar yoktur
        #[allow(deprecated)]
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let mut cfg = rustls::ClientConfig::builder_with_provider(crypto).with_safe_default_protocol_versions().expect("tls").with_root_certificates(roots).with_no_client_auth();
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        let mut cfg2 = cfg.clone();
        cfg2.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        Arc::new(Self {
            server: RwLock::new(server(dns)),
            cache: Mutex::default(),
            four: Mutex::default(),
            down: Mutex::default(),
            tls: TlsConnector::from(Arc::new(cfg)),
            tls2: TlsConnector::from(Arc::new(cfg2)),
            many: Mutex::default(),
            single: Mutex::default(),
            idle: Mutex::default(),
            fresh: tokio::sync::Notify::new(),
            lanes: Mutex::default(),
            jar: Mutex::default(),
            parts: Mutex::default(),
            hsts: Mutex::default(),
            plain: Mutex::default(),
            short: Mutex::default(),
            kept: Arc::default(),
            early: Mutex::default(),
            block,
            adblock: AtomicBool::new(true),
            https_only: AtomicBool::new(false),
            blocked: AtomicU64::new(0),
            strict,
            kit: RwLock::default(),
            far: None,
            limit: tokio::sync::Semaphore::new(24),
            broad: tokio::sync::Semaphore::new(100),
        })
    }
    pub fn set_dns(&self, id: &str) {
        *self.server.write().unwrap() = server(id);
        self.cache.lock().unwrap().clear();
        *self.down.lock().unwrap() = (0, None);
    }
    pub fn dns_name(&self) -> String {
        self.server.read().unwrap().as_ref().map_or("sistem (şifresiz)".into(), |s| s.host.clone())
    }

    async fn secure_tls(&self, host: &str, s: TcpStream, wait: u64) -> R<TlsStream<TcpStream>> { Self::shake(&self.tls, host, s, wait).await }
    async fn shake(tls: &TlsConnector, host: &str, s: TcpStream, wait: u64) -> R<TlsStream<TcpStream>> {
        let name = rustls::pki_types::ServerName::try_from(host.trim_matches(['[', ']']).to_string()).map_err(|_| err("adres geçersiz"))?;
        timeout(Duration::from_secs(wait), tls.connect(name, s)).await.map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "güvenli bağlantı zaman aşımına uğradı"))?
    }

    /// Şifreli DNS sorgusu (DoH), sayfalarla aynı HTTP kodunu kullanır.
    async fn doh(&self, sv: &Server, name: &str, kind: u16) -> R<(Vec<IpAddr>, u32)> {
        let q = query(name, kind)?;
        let work = async {
            let key = format!("dns {}", sv.host);
            let mut head = format!("POST {} HTTP/1.1\r\nHost: {}\r\nAccept: application/dns-message\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\n\r\n", sv.path, sv.host, q.len()).into_bytes();
            head.extend(&q);
            if let Some((mut s, _)) = self.reuse(&key, false) {
                if let Ok((h, b, keep)) = exchange(&mut s, &head, false, 65535, &|_, _| false, None, &|_, _, _, _| (), LULL).await {
                    if h.0 == 200 {
                        if keep { self.keep(key, s, false) }
                        return parse(&b);
                    }
                }
            }
            let ips = if sv.ips.is_empty() { system(&sv.host).await? } else { sv.ips.clone() };
            let s = race(ips, 443).await.ok_or_else(|| err("DNS sunucusuna ulaşılamadı"))?;
            let mut s: Stream = Box::new(self.secure_tls(&sv.host, s, 10).await?);
            let (h, b, keep) = exchange(&mut s, &head, false, 65535, &|_, _| false, None, &|_, _, _, _| (), LULL).await?;
            if h.0 != 200 {
                return Err(err("DNS sunucusu isteği reddetti"));
            }
            if keep { self.keep(key, s, false) }
            parse(&b)
        };
        timeout(Duration::from_secs(4), work).await.map_err(|_| err("DNS yanıt vermedi"))?
    }

    /// IPv4 ve IPv6 adreslerini birlikte sorar. Yalnızca IPv4 kullanmak, onu yüzlerce aboneyle paylaşan internet
    /// bağlantılarında sitelere kalabalık bir adresten gelmek olurdu; Google böyle adreslere robot denetimi gösterebiliyor
    async fn both(&self, sv: &Server, name: &str) -> R<(Vec<IpAddr>, u32)> {
        let (mut a, mut b) = (std::pin::pin!(self.doh(sv, name, 1)), std::pin::pin!(self.doh(sv, name, 28)));
        let (a, early) = match either(async { (true, a.as_mut().await) }, async { (false, b.as_mut().await) }).await {
            (true, r) => (r, None),
            (false, r) => (a.await, Some(r)),
        };
        let b = match early {
            Some(r) => Some(r),
            // IPv4 geldiyse öteki uzun beklenmez
            None => timeout(Duration::from_millis(if a.as_ref().is_ok_and(|a| !a.0.is_empty()) { 300 } else { 4000 }), b).await.ok(),
        };
        match (a, b) {
            (Ok((mut v, t)), Some(Ok((w, u)))) => { v.extend(w); Ok((v, t.min(u))) }
            (Err(_), Some(Ok(b))) if !b.0.is_empty() => Ok(b),
            (a, _) => a,
        }
    }

    /// Şifreli DNS'in yanıtı; ulaşılamıyorsa None. Okul ağı onu hep engelliyorsa gittikçe seyrek ve kısa süre denenir:
    /// yoksa her dakika bir sayfa dört saniye beklerdi
    async fn hidden(&self, sv: &Server, name: &str) -> Option<(Vec<IpAddr>, u32)> {
        let (n, until) = *self.down.lock().unwrap();
        if until.is_some_and(|t| t > Instant::now()) { return None }
        let ask = async {
            if six() { return self.both(sv, name).await }
            match self.doh(sv, name, 1).await {
                Ok(a) if a.0.is_empty() => self.doh(sv, name, 28).await,
                r => r,
            }
        };
        let r = timeout(Duration::from_millis(if n == 0 { 8000 } else { 800 }), ask).await.unwrap_or_else(|_| Err(err("DNS yanıt vermedi")));
        // "DNS hatası" sunucunun bu ad için verdiği yanıttır: sunucuya ulaşılmıştır
        let lost = r.as_ref().is_err_and(|e| !e.to_string().starts_with("DNS hatası"));
        let mut d = self.down.lock().unwrap();
        // Aynı anda sorulan adlar bir kez sayılır
        if lost && d.0 == n { *d = (n + 1, Some(Instant::now() + Duration::from_secs(60 << n.min(3)))) } else if !lost { *d = (0, None) }
        r.ok()
    }

    /// Adreslere bağlanır. IPv6'sı geciken site bir süre hep IPv4'le açılır: adresimiz istekten isteğe değişirse
    /// site geçilmiş robot denetimini tanımaz, yeniden sorar
    async fn connect(&self, host: &str, ips: Vec<IpAddr>, port: u16) -> Option<TcpStream> {
        let first = ips.first().is_some_and(IpAddr::is_ipv6);
        let s = race(ips, port).await?;
        if first && s.peer_addr().is_ok_and(|a| a.is_ipv4()) {
            let mut m = self.four.lock().unwrap();
            m.retain(|_, t| *t > Instant::now());
            m.insert(site(&host.to_ascii_lowercase()), Instant::now() + Duration::from_secs(1800));
        }
        Some(s)
    }

    /// Bilgisayarın kendi DNS'i. Linux yanıtları saklamaz: aynı siteye açılan her bağlantı yeniden sorardı. Chrome gibi bir
    /// dakika saklanır; adrese bağlanılamazsa unutulur
    async fn plain(&self, name: &str) -> R<Vec<IpAddr>> {
        let key = format!("={name}");
        let known = self.cache.lock().unwrap().get(&key).filter(|c| c.1 > Instant::now()).map(|c| c.0.clone());
        if let Some(v) = known { return Ok(v) }
        let v = system(name).await?;
        let mut c = self.cache.lock().unwrap();
        if c.len() > 4000 { c.clear() }
        if !v.is_empty() { c.insert(key, (v.clone(), Instant::now() + Duration::from_secs(60))); }
        Ok(v)
    }

    /// `tls`: bağlantı sertifikayla doğrulanacak
    async fn resolve(&self, name: &str, tls: bool) -> R<Vec<IpAddr>> {
        if let Ok(ip) = name.trim_matches(['[', ']']).parse::<IpAddr>() {
            return Ok(vec![ip]);
        }
        let name = name.to_ascii_lowercase();
        let four = self.four.lock().unwrap().get(&site(&name)).is_some_and(|t| *t > Instant::now());
        let sv = self.server.read().unwrap().clone();
        let Some(sv) = sv.filter(|_| !local_name(&name)) else { return Ok(arrange(self.plain(&name).await?, six(), four)) };
        let known = self.cache.lock().unwrap().get(&name).filter(|c| c.1 > Instant::now()).map(|c| c.0.clone());
        let mut v = if let Some(v) = known { v } else {
            // Şifreli DNS'e ulaşılamıyorsa internetsiz bırakma
            let (v, ttl) = match self.hidden(&sv, &name).await { Some(r) => r, None => (system(&name).await?, 30) };
            let mut c = self.cache.lock().unwrap();
            if c.len() > 4000 {
                c.clear();
            }
            c.insert(name, (v.clone(), Instant::now() + Duration::from_secs(ttl.clamp(30, 3600) as u64)));
            v
        };
        // İnternetteki bir ad yerel ağdaki cihazı gösteriyorsa saldırı olabilir (DNS rebinding). Şifreli bağlantıda cihaz o adın
        // sertifikasını gösteremeyeceği için tehlike yoktur; okul ağları kendi sunucularını böyle gösterebilir
        let bad = |i: &IpAddr| private(i) && !(tls && lan(i));
        if v.iter().any(bad) {
            v.retain(|i| !bad(i));
            if v.is_empty() {
                return Err(err("Bu ad yerel ağınızdaki bir cihaza yönlendiriyor; güvenlik için engellendi."));
            }
        }
        Ok(arrange(v, six(), four))
    }

    /// `public`: isteği internetteki bir sayfa yapıyor; yerel ağdaki cihaza açılmış bağlantı ona verilmez
    fn reuse(&self, key: &str, public: bool) -> Option<(Stream, bool)> {
        let mut v = self.idle.lock().unwrap();
        v.retain(|c| c.1.elapsed() < Duration::from_secs(40));
        v.iter().rposition(|c| c.0 == key && !(public && c.3)).map(|i| v.swap_remove(i)).map(|c| (c.2, c.3))
    }
    fn keep(&self, key: String, s: Stream, near: bool) {
        let mut v = self.idle.lock().unwrap();
        if v.len() >= 40 {
            v.remove(0);
        }
        v.push((key, Instant::now(), s, near));
        drop(v);
        self.fresh.notify_waiters();
    }
    /// Siteye açık HTTP/2 bağlantısı
    fn joined(&self, key: &str, public: bool) -> Option<(Many, bool)> {
        let mut m = self.many.lock().unwrap();
        m.retain(|_, c| c.2.elapsed() < Duration::from_secs(90));
        let c = m.get_mut(key).filter(|c| !(public && c.1))?;
        c.2 = Instant::now();
        Some((c.0.clone(), c.1))
    }
    fn part(&self, key: &str) { self.many.lock().unwrap().remove(key); }
    /// Siteye HTTP/2 bağlantısı kurulunca döner
    async fn gathered(&self, key: &str) {
        loop {
            let mut wait = std::pin::pin!(self.fresh.notified());
            wait.as_mut().enable();
            if self.many.lock().unwrap().contains_key(key) { return }
            wait.await;
        }
    }
    /// Siteye açılmış bir bağlantı boşalınca onu verir
    async fn freed(&self, key: &str, public: bool) -> (Line, bool) {
        loop {
            let mut wait = std::pin::pin!(self.fresh.notified());
            wait.as_mut().enable();
            if let Some((m, near)) = self.joined(key, public) { return (Line::Many(m), near) }
            if let Some((s, near)) = self.reuse(key, public) { return (Line::One(s), near) }
            wait.await;
        }
    }
    fn lane(&self, u: &Url) -> Arc<(tokio::sync::Semaphore, tokio::sync::Semaphore)> {
        use tokio::sync::Semaphore;
        let mut l = self.lanes.lock().unwrap();
        if l.len() > 500 { l.retain(|_, s| Arc::strong_count(s) > 1) }
        l.entry(place(u)).or_insert_with(|| Arc::new((Semaphore::new(LANES), Semaphore::new(LANES - 2)))).clone()
    }
    /// Yeni bağlantı açar; yanında yerel ağdaki bir cihaza mı açıldığını verir. Bazı siteler aynı anda gelen bağlantıların bir
    /// kısmını yanıtsız bırakır ya da keser; o zaman bir kez daha denenir
    async fn dial(&self, u: &Url, public: bool) -> R<(Line, bool)> { self.dial_as(u, public, false).await }
    /// `old`: yalnızca HTTP/1.1
    async fn dial_as(&self, u: &Url, public: bool, old: bool) -> R<(Line, bool)> {
        let tls = u.scheme() == "https";
        let host = u.host_str().ok_or_else(|| err("Adres geçersiz."))?;
        let port = u.port_or_known_default().unwrap_or(80);
        let mut last = err("Bağlantı kurulamadı.");
        for wait in [6, 10] {
            #[cfg(feature = "cek")]
            let tunnel = test_tunnel(host, port).await;
            #[cfg(not(feature = "cek"))]
            let tunnel: Option<TcpStream> = None;
            let from = Instant::now();
            let ips = if tunnel.is_some() { vec![IpAddr::from([1, 1, 1, 1])] } else { self.resolve(host, tls).await? };
            let near = ips.iter().any(private);
            // İnternetteki bir sayfa yerel ağdaki cihazlara istek gönderemez
            if public && near {
                return Err(err("Sayfa yerel ağdaki bir cihaza bağlanmak istedi; engellendi."));
            }
            if ips.is_empty() {
                return Err(err(format!("{host} bulunamadı. Adresi doğru yazdığından emin ol.")));
            }
            let found = from.elapsed();
            let s = match tunnel {
                Some(s) => s,
                None => match self.connect(host, ips, port).await {
                    Some(s) => s,
                    None => {
                        self.cache.lock().unwrap().remove(&format!("={}", host.to_ascii_lowercase()));
                        return Err(err(format!("{host} adresine bağlanılamadı.")));
                    }
                },
            };
            let joined = from.elapsed();
            let tell = || if crate::noisy() { eprintln!("bağlantı {host} ad {:?} yol {:?} şifre {:?}", found, joined - found, from.elapsed() - joined) };
            if !tls { return Ok((Line::One(Box::new(s)), near)) }
            use io::ErrorKind::*;
            let key = place(u);
            let how = if old || self.single.lock().unwrap().contains(&key) { &self.tls } else { &self.tls2 };
            match Self::shake(how, host, s, wait).await {
                Ok(s) if s.get_ref().1.alpn_protocol() == Some(b"h2") => {
                    tell();
                    let mut b = h2::client::Builder::new();
                    b.initial_window_size(4 << 20).initial_connection_window_size(12 << 20).max_header_list_size(256 << 10).enable_push(false);
                    let (m, c) = timeout(Duration::from_secs(wait), b.handshake(s)).await.map_err(|_| err("Site yanıt vermedi."))?.map_err(|_| err("Site hatalı yanıt verdi."))?;
                    let end = tokio::spawn(async move { let _ = c.await; });
                    drop(end);
                    self.many.lock().unwrap().insert(key, (m.clone(), near, Instant::now()));
                    self.fresh.notify_waiters();
                    return Ok((Line::Many(m), near));
                }
                Ok(s) => { tell(); return Ok((Line::One(Box::new(s)), near)) }
                Err(e) if matches!(e.kind(), TimedOut | ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof) => last = tls_error(e),
                Err(e) => return Err(tls_error(e)),
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        Err(last)
    }

    /// `heard`: sunucu yanıta başlayınca doğru olur
    async fn once(&self, r: &Req, u: &Url, body: Option<&[u8]>, heard: &AtomicBool, ahead: Option<&Scout>) -> R<Resp> {
        let tls = u.scheme() == "https";
        let host = u.host_str().ok_or_else(|| err("Adres geçersiz."))?;
        let port = u.port_or_known_default().unwrap_or(80);
        let cross = r.from.as_ref().is_some_and(|f| f.host_str().map(site) != Some(site(host)));
        let same = r.from.as_ref().is_some_and(|f| f.origin() == u.origin());
        let sub = r.kind != Kind::Page;
        let hostport = if u.port().is_some() { format!("{host}:{port}") } else { host.to_string() };
        let ex = r.extra.as_deref();
        let method = match ex { Some(e) if !(e.method == "POST" && body.is_none() && r.body.is_some()) => e.method.as_str(), None if body.is_some() => "POST", _ => "GET" };
        let fetch = r.kind == Kind::Fetch;
        let own_accept = ex.and_then(|e| e.heads.iter().find(|h| h.0.eq_ignore_ascii_case("accept"))).map(|h| h.1.clone());
        let mut h = format!("{method} {} HTTP/1.1\r\nHost: {hostport}\r\nUser-Agent: {}\r\nAccept: {}\r\nAccept-Language: tr-TR,tr;q=0.9,en;q=0.7\r\nAccept-Encoding: gzip, br\r\nSec-GPC: 1\r\n", &u[url::Position::BeforePath..url::Position::AfterQuery], self.agent(r.from.as_ref().filter(|_| sub).unwrap_or(u)),
            match r.kind { Kind::Page => "text/html,application/xhtml+xml,application/xml;q=0.9,image/webp,*/*;q=0.8", Kind::Style => "text/css,*/*;q=0.1", Kind::Image => "image/webp,image/png,image/svg+xml,image/*;q=0.8,*/*;q=0.5", Kind::Script => "*/*", Kind::Fetch => own_accept.as_deref().unwrap_or("*/*") });
        if r.kind == Kind::Page {
            h += "Upgrade-Insecure-Requests: 1\r\n";
        }
        // İsteğin nereden ve ne için geldiği: siteler sahte istekleri bununla ayırır, göndermeyeni eski tarayıcı ya da robot sayan var
        if tls {
            let (dest, mode) = match r.kind { Kind::Page if r.within.frame => ("iframe", "navigate"), Kind::Page => ("document", "navigate"), Kind::Style => ("style", "no-cors"), Kind::Image => ("image", "no-cors"), Kind::Script => ("script", "no-cors"), Kind::Fetch => ("empty", "cors") };
            let whence = match &r.from { None => "none", Some(_) if same => "same-origin", Some(_) if cross => "cross-site", Some(_) => "same-site" };
            h += &format!("Sec-Fetch-Dest: {dest}\r\nSec-Fetch-Mode: {mode}\r\nSec-Fetch-Site: {whence}\r\n");
            if !sub && !r.within.frame { h += "Sec-Fetch-User: ?1\r\n" }
        }
        // Başka siteye yalnızca kök adres gider; https'ten http'ye hiçbir şey gitmez
        if let Some(f) = r.from.as_ref().and_then(|f| referrer(f, u)) { h += &format!("Referer: {f}\r\n") }
        // Üçüncü taraf istekler çerez gönderemez
        // Başka kaynağa giden betik istekleri de kimlik bilgisi taşımaz
        if !(sub && cross || fetch && !same) {
            let c = self.pot(&r.within, u, |j| j.get(u, cross && r.within.part.is_none(), body.is_some()));
            if !c.is_empty() {
                h += &format!("Cookie: {c}\r\n");
            }
        }
        let origin = r.from.as_ref().map_or("null".into(), |f| f.origin().ascii_serialization());
        if let Some(b) = body {
            h += &format!("Content-Type: {}\r\nContent-Length: {}\r\n", ex.map(|e| e.ctype.as_str()).filter(|c| !c.is_empty()).unwrap_or("application/x-www-form-urlencoded"), b.len());
        } else if !matches!(method, "GET" | "HEAD" | "OPTIONS") {
            h += "Content-Length: 0\r\n";
        }
        if body.is_some() || fetch && (!same || method != "GET") {
            h += &format!("Origin: {origin}\r\n");
        }
        for (k, v) in ex.into_iter().flat_map(|e| &e.heads).filter(|h| !h.0.eq_ignore_ascii_case("accept")) {
            h += &format!("{k}: {v}\r\n");
        }
        h += "\r\n";
        let mut msg = h.into_bytes();
        msg.extend(body.unwrap_or(&[]));

        let page = r.kind == Kind::Page;
        let stop = |st: u16, h: &HashMap<String, String>| { heard.store(true, Relaxed); page && (200..300).contains(&st) && as_file(h) };
        // Akan yanıt: yönlendirme değilse ve betik okuyabilecekse parçalar beklemeden verilir
        let live = ex.and_then(|e| e.live.as_ref()).filter(|_| method != "OPTIONS");
        let begun = AtomicBool::new(false);
        let tap = |st: u16, h: &HashMap<String, String>, d: Option<Vec<u8>>| -> bool {
            let Some(l) = live else { return false };
            if let Some(d) = d { l.0(Flow::Data(d)); return true }
            if matches!(st, 301 | 302 | 303 | 307 | 308) || h.get("content-encoding").is_some_and(|e| !e.trim().is_empty() && !e.trim().eq_ignore_ascii_case("identity")) || !same && !allowed(h, r.from.as_ref()) { return false }
            begun.store(true, Relaxed);
            l.0(Flow::Head(st, u.to_string(), h.clone()));
            true
        };
        let tap: Option<Tap> = if live.is_some() { Some(&tap) } else { None };
        // Sayfanın çerezleri, dosyaları istenmeden yerine konur
        let peek = |st: u16, h: &HashMap<String, String>, c: &[String], d: &[u8]| {
            let Some(a) = ahead.filter(|_| st == 200) else { return };
            if !c.is_empty() { self.pot(&r.within, u, |j| c.iter().take(60).for_each(|c| j.set(u, c))) }
            a.feed(u, h, d);
        };
        let (most, first) = (limits(r.kind), patience(r.kind));
        let public = (sub || r.within.frame || body.is_some()) && r.from.as_ref().is_some_and(|f| !is_local(f)) && !(cfg!(feature = "cek") && std::env::var_os("YEREL").is_some());
        let key = place(u);
        let again = body.is_none() && matches!(method, "GET" | "HEAD" | "OPTIONS");
        let mut stale = false;
        // Boştaki bağlantı kullanılır. Yoksa yenisi açılır; o sırada biri boşalırsa beklenmeden o alınır
        let ((status, head, cookies), body) = loop {
            let open = if stale { None } else { self.joined(&key, public) };
            let ((s, near), old) = if let Some((m, near)) = open { ((Line::Many(m), near), true) } else if !again || stale { (self.dial(u, public).await?, false) } else {
                either(async { R::Ok((self.freed(&key, public).await, true)) }, async { Ok((self.dial(u, public).await?, false)) }).await?
            };
            let first = if old { first.min(Duration::from_secs(20)) } else { first };
            let mut s = match s {
                Line::One(s) => s,
                Line::Many(m) => {
                    match exchange2(m, u, method, &msg, body, most, &stop, tap, &peek, first).await {
                        Ok(x) => break x,
                        // Site bu istek için eskisini istiyor
                        Err(Slip::Single) => { self.single.lock().unwrap().insert(key.clone()); self.part(&key); stale = true }
                        // İstek siteye hiç ulaşmadı ya da yinelenmesi zararsız
                        Err(Slip::Unsent) if old => { self.part(&key); stale = true }
                        Err(Slip::Lost(_)) if old && again && !begun.load(Relaxed) => { self.part(&key); stale = true }
                        Err(Slip::Unsent) => { self.part(&key); return Err(err("Site bağlantıyı kapattı.")) }
                        Err(Slip::Lost(e)) => return Err(e),
                    }
                    continue;
                }
            };
            match exchange(&mut s, &msg, method == "HEAD", most, &stop, tap, &peek, first).await {
                Ok((h, b, keep)) => { if keep { self.keep(key, s, near) } break (h, b) }
                Err(_) if old && begun.load(Relaxed) => return Err(err("Yanıt yarıda kesildi.")),
                // Sunucu boştaki bağlantıyı kapatmış olabilir
                Err(_) if old => stale = true,
                Err(e) => return Err(e),
            }
        };
        if !(sub && cross || fetch && !same) {
            self.pot(&r.within, u, |j| cookies.iter().take(60).for_each(|c| j.set(u, c)));
        }
        if tls && head.get("strict-transport-security").is_some_and(|v| !v.replace(' ', "").contains("max-age=0")) {
            self.hsts.lock().unwrap().insert(host.to_string());
        }
        let file = stop(status, &head).then(|| (file_name(&head, u), head.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0)));
        Ok(Resp { url: u.clone(), status, head, body, file })
    }

    fn upgrade(&self, u: &Url) -> Url {
        let mut v = u.clone();
        if u.scheme() == "http" && !is_local(u) && u.port().is_none() {
            let _ = v.set_scheme("https");
        }
        v
    }

    /// document.cookie: betiğin görebildiği çerezler
    pub fn cookie(&self, u: &Url, w: &Within) -> String {
        match &self.far { Some(l) => l.cookie(), None => self.pot(w, u, |j| j.script(u)) }
    }
    pub fn set_cookie(&self, u: &Url, line: &str, w: &Within) {
        match &self.far { Some(l) => l.set_cookie(line), None => self.pot(w, u, |j| j.from_script(u, line)) }
    }
    /// Bu isteğin çerezlerinin durduğu yer
    fn pot<R>(&self, w: &Within, u: &Url, f: impl FnOnce(&mut Jar) -> R) -> R {
        let own = |p: &&Arc<str>| Some(&***p) != u.host_str().map(site).as_deref();
        match w.part.as_ref().filter(own) {
            Some(p) => {
                let mut m = self.parts.lock().unwrap();
                if m.len() > 100 && !m.contains_key(p) { m.clear() }
                f(m.entry(p.clone()).or_default())
            }
            None => f(&mut self.jar.lock().unwrap()),
        }
    }
    /// Bir sitenin çerezlerini, başka sitelerin içinde bıraktıkları ve kendi içindekilerle birlikte siler
    pub fn forget_site(&self, site: &str) -> usize {
        let n = self.jar.lock().unwrap().forget(site);
        let mut p = self.parts.lock().unwrap();
        p.retain(|k, _| &**k != site);
        n + p.values_mut().map(|j| j.forget(site)).sum::<usize>()
    }
    pub fn clear_cookies(&self) {
        self.jar.lock().unwrap().clear();
        self.parts.lock().unwrap().clear();
    }
    /// Bu sayfadan gidenlerde söylenen ad. PhET'in simülasyonları da yeteneği adından anlar, orada kendi adımız yeter
    pub fn agent(&self, page: &Url) -> &'static str {
        let h = page.host_str().unwrap_or("");
        if h == "phet.colorado.edu" || self.short.lock().unwrap().contains(&site(h)) { BRIEF } else { &WIDE }
    }
    /// Açılan sayfa kısa adla mı gelmişti?
    pub fn learn(&self, r: &Resp) {
        if r.head.contains_key(NAMED) { self.short.lock().unwrap().insert(site(r.url.host_str().unwrap_or(""))); }
    }
    /// Sayfa inerken bulunan dosyayı istemeye başlar; asıl istek gelince yanıtı o alır
    pub fn early(self: Arc<Self>, r: Req) {
        let Some(n) = onbellek::name(&r, &r.url) else { return };
        let (tx, rx) = tokio::sync::oneshot::channel();
        {
            let mut l = self.early.lock().unwrap();
            l.retain(|_, e| e.0.elapsed() < Duration::from_secs(30));
            if l.contains_key(&n) || l.len() > 200 { return }
            l.insert(n, (Instant::now(), rx));
        }
        tokio::spawn(async move { let _ = tx.send(self.fresh_get(r, None).await); });
    }
    /// Sayfayı açar; `scripts`: betikleri de çalışacak
    pub async fn open(self: &Arc<Self>, r: Req, scripts: bool) -> Result<Resp, String> {
        if self.far.is_some() || r.kind != Kind::Page || r.within.frame { return self.get(r).await }
        #[cfg(feature = "cek")]
        if std::env::var_os("ONCUSUZ").is_some() { return self.get(r).await }
        let s = Scout::new(self.clone(), scripts);
        self.fresh_get(r, Some(&s)).await
    }
    pub async fn get(&self, r: Req) -> Result<Resp, String> {
        if r.url.scheme() == "data" && r.kind != Kind::Page { return data(&r.url) }
        if let Some(l) = &self.far { return l.get(r).await }
        if let Some(n) = onbellek::name(&r, &r.url) {
            let got = self.early.lock().unwrap().remove(&n);
            if let Some((_, rx)) = got { if let Ok(r) = rx.await { return r } }
        }
        self.fresh_get(r, None).await
    }
    async fn fresh_get(&self, r: Req, ahead: Option<&Scout>) -> Result<Resp, String> {
        if crate::dosya::ours(&r.url) { return crate::dosya::serve(&r) }
        // Eklentinin dosyası bilgisayardadır, ağa çıkılmaz
        if eklenti::ours(&r.url) { return self.kit().serve(&r) }
        let at = crate::noisy().then(|| r.url.as_str().chars().take(160).collect::<String>());
        let r = self.run(r, ahead).await.map_err(|e| { let s = e.to_string(); if s.is_empty() { "Bağlantı kurulamadı.".into() } else { s } });
        if let (Some(at), Err(e)) = (at, &r) { eprintln!("alınamadı: {at}: {e}") }
        r
    }
    async fn run(&self, mut r: Req, ahead: Option<&Scout>) -> R<Resp> {
        let mut u = r.url.clone();
        let mut body = r.body.clone();
        let top = r.from.clone();
        let mut refused = None;
        // Yalnızca ilk adımda kullanılır: site yönlendirmeyi tersine çevirdiyse döngüye girilmez
        let door = r.kind == Kind::Page && r.body.is_none() && !r.within.frame && r.extra.is_none();
        if door {
            if let Some(to) = self.kept.gone(&self.upgrade(&u)) { u = to }
        }
        for _ in 0..12 {
            if !matches!(u.scheme(), "http" | "https") || crate::dosya::ours(&u) {
                return Err(err("Bu adres türü açılamaz."));
            }
            let _ = u.set_username("");
            let _ = u.set_password(None);
            if let (true, Some(t)) = (r.kind != Kind::Page || r.within.frame, &top) {
                if self.adblock.load(Relaxed) && self.block.read().unwrap().hit(&u, t) {
                    self.blocked.fetch_add(1, Relaxed);
                    return Err(err(BLOCKED));
                }
            }
            let host = u.host_str().unwrap_or("").to_string();
            let sub = r.kind != Kind::Page;
            // Güvenli sayfanın içinde şifresiz istek yapılmaz
            let must = self.hsts.lock().unwrap().contains(&host) || (sub || r.within.frame) && top.as_ref().is_some_and(|t| t.scheme() == "https") || self.https_only.load(Relaxed);
            let known = self.plain.lock().unwrap().contains(&host);
            let up = if must || !known { self.upgrade(&u) } else { u.clone() };
            let raised = up != u;
            // Saklanan dosya süresi dolmadıysa sorulmadan kullanılır; dolduysa siteye yalnızca değişip değişmediği sorulur
            let name = onbellek::name(&r, &up);
            let old = match &name { Some(n) => onbellek::find(&self.kept, n).await, None => None };
            let (kept, stale) = match old { Some(k) if k.fresh => (Some(k.resp), None), k => (None, k) };
            if let Some(resp) = kept {
                if r.kind == Kind::Fetch && r.from.as_ref().is_some_and(|t| t.origin() != up.origin() && !allowed(&resp.head, Some(t))) { return Err(err("Site bu isteğe izin vermiyor (CORS).")) }
                return Ok(resp);
            }
            let had = r.extra.clone();
            if let Some(k) = &stale { let e = r.extra.get_or_insert_default(); if e.method.is_empty() { e.method = "GET".into() } e.heads.extend(k.ask.iter().cloned()) }
            // Sayfanın kendisi sıra beklemez: önceki sayfanın kuyruğu yeni sayfayı geciktirmesin
            let lane = self.lane(&up);
            // Resimler iki yeri boş bırakır: sayfanın stili ve betikleri onların arkasında beklemesin
            let turn = async {
                let few = if r.kind == Kind::Image { Some(lane.1.acquire().await) } else { None };
                Some((few, lane.0.acquire().await, self.limit.acquire().await))
            };
            // HTTP/2'de istekler tek bağlantıda yan yana gider, sıra gerekmez
            let key = place(&up);
            let turn = if sub { either(async { self.gathered(&key).await; None }, turn).await } else { None };
            let wide = if sub && turn.is_none() { Some(self.broad.acquire().await) } else { None };
            let held = (turn, wide);
            let heard = AtomicBool::new(false);
            let work = async {
                let mut work = std::pin::pin!(self.once(&r, &up, body.as_deref(), &heard, ahead));
                let late = || Err(err("Site yanıt vermedi."));
                // Şifreli denemede sunucu birkaç saniyede ses vermezse şifresize dönülür
                if raised && !must {
                    match timeout(Duration::from_secs(6), &mut work).await { Ok(x) => x, Err(_) if heard.load(Relaxed) => timeout(WHOLE, work).await.unwrap_or_else(|_| late()), Err(_) => late() }
                } else { timeout(WHOLE, work).await.unwrap_or_else(|_| late()) }
            };
            let got = either(work, async move {
                if r.kind == Kind::Fetch { tokio::time::sleep(HOLD).await; drop(held) }
                std::future::pending().await
            }).await;
            let mut resp = match got {
                Ok(x) => x,
                Err(_) if raised && !must => {
                    self.plain.lock().unwrap().insert(host);
                    self.once(&r, &u, body.as_deref(), &heard, ahead).await?
                }
                Err(e) if raised && self.https_only.load(Relaxed) => return Err(err(format!("Bu site güvenli bağlantıyı desteklemiyor ve \"yalnızca HTTPS\" açık. ({e})"))),
                Err(e) => return Err(e),
            };
            u = resp.url.clone();
            r.extra = had;
            if let (304, Some(mut k)) = (resp.status, stale) {
                // Değişmemiş: yeni süresiyle eskisi kullanılır
                for (h, v) in resp.head { if !matches!(h.as_str(), "content-length" | "content-encoding" | "content-type" | "transfer-encoding") { k.resp.head.insert(h, v); } }
                resp = k.resp;
            }
            if let (200, Some(n), true) = (resp.status, name, resp.url == up) { onbellek::keep(&self.kept, n, &resp) }
            // Başka kaynağın yanıtını betik ancak o site izin verirse okuyabilir (CORS)
            if r.kind == Kind::Fetch && r.extra.as_ref().is_none_or(|e| e.method != "OPTIONS") {
                if let Some(t) = r.from.as_ref().filter(|t| t.origin() != u.origin()) {
                    if !allowed(&resp.head, Some(t)) { return Err(err("Site bu isteğe izin vermiyor (CORS).")) }
                }
            }
            if !matches!(resp.status, 301 | 302 | 303 | 307 | 308) {
                if r.kind != Kind::Page { return Ok(resp) }
                // Uzun adı, bağlantının biçimi Chrome'unkine benzemediği için robot sayan siteler var; onlara yalnızca kendi adımızla bir kez daha sorulur
                let name = site(u.host_str().unwrap_or(""));
                let odd = resp.odd();
                if odd && crate::noisy() { eprintln!("sayfa yerine dosya: {name} {} {:?} {:?} bayt", resp.status, resp.mime(), resp.head.get("content-length")) }
                // 429 "çok sık istedin" demektir, yeniden sorulmaz: Google'ın robot denetimi de böyle gelir. Aynı anda iki adla iki
                // istek kuşkuyu artırır, gösterilen denetimin yerine de sunucuda yenisi açılırdı
                if r.body.is_none() && resp.status != 429 && (odd || matches!(resp.status, 403 | 406 | 503) || resp.head.contains_key("cf-mitigated")) {
                    if let Some(first) = refused { self.short.lock().unwrap().remove(&name); return Ok(first) }
                    if self.short.lock().unwrap().insert(name.clone()) {
                        if crate::noisy() { eprintln!("kısa adla yeniden: {name} ({})", resp.status) }
                        refused = Some(resp);
                        continue;
                    }
                }
                if self.short.lock().unwrap().contains(&name) { resp.head.insert(NAMED.into(), "1".into()); }
                return Ok(resp);
            }
            let Some(next) = resp.head.get("location").and_then(|l| u.join(l).ok()) else { return Ok(resp) };
            // https → aynı adresin http'si: site şifreli sürüm sunmuyor
            if u.scheme() == "https" && next.scheme() == "http" && next.host_str() == u.host_str() && next.path() == u.path() && next.query() == u.query() && !must {
                self.plain.lock().unwrap().insert(next.host_str().unwrap_or("").to_string());
            }
            if !is_local(&u) && is_local(&next) {
                return Err(err("Site yerel ağınızdaki bir adrese yönlendirmek istedi; engellendi."));
            }
            if door && matches!(resp.status, 301 | 308) && u.scheme() == "https" && next.scheme() == "https" && next.fragment().is_none() && site(u.host_str().unwrap_or("")) == site(next.host_str().unwrap_or("")) {
                self.kept.went(&u, &next, &resp.head);
            }
            if matches!(resp.status, 301..=303) {
                body = None;
            }
            u = next;
        }
        Err(err("Site sürekli başka adrese yönlendiriyor."))
    }

    /// Canlı bağlantı (WebSocket). Gelen iletiler `Flow::Data` içinde tür, boy ve içerik olarak verilir; bağlantı bitince döner
    async fn wire(&self, r: Req) -> R<Resp> {
        let lost = || err("Bağlantı kurulamadı.");
        let (Some(Live(tell)), Some(pipe)) = (r.extra.as_ref().and_then(|e| e.live.clone()), r.extra.as_ref().and_then(|e| e.pipe.clone())) else { return Err(lost()) };
        let mut said = pipe.take().ok_or_else(lost)?;
        let mut u = r.url.clone();
        let from = r.from.clone().ok_or_else(lost)?;
        if u.scheme() == "ws" && from.scheme() == "https" { return Err(err("Güvenli sayfa şifresiz bağlantı kuramaz.")) }
        u.set_scheme(if u.scheme() == "wss" { "https" } else { "http" }).map_err(|_| lost())?;
        if self.adblock.load(Relaxed) && self.block.read().unwrap().hit(&u, &from) { self.blocked.fetch_add(1, Relaxed); return Err(err(BLOCKED)) }
        let host = u.host_str().ok_or_else(lost)?.to_string();
        let mut key = [0u8; 16];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut key).map_err(|_| lost())?;
        let key = crate::canvas::base64(&key);
        let hostport = u.port().map_or(host.clone(), |p| format!("{host}:{p}"));
        let mut m = format!("GET {} HTTP/1.1\r\nHost: {hostport}\r\nUser-Agent: {}\r\nAccept-Language: tr-TR,tr;q=0.9,en;q=0.7\r\nOrigin: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {key}\r\n", &u[url::Position::BeforePath..url::Position::AfterQuery], self.agent(&from), from.origin().ascii_serialization());
        let names = r.extra.as_ref().and_then(|e| e.heads.iter().find(|h| h.0.eq_ignore_ascii_case("sec-websocket-protocol"))).map(|h| h.1.clone()).unwrap_or_default();
        if names.bytes().any(|b| !(32..127).contains(&b)) { return Err(lost()) }
        if !names.is_empty() { m += &format!("Sec-WebSocket-Protocol: {names}\r\n") }
        // Çerezler yalnızca sayfanın kendi sunucusuna gider
        if from.origin() == u.origin() { let c = self.pot(&r.within, &u, |j| j.get(&u, false, false)); if !c.is_empty() { m += &format!("Cookie: {c}\r\n") } }
        m += "\r\n";
        let public = !is_local(&from) && !(cfg!(feature = "cek") && std::env::var_os("YEREL").is_some());
        let (Line::One(mut s), _) = self.dial_as(&u, public, true).await? else { return Err(lost()) };
        s.write_all(m.as_bytes()).await?;
        s.flush().await?;
        let mut buf = vec![];
        let (st, h, cookies) = timeout(Duration::from_secs(30), header(&mut s, &mut buf)).await.map_err(|_| err("Site yanıt vermedi."))??;
        let sum = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes());
        let chosen = h.get("sec-websocket-protocol").map(|p| p.trim());
        if st != 101 || h.get("sec-websocket-accept").map(|a| a.trim()) != Some(&*crate::canvas::base64(sum.as_ref())) || chosen.is_some_and(|c| !names.split(',').any(|n| n.trim() == c)) {
            return Err(err(format!("Canlı bağlantı kabul edilmedi ({st}).")));
        }
        if from.origin() == u.origin() { self.pot(&r.within, &u, |j| cookies.iter().take(60).for_each(|c| j.set(&u, c))) }
        tell(Flow::Head(101, r.url.to_string(), h.clone()));
        let (mut rd, mut wr) = tokio::io::split(s);
        let (ended, back) = (AtomicBool::new(false), pipe.to.clone());
        let read = async {
            let (mut op, mut whole) = (0u8, Vec::new());
            loop {
                let mut need = async |n: usize| -> R<Vec<u8>> {
                    while buf.len() < n { if rd.read_buf(&mut buf).await? == 0 { return Err(lost()) } }
                    Ok(buf.drain(..n).collect())
                };
                let a = need(2).await?;
                let (fin, code) = (a[0] & 0x80 != 0, a[0] & 15);
                let n = match a[1] {
                    126 => u16::from_be_bytes(need(2).await?.try_into().unwrap_or_default()) as u64,
                    127 => u64::from_be_bytes(need(8).await?.try_into().unwrap_or_default()),
                    n => n as u64,
                };
                // Sunucu maskeleyemez; uzantı istenmedi; denetim iletileri küçüktür ve bölünmez
                if a[0] & 0x70 != 0 || a[1] & 0x80 != 0 || code >= 8 && (n > 125 || !fin) || n + whole.len() as u64 > 32 << 20 { return Err(lost()) }
                let d = need(n as usize).await?;
                let say = |op: u8, d: &[u8]| { let mut o = vec![op]; o.extend((d.len() as u32).to_le_bytes()); o.extend(d); tell(Flow::Data(o)) };
                match code {
                    8 => { say(8, &d); ended.store(true, Relaxed); let _ = back.send([&[8], &d[..]].concat()); return std::future::pending().await }
                    9 => { let _ = back.send([&[10], &d[..]].concat()); }
                    10 => {}
                    0 | 1 | 2 => {
                        if (code == 0) == (op == 0) { return Err(lost()) }
                        if code != 0 { op = code }
                        whole.extend(d);
                        if fin { say(op, &whole); (op, whole) = (0, vec![]) }
                    }
                    _ => return Err(lost()),
                }
            }
        };
        let write = async {
            while let Some(d) = said.recv().await {
                let (op, d) = d.split_first().ok_or_else(lost)?;
                let mut f = vec![0x80 | op];
                match d.len() { n if n < 126 => f.push(0x80 | n as u8), n if n < 65536 => { f.push(0xFE); f.extend((n as u16).to_be_bytes()) } n => { f.push(0xFF); f.extend((n as u64).to_be_bytes()) } }
                let mut mask = [0u8; 4];
                ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut mask).map_err(|_| lost())?;
                f.extend(mask);
                f.extend(d.iter().enumerate().map(|(i, b)| b ^ mask[i & 3]));
                wr.write_all(&f).await?;
                wr.flush().await?;
                // Kapanış iki yönlüdür; karşı taraf susarsa beklenmez
                if *op == 8 { if !ended.load(Relaxed) { tokio::time::sleep(Duration::from_secs(3)).await } return Ok(()) }
            }
            Ok(())
        };
        either(read, write).await?;
        Ok(Resp { url: r.url, status: 101, head: h, body: vec![], file: None })
    }

    /// Betik isteği: başlıklar denetlenir, gerekiyorsa önce karşı siteden izin istenir
    pub async fn fetch(&self, mut r: Req) -> Result<Resp, String> {
        if self.far.is_some() || r.url.scheme() == "data" { return self.get(r).await }
        if matches!(r.url.scheme(), "ws" | "wss") { return self.wire(r).await.map_err(|e| e.to_string()) }
        let Some(e) = r.extra.as_mut() else { return Err("istek hatalı".into()) };
        let token = |s: &str| !s.is_empty() && s.len() < 100 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
        if !token(&e.method) || matches!(e.method.as_str(), "CONNECT" | "TRACE" | "TRACK") { return Err("yöntem geçersiz".into()) }
        // Tarayıcının kendi başlıkları betikle değiştirilemez; satır sonu içeren değer isteği bölebilir
        const OWN: [&str; 20] = ["accept-charset", "accept-encoding", "connection", "content-length", "content-type", "cookie", "cookie2", "date", "dnt", "expect", "host", "keep-alive", "origin", "referer", "te", "trailer", "transfer-encoding", "upgrade", "via", "user-agent"];
        e.heads.retain(|(k, v)| { let l = k.to_ascii_lowercase(); token(k) && !OWN.contains(&l.as_str()) && !l.starts_with("sec-") && !l.starts_with("proxy-") && !l.starts_with("access-control-") && v.len() < 8192 && v.bytes().all(|b| b >= 32 && b != 127) });
        e.ctype.retain(|c| c >= ' ' && c != '\u{7f}');
        if e.ctype.len() > 300 { e.ctype.clear() }
        if eklenti::ours(&r.url) { return self.get(r).await }
        // Eklentinin sayfası, izin verilen siteye o sitenin kendi sayfası gibi istek yapar
        if r.from.as_ref().is_some_and(|f| self.kit().grants(f, &r.url)) { r.from = Some(r.url.clone()) }
        let cross = r.from.as_ref().is_some_and(|f| f.origin() != r.url.origin());
        if cross {
            let plain = |c: &str| matches!(c.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str(), "" | "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain");
            let mut names: Vec<String> = e.heads.iter().map(|h| h.0.to_ascii_lowercase()).filter(|h| !matches!(h.as_str(), "accept" | "accept-language" | "content-language" | "range")).collect();
            if r.body.is_some() && !plain(&e.ctype) { names.push("content-type".into()) }
            names.sort();
            if !matches!(e.method.as_str(), "GET" | "HEAD" | "POST") || !names.is_empty() {
                let mut heads = vec![("Access-Control-Request-Method".to_string(), e.method.clone())];
                if !names.is_empty() { heads.push(("Access-Control-Request-Headers".into(), names.join(","))) }
                let ask = Req { url: r.url.clone(), kind: Kind::Fetch, body: None, from: r.from.clone(), extra: Some(Box::new(Extra { method: "OPTIONS".into(), heads, ..Extra::default() })), within: r.within.clone() };
                let a = self.get(ask).await?;
                let has = |h: &str, v: &str| a.head.get(h).is_some_and(|l| l.split(',').any(|x| x.trim() == "*" || x.trim().eq_ignore_ascii_case(v)));
                let origin = r.from.as_ref().map(|f| f.origin().ascii_serialization()).unwrap_or_default();
                let fine = (200..300).contains(&a.status) && has("access-control-allow-origin", &origin) && (matches!(e.method.as_str(), "GET" | "HEAD" | "POST") || has("access-control-allow-methods", &e.method)) && names.iter().all(|n| has("access-control-allow-headers", n));
                if !fine { return Err("Site bu isteğe izin vermiyor (CORS).".into()) }
            }
        }
        if matches!(e.method.as_str(), "GET" | "HEAD") { r.body = None }
        self.get(r).await
    }

    /// Sistem motorunun bağlantıları için şifreli DNS aktarıcısı (yalnızca bu bilgisayardan erişilen SOCKS5).
    /// Kapı numarası sabit kalır; Kızıl'ın başka bir penceresi zaten açıksa onunki kullanılır.
    pub fn relay(self: &Arc<Self>, rt: &tokio::runtime::Handle, prefer: u16) -> io::Result<u16> {
        let bind = |p| std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, p));
        let mut first = bind(prefer);
        let mut port = prefer;
        if first.is_err() && (prefer == 0 || !speaks_socks(prefer)) {
            first = bind(0);
            port = first.as_ref().map_err(|e| io::Error::from(e.kind()))?.local_addr()?.port();
        } else if let Ok(l) = &first {
            port = l.local_addr()?.port();
        }
        let me = self.clone();
        rt.spawn(async move {
            let mut l = first.ok();
            loop {
                let Some(x) = l.take().or_else(|| std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).ok()) else {
                    // Öteki pencere kapanırsa görevi bu pencere devralır
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    continue;
                };
                if x.set_nonblocking(true).is_err() { return }
                let Ok(x) = tokio::net::TcpListener::from_std(x) else { return };
                loop {
                    match x.accept().await {
                        Ok((c, _)) => { let me = me.clone(); tokio::spawn(async move { let _ = me.socks(c).await; }); }
                        Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                    }
                }
            }
        });
        Ok(port)
    }
    async fn socks(&self, mut c: TcpStream) -> R<()> {
        let _ = c.set_nodelay(true);
        let mut h = [0; 2];
        c.read_exact(&mut h).await?;
        if h[0] != 5 { return Err(err("SOCKS5 değil")) }
        c.read_exact(&mut vec![0; h[1] as usize]).await?;
        c.write_all(&[5, 0]).await?;
        let mut h = [0; 4];
        c.read_exact(&mut h).await?;
        if h[1] != 1 { return c.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await }
        let to = match h[3] {
            1 => Ok(IpAddr::from(c.read_u32().await?.to_be_bytes())),
            4 => Ok(IpAddr::from(c.read_u128().await?.to_be_bytes())),
            _ => { let mut b = vec![0; c.read_u8().await? as usize]; c.read_exact(&mut b).await?; Err(String::from_utf8_lossy(&b).to_ascii_lowercase()) }
        };
        let port = c.read_u16().await?;
        let name = to.as_ref().err().cloned().unwrap_or_default();
        let ips = match to {
            Ok(ip) => Ok(vec![ip]),
            // Windows'ta kuralları eklenti uygular; WebKitGTK'de eklenti olmadığı için reklam sunucularına burada bağlanılmaz
            Err(n) if self.strict && self.adblock.load(Relaxed) && self.block.read().is_ok_and(|b| b.server(&n)) => {
                self.blocked.fetch_add(1, Relaxed);
                return c.write_all(&[5, 2, 0, 1, 0, 0, 0, 0, 0, 0]).await;
            }
            Err(n) => self.resolve(&n, port == 443).await,
        };
        let s = match ips { Ok(v) if !v.is_empty() => self.connect(&name, v, port).await, _ => { return c.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).await } };
        let Some(mut s) = s else { return c.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await };
        let _ = s.set_nodelay(true);
        c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        tokio::io::copy_bidirectional(&mut c, &mut s).await.map(drop)
    }

    /// Onaylanan dosyayı diske indirir. İlerleme `f(indirilen, toplam)` ile bildirilir; false dönerse durur.
    pub async fn save(&self, r: Req, path: &std::path::Path, f: impl Fn(u64, u64) -> bool) -> Result<u64, String> {
        let work = async {
            let mut u = r.url.clone();
            for _ in 0..12 {
                let up = if self.plain.lock().unwrap().contains(u.host_str().unwrap_or("")) { u.clone() } else { self.upgrade(&u) };
                let u2 = up;
                let host = u2.host_str().ok_or_else(|| err("Adres geçersiz."))?.to_string();
                let port = u2.port_or_known_default().unwrap_or(443);
                let s = self.connect(&host, self.resolve(&host, u2.scheme() == "https").await?, port).await.ok_or_else(|| err("bağlanılamadı"))?;
                let mut s: Stream = if u2.scheme() == "https" { Box::new(self.secure_tls(&host, s, 10).await.map_err(tls_error)?) } else { Box::new(s) };
                let c = self.jar.lock().unwrap().get(&u2, false, false);
                let hp = if u2.port().is_some() { format!("{host}:{port}") } else { host.clone() };
                let mut m = format!("GET {} HTTP/1.1\r\nHost: {hp}\r\nUser-Agent: {}\r\nAccept: */*\r\nAccept-Encoding: identity\r\nConnection: close\r\n", &u2[url::Position::BeforePath..url::Position::AfterQuery], self.agent(r.from.as_ref().unwrap_or(&r.url)));
                if !c.is_empty() {
                    m += &format!("Cookie: {c}\r\n");
                }
                m += "\r\n";
                s.write_all(m.as_bytes()).await?;
                s.flush().await?;
                let mut buf = vec![];
                let (st, h, _) = header(&mut s, &mut buf).await?;
                if matches!(st, 301 | 302 | 303 | 307 | 308) {
                    u = u2.join(h.get("location").ok_or_else(|| err("yanıt hatalı"))?).map_err(|_| err("yanıt hatalı"))?;
                    continue;
                }
                if st != 200 {
                    return Err(err(format!("Sunucu {st} yanıtı verdi.")));
                }
                let total: u64 = h.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0);
                let chunked = h.get("transfer-encoding").is_some_and(|t| t.contains("chunked"));
                let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
                let mut n = 0u64;
                let mut b = Body::new(buf, if chunked { Mode::Chunk } else if total > 0 { Mode::Len(total) } else { Mode::Close });
                while let Some(d) = b.next(&mut s).await? {
                    io::Write::write_all(&mut out, &d)?;
                    n += d.len() as u64;
                    if !f(n, total) {
                        return Err(err("durduruldu"));
                    }
                }
                io::Write::flush(&mut out)?;
                return Ok(n);
            }
            Err(err("çok fazla yönlendirme"))
        };
        work.await.map_err(|e: io::Error| e.to_string())
    }
}

fn speaks_socks(p: u16) -> bool {
    use std::io::{Read, Write};
    let go = || -> io::Result<bool> {
        let mut c = std::net::TcpStream::connect_timeout(&(std::net::Ipv4Addr::LOCALHOST, p).into(), Duration::from_millis(400))?;
        c.set_read_timeout(Some(Duration::from_millis(600)))?;
        c.write_all(&[5, 1, 0])?;
        let mut b = [9; 2];
        c.read_exact(&mut b)?;
        Ok(b == [5, 0])
    };
    go().unwrap_or(false)
}
pub fn is_local(u: &Url) -> bool {
    match u.host() {
        Some(url::Host::Ipv4(a)) => private(&a.into()),
        Some(url::Host::Ipv6(a)) => private(&a.into()),
        Some(url::Host::Domain(d)) => local_name(d),
        None => false,
    }
}

fn tls_error(e: io::Error) -> io::Error {
    let s = e.to_string();
    let m = if s.contains("Expired") || s.contains("expired") { "Sitenin güvenlik sertifikasının süresi dolmuş." } else if s.contains("NotValidForName") || s.contains("not valid for name") { "Sertifika bu siteye ait değil; bağlantı araya girilmiş olabilir." } else if s.contains("UnknownIssuer") { "Sertifikayı tanınan bir kurum vermemiş; bağlantı güvenli değil." } else if s.contains("ertificate") { "Sitenin güvenlik sertifikası geçersiz." } else { return err(format!("Güvenli bağlantı kurulamadı. ({s})")) };
    err(m)
}

/// Bağlantıyı sistemin kendisi kurabilir mi? Windows okul ya da iş yeri sertifikasını kendi deposunda tutar (Linux'unkini
/// `trusted` okur), sistemin tanıdığı şifreler de daha çoktur. Sistem motoru sertifikayı yine kendisi denetler
pub fn foreign(m: &str) -> bool { cfg!(windows) && m.starts_with("Sertifikayı tanınan bir kurum vermemiş") || !cfg!(target_os = "macos") && m.starts_with("Güvenli bağlantı kurulamadı") }

/// `data:` adresinin içeriği; ağa çıkılmaz
fn data(u: &Url) -> Result<Resp, String> {
    let body = crate::page::data_url(&u[..url::Position::AfterQuery]).ok_or("Adres okunamadı.")?;
    let t = u.path().split_once(',').map_or("", |x| x.0).trim_end_matches(";base64").trim();
    let t = if t.is_empty() || t.starts_with(';') { format!("text/plain{t}") } else { t.into() };
    Ok(Resp { url: u.clone(), status: 200, head: [("content-type".to_string(), t)].into(), body, file: None })
}

/// `Content-Type` değerinden tür ve karakter kümesi. Sunucular bunu çok çeşitli yazar: `text/html charset=utf-8`,
/// `text/html, text/html`, iki ayrı başlık… Öteki tarayıcılardaki gibi geçerli olanların sonuncusu sayılır; anlaşılmazsa tür boştur
pub fn mime_of(v: &str) -> (String, Option<String>) {
    let (mut kind, mut set) = (String::new(), None);
    let mut quoted = false;
    for p in v.split(|c| { quoted ^= c == '"'; c == ',' && !quoted }) {
        let p = p.trim().to_ascii_lowercase();
        let k = &p[..p.find([';', ' ', '\t', '(']).unwrap_or(p.len())];
        let token = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
        if k == "*/*" || !k.split_once('/').is_some_and(|(a, b)| token(a) && token(b)) { continue }
        let c = p.split("charset").nth(1).and_then(|c| c.trim_start().strip_prefix('=')).map(|c| c.trim_start().trim_start_matches(['"', '\'']).chars().take_while(|c| !matches!(c, '"' | '\'' | ';' | ' ' | '\t')).collect::<String>()).filter(|c| !c.is_empty());
        if c.is_some() || kind != k { set = c }
        kind = k.into();
    }
    (kind, set)
}

/// Sayfa olarak gösterilemeyen yanıt indirme sayılır
fn as_file(h: &HashMap<String, String>) -> bool {
    if h.get("content-disposition").is_some_and(|d| d.trim().to_ascii_lowercase().starts_with("attachment")) {
        return true;
    }
    let t = mime_of(h.get("content-type").map_or("", String::as_str)).0;
    // Türü yazmayan ya da anlaşılmaz yazan yanıt sayfa sayılır
    !(!t.contains('/') || t.contains("unknown") || t.starts_with('*') || t.starts_with("text/") || t.starts_with("image/") || t.contains("html") || t.contains("xml") || t.contains("json") || t.contains("javascript"))
}

/// Güvenli dosya adı: klasör ayırıcı, denetim karakteri, Windows'un ayırdığı adlar ve sondaki nokta temizlenir
/// Dosyanın adından türü; bilinmiyorsa boş
pub fn type_of(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|x| x.1.to_ascii_lowercase()).as_deref().unwrap_or("") {
        "jpg" | "jpeg" | "jfif" => "image/jpeg", "png" => "image/png", "gif" => "image/gif", "webp" => "image/webp", "svg" => "image/svg+xml", "bmp" => "image/bmp", "avif" => "image/avif", "heic" => "image/heic", "ico" => "image/x-icon", "tif" | "tiff" => "image/tiff",
        "mp4" | "m4v" => "video/mp4", "webm" => "video/webm", "mov" => "video/quicktime", "mkv" => "video/x-matroska", "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg", "wav" => "audio/wav", "ogg" | "oga" => "audio/ogg", "m4a" => "audio/mp4", "flac" => "audio/flac", "aac" => "audio/aac",
        "txt" => "text/plain", "csv" => "text/csv", "html" | "htm" => "text/html", "css" => "text/css", "js" | "mjs" => "text/javascript", "json" => "application/json", "xml" => "text/xml", "md" => "text/markdown", "rtf" => "application/rtf",
        "pdf" => "application/pdf", "zip" => "application/zip", "rar" => "application/vnd.rar", "7z" => "application/x-7z-compressed", "gz" => "application/gzip", "epub" => "application/epub+zip",
        "doc" => "application/msword", "xls" => "application/vnd.ms-excel", "ppt" => "application/vnd.ms-powerpoint",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document", "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text", "ods" => "application/vnd.oasis.opendocument.spreadsheet", "odp" => "application/vnd.oasis.opendocument.presentation",
        _ => "",
    }
}
pub fn file_name(h: &HashMap<String, String>, u: &Url) -> String {
    let d = h.get("content-disposition").map(String::as_str).unwrap_or("");
    let pick = |k: &str| d.split(';').find_map(|p| p.trim().strip_prefix(k).map(|v| v.trim().trim_matches('"').to_string()));
    let n = pick("filename*=").and_then(|v| v.rsplit_once("''").map(|x| x.1.to_string())).map(|v| unpercent(&v)).or_else(|| pick("filename=")).unwrap_or_else(|| unpercent(u.path_segments().and_then(|mut s| s.next_back()).unwrap_or("")));
    clean_name(&n)
}
pub fn unpercent(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => { o.push(v); i += 3 }
            (c, _) => { o.push(c); i += 1 }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}
pub fn clean_name(n: &str) -> String {
    // Yön değiştiren görünmez karakterler "fotoexe.jpg" gibi aldatmalara yol açar
    let n: String = n.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { '_' } else { c }).collect();
    let n: String = n.trim().trim_matches('.').trim().chars().take(120).collect();
    let stem = n.split('.').next().unwrap_or("").to_ascii_uppercase();
    let bad = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit();
    if n.is_empty() { "indirilen".into() } else if bad { format!("_{n}") } else { n }
}

/// Son sunucu yanıtının ne kadar sürdüğü (ms); video istatistiklerinde yazar
pub static LAG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn lag(sent: Instant) { LAG.store(sent.elapsed().as_millis().clamp(1, 60_000) as u32, std::sync::atomic::Ordering::Relaxed) }

type Head = (u16, HashMap<String, String>, Vec<String>);

/// Yinelenen başlıkta ilki geçerlidir; tür ve sıkıştırma birleştirilir, hangisinin sayılacağına `mime_of` ve `unpack` bakar
fn keep(h: &mut HashMap<String, String>, k: String, v: String) {
    let joins = matches!(&*k, "content-type" | "content-encoding");
    match h.entry(k) {
        std::collections::hash_map::Entry::Occupied(mut o) => if joins { *o.get_mut() = format!("{}, {v}", o.get()) },
        std::collections::hash_map::Entry::Vacant(e) => { e.insert(v); }
    }
}
async fn header(s: &mut Stream, buf: &mut Vec<u8>) -> R<Head> {
    let sent = Instant::now();
    loop {
        let mut from = 0;
        let end = loop {
            if let Some(i) = buf[from..].windows(4).position(|w| w == b"\r\n\r\n") {
                break from + i + 4;
            }
            from = buf.len().saturating_sub(3);
            if buf.len() > 128 << 10 {
                return Err(err("Site hatalı yanıt verdi."));
            }
            if s.read_buf(buf).await? == 0 {
                return Err(err("Site bağlantıyı kapattı."));
            }
        };
        lag(sent);
        let text: String = buf[..end].iter().map(|b| *b as char).collect();
        buf.drain(..end);
        let mut l = text.split("\r\n");
        let first = l.next().unwrap_or("");
        let st: u16 = first.strip_prefix("HTTP/1.").and_then(|r| r.get(2..5)).and_then(|c| c.parse().ok()).ok_or_else(|| err("Site hatalı yanıt verdi."))?;
        let (mut h, mut c) = (HashMap::new(), vec![]);
        for x in l {
            let Some((k, v)) = x.split_once(':') else { continue };
            // Başlık metni UTF-8 olabilir (dosya adı, adres)
            let raw: Vec<u8> = v.trim().chars().map(|c| c as u8).collect();
            let v = String::from_utf8(raw).unwrap_or_else(|_| v.trim().into());
            let k = k.trim().to_ascii_lowercase();
            if k == "set-cookie" { c.push(v) } else { keep(&mut h, k, v) }
        }
        if st == 101 || !(100..200).contains(&st) {
            return Ok((st, h, c));
        }
    }
}

enum Mode { Len(u64), Chunk, Close }
struct Body { buf: Vec<u8>, mode: Mode, left: u64, started: bool, clean: bool }
impl Body {
    fn new(buf: Vec<u8>, mode: Mode) -> Self {
        Self { buf, left: if let Mode::Len(n) = mode { n } else { 0 }, mode, started: false, clean: false }
    }
    async fn more(&mut self, s: &mut Stream) -> R<bool> {
        self.buf.reserve(16 << 10);
        Ok(s.read_buf(&mut self.buf).await? > 0)
    }
    async fn line(&mut self, s: &mut Stream) -> R<String> {
        loop {
            if let Some(i) = self.buf.windows(2).position(|w| w == b"\r\n") {
                let l = String::from_utf8_lossy(&self.buf[..i]).into_owned();
                self.buf.drain(..i + 2);
                return Ok(l);
            }
            if self.buf.len() > 8192 || !self.more(s).await? {
                return Err(err("Yanıt yarıda kesildi."));
            }
        }
    }
    async fn next(&mut self, s: &mut Stream) -> R<Option<Vec<u8>>> {
        match self.mode {
            Mode::Close => {
                if !self.buf.is_empty() {
                    return Ok(Some(std::mem::take(&mut self.buf)));
                }
                match self.more(s).await {
                    Ok(true) => Ok(Some(std::mem::take(&mut self.buf))),
                    Ok(false) => Ok(None),
                    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
                    Err(e) => Err(e),
                }
            }
            Mode::Chunk if self.left == 0 => {
                if self.started {
                    self.line(s).await?;
                }
                self.started = true;
                let l = self.line(s).await?;
                self.left = u64::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16).map_err(|_| err("Site hatalı yanıt verdi."))?;
                if self.left == 0 {
                    while !self.line(s).await?.is_empty() {}
                    self.clean = self.buf.is_empty();
                    return Ok(None);
                }
                self.take(s).await
            }
            _ if self.left == 0 => {
                self.clean = self.buf.is_empty();
                Ok(None)
            }
            _ => self.take(s).await,
        }
    }
    async fn take(&mut self, s: &mut Stream) -> R<Option<Vec<u8>>> {
        if self.buf.is_empty() && !self.more(s).await? {
            return Err(err("Yanıt yarıda kesildi."));
        }
        let n = (self.buf.len() as u64).min(self.left) as usize;
        self.left -= n as u64;
        Ok(Some(self.buf.drain(..n).collect()))
    }
}

/// Başka kaynağın yanıtını betik ancak o site izin verirse okuyabilir (CORS)
fn allowed(h: &HashMap<String, String>, from: Option<&Url>) -> bool {
    h.get("access-control-allow-origin").is_some_and(|v| v.trim() == "*" || from.is_some_and(|f| v.trim() == f.origin().ascii_serialization()))
}
/// Akan yanıtın alıcısı: önce gövdesiz çağrılır (parçalar istenmiyorsa `false`), sonra her parçayla
type Tap<'a> = &'a (dyn Fn(u16, &HashMap<String, String>, Option<Vec<u8>>) -> bool + Sync);
/// Sayfanın inen parçalarına bakan: durum, başlıklar, çerezler, parça
type Peek<'a> = &'a (dyn Fn(u16, &HashMap<String, String>, &[String], &[u8]) + Sync);
/// İsteği gönderir, yanıtı okur. (başlık, gövde, bağlantı yeniden kullanılabilir mi)
async fn exchange(s: &mut Stream, msg: &[u8], no_body: bool, max: usize, stop: &(dyn Fn(u16, &HashMap<String, String>) -> bool + Sync), tap: Option<Tap<'_>>, peek: Peek<'_>, first: Duration) -> R<(Head, Vec<u8>, bool)> {
    let late = |_| err("Site yanıt vermedi.");
    for part in msg.chunks(1 << 16) { timeout(LULL, s.write_all(part)).await.map_err(late)?? }
    timeout(LULL, s.flush()).await.map_err(late)??;
    let mut buf = Vec::with_capacity(8192);
    let head = timeout(first, header(s, &mut buf)).await.map_err(late)??;
    let (st, h, c) = &head;
    if stop(*st, h) {
        return Ok((head, vec![], false));
    }
    let chunk = h.get("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked"));
    let len: Option<u64> = h.get("content-length").and_then(|n| n.trim().parse().ok());
    let mode = if no_body || matches!(st, 204 | 304) { Mode::Len(0) } else if chunk { Mode::Chunk } else if let Some(n) = len { Mode::Len(n) } else { Mode::Close };
    let mut b = Body::new(buf, mode);
    let mut raw = vec![];
    if let Some(t) = tap.filter(|t| t(*st, h, None)) {
        while let Some(d) = timeout(LULL, b.next(s)).await.map_err(late)?? { t(*st, h, Some(d)); }
        let keep = b.clean && !h.get("connection").is_some_and(|c| c.to_ascii_lowercase().contains("close"));
        return Ok((head, raw, keep));
    }
    // Uzun süre hiç veri gelmezse bağlantı kopmuş sayılır
    while let Some(d) = timeout(LULL, b.next(s)).await.map_err(late)?? {
        peek(*st, h, c, &d);
        raw.extend(d);
        if raw.len() > max {
            return Err(err("Sayfa izin verilenden büyük."));
        }
    }
    let keep = b.clean && !h.get("connection").is_some_and(|c| c.to_ascii_lowercase().contains("close"));
    let enc = h.get("content-encoding").map(|e| e.trim().to_ascii_lowercase()).unwrap_or_default();
    Ok((head, unpack(raw, &enc, max)?, keep))
}

/// HTTP/2 isteği neden tamamlanmadı
enum Slip { /** yalnızca HTTP/1.1 */ Single, /** siteye ulaşmadı */ Unsent, Lost(io::Error) }
impl From<h2::Error> for Slip {
    fn from(e: h2::Error) -> Self {
        match e.reason() {
            Some(h2::Reason::HTTP_1_1_REQUIRED) => Slip::Single,
            Some(h2::Reason::REFUSED_STREAM) => Slip::Unsent,
            _ => Slip::Lost(err("Site bağlantıyı kapattı.")),
        }
    }
}
/// `exchange`in HTTP/2 karşılığı; `msg` HTTP/1.1 için hazırlanmış istektir, başlıkları ondan alınır
#[allow(clippy::too_many_arguments)]
async fn exchange2(m: Many, u: &Url, method: &str, msg: &[u8], body: Option<&[u8]>, max: usize, stop: &(dyn Fn(u16, &HashMap<String, String>) -> bool + Sync), tap: Option<Tap<'_>>, peek: Peek<'_>, first: Duration) -> Result<(Head, Vec<u8>), Slip> {
    let late = |_| Slip::Lost(err("Site yanıt vermedi."));
    let odd = || Slip::Lost(err("Adres geçersiz."));
    let mut m = timeout(first, m.ready()).await.map_err(|_| Slip::Unsent)?.map_err(|_| Slip::Unsent)?;
    let mut q = http::Request::builder().method(method).uri(&u[..url::Position::AfterQuery]).version(http::Version::HTTP_2);
    let end = msg.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(msg.len());
    for l in msg[..end].split(|b| *b == b'\n').skip(1) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(i) = l.iter().position(|b| *b == b':') else { continue };
        let k = l[..i].to_ascii_lowercase();
        // Bunlar yalnızca HTTP/1.1'e özgüdür; `host` adresten gelir
        if matches!(&k[..], b"host" | b"connection" | b"keep-alive" | b"transfer-encoding" | b"upgrade" | b"proxy-connection" | b"te") { continue }
        q = q.header(&k[..], l[i + 1..].trim_ascii());
    }
    let q = q.body(()).map_err(|_| odd())?;
    let sent = Instant::now();
    let (back, mut out) = m.send_request(q, body.is_none_or(<[u8]>::is_empty))?;
    // Gövde, sitenin alabildiği kadar gönderilir; yanıt gövde bitmeden de gelebilir
    let push = async {
        let mut rest = bytes::Bytes::copy_from_slice(body.unwrap_or(&[]));
        while !rest.is_empty() {
            out.reserve_capacity(rest.len());
            let n = match timeout(LULL, std::future::poll_fn(|cx| out.poll_capacity(cx))).await { Ok(Some(Ok(n))) if n > 0 => n, _ => break };
            let part = rest.split_to(n.min(rest.len()));
            if out.send_data(part, rest.is_empty()).is_err() { break }
        }
        std::future::pending::<Result<_, Slip>>().await
    };
    let back = async {
        if body.is_some_and(|b| b.len() > 1 << 16) { timeout(LULL + first, back).await } else { timeout(first, back).await }.map_err(late)?.map_err(Slip::from)
    };
    let back = either(back, push).await?;
    lag(sent);
    let st = back.status().as_u16();
    let (mut h, mut c) = (HashMap::new(), vec![]);
    for (k, v) in back.headers() {
        let v = String::from_utf8(v.as_bytes().to_vec()).unwrap_or_else(|e| e.as_bytes().iter().map(|b| *b as char).collect()).trim().to_string();
        if k == "set-cookie" { c.push(v) } else { keep(&mut h, k.as_str().to_string(), v) }
    }
    let head = (st, h, c);
    if stop(st, &head.1) { return Ok((head, vec![])) }
    let mut b = back.into_body();
    let live = tap.filter(|t| t(st, &head.1, None));
    let mut raw = vec![];
    while let Some(d) = timeout(LULL, b.data()).await.map_err(late)? {
        let d = match d { Ok(d) => d, Err(e) if e.reason() == Some(h2::Reason::NO_ERROR) => break, Err(_) => return Err(Slip::Lost(err("Yanıt yarıda kesildi."))) };
        let _ = b.flow_control().release_capacity(d.len());
        if let Some(t) = live { t(st, &head.1, Some(d.to_vec())); continue }
        peek(st, &head.1, &head.2, &d);
        raw.extend_from_slice(&d);
        if raw.len() > max { return Err(Slip::Lost(err("Sayfa izin verilenden büyük."))) }
    }
    let enc = head.1.get("content-encoding").map(|e| e.trim().to_ascii_lowercase()).unwrap_or_default();
    let raw = unpack(raw, &enc, max).map_err(Slip::Lost)?;
    Ok((head, raw))
}

/// Sıkıştırılmış gövdeyi açar. Açılmış boyut da sınırlıdır ("zip bombası").
pub fn unpack(mut raw: Vec<u8>, enc: &str, max: usize) -> R<Vec<u8>> {
    // Birden çok kez sıkıştırılmışsa sondan başlanır
    for e in enc.rsplit(',').map(str::trim).filter(|e| matches!(*e, "gzip" | "x-gzip" | "deflate" | "br")).take(3) { raw = unwrap(raw, e, max)? }
    Ok(raw)
}
fn unwrap(raw: Vec<u8>, enc: &str, max: usize) -> R<Vec<u8>> {
    let mut out = vec![];
    let lim = max as u64 + 1;
    let r = match enc {
        "deflate" => {
            let r = flate2::read::ZlibDecoder::new(&raw[..]).take(lim).read_to_end(&mut out);
            // Kimi sunucu zlib başlığını koymaz
            if r.is_err() && out.is_empty() { flate2::read::DeflateDecoder::new(&raw[..]).take(lim).read_to_end(&mut out) } else { r }
        }
        "br" => brotli_decompressor::Decompressor::new(&raw[..], 8192).take(lim).read_to_end(&mut out),
        _ => flate2::read::MultiGzDecoder::new(&raw[..]).take(lim).read_to_end(&mut out),
    };
    if out.len() > max { return Err(err("Sayfa izin verilenden büyük.")) }
    // Sonu kesik ama açılabilen gövdeyi göster
    if r.is_err() && out.is_empty() && !raw.is_empty() {
        // Sıkıştırdım deyip sıkıştırmamış
        if raw.starts_with(b"<") && std::str::from_utf8(&raw).is_ok() { return Ok(raw) }
        return Err(err("Site hatalı yanıt verdi."));
    }
    Ok(out)
}

const TRACK: [&str; 18] = ["fbclid", "gclid", "gbraid", "wbraid", "dclid", "msclkid", "yclid", "twclid", "ttclid", "igshid", "igsh", "mc_eid", "_openstat", "srsltid", "mkt_tok", "vero_id", "oly_enc_id", "wickedid"];
/// Bilinen takip parametrelerini adresten çıkarır
pub fn clean(u: &mut Url) {
    let Some(q) = u.query() else { return };
    let k: Vec<&str> = q.split('&').filter(|p| { let k = p.split('=').next().unwrap_or("").to_ascii_lowercase(); !k.starts_with("utm_") && !TRACK.contains(&k.as_str()) }).collect();
    if k.len() != q.split('&').count() {
        let k = k.join("&");
        u.set_query((!k.is_empty()).then_some(&k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn u(s: &str) -> Url { Url::parse(s).unwrap() }

    #[test]
    fn cookies() {
        let mut j = Jar::default();
        let s = u("https://www.ornek.com.tr/a/b");
        j.set(&s, "a=1; Domain=ornek.com.tr; Path=/");
        j.set(&s, "b=2");
        j.set(&s, "kotu=1; Domain=com.tr");
        j.set(&s, "kotu=1; Domain=baska.com");
        j.set(&s, "__Host-x=1; Domain=ornek.com.tr; Secure; Path=/");
        j.set(&s, "n=1; SameSite=None");
        assert_eq!(j.get(&s, false, false), "b=2; a=1");
        assert_eq!(j.get(&u("https://m.ornek.com.tr/"), false, false), "a=1");
        assert_eq!(j.get(&u("https://baska.com/"), false, false), "");
        assert_eq!(j.get(&s, true, true), "", "başka siteden gelen form çerez taşımaz");
        j.set(&s, "g=1; Secure; Path=/; SameSite=Strict");
        assert_eq!(j.get(&u("http://www.ornek.com.tr/"), false, false), "a=1");
        assert_eq!(j.get(&u("https://www.ornek.com.tr/"), true, false), "a=1");
        j.set(&u("http://www.ornek.com.tr/"), "g=calinti; Path=/");
        assert!(j.get(&s, false, false).contains("g=1"));
        j.set(&s, "a=; Domain=ornek.com.tr; Path=/; Max-Age=0");
        assert!(!j.get(&s, false, false).contains("a="));
        let t = u("https://deneme.test/");
        j.from_script(&t, "test");
        j.from_script(&t, "=a=1");
        j.from_script(&t, "; Path=/");
        assert_eq!(j.script(&t), "test");
    }

    /// Uzun adı geri çeviren siteye bir kez de yalnızca kendi adımızla sorulur; ad o sitede öyle kalır
    #[test]
    fn short_name() {
        let p = serve(|q| if q.contains("Chrome/") { b"HTTP/1.1 403 Olmaz\r\nContent-Length: 2\r\n\r\nno".to_vec() } else { b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec() });
        let rt = tokio::runtime::Runtime::new().unwrap();
        let n = Net::new("system");
        let u = Url::parse(&format!("http://127.0.0.1:{p}/")).unwrap();
        assert!(n.agent(&u).contains("Chrome/1") && n.agent(&u).contains("KizilFire/"));
        let r = rt.block_on(n.get(Req::new(u.clone(), Kind::Page, None))).unwrap();
        assert_eq!((r.status, &r.body[..]), (200, &b"ok"[..]));
        assert!(!n.agent(&u).contains("Chrome/") && n.agent(&u).contains("KizilFire/"));
        // Kutudaki sayfa da aynı adı kullanır
        let k = Net::new("system");
        k.learn(&r);
        assert_eq!(k.agent(&u), n.agent(&u));
        // Her adı geri çeviren sitenin ilk yanıtı gösterilir
        let p = serve(|_| b"HTTP/1.1 403 Olmaz\r\nContent-Length: 2\r\n\r\nno".to_vec());
        let u = Url::parse(&format!("http://127.0.0.1:{p}/")).unwrap();
        let n = Net::new("system");
        assert_eq!(rt.block_on(n.get(Req::new(u.clone(), Kind::Page, None))).unwrap().status, 403);
        assert!(n.agent(&u).contains("Chrome/"));
        // Sayfa yerine adsız dosya veren siteye de kendi adımızla yeniden sorulur; adı olan dosya indirmedir
        let p = serve(|q| if q.contains("Chrome/") { b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 2\r\n\r\nno".to_vec() } else { b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec() });
        let n = Net::new("system");
        let get = |a: &str| rt.block_on(n.get(Req::new(Url::parse(&format!("http://127.0.0.1:{p}{a}")).unwrap(), Kind::Page, None))).unwrap();
        assert!(get("/a.zip").file.is_some());
        assert_eq!(get("/").body, b"ok");
        // data: adresi ağa çıkmaz
        let r = rt.block_on(n.get(Req::new(Url::parse("data:text/css;base64,YXt9").unwrap(), Kind::Style, None))).unwrap();
        assert_eq!((r.mime().as_str(), &r.body[..]), ("text/css", &b"a{}"[..]));
        let odd = |t: &str| as_file(&[("content-type".to_string(), t.to_string())].into());
        let m = |t: &str| { let m = mime_of(t); format!("{} {}", m.0, m.1.unwrap_or_default()) };
        for (t, w) in [("text/html charset=utf-8", "text/html utf-8"), ("text/html, text/html", "text/html "), ("text/html;charset=\"UTF-8\", text/html", "text/html utf-8"), ("text/plain, text/html;charset=iso-8859-9", "text/html iso-8859-9"), ("text/html, text/plain", "text/plain "),
            ("Text/HTML\t; Charset = 'x'", "text/html x"), ("*/*", " "), ("html", " "), ("content-type: text/html", " "), ("", " "), ("text/html;a=\"1,2\"", "text/html ")] { assert_eq!(m(t), w, "{t}") }
        let z = |b: &[u8]| { let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast()); e.write_all(b).unwrap(); e.finish().unwrap() };
        let g = |b: &[u8]| { let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast()); e.write_all(b).unwrap(); e.finish().unwrap() };
        for (b, e) in [(z(b"<p>a"), "deflate"), (g(&g(b"<p>a")), "gzip, gzip"), (b"<p>a".to_vec(), "gzip"), (b"<p>a".to_vec(), "utf-8")] { assert_eq!(unpack(b, e, 99).unwrap(), b"<p>a", "{e}") }
        assert!(!odd("unknown/unknown") && !odd("html") && odd("application/zip") && odd("application/octet-stream"));
    }
    #[test]
    fn quiet_is_apart() {
        let n = Net::new("system");
        let q = n.quiet("system");
        let u = Url::parse("https://a.com/").unwrap();
        n.jar.lock().unwrap().set(&u, "asil=1");
        q.jar.lock().unwrap().set(&u, "gizli=1");
        assert_eq!((n.jar.lock().unwrap().get(&u, false, false), q.jar.lock().unwrap().get(&u, false, false)), ("asil=1".into(), "gizli=1".into()));
        q.forget();
        assert_eq!((n.jar.lock().unwrap().count(), q.jar.lock().unwrap().count()), (1, 0));
        // Reklam listesi ortak, bellekte bir kez durur
        *n.block.write().unwrap() = Block::load();
        let ad = Url::parse("https://doubleclick.net/x").unwrap();
        assert!(q.block.read().unwrap().hit(&ad, &u));
    }
    #[test]
    fn blocker() {
        let b = Block::load();
        assert!(b.hosts.len() > 50_000 && b.pats.len() > 5000);
        let t = u("https://haber.com/");
        for (a, w) in [("https://ad.doubleclick.net/x.gif", true), ("https://cdn.taboola.com/a.png", true), ("https://img.haber.com/a.png", false), ("https://upload.wikimedia.org/a.png", false), ("https://www.google-analytics.com/collect?x", true), ("https://cdn.jsdelivr.net/npm/bootstrap/a.css", false), ("https://i.imgur.com/abc.png", false)] {
            assert_eq!(b.hit(&u(a), &t), w, "{a}");
        }
        for (p, a, w) in [("||x.com^", "https://a.x.com/b", true), ("||x.com^", "https://ax.com/b", false), ("/ad*.gif|", "https://a.b/ads/1.gif", true), ("/ad*.gif|", "https://a.b/ads/1.gifv", false), ("|https://q", "https://q.com", true), ("^utm=", "https://q.com/?utm=1", true)] {
            assert_eq!(pattern(p, a, 8), w, "{p}");
        }
    }

    #[test]
    fn names() {
        let h = |d: &str| HashMap::from([("content-disposition".to_string(), d.to_string())]);
        let x = u("https://a.com/dir/dosya%20ad%C4%B1.zip?x=1");
        assert_eq!(file_name(&HashMap::new(), &x), "dosya adı.zip");
        assert_eq!(file_name(&h("attachment; filename=\"../../Windows/a.exe\""), &x), "_.._Windows_a.exe");
        assert_eq!(file_name(&h("attachment; filename*=UTF-8''%C3%A7ay.pdf"), &x), "çay.pdf");
        assert_eq!(clean_name("con.txt"), "_con.txt");
        assert_eq!(clean_name("foto\u{202e}gpj.exe"), "foto_gpj.exe");
        assert_eq!(clean_name("..."), "indirilen");
        let mut t = u("https://a.com/?utm_source=x&id=3&fbclid=9");
        clean(&mut t);
        assert_eq!(t.as_str(), "https://a.com/?id=3");
        let big = { let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::best()); e.write_all(&vec![0; 9 << 20]).unwrap(); e.finish().unwrap() };
        assert!(unpack(big, "gzip", 1 << 20).is_err());
        // YouTube'un tek betik dosyası 4 MB'tan büyüktür
        assert!(limits(Kind::Script) > 10 << 20 && limits(Kind::Style) < 10 << 20);
        for (a, p) in [("http://192.168.1.1/", true), ("http://localhost:3/", true), ("http://[::1]/", true), ("http://0.0.0.0/", true), ("http://2130706433/", true), ("https://ornek.com/", false)] {
            assert_eq!(is_local(&u(a)), p, "{a}");
        }
    }

    fn serve(f: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> u16 {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let f = Arc::new(f);
        std::thread::spawn(move || for s in l.incoming() {
            let (mut s, f) = (s.unwrap(), f.clone());
            std::thread::spawn(move || {
                let mut b = vec![];
                let mut one = [0u8; 1];
                while s.read(&mut one).unwrap_or(0) == 1 {
                    b.push(one[0]);
                    if b.ends_with(b"\r\n\r\n") {
                        let r = f(&String::from_utf8_lossy(&b));
                        if s.write_all(&r).is_err() { return }
                        b.clear();
                    }
                }
            });
        });
        p
    }

    /// Robot denetimi (429) bir kez istenir; uzun adı geri çeviren siteye (403) kısa adla bir kez daha sorulur
    #[test]
    fn asked_once() {
        static LOG: Mutex<Vec<String>> = Mutex::new(vec![]);
        let p = serve(|r| {
            let path = r.split(' ').nth(1).unwrap();
            LOG.lock().unwrap().push(format!("{path} {}", if r.contains("(compatible)") { "kisa" } else { "uzun" }));
            match path {
                "/ara" => b"HTTP/1.1 302 x\r\nLocation: /sorry/\r\nContent-Length: 0\r\n\r\n".to_vec(),
                "/sorry/" => b"HTTP/1.1 429 x\r\nContent-Type: text/html\r\nContent-Length: 7\r\n\r\ncaptcha".to_vec(),
                _ => b"HTTP/1.1 403 x\r\nContent-Type: text/html\r\nContent-Length: 1\r\n\r\nx".to_vec(),
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let n = Net::new("system");
        let get = |path: &str| { LOG.lock().unwrap().clear(); let r = rt.block_on(n.get(Req::new(u(&format!("http://127.0.0.1:{p}{path}")), Kind::Page, None))).unwrap(); (r.status, LOG.lock().unwrap().join(", ")) };
        assert_eq!(get("/ara"), (429, "/ara uzun, /sorry/ uzun".into()));
        assert_eq!(get("/red"), (403, "/red uzun, /red kisa".into()));
    }

    #[test]
    fn http() {
        let p = serve(|r| {
            let path = r.split(' ').nth(1).unwrap();
            let ok = |h: &str, b: &str| format!("HTTP/1.1 200 OK\r\n{h}Content-Length: {}\r\n\r\n{b}", b.len()).into_bytes();
            match path {
                "/c" => b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nSet-Cookie: k=1; Path=/\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n".to_vec(),
                "/r" => b"HTTP/1.1 302 x\r\nLocation: /cookie\r\nContent-Length: 0\r\n\r\n".to_vec(),
                "/loop" => b"HTTP/1.1 302 x\r\nLocation: /loop\r\nContent-Length: 0\r\n\r\n".to_vec(),
                "/cookie" => ok("", r.lines().find(|l| l.starts_with("Cookie")).unwrap_or("yok")),
                "/zip" => ok("Content-Type: application/zip\r\n", "PK"),
                "/cut" => b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\nConnection: close\r\n\r\nabc".to_vec(),
                "/bad" => b"selam\r\n\r\n".to_vec(),
                "/js" => b"HTTP/1.1 302 x\r\nLocation: file:///etc/passwd\r\nContent-Length: 0\r\n\r\n".to_vec(),
                _ => ok("", "x"),
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let n = Net::new("system");
        let get = |path: &str, kind, from: Option<&str>| rt.block_on(n.get(Req { url: u(&format!("http://127.0.0.1:{p}{path}")), kind, body: None, from: from.map(u), extra: None, within: Within::default() }));
        assert_eq!(get("/c", Kind::Page, None).unwrap().body, b"abcde");
        assert_eq!(get("/r", Kind::Page, None).unwrap().body, b"Cookie: k=1");
        assert!(get("/loop", Kind::Page, None).is_err());
        assert!(get("/js", Kind::Page, None).unwrap_err().contains("açılamaz"));
        assert_eq!(get("/zip", Kind::Page, None).unwrap().file, Some(("zip".into(), 2)));
        assert!(get("/bad", Kind::Page, None).is_err());
        assert!(get("/x", Kind::Image, Some("https://ornek.com/")).unwrap_err().contains("yerel"), "genel sayfa modeme ulaşamaz");
        assert!(rt.block_on(n.get(Req { url: u("file:///etc/passwd"), kind: Kind::Page, body: None, from: None, extra: None, within: Within::default() })).is_err());
    }

    /// Okul ağı: şifreli DNS engelliyse gittikçe seyrek denenir; yerel adres yalnızca sertifikalı bağlantıda kabul edilir
    #[test]
    fn school_network() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let n = Net::new("cloudflare");
        // Hiçbir şeyin dinlemediği bir adres
        n.server.write().unwrap().as_mut().unwrap().ips = vec![IpAddr::from([127, 0, 0, 9])];
        let sv = n.server.read().unwrap().clone().unwrap();
        rt.block_on(async {
            let mut l = tokio::task::JoinSet::new();
            for x in ["a.test", "b.test", "c.test"] { let (n, sv) = (n.clone(), sv.clone()); l.spawn(async move { n.hidden(&sv, x).await.is_none() }); }
            while let Some(r) = l.join_next().await { assert!(r.unwrap()) }
        });
        let left = |n: &Net| { let d = *n.down.lock().unwrap(); (d.0, d.1.map_or(0, |t| (t - Instant::now()).as_secs())) };
        assert!(matches!(left(&n), (1, 50..=60)), "{:?}", left(&n));
        for k in 1..6 { n.down.lock().unwrap().1 = None; assert!(rt.block_on(n.hidden(&sv, "a.test")).is_none()); assert_eq!(left(&n).0, k + 1) }
        assert!(matches!(left(&n).1, 400..=480));
        let known = |h: &str, ip: [u8; 4]| drop(n.cache.lock().unwrap().insert(h.into(), (vec![ip.into()], Instant::now() + Duration::from_secs(60))));
        known("okul.example.com", [10, 1, 2, 3]);
        known("tuzak.example.com", [127, 0, 0, 1]);
        assert_eq!(rt.block_on(n.resolve("okul.example.com", true)).unwrap(), [IpAddr::from([10, 1, 2, 3])]);
        assert!(rt.block_on(n.resolve("okul.example.com", false)).unwrap_err().to_string().contains("yerel ağ"));
        assert!(rt.block_on(n.resolve("tuzak.example.com", true)).is_err());
    }

    /// IPv6 varsa önce o denenir ve adres türü istekten isteğe değişmez; bağlanamayan adres beklenmeden geçilir
    #[test]
    fn two_families() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let (a, b, c, d) = (ip("1.1.1.1"), ip("1.1.1.2"), ip("2600::1"), ip("2600::2"));
        assert_eq!(arrange(vec![a, b, c, d], true, false), [c, a, d, b]);
        assert_eq!(arrange(vec![c, d, a, b], true, false), [c, a, d, b], "sistem DNS'inin sırası da aynı yere çıkar");
        assert_eq!(arrange(vec![c, a, b], true, true), [a, c, b]);
        assert_eq!(arrange(vec![a, c, b], false, false), [a, b]);
        assert_eq!(arrange(vec![c], false, false), [c]);
        assert!(arrange(vec![], true, false).is_empty());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let n = Net::new("system");
        // Kimsenin dinlemediği IPv6 adresi hemen hata verir. Windows geri çevrilen bağlantıyı kendisi birkaç kez yeniden
        // dener, hatayı geç bildirir; orada adres başına 250 ms geçer
        let at = Instant::now();
        assert!(rt.block_on(n.connect("www.Ornek.com.tr", vec![ip("::1"), ip("::1"), ip("127.0.0.1")], port)).is_some());
        assert!(at.elapsed() < Duration::from_millis(if cfg!(windows) { 900 } else { 200 }), "{:?}", at.elapsed());
        assert!(n.four.lock().unwrap().contains_key("ornek.com.tr"), "site bir süre IPv4'te kalır");
        drop(l);
        assert!(rt.block_on(n.connect("b.com", vec![ip("127.0.0.1"), ip("::1")], port)).is_none());
        assert_eq!(n.four.lock().unwrap().len(), 1);
    }

    /// Şifreli DNS'e iki tür birlikte sorulur; biri gecikir ya da hata verirse öteki yeter
    #[test]
    fn asks_both() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // (hata kodu, gecikme) sırasıyla IPv4 ve IPv6 sorusu için
        let ask = |four: (u8, u64), six: (u8, u64)| rt.block_on(async {
            let n = Net::new("cloudflare");
            let sv = n.server.read().unwrap().clone().unwrap();
            for _ in 0..2 {
                let (mine, mut far) = tokio::io::duplex(4096);
                n.keep(format!("dns {}", sv.host), Box::new(mine), false);
                tokio::spawn(async move {
                    let (mut b, mut t) = (vec![], [0; 1024]);
                    let q = loop {
                        let k = far.read(&mut t).await.unwrap();
                        if k == 0 { return }
                        b.extend_from_slice(&t[..k]);
                        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n").filter(|i| b.len() >= i + 4 + 113) { break b.split_off(i + 4) }
                    };
                    // Ad "a.test": türü 21. bayttadır
                    let ((code, wait), ip) = if q[21] == 1 { (four, vec![1, 1, 1, 1]) } else { (six, [vec![0x26, 0], vec![0; 13], vec![1]].concat()) };
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    let r = [vec![0, 0, 0x81, 0x80 | code, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, q[21], 0, 1, 0, 0, 0, 60, 0, ip.len() as u8], ip].concat();
                    let _ = far.write_all(&[format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", r.len()).into_bytes(), r].concat()).await;
                });
            }
            let at = Instant::now();
            (n.both(&sv, "a.test").await.map(|r| r.0).unwrap_or_default().iter().map(|i| i.is_ipv4()).collect::<Vec<_>>(), at.elapsed() < Duration::from_millis(900))
        });
        assert_eq!(ask((0, 0), (0, 40)), (vec![true, false], true));
        assert_eq!(ask((0, 40), (0, 0)), (vec![true, false], true));
        assert_eq!(ask((0, 0), (0, 2500)), (vec![true], true), "geciken IPv6 sayfayı bekletmez");
        assert_eq!(ask((0, 0), (2, 0)), (vec![true], true));
        assert_eq!(ask((2, 0), (0, 40)), (vec![false], true));
        assert_eq!(ask((2, 0), (2, 0)), (vec![], true));
    }

    /// Kalabalık site aynı anda gelen bağlantıların ancak ikisine yanıt verir, birini keser, gerisini bekletir. Dosyaların hepsi yine
    /// gelir ve siteye altıdan çok bağlantı açılmaz
    #[test]
    fn busy_site() {
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let cert = ck.cert.der().clone();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let cfg = Arc::new(rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert.clone()], key).unwrap());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let seen = Arc::new((AtomicU64::new(0), AtomicU64::new(0)));
        let look = seen.clone();
        std::thread::spawn(move || for (n, s) in l.incoming().enumerate() {
            let (mut s, cfg, look) = (s.unwrap(), cfg.clone(), look.clone());
            look.1.fetch_max(look.0.fetch_add(1, Relaxed) + 1, Relaxed);
            std::thread::spawn(move || {
                let mut b = [0; 8192];
                match n {
                    0 => {}
                    1 | 2 => {
                        let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(cfg).unwrap(), s);
                        while t.read(&mut b).is_ok_and(|n| n > 0) {
                            std::thread::sleep(Duration::from_millis(15));
                            if t.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").is_err() { break }
                        }
                    }
                    _ => while s.read(&mut b).is_ok_and(|n| n > 0) {},
                }
                look.0.fetch_sub(1, Relaxed);
            });
        });
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert).unwrap();
        let n = Net::with_roots("system", roots);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let t = Instant::now();
        rt.block_on(async {
            let mut l = tokio::task::JoinSet::new();
            let from = u(&format!("https://localhost:{p}/"));
            for k in 0..40 { let (n, from) = (n.clone(), from.clone()); l.spawn(async move { n.get(Req { url: from.join(&format!("{k}.css")).unwrap(), kind: Kind::Style, body: None, from: Some(from), extra: None, within: Within::default() }).await.map(|r| r.body) }); }
            while let Some(r) = l.join_next().await { assert_eq!(r.unwrap().unwrap(), b"ok") }
        });
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
        assert!(seen.1.load(Relaxed) <= LANES as u64 + 1, "{}", seen.1.load(Relaxed));
    }

    /// Hiç bitmeyen istekler (canlı akış) sitenin öteki dosyalarını sonsuza dek bekletmez.
    #[test]
    fn endless_requests() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || for s in l.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                let mut b = [0; 4096];
                let n = s.read(&mut b).unwrap_or(0);
                if b[..n].starts_with(b"GET /akis") {
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\n\r\nbir");
                    std::thread::sleep(Duration::from_secs(20));
                } else { let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"); }
            });
        });
        let n = Net::new("system");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let from = u(&format!("http://127.0.0.1:{p}/"));
        let get = |path: String, kind: Kind| { let (n, from) = (n.clone(), from.clone()); async move { n.get(Req { url: from.join(&path).unwrap(), kind, body: None, from: Some(from), extra: None, within: Within::default() }).await.map(|r| r.body) } };
        let t = Instant::now();
        rt.block_on(async {
            for k in 0..LANES { tokio::spawn(get(format!("akis{k}"), Kind::Fetch)); }
            tokio::time::sleep(Duration::from_millis(100)).await;
            assert_eq!(get("kisa".into(), Kind::Image).await.unwrap(), b"ok");
        });
        assert!(t.elapsed() > HOLD / 2 && t.elapsed() < HOLD * 4, "{:?}", t.elapsed());
    }

    /// Uzun bir resim kuyruğu sayfanın betiğini bekletmez.
    /// Sayfa inerken dosyaları istenir, çerezi onlarla gider; ikinci açılışta saklanan kullanılır, eskiyen yalnızca sorulur
    #[test]
    fn ahead_and_kept() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || for s in l.incoming() {
            let (mut s, log) = (s.unwrap(), log.clone());
            std::thread::spawn(move || {
                let (mut b, mut one) = (vec![], [0u8; 1]);
                while s.read(&mut one).unwrap_or(0) == 1 {
                    b.push(one[0]);
                    if !b.ends_with(b"\r\n\r\n") { continue }
                    let q = String::from_utf8_lossy(&b).into_owned();
                    b.clear();
                    let has = |w: &str| q.to_ascii_lowercase().contains(w);
                    log.lock().unwrap().push(format!("{}{}{}", q.split(' ').nth(1).unwrap(), if has("cookie: c=1") { "+c" } else { "" }, if has("if-none-match: \"e\"") { "?" } else { "" }));
                    let part = |s: &mut std::net::TcpStream, t: &str| s.write_all(t.as_bytes()).is_ok();
                    match q.split(' ').nth(1).unwrap() {
                        "/" => {
                            let (x, y) = ("<link rel=stylesheet href=a.css><script src=b.js></script>", "<p>son");
                            part(&mut s, &format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nSet-Cookie: c=1\r\nContent-Length: {}\r\n\r\n{x}", x.len() + y.len()));
                            std::thread::sleep(Duration::from_millis(400));
                            log.lock().unwrap().push("son".into());
                            part(&mut s, y);
                        }
                        "/b.js" if has("if-none-match") => { part(&mut s, "HTTP/1.1 304 Not Modified\r\nETag: \"e\"\r\nCache-Control: no-cache\r\n\r\n"); }
                        "/b.js" => { part(&mut s, "HTTP/1.1 200 OK\r\nETag: \"e\"\r\nCache-Control: no-cache\r\nContent-Length: 2\r\n\r\nok"); }
                        _ => { part(&mut s, "HTTP/1.1 200 OK\r\nCache-Control: max-age=100\r\nContent-Length: 2\r\n\r\nok"); }
                    }
                }
            });
        });
        let d = std::env::temp_dir().join(format!("kizil-one-{}", std::process::id()));
        let n = Net::new("system");
        n.kept.open(d.clone());
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let from = u(&format!("http://127.0.0.1:{p}/"));
        let turn = || rt.block_on(async {
            seen.lock().unwrap().clear();
            assert_eq!(n.open(Req::new(from.clone(), Kind::Page, None), true).await.unwrap().status, 200);
            for (a, k) in [("a.css", Kind::Style), ("b.js", Kind::Script)] {
                let r = n.get(Req::new(from.join(a).unwrap(), k, Some(from.clone()))).await.unwrap();
                assert_eq!((r.status, &r.body[..]), (200, &b"ok"[..]));
            }
            // Yazma arkada sürer
            tokio::time::sleep(Duration::from_millis(300)).await;
            let mut l = seen.lock().unwrap().clone();
            let e = l.iter().position(|x| x == "son").unwrap();
            l[..e].sort();
            l.join(" ")
        });
        assert_eq!(turn(), "/ /a.css+c /b.js+c son");
        assert_eq!(turn(), "/+c /b.js+c? son");
        n.kept.clear();
        assert_eq!(turn(), "/+c /a.css+c /b.js+c son");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn scripts_before_pictures() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || for s in l.incoming() {
            let mut s = s.unwrap();
            std::thread::spawn(move || {
                let mut b = [0; 4096];
                while s.read(&mut b).is_ok_and(|n| n > 0) {
                    std::thread::sleep(Duration::from_millis(40));
                    if s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").is_err() { break }
                }
            });
        });
        let n = Net::new("system");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let from = u(&format!("http://127.0.0.1:{p}/"));
        let order = rt.block_on(async {
            let mut l = tokio::task::JoinSet::new();
            for k in 0..31 {
                let (n, from, kind) = (n.clone(), from.clone(), if k == 30 { Kind::Script } else { Kind::Image });
                l.spawn(async move { n.get(Req { url: from.join(&k.to_string()).unwrap(), kind, body: None, from: Some(from), extra: None, within: Within::default() }).await.unwrap(); kind == Kind::Script });
            }
            let mut order = Vec::new();
            while let Some(r) = l.join_next().await { order.push(r.unwrap()) }
            order
        });
        assert_eq!(order.len(), 31);
        assert!(order.iter().position(|s| *s).unwrap() < 10, "{order:?}");
    }

    /// WebSocket: el sıkışma, maskeli giden ileti, bölünmüş gelen ileti, kapanış
    #[test]
    fn live_wire() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut s = l.accept().unwrap().0;
            let mut b = vec![0; 4096];
            let n = s.read(&mut b).unwrap();
            let q = String::from_utf8_lossy(&b[..n]).into_owned();
            let key = q.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
            let sum = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes());
            // Yarısı el sıkışmayla birlikte gelen, ikiye bölünmüş ileti
            s.write_all(&[format!("HTTP/1.1 101 Tamam\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: {}\r\n\r\n", crate::canvas::base64(sum.as_ref())).as_bytes(), &[1, 2, b'a', b'b'], &[0x80, 1, b'c']].concat()).unwrap();
            let mut f = [0; 9];
            s.read_exact(&mut f).unwrap();
            assert_eq!(f[..2], [0x82, 0x83]);
            let d: Vec<u8> = (0..3).map(|i| f[6 + i] ^ f[2 + i]).collect();
            s.write_all(&[&[0x82, 3], &d[..], &[0x88, 2, 3, 0xE8]].concat()).unwrap();
            let mut f = [0; 8];
            s.read_exact(&mut f).unwrap();
            assert_eq!((f[0], f[6] ^ f[2], f[7] ^ f[3]), (0x88, 3, 0xE8));
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let got = Arc::new(Mutex::new(vec![]));
        let (g, pipe) = (got.clone(), Pipe::new());
        let live = Live(Arc::new(move |f| if let Flow::Data(d) = f { g.lock().unwrap().extend(d) }));
        let ask = |live, pipe| Req { extra: Some(Box::new(Extra { method: "GET".into(), live: Some(live), pipe: Some(pipe), ..Extra::default() })), ..Req::new(u(&format!("ws://127.0.0.1:{p}/")), Kind::Fetch, Some(u("http://127.0.0.1/"))) };
        pipe.to.send(vec![2, 7, 0, 255]).unwrap();
        let n = Net::new("system");
        assert_eq!(rt.block_on(n.fetch(ask(live.clone(), pipe))).unwrap().status, 101);
        assert_eq!(*got.lock().unwrap(), [1, 3, 0, 0, 0, b'a', b'b', b'c', 2, 3, 0, 0, 0, 7, 0, 255, 8, 2, 0, 0, 0, 3, 0xE8]);
        // Güvenli sayfa şifresiz bağlanamaz, internetteki sayfa yerel ağa erişemez
        for from in ["https://a.com/", "http://a.com/"] { assert!(rt.block_on(n.fetch(Req { from: Some(u(from)), ..ask(live.clone(), Pipe::new()) })).is_err()) }
    }

    /// HTTP/2: bütün istekler tek bağlantıda yan yana gider; geri çevrilen yinelenir, istemeyene HTTP/1.1 ile sorulur
    #[test]
    fn many_at_once() {
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let cert = ck.cert.der().clone();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let mut cfg = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert.clone()], key).unwrap();
        cfg.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert).unwrap();
        let n = Net::with_roots("system", roots);
        let (conns, open, most, refused) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        rt.block_on(async {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let p = l.local_addr().unwrap().port();
            let (c, o, m, f) = (conns.clone(), open.clone(), most.clone(), refused.clone());
            tokio::spawn(async move {
                let tls = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
                while let Ok((s, _)) = l.accept().await {
                    let Ok(mut s) = tls.accept(s).await else { continue };
                    c.fetch_add(1, Relaxed);
                    let (o, m, f) = (o.clone(), m.clone(), f.clone());
                    tokio::spawn(async move {
                        if s.get_ref().1.alpn_protocol() != Some(b"h2") {
                            let mut b = [0; 4096];
                            while s.read(&mut b).await.is_ok_and(|n| n > 0) { s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\neski").await.unwrap() }
                            return;
                        }
                        let mut s = h2::server::handshake(s).await.unwrap();
                        while let Some(Ok((q, mut a))) = s.accept().await {
                            let (o, m, f) = (o.clone(), m.clone(), f.clone());
                            tokio::spawn(async move {
                                m.fetch_max(o.fetch_add(1, Relaxed) + 1, Relaxed);
                                let mut b = q.into_parts();
                                let mut got = 0;
                                while let Some(Ok(d)) = b.1.data().await { got += d.len(); let _ = b.1.flow_control().release_capacity(d.len()); }
                                tokio::time::sleep(Duration::from_millis(60)).await;
                                o.fetch_sub(1, Relaxed);
                                match b.0.uri.path() {
                                    "/ret" if f.fetch_add(1, Relaxed) == 0 => return a.send_reset(h2::Reason::REFUSED_STREAM),
                                    "/tek" => return a.send_reset(h2::Reason::HTTP_1_1_REQUIRED),
                                    _ => {}
                                }
                                let r = http::Response::builder().header("set-cookie", "a=1").header("set-cookie", "b=2").body(()).unwrap();
                                let cookie = b.0.headers.get("cookie").map_or("", |c| c.to_str().unwrap()).to_string();
                                a.send_response(r, false).unwrap().send_data(format!("{got} {cookie}").into(), true).unwrap();
                            });
                        }
                    });
                }
            });
            let at = |s: &str| u(&format!("https://localhost:{p}{s}"));
            let page = at("/");
            assert_eq!(n.get(Req::new(page.clone(), Kind::Page, None)).await.unwrap().body, b"0 ");
            let l: Vec<_> = (0..30).map(|i| { let (n, q) = (n.clone(), Req::new(at(&format!("/r{i}")), Kind::Image, Some(page.clone()))); tokio::spawn(async move { n.get(q).await.unwrap().body }) }).collect();
            for x in l { assert_eq!(x.await.unwrap(), b"0 a=1; b=2") }
            assert!(conns.load(Relaxed) == 1 && most.load(Relaxed) > 20, "{conns:?} {most:?}");
            let form = |s: &str, n: usize| Req { body: Some(vec![b'a'; n]), ..Req::new(at(s), Kind::Page, Some(page.clone())) };
            assert_eq!(n.get(form("/form", 3_000_000)).await.unwrap().body, b"3000000 a=1; b=2");
            assert_eq!(n.get(form("/ret", 5)).await.unwrap().body, b"5 a=1; b=2");
            assert_eq!(n.get(Req::new(at("/tek"), Kind::Page, None)).await.unwrap().body, b"eski");
            assert_eq!(n.get(Req::new(at("/"), Kind::Page, None)).await.unwrap().body, b"eski");
        });
    }

    /// Geçersiz sertifika hiçbir koşulda kabul edilmez; geçerli olan çalışır.
    #[test]
    fn certificates() {
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let cert = ck.cert.der().clone();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let cfg = Arc::new(rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert.clone()], key).unwrap());
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        std::thread::spawn(move || for s in l.incoming() {
            let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(cfg.clone()).unwrap(), s.unwrap());
            let mut b = [0; 4096];
            if t.read(&mut b).is_ok() {
                let _ = t.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let req = |h: &str| Req { url: u(&format!("https://{h}:{p}/")), kind: Kind::Page, body: None, from: None, extra: None, within: Within::default() };
        let m = rt.block_on(Net::new("system").get(req("localhost"))).unwrap_err();
        assert!(m.contains("tanınan bir kurum") && foreign(&m) == cfg!(windows));
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert).unwrap();
        let n = Net::with_roots("system", roots);
        assert_eq!(rt.block_on(n.get(req("localhost"))).unwrap().body, b"ok");
        let m = rt.block_on(n.get(req("127.0.0.1"))).unwrap_err();
        assert!(m.contains("ait değil") && !foreign(&m));
    }
}
