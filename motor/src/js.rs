// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! JavaScript. Dili iki motordan biri çalıştırır: her sitede Boa (`boa.rs`), güvenilen ağır sitelerde "+Fire", yani V8
//! (`ates`). Sayfanın gördüğü belge, olay, zamanlayıcı ve ağ nesneleri ikisinde de bizim: `assets/dom.js` ile
//! buradaki yerel işlevler. Betik yalnızca kendi sekmesinin belgesine dokunabilir; her iş süre ve bellek sınırıyla çalışır.
use super::*;
use ates::{Args, Dead, Graph, Halt, Native, Vm, V};
use crate::{dom::Ns, eklenti::Guest, net::Flow};
use std::rc::Weak;

#[path = "boa.rs"]
mod boa;
#[path = "webgl.rs"]
mod webgl;

const PRELUDE: &str = include_str!("../assets/dom.js");
/// Yalnızca V8'in çalıştırdığı sayfalara verilen ek nesneler; dom.js'nin içindeki yerine konur
const FIRE: &str = concat!(include_str!("../assets/fire.js"), include_str!("../assets/medya.js"), include_str!("../assets/genis.js"), include_str!("../assets/adlar.js"), include_str!("../assets/html.js"), include_str!("../assets/ek.js"), include_str!("../assets/gl.js"), include_str!("../assets/isci.js"), include_str!("../assets/eklenti.js"));
/// Dünyaların numara aralığı (dom.js, FIRST_NO): sıra, numaranın bu kadarıncı bitinden sonrası
pub const PART: u32 = 25;
/// Tek işin en uzun süresi
const LONGEST: Duration = Duration::from_secs(10);
/// Sayfanın betikle büyütebileceği bellek
const MEMORY: usize = 700 << 20;

/// Çalıştırılacak iş. Sayfa bunları sıraya koyar, işçi döngüsü sayfa kilitli değilken çalıştırır.
pub enum Job {
    Boot,
    Script(Id, String),
    /// Modülün çizgesi hazırlansın: (öğe, adres, satır içi kaynak)
    Graph(Id, String, Option<String>),
    /// Bir modül dosyası geldi: (istenen adres, yanıtın adresi ve içeriği, JSON mu)
    Module(String, Option<(String, String)>, bool),
    /// Hazır modül çalıştırılsın
    Run(Id),
    /// import() çağrısı: (söz, adres)
    Bring(u32, Option<String>),
    Loaded(Id, bool),
    /// Bağlantının gösterdiği, sayfanın kendi hazırladığı dosya programa verilsin
    Keep(Id),
    /// Sayfanın içindeki alan kaydı
    Roll(Id),
    Ready,
    Load,
    Timer(u32),
    Fetch(u32, u16, String, String, String),
    Click { at: Option<Id>, hit: Option<Id>, x: f32, y: f32, new: bool },
    Key(Key),
    Text(String),
    Input(Id, &'static str),
    Focus(Option<Id>),
    /// Pencere tam ekrana geçti ya da çıktı
    Full(bool),
    Submit(Id, Option<Id>),
    Hover(Option<Id>, Option<Id>),
    /// Farenin ham hareketi
    Mouse(Mouse),
    Press(Press),
    /// requestAnimationFrame
    Frame,
    /// decodeAudioData bitti: ses parçası (numara, kanal, uzunluk, hız)
    Heard(u32, Option<Vec<V>>),
    /// Akan yanıtın bir parçası
    Flow(u32, Flow),
    /// Arka plan işçisinin iletisi
    Crew(u32, Vec<u8>),
    /// Sayfanın içindeki ya da (yoksa) dışındaki sayfadan: ne oldu, gönderenin kaynağı, ileti
    Nest(Option<Id>, &'static str, String, Vec<u8>),
    /// Oynatıcının durumu değişti
    Film(Id),
    /// Ses kaynağının çalması bitti
    Hushed(u32),
    Win(&'static str),
    /// Eklentilerin içerik betikleri: 0 belge okununca, 1 belge hazırken, 2 hemen ardından
    Guests(u8),
    /// Eklenti açık sayfaya girip iş yapacak
    Visit(Box<Guest>, String),
    /// Eklentinin penceredeki yüzünden yanıt ya da olay
    Ext(String, String),
    /// Geçiş ya da canlandırma olayı: öğe, parçası, olay, adı, geçen saniye
    Moved(Id, u8, &'static str, std::sync::Arc<str>, f32),
    Hash(String, String),
    Pop,
    /// Sayfa duruldu: kullanılmayan bellek geri verilir
    Rest,
    Code(String),
}
impl Job {
    /// Geliştirici günlüğünde görünen adı
    fn name(&self, me: &Rc<RefCell<Page>>) -> String {
        let tail = |u: String| u.split(['?', '#']).next().unwrap_or("").chars().rev().take(60).collect::<Vec<_>>().into_iter().rev().collect::<String>();
        match self {
            Job::Script(i, s) => format!("betik {} KB {}", s.len() >> 10, tail(me.borrow().script_at(*i))),
            Job::Graph(_, u, _) | Job::Module(u, ..) => format!("modül {}", tail(u.clone())),
            Job::Run(_) => "modül çalışması".into(), Job::Loaded(..) => "yüklendi".into(), Job::Moved(..) => "canlandırma".into(), Job::Ready => "hazır".into(), Job::Load => "bitti".into(), Job::Rest => "toparlanma".into(),
            Job::Timer(_) => "zamanlayıcı".into(), Job::Fetch(..) | Job::Flow(..) => "yanıt".into(), Job::Crew(..) => "işçi".into(), Job::Click { .. } | Job::Mouse(_) => "fare".into(), Job::Frame => "kare".into(), Job::Win(n) => (*n).into(),
            Job::Guests(_) | Job::Visit(..) | Job::Ext(..) => "eklenti".into(),
            _ => "olay".into(),
        }
    }
}

thread_local! {
    static HERE: RefCell<Weak<RefCell<Page>>> = const { RefCell::new(Weak::new()) };
    /// Geliştirici günlüğü: süren işte çağrılan yerel işlevler (kaç kez, kaç saniye)
    static SPENT: RefCell<HashMap<&'static str, (u32, f32)>> = RefCell::default();
    /// Geliştirici günlüğü: sayfanın bütün işleri türüne göre (kaç kez, kaç saniye)
    static TOTAL: RefCell<HashMap<String, (u32, f32)>> = RefCell::default();
}

/// Betik motorunun neden durdurulduğu günlüğe yazılır
fn note(why: &str) { if crate::noisy() { eprintln!("betik durdu: {why}") } }
fn page<R>(f: impl FnOnce(&mut Page) -> R) -> Result<R, Halt> {
    let r = HERE.with(|h| h.borrow().upgrade()).ok_or(Halt::Stop)?;
    let Ok(mut p) = r.try_borrow_mut() else { note("sayfa kilitli"); return Err(Halt::Stop) };
    // Saat, küçük işlerin kendisinden uzun sürer: her çağrıda değil, arada bir bakılır. V8'i süresi dolunca ayrıca
    // bekçisi durdurur; Boa ise yalnızca burada durabilir
    p.calls = p.calls.wrapping_add(1);
    if crate::MEM.allocated() > p.mem0 + MEMORY || (!p.fire || p.calls % 32 == 0) && Instant::now() > p.until {
        note(if Instant::now() > p.until { "süre bitti" } else { "bellek bitti" });
        return Err(Halt::Stop);
    }
    Ok(f(&mut p))
}
/// Süreyi ve belleği hemen denetler: uzun betiklerin ara duraklarında
fn check() -> Result<(), Halt> {
    if let Some(p) = HERE.with(|h| h.borrow().upgrade()) { if let Ok(mut p) = p.try_borrow_mut() { p.calls = 31 } }
    page(|_| ())
}
fn id(a: &dyn Args, i: usize) -> Id {
    a.num(i).filter(|n| *n >= 0.0).map_or(usize::MAX, |n| n as usize)
}
fn num(a: &dyn Args, i: usize) -> f64 {
    a.num(i).filter(|n| n.is_finite()).unwrap_or(0.0)
}
fn yes(a: &dyn Args, i: usize) -> bool {
    a.yes(i)
}
fn text(a: &mut dyn Args, i: usize) -> Result<String, Halt> {
    a.text(i)
}
fn s(v: &str) -> V {
    V::Str(v.into())
}
const ABC: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";
const MARKS: &str = "\t\n\r _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789";
/// Harfin sıradaki yeri. Şapkalı ve yabancı harfler benzediği harfin yanındadır, öteki yazılar sona kalır
fn rank(c: char) -> u32 {
    let at = |c: char| ABC.chars().position(|x| x == c).map(|i| 200 + i as u32);
    if let Some(r) = at(c) { return r }
    if c.is_ascii() { return MARKS.find(c).map_or(0, |i| 1 + i as u32) }
    at(match c {
        'à'..='æ' | 'ā' | 'ă' | 'ą' => 'a', 'ć' | 'č' => 'c', 'ď' | 'đ' => 'd', 'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e', 'ì'..='ï' | 'ī' | 'į' => 'i', 'ł' => 'l', 'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='õ' | 'ø' | 'ō' | 'ő' | 'œ' => 'o', 'ř' => 'r', 'ś' | 'š' | 'ß' => 's', 'ť' | 'ţ' | 'ț' => 't', 'ù'..='û' | 'ū' | 'ů' | 'ű' | 'ų' => 'u', 'ý' | 'ÿ' => 'y', 'ź' | 'ż' | 'ž' => 'z',
        _ => return 1000 + c as u32,
    }).unwrap_or(0)
}
/// `localeCompare` ve `Intl.Collator`. `how`: 1 Türkçe küçük harf, 2 sayılar değerine göre, 4 yalnız harfin kendisi, 8 büyük küçük ayrımı yok
fn order(a: &str, b: &str, how: u32) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    if a == b { return Equal }
    let small = |c: char| match c { 'I' if how & 1 != 0 => 'ı', 'İ' if how & 1 != 0 => 'i', c => c.to_lowercase().next().unwrap_or(c) };
    let (mut x, mut y) = (a.chars().map(small).peekable(), b.chars().map(small).peekable());
    loop {
        let r = match (x.next(), y.next()) {
            (None, None) => break,
            (None, _) => Less,
            (_, None) => Greater,
            (Some(p), Some(q)) if how & 2 != 0 && p.is_ascii_digit() && q.is_ascii_digit() => {
                let (mut m, mut n) = (String::from(p), String::from(q));
                while let Some(d) = x.next_if(char::is_ascii_digit) { m.push(d) }
                while let Some(d) = y.next_if(char::is_ascii_digit) { n.push(d) }
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                m.len().cmp(&n.len()).then_with(|| m.cmp(n))
            }
            (Some(p), Some(q)) => if p == q { Equal } else { rank(p).cmp(&rank(q)) },
        };
        if r != Equal { return r }
    }
    if how & 4 != 0 { return Equal }
    let plain = |c: char| c.is_ascii() || ABC.contains(c);
    let mark = a.chars().map(small).zip(b.chars().map(small)).find(|(p, q)| p != q).map(|(p, q)| plain(q).cmp(&plain(p)).then(p.cmp(&q)));
    if mark.is_some() || how & 8 != 0 { return mark.unwrap_or(Equal) }
    a.chars().zip(b.chars()).find(|(p, q)| p != q).map_or(Equal, |(p, _)| if small(p) == p { Less } else { Greater })
}
fn n(v: Option<Id>) -> V {
    V::Num(v.map_or(-1.0, |v| v as f64))
}
fn opt(v: Option<String>) -> V {
    v.map_or(V::Null, V::Str)
}
fn list(v: impl IntoIterator<Item = V>) -> Result<V, Halt> {
    Ok(V::List(v.into_iter().collect()))
}

type Done<T> = Result<T, Dead>;
/// Sayfanın betiklerini çalıştıran dil motoru
trait Dil {
    fn gate(&mut self, a: Vec<V>) -> Done<Option<V>>;
    /// Eklentiye ayrı bir dünya kurar; sırası döner. Boa bunu bilmez
    fn world(&mut self, _pre: &str, _kin: &str) -> Option<usize> { None }
    /// Verilen dünyanın kapısı; 0 sayfanın kendisi
    fn gate_in(&mut self, _w: usize, a: Vec<V>) -> Done<Option<V>> { self.gate(a) }
    /// `at`: betiğin adresi; göreli import() çağrıları buna göre çözülür
    fn eval(&mut self, src: &str, at: &str) -> Done<()>;
    /// Modülü okur ve listeye koyar; `key` boşsa satır içi modüldür
    fn admit(&mut self, key: &str, at: &str, src: &str, json: bool) -> Option<usize>;
    /// Modül dosyası alınamadı
    fn lost(&mut self, key: &str);
    /// None: daha gelmedi; Some(None): alınamadı ya da okunamadı
    fn known(&self, key: &str) -> Option<Option<usize>>;
    fn graph(&mut self, m: usize) -> Done<Graph>;
    /// Çizgesi hazır modülü çalıştırır. `call`: sonucu bekleyen import() çağrısı
    fn launch(&mut self, m: usize, call: Option<u32>) -> Done<()>;
    fn slim(&mut self) {}
    fn heap(&mut self) -> usize { 0 }
}
impl Dil for Vm {
    fn gate(&mut self, a: Vec<V>) -> Done<Option<V>> { Vm::gate(self, a) }
    fn world(&mut self, pre: &str, kin: &str) -> Option<usize> { Vm::world(self, pre, kin).map_err(|e| crate::store::log(&format!("eklentinin dünyası: {e}"))).ok() }
    fn gate_in(&mut self, w: usize, a: Vec<V>) -> Done<Option<V>> { Vm::gate_in(self, w, a) }
    fn eval(&mut self, src: &str, at: &str) -> Done<()> { Vm::eval(self, src, at) }
    fn admit(&mut self, key: &str, at: &str, src: &str, json: bool) -> Option<usize> { Vm::admit(self, key, at, src, json) }
    fn lost(&mut self, key: &str) { Vm::lost(self, key) }
    fn known(&self, key: &str) -> Option<Option<usize>> { Vm::known(self, key) }
    fn graph(&mut self, m: usize) -> Done<Graph> { Ok(Vm::graph(self, m)) }
    fn launch(&mut self, m: usize, call: Option<u32>) -> Done<()> { Vm::launch(self, m, call) }
    fn slim(&mut self) { Vm::slim(self) }
    fn heap(&mut self) -> usize { Vm::heap(self) }
}
const HOOKS: ates::Hooks = ates::Hooks {
    locate: |name, by| page(|p| p.locate(name, by)).ok().flatten(),
    complain: |t| { let _ = page(|p| p.complain(t)); },
    loose: |t| if crate::noisy() { eprintln!("yakalanmayan söz: {}", t.chars().take(600).collect::<String>()) },
    known: |src| {
        let n = crate::onbellek::code_name(src);
        let (kept, made) = page(|p| (p.ctx.net.kept.clone(), p.forged.remove(&n))).ok()?;
        // Arkada derlenende yalnızca okunan bölümler vardır; sayfada çalışan işlevlerle birlikte yeniden saklanır
        if made.is_some() { return Some((n, made, kept.on())) }
        if !kept.on() { return None }
        let old = kept.code(&n);
        let keep = old.is_none();
        Some((n, old, keep))
    },
    learn: |name, b| { if let Ok(s) = page(|p| p.ctx.net.kept.clone()) { std::thread::spawn(move || s.code_put(&name, &b)); } },
};

/// Çizgesi beklenen modülün sahibi
#[derive(Clone, Copy)]
enum Who { Tag(Id), Call(u32) }
struct Wait { who: Who, url: String, module: Option<usize> }

/// Geliştirirken dom.js yeniden derlemeden denenebilsin (DOMJS). Kutu dosya okuyamadığı için kapanmadan önce bir kez çağrılır
#[cfg(feature = "cek")]
pub fn trial() -> &'static (Option<String>, Option<String>) {
    static L: std::sync::OnceLock<(Option<String>, Option<String>)> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let Ok(p) = std::env::var("DOMJS") else { return (None, None) };
        let f = |n: &str| std::fs::read_to_string(std::path::Path::new(&p).with_file_name(n)).ok();
        (std::fs::read_to_string(&p).ok(), ["fire", "medya", "genis", "adlar", "html", "ek", "gl", "isci", "eklenti"].iter().map(|n| f(&format!("{n}.js"))).collect())
    })
}
#[cfg(not(feature = "cek"))]
fn trial() -> (Option<String>, Option<String>) { (None, None) }

