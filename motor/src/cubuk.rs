// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Yer imleri çubuğu, sekmelerin sağındaki düğmeler ve menülerin görünüşü. `ui.rs`nin parçasıdır.
use super::*;
use kutu::family;
use std::sync::atomic::AtomicU32;

/// Yer imleri çubuğunun boyu; kapalıysa 0
static MARKS: AtomicU32 = AtomicU32::new(0);
pub(super) fn marks_h() -> f32 { MARKS.load(Relaxed) as f32 }
/// Araç çubuğunun altı: düğmelerin menüleri buradan açılır
pub(super) fn under() -> f32 { tabs_h() + BAR }

const BAND: f32 = 34.0;
/// Bir yer iminin yazısı en çok bu kadar yer kaplar
const NAME: f32 = 132.0;
/// Bellek bu aralıktan sık ölçülmez
const GAUGE: Duration = Duration::from_secs(5);
/// Menünün iç payı ve en büyük boyu
const PAD: f32 = 6.0;
const TALL: f32 = 680.0;

/// Menünün görünüşü: sıradan liste, son indirilenler, üç çizgili ana menü
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Look { Plain, Tray, Main, /** tarih, saat ve renk seçme: sütun sayısı */ Cal(u8) }

/// Boyut satırındaki düğmelerin ve yüzdenin eni
const STEP: f32 = 38.0;
const SHARE: f32 = 54.0;

/// Çubukta görünen yer imi sayısı, ölçülen bellek ve ölçüldüğü an
#[derive(Default)]
pub(super) struct Cubuk { marks: usize, bytes: u64, at: Option<Instant> }

