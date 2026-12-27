// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! İndirilenler listesi, sabitlenen sekmeler ve araç çubuğuna sabitlenen siteler. `ui.rs`nin parçasıdır.
use super::*;

/// Listede en çok bu kadar kayıt tutulur
const KEPT: usize = 200;
/// Araç çubuğundaki listede görünen dosya
const TRAY: usize = 6;
/// Araç çubuğundaki bir site simgesinin genişliği
const SLOT: f32 = 34.0;
/// Sabitlenmiş sekmenin genişliği
pub(super) const PINNED: f32 = 44.0;

pub(super) struct Down {
    pub id: u64,
    pub name: String,
    pub path: PathBuf,
    /// Dosyanın geldiği site
    pub host: String,
    /// Sistem motorunun indirdiği dosyada: isteğin adresi
    pub from: String,
    pub got: u64,
    pub size: u64,
    pub end: Option<Result<u64, String>>,
    pub quiet: bool,
    /// Sistem motorunun indirdiği dosyada: hangi sekmeden
    pub tab: u64,
    /// Bizim indirdiğimiz dosyada: durdurulabilir iş
    pub task: Option<tokio::task::JoinHandle<()>>,
    /// Dosya artık yerinde değil
    pub gone: bool,
}
impl Down {
    pub fn new(id: u64, path: PathBuf, host: String) -> Self {
        Down { id, name: path.file_name().unwrap_or_default().to_string_lossy().into(), path, host, from: String::new(), got: 0, size: 0, end: None, quiet: false, tab: 0, task: None, gone: false }
    }
    pub fn done(&self) -> bool {
        matches!(self.end, Some(Ok(_)))
    }
    pub fn part(&self) -> PathBuf {
        self.path.with_file_name(format!("{}.yarim", self.name))
    }
    /// Bitmiş payı; boyu bilinmiyorsa yok
    fn share(&self) -> Option<f32> {
        (self.size > 0).then(|| (self.got as f32 / self.size as f32).min(1.0))
    }
    fn state(&self) -> String {
        let site = if self.host.is_empty() { String::new() } else { format!(" · {}", self.host) };
        match &self.end {
            None => match self.share() {
                Some(p) => format!("%{:.0} · {} / {}", (p * 100.0).floor(), mb(self.got), mb(self.size)),
                None if self.got > 0 => format!("{} indi", mb(self.got)),
                None => format!("İniyor…{site}"),
            },
            Some(Ok(_)) if self.gone => "Dosya silinmiş ya da taşınmış".into(),
            Some(Ok(n)) => format!("{}{site}", mb(*n)),
            Some(Err(e)) if e == HALTED => "Durduruldu".into(),
            Some(Err(e)) => format!("İndirilemedi: {e}"),
        }
    }
}

/// Tıklanınca doğrudan açılabilen dosya türleri. Program çalıştırabilen ya da tanınmayan dosya açılmaz, klasörde gösterilir.
fn opens(n: &str) -> bool {
    let Some((_, x)) = n.rsplit_once('.') else { return false };
    ["pdf", "txt", "csv", "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "mp3", "m4a", "ogg", "wav", "flac", "mp4", "mkv", "webm", "mov", "avi", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "zip", "rar", "7z"].contains(&x.to_ascii_lowercase().as_str())
}
fn open_file(p: &std::path::Path) -> bool {
    use std::process::Command;
    if cfg!(windows) { Command::new("explorer").arg(p).spawn() } else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(p).spawn() }.is_ok()
}
fn site_of(u: &str) -> String {
    Url::parse(u).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()
}

/// Site simgesi ayar dosyasında PNG olarak (onaltılık yazıyla) durur
fn pack(p: &[[u8; 4]]) -> Option<String> {
    let n = page::ICON;
    let i = image::RgbaImage::from_raw(n, n, p.iter().flatten().copied().collect())?;
    let mut b = vec![];
    i.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).ok()?;
    Some(b.iter().map(|b| format!("{b:02x}")).collect())
}
fn unpack(s: &str) -> Option<Vec<[u8; 4]>> {
    let b: Vec<u8> = s.as_bytes().chunks(2).map(|c| std::str::from_utf8(c).ok().and_then(|c| u8::from_str_radix(c, 16).ok())).collect::<Option<_>>()?;
    let i = image::load_from_memory_with_format(&b, image::ImageFormat::Png).ok().filter(|i| i.width() == page::ICON && i.height() == page::ICON)?;
    Some(i.into_rgba8().pixels().map(|p| p.0).collect())
}

