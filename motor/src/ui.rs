// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Pencere: sekmeler, adres çubuğu, kaydırma, metin seçme, menüler. Hepsi kendi çizicimizle çizilir.
use crate::{
    tema,
    css::Rgba,
    dom::Id,
    guide::{self, Place},
    hatir,
    intro::Intro,
    net::{self, Kind, Net, Req},
    import, own, uzak,
    page::{self, Cmd, Ev, Key, Press, Scene},
    paint::{self, Canvas, It, R},
    secici,
    store::{self, Store},
    surum,
    text::{Fonts, Shaper},
    vault::{self, Vault},
    haber::{self, Note},
    update::{self, News},
    web::{self, Setup, Shared, View, WebEv},
    VERSION,
};
use serde_json::json;
use std::{
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{Duration, Instant},
};
use url::Url;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{Key as WKey, KeyLocation, ModifiersState, NamedKey, PhysicalKey},
    window::{CursorIcon, Fullscreen, Icon, Theme, Window, WindowId},
};

#[path = "ekler.rs"]
mod ekler;
#[path = "raf.rs"]
mod raf;
use raf::{Down, Shelf, PINNED};
#[path = "sekme.rs"]
mod sekme;
use sekme::{side, tabs_h, top_h, Strip, G};
#[path = "cubuk.rs"]
mod cubuk;
#[path = "takvim.rs"]
mod takvim;
use cubuk::{menu_at, under, Cubuk, Look};
#[path = "ozellik.rs"]
mod ozellik;
use ozellik::{Rest, X};
pub use ozellik::{RAM, SLEEP};
#[path = "yumusak.rs"]
mod yumusak;
#[path = "cam.rs"]
mod cam;
use cam::Cam;
use yumusak::Smooth;

const BAR: f32 = 46.0;
/// Pencerenin renkleri; temaya göre değişir
fn shade(c: Rgba) -> Rgba { tema::with(|t| t.tone(c)) }
fn bg() -> Rgba { shade(Rgba(13, 13, 18, 255)) }
/// Üzerine gelinen yerin çok hafif zemini
fn hush(c: Rgba) -> Rgba { tema::with(|t| if t.glassy() { let f = t.field(); Rgba(f.0, f.1, f.2, f.3 / 2) } else { t.tone(c) }) }
fn panel() -> Rgba { shade(Rgba(23, 23, 31, 255)) }
fn field() -> Rgba { tema::with(|t| t.field()) }
fn line() -> Rgba { tema::with(|t| t.line()) }
fn ink() -> Rgba { shade(Rgba(236, 236, 242, 255)) }
fn dim() -> Rgba { tema::with(|t| t.dim()) }
/// Vurgu renginin üstündeki yazı
fn on_red() -> Rgba { tema::with(|t| t.on_accent()) }
const PILL: f32 = 112.0;
/// Araç çubuğunun sağındaki düğmelerin payı
const SIDE: f32 = 120.0;
/// Geniş pencerede yan yana düğmesinin yazısı da görünür
const NAMED: f32 = 78.0;
/// Gizli sekmenin rengi
const VIOLET: Rgba = Rgba(150, 105, 255, 255);
/// Yan yana sayfalar: aradaki tutamaç ve etkin sayfayı gösteren üst çizgi
const GAP: f32 = 8.0;
const MARK: f32 = 3.0;
const HOME: &str = "kizil:baslat";
/// Yeni yazılan harfin belirme ve imlecin kayma süresi (saniye)
const FADE: f32 = 0.14;
const GLIDE: f32 = 0.09;

/// Vurgu rengi: Ayarlar'dan seçilir
fn red() -> Rgba {
    let [r, g, b] = surum::accent();
    Rgba(r, g, b, 255)
}
/// Vurgu renginin koyu zemine `p` oranında karışmış hâli
fn dusk(p: f32) -> Rgba {
    let (a, b) = (red(), panel());
    // Camın üstünde arkası görünür
    if tema::with(|t| t.glassy()) { return Rgba(a.0, a.1, a.2, (p * 330.0).min(230.0) as u8) }
    let m = |a: u8, b: u8| (a as f32 * p + b as f32 * (1.0 - p)) as u8;
    Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 255)
}

pub enum Msg {
    Page(u64, Ev),
    /// Sistem motorunda açık sekmeden
    Web(u64, WebEv),
    /// Bekleme yazısı çizildi, sekmede Chromium açılabilir
    Cold(u64, Url),
    /// İndirmenin numarası, inen, toplam
    Down(u64, u64, u64),
    Saved(u64, Result<u64, String>),
    /// Engelleyici listesi hazır
    Ready,
    /// Program yeniden açılmak istendi (boş ya da adres)
    Again(String),
    /// Arka plan için seçilen resim saklandı
    Paper(Result<(), String>),
    /// Kayıtlı şifrelerin adları okundu
    Vault(Box<Vault>),
    /// Aktarılabilecek tarayıcılar bulundu
    Found(Vec<import::Profile>),
    Took(Box<import::Taken>),
    /// Sayfanın dosya kutusu için seçilenler
    Picked(u64, usize, Vec<PathBuf>),
    Read(u64, usize, Vec<page::Doc>, bool),
    /// Güncelleme haberi ve kullanıcının isteyip istemediği
    News(News, bool),
    /// Sistem motorundaki sayfanın görüntüsü: eni, boyu, pikselleri; gizli sekmeden mi
    Shot(Option<(u32, u32, Vec<u8>)>, bool),
    /// Kızıl'ın bütün süreçlerinin belleği
    Memory(u64),
    /// Eklentinin arka plan sayfasından: kimliği, sayfanın numarası
    Back(String, u64, Ev),
    /// Kurulacak eklentinin paketi
    Pack(Result<Vec<u8>, String>),
}

#[derive(Clone, Default)]
struct Edit {
    t: Vec<char>,
    at: usize,
    from: usize,
    /// Yeni yazılan, henüz belirmekte olan harfler: (ilk, son, ne zaman)
    fresh: Vec<(usize, usize, Instant)>,
    /// Adres kutusu yalnızca açık sekmelerde arıyor
    tabs: bool,
}
impl Edit {
    fn new(s: &str) -> Self {
        let t: Vec<char> = s.chars().collect();
        Self { at: t.len(), from: 0, t, fresh: vec![], tabs: false }
    }
    fn text(&self) -> String {
        self.t.iter().collect()
    }
    fn span(&self) -> (usize, usize) {
        (self.at.min(self.from), self.at.max(self.from))
    }
    fn put(&mut self, s: &str) {
        let (a, b) = self.span();
        let c: Vec<char> = s.chars().filter(|c| !c.is_control()).take(8000).collect();
        let n = c.len();
        self.t.splice(a..b, c);
        // Değişen yerden sonraki harfler kayar; silinenlerin hareketi biter
        self.fresh.retain_mut(|f| {
            if f.0 >= b { (f.0, f.1) = (f.0 - (b - a) + n, f.1 - (b - a) + n) }
            f.2.elapsed().as_secs_f32() < FADE && (f.1 <= a || f.0 >= a + n)
        });
        if n > 0 { self.fresh.push((a, a + n, Instant::now())) }
        (self.at, self.from) = (a + n, a + n);
    }
    fn go(&mut self, at: usize, keep: bool) {
        self.at = at.min(self.t.len());
        if !keep { self.from = self.at }
    }
    /// true: metin değişti
    fn key(&mut self, k: Key, m: ModifiersState) -> bool {
        let word = |t: &[char], mut p: usize, back: bool| {
            let sep = |c: char| !c.is_alphanumeric();
            if back {
                while p > 0 && sep(t[p - 1]) { p -= 1 }
                while p > 0 && !sep(t[p - 1]) { p -= 1 }
            } else {
                while p < t.len() && sep(t[p]) { p += 1 }
                while p < t.len() && !sep(t[p]) { p += 1 }
            }
            p
        };
        let (a, b) = self.span();
        let sh = m.shift_key();
        match k {
            Key::Back | Key::Del => {
                if a == b {
                    self.from = match (k == Key::Back, m.control_key()) { (true, false) => a.saturating_sub(1), (true, true) => word(&self.t, a, true), (false, false) => (a + 1).min(self.t.len()), _ => word(&self.t, a, false) };
                }
                self.put("");
                return true;
            }
            Key::Left => self.go(if a != b && !sh { a } else if m.control_key() { word(&self.t, self.at, true) } else { self.at.saturating_sub(1) }, sh),
            Key::Right => self.go(if a != b && !sh { b } else if m.control_key() { word(&self.t, self.at, false) } else { self.at + 1 }, sh),
            Key::Home => self.go(0, sh),
            Key::End => self.go(usize::MAX, sh),
            _ => {}
        }
        false
    }
}

enum Nav { New, To(usize), Same }
/// Geçmiş kaydı. `doc`: aynı belge içindeki gezinmeler (history.pushState) ortak numara taşır
struct Past { url: String, y: f32, web: bool, doc: u64 }

/// Sayfanın içinde kayan alan: yer, hedef, sayfaya bildirilen yer
struct Roll { at: [f32; 2], to: [f32; 2], sent: [f32; 2], seq: u32 }
struct Tab {
    id: u64,
    tx: Option<page::Worker>,
    scene: Option<Arc<Scene>>,
    url: String,
    own: bool,
    title: String,
    icon: Vec<[u8; 4]>,
    load: f32,
    /// Ekranda görünen ilerleme (yumuşatılmış)
    shown: f32,
    y: f32,
    to: f32,
    x: f32,
    seen: f32,
    /// Sayfanın içindeki kayan alanlar
    rolls: HashMap<Id, Roll>,
    hist: Vec<Past>,
    pos: usize,
    nav: Nav,
    back_to: Option<f32>,
    zoom: f32,
    w: f32,
    sel: Option<[(usize, usize); 2]>,
    /// Öteki motorla açma önerisi (nedeni)
    offer: Option<String>,
    asked: Option<Req>,
    // ---- sistem motoru ----
    /// Bu sekme sistem motorunda mı
    eng: bool,
    web: Option<View>,
    /// Görünümün ilk sayfasının geçmişteki yeri ve o sayfanın motordaki sırası
    base: usize,
    off: Option<i32>,
    used: Instant,
    /// Sayfa form gönderimiyle açıldı; başka motorda yeniden açmak formu tekrarlayamaz
    posted: bool,
    /// Gizli sekme: geçmişe, oturuma ve diske yazılmaz
    quiet: bool,
    /// Sabitlenmiş: en solda, yalnızca simgesiyle durur
    pin: bool,
    /// Sekme grubu; 0 grupsuz
    group: u32,
    /// Kullanıcı bu sayfaya yazı yazdı: kendiliğinden uyutulmaz
    typed: bool,
    /// Sayfayı çalıştıran kapalı süreç
    pid: u32,
    /// Farenin altındaki öğenin istediği imleç (ham girdili sayfalar)
    cursor: Option<CursorIcon>,
    /// Gelen son sahne henüz ekrana çizilmedi
    /// Gelip daha çizilmeyen sahne sayısı
    fresh: u8,
}
impl Tab {
    fn new(id: u64, url: &str, title: &str) -> Self {
        Tab { id, tx: None, scene: None, url: url.into(), own: url.starts_with("kizil:"), title: title.into(), icon: vec![], load: 1.0, shown: 1.0, y: 0.0, to: 0.0, x: 0.0, seen: 0.0, rolls: HashMap::new(), hist: vec![], pos: 0, nav: Nav::New, back_to: None, zoom: 1.0, w: 0.0, sel: None, offer: None, asked: None, eng: false, web: None, base: 0, off: None, used: Instant::now(), posted: false, quiet: false, pin: false, group: 0, typed: false, pid: 0, cursor: None, fresh: 0 }
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Act {
    Tab(usize), Shut(usize), New, Back, Fwd, Reload, Halt, Home, Addr, Star, Heart, Full, Engine, Menu, Pick(usize), Suggest(usize), Yes, No, Hint(bool), FindUp, FindDown, FindShut, Quiet, Split, Fill, Update, Later, Card,
    /// Güncelleme iletisi: basınca kapanır
    Hush,
    /// İndirilenler düğmesi, listesindeki satırın sağ düğmesi ve listeden çıkaran çarpısı
    Downs, Side(usize), Drop(usize),
    /// İndirilenler klasörü; tam ekran; açık sekmelerde arama; bellek göstergesi
    Folder, Wide, Tabs, Memory,
    /// Yer imleri çubuğu: yer imi, sığmayanların oku, aktarma düğmesi, çubuğu aç ya da kapat
    Mark(usize), Marks, Bring, Band,
    /// Eklentiler sayfası
    Ext,
    /// Açık siteyi araç çubuğuna sabitler; sabitlenmiş site; sığmayanların oku
    Pin, Site(usize), More,
    /// Sekme grubunun başlığı; dikey sekmeleri daraltma düğmesi; sayfa araçları
    Group(u32), Slim, Tools,
    /// Videoların kare hızı seçenekleri
    Ydkos,
}
#[derive(Clone)]
enum Do { Choose(Id, String), /** tarih seçme penceresi */ Cal(takvim::Go), Open(String, bool), Copy(String), CopySel, /** Yazı kutusunda Ctrl ile basılmış gibi yapılacak harf */ Field(&'static str), Act(Act), Own(&'static str), Zoom(f32), /** Videolara ara kare: seçenekleri göster ya da seç */ Fluid(Option<&'static str>), /** Videonun öteki seçenekleri: aç ya da kapat */ Film(&'static str), Find, Reopen, Fill(String), Beside(u64), Restart,
    /// Sekmeyi sabitler ya da bırakır
    Keep(u64),
    Group(G), Extra(X),
    File(u64), Site(String, bool), Unpin(String), Unmark(String), Love(String), Shift(String, isize), /** Eklentinin sağ tık öğesi */ Ext(String, serde_json::Value, serde_json::Value), None }
/// `top`: kaydırılınca en üstte kalan öğe, `pick`: klavyeyle seçilen. Yerleşimi ve çizimi cubuk.rs'dedir
struct Menu { at: (f32, f32), w: f32, items: Vec<(String, Do)>, top: usize, look: Look, pick: Option<usize>, cal: Option<takvim::Cal> }
/// Sistem motorunun üstünde duran küçük pencere: menü, öneriler ve arama kutusu burada görünür.
/// Kendi çizimi yoktur; ana tuvalin `at` bölümünü gösterir, fare de ana pencereye taşınır.
struct Pop { win: Rc<Window>, surf: softbuffer::Surface<Rc<Window>, Rc<Window>>, at: R, on: bool, key: bool, over: bool }
/// Kapatılan sekmenin küçülen görüntüsü
struct Ghost { at: usize, w: f32, full: f32, on: bool, title: String, icon: Vec<[u8; 4]> }
/// `data`: sayfanın kendi hazırladığı dosya; yoksa adresinden indirilir
struct Ask { name: String, size: u64, req: Req, quiet: bool, data: Option<Vec<u8>> }

/// Yan yana duran iki sekme (kimlikleri) ve soldakinin payı
#[derive(Clone, Copy, PartialEq)]
struct Pair { a: u64, b: u64, at: f32 }

/// Parmak basılı tutulunca sağ tık menüsünün açılma süresi
const HOLD: Duration = Duration::from_millis(550);
/// Parmak bundan az oynadıysa dokunuş sayılır (tahtalarda parmak titrer)
const SLOP: f32 = 12.0;
/// Kalkmış parmağın sekme kimliği yerine konan değer
const GONE: u64 = u64::MAX;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Use {
    /// Dokunuş mu, kaydırma mı, basılı tutma mı henüz belli değil
    Wait,
    /// Sayfayı (sekme kimliği) ya da içindeki bir alanı kaydırıyor
    Roll(u64, Option<Id>),
    /// Dikey sekmeleri kaydırıyor
    Side,
    /// Açık menüyü kaydırıyor (biriken yol)
    Menu(f32),
    /// Kaydırma çubuğunu ya da iki sayfanın arasındaki tutamacı tutuyor
    Grip,
    /// Hareketi sayfaya olduğu gibi iletiliyor: (sekme kimliği, hareket sayfanın mı)
    Page(u64, bool),
    /// Bu parmağın işi bitti
    Done,
}
/// Ekrana dokunan ilk parmak
struct Finger { id: u64, from: (f32, f32), at: (f32, f32), since: Instant, last: Instant, speed: (f32, f32), how: Use }

struct App {
    ctx: Arc<page::Ctx>,
    /// KızılFire'daki oturumların dosyası
    logins: Arc<hatir::Keep>,
    /// Gizli sekmelerin ayrı ağı, sistem motoru ve motor seçimleri; son gizli sekme kapanınca boşaltılır
    qctx: Arc<page::Ctx>,
    qweb: Option<Shared>,
    qsites: HashMap<String, bool>,
    pair: Option<Pair>,
    /// Aradaki tutamaç sürükleniyor (son yerleşim zamanı)
    seam: Option<Instant>,
    /// Klavye araç çubuğundan ayrılınca öne geçecek sekme
    want: Option<u64>,
    vault: Vault,
    /// Aktarılan şifre dosyası; kullanıcı isterse silinir
    csv: Option<PathBuf>,
    /// Aktarılacaklar: yer imleri, geçmiş, açık sekmeler
    take: [bool; 3],
    /// Gizli aktarıcının kapısı
    qport: u16,
    found: Option<Vec<import::Profile>>,
    _rt: tokio::runtime::Runtime,
    proxy: EventLoopProxy<Msg>,
    win: Option<Rc<Window>>,
    surf: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    cv: Canvas,
    cam: Cam,
    sh: Shaper,
    s: Store,
    tabs: Vec<Tab>,
    cur: usize,
    next: u64,
    k: f32,
    mouse: (f32, f32),
    /// Farenin pencereden çıktığı yer
    left: (f32, f32),
    mods: ModifiersState,
    hot: Vec<(R, Act)>,
    addr: Option<Edit>,
    sugg: Vec<(String, String)>,
    pick: usize,
    find: Option<(Edit, usize)>,
    menu: Option<Menu>,
    asks: Vec<Ask>,
    downs: Vec<Down>,
    shelf: Shelf,
    say: Option<(String, Instant)>,
    /// Chromium bu oturumda henüz açılmadı (Windows'ta ilki pencereyi bekletir)
    cold: bool,
    /// Chromium açılınca söylenecek
    later_say: Option<String>,
    press: Option<((f32, f32), bool)>,
    finger: Option<Finger>,
    /// Ham girdili sayfaya dokunan öteki parmaklar: (parmak, sekme kimliği)
    others: Vec<(u64, u64)>,
    /// Ham girdili sayfada basılı duran fare düğmeleri (1 sol, 2 sağ, 4 orta) ve basıldığı sekme
    held: Option<(u64, u8)>,
    /// Farenin üstünde olduğu bildirilen ham girdili sekme, altındaki bağlantı, kaydırma çubuğunda mı
    inside: Option<(u64, Option<Id>, bool)>,
    /// Sayfaların değişen yerleri (pencerenin pikselleriyle); yalnızca buralar yeniden çizilir
    hurt: Vec<R>,
    bar: Option<f32>,
    /// Tutulan iç kaydırma çubuğu ve en son çevrilen alan
    grip: Option<(Id, bool, f32)>,
    wheel: Option<(Instant, u64, Option<Id>)>,
    dbl: (Instant, (f32, f32)),
    /// Aynı yere art arda kaçıncı basış
    taps: u8,
    closed: Vec<String>,
    icons: HashMap<(&'static str, u32, u32), Vec<[u8; 4]>>,
    logo: Vec<[u8; 4]>,
    last: Instant,
    live: bool,
    clip: Option<arboard::Clipboard>,
    first: Option<String>,
    dirty: Option<Instant>,
    web: Option<Shared>,
    docs: u64,
    popup: Instant,
    hover: Instant,
    /// Açık menü ya da öneri listesi için sayfanın aşağı kaydırıldığı pay
    push: f32,
    pop: Option<Pop>,
    ghosts: Vec<Ghost>,
    /// Pencere odağı kaybetti; açılır pencereye geçmediyse menüler kapanır
    lost: Option<Instant>,
    /// Güncelleme ayarı, bekleyen haber ve "yeniden başlat" isteği
    up: Arc<update::Switch>,
    news: Option<News>,
    /// Güncelleme sorusu ekranda mı
    card: bool,
    /// Güncelleme taranırken ve inerken sol üstte duran ileti
    note: Option<Note>,
    again: bool,
    /// Güncellemeden sonraki ilk açılışın animasyonu
    intro: Option<Intro>,
    /// Yazı alanındaki imlecin kayması: (alan, nereden, nereye, ne zaman)
    glide: Option<(&'static str, f32, f32, Instant)>,
    /// Yalnızca yazı alanı hareketli: sonraki karede bütün pencere değil bu bölüm çizilir
    typing: Option<R>,
    /// Yalnızca üstteki çubuk hareketli (yükleme çizgisi, dönen noktalar); sayfa yeniden çizilmez
    strip: bool,
    /// Yalnızca sayfa kayıyor
    slide: bool,
    /// Tuvalde duran sayfaların yeri: (sekme, görünen alan, sol, üst, ölçek)
    seats: Vec<(u64, R, f32, f32, f32)>,
    /// Pencerenin bütünü yeniden çizilmeli
    whole: std::cell::Cell<bool>,
    /// Kılavuzdaki "Yerini göster": aydınlatılan yer
    lamp: Option<(&'static guide::Topic, Instant)>,
    /// KızılFire sayfası bütün ekranı kaplıyor: (sekme, pencere önceden de tam ekran mıydı)
    wide: Option<(u64, bool)>,
    /// Sekme grupları ve dikey sekmeler (sekme.rs), öteki özellikler (ozellik.rs)
    sek: Strip,
    cub: Cubuk,
    fx: Smooth,
    ext: Rest,
    /// Chrome eklentileri (BETA)
    adds: ekler::Addons,
    /// Son saniyelerde yakalanan hatalar
    falls: Vec<Instant>,
}

pub fn svg_icon(n: &str) -> &'static str {
    match n {
        "geri" => "M15 5l-7 7 7 7",
        "ileri" => "M9 5l7 7-7 7",
        "yenile" => "M19 12a7 7 0 1 1-2.1-5M19 4v4.5h-4.5",
        "dur" | "kapat" => "M6.5 6.5l11 11M17.5 6.5l-11 11",
        "eksi" => "M5.500 12h13",
        "ayar" => "M12 9a3 3 0 1 0 .01 0M12 3.500v2.500M12 18v2.500M3.500 12H6M18 12h2.500M6 6l1.800 1.800M16.200 16.200L18 18M18 6l-1.800 1.800M7.800 16.200L6 18",
        "bilgi" => "M12 4.500a7.500 7.500 0 1 0 .01 0M12 11v5M12 8v.3",
        "kopya" => "M9 9h10.500v10.500H9zM15 9V4.500H4.500V15H9",
        "cop" => "M5 7h14M9.500 7V4.500h5V7M7 7l.8 12.500h8.400L17 7M10.300 10.500v5.500M13.700 10.500v5.500",
        "gerial" => "M8.500 5L4.500 9l4 4M4.500 9h9a5 5 0 0 1 0 10H8",
        "kalem" => "M5 19l1-4L16 5l3 3L9 18z",
        "motor" => "M12 3.500c.5 3.500 5 5.500 5 10a5 5 0 0 1-10 0c0-2 1-3.300 2-4.200.3 1.500 1 2.200 1.700 2.400C10.500 8.500 10.800 6 12 3.500z",
        "cubuk" => "M4 5.500h16v13H4zM4 10h16M6.500 7.800h3M12 7.800h2.500",
        "sekmeler" => "M4 9.500h16v9.500H4zM6 6.800h12M8 4.200h8",
        "tamekran" => "M4.500 9V4.500H9M15 4.500h4.500V9M19.500 15v4.500H15M9 19.500H4.500V15",
        "eklenti" => "M5 9h4V7.500a2 2 0 1 1 4 0V9h4v4h-1.500a2 2 0 1 0 0 4H17v3H5v-4h1a2 2 0 1 0 0-4H5z",
        "arti" => "M12 5.5v13M5.5 12h13",
        "ara" | "bul" => "M10.500 5a5.500 5.500 0 1 0 .01 0M14.500 14.500L19.500 19.500",
        // YDKOS'un logosu: arkasında yeni kare beliren oynatma karesi
        "ydkos" => "M8 4.500h12v11H8zM4 8.500v11h12M12.500 7.500l4 2.500-4 2.500z",
        "buyut" => "M10.500 5a5.500 5.500 0 1 0 .01 0M14.500 14.500L19.500 19.500M10.500 8v5M8 10.500h5",
        "saat" => "M12 4.500a7.500 7.500 0 1 0 .01 0M12 8v4.500l3 2",
        "indir" => "M12 4.500v10M8 11l4 4 4-4M5.500 19h13",
        "dosya" => "M7 4.500h6.500L17.500 8.500V19.500H7zM13.500 4.500v4h4",
        "klasor" => "M4 6.500h5.500l2 2.500H20v9.500H4z",
        "igne" => "M9 4.500h6M10 4.500v5.500L7 13.500v1h10v-1L14 10V4.500M12 14.500v5.500",
        "aktar" => "M4.500 9h14M15 5.500L18.500 9 15 12.500M19.500 16h-14M9 12.500L5.500 16 9 19.500",
        "klavye" => "M3.500 7h17v10.500h-17zM7 10.500h.1M10.300 10.500h.1M13.600 10.500h.1M17 10.500h.1M8 14.200h8",
        "ev" => "M4.5 11.5L12 5l7.5 6.5M6.5 10v9h11v-9",
        "yan" => "M4.5 5.500h15v13h-15zM12 5.500v13",
        "anahtar" => "M8 11.500a3.500 3.500 0 1 0 0 .1M11.500 11.500H20M17 11.500v3.500",
        "gizli" => "M3.500 11h17M7 11l1.500-5h7l1.500 5M7.500 14a2.300 2.300 0 1 0 .01 0M16.500 14a2.300 2.300 0 1 0 .01 0M9.800 16h4.400",
        "kalp" => "M12 19.500C7.500 16 4.500 13 4.500 9.500C4.500 7 6.300 5.300 8.500 5.300C10 5.300 11.300 6.100 12 7.400C12.700 6.100 14 5.300 15.500 5.300C17.700 5.300 19.500 7 19.500 9.500C19.500 13 16.500 16 12 19.500z",
        "yildiz" => "M12 4.5l2.3 4.8 5.2.7-3.8 3.6.9 5.2-4.6-2.5-4.6 2.5.9-5.2L4.5 10l5.2-.7z",
        "kilit" => "M7 11h10v8H7zM9 11V8.5a3 3 0 0 1 6 0V11",
        "uyari" => "M12 4.5l8.5 15h-17zM12 10v4.5M12 16.8v.4",
        "menu" => "M5 7h14M5 12h14M5 17h14",
        "tam" => "M10 6H5.5v12.5H18V14M13.5 5H19v5.5M19 5l-8 8",
        "yukari" => "M6 15l6-6 6 6",
        "asagi" => "M6 9l6 6 6-6",
        "araclar" => "M4.500 7.500h9M17.500 7.500h2M4.500 16.500h2M10.500 16.500h9M13.500 7.500a2 2 0 1 0 4 0a2 2 0 1 0-4 0M6.500 16.500a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
        "kitap" => "M12 7c-2-1.500-4.500-2-7.500-2v12.500c3 0 5.500.500 7.500 2M12 7c2-1.500 4.500-2 7.500-2v12.500c-3 0-5.500.500-7.500 2zv12.500",
        "ay" => "M19 14.500A7.500 7.500 0 0 1 9.500 5a7.500 7.500 0 1 0 9.500 9.500z",
        "kamera" => "M4 8h4l1.500-2.500h5L16 8h4v11H4zM12 10.500a2.800 2.800 0 1 0 .01 0",
        "gosterge" => "M5 18a8.500 8.500 0 1 1 14 0M12 14l3.500-4.500",
        "renk" => "M12 4.500c3 3.800 5 6.300 5 9a5 5 0 0 1-10 0c0-2.700 2-5.200 5-9z",
        "grup" => "M4.500 6h6v5h-6zM13.500 6h6v5h-6zM4.500 14h15M4.500 17.500h9",
        "dikey" => "M4.500 5.500h15v13h-15zM10 5.500v13M6.500 8.500h1.500M6.500 11.500h1.500M6.500 14.500h1.500",
        "supurge" => "M14.500 4.500l-3.500 7M8 11.500l6.500 2.500M7.500 12c-1 3-2 5-3.500 6.500h9c1-1.500 1.800-3 2-5",
        "kalkan" => "M12 4l7 2.5v5c0 4.2-2.8 7-7 8.5-4.2-1.500-7-4.300-7-8.500v-5z",
        _ => "",
    }
}

/// Yazılanı adrese çevirir; adres değilse arama yapar
pub fn go_to(t: &str, engine: &str) -> String {
    let t = t.trim();
    if let Some(f) = crate::dosya::typed(t) { return f }
    if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("kizil:") {
        if let Ok(u) = Url::parse(t) {
            return u.to_string();
        }
    }
    let host = t.split(['/', '?', '#', ':']).next().unwrap_or("");
    let ip = host.parse::<std::net::IpAddr>().is_ok();
    let name = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.rsplit('.').next().is_some_and(|x| x.len() > 1 && !x.chars().all(|c| c.is_ascii_digit()));
    if !t.contains(char::is_whitespace) && (ip || name || host == "localhost") && !t.contains('@') {
        let pre = if ip || host == "localhost" { "http" } else { "https" };
        if let Ok(u) = Url::parse(&format!("{pre}://{t}")) {
            return u.to_string();
        }
    }
    let q: String = url::form_urlencoded::byte_serialize(t.as_bytes()).collect();
    match engine {
        "ddg" => format!("https://html.duckduckgo.com/html/?q={q}"),
        "mojeek" => format!("https://www.mojeek.com/search?q={q}"),
        "wiki" => format!("https://tr.wikipedia.org/w/index.php?search={q}"),
        _ => format!("https://www.google.com/search?q={q}"),
    }
}

fn mb(n: u64) -> String {
    if n >= 1 << 20 { format!("{:.1} MB", n as f64 / 1048576.0) } else { format!("{} KB", n.div_ceil(1024)) }
}
fn risky(n: &str) -> bool {
    let x = n.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    ["exe", "msi", "bat", "cmd", "com", "scr", "ps1", "vbs", "js", "jse", "wsf", "hta", "lnk", "reg", "jar", "dll", "iso", "img", "appx", "msix", "apk", "dmg", "pkg", "sh"].contains(&x.as_str())
}

/// Adresi Chromium'lu Kızıl'da (yanında duruyorsa) ya da varsayılan tarayıcıda açar. Kabuk kullanılmaz.
fn full(u: &str) -> bool {
    let Some(u) = Url::parse(u).ok().filter(|u| matches!(u.scheme(), "http" | "https")) else { return false };
    let u = u.as_str();
    use std::process::Command;
    if cfg!(windows) {
        let near = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).find(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            n.starts_with("kizil") && n.ends_with(".exe") && (n.contains("0.2.") || n == "kizil.exe")
        });
        if let Some(p) = near.filter(|p| std::env::current_exe().ok().as_ref() != Some(p)) {
            if Command::new(p).arg(u).spawn().is_ok() {
                return true;
            }
        }
        return Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).spawn().is_ok();
    }
    Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(u).spawn().is_ok()
}
fn reveal(p: &std::path::Path) {
    use std::process::Command;
    let _ = if cfg!(windows) { Command::new("explorer").arg("/select,").arg(p).spawn() } else if cfg!(target_os = "macos") { Command::new("open").arg("-R").arg(p).spawn() } else { Command::new("xdg-open").arg(p.parent().unwrap_or(p)).spawn() };
}

pub fn run(first: Option<String>) {
    web::sweep();
    let mut ev = EventLoop::<Msg>::with_user_event();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        ev.with_x11();
        // Görünümlerin zararsız X11 hataları programı kapatmasın
        winit::platform::x11::register_xlib_error_hook(Box::new(|_, _| true));
    }
    let ev = match ev.build() { Ok(e) => e, Err(e) => return store::log(&format!("olay döngüsü: {e}")) };
    let s = Store::open();
    tema::load(&s);
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(4).enable_all().build() else { return };
    wish(&s);
    let net = Net::new(&s.dns());
    net.adblock.store(s.on("adblock", true), Relaxed);
    net.https_only.store(s.on("https", false), Relaxed);
    // Dosya listesi pencereyi bekletmeden okunur
    let kept = net.kept.clone();
    std::thread::spawn(move || kept.open(store::data().join("onbellek")));
    let fonts = Fonts::load();
    let ctx = Arc::new(page::Ctx { net: net.clone(), fonts: fonts.clone(), rt: rt.handle().clone(), js: std::sync::atomic::AtomicBool::new(s.on("js", true)), shelf: Default::default(), kutu: uzak::able() });
    let logins = hatir::Keep::start(store::data().join("oturumlar"), ctx.clone(), s.on("logins", true));
    let qnet = net.quiet(&s.dns());
    qnet.adblock.store(s.on("adblock", true), Relaxed);
    qnet.https_only.store(s.on("https", false), Relaxed);
    let qctx = Arc::new(page::Ctx { net: qnet, fonts: fonts.clone(), rt: rt.handle().clone(), js: std::sync::atomic::AtomicBool::new(s.on("js", true)), shelf: Default::default(), kutu: uzak::able() });
    let proxy = ev.create_proxy();
    // Sistemin şifre kasası bekletebilir; pencere onu beklemez
    let p4 = proxy.clone();
    std::thread::spawn(move || { let mut v = Vault::new(vault_file()); v.load(); let _ = p4.send_event(Msg::Vault(Box::new(v))); });
    let p2 = proxy.clone();
    std::thread::spawn(move || {
        *net.block.write().unwrap() = net::Block::load();
        let _ = p2.send_event(Msg::Ready);
    });
    let p3 = proxy.clone();
    store::listen(rt.handle(), move |u| drop(p3.send_event(Msg::Again(u))));
    let up = Arc::new(update::Switch::default());
    up.on.store(s.on("update", true), Relaxed);
    let exe = update::exe();
    let p4 = proxy.clone();
    update::start(rt.handle(), ctx.net.clone(), up.clone(), move |n, asked| drop(p4.send_event(Msg::News(n, asked))));
    let logo = paint::decode(surum::logo().as_bytes(), 64, 64, &fonts.db).unwrap_or_default();
    let mut a = App {
        ctx, qctx, logins, qweb: None, qsites: HashMap::new(), pair: None, seam: None, want: None, vault: Vault::new(vault_file()), csv: None, take: [true; 3], qport: 0, found: None, _rt: rt, proxy, win: None, surf: None, cv: Canvas::new(1, 1), cam: Cam::default(), sh: Shaper::new(fonts), s, tabs: vec![], cur: 0, next: 1, k: 1.0, mouse: (0.0, 0.0), left: (-1.0, -1.0), mods: ModifiersState::empty(), hot: vec![], addr: None, sugg: vec![], pick: usize::MAX, find: None, menu: None, asks: vec![],
        falls: vec![], adds: ekler::Addons::new(), sek: Strip::default(), cub: Cubuk::default(), fx: Smooth::default(), ext: Rest::default(), wide: None, downs: vec![], strip: false, slide: false, seats: vec![], shelf: Shelf::default(), say: None, cold: cfg!(windows), later_say: None, press: None, finger: None, others: vec![], held: None, inside: None, hurt: vec![], bar: None, grip: None, wheel: None, dbl: (Instant::now() - Duration::from_secs(9), (0.0, 0.0)), taps: 0, closed: vec![], icons: HashMap::new(), logo, last: Instant::now(), live: false, clip: arboard::Clipboard::new().ok(), first, dirty: None, web: None, docs: 0, popup: Instant::now() - Duration::from_secs(9), hover: Instant::now(), push: 0.0, pop: None, ghosts: vec![], lost: None, up, news: None, card: false, note: None, again: false, intro: None, glide: None, typing: None, whole: true.into(), lamp: None,
    };
    a.model();
    a.recall();
    a.begin_addons();
    let _ = ev.run_app(&mut a);
    update::settled();
    a.keep();
    a.adds.hub.flush(true);
    a.logins.save();
    store::closed();
    // Görünümler pencereden önce kapanmalı
    a.tabs.clear();
    (a.web, a.qweb, a.pop) = (None, None, None);
    let again = a.again;
    drop(a);
    web::sweep();
    if let Some(x) = exe.filter(|_| again) {
        if let Err(e) = std::process::Command::new(x).spawn() { store::log(&format!("yeniden başlatılamadı: {e}")) }
    }
}
fn vault_file() -> PathBuf {
    store::data().join("sifreler.bin")
}

