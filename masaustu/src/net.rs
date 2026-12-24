// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Yerleşik şifreli DNS. Chromium'un bağlantıları 127.0.0.1'deki küçük bir SOCKS5 aktarıcıdan geçer;
//! site adlarını burada DNS-over-HTTPS (olmazsa DNS-over-TLS) ile kendimiz çözeriz.
//! Aktarıcı içeriği görmez: HTTPS trafiği şifreli hâliyle geçer.
use std::{
    collections::HashMap,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc, Mutex, OnceLock, RwLock,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{copy_bidirectional_with_sizes, AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_rustls::{client::TlsStream, rustls, TlsConnector};

#[allow(deprecated)]
fn crypto() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

type R<T> = io::Result<T>;

fn err(m: &str) -> io::Error {
    io::Error::other(m.to_string())
}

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
        "cloudflare-guard" => s("security.cloudflare-dns.com", [1, 1, 1, 2], [1, 0, 0, 2]),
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

// ---- DNS iletisi ----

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
    // EDNS dolgusu: her sorgu 128'in katı uzunlukta olur, boyundan hangi site olduğu anlaşılmaz (RFC 8467)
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
        c => return Err(err(&format!("DNS hatası {c}"))),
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
            (28, 16) => out.push(IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(d).unwrap()))),
            _ => {}
        }
        ttl = ttl.min(t);
        i += 10 + n;
    }
    Ok((out, ttl))
}

/// Yerel ağ, bu bilgisayar ya da ayrılmış adres mi?
fn private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || (o[0] == 100 && o[1] & 0xC0 == 64)
        }
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or(a.is_loopback() || a.is_unspecified() || a.segments()[0] & 0xfe00 == 0xfc00 || a.segments()[0] & 0xffc0 == 0xfe80, |v| private(&IpAddr::V4(v))),
    }
}

#[derive(Default)]
struct Stats {
    asked: AtomicU64,
    cached: AtomicU64,
    failed: AtomicU64,
    guarded: AtomicU64,
    ms: AtomicU64,
}

// ---- çözücü ----

struct Conn {
    s: TlsStream<TcpStream>,
    doh: bool,
}

pub struct Dns {
    server: RwLock<Option<Server>>,
    cache: Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>,
    idle: Mutex<Vec<(String, Instant, Conn)>>,
    tls: TlsConnector,
    stats: Stats,
    pub guard: AtomicBool,
    rt: OnceLock<tokio::runtime::Handle>,
    /// Sunucuya ulaşılamadıysa bu ana dek sistem DNS'i kullanılır; her adreste yeniden beklenmez
    down: Mutex<Option<Instant>>,
}

impl Dns {
    pub fn new(id: &str) -> Arc<Self> {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        Self::with_roots(id, roots)
    }
    fn with_roots(id: &str, roots: rustls::RootCertStore) -> Arc<Self> {
        let cfg = rustls::ClientConfig::builder_with_provider(crypto())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        Arc::new(Self { server: RwLock::new(server(id)), cache: Mutex::default(), idle: Mutex::default(), tls: TlsConnector::from(Arc::new(cfg)), down: Mutex::default(), stats: Stats::default(), guard: AtomicBool::new(true), rt: OnceLock::new() })
    }
    pub fn set(self: &Arc<Self>, id: &str) {
        *self.server.write().unwrap() = server(id);
        self.cache.lock().unwrap().clear();
        self.idle.lock().unwrap().clear();
        *self.down.lock().unwrap() = None;
        if let (Some(rt), "auto") = (self.rt.get(), id) {
            rt.spawn(self.clone().pick());
        }
    }
    /// "Otomatik": üç sunucuyu yarıştırır, en hızlı yanıt vereni kullanır.
    async fn pick(self: Arc<Self>) {
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        for id in ["cloudflare", "google", "quad9"] {
            let (d, tx) = (self.clone(), tx.clone());
            tokio::spawn(async move {
                let Some(sv) = server(id) else { return };
                // İlk soru bağlantıyı açar, sonraki ikisi yarışır
                let _ = d.secure(&sv, "example.com").await;
                for n in ["wikipedia.org", "github.com"] {
                    if d.secure(&sv, n).await.is_err() {
                        return;
                    }
                }
                let _ = tx.send(sv).await;
            });
        }
        drop(tx);
        if let Some(sv) = rx.recv().await {
            *self.server.write().unwrap() = Some(sv);
        }
    }
    /// [şifreli sorulan, önbellekten, ulaşılamayan, engellenen yönlendirme, ortalama ms, sunucu]
    pub fn report(&self) -> (u64, u64, u64, u64, u64, String) {
        let s = &self.stats;
        let n = s.asked.load(Relaxed);
        let name = self.server.read().unwrap().as_ref().map(|s| s.host.clone()).unwrap_or_default();
        (n, s.cached.load(Relaxed), s.failed.load(Relaxed), s.guarded.load(Relaxed), s.ms.load(Relaxed) / n.max(1), name)
    }

