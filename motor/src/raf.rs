// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! İndirilenler listesi, sabitlenen sekmeler ve araç çubuğuna sabitlenen siteler. `ui.rs`nin parçasıdır.
use super::*;

/// Listede en çok bu kadar kayıt tutulur
const KEPT: usize = 200;
/// Araç çubuğundaki listede görünen dosya
const TRAY: usize = 7;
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
    /// Bittiği (ya da başladığı) an, 1970'ten beri saniye; bilinmiyorsa 0
    pub when: u64,
    /// Son ölçüm (an, inen) ve saniyede inen bayt
    seen: (Instant, u64),
    rate: f32,
    /// Bizim indirdiğimiz dosyada: yeniden denemek için isteğin kendisi
    pub again: Option<Req>,
}
/// Bu kadar yakın ölçümler hıza katılmaz
const BEAT: f32 = 0.4;
impl Down {
    pub fn new(id: u64, path: PathBuf, host: String) -> Self {
        Down { id, name: path.file_name().unwrap_or_default().to_string_lossy().into(), path, host, from: String::new(), got: 0, size: 0, end: None, quiet: false, tab: 0, task: None, gone: false, when: now(), seen: (Instant::now(), 0), rate: 0.0, again: None }
    }
    /// İnen ve bilinen toplam bayt; hız yumuşatılır ki yazı zıplamasın
    pub fn feed(&mut self, got: u64, size: u64) {
        self.got = got;
        if size > 0 { self.size = size }
        let dt = self.seen.0.elapsed().as_secs_f32();
        if dt >= BEAT { self.pace(got.saturating_sub(self.seen.1) as f32 / dt); self.seen = (Instant::now(), got) }
    }
    fn pace(&mut self, r: f32) {
        self.rate = if self.rate == 0.0 { r } else { self.rate * 0.7 + r * 0.3 };
    }
    /// Hız ve kalan süre; hız henüz bilinmiyorsa boş
    fn speed(&self) -> String {
        if self.rate < 1.0 { return String::new() }
        let left = (self.size > self.got).then(|| ((self.size - self.got) as f32 / self.rate).ceil() as u64).map(|s| match s { 0..=59 => format!(" · {s} sn kaldı"), 60..=3599 => format!(" · {} dk kaldı", s.div_ceil(60)), _ => format!(" · {} saat kaldı", s.div_ceil(3600)) });
        format!("{}/sn{}", mb(self.rate as u64), left.unwrap_or_default())
    }
    /// Araç çubuğundaki dar listede görünen durum
    fn brief(&self) -> String {
        match (&self.end, self.share(), self.speed()) {
            (None, Some(p), s) if !s.is_empty() => format!("%{:.0} · {s}", (p * 100.0).floor()),
            (Some(Ok(_)), ..) if !self.gone => format!("{}{}", self.state(), ago(now(), self.when)),
            _ => self.state(),
        }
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

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// " · 5 dk önce"; an bilinmiyorsa boş
fn ago(now: u64, at: u64) -> String {
    if at == 0 { return String::new() }
    match now.saturating_sub(at) { 0..=59 => " · az önce".into(), s @ 60..=3599 => format!(" · {} dk önce", s / 60), s @ 3600..=86399 => format!(" · {} saat önce", s / 3600), s => format!(" · {} gün önce", s / 86400) }
}
/// Dosyanın türüne göre kutusunun rengi ve üstündeki kısa ad
pub fn sort(n: &str) -> (String, [u8; 3]) {
    let x = n.rsplit_once('.').map_or(String::new(), |x| x.1.to_ascii_lowercase());
    let c = match x.as_str() {
        "pdf" => [206, 58, 62],
        "doc" | "docx" | "odt" | "rtf" | "txt" | "epub" => [46, 104, 196],
        "xls" | "xlsx" | "ods" | "csv" => [30, 128, 80],
        "ppt" | "pptx" | "odp" | "pps" | "ppsx" => [200, 92, 36],
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" | "avif" => [18, 130, 144],
        "mp4" | "mkv" | "webm" | "mov" | "avi" => [126, 72, 196],
        "mp3" | "m4a" | "ogg" | "wav" | "flac" => [176, 60, 134],
        "zip" | "rar" | "7z" | "gz" | "xz" | "tar" => [150, 112, 30],
        _ => [84, 88, 108],
    };
    (if x.is_empty() || x.chars().count() > 4 || !x.is_ascii() { String::new() } else { x.to_uppercase() }, c)
}

/// Tıklanınca doğrudan açılabilen dosya türleri. Program çalıştırabilen ya da tanınmayan dosya açılmaz, klasörde gösterilir.
fn opens(n: &str) -> bool {
    let Some((_, x)) = n.rsplit_once('.') else { return false };
    ["pdf", "txt", "csv", "png", "jpg", "jpeg", "gif", "webp", "bmp", "heic", "mp3", "m4a", "ogg", "wav", "flac", "mp4", "mkv", "webm", "mov", "avi", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "zip", "rar", "7z"].contains(&x.to_ascii_lowercase().as_str())
}
pub(super) fn open_file(p: &std::path::Path) -> bool {
    use std::process::Command;
    if cfg!(windows) { Command::new("explorer").arg(p).spawn() } else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(p).spawn() }.is_ok()
}
pub(super) fn site_of(u: &str) -> String {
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
    /// Sitelerin logoları
    pub(super) pics: HashMap<String, Vec<[u8; 4]>>,
    /// Açık indirilenler sayfası en son ne zaman yenilendi
    beat: Option<Instant>,
}

impl App {
    // ---- indirilenler ----

