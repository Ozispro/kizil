// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kızıl: kendi tarayıcı motorumuz ve gerektiğinde işletim sisteminin motoru, aynı pencerede.
//! HTML, CSS, belge, yerleşim, çizim ve ağ katmanı Rust ile yazıldı; JavaScript dilini Boa yorumlar.
#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod ads;
mod canvas;
mod cerceve;
mod css;
mod dom;
mod dosya;
mod ekl;
mod eklenti;
mod film;
mod guide;
mod haber;
mod hatir;
mod hareket;
mod html;
mod import;
mod intro;
mod layout;
mod model;
mod mp3;
mod wav;
mod mp4;
mod net;
mod onbellek;
mod oncu;
mod own;
mod page;
mod paint;
mod store;
mod style;
mod secici;
mod shot;
mod sound;
mod surum;
mod tema;
mod svg;
mod tel;
mod text;
mod ui;
mod uzak;
mod vault;
mod update;
mod web;
mod yon;

/// Toplam bellek sayacı: betiklerin bilgisayarı doldurmasını önler. Üst sınıra gelinirse program kapanır, sekmeler sonraki açılışta geri gelir.
#[global_allocator]
pub static MEM: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, if cfg!(target_pointer_width = "64") { 4 << 30 } else { 1 << 30 });

pub const VERSION: &str = concat!("Kizil V.", env!("CARGO_PKG_VERSION"));
/// KızılFire'ın kendi sürümü; programın sürümünden bağımsızdır, motor değişince elle yükseltilir
pub const ENGINE: &str = "v2.4.2 Kızıl&Colors";
/// Sayfa hataları uçbirime yazılsın mı? `KIZIL_GUNLUK=1 kizil` ile açılır: bozuk açılan bir site bildirilirken işe yarar.
/// 2 verilirse +Fire sayfalarının yerleşimi de yazılır
pub fn chatty() -> u8 {
    static N: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("KIZIL_GUNLUK").map_or(cfg!(feature = "cek") as u8, |v| match v.as_str() { "2" => 2, "3" => 3, _ => 1 }))
}
pub fn noisy() -> bool { chatty() > 0 }

/// Program nereden dönerse dönsün, sayfaların 3B çizimi kapanıştan önce durur
struct End;
impl Drop for End {
    fn drop(&mut self) { gl::close() }
}
fn main() {
    kutu::thrift();
    let _end = End;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == uzak::ARG) { uzak::serve() }
    #[cfg(feature = "cek")]
    if args.first().is_some_and(|a| a == "--cek") {
        return shot(&args[1..]);
    }
    // Güncelleme, indirdiği programın bu bilgisayarda çalıştığını böyle dener
    if args.first().is_some_and(|a| a == "--surum") {
        return println!("{}", env!("CARGO_PKG_VERSION"));
    }
    if args.first().is_some_and(|a| a == "--ozel") {
        if let Err(e) = surum::make(&args[1..]) { eprintln!("{e}"); std::process::exit(1) }
        return;
    }
    // Beklenmeyen hatalar kayıt dosyasına yazılır; ekrana ya da internete bir şey gitmez
    std::panic::set_hook(Box::new(|i| store::log(&i.to_string())));
    // `kizil index.html`: açık Kızıl başka klasörde çalışıyor olabilir, tam yol verilir
    let mut args = args;
    if let Some(p) = args.first().filter(|a| !a.contains("://")).and_then(|a| std::path::Path::new(a).canonicalize().ok()).and_then(|p| url::Url::from_file_path(p).ok()) { args[0] = p.into() }
    if store::pass(args.first().map(String::as_str).unwrap_or_default()) { return }
    update::hand_over(&args);
    let first = args.into_iter().next();
    web::prepare();
    ui::run(first);
}