/// Ayarlardaki video seçimlerini oynatıcılara bildirir
fn wish(s: &Store) {
    let w = &crate::film::WISH;
    w.fps.store(s.str("fps", "0").parse().unwrap_or(0), Relaxed);
    w.net.store(s.on("net", false), Relaxed);
    w.stats.store(s.on("stats", false), Relaxed);
}

impl App {
    fn size(&self) -> (f32, f32) {
        self.win.as_ref().map_or((1000.0, 700.0), |w| { let s = w.inner_size(); (s.width as f32 / self.k, s.height as f32 / self.k) })
    }
    fn paint(&self) {
        self.whole.set(true);
        self.redraw();
    }
    /// Üstteki çubuk hareket ederken yalnızca onu yeniler
    fn bar_only(&mut self) {
        let (w, _) = self.size();
        if self.webby() || self.addr.is_some() || self.find.is_some() || self.menu.is_some() { return self.paint() }
        let k = self.k;
        self.hurt.push(R::new(0.0, 0.0, (w * k).ceil(), (top_h() * k).ceil()));
        if side() > 0.0 { let h = self.size().1; self.hurt.push(R::new(0.0, (top_h() * k).floor(), (side() * k).ceil(), ((h - top_h()) * k).ceil())) }
        self.redraw();
    }
    fn redraw(&self) {
        if let Some(w) = &self.win { w.request_redraw() }
    }
    fn tab(&mut self) -> &mut Tab {
        let i = self.cur.min(self.tabs.len() - 1);
        &mut self.tabs[i]
    }
    fn send(&self, i: usize, c: Cmd) {
        if let Some(t) = self.tabs.get(i).and_then(|t| t.tx.as_ref()) { let _ = t.send(c); }
    }
    fn measure(&self, i: usize) {
        let r = self.pane(i);
        let z = self.tabs[i].zoom;
        self.send(i, Cmd::Size(r.w.max(200.0) / z, r.h.max(100.0) / z, self.k * z));
    }
    /// Görünen sekmelerin yerini ve boyunu yeniler
    fn fit(&self) {
        self.lean();
        for i in 0..self.tabs.len() { if self.seen(i) { self.measure(i) } }
        self.place();
    }

    // ---- yan yana iki sayfa ----

