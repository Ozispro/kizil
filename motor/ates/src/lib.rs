// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! "+Fire": KızılFire'ın V8 köprüsü. Sayfanın gördüğü nesneler (assets/dom.js) ve onların Rust'taki karşılıkları
//! (src/js.rs) Boa'da da V8'de de aynıdır; bu kitaplık yalnızca dili çalıştırır ve değerleri çevirir.
//! V8'in istediği `unsafe` satırlar bütün programda yalnızca buradadır.
use v8::{ValueDeserializerHelper, ValueSerializerHelper};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    ffi::c_void,
    panic::{catch_unwind, AssertUnwindSafe},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

/// İki dil motorunun da anladığı değer
#[derive(Debug, Clone, PartialEq)]
pub enum V {
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<V>),
    /// Betikte ArrayBuffer olur
    Bytes(Vec<u8>),
    /// Başka bir betik motorunda kopyalanmış değer (`Args::pack`); betikte yeniden kurulur
    Packed(Vec<u8>),
}
impl From<bool> for V { fn from(v: bool) -> Self { V::Bool(v) } }
impl From<f64> for V { fn from(v: f64) -> Self { V::Num(v) } }
impl From<f32> for V { fn from(v: f32) -> Self { V::Num(v as f64) } }
impl From<i32> for V { fn from(v: i32) -> Self { V::Num(v as f64) } }
impl From<u32> for V { fn from(v: u32) -> Self { V::Num(v as f64) } }
impl From<&str> for V { fn from(v: &str) -> Self { V::Str(v.into()) } }
impl From<String> for V { fn from(v: String) -> Self { V::Str(v) } }

/// Yerel işlev neden yarıda kaldı
pub enum Halt {
    /// Süre ya da bellek bitti, sayfa kapandı: betik yakalayamaz
    Stop,
    /// RangeError
    Range(String),
    /// Dil motoru kendi hatasını zaten fırlattı
    Thrown,
}

/// Yerel işlevin gördüğü bağımsız değişkenler
pub trait Args {
    fn num(&self, i: usize) -> Option<f64>;
    fn yes(&self, i: usize) -> bool;
    /// null, undefined ya da verilmemiş
    fn none(&self, i: usize) -> bool;
    fn text(&mut self, i: usize) -> Result<String, Halt>;
    /// ArrayBuffer ya da onun görünümü
    fn bytes(&mut self, i: usize) -> Option<Vec<u8>>;
    /// Betiği hemen çalıştırır; içindeki hata sayfaya bildirilir, işlevi durdurmaz
    fn run(&mut self, src: &str, at: &str) -> Result<(), Halt>;
    /// Betiği hemen çalıştırır; içindeki hata çağırana gider
    fn load(&mut self, src: &str, at: &str) -> Result<(), Halt> { self.run(src, at) }
    /// Değerin başka bir betik motoruna taşınabilen kopyası
    fn pack(&mut self, _: usize) -> Result<Vec<u8>, Halt> { Ok(vec![]) }
    /// Aynı sayfanın öteki dünyalarının (eklentiler) kapısını çağırır; yanıtları liste olarak döner.
    /// `only`: yalnızca bu dünya, yanıtı olduğu gibi döner
    fn cast(&mut self, _a: Vec<V>, _only: Option<usize>) -> Result<V, Halt> { Ok(V::Undef) }
    /// Hatanın çıktığı yerdeki kod parçası; bilinmiyorsa boş
    fn near(&mut self, _: usize) -> String { String::new() }
}
pub type Native = fn(&mut dyn Args) -> Result<V, Halt>;

/// Sayfanın köprüye verdiği işler
#[derive(Clone, Copy)]
pub struct Hooks {
    /// Modül adresini çözer: (ad, isteyen betiğin adresi)
    pub locate: fn(&str, &str) -> Option<String>,
    /// Yakalanmayan hata
    pub complain: fn(&str),
    /// Yakalanmayan söz (Promise) reddi; yalnızca günlüğe
    pub loose: fn(&str),
    /// Büyük betiğin adı, daha önce derlenmiş hâli ve sayfa durulunca (yeniden) saklanıp saklanmayacağı. None: bu sayfada saklanmaz
    pub known: fn(&str) -> Option<(String, Option<Vec<u8>>, bool)>,
    /// Derlenmiş hâli saklanır
    pub learn: fn(String, Vec<u8>),
}
/// Bundan küçük betiği yeniden derlemek saklamaktan ucuzdur
const BIG: usize = 64 << 10;

/// Betik motoru artık kullanılamaz
pub struct Dead;
/// Modül çizgesinin durumu
pub enum Graph { Ready, Missing(Vec<String>), Bad(String) }

/// Reddedilip karşılanmayan söz: kimliği, okunur hâli, kendisi, nedeni
struct Loose { id: i32, text: String, p: v8::Global<v8::Promise>, why: v8::Global<v8::Value> }
struct Mod { /** ait olduğu dünya */ w: usize, at: String, m: v8::Global<v8::Module>, asks: Vec<String>, json: Option<String> }
/// Sayfanın betiklerinin çalıştığı ayrı bir dünya: ilki sayfanın kendisi, gerisi birer eklenti. Belge ortaktır, nesneler değildir
struct World { ctx: v8::Global<v8::Context>, gate: v8::Global<v8::Function> }
struct State {
    worlds: RefCell<Vec<World>>,
    natives: &'static [(&'static str, Native)],
    hooks: Hooks,
    mods: RefCell<Vec<Mod>>,
    by: RefCell<HashMap<String, Option<usize>>>,
    /// Modülün V8'deki kimliği → sırası
    ids: RefCell<HashMap<i32, usize>>,
    loose: RefCell<Vec<Loose>>,
    /// İlk kez derlenen büyük betikler; sayfa durulunca derlenmiş hâlleri saklanır
    young: RefCell<Vec<(String, v8::Global<v8::UnboundScript>)>>,
    dead: Cell<bool>,
}

// ---- süre bekçisi ----