pub struct Js {
    d: Box<dyn Dil>,
    waits: Vec<Wait>,
    ready: HashMap<Id, usize>,
    /// Eklentilerin dünyaları: kimliği, sırası
    worlds: Vec<(String, usize)>,
    /// Yeni dünyada da çalışacak hazırlık betiği; yalnız V8'de
    pre: String,
}

impl Drop for Js {
    fn drop(&mut self) { webgl::clear() }
}
impl Js {
    fn new(fire: bool, stop: Option<Arc<AtomicBool>>, kin: Option<&str>) -> Result<Self, String> {
        let (own, extra) = trial();
        let pre = own.as_deref().unwrap_or(PRELUDE);
        if !fire { return Ok(Self { d: Box::new(boa::Boa::new(pre)?), waits: vec![], ready: HashMap::new(), worlds: vec![], pre: String::new() }) }
        let pre = pre.replacen("/*+FIRE*/", extra.as_deref().unwrap_or(FIRE), 1);
        let mut v = Vm::new(NATIVE, &pre, kin, HOOKS, MEMORY, LONGEST)?;
        if let Some(x) = stop { v.leash(x) }
        Ok(Self { d: Box::new(v), waits: vec![], ready: HashMap::new(), worlds: vec![], pre })
    }
    fn gate(&mut self, a: impl Into<Vec<V>>) -> Done<Option<V>> {
        self.d.gate(a.into())
    }
    /// Numarası verilen işin sahibi olan dünyanın kapısı: her dünya numaralarını başka yerden sayar
    fn gate_of(&mut self, i: u32, a: impl Into<Vec<V>>) -> Done<Option<V>> { self.d.gate_in((i >> PART) as usize, a.into()) }
    /// Eklentinin bu sayfadaki dünyası; yoksa kurulur
    fn world(&mut self, g: &Guest) -> Done<Option<usize>> {
        if g.page { return Ok(Some(0)) }
        if let Some(w) = self.worlds.iter().find(|w| w.0 == g.id) { return Ok(Some(w.1)) }
        // Numaralar en çok bu kadar dünyayı ayırır
        if self.pre.is_empty() || self.worlds.len() >= 100 { return Ok(None) }
        let kin = format!("{{\"part\":{},{}", self.worlds.len() + 1, g.kin.strip_prefix('{').unwrap_or("}"));
        let Some(w) = self.d.world(&self.pre, &kin) else { return Ok(None) };
        self.worlds.push((g.id.clone(), w));
        self.gate([s("crowd")])?;
        Ok(Some(w))
    }
    /// Dinleyiciler engellemediyse true
    fn ask(&mut self, a: impl Into<Vec<V>>) -> Done<bool> {
        Ok(self.gate(a)? != Some(V::Bool(false)))
    }

    /// Bekleyen çizgeleri dener: eksik dosyalar istenir, tamamlananlar çalışma sırasına girer
    fn advance(&mut self) -> Done<()> {
        let mut keep = vec![];
        for mut w in std::mem::take(&mut self.waits) {
            let m = match w.module.map_or_else(|| self.d.known(&w.url), |m| Some(Some(m))) {
                Some(Some(m)) => m,
                Some(None) => { self.settled(w.who, Err("modül alınamadı".into()))?; continue }
                None => { page(|p| p.bring(&w.url)).map_err(|_| Dead)?; keep.push(w); continue }
            };
            match self.d.graph(m)? {
                Graph::Ready => self.settled(w.who, Ok(m))?,
                Graph::Missing(l) => { page(|p| l.iter().for_each(|u| p.bring(u))).map_err(|_| Dead)?; w.module = Some(m); keep.push(w) }
                Graph::Bad(t) => self.settled(w.who, Err(t))?,
            }
        }
        self.waits.append(&mut keep);
        Ok(())
    }
    /// Çizge tamamlandı ya da kurulamadı
    fn settled(&mut self, who: Who, r: Result<usize, String>) -> Done<()> {
        match (who, r) {
            (Who::Tag(n), Ok(m)) => { self.ready.insert(n, m); page(|p| p.graphed(n, true)).map_err(|_| Dead) }
            (Who::Tag(n), Err(e)) => page(|p| { p.complain(&e); p.graphed(n, false) }).map_err(|_| Dead),
            (Who::Call(i), Ok(m)) => self.d.launch(m, Some(i)),
            (Who::Call(i), Err(e)) => self.gate_of(i, [s("brought"), i.into(), V::Undef, V::Str(e)]).map(drop),
        }
    }