    fn index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }
    /// Seçili sekmenin yanında duran sekme
    fn mate(&self) -> Option<usize> {
        let (p, id) = (self.pair?, self.tabs.get(self.cur)?.id);
        if id == p.a { self.index(p.b) } else if id == p.b { self.index(p.a) } else { None }
    }
    /// Ekranda görünüyor mu?
    fn seen(&self, i: usize) -> bool {
        i == self.cur || self.mate() == Some(i)
    }
    /// Ekranda sistem motoruyla açık sayfa var mı?
    fn webby(&self) -> bool {
        self.tabs.iter().enumerate().any(|(i, t)| t.web.is_some() && self.seen(i))
    }
    /// Sekmenin sayfasının penceredeki yeri
    fn pane(&self, i: usize) -> R {
        let (w, h) = self.size();
        let id = self.tabs.get(i).map_or(0, |t| t.id);
        if self.wide.is_some_and(|q| q.0 == id) { return R::new(0.0, 0.0, w, h) }
        match self.pair { Some(p) if id == p.a || id == p.b => half(p.at, side(), w, h, id == p.b), _ => R::new(side(), top_h(), w - side(), h - top_h()) }
    }
    /// Sayfası bütün ekranı kaplayan sekme
    fn film(&self) -> Option<usize> {
        self.index(self.wide?.0).filter(|i| self.seen(*i) && !self.tabs[*i].eng)
    }
    /// Sayfaların başladığı yer; tam ekranda çubuklar görünmez
    fn top(&self) -> f32 {
        if self.film().is_some() { 0.0 } else { top_h() }
    }
    /// Sayfanın tam ekranından çıkar
    fn narrow(&mut self) {
        let Some((id, was)) = self.wide.take() else { return };
        self.say = None;
        if let Some(w) = self.win.as_ref().filter(|_| !was) { w.set_fullscreen(None) }
        if let Some(i) = self.index(id) { self.send(i, Cmd::Full(false)) }
        self.fit();
        self.paint();
    }
    fn pane_at(&self, x: f32, y: f32) -> Option<usize> {
        if let Some(i) = self.film() { return Some(i) }
        [Some(self.cur), self.mate()].into_iter().flatten().find(|i| self.pane(*i).has(x, y))
    }
    /// Fare iki sayfanın arasındaki tutamaçta mı?
    fn on_grip(&self, x: f32, y: f32) -> bool {
        let Some(p) = self.pair.filter(|_| self.mate().is_some() && self.film().is_none()) else { return false };
        y > top_h() && (x - seam_at(p.at, side(), self.size().0)).abs() <= GAP / 2.0 + 1.0
    }
    /// Yan yana duranlardan ötekine geçer; ikisi de ekranda kalır
    fn aim(&mut self, i: usize) {
        if i == self.cur || i >= self.tabs.len() { return }
        self.keys();
        self.cur = i;
        (self.addr, self.menu, self.find, self.want) = (None, None, None, None);
        self.sugg.clear();
        self.name();
        if let Some(v) = &self.tabs[i].web { v.focus() }
        self.paint();
    }
    /// Seçili sekmeyi `other` ile yan yana gösterir; verilmezse yanına yeni sekme açar
    fn split(&mut self, other: Option<u64>) {
        let c = self.cur;
        let (a, quiet) = (self.tabs[c].id, self.tabs[c].quiet);
        self.pair = None;
        let b = match other.filter(|o| *o != a && self.index(*o).is_some()) {
            Some(b) => b,
            None => {
                self.open_as(HOME, true, None, quiet);
                // Yeni sekme çubukta da eşinin yanında dursun
                let mut t = self.tabs.remove(self.cur);
                t.group = self.tabs[c].group;
                let b = t.id;
                let at = (c + 1).max(self.pins());
                self.tabs.insert(at, t);
                self.cur = at;
                b
            }
        };
        self.pair = Some(Pair { a, b, at: 0.5 });
        let typing = self.addr.take();
        self.show(self.cur);
        if other.is_none() { self.addr = typing }
        self.fit();
        self.later();
    }
    /// Yan yana görünümü bitirir; seçili sekme bütün pencereyi kaplar
    fn join(&mut self) {
        let m = self.mate();
        self.pair = None;
        if let Some(m) = m { self.hide(m) }
        self.fit();
        self.trim();
        self.later();
        self.paint();
    }
    fn hide(&mut self, i: usize) {
        self.tabs[i].scene = None;
        self.tabs[i].used = Instant::now();
        self.send(i, Cmd::Show(false));
        ozellik::spare();
    }

    // ---- gizli sekmeler ----

    /// Sekmenin ağı ve betik deposu
    fn ctx(&self, quiet: bool) -> &Arc<page::Ctx> {
        if quiet { &self.qctx } else { &self.ctx }
    }
    /// Son gizli sekme de kapandıysa ondan kalan her şeyi siler
    fn hush(&mut self) {
        if self.tabs.iter().any(|t| t.quiet) { return }
        self.asks.retain(|a| !a.quiet);
        self.downs.retain(|d| !d.quiet || d.end.is_none());
        self.qweb = None;
        self.qsites.clear();
        self.qctx.net.forget();
        if let Ok(mut m) = self.qctx.shelf.lock() { m.clear() }
    }
    /// Sitenin motorunu hatırlar; gizli sekmede yalnızca oturum boyunca
    fn learn(&mut self, i: usize, site: &str, web: bool) {
        if self.tabs[i].quiet { self.qsites.insert(site.into(), web); } else { self.s.set_engine(site, Some(if web { "web" } else { "own" })); self.later() }
    }
    fn chosen(&self, site: &str, quiet: bool) -> Option<bool> {
        self.qsites.get(site).copied().filter(|_| quiet).or_else(|| self.s.engine(site).map(|e| e == "web"))
    }

    // ---- kayıtlı şifreler ----

    /// Seçili sekmedeki sitenin kayıtlı kullanıcı adları
    fn logins(&self) -> Vec<String> {
        let Some(t) = self.tabs.get(self.cur).filter(|t| !t.own) else { return vec![] };
        vault::host(&t.url).and_then(|h| self.vault.names.get(&h).cloned()).unwrap_or_default()
    }
    fn fill(&mut self, user: &str) {
        let c = self.cur;
        let u = self.tabs[c].web.as_ref().map_or_else(|| self.tabs[c].url.clone(), |v| v.url());
        match self.vault.get(&u, user) {
            Ok(Some(l)) => {
                if let Some(v) = &self.tabs[c].web { v.run(&vault::script(&l)); v.focus() } else { self.send(c, Cmd::Fill(Box::new(l))) }
                self.tell("Giriş bilgileri dolduruldu; göndermeden önce bak");
            }
            Ok(None) => self.tell("Bu giriş güvenli (https) sayfa için kaydedilmiş, burada doldurulmadı"),
            Err(e) => self.tell(e),
        }
    }
    fn tell(&mut self, t: impl Into<String>) {
        self.say = Some((t.into(), Instant::now()));
        self.paint();
    }
    /// YDKOS açıksa kapalı modelini hazırlar
    fn model(&self) {
        if crate::film::WISH.fps.load(Relaxed) > 0 { crate::model::want(self._rt.handle(), self.ctx.net.clone()) }
    }
    /// Video ayarlarını oynayan videolara iletir
    fn fluid(&self) {
        wish(&self.s);
        self.model();
        for v in self.tabs.iter().filter_map(|t| t.web.as_ref()) { v.fluid() }
    }
    fn later(&mut self) {
        self.dirty.get_or_insert(Instant::now() + Duration::from_secs(20));
    }
    fn keep(&mut self) {
        let l: Vec<&Tab> = self.tabs.iter().filter(|t| t.url != HOME && !t.quiet && !self.is_small(t.id)).collect();
        let at = |id: u64| l.iter().position(|t| t.id == id);
        self.s.v["split"] = self.pair.and_then(|p| Some(json!([at(p.a)?, at(p.b)?, p.at]))).unwrap_or_default();
        self.s.v["tabs"] = json!(l.iter().map(|t| json!([t.url, t.title, t.pin, t.group])).collect::<Vec<_>>());
        self.note_groups();
        self.note_downs();
        self.note_icons();
        self.s.save();
        self.dirty = None;
    }

    // ---- sekmeler ----

    fn open(&mut self, url: &str, show: bool, req: Option<Req>) {
        self.open_as(url, show, req, false)
    }
    fn open_as(&mut self, url: &str, show: bool, req: Option<Req>, quiet: bool) {
        let id = self.next;
        self.next += 1;
        // Açılışta seçili sekme yoktur; adresle başlatılınca o sayfa en sona eklenir
        let next = self.cur.min(self.tabs.len().wrapping_sub(1)).wrapping_add(1);
        let at = if self.tabs.is_empty() { 0 } else if show && url == HOME { self.tabs.len() } else { next.max(self.pins()) };
        let mut t = Tab::new(id, url, if quiet { "Gizli sekme" } else { "Yeni sekme" });
        (t.asked, t.shown, t.own, t.quiet) = (req, 0.0, true, quiet);
        // Gruptaki sayfadan açılan bağlantı aynı grupta kalır
        if let Some(c) = self.tabs.get(self.cur).filter(|_| at == next) { t.group = c.group }
        self.tabs.insert(at, t);
        for g in &mut self.ghosts { if g.at > at || g.at == at && at < self.tabs.len() - 1 { g.at += 1 } }
        if show { self.show(at) } else { self.wake(at); self.send(at, Cmd::Show(false)) }
    }
    /// Uyuyan sekmeyi başlatır ve sayfasını yükler
    fn wake(&mut self, i: usize) {
        let t = &mut self.tabs[i];
        if t.tx.is_some() || t.web.is_some() {
            return;
        }
        let r = t.asked.take();
        let u = t.url.clone();
        if !t.hist.is_empty() { t.nav = Nav::Same }
        // Geçmişi olan sekme kaldığı motorda uyanır
        let (eng, quiet) = (t.eng, t.quiet);
        let url = Url::parse(&u).ok();
        if let Some(url) = url.as_ref().filter(|x| r.as_ref().is_none_or(|r| r.body.is_none()) && (eng || self.pick(x, quiet))) {
            let url = url.clone();
            return self.to_web(i, &url);
        }
        self.worker(i);
        match r {
            Some(r) => { self.tabs[i].load = 0.05; self.tabs[i].posted = r.body.is_some(); self.send(i, Cmd::Go(r)) }
            None => self.load(i, &u),
        }
    }
    /// Sekmeyi kendi motorumuza hazırlar
    fn worker(&mut self, i: usize) {
        let (p, id) = (self.proxy.clone(), self.tabs[i].id);
        if self.tabs[i].web.is_some() { self.drop_downs(id) }
        let t = &mut self.tabs[i];
        (t.web, t.eng, t.pid) = (None, false, 0);
        if t.tx.is_some() { return }
        self.tabs[i].tx = Some(page::start(self.ctx(self.tabs[i].quiet).clone(), self.s.on("dark", true), move |e| drop(p.send_event(Msg::Page(id, e)))));
        self.measure(i);
        if !self.seen(i) { self.send(i, Cmd::Show(false)) }
    }
    fn show(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let was = [Some(self.cur).filter(|c| *c < self.tabs.len()), self.mate()];
        // Gizlenen sayfada kalan klavye geri alınır, yoksa yeni sekmeye yazı yazılamaz
        if self.cur != i && self.cur < self.tabs.len() { self.keys() }
        self.cur = i;
        let g = self.tabs[i].group;
        if let Some(g) = self.sek.groups.iter_mut().find(|x| x.id == g) { g.shut = false }
        self.sek.reveal = true;
        for c in was.into_iter().flatten() { if !self.seen(c) { self.hide(c) } }
        (self.addr, self.menu, self.find, self.want) = (None, None, None, None);
        self.sugg.clear();
        for i in [Some(i), self.mate()].into_iter().flatten() {
            if self.tabs[i].tx.is_none() && self.tabs[i].web.is_none() { self.wake(i) } else if !self.tabs[i].eng { self.measure(i); self.send(i, Cmd::Show(true)) }
        }
        if self.tabs[i].url == HOME && self.tabs[i].hist.is_empty() {
            self.addr = Some(Edit::new(""));
        }
        self.name();
        self.place();
        match &self.tabs[i].web { Some(v) if self.addr.is_none() => v.focus(), _ => {} }
        self.trim();
        self.paint();
    }

    // ---- motor seçimi ----

    /// Bu adres sistem motorunda mı açılsın?
    fn pick(&self, u: &Url, quiet: bool) -> bool {
        if !u.scheme().starts_with("http") || crate::eklenti::ours(u) { return false }
        let site = self.chosen(&web::key(u), quiet);
        match self.s.str("engine", "auto").as_str() {
            "own" => site == Some(true),
            "web" => site != Some(false),
            _ => site.unwrap_or_else(|| web::heavy(u)),
        }
    }
    /// Aynı sekmede sistem motoruyla açar
    fn to_web(&mut self, i: usize, u: &Url) {
        let Some(win) = self.win.clone() else { return };
        if !web::available() {
            self.tell(if full(u.as_str()) { "Bu bilgisayarda WebView2 yok; site varsayılan tarayıcıda açıldı." } else { "Bu site için WebView2 gerekiyor." });
            if self.tabs[i].tx.is_none() { self.worker(i); self.load_own(i, "kizil:baslat") }
            return;
        }
        let id = self.tabs[i].id;
        // WebView2'nin makinedeki ilk açılışı pencereyi saniyelerce durdurur (ölçülen 9 sn); önce haber verilir
        if std::mem::take(&mut self.cold) {
            self.tell(format!("{} hazırlanıyor, ilk açılış biraz sürebilir…", web::NAME));
            if let Some((_, at)) = &mut self.say { *at = at.checked_sub(Duration::from_millis(200)).unwrap_or(*at) }
            let (p, u) = (self.proxy.clone(), u.clone());
            std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(80)); drop(p.send_event(Msg::Cold(id, u))) });
            return;
        }
        self.left_addon(id);
        let Some(i) = self.index(id) else { return };
        let t = &mut self.tabs[i];
        (t.load, t.shown, t.offer, t.posted) = (0.15, 0.0, None, false);
        let nav = std::mem::replace(&mut t.nav, Nav::New);
        let at = match nav { Nav::To(p) => p, Nav::Same => t.pos, Nav::New => if t.hist.is_empty() { 0 } else { t.pos + 1 } };
        // Açık görünüm yalnızca kendi geçmişinin devamında kullanılır
        if let Some(v) = t.web.as_ref().filter(|_| matches!(nav, Nav::New | Nav::Same)) {
            v.load(u.as_str());
            return self.paint();
        }
        let (id, was) = (t.id, t.web.take().is_some());
        if was { self.drop_downs(id) }
        let t = &mut self.tabs[i];
        if matches!(nav, Nav::New) { t.hist.truncate(at) }
        (t.base, t.off, t.tx, t.scene, t.eng, t.own, t.sel) = (at, None, None, None, true, false, None);
        // Başlığı olmayan sayfada öncekinin adı kalmasın
        if t.url != u.as_str() { t.title = u.host_str().unwrap_or(u.as_str()).to_string() }
        t.url = u.to_string();
        let quiet = self.tabs[i].quiet;
        if quiet && self.qweb.is_none() {
            // Eklenti gizli oturumda çalışmaz; reklam sunucularını bu aktarıcı keser
            let port = if cfg!(target_os = "macos") { 0 } else { self.qctx.net.relay(&self.qctx.rt, self.qport).unwrap_or(0) };
            self.qport = port;
            self.qweb = Some(Shared::new(port, true));
        }
        if !quiet && self.web.is_none() {
            // Bağlantılar şifreli DNS aktarıcısından geçer
            let port = if self.s.dns() == "system" && !cfg!(target_os = "linux") || cfg!(target_os = "macos") { 0 } else { self.ctx.net.relay(&self.ctx.rt, self.s.v["port"].as_u64().unwrap_or(0) as u16).unwrap_or(0) };
            if port != 0 && self.s.v["port"] != json!(port) { self.s.v["port"] = json!(port); self.s.save() }
            let mut sh = Shared::new(port, false);
            sh.wipe = self.s.on("wipe", false);
            self.s.v["wipe"] = json!(false);
            self.web = Some(sh);
        }
        let (r, k) = (self.pane(i), self.k);
        let id = self.tabs[i].id;
        let p = self.proxy.clone();
        let set = Setup { url: u.as_str(), at: R::new(r.x * k, r.y * k, r.w * k, r.h * k), adblock: self.s.on("adblock", true), https: self.s.on("https", false), dark: self.s.on("dark", true), downloads: store::downloads() };
        let Some(sh) = (if quiet { self.qweb.as_mut() } else { self.web.as_mut() }) else { return };
        let t0 = Instant::now();
        let v = sh.open(&*win, set, move |e| drop(p.send_event(Msg::Web(id, e))));
        if crate::noisy() { eprintln!("sistem motoru: görünüm {} ms", t0.elapsed().as_millis()) }
        match v {
            Ok(v) => {
                if self.tabs[i].zoom != 1.0 { v.zoom(self.tabs[i].zoom) }
                if i == self.cur && self.addr.is_none() { v.focus() }
                self.tabs[i].web = Some(v);
                self.owed(i);
            }
            Err(e) => {
                store::log(&format!("sistem motoru: {e}"));
                self.worker(i);
                let h = own::error(u.as_str(), &format!("Bu site {} ile açılamadı. ({e})", web::NAME));
                self.send(i, Cmd::Own(u.clone(), h));
            }
        }
        self.place();
        self.trim();
        self.name();
        self.paint();
    }
    /// Görünümleri pencereye yerleştirir: yalnızca seçili sekmeninki görünür
    fn place(&self) {
        let (w, h) = self.size();
        let film = |i: usize| self.tabs[i].web.as_ref().is_some_and(|v| v.fullscreen);
        // Tam ekran video öteki sayfanın da üstünü kaplar
        let one = self.film().or_else(|| [Some(self.cur).filter(|c| *c < self.tabs.len()), self.mate()].into_iter().flatten().find(|i| film(*i)));
        for (i, t) in self.tabs.iter().enumerate() {
            if let Some(v) = &t.web {
                let p = self.pane(i);
                let r = if v.fullscreen { R::new(0.0, 0.0, w, h) } else { R::new(p.x, p.y + self.push, p.w, p.h.max(1.0)) };
                v.place(R::new(r.x * self.k, r.y * self.k, r.w * self.k, r.h * self.k), one.map_or_else(|| self.seen(i), |o| o == i));
            }
        }
    }
    /// Arka planda en çok üç ağır sekme açık kalır; ötekiler uyur, tıklanınca yeniden yüklenir
    fn trim(&mut self) {
        let mut l: Vec<(Instant, usize)> = self.tabs.iter().enumerate().filter(|(i, t)| !self.seen(*i) && t.web.as_ref().is_some_and(|v| !v.sound) && !self.loading(t.id)).map(|(i, t)| (t.used, i)).collect();
        l.sort();
        for (_, i) in l.iter().take(l.len().saturating_sub(3)) { self.tabs[*i].web = None }
    }
    /// Sitenin motorunu değiştirir ve hatırlar
    fn swap(&mut self) {
        let c = self.cur;
        let Ok(u) = Url::parse(&self.tabs[c].url) else { return };
        if !u.scheme().starts_with("http") || crate::eklenti::ours(&u) { return }
        let to = !self.tabs[c].eng;
        let u = if to { web::asked(&u) } else { u };
        let site = web::key(&u);
        self.learn(c, &site, to);
        self.tabs[c].nav = Nav::Same;
        let wait = to && self.cold;
        if to { self.to_web(c, &u) } else { self.worker(c); self.load_own(c, u.as_str()) }
        let t = format!("{site} bundan sonra {} ile açılacak", if to { web::NAME } else { surum::own() });
        if wait && !self.cold && self.tabs[c].web.is_none() { self.later_say = Some(t) } else { self.tell(t) }
    }
    /// PhET'in tanıtım sayfasından açılan simülasyon aynı sekmede KızılFire'a geçer; Geri düğmesi tanıtım sayfasına döner.
    /// Sekmede bilerek sistem motoruyla açılan simülasyona dokunulmaz.
    fn home(&mut self, i: usize, u: &str) -> bool {
        if self.tabs[i].url == u { return false }
        let Some(x) = Url::parse(u).ok().filter(|x| web::sim(x).is_some() && !self.pick(x, self.tabs[i].quiet)) else { return false };
        self.tabs[i].nav = Nav::New;
        self.load(i, x.as_str());
        true
    }
    fn web_event(&mut self, id: u64, e: WebEv) {
        // Haberi veren sekme bu arada kapanmış olabilir; Linux'ta ortak motorun bütün indirmelerini ilk sekme bildirir
        let e = match e {
            WebEv::Down(u, p, quiet) => {
                if let Some(v) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.web.as_ref()) { v.begun.set(true) }
                self.add_down(p, &u, 0, quiet, id);
                if let Some(d) = self.downs.last() { let t = format!("{} indiriliyor…", d.name); self.tell(t) }
                return;
            }
            WebEv::Saved(u, p, ok) => return self.web_down(id, &u, p, ok),
            e => e,
        };
        let Some(i) = self.tabs.iter().position(|t| t.id == id && t.eng) else { return };
        let here = i == self.cur;
        match e {
            WebEv::Title(n) => {
                let n: String = n.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(200).collect();
                let t = &mut self.tabs[i];
                if n.is_empty() || t.web.is_none() { return }
                t.title = n.clone();
                let u = t.url.clone();
                if !t.quiet && n != own::FAILED { self.s.visit(&u, &n); self.later() }
                if here { self.name() }
            }
            WebEv::Load(done, u) => {
                // Windows: oturumun ilk görünümünde reklam engelleyici kurulurken ilk sayfanın isteği kesilebiliyor, sayfa boş kalıyordu
                if u == "about:blank" && done && self.tabs[i].web.as_ref().is_some_and(|v| v.again(&self.tabs[i].url)) { return }
                if u != "about:blank" { if let Some(v) = &self.tabs[i].web { v.begun.set(true) } }
                if !done && self.home(i, &u) { return }
                self.shade_web(i);
                let t = &mut self.tabs[i];
                if !done { t.typed = false }
                if !done && t.load >= 1.0 { t.shown = 0.0 }
                t.load = if done { 1.0 } else { 0.7 };
                if u.starts_with("http") && t.url != u { self.at(i, &u, -1) }
            }
            WebEv::At(u, n) => if !self.home(i, &u) { self.at(i, &u, n) },
            WebEv::Icon(u) => self.icon_of(i, &u),
            WebEv::Key(k, shift) if self.seen(i) => { self.aim(i); self.web_key(k, shift) }
            WebEv::Key(..) => {}
            WebEv::New(u) => {
                // Reklam pencereleri ve art arda açılanlar engellenir
                let Ok(x) = Url::parse(&u) else { return };
                let top = Url::parse(&self.tabs[i].url).ok();
                let ad = self.s.on("adblock", true) && top.is_some_and(|t| self.ctx.net.block.read().is_ok_and(|b| b.hit(&x, &t)));
                if !x.scheme().starts_with("http") || ad || self.popup.elapsed() < Duration::from_millis(500) || self.tabs.len() > 150 { return }
                self.popup = Instant::now();
                let (show, quiet) = (self.seen(i), self.tabs[i].quiet);
                self.open_as(&u, show, None, quiet);
            }
            WebEv::Up(u) => if let Some(v) = &self.tabs[i].web { v.begun.set(true); v.load(&u.replacen("http://", "https://", 1)) },
            WebEv::Full(on) => {
                let here = self.seen(i);
                if here && on { self.aim(i) }
                if let Some(v) = &mut self.tabs[i].web { v.fullscreen = on && here }
                if here { if let Some(w) = &self.win { w.set_fullscreen(on.then_some(Fullscreen::Borderless(None))) } }
                self.place();
            }
            // Adres yazılırken gelen odak iletisi ancak pencere klavyeyi gerçekten bıraktıysa geçerlidir
            WebEv::Focus if !here => if self.seen(i) { if cfg!(windows) && self.addr.is_some() { self.want = Some(id) } else { self.aim(i) } },
            #[cfg(not(target_os = "linux"))]
            WebEv::Focus => {}
            #[cfg(target_os = "linux")]
            WebEv::Focus => if here { if let Some(v) = &self.tabs[i].web { v.focus() } (self.addr, self.menu, self.lost) = (None, None, None) },
            WebEv::Fluid(true) => if let Some(v) = &self.tabs[i].web { v.run(web::akis()) },
            WebEv::Fluid(false) => self.tell(crate::film::TIRED),
            WebEv::Typed => { self.tabs[i].typed = true; return }
            WebEv::Dim => self.tell(crate::film::DIM),
            WebEv::Sound(on) => if let Some(v) = &mut self.tabs[i].web { v.sound = on },
            WebEv::Down(..) | WebEv::Saved(..) => {}
        }
        self.paint();
    }
    /// Sistem motorundaki sekmenin adresi değişti. `n`: motorun kendi geçmişindeki sıra
    fn at(&mut self, i: usize, u: &str, n: i32) {
        if !u.starts_with("http") { return }
        let t = &mut self.tabs[i];
        let p = if n >= 0 { t.base + (n - *t.off.get_or_insert(n)).max(0) as usize } else if t.hist.get(t.pos).is_some_and(|h| h.url == u) || t.off.is_none() && t.hist.len() <= t.base { t.pos.max(t.base) } else { return t.url = u.to_string() };
        let p = p.min(t.hist.len());
        if t.hist.get(p).is_none_or(|h| h.url != u) {
            t.hist.truncate(p);
            t.hist.push(Past { url: u.into(), y: 0.0, web: true, doc: 0 });
        }
        t.hist[p].web = true;
        t.pos = p;
        if t.url != u {
            let site = |u: &str| Url::parse(u).ok().and_then(|u| u.host_str().map(net::site));
            if site(&t.url) != site(u) { t.icon = vec![] }
            t.url = u.into();
        }
        self.later();
    }
    fn icon_of(&self, i: usize, u: &str) {
        let (n, db, p, id) = (self.ctx(self.tabs[i].quiet).net.clone(), self.ctx.fonts.db.clone(), self.proxy.clone(), self.tabs[i].id);
        let (data, url, from) = (page::data_url(u), Url::parse(u).ok().filter(|u| u.scheme().starts_with("http")), Url::parse(&self.tabs[i].url).ok());
        // Sayfanın söylediği açılamazsa sitenin kökündeki denenir
        let root = from.as_ref().filter(|u| u.scheme().starts_with("http")).and_then(|u| u.join("/favicon.ico").ok()).filter(|r| url.as_ref() != Some(r));
        self.ctx.rt.spawn(async move {
            let mut l = vec![];
            if data.is_none() { l.extend(url) }
            l.extend(root);
            let mut b = data;
            let mut l = l.into_iter();
            loop {
                if let Some(b) = b.take().filter(|b| b.len() <= 1 << 20) {
                    let db = db.clone();
                    if let Some(q) = tokio::task::spawn_blocking(move || paint::decode(&b, page::ICON, page::ICON, &db)).await.ok().flatten() { let _ = p.send_event(Msg::Page(id, Ev::Icon(q))); return }
                }
                let Some(u) = l.next() else { return };
                b = n.get(Req::new(u, Kind::Image, from.clone())).await.ok().filter(|r| r.status == 200).map(|r| r.body.to_vec());
            }
        });
    }
    /// Klavye sayfadan pencereye geçer
    fn keys(&self) {
        if let Some(v) = &self.tabs[self.cur].web {
            v.blur();
            if let Some(w) = &self.win { w.focus_window(); web::grab(&**w) }
        }
    }
    fn web_key(&mut self, k: char, shift: bool) {
        let n = self.tabs.len();
        match k {
            'T' if shift => self.run_do(Do::Reopen),
            'T' => self.open(HOME, true, None),
            'N' => self.act(Act::Quiet),
            'Y' => self.act(Act::Split),
            'W' => self.close(self.cur),
            'L' => { self.keys(); let u = self.tabs[self.cur].url.clone(); self.addr = Some(Edit::new(&u)); self.sugg.clear() }
            'H' => self.run_do(Do::Own("kizil:gecmis")),
            'J' => self.run_do(Do::Own("kizil:indirilenler")),
            'B' if shift => self.turn_band(),
            'B' => self.run_do(Do::Own("kizil:yerimleri")),
            'D' => self.act(Act::Star),
            '/' => { self.run_do(Do::Find); self.paint() }
            'R' => self.reload(),
            '+' => self.zoom(self.tabs[self.cur].zoom * 1.1),
            '-' => self.zoom(self.tabs[self.cur].zoom / 1.1),
            '0' => self.zoom(1.0),
            '<' => self.hop_over(-1),
            '>' => self.hop_over(1),
            '\t' => self.turn_tab(shift),
            'A' if shift => self.seek_tab(),
            'O' => self.extra(X::Read),
            'S' if shift => self.extra(X::Shot),
            'F' => self.fill_screen(),
            c => { let d = (c as u8).wrapping_sub(b'1') as usize; self.show(if d >= 8 { n - 1 } else { d.min(n - 1) }) }
        }
    }

    fn shut(&mut self, i: usize) {
        let Some(t) = self.tabs.get(i) else { return };
        let quiet = t.quiet;
        let id = t.id;
        if t.url != HOME && !quiet { self.closed.push(t.url.clone()) }
        // Yan yana duranlardan biri kapanınca öteki bütün pencereyi kaplar
        let mate = self.pair.filter(|p| p.a == t.id || p.b == t.id).map(|p| if p.a == t.id { p.b } else { p.a });
        let Some(t) = self.tabs.get(i) else { return };
        // Kapanan sekme yerinde küçülerek kaybolur
        if t.w > 12.0 && side() == 0.0 { self.ghosts.push(Ghost { at: i, w: t.w, full: t.w, on: i == self.cur, title: t.title.clone(), icon: if t.icon.is_empty() && t.own { self.logo.clone() } else { t.icon.clone() } }) }
        for g in &mut self.ghosts { if g.at > i { g.at -= 1 } }
        if i == self.cur { self.keys() }
        // Kanal kapanınca işçi de sonlanır
        self.tabs.remove(i);
        if mate.is_some() { self.pair = None }
        self.drop_downs(id);
        self.adds.hub.left(&crate::ekl::Place::Tab(id));
        if quiet { self.hush() }
        if self.tabs.is_empty() {
            self.cur = 0;
            self.open(HOME, true, None);
            return;
        }
        if i < self.cur { self.cur -= 1 } else if i == self.cur {
            let n = i.min(self.tabs.len() - 1);
            // Kapalı duran grubun içine düşülmez
            let n = if self.tucked(n) { (n..self.tabs.len()).chain((0..n).rev()).find(|i| !self.tucked(*i)).unwrap_or(n) } else { n };
            let n = mate.and_then(|m| self.index(m)).unwrap_or(n);
            self.cur = usize::MAX;
            self.show(n);
        }
        if mate.is_some() { self.fit() }
        self.paint();
    }
    fn name(&self) {
        if let (Some(w), Some(t)) = (&self.win, self.tabs.get(self.cur)) {
            w.set_title(&format!("{} - {}", t.title, surum::version()));
        }
    }

    fn load(&mut self, i: usize, u: &str) {
        let Ok(url) = Url::parse(&crate::dosya::live(u)) else { return };
        if url.scheme() == "kizil" {
            self.worker(i);
            return self.own(i, &url);
        }
        let mut url = url;
        net::clean(&mut url);
        if self.pick(&url, self.tabs[i].quiet) { return self.to_web(i, &url) }
        self.worker(i);
        self.load_own(i, url.as_str());
    }
    fn load_own(&mut self, i: usize, u: &str) {
        let Ok(url) = Url::parse(&crate::dosya::live(u)) else { return };
        if url.scheme() == "kizil" { return self.own(i, &url) }
        let t = &mut self.tabs[i];
        (t.load, t.shown, t.posted) = (0.05, 0.0, false);
        self.send(i, Cmd::Go(Req::new(url, Kind::Page, None)));
        self.paint();
    }
    fn go(&mut self, t: &str) {
        if self.jump(t) { return }
        let e = self.s.search();
        let u = go_to(t, &e);
        self.addr = None;
        let c = self.cur;
        self.tabs[c].nav = Nav::New;
        self.load(c, &u);
    }
    /// Kullanıcının geri/ileri düğmesi: sayfanın aynı adresle açtığı ara kayıtlar tek basışta geçilir
    fn hop_over(&mut self, d: isize) {
        let t = self.tab();
        let Some(h) = t.hist.get(t.pos) else { return };
        let same = |p: &usize| t.hist.get(*p).is_some_and(|x| h.doc != 0 && x.doc == h.doc && x.url == h.url);
        let mut n = d;
        while t.pos.checked_add_signed(n).as_ref().is_some_and(same) && t.pos.checked_add_signed(n + d).is_some_and(|p| p < t.hist.len()) { n += d }
        self.hop(n)
    }
    fn hop(&mut self, d: isize) {
        let c = self.cur;
        let t = &mut self.tabs[c];
        let Some(p) = t.pos.checked_add_signed(d).filter(|p| *p < t.hist.len()) else { return };
        if let Some(v) = t.web.as_ref().filter(|_| t.eng && t.hist[p].web && p >= t.base) { return v.hop(p as i32 - t.pos as i32) }
        let (u, web, doc) = (t.hist[p].url.clone(), t.hist[p].web, t.hist[p].doc);
        let Ok(url) = Url::parse(&crate::dosya::live(&u)) else { return };
        if !t.eng && !web && doc != 0 && doc == t.hist[t.pos].doc {
            // Aynı belge: yeniden yüklenmez, sayfaya haber verilir
            let by = p as i32 - t.pos as i32;
            (t.pos, t.url) = (p, u);
            return self.send(c, Cmd::Pop(url, by));
        }
        t.nav = Nav::To(p);
        t.back_to = Some(t.hist[p].y);
        if web { self.to_web(c, &url) } else { self.worker(c); self.load_own(c, &u) }
    }
    /// Yüklenen sayfayı durdurur
    fn halt(&mut self) {
        let c = self.cur;
        let t = &mut self.tabs[c];
        if t.load >= 1.0 { return }
        let Some(v) = &t.web else { return self.send(c, Cmd::Stop) };
        v.stop();
        t.load = 1.0;
        self.paint()
    }
    /// Yarım kalmış sayfayı da baştan yükler
    fn reload(&mut self) {
        let c = self.cur;
        let t = &mut self.tabs[c];
        if let Some(v) = &t.web {
            v.reload();
            return self.paint();
        }
        t.nav = Nav::Same;
        t.back_to = Some(t.y);
        let u = t.url.clone();
        self.load_own(c, &u);
    }

    /// kizil: sayfaları ve düğmeleri. Bu adresler yalnızca kendi sayfalarımızdan ya da adres çubuğundan gelir.
    fn own(&mut self, i: usize, u: &Url) {
        let q: HashMap<String, String> = u.query_pairs().into_owned().collect();
        let arg = q.get("u").cloned().unwrap_or_default();
        let list = |s: &Self, k: &str| if k == "visits" { own::links(&s.s, "visits", "Geçmiş", "Geçmiş boş.", "gecmisten-sil") } else { own::links(&s.s, "marks", "Yer imleri", "Henüz yer imi yok. Adres çubuğundaki yıldıza bas.", "yerimi-sil") };
        let (at, html) = match u.path() {
            "ara" => {
                let t = q.get("q").cloned().unwrap_or_default();
                if !t.trim().is_empty() {
                    let e = self.s.search();
                    self.tabs[i].nav = Nav::New;
                    self.load(i, &go_to(&t, &e));
                }
                return;
            }
            "git" => { self.tabs[i].nav = Nav::Same; return self.load(i, &arg) }
            "tam" => { if !full(&arg) { self.tell("Açılamadı.") } return }
            "dosya" | "goster" | "indirme-durdur" | "indirme-klasor" => return self.downs_do(u.path(), q.get("i").and_then(|n| n.parse().ok()).unwrap_or(0)),
            "indirme-sil" | "indirilenleri-temizle" | "indirme-yine" => {
                self.downs_do(u.path(), q.get("i").and_then(|n| n.parse().ok()).unwrap_or(0));
                self.tabs[i].nav = Nav::Same;
                ("indirilenler", self.downs_page())
            }
            "tema-dosya" => {
                let p = self.proxy.clone();
                if let Some(w) = &self.win { secici::pick(w, "image/png,image/jpeg,image/webp,image/bmp", false, move |l| if let Some(f) = l.first().cloned() { let p = p.clone(); std::thread::spawn(move || drop(p.send_event(Msg::Paper(tema::keep(&f))))); }) }
                return;
            }
            "temalar" => ("temalar", tema::page(&self.s)),
            k if k.starts_with("tema-") => {
                if tema::change(&mut self.s, k, &q) { let id = self.tabs[i].id; self.themed(Some(id)) }
                self.tabs[i].nav = Nav::Same;
                let y = self.tabs[i].y;
                self.tabs[i].back_to = Some(y);
                ("temalar", tema::page(&self.s))
            }
            "guncelle" => { self.up.check(); return self.tell("Yeni sürüm var mı diye bakılıyor…") }
            "yerimi-sil" => { if self.s.marked(&arg) { self.s.mark(&arg, ""); } self.tabs[i].nav = Nav::Same; ("yerimleri", list(self, "marks")) }
            "gecmisten-sil" => { if let Some(l) = self.s.v["visits"].as_array_mut() { l.retain(|x| x[0] != arg.as_str()) } self.s.save(); self.tabs[i].nav = Nav::Same; ("gecmis", list(self, "visits")) }
            "gecmisi-sil" => { self.ctx.net.kept.clear(); self.s.v["visits"] = json!([]); self.s.save(); self.tabs[i].nav = Nav::Same; ("gecmis", list(self, "visits")) }
            "motor-sil" => { self.s.set_engine(&arg, None); self.s.save(); self.tabs[i].nav = Nav::Same; let n = &self.ctx.net; ("ayarlar", own::settings(&self.s, &n.dns_name(), n.jar.lock().unwrap().count(), n.blocked.load(Relaxed))) }
            "chromium" => {
                if let Ok(x) = Url::parse(&arg) { if x.scheme().starts_with("http") { self.tabs[i].nav = Nav::Same; self.to_web(i, &x) } }
                return;
            }
            "cerez-sil" | "kaydet" | "ayarlar" => {
                if u.path() == "cerez-sil" {
                    self.wipe();
                    self.tell("Çerezler ve site verileri silindi; açık oturumlar kapandı.")
                }
                if u.path() == "kaydet" {
                    // Değişmeyen arama motoru ve DNS seçilmiş sayılmaz: varsayılan ileride değişirse ona uyar
                    if let Some(v) = q.get("search").filter(|v| **v != self.s.search()) { self.s.v["search"] = json!(v) }
                    if let Some(v) = q.get("dns").filter(|v| **v != self.s.dns()) { self.s.v["dns"] = json!(v) }
                    for k in ["engine", "fps", "renk", "uyku", "ram"] { if let Some(v) = q.get(k) { self.s.v[k] = json!(v) } }
                    for k in ["restore", "dark", "adblock", "https", "history", "logins", "js", "update", "dikey", "cubuk", "akis", "koyu", "net", "stats"] { self.s.v[k] = json!(q.contains_key(k)) }
                    self.s.save();
                    tema::load(&self.s);
                    let id = self.tabs[i].id;
                    self.themed(Some(id));
                    self.fit();
                    self.redark();
                    for c in [&self.ctx, &self.qctx] {
                        let n = &c.net;
                        n.set_dns(&self.s.dns());
                        n.adblock.store(self.s.on("adblock", true), Relaxed);
                        n.https_only.store(self.s.on("https", false), Relaxed);
                        c.js.store(self.s.on("js", true), Relaxed);
                    }
                    self.logins.turn(self.s.on("logins", true));
                    self.fluid();
                    let on = self.s.on("update", true);
                    if !self.up.on.swap(on, Relaxed) && on { self.up.again() }
                    for t in 0..self.tabs.len() { self.send(t, Cmd::Dark(self.s.on("dark", true))) }
                    self.tell("Ayarlar kaydedildi.");
                }
                if u.path() != "ayarlar" { self.tabs[i].nav = Nav::Same }
                let n = &self.ctx.net;
                ("ayarlar", own::settings(&self.s, &n.dns_name(), n.jar.lock().unwrap().count(), n.blocked.load(Relaxed)))
            }
            "performans" | "uyut" | "uyut-hepsi" | "unut" | "tertemiz" | "okuma" => { let l = q.contains_key("evet"); return self.extra_page(i, u, &arg, l) }
            "yerimleri" => ("yerimleri", list(self, "marks")),
            x if x.starts_with("eklenti") => { let x = x.to_string(); let Some(h) = self.addons(i, &x, &q) else { return }; ("eklentiler", h) }
            "gecmis" => ("gecmis", list(self, "visits")),
            "indirilenler" => ("indirilenler", self.downs_page()),
            "kilavuz" => {
                // Konunun kendi adresi var; geri düğmesi listeye döner
                let html = guide::page(q.get("k").map_or("", |k| k), q.get("q").map_or("", |q| q));
                return self.send(i, Cmd::Own(u.clone(), html));
            }
            "yer" => return self.point(q.get("k").and_then(|k| guide::find(k))),
            "hakkinda" => ("hakkinda", own::about()),
            "lisanslar" => ("lisanslar", own::licenses()),
            "sifre-ekle" | "sifre-sil" | "sifre-kopyala" | "sifre-csv" | "sifre-csv-sil" | "sifreler-sil" | "sifreler" => {
                if u.path() != "sifreler" { self.tabs[i].nav = Nav::Same }
                let val = |k: &str| q.get(k).cloned().unwrap_or_default();
                let (h, n) = (val("h"), val("n"));
                let r: Result<Option<String>, String> = match u.path() {
                    "sifre-ekle" => {
                        let site = val("site").trim().to_string();
                        let site = if site.contains("://") { site } else { format!("https://{site}") };
                        match vault::host(&site).filter(|h| h.contains('.') || h == "localhost") {
                            None => Err("Site adresi anlaşılamadı. Örnek: ornek.com".into()),
                            Some(_) if val("p").is_empty() => Err("Şifre boş".into()),
                            Some(h) => self.vault.add(vec![vault::Login { host: h.clone(), https: site.starts_with("https://"), user: n.trim().into(), pass: val("p") }]).map(|_| Some(format!("{h} girişi kaydedildi"))),
                        }
                    }
                    "sifre-sil" => self.vault.remove(&h, &n).map(|_| Some("Kayıtlı giriş silindi".into())),
                    "sifre-kopyala" => self.vault.find(&h, &n).map(|l| l.map(|l| { self.copy(l.pass); "Şifre kopyalandı".into() })),
                    "sifre-csv" => {
                        let p = PathBuf::from(val("p").trim().trim_matches('"'));
                        vault::read_csv(&p).and_then(|l| self.vault.add(l)).map(|(a, c)| { self.csv = Some(p); Some(format!("{a} yeni giriş kaydedildi, {c} giriş güncellendi")) })
                    }
                    // Yalnızca az önce aktarılan dosya silinebilir
                    "sifre-csv-sil" => self.csv.take().map_or(Ok(None), |p| std::fs::remove_file(p).map(|_| Some("Şifre dosyası silindi".into())).map_err(|e| e.to_string())),
                    "sifreler-sil" if q.contains_key("evet") => self.vault.clear().map(|_| Some("Bütün kayıtlı girişler silindi".into())),
                    _ => Ok(None),
                };
                match r { Ok(Some(t)) | Err(t) => self.tell(t), _ => {} }
                let home = store::home();
                let mut dirs = vec![store::downloads()];
                dirs.extend(["Downloads", "Documents", "Belgeler", "Desktop", "Masaüstü"].map(|d| home.join(d)));
                ("sifreler", own::logins(&self.vault.names, self.vault.fault.as_deref(), &vault::csv_files(&dirs), self.csv.as_deref(), u.path() == "sifreler-sil" && !q.contains_key("evet")))
            }
            "aktar" => {
                if self.found.is_none() {
                    let p = self.proxy.clone();
                    std::thread::spawn(move || drop(p.send_event(Msg::Found(import::scan()))));
                }
                ("aktar", own::import(self.found.as_deref()))
            }
            "aktar-yenile" => { self.found = None; self.tabs[i].nav = Nav::Same; return self.load(i, "kizil:aktar") }
            "aktar-al" => {
                let Some(f) = q.get("i").and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.found.as_ref()?.get(n)).cloned() else { return };
                self.take = ["marks", "visits", "tabs"].map(|k| q.contains_key(k));
                let p = self.proxy.clone();
                std::thread::spawn(move || drop(p.send_event(Msg::Took(Box::new(import::take(&f))))));
                return self.tell("Aktarılıyor…");
            }
            "yarisma" if surum::special() => {
                (&u.as_str()["kizil:".len()..], own::shell("Sınıf yarışması", &surum::contest(&q).unwrap_or_default()))
            }
            _ if self.tabs[i].quiet => ("baslat", own::quiet()),
            _ => ("baslat", own::start(&self.s)),
        };
        if let Ok(u) = Url::parse(&format!("kizil:{at}")) {
            self.send(i, Cmd::Own(u, html));
        }
    }

    fn event(&mut self, id: u64, e: Ev) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        // Kapanan işçiden geç gelen iletiler
        if (self.tabs[i].eng || self.tabs[i].tx.is_none()) && !matches!(e, Ev::Icon(_)) { return }
        let here = i == self.cur;
        match e {
            Ev::Commit { url, own, swap } => {
                self.tabs[i].typed = false;
                if self.wide.is_some_and(|q| q.0 == id) { self.narrow() }
                self.left_addon(id);
                let Some(i) = self.index(id) else { return };
                let u = crate::dosya::shown(url.as_str());
                self.docs += 1;
                let doc = self.docs;
                let t = &mut self.tabs[i];
                let y = t.y;
                if let Some(h) = t.hist.get_mut(t.pos) { h.y = y }
                let new = Past { url: u.clone(), y: 0.0, web: false, doc };
                let same = matches!(t.nav, Nav::Same);
                match std::mem::replace(&mut t.nav, Nav::New) {
                    Nav::To(p) if p < t.hist.len() => { t.pos = p; t.hist[p] = new }
                    Nav::Same if !t.hist.is_empty() => { let p = t.pos; t.hist[p] = new }
                    _ if !t.hist.is_empty() && (swap || t.hist[t.pos.min(t.hist.len() - 1)].url == u) => { let p = t.pos.min(t.hist.len() - 1); t.hist[p] = new }
                    _ => {
                        t.hist.truncate(t.pos + 1);
                        t.hist.push(new);
                        if t.hist.len() > 100 { t.hist.remove(0); }
                        t.pos = t.hist.len() - 1;
                    }
                }
                // Kızıl'ın yenilenen sayfası yerinde kalır, arada boş görünmez
                if own && t.own && same && t.url == u { t.seen = 0.0 } else { (t.scene, t.y, t.to, t.x) = (None, 0.0, 0.0, 0.0) }
                (t.url, t.own, t.sel, t.offer) = (u, own, None, None);
                t.rolls.clear();
                t.icon = vec![];
                self.later();
            }
            Ev::Moved(u, new) => {
                let t = &mut self.tabs[i];
                let u = crate::dosya::shown(u.as_str());
                if let Some(h) = t.hist.get_mut(t.pos) {
                    let (y, doc) = (t.y, h.doc);
                    h.y = y;
                    if new {
                        t.hist.truncate(t.pos + 1);
                        t.hist.push(Past { url: u.clone(), y, web: false, doc });
                        if t.hist.len() > 100 { t.hist.remove(0); }
                        t.pos = t.hist.len() - 1;
                    } else { h.url = u.clone() }
                }
                t.url = u;
            }
            Ev::Hop(d) => if here && d != 0 { self.hop(d as isize) },
            Ev::Full(on) => {
                let mine = self.wide.filter(|q| q.0 == id);
                let Some(w) = self.win.clone().filter(|_| on && self.seen(i)) else { return if mine.is_some() { self.narrow() } else { self.send(i, Cmd::Full(false)) } };
                if mine.is_none() { self.narrow() }
                self.aim(i);
                (self.addr, self.menu, self.find) = (None, None, None);
                self.wide = mine.or(Some((id, w.fullscreen().is_some())));
                w.set_fullscreen(Some(Fullscreen::Borderless(None)));
                self.fit();
                self.send(i, Cmd::Full(true));
                if mine.is_none() { self.tell("Tam ekrandan çıkmak için Esc tuşuna bas") }
            }
            Ev::Cursor(c) => {
                self.tabs[i].cursor = shape(c);
                if self.inside.is_some_and(|q| q.0 == id) { if let Some(w) = &self.win { w.set_cursor(self.pointer(i)) } }
                return;
            }
            Ev::Context => if here { let (x, y) = self.mouse; self.context(i, x, y) },
            Ev::Mine(n) => { if let Some(Finger { how: Use::Page(t, own), .. }) = self.finger.as_mut().filter(|_| n == 1) { if *t == id { *own = true } } return }
            Ev::Turn(x, y) => { if self.tabs[i].scene.as_ref().is_some_and(|s| s.live & 16 != 0) { self.turn(i, (-x, -y)) } return }
            Ev::Spare(k, m) => { self.step(i, &k, m & 2 != 0); return }
            Ev::Copy(x) => if here { self.copy(x); self.tell("Kopyalandı") },
            Ev::Need(..) if self.tabs[i].eng => {}
            // Öteki motora hiçbir yerde kendiliğinden geçilmez; altta önerilir, kullanıcı basarsa açılır
            // Bilgisayardaki sayfa için önerilmez: yalnızca bizim motorda açılır
            Ev::Need(why, _) => if !self.tabs[i].url.starts_with("file:") { self.tabs[i].offer = Some(why).filter(|w| !w.is_empty()); if here { self.paint() } },
            Ev::Title(n) => {
                let u = self.tabs[i].url.clone();
                let n = self.addon_name(&u).filter(|_| n.is_empty() || n.ends_with(".eklenti")).unwrap_or(n);
                if !self.tabs[i].own && !self.tabs[i].quiet && !Url::parse(&u).is_ok_and(|u| crate::eklenti::ours(&u)) { self.s.visit(&u, &n) }
                self.tabs[i].title = n;
                if here { self.name() }
            }
            Ev::Icon(p) => { self.tabs[i].icon = p; if !self.tabs[i].quiet { self.note_icons() } }
            Ev::Progress(p) => {
                let t = &mut self.tabs[i];
                // Yükleme sürerken yalnızca üstteki çizgi ilerler
                let only = p < 1.0 && t.load < 1.0;
                if p < t.load && t.load >= 1.0 { t.shown = 0.0 }
                t.load = p;
                if only { return self.bar_only() }
            }
            Ev::Pid(p) => { self.tabs[i].pid = p; return }
            Ev::Article(t, l) => return self.article(i, t, l),
            Ev::Scene(s) => {
                if !self.seen(i) { return }
                let s = self.shade(i, s);
                let h = self.pane(i).h / self.tabs[i].zoom;
                let t = &mut self.tabs[i];
                let max = (s.h - h).max(0.0);
                let mut jump = t.to > max;
                if let Some(y) = t.back_to.filter(|y| *y <= max || t.load >= 1.0) {
                    jump = true;
                    (t.y, t.to, t.back_to) = (y.min(max), y.min(max), None);
                    self.send(i, Cmd::View(y.min(max)));
                }
                let t = &mut self.tabs[i];
                t.to = t.to.min(max);
                if t.scene.as_ref().is_some_and(|o| o.list.items.len() != s.list.items.len()) { t.sel = None }
                // Betik kaydırdıysa yeni yer geçerli, yoksa ekrandaki yer korunur
                t.rolls.retain(|n, _| s.list.areas.iter().any(|a| a.node == *n));
                for a in &s.list.areas {
                    let at = [a.at.0, a.at.1];
                    let r = t.rolls.entry(a.node).or_insert(Roll { at, to: at, sent: at, seq: a.seq });
                    if r.seq != a.seq { *r = Roll { at, to: at, sent: at, seq: a.seq } }
                    r.to = [r.to[0].min(a.max.0), r.to[1].min(a.max.1)];
                }
                t.fresh = t.fresh.saturating_add(1);
                // Sayfanın yalnızca değişen yerleri yeniden çizilir
                let old = t.scene.replace(s.clone()).filter(|o| s.raw && o.raw && !jump && (o.w, o.h, o.k, o.back, o.risky) == (s.w, s.h, s.k, s.back, s.risky));
                if let Some(l) = old.and_then(|o| paint::changed((&o.list, &o.pics), (&s.list, &s.pics))) {
                    let l = self.placed(i, l);
                    // Görünürde hiçbir şey değişmedi: pencere hiç çizilmez
                    if l.is_empty() {
                        self.tabs[i].fresh -= 1;
                        return self.send(i, Cmd::Drawn);
                    }
                    self.hurt.extend(l);
                    return self.redraw();
                }
            }
            // Bunları sekmenin işçisi kendisi kullanır (src/cerceve.rs)
            Ev::Nest(..) | Ev::Up(_) => {}
            Ev::Film(k) => {
                // Videonun yeni karesi: yalnızca videonun yeri çizilir
                let Some(s) = self.tabs[i].scene.clone().filter(|_| self.seen(i)) else { return };
                let mut now = paint::Pics::default();
                if let Some(f) = s.pics.films.get(&k) { now.films.insert(k, f.clone()); } else if let Some(f) = s.pics.frames.get(&k) { now.frames.insert(k, f.clone()); self.tabs[i].fresh = self.tabs[i].fresh.max(1) } else { return }
                match paint::changed((&s.list, &paint::Pics::default()), (&s.list, &now)) { Some(l) => { let l = self.placed(i, l); self.hurt.extend(l); return self.redraw() } None => {} }
            }
            Ev::Scroll(y) => self.tabs[i].to = (y - 8.0).max(0.0),
            Ev::Error(u, m) => {
                // Sistemin tanıyıp KızılFire'ın tanımadığı sertifika
                let m = if net::foreign(&m) { format!("{m} Okul ya da iş yeri ağındaysan {} ile açılabilir.", web::NAME) } else { m };
                self.tabs[i].load = 1.0;
                self.send(i, Cmd::Own(u.clone(), own::error(u.as_str(), &m)));
            }
            Ev::File { name, size, req, view } => {
                self.tabs[i].load = 1.0;
                // PDF, video ve ses dosyası: indirilebilir ya da düğmeyle öteki motorda açılır
                if view && !self.tabs[i].posted { self.send(i, Cmd::Own(req.url.clone(), own::error(req.url.as_str(), "KızılFire bu dosyayı gösteremiyor. İndirebilir ya da öteki motorla açabilirsin."))) }
                if self.asks.len() < 5 { let quiet = self.tabs[i].quiet; self.asks.push(Ask { name, size, req, quiet, data: None }) }
            }
            Ev::Keep { name, data } => if self.asks.len() < 5 { if let Ok(u) = Url::parse(&self.tabs[i].url) { let quiet = self.tabs[i].quiet; self.asks.push(Ask { name, size: data.len() as u64, req: Req::new(u, Kind::Page, None), quiet, data: Some(data) }) } },
            Ev::Menu { node, at, opts } => {
                if !here { return }
                let (z, r) = (self.tabs[i].zoom, self.pane(i));
                let y = r.y + (at.y + at.h - self.tabs[i].y) * z;
                // Saat farkı Türkiye'ninkidir: yalnızca "Bugün" düğmesi buna bakar
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + 3 * 3600;
                if let Some(c) = opts.first().and_then(|o| takvim::open(node, (r.x + (at.x - self.tabs[i].x) * z, y + 2.0), &o.0, now)) { self.menu = Some(c.menu()); return self.paint() }
                self.menu = Some(Menu::new((r.x + (at.x - self.tabs[i].x) * z, y), (at.w * z).max(160.0), Look::Plain, opts.into_iter().map(|(v, n)| (n, if v.is_empty() { Do::None } else { Do::Choose(node, v) })).collect()));
            }
            Ev::Pick { node, accept, multi } => if here {
                let (p, id) = (self.proxy.clone(), self.tabs[i].id);
                if let Some(w) = &self.win { secici::pick(w, &accept, multi, move |l| drop(p.send_event(Msg::Picked(id, node, l)))) }
            },
            Ev::Open(r, true) => { let (u, quiet) = (r.url.to_string(), self.tabs[i].quiet); self.open_as(&u, false, Some(r), quiet) }
            Ev::Open(r, false) => {
                let t = &mut self.tabs[i];
                (t.load, t.shown, t.nav, t.posted) = (0.05, 0.0, Nav::New, r.body.is_some());
                if r.body.is_none() && self.pick(&r.url, self.tabs[i].quiet) { self.to_web(i, &r.url) } else { self.send(i, Cmd::Go(r)) }
            }
            Ev::Own(u, new) => if new { let u = u.to_string(); self.open(&u, false, None) } else { self.tabs[i].nav = Nav::New; self.own(i, &u) },
            Ev::Ext(x, url, t) => return self.hear_addon(i, &x, &url, &t),
            Ev::Say(t) => self.tell(t),
            // Kutudaki işçinin kendi arasındaki haberler buraya ulaşmaz
            Ev::Load(..) | Ev::Pic(..) | Ev::Patch { .. } | Ev::Bare => return,
            Ev::Crash => {
                self.tabs[i].load = 1.0;
                if let Ok(u) = Url::parse(&self.tabs[i].url) {
                    let h = own::error(u.as_str(), "Bu sayfa motorda bir hataya yol açtı ve durduruldu. Öteki sekmelerin etkilenmedi.");
                    self.send(i, Cmd::Own(u, h));
                }
            }
        }
        self.paint();
    }

    // ---- aktarma ----

    /// Kendi sayfalarımızdan birini açık olduğu sekmelerde yeniler
    fn refresh(&mut self, u: &str) {
        for i in 0..self.tabs.len() {
            if self.tabs[i].url == u && self.tabs[i].tx.is_some() { self.tabs[i].nav = Nav::Same; self.load(i, u) }
        }
    }
    fn took(&mut self, t: import::Taken) {
        let [marks, visits, tabs] = self.take;
        let mut done = vec![];
        if marks { done.push(format!("{} yer imi", self.s.merge("marks", t.marks, 3000))) }
        if visits { done.push(format!("{} geçmiş kaydı", self.s.merge("visits", t.visits, 1500))) }
        if tabs {
            let mut n = 0;
            for (u, name) in t.tabs {
                if self.tabs.len() >= 60 || self.tabs.iter().any(|t| t.url == u) { continue }
                // Uyur hâlde gelir; tıklanınca yüklenir
                self.tabs.push(Tab::new(self.next, &u, &name));
                self.next += 1;
                n += 1;
            }
            done.push(format!("{n} sekme"));
        }
        self.keep();
        self.tell(if done.is_empty() { "Aktarılacak bir şey seçilmedi".into() } else { format!("{}: {} aktarıldı", t.name, done.join(", ")) });
    }

    // ---- indirme ----

    fn fetch(&mut self) {
        if self.asks.is_empty() { return }
        let a = self.asks.remove(0);
        let dir = store::downloads();
        let _ = std::fs::create_dir_all(&dir);
        let path = store::unused(&dir, &a.name);
        let i = self.add_down(path.clone(), a.req.url.as_str(), a.size, a.quiet, 0);
        if a.data.is_none() { if let Some(d) = self.downs.last_mut() { d.again = Some(a.req.clone()) } }
        let (net, p, quiet) = (self.ctx(a.quiet).net.clone(), self.proxy.clone(), a.quiet);
        let task = self.ctx.rt.spawn(async move {
            let part = path.with_file_name(format!("{}.yarim", path.file_name().unwrap_or_default().to_string_lossy()));
            let from = a.req.url.to_string();
            let mut last = Instant::now();
            let cell = std::sync::Mutex::new(&mut last);
            let r = match a.data {
                Some(d) => std::fs::write(&part, &d).map(|()| d.len() as u64).map_err(|e| e.to_string()),
                None => net.save(a.req, &part, |n, t| {
                    if let Ok(mut l) = cell.lock() { if l.elapsed() > Duration::from_millis(150) { **l = Instant::now(); let _ = p.send_event(Msg::Down(i, n, t)); } }
                    true
                }).await,
            };
            let r = match r {
                Ok(n) => {
                    // Windows dosyanın internetten geldiğini bilsin (SmartScreen uyarısı çalışır)
                    if cfg!(windows) {
                        let mut z = part.clone().into_os_string();
                        z.push(":Zone.Identifier");
                        let _ = std::fs::write(z, if quiet { "[ZoneTransfer]\r\nZoneId=3\r\n".into() } else { format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={from}\r\n") });
                    }
                    std::fs::rename(&part, &path).map(|_| n).map_err(|e| e.to_string())
                }
                Err(e) => { let _ = std::fs::remove_file(&part); Err(e) }
            };
            let _ = p.send_event(Msg::Saved(i, r));
        });
        if let Some(d) = self.downs.last_mut() { d.task = Some(task) }
        self.tell("İndiriliyor…");
    }

    // ---- çizim ----

    fn label(&mut self, r: R, s: &str, size: f32, weight: u16, c: Rgba, center: bool) -> f32 {
        let k = self.k;
        let f = self.sh.pick(&"system-ui".into(), weight, false);
        let mut t = s.to_string();
        let mut w = self.sh.width(f, size, 0.0, &t);
        if w > r.w {
            let dots = self.sh.width(f, size, 0.0, "…");
            let (mut x, mut o) = (0.0, String::new());
            let mut last = None;
            for ch in s.chars() {
                let g = self.sh.glyph(f, ch);
                let a = (g.adv + self.sh.near(last.replace(g), g)) * size;
                if x + a + dots > r.w { break }
                x += a;
                o.push(ch);
            }
            (t, w) = (o + "…", x + dots);
        }
        let fc = self.sh.face(f).clone();
        let x = r.x + if center { ((r.w - w) / 2.0).max(0.0) } else { 0.0 };
        let base = r.y + r.h / 2.0 + (fc.asc - fc.desc) * size / 2.0;
        self.cv.text(&mut self.sh, x * k, base * k, &t, f, size * k, 0.0, c);
        w
    }
    fn rect(&mut self, r: R, c: Rgba, rad: f32) {
        let k = self.k;
        let rad = tema::with(|t| t.bend(rad, r.w.min(r.h)));
        self.cv.rect(R::new(r.x * k, r.y * k, r.w * k, r.h * k), c, [rad * k; 4]);
    }
    fn icon(&mut self, n: &'static str, cx: f32, cy: f32, size: f32, c: Rgba, fill: bool) {
        let px = (size * self.k).round() as u32;
        let key = (n, px, (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32 | (fill as u32) << 24);
        if !self.icons.contains_key(&key) {
            let col = format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
            let s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path d=\"{}\" fill=\"{}\" stroke=\"{col}\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>", svg_icon(n), if fill { &col } else { "none" });
            self.icons.insert(key, paint::decode(s.as_bytes(), px, px, &self.ctx.fonts.db).unwrap_or_default());
        }
        let p = self.icons[&key].clone();
        self.stamp(&p, px, cx * self.k - px as f32 / 2.0, cy * self.k - px as f32 / 2.0);
    }
    fn stamp(&mut self, p: &[[u8; 4]], w: u32, x: f32, y: f32) {
        self.cv.stamp(p, w as usize, x.round() as i64, y.round() as i64);
    }
    fn button(&mut self, r: R, icon: &'static str, a: Act, on: bool) {
        if r.has(self.mouse.0, self.mouse.1) && on && self.menu.is_none() {
            self.rect(r, field(), 8.0);
        }
        self.icon(icon, r.x + r.w / 2.0, r.y + r.h / 2.0, 20.0, if on { ink() } else { shade(Rgba(78, 78, 92, 255)) }, false);
        if on { self.hot.push((r, a)) }
    }

    fn draw(&mut self, ev: &ActiveEventLoop) {
        let Some(win) = self.win.clone() else { return };
        let s = win.inner_size();
        let (Some(pw), Some(ph)) = (std::num::NonZeroU32::new(s.width), std::num::NonZeroU32::new(s.height)) else { return };
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        (self.live, self.strip, self.slide) = (false, false, false);
        // Yumuşak geçiş: her karede kalan yolun sabit bir oranı alınır
        let ease = |v: &mut f32, to: f32, speed: f32, live: &mut bool, tiny: f32| {
            if (*v - to).abs() <= tiny { *v = to } else { *v += (to - *v) * (1.0 - (-dt * speed).exp()); *live = true }
        };
        if self.wide.is_some() && self.film().is_none() { self.narrow() }
        let film = self.film();
        let (w, h) = self.size();
        let (n, pins) = (self.tabs.len(), self.pins());
        let heads = self.heads();
        let tucked: Vec<bool> = (0..n).map(|i| self.tucked(i)).collect();
        let each = ((w - 60.0 - Self::wing(w) - PINNED * pins as f32 - heads) / (n - pins - tucked.iter().filter(|t| **t).count()).max(1) as f32).clamp(44.0, 210.0);
        let (mut live, mut strip, mut slide) = (false, false, false);
        let c = self.cur.min(self.tabs.len() - 1);
        self.cur = c;
        if side() > 0.0 { self.ghosts.clear() }
        for (t, tucked) in self.tabs.iter_mut().zip(tucked) { ease(&mut t.w, if t.pin { PINNED } else if tucked { 0.0 } else { each }, 20.0, &mut live, 0.4) }
        for g in &mut self.ghosts { ease(&mut g.w, 0.0, 13.0, &mut live, 1.5) }
        self.ghosts.retain(|g| g.w > 0.0);
        let both = if film.is_some() { [film, None] } else { [Some(c), self.mate()] };
        for c in both.into_iter().flatten() {
            let r = self.pane(c);
            let z = self.tabs[c].zoom;
            let t = &mut self.tabs[c];
            if let Some(sc) = &t.scene {
                t.to = t.to.clamp(0.0, (sc.h - r.h / z).max(0.0));
                t.x = t.x.clamp(0.0, (sc.w - r.w / z).max(0.0));
            }
            ease(&mut t.y, t.to, 16.0, &mut slide, 0.3);
            let mut moved = vec![];
            for (n, r) in &mut t.rolls {
                for i in 0..2 { ease(&mut r.at[i], r.to[i], 16.0, &mut live, 0.3) }
                let far = (r.at[0] - r.sent[0]).abs() + (r.at[1] - r.sent[1]).abs();
                if far > 40.0 || far > 0.0 && r.at == r.to { r.sent = r.at; moved.push((*n, r.at)) }
            }
            let l = t.load;
            ease(&mut t.shown, l, if l >= 1.0 { 14.0 } else { 5.0 }, &mut strip, 0.004);
            let live = t.scene.as_ref().is_some_and(|s| s.live & 8 != 0);
            let far = (t.y - t.seen).abs();
            // Durulan yer de bildirilir: yoksa sayfa, başa dönüldüğünü bilmez
            if far > if live { 6.0 } else { r.h / z * 0.4 } || live && far > 0.0 && t.y == t.to { t.seen = t.y; let y = t.y; self.send(c, Cmd::View(y)) }
            for (n, at) in moved { self.send(c, Cmd::Roll(n, at[0], at[1])) }
        }
        (self.live, self.strip, self.slide) = (live, strip, slide);
        let same = (self.cv.w, self.cv.h) == (s.width as usize, s.height as usize);
        self.cv.resize(s.width as usize, s.height as usize);
        self.soften(w, h, same, !live);
        self.cam_ready();
        let tick = std::mem::take(&mut self.fx.tick);
        // Harf belirirken yalnızca yazı alanı, sayfa değişince yalnızca değişen yerleri çizilir
        let whole = self.whole.replace(false);
        let calm = !whole && same && !live && self.intro.is_none() && self.lamp.is_none();
        // Yalnızca kayan sayfanın görüntüsü taşınır, açılan ve yerinde duran yerler çizilir
        let slid = calm && self.seats.iter().any(|q| self.index(q.0).is_some_and(|i| self.seat(i) != *q));
        let calm = calm && (!slid || self.typing.is_none() && film.is_none() && self.slid(w, h));
        let part = self.typing.take().filter(|_| calm);
        let hurt = paint::merged(std::mem::take(&mut self.hurt).into_iter().filter(|_| calm), 6);
        if part.is_none() && !hurt.is_empty() {
            let (n, area) = (hurt.len(), hurt.iter().map(|r| r.w * r.h).sum::<f32>());
            self.patch(&hurt, w, h);
            let few = if slid { both.into_iter().flatten().map(|i| self.seat(i).1).chain(hurt).collect() } else { hurt };
            self.present(&win, pw, ph, Some(few));
            self.fx.settle();
            return clock(self.last, &format!("{n} parça {area}{}", if slid { " kaydı" } else { "" }));
        }
        // Pencerenin örtüsü kalktı: tuvaldeki görüntü olduğu gibi verilir
        if part.is_none() && calm && film.is_none() && (tick || !self.webby()) {
            // Geçişin sıradaki karesi: hiçbir şey yeniden çizilmez, yalnızca o yerler verilir
            let few = (tick && !self.fx.whole_due()).then(Vec::new);
            self.present(&win, pw, ph, few);
            self.float_show();
            self.fx.settle();
            return clock(self.last, "aynı");
        }
        if self.addr.is_none() && self.find.is_none() { self.glide = None }
        if let Some(r) = part { self.cv.push(r, [0.0; 4]) }
        self.hot.clear();
        if part.is_none() { self.fx.no_lanes() }
        if film.is_none() && self.webby() {
            // Menü ve öneriler sayfanın üstüne çizilemez; açıkken sayfa aşağı kayar, boyu değişmez
            let float = self.float(ev, w, h);
            let push = if float { if self.asks.is_empty() { 0.0 } else { 62.0 } } else { self.room(w, h) };
            self.ground(R::new(0.0, top_h(), w, h - top_h()), true, panel());
            if push != self.push { self.push = push; self.place() }
        } else {
            self.push = 0.0;
            self.float_hide();
        }
        if part.is_none() { self.seats.clear(); for i in both.into_iter().flatten() { if self.tabs[i].web.is_none() { self.draw_page(i) } } }
        if let (Some(m), Some(p)) = (both[1], self.pair) {
            let r = R::new(seam_at(p.at, side(), w) - GAP / 2.0, top_h(), GAP, h - top_h());
            // Çizgi rengi camda saydamdır, altı boş kalmasın
            self.rect(r, bg(), 0.0);
            self.rect(r, if self.seam.is_some() || self.on_grip(self.mouse.0, self.mouse.1) { dim() } else { line() }, 0.0);
            // Araç çubuğunun hangi sayfayı yönettiği üstteki çizgiden anlaşılır
            for i in [c, m] {
                let (r, col) = (self.pane(i), if i != c { shade(Rgba(44, 44, 57, 255)) } else { self.tint(i) });
                self.rect(R::new(r.x, r.y - MARK, r.w, MARK), col, 0.0);
            }
        }
        if film.is_none() { self.draw_bars(w); if side() > 0.0 { self.draw_side(h) } self.draw_note(w); self.draw_card(w) }
        self.draw_over(w, h);
        if film.is_none() { self.draw_lamp(w, h) }
        if part.is_some() { self.cv.pop() }
        self.float_show();
        // Sistem motorunun sayfası tuvalin üstünde durur, animasyon orada görünmez
        if self.webby() || film.is_some() { self.intro = None }
        if let Some(i) = &mut self.intro {
            let db = &self.ctx.fonts.db;
            if i.draw(&mut self.cv, &mut self.sh, db, self.k) { self.live = true } else { self.intro = None; self.paint() }
        } else { self.up.seen() }
        self.patch(&hurt, w, h);
        let k = self.k;
        let few = part.map(|r| { let (x, y) = ((r.x * k).floor() - 1.0, (r.y * k).floor() - 1.0); hurt.into_iter().chain([R::new(x, y, (r.w * k).ceil() + 3.0, (r.h * k).ceil() + 3.0)]).collect() });
        self.present(&win, pw, ph, few);
        self.fx.settle();
        clock(self.last, "bütün");
    }
    /// Sayfaların verilen yerlerini (pencerenin pikselleriyle) yeniden çizer; üstlerindeki menü ve iletiler de yenilenir
    fn patch(&mut self, l: &[R], w: f32, h: f32) {
        let hot = std::mem::take(&mut self.hot);
        for r in l {
            self.cv.push(*r, [0.0; 4]);
            let film = self.film();
            let bars = film.is_none() && (r.y < (top_h() * self.k).ceil() || r.x < (side() * self.k).ceil());
            let l = if film.is_some() { [film, None] } else { [Some(self.cur), self.mate()] };
            for i in l.into_iter().flatten() { if self.tabs[i].web.is_none() { self.draw_page(i) } }
            if bars { self.draw_bars(w); if side() > 0.0 { self.draw_side(h) } }
            if film.is_none() { self.draw_note(w); self.draw_card(w) }
            self.draw_over(w, h);
            self.cv.pop();
        }
        self.hot = hot;
    }
    /// Tuvali pencereye aktarır; `few`: yalnızca bu yerler değişti
    fn present(&mut self, win: &Window, pw: std::num::NonZeroU32, ph: std::num::NonZeroU32, few: Option<Vec<R>>) {
        self.fx.begin();
        let (cw, ch) = (self.cv.w, self.cv.h);
        if let Some(mut b) = self.surf.as_mut().and_then(|s| { s.resize(pw, ph).ok()?; s.buffer_mut().ok() }) {
            if b.len() == self.cv.px.len() {
                let all = R::new(0.0, 0.0, cw as f32, ch as f32);
                let few = few.filter(|_| b.age() == 1).map(|mut l| { l.extend(self.fx.areas()); l });
                let l: Vec<softbuffer::Rect> = few.unwrap_or_default().iter().map(|r| r.and(&all)).filter_map(|r| {
                    Some(softbuffer::Rect { x: r.x as u32, y: r.y as u32, width: std::num::NonZeroU32::new(r.w as u32)?, height: std::num::NonZeroU32::new(r.h as u32)? })
                }).collect();
                for r in &l {
                    let (x, w) = (r.x as usize, r.width.get() as usize);
                    for y in r.y as usize..(r.y + r.height.get()) as usize { let i = y * cw + x; b[i..i + w].copy_from_slice(&self.cv.px[i..i + w]) }
                }
                if l.is_empty() { b.copy_from_slice(&self.cv.px) }
                self.fx.lay(&mut b, cw, (0.0, 0.0));
                win.pre_present_notify();
                let _ = if l.is_empty() { b.present() } else { b.present_with_damage(&l) };
            }
        }
        for i in [Some(self.cur), self.mate()].into_iter().flatten() { for _ in 0..std::mem::take(&mut self.tabs[i].fresh) { self.send(i, Cmd::Drawn) } }
    }
    /// Sayfadaki yerlerin pencerede kapladığı pikseller
    fn placed(&self, c: usize, l: Vec<(R, bool)>) -> Vec<R> {
        let (k, t, r) = (self.k, &self.tabs[c], self.pane(c));
        let (z, v) = (t.zoom * k, R::new((r.x * k).round(), (r.y * k).round(), (r.w * k).round(), (r.h * k).round()));
        let at = [((v.x - t.x * z).round(), (v.y - t.y * z).round()), (v.x, v.y)];
        l.into_iter().map(|(q, fixed)| {
            let (dx, dy) = at[fixed as usize];
            let (x, y) = ((q.x * z + dx).floor() - 1.0, (q.y * z + dy).floor() - 1.0);
            R::new(x, y, ((q.x + q.w) * z + dx).ceil() + 1.0 - x, ((q.y + q.h) * z + dy).ceil() + 1.0 - y).and(&v)
        }).filter(|r| r.w > 0.0 && r.h > 0.0).collect()
    }

    /// Menü, öneri ya da arama kutusunu ayrı küçük pencerede gösterir. false: açılamadı, sayfa aşağı kaydırılsın
    fn float(&mut self, ev: &ActiveEventLoop, w: f32, h: f32) -> bool {
        let card = self.card_at(w);
        // Linux ve macOS'ta küçük pencere öteki programların da üstünde kalırdı; kart uzun durduğu için orada sayfa aşağı kayar
        if card.is_some() && !cfg!(windows) {
            if let Some(p) = self.pop.as_mut().filter(|p| p.on) { p.on = false; p.win.set_visible(false) }
            return false;
        }
        let at = if let Some(m) = &self.menu { Some(menu_at(m, w, h)) } else if self.addr.is_some() && !self.sugg.is_empty() { Some(self.sugg_at(w)) } else if self.find.is_some() { Some(find_at(w)) } else { card };
        let Some(at) = at else {
            self.float_hide();
            return true;
        };
        let (Some(main), k) = (self.win.clone(), self.k) else { return false };
        let at = R::new(at.x - 1.0, at.y.max(top_h()) - 1.0, at.w + 2.0, at.h + at.y - at.y.max(top_h()) + 2.0);
        if self.pop.is_none() {
            let a = Window::default_attributes().with_title("").with_decorations(false).with_resizable(false).with_visible(false).with_active(false).with_inner_size(winit::dpi::PhysicalSize::new(10, 10));
            #[cfg(windows)]
            let a = {
                use winit::{platform::windows::{CornerPreference, WindowAttributesExtWindows}, raw_window_handle::{HasWindowHandle, RawWindowHandle}};
                let a = a.with_skip_taskbar(true).with_corner_preference(CornerPreference::Round);
                match main.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => a.with_owner_window(h.hwnd.get()), _ => a }
            };
            #[cfg(target_os = "linux")]
            let a = winit::platform::x11::WindowAttributesExtX11::with_override_redirect(a, true);
            #[cfg(target_os = "macos")]
            let a = a.with_window_level(winit::window::WindowLevel::AlwaysOnTop);
            let Ok(p) = ev.create_window(a).map(Rc::new) else { return false };
            let Some(surf) = softbuffer::Context::new(p.clone()).ok().and_then(|c| softbuffer::Surface::new(&c, p.clone()).ok()) else { return false };
            self.pop = Some(Pop { win: p, surf, at: R::new(0.0, 0.0, 0.0, 0.0), on: false, key: false, over: false });
        }
        let (Some(p), Ok(o)) = (self.pop.as_mut(), main.inner_position()) else { return false };
        let same = |a: &R, b: &R| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 0.5;
        if !p.on || !same(&p.at, &at) {
            p.win.set_outer_position(winit::dpi::PhysicalPosition::new(o.x + (at.x * k).round() as i32, o.y + (at.y * k).round() as i32));
            let _ = p.win.request_inner_size(winit::dpi::PhysicalSize::new((at.w * k).round() as u32, (at.h * k).round() as u32));
            p.at = at;
        }
        true
    }
    fn float_hide(&mut self) {
        let Some(p) = self.pop.as_mut().filter(|p| p.on) else { return };
        p.on = false;
        p.win.set_visible(false);
        #[cfg(target_os = "linux")]
        for (i, t) in self.tabs.iter().enumerate() { if let Some(v) = t.web.as_ref().filter(|_| self.seen(i)) { v.redraw() } }
    }
    /// Ana tuvalin ilgili bölümünü küçük pencereye kopyalar
    fn float_show(&mut self) {
        let k = self.k;
        let cv = &self.cv;
        let need = self.webby() && (self.menu.is_some() || self.find.is_some() || self.addr.is_some() && !self.sugg.is_empty() || cfg!(windows) && self.card_at(cv.w as f32 / k).is_some());
        let Some(p) = self.pop.as_mut().filter(|_| need) else { return };
        let (w, h) = ((p.at.w * k).round() as u32, (p.at.h * k).round() as u32);
        let (Some(nw), Some(nh)) = (std::num::NonZeroU32::new(w), std::num::NonZeroU32::new(h)) else { return };
        if p.surf.resize(nw, nh).is_err() { return }
        if let Ok(mut b) = p.surf.buffer_mut() {
            let (x0, y0) = ((p.at.x * k).round().max(0.0) as usize, (p.at.y * k).round().max(0.0) as usize);
            let bw = b.len() / h as usize;
            for y in 0..h as usize {
                for x in 0..bw {
                    b[y * bw + x] = if x0 + x < cv.w { cv.px.get((y0 + y) * cv.w + x0 + x).copied().unwrap_or(0) } else { 0 };
                }
            }
            self.fx.lay(&mut b, bw, (x0 as f32, y0 as f32));
            let _ = b.present();
        }
        if !p.on { p.on = true; p.win.set_visible(true) }
    }
    fn sugg_at(&self, w: f32) -> R {
        R::new(150.0, under() - 2.0, (w - 150.0 - self.right(w) - Self::ydkos(w) - if w > 620.0 && self.tabs[self.cur].url.starts_with("http") { PILL } else { 0.0 }).max(80.0), 36.0 * self.sugg.len() as f32 + 12.0)
    }
    /// Açık menü, öneri listesi, arama kutusu ve sorular için gereken boy
    fn room(&self, w: f32, h: f32) -> f32 {
        let mut p: f32 = 0.0;
        if let Some(m) = &self.menu { let r = menu_at(m, w, h); p = p.max(r.y + r.h + 8.0 - top_h()) }
        if self.addr.is_some() && !self.sugg.is_empty() { p = p.max(36.0 * self.sugg.len() as f32 + 18.0) }
        if self.find.is_some() { p = p.max(62.0) }
        if !self.asks.is_empty() { p = p.max(62.0) }
        if let Some(r) = self.card_at(w) { p = p.max(r.y + r.h + 10.0 - top_h()) }
        p.min(h - top_h())
    }
    fn tint(&self, i: usize) -> Rgba {
        if self.tabs[i].quiet { VIOLET } else { red() }
    }
    /// Güncelleme kartının yeri. Menü, öneri ya da başka soru açıkken beklemeye geçer
    fn card_at(&self, w: f32) -> Option<R> {
        let busy = self.menu.is_some() || self.find.is_some() || self.addr.is_some() && !self.sugg.is_empty() || !self.asks.is_empty();
        let film = self.tabs.get(self.cur).and_then(|t| t.web.as_ref()).is_some_and(|v| v.fullscreen);
        let cw = (w - 24.0).min(460.0);
        (self.card && self.news.is_some() && !busy && !film).then(|| R::new(((w - cw) / 2.0).round(), top_h() + 10.0, cw, 112.0))
    }
    /// Güncelleme iletisinin yeri: sayfanın sol üst köşesi. Sistem motorunun sayfası üstüne çizdirmez, orada araç çubuğu kullanılır
    fn note_at(&self) -> Option<R> {
        let n = self.note.as_ref().filter(|n| !n.hush && !n.over())?;
        if self.film().is_some() || self.webby() || self.card_at(self.size().0).is_some() { return None }
        let r = self.pane(self.cur);
        let r = self.mate().map(|m| self.pane(m)).filter(|m| m.x < r.x).unwrap_or(r);
        Some(R::new(r.x + 10.0, r.y + 10.0, 250.0, if n.bar().is_some() { 48.0 } else { 36.0 }))
    }
    fn draw_note(&mut self, w: f32) {
        let Some(n) = self.note.as_ref().filter(|n| !n.hush && !n.over()) else { return };
        let (text, bar, moves, at, missed) = (n.text(), n.bar(), n.moves(), n.at.elapsed().as_secs_f32(), n.kind == haber::Kind::Missed);
        if self.webby() {
            let top = self.top();
            if let Some((a, b)) = bar {
                self.rect(R::new(0.0, top - 3.0, w, 3.0), field(), 0.0);
                self.rect(R::new(w * a, top - 3.0, w * (b - a), 3.0), red(), 0.0);
            }
            // Adresin üstünde kısa süre durur
            if at < 3.0 && self.say.is_none() && self.addr.is_none() {
                let r = R::new(150.0, tabs_h() + 6.0, (w - 150.0 - self.right(w) - Self::ydkos(w) - if w > 620.0 { PILL } else { 0.0 }).max(80.0), 34.0);
                self.rect(r, dusk(0.15), 10.5);
                self.label(R::new(r.x + 16.0, r.y, r.w - 32.0, r.h), &text, 14.0, 400, ink(), false);
            }
            return;
        }
        let Some(r) = self.note_at() else { return };
        self.sheet(4, r, 10.0, panel());
        self.hot.push((r, Act::Hush));
        let (cx, cy) = (r.x + 20.0, r.y + 18.0);
        if moves {
            for q in 0..3 { let g = at * 6.0 - q as f32 * 0.7; self.rect(R::new(cx + g.cos() * 6.0 - 1.8, cy + g.sin() * 6.0 - 1.8, 3.6, 3.6), { let c = red(); Rgba(c.0, c.1, c.2, 255 - q * 80) }, 1.8) }
        } else {
            self.rect(R::new(cx - 3.5, cy - 3.5, 7.0, 7.0), if missed { dim() } else { red() }, 3.5);
        }
        self.label(R::new(r.x + 38.0, r.y, r.w - 48.0, 36.0), &text, 13.5, 600, ink(), false);
        if let Some((a, b)) = bar {
            let t = R::new(r.x + 12.0, r.y + 36.0, r.w - 24.0, 4.0);
            self.rect(t, field(), 2.0);
            self.rect(R::new(t.x + t.w * a, t.y, t.w * (b - a), 4.0), red(), 2.0);
        }
    }
    /// Yalnızca iletinin yeri yeniden çizilir; bütün pencereyi çizmek açılışta zayıf bilgisayarı yorar
    fn note_only(&mut self) {
        if self.webby() || self.pair.is_some() { return self.paint() }
        let (k, r) = (self.k, self.pane(self.cur));
        self.hurt.push(R::new(((r.x + 8.0) * k).floor(), ((r.y + 8.0) * k).floor(), (254.0 * k).ceil(), (52.0 * k).ceil()));
        self.redraw();
    }
    /// İletinin süresini ve hareketini yürütür; sonraki uyanma zamanını verir
    fn note_step(&mut self) -> Option<Instant> {
        let (over, moves, at) = self.note.as_ref().filter(|n| !n.hush).map(|n| (n.over(), n.moves(), n.at))?;
        let now = Instant::now();
        if over { self.note = None; self.paint(); return None }
        // Saniyede 25 kare yeter
        let next = self.last + Duration::from_millis(if self.webby() { 500 } else { 40 });
        if moves && next <= now { self.note_only() }
        Some(if moves { next.max(now + Duration::from_millis(5)) } else if at.elapsed() < Duration::from_secs(5) { now + Duration::from_millis(100) } else { now + Duration::from_secs(1) })
    }
    fn draw_card(&mut self, w: f32) {
        let (Some(r), Some(n)) = (self.card_at(w), self.news.clone()) else { return };
        let (head, text, yes) = match &n {
            News::Offer(v) => (format!("Kızıl {v} çıktı"), "Güncellemeyi şimdi yüklemek ister misin?".to_string(), Some("Yükle")),
            News::Load(v, p) => (format!("Kızıl {v} yükleniyor"), format!("%{p}. Bu sırada gezinmeye devam edebilirsin."), None),
            News::Set(v) => (format!("Kızıl {v} kuruluyor"), "Birkaç saniye sürer.".into(), None),
            News::Ready(v) => (format!("Kızıl {v} hazır"), "Yeniden başlatılsın mı? Sekmelerin geri açılır.".into(), Some("Yeniden başlat")),
            // Yayın sayfasında yalnızca sıradan Kızıl durur
            News::Manual(v) if surum::special() => (format!("Kızıl {v} çıktı"), "Kendiliğinden kurulamadı. Bu sürüme yeni dosyası gerekiyor.".into(), None),
            News::Manual(v) => (format!("Kızıl {v} çıktı"), "İndirme sayfasını açmak ister misin?".into(), Some("Sayfayı aç")),
            _ => return,
        };
        self.sheet(3, r, 12.0, panel());
        self.hot.push((r, Act::Card));
        self.stamp_logo(r.x + 16.0, r.y + 16.0, 34.0);
        self.label(R::new(r.x + 64.0, r.y + 11.0, r.w - 80.0, 24.0), &head, 15.0, 600, ink(), false);
        self.label(R::new(r.x + 64.0, r.y + 34.0, r.w - 80.0, 20.0), &text, 13.5, 400, dim(), false);
        let y = r.y + r.h - 46.0;
        if let Some(p) = match n { News::Load(_, p) => Some(p), News::Set(_) => Some(100), _ => None } {
            let bw = r.w - 144.0;
            self.rect(R::new(r.x + 16.0, y + 15.0, bw, 4.0), field(), 2.0);
            self.rect(R::new(r.x + 16.0, y + 15.0, bw * p as f32 / 100.0, 4.0), red(), 2.0);
        }
        let last = r.x + r.w - 16.0;
        self.pill(R::new(last - 92.0, y, 92.0, 34.0), if yes.is_some() { "Sonra" } else { "Gizle" }, line(), Act::Later);
        if let Some(t) = yes { self.pill(R::new(last - 102.0 - 138.0, y, 138.0, 34.0), t, red(), Act::Update) }
    }
    /// Kılavuzdaki konunun düğmesini gerçek pencerede gösterir; menüdeyse menüyü açar
    fn point(&mut self, t: Option<&'static guide::Topic>) {
        let Some((t, p)) = t.and_then(|t| Some((t, t.place?))) else { return };
        (self.addr, self.find, self.menu) = (None, None, None);
        if let Place::Row(n) = p {
            self.act(Act::Menu);
            let h = self.size().1;
            if let Some(m) = &mut self.menu {
                if let Some(i) = m.items.iter().position(|x| x.0 == n) { m.reveal(i, h) }
            }
        }
        self.lamp = Some((t, Instant::now()));
        self.paint();
    }
    /// Tema değişti: simgeler, pencerenin başlığı ve açık duran kendi sayfalarımız yenilenir
    fn themed(&mut self, but: Option<u64>) {
        self.icons.clear();
        if let Some(w) = &self.win { w.set_theme(Some(if tema::with(|t| t.day()) { Theme::Light } else { Theme::Dark })) }
        for i in 0..self.tabs.len() {
            let t = &mut self.tabs[i];
            // Adresinde iş taşıyan sayfalar yeniden açılmaz
            if !t.own || t.tx.is_none() || Some(t.id) == but || t.url.contains('?') && !t.url.starts_with("kizil:kilavuz") { continue }
            (t.nav, t.back_to) = (Nav::Same, Some(t.y));
            let u = t.url.clone();
            self.load(i, &u);
        }
        self.paint();
    }
    /// Gösterilen yer. Yıldız ve motor düğmesi yalnızca site açıkken çizilir; o zaman çıkacakları yer verilir (true)
    fn lamp_at(&self, p: Place, w: f32) -> Option<(R, bool)> {
        let hot = |a: Act| self.hot.iter().rev().find(|h| h.1 == a).map(|h| (h.0, false));
        match p {
            Place::Addr => hot(Act::Addr),
            Place::New => hot(Act::New),
            Place::Split => hot(Act::Split),
            Place::Star => hot(Act::Star).or(Some((R::new(w - self.right(w) - Self::ydkos(w) - if w > 620.0 { PILL } else { 0.0 } - 36.0, tabs_h() + 9.0, 28.0, 28.0), true))),
            Place::Pin => hot(Act::Pin).or(Some((R::new(w - self.right(w) - Self::ydkos(w) - if w > 620.0 { PILL } else { 0.0 } - 96.0, tabs_h() + 9.0, 28.0, 28.0), true))),
            Place::Down => hot(Act::Downs),
            Place::Tab => hot(Act::Tab(self.cur)),
            Place::Ydkos => hot(Act::Ydkos).or(hot(Act::Menu)),
            Place::Engine => hot(Act::Engine).or(Some((self.pill_at(w), true))),
            Place::Row(n) => self.menu.as_ref()?.items.iter().position(|x| x.0 == n).and_then(|i| hot(Act::Pick(i))),
        }
    }
    /// Pencereyi karartır, gösterilen yeri açık bırakır ve yanına ok koyar
    fn draw_lamp(&mut self, w: f32, h: f32) {
        let Some((t, at)) = self.lamp else { return };
        let Some((r, ghost)) = t.place.and_then(|p| self.lamp_at(p, w)) else { self.lamp = None; return };
        let q = R::new(r.x - 4.0, r.y - 4.0, r.w + 8.0, r.h + 8.0);
        let dark = Rgba(0, 0, 0, 165);
        for d in [R::new(0.0, 0.0, w, q.y), R::new(0.0, q.y + q.h, w, h - q.y - q.h), R::new(0.0, q.y, q.x, q.h), R::new(q.x + q.w, q.y, w - q.x - q.w, q.h)] {
            if d.w > 0.0 && d.h > 0.0 { self.rect(d, dark, 0.0) }
        }
        if ghost {
            self.rect(q, panel(), 0.0);
            self.rect(r, field(), r.h / 2.0);
            if matches!(t.place, Some(Place::Star | Place::Pin)) { self.icon(if t.place == Some(Place::Pin) { "igne" } else { "yildiz" }, r.x + 14.0, r.y + 14.0, 18.0, ink(), false) } else {
                self.rect(R::new(r.x + 12.0, r.y + 10.5, 7.0, 7.0), red(), 3.5);
                self.label(R::new(r.x + 25.0, r.y, r.w - 32.0, r.h), surum::own(), 12.5, 600, ink(), false);
            }
        }
        // Menünün hangi düğmeden açıldığı da görünsün
        if matches!(t.place, Some(Place::Row(_))) {
            let m = R::new(w - 40.0, tabs_h() + 7.0, 32.0, 32.0);
            self.rect(m, red(), 8.0);
            self.icon("menu", m.x + 16.0, m.y + 16.0, 20.0, on_red(), false);
        }
        // Çerçeve birkaç saniye nefes alır, sonra durur; işlemci boşa çalışmaz
        let s = at.elapsed().as_secs_f32();
        let a = if s < 4.0 { self.live = true; 0.65 + 0.35 * (s * 6.0).cos() } else { 1.0 };
        let k = self.k;
        let (pw, ph) = ((q.w * k).round() as u32, (q.h * k).round() as u32);
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {0} {1}\"><rect x=\"1.5\" y=\"1.5\" width=\"{2}\" height=\"{3}\" rx=\"9\" fill=\"none\" stroke=\"{4}\" stroke-opacity=\"{a:.2}\" stroke-width=\"3\"/></svg>", q.w, q.h, q.w - 3.0, q.h - 3.0, surum::hex(surum::accent()));
        if let Some(p) = paint::decode(svg.as_bytes(), pw, ph, &self.ctx.fonts.db) { self.stamp(&p, pw, q.x * k, q.y * k) }
        // Yazı balonu: menü satırında solda, düğmelerde altta
        let f = self.sh.pick(&"system-ui".into(), 600, false);
        let tw = (self.sh.width(f, 15.0, 0.0, t.say) + 36.0).min(w - 16.0);
        let (b, tip) = if matches!(t.place, Some(Place::Row(_))) {
            (R::new((q.x - tw - 18.0).max(8.0), q.y + q.h / 2.0 - 22.0, tw, 44.0), (q.x - 4.0, q.y + q.h / 2.0, true))
        } else {
            let c = q.x + q.w / 2.0;
            (R::new((c - tw / 2.0).clamp(8.0, (w - tw - 8.0).max(8.0)), q.y + q.h + 18.0, tw, 44.0), (c, q.y + q.h + 4.0, false))
        };
        // Ok: ince şeritlerden üçgen
        for i in 0..15 {
            let i = i as f32;
            self.rect(if tip.2 { R::new(tip.0 - i - 1.0, tip.1 - i * 0.7, 1.5, i * 1.4 + 1.0) } else { R::new(tip.0 - i * 0.7, tip.1 + i, i * 1.4 + 1.0, 1.5) }, red(), 0.0);
        }
        self.rect(b, red(), 12.0);
        self.label(b, t.say, 15.0, 600, on_red(), true);
        let hint = R::new(b.x, b.y + b.h + 8.0, b.w.max(210.0), 20.0);
        self.label(R::new(hint.x.min(w - hint.w - 8.0), hint.y, hint.w, hint.h), "Kapatmak için boş yere tıkla", 13.0, 400, Rgba(236, 236, 242, 255), false);
    }
    /// Sayfanın pencerede duracağı yer
    fn seat(&self, c: usize) -> (u64, R, f32, f32, f32) {
        let (k, t, r) = (self.k, &self.tabs[c], self.pane(c));
        let (z, v) = (t.zoom * k, R::new((r.x * k).round(), (r.y * k).round(), (r.w * k).round(), (r.h * k).round()));
        (t.id, v, (v.x - t.x * z).round(), (v.y - t.y * z).round(), z)
    }
    /// Kayan sayfanın tuvaldeki görüntüsünü taşır, yeniden çizilecek yerleri `hurt`e ekler. Bütünü çizilmeliyse false
    fn slid(&mut self, w: f32, h: f32) -> bool {
        // Sayfanın üstünde duran kutular onunla kaymaz
        // Pencerenin arka planı sayfayla kaymaz
        if self.cam.has() && self.seats.iter().any(|q| self.index(q.0).is_some_and(|i| self.tabs[i].own)) { return false }
        if self.webby() || self.addr.is_some() || self.find.is_some() || self.menu.is_some() || self.say.is_some() || !self.asks.is_empty() || self.downs.iter().any(|d| d.end.is_none()) || self.tabs[self.cur].offer.is_some() || self.card_at(w).is_some() || self.note_at().is_some() { return false }
        let k = self.k;
        let mut out = vec![];
        for (id, v, x, y, z) in self.seats.clone() {
            let Some(i) = self.index(id).filter(|i| self.seen(*i)) else { return false };
            let now = self.seat(i);
            if now == (id, v, x, y, z) { continue }
            let d = now.3 - y;
            let Some(s) = self.tabs[i].scene.clone().filter(|_| (now.1, now.2, now.4) == (v, x, z) && d.abs() < v.h * 0.8) else { return false };
            self.cv.slide(v, d as isize);
            out.extend(self.hurt.iter().map(|r| R::new(r.x, r.y + d, r.w, r.h).and(&v)));
            out.push(if d > 0.0 { R::new(v.x, v.y, v.w, d) } else { R::new(v.x, v.y + v.h + d, v.w, -d) });
            // Kaydırma çubuğu ve alttaki bağlantı adresi
            let bar = (12.0 * k).ceil();
            out.push(R::new(v.x + v.w - bar, v.y, bar, v.h));
            let tip = R::new(v.x, ((h - 26.0) * k).floor(), v.w * 0.72 + 24.0 * k, 27.0 * k);
            out.extend([tip.and(&v), R::new(tip.x, tip.y + d, tip.w, tip.h).and(&v)]);
            out.extend(paint::moored(&s.list, z, x, (y, now.3), &v));
        }
        self.hurt.extend(out.into_iter().filter(|r| r.w > 0.0 && r.h > 0.0));
        true
    }
    fn draw_page(&mut self, c: usize) {
        let k = self.k;
        let z = self.tabs[c].zoom;
        let r = self.pane(c);
        let seat = self.seat(c);
        let view = seat.1;
        self.seats.retain(|q| q.0 != seat.0);
        self.seats.push(seat);
        self.cv.push(view, [0.0; 4]);
        let Some(s) = self.tabs[c].scene.clone() else {
            if self.tabs[c].own && !self.tabs[c].quiet { self.page_ground(view, !self.tabs[c].url.starts_with(HOME)) } else { self.cv.rect(view, shade(Rgba(20, 20, 26, 255)), [0.0; 4]) }
            self.cv.pop();
            return;
        };
        if s.back.3 == 0 && self.tabs[c].own { self.page_ground(view, s.back.0 == 1) } else { self.cv.rect(view, s.back, [0.0; 4]) }
        let (dx, dy) = (seat.2, seat.3);
        self.cv.rolls = self.tabs[c].rolls.iter().map(|(n, r)| (*n, (r.at[0], r.at[1]))).collect();
        self.cv.span = Some((view.y, view.y + view.h));
        self.cv.draw(&s.list.items, &mut self.sh, &s.pics, z * k, dx, dy);
        // Seçili metin ve bulunan sözcükler
        let mut marks: Vec<(R, Rgba)> = vec![];
        let fixed = |i: &It, a: usize, b: usize, sh: &mut Shaper| if let It::Text { x, base, text, face, size, spacing, .. } = i {
            let pre: String = text.chars().take(a).collect();
            let mid: String = text.chars().skip(a).take(b.saturating_sub(a)).collect();
            Some(R::new(x + sh.width(*face, *size, *spacing, &pre), base - size * 0.95, sh.width(*face, *size, *spacing, &mid), size * 1.25))
        } else { None };
        if let Some([a, b]) = self.tabs[c].sel {
            let (a, b) = (a.min(b), a.max(b));
            for i in a.0..=b.0.min(s.list.items.len().saturating_sub(1)) {
                let r = fixed(&s.list.items[i], if i == a.0 { a.1 } else { 0 }, if i == b.0 { b.1 } else { 1 << 20 }, &mut self.sh);
                marks.extend(r.map(|r| (r, Rgba(80, 140, 255, 95))));
            }
        }
        if let Some((e, at)) = self.find.as_ref().filter(|_| c == self.cur) {
            for (n, (i, a, l)) in finds(&s, &e.text()).into_iter().enumerate() {
                let r = fixed(&s.list.items[i], a, a + l, &mut self.sh);
                marks.extend(r.map(|r| (r, if n == *at { Rgba(255, 120, 0, 150) } else { Rgba(255, 220, 0, 95) })));
            }
        }
        for (r, col) in marks {
            self.cv.rect(R::new(r.x * z * k + dx, r.y * z * k + dy, r.w * z * k, r.h * z * k), col, [0.0; 4]);
        }
        self.cv.span = Some((view.y, view.y + view.h));
        self.cv.draw(&s.list.fixed, &mut self.sh, &s.pics, z * k, view.x, view.y);
        // Kaydırma çubuğu
        if s.h * z > r.h + 1.0 && !self.ext.clean {
            let t = self.thumb(c);
            let hot = self.bar.is_some() && c == self.cur || r.has(self.mouse.0, self.mouse.1) && self.mouse.0 > r.x + r.w - 14.0;
            self.rect(R::new(r.x + r.w - if hot { 10.0 } else { 7.0 }, t.0, if hot { 7.0 } else { 4.0 }, t.1), Rgba(130, 130, 150, if hot { 220 } else { 150 }), 3.5);
        }
        self.cv.pop();
    }
    /// (y, boy)
    fn thumb(&self, i: usize) -> (f32, f32) {
        let (t, r) = (&self.tabs[i], self.pane(i));
        let Some(s) = &t.scene else { return (r.y, 0.0) };
        let vh = r.h;
        let all = (s.h * t.zoom).max(1.0);
        let l = (vh * vh / all).max(36.0);
        (r.y + (vh - l) * (t.y * t.zoom / (all - vh).max(1.0)).clamp(0.0, 1.0), l)
    }

    fn draw_bars(&mut self, w: f32) {
        self.ground(R::new(0.0, 0.0, w, tabs_h()), true, bg());
        let papered = self.cam.has();
        if papered { self.ground(R::new(0.0, tabs_h(), w, BAR), true, panel()); self.rect(R::new(0.0, tabs_h(), w, BAR), hush(panel()), 0.0) } else { self.rect(R::new(0.0, tabs_h(), w, BAR), panel(), 0.0) }
        self.rect(R::new(0.0, top_h() - 1.0, w, 1.0), line(), 0.0);
        let mut x = 6.0;
        let (mx, my) = self.mouse;
        for i in 0..=self.tabs.len() {
            if side() > 0.0 { break }
            x = self.fade_out(i, x, w);
            if i == self.tabs.len() { break }
            x = self.draw_head(i, x);
            let tw = self.tabs[i].w;
            if tw < 5.0 { x += tw; continue }
            let r = R::new(x, 6.0, (tw - 4.0).max(4.0), tabs_h() - 6.0);
            let on = i == self.cur;
            let near = !on && self.seen(i);
            let tint = self.tint(i);
            let over = r.has(mx, my) && self.menu.is_none();
            if papered {
                // Cam pencerede sekme, çubuğun içinde duran ayrı bir damladır
                let q = R::new(r.x, r.y - 1.0, r.w, r.h - 3.0);
                if on || over || near { self.rect(R::new(q.x, q.y, q.w, q.h), if on { field() } else { hush(panel()) }, 9.0) }
                if on { self.rim(R::new(q.x, q.y, q.w, q.h), 9.0) }
                if on || near { self.rect(R::new(q.x + q.w / 2.0 - 11.0, q.y + q.h - 3.0, 22.0, 2.0), if on { tint } else { dim() }, 1.0) }
            } else if on || over || near {
                self.rect(R::new(r.x, r.y, r.w, r.h + 10.0).and(&R::new(0.0, 0.0, w, tabs_h())), if on { panel() } else { shade(Rgba(20, 20, 27, 255)) }, 9.0);
                if on { self.rect(R::new(r.x, tabs_h() - 9.0, r.w, 9.0), panel(), 0.0); self.rect(R::new(r.x + 10.0, 6.0, (r.w - 20.0).max(0.0), 2.0), tint, 1.0) }
                if near { self.rect(R::new(r.x + 10.0, 6.0, (r.w - 20.0).max(0.0), 2.0), dim(), 1.0) }
            }
            self.hot.push((r, Act::Tab(i)));
            let cy = r.y + r.h / 2.0;
            let t = &self.tabs[i];
            let (title, pin) = (t.title.clone(), t.pin);
            self.draw_mark(i, r.x + 9.0, cy);
            let close = (tw > 90.0 || on) && !pin;
            let room = r.w - 34.0 - if close { 26.0 } else { 6.0 };
            if room > 12.0 && !pin { self.label(R::new(r.x + 33.0, r.y, room, r.h), &title, 13.0, 400, if on { ink() } else { dim() }, false); }
            if close && r.w > 40.0 {
                let q = R::new(r.x + r.w - 25.0, cy - 10.0, 20.0, 20.0);
                if q.has(mx, my) { self.rect(q, line(), 6.0) }
                if on || over { self.icon("kapat", q.x + 10.0, q.y + 10.0, 15.0, dim(), false) }
                self.hot.push((q, Act::Shut(i)));
            }
            x += tw;
        }
        self.draw_wing(w);
        if side() == 0.0 { self.button(R::new(x + 4.0, 9.0, 28.0, 26.0), "arti", Act::New, true) }

        self.draw_marks(w);
        let t = &self.tabs[self.cur];
        let (b, f, busy, url, own, risk, y) = (t.pos > 0, t.pos + 1 < t.hist.len(), t.load < 1.0, t.url.clone(), t.own, t.scene.as_ref().is_some_and(|s| s.risky), tabs_h() + 7.0);
        self.button(R::new(8.0, y, 32.0, 32.0), "geri", Act::Back, b);
        self.button(R::new(42.0, y, 32.0, 32.0), "ileri", Act::Fwd, f);
        self.button(R::new(76.0, y, 32.0, 32.0), if busy { "dur" } else { "yenile" }, if busy { Act::Halt } else { Act::Reload }, true);
        self.button(R::new(110.0, y, 32.0, 32.0), "ev", Act::Home, true);
        let web = url.starts_with("http"); let ext = self.addon_name(&url);
        let web = web && ext.is_none();
        self.button(R::new(w - 40.0, y, 32.0, 32.0), "menu", Act::Menu, true);
        self.draw_down_button(R::new(w - 74.0, y, 32.0, 32.0));
        self.draw_ext(w);
        self.draw_sites(w);
        // Yan yana düğmesi: yazısı ve zemini kolay bulunsun diye var
        let (q, two) = (split_at(w), self.mate().is_some());
        if named(w) > 0.0 {
            let over = q.has(mx, my) && self.menu.is_none();
            self.rect(q, if two { dusk(0.3) } else if over { line() } else { field() }, 9.0);
            self.rim(q, 9.0);
            self.icon("yan", q.x + 18.0, q.y + 16.0, 20.0, ink(), false);
            self.label(R::new(q.x + 34.0, q.y, q.w - 38.0, q.h), if two { "Tek sayfa" } else { "Yan yana" }, 12.5, 600, ink(), false);
            self.hot.push((q, Act::Split));
        } else {
            self.button(q, "yan", Act::Split, true);
            if two { self.rect(R::new(q.x + 8.0, y + 30.0, 16.0, 2.0), red(), 1.0) }
        }
        // Güncelleme bekliyor
        if self.news.is_some() { self.rect(R::new(w - 16.0, y + 3.0, 7.0, 7.0), red(), 3.5) }
        // Sayfayı hangi motorun gösterdiği; basınca değişir
        let eng = self.tabs[self.cur].eng;
        let side = if web && w > 620.0 { PILL } else { 0.0 };
        if side > 0.0 {
            let q = self.pill_at(w);
            let over = q.has(mx, my) && self.menu.is_none();
            self.rect(q, if over { line() } else { field() }, 14.0);
            self.rim(q, 14.0);
            self.rect(R::new(q.x + 12.0, q.y + 10.5, 7.0, 7.0), if eng { Rgba(90, 150, 255, 255) } else { red() }, 3.5);
            self.label(R::new(q.x + 25.0, q.y, q.w - 32.0, q.h), if eng { web::NAME } else { surum::own() }, 12.5, 600, if over { ink() } else { shade(Rgba(200, 200, 214, 255)) }, false);
            self.hot.push((q, Act::Engine));
        }
        self.draw_ydkos(w, side);
        let bar = R::new(150.0, y - 1.0, (w - 150.0 - self.right(w) - Self::ydkos(w) - side).max(80.0), 34.0);
        let edit = self.addr.clone();
        let quiet = self.tabs[self.cur].quiet;
        let keys = edit.is_none() && !self.logins().is_empty();
        // Yıldız ve anahtar için ayrılan yer
        let tools = web && bar.w > 420.0;
        let hearts = bar.w > 230.0;
        let tail = if hearts { 110.0 } else { 80.0 } + if keys { 30.0 } else { 0.0 } + if tools { 30.0 } else { 0.0 };
        if edit.is_some() || quiet { let c = self.tint(self.cur); self.rect(R::new(bar.x - 1.5, bar.y - 1.5, bar.w + 3.0, bar.h + 3.0), if edit.is_some() { c } else { Rgba(c.0, c.1, c.2, 120) }, 12.0) }
        self.rect(bar, if edit.is_some() { shade(Rgba(20, 20, 28, 255)) } else { field() }, 10.5);
        if edit.is_none() { self.rim(bar, 10.5) }
        self.hot.push((bar, Act::Addr));
        let tls = url.starts_with("https://");
        let mut x = bar.x + 32.0;
        if web && !own { self.icon(if tls && !risk { "kilit" } else { "uyari" }, bar.x + 18.0, bar.y + 17.0, 17.0, if tls { shade(Rgba(60, 200, 130, 255)) } else { shade(Rgba(255, 170, 60, 255)) }, false) } else { self.stamp_logo(bar.x + 9.0, bar.y + 8.0, 18.0) }
        let inner = R::new(x, bar.y, bar.w - 32.0 - 44.0, bar.h);
        if let Some(e) = edit {
            self.field(&e, inner, if e.tabs { "Açık sekmelerde ara" } else { surum::hint() });
        } else if web && !own || web {
            if !tls || risk { x += 6.0 + self.label(R::new(x, bar.y, 200.0, bar.h), if risk { "Parola yazma, bağlantı şifresiz" } else { "Şifresiz" }, 13.0, 600, shade(Rgba(255, 170, 60, 255)), false) }
            // Alan adı parlak, adresin kalanı soluk: sahte adresler kolay görülür
            let u = Url::parse(&url).ok();
            let host = u.as_ref().and_then(|u| u.host_str()).unwrap_or("").to_string();
            let rest = url.split_once(&host).map_or("", |x| x.1).to_string();
            let hw = self.label(R::new(x, bar.y, bar.x + bar.w - tail - x, bar.h), &host, 14.0, 400, ink(), false);
            self.label(R::new(x + hw, bar.y, (bar.x + bar.w - tail - x - hw).max(0.0), bar.h), if rest == "/" { "" } else { &rest }, 14.0, 400, dim(), false);
        } else if let Some(p) = Url::parse(&url).ok().filter(|u| u.scheme() == "file").and_then(|u| u.to_file_path().ok()) {
            x += 6.0 + self.label(R::new(x, bar.y, 200.0, bar.h), "Dosya", 13.0, 600, dim(), false);
            self.label(R::new(x, bar.y, (bar.x + bar.w - tail - x).max(0.0), bar.h), &p.to_string_lossy(), 14.0, 400, ink(), false);
        } else {
            match &ext { Some(n) => self.label(inner, &format!("{n} (eklenti)"), 14.0, 400, ink(), false), None => self.label(inner, surum::hint(), 14.0, 400, dim(), false) };
        }
        if web {
            let m = self.s.marked(&url);
            let q = R::new(bar.x + bar.w - 36.0, bar.y + 3.0, 28.0, 28.0);
            if q.has(mx, my) { self.rect(q, line(), 7.0) }
            self.icon("yildiz", q.x + 14.0, q.y + 14.0, 18.0, if m { red() } else { dim() }, m);
            self.hot.push((q, Act::Star));
            let q = if hearts {
                let q = R::new(q.x - 30.0, q.y, 28.0, 28.0);
                if q.has(mx, my) { self.rect(q, line(), 7.0) }
                let love = self.s.loved(&url);
                self.icon("kalp", q.x + 14.0, q.y + 14.0, 18.0, if love { red() } else { dim() }, love);
                self.hot.push((q, Act::Heart));
                q
            } else { q };
            let q = R::new(q.x - 30.0, q.y, 28.0, 28.0);
            if q.has(mx, my) { self.rect(q, line(), 7.0) }
            let on = self.site_pinned(&url);
            self.icon("igne", q.x + 14.0, q.y + 14.0, 18.0, if on { red() } else { dim() }, on);
            self.hot.push((q, Act::Pin));
            let q = if tools {
                let q = R::new(q.x - 30.0, q.y, 28.0, 28.0);
                if q.has(mx, my) { self.rect(q, line(), 7.0) }
                self.icon("araclar", q.x + 14.0, q.y + 14.0, 18.0, dim(), false);
                self.hot.push((q, Act::Tools));
                q
            } else { q };
            if keys {
                let q = R::new(q.x - 30.0, q.y, 28.0, 28.0);
                if q.has(mx, my) { self.rect(q, line(), 7.0) }
                self.icon("anahtar", q.x + 14.0, q.y + 14.0, 18.0, ink(), false);
                self.hot.push((q, Act::Fill));
            }
        }
        let p = self.tabs[self.cur].shown;
        if p < 0.995 { self.rect(R::new(0.0, top_h() - 2.5, w * p, 2.5), red(), 0.0) }
    }
    /// `i` sırasındaki kapanan sekmeleri çizer; sonraki sekmenin yerini döndürür
    fn fade_out(&mut self, i: usize, mut x: f32, w: f32) -> f32 {
        for g in std::mem::take(&mut self.ghosts) {
            if g.at == i {
                let f = (g.w / g.full).clamp(0.0, 1.0);
                let a = |c: Rgba, k: f32| Rgba(c.0, c.1, c.2, (c.3 as f32 * k) as u8);
                // Daralırken hafifçe aşağı iner ve solar
                let r = R::new(x, 6.0 + (1.0 - f) * 12.0, (g.w - 4.0).max(0.0), tabs_h() - 6.0);
                if r.w > 2.0 {
                    self.rect(R::new(r.x, r.y, r.w, r.h + 10.0).and(&R::new(0.0, 0.0, w, tabs_h())), a(if g.on { panel() } else { shade(Rgba(20, 20, 27, 255)) }, f), 9.0);
                    if g.on { self.rect(R::new(r.x + 8.0, r.y, (r.w - 16.0).max(0.0), 2.0), a(red(), f), 1.0) }
                    if g.icon.len() >= 32 * 32 && r.w > 30.0 {
                        let d = (16.0 * self.k).round() as u32;
                        let src = if g.icon.len() == 64 * 64 { 64 } else { page::ICON };
                        let mut s = shrink(&g.icon, src, d);
                        s.iter_mut().for_each(|p| p[3] = (p[3] as f32 * f) as u8);
                        self.stamp(&s, d, (r.x + 9.0) * self.k, (r.y + r.h / 2.0 - 8.0) * self.k);
                    }
                    if r.w > 60.0 { self.label(R::new(r.x + 33.0, r.y, r.w - 40.0, r.h), &g.title, 13.0, 400, a(dim(), f * f), false); }
                }
                x += g.w;
            }
            self.ghosts.push(g);
        }
        x
    }
    fn stamp_logo(&mut self, x: f32, y: f32, size: f32) {
        let d = (size * self.k).round() as u32;
        let s = shrink(&self.logo, 64, d);
        self.stamp(&s, d, x * self.k, y * self.k);
    }
    fn field(&mut self, e: &Edit, r: R, hint: &'static str) {
        let k = self.k;
        let f = self.sh.pick(&"system-ui".into(), 400, false);
        let at = |s: &mut Self, n: usize| { let t: String = e.t[..n.min(e.t.len())].iter().collect(); s.sh.width(f, 14.0, 0.0, &t) };
        let cx = at(self, e.at);
        let off = (cx - r.w + 4.0).max(0.0);
        // İmleç yeni yerine kayarak gider; harf ise ilk karede yerindedir, yazı gecikmez
        let to = cx - off;
        let ease = |t: Instant, len: f32| 1.0 - (1.0 - (t.elapsed().as_secs_f32() / len).min(1.0)).powi(3);
        let g = match self.glide.filter(|g| g.0 == hint) {
            Some(g) if (g.2 - to).abs() < 0.1 => g,
            Some(g) => (hint, g.1 + (g.2 - g.1) * ease(g.3, GLIDE), to, Instant::now()),
            None => (hint, to, to, Instant::now()),
        };
        self.glide = Some(g);
        let caret = g.1 + (to - g.1) * ease(g.3, GLIDE);
        let fresh = e.fresh.iter().any(|f| ease(f.2, FADE) < 1.0);
        let area = R::new(r.x * k, r.y * k, r.w * k, r.h * k);
        if fresh || caret != to { self.typing = Some(area) }
        self.cv.push(area, [0.0; 4]);
        let (a, b) = e.span();
        if a != b {
            let (x0, x1) = (at(self, a), at(self, b));
            self.rect(R::new(r.x + x0 - off, r.y + 7.0, x1 - x0, r.h - 14.0), { let c = red(); Rgba(c.0, c.1, c.2, 110) }, 2.0);
        }
        if e.t.is_empty() { self.label(r, hint, 14.0, 400, dim(), false); } else if fresh {
            // Yeni harfler aşağıdan hafifçe yükselerek belirir
            let fc = self.sh.face(f).clone();
            let base = r.y + r.h / 2.0 + (fc.asc - fc.desc) * 14.0 / 2.0;
            let mut x = (r.x - off) * k;
            let mut last = None;
            for (i, c) in e.t.iter().enumerate() {
                let g = self.sh.glyph(f, *c);
                x += self.sh.near(last.replace(g), g) * 14.0 * k;
                let p = e.fresh.iter().find(|f| f.0 <= i && i < f.1).map_or(1.0, |f| ease(f.2, FADE));
                self.cv.text(&mut self.sh, x, (base + 5.0 * (1.0 - p)) * k, c.encode_utf8(&mut [0; 4]), f, 14.0 * k, 0.0, Rgba(ink().0, ink().1, ink().2, (255.0 * (0.35 + 0.65 * p)) as u8));
                x += g.adv * 14.0 * k;
            }
        } else {
            let t = e.text();
            self.label(R::new(r.x - off, r.y, 1e6, r.h), &t, 14.0, 400, ink(), false);
        }
        self.rect(R::new(r.x + caret, r.y + 8.0, 1.3, r.h - 16.0), ink(), 0.0);
        self.cv.pop();
    }

    /// "Bu sayfa öteki motorla açılsın mı" sorusu görünür mü
    fn offers(&self) -> bool {
        let t = &self.tabs[self.cur];
        t.offer.is_some() && t.load >= 1.0 && t.web.is_none()
    }
    fn draw_over(&mut self, w: f32, h: f32) {
        let (mx, my) = self.mouse;
        // Üzerinde durulan bağlantının gerçek adresi
        let eng = self.webby();
        if let Some(i) = self.pane_at(mx, my).filter(|_| self.menu.is_none() && self.bar.is_none()) {
            let r = self.pane(i);
            if let Some(u) = self.hit(i, mx, my).and_then(|n| self.tabs[i].scene.as_ref()?.links.get(&n).cloned()).filter(|u| !u.is_empty() && u != page::FIELD && !u.starts_with("kizil:")) {
                let u = crate::dosya::shown(&u);
                let f = self.sh.pick(&"system-ui".into(), 400, false);
                let tw = self.sh.width(f, 12.5, 0.0, &u).min(r.w * 0.7) + 20.0;
                self.rect(R::new(r.x, h - 25.0, tw, 25.0), shade(Rgba(26, 26, 36, 245)), 0.0);
                self.label(R::new(r.x + 10.0, h - 25.0, tw - 18.0, 25.0), &u, 12.5, 400, shade(Rgba(200, 200, 214, 255)), false);
            }
        }
        let mut y = h;
        if let Some(a) = self.asks.first() {
            let bad = risky(&a.name);
            let host = a.req.url.host_str().unwrap_or("").to_string();
            let (t, p) = (format!("{} indirilsin mi?{}", a.name, if a.size > 0 { format!("  ({})", mb(a.size)) } else { String::new() }), if bad { format!("Bu dosya program çalıştırabilir. {host} adresine güvenmiyorsan indirme.") } else { format!("Kaynak: {host}") });
            y = if eng { top_h() } else { y - 62.0 };
            self.panel(R::new(0.0, y, w, 62.0), if bad { shade(Rgba(58, 24, 26, 255)) } else { panel() });
            self.label(R::new(18.0, y + 9.0, w - 260.0, 24.0), &t, 14.5, 600, ink(), false);
            self.label(R::new(18.0, y + 32.0, w - 260.0, 20.0), &p, 13.0, 400, if bad { shade(Rgba(255, 170, 150, 255)) } else { dim() }, false);
            self.pill(R::new(w - 214.0, y + 14.0, 92.0, 34.0), "İndir", red(), Act::Yes);
            self.pill(R::new(w - 112.0, y + 14.0, 94.0, 34.0), "Vazgeç", line(), Act::No);
        } else {
            if let Some(m) = self.tabs[self.cur].offer.clone().filter(|_| self.offers()) {
                y -= 54.0;
                let r = self.pane(self.cur);
                let w = r.x + r.w;
                self.panel(R::new(r.x, y, r.w, 54.0), panel());
                self.label(R::new(r.x + 18.0, y, (r.w - 330.0).max(0.0), 54.0), &format!("{m}. {} bu sayfaya yetmeyebilir.", surum::own()), 14.0, 400, ink(), false);
                self.pill(R::new(w - 288.0, y + 10.0, 168.0, 34.0), &format!("{} ile aç", web::NAME), red(), Act::Hint(true));
                self.pill(R::new(w - 112.0, y + 10.0, 94.0, 34.0), "Kapat", line(), Act::Hint(false));
            }
        }
        if let Some(d) = self.downs.iter().rev().find(|d| d.end.is_none()).filter(|_| !eng) {
            let f = if d.size > 0 { d.got as f32 / d.size as f32 } else { 0.3 };
            let t = format!("{}  {}", d.name, mb(d.got));
            self.rect(R::new(w - 300.0, y - 52.0, 286.0, 40.0), shade(Rgba(32, 32, 43, 250)), 10.0);
            let tw = self.label(R::new(w - 286.0, y - 50.0, 190.0, 26.0), &t, 13.0, 400, ink(), false);
            let x = w - 286.0 + tw + 14.0;
            self.lane(u64::MAX, R::new(x.max(w - 128.0), y - 41.0, w - 28.0 - x.max(w - 128.0), 8.0));
            self.rect(R::new(w - 286.0, y - 22.0, 258.0 * f.min(1.0), 3.0), red(), 1.5);
        }
        if let Some((e, at)) = self.find.clone() {
            let n = self.tabs[self.cur].scene.as_ref().map_or(0, |s| finds(s, &e.text()).len());
            let r = find_at(w);
            self.sheet(2, r, 11.0, panel());
            self.field(&e, R::new(r.x + 14.0, r.y + 5.0, 196.0, 34.0), "Sayfada bul");
            self.label(R::new(r.x + 214.0, r.y, 62.0, r.h), &if n > 0 { format!("{}/{n}", at + 1) } else if e.t.is_empty() || eng { String::new() } else { "yok".into() }, 13.0, 400, dim(), true);
            for (i, (ic, a)) in [("yukari", Act::FindUp), ("asagi", Act::FindDown), ("kapat", Act::FindShut)].into_iter().enumerate() {
                self.button(R::new(r.x + 278.0 + 33.0 * i as f32, r.y + 7.0, 30.0, 30.0), ic, a, true);
            }
        }
        if self.addr.is_some() && !self.sugg.is_empty() {
            let r = self.sugg_at(w);
            self.sheet(1, r, 11.0, panel());
            for (i, (u, n)) in self.sugg.clone().into_iter().enumerate() {
                let q = R::new(r.x + 6.0, r.y + 6.0 + 36.0 * i as f32, r.w - 12.0, 36.0);
                if i == self.pick || q.has(mx, my) { self.rect(q, field(), 8.0) }
                let a = self.label(R::new(q.x + 12.0, q.y, q.w * 0.5, q.h), &n, 14.0, 400, ink(), false);
                self.label(R::new(q.x + 24.0 + a, q.y, (q.w - a - 40.0).max(0.0), q.h), &self.where_to(&u), 12.5, 400, dim(), false);
                self.hot.push((q, Act::Suggest(i)));
            }
        }
        self.draw_menu(w, h);
        // Açılış animasyonu bitince söylenir
        if let Some(m) = self.s.moved.take_if(|_| self.intro.is_none()) {
            self.say = Some((m.into(), Instant::now()));
            self.live = true;
        }
        if let Some((t, at)) = self.say.clone() {
            let a = at.elapsed().as_secs_f32();
            if a > 3.4 { self.say = None } else {
                let o = ((a * 7.0).min(1.0) * ((3.4 - a) * 4.0).min(1.0)).clamp(0.0, 1.0);
                let f = self.sh.pick(&"system-ui".into(), 400, false);
                let tw = self.sh.width(f, 14.0, 0.0, &t).min(w - 80.0) + 36.0;
                let v = |c: Rgba| Rgba(c.0, c.1, c.2, (c.3 as f32 * o) as u8);
                if eng {
                    // Sayfanın üstüne çizilemediği için ileti araç çubuğunda gösterilir
                    let r = R::new(150.0, tabs_h() + 6.0, (w - 150.0 - self.right(w) - Self::ydkos(w) - if w > 620.0 { PILL } else { 0.0 }).max(80.0), 34.0);
                    // Cam temalarda alttaki adres görünmesin
                    self.rect(r, v(panel()), 10.5);
                    self.rect(r, v(dusk(0.15)), 10.5);
                    self.label(R::new(r.x + 16.0, r.y, r.w - 32.0, r.h), &t, 14.0, 400, v(ink()), false);
                    if o < 1.0 { self.live = true }
                    return;
                }
                self.rect(R::new((w - tw) / 2.0, h - 74.0 - 8.0 * o, tw, 40.0), v(shade(Rgba(38, 38, 52, 250))), 20.0);
                self.label(R::new((w - tw) / 2.0 + 18.0, h - 74.0 - 8.0 * o, tw - 34.0, 40.0), &t, 14.0, 400, v(ink()), false);
                if o < 1.0 { self.live = true }
            }
        }
    }
    fn panel(&mut self, r: R, c: Rgba) {
        self.rect(R::new(r.x, r.y - 1.0, r.w, 1.0), line(), 0.0);
        self.rect(r, c, 0.0);
    }
    fn pill(&mut self, r: R, t: &str, c: Rgba, a: Act) {
        self.rect(r, c, 9.0);
        self.label(r, t, 14.0, 600, if c == red() { on_red() } else { ink() }, true);
        self.hot.push((r, a));
    }

    // ---- fare ----

    /// Ekran noktası → sayfa noktası
    fn spot(&self, i: usize, x: f32, y: f32, fixed: bool) -> (f32, f32) {
        let (t, r) = (&self.tabs[i], self.pane(i));
        let (px, py) = ((x - r.x) / t.zoom, (y - r.y) / t.zoom);
        if fixed { (px, py) } else { (px + t.x, py + t.y) }
    }
    fn hit(&self, i: usize, x: f32, y: f32) -> Option<Id> {
        if !self.pane(i).has(x, y) { return None }
        let s = self.tabs[i].scene.as_ref()?;
        let (a, b) = (self.spot(i, x, y, true), self.spot(i, x, y, false));
        let (t, vh) = (&self.tabs[i], self.pane(i).h / self.tabs[i].zoom);
        s.list.hit(a, b, t.y, vh).filter(|n| !s.list.veils.contains(n))
    }
    /// Noktanın altında, verilen yönde kayabilen en içteki alan (`d`: yatay, dikey; `still`: ucuna gelmişse de olur)
    fn roll_at(&self, i: usize, x: f32, y: f32, d: (f32, f32), still: Option<Id>) -> Option<Id> {
        if !self.pane(i).has(x, y) { return None }
        let t = &self.tabs[i];
        let s = t.scene.as_ref()?;
        let p = [self.spot(i, x, y, false), self.spot(i, x, y, true)];
        s.list.areas.iter().rev().filter(|a| { let q = p[a.fixed as usize]; a.vis.has(q.0, q.1) }).find(|a| {
            let Some(r) = t.rolls.get(&a.node) else { return false };
            let can = |on: bool, i: usize, d: f32, max: f32| on && max > 0.0 && (d < 0.0 && r.to[i] < max - 0.5 || d > 0.0 && r.to[i] > 0.5 || d != 0.0 && still == Some(a.node));
            can(a.user.0, 0, d.0, a.max.0) || can(a.user.1, 1, d.1, a.max.1)
        }).map(|a| a.node)
    }
    fn roll_by(&mut self, i: usize, n: Id, dx: f32, dy: f32) {
        let t = &mut self.tabs[i];
        let Some(a) = t.scene.as_ref().and_then(|s| s.list.areas.iter().find(|a| a.node == n)).cloned() else { return };
        if let Some(r) = t.rolls.get_mut(&n) { r.to = [(r.to[0] - if a.user.0 { dx } else { 0.0 }).clamp(0.0, a.max.0), (r.to[1] - if a.user.1 { dy } else { 0.0 }).clamp(0.0, a.max.1)] }
    }
    /// Alanın kaydırma çubuğuna basıldıysa (alan, yatay mı, çubuğun içindeki yer)
    fn roll_grip(&self, x: f32, y: f32) -> Option<(Id, bool, f32)> {
        let t = &self.tabs[self.cur];
        let s = t.scene.as_ref()?;
        s.list.areas.iter().rev().filter(|a| !a.bare).find_map(|a| {
            let (px, py) = self.spot(self.cur, x, y, a.fixed);
            if !a.vis.has(px, py) { return None }
            let r = t.rolls.get(&a.node)?;
            let [v, h] = paint::thumbs(a, (r.at[0], r.at[1]));
            v.filter(|_| px > a.r.x + a.r.w - 11.0).map(|q| (a.node, false, if py >= q.y && py < q.y + q.h { py - q.y } else { q.h / 2.0 }))
                .or(h.filter(|_| py > a.r.y + a.r.h - 11.0).map(|q| (a.node, true, if px >= q.x && px < q.x + q.w { px - q.x } else { q.w / 2.0 })))
        })
    }
    fn drag_roll(&mut self) {
        let Some((n, side, g)) = self.grip else { return };
        let Some(a) = self.tabs[self.cur].scene.as_ref().and_then(|s| s.list.areas.iter().find(|a| a.node == n)).cloned() else { return };
        let (px, py) = self.spot(self.cur, self.mouse.0, self.mouse.1, a.fixed);
        let [v, h] = paint::thumbs(&a, (0.0, 0.0));
        let Some(r) = self.tab().rolls.get_mut(&n) else { return };
        let go = |p: f32, room: f32, max: f32| (p / room.max(1.0)).clamp(0.0, 1.0) * max;
        if let (true, Some(q)) = (side, h) { r.to[0] = go(px - g - a.r.x, a.r.w - q.w, a.max.0) }
        if let (false, Some(q)) = (side, v) { r.to[1] = go(py - g - a.r.y, a.r.h - q.h, a.max.1) }
        r.at = r.to;
    }
    /// En yakın metin konumu (öğe, harf)
    fn caret(&mut self, x: f32, y: f32) -> Option<(usize, usize)> {
        let (px, py) = self.spot(self.cur, x, y, false);
        let s = self.tabs[self.cur].scene.clone()?;
        let mut best: Option<(f32, usize)> = None;
        for (i, it) in s.list.items.iter().enumerate() {
            if let It::Text { x, base, w, size, .. } = it {
                let dy = if py < base - size { base - size - py } else if py > base + size * 0.4 { py - base - size * 0.4 } else { 0.0 };
                let dx = if px < *x { x - px } else if px > x + w { px - x - w } else { 0.0 };
                let d = dy * 20.0 + dx;
                if best.is_none_or(|b| d < b.0) { best = Some((d, i)) }
            }
        }
        let i = best?.1;
        let It::Text { x, text, face, size, spacing, .. } = &s.list.items[i] else { return None };
        let (mut cx, mut n, mut last) = (*x, 0, None);
        for c in text.chars() {
            let g = self.sh.glyph(*face, c);
            let a = (g.adv + self.sh.near(last.replace(g), g)) * size + spacing;
            if cx + a / 2.0 > px { break }
            cx += a;
            n += 1;
        }
        Some((i, n))
    }
    fn selected(&self) -> String {
        let t = &self.tabs[self.cur];
        let (Some([a, b]), Some(s)) = (t.sel, &t.scene) else { return String::new() };
        let (a, b) = (a.min(b), a.max(b));
        let (mut o, mut last): (String, Option<(f32, f32, f32)>) = (String::new(), None);
        for i in a.0..=b.0.min(s.list.items.len().saturating_sub(1)) {
            let It::Text { x, base, w, text, size, .. } = &s.list.items[i] else { continue };
            let (p, q) = (if i == a.0 { a.1 } else { 0 }, if i == b.0 { b.1 } else { usize::MAX });
            if let Some((lb, left, lx)) = last {
                if (base - lb).abs() > size * 0.8 { o.push('\n') } else if (x - lx > size * 0.15 || left - (x + w) > size * 0.15) && !o.ends_with(' ') { o.push(' ') }
            }
            o.push_str(&crate::yon::plain(&text.chars().skip(p).take(q.saturating_sub(p)).collect::<String>()));
            last = Some((*base, *x, x + w));
        }
        o
    }
    fn copy(&mut self, t: String) {
        if !t.is_empty() {
            if let Some(c) = &mut self.clip { let _ = c.set_text(t); }
        }
    }
    fn paste(&mut self) -> String {
        self.clip.as_mut().and_then(|c| c.get_text().ok()).unwrap_or_default()
    }

    // ---- ham girdi ----

    /// Sayfa farenin, parmağın ve klavyenin ham hareketlerini istiyor mu
    fn raw(&self, i: usize) -> bool {
        let t = &self.tabs[i];
        t.web.is_none() && t.scene.as_ref().is_some_and(|s| s.raw)
    }
    fn mods(&self) -> u8 {
        let m = self.mods;
        m.control_key() as u8 | (m.shift_key() as u8) << 1 | (m.alt_key() as u8) << 2 | (m.super_key() as u8) << 3
    }
    /// Farenin ya da parmağın hareketini sayfaya iletir; yer `self.mouse`tur
    fn tell_mouse(&self, i: usize, kind: page::Act, button: u8, by: (f32, f32), finger: u32) {
        let (x, y) = self.spot(i, self.mouse.0, self.mouse.1, false);
        let held = if finger > 0 { !matches!(kind, page::Act::Up | page::Act::Leave) as u8 } else { self.held.map_or(0, |h| h.1) };
        self.send(i, Cmd::Mouse(page::Mouse { kind, x, y, button, held, mods: self.mods(), by, finger }));
    }
    fn tell_key(&self, i: usize, e: &KeyEvent, edit: Option<Key>, text: Option<&str>) {
        let (name, code, num, side) = names(e);
        self.send(i, Cmd::Press(Press { down: e.state == ElementState::Pressed, name, code, num, mods: self.mods(), again: e.repeat, side, edit, text: text.map(String::from) }));
    }
    /// Fare ham girdili sayfanın üstünden ayrıldı
    fn leave(&mut self) {
        if let Some(i) = self.inside.take().and_then(|q| self.index(q.0)) { self.tell_mouse(i, page::Act::Leave, 0, (0.0, 0.0), 0) }
    }
    /// Farenin sayfada alacağı biçim
    fn pointer(&self, i: usize) -> CursorIcon {
        let (x, y) = self.mouse;
        if let Some(c) = self.tabs[i].cursor.filter(|_| self.raw(i)) { return c }
        if self.hit(i, x, y).is_some() && !self.raw(i) { return CursorIcon::Pointer }
        if self.over_text(i, x, y) { CursorIcon::Text } else { CursorIcon::Default }
    }
    fn over_text(&self, i: usize, x: f32, y: f32) -> bool {
        let q = self.spot(i, x, y, false);
        self.tabs[i].scene.as_ref().is_some_and(|s| s.list.items.iter().any(|i| matches!(i, It::Text { x, base, w, size, .. } if q.0 >= *x && q.0 <= x + w && q.1 > base - size && q.1 < base + size * 0.3)))
    }
    /// Sayfa ya da farenin altındaki alan tekerlekle kayar
    fn turn(&mut self, i: usize, (dx, dy): (f32, f32)) {
        let z = self.tabs[i].zoom;
        let d = (dx / z, dy / z);
        // Art arda gelen çevirmeler, alanın ucuna gelinse de aynı yerde kalır
        let (mx, my) = self.mouse;
        let n = match self.wheel {
            Some((t, tab, held)) if tab == self.tabs[i].id && t.elapsed() < Duration::from_millis(250) => if held.is_some() { self.roll_at(i, mx, my, d, held) } else { None },
            _ => self.roll_at(i, mx, my, d, None),
        };
        self.wheel = Some((Instant::now(), self.tabs[i].id, n));
        if let Some(n) = n { self.roll_by(i, n, d.0, d.1); return self.paint() }
        let t = &mut self.tabs[i];
        t.to = (t.to - d.1).max(0.0);
        t.x -= d.0;
        if self.webby() { self.paint() } else { self.redraw() }
    }
    /// Sayfayı klavyeyle kaydırır
    fn step(&mut self, c: usize, name: &str, shift: bool) {
        let h = self.pane(c).h;
        // Sayfanın kendisi kaymıyorsa tuşlar en büyük kayan alanı kaydırır
        let area = self.tabs[c].scene.as_ref().filter(|s| s.h <= h / self.tabs[c].zoom + 1.0).and_then(|s| s.list.areas.iter().filter(|a| a.user.1 && a.max.1 > 0.0).max_by(|a, b| (a.vis.w * a.vis.h).total_cmp(&(b.vis.w * b.vis.h))).cloned());
        let page = area.as_ref().map_or(h / self.tabs[c].zoom, |a| a.r.h) * 0.9;
        let d = match name { "ArrowDown" => 70.0, "ArrowUp" => -70.0, "PageDown" => page, "PageUp" => -page, " " | "Space" => if shift { -page } else { page }, "Home" => -1e7, "End" => 1e7, _ => 0.0 };
        if let Some(a) = area.filter(|_| d != 0.0) { self.roll_by(c, a.node, 0.0, -d); return self.paint() }
        let t = &mut self.tabs[c];
        match name { "ArrowLeft" => t.x -= 60.0, "ArrowRight" => t.x += 60.0, _ => t.to = (t.to + d).max(0.0) }
        if d != 0.0 || name.starts_with("Arrow") { if self.webby() { self.paint() } else { self.redraw() } }
    }
    /// Sayfadaki sağ tık menüsü
    fn context(&mut self, c: usize, x: f32, y: f32) {
        let link = self.hit(c, x, y).and_then(|n| self.tabs[c].scene.as_ref()?.links.get(&n).cloned()).filter(|u| u.starts_with("http"));
        let mut items = vec![];
        let more = self.addon_items(c, link.as_deref());
        if let Some(u) = link { items.push(("Bağlantıyı yeni sekmede aç".into(), Do::Open(u.clone(), true))); items.push(("Bağlantı adresini kopyala".into(), Do::Copy(ozellik::tidy_link(&u)))) }
        let field = self.in_field(c, x, y);
        if field {
            self.sweep(c, x, y, page::Sweep::Right);
            for (t, k) in [("Kes", "x"), ("Kopyala", "c"), ("Yapıştır", "v"), ("Tümünü seç", "a"), ("Geri al", "z")] { items.push((t.into(), Do::Field(k))) }
            items.push((String::new(), Do::None));
        }
        if self.tabs[c].sel.is_some() && !field {
            items.push(("Kopyala".into(), Do::CopySel));
            let q = self.selected();
            if q.chars().count() < 200 { let e = self.s.search(); items.push(("Seçileni ara".into(), Do::Open(go_to(&format!("{q} "), &e), true))) }
        }
        items.extend([("Geri".into(), Do::Act(Act::Back)), ("Yenile".into(), Do::Act(Act::Reload)), ("Sayfada bul".into(), Do::Find), ("Sayfa araçları".into(), Do::Act(Act::Tools)), (format!("{} ile aç", web::NAME), Do::Act(Act::Engine))]);
        items.extend(more);
        self.menu = Some(Menu::new((x, y), 230.0, Look::Plain, items));
        self.paint();
    }

    fn down(&mut self, b: MouseButton) {
        let (x, y) = self.mouse;
        // Grup adı yazılırken başka yere basılınca ad yerine konur
        self.named();
        // Araç çubuğuna tıklanınca klavye sayfadan pencereye geçer
        let eng = self.tabs[self.cur].web.is_some();
        if eng { self.keys() }
        // "Yerini göster" açıkken yalnızca gösterilen yer çalışır, başka yere tıklamak kapatır
        if let Some((t, _)) = self.lamp.take() {
            let w = self.size().0;
            if !t.place.and_then(|p| self.lamp_at(p, w)).is_some_and(|l| !l.1 && l.0.has(x, y)) { self.menu = None; return self.paint() }
        }
        let hot = self.hot.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1.clone());
        if self.menu.is_some() {
            match hot { Some(a @ (Act::Pick(_) | Act::Side(_) | Act::Drop(_))) if b == MouseButton::Left => self.act(a), _ => self.menu = None }
            return self.paint();
        }
        if let Some(a) = hot {
            match (b, a) {
                (MouseButton::Left, Act::Addr) => {
                    let u = self.tabs[self.cur].url.clone();
                    let was = self.addr.is_some();
                    let mut e = self.addr.take().unwrap_or_else(|| Edit::new(if u.starts_with("kizil:") { "" } else { &u }));
                    if was {
                        // Tıklanan harfe git
                        let f = self.sh.pick(&"system-ui".into(), 400, false);
                        let (mut cx, mut n) = (182.0, 0);
                        let mut last = None;
                        for c in &e.t { let g = self.sh.glyph(f, *c); let a = (g.adv + self.sh.near(last.replace(g), g)) * 14.0; if cx + a / 2.0 > x { break } cx += a; n += 1 }
                        e.go(n, false);
                    }
                    self.addr = Some(e);
                    self.find = None;
                    self.suggest();
                }
                (MouseButton::Left, a) => { if let Act::Tab(i) = a { self.grab_tab(i) } self.act(a) }
                (MouseButton::Right, Act::Group(g)) => self.group_menu(g, (x, y)),
                (MouseButton::Middle, Act::Tab(i) | Act::Shut(i)) => self.close(i),
                (MouseButton::Middle, Act::Site(i)) => if let Some((u, _)) = self.s.list("pins").get(i).cloned() { self.open_site(&u, true) },
                (MouseButton::Middle, Act::Mark(i)) => if let Some((u, ..)) = self.s.marks().get(i).cloned() { self.open_site(&u, true) },
                (MouseButton::Right, Act::Mark(i)) => self.mark_menu(i, (x, y)),
                (MouseButton::Right, Act::Site(i)) => self.site_menu(i, (x, y)),
                (MouseButton::Right, Act::Tab(i)) => {
                    let side = if self.mate().is_some() && self.seen(i) { ("Yan yana görünümü kapat".into(), Do::Act(Act::Split)) } else if i == self.cur { ("Yanına yeni sekme aç".into(), Do::Act(Act::Split)) } else { ("Açık sekmeyle yan yana göster".into(), Do::Beside(self.tabs[i].id)) };
                    let t = &self.tabs[i];
                    // Gizli sekme ve başlangıç sayfası saklanmadığı için sabitlenmez
                    let pin = (t.pin || !t.quiet && t.url != HOME).then(|| (if t.pin { "Sekmenin sabitlemesini kaldır" } else { "Sekmeyi sabitle" }.to_string(), Do::Keep(t.id)));
                    let mut items = vec![side, ("Yeni sekme".into(), Do::Act(Act::New)), ("Sekmeyi kapat".into(), Do::Act(Act::Shut(i))), ("Kapatılan sekmeyi aç".into(), Do::Reopen)];
                    if let Some(p) = pin { items.insert(0, p) }
                    items.extend(self.tab_items(i));
                    self.menu = Some(Menu::new((x, y), 260.0, Look::Plain, items));
                }
                _ => {}
            }
            return self.paint();
        }
        self.addr = None;
        if y < self.top() || self.on_side(x, y) { return self.paint() }
        if b == MouseButton::Left && self.on_grip(x, y) {
            // Çift tıklama ortalar
            if self.dbl.0.elapsed() < Duration::from_millis(400) && self.dbl.1 .1 > top_h() { if let Some(p) = &mut self.pair { p.at = 0.5 } self.fit() } else { self.seam = Some(Instant::now()) }
            self.dbl = (Instant::now(), (x, y));
            return self.paint();
        }
        let Some(c) = self.pane_at(x, y) else { return self.paint() };
        self.aim(c);
        if self.tabs[c].web.is_some() { return self.paint() }
        let r = self.pane(c);
        match b {
            MouseButton::Left if x > r.x + r.w - 13.0 => {
                let t = self.thumb(c);
                self.bar = Some(if y >= t.0 && y <= t.0 + t.1 { y - t.0 } else { t.1 / 2.0 });
                self.drag_bar();
            }
            MouseButton::Left if self.roll_grip(x, y).is_some() => {
                self.grip = self.roll_grip(x, y);
                self.drag_roll();
            }
            MouseButton::Left | MouseButton::Middle | MouseButton::Right if self.raw(c) => {
                let (n, bit) = button(b);
                if n == 0 {
                    // Sayfanın yazıları burada da fareyle seçilebilir
                    let had = self.tab().sel.take().is_some();
                    self.press = self.over_text(c, x, y).then_some(((x, y), false));
                    if had { self.paint() }
                }
                let l = self.held.map_or(0, |h| h.1) | bit;
                self.held = Some((self.tabs[c].id, l));
                self.tell_mouse(c, page::Act::Down, n, (0.0, 0.0), 0);
                if n == 0 { self.tap(c, x, y) }
                if n == 1 { if let Some(u) = self.hit(c, x, y).and_then(|n| self.tabs[c].scene.as_ref()?.links.get(&n).cloned()).filter(|u| u.starts_with("http")) { self.open(&u, false, None) } }
                return;
            }
            MouseButton::Left => {
                self.press = Some(((x, y), false));
                self.tab().sel = None;
                self.tap(c, x, y);
            }
            MouseButton::Middle => if let Some(n) = self.hit(c, x, y) { let q = self.spot(c, x, y, false); self.send(c, Cmd::Click { node: Some(n), x: q.0, y: q.1, new: true }) },
            MouseButton::Right => self.context(c, x, y),
            MouseButton::Back => self.hop_over(-1),
            MouseButton::Forward => self.hop_over(1),
            _ => {}
        }
        self.paint();
    }
    /// Sayfada basılan yer yazı kutusu mu
    fn in_field(&self, i: usize, x: f32, y: f32) -> bool {
        self.hit(i, x, y).is_some_and(|n| self.tabs[i].scene.as_ref().is_some_and(|s| s.links.get(&n).is_some_and(|u| u == page::FIELD)))
    }
    fn sweep(&self, i: usize, x: f32, y: f32, k: page::Sweep) {
        let q = self.spot(i, x, y, false);
        self.send(i, Cmd::Sweep(q.0, q.1, k));
    }
    /// Sol tuşla basış: yazı kutusunda imleci koyar; ikinci basış sözcüğü, üçüncüsü kutunun bütün yazısını seçer
    fn tap(&mut self, c: usize, x: f32, y: f32) {
        let near = (self.dbl.1 .0 - x).abs() < 4.0 && (self.dbl.1 .1 - y).abs() < 4.0 && self.dbl.0.elapsed() < Duration::from_millis(400);
        self.taps = if near { self.taps % 3 + 1 } else { 1 };
        self.dbl = (Instant::now(), (x, y));
        if self.in_field(c, x, y) {
            use page::Sweep::*;
            // Kutunun içindeki sürükleme sayfanın değil kutunun yazısını seçer
            (self.press, self.tab().sel) = (Some(((x, y), false)), None);
            self.sweep(c, x, y, match self.taps { _ if self.mods.shift_key() => Shift, 2 => Word, 3 => All, _ => Down });
        } else if self.taps == 2 && (self.over_text(c, x, y) || !self.raw(c)) && self.hit(c, x, y).and_then(|n| self.tabs[c].scene.as_ref()?.links.get(&n).cloned()).is_none() { self.word(x, y) }
    }
    fn word(&mut self, x: f32, y: f32) {
        let Some((i, n)) = self.caret(x, y) else { return };
        let Some(s) = self.tabs[self.cur].scene.clone() else { return };
        if let It::Text { text, .. } = &s.list.items[i] {
            let c: Vec<char> = text.chars().collect();
            let (mut a, mut b) = (n.min(c.len()), n.min(c.len()));
            while a > 0 && c[a - 1].is_alphanumeric() { a -= 1 }
            while b < c.len() && c[b].is_alphanumeric() { b += 1 }
            if a < b { self.tab().sel = Some([(i, a), (i, b)]) }
        }
    }
    fn drag_bar(&mut self) {
        let Some(g) = self.bar else { return };
        let (l, r) = (self.thumb(self.cur).1, self.pane(self.cur));
        let y = self.mouse.1;
        let t = self.tab();
        let Some(s) = &t.scene else { return };
        let vh = r.h;
        let f = ((y - g - r.y) / (vh - l).max(1.0)).clamp(0.0, 1.0);
        t.to = f * (s.h - vh / t.zoom).max(0.0);
        t.y = t.to;
    }
    /// Fare düğmesi bırakıldı
    fn release(&mut self, b: MouseButton) {
        let (n, bit) = button(b);
        let Some((id, l)) = self.held.filter(|h| h.1 & bit != 0) else { return if b == MouseButton::Left { self.up() } };
        if n == 0 { self.press = None }
        self.held = Some((id, l & !bit));
        if let Some(i) = self.index(id) { self.tell_mouse(i, page::Act::Up, n, (0.0, 0.0), 0) }
        if l == bit { self.held = None; self.moved() }
    }
    fn up(&mut self) {
        self.drop_tab();
        (self.bar, self.grip) = (None, None);
        if self.seam.take().is_some() { self.fit(); self.later(); return self.paint() }
        let Some((p, moved)) = self.press.take() else { return };
        if !moved && self.tabs[self.cur].sel.is_none() {
            let c = self.cur;
            let n = self.hit(c, p.0, p.1);
            let (x, y) = self.spot(c, p.0, p.1, false);
            let new = self.mods.control_key() || self.mods.super_key();
            let live = self.tabs[c].scene.as_ref().is_some_and(|s| s.live & 1 != 0 || s.focus.is_some());
            if n.is_some() || live { self.send(c, Cmd::Click { node: n, x, y, new }) }
        }
        self.paint();
    }
    /// Dokunmatik ekran: dokunuş sol tık, sürükleme kaydırma, basılı tutma sağ tıktır. İlk parmak dışındakiler sayılmaz
    fn touch(&mut self, t: Touch, at: (f32, f32)) {
        // Ham girdili sayfada birden çok parmak aynı anda çalışır (tahtada iki öğrenci)
        if t.phase == TouchPhase::Started {
            if let Some(Finger { how: Use::Page(id, true), .. }) = self.finger {
                if let Some(i) = self.index(id).filter(|i| self.others.len() < 9 && self.pane(*i).has(at.0, at.1)) {
                    self.others.push((t.id, id));
                    self.mouse = at;
                    self.tell_mouse(i, page::Act::Down, 0, (0.0, 0.0), self.others.len() as u32 + 1);
                }
                return;
            }
        } else if let Some(n) = self.others.iter().position(|o| o.0 == t.id && o.1 != GONE) {
            let kind = match t.phase { TouchPhase::Moved => page::Act::Move, TouchPhase::Ended => page::Act::Up, _ => page::Act::Leave };
            self.mouse = at;
            if let Some(i) = self.index(self.others[n].1) { self.tell_mouse(i, kind, 0, (0.0, 0.0), n as u32 + 2) }
            if kind != page::Act::Move {
                // Öteki parmakların sırası değişmesin diye boşalan yer sonra atılır
                self.others[n].1 = GONE;
                while self.others.last().is_some_and(|o| o.1 == GONE) { self.others.pop(); }
                if self.finger.is_none() { self.mouse = (-1.0, -1.0) }
            }
            return;
        }
        if t.phase == TouchPhase::Started {
            // Bırakma iletisi kaybolan parmak sonsuza dek beklenmez
            if self.finger.as_ref().is_some_and(|f| f.last.elapsed() < Duration::from_secs(2)) { return }
            self.mouse = at;
            if let Some(w) = self.win.as_ref().filter(|w| !w.has_focus()) { w.focus_window() }
            let free = self.menu.is_none() && !self.hot.iter().any(|h| h.0.has(at.0, at.1));
            // Tutulacak yerler parmak için geniştir
            let edge = free && at.1 >= self.top() && self.pane_at(at.0, at.1).is_some_and(|i| {
                let r = self.pane(i);
                self.tabs[i].web.is_none() && at.0 > r.x + r.w - 13.0 && self.tabs[i].scene.as_ref().is_some_and(|s| s.h * self.tabs[i].zoom > r.h + 1.0)
            });
            let grip = edge || free && self.on_grip(at.0, at.1);
            if grip { self.down(MouseButton::Left) }
            let now = Instant::now();
            let raw = self.pane_at(at.0, at.1).filter(|i| free && !grip && self.lamp.is_none() && self.raw(*i));
            let how = if grip { Use::Grip } else if let Some(i) = raw { Use::Page(self.tabs[i].id, !self.slides(i, at)) } else { Use::Wait };
            self.finger = Some(Finger { id: t.id, from: at, at, since: now, last: now, speed: (0.0, 0.0), how });
            if let Some(i) = raw {
                self.leave();
                if self.addr.take().is_some() || i != self.cur { self.aim(i); self.paint() }
                return self.tell_mouse(i, page::Act::Down, 0, (0.0, 0.0), 1);
            }
            return self.paint();
        }
        let Some(mut f) = self.finger.take_if(|f| f.id == t.id) else { return };
        self.mouse = at;
        if let Use::Page(id, own) = f.how {
            let i = self.index(id);
            let far = (at.0 - f.from.0).hypot(at.1 - f.from.1) > SLOP;
            let kind = match t.phase { TouchPhase::Ended => page::Act::Up, TouchPhase::Cancelled => page::Act::Leave, _ => page::Act::Move };
            if let Some(i) = i { if own || kind != page::Act::Move { self.tell_mouse(i, kind, 0, (0.0, 0.0), 1) } else if far { self.tell_mouse(i, page::Act::Leave, 0, (0.0, 0.0), 1) } }
            if kind != page::Act::Move { self.mouse = (-1.0, -1.0); return }
            // Sayfa hareketi istemedi: parmak artık kaydırır
            if own || !far { f.last = Instant::now(); self.finger = Some(f); return }
            f.how = Use::Wait;
        }
        if t.phase == TouchPhase::Moved {
            let mut d = (at.0 - f.at.0, at.1 - f.at.1);
            if f.how == Use::Wait && (at.0 - f.from.0).hypot(at.1 - f.from.1) > SLOP {
                let (x, y) = f.from;
                d = (at.0 - x, at.1 - y);
                f.how = if self.menu.is_some() { Use::Menu(0.0) } else if self.on_side(x, y) { Use::Side } else {
                    // Parmak ağırlıklı olarak hangi yöne gidiyorsa o yönde kayan alan aranır
                    let way = if d.0.abs() > d.1.abs() { (d.0, 0.0) } else { (0.0, d.1) };
                    match self.pane_at(x, y).filter(|i| self.tabs[*i].web.is_none()) { Some(i) => Use::Roll(self.tabs[i].id, self.roll_at(i, x, y, way, None)), None => Use::Done }
                };
            }
            if f.how != Use::Wait {
                let s = f.last.elapsed().as_secs_f32().max(0.004);
                f.speed = (f.speed.0 * 0.6 + d.0 / s * 0.4, f.speed.1 * 0.6 + d.1 / s * 0.4);
                (f.at, f.last) = (at, Instant::now());
            }
            match &mut f.how {
                Use::Grip => self.moved(),
                Use::Roll(id, n) => { let (id, n) = (*id, *n); self.pull(id, n, d, true) }
                Use::Side => self.roll_side(d.1),
                Use::Menu(sum) => {
                    *sum += d.1;
                    let high = self.size().1;
                    if let Some(m) = &mut self.menu {
                        while *sum <= -28.0 { *sum += 28.0; m.roll(true, high) }
                        while *sum >= 28.0 { *sum -= 28.0; m.roll(false, high) }
                    }
                }
                _ => {}
            }
            self.finger = Some(f);
            return self.paint();
        }
        match f.how {
            Use::Wait if t.phase == TouchPhase::Ended => { self.mouse = f.from; self.down(MouseButton::Left); self.up() }
            Use::Grip => self.up(),
            // Hızlı bırakılan sayfa biraz daha kayar
            Use::Roll(id, n) if f.last.elapsed() < Duration::from_millis(60) => self.pull(id, n, (f.speed.0 * 0.25, f.speed.1 * 0.25), false),
            _ => {}
        }
        // Parmak kalkınca altında "üstüne gelindi" görünümü kalmasın
        (self.left, self.mouse) = (self.mouse, (-1.0, -1.0));
        self.paint();
    }
    /// Sayfayı parmakla çeker; `now`: parmağın altından ayrılmasın, yumuşatma olmasın
    fn pull(&mut self, id: u64, n: Option<Id>, d: (f32, f32), now: bool) {
        let Some(i) = self.index(id) else { return };
        let z = self.tabs[i].zoom;
        if let Some(n) = n {
            self.roll_by(i, n, d.0 / z, d.1 / z);
            if let Some(r) = self.tabs[i].rolls.get_mut(&n).filter(|_| now) { r.at = r.to }
            return;
        }
        let vh = self.pane(i).h / z;
        let t = &mut self.tabs[i];
        let max = t.scene.as_ref().map_or(0.0, |s| (s.h - vh).max(0.0));
        t.to = (t.to - d.1 / z).clamp(0.0, max);
        t.x -= d.0 / z;
        if now { t.y = t.to }
    }
    /// Parmağın altında kaydırılabilecek bir şey var mı
    fn slides(&self, i: usize, at: (f32, f32)) -> bool {
        let t = &self.tabs[i];
        let s = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
        t.scene.as_ref().is_some_and(|s| s.h * t.zoom > self.pane(i).h + 1.0 || s.w * t.zoom > self.pane(i).w + 1.0) || s.into_iter().any(|d| self.roll_at(i, at.0, at.1, d, None).is_some())
    }
    /// Basılı tutulan parmak sağ tık menüsünü açar
    fn hold(&mut self) {
        let Some(f) = self.finger.as_mut().filter(|f| matches!(f.how, Use::Wait | Use::Page(_, false)) && f.since.elapsed() >= HOLD) else { return };
        let page = f.how != Use::Wait;
        f.how = Use::Done;
        self.mouse = f.from;
        if self.menu.is_some() { return }
        if page { self.tell_mouse(self.cur, page::Act::Leave, 0, (0.0, 0.0), 1) }
        self.down(MouseButton::Right);
        if page { self.release(MouseButton::Right) }
    }
    fn moved(&mut self) {
        let (x, y) = self.mouse;
        if self.drag_tab() { return }
        if let Some(t) = self.seam {
            let w = self.size().0;
            if let Some(p) = &mut self.pair { p.at = clamp_split((x - side()) / (w - side()).max(1.0)) }
            if t.elapsed() > Duration::from_millis(50) { self.seam = Some(Instant::now()); self.fit() }
            return self.paint();
        }
        if self.bar.is_some() { self.drag_bar() }
        if self.grip.is_some() { self.drag_roll(); return self.paint() }
        // Sürükleme sayfanın dışına taşsa da basıldığı sayfaya bildirilir
        if let Some(i) = self.held.and_then(|h| self.index(h.0)) {
            self.tell_mouse(i, page::Act::Move, 0, (0.0, 0.0), 0);
            if self.press.is_none() { return }
        }
        if let Some((p, m)) = self.press {
            if (m || (p.0 - x).hypot(p.1 - y) > 5.0) && self.in_field(self.cur, p.0, p.1) {
                self.press = Some((p, true));
                self.sweep(self.cur, x, y, page::Sweep::Drag);
            } else if m || (p.0 - x).hypot(p.1 - y) > 5.0 {
                if let (Some(a), Some(b)) = (self.caret(p.0, p.1), self.caret(x, y.max(self.pane(self.cur).y))) {
                    self.press = Some((p, true));
                    self.tab().sel = Some([a, b]);
                }
            }
        }
        let hot = self.hot.iter().rev().find(|q| q.0.has(x, y)).map(|q| q.1.clone());
        let i = self.pane_at(x, y).unwrap_or(self.cur);
        // Ham girdili sayfanın içinde gezinirken pencere yeniden çizilmez: görünüşü yalnızca sayfa değiştirir
        let over = self.pane_at(x, y).filter(|i| hot.is_none() && self.menu.is_none() && self.bar.is_none() && self.held.is_none() && !self.on_grip(x, y) && self.raw(*i));
        if let Some(i) = over {
            let r = self.pane(i);
            let bar = x > r.x + r.w - 14.0 && self.tabs[i].scene.as_ref().is_some_and(|s| s.h * self.tabs[i].zoom > r.h + 1.0);
            let now = Some((self.tabs[i].id, if bar { None } else { self.hit(i, x, y).filter(|n| self.tabs[i].scene.as_ref().is_some_and(|s| s.links.contains_key(n))) }, bar));
            let same = self.inside == now && self.press.is_none() && self.typing.is_none();
            if self.inside.is_some_and(|q| Some(q.0) != now.map(|n| n.0)) { self.leave() }
            self.inside = now;
            self.tell_mouse(i, page::Act::Move, 0, (0.0, 0.0), 0);
            if let Some(w) = &self.win { w.set_cursor(if bar { CursorIcon::Default } else { self.pointer(i) }) }
            return if !same { self.paint() };
        }
        self.leave();
        let c = match hot {
            Some(Act::Addr) => CursorIcon::Text,
            Some(_) => CursorIcon::Pointer,
            None if self.on_grip(x, y) => CursorIcon::EwResize,
            None if y >= self.top() && !self.on_side(x, y) => self.pointer(i),
            None => CursorIcon::Default,
        };
        if let Some(w) = &self.win { w.set_cursor(c) }
        if y >= self.top() && !self.on_side(x, y) && self.hover.elapsed() > Duration::from_millis(30) && self.tabs[i].scene.as_ref().is_some_and(|s| s.live & 2 != 0) {
            self.hover = Instant::now();
            let q = self.spot(i, x, y, false);
            self.send(i, Cmd::Hover(q.0, q.1));
        }
        self.paint();
    }

    fn love(&mut self, u: &str, name: &str) {
        let on = self.s.love(u, name);
        self.refresh("kizil:yerimleri");
        self.tell(if on { "Favorilere eklendi" } else { "Favorilerden çıktı, yer imlerinde duruyor" });
    }
    fn act(&mut self, a: Act) {
        match a {
            Act::Tab(i) => self.show(i),
            Act::Shut(i) => self.shut(i),
            Act::New => self.open(HOME, true, None),
            Act::Quiet => self.open_as(HOME, true, None, true),
            Act::Split => if self.mate().is_some() { self.join() } else { self.split(None) },
            Act::Fill => {
                let l = self.logins();
                if let [u] = &l[..] { let u = u.clone(); self.fill(&u) } else {
                    let x = self.hot.iter().find(|h| h.1 == Act::Fill).map_or(0.0, |h| h.0.x);
                    self.menu = Some(Menu::new((x - 180.0, under() - 4.0), 240.0, Look::Plain, l.into_iter().map(|u| (if u.is_empty() { "(kullanıcı adı yok)".into() } else { u.clone() }, Do::Fill(u))).collect()))
                }
            }
            Act::Back => self.hop_over(-1),
            Act::Fwd => self.hop_over(1),
            Act::Reload => self.reload(),
            Act::Halt => self.halt(),
            Act::Home => self.go(HOME),
            Act::Addr => {}
            Act::Star => {
                let (u, t) = (self.tabs[self.cur].url.clone(), self.tabs[self.cur].title.clone());
                if u.starts_with("http") { let on = self.s.mark(&u, &t); self.tell(if on { "Yer imlerine eklendi" } else { "Yer imi silindi" }) }
            }
            Act::Heart => { let (u, t) = (self.tabs[self.cur].url.clone(), self.tabs[self.cur].title.clone()); if u.starts_with("http") { self.love(&u, &t) } }
            Act::Downs => self.tray(),
            Act::Ydkos => self.run_do(Do::Fluid(None)),
            Act::Side(i) => self.tray_side(i),
            Act::Drop(i) => self.tray_drop(i),
            Act::Folder => { let d = store::downloads(); let _ = std::fs::create_dir_all(&d); raf::open_file(&d); }
            Act::Wide => self.fill_screen(),
            Act::Tabs => self.seek_tab(),
            Act::Memory => self.run_do(Do::Own("kizil:performans")),
            Act::Mark(i) => if let Some((u, ..)) = self.s.marks().get(i).cloned() { let new = self.mods.control_key() || self.mods.super_key(); self.open_site(&u, new) },
            Act::Marks => self.more_marks(),
            Act::Bring => self.run_do(Do::Own("kizil:aktar")),
            Act::Band => self.turn_band(),
            Act::Ext => self.run_do(Do::Own("kizil:eklentiler")),
            Act::Pin => {
                let (u, t) = (self.tabs[self.cur].url.clone(), self.tabs[self.cur].title.clone());
                if u.starts_with("http") { self.pin_site(&u, &t) }
            }
            Act::Site(i) => if let Some((u, _)) = self.s.list("pins").get(i).cloned() { let new = self.mods.control_key() || self.mods.super_key(); self.open_site(&u, new) },
            Act::More => self.more_sites(),
            Act::Group(g) => self.group(G::Fold(g)),
            Act::Slim => self.slim(),
            Act::Tools => self.tools(),
            Act::Full => { let u = self.tabs[self.cur].url.clone(); if u.starts_with("http") && !full(&u) { self.tell("Açılamadı.") } }
            Act::Engine => self.swap(),
            Act::Hint(y) => {
                self.tab().offer = None;
                let c = self.cur;
                if y {
                    self.tabs[c].nav = Nav::Same;
                    if let Ok(u) = Url::parse(&self.tabs[c].url) { self.to_web(c, &web::asked(&u)) }
                } else { self.send(c, Cmd::Settle) }
            }
            Act::Menu => self.main_menu(),
            Act::Pick(i) => {
                let Some(m) = self.menu.take() else { return };
                if let (Look::Main, Some((_, Do::Zoom(z)))) = (m.look, m.items.get(i)) { return self.zoom_kept(*z, m.top) }
                let d = m.items.get(i).map_or(Do::None, |x| x.1.clone());
                self.run_do(d);
            }
            Act::Suggest(i) => if let Some((u, _)) = self.sugg.get(i).cloned() { self.go(&u) },
            Act::Yes => self.fetch(),
            Act::No => { self.asks.remove(0); }
            Act::FindUp => self.seek(-1),
            Act::FindDown => self.seek(1),
            Act::FindShut => self.find = None,
            // Kartın boş yeri: tıklama arkadaki sayfaya geçmesin
            Act::Card => {}
            Act::Later => self.card = false,
            Act::Hush => if let Some(n) = &mut self.note { n.hush = true },
            Act::Update => match self.news.clone() {
                Some(News::Offer(v)) => { self.news = Some(News::Load(v, 0)); self.card = true; self.up.install() }
                Some(News::Ready(_)) => self.run_do(Do::Restart),
                Some(News::Manual(v)) => { self.card = false; if surum::special() { self.card = true } else { self.open(&update::page(&v), true, None) } }
                _ => {}
            },
        }
        self.paint();
    }
    fn run_do(&mut self, d: Do) {
        match d {
            Do::Choose(n, v) => self.send(self.cur, Cmd::Choose(n, v)),
            Do::Cal(g) => self.calendar(g),
            Do::Open(u, new) => if new { let q = self.tabs[self.cur].quiet; self.open_as(&u, false, None, q) } else { self.go(&u) },
            Do::Copy(t) => { self.copy(t); self.tell("Kopyalandı") }
            Do::CopySel => { let t = self.selected(); self.copy(t) }
            Do::Act(a) => self.act(a),
            Do::Field("v") => { let t = self.paste(); let c = self.cur; self.tabs[c].typed = true; self.send(c, Cmd::Text(t)) }
            Do::Field(k) => self.send(self.cur, Cmd::Press(Press { down: true, name: k.into(), code: format!("Key{}", k.to_uppercase()), num: number(k, "", false), mods: 1, again: false, side: 0, edit: None, text: None })),
            Do::Own(u) => if self.tabs[self.cur].own { self.go(u) } else { self.open(u, true, None) },
            Do::Zoom(z) => self.zoom(z),
            // Önce seçenekler açılır
            Do::Fluid(None) => {
                let now = self.s.str("fps", "0");
                let mut items = vec![("YDKOS (Open BETA)".to_string(), Do::None)];
                items.extend([("0", "Kapalı"), ("30", "30 FPS (çok az kareli videolar)"), ("45", "45 FPS (bilgisayarı az yorar)"), ("60", "60 FPS (en akıcı)")].map(|(v, n)| (format!("{} {n}", if v == now { "●" } else { "○" }), Do::Fluid(Some(v)))));
                let tick = |k: &str| if self.s.on(k, false) { "☑" } else { "☐" };
                items.push(("Görüntü".into(), Do::None));
                items.push((format!("{} Yapay zekâyla kaliteyi yükselt", tick("net")), Do::Film("net")));
                items.push((format!("{} FPS ve gecikmeyi göster", tick("stats")), Do::Film("stats")));
                items.push(("YDKOS nedir?".into(), Do::Own("kizil:kilavuz?k=akici")));
                // Düğmenin altında açılır; düğme görünmüyorsa menünün yerinde
                let x = self.hot.iter().find(|h| h.1 == Act::Ydkos).map_or(self.size().0 - 300.0, |h| h.0.x);
                self.menu = Some(Menu::new((x, under() - 4.0), 310.0, Look::Plain, items));
            }
            Do::Fluid(Some(v)) => {
                self.s.v["fps"] = json!(v);
                self.s.save();
                self.fluid();
                self.tell(if v == "0" { "YDKOS kapalı.".to_string() } else { format!("YDKOS açık: daha az kareli videolar {v} FPS'e çıkar.") });
            }
            Do::Film(k) => {
                let on = !self.s.on(k, false);
                self.s.v[k] = json!(on);
                self.s.save();
                self.fluid();
                self.tell(match (k, on) {
                    ("net", true) => "Kalite yükseltme açık: ekranda kendi boyundan büyük duran videolar netleşir (720p videodan 1080p, 1080p videodan 2K).",
                    ("net", _) => "Kalite yükseltme kapalı.",
                    (_, true) => "İstatistikler videonun sol üst köşesinde görünür.",
                    _ => "İstatistikler kapalı.",
                })
            }
            Do::Find => { self.keys(); self.find = Some((Edit::default(), 0)); self.addr = None }
            Do::Reopen => if let Some(u) = self.closed.pop() { self.open(&u, true, None) },
            Do::Fill(u) => self.fill(&u),
            Do::Beside(id) => self.split(Some(id)),
            Do::Keep(id) => self.pin_tab(id),
            Do::Group(g) => self.group(g),
            Do::Extra(x) => self.extra(x),
            Do::File(id) => self.open_down(id, false),
            Do::Site(u, new) => self.open_site(&u, new),
            Do::Love(u) => self.love(&u, ""),
            Do::Unmark(u) => if self.s.marked(&u) { self.s.mark(&u, ""); self.refresh("kizil:yerimleri"); self.tell("Yer imi silindi") },
            Do::Unpin(u) => if self.site_pinned(&u) { self.pin_site(&u, "") },
            Do::Shift(u, d) => self.move_site(&u, d),
            Do::Restart => {
                if self.downs.iter().any(|d| d.end.is_none()) { return self.tell("İndirme sürüyor. Bitince yeniden başlat.") }
                // "Açık sekmeleri hatırla" kapalı olsa da bu kez sekmeler geri gelir
                self.s.v["resume"] = json!(true);
                self.again = true;
            }
            Do::Ext(id, item, info) => self.pick_addon(&id, &item, info),
            Do::None => {}
        }
    }
    /// Pencereyi tam ekran yapar ya da eski boyuna döndürür
    fn fill_screen(&self) {
        if let Some(w) = &self.win { w.set_fullscreen(if w.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) }) }
    }
    fn zoom(&mut self, z: f32) {
        let c = self.cur;
        let z = if (z - 1.0).abs() < 0.04 { 1.0 } else { z.clamp(0.4, 4.0) };
        let t = &mut self.tabs[c];
        // Okunan yer ekranda kalsın
        let f = t.scene.as_ref().map_or(0.0, |s| t.y / s.h.max(1.0));
        t.zoom = z;
        t.back_to = t.scene.as_ref().map(|s| f * s.h);
        if let Some(v) = &t.web { v.zoom(z) }
        self.measure(c);
        self.tell(format!("%{:.0}", z * 100.0));
    }
    fn seek(&mut self, d: isize) {
        let c = self.cur;
        let h = self.pane(c).h;
        let Some((e, at)) = &mut self.find else { return };
        if let Some(v) = &self.tabs[c].web { if !e.t.is_empty() { v.find(&e.text(), d < 0) } return }
        let Some(s) = self.tabs[c].scene.clone() else { return };
        let l = finds(&s, &e.text());
        if l.is_empty() { *at = 0; return }
        *at = (*at as isize + d).rem_euclid(l.len() as isize) as usize;
        if let It::Text { base, .. } = &s.list.items[l[*at].0] {
            let t = &mut self.tabs[c];
            let vh = h / t.zoom;
            if *base < t.to + 60.0 || *base > t.to + vh - 40.0 { t.to = base - vh / 2.0 }
        }
    }
    fn suggest(&mut self) {
        self.pick = usize::MAX;
        self.sugg.clear();
        let Some(e) = &self.addr else { return };
        let q = e.text().to_lowercase();
        if e.tabs {
            self.sugg = self.tabs_like(&q.split_whitespace().collect::<Vec<_>>(), 8);
            self.pick = 0;
            return;
        }
        let own = self.tabs[self.cur].url.to_lowercase();
        if q.trim().is_empty() || q == own { return }
        let words: Vec<&str> = q.split_whitespace().collect();
        // Açık sekmeler önce: aynı sayfa ikinci kez açılmasın
        self.sugg = self.tabs_like(&words, 2);
        let open: Vec<String> = self.sugg.iter().filter_map(|s| s.0.rsplit_once('=')?.1.parse().ok()).filter_map(|id| self.index(id)).map(|i| self.tabs[i].url.clone()).collect();
        for (u, n) in self.s.list("marks").into_iter().chain(self.s.list("visits")) {
            let hay = format!("{} {}", u.to_lowercase(), n.to_lowercase());
            if words.iter().all(|w| hay.contains(w)) && !open.contains(&u) && !self.sugg.iter().any(|s| s.0 == u) {
                self.sugg.push((u, n));
                if self.sugg.len() == 6 { break }
            }
        }
    }

    // ---- klavye ----

    fn key(&mut self, e: &KeyEvent) {
        let (k, text) = (&e.logical_key, e.text.as_deref());
        if self.lamp.take().is_some() { self.menu = None; return self.paint() }
        let h = self.size().1;
        if let Some(c) = self.menu.as_ref().and_then(|m| m.cal.as_ref()) {
            let g = match k { WKey::Named(NamedKey::Backspace) => c.key(None), WKey::Character(s) if !self.mods.control_key() => s.chars().next().and_then(|k| c.key(Some(k))), _ => None };
            if let Some(g) = g { return self.calendar(g) }
        }
        if let (Some(m), WKey::Named(n)) = (&mut self.menu, k) {
            match n {
                NamedKey::ArrowDown | NamedKey::ArrowUp => { m.step(*n == NamedKey::ArrowUp, h); return self.paint() }
                NamedKey::Enter if m.pick.is_some() => { if !e.repeat { let i = m.pick.unwrap_or(0); self.act(Act::Pick(i)) } return }
                _ => {}
            }
        }
        if self.sek.naming.is_some() { return self.name_key(e) }
        let ctrl = self.mods.control_key() && !self.mods.alt_key() || self.mods.super_key();
        let shift = self.mods.shift_key();
        let named = match k {
            WKey::Named(n) => Some(*n),
            _ => None,
        };
        let c = self.cur;
        if let (WKey::Character(s), true) = (k, ctrl) {
            let l = s.to_lowercase();
            // Çubukta yazı yazılacaksa çubuk görünsün
            if matches!(l.as_str(), "l" | "e" | "f") { self.narrow() }
            // Yazı kutusundaki tümünü seç, kopyala, kes, geri al sayfanın işidir
            let field = self.addr.is_none() && self.find.is_none() && self.tabs[c].web.is_none() && self.tabs[c].sel.is_none() && self.tabs[c].scene.as_ref().is_some_and(|s| s.focus.is_some());
            match l.as_str() {
                "a" | "c" | "x" if field && !shift => return self.tell_key(c, e, None, None),
                "t" if shift => return self.run_do(Do::Reopen),
                "t" => return self.open(HOME, true, None),
                "n" if shift => return self.act(Act::Quiet),
                "y" if shift => return self.act(Act::Split),
                "w" => return self.close(c),
                "l" | "e" => { let u = self.tabs[c].url.clone(); self.addr = Some(Edit::new(if u.starts_with("kizil:") { "" } else { &u })); self.sugg.clear(); return self.paint() }
                "r" => { if !e.repeat { self.reload() } return }
                "f" => { self.run_do(Do::Find); return self.paint() }
                "d" => return self.act(Act::Star),
                "h" => { self.run_do(Do::Own("kizil:gecmis")); return }
                "j" => { self.run_do(Do::Own("kizil:indirilenler")); return }
                "b" if shift => return self.turn_band(),
                "b" => { self.run_do(Do::Own("kizil:yerimleri")); return }
                "+" | "=" => { let z = self.tabs[c].zoom * 1.1; return self.zoom(z) }
                "-" => { let z = self.tabs[c].zoom / 1.1; return self.zoom(z) }
                "0" => return self.zoom(1.0),
                "a" if shift => return self.seek_tab(),
                "s" if shift => return self.extra(X::Shot),
                "a" => {
                    if let Some(e) = self.addr.as_mut().or(self.find.as_mut().map(|f| &mut f.0)) { (e.from, e.at) = (0, e.t.len()) } else if let Some(s) = &self.tabs[c].scene {
                        let t: Vec<usize> = s.list.items.iter().enumerate().filter(|i| matches!(i.1, It::Text { .. })).map(|i| i.0).collect();
                        if let (Some(a), Some(b)) = (t.first(), t.last()) { self.tabs[c].sel = Some([(*a, 0), (*b, 1 << 20)]) }
                    }
                    return self.paint();
                }
                "c" | "x" => {
                    let t = match self.addr.as_mut().or(self.find.as_mut().map(|f| &mut f.0)) {
                        Some(e) => { let (a, b) = e.span(); let t: String = e.t[a..b].iter().collect(); if l == "x" { e.put("") } t }
                        None => self.selected(),
                    };
                    self.copy(t);
                    return self.paint();
                }
                "v" => {
                    let t = self.paste();
                    if let Some(e) = &mut self.addr { e.put(&t); self.suggest() } else if let Some((e, at)) = &mut self.find { e.put(&t); *at = 0 } else { self.tabs[c].typed = true; self.send(c, Cmd::Text(t)) }
                    return self.paint();
                }
                n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => { let i = (n.as_bytes()[0] - b'1') as usize; return self.show(if i >= 8 { self.tabs.len() - 1 } else { i.min(self.tabs.len() - 1) }) }
                _ => { if self.addr.is_none() && self.find.is_none() && (self.raw(c) || field) { self.tell_key(c, e, None, None) } return }
            }
        }
        match named {
            Some(NamedKey::Tab) if ctrl => return self.turn_tab(shift),
            Some(NamedKey::F9) => { if !e.repeat { self.extra(X::Read) } return }
            Some(NamedKey::F5) => { if !e.repeat { self.reload() } return }
            Some(NamedKey::F4) if ctrl => return self.close(c),
            Some(NamedKey::ArrowLeft) if self.mods.alt_key() => return self.hop_over(-1),
            Some(NamedKey::ArrowRight) if self.mods.alt_key() => return self.hop_over(1),
            Some(NamedKey::BrowserBack) => return self.hop_over(-1),
            Some(NamedKey::BrowserForward) => return self.hop_over(1),
            Some(NamedKey::F11) if self.wide.is_some() => return self.narrow(),
            Some(NamedKey::F11) => return self.fill_screen(),
            Some(NamedKey::Escape) => {
                if self.menu.take().is_some() || self.addr.take().is_some() || self.find.take().is_some() {
                    // Klavye web sayfasına geri döner
                    if let (None, None, Some(v)) = (&self.addr, &self.find, &self.tabs[c].web) { v.focus() }
                    return self.paint();
                }
                if self.wide.is_some() { return self.narrow() }
                if self.tabs[c].load < 1.0 { self.send(c, Cmd::Stop) }
                if self.raw(c) { self.tell_key(c, e, Some(Key::Esc), None) } else { self.send(c, Cmd::Key(Key::Esc)) }
                return;
            }
            _ => {}
        }
        let ed = match named {
            Some(NamedKey::Backspace) => Some(Key::Back), Some(NamedKey::Delete) => Some(Key::Del), Some(NamedKey::ArrowLeft) => Some(Key::Left), Some(NamedKey::ArrowRight) => Some(Key::Right), Some(NamedKey::ArrowUp) => Some(Key::Up), Some(NamedKey::ArrowDown) => Some(Key::Down),
            Some(NamedKey::Home) => Some(Key::Home), Some(NamedKey::End) => Some(Key::End), Some(NamedKey::Enter) => Some(Key::Enter), Some(NamedKey::Tab) => Some(if shift { Key::BackTab } else { Key::Tab }), _ => None,
        };
        let typed = text.filter(|t| !ctrl && !t.chars().any(char::is_control));
        let m = self.mods;
        if let Some(e) = &mut self.addr {
            match ed {
                Some(Key::Enter) => { let t = self.sugg.get(self.pick).map_or(if e.tabs { String::new() } else { e.text() }, |s| s.0.clone()); if t.trim().is_empty() { self.addr = None } else { self.go(&t) } }
                Some(Key::Down | Key::Up) if !self.sugg.is_empty() => {
                    let n = self.sugg.len();
                    self.pick = if ed == Some(Key::Down) { if self.pick >= n - 1 && self.pick != usize::MAX { 0 } else { self.pick.wrapping_add(1) } } else if self.pick == 0 || self.pick >= n { n - 1 } else { self.pick - 1 };
                }
                Some(k) => if e.key(k, m) { self.suggest() },
                None => if let Some(t) = typed { e.put(t); self.suggest() },
            }
            return self.paint();
        }
        if let Some((e, at)) = &mut self.find {
            match ed {
                Some(Key::Enter) => self.seek(if shift { -1 } else { 1 }),
                Some(k) => if e.key(k, m) { *at = 0 },
                None => if let Some(t) = typed { e.put(t); *at = 0; self.seek(0) },
            }
            return self.paint();
        }
        if typed.is_some_and(|t| t != " ") && self.tabs[c].scene.as_ref().is_some_and(|s| s.focus.is_some() || s.live & 4 != 0) { self.tabs[c].typed = true }
        if self.raw(c) { return self.tell_key(c, e, ed, typed) }
        let (focus, live) = self.tabs[c].scene.as_ref().map_or((false, false), |s| (s.focus.is_some(), s.live & 4 != 0));
        if focus || live {
            if let Some(k) = ed { if shift || self.mods.control_key() { self.tell_key(c, e, ed, None) } else { self.send(c, Cmd::Key(k)) } } else if let Some(t) = typed { self.send(c, Cmd::Text(t.into())) }
            if focus { return }
        }
        if let Some(n) = named { self.step(c, &format!("{n:?}"), shift) }
    }
}