/// Geliştirme: uzun süren işin o anda nerede olduğu yazılır
pub static NOSY: AtomicBool = AtomicBool::new(false);
unsafe extern "C" fn peek(mut p: v8::UnsafeRawIsolatePtr, _: *mut c_void) {
    let iso = unsafe { v8::Isolate::ref_from_raw_isolate_ptr_mut(&mut p) };
    let Some(ctx) = iso.get_slot::<v8::Global<v8::Context>>().cloned() else { return };
    v8::callback_scope!(unsafe s, iso);
    let ctx = v8::Local::new(s, &ctx);
    let s = &mut v8::ContextScope::new(s, ctx);
    let Some(t) = v8::StackTrace::current_stack_trace(s, 14) else { return };
    let l: Vec<String> = (0..t.get_frame_count()).filter_map(|i| {
        let f = t.get_frame(s, i)?;
        let n = f.get_function_name(s).map(|n| n.to_rust_string_lossy(s)).unwrap_or_default();
        let u = f.get_script_name(s).map(|n| n.to_rust_string_lossy(s)).unwrap_or_default();
        Some(format!("{n}@{}:{}:{}", u.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").chars().take(24).collect::<String>(), f.get_line_number(), f.get_column()))
    }).collect();
    // Sitenin en üstteki işlevinin çevresi
    let site = (0..t.get_frame_count()).find(|i| t.get_frame(s, *i).is_some_and(|f| f.get_script_name(s).is_none_or(|n| !n.to_rust_string_lossy(s).starts_with("kizil:")))).unwrap_or(0);
    let code = t.get_frame(s, site).and_then(|f| { let src = f.get_script_source(s)?.to_rust_string_lossy(s); let line = src.lines().nth(f.get_line_number().checked_sub(1)?)?; let c: Vec<char> = line.chars().skip(f.get_column().saturating_sub(260)).take(460).collect(); Some(c.into_iter().collect::<String>()) }).unwrap_or_default();
    eprintln!("iz: {} | {code}", l.join(" < "));
}

thread_local! {
    /// Bu iş parçacığında çalışan betiğin süresi
    static TICK: std::cell::RefCell<Option<Arc<AtomicU64>>> = const { std::cell::RefCell::new(None) };
}
/// Betik ağı beklerken süresi işlemez
pub fn waiting<T>(f: impl FnOnce() -> T) -> T {
    let t = TICK.with_borrow(|t| t.clone());
    let (left, from) = (t.as_ref().map_or(0, |t| t.swap(0, Relaxed)), clock());
    let r = f();
    if let Some(t) = t.filter(|_| left != 0) { t.store(left + clock().saturating_sub(from), Relaxed) }
    r
}

struct Slot { until: Arc<AtomicU64>, limit: u64, h: v8::IsolateHandle, stop: Option<Arc<AtomicBool>> }
static WATCH: Mutex<(Vec<Slot>, bool)> = Mutex::new((vec![], false));
fn clock() -> u64 {
    static BORN: OnceLock<Instant> = OnceLock::new();
    BORN.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}
/// Yerel işlev çağırmadan dönen döngüyü de durdurur
fn watch(until: Arc<AtomicU64>, limit: u64, h: v8::IsolateHandle) {
    let Ok(mut w) = WATCH.lock() else { return };
    w.0.push(Slot { until, limit, h, stop: None });
    if std::mem::replace(&mut w.1, true) { return }
    let _ = std::thread::Builder::new().name("bekci".into()).stack_size(128 << 10).spawn(|| loop {
        std::thread::sleep(Duration::from_millis(500));
        let Ok(mut w) = WATCH.lock() else { return };
        // Sahibi bırakılmış girişler düşer
        w.0.retain(|s| Arc::strong_count(&s.until) > 1);
        for s in &w.0 { let u = s.until.load(Relaxed); if u != 0 && u < clock() || s.stop.as_ref().is_some_and(|x| x.load(Relaxed)) { s.h.terminate_execution(); } else if NOSY.load(Relaxed) && u != 0 && u.saturating_sub(clock()) + 1200 < s.limit { s.h.request_interrupt(peek, std::ptr::null_mut()); } }
        if w.0.is_empty() { w.1 = false; return }
    });
}
/// Yığın dolmak üzere: betik durdurulur. Büyümekte olan dizi bir kez daha ikiye katlanabilsin diye pay bırakılır;
/// yer bulunamazsa V8 bütün süreci kapatır
unsafe extern "C" fn full(data: *mut c_void, now: usize, first: usize) -> usize {
    let h = unsafe { &*(data as *const v8::IsolateHandle) };
    h.terminate_execution();
    if now < first * 3 { now * 2 } else { now }
}

// ---- değerler ----

type Scope<'a, 's, 'i> = &'a mut v8::PinScope<'s, 'i>;

fn word<'s>(s: Scope<'_, 's, '_>, t: &str) -> v8::Local<'s, v8::String> {
    v8::String::new(s, t).unwrap_or_else(|| v8::String::empty(s))
}
fn put<'s>(s: Scope<'_, 's, '_>, v: V) -> v8::Local<'s, v8::Value> {
    match v {
        V::Undef => v8::undefined(s).into(),
        V::Null => v8::null(s).into(),
        V::Bool(b) => v8::Boolean::new(s, b).into(),
        // Rust'ta boş toplam eksi sıfırdır; tarayıcılar ölçülerde hep artı sıfır verir (sayfa ona bölerse sonuç eksi sonsuz olurdu)
        V::Num(n) => v8::Number::new(s, n + 0.0).into(),
        V::Str(t) => word(s, &t).into(),
        V::List(l) => { let l: Vec<_> = l.into_iter().map(|v| put(s, v)).collect(); v8::Array::new_with_elements(s, &l).into() }
        V::Bytes(b) => { let b = v8::ArrayBuffer::new_backing_store_from_vec(b).make_shared(); v8::ArrayBuffer::with_backing_store(s, &b).into() }
        V::Packed(b) => unpack(s, &b),
    }
}
struct Plain;
impl v8::ValueSerializerImpl for Plain {
    fn throw_data_clone_error<'s>(&self, s: &mut v8::PinScope<'s, '_>, m: v8::Local<'s, v8::String>) { let e = v8::Exception::type_error(s, m); s.throw_exception(e); }
    fn get_wasm_module_transfer_id(&self, _: &mut v8::PinScope<'_, '_>, _: v8::Local<v8::WasmModuleObject>) -> Option<u32> { None }
}
impl v8::ValueDeserializerImpl for Plain {}
fn unpack<'s>(s: Scope<'_, 's, '_>, b: &[u8]) -> v8::Local<'s, v8::Value> {
    let c = s.get_current_context();
    v8::tc_scope!(let t, s);
    let d = v8::ValueDeserializer::new(t, Box::new(Plain), b);
    let r = if d.read_header(c) == Some(true) { d.read_value(c) } else { None };
    r.unwrap_or_else(|| { t.reset(); v8::undefined(t).into() })
}
fn take(s: Scope<'_, '_, '_>, v: v8::Local<v8::Value>) -> V {
    if v.is_boolean() { V::Bool(v.is_true()) } else if v.is_null() { V::Null } else if let Some(n) = v.number_value(s).filter(|_| v.is_number()) { V::Num(n) } else if v.is_string() { V::Str(v.to_rust_string_lossy(s)) } else { V::Undef }
}
fn state(s: Scope<'_, '_, '_>) -> Option<Rc<State>> {
    s.get_slot::<Rc<State>>().cloned()
}
/// Hatanın okunur hâli: yığın izi varsa o
fn told(s: Scope<'_, '_, '_>, e: v8::Local<v8::Value>) -> String {
    let k = word(s, "stack");
    let stack = v8::Local::<v8::Object>::try_from(e).ok().and_then(|o| o.get(s, k.into())).filter(|v| v.is_string());
    stack.unwrap_or(e).to_rust_string_lossy(s)
}
/// Küçültülmüş betiklerde satır numarası işe yaramaz: hatanın çıktığı yerin çevresi
fn near(s: Scope<'_, '_, '_>, e: v8::Local<v8::Value>) -> Option<String> {
    if !e.is_native_error() { return None }
    // Sayfanın kendi betiklerinden, hataya en yakın olan
    let t = v8::Exception::get_stack_trace(s, e)?;
    let f = (0..t.get_frame_count()).filter_map(|i| t.get_frame(s, i)).find(|f| f.get_script_name(s).is_some_and(|n| !n.to_rust_string_lossy(s).starts_with("kizil:")))?;
    let src = f.get_script_source(s)?.to_rust_string_lossy(s);
    let l: Vec<u16> = src.lines().nth(f.get_line_number().saturating_sub(1))?.encode_utf16().skip(f.get_column().saturating_sub(260)).take(460).collect();
    Some(String::from_utf16_lossy(&l))
}
/// Yakalanmayan hatayı sayfaya bildirir (window.onerror); sayfa hazır değilse yalnızca günlüğe
fn mishap(s: Scope<'_, '_, '_>, st: &State, e: v8::Local<v8::Value>) {
    let (g, k, u) = (s.get_current_context().global(s), word(s, "$kizilHata"), v8::undefined(s));
    match g.get(s, k.into()).and_then(|f| v8::Local::<v8::Function>::try_from(f).ok()) {
        Some(f) => drop(f.call(s, u.into(), &[e])),
        None => { let t = told(s, e); (st.hooks.complain)(&t) }
    }
}