    async fn dial(&self, sv: &Server, doh: bool) -> R<Conn> {
        let port = if doh { 443 } else { 853 };
        let ips = if sv.ips.is_empty() { system(&sv.host).await? } else { sv.ips.clone() };
        let name = rustls::pki_types::ServerName::try_from(sv.host.clone()).map_err(|_| err("geçersiz DNS sunucusu"))?;
        let mut last = err("DNS sunucusuna ulaşılamadı");
        for ip in ips.into_iter().take(2) {
            let go = async {
                let t = TcpStream::connect((ip, port)).await?;
                let _ = t.set_nodelay(true);
                self.tls.connect(name.clone(), t).await
            };
            match timeout(Duration::from_millis(1500), go).await {
                Ok(Ok(s)) => return Ok(Conn { s, doh }),
                Ok(Err(e)) => last = e,
                Err(_) => {}
            }
        }
        Err(last)
    }

    async fn exchange(c: &mut Conn, sv: &Server, q: &[u8]) -> R<Vec<u8>> {
        if !c.doh {
            let mut m = (q.len() as u16).to_be_bytes().to_vec();
            m.extend(q);
            c.s.write_all(&m).await?;
            c.s.flush().await?;
            let n = c.s.read_u16().await? as usize;
            let mut b = vec![0; n];
            c.s.read_exact(&mut b).await?;
            return Ok(b);
        }
        let mut m = format!("POST {} HTTP/1.1\r\nHost: {}\r\nAccept: application/dns-message\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\n\r\n", sv.path, sv.host, q.len()).into_bytes();
        m.extend(q);
        c.s.write_all(&m).await?;
        c.s.flush().await?;
        let mut b = Vec::with_capacity(1024);
        let end = loop {
            if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
                break i + 4;
            }
            if b.len() > 16384 || c.s.read_buf(&mut b).await? == 0 {
                return Err(err("eksik HTTP yanıtı"));
            }
        };
        let head = String::from_utf8_lossy(&b[..end]).to_lowercase();
        let n: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok()).ok_or_else(|| err("uzunluksuz HTTP yanıtı"))?;
        if !head.starts_with("http/1.1 200") || n > 65535 {
            return Err(err("DNS sunucusu isteği reddetti"));
        }
        while b.len() < end + n {
            if c.s.read_buf(&mut b).await? == 0 {
                return Err(err("eksik HTTP yanıtı"));
            }
        }
        Ok(b[end..end + n].to_vec())
    }

    async fn ask(&self, sv: &Server, q: &[u8]) -> R<Vec<u8>> {
        // Boşta bekleyen bağlantı varsa onu kullan; kapanmışsa yenisini aç
        let old = {
            let mut v = self.idle.lock().unwrap();
            v.retain(|c| c.1.elapsed() < Duration::from_secs(55));
            v.iter().position(|c| c.0 == sv.host).map(|i| v.swap_remove(i).2)
        };
        if let Some(mut c) = old {
            if let Ok(Ok(b)) = timeout(Duration::from_millis(1500), Self::exchange(&mut c, sv, q)).await {
                self.keep(sv, c);
                return Ok(b);
            }
        }
        let mut last = err("DNS yanıt vermedi");
        for doh in [true, false] {
            let r = timeout(Duration::from_secs(4), async {
                let mut c = self.dial(sv, doh).await?;
                let b = Self::exchange(&mut c, sv, q).await?;
                Ok::<_, io::Error>((c, b))
            });
            match r.await {
                Ok(Ok((c, b))) => {
                    self.keep(sv, c);
                    return Ok(b);
                }
                Ok(Err(e)) => last = e,
                Err(_) => {}
            }
        }
        Err(last)
    }
    fn keep(&self, sv: &Server, c: Conn) {
        let mut v = self.idle.lock().unwrap();
        if v.len() < 8 {
            v.push((sv.host.clone(), Instant::now(), c));
        }
    }

    async fn secure(&self, sv: &Server, name: &str) -> R<(Vec<IpAddr>, u32)> {
        let a = parse(&self.ask(sv, &query(name, 1)?).await?)?;
        if !a.0.is_empty() {
            return Ok(a);
        }
        parse(&self.ask(sv, &query(name, 28)?).await?)
    }

    /// Açılışta birkaç bağlantıyı hazır tutar; ilk sayfa DNS el sıkışmasını beklemez.
    async fn warm(self: Arc<Self>) {
        let Some(sv) = self.server.read().unwrap().clone() else { return };
        for _ in 0..3 {
            let d = self.clone();
            let sv = sv.clone();
            tokio::spawn(async move {
                if let Ok(Ok(c)) = timeout(Duration::from_secs(4), d.dial(&sv, true)).await {
                    d.keep(&sv, c);
                }
            });
        }
    }

    pub async fn resolve(self: &Arc<Self>, name: &str) -> R<Vec<IpAddr>> {
        if let Ok(ip) = name.parse::<IpAddr>() {
            return Ok(vec![ip]);
        }
        let name = name.to_lowercase();
        let sv = self.server.read().unwrap().clone();
        // Yerel ağ adlarını dışarıya sorma
        let local = !name.contains('.') || [".local", ".lan", ".home", ".internal", ".localhost", ".home.arpa"].iter().any(|s| name.ends_with(s));
        let Some(sv) = sv.filter(|_| !local) else { return system(&name).await };
        if let Some((v, t)) = self.cache.lock().unwrap().get(&name) {
            let now = Instant::now();
            if *t > now {
                self.stats.cached.fetch_add(1, Relaxed);
                return Ok(v.clone());
            }
            // Süresi yeni dolduysa eskisini hemen ver, arkada tazele
            if now - *t < Duration::from_secs(1800) && !v.is_empty() {
                let (d, n, v) = (self.clone(), name.clone(), v.clone());
                tokio::spawn(async move {
                    if let Ok((v, ttl)) = d.secure(&sv, &n).await {
                        d.cache.lock().unwrap().insert(n, (v, Instant::now() + Duration::from_secs(ttl.clamp(30, 3600) as u64)));
                    }
                });
                return Ok(v);
            }
        }
        if self.down.lock().unwrap().is_some_and(|t| t > Instant::now()) {
            return system(&name).await;
        }
        let begin = Instant::now();
        match self.secure(&sv, &name).await {
            Ok((mut v, ttl)) => {
                self.stats.asked.fetch_add(1, Relaxed);
                self.stats.ms.fetch_add(begin.elapsed().as_millis() as u64, Relaxed);
                // Genel bir ad yerel ağdaki bir cihazı gösteriyorsa saldırı olabilir (modem arayüzü vb.)
                if self.guard.load(Relaxed) && !name.ends_with(".plex.direct") && v.iter().any(private) {
                    self.stats.guarded.fetch_add(1, Relaxed);
                    v.clear();
                }
                let mut c = self.cache.lock().unwrap();
                if c.len() > 4000 {
                    c.clear();
                }
                c.insert(name, (v.clone(), Instant::now() + Duration::from_secs(ttl.clamp(30, 3600) as u64)));
                Ok(v)
            }
            // Şifreli DNS'e hiç ulaşılamıyorsa internetsiz bırakma
            Err(_) => {
                self.stats.failed.fetch_add(1, Relaxed);
                *self.down.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
                system(&name).await
            }
        }
    }
}