/// Deneme: DOKUN=1 iken fare parmak gibi davranır
#[cfg(feature = "cek")]
fn finger(e: WindowEvent) -> Option<WindowEvent> {
    use std::sync::Mutex;
    static AT: Mutex<(f64, f64, bool)> = Mutex::new((0.0, 0.0, false));
    if std::env::var_os("DOKUN").is_none() { return Some(e) }
    let mut a = AT.lock().ok()?;
    let touch = |phase, a: &(f64, f64, bool), device_id| Some(WindowEvent::Touch(Touch { device_id, phase, location: winit::dpi::PhysicalPosition::new(a.0, a.1), force: None, id: 7 }));
    match e {
        WindowEvent::CursorMoved { position, device_id } => { (a.0, a.1) = (position.x, position.y); if a.2 { touch(TouchPhase::Moved, &a, device_id) } else { None } }
        WindowEvent::MouseInput { state, device_id, .. } => { a.2 = state == ElementState::Pressed; touch(if a.2 { TouchPhase::Started } else { TouchPhase::Ended }, &a, device_id) }
        WindowEvent::CursorEntered { .. } | WindowEvent::CursorLeft { .. } => None,
        e => Some(e),
    }
}
/// Deneme derlemesinde çizim sürelerini yazar
fn clock(_at: Instant, _what: &str) {
    #[cfg(feature = "cek")]
    if std::env::var_os("OLC").is_some() { eprintln!("çizim {_what} {:?}", _at.elapsed()) }
}
/// Sayfanın istediği imlecin pencerede karşılığı; boşsa pencere kendisi seçer
fn shape(n: &str) -> Option<CursorIcon> {
    Some(match n {
        "" => return None,
        "pointer" => CursorIcon::Pointer, "text" => CursorIcon::Text, "move" => CursorIcon::Move, "grab" => CursorIcon::Grab, "grabbing" => CursorIcon::Grabbing, "crosshair" => CursorIcon::Crosshair,
        "wait" => CursorIcon::Wait, "help" => CursorIcon::Help, "progress" => CursorIcon::Progress, "not-allowed" => CursorIcon::NotAllowed, "zoom-in" => CursorIcon::ZoomIn, "zoom-out" => CursorIcon::ZoomOut, "all-scroll" => CursorIcon::AllScroll,
        "ew-resize" | "e-resize" | "w-resize" => CursorIcon::EwResize, "ns-resize" | "n-resize" | "s-resize" => CursorIcon::NsResize, "col-resize" => CursorIcon::ColResize, "row-resize" => CursorIcon::RowResize,
        "nesw-resize" => CursorIcon::NeswResize, "nwse-resize" => CursorIcon::NwseResize,
        _ => CursorIcon::Default,
    })
}
/// (sayfaya bildirilen sıra, basılı tuşlar içindeki bit)
fn button(b: MouseButton) -> (u8, u8) {
    match b { MouseButton::Left => (0, 1), MouseButton::Middle => (1, 4), MouseButton::Right => (2, 2), _ => (3, 0) }
}
/// Tuşun tarayıcı ölçünlerindeki adları: (`key`, `code`, `keyCode`, `location`)
fn names(e: &KeyEvent) -> (String, String, u32, u8) {
    let code = match e.physical_key {
        PhysicalKey::Code(c) => { let n = format!("{c:?}"); n.strip_prefix("Super").map_or(n.clone(), |r| format!("Meta{r}")) }
        _ => String::new(),
    };
    let name = match &e.logical_key {
        WKey::Named(NamedKey::Space) => " ".into(),
        WKey::Named(NamedKey::Super) => "Meta".into(),
        WKey::Named(n) => format!("{n:?}"),
        WKey::Character(c) => c.to_string(),
        WKey::Dead(_) => "Dead".into(),
        _ => "Unidentified".into(),
    };
    let side = match e.location { KeyLocation::Standard => 0, KeyLocation::Left => 1, KeyLocation::Right => 2, KeyLocation::Numpad => 3 };
    let num = number(&name, &code, side == 3);
    (name, code, num, side)
}
/// Eski `keyCode` sayısı
fn number(name: &str, code: &str, pad: bool) -> u32 {
    if let (true, Some(d)) = (pad, name.chars().next().filter(|c| name.len() == 1 && c.is_ascii_digit())) { return d as u32 + 48 }
    if let Some(d) = code.strip_prefix("Digit") { return d.bytes().next().unwrap_or(0) as u32 }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) { return 111 + n }
    if let Some(i) = ["Backspace", "Tab", "", "", "", "Enter", "", "", "Shift", "Control", "Alt", "Pause", "CapsLock"].iter().position(|k| !k.is_empty() && *k == name) { return i as u32 + 8 }
    if let Some(i) = [" ", "PageUp", "PageDown", "End", "Home", "ArrowLeft", "ArrowUp", "ArrowRight", "ArrowDown"].iter().position(|k| *k == name) { return i as u32 + 32 }
    match name { "Escape" => return 27, "Insert" => return 45, "Delete" => return 46, "Meta" => return 91, "ContextMenu" => return 93, "+" if pad => return 107, "-" if pad => return 109, "*" if pad => return 106, "/" if pad => return 111, _ => {} }
    let c = name.chars().next().unwrap_or('\0').to_ascii_uppercase();
    if name.chars().count() == 1 && c.is_ascii_uppercase() { return c as u32 }
    match code { "Semicolon" => 186, "Equal" => 187, "Comma" => 188, "Minus" => 189, "Period" => 190, "Slash" => 191, "Backquote" => 192, "BracketLeft" => 219, "Backslash" => 220, "BracketRight" => 221, "Quote" => 222, _ => 0 }
}