    /// Tıklama olayları ve ardından öğenin kendi işi (bağlantı, kutu, düğme)
    fn tap(&mut self, me: &Rc<RefCell<Page>>, at: Option<Id>, hit: Option<Id>, (x, y): (f32, f32), new: bool, names: &[&str]) -> Done<()> {
        let (hit, old, sy) = { let mut p = me.borrow_mut(); p.meet(); let hit = at.map_or(hit, |a| p.dom.as_ref().and_then(|d| paint::target(d, a))); (hit, hit.and_then(|h| p.toggle(h)), p.y) };
        let Some(t) = at.or(hit) else { return Ok(()) };
        let pos = V::List(vec![x.into(), (y - sy).into(), if new { 1 } else { 0 }.into(), new.into()]);
        let l = V::List(names.iter().map(|t| s(t)).collect());
        let ok = self.ask([s("mouse"), n(Some(t)), pos, l])?;
        let mut p = me.borrow_mut();
        match (old, hit) {
            (Some(o), Some(h)) => if ok { p.jobs.push_back(Job::Input(h, "input")); p.jobs.push_back(Job::Input(h, "change")) } else { for (n, v) in o { p.store(n, v) } p.soon(0) },
            (_, Some(h)) if ok => p.click(h, x, new),
            (_, None) => p.leave(),
            _ => {}
        }
        // Ham fare olaylarını almayan sayfada dokunulan düğme de odağa gelir (`:focus-within` ile açılan menüler)
        if ok && names.len() > 1 { let f = p.focus.map(|f| f.0).or(hit); p.attend(f) }
        Ok(())
    }

    fn job(&mut self, me: &Rc<RefCell<Page>>, j: Job) -> Done<()> {
        match j {
            Job::Boot => {}
            Job::Script(id, src) => {
                self.gate([s("script"), n(Some(id))])?;
                let at = page(|p| p.script_at(id)).map_err(|_| Dead)?;
                self.d.eval(&src, &at)?;
                self.gate([s("script"), n(None)])?;
            }
            Job::Code(src) => self.d.eval(&src, "")?,
            Job::Graph(id, url, src) => {
                let module = match src { Some(t) => match self.d.admit("", &url, &t, false) { Some(m) => Some(m), None => return self.settled(Who::Tag(id), Err("modül okunamadı".into())) }, None => None };
                self.waits.push(Wait { who: Who::Tag(id), url, module });
                self.advance()?;
            }
            Job::Module(url, got, json) => {
                match got { Some((at, t)) => drop(self.d.admit(&url, &at, &t, json)), None => self.d.lost(&url) }
                // Art arda gelen dosyalar bitince tek seferde denenir
                if !me.borrow().jobs.iter().any(|j| matches!(j, Job::Module(..))) { self.advance()? }
            }
            Job::Run(id) => if let Some(m) = self.ready.remove(&id) { self.d.launch(m, None)? },
            Job::Bring(i, url) => match url {
                Some(url) => { self.waits.push(Wait { who: Who::Call(i), url, module: None }); self.advance()? }
                None => self.settled(Who::Call(i), Err("modül adresi çözülemedi".into()))?,
            },
            Job::Loaded(id, ok) => drop(self.gate([s("loaded"), n(Some(id)), s(if ok { "load" } else { "error" })])?),
            Job::Ready => drop(self.gate([s("ready")])?),
            Job::Load => {
                self.gate([s("load")])?;
                let mut p = me.borrow_mut();
                p.judge = Some(Instant::now() + Duration::from_millis(900));
            }
            Job::Timer(i) => drop(self.gate_of(i, [s("timer"), V::from(i)])?),
            Job::Fetch(i, st, url, head, body) => {
                self.gate_of(i, [s("fetch"), i.into(), V::Num(st as f64), V::List(vec![s(&url), s(&head)]), V::Str(body)])?;
            }
            Job::Click { at, hit, x, y, new } => self.tap(me, at, hit, (x, y), new, &["pointerdown", "mousedown", "pointerup", "mouseup", "click"])?,
            Job::Mouse(m) => {
                let quiet = matches!(m.kind, Act::Move | Act::Leave);
                let (at, sy) = {
                    let mut p = me.borrow_mut();
                    if !quiet { p.meet() }
                    let at = if m.kind == Act::Leave { None } else { p.placed(); p.under(m.x, m.y) };
                    // Parmakla dokunulan öğe, parmak kalkınca üstüne gelinmiş sayılır
                    if if m.finger > 0 { m.kind == Act::Up } else { matches!(m.kind, Act::Move | Act::Leave | Act::Down) } { p.heat(at) }
                    (at, p.y)
                };
                let v = [m.kind as u8 as f32, m.x, m.y - sy, m.button as f32, m.held as f32, m.mods as f32, m.by.0, m.by.1, m.finger as f32].map(V::from);
                let r = self.gate([s("ptr"), n(at), V::List(v.into())])?;
                let out = |e| (me.borrow().out)(e);
                if m.finger > 0 && m.kind == Act::Down && me.borrow().grips(at) { out(Ev::Mine(m.finger)) }
                match (m.kind, r) {
                    (Act::Down, Some(V::Num(2.0))) => out(Ev::Context),
                    (Act::Down | Act::Move, Some(V::Bool(false))) if m.finger > 0 => out(Ev::Mine(m.finger)),
                    (Act::Wheel, r) if r != Some(V::Bool(false)) => out(Ev::Turn(m.by.0, m.by.1)),
                    // Basılan ve bırakılan yerin ortak öğesine tıklanmış sayılır
                    (Act::Up, Some(V::Num(t))) if t >= 0.0 => self.tap(me, Some(t as Id), None, (m.x, m.y), m.mods & 9 != 0, &["click"])?,
                    (Act::Move, _) => me.borrow_mut().pointer(at),
                    _ => {}
                }
            }
            Job::Frame => {
                let t = page(|p| p.born.elapsed().as_secs_f64() * 1000.0).map_err(|_| Dead)?;
                for w in 0..=self.worlds.len() { self.d.gate_in(w, vec![s("frame"), V::Num(t)])?; }
                me.borrow_mut().flush();
            }
            Job::Moved(id, part, kind, name, t) => { self.gate([s("moved"), n(Some(id)), V::List(vec![s(kind), s(&name), V::Num(t as f64), s(["", "::before", "::after"][part as usize % 3])])])?; }
            Job::Film(i) => { self.gate([s("film"), V::Num(i as f64)])?; }
            Job::Flow(i, f) => {
                let (k, v) = match f {
                    Flow::Head(st, url, h) => ("head", V::List(vec![V::Num(st as f64), s(&url), s(&h.iter().filter(|h| !h.0.starts_with("set-cookie")).map(|h| format!("{}: {}\n", h.0, h.1)).collect::<String>())])),
                    Flow::Data(d) => ("data", V::Bytes(d)),
                    Flow::End(None) => ("end", V::Null),
                    Flow::End(Some(e)) => ("fail", V::Str(e)),
                };
                self.gate_of(i, [s("flow"), i.into(), s(k), v])?;
            }
            Job::Crew(i, b) => { self.gate_of(i, [s("crew"), i.into(), if b.is_empty() { V::Null } else { V::Packed(b) }])?; }
            Job::Nest(i, k, from, b) => { self.gate([s("nest"), n(i), s(k), s(&from), if b.is_empty() { V::Null } else { V::Packed(b) }])?; }
            Job::Heard(i, l) => { self.gate_of(i, [s("heard"), i.into(), l.map_or(V::Null, V::List)])?; }
            Job::Hushed(i) => { self.gate([s("hushed"), i.into()])?; }
            Job::Guests(stage) => {
                let l = me.borrow().crowd.clone();
                for g in l.iter().filter(|g| !g.page) {
                    for x in g.js.iter().filter(|x| x.when == stage) {
                        if x.main { self.d.eval(&x.src, &x.at)?; continue }
                        if let Some(w) = self.world(g)? { self.d.eval(&x.src, &format!("{}{}{w}", x.at, ates::WORLD))? }
                    }
                }
            }
            Job::Visit(g, t) => if let Some(w) = self.world(&g)? { self.d.gate_in(w, vec![s("ekl"), V::Str(t)])?; },
            Job::Ext(id, t) => {
                let own = me.borrow().crowd.iter().any(|g| g.page && g.id == id);
                if let Some(w) = if own { Some(0) } else { self.worlds.iter().find(|w| w.0 == id).map(|w| w.1) } { self.d.gate_in(w, vec![s("ekl"), V::Str(t)])?; }
            }
            Job::Key(k) => {
                let (name, code) = match k { Key::Back => ("Backspace", 8), Key::Del => ("Delete", 46), Key::Left => ("ArrowLeft", 37), Key::Right => ("ArrowRight", 39), Key::Up => ("ArrowUp", 38), Key::Down => ("ArrowDown", 40), Key::Home => ("Home", 36), Key::End => ("End", 35), Key::Enter => ("Enter", 13), Key::Tab | Key::BackTab => ("Tab", 9), Key::Esc => ("Escape", 27) };
                let v = |t: &str| [s("key"), V::from(0), s(t), s(name), V::from(code)];
                if self.ask(v("keydown"))? { me.borrow_mut().edited(|p| p.key(k)) }
                self.gate(v("keyup"))?;
            }
            #[cfg(feature = "cek")]
            Job::Text(t) if t.starts_with('\u{1}') => { self.gate([s("konsol")])?; self.d.eval(&t[1..], "")? }
            Job::Text(t) => {
                let one = t.chars().count() == 1;
                let code = t.chars().next().map_or(0, |c| c.to_ascii_uppercase() as u32);
                let v = |k: &str| [s("key"), V::from(0), s(k), s(&t), V::from(code)];
                if !one || self.ask(v("keydown"))? && self.ask(v("keypress"))? { me.borrow_mut().edited(|p| p.type_in(&t)) }
                if one { self.gate(v("keyup"))?; }
            }
            Job::Press(k) => {
                let v = |t: &str| [s("press"), s(t), V::List([s(&k.name), s(&k.code), V::from(k.num), V::from(k.mods as i32), V::from(k.again), V::from(k.side as i32)].into())];
                if !k.down { return self.gate(v("keyup")).map(drop) }
                if !self.ask(v("keydown"))? { return Ok(()) }
                let typed = k.text.is_some() && k.mods & 9 == 0;
                if (typed || k.name == "Enter") && !self.ask(v("keypress"))? { return Ok(()) }
                let mut p = me.borrow_mut();
                let busy = p.focus.is_some();
                match (&k.edit, &k.text) {
                    (Some(e), _) if busy || matches!(e, Key::Tab | Key::BackTab) => p.edited(|p| p.key_with(*e, k.mods)),
                    _ if busy && k.mods & 9 != 0 && { let mut done = false; p.edited(|p| done = p.chord(&k.name, k.mods)); done } => {}
                    (None, Some(t)) if busy && typed => p.edited(|p| p.type_in(t)),
                    _ => (p.out)(Ev::Spare(k.name, k.mods)),
                }
            }
            Job::Input(i, k) => drop(self.gate([s("input"), n(Some(i)), s(k)])?),
            Job::Focus(i) => drop(self.gate([s("focus"), n(i)])?),
            Job::Full(on) => drop(self.gate([s("full"), V::from(on)])?),
            Job::Submit(f, by) => if self.ask([s("submit"), n(Some(f)), n(by)])? { me.borrow_mut().send_form(by, f) },
            Job::Hover(a, b) => drop(self.gate([s("hover"), n(a), n(b)])?),
            Job::Roll(i) => drop(self.gate([s("roll"), n(Some(i))])?),
            Job::Win(t) => drop(self.gate([s("win"), s(t)])?),
            Job::Keep(i) => drop(self.gate([s("keep"), n(Some(i))])?),
            Job::Hash(a, b) => drop(self.gate([s("hash"), s(&a), s(&b)])?),
            Job::Pop => drop(self.gate([s("pop")])?),
            Job::Rest => {
                let now = self.d.heap();
                let mut p = me.borrow_mut();
                // Az büyümüş belleği yeniden taramaya değmez
                if now > p.lean + p.lean / 4 + (4 << 20) || !p.shown && now > p.lean + (1 << 20) { drop(p); self.d.slim(); me.borrow_mut().lean = self.d.heap() } else { p.lean = p.lean.max(1); drop(p) }
                let was = if crate::noisy() { kutu::own() } else { 0 };
                kutu::trim();
                if crate::noisy() { eprintln!("boş yer: süreç {} MB, geri verince {} MB", was >> 20, kutu::own() >> 20); let h = self.d.heap() >> 20; eprintln!("dinlenme: betik {h} MB, {}", me.borrow().weight()) }
            }
        }
        Ok(())
    }
}