async fn system(name: &str) -> R<Vec<IpAddr>> {
    Ok(tokio::net::lookup_host((name, 0)).await?.map(|a| a.ip()).collect())
}

// ---- SOCKS5 aktarıcı ----

async fn client(mut c: TcpStream, dns: Arc<Dns>) -> R<()> {
    let _ = c.set_nodelay(true);
    let n = {
        let mut h = [0; 2];
        c.read_exact(&mut h).await?;
        if h[0] != 5 {
            return Err(err("SOCKS5 değil"));
        }
        h[1] as usize
    };
    c.read_exact(&mut vec![0; n]).await?;
    c.write_all(&[5, 0]).await?;
    let mut h = [0; 4];
    c.read_exact(&mut h).await?;
    if h[1] != 1 {
        c.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Ok(());
    }
    let ips = match h[3] {
        1 => Ok(vec![IpAddr::from(c.read_u32().await?.to_be_bytes())]),
        4 => Ok(vec![IpAddr::from(c.read_u128().await?.to_be_bytes())]),
        _ => {
            let mut b = vec![0; c.read_u8().await? as usize];
            c.read_exact(&mut b).await?;
            let port = c.read_u16().await?;
            let r = dns.resolve(&String::from_utf8_lossy(&b)).await;
            return relay(c, r, port).await;
        }
    };
    let port = c.read_u16().await?;
    relay(c, ips, port).await
}