/// İki sayfanın arasındaki çizginin yeri; sayfalar `left`ten başlar
fn seam_at(at: f32, left: f32, w: f32) -> f32 {
    (left + (w - left) * at).round()
}
/// Yan yana sayfalardan birinin yeri
fn half(at: f32, left: f32, w: f32, h: f32, right: bool) -> R {
    let x = seam_at(at, left, w);
    let (y, h) = (top_h() + MARK, (h - top_h() - MARK).max(1.0));
    if right { R::new(x + GAP / 2.0, y, (w - x - GAP / 2.0).max(1.0), h) } else { R::new(left, y, (x - left - GAP / 2.0).max(1.0), h) }
}
fn clamp_split(at: f32) -> f32 {
    // Ortaya yaklaşınca tam ortaya oturur
    if (at - 0.5).abs() < 0.012 { 0.5 } else { at.clamp(0.2, 0.8) }
}
/// Yan yana düğmesinin yazısına ayrılan yer
fn named(w: f32) -> f32 {
    if w > 860.0 { NAMED } else { 0.0 }
}
fn split_at(w: f32) -> R {
    R::new(w - 110.0 - cubuk::ext(w) - named(w), tabs_h() + 7.0, 32.0 + named(w), 32.0)
}
fn find_at(w: f32) -> R {
    R::new((w - 396.0).max(4.0), top_h() + 10.0, 380.0, 44.0)
}
/// Aranan metnin geçtiği yerler: (öğe, ilk harf, harf sayısı)
fn finds(s: &Scene, q: &str) -> Vec<(usize, usize, usize)> {
    let low = |c: char| match c { 'İ' | 'I' | 'ı' => 'i', c => c.to_lowercase().next().unwrap_or(c) };
    let q: Vec<char> = q.chars().map(low).collect();
    let mut o = vec![];
    if q.is_empty() { return o }
    for (i, it) in s.list.items.iter().enumerate() {
        let It::Text { text, .. } = it else { continue };
        let t: Vec<char> = crate::yon::plain(text).chars().map(low).collect();
        let mut a = 0;
        while a + q.len() <= t.len() {
            if t[a..a + q.len()] == q[..] { o.push((i, a, q.len())); a += q.len() } else { a += 1 }
            if o.len() >= 2000 { return o }
        }
    }
    o
}
/// Kare simgeyi küçültür (alan ortalaması)
fn shrink(p: &[[u8; 4]], n: u32, d: u32) -> Vec<[u8; 4]> {
    let mut o = Vec::with_capacity((d * d) as usize);
    for y in 0..d {
        for x in 0..d {
            let (x0, y0) = (x * n / d, y * n / d);
            let (x1, y1) = (((x + 1) * n).div_ceil(d).max(x0 + 1).min(n), ((y + 1) * n).div_ceil(d).max(y0 + 1).min(n));
            let (mut s, mut a, mut c) = ([0u32; 3], 0u32, 0u32);
            for v in y0..y1 { for u in x0..x1 {
                if let Some(q) = p.get((v * n + u) as usize) { for i in 0..3 { s[i] += q[i] as u32 * q[3] as u32 } a += q[3] as u32; c += 1 }
            } }
            o.push(if a == 0 { [0; 4] } else { [(s[0] / a) as u8, (s[1] / a) as u8, (s[2] / a) as u8, (a / c.max(1)) as u8] });
        }
    }
    o
}