/// `n` siteden kaçının simgesi `space` genişliğe sığar; sığmayanlar varsa son yer oka kalır: (simge, ok var mı)
fn fits(n: usize, space: f32) -> (usize, bool) {
    let most = (space.max(0.0) / SLOT) as usize;
    if n <= most { (n, false) } else if most == 0 { (0, false) } else { (most - 1, true) }
}

#[derive(Default)]
pub(super) struct Shelf {
    next: u64,
    /// Biten dosya var ve liste henüz açılmadı
    news: bool,
    /// Sabitlenen sitelerin simgeleri
    pics: HashMap<String, Vec<[u8; 4]>>,
}

impl App {
    // ---- indirilenler ----

    /// Önceki açılışlarda indirilenleri ve site simgelerini okur
    pub(super) fn recall(&mut self) {
        for x in self.s.v["downs"].as_array().into_iter().flatten() {
            let (Some(p), Some(n)) = (x[0].as_str(), x[1].as_u64()) else { continue };
            self.shelf.next += 1;
            let mut d = Down::new(self.shelf.next, p.into(), x[2].as_str().unwrap_or("").into());
            d.end = Some(Ok(n));
            self.downs.push(d);
        }
        self.shelf.pics = self.s.v["icons"].as_object().into_iter().flatten().filter_map(|(h, s)| Some((h.clone(), unpack(s.as_str()?)?))).collect();
    }
    /// Biten indirmeleri ayarlara yazar; gizli sekmeninkiler ve geçmiş kapalıyken hiçbiri yazılmaz
    pub(super) fn note_downs(&mut self) {
        let l: Vec<_> = self.downs.iter().filter(|d| !d.quiet && self.s.on("history", true)).filter_map(|d| match d.end { Some(Ok(n)) => Some(json!([d.path.to_string_lossy(), n, d.host])), _ => None }).collect();
        self.s.v["downs"] = json!(l[l.len().saturating_sub(KEPT)..]);
    }
    pub(super) fn add_down(&mut self, path: PathBuf, from: &str, size: u64, quiet: bool, tab: u64) -> u64 {
        self.shelf.next += 1;
        let mut d = Down::new(self.shelf.next, path, site_of(from));
        (d.size, d.quiet, d.tab) = (size, quiet, tab);
        if tab != 0 { d.from = from.into() }
        self.downs.push(d);
        self.refresh("kizil:indirilenler");
        self.shelf.next
    }
    pub(super) fn end_down(&mut self, id: u64, r: Result<u64, String>) {
        let Some(d) = self.downs.iter_mut().find(|d| d.id == id) else { return };
        let t = match &r { Ok(_) => format!("{} indirildi", d.name), Err(e) if e == HALTED => format!("{} durduruldu", d.name), Err(e) => format!("İndirilemedi: {e}") };
        self.shelf.news |= r.is_ok();
        (d.end, d.task) = (Some(r), None);
        self.later();
        self.refresh("kizil:indirilenler");
        self.tell(t);
    }
    /// Sistem motorunun indirmesi bitti. Dosyanın yeri macOS'ta ve hatada bildirilmez; adresinden, o da değiştiyse sekmesinden bulunur
    pub(super) fn web_down(&mut self, tab: u64, from: &str, p: Option<PathBuf>, ok: bool) {
        let mine = |d: &&Down| d.task.is_none() && !d.done();
        let going = |d: &&Down| mine(d) && d.end.is_none() && d.tab == tab;
        let d = match &p {
            Some(p) => self.downs.iter().rev().filter(mine).find(|d| d.path == *p),
            None => self.downs.iter().filter(going).find(|d| d.from == from).or_else(|| self.downs.iter().find(going)),
        };
        let Some((id, path)) = d.map(|d| (d.id, d.path.clone())) else { return };
        let n = std::fs::metadata(path).map_or(0, |m| m.len());
        self.end_down(id, if ok { Ok(n) } else { Err("yarıda kaldı".into()) });
    }
    /// Sayfası kapanan sistem motoru indirmeyi bitiremez. Linux'ta indirmeler sekmeye bağlı değildir, sürer
    pub(super) fn drop_downs(&mut self, tab: u64) {
        if cfg!(target_os = "linux") { return }
        let l: Vec<u64> = self.downs.iter().filter(|d| d.tab == tab && d.task.is_none() && d.end.is_none()).map(|d| d.id).collect();
        for id in l { self.end_down(id, Err("sekme kapandı".into())) }
    }
    pub(super) fn loading(&self, tab: u64) -> bool {
        self.downs.iter().any(|d| d.tab == tab && d.end.is_none())
    }
    fn halt_down(&mut self, id: u64) {
        let Some(d) = self.downs.iter_mut().find(|d| d.id == id && d.end.is_none()) else { return };
        let (Some(t), part, p) = (d.task.take(), d.part(), self.proxy.clone()) else { return };
        t.abort();
        self.ctx.rt.spawn(async move {
            // Bu sırada bitmişse kendi haberini vermiştir
            if t.await.is_err() {
                let _ = std::fs::remove_file(part);
                let _ = p.send_event(Msg::Saved(id, Err(HALTED.into())));
            }
        });
    }
    /// Dosyayı açar; güvenle açılamayacak türü klasörde gösterir
    pub(super) fn open_down(&mut self, id: u64, folder: bool) {
        let Some(d) = self.downs.iter_mut().find(|d| d.id == id && d.done()) else { return };
        d.gone = !d.path.exists();
        if d.gone { return self.tell("Dosya yerinde değil; silinmiş ya da taşınmış") }
        let p = d.path.clone();
        if folder || !opens(&d.name) || !open_file(&p) { reveal(&p) }
    }
    /// İndirilenler sayfasının düğmeleri
    pub(super) fn downs_do(&mut self, what: &str, id: u64) {
        match what {
            "dosya" => self.open_down(id, false),
            "goster" => self.open_down(id, true),
            "indirme-durdur" => self.halt_down(id),
            // Süren indirme listede kalır; dosyalara dokunulmaz
            "indirme-sil" => self.downs.retain(|d| d.id != id || d.end.is_none()),
            _ => self.downs.retain(|d| d.end.is_none()),
        }
        self.later();
    }
    pub(super) fn downs_page(&mut self) -> String {
        self.shelf.news = false;
        for d in &mut self.downs { d.gone = d.done() && !d.path.exists() }
        let l: Vec<own::File> = self.downs.iter().rev().map(|d| own::File { id: d.id, name: &d.name, state: d.state(), here: d.done() && !d.gone, busy: d.end.is_none(), stop: d.task.is_some() }).collect();
        own::downloads(&l)
    }
    /// Araç çubuğundaki düğmenin açtığı liste
    pub(super) fn tray(&mut self) {
        self.shelf.news = false;
        for d in &mut self.downs { d.gone = d.done() && !d.path.exists() }
        let mut items: Vec<(String, Do)> = self.downs.iter().rev().take(TRAY).map(|d| (d.name.clone(), Do::File(d.id))).collect();
        if items.is_empty() { items.push(("Henüz dosya indirmedin".into(), Do::None)) }
        items.push(("Bütün indirilenler".into(), Do::Own("kizil:indirilenler")));
        self.menu = Some(Menu { at: (self.size().0 - 370.0, top_h() - 4.0), w: 360.0, top: 0, items, tall: true });
    }
    /// Listedeki satırın sağındaki düğme: sürüyorsa durdurur, bittiyse klasörde gösterir
    pub(super) fn tray_side(&mut self, i: usize) {
        let Some(Do::File(id)) = self.menu.as_ref().and_then(|m| m.items.get(i)).map(|x| x.1.clone()) else { return };
        if self.downs.iter().any(|d| d.id == id && d.done()) { self.menu = None; self.open_down(id, true) } else { self.halt_down(id) }
    }
    pub(super) fn draw_tray(&mut self, q: R, i: usize, t: &str, d: &Do) {
        let (mx, my) = self.mouse;
        let over = q.has(mx, my);
        let Do::File(id) = d else {
            let link = matches!(d, Do::Own(_));
            if over && link { self.rect(q, LINE, 7.0) }
            self.label(R::new(q.x + 12.0, q.y, q.w - 24.0, q.h), t, 13.5, if link { 600 } else { 400 }, if link { INK } else { DIM }, true);
            return;
        };
        let Some(d) = self.downs.iter().find(|x| x.id == *id) else { return };
        let (state, share, busy, ok, bad, stop) = (d.state(), d.share(), d.end.is_none(), d.done() && !d.gone, matches!(d.end, Some(Err(_))), d.task.is_some());
        if over { self.rect(q, LINE, 7.0) }
        self.icon(if bad { "uyari" } else if busy { "indir" } else { "dosya" }, q.x + 22.0, q.y + q.h / 2.0, 22.0, if busy { red() } else if ok { INK } else { DIM }, false);
        let room = q.w - 44.0 - 44.0;
        self.label(R::new(q.x + 44.0, q.y + 6.0, room, 20.0), t, 13.5, 600, if ok || busy { INK } else { DIM }, false);
        self.label(R::new(q.x + 44.0, q.y + 25.0, room, 18.0), &state, 12.0, 400, DIM, false);
        if let Some(p) = share.filter(|_| busy) {
            self.rect(R::new(q.x + 44.0, q.y + q.h - 7.0, room, 3.0), FIELD, 1.5);
            self.rect(R::new(q.x + 44.0, q.y + q.h - 7.0, room * p, 3.0), red(), 1.5);
        }
        if ok || stop {
            let b = R::new(q.x + q.w - 38.0, q.y + q.h / 2.0 - 16.0, 32.0, 32.0);
            if b.has(mx, my) { self.rect(b, red(), 8.0) }
            self.icon(if ok { "klasor" } else { "kapat" }, b.x + 16.0, b.y + 16.0, 19.0, INK, false);
            self.hot.push((b, Act::Side(i)));
        }
    }
    /// Araç çubuğundaki düğme; inerken altında ilerleme çizgisi, bitince kırmızı nokta
    pub(super) fn draw_down_button(&mut self, r: R) {
        self.button(r, "indir", Act::Downs, true);
        let l: Vec<&Down> = self.downs.iter().filter(|d| d.end.is_none()).collect();
        if !l.is_empty() {
            let (got, size) = l.iter().fold((0, 0), |a, d| (a.0 + d.got, a.1 + d.size));
            // Boyu bilinmeyen dosya varsa çizgi dolu durur
            let p = if l.iter().all(|d| d.size > 0) { (got as f32 / size as f32).min(1.0) } else { 1.0 };
            self.rect(R::new(r.x + 5.0, r.y + 29.0, 22.0, 3.0), LINE, 1.5);
            self.rect(R::new(r.x + 5.0, r.y + 29.0, 22.0 * p, 3.0), red(), 1.5);
        } else if self.shelf.news { self.rect(R::new(r.x + 23.0, r.y + 3.0, 7.0, 7.0), red(), 3.5) }
    }

