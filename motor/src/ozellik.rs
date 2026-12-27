// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Uyuyan sekmeler ve bellek sınırı, performans sayfası, okuma modu, koyu siteler, ekran görüntüsü, temiz bağlantı,
//! siteyi unutma ve tertemiz başlama. `ui.rs`nin parçasıdır.
use super::*;
use crate::{dom, paint::{List, Pics}, shot::Shot as Ready};
use page::html_escape as e;
use std::collections::BTreeMap;

/// Sayfanın yalnızca yazısını gösteren betik (sistem motorunda)
const READER: &str = include_str!("../assets/okuma.js");
/// Aydınlık sayfayı koyulaştıran betik (sistem motorunda)
const NIGHT: &str = include_str!("../assets/koyu.js");
/// Arka plandaki sekme bu kadar dakika sonra uyur (ayar yoksa)
pub const SLEEP: &str = "30";
/// Seçim yapılmadıysa bellek sınırı, GB
pub const RAM: &str = "1";
/// Sınır aşılsa da yeni bırakılan sekme uyutulmaz
const FRESH: Duration = Duration::from_secs(120);
const CHECK: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum X { Seek, Read, Dark, Shot, Link, Forget, Fresh }

/// Koyulaştırılan sayfanın aslı ve koyusu: değişmeyen parçalar yeniden hesaplanmaz
struct Night { from: Arc<List>, back: Rgba, to: Arc<List>, pics: HashMap<(Arc<str>, u32, u32), (Arc<Ready>, Arc<Ready>)> }
#[derive(Default)]
pub(super) struct Rest {
    /// Sekmelere bakılacak sonraki an
    pub next: Option<Instant>,
    /// Yazısı istenen sekme
    read: Option<u64>,
    night: HashMap<u64, Night>,
    /// Ekran görüntüsü çizilirken kaydırma çubuğu görünmez
    pub clean: bool,
}

// ---- renkler ----

/// (ton, doygunluk, açıklık)
fn hsl(c: Rgba) -> (f32, f32, f32) {
    let [r, g, b] = [c.0, c.1, c.2].map(|v| v as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d < 1e-4 { return (0.0, 0.0, l) }
    let h = if hi == r { ((g - b) / d).rem_euclid(6.0) } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h, d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-4), l)
}
fn rgb((h, s, l): (f32, f32, f32), a: u8) -> Rgba {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s.min(1.0);
    let (x, m) = (c * (1.0 - (h % 2.0 - 1.0).abs()), l - c / 2.0);
    let (r, g, b) = match h as u8 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let v = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgba(v(r), v(g), v(b), a)
}
/// Aydınlık zemin koyulur; zaten koyu olan olduğu gibi kalır
fn ground(c: Rgba) -> Rgba {
    let (h, s, l) = hsl(c);
    if l <= 0.5 { c } else { rgb((h, s * 0.55, 0.08 + (1.0 - l) * 0.5), c.3) }
}
/// Koyu yazı aydınlanır; zaten açık renkli olan olduğu gibi kalır
fn ink(c: Rgba) -> Rgba {
    let (h, s, l) = hsl(c);
    if l >= 0.6 { c } else { rgb((h, s * 0.85, 0.9 - l * 0.5), c.3) }
}
fn edge(c: Rgba) -> Rgba {
    let (h, s, l) = hsl(c);
    if l <= 0.5 { if l < 0.2 { ink(c) } else { c } } else { rgb((h, s * 0.55, 0.22 + (1.0 - l) * 0.4), c.3) }
}
fn darken(l: &List, back: Rgba) -> List {
    let mut l = l.clone();
    for list in [&mut l.items, &mut l.fixed] {
        let mut out = Vec::with_capacity(list.len());
        for mut i in std::mem::take(list) {
            match &mut i {
                // İnce dikdörtgen çizgi, küçüğü madde imidir: ikisi de yazı gibi görünür kalsın
                It::Rect(r, c, _) => *c = if r.w.min(r.h) <= 4.0 || r.w.max(r.h) <= 10.0 { if hsl(*c).2 < 0.5 { ink(*c) } else { edge(*c) } } else { ground(*c) },
                It::Grad(_, g, _) => { let mut n = (**g).clone(); for s in &mut n.stops { s.0 = ground(s.0) } *g = Arc::new(n) }
                It::Border(_, _, c, _) | It::Dash(_, _, c, ..) => for c in c { *c = edge(*c) },
                It::Text { c, .. } => *c = ink(*c),
                It::Glow { c, .. } => *c = ground(*c),
                // İçteki sayfa kendi renginde kalır; zemini yoksa yazısı koyunun üstüne düşmesin
                It::Img(r, k, ..) if k.starts_with(paint::FRAME) => out.push(It::Rect(*r, back, Default::default())),
                _ => {}
            }
            out.push(i);
        }
        *list = out;
    }
    l.canvas = l.canvas.map(ground);
    l
}
/// Saydam zeminli koyu simge (siyah logo, menü çizgisi) aydınlanır; resimlere dokunulmaz
fn lighten(p: &[[u8; 4]], w: usize) -> Option<Ready> {
    let (mut clear, mut seen, mut dark) = (0usize, 0usize, 0usize);
    for c in p { if c[3] < 40 { clear += 1 } else { seen += 1; dark += (c[..3].iter().all(|v| (*v as u32) * 100 < c[3] as u32 * 38)) as usize } }
    if p.len() > 1 << 18 || seen == 0 || clear * 12 < p.len() || dark * 100 < seen * 94 { return None }
    Some(Ready::new(p.iter().map(|c| { let f = |v: u8| ((c[3] as u32 * 90 / 100) as u8).saturating_sub(v / 2); [f(c[0]), f(c[1]), f(c[2]), c[3]] }).collect(), w))
}