/// EKLENTI=paket ya da klasör (birkaçı `;` ile): `--cek` sayfasını tek sekme sayıp eklentileri penceresiz çalıştırır
#[cfg(feature = "cek")]
struct Bench { hub: ekl::Hub, page: std::sync::Arc<std::sync::OnceLock<std::sync::Arc<page::Worker>>>, backs: std::collections::HashMap<String, page::Worker>, ctx: std::sync::Arc<page::Ctx> }
#[cfg(feature = "cek")]
impl Bench {
    fn new(ctx: std::sync::Arc<page::Ctx>, l: &str) -> std::sync::Arc<std::sync::Mutex<Self>> {
        let root = std::env::temp_dir().join(format!("kizil-eklenti-{}", std::process::id()));
        let mut hub = ekl::Hub::open(root);
        for f in l.split(';') {
            let b = eklenti::load(std::path::Path::new(f)).and_then(|b| hub.install(&b));
            match b { Ok(id) => { let v = eklenti::verdict(&hub.item(&id).unwrap().pack.man); eprintln!("eklenti {id}: {:?}, eksik {:?}, erişim {:?}", v.level, v.lacks, v.sees); hub.turn(&id, true) } Err(e) => eprintln!("eklenti kurulamadı: {e}") }
        }
        hub.switch(true);
        hub.sync(vec![ekl::Tab { id: 1, active: true, loading: true, ..Default::default() }]);
        ctx.net.equip(hub.kit());
        let b = std::sync::Arc::new(std::sync::Mutex::new(Self { hub, page: Default::default(), backs: Default::default(), ctx }));
        let t = b.clone();
        std::thread::spawn(move || loop { std::thread::sleep(std::time::Duration::from_millis(100)); let mut x = t.lock().unwrap(); x.hub.tick(); x.act(&t) });
        b
    }
    fn hear(me: &std::sync::Arc<std::sync::Mutex<Self>>, at: ekl::Place, e: &page::Ev) {
        let mut x = me.lock().unwrap();
        match e {
            page::Ev::Ext(id, url, t) => { if noisy() { eprintln!("  ← {at:?} {}", t.chars().take(300).collect::<String>()) } x.hub.hear(at, id, url, t) }
            page::Ev::Commit { url, .. } => { x.hub.left(&at); if at == ekl::Place::Tab(1) { x.hub.sync(vec![ekl::Tab { id: 1, url: url.to_string(), active: true, loading: true, ..Default::default() }]) } }
            page::Ev::Progress(p) if *p >= 1.0 && at == ekl::Place::Tab(1) => { let mut l = x.hub.tabs.clone(); l[0].loading = false; x.hub.sync(l) }
            _ => return,
        }
        x.act(me)
    }
    fn act(&mut self, me: &std::sync::Arc<std::sync::Mutex<Self>>) {
        for o in self.hub.take() {
            match o {
                ekl::Out::Send(at, c) => {
                    if noisy() { if let page::Cmd::Ext(_, t) = &c { eprintln!("  → {at:?} {}", t.chars().take(300).collect::<String>()) } }
                    if let Some(p) = match &at { ekl::Place::Tab(_) => self.page.get().map(|p| &**p), ekl::Place::Back(i) => self.backs.get(i) } { let _ = p.send(c); }
                }
                ekl::Out::Back(id, u) => {
                    let (m, i) = (me.clone(), id.clone());
                    let p = page::start(self.ctx.clone(), false, move |e| { if let page::Ev::Error(_, e) = &e { eprintln!("arka plan: {e}") } if matches!(e, page::Ev::Ext(..)) { Bench::hear(&m, ekl::Place::Back(i.clone()), &e) } });
                    let _ = p.send(page::Cmd::Show(false));
                    let _ = p.send(page::Cmd::Go(net::Req::new(u, net::Kind::Page, None)));
                    self.backs.insert(id, p);
                }
                ekl::Out::Shut(ekl::Place::Back(i)) => { self.backs.remove(&i); }
                ekl::Out::Kit => self.ctx.net.equip(self.hub.kit()),
                ekl::Out::Tell(t) => eprintln!("ileti: {t}"),
                ekl::Out::Open(u, _) => eprintln!("eklenti sekme açtı: {u}"),
                ekl::Out::Go(_, u) => eprintln!("eklenti sekmeyi götürdü: {u}"),
                _ => eprintln!("eklenti başka bir şey istedi"),
            }
        }
    }
}

