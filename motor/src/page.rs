// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sekme işçisi. Her sekmenin sayfası kendi iş parçacığında okunur, yerleştirilir ve çizim listesine çevrilir.
//! Bir sayfa çökerse ya da takılırsa pencere ve öteki sekmeler etkilenmez.
use crate::{
    cerceve::{self, note, Down, Nest, Nests, Perch, Role, Up},
    canvas::{self, Board},
    css::{self, Env, Media, Rgba, Selector, Sheet},
    dom::{Data, Dom, Id, SHADE},
    eklenti::{self, Guest},
    html,
    layout::{self, option_value, Layouter, Natural},
    net::{self, Kind, Net, Req, Resp},
    paint::{self, Builder, It, List, Pics, Shots, FILM, FRAME, LIVE, R},
    shot::{self, Shot},
    style::{self, Cascade, Display, Looks, Pos, Set, Style},
    sound::{self, Sound},
    film::{Film, Note},
    svg::{self, Art, Look, Maker, Memo, Sprite},
    text::{Fonts, Shaper},
    uzak::{self, Kutu, News},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    panic::{catch_unwind, AssertUnwindSafe},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use url::Url;
use ates::{Args, Halt, V};

#[path = "js.rs"]
mod js;
#[cfg(feature = "cek")]
pub use js::trial;
use js::{Job, Js};

/// Çizimle giden bağlantı tablosunda, adres yerine yazı kutusunu gösteren işaret
pub const FIELD: &str = "\u{1}";
/// Farenin yazı kutusunda yaptığı iş: basma, sürükleme, çift ve üçlü tıklama, Shift ile basma, sağ tık
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sweep { Down, Drag, Word, All, Shift, Right }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key { Back, Del, Left, Right, Up, Down, Home, End, Enter, Tab, BackTab, Esc }

/// Farenin ya da parmağın ham hareketi
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mouse {
    pub kind: Act,
    pub x: f32,
    pub y: f32,
    /// 0 sol, 1 orta, 2 sağ
    pub button: u8,
    /// Basılı duran tuşlar: 1 sol, 2 sağ, 4 orta
    pub held: u8,
    /// 1 Ctrl, 2 Shift, 4 Alt, 8 Super
    pub mods: u8,
    /// Tekerleğin çevrildiği uzaklık
    pub by: (f32, f32),
    /// Parmağın numarası; fare: 0
    pub finger: u32,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act { Move, Down, Up, Wheel, Leave }
/// Klavyenin ham hali: adlar tarayıcı ölçünlerindeki gibidir ("ArrowLeft", "KeyA")
#[derive(Debug, Clone, Default)]
pub struct Press {
    pub down: bool,
    pub name: String,
    pub code: String,
    pub num: u32,
    /// `Mouse::mods` ile aynı
    pub mods: u8,
    pub again: bool,
    /// 1 sol, 2 sağ, 3 sayı takımı
    pub side: u8,
    /// Sayfa tuşu kullanmazsa yazı alanında yapılacak iş
    pub edit: Option<Key>,
    pub text: Option<String>,
}

/// Dosya kutusuna bir seferde en çok bu kadar bayt (kutuya giden iletinin sınırı 100 MB)
pub const HEFTY: usize = 80 << 20;
/// Kullanıcının bir dosya kutusu için seçtiği dosya
#[derive(Clone, Debug, PartialEq)]
pub struct Doc { pub name: String, pub kind: String, /** son değişiklik, ms */ pub time: f64, pub data: Vec<u8> }

/// Dosyalı formun gövdesi ve türü. `sent`: dosya kutularının `q` içindeki yeri ve dosyaları
fn multipart(q: &[(String, String)], sent: &[(usize, &[Doc])]) -> (Vec<u8>, String) {
    // Adlardaki tırnak ve satır sonu kaçırılır, yoksa bir dosya adı forma sahte alan ekleyebilirdi
    let safe = |t: &str| t.replace('"', "%22").replace('\r', "%0D").replace('\n', "%0A");
    let mut r = [0u8; 16];
    let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut r);
    let edge = format!("----Kizil{}", r.iter().map(|b| format!("{b:02x}")).collect::<String>());
    let mut o = vec![];
    for (i, (k, v)) in q.iter().enumerate() {
        let none = [Doc { name: String::new(), kind: "application/octet-stream".into(), time: 0.0, data: vec![] }];
        let Some((_, l)) = sent.iter().find(|s| s.0 == i) else {
            let v = v.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n");
            o.extend(format!("--{edge}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{v}\r\n", safe(k)).into_bytes());
            continue;
        };
        for d in if l.is_empty() { &none } else { *l } {
            o.extend(format!("--{edge}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n", safe(k), safe(&d.name), if d.kind.is_empty() { "application/octet-stream" } else { &d.kind }).into_bytes());
            o.extend_from_slice(&d.data);
            o.extend_from_slice(b"\r\n");
        }
    }
    o.extend(format!("--{edge}--\r\n").into_bytes());
    (o, format!("multipart/form-data; boundary={edge}"))
}

/// Seçim kutusunda ne yapılacağı: yalnız bu, bu da, bu değil, sayfadaki ilk hâl
#[derive(Clone, Copy, PartialEq)]
pub enum Pick { Only, On, Off, Clear }

/// Değeri yazılmaz, açılan pencereden seçilir
fn picks(kind: &str) -> bool { matches!(kind, "date" | "month" | "week" | "time" | "datetime-local" | "color") }
/// Tarih ve saat değerinin kutuda görünen hâli; değer yoksa biçimi
pub fn dated(kind: &str, v: &str) -> Option<(String, bool)> {
    let form = match kind { "date" => "gg.aa.yyyy", "month" => "aa.yyyy", "week" => "Hafta --, ----", "time" => "--:--", "datetime-local" => "gg.aa.yyyy --:--", _ => return None };
    let day = |v: &str| { let p: Vec<&str> = v.split('-').collect(); match p[..] { [y, m, d] if p.iter().all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) => Some(format!("{d}.{m}.{y}")), _ => None } };
    let clock = |v: &str| (v.len() >= 5 && v.bytes().all(|b| b.is_ascii_digit() || matches!(b, b':' | b'.')) && v.as_bytes()[2] == b':').then(|| v.to_string());
    let t = match kind {
        "date" => day(v),
        "time" => clock(v),
        "month" => v.split_once('-').map(|(y, m)| format!("{m}.{y}")),
        "week" => v.split_once("-W").map(|(y, w)| format!("Hafta {w}, {y}")),
        _ => v.split_once(['T', ' ']).and_then(|(d, t)| Some(format!("{} {}", day(d)?, clock(t)?))),
    };
    Some(t.map_or((form.into(), true), |t| (t, false)))
}

pub enum Cmd {
    Go(Req),
    /// Programın kendi sayfası
    Own(Url, String),
    /// Görünen alan (css pikseli) ve ekran ölçeği
    Size(f32, f32, f32),
    /// Kaydırma yeri; yalnızca yakındaki resimler açık tutulur
    View(f32),
    /// Sayfanın içindeki bir alan kaydırıldı
    Roll(Id, f32, f32),
    /// Tıklanan bağlantı ya da düğme (varsa) ve sayfadaki yer
    Click { node: Option<Id>, x: f32, y: f32, new: bool },
    /// Farenin sayfadaki yeri (yalnızca isteyen sayfalara gönderilir)
/// Fare yazı kutusunda basıldı, sürüklendi ya da çift tıklandı
    Sweep(f32, f32, Sweep),
    Hover(f32, f32),
    /// Ham fare hareketi: `Scene::raw` olan sayfalarda Click ve Hover yerine bu gönderilir
    Mouse(Mouse),
    /// Son sahne ekrana çizildi; betik bir sonraki kareyi hazırlayabilir
    Drawn,
    /// Ham klavye: `Scene::raw` olan sayfalarda Key ve Text yerine bu gönderilir
    Press(Press),
    /// Aynı belge içinde geri/ileri (history.pushState)
    /// Kaç kayıt geri ya da ileri gidildiğiyle
    Pop(Url, i32),
    /// Sayfa Chromium'da açılsın mı kararı kullanıcıya kaldı; bir daha önerme
    Settle,
    Key(Key),
    Text(String),
    Choose(Id, String),
    /// Dosya kutusu için kullanıcının seçtikleri
    Files(Id, Vec<Doc>),
    /// Kayıtlı girişi sayfadaki kutulara yazar
    Fill(Box<crate::vault::Login>),
    Dark(bool),
    /// Okuma modu: sayfanın asıl yazısını ister (`Ev::Article`)
    Read,
    Show(bool),
    /// Pencere sayfa için tam ekrana geçti ya da tam ekrandan çıktı
    Full(bool),
    Stop,
    /// Sekme kapandı
    Bye,
    /// Kutudaki işçiye: açılacak sayfa, geçmişteki kaydın yerine mi, kaçıncı yönlendirme
    Take(Resp, bool, u32),
    /// Kutudaki işçiye: başka sayfaya geçiliyor
    Leave,
    /// Kutudan haber
    Kutu(News),
    /// İçteki sayfadan
    Nest(Id, Down),
    /// Dıştaki sayfadan ileti: gönderenin kaynağı ve içerik
    Above(String, Vec<u8>),
    /// Aynı sayfanın içindeki başka bir sayfadan ileti: onun numarası, kaynağı, içerik
    Beside(Id, String, Vec<u8>),
    /// Kutudaki işçiye: sayfa başka bir sayfanın içinde açılacak
    Perch(Option<Perch>),
    #[cfg(test)]
    Boom,
    Net(u64, What),
    /// Kutudaki işçiye: açılacak sayfaya girecek eklentiler
    Guests(Vec<Guest>),
    /// Eklenti açık sayfada iş yapacak: ne yapacağı; içteki sayfalarda da mı
    Visit(Box<Guest>, String, bool),
    /// Eklentiye yanıt ya da olay: kimliği, içeriği
    Ext(String, String),
    /// Eklentinin biçimi eklenir ya da kaldırılır; içteki sayfalarda da mı
    Paint(String, bool, bool),
}
pub enum What {
    Page(Result<Resp, String>, Url),
    Css(u64, Option<String>),
    Script(Id, Option<String>, /** arkada derlenmiş hâli */ Option<(String, Vec<u8>)>),
    /// (istenen adres, yanıtın adresi ve içeriği, JSON mu)
    Module(String, Option<(String, String)>, bool),
    Fetch(u32, Result<Resp, String>),
    /// Çözülen ses dosyası
    Heard(u32, Option<web_audio_api::AudioBuffer>),
    /// Ses kaynağı sustu
    Hushed(u32),
    /// Betiğin akan isteği
    Flow(u32, net::Flow),
    /// Arka plan işçisinden ileti (işçide 0: sahibinden); boş: işçi çöktü
    Crew(u32, Vec<u8>),
    /// Video oynatıcısının durumu değişti
    Film(Id),
    /// Engelleyicinin durdurduğu resim
    Ad(Arc<str>),
    Img(Arc<str>, Option<(Arc<Vec<u8>>, Natural)>),
    Pic((Arc<str>, u32, u32), Option<Vec<[u8; 4]>>),
    Icon(Vec<[u8; 4]>),
    /// Simge dosyası (SVG parçaları)
    Sprite(Arc<str>, Option<Arc<Dom>>),
    /// Yazı tipi dosyası (kuraldaki adresler, açılmış içerik)
    Font(Vec<String>, Option<(Vec<u8>, crate::text::Icons)>),
}

pub enum Ev {
    /// `swap`: geçmişte yeni kayıt açma, sonuncunun yerine geç
    Commit { url: Url, own: bool, swap: bool },
    Title(String),
    /// Sayfanın yazısı: başlığı ve bölümleri (`dom::Dom::article`)
    Article(String, Vec<(u8, String)>),
    /// Sekmenin sayfasını çalıştıran sürecin numarası
    Pid(u32),
    Icon(Vec<[u8; 4]>),
    Progress(f32),
    Scene(Arc<Scene>),
    Scroll(f32),
    Error(Url, String),
    /// `view`: PDF, video ya da ses; sistem motoru gösterebilir
    File { name: String, size: u64, req: Req, view: bool },
    /// Sayfanın kendi hazırladığı dosya (blob: bağlantısı)
    Keep { name: String, data: Vec<u8> },
    Menu { node: Id, at: R, opts: Vec<(String, String)> },
    /// Dosya kutusuna basıldı: seçme penceresi açılsın. Sayfa yalnızca kullanıcının orada seçtiklerini görür
    Pick { node: Id, accept: String, multi: bool },
    Open(Req, bool),
    /// kizil: adresi
    Own(Url, bool),
    Say(String),
    Copy(String),
    /// Sayfa kendi adresini değiştirdi (yeni geçmiş kaydı mı?)
    Moved(Url, bool),
    Hop(i32),
    /// Bu sayfa tam bir tarayıcı motoru istiyor (nedeni)
    /// `must`: sayfa KızılFire'da kullanılamıyor; değilse yalnızca önerilir
    Need(String, bool),
    /// Videonun yeni karesi hazır (resim anahtarı)
    Film(Arc<str>),
    /// Sayfa bütün ekranı istiyor ya da bırakıyor
    Full(bool),
    /// Farenin altındaki öğenin imleci (CSS adı)
    Cursor(&'static str),
    /// Sayfa sağ tıkla ilgilenmedi, tarayıcının menüsü açılsın
    Context,
    /// Sayfa parmağın hareketini kendi kullanıyor; kaydırma yapılmasın
    Mine(u32),
    /// Sayfa tekerleği ya da tuşu kullanmadı: sayfa kayabilir
    Turn(f32, f32),
    Spare(String, u8),
    Crash,
    /// İçteki sayfayla ilgili istek (src/cerceve.rs)
    Nest(Id, Nest),
    /// Bu sayfayı içine alan sayfaya
    Up(Up),
    // ---- kutudaki işçiden penceredekine; pencereye ulaşmaz ----
    /// Sayfa kendisi başka adrese gidiyor: `Cmd::Take` ile aynı sıra
    Load(Req, bool, u32),
    /// Açılan resim; sahneler ondan yalnızca anahtarıyla söz eder
    Pic((Arc<str>, u32, u32), Vec<[u8; 4]>),
    /// Çizim alanının son gidenden beri değişen yerleri
    Patch { key: (Arc<str>, u32, u32), lines: Vec<shot::Line>, from: Arc<resvg::tiny_skia::Pixmap> },
    /// Sayfa arka plana geçti, çizdikleri bırakılabilir
    Bare,
    /// Eklentinin sayfadaki yüzünden: kimliği, sayfanın adresi, ne istediği
    Ext(String, String, String),
}

pub struct Scene {
    /// Yerleşim değişmediyse eski sahneyle aynı nesnedir
    pub list: Arc<List>,
    pub pics: Pics,
    pub links: Arc<HashMap<Id, String>>,
    pub h: f32,
    pub w: f32,
    pub k: f32,
    pub back: Rgba,
    pub focus: Option<Id>,
    /// Betiklerin dinlediği olaylar: 1 tıklama, 2 fare gezinmesi, 4 klavye, 8 kaydırma
    pub live: u8,
    /// Görüntü ekranda kaldıkça sayfanın yazı tipleri bırakılmaz
    pub faces: Vec<Arc<crate::text::Web>>,
    /// Şifresiz bağlantıda parola kutusu var
    pub risky: bool,
    /// Sayfa farenin ham hareketlerini istiyor (sürükleme, basılı tutma)
    pub raw: bool,
}

pub const ICON: u32 = 32;

pub struct Ctx {
    pub net: Arc<Net>,
    pub fonts: Arc<Fonts>,
    pub rt: tokio::runtime::Handle,
    pub js: AtomicBool,
    /// Sitelerin localStorage alanı: kaynak → anahtar → değer. Diske hatir.rs yazar.
    pub shelf: std::sync::Mutex<HashMap<String, HashMap<String, String>>>,
    /// Betikli web sayfaları kapalı bir süreçte açılsın (src/uzak.rs)
    pub kutu: bool,
}

impl Ctx {
    /// Sayfanın localStorage ya da sessionStorage alanı; ikincisi sekmeye özeldir. `at.1`: başka sitenin içindeyse o site
    fn shelf<R>(&self, (tab, part): &(String, Option<Arc<str>>), session: bool, at: &Url, f: impl FnOnce(&mut HashMap<String, String>) -> R) -> R {
        let k = format!("{}{}{}", if session { tab } else { "" }, part.as_ref().map_or(String::new(), |p| format!("{p}|")), at.origin().ascii_serialization());
        let mut m = self.shelf.lock().unwrap_or_else(|e| e.into_inner());
        // Yer kalmayınca önce sekmelere ve gömülü sayfalara ait olanlar gider
        if m.len() > 400 && !m.contains_key(&k) {
            if let Some(o) = m.keys().min_by_key(|k| k.starts_with("http")).cloned() { m.remove(&o); }
        }
        f(m.entry(k).or_default())
    }
    pub fn seed(&self, tab: &(String, Option<Arc<str>>), session: bool, at: &Url) -> Vec<(String, String)> {
        if let Some(l) = self.net.link() { return l.seed(session) }
        self.shelf(tab, session, at, |m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
    }
    /// `v` yoksa siler; ad da boşsa hepsini
    pub fn keep(&self, tab: &(String, Option<Arc<str>>), session: bool, at: &Url, k: String, v: Option<String>) {
        if let Some(l) = self.net.link() { return l.keep(session, k, v) }
        if !session { net::KEPT.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
        self.shelf(tab, session, at, |m| match v {
            None => if k.is_empty() { m.clear() } else { m.remove(&k); },
            Some(v) => if m.values().map(|v| v.len()).sum::<usize>() < 5_000_000 { m.insert(k, v); }
        })
    }
}

/// Bilinen imleç adları (CSS)
pub const CURSORS: [&str; 25] = ["pointer", "text", "move", "grab", "grabbing", "crosshair", "none", "wait", "help", "not-allowed", "ew-resize", "ns-resize", "nesw-resize", "nwse-resize", "col-resize", "row-resize", "e-resize", "w-resize", "n-resize", "s-resize", "default", "progress", "zoom-in", "zoom-out", "all-scroll"];
/// Sayfada çalışacak betik var mı
fn active(s: &[u8]) -> bool {
    let has = |w: &[u8]| s.windows(w.len()).any(|x| x == w);
    // Video ve sesin düğmeleri de betikle çalışır (medya.js)
    s.windows(7).any(|w| w.eq_ignore_ascii_case(b"<script") || [b"<video", b"<audio"].iter().any(|t| w[..6].eq_ignore_ascii_case(*t))) || has(b"javascript:") || handled(s)
}
/// Olay özniteliği (`<body onload="…">`, `onclick=…`) taşıyan sayfanın `<script>` öğesi olmayabilir: banka onayı böyle gönderilir
fn handled(s: &[u8]) -> bool {
    s.windows(3).enumerate().any(|(i, w)| w[0].is_ascii_whitespace() && w[1..].eq_ignore_ascii_case(b"on") && {
        let r = &s[i + 3..];
        let n = r.iter().take_while(|c| c.is_ascii_alphabetic()).count();
        n > 2 && r[n..].iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'=')
    })
}

/// Derin iç içe betiklerin yığını taşırmaması için ayrılan yer. Yalnızca adres alanıdır, kullanılmayan kısmı bellek tüketmez.
const STACK: usize = if cfg!(target_pointer_width = "64") { 256 << 20 } else { 48 << 20 };

/// Sekmenin işçisine giden kanal; bırakılınca işçi sonlanır ve belleği geri verilir
pub struct Worker(Sender<Cmd>);
impl Worker {
    pub fn send(&self, c: Cmd) -> Result<(), ()> {
        self.0.send(c).map_err(drop)
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.send(Cmd::Bye);
    }
}

/// Arka plan işçisi (Worker): görünmeyen bir sayfa. Kendi iş parçacığında ve kendi betik motorunda, sahibinin sürecinde çalışır
struct Crew { to: Worker, stop: Arc<AtomicBool> }
impl Drop for Crew {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}
/// İşçinin sahibi: iletileri oraya gider
pub struct Boss { tx: Sender<Cmd>, gen: u64, id: u32, pub stop: Arc<AtomicBool>, pub name: String, pub url: String }
/// Bir sayfanın aynı anda çalıştırabileceği işçi
const CREW: usize = 32;

/// İşçiyi başlatır. `at`: betiğin adresi, `home`: sahibinin adresi
fn hire(ctx: Arc<Ctx>, boss: Boss, blobs: Blobs, tab: String, home: Url, at: Url, module: bool) -> Crew {
    let (tx, rx) = channel();
    let (back, stop) = (tx.clone(), boss.stop.clone());
    let spawn = std::thread::Builder::new().name("isci".into()).stack_size(STACK).spawn(move || {
        let mut p = Page::new(ctx, back, Box::new(|_| {}), false);
        let (say, gen, id) = (boss.tx.clone(), boss.gen, boss.id);
        (p.boss, p.blobs, p.tab, p.shown) = (Some(boss), blobs, tab, true);
        let u = at.as_str().replace('&', "&amp;").replace('"', "&quot;");
        // Göreli adresler betiğin yanından çözülür; sayfanın kendi hazırladığı betikte sahibinin adresinden
        let base = if at.scheme().starts_with("http") { format!("<base href=\"{u}\">") } else { String::new() };
        let me = Rc::new(RefCell::new(p));
        let r = catch_unwind(AssertUnwindSafe(|| {
            me.borrow_mut().open(home, &format!("{base}<script{} src=\"{u}\"></script>", if module { " type=module" } else { "" }), false);
            run(&me, &rx)
        }));
        let _ = catch_unwind(AssertUnwindSafe(move || drop(me)));
        if r.is_err() { let _ = say.send(Cmd::Net(gen, What::Crew(id, vec![]))); }
    });
    drop(spawn);
    Crew { to: Worker(tx), stop }
}

pub fn start(ctx: Arc<Ctx>, dark: bool, out: impl Fn(Ev) + Send + 'static) -> Worker { launch(ctx, dark, out, None) }
/// `role`: başka bir sayfanın içinde açılıyorsa oradaki yeri
pub fn launch(ctx: Arc<Ctx>, dark: bool, out: impl Fn(Ev) + Send + 'static, role: Option<Arc<Role>>) -> Worker {
    let (tx, rx) = channel();
    let back = tx.clone();
    let nests = Nests::new(ctx.clone(), tx.clone(), dark, role.clone(), Box::new(out));
    let spawn = std::thread::Builder::new().name("sekme".into()).stack_size(STACK).spawn(move || {
        let mut size = (1000.0, 700.0, 1.0);
        let mut dark = dark;
        loop {
            let hear = |n: &Nests| -> Box<dyn Fn(Ev) + Send> { let n = n.clone(); Box::new(move |e| n.hear(e)) };
            let twin = nests.clone();
            let mut p = Page::new(ctx.clone(), back.clone(), hear(&nests), dark);
            p.twin = Box::new(move || hear(&twin));
            (p.nests, p.role) = (Some(nests.clone()).filter(|_| !p.boxed), role.clone());
            (p.vw, p.vh, p.k) = size;
            let me = Rc::new(RefCell::new(p));
            let r = catch_unwind(AssertUnwindSafe(|| run(&me, &rx)));
            if let Ok(p) = me.try_borrow() { (size, dark) = ((p.vw, p.vh, p.k), p.dark) }
            // Yarım kalmış sayfa bırakılırken yeni bir hata çıkmasın
            let _ = catch_unwind(AssertUnwindSafe(move || drop(me)));
            match r {
                Ok(()) => return,
                Err(_) => nests.hear(Ev::Crash),
            }
        }
    });
    drop(spawn);
    Worker(tx)
}

fn run(me: &Rc<RefCell<Page>>, rx: &Receiver<Cmd>) {
    let mut js: Option<Js> = None;
    loop {
        let due = me.borrow().due();
        let c = match due {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
        };
        {
            let mut p = me.borrow_mut();
            match c {
                Ok(Cmd::Bye) => return,
                Ok(c) => p.cmd(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            // Birikmiş istekler tek seferde ele alınır (fare ve kaydırma çok sık gelir)
            for _ in 0..60 {
                match rx.try_recv() { Ok(Cmd::Bye) => return, Ok(c) => p.cmd(c), Err(_) => break }
            }
        }
        // Betikler sayfa kilitli değilken çalışır; uzun iş kuyruğu kullanıcıyı bekletmez
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(40) {
            me.borrow_mut().pump();
            let Some(j) = me.borrow_mut().jobs.pop_front() else { break };
            let own = matches!(j, Job::Rest);
            js::step(me, &mut js, j);
            // Betik yeniden iş yaptıysa bir süre sonra yeniden bakılır
            if !own { let mut p = me.borrow_mut(); if p.phase == 2 && p.rest.is_none() { p.rest = Some(Instant::now() + Duration::from_secs(if p.lean == 0 { 2 } else { 30 })) } }
        }
        let mut p = me.borrow_mut();
        p.repose();
        if !p.scripting && js.is_some() {
            let _ = catch_unwind(AssertUnwindSafe(|| js = None));
        }
        p.settle();
    }
}

/// Sayfanın içindeki sayfa: (yazılan içerik, adres, kısıtlar), boyu, gerçekten açık mı
struct Inside { key: (Option<String>, String, Option<String>), size: (f32, f32), open: bool, done: bool }

/// Çizim alanlarının ekrana yetişip yetişmediği
#[derive(Default)]
struct Pace {
    last: Option<Instant>,
    /// Bu karede çizim alanlarına harcanan süre
    work: Duration,
    late: u32,
    /// Büyük alanlar yarı çözünürlükte çizilir
    poor: bool,
}
impl Pace {
    /// Art arda gelen karelerin çoğu gecikiyorsa ve zamanın önemli bölümü piksellere gidiyorsa çözünürlük düşürülür
    fn step(&mut self) {
        let work = std::mem::take(&mut self.work);
        if work.is_zero() || self.poor { return }
        let now = Instant::now();
        let gap = self.last.replace(now).map_or(Duration::ZERO, |l| now - l);
        // Uzun ara, sayfanın beklediği anlamına gelir
        if gap > Duration::from_millis(400) { self.late = 0; return }
        self.late = if gap > Duration::from_millis(19) && work * 3 > gap { self.late + 2 } else { self.late.saturating_sub(1) };
        self.poor = self.late >= 50;
    }
}

struct Page {
    ctx: Arc<Ctx>,
    /// İçteki sayfaları tutan; yalnızca penceredeki işçide
    nests: Option<Nests>,
    /// Bu sayfa başka bir sayfanın içindeyse oradaki yeri, betiğinin bildiği ve kayıtlarının bölümü
    role: Option<Arc<Role>>,
    perch: Option<Perch>,
    part: Option<Arc<str>>,
    told: bool,
    /// Belgedeki iframe'ler (belgenin sürümü, gizliler de açıldı mı) ve açılmış olanlar
    framed: bool,
    frames: HashMap<Id, Inside>,
    frame_ids: Vec<Id>,
    frame_ver: Option<(u64, bool)>,
    /// Betiğin yazdığı iç sayfalar; uzakta olsa da hemen açılacaklar
    blank: HashMap<Id, String>,
    hasty: HashSet<Id>,
    /// Farenin içinde olduğu iç sayfa, düğme onun içinde mi basılı, klavye hangisinde
    inner: Option<Id>,
    pulled: bool,
    /// Fareyle çekilen sürgü
    pulls: Option<Id>,
    keys: Option<Id>,
    pressed: Option<(f32, f32)>,
    /// Açılan bağlantının hedefi
    aim: Option<String>,
    /// Sekmenin adı: sessionStorage alanı buna göre ayrılır
    tab: String,
    /// Bu işçi kutunun içinde
    boxed: bool,
    /// Sayfa kutudaysa kutusu: bu işçi yalnızca gezinmeyi yürütür, gerisini oraya iletir
    far: Option<Kutu>,
    /// Gidilen sitenin kutusu; yanıt beklenirken hazırlanır
    next: Option<Kutu>,
    /// Kutunun kapandığı duyulana kadar bekleyen sayfa
    wait: Option<Resp>,
    tx: Sender<Cmd>,
    out: Box<dyn Fn(Ev) + Send>,
    sh: Shaper,
    gen: u64,
    /// Kapanınca sayfanın süren istekleri bırakılır
    life: Arc<tokio::sync::Semaphore>,
    /// Süren gezinmenin numarası; eski sayfa yenisi gelene kadar yaşar
    trip: u64,
    url: Url,
    own: bool,
    /// Adres çubuğundaki adres (`url` göreli bağlantıların kökü)
    addr: Url,
    dom: Option<Dom>,
    css: Vec<Slot>,
    slots: u64,
    imports: usize,
    sheets_left: usize,
    css_until: Instant,
    /// Belleğin toparlanacağı an, son toparlanmadan kalan betik belleği ve kullanıcının son hareketi
    rest: Option<Instant>,
    lean: usize,
    moved: Instant,
    sizes: Noted<Arc<str>, Natural>,
    bytes: HashMap<Arc<str>, Arc<Vec<u8>>>,
    asked: HashSet<Arc<str>>,
    /// Engelleyicinin durdurduğu resimler
    ads: HashSet<Arc<str>>,
    busy: usize,
    total: usize,
    pics: Shots,
    /// Çizim alanlarının bir önceki görüntüleri: yeni kare onların belleğine yazılır
    spares: HashMap<Arc<str>, Arc<Shot>>,
    /// Betiğin çizdiği alanlar ve onlarda kullanılan açılmış resimler
    boards: HashMap<Id, Board>,
    pace: Pace,
    /// Pencereye giden çizim alanlarının özetleri
    sums: HashMap<Id, shot::Sums>,
    stock: canvas::Stock,
    /// Çizim alanları değişti; bir sonraki kare zamanı
    frame: Option<Instant>,
    /// Betiğin yüklenmesini beklediği resimler
    eyes: Vec<(Id, Arc<str>)>,
    decoding: HashSet<(Arc<str>, u32, u32)>,
    values: Noted<Id, String>,
    pub docs: HashMap<Id, Vec<Doc>>,
    /// Dosya kutusunun kaç kez değiştiği: betik, listeyi yalnızca değişince yeniden okur
    pub marks: HashMap<Id, u32>,
    focus: Option<(Id, usize)>,
    /// Yazı kutusundaki seçimin imleçten uzak ucu; kutu odakta değilse geçersizdir
    pub tail: Option<(Id, usize)>,
    /// Farenin yazı kutusunda bıraktığı imleç: ardından gelen tıklama onu bozmasın
    swept: Option<(Id, usize)>,
    /// Yazı kutularında geri alınacak ve yinelenecek hâller: (kutu, metin, imleç)
    undo: Vec<(Id, String, usize)>,
    redo: Vec<(Id, String, usize)>,
    /// Son yazılan harfin arkası: aynı sözcük tek adımda geri alınır
    streak: Option<(Id, usize)>,
    vw: f32,
    vh: f32,
    k: f32,
    y: f32,
    dark: bool,
    shown: bool,
    /// Tam ekran olmak isteyen öğe
    wide: Option<Id>,
    cascade: Option<Cascade>,
    /// Aynı biçim sayfalarını kullanan gölge ağaçları kuralları paylaşır
    sets: Sets,
    /// Simge dosyaları (`<use href="/simgeler.svg#ad">`)
    sprites: HashMap<Arc<str>, Arc<Dom>>,
    /// Sayfanın içindeki kayan alanların yeri
    rolls: HashMap<Id, (f32, f32, u32)>,
    areas: HashMap<Id, Arc<paint::Area>>,
    /// Son yerleşimin kutuları, sayfanın boyu ve koyu görünüp görünmediği. Sonraki yerleşim değişmeyen bölümlerini kullanır
    tree: Option<(layout::Bx, f32, bool, Env)>,
    /// Bütün öğelerin biçimleri
    looks: Looks,
    /// Hareketlerin son karesinin anı
    stepped: f64,
    /// Bir hareket karesinin ortalama süresi (saniye): ağır sayfada kareler seyrekleşir, sayfa tıklamaya yine yanıt verir
    toil: f64,
    /// Hangi resmi hangi öğeler gösteriyor; başka öğelere bakan simgeler (`<use>`)
    shows: HashMap<Arc<str>, HashSet<Id>>,
    uses: HashSet<Id>,
    /// Yeni bir simge dosyası indi
    iconic: bool,
    /// Yazı tipleri her değiştiğinde artar
    /// Bu sayfaya hangi sayfadan gelindi (`document.referrer`)
    pub came: String,
    types_gen: u32,
    basis: Option<Basis>,
    /// Belgedeki değişiklikler biçimlere daha işlenmedi; biçim sayfaları yeniden dizilecek
    unread: bool,
    recast: bool,
    /// Pencerenin görmediği bir yerleşim var
    unsent: bool,
    parsed: HashMap<Arc<str>, Arc<Sheet>>,
    /// Betiğin kurduğu biçim sayfaları (CSSStyleSheet) ve onları kullanan kökler
    made: HashMap<u32, Arc<str>>,
    adopted: HashMap<Id, Vec<u32>>,
    due: Option<Instant>,
    /// Yalnızca resimler değiştiyse yerleşim yeniden yapılmaz
    last: Option<(Vec<(R, Arc<str>)>, Arc<Scene>)>,
    refresh: u32,
    tr: bool,
    // ---- betik ----
    scripting: bool,
    /// Belge betikler açıkken ayrıştırıldı: <noscript> içeriği düz yazıdır, betikler sonradan dursa da gösterilmez
    mute: bool,
    /// Betikler sayfayı bozduysa aynı sayfa betiksiz yeniden açılır
    plain: bool,
    src: String,
    csp: Csp,
    jobs: VecDeque<Job>,
    queue: VecDeque<(Id, Src)>,
    loose: Vec<Id>,
    /// `async = false` denmiş betikler: ne zaman gelirlerse gelsinler eklendikleri sırayla çalışırlar
    chain: VecDeque<(Id, Src)>,
    ranked: HashSet<Id>,
    /// document.write sürerken: yazılan betiğin sıradaki yeri
    writes: Option<usize>,
    /// Çalışan betiğin şimdiye dek sıraya yazdığı betik sayısı
    wrote: usize,
    /// Yüklendiği bildirilmiş ön yükleme bağlantıları ve daha bildirilmemiş olanlar
    hinted: HashSet<(Id, Arc<str>)>,
    hints: Vec<Id>,
    /// 0 betikler sırada, 1 belge hazır, 2 her şey yüklendi
    phase: u8,
    /// Yüklemenin uzadığı günlüğe yazıldı
    late: bool,
    /// WebGL istenen çizim alanları
    solid: HashSet<Id>,
    timers: Vec<(Instant, u32, Option<Duration>)>,
    types: HashSet<String>,
    /// Betiğin elinde nesnesi olan düğümler; yerleri geri kazanılamaz
    kept: HashSet<Id>,
    /// Arkada derlenmiş, sırası gelmemiş büyük betikler: adı → derlenmiş hâli
    forged: HashMap<String, Vec<u8>>,
    ran: HashSet<Id>,
    /// Öğelerin son yerleşimdeki yerleri: ya hepsi (`listed`) ya da yalnızca sorulanlar (`sought`)
    rects: HashMap<Id, Spot>,
    listed: bool,
    sought: HashSet<Id>,
    /// Büyütülmüş öğelerin kendi ölçüsü
    full: HashMap<Id, (f32, f32)>,
    order: Vec<(R, Id, bool, Option<usize>)>,
    held: Vec<paint::Held>,
    stale: bool,
    /// Bir işin içinde ölçü sorulunca yapılan yerleşim sayısı ve bunların tuttuğu süre
    forced: u32,
    spent: Duration,
    /// Betiğin istediği kaydırma, yeni yerleşim pencereye gidince yapılır
    leap: Option<f32>,
    /// <html>'in yazı boyu
    rem: f32,
    restyle: bool,
    ready: Option<Laid>,
    picks: HashMap<String, Option<Rc<Vec<Selector>>>>,
    born: Instant,
    until: Instant,
    /// Betiğin yerel çağrıları
    calls: u32,
    gesture: Instant,
    judge: Option<Instant>,
    /// Son sahnenin çizildiği an
    drew: Instant,
    /// İlk görüntüden sonraki kısa bakış; None: daha bakılmadı ya da bitti
    glance: Option<Instant>,
    glanced: bool,
    /// Başka sayfaya geçiliyor: eski sayfa için karar verilmez
    leaving: bool,
    judged: bool,
    /// Bu belgenin geçmiş kayıtları (betiğin durumlarının anahtarları) ve şu anki yeri
    pub trail: Vec<u32>,
    /// Hata kaydına yazılan satır sayısı ve videonun geri çevrilen son isteği
    pub jots: u8,
    pub sour: String,
    pub step: usize,
    typed: bool,
    over: Option<Id>,
    heavy: usize,
    files: usize,
    faults: u32,
    /// İstenmiş modüllerden henüz gelmeyenler ve bugüne kadar istenenlerin hepsi
    fetched: usize,
    coming: usize,
    brought: HashSet<String>,
    blobs: Blobs,
    /// Sayfanın işçileri; sayfanın kendisi işçiyse sahibi
    crews: HashMap<u32, Crew>,
    pub boss: Option<Boss>,
    /// Betiklerin adresleri; import() çağrıları sıra numarasıyla gösterir
    bases: Vec<String>,
    /// Bu sayfadaki eklentiler; açılacak sayfanınkiler önce `invited`da bekler
    crowd: Arc<Vec<Guest>>,
    invited: Vec<Guest>,
    /// Belgenin bütün dünyalar için ortak sürümü
    stirred: u32,
    /// Sayfanın içe aktarma haritası: (kapsam, ad, adres)
    atlas: Vec<(String, String, String)>,
    /// Sayfanın betik anahtarı (nonce); modüllerin içe aktardıkları da bununla yüklenir
    pass: String,
    says: u32,
    first: usize,
    mem0: usize,
    swap: bool,
    // ---- +Fire: betiğin sürekli çizdiği sayfalar ----
    /// Betikleri V8 çalıştırıyor
    fire: bool,
    memo: Memo,
    arts: HashMap<Arc<str>, Arc<Art>>,
    /// Sayfadaki <svg> öğeleri
    lives: HashMap<Id, Live>,
    /// Çizimi değişen <svg> öğeleri
    stains: HashSet<Id>,
    stamps: HashMap<Arc<str>, Arc<Sprite>>,
    /// Betik kare istedi (requestAnimationFrame); son karenin zamanı
    beat: bool,
    beaten: Instant,
    /// Gönderilen sahne henüz ekrana çizilmedi
    flying: Option<Instant>,
    /// Pencereye gidip daha çizilmeyen kare sayısı
    aloft: u8,
    sound: Sound,
    films: HashMap<Id, Film>,
    /// Videoların ekrana giden yüzü
    reels: HashMap<Arc<str>, crate::film::Screen>,
    /// Akan istekler: betik vazgeçerse durdurulur
    flows: HashMap<u32, tokio::task::AbortHandle>,
    /// Canlı bağlantılara (WebSocket) giden yol
    pub wires: HashMap<u32, tokio::sync::mpsc::UnboundedSender<Vec<u8>>>,
    /// `out`un başka iş parçacığına verilebilen eşi
    twin: Box<dyn Fn() -> Box<dyn Fn(Ev) + Send> + Send>,
    /// createElementNS ile kurulan SVG düğümleri
    /// Kullanıcı bu sayfaya bir kez olsun dokundu: ses çıkarabilir
    met: bool,
    cursor: &'static str,
}

struct Live { key: Arc<str>, w: f32, h: f32, look: Rc<Look>, vars: Arc<HashMap<Arc<str>, Arc<str>>> }
/// Saniyede 60 kare
const BEAT: Duration = Duration::from_micros(16_667);
/// Hareketlerin saati
fn zero() -> Instant { static Z: std::sync::OnceLock<Instant> = std::sync::OnceLock::new(); *Z.get_or_init(Instant::now) }
fn clock() -> f64 { zero().elapsed().as_secs_f64() }

/// Bir biçim sayfası; `scope` gölge köküdür (0: belge)
struct Slot { key: u64, node: Id, scope: Id, sig: Arc<str>, media: String, src: String, sheet: Option<Arc<Sheet>>, /** pencerenin önceki boyundaki hâli */ other: Option<Arc<Sheet>>, /** içine aktarıldığı katman ve ondan önce adı geçmiş katmanlar */ layer: Arc<(String, Vec<String>)> }
type Sheets = Vec<(Arc<Sheet>, Arc<(String, Vec<String>)>)>;
type Sets = HashMap<Vec<usize>, (Sheets, Arc<Set>)>;
struct Laid { list: List, h: f32, dark: bool }
/// Öğenin sayfadaki yeri; ekrana sabit ve yapışkan olanlar kaydırmayla gezer
struct Spot { r: [f32; 4], fixed: bool, stick: Option<usize> }
/// Biçimlerin ve yerleşimin dayandığı, belgenin dışındaki koşullar. Biri değişirse hepsi baştan hesaplanır
#[derive(PartialEq)]
struct Basis { w: f32, h: f32, k: f32, dark: bool, live: bool, ads: bool, mute: bool, full: Option<Id>, tops: Vec<(Id, bool)> }

/// Değişen anahtarlarını not eden tablo: yerleşim yalnızca onlara bağlı öğelere yeniden bakar
struct Noted<K, V> { map: HashMap<K, V>, news: HashSet<K> }
impl<K, V> Default for Noted<K, V> { fn default() -> Self { Self { map: HashMap::new(), news: HashSet::new() } } }
impl<K, V> std::ops::Deref for Noted<K, V> { type Target = HashMap<K, V>; fn deref(&self) -> &HashMap<K, V> { &self.map } }
impl<K: Eq + std::hash::Hash + Clone, V> Noted<K, V> {
    fn insert(&mut self, k: K, v: V) -> Option<V> { self.news.insert(k.clone()); self.map.insert(k, v) }
    fn remove(&mut self, k: &K) -> Option<V> { self.news.insert(k.clone()); self.map.remove(k) }
}
/// Yalnızca yazıcı için olan biçim ("print"); "not print" ise ekranı da kapsar
fn paper(media: &str) -> bool { let m = media.to_ascii_lowercase(); m.split(',').all(|x| x.trim().starts_with("print")) }
enum Src { Wait, Got(String), Mod, Bad }

/// Sitenin betik kuralı (Content-Security-Policy). Yalnızca betiklerle ilgili bölümü uygulanır.
#[derive(Default)]
struct Csp(Option<Vec<String>>, /** arka plan işçileri için olan */ Option<Vec<String>>, /** içindeki sayfalar için olan */ Option<Vec<String>>);
/// Betiklerin hazırladığı dosyalar (`URL.createObjectURL`): resim, betik, modül, biçim ve yazı tipi olarak kullanılabilir
#[derive(Clone, Default)]
pub struct Blobs(Arc<Mutex<Vec<Blob>>>);
pub struct Blob { url: String, mime: String, data: Vec<u8>, /** adresi geri alındı; önceden istenmiş olabilir, biraz daha durur */ gone: Option<Instant> }
impl Blobs {
    const MOST: usize = 96 << 20;
    pub fn put(&self, url: String, mime: String, data: Vec<u8>) {
        let mut l = self.0.lock().unwrap();
        l.retain(|b| b.gone.is_none_or(|t| t.elapsed() < Duration::from_secs(10)));
        if l.len() < 5000 && l.iter().map(|b| b.data.len()).sum::<usize>() + data.len() <= Self::MOST { l.push(Blob { url, mime, data, gone: None }) }
    }
    pub fn revoke(&self, url: &str) {
        for b in self.0.lock().unwrap().iter_mut().filter(|b| b.url == url) { b.gone = Some(Instant::now()) }
    }
    /// Dosyayı ister: sayfanın kendi hazırladığıysa ağa çıkılmaz
    async fn ask(&self, net: &Net, r: Req) -> Result<Resp, String> {
        if r.url.scheme() != "blob" { return if r.kind == Kind::Fetch { net.fetch(r).await } else { net.get(r).await } }
        let l = self.0.lock().unwrap();
        let b = l.iter().find(|b| b.url == r.url.as_str()).ok_or("Dosya artık yok.")?;
        Ok(Resp { url: r.url.clone(), status: 200, head: [("content-type".to_string(), b.mime.clone())].into(), body: b.data.clone(), file: None })
    }
}

impl Csp {
    fn new(h: &str) -> Self {
        let d: Vec<Vec<String>> = h.split(';').map(|d| d.split_whitespace().map(|w| if w.starts_with("'nonce-") || w.starts_with("'sha") { w.to_string() } else { w.to_ascii_lowercase() }).collect()).collect();
        let get = |n: &str| d.iter().find(|d| d.first().is_some_and(|x| x == n)).map(|d| d[1..].to_vec());
        let rest = || get("script-src").or_else(|| get("default-src"));
        Self(get("script-src-elem").or_else(rest), get("worker-src").or_else(|| get("child-src")).or_else(rest), get("frame-src").or_else(|| get("child-src")).or_else(|| get("default-src")))
    }
    fn inline(&self, nonce: &str) -> bool {
        let Some(l) = &self.0 else { return true };
        let strict = l.iter().any(|w| w.starts_with("'nonce-") || w.starts_with("'sha"));
        // Özet (sha) ile izin verilenler denetlenemediği için engellenmez; yanlışlıkla siteyi bozmak yerine nonce'a bakılır
        !nonce.is_empty() && l.iter().any(|w| w.strip_prefix("'nonce-").and_then(|w| w.strip_suffix('\'')) == Some(nonce)) || l.iter().any(|w| w.starts_with("'sha")) || !strict && l.iter().any(|w| w == "'unsafe-inline'")
    }
    /// İçine bu sayfa konabilir mi
    fn frame(&self, u: &Url, page: &Url) -> bool { self.2.as_ref().is_none_or(|l| l.iter().any(|w| fits(w, u, page))) }
    fn from(&self, u: &Url, page: &Url, nonce: &str) -> bool {
        let Some(l) = &self.0 else { return true };
        if !nonce.is_empty() && l.iter().any(|w| w.strip_prefix("'nonce-").and_then(|w| w.strip_suffix('\'')) == Some(nonce)) || l.iter().any(|w| w == "'strict-dynamic'" || w.starts_with("'sha")) { return true }
        // Sayfanın kendi hazırladığı dosya 'self' sayılmaz, adıyla izin ister
        if u.scheme() == "blob" { return l.iter().any(|w| w == "blob:") }
        l.iter().any(|w| fits(w, u, page))
    }
}
/// Adres, kuraldaki bu kaynağa uyuyor mu
pub fn fits(w: &str, u: &Url, page: &Url) -> bool {
    let host = u.host_str().unwrap_or("");
    match w {
        "'self'" => u.origin() == page.origin(),
        "*" => true,
        w if w.ends_with(':') => w.trim_end_matches(':') == u.scheme(),
        w if w.starts_with('\'') => false,
        w => {
            let w = w.split_once("://").map_or(w, |x| x.1);
            let (h, path) = w.split_once('/').map_or((w, ""), |(h, p)| (h, p));
            let h = h.split(':').next().unwrap_or("");
            (h == host || h.strip_prefix('*').is_some_and(|h| host.ends_with(h))) && (path.is_empty() || u.path().get(1..).is_some_and(|p| p.starts_with(path)))
        }
    }
}

impl Page {
    fn new(ctx: Arc<Ctx>, tx: Sender<Cmd>, out: Box<dyn Fn(Ev) + Send>, dark: bool) -> Self {
        let sh = Shaper::new(ctx.fonts.clone());
        Self { jots: 0, sour: String::new(), crowd: Arc::default(), invited: vec![], stirred: 0, came: String::new(), docs: HashMap::new(), forged: HashMap::new(), marks: HashMap::new(), late: false, nests: None, role: None, perch: None, part: None, told: false, framed: false, frames: HashMap::new(), frame_ids: vec![], frame_ver: None, blank: HashMap::new(), hasty: HashSet::new(), inner: None, pulled: false, pulls: None, keys: None, pressed: None, aim: None, tab: format!("{:?} ", std::thread::current().id()), boxed: ctx.net.link().is_some(), far: None, next: None, wait: None, ctx, tx, out, sh, gen: 0, life: Arc::new(tokio::sync::Semaphore::new(0)), trip: 0, url: Url::parse("about:blank").expect("adres"), own: false, addr: Url::parse("about:blank").expect("adres"), dom: None, full: HashMap::new(), spent: Duration::ZERO, leap: None, rem: 16.0, css: vec![], slots: 0, imports: 0, sheets_left: 0, css_until: Instant::now(), rest: None, lean: 0, moved: Instant::now(), sizes: Noted::default(), bytes: HashMap::new(), asked: HashSet::new(), ads: HashSet::new(), busy: 0, total: 0, pics: HashMap::new(), spares: HashMap::new(), boards: HashMap::new(), pace: Pace::default(), sums: HashMap::new(), stock: HashMap::new(), frame: None, eyes: vec![], decoding: HashSet::new(), values: Noted::default(), focus: None, tail: None, swept: None, undo: vec![], redo: vec![], streak: None, vw: 1000.0, vh: 700.0, k: 1.0, y: 0.0, dark, shown: true, wide: None, cascade: None, sets: HashMap::new(), sprites: HashMap::new(), rolls: HashMap::new(), areas: HashMap::new(), tree: None, looks: Looks::default(), stepped: 0.0, toil: 0.0, shows: HashMap::new(), uses: HashSet::new(), iconic: false, types_gen: 0, basis: None, unread: true, recast: false, unsent: false, parsed: HashMap::new(), made: HashMap::new(), adopted: HashMap::new(), due: None, last: None, refresh: 0, tr: true, scripting: false, mute: false, plain: false, src: String::new(), csp: Csp::default(), jobs: VecDeque::new(), queue: VecDeque::new(), loose: vec![], chain: VecDeque::new(), ranked: HashSet::new(), writes: None, wrote: 0, hinted: HashSet::new(), hints: vec![], phase: 0, solid: HashSet::new(), timers: vec![], types: HashSet::new(), kept: HashSet::new(), ran: HashSet::new(), rects: HashMap::new(), listed: false, sought: HashSet::new(), held: vec![], order: vec![], stale: true, forced: 0, restyle: false, ready: None, picks: HashMap::new(), born: Instant::now(), until: Instant::now(), calls: 0, gesture: Instant::now() - Duration::from_secs(60), judge: None, drew: Instant::now(), glance: None, glanced: false, leaving: false, trail: vec![0], step: 0, judged: false, typed: false, over: None, heavy: 0, files: 0, faults: 0, fetched: 0, coming: 0, brought: HashSet::new(), blobs: Blobs::default(), bases: vec![], atlas: vec![], pass: String::new(), says: 0, first: 0, mem0: 0, swap: false, fire: false, memo: Memo::default(), arts: HashMap::new(), lives: HashMap::new(), stains: HashSet::new(), stamps: HashMap::new(), beat: false, beaten: Instant::now(), flying: None, aloft: 0, sound: Sound::default(), met: false, cursor: "", films: HashMap::new(), reels: HashMap::new(), flows: HashMap::new(), wires: HashMap::new(), crews: HashMap::new(), boss: None, twin: Box::new(|| Box::new(|_| {})) }
    }

    /// Bir sonraki uyanma zamanı
    fn due(&self) -> Option<Instant> {
        if !self.jobs.is_empty() || self.scripting && self.phase == 0 && self.sheets_left == 0 && self.last.is_some() && !matches!(self.queue.front(), Some((_, Src::Wait))) { return Some(Instant::now()) }
        let slow = if self.shown || eklenti::ours(&self.addr) { Duration::ZERO } else { Duration::from_secs(1) };
        let t = self.timers.iter().map(|t| t.0 + slow).min().filter(|_| self.scripting && self.phase > 0);
        let css = (self.scripting && self.phase == 0 && self.sheets_left > 0).then_some(self.css_until);
        // Uzun süren betikten sonra döngüye ara verilmişse beklenen bir şey kalmamış olabilir: yüklenme olayı gecikmez
        let idle = self.busy + self.sheets_left == 0 && self.loose.is_empty() && self.chain.is_empty() && self.frames.values().all(|f| !f.open || f.done);
        let load = (self.scripting && self.phase == 1).then(|| if idle { Instant::now() } else { self.load_by() });
        [self.due, t, css, load, self.judge, self.glance, self.frame.filter(|_| self.shown), self.next(), self.moving(), self.rest].into_iter().flatten().min()
    }
    /// Geçişlerin ve canlandırmaların sıradaki karesi
    fn moving(&self) -> Option<Instant> {
        if !self.shown || self.last.is_none() { return None }
        let near = |n: Id| !self.listed || self.spot(n).is_some_and(|r| r[1] < self.y + self.vh + 200.0 && r[1] + r[3] > self.y - 200.0);
        let t = zero() + Duration::from_secs_f64(self.looks.moves.next(self.stepped, (self.toil * 1.6).clamp(BEAT.as_secs_f64(), 0.25), near)?.max(0.0));
        Some(self.flying.filter(|_| self.aloft > 1).map_or(t, |f| t.max(f + Duration::from_millis(100))))
    }
    /// Hareketlerin yeni karesini hazırlar ve olaylarını betiğe bildirir
    fn step(&mut self) {
        if self.moving().is_none_or(|t| t > Instant::now()) { return }
        if self.aloft > 1 { (self.flying, self.aloft) = (None, 0) }
        self.stepped = clock();
        let Some(dom) = &self.dom else { return };
        if self.looks.advance(dom, self.stepped) { self.stale = true; self.show(); self.toil += (clock() - self.stepped - self.toil) * 0.2 }
    }
    /// `element.animate()`
    pub fn animate(&mut self, i: f64, n: Id, css: &str, t: &[f32], [dir, fill, ease]: [String; 3], held: bool) {
        if !self.has(n) || css.len() > 1 << 20 { return }
        let mut s = css::Sheet::default();
        css::sheet(&format!("@keyframes x{{{css}}}"), self.media(), &mut s);
        let Some((_, frames)) = s.frames.pop() else { return };
        let at = |i: usize| t.get(i).copied().filter(|v| !v.is_nan()).unwrap_or(0.0);
        self.looks.moves.now = clock();
        self.looks.moves.add(n, i, frames, [at(0), at(1), at(2), at(3)], (&dir, &fill, &ease), held);
        self.nudge(n);
    }
    pub fn unanimate(&mut self, i: f64, n: Id) { if self.looks.moves.end(n, i) && self.has(n) { self.nudge(n) } }
    fn nudge(&mut self, n: Id) {
        if let Some(d) = &self.dom { self.looks.nudge(d, n) }
        self.stale = true;
        self.later(0);
    }
    /// Betiğin istediği karenin zamanı. Pencere bir kareyi çizerken sayfa sonrakini hazırlar, ondan öteye geçmez
    fn next(&self) -> Option<Instant> {
        let t = self.beaten + BEAT;
        (self.beat && self.shown && self.scripting && self.phase > 0).then(|| self.flying.filter(|_| self.aloft > 1).map_or(t, |f| t.max(f + Duration::from_millis(100))))
    }
    /// Bekleyen dosyalar olsa da sayfa bu anda yüklenmiş sayılır. YouTube büyük betiklerini yavaş internette de bulur
    fn load_by(&self) -> Instant { self.css_until + Duration::from_secs(if self.fire && !self.sim() { 20 } else { 4 }) }
    /// Sırası gelen betikleri ve zamanlayıcıları işe çevirir
    fn pump(&mut self) {
        if !self.scripting { return }
        let now = Instant::now();
        // Sayfa önce olduğu gibi görünür, betikler sonra çalışır
        if self.phase == 0 && self.shown && self.last.is_none() && self.due.is_some() { return }
        if self.phase == 0 && (self.sheets_left == 0 || self.css_until <= now) {
            // Her betik, öncekinin işi (ve document.write ile araya koydukları) bitince çalışır
            if !self.jobs.is_empty() || matches!(self.queue.front(), Some((_, Src::Wait))) { return }
            if let Some((n, s)) = self.queue.pop_front() {
                self.wrote = 0;
                return match s {
                    Src::Got(s) => { let ext = self.attr(n, "src").is_some(); self.jobs.push_back(Job::Script(n, s)); if ext { self.jobs.push_back(Job::Loaded(n, true)) } }
                    Src::Mod => { self.jobs.push_back(Job::Run(n)); self.jobs.push_back(Job::Loaded(n, true)) }
                    _ => self.jobs.push_back(Job::Loaded(n, false)),
                };
            }
            self.phase = 1;
            self.css_until = now;
            if !self.crowd.is_empty() { self.jobs.push_back(Job::Guests(1)) }
            self.jobs.push_back(Job::Ready);
            if !self.crowd.is_empty() { self.jobs.push_back(Job::Guests(2)) }
        } else if self.phase == 1 && self.jobs.is_empty() && (self.framed() && self.busy == 0 && self.loose.is_empty() && self.chain.is_empty() && self.sheets_left == 0 || now > self.load_by()) {
            self.phase = 2;
            if crate::noisy() { eprintln!("yüklendi: {:.1} sn, {}", self.born.elapsed().as_secs_f32(), if self.boxed { "kutuda V8" } else if self.fire { "V8" } else { "Boa" }) }
            self.jobs.push_back(Job::Load);
        }
        if crate::noisy() && self.phase == 1 && !self.late && now > self.css_until + Duration::from_secs(4) {
            self.late = true;
            let l: Vec<String> = self.asked.iter().filter(|k| !self.sizes.contains_key(*k)).take(12).map(|k| k.chars().take(150).collect()).collect();
            let framed = self.framed();
            eprintln!("yükleme sürüyor: {} istek, {} stil, {} betik, çerçeveler hazır {framed}; bekleyen resimler: {}", self.busy, self.sheets_left, self.loose.len() + self.chain.len(), l.join(" "));
        }
        // Kareler yetişmese de her kareyle birlikte süresi gelen zamanlayıcılar da çalışır
        let idle = self.jobs.is_empty();
        if idle && self.next().is_some_and(|t| t <= now) {
            self.beat = false;
            // Pencere uzun süredir ses vermiyorsa bekleyen kareler sayılmaz
            if self.aloft > 1 { (self.flying, self.aloft) = (None, 0) }
            // Kare zamanları kaymasın diye bir sonraki, gecikmeden değil planlanan andan sayılır
            self.beaten = if now < self.beaten + BEAT * 3 / 2 { self.beaten + BEAT } else { now };
            self.jobs.push_back(Job::Frame);
        }
        if self.phase > 0 && idle {
            let slow = if self.shown || eklenti::ours(&self.addr) { Duration::ZERO } else { Duration::from_secs(1) };
            let mut l: Vec<(Instant, u32)> = self.timers.iter().filter(|t| t.0 + slow <= now).map(|t| (t.0, t.1)).collect();
            l.sort();
            for (_, i) in &l { self.jobs.push_back(Job::Timer(*i)) }
            self.timers.retain_mut(|t| if t.0 + slow <= now { t.2.is_some_and(|d| { t.0 = now + d; true }) } else { true });
        }
    }
    /// İçteki sayfalar da yüklendi mi? Sayfanın kendisi onlardan sonra yüklenmiş sayılır
    fn framed(&mut self) -> bool {
        if self.dom.as_ref().is_some_and(|d| self.frame_ver != Some((d.ver, true))) && (self.last.is_some() || !self.shown) { self.frames() }
        self.frames.values().all(|f| !f.open || f.done)
    }
    /// Bekleyen yerleşim ve kararlar
    /// Sayfa durulunca belleği toparlar; kullanıcı kaydırırken ya da yazarken bekler
    fn repose(&mut self) {
        let now = Instant::now();
        if self.rest.is_none_or(|t| t > now) { return }
        if self.shown && (!self.jobs.is_empty() || now < self.moved + Duration::from_millis(1500)) { self.rest = Some(now + Duration::from_secs(1)); return }
        self.rest = None;
        self.jobs.push_back(Job::Rest);
    }
    fn settle(&mut self) {
        if self.due.is_some_and(|t| t <= Instant::now()) {
            self.due = None;
            if self.sheets_left == 0 || self.css_until <= Instant::now() { self.show() } else { self.due = Some(self.css_until) }
        }
        if self.shown && self.frame.is_some_and(|t| t <= Instant::now()) {
            self.frame = None;
            // Yalnızca çizim alanı değiştiyse yerleşim yeniden yapılmaz
            if self.last.is_some() && !self.stale {
                let new = self.redraw(false);
                if self.pictures() || new { self.send() }
            }
        }
        self.step();
        for (n, part, kind, name, t) in std::mem::take(&mut self.looks.moves.news) { if self.scripting && self.types.contains(kind) && !name.starts_with('\u{1}') { self.jobs.push_back(Job::Moved(n, part, kind, name, t)) } }
        // Sayfanın bütün betikleri beklenmeden anlaşılanlar
        if self.scripting && !self.glanced && self.shown && self.last.is_some() && self.sheets_left == 0 {
            self.glanced = true;
            self.glance = Some(Instant::now() + Duration::from_millis(3000));
        }
        if self.glance.is_some_and(|t| t <= Instant::now()) {
            self.glance = None;
            if !self.sim() {
                if self.veiled() { self.needs(VEIL) } else if let Some(w) = self.embeds() { self.needs(w) }
            }
        }
        if self.judge.is_some_and(|t| t <= Instant::now()) {
            self.judge = None;
            self.verdict();
        }
        // Gizli iç sayfalar en son açılır
        if self.dom.as_ref().is_some_and(|d| (!self.scripting || self.phase > 0) && self.frame_ver != Some((d.ver, true))) { self.frames() }
        if self.perch.is_some() && !self.told && self.dom.is_some() && (self.last.is_some() || !self.shown) && if self.scripting { self.phase == 2 && self.jobs.is_empty() } else { self.busy + self.sheets_left == 0 } {
            self.told = true;
            (self.out)(Ev::Up(Up::Load));
        }
    }
    fn soon(&mut self, ms: u64) {
        (self.stale, self.unread) = (true, true);
        self.later(ms);
    }
    fn later(&mut self, ms: u64) {
        let t = Instant::now() + Duration::from_millis(ms);
        self.due = Some(self.due.map_or(t, |d| d.min(t)));
    }
    /// Bilinen yerler artık geçerli değil
    fn misplace(&mut self) {
        (self.ready, self.listed) = (None, false);
        self.rects.clear();
        self.full.clear();
        self.order.clear();
        self.areas.clear();
        self.held.clear();
        self.sought.clear();
    }

    /// Alanın yeri değişti: yerleşim aynıdır, yalnızca çizim listesi yenilenir
    fn rolled(&mut self, n: Id) {
        self.misplace();
        self.later(15);
        if self.scripting && !self.jobs.iter().any(|j| matches!(j, Job::Roll(x) if *x == n)) { self.jobs.push_back(Job::Roll(n)) }
    }

    // ---- kutu ----

    /// Sayfa kutudayken gelenler: gezinmeyi bu işçi yürütür, gerisi kutuya gider. Some: bu işçinin de işi
    fn relay(&mut self, c: Cmd) -> Option<Cmd> {
        if self.nests.as_ref().is_some_and(|n| n.relay(&c)) { return None }
        let Some(k) = &self.far else { return Some(c) };
        match &c {
            Cmd::Take(..) | Cmd::Own(..) | Cmd::Net(..) | Cmd::Kutu(..) | Cmd::Bye => return Some(c),
            Cmd::Go(_) => { k.send(&Cmd::Leave); return Some(c) }
            Cmd::Size(w, h, z) => (self.vw, self.vh, self.k) = (*w, *h, *z),
            Cmd::Dark(d) => self.dark = *d,
            Cmd::Show(b) => self.shown = *b,
            Cmd::Stop => { self.trip += 1; self.next = None }
            _ => {}
        }
        // Sayfası henüz verilmemiş kutu bunları `hand` ile alacak
        if self.wait.is_none() { k.send(&c) }
        None
    }
    fn news(&mut self, n: News) {
        match n {
            News::Ready(id, Ok(())) => {
                if let Some(k) = self.next.as_mut().filter(|k| k.id == id) { k.ready = true }
                if let Some(k) = self.far.as_mut().filter(|k| k.id == id) {
                    k.ready = true;
                    if let Some(p) = self.wait.take() { self.hand(p) }
                }
            }
            News::Ready(id, Err(e)) => { uzak::give_up(&e); self.lost(id) }
            News::Lost(id) => self.lost(id),
            News::Load(id, r, swap, n) => if self.far.as_ref().is_some_and(|k| k.id == id) {
                (self.swap, self.refresh) = (swap, n);
                self.load(r);
            }
        }
    }
    /// Süreç bitti ya da kapatılamadı; bekleyen sayfa bu süreçte açılır
    fn lost(&mut self, id: u64) {
        let (next, far) = (self.next.take_if(|k| k.id == id), self.far.take_if(|k| k.id == id));
        if [&next, &far].into_iter().flatten().any(|k| !k.ready) { uzak::give_up("süreç açılışta kapandı") }
        if far.is_none() { return }
        match self.wait.take() { Some(p) => self.page(p), None => (self.out)(Ev::Crash) }
    }
    fn kutu(&self) -> Option<Kutu> {
        let k = Kutu::open(&self.ctx, &self.tab, self.tx.clone(), (self.twin)())?;
        (self.out)(Ev::Pid(k.pid()));
        Some(k)
    }
    /// Bu adresteki betikli sayfa kutuya mı girer?
    fn boxable(&self, u: &Url) -> bool {
        !self.boxed && uzak::usable(&self.ctx) && self.ctx.js.load(Relaxed) && matches!(u.scheme(), "http" | "https") && !crate::web::fire(u)
    }
    /// Sayfayı sitesinin kutusuna koyar; false: kutu açılamadı
    fn put(&mut self, r: Resp) -> Result<(), Resp> {
        if !self.far.as_ref().is_some_and(|k| k.holds(&r.url)) {
            // Eski sayfanın süreci hemen kapanır, görüntüsü yenisi gelene kadar pencerede kalır
            self.far = None;
            self.far = self.next.take().or_else(|| self.kutu());
        }
        self.next = None;
        let Some(ready) = self.far.as_ref().map(|k| k.ready) else { return Err(r) };
        if self.dom.is_some() {
            self.turn();
            self.quit();
            self.bare_page();
        }
        self.own = false;
        if ready { self.hand(r) } else { self.wait = Some(r) }
        Ok(())
    }
    fn hand(&mut self, r: Resp) {
        let (perch, part) = (self.role.as_ref().map(|w| w.perch(&r.url)), self.role.as_ref().and_then(|w| w.part(Some(&r.url))));
        let Some(k) = &mut self.far else { return };
        k.send(&Cmd::Size(self.vw, self.vh, self.k));
        k.send(&Cmd::Dark(self.dark));
        k.send(&Cmd::Show(self.shown));
        k.send(&Cmd::Guests(std::mem::take(&mut self.invited)));
        k.take(r, std::mem::take(&mut self.swap), self.refresh, perch, part);
    }

    fn cmd(&mut self, c: Cmd) {
        if matches!(c, Cmd::View(_) | Cmd::Roll(..) | Cmd::Click { .. } | Cmd::Hover(..) | Cmd::Sweep(..) | Cmd::Mouse(_) | Cmd::Key(_) | Cmd::Text(_) | Cmd::Press(_)) { self.moved = Instant::now() }
        let Some(c) = self.relay(c) else { return };
        match c {
            Cmd::Kutu(n) => self.news(n),
            Cmd::Take(r, swap, n) => {
                self.trip += 1;
                (self.swap, self.refresh, self.plain) = (swap, n, false);
                self.page(r);
            }
            Cmd::Perch(p) => self.perch = p,
            Cmd::Guests(l) => self.invited = l,
            Cmd::Visit(g, t, _) => if self.scripting && self.fire {
                if !self.crowd.iter().any(|x| x.id == g.id) { let mut l = self.crowd.to_vec(); l.push((*g).clone()); self.crowd = l.into() }
                self.jobs.push_back(Job::Visit(g, t))
            } else if self.role.is_none() {
                // Betiksiz sayfada eklenti çalışamaz: bekleyene haber verilir
                let n = serde_json::from_str::<serde_json::Value>(&t).map(|v| v["n"].clone()).unwrap_or_default();
                (self.out)(Ev::Ext(g.id, self.addr.to_string(), serde_json::json!({ "k": "did", "n": n, "e": "Bu sayfada eklenti çalışamıyor." }).to_string()))
            },
            Cmd::Ext(id, t) => if self.scripting { self.jobs.push_back(Job::Ext(id, t)) },
            Cmd::Paint(css, on, _) => if !self.own && self.dom.is_some() { self.overlay(&css, on) },
            Cmd::Above(from, b) => if self.scripting { self.jobs.push_back(Job::Nest(None, "say", from, b)) },
            Cmd::Beside(n, from, b) => if self.scripting { self.jobs.push_back(Job::Nest(Some(n), "beside", from, b)) },
            Cmd::Nest(n, d) => self.inner(n, d),
            Cmd::Leave => (self.judge, self.glance, self.leaving) = (None, None, true),
            Cmd::Go(r) => {
                self.refresh = 0;
                self.plain = false;
                (self.judge, self.glance, self.leaving) = (None, None, true);
                self.load(r);
            }
            Cmd::Own(u, h) => {
                self.trip += 1;
                (self.far, self.next, self.wait) = (None, None, None);
                self.came.clear();
                self.open(u, &h, true);
            }
            Cmd::Size(w, h, k) => {
                if (w, h, k) != (self.vw, self.vh, self.k) {
                    let wide = (w, h) != (self.vw, self.vh);
                    (self.vw, self.vh, self.k) = (w, h, k);
                    if wide { self.remedia() }
                    self.soon(0);
                    if wide && self.scripting && self.types.contains("resize") { self.jobs.push_back(Job::Win("resize")) }
                }
            }
            Cmd::View(y) => {
                self.y = y;
                self.pictures();
                if self.scripting && self.types.contains("scroll") && !self.jobs.iter().any(|j| matches!(j, Job::Win("scroll"))) { self.jobs.push_back(Job::Win("scroll")) }
            }
            Cmd::Show(b) => {
                self.shown = b;
                self.films.values().for_each(|f| f.set("show", b as u8 as f64));
                if b { self.soon(0) } else {
                    // Arka plandaki sekme çizilmiş hiçbir şey tutmaz
                    (self.pics, self.spares, self.sums) = Default::default();
                    self.css.iter_mut().for_each(|s| s.other = None);
                    if self.boxed { (self.out)(Ev::Bare) }
                    self.last = None;
                    self.ready = None;
                    self.bald();
                    self.sh.slim();
                    self.rest = Some(Instant::now() + Duration::from_millis(500));
                }
            }
            Cmd::Full(on) => {
                let i = self.wide.take().filter(|_| on);
                if let Some(d) = self.dom.as_mut().filter(|d| d.full != i) { d.full = i; self.touch(true) }
                self.jobs.push_back(Job::Full(i.is_some()));
            }
            Cmd::Dark(d) => {
                if d != self.dark {
                    // Ortam sorguları yeniden değerlendirilsin
                    self.dark = d;
                    if self.scripting { self.jobs.push_back(Job::Win("$tema")) }
                    self.remedia();
                    self.soon(0);
                }
            }
            Cmd::Stop => {
                self.turn();
                self.trip += 1;
                (self.busy, self.sheets_left) = (0, 0);
                self.queue.iter_mut().for_each(|q| if matches!(q.1, Src::Wait) { q.1 = Src::Bad });
                self.loose.clear();
                self.chain.clear();
                (self.out)(Ev::Progress(1.0));
                self.soon(0);
            }
            Cmd::Roll(n, x, y) => if self.has(n) {
                let seq = self.rolls.get(&n).map_or(0, |r| r.2);
                self.rolls.insert(n, (x, y, seq));
                self.rolled(n);
            },
            Cmd::Sweep(x, y, k) => self.sweep(x, y, k),
            Cmd::Click { node, x, y, new } => {
                let m = Mouse { kind: Act::Down, x, y, button: 0, held: 1, mods: new as u8, by: (0.0, 0.0), finger: 0 };
                if self.through(&m) { self.through(&Mouse { kind: Act::Up, held: 0, ..m }); return }
                let node = node.filter(|n| self.has(*n));
                self.placed();
                let at = self.under(x, y);
                // Parmakla dokunulan öğe de üstüne gelinmiş sayılır
                self.heat(at);
                if self.scripting {
                    self.jobs.push_back(Job::Click { at, hit: node, x, y, new });
                } else if let Some(n) = node { self.click(n, x, new) } else { self.leave() }
            }
            Cmd::Drawn => { self.aloft = self.aloft.saturating_sub(1); if self.aloft == 0 { self.flying = None } }
            Cmd::Mouse(m) => if self.through(&m) {} else if { self.drag(&m); self.fire && self.scripting } {
                // Art arda gelen hareketlerin yalnızca sonuncusu işlenir
                if let (Act::Move, Some(Job::Mouse(o))) = (m.kind, self.jobs.back_mut()) { if o.kind == Act::Move && o.finger == m.finger { *o = m; return } }
                self.jobs.push_back(Job::Mouse(m));
            } else { self.point(m) },
            c @ (Cmd::Press(_) | Cmd::Key(_) | Cmd::Text(_)) if self.keys.is_some_and(|n| self.frames.contains_key(&n)) => if let Some(n) = self.keys { (self.out)(Ev::Nest(n, Nest::Input(Box::new(c)))) },
            Cmd::Press(k) => if self.scripting { if k.down { self.meet() } self.jobs.push_back(Job::Press(k)) } else if k.down {
                match (k.edit, k.text) { (Some(e), _) => self.key_with(e, k.mods), _ if self.chord(&k.name, k.mods) => {} (_, Some(t)) if k.mods & 9 == 0 => self.type_in(&t), _ => {} }
            },
            Cmd::Hover(x, y) => if !self.stale && self.shown {
                self.placed();
                let n = self.under(x, y);
                self.heat(n);
                if self.scripting && n != self.over { let o = std::mem::replace(&mut self.over, n); self.jobs.push_back(Job::Hover(o.filter(|o| self.has(*o)), n)) }
            },
            Cmd::Pop(u, d) => { self.step = self.step.saturating_add_signed(d as isize).min(self.trail.len().saturating_sub(1)); self.shift(u); if self.scripting { self.jobs.push_back(Job::Pop) } }
            Cmd::Settle => self.judged = true,
            Cmd::Fill(l) => self.fill(&l),
            Cmd::Read => self.article(),
            Cmd::Bye => {}
            Cmd::Key(k) => if self.scripting { self.meet(); self.jobs.push_back(Job::Key(k)) } else { self.key(k) },
            Cmd::Text(t) => if crate::noisy() && !self.scripting && t.starts_with('\u{1}') { eprintln!("betik kapalı: aşama {} iş {}", self.phase, self.jobs.len()) } else if self.scripting { self.meet(); self.jobs.push_back(Job::Text(t)) } else { self.type_in(&t) },
            Cmd::Choose(n, v) if self.tag(n) == "input" => if picks(&self.kind(n)) && v.len() < 40 && self.value(n) != v { self.store(n, v); self.changed(n); self.soon(0) },
            Cmd::Choose(n, v) => if let Some(o) = v.parse::<Id>().ok().filter(|o| self.has(*o) && self.tag(*o) == "option" && self.tag(n) == "select") {
                if self.d().picked(n) == [o] { return }
                self.pick(n, Some(o), Pick::Only);
                self.changed(n);
            }
            Cmd::Files(n, l) => if self.has(n) && self.kind(n) == "file" && !l.is_empty() {
                self.put_files(n, l);
                self.changed(n);
            },
            #[cfg(test)]
            Cmd::Boom => panic!("deneme"),
            Cmd::Net(_, w @ What::Crew(0, _)) => self.got(w),
            Cmd::Net(g, w) if g == if matches!(w, What::Page(..)) { self.trip } else { self.gen } => self.got(w),
            Cmd::Net(..) => {}
        }
    }

    // ---- içteki sayfalar ----

    /// Bu sayfanın isteklerinin, çerezlerinin ve kayıtlarının bölümü
    pub fn within(&self) -> net::Within { net::Within { frame: false, part: self.part.clone() } }
    fn place(&self) -> (String, Option<Arc<str>>) { (self.tab.clone(), self.part.clone()) }
    /// İçteki sayfaları yerleşime uydurur: yaklaşanlar açılır, belgeden çıkanlar kapanır. Gizliler sayfa yüklenince açılır
    fn frames(&mut self) {
        let Some(d) = self.dom.as_ref().filter(|_| !self.own && self.boss.is_none()) else { return };
        let done = !self.scripting || self.phase > 0;
        if self.frame_ver.is_none_or(|v| v.0 != d.ver) {
            let mut l = vec![];
            d.deep(0, &mut |d, n| { if matches!(d.tag(n), "iframe" | "frame") || matches!(d.tag(n), "object" | "embed") && matches!(crate::dom::embed(d, n), crate::dom::Embed::Page) { l.push(n) } d.tag(n) != "template" });
            l.sort();
            self.frame_ids = l;
        }
        self.frame_ver = Some((d.ver, done));
        if self.frame_ids.is_empty() && self.frames.is_empty() { return }
        let out = |n: Id, x: Nest| (self.out)(Ev::Nest(n, x));
        self.frames.retain(|n, _| { let on = self.frame_ids.binary_search(n).is_ok(); if !on { out(*n, Nest::Shut) } on });
        let mut hidden = self.frames.values().filter(|f| f.open && f.size.0 * f.size.1 <= 4.0).count();
        for &n in &self.frame_ids {
            let r = self.areas.get(&n).filter(|a| a.r.w * a.r.h > 4.0);
            let a = |k: &str| d.attr(n, k).map(String::from);
            let key = (self.blank.get(&n).cloned().or_else(|| a("srcdoc")), a(if d.tag(n) == "object" { "data" } else { "src" }).unwrap_or_default().trim().to_string(), a("sandbox"));
            let f = self.frames.get_mut(&n);
            let size = r.map(|a| (a.r.w, a.r.h));
            if let Some(f) = f.filter(|f| f.key == key) {
                if let Some(z) = size.filter(|z| f.open && *z != f.size) { f.size = z; out(n, Nest::Size(z.0, z.1)) }
                continue;
            }
            let hasty = self.hasty.contains(&n);
            let near = hasty || r.is_some_and(|a| a.fixed || a.r.y + a.r.h > self.y - 1.5 * self.vh && a.r.y < self.y + 2.5 * self.vh);
            let u = if key.0.is_some() { None } else if key.1.starts_with("data:") || key.1.starts_with("blob:") { Url::parse(&key.1).ok() } else { self.resolve(&key.1) };
            let same = |u: &Url| { let mut a = u.clone(); a.set_fragment(None); let mut b = self.addr.clone(); b.set_fragment(None); a == b };
            let blob = |u: &Url| self.blobs.0.lock().unwrap().iter().find(|b| b.url == u.as_str() && b.mime.contains("html")).map(|b| String::from_utf8_lossy(&b.data).into_owned());
            let (req, html, lone) = match (&key.0, &u) {
                (Some(h), _) => (None, Some(h.clone()), false),
                (_, Some(u)) if matches!(u.scheme(), "http" | "https") => if same(u) || !self.csp.frame(u, &self.addr) { (None, None, false) } else { (Some(Req::new(u.clone(), Kind::Page, Some(self.addr.clone()))), None, false) },
                (_, Some(u)) if u.scheme() == "blob" => (None, blob(u), false),
                (_, Some(u)) if u.scheme() == "data" => (None, u.path().starts_with("text/html").then(|| data_url(u.as_str())).flatten().map(|b| String::from_utf8_lossy(&b).into_owned()), true),
                _ => (None, None, false),
            };
            let open = req.is_some() || html.is_some();
            if open && !near {
                if r.is_some() || !done || hidden >= 3 || html.is_some() { continue }
                hidden += 1;
            }
            let size = size.unwrap_or((if hasty { 300.0 } else { 0.0 }, if hasty { 150.0 } else { 0.0 }));
            let was = self.frames.insert(n, Inside { key: key.clone(), size, open, done: false });
            if open { out(n, Nest::Open { req, html, lone, name: a("name").unwrap_or_default(), sandbox: key.2, size: if size.0 > 0.0 { size } else { (300.0, 150.0) } }) }
            else {
                if was.is_some_and(|f| f.open) { out(n, Nest::Shut) }
                if self.scripting { self.jobs.push_back(Job::Nest(Some(n), "load", String::new(), vec![])) }
            }
        }
    }
    /// İçteki sayfadan haber
    fn inner(&mut self, n: Id, d: Down) {
        if !self.frames.contains_key(&n) { return }
        match d {
            Down::Load(h) => if let Some(f) = self.frames.get_mut(&n) { f.done = true; if self.scripting { self.jobs.push_back(Job::Nest(Some(n), "load", h.to_string(), vec![])) } },
            Down::Say { from, body } => if self.scripting { self.jobs.push_back(Job::Nest(Some(n), "say", from, body)) },
            Down::Aim(r, name) => { self.aim = Some(name); self.go(r, false) }
            Down::Full(on) => { self.wide = Some(n).filter(|_| on); (self.out)(Ev::Full(on)) }
        }
    }
    /// Betikten içteki sayfaya ileti; daha açılmadıysa hemen açılır
    fn say_in(&mut self, n: Id, to: String, body: Vec<u8>) {
        if !self.has(n) { return }
        if self.frames.get(&n).is_none_or(|f| !f.open) { self.hasty.insert(n); self.frames() }
        (self.out)(Ev::Nest(n, Nest::Say { to, body }));
    }
    /// Betik, adresi olmayan iç sayfanın belgesine yazdı
    fn write_in(&mut self, n: Id, h: String) {
        if !self.has(n) || h.len() > 8 << 20 { return }
        self.blank.insert(n, h);
        self.frame_ver = None;
        self.frames();
    }
    fn go_up(&mut self, u: Url, top: bool) { (self.out)(Ev::Up(Up::Go(Req::new(u, Kind::Page, Some(self.addr.clone())), top))) }
    /// Bağlantıyı ya da formu hedefinde açar
    fn go(&mut self, r: Req, new: bool) {
        let aim = self.aim.take().unwrap_or_default();
        let low = aim.to_ascii_lowercase();
        if !new && self.perch.is_some() && matches!(low.as_str(), "_top" | "_parent") { return (self.out)(Ev::Up(Up::Go(r, low == "_top"))) }
        if !new && !aim.is_empty() && !aim.starts_with('_') && self.perch.as_ref().is_none_or(|p| p.name != aim) {
            let d = self.dom.as_ref();
            let hit = d.and_then(|d| { let mut hit = None; d.deep(0, &mut |d, n| { if matches!(d.tag(n), "iframe" | "frame") && d.attr(n, "name") == Some(&*aim) { hit = Some(n) } hit.is_none() }); hit });
            let Some(n) = hit else {
                // Çerçeveli sayfalarda menü yandaki çerçeveyi açar: adı dıştaki sayfa bilir
                return (self.out)(if self.perch.is_some() { Ev::Up(Up::Aim(r, aim)) } else { Ev::Open(r, true) })
            };
            let (size, sandbox) = (self.areas.get(&n).map_or((300.0, 150.0), |a| (a.r.w, a.r.h)), self.attr(n, "sandbox"));
            let key = (self.attr(n, "srcdoc"), self.attr(n, "src").unwrap_or_default().trim().to_string(), sandbox.clone());
            self.blank.remove(&n);
            self.frames.insert(n, Inside { key, size, open: true, done: false });
            return (self.out)(Ev::Nest(n, Nest::Open { req: Some(r), html: None, lone: false, name: aim, sandbox, size }));
        }
        (self.out)(Ev::Open(r, new))
    }
    /// Fare içteki sayfanın üstündeyse ona gider. true: bu sayfa görmez
    fn through(&mut self, m: &Mouse) -> bool {
        if self.frames.is_empty() { return false }
        if !self.stale || m.kind == Act::Down { self.placed() }
        let at = if m.kind == Act::Leave { None } else if self.pulled { self.inner } else { self.under(m.x, m.y).filter(|n| self.frames.get(n).is_some_and(|f| f.open)) };
        let was = std::mem::replace(&mut self.inner, at);
        let pass = |m: Mouse, n: Id| (self.out)(Ev::Nest(n, Nest::Input(Box::new(Cmd::Mouse(m)))));
        if let Some(o) = was.filter(|_| was != at) {
            pass(Mouse { kind: Act::Leave, ..m.clone() }, o);
            // İçteki sayfa imleci değiştirmiş olabilir
            self.cursor = "?";
        }
        match m.kind {
            Act::Down => {
                self.pulled = at.is_some();
                if at != self.keys {
                    self.keys = at;
                    if at.is_some() && self.focus.take().is_some() { self.soon(0) }
                    if self.scripting { self.jobs.push_back(Job::Nest(at, if at.is_some() { "focus" } else { "back" }, String::new(), vec![])) }
                }
            }
            Act::Up if m.held == 0 => self.pulled = false,
            _ => {}
        }
        let Some((n, a)) = at.and_then(|n| Some((n, self.areas.get(&n)?))) else { return false };
        // Yapışkan ya da sabit öğe kaydırmayla gezer
        let slip = self.rects.get(&n).and_then(|s| Some(self.spot(n)?[1] - s.r[1])).unwrap_or(0.0);
        (self.out)(Ev::Nest(n, Nest::Input(Box::new(Cmd::Mouse(Mouse { x: m.x - a.r.x, y: m.y - a.r.y - slip, ..m.clone() })))));
        // İçeri ilk girişi bu sayfa da bilir (mouseover)
        m.kind != Act::Move || was == at
    }
    /// Sürgü (`input type=range`) fareyle ya da parmakla çekilir
    fn drag(&mut self, m: &Mouse) {
        if m.kind == Act::Down && m.button == 0 {
            if !self.sliders() { return }
            self.placed();
            self.pulls = self.under(m.x, m.y).filter(|n| self.tag(*n) == "input" && self.kind(*n) == "range" && self.attr(*n, "disabled").is_none());
        }
        let Some(n) = self.pulls.filter(|n| self.has(*n)) else { return };
        if matches!(m.kind, Act::Up | Act::Leave) || m.kind == Act::Move && m.held == 0 {
            self.pulls = None;
            if self.scripting { self.jobs.push_back(Job::Input(n, "change")) }
            return;
        }
        if !matches!(m.kind, Act::Down | Act::Move) { return }
        let Some([x, _, w, _]) = self.spot(n) else { return };
        let (_, lo, hi, step) = paint::slide(self.d(), n, None);
        let f = ((m.x - x - 8.0) / (w - 16.0).max(1.0)).clamp(0.0, 1.0) as f64;
        let mut v = lo + (hi - lo) * f;
        if step > 0.0 { v = lo + ((v - lo) / step).round() * step; if v > hi + 1e-9 { v -= step } }
        // Adımın gerektirdiğinden çok basamak yazılmaz
        let v = ((v * 1e6).round() / 1e6).to_string();
        if self.values.get(&n) == Some(&v) { return }
        // Kendi sayfalarımızda betik yok: sürgünün yanındaki sayı buradan yürür
        if let Some(d) = self.dom.as_mut().filter(|_| self.own) {
            let say = d.up(n, |d, x| d.tag(x) == "label").and_then(|l| d.elem_kids(l).find(|k| d.attr(*k, "class") == Some("n"))).and_then(|b| d.nodes[b].kids.first().copied());
            if let Some(t) = say { d.set_text(t, format!("%{v}")) }
        }
        self.store(n, v);
        self.soon(0);
        if self.scripting && !matches!(self.jobs.back(), Some(Job::Input(o, "input")) if *o == n) { self.jobs.push_back(Job::Input(n, "input")) }
    }
    fn sliders(&self) -> bool { self.dom.as_ref().is_some_and(|d| { let mut hit = false; d.deep(0, &mut |d, n| { hit |= d.tag(n) == "input" && d.attr(n, "type").is_some_and(|t| t.eq_ignore_ascii_case("range")); !hit }); hit }) }
    /// Betiksiz ya da Boa ile çalışan sayfada farenin ham hareketi: tıklama, sağ tık ve tekerlek
    fn point(&mut self, m: Mouse) {
        match m.kind {
            Act::Move => if self.scripting { self.cmd(Cmd::Hover(m.x, m.y)) } else if !self.stale { self.placed(); let at = self.under(m.x, m.y); self.heat(at); self.pointer(at) },
            Act::Down if m.button == 2 => (self.out)(Ev::Context),
            Act::Down => self.pressed = Some((m.x, m.y)).filter(|_| m.button == 0),
            Act::Up => if self.pressed.take().is_some_and(|p| (p.0 - m.x).hypot(p.1 - m.y) < 6.0) {
                let (y, vh) = (self.y, self.vh);
                let node = self.last.as_ref().and_then(|(_, s)| s.list.hit((m.x, m.y - y), (m.x, m.y), y, vh));
                self.cmd(Cmd::Click { node, x: m.x, y: m.y, new: m.mods & 9 != 0 })
            },
            Act::Wheel => (self.out)(Ev::Turn(m.by.0, m.by.1)),
            Act::Leave => {}
        }
    }

    /// Kullanıcı sayfayla uğraşıyor
    fn meet(&mut self) {
        (self.gesture, self.met) = (Instant::now(), true);
    }
    fn task(&self, f: impl std::future::Future<Output = What> + Send + 'static) {
        let (tx, g, life) = (self.tx.clone(), self.gen, self.life.clone());
        self.ctx.rt.spawn(async move { if let Some(w) = net::either(async { let _ = life.acquire().await; None }, async { Some(f.await) }).await { let _ = tx.send(Cmd::Net(g, w)); } });
    }
    /// Sayfa değişti ya da durduruldu: eskisinin istekleri bırakılır, yenisinin önünde sıra tutmaz
    fn turn(&mut self) {
        self.gen += 1;
        std::mem::replace(&mut self.life, Arc::new(tokio::sync::Semaphore::new(0))).close();
    }
    fn load(&mut self, mut r: Req) {
        if self.boss.is_some() { return }
        if self.boxed { return (self.out)(Ev::Load(r, std::mem::take(&mut self.swap), self.refresh)) }
        (self.out)(Ev::Progress(0.1));
        // Kutunun açılması ağın yanıtıyla aynı anda sürer
        if self.boxable(&r.url) && self.next.is_none() && !self.far.as_ref().is_some_and(|k| k.holds(&r.url)) { self.next = self.kutu() }
        if let Some(w) = &self.role { r.within = cerceve::within(w) }
        let n = self.ctx.net.clone();
        let (from, came) = (r.url.clone(), r.from.clone());
        let scripts = !self.plain && self.ctx.js.load(Relaxed);
        self.trip += 1;
        let (tx, g) = (self.tx.clone(), self.trip);
        self.ctx.rt.spawn(async move {
            let mut got = n.open(r, scripts).await;
            // Sunucu bu adı kendisi yazamaz
            if let Ok(r) = &mut got { r.head.remove(net::CAME); if let Some(c) = came.and_then(|c| net::referrer(&c, &r.url)) { r.head.insert(net::CAME.into(), c); } }
            let _ = tx.send(Cmd::Net(g, What::Page(got, from)));
        });
    }
    fn progress(&self) {
        let left = self.busy + self.sheets_left;
        (self.out)(Ev::Progress(if left == 0 { 1.0 } else { 0.4 + 0.55 * (1.0 - left as f32 / self.total.max(1) as f32).max(0.0) }));
    }

    fn got(&mut self, w: What) {
        match w {
            What::Page(Err(e), u) => (self.out)(Ev::Error(u, e)),
            What::Page(Ok(r), _) => self.page(r),
            What::Css(slot, t) => {
                self.sheets_left = self.sheets_left.saturating_sub(1);
                if let Some(n) = self.css.iter().find(|s| s.key == slot).map(|s| s.node).filter(|_| self.scripting) { self.jobs.push_back(Job::Loaded(n, t.is_some())) }
                if let Some(t) = t {
                    self.sheet(slot, t, None);
                }
                self.recast = true;
                self.progress();
                self.soon(if self.sheets_left == 0 { 0 } else { 80 });
            }
            What::Script(n, t, made) => {
                self.forged.extend(made);
                self.heavy += t.as_ref().map_or(0, String::len);
                self.files += t.is_some() as usize;
                if self.heavy > self.most() || self.files > MANY {
                    self.needs("Bu site ağır");
                }
                if let Some(q) = self.queue.iter_mut().find(|q| q.0 == n && matches!(q.1, Src::Wait)) {
                    q.1 = t.map_or(Src::Bad, Src::Got);
                } else if let Some(q) = self.chain.iter_mut().find(|q| q.0 == n && matches!(q.1, Src::Wait)) {
                    q.1 = t.map_or(Src::Bad, Src::Got);
                    while self.chain.front().is_some_and(|q| !matches!(q.1, Src::Wait)) {
                        let Some((n, s)) = self.chain.pop_front() else { break };
                        let ok = matches!(s, Src::Got(_));
                        if let Src::Got(t) = s { self.jobs.push_back(Job::Script(n, t)) }
                        self.jobs.push_back(Job::Loaded(n, ok));
                    }
                } else {
                    self.loose.retain(|l| *l != n);
                    match t { Some(t) => { self.jobs.push_back(Job::Script(n, t)); self.jobs.push_back(Job::Loaded(n, true)) } None => self.jobs.push_back(Job::Loaded(n, false)) }
                }
                self.progress();
            }
            What::Module(u, got, json) => {
                self.coming = self.coming.saturating_sub(1);
                self.heavy += got.as_ref().map_or(0, |g| g.1.len());
                self.files += 1;
                if self.heavy > self.most() || self.files > MANY { self.needs("Bu site ağır") }
                if self.scripting { self.jobs.push_back(Job::Module(u, got, json)) }
                self.progress();
            }
            What::Heard(i, b) => { let l = b.map(|b| self.sound.keep(b)); self.jobs.push_back(Job::Heard(i, l)) }
            What::Crew(i, b) => if i == 0 || self.crews.contains_key(&i) { self.jobs.push_back(Job::Crew(i, b)) },
            What::Hushed(i) => self.jobs.push_back(Job::Hushed(i)),
            What::Film(n) => if self.films.contains_key(&n) && !self.jobs.iter().any(|j| matches!(j, Job::Film(i) if *i == n)) { self.jobs.push_back(Job::Film(n)) },
            What::Flow(i, f) => {
                match &f {
                    net::Flow::Head(s, u, _) if *s >= 400 && Url::parse(u).is_ok_and(|u| u.host_str().is_some_and(|h| h.ends_with(".googlevideo.com"))) => self.sour = format!("istek {s}"),
                    net::Flow::End(Some(e)) => self.sour = format!("istek: {e}"),
                    _ => {}
                }
                if matches!(f, net::Flow::End(_)) { self.flows.remove(&i); self.wires.remove(&i); } else if !self.flows.contains_key(&i) { return }
                // Betik meşgulken gelen parçalar tek parçada verilir
                match (f, self.jobs.back_mut()) { (net::Flow::Data(d), Some(Job::Flow(j, net::Flow::Data(b)))) if *j == i && b.len() < 4 << 20 => b.extend(d), (f, _) => self.jobs.push_back(Job::Flow(i, f)) }
            }
            What::Fetch(i, r) => {
                let (st, u, h, b) = match r {
                    Ok(r) => { let ct = r.head.get("content-type").cloned().unwrap_or_default(); let h = r.head.iter().filter(|h| !h.0.starts_with("set-cookie")).map(|h| format!("{}: {}\n", h.0, h.1)).collect(); (r.status, r.url.to_string(), h, decode_text(&r.body, if ct.contains("charset") { &ct } else { "charset=utf-8" })) }
                    Err(e) => (0, String::new(), String::new(), e),
                };
                if self.scripting { self.jobs.push_back(Job::Fetch(i, st, u, h, b)) }
            }
            What::Ad(k) => {
                self.ads.insert(k.clone());
                self.got(What::Img(k, None));
            }
            What::Img(k, d) => {
                self.busy = self.busy.saturating_sub(1);
                let n = match d {
                    Some((b, n)) => { self.bytes.insert(k.clone(), b); n }
                    None => Natural { w: 0.0, h: 0.0, loose: false },
                };
                self.sizes.insert(k.clone(), n);
                self.seen(&k);
                self.progress();
                self.soon(if self.busy == 0 { 0 } else { 120 });
            }
            What::Sprite(k, d) => {
                self.busy = self.busy.saturating_sub(1);
                self.progress();
                if let Some(d) = d { self.sprites.insert(k, d); self.iconic = true; self.soon(20) }
            }
            What::Pic(k, d) => {
                self.decoding.remove(&k);
                if let (Some(d), true) = (d, self.shown) {
                    self.pic(k, d);
                    if self.decoding.is_empty() { self.send() } else if self.pics.len() % 6 == 0 { self.send() }
                }
            }
            What::Font(u, got) => {
                self.busy = self.busy.saturating_sub(1);
                self.sh.arrived(&u, got);
                self.types_gen += 1;
                self.progress();
                self.soon(if self.busy == 0 { 0 } else { 60 });
            }
            What::Icon(p) => (self.out)(Ev::Icon(p)),
        }
    }

    fn page(&mut self, r: Resp) {
        let odd = r.odd();
        if let Some((name, size)) = r.file {
            self.leaving = false;
            (self.out)(Ev::Progress(1.0));
            if odd && !(self.judged && !self.touched()) { return self.needs("Site KızılFire'a sayfa yerine dosya verdi") }
            let has = |k: &str, l: &[&str]| r.head.get(k).is_some_and(|v| { let v = v.trim().to_ascii_lowercase(); l.iter().any(|p| v.starts_with(p)) });
            let view = r.status == 200 && has("content-type", &["application/pdf", "video/", "audio/"]) && !has("content-disposition", &["attachment"]);
            (self.out)(Ev::File { name, size, view, req: Req::new(r.url, Kind::Page, None) });
            return;
        }
        let mime = r.mime();
        self.ctx.net.learn(&r);
        if let Some(w) = self.role.clone() {
            if !w.welcome(&r) {
                let t = note(&format!("{} başka sayfaların içinde açılmıyor.", r.url.host_str().unwrap_or("Bu site")), Some(&r.url));
                (self.far, self.next) = (None, None);
                return self.open(r.url, &t, true);
            }
            (self.part, self.perch) = (w.part(Some(&r.url)), Some(w.perch(&r.url)));
            self.plain |= !w.scripts;
        }
        if !self.boxed { self.invited = if self.plain { vec![] } else { self.ctx.net.kit().guests(&r.url, self.role.is_none()) } }
        let r = if !self.plain && self.boxable(&r.url) && !mime.starts_with("image/") && (active(&r.body) || self.invited.iter().any(Guest::acts)) { match self.put(r) { Ok(()) => return, Err(r) => r } } else { r };
        (self.far, self.next) = (None, None);
        let text = |b: &[u8]| decode_text(b, r.head.get("content-type").map(String::as_str).unwrap_or(""));
        let plain = |s: &str| format!("<pre style=\"white-space:pre-wrap;overflow-wrap:break-word\">{}</pre>", html_escape(s));
        let src = if mime.starts_with("image/") || mime.is_empty() && image::guess_format(&r.body).is_ok() {
            format!("<title>{0}</title><body style=\"margin:0;background:#0e0e12;display:flex;align-items:center;justify-content:center;min-height:100vh\"><img src=\"{0}\" style=\"max-width:100%\">", html_escape(r.url.as_str()))
        } else if mime.ends_with("/xml") || mime.ends_with("+xml") {
            let t = text(&r.body);
            html::from_xml(&t).unwrap_or_else(|| if looks_html(&t) || mime.contains("html") { t } else { plain(&t) })
        } else if mime.starts_with("text/") && mime != "text/html" || mime.contains("json") || mime.contains("javascript") {
            plain(&text(&r.body))
        } else {
            let t = text(&r.body);
            if mime.is_empty() || mime.contains("unknown") {
                let strict = r.head.get("x-content-type-options").is_some_and(|v| v.trim().eq_ignore_ascii_case("nosniff"));
                if t.trim_start().starts_with("<?xml") { html::from_xml(&t).unwrap_or(t) } else if looks_html(&t) && !strict { t } else { plain(&t) }
            } else { t }
        };
        // Robot denetimi yapan ara sayfalar yalnızca tam bir tarayıcıyı geçirir
        let guard = r.head.contains_key("cf-mitigated") || matches!(r.status, 403 | 429 | 503) && (r.head.get("server").is_some_and(|s| s.to_ascii_lowercase().contains("cloudflare")) || src.contains("captcha") || src.contains("challenge"));
        self.fetched = 0;
        self.came = r.head.get(net::CAME).cloned().unwrap_or_default();
        self.csp = Csp::new(r.head.get("content-security-policy").map_or("", String::as_str));
        self.judged = false;
        self.open(r.url, &src, false);
        if guard {
            self.needs("Site robot denetimi yapıyor")
        } else if src.contains("elementor-invisible") {
            // Bu site yapıcının bölümleri ancak kendi canlandırmasıyla görünür
            self.needs(VEIL)
        }
    }

    fn open(&mut self, url: Url, src: &str, own: bool) {
        self.turn();
        self.quit();
        self.crowd = Arc::new(if own { vec![] } else { std::mem::take(&mut self.invited) });
        // Eklentinin betiği, sayfanın kendi betiği olmasa da çalışır; yalnızca kutuda
        self.scripting = !own && !self.plain && self.ctx.js.load(Relaxed) && (active(src.as_bytes()) || self.boxed && self.crowd.iter().any(Guest::acts));
        self.fire = self.scripting && (self.boxed || crate::web::fire(&url));
        // Betik çalışmayacaksa <noscript> içeriği gösterilir
        let mut dom = html::parse(src, self.scripting);
        (self.told, self.framed) = (false, ["iframe", "frame", "object", "embed"].iter().any(|t| dom.find(t).is_some()));
        self.mute = self.scripting;
        self.src = if self.scripting { src.to_string() } else { String::new() };
        self.bare_page();
        self.own = own;
        self.addr = url.clone();
        (self.trail, self.step) = (vec![0], 0);
        self.url = dom.find("base").and_then(|b| dom.attr(b, "href")).and_then(|h| url.join(h).ok()).filter(|b| !own && matches!(b.scheme(), "http" | "https") && url.scheme().starts_with("http")).unwrap_or(url.clone());
        let page = url.clone();
        (self.out)(Ev::Commit { url, own, swap: std::mem::take(&mut self.swap) });
        self.tr = dom.elem_kids(0).next().and_then(|h| dom.attr(h, "lang")).is_some_and(|l| l.to_ascii_lowercase().starts_with("tr"));
        let (mut icons, mut go) = (vec![], None);
        dom.walk(0, &mut |d, n| {
            match d.tag(n) {
                "link" => {
                    let rel = d.attr(n, "rel").unwrap_or("").to_ascii_lowercase();
                    let href = d.attr(n, "href").unwrap_or("");
                    if rel.split_whitespace().any(|r| r == "icon") && !href.is_empty() {
                        icons.push(href.to_string());
                    }
                }
                "meta" if d.attr(n, "http-equiv").is_some_and(|h| h.eq_ignore_ascii_case("content-security-policy")) && self.csp.0.is_none() => self.csp = Csp::new(d.attr(n, "content").unwrap_or("")),
                "meta" if d.attr(n, "http-equiv").is_some_and(|h| h.eq_ignore_ascii_case("refresh")) => {
                    let c = d.attr(n, "content").unwrap_or("");
                    let (s, u) = c.split_once([';', ',']).unwrap_or((c, ""));
                    let u = u.trim();
                    let u = if u.to_ascii_lowercase().starts_with("url") { u[3..].trim_start().trim_start_matches('=').trim().trim_matches(['"', '\'']) } else { u };
                    if s.trim().parse::<f32>().is_ok_and(|s| s <= 5.0) && !u.is_empty() {
                        go = Some(u.to_string());
                    }
                }
                _ => {}
            }
            true
        });
        dom.declared();
        self.dom = Some(dom);
        self.aimed();
        self.retitle();
        // Kendi kendini yenileyen sayfa en çok beş kez izlenir
        if let Some(u) = go.filter(|_| !own && self.refresh < 5).and_then(|u| self.url.join(&u).ok()).filter(|u| u.scheme().starts_with("http") && (!net::is_local(u) || net::is_local(&self.url))) {
            self.refresh += 1;
            self.swap = true;
            self.load(Req::new(u, Kind::Page, Some(self.url.clone())));
            return;
        }
        self.css_until = Instant::now() + Duration::from_millis(2500);
        for c in self.crowd.clone().iter().flat_map(|g| &g.css) { self.overlay(c, true) }
        self.styles();
        if self.scripting { self.collect() }
        if !own && self.boss.is_none() && self.perch.is_none() && page.scheme().starts_with("http") {
            // Sonuncusu en büyüğüdür; açılamazsa öncekiler, en son sitenin kökündeki denenir
            icons.reverse();
            icons.truncate(3);
            let from = self.url.clone();
            let mut l: Vec<Url> = icons.iter().filter_map(|h| from.join(h).ok()).collect();
            l.extend(page.join("/favicon.ico"));
            let mut met = HashSet::new();
            l.retain(|u| matches!(u.scheme(), "http" | "https" | "data") && met.insert(u.to_string()));
            if !l.is_empty() {
                let (n, db) = (self.ctx.net.clone(), self.ctx.fonts.db.clone());
                let w = self.within();
                self.task(async move {
                    for u in l {
                        let b = if u.scheme() == "data" { data_url(u.as_str()) } else {
                            n.get(Req { url: u, kind: Kind::Image, body: None, from: Some(page.clone()), extra: None, within: w.clone() }).await.ok().filter(|r| r.status == 200).map(|r| r.body.to_vec())
                        };
                        let (Some(b), db) = (b.filter(|b| b.len() < 1 << 20), db.clone()) else { continue };
                        if let Some(p) = tokio::task::spawn_blocking(move || paint::decode(&b, ICON, ICON, &db)).await.ok().flatten() { return What::Icon(p) }
                    }
                    What::Icon(vec![])
                });
            }
        }
        self.judge = (!own && !self.scripting).then(|| Instant::now() + Duration::from_millis(1500));
        self.progress();
        self.due = None;
        self.soon(0);
    }

    /// Eklentinin biçimi: sayfanın kendi biçimlerinden sonra gelir
    fn overlay(&mut self, css: &str, on: bool) {
        const OURS: u32 = 127 << js::PART;
        let old = self.made.iter().find(|m| *m.0 >= OURS && m.1.get(1..) == Some(css)).map(|m| *m.0);
        match (old, on) {
            (None, true) => {
                let i = OURS + self.made.keys().filter(|k| **k >= OURS).max().map_or(0, |k| k - OURS + 1);
                self.made.insert(i, format!("s{css}").into());
                self.adopted.entry(0).or_default().push(i);
            }
            (Some(i), false) => { self.made.remove(&i); if let Some(l) = self.adopted.get_mut(&0) { l.retain(|x| *x != i) } }
            _ => return,
        }
        self.touch(true)
    }
    /// Eski sayfadan kalan her şeyi bırakır
    fn bare_page(&mut self) {
        self.dom = None;
        self.sizes = Noted::default();
        self.bytes = HashMap::new();
        (self.pics, self.spares, self.sums) = Default::default();
        self.asked = HashSet::new();
        self.ads = HashSet::new();
        self.decoding = HashSet::new();
        self.values = Noted::default();
        (self.docs, self.marks) = Default::default();
        self.css = vec![];
        self.sprites = HashMap::new();
        self.rolls = HashMap::new();
        self.bald();
        self.misplace();
        (self.memo, self.arts, self.lives, self.stains, self.stamps) = Default::default();
        (self.sets, self.parsed, self.made, self.adopted) = Default::default();
        (self.imports, self.sheets_left, self.busy, self.total) = (0, 0, 0, 0);
        (self.focus, self.last) = (None, None);
        self.y = 0.0;
        (self.frames, self.frame_ids, self.frame_ver, self.blank, self.hasty) = Default::default();
        (self.inner, self.pulled, self.keys, self.pressed) = (None, false, None, None);
    }
    /// Biçimleri ve kutuları bırakır; gerekince baştan kurulurlar
    fn bald(&mut self) {
        (self.cascade, self.tree, self.basis) = (None, None, None);
        (self.looks, self.shows, self.uses) = Default::default();
        (self.unread, self.stale) = (true, true);
    }

    fn media(&self) -> Media {
        Media { w: self.vw, h: self.vh, dark: self.dark || self.own }
    }
    /// Belgedeki biçim öğelerini sırasıyla toplar; değişmeyenler yeniden okunmaz
    fn styles(&mut self) {
        self.restyle = false;
        let Some(d) = self.dom.as_ref() else { return };
        let (mut l, mut hints) = (vec![], vec![]);
        let mut roots = vec![0];
        if !d.shades.is_empty() { d.deep(0, &mut |d, n| { roots.extend(d.shades.get(&n)); d.tag(n) != "template" }) }
        for scope in roots {
        d.walk(scope, &mut |d, n| {
            let tag = d.tag(n);
            if tag == "style" {
                l.push((n, scope, Arc::from(format!("s{}", d.text(n))), d.attr(n, "media").unwrap_or("").to_string()));
            } else if tag == "link" && d.attr(n, "disabled").is_none() {
                let rel = d.attr(n, "rel").unwrap_or("").to_ascii_lowercase();
                let href = d.attr(n, "href").unwrap_or("");
                if rel.split_whitespace().any(|r| r == "stylesheet") && !rel.contains("alternate") && !href.is_empty() && l.len() < 200 {
                    let media = d.attr(n, "media").unwrap_or("").to_string();
                    if paper(&media) { hints.push((n, Arc::from(href))) }
                    l.push((n, scope, Arc::from(format!("l{href}")), media));
                } else if rel.split_whitespace().any(|r| matches!(r, "preload" | "prefetch" | "modulepreload")) && !href.is_empty() {
                    hints.push((n, Arc::from(href)));
                }
            }
            tag != "template"
        });
        // Benimsenen sayfalar kökün kendi sayfalarından sonra gelir
        if let Some(a) = self.adopted.get(&scope) { l.extend(a.iter().filter_map(|i| Some((scope, scope, self.made.get(i)?.clone(), String::new())))) }
        }
        let mut old: HashMap<Id, Vec<Slot>> = HashMap::new();
        for s in std::mem::take(&mut self.css) { old.entry(s.node).or_default().push(s) }
        let mut todo = vec![];
        for (node, scope, sig, media) in l {
            let (mut same, rest): (Vec<Slot>, Vec<Slot>) = old.remove(&node).unwrap_or_default().into_iter().partition(|s| s.sig == sig && s.media == media && s.scope == scope);
            if !rest.is_empty() { old.insert(node, rest); }
            if same.is_empty() {
                self.slots += 1;
                if !paper(&media) { todo.push((self.slots, sig.clone())) }
                same.push(Slot { key: self.slots, node, scope, sig, media, src: String::new(), sheet: None, other: None, layer: Arc::default() });
            }
            self.css.append(&mut same);
        }
        // Ön yükleme indirilmeden bitmiş sayılır: siteler onu en çok `onload="this.rel='stylesheet'"` ile, sayfayı
        // bekletmeden biçim yüklemek için kullanır; dosyanın kendisi o zaman istenir. `media="print"` de böyledir
        for h in hints { if self.scripting && self.hinted.len() < 500 && self.hinted.insert(h.clone()) { if self.phase > 0 { self.jobs.push_back(Job::Loaded(h.0, true)) } else { self.hints.push(h.0) } } }
        for (key, sig) in todo {
            if let Some(h) = sig.strip_prefix('l') { self.fetch_css(key, h) } else { self.sheet(key, sig[1..].to_string(), Some(&sig)) }
        }
        self.recast = true;
    }
    /// Pencere boyu ya da tema değişince ortam sorgulu sayfalar yeniden okunur
    fn remedia(&mut self) {
        // Aynı bileşenlerin ortak sayfaları boya uymuyorsa atılır, yenisi kurulurken yeniden okunur
        let (m, old) = (self.media(), self.basis.as_ref().map(|b| Media { w: b.w, h: b.h, dark: b.dark || self.own }));
        self.parsed.retain(|_, s| s.suits(m));
        if old.is_none_or(|o| self.css.iter().any(|s| css::media(&s.media, m) != css::media(&s.media, o))) { self.recast = true }
        for s in &mut self.css {
            if s.sheet.as_ref().is_some_and(|x| !x.suits(m)) && !s.src.is_empty() {
                self.recast = true;
                // Tam ekrandan dönünce önceki boyun sayfası hazırdır
                let n = s.other.take().filter(|o| o.suits(m)).unwrap_or_else(|| { let mut n = Sheet::default(); css::sheet(&s.src, m, &mut n); n.into() });
                s.other = s.sheet.replace(n);
            }
        }
    }
    /// `same`: aynı yazıyla kurulan sayfalar (bileşen örnekleri) bir kez okunur
    fn sheet(&mut self, slot: u64, t: String, same: Option<&Arc<str>>) {
        let Some(i) = self.css.iter().position(|x| x.key == slot) else { return };
        let s = match same.and_then(|k| self.parsed.get(k)) {
            Some(s) => s.clone(),
            None => {
                let mut s = Sheet::default();
                css::sheet(&t, self.media(), &mut s);
                let s = Arc::new(s);
                if self.parsed.len() > 2000 { self.parsed.clear() }
                if let Some(k) = same.filter(|_| s.imports.is_empty()) { self.parsed.insert(k.clone(), s.clone()); }
                s
            }
        };
        let imports = s.imports.clone();
        let keep = t.contains("@media") || t.contains("@container");
        (self.css[i].sheet, self.css[i].other) = (Some(s), None);
        self.css[i].src = if keep { t } else { String::new() };
        self.recast = true;
        let (node, scope, sig, media, up) = (self.css[i].node, self.css[i].scope, self.css[i].sig.clone(), self.css[i].media.clone(), self.css[i].layer.clone());
        for (k, u) in imports.into_iter().enumerate() {
            if self.imports < 20 {
                // İçe aktarılan sayfa, aktaran kuraldan önce gelir
                self.imports += 1;
                self.slots += 1;
                let key = self.slots;
                let layer = (css::sublayer(&up.0, &u.layer), up.1.iter().cloned().chain(u.before.iter().map(|l| css::sublayer(&up.0, l))).collect());
                self.css.insert(i + k, Slot { key, node, scope, sig: sig.clone(), media: media.clone(), src: String::new(), sheet: None, other: None, layer: layer.into() });
                self.fetch_css(key, &u.url);
            }
        }
    }
    fn fetch_css(&mut self, slot: u64, href: &str) {
        let Ok(u) = self.url.join(href.trim()) else { return };
        let (n, from, blobs) = (self.ctx.net.clone(), self.url.clone(), self.blobs.clone());
        self.sheets_left += 1;
        self.total += 1;
        let base = u.clone();
        let w = self.within();
        self.task(async move {
            let r = blobs.ask(&n, Req { url: u, kind: Kind::Style, body: None, from: Some(from), extra: None, within: w.clone() }).await;
            // Biçim dosyası gibi istenen ama öyle olmayan yanıt kullanılmaz
            What::Css(slot, r.ok().filter(|r| r.status == 200 && !r.mime().contains("html") && !r.mime().contains("json")).map(|r| absolute(&decode_text(&r.body, r.head.get("content-type").map(String::as_str).unwrap_or("")), &base)))
        });
    }

    // ---- yerleşim ve çizim listesi ----

    /// Belgedeki değişiklikleri biçimlere işler; yerleşime dokunmaz
    fn sync(&mut self) -> Option<()> {
        (self.looks.moves.now, self.looks.moves.live) = (clock(), self.last.is_some() && self.sheets_left == 0 && (self.phase > 0 || !self.scripting));
        if !self.unread { return self.dom.as_ref().map(|_| ()) }
        if self.restyle { self.styles() }
        // Tam ekrandaki öğe sayfadan kaldırıldıysa tam ekran da biter
        if let Some(d) = self.dom.as_mut().filter(|d| d.full.is_some_and(|n| !d.live(n))) { d.full = None; (self.out)(Ev::Full(false)) }
        if let Some(d) = self.dom.as_mut().filter(|d| !d.tops.is_empty()) { let l: Vec<_> = d.tops.iter().copied().filter(|t| d.live(t.0)).collect(); d.tops = l }
        let (m, live) = (self.media(), self.rich());
        let log = std::mem::take(&mut self.dom.as_mut()?.log);
        let dom = self.dom.as_ref()?;
        let now = Basis { w: self.vw, h: self.vh, k: self.k, dark: self.dark, live, ads: !self.own && self.ctx.net.adblock.load(Relaxed), mute: self.mute, full: dom.full, tops: dom.tops.clone() };
        // Her şey baştan mı hesaplanacak: 2 kurallar da değişti, 1 yalnızca belge
        let mut anew = 2 * (self.basis.as_ref() != Some(&now)) as u8;
        self.basis = Some(now);
        if self.recast || self.cascade.is_none() {
            self.recast = false;
            let l = self.css.iter().filter(|s| css::media(&s.media, m)).filter_map(|s| s.sheet.as_ref()).flat_map(|s| s.faces.iter().cloned()).collect();
            if self.sh.set_web(l) { self.types_gen += 1 }
            let mut by: HashMap<Id, Sheets> = HashMap::from([(0, vec![])]);
            for s in self.css.iter().filter(|s| css::media(&s.media, m)) { if let Some(t) = &s.sheet { by.entry(s.scope).or_default().push((t.clone(), s.layer.clone())) } }
            let mut seen = Sets::new();
            let mut set = |l: Sheets, ua: bool| -> Arc<Set> {
                let mut k: Vec<usize> = l.iter().flat_map(|s| [Arc::as_ptr(&s.0) as usize, Arc::as_ptr(&s.1) as *const u8 as usize]).collect();
                k.push(ua as usize);
                if let Some(s) = seen.get(&k) { return s.1.clone() }
                let e = self.sets.remove(&k).unwrap_or_else(|| {
                    let mut v = if ua { vec![(0u8, style::ua(self.fire), "", &[][..])] } else { vec![] };
                    v.extend(l.iter().map(|(s, at)| (1, &**s, at.0.as_str(), &at.1[..])));
                    let s = Set::new(&v).into();
                    (l, s)
                });
                let r = e.1.clone();
                seen.insert(k, e);
                r
            };
            let base = set(by.remove(&0).unwrap_or_default(), true);
            let shades = by.into_iter().map(|(n, l)| (n, set(l, false))).collect();
            self.sets = seen;
            match &mut self.cascade {
                Some(c) => match c.reset(base, shades) { Some((l, shift)) => {
                    if let Some(s) = shift { self.looks.shift(c, dom, &s); self.iconic = true }
                    for s in l { self.looks.rescope(dom, s) }
                }, None => anew = 2 },
                None => { self.cascade = Some(Cascade::new(base, shades, Env { rem: 16.0, vw: self.vw, vh: self.vh, ch: 0.5 })); anew = 2 }
            }
        }
        let css = self.cascade.as_mut()?;
        (css.dark, css.scripts, css.quirks) = (self.dark && !self.own, self.mute, self.dom.as_ref().is_some_and(|d| d.quirks));
        // Çizim alanlarının ve canlı SVG'lerin boyu özniteliklerindedir
        if self.scripting && (anew > 0 || log.all || !log.fresh.is_empty() || log.attrs.keys().any(|k| matches!(k.1.as_str(), "width" | "height" | "viewBox" | "viewbox" | "poster" | "style"))) {
            let mut areas = vec![];
            dom.deep(0, &mut |d, n| { match d.tag(n) {
                "canvas" => areas.push((format!("tuval:{n}"), side(d, n, "width", 300) as f32, side(d, n, "height", 150) as f32)),
                "svg" if live => { let (w, h) = svg::natural(d, n); areas.push((format!("{LIVE}{n}"), w, h)); return false }
                "video" if self.fire && d.attr(n, "poster").is_none_or(|p| p.trim().is_empty()) => if !self.sizes.contains_key(&*format!("{FILM}{n}")) { areas.push((format!("{FILM}{n}"), 300.0, 150.0)) },
                _ => {}
            } true });
            for (k, w, h) in areas { if !self.sizes.get(&*k).is_some_and(|z| (z.w, z.h) == (w, h)) { self.sizes.insert(k.into(), Natural { w, h, loose: false }); } }
        }
        if !self.sizes.contains_key("") { self.sizes.insert("".into(), Natural { w: 0.0, h: 0.0, loose: false }); }
        // Sayfadaki bir simge değiştiyse onu kullanan öğeler de değişir
        let drawn = |n: Id| { let mut hit = dom.up(n, |d, x| matches!(d.tag(x), "svg" | "symbol")).is_some(); if !hit { dom.walk(n, &mut |d, x| { hit |= d.tag(x) == "svg"; !hit }) } hit };
        let iconic = std::mem::take(&mut self.iconic) || !self.uses.is_empty() && (log.fresh.iter().any(|n| drawn(*n)) || log.kids.iter().chain(log.attrs.keys().map(|k| &k.0)).any(|n| dom.up(*n, |d, x| matches!(d.tag(x), "svg" | "symbol")).is_some()));
        // `<picture>` içindeki seçenekler değiştiyse resim yeniden seçilir
        let framed: Vec<Id> = log.attrs.keys().filter(|k| dom.tag(k.0) == "source").filter_map(|k| dom.nodes[k.0].parent).chain(log.kids.iter().copied()).filter(|p| dom.tag(*p) == "picture").flat_map(|p| dom.elem_kids(p).filter(|k| dom.tag(*k) == "img")).collect();
        if anew == 0 && !self.looks.absorb(css, dom, log) { anew = 1 }
        if anew == 0 { for n in framed { self.looks.soil(dom, n, true) } }
        // rem, <html>'in yazı boyudur (`html{font-size:62.5%}` çok yaygındır); onun kendi boyu ilk değere göre hesaplanır
        let html = dom.elem_kids(0).next();
        if anew == 2 || html.is_some_and(|h| !self.looks.valid(h)) {
            css.env = Env { rem: 16.0, vw: self.vw, vh: self.vh, ch: 0.5 };
            let rem = html.map_or(16.0, |h| css.style(dom, h, &Style::root()).0.size.max(1.0));
            css.env.rem = rem;
            if rem != self.rem { (self.rem, anew) = (rem, 2) }
        }
        if anew > 0 {
            if anew == 2 { self.looks.renew() } else { self.looks.clear() }
            self.tree = None;
            self.shows.clear();
            self.uses.clear();
        }
        // Değeri, resmi ya da simgesi değişen öğelerin kutusu yeniden kurulur
        for n in self.values.news.drain() { if n < dom.nodes.len() { self.looks.soil(dom, n, true) } }
        for k in self.sizes.news.drain() { for n in self.shows.get(&k).into_iter().flatten() { self.looks.soil(dom, *n, true) } }
        if iconic { for n in &self.uses { self.looks.soil(dom, *n, true) } }
        self.unread = false;
        Some(())
    }

    /// Yerleşimi yeniler: değişmeyen kutular ve ölçüler önceki yerleşimden kalır
    fn arrange(&mut self) -> Option<()> {
        let from = Instant::now();
        self.sync()?;
        let styled = from.elapsed();
        let (key, live) = (keyer(self.url.clone(), self.own), self.rich());
        let mut wants = vec![];
        let mut built;
        let mut round = 0;
        loop {
            let (dom, css) = (self.dom.as_ref()?, self.cascade.as_ref()?);
            let ads = (!self.own && self.ctx.net.adblock.load(Relaxed)).then_some(crate::ads::Ads { blocked: &self.ads });
            let mut l = Layouter { dom, css, rows: 0, trim: 0.0, looks: &mut self.looks, kept: HashMap::new(), shows: &mut self.shows, uses: &mut self.uses, gen: self.types_gen, light: false, tall: (-1.0, false), grown: false, tally: 0, sh: &mut self.sh, env: css.env, dpr: self.k, images: &self.sizes, sprites: &self.sprites, counts: HashMap::new(), held: vec![], key: &key, values: &self.values, dark: self.dark || self.own, dark_page: false, budget: 400_000, work: 2_000_000, tr: self.tr, wanted: vec![], live, ads };
            let mut b = l.tree(self.tree.take().map(|t| t.0));
            built = Instant::now();
            let h = l.page(&mut b);
            let (env, dark) = (l.env, l.dark_page);
            wants.append(&mut l.wanted);
            self.looks.settle();
            self.tree = Some((b, h, dark, env));
            // Kapsayıcı sorgusu olan sayfa, kapsayıcıların yeni boyuna göre bir daha yerleştirilir
            round += 1;
            if round > 4 || !css.asks() { break }
            let mut l = vec![];
            if let Some(t) = &self.tree { layout::boxes(&t.0, t.3, &mut l) }
            let old = &css.boxes;
            l.retain(|(n, w, h)| old.get(n).is_none_or(|o| (o.0 - w).abs() > 0.05 || (o.1 - h).abs() > 0.05));
            if l.is_empty() { break }
            let (dom, css) = (self.dom.as_ref()?, self.cascade.as_mut()?);
            for (n, w, h) in l { css.boxes.insert(n, (w, h)); self.looks.resized(dom, n) }
        }
        self.misplace();
        (self.stale, self.unsent) = (false, true);
        for k in wants { self.want(k) }
        for u in self.sh.wants() { self.want_font(u) }
        if crate::noisy() && from.elapsed().as_millis() > 100 { eprintln!("yerleşim: {} ms (biçim {}, kutular {})", from.elapsed().as_millis(), styled.as_millis(), built.duration_since(from + styled).as_millis()) }
        Some(())
    }

    /// Kutulardan çizim listesini ve bütün öğelerin yerlerini çıkarır
    fn list(&mut self) {
        let from = Instant::now();
        self.misplace();
        let pulled = self.own && self.sliders();
        let key = keyer(self.url.clone(), self.own);
        let (Some(dom), Some((b, h, dark, env))) = (&self.dom, &self.tree) else { return };
        let mut bl = Builder::new(dom, &mut self.sh, *env, self.focus, &self.values, &self.sizes, &key);
        bl.tail = self.tail.filter(|t| self.focus.is_some_and(|f| f.0 == t.0)).map(|t| t.1);
        // Öğelerin yeri betiklere, `:hover` kurallarına ve kendi sayfamızın sürgülerine gerekir
        bl.all = (self.scripting || pulled || self.framed || self.perch.is_some() || self.cascade.as_ref().is_some_and(|c| c.knows(":hover"))).then(Vec::new);
        bl.rolls = self.rolls.clone();
        let (list, want, all) = bl.run(b);
        let laid = Laid { h: *h, dark: *dark, list };
        if let Some(css) = self.cascade.as_ref().filter(|_| crate::chatty() == 2) { eprintln!("kutular:"); outline(dom, css, b, (0.0, 0.0), 0, &mut 160) }
        self.settle_places(&laid.list, all.unwrap_or_default());
        self.listed = true;
        self.ready = Some(laid);
        for k in want { self.want(k) }
        for u in self.sh.wants() { self.want_font(u) }
        if crate::noisy() && from.elapsed().as_millis() > 100 { eprintln!("çizim listesi: {} ms", from.elapsed().as_millis()) }
    }
    /// Listenin söylediği yerleri not eder
    fn settle_places(&mut self, list: &List, all: Vec<paint::Place>) {
        let first = self.held.len();
        self.held.extend(list.sticky());
        for a in &list.areas {
            if let Some(r) = self.rolls.get_mut(&a.node) { (r.0, r.1) = a.at }
            self.areas.insert(a.node, a.clone());
        }
        // Yeri şimdilik yalnızca `::before` ve `::after` kutusundan bilinen öğeler: kendi kutusu gelince o geçerli olur
        let mut guess = HashSet::new();
        for paint::Place { r: q, node: n, fixed, seen, stick, size, extra, veil } in all {
            let stick = stick.map(|i| i + first);
            if let Some(q) = seen { self.order.push((q, n, fixed, stick)) }
            if veil || extra && self.rects.contains_key(&n) { continue }
            if extra { guess.insert(n); } else if !guess.is_empty() && guess.remove(&n) { self.rects.remove(&n); }
            if let Some((w, h)) = size { let e = self.full.entry(n).or_insert((w, h)); *e = (e.0.max(w), e.1.max(h)) }
            let e = &mut self.rects.entry(n).or_insert(Spot { r: [q.x, q.y, 0.0, 0.0], fixed, stick }).r;
            let (x1, y1) = ((e[0] + e[2]).max(q.x + q.w), (e[1] + e[3]).max(q.y + q.h));
            (e[0], e[1]) = (e[0].min(q.x), e[1].min(q.y));
            (e[2], e[3]) = (x1 - e[0], y1 - e[1]);
        }
    }
    /// Öğenin yerini öğrenir. Tek tek sorulan öğeler için liste kurulmaz, kutu ağacında yalnızca onlara inilir
    fn find(&mut self, n: Id) {
        self.sift(n);
        // Satır grubunun kendi kutusu yoktur (başka türlü dizilmedikçe): satırları kadar yer kaplar
        if matches!(&*self.tag(n), "tbody" | "thead" | "tfoot") && !self.rects.contains_key(&n) {
            let l: Vec<Id> = self.d().elem_kids(n).collect();
            // Önce hepsi bulunur: çok satır sorulunca liste baştan kurulur, o ana dek toplanan silinir
            for k in &l { self.find(*k) }
            for k in l {
                let Some(q) = self.rects.get(&k).map(|s| Spot { r: s.r, ..*s }) else { continue };
                let e = &mut self.rects.entry(n).or_insert(Spot { r: q.r, ..q }).r;
                let (x1, y1) = ((e[0] + e[2]).max(q.r[0] + q.r[2]), (e[1] + e[3]).max(q.r[1] + q.r[3]));
                (e[0], e[1]) = (e[0].min(q.r[0]), e[1].min(q.r[1]));
                (e[2], e[3]) = (x1 - e[0], y1 - e[1]);
            }
        }
    }
    fn sift(&mut self, n: Id) {
        if self.listed || !self.sought.insert(n) { return }
        if self.sought.len() > 24 { return self.list() }
        let key = keyer(self.url.clone(), self.own);
        let (Some(dom), Some((b, _, _, env))) = (&self.dom, &self.tree) else { return };
        let mut only = HashSet::from([n]);
        let mut x = dom.over(n);
        while let Some(p) = x { x = dom.over(p).filter(|_| only.insert(p)) }
        let mut bl = Builder::new(dom, &mut self.sh, *env, self.focus, &self.values, &self.sizes, &key);
        bl.tail = self.tail.filter(|t| self.focus.is_some_and(|f| f.0 == t.0)).map(|t| t.1);
        (bl.all, bl.only) = (Some(vec![]), Some(&only));
        bl.rolls = self.rolls.clone();
        let (list, _, all) = bl.run(b);
        let all = all.unwrap_or_default().into_iter().filter(|p| p.node == n).map(|p| paint::Place { seen: None, ..p }).collect();
        self.settle_places(&list, all);
    }
    /// Öğenin sayfadaki şimdiki yeri; önce `find` ile öğrenilmiş olmalıdır
    fn spot(&self, n: Id) -> Option<[f32; 4]> {
        let s = self.rects.get(&n)?;
        let [x, y, w, h] = s.r;
        Some([x, y + self.slip(s.stick) + if s.fixed { self.y } else { 0.0 }, w, h])
    }
    fn slip(&self, i: Option<usize>) -> f32 {
        i.and_then(|i| self.held.get(i)).map_or(0.0, |(s, span)| s.slip(span.unwrap_or((self.y, self.y + self.vh))))
    }

    fn show(&mut self) {
        if !self.shown { return }
        if (self.stale || self.tree.is_none()) && self.arrange().is_none() { return }
        if self.ready.is_none() { self.list() }
        let Some(Laid { mut list, h, dark: dark_page }) = self.ready.take() else { return };
        self.unsent = false;
        self.alive(std::mem::take(&mut list.lives));
        let Some(dom) = self.dom.as_ref() else { return };
        let mut links = HashMap::new();
        for (_, n, ..) in &list.hits {
            if let (false, "a", Some(h)) = (links.contains_key(n), dom.tag(*n), dom.attr(*n, "href")) {
                links.insert(*n, self.resolve(h).map_or(String::new(), |u| u.to_string()));
            }
            if matches!(dom.tag(*n), "input" | "textarea") && self.editable(*n) { links.insert(*n, FIELD.into()); }
        }
        let mut w = self.vw;
        // Kırpılmış bölümün dışına taşan yazı sayfayı genişletmez
        let mut cut: Vec<f32> = vec![];
        for i in &list.items {
            match i {
                It::Text { x, w: tw, .. } => w = w.max((x + tw.min(4000.0)).min(cut.last().copied().unwrap_or(f32::INFINITY))),
                It::Clip(r, _) => cut.push((r.x + r.w).min(cut.last().copied().unwrap_or(f32::INFINITY))),
                It::Unclip => drop(cut.pop()),
                _ => {}
            }
        }
        let has = |t: &str, f: &dyn Fn(Id) -> bool| { let mut hit = false; dom.walk(0, &mut |d, n| { hit |= d.tag(n) == t && f(n); !hit }); hit };
        let risky = !self.own && self.url.scheme() == "http" && !net::is_local(&self.url) && has("input", &|n| dom.attr(n, "type").is_some_and(|t| t.eq_ignore_ascii_case("password")));
        let back = if dark_page { Rgba(28, 28, 32, 255) } else { Rgba(255, 255, 255, 255) };
        // Kendi sayfamızın arkasını pencere çizer: 0 net, 1 buğulu arka plan
        let bare = list.canvas.filter(|c| self.own && (*c == crate::tema::CLEAR || *c == crate::tema::MISTY)).map(|c| Rgba((c == crate::tema::MISTY) as u8, 0, 0, 0));
        // Yarı saydam zemin (`background:#3333`) pencerenin kendi zeminine karışır
        let back = list.canvas.map_or(back, |c| { let m = |c: u8, b: u8, a: u8| ((c as u32 * a as u32 + b as u32 * (255 - a as u32) + 127) / 255) as u8; Rgba(m(c.0, back.0, c.3), m(c.1, back.1, c.3), m(c.2, back.2, c.3), 255) });
        // Resimlerin ekrandaki yerleri: yakın olanlar açılır
        let spots: Vec<(R, Arc<str>)> = list.items.iter().chain(&list.fixed).filter_map(|i| if let It::Img(r, k, ..) = i { Some((*r, k.clone())) } else { None }).collect();
        let on = |l: &[&str]| self.scripting && l.iter().any(|t| self.types.contains(*t));
        // Saydam kalan iç sayfanın arkasında dıştaki görünür
        let back = if self.perch.is_some() && list.canvas.is_none() && !dark_page { Rgba(255, 255, 255, 0) } else { bare.unwrap_or(back) };
        let live = (self.scripting && !dom.tops.is_empty() || on(&["click", "mousedown", "mouseup", "pointerdown", "pointerup", "touchstart", "touchend"])) as u8 | ((on(&["mouseover", "mouseout", "mouseenter", "mouseleave", "mousemove"]) || self.cascade.as_ref().is_some_and(|c| c.knows(":hover"))) as u8) << 1 | (on(&["keydown", "keyup", "keypress"]) as u8) << 2 | (on(&["scroll"]) as u8) << 3 | (on(&["!wheel"]) as u8) << 4;
        let scene = Scene { list: list.into(), pics: Pics::default(), links: links.into(), h, w: if w > self.vw + 8.0 { w.min(20_000.0) + 8.0 } else { self.vw }, k: self.k, back, focus: self.focus.map(|f| f.0), live, faces: self.sh.held(), risky, raw: self.fire || self.own && self.sliders() };
        if self.scripting && self.phase == 0 { self.first = self.first.max(words_in(&scene.list).0) }
        self.drew = Instant::now();
        self.last = Some((spots, Arc::new(scene)));
        self.pictures();
        self.send();
        self.frames();
        if let Some(y) = self.leap.take() { (self.out)(Ev::Scroll(y + 8.0)) }
        // Görünürlük ve boyut gözcüleri yeni yerleşime baksın
        if self.types.contains("$bak") && !self.jobs.iter().any(|j| matches!(j, Job::Win("$bak"))) { self.jobs.push_back(Job::Win("$bak")) }
    }
    /// Sayfanın şimdiki boyu
    fn tall(&mut self) -> f32 { self.fresh(); self.tree.as_ref().map(|t| t.1).or(self.last.as_ref().map(|l| l.1.h)).unwrap_or(self.vh) }
    /// Betik sayfayı kaydırdı. Sayfa az önce uzadıysa önce yeni boyu pencereye gider
    fn leap_to(&mut self, y: f32) {
        let y = y.min((self.tall() - self.vh).max(0.0));
        if (self.y - y).abs() <= 0.5 { return }
        self.y = y;
        if self.unsent || self.stale { self.leap = Some(y); if self.due.is_none() { self.later(0) } } else { (self.out)(Ev::Scroll(y + 8.0)) }
    }
    /// Sesi, videoyu ve canlı SVG'yi olan sayfa: bunlar pencerenin kendi sürecinde çalışır, kutuda yoktur
    fn rich(&self) -> bool { self.fire && !self.boxed }
    fn most(&self) -> usize { if self.fire { HEAVY / 2 * 5 } else { HEAVY } }
    /// Betik ölçü sorduğunda bekleyen değişiklikleri yerleştirir. Öğeleri tek tek ölçen sayfa doğru sonuç alır;
    /// yerleşimi ağır olan sayfa ise bir işin içinde en çok bu kadar bekletir
    fn fresh(&mut self) { if self.stale { self.catch_up(true) } }
    /// `places`: yalnızca biçimler değil, yerler de gerekli
    fn catch_up(&mut self, places: bool) {
        let more = self.forced < 12 || self.spent < Duration::from_millis(if self.fire { 2500 } else { 400 });
        if !more || !self.shown { return }
        self.forced += 1;
        let t = Instant::now();
        if places { self.arrange() } else { self.sync() };
        self.spent += t.elapsed();
    }
    /// Bütün öğelerin yerleri gerekli
    fn placed(&mut self) {
        self.fresh();
        if !self.listed { self.list() }
    }
    fn rect(&mut self, n: Id) -> Option<[f32; 4]> {
        if !self.has(n) { return None }
        self.fresh();
        self.find(n);
        if let Some(r) = self.spot(n) { return Some(r) }
        // SVG'nin içindeki parçanın sayfadaki yeri
        let (_, Some(root)) = self.whereabouts(n) else { return None };
        self.find(root);
        let (r, l) = (self.spot(root)?, self.lives.get(&root)?);
        let (w, h) = (l.w, l.h);
        let b = self.maker(root, |mut m| { let b = m.bbox(n); let t = m.matrix(n, root, w, h); svg::moved(&b, &t) })?;
        Some([r[0] + b.x, r[1] + b.y, b.w, b.h])
    }
    /// Taşanlar da içinde, öğenin içeriğinin eni ve boyu
    fn span(&mut self, n: Id) -> Option<(f32, f32)> {
        if !self.has(n) { return None }
        self.fresh();
        let (root, _, _, env) = self.tree.as_ref()?;
        let (b, ..) = paint::seek(root, n, 0.0, 0.0)?;
        Some(paint::extent(b, *env))
    }
    /// Yazı kutusundaki metnin iç boşluklarla birlikte boyu; `w` kutunun genişliği
    fn depth(&mut self, n: Id, w: f32) -> Option<f32> {
        if self.tag(n) != "textarea" { return None }
        let s = self.worn(n)?;
        let env = Env { rem: self.rem, vw: self.vw, vh: self.vh, ch: 0.5 };
        let p: [f32; 4] = std::array::from_fn(|i| s.p[i].px(s.size, Some(w), env).unwrap_or(0.0));
        let t = self.current(n);
        let f = self.sh.suit(&s);
        let off = self.attr(n, "wrap").is_some_and(|v| v.eq_ignore_ascii_case("off")) || matches!(s.white, style::White::Pre | style::White::Nowrap);
        let w = if off { f32::MAX } else { (w - p[1] - p[3] - s.border(1) - s.border(3)).max(1.0) };
        let k = self.sh.rows(f, s.size, s.spacing, &t, w).len();
        Some(k as f32 * s.line_height() + p[0] + p[2])
    }
    /// Sayfa noktasındaki en üst öğe
    fn under(&self, x: f32, y: f32) -> Option<Id> {
        let hit = self.order.iter().rev().find_map(|(r, n, fixed, stick)| {
            let y = y - self.slip(*stick) - if *fixed { self.y } else { 0.0 };
            (r.has(x, y) && self.has(*n)).then(|| (*n, x - r.x, y - r.y))
        });
        let (d, (n, x, y)) = (self.dom.as_ref()?, hit?);
        // Canlı SVG'de noktadaki şekil hedeftir
        if let Some(a) = self.lives.get(&n).and_then(|l| self.arts.get(&l.key)) {
            if let Some(i) = a.hits(x, y).into_iter().find(|i| self.has(*i) && !self.written(Some(*i), "pointer-events", &|_, i| i == n).is_some_and(|v| v == "none")) { return Some(i) }
        }
        // Metin düğümü değil, onu taşıyan öğe hedeftir
        d.up(n, |d, x| d.is_elem(x))
    }

    fn send(&mut self) {
        let Some((spots, s)) = self.last.take() else { return };
        // Çizim listesi paylaşılır, yalnızca resim tablosu yenilenir
        let pics = Pics { shots: self.pics.clone(), arts: self.arts.clone(), films: self.reels.clone(), ..Default::default() };
        let s = Arc::new(Scene { list: s.list.clone(), pics, links: s.links.clone(), faces: s.faces.clone(), ..*s });
        if self.fire { (self.flying, self.aloft) = (Some(Instant::now()), self.aloft.saturating_add(1)) }
        (self.out)(Ev::Scene(s.clone()));
        self.drew = Instant::now();
        self.last = Some((spots, s));
    }
    /// Yazıda gerçekten kullanılan yazı tipini indirir. Başka kaynaktan yalnızca o site izin verirse alınır.
    fn want_font(&mut self, l: Vec<String>) {
        self.fetched += 1;
        if self.fetched > 60 { return self.sh.arrived(&l, None) }
        self.busy += 1;
        self.total += 1;
        let (net, from, base, blobs) = (self.ctx.net.clone(), self.addr.clone(), self.url.clone(), self.blobs.clone());
        let w = self.within();
        self.task(async move {
            for u in &l {
                let b = if u.starts_with("data:") { data_url(u) } else if let Some(url) = base.join(u).ok().filter(|u| matches!(u.scheme(), "http" | "https" | "blob")) {
                    let q = Req { url, kind: Kind::Fetch, body: None, from: Some(from.clone()), extra: Some(Box::new(net::Extra { method: "GET".into(), heads: vec![], ..Default::default() })), within: w.clone() };
                    tokio::time::timeout(Duration::from_secs(90), blobs.ask(&net, q)).await.ok().and_then(Result::ok).filter(|r| r.status == 200).map(|r| r.body)
                } else { None };
                let Some(b) = b else { continue };
                // Bozuk dosya okuyucuyu çökertse de yalnızca o yazı tipi atlanır
                if let Some(f) = tokio::task::spawn_blocking(move || crate::text::unwrap(b)).await.ok().flatten() { return What::Font(l, Some(f)) }
            }
            What::Font(l, None)
        });
    }
    /// `document.fonts`: yüzler ve durumları; `ask` verilirse o yüz istenir
    pub fn fonts(&mut self, ask: Option<usize>) -> String {
        if self.stale || self.unread { self.arrange(); }
        if let Some(i) = ask { self.sh.ask(i); for u in self.sh.wants() { self.want_font(u) } }
        self.sh.roll_call()
    }
    fn want(&mut self, k: Arc<str>) {
        if k.is_empty() || &*k == layout::SPRITE || k.starts_with("tuval:") || k.starts_with(LIVE) || k.starts_with(FILM) || k.starts_with(FRAME) || !self.asked.insert(k.clone()) || self.asked.len() > 800 {
            return;
        }
        self.busy += 1;
        self.total += 1;
        let (n, from, db, blobs) = (self.ctx.net.clone(), self.url.clone(), self.ctx.fonts.db.clone(), self.blobs.clone());
        if let Some(url) = k.strip_prefix(layout::SPRITE).and_then(|u| Url::parse(u).ok()) {
            let w = self.within();
            return self.task(async move {
                let r = n.get(Req { url, kind: Kind::Image, body: None, from: Some(from), extra: None, within: w.clone() }).await.ok().filter(|r| r.status == 200 && r.body.len() < 4 << 20);
                What::Sprite(k, r.map(|r| Arc::new(html::parse(&String::from_utf8_lossy(&r.body), false))))
            });
        }
        let w = self.within();
        self.task(async move {
            let b = if let Some(s) = k.strip_prefix("svg:") {
                Some(s.as_bytes().to_vec())
            } else if k.starts_with("data:") {
                data_url(&k)
            } else if let Ok(url) = Url::parse(&k) {
                match blobs.ask(&n, Req { url, kind: Kind::Image, body: None, from: Some(from), extra: None, within: w.clone() }).await {
                    Err(e) if e == net::BLOCKED => return What::Ad(k),
                    r => r.ok().filter(|r| r.status == 200).map(|r| r.body),
                }
            } else {
                None
            };
            let d = match b {
                Some(b) => tokio::task::spawn_blocking(move || paint::natural(&b, &db).map(|n| (Arc::new(b), n))).await.ok().flatten(),
                None => None,
            };
            What::Img(k, d)
        });
    }
    /// Hazır resim. Kutudaysa pikseller hemen pencereye gider; burada yalnızca ilk iki rengi kalır (bkz. `bare`)
    fn pic(&mut self, k: (Arc<str>, u32, u32), p: Vec<[u8; 4]>) {
        let p = if self.boxed {
            let two = p.first().into_iter().chain(p.iter().find(|c| **c != p[0])).copied().collect();
            (self.out)(Ev::Pic(k.clone(), p));
            two
        } else { p };
        let w = if self.boxed { p.len() } else { k.1 as usize };
        self.pics.insert(k, Arc::new(Shot::new(p, w)));
    }
    /// Görünen yerin yakınındaki resimleri ekran boyutunda açar, uzaktakileri bırakır. Çizim alanı değiştiyse true
    fn pictures(&mut self) -> bool {
        let Some((spots, _)) = &self.last else { return false };
        let mut new = false;
        let (lo, hi) = (self.y - 1.5 * self.vh, self.y + 2.5 * self.vh);
        let mut near = HashSet::new();
        let mut areas: Vec<(Arc<str>, u32, u32)> = vec![];
        for (r, k) in spots {
            if r.y + r.h > lo && r.y < hi && r.w > 0.5 && r.h > 0.5 {
                let (w, h) = paint::pixels(&R::new(0.0, 0.0, r.w * self.k, r.h * self.k));
                if w as u64 * h as u64 <= 24_000_000 {
                    if k.starts_with(LIVE) || k.starts_with(FILM) || k.starts_with(FRAME) { continue }
                    if k.starts_with("tuval:") { areas.push((k.clone(), w, h)) }
                    near.insert((k.clone(), w, h));
                }
            }
        }
        if self.pics.keys().map(|k| k.1 as usize * k.2 as usize).sum::<usize>() > 6_000_000 {
            self.pics.retain(|k, _| near.contains(k));
        }
        for k in areas {
            let Some(b) = k.0[6..].parse().ok().and_then(|n: Id| self.boards.get_mut(&n)) else { continue };
            if !std::mem::take(&mut b.dirty) && self.pics.contains_key(&k) { continue }
            if self.pace.poor { b.halve(); b.dirty = false }
            let t = Instant::now() - std::mem::take(&mut b.toil);
            if self.boxed {
                // Kutudan pencereye yalnızca değişen yerler gider
                let known = self.pics.contains_key(&k);
                self.pics.retain(|q, _| q.0 != k.0);
                let Some(from) = b.sized(k.1, k.2) else { continue };
                let px = from.data().as_chunks::<4>().0;
                let sums = k.0[6..].parse().ok().map(|n: Id| self.sums.entry(n).or_default());
                let lines = sums.map(|s| s.changes(px, from.width() as usize)).unwrap_or_default();
                if let Some(lines) = lines.filter(|_| known) {
                    let two: Vec<_> = px.first().into_iter().chain(px.iter().find(|c| **c != px[0])).copied().collect();
                    let w = two.len();
                    if !lines.is_empty() { (self.out)(Ev::Patch { key: k.clone(), lines, from }) }
                    self.pics.insert(k, Arc::new(Shot::new(two, w)));
                } else { let px = px.to_vec(); drop(from); self.pic(k, px) }
                new = true;
                self.pace.work += t.elapsed();
                continue;
            }
            let old = self.pics.get(&k).cloned();
            let p = b.shot(k.1, k.2, old.as_deref(), shot::back(self.spares.remove(&k.0)));
            self.pics.retain(|q, _| q.0 != k.0);
            if let Some(o) = old { self.spares.insert(k.0.clone(), o); }
            if let Some(p) = p { self.pics.insert(k, Arc::new(p)); }
            new = true;
            self.pace.work += t.elapsed();
        }
        self.pace.step();
        for k in near {
            if self.pics.contains_key(&k) || self.decoding.contains(&k) {
                continue;
            }
            let (color, raw) = paint::tint(&k.0);
            let Some(b) = self.bytes.get(raw).cloned() else { continue };
            self.decoding.insert(k.clone());
            let db = self.ctx.fonts.db.clone();
            self.task(async move {
                let (w, h) = (k.1, k.2);
                What::Pic(k, tokio::task::spawn_blocking(move || paint::decode(&b, w, h, &db).map(|mut p| { if let Some(c) = color { c.apply(&mut p) } shot::premul(&mut p); p })).await.ok().flatten())
            });
        }
        new
    }

    // ---- canlı SVG ----

    /// Yerleşimden çıkan <svg> öğeleri. Sayfanın CSS'i değişmiş olabileceğinden hepsine yeniden bakılır.
    fn alive(&mut self, l: Vec<(Id, f32, f32, Arc<Style>)>) {
        if !self.rich() { return }
        let mut old = std::mem::take(&mut self.lives);
        for (n, w, h, s) in l {
            let look = Look::from(&s);
            let e = match old.remove(&n) {
                Some(e) => Live { w, h, look: if *e.look == look { e.look } else { look.into() }, vars: s.vars.clone(), key: e.key },
                None => Live { key: format!("{LIVE}{n}").into(), w, h, look: look.into(), vars: s.vars.clone() },
            };
            self.lives.insert(n, e);
        }
        for e in old.values() { self.arts.remove(&e.key); }
        self.memo.age();
        self.redraw(true);
    }
    /// Değişen (ya da bütün) <svg> öğelerini yeniden kurar; görüntüsü değişen varsa true
    fn redraw(&mut self, all: bool) -> bool {
        let l: Vec<Id> = if all { self.lives.keys().copied().collect() } else { self.stains.iter().copied().filter(|n| self.lives.contains_key(n)).collect() };
        self.stains.clear();
        let mut new = false;
        for n in l {
            let Some((w, h, key)) = self.lives.get(&n).map(|l| (l.w, l.h, l.key.clone())) else { continue };
            let Some(a) = self.maker(n, |m| m.art(n, w, h)) else { continue };
            let same = self.arts.get(&key).is_some_and(|o| { let mut hurt = false; a.diff(o, &mut |_| hurt = true); !hurt && a.ops.len() == o.ops.len() });
            if !same { self.arts.insert(key, Arc::new(a)); new = true }
        }
        new
    }
    /// `root` <svg> öğesi için çizim kurucu
    fn maker<T>(&mut self, root: Id, f: impl FnOnce(Maker) -> T) -> Option<T> {
        let dom = self.dom.take()?;
        let (css, env) = (self.cascade.take(), Env { rem: self.rem, vw: self.vw, vh: self.vh, ch: 0.5 });
        let none;
        let c = match &css { Some(c) => c, None => { none = Cascade::new(Arc::default(), HashMap::new(), env); &none } };
        let mut memo = std::mem::take(&mut self.memo);
        let (look, vars) = self.lives.get(&root).map_or_else(|| (Rc::new(Look::from(&Style::root())), Arc::default()), |l| (l.look.clone(), l.vars.clone()));
        let mut wants = vec![];
        let r = {
            let mut byid = |i: &str| dom.id(i);
            let (stamps, bytes, url, db) = (&mut self.stamps, &self.bytes, &self.url, &self.ctx.fonts.db);
            let mut pic = |h: &str| stamp(h, stamps, bytes, url, db, &mut wants);
            f(Maker::new(&dom, c, vars, &mut self.sh, &mut memo, &mut byid, &mut pic, self.k, look))
        };
        (self.dom, self.cascade, self.memo) = (Some(dom), css, memo);
        for k in wants { self.want(k) }
        Some(r)
    }
    /// Düğüm belgede mi ve hangi (en dıştaki) <svg> öğesinin içinde
    fn whereabouts(&self, n: Id) -> (bool, Option<Id>) {
        let d = self.d();
        let (mut x, mut svg) = (n, None);
        loop {
            if d.tag(x) == "svg" { svg = Some(x) }
            match d.nodes[x].parent { Some(p) => x = p, None => return (x == 0, svg) }
        }
    }
    /// +Fire sayfasında değişiklik: yerleşimi ilgilendirmiyorsa yalnızca ilgili çizim yenilenir. true: gerisi gerekmez
    fn stain(&mut self, n: Id, attr: Option<&str>) -> bool {
        if !self.rich() { return false }
        let (live, root) = self.whereabouts(n);
        if root.is_some() || !live {
            let dom = self.dom.take();
            if let Some(d) = &dom {
                self.memo.forget(d, n, attr);
                // Sınıf ve kimlik, içindekilere uygulanan kuralları da değiştirir
                if matches!(attr, Some("class" | "id" | "style") | None) { d.deep(n, &mut |d, x| { if x != n { self.memo.forget(d, x, Some("class")) } true }) }
            }
            self.dom = dom;
        }
        let Some(root) = root else { return !live };
        if !live { return true }
        self.stains.insert(root);
        if self.frame.is_none() { self.frame = Some(Instant::now() + Duration::from_millis(15)) }
        root != n || matches!(attr, Some(a) if !matches!(a, "width" | "height" | "viewBox" | "viewbox" | "style" | "class" | "id" | "hidden"))
    }
    fn altered(&mut self, n: Id, styles: bool, attr: Option<&str>) {
        if !self.stain(n, attr) { self.touch(styles) }
    }
    /// SVG öğesinin kendi biriminde kapladığı yer (getBBox)
    fn bbox(&mut self, n: Id) -> [f32; 4] {
        if !self.has(n) { return [0.0; 4] }
        let root = self.whereabouts(n).1.unwrap_or(n);
        self.maker(root, |mut m| m.bbox(n)).map_or([0.0; 4], |b| [b.x, b.y, b.w, b.h])
    }
    fn length(&mut self, n: Id) -> f32 {
        if !self.has(n) { return 0.0 }
        let root = self.whereabouts(n).1.unwrap_or(n);
        self.maker(root, |mut m| m.length(n)).unwrap_or(0.0)
    }
    /// Öğenin biriminden <svg> alanına ya da ekrana dönüşüm
    fn ctm(&mut self, n: Id, screen: bool) -> [f32; 6] {
        let none = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        if !self.has(n) { return none }
        let Some(root) = self.whereabouts(n).1 else { return none };
        let at = if screen { self.rect(root).unwrap_or_default() } else { [0.0; 4] };
        let (w, h) = self.lives.get(&root).map_or_else(|| svg::natural(self.d(), root), |l| (l.w, l.h));
        let (x, y) = if screen { (at[0], at[1] - self.y) } else { (0.0, 0.0) };
        self.maker(root, |mut m| m.matrix(n, root, w, h)).map_or(none, |t| [t.sx, t.ky, t.kx, t.sy, t.tx + x, t.ty + y])
    }
    /// Betiğin karesi bitti: değişenler beklemeden ekrana gider
    fn flush(&mut self) {
        let now = Instant::now();
        if self.due.is_some() { self.due = Some(now) }
        if self.frame.is_some() { self.frame = Some(now) }
    }
    /// Öğenin kendisine ya da en yakın atasına yazılmış CSS değeri
    fn written(&self, n: Option<Id>, key: &str, stop: &dyn Fn(&Dom, Id) -> bool) -> Option<String> {
        let (mut x, d) = (n, self.dom.as_ref()?);
        while let Some(i) = x {
            if d.is_elem(i) {
                let own = d.attr(i, "style").filter(|s| s.contains(key)).map(css::declarations).unwrap_or_default().into_iter().rev().find(|v| &*v.0 == key).map(|v| v.1);
                let v = own.or_else(|| self.cascade.as_ref()?.raw(d, i).into_iter().rev().find(|v| &*v.0 == key).map(|v| v.1));
                if let Some(v) = v.filter(|v| !matches!(&**v, "inherit" | "auto" | "unset")) { return Some(v.to_string()) }
                if stop(d, i) { return None }
            }
            x = d.over(i);
        }
        None
    }
    /// Farenin altındaki öğenin imleci
    fn pointer(&mut self, n: Option<Id>) {
        let link = std::cell::Cell::new(false);
        let v = self.written(n, "cursor", &|d, i| { let a = d.tag(i) == "a" && d.attr(i, "href").is_some(); link.set(a); a });
        let mut c = if link.get() { "pointer" } else { "" };
        if let Some(v) = v {
            let v = v.rsplit(',').next().unwrap_or("").trim().to_string();
            c = CURSORS.into_iter().find(|k| *k == v || v.strip_prefix("-webkit-") == Some(k)).unwrap_or("default");
        }
        if c != self.cursor { self.cursor = c; (self.out)(Ev::Cursor(c)) }
    }
    /// Parmağın burada sürüklenmesi sayfanın mı (`touch-action: none`)
    fn grips(&self, n: Option<Id>) -> bool {
        self.written(n, "touch-action", &|_, _| false).is_some_and(|v| v == "none")
    }

    // ---- etkileşim ----

    fn resolve(&self, h: &str) -> Option<Url> {
        let h = h.trim();
        if self.own {
            return Url::parse(h).ok();
        }
        self.url.join(h).ok().filter(|u| matches!(u.scheme(), "http" | "https"))
    }
    fn attr(&self, n: Id, a: &str) -> Option<String> {
        self.dom.as_ref()?.attr(n, a).map(String::from)
    }
    fn tag(&self, n: Id) -> String {
        self.dom.as_ref().map(|d| d.tag(n).to_string()).unwrap_or_default()
    }
    fn kind(&self, n: Id) -> String {
        self.attr(n, "type").unwrap_or_default().to_ascii_lowercase()
    }
    fn editable(&self, n: Id) -> bool {
        match self.tag(n).as_str() {
            "textarea" => true,
            "input" => !matches!(self.kind(n).as_str(), "submit" | "button" | "reset" | "checkbox" | "radio" | "file" | "image" | "hidden" | "range") && !picks(&self.kind(n)),
            _ => false,
        }
    }
    /// Tarih, saat ve renk kutusunun seçme penceresini açar (`takvim.rs`)
    pub fn picker(&mut self, n: Id) {
        if self.tag(n) == "select" { return self.click(n, 0.0, false) }
        if self.tag(n) != "input" || !picks(&self.kind(n)) || self.attr(n, "disabled").is_some() || self.attr(n, "readonly").is_some() { return }
        let g = |a: &str| self.attr(n, a).unwrap_or_default().replace('|', "");
        let ask = format!("\u{1}{}|{}|{}|{}", self.kind(n), self.value(n).replace('|', ""), g("min"), g("max"));
        if let Some(at) = self.last.as_ref().and_then(|l| l.1.list.hits.iter().find(|h| h.1 == n)).map(|h| h.0) { (self.out)(Ev::Menu { node: n, at, opts: vec![(ask, String::new())] }) }
    }
    /// Alanın değerini değiştirir; seçiciler (`:checked`) de görür
    fn store(&mut self, n: Id, v: String) {
        if let Some(d) = &mut self.dom { d.fill(n, Some(v.clone())) }
        self.values.insert(n, v);
    }
    /// Seçim kutusunda seçenek seçer; değişen seçenekler `:checked` kurallarına da bildirilir
    fn pick(&mut self, s: Id, o: Option<Id>, how: Pick) {
        let Some(d) = &self.dom else { return };
        let (l, now) = (d.options(s), d.picked(s));
        let bit = |b: bool| if b { "1" } else { "0" }.to_string();
        // Daha listeye konmamış seçenek
        if d.tag(s) == "option" { return self.store(s, bit(how == Pick::On)) }
        let one = d.attr(s, "multiple").is_none();
        match how {
            Pick::Clear => { for x in l { self.unstore(x) } self.unstore(s); }
            Pick::On | Pick::Off if !one => if let Some(o) = o { self.store(o, bit(how == Pick::On)) },
            Pick::Off if now.first() != o.as_ref() => {}
            _ => {
                let o = o.filter(|_| how != Pick::Off);
                let mark = l.len().to_string();
                for x in l { let on = Some(x) == o; if on || now.contains(&x) || self.values.contains_key(&x) || self.attr(x, "selected").is_some() { self.store(x, bit(on)) } }
                if o.is_none() && how != Pick::Off { self.store(s, mark) } else { self.unstore(s) }
            }
        }
        // Kutunun yazısı seçenekten gelir
        self.values.news.insert(s);
        self.soon(0);
    }
    fn unstore(&mut self, n: Id) {
        if let Some(d) = &mut self.dom { d.fill(n, None) }
        self.values.remove(&n);
    }
    /// Farenin altındaki öğe (`:hover`). Biçimi değişen bir şey yoksa sayfa yeniden çizilmez
    fn heat(&mut self, n: Option<Id>) { self.aura(n, ":hover") }
    /// Odaktaki öğe (`:focus`); yazı kutusu olması gerekmez
    fn attend(&mut self, n: Option<Id>) { self.aura(n, ":focus") }
    fn aura(&mut self, n: Option<Id>, what: &str) {
        let Some(d) = &mut self.dom else { return };
        let now = d.line(n);
        let hot = what == ":hover";
        let was = if hot { &d.hot } else { &d.near };
        if *was == now { return }
        let moved: Vec<Id> = was.iter().filter(|i| !now.contains(i)).chain(now.iter().filter(|i| !was.contains(i))).copied().collect();
        let ends = [was.first().copied(), now.first().copied()];
        if hot { d.hot = now } else { d.near = now }
        let name = if hot { what } else { ":near" };
        let Some(c) = self.cascade.as_ref().filter(|c| c.knows(name) || c.knows(what)) else { return };
        if c.knows(name) { for i in moved { d.mood(i, name) } }
        if !hot { for i in ends.into_iter().flatten() { d.mood(i, what) } }
        self.unread = true;
        if self.stale || self.tree.is_none() { return self.soon(0) }
        if self.sync().is_none() { return }
        if self.dom.as_ref().zip(self.cascade.as_ref()).is_some_and(|(d, c)| self.tree.is_some() && self.looks.moot(c, d)) { return }
        self.stale = true;
        self.later(0);
    }
    /// Adresin `#` bölümü (`:target`)
    fn aimed(&mut self) {
        let f = net::unpercent(self.addr.fragment().unwrap_or(""));
        let Some(d) = self.dom.as_mut() else { return };
        let to = if f.is_empty() { None } else { d.by_id(&f) };
        if d.aim == to { return }
        let old = std::mem::replace(&mut d.aim, to);
        for i in [old, to].into_iter().flatten() { d.mood(i, ":target") }
        self.soon(0);
    }
    fn has(&self, n: Id) -> bool {
        self.dom.as_ref().is_some_and(|d| n < d.nodes.len())
    }
    fn checked(&self, n: Id) -> bool {
        self.values.get(&n).map_or(self.attr(n, "checked").is_some(), |v| v == "1")
    }
    /// Kutu ya da seçenek düğmesini değiştirir; eski değerleri döndürür
    fn toggle(&mut self, n: Id) -> Option<Vec<(Id, String)>> {
        if self.tag(n) != "input" || self.attr(n, "disabled").is_some() { return None }
        let bit = |b: bool| if b { "1" } else { "0" }.to_string();
        let mut old = vec![(n, bit(self.checked(n)))];
        match self.kind(n).as_str() {
            "checkbox" => { let on = self.checked(n); self.store(n, bit(!on)); }
            "radio" => {
                let (name, form) = (self.attr(n, "name"), self.form(n));
                let mut same = vec![];
                self.dom.as_ref()?.walk(0, &mut |d, x| { if x != n && d.tag(x) == "input" && d.attr(x, "type").is_some_and(|t| t.eq_ignore_ascii_case("radio")) && d.attr(x, "name") == name.as_deref() && name.is_some() { same.push(x) } true });
                for x in same {
                    if self.form(x) == form {
                        old.push((x, bit(self.checked(x))));
                        self.store(x, "0".into());
                    }
                }
                self.store(n, "1".into());
            }
            _ => return None,
        }
        self.soon(0);
        Some(old)
    }
    /// Seçim kutusu dahil, öğenin şimdiki değeri
    fn current(&self, n: Id) -> String {
        let Some(d) = self.dom.as_ref() else { return String::new() };
        match d.tag(n) {
            "select" => {
                d.picked(n).first().map(|x| option_value(d, *x)).unwrap_or_default()
            }
            "input" if matches!(self.kind(n).as_str(), "checkbox" | "radio") => d.attr(n, "value").unwrap_or("on").into(),
            _ => self.value(n),
        }
    }
    fn changed(&mut self, n: Id) {
        if self.scripting {
            self.jobs.push_back(Job::Input(n, "input"));
            self.jobs.push_back(Job::Input(n, "change"));
        }
    }
    fn article(&self) {
        let Some(d) = self.dom.as_ref().filter(|_| !self.own) else { return };
        let (title, mut l) = d.article();
        // Resimlerin adresi sayfaya göre yazılmıştır
        l.retain_mut(|b| b.0 != crate::dom::PICTURE || self.addr.join(&b.1).is_ok_and(|u| { b.1 = u.into(); b.1.starts_with("http") }));
        (self.out)(Ev::Article(title, l));
    }
    fn fill(&mut self, l: &crate::vault::Login) {
        // Sayfa bu arada değişmiş olabilir
        if self.own || crate::vault::host(self.addr.as_str()).as_ref() != Some(&l.host) || l.https && self.addr.scheme() != "https" { return }
        let mut all = vec![];
        self.d().walk(0, &mut |d, n| { if d.tag(n) == "input" && d.attr(n, "disabled").is_none() && d.attr(n, "readonly").is_none() { all.push(n) } true });
        let pass = all.iter().copied().find(|n| self.kind(*n) == "password" && self.attr(*n, "autocomplete").as_deref() != Some("new-password"));
        let texts: Vec<Id> = all.iter().copied().take_while(|n| Some(*n) != pass).filter(|n| matches!(self.kind(*n).as_str(), "" | "text" | "email" | "tel") && pass.is_none_or(|p| self.form(*n) == self.form(p))).collect();
        let named = |n: &&Id| { let t = ["autocomplete", "name", "id", "placeholder"].map(|a| self.attr(**n, a).unwrap_or_default().to_lowercase()).join(" "); ["user", "mail", "login", "kullan", "posta", "telefon", "phone"].iter().any(|w| t.contains(w)) };
        let user = texts.iter().find(named).or(texts.last().filter(|_| pass.is_some())).copied();
        for (n, v) in [(user, &l.user), (pass, &l.pass)] {
            if let Some(n) = n { self.store(n, v.clone()); self.changed(n) }
        }
        self.soon(0);
    }
    /// Yazma işlemi değeri değiştirdiyse sayfaya bildirir
    fn edited(&mut self, f: impl FnOnce(&mut Self)) {
        let a = self.focus.map(|f| (f.0, self.value(f.0)));
        f(self);
        let b = self.focus.map(|f| (f.0, self.value(f.0)));
        if let (Some(a), Some(b)) = (&a, &b) {
            if a.0 == b.0 && a.1 != b.1 { self.typed = true; self.jobs.push_back(Job::Input(b.0, "input")); return }
        }
        self.moved(a.map(|a| a.0));
    }
    /// Odak değişti: eski öğeye change/blur, yenisine focus
    fn moved(&mut self, old: Option<Id>) {
        let new = self.focus.map(|f| f.0);
        if !self.scripting || old == new { return }
        if let Some(o) = old.filter(|_| std::mem::take(&mut self.typed)) { self.jobs.push_back(Job::Input(o, "change")) }
        self.jobs.push_back(Job::Focus(new));
    }
    fn leave(&mut self) {
        if !self.scripting { self.flip(None); self.attend(None) }
        if let Some(o) = self.focus.take() { self.soon(0); self.moved(Some(o.0)) }
    }
    /// Dosya kutusunun içindekiler; boş liste kutuyu boşaltır
    pub fn put_files(&mut self, n: Id, l: Vec<Doc>) {
        *self.marks.entry(n).or_default() += 1;
        let t = match l.as_slice() { [] => String::new(), [d] => d.name.clone(), l => format!("{} dosya", l.len()) };
        if l.is_empty() { self.unstore(n); self.docs.remove(&n); } else { self.store(n, t); self.docs.insert(n, l); }
        self.soon(0);
    }
    fn value(&self, n: Id) -> String {
        // Dosyanın bilgisayardaki yeri sayfaya söylenmez; bütün tarayıcılar bu uydurma klasörü yazar
        if self.tag(n) == "input" && self.kind(n) == "file" { return self.docs.get(&n).and_then(|l| l.first()).map_or_else(String::new, |d| format!("C:\\fakepath\\{}", d.name)) }
        self.values.get(&n).cloned().or_else(|| if self.tag(n) == "textarea" { self.dom.as_ref().map(|d| d.text(n)) } else { self.attr(n, "value").or_else(|| match self.kind(n).as_str() { "range" => { let (_, lo, hi, _) = paint::slide(self.d(), n, None); Some(((lo + hi) / 2.0).to_string()) } "color" => Some("#000000".into()), _ => None }) }).unwrap_or_default()
    }
    fn follow(&mut self, h: &str, new: bool) {
        if let Some(f) = h.trim().strip_prefix('#').filter(|_| !new) {
            let id = net::unpercent(f);
            let y = self.last.as_ref().and_then(|l| l.1.list.anchors.get(&id).copied()).or((id.is_empty() || id == "top").then_some(0.0));
            if let Some(y) = y {
                (self.out)(Ev::Scroll(y));
            }
            let mut u = self.addr.clone();
            u.set_fragment((!f.is_empty()).then_some(f));
            if u != self.addr { self.shift_to(u, false) }
            return;
        }
        let Some(mut u) = self.resolve(h) else {
            let k = h.split(':').next().unwrap_or("").to_ascii_lowercase();
            if k == "javascript" {
                let code = net::unpercent(h.trim().get(11..).unwrap_or(""));
                if self.scripting { if self.csp.inline("") { self.jobs.push_back(Job::Code(code)) } } else { self.needs("Bu düğme JavaScript istiyor") }
                return;
            }
            (self.out)(Ev::Say(match k.as_str() { "mailto" => format!("E-posta: {}", h.get(7..).unwrap_or("")), _ => "Bu bağlantı türü güvenlik için açılmıyor.".into() }));
            return;
        };
        if u.scheme() == "kizil" {
            (self.out)(Ev::Own(u, new));
            return;
        }
        // Arama sayfasının ara yönlendirmesini atla
        if u.host_str().is_some_and(|h| h.ends_with("duckduckgo.com")) && u.path() == "/l/" {
            if let Some(t) = u.query_pairs().find(|q| q.0 == "uddg").and_then(|q| Url::parse(&q.1).ok()).filter(|t| t.scheme().starts_with("http")) {
                u = t;
            }
        }
        net::clean(&mut u);
        let mut a = u.clone();
        let mut b = self.addr.clone();
        (a.set_fragment(None), b.set_fragment(None));
        if let (true, Some(f), false) = (a == b, u.fragment(), new) {
            let f = format!("#{f}");
            return self.follow(&f, false);
        }
        let from = (!self.own).then(|| self.url.clone());
        self.go(Req::new(u, Kind::Page, from), new);
    }

    fn click(&mut self, n: Id, x: f32, new: bool) {
        if self.dom.as_ref().is_none_or(|d| n >= d.nodes.len()) {
            return;
        }
        let old = self.focus.take();
        if old.is_some() {
            self.soon(0);
        }
        self.press(n, x, new);
        // Betikli sayfada odağı dom.js yönetir
        if !self.scripting {
            let f = self.dom.as_ref().and_then(|d| d.up(n, |d, i| matches!(d.tag(i), "button" | "input" | "select" | "textarea" | "summary") || d.tag(i) == "a" && d.attr(i, "href").is_some() || d.attr(i, "tabindex").is_some()));
            self.attend(self.focus.map(|f| f.0).or(f));
        }
        self.moved(old.map(|o| o.0));
    }
    fn press(&mut self, n: Id, x: f32, new: bool) {
        let off = self.attr(n, "disabled").is_some();
        match self.tag(n).as_str() {
            _ if off => {}
            "a" => {
                let h = self.attr(n, "href").unwrap_or_default();
                let new = new || self.attr(n, "target").is_some_and(|t| t == "_blank");
                if self.fire && (h.starts_with("blob:") || h.starts_with("data:") && self.attr(n, "download").is_some()) { return self.jobs.push_back(Job::Keep(n)) }
                self.aim = self.attr(n, "target");
                self.follow(&h, new);
                self.aim = None;
            }
            "video" => self.needs("Video"),
            "option" => {
                let Some((s, d)) = self.dom.as_ref().and_then(|d| Some((d.up(n, |d, x| d.tag(x) == "select")?, d))).filter(|x| x.1.attr(x.0, "disabled").is_none()) else { return };
                let (many, on) = (d.attr(s, "multiple").is_some(), d.picked(s));
                self.pick(s, Some(n), if many && new { if on.contains(&n) { Pick::Off } else { Pick::On } } else { Pick::Only });
                if self.d().picked(s) != on { self.changed(s) }
            }
            "label" => {
                let t = {
                    let Some(d) = self.dom.as_ref() else { return };
                    match d.attr(n, "for") {
                        Some(f) => d.by_id(f),
                        None => { let mut hit = None; d.walk(n, &mut |d, k| { if hit.is_none() && matches!(d.tag(k), "input" | "select" | "textarea") { hit = Some(k) } true }); hit }
                    }
                };
                if let Some(t) = t.filter(|t| self.tag(*t) != "label") {
                    if self.scripting { self.jobs.push_back(Job::Click { at: Some(t), hit: Some(t), x: 0.0, y: 0.0, new: false }) } else { self.click(t, 0.0, false) }
                }
            }
            // Betikli sayfada dom.js açıp kapatır: `toggle` olayı da gerekir
            "summary" => if !self.scripting {
                if let Some(d) = self.dom.as_mut() {
                    if let Some(p) = d.nodes[n].parent {
                        let open = d.attr(p, "open").is_some();
                        d.set_attr(p, "open", if open { None } else { Some("") });
                        self.soon(0);
                    }
                }
            }
            "select" => {
                let Some(d) = self.dom.as_ref() else { return };
                let mut o = vec![];
                d.walk(n, &mut |d, k| {
                    // Boş anahtar: seçilemeyen satır (grup adı ya da kapalı seçenek)
                    let shut = |d: &Dom, k| d.attr(k, "disabled").is_some();
                    if o.len() < 500 { match d.tag(k) {
                        "option" => { let inner = d.nodes[k].parent.is_some_and(|p| d.tag(p) == "optgroup"); o.push((if shut(d, k) || inner && d.nodes[k].parent.is_some_and(|p| shut(d, p)) { String::new() } else { k.to_string() }, format!("{}{}", if inner { "    " } else { "" }, d.caption(k)))) }
                        "optgroup" => o.push((String::new(), d.attr(k, "label").unwrap_or("").trim().into())),
                        "hr" => o.push((String::new(), "────────".into())),
                        _ => {}
                    } }
                    true
                });
                if let Some(at) = self.last.as_ref().and_then(|l| l.1.list.hits.iter().find(|h| h.1 == n)).map(|h| h.0) {
                    (self.out)(Ev::Menu { node: n, at, opts: o });
                }
            }
            "input" | "button" | "textarea" => {
                let k = self.kind(n);
                match k.as_str() {
                    "checkbox" | "radio" => drop(self.toggle(n)),
                    "file" => if self.touched() || !self.scripting { (self.out)(Ev::Pick { node: n, accept: self.attr(n, "accept").unwrap_or_default(), multi: self.attr(n, "multiple").is_some() }) },
                    "reset" => { let f = self.form(n); let l: Vec<Id> = self.values.keys().copied().filter(|v| self.form(*v) == f).collect(); for v in l { self.unstore(v); if self.docs.contains_key(&v) { self.put_files(v, vec![]) } } self.soon(0) }
                    k if picks(k) => { self.focus = Some((n, 0)); self.picker(n); self.soon(0) }
                    _ if self.editable(n) && self.swept.is_some_and(|f| f.0 == n) => { self.focus = self.swept.take(); self.soon(0) }
                    _ if self.editable(n) => {
                        self.tail = None;
                        // Tıklanan harfin yanına imleç koy
                        self.focus = Some((n, if x == 0.0 || self.tag(n) == "textarea" { self.value(n).chars().count() } else { self.letter(n, Some(x), None) }));
                        self.soon(0);
                    }
                    _ if self.attr(n, "popovertarget").is_some() && self.form(n).is_none() => if !self.scripting { self.flip(Some(n)) },
                    "button" => if !self.scripting { self.needs("Bu düğme JavaScript istiyor") },
                    _ => if self.form(n).is_some() { self.submit(Some(n), n) } else if !self.scripting { self.needs("Bu düğme JavaScript istiyor") },
                }
            }
            _ => {}
        }
    }

    fn form(&self, n: Id) -> Option<Id> {
        let d = self.dom.as_ref()?;
        d.owner(n)
    }
    fn submit(&mut self, by: Option<Id>, at: Id) {
        let Some(form) = self.form(at) else { return };
        if self.scripting {
            if let Some(f) = self.focus.filter(|_| std::mem::take(&mut self.typed)) { self.jobs.push_back(Job::Input(f.0, "change")) }
            return self.jobs.push_back(Job::Submit(form, by));
        }
        let free = self.attr(form, "novalidate").is_some() || by.is_some_and(|b| self.attr(b, "formnovalidate").is_some());
        let mut bad = None;
        if let Some(d) = self.dom.as_ref().filter(|_| !free) { d.walk(form, &mut |d, x| { if bad.is_none() && matches!(d.tag(x), "input" | "select" | "textarea") && d.sound(x) == Some(false) { bad = Some(x) } bad.is_none() }) }
        if let Some(n) = bad {
            if self.editable(n) { self.focus = Some((n, self.value(n).chars().count())); self.soon(0) }
            return (self.out)(Ev::Say(if self.value(n).is_empty() || !self.editable(n) { "Lütfen gerekli alanları doldurun." } else { "Lütfen geçerli bir değer yazın." }.into()));
        }
        self.send_form(by, form);
    }
    fn send_form(&mut self, by: Option<Id>, form: Id) {
        let Some(d) = self.dom.as_ref() else { return };
        let mut q: Vec<(String, String)> = vec![];
        let mut sent: Vec<(usize, &[Doc])> = vec![];
        let mut list = vec![];
        d.walk(0, &mut |d, n| { if matches!(d.tag(n), "input" | "select" | "textarea" | "button") { list.push(n) } true });
        for n in list {
            if self.form(n) != Some(form) || d.attr(n, "disabled").is_some() {
                continue;
            }
            let Some(name) = d.attr(n, "name").filter(|n| !n.is_empty()) else { continue };
            let k = self.kind(n);
            match (d.tag(n), k.as_str()) {
                ("button", _) | ("input", "submit" | "image" | "button" | "reset") => if by == Some(n) { q.push((name.into(), self.value(n))); },
                ("input", "file") => { sent.push((q.len(), self.docs.get(&n).map_or(&[], Vec::as_slice))); q.push((name.into(), self.docs.get(&n).and_then(|l| l.first()).map_or_else(String::new, |d| d.name.clone()))) }
                ("input", "checkbox" | "radio") => {
                    if self.values.get(&n).map_or(d.attr(n, "checked").is_some(), |v| v == "1") {
                        q.push((name.into(), d.attr(n, "value").unwrap_or("on").into()));
                    }
                }
                ("select", _) => for o in d.picked(n) { if d.attr(o, "disabled").is_none() { q.push((name.into(), option_value(d, o))) } },
                _ => { q.push((name.into(), self.value(n))); }
            }
        }
        let multi = by.and_then(|b| d.attr(b, "formenctype")).or_else(|| d.attr(form, "enctype")).is_some_and(|m| m.eq_ignore_ascii_case("multipart/form-data"));
        let parts = multi.then(|| multipart(&q, &sent));
        let q = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(&q).finish();
        let act = by.and_then(|b| d.attr(b, "formaction")).or_else(|| d.attr(form, "action")).unwrap_or("").to_string();
        let post = by.and_then(|b| d.attr(b, "formmethod")).or_else(|| d.attr(form, "method")).is_some_and(|m| m.eq_ignore_ascii_case("post"));
        let Some(mut u) = (if act.is_empty() { Some(self.url.clone()) } else { self.resolve(&act) }) else {
            (self.out)(Ev::Say("Form bu adrese gönderilemez.".into()));
            return;
        };
        u.set_fragment(None);
        if !post {
            u.set_query(Some(&q));
        }
        if u.scheme() == "kizil" {
            (self.out)(Ev::Own(u, false));
            return;
        }
        // Güvenli sayfadaki form şifresiz adrese gönderilmez
        if self.url.scheme() == "https" && u.scheme() == "http" && u.set_scheme("https").is_err() {
            return;
        }
        self.aim = by.and_then(|b| self.attr(b, "formtarget")).or_else(|| self.attr(form, "target"));
        let (body, extra) = match parts.filter(|_| post) { Some((b, t)) => (Some(b), Some(Box::new(net::Extra { method: "POST".into(), ctype: t, ..Default::default() }))), None => (post.then(|| q.into_bytes()), None) };
        let r = Req { body, extra, ..Req::new(u, Kind::Page, (!self.own).then(|| self.url.clone())) };
        self.go(r, self.aim.as_deref() == Some("_blank"));
    }

    /// Odaktaki yazı kutusu ve seçili bölümü (başı, sonu); seçim yoksa ikisi de imlecin yeridir
    pub fn picked_text(&self) -> Option<(Id, usize, usize)> {
        let (n, p) = self.focus?;
        let len = self.value(n).chars().count();
        let (p, a) = (p.min(len), self.tail.filter(|t| t.0 == n).map_or(p, |t| t.1).min(len));
        Some((n, a.min(p), a.max(p)))
    }
    /// Betik seçimi değiştirdi: baş ve son, UTF-16 sırasıyla. Odakta olmayan kutunun seçimi tutulmaz
    pub fn choose(&mut self, n: Id, a: usize, b: usize) {
        if self.focus.is_none_or(|f| f.0 != n) { return }
        let v = self.value(n);
        let at = |i: usize| { let mut u = 0; v.chars().take_while(|c| { u += c.len_utf16(); u <= i }).count() };
        let (a, b) = (at(a.min(b)), at(b));
        (self.focus, self.tail) = (Some((n, b)), (a != b).then_some((n, a)));
        self.soon(0);
    }
    /// Seçimin betiğe söylenen hâli (UTF-16 sırası)
    pub fn choice(&self, n: Id) -> Option<(usize, usize)> {
        let (_, a, b) = self.picked_text().filter(|c| c.0 == n)?;
        let v = self.value(n);
        let at = |i: usize| v.chars().take(i).map(char::len_utf16).sum();
        Some((at(a), at(b)))
    }
    /// Kutudaki metni ve imleci değiştirir. `f` metni değiştirirse eski hâli geri alınabilir; `true` döndürürse seçim sürer
    fn edit(&mut self, f: impl FnOnce(&mut Vec<char>, &mut usize) -> bool) {
        let Some((n, p)) = self.focus else { return };
        let old = self.value(n);
        let mut v: Vec<char> = old.chars().collect();
        let mut p = p.min(v.len());
        let at = p;
        let keep = f(&mut v, &mut p);
        let new: String = v.iter().collect();
        if new != old {
            if self.attr(n, "readonly").is_some() { return }
            if self.streak != Some((n, at)) {
                if self.undo.len() > 200 { self.undo.remove(0); }
                self.undo.push((n, old, at));
            }
            self.redo.clear();
            self.store(n, new);
        }
        self.streak = None;
        self.focus = Some((n, p.min(v.len())));
        if !keep { self.tail = None }
        self.soon(0);
    }
    fn type_in(&mut self, t: &str) {
        let Some((n, a, b)) = self.picked_text() else { return };
        let multi = self.tag(n) == "textarea";
        let mut t: Vec<char> = t.chars().filter(|c| !c.is_control() || multi && *c == '\n').collect();
        let max = self.attr(n, "maxlength").and_then(|m| m.parse().ok()).unwrap_or(100_000usize);
        t.truncate(max.saturating_sub(self.value(n).chars().count() - (b - a)));
        if t.is_empty() { return }
        // Sözcüğün ortasındaki tek harf bir önceki adıma katılır
        let word = a == b && matches!(t[..], [c] if c.is_alphanumeric());
        self.edit(|v, p| { *p = a + t.len(); v.splice(a..b, t); false });
        if word { self.streak = self.focus }
    }
    /// Yazı kutusundaki son değişikliği geri alır ya da yineler
    fn turn_back(&mut self, redo: bool) {
        let Some((n, p)) = self.focus.filter(|f| self.attr(f.0, "readonly").is_none()) else { return };
        let l = if redo { &mut self.redo } else { &mut self.undo };
        let Some((_, t, at)) = l.iter().rposition(|x| x.0 == n).map(|i| l.remove(i)) else { return };
        let now = (n, self.value(n), p);
        if redo { self.undo.push(now) } else { self.redo.push(now) }
        self.store(n, t);
        (self.focus, self.tail, self.streak) = (Some((n, at)), None, None);
        self.soon(0);
    }
    /// Yazı kutusunda Ctrl ile basılan harf; `false` ise iş sayfanın değildir
    pub fn chord(&mut self, name: &str, mods: u8) -> bool {
        let Some((n, a, b)) = self.picked_text().filter(|c| mods & 9 != 0 && mods & 4 == 0 && self.editable(c.0)) else { return false };
        match (name.to_lowercase().as_str(), mods & 2 != 0) {
            ("a", false) => { let len = self.value(n).chars().count(); (self.focus, self.tail) = (Some((n, len)), Some((n, 0))); self.soon(0) }
            (k @ ("c" | "x"), false) => if a < b && self.kind(n) != "password" {
                (self.out)(Ev::Copy(self.value(n).chars().skip(a).take(b - a).collect()));
                if k == "x" { self.edit(|v, p| { v.drain(a..b); *p = a; false }) }
            },
            ("z", s) => self.turn_back(s),
            ("y", false) => self.turn_back(true),
            _ => return false,
        }
        true
    }
    /// Kutudaki metnin (x, y) noktasındaki harfi. Yer, kutunun sol üstüne göredir; `x` yoksa satır sonu, `y` yoksa ilk satır
    fn letter_at(&mut self, n: Id, h: R, x: f32, y: Option<f32>) -> usize {
        let v: Vec<char> = self.value(n).chars().collect();
        if v.is_empty() { return 0 }
        let Some(s) = self.last.as_ref().map(|l| l.1.clone()) else { return v.len() };
        // Kutunun satırları çizim listesinde art arda durur; düğümü yazılmayan metinlerdir
        let rows: Vec<_> = s.list.items.iter().filter_map(|i| match i { It::Text { x, base, text, face, size, spacing, node: 0, .. } if *base >= h.y - 2.0 && *base <= h.y + h.h.max(*size * 1.5) + 2.0 && *x <= h.x + h.w => Some((*x, *base, text.clone(), *face, *size, *spacing)), _ => None }).filter(|r| self.tag(n) == "textarea" || r.0 + self.sh.width(r.3, r.4, r.5, &r.2) >= h.x).collect();
        let (mut from, mut best) = (0, v.len());
        for (i, r) in rows.iter().enumerate() {
            let len = r.2.chars().count();
            // Satırın altındaki nokta sonraki satırındır
            if y.is_none_or(|y| y <= r.1 + r.4 * 0.35) || i + 1 == rows.len() {
                let (mut cx, mut k, mut last) = (r.0, 0, None);
                for c in r.2.chars() {
                    let g = self.sh.glyph(r.3, c);
                    let a = (g.adv + self.sh.near(last.replace(g), g)) * r.4 + r.5;
                    if cx + a / 2.0 > x { break }
                    cx += a;
                    k += 1;
                }
                best = from + k;
                break;
            }
            from += len;
            if v.get(from) == Some(&'\n') { from += 1 }
        }
        best.min(v.len())
    }
    fn letter(&mut self, n: Id, x: Option<f32>, y: Option<f32>) -> usize {
        self.placed();
        let end = self.value(n).chars().count();
        // Sayfadaki nokta, kutunun çizim listesindeki yerine taşınır: sabit ve kayan alanlarda ikisi ayrıdır
        let Some((r, _, fixed, stick)) = self.order.iter().rev().find(|o| o.1 == n).cloned() else { return end };
        let y = y.map(|y| y - self.slip(stick) - if fixed { self.y } else { 0.0 });
        x.map_or(end, |x| self.letter_at(n, r, x, y))
    }
    /// Farenin yazı kutusundaki işi: imleci koyar, seçer
    fn sweep(&mut self, x: f32, y: f32, k: Sweep) {
        self.placed();
        let old = self.focus;
        let n = if k == Sweep::Drag { old.map(|f| f.0) } else { self.under(x, y).filter(|n| self.editable(*n) && self.attr(*n, "disabled").is_none()) };
        self.swept = None;
        let Some(n) = n else { return };
        let at = self.letter(n, Some(x), Some(y));
        let v: Vec<char> = self.value(n).chars().collect();
        let on = old.filter(|f| f.0 == n);
        let tail = self.tail.filter(|t| t.0 == n);
        let secret = self.kind(n) == "password";
        (self.focus, self.tail) = match k {
            Sweep::Down => (Some((n, at)), None),
            Sweep::Right if on.is_some() && self.picked_text().is_some_and(|c| c.1 < c.2 && (c.1..=c.2).contains(&at)) => (on, tail),
            Sweep::Right => (Some((n, at)), None),
            Sweep::Drag | Sweep::Shift => (Some((n, at)), tail.or(on)),
            Sweep::Word if !secret => {
                let is = |i: usize| v[i].is_alphanumeric() || v[i] == '_';
                let (mut a, mut b) = (at, at);
                while a > 0 && is(a - 1) { a -= 1 }
                while b < v.len() && is(b) { b += 1 }
                (Some((n, b)), Some((n, a)))
            }
            Sweep::Word | Sweep::All => (Some((n, v.len())), Some((n, 0))),
        };
        (self.swept, self.streak) = (self.focus, None);
        self.soon(0);
        self.moved(old.map(|o| o.0));
    }
    /// Betiksiz sayfada düğmenin (`popovertarget`) açtığı parça açılır ya da kapanır; `None` açık olanları kapatır.
    /// Betikli sayfada bu işi dom.js yapar
    fn flip(&mut self, by: Option<Id>) {
        let Some(d) = self.dom.as_mut() else { return };
        let t = by.and_then(|b| d.attr(b, "popovertarget").and_then(|t| d.by_id(t)).filter(|t| d.attr(*t, "popover").is_some()));
        let act = by.and_then(|b| d.attr(b, "popovertargetaction")).unwrap_or("").to_ascii_lowercase();
        let (old, open) = (d.tops.clone(), t.is_some_and(|t| d.tops.iter().any(|x| x.0 == t)));
        // Düğme açık bir parçanın içindeyse o parça kalır
        let l: Vec<_> = old.iter().copied().filter(|x| Some(x.0) != t && by.is_some_and(|b| d.up(b, |_, q| q == x.0).is_some())).collect();
        d.tops = l;
        if let Some(t) = t.filter(|_| if open { act == "show" } else { act != "hide" }) { d.tops.push((t, false)) }
        if d.tops != old { self.soon(0) }
    }
    fn key(&mut self, k: Key) { self.key_with(k, 0) }
    /// `mods`: Shift seçimi uzatır, Ctrl sözcük atlar
    pub fn key_with(&mut self, k: Key, mods: u8) {
        if k == Key::Esc && !self.scripting { self.flip(None) }
        let Some((n, a, b)) = self.picked_text() else { return };
        let (multi, shift, ctrl) = (self.tag(n) == "textarea", mods & 2 != 0, mods & 1 != 0);
        let walks = matches!(k, Key::Left | Key::Right | Key::Home | Key::End) || multi && matches!(k, Key::Up | Key::Down);
        if walks && shift && self.tail.is_none_or(|t| t.0 != n) { self.tail = self.focus }
        match k {
            Key::Back | Key::Del if a < b => self.edit(|v, p| { v.drain(a..b); *p = a; false }),
            Key::Back => self.edit(|v, p| { let q = if ctrl { jump(v, *p, true) } else { p.saturating_sub(1) }; v.drain(q..*p); *p = q; false }),
            Key::Del => self.edit(|v, p| { let q = if ctrl { jump(v, *p, false) } else { (*p + 1).min(v.len()) }; v.drain(*p..q); false }),
            Key::Left => self.edit(|v, p| { *p = if a < b && !shift { a } else if ctrl { jump(v, *p, true) } else { p.saturating_sub(1) }; shift }),
            Key::Right => self.edit(|v, p| { *p = if a < b && !shift { b } else if ctrl { jump(v, *p, false) } else { *p + 1 }; shift }),
            Key::Home => self.edit(|v, p| { if ctrl { *p = 0 } while *p > 0 && v[*p - 1] != '\n' { *p -= 1 } shift }),
            Key::End => self.edit(|v, p| { if ctrl { *p = v.len() } while *p < v.len() && v[*p] != '\n' { *p += 1 } shift }),
            Key::Up | Key::Down if multi => self.edit(|v, p| {
                let start = |p: usize| (0..p).rev().find(|i| v[*i] == '\n').map_or(0, |i| i + 1);
                let (s, col) = (start(*p), *p - start(*p));
                if k == Key::Up {
                    if s > 0 { let q = start(s - 1); *p = q + col.min(s - 1 - q) }
                } else if let Some(e) = (*p..v.len()).find(|i| v[*i] == '\n') {
                    let end = (e + 1..v.len()).find(|i| v[*i] == '\n').unwrap_or(v.len());
                    *p = (e + 1 + col).min(end);
                }
                shift
            }),
            Key::Up | Key::Down => {}
            Key::Enter if multi => self.type_in("\n"),
            Key::Enter => self.submit(None, n),
            Key::Esc => { self.focus = None; self.soon(0) }
            Key::Tab | Key::BackTab => {
                let Some(d) = self.dom.as_ref() else { return };
                let mut l = vec![];
                d.deep(0, &mut |_, x| { l.push(x); true });
                let l: Vec<Id> = l.into_iter().filter(|x| self.editable(*x)).collect();
                let i = l.iter().position(|x| *x == n).unwrap_or(0) + if k == Key::Tab { 1 } else { l.len().max(1) - 1 };
                if let Some(t) = l.get(i % l.len().max(1)) {
                    // Sekme tuşuyla gelinen kutunun yazısı seçilir
                    let len = self.value(*t).chars().count();
                    (self.focus, self.tail) = (Some((*t, len)), (len > 0 && self.tag(*t) == "input").then_some((*t, 0)));
                    self.soon(0);
                }
            }
        }
    }
}

/// İmlecin yanındaki sözcüğün öteki ucu
fn jump(v: &[char], mut p: usize, back: bool) -> usize {
    let is = |i: usize| v[i].is_alphanumeric() || v[i] == '_';
    if back { while p > 0 && !is(p - 1) { p -= 1 } while p > 0 && is(p - 1) { p -= 1 } } else { while p < v.len() && is(p) { p += 1 } while p < v.len() && !is(p) { p += 1 } }
    p
}

/// Bundan fazla betik (bayt, dosya) isteyen siteler tam motorda açılır; +Fire'da sınır bunun iki buçuk katıdır
const HEAVY: usize = 24_000_000;
const MANY: usize = 900;

// ---- betik köprüsü ----

impl Page {
    fn d(&self) -> &Dom {
        self.dom.as_ref().expect("belge")
    }
    fn dm(&mut self) -> &mut Dom {
        self.dom.as_mut().expect("belge")
    }
    /// Belge betikle değişti
    fn touch(&mut self, styles: bool) {
        self.restyle |= styles;
        self.soon(16);
    }
    /// Kullanıcı az önce bir şey yaptı mı? Yeni sekme, pano gibi işler yalnızca o zaman yapılabilir.
    fn touched(&self) -> bool {
        self.gesture.elapsed() < Duration::from_secs(3)
    }
    fn styled(&self, n: Id) -> bool {
        let mut hit = false;
        self.d().deep(n, &mut |d, x| { hit |= matches!(d.tag(x), "style" | "link" | SHADE); !hit });
        hit
    }
    /// Alt ağacı boşaltır; betiğin elinde olmayan düğümlerin yeri geri kazanılır
    fn empty(&mut self, n: Id) {
        for k in self.d().nodes[n].kids.clone() {
            self.dm().detach(k);
            let mut held = false;
            self.d().deep(k, &mut |_, x| { held |= self.kept.contains(&x); !held });
            if !held {
                let mut gone = vec![];
                self.dm().release(k, &mut |x| gone.push(x));
                for x in gone {
                    self.looks.forget(x);
                    self.values.map.remove(&x);
                    if let Some(d) = &mut self.dom { d.vals.remove(&x); d.hot.retain(|i| *i != x); d.near.retain(|i| *i != x); if d.aim == Some(x) { d.aim = None } }
                    self.memo.gone(x);
                    self.ran.remove(&x);
                    self.adopted.remove(&x);
                    if self.focus.is_some_and(|f| f.0 == x) { self.focus = None }
                }
            }
        }
    }
    fn selector(&mut self, q: &str) -> Option<Rc<Vec<Selector>>> {
        if let Some(r) = self.picks.get(q) { return r.clone() }
        let r = css::selectors(q, 0).filter(|l| !l.is_empty()).map(Rc::new);
        if self.picks.len() > 600 { self.picks.clear() }
        self.picks.insert(q.into(), r.clone());
        r
    }
    fn query(&mut self, root: Id, q: &str, one: bool) -> Option<Vec<Id>> {
        if !self.has(root) { return Some(vec![]) }
        // :scope, sorgunun yapıldığı öğedir
        let scoped = q.contains(":scope");
        let l = if scoped { self.selector(&q.replace(":scope", "[kizil-kapsam]"))? } else { self.selector(q)? };
        if scoped { self.dm().set_attr(root, "kizil-kapsam", Some("")) }
        let mut o = vec![];
        // `#kimlik` ağacı dolaşmadan bulunur
        if let (true, 0, [s]) = (one, root, &l[..]) { if let Some(i) = s.plain_id() { return Some(self.d().id(i).into_iter().collect()) } }
        self.d().walk(root, &mut |d, n| {
            if n != root && d.is_elem(n) && !(one && !o.is_empty()) && l.iter().any(|s| s.matches(d, n)) { o.push(n) }
            !(one && !o.is_empty()) && d.tag(n) != "template"
        });
        if scoped { self.dm().set_attr(root, "kizil-kapsam", None) }
        Some(o)
    }
    fn retitle(&mut self) {
        let Some(d) = self.dom.as_ref() else { return };
        let t = d.find("title").map(|t| d.text(t).split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).unwrap_or_else(|| self.addr.host_str().unwrap_or("Kızıl").to_string());
        (self.out)(Ev::Title(t.chars().filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(200).collect()));
    }
    /// Öğenin gösterdiği resmin anahtarı (canvas'ta çizmek ve yüklenme olayı için)
    fn picture(&self, n: Id) -> Option<Arc<str>> { self.chosen(n).map(|c| c.0) }
    /// `<img>` hangi dosyayı gösteriyor ve o dosyanın yoğunluğu
    fn chosen(&self, n: Id) -> Option<(Arc<str>, f32)> {
        let (s, k) = if self.tag(n) == "img" { layout::img_pick(self.d(), n, layout::View { env: Env { rem: self.rem, vw: self.vw, vh: self.vh, ch: 0.5 }, dark: self.dark, k: self.k })? } else { (self.attr(n, "src").filter(|s| !s.trim().is_empty())?, 1.0) };
        if s.starts_with("data:") || s.starts_with("blob:") { return Some((s.as_str().into(), k)) }
        self.url.join(s.trim()).ok().filter(|u| u.scheme().starts_with("http")).map(|u| (u.as_str().into(), k))
    }
    /// Betik bir resmin yüklenmesini istiyor; belgede olmasa da indirilir
    fn watch(&mut self, n: Id) {
        self.eyes.retain(|e| e.0 != n);
        let Some(k) = self.picture(n) else { return };
        match self.sizes.get(&k) {
            Some(s) => { let ok = s.w > 0.0; self.jobs.push_back(Job::Loaded(n, ok)) }
            None => { if self.eyes.len() < 5000 { self.eyes.push((n, k.clone())) } self.want(k) }
        }
    }
    fn seen(&mut self, k: &Arc<str>) {
        if !self.scripting { return }
        let ok = self.sizes.get(k).is_some_and(|s| s.w > 0.0);
        let (now, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.eyes).into_iter().partition(|e| e.1 == *k);
        self.eyes = rest;
        for (n, _) in now { self.jobs.push_back(Job::Loaded(n, ok)) }
    }
    /// Çizim alanı; ilk istendiğinde öğenin boyutuyla kurulur
    fn board(&mut self, n: Id) -> Option<&mut Board> {
        if !self.has(n) || self.tag(n) != "canvas" { return None }
        let (w, h) = (side(self.d(), n, "width", 300), side(self.d(), n, "height", 150));
        let old = self.boards.get(&n).map(|b| b.sides());
        if old != Some((w.clamp(1, 16384), h.clamp(1, 16384))) {
            let used: usize = self.boards.iter().filter(|b| *b.0 != n).map(|b| b.1.len()).sum();
            if used + w as usize * h as usize > canvas::MOST { return None }
            self.boards.insert(n, Board::new(w, h)?);
        }
        self.boards.get_mut(&n)
    }
    fn draw(&mut self, n: Id, cmds: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(cmds) else { return };
        if self.board(n).is_none() { return }
        let Some(mut b) = self.boards.remove(&n) else { return };
        let mut sh = std::mem::replace(&mut self.sh, Shaper::new(self.ctx.fonts.clone()));
        b.run(&v, &mut sh, &mut |i| self.source(i, n));
        self.sh = sh;
        self.boards.insert(n, b);
        if self.frame.is_none() { self.frame = Some(Instant::now() + Duration::from_millis(15)) }
    }
    /// Çizimde kullanılacak resim: <img> ya da başka bir <canvas>
    fn source(&mut self, n: Id, me: Id) -> Option<(Arc<resvg::tiny_skia::Pixmap>, bool)> {
        if !self.has(n) || n == me { return None }
        if self.tag(n) == "canvas" { let b = self.boards.get_mut(&n)?.full(); return Some((b.pix.clone(), b.taint)) }
        let k = self.picture(n)?;
        let far = !k.starts_with("data:") && Url::parse(&k).ok().is_none_or(|u| u.origin() != self.addr.origin() || crate::dosya::ours(&u));
        if let Some(p) = self.stock.get(&k) { return Some((p.clone(), far)) }
        let (s, b) = (self.sizes.get(&k)?, self.bytes.get(&k)?.clone());
        let (w, h) = (s.w.round() as u32, s.h.round() as u32);
        if w == 0 || h == 0 || w as usize * h as usize > canvas::MOST { return None }
        let p = Arc::new(canvas::from_pixels(&paint::decode(&b, w, h, &self.ctx.fonts.db)?, w, h)?);
        if self.stock.values().map(|p| p.width() as usize * p.height() as usize).sum::<usize>() > canvas::MOST / 2 { self.stock.clear() }
        self.stock.insert(k, p.clone());
        Some((p, far))
    }
    /// Geliştirici günlüğü: sayfanın tuttuğu bellek, MB
    pub fn weight(&self) -> String {
        let mb = |n: usize| n >> 20;
        format!("program {}, resim dosyası {}, açık resim {}, tuval {}, öğe {}", mb(crate::MEM.allocated()), mb(self.bytes.values().map(|b| b.len()).sum()), mb(self.pics.values().map(|p| p.px.len() * 4).sum()), mb(self.boards.values().map(|b| b.pix.data().len()).sum()), self.dom.as_ref().map_or(0, |d| d.nodes.len()))
    }
    /// Geliştirici günlüğü: `/div2/p1` yolundaki öğeye uygulanan site kuralları (bkz. .github/pardus/olcu.cjs)
    pub fn rules_at(&mut self, at: &str) {
        let Some(mut n) = self.d().find("body") else { return };
        for q in at.split('/').filter(|q| !q.is_empty()) {
            let Some((tag, i)) = q.rsplit_once(':') else { return };
            let d = self.d();
            // "~": gölge kökü olan öğenin kendi çocuğu
            let (tag, light) = tag.strip_prefix('~').map_or((tag, false), |t| (t, true));
            let own = &d.nodes[d.shades.get(&n).copied().filter(|_| !light).unwrap_or(n)].kids;
            let Some(k) = own.iter().copied().filter(|k| d.tag(*k) == tag).nth(i.parse::<usize>().unwrap_or(1).max(1) - 1) else { return };
            n = k;
        }
        let (Some(d), Some(css)) = (&self.dom, &self.cascade) else { return };
        for r in css.told(d, n) { eprintln!("kural {at} {}", r.chars().take(600).collect::<String>()) }
    }
    /// getComputedStyle
    fn look(&mut self, n: Id, k: &str) -> Option<String> {
        let v = self.gaze(n, k)?;
        let z = if k.starts_with("--") { 1.0 } else { self.worn(n).map_or(1.0, |s| s.zoom) };
        Some(style::unzoom(v, z))
    }
    /// Öğenin `offsetWidth`, `clientWidth` ölçüleri `zoom` uygulanmamış gibidir
    pub fn plain_size(&mut self, n: Id, r: &[f32; 4]) -> Option<(f32, f32)> {
        let f = self.full.get(&n).copied();
        match self.worn(n).map_or(1.0, |s| s.zoom) { z if z == 1.0 => f, z => { let (w, h) = f.unwrap_or((r[2], r[3])); Some((w / z, h / z)) } }
    }
    fn gaze(&mut self, n: Id, k: &str) -> Option<String> {
        if !self.has(n) || !self.d().is_elem(n) { return None }
        // `getComputedStyle(öğe, '::before')`
        if let Some((part, k)) = k.strip_prefix("::").and_then(|k| k.split_once('/')) {
            if self.unread { self.catch_up(false) }
            let l = self.dress(n)?.0;
            let s = match if part == "before" { &l.before } else { &l.after } { Some(s) => s.clone(), None => Arc::new(l.own.child()) };
            let env = Env { rem: self.rem, vw: self.vw, vh: self.vh, ch: 0.5 };
            return style::text(&s, k, None, env).or_else(|| style::plain(&s, k, env, |_, _| None));
        }
        let big = style::sized(k);
        if big { self.fresh() } else if self.unread { self.catch_up(false) }
        let s = self.worn(n)?;
        let r = if big { self.find(n); self.full.get(&n).copied().or(self.rects.get(&n).map(|p| (p.r[2], p.r[3]))) } else { None };
        let env = Env { rem: self.rem, vw: self.vw, vh: self.vh, ch: 0.5 };
        if matches!(k, "grid-template-columns" | "grid-template-rows") {
            // Izgaranın yerleşimde bulunan sütunları ve satırları
            let (mut on, mut x) = (HashSet::new(), Some(n));
            while let Some(p) = x { on.insert(p); x = self.d().over(p) }
            let l = self.tree.as_ref().and_then(|t| t.0.of(n, &on)).and_then(|b| b.lines.as_deref());
            if let Some(l) = l.map(|l| if k.ends_with('s') && k.contains("col") { &l.0 } else { &l.1 }).filter(|l| !l.is_empty()) { return Some(l.iter().map(|v| format!("{}px", (v * 1000.0).round() / 1000.0)).collect::<Vec<_>>().join(" ")) }
        }
        let env = if s.zero() { Env { ch: self.sh.zero(&s.family, s.weight, s.italic), ..env } } else { env };
        let auto = |l: &crate::css::Len| matches!(l, crate::css::Len::Auto);
        if matches!(k, "min-width" | "min-height") && auto(if k == "min-width" { &s.minw } else { &s.minh }) && self.d().over(n).and_then(|p| self.worn(p)).is_some_and(|p| matches!(p.display, Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid)) { return Some("auto".into()) }
        if let Some(v) = self.seated(n, k, &s, env) { return Some(format!("{}px", (v * 1000.0).round() / 1000.0)) }
        style::text(&s, k, r, env).or_else(|| style::plain(&s, k, env, |k, up| self.written(Some(n), k, &|_, _| !up)))
    }
    /// `auto` bırakılmış yerin ve kenar boşluğunun ekranda aldığı değer
    fn seated(&mut self, n: Id, k: &str, s: &style::Style, env: Env) -> Option<f32> {
        let at = |k: &str| ["top", "right", "bottom", "left"].iter().position(|x| *x == k);
        let (edge, i) = match k.strip_prefix("margin-") { Some(k) => (true, at(k)?), None => (false, at(k)?) };
        if s.display == Display::None || !matches!(if edge { &s.m[i] } else { &s.inset[i] }, crate::css::Len::Auto) { return None }
        if !edge && s.pos == Pos::Relative { return Some(s.inset[(i + 2) % 4].px(s.size, None, env).map_or(0.0, |v| -v)) }
        let out = matches!(s.pos, Pos::Absolute | Pos::Fixed);
        // Boşluk yalnız yatayda ve akışta, yer yalnız sayfaya göre konmuş öğede hesaplanır
        if edge == out || edge && (i % 2 == 0 || s.float != 0 || matches!(s.display, Display::Inline | Display::InlineBlock | Display::InlineFlex | Display::InlineGrid)) { return None }
        self.find(n);
        let r = self.rects.get(&n)?.r;
        let mut up = self.d().over(n).filter(|p| self.d().is_elem(*p));
        let mut b = None;
        while let Some(p) = up.filter(|_| s.pos != Pos::Fixed) {
            let w = self.worn(p)?;
            if edge && !matches!(w.display, Display::Block | Display::ListItem | Display::InlineBlock) { return None }
            if edge || w.pos != Pos::Static || w.shift.is_some() { b = Some((p, w)); break }
            up = self.d().over(p).filter(|p| self.d().is_elem(*p));
        }
        let c = match b {
            Some((p, w)) => {
                self.find(p);
                let q = self.rects.get(&p)?.r;
                let e: [f32; 4] = std::array::from_fn(|i| w.border(i) + if edge { w.p[i].px(w.size, Some(q[2]), env).unwrap_or(0.0) } else { 0.0 });
                [q[0] + e[3], q[1] + e[0], q[2] - e[1] - e[3], q[3] - e[0] - e[2]]
            }
            None => [0.0, 0.0, self.vw, self.vh],
        };
        let m = |i: usize| if edge { 0.0 } else { s.m[i].px(s.size, Some(c[2]), env).unwrap_or(0.0) };
        Some(match i { 0 => r[1] - c[1] - m(0), 1 => c[0] + c[2] - r[0] - r[2] - m(1), 2 => c[1] + c[3] - r[1] - r[3] - m(2), _ => r[0] - c[0] - m(3) }.max(if edge { 0.0 } else { f32::MIN }))
    }
    /// Öğenin hesaplanmış biçemi
    fn worn(&mut self, n: Id) -> Option<Arc<style::Style>> {
        let (l, item) = self.dress(n)?;
        let s = l.own.clone();
        // Esnek kutunun çocuğu, yüzen ve yeri verilmiş öğe satır içi kalmaz
        let to = match s.display { Display::Inline | Display::InlineBlock => Display::Block, Display::InlineFlex => Display::Flex, Display::InlineGrid => Display::Grid, d => d };
        if to != s.display && (item || s.float != 0 || matches!(s.pos, Pos::Absolute | Pos::Fixed)) { let mut b = (*s).clone(); b.display = to; return Some(b.into()) }
        Some(s)
    }
    /// Öğenin `::before` ve `::after` ile birlikte biçimleri; üstü esnek kutu mu
    fn dress(&mut self, n: Id) -> Option<(Arc<style::Look>, bool)> {
        let night = self.tree.as_ref().is_some_and(|t| t.2);
        let (dom, css) = (self.dom.as_ref()?, self.cascade.as_ref()?);
        let mut up = vec![n];
        while let Some(p) = dom.over(up[up.len() - 1]).filter(|p| dom.is_elem(*p)) { up.push(p) }
        let mut s = self.looks.root(night);
        let (mut last, mut item) = (None, false);
        for x in up.into_iter().rev() {
            item = matches!(s.display, Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid);
            let l = self.looks.get(css, dom, x, &s);
            s = l.s.clone();
            last = Some(l);
        }
        Some((last?, item))
    }
    fn fetch(&mut self, i: u32, method: String, u: String, heads: String, ctype: String, body: Option<String>) {
        let url = self.url.join(&u).map_err(|_| "adres geçersiz".to_string());
        let heads = heads.lines().filter_map(|l| l.split_once(": ").map(|(a, b)| (a.to_string(), b.to_string()))).collect();
        let (n, from) = (self.ctx.net.clone(), self.addr.clone());
        let w = self.within();
        self.task(async move {
            What::Fetch(i, match url {
                Ok(url) => n.fetch(Req { url, kind: Kind::Fetch, body: body.map(String::into_bytes), from: Some(from), extra: Some(Box::new(net::Extra { method, heads, ctype, ..Default::default() })), within: w.clone() }).await,
                Err(e) => Err(e),
            })
        });
    }
    /// Yanıtı beklenen istek; dönen işlev çağrılınca iş parçacığı durur
    fn fetch_now(&mut self, method: String, u: String, heads: String, ctype: String, body: Option<Vec<u8>>) -> impl FnOnce() -> Result<Resp, String> + use<> {
        let url = self.url.join(&u).map_err(|_| "adres geçersiz".to_string());
        let heads = heads.lines().filter_map(|l| l.split_once(": ").map(|(a, b)| (a.to_string(), b.to_string()))).collect();
        let (n, from, w, rt) = (self.ctx.net.clone(), self.addr.clone(), self.within(), self.ctx.rt.clone());
        move || {
            let r = Req { url: url?, kind: Kind::Fetch, body, from: Some(from), extra: Some(Box::new(net::Extra { method, heads, ctype, ..Default::default() })), within: w };
            rt.block_on(async { tokio::time::timeout(Duration::from_secs(20), n.fetch(r)).await.unwrap_or_else(|_| Err("Süre doldu".into())) })
        }
    }
    /// +Fire: gövdesi bayt olan, yanıtı parça parça gelen istek
    fn send_flow(&mut self, i: u32, method: String, u: String, heads: String, ctype: String, body: Option<Vec<u8>>) {
        let url = self.url.join(&u).map_err(|_| "adres geçersiz".to_string());
        let heads = heads.lines().filter_map(|l| l.split_once(": ").map(|(a, b)| (a.to_string(), b.to_string()))).collect();
        let (n, from, tx, g) = (self.ctx.net.clone(), self.addr.clone(), Mutex::new(self.tx.clone()), self.gen);
        let begun = Arc::new(AtomicBool::new(false));
        let say = Arc::new(move |f| drop(tx.lock().map(|t| t.send(Cmd::Net(g, What::Flow(i, f))))));
        let live = { let (say, begun) = (say.clone(), begun.clone()); net::Live(Arc::new(move |f| { begun.store(true, Relaxed); say(f) })) };
        let pipe = url.as_ref().ok().filter(|u| matches!(u.scheme(), "ws" | "wss")).map(|_| net::Pipe::new());
        if let Some(p) = &pipe { self.wires.insert(i, p.to.clone()); }
        let at = url.as_ref().ok().filter(|_| crate::noisy()).map(|u| format!("{}{}", u.host_str().unwrap_or(""), u.path()));
        let w = self.within();
        let h = self.ctx.rt.spawn(async move {
            let r = match url { Ok(url) => n.fetch(Req { url, kind: Kind::Fetch, body, from: Some(from), extra: Some(Box::new(net::Extra { method, heads, ctype, live: Some(live), pipe })), within: w.clone() }).await, Err(e) => Err(e) };
            if let Some(u) = at { eprintln!("ağ: {} {}", r.as_ref().map_or_else(|e| e.clone(), |r| r.status.to_string()), u.chars().take(120).collect::<String>()) }
            say(net::Flow::End(match r {
                Ok(r) => { if !begun.load(Relaxed) { say(net::Flow::Head(r.status, r.url.to_string(), r.head)); if !r.body.is_empty() { say(net::Flow::Data(r.body)) } } None }
                Err(e) => Some(e),
            }));
        });
        self.flows.insert(i, h.abort_handle());
    }
    /// Betikteki <video>, <audio> ve MediaSource işleri
    fn film(&mut self, op: &str, n: Id, a: &mut dyn Args) -> Result<V, Halt> {
        let num = |a: &dyn Args, i: usize| a.num(i).unwrap_or(0.0);
        if op == "open" {
            // Ekranda olmayan eski oynatıcılar yer açar
            if self.films.len() >= 16 { let d = self.dom.take(); self.films.retain(|n, f| d.as_ref().is_some_and(|d| d.live(*n)) || !f.look().stuck && f.look().ready > 1); self.dom = d }
            if self.films.len() >= 24 { return Ok(V::Bool(false)) }
            let key: Arc<str> = format!("{FILM}{n}").into();
            let (tx, g, out, k) = (self.tx.clone(), self.gen, (self.twin)(), key.clone());
            let way = Mutex::new((tx, out));
            let f = Film::new(n as u32, move |x| if let Ok(w) = way.lock() { match x { Note::State => drop(w.0.send(Cmd::Net(g, What::Film(n)))), Note::Frame => (w.1)(Ev::Film(k.clone())), Note::Tired(t) => (w.1)(Ev::Say(t.into())) } });
            f.set("show", self.shown as u8 as f64);
            self.reels.insert(key, f.screen());
            self.films.insert(n, f);
            return Ok(V::Bool(true));
        }
        let Some(f) = self.films.get(&n) else { return Ok(V::Null) };
        Ok(match op {
            "look" => {
                let l = f.look();
                // Boyu belli olan video sayfadaki yerini alır
                let key: Arc<str> = format!("{FILM}{n}").into();
                if l.w > 0 && !self.sizes.get(&key).is_some_and(|z| (z.w, z.h) == (l.w as f32, l.h as f32)) { self.sizes.insert(key, Natural { w: l.w as f32, h: l.h as f32, loose: false }); self.stale = true; self.soon(0) }
                V::List(vec![(l.ready as u32).into(), l.time.into(), l.dur.into(), l.w.into(), l.h.into(), l.ended.into(), l.seeking.into(), l.stuck.into(), l.shown.into(), l.lost.into(), l.fail.map_or(V::Null, V::Str)])
            }
            "time" => f.look().time.into(),
            "buf" => f.buf().into(),
            "file" => f.file().into(),
            "unbuf" => { f.unbuf(num(a, 2) as u32); V::Undef }
            "append" => match f.append(num(a, 2) as u32, &a.bytes(3).unwrap_or_default(), num(a, 4), num(a, 5), a.num(6).unwrap_or(f64::MAX)) { Ok(()) => V::Null, Err(e) => V::Str(e) },
            "remove" => { f.remove(num(a, 2) as u32, num(a, 3), num(a, 4)); V::Undef }
            "abort" => { f.abort(num(a, 2) as u32); V::Undef }
            "ranges" => V::List(f.ranges(a.num(2).filter(|i| *i >= 0.0).map(|i| i as u32)).into_iter().map(V::Num).collect()),
            "seek" => { f.seek(num(a, 2)); V::Undef }
            "set" => { f.set(&a.text(2)?, a.num(3).unwrap_or(f64::NAN)); V::Undef }
            "clear" => { f.clear(); V::Undef }
            "shut" => { self.films.remove(&n); let key: Arc<str> = format!("{FILM}{n}").into(); self.reels.remove(&key); V::Undef }
            _ => V::Undef,
        })
    }
    /// location.href = …
    fn navigate(&mut self, h: &str, replace: bool) {
        let Some(u) = self.url.join(h.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https")) else { return };
        let (mut a, mut b) = (u.clone(), self.addr.clone());
        (a.set_fragment(None), b.set_fragment(None));
        if a == b && u.fragment().is_some() && u != self.addr {
            let f = net::unpercent(u.fragment().unwrap_or(""));
            if let Some(y) = self.last.as_ref().and_then(|l| l.1.list.anchors.get(&f).copied()) { (self.out)(Ev::Scroll(y)) }
            return self.shift_to(u, replace);
        }
        let r = Req::new(u, Kind::Page, Some(self.addr.clone()));
        if self.touched() && !replace { return (self.out)(Ev::Open(r, false)) }
        // Kendiliğinden yönlendirme: ev ağına gidemez, sonsuza kadar da süremez
        if net::is_local(&r.url) && !net::is_local(&self.addr) { return }
        self.refresh += 1;
        if self.refresh > 6 { return self.needs("Sayfa sürekli yenileniyor") }
        self.swap = true;
        self.load(r);
    }
    /// history.pushState / replaceState
    fn push(&mut self, u: &str, replace: bool) -> bool {
        let Ok(u) = self.url.join(u.trim()) else { return false };
        if u.origin() != self.addr.origin() { return false }
        self.shift(u.clone());
        self.mark(replace);
        (self.out)(Ev::Moved(u, !replace));
        true
    }
    /// Belgenin geçmişine kayıt ekler; ileridekiler silinir
    fn mark(&mut self, replace: bool) {
        if replace { return }
        self.trail.truncate(self.step + 1);
        self.trail.push(self.trail.iter().max().map_or(0, |n| n + 1));
        // Pencere de sekme başına yüz kayıt tutar
        if self.trail.len() > 100 { self.trail.remove(0); }
        self.step = self.trail.len() - 1;
    }
    fn shift(&mut self, u: Url) {
        if u.origin() != self.addr.origin() { return }
        if self.url == self.addr { self.url = u.clone() }
        self.addr = u;
    }
    fn shift_to(&mut self, u: Url, replace: bool) {
        let old = self.addr.to_string();
        self.shift(u.clone());
        self.aimed();
        self.mark(replace);
        if self.scripting { self.jobs.push_back(Job::Hash(old, u.to_string())) }
        (self.out)(Ev::Moved(u, !replace));
    }
    fn needs(&mut self, why: &str) {
        if self.own || eklenti::ours(&self.addr) || self.leaving || self.judged && !self.touched() { return }
        self.judged = true;
        if crate::noisy() { eprintln!("motor değişiyor: {why}") }
        (self.out)(Ev::Need(why.into(), true));
    }
    fn complain(&mut self, e: &str) {
        self.faults += 1;
        if crate::noisy() { eprintln!("betik: {}", e.chars().take(1200).collect::<String>()) }
    }
    #[track_caller]
    fn quit(&mut self) {
        if self.scripting && crate::noisy() { eprintln!("betik bırakıldı: {}", std::panic::Location::caller().line()) }
        self.scripting = false;
        (self.jobs, self.queue, self.timers, self.loose) = (VecDeque::new(), VecDeque::new(), vec![], vec![]);
        (self.chain, self.ranked, self.hinted, self.hints) = Default::default();
        self.forged.clear();
        (self.types, self.kept, self.ran) = (HashSet::new(), HashSet::new(), HashSet::new());
        (self.judge, self.over, self.typed, self.restyle) = (None, None, false, false);
        (self.glance, self.glanced, self.leaving) = (None, false, false);
        self.late = false;
        (self.phase, self.heavy, self.files, self.faults, self.coming, self.says, self.first) = (0, 0, 0, 0, 0, 0, 0);
        if self.boss.is_none() { self.blobs = Blobs::default() }
        (self.brought, self.bases, self.atlas, self.pass) = (HashSet::new(), vec![], vec![], String::new());
        self.solid = HashSet::new();
        self.pace = Pace::default();
        (self.boards, self.stock, self.frame, self.eyes) = (HashMap::new(), HashMap::new(), None, vec![]);
        (self.beat, self.flying, self.aloft, self.cursor, self.sound, self.met) = (false, None, 0, "", Sound::default(), false);
        (self.films, self.reels) = (HashMap::new(), HashMap::new());
        self.flows.drain().for_each(|f| f.1.abort());
        self.wires.clear();
        self.crews.clear();
        self.misplace();
        (self.born, self.mem0, self.leap) = (Instant::now(), crate::MEM.allocated(), None);
    }
    /// Betik motoru durduruldu; sayfa göründüğü hâliyle kalır
    fn give_up(&mut self) {
        if self.dom.is_none() { panic!("belge kayboldu") }
        let first = self.first;
        self.quit();
        (self.first, self.faults) = (first, 1);
        self.judge = Some(Instant::now() + Duration::from_millis(300));
        self.soon(0);
    }

    /// Betik öğesi çalıştırılacaksa türü: (modül mü)
    fn runnable(&self, n: Id) -> Option<bool> {
        let d = self.d();
        let t = d.attr(n, "type").or_else(|| d.attr(n, "language")).unwrap_or("").trim().to_ascii_lowercase();
        match t.split(';').next().unwrap_or("").trim() {
            "" | "text/javascript" | "application/javascript" | "application/x-javascript" | "text/ecmascript" | "application/ecmascript" | "javascript" | "text/jscript" => Some(false),
            "module" => Some(true),
            _ => None,
        }
    }
    pub fn hire(&mut self, id: u32, at: &str, name: String, module: bool) -> bool {
        let Ok(at) = Url::parse(at) else { return false };
        let near = at.scheme() == "blob" || at.scheme() == "data" || at.origin() == self.addr.origin();
        if self.boss.is_some() || !self.fire || !near || id == 0 || self.crews.len() >= CREW || !Csp(self.csp.1.clone(), None, None).from(&at, &self.addr, "") { return false }
        let boss = Boss { tx: self.tx.clone(), gen: self.gen, id, stop: Arc::default(), name, url: at.to_string() };
        self.crews.insert(id, hire(self.ctx.clone(), boss, self.blobs.clone(), self.tab.clone(), self.addr.clone(), at, module));
        true
    }
    /// İleti: 0 işçinin sahibine
    pub fn pass_on(&mut self, id: u32, b: Vec<u8>) {
        match (&self.boss, self.crews.get(&id)) {
            (Some(o), _) if id == 0 => drop(o.tx.send(Cmd::Net(o.gen, What::Crew(o.id, b)))),
            (_, Some(c)) => drop(c.to.0.send(Cmd::Net(0, What::Crew(0, b)))),
            _ => {}
        }
    }
    pub fn fire_crew(&mut self, id: u32) { self.crews.remove(&id); }
    /// importScripts ve beklemeli istek: yanıt gelene kadar işçi durur. (durum, son adres, tür, içerik)
    pub fn ask_now(&self, u: Url, kind: Kind) -> impl FnOnce() -> Result<Resp, String> + use<> {
        let (net, from, blobs, rt) = (self.ctx.net.clone(), self.addr.clone(), self.blobs.clone(), self.ctx.rt.clone());
        let extra = (kind == Kind::Fetch).then(|| Box::new(net::Extra { method: "GET".into(), ..Default::default() }));
        let w = self.within();
        move || rt.block_on(async { tokio::time::timeout(Duration::from_secs(60), blobs.ask(&net, Req { extra, within: w.clone(), ..Req::new(u, kind, Some(from)) })).await.unwrap_or_else(|_| Err("Süre doldu".into())) })
    }
    fn fetch_script(&mut self, n: Id, h: &str) -> bool {
        let Ok(u) = self.url.join(h.trim()) else { return false };
        let nonce = self.attr(n, "nonce").unwrap_or_default();
        if !matches!(u.scheme(), "http" | "https" | "data" | "blob") || !self.csp.from(&u, &self.addr, &nonce) || self.heavy > self.most() { return false }
        let sum = self.attr(n, "integrity").unwrap_or_default();
        let (net, from, blobs, fire) = (self.ctx.net.clone(), self.addr.clone(), self.blobs.clone(), self.fire);
        self.total += 1;
        self.task(async move {
            let at = Some(&u).filter(|_| crate::noisy()).map(|u| format!("{} …{}", u.host_str().unwrap_or(""), u.path().chars().rev().take(70).collect::<Vec<_>>().into_iter().rev().collect::<String>()));
            let r = tokio::time::timeout(Duration::from_secs(180), blobs.ask(&net, Req::new(u, Kind::Script, Some(from)))).await;
            if let Some(at) = at { eprintln!("ağ: betik {} {at}", match &r { Ok(Ok(r)) => format!("{} {} KB {}", r.status, r.body.len() >> 10, r.mime()), Ok(Err(e)) => e.clone(), Err(_) => "süre doldu".into() }) }
            let t = r.ok().and_then(Result::ok).filter(|r| r.status == 200 && !r.mime().contains("html") && intact(&sum, &r.body)).map(|r| decode_text(&r.body, r.head.get("content-type").filter(|c| c.contains("charset")).map_or("charset=utf-8", String::as_str)));
            let made = if let Some(t) = t.as_ref().filter(|_| fire) { forged(&net, t).await } else { None };
            What::Script(n, t, made)
        });
        true
    }
    /// Betiğin adresi: dosyaysa kendi adresi, değilse belgenin kökü
    fn script_at(&self, n: Id) -> String {
        self.attr(n, "src").and_then(|h| self.url.join(h.trim()).ok()).unwrap_or_else(|| self.url.clone()).to_string()
    }
    fn base_no(&mut self, at: &str) -> usize {
        let at = if at.is_empty() { self.url.as_str() } else { at };
        self.bases.iter().position(|b| b == at).unwrap_or_else(|| { self.bases.push(at.into()); self.bases.len() - 1 })
    }
    /// <script type=importmap>
    fn chart(&mut self, t: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(t) else { return self.complain("içe aktarma haritası okunamadı") };
        let mut add = |scope: String, m: &serde_json::Value| for (k, u) in m.as_object().into_iter().flatten() {
            let key = if k.starts_with(['/', '.']) { self.url.join(k).map_or(k.clone(), String::from) } else { k.clone() };
            if let Some(u) = u.as_str().and_then(|u| self.url.join(u).ok()).filter(|_| self.atlas.len() < 5000) { self.atlas.push((scope.clone(), key, u.into())) }
        };
        add(String::new(), &v["imports"]);
        for (s, m) in v["scopes"].as_object().into_iter().flatten() { if let Ok(s) = self.url.join(s) { add(s.into(), m) } }
    }
    /// İçe aktarma adını tam adrese çevirir
    fn locate(&self, name: &str, by: &str) -> Option<String> {
        // Eklentinin betiği başka bir dünyadadır: istediği modül de orada çalışır
        if let Some((by, w)) = by.split_once(ates::WORLD) { return self.locate(name, by).map(|u| format!("{u}{}{w}", ates::WORLD)) }
        let base = Url::parse(by).unwrap_or_else(|_| self.url.clone());
        let full = if name.starts_with(['/', '.']) { base.join(name).ok() } else { Url::parse(name).ok() }.map(String::from);
        let key = full.as_deref().unwrap_or(name);
        let mut best: Option<((usize, usize), String)> = None;
        for (scope, k, u) in &self.atlas {
            let inside = scope.is_empty() || by == scope || scope.ends_with('/') && by.starts_with(scope.as_str());
            let to = if k == key { Some(u.clone()) } else if k.ends_with('/') && key.starts_with(k.as_str()) { Some(format!("{u}{}", &key[k.len()..])) } else { None };
            if let Some(to) = to.filter(|_| inside) { if best.as_ref().is_none_or(|b| b.0 < (scope.len(), k.len())) { best = Some(((scope.len(), k.len()), to)) } }
        }
        best.map(|b| b.1).or(full).filter(|u| ["http:", "https:", "data:", "blob:"].iter().any(|s| u.starts_with(s)))
    }
    /// Modül dosyasını bir kez ister. Başka kaynaktan yalnızca o site izin verirse okunur.
    fn bring(&mut self, u: &str) {
        if !self.brought.insert(u.to_string()) { return }
        self.coming += 1;
        self.total += 1;
        let key = u.to_string();
        let (u, guest) = u.split_once(ates::WORLD).map_or((u, false), |x| (x.0, true));
        let ok = Url::parse(u).ok().filter(|u| u.scheme() == "data" || matches!(u.scheme(), "http" | "https" | "blob") && (guest && eklenti::ours(u) || self.csp.from(u, &self.addr, &self.pass)) && self.brought.len() <= 3000);
        let (net, from, blobs) = (self.ctx.net.clone(), self.addr.clone(), self.blobs.clone());
        let w = self.within();
        self.task(async move {
            let sad = |w: String| if crate::noisy() { eprintln!("modül {key}: {w}") };
            let Some(url) = ok else { sad("izin yok".into()); return What::Module(key, None, false) };
            if url.scheme() == "data" { let got = data_url(url.as_str()).map(|b| (url.to_string(), decode_text(&b, "charset=utf-8"))); return What::Module(key, got, false) }
            let q = Req { url, kind: Kind::Fetch, body: None, from: Some(from), extra: Some(Box::new(net::Extra { method: "GET".into(), ..Default::default() })), within: w.clone() };
            let r = match tokio::time::timeout(Duration::from_secs(180), blobs.ask(&net, q)).await {
                Ok(Ok(r)) if r.status == 200 && !r.mime().contains("html") => Some(r),
                Ok(Ok(r)) => { sad(format!("{} {}", r.status, r.mime())); None }
                Ok(Err(e)) => { sad(e); None }
                Err(_) => { sad("süre doldu".into()); None }
            };
            let json = r.as_ref().is_some_and(|r| r.mime().contains("json"));
            What::Module(key, r.map(|r| (r.url.to_string(), decode_text(&r.body, "charset=utf-8"))), json)
        });
    }
    /// Sayfadaki bir modülün bütün dosyaları hazır (ya da alınamadı)
    fn graphed(&mut self, n: Id, ok: bool) {
        if let Some(q) = self.queue.iter_mut().find(|q| q.0 == n && matches!(q.1, Src::Wait)) { q.1 = if ok { Src::Mod } else { Src::Bad }; return }
        self.loose.retain(|l| *l != n);
        if ok { self.jobs.push_back(Job::Run(n)) }
        self.jobs.push_back(Job::Loaded(n, ok));
    }
    /// Modül öğesini hazırlığa alır; false: sitenin kuralı izin vermiyor
    fn module(&mut self, n: Id) -> bool {
        let nonce = self.attr(n, "nonce").unwrap_or_default();
        if !nonce.is_empty() { self.pass = nonce.clone() }
        match self.attr(n, "src") {
            Some(h) => {
                let Some(u) = self.url.join(h.trim()).ok().filter(|u| self.csp.from(u, &self.addr, &nonce)) else { return false };
                self.jobs.push_back(Job::Graph(n, u.into(), None));
            }
            None => {
                if !self.csp.inline(&nonce) { return false }
                let t = self.d().text(n);
                self.jobs.push_back(Job::Graph(n, self.url.to_string(), Some(t)));
            }
        }
        true
    }
    /// Sayfadaki betikleri çalışma sırasına koyar: önce sıradakiler, sonra defer olanlar; async olanlar gelince
    fn collect(&mut self) {
        let mut l = vec![];
        self.d().walk(0, &mut |d, n| { if d.tag(n) == "script" { l.push(n) } d.tag(n) != "template" });
        let (mut sync, mut late) = (VecDeque::new(), VecDeque::new());
        self.jobs.push_back(Job::Boot);
        if !self.crowd.is_empty() { self.jobs.push_back(Job::Guests(0)) }
        for n in l {
            self.ran.insert(n);
            match self.runnable(n) {
                None => { if self.attr(n, "type").is_some_and(|t| t.trim().eq_ignore_ascii_case("importmap")) { let t = self.d().text(n); self.chart(&t) } continue }
                Some(true) => {
                    let ok = self.module(n);
                    if ok && self.attr(n, "async").is_some() { self.loose.push(n) } else { late.push_back((n, if ok { Src::Wait } else { Src::Bad })) }
                    continue;
                }
                // Modül bilen motor, eski tarayıcılar için konan kopyayı atlar
                Some(false) => if self.attr(n, "nomodule").is_some() { continue },
            }
            if let Some(h) = self.attr(n, "src") {
                let ok = self.fetch_script(n, &h);
                if ok && self.attr(n, "async").is_some() { self.loose.push(n); continue }
                let s = (n, if ok { Src::Wait } else { Src::Bad });
                if self.attr(n, "defer").is_some() { late.push_back(s) } else { sync.push_back(s) }
            } else if self.csp.inline(&self.attr(n, "nonce").unwrap_or_default()) {
                sync.push_back((n, Src::Got(self.d().text(n))));
            }
        }
        sync.append(&mut late);
        self.queue = sync;
        for n in std::mem::take(&mut self.hints) { self.jobs.push_back(Job::Loaded(n, true)) }
        // Satır içi olay öznitelikleri (onclick="…") de dinleyicidir
        let mut t = vec![];
        self.d().walk(0, &mut |d, n| { if let Data::Elem { attrs, .. } = &d.nodes[n].data { t.extend(attrs.iter().filter_map(|a| a.0.strip_prefix("on")).map(String::from)) } true });
        self.types.extend(t.into_iter().filter(|t| t.len() < 24));
        let mut l = vec![];
        self.d().walk(0, &mut |d, n| { if d.tag(n) == "img" && (d.attr(n, "onload").is_some() || d.attr(n, "onerror").is_some()) { l.push(n) } true });
        for n in l { self.watch(n) }
    }
    /// Betiğin belgeye eklediği betikler: satır içi olanlar hemen çalıştırılmak üzere döner
    fn inserted(&mut self, n: Id) -> Vec<(Id, String)> {
        let mut l = vec![];
        if !self.has(n) { return vec![] }
        self.d().walk(n, &mut |d, x| { if d.tag(x) == "script" { l.push(x) } true });
        let mut o = vec![];
        for x in l {
            if self.ran.contains(&x) { continue }
            match self.runnable(x) {
                None => { if self.attr(x, "type").is_some_and(|t| t.trim().eq_ignore_ascii_case("importmap")) { self.ran.insert(x); let t = self.d().text(x); self.chart(&t) } continue }
                Some(true) => { if self.attr(x, "src").is_some() || !self.d().text(x).trim().is_empty() { self.ran.insert(x); if self.module(x) { self.loose.push(x) } else { self.jobs.push_back(Job::Loaded(x, false)) } } continue }
                Some(false) => if self.attr(x, "nomodule").is_some() { continue },
            }
            if let Some(h) = self.attr(x, "src") {
                self.ran.insert(x);
                if !self.fetch_script(x, &h) { self.jobs.push_back(Job::Loaded(x, false)) } else if let (Some(k), 0) = (self.writes, self.phase) { self.queue.insert(k.min(self.queue.len()), (x, Src::Wait)); self.writes = Some(k + 1) } else if self.ranked.contains(&x) { self.chain.push_back((x, Src::Wait)) } else { self.loose.push(x) }
            } else {
                let t = self.d().text(x);
                if t.trim().is_empty() { continue }
                self.ran.insert(x);
                // Çalışan bir betiğin eklediği satır içi kod, onun yetkisiyle çalışır
                if !self.csp.inline(&self.attr(x, "nonce").unwrap_or_default()) { continue }
                // Yazılmış bir dosyanın ardından gelen satır içi betik o dosyayı bekler
                match self.writes { Some(k) if k > 0 && self.phase == 0 => { self.queue.insert(k.min(self.queue.len()), (x, Src::Got(t))); self.writes = Some(k + 1) } _ => o.push((x, t)) }
            }
        }
        o
    }

    /// Canlandırmayla açılacak bölümler gizli mi kaldı?
    fn veiled(&self) -> bool {
        self.last.as_ref().is_some_and(|(_, s)| s.list.veil.0 > 60 && s.list.veil.0 > s.list.veil.1)
    }
    /// Sayfanın asıl içeriği 3B bir çizim mi?
    fn embeds(&self) -> Option<&'static str> {
        self.solid.iter().any(|n| self.spot(*n).is_some_and(|r| r[2] * r[3] >= self.vw * self.vh * 0.3)).then_some("Sayfada 3B çizim var")
    }
    /// PhET simülasyonu mu? Yavaş tahtada açılması uzun sürebilir; açılıp açılmadığını fire.js'teki nöbetçi izler
    fn sim(&self) -> bool {
        self.fire && crate::web::sim(&self.addr).is_some()
    }
    /// Yazısı az ama görünür içeriği olan sayfa mı: çizim alanı, resim ya da yazı kutusu?
    fn drawn(&self) -> bool {
        self.boards.keys().any(|n| self.spot(*n).is_some_and(|r| r[2] >= 200.0 && r[3] >= 100.0))
            || self.arts.iter().any(|(_, a)| a.ops.len() > 1 && a.w * a.h >= 5_000.0)
            || self.last.as_ref().is_some_and(|l| l.1.list.items.iter().any(|i| matches!(i, It::Img(r, ..) if r.w * r.h >= 20_000.0)) || l.1.list.hits.iter().any(|h| self.editable(h.1)))
    }
    /// Yazısı ya da kutusu olduğu hâlde ekranda hiçbir şey görünmüyor mu? (saydam kalmış ya da örtülmüş sayfa)
    fn bare(&mut self) -> bool {
        let Some((_, s)) = self.last.clone() else { return false };
        // Çoğu sayfa çizilmeden elenir: ilk ekranda, onu örten bir kutunun üstünde yazı var
        let mut n = 0;
        // Kutudaki resimlerin pikselleri pencerededir: iki rengi olan ekranı doldurmuş sayılır, düz olan boyanır
        let mut plain = vec![];
        for (i, top) in s.list.items.iter().map(|i| (i, self.y)).chain(s.list.fixed.iter().map(|i| (i, 0.0))) {
            match i {
                It::Img(r, k, ..) if k.starts_with(FRAME) && r.w * r.h > 20_000.0 => return false,
                It::Img(r, k, v, ..) if self.boxed => {
                    let r = r.and(v).and(&R::new(0.0, top, self.vw, self.vh));
                    if r.w * r.h < self.vw * self.vh / 2000.0 { continue }
                    let Some((_, p)) = self.pics.iter().find(|p| p.0.0 == *k) else { continue };
                    if p.px.len() > 1 { return false }
                    if let Some(c) = p.px.first() { plain.push((R::new(r.x * self.k, (r.y - top) * self.k, r.w * self.k, r.h * self.k), Rgba(c[0], c[1], c[2], c[3]))) }
                }
                It::Rect(r, c, _) if c.3 == 255 && { let r = r.and(&R::new(0.0, top, self.vw, self.vh)); r.w * r.h >= self.vw * self.vh * 0.9 } => n = 0,
                It::Text { base, text, c, .. } if c.3 > 60 && (0.0..self.vh).contains(&(base - top)) => n += text.trim().len(),
                _ => {}
            }
        }
        if n >= 25 { return false }
        let k = self.k;
        let mut c = paint::Canvas::new((self.vw * k) as usize, (self.vh * k) as usize);
        c.rect(R::new(0.0, 0.0, c.w as f32, c.h as f32), s.back, [0.0; 4]);
        c.draw(&s.list.items, &mut self.sh, &s.pics, k, 0.0, -self.y * k);
        c.draw(&s.list.fixed, &mut self.sh, &s.pics, k, 0.0, 0.0);
        for (r, p) in plain { c.rect(r, p, [0.0; 4]) }
        c.flat()
    }
    /// Uygulama gibi siteler açılır açılmaz boştur; içeriği ilk saniyelerde betikleri kurar
    fn budding(&self) -> bool { self.born.elapsed().as_secs() < 6 || self.drew.elapsed().as_secs() < 2 }
    /// Sayfa oturduktan sonra: bizim motor bu sayfaya yetti mi?
    fn verdict(&mut self) {
        if self.own || self.perch.is_some() || eklenti::ours(&self.addr) { return }
        let Some((_, s)) = &self.last else {
            if self.shown { self.judge = Some(Instant::now() + Duration::from_millis(500)) }
            return;
        };
        let (n, low) = words_in(&s.list);
        let scripts = self.scripting || self.faults > 0 || self.d().find("script").is_some();
        // Çok yazısı kalan sayfa boşalmış sayılmaz: Trello önce sayfaya gömülü verisini de yazı diye gösterir
        let gone = self.scripting && self.first > 400 && n < 1500 && n * 5 < self.first * 2;
        if gone && crate::noisy() { eprintln!("betik sayfayı boşalttı: {} harften {n} kaldı", self.first) }
        // Ayrıntılı günlükte (KIZIL_GUNLUK=2) sayfa olduğu gibi bırakılır ki neden boşaldığına bakılabilsin
        if gone && crate::chatty() != 2 {
            // Betikler sayfayı boşalttı: aynı sayfa betiksiz, olduğu gibi gösterilir
            let (u, src) = (self.addr.clone(), std::mem::take(&mut self.src));
            self.plain = true;
            return self.open(u, &src, false);
        }
        self.src = String::new();
        let title = self.d().find("title").map(|t| self.d().text(t).to_lowercase()).unwrap_or_default();
        let any = |t: &str, l: &[&str]| l.iter().any(|x| t.contains(x));
        if any(&title, &["just a moment", "attention required", "bir dakika", "are you a robot", "robot check", "human verification", "security check"]) || n < 1500 && any(&low, &["verify you are human", "verify you're not a robot", "not a robot", "robot değil", "robot olmad", "insan olduğunuzu"]) {
            self.needs("Site robot denetimi yapıyor");
        } else if self.sim() {
            // Kalanına nöbetçi bakar
        } else if n < 1800 && low.contains("javascript") && any(&low, &["enable", "disabled", "requires", "required", "need", "turn on", "etkin", "gerek", "açık", "açın", "devre"]) {
            self.needs("Site tam JavaScript desteği istiyor");
        } else if scripts && (n < 25 && !self.drawn() || n < 250 && !self.drawn() && (self.faults > 0 || !self.scripting)) {
            // İçeriği çizecek betik hâlâ iniyor olabilir
            if self.scripting && (!self.loose.is_empty() || self.coming + self.busy > 0 || self.budding()) && self.born.elapsed().as_secs() < if self.fire { 40 } else { 25 } { self.judge = Some(Instant::now() + Duration::from_secs(1)); return }
            if crate::noisy() { eprintln!("boş sayfa: {n} harf, {} hata", self.faults) }
            self.needs("Sayfa KızılFire'da boş kaldı");
        } else if scripts && self.bare() {
            // Görünür kılacak betik ya da resim hâlâ iniyor olabilir
            if self.scripting && (!self.loose.is_empty() || !self.decoding.is_empty() || self.coming + self.busy > 0 || self.budding()) && self.born.elapsed().as_secs() < if self.fire { 40 } else { 25 } { self.judge = Some(Instant::now() + Duration::from_secs(1)); return }
            if crate::noisy() { eprintln!("ilk ekran tek renk: {n} harf, {:.0} px, {:.1} sn", self.y, self.born.elapsed().as_secs_f32()) }
            self.needs("Sayfa KızılFire'da boş kaldı");
        } else if let Some(w) = self.embeds() {
            self.needs(w);
        } else if self.veiled() {
            self.needs(VEIL);
        } else if self.faults > 3 && n < 400 {
            self.needs("Sitenin betikleri KızılFire'da hata verdi");
        } else if !self.scripting && self.faults > 0 {
            // Betik süre ya da bellek sınırında durduruldu: sayfa okunur ama düğmeleri çalışmaz
            if !self.judged { self.judged = true; (self.out)(Ev::Need("Bu sayfanın betikleri KızılFire'a ağır geldi".into(), false)) }
        }
    }
}

const VEIL: &str = "Sayfanın bir bölümü KızılFire'da görünmüyor";
/// Görünen metnin uzunluğu ve küçük harfli ilk bölümü
fn words_in(l: &List) -> (usize, String) {
    let (mut n, mut o) = (0, String::new());
    for i in l.items.iter().chain(&l.fixed) {
        if let It::Text { text, .. } = i {
            n += text.trim().len();
            if o.len() < 4000 { o.push_str(&text.to_lowercase()); o.push(' ') }
        }
    }
    (n, o)
}

/// Alt kaynak bütünlüğü (integrity="sha384-…"): dosya değiştirilmişse çalıştırılmaz
fn intact(want: &str, b: &[u8]) -> bool {
    let l: Vec<(&str, &str)> = want.split_whitespace().filter_map(|w| w.split_once('-')).filter(|w| matches!(w.0, "sha256" | "sha384" | "sha512")).collect();
    let Some(best) = l.iter().map(|w| w.0).max() else { return true };
    let a = match best { "sha512" => &ring::digest::SHA512, "sha384" => &ring::digest::SHA384, _ => &ring::digest::SHA256 };
    let d = ring::digest::digest(a, b);
    l.iter().filter(|w| w.0 == best).any(|w| data_url(&format!("data:;base64,{}", w.1.split('?').next().unwrap_or(""))).is_some_and(|x| x == d.as_ref()))
}

// ---- yardımcılar ----

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Canlı SVG'deki <image>: açılmış ve küçültülmüş hâlleriyle. Gömülü olan hemen açılır, uzaktaki istenir
fn stamp(h: &str, all: &mut HashMap<Arc<str>, Arc<Sprite>>, bytes: &HashMap<Arc<str>, Arc<Vec<u8>>>, base: &Url, db: &Arc<fontdb::Database>, wants: &mut Vec<Arc<str>>) -> Option<Arc<Sprite>> {
    let k: Arc<str> = if h.starts_with("data:") || h.starts_with("blob:") { h.into() } else { base.join(h.trim()).ok().filter(|u| u.scheme().starts_with("http"))?.as_str().into() };
    if let Some(s) = all.get(&k) { return Some(s.clone()) }
    let b = match bytes.get(&k) {
        Some(b) => b.clone(),
        None if k.starts_with("data:") => Arc::new(data_url(&k)?),
        None => { wants.push(k); return None }
    };
    let n = paint::natural(&b, db).filter(|n| n.w >= 1.0 && n.h >= 1.0)?;
    // Çizgisel resim, büyütülünce de keskin kalsın
    let z = if paint::is_svg(&b) { (1600.0 / n.w.max(n.h)).clamp(1.0, 3.0) } else { 1.0 };
    let (w, h) = ((n.w * z).round() as u32, (n.h * z).round() as u32);
    if w as usize * h as usize > canvas::MOST { return None }
    let mut s = Sprite::new(canvas::from_pixels(&paint::decode(&b, w, h, db)?, w, h)?);
    (s.w, s.h) = (n.w, n.h);
    let s = Arc::new(s);
    all.insert(k, s.clone());
    Some(s)
}

/// CSS içindeki göreli resim adreslerini dosyanın kendi adresine göre tamamlar
/// Çizim alanının öznitelikteki eni ya da boyu
fn side(d: &Dom, n: Id, a: &str, or: u32) -> u32 {
    d.attr(n, a).and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok()).filter(|v| *v >= 0.0).map_or(or, |v| v.min(1e6) as u32)
}
fn absolute(t: &str, base: &Url) -> String {
    let b = t.as_bytes();
    let mut o = String::with_capacity(t.len() + t.len() / 16);
    // `kept`: buraya kadarı yazıldı
    let (mut i, mut kept) = (0, 0);
    let quoted = |i: usize| { let mut e = i + 1; while e < b.len() && b[e] != b[i] { e += 1 + (b[e] == b'\\') as usize } e.min(b.len()) };
    let full = |u: &str| if u.is_empty() || u.starts_with('#') || u.get(..5).is_some_and(|h| h.eq_ignore_ascii_case("data:")) { None } else { base.join(u).ok().map(|a| a.as_str().replace('"', "%22")) };
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'*') => i = t[i + 2..].find("*/").map_or(b.len(), |e| i + e + 4),
            // Tırnağın içi yazıdır: gömülü resmin içinde geçen `url(` adres değildir. `@import "x.css"` ise adrestir
            b'"' | b'\'' => {
                let e = quoted(i);
                if t[kept..i].trim_end().ends_with("@import") {
                    if let Some(a) = t.get(i + 1..e).and_then(full) { o += &t[kept..i]; o += &format!("url(\"{a}\")"); kept = (e + 1).min(b.len()) }
                }
                i = e + 1;
            }
            b'\\' => i += 2,
            b'u' | b'U' if b.get(i..i + 4).is_some_and(|w| w.eq_ignore_ascii_case(b"url(")) && (i == 0 || !matches!(b[i - 1], b'-' | b'_' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9')) => {
                let mut a = i + 4;
                while b.get(a).is_some_and(u8::is_ascii_whitespace) { a += 1 }
                let (from, e, end) = match b.get(a) {
                    Some(b'"' | b'\'') => { let e = quoted(a); (a + 1, e, e + 1) }
                    _ => { let e = t[a.min(t.len())..].find(')').map_or(b.len(), |e| a + e); (a, e, e) }
                };
                // Tırnaksız adreste ayraç olmaz: `url(var(--x))` geçersizdir, olduğu gibi kalır
                if let Some(u) = t.get(from..e).filter(|u| from != a || !u.contains('(')).and_then(|u| full(u.trim())) { o += &t[kept..i + 4]; o += &format!("\"{u}\""); kept = end.min(b.len()); while b.get(kept).is_some_and(u8::is_ascii_whitespace) { kept += 1 } }
                i = end;
            }
            _ => i += 1,
        }
    }
    o + &t[kept.min(t.len())..]
}

pub fn data_url(s: &str) -> Option<Vec<u8>> {
    let (h, d) = s.strip_prefix("data:")?.split_once(',')?;
    if !h.trim_end().to_ascii_lowercase().ends_with(";base64") {
        return Some(net::unpercent(d).into_bytes());
    }
    let (mut o, mut acc, mut n) = (vec![], 0u32, 0);
    for b in net::unpercent(d).bytes() {
        let v = match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' => break, b if b.is_ascii_whitespace() => continue, _ => return None };
        acc = acc << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((acc >> n) as u8);
        }
    }
    Some(o)
}

fn decode_text(b: &[u8], ctype: &str) -> String {
    let named = net::mime_of(ctype).1.or_else(|| ctype.strip_prefix("charset=").map(String::from));
    let known = |n: &str| encoding_rs::Encoding::for_label(n.as_bytes());
    // Belgenin içinde yazan ad. Onu okuyabildiysek belge UTF-16 değildir
    let sniff = || {
        let h = String::from_utf8_lossy(&b[..b.len().min(4096)]).to_ascii_lowercase();
        h.split("charset").skip(1).find_map(|p| known(&p.trim_start_matches([' ', '=', '"', '\'']).chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect::<String>()))
            .map(|e| if e == encoding_rs::UTF_16LE || e == encoding_rs::UTF_16BE { encoding_rs::UTF_8 } else { e })
    };
    let e = named.and_then(|n| known(&n)).or_else(sniff).unwrap_or_else(|| if std::str::from_utf8(b).is_ok() { encoding_rs::UTF_8 } else { encoding_rs::WINDOWS_1254 });
    e.decode(b).0.into_owned()
}
/// Türü yazılmamış yanıt sayfa mı, düz yazı mı?
fn looks_html(s: &str) -> bool {
    let s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let top: String = s.chars().take(1024).collect::<String>().to_ascii_lowercase();
    s.starts_with('<') && s[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '!') || ["<!doctype html", "<html", "<head", "<body"].iter().any(|t| top.contains(t))
}

/// Resim adreslerini tam adrese çevirir
fn keyer(base: Url, own: bool) -> impl Fn(&str) -> Arc<str> {
    move |s: &str| {
        let s = s.trim();
        if s.starts_with("data:") || s.starts_with("blob:") && !own || s.starts_with("svg:") || s.starts_with("tuval:") || s.starts_with(LIVE) || s.starts_with(FILM) || s.starts_with(FRAME) { return s.into() }
        // İnternet sayfası programın iç adreslerini ya da dosyaları isteyemez
        base.join(s).ok().filter(|u| u.scheme().starts_with("http") && !own).map_or("".into(), |u| u.as_str().into())
    }
}

/// Büyük betiği sayfayı bekletmeden arkada derler; derlenmiş hâli önbellekte varsa derlemez
async fn forged(net: &net::Net, t: &str) -> Option<(String, Vec<u8>)> {
    if t.len() < ates::FORGE { return None }
    let (kept, t) = (net.kept.clone(), t.to_string());
    tokio::task::spawn_blocking(move || {
        let n = crate::onbellek::code_name(&t);
        if kept.holds(&n) { return None }
        let from = Instant::now();
        let b = ates::forge(&t)?;
        if crate::noisy() { eprintln!("arkada derlendi: {} KB, {} ms", t.len() >> 10, from.elapsed().as_millis()) }
        Some((n, b))
    }).await.ok()?
}

/// Geliştirici günlüğü (KIZIL_GUNLUK=2): sayfanın üst kutuları. Yazı ve adres içermez; tek çocuğuyla aynı yeri kaplayan sarmalayıcı atlanır
fn outline(d: &Dom, css: &Cascade, b: &layout::Bx, at: (f32, f32), deep: usize, left: &mut i32) {
    let (x, y) = if b.s.pos == Pos::Fixed { (b.x, b.y) } else { (at.0 + b.x, at.1 + b.y) };
    let same = b.kids.len() == 1 && (b.kids[0].w, b.kids[0].h) == (b.w, b.h);
    if let Some(n) = b.node.filter(|_| *left > 0 && (!same || b.s.pos != Pos::Static)) {
        *left -= 1;
        let Data::Elem { attrs: l, .. } = &d.nodes[n].data else { return };
        let class: String = l.iter().filter(|a| matches!(&*a.0, "class" | "id")).map(|a| format!(".{}", a.1)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(".").chars().take(90).collect();
        let more: Vec<&str> = l.iter().map(|a| &*a.0).filter(|a| !matches!(*a, "class" | "id" | "style" | "href" | "src")).take(6).collect();
        eprintln!("kutu {:1$}{2}{class} {more:?} {3:?} {4:?} {x:.0},{y:.0} {5:.0}x{6:.0}", "", deep, d.tag(n), b.s.pos, b.s.display, b.w, b.h);
        // Ekrana sabitlenmiş parça neden görünüyor? Yerini ve görünürlüğünü belirleyen kurallar
        if b.s.pos == Pos::Fixed {
            let of = ["display", "visibility", "opacity", "transform", "translate", "inset", "left", "right", "clip-path", "animation", "animation-name", "content-visibility", "z-index"];
            let l: Vec<String> = css.raw(d, n).iter().filter(|r| of.contains(&&*r.0)).map(|r| format!("{}:{}", r.0, r.1.chars().take(60).collect::<String>())).collect();
            eprintln!("kutu {:1$}  biçim {2}", "", deep, l.join("; "));
        }
    }
    if deep < 16 { for k in &b.kids { if *left > 0 { outline(d, css, k, (x, y), deep + !same as usize, left) } } }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn ctx() -> (Arc<Ctx>, &'static tokio::runtime::Runtime) {
        static C: OnceLock<(tokio::runtime::Runtime, Arc<Fonts>)> = OnceLock::new();
        let (rt, f) = C.get_or_init(|| (tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap(), Fonts::load()));
        (Arc::new(Ctx { net: Net::new("system"), fonts: f.clone(), rt: rt.handle().clone(), js: AtomicBool::new(true), shelf: Default::default(), kutu: std::env::var_os("KUTULU").is_some() }), rt)
    }
    /// Sayfayı işçide açar; (sahne, çöktü mü, süre)
    fn open(html: &str, w: f32) -> (Option<Arc<Scene>>, bool, Duration) {
        let (tx, rx) = channel();
        let p = start(ctx().0, false, move |e| drop(tx.send(e)));
        let t = Instant::now();
        p.send(Cmd::Size(w, 600.0, 1.0)).unwrap();
        // Bir internet sayfası gibi (kendi sayfamız değil)
        p.send(Cmd::Net(0, What::Page(Ok(Resp { url: Url::parse("https://deneme.test/a/").unwrap(), status: 200, head: HashMap::from([("content-type".into(), "text/html; charset=utf-8".into())]), body: html.as_bytes().to_vec(), file: None }), Url::parse("https://deneme.test/").unwrap()))).unwrap();
        while let Ok(e) = rx.recv_timeout(Duration::from_secs(25)) {
            match e {
                Ev::Scene(s) => return (Some(s), false, t.elapsed()),
                Ev::Crash => return (None, true, t.elapsed()),
                _ => {}
            }
        }
        (None, false, t.elapsed())
    }
    fn at(s: &Scene, t: &str) -> (f32, f32) {
        s.list.items.iter().find_map(|i| if let It::Text { x, base, text, .. } = i { text.contains(t).then_some((*x, *base)) } else { None }).unwrap_or_else(|| panic!("{t} yok"))
    }

    #[test]
    fn hostile_pages() {
        let n = |s: &str, k: usize| s.repeat(k);
        let cases = [
            ("iç içe flex", format!("<style>div{{display:flex;flex-direction:column;padding:1px}}</style>{}x", n("<div>", 210))),
            ("iç içe flex satır", format!("<style>div{{display:flex}}</style>{}x", n("<div><b>a</b>", 210))),
            ("iç içe grid", format!("<style>div{{display:grid;grid-template-columns:1fr 1fr}}</style>{}x", n("<div>", 210))),
            ("iç içe tablo", format!("{}x", n("<table><tr><td>", 80))),
            ("iç içe float", format!("<style>div{{float:left}}</style>{}x", n("<div>a", 210))),
            ("satır içi blok", format!("<style>span{{display:inline-block}}</style>{}x", n("<span>a", 210))),
            ("dev kolon", "<table><tr><td colspan=999999999 rowspan=99999999>a<td>b</table><div style='display:grid;grid-template-columns:repeat(99999999,1px);grid-auto-rows:0'><p style='grid-column:99999999/-99999999;grid-row:999999999'>x</div>".into()),
            ("dev sayılar", "<div style='width:1e38px;height:1e38px;margin:-1e38px;font-size:1e30px;border:1e30px solid;border-radius:1e30px;box-shadow:0 0 1e30px 1e30px red'>x</div><p style='font-size:0;line-height:-5;letter-spacing:-1e9px'>y<p style='width:calc(1px/0);height:calc(100%*1e39)'>z".into()),
            ("css var döngüsü", "<style>:root{--a:var(--b);--b:var(--a);--c:var(--c) var(--c)}p{color:var(--a);width:var(--c)}</style><p>x".into()),
            ("css var patlaması", format!("<style>:root{{--v0:aaaaaaaaaa;{}}}p{{width:var(--v40)}}</style><p>x", (1..=40).map(|i| format!("--v{i}:var(--v{0}) var(--v{0});", i - 1)).collect::<String>())),
            ("bozuk css", "<style>@media (((((((((((((((((((((((((a{b:c}}}}}}}} @import url( ; p{color:rgb(1,,,);background:url(;} :not(:not(:not(:is(a,b{</style><p>x".into()),
            ("derin seçici", format!("<style>{}{{color:red}}</style><p>x", ":not(".repeat(3000))),
            ("çok öğe", n("<p class=a>merhaba <b>dünya</b> <i>x</i></p>", 20_000)),
            ("uzun kelime", format!("<div style='width:50px;word-break:break-all'>{}</div>", n("a", 200_000))),
            ("bozuk svg", format!("<svg width=9e9 height=9e9 viewBox='0 0 0 0'><use href='#a'/><g id=a><use href='#a'/></g>{}</svg><p>x", n("<g>", 3000))),
            ("arka plan tekrarı", "<div style='width:5000px;height:5000px;background:url(data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7)'></div>x".into()),
            ("bozuk yazı", "<p>\u{0}\u{ffff}\u{202e}\u{10ffff}👨‍👩‍👧‍👦 e\u{301}\u{301}\u{301} مرحبا שלום 你好".into()),
            ("details", n("<details open><summary>", 200)),
            ("çok gölge", format!("<div style='text-shadow:{}0 0 60px red'>{}</div>", n("0 0 60px red,", 7), n("<p>merhaba dünya merhaba dünya merhaba dünya merhaba dünya</p>", 500))),
            ("çok çizgi", format!("<style>p{{border:1px dotted;border-radius:9px;margin:0;line-height:3px}}</style>{}", n("<p>a</p>", 500))),
            ("negatif", "<div style='display:flex;gap:-50px;width:-5px'><p style='flex:-1 -1 -50px;margin:-9999px'>x</div><div style='display:grid;gap:-9px;grid-template-columns:-5px minmax(-1px,-9fr)'><p>y</div>".into()),
        ];
        for (name, html) in cases {
            let (s, crash, t) = open(&html, 900.0);
            assert!(!crash, "{name}: çöktü");
            assert!(s.is_some(), "{name}: sonuç yok ({t:?})");
            assert!(t < Duration::from_secs(12), "{name}: çok yavaş ({t:?})");
            let s = s.unwrap();
            assert!(s.h.is_finite() && s.w.is_finite(), "{name}: boy sonsuz");
            // Çizim de sınırlı sürede biter
            let mut c = paint::Canvas::new(900, 600);
            let d = Instant::now();
            c.draw(&s.list.items, &mut Shaper::new(ctx().0.fonts.clone()), &s.pics, 1.0, 0.0, 0.0);
            assert!(d.elapsed() < Duration::from_secs(3), "{name}: çizim yavaş ({:?})", d.elapsed());
            eprintln!("{name}: {t:?} çizim {:?}", d.elapsed());
        }
    }

    #[test]
    fn fuzz() {
        // Rastgele bozulmuş sayfalar: hiçbiri işçiyi düşürmemeli
        let seed = "<!doctype html><style>.a{display:flex;gap:4px}.b{float:left;width:30%}@media(max-width:900px){.c{display:grid;grid-template:\"x y\" 1fr/auto 2fr}}td{border:1px solid}</style><div class=a><p class=b>bir<span class=c>iki</span></p><table><tr><td rowspan=2>1<td>2<tr><td>3</table><ul><li>a<li>b</ul><form><input value=x><select><option>q</select><textarea>t</textarea></form><svg viewBox='0 0 9 9'><path d='M0 0L9 9'/></svg><details><summary>s</summary>i</details></div><img src=x alt=y>";
        let mut r = 0x9E3779B97F4A7C15u64;
        let mut rnd = |n: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % n as u64) as usize };
        let bits = ["<", ">", "\"", "{", "}", "(", ")", ";", ":", "</div>", "<td>", "<table>", "<li>", "position:absolute;", "display:grid;", "100%", "-1", "calc(", "var(--x)", "<select>", "<svg>", "\u{0}", "é", "<!--", "]]>", "&#x;", "width:"];
        for k in 0..150 {
            let mut s: Vec<char> = seed.chars().collect();
            for _ in 0..1 + rnd(12) {
                let i = rnd(s.len());
                match rnd(3) { 0 => { s.remove(i); } 1 => { let b: Vec<char> = bits[rnd(bits.len())].chars().collect(); s.splice(i..i, b); } _ => { let e = (i + rnd(60)).min(s.len()); s.drain(i..e); } }
                if s.is_empty() { s.push('x') }
            }
            let h: String = s.into_iter().collect();
            let (sc, crash, _) = open(&h, 200.0 + 10.0 * k as f32);
            assert!(!crash && sc.is_some(), "{h}");
        }
    }

    #[test]
    fn layout_numbers() {
        // Bilinen yerleşimlerin sayısal sonucu
        let s = open("<body style='margin:0;font:16px Arial'><div style='display:flex;width:600px'><p style='flex:1;margin:0'>A1</p><p style='flex:2;margin:0'>B1</p></div><div style='display:grid;grid-template-columns:100px 1fr 2fr;gap:20px;width:460px'><b>C1</b><b>C2</b><b>C3</b></div><table style='border-spacing:0;width:300px'><tr><td style='padding:0;width:100px'>D1<td style='padding:0'>D2</table><div style='position:relative;margin-left:50px'><i style='position:absolute;left:10px;top:0'>E1</i></div><div style='width:200px;margin:0 auto;padding-left:5px'>F1</div><p style='margin:30px 0'>G1</p><p style='margin:20px 0'>H1</p><div style='float:right;width:100px'>I1</div>", 800.0).0.unwrap();
        for (t, x) in [("A1", 0.0), ("B1", 200.0), ("C1", 0.0), ("C2", 120.0), ("C3", 246.67), ("D2", 100.0), ("E1", 60.0), ("F1", 302.5), ("I1", 700.0)] {
            assert!((at(&s, t).0 - x).abs() < 1.0, "{t}: {} beklenen {x}", at(&s, t).0);
        }
        // Kenar boşlukları birleşir: büyüğü geçerli
        let d = at(&s, "H1").1 - at(&s, "G1").1;
        assert!((47.0..50.0).contains(&d), "{d}");
    }

    /// Küçük bir sunucu: yol → (başlıklar, gövde). Gelen isteklerin tamamını kaydeder.
    pub fn serve(f: impl Fn(&str) -> (String, String) + Send + Sync + 'static) -> (u16, Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let log: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        let (g, f) = (log.clone(), Arc::new(f));
        std::thread::spawn(move || for c in l.incoming() {
            let (Ok(mut c), g, f) = (c, g.clone(), f.clone()) else { continue };
            std::thread::spawn(move || {
                let mut b = vec![0; 65536];
                let n = c.read(&mut b).unwrap_or(0);
                let q = String::from_utf8_lossy(&b[..n]).into_owned();
                let path = q.split(' ').nth(1).unwrap_or("/").to_string();
                g.lock().unwrap().push(q);
                let (h, body) = f(&path);
                let _ = write!(c, "HTTP/1.1 200 OK\r\n{h}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        });
        (p, log)
    }
    /// Dosya kutusu: seçilenler betiğe ve forma ulaşır, kutu boşaltılabilir, betik kendi dosyasını koyabilir
    #[test]
    fn uploads() {
        let page = r#"<form id=f enctype=multipart/form-data method=post><input name=ad value=ali><input type=file id=d name=d accept=".txt,image/*" multiple></form><p id=o></p><script>
            const d = document.getElementById('d'), o = document.getElementById('o'), say = (t) => { o.textContent += t + ' '; };
            say([d.files.length, d.value === '', d.files instanceof FileList, Array.isArray(d.files)].join());
            let n = 0;
            d.addEventListener('input', () => n++);
            d.onchange = async () => {
                const l = d.files, x = l[0];
                say([n, l.length, l === d.files, x.name, x.type, x.size, x.lastModified, x instanceof File, l.item(1).name, d.value].join());
                say(await x.text());
                const f = new FormData(document.getElementById('f'));
                say([f.getAll('d').length, f.get('d') instanceof File, f.get('ad')].join());
                f.append('e', new Blob(['zz']), 'ek.bin'); say(f.get('e').name + f.get('e').size);
                d.value = ''; say([d.files.length, d.value === ''].join());
                if (typeof DataTransfer === 'function') { const t = new DataTransfer(); t.items.add(new File(['abc'], 'k.txt')); d.files = t.files; } say([d.files.length, d.files[0]?.name, d.value].join());
                say('bitti');
            };
        </script>"#;
        let (t, o) = play("https://a.test/", &[], page, &["Dosyaları seç"], "bitti", 20);
        assert!(o.contains(&"seç .txt,image/* true".to_string()), "{t} {o:?}");
        for w in ["0,true,true,false", "1,2,true,a.txt,text/plain,7,5,true,b.txt,C:\\fakepath\\a.txt", "merhaba 2,true,ali ek.bin2 0,true "] { assert!(t.contains(w), "{w}\n{t}") }
        let own = r"1,k.txt,C:\fakepath\k.txt bitti";
        assert!((t.contains(own) || std::env::var_os("KUTULU").is_none()) && !o.iter().any(|x| x.starts_with("gerek")), "{t} {o:?}");
    }
    #[test]
    fn multipart_body() {
        let d = [Doc { name: "a\"\r\nx.txt".into(), kind: String::new(), time: 0.0, data: vec![0, 255] }];
        let q = [("ad".to_string(), "a\nb".to_string()), ("d".into(), String::new()), ("e".into(), String::new())];
        let (b, t) = multipart(&q, &[(1, &d), (2, &[])]);
        let e = t.strip_prefix("multipart/form-data; boundary=").unwrap();
        let mut w = format!("--{e}\r\nContent-Disposition: form-data; name=\"ad\"\r\n\r\na\r\nb\r\n--{e}\r\nContent-Disposition: form-data; name=\"d\"; filename=\"a%22%0D%0Ax.txt\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
        w.extend([0, 255]);
        w.extend(format!("\r\n--{e}\r\nContent-Disposition: form-data; name=\"e\"; filename=\"\"\r\nContent-Type: application/octet-stream\r\n\r\n\r\n--{e}--\r\n").into_bytes());
        assert_eq!(b, w, "{}", String::from_utf8_lossy(&b));
    }
    /// Sayfayı betikleriyle açar; `until` görünene ya da süre dolana kadar bekler. (son sahnenin metni, öteki olaylar)
    fn play(addr: &str, head: &[(&str, &str)], html: &str, clicks: &[&str], until: &str, secs: u64) -> (String, Vec<String>) { play_in(ctx().0, addr, head, html, clicks, until, secs) }
    pub fn play_in(ctx: Arc<Ctx>, addr: &str, head: &[(&str, &str)], html: &str, clicks: &[&str], until: &str, secs: u64) -> (String, Vec<String>) {
        let (tx, rx) = channel();
        let p = start(ctx, false, move |e| drop(tx.send(e)));
        p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
        let mut h: HashMap<String, String> = head.iter().map(|x| (x.0.into(), x.1.into())).collect();
        h.insert("content-type".into(), "text/html; charset=utf-8".into());
        p.send(Cmd::Net(0, What::Page(Ok(Resp { url: Url::parse(addr).unwrap(), status: 200, head: h, body: html.as_bytes().to_vec(), file: None }), Url::parse(addr).unwrap()))).unwrap();
        let (mut last, mut other, mut clicks) = (String::new(), vec![], clicks.iter());
        let end = Instant::now() + Duration::from_secs(secs);
        let mut next = clicks.next();
        let mut scene: Option<Arc<Scene>> = None;
        while Instant::now() < end {
            let e = rx.recv_timeout(Duration::from_millis(400));
            if let (Err(_), Some(s), Some(c)) = (&e, &scene, next) {
                // "@yazı": fare yazının üstüne gelir, tıklamaz
                let word = c.trim_start_matches('@');
                if let Some((x, y)) = s.list.fixed.iter().chain(&s.list.items).find_map(|i| if let It::Text { x, base, text, .. } = i { text.contains(word).then_some((*x + 2.0, *base - 3.0)) } else { None }) {
                    let node = s.list.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1);
                    p.send(if word != *c { Cmd::Hover(x, y) } else { Cmd::Click { node, x, y, new: false } }).unwrap();
                    next = clicks.next();
                }
            }
            let Ok(e) = e else { continue };
            match e {
                Ev::Scene(s) => {
                    last = s.list.items.iter().chain(&s.list.fixed).filter_map(|i| if let It::Text { text, .. } = i { Some(text.to_string()) } else { None }).collect::<Vec<_>>().join(" ");
                    scene = Some(s);
                    if next.is_none() && !until.is_empty() && last.contains(until) { break }
                }
                Ev::Need(w, must) => { if !must { other.push(format!("öneri {w}")); continue } other.push(format!("gerek {w}")); if until == "gerek" { break } }
                Ev::Open(r, n) => { other.push(format!("aç {} {n}", r.url)); if until == "aç" { break } }
                Ev::Moved(u, n) => other.push(format!("adres {u} {n}")),
                Ev::Hop(d) => { other.push(format!("geç {d}")); p.send(Cmd::Pop(Url::parse(addr).unwrap(), d)).unwrap() }
                Ev::Title(t) => other.push(format!("başlık {t}")),
                Ev::Say(t) => other.push(format!("ileti {t}")),
                Ev::Keep { name, data } => other.push(format!("dosya {name} {data:?}")),
                Ev::Pick { node, accept, multi } => {
                    other.push(format!("seç {accept} {multi}"));
                    let d = |n: &str| Doc { name: n.into(), kind: "text/plain".into(), time: 5.0, data: b"merhaba".to_vec() };
                    p.send(Cmd::Files(node, vec![d("a.txt"), d("b.txt")])).unwrap();
                }
                Ev::Crash => { other.push("ÇÖKTÜ".into()); break }
                _ => {}
            }
        }
        (last, other)
    }

    /// 3B simülasyon KızılFire'da çizilir; WebGL açılamayan bilgisayarda beklemeden öbür motora geçer
    #[test]
    fn three_d() {
        let page = |three: &str| format!("<p id=o>.</p><canvas id=c width=40 height=30></canvas><script>{three}const g=c.getContext('webgl');if(!g)o.textContent='sonuç yok';else{{\
            g.clearColor(1,.5,0,1);g.enable(g.SCISSOR_TEST);g.scissor(0,0,20,30);g.clear(g.COLOR_BUFFER_BIT);const k=document.createElement('canvas').getContext('2d');k.drawImage(c,0,0);\
            o.textContent='sonuç '+[k.getImageData(10,10,1,1).data,k.getImageData(30,10,1,1).data,g.getError()].join(' ')}}</script>");
        let u = "https://phet.colorado.edu/sims/html/deneme/latest/deneme_tr.html";
        let (t, l) = play(u, &[], &page("window.THREE={REVISION:'125'};"), &[], "sonuç", 20);
        if t.contains("yok") { assert!(l.contains(&"gerek Sayfada 3B çizim var".to_string()), "{l:?}") } else { assert_eq!((t.as_str(), l.iter().any(|x| x.starts_with("gerek"))), ("sonuç 255,128,0,255 0,0,0,0 0", false), "{l:?}") }
        // Üç boyutlu kitaplığı olmayan sayfa yalnızca desteklemediğimizi öğrenir
        let (t, l) = play(u, &[], &page(""), &[], "sonuç", 20);
        assert!(t == "sonuç yok" && !l.iter().any(|x| x.starts_with("gerek")), "{t} {l:?}");
    }

    /// Yakalanmayan hata sayfaya bildirilir; açılırken hata verip takılan simülasyon öbür motora geçer
    #[test]
    fn errors_reach_the_page() {
        let html = "<p id=o></p><script>let l=[];const w=t=>{l.push(t);if(l.length>5)setTimeout(()=>o.textContent=l.join(' '))};onerror=(m,u,y,x,e)=>{w('A'+m+(y>0&&x>0)+(e instanceof Error));return true};\
            addEventListener('error',e=>w('B'+e.message));addEventListener('unhandledrejection',e=>{w('C'+e.reason+(e.promise instanceof Promise))});</script>\
            <script>null.x</script><script>setTimeout(()=>{throw Error('iki')});Promise.reject(3);Promise.reject(4).catch(()=>w('D'))</script>";
        let (t, _) = play("https://phet.colorado.edu/deneme", &[], html, &[], "A", 10);
        for x in ["AUncaught TypeError: Cannot read properties of null (reading 'x')truetrue", "BUncaught TypeError", "AUncaught Error: ikitruetrue", "C3true", "D"] { assert!(t.contains(x), "{x}: {t}") }
        assert!(!t.contains("C4"), "{t}");
        let now = Instant::now();
        let (_, l) = play("https://phet.colorado.edu/sims/html/deneme/latest/deneme_tr.html", &[], "<p>.</p><script>null.x</script>", &[], "gerek", 20);
        assert!(l.contains(&"gerek Simülasyon açılamadı".to_string()) && now.elapsed().as_secs() < 14, "{l:?}");
    }

    /// Kopyalanan belge parçasının çocukları üstlerini bilir: lit-html sayfaya koyacağı öğeleri böyle bulur
    #[test]
    fn copied_fragments() {
        let html = "<p id=o></p><template id=t><b>x<!--m--></b><i></i></template><script>const f=document.importNode(t.content,true),g=t.content.cloneNode(true),w=document.createTreeWalker(f,129);let n,c=0;while(n=w.nextNode())c+=n.parentNode?1:0;\
            o.textContent=['A',f.firstChild.parentNode===f,f.lastChild.previousSibling===f.firstChild,g.firstChild.parentNode===g,c,f.firstChild.getRootNode()===f].join(' ')</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "A", 10); assert!(t.contains("A true true true 3 true"), "{u}: {t} {l:?}") }
    }

    /// Boş yazının genişliği eksi sıfır değildir: PhET yazıyı sığdırırken ona böler
    #[test]
    fn empty_text_width() {
        let html = "<p id=o></p><svg><text id=t></text></svg><div id=d style='width:0'></div><script>const x=document.createElement('canvas').getContext('2d');x.font='14px Arial';\
            const l=[x.measureText('').width,d.getBoundingClientRect().width];if(t.getComputedTextLength)l.push(t.getComputedTextLength(),t.getBBox().width);o.textContent='A '+l.map(v=>1/v).join(' ')</script>";
        for (u, n) in [("https://phet.colorado.edu/deneme", 4), ("https://deneme.test/", 2)] { let (t, l) = play(u, &[], html, &[], "A", 10); assert!(t.matches(" Infinity").count() >= n && !t.contains('-'), "{u}: {t} {l:?}") }
    }

    /// Ölçüler büyütmeden etkilenmez, sıfırdan büyüyen öğe görünür, ::before ölçüye katılmaz; sayfa öğelere `$` adını takabilir (Polymer)
    #[test]
    fn scaled_elements() {
        let html = "<style>body{margin:0}div{width:200px;height:50px;transform-origin:0 0}#b{transform:scale(0)}#c{position:relative}#c::before{content:'';position:absolute;left:0;bottom:-9px;width:300px;height:9px;background:red}</style>\
            <div id=a style='transform:scale(.5)'></div><div id=b>Buyudu</div><div id=c></div><p id=o></p><script>const m=e=>{const r=e.getBoundingClientRect();return [r.width,r.height,e.offsetWidth,e.clientHeight].join('/')};\
            let s=m(a)+' '+m(b)+' '+m(c);b.style.transform='scale(.5)';s+=' '+m(b);a.$={x:1};a.$s=2;const f=document.createDocumentFragment();f.$={y:3};class K extends HTMLElement{constructor(){super();this.$={z:4};this.$n=5}}customElements.define('k-k',K);\
            const k=document.createElement('k-k');document.body.append(k);s+=' '+[a.$.x,a.$s,f.$.y,k.$.z,k.$n,a.id,k.isConnected].join();o.textContent='Olcu '+s</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Olcu", 10);
            assert!(t.contains("Olcu 100/25/200/50 0/0/200/50 200/50/200/50 100/25/200/50 1,2,3,4,5,a,true") && t.contains("Buyudu"), "{u}: {t} {l:?}");
        }
    }

    /// Öğelerini tek tek değiştirip ölçen betik her seferinde doğru sonucu alır
    #[test]
    fn many_measures() {
        let html = "<div id=d></div><p id=o></p><script>let n=0;for(let i=1;i<=60;i++){d.style.width=i+'px';n+=d.offsetWidth===i}o.textContent='Olcu '+n</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Olcu", 10); assert!(t.contains("Olcu 60"), "{u}: {t} {l:?}") }
    }

    /// Listeler canlıdır; formun ve seçim kutusunun alanlarına, tablonun satırlarına eski yollarla da ulaşılır; aralık (Range) keser ve kopyalar
    #[test]
    fn live_lists() {
        let html = "<div id=a><i class=q>1</i><i class=q>2</i><i class=q>3</i></div><form id=f><input name=ad value=ali><input type=radio name=r value=1><input type=radio name=r value=2 checked></form><select id=s><option value=1>bir<option value=2 selected>iki</select>            <table id=t><tr><td>1<td>2<tr><td>3</table><p id=m>Merhaba <b>kalin <i>egik</i> son</b> dunya</p><p id=o></p><script>const L=[],w=(...x)=>L.push(x.join(' '));            let n=0;const c=document.getElementsByClassName('q'),k=a.children;while(c.length&&n<20){c[0].classList.remove('q');n++}w(n,k===a.children,k.length);while(k.length&&n<20){k[0].remove();n++}w(n,Array.isArray(k),k.map);            w(f.ad.value,f.elements.r.value,f.elements[1].value,f.length,document.forms.f===f,'ad' in f.elements);s.options[s.options.length]=new Option('uc','3');s.options[1]=null;w(s.length,s.value,s[1].text);s.length=0;w(s.length,s.value==='');            w(t.rows.length,t.tBodies.length,t.rows[1].parentNode.localName,t.rows[0].cells[1].cellIndex);t.insertRow(0).insertCell().textContent='0';w(t.rows[0].textContent,t.tBodies[0].rows.length);t.innerHTML='<tr><td>x</td></tr>';w(t.innerHTML);            const g=document.createRange(),b=m.querySelector('b');g.setStart(m.firstChild,3);g.setEnd(b.firstChild,4);w(g.toString(),g.commonAncestorContainer.id);const h=g.extractContents();w(h.childNodes.length,m.innerHTML,g.collapsed);            w(b.classList[0],typeof b.style.MozAppearance,'opacity' in b.style,document.all===undefined);o.textContent='Liste '+L.join(', ')</script>";
        let want = "Liste 3 true 3, 6 false , ali 2 1 3 true true, 2 1 uc, 0 true, 2 1 tbody 1, 0 3, <tbody><tr><td>x</td></tr></tbody>, haba kali m, 2 Mer<b>n <i>egik</i> son</b> dunya true, undefined true false";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Liste", 10);
            let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(t.replace(" ,", ",").contains(&want.replace(" ,", ",")), "{u}: {t} {l:?}");
        }
    }

    /// Sayfanın boyu betik sorar sormaz doğrudur; gövdenin kaydırması sayfanındır, <html> kaydırmayı kapattıysa gövdenin kendisinindir
    #[test]
    fn page_height() {
        let html = "<style>body{margin:0}</style><div id=k></div><p id=o></p><script>const k=document.getElementById('k'),L=[],h=document.documentElement,w=()=>{L.push(h.scrollHeight);scrollTo(0,9e5);L.push(scrollY);scrollTo(0,0)};            k.innerHTML='<div style=\"height:2000px\"></div>';w();document.body.style.overflowY='scroll';k.innerHTML='<div style=\"position:absolute;top:0;height:3000px;width:9px\"></div>';w();            h.style.cssText='height:100%;overflow:hidden';document.body.style.cssText='height:100%;overflow-y:auto';k.innerHTML='<div style=\"height:2500px\"></div>';document.body.scrollTop=700;L.push(h.scrollHeight,document.body.scrollHeight>=2500,document.body.scrollTop);            h.style.cssText=document.body.style.cssText=k.innerHTML='';o.textContent='Boy '+L.join(' ')</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Boy", 10); assert!(t.contains("Boy 2016 1416 3000 2400 600 true 700"), "{u}: {t} {l:?}") }
    }

    /// `rem`, sayfanın kendi <html> yazı boyudur; canlandırma süresi dolunca haberini verir ve istenen son hâli bırakır
    #[test]
    fn rem_and_animations() {
        let html = "<style>html{font-size:62.5%}body{margin:0}#k{font:1.6rem/2.4rem serif;width:20rem}</style><div id=k>a</div><p id=o></p><script>const L=[],w=(...a)=>L.push(a.join(' ')),s=getComputedStyle(k);w(s.fontSize,s.lineHeight,k.offsetHeight,k.offsetWidth);\
            const a=k.animate([{opacity:0},{opacity:.5}],{duration:40,fill:'forwards'});w(a.playState,k.getAnimations().length);a.onfinish=()=>w('bitti',a.playState,s.opacity+k.style.opacity);const b=new Animation(new KeyframeEffect(k,{opacity:[0,1]},9e6),document.timeline);b.finished.catch(e=>w(e.name));b.play();b.cancel();\
            setTimeout(()=>{w(document.getAnimations().length);o.textContent='Rem '+L.join(', ')},200)</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Rem", 10); assert!(t.split_whitespace().collect::<Vec<_>>().join(" ").contains("Rem 16px 24px 24 200, running 1, AbortError, bitti finished 0.5, 0"), "{u}: {t} {l:?}") }
    }

    /// Geçişlerin ve canlandırmaların ara değerleri, olayları ve bitince kalan biçim
    #[test]
    fn movements() {
        let html = "<style>.x{width:50px;height:50px;animation:1s linear -.3s paused both}@keyframes a{to{transform:rotate(360deg)}}@keyframes b{from{opacity:0;transform:translateY(20px)}}@keyframes c{from{width:10px}50%{width:40%}}\
            #m{position:relative;left:0;transition:left .1s linear,opacity 9s}#m.on{left:100px;opacity:0}#f{opacity:0;animation:b .05s forwards}#h{display:none;animation:a 1s infinite}</style><div style=width:200px><div class=x style=animation-name:a></div><div class=x style=animation-name:b></div><div class=x style=animation-name:c></div></div><div id=m>m</div><div id=f>f</div><div id=h></div><p id=o></p>\
            <script>const L=[],w=(...a)=>L.push(a.join(' ')),g=getComputedStyle;for(const e of document.querySelectorAll('.x')){const s=g(e);w(s.transform,s.opacity,s.width)}\
            for(const t of ['transitionend','animationend'])document.addEventListener(t,e=>w(t,e.target.id,e.propertyName||e.animationName));\
            const p=m.animate({width:['0px','100px']},1000);p.pause();p.currentTime=250;w(g(m).width);p.cancel();w(g(m).width!=='25px');\
            setTimeout(()=>{m.className='on';w(g(m).left,g(m).transitionDuration);setTimeout(()=>{w(g(m).left,+g(m).opacity>.9,g(f).opacity);o.textContent='Son '+L.join(', ')},400)},300)</script>";
        let (t, l) = play("https://deneme.test/", &[], html, &[], "Son", 10);
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(t.contains("matrix(-0.309017, 0.951056, -0.951056, -0.309017, 0, 0) 1 50px, matrix(1, 0, 0, 1, 0, 14) 0.3 50px, none 1 52px, 25px, true,"), "{t} {l:?}");
        assert!(t.contains("animationend f b, 0px 0.1s, 9s, transitionend m left, 100px true 0"), "{t} {l:?}");
    }
    /// Satır içi öğelerin iki yanındaki boşluk da kutunun genişliğine girer (yoksa yazı alta kayar); esnek kutunun çocuğu betiğe blok görünür
    #[test]
    fn inline_sides() {
        let html = "<style>body{font:12px/18px serif}.f{display:flex;flex-wrap:wrap}#b:before{content:'•';margin:0 4px}i{margin:0 6px;padding:0 5px}</style><div class=f><span id=a>3,2 Mn</span><span id=b>7 yıl önce</span><span id=c>bir<i>iki üç</i>dört beş</span></div><p id=o></p>\
            <script>const s=getComputedStyle(b);o.textContent=['Kenar',b.offsetHeight,c.offsetHeight,s.display,parseFloat(s.width)>20,s.whiteSpace].join(' ')</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Kenar", 10); assert!(t.contains("Kenar 18 18 block true normal"), "{u}: {t} {l:?}") }
    }

    #[test]
    fn inline_style_cache() {
        // Stil nesnesi çözümlenmiş halini saklar; öznitelik başka yoldan değişince yeniden okumalı
        let html = "<div id=a></div><p id=o></p><script>const s=a.style,L=[];s.color='red';s.width=' 5px ';L.push(s.color,s.width);a.setAttribute('style','color: blue');L.push(s.color,s.width||'yok');s.margin='1px; padding: 2px';L.push(s.padding);s.color='';let n=0;for(const k of s){n++;const v=s.getPropertyValue(k);s.removeProperty(k);s.setProperty(k,v);if(n>9)break}L.push(n);o.textContent=L.join(',')+'|'+a.getAttribute('style')</script>";
        let (t, l) = play("https://deneme.test/", &[], html, &[], "|", 10);
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(t.contains("red,5px,blue,yok,2px,2|margin: 1px; padding: 2px;"), "{t} {l:?}");
    }

    #[test]
    fn child_lists_stay_live() {
        // `children` ve `childNodes` çocuk listesi değişmedikçe yeniden kurulmaz; değiştiği her yolda güncel olmalı
        let html = "<div id=a><i>1</i></div><div id=b></div><p id=o></p><script>const c=a.children,n=a.childNodes,L=[],s=()=>L.push([...c].map(x=>x.textContent).join('')+'/'+n.length+'/'+a.childElementCount+'/'+b.children.length);\
            s();a.append(document.createElement('b'),'x');c[1].textContent='2';s();b.appendChild(c[0]);s();a.insertBefore(b.firstChild,a.firstChild);s();a.innerHTML='<u>7</u><u>8</u>';s();a.textContent='t';s();\
            a.replaceChildren(c[0]||document.createElement('s'));a.firstChild.remove();s();o.textContent='Canli '+L.join(' ')+' '+(a.childNodes===n)</script>";
        let (t, l) = play("https://deneme.test/", &[], html, &[], "Canli", 10);
        assert!(t.contains("Canli 1/1/1/0 12/3/2/0 2/2/1/1 12/3/2/0 78/2/2/0 /1/0/0 /0/0/0 true"), "{t} {l:?}");
    }

    /// Sitelerin alışkanlıkları: ISO dışı tarihler, Türkçe sıralama, `new` yazılmadan Intl, yazıcıyı öğenin sınıfında arama, görünen yazı, küsuratlı sütunlar
    #[test]
    fn site_habits() {
        let html = "<!doctype html><style>#f{display:flex;flex-wrap:wrap;width:300.75px}#f>div>div{width:100.25px;height:20px}</style><div id=a>Bir <b>iki</b><script>var x=1</script><p>Üç</p>dört<br>beş<ul><li>altı<li>yedi</ul><span hidden>gizli</span></div>\
            <select id=s><option value=1>a<option value=2>b</select><div id=f><div><div></div></div><div><div></div></div><div><div></div></div></div><p id=o></p>\
            <script>const L=[],w=(...a)=>L.push(a.join(' '));w(Date.parse('2026-12-09T12:34:56.123456Z'),Date.parse('2026-12-09T12:34:56+0300'),+new Date('Wed Dec 09 2026 12:34:56 GMT+0300 (GMT+03:00)'),isNaN(Date.parse('foo')),new Date('2026-12-09 12:34').getMinutes());\
            w(['z','ç','c','ı','i','ş','s'].sort((a,b)=>a.localeCompare(b,'tr')).join(''),Intl.NumberFormat('tr-TR').format(1234.5),Intl.DateTimeFormat() instanceof Intl.DateTimeFormat);\
            Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set.call(s,'2');w(s.selectedIndex,document.doctype instanceof DocumentType,f.offsetHeight);w(JSON.stringify(a.innerText));\
            w(['10','9','_x','-y','Âdem','adem','İzmir','Irmak','ışık','incir','a','á','B','b'].sort((a,b)=>a.localeCompare(b,'tr')).join(' '));w(['d10','d9','D2'].sort(new Intl.Collator('tr',{numeric:true}).compare).join(' '),'a'.localeCompare('Á','tr',{sensitivity:'base'}));\
            const p={d:new Date(5),m:new Map([[1,{b:2}]]),t:new Uint8Array([1,2]),u:undefined};p.ben=p;const q=structuredClone(p);w(q!==p,q.d.getTime(),q.m.get(1).b,q.t[1],'u' in q,q.ben===q);w('IĞDIR İğne'.toLocaleLowerCase('tr'),'ığdır izmir'.toLocaleUpperCase('tr-TR'),'INPUT'.toLocaleLowerCase('en'));w(new XMLSerializer().serializeToString(document.createElementNS('http://www.w3.org/2000/svg','svg')));o.textContent='Huy '+L.join(', ')</script>";
        let want = "Huy 1796819696123 1796808896000 1796808896000 true 34, cçıisşz 1.234,5 true, 1 true 20, \"Bir iki\\n\\nÜç\\n\\ndört\\nbeş\\naltı\\nyedi\", _x -y 10 9 a á adem Âdem b B Irmak ışık incir İzmir, D2 d9 d10 0, true 5 2 2 true true, ığdır iğne IĞDIR İZMİR input, <svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Huy", 10); assert!(t.split_whitespace().collect::<Vec<_>>().join(" ").contains(want), "{u}: {t} {l:?}") }
        // Sesli okumayı sormadan kullanan sayfa: konuşan ses yok ama betik kırılmaz
        let (t, l) = play("https://deneme.test/", &[], "<p id=o></p><script>speechSynthesis.cancel();const u=new SpeechSynthesisUtterance('a');u.onerror=e=>o.textContent='Ses '+e.error+' '+speechSynthesis.getVoices().length+u.text;speechSynthesis.speak(u)</script>", &[], "Ses", 10);
        assert!(t.contains("Ses synthesis-unavailable 0a"), "{t} {l:?}");
    }

    /// CSS'in yerleşim ve sıra kuralları, Chrome'un verdiği sonuçlarla: katman bağlamları, konumlu öğeyi kesmeyen kutular,
    /// küçülen sütunlar, ızgaranın bulunan ölçüleri, `srcset` ve `<picture>`, yüzdeyle sınırlanan resim, bilinen özellik adları
    #[test]
    fn css_rules() {
        let html = r#"<!DOCTYPE html><style>body{margin:0;font:16px serif}.w{position:relative;height:60px;width:300px;overflow:hidden}.r{position:absolute;inset:0;background:red}.t{position:relative}.u{position:relative;z-index:2;height:20px;width:80px}#esn{display:flex;width:100px}#esn>i{display:block;height:5px}#iz{display:grid;grid-template-columns:50px 1fr minmax(20px,2fr) fit-content(40px);column-gap:10px;width:300px;grid-template-rows:12px auto}</style><div class=w><div class=t><div class=u id=ust>x</div></div><div class=r id=resim></div></div><div style="position:relative;height:40px;width:200px"><div style="overflow:hidden;height:10px"><div id=kacan style="position:absolute;top:20px;left:0;width:30px;height:10px"></div></div></div><div style="height:20px"><div style="will-change:transform;height:20px"><div id=kapli style="position:absolute;right:0;top:0;width:10px;height:10px"></div></div></div><div id=esn><i style="width:80px"></i><i style="width:120px"></i><i style="width:90px"><b style="display:block;width:30px;height:1px"></b></i></div><div id=iz><p style="margin:0">a</p><p style="margin:0"></p></div><img id=k srcset="/a.png 1x, /b.png 2x" src=/c.png><picture><source srcset=/d.avif type=image/avif><source srcset="/e.png 300w, /f.png 900w" sizes="200px"><img id=l src=/g.png></picture><div style="height:40px"><img id=m src="data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' width='100' height='50'/>" style="max-height:50%"></div><p id=o></p><script>onload=()=>{const at=(x,y)=>document.elementFromPoint(x,y).id,w=e=>e.getBoundingClientRect().width.toFixed(1),n=i=>i.currentSrc.split('/').pop(),s=o.style;o.textContent='Kural '+[at(5,5),at(150,40),at(5,85),kapli.getBoundingClientRect().top,[...esn.children].map(w),getComputedStyle(iz).gridTemplateColumns.split(' ').length,parseFloat(getComputedStyle(iz).gridTemplateRows),n(k),n(l),w(m),m.height,'gap' in s,'foo' in s,'msTransform' in s,getComputedStyle(o).borderRadius,getComputedStyle(esn).flex,getComputedStyle(o).willChange].join(' ');}</script>"#;
        let want = "Kural ust resim kacan 100 27.6,41.4,31.0 4 12 a.png e.png 40.0 20 true false false 0px 0 1 auto auto";
        let (t, l) = play("https://deneme.test/", &[], html, &[], "Kural", 10);
        assert!(t.contains(want), "{t} {l:?}");
    }

    /// Kutusunun enine bakan kurallar, üst ızgaranın sütunlarını kullanan ızgara, 0fr satır, yazılmamış yeri korunan konumlu öğe,
    /// yalnızca oranı belli SVG ve esnek kutuda uzayan yazı kutusu: beklenen sayılar Chrome'un verdikleridir
    /// Son betiği uzun süren sayfada da `load` hemen gelir
    #[test]
    fn load_after_long_work() {
        let html = r#"<!doctype html><p id=o>-</p><script>let t0;document.addEventListener('DOMContentLoaded',()=>{const t=Date.now();while(Date.now()-t<120);t0=Date.now()});addEventListener('load',()=>{const d=Date.now()-t0;o.textContent=d<1500?'Hemen':'Geç '+d})</script>"#;
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Hemen", 8);
            assert!(t.contains("Hemen"), "{u}: {t} {l:?}");
        }
    }
    #[test]
    fn newer_layouts() {
        let html = r#"<!DOCTYPE html><style>body{margin:0;font:16px/20px serif;width:600px}i,b,u{display:block}.k{container-type:inline-size;width:400px}.y{height:20px}@container (min-width:300px){.y{height:90px;width:50cqw}}@container (min-width:500px){.y{height:1px}}#n{container:ad/inline-size;width:200px}@container ad (width < 250px){#n i{height:33px}}@container baska (width < 250px){#n i{height:5px}}#s{display:grid;grid-template-columns:100px 1fr 60px;gap:10px;width:300px}#s>div{display:grid;grid-column:1/-1;grid-template-columns:subgrid}#r{display:grid;grid-template-columns:1fr 1fr}#r>div{display:grid;grid-row:span 2;grid-template-rows:subgrid}#a{display:grid;grid-template-rows:0fr}#a>div{overflow:hidden;min-height:0}#m{position:relative;height:20px}#m u{position:absolute;width:9px;height:9px}.f{display:flex;width:300px}.f>*{flex:1}</style><div class=k><i class=y id=y></i></div><div id=n><i></i></div><div id=s><div><b></b><b id=s2>x</b><b></b></div></div><div id=r><div><b style="height:30px"></b><b></b></div><div><b style="height:10px"></b><b id=r2>x</b></div></div><div id=a><div><b style="height:50px"></b></div></div><div id=m><i style="height:7px"></i><u id=mu></u></div><div class=f><div><svg id=v1 viewBox="0 0 10 10" style="width:100%;max-width:16px"></svg></div><div><svg id=v2 viewBox="0 0 20 10" style="display:block"></svg></div></div><div class=f style="height:50px"><button id=d style="margin:auto 0;height:20px;padding:0;border:0"></button><input id=g style="padding:0;border:0"></div><p id=o></p><script>
const r=e=>e.getBoundingClientRect(),L=[];L.push(r(y).height,r(y).width,r(n).height,r(s2).left,r(s2).width,r(r2).top-r(document.getElementById('r')).top,r(a).height,r(mu).top-r(m).top,r(v1).width,r(v1).height,r(v2).width,r(v2).height,r(d).height,r(g).height,CSS.supports('container-type','inline-size'),CSS.supports('grid-template-columns','subgrid'),getComputedStyle(n).containerType,getComputedStyle(n).containerName);
document.getElementById('n').style.width='300px';L.push(r(n).height);o.textContent='Kap '+L.join(' ')</script>"#;
        let ratio = r#"<!doctype html><p id=o></p><img id=m width=200 height=100 style="height:auto;width:150px"><picture><source media="(min-width:100px)" srcset="data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='10'%20height='10'/%3E" width=88 height=31><img id=n width=25 height=25></picture><div style="aspect-ratio:16/9;width:160px;overflow:hidden" id=p><div style="height:200px"></div></div><div style="width:200px;height:50px;display:flex"><div id=q style="aspect-ratio:1"></div></div><style>.f{display:flex;width:300px}.f>*{flex:1}i,b{display:inline-block}</style><i id=a><svg viewBox="0 0 20 10"></svg></i><i id=a1><svg viewBox="0 0 20 10" style="width:100%"></svg></i><div class=f><div id=b><img style="display:block" src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 5'/%3E"></div><b id=c></b></div><i id=d style="width:min-content"><svg viewBox="0 0 20 10"></svg></i><i id=e style="width:max-content"><svg viewBox="0 0 20 10"></svg></i><i id=e2><svg viewBox="0 0 20 10" style="height:20px"></svg></i><div style="width:200px"><i id=f><svg viewBox="0 0 20 10"></svg></i></div><div class=f><div id=g><svg style="display:block"></svg></div><b></b></div><div class=f><div id=h><svg style="display:block" viewBox="0 0 20 10" width=200></svg></div><b></b></div><div style="display:flex;width:400px"><svg id=j viewBox="0 0 20 10"></svg><b style="width:200px"></b></div><div style="display:flex;width:400px"><img id=k src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 5'/%3E"></div><div style="display:grid;width:400px;grid-template-columns:auto 1fr"><svg id=l viewBox="0 0 20 10"></svg><b></b></div>
<script>addEventListener('load',()=>o.textContent='Oran '+(['a','a1','b','d','e','e2','f','g','h','j','k','l','m','n','p','q'].map(i=>{const r=document.getElementById(i).getBoundingClientRect();return i+':'+Math.round(r.width)+'x'+Math.round(r.height)}).join(' ')))</script>"#;
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Kap", 10);
            assert!(t.contains("Kap 90 200 33 110 120 30 0 7 16 16 150 75 20 50 true true inline-size ad 0"), "{u}: {t} {l:?}");
            let (t, l) = play(u, &[], ratio, &[], "Oran", 10);
            for x in ["b:150x75", "e2:40x24", "g:300x150", "h:200x100", "j:267x133", "k:400x200", "l:0x0", "m:150x75", "n:88x31", "p:160x90", "q:50x50"] { assert!(t.contains(x), "{u}: {x} {t} {l:?}") }
        }
    }

    /// Değişkenler öğenin kendi yerinde hesaplanır, `@property`, değeri bulunamayan `var()`, `subgrid` içinde adlı çizgiler.
    /// Beklenenler Chrome'un verdikleridir
    #[test]
    fn vars_and_subgrids() {
        let vars = r#"<!doctype html><style>:root{--b:red;--a:var(--b);--c:var(--yok);--d:var(--yok,teal);--n:10px;--m:calc(var(--n)*2);--x:var(--x);--y:var(--z);--z:var(--y);--boş:;--bg:var(--c) navy}
div{--b:blue;--n:50px;color:var(--a)}p{--b:green;--a:var(--b);color:var(--a)}i{color:var(--c,olive)}b{color:var(--d)}u{width:var(--m);display:block}s{color:orange;color:var(--x)}s i{color:var(--y,purple)}q{--b:inherit;color:var(--b)}q::before{content:var(--t,'t');color:var(--a)}h1{--b:initial;color:var(--b,lime)}h2{--k:var(--b);--b:pink;color:var(--k)}</style>
<div id=a>a<p id=p>b</p><i id=i>c</i><b id=b>d</b><u id=u>e</u><s id=s>f<i id=si>g</i></s><q id=q>h</q><h1 id=h>i</h1><h2 id=h2><b id=hb>x</b></h2></div>
<script>const g=e=>getComputedStyle(e),L=[a,p,i,b,s,si,q,h,h2].map(e=>g(e).color.slice(4,-1).replace(/ /g,''));L.push(g(u).width,g(a).getPropertyValue('--a'),g(a).getPropertyValue('--m'),'['+g(a).getPropertyValue('--c')+']',g(p).getPropertyValue('--a'),'['+g(a).getPropertyValue('--bg')+']');document.body.append('Değ '+L.join(' '))</script>"#;
        let props = r#"<!doctype html><style>@property --s{syntax:"*";inherits:false;initial-value:solid}@property --w{syntax:"<length>";inherits:false;initial-value:3px}@property --k{syntax:"<color>";inherits:true;initial-value:rgb(1,2,3)}@property --z{syntax:"*";inherits:false}
.b{border-style:var(--s);border-width:var(--w)}.d{--s:dashed;--w:5px;--k:rgb(9,8,7);--z:0 0 4px red}.c{color:var(--k)}.h{box-shadow:var(--z,0 0 #0000)}.my{--w:initial}
.t{margin:9px;margin:var(--no);background:red;background:var(--no);display:flex;display:var(--no)}</style>
<div id=a class="b c h">a<p id=b class="b c d h">b<i id=c class="b c h">c</i></p></div><p id=e class="b d my">e</p><div id=t class=t>t</div>
<script>const g=e=>getComputedStyle(e),L=[a,b,c,e].map(e=>{const s=g(e);return s.borderStyle+','+s.borderTopWidth+','+s.color.replace(/ /g,'')+','+(s.boxShadow=='none'||/0\)/.test(s.boxShadow)&&!/255/.test(s.boxShadow)?0:1)});L.push(g(c).getPropertyValue('--s'),'['+g(c).getPropertyValue('--z')+']',g(t).margin,g(t).backgroundColor,g(t).display);document.body.append('Kay '+L.join(' '))</script>"#;
        let grid = r#"<!doctype html><style>body{margin:0;font:16px/20px serif}.g{display:grid;width:600px;grid-template-columns:[full-start] 50px [content-start] 1fr [content-end] 70px [full-end];gap:0 10px}.s{grid-column:full;display:grid;grid-template-columns:subgrid;grid-template-rows:30px auto}.c{grid-column:content}.n{grid-column:1/-1;display:grid;grid-template-columns:subgrid [x] [y z] [w]}.y{grid-column:y/w}.f{grid-column:full}
.a{display:grid;grid-template-areas:"p q q" "r q q";grid-template-columns:40px 60px 80px;grid-auto-rows:25px}.as{grid-column:1/-1;grid-row:1/-1;display:grid;grid-template:subgrid/subgrid}.q{grid-area:q}.r{grid-column:r;grid-row:r}</style>
<div class=g><div class=s><b class=c>bir</b><i class=f>iki</i><div class="s f"><u class=c>üç</u></div></div><div class=n><s class=y>dört</s></div></div>
<div class=a><div class=as><b class=q>q</b><i class=r>r</i></div></div><script>document.body.append('Alt '+[...document.querySelectorAll('.g b,.g i,.g u,.g s,.a b,.a i')].map(e=>{const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height].join(',')}).join(' '))</script>"#;
        for (h, w, tag) in [
            (vars, "255,0,0 0,128,0 128,128,0 0,128,128 255,0,0 128,0,128 0,0,255 0,255,0 255,192,203 20px red calc(10px*2) [] green []", "Değ"),
            (props, "solid,3px,rgb(1,2,3),0 dashed,5px,rgb(9,8,7),1 solid,3px,rgb(9,8,7),0 dashed,3px,rgb(0,0,0),0 solid [] 0px rgba(0, 0, 0, 0) inline", "Kay"),
            (grid, "60,0,460,30 0,30,600,20 60,50,460,30 60,80,460,20 40,100,140,50 0,125,40,25", "Alt"),
        ] {
            let (t, l) = play("https://deneme.test/", &[], h, &[], tag, 10);
            assert!(t.contains(w), "{t} {l:?}");
        }
    }

    /// Sabit sütunlu ve yazılı boylu tablolar, matematik işlevleri, `@scope`, sözde öğelerin hesaplanmış biçimi. Sayılar Chrome'la aynı
    #[test]
    fn tables_and_math() {
        let html = r##"<!DOCTYPE html><style>body{margin:0;font:16px/20px serif;width:600px}td{padding:0}#f{table-layout:fixed;width:500px;border-spacing:4px}#h{width:400px;height:200px;border-collapse:collapse}#w{width:100px;border-spacing:0}#w i{display:block;width:180px}
@scope(#q,.qq) to (:scope > .dur){i{color:rgb(1,2,3)}:scope>i::before{content:'a'}& u{color:rgb(4,5,6)}}h1{font:500 clamp(20px, 1px + 100vw, 40px)/calc(1em + 4px) serif}.g{height:1px}</style>
<table id=f><colgroup><col style="width:120px"><col span=2></colgroup><tr><td id=f1 colspan=2>a<td id=f2><i style="display:inline-block;width:900px">x</i><tr><td id=f3>1<td>2<td>3</table>
<table id=h><tr id=h1><td>a<tr id=h2 style="height:30px"><td>b<tr id=h3><td>c<br>c</table><table id=w><tr><td><i></i></table>
<div id=q><i id=q1>a</i><u id=q2>b</u><div class=dur><i id=q3>d</i></div></div><h1 id=b>B</h1><p id=o></p><script>
const r=e=>e.getBoundingClientRect(),L=[f1,f2,f3,h1,h2,h3,w].map((e,i)=>Math.round(i<3||i>5?r(e).width:r(e).height)),c=(e,p)=>getComputedStyle(e,p);
L.push(...[q1,q2,q3].map(e=>c(e).color.slice(4,-1)),c(q1,'::before').content,c(q2,':before').content,c(b).fontSize,c(b).lineHeight);
for(const v of ['calc(max(1,2)*10px)','round(up,1.06em,1px)','mod(18px,5px)','calc(sin(30deg)*100px)','calc(pow(2,3)*1px)','hypot(30px,40px)']){const d=document.createElement('div');d.className='g';d.style.width=v;document.body.append(d);L.push(r(d).width)}
o.textContent='Tablo '+L.join(' ')</script>"##;
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Tablo", 10);
            assert!(t.contains(r#"Tablo 306 182 120 57 30 113 180 1, 2, 3 4, 5, 6 0, 0, 0 "a" none 40px 44px 20 17 3 50 8 50"#), "{u}: {t} {l:?}");
        }
    }

    /// Kesilen satırlar, birleşen tablo çizgileri, sütunlar, içeriği kadar geniş düğme, `content: attr()`, uzayan resim, gelirken derlenen WebAssembly
    #[test]
    fn page_looks() {
        let html = r#"<!DOCTYPE html><style>body{margin:0;font:16px/20px serif}#k{display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden;width:60px}#t{border-collapse:collapse}#t td{border:4px solid;padding:0;height:20px;width:30px}#s{columns:2;column-gap:10px;width:210px}#s p{margin:0;height:20px}#b{display:flex;border:0;padding:0}#b i{width:33px;height:9px}#a::before{content:attr(data-x);display:block;width:7px;height:20px}#e{display:flex;height:50px}</style><div id=k>bir iki uc dort bes alti yedi sekiz</div><table id=t><tr><td id=t1><td id=t2></table><div id=s><p>1<p>2<p id=s3>3<p>4</div><button id=b><i></i></button><span id=a data-x=y style="display:inline-block"></span><div id=e><img id=im src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7"></div><p id=o></p><script>
            const r=(e)=>e.getBoundingClientRect(),L=[];L.push(r(k).height,r(t).width,r(t2).width,r(s).height,r(s3).left,r(b).width,r(a).height,r(im).height);
            WebAssembly.instantiateStreaming(new Response(Uint8Array.of(0,97,115,109,1,0,0,0))).then(x=>L.push(typeof x.instance),e=>L.push(String(e))).then(()=>{o.textContent='Biçim '+L.join(' ')})</script>"#;
        let (t, l) = play("https://phet.colorado.edu/deneme", &[], html, &[], "Biçim", 10);
        assert!(t.contains("Biçim 40 72 34 40 110 33 20 50 object"), "{t} {l:?}");
    }

    /// Sürgü fareyle çekilir: `input` çekilirken, `change` bırakınca
    #[test]
    fn sliders() {
        let html = "<body style='margin:0'><input id=s type=range min=0 max=10 step=0.5 style='width:216px;margin:0;display:block'><p id=o></p><script>const L=[s.value];o.textContent='bas';s.oninput=()=>L.push('i'+s.value);s.onchange=()=>{L.push('c'+s.value);o.textContent='Sürgü '+L.join(' ')}</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (tx, rx) = channel();
            let p = start(ctx().0, false, move |e| drop(tx.send(e)));
            p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
            let u = Url::parse(u).unwrap();
            p.send(Cmd::Net(0, What::Page(Ok(Resp { url: u.clone(), status: 200, head: [("content-type".into(), "text/html; charset=utf-8".into())].into(), body: html.as_bytes().to_vec(), file: None }), u.clone()))).unwrap();
            let (mut t, mut sent) = (String::new(), 0);
            let end = Instant::now() + Duration::from_secs(10);
            while Instant::now() < end && !t.contains("Sürgü") {
                let Ok(e) = rx.recv_timeout(Duration::from_millis(100)) else { continue };
                let Ev::Scene(s) = e else { continue };
                p.send(Cmd::Drawn).unwrap();
                t = s.list.items.iter().filter_map(|i| if let It::Text { text, .. } = i { Some(text.to_string()) } else { None }).collect::<Vec<_>>().join(" ");
                let m = |kind, x, held| Cmd::Mouse(Mouse { kind, x, y: 8.0, button: 0, held, mods: 0, by: (0.0, 0.0), finger: 0 });
                // Her adım, öncekinin çizilmesini bekler
                if t.contains("bas") && sent == 0 { p.send(m(Act::Down, 48.0, 1)).unwrap(); sent = 1 } else if sent == 1 { p.send(m(Act::Move, 191.0, 1)).unwrap(); sent = 2 } else if sent == 2 { p.send(m(Act::Up, 191.0, 0)).unwrap(); sent = 3 }
            }
            assert!(t.contains("Sürgü 5 i2 i9 c9"), "{u}: {t}");
        }
    }

    /// Kendi betiksiz sayfamızda da sürgü çekilir, yanındaki sayı onunla yürür
    #[test]
    fn own_sliders() {
        let (tx, rx) = channel();
        let p = start(ctx().0, false, move |e| drop(tx.send(e)));
        p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
        p.send(Cmd::Own(Url::parse("kizil:temalar").unwrap(), "<body style='margin:0'><label><b class=n>%5</b><input type=range min=0 max=10 value=5 style='width:216px;margin:0;display:block'></label>".into())).unwrap();
        let (mut t, mut sent, end) = (String::new(), false, Instant::now() + Duration::from_secs(10));
        while Instant::now() < end && t != "%9" {
            let Ok(Ev::Scene(s)) = rx.recv_timeout(Duration::from_millis(100)) else { continue };
            p.send(Cmd::Drawn).unwrap();
            assert!(s.raw);
            t = s.list.items.iter().filter_map(|i| if let It::Text { text, .. } = i { Some(text.to_string()) } else { None }).collect();
            if !sent { sent = true; for y in (4..60).step_by(6) { p.send(Cmd::Mouse(Mouse { kind: Act::Down, x: 188.0, y: y as f32, button: 0, held: 1, mods: 0, by: (0.0, 0.0), finger: 0 })).unwrap() } }
        }
        assert_eq!(t, "%9");
    }

    /// MutationObserver yalnız istenen kayıtları, değişiklik anında izleyenlere verir: süzgeci yok sayılırsa siteler sonsuz döngüye girer
    #[test]
    fn mutations() {
        let html = "<div id=a class=x><i></i>t<b id=b></b></div><p id=o></p><script>const L=[],n=l=>[...l].map(x=>x.nodeName).join('+');\
            let k=0;new MutationObserver(r=>{k+=r.length;b.classList.add('g');b.setAttribute('class','g')}).observe(a,{attributeFilter:['data-z'],subtree:true});\
            a.title='1';const M=new MutationObserver(()=>{});M.observe(a,{childList:true,subtree:true,characterDataOldValue:true});b.dataset.z=1;\
            const z=()=>L.push(M.takeRecords().map(r=>[r.type,n(r.addedNodes),n(r.removedNodes),r.previousSibling&&r.previousSibling.nodeName,r.oldValue].join('/')).join(' '));\
            a.childNodes[1].data='u';z();a.insertBefore(b,a.firstChild);z();a.replaceChild(document.createElement('u'),a.lastChild);z();a.textContent='y';z();\
            setTimeout(()=>{o.textContent='Kayıt '+k+' '+L.join(' | ')},50)</script>";
        let want = "Kayıt 1 characterData////t | childList//B/#text/ childList/B/// | childList/U/#text/I/ | childList/#text/B+I+U//";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Kayıt", 10); assert!(t.contains(want), "{u}: {t} {l:?}") }
    }

    /// Dosyaların `load` olayı pencereye varmaz; dağıtım sürerken kaldırılan dinleyici çalışmaz
    #[test]
    fn load_stays_inside() {
        let html = "<p id=o></p><script>let n=0,d=0;const K=()=>{n++;document.readyState!=='complete'?addEventListener('load',K,true):0};addEventListener('load',()=>n++,true);document.addEventListener('load',()=>d++,true);\
            const ek=()=>{throw 1};o.addEventListener('x',()=>o.removeEventListener('x',ek));o.addEventListener('x',ek);o.dispatchEvent(new Event('x'));\
            for(const s of ['data:text/javascript,1','data:text/javascript,2']){const e=document.createElement('script');e.src=s;document.head.append(e)}addEventListener('load',()=>setTimeout(()=>o.textContent='Yük '+n+' '+d,50))</script>";
        let (t, l) = play("https://deneme.test/", &[], html, &[], "Yük", 10);
        assert!(t.contains("Yük 1 2"), "{t} {l:?}");
    }

    /// `attributes` canlı listedir: React 19 gövdenin özniteliklerini `while (l.length)` ile siler
    #[test]
    fn live_attributes() {
        let html = "<body class=a data-x=1><p id=o></p><script>const b=document.body,l=b.attributes,h=l[0];let n=0;for(;l.length&&n<9;n++)b.removeAttributeNode(l[0]);const k=l.length;b.setAttribute('k','v');\
            const s=document.createElementNS('http://www.w3.org/2000/svg','svg');s.setAttribute('viewBox','0');s.removeAttribute('viewBox');setTimeout(()=>o.textContent='Liste '+[n,k,h.ownerElement,h.value,l.length,l.k.value,s.attributes.length].join(),20)</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] { let (t, l) = play(u, &[], html, &[], "Liste", 10); assert!(t.contains("Liste 2,0,,a,1,v,0"), "{u}: {t} {l:?}") }
    }

    /// Çok seçenekli listeler, form sahipliği, tür denetimi, eski öznitelikler, eski kip ve sağdan sola yazı; beklenenler Chrome'dan
    #[test]
    fn old_and_rare_html() {
        let tail = "<p id=o></p><script>const L=[],w=(...a)=>L.push(a.join()),S=s=>[...s.selectedOptions].map(x=>x.value)+'/'+s.selectedIndex+'/'+s.type,R=(e,u)=>{const q=e.getBoundingClientRect(),z=u?u.getBoundingClientRect():{x:0,y:0};return [q.x-z.x,q.y-z.y,q.width,q.height].map(Math.round)};";
        let form = format!("<!doctype html><table><form id=F><tr><td><input name=t value=1></td></tr></form></table><select id=a name=a multiple form=F><option selected>1<option>2<optgroup label=G><option selected value=x>3<option disabled selected>4</optgroup></select><select id=b size=3 name=b form=F><option>k<option>l</select><select id=c name=c form=F><option disabled>yok<option>ilk<option value=q>son</select>{tail}\
            w(S(a),S(b),S(c),[...F.elements].map(e=>e.name).join('+'),new FormData(F).getAll('a').join('+'));a.options[1].selected=true;a.options[0].selected=false;b.value='zz';c.value='yok2';w(S(a),S(b),S(c));F.reset();w(S(a),S(b),S(c));\
            const d=document.createElement('input');d.type='date';d.value='2026-02-30';const e=d.value;d.type='week';d.value='2026-W53';w(e,d.valueAsNumber);d.type='range';d.value='47.4';w(d.value,d.maxLength,d.size,document.createElement('meter').max,document.createElement('x').constructor.name);o.textContent='Liste '+L.join(' ; ')</script>");
        let want = "Liste 1,x,4/0/select-multiple,/-1/select-one,ilk/1/select-one,t+a+b+c,1+x ; 2,x,4/1/select-multiple,/-1/select-one,/-1/select-one ; 1,x,4/0/select-multiple,/-1/select-one,ilk/1/select-one ; ,1798416000000 ; 47,-1,20,1,HTMLUnknownElement";
        let (t, l) = play("https://phet.colorado.edu/deneme", &[], &form, &[], "Liste", 10);
        assert!(t.contains(want), "{t} {l:?}");
        let look = format!("<!doctype html><style>body{{font:16px/20px serif}}</style><hr id=h size=5 width=50% align=left color=red><font id=f size=+2>a</font><ul type=square><li id=i>a</ul><table id=t border=1 cellspacing=0 cellpadding=0><caption align=bottom id=k>alt</caption><tr height=30><td width=40>1</table><marquee id=m width=200 height=30>a</marquee>\
            <div dir=rtl style='width:300px' id=r><div style='display:flex'><b id=x style='width:50px'></b><b id=y style='width:60px;margin-right:auto'></b></div><p id=p style='width:100px;margin:0;margin-inline-start:10px'>\u{5e9}</p></div>{tail}\
            w(R(h),getComputedStyle(h).backgroundColor,getComputedStyle(f).fontSize,getComputedStyle(i).listStyleType,R(t)[3],R(k,t)[1],R(m)[2]);w(R(x,r),R(y,r),R(p,r)[0],getComputedStyle(p).marginRight);o.textContent='Biçim '+L.join(' ; ')</script>");
        let want = "Biçim 8,8,444,5,rgb(255, 0, 0),24px,square,52,32,200 ; 250,0,50,0,0,0,60,0,190,10px";
        let old = format!("<style>td{{font-family:serif}}</style><body bgcolor=ffcc00 text=navy><div style='font-size:30;width:200;color:00ff00' id=a>a<table height=100% id=t><tr><td id=c>x</table></div>{tail}\
            const q=getComputedStyle(a);w(document.compatMode,document.doctype,q.width,q.color,getComputedStyle(c).fontSize,getComputedStyle(document.body).backgroundColor,R(t)[3]);o.textContent='Eski '+L.join(' ; ')</script>");
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], &look, &[], "Biçim", 10);
            assert!(t.contains(want), "{u}: {t} {l:?}");
            let (t, l) = play(u, &[], &old, &[], "Eski", 10);
            assert!(t.contains("Eski BackCompat,,200px,rgb(0, 255, 0),16px,rgb(255, 204, 0),584"), "{u}: {t} {l:?}");
        }
    }

    /// max-height taşan içeriği görünür kutuda da geçerlidir; boyu yazılmış esnek öğe küçülür; ekran boyundaki gövdeden taşan içerik sayfayı uzatır
    #[test]
    fn capped_heights() {
        let html = "<!doctype html><style>html,body{height:100%;margin:0;overflow-x:hidden}html{overflow-x:visible}.k{display:flex;flex-direction:column;max-height:200px}b,i{display:block}#w{height:200px}</style>\
            <div class=k><i style='height:40px;flex-shrink:0'></i><i style='flex:1;min-height:0;overflow-y:auto'><b style='height:700px'></b></i></div><div class=k style='display:block'><b style='height:700px'></b></div>\
            <div class=k id=w><i style='height:300px'></i><i style='height:300px'><b style='height:150px'></b></i></div><div style='height:3000px'></div><p id=o></p>\
            <script>onload=()=>{const l=[...document.querySelectorAll('.k')].map(k=>[k.offsetHeight,...[...k.children].map(c=>c.offsetHeight)].join());scrollTo(0,500);o.textContent='Boy '+l.join(' ')+' '+(document.documentElement.scrollHeight>=3600)+' '+scrollY+' '+document.body.scrollTop}</script>";
        let (t, l) = play("https://deneme.test/", &[], html, &[], "Boy", 10);
        assert!(t.contains("Boy 200,40,160 200,700 200,50,150 true 500 0"), "{t} {l:?}");
    }

    /// Yazısı saydam kalan ya da örtülen sayfa kullanıcının gözünde boştur: öbür motora geçilir
    #[test]
    fn blank_pages() {
        let long = "Bu metin kimseye görünmüyor. ".repeat(20);
        let html = |css: &str, over: &str| format!("<style>#k{{{css}}}#o{{position:fixed;inset:0;background:#fff}}</style><div id=k><h1>Sözlük</h1><input><p>{long}</div>{over}<script>throw new Error('bozuk')</script>");
        for (h, blank) in [(html("opacity:0", ""), true), (html("", "<div id=o></div>"), true), (html("", "<div id=o><h2>Hoş geldiniz</h2></div>"), false), (html("", ""), false)] {
            let (_, l) = play("https://deneme.test/", &[], &h, &[], if blank { "gerek" } else { "" }, if blank { 10 } else { 3 });
            assert_eq!(l.iter().any(|x| x.starts_with("gerek")), blank, "{h} {l:?}");
        }
    }

    /// Paketlenmiş sitelerde modüller birbirini çok derinden ister; bir betiğin taşması ötekileri durdurmaz
    #[test]
    fn deep_calls() {
        let html = "<p id=o></p><script>const L=[],m={},c={};for(let i=0;i<2500;i++)m[i]=(m,e,q)=>{e.v=i<2499?q(i+1).v+1:1};function q(i){if(c[i])return c[i].exports;const x=c[i]={exports:{}};m[i].call(x.exports,x,x.exports,q);return x.exports}L.push(q(0).v)</script>\
            <script>(function f(){f()})()</script><script>(function g(){[1].map(g)})()</script><script>const y={get a(){return this.a}};y.a</script><script>document.onclick=()=>document.body.click();document.body.click()</script>\
            <script>Promise.resolve().then(function h(){h()});setTimeout(()=>{o.textContent='Derin '+L.join()+' sürüyor'},50)</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "sürüyor", 10);
            assert!(t.contains("Derin 2500 sürüyor"), "{u}: {t} {l:?}");
        }
    }

    /// Betikleri yarıda durdurulan sayfada <noscript> içeriği kod gibi yazılmaz
    #[test]
    fn stopped_scripts_hide_noscript() {
        let (tx, rx) = channel();
        let p = start(ctx().0, false, move |e| drop(tx.send(e)));
        p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
        let u = Url::parse("https://deneme.test/").unwrap();
        let html = format!("<p>{}</p><noscript><style>.a{{b:c}}</style><b>gizli</b></noscript><script>for(;;);</script>", "Bu metin yerinde durur. ".repeat(40));
        let head = [("content-type".to_string(), "text/html".to_string())].into();
        p.send(Cmd::Net(0, What::Page(Ok(Resp { url: u.clone(), status: 200, head, body: html.into(), file: None }), u))).unwrap();
        // Betikler durduktan sonra biçimler yeniden hesaplanır (sitelerde sonradan inen stil dosyası da bunu yapar)
        let (mut stopped, mut t, end) = (false, String::new(), Instant::now() + Duration::from_secs(20));
        while let Ok(e) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            match e {
                Ev::Need(_, false) if !stopped => { stopped = true; p.send(Cmd::Size(700.0, 600.0, 1.0)).unwrap() }
                Ev::Scene(s) if stopped && s.w == 700.0 => { t = s.list.items.iter().filter_map(|i| if let It::Text { text, .. } = i { Some(text.to_string()) } else { None }).collect::<Vec<_>>().join(" "); break }
                _ => {}
            }
        }
        assert!(stopped && t.contains("yerinde") && !t.contains("gizli"), "{stopped} {t}");
    }

    /// Betiksiz sayfada da başlığa basınca altı açılır, bir daha basınca kapanır
    #[test]
    fn details_without_script() {
        let html = "<p>son</p><details><summary>Aa</summary><p>aiçi</p></details>";
        assert!(!play("https://deneme.test/", &[], html, &[], "son", 5).0.contains("aiçi"));
        assert!(play("https://deneme.test/", &[], html, &["Aa"], "aiçi", 5).0.contains("aiçi"));
        assert!(!play("https://deneme.test/", &[], html, &["Aa", "Aa", "son"], "", 4).0.contains("aiçi"));
    }

    /// Açılır parçalar ve kipli pencereler: kapalıyken görünmez, açılınca her şeyin üstünde durur, arkasını örter
    #[test]
    fn dialogs_and_popovers() {
        let html = "<style>body{margin:0}#ust{position:fixed;inset:0 0 auto;height:30px;z-index:2147483647}#kap{overflow:hidden;opacity:.5;width:50px;height:20px}#m{inset:auto 0 0 auto;margin:0;width:200px;height:100px;border:0}#d{width:300px;height:100px;padding:0;border:0}</style>\
            <div id=ust>üst</div><p style='margin:40px 0'><button popovertarget=m>Menü</button> <button id=pen>Pencere</button> <a href='/arka' id=ar style='position:absolute;left:0;top:500px'>arkadaki</a></p>\
            <div id=kap><nav id=m popover>menü içi <button popovertarget=n>Alt</button><i id=n popover>en alt</i></nav></div>\
            <dialog id=d><form method=dialog>pencere içi <button value=tamam>Tamam</button></form></dialog><details id=a name=g><summary>Aa</summary>aiçi</details><details id=b name=g open><summary>Bb</summary>biçi</details><p id=o></p>\
            <script>const l=[],R=e=>{const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height].map(Math.round).join()};for(const e of [m,n,d,a])for(const t of ['toggle','close','cancel'])e.addEventListener(t,x=>{l.push(e.id+t[0]+(x.newState||'')+(e.open||e.matches(':popover-open')?R(e):''));o.textContent=l.join(' ')});\
            pen.onclick=()=>{d.showModal();l.push('kip'+d.matches(':modal')+d.closedBy)};d.onclick=e=>{l.push('tık'+(e.target===d))};d.addEventListener('close',()=>{l.push('=', d.returnValue);o.textContent=l.join(' ')})</script>";
        for at in ["https://deneme.test/", "https://phet.colorado.edu/deneme"] {
            let go = |clicks: &[&str], until: &str| play(at, &[], html, clicks, until, 15).0;
            let t = go(&[], "Bb");
            assert!(t.contains("biçi") && !["menü içi", "en alt", "pencere içi", "aiçi"].iter().any(|x| t.contains(x)), "{t}");
            // Menü köşede açılır, içindeki alt menü onu kapatmaz; boş yere basınca ikisi de kapanır
            let t = go(&["Menü", "Alt"], "ntopen");
            assert!(t.contains("mtopen692,492,208,108 ntopen"), "{at} {t}");
            let t = go(&["Menü", "Alt", "biçi"], "mtclosed");
            assert!(t.contains("ntclosed mtclosed"), "{at} {t}");
            let t = go(&["Menü", "Menü"], "mtclosed");
            assert!(t.contains("mtopen692,492,208,108 mtclosed"), "{at} {t}");
            // Pencere ortadadır, arkasındaki bağlantı çalışmaz
            let t = go(&["Pencere", "arkadaki", "Tamam"], "tamam");
            assert!(t.contains("dtopen300,250,300,100 tıktrue tıkfalse dc dtclosed = tamam") || t.contains("kiptruecloserequest dtopen300,250,300,100 tıktrue tıkfalse dc = tamam"), "{at} {t}");
            let t = go(&["Aa"], "atopen");
            assert!(t.contains("aiçi") && !t.contains("biçi"), "{at} {t}");
        }
    }

    /// Sabit öğe, kendisinden sonra çizilenin altında kalır; tıklama da çizim sırasını izler (reCAPTCHA'nın resim sorusu)
    #[test]
    fn fixed_below() {
        let html = "<style>body{margin:0;height:3000px}.a{position:fixed;inset:0}.b{position:absolute;left:0;top:1000px;width:200px;height:300px}.t{position:fixed;left:0;top:0;width:50px;height:50px}</style>\
            <div id=bar class=t style='z-index:9'></div><div id=arka class=a style='z-index:-1'></div><p id=yazi style='margin:0;height:100px'>Aa</p>\
            <div style='position:absolute;visibility:hidden;z-index:5;top:0;left:0'><div id=perde class=a style='visibility:visible;z-index:7'></div><div id=kutu class=b style='visibility:visible;z-index:7'>Bb</div></div><p id=o></p>\
            <script>const at=(x,y)=>(e=>e?e.id||e.tagName:'yok')(document.elementFromPoint(x,y)),l=[at(10,10),at(300,60)];\
            scrollTo(0,900);setTimeout(()=>{l.push(at(100,150),at(300,150),at(10,10));perde.remove();l.push(at(100,150),at(300,150));o.textContent='sonuç '+l.join()},300)</script>";
        for at in ["https://deneme.test/", "https://phet.colorado.edu/deneme"] {
            let t = play(at, &[], html, &[], "sonuç", 15).0;
            assert!(t.contains("sonuç bar,perde,kutu,perde,bar,kutu,"), "{at} {t}");
        }
    }

    /// Uyumluluk paketleri (core-js) Promise'i ve baştakinin `then` işlevini değiştirir, işlerini queueMicrotask ile sıraya koyar
    #[test]
    fn replaced_promise() {
        let html = "<p id=o></p><script>const L=[typeof PromiseRejectionEvent],T=Promise.prototype.then;\
            function P(f){const s=this;s.l=[];const go=v=>{if('v' in s)return;s.v=v;queueMicrotask(()=>s.l.forEach(g=>g()))};f(go,go)}\
            P.prototype.then=function(a){const s=this;return new P(ok=>{const r=()=>ok(a?a(s.v):s.v);'v' in s?queueMicrotask(r):s.l.push(r)})};P.prototype.catch=function(){return this.then()};P.resolve=v=>new P(ok=>ok(v));\
            Promise.prototype.then=function(a,b){const t=this;return new P((y,n)=>T.call(t,y,n)).then(a,b)};window.Promise=P;\
            queueMicrotask(()=>L.push('ara'));queueMicrotask(()=>{throw Error('bozuk')});try{queueMicrotask(5)}catch(e){L.push(e.name)}L.push('önce');\
            P.resolve(5).then(v=>{L.push(v);return fetch('data:text/plain,a').then(()=>0,()=>0)}).then(()=>{L.push('son');setTimeout(()=>o.textContent='Söz '+L.join(' '))})</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Söz", 10);
            assert!(t.contains("Söz function TypeError önce ara 5 son"), "{u}: {t} {l:?}");
        }
    }

    /// Çöp toplayıcı: işi biten nesne hemen bırakılır, halkalar toplanır; yaşayanlara, zayıf bağlara ve süren yinelemelere dokunulmaz
    #[test]
    fn garbage() {
        let html = "<p id=o></p><script>const L=[],tut=[];\
            const m=new Map([['a',1]]);m.set('it',m.values());m.set('it',2);const st=new Set([1,2,3]);st.add(st.values());st.delete([...st][3]);let gez=m.entries();gez.next();gez=null;m.set('b',{});m.delete('a');L.push([...m.keys()].join(''),st.size);\
            for(let i=0;i<150000;i++){const a={i,f(){return a.i}};a.ben=[a];if(i%1000==0)tut.push(a)}L.push(tut.every((a,k)=>a.ben[0]===a&&a.f()===k*1000)&&tut.length);\
            let zincir=null;for(let i=0;i<200000;i++)zincir={sonraki:zincir,i};let n=0;for(let z=zincir;z;z=z.sonraki)n+=z.i;zincir=null;L.push(n);\
            const w=new WeakMap,anahtar={},r=new WeakRef(anahtar);w.set(anahtar,{ic:anahtar,say:7});for(let i=0;i<70000;i++){const k={};k.k=k;w.set(k,[k])}L.push(w.get(anahtar).say,r.deref()===anahtar);\
            function*uret(){try{let i=0;while(true)yield{i:i++}}finally{L.push('bitti')}}for(const x of uret())if(x.i>4)break;\
            const uzun='satır;'.repeat(60000);let say=0;for(let i=-1;(i=uzun.indexOf(';',i+1))>=0;)say++;L.push(say,uzun.split(';').length,uzun.replaceAll('satır','a').length,uzun.lastIndexOf('s'),'aXbXc'.split('X',2).join('-'),'ığ—ığ'.indexOf('ığ',1),'abc'.includes('',9),'abc'.indexOf('',9));\
            o.textContent='Cop '+L.join(' ')</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Cop", 30);
            assert!(t.contains("Cop itb 3 150 19999900000 7 true bitti 60000 60001 120000 359994 a-b 3 true 3"), "{u}: {t} {l:?}");
        }
    }

    /// Map ve Set: rastgele ekleme, silme ve boşaltma sırasında süren gezintiler, standardın tarif ettiği yalın listeyle aynı sonucu verir
    #[test]
    fn collections() {
        let html = "<p id=o></p><script>const L=[];class Yalin{constructor(){this.d=[]}yer(k){return this.d.findIndex(e=>e&&e[0]===k)}set(k,v){const i=this.yer(k);if(i<0)this.d.push([k,v]);else this.d[i][1]=v}delete(k){const i=this.yer(k);if(i<0)return false;this.d[i]=null;return true}clear(){this.d.fill(null)}*gez(){for(let i=0;i<this.d.length;i++)if(this.d[i])yield this.d[i].join()}}\
            let r=7;const z=n=>(r=(r*1103515245+12345)%2147483648)>>8&&(r>>8)%n,m=new Map,st=new Set,y=new Yalin,gez=[];let fark=0,adim=0;\
            for(let i=0;i<6000;i++){const k=z(3)?z(40):'a'+z(40),is=z(20);if(is<8){m.set(k,i);st.add(k);y.set(k,i)}else if(is<16){const a=m.delete(k),b=st.delete(k),c=y.delete(k);if(a!==c||b!==c)fark++}else if(is<17&&!z(9)){m.clear();st.clear();y.clear()}else if(is<18){gez.push([m.entries(),st.values(),y.gez()]);if(gez.length>5)gez.splice(z(6),1)}\
            else for(const g of gez){if(g.bitti)continue;const a=g[0].next(),b=g[1].next(),c=g[2].next();adim++;if(c.done)g.bitti=1;if(a.done!==c.done||b.done!==c.done||!c.done&&(a.value.join()!==c.value||b.value!==a.value[0]))fark++}\
            if(m.size!==y.d.filter(Boolean).length||m.size!==st.size||[...m].join(';')!==[...y.gez()].join(';')||m.has(k)!==(y.yer(k)>=0)||(m.get(k)??-1)!==(y.d[y.yer(k)]?.[1]??-1))fark++;if(i%50==0)y.d.length<4000||fark++}\
            const kuyruk=new Map;for(let i=0;i<3000;i++)kuyruk.set(i,i);for(let i=0;i<9000;i++){const k=kuyruk.keys().next().value;if(k!==i)fark++;kuyruk.delete(k);kuyruk.set(i+3000,i)}\
            const A=new Set([1,2,3,4,5]),B=new Set([4,5,6]);L.push(fark,adim>1000,kuyruk.size,[...A.difference(B)].join(''),[...A.intersection(B)].join(''),[...A.symmetricDifference(B)].join(''),A.isDisjointFrom(B),new Set([4]).isSubsetOf(B),new Map([[NaN,1],[0,2]]).get(NaN),new Map([[1.5+1.5,'uc']]).get(3),new Map([[-0,'sifir']]).get(0));o.textContent='Kume '+L.join(' ')</script>";
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            // Boa bu kadarını yavaş makinede betik süresine sığdıramaz: orada üçte biri denenir
            let html = &if u.contains("phet") { html.to_string() } else { html.replace("i<6000", "i<2000").replace("i<9000", "i<4000").replace("adim>1000", "adim>300") };
            let (t, l) = play(u, &[], html, &[], "Kume", 30);
            assert!(t.contains("Kume 0 true 3000 123 45 1236 false true 1 uc sifir"), "{u}: {t} {l:?}");
        }
    }

    /// Özel öğeler: yerinde kurulur, şablonun içindekiler bekler, silinince haber verilir
    #[test]
    fn custom_elements() {
        let html = "<x-gec id=g></x-gec><template id=t><x-ic a='[[bag]]'><b>ic</b></x-ic><template><x-ic a=2></x-ic></template></template><p id=o></p><script>const L=[],w=(...a)=>L.push(a.join(' '));\
            class T extends HTMLElement{constructor(){super();w('kur',this.localName)}connectedCallback(){w('bag',this.localName,this.getAttribute('a'))}disconnectedCallback(){w('kop',this.localName,this.isConnected)}attributeChangedCallback(a,b,c){w('oz',a,b,c)}static get observedAttributes(){return ['a']}}\
            g.ozel=4;const once=g;customElements.define('x-gec',class extends T{get veri(){return this.ozel}});w('ayni',once===document.querySelector('x-gec'),g.veri);customElements.define('x-ic',class extends T{});\
            const c=t.content.firstChild;w('sablon',c instanceof T,c.ownerDocument===document,document.querySelectorAll('x-ic').length);w('sahip',c.ownerDocument.createElement('x-ic') instanceof T);c.removeAttribute('a');const k=document.importNode(t.content,true);w('kopya',k.firstChild instanceof T,k.lastChild.innerHTML);document.body.append(k);\
            const y=new (customElements.get('x-ic'))();y.setAttribute('a',3);document.body.append(y);y.remove();const f=document.createElement('x-uzak');customElements.define('x-uzak',class extends T{});w('uzak',f instanceof T);customElements.upgrade(f);w('uzak',f instanceof T);\
            const d=document.createElement('div');document.body.append(d);d.innerHTML='<x-ic></x-ic>';d.innerHTML='';o.textContent='Oge '+L.join(', ')</script>";
        let want = "Oge kur x-gec, bag x-gec , ayni true 4, sablon false false 0, sahip false, kur x-ic, kopya true <x-ic a=\"2\"></x-ic>, bag x-ic , kur x-ic, oz a 3, bag x-ic 3, kop x-ic false, uzak false, kur x-uzak, uzak true, kur x-ic, bag x-ic , kop x-ic false".split_whitespace().collect::<Vec<_>>().join(" ");
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let (t, l) = play(u, &[], html, &[], "Oge", 10);
            assert!(t.split_whitespace().collect::<Vec<_>>().join(" ").contains(&want), "{u}: {t} {l:?}");
        }
    }

    /// Sayfanın localStorage'a yazdığı, sitenin sonraki sayfasında da durur; betiklere verilen adların hepsi ayrıdır
    #[test]
    fn storage_lasts() {
        let mut names: Vec<&str> = crate::page::js::NATIVE.iter().map(|x| x.0).collect(); let all = names.len(); names.sort(); names.dedup(); assert_eq!(names.len(), all);
        for u in ["https://phet.colorado.edu/deneme", "https://deneme.test/"] {
            let c = ctx().0; let html = "<p id=o></p><script>const n=+(localStorage.getItem('sayı')||0)+1;localStorage.setItem('sayı',n);localStorage.renk='al';localStorage.eski=1;localStorage.removeItem('eski');o.textContent='Kez '+n+' '+localStorage.renk+' '+localStorage.length</script>";
            for i in 1..4 { let (t, l) = play_in(c.clone(), u, &[], html, &[], &format!("Kez {i} al 2"), 10); assert!(t.contains(&format!("Kez {i} al 2")), "{u}: {t} {l:?}") }
        }
    }

    /// Sayfanın kendi hazırladığı dosya (ekran görüntüsü gibi) yalnızca kullanıcının dokunuşuyla indirilir
    #[test]
    fn made_files() {
        let html = "<p id=o>bas</p><script>const k=(n,u)=>{const a=document.createElement('a');a.download=n;a.href=u;a.click()};k('olmaz.txt',URL.createObjectURL(new Blob(['yok'])));\
            const c=document.createElement('canvas');c.width=c.height=2;c.getContext('2d').fillRect(0,0,2,2);o.onclick=()=>{k('bir.bin',URL.createObjectURL(new Blob([new Uint8Array([0,255,128,10])])));c.toBlob(b=>k('iki.png',URL.createObjectURL(b)));k('../üç.txt','data:text/plain;base64,w6c=')}</script>";
        let (_, l) = play("https://phet.colorado.edu/deneme", &[], html, &["bas"], "", 4);
        let l: Vec<&String> = l.iter().filter(|x| x.starts_with("dosya")).collect();
        assert!(l.len() == 3 && l.contains(&&"dosya bir.bin [0, 255, 128, 10]".to_string()) && l.iter().any(|x| x.starts_with("dosya iki.png [137, 80, 78, 71, 13, 10, 26, 10")) && l.iter().any(|x| x.ends_with("[195, 167]") && !x.contains("..")), "{l:?}");
    }

    /// Ham girdi: sürükleme, tıklama, tekerlek, klavye ve parmak; canlı SVG'nin yalnızca değişen yeri yenilenir
    #[test]
    fn raw_input() {
        let html = "<body style='margin:0'><svg id=s width=400 height=300 style='touch-action:none'><rect id=r x=20 y=20 width=60 height=60 fill=red /><circle cx=300 cy=200 r=20 /></svg><button id=b style='position:absolute;left:500px;top:20px;width:80px;height:40px'>Bas</button><div style='height:2000px'></div>\
            <script>let l=[],d=null;const w=e=>l.push(e.type+(e.pointerId>1?e.pointerId:''));r.addEventListener('pointerdown',e=>{w(e);d=[e.clientX,+r.getAttribute('x')];(e.pointerId>1?document.body:r).setPointerCapture(e.pointerId)});addEventListener('gotpointercapture',w);addEventListener('lostpointercapture',w);\
            r.addEventListener('pointermove',e=>{if(d)r.setAttribute('x',d[1]+e.clientX-d[0])});addEventListener('pointerup',e=>{if(d)w(e);d=null});b.onclick=e=>{w(e);b.focus()};b.ondblclick=w;\
            s.addEventListener('wheel',e=>{l.push('w'+e.deltaY);e.preventDefault()});addEventListener('keydown',e=>{l.push(e.key+e.keyCode+e.code+(e.repeat?'r':'')+(e.shiftKey?'s':''));if(e.key==='a')e.preventDefault()});addEventListener('keyup',e=>l.push('-'+e.key));\
            s.oncontextmenu=e=>e.preventDefault();addEventListener('keydown',e=>{if(e.key==='Q')document.title=[r.getAttribute('x'),...l].join(' ')})</script>";
        let (tx, rx) = channel();
        let p = start(ctx().0, false, move |e| drop(tx.send(e)));
        p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
        let u = Url::parse("https://phet.colorado.edu/deneme").unwrap();
        p.send(Cmd::Net(0, What::Page(Ok(Resp { url: u.clone(), status: 200, head: [("content-type".into(), "text/html; charset=utf-8".into())].into(), body: html.as_bytes().to_vec(), file: None }), u))).unwrap();
        let (mut last, mut out, mut sent): (Option<Arc<Scene>>, Vec<String>, bool) = (None, vec![], false);
        let mut hurt: Vec<(R, bool)> = vec![];
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            match rx.recv_timeout(Duration::from_millis(300)) {
                Ok(Ev::Scene(s)) => {
                    if let Some(o) = &last { hurt.extend(paint::changed((&o.list, &o.pics), (&s.list, &s.pics)).expect("bütünü yenileniyor")) }
                    last = Some(s);
                    p.send(Cmd::Drawn).unwrap();
                }
                Ok(Ev::Title(t)) if sent && !out.contains(&t) => out.push(t),
                Ok(Ev::Context) => out.push("menü".into()),
                Ok(Ev::Mine(n)) => out.push(format!("parmak{n}")),
                Ok(Ev::Turn(_, y)) => out.push(format!("kay{y}")),
                Ok(Ev::Spare(k, m)) => out.push(format!("boş{k}{m}")),
                Ok(_) => {}
                Err(_) if !sent && last.as_ref().is_some_and(|s| s.raw) => {
                    (sent, hurt) = (true, vec![]);
                    let m = |kind, x: f32, y: f32, button, held, finger| Cmd::Mouse(Mouse { kind, x, y, button, held, mods: 0, by: (0.0, 120.0), finger });
                    let k = |name: &str, code: &str, num, down, again, mods| Cmd::Press(Press { down, name: name.into(), code: code.into(), num, mods, again, text: Some(name.into()).filter(|n: &String| n.len() == 1 && down), ..Press::default() });
                    for c in [m(Act::Move, 40.0, 40.0, 0, 0, 0), m(Act::Down, 40.0, 40.0, 0, 1, 0), m(Act::Move, 60.0, 40.0, 0, 1, 0), m(Act::Up, 700.0, 40.0, 0, 0, 0), m(Act::Wheel, 100.0, 250.0, 0, 0, 0), m(Act::Wheel, 540.0, 300.0, 0, 0, 0)] { p.send(c).unwrap() }
                    for _ in 0..2 { for a in [Act::Down, Act::Up] { p.send(m(a, 540.0, 40.0, 0, (a == Act::Down) as u8, 0)).unwrap() } }
                    for (x, y) in [(100.0, 250.0), (540.0, 300.0)] { p.send(m(Act::Down, x, y, 2, 2, 0)).unwrap(); p.send(m(Act::Up, x, y, 2, 0, 0)).unwrap() }
                    for c in [m(Act::Down, 70.0, 40.0, 0, 1, 1), m(Act::Up, 70.0, 40.0, 0, 0, 1), k("a", "KeyA", 65, true, true, 2), k("a", "KeyA", 65, false, false, 0), k("ArrowDown", "ArrowDown", 40, true, false, 0), k("Q", "KeyQ", 81, true, false, 2)] { p.send(c).unwrap() }
                }
                Err(_) => if out.len() > 4 { break },
            }
        }
        assert_eq!(out, ["kay120", "menü", "parmak1", "boşArrowDown0", "40 pointerdown gotpointercapture pointerup lostpointercapture w120 click click dblclick pointerdown2 gotpointercapture2 pointerup2 lostpointercapture2 a65KeyAr s -a ArrowDown40ArrowDown Q81KeyQs", "boşQ2"].map(|x| x.replace("r s", "rs")));
        assert!(!hurt.is_empty() && hurt.iter().all(|h| h.0.w < 200.0 && h.0.h < 80.0), "{hurt:?}");
    }

    #[test]
    fn scripts_run() {
        let (t, o) = play("https://deneme.test/a/", &[], "<title>ilk</title><button id=b>bas</button><p id=o>boş</p><noscript>betiksiz</noscript><script>let n=0;b.onclick=e=>{n++;o.textContent='sayı '+n;if(n==1)setTimeout(()=>{document.title='yeni';history.pushState({},'','?s=2');o.textContent='bitti '+location.search},50)}</script>", &["bas"], "bitti ?s=2", 10);
        assert!(t.contains("bitti ?s=2") && !t.contains("betiksiz"), "{t} {o:?}");
        assert!(o.contains(&"başlık yeni".to_string()) && o.contains(&"adres https://deneme.test/a/?s=2 true".to_string()), "{o:?}");
        // Adres vermeden açılan kayıt da kayıttır: geri gidince önceki siteye değil ilk duruma dönülür
        let (t, o) = play("https://deneme.test/a/", &[], "<p id=o>boş</p><script>history.replaceState({k:1},'');history.pushState({k:2},'');const n=history.length;onpopstate=e=>o.textContent=['durum',e.state.k,history.state.k,n].join(' ');history.back()</script>", &[], "durum", 10);
        assert!(t.contains("durum 1 1 2") && o.contains(&"adres https://deneme.test/a/ true".to_string()) && o.contains(&"geç -1".to_string()), "{t} {o:?}");
        // Dinleyici engellerse bağlantı açılmaz; engellemezse açılır
        let (_, o) = play("https://deneme.test/", &[], "<a href=/x onclick='return false'>dur</a><br><a href=/y>geç</a>", &["dur", "geç"], "aç", 10);
        assert_eq!(o.iter().filter(|x| x.starts_with("aç")).collect::<Vec<_>>(), ["aç https://deneme.test/y false"]);
        // Form: submit olayı ve betiğin değiştirdiği değer
        let (_, o) = play("https://deneme.test/", &[], "<form action=/ara><input name=q value=a><button>Gönder</button></form><script>document.forms[0].addEventListener('submit',e=>{e.target.elements.q.value='ç'})</script>", &["Gönder"], "aç", 10);
        assert!(o.iter().any(|x| x == "aç https://deneme.test/ara?q=%C3%A7 false"), "{o:?}");
    }

    #[test]
    fn logins_are_filled() {
        let run = |addr: &str, host: &str| {
            let (tx, rx) = channel();
            let p = start(ctx().0, false, move |e| drop(tx.send(e)));
            p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
            let u = Url::parse(addr).unwrap();
            let html = "<form><input name=ara></form><form><input name=eposta><input type=password name=p></form><p id=o></p><script>document.querySelector('[type=password]').addEventListener('input',e=>{o.textContent='olay '+e.target.value.length})</script>";
            let head = [("content-type".to_string(), "text/html".to_string())].into();
            p.send(Cmd::Net(0, What::Page(Ok(Resp { url: u.clone(), status: 200, head, body: html.into(), file: None }), u))).unwrap();
            // Betikler dinlemeye başlasın
            std::thread::sleep(Duration::from_millis(1500));
            p.send(Cmd::Fill(Box::new(crate::vault::Login { host: host.into(), https: true, user: "ali".into(), pass: "dört".into() }))).unwrap();
            let (mut t, end) = (String::new(), Instant::now() + Duration::from_secs(4));
            while let Ok(e) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                if let Ev::Scene(s) = e { t = s.list.items.iter().filter_map(|i| if let It::Text { text, .. } = i { Some(text.to_string()) } else { None }).collect::<Vec<_>>().join(" ") }
                if t.contains("olay") { break }
            }
            t
        };
        assert_eq!(run("https://www.deneme.test/giris", "deneme.test").trim(), "ali •••• olay 4");
        for (a, h) in [("https://kotu.test/", "deneme.test"), ("http://deneme.test/", "deneme.test")] { assert_eq!(run(a, h).trim(), "", "{a}") }
    }

    #[test]
    fn scripts_are_limited() {
        let deep = "[".repeat(200_000);
        let chain = "!".repeat(500_000);
        let cases: Vec<(&str, String)> = vec![
            ("sonsuz döngü", "for(;;);".into()),
            ("yakalanan sonsuz döngü", "for(;;){try{for(;;){}}catch(e){}finally{continue}}".into()),
            ("söz döngüsü", "(function f(){Promise.resolve().then(f)})()".into()),
            ("zamanlayıcı fırtınası", "function f(){for(let i=0;i<50;i++)setTimeout(f,0)}f()".into()),
            ("özyineleme", "function f(){f()}try{f()}catch{};[1].map(function g(){[1].map(g)})".into()),
            ("bellek", "let a=[];for(;;)a.push(new Array(1000).fill('x'))".into()),
            ("dev metin", "let s='x';for(;;)s+=s".into()),
            ("tekrar", "'x'.repeat(2**30-1)".into()),
            ("derin kaynak", deep.clone()),
            ("derin eval", format!("eval('{deep}')")),
            ("zincir", format!("{chain}1")),
            ("derin belge", "let e=document.body;for(let i=0;i<5000;i++){const d=document.createElement('div');e.append(d);e=d}e.textContent='x'".into()),
            ("çok düğüm", "for(let i=0;i<400000;i++)document.body.append(document.createElement('i'))".into()),
            ("kendini besleyen", "new MutationObserver(()=>document.body.append('x')).observe(document.body,{childList:true});document.body.append('y')".into()),
            ("yapıyı bozan", "document.documentElement.remove();document.write('<p>z');Node.prototype.appendChild=null;Array.prototype.push=null;Object.prototype.x=1".into()),
            ("ölçü döngüsü", "for(let i=0;i<300;i++){document.body.append('a ');document.body.offsetHeight}".into()),
        ];
        for (n, s) in cases {
            let t = Instant::now();
            let (x, o) = play("https://deneme.test/", &[], &format!("<p>duran metin</p><script>{s}</script><script>document.title='sonraki'</script>"), &[], "gerek", 20);
            // İşçi ayakta kaldı ve sayfayı değerlendirebildi
            assert!(!o.contains(&"ÇÖKTÜ".to_string()) && (o.iter().any(|x| x.starts_with("gerek")) || x.len() > 100), "{n}: {o:?}");
            eprintln!("{n}: {:?} {:?} bellek {} MB", t.elapsed(), o.iter().filter(|x| x.starts_with("gerek")).collect::<Vec<_>>(), crate::MEM.allocated() >> 20);
        }
        // Yazısı duran sayfa öbür motora kendiliğinden geçmez, yalnızca önerilir
        let (_, o) = play("https://deneme.test/", &[], &format!("<p>{}</p><script>for(;;);</script>", "Okunan uzun metin. ".repeat(30)), &[], "", 14);
        assert!(o.iter().any(|x| x.starts_with("öneri")) && !o.iter().any(|x| x.starts_with("gerek")), "{o:?}");
        // Betik takılsa da sekme yeni sayfa açabilir
        let (t, _) = play("https://deneme.test/", &[], "<p>sağlam</p><script>document.body.append(' çalışıyor')</script>", &[], "çalışıyor", 10);
        assert!(t.contains("sağlam"));
    }

    #[test]
    fn scripts_are_fenced() {
        let (p, log) = serve(|q| match q {
            "/acik" => ("Access-Control-Allow-Origin: *\r\n".into(), "herkese".into()),
            "/kapali" => (String::new(), "GIZLI-VERI".into()),
            "/k.js" => (String::new(), "document.getElementById('o').textContent+=' dosya'".into()),
            _ => ("Set-Cookie: gizli=1; HttpOnly\r\nSet-Cookie: acik=2\r\n".into(), "ok".into()),
        });
        let here = format!("http://127.0.0.1:{p}/");
        let show = "const y=t=>o.textContent+=' '+t;";
        // Aynı kaynak: çerezler gelir, HttpOnly olan betiğe görünmez ve betikle ezilemez
        let (t, _) = play(&here, &[], &format!("<p id=o></p><script>{show}fetch('/c').then(r=>r.text()).then(x=>{{document.cookie='gizli=calinti';y(x+' ['+document.cookie+'] son')}})</script>"), &[], "son", 10);
        assert!(t.contains("[acik=2]"), "{t}");
        // Başka kaynak: yalnızca izin verilen yanıt okunur, çerez gitmez
        let far = format!("http://localhost:{p}");
        let (t, _) = play(&here, &[], &format!("<p id=o></p><script>{show}(async()=>{{for(const u of ['{far}/acik','{far}/kapali'])try{{y(await(await fetch(u)).text())}}catch{{y('engel')}}for(const u of ['file:///etc/passwd','kizil:ayarlar'])try{{y(await(await fetch(u)).text())}}catch{{y('yok')}}y('son')}})()</script>"), &[], "son", 10);
        assert!(t.contains("herkese engel yok yok son"), "{t}");
        // Satır sonu ile istek bölme ve korunan başlıklar
        let (t, _) = play(&here, &[], &format!("<p id=o></p><script>{show}fetch('/b',{{headers:{{'X-A':'1\\r\\nEk: kotu'}}}}).then(()=>y('gitti'),()=>y('bozuk'));fetch('/b',{{headers:{{'Host':'baska.com','X-Iyi':'evet','Cookie':'a=b'}}}}).then(()=>y('son'),()=>y('son'))</script>"), &[], "son", 10);
        let l = log.lock().unwrap().iter().find(|q| q.starts_with("GET /b ")).cloned().unwrap_or_default();
        assert!(t.contains("bozuk") && l.contains("x-iyi: evet") && !l.contains("kotu") && !l.contains("baska.com") && !l.contains("a=b"), "{l}");
        // İnternetteki sayfa ev ağına istek gönderemez
        let n = log.lock().unwrap().len();
        let (t, _) = play("https://deneme.test/", &[], &format!("<p id=o></p><script>{show}fetch('http://127.0.0.1:{p}/acik').then(()=>y('girdi'),()=>y('engel'));new Image().src='http://127.0.0.1:{p}/r'</script>"), &[], "engel", 10);
        assert!(t.contains("engel") && log.lock().unwrap().len() == n, "{t}");
        // Kullanıcı dokunmadan yeni sekme açılamaz, ev ağına gidilemez
        let (_, o) = play("https://deneme.test/", &[], "<p>x</p><script>open('https://reklam.test');location='http://192.168.1.1/kapat';location='file:///c:/';alert('m')</script>", &[], "", 3);
        assert!(!o.iter().any(|x| x.starts_with("aç")) && o.iter().any(|x| x == "ileti Sayfa diyor ki: m"), "{o:?}");
        // Sitenin betik kuralı ve dosya bütünlüğü
        let csp = [("content-security-policy", "script-src 'nonce-abc'")];
        let (t, _) = play(&here, &csp, "<p id=o>x</p><script>o.textContent+=' kacak'</script><script nonce=abc>o.textContent+=' izinli'</script><script src=/k.js></script><img src=/yok onerror=\"o.textContent+=' satirici'\">", &[], "", 3);
        assert!(t.contains("izinli") && !t.contains("kacak") && !t.contains("dosya") && !t.contains("satirici"), "{t}");
        let (t, _) = play(&here, &[], "<p id=o>x</p><script src=/k.js integrity=sha256-AAAA></script>", &[], "", 3);
        assert!(!t.contains("dosya"), "{t}");
        let (t, _) = play(&here, &[], "<p id=o>x</p><script src=/k.js></script>", &[], "dosya", 10);
        assert!(t.contains("dosya"));
    }

    #[test]
    fn verdicts() {
        let long = "okunacak uzun bir yazı ".repeat(60);
        // Betik sayfayı boşaltırsa sayfa betiksiz hâliyle geri gelir
        let (t, _) = play("https://deneme.test/", &[], &format!("<p>{long}</p><script>setTimeout(()=>{{document.body.innerHTML=''}},100)</script>"), &[], "", 5);
        assert!(t.contains("okunacak"), "{t}");
        for (n, h) in [("iskelet", "<div id=app></div><script type=module src=/a.js></script>"), ("uyarı", "<h1>JavaScript is disabled</h1><p>In order to continue, we need to verify that you're not a robot. This requires JavaScript.</p>"), ("denetim", "<title>Just a moment...</title><p>x"), ("gizli", "<style>.g{opacity:0;animation:gel 1s forwards}</style><p>Üst bölüm</p><h1 class=g>Bu başlık canlandırmayla açılacaktı ama açılmadı</h1><section style=visibility:hidden>Bu bölüm de kaydırınca görünecekti, o da görünmedi</section><p>Alttaki kısa yazı burada"), ("kayıp modül", "<div id=app></div><script type=module>import {x} from '/yok.js';document.body.append('x')</script>")] {
            assert!(play("https://deneme.test/", &[], h, &[], "gerek", 8).1.iter().any(|x| x.starts_with("gerek")), "{n}");
        }
        assert!(!play("https://deneme.test/", &[], &format!("<p>{long}</p><script>let a=1</script>"), &[], "", 4).1.iter().any(|x| x.starts_with("gerek")));
    }

    /// Bunlar yüzünden sayfa öteki motora bırakılmaz
    #[test]
    fn stays() {
        let must = |h: &str, s| { let l = play("https://deneme.test/", &[], h, &[], "", s).1; (l.iter().any(|x| x.starts_with("gerek")), l.iter().any(|x| x.starts_with("öneri"))) };
        let p = "<p>Bu sayfada okunacak bir haber, altında da oynatılmamış bir video ve gömülü bir çerçeve var.</p>";
        for h in [
            format!("{p}<video width=600 height=400 src=/v.mp4></video><iframe width=600 height=300 src=https://baska.test/></iframe><script>1</script>"),
            "<canvas id=c width=400 height=300></canvas><script>c.getContext('2d').fillRect(0,0,400,300)</script>".into(),
            "<input placeholder=Ara><script>1</script>".into(),
        ] { assert_eq!(must(&h, 4), (false, false), "{h}") }
        assert_eq!(must("<form><input name=u><input type=password name=p></form><p>Hoş geldin, lütfen giriş yap", 4), (false, false), "oturumlar saklandığından giriş sayfası da burada kalır");
    }

    /// Belge, seçici, gölge ağacı ve biçim sayfası davranışları; sayfa kendi kendini denetler (Chrome'da da geçer)
    #[test]
    fn dom_behaves() {
        let (_, o) = play("https://deneme.test/", &[], include_str!("dom_deneme.html"), &[], "HEPSİ", 3);
        assert!(o.iter().any(|x| x.starts_with("başlık HEPSİ TAMAM")), "{o:?}");
    }

    /// `<script>` öğesi olmayan sayfa da `<body onload>` ile formunu gönderir; adlı form belgenin alanıdır
    #[test]
    fn body_handlers() {
        let h = "<body onload=\"document.f2.kod.value='7';document.title='SONUÇ '+[typeof onload,document.body.onload===window.onload,'f2' in document,document.f2===document.forms[0],document.yok]\"><form name=f2><input name=kod></form>";
        let (_, o) = play("https://deneme.test/", &[], h, &[], "SONUÇ", 3);
        assert!(o.iter().any(|x| x == "başlık SONUÇ function,true,true,true,"), "{o:?}");
        assert!(active(b"<body\nONLOAD = 'x()'>") && !active(b"<p>a on b = 3, one=1</p>"));
    }

    /// Sayfa içi kaydırma, yapışkan başlık, görünürlük/boyut gözcüleri, sayaç ve tablosuz hücre
    #[test]
    fn inner_scroll() {
        let h = "<style>body{margin:0}.k{height:200px;width:300px;overflow:auto}.k p{margin:0;height:50px}h4{position:sticky;top:0;margin:0;height:20px}.c{display:table-cell;width:40px}.g{height:0;overflow:hidden}.g div{height:70px}</style>\
            <div class=k id=k><h4 id=b>B</h4></div><div class=c id=c1>a</div><div class=c id=c2>b</div><div class=g id=g><div></div></div><div style='height:3000px'></div><p id=son>son</p>\
            <script>for(let i=0;i<20;i++){const p=document.createElement('p');p.textContent='satır'+i;k.append(p)}let o=[];k.addEventListener('scroll',()=>o.push('kay'+k.scrollTop));\
            new IntersectionObserver(l=>l.forEach(e=>o.push(e.target.id+e.isIntersecting))).observe(son);new ResizeObserver(l=>o.push('boy'+l[0].contentRect.height)).observe(g);\
            k.scrollTop=300;k.scrollLeft=9;let ust=k.querySelectorAll('p')[6].getBoundingClientRect().top;\
            setTimeout(()=>{g.style.height=g.scrollHeight+'px'},100);setTimeout(()=>{k.scrollTop=1e6;\
            document.title='SONUÇ '+[k.scrollTop,k.scrollHeight,k.clientHeight,ust,b.getBoundingClientRect().top,c2.getBoundingClientRect().left,g.scrollHeight,o].join()},500)</script>";
        let (s, o) = play("https://deneme.test/", &[], h, &[], "SONUÇ", 3);
        let t = o.iter().find(|x| x.starts_with("başlık SONUÇ")).expect("sonuç yok");
        assert!(t.starts_with("başlık SONUÇ 820,1020,200,20,0,40,70,"), "{t}");
        for x in ["kay300", "sonfalse", "boy0", "boy70"] { assert!(t.contains(x), "{x}: {t}") }
        // Uygulama düzeni: ekran boyunda esnek kutu ve ızgaradaki alanlar kendi içinde kayar
        let app = "<style>body{margin:0}.a{display:flex;height:300px}.b{display:grid;height:200px;grid-template-rows:20px 1fr}.s{overflow-y:auto}.s div{height:900px}</style><div class=a><div class=s id=x><div></div></div></div><div class=b><p style='margin:0'></p><div class=s id=y><div></div></div></div><script>onload=()=>{document.title='SONUÇ '+[x.clientHeight,x.scrollHeight,y.clientHeight,y.scrollHeight]}</script>";
        let (_, o) = play("https://deneme.test/", &[], app, &[], "SONUÇ", 3);
        assert!(o.iter().any(|x| x == "başlık SONUÇ 300,900,180,900"), "{o:?}");
        assert!(s.contains("satır19") && s.contains("son"), "{s}");
    }

    #[test]
    fn modules() {
        let js = "Content-Type: text/javascript\r\n";
        let (p, log) = serve(move |q| (js.into(), match q {
            "/ana.js" => "import yaz,{say as s} from './ortak.js';import * as T from 'paket/tas.js';import {geri} from '/dongu.js';yaz('ana'+s()+T.t+geri());const m=await import('./gec.js');yaz(m.default+import.meta.url.slice(-6)+(await T.yan()).default);export {yaz}",
            "/ortak.js" => "let n=0;export const say=()=>++n;export default t=>{document.getElementById('o').textContent+=' '+t}",
            "/v/tas.js" => "export const t='taş';export const yan=()=>import('./yan.js')",
            "/v/yan.js" => "export default 'yandaki'",
            "/dongu.js" => "import {ikinci} from './dongu2.js';export const geri=()=>ikinci;",
            "/dongu2.js" => "import {geri} from './dongu.js';export const ikinci='döngü'",
            "/gec.js" => { std::thread::sleep(Duration::from_millis(200)); "import {say} from './ortak.js';export default 'geç'+say()" }
            _ => "throw 1",
        }.into()));
        let h = "<p id=o></p><script type=importmap>{\"imports\":{\"paket/\":\"/v/\"}}</script><script nomodule src=/eski.js></script><script type=module src=/ana.js></script><script type=module>import {say} from '/ortak.js';import yaz from '/ortak.js';yaz('iç'+say());import('/yok.js').catch(()=>import('/ana.js')).then(()=>yaz('bitti'))</script>";
        let (t, _) = play(&format!("http://127.0.0.1:{p}/"), &[], h, &[], "bitti", 10);
        // `import()` sayfanın değil, onu çağıran dosyanın klasöründe arar
        assert!(t.contains("ana1taş") && t.contains("ana.jsyandaki"), "{t}");
        // Her modül bir kez indirilir ve bir kez çalışır; eski tarayıcı betiği hiç istenmez
        let l = log.lock().unwrap();
        assert_eq!(l.iter().filter(|q| q.contains("/ortak.js")).count(), 1);
        assert!(!l.iter().any(|q| q.contains("/eski.js")) && (t.contains("iç2") || t.contains("iç1") || t.contains("iç3")), "{t}");
    }

    /// URL.createObjectURL ile hazırlanan dosyalar her yerde kullanılabilir
    #[test]
    fn blob_files() {
        let h = "<p id=o></p><p id=k>k</p><script>const y=t=>{o.textContent+=t+' '},u=(t,m)=>URL.createObjectURL(new Blob([t],{type:m}));let n=0;const say=t=>{y(t);if(++n==4)y('bitti')};\
            window.say=say;import(u('export default 5','text/javascript')).then(m=>say('modül'+m.default),()=>say('yok'));\
            const s=document.createElement('script');s.src=u('say(\"betik\")','text/javascript');document.head.append(s);URL.revokeObjectURL(s.src);\
            const l=document.createElement('link');l.rel='stylesheet';l.href=u('#k{color:rgb(1,2,3)}','text/css');l.onload=()=>say(getComputedStyle(k).color);document.head.append(l);\
            const i=new Image();i.onload=()=>say('resim'+i.naturalWidth);i.src=u('<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"7\" height=\"7\"></svg>','image/svg+xml');document.body.append(i)</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        assert!(["modül5", "betik", "rgb(1, 2, 3)", "resim7"].iter().all(|x| t.contains(x)), "{t}");
    }

    /// Yazı kutusunda seçme, üstüne yazma, kesme ve geri alma; satır içi olay kodu öğenin alanlarını görür
    #[test]
    fn field_selection() {
        let (tx, rx) = channel();
        let p = start(ctx().0, false, move |e| drop(tx.send(e)));
        p.send(Cmd::Size(900.0, 600.0, 1.0)).unwrap();
        let u = Url::parse("http://127.0.0.1:9/").unwrap();
        let h = "<input id=k value='bir iki uc' oninput='o.textContent=`[${value}]`'><p id=o>yok</p>";
        let head = HashMap::from([("content-type".to_string(), "text/html; charset=utf-8".to_string())]);
        p.send(Cmd::Net(0, What::Page(Ok(Resp { url: u.clone(), status: 200, head, body: h.into(), file: None }), u))).unwrap();
        let mut scene: Option<Arc<Scene>> = None;
        let mut copied = vec![];
        let mut wait = |want: &str| {
            let end = Instant::now() + Duration::from_secs(10);
            loop {
                match rx.recv_timeout(Duration::from_millis(200)) { Ok(Ev::Scene(s)) => scene = Some(s), Ok(Ev::Copy(t)) => copied.push(t), _ => {} }
                let at = scene.iter().flat_map(|s| &s.list.items).find_map(|i| if let It::Text { x, base, text, .. } = i { text.contains(want).then_some((*x, *base)) } else { None });
                if let Some(at) = at { return (at, copied.clone()) }
                assert!(Instant::now() < end, "{want} görünmedi");
            }
        };
        let key = |c: &str, mods| p.send(Cmd::Press(Press { down: true, name: c.into(), code: format!("Key{}", c.to_uppercase()), num: c.to_uppercase().as_bytes()[0] as u32, mods, again: false, side: 0, edit: None, text: None })).unwrap();
        let ((x, y), _) = wait("bir iki uc");
        // Çift tık ortadaki sözcüğü seçer
        for k in [Sweep::Down, Sweep::Word] { p.send(Cmd::Sweep(x + 28.0, y - 3.0, k)).unwrap() }
        key("x", 1);
        assert_eq!(wait("[bir uc]").1, ["iki"]);
        key("z", 1);
        wait("[bir iki uc]");
        key("a", 1);
        p.send(Cmd::Text("yeni".into())).unwrap();
        wait("[yeni]");
        key("z", 1);
        wait("[bir iki uc]");
    }

    /// Betiğin sonradan eklediği betikler, ön yükleme ve document.write: siteler sıralarına güvenir
    #[test]
    fn script_order() {
        let (p, _) = serve(move |q| {
            let slow = |ms, b: &str| { std::thread::sleep(Duration::from_millis(ms)); b.to_string() };
            match q {
                "/bir.js" => ("Content-Type: text/javascript\r\n".into(), slow(400, "window.Bir=1;y('bir')")),
                "/iki.js" => ("Content-Type: text/javascript\r\n".into(), "y('iki'+window.Bir)".into()),
                "/yaz.js" => ("Content-Type: text/javascript\r\n".into(), slow(300, "y('yazılan')")),
                "/son.js" => ("Content-Type: text/javascript\r\n".into(), "y('ardındaki')".into()),
                "/gec.css" => ("Content-Type: text/css\r\n".into(), "#k{color:rgb(1,2,3)}".into()),
                "/kagit.css" => ("Content-Type: text/css\r\n".into(), "#k{margin-left:7px}".into()),
                _ => (String::new(), String::new()),
            }
        });
        let h = "<link rel=preload as=style href=/gec.css onload=\"this.onload=null;this.rel='stylesheet'\"><link rel=stylesheet media=print href=/kagit.css onload=\"this.media='all'\"><p id=o></p><p id=k>k</p><script>const y=t=>{o.textContent+=t+' '};document.write('<script src=/yaz.js><\\/script>');document.write('<script>y(\"içteki\")<\\/script>')</script><script src=/son.js></script>\
            <script>for(const u of ['/bir.js','/iki.js']){const s=document.createElement('script');y(s.async);s.async=false;s.src=u;document.head.append(s)}\
            const t=setInterval(()=>{const c=getComputedStyle(k);if(o.textContent.includes('iki')&&c.color=='rgb(1, 2, 3)'&&c.marginLeft=='7px'){clearInterval(t);y('bitti')}},50)</script>";
        let (t, _) = play(&format!("http://127.0.0.1:{p}/"), &[], h, &[], "bitti", 12);
        assert!(t.contains("yazılan içteki ardındaki true true bir iki1 bitti"), "{t}");
    }

    /// Sunulardaki gibi: sayfada onlarca MP3 var, hepsi sırayla baştan sona çalınır; ilki sonradan yeniden çalınabilir.
    /// Dokunulmadan çalmaz
    #[test]
    fn many_mp3() {
        let b: Vec<String> = include_bytes!("../assets/deneme/ton.mp3").iter().map(|b| b.to_string()).collect();
        let h = format!("<p id=o>dur</p><button id=d>bas</button><script>const u=URL.createObjectURL(new Blob([new Uint8Array([{}])],{{type:'audio/mpeg'}}));\
            const l=Array.from({{length:28}},()=>{{const a=document.createElement('audio');a.preload='none';a.src=u;document.body.append(a);return a}});\
            const cal=(a)=>new Promise((ok,no)=>{{a.onended=()=>ok(a.duration);a.onerror=()=>no(Error('hata '+a.error.message));a.playbackRate=8;a.play().catch(no)}});\
            d.onclick=async()=>{{try{{let n=0;for(const a of [...l,l[0]])if(Math.abs(await cal(a)-1.5)<.05)n++;l[1].src='/yok.ogg';const e=await cal(l[1]).catch(()=>'ogg yok');o.textContent=[n,e,l[2].canPlayType('audio/mpeg'),MediaSource.isTypeSupported('audio/mpeg')].join('|')+' '+once+' bitti'}}catch(e){{o.textContent=e+' bitti'}}}};let once;l[3].play().catch(e=>{{once=e.name+' '+/interact with the document first/.test(e)}})</script>", b.join(","));
        let (t, _) = play("https://www.youtube.com/", &[], &h, &["bas"], "bitti", 60);
        assert!(t.contains("29|ogg yok|probably|false NotAllowedError true bitti"), "{t}");
    }

    /// Belgeye boş eklenip adresi ya da yazısı sonradan verilen betik de çalışır, ama bir kez
    #[test]
    fn late_scripts() {
        let (p, _) = serve(move |q| if q == "/" { Default::default() } else { ("Content-Type: text/javascript\r\n".into(), format!("y('{}')", &q[1..2])) });
        let h = "<p id=o></p><script id=ilk>var n=0;const y=t=>{o.textContent+=t;if(++n==5)setTimeout(()=>{o.textContent=[...o.textContent].sort().join('')+' '+gelen+' bitti'},300)};let gelen=0;\
            const mk=()=>{const s=document.createElement('script');s.onload=()=>gelen++;document.body.appendChild(s);return s};\
            const a=mk();a.src='/a.js';a.src='/x.js';const b=mk();b.setAttribute('src','/b.js');mk().textContent=\"y('c')\";mk().append(\"y('d')\");\
            const t=mk();t.type='text/sablon';t.src='/z.js';const e=mk();e.async=false;e.src='/e.js';ilk.src='/i.js';document.body.insertAdjacentHTML('beforeend','<script id=hic><\\/script>');hic.src='/h.js'</script>";
        let (t, _) = play(&format!("http://127.0.0.1:{p}/"), &[], h, &[], "bitti", 12);
        assert!(t.contains("abcde 3 bitti"), "{t}");
    }

    /// Parça parça yazılan belge tek belge gibi okunur; <head> içinde yazılan gövde öğesi görünür
    #[test]
    fn written_in_pieces() {
        let h = "<!doctype html><head><script>document.write('<b>baş</b>');document.write('<i>iki</i>')</script></head><body><p>ilk<script>document.write('bir ');document.write('iki');document.write('<table id=t><tr>');for(let i=0;i<3;i++)document.write('<td>'+i+'</td>');\
            t.title='x';document.write('</tr></table>');document.write('sonra<br');document.write('>alt')</script><p>orta<script>document.write('<scr'+'ipt>');document.write('window.B=(window.B||0)+1');document.write('</scr'+'ipt>');document.write('<div>ardı</div>')</script><p id=o>\
            <script>const a=document.body.innerHTML.replace(/<script>[^]*?<\\/script>/g,'');o.textContent=[B,a.slice(0,a.indexOf('<p id')).replace(/</g,'{')].join('|')+' bitti'</script>".replace("<\\\\/", "<\\/");
        let (t, _) = play("https://deneme.test/", &[], &h, &[], "bitti", 8);
        assert!(t.contains("1|{b>baş{/b>{i>iki{/i>{p>ilkbir iki{/p>{table id=\"t\" title=\"x\">{tbody>{tr>{td>0{/td>{td>1{/td>{td>2{/td>{/tr>{/tbody>{/table>sonra{br>alt{p>orta{/p>{div>ardı{/div> bitti"), "{t}");
    }

    /// Izgara yapılmış tablo satırının hücreleri sütunlarını doldurur; `flex-flow: wrap` yönü ilk hâline döndürür
    #[test]
    fn grid_rows_in_tables() {
        let h = "<!doctype html><style>*{margin:0;padding:0}table{border-collapse:collapse;display:block}tr{display:grid;grid-template-columns:200px 1fr}.f{display:flex;flex-direction:column;width:300px}.f{flex-flow:wrap}</style><table><tr><td id=a>bir<td>iki</table><div class=f><i>uzun</i><i id=y>kısa</i></div><p id=o><script>\
            const c=getComputedStyle(a);o.textContent=[a.offsetWidth,c.display,y.offsetLeft>0,getComputedStyle(y.parentNode).flexDirection].join('|')+' bitti'</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        assert!(t.contains("200|block|true|row bitti"), "{t}");
    }

    /// `text-box`: ilk satırın üstü ve son satırın altı kırpılır; `zoom` içinde `offsetWidth` ve hesaplanmış boylar büyütülmemiş gibidir
    #[test]
    fn trimmed_text() {
        let h = "<!doctype html><style>body{margin:0;font:20px/30px serif}.a{text-box:trim-both cap alphabetic}.b{text-box-trim:trim-end;text-box-edge:ex alphabetic}#z{zoom:.5;width:300px;padding:10px;font-size:20px}</style><div class=a id=a>Yazı</div><div id=n>Yazı</div><div class=b id=b>Yazı</div><div id=z>k</div><p id=o><script>\
            const g=e=>e.getBoundingClientRect(),s=getComputedStyle(z);o.textContent=[g(a).height>10&&g(a).height<16,g(n).height,g(b).height>18&&g(b).height<27,g(z).width,z.offsetWidth,z.clientHeight,s.fontSize,s.width].join('|')+' bitti'</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        assert!(t.contains("true|30|true|160|320|50|20px|300px bitti"), "{t}");
    }

    /// `zoom`: yazı, kutu, resim ve üstten gelen satır yüksekliği birlikte büyür, iç içe olanlar çarpılır (Chrome'un ölçüleri)
    #[test]
    fn zoomed_boxes() {
        let h = "<!doctype html><style>*{box-sizing:border-box}body{margin:8px;font:16px/20px serif}.z{zoom:.5;width:400px;padding:10px;border:2px solid;background:linear-gradient(red 10px,blue 40px)}.z p{margin:1em 0;font-size:1.5em}.z .r{font-size:24px;width:50%;height:3rem}.y{zoom:150%;width:100px;margin:10px}.n{zoom:2}</style>\
            <div class=z id=a><p id=b>yazı</p><div class=r id=c>iki<i id=d style='display:inline-block;width:calc(20px + 1em)'>x</i></div><svg id=e width=40 height=30></svg><div class=n id=g>ikişer</div></div><div class=y id=h>büyük</div><p id=o><script>\
            o.textContent=[...'abcdegh'].map(i=>{const r=document.getElementById(i).getBoundingClientRect();return i+[r.y,r.width,r.height].join()}).join(' ')+' bitti'</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        assert!(t.contains("b26,188,10 c48,94,24 d48,22,10 e72,20,15 g"), "{t}");
        assert!(t.contains(",188,20 h") && t.contains(",150,30 bitti"), "{t}");
    }

    /// Fareyle, odakla ve kutuyla açılan menüler; betikli ve betiksiz sayfada
    #[test]
    fn css_menus() {
        for js in ["", "<script>onclick=()=>1</script>"] {
            let h = format!("<!doctype html><style>.m{{height:40px;width:200px}}.m ul{{display:none;position:absolute;left:300px}}.m:hover ul,.t:focus-within ul{{display:block}}#c{{display:none}}#c:checked~nav{{display:block}}nav{{display:none}}</style>\
                <div class=m><a>Menü</a><ul><li>altbir</ul></div><div class=t><button>Aç</button><ul style='display:'><li>odakta</ul></div><style>.t ul{{display:none}}</style><input type=checkbox id=c><label for=c>Kutu</label><nav>kutumenü</nav>{js}");
            let see = |c: &[&str], w: &str| play("https://deneme.test/", &[], &h, c, w, 8).0;
            let t = see(&["@Menü"], "altbir");
            assert!(t.contains("altbir") && !t.contains("kutumenü") && !t.contains("odakta"), "{js} {t}");
            let t = see(&["@Menü", "@Kutu", "Kutu"], "kutumenü");
            assert!(t.contains("kutumenü") && !t.contains("altbir"), "{js} {t}");
            let t = see(&["Aç"], "odakta");
            assert!(t.contains("odakta"), "{js} {t}");
        }
    }

    /// Alanların kuralları: `:invalid`, `validity`, `invalid` olayı ve gönderilmeyen form
    #[test]
    fn form_rules() {
        let h = "<form id=f><input id=e type=email placeholder='' required><input id=n type=number min=2 max=9><input id=q pattern='[a-z]{2}'><input type=radio name=r required id=r1><input type=radio name=r id=r2><button id=b>git</button></form><p id=o><script>\
            const r=[],w=()=>r.push([...f.querySelectorAll(':invalid')].map(x=>x.id).join('')+(e.matches(':placeholder-shown')?'?':'')+f.checkValidity()+(e.validity.typeMismatch?'t':'')+(n.validity.rangeOverflow?'o':'')+(q.validity.patternMismatch?'p':''));\
            f.onsubmit=x=>{x.preventDefault();r.push('gönder')};f.addEventListener('invalid',x=>r.push('x'+x.target.id),true);\
            w();e.value='a';n.value='11';q.value='abc';r2.checked=true;b.click();w();e.value='a@b.co';n.value='3';q.value='ab';b.click();w();e.setCustomValidity('olmaz');w();o.textContent=r.join(' ')+' bitti'</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        assert!(t.contains("xe xr1 xr2 er1r2?false xe xn xq xe xn xq enfalsetop gönder true xe false bitti"), "{t}");
    }

    #[test]
    fn layers() {
        let h = "<style>@layer sifir,temel,parca;@layer parca{.p{color:rgb(1,0,0)}#a{width:11px}}@layer temel{.p{color:rgb(2,0,0);margin-top:5px!important}}@layer sifir{.p{margin-top:7px!important;height:3px}}div.b{width:12px}\
            @layer parca{@layer ic{.p{height:9px}}.p{height:8px}}@layer{.p{padding-left:4px}}.p{border-radius:3.40282e38px}</style><div id=a class='p b'>x</div><p id=o></p><script>const c=getComputedStyle(a);o.textContent=[c.color,c.marginTop,c.width,c.height,c.paddingLeft].join('|')+' bitti'</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        // Sonraki katman öncekini, katmansız kural hepsini, `!important`ta ise ilk katman yener; iç katman üstündekinden zayıftır
        assert!(t.contains("rgb(1, 0, 0)|7px|12px|8px|4px bitti"), "{t}");
    }

    /// Kitaplıkların her tarayıcıda bulduğu alışkanlıklar
    #[test]
    fn library_habits() {
        let h = "<link rel=stylesheet href='data:text/css,%23k%7Bcolor:rgb(4,5,6)%7D'><p id=o></p><p id=k>a</p><script>const r=[];\
            // zone.js: gözcünün yöntemleri `for in` ile bulunur
            const m=[];for(const n in new MutationObserver(()=>{}))m.push(n);r.push(m.includes('observe'));\
            r.push(Object.keys(document.querySelectorAll('p')).join());\
            setTimeout(()=>{r.push(getComputedStyle(k).color);o.textContent=r.join('|')+' bitti'},300)</script>";
        let (t, _) = play("https://deneme.test/", &[], h, &[], "bitti", 8);
        assert!(t.contains("true|0,1|rgb(4, 5, 6) bitti"), "{t}");
        // V8 ile açılan sayfanın ek nesneleri
        let h = "<p id=o></p><script>const r=[];const f=new FontFace('D','url(http://127.0.0.1:9/x)');document.fonts.add(f);r.push(document.fonts.size,matchMedia('(min-width:1px)').matches,performance.getEntriesByType('navigation')[0].type,typeof navigator.serviceWorker.register,Notification.permission);\
            getSelection().selectAllChildren(document.body);r.push(getSelection().rangeCount,new Intl.DateTimeFormat('tr',{month:'long',timeZone:'UTC'}).format(new Date(0)),[...new Intl.Segmenter('tr',{granularity:'word'}).segment('bir iki')].length,Intl.DateTimeFormat().resolvedOptions().timeZone);\
            document.fonts.load('16px D').catch(e=>[e.name]).then(l=>{r.push(l[0],f.status);o.textContent=r.join('|')+' bitti'})</script>";
        let (t, _) = play("https://www.youtube.com/", &[], h, &[], "bitti", 8);
        assert!(t.contains("1|true|navigate|function|denied|1|Ocak|3|Europe/Istanbul|NetworkError|error bitti"), "{t}");
    }

    /// Oynamayan YouTube videosu üç kez kaldığı yerden yüklenir, sonra öteki motor önerilir; video yürüyünce öneri kalkar
    #[test]
    fn heals_video() {
        let h = "<div id=movie_player><video></video></div><p id=o></p><script>const b=movie_player,v=b.querySelector('video');let t=40,n=0,e={code:3};\
            Object.defineProperties(v,{currentTime:{get:()=>t},paused:{get:()=>false},readyState:{get:()=>4},error:{get:()=>e}});\
            b.getPlayerResponse=()=>({playabilityStatus:{status:'OK'},videoDetails:{videoId:'abc'}});\
            b.loadVideoById=(x)=>{o.textContent+=x.videoId+' '+x.startSeconds+' ';if(++n==3)setTimeout(()=>{e=null;setInterval(()=>t++,500);setTimeout(()=>o.textContent+='bitti',3000)},5000);e=null;t++;setTimeout(()=>{if(n<3||t<50)e={code:3}},1500)};\
            e=null;t=41;setTimeout(()=>e={code:3},1500)</script>";
        let (t, o) = play("https://www.youtube.com/watch?v=abc", &[], h, &[], "bitti", 40);
        let need: Vec<_> = o.iter().filter(|x| x.starts_with("öneri") || x.starts_with("gerek")).collect();
        assert_eq!((t.matches("abc 4").count(), need.len()), (3, 2), "{t} {o:?}");
        assert!(need[1].split_whitespace().count() == 1 && need[0].contains("oynatılamadı"), "{o:?}");
    }

    /// YouTube kendi hata ekranını gösterdiğinde video durmuş ve hatasız görünür; yine kaldığı yerden yüklenir
    #[test]
    fn heals_error_screen() {
        let h = "<div id=movie_player><video></video><div class=ytp-error style='display:none'>Bir hata oluştu</div></div><p id=o></p><script>const b=movie_player,v=b.querySelector('video'),s=b.querySelector('.ytp-error');let t=43,bad=false;\
            Object.defineProperties(v,{currentTime:{get:()=>bad?0:t},paused:{get:()=>bad},readyState:{get:()=>bad?0:4},error:{get:()=>null}});setInterval(()=>{if(!bad)t+=.5},500);\
            b.getPlayerResponse=()=>({playabilityStatus:{status:'OK'},videoDetails:{videoId:'abc'}});b.getDebugText=()=>JSON.stringify({debug_error:'{\"errorCode\":\"net.badstatus\"}'});\
            b.loadVideoById=x=>{o.textContent+=x.videoId+' '+(x.startSeconds>=43&&x.startSeconds<50)+' ';bad=false;s.style.display='none';setTimeout(()=>o.textContent+='bitti',4000)};\
            setTimeout(()=>{bad=true;s.style.display='block'},2500)</script>";
        let (t, o) = play("https://www.youtube.com/watch?v=abc", &[], h, &[], "bitti", 20);
        assert!(t.contains("abc true bitti") && !o.iter().any(|x| x.starts_with("öneri") || x.starts_with("gerek")), "{t} {o:?}");
    }

    #[test]
    fn text_shadow() {
        let red = |css: &str| {
            let s = open(&format!("<p style='font:40px Arial;color:transparent;{css}'>Kızıl</p>"), 400.0).0.unwrap();
            assert_eq!(s.list.items.iter().filter(|i| matches!(i, It::Text { .. })).count(), 1);
            let mut c = paint::Canvas::new(400, 200);
            c.draw(&s.list.items, &mut Shaper::new(ctx().0.fonts.clone()), &s.pics, 1.0, 0.0, 0.0);
            c.px.iter().filter(|p| **p >> 16 == 255 && **p & 255 < 250).count()
        };
        let (none, sharp, soft) = (red(""), red("text-shadow:2px 2px red"), red("text-shadow:0 0 8px red"));
        assert!(none == 0 && sharp > 300 && soft > sharp * 2, "{none} {sharp} {soft}");
        assert_eq!(red("text-shadow:1px 1px red;text-shadow:none"), 0);
    }
    /// Katmanları birbirinden çıkarılan maske: yalnız kenarı görünen renkli çerçeve, altındaki simgeyi örtmez
    #[test]
    fn mask_layers() {
        let at = |css: &str| {
            let s = open(&format!("<body style='margin:0'><div style='width:60px;height:40px;box-sizing:border-box;border:4px solid transparent;background:linear-gradient(red,red) border-box;background-origin:border-box;{css}'></div>"), 400.0).0.unwrap();
            let mut c = paint::Canvas::new(80, 60);
            c.draw(&s.list.items, &mut Shaper::new(ctx().0.fonts.clone()), &s.pics, 1.0, 0.0, 0.0);
            [(1, 20), (30, 20), (58, 20)].map(|(x, y): (usize, usize)| c.px[y * 80 + x] & 255 < 40)
        };
        assert_eq!(at(""), [true; 3]);
        let two = "-webkit-mask:linear-gradient(#fff 0 0) border-box,linear-gradient(#fff 0 0) padding-box;mask:linear-gradient(#fff 0 0) border-box,linear-gradient(#fff 0 0) padding-box;";
        assert_eq!(at(two), [true; 3]);
        assert_eq!(at(&format!("{two}-webkit-mask-composite:xor;mask-composite:exclude")), [true, false, true]);
        assert_eq!(at(&format!("{two}mask-composite:subtract")), [true, false, true]);
        assert_eq!(at(&format!("{two}mask-composite:intersect")), [false, true, false]);
        assert_eq!(at("mask-image:linear-gradient(#fff 0 0);mask-clip:padding-box"), [false, true, false]);
    }
    #[test]
    fn crash_is_contained() {
        let (tx, rx) = channel();
        let p = start(ctx().0, false, move |e| drop(tx.send(e)));
        p.send(Cmd::Boom).unwrap();
        // Çökme bildirilir ve aynı sekme yeni sayfa açabilir
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Ev::Crash)));
        p.send(Cmd::Own(Url::parse("kizil:baslat").unwrap(), "<p>iyi".into())).unwrap();
        assert!((0..5).any(|_| matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Ev::Scene(_)))));
    }

    #[test]
    fn isolation() {
        // Sayfa kizil: ve file: adreslerine bağlanamaz, resim isteyemez
        let s = open("<a href='kizil:kaydet?dns=x'>k</a><a href='file:///c:/x'>f</a><a href='/iyi'>i</a><img src='file:///c:/a.png'><img src='kizil:x'>", 500.0).0.unwrap();
        let l: Vec<&String> = s.links.values().filter(|l| !l.is_empty()).collect();
        assert_eq!(l, ["https://deneme.test/iyi"]);
        // Kendiliğinden yönlendirme modeme istek gönderemez: sayfa olduğu yerde kalır
        assert!(open("<meta http-equiv=refresh content='0;url=http://192.168.1.1/kapat'><p>x", 500.0).0.is_some());
        assert!(s.list.items.iter().all(|i| !matches!(i, It::Img(_, k, ..) if k.contains("file") || k.contains("kizil"))));
    }

    /// Reklam gidince tıklanabilir boş yer kalmaz; gerçek bağlantılar kalır
    #[test]
    fn ads_leave_nothing_clickable() {
        let html = "<style>a{display:block;height:250px}#w{height:282px}</style><p>üst</p>
            <div id=w><div><a rel='sponsored nofollow' href=https://magaza.test/><span><img src='data:,' alt='Kampanya'></span><span>Reklam</span></a></div></div>
            <div><a href=https://magaza.test/2><img src=https://doubleclick.net/a.png alt=Fırsat></a></div>
            <p>alt</p><a rel=sponsored href=https://magaza.test/3>ortaklık bağlantısı</a><a href=/reklam>Reklam</a><a href=/logo><img src='data:,' alt=Logo></a>";
        let run = |on: bool| {
            let c = ctx().0;
            c.net.adblock.store(on, Relaxed);
            *c.net.block.write().unwrap() = net::Block::load();
            let (tx, rx) = channel();
            let p = start(c, false, move |e| drop(tx.send(e)));
            p.send(Cmd::Size(900.0, 3000.0, 1.0)).unwrap();
            p.send(Cmd::Net(0, What::Page(Ok(Resp { url: Url::parse("https://deneme.test/").unwrap(), status: 200, head: HashMap::from([("content-type".into(), "text/html; charset=utf-8".into())]), body: html.as_bytes().to_vec(), file: None }), Url::parse("https://deneme.test/").unwrap()))).unwrap();
            let mut last = None;
            while let Ok(e) = rx.recv_timeout(Duration::from_secs(2)) {
                if let Ev::Scene(s) = e { last = Some(s) }
            }
            let s = last.unwrap();
            let mut l: Vec<String> = s.list.hits.iter().filter_map(|h| s.links.get(&h.1).cloned()).collect();
            l.sort();
            l.dedup();
            (l, at(&s, "alt").1 - at(&s, "üst").1)
        };
        let (l, gap) = run(true);
        assert_eq!(l, ["https://deneme.test/logo", "https://deneme.test/reklam", "https://magaza.test/3"]);
        assert!(gap < 100.0, "boşluk kaldı: {gap}");
        // Engelleyici kapalıyken sayfaya dokunulmaz
        assert!(run(false).0.iter().any(|l| l == "https://magaza.test/"));
    }

    /// Değişen bölümü yeniden kuran yerleşim, sayfayı baştan kuranla her adımda aynı sonucu vermelidir:
    /// iki sayfaya aynı rastgele değişiklikler yapılır, biri hep baştan hesaplanır. `FARK=tohum,adet,adım` ile uzatılır
    #[test]
    fn piecewise_layout() {
        const CSS: &str = "body{margin:8px;font:16px/1.3 sans-serif;--k:3px}.a{color:red}.b{padding:5px}.c{margin:10px 0}.d{display:flex;gap:4px}.e{float:left;width:80px}.f{position:relative;left:3px;top:4px}
            .g{display:grid;grid-template-columns:1fr 2fr}.h{position:absolute;right:5px;top:5px}.i{display:inline-block;width:50%}.j{overflow:auto;height:60px}.k{font-size:1.3em;padding-left:var(--k,2px)}.l{text-decoration:underline;opacity:.5}
            .m{display:none}.n{flex:1;min-width:0}.o{display:table}.p{position:sticky;top:0}.q{transform:translate(5px,5px) scale(1.5)}.r{height:50%}.s{max-width:120px;margin:0 auto}.t{counter-reset:k;color:inherit;padding:inherit}
            .u::before{counter-increment:k;content:counter(k) '. '}.v{display:contents}.w{aspect-ratio:2;width:50px}.x{display:list-item;list-style:square inside}.y{white-space:pre}.z{flex-wrap:wrap;flex-direction:column;height:90px}
            .A{position:fixed;bottom:0;left:0}.B{clear:both;text-align:center}.C{float:right;margin:4px}.D{display:inline-flex;align-items:flex-end}.E{border:2px solid;border-inherit:1px;box-sizing:border-box;width:60%}.F{--k:12px}.G{visibility:hidden}
            .H{margin-top:-6px;overflow:hidden}.I{height:120px;width:30em}.J{flex:0 0 40%;align-self:center}.K{min-height:3em;line-height:2}.L{background:linear-gradient(red,blue);border-radius:10%}.M{list-style:decimal inside}
            .a .b{font-weight:bold}.a>.c{border:1px solid}.b+.c{background:#eee}.c~.d{border-left:3px solid blue}.a:first-child{margin-left:7px}li:nth-child(2n){color:green}.d:last-child{padding:9px}:empty{min-height:3px}
            .e:not(.f){letter-spacing:1px}.g:has(.h){padding-top:11px}[data-x]{text-transform:uppercase}[data-x='2']{width:70%}.a:has(>.b) .c{text-indent:4px}.f:nth-last-child(2){margin-bottom:8px}#i1{--k:20px;font-style:italic}
            .n:only-child{height:40px}p:first-of-type{color:blue}.b:not(:has(p)) span{color:purple}.d>:nth-child(3n+1){margin-right:6px}#i2 .k,#i2~.k{font-size:9px}input::placeholder{color:pink}.a input::placeholder{color:navy}.L::after{content:attr(title) ' son';display:block}
            ::slotted(.a){margin:3px}details[open]{padding:4px}.c :is(.k,.l)>b{font-size:20px}.a.b.c{width:auto}ul:empty+*{color:teal}.K:has(+.H){padding-bottom:13px}
            .a:hover{padding-left:12px}.b:hover>.c{display:block}.d:focus-within{border-top:2px solid}.e:focus{width:55px}:checked+*{margin-left:9px}.g:has(:checked){color:olive}:invalid{height:41px}input:not(:placeholder-shown){width:77px}.c:not(:hover)+.k{letter-spacing:2px}.m:target{display:block}";
        const CLASSES: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLM";
        struct Dice(u64);
        impl Dice {
            fn roll(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as usize % n.max(1) }
            fn pick<'a>(&mut self, l: &[&'a str]) -> &'a str { l[self.roll(l.len())] }
            fn class(&mut self) -> String { (0..self.roll(4)).map(|_| CLASSES.as_bytes()[self.roll(CLASSES.len())] as char).map(String::from).collect::<Vec<_>>().join(" ") }
            fn words(&mut self) -> String { (0..1 + self.roll(9)).map(|_| self.pick(&["ev", "okul", "İstanbul", "a", "çok uzun bir yazı", "kitap", "1234567890", "x\ny"])).collect::<Vec<_>>().join(" ") }
            fn sheet(&mut self) -> String {
                let c: Vec<_> = (0..3).map(|_| CLASSES.as_bytes()[self.roll(CLASSES.len())] as char).collect();
                let on = self.pick(&["", " ", ">", "+", "~", ",", ":host ", "::slotted(b),", ":empty,", " :nth-child(2),", "::before{content:'z'}"]);
                format!("<style>.{}{on}.{}{{{}}}@media (min-width:600px){{.{}{{padding-right:6px}}}}</style>", c[0], c[1], self.pick(&["color:lime", "display:block", "margin-left:5px", "width:44%", "--k:9px", "font-weight:900", "position:relative"]), c[2])
            }
            fn html(&mut self, deep: usize) -> String {
                let mut o = String::new();
                for _ in 0..1 + self.roll(3) {
                    let at = format!("class='{}'{}", self.class(), match self.roll(12) { 0 => " data-x=1", 1 => " data-x=2", 2 => " id=i1", 3 => " id=i2", 4 => " style='width:90px;margin:2px'", 5 => " title=t", _ => "" });
                    let t = self.words();
                    o += &match self.roll(if deep == 0 { 10 } else { 25 }) {
                        0 | 1 => t,
                        2 => format!("<br>{t}"),
                        3 => format!("<img {at} src=r{}.png alt=resim>", self.roll(4)),
                        4 => format!("<input {at} {}>", self.pick(&["placeholder=yaz", "placeholder=yaz required", "type=checkbox", "type=checkbox checked", "type=radio name=r"])),
                        5 => format!("<button {at}>{t}</button>"),
                        6 => format!("<textarea {at}>{t}</textarea><select {at}><option>bir<option selected>iki</select>"),
                        7 => format!("<svg {at} width=20 height=10><rect width=5 height=5 fill=red /></svg>"),
                        8 => format!("<b>{t}</b><!-- -->"),
                        9 => self.sheet(),
                        24 => format!("<span {at}>{t}{}</span>", self.html(deep - 1)),
                        11 => format!("<ul {at}><li>{t}<li {at}>{}</ul>", self.html(deep - 1)),
                        12 => format!("<table {at}><tr><td>{t}<td {at}>{}<tr><td colspan=2>{t}</table>", self.html(deep - 1)),
                        13 => format!("<details {at} {}><summary>{t}</summary>{}</details>", self.pick(&["", "open"]), self.html(deep - 1)),
                        14 => format!("<p {at}>{t}</p>"),
                        15 => format!("<div {at}><template shadowrootmode=open>{}<i>g</i><slot></slot><slot name=n></slot></template>{t}{}</div>", if self.roll(2) == 0 { self.sheet() } else { String::new() }, self.html(deep - 1)),
                        _ => format!("<div {at}>{}</div>", self.html(deep - 1)),
                    };
                }
                o
            }
        }
        // Yuvarlama payıyla aynı: toplama sırası değişince son basamak oynayabilir
        fn same(a: &dyn std::fmt::Debug, b: &dyn std::fmt::Debug) -> bool {
            let cut = |s: String| s.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))).map(String::from).collect::<Vec<_>>();
            let (a, b) = (cut(format!("{a:?}")), cut(format!("{b:?}")));
            a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a == b || matches!((a.trim_end_matches("px").parse::<f64>(), b.trim_end_matches("px").parse::<f64>()), (Ok(a), Ok(b)) if (a - b).abs() < 0.02))
        }
        let run = |seed: u64, steps: usize| {
            let mut z = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let body = (0..3).map(|_| z.html(3)).collect::<String>();
            let html = format!("<!doctype html><html lang=tr><style>{CSS}</style><script></script><body>{body}</body>");
            let make = || {
                let mut p = Page::new(ctx().0, channel().0, Box::new(|_| {}), false);
                (p.vw, p.vh) = (640.0, 480.0);
                p.open(Url::parse("https://deneme.test/a/").unwrap(), &html, false);
                p
            };
            let (mut a, mut b) = (make(), make());
            // Arada yerleşimsiz birikenler olsun diye ölçüm her değişiklikten sonra yapılmaz
            for step in 0..steps {
                let mut did = vec![];
                for _ in 0..1 + z.roll(3) {
                    let d = a.d();
                    let all: Vec<Id> = { let mut l = vec![]; let body = d.find("body").unwrap(); d.deep(body, &mut |d, x| { if d.tag(x) != SHADE { l.push(x) } true }); l };
                    let elems: Vec<Id> = all.iter().copied().filter(|x| d.is_elem(*x)).collect();
                    let (n, m) = (elems[z.roll(elems.len())], elems[z.roll(elems.len())]);
                    let what = z.roll(21);
                    let (class, words, html) = (z.class(), z.words(), z.html(2));
                    let (k, r) = (z.roll(1000), z.roll(1000));
                    let old = d.attr(n, "class").unwrap_or("").to_string();
                    for p in [&mut a, &mut b] {
                        let d = p.dm();
                        match what {
                            0 | 1 => d.set_attr(n, "class", Some(&class)),
                            2 => d.set_attr(n, "class", Some(&format!("{old} {}", &CLASSES[k % CLASSES.len()..][..1]))),
                            3 => d.set_attr(n, "style", [None, Some("width:50px"), Some("height:33px;color:orange"), Some("display:none"), Some("position:relative;top:9px"), Some("font-size:2em"), Some("margin-top:12px;padding:1%")][k % 7]),
                            4 => { let (k, v) = [("id", Some("i1")), ("id", Some("i2")), ("id", None), ("data-x", Some("2")), ("data-x", None), ("hidden", Some("")), ("hidden", None), ("open", Some("")), ("open", None), ("title", Some("yeni")), ("width", Some("44")), ("colspan", Some("2")), ("value", Some("7")), ("start", Some("4")), ("slot", Some("n")), ("dir", Some("rtl")), ("src", Some("r2.png")), ("placeholder", Some("ad"))][k % 18]; d.set_attr(n, k, v) }
                            5 | 6 => { let t: Vec<Id> = all.iter().copied().filter(|x| matches!(d.nodes[*x].data, Data::Text(_))).collect(); if !t.is_empty() { d.set_text(t[k % t.len()], words.clone()) } }
                            7 => { p.empty(n); html::parse_into(p.dm(), n, &html) }
                            8 | 9 => html::parse_into(d, n, &html),
                            10 | 11 => if elems.len() > 6 && n != elems[0] { d.detach(n) },
                            12 => if n != elems[0] && n != m { let l = d.nodes[m].kids.clone(); d.insert(m, n, l.get(k % (l.len() + 1)).copied()) },
                            13 => p.store(n, if k % 2 == 0 { words.clone() } else { String::new() }),
                            14 => { p.sizes.insert(format!("https://deneme.test/a/r{}.png", k % 4).into(), Natural { w: (k % 90) as f32, h: (r % 70) as f32, loose: false }); }
                            15 => { p.rolls.insert(n, (0.0, (k % 40) as f32, 1)); p.misplace() }
                            16 => p.vw = [640.0, 640.0, 580.0, 700.0][k % 4],
                            17 => p.heat((k % 5 > 0).then_some(n)),
                            18 => p.attend((k % 5 > 0).then_some(n)),
                            19 => { p.addr.set_fragment([Some("i1"), Some("i2"), None][k % 3]); p.aimed() }
                            _ => { let l: Vec<Id> = elems.iter().copied().filter(|x| p.d().tag(*x) == "input").collect(); if !l.is_empty() { p.store(l[k % l.len()], ["", "1", "yazı"][r % 3].into()) } }
                        }
                        if !p.d().live(n) && what != 10 && what != 11 { panic!("ağaç") }
                        p.soon(0);
                    }
                    did.push(format!("{what} {n} {m} {k} {r} {class:?} {words:?} {html:?}"));
                }
                let near = format!("tohum {seed}, adım {step}: {did:#?}");
                if z.roll(4) == 0 { a.sync(); let n = z.roll(a.d().nodes.len()); if a.has(n) && a.d().is_elem(n) { a.look(n, "color"); } }
                a.arrange().unwrap();
                b.bald();
                b.arrange().unwrap();
                let nodes: Vec<Id> = { let mut l = vec![]; a.d().deep(0, &mut |d, x| { if d.is_elem(x) && d.tag(x) != SHADE { l.push(x) } true }); l };
                // Tek tek sorulan öğeler listeden okunanlarla aynı yerde bulunur
                let few: Vec<Id> = (0..6).map(|_| nodes[z.roll(nodes.len())]).collect();
                let one: Vec<_> = few.iter().map(|n| { a.find(*n); (a.spot(*n), a.full.get(n).copied(), a.areas.get(n).map(|x| (x.r, x.max))) }).collect();
                a.list();
                b.list();
                for (n, one) in few.iter().zip(one) {
                    // Satır grubunun yeri listede yoktur, sorulunca satırlarından bulunur
                    if matches!(a.d().tag(*n), "tbody" | "thead" | "tfoot") { a.find(*n); b.find(*n) }
                    let two = (a.spot(*n), a.full.get(n).copied(), a.areas.get(n).map(|x| (x.r, x.max))); assert!(same(&one, &two), "{n} {}: {one:?} {two:?} {near}", a.d().tag(*n)) }
                let (x, y) = (a.ready.take().unwrap(), b.ready.take().unwrap());
                // Hata çıkarsa: yeri ayrılan ilk öğeler ve sayfanın kendisi
                let show = |a: &Page, b: &Page| {
                    let mut s = String::new();
                    for n in nodes.iter().filter(|n| !same(&a.spot(**n), &b.spot(**n))).take(9) { s += &format!("{n} {} {:?}: {:?} {:?}\n", a.d().tag(*n), a.d().attr(*n, "class"), a.spot(*n), b.spot(*n)) }
                    a.d().xml(a.d().find("body").unwrap(), &mut s, 0);
                    s
                };
                for (k, l, m) in [("sabit", &x.list.fixed, &y.list.fixed), ("akan", &x.list.items, &y.list.items)] {
                    if let Some(i) = (0..l.len().max(m.len())).find(|i| !same(&l.get(*i), &m.get(*i))) { panic!("{k} {i}. parça\nparça parça: {:?}\nbaştan: {:?}\n{near}\n{}", l.get(i), m.get(i), show(&a, &b)) }
                }
                let rest = |l: &Laid| (l.h, l.dark, l.list.hits.clone(), l.list.areas.clone(), l.list.sticks.clone(), l.list.canvas);
                assert!(same(&rest(&x), &rest(&y)), "{:?}\n{:?}\n{near}\n{}", rest(&x), rest(&y), show(&a, &b));
                for n in &nodes { assert!(same(&(a.spot(*n), a.full.get(n)), &(b.spot(*n), b.full.get(n))), "{n} {}: {:?} {:?} {near}\n{}", a.d().tag(*n), a.spot(*n), b.spot(*n), show(&a, &b)) }
                for _ in 0..8 {
                    let n = nodes[z.roll(nodes.len())];
                    let k = z.pick(&["color", "display", "width", "height", "font-size", "margin-top", "padding-left", "--k", "font-weight", "opacity", "text-indent", "letter-spacing"]);
                    let (i, j) = (a.look(n, k), b.look(n, k));
                    assert!(same(&i, &j), "{n} {} {k}: {i:?} {j:?} {near}\n{}", a.d().tag(n), show(&a, &b));
                }
            }
        };
        let of: Vec<u64> = std::env::var("FARK").ok().map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
        let (from, count, steps) = (of.first().copied().unwrap_or(1), of.get(1).copied().unwrap_or(24), of.get(2).copied().unwrap_or(12) as usize);
        for seed in from..from + count { run(seed, steps) }
        assert!(layout::PATCHED.load(Relaxed) > 0);
        eprintln!("yamanan kutu: {}", layout::PATCHED.load(Relaxed));
    }

    #[test]
    fn helpers() {
        assert_eq!(data_url("data:text/plain;base64,TWVyaGFiYQ==").unwrap(), b"Merhaba");
        assert_eq!(data_url("data:image/svg+xml,%3Csvg%3E").unwrap(), b"<svg>");
        let b = Url::parse("https://a.com/css/x.css").unwrap();
        assert_eq!(absolute("a{b:url( '../i.png' )} c{d:url(data:x)}", &b), "a{b:url(\"https://a.com/i.png\")} c{d:url(data:x)}");
        // Gömülü resmin içindeki `url(%23a)` adres değildir; tırnağı kapatırsa arkasındaki kurallar kaybolur
        let kept = "a{b:url(\"data:image/svg+xml,<svg mask='url(%23m)'/>\")} i{b:url('data:x,\\'url(q)')} c{content:'url(x.png)'} /* url(y) */ d{e:url(var(--z))} f{g:url()}";
        assert_eq!(absolute(kept, &b), kept);
        assert_eq!(absolute("a{b:URL(x.png),url( \"ü (1).png\" )}@import/**/url(k.css);", &b), "a{b:URL(\"https://a.com/css/x.png\"),url(\"https://a.com/css/%C3%BC%20(1).png\")}@import/**/url(\"https://a.com/css/k.css\");");
        assert_eq!(absolute("@import \"y.css\";@import 'z.css' print;a{}", &b), "@import url(\"https://a.com/css/y.css\");@import url(\"https://a.com/css/z.css\") print;a{}");
        assert_eq!(decode_text(&[0xFE, 0xF0], "text/html; charset=windows-1254"), "şğ");
        assert_eq!(decode_text(b"<meta charset=\"iso-8859-9\">\xfe", ""), "<meta charset=\"iso-8859-9\">ş");
    }
}