impl Menu {
    pub(super) fn new(at: (f32, f32), w: f32, look: Look, items: Vec<(String, Do)>) -> Self {
        Menu { at, w, items, top: 0, look, pick: None, cal: None }
    }
    /// Satırların menü içindeki yerleri. Aynı satırda birden çok öğe durabilir
    pub(super) fn cells(&self) -> Vec<R> {
        let w = self.w.max(190.0) - PAD * 2.0;
        if let Look::Cal(n) = self.look { return takvim::cells(n.into(), self.items.len(), w).into_iter().map(|r| R::new(r.x + PAD, r.y + PAD, r.w, r.h)).collect() }
        let mut l = Vec::with_capacity(self.items.len());
        let (mut x, mut y) = (0.0, 0.0);
        for (i, (t, d)) in self.items.iter().enumerate() {
            // (en, boy, satırı bitirir mi)
            let (cw, ch, end) = match (self.look, d) {
                (_, Do::None) if t.is_empty() => (w, 9.0, true),
                (Look::Main, Do::Act(Act::New | Act::Quiet | Act::Split)) => ((w - 12.0) / 3.0, 66.0, matches!(d, Do::Act(Act::Split))),
                (Look::Main, Do::None) => (w - STEP * 3.0 - SHARE, 38.0, false),
                (Look::Main, Do::Zoom(z)) => (if *z == 1.0 && t.starts_with('%') { SHARE } else { STEP }, 38.0, false),
                (Look::Main, Do::Act(Act::Wide)) => (STEP, 38.0, true),
                (Look::Tray, Do::File(_)) => (w, 56.0, true),
                (Look::Tray, Do::None) if i > 0 => (w, 112.0, true),
                (Look::Tray, Do::None) => (w, 34.0, true),
                (Look::Tray, _) => ((w - 6.0) / 2.0, 38.0, matches!(d, Do::Act(Act::Folder))),
                _ => (w, 32.0, true),
            };
            l.push(R::new(PAD + x, PAD + y, cw, ch));
            // Kutuların arasında boşluk kalır, boyut düğmeleri bitişiktir
            x += cw + if ch == 66.0 || self.look == Look::Tray { 6.0 } else { 0.0 };
            if end { x = 0.0; y += ch + if ch == 66.0 { 4.0 } else { 0.0 } }
        }
        l
    }
    /// Görünen bölümün boyu (iç paylar hariç)
    fn view(&self, c: &[R], h: f32) -> f32 {
        c.last().map_or(0.0, |r| r.y + r.h - PAD).min(h - PAD * 2.0 - 12.0).min(TALL).max(40.0)
    }
    /// Kaydırılınca üstte kalan pay
    fn off(&self, c: &[R], view: f32) -> f32 {
        let all = c.last().map_or(0.0, |r| r.y + r.h - PAD);
        c.get(self.top).map_or(0.0, |r| r.y - PAD).min((all - view).max(0.0))
    }
    /// Bir satır aşağı ya da yukarı kaydırır
    pub(super) fn roll(&mut self, down: bool, h: f32) {
        let c = self.cells();
        let view = self.view(&c, h);
        let now = self.off(&c, view);
        let y = |r: &R| r.y - PAD;
        self.top = if down { (0..c.len()).find(|i| y(&c[*i]) > now + 0.5).unwrap_or(self.top) } else { (0..c.len()).rev().find(|i| y(&c[*i]) < now - 0.5).unwrap_or(0) };
        // Sona gelindiyse sıra da orada kalır, geri dönüş beklemez
        while self.top > 0 && y(&c[self.top - 1]) >= self.off(&c, view) - 0.5 { self.top -= 1 }
    }
    /// `i` numaralı satırı görünür yapar
    pub(super) fn reveal(&mut self, i: usize, h: f32) {
        let c = self.cells();
        let Some(r) = c.get(i) else { return };
        let view = self.view(&c, h);
        if r.y - PAD < self.off(&c, view) { self.top = i }
        while r.y - PAD + r.h > self.off(&c, view) + view + 0.5 && self.top + 1 < c.len() { self.top += 1 }
    }
    /// Klavyeyle sonraki seçilebilir satır
    pub(super) fn step(&mut self, back: bool, h: f32) {
        let n = self.items.len();
        let can = |i: &usize| !matches!(self.items[*i].1, Do::None);
        let from = self.pick.unwrap_or(if back { 0 } else { n - 1 });
        if let Some(i) = (1..=n).map(|d| (from + if back { n - d } else { d }) % n).find(can) { self.pick = Some(i); self.reveal(i, h) }
    }
}
pub(super) fn menu_at(m: &Menu, w: f32, h: f32) -> R {
    let (mw, mh) = (m.w.max(190.0), m.view(&m.cells(), h) + PAD * 2.0);
    R::new(m.at.0.min(w - mw - 6.0).max(4.0), if m.at.1 + mh > h { (h - mh - 6.0).max(4.0) } else { m.at.1 }, mw, mh)
}