/// Pencere açmadan sayfanın görüntüsünü alır (Chrome ile karşılaştırma testleri için).
#[cfg(feature = "cek")]
fn shot(a: &[String]) {
    use std::{sync::{mpsc, Arc}, time::{Duration, Instant}};
    let (w, h): (f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let ctx = Arc::new(page::Ctx { net: net::Net::new("system"), fonts: text::Fonts::load(), rt: rt.handle().clone(), js: std::sync::atomic::AtomicBool::new(std::env::var_os("BETIKSIZ").is_none()), shelf: Default::default(), kutu: uzak::able() });
    if let Some(d) = std::env::var_os("ONBELLEK") { ctx.net.kept.open(d.into()) }
    let (tx, rx) = mpsc::channel();
    let bench = std::env::var("EKLENTI").ok().map(|l| Bench::new(ctx.clone(), &l));
    let b = bench.clone();
    let p = page::start(ctx.clone(), false, move |e| { if let Some(b) = &b { Bench::hear(b, ekl::Place::Tab(1), &e) } drop(tx.send(e)) });
    let p = Arc::new(p);
    if let Some(b) = &bench { let _ = b.lock().unwrap().page.set(p.clone()); }
    // `@kimlik/yol`: eklentinin kendi sayfası
    let at = match &bench { Some(b) if a[0].starts_with('@') => { let x = b.lock().unwrap(); x.hub.items[0].pack.url(&a[0][1..]) } _ => a[0].clone() };
    let t = Instant::now();
    p.send(page::Cmd::Size(w, h, 1.0)).unwrap();
    p.send(page::Cmd::Go(net::Req::new(url::Url::parse(&at).unwrap(), net::Kind::Page, None))).unwrap();
    let (mut last, mut done) = (None, None);
    // TIKLA="x,y;x,y": sayfa oturduktan sonra sırayla tıklar; "=metin" yazar, "@x,y" fareyi oraya götürür, "^" Esc'e basar
    let mut todo: std::collections::VecDeque<String> = std::env::var("TIKLA").unwrap_or_default().split(';').filter(|s| !s.is_empty()).map(String::from).collect();
    let calm_ms: u64 = std::env::var("BEKLE").ok().and_then(|b| b.parse().ok()).unwrap_or(1600);
    let mut end = Instant::now() + Duration::from_secs(25);
    loop {
        let calm = done.is_some() && Instant::now() > end;
        match if calm { Err(mpsc::RecvTimeoutError::Timeout) } else { rx.recv_timeout(Duration::from_millis(if done.is_some() { calm_ms } else { 20_000 })) } {
            Ok(page::Ev::Scene(s)) => { eprintln!("sahne {:?} öğe {} resim {} boy {} odak {:?} canlı {}", t.elapsed(), s.list.items.len(), s.pics.shots.len(), s.h, s.focus, s.live); last = Some(s); let _ = p.send(page::Cmd::Drawn); }
            Ok(page::Ev::Progress(p)) if p >= 1.0 => { done = Some(()); end = Instant::now() + Duration::from_millis(calm_ms.max(4000)) }
            Ok(page::Ev::Commit { .. }) => eprintln!("belge {:?}", t.elapsed()),
            Ok(page::Ev::Title(t)) => eprintln!("başlık {t}"),
            Ok(page::Ev::Error(_, e)) => { eprintln!("hata {e}"); return }
            Ok(page::Ev::Need(e, must)) => eprintln!("{}: {e}", if must { "TAM MOTOR" } else { "öneri" }),
            Ok(page::Ev::Say(e)) => eprintln!("ileti: {e}"),
            Ok(page::Ev::Moved(u, n)) => eprintln!("adres {u} yeni={n}"),
            Ok(page::Ev::Open(r, n)) => { eprintln!("aç {} yeni={n} gövde={:?}", r.url, r.body.as_ref().map(|b| String::from_utf8_lossy(b).into_owned())); if !n { p.send(page::Cmd::Go(r)).unwrap() } }
            Ok(page::Ev::Crash) => { eprintln!("ÇÖKTÜ"); return }
            Ok(_) => {}
            Err(_) => match (todo.pop_front(), &last) {
                (Some(c), Some(s)) => {
                    end = Instant::now() + Duration::from_secs(3);
                    if let Some(x) = c.strip_prefix('?') {
                        // ?dosya: dosyadaki kodu sayfada çalıştırır, console.log yazdıkları görünür
                        p.send(page::Cmd::Text(format!("\u{1}{}", std::fs::read_to_string(x).unwrap()))).unwrap()
                    } else if let Some(x) = c.strip_prefix('=') { x.chars().for_each(|c| p.send(page::Cmd::Text(c.into())).unwrap()) } else if let Some(x) = c.strip_prefix('~') {
                        // ~x,y,uzaklık: noktanın altındaki alanı kaydırır
                        let v: Vec<f32> = x.split(',').map(|v| v.parse().unwrap()).collect();
                        let a = s.list.areas.iter().rev().find(|a| a.vis.has(v[0], v[1]) && a.max.1 > 0.0);
                        eprintln!("kaydır {:?}", a.map(|a| (a.node, a.at, a.max)));
                        if let Some(a) = a { p.send(page::Cmd::Roll(a.node, a.at.0, a.at.1 + v[2])).unwrap() }
                    } else if let Some((x, y)) = c.strip_prefix('@').and_then(|c| c.split_once(',')) {
                        // @x,y: fare noktanın üstüne gelir
                        let (x, y) = (x.parse().unwrap(), y.parse().unwrap());
                        p.send(if s.raw { page::Cmd::Mouse(page::Mouse { kind: page::Act::Move, x, y, button: 0, held: 0, mods: 0, by: (0.0, 0.0), finger: 0 }) } else { page::Cmd::Hover(x, y) }).unwrap()
                    } else if let Some((a, b)) = c.split_once('>') {
                        // x,y>x,y: fareyle sürükler (Scene::raw sayfalarda)
                        let at = |v: &str| v.split_once(',').map(|(x, y)| (x.parse::<f32>().unwrap(), y.parse::<f32>().unwrap())).unwrap();
                        let (a, b) = (at(a), at(b));
                        eprintln!("sürükle {a:?} → {b:?}");
                        for i in 0..=11u8 {
                            let f = (i.clamp(1, 10) - 1) as f32 / 9.0;
                            let (kind, held) = match i { 0 => (page::Act::Down, 1), 11 => (page::Act::Up, 0), _ => (page::Act::Move, 1) };
                            p.send(page::Cmd::Mouse(page::Mouse { kind, x: a.0 + (b.0 - a.0) * f, y: a.1 + (b.1 - a.1) * f, button: 0, held, mods: 0, by: (0.0, 0.0), finger: 0 })).unwrap();
                            std::thread::sleep(Duration::from_millis(40));
                        }
                    } else if c == "!" { p.send(page::Cmd::Key(page::Key::Enter)).unwrap() } else if c == "^" { p.send(page::Cmd::Key(page::Key::Esc)).unwrap() } else {
                        let (x, y) = c.split_once(',').map(|(a, b)| (a.parse::<f32>().unwrap(), b.parse::<f32>().unwrap())).unwrap();
                        let node = s.list.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1);
                        eprintln!("tık {x},{y} → {node:?}");
                        p.send(page::Cmd::Click { node, x, y, new: false }).unwrap();
                    }
                }
                _ => break,
            },
        }
    }
    let peak = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmHWM:")?.trim().strip_suffix(" kB")?.trim().parse::<u64>().ok()));
    eprintln!("bellek {} MB, en çok {} MB", MEM.allocated() >> 20, peak.unwrap_or(0) >> 10);
    let Some(s) = last else { eprintln!("sahne yok"); return };
    // YAZI=1: ekrandaki yazılar (deneme betikleri Chrome'unkiyle karşılaştırır)
    if std::env::var_os("YAZI").is_some() { eprintln!("yazı {}", s.list.items.iter().chain(&s.list.fixed).filter_map(|i| if let paint::It::Text { text, .. } = i { Some(&**text) } else { None }).collect::<Vec<_>>().join(" ")) }
    let mut c = paint::Canvas::new(w as usize, h as usize);
    let mut sh = text::Shaper::new(ctx.fonts.clone());
    c.rect(paint::R::new(0.0, 0.0, w, h), s.back, [0.0; 4]);
    let t = Instant::now();
    c.draw(&s.list.items, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    c.draw(&s.list.fixed, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    eprint!("çizim ilk {:?}", t.elapsed());
    let t = Instant::now();
    for i in 0..20 {
        c.rect(paint::R::new(0.0, 0.0, w, h), s.back, [0.0; 4]);
        c.draw(&s.list.items, &mut sh, &s.pics, 1.0, 0.0, -20.0 * i as f32);
        c.draw(&s.list.fixed, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    }
    eprintln!(" kaydırırken kare başına {:?}", t.elapsed() / 20);
    c.rect(paint::R::new(0.0, 0.0, w, h), s.back, [0.0; 4]);
    c.draw(&s.list.items, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    c.draw(&s.list.fixed, &mut sh, &s.pics, 1.0, 0.0, 0.0);
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let p = c.px[y as usize * c.w + x as usize]; image::Rgb([(p >> 16) as u8, (p >> 8) as u8, p as u8]) }).save(&a[1]).unwrap();
}