struct Call<'a, 's, 'i, 'b> { s: Scope<'a, 's, 'i>, a: &'b v8::FunctionCallbackArguments<'s> }
impl Args for Call<'_, '_, '_, '_> {
    fn num(&self, i: usize) -> Option<f64> {
        let v = self.a.get(i as i32);
        if v.is_number() { v.number_value(self.s) } else { None }
    }
    fn yes(&self, i: usize) -> bool {
        self.a.get(i as i32).boolean_value(self.s)
    }
    fn none(&self, i: usize) -> bool {
        self.a.get(i as i32).is_null_or_undefined()
    }
    fn text(&mut self, i: usize) -> Result<String, Halt> {
        if i as i32 >= self.a.length() { return Ok(String::new()) }
        let v = self.a.get(i as i32);
        v.to_string(self.s).map(|t| t.to_rust_string_lossy(self.s)).ok_or(Halt::Thrown)
    }
    fn bytes(&mut self, i: usize) -> Option<Vec<u8>> {
        let v = self.a.get(i as i32);
        if let Ok(b) = v8::Local::<v8::ArrayBufferView>::try_from(v) {
            let mut o = vec![0; b.byte_length()];
            b.copy_contents(&mut o);
            return Some(o);
        }
        let b = v8::Local::<v8::ArrayBuffer>::try_from(v).ok()?;
        let (n, Some(p)) = (b.byte_length(), b.data()) else { return Some(vec![]) };
        // Tampon bu işlev bitene kadar yaşar ve başka iş parçacığıyla paylaşılmaz
        Some(unsafe { std::slice::from_raw_parts(p.as_ptr() as *const u8, n) }.to_vec())
    }
    fn run(&mut self, src: &str, at: &str) -> Result<(), Halt> {
        let Some(st) = state(self.s) else { return Err(Halt::Stop) };
        run(self.s, &st, src, at).map_err(|_| Halt::Stop)
    }
    fn load(&mut self, src: &str, at: &str) -> Result<(), Halt> {
        let (o, t) = (origin(self.s, at, false), v8::String::new(self.s, src));
        t.and_then(|t| v8::Script::compile(self.s, t, Some(&o))).and_then(|x| x.run(self.s)).map(drop).ok_or(Halt::Thrown)
    }
    fn pack(&mut self, i: usize) -> Result<Vec<u8>, Halt> {
        let (c, v) = (self.s.get_current_context(), self.a.get(i as i32));
        let w = v8::ValueSerializer::new(self.s, Box::new(Plain));
        w.write_header();
        match w.write_value(c, v) { Some(true) => Ok(w.release()), _ => Err(Halt::Thrown) }
    }
    fn cast(&mut self, a: Vec<V>, only: Option<usize>) -> Result<V, Halt> {
        let Some(st) = state(self.s) else { return Err(Halt::Stop) };
        let here = self.s.get_current_context();
        let l: Vec<_> = st.worlds.borrow().iter().enumerate().filter(|(i, _)| only.is_none_or(|o| o == *i)).map(|(_, w)| (w.ctx.clone(), w.gate.clone())).collect();
        let mut said = vec![];
        for (ctx, gate) in l {
            let ctx = v8::Local::new(self.s, ctx);
            if ctx == here { continue }
            let cs = &mut v8::ContextScope::new(self.s, ctx);
            v8::tc_scope!(let tc, cs);
            let (f, u) = (v8::Local::new(tc, gate), v8::undefined(tc));
            let l: Vec<_> = a.iter().map(|v| put(tc, v.clone())).collect();
            let r = f.call(tc, u.into(), &l);
            if tc.has_terminated() || st.dead.get() { return Err(Halt::Stop) }
            match r {
                Some(v) if only.is_some() => return Ok(take(tc, v)),
                Some(v) => said.push(take(tc, v)),
                None => if let Some(e) = tc.exception() { tc.reset(); let t = told(tc, e); (st.hooks.complain)(&t) },
            }
        }
        Ok(if only.is_some() { V::Undef } else { V::List(said) })
    }
    fn near(&mut self, i: usize) -> String {
        let e = self.a.get(i as i32);
        near(self.s, e).unwrap_or_default()
    }
}
fn native<'s>(s: &mut v8::PinScope<'s, '_>, a: v8::FunctionCallbackArguments<'s>, mut rv: v8::ReturnValue<v8::Value>) {
    let (Some(st), Some(i)) = (state(s), a.data().uint32_value(s)) else { return };
    // Durdurulan betik, yerel işlevden dönüşte bir an daha koşabilir: yeniden durdurulur
    if st.dead.get() { s.terminate_execution(); return }
    let Some((_, f)) = st.natives.get(i as usize) else { return };
    // Rust çökmesi C++ yığınından geçemez: burada durdurulur, sayfanın betikleri kapatılır
    let r = catch_unwind(AssertUnwindSafe(|| f(&mut Call { s, a: &a }))).unwrap_or(Err(Halt::Stop));
    match r {
        Ok(V::Undef) | Err(Halt::Thrown) => {}
        Ok(V::Null) => rv.set_null(),
        Ok(V::Bool(b)) => rv.set_bool(b),
        Ok(v) => { let v = put(s, v); rv.set(v) }
        Err(Halt::Range(m)) => { let m = word(s, &m); let e = v8::Exception::range_error(s, m); s.throw_exception(e); }
        Err(Halt::Stop) => { st.dead.set(true); s.terminate_execution(); }
    }
}