// ---- adresler ----

fn site_of(u: &str) -> Option<String> {
    Url::parse(u).ok().filter(|u| u.scheme().starts_with("http")).and_then(|u| u.host_str().map(net::site))
}
/// Paylaşılacak adres: kimin nereden geldiğini izleyen ekler çıkar
pub(super) fn tidy_link(u: &str) -> String {
    let Ok(mut x) = Url::parse(u) else { return u.into() };
    net::clean(&mut x);
    let own: &[&str] = match x.host_str().map(net::site).as_deref() { Some("youtube.com" | "youtu.be") => &["si", "pp", "feature"], Some("spotify.com") => &["si", "nd"], Some("x.com" | "twitter.com") => &["s", "t"], Some("tiktok.com") => &["_r", "_t"], _ => &[] };
    if let Some(q) = x.query().filter(|_| !own.is_empty()).map(String::from) {
        let k: Vec<&str> = q.split('&').filter(|p| !own.contains(&p.split('=').next().unwrap_or(""))).collect();
        x.set_query((!k.is_empty()).then_some(&k.join("&")));
    }
    // Değişmeyen adres sitenin yazdığı gibi kalır
    if Url::parse(u).is_ok_and(|o| o == x) { u.into() } else { x.into() }
}
/// localStorage alanının adı bu siteye mi ait? Adın sonunda alanın kaynağı yazar ("http" ile başlar)
fn shelf_of(k: &str, site: &str) -> bool {
    let k = k.rsplit('|').next().unwrap_or(k);
    k.find("http").and_then(|a| site_of(&k[a..])).as_deref() == Some(site)
}
fn enc(u: &str) -> String { url::form_urlencoded::byte_serialize(u.as_bytes()).collect() }

/// Simülasyonun durumu ve videonun kaldığı yer uykuda kaybolur. YouTube'un listelerinde kaybolacak bir şey yoktur
fn busy(u: &Url) -> bool {
    web::fire(u) && !(net::site(u.host_str().unwrap_or("")) == "youtube.com" && !["/watch", "/shorts", "/live", "/embed"].iter().any(|p| u.path().starts_with(p)))
}
/// Arkaya geçen ya da uyuyan sekmenin pencerede bıraktığı boş yer az sonra bilgisayara geri verilir
pub(super) fn spare() {
    static SOON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if SOON.swap(true, std::sync::atomic::Ordering::Relaxed) { return }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(2)); SOON.store(false, std::sync::atomic::Ordering::Relaxed); kutu::trim() });
}
/// Sınır aşıldıysa ya da süresi dolduysa uyuyacak sekme: en uzun süredir bakılmayan. `l`: (sırası, bakılmadığı süre)
fn drowsy(l: &[(usize, Duration)], after: Option<Duration>, over: bool) -> Vec<usize> {
    let mut o: Vec<usize> = l.iter().filter(|t| after.is_some_and(|a| t.1 >= a)).map(|t| t.0).collect();
    if o.is_empty() && over { o.extend(l.iter().filter(|t| t.1 >= FRESH).max_by_key(|t| t.1).map(|t| t.0)) }
    o
}

