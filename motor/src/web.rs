// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! İkinci motor: ağır siteler (YouTube, bankalar, sohbet uygulamaları…) işletim sisteminin kendi motorunda,
//! aynı sekmenin içinde açılır. Windows'ta bu Chromium'dur (WebView2), Mac'te ve Linux'ta WebKit.
//! Reklam engelleyici ve şifreli DNS burada da çalışır; sayfa programa yalnızca aşağıdaki sınırlı iletileri gönderebilir.
use crate::{net, paint::R, store};
use serde_json::{json, Value};
use std::{cell::Cell, path::PathBuf, rc::Rc};
use wry::{
    dpi::{PhysicalPosition, PhysicalSize},
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
};

pub const NAME: &str = if cfg!(windows) { "Chromium" } else { "WebKit" };
/// Kendi motorumuzun adı
pub const OWN: &str = "KızılFire";

pub enum WebEv {
    Title(String),
    /// Yükleme başladı / bitti
    Load(bool, String),
    /// Adres değişti (tarayıcı geçmişindeki sıra, biliniyorsa)
    At(String, i32),
    Icon(String),
    /// Yalnızca izin verilen kısayollar: harf, Shift
    Key(char, bool),
    New(String),
    /// Yalnızca HTTPS açıkken şifresiz adres
    Up(String),
    Full(bool),
    Sound(bool),
    /// Akıcı video açık ve bir video oynuyor: ara kareleri üreten betik yüklensin. `false`: bilgisayar yetişemedi, betik durdu
    Fluid(bool),
    /// Kullanıcı sayfadaki bir kutuya yazdı
    Typed,
    /// Kalite yükseltme yetişemedi
    Dim,
    /// Kullanıcı sayfaya tıkladı
    Focus,
    /// Başlayan indirme: adresi, yeri, gizli mi
    Down(String, PathBuf, bool),
    /// macOS dosyanın yerini bildirmez
    Saved(String, Option<PathBuf>, bool),
}

pub struct Shared {
    ctx: WebContext,
    dir: PathBuf,
    port: u16,
    /// Reklam kuralları bu oturumda yüklendi mi
    ready: bool,
    pub wipe: bool,
    /// Gizli sekmeler: ayrı klasör, diske yazılmayan oturum
    quiet: bool,
}

pub struct View {
    v: WebView,
    last: Cell<(i32, i32, u32, u32)>,
    shown: Cell<bool>,
    /// Sayfa gelmeye başladı (ya da indirme oldu); değilse kaç kez yeniden istendi
    pub begun: Cell<bool>,
    tries: Cell<u8>,
    pub fullscreen: bool,
    pub sound: bool,
    #[cfg(target_os = "linux")]
    x: Option<u32>,
}

pub struct Setup<'a> {
    pub url: &'a str,
    pub at: R,
    pub adblock: bool,
    pub https: bool,
    pub dark: bool,
    pub downloads: PathBuf,
}

/// Gizli sekmelerin klasörü. Oturum bellekte durur; motorun yine de bıraktığı dosyalar açılışta ve kapanışta silinir
const QUIET: &str = "web-gizli";
pub fn sweep() {
    let _ = std::fs::remove_dir_all(store::data().join(QUIET));
}