// ---- betikler ve modüller ----

/// Eklenti dünyasındaki betiğin adresi bu işaret ve dünyanın sırasıyla biter; aynı dosya her dünyada ayrı bir modüldür.
/// Adresler bu karakteri olduğu gibi taşıyamaz: sayfa kendi betiğini böyle adlandırıp eklentinin dünyasına sokamaz
pub const WORLD: &str = "\u{1}~";
fn world_of(at: &str) -> usize { at.rsplit_once(WORLD).and_then(|x| x.1.parse().ok()).unwrap_or(0) }

fn origin<'s>(s: Scope<'_, 's, '_>, at: &str, module: bool) -> v8::ScriptOrigin<'s> {
    let n = word(s, at).into();
    v8::ScriptOrigin::new(s, n, 0, 0, true, -1, None, false, false, module, None)
}
/// Betiği okuyup çalıştırır; hatası sayfaya bildirilir
fn run(s: Scope<'_, '_, '_>, st: &State, src: &str, at: &str) -> Result<(), Dead> {
    v8::tc_scope!(let tc, s);
    let o = origin(tc, at, false);
    let t = v8::String::new(tc, src);
    let r = match if src.len() < BIG || world_of(at) > 0 { None } else { (st.hooks.known)(src) } {
        None => t.and_then(|t| v8::Script::compile(tc, t, Some(&o))),
        Some((name, old, keep)) => t.and_then(|t| {
            use v8::script_compiler::{compile_unbound_script, CachedData, CompileOptions, NoCacheReason, Source};
            let (mut src, how) = match &old {
                Some(b) => (Source::new_with_cached_data(t, Some(&o), CachedData::new(b)), CompileOptions::ConsumeCodeCache),
                None => (Source::new(t, Some(&o)), CompileOptions::NoCompileOptions),
            };
            let x = compile_unbound_script(tc, &mut src, how, NoCacheReason::NoReason)?;
            // Başka sürümün derlediği kabul edilmez, yenisi saklanır
            if keep || src.get_cached_data().is_some_and(|c| c.rejected()) { st.young.borrow_mut().push((name, v8::Global::new(tc, x))) }
            Some(x.bind_to_current_context(tc))
        }),
    }.and_then(|x| x.run(tc));
    if tc.has_terminated() || st.dead.get() { return Err(Dead) }
    if r.is_none() { if let Some(e) = tc.exception() { tc.reset(); mishap(tc, st, e) } }
    Ok(())
}
fn index(st: &State, m: v8::Local<v8::Module>) -> Option<usize> {
    st.ids.borrow().get(&m.get_identity_hash().get()).copied()
}
fn resolve<'s>(ctx: v8::Local<'s, v8::Context>, name: v8::Local<'s, v8::String>, _: v8::Local<'s, v8::FixedArray>, by: v8::Local<'s, v8::Module>) -> Option<v8::Local<'s, v8::Module>> {
    v8::callback_scope!(unsafe s, ctx);
    let st = state(s)?;
    let at = index(&st, by).and_then(|i| st.mods.borrow().get(i).map(|m| m.at.clone())).unwrap_or_default();
    let u = (st.hooks.locate)(&name.to_rust_string_lossy(s), &at)?;
    let i = st.by.borrow().get(&u).copied().flatten()?;
    let g = st.mods.borrow().get(i)?.m.clone();
    Some(v8::Local::new(s, g))
}
/// JSON modülünün tek dışa aktardığı: default
fn json<'s>(ctx: v8::Local<'s, v8::Context>, m: v8::Local<'s, v8::Module>) -> Option<v8::Local<'s, v8::Value>> {
    v8::callback_scope!(unsafe s, ctx);
    let st = state(s)?;
    let t = index(&st, m).and_then(|i| st.mods.borrow().get(i).and_then(|m| m.json.clone()))?;
    let t = word(s, &t);
    let v = v8::json::parse(s, t)?;
    let k = word(s, "default");
    m.set_synthetic_module_export(s, k, v)?;
    // V8 burada yerine getirilmiş bir söz bekler
    let r = v8::PromiseResolver::new(s)?;
    r.resolve(s, v);
    Some(r.get_promise(s).into())
}
unsafe extern "C" fn meta(ctx: v8::Local<v8::Context>, m: v8::Local<v8::Module>, o: v8::Local<v8::Object>) {
    v8::callback_scope!(unsafe s, ctx);
    let Some(st) = state(s) else { return };
    let at = index(&st, m).and_then(|i| st.mods.borrow().get(i).map(|m| m.at.clone())).unwrap_or_default();
    let (k, v) = (word(s, "url"), word(s, at.split(WORLD).next().unwrap_or("")));
    o.create_data_property(s, k.into(), v.into());
    let v = word(s, &at);
    let (k, g, u) = (word(s, "$kizilCoz"), ctx.global(s), v8::undefined(s));
    let f = g.get(s, k.into()).and_then(|f| v8::Local::<v8::Function>::try_from(f).ok()).and_then(|f| f.call(s, u.into(), &[v.into()]));
    if let Some(f) = f { let k = word(s, "resolve"); o.create_data_property(s, k.into(), f); }
}
/// import(): dom.js'deki kapı bir söz verir ve modülü sayfadan ister
fn dynamic<'s>(s: &mut v8::PinScope<'s, '_>, _: v8::Local<'s, v8::Data>, by: v8::Local<'s, v8::Value>, name: v8::Local<'s, v8::String>, _: v8::Local<'s, v8::FixedArray>) -> Option<v8::Local<'s, v8::Promise>> {
    let (g, k, u) = (s.get_current_context().global(s), word(s, "$kizilAl"), v8::undefined(s));
    let f = v8::Local::<v8::Function>::try_from(g.get(s, k.into())?).ok()?;
    let by = if by.is_string() { by } else { word(s, "").into() };
    f.call(s, u.into(), &[by, name.into()])?.try_into().ok()
}
unsafe extern "C" fn rejected(m: v8::PromiseRejectMessage) {
    v8::callback_scope!(unsafe s, &m);
    let Some(st) = state(s) else { return };
    let id = m.get_promise().get_identity_hash().get();
    match m.get_event() {
        v8::PromiseRejectEvent::PromiseRejectWithNoHandler => {
            // Eklentinin sözü sayfaya bildirilmez: nedeni üzerinden eklentinin nesnelerine ulaşılabilirdi
            let own = st.worlds.borrow().first().map(|w| w.ctx.clone());
            if let Some(own) = own { let own = v8::Local::new(s, own); if m.get_promise().get_creation_context(s).is_some_and(|c| c != own) {
                let v = m.get_value().unwrap_or_else(|| v8::undefined(s).into());
                (st.hooks.loose)(&told(s, v));
                return;
            } }
            let v = m.get_value().unwrap_or_else(|| v8::undefined(s).into());
            let l = Loose { id, text: told(s, v), p: v8::Global::new(s, m.get_promise()), why: v8::Global::new(s, v) };
            st.loose.borrow_mut().push(l)
        }
        v8::PromiseRejectEvent::PromiseHandlerAddedAfterReject => st.loose.borrow_mut().retain(|x| x.id != id),
        _ => {}
    }
}