/// Adresleri 250 ms arayla dener, ilk bağlananı kullanır; bozuk bir sunucu sayfayı bekletmez.
async fn race(ips: Vec<IpAddr>, port: u16) -> Option<TcpStream> {
    let mut set = tokio::task::JoinSet::new();
    for (n, ip) in ips.into_iter().take(4).enumerate() {
        set.spawn(async move {
            tokio::time::sleep(Duration::from_millis(250 * n as u64)).await;
            timeout(Duration::from_secs(8), TcpStream::connect(SocketAddr::new(ip, port))).await.ok()?.ok()
        });
    }
    while let Some(r) = set.join_next().await {
        if let Ok(Some(s)) = r {
            return Some(s);
        }
    }
    None
}

/// Küçük bir HTTPS indirici (filtre listeleri için). Yalnızca 200 yanıtını kabul eder.
pub fn fetch(dns: &Arc<Dns>, url: &str, max: usize) -> Result<Vec<u8>, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let (host, path) = url.strip_prefix("https://").and_then(|r| r.split_once('/')).ok_or_else(|| err("adres geçersiz"))?;
        let work = async {
            let s = race(dns.resolve(host).await?, 443).await.ok_or_else(|| err("bağlanılamadı"))?;
            let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|_| err("adres geçersiz"))?;
            let mut s = dns.tls.connect(name, s).await?;
            s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Kizil\r\nAccept: */*\r\nConnection: close\r\n\r\n").as_bytes()).await?;
            s.flush().await?;
            let mut b = vec![];
            loop {
                match s.read_buf(&mut b).await {
                    Ok(0) => break,
                    Ok(_) if b.len() > max + 65536 => return Err(err("dosya çok büyük")),
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                    Err(e) => return Err(e),
                }
            }
            body(&b).ok_or_else(|| err("yanıt eksik ya da hatalı"))
        };
        timeout(Duration::from_secs(60), work).await.map_err(|_| err("zaman aşımı"))?
    })
    .map_err(|e: io::Error| e.to_string())
}

/// HTTP/1.1 yanıtının gövdesi. Yarım kalmış yanıt None.
fn body(b: &[u8]) -> Option<Vec<u8>> {
    let end = b.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    let head = String::from_utf8_lossy(&b[..end]).to_lowercase();
    if !head.starts_with("http/1.1 200") {
        return None;
    }
    let mut r = &b[end..];
    if !head.contains("transfer-encoding: chunked") {
        let n: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok())?;
        return r.get(..n).map(<[u8]>::to_vec);
    }
    let mut out = vec![];
    loop {
        let i = r.windows(2).position(|w| w == b"\r\n")?;
        let n = usize::from_str_radix(std::str::from_utf8(&r[..i]).ok()?.split(';').next()?.trim(), 16).ok()?;
        if n == 0 {
            return Some(out);
        }
        out.extend(r.get(i + 2..i + 2 + n)?);
        r = r.get(i + 4 + n..)?;
    }
}

async fn relay(mut c: TcpStream, ips: R<Vec<IpAddr>>, port: u16) -> R<()> {
    let Some(mut up) = race(ips.unwrap_or_default(), port).await else {
        c.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Ok(());
    };
    let _ = up.set_nodelay(true);
    c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    copy_bidirectional_with_sizes(&mut c, &mut up, 8 << 10, 48 << 10).await?;
    Ok(())
}

/// Tek iş parçacıklı aktarıcıyı başlatır, dinlediği portu döndürür.
/// `prefer`: önceki açılışta kullanılan kapı. Numara değişirse WebView2 arkada kalan süreciyle uyuşmaz.
pub fn start(dns: Arc<Dns>, auto: bool, prefer: u16) -> io::Result<u16> {
    let bind = |p| std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, p));
    let l = bind(prefer).or_else(|_| bind(0))?;
    l.set_nonblocking(true)?;
    let port = l.local_addr()?.port();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name("dns".into()).spawn(move || {
        rt.block_on(async move {
            let Ok(l) = TcpListener::from_std(l) else { return };
            let _ = dns.rt.set(tokio::runtime::Handle::current());
            tokio::spawn(dns.clone().warm());
            if auto {
                tokio::spawn(dns.clone().pick());
            }
            loop {
                match l.accept().await {
                    Ok((c, _)) => drop(tokio::spawn(client(c, dns.clone()))),
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        })
    })?;
    Ok(port)
}

/// Ayarlardaki "Sına" düğmesi: milisaniye ya da hata.
pub fn test(id: &str) -> Result<u64, String> {
    let sv = server(id).ok_or("Geçersiz DNS adresi")?;
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let d = Dns::new(id);
        // İlk soru bağlantıyı kurar; ikincisi gerçek gecikmeyi ölçer
        d.secure(&sv, "example.com").await.map_err(|e| e.to_string())?;
        let t = Instant::now();
        d.secure(&sv, "wikipedia.org").await.map_err(|e| e.to_string())?;
        Ok(t.elapsed().as_millis() as u64)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn answer(q: &[u8], ip: [u8; 4]) -> Vec<u8> {
        // Sondaki EDNS kaydını at
        let end = 12 + q[12..].iter().position(|b| *b == 0).unwrap() + 5;
        let mut r = q[..end].to_vec();
        r[11] = 0;
        (r[2], r[3], r[7]) = (0x81, 0x80, 2);
        r.extend([0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 2, 0xC0, 12]); // CNAME
        r.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 90, 0, 4]);
        r.extend(ip);
        r
    }

    #[test]
    fn wire() {
        let q = query("a.example.com", 1).unwrap();
        assert_eq!(parse(&answer(&q, [1, 2, 3, 4])).unwrap(), (vec!["1.2.3.4".parse().unwrap()], 60));
        assert_eq!((q.len() % 128, query("cok.daha.uzun.bir.alan.adi.example.com", 28).unwrap().len() % 128), (0, 0));
        assert_eq!(body(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n").unwrap(), b"abcde");
        assert!(body(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc").is_none() && body(b"HTTP/1.1 404 x\r\nContent-Length: 0\r\n\r\n").is_none());
        for (a, p) in [("192.168.1.1", true), ("127.0.0.1", true), ("::1", true), ("::ffff:10.0.0.1", true), ("100.64.0.1", true), ("8.8.8.8", false), ("2606:4700::1", false)] {
            assert_eq!(private(&a.parse().unwrap()), p, "{a}");
        }
        let mut nx = q.clone();
        (nx[2], nx[3]) = (0x81, 0x83);
        assert!(parse(&nx).unwrap().0.is_empty());
        let a = answer(&q, [1, 2, 3, 4]);
        for i in 0..a.len() {
            let _ = parse(&a[..i]);
        }
        assert!(query(&"x".repeat(64), 1).is_err() && query("a..b", 1).is_err());
        assert_eq!(server("https://dns.ornek.com/abc").unwrap().path, "/abc");
        assert!(server("system").is_none() && server("https://a b/").is_none());
    }

    /// Gerçek TLS ile sahte bir DoH sunucusu, üstünde SOCKS5 ile uçtan uca bağlantı.
    #[test]
    fn doh_through_socks() {
        let ck = rcgen::generate_simple_self_signed(vec!["dns.test".to_string()]).unwrap();
        let cert = ck.cert.der().clone();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert.clone()).unwrap();
        let cfg = rustls::ServerConfig::builder_with_provider(crypto()).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![cert], key).unwrap();
        // 443'ü dinleyebilmek için ayrı loopback adresi
        let doh = std::net::TcpListener::bind("127.0.0.53:443").or_else(|_| std::net::TcpListener::bind("127.0.0.54:443")).unwrap();
        let ip = doh.local_addr().unwrap().ip();
        let hits = Arc::new(Mutex::new((0, 0)));
        let h2 = hits.clone();
        std::thread::spawn(move || {
            for s in doh.incoming() {
                h2.lock().unwrap().0 += 1;
                let mut t = rustls::StreamOwned::new(rustls::ServerConnection::new(Arc::new(cfg.clone())).unwrap(), s.unwrap());
                let h3 = h2.clone();
                std::thread::spawn(move || {
                    let mut b = vec![];
                    let mut one = [0; 1];
                    while t.read(&mut one).unwrap_or(0) == 1 {
                        b.push(one[0]);
                        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
                            let n: usize = String::from_utf8_lossy(&b[..i]).lines().find_map(|l| l.strip_prefix("Content-Length: ")?.parse().ok()).unwrap();
                            let mut q = vec![0; n];
                            t.read_exact(&mut q).unwrap();
                            h3.lock().unwrap().1 += 1;
                            let a = answer(&q, [127, 0, 0, 1]);
                            write!(t, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", a.len()).unwrap();
                            t.write_all(&a).unwrap();
                            t.flush().unwrap();
                            b.clear();
                        }
                    }
                });
            }
        });
        let web = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let wp = web.local_addr().unwrap().port();
        std::thread::spawn(move || web.incoming().for_each(|s| s.unwrap().write_all(b"merhaba").unwrap()));

        let dns = Dns::with_roots("system", roots);
        *dns.server.write().unwrap() = Some(Server { host: "dns.test".into(), path: "/dns-query".into(), ips: vec![ip] });
        let port = start(dns.clone(), false, 0).unwrap();
        let get = |name: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(&[5, 1, 0]).unwrap();
            s.read_exact(&mut [0; 2]).unwrap();
            let mut m = vec![5, 1, 0, 3, name.len() as u8];
            m.extend(name.as_bytes());
            m.extend(wp.to_be_bytes());
            s.write_all(&m).unwrap();
            let mut r = [0; 10];
            s.read_exact(&mut r).unwrap();
            assert_eq!(r[1], 0);
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        // Koruma açıkken 127.0.0.1'e yönlenen genel ad reddedilir
        dns.guard.store(true, Relaxed);
        assert!(tokio::runtime::Runtime::new().unwrap().block_on(dns.resolve("tuzak.ornek.com")).unwrap().is_empty());
        dns.guard.store(false, Relaxed);
        hits.lock().unwrap().1 = 0;
        assert_eq!(get("bir.ornek.com"), "merhaba");
        assert_eq!(get("iki.ornek.com"), "merhaba");
        assert_eq!(get("iki.ornek.com"), "merhaba"); // önbellekten
        assert_eq!((dns.report().0, dns.report().1, dns.report().3), (3, 1, 1));
        assert_eq!(hits.lock().unwrap().1, 2); // üç istek, iki sorgu
    }
}
