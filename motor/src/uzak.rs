// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Uzak sayfa. Betikli web siteleri ayrı ve kapalı bir süreçte, "kutu"da işlenir; betiklerini bu yüzden hızlı V8
//! çalıştırabilir. V8'de bir açık bulan kötü bir sayfa bile dosyalara, ağa ve öteki sekmelere ulaşamaz.
//! Kutudaki süreç aynı programdır (`--kutu`) ve aynı sayfa kodunu (src/page.rs) çalıştırır. Sekmenin penceredeki işçisi
//! ona aracılık eder: isteklerini denetler, sayfanın adresi adına yerine getirir, çizdiklerini pencereye verir.
//! İletiler: 4 bayt uzunluk, 1 bayt tür, içerik (src/tel.rs).
use crate::{
    cerceve::{Nest, Perch, Up},
    css::Rgba,
    dom::Id,
    net::{self, Flow, Kind, Live, Net, Req, Resp, Within},
    page::{self, Act, Cmd, Ctx, Ev, Scene},
    paint::{It, List, Pics, Shots, R},
    shot::Shot,
    tel::{In, Tel},
    text::{Def, Face, Fonts, Guests, Table},
};
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{self, BufReader, BufWriter, Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
        mpsc::{channel, Sender},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use kutu::Kid;
use tokio::{sync::oneshot, task::AbortHandle};
use url::Url;

/// Bir ileti en çok bu kadar olur (24 milyon piksellik resim)
const MOST: usize = 100 << 20;
/// Resimler borudan bu büyüklükte parçalarla geçer
const CHUNK: usize = 256 << 10;
/// Kutunun ilk sözü. Açılışta kitaplıkların yazdığı şeyler varsa atlanır
const MARK: &[u8; 12] = b"\0KIZIL-KUTU\n";
/// Programı kutu olarak başlatan bağımsız değişken
pub const ARG: &str = "--kutu";

// pencereden kutuya
const HELLO: u8 = 0;
const CMD: u8 = 1;
const DONE: u8 = 2;
const FLOW: u8 = 3;
const TOLD: u8 = 4;
/// Kullanıcının YDKOS seçimi ve yapay zekânın dosyası: videolar kutuda çözülür, ara kareler de orada üretilir
const WISH: u8 = 5;
// kutudan pencereye
const READY: u8 = 0;
const EV: u8 = 1;
const ASK: u8 = 2;
const DROP: u8 = 3;
const COOKIE: u8 = 4;
const BAKE: u8 = 5;
const SEED: u8 = 6;
const KEEP: u8 = 7;
const FILE: u8 = 8;
const FACE: u8 = 9;
const SCENE: u8 = 10;
const LOG: u8 = 11;
const PUSH: u8 = 12;
/// Çizim alanının değişen yerleri. Pikseller iletinin sonundadır ve ara belleğe alınmadan doğrudan yerine okunur
const PATCH: u8 = 13;
/// Oynayan videonun karesi ve sesi (src/film.rs): çözücü kutudadır, pencere gösterir ve çalar
const FILM: u8 = 14;
const HEAR: u8 = 15;

/// Kutudan gelen sayfa isteğinde yalnızca dosyalı formun türü geçerlidir; başlıkları ve yöntemi sayfa seçemez
fn parts(r: &Req) -> Option<Box<net::Extra>> {
    let t = &r.extra.as_ref().filter(|_| r.body.is_some())?.ctype;
    let b = t.strip_prefix("multipart/form-data; boundary=")?;
    (b.len() < 71 && b.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')).then(|| Box::new(net::Extra { method: "POST".into(), ctype: t.clone(), ..Default::default() }))
}

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn frame(kind: u8, f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut o = vec![0, 0, 0, 0, kind];
    f(&mut o);
    let n = (o.len() - 4) as u32;
    o[..4].copy_from_slice(&n.to_le_bytes());
    o
}
fn read(r: &mut impl Read, b: &mut Vec<u8>) -> Option<()> {
    let mut n = [0; 4];
    r.read_exact(&mut n).ok()?;
    let n = u32::from_le_bytes(n) as usize;
    if n == 0 || n > MOST { return None }
    // Art arda gelen büyük iletilerde bellek her seferinde yeniden istenmez
    if b.capacity() > 4 << 20 && n < b.capacity() / 8 { *b = vec![] }
    b.clear();
    (r.by_ref().take(n as u64).read_to_end(b).ok()? == n).then_some(())
}

// ---- pencere tarafı ----

/// Kutudan sekmenin işçisine haberler; ilk değer kutunun numarasıdır
pub enum News {
    /// Kapandı ve sayfa bekliyor, ya da neden kapanamadığı
    Ready(u64, Result<(), String>),
    Lost(u64),
    /// Sayfa kendisi başka adrese gidiyor: (istek, geçmişteki kaydın yerine mi, kaçıncı yönlendirme)
    Load(u64, Req, bool, u32),
}

/// Kutudaki sayfanın yeri. İstekler, çerezler ve kayıtlar hep bu adres adınadır; kutunun söylediği adrese bakılmaz
struct Seat { url: Option<Url>, touch: Instant, /** başka sitenin içindeyse o site */ part: Option<Arc<str>>, /** sayfadaki eklentiler */ guests: Vec<String> }

/// Bir sekmenin kutusu; bırakılınca süreç kapanır
pub struct Kutu {
    pub id: u64,
    /// Süreç kapandı (kilitlendi), sayfa alabilir
    pub ready: bool,
    site: Option<String>,
    to: Sender<Vec<u8>>,
    seat: Arc<Mutex<Seat>>,
    kid: Arc<Mutex<Kid>>,
}
impl Drop for Kutu {
    fn drop(&mut self) { hold(&self.kid).stop() }
}

/// Bu bilgisayarda kutu kapatılamıyor: sayfalar eskisi gibi pencerenin kendi sürecinde, Boa ile açılır
static BAD: AtomicBool = AtomicBool::new(false);
/// Bu işletim sisteminde kutu var mı. macOS'ta kaçış sınaması açık buluyor: düzelene kadar orada sayfalar pencerenin sürecinde, Boa ile açılır
pub fn able() -> bool { cfg!(any(target_os = "linux", windows)) && !(cfg!(feature = "cek") && std::env::var_os("KUTUSUZ").is_some()) }
pub fn usable(ctx: &Ctx) -> bool { ctx.kutu && !BAD.load(Relaxed) }
pub fn give_up(why: &str) {
    if !BAD.swap(true, Relaxed) { crate::store::log(&format!("sayfa kutusu kullanılamıyor: {why}")) }
}

fn site(u: &Url) -> String { format!("{} {} {}", u.scheme(), net::site(u.host_str().unwrap_or("")), u.port_or_known_default().unwrap_or(0)) }

/// Kutunun açamaması gereken klasörler: tarayıcının verileri (çerezler, şifreler), kullanıcının klasörü ve indirdikleri
fn own() -> Vec<String> { [crate::store::data(), crate::store::home(), crate::store::downloads()].iter().map(|p| p.to_string_lossy().into_owned()).collect() }
/// Programı kutu olarak başlatır: (süreç, ona yazılan, ondan okunan)
fn start() -> io::Result<(Kid, std::fs::File, std::fs::File)> {
    let mut env: Vec<(&str, OsString)> = vec![("KUTU", "1".into())];
    for k in ["LANG", "LC_ALL", "TZ", "KIZIL_GUNLUK", "DOMJS", "LD_LIBRARY_PATH", #[cfg(test)] "KUTU_SINA"] { env.extend(std::env::var_os(k).map(|v| (k, v))) }
    let args: &[&str] = if cfg!(test) { &["uzak::tests::inside", "--exact", "--nocapture", "--ignored"] } else { &[ARG] };
    Kid::open(args, &env, crate::noisy())
}

impl Kutu {
    /// `tab`: sekmenin adı (sessionStorage), `back`: sekmenin işçisi, `out`: pencere
    pub fn open(ctx: &Arc<Ctx>, tab: &str, back: Sender<Cmd>, out: Box<dyn Fn(Ev) + Send>) -> Option<Kutu> {
        static LAST: AtomicU64 = AtomicU64::new(1);
        let id = LAST.fetch_add(1, Relaxed);
        let (kid, mut w, mut r) = start().map_err(|e| give_up(&e.to_string())).ok()?;
        let mut table = ctx.fonts.table();
        for f in &mut table.0 { *f = kid.lend(f) }
        let (kid, seat) = (Arc::new(Mutex::new(kid)), Arc::new(Mutex::new(Seat { url: None, touch: Instant::now(), part: None, guests: vec![] })));
        let (to, queue) = channel::<Vec<u8>>();
        let _ = to.send(frame(HELLO, |o| { crate::VERSION.to_string().put(o); table.put(o); own().put(o) }));
        // Meşgul sayfa boruyu geç okur; pencere onu beklemesin
        std::thread::Builder::new().name("kutuya".into()).stack_size(128 << 10).spawn(move || while let Ok(b) = queue.recv() { if w.write_all(&b).is_err() { return } }).ok()?;
        let mut g = Gate { ctx: ctx.clone(), tab: tab.into(), id, seat: seat.clone(), to: to.clone(), back, out, asks: Arc::default(), wires: Arc::default(), view: View::default(), logs: 0 };
        let k = kid.clone();
        std::thread::Builder::new().name("kutudan".into()).stack_size(4 << 20).spawn(move || {
            let mut b = vec![];
            if skip(&mut r).is_some() { 
                let mut r = BufReader::with_capacity(CHUNK, r);
                while read(&mut r, &mut b).is_some() {
                    if if b[0] == PATCH { g.patch(&b, &mut r) } else { g.heed(&b) }.is_some() { continue }
                    if g.url().is_some() { crate::store::log(&format!("kutu: anlaşılmayan ileti {}/{}, {} bayt", b[0], b.get(1).copied().unwrap_or(0), b.len())) }
                    hold(&k).stop();
                    break
                }
            }
            // Süreç bitti ya da anlaşılmaz bir şey söyledi
            hold(&g.asks).drain().for_each(|a| a.1.abort());
            #[cfg(windows)]
            // 0 ve 1: süreç işini bitirdi ya da sekme kapatıldı. Ötekiler çökmedir (bellek, yığın, geçersiz erişim)
            if let Some(c) = hold(&k).code().filter(|c| *c > 1) { crate::store::log(&format!("kutu: süreç {c:#x} ile kapandı")) }
            hold(&k).end();
            let _ = g.back.send(Cmd::Kutu(News::Lost(g.id)));
        }).ok()?;
        Some(Kutu { id, ready: false, site: None, to, seat, kid })
    }
    /// Kutu bu adresin sitesine mi ayrılmış? Bir süreçte yalnızca tek sitenin sayfaları açılır
    pub fn holds(&self, u: &Url) -> bool { self.site.as_ref() == Some(&site(u)) }
    /// Sürecin numarası; bellek listesinde sekmesi böyle bulunur
    pub fn pid(&self) -> u32 { hold(&self.kid).id() }
    pub fn send(&self, c: &Cmd) {
        if matches!(c, Cmd::Click { .. } | Cmd::Key(_) | Cmd::Text(_) | Cmd::Choose(..) | Cmd::Files(..)) || matches!(c, Cmd::Press(p) if p.down) || matches!(c, Cmd::Mouse(m) if m.kind != Act::Move) { hold(&self.seat).touch = Instant::now() }
        match c {
            Cmd::Guests(l) => hold(&self.seat).guests = l.iter().map(|g| g.id.clone()).collect(),
            Cmd::Visit(g, ..) => { let mut s = hold(&self.seat); if !s.guests.contains(&g.id) { s.guests.push(g.id.clone()) } }
            _ => {}
        }
        let _ = self.to.send(frame(CMD, |o| c.put(o)));
    }
    /// Sayfayı kutuya verir
    pub fn take(&mut self, mut r: Resp, swap: bool, refresh: u32, perch: Option<Perch>, part: Option<Arc<str>>) {
        self.site = Some(site(&r.url));
        { let mut s = hold(&self.seat); (s.url, s.part) = (Some(r.url.clone()), part); }
        if perch.is_some() { self.send(&Cmd::Perch(perch)) }
        r.head.retain(|k, _| !k.starts_with("set-cookie"));
        self.send(&Cmd::Take(r, swap, refresh));
    }
}

/// İşarete kadar olanı atlar
fn skip(r: &mut impl Read) -> Option<()> {
    let (mut last, mut b) = ([0u8; MARK.len()], [0u8]);
    for _ in 0..1 << 16 {
        r.read_exact(&mut b).ok()?;
        last.rotate_left(1);
        last[MARK.len() - 1] = b[0];
        if last == *MARK { return Some(()) }
    }
    None
}

/// Son görüntünün pencerede kalan parçaları: kutu yalnızca değişeni gönderir
#[derive(Default)]
struct View { list: Arc<List>, links: Arc<HashMap<Id, String>>, faces: Vec<Arc<crate::text::Web>>, shots: Shots, /** çizim alanlarının bir önceki hâlleri: yeni kare onların üstüne yazılır */ spares: Shots, guests: Guests, films: HashMap<u32, crate::film::Mirror>, /** kutuya bildirilen YDKOS seçimi, dosyası verildi mi */ wish: (u32, bool) }

struct Gate {
    ctx: Arc<Ctx>,
    tab: String,
    id: u64,
    seat: Arc<Mutex<Seat>>,
    to: Sender<Vec<u8>>,
    back: Sender<Cmd>,
    out: Box<dyn Fn(Ev) + Send>,
    asks: Arc<Mutex<HashMap<u32, AbortHandle>>>,
    /// Kutudaki sayfanın canlı bağlantıları
    wires: Arc<Mutex<HashMap<u32, tokio::sync::mpsc::UnboundedSender<Vec<u8>>>>>,
    view: View,
    logs: u32,
}
type Look = (f32, f32, f32, Rgba, Option<Id>);

impl Gate {
    /// None: ileti anlaşılmadı, kutu kapatılır
    fn heed(&mut self, b: &[u8]) -> Option<()> {
        let mut i = In::new(b);
        match u8::get(&mut i)? {
            READY => drop(self.back.send(Cmd::Kutu(News::Ready(self.id, Tel::get(&mut i)?)))),
            EV => self.event(Tel::get(&mut i)?)?,
            ASK => self.ask(Tel::get(&mut i)?, Tel::get(&mut i)?, Tel::get(&mut i)?)?,
            DROP => if let Some(h) = hold(&self.asks).remove(&u32::get(&mut i)?) { h.abort(); hold(&self.wires).retain(|_, w| !w.is_closed()) },
            PUSH => {
                let (id, d): (u32, Vec<u8>) = Tel::get(&mut i)?;
                if !matches!(d.first(), Some(1 | 2 | 8)) || d[0] == 8 && d.len() > 126 { return None }
                if let Some(w) = hold(&self.wires).get(&id) { let _ = w.send(d); }
            }
            COOKIE => { let n = u32::get(&mut i)?; let t = self.ctx.net.cookie(&self.url()?, &self.within()); self.tell(n, vec![t]) }
            BAKE => { let t = String::get(&mut i)?; self.ctx.net.set_cookie(&self.url()?, &t, &self.within()) }
            SEED => {
                let (n, session) = Tel::get(&mut i)?;
                let l = self.ctx.seed(&(self.tab.clone(), self.within().part), session, &self.url()?);
                self.tell(n, l.into_iter().flat_map(|(k, v)| [k, v]).collect());
            }
            KEEP => { let (session, k, v): (bool, String, Option<String>) = Tel::get(&mut i)?; self.ctx.keep(&(self.tab.clone(), self.within().part), session, &self.url()?, k, v) }
            FILE => { let n = u32::get(&mut i)?; self.view.guests.file(n, i.rest().to_vec()) }
            FACE => {
                let (n, (file, at), weight, fake, (more, axes)) = Tel::get(&mut i)?;
                self.view.guests.face(&self.ctx.fonts, n, Def { file, at, weight, fake, more, axes });
            }
            SCENE => self.scene(i)?,
            FILM => {
                let (n, l): (u32, ((u32, u32, u32), (u32, u32))) = Tel::get(&mut i)?;
                let y = crate::film::Yuv::unpack(i.rest())?;
                self.url()?;
                let say = self.film(n)?.frame(y, [l.0.0, l.0.1, l.0.2, l.1.0, l.1.1]);
                if let Some(t) = say { (self.out)(Ev::Say(t.into())) }
                self.wish();
                (self.out)(Ev::Film(format!("{}{n}", crate::paint::FILM).into()));
            }
            HEAR => {
                let n = u32::get(&mut i)?;
                self.url()?;
                let d: Vec<i16> = i.rest().as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
                self.film(n)?.sound(&d);
            }
            LOG => { let t = String::get(&mut i)?; self.logs += 1; if self.logs <= 5 { crate::store::log(&format!("kutu: {}", t.chars().take(1000).collect::<String>())) } }
            _ => return None,
        }
        Some(())
    }
    /// YDKOS seçimi değiştiyse kutuya bildirir
    fn wish(&mut self) {
        let (fps, had) = (crate::film::WISH.fps.load(Relaxed), self.view.wish.1);
        let net = crate::model::get().filter(|_| fps > 0 && !had);
        if fps == self.view.wish.0 && net.is_none() { return }
        self.view.wish = (fps, had || net.is_some());
        let _ = self.to.send(frame(WISH, |o| { fps.put(o); if let Some(d) = net { o.extend_from_slice(d) } }));
    }
    /// Bu öğenin penceredeki oynatıcısı; sayısı sayfadakiyle aynıdır (page.rs, `film`)
    fn film(&mut self, n: u32) -> Option<&mut crate::film::Mirror> {
        let l = &mut self.view.films;
        if l.len() >= 64 && !l.contains_key(&n) { l.clear() }
        Some(l.entry(n).or_insert_with(crate::film::Mirror::new))
    }
    /// `head`: anahtar, satırlar; pikseller ardından gelir
    fn patch(&mut self, head: &[u8], r: &mut impl Read) -> Option<()> {
        let mut i = In::new(head.get(1..)?);
        let (key, lines): ((Arc<str>, u32, u32), Vec<(u32, u32, u32)>) = Tel::get(&mut i)?;
        self.url()?;
        // Yama yalnızca pencerenin elindeki çizim alanına yapılır
        let old = self.view.shots.get(&key).filter(|_| key.0.starts_with("tuval:"))?.clone();
        let spare = self.view.spares.remove(&key);
        let s = Shot::patch(&old, crate::shot::back(spare), &lines, |p| r.read_exact(p).ok())?;
        self.view.shots.insert(key.clone(), Arc::new(s));
        self.view.spares.insert(key, old);
        Some(())
    }
    fn url(&self) -> Option<Url> { hold(&self.seat).url.clone() }
    fn within(&self) -> Within { Within { frame: false, part: hold(&self.seat).part.clone() } }
    fn tell(&self, n: u32, l: Vec<String>) { let _ = self.to.send(frame(TOLD, |o| { n.put(o); l.put(o) })); }

    fn event(&mut self, e: Ev) -> Option<()> {
        let url = self.url()?;
        // Kullanıcı az önce sayfaya dokunduysa izin verilenler
        let touched = hold(&self.seat).touch.elapsed() < Duration::from_secs(30);
        let web = |u: &Url| matches!(u.scheme(), "http" | "https");
        let e = match e {
            Ev::Commit { swap, .. } => { self.view = View { wish: self.view.wish, ..Default::default() }; Ev::Commit { url, own: false, swap } }
            Ev::Moved(u, new) => { if u.origin() != url.origin() { return None } hold(&self.seat).url = Some(u.clone()); Ev::Moved(u, new) }
            Ev::Open(r, new) => { if !web(&r.url) || new && !touched { return Some(()) } Ev::Open(Req { kind: Kind::Page, from: Some(url), extra: parts(&r), within: Within::default(), ..r }, new) }
            Ev::Load(r, swap, n) => { if web(&r.url) { let _ = self.back.send(Cmd::Kutu(News::Load(self.id, Req { kind: Kind::Page, from: Some(url), extra: parts(&r), within: Within::default(), ..r }, swap, n))); } return Some(()) }
            Ev::Nest(n, x) => {
                let x = match x {
                    Nest::Open { req, html, lone, name, sandbox, size } => {
                        if req.as_ref().is_some_and(|r| !web(&r.url)) || !(size.0.is_finite() && size.1.is_finite()) { return Some(()) }
                        Nest::Open { req: req.map(|r| Req { kind: Kind::Page, from: Some(url), extra: parts(&r), within: Within::default(), ..r }), html, lone, name, sandbox, size: (size.0.clamp(1.0, 2e4), size.1.clamp(1.0, 2e4)) }
                    }
                    Nest::Size(w, h) if !(w.is_finite() && h.is_finite()) => return Some(()),
                    x => x,
                };
                Ev::Nest(n, x)
            }
            Ev::Up(Up::Aim(r, name)) => { if !web(&r.url) || !touched { return Some(()) } Ev::Up(Up::Aim(Req { kind: Kind::Page, from: Some(url), extra: parts(&r), within: Within::default(), ..r }, name)) }
            Ev::Up(Up::Go(r, top)) => { if !web(&r.url) || !touched { return Some(()) } Ev::Up(Up::Go(Req { kind: Kind::Page, from: Some(url), extra: parts(&r), within: Within::default(), ..r }, top)) }
            Ev::Pic(k, p) => {
                // Çizim alanı yarı boyda da gelebilir
                let small = (k.1.div_ceil(2) as usize, k.2.div_ceil(2) as usize);
                let half = k.0.starts_with("tuval:") && p.len() != k.1 as usize * k.2 as usize && p.len() == small.0 * small.1;
                if !half && p.len() != k.1 as usize * k.2 as usize { return None }
                let s = Shot::new(p, if half { small.0 } else { k.1 as usize }).half(half);
                self.view.shots.insert(k, Arc::new(s)); return Some(()) }
            Ev::Bare => { self.view.shots.clear(); self.view.spares.clear(); (self.view.list, self.view.links, self.view.faces) = Default::default(); return Some(()) }
            Ev::Icon(p) => { if !p.is_empty() && p.len() != (page::ICON * page::ICON) as usize { return None } Ev::Icon(p) }
            Ev::Copy(_) | Ev::Keep { .. } | Ev::Pick { .. } if !touched => return Some(()),
            // Eklentinin adına yalnızca onun bulunduğu sayfa konuşur; adresi de buradan yazılır
            Ev::Ext(id, _, t) => { if !hold(&self.seat).guests.contains(&id) { return Some(()) } Ev::Ext(id, url.into(), t) }
            Ev::Error(_, t) => Ev::Error(url, t),
            // Bunlar kutudan gelmez
            Ev::Own(..) | Ev::File { .. } | Ev::Film(_) | Ev::Scene(_) | Ev::Pid(_) | Ev::Patch { .. } => return Some(()),
            e => e,
        };
        (self.out)(e);
        Some(())
    }

    fn ask(&mut self, id: u32, live: bool, mut r: Req) -> Option<()> {
        let url = self.url()?;
        if r.kind == Kind::Page { return None }
        let script = r.kind == Kind::Fetch;
        let cross = r.url.origin() != url.origin();
        (r.from, r.within) = (Some(url), self.within());
        if !script { (r.body, r.extra) = (None, None) }
        if live { let to = self.to.clone(); r.extra.get_or_insert_default().live = Some(Live(Arc::new(move |f| drop(to.send(frame(FLOW, |o| { id.put(o); f.put(o) })))))); }
        if matches!(r.url.scheme(), "ws" | "wss") {
            if !script || !live { return None }
            let p = net::Pipe::new();
            hold(&self.wires).insert(id, p.to.clone());
            r.extra.get_or_insert_default().pipe = Some(p);
        }
        let (net, to, asks, wires) = (self.ctx.net.clone(), self.to.clone(), self.asks.clone(), self.wires.clone());
        let h = self.ctx.rt.spawn(async move {
            let (kind, mut a) = (r.kind, if script { net.fetch(r).await } else { net.get(r).await });
            if let Ok(r) = &mut a { r.head.retain(|k, _| !k.starts_with("set-cookie")) }
            if cross && a.as_ref().is_ok_and(|r| secret(kind, r)) { a = Err("Yanıt istenen türde değil.".into()) }
            hold(&asks).remove(&id);
            hold(&wires).remove(&id);
            let _ = to.send(frame(DONE, |o| { id.put(o); a.put(o) }));
        });
        let mut l = hold(&self.asks);
        // Yanıt, kaydından önce gelmiş olabilir
        if !h.is_finished() { l.insert(id, h.abort_handle()); }
        Some(())
    }

    fn scene(&mut self, mut i: In) -> Option<()> {
        self.url()?;
        if let Some(mut l) = Option::<List>::get(&mut i)? {
            if !sound(&l) { return None }
            for t in l.items.iter_mut().chain(&mut l.fixed) { if let It::Text { face, .. } | It::Glow { face, .. } = t { *face = self.view.guests.local(*face) } }
            (self.view.list, self.view.faces) = (Arc::new(l), self.view.guests.held());
        }
        if let Some(l) = Tel::get(&mut i)? { self.view.links = Arc::new(l) }
        let (h, w, k, back, focus): Look = Tel::get(&mut i)?;
        let (live, risky, raw) = Tel::get(&mut i)?;
        if !(w.is_finite() && k.is_finite() && k > 0.0) { return None }
        let h = if h.is_finite() { h } else { 0.0 };
        // Listede olmayan resimler artık kullanılmıyor
        let keys: Vec<(Arc<str>, u32, u32)> = Tel::get(&mut i)?;
        self.view.shots = keys.into_iter().filter_map(|k| self.view.shots.remove(&k).map(|p| (k, p))).collect();
        self.view.spares.retain(|k, _| self.view.shots.contains_key(k));
        // Videonun karesi listeden sonra gelir: yeri şimdiden ayrılır
        let list = self.view.list.clone();
        let films = list.items.iter().chain(&list.fixed).filter_map(|i| if let It::Img(_, k, ..) = i { Some((k.clone(), k.strip_prefix(crate::paint::FILM)?.parse().ok()?)) } else { None }).take(64).collect::<Vec<(Arc<str>, u32)>>();
        let films = films.into_iter().filter_map(|(k, n)| Some((k, self.film(n)?.screen()))).collect();
        let v = &self.view;
        (self.out)(Ev::Scene(Arc::new(Scene { list: v.list.clone(), pics: Pics { films, shots: v.shots.clone(), ..Default::default() }, links: v.links.clone(), h, w, k, back, focus, live, faces: v.faces.clone(), risky, raw })));
        Some(())
    }
}

/// Başka sitenin resim, betik ya da biçim diye istenen ama öyle olmayan yanıtı (sayfa, JSON) kutuya hiç girmez:
/// ele geçirilmiş bir sayfa, kullanıcının oturum açtığı sitelerin yazılarını böyle okuyabilirdi
fn secret(k: Kind, r: &Resp) -> bool {
    let m = r.mime();
    match k {
        Kind::Fetch | Kind::Page => false,
        Kind::Image => (m.contains("html") || m.contains("json") || m.starts_with("text/") || m == "application/xml") && !crate::paint::is_svg(&r.body) && image::guess_format(&r.body).is_err(),
        Kind::Style | Kind::Script => m.contains("html") || m.contains("json") || m == "text/xml" || m == "application/xml" || m == "text/csv",
    }
}

/// Listedeki sıra numaraları ve ölçüler penceredeki çizimi şaşırtamaz
fn sound(l: &List) -> bool {
    let num = |v: f32| v.is_finite() && v.abs() < 1e8;
    let rect = |r: &R| num(r.x) && num(r.y) && num(r.w) && num(r.h);
    let edge = |a: &[f32; 4]| a.iter().all(|v| num(*v));
    let stick = |s: &crate::paint::Stick| s.area.is_none_or(|a| a < l.areas.len()) && [Some(s.y), Some(s.h), s.top, s.bottom, Some(s.up), Some(s.down)].into_iter().flatten().all(|v| num(v)) && s.up >= 0.0 && s.down >= 0.0;
    let area = |a: &crate::paint::Area| rect(&a.r) && rect(&a.vis) && [a.at.0, a.at.1, a.max.0, a.max.1].into_iter().all(num);
    l.sticks.iter().all(stick) && l.areas.iter().all(|a| area(a)) && l.hits.iter().all(|h| rect(&h.0) && h.3.is_none_or(|s| s < l.sticks.len()))
        && l.items.iter().chain(&l.fixed).all(|i| match i {
            It::Rect(r, _, q) | It::Clip(r, q) => rect(r) && edge(q),
            It::Grad(r, g, q) => rect(r) && edge(q) && num(g.angle) && (1..=4000).contains(&g.stops.len()) && g.tile.is_none_or(|t| edge(&t.0) && t.0[2] > 0.0 && t.0[3] > 0.0),
            It::Border(r, a, _, q) | It::Dash(r, a, _, _, q) => rect(r) && edge(a) && edge(q),
            It::Shadow(r, q, s) => rect(r) && edge(q) && num(s.x) && num(s.y) && num(s.spread) && (0.0..=1e4).contains(&s.blur),
            It::Img(r, _, v, q, o) => rect(r) && rect(v) && edge(q) && num(*o),
            It::Text { x, base, w, size, spacing, .. } => num(*x) && num(*base) && num(*w) && (0.0..1e5).contains(size) && num(*spacing),
            It::Glow { x, base, size, spacing, blur, .. } => num(*x) && num(*base) && (0.0..1e5).contains(size) && num(*spacing) && (0.0..=1e4).contains(blur),
            It::Roll(a) => area(a),
            It::Stick(s) => stick(s),
            It::Warp(r, m, p) => rect(r) && edge(m) && num(p.0) && num(p.1),
            It::Group(r, g) => rect(r) && rect(&g.at) && g.path.len() <= 500 && g.path.iter().all(|p| num(p.0) && num(p.1)) && g.drops.len() <= 4 && g.drops.iter().all(|s| num(s.x) && num(s.y) && (0.0..=1e3).contains(&s.blur)),
            It::Frost(r, q, b) => rect(r) && edge(q) && (0.0..=1e3).contains(b),
            It::Unclip | It::Unstick | It::Unwarp | It::Masked | It::Ungroup => true,
        })
}

// ---- kutunun içi ----

/// Sayfa sonsuz büyütme ya da milyarlarca nokta kaydırma isteyebilir. Böyle ölçüler pencereye çizilebilir hâle getirilip
/// gönderilir; yoksa pencere listeyi geri çevirir ve sekme kapanır
fn tame(l: &mut List) {
    fn num(v: &mut f32) { *v = if v.is_nan() { 0.0 } else { v.clamp(-9e7, 9e7) } }
    fn rect(r: &mut R) { [&mut r.x, &mut r.y, &mut r.w, &mut r.h].into_iter().for_each(num) }
    fn edge(a: &mut [f32; 4]) { a.iter_mut().for_each(num) }
    fn upto(v: &mut f32, most: f32) { *v = if v.is_nan() { 0.0 } else { v.clamp(0.0, most) } }
    fn stick(s: &mut crate::paint::Stick, areas: usize) {
        [Some(&mut s.y), Some(&mut s.h), s.top.as_mut(), s.bottom.as_mut()].into_iter().flatten().for_each(num);
        upto(&mut s.up, 9e7);
        upto(&mut s.down, 9e7);
        s.area = s.area.filter(|a| *a < areas);
    }
    fn area(a: &mut Arc<crate::paint::Area>) {
        let a = Arc::make_mut(a);
        rect(&mut a.r);
        rect(&mut a.vis);
        [&mut a.at.0, &mut a.at.1, &mut a.max.0, &mut a.max.1].into_iter().for_each(num);
    }
    let (areas, sticks) = (l.areas.len(), l.sticks.len());
    l.sticks.iter_mut().for_each(|s| stick(s, areas));
    l.areas.iter_mut().for_each(area);
    for h in &mut l.hits { rect(&mut h.0); h.3 = h.3.filter(|s| *s < sticks) }
    for i in l.items.iter_mut().chain(&mut l.fixed) {
        match i {
            It::Rect(r, _, q) | It::Clip(r, q) => { rect(r); edge(q) }
            It::Grad(r, g, q) => {
                rect(r);
                edge(q);
                let g = Arc::make_mut(g);
                num(&mut g.angle);
                g.stops.truncate(4000);
                if let Some(t) = &mut g.tile { edge(&mut t.0) }
                if g.stops.is_empty() || g.tile.is_some_and(|t| t.0[2] <= 0.0 || t.0[3] <= 0.0) { *i = It::Rect(R::new(0.0, 0.0, 0.0, 0.0), Rgba(0, 0, 0, 0), [0.0; 4]) }
            }
            It::Border(r, a, _, q) | It::Dash(r, a, _, _, q) => { rect(r); edge(a); edge(q) }
            It::Shadow(r, q, s) => { rect(r); edge(q); let s = Arc::make_mut(s); [&mut s.x, &mut s.y, &mut s.spread].into_iter().for_each(num); upto(&mut s.blur, 1e4) }
            It::Img(r, _, v, q, o) => { rect(r); rect(v); edge(q); num(o) }
            It::Text { x, base, w, size, spacing, .. } => { [x, base, w, spacing].into_iter().for_each(num); upto(size, 9e4) }
            It::Glow { x, base, size, spacing, blur, .. } => { [x, base, spacing].into_iter().for_each(num); upto(size, 9e4); upto(blur, 1e4) }
            It::Roll(a) => area(a),
            It::Stick(s) => stick(s, areas),
            It::Warp(r, m, p) => { rect(r); edge(m); num(&mut p.0); num(&mut p.1) }
            It::Group(r, g) => {
                rect(r);
                let g = Arc::make_mut(g);
                rect(&mut g.at);
                g.path.truncate(500);
                for p in &mut g.path { num(&mut p.0); num(&mut p.1) }
                g.drops.truncate(4);
                for s in &mut g.drops { num(&mut s.x); num(&mut s.y); upto(&mut s.blur, 1e3) }
            }
            It::Frost(r, q, b) => { rect(r); edge(q); upto(b, 1e3) }
            It::Unclip | It::Unstick | It::Unwarp | It::Masked | It::Ungroup => {}
        }
    }
}

enum Wait { Net(oneshot::Sender<Result<Resp, String>>, Option<Live>), Text(Sender<Vec<String>>) }
/// Kutudan pencereye giden yol: ağ, çerezler ve saklanan bilgiler pencerededir
pub struct Link { to: Mutex<std::fs::File>, wait: Mutex<HashMap<u32, Wait>>, last: AtomicU32 }
/// Beklemekten vazgeçilen istek pencerede de durdurulur
struct Pending<'a>(&'a Link, u32);
impl Drop for Pending<'_> {
    fn drop(&mut self) { if hold(&self.0.wait).remove(&self.1).is_some() { self.0.send(frame(DROP, |o| self.1.put(o))) } }
}
impl Link {
    fn send(&self, b: Vec<u8>) {
        // Pencere kapandıysa yapılacak iş kalmamıştır
        if hold(&self.to).write_all(&b).is_err() { kutu::quit(0) }
    }
    fn patch(&self, key: &(Arc<str>, u32, u32), lines: &Vec<(u32, u32, u32)>, from: &resvg::tiny_skia::Pixmap) {
        let (w, d) = (from.width() as usize * 4, from.data());
        let mut to = hold(&self.to);
        let mut o = BufWriter::with_capacity(CHUNK, &mut *to);
        let mut ok = o.write_all(&frame(PATCH, |o| { key.put(o); lines.put(o) })).is_ok();
        for &(y, a, b) in lines { ok = ok && o.write_all(&d[y as usize * w..][a as usize * 4..b as usize * 4]).is_ok() }
        if !ok || o.flush().is_err() { kutu::quit(0) }
    }
    pub async fn get(&self, mut r: Req) -> Result<Resp, String> {
        let live = r.extra.as_mut().and_then(|e| e.live.take());
        let (id, (tx, rx), on) = (self.last.fetch_add(1, Relaxed), oneshot::channel(), live.is_some());
        hold(&self.wait).insert(id, Wait::Net(tx, live));
        let _p = Pending(self, id);
        self.send(frame(ASK, |o| { id.put(o); on.put(o); r.put(o) }));
        if let Some(mut said) = r.extra.as_ref().and_then(|e| e.pipe.as_ref()?.take()) {
            // Sayfanın iletileri istekten sonra da gider
            return net::either(async { rx.await.unwrap_or_else(|_| Err("Bağlantı kurulamadı.".into())) }, async {
                while let Some(d) = said.recv().await { self.send(frame(PUSH, |o| (id, d).put(o))) }
                std::future::pending().await
            }).await;
        }
        rx.await.unwrap_or_else(|_| Err("Bağlantı kurulamadı.".into()))
    }
    fn text(&self, kind: u8, f: impl FnOnce(&mut Vec<u8>)) -> Vec<String> {
        let (id, (tx, rx)) = (self.last.fetch_add(1, Relaxed), channel());
        hold(&self.wait).insert(id, Wait::Text(tx));
        self.send(frame(kind, |o| { id.put(o); f(o) }));
        rx.recv().unwrap_or_default()
    }
    pub fn cookie(&self) -> String { self.text(COOKIE, |_| ()).pop().unwrap_or_default() }
    pub fn set_cookie(&self, t: &str) { self.send(frame(BAKE, |o| t.to_string().put(o))) }
    pub fn seed(&self, session: bool) -> Vec<(String, String)> {
        let mut l = self.text(SEED, |o| session.put(o)).into_iter();
        std::iter::from_fn(|| Some((l.next()?, l.next()?))).collect()
    }
    pub fn keep(&self, session: bool, k: String, v: Option<String>) { self.send(frame(KEEP, |o| (session, k, v).put(o))) }
    /// Pencereden gelen; None: anlaşılmadı
    fn heed(&self, b: &[u8], page: &page::Worker) -> Option<()> {
        let mut i = In::new(b);
        match u8::get(&mut i)? {
            WISH => {
                crate::film::WISH.fps.store(u32::get(&mut i)?, Relaxed);
                let d = i.rest();
                if !d.is_empty() { crate::model::set(d.to_vec()) }
            }
            CMD => page.send(Tel::get(&mut i)?).ok()?,
            FLOW => { let id = u32::get(&mut i)?; let l = match hold(&self.wait).get(&id) { Some(Wait::Net(_, Some(l))) => l.clone(), _ => return Some(()) }; (l.0)(Flow::get(&mut i)?) }
            DONE => { let w = hold(&self.wait).remove(&u32::get(&mut i)?); if let Some(Wait::Net(tx, _)) = w { let _ = tx.send(Tel::get(&mut i)?); } }
            TOLD => { let w = hold(&self.wait).remove(&u32::get(&mut i)?); if let Some(Wait::Text(tx)) = w { let _ = tx.send(Tel::get(&mut i)?); } }
            _ => return None,
        }
        Some(())
    }
}

/// Sayfanın olaylarını pencereye yazar; görüntünün yalnızca değişen parçaları gider
struct Export { link: Arc<Link>, fonts: Arc<Fonts>, list: Option<Arc<List>>, links: Option<Arc<HashMap<Id, String>>>, faces: HashMap<u16, Arc<Face>>, files: Vec<Arc<Vec<u8>>> }
impl Export {
    fn send(&mut self, e: Ev) {
        match e {
            Ev::Scene(s) => self.scene(&s),
            Ev::Patch { key, lines, from } => self.link.patch(&key, &lines, &from),
            e => {
                if matches!(e, Ev::Commit { .. }) { (self.list, self.links) = (None, None); self.faces.clear(); self.files.clear() }
                if matches!(e, Ev::Bare) { (self.list, self.links) = (None, None) }
                self.link.send(frame(EV, |o| e.put(o)))
            }
        }
    }
    fn scene(&mut self, s: &Scene) {
        let list = self.list.as_ref().is_none_or(|l| !Arc::ptr_eq(l, &s.list)).then_some(&s.list);
        let mild = list.filter(|l| !sound(l)).map(|l| { let mut l = List::clone(l); tame(&mut l); Arc::new(l) });
        let list = mild.as_ref().or(list);
        let links = self.links.as_ref().is_none_or(|l| !Arc::ptr_eq(l, &s.links)).then_some(&s.links);
        if let Some(l) = list {
            let mut last = None;
            for t in l.items.iter().chain(&l.fixed) { if let It::Text { face, .. } | It::Glow { face, .. } = t { if last.replace(*face) != Some(*face) { self.face(*face, 0) } } }
        }
        self.link.send(frame(SCENE, |o| {
            list.is_some().put(o);
            if let Some(l) = list { l.put(o) }
            links.is_some().put(o);
            if let Some(l) = links { l.put(o) }
            let look: Look = (s.h, s.w, s.k, s.back, s.focus);
            look.put(o);
            (s.live, s.risky, s.raw).put(o);
            s.pics.shots.keys().cloned().collect::<Vec<_>>().put(o);
        }));
        if list.is_some() { self.list = Some(s.list.clone()) }
        if links.is_some() { self.links = Some(s.links.clone()) }
    }
    /// Pencerenin henüz bilmediği yüzü tanıtır
    fn face(&mut self, i: u16, deep: u8) {
        let Some(f) = self.fonts.peek(i).filter(|_| deep < 8) else { return };
        if self.faces.get(&i).is_some_and(|o| Arc::ptr_eq(o, &f)) { return }
        self.faces.insert(i, f.clone());
        let Some(d) = self.fonts.define(&f, &mut |b| self.files.iter().position(|x| Arc::ptr_eq(x, b)).unwrap_or_else(|| {
            self.files.push(b.clone());
            let n = self.files.len() - 1;
            self.link.send(frame(FILE, |o| { (n as u32).put(o); u8::put_all(b, o) }));
            n
        }) as u32) else { return };
        for m in &d.more { self.face(*m, deep + 1) }
        self.link.send(frame(FACE, |o| (i, (d.file, d.at), d.weight, d.fake, (d.more, d.axes)).put(o)));
    }
}

/// `kizil-motor --kutu`: önce hazırlanır, sonra kendini kapatır, sayfayı ancak ondan sonra okur
pub fn serve() -> ! {
    kutu::tidy();
    kutu::thrift();
    let Some((mut rx, mut tx)) = kutu::pipes() else { kutu::quit(2) };
    if tx.write_all(MARK).is_err() { kutu::quit(0) }
    let mut b = vec![];
    let hello = read(&mut rx, &mut b).and_then(|()| { let mut i = In::new(&b); (u8::get(&mut i)? == HELLO).then_some(())?; <(String, Table, Vec<String>)>::get(&mut i) });
    let link = Arc::new(Link { to: Mutex::new(tx), wait: Mutex::default(), last: AtomicU32::new(1) });
    let fail = |why: String| -> ! { link.send(frame(READY, |o| Err::<(), _>(why).put(o))); kutu::quit(3) };
    let Some((version, table, own)) = hello else { kutu::quit(2) };
    // Program açıkken güncellendiyse eski pencere yeni sürümün diliyle konuşamaz
    if version != crate::VERSION { fail(format!("sürüm {}", crate::VERSION)) }
    let l = link.clone();
    std::panic::set_hook(Box::new(move |i| { if crate::noisy() { eprintln!("{i}") } l.send(frame(LOG, |o| i.to_string().put(o))) }));
    let l = link.clone();
    let _ = crate::film::FAR.set(Box::new(move |n, c| l.send(match c {
        crate::film::Cast::Frame(y, m) => frame(FILM, |o| { (n, ((m[0], m[1], m[2]), (m[3], m[4]))).put(o); y.pack(o) }),
        crate::film::Cast::Sound(d) => frame(HEAR, |o| { n.put(o); o.extend(d.iter().flat_map(|v| v.to_le_bytes())) }),
    })));
    let fonts = Fonts::from_table(table);
    // Ağ pencerede olduğundan yalnızca saat gerekir
    let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_time().build() { Ok(r) => r, Err(e) => fail(e.to_string()) };
    ates::prepare();
    #[cfg(feature = "cek")]
    page::trial();
    if crate::chatty() > 2 { ates::NOSY.store(true, Relaxed) }
    let ctx = Arc::new(Ctx { net: Net::far(link.clone()), fonts: fonts.clone(), rt: rt.handle().clone(), js: AtomicBool::new(true), shelf: Default::default(), kutu: false });
    let x = Arc::new(Mutex::new(Export { link: link.clone(), fonts, list: None, links: None, faces: HashMap::new(), files: vec![] }));
    let page = page::start(ctx, false, move |e| hold(&x).send(e));
    if let Err(e) = kutu::lock() { fail(e) }
    let l = kutu::leaks(&own.into_iter().map(PathBuf::from).collect::<Vec<_>>());
    if !l.is_empty() { fail(format!("dışarı çıkılabiliyor: {}", l.join(", "))) }
    link.send(frame(READY, |o| Ok::<(), String>(()).put(o)));
    while read(&mut rx, &mut b).is_some() && link.heed(&b, &page).is_some() {}
    kutu::quit(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::tests::{play_in, serve};

    /// Sınama programı kutu olarak böyle açılır (`command`)
    /// Kutudaki sayfa, sayfa isteğine kendi başlığını ya da yöntemini ekleyemez; yalnızca dosyalı formun türü geçer
    #[test]
    fn form_parts() {
        let r = |t: &str, body: Option<Vec<u8>>| Req { body, extra: Some(Box::new(net::Extra { method: "DELETE".into(), heads: vec![("Cookie".into(), "a=b".into())], ctype: t.into(), ..Default::default() })), ..Req::new(Url::parse("https://a.test/").unwrap(), Kind::Page, None) };
        let e = parts(&r("multipart/form-data; boundary=----Kizil0a", Some(vec![1]))).unwrap();
        assert!(e.method == "POST" && e.heads.is_empty() && e.ctype.ends_with("Kizil0a"));
        for t in ["application/json", "multipart/form-data; boundary=a\r\nX: y", "multipart/form-data; boundary=a b"] { assert!(parts(&r(t, Some(vec![1]))).is_none(), "{t}") }
        assert!(parts(&r("multipart/form-data; boundary=a", None)).is_none());
    }
    #[test]
    #[ignore]
    fn inside() {
        if std::env::var_os("KUTU").is_none() { return }
        match std::env::var("KUTU_SINA").as_deref() {
            Ok("ölür") => kutu::quit(9),
            Ok("kapanmaz") => {
                let (mut rx, mut tx) = kutu::pipes().unwrap();
                read(&mut rx, &mut vec![]).unwrap();
                tx.write_all(MARK).unwrap();
                tx.write_all(&frame(READY, |o| Err::<(), _>("sınama".to_string()).put(o))).unwrap();
                let _ = rx.read_to_end(&mut vec![]);
                kutu::quit(0)
            }
            _ => super::serve(),
        }
    }

    fn ctx() -> Arc<Ctx> { ctx_in(true) }
    fn ctx_in(kutu: bool) -> Arc<Ctx> {
        static RT: std::sync::OnceLock<(tokio::runtime::Runtime, Arc<Fonts>)> = std::sync::OnceLock::new();
        let (rt, f) = RT.get_or_init(|| (tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap(), Fonts::load()));
        Arc::new(Ctx { net: Net::new("system"), fonts: f.clone(), rt: rt.handle().clone(), js: AtomicBool::new(true), shelf: Default::default(), kutu })
    }
    /// Hangi betik motoru çalışıyor
    const WHO: &str = "try { null.x } catch (e) { document.body.append(' motor:' + (/reading 'x'/.test(e.message) ? 'V8' : 'Boa') + ' ') }";

    // Kutunun kapalı olduğu sistemlerde `able` düzelince denenir
    /// Arka plan işçileri: kopyalanan değerler, kapılar, içe aktarma, hata, durdurma. İşçide belge yoktur
    #[test]
    #[cfg_attr(not(any(target_os = "linux", windows)), ignore = "kutu bu sistemde kapalı")]
    fn workers() {
        let (p, _) = serve(move |q| (format!("Content-Type: text/{}\r\n", if q == "/yok" { "html" } else { "javascript" }), match q {
            "/w/a.js" => "importScripts('b.js');onmessage=async e=>{const d=e.data;d.p.postMessage([kat(d.n),d.m.get(1),d.self===d,await d.b.text(),typeof document,location.pathname].join())}",
            "/w/b.js" => "const kat=n=>n*2",
            "/w/m.js" => "import{k}from'./n.js';const j=await(await fetch('b.js')).text();postMessage(k+j.length)",
            "/w/n.js" => "export const k=30",
            "/w/x.js" => "const x=new XMLHttpRequest;x.open('GET','b.js',false);x.send();postMessage('bekledi'+x.responseText.length)",
            _ => "",
        }.into()));
        let h = "<p id=o></p><script>let n=0;const say=t=>{o.textContent+=t+' ';if(++n==8)o.textContent+='bitti'},u=t=>URL.createObjectURL(new Blob([t]));\
            const a=new Worker('/w/a.js'),c=new MessageChannel,d={n:4,m:new Map([[1,'harita']]),b:new Blob(['dosya']),p:c.port2};d.self=d;c.port1.onmessage=e=>say(e.data);a.postMessage(d,[c.port2]);\
            new Worker('/w/m.js',{type:'module'}).onmessage=e=>say('modül'+e.data);new Worker('/w/x.js').onmessage=e=>say(e.data);\
            new Worker(u('throw new TypeError(\"eyvah\")')).onerror=e=>{e.preventDefault();say(e.message.replaceAll(' ','_'))};new Worker('/yok').onerror=e=>say('yok');\
            const s=new Worker(u('postMessage(1);for(;;);'));s.onmessage=()=>{s.terminate();say('durdu')};\
            try{a.postMessage(()=>1)}catch(e){say(e.name)}try{new Worker('https://baska.test/a.js')}catch(e){say(e.name)}</script>";
        let (t, _) = play_in(ctx(), &format!("http://127.0.0.1:{p}/"), &[], h, &[], "bitti", 20);
        for x in ["8,harita,true,dosya,undefined,/w/a.js", "modül46", "bekledi16", "TypeError:_eyvah", "yok", "durdu", "DataCloneError", "SecurityError"] { assert!(t.contains(x), "{x}: {t}") }
    }

    /// Sayfanın aşırı ölçüleri kutuyu kapattırmaz
    #[test]
    #[cfg_attr(not(any(target_os = "linux", windows)), ignore = "kutu bu sistemde kapalı")]
    fn wild_sizes() {
        for css in ["border-radius:calc(infinity * 1px)", "border-radius:3e38px;background:red", "box-shadow:0 0 99999px red", "box-shadow:0 0 1px 1e30px red", "backdrop-filter:blur(5000px)", "filter:drop-shadow(0 0 5000px red)",
            "filter:drop-shadow(0 0 1px red) drop-shadow(0 0 1px red) drop-shadow(0 0 1px red) drop-shadow(0 0 1px red) drop-shadow(0 0 1px red)", "position:absolute;left:-999999999px", "transform:translateX(1e30px) scale(1e30)", "transform:rotate(1deg) scale(1e30)",
            "font-size:200000px", "letter-spacing:1e12px", "text-shadow:0 0 1e6px red", "border:1e12px solid red", "width:1e30px;background:red", "width:calc(infinity * 1px);background:red", "margin-left:-1e20px;background:red", "background:linear-gradient(red,blue) 0 0/0 0", "background:linear-gradient(red,blue) 0 0/1e30px 1px",
            "position:sticky;top:1e30px", "position:sticky;bottom:-1e30px", "opacity:1e9", "overflow:auto;height:1e30px", "outline:1e30px solid red", "zoom:1e20", "perspective:1px;transform:rotateX(89deg) translateZ(1e20px)"] {
            let h = format!("<p>üst</p><div style='height:20px;{css}'>yazı</div><p id=o></p><script>setTimeout(()=>o.textContent='bitti',150)</script>");
            let (t, l) = play_in(ctx(), "http://127.0.0.1:9/", &[], &h, &[], "bitti", 10);
            assert!(t.contains("bitti"), "{css}: {t:?} {l:?}");
        }
    }

    /// İçteki sayfalar: iletiler doğru adresle damgalanır, başka sitenin içindeki sayfa kendi sitesindeki çerezleri göremez,
    /// kısıtlara ve sitenin iznine uyulur, tıklama içeri geçer
    #[test]
    #[cfg_attr(not(any(target_os = "linux", windows)), ignore = "kutu bu sistemde kapalı")]
    fn frames() {
        let (p, log) = serve(|q| {
            let say = "<script>const say=t=>parent.postMessage(t,'*');document.cookie='ic=1';try{localStorage.k='v'}catch{}</script>";
            let h = |x: &str| format!("Content-Type: text/html\r\n{x}");
            match q {
                "/ic" => (h("Set-Cookie: gizli=1; HttpOnly\r\n"), format!("{say}<body style=margin:0 onclick=\"say('tık '+event.clientX)\"><div style=height:900px></div><script>addEventListener('message',e=>say('yankı '+e.data+(e.source===parent)+(e.origin!==location.origin)));say('ic '+document.cookie+innerWidth+name)</script>")),
                "/ayni" => (h(""), format!("{say}<body><script>say('ayni '+document.cookie.split('; ').sort())</script>")),
                "/kum" => (h(""), format!("{say}<body><script>say('kum ['+document.cookie+']')</script>")),
                "/yasak" => (h("X-Frame-Options: DENY\r\n"), format!("{say}<script>say('yasak')</script>")),
                "/ata" => (h("Content-Security-Policy: frame-ancestors https://baska.test\r\n"), format!("{say}<script>say('ata')</script>")),
                "/cerez" => (h(""), String::new()),
                _ => (h(""), String::new()),
            }
        });
        let (c, at, far) = (ctx(), format!("http://127.0.0.1:{p}/"), format!("http://localhost:{p}"));
        let f = |x: &str| format!("<iframe width=200 height=60 {x}></iframe>");
        let html = format!("<title>a</title><body style=margin:0><b style='position:absolute;left:40px;top:20px'>tıkla</b><iframe id=ic name=ad style='position:absolute;left:0;top:0;border:0' width=200 height=60 src={far}/ic></iframe><p id=o style=margin-top:80px></p>
            <script>document.cookie='ana=1';let n=0;addEventListener('message',e=>{{o.textContent+=(e.origin===location.origin?'':e.origin==='{far}'?'uzak:':e.origin+':')+e.data+'; ';if(e.source===ic.contentWindow&&!n++){{ic.contentWindow.postMessage('gitmez','https://baska.test');ic.contentWindow.postMessage('gider','{far}')}}}})</script>{}{}{}{}{}{}{}",
            f("src=/ayni"), f("sandbox src=/kum"), f("sandbox=allow-scripts src=/kum"), f("src=/yasak"), f("src=/ata"), f("srcdoc=\"<script>parent.postMessage('yazılı '+document.cookie,'*')</script>\""), f("src='data:text/html,<script>parent.postMessage(1+document.cookie,&quot;*&quot;)</script>'"));
        let (t, l) = play_in(c.clone(), &at, &[], &html, &["tıkla"], "tık ", 20);
        for x in ["uzak:ic ic=1200ad", "uzak:yankı gidertruetrue", "ayni ana=1,ic=1", "null:kum [ic=1]", "yazılı ana=1", "null:1;", "uzak:tık 42"] { assert!(t.contains(x), "{x}: {t} {l:?}") }
        assert!(!t.contains("uzak:ayni") && !t.contains("null:ayni") && !t.contains("gitmez") && !t.contains("yasak") && !t.contains("ata;") && t.matches("kum").count() == 1, "{t}");
        // İçteki sayfanın yazdıkları, aynı adres kendi sekmesinde açılınca görünmez
        let read = "<body><script>document.body.append('['+document.cookie+localStorage.length+'] bitti')</script>";
        let (t, _) = play_in(c, &format!("{far}/"), &[], read, &[], "bitti", 20);
        assert!(t.contains("[0] bitti"), "{t}");
        assert!(log.lock().unwrap().iter().any(|q| q.starts_with("GET /ic ") && !q.contains("Cookie:")), "{log:?}");
    }

    /// Kutudaki sayfanın videosu: kareler ve ses pencereye ulaşır, süreç ayakta kalır (Windows'ta ses kitaplığı kutuda yüklenemez)
    #[test]
    #[cfg_attr(not(any(target_os = "linux", windows)), ignore = "kutu bu sistemde kapalı")]
    fn boxed_video() {
        let (tx, rx) = channel();
        let p = page::start(ctx(), false, move |e| drop(tx.send(e)));
        p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
        let u = Url::parse("http://127.0.0.1:9/").unwrap();
        let h = format!("<video id=v muted autoplay width=320 height=240></video><p id=o></p><script>v.src=URL.createObjectURL(new Blob([new Uint8Array({:?})],{{type:'video/mp4'}}));v.onended=()=>o.textContent='bitti '+(v.currentTime>1.5)</script>", crate::film::tests::CLIP);
        let head = HashMap::from([("content-type".to_string(), "text/html; charset=utf-8".to_string())]);
        p.send(Cmd::Net(0, page::What::Page(Ok(Resp { url: u.clone(), status: 200, head, body: h.into(), file: None }), u))).unwrap();
        let (end, mut scene, mut n) = (Instant::now() + Duration::from_secs(30), None::<Arc<Scene>>, 0);
        loop {
            assert!(Instant::now() < end, "{n} kare geldi");
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Ev::Scene(s)) => scene = Some(s),
                Ok(Ev::Film(k)) => if let Some(f) = scene.as_ref().and_then(|s| s.pics.films.get(&k)?.shot(320, 240)) { assert_eq!((f.w, f.h, f.px.len()), (320, 240, 76800)); n += f.px.iter().any(|c| *c != f.px[0]) as u32 },
                Ok(Ev::Crash) => panic!("sayfa durdu"),
                _ => {}
            }
            if scene.as_ref().is_some_and(|s| s.list.items.iter().any(|i| matches!(i, It::Text { text, .. } if text.contains("bitti true")))) { break }
        }
        assert!(n > 20, "{n} kare geldi");
    }

    /// Aynı sayfanın içindeki iki sayfa dıştakine uğramadan konuşur: adıyla bulunur, kapı (MessagePort) iki yönde çalışır,
    /// kaynağı başka olanın belgesine bakılamaz, hedefi tutmayan ileti gitmez, dıştaki sayfa hiçbirini görmez
    #[test]
    #[cfg_attr(not(any(target_os = "linux", windows)), ignore = "kutu bu sistemde kapalı")]
    fn siblings() {
        let (p, _) = serve(|q| {
            let t = |x: &str| ("Content-Type: text/html\r\n".into(), format!("<body><script>const say=t=>parent.postMessage(t,'*');{x}</script>"));
            match q {
                "/a" => t("addEventListener('message',e=>{if(e.ports[0]){e.ports[0].onmessage=x=>e.ports[0].postMessage(x.data+1);e.ports[0].postMessage('kapı '+e.data+(e.origin===location.origin))}else{say('a '+e.data);e.source.postMessage('geri '+(e.source===parent.frames['c-1']),'*')}})"),
                "/c" => t("onload=()=>setTimeout(()=>{const a=parent.frames['a-1'],c=new MessageChannel,see=n=>{try{return !!parent.frames[n].document}catch(e){return e.name}};say('belge '+see('a-1')+see('u-1')+see('yok')+(parent.frames['c-1']===window));\
                    c.port1.onmessage=e=>{if(typeof e.data==='number')say('sayı '+e.data);else{say(e.data);c.port1.postMessage(41)}};addEventListener('message',e=>say(e.data+(e.source===a)));\
                    a.postMessage('gitmez','https://baska.test');a.postMessage('selam',location.origin,[c.port2]);a.postMessage('düz','/');parent.frames['u-1'].postMessage('dışarı','*')},600)"),
                _ => t("addEventListener('message',e=>say('u '+e.data+(e.origin!==location.origin)))"),
            }
        });
        let html = format!("<p id=o></p><script>addEventListener('message',e=>o.textContent+=e.data+'; ')</script><iframe name=a-1 src=/a></iframe><iframe name=u-1 src=http://localhost:{p}/u></iframe><iframe name=c-1 src=/c></iframe><script>setTimeout(()=>o.textContent+='bitti',5000)</script>");
        let (t, l) = play_in(ctx(), &format!("http://127.0.0.1:{p}/"), &[], &html, &[], "bitti", 20);
        for x in ["belge trueSecurityErrorSecurityErrortrue;", "kapı selamtrue;", "sayı 42;", "a düz;", "geri truetrue;", "u dışarıtrue;"] { assert!(t.contains(x), "{x}: {t} {l:?}") }
        assert!(!t.contains("gitmez") && !t.contains("; selam") && !t.contains("; düz"), "{t}");
    }

    /// Kutu yokken (Boa) içteki sayfa yine açılır, betiği çalışır, kısıtlara uyulur. Sayfalar arası ileti orada yoktur
    #[test]
    fn frames_plain() {
        let (p, log) = serve(|q| {
            let h = |x: &str| format!("Content-Type: text/html\r\n{x}");
            match q {
                "/ic" => (h(""), "<script>document.cookie='ic=1';fetch('/oldu')</script>".into()),
                "/kum" => (h(""), "<script>fetch('/kumda')</script>".into()),
                "/yasak" => (h("X-Frame-Options: DENY\r\n"), "<script>fetch('/yasakta')</script>".into()),
                _ => (h(""), String::new()),
            }
        });
        let html = format!("<body>üstteki sayfa<script>document.cookie='ana=1';setTimeout(()=>document.body.append('['+document.cookie+'] bitti'),2500)</script><iframe src=http://localhost:{p}/ic></iframe><iframe sandbox src=/kum></iframe><iframe src=http://localhost:{p}/yasak></iframe>");
        let (t, l) = play_in(ctx_in(false), &format!("http://127.0.0.1:{p}/"), &[], &html, &[], "bitti", 20);
        assert!(t.contains("[ana=1] bitti"), "{t} {l:?}");
        let log = log.lock().unwrap();
        let sent = |x: &str| log.iter().find(|q| q.starts_with(&format!("GET {x} ")));
        assert!(sent("/ic").is_some_and(|q| !q.contains("Cookie:")) && sent("/oldu").is_some() && sent("/kum").is_some(), "{log:?}");
        assert!(sent("/kumda").is_none() && sent("/yasakta").is_none(), "{log:?}");
    }

    #[test]
    #[cfg_attr(not(any(target_os = "linux", windows)), ignore = "kutu bu sistemde kapalı")]
    fn boxed_page() {
        let (p, log) = serve(|q| match q {
            "/veri" => ("Content-Type: application/json\r\nSet-Cookie: gizli=1; HttpOnly\r\nSet-Cookie: acik=2\r\n".into(), "{\"a\":\"Ğ\"}".into()),
            "/bicim.css" => ("Content-Type: text/css\r\n".into(), "b{color:rgb(1,2,3)}".into()),
            _ => ("Content-Type: text/plain\r\n".into(), "yok".into()),
        });
        let (c, at) = (ctx(), format!("http://127.0.0.1:{p}/"));
        let html = format!("<title>Kutu</title><link rel=stylesheet href=bicim.css><body><b id=b>yazı</b><p onclick=\"document.body.append(' tıklandı')\">Düğme</p><script>{WHO}
            document.cookie = 'betik=3'; localStorage.setItem('k', 'v'); sessionStorage.setItem('s', 't');
            fetch('/veri').then(r => r.json().then(j => {{
                document.body.append([j.a, r.headers.get('set-cookie'), document.cookie.split('; ').sort().join('&'), getComputedStyle(b).color, location.href.length].join('|'), ' bitti');
                history.pushState(0, '', '/yeni');
            }}));</script>");
        let (t, l) = play_in(c.clone(), &at, &[], &html, &["Düğme"], "tıklandı", 20);
        assert!(t.contains("motor:V8") && t.contains(&format!("Ğ||acik=2&betik=3|rgb(1, 2, 3)|{} bitti", at.len())) && t.contains("tıklandı"), "{t} {l:?}");
        assert!(l.contains(&"başlık Kutu".into()) && l.contains(&format!("adres {at}yeni true")), "{l:?}");
        // Pencerenin ağı isteği sayfa adına yapar
        assert!(log.lock().unwrap().iter().any(|q| q.starts_with("GET /veri") && q.contains(&format!("Referer: {at}\r\n")) && q.contains("Cookie: betik=3\r\n")), "{log:?}");
        // Kayıtlar pencerede durur: aynı sitenin başka kutusu bulur, başka site bulmaz
        let read = format!("<body><script>{WHO} document.body.append([localStorage.getItem('k'), sessionStorage.getItem('s'), document.cookie.split('; ').sort().join('&')].join('|'), ' bitti')</script>");
        let (t, _) = play_in(c.clone(), &format!("{at}2"), &[], &read, &[], "bitti", 20);
        assert!(t.contains("v||acik=2&betik=3 bitti"), "{t}");
        let (t, _) = play_in(c, "https://baska.test/", &[], &read, &[], "bitti", 20);
        assert!(t.contains("motor:V8") && t.contains("|| bitti"), "{t}");
    }

    /// Kapalı süreç bilgisayarın saat dilimini ve yazı tiplerini bilir
    #[test]
    fn same_place() {
        let html = "<body><i id=i style='font:20px serif'>Ölçülen yazı</i><b id=b style='font:20px monospace'>Ölçülen yazı</b><script>
            const d = new Date(1735000000000);
            document.body.append(' yer:' + [d.getHours(), d.getTimezoneOffset(), i.offsetWidth, b.offsetWidth, i.offsetHeight].join('|') + ' bitti')</script>";
        let at = |c| play_in(c, "https://deneme.test/", &[], html, &[], "bitti", 20).0;
        let (out, inside) = (at(ctx_in(false)), at(ctx()));
        assert_eq!(out, inside);
        assert!(!out.contains("|0|"), "{out}");
    }

    /// Kutudaki sayfa penceredekiyle nokta nokta aynı görünür: satır içi SVG, resim, tuval, maske, renk geçişi
    #[test]
    fn same_picture() {
        let html = "<body style='margin:0;font:16px sans-serif'><svg width=40 height=40 viewBox='0 0 24 24' fill=none stroke=currentColor stroke-width=2><circle cx=11 cy=11 r=8 /><path d='m21 21-4.3-4.3'/></svg><svg width=40 height=40><use href='#a'/></svg>
            <svg width=0 height=0 style='position:absolute'><symbol id=a viewBox='0 0 9 9'><rect width=9 height=9 fill=green /></symbol></svg>
            <img width=40 height=40 src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 2'%3E%3Ccircle cx='1' cy='1' r='1' fill='red'/%3E%3C/svg%3E\">
            <canvas id=c width=40 height=40></canvas><p style='width:40px;height:40px;background:linear-gradient(red,blue);border-radius:9px'></p>
            <i style=\"display:block;width:40px;height:40px;background:navy;-webkit-mask:url(data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 2'%3E%3Cpath d='M0 0h1v1H0z'/%3E%3C/svg%3E)\"></i>
            <script>const x = c.getContext('2d'); x.fillStyle = 'teal'; x.fillRect(5, 5, 20, 30); document.body.append('bitti')</script>";
        let shot = |kutu| {
            let (tx, rx) = channel();
            let c = ctx_in(kutu);
            let p = page::start(c.clone(), false, move |e| drop(tx.send(e)));
            let url = Url::parse("https://deneme.test/").unwrap();
            p.send(Cmd::Size(300.0, 300.0, 1.0)).unwrap();
            p.send(Cmd::Net(0, page::What::Page(Ok(Resp { url: url.clone(), status: 200, head: [("content-type".to_string(), "text/html; charset=utf-8".to_string())].into(), body: html.into(), file: None }), url))).unwrap();
            let (mut last, mut calm) = (None, 0);
            while calm < 3 {
                match rx.recv_timeout(Duration::from_millis(300)) { Ok(Ev::Scene(s)) => { last = Some(s); calm = 0 } Ok(_) => {} Err(_) => if last.is_some() { calm += 1 } }
            }
            let (s, mut o) = (last.unwrap(), crate::paint::Canvas::new(300, 300));
            o.rect(R::new(0.0, 0.0, 300.0, 300.0), s.back, [0.0; 4]);
            o.draw(&s.list.items, &mut crate::text::Shaper::new(c.fonts.clone()), &s.pics, 1.0, 0.0, 0.0);
            o.px
        };
        let (out, inside) = (shot(false), shot(true));
        let colors: std::collections::HashSet<u32> = out.iter().map(|p| p & 0xff_ffff).collect();
        for c in [0x8000, 0xff_0000, 0x8080, 0x80] { assert!(colors.contains(&c), "{c:06x} çizilmemiş") }
        assert!(out == inside, "{} nokta farklı", out.iter().zip(&inside).filter(|(a, b)| a != b).count());
    }

    /// Kutu kapatılamazsa sayfa pencerenin sürecinde Boa ile açılır. Karar bütün süreç içindir, bu yüzden ayrı süreçte denenir
    #[test]
    #[ignore]
    fn unlocked_inside() {
        if std::env::var_os("KUTU_SINA").is_none() { return }
        let (t, l) = play_in(ctx(), "https://deneme.test/", &[], &format!("<body><script>{WHO}</script>"), &[], "motor:", 20);
        assert!(t.contains("motor:Boa") && l.iter().all(|x| !x.contains("ÇÖKTÜ")), "{t} {l:?}");
    }
    #[test]
    fn unlocked() {
        for way in ["ölür", "kapanmaz"] {
            let o = std::process::Command::new(std::env::current_exe().unwrap()).args(["uzak::tests::unlocked_inside", "--exact", "--ignored"]).env("KUTU_SINA", way).output().unwrap();
            assert!(o.status.success(), "{way}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        }
    }

    /// Ele geçirilmiş bir kutunun söyleyebilecekleri
    #[test]
    fn liars() {
        let (p, log) = serve(|q| match q {
            "/hesap" => ("Content-Type: text/html\r\n".into(), "<p>özel</p>".into()),
            "/r.png" => ("Content-Type: image/png\r\nSet-Cookie: x=1\r\n".into(), "\u{89}PNG".into()),
            _ => ("Content-Type: text/plain\r\n".into(), "yok".into()),
        });
        let page = Url::parse("http://127.0.0.1:1/").unwrap();
        let far = |q: &str| Url::parse(&format!("http://127.0.0.1:{p}{q}")).unwrap();
        let gate = |seat: Option<Url>| {
            let ((to, told), (back, news), (out, seen)) = (channel(), channel(), channel());
            (Gate { ctx: ctx(), tab: "1 ".into(), id: 1, seat: Arc::new(Mutex::new(Seat { url: seat, touch: Instant::now() - Duration::from_secs(60), part: None, guests: vec![] })), to, back, out: Box::new(move |e| drop(out.send(e))), asks: Arc::default(), wires: Arc::default(), view: View::default(), logs: 0 }, told, news, seen)
        };
        let ev = |e: Ev| frame(EV, |o| e.put(o))[4..].to_vec();
        let ask = |k: Kind, u: Url| frame(ASK, |o| { 7u32.put(o); false.put(o); Req { url: u, kind: k, body: None, from: Some(Url::parse("https://banka.test/").unwrap()), extra: None, within: Within::default() }.put(o) })[4..].to_vec();
        // Sayfası olmayan kutu hiçbir şey isteyemez
        let (mut g, ..) = gate(None);
        assert!(g.heed(&ask(Kind::Image, far("/r.png"))).is_none() && g.heed(&ev(Ev::Title("x".into()))).is_none());
        // Başka adres gibi görünemez, pencerenin sayfasını isteyemez, uydurma ileti gönderemez
        let (mut g, told, news, seen) = gate(Some(page.clone()));
        assert!(g.heed(&ev(Ev::Moved(Url::parse("https://banka.test/").unwrap(), false))).is_none() && g.heed(&ask(Kind::Page, far("/hesap"))).is_none());
        assert!(g.heed(&[]).is_none() && g.heed(&[99]).is_none() && g.heed(&[EV, 200]).is_none() && g.heed(&ev(Ev::Pic(("a".into(), 4, 4), vec![[0; 4]; 3]))).is_none());
        // Adres hep pencerenin bildiğidir
        g.heed(&ev(Ev::Commit { url: Url::parse("https://banka.test/").unwrap(), own: true, swap: false })).unwrap();
        assert!(matches!(seen.recv().unwrap(), Ev::Commit { url, own: false, .. } if url == page));
        // Dokunulmamış sayfa panoya yazamaz, dosya bırakamaz, sekme açamaz; hiçbir sayfa programın iç adreslerine gidemez
        for e in [Ev::Copy("x".into()), Ev::Keep { name: "a.exe".into(), data: vec![] }, Ev::Own(page.clone(), false)] { g.heed(&ev(e)).unwrap() }
        let to = |u: &str| Req { url: Url::parse(u).unwrap(), kind: Kind::Page, body: None, from: None, extra: None, within: Within::default() };
        for e in [Ev::Open(to("https://a.test/"), true), Ev::Open(to("file:///etc/passwd"), false), Ev::Load(to("kizil:ayarlar"), false, 0)] { g.heed(&ev(e)).unwrap() }
        assert!(seen.try_recv().is_err() && news.try_recv().is_err());
        g.heed(&ev(Ev::Load(to("https://a.test/"), false, 0))).unwrap();
        assert!(matches!(news.recv().unwrap(), Cmd::Kutu(News::Load(1, r, false, 0)) if r.from == Some(page.clone())));
        // Başka sitenin sayfası resim diye istense de içeriye verilmez; istek banka adına değil bu sayfa adınadır
        let mut answer = |b: Vec<u8>| { g.heed(&b).unwrap(); let b = told.recv_timeout(Duration::from_secs(10)).unwrap(); let mut i = In::new(&b[4..]); assert_eq!((u8::get(&mut i), u32::get(&mut i)), (Some(DONE), Some(7))); Result::<Resp, String>::get(&mut i).unwrap() };
        assert!(answer(ask(Kind::Image, far("/hesap"))).is_err() && answer(ask(Kind::Script, far("/hesap"))).is_err());
        let r = answer(ask(Kind::Image, far("/r.png"))).unwrap();
        assert!(!r.body.is_empty() && !r.head.contains_key("set-cookie"));
        assert!(log.lock().unwrap().iter().all(|q| !q.contains("banka")), "{log:?}");
        // Listede olmayan sıra numarası
        let bad = List { hits: vec![(R { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, 1, false, Some(3))], ..Default::default() };
        assert!(!sound(&bad) && sound(&List::default()));
    }
}