/// Pencere açılmadan önce yapılması gereken hazırlık
pub fn prepare() {
    #[cfg(target_os = "linux")]
    {
        // Sistem motoru pencereye yalnızca X11 üzerinden yerleşebilir; Wayland'da XWayland kullanılır
        std::env::set_var("GDK_BACKEND", "x11");
        // NVIDIA'nın kapalı sürücüsünde sayfalar boş kalabiliyor
        if std::path::Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        // Site süreçleri yalıtılmış kutuda çalışır: ev klasörünü göremezler. Kutu kurulamıyorsa siteler yine açılır
        let mut kutu = std::process::Command::new("bwrap");
        kutu.args(["--ro-bind", "/", "/", "--unshare-user", "--unshare-pid", "--proc", "/proc", "true"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if std::env::var_os("WEBKIT_FORCE_SANDBOX").is_none() && kutu.status().is_ok_and(|s| s.success()) {
            std::env::set_var("WEBKIT_FORCE_SANDBOX", "1");
        }
        // Debian 12 ve Pardus 23: WebKit, GStreamer 1.22'nin PulseAudio çıkışında sesi (ve sesli videoyu) yavaş oynatıyor.
        // ALSA çıkışı yine masaüstünün ses sunucusuna gider; açılamazsa GStreamer öteki çıkışı kendisi seçer
        let old = std::fs::read_link("/usr/lib/x86_64-linux-gnu/libgstreamer-1.0.so.0").is_ok_and(|p| p.to_string_lossy().contains(".so.0.22"));
        if old && std::env::var_os("GST_PLUGIN_FEATURE_RANK").is_none() {
            std::env::set_var("GST_PLUGIN_FEATURE_RANK", "alsasink:MAX");
        }
        let _ = gtk::init();
    }
}
/// Klavye girişini pencerenin kendisine verir.
/// X11, fare bir alt pencerenin üstündeyken tuşları oraya yollar; bu yüzden `View::blur` görünümün
/// tuş dinlemesini de kapatır, tuşlar böylece ana pencereye çıkar.
pub fn grab<W: wry::raw_window_handle::HasWindowHandle>(_win: &W) {
    #[cfg(target_os = "linux")]
    x11::with(_win, |x, main| x.focus(main));
}
#[cfg(target_os = "linux")]
mod x11 {
    use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::{connection::Connection, protocol::xproto::{ConnectionExt, InputFocus}, rust_connection::RustConnection};

    pub struct X { c: RustConnection }
    impl X {
        pub fn focus(&self, w: u32) {
            if let Ok(c) = self.c.set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME) { c.ignore_error() }
            let _ = self.c.flush();
        }
        /// En son eklenen alt pencere
        pub fn newest(&self, main: u32) -> Option<u32> {
            self.c.query_tree(main).ok()?.reply().ok()?.children.pop()
        }
    }
    thread_local! { static X: std::cell::RefCell<Option<X>> = const { std::cell::RefCell::new(None) }; }
    pub fn with<W: HasWindowHandle, R>(win: &W, f: impl FnOnce(&X, u32) -> R) -> Option<R> {
        let Ok(RawWindowHandle::Xlib(h)) = win.window_handle().map(|h| h.as_raw()) else { return None };
        let main = h.window as u32;
        X.with(|x| {
            let mut x = x.borrow_mut();
            if x.is_none() {
                let (c, _) = x11rb::connect(None).ok()?;
                *x = Some(X { c });
            }
            x.as_ref().map(|x| f(x, main))
        })
    }
    pub fn focus(w: u32) {
        // GTK, kabın değil içindeki asıl görünümün olaylarını işler
        X.with(|x| if let Some(x) = x.borrow().as_ref() { x.focus(x.newest(w).unwrap_or(w)) });
    }
}
/// Linux'ta görünümler GTK döngüsüyle çalışır; pencere döngüsünün arasında çağrılır
pub fn pump() {
    #[cfg(target_os = "linux")]
    for _ in 0..200 {
        if !gtk::events_pending() { break }
        gtk::main_iteration_do(false);
    }
}
/// Sistemde motor kurulu mu? (Windows 10 ve 11'de hazır gelir.)
pub fn available() -> bool {
    wry::webview_version().is_ok()
}

fn bounds(r: R) -> (Rect, (i32, i32, u32, u32)) {
    let q = (r.x.round() as i32, r.y.round() as i32, r.w.round().max(1.0) as u32, r.h.round().max(1.0) as u32);
    (Rect { position: PhysicalPosition::new(q.0, q.1).into(), size: PhysicalSize::new(q.2, q.3).into() }, q)
}

#[cfg(any(windows, test))]
/// Reklam kurallarını eklenti klasörü olarak diske yazar. İçerik değişmediyse dokunmaz.
fn rules(dir: &std::path::Path, on: bool) -> std::io::Result<PathBuf> {
    let root = dir.join("eklenti");
    let d = root.join("engelleyici");
    let mark = format!("{} {on}", env!("CARGO_PKG_VERSION"));
    if std::fs::read_to_string(dir.join("eklenti.txt")).is_ok_and(|m| m == mark) && d.join("rules.json").is_file() {
        return Ok(root);
    }
    let mut t = String::new();
    std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&include_bytes!("../assets/kurallar.gz")[..]), &mut t)?;
    let v: serde_json::Value = serde_json::from_str(&t)?;
    std::fs::create_dir_all(&d)?;
    let part = |k: &str| if on { v[k].as_str().unwrap_or("[]") } else { "[]" };
    std::fs::write(d.join("rules.json"), part("rules.json"))?;
    std::fs::write(d.join("clean.json"), part("clean.json"))?;
    let set = |id: &str, p: &str| json!({"id": id, "enabled": true, "path": p});
    std::fs::write(d.join("manifest.json"), json!({"manifest_version": 3, "name": "Kızıl engelleyici", "version": env!("CARGO_PKG_VERSION"), "description": "Kızıl tarayıcının yerleşik reklam engelleyicisi", "permissions": ["declarativeNetRequest"], "host_permissions": ["<all_urls>"], "declarative_net_request": {"rule_resources": [set("ana", "rules.json"), set("temizle", "clean.json")]}}).to_string())?;
    std::fs::write(dir.join("eklenti.txt"), mark)?;
    Ok(root)
}