/// On saniyede sekizden çok hata olursa false
fn stumble(l: &mut Vec<Instant>, now: Instant) -> bool {
    l.retain(|t| now.saturating_duration_since(*t) < Duration::from_secs(10));
    l.push(now);
    l.len() <= 8
}

impl ApplicationHandler<Msg> for App {
    fn resumed(&mut self, ev: &ActiveEventLoop) {
        if self.win.is_some() { return }
        let icon = paint::decode(surum::logo().as_bytes(), 64, 64, &self.ctx.fonts.db).and_then(|p| Icon::from_rgba(p.into_flattened(), 64, 64).ok());
        let a = Window::default_attributes().with_title(surum::version()).with_inner_size(winit::dpi::LogicalSize::new(1240.0, 800.0)).with_min_inner_size(winit::dpi::LogicalSize::new(480.0, 320.0)).with_theme(Some(if tema::with(|t| t.day()) { Theme::Light } else { Theme::Dark })).with_window_icon(icon);
        #[cfg(target_os = "linux")]
        let a = winit::platform::x11::WindowAttributesExtX11::with_name(a, surum::class(), surum::class());
        let w = match ev.create_window(a) { Ok(w) => w, Err(e) => { store::log(&format!("pencere açılamadı: {e}")); return ev.exit() } };
        let w = Rc::new(w);
        w.set_ime_allowed(true);
        self.k = w.scale_factor() as f32;
        self.surf = softbuffer::Context::new(w.clone()).ok().and_then(|c| softbuffer::Surface::new(&c, w.clone()).ok());
        self.win = Some(w);
        let resume = self.s.v["resume"].take() == true;
        // Güncelleyip yeniden başlatınca eski pencere kapanmış olur; Windows yenisini öteki programların arkasında açar
        if let Some(w) = self.win.as_ref().filter(|_| resume) { w.focus_window() }
        let all = resume || self.s.on("restore", true);
        // Sabitlenmiş sekmeler ayardan bağımsız geri gelir
        let pins: Vec<(bool, u32)> = self.s.v["tabs"].as_array().into_iter().flatten().map(|x| (x[2] == true, x[3].as_u64().unwrap_or(0) as u32)).collect();
        for ((u, t), (pin, group)) in self.s.list("tabs").into_iter().zip(pins).filter(|x| all || x.1.0).take(60) {
            // Önceki sekmeler uyur hâlde gelir; tıklanınca yüklenir
            let id = self.next;
            self.next += 1;
            let mut t = Tab::new(id, &u, &t);
            (t.pin, t.group) = (pin, group);
            self.tabs.push(t);
        }
        self.lean();
        let p = if all { self.s.v["split"].clone() } else { json!(null) };
        let id = |k: usize| p[k].as_u64().and_then(|n| self.tabs.get(n as usize)).map(|t| t.id);
        self.pair = id(0).zip(id(1)).filter(|(a, b)| a != b).map(|(a, b)| Pair { a, b, at: clamp_split(p[2].as_f64().unwrap_or(0.5) as f32) });
        self.read_groups();
        // Bu sürümün ilk açılışı
        if self.s.str("seen", "") != VERSION {
            let v = surum::SHOWN;
            self.intro = Some(Intro::new(if self.s.v.get("tabs").is_some() { format!("{v} sürümüne güncellendi") } else if surum::special() { surum::hint().into() } else { format!("Hoş geldin. Sürüm {v}") }));
            self.s.v["seen"] = json!(VERSION);
            self.s.save();
        }
        // Başlangıç sayfasındaki köşe her açılışta değişir
        if surum::special() {
            self.s.v["kose"] = json!(self.s.v["kose"].as_u64().map_or(0, |n| n.wrapping_add(1)));
            self.s.save();
        }
        self.cur = usize::MAX;
        let e = self.s.search();
        let first = self.first.take().filter(|u| u.starts_with("http") || crate::dosya::typed(u).is_some()).map_or(HOME.to_string(), |u| go_to(&u, &e));
        self.open(&first, true, None);
    }
    fn user_event(&mut self, _: &ActiveEventLoop, m: Msg) { self.safe(|a| a.on_msg(m)) }
    fn window_event(&mut self, ev: &ActiveEventLoop, id: WindowId, e: WindowEvent) { self.safe(|a| a.on_window(ev, id, e)) }
    fn about_to_wait(&mut self, ev: &ActiveEventLoop) { self.safe(|a| a.on_idle(ev)) }
}