    // ---- sabitlenen sekmeler ----

    /// Sabitlenmiş sekme sayısı; hep en solda dururlar
    pub(super) fn pins(&self) -> usize {
        self.tabs.iter().take_while(|t| t.pin).count()
    }
    pub(super) fn pin_tab(&mut self, id: u64) {
        let Some(i) = self.index(id) else { return };
        let cur = self.tabs[self.cur].id;
        let mut t = self.tabs.remove(i);
        t.pin = !t.pin;
        t.group = 0;
        let on = t.pin;
        let at = self.pins();
        self.tabs.insert(at, t);
        self.cur = self.index(cur).unwrap_or(0);
        self.tidy();
        self.later();
        self.tell(if on { "Sekme sabitlendi" } else { "Sekmenin sabitlemesi kaldırıldı" });
    }
    /// Kısayol, çarpı ya da orta tuşla kapatma; sabitlenmiş sekme yanlışlıkla kapanmaz
    pub(super) fn close(&mut self, i: usize) {
        if self.tabs.get(i).is_some_and(|t| t.pin) { self.tell("Bu sekme sabitlenmiş. Kapatmak için ona sağ tıkla.") } else { self.shut(i) }
    }

    // ---- araç çubuğuna sabitlenen siteler ----

    pub(super) fn site_pinned(&self, u: &str) -> bool {
        self.s.v["pins"].as_array().is_some_and(|l| l.iter().any(|x| x[0] == u))
    }
    pub(super) fn pin_site(&mut self, u: &str, name: &str) {
        let on = !self.site_pinned(u);
        if !self.s.v["pins"].is_array() { self.s.v["pins"] = json!([]) }
        if let Some(l) = self.s.v["pins"].as_array_mut() { if on { l.push(json!([u, name])) } else { l.retain(|x| x[0] != u) } }
        self.keep();
        self.tell(if on { "Site araç çubuğuna sabitlendi" } else { "Site araç çubuğundan kaldırıldı" });
    }
    pub(super) fn move_site(&mut self, u: &str, d: isize) {
        if let Some(l) = self.s.v["pins"].as_array_mut() {
            if let Some((a, b)) = l.iter().position(|x| x[0] == u).and_then(|a| Some((a, a.checked_add_signed(d)?))).filter(|x| x.1 < l.len()) { l.swap(a, b) }
        }
        self.later();
    }
    /// Kendi sayfamızdaysak aynı sekmede, değilse yeni sekmede açar; açık site kaybolmaz
    pub(super) fn open_site(&mut self, u: &str, new: bool) {
        let t = &self.tabs[self.cur];
        if t.own && !t.pin && !new { self.go(u) } else { let q = t.quiet; self.open_as(u, !new, None, q) }
    }
    pub(super) fn site_menu(&mut self, i: usize, at: (f32, f32)) {
        let l = self.s.list("pins");
        let Some((u, _)) = l.get(i).cloned() else { return };
        let mut items = vec![("Yeni sekmede aç".to_string(), Do::Site(u.clone(), true))];
        if i > 0 { items.push(("Sola taşı".into(), Do::Shift(u.clone(), -1))) }
        if i + 1 < l.len() { items.push(("Sağa taşı".into(), Do::Shift(u.clone(), 1))) }
        items.push(("Araç çubuğundan kaldır".into(), Do::Unpin(u)));
        self.menu = Some(Menu { at, w: 230.0, top: 0, items, tall: false });
    }
    /// Sığmayan siteler ve oku
    pub(super) fn more_sites(&mut self) {
        let w = self.size().0;
        let (n, _) = self.room_sites(w);
        let items = self.s.list("pins").into_iter().skip(n).map(|(u, t)| (if t.is_empty() { site_of(&u) } else { t }, Do::Site(u, false))).collect();
        self.menu = Some(Menu { at: (split_at(w).x - 200.0, top_h() - 4.0), w: 260.0, top: 0, items, tall: false });
    }
    fn room_sites(&self, w: f32) -> (usize, bool) {
        let n = self.s.v["pins"].as_array().map_or(0, Vec::len);
        // Adres kutusuna en az 300 piksel kalır
        fits(n, w - 150.0 - SIDE - named(w) - if w > 620.0 { PILL } else { 0.0 } - Self::ydkos(w) - 300.0)
    }
    /// Araç çubuğunun sağındaki düğmelerin ve site simgelerinin payı
    pub(super) fn right(&self, w: f32) -> f32 {
        let (n, more) = self.room_sites(w);
        SIDE + named(w) + (n + more as usize) as f32 * SLOT
    }
    pub(super) fn pill_at(&self, w: f32) -> R {
        R::new(w - self.right(w) - PILL + 10.0, tabs_h() + 9.0, PILL - 12.0, 28.0)
    }
    /// YDKOS düğmesinin payı: geniş pencerede kare hızı da yazar, darda yalnızca logosu; çok darda menüdeki satırı kalır
    pub(super) fn ydkos(w: f32) -> f32 { if w > 980.0 { 172.0 } else if w > 760.0 { 116.0 } else { 0.0 } }
    /// Seçili kare hızı ve seçenekleri açan düğme; motor düğmesinin solunda durur
    pub(super) fn draw_ydkos(&mut self, w: f32, pill: f32) {
        let room = Self::ydkos(w);
        if room == 0.0 { return }
        let q = R::new(w - self.right(w) - pill - room + 10.0, tabs_h() + 9.0, room - 12.0, 28.0);
        let fps = self.s.str("fps", "0");
        let on = fps != "0";
        let over = q.has(self.mouse.0, self.mouse.1) && self.menu.is_none();
        self.rect(q, if over { LINE } else { FIELD }, 14.0);
        self.icon("ydkos", q.x + 19.0, q.y + 14.0, 20.0, if on { red() } else { DIM }, false);
        let c = if on || over { INK } else { Rgba(200, 200, 214, 255) };
        if room > 100.0 { self.label(R::new(q.x + 35.0, q.y, q.w - 35.0 - 70.0, q.h), &if on { format!("{fps} FPS") } else { "Kapalı".into() }, 12.5, 600, c, false); }
        let b = R::new(q.x + q.w - 67.0, q.y + 6.5, 60.0, 15.0);
        self.rect(b, Rgba(92, 28, 44, 255), 5.0);
        self.label(b, "Open BETA", 9.0, 700, INK, true);
        self.hot.push((q, Act::Ydkos));
    }
    pub(super) fn draw_sites(&mut self, w: f32) {
        let (n, more) = self.room_sites(w);
        let mut x = w - self.right(w) + 2.0;
        let l = self.s.list("pins");
        for (i, (u, name)) in l.iter().take(n).enumerate() {
            let q = R::new(x, tabs_h() + 7.0, 32.0, 32.0);
            if q.has(self.mouse.0, self.mouse.1) && self.menu.is_none() { self.rect(q, FIELD, 8.0) }
            let h = site_of(u);
            match self.shelf.pics.get(&h) {
                Some(p) => {
                    let d = (18.0 * self.k).round() as u32;
                    let s = shrink(p, page::ICON, d);
                    self.stamp(&s, d, (q.x + 7.0) * self.k, (q.y + 7.0) * self.k);
                }
                None => {
                    let c: String = h.chars().next().or(name.chars().next()).unwrap_or('?').to_uppercase().collect();
                    self.rect(R::new(q.x + 7.0, q.y + 7.0, 18.0, 18.0), dusk(0.3), 5.0);
                    self.label(R::new(q.x + 7.0, q.y + 7.0, 18.0, 18.0), &c, 12.0, 600, INK, true);
                }
            }
            self.hot.push((q, Act::Site(i)));
            x += SLOT;
        }
        if more { self.button(R::new(x, tabs_h() + 7.0, 32.0, 32.0), "asagi", Act::More, true) }
    }
    /// Sabitlenenlerin simgelerini hatırlar, artık gerekmeyenleri siler
    pub(super) fn note_icons(&mut self) {
        let mut need: Vec<String> = self.s.list("pins").iter().map(|p| site_of(&p.0)).collect();
        need.extend(self.tabs.iter().filter(|t| t.pin).map(|t| site_of(&t.url)));
        self.shelf.pics.retain(|h, _| need.contains(h));
        for t in &self.tabs {
            let h = site_of(&t.url);
            if t.icon.len() == (page::ICON * page::ICON) as usize && need.contains(&h) { self.shelf.pics.insert(h, t.icon.clone()); }
        }
        self.s.v["icons"] = json!(self.shelf.pics.iter().filter_map(|(h, p)| Some((h.clone(), pack(p)?))).collect::<HashMap<_, _>>());
    }
    /// Uyuyan sabit sekme de simgesiyle görünür
    pub(super) fn icon_for(&self, u: &str) -> Vec<[u8; 4]> {
        self.shelf.pics.get(&site_of(u)).cloned().unwrap_or_default()
    }
}
/// Kullanıcının durdurduğu indirme
const HALTED: &str = "durduruldu";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_survive() {
        let p: Vec<[u8; 4]> = (0..page::ICON * page::ICON).map(|i| [i as u8, (i / 7) as u8, 9, if i % 3 == 0 { 0 } else { 255 }]).collect();
        assert_eq!(unpack(&pack(&p).unwrap()).unwrap(), p);
        assert!(unpack("zz").is_none() && unpack("89504e").is_none() && unpack("ğ").is_none() && pack(&p[1..]).is_none());
    }
    #[test]
    fn site_icons_fit() {
        assert_eq!([(0, 500.0), (3, 102.0), (3, 101.0), (9, 34.0), (2, 10.0), (2, -80.0)].map(|(n, w)| fits(n, w)), [(0, false), (3, false), (1, true), (0, true), (0, false), (0, false)]);
    }
    #[test]
    fn only_documents_open() {
        for n in ["a.pdf", "Ödev.DOCX", "a.b.png", "a.zip"] { assert!(opens(n), "{n}") }
        for n in ["a.exe", "a.pdf.exe", "a.desktop", "a.sh", "a.AppImage", "pdf", "a.docm", "a.html", "a.svg", ""] { assert!(!opens(n), "{n}") }
    }
    #[test]
    fn down_states() {
        let mut d = Down::new(1, "/x/a.pdf".into(), site_of("https://www.ornek.com/a"));
        assert_eq!((d.state().as_str(), d.part()), ("İniyor… · ornek.com", PathBuf::from("/x/a.pdf.yarim")));
        (d.got, d.size) = (1 << 20, 3 << 20);
        assert_eq!(d.state(), "%33 · 1.0 MB / 3.0 MB");
        d.end = Some(Ok(3 << 20));
        assert_eq!(d.state(), "3.0 MB · ornek.com");
        d.gone = true;
        assert!(d.state().contains("silinmiş"));
    }
}