/// Geliştirici günlüğü: bir saniyeyi aşan iş neyle uğraştı; sayfa yüklenince bütün işler ne kadar sürdü?
fn diary(what: &str, took: f32, fine: bool) {
    fn top<K: std::fmt::Display>(l: impl Iterator<Item = (K, (u32, f32))>, least: f32) -> String {
        let mut l: Vec<_> = l.filter(|x| x.1.1 >= least).collect();
        l.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
        l.iter().take(8).map(|(k, (n, s))| format!("{k} {n} kez {s:.1} sn")).collect::<Vec<_>>().join(", ")
    }
    if took >= 1.0 || !fine { eprintln!("uzun iş: {took:.1} sn{} [{what}] {}", if fine { "" } else { ", durduruldu" }, SPENT.with(|m| top(m.borrow().iter().map(|(k, v)| (*k, *v)), 0.05))) }
    TOTAL.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(what.split(' ').next().unwrap_or("").into()).or_insert((0, 0.0));
        *e = (e.0 + 1, e.1 + took);
        if what == "bitti" { eprintln!("bütün işler: {}", top(m.iter().map(|(k, v)| (k.as_str(), *v)), 0.05)) }
    });
}

/// Bir işi çalıştırır. Betik motorundaki bir çökme ya da takılma sayfayı düşürmez, yalnızca betiği kapatır.
pub fn step(me: &Rc<RefCell<Page>>, js: &mut Option<Js>, j: Job) {
    {
        let mut p = me.borrow_mut();
        if !p.scripting { return }
        p.until = Instant::now() + if p.boss.is_some() { Duration::from_secs(1 << 30) } else { LONGEST };
        // Bellek önceki işte bittiyse ilk çağrıda anlaşılır
        p.calls = 31;
        (p.forced, p.spent) = (0, Duration::ZERO);
    }
    let boot = matches!(j, Job::Boot);
    if boot {
        TOTAL.with(|m| m.borrow_mut().clear());
        HERE.with(|h| *h.borrow_mut() = Rc::downgrade(me));
        let _ = catch_unwind(AssertUnwindSafe(|| *js = None));
        let (fire, stop, crowd) = { let p = me.borrow(); (p.fire, p.boss.as_ref().map(|b| b.stop.clone()), p.crowd.clone()) };
        match catch_unwind(AssertUnwindSafe(|| Js::new(fire, stop, crowd.iter().find(|g| g.page).map(|g| &*g.kin)))) {
            Ok(Ok(x)) => { *js = Some(x); return }
            Ok(Err(e)) => crate::store::log(&format!("betik motoru: {e}")),
            Err(_) => {}
        }
        me.borrow_mut().give_up();
        return;
    }
    let Some(x) = js.as_mut() else { return note("motor yok") };
    let (t, what) = (Instant::now(), crate::noisy().then(|| j.name(me)));
    SPENT.with(|m| m.borrow_mut().clear());
    let r = catch_unwind(AssertUnwindSafe(|| x.job(me, j)));
    if let Some(what) = what { diary(&what, t.elapsed().as_secs_f32(), matches!(r, Ok(Ok(())))) }
    match r {
        Ok(Ok(())) => return,
        Ok(Err(Dead)) => { let _ = catch_unwind(AssertUnwindSafe(|| *js = None)); }
        // Yarım kalmış motor bırakılırken yeniden çökebilir; belleği feda edilir
        Err(_) => std::mem::forget(js.take()),
    }
    note("sayfa göründüğü hâliyle kalır");
    me.borrow_mut().give_up();
}

// ---- yerel işlevler ----

fn hash(h: &str) -> ring::hmac::Algorithm {
    use ring::hmac::*;
    match h { "SHA-1" => HMAC_SHA1_FOR_LEGACY_USE_ONLY, "SHA-384" => HMAC_SHA384, "SHA-512" => HMAC_SHA512, _ => HMAC_SHA256 }
}
macro_rules! ok { ($e:expr) => { Ok(V::from($e)) }; }