impl App {
    /// Pencerenin bir işinde çıkan hata bütün sekmeleri kapatmaz: iş bırakılır, pencere baştan çizilir. Hata durmadan
    /// yinelenirse program eskisi gibi kapanır
    fn safe(&mut self, f: impl FnOnce(&mut Self)) {
        let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self))) else { return };
        if !stumble(&mut self.falls, Instant::now()) { std::panic::resume_unwind(e) }
        self.paint();
    }
    fn on_msg(&mut self, m: Msg) {
        match m {
            Msg::Page(id, e) => self.event(id, e),
            Msg::Paper(r) => match r {
                Ok(()) => { tema::change(&mut self.s, "tema-resim", &HashMap::from([("r".to_string(), tema::MINE.to_string())])); self.cam.forget(); self.themed(None) }
                Err(m) => self.tell(&m),
            },
            Msg::Web(id, e) => self.web_event(id, e),
            Msg::Cold(id, u) => {
                if let Some(i) = self.index(id).filter(|i| self.tabs[*i].web.is_none()) { self.to_web(i, &u) }
                self.say = None;
                if let Some(t) = self.later_say.take() { self.tell(t) }
            }
            Msg::Down(i, n, t) => { if let Some(d) = self.downs.iter_mut().find(|d| d.id == i) { d.feed(n, t) } self.downs_beat(); self.paint() }
            Msg::Memory(n) => self.weigh(n),
            Msg::Saved(i, r) => self.end_down(i, r),
            Msg::Ready => {}
            Msg::Shot(p, quiet) => self.save_shot(p, quiet),
            Msg::Vault(v) => if self.vault.names.is_empty() { self.vault = *v; self.paint() },
            Msg::Found(l) => { self.found = Some(l); self.refresh("kizil:aktar") }
            Msg::Took(t) => self.took(*t),
            Msg::Picked(id, n, l) => { let p = self.proxy.clone(); std::thread::spawn(move || { let (l, big) = secici::read(&l); drop(p.send_event(Msg::Read(id, n, l, big))) }); }
            Msg::Read(id, n, l, big) => {
                if big { self.tell("Seçilen dosyalar çok büyük: bir seferde en çok 80 MB yüklenebilir") } else if l.is_empty() { self.tell("Dosya okunamadı") }
                if let Some(i) = self.index(id).filter(|_| !l.is_empty()) { self.send(i, Cmd::Files(n, l)) }
            }
            Msg::News(n, asked) => {
                let t = match &n {
                    News::Latest => Some(format!("En yeni sürümü kullanıyorsun: {}", surum::version())),
                    News::Failed(e) => Some(format!("Güncelleme yapılamadı: {e}")),
                    _ => None,
                }.filter(|_| asked);
                // Kart ilerlemeyi kendisi gösteriyorsa sol üstte ikinci kez yazılmaz
                let busy = |n: &News| matches!(n, News::Load(..) | News::Set(_));
                let mine = self.card && self.news.as_ref().is_some_and(busy);
                let step = !mine && matches!(n, News::Load(_, p) if p > 0) && matches!(self.note, Some(Note { kind: haber::Kind::Load(..), .. }));
                self.note = if mine { None } else { Note::next(self.note.take(), &n) };
                match n {
                    News::Look => {}
                    News::Latest => self.news = None,
                    n if busy(&n) => if self.news.as_ref().is_some_and(busy) { self.news = Some(n) },
                    // İndirme yarıda kaldıysa soru menüde durur, yeniden denenebilir
                    News::Failed(_) => if let Some(News::Load(v, _) | News::Set(v)) = self.news.take_if(|n| busy(n)) { self.news = Some(News::Offer(v)); self.card = false },
                    n => {
                        // Aynı haber "Sonra" dendikten sonra kendiliğinden yeniden sorulmaz
                        let same = self.news.as_ref() == Some(&n);
                        if asked || !same { self.card = true }
                        self.news = Some(n);
                    }
                }
                // Yüzde değişince yalnızca ileti çizilir
                if step { self.note_only() } else { self.paint() }
                if let Some(t) = t { self.tell(t) }
            }
            Msg::Back(id, no, e) => self.back_addon(id, no, e),
            Msg::Pack(r) => self.got_addon(r),
            Msg::Again(u) => {
                if u.starts_with("http") || crate::dosya::typed(&u).is_some() { let u = go_to(&u, store::SEARCH); self.open(&u, true, None) }
                else { self.up.again() }
                if let Some(w) = &self.win { w.set_minimized(false); w.focus_window() }
            }
        }
    }
    fn on_window(&mut self, ev: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        #[cfg(feature = "cek")]
        let Some(e) = finger(e) else { return };
        // Animasyon tıklama ya da tuşla geçilir
        if self.intro.is_some() && matches!(&e, WindowEvent::MouseInput { state: ElementState::Pressed, .. } | WindowEvent::Touch(Touch { phase: TouchPhase::Started, .. }) | WindowEvent::KeyboardInput { is_synthetic: false, .. }) {
            self.intro = None;
            return self.paint();
        }
        if let Some(p) = self.pop.as_mut().filter(|p| p.win.id() == id) {
            // Küçük penceredeki fare, ana penceredeki yerine çevrilir
            let at = p.at;
            match e {
                WindowEvent::Touch(t) => { (p.over, self.lost) = (true, None); let k = self.k; return self.touch(t, (at.x + t.location.x as f32 / k, at.y + t.location.y as f32 / k)) }
                WindowEvent::CursorMoved { position, .. } => { p.over = true; self.mouse = (at.x + position.x as f32 / self.k, at.y + position.y as f32 / self.k); return self.paint() }
                // Pencereler arası geçişte "ayrıldı" iletisi, yeni yerden sonra gelebilir
                WindowEvent::CursorLeft { .. } => { if std::mem::take(&mut p.over) { self.left = self.mouse; self.mouse = (-1.0, -1.0); self.paint() } return }
                WindowEvent::Focused(on) => { if on { self.lost = None } else if p.key { self.lost = Some(Instant::now()) } p.key = on; return }
                WindowEvent::RedrawRequested => return self.paint(),
                WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::KeyboardInput { .. } | WindowEvent::ModifiersChanged(_) | WindowEvent::Ime(_) => self.lost = None,
                _ => return,
            }
        }
        match e {
            WindowEvent::CloseRequested => { self.keep(); ev.exit() }
            WindowEvent::RedrawRequested => self.draw(ev),
            WindowEvent::Resized(_) => { if !self.tabs.is_empty() { self.fit() } self.paint() }
            // Klavye sayfaya geçti: açık adres kutusu ve menü kapanır
            WindowEvent::Focused(false) => self.lost = Some(Instant::now()),
            WindowEvent::Focused(true) => {
                self.lost = None;
                // Araç çubuğunda yazılmıyorsa klavye sayfanındır (başka programdan dönünce de)
                if let (None, None, None, None, Some(v)) = (&self.sek.naming, &self.addr, &self.menu, &self.find, self.tabs.get(self.cur).and_then(|t| t.web.as_ref())) { v.focus() }
            }
            WindowEvent::Moved(_) if self.pop.as_ref().is_some_and(|p| p.on) => { self.menu = None; if let Some(p) = &mut self.pop { p.at.w = 0.0 } self.paint() }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => { self.k = scale_factor as f32; self.icons.clear(); if !self.tabs.is_empty() { self.fit() } self.paint() }
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::CursorMoved { position, .. } => { if let Some(p) = &mut self.pop { p.over = false } self.mouse = (position.x as f32 / self.k, position.y as f32 / self.k); self.moved() }
            WindowEvent::CursorLeft { .. } => if !self.pop.as_ref().is_some_and(|p| p.on && p.over) { self.left = self.mouse; if self.held.is_none() { self.leave() } self.mouse = (-1.0, -1.0); self.paint() },
            // Fare çıktığı noktadan geri girerse Windows yeni konum bildirmez
            WindowEvent::CursorEntered { .. } if self.mouse.0 < 0.0 => self.mouse = self.left,
            WindowEvent::Touch(t) => { if let Some(p) = &mut self.pop { p.over = false } let k = self.k; self.touch(t, (t.location.x as f32 / k, t.location.y as f32 / k)) }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => self.down(button),
            WindowEvent::MouseInput { state: ElementState::Released, button, .. } => self.release(button),
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta { MouseScrollDelta::LineDelta(x, y) => (x * 60.0, y * 110.0), MouseScrollDelta::PixelDelta(p) => (p.x as f32 / self.k, p.y as f32 / self.k) };
                let high = self.size().1;
                let at = self.pane_at(self.mouse.0, self.mouse.1);
                if let Some(m) = &mut self.menu {
                    m.roll(dy < 0.0, high);
                } else if self.mods.control_key() {
                    if let Some(i) = at { self.aim(i) }
                    let z = self.tabs[self.cur].zoom * if dy > 0.0 { 1.1 } else { 1.0 / 1.1 };
                    self.zoom(z);
                } else {
                    if self.on_side(self.mouse.0, self.mouse.1) { return self.roll_side(dy) }
                    // Fare hangi sayfanın üstündeyse o kayar
                    let i = at.unwrap_or(self.cur.min(self.tabs.len() - 1));
                    let d = if self.mods.shift_key() { (dy, 0.0) } else { (dx, dy) };
                    if self.raw(i) {
                        self.tell_mouse(i, page::Act::Wheel, 0, (-d.0, -d.1), 0);
                        // Tekerleği sayfa kullanabiliyorsa önce onun kararı beklenir
                        if self.tabs[i].scene.as_ref().is_some_and(|s| s.live & 16 != 0) { return }
                    }
                    return self.turn(i, d);
                }
                self.paint();
            }
            // Yapay basış: odak gelirken basılı duran tuş (Ctrl+L'nin L'si gibi); yazı değildir
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => if event.state == ElementState::Pressed { self.key(&event) } else if self.addr.is_none() && self.find.is_none() && self.raw(self.cur) { self.tell_key(self.cur, &event, None, None) },
            WindowEvent::Ime(Ime::Commit(t)) => {
                if let Some((_, e)) = &mut self.sek.naming { e.put(&t) } else if let Some(e) = &mut self.addr { e.put(&t); self.suggest() } else if let Some((e, _)) = &mut self.find { e.put(&t) } else { let c = self.cur; self.tabs[c].typed = true; self.send(c, Cmd::Text(t)) }
                self.paint();
            }
            _ => {}
        }
    }
    fn on_idle(&mut self, ev: &ActiveEventLoop) {
        if self.again { return ev.exit() }
        self.nap();
        if self.dirty.is_some_and(|d| d <= Instant::now()) { self.keep() }
        if self.lost.is_some_and(|t| t.elapsed() > Duration::from_millis(180)) {
            self.lost = None;
            if self.webby() { (self.addr, self.menu) = (None, None); self.paint() }
            if let Some(i) = self.want.take().and_then(|id| self.index(id)).filter(|i| self.seen(*i)) { self.aim(i) }
        }
        self.hold();
        let note = self.note_step();
        let ring = if self.tabs.is_empty() { None } else { self.addons_tick() };
        web::pump();
        let flow = self.flow();
        if cfg!(target_os = "linux") && (self.tabs.iter().any(|t| t.web.is_some()) || secici::open()) {
            // Görünüm açıkken GTK olayları sık sık işlenir
            ev.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(8)));
            if let Some(t) = flow { ev.set_control_flow(ControlFlow::WaitUntil(t.min(Instant::now() + Duration::from_millis(8)))) }
            if self.live || self.slide || self.strip || self.say.is_some() { self.paint() } else if self.typing.is_some() { self.redraw() }
            return;
        }
        {
        // Hareket yokken işlemci hiç kullanılmaz
        if let (false, Some(_)) = (self.live, self.typing) {
            // Harf belirirken saniyede en çok 70 kare yeter
            let next = self.last + Duration::from_millis(14);
            let now = Instant::now();
            if next <= now { self.redraw() }
            ev.set_control_flow(ControlFlow::WaitUntil(next.max(now + Duration::from_millis(2))));
        } else if self.live || self.strip && self.say.is_some() {
            self.paint();
            ev.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(8)));
        } else if self.slide {
            self.redraw();
            ev.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(8)));
        } else if self.strip {
            // Dönen noktalara saniyede 60 kare yeter
            let (next, now) = (self.last + Duration::from_millis(16), Instant::now());
            if next <= now { self.bar_only() }
            ev.set_control_flow(ControlFlow::WaitUntil(next.max(now + Duration::from_millis(2))));
        } else if let Some((_, t)) = &self.say {
            let end = *t + Duration::from_millis(3150);
            if end <= Instant::now() { self.paint(); ev.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(16))) } else { ev.set_control_flow(ControlFlow::WaitUntil(end)) }
        } else {
            let t = [self.dirty, self.ext.next, note, self.lost.map(|t| t + Duration::from_millis(190))].into_iter().flatten().chain(ring).min();
            ev.set_control_flow(t.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }
        // Basılı tutma süresi dolunca uyanılmalı
        if self.finger.as_ref().is_some_and(|f| matches!(f.how, Use::Wait | Use::Page(_, false))) { ev.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(8))) }
        if let Some(t) = flow { ev.set_control_flow(ControlFlow::WaitUntil(match ev.control_flow() { ControlFlow::WaitUntil(u) => u.min(t), _ => t })) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stumbles() {
        let (mut l, t) = (vec![], Instant::now());
        assert!((0..8).all(|_| stumble(&mut l, t)) && !stumble(&mut l, t) && stumble(&mut l, t + Duration::from_secs(11)));
    }
    #[test]
    fn halves() {
        for (w, at) in [(1240.0, 0.5), (481.0, 0.2), (1001.0, 0.8)] {
            for left in [0.0, 52.0, 216.0] {
            let (a, b) = (half(at, left, w, 800.0, false), half(at, left, w, 800.0, true));
            assert!(a.x == left && (b.x - a.x - a.w - GAP).abs() < 0.01 && (b.x + b.w - w).abs() < 0.01 && a.y == b.y && a.y + a.h == 800.0, "{w}");
            }
        }
        assert_eq!([0.0, 0.495, 0.6, 1.0].map(clamp_split), [0.2, 0.5, 0.6, 0.8]);
    }

    #[test]
    fn address() {
        for (t, w) in [("ornek.com", "https://ornek.com/"), ("ornek.com/a b", "https://www.google.com/search?q=ornek.com%2Fa+b"), ("192.168.1.1", "http://192.168.1.1/"), ("localhost:8080/x", "http://localhost:8080/x"), ("kedi", "https://www.google.com/search?q=kedi"), ("javascript:alert(1)", "https://www.google.com/search?q=javascript%3Aalert%281%29"), ("file:///etc/passwd", "file:///etc/passwd"), ("3.14", "https://www.google.com/search?q=3.14"), ("http://a.com", "http://a.com/"), ("a@b.com", "https://www.google.com/search?q=a%40b.com")] {
            assert_eq!(go_to(t, store::SEARCH), w, "{t}");
        }
        assert_eq!(go_to("kedi", "ddg"), "https://html.duckduckgo.com/html/?q=kedi");
        assert!(risky("a.EXE") && !risky("a.pdf"));
    }
    #[test]
    fn edit() {
        let m = ModifiersState::empty();
        let mut e = Edit::new("çok güzel");
        e.put("a");
        assert_eq!(e.text(), "a");
        e.put("bir iki");
        e.key(Key::Back, ModifiersState::CONTROL);
        assert_eq!(e.text(), "abir ");
        e.key(Key::Home, m);
        e.key(Key::Del, m);
        e.key(Key::Right, ModifiersState::SHIFT);
        e.put("Ş");
        assert_eq!(e.text(), "Şir ");
    }
    #[test]
    fn fresh() {
        let at = |e: &Edit| e.fresh.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>();
        let mut e = Edit::new("ab");
        assert!(at(&e).is_empty());
        e.go(2, false);
        e.put("c");
        // Araya yazılınca sonraki harflerin hareketi onlarla kayar
        e.go(1, false);
        e.put("xy");
        assert_eq!((e.text(), at(&e)), ("axybc".into(), vec![(4, 5), (1, 3)]));
        e.key(Key::Back, ModifiersState::empty());
        assert_eq!((e.text(), at(&e)), ("axbc".into(), vec![(3, 4)]));
        e.key(Key::Home, ModifiersState::empty());
        e.key(Key::Del, ModifiersState::empty());
        assert_eq!((e.text(), at(&e)), ("xbc".into(), vec![(2, 3)]));
    }
}