/// Video ayarlarının betiğe giden hali: [kare hızı, kalite yükseltme, istatistikler]
fn wish() -> Value {
    use std::sync::atomic::Ordering::Relaxed;
    let w = &crate::film::WISH;
    json!([w.fps.load(Relaxed), w.net.load(Relaxed) as u8, w.stats.load(Relaxed) as u8])
}
/// Akıcı videonun ağı ve ekran kartında çalışan betiği (motor/ara ile aynı ağ)
pub fn akis() -> &'static str {
    // Açık model, sonradan inen kapalı model
    static T: [std::sync::OnceLock<String>; 2] = [const { std::sync::OnceLock::new() }; 2];
    let m = crate::model::get();
    T[m.is_some() as usize].get_or_init(|| format!("{}(\"{}\",\"{}\",window[Symbol.for('kizil.akis')]?.n??[],{})", include_str!("../assets/akis.js").trim_end(), base64(m.unwrap_or(ara::NET)), base64(ara::SHARP), crate::noisy()))
}
fn base64(d: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    d.chunks(3).flat_map(|c| {
        let v = c.iter().fold(0u32, |a, b| a << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..4).map(move |i| if i > c.len() { '=' } else { A[(v >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}
impl Shared {
    /// `port`: şifreli DNS aktarıcısının kapısı (0: kullanma)
    pub fn new(port: u16, quiet: bool) -> Self {
        let dir = store::data().join(if quiet { QUIET } else { "web" });
        let _ = std::fs::create_dir_all(&dir);
        Self { ctx: WebContext::new(Some(dir.clone())), dir, port, ready: quiet, wipe: false, quiet }
    }

    pub fn open<W: wry::raw_window_handle::HasWindowHandle>(&mut self, win: &W, s: Setup, f: impl Fn(WebEv) + Clone + 'static) -> wry::Result<View> {
        let cfg = json!({"ad": s.adblock, "mac": cfg!(target_os = "macos"), "kit": cfg!(not(windows)), "film": wish()});
        let script = include_str!("../assets/web.js").replace("__AYAR__", &cfg.to_string());
        let (r, q) = bounds(s.at);
        #[cfg(target_os = "linux")]
        let f8 = f.clone();
        let (f1, f2, f3, f4, f5, f6, f7) = (f.clone(), f.clone(), f.clone(), f.clone(), f.clone(), f.clone(), f);
        let (https, dir, quiet) = (s.https, s.downloads, self.quiet);
        // Sayfa hızlı hızlı ileti göndererek pencereyi meşgul edemez
        let quota = Rc::new(Cell::new((std::time::Instant::now(), 0u32)));
        let b = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_bounds(r)
            .with_url(s.url)
            // Zemin rengi vermeyen sayfalar beyaz zemin bekler
            .with_background_color((255, 255, 255, 255))
            .with_incognito(self.quiet)
            .with_devtools(true)
            .with_clipboard(true)
            .with_hotkeys_zoom(true)
            .with_back_forward_navigation_gestures(true)
            .with_initialization_script_for_main_only(script, true)
            .with_document_title_changed_handler(move |t| f1(WebEv::Title(t)))
            .with_on_page_load_handler(move |e, u| { let done = matches!(e, PageLoadEvent::Finished); if crate::noisy() { eprintln!("sistem motoru: {} {u}", if done { "bitti" } else { "başladı" }) } f2(WebEv::Load(done, u)) })
            .with_navigation_handler(move |u| {
                let Ok(p) = url::Url::parse(&u) else { return true };
                match p.scheme() {
                    "http" if https && !net::is_local(&p) => { f3(WebEv::Up(u)); false }
                    // Bilgisayardaki dosyalar ve programın iç adresleri internet sayfasından açılamaz
                    "file" | "kizil" | "edge" | "chrome" | "view-source" => false,
                    _ => true,
                }
            })
            .with_new_window_req_handler(move |u, k| {
                // Boyut isteyenler gerçek açılır penceredir (ör. "Google ile giriş"); açan sayfayla bağı kopmamalı
                if k.size.is_some() { return NewWindowResponse::Allow }
                f4(WebEv::New(u));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(move |u, p| {
                let n = net::clean_name(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                let _ = std::fs::create_dir_all(&dir);
                *p = store::unused(&dir, &n);
                f5(WebEv::Down(u, p.clone(), quiet));
                true
            })
            .with_download_completed_handler(move |u, p, ok| f6(WebEv::Saved(u, p, ok)))
            .with_ipc_handler(move |m| {
                let (t, n) = quota.get();
                let fresh = t.elapsed().as_secs() >= 1;
                quota.set(if fresh { (std::time::Instant::now(), 1) } else { (t, n + 1) });
                if !fresh && n > 40 || m.body().len() > 70_000 { return }
                let Ok(v) = serde_json::from_str::<serde_json::Value>(m.body()) else { return };
                let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
                // Sayfa adres çubuğunda başka bir site gibi görünemez
                let same = |u: &str| url::Url::parse(u).is_ok_and(|u| u.host_str() == m.uri().host());
                match v["t"].as_str() {
                    Some("yer") => if same(&text("u")) { f7(WebEv::At(text("u"), v["i"].as_i64().unwrap_or(-1) as i32)) },
                    Some("odak") => f7(WebEv::Focus),
                    Some("simge") => f7(WebEv::Icon(text("u"))),
                    Some("tus") => if let Some(c) = text("k").chars().next().filter(|c| "TWLHJBDNYAOS\t123456789F/R+-0<>".contains(*c)) { f7(WebEv::Key(c, v["s"] == true)) },
                    Some("tam") => f7(WebEv::Full(v["v"] == true)),
                    Some("akis") => f7(WebEv::Fluid(true)),
                    Some("akis-soluk") => f7(WebEv::Dim),
                    Some("akis-yavas") => f7(WebEv::Fluid(false)),
                    Some("yazdi") => f7(WebEv::Typed),
                    Some("ses") => f7(WebEv::Sound(v["v"] == true)),
                    _ => {}
                }
            });
        #[cfg(windows)]
        let b = {
            use wry::WebViewBuilderExtWindows;
            // Bütün görünümler aynı seçeneklerle açılmalıdır; farklı olursa WebView2 açılmayı reddeder
            let mut a = String::from("--disable-features=msWebOOUI,msPdfOOUI,SpareRendererForSitePerProcess --process-per-site --enable-smooth-scrolling --no-pings --force-webrtc-ip-handling-policy=default_public_interface_only");
            if self.port != 0 { a += &format!(" --proxy-server=socks5://127.0.0.1:{}", self.port) }
            let b = b.with_additional_browser_args(a).with_browser_extensions_enabled(true).with_theme(if s.dark { wry::Theme::Dark } else { wry::Theme::Light });
            match (self.ready, rules(&self.dir, s.adblock)) {
                (false, Ok(p)) => { self.ready = true; b.with_extensions_path(p) }
                (false, Err(e)) => { store::log(&format!("engelleyici: {e}")); b }
                _ => b,
            }
        };
        #[cfg(target_os = "linux")]
        let b = {
            let _ = (&self.dir, self.ready, s.dark);
            let b = b.with_initialization_script_for_main_only(include_str!("../assets/parmak.js"), false);
            if self.port != 0 { b.with_proxy_config(wry::ProxyConfig::Socks5(wry::ProxyEndpoint { host: "127.0.0.1".into(), port: self.port.to_string() })) } else { b }
        };
        #[cfg(target_os = "macos")]
        let _ = (&self.dir, self.ready, self.port, s.dark);
        #[cfg(target_os = "linux")]
        {
            let _ = x11::with(win, |_, _| ());
            // Siteler koyu görünüm tercihini GTK ayarından öğrenir
            if let Some(g) = gtk::Settings::default() { gtk::prelude::GtkSettingsExt::set_gtk_application_prefer_dark_theme(&g, s.dark) }
        }
        let v = b.build_as_child(win)?;
        #[cfg(target_os = "linux")]
        let x = {
            use gtk::prelude::WidgetExt;
            use webkit2gtk::WebViewExt;
            use wry::WebViewExtUnix;
            let w = v.webview();
            w.connect_button_press_event(move |_, _| { f8(WebEv::Focus); gtk::glib::Propagation::Proceed });
            // İnternet kesilince WebKit tek satır İngilizce yazı gösterir; yerine açıklama ve Yeniden dene düğmesi konur
            w.connect_load_failed(|v, _, u, e| {
                use gtk::gio::{IOErrorEnum, TlsError};
                if e.matches(webkit2gtk::NetworkError::Cancelled) || !(e.is::<webkit2gtk::NetworkError>() || e.is::<IOErrorEnum>() || e.is::<TlsError>() || e.is::<gtk::gio::ResolverError>()) { return false }
                let m = if e.matches(IOErrorEnum::ProxyNotAllowed) { "Reklam engelleyici bu adresi engelledi." } else if e.is::<TlsError>() { "Sitenin güvenlik sertifikası geçersiz; bağlantı güvenli değil." } else { "Siteye ulaşılamadı. Adresi ve internet bağlantını denetle." };
                v.load_alternate_html(&crate::own::failed(u, m), u, None);
                true
            });
            // WebKit, gösteremediği dosyayı (Word, ZIP) kendiliğinden yok sayar; indirilsin
            w.connect_decide_policy(|_, d, t| {
                use webkit2gtk::{glib::prelude::Cast, PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision, ResponsePolicyDecisionExt};
                let Some(r) = d.dynamic_cast_ref::<ResponsePolicyDecision>().filter(|_| t == PolicyDecisionType::Response) else { return false };
                if r.is_mime_type_supported() { return false }
                d.download();
                true
            });
            x11::with(win, |x, main| x.newest(main)).flatten()
        };
        if std::mem::take(&mut self.wipe) {
            let _ = v.clear_all_browsing_data();
            let _ = v.load_url(s.url);
        }
        Ok(View { v, last: Cell::new(q), shown: Cell::new(true), begun: Cell::new(false), tries: Cell::new(0), fullscreen: false, sound: false, #[cfg(target_os = "linux")] x })
    }
}

impl View {
    /// Yer ve görünürlük yalnızca değiştiyse iletilir
    pub fn place(&self, r: R, show: bool) {
        if show {
            let (b, q) = bounds(r);
            if self.last.replace(q) != q {
                let _ = self.v.set_bounds(b);
                // X boy değişikliğini sonradan bildirince GTK eski yerleşime döner: yan yana açılan sayfa kırpık kalıyordu
                #[cfg(target_os = "linux")]
                {
                    use gtk::prelude::WidgetExt;
                    use wry::WebViewExtUnix;
                    let v = self.v.webview();
                    let k = v.scale_factor().max(1) as u32;
                    let a = gtk::Allocation::new(0, 0, (q.2 / k).max(1) as i32, (q.3 / k).max(1) as i32);
                    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(40), move || if v.allocation() != a { v.size_allocate(&a) });
                }
            }
        }
        if self.shown.replace(show) != show { let _ = self.v.set_visible(show); }
    }
    /// Hiç başlamadan boş biten ilk sayfayı yeniden ister
    pub fn again(&self, u: &str) -> bool {
        let n = self.tries.get();
        if self.begun.get() || n >= 5 || !u.starts_with("http") { return false }
        self.tries.set(n + 1);
        self.load(u);
        true
    }
    pub fn load(&self, u: &str) {
        let _ = self.v.load_url(u);
    }
    pub fn run(&self, js: &str) {
        let _ = self.v.evaluate_script(js);
    }
    /// Video ayarları değişti
    pub fn fluid(&self) {
        self.run(&format!("window[Symbol.for('kizil.akis')]?.({})", wish()));
    }
    pub fn hop(&self, d: i32) {
        self.run(&format!("history.go({d})"));
    }
    pub fn stop(&self) {
        self.run("window.stop()");
    }
    /// Görünümün gerçekten gösterdiği adres; sayfanın bildirdiğine güvenilmez
    pub fn url(&self) -> String {
        self.v.url().unwrap_or_default()
    }
    pub fn reload(&self) {
        let _ = self.v.reload();
    }
    /// Üstündeki küçük pencere kalkınca açılan yeri yeniden çizer (bileşik masaüstü yoksa boş kalırdı)
    #[cfg(target_os = "linux")]
    pub fn redraw(&self) {
        use wry::WebViewExtUnix;
        gtk::prelude::WidgetExt::queue_draw(&self.v.webview());
    }
    pub fn zoom(&self, z: f32) {
        let _ = self.v.zoom(z as f64);
    }
    /// Görünümün pencereleri tuşları dinlesin mi?
    #[cfg(target_os = "linux")]
    fn listen(&self, on: bool) {
        use gtk::{gdk::EventMask, prelude::WidgetExt};
        use wry::WebViewExtUnix;
        let keys = EventMask::KEY_PRESS_MASK | EventMask::KEY_RELEASE_MASK;
        let v = self.v.webview();
        let mut all: Vec<_> = v.toplevel().and_then(|w| w.window()).into_iter().chain(v.window()).collect();
        while let Some(w) = all.pop() {
            // GDK boş maskeyi sunucuya hiç yollamaz; odak olayları maskeyi dolu tutar
            let rest = (w.events() | EventMask::FOCUS_CHANGE_MASK) - keys;
            w.set_events(if on { rest | keys } else { rest });
            all.extend(w.children());
        }
    }
    pub fn focus(&self) {
        #[cfg(target_os = "linux")]
        { self.listen(true); if let Some(x) = self.x { x11::focus(x) } }
        let _ = self.v.focus();
    }
    /// Klavye araç çubuğuna geçsin
    pub fn blur(&self) {
        // GTK'de `focus_parent` klavyeyi yine görünümün kabına verir; orada `grab` ile birlikte bu yeterlidir
        #[cfg(target_os = "linux")]
        self.listen(false);
        #[cfg(not(target_os = "linux"))]
        let _ = self.v.focus_parent();
    }
    pub fn find(&self, t: &str, back: bool) {
        self.run(&format!("window.find({},false,{back},true,false,true,false)", json!(t)));
    }
    pub fn wipe(&self) {
        let _ = self.v.clear_all_browsing_data();
    }
    /// Sitenin çerezlerini siler; kaç tane olduğunu döndürür
    pub fn forget(&self, site: &str) -> usize {
        let l = self.v.cookies().unwrap_or_default();
        let l: Vec<_> = l.iter().filter(|c| c.domain().is_some_and(|d| net::site(d.trim_start_matches('.')) == site)).collect();
        for c in &l { let _ = self.v.delete_cookie(c); }
        l.len()
    }
    /// Sayfanın görünen bölümünün görüntüsünü ister. false: bu sistemde yapılamıyor
    #[cfg(target_os = "linux")]
    pub fn shot(&self, f: impl Fn(Option<(u32, u32, Vec<u8>)>) + 'static) -> bool {
        use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
        use wry::WebViewExtUnix;
        self.v.webview().snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, gtk::gio::Cancellable::NONE, move |r| f(r.ok().and_then(pixels)));
        true
    }
    #[cfg(not(target_os = "linux"))]
    pub fn shot(&self, _: impl Fn(Option<(u32, u32, Vec<u8>)>) + 'static) -> bool { false }
}

/// Görüntüyü düz RGBA piksellere çevirir
#[cfg(target_os = "linux")]
fn pixels(s: gtk::cairo::Surface) -> Option<(u32, u32, Vec<u8>)> {
    use gtk::cairo::{Context, Format, ImageSurface};
    let i = ImageSurface::try_from(s).ok()?;
    let (w, h) = (i.width(), i.height());
    // Kendi yüzeyimize kopyalanır: okuyabilmek için yüzeyin tek sahibi olmak gerekir
    let mut o = ImageSurface::create(Format::Rgb24, w, h).ok()?;
    let c = Context::new(&o).ok()?;
    c.set_source_surface(&i, 0.0, 0.0).ok()?;
    c.paint().ok()?;
    drop(c);
    let row = o.stride() as usize;
    let d = o.data().ok()?;
    let px = d.chunks_exact(row).flat_map(|r| r[..w as usize * 4].chunks_exact(4)).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    Some((w as u32, h as u32, px))
}

/// Bizim motorun henüz kaldıramadığı bilinen uygulama siteleri; doğrudan sistem motorunda açılır.
/// Listede olmayanlar KızılFire'da açılır; sorun çıkınca öteki motor yalnızca önerilir.
pub fn heavy(u: &url::Url) -> bool {
    const SITES: &str = " google.com google.com.tr gmail.com instagram.com facebook.com messenger.com whatsapp.com threads.net x.com twitter.com t.co tiktok.com telegram.org discord.com discord.gg snapchat.com reddit.com linkedin.com twitch.tv kick.com netflix.com disneyplus.com primevideo.com blutv.com exxen.com gain.tv puhutv.com tabii.com hbomax.com max.com mubi.com spotify.com soundcloud.com deezer.com icloud.com live.com office.com outlook.com sharepoint.com teams.com skype.com zoom.us notion.so notion.com trello.com slack.com figma.com canva.com chatgpt.com openai.com claude.ai claude.com anthropic.com copilot.com perplexity.ai deepl.com amazon.com amazon.com.tr trendyol.com hepsiburada.com gittigidiyor.com sahibinden.com letgo.com dolap.com shein.com ebay.com ebay.co.uk etsy.com booking.com obilet.com biletix.com flypgs.com yemeksepeti.com getir.com sokmarket.com.tr mediamarkt.com.tr vatanbilgisayar.com turkiye.gov.tr eba.gov.tr ziraatbank.com.tr isbank.com.tr garantibbva.com.tr yapikredi.com.tr akbank.com vakifbank.com.tr halkbank.com.tr qnb.com.tr denizbank.com teb.com.tr enpara.com papara.com paypal.com binance.com tradingview.com ea.com riotgames.com chess.com duolingo.com kahoot.it quizlet.com khanacademy.org udemy.com coursera.org scratch.mit.edu replit.com codepen.io stackblitz.com dropbox.com mega.nz wetransfer.com box.com maps.me speedtest.net beinsports.com.tr ";
    // Tanıtım sayfaları bizim motorda düzgün açılanlar: yalnızca kök adresleri. Uygulamaları ve internet şubeleri
    // (`app.slack.com`, `web.telegram.org`, `isube.…`) sistem motorunda kalır
    const FRONT: &str = " discord.com slack.com zoom.us telegram.org notion.com isbank.com.tr akbank.com vakifbank.com.tr halkbank.com.tr ziraatbank.com.tr garantibbva.com.tr qnb.com.tr denizbank.com enpara.com ";
    let Some(h) = u.host_str() else { return false };
    let s = net::site(h);
    if h.trim_start_matches("www.") == s && FRONT.contains(&format!(" {s} ")) { return false }
    // Uygulaması aynı adreste olanların yalnız kapısı bizdedir: `trello.com/`, `canva.com/tr_tr/`
    let door = u.path().trim_matches('/');
    if matches!(&*s, "trello.com" | "canva.com") && h.trim_start_matches("www.") == s && (door.is_empty() || matches!(door.len(), 2 | 5) && door.bytes().enumerate().all(|(i, c)| if i == 2 { matches!(c, b'_' | b'-') } else { c.is_ascii_alphabetic() })) { return false }
    // Betiksiz de çalışan özel sürümler bizim motorda kalır
    if matches!(h, "old.reddit.com" | "lite.duckduckgo.com" | "html.duckduckgo.com") { return false }
    // PhET'in simülasyonları +Fire ile bizim motorda açılır; sitenin tanıtım sayfaları sistem motorunda.
    // 3B çizim (motor/gl) macOS'ta yok: oradaki 3B simülasyonlar da sistem motorunda
    if phet(h) { return sim(u).is_none() || cfg!(target_os = "macos") && solid(u) }
    SITES.contains(&format!(" {s} ")) || SITES.contains(&format!(" {} ", h.trim_start_matches("www.")))
}

/// Google robot denetimine kendi motorumuzda düştüyse istenen asıl adres. Sistem motorunun kendi çerezleri var:
/// denetim sayfası değil asıl sayfa ona sorulur, denetim gerekiyorsa Google orada yine gösterir
pub fn asked(u: &url::Url) -> url::Url {
    let own = |x: &url::Url| x.scheme() == "https" && x.host_str().is_some_and(|h| net::site(h).starts_with("google."));
    if !own(u) || !u.path().starts_with("/sorry/") { return u.clone() }
    u.query_pairs().find(|q| q.0 == "continue").and_then(|q| url::Url::parse(&q.1).ok()).filter(|x| own(x) && !x.path().starts_with("/sorry/")).unwrap_or_else(|| u.clone())
}

const PHET: &str = "phet.colorado.edu";
fn phet(h: &str) -> bool {
    h == PHET || cfg!(feature = "cek") && std::env::var("PHET").is_ok_and(|x| x == h)
}
/// Bilinen 3B simülasyonlar
pub fn solid(u: &url::Url) -> bool {
    sim(u).is_some_and(|s| matches!(s, "molecule-shapes" | "molecule-shapes-basics" | "build-a-molecule" | "density" | "buoyancy" | "buoyancy-basics"))
}
/// Adres bir PhET simülasyonuysa adı
pub fn sim(u: &url::Url) -> Option<&str> {
    let mut p = u.path_segments().filter(|_| u.host_str().is_some_and(phet))?;
    if (p.next(), p.next()) != (Some("sims"), Some("html")) { return None }
    p.next().filter(|s| !s.is_empty())
}
/// Motor seçiminin hatırlandığı ad: site. Simülasyonlar tek tek hatırlanır, birinin geçişi ötekileri etkilemez
pub fn key(u: &url::Url) -> String {
    sim(u).map_or_else(|| net::site(u.host_str().unwrap_or("")), |s| format!("{PHET}/{s}"))
}

/// "+Fire": betiklerini V8'in çalıştırdığı siteler. V8 makine kodu ürettiği için çok hızlıdır; KızılFire'ın sayfaları ayrı
/// süreçte olmadığından yalnızca güvenilen sitelerde ve şifreli bağlantıda kullanılır.
pub fn fire(u: &url::Url) -> bool {
    if cfg!(feature = "cek") && std::env::var_os("ATES").is_some() { return true }
    let Some(h) = u.host_str().filter(|_| u.scheme() == "https" && u.port().is_none()) else { return false };
    matches!(net::site(h).as_str(), "youtube.com" | "youtube-nocookie.com") || matches!(h, "youtube.googleapis.com" | PHET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        for s in ["https://trello.com/b/abc/pano", "https://www.canva.com/design/x/edit", "https://www.canva.com/tr_tr/ai", "https://mail.google.com/", "https://www.booking.com/x", "https://web.whatsapp.com", "https://giris.turkiye.gov.tr/", "https://phet.colorado.edu/tr/", "https://sube.akbank.com/", "https://app.slack.com/", "https://web.telegram.org/k/"] { assert!(heavy(&u(s)), "{s}") }
        assert_eq!(heavy(&u("https://phet.colorado.edu/sims/html/density/latest/density_tr.html")), cfg!(target_os = "macos"));
        for s in ["https://www.youtube.com/watch?v=1", "https://youtu.be/abc", "https://m.youtube.com/", "https://www.youtube-nocookie.com/embed/x", "https://www.akbank.com/", "https://trello.com/", "https://www.canva.com/tr_tr/", "https://www.notion.com/", "https://telegram.org/", "https://store.steampowered.com/", "https://www.n11.com/", "https://tr.wikipedia.org/", "https://old.reddit.com/", "https://youtube.com.kotu.net/", "https://sozluk.gov.tr/", "https://phet.colorado.edu/sims/html/ph-scale/latest/ph-scale_tr.html"] { assert!(!heavy(&u(s)), "{s}") }
        assert_eq!(key(&u("https://phet.colorado.edu/sims/html/ph-scale/latest/ph-scale_tr.html")), "phet.colorado.edu/ph-scale");
        assert_eq!(key(&u("https://phet.colorado.edu/tr/simulations/ph-scale")), "colorado.edu");
    }
    #[test]
    fn robot_check() {
        let ask = |s: &str| asked(&url::Url::parse(s).unwrap()).to_string();
        assert_eq!(ask("https://www.google.com/sorry/index?continue=https://www.google.com/search%3Fq%3Dkedi&q=EgS"), "https://www.google.com/search?q=kedi");
        for s in ["https://www.google.com/sorry/index?continue=https://kotu.com/&q=E", "https://www.google.com/sorry/index?continue=javascript:1", "https://www.google.com/search?q=a&continue=https://www.google.com/x", "https://kotu.com/sorry/index?continue=https://www.google.com/"] { assert_eq!(ask(s), s) }
    }
    #[test]
    fn blocker_files() {
        let d = std::env::temp_dir().join(format!("kizil-kural-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let r = rules(&d, true).unwrap().join("engelleyici");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(r.join("rules.json")).unwrap()).unwrap();
        let l = v.as_array().unwrap();
        assert!(l.len() > 15_000);
        // Kimlikler benzersiz olmalı, yoksa eklenti hiç yüklenmez
        let ids: std::collections::HashSet<_> = l.iter().map(|x| x["id"].as_u64().unwrap()).collect();
        assert_eq!(ids.len(), l.len());
        assert_eq!(std::fs::read_to_string(rules(&d, false).unwrap().join("engelleyici/rules.json")).unwrap(), "[]");
        let _ = std::fs::remove_dir_all(&d);
    }
}