/// V8'i program boyunca bir kez hazırlar
fn platform() -> &'static v8::SharedRef<v8::Platform> {
    static P: OnceLock<v8::SharedRef<v8::Platform>> = OnceLock::new();
    P.get_or_init(|| {
        let n = std::thread::available_parallelism().map_or(2, |n| n.get());
        let p = v8::new_default_platform((n.saturating_sub(1)).clamp(1, 4) as u32, false).make_shared();
        // Bu iyileştirme bazı döngülerden "durduruldum mu" sorusunu siliyor: belleği dolduran betik hiç durmuyordu
        v8::V8::set_flags_from_string("--no-turboshaft-loop-unrolling");
        // Diller, sayı, tarih ve sıralama kuralları
        let _ = v8::icu::set_common_data_78(deno_core_icudata::ICU_DATA);
        v8::icu::set_default_locale("tr-TR");
        v8::V8::initialize_platform(p.clone());
        v8::V8::initialize();
        // Boa ile aynı: gerçek saat dilimi parmak izi olmasın diye Türkiye saatidir
        let _ = v8::icu::set_default_time_zone("Europe/Istanbul");
        p
    })
}

/// V8'in geldiği Chrome sürümü: 15.8 → "158"
pub fn chrome() -> String {
    v8::V8::get_version().split('.').take(2).collect()
}

/// Motorun kendi iş parçacıkları ve dosyaları sayfadan önce, süreç daha kapanmamışken hazırlanır
pub fn prepare() {
    platform();
    drop(v8::Isolate::new(Default::default()));
}

/// Büyük betiği sayfanın dışında, bir başka iş parçacığında derler; sayfa bu sırada donmaz. Sonuç `Hooks::known` ile verilir
pub fn forge(src: &str) -> Option<Vec<u8>> {
    // Okunması 16 MB'tan çok yer isteyen betik sayfanın kendi sınırlarıyla derlenir
    if !(FORGE..16 << 20).contains(&src.len()) { return None }
    platform();
    let mut iso = v8::Isolate::new(v8::CreateParams::default().heap_limits(0, 1 << 30));
    v8::scope!(let hs, &mut iso);
    let ctx = v8::Context::new(hs, Default::default());
    let cs = &mut v8::ContextScope::new(hs, ctx);
    v8::tc_scope!(let tc, cs);
    let (o, t) = (origin(tc, "", false), v8::String::new(tc, src)?);
    let mut src = v8::script_compiler::Source::new(t, Some(&o));
    let x = v8::script_compiler::compile_unbound_script(tc, &mut src, v8::script_compiler::CompileOptions::NoCompileOptions, v8::script_compiler::NoCacheReason::NoReason)?;
    Some(x.create_code_cache()?.to_vec())
}
/// Bundan küçük betik için ayrı motor kurmak derlemekten uzun sürer
pub const FORGE: usize = 256 << 10;

pub struct Vm {
    ctx: v8::Global<v8::Context>,
    gate: v8::Global<v8::Function>,
    st: Rc<State>,
    until: Arc<AtomicU64>,
    limit: Duration,
    iso: v8::OwnedIsolate,
    /// Yığın bekçisinin tutamacı; motor bırakıldıktan sonra geri alınır
    full: *mut v8::IsolateHandle,
}
impl Drop for Vm {
    fn drop(&mut self) {
        self.iso.remove_near_heap_limit_callback(full, 0);
        // `Vm::new` içinde Box'tan alındı, geri çağrı da az önce kaldırıldı
        drop(unsafe { Box::from_raw(self.full) });
        self.iso.cancel_terminate_execution();
    }
}

/// Sayfanın bağlamında bir iş yapar: `$tc` yakalayıcı kapsam
macro_rules! inside {
    ($me:ident, |$tc:ident| $b:block) => { inside!($me, $me.ctx, |$tc| $b) };
    ($me:ident, $ctx:expr, |$tc:ident| $b:block) => {{
    v8::scope!(let hs, &mut $me.iso);
    let ctx = v8::Local::new(hs, &$ctx);
    let cs = &mut v8::ContextScope::new(hs, ctx);
    v8::tc_scope!(let $tc, cs);
    $b
}}; }