/// Satırın simgesi ve kısayolu. `^`: Ctrl (macOS'ta Cmd)
fn face(d: &Do) -> (&'static str, &'static str) {
    match d {
        Do::Act(a) => match a {
            Act::New => ("arti", "^+T"), Act::Quiet => ("gizli", "^+Shift+N"), Act::Split => ("yan", "^+Shift+Y"), Act::Tools => ("araclar", ""), Act::Wide => ("tam", "F11"), Act::Full => ("tam", ""), Act::Back => ("geri", ""), Act::Reload => ("yenile", "^+R"), Act::Update => ("indir", ""), Act::Folder => ("klasor", ""), Act::Shut(_) => ("kapat", "^+W"), Act::Engine => ("motor", ""), Act::Band => ("cubuk", "^+Shift+B"), _ => ("", ""),
        },
        Do::Own(u) => match *u {
            "kizil:yerimleri" => ("yildiz", if cfg!(target_os = "macos") { "" } else { "^+B" }), "kizil:gecmis" => ("saat", if cfg!(target_os = "macos") { "" } else { "^+H" }), "kizil:indirilenler" => ("indir", "^+J"), "kizil:sifreler" => ("anahtar", ""), "kizil:aktar" => ("aktar", ""), "kizil:eklentiler" => ("eklenti", ""), "kizil:temalar" => ("renk", ""), "kizil:performans" => ("gosterge", ""), "kizil:ayarlar" => ("ayar", ""), "kizil:kilavuz" => ("kitap", ""), "kizil:hakkinda" => ("bilgi", ""), _ => ("", ""),
        },
        Do::Extra(x) => match x {
            X::Seek => ("ara", "^+Shift+A"), X::Read => ("kitap", "F9"), X::Dark => ("ay", ""), X::Shot => ("kamera", "^+Shift+S"), X::Link => ("kopya", ""), X::Forget => ("cop", ""), X::Fresh => ("supurge", ""),
        },
        Do::Reopen => ("gerial", "^+Shift+T"),
        Do::Find => ("bul", "^+F"),
        Do::Fluid(None) => ("ydkos", ""),
        Do::Restart => ("yenile", ""),
        Do::Copy(_) | Do::CopySel => ("kopya", ""),
        Do::Open(..) | Do::Site(_, true) => ("arti", ""),
        Do::Keep(_) | Do::Unpin(_) => ("igne", ""),
        Do::Unmark(_) => ("yildiz", ""),
        Do::Love(_) => ("kalp", ""),
        Do::Beside(_) => ("yan", ""),
        Do::Group(g) => match g { G::New(_) | G::Put(..) | G::Out(_) | G::Fold(_) | G::Free(_) => ("grup", ""), G::Copy(_) => ("kopya", ""), G::Only(_) | G::Close(_) => ("kapat", ""), G::Turn => ("dikey", ""), G::Colors(_) => ("renk", ""), G::Name(_) => ("kalem", ""), _ => ("", "") },
        _ => ("", ""),
    }
}
/// Eklentiler düğmesinin payı: geniş pencerede adı da yazar; dar pencerede yalnızca menüdeki satırı kalır
pub(super) fn ext(w: f32) -> f32 {
    if w > 1120.0 { 142.0 } else if w > 560.0 { 34.0 } else { 0.0 }
}
/// Üst üste menü açan satırlar
fn deeper(d: &Do) -> bool {
    matches!(d, Do::Act(Act::Tools) | Do::Fluid(None))
}
fn keycap(k: &str) -> String {
    k.replace('^', if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" })
}
/// Yer iminde simge yoksa alan adının ilk harfi, siteye göre değişmeyen bir renkle
fn badge(h: &str) -> Rgba {
    const C: [(u8, u8, u8); 6] = [(196, 62, 84), (190, 104, 40), (58, 118, 196), (30, 140, 110), (168, 72, 128), (92, 96, 190)];
    let c = C[h.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % C.len()];
    Rgba(c.0, c.1, c.2, 255)
}

impl App {
    /// Çubuğun açık olup olmadığını ayardan ve pencerenin boyundan kurar
    pub(super) fn shelve(&self) {
        MARKS.store(if self.s.on("cubuk", true) && self.size().1 > 420.0 { BAND as u32 } else { 0 }, Relaxed);
    }
    pub(super) fn turn_band(&mut self) {
        let on = !self.s.on("cubuk", true);
        self.s.v["cubuk"] = json!(on);
        self.s.save();
        self.fit();
        self.tell(if on { "Yer imleri çubuğu açık" } else { "Yer imleri çubuğu kapalı. Üç çizgili menüden geri açabilirsin" });
    }
    /// Yapboz düğmesi: eklentilerin sayfasını açar
    pub(super) fn draw_ext(&mut self, w: f32) {
        if ext(w) == 0.0 { return }
        if ext(w) > 40.0 {
            let q = R::new(w - 76.0 - ext(w) + 2.0, tabs_h() + 7.0, ext(w) - 6.0, 32.0);
            let over = q.has(self.mouse.0, self.mouse.1) && self.menu.is_none();
            self.rect(q, if over { line() } else { field() }, 9.0);
            self.icon("eklenti", q.x + 16.0, q.y + 16.0, 19.0, ink(), false);
            self.label(R::new(q.x + 29.0, q.y, 76.0, q.h), "Eklentiler", 12.5, 600, ink(), false);
            let b = R::new(q.x + q.w - 29.0, q.y + 9.5, 25.0, 13.0);
            self.rect(b, dusk(0.42), 4.0);
            self.label(b, "BETA", 8.0, 700, ink(), true);
            self.hot.push((q, Act::Ext));
            return;
        }
        let r = R::new(w - 108.0, tabs_h() + 7.0, 32.0, 32.0);
        self.button(r, "eklenti", Act::Ext, true);
        let b = R::new(r.x + 3.0, r.y + 23.0, 26.0, 10.0);
        self.rect(b, dusk(0.42), 4.0);
        self.label(b, "BETA", 7.5, 700, ink(), true);
    }
    /// Site simgesi; bilinmiyorsa alan adının ilk harfi
    pub(super) fn draw_site(&mut self, u: &str, name: &str, x: f32, y: f32, size: f32) {
        let h = raf::site_of(u);
        match self.shelf.pics.get(&h) {
            Some(p) => {
                let d = (size * self.k).round() as u32;
                let s = shrink(p, page::ICON, d);
                self.stamp(&s, d, x * self.k, y * self.k);
            }
            None => {
                let c: String = h.chars().next().or(name.chars().next()).unwrap_or('?').to_uppercase().collect();
                self.rect(R::new(x, y, size, size), badge(&h), size * 0.28);
                self.label(R::new(x, y, size, size), &c, size * 0.66, 700, Rgba(236, 236, 242, 255), true);
            }
        }
    }
    /// Araç çubuğunun altındaki yer imleri
    pub(super) fn draw_marks(&mut self, w: f32) {
        self.cub.marks = 0;
        if marks_h() == 0.0 { return }
        let (y, (mx, my), free) = (under(), self.mouse, self.menu.is_none());
        let r = R::new(0.0, y, w, marks_h());
        if self.cam.has() { self.ground(R::new(r.x, r.y, r.w, r.h), true, panel()); self.rect(r, hush(panel()), 0.0) } else { self.rect(r, panel(), 0.0) }
        let l = self.s.marks();
        let (h, top) = (26.0, y + 2.0);
        if l.is_empty() {
            self.icon("yildiz", 22.0, top + h / 2.0, 16.0, dim(), false);
            let used = self.label(R::new(38.0, top, (w - 250.0).max(60.0), h), "Yer imlerin burada durur. Eklemek için bir site açıkken yıldıza bas.", 12.5, 400, dim(), false);
            let q = R::new(38.0 + used + 12.0, top, 176.0, h);
            if q.x + q.w < w {
                self.rect(q, if q.has(mx, my) && free { line() } else { field() }, 8.0);
                self.label(q, "Başka tarayıcıdan aktar", 12.5, 600, ink(), true);
                self.hot.push((q, Act::Bring));
            }
            return;
        }
        let f = self.sh.pick(&"system-ui".into(), 400, false);
        let mut x = 8.0;
        for (i, (u, name, love)) in l.iter().enumerate() {
            let t = if name.trim().is_empty() { raf::site_of(u) } else { name.trim().to_string() };
            let tw = self.sh.width(f, 12.5, 0.0, &t).min(NAME);
            let q = R::new(x, top, tw + 38.0, h);
            // Son yer, sığmayanları açan oka kalır
            if q.x + q.w > w - if i + 1 < l.len() { 42.0 } else { 8.0 } { break }
            let over = q.has(mx, my) && free;
            if over { self.rect(q, line(), 8.0) }
            self.draw_site(u, &t, q.x + 8.0, q.y + 5.0, 16.0);
            if *love { self.icon("kalp", q.x + 24.0, q.y + 20.0, 11.0, red(), true) }
            self.label(R::new(q.x + 30.0, q.y, tw + 1.0, q.h), &t, 12.5, 400, if over { ink() } else { shade(Rgba(196, 196, 210, 255)) }, false);
            self.hot.push((q, Act::Mark(i)));
            x += q.w + 2.0;
            self.cub.marks = i + 1;
        }
        if self.cub.marks < l.len() { self.button(R::new(w - 38.0, top - 1.0, 30.0, 28.0), "asagi", Act::Marks, true) }
    }
    /// Çubuğa sığmayan yer imleri
    pub(super) fn more_marks(&mut self) {
        let l: Vec<_> = self.s.marks().into_iter().skip(self.cub.marks).map(|(u, t, _)| (if t.trim().is_empty() { raf::site_of(&u) } else { t }, Do::Site(u, false))).collect();
        self.menu = Some(Menu::new((self.size().0 - 290.0, top_h() - 2.0), 280.0, Look::Plain, l));
    }
    pub(super) fn mark_menu(&mut self, i: usize, at: (f32, f32)) {
        let Some((u, _, love)) = self.s.marks().get(i).cloned() else { return };
        self.menu = Some(Menu::new(at, 250.0, Look::Plain, vec![
            ("Yeni sekmede aç".into(), Do::Site(u.clone(), true)), ("Adresini kopyala".into(), Do::Copy(u.clone())), (if love { "Favorilerden çıkar" } else { "Favorilere ekle" }.into(), Do::Love(u.clone())), ("Yer imlerinden sil".into(), Do::Unmark(u)), (String::new(), Do::None), ("Bütün yer imleri".into(), Do::Own("kizil:yerimleri")), ("Çubuğu gizle".into(), Do::Act(Act::Band)),
        ]));
    }

    // ---- sekmelerin sağı ----

    /// Sekmelerin sağında düğmelere ayrılan yer; sekmeler soldaysa ya da pencere darsa yoktur
    pub(super) fn wing(w: f32) -> f32 {
        if side() > 0.0 || w < 620.0 { 0.0 } else if w < 900.0 { 74.0 } else { 170.0 }
    }
    pub(super) fn draw_wing(&mut self, w: f32) {
        let room = Self::wing(w);
        if room == 0.0 { return }
        self.button(R::new(w - 36.0, 7.0, 28.0, 28.0), "sekmeler", Act::Tabs, true);
        self.button(R::new(w - 68.0, 7.0, 28.0, 28.0), "gizli", Act::Quiet, true);
        if room < 100.0 { return }
        if self.cub.at.is_none_or(|t| t.elapsed() > GAUGE) {
            self.cub.at = Some(Instant::now());
            let p = self.proxy.clone();
            // Açılan sayfanın belleği birkaç saniyede yerine oturur: az sonra bir kez daha bakılır
            self.ctx.rt.spawn(async move {
                for wait in [0, 4] {
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                    if let Ok(n) = tokio::task::spawn_blocking(|| family().iter().map(|p| p.1).sum()).await { let _ = p.send_event(Msg::Memory(n)); }
                }
            });
        }
        let n = self.cub.bytes;
        if n == 0 { return }
        let q = R::new(w - 164.0, 8.0, 90.0, 26.0);
        let over = q.has(self.mouse.0, self.mouse.1) && self.menu.is_none();
        let top = self.s.str("ram", crate::ui::RAM).parse::<u64>().unwrap_or(0) << 30;
        self.rect(q, if over { line() } else { field() }, 13.0);
        self.icon("gosterge", q.x + 16.0, q.y + 13.5, 17.0, if top > 0 && n > top { red() } else { dim() }, false);
        self.label(R::new(q.x + 29.0, q.y, q.w - 36.0, q.h), &if n >= 1 << 30 { format!("{:.1} GB", n as f64 / 1073741824.0) } else { format!("{} MB", n >> 20) }, 12.0, 600, if over { ink() } else { shade(Rgba(196, 196, 210, 255)) }, false);
        self.hot.push((q, Act::Memory));
    }
    /// Ölçülen bellek geldi; yazı değişmediyse yeniden çizilmez
    pub(super) fn weigh(&mut self, n: u64) {
        let was = std::mem::replace(&mut self.cub.bytes, n);
        if was >> 20 != n >> 20 { self.bar_only() }
    }

    // ---- menüler ----

    pub(super) fn main_menu(&mut self) {
        let z = self.tabs[self.cur].zoom;
        let line = || (String::new(), Do::None);
        let own = |t: &str, u: &'static str| (t.to_string(), Do::Own(u));
        let mut l = match &self.news {
            Some(News::Offer(v)) => vec![(format!("Güncelle: {v}"), Do::Act(Act::Update))],
            Some(News::Ready(v)) => vec![(format!("Yeniden başlat: {v} hazır"), Do::Restart)],
            Some(News::Manual(v)) => vec![(format!("Yeni sürümü indir: {v}"), Do::Act(Act::Update))],
            _ => vec![],
        };
        l.extend([
            ("Yeni sekme".into(), Do::Act(Act::New)), ("Yeni gizli sekme".into(), Do::Act(Act::Quiet)), (if self.mate().is_some() { "Tek sayfa" } else { "Yan yana" }.into(), Do::Act(Act::Split)),
            ("Kapatılan sekmeyi aç".into(), Do::Reopen), ("Sekmelerde ara".into(), Do::Extra(X::Seek)), line(),
            own("Yer imleri", "kizil:yerimleri"), (if self.s.on("cubuk", true) { "Yer imleri çubuğunu gizle" } else { "Yer imleri çubuğunu göster" }.into(), Do::Act(Act::Band)), own("Geçmiş", "kizil:gecmis"), own("İndirilenler", "kizil:indirilenler"), own("Kayıtlı şifreler", "kizil:sifreler"), own("Başka tarayıcıdan aktar", "kizil:aktar"), line(),
            ("Sayfanın boyutu".into(), Do::None), ("Uzaklaştır".into(), Do::Zoom(z / 1.1)), (format!("%{:.0}", z * 100.0), Do::Zoom(1.0)), ("Yakınlaştır".into(), Do::Zoom(z * 1.1)), ("Tam ekran".into(), Do::Act(Act::Wide)),
            ("Sayfada bul".into(), Do::Find), ("Sayfa araçları".into(), Do::Act(Act::Tools)), ("YDKOS ve video kalitesi".into(), Do::Fluid(None)), own("Eklentiler", "kizil:eklentiler"), line(),
            own("Performans", "kizil:performans"), own("Temalar", "kizil:temalar"), own("Ayarlar", "kizil:ayarlar"), own("Kılavuz", "kizil:kilavuz"), (format!("{} hakkında", surum::version()), Do::Own("kizil:hakkinda")),
        ]);
        self.menu = Some(Menu::new((self.size().0 - 346.0, under() - 4.0), 336.0, Look::Main, l));
    }
    /// Boyut düğmesine basılınca menü açık kalır, yüzdesi yenilenir
    pub(super) fn zoom_kept(&mut self, z: f32, top: usize) {
        self.zoom(z);
        self.say = None;
        self.main_menu();
        if let Some(m) = &mut self.menu { m.top = top }
    }
    pub(super) fn draw_menu(&mut self, w: f32, h: f32) {
        let Some(m) = &self.menu else { return };
        let (at, look, pick, k) = (menu_at(m, w, h), m.look, m.pick, self.k);
        let cells = m.cells();
        let view = m.view(&cells, h);
        let off = m.off(&cells, view);
        let all = cells.last().map_or(0.0, |r| r.y + r.h - PAD);
        let items = m.items.clone();
        // Simgesi olan satır varsa bütün yazılar aynı hizadan başlar
        let gutter = if items.iter().any(|x| !face(&x.1).0.is_empty()) { 38.0 } else { 12.0 };
        self.hot.clear();
        self.fx.cover(&R::new(at.x * k, at.y * k, at.w * k, at.h * k));
        if !tema::with(|t| t.glassy()) { for (d, a) in [(5.0, 26), (3.0, 34), (1.0, 46)] { self.rect(R::new(at.x - d, at.y - d + 2.0, at.w + d * 2.0, at.h + d * 2.0), Rgba(0, 0, 0, a), 11.0 + d) } }
        self.sheet(0, R::new(at.x, at.y, at.w, at.h), 12.0, shade(Rgba(25, 25, 34, 255)));
        let clip = R::new(at.x, at.y + PAD, at.w, view);
        self.cv.push(R::new(clip.x * k, clip.y * k, clip.w * k, clip.h * k), [0.0; 4]);
        for (i, ((t, d), c)) in items.iter().zip(&cells).enumerate() {
            let q = R::new(at.x + c.x, at.y + c.y - off, c.w, c.h);
            if q.y + q.h <= clip.y || q.y >= clip.y + clip.h { continue }
            let first = self.hot.len();
            self.draw_item(q, i, t, d, look, pick == Some(i), gutter);
            for h in &mut self.hot[first..] { h.0 = h.0.and(&clip) }
        }
        self.cv.pop();
        if all > view + 0.5 {
            let l = (view * view / all).max(24.0);
            self.rect(R::new(at.x + at.w - 5.0, clip.y + (view - l) * off / (all - view), 3.0, l), Rgba(130, 130, 150, 170), 1.5);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn draw_item(&mut self, q: R, i: usize, t: &str, d: &Do, look: Look, pick: bool, gutter: f32) {
        if let Look::Cal(n) = look { return self.draw_day(q, i, t, d, n.into(), pick) }
        let dead = matches!(d, Do::None);
        if dead && t.is_empty() { return self.rect(R::new(q.x + 6.0, q.y + 4.0, q.w - 12.0, 1.0), line(), 0.0) }
        if look == Look::Tray { return self.draw_tray(q, i, t, d, pick) }
        // Boyut satırının ve seçenek kümelerinin adı
        if dead { let (size, weight, c) = if look == Look::Main { (13.5, 400, ink()) } else { (12.5, 700, dim()) }; self.label(R::new(q.x + 12.0, q.y, q.w - 14.0, q.h), t, size, weight, c, false); return }
        self.hot.push((q, Act::Pick(i)));
        let over = pick || q.has(self.mouse.0, self.mouse.1);
        let (icon, key) = face(d);
        let tone = if over { red() } else { shade(Rgba(178, 178, 194, 255)) };
        if look == Look::Main {
            if let Do::Act(Act::New | Act::Quiet | Act::Split) = d {
                self.rect(q, if over { dusk(0.26) } else { field() }, 10.0);
                self.icon(icon, q.x + q.w / 2.0, q.y + 23.0, 24.0, if matches!(d, Do::Act(Act::Quiet)) { VIOLET } else if over { red() } else { ink() }, false);
                self.label(R::new(q.x + 4.0, q.y + 40.0, q.w - 8.0, 18.0), t, 12.0, 600, ink(), true);
                return;
            }
            if let Do::Zoom(_) | Do::Act(Act::Wide) = d {
                let b = R::new(q.x + 2.0, q.y + 4.0, q.w - 4.0, q.h - 8.0);
                self.rect(b, if over { dusk(0.26) } else { field() }, 8.0);
                match (t.starts_with('%'), d) {
                    (true, _) => { self.label(b, t, 13.0, 600, ink(), true); }
                    (_, Do::Act(_)) => self.icon("tamekran", b.x + b.w / 2.0, b.y + b.h / 2.0, 18.0, ink(), false),
                    _ => self.icon(if t == "Yakınlaştır" { "arti" } else { "eksi" }, b.x + b.w / 2.0, b.y + b.h / 2.0, 18.0, ink(), false),
                }
                return;
            }
        }
        // Bekleyen güncelleme menünün en üstünde renkli durur
        let news = matches!(d, Do::Act(Act::Update) | Do::Restart);
        if news { self.rect(R::new(q.x, q.y, q.w, q.h - 3.0), if over { red() } else { dusk(0.42) }, 8.0) } else if over { self.rect(q, dusk(0.2), 8.0) }
        if !icon.is_empty() { self.icon(icon, q.x + 20.0, q.y + q.h / 2.0 - if news { 1.5 } else { 0.0 }, 18.0, if news { if over { on_red() } else { ink() } } else { tone }, false) }
        let mut room = q.w - gutter - 10.0;
        if matches!(d, Do::Own("kizil:eklentiler")) {
            let b = R::new(q.x + q.w - 52.0, q.y + q.h / 2.0 - 8.0, 40.0, 16.0);
            self.rect(b, dusk(0.42), 5.0);
            self.label(b, "BETA", 9.5, 700, ink(), true);
            room -= 50.0;
        }
        if deeper(d) && look == Look::Main { self.icon("ileri", q.x + q.w - 15.0, q.y + q.h / 2.0, 15.0, dim(), false); room -= 20.0 } else if !key.is_empty() {
            let key = keycap(key);
            let f = self.sh.pick(&"system-ui".into(), 400, false);
            let (kw, tw) = (self.sh.width(f, 11.5, 0.0, &key), self.sh.width(f, 13.5, 0.0, t));
            // Dar menüde yazı kısalmasın diye kısayol gizlenir
            if tw + kw + 14.0 <= room { self.label(R::new(q.x + q.w - 12.0 - kw, q.y, kw + 1.0, q.h), &key, 11.5, 400, dim(), false); }
        }
        self.label(R::new(q.x + gutter, q.y - if news { 1.5 } else { 0.0 }, room, q.h), t, 13.5, if news { 600 } else { 400 }, ink(), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plain(n: usize) -> Menu { Menu::new((0.0, 0.0), 200.0, Look::Plain, (0..n).map(|i| (i.to_string(), if i == 0 { Do::None } else { Do::Find })).collect()) }

    #[test]
    fn menu_scrolls_to_both_ends() {
        let mut m = plain(40);
        let h = 400.0;
        for _ in 0..60 { m.roll(true, h) }
        let (c, v) = (m.cells(), m.view(&m.cells(), h));
        let last = c.last().unwrap();
        assert!((m.off(&c, v) + v - (last.y + last.h - PAD)).abs() < 0.5);
        // Sondan dönüşte ilk çevirme hemen kaydırır
        let was = m.off(&c, v);
        m.roll(false, h);
        assert!(m.off(&c, v) < was);
        for _ in 0..60 { m.roll(false, h) }
        assert_eq!(m.off(&c, v), 0.0);
        // Hepsi sığıyorsa kaymaz
        let mut s = plain(4);
        s.roll(true, h);
        assert_eq!(s.off(&s.cells(), s.view(&s.cells(), h)), 0.0);
    }
    #[test]
    fn picked_row_is_visible() {
        for i in [0, 7, 25, 39] {
            let mut m = plain(40);
            m.reveal(i, 400.0);
            let (c, v) = (m.cells(), m.view(&m.cells(), 400.0));
            let o = m.off(&c, v);
            assert!(c[i].y - PAD >= o - 0.5 && c[i].y - PAD + c[i].h <= o + v + 0.5, "{i}");
        }
    }
    #[test]
    fn keyboard_skips_headings() {
        let mut m = plain(4);
        m.step(false, 400.0);
        assert_eq!(m.pick, Some(1));
        m.step(true, 400.0);
        assert_eq!(m.pick, Some(3));
        let mut e = Menu::new((0.0, 0.0), 200.0, Look::Plain, vec![("boş".into(), Do::None)]);
        e.step(false, 400.0);
        assert_eq!(e.pick, None);
    }
}
