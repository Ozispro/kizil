// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
#![cfg_attr(windows, windows_subsystem = "windows")]
//! Kızıl: Rust ile yazılmış, hafif, Chromium (WebView2) tabanlı tarayıcı.
//!
//! Tek pencere, tek arayüz webview'i. Her web sekmesi, arayüzün `#content` alanının
//! üstüne yerleşen ayrı bir webview'dir ve ancak ilk kez açıldığında oluşturulur.
mod filters;
mod import;
mod net;
mod store;
mod vault;
#[cfg(windows)]
mod win;
#[cfg(target_os = "macos")]
mod mac;

use muda::{CheckMenuItem, ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};
use store::{host, resolve, unique, Library, Node, SavedTab, Session, Settings, Store, Workspace};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, ResizeDirection, Window, WindowBuilder},
};
use wry::{http::Response, NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

pub type Proxy = EventLoopProxy<Ev>;

/// Bellek dökümü (bayt)
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Usage {
    pub total: u64,
    pub engine: u64,
    /// Uzantılar ve hizmet çalışanları
    pub back: u64,
    pub backs: u32,
    pub procs: u32,
}

#[derive(Debug, Clone)]
pub enum Ev {
    Ui(String),
    Tab(u32, TabMsg),
    Key(String),
    Menu(String),
    Tick,
    #[allow(dead_code)]
    Mem(Usage, HashMap<u32, u64>),
    #[allow(dead_code)]
    Icon(u32, String, Vec<u8>),
    Icons(Vec<(String, Vec<u8>)>),
    /// Filtre listeleri derlendi (internetten mi geldi, sonuç)
    Filters(bool, Result<filters::Built, String>),
    Dl(u32, String, PathBuf),
    #[allow(dead_code)]
    DlProg(String, i64, i64),
    DlEnd(String, Option<PathBuf>, bool),
    #[allow(dead_code)]
    Ext(String, Option<String>),
    #[allow(dead_code)]
    Toast(String),
    DnsTest(Value, Result<u64, String>),
    /// Yan panelden (WhatsApp vb.) açılan bağlantı
    Open(String),
}

#[derive(Debug, Clone)]
pub enum TabMsg {
    Title(String),
    Load(bool, String),
    #[allow(dead_code)]
    Url(String, bool),
    Ipc(String),
    New(String),
    /// http adresi https'e yükseltildi
    Up(String),
    #[allow(dead_code)]
    Fail,
    #[allow(dead_code)]
    Full(bool),
    #[allow(dead_code)]
    Audio(bool),
    #[allow(dead_code)]
    Blocked,
}

/// Webview geri çağrılarının doğrudan baktığı sekme durumu.
#[derive(Default)]
pub struct Shared {
    pub block: Cell<bool>,
    pub blocked: Cell<u32>,
    pub https: Cell<bool>,
    /// https denemesi başarısız olursa dönülecek http adresi
    pub plain: RefCell<Option<String>>,
    pub http_ok: RefCell<HashSet<String>>,
}

struct Tab {
    id: u32,
    s: SavedTab,
    private: bool,
    view: Option<WebView>,
    shared: Rc<Shared>,
    loading: bool,
    audio: bool,
    dirty: bool,
    asleep: bool,
    restore_scroll: bool,
    seen: Instant,
    mem: u64,
}

struct Panel {
    view: WebView,
    seen: Instant,
    asleep: bool,
}

#[derive(serde::Serialize)]
struct Download {
    #[serde(skip)]
    tab: u32,
    url: String,
    path: PathBuf,
    /// "run" | "ok" | "fail"
    state: &'static str,
    got: i64,
    all: i64,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Box4 {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
impl Box4 {
    fn from(v: &Value) -> Option<Self> {
        let f = |k: &str| v[k].as_f64();
        Some(Self { x: f("x")?, y: f("y")?, w: f("w")?.max(1.0), h: f("h")?.max(1.0) })
    }
    fn rect(self) -> Rect {
        Rect { position: LogicalPosition::new(self.x, self.y).into(), size: LogicalSize::new(self.w, self.h).into() }
    }
}

struct App {
    window: Rc<Window>,
    px: Proxy,
    ctx: WebContext,
    ctx_app: PathBuf,
    ui: Option<WebView>,
    ui_ready: bool,
    store: Store,
    set: Settings,
    lib: Library,
    tabs: Vec<Tab>,
    active: u32,
    ws: u32,
    workspaces: Vec<Workspace>,
    closed: Vec<SavedTab>,
    downloads: Vec<Download>,
    panels: HashMap<String, Panel>,
    panel: Option<String>,
    area: Box4,
    panel_area: Option<Box4>,
    next: u32,
    full: bool,
    mem: Usage,
    vault: vault::Vault,
    napping: bool,
    sent: (String, String),
    watch_mem: bool,
    dirty_ui: bool,
    dirty_disk: bool,
    dirty_lib: bool,
    profile_ready: bool,
    /// Kural tabanlı engelleyici kurulu mu; değilse yedek yöntem kullanılır
    blocker: bool,
    building: bool,
    started: Instant,
    tried_update: bool,
    reload_after: Option<u32>,
    #[cfg(windows)]
    job: Option<win::Job>,
    dns: std::sync::Arc<net::Dns>,
    #[cfg(not(target_os = "macos"))]
    relay: Option<u16>,
    /// Yan yana gösterilen iki sekme
    split: Option<(u32, u32)>,
    quit: bool,
}

/// unix saniyesi
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `www.` atılmamış alan adı
fn full_host(u: &str) -> String {
    let a = u.split_once("://").map_or("", |x| x.1).split(['/', '?', '#']).next().unwrap_or("");
    a.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_lowercase()
}

/// Bu bilgisayar, yerel ağ ya da IP adresi: https zorlanmaz
fn is_local(u: &str) -> bool {
    let h = full_host(u);
    !h.contains('.') || h.parse::<std::net::IpAddr>().is_ok() || [".local", ".lan", ".home", ".internal", ".localhost", ".test"].iter().any(|s| h.ends_with(s))
}

fn internal(u: &str) -> bool {
    u.starts_with("kizil:")
}

fn page_title(u: &str) -> &'static str {
    match u {
        "kizil:settings" => "Ayarlar",
        "kizil:history" => "Geçmiş",
        "kizil:bookmarks" => "Yer imleri",
        "kizil:downloads" => "İndirilenler",
        "kizil:licenses" => "Lisanslar",
        "kizil:passwords" => "Şifreler",
        "kizil:import" => "Tarayıcından aktar",
        _ => "Hızlı erişim",
    }
}

/// Windows sanal tuş kodu → komut. JS `keyCode` aynı değerleri kullanır.
pub fn shortcut(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<&'static str> {
    const DIGITS: [&str; 9] = ["go:1", "go:2", "go:3", "go:4", "go:5", "go:6", "go:7", "go:8", "go:last"];
    Some(match (ctrl, shift, alt, vk) {
        (true, false, false, 0x54) | (true, false, false, 0x4E) => "new",
        (true, false, false, 0x57) => "close",
        (true, true, false, 0x54) => "reopen",
        (true, true, false, 0x4E) => "private",
        (true, false, false, 0x09) => "next",
        (true, true, false, 0x09) => "prev",
        (true, false, false, 0x31..=0x39) => DIGITS[(vk - 0x31) as usize],
        (true, false, false, 0x4C) | (false, false, true, 0x44) | (false, false, false, 0x75) => "address",
        (true, false, false, 0x20) => "tabsearch",
        (true, false, false, 0x44) => "bookmark",
        (true, false, false, 0x48) => "history",
        (true, false, false, 0x4A) => "downloads",
        (true, true, false, 0x42) => "bookmarks",
        (true, _, false, 0xBB | 0x6B) => "zoomin",
        (true, false, false, 0xBD | 0x6D) => "zoomout",
        (true, false, false, 0x30 | 0x60) => "zoomreset",
        (true, true, false, 0x53) => "snapshot",
        (false, false, false, 0x78) => "reader",
        (false, false, true, 0x25) => "back",
        (false, false, true, 0x27) => "forward",
        (false, false, false, 0x74) | (true, false, false, 0x52) => "reload",
        (false, false, false, 0x7A) => "fullscreen",
        _ => return None,
    })
}

fn mime(p: &str) -> &'static str {
    match p.rsplit('.').next().unwrap_or("") {
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => "text/html; charset=utf-8",
    }
}

fn open_path(p: &Path, reveal: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("explorer");
        if reveal {
            c.raw_arg(format!("/select,\"{}\"", p.display()));
        } else {
            c.arg(p);
        }
        let _ = c.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = std::process::Command::new("open");
        if reveal {
            c.arg("-R");
        }
        let _ = c.arg(p).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let p = if reveal { p.parent().unwrap_or(p) } else { p };
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

/// Görünen sürüm adı
const NAME: &str = concat!("Kizil V.", env!("CARGO_PKG_VERSION"));

fn data_dir() -> PathBuf {
    if let Some(d) = env::var_os("KIZIL_DATA") {
        return d.into();
    }
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = env::var_os("HOME").map(|h| Path::new(&h).join("Library/Application Support"));
    #[cfg(target_os = "linux")]
    let base = env::var_os("HOME").map(|h| Path::new(&h).join(".local/share"));
    base.unwrap_or_else(env::temp_dir).join("Kizil")
}

fn home() -> PathBuf {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}

impl App {
    fn js(&self, kind: &str, v: &Value) {
        if let (Some(ui), true) = (&self.ui, self.ui_ready) {
            let _ = ui.evaluate_script(&format!("K.on({},{})", json!(kind), v));
        }
    }
    fn toast(&self, m: &str) {
        self.js("toast", &json!(m));
    }
    fn touch(&mut self) {
        self.dirty_ui = true;
        self.dirty_disk = true;
    }
    fn tab(&mut self, id: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }
    fn cur(&mut self) -> Option<&mut Tab> {
        let id = self.active;
        self.tab(id)
    }

    // ---- webview oluşturma ----

    /// Yerleşik DNS aktarıcısını bir kez başlatır; kapı numarası açılışlar arasında aynı kalır.
    #[cfg(not(target_os = "macos"))]
    fn relay_port(&mut self) -> u16 {
        if self.relay.is_none() {
            let p = net::start(self.dns.clone(), self.set.dns == "auto", self.set.relay_port).unwrap_or(0);
            self.relay = Some(p);
            if p != 0 && p != self.set.relay_port {
                self.set.relay_port = p;
                self.store.save("settings.json", &self.set);
            }
        }
        self.relay.unwrap_or(0)
    }

    fn build_ui(&mut self) -> wry::Result<()> {
        #[cfg(windows)]
        let port = if self.set.dns != "system" && self.set.proxy.trim().is_empty() { self.relay_port() } else { 0 };
        let (px, dir) = (self.px.clone(), self.ctx_app.clone());
        let icons = rusqlite::Connection::open_with_flags(dir.join("history.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok().map(std::sync::Mutex::new);
        let b = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_id("ui")
            .with_background_color((14, 11, 18, 255))
            .with_custom_protocol("kizil".into(), move |_, r| {
                let p = r.uri().path();
                let body: Vec<u8> = match p {
                    "/" | "/index.html" => include_str!("../ui/index.html").replace("__SURUM__", NAME).into_bytes(),
                    "/app.js" => include_bytes!("../ui/app.js").to_vec(),
                    "/style.css" => include_bytes!("../ui/style.css").to_vec(),
                    "/logo.svg" => include_bytes!("../assets/logo.svg").to_vec(),
                    "/wallpaper" => fs::read(dir.join("wallpaper")).unwrap_or_default(),
                    _ if p.starts_with("/icon/") => {
                        let b = icons.as_ref().and_then(|db| db.lock().ok()?.prepare_cached("SELECT png FROM icons WHERE host=?1").ok()?.query_row([&p[6..]], |r| r.get::<_, Vec<u8>>(0)).ok());
                        return match b {
                            Some(b) => Response::builder().header("Content-Type", "image/png").header("Cache-Control", "max-age=86400").body(b.into()).unwrap(),
                            None => Response::builder().status(404).header("Cache-Control", "no-store").body(Vec::new().into()).unwrap(),
                        };
                    }
                    _ => return Response::builder().status(404).body(Vec::new().into()).unwrap(),
                };
                let r = Response::builder();
                let r = if p == "/wallpaper" { r.header("Cache-Control", "no-store") } else { r.header("Content-Type", mime(if p == "/" { "x.html" } else { p })) };
                r.body(body.into()).unwrap()
            })
            .with_url("kizil://localhost/")
            // Arayüz webview'i hiçbir zaman web sayfası açamaz
            .with_navigation_handler(|u| u.starts_with("kizil://localhost") || u.starts_with("http://kizil.localhost"))
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |r| {
                let _ = px.send_event(Ev::Ui(r.into_body()));
            });
        #[cfg(windows)]
        let b = {
            use wry::WebViewBuilderExtWindows;
            let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI,SpareRendererForSitePerProcess --process-per-site --enable-smooth-scrolling --no-pings --force-webrtc-ip-handling-policy=default_public_interface_only");
            let p = self.set.proxy.trim();
            if !p.is_empty() && !p.contains(char::is_whitespace) && !p.contains('"') {
                args += &format!(" --proxy-server={p}");
            } else if self.set.dns != "system" {
                // Kullanıcının kendi vekili yoksa bağlantılar yerleşik DNS'ten geçer
                if port != 0 {
                    args += &format!(" --proxy-server=socks5://127.0.0.1:{port}");
                }
            }
            b.with_additional_browser_args(args).with_browser_accelerator_keys(false).with_default_context_menus(false).with_browser_extensions_enabled(true)
        };
        #[cfg(not(windows))]
        let b = b.with_devtools(true);
        let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        self.ui = Some(attach(b.with_bounds(Box4 { x: 0.0, y: 0.0, w: s.width, h: s.height }.rect()), &self.window)?);
        Ok(())
    }

    fn builder(&mut self, private: bool, id: u32) -> WebViewBuilder<'_> {
        let (px, px2) = (self.px.clone(), self.px.clone());
        let dir = self.download_dir();
        #[cfg(windows)]
        let env = self.ui.as_ref().map(|u| wry::WebViewExtWindows::environment(u));
        #[cfg(target_os = "linux")]
        let port = self.relay_port();
        let b = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_incognito(private)
            .with_visible(false)
            .with_focused(false)
            .with_devtools(true)
            .with_clipboard(true)
            .with_download_started_handler(move |url, path| {
                let name = path.file_name().map(|n| n.to_owned()).unwrap_or_else(|| "indirilen".into());
                let _ = fs::create_dir_all(&dir);
                *path = unique(&dir.join(name));
                let _ = px.send_event(Ev::Dl(id, url, path.clone()));
                true
            })
            .with_download_completed_handler(move |url, path, ok| {
                let _ = px2.send_event(Ev::DlEnd(url, path, ok));
            });
        #[cfg(target_os = "linux")]
        let b = b.with_proxy_config(wry::ProxyConfig::Socks5(wry::ProxyEndpoint { host: "127.0.0.1".into(), port: port.to_string() }));
        #[cfg(windows)]
        let b = {
            use wry::WebViewBuilderExtWindows;
            match env {
                Some(e) => b.with_environment(e),
                None => b,
            }
        };
        b
    }

    fn download_dir(&self) -> PathBuf {
        if self.set.download_dir.is_empty() { home().join("Downloads") } else { PathBuf::from(&self.set.download_dir) }
    }

    fn create(&mut self, id: u32) {
        let Some(t) = self.tab(id) else { return };
        if t.view.is_some() || internal(&t.s.url) {
            return;
        }
        let (url, private, sh) = (t.s.url.clone(), t.private, t.shared.clone());
        let yt = self.set.adblock && !self.set.adblock_off.iter().any(|h| h == "youtube.com");
        sh.https.set(self.set.https_first && cfg!(windows));
        let nav = (sh.clone(), self.px.clone());
        let cfg = json!({"yt": yt, "gestures": self.set.gestures, "keys": cfg!(not(windows)), "mac": cfg!(target_os = "macos")});
        let script = include_str!("../assets/inject.js").replace("__CFG__", &cfg.to_string());
        let (area, window) = (self.area, self.window.clone());
        let (p1, p2, p3, p4) = (self.px.clone(), self.px.clone(), self.px.clone(), self.px.clone());
        let b = self
            .builder(private, id)
            .with_bounds(area.rect())
            .with_initialization_script_for_main_only(script, true)
            .with_url(&url)
            .with_ipc_handler(move |r| {
                let _ = p1.send_event(Ev::Tab(id, TabMsg::Ipc(r.into_body())));
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p2.send_event(Ev::Tab(id, TabMsg::Title(t)));
            })
            .with_on_page_load_handler(move |e, u| {
                let _ = p3.send_event(Ev::Tab(id, TabMsg::Load(matches!(e, PageLoadEvent::Started), u)));
            })
            .with_navigation_handler(move |u| {
                let (sh, px) = &nav;
                if !sh.https.get() || !u.starts_with("http://") || is_local(&u) || sh.http_ok.borrow().contains(&host(&u)) {
                    return true;
                }
                // https sürümü bizi http'ye geri yönlendirdiyse döngüye girme
                if sh.plain.borrow().as_ref().is_some_and(|p| host(p) == host(&u)) {
                    sh.http_ok.borrow_mut().insert(host(&u));
                    return true;
                }
                *sh.plain.borrow_mut() = Some(u.clone());
                let _ = px.send_event(Ev::Tab(id, TabMsg::Up(u.replacen("http://", "https://", 1))));
                false
            })
            .with_new_window_req_handler(move |u, f| {
                // Boyut isteyenler gerçek açılır penceredir (ör. "Google ile giriş"); açan sayfayla bağı kopmamalı
                if f.size.is_some() {
                    return NewWindowResponse::Allow;
                }
                let _ = p4.send_event(Ev::Tab(id, TabMsg::New(u)));
                NewWindowResponse::Deny
            });
        let v = match attach(b, &window) {
            Ok(v) => v,
            Err(e) => return self.toast(&format!("Sekme açılamadı: {e}")),
        };
        #[cfg(windows)]
        {
            win::clip(&v);
            if let Err(e) = win::setup_tab(&v, id, &sh, &self.px, &self.set.adblock_extra, private || !self.blocker) {
                self.toast(&format!("Bazı özellikler bu WebView2 sürümünde yok: {}", e.message()));
            }
            if private {
                win::color_scheme(&v, &self.set.theme);
                win::tracking(&v, &self.set.tracking);
            }
            if self.set.net_limit > 0 {
                win::net_limit(&v, self.set.net_limit);
            }
            if self.set.force_dark {
                win::force_dark(&v, true);
            }
        }
        #[cfg(target_os = "macos")]
        mac::block(&v, self.set.adblock && !self.set.adblock_off.contains(&host(&url)));
        let _ = &sh;
        let Some(t) = self.tab(id) else { return };
        #[cfg(windows)]
        if t.s.muted {
            win::mute(&v, true);
        }
        t.restore_scroll = t.s.scroll > 0.0;
        t.view = Some(v);
        t.loading = true;
        t.asleep = false;
        self.apply_site(id);
    }

    /// Profil düzeyindeki ayarlar (uzantılar, izinler, tema); arayüz webview'i üzerinden bir kez uygulanır.
    fn prepare_profile(&mut self) {
        if self.profile_ready {
            return;
        }
        self.profile_ready = true;
        #[cfg(windows)]
        if let Some(v) = &self.ui {
            win::color_scheme(v, &self.set.theme);
            win::tracking(v, &self.set.tracking);
            win::permissions(v, &self.set.permissions);
            // Uzantılar profilde kalıcıdır: liste değişmediyse yeniden kurma
            let dirs = self.ext_dirs();
            let mut names: Vec<_> = dirs.iter().map(|d| d.file_name().unwrap_or_default().to_string_lossy().to_string()).collect();
            names.sort();
            if names != self.set.ext_loaded {
                dirs.iter().for_each(|d| win::add_extension(v, d, &self.px));
                self.set.ext_loaded = names;
                self.save_settings();
            }
        }
    }

    // ---- reklam engelleyici ----

    fn blocker_dir(&self) -> PathBuf {
        self.store.dir.join("blocker")
    }

    /// Listeleri arka planda derler. `online`: en güncel hâllerini indirir.
    fn build_filters(&mut self, online: bool) {
        if self.building {
            return;
        }
        self.building = true;
        let (px, dir, db, dns) = (self.px.clone(), self.blocker_dir(), self.store.dir.join("history.db"), self.dns.clone());
        std::thread::spawn(move || {
            let work = || -> Result<filters::Built, String> {
                let db = rusqlite::Connection::open(db).map_err(|e| e.to_string())?;
                let _ = db.busy_timeout(Duration::from_secs(10));
                let (text, bad) = if online {
                    let get = |l: &str| net::fetch(&dns, &filters::url(l), 12 << 20).map(|b| String::from_utf8_lossy(&b).into_owned());
                    let mut t = String::new();
                    for l in filters::LISTS {
                        t += &get(l)?;
                        t.push('\n');
                    }
                    (t, get(filters::MALWARE)?)
                } else {
                    let all = filters::bundled();
                    let (a, b) = all.split_once("!#kotu\n").ok_or("paket bozuk")?;
                    (a.to_string(), b.to_string())
                };
                filters::build(&text, &bad, &dir, &db)
            };
            let _ = px.send_event(Ev::Filters(online, work()));
        });
    }

    /// Ayarlar değiştiyse uzantıyı yeniden yazar ve motora yükler.
    fn install_blocker(&mut self) {
        let dir = self.blocker_dir();
        if self.building || !dir.join("rules.json").is_file() {
            return;
        }
        // Ad, içeriğin parmak izini taşır; aynıysa yeniden kurulmaz
        let mut key = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&(&self.set.adblock_off, self.set.clean_links, self.set.filters_at), &mut key);
        let ver = format!("{:x}", std::hash::Hasher::finish(&key) as u32);
        if filters::write_extension(&dir, &ver, &self.set.adblock_off, self.set.clean_links).is_ok() {
            #[cfg(target_os = "macos")]
            mac::compile(&dir.join("webkit.json"), &ver, &self.px);
            #[cfg(windows)]
            if let Some(v) = &self.ui {
                win::install_blocker(v, &dir, &format!("{} {ver}", filters::NAME), self.set.adblock, &self.px);
            }
        }
    }

    fn filters_done(&mut self, online: bool, r: Result<filters::Built, String>) {
        self.building = false;
        match r {
            Ok(b) => {
                self.set.filters_at = now();
                self.set.filters_rules = b.rules as u32;
                self.set.filters_app = env!("CARGO_PKG_VERSION").into();
                self.save_settings();
                self.install_blocker();
                if online {
                    self.toast(&format!("Filtre listeleri güncel: {} kural", b.rules));
                }
            }
            Err(e) if online => self.toast(&format!("Filtreler güncellenemedi: {e}")),
            Err(e) => self.toast(&format!("Reklam engelleyici hazırlanamadı: {e}")),
        }
    }

    /// Reklamın boş kalan yerlerini gizler.
    fn hide_ads(&self, id: u32) {
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        if let (Some(v), true) = (&t.view, t.shared.block.get()) {
            let sel = filters::selectors(&self.store.db, &full_host(&t.s.url));
            if !sel.is_empty() {
                let _ = v.evaluate_script(&filters::hide_script(&sel));
            }
        }
    }

    fn ext_dirs(&self) -> Vec<PathBuf> {
        fs::read_dir(self.store.dir.join("extensions")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("manifest.json").is_file()).collect()
    }

    /// Siteye özgü yakınlaştırma ve reklam engelleme durumunu uygular.
    fn apply_site(&mut self, id: u32) {
        let set = &self.set;
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let h = host(&t.s.url);
        t.shared.block.set(set.adblock && !set.adblock_off.contains(&h));
        if let Some(v) = &t.view {
            let _ = v.zoom(set.zoom.get(&h).copied().unwrap_or(set.default_zoom));
        }
    }

    // ---- sekmeler ----

    fn tidy(&self, u: &str) -> String {
        if self.set.clean_links { store::clean(u) } else { u.into() }
    }

    fn open(&mut self, url: &str, front: bool, private: bool, after: Option<u32>) -> u32 {
        let url = &*self.tidy(url);
        self.next += 1;
        let id = self.next;
        let s = SavedTab {
            url: url.into(),
            title: if internal(url) { page_title(url).into() } else { url.into() },
            ws: self.ws,
            ..Default::default()
        };
        let t = self.wrap(id, s, private);
        let at = after.and_then(|a| self.tabs.iter().position(|t| t.id == a)).map_or(self.tabs.len(), |i| i + 1);
        self.tabs.insert(at, t);
        if front {
            self.activate(id);
        } else {
            // Bağlantı arka planda da yüklensin
            self.create(id);
        }
        self.touch();
        id
    }

    fn wrap(&self, id: u32, s: SavedTab, private: bool) -> Tab {
        Tab { id, s, private, view: None, shared: Rc::default(), loading: false, audio: false, dirty: false, asleep: false, restore_scroll: false, seen: Instant::now(), mem: 0 }
    }

    /// Ayarlar, geçmiş gibi sayfalar: açıksa ona geçer.
    fn open_page(&mut self, url: &str) {
        let ws = self.ws;
        match self.tabs.iter().find(|t| t.s.url == url && (t.s.ws == ws || t.s.pinned)).map(|t| t.id) {
            Some(id) if url != "kizil:start" => self.activate(id),
            _ => {
                self.open(url, true, false, None);
            }
        }
    }

    fn activate(&mut self, id: u32) {
        if self.tab(id).is_none() {
            return;
        }
        if self.active != id {
            if let Some(t) = self.cur() {
                t.seen = Instant::now();
            }
        }
        self.active = id;
        let show = self.on_screen();
        for t in self.tabs.iter().filter(|t| !show.contains(&t.id)) {
            if let Some(v) = &t.view {
                let _ = v.set_visible(false);
                #[cfg(windows)]
                if self.set.mem_mode != "keep" && !t.asleep {
                    win::low(v);
                }
            }
        }
        let ws = self.ws;
        if let Some(t) = self.tab(id) {
            t.seen = Instant::now();
            let w = t.s.ws;
            if w != ws && !t.s.pinned {
                self.ws = w;
            }
        }
        show.iter().for_each(|i| self.create(*i));
        self.place();
        for t in self.tabs.iter_mut().filter(|t| show.contains(&t.id)) {
            if let Some(v) = &t.view {
                #[cfg(windows)]
                win::resume(v);
                let _ = v.set_visible(true);
                t.asleep = false;
                t.seen = Instant::now();
            }
        }
        if let Some(v) = self.cur().and_then(|t| t.view.as_ref()) {
            let _ = v.focus();
        } else if let Some(ui) = &self.ui {
            let _ = ui.focus();
        }
        self.touch();
    }

    /// Şu an ekranda olması gereken sekmeler (bölünmüş ekranda iki tane).
    fn on_screen(&self) -> Vec<u32> {
        let web = |i: u32| self.tabs.iter().any(|t| t.id == i && !internal(&t.s.url));
        match self.split {
            Some((a, b)) if (a == self.active || b == self.active) && web(a) && web(b) => vec![a, b],
            _ => vec![self.active],
        }
    }

    fn place(&mut self) {
        let mut a = self.area;
        if self.full {
            let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
            a = Box4 { x: 0.0, y: 0.0, w: s.width, h: s.height };
        }
        // GTK, taşan alt öğe için pencereyi büyütür; Windows'ta kayan sayfa pencerenin altından taşabilir
        #[cfg(target_os = "linux")]
        {
            let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
            a.h = a.h.min(s.height - a.y).max(1.0);
        }
        let show = self.on_screen();
        let halves = if self.full || show.len() < 2 { 1.0 } else { 2.0 };
        for (n, id) in show.iter().enumerate() {
            let mut b = a;
            if halves > 1.0 {
                b.w = ((a.w - 4.0) / 2.0).max(1.0);
                b.x += n as f64 * (b.w + 4.0);
            }
            let hide = self.full && *id != self.active;
            if let Some(v) = self.tab(*id).and_then(|t| t.view.as_ref()) {
                let _ = v.set_bounds(b.rect());
                if show.len() > 1 {
                    let _ = v.set_visible(!hide);
                }
            }
        }
        if let (Some(p), Some(r)) = (self.panel.as_ref().and_then(|p| self.panels.get(p)), self.panel_area) {
            let _ = p.view.set_bounds(r.rect());
            let _ = p.view.set_visible(!self.full);
        }
    }

    fn visible(&self) -> Vec<u32> {
        let mut v: Vec<_> = self.tabs.iter().filter(|t| t.s.pinned || t.s.ws == self.ws).collect();
        v.sort_by_key(|t| !t.s.pinned);
        v.iter().map(|t| t.id).collect()
    }

    fn close(&mut self, id: u32) {
        let vis = self.visible();
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let t = self.tabs.remove(i);
        if self.split.is_some_and(|(a, b)| a == id || b == id) {
            self.split = None;
        }
        if !t.private && !internal(&t.s.url) {
            self.closed.push(t.s.clone());
            if self.closed.len() > 30 {
                self.closed.remove(0);
            }
        }
        if self.active == id {
            let p = vis.iter().position(|x| *x == id).unwrap_or(0);
            let next = vis.get(p + 1).or_else(|| p.checked_sub(1).and_then(|p| vis.get(p))).copied();
            match next {
                Some(n) => self.activate(n),
                None => {
                    self.open("kizil:start", true, false, None);
                }
            }
        }
        self.touch();
    }

    fn reopen(&mut self) {
        let Some(mut s) = self.closed.pop() else { return };
        s.ws = self.ws;
        self.next += 1;
        let id = self.next;
        self.tabs.push(self.wrap(id, s, false));
        self.activate(id);
    }

    fn go(&mut self, id: u32, url: &str) {
        let url = self.tidy(&resolve(url, &self.set.search_url));
        let front = self.active == id;
        let Some(t) = self.tab(id) else { return };
        t.s.scroll = 0.0;
        t.restore_scroll = false;
        t.s.url = url.clone();
        t.s.icon.clear();
        if internal(&url) {
            t.view = None;
            t.loading = false;
            t.s.title = page_title(&url).into();
        } else if let Some(v) = &t.view {
            t.loading = true;
            let _ = v.load_url(&url);
        }
        if front {
            self.activate(id);
        }
        self.touch();
    }

    /// Webview'i tamamen kapatır; sekme listede kalır, tıklanınca aynı yerden yeniden yüklenir.
    fn discard(&mut self, id: u32) {
        if self.on_screen().contains(&id) {
            return;
        }
        if let Some(t) = self.tab(id) {
            t.view = None;
            t.asleep = true;
            t.audio = false;
            t.loading = false;
            t.mem = 0;
            self.dirty_ui = true;
        }
    }

    fn zoom(&mut self, dir: i32) {
        const STEPS: [f64; 14] = [0.3, 0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
        let Some(h) = self.cur().map(|t| host(&t.s.url)).filter(|h| !h.is_empty()) else { return };
        let z = self.set.zoom.get(&h).copied().unwrap_or(self.set.default_zoom);
        let n = match dir {
            1 => STEPS.iter().find(|s| **s > z + 0.01).copied().unwrap_or(3.0),
            -1 => STEPS.iter().rev().find(|s| **s < z - 0.01).copied().unwrap_or(0.3),
            _ => self.set.default_zoom,
        };
        if n == self.set.default_zoom {
            self.set.zoom.remove(&h);
        } else {
            self.set.zoom.insert(h.clone(), n);
        }
        let same: Vec<_> = self.tabs.iter().filter(|t| host(&t.s.url) == h).map(|t| t.id).collect();
        same.into_iter().for_each(|id| self.apply_site(id));
        self.toast(&format!("Yakınlaştırma %{}", (n * 100.0).round()));
        self.save_settings();
    }

    fn save_settings(&mut self) {
        self.store.save("settings.json", &self.set);
        self.dirty_ui = true;
    }

    // ---- yan panel uygulamaları ----

    fn toggle_panel(&mut self, url: Option<String>) {
        if let Some(p) = self.panel.take().and_then(|p| self.panels.get_mut(&p)) {
            let _ = p.view.set_visible(false);
            p.seen = Instant::now();
        }
        self.panel_area = None;
        let Some(url) = url else { return };
        if !self.panels.contains_key(&url) {
            let (px, window) = (self.px.clone(), self.window.clone());
            let b = self.builder(false, 0).with_bounds(Box4 { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }.rect()).with_url(&url).with_new_window_req_handler(move |u, _| {
                let _ = px.send_event(Ev::Open(u));
                NewWindowResponse::Deny
            });
            match attach(b, &window) {
                Ok(view) => {
                    #[cfg(windows)]
                    {
                        win::clip(&view);
                    }
                    self.panels.insert(url.clone(), Panel { view, seen: Instant::now(), asleep: false });
                }
                Err(e) => return self.toast(&format!("Panel açılamadı: {e}")),
            }
        }
        if let Some(p) = self.panels.get_mut(&url) {
            #[cfg(windows)]
            if p.asleep {
                win::resume(&p.view);
            }
            p.asleep = false;
        }
        self.panel = Some(url);
    }

    // ---- komutlar ----

    fn command(&mut self, c: &str) {
        let (name, arg) = c.split_once(':').unwrap_or((c, ""));
        let id = arg.parse::<u32>().unwrap_or(self.active);
        match name {
            "new" => {
                self.open("kizil:start", true, false, None);
                self.focus_ui("address");
            }
            "private" => {
                self.open("kizil:start", true, true, None);
                self.focus_ui("address");
            }
            "close" => self.close(id),
            "reopen" => self.reopen(),
            "next" | "prev" | "go" => {
                let v = self.visible();
                let i = v.iter().position(|x| *x == self.active).unwrap_or(0);
                let n = match (name, arg) {
                    ("next", _) => (i + 1) % v.len().max(1),
                    ("prev", _) => (i + v.len().max(1) - 1) % v.len().max(1),
                    (_, "last") => v.len().saturating_sub(1),
                    _ => arg.parse::<usize>().unwrap_or(1) - 1,
                };
                if let Some(id) = v.get(n).copied() {
                    self.activate(id);
                }
            }
            "address" | "tabsearch" => self.focus_ui(name),
            "bookmark" => self.toggle_mark(),
            "history" | "downloads" | "bookmarks" | "settings" | "import" | "passwords" => self.open_page(&format!("kizil:{name}")),
            "zoomin" => self.zoom(1),
            "zoomout" => self.zoom(-1),
            "zoomreset" => self.zoom(0),
            "back" | "forward" | "reload" | "print" | "devtools" | "stop" | "pip" | "snapshot" => self.page_action(name),
            "fullscreen" => {
                let on = !self.full;
                self.set_full(on);
            }
            "forcedark" => {
                self.set.force_dark ^= true;
                self.apply_dark();
                self.save_settings();
            }
            "split" => {
                self.split = match self.split {
                    Some((a, b)) if a == id || b == id => None,
                    _ if id != self.active => Some((self.active, id)),
                    _ => None,
                };
                let a = self.active;
                self.activate(a);
                if self.split.is_some() && self.on_screen().len() < 2 {
                    self.split = None;
                    self.toast("Yan yana göstermek için iki sekmede de web sayfası açık olmalı");
                }
            }
            "translate" => {
                if let Some(u) = self.cur().map(|t| t.s.url.clone()).filter(|u| import::web(u)) {
                    self.open(&format!("https://translate.google.com/translate?sl=auto&tl=tr&u={}", store::encode(&u)), true, false, Some(self.active));
                }
            }
            "fill" => {
                let Some(u) = self.cur().and_then(|t| t.view.as_ref()).and_then(|v| v.url().ok()) else { return };
                let names = self.vault.names.get(&host(&u)).cloned().unwrap_or_default();
                if arg.is_empty() && names.len() > 1 {
                    let m = Menu::new();
                    for (n, x) in names.iter().enumerate() {
                        let _ = m.append(&MenuItem::with_id(format!("fill:{n}"), x.replace('&', "&&"), true, None));
                    }
                    let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
                    return self.popup(&m, s.width - 260.0, 82.0);
                }
                match self.vault.get(&u, arg.parse().unwrap_or(0)) {
                    Some(l) => {
                        if let Some(v) = self.cur().and_then(|t| t.view.as_ref()) {
                            let _ = v.focus();
                            let _ = v.evaluate_script(&vault::script(&l));
                        }
                    }
                    None => self.toast("Bu sayfa için kayıtlı giriş yok ya da bağlantı güvenli değil"),
                }
            }
            "reader" => {
                if let Some(v) = self.cur().and_then(|t| t.view.as_ref()) {
                    let _ = v.evaluate_script(include_str!("../assets/reader.js"));
                }
            }
            "speed" => {
                if let (Some(v), Ok(x)) = (self.cur().and_then(|t| t.view.as_ref()), arg.parse::<f64>()) {
                    let _ = v.evaluate_script(&format!("document.querySelectorAll('video,audio').forEach(v=>v.playbackRate={x})"));
                }
            }
            "adsite" => {
                let Some(h) = self.cur().map(|t| host(&t.s.url)).filter(|h| !h.is_empty()) else { return };
                match self.set.adblock_off.iter().position(|x| *x == h) {
                    Some(i) => drop(self.set.adblock_off.remove(i)),
                    None => self.set.adblock_off.push(h),
                }
                let a = self.active;
                self.apply_site(a);
                self.save_settings();
                self.reload_after = Some(a);
                self.install_blocker();
                if !self.blocker {
                    self.fresh(a);
                }
            }
            "duplicate" => {
                if let Some((u, p)) = self.tab(id).map(|t| (t.s.url.clone(), t.private)) {
                    self.open(&u, true, p, Some(id));
                }
            }
            "pin" => {
                let ws = self.ws;
                if let Some(t) = self.tab(id) {
                    t.s.pinned ^= true;
                    t.s.ws = ws;
                }
                self.touch();
            }
            "mute" => {
                if let Some(t) = self.tab(id) {
                    t.s.muted ^= true;
                    #[cfg(windows)]
                    if let Some(v) = &t.view {
                        win::mute(v, t.s.muted);
                    }
                }
                self.touch();
            }
            "sleep" => self.discard(id),
            "sleepall" => {
                let ids: Vec<_> = self.tabs.iter().filter(|t| t.view.is_some() && !t.audio && !t.dirty).map(|t| t.id).collect();
                ids.into_iter().for_each(|i| self.discard(i));
                self.panels.retain(|k, _| Some(k) == self.panel.as_ref());
                self.toast("Arka plandaki sekmeler bellekten atıldı");
            }
            "others" => {
                let v: Vec<_> = self.visible().into_iter().filter(|x| *x != id).collect();
                for x in v {
                    if self.tab(x).is_some_and(|t| !t.s.pinned) {
                        self.close(x);
                    }
                }
                self.activate(id);
            }
            "move" => {
                // move:<sekme>-<çalışma alanı>
                if let Some((a, b)) = arg.split_once('-') {
                    if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                        let was = self.active == a;
                        if let Some(t) = self.tab(a) {
                            t.s.ws = b;
                            t.s.pinned = false;
                        }
                        if was {
                            self.activate(a);
                        }
                        self.touch();
                    }
                }
            }
            "quit" => self.quit = true,
            _ => {}
        }
    }

    /// Sekmeyi yeni ayarlarla baştan yükler.
    fn fresh(&mut self, id: u32) {
        if let Some(t) = self.tab(id) {
            t.view = None;
        }
        if self.active == id {
            self.activate(id);
        }
    }

    fn focus_ui(&self, what: &str) {
        if let Some(u) = &self.ui {
            let _ = u.focus();
        }
        self.js("focus", &json!(what));
    }

    fn page_action(&mut self, a: &str) {
        #[cfg(windows)]
        let (px, dir) = (self.px.clone(), home().join("Pictures").join("Kizil"));
        let Some(t) = self.cur() else { return };
        let Some(v) = &t.view else { return };
        match a {
            "back" => drop(v.go_back()),
            "forward" => drop(v.go_forward()),
            "reload" => {
                t.shared.blocked.set(0);
                drop(v.reload())
            }
            "stop" => drop(v.evaluate_script("window.stop()")),
            "print" => drop(v.print()),
            "devtools" => v.open_devtools(),
            "pip" => {
                #[allow(unused)]
                let js = "(()=>{if(document.pictureInPictureElement)return document.exitPictureInPicture();const v=[...document.querySelectorAll('video')].sort((a,b)=>b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight)[0];if(v){v.disablePictureInPicture=false;return v.requestPictureInPicture()}})()";
                #[cfg(windows)]
                win::cdp(v, "Runtime.evaluate", &json!({"expression": js, "userGesture": true}).to_string());
            }
            "snapshot" => {
                #[cfg(windows)]
                {
                    let _ = fs::create_dir_all(&dir);
                    win::snapshot(v, &unique(&dir.join("ekran.png")), &px);
                }
            }
            _ => {}
        }
    }

    fn apply_dark(&self) {
        #[cfg(windows)]
        self.tabs.iter().filter_map(|t| t.view.as_ref()).for_each(|v| win::force_dark(v, self.set.force_dark));
    }

    fn set_full(&mut self, on: bool) {
        self.full = on;
        self.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        self.place();
        self.dirty_ui = true;
    }

    fn toggle_mark(&mut self) {
        let Some((u, n)) = self.cur().filter(|t| !internal(&t.s.url)).map(|t| (t.s.url.clone(), t.s.title.clone())) else { return };
        let mut ids = vec![];
        store::walk(&self.lib.marks, &mut |x| {
            if x.url.as_deref() == Some(&u) {
                ids.push(x.id)
            }
        });
        if ids.is_empty() {
            self.lib.marks[0].children.push(Node { name: n, url: Some(u), ..Default::default() });
            self.toast("Yer imlerine eklendi");
        } else {
            ids.into_iter().for_each(|i| drop(store::remove(&mut self.lib.marks, i)));
            self.toast("Yer iminden çıkarıldı");
        }
        self.save_lib();
    }

    fn save_lib(&mut self) {
        self.lib.normalize();
        self.store.save("bookmarks.json", &self.lib);
        self.dirty_lib = true;
        self.dirty_ui = true;
    }

    fn popup(&self, m: &Menu, x: f64, y: f64) {
        let pos = Some(muda::dpi::Position::Logical(muda::dpi::LogicalPosition::new(x, y)));
        #[cfg(windows)]
        unsafe {
            use tao::platform::windows::WindowExtWindows;
            m.show_context_menu_for_hwnd(self.window.hwnd(), pos);
        }
        #[cfg(target_os = "macos")]
        unsafe {
            use tao::platform::macos::WindowExtMacOS;
            m.show_context_menu_for_nsview(self.window.ns_view(), pos);
        }
        #[cfg(target_os = "linux")]
        {
            use tao::platform::unix::WindowExtUnix;
            m.show_context_menu_for_gtk_window(self.window.gtk_window().as_ref(), pos);
        }
    }

    fn tab_menu(&mut self, id: u32, x: f64, y: f64) {
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let i = |c: String, s: &str, on: bool| MenuItem::with_id(c, s, on, None);
        let m = Menu::new();
        let web = !internal(&t.s.url);
        let mv = Submenu::new("Çalışma alanına taşı", self.workspaces.len() > 1);
        for w in &self.workspaces {
            let _ = mv.append(&i(format!("move:{id}-{}", w.id), &format!("{} {}", w.icon, w.name), w.id != t.s.ws));
        }
        let _ = m.append_items(&[
            &i(format!("duplicate:{id}"), "Sekmeyi çoğalt", true),
            &i(format!("pin:{id}"), if t.s.pinned { "Sabitlemeyi kaldır" } else { "Sekmeyi sabitle" }, true),
            &i(format!("mute:{id}"), if t.s.muted { "Sesi aç" } else { "Sesi kapat" }, web),
            &i(format!("sleep:{id}"), "Bellekten at", web && id != self.active && t.view.is_some()),
            &i(format!("split:{id}"), if self.split.is_some_and(|(a, b)| a == id || b == id) { "Yan yana görünümü kapat" } else { "Açık sekmeyle yan yana göster" }, web && (id != self.active || self.split.is_some())),
            &mv,
            &PredefinedMenuItem::separator(),
            &i(format!("close:{id}"), "Kapat", true),
            &i(format!("others:{id}"), "Diğerlerini kapat", true),
            &i("reopen".into(), "Son kapatılanı aç", !self.closed.is_empty()),
        ]);
        self.popup(&m, x, y);
    }

    fn main_menu(&mut self, x: f64, y: f64) {
        let (dark, web, h) = {
            let t = self.tabs.iter().find(|t| t.id == self.active);
            (self.set.force_dark, t.is_some_and(|t| t.view.is_some()), t.map(|t| host(&t.s.url)).unwrap_or_default())
        };
        let i = |c: &str, s: &str, k: &str, on: bool| MenuItem::with_id(c, if k.is_empty() { s.to_string() } else { format!("{s}\t{k}") }, on, None);
        let z = Submenu::new("Yakınlaştırma", web);
        let _ = z.append_items(&[&i("zoomin", "Yakınlaştır", "Ctrl +", true), &i("zoomout", "Uzaklaştır", "Ctrl -", true), &i("zoomreset", "Sıfırla", "Ctrl 0", true)]);
        let sp = Submenu::new("Video hızı", web);
        for x in ["0.5", "0.75", "1", "1.25", "1.5", "1.75", "2", "3"] {
            let _ = sp.append(&i(&format!("speed:{x}"), &format!("{}x", x.replace('.', ",")), "", true));
        }
        let m = Menu::new();
        let sep = PredefinedMenuItem::separator;
        let _ = m.append_items(&[
            &i("new", "Yeni sekme", "Ctrl T", true),
            &i("private", "Yeni gizli sekme", "Ctrl Shift N", true),
            &i("reopen", "Son kapatılanı aç", "Ctrl Shift T", !self.closed.is_empty()),
            &sep(),
            &i("history", "Geçmiş", "Ctrl H", true),
            &i("downloads", "İndirilenler", "Ctrl J", true),
            &i("bookmarks", "Yer imleri", "Ctrl Shift B", true),
            &i("import", "Tarayıcından aktar", "", true),
            &sep(),
            &z,
            &CheckMenuItem::with_id("forcedark", "Sayfaları koyu göster", true, dark, None),
            &CheckMenuItem::with_id("adsite", "Bu sitede reklam engelle", self.set.adblock && !h.is_empty(), !self.set.adblock_off.contains(&h), None),
            &i("reader", "Okuma modu", "F9", web),
            &i("translate", "Türkçeye çevir (Google)", "", web && !h.is_empty()),
            &sp,
            &i("pip", "Videoyu ayır", "", web),
            &i("snapshot", "Ekran görüntüsü al", "Ctrl Shift S", web),
            &i("print", "Yazdır", "Ctrl P", web),
            &i("devtools", "Geliştirici araçları", "F12", web),
            &sep(),
            &i("sleepall", "Belleği boşalt", "", true),
            &i("settings", "Ayarlar", "", true),
            &i("quit", "Çıkış", "", true),
        ]);
        self.popup(&m, x, y);
    }

    // ---- arayüzden gelen istekler ----

    fn ui(&mut self, s: &str) {
        let Ok(m) = serde_json::from_str::<Value>(s) else { return };
        let str = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let num = |k: &str| m[k].as_f64().unwrap_or(0.0);
        let id = m["id"].as_u64().unwrap_or(0) as u32;
        let reply = |app: &Self, v: Value| app.js("reply", &json!([m["q"], v]));
        match m["c"].as_str().unwrap_or("") {
            "ready" => {
                self.ui_ready = true;
                self.dirty_ui = true;
                self.dirty_lib = true;
            }
            "run" => self.command(&str("v")),
            "layout" => {
                let a = Box4::from(&m["area"]).unwrap_or(self.area);
                let p = Box4::from(&m["panel"]);
                if a != self.area || p != self.panel_area {
                    self.area = a;
                    self.panel_area = p;
                    self.place();
                }
            }
            "activate" => self.activate(id),
            "go" => {
                let a = self.active;
                if m["newtab"] == true {
                    let u = resolve(&str("url"), &self.set.search_url);
                    self.open(&u, m["bg"] != true, false, None);
                } else {
                    self.go(a, &str("url"));
                }
            }
            "reorder" => {
                let before = m["before"].as_u64().map(|b| b as u32);
                if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                    let t = self.tabs.remove(i);
                    let at = before.and_then(|b| self.tabs.iter().position(|t| t.id == b)).unwrap_or(self.tabs.len());
                    self.tabs.insert(at, t);
                    self.touch();
                }
            }
            "tabmenu" => self.tab_menu(id, num("x"), num("y")),
            "menu" => self.main_menu(num("x"), num("y")),
            "win" => match str("v").as_str() {
                "min" => self.window.set_minimized(true),
                "max" => self.window.set_maximized(!self.window.is_maximized()),
                "drag" => drop(self.window.drag_window()),
                "close" => self.quit = true,
                e => {
                    let d = match e {
                        "n" => ResizeDirection::North,
                        "s" => ResizeDirection::South,
                        "e" => ResizeDirection::East,
                        "w" => ResizeDirection::West,
                        "ne" => ResizeDirection::NorthEast,
                        "nw" => ResizeDirection::NorthWest,
                        "se" => ResizeDirection::SouthEast,
                        "sw" => ResizeDirection::SouthWest,
                        _ => return,
                    };
                    let _ = self.window.drag_resize_window(d);
                }
            },
            "ws" => {
                self.ws = id;
                match self.visible().iter().rev().copied().find(|x| self.tabs.iter().any(|t| t.id == *x && !t.s.pinned)) {
                    // Alanda en son bakılan sekmeye dön
                    Some(_) => {
                        let best = self.tabs.iter().filter(|t| t.s.ws == id && !t.s.pinned).max_by_key(|t| t.seen).map(|t| t.id);
                        self.activate(best.unwrap());
                    }
                    None => {
                        self.open("kizil:start", true, false, None);
                    }
                }
            }
            "wsedit" => {
                let (name, icon) = (str("name"), str("icon"));
                match self.workspaces.iter_mut().find(|w| w.id == id) {
                    Some(w) => (w.name, w.icon) = (name, icon),
                    None => {
                        let n = self.workspaces.iter().map(|w| w.id).max().unwrap_or(0) + 1;
                        self.workspaces.push(Workspace { id: n, name, icon });
                    }
                }
                self.touch();
            }
            "wsdel" if self.workspaces.len() > 1 => {
                self.workspaces.retain(|w| w.id != id);
                let to = self.workspaces[0].id;
                self.tabs.iter_mut().filter(|t| t.s.ws == id).for_each(|t| t.s.ws = to);
                if self.ws == id {
                    self.ws = to;
                    let a = self.active;
                    self.activate(a);
                }
                self.touch();
            }
            "panel" => {
                let u = str("url");
                self.toggle_panel(import::web(&u).then_some(u));
            }
            "watch" => {
                self.watch_mem = m["on"] == true;
                self.measure();
            }
            "set" => self.set_value(&str("k"), &m["v"]),
            "suggest" => {
                let q = str("s").to_lowercase();
                let mut out = vec![];
                let mut seen = HashSet::new();
                for t in self.tabs.iter().filter(|t| t.id != self.active && !internal(&t.s.url) && !t.private) {
                    if out.len() < 2 && (t.s.title.to_lowercase().contains(&q) || t.s.url.contains(&q)) {
                        out.push(json!({"k": "tab", "id": t.id, "title": t.s.title, "url": t.s.url}));
                    }
                }
                for l in [&self.lib.dial, &self.lib.marks] {
                    store::walk(l, &mut |n| {
                        if let Some(u) = &n.url {
                            if out.len() < 5 && (n.name.to_lowercase().contains(&q) || u.contains(&q)) && seen.insert(u.clone()) {
                                out.push(json!({"k": "mark", "title": n.name, "url": u}));
                            }
                        }
                    });
                }
                for h in self.store.search(&q, false, 8) {
                    if out.len() < 8 && seen.insert(h["url"].as_str().unwrap_or("").into()) {
                        out.push(json!({"k": "hist", "title": h["title"], "url": h["url"]}));
                    }
                }
                reply(self, json!(out));
            }
            "hist" => reply(self, json!(self.store.search(&str("s"), true, 300))),
            "histdel" => self.store.forget(&str("url")),
            "clear" => {
                if m["history"] == true {
                    self.store.clear();
                }
                if m["site"] == true {
                    if let Some(v) = self.tabs.iter().find_map(|t| t.view.as_ref()).or(self.ui.as_ref()) {
                        let _ = v.clear_all_browsing_data();
                    }
                }
                self.toast("Seçilen veriler silindi");
            }
            "node" => self.edit_node(&m),
            "dl" => {
                let i = id as usize;
                match str("v").as_str() {
                    "open" => self.downloads.get(i).iter().for_each(|d| open_path(&d.path, false)),
                    "show" => self.downloads.get(i).iter().for_each(|d| open_path(&d.path, true)),
                    "clear" => {
                        self.downloads.retain(|d| d.state == "run");
                        self.push_downloads();
                    }
                    _ => {}
                }
            }
            "dls" => self.push_downloads(),
            "wallpaper" => {
                if let Some(b) = m["data"].as_str().and_then(unbase64) {
                    self.set.wallpaper = fs::write(self.store.dir.join("wallpaper"), b).is_ok();
                } else {
                    self.set.wallpaper = false;
                }
                self.save_settings();
            }
            "scan" => {
                let p = str("path");
                reply(self, json!(import::scan((!p.is_empty()).then_some(&p))));
            }
            "import" => {
                let r = self.import(&m);
                reply(self, json!(r));
            }
            "pwimport" => {
                let r = self.vault.import(m["text"].as_str().unwrap_or(""));
                reply(self, match r {
                    Ok((a, c)) => json!({"added": a, "changed": c}),
                    Err(e) => json!({"err": e}),
                });
                self.dirty_ui = true;
            }
            "pwlist" => {
                let mut v: Vec<_> = self.vault.names.iter().flat_map(|(h, u)| u.iter().map(move |u| (h, u))).collect();
                v.sort();
                reply(self, json!(v));
            }
            "pwdel" => {
                if let Err(e) = self.vault.remove(&str("host"), &str("user")) {
                    self.toast(&e);
                }
                self.dirty_ui = true;
            }
            "pwclear" => {
                self.vault.clear();
                self.dirty_ui = true;
            }
            "dnsstat" => {
                let (n, c, f, g, ms, name) = self.dns.report();
                reply(self, json!({"n": n, "cached": c, "failed": f, "guarded": g, "ms": ms, "name": name}));
            }
            "filters" => self.build_filters(true),
            "dnstest" => {
                let (px, q, id) = (self.px.clone(), m["q"].clone(), str("v"));
                std::thread::spawn(move || drop(px.send_event(Ev::DnsTest(q, net::test(&id)))));
            }
            "licenses" => {
                let mut t = String::new();
                let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&include_bytes!("../assets/lisanslar.gz")[..]), &mut t);
                reply(self, json!(t));
            }
            "exts" => {
                let v: Vec<_> = self
                    .ext_dirs()
                    .iter()
                    .map(|d| {
                        let j: Value = fs::read(d.join("manifest.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                        json!({"id": d.file_name().unwrap_or_default().to_string_lossy(), "name": import::ext_name(d, &j), "version": j["version"]})
                    })
                    .collect();
                reply(self, json!(v));
            }
            "extadd" => {
                let src = PathBuf::from(str("path").trim().trim_matches('"'));
                let name = src.file_name().unwrap_or_default().to_owned();
                let dst = self.store.dir.join("extensions").join(name);
                if !src.join("manifest.json").is_file() {
                    self.toast("Bu klasörde manifest.json yok");
                } else if import::copy_ext(&src, &dst).is_ok() {
                    self.reload_ext();
                }
                reply(self, json!(true));
            }
            "extdel" => {
                let n = str("name");
                // Klasör dışına çıkışı engelle
                if let Some(d) = self.ext_dirs().into_iter().find(|d| d.file_name().is_some_and(|f| f.to_string_lossy() == n)) {
                    let _ = fs::remove_dir_all(d);
                    self.reload_ext();
                }
                reply(self, json!(true));
            }
            _ => {}
        }
    }

    fn reload_ext(&mut self) {
        #[cfg(windows)]
        if let Some(v) = &self.ui {
            win::clear_extensions(v);
        }
        self.set.ext_loaded.clear();
        self.save_settings();
        self.toast("Uzantı değişikliği tarayıcı yeniden başlayınca geçerli olur");
    }

    fn set_value(&mut self, k: &str, v: &Value) {
        let mut j = serde_json::to_value(&self.set).unwrap_or_default();
        if j.get(k).is_none() {
            return;
        }
        j[k] = v.clone();
        let Ok(n) = serde_json::from_value::<Settings>(j) else { return };
        self.set = n;
        match k {
            #[cfg(windows)]
            "cpu_limit" => {
                if let Some(j) = &self.job {
                    j.cpu(self.set.cpu_limit)
                }
            }
            #[cfg(windows)]
            "net_limit" => self.tabs.iter().filter_map(|t| t.view.as_ref()).for_each(|v| win::net_limit(v, self.set.net_limit)),
            #[cfg(windows)]
            "theme" => {
                if let Some(v) = &self.ui {
                    win::color_scheme(v, &self.set.theme)
                }
            }
            "dns" => self.dns.set(&self.set.dns),
            "force_dark" => self.apply_dark(),
            "dns_guard" => self.dns.guard.store(self.set.dns_guard, std::sync::atomic::Ordering::Relaxed),
            "clean_links" => self.install_blocker(),
            #[cfg(windows)]
            "tracking" => {
                if let Some(v) = &self.ui {
                    win::tracking(v, &self.set.tracking)
                }
            }
            "adblock" | "adblock_off" | "default_zoom" | "zoom" => {
                let ids: Vec<_> = self.tabs.iter().map(|t| t.id).collect();
                ids.into_iter().for_each(|i| self.apply_site(i));
                if k.starts_with("adblock") {
                    self.install_blocker();
                }
            }
            _ => {}
        }
        self.save_settings();
    }

    fn edit_node(&mut self, m: &Value) {
        let id = m["id"].as_u64().unwrap_or(0);
        let dial = m["list"] == "dial";
        let name = m["name"].as_str().unwrap_or("").trim().to_string();
        let raw = m["url"].as_str().unwrap_or("").trim().to_string();
        let url = (!raw.is_empty()).then(|| if raw.contains("://") { raw.clone() } else { format!("https://{raw}") });
        if url.as_deref().is_some_and(|u| !import::web(u) && !u.starts_with("file://")) {
            return self.toast("Geçersiz adres");
        }
        let l = if dial { &mut self.lib.dial } else { &mut self.lib.marks };
        match m["v"].as_str().unwrap_or("") {
            "add" => {
                let name = if name.is_empty() { url.as_deref().map(host).unwrap_or_else(|| "Klasör".into()) } else { name };
                let n = Node { name, url, ..Default::default() };
                match store::find(l, id) {
                    Some(p) if p.url.is_none() => p.children.push(n),
                    _ if dial => l.push(n),
                    _ => l[0].children.push(n),
                }
            }
            "edit" => {
                if let Some(n) = store::find(l, id) {
                    n.name = name;
                    if n.url.is_some() && url.is_some() {
                        n.url = url;
                    }
                }
            }
            "del" => {
                if dial || !l.iter().take(2).any(|n| n.id == id) {
                    store::remove(l, id);
                }
            }
            "move" => {
                let to = m["before"].as_u64().unwrap_or(0);
                if let Some(i) = l.iter().position(|n| n.id == id) {
                    let n = l.remove(i);
                    let at = l.iter().position(|n| n.id == to).unwrap_or(l.len());
                    l.insert(at, n);
                }
            }
            _ => {}
        }
        self.save_lib();
    }

    fn import(&mut self, m: &Value) -> Vec<String> {
        let p = PathBuf::from(m["path"].as_str().unwrap_or(""));
        let on = |k: &str| m[k] == true;
        let mut r = vec![];
        if on("bookmarks") {
            let (d, b) = import::import_bookmarks(&p, &mut self.lib);
            r.push(format!("{d} hızlı erişim kutucuğu, {b} yer imi"));
            self.save_lib();
        }
        self.load_icons(Some(p.clone()));
        if on("history") {
            r.push(format!("{} geçmiş kaydı", import::import_history(&p, &self.store)));
        }
        if on("settings") {
            r.extend(import::preferences(&p, &mut self.set));
            #[cfg(windows)]
            if let Some(v) = &self.ui {
                win::permissions(v, &self.set.permissions);
            }
        }
        if on("tabs") {
            let v = import::open_tabs(&p);
            r.push(format!("{} açık sekme (uyku hâlinde)", v.len()));
            for o in v {
                self.next += 1;
                let s = SavedTab { url: o.url, title: o.title, pinned: o.pinned, ws: self.ws, ..Default::default() };
                let mut t = self.wrap(self.next, s, false);
                t.asleep = true;
                self.tabs.push(t);
            }
        }
        if on("extensions") {
            let mut n = 0;
            for (id, dir, _) in import::extensions(&p) {
                n += import::copy_ext(&dir, &self.store.dir.join("extensions").join(id)).is_ok() as u32;
            }
            r.push(format!("{n} uzantı kopyalandı"));
            self.profile_ready = false;
            self.prepare_profile();
        }
        self.set.first_run = false;
        self.save_settings();
        self.touch();
        r
    }

    /// Eski tarayıcının site simgelerini arka planda okur.
    fn load_icons(&self, from: Option<PathBuf>) {
        let px = self.px.clone();
        std::thread::spawn(move || {
            let l = from.map(|p| vec![p]).unwrap_or_else(|| import::scan(None).into_iter().map(|p| p.path.into()).collect());
            let _ = px.send_event(Ev::Icons(l.iter().flat_map(|p| import::icons(p)).collect()));
        });
    }

    fn push_downloads(&self) {
        self.js("downloads", &json!(self.downloads));
    }

    fn measure(&self) {
        #[cfg(windows)]
        if let Some(u) = &self.ui {
            win::measure(u, &self.px);
        }
    }

    // ---- olaylar ----

    fn tab_event(&mut self, id: u32, m: TabMsg) {
        let active = self.active == id;
        match m {
            TabMsg::Title(t) => {
                let Some(tab) = self.tab(id) else { return };
                if t.is_empty() {
                    return;
                }
                tab.s.title = t.chars().take(300).collect();
                let (u, t, p) = (tab.s.url.clone(), tab.s.title.clone(), tab.private);
                if !p {
                    self.store.retitle(&u, &t);
                }
                self.touch();
            }
            TabMsg::Load(start, u) => {
                let Some(t) = self.tab(id) else { return };
                if t.view.is_none() || !u.contains("://") {
                    return;
                }
                t.loading = start;
                if u.starts_with("https://") && !start {
                    t.shared.plain.borrow_mut().take();
                }
                if start {
                    t.dirty = false;
                    t.shared.blocked.set(0);
                    if host(&u) != host(&t.s.url) {
                        t.s.icon.clear();
                    }
                    if u != t.s.url {
                        t.restore_scroll = false;
                        t.s.scroll = 0.0;
                    }
                } else {
                    if t.restore_scroll {
                        t.restore_scroll = false;
                        let _ = t.view.as_ref().unwrap().evaluate_script(&format!("scrollTo(0,{})", t.s.scroll));
                    }
                }
                if start || u != t.s.url {
                    t.s.url = u.clone();
                }
                let (title, private) = (t.s.title.clone(), t.private);
                if !start && !private && import::web(&u) {
                    self.store.visit(&u, &title);
                }
                if start {
                    self.apply_site(id);
                    self.hide_ads(id);
                }
                self.touch();
            }
            TabMsg::Url(u, new_doc) => {
                let Some(t) = self.tab(id) else { return };
                if t.view.is_none() || !u.contains("://") || u == t.s.url {
                    return;
                }
                if host(&u) != host(&t.s.url) {
                    t.s.icon.clear();
                }
                t.s.url = u.clone();
                t.s.scroll = 0.0;
                t.restore_scroll = false;
                t.loading |= new_doc;
                // Sayfa yenilenmeden değişen adresler (YouTube gibi) geçmişe burada, diğerleri yükleme bitince girer
                if !new_doc && !t.private && import::web(&u) {
                    self.store.visit(&u, "");
                }
                self.apply_site(id);
                self.touch();
            }
            TabMsg::Up(u) => {
                if let Some(v) = self.tab(id).and_then(|t| t.view.as_ref()) {
                    let _ = v.load_url(&u);
                }
            }
            TabMsg::Fail => {
                // https yoksa siteyi http ile aç, ama söyle
                let Some(t) = self.tab(id) else { return };
                let Some(u) = t.shared.plain.borrow_mut().take() else { return };
                t.shared.http_ok.borrow_mut().insert(host(&u));
                if let Some(v) = &t.view {
                    let _ = v.load_url(&u);
                }
                self.toast("Bu site şifreli bağlantı sunmuyor. Şifre veya kart bilgisi yazma");
            }
            TabMsg::New(u) => {
                // Sayfaların yalnızca web adresi açmasına izin ver
                if import::web(&u) {
                    let p = self.tab(id).is_some_and(|t| t.private);
                    self.open(&u, true, p, Some(id));
                }
            }
            TabMsg::Full(on) if active => self.set_full(on),
            TabMsg::Audio(on) => {
                if let Some(t) = self.tab(id) {
                    t.audio = on;
                    self.dirty_ui = true;
                }
            }
            TabMsg::Blocked => {
                self.dirty_ui |= active;
            }
            TabMsg::Ipc(s) => {
                // Web sayfasından gelir: güvenilmez. Yalnızca aşağıdaki zararsız iletiler işlenir.
                if s.len() > 70_000 {
                    return;
                }
                let Ok(m) = serde_json::from_str::<Value>(&s) else { return };
                let Some(t) = self.tab(id) else { return };
                match m["t"].as_str().unwrap_or("") {
                    "icon" => {
                        let v = m["v"].as_str().unwrap_or("");
                        if (import::web(v) || v.starts_with("data:image/")) && t.s.icon != v {
                            t.s.icon = v.into();
                            self.touch();
                        }
                    }
                    "scroll" if !t.restore_scroll => {
                        t.s.scroll = m["v"].as_f64().unwrap_or(0.0).max(0.0);
                        self.dirty_disk = true;
                    }
                    "dirty" => t.dirty = true,
                    // Bölünmüş ekranda tıklanan taraf etkin sekme olur
                    "focus" if !active && self.on_screen().contains(&id) => self.activate(id),
                    "zoom" if active => self.zoom(if m["v"].as_i64() == Some(1) { 1 } else { -1 }),
                    "newtab" if active => self.command("new"),
                    #[cfg(not(windows))]
                    "key" if active => {
                        let b = |k: &str| m[k] == true;
                        if let Some(c) = shortcut(m["k"].as_u64().unwrap_or(0) as u32, b("c"), b("s"), b("a")) {
                            self.command(c);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let secs = Duration::from_secs;
        // (uyut, bellekten at, arka planda en çok kaç canlı sekme)
        let (sleep, drop_at, mut cap) = match self.set.mem_mode.as_str() {
            "keep" => (secs(600), secs(7200), 40),
            "balanced" => (secs(60), secs(900), 5),
            _ => (secs(20), secs(300), 2),
        };
        #[cfg(windows)]
        if win::pressure() >= 90 {
            cap = cap.min(1);
        }
        if self.set.ram_limit_on && self.mem.total > self.set.ram_limit_mb as u64 * 1048576 {
            cap = 0;
        }
        let show = self.on_screen();
        // Ses çalan, dosya indiren ve içine metin yazılmış sayfalar canlı kalır
        let busy: Vec<u32> = self.downloads.iter().filter(|d| d.state == "run").map(|d| d.tab).collect();
        let mut idle: Vec<(Duration, u32, bool)> = vec![];
        for t in self.tabs.iter().filter(|t| !show.contains(&t.id) && t.view.is_some() && !t.audio && !busy.contains(&t.id)) {
            let d = now - t.seen;
            if !t.loading || d > secs(30) {
                idle.push((d, t.id, t.dirty));
            }
        }
        idle.sort();
        let mut live = 0;
        for (d, id, dirty) in idle {
            live += !dirty as u32;
            if !dirty && d > secs(10) && (d > drop_at || live > cap) {
                self.discard(id);
            } else if d > sleep {
                #[cfg(windows)]
                if let Some(t) = self.tab(id).filter(|t| !t.asleep) {
                    t.asleep = t.view.as_ref().is_some_and(win::suspend);
                    self.dirty_ui = true;
                }
            }
        }
        let cur = self.panel.clone();
        self.panels.retain(|k, p| Some(k) == cur.as_ref() || now - p.seen < drop_at);
        for (_, p) in self.panels.iter_mut().filter(|(k, p)| Some(*k) != cur.as_ref() && !p.asleep && now - p.seen > sleep) {
            #[cfg(windows)]
            win::suspend(&p.view);
            p.asleep = true;
        }
        // Pencere simge durumundayken ekrandaki sayfa da dinlenir
        if self.window.is_minimized() && !self.napping {
            self.napping = true;
            for t in self.tabs.iter().filter(|t| show.contains(&t.id) && !t.audio) {
                if let Some(v) = &t.view {
                    let _ = v.set_visible(false);
                    #[cfg(windows)]
                    win::low(v);
                }
            }
        }
        if self.watch_mem || self.set.ram_limit_on {
            self.measure();
        }
        if !self.building && self.set.adblock && self.ui_ready {
            let age = crate::now().saturating_sub(self.set.filters_at);
            if self.set.filters_app != env!("CARGO_PKG_VERSION") || !self.blocker_dir().join("rules.json").is_file() {
                self.build_filters(false);
            } else if age > 4 * 86400 && self.started.elapsed() > secs(60) && !self.tried_update {
                self.tried_update = true;
                self.build_filters(true);
            }
        }
        if self.dirty_disk {
            self.dirty_disk = false;
            self.save_session();
        }
        // İkinci kez başlatılan kopyanın bıraktığı adresler
        let inbox = self.store.dir.join("open.txt");
        if let Ok(s) = fs::read_to_string(&inbox) {
            let _ = fs::remove_file(inbox);
            for u in s.lines().filter(|l| !l.is_empty()) {
                self.open(&resolve(u, &self.set.search_url), true, false, None);
            }
            self.window.set_minimized(false);
            self.window.set_focus();
        }
    }

    fn save_session(&self) {
        let keep: Vec<_> = self.tabs.iter().filter(|t| !t.private).collect();
        let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        self.store.save(
            "session.json",
            &Session {
                active: keep.iter().position(|t| t.id == self.active).unwrap_or(0),
                tabs: keep.iter().map(|t| t.s.clone()).collect(),
                ws: self.ws,
                workspaces: self.workspaces.clone(),
                size: (!self.window.is_maximized() && !self.full).then_some((s.width, s.height)),
                maximized: self.window.is_maximized(),
            },
        );
    }

    fn flush(&mut self) {
        if !self.ui_ready {
            return;
        }
        if self.dirty_lib {
            self.dirty_lib = false;
            self.js("lib", &json!(self.lib));
        }
        if self.dirty_ui {
            self.dirty_ui = false;
            let vis = self.visible();
            let show = self.on_screen();
            let tabs: Vec<_> = vis
                .iter()
                .filter_map(|i| self.tabs.iter().find(|t| t.id == *i))
                .map(|t| {
                    json!({"id": t.id, "url": t.s.url, "title": t.s.title, "icon": t.s.icon, "pinned": t.s.pinned, "muted": t.s.muted,
                           "private": t.private, "split": show.len() > 1 && show.contains(&t.id), "loading": t.loading, "audio": t.audio, "asleep": t.view.is_none() && !internal(&t.s.url) || t.asleep,
                           "live": t.view.is_some(), "mem": t.mem})
                })
                .collect();
            let c = self.tabs.iter().find(|t| t.id == self.active);
            let v = c.and_then(|t| t.view.as_ref());
            let url = c.map(|t| t.s.url.as_str()).unwrap_or("");
            let state = json!({
                    "tabs": tabs, "logins": self.vault.names.get(&host(url)).map_or(0, |v| v.len()), "active": self.active, "ws": self.ws, "workspaces": self.workspaces,
                    "back": v.is_some_and(|v| v.can_go_back().unwrap_or(false)), "fwd": v.is_some_and(|v| v.can_go_forward().unwrap_or(false)),
                    "marked": self.lib.is_marked(url), "full": self.full, "max": self.window.is_maximized(), "mem": self.mem,
                    "blocked": c.map_or(0, |t| t.shared.blocked.get()), "native": cfg!(windows), "mac": cfg!(target_os = "macos"),
                    "wscount": self.workspaces.iter().map(|w| (w.id.to_string(), json!(self.tabs.iter().filter(|t| t.s.ws == w.id && !t.s.pinned).count()))).collect::<serde_json::Map<_, _>>(),
                });
            let set = json!(self.set).to_string();
            if set != self.sent.0 {
                self.js("set", &json!(self.set));
                self.sent.0 = set;
                self.sent.1.clear();
            }
            let text = state.to_string();
            if text != self.sent.1 {
                self.js("state", &state);
                self.sent.1 = text;
            }
        }
    }

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Ui(s) => self.ui(&s),
            Ev::Tab(id, m) => self.tab_event(id, m),
            Ev::Key(c) | Ev::Menu(c) => self.command(&c),
            Ev::Tick => self.tick(),
            Ev::Mem(u, per) => {
                self.mem = u;
                for t in &mut self.tabs {
                    #[cfg(windows)]
                    let f = t.view.as_ref().map(win::frame_id).unwrap_or(0);
                    #[cfg(not(windows))]
                    let f = 0;
                    t.mem = per.get(&f).copied().unwrap_or(0);
                }
                self.dirty_ui |= self.watch_mem;
            }
            Ev::Dl(tab, url, path) => {
                self.toast(&format!("İndiriliyor: {}", path.file_name().unwrap_or_default().to_string_lossy()));
                self.downloads.push(Download { tab, url, path, state: "run", got: 0, all: 0 });
                self.push_downloads();
            }
            Ev::DlProg(url, got, all) => {
                if let Some(d) = self.downloads.iter_mut().rev().find(|d| d.url == url && d.state == "run") {
                    (d.got, d.all) = (got, all);
                    self.push_downloads();
                }
            }
            Ev::DlEnd(url, path, ok) => {
                if !self.downloads.iter().any(|d| d.url == url && d.state == "run") {
                    let path = path.clone().unwrap_or_else(|| PathBuf::from(&url));
                    self.downloads.push(Download { tab: 0, url: url.clone(), path, state: "run", got: 0, all: 0 });
                }
                if let Some(d) = self.downloads.iter_mut().rev().find(|d| d.url == url && d.state == "run") {
                    d.state = if ok { "ok" } else { "fail" };
                    if let Some(p) = path {
                        d.path = p;
                    }
                    let m = format!("{}: {}", if ok { "İndirildi" } else { "İndirilemedi" }, d.path.file_name().unwrap_or_default().to_string_lossy());
                    self.toast(&m);
                    self.push_downloads();
                }
            }
            Ev::Filters(online, r) => self.filters_done(online, r),
            Ev::Ext(n, e) if n == filters::NAME => {
                self.blocker = e.is_none() && self.set.adblock;
                if let Some(id) = self.reload_after.take() {
                    self.fresh(id);
                }
            }
            Ev::Ext(n, e) => {
                if let Some(e) = e {
                    self.toast(&format!("Uzantı yüklenemedi ({n}): {e}"));
                }
            }
            Ev::Icon(id, h, b) => {
                if self.tab(id).is_some_and(|t| !t.private) && self.store.set_icon(&h, &b) {
                    self.js("icon", &json!(h));
                }
            }
            Ev::Icons(v) => {
                let _ = self.store.db.execute_batch("BEGIN");
                for (h, b) in &v {
                    self.store.set_icon(h, b);
                }
                let _ = self.store.db.execute_batch("COMMIT");
                if !v.is_empty() {
                    self.set.icons_done = true;
                    self.save_settings();
                    self.js("icon", &Value::Null);
                }
            }
            Ev::Toast(m) => self.toast(&m),
            Ev::DnsTest(q, r) => self.js("reply", &json!([q, match r { Ok(ms) => json!({"ms": ms}), Err(e) => json!({"err": e}) }])),
            Ev::Open(u) if import::web(&u) => {
                self.open(&u, true, false, None);
            }
            Ev::Open(_) => {}
        }
    }
}

/// Webview'i pencereye yerleştirir. Linux dalı yalnızca geliştirme ve test içindir.
fn attach(b: WebViewBuilder, w: &Window) -> wry::Result<WebView> {
    #[cfg(not(target_os = "linux"))]
    return b.build_as_child(w);
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let bx = w.default_vbox().unwrap();
        let fixed = bx.children().into_iter().find_map(|c| c.downcast::<gtk::Fixed>().ok()).unwrap_or_else(|| {
            let f = gtk::Fixed::new();
            bx.pack_start(&f, true, true, 0);
            f.show();
            f
        });
        b.build_gtk(&fixed)
    }
}

fn unbase64(s: &str) -> Option<Vec<u8>> {
    let s = s.split_once(',').map_or(s, |x| x.1);
    let (mut out, mut acc, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    (!out.is_empty()).then_some(out)
}

fn fatal(m: &str) -> ! {
    #[cfg(windows)]
    win::alert(m);
    eprintln!("{m}");
    std::process::exit(1)
}

fn main() {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let args: Vec<String> = env::args().skip(1).filter(|a| !a.starts_with('-')).collect();

    // Aynı profil tek kopya: ikinci kopya adresi açık olana bırakıp çıkar
    let lock = fs::OpenOptions::new().create(true).write(true).truncate(false).open(dir.join("lock")).unwrap_or_else(|e| fatal(&format!("Veri klasörü açılamadı: {e}")));
    if lock.try_lock().is_err() {
        let _ = fs::write(dir.join("open.txt"), args.join("\n"));
        return;
    }
    let store = Store::open(dir.clone()).unwrap_or_else(|e| fatal(&format!("Geçmiş veritabanı açılamadı: {e}")));
    let set: Settings = store.load("settings.json").unwrap_or_default();
    let mut lib: Library = store.load("bookmarks.json").unwrap_or_default();
    lib.normalize();
    let mut ses: Session = store.load("session.json").unwrap_or_default();
    if ses.workspaces.is_empty() {
        ses.workspaces = vec![Workspace { id: 1, name: "Genel".into(), icon: "🏠".into() }];
    }
    if !ses.workspaces.iter().any(|w| w.id == ses.ws) {
        ses.ws = ses.workspaces[0].id;
    }

    #[cfg(windows)]
    let job = {
        let j = win::Job::new();
        if let (Some(j), true) = (&j, set.cpu_limit > 0) {
            j.cpu(set.cpu_limit);
        }
        j
    };

    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let px = el.create_proxy();
    let (w, h) = ses.size.unwrap_or((1280.0, 800.0));
    let icon = tao::window::Icon::from_rgba(include_bytes!("../assets/icon.rgba").to_vec(), 64, 64).ok();
    let window = WindowBuilder::new()
        .with_title(NAME)
        .with_decorations(false)
        .with_visible(cfg!(not(windows)))
        .with_window_icon(icon)
        .with_inner_size(LogicalSize::new(w.max(640.0), h.max(420.0)))
        .with_min_inner_size(LogicalSize::new(640.0, 420.0))
        .with_maximized(ses.maximized)
        .build(&el)
        .unwrap_or_else(|e| fatal(&format!("Pencere açılamadı: {e}")));

    let mpx = px.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = mpx.send_event(Ev::Menu(e.id.0));
    })));
    // macOS'ta kopyala, yapıştır, geri al gibi kısayollar ancak menüde varsa çalışır
    #[cfg(target_os = "macos")]
    let _menu = {
        let m = Menu::new();
        let app = Submenu::new("Kızıl", true);
        let _ = app.append_items(&[&PredefinedMenuItem::hide(None), &PredefinedMenuItem::separator(), &MenuItem::with_id("quit", "Kızıl'dan Çık", true, "Cmd+Q".parse().ok())]);
        let edit = Submenu::new("Düzen", true);
        let _ = edit.append_items(&[
            &PredefinedMenuItem::undo(None),
            &PredefinedMenuItem::redo(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::cut(None),
            &PredefinedMenuItem::copy(None),
            &PredefinedMenuItem::paste(None),
            &PredefinedMenuItem::select_all(None),
        ]);
        let _ = m.append_items(&[&app, &edit]);
        m.init_for_nsapp();
        m
    };
    let tpx = px.clone();
    std::thread::spawn(move || {
        while tpx.send_event(Ev::Tick).is_ok() {
            std::thread::sleep(Duration::from_secs(2));
        }
    });

    let dns_id = set.dns.clone();
    let vault_file = dir.join("logins.bin");
    let mut app = App {
        window: Rc::new(window),
        px,
        ctx: WebContext::new(Some(dir.join("profile"))),
        ctx_app: dir,
        ui: None,
        ui_ready: false,
        store,
        set,
        lib,
        tabs: vec![],
        active: 0,
        ws: ses.ws,
        workspaces: ses.workspaces,
        closed: vec![],
        downloads: vec![],
        panels: HashMap::new(),
        panel: None,
        area: Box4 { x: 48.0, y: 84.0, w: w - 48.0, h: h - 84.0 },
        panel_area: None,
        next: 0,
        full: false,
        mem: Usage::default(),
        vault: vault::Vault::open(vault_file),
        napping: false,
        sent: Default::default(),
        watch_mem: false,
        dirty_ui: false,
        dirty_disk: false,
        dirty_lib: false,
        profile_ready: false,
        blocker: false,
        building: false,
        started: Instant::now(),
        tried_update: false,
        reload_after: None,
        #[cfg(windows)]
        job,
        dns: net::Dns::new(&dns_id),
        #[cfg(not(target_os = "macos"))]
        relay: None,
        split: None,
        quit: false,
    };
    let mut opened = app.build_ui();
    // Önceki açılıştan kalan WebView2 süreçleri profili başka ayarlarla tutuyor olabilir (0x8007139F):
    // önce kendiliğinden kapanmasını bekle, olmazsa yalnızca bu profilin süreçlerini kapat.
    #[cfg(windows)]
    for n in 0..12 {
        if opened.is_ok() {
            break;
        }
        if n == 3 || n == 7 {
            win::end_stale(&app.store.dir.join("profile").join("EBWebView"));
        }
        std::thread::sleep(Duration::from_millis(500));
        opened = app.build_ui();
    }
    if let Err(e) = opened.as_mut() {
        fatal(&format!("Chromium motoru (WebView2) başlatılamadı: {e}\n\nMicrosoft Edge WebView2 Runtime kurulu olmalı."));
    }
    #[cfg(windows)]
    app.window.set_visible(true);

    // Oturum: sekmeler listeye gelir ama yalnızca etkin olan yüklenir
    let restore = app.set.on_start == "session";
    let mut front = None;
    for (i, s) in ses.tabs.into_iter().enumerate().filter(|(_, s)| restore || s.pinned) {
        app.next += 1;
        let t = app.wrap(app.next, s, false);
        if restore && i == ses.active {
            front = Some(t.id);
        }
        app.tabs.push(t);
    }
    app.dns.guard.store(app.set.dns_guard, std::sync::atomic::Ordering::Relaxed);
    app.prepare_profile();
    app.install_blocker();
    // Önceki sürümle aktarım yapanların simgeleri eksikti
    if !app.set.first_run && !app.set.icons_done {
        app.load_icons(None);
    }
    if app.set.first_run {
        app.open("kizil:import", true, false, None);
    } else if !args.is_empty() {
        for a in &args {
            let u = if Path::new(a).is_file() { format!("file:///{}", a.replace('\\', "/")) } else { resolve(a, &app.set.search_url) };
            app.open(&u, true, false, None);
        }
    } else {
        match front {
            Some(id) => app.activate(id),
            None => {
                app.open("kizil:start", true, false, None);
            }
        }
    }

    el.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        let _ = &lock;
        match e {
            Event::UserEvent(e) => app.event(e),
            Event::WindowEvent { event: WindowEvent::Focused(true), .. } if app.napping => {
                app.napping = false;
                let a = app.active;
                app.activate(a);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => app.quit = true,
            Event::WindowEvent { event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }, .. } => {
                let s = app.window.inner_size().to_logical::<f64>(app.window.scale_factor());
                if s.width > 1.0 {
                    if let Some(u) = &app.ui {
                        let _ = u.set_bounds(Box4 { x: 0.0, y: 0.0, w: s.width, h: s.height }.rect());
                    }
                    if app.full {
                        app.place();
                    }
                }
                app.dirty_ui = true;
            }
            Event::MainEventsCleared => app.flush(),
            _ => {}
        }
        if app.quit {
            app.save_session();
            app.store.save("settings.json", &app.set);
            app.tabs.clear();
            app.panels.clear();
            app.ui = None;
            *flow = ControlFlow::Exit;
        }
    });
}