impl App {
    pub(super) fn extra(&mut self, x: X) {
        let c = self.cur;
        let (id, url, own, quiet) = { let t = &self.tabs[c]; (t.id, t.url.clone(), t.own, t.quiet) };
        let site = site_of(&url).filter(|_| !own);
        match x {
            X::Seek => self.seek_tab(),
            X::Fresh => self.open("kizil:tertemiz", true, None),
            X::Read if url.starts_with("kizil:okuma") => self.hop(-1),
            _ if site.is_none() => self.tell("Bunun için önce bir site aç"),
            X::Read => match &self.tabs[c].web { Some(v) => v.run(READER), None => { self.ext.read = Some(id); self.send(c, Cmd::Read) } },
            X::Dark => {
                let (Some(s), on) = (site, !self.night(c)) else { return };
                if !self.s.v["koyu_site"].is_object() { self.s.v["koyu_site"] = json!({}) }
                self.s.v["koyu_site"][&s] = json!(on);
                self.later();
                self.redark();
                self.tell(if on { format!("{s} bundan sonra koyu görünecek") } else { format!("{s} kendi renklerine döndü") });
            }
            X::Link => { self.copy(tidy_link(&url)); self.tell("Bağlantı kopyalandı; takip ekleri çıkarıldı") }
            X::Forget => if let Some(s) = site { self.open(&format!("kizil:unut?u={}", enc(&s)), true, None) },
            X::Shot => {
                let p = self.proxy.clone();
                let asked = self.tabs[c].web.as_ref().map(|v| v.shot(move |r| drop(p.send_event(Msg::Shot(r, quiet)))));
                match asked {
                    Some(true) => {}
                    Some(false) => self.tell(if cfg!(windows) { "Bu sayfayı Chromium çiziyor. Görüntüsü için Windows + Shift + S'ye bas" } else { "Bu motorda ekran görüntüsü alınamıyor" }),
                    None => { let s = self.snap(c); self.save_shot(s, quiet) }
                }
            }
        }
    }
    /// Menüdeki "Sayfa araçları"
    pub(super) fn tools(&mut self) {
        let c = self.cur;
        let reading = self.tabs[c].url.starts_with("kizil:okuma");
        let x = |t: &str, x: X| (t.to_string(), Do::Extra(x));
        let mut items = vec![];
        if !self.tabs[c].own || reading { items.push(x(if reading { "Okuma modundan çık" } else { "Okuma modu" }, X::Read)) }
        if !self.tabs[c].own {
            items.extend([x(if self.night(c) { "Bu siteyi kendi renginde göster" } else { "Bu siteyi koyu göster" }, X::Dark), x("Ekran görüntüsü al", X::Shot), x("Temiz bağlantıyı kopyala", X::Link), ("Varsayılan tarayıcıda aç".into(), Do::Act(Act::Full)), x("Bu siteyi unut", X::Forget)]);
        }
        items.push(x("Tertemiz başla", X::Fresh));
        self.menu = Some(Menu::new((self.size().0 - 290.0, under() - 4.0), 280.0, Look::Plain, items));
    }
    /// Sonraki (ya da önceki) görünür sekme; kapalı duran gruplar atlanır
    pub(super) fn turn_tab(&mut self, back: bool) {
        let n = self.tabs.len();
        if let Some(i) = (1..n).map(|d| (self.cur + if back { n - d } else { d }) % n).find(|i| !self.tucked(*i)) { self.show(i) }
    }

    // ---- okuma modu ----

    /// Sayfanın yazısı geldi: kendi sayfamızda gösterilir. Yazı kaçışlanır, sayfadan hiçbir HTML alınmaz
    pub(super) fn article(&mut self, i: usize, title: String, l: Vec<(u8, String)>) {
        if self.ext.read.take_if(|r| *r == self.tabs[i].id).is_none() { return }
        let url = self.tabs[i].url.clone();
        if l.is_empty() || self.tabs[i].own { return self.tell("Bu sayfada okunacak uzun bir yazı bulunamadı") }
        let Ok(u) = Url::parse(&format!("kizil:okuma?u={}", enc(&url))) else { return };
        self.tabs[i].nav = Nav::New;
        self.send(i, Cmd::Own(u, reader(&url, &title, &l)));
    }

    // ---- koyu siteler ----

    /// Bu sekmedeki site koyulaştırılsın mı?
    pub(super) fn night(&self, i: usize) -> bool {
        let t = &self.tabs[i];
        let Some(u) = Url::parse(&t.url).ok().filter(|u| !t.own && u.scheme().starts_with("http")) else { return false };
        // Simülasyonun renkleri anlam taşır
        if web::sim(&u).is_some() { return false }
        site_of(&t.url).and_then(|s| self.s.v["koyu_site"][&s].as_bool()).unwrap_or_else(|| self.s.on("koyu", false))
    }
    pub(super) fn shade(&mut self, i: usize, s: Arc<Scene>) -> Arc<Scene> {
        let id = self.tabs[i].id;
        // Zaten koyu olan sayfaya dokunulmaz
        if !self.night(i) || hsl(s.back).2 < 0.4 { self.ext.night.remove(&id); return s }
        if self.ext.night.len() > 8 { let tabs = &self.tabs; self.ext.night.retain(|k, _| tabs.iter().any(|t| t.id == *k)) }
        let old = self.ext.night.remove(&id);
        let same = old.as_ref().filter(|n| Arc::ptr_eq(&n.from, &s.list) && n.back == s.back).map(|n| n.to.clone());
        let to = same.unwrap_or_else(|| Arc::new(darken(&s.list, s.back)));
        let (mut was, mut pics) = (old.map(|n| n.pics).unwrap_or_default(), HashMap::new());
        let mut shots = s.pics.shots.clone();
        // Çizim alanları ("tuval:") her karede değişir, onlara dokunulmaz
        for (k, v) in shots.iter_mut().filter(|(k, _)| !k.0.starts_with("tuval:")) {
            let n = was.remove(k).filter(|o| Arc::ptr_eq(&o.0, v)).unwrap_or_else(|| (v.clone(), lighten(&v.px, k.1 as usize).map_or(v.clone(), Arc::new)));
            *v = n.1.clone();
            pics.insert(k.clone(), n);
        }
        let new = Scene { list: to.clone(), pics: Pics { shots, arts: s.pics.arts.clone(), films: s.pics.films.clone(), frames: s.pics.frames.clone() }, links: s.links.clone(), h: s.h, w: s.w, k: s.k, back: ground(s.back), focus: s.focus, live: s.live, faces: s.faces.clone(), risky: s.risky, raw: s.raw };
        self.ext.night.insert(id, Night { from: s.list.clone(), back: s.back, to, pics });
        Arc::new(new)
    }
    /// Sistem motorundaki sayfa yüklenirken koyulaştırılır
    pub(super) fn shade_web(&self, i: usize) {
        if self.night(i) { if let Some(v) = &self.tabs[i].web { v.run(&NIGHT.replace("__ACIK__", "true")) } }
    }
    /// Ayar değişti: görünen sayfalar yeni renkleriyle yeniden çizilir
    pub(super) fn redark(&mut self) {
        for i in 0..self.tabs.len() {
            if let Some(v) = &self.tabs[i].web { v.run(&NIGHT.replace("__ACIK__", if self.night(i) { "true" } else { "false" })) }
            if self.seen(i) && self.tabs[i].tx.is_some() { self.hide(i); self.send(i, Cmd::Show(true)) }
        }
        self.paint();
    }