pub const NATIVE: &[(&str, Native)] = &[
    ("kind", |a| { let i = id(a, 0); ok!(page(|p| { p.kept.insert(i); match p.d().nodes.get(i).map(|x| &x.data) { Some(Data::Doc) => 9, Some(Data::Text(_)) => 3, Some(Data::Elem { tag, .. }) if tag == FRAG => 11, Some(Data::Elem { tag, .. }) if tag == SHADE => 12, Some(Data::Comment(_)) => 8, _ => 1 } })?) }),
    ("tag", |a| { let i = id(a, 0); Ok(s(&page(|p| p.has(i).then(|| p.d().tag(i).to_string()).unwrap_or_default())?)) }),
    // Öğenin ad alanı: 0 HTML, 1 SVG, 2 MathML, 3 başka
    ("space", |a| { let i = id(a, 0); Ok(V::Num(page(|p| p.d().nodes.get(i).map_or(0, |n| n.ns as u8))? as f64)) }),
    // Ayrı belge okur: HTML'de [eski kurallar mı, tür adı, genel, sistem kimliği], XML'de bozuk olup olmadığı
    ("read", |a| { let (i, t, x) = (id(a, 0), text(a, 1)?, yes(a, 2)); if x { return ok!(page(|p| p.has(i) && html::parse_xml(p.dm(), i, &t))?) } let (q, d) = page(|p| if p.has(i) { html::parse_page(p.dm(), i, &t) } else { (false, None) })?; let mut l = vec![V::from(q)]; l.extend(d.into_iter().flatten().map(|x| s(&x))); list(l) }),
    ("kind_of_page", |_| { let (q, d) = page(|p| (p.d().quirks, p.d().doctype.clone()))?; let mut l = vec![V::from(q)]; l.extend(d.into_iter().flatten().map(|x| s(&x))); list(l) }),
    ("up", |a| { let i = id(a, 0); Ok(n(page(|p| p.d().nodes.get(i).and_then(|x| x.parent).filter(|x| p.d().tag(*x) != FRAG || p.kept.contains(x)))?)) }),
    ("kids", |a| { let i = id(a, 0); let l = page(|p| p.d().nodes.get(i).map(|x| x.kids.clone()).unwrap_or_default())?; list(l.into_iter().map(|k| n(Some(k)))) }),
    ("end", |a| { let (i, last) = (id(a, 0), yes(a, 1)); Ok(n(page(|p| p.d().nodes.get(i).and_then(|x| if last { x.kids.last() } else { x.kids.first() }.copied()))?)) }),
    ("elems", |a| { let i = id(a, 0); let l: Vec<_> = page(|p| if p.has(i) { p.d().elem_kids(i).filter(|k| !matches!(p.d().tag(*k), FRAG | SHADE)).collect() } else { vec![] })?; list(l.into_iter().map(|k| n(Some(k)))) }),
    // İkincisi birincinin içinde mi (kendisi de sayılır); gölge ağacı ve parça ayrı ağaçlardır
    ("holds", |a| { let (u, i) = (id(a, 0), id(a, 1)); ok!(page(|p| p.has(i) && { let mut x = i; loop { if x == u { break true } if matches!(p.d().tag(x), FRAG | SHADE) { break false } match p.d().nodes[x].parent { Some(q) => x = q, None => break false } } })?) }),
    ("root", |a| { let i = id(a, 0); Ok(n(page(|p| p.has(i).then(|| { let mut x = i; while let Some(q) = p.d().nodes[x].parent.filter(|q| p.d().tag(x) != SHADE && (p.d().tag(*q) != FRAG || p.kept.contains(q))) { x = q } x }))?)) }),
    // Belgenin ana öğeleri: 0 <html>, 1 <head>, 2 <body> ya da <frameset>
    ("main", |a| { let (i, k) = (id(a, 0), id(a, 1)); Ok(n(page(|p| { if !p.has(i) { return None } let d = p.d(); let h = d.elem_kids(i).find(|x| d.tag(*x) == "html").or_else(|| (i != 0).then(|| d.elem_kids(i).next())?)?; match k { 0 => Some(h), 1 => d.elem_kids(h).find(|x| d.tag(*x) == "head"), _ => d.elem_kids(h).find(|x| matches!(d.tag(*x), "body" | "frameset")) } })?)) }),
    // Bu ad ya da kimlik belgede hiç geçti mi? Geçmediyse belge taranmaz
    ("named", |a| { let k = text(a, 0)?; ok!(page(|p| p.d().names.contains(&k) || p.d().id(&k).is_some())?) }),
    // Çocuk listesinin damgası: değişmediyse liste de aynıdır
    ("turn", |a| { let i = id(a, 0); Ok(V::Num(page(|p| p.d().nodes.get(i).map_or(0, |x| x.kids.stamp()))? as f64)) }),
    ("side", |a| { let (i, d) = (id(a, 0), num(a, 1)); Ok(n(page(|p| { let u = p.d().nodes.get(i)?.parent?; let k = &p.d().nodes[u].kids; let at = k.iter().position(|x| *x == i)?; if d > 0.0 { k.get(at + 1) } else { at.checked_sub(1).and_then(|x| k.get(x)) }.copied() })?)) }),
    ("live", |a| { let i = id(a, 0); ok!(page(|p| p.has(i) && p.d().live(i))?) }),
    // <template> içeriği betiğin aldığı parçada durur; oradaki özel öğeler kurulmaz
    ("fold", |a| { let (t, f) = (id(a, 0), id(a, 1)); page(|p| { if t != f { p.dm().inside.insert(t, f); } p.dm().calm.insert(f); })?; ok!(true) }),
    ("inert", |a| { let mut i = id(a, 0); ok!(page(|p| !p.d().calm.is_empty() && { while let Some(q) = p.d().nodes.get(i).and_then(|x| x.parent) { i = q } p.d().calm.contains(&i) })?) }),
    ("before", |a| { let (x, y) = (id(a, 0), id(a, 1)); ok!(page(|p| p.has(x) && p.has(y) && p.d().path(x) < p.d().path(y))?) }),
    ("get", |a| { let i = id(a, 0); Ok(s(&page(|p| if !p.has(i) { String::new() } else if let Data::Comment(t) = &p.d().nodes[i].data { t.clone() } else { p.d().text(i) })?)) }),
    ("cased", |a| { let (t, up) = (text(a, 0)?, yes(a, 1)); Ok(s(&if up { t.replace('i', "İ").to_uppercase() } else { t.replace("I\u{307}", "i").replace('İ', "i").replace('I', "ı").to_lowercase() })) }),
    // Uzun sıralama başka yerel işlev çağırmaz: süresi burada denetlenir
    ("order", |a| { page(|_| ())?; let (x, y) = (text(a, 0)?, text(a, 1)?); Ok(V::Num(order(&x, &y, num(a, 2) as u32) as i32 as f64)) }),
    ("shown", |a| { let i = id(a, 0); Ok(s(&page(|p| if p.has(i) { p.d().shown(i) } else { String::new() })?)) }),
    ("say", |a| { let (i, t) = (id(a, 0), text(a, 1)?); page(|p| { if !p.has(i) { return } let st = p.d().nodes[i].parent.is_some_and(|u| p.d().tag(u) == "style"); p.dm().set_text(i, t); p.altered(i, st, None) })?; ok!(true) }),
    ("fill", |a| { let (i, t) = (id(a, 0), text(a, 1)?); page(|p| if p.has(i) { p.empty(i); if !t.is_empty() { let x = p.dm().make(Data::Text(t)); p.dm().insert(i, x, None); } let st = p.d().tag(i) == "style"; p.altered(i, st, None); if p.d().tag(i) == "title" { p.retitle() } })?; ok!(true) }),
    ("text", |a| { let t = text(a, 0)?; new_node(Data::Text(t)) }),
    ("remark", |a| { let t = text(a, 0)?; new_node(Data::Comment(t)) }),
    ("make", |a| { let (t, ns) = (text(a, 0)?, id(a, 1)); let r = new_node(Data::Elem { tag: t.chars().take(80).collect(), attrs: vec![] })?; if let V::Num(i) = &r { let i = *i as Id; page(|p| p.dm().nodes[i].ns = [Ns::Html, Ns::Svg, Ns::Math, Ns::Other][ns.min(3)])?; } Ok(r) }),
    ("shade", |a| { let (i, make) = (id(a, 0), yes(a, 1)); Ok(n(page(|p| { if !p.has(i) || !p.d().is_elem(i) { return None } if make && !p.d().full() { let s = p.dm().attach(i); p.touch(true); return Some(s) } p.d().shades.get(&i).copied() })?)) }),
    ("slot", |a| { let i = id(a, 0); Ok(n(page(|p| if p.has(i) && !p.d().shades.is_empty() { p.d().slot_of(i) } else { None })?)) }),
    ("assigned", |a| { let i = id(a, 0); let l = page(|p| if p.has(i) { p.d().assigned(i) } else { vec![] })?; list(l.into_iter().map(|k| n(Some(k)))) }),
    ("sheet", |a| { let (i, t) = (num(a, 0) as u32, text(a, 1)?); page(|p| { if p.made.len() < 20_000 || p.made.contains_key(&i) { p.made.insert(i, format!("s{t}").into()); } if p.adopted.values().any(|l| l.contains(&i)) { p.touch(true) } })?; ok!(true) }),
    ("adopt", |a| { let (i, t) = (id(a, 0), text(a, 1)?); let me = num(a, 2) as u32; page(|p| if p.has(i) { let mut l: Vec<u32> = t.split(',').filter_map(|x| x.parse().ok()).collect(); l.extend(p.adopted.get(&i).into_iter().flatten().filter(|x| **x >> PART != me)); p.adopted.insert(i, l); p.touch(true) })?; ok!(true) }),
    ("frag", |_| new_node(Data::Elem { tag: FRAG.into(), attrs: vec![] })),
    ("put", |a| { let (u, i, b) = (id(a, 0), id(a, 1), id(a, 2)); ok!(page(|p| { if !p.has(u) || !p.has(i) || !p.d().fits(u, i) { return false } let was = p.styled(i); let quiet = p.stain(i, Some("class")); p.dm().insert(u, i, (b != usize::MAX).then_some(b)); let st = was || p.styled(i) || p.d().tag(u) == "style"; if !p.stain(i, Some("class")) || !quiet { p.touch(st) } true })?) }),
    ("off", |a| { let i = id(a, 0); page(|p| if p.has(i) { let st = p.styled(i); let quiet = p.stain(i, Some("class")); p.dm().detach(i); if !quiet { p.touch(st) } })?; ok!(true) }),
    ("copy", |a| { let (i, d) = (id(a, 0), yes(a, 1)); Ok(n(page(|p| { let c = if p.has(i) { p.dm().copy(i, d) } else { None }; if let Some(c) = c.filter(|c| p.d().tag(*c) == FRAG) { p.kept.insert(c); } c })?)) }),
    ("html", |a| { let (i, t) = (id(a, 0), text(a, 1)?); ok!(page(|p| { if !p.has(i) || p.d().full() { return false } let mut st = p.styled(i); p.empty(i); html::parse_into(p.dm(), i, &t); if t.contains("<style") || t.contains("<link") { st = true } if t.contains("<script") { let mut l = vec![]; p.d().walk(i, &mut |d, x| { if d.tag(x) == "script" { l.push(x) } true }); p.ran.extend(l) } p.altered(i, st, None); true })?) }),
    ("inner", |a| { let i = id(a, 0); Ok(s(&page(|p| { let mut o = String::new(); if p.has(i) { for k in &p.d().nodes[i].kids { html::write(p.d(), *k, &mut o, 0) } } o })?)) }),
    ("outer", |a| { let i = id(a, 0); Ok(s(&page(|p| { let mut o = String::new(); if p.has(i) { html::write(p.d(), i, &mut o, 0) } o })?)) }),
    ("attr", |a| { let (i, k) = (id(a, 0), text(a, 1)?); Ok(opt(page(|p| p.has(i).then(|| p.d().attr(i, &k).map(String::from)).flatten())?)) }),
    ("set", |a| { let (i, k, v) = (id(a, 0), text(a, 1)?, text(a, 2)?); page(|p| if p.has(i) { if p.d().attr(i, &k) == Some(&v) { return } p.dm().set_attr(i, &k, Some(&v)); let st = matches!(p.d().tag(i), "link" | "style") && p.d().live(i); if p.d().tag(i) == "input" && matches!(k.as_str(), "value" | "checked") { p.unstore(i); } p.altered(i, st, Some(&k)) })?; ok!(true) }),
    ("del", |a| { let (i, k) = (id(a, 0), text(a, 1)?); page(|p| if p.has(i) { p.dm().set_attr(i, &k, None); let st = matches!(p.d().tag(i), "link" | "style"); p.altered(i, st, Some(&k)) })?; ok!(true) }),
    ("names", |a| { let i = id(a, 0); let l = page(|p| match p.d().nodes.get(i).map(|x| &x.data) { Some(Data::Elem { attrs, .. }) => attrs.iter().map(|x| s(&x.0)).collect(), _ => vec![] })?; list(l) }),
    ("byid", |a| { let k = text(a, 0)?; Ok(n(page(|p| p.d().id(&k))?)) }),
    ("find", |a| { let (i, q) = (id(a, 0), text(a, 1)?); page(|p| p.query(i, &q, true)).map(|l| l.map_or(V::Null, |l| n(l.first().copied()))) }),
    ("all", |a| { let (i, q) = (id(a, 0), text(a, 1)?); match page(|p| p.query(i, &q, false))? { Some(l) => list(l.into_iter().map(|x| n(Some(x)))), None => Ok(V::Null) } }),
    ("is", |a| { let (i, q) = (id(a, 0), text(a, 1)?); page(|p| p.selector(&q).map(|l| p.has(i) && p.d().is_elem(i) && l.iter().any(|x| x.matches(p.d(), i)))).map(|r| r.map_or(V::Null, V::from)) }),
    // Ekrandaki yeri ve ölçüsü; `transform` ile büyütülmüşse ardından kendi ölçüsü
    ("rect", |a| { let i = id(a, 0); match page(|p| p.rect(i).map(|r| (r, p.plain_size(i, &r))))? { Some((r, f)) => list(r.into_iter().chain(f.into_iter().flat_map(|f| [f.0, f.1])).map(|v| V::Num(v as f64))), None => Ok(V::Null) } }),
    ("at", |a| { let (x, y) = (num(a, 0) as f32, num(a, 1) as f32); Ok(n(page(|p| { p.placed(); let y = y + p.y; p.under(x, y) })?)) }),
    ("look", |a| { let (i, k) = (id(a, 0), text(a, 1)?); Ok(opt(page(|p| p.look(i, &k))?)) }),
    // Bilinen CSS özellikleri; desteklenen 2, yalnızca adı tanınan 1
    ("longs", |_| Ok(s(style::longs()))),
    ("knows", |a| { let k = text(a, 0)?; Ok(V::Num(if crate::css::knows(&k) { 2.0 } else { style::named(&k) as u8 as f64 })) }),
    ("val", |a| { let i = id(a, 0); Ok(s(&page(|p| if p.has(i) { p.current(i) } else { String::new() })?)) }),
    ("owner", |a| { let i = id(a, 0); Ok(n(page(|p| if p.has(i) { p.d().owner(i) } else { None })?)) }),
    ("members", |a| { let i = id(a, 0); let l = page(|p| if p.has(i) { p.d().members(i) } else { vec![] })?; list(l.into_iter().map(|x| n(Some(x)))) }),
    ("picked", |a| { let i = id(a, 0); let l = page(|p| if p.has(i) { p.d().picked(i) } else { vec![] })?; list(l.into_iter().map(|x| n(Some(x)))) }),
    ("pick", |a| { let (i, o, k) = (id(a, 0), id(a, 1), id(a, 2)); page(|p| if p.has(i) { let o = Some(o).filter(|o| p.has(*o)); p.pick(i, o, [Pick::Only, Pick::On, Pick::Off, Pick::Clear][k.min(3)]); p.touch(false) })?; ok!(true) }),
    ("setval", |a| { let (i, v) = (id(a, 0), text(a, 1)?); page(|p| if p.has(i) { if p.focus.is_some_and(|f| f.0 == i) && p.current(i) != v { (p.focus, p.tail) = (Some((i, v.chars().count())), None) } if p.kind(i) == "file" { if v.is_empty() { p.put_files(i, vec![]) } return } if p.d().tag(i) == "select" { let o = p.d().options(i).into_iter().find(|x| crate::layout::option_value(p.d(), *x) == v); p.pick(i, o, Pick::Only) } else { p.store(i, v) } p.touch(false) })?; ok!(true) }),
    ("files", |a| { let i = id(a, 0); list(page(|p| p.docs.get(&i).map(|l| l.iter().map(|d| V::List(vec![s(&d.name), s(&d.kind), V::Num(d.time), V::Bytes(d.data.clone())])).collect::<Vec<_>>()))?.unwrap_or_default()) }),
    ("filemark", |a| { let i = id(a, 0); let n = page(|p| p.marks.get(&i).copied().unwrap_or(0))?; Ok(V::Num(n as f64)) }),
    ("putfile", |a| {
        let (i, d) = (id(a, 0), crate::page::Doc { name: text(a, 1)?, kind: text(a, 2)?, time: num(a, 3), data: a.bytes(4).unwrap_or_default() });
        page(|p| if p.has(i) && p.kind(i) == "file" { let mut l = p.docs.remove(&i).unwrap_or_default(); if l.iter().map(|d| d.data.len()).sum::<usize>() + d.data.len() <= crate::page::HEFTY { l.push(d) } p.put_files(i, l) })?;
        ok!(true)
    }),
    ("on", |a| { let i = id(a, 0); ok!(page(|p| p.has(i) && p.checked(i))?) }),
    ("seton", |a| { let (i, v) = (id(a, 0), yes(a, 1)); page(|p| if p.has(i) && matches!(p.kind(i).as_str(), "checkbox" | "radio") { if v && p.kind(i) == "radio" { p.toggle(i); } p.store(i, if v { "1" } else { "0" }.into()); p.touch(false) })?; ok!(true) }),
    ("focus", |a| { let i = id(a, 0); page(|p| { let f = (p.has(i) && p.editable(i)).then(|| (i, p.current(i).chars().count())); if f != p.focus { p.focus = f; p.typed = false; p.soon(0) } p.attend(p.has(i).then_some(i)) })?; ok!(true) }),
    ("sel", |a| { let i = id(a, 0); Ok(page(|p| p.has(i).then(|| p.choice(i)).flatten())?.map_or(V::Null, |(a, b)| V::List(vec![V::from(a as f32), V::from(b as f32)].into()))) }),
    ("setsel", |a| { let (i, x, y) = (id(a, 0), num(a, 1), num(a, 2)); page(|p| if p.has(i) { p.choose(i, x.max(0.0) as usize, y.max(0.0) as usize) })?; ok!(true) }),
    ("act", |a| { let i = id(a, 0); page(|p| if let Some(t) = p.has(i).then(|| paint::target(p.d(), i)).flatten() { if p.toggle(t).is_some() { p.jobs.push_back(Job::Input(t, "input")); p.jobs.push_back(Job::Input(t, "change")) } else { p.click(t, 0.0, false) } })?; ok!(true) }),
    ("submit", |a| { let (f, b) = (id(a, 0), id(a, 1)); page(|p| if p.has(f) { let b = p.has(b).then_some(b); p.send_form(b, f) })?; ok!(true) }),
    ("listen", |a| { let (i, t) = (id(a, 0), text(a, 1)?); page(|p| { if matches!(t.as_str(), "load" | "error") && p.has(i) && p.tag(i) == "img" && p.picture(i).is_some_and(|k| !p.sizes.contains_key(&k)) { p.watch(i) } if p.types.len() < 400 && p.types.insert(t) { p.soon(30) } })?; ok!(true) }),
    // document.write: `innerHTML` ile gelen betikler çalışmaz, yazılanlar ise çalışır
    ("writes", |a| { let (on, i) = (yes(a, 0), id(a, 1)); page(|p| if on { p.writes = Some(p.wrote); if p.has(i) { let mut l = vec![]; p.d().walk(i, &mut |d, x| { if d.tag(x) == "script" { l.push(x) } true }); for x in l { p.ran.remove(&x); } } } else { p.wrote = p.writes.take().unwrap_or(0) })?; ok!(true) }),
    ("rank", |a| { let i = id(a, 0); page(|p| p.ranked.insert(i))?; ok!(true) }),
    ("scripts", |a| {
        let i = id(a, 0);
        let l = page(|p| p.inserted(i))?;
        for (at, src) in l {
            let at = page(|p| p.script_at(at))?;
            a.run(&src, &at)?;
        }
        ok!(true)
    }),
    // İsteyen betiğin adresi: V8 kendisini, Boa listedeki sırasını söyler
    ("bring", |a| { let (i, b, t) = (num(a, 0) as u32, a.num(1), text(a, 2)?); let by = if b.is_some() { String::new() } else { text(a, 1)? }; page(|p| { let at = b.map_or(by, |b| p.bases.get(b as usize).cloned().unwrap_or_default()); let at = at.split(ates::WORLD).next().unwrap_or(""); let u = p.locate(&t, at).map(|u| match i >> PART { 0 => u, w => format!("{u}{}{w}", ates::WORLD) }); p.jobs.push_back(Job::Bring(i, u)) })?; ok!(true) }),
    ("locate", |a| { let (t, at) = (text(a, 0)?, text(a, 1)?); Ok(opt(page(|p| p.locate(&t, &at))?)) }),
    ("draw", |a| { let (i, t) = (id(a, 0), text(a, 1)?); page(|p| p.draw(i, &t))?; ok!(true) }),
    ("resize", |a| { let i = id(a, 0); page(|p| { p.boards.remove(&i); p.pics.retain(|k, _| *k.0 != *format!("tuval:{i}")); })?; ok!(true) }),
    ("faces", |a| { let i = a.num(0).filter(|i| *i >= 0.0).map(|i| i as usize); Ok(V::from(page(|p| p.fonts(i))?)) }),
    ("measure", |a| { let (f, t) = (text(a, 0)?, text(a, 1)?); let v = page(|p| crate::canvas::measure(&mut p.sh, &f, &t))?; list(v.map(|v| V::Num(v as f64))) }),
    ("pixels", |a| {
        let (i, x, y, w, h) = (id(a, 0), num(a, 1) as i32, num(a, 2) as i32, num(a, 3).clamp(1.0, 16384.0) as u32, num(a, 4).clamp(1.0, 16384.0) as u32);
        if w as usize * h as usize > crate::canvas::MOST { return Ok(V::Null) }
        let Some(v) = page(|p| p.board(i).filter(|b| !b.taint).map(|b| b.full().read(x, y, w, h)))? else { return Ok(V::Null) };
        Ok(V::Bytes(v))
    }),
    ("paste", |a| {
        let (i, w, x, y) = (id(a, 0), num(a, 2) as u32, num(a, 3) as i32, num(a, 4) as i32);
        let Some(d) = a.bytes(1) else { return ok!(false) };
        page(|p| { if let Some(b) = p.board(i) { b.full().write(&d, w, x, y) } if p.frame.is_none() { p.frame = Some(Instant::now() + Duration::from_millis(15)) } })?;
        ok!(true)
    }),
    ("gl", webgl::call),
    ("snap", |a| { let i = id(a, 0); Ok(opt(page(|p| p.board(i).filter(|b| !b.taint).and_then(|b| b.full().png()))?)) }),
    // Eklentilerin dünyaları: hepsine ya da yalnızca sayfaya; ortak değişiklik sayacı
    ("cast", |a| { let b = a.pack(0)?; a.cast(vec![s("far"), V::Packed(b)], None) }),
    ("ask", |a| { let b = a.pack(0)?; a.cast(vec![s("far"), V::Packed(b)], Some(0)) }),
    ("stir", |a| { let more = yes(a, 0); Ok(V::Num(page(|p| { p.stirred += more as u32; p.stirred })? as f64 + 1e9)) }),
    ("ekl", |a| { let (i, t) = (text(a, 0)?, text(a, 1)?); page(|p| if p.crowd.iter().any(|g| g.id == i) { (p.out)(Ev::Ext(i, p.addr.to_string(), t)) })?; Ok(V::Undef) }),
    ("frame", |_| { page(|p| p.beat = true)?; ok!(true) }),
    // Öğeyi bütün ekrana yayar; boşsa tam ekrandan çıkar. Yanıtı pencere verir
    // Üst katman, açılış sırasıyla: düğüm × 2, kipli pencereyse + 1
    ("top", |a| { let l: Vec<(Id, bool)> = (0..).map_while(|i| a.num(i)).filter(|v| *v >= 0.0).map(|v| (v as usize / 2, v as usize % 2 == 1)).collect(); page(|p| { let l: Vec<_> = l.into_iter().filter(|t| p.has(t.0)).collect(); if p.d().tops != l { p.dm().tops = l; p.touch(false) } })?; ok!(true) }),
    ("full", |a| { let i = (num(a, 0) >= 0.0).then(|| id(a, 0)); page(|p| { p.wide = i.filter(|i| p.has(*i)); let on = p.wide.is_some(); (p.out)(Ev::Full(on)) })?; ok!(true) }),
    ("bbox", |a| { let i = id(a, 0); list(page(|p| p.bbox(i))?.map(|v| V::Num(v as f64))) }),
    ("ctm", |a| { let (i, d) = (id(a, 0), yes(a, 1)); list(page(|p| p.ctm(i, d))?.map(|v| V::Num(v as f64))) }),
    ("length", |a| { let i = id(a, 0); ok!(page(|p| p.length(i))?) }),
    ("au", |a| {
        let op = text(a, 0)?;
        if op == "read" { let (i, r, b) = (num(a, 1) as u32, num(a, 2) as f32, a.bytes(3).unwrap_or_default()); page(|p| p.task(async move { What::Heard(i, tokio::task::spawn_blocking(move || sound::open(b, r)).await.ok().flatten()) }))?; return Ok(V::Undef) }
        // Sayfa, kullanıcı dokunana kadar ses çıkaramaz
        if op == "run" && !page(|p| p.met)? { return Ok(V::Bool(false)) }
        page(|p| { let (gen, tx) = (p.gen, p.tx.clone()); p.sound.call(&op, a, move |i| drop(tx.send(Cmd::Net(gen, What::Hushed(i))))) })?.map_err(Halt::Range)
    }),
    ("solid", |a| { let i = id(a, 0); page(|p| p.solid.insert(i))?; ok!(true) }),
    ("current", |a| { let i = id(a, 0); Ok(s(&page(|p| p.has(i).then(|| p.picture(i)).flatten().map_or(String::new(), |k| k.to_string()))?)) }),
    ("watch", |a| { let i = id(a, 0); page(|p| if p.has(i) { p.watch(i) })?; ok!(true) }),
    ("natural", |a| { let i = id(a, 0); match page(|p| p.has(i).then(|| p.chosen(i)).flatten().map(|(k, d)| p.sizes.get(&k).map_or([0.0, 0.0, 0.0], |s| [(s.w / d).round(), (s.h / d).round(), 1.0])))? { Some(v) => list(v.map(|v| V::Num(v as f64))), None => Ok(V::Null) } }),
    ("came", |_| Ok(s(&page(|p| p.came.clone())?))),
    ("url", |_| Ok(s(&page(|p| p.addr.to_string())?))),
    ("base", |_| Ok(s(&page(|p| p.url.to_string())?))),
    ("parse", |a| {
        let (u, b) = (text(a, 0)?, text(a, 1)?);
        let r = if b.is_empty() { Url::parse(u.trim()) } else { Url::parse(b.trim()).and_then(|b| b.join(u.trim())) };
        let Ok(u) = r else { return Ok(V::Null) };
        let q = |c: char, v: Option<&str>| v.filter(|v| !v.is_empty()).map_or(String::new(), |v| format!("{c}{v}"));
        let port = u.port().map_or(String::new(), |p| p.to_string());
        let host = u.host_str().unwrap_or("").to_string();
        let l = [u.to_string(), format!("{}:", u.scheme()), if port.is_empty() { host.clone() } else { format!("{host}:{port}") }, host, port, u.path().into(), q('?', u.query()), q('#', u.fragment()), u.origin().ascii_serialization()];
        list(l.iter().map(|x| s(x)))
    }),
    ("go", |a| { let (u, r) = (text(a, 0)?, yes(a, 1)); page(|p| p.navigate(&u, r))?; ok!(true) }),
    ("push", |a| { let (u, r) = (text(a, 0)?, yes(a, 1)); ok!(page(|p| p.push(&u, r))?) }),
    ("entry", |_| page(|p| V::List(vec![V::Num(p.trail.get(p.step).copied().unwrap_or(0) as f64), V::Num(p.trail.len() as f64)]))),
    ("back", |a| { let d = num(a, 0) as i32; page(|p| (p.out)(Ev::Hop(d)))?; ok!(true) }),
    ("pop", |a| { let u = text(a, 0)?; page(|p| if p.touched() { if let Ok(u) = Url::parse(&u) { p.gesture = Instant::now() - Duration::from_secs(60); p.follow(u.as_str(), true) } })?; ok!(true) }),
    ("cookie", |_| Ok(s(&page(|p| p.ctx.net.cookie(&p.addr, &p.within()))?))),
    ("setcookie", |a| { let t = text(a, 0)?; page(|p| p.ctx.net.set_cookie(&p.addr, &t, &p.within()))?; ok!(true) }),
    ("title", |_| { page(|p| p.retitle())?; ok!(true) }),
    ("sound", |a| { let i = id(a, 0); page(|p| V::from(if p.has(i) { p.d().sound(i).map_or(-1.0, |v| v as u8 as f32) } else { -1.0 })) }),
    ("warn", |a| { let t = text(a, 0)?; page(|p| if p.says < 30 { p.says += 1; (p.out)(Ev::Say(t.chars().take(160).collect())) })?; ok!(true) }),
    ("toast", |a| { let t = text(a, 0)?; page(|p| if p.says < 5 { p.says += 1; (p.out)(Ev::Say(format!("Sayfa diyor ki: {}", t.chars().take(160).collect::<String>()))) })?; ok!(true) }),
    ("picker", |a| { let n = id(a, 0); page(|p| if p.touched() && p.has(n) { p.picker(n) })?; ok!(true) }),
    ("copyText", |a| { let t = text(a, 0)?; page(|p| if p.touched() { (p.out)(Ev::Copy(t.chars().take(100_000).collect())) })?; ok!(true) }),
    // Kendi betiklerimizin hata kaydına yazdığı satır; sayfa başına en çok yirmi
    ("jot", |a| { let t = text(a, 0)?; page(|p| if p.jots < 20 { p.jots += 1; crate::store::log(&format!("{t} {}", p.sour).chars().take(400).collect::<String>().replace(['\n', '\r'], " ")) })?; ok!(true) }),
    ("need", |a| { let (t, sure) = (text(a, 0)?, num(a, 1) == 1.0); page(|p| if sure { if crate::noisy() { eprintln!("motor değişiyor: {t}") } (p.out)(Ev::Need(t, true)) } else if p.touched() { p.needs(&t) })?; ok!(true) }),
    ("inlineOk", |_| ok!(page(|p| p.csp.inline(""))?)),
    ("size", |_| { let v = page(|p| [p.vw, p.vh, p.k])?; list(v.map(|v| V::Num(v as f64))) }),
    // Yazı kutusundaki metnin, kaydırmadan görünmesi için gereken boyu
    ("depth", |a| { let i = id(a, 0); page(|p| { let r = p.rect(i)?; p.depth(i, r[2]) }).map(|v| v.map_or(V::Null, |v| V::Num(v as f64))) }),
    ("span", |a| { let i = id(a, 0); match page(|p| p.span(i))? { Some((w, h)) => list([V::Num(w as f64), V::Num(h as f64)]), None => Ok(V::Null) } }),
    ("scroll", |a| { let all = yes(a, 0); let v = page(|p| [p.y, if all { p.tall() } else { 0.0 }])?; list(v.map(|v| V::Num(v as f64))) }),
    ("roll", |a| { let i = id(a, 0); match page(|p| { p.rect(i); let r = p.rolls.get(&i).copied().unwrap_or_default(); p.areas.get(&i).map(|a| [r.0.min(a.max.0), r.1.min(a.max.1), a.max.0, a.max.1, a.r.w, a.r.h]) })? { Some(v) => list(v.map(|v| V::Num(v as f64))), None => Ok(V::Null) } }),
    ("rollTo", |a| { let (i, x, y) = (id(a, 0), num(a, 1) as f32, num(a, 2) as f32); page(|p| { p.rect(i); if let Some((mx, my)) = p.areas.get(&i).map(|a| a.max) { let (x, y) = (x.clamp(0.0, mx), y.clamp(0.0, my)); let o = p.rolls.get(&i).copied().unwrap_or_default(); if (x - o.0).abs() + (y - o.1).abs() > 0.4 { p.rolls.insert(i, (x, y, o.2 + 1)); p.rolled(i) } } })?; ok!(true) }),
    ("scrollTo", |a| { let y = num(a, 0).max(0.0) as f32; page(|p| p.leap_to(y))?; ok!(true) }),
    ("media", |a| { let q = text(a, 0)?; ok!(page(|p| css::media(&q, p.media()))?) }),
    ("supports", |a| ok!(css::supports(&text(a, 0)?))),
    ("agent", |_| Ok(s(&page(|p| p.ctx.net.agent(&p.addr))?))),
    ("now", |_| ok!(page(|p| (p.born.elapsed().as_secs_f64() * 10_000.0).round() / 10.0)?)),
    ("rand", |a| { let mut b = vec![0u8; (num(a, 0) as usize).min(65536)]; ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b).map_err(|_| Halt::Stop)?; Ok(V::Bytes(b)) }),
    ("timer", |a| { let (i, ms, rep) = (num(a, 0) as u32, num(a, 1).clamp(0.0, 2e9) as u64, yes(a, 2)); page(|p| if p.timers.len() < 5000 { let d = Duration::from_millis(ms.max(1)); p.timers.push((Instant::now() + d, i, rep.then_some(d))) })?; ok!(true) }),
    // element.animate(): no, öğe, kareler, süre, bekleme, tekrar (eksi: sonsuz), şimdiki yeri, yön, dolgu, eğri, duruyor mu
    ("move", |a| {
        let (i, n, css, t) = (num(a, 0), id(a, 1), text(a, 2)?, [3, 4, 5, 6].map(|i| num(a, i) as f32));
        let how = [text(a, 7)?, text(a, 8)?, text(a, 9)?];
        let held = yes(a, 10);
        page(|p| p.animate(i, n, &css, &t, how, held))?;
        ok!(true)
    }),
    ("unmove", |a| { let (i, n) = (num(a, 0), id(a, 1)); page(|p| p.unanimate(i, n))?; ok!(true) }),
    ("untimer", |a| { let i = num(a, 0) as u32; page(|p| p.timers.retain(|t| t.1 != i))?; ok!(true) }),
    // Beklemeli istek (`open(…, false)`): yanıt gelene kadar sayfanın betikleri durur
    ("await", |a| {
        let (m, u, h, t) = (text(a, 0)?, text(a, 1)?, text(a, 2)?, text(a, 3)?);
        let b = if a.none(4) { None } else { a.bytes(4) };
        let f = page(|p| p.fetch_now(m, u, h, t, b))?;
        match ates::waiting(f) {
            Ok(r) => { let h: String = r.head.iter().filter(|h| !h.0.starts_with("set-cookie")).map(|h| format!("{}: {}\n", h.0, h.1)).collect(); Ok(V::List(vec![V::Num(r.status as f64), s(r.url.as_str()), s(&h), V::Bytes(r.body)])) }
            Err(e) => { if crate::noisy() { eprintln!("ağ: beklemeli: {e}") } Ok(V::Null) }
        }
    }),
    ("send", |a| { let (i, m, u, h, t) = (num(a, 0) as u32, text(a, 1)?, text(a, 2)?, text(a, 3)?, text(a, 4)?); let b = if a.none(5) { None } else { a.bytes(5) }; page(|p| p.send_flow(i, m, u, h, t, b))?; ok!(true) }),
    ("cut", |a| { let i = num(a, 0) as u32; page(|p| { p.wires.remove(&i); if let Some(h) = p.flows.remove(&i) { h.abort() } })?; ok!(true) }),
    // Canlı bağlantıya ileti: tür, içerik
    ("wire", |a| { let (i, op) = (num(a, 0) as u32, num(a, 1) as u8); let b = a.bytes(2).unwrap_or_default(); if !matches!(op, 1 | 2 | 8) || op == 8 && b.len() > 125 { return ok!(false) } page(|p| { if let Some(w) = p.wires.get(&i) { let _ = w.send([&[op], &b[..]].concat()); } })?; ok!(true) }),
    // Arka plan işçileri: kim olduğu, başlatma, ileti, bitirme, kopya, beklemeli dosya
    ("crew", |a| {
        let (op, i) = (text(a, 0)?, num(a, 1) as u32);
        match &*op {
            "who" => page(|p| p.boss.as_ref().map_or(V::Null, |b| V::List(vec![s(&b.name), s(&b.url)]))),
            "start" => { let (u, n, m) = (text(a, 2)?, text(a, 3)?, yes(a, 4)); ok!(page(|p| p.hire(i, &u, n, m))?) }
            "post" => { let b = a.pack(2)?; page(|p| p.pass_on(i, b))?; ok!(true) }
            "end" => { page(|p| p.fire_crew(i))?; ok!(true) }
            "copy" => Ok(V::Packed(a.pack(1)?)),
            // Yalnızca işçide: sayfa beklemez
            "run" | "ask" => {
                let run = op == "run";
                let Ok(u) = url::Url::parse(&text(a, 1)?) else { return Ok(V::Null) };
                let Some(f) = page(|p| (p.boss.is_some() || p.crowd.iter().any(|g| g.page)).then(|| p.ask_now(u.clone(), if run { crate::net::Kind::Script } else { crate::net::Kind::Fetch })))? else { return Ok(V::Null) };
                let r = match f() { Ok(r) => r, Err(e) => { if crate::noisy() { eprintln!("ağ: beklemeli {u}: {e}") } return Ok(V::Null) } };
                let ct = r.head.get("content-type").cloned().unwrap_or_default();
                if !run { return Ok(V::List(vec![V::Num(r.status as f64), s(r.url.as_str()), s(&ct), V::Bytes(r.body)])) }
                if r.status != 200 || ct.contains("html") { return Ok(V::Null) }
                a.load(&decode_text(&r.body, if ct.contains("charset") { &ct } else { "charset=utf-8" }), u.as_str())?;
                ok!(true)
            }
            _ => Ok(V::Undef),
        }
    }),
    // Sayfanın içindeki sayfalar
    ("nest", |a| {
        let op = text(a, 0)?;
        match &*op {
            "who" => page(|p| p.perch.as_ref().map_or(V::Null, |w| V::List([w.name.as_str(), if w.lone { "null" } else { "" }].into_iter().chain(w.above.iter().map(String::as_str)).map(s).collect()))),
            // (düğüm, kime, ileti)
            "say" => { let (n, to, b) = (id(a, 1), text(a, 2)?, a.pack(3)?); page(|p| p.say_in(n, to, b))?; ok!(true) }
            // (kime, ileti, en dıştakine mi)
            "up" => { let (to, b, top) = (text(a, 1)?, a.pack(2)?, yes(a, 3)); page(|p| (p.out)(Ev::Up(Up::Say { from: String::new(), to, body: b, top })))?; ok!(true) }
            // Kendi numarası, sonra aynı sayfanın içindekiler: numarası, adı, kaynağı bizimkiyle aynı mı
            "kin" => page(|p| p.perch.as_ref().map_or(V::Null, |w| V::List([V::Num(w.me as f64)].into_iter().chain(w.kin.iter().flat_map(|k| [V::Num(k.0 as f64), s(&k.1), V::from(k.2)])).collect()))),
            // (hangisine, kime, ileti)
            "beside" => { let (who, to, body) = (id(a, 1), text(a, 2)?, a.pack(3)?); page(|p| (p.out)(Ev::Up(Up::Beside { from: String::new(), to, body, who })))?; ok!(true) }
            "html" => { let (n, h) = (id(a, 1), text(a, 2)?); page(|p| p.write_in(n, h))?; ok!(true) }
            "go" => { let (u, top) = (text(a, 1)?, yes(a, 2)); page(|p| if let Some(u) = p.resolve(&u) { p.go_up(u, top) })?; ok!(true) }
            _ => Ok(V::Undef),
        }
    }),
    ("film", |a| { let (op, n) = (text(a, 0)?, id(a, 1)); page(|p| p.film(&op, n, a))? }),
    // Sıkıştırma: tür, sıkıştır mı, bayt
    ("zip", |a| {
        use flate2::{read::*, Compression};
        use std::io::Read;
        const MOST: u64 = 256 << 20;
        let (k, pack, b) = (text(a, 0)?, yes(a, 1), a.bytes(2).unwrap_or_default());
        let (b, c, mut o) = (&b[..], Compression::default(), vec![]);
        let r = match (&*k, pack) {
            ("gzip", true) => GzEncoder::new(b, c).read_to_end(&mut o), ("deflate", true) => ZlibEncoder::new(b, c).read_to_end(&mut o), (_, true) => DeflateEncoder::new(b, c).read_to_end(&mut o),
            ("gzip", _) => GzDecoder::new(b).take(MOST).read_to_end(&mut o), ("deflate", _) => ZlibDecoder::new(b).take(MOST).read_to_end(&mut o), _ => DeflateDecoder::new(b).take(MOST).read_to_end(&mut o),
        };
        Ok(if r.is_ok() { V::Bytes(o) } else { V::Null })
    }),
    // crypto.subtle
    ("digest", |a| { let (h, b) = (text(a, 0)?, a.bytes(1).unwrap_or_default()); Ok(V::Bytes(ring::digest::digest(hash(&h).digest_algorithm(), &b).as_ref().to_vec())) }),
    ("hmac", |a| { let (h, k, b) = (text(a, 0)?, a.bytes(1).unwrap_or_default(), a.bytes(2).unwrap_or_default()); Ok(V::Bytes(ring::hmac::sign(&ring::hmac::Key::new(hash(&h), &k), &b).as_ref().to_vec())) }),
    // (yöntem, özet, anahtar, tuz, bilgi, tur, uzunluk)
    ("derive", |a| {
        use ring::{hkdf, pbkdf2};
        struct Len(usize);
        impl hkdf::KeyType for Len { fn len(&self) -> usize { self.0 } }
        let (m, h, k, salt, info, n, len) = (text(a, 0)?, text(a, 1)?, a.bytes(2).unwrap_or_default(), a.bytes(3).unwrap_or_default(), a.bytes(4).unwrap_or_default(), num(a, 5) as u32, num(a, 6) as usize);
        if len == 0 || len > 1 << 16 { return Ok(V::Null) }
        let mut o = vec![0; len];
        if m == "HKDF" {
            let h = match &*h { "SHA-1" => hkdf::HKDF_SHA1_FOR_LEGACY_USE_ONLY, "SHA-256" => hkdf::HKDF_SHA256, "SHA-384" => hkdf::HKDF_SHA384, _ => hkdf::HKDF_SHA512 };
            let key = hkdf::Salt::new(h, &salt).extract(&k);
            return Ok(if key.expand(&[&info], Len(len)).and_then(|x| x.fill(&mut o)).is_ok() { V::Bytes(o) } else { V::Null });
        }
        // Tur sayısı sayfanın süresini aşmasın
        let Some(n) = std::num::NonZeroU32::new(n).filter(|n| n.get() as usize * len.div_ceil(20) <= 40_000_000) else { return Ok(V::Null) };
        let h = match &*h { "SHA-1" => pbkdf2::PBKDF2_HMAC_SHA1, "SHA-256" => pbkdf2::PBKDF2_HMAC_SHA256, "SHA-384" => pbkdf2::PBKDF2_HMAC_SHA384, _ => pbkdf2::PBKDF2_HMAC_SHA512 };
        pbkdf2::derive(h, n, &salt, &k, &mut o);
        Ok(V::Bytes(o))
    }),
    // (şifrele mi, anahtar, başlangıç sayısı, veri, ek veri)
    ("seal", |a| {
        use ring::aead::*;
        let (on, k, iv, mut d, extra) = (yes(a, 0), a.bytes(1).unwrap_or_default(), a.bytes(2).unwrap_or_default(), a.bytes(3).unwrap_or_default(), a.bytes(4).unwrap_or_default());
        let how = if k.len() == 16 { &AES_128_GCM } else { &AES_256_GCM };
        let (Ok(k), Ok(iv)) = (UnboundKey::new(how, &k), Nonce::try_assume_unique_for_key(&iv)) else { return Ok(V::Null) };
        let k = LessSafeKey::new(k);
        if on { return Ok(if k.seal_in_place_append_tag(iv, Aad::from(&extra), &mut d).is_ok() { V::Bytes(d) } else { V::Null }) }
        let n = match k.open_in_place(iv, Aad::from(&extra), &mut d) { Ok(x) => x.len(), Err(_) => return Ok(V::Null) };
        d.truncate(n);
        Ok(V::Bytes(d))
    }),
    ("encode", |a| Ok(V::Bytes(text(a, 0)?.into_bytes()))),
    ("decode", |a| {
        let (l, b, strict) = (text(a, 0)?, a.bytes(1).unwrap_or_default(), yes(a, 2));
        if l == "utf-8" { return Ok(match String::from_utf8(b) { Ok(t) => V::Str(t), Err(_) if strict => V::Null, Err(e) => V::Str(String::from_utf8_lossy(e.as_bytes()).into_owned()) }) }
        let (t, bad) = encoding_rs::Encoding::for_label(l.as_bytes()).unwrap_or(encoding_rs::UTF_8).decode_without_bom_handling(&b);
        Ok(if bad && strict { V::Null } else { V::Str(t.into_owned()) })
    }),
    ("charset", |a| { let l = text(a, 0)?; Ok(opt(encoding_rs::Encoding::for_label(l.as_bytes()).map(|e| e.name().to_ascii_lowercase()))) }),
    ("fetch", |a| { let (i, m, u, h, t) = (num(a, 0) as u32, text(a, 1)?, text(a, 2)?, text(a, 3)?, text(a, 4)?); let b = if a.none(5) { None } else { Some(text(a, 5)?) }; page(|p| p.fetch(i, m, u, h, t, b))?; ok!(true) }),
    ("seed", |a| { let k = yes(a, 0); let l = page(|p| p.ctx.seed(&p.place(), k, &p.addr))?; let l: Vec<V> = l.into_iter().flat_map(|(k, v)| [s(&k), s(&v)]).collect(); list(l) }),
    ("keep", |a| { let (k, n, d) = (yes(a, 0), text(a, 1)?, a.none(2)); let v = text(a, 2)?; page(|p| p.ctx.keep(&p.place(), k, &p.addr, n, (!d).then_some(v)))?; ok!(true) }),
    // URL.createObjectURL ile adres verilen dosya ve adresin geri alınması
    ("hold", |a| { let (u, t, b) = (text(a, 0)?, text(a, 1)?, a.bytes(2).unwrap_or_default()); page(|p| p.blobs.put(u, t, b))?; ok!(true) }),
    ("revoke", |a| { let u = text(a, 0)?; page(|p| p.blobs.revoke(&u))?; ok!(true) }),
    // Sayfanın hazırladığı dosya yalnızca kullanıcı bir şeye bastıktan hemen sonra önerilir
    ("offer", |a| { let (t, b) = (text(a, 0)?, a.bytes(1).unwrap_or_default()); page(|p| if p.touched() && !b.is_empty() && b.len() < 200 << 20 { (p.out)(Ev::Keep { name: crate::net::clean_name(&t), data: b }) })?; ok!(true) }),
    ("noisy", |_| ok!(crate::chatty() as f64)),
    ("near", |a| ok!(if crate::noisy() { a.near(0) } else { String::new() })),
    ("log", |a| { let t = text(a, 0)?; page(|p| if t.starts_with("Hata") { p.complain(&t) } else if let (true, Some(at)) = (crate::noisy(), t.strip_prefix("?kural ")) { p.rules_at(at) } else if crate::noisy() { eprintln!("konsol: {}", t.chars().take(1000).collect::<String>()) })?; ok!(true) }),
];

pub const FRAG: &str = "#parça";

fn new_node(d: Data) -> Result<V, Halt> {
    let r = page(|p| (!p.d().full()).then(|| { let i = p.dm().make(d); p.kept.insert(i); i }))?;
    r.map(|i| n(Some(i))).ok_or_else(|| Halt::Range("Belge çok büyük".into()))
}