    /// Önceki açılışlarda indirilenleri ve site simgelerini okur
    pub(super) fn recall(&mut self) {
        for x in self.s.v["downs"].as_array().into_iter().flatten() {
            let (Some(p), Some(n)) = (x[0].as_str(), x[1].as_u64()) else { continue };
            self.shelf.next += 1;
            let mut d = Down::new(self.shelf.next, p.into(), x[2].as_str().unwrap_or("").into());
            (d.end, d.when) = (Some(Ok(n)), x[3].as_u64().unwrap_or(0));
            self.downs.push(d);
        }
        self.shelf.pics = self.s.v["icons"].as_object().into_iter().flatten().filter_map(|(h, s)| Some((h.clone(), unpack(s.as_str()?)?))).collect();
    }
    /// Biten indirmeleri ayarlara yazar; gizli sekmeninkiler ve geçmiş kapalıyken hiçbiri yazılmaz
    pub(super) fn note_downs(&mut self) {
        let l: Vec<_> = self.downs.iter().filter(|d| !d.quiet && self.s.on("history", true)).filter_map(|d| match d.end { Some(Ok(n)) => Some(json!([d.path.to_string_lossy(), n, d.host, d.when])), _ => None }).collect();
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
        (d.end, d.task, d.when) = (Some(r), None, now());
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
    /// Yarıda kalan indirmeyi baştan başlatır
    fn retry_down(&mut self, id: u64) {
        let Some(i) = self.downs.iter().position(|d| d.id == id && matches!(d.end, Some(Err(_))) && d.again.is_some()) else { return };
        let d = self.downs.remove(i);
        let Some(req) = d.again else { return };
        // Sırada bekleyen sorulara dokunulmaz: bu dosyaya izin zaten verilmişti
        self.asks.insert(0, Ask { name: d.name, size: d.size, req, quiet: d.quiet, data: None });
        self.fetch();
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
            "indirme-yine" => self.retry_down(id),
            "indirme-klasor" => self.act(Act::Folder),
            // Süren indirme listede kalır; dosyalara dokunulmaz
            "indirme-sil" => self.downs.retain(|d| d.id != id || d.end.is_none()),
            _ => self.downs.retain(|d| d.end.is_none()),
        }
        self.later();
    }
    pub(super) fn downs_page(&mut self) -> String {
        self.shelf.news = false;
        for d in &mut self.downs { d.gone = d.done() && !d.path.exists() }
        let l: Vec<own::File> = self.downs.iter().rev().map(|d| { let (kind, color) = sort(&d.name); own::File { id: d.id, name: &d.name, state: if d.end.is_none() { d.state() } else { format!("{}{}", d.state(), ago(now(), d.when)) }, here: d.done() && !d.gone, busy: d.end.is_none(), stop: d.task.is_some(), again: d.again.is_some() && matches!(d.end, Some(Err(_))), share: d.share().filter(|_| d.end.is_none()), kind, color: surum::hex(color) } }).collect();
        own::downloads(&l, self.s.on("akis", true))
    }
    /// Dosya inerken açık duran indirilenler sayfası saniyede bir yenilenir
    pub(super) fn downs_beat(&mut self) {
        const PAGE: &str = "kizil:indirilenler";
        if self.shelf.beat.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) || !(0..self.tabs.len()).any(|i| self.seen(i) && self.tabs[i].url == PAGE) { return }
        self.shelf.beat = Some(Instant::now());
        self.refresh(PAGE);
    }
    /// Araç çubuğundaki düğmenin açtığı liste
    pub(super) fn tray(&mut self) {
        self.shelf.news = false;
        for d in &mut self.downs { d.gone = d.done() && !d.path.exists() }
        let mut items = vec![("Son indirilenler".to_string(), Do::None)];
        items.extend(self.downs.iter().rev().take(TRAY).map(|d| (d.name.clone(), Do::File(d.id))));
        if self.downs.is_empty() { items.push(("Henüz dosya indirmedin".into(), Do::None)) }
        items.extend([(String::new(), Do::None), ("Bütün indirilenler".into(), Do::Own("kizil:indirilenler")), ("Klasörü aç".into(), Do::Act(Act::Folder))]);
        self.menu = Some(Menu::new((self.size().0 - 412.0, under() - 4.0), 402.0, Look::Tray, items));
    }
    fn tray_down(&self, i: usize) -> Option<u64> {
        match self.menu.as_ref()?.items.get(i)?.1 { Do::File(id) => Some(id), _ => None }
    }
    /// Listedeki satırın sağındaki düğme: sürüyorsa durdurur, yarıda kaldıysa yeniden dener, bittiyse klasörde gösterir
    pub(super) fn tray_side(&mut self, i: usize) {
        let Some(id) = self.tray_down(i) else { return };
        let Some(d) = self.downs.iter().find(|d| d.id == id) else { return };
        match d.end { Some(Ok(_)) => { self.menu = None; self.open_down(id, true) } Some(Err(_)) => { self.retry_down(id); self.tray() } None => self.halt_down(id) }
    }
    /// Satırı listeden çıkarır; dosya yerinde kalır, liste açık durur
    pub(super) fn tray_drop(&mut self, i: usize) {
        let Some(id) = self.tray_down(i) else { return };
        self.downs_do("indirme-sil", id);
        self.refresh("kizil:indirilenler");
        self.tray();
    }
    pub(super) fn draw_tray(&mut self, q: R, i: usize, t: &str, d: &Do, pick: bool) {
        let (mx, my) = self.mouse;
        let over = pick || q.has(mx, my);
        let Do::File(id) = d else {
            if matches!(d, Do::None) {
                if i == 0 { self.label(R::new(q.x + 8.0, q.y, q.w - 16.0, q.h - 4.0), t, 14.5, 700, ink(), false); } else {
                    self.icon("indir", q.x + q.w / 2.0, q.y + 38.0, 34.0, line(), false);
                    self.label(R::new(q.x, q.y + 64.0, q.w, 22.0), t, 13.5, 400, dim(), true);
                }
                return;
            }
            self.hot.push((q, Act::Pick(i)));
            self.rect(q, if over { line() } else { field() }, 9.0);
            self.label(q, t, 13.0, 600, ink(), true);
            return;
        };
        self.hot.push((q, Act::Pick(i)));
        let Some(d) = self.downs.iter().find(|x| x.id == *id) else { return };
        let (state, share, busy, ok, bad, stop, again) = (d.brief(), d.share(), d.end.is_none(), d.done() && !d.gone, matches!(d.end, Some(Err(_))), d.task.is_some(), d.again.is_some());
        if over { self.rect(q, shade(Rgba(38, 38, 50, 255)), 9.0) }
        let (kind, c) = sort(t);
        let b = R::new(q.x + 8.0, q.y + 9.0, 38.0, 38.0);
        self.rect(b, Rgba(c[0], c[1], c[2], if ok || busy { 255 } else { 90 }), 9.0);
        let tone = if ok || busy { ink() } else { dim() };
        if bad { self.icon("uyari", b.x + 19.0, b.y + 19.0, 21.0, ink(), false) } else if kind.is_empty() { self.icon("dosya", b.x + 19.0, b.y + 19.0, 21.0, tone, false) } else { self.label(b, &kind, if kind.len() > 3 { 10.5 } else { 12.0 }, 700, tone, true); }
        // Sağdaki düğmeler: asıl iş, üzerine gelinince listeden çıkarma
        let side = if ok { "klasor" } else if stop { "kapat" } else if bad && again { "yenile" } else { "" };
        let mut right = q.x + q.w - 6.0;
        for (icon, act) in [(if over && !busy { "cop" } else { "" }, Act::Drop(i)), (side, Act::Side(i))] {
            if icon.is_empty() { continue }
            let b = R::new(right - 32.0, q.y + q.h / 2.0 - 16.0, 32.0, 32.0);
            let on = b.has(mx, my);
            if on { self.rect(b, dusk(0.35), 8.0) }
            self.icon(icon, b.x + 16.0, b.y + 16.0, 18.0, if on || icon != "cop" { ink() } else { dim() }, false);
            self.hot.push((b, act));
            right -= 34.0;
        }
        let x = q.x + 56.0;
        let room = right - x - 6.0;
        self.label(R::new(x, q.y + 8.0, room, 20.0), t, 13.5, 600, tone, false);
        let tw = self.label(R::new(x, q.y + if busy { 25.0 } else { 28.0 }, room, 18.0), &state, 12.0, 400, if bad { shade(Rgba(255, 150, 130, 255)) } else { dim() }, false);
        if busy {
            // Yazının sağında soldan sağa akan noktalar; menü kaydırılınca kesilen satırda durur
            let (l, clip) = (R::new((x + tw + 14.0).max(x + room - 116.0), q.y + 30.0, 0.0, 8.0), self.menu.as_ref().map(|m| menu_at(m, self.size().0, self.size().1)));
            if clip.is_some_and(|c| l.y > c.y + 6.0 && l.y + l.h < c.y + c.h - 6.0) { self.lane(*id, R::new(l.x, l.y, x + room - l.x, l.h)) }
            self.rect(R::new(x, q.y + q.h - 11.0, room, 4.0), line(), 2.0);
            if let Some(p) = share { self.rect(R::new(x, q.y + q.h - 11.0, room * p, 4.0), red(), 2.0) }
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
            self.rect(R::new(r.x + 5.0, r.y + 29.0, 22.0, 3.0), line(), 1.5);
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
        self.menu = Some(Menu::new(at, 230.0, Look::Plain, items));
    }
    /// Sığmayan siteler ve oku
    pub(super) fn more_sites(&mut self) {
        let w = self.size().0;
        let (n, _) = self.room_sites(w);
        let items = self.s.list("pins").into_iter().skip(n).map(|(u, t)| (if t.is_empty() { site_of(&u) } else { t }, Do::Site(u, false))).collect();
        self.menu = Some(Menu::new((split_at(w).x - 200.0, under() - 4.0), 260.0, Look::Plain, items));
    }
    fn room_sites(&self, w: f32) -> (usize, bool) {
        let n = self.s.v["pins"].as_array().map_or(0, Vec::len);
        // Adres kutusuna en az 300 piksel kalır
        fits(n, w - 150.0 - SIDE - cubuk::ext(w) - named(w) - if w > 620.0 { PILL } else { 0.0 } - Self::ydkos(w) - 300.0)
    }
    /// Araç çubuğunun sağındaki düğmelerin ve site simgelerinin payı
    pub(super) fn right(&self, w: f32) -> f32 {
        let (n, more) = self.room_sites(w);
        SIDE + cubuk::ext(w) + named(w) + (n + more as usize) as f32 * SLOT
    }
    pub(super) fn pill_at(&self, w: f32) -> R {
        R::new(w - self.right(w) - PILL + 10.0, tabs_h() + 9.0, PILL - 12.0, 28.0)
    }
    /// YDKOS düğmesinin payı: geniş pencerede kare hızı da yazar, darda yalnızca logosu; en darda menüdeki satırı kalır
    pub(super) fn ydkos(w: f32) -> f32 { if w > 980.0 { 172.0 } else if w > 760.0 { 116.0 } else if w > 480.0 { 46.0 } else { 0.0 } }
    /// Seçili kare hızı ve seçenekleri açan düğme; motor düğmesinin solunda durur
    pub(super) fn draw_ydkos(&mut self, w: f32, pill: f32) {
        let room = Self::ydkos(w);
        if room == 0.0 { return }
        let q = R::new(w - self.right(w) - pill - room + 10.0, tabs_h() + 9.0, room - 12.0, 28.0);
        let fps = self.s.str("fps", "0");
        let on = fps != "0";
        let over = q.has(self.mouse.0, self.mouse.1) && self.menu.is_none();
        self.rect(q, if over { line() } else { field() }, 14.0);
        self.rim(q, 14.0);
        self.icon("ydkos", q.x + 17.0, q.y + 14.0, 20.0, if on { red() } else { dim() }, false);
        let c = if on || over { ink() } else { shade(Rgba(200, 200, 214, 255)) };
        if room > 100.0 { self.label(R::new(q.x + 35.0, q.y, q.w - 35.0 - 70.0, q.h), &if on { format!("{fps} FPS") } else { "YDKOS".into() }, 12.5, 600, c, false); }
        self.hot.push((q, Act::Ydkos));
        if room < 60.0 { return }
        let b = R::new(q.x + q.w - 67.0, q.y + 6.5, 60.0, 15.0);
        self.rect(b, shade(Rgba(92, 28, 44, 255)), 5.0);
        self.label(b, "Open BETA", 9.0, 700, ink(), true);
    }
    pub(super) fn draw_sites(&mut self, w: f32) {
        let (n, more) = self.room_sites(w);
        let mut x = w - self.right(w) + 2.0;
        let l = self.s.list("pins");
        for (i, (u, name)) in l.iter().take(n).enumerate() {
            let q = R::new(x, tabs_h() + 7.0, 32.0, 32.0);
            if q.has(self.mouse.0, self.mouse.1) && self.menu.is_none() { self.rect(q, field(), 8.0) }
            self.draw_site(u, name, q.x + 7.0, q.y + 7.0, 18.0);
            self.hot.push((q, Act::Site(i)));
            x += SLOT;
        }
        if more { self.button(R::new(x, tabs_h() + 7.0, 32.0, 32.0), "asagi", Act::More, true) }
    }
    /// Sabitlenen, yer iminde ve geçmişte olan sitelerin logolarını hatırlar (gizli sekmeninkini asla), artık gerekmeyenleri siler
    pub(super) fn note_icons(&mut self) {
        let mut need: std::collections::HashSet<String> = self.s.list("pins").iter().map(|p| site_of(&p.0)).collect();
        need.extend(self.tabs.iter().filter(|t| t.pin && !t.quiet).map(|t| site_of(&t.url)));
        need.extend(self.s.marks().iter().take(80).map(|p| site_of(&p.0)));
        // Kalan yer geçmişteki en yeni sitelerindir; ayar dosyası şişmez
        for (u, _) in self.s.list("visits") {
            if need.len() >= LOGOS { break }
            need.insert(site_of(&u));
        }
        let mut kept = std::mem::take(&mut self.s.v["icons"]).as_object().cloned().unwrap_or_default();
        self.shelf.pics.retain(|h, _| need.contains(h));
        for t in self.tabs.iter().filter(|t| !t.quiet && t.icon.len() == (page::ICON * page::ICON) as usize) {
            let h = site_of(&t.url);
            // Değişmeyen logo yeniden sıkıştırılmaz
            if h.is_empty() || !need.contains(&h) || self.shelf.pics.get(&h) == Some(&t.icon) { continue }
            if let Some(s) = pack(&t.icon) { kept.insert(h.clone(), s.into()); self.shelf.pics.insert(h, t.icon.clone()); }
        }
        kept.retain(|h, _| self.shelf.pics.contains_key(h));
        self.s.v["icons"] = kept.into();
    }
    /// Uyuyan sabit sekme de simgesiyle görünür
    pub(super) fn icon_for(&self, u: &str) -> Vec<[u8; 4]> {
        self.shelf.pics.get(&site_of(u)).cloned().unwrap_or_default()
    }
}
/// Saklanan logo sayısı
const LOGOS: usize = 120;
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
    fn ages_and_kinds() {
        assert_eq!([(100, 0), (100, 90), (1000, 100), (9000, 100), (200_000, 100)].map(|(n, a)| ago(n, a)), ["", " · az önce", " · 15 dk önce", " · 2 saat önce", " · 2 gün önce"]);
        assert_eq!((sort("Ödev.PDF").0.as_str(), sort("adsız").0.as_str(), sort("a.appimage").0.as_str()), ("PDF", "", ""));
    }
    #[test]
    fn down_states() {
        let mut d = Down::new(1, "/x/a.pdf".into(), site_of("https://www.ornek.com/a"));
        assert_eq!((d.state().as_str(), d.part()), ("İniyor… · ornek.com", PathBuf::from("/x/a.pdf.yarim")));
        (d.got, d.size) = (1 << 20, 3 << 20);
        assert_eq!(d.state(), "%33 · 1.0 MB / 3.0 MB");
        d.pace((1 << 20) as f32);
        assert_eq!(d.brief(), "%33 · 1.0 MB/sn · 2 sn kaldı");
        d.end = Some(Ok(3 << 20));
        assert_eq!(d.state(), "3.0 MB · ornek.com");
        d.gone = true;
        assert!(d.state().contains("silinmiş"));
    }
}