    // ---- ekran görüntüsü ----

    /// KızılFire sayfasının görünen bölümü
    fn snap(&mut self, i: usize) -> Option<(u32, u32, Vec<u8>)> {
        let (r, k, cw, ch) = (self.pane(i), self.k, self.cv.w, self.cv.h);
        self.tabs[i].scene.as_ref()?;
        let was = std::mem::replace(&mut self.cv, Canvas::new(cw, ch));
        self.ext.clean = true;
        self.draw_page(i);
        self.ext.clean = false;
        let cv = std::mem::replace(&mut self.cv, was);
        self.paint();
        let (x, y) = (((r.x * k).round() as usize).min(cw), ((r.y * k).round() as usize).min(ch));
        let (w, h) = (((r.w * k).round() as usize).min(cw - x), ((r.h * k).round() as usize).min(ch - y));
        if w == 0 || h == 0 { return None }
        Some((w as u32, h as u32, (y..y + h).flat_map(|y| &cv.px[y * cw + x..y * cw + x + w]).flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect()))
    }
    pub(super) fn save_shot(&mut self, p: Option<(u32, u32, Vec<u8>)>, quiet: bool) {
        let dir = store::downloads();
        let _ = std::fs::create_dir_all(&dir);
        let path = store::unused(&dir, "ekran-görüntüsü.png");
        let Some(i) = p.and_then(|(w, h, p)| image::RgbaImage::from_raw(w, h, p)) else { return self.tell("Ekran görüntüsü alınamadı") };
        if let Err(e) = i.save_with_format(&path, image::ImageFormat::Png) { return self.tell(format!("Ekran görüntüsü kaydedilemedi: {e}")) }
        let n = std::fs::metadata(&path).map_or(0, |m| m.len());
        let id = self.add_down(path, "", n, quiet, 0);
        self.end_down(id, Ok(n));
        self.tell("Ekran görüntüsü İndirilenler klasörüne kaydedildi");
    }

    // ---- uyuyan sekmeler ----

    fn awake(&self, i: usize) -> bool { self.tabs[i].tx.is_some() || self.tabs[i].web.is_some() }
    /// Sekme uyutulabilir mi? Yarım yazı, ses, indirme ve simülasyonun durumu kaybolmasın
    fn restful(&self, i: usize) -> bool {
        let t = &self.tabs[i];
        self.awake(i) && !self.seen(i) && !t.pin && !t.quiet && !t.posted && !t.typed && t.load >= 1.0 && t.url != HOME && !t.web.as_ref().is_some_and(|v| v.sound) && !self.loading(t.id) && !Url::parse(&t.url).is_ok_and(|u| busy(&u))
    }
    fn sleep(&mut self, i: usize) {
        let t = &mut self.tabs[i];
        t.back_to = Some(t.y);
        (t.web, t.tx, t.scene, t.sel, t.pid) = (None, None, None, None, 0);
        self.ext.night.remove(&t.id);
    }
    /// Süresi dolan sekmeleri uyutur; bellek sınırı aşıldıysa en eskisinden başlar
    pub(super) fn nap(&mut self) {
        let now = Instant::now();
        if self.ext.next.is_some_and(|t| t > now) { return }
        let mins = self.s.str("uyku", SLEEP).parse::<u64>().unwrap_or(0);
        let ram = self.s.str("ram", RAM).parse::<u64>().unwrap_or(0) << 30;
        let l: Vec<(usize, Duration)> = if mins == 0 && ram == 0 { vec![] } else { (0..self.tabs.len()).filter(|i| self.restful(*i)).map(|i| (i, now - self.tabs[i].used)).collect() };
        // Uyuyacak sekme yoksa saat de kurulmaz; ilk kez kuruluyorsa henüz bakılmaz
        let due = self.ext.next.take().is_some();
        if l.is_empty() { return }
        self.ext.next = Some(now + CHECK);
        if !due { return }
        let over = ram > 0 && kutu::family().iter().map(|p| p.1).sum::<u64>() > ram;
        let l = drowsy(&l, (mins > 0).then(|| Duration::from_secs(mins * 60)), over);
        if l.is_empty() { return }
        for i in l { self.sleep(i) }
        spare();
        // Boşalan bellek hemen görünmez; sınır için az sonra yeniden bakılır
        if over { self.ext.next = Some(now + Duration::from_secs(5)) }
        self.paint();
    }