/// Yeni bir dünya kurar: bağlam ve kapı
fn found(iso: &mut v8::OwnedIsolate, natives: &'static [(&'static str, Native)], prelude: &str, kin: Option<&str>) -> Result<World, String> {
    v8::scope!(let hs, iso);
    let ctx = v8::Context::new(hs, Default::default());
    let cs = &mut v8::ContextScope::new(hs, ctx);
    v8::tc_scope!(let tc, cs);
    let g = ctx.global(tc);
    // Paylaşılan bellek hiç sunulmaz
    let k = word(tc, "SharedArrayBuffer");
    g.delete(tc, k.into());
    let o = v8::Object::new(tc);
    for (i, (name, _)) in natives.iter().enumerate() {
        let d = v8::Integer::new(tc, i as i32);
        let Some(f) = v8::Function::builder(native).data(d.into()).build(tc) else { return Err("işlev".into()) };
        let k = word(tc, name);
        o.set(tc, k.into(), f.into());
    }
    let (src, at) = (word(tc, prelude), origin(tc, "kizil:dom", false));
    let f = v8::Script::compile(tc, src, Some(&at)).and_then(|x| x.run(tc)).and_then(|f| v8::Local::<v8::Function>::try_from(f).ok());
    let (u, t) = (v8::undefined(tc), v8::Boolean::new(tc, true));
    let kin: v8::Local<v8::Value> = match kin { Some(k) => word(tc, k).into(), None => u.into() };
    match f.and_then(|f| f.call(tc, u.into(), &[o.into(), g.into(), t.into(), kin])).and_then(|f| v8::Local::<v8::Function>::try_from(f).ok()) {
        Some(f) => Ok(World { ctx: v8::Global::new(tc, ctx), gate: v8::Global::new(tc, f) }),
        None => Err(tc.exception().map_or("giriş".into(), |e| told(tc, e))),
    }
}