    // ---- sayfalar ----

    /// Bu dosyanın `kizil:` sayfaları. `arg`: adresteki `u`, `yes`: kullanıcı onayladı
    pub(super) fn extra_page(&mut self, mut i: usize, u: &Url, arg: &str, yes: bool) {
        let html = match u.path() {
            // Geri dönünce ya da yeniden açılınca sayfanın kendisi yüklenir
            "okuma" => return if site_of(arg).is_some() { self.load(i, arg) } else { self.go(HOME) },
            "unut" => {
                let Some(s) = Some(arg.to_lowercase()).filter(|s| site_of(&format!("https://{s}/")).as_ref() == Some(s)) else { return self.tell("Site adı anlaşılamadı") };
                if yes {
                    self.tabs[i].nav = Nav::Same;
                    let id = self.tabs[i].id;
                    let n = self.forget(&s, id);
                    // Sitenin sekmeleri kapanınca bu sekmenin yeri değişmiş olabilir
                    let Some(now) = self.index(id) else { return };
                    i = now;
                    ask(&format!("{s} unutuldu"), &format!("<p>{n} çerez, sitenin bu bilgisayarda sakladıkları ve geçmişteki kayıtları silindi. Açık sekmeleri kapandı.</p><p>Yer imlerin, kayıtlı şifrelerin ve indirdiğin dosyalar duruyor.</p>"), "")
                } else {
                    ask(&format!("{s} unutulsun mu?"), "<p>Sitedeki oturumun kapanır. Çerezleri, bu bilgisayarda sakladıkları ve geçmişteki kayıtları silinir, açık sekmeleri kapanır.</p><p>Yer imlerin, kayıtlı şifrelerin ve indirdiğin dosyalar kalır. Öteki sitelere dokunulmaz.</p>", &format!("<a class=\"btn\" href=\"kizil:unut?u={}&amp;evet=1\">Siteyi unut</a>", enc(&s)))
                }
            }
            "tertemiz" => {
                if yes { return self.fresh(i) }
                ask("Tertemiz başlansın mı?", "<p>Bütün sekmeler kapanır; geçmiş, çerezler, açık oturumlar ve indirilenler listesi silinir. Geri alınamaz.</p><p>Yer imlerin, kayıtlı şifrelerin, sabitlediklerin, ayarların ve indirdiğin dosyalar kalır.</p>", "<a class=\"btn\" href=\"kizil:tertemiz?evet=1\">Tertemiz başla</a>")
            }
            p => {
                if p != "performans" { self.tabs[i].nav = Nav::Same }
                match p {
                    "uyut" => if let Some(n) = arg.parse().ok().and_then(|id| self.index(id)).filter(|n| !self.seen(*n)) { self.sleep(n) },
                    "uyut-hepsi" => for n in 0..self.tabs.len() { if self.restful(n) { self.sleep(n) } },
                    _ => {}
                }
                let html = self.performance(i);
                if let Ok(u) = Url::parse("kizil:performans") { self.send(i, Cmd::Own(u, html)) }
                return;
            }
        };
        self.send(i, Cmd::Own(u.clone(), html));
    }
    fn performance(&self, me: usize) -> String {
        let all = kutu::family();
        let own = all.first().map_or(0, |p| p.1);
        let mem: BTreeMap<u32, u64> = all.iter().skip(1).copied().collect();
        let total: u64 = all.iter().map(|p| p.1).sum();
        let mut rows: Vec<Row> = self.tabs.iter().enumerate().filter(|x| x.0 != me).map(|(i, t)| Row {
            id: t.id, name: if t.title.is_empty() { t.url.clone() } else { t.title.clone() }, bytes: mem.get(&t.pid).copied().filter(|_| t.pid != 0),
            state: if !self.awake(i) { "Uyuyor" } else if t.eng { web::NAME } else if t.pid == 0 { "Pencereyle birlikte" } else { crate::web::OWN }, can: self.awake(i) && !self.seen(i) && t.url != HOME,
        }).collect();
        let boxes: u64 = rows.iter().filter_map(|r| r.bytes).sum();
        rows.sort_by_key(|r| std::cmp::Reverse(r.bytes));
        let engine = self.tabs.iter().any(|t| t.web.is_some()).then(|| total.saturating_sub(own + boxes));
        performance(total, own, engine, &rows, self.s.str("ram", RAM).parse().unwrap_or(0))
    }
    /// Sitenin bıraktığı her şeyi siler; silinen çerez sayısını döndürür
    fn forget(&mut self, site: &str, me: u64) -> usize {
        let mut n = 0;
        for c in [&self.ctx, &self.qctx] {
            n += c.net.forget_site(site);
            if let Ok(mut m) = c.shelf.lock() { m.retain(|k, _| !shelf_of(k, site)) }
        }
        let mine: Vec<u64> = self.tabs.iter().filter(|t| t.id != me && (site_of(&t.url).as_deref() == Some(site) || t.url.strip_prefix("kizil:okuma?u=").is_some_and(|u| url::form_urlencoded::parse(format!("u={u}").as_bytes()).next().and_then(|q| site_of(&q.1)).as_deref() == Some(site)))).map(|t| t.id).collect();
        for t in &self.tabs { if let Some(v) = t.web.as_ref().filter(|v| site_of(&v.url()).as_deref() == Some(site)) { v.run("localStorage.clear();sessionStorage.clear();indexedDB.databases?.().then(l=>l.forEach(d=>indexedDB.deleteDatabase(d.name)));caches?.keys().then(l=>l.forEach(k=>caches.delete(k)))") } }
        // Sistem motorunun çerezleri açık bir görünümden silinir; yoksa ilk açılana kalır
        for quiet in [false, true] {
            match self.tabs.iter().filter(|t| t.quiet == quiet).find_map(|t| t.web.as_ref()) {
                Some(v) => n += v.forget(site),
                None if !quiet => {
                    if !self.s.v["unut"].is_array() { self.s.v["unut"] = json!([]) }
                    if let Some(l) = self.s.v["unut"].as_array_mut().filter(|l| !l.iter().any(|x| x == site)) { l.push(json!(site)) }
                }
                None => {}
            }
        }
        self.shut_all(&mine);
        self.closed.retain(|u| site_of(u).as_deref() != Some(site));
        if let Some(l) = self.s.v["visits"].as_array_mut() { l.retain(|x| x[0].as_str().and_then(site_of).as_deref() != Some(site)) }
        if let Some(m) = self.s.v["koyu_site"].as_object_mut() { m.remove(site); }
        self.s.set_engine(site, None);
        self.logins.save();
        self.keep();
        n
    }
    /// Sistem motorunda ilk sekme açıldı: bekleyen siteler unutulur
    pub(super) fn owed(&mut self, i: usize) {
        if self.tabs[i].quiet || !self.s.v["unut"].is_array() { return }
        let l = self.s.v["unut"].take();
        if let Some(v) = &self.tabs[i].web { for s in l.as_array().into_iter().flatten().filter_map(|s| s.as_str()) { v.forget(s); } }
        self.later();
    }
    /// Çerezleri, oturumları ve sitelerin sakladıklarını iki motorda da siler
    pub(super) fn wipe(&mut self) {
        for c in [&self.ctx, &self.qctx] { c.net.clear_cookies(); c.net.kept.clear(); if let Ok(mut m) = c.shelf.lock() { m.clear() } }
        self.logins.save();
        if let Some(v) = self.tabs.iter().filter(|t| t.quiet).find_map(|t| t.web.as_ref()) { v.wipe() }
        // Sistem motorunun profili ortaktır: açık bir görünüm yoksa ilk açılışta silinir
        match self.tabs.iter().filter(|t| !t.quiet).find_map(|t| t.web.as_ref()) { Some(v) => v.wipe(), None => { self.s.v["wipe"] = json!(true); self.s.save() } }
    }
    fn fresh(&mut self, i: usize) {
        let me = self.tabs[i].id;
        // Süren iş varsa sayfalar silinenleri geri yazabilir: önce uyurlar
        for n in 0..self.tabs.len() { if self.tabs[n].id != me && self.tabs[n].web.is_none() { self.sleep(n) } }
        self.wipe();
        let l: Vec<u64> = self.tabs.iter().filter(|t| t.id != me && !t.pin).map(|t| t.id).collect();
        self.shut_all(&l);
        for n in 0..self.tabs.len() { if self.tabs[n].id != me { self.sleep(n) } }
        self.closed.clear();
        self.downs.retain(|d| d.end.is_none());
        self.s.v["visits"] = json!([]);
        let Some(i) = self.index(me) else { return };
        let t = &mut self.tabs[i];
        t.hist.clear();
        (t.pos, t.nav) = (0, Nav::New);
        self.load(i, HOME);
        self.keep();
        self.tell("Tertemiz: geçmiş, çerezler ve açık oturumlar silindi");
    }
}