impl Vm {
    /// `prelude`: (yerel işlevler, pencere, true, `kin`: eklentiyse kim olduğu) alıp kapı işlevini döndüren ifade
    pub fn new(natives: &'static [(&'static str, Native)], prelude: &str, kin: Option<&str>, hooks: Hooks, heap: usize, limit: Duration) -> Result<Self, String> {
        platform();
        let mut iso = v8::Isolate::new(v8::CreateParams::default().heap_limits(0, heap));
        iso.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        iso.set_host_import_module_dynamically_callback(dynamic);
        iso.set_host_initialize_import_meta_object_callback(meta);
        iso.set_promise_reject_callback(rejected);
        iso.set_capture_stack_trace_for_uncaught_exceptions(true, 12);
        let st = Rc::new(State { worlds: Default::default(), natives, hooks, mods: Default::default(), by: Default::default(), ids: Default::default(), loose: Default::default(), young: Default::default(), dead: Cell::new(false) });
        iso.set_slot(st.clone());
        let w = found(&mut iso, natives, prelude, kin)?;
        let (ctx, gate) = (w.ctx.clone(), w.gate.clone());
        st.worlds.borrow_mut().push(w);
        iso.set_slot(ctx.clone());
        let until = Arc::new(AtomicU64::new(0));
        watch(until.clone(), limit.as_millis() as u64, iso.thread_safe_handle());
        let h = Box::into_raw(Box::new(iso.thread_safe_handle()));
        iso.add_near_heap_limit_callback(full, h as *mut c_void);
        Ok(Self { ctx, gate, st, until, limit, iso, full: h })
    }

    /// Arka plan işçisi: süresi sınırsızdır, sahibi `stop` ile durdurur
    pub fn leash(&mut self, stop: Arc<AtomicBool>) {
        self.limit = Duration::from_secs(1 << 30);
        if let Ok(mut w) = WATCH.lock() { if let Some(x) = w.0.iter_mut().find(|x| Arc::ptr_eq(&x.until, &self.until)) { x.stop = Some(stop) } }
    }

    fn arm(&self) {
        TICK.with_borrow_mut(|t| if t.as_ref().is_none_or(|t| !Arc::ptr_eq(t, &self.until)) { *t = Some(self.until.clone()) });
        self.until.store(clock() + self.limit.as_millis() as u64, Relaxed);
    }
    /// İş bitti: sözler çalışır, arka plan işleri alınır
    fn end(&mut self) -> Result<(), Dead> {
        if !self.st.dead.get() && !self.iso.is_execution_terminating() {
            inside!(self, |tc| { tc.perform_microtask_checkpoint(); });
        }
        self.until.store(0, Relaxed);
        if self.st.dead.get() || self.iso.is_execution_terminating() { self.st.dead.set(true); return Err(Dead) }
        while v8::Platform::pump_message_loop(platform(), &self.iso, false) {}
        let l = std::mem::take(&mut *self.st.loose.borrow_mut());
        if l.is_empty() { return Ok(()) }
        // Karşılanmayan sözler sayfaya da bildirilir (unhandledrejection)
        self.arm();
        inside!(self, |tc| {
            let (g, k, u) = (tc.get_current_context().global(tc), word(tc, "$kizilSoz"), v8::undefined(tc));
            let f = g.get(tc, k.into()).and_then(|f| v8::Local::<v8::Function>::try_from(f).ok());
            for x in l {
                (self.st.hooks.loose)(&x.text);
                let (p, w) = (v8::Local::new(tc, x.p), v8::Local::new(tc, x.why));
                if let Some(f) = f { f.call(tc, u.into(), &[p.into(), w]); }
            }
        });
        self.until.store(0, Relaxed);
        if self.st.dead.get() || self.iso.is_execution_terminating() { self.st.dead.set(true); return Err(Dead) }
        Ok(())
    }

    /// Sayfanın kapısını çağırır; hata olursa bildirilir ve None döner
    pub fn gate(&mut self, a: Vec<V>) -> Result<Option<V>, Dead> { self.gate_in(0, a) }
    /// Eklentiye ayrı bir dünya kurar; sırası döner. Belge ve olaylar ortaktır, nesneler görünmez
    pub fn world(&mut self, prelude: &str, kin: &str) -> Result<usize, String> {
        self.arm();
        let w = found(&mut self.iso, self.st.natives, prelude, Some(kin));
        self.until.store(0, Relaxed);
        let mut l = self.st.worlds.borrow_mut();
        l.push(w?);
        Ok(l.len() - 1)
    }
    /// Verilen dünyanın kapısını çağırır
    pub fn gate_in(&mut self, w: usize, a: Vec<V>) -> Result<Option<V>, Dead> {
        self.arm();
        let (ctx, gate) = if w == 0 { (self.ctx.clone(), self.gate.clone()) } else { match self.st.worlds.borrow().get(w) { Some(w) => (w.ctx.clone(), w.gate.clone()), None => return Ok(None) } };
        let r = inside!(self, ctx, |tc| {
            let (f, u) = (v8::Local::new(tc, &gate), v8::undefined(tc));
            let a: Vec<_> = a.into_iter().map(|v| put(tc, v)).collect();
            match f.call(tc, u.into(), &a) {
                Some(v) => Some(take(tc, v)),
                None => { if let Some(e) = tc.exception().filter(|_| !tc.has_terminated()) { let t = told(tc, e); (self.st.hooks.complain)(&t) } None }
            }
        });
        self.end().map(|()| r)
    }
    pub fn eval(&mut self, src: &str, at: &str) -> Result<(), Dead> {
        self.arm();
        // Eklentinin betiği, adresindeki işaretin gösterdiği dünyada çalışır
        let ctx = match world_of(at) { 0 => self.ctx.clone(), w => match self.st.worlds.borrow().get(w) { Some(w) => w.ctx.clone(), None => return Ok(()) } };
        let r = inside!(self, ctx, |tc| { run(tc, &self.st, src, at) });
        self.end()?;
        r
    }

    /// Modülü okur ve listeye koyar; `key` boşsa satır içi modüldür
    pub fn admit(&mut self, key: &str, at: &str, src: &str, json_: bool) -> Option<usize> {
        let w = if key.is_empty() { world_of(at) } else { world_of(key) };
        // Modül, adresi yönlendirilmiş olsa da isteyen dünyanındır
        let at = &if w > 0 && world_of(at) != w { format!("{at}{WORLD}{w}") } else { at.to_string() }[..];
        let ctx = self.st.worlds.borrow().get(w).map(|w| w.ctx.clone())?;
        let r = inside!(self, ctx, |tc| {
            let m = if json_ {
                let (n, k) = (word(tc, at), word(tc, "default"));
                Some(v8::Module::create_synthetic_module(tc, n, &[k], json))
            } else {
                let o = origin(tc, at, true);
                v8::String::new(tc, src).and_then(|t| v8::script_compiler::compile_module(tc, &mut v8::script_compiler::Source::new(t, Some(&o))))
            };
            match m {
                Some(m) => {
                    let mut asks = vec![];
                    if !json_ {
                        let l = m.get_module_requests();
                        for i in 0..l.length() { if let Some(q) = l.get(tc, i).and_then(|q| v8::Local::<v8::ModuleRequest>::try_from(q).ok()) { asks.push(q.get_specifier().to_rust_string_lossy(tc)) } }
                    }
                    Some((m.get_identity_hash().get(), Mod { w, at: at.into(), m: v8::Global::new(tc, m), asks, json: json_.then(|| src.into()) }))
                }
                None => { if let Some(e) = tc.exception() { let t = told(tc, e); (self.st.hooks.complain)(&format!("{at}: {t}")) } None }
            }
        });
        let i = r.map(|(id, m)| { let mut l = self.st.mods.borrow_mut(); l.push(m); self.st.ids.borrow_mut().insert(id, l.len() - 1); l.len() - 1 });
        if !key.is_empty() { self.st.by.borrow_mut().insert(key.into(), i); }
        i
    }
    /// Dosya alınamadı
    pub fn lost(&mut self, key: &str) {
        self.st.by.borrow_mut().insert(key.into(), None);
    }
    /// None: daha istenmedi; Some(None): alınamadı
    pub fn known(&self, key: &str) -> Option<Option<usize>> {
        self.st.by.borrow().get(key).copied()
    }
    pub fn graph(&self, m: usize) -> Graph {
        let (l, by) = (self.st.mods.borrow(), self.st.by.borrow());
        let (mut seen, mut todo, mut lost) = (HashSet::from([m]), vec![m], vec![]);
        while let Some(k) = todo.pop() {
            let Some(x) = l.get(k) else { continue };
            for n in &x.asks {
                let Some(u) = (self.st.hooks.locate)(n, &x.at) else { return Graph::Bad(format!("modül adresi çözülemedi: {n}")) };
                match by.get(&u) {
                    Some(Some(i)) => if seen.insert(*i) { todo.push(*i) },
                    Some(None) => return Graph::Bad(format!("modül alınamadı: {n}")),
                    None => if !lost.contains(&u) { lost.push(u) },
                }
            }
        }
        if lost.is_empty() { Graph::Ready } else { Graph::Missing(lost) }
    }
    /// Çizgesi hazır modülü bağlar ve çalıştırır. `call`: sonucu bekleyen import() çağrısı
    pub fn launch(&mut self, m: usize, call: Option<u32>) -> Result<(), Dead> {
        let Some((g, w)) = self.st.mods.borrow().get(m).map(|m| (m.m.clone(), m.w)) else { return Ok(()) };
        let Some((ctx, gate)) = self.st.worlds.borrow().get(w).map(|w| (w.ctx.clone(), w.gate.clone())) else { return Ok(()) };
        self.arm();
        inside!(self, ctx, |tc| {
            let m = v8::Local::new(tc, g);
            let ok = m.get_status() != v8::ModuleStatus::Uninstantiated || m.instantiate_module(tc, resolve).is_some();
            let p = if ok { m.evaluate(tc) } else { None };
            if !tc.has_terminated() {
                let bad = tc.exception();
                let (f, u) = (v8::Local::new(tc, &gate), v8::undefined(tc));
                match (call, p) {
                    (Some(i), p) => {
                        let (w, i) = (word(tc, "brought"), v8::Number::new(tc, i as f64));
                        let a = match p { Some(p) => [w.into(), i.into(), p, m.get_module_namespace()], None => [w.into(), i.into(), u.into(), bad.unwrap_or(u.into())] };
                        f.call(tc, u.into(), &a);
                    }
                    (None, Some(p)) => { let w = word(tc, "await"); f.call(tc, u.into(), &[w.into(), p]); }
                    (None, None) => if let Some(e) = bad { let t = told(tc, e); (self.st.hooks.complain)(&t) },
                }
            }
        });
        self.end()
    }
    /// Sayfa duruldu ya da arka plana geçti: çöp toplanır, boşalan yer bilgisayara geri verilir
    pub fn slim(&mut self) {
        self.learn();
        self.iso.low_memory_notification();
    }
    /// Büyük betiklerin derlenmiş hâlini saklar; sayfa açılırken çalışan işlevler de içindedir
    pub fn learn(&mut self) {
        let l = std::mem::take(&mut *self.st.young.borrow_mut());
        if l.is_empty() { return }
        let ctx = self.ctx.clone();
        inside!(self, ctx, |tc| { for (name, x) in l { if let Some(c) = v8::Local::new(tc, &x).create_code_cache() { (self.st.hooks.learn)(name, c.to_vec()) } } })
    }
    /// Betiklerin tuttuğu bellek, bayt
    pub fn heap(&mut self) -> usize {
        self.iso.get_heap_statistics().total_physical_size()
    }
}