struct Row { id: u64, name: String, state: &'static str, bytes: Option<u64>, can: bool }

fn ask(head: &str, text: &str, yes: &str) -> String {
    let no = if yes.is_empty() { "<a class=\"btn\" href=\"kizil:baslat\">Başlangıç sayfası</a>" } else { "&nbsp; <a class=\"btn g\" href=\"kizil:baslat\">Vazgeç</a>" };
    own::shell(head, &format!("<div class=\"wrap\" style=\"max-width:640px;padding-top:80px\"><h1>{}</h1>{text}<p style=\"margin-top:24px\">{yes}{no}</p></div>", e(head)))
}

fn performance(total: u64, own: u64, engine: Option<u64>, rows: &[Row], limit: u64) -> String {
    let most = rows.iter().filter_map(|r| r.bytes).max().unwrap_or(1).max(1);
    let list: String = rows.iter().map(|r| format!("<div class=\"row\"><a class=\"t\">{}</a>{}<small class=\"n\">{}</small><small class=\"s\">{}</small><span class=\"u\">{}</span></div>",
        e(&r.name), r.bytes.map_or(String::new(), |b| format!("<span class=\"m\"><i style=\"width:{}px\"></i></span>", (b * 120 / most).max(2))), r.bytes.map_or("".into(), mb), r.state, if r.can { format!("<a href=\"kizil:uyut?u={}\">Uyut</a>", r.id) } else { String::new() })).collect();
    let part = |t: &str, v: String| format!("<div class=\"p\"><b>{v}</b><span>{t}</span></div>");
    let cap = if limit > 0 { format!("Bellek sınırın {limit} GB.") } else { "Bellek sınırı koymak istersen Ayarlar'dan seç.".into() };
    own::shell("Performans", &format!("<style>.ps{{display:flex;gap:12px;margin:18px 0;flex-wrap:wrap}}.p{{flex:1;min-width:170px;background:#17171f;border:1px solid #22222d;border-radius:12px;padding:14px 18px}}.p b{{display:block;font-size:24px;font-weight:600}}.p span{{color:#a9a9b8;font-size:13px}}.m{{width:120px;height:6px;border-radius:3px;background:#262632}}.m i{{display:block;height:6px;border-radius:3px;background:#ff3355}}.row small.n{{width:80px;text-align:right}}.row small.s{{width:130px}}.u{{width:40px}}</style>
<div class=\"wrap\"><h1>Performans</h1><p>Uyuyan sekme bellek kullanmaz, tıklayınca yeniden açılır. {cap}</p><div class=\"ps\">{}{}{}</div>
<p><a class=\"btn\" href=\"kizil:uyut-hepsi\">Arkadakilerin hepsini uyut</a> &nbsp; <a class=\"btn g\" href=\"kizil:performans\">Yenile</a> &nbsp; <a class=\"btn g\" href=\"kizil:ayarlar\">Ayarlar</a></p>{}</div>",
        part("Kızıl'ın kullandığı bellek", mb(total)), part("Pencere ve betiksiz sayfalar", mb(own)), engine.map_or(String::new(), |b| part(&format!("{} ile açık sayfalar", web::NAME), mb(b))), if list.is_empty() { list } else { format!("<h2>Öteki sekmeler</h2>{list}") }))
}

fn reader(url: &str, title: &str, l: &[(u8, String)]) -> String {
    let (mut body, mut open, mut words) = (String::new(), false, 0);
    for (k, t) in l {
        if (*k == dom::ITEM) != open { body += if open { "</ul>" } else { "<ul>" }; open = !open }
        if *k != dom::PICTURE { words += t.split_whitespace().count() }
        let t = e(t);
        body += &match *k { dom::HEAD => format!("<h2>{t}</h2>"), dom::SMALL => format!("<h3>{t}</h3>"), dom::ITEM => format!("<li>{t}</li>"), dom::QUOTE => format!("<blockquote>{t}</blockquote>"), dom::CODE => format!("<pre>{t}</pre>"), dom::PICTURE => format!("<img src=\"{t}\">"), _ => format!("<p>{t}</p>") };
    }
    if open { body += "</ul>" }
    let host = Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default();
    own::shell(if title.is_empty() { &host } else { title }, &format!("<style>article{{max-width:700px;margin:0 auto;padding:44px 24px 110px;font:19px/1.7 Georgia,'DejaVu Serif',serif}}article p,article li{{color:#dcdce6;margin:0 0 1em;font-size:19px}}article h1{{font-size:34px;line-height:1.25;margin:10px 0 22px}}article h2{{font-size:25px;line-height:1.3;margin:1.5em 0 .5em}}article h3{{font-size:21px;margin:1.4em 0 .4em}}article img{{max-width:100%;border-radius:10px;margin:8px 0 18px}}pre{{white-space:pre-wrap;background:#17171f;padding:14px 16px;border-radius:9px;font:15px/1.5 Consolas,'DejaVu Sans Mono',monospace}}blockquote{{margin:0 0 1em;padding-left:18px;border-left:3px solid #ff3355;color:#c4c4d0}}.by{{font:14px/1.5 'Segoe UI',system-ui,sans-serif;color:#8f8fa0}}</style>
<article><div class=\"by\">{} · yaklaşık {} dakika · <a href=\"{}\">Sayfanın aslı</a></div><h1>{}</h1>{body}</article>", e(&host), (words / 200).max(1), e(url), e(title)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_colours() {
        let l = |c| hsl(c).2;
        assert!(l(ground(Rgba(255, 255, 255, 255))) < 0.1 && l(ink(Rgba(0, 0, 0, 255))) > 0.85);
        // Koyu zemin ve açık yazı değişmez: koyu düğmenin beyaz yazısı okunur kalır
        assert_eq!((ground(Rgba(20, 30, 60, 200)), ink(Rgba(240, 240, 240, 255))), (Rgba(20, 30, 60, 200), Rgba(240, 240, 240, 255)));
        // Her zemin ve yazı çifti okunur kalır
        for g in (0..=255).step_by(15) { for t in (0..=255).step_by(15) { if (g as i32 - t as i32).abs() > 150 { let (a, b) = (l(ground(Rgba(g, g, g, 255))), l(ink(Rgba(t, t, t, 255)))); assert!(b - a > 0.3, "{g} {t} {a} {b}") } } }
        for c in [Rgba(255, 51, 85, 255), Rgba(12, 200, 90, 40), Rgba(1, 2, 3, 0)] { let b = rgb(hsl(c), c.3); assert!((b.0 as i32 - c.0 as i32).abs() < 3 && (b.1 as i32 - c.1 as i32).abs() < 3 && (b.2 as i32 - c.2 as i32).abs() < 3 && b.3 == c.3, "{c:?} {b:?}") }
        // Siyah simge aydınlanır, fotoğraf aydınlanmaz
        let icon: Vec<[u8; 4]> = (0..64).map(|i| if i % 2 == 0 { [0, 0, 0, 255] } else { [0; 4] }).collect();
        assert!(lighten(&icon, 8).is_some_and(|s| s.px[0][0] > 200 && s.px[1] == [0; 4]));
        assert!(lighten(&[[0, 0, 0, 255]; 64], 8).is_none() && lighten(&[[0; 4]; 64], 8).is_none());
    }
    #[test]
    fn links_lose_trackers() {
        for (a, b) in [("https://youtu.be/abc?si=XYZ", "https://youtu.be/abc"), ("https://www.youtube.com/watch?v=a&t=30s&si=X&pp=y", "https://www.youtube.com/watch?v=a&t=30s"), ("https://ornek.com/a?utm_source=x&id=5&fbclid=q", "https://ornek.com/a?id=5"), ("https://ornek.com/a?si=5", "https://ornek.com/a?si=5"), ("https://x.com/a/status/1?s=20&t=zz", "https://x.com/a/status/1")] { assert_eq!(tidy_link(a), b) }
    }
    #[test]
    fn storage_names() {
        assert!(shelf_of("https://www.ornek.com.tr", "ornek.com.tr") && shelf_of("7https://ornek.com:8080", "ornek.com") && shelf_of("https://baska.com|https://ornek.com", "ornek.com"));
        assert!(!shelf_of("https://ornek.com.tr", "ornek.com") && !shelf_of("https://ornek.com|https://baska.com", "ornek.com") && !shelf_of("", "ornek.com"));
    }
    #[test]
    fn videos_stay_awake() {
        let b = |u: &str| busy(&Url::parse(u).unwrap());
        assert!(b("https://www.youtube.com/watch?v=a") && b("https://www.youtube.com/shorts/a") && b("https://phet.colorado.edu/sims/a.html"));
        assert!(!b("https://www.youtube.com/") && !b("https://www.youtube.com/results?search_query=a") && !b("https://ornek.com/"));
    }
    #[test]
    fn who_sleeps() {
        let m = |n: u64| Duration::from_secs(n * 60);
        let l = [(1, m(5)), (2, m(90)), (4, m(61))];
        assert_eq!(drowsy(&l, Some(m(60)), false), [2, 4]);
        assert_eq!(drowsy(&l, None, true), [2]);
        assert!(drowsy(&[(1, m(1))], None, true).is_empty());
        assert!(drowsy(&l, None, false).is_empty() && drowsy(&l, Some(m(100)), false).is_empty() && drowsy(&[], Some(m(1)), true).is_empty());
    }
    #[test]
    fn article_is_found() {
        let long = "Bu paragraf okuma modunun asıl yazı saydığı kadar uzun bir cümleden oluşuyor. ".repeat(3);
        let d = crate::html::parse(&format!("<title>Site</title><nav><p>{long}</p></nav><div><h1>Başlık</h1><p>{long}<img src=a.png></p><h2>Alt</h2><ul><li>bir</li><li><p>iki</p></li></ul><aside><p>{long}</p></aside><p>{long}</p><img src=k.png width=20></div><footer><p>{long}</p></footer>"), false);
        let (t, l) = d.article();
        assert_eq!((t.as_str(), l.iter().map(|b| b.0).collect::<Vec<_>>()), ("Başlık", vec![dom::TEXT, dom::PICTURE, dom::HEAD, dom::ITEM, dom::TEXT, dom::TEXT]));
        assert!(crate::html::parse("<h1>Kısa</h1><p>Az yazı</p>", false).article().1.is_empty());
    }
    #[test]
    fn reader_escapes() {
        let h = reader("https://www.ornek.com/a?b=\"c", "<script>x</script>", &[(dom::TEXT, "<a href=\"kizil:tertemiz?evet=1\">".into()), (dom::ITEM, "bir".into()), (dom::ITEM, "iki".into()), (dom::PICTURE, "https://a.com/\"onerror=x".into())]);
        assert!(!h.contains("<script") && !h.contains("<a href=\"kizil:") && !h.contains("\"onerror") && h.contains("<ul><li>bir</li><li>iki</li></ul><img"));
    }
}