#[cfg(test)]
mod worlds {
    use super::*;
    /// Eklentinin dünyası sayfanınkini görmez, ama kapıdan ileti geçer; betik ve modül doğru dünyada çalışır
    #[test]
    fn apart() {
        thread_local! { static OUT: RefCell<Vec<String>> = const { RefCell::new(vec![]) }; }
        let hooks = Hooks { locate: |n, by| Some(format!("{n}{}", by.find(WORLD).map_or("", |i| &by[i..]))), complain: |e| OUT.with(|o| o.borrow_mut().push(e.into())), loose: |_| {}, known: |_| None, learn: |_, _| {} };
        const NAT: &[(&str, Native)] = &[
            ("log", |a| { let t = a.text(0)?; OUT.with(|o| o.borrow_mut().push(t)); Ok(V::Undef) }),
            ("cast", |a| { let p = a.pack(0)?; a.cast(vec![V::Str("say".into()), V::Packed(p)], None) }),
        ];
        let pre = "(N, G, F, K) => { G.me = K ?? 'sayfa'; G.log = (x) => N.log(String(x)); G.cast = (x) => N.cast(x); return (op, a) => op === 'say' ? (G.got = a, N.log(G.me + ' duydu ' + a.n + ' ' + (a instanceof Object)), 2) : 0; }";
        let mut vm = Vm::new(NAT, pre, None, hooks, 200 << 20, Duration::from_secs(10)).unwrap();
        let w = vm.world(pre, "ek").unwrap();
        assert_eq!(w, 1);
        let at = format!("e://x{WORLD}1");
        assert!(vm.eval("var gizli = 1; log(me)", &at).is_ok());
        assert!(vm.eval("log(typeof gizli); log(cast({ n: 7 }))", "https://a/").is_ok());
        let m = vm.admit(&at, "e://x", "log('modül ' + me + ' ' + import.meta.url)", false).unwrap();
        assert!(vm.launch(m, None).is_ok());
        OUT.with(|o| assert_eq!(*o.borrow(), ["ek", "undefined", "ek duydu 7 true", "2", "modül ek e://x"]));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Belleği dolduran betik süre dolmadan durur, süreç ayakta kalır
    #[test]
    fn full_heap_stops() {
        for src in ["let a=[];for(;;)a.push(new Array(1000).fill('x'))", "let a=[];for(;;)a.push({b:a.length})", "let s=['x'];for(;;)s.push(s[s.length-1]+s.length+'y'.repeat(1000))", "let m=new Map;for(let i=0;;i++)m.set(i,[i])"] {
            let hooks = Hooks { locate: |_, _| None, complain: |e| eprintln!("{e}"), loose: |_| (), known: |_| None, learn: |_, _| () };
            let mut vm = Vm::new(&[], "(N, G, F) => () => 0", None, hooks, 200 << 20, Duration::from_secs(10)).unwrap();
            let t = Instant::now();
            assert!(vm.eval(src, "sınama").is_err());
            let (t, heap) = (t.elapsed(), vm.iso.get_heap_statistics().total_heap_size() >> 20);
            eprintln!("{src}: {t:?} {heap} MB");
            assert!(t < Duration::from_secs(8) && heap < 400, "{src}: {t:?} {heap} MB");
        }
    }
    /// Büyük betik ikinci sayfada derlenmiş hâliyle açılır ve aynı işi yapar; bozuk ya da başka betiğin kaydı onu durdurmaz
    #[test]
    fn code_is_kept() {
        thread_local! { static KEPT: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) }; static OUT: Cell<(u32, u32)> = const { Cell::new((0, 0)) }; }
        let hooks = || Hooks { locate: |_, _| None, complain: |e| panic!("{e}"), loose: |_| (), known: |_| { let k = KEPT.with_borrow(Clone::clone); Some(("a".into(), k.clone(), k.is_none())) }, learn: |_, b| { KEPT.set(Some(b)); OUT.set((OUT.get().0, OUT.get().1 + 1)) } };
        const NAT: &[(&str, Native)] = &[("log", |_| { OUT.set((OUT.get().0 + 1, OUT.get().1)); Ok(V::Undef) })];
        let src = format!("function f() {{ log() }} f(); /*{}*/", "x".repeat(BIG));
        let go = |src: &str| {
            let mut vm = Vm::new(NAT, "(N, G, F) => { G.log = N.log; return () => 0 }", None, hooks(), 200 << 20, Duration::from_secs(10)).unwrap();
            assert!(vm.eval(src, "https://a/").is_ok());
            vm.slim();
            OUT.get()
        };
        assert_eq!(go(&src), (1, 1));
        assert_eq!(go(&src), (2, 1), "derlenmiş hâli kullanıldı");
        assert_eq!(go(&format!("{src} ")), (3, 2), "başka betiğin kaydı kabul edilmez");
        KEPT.set(Some(vec![7; 50]));
        assert_eq!(go(&src), (4, 3));
        assert_eq!(go("f = 1"), (4, 3), "küçük betik saklanmaz");
        // Başka iş parçacığında derlenen de aynı işi yapar
        let big = format!("function f() {{ log() }} f(); /*{}*/", "ş".repeat(FORGE));
        KEPT.set(std::thread::scope(|s| s.spawn(|| forge(&big)).join().unwrap()));
        assert!(KEPT.with_borrow(Option::is_some) && forge(&src).is_none() && forge(&format!("}}{}", " ".repeat(FORGE))).is_none());
        assert_eq!(go(&big), (5, 3));
    }
}
