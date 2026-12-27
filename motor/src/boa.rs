// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Boa: Rust ile yazılmış açık kaynak JavaScript yorumlayıcısı. Güvenilen siteler dışında bütün sayfaların betiklerini
//! bu çalıştırır: makine kodu üretmediği için yavaştır, ama kötü niyetli bir sayfanın işine yarayacak açığı da azdır.
use super::*;
use boa_engine::{
    builtins::promise::PromiseState,
    context::HostHooks,
    error::{EngineError, RuntimeLimitError},
    job::{Job as Micro, JobExecutor},
    js_string,
    module::{Module, ModuleLoader, ModuleRequest, Referrer},
    native_function::NativeFunction,
    object::{
        builtins::{AlignedVec, JsArray, JsArrayBuffer, JsPromise},
        FunctionObjectBuilder,
    },
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, Script, Source,
};
use std::future::Future;

/// Bir sayfanın ömrü boyunca çalıştırabileceği komut sayısı
const FUEL: usize = 4_000_000_000;

/// İç içe en çok çağrı. Paketlenmiş büyük sitelerde modüller birbirini yüzlerce kat içeriden ister. İşçinin yığını
/// (`STACK`) bunun birkaç katını kaldırır: yerleşik bir işlevden geçen her kat birkaç KB tutar ve iki sayılır
const DEEPEST: usize = 10_000;

/// Betikleri bütünüyle kapatan hata mı? Fazla derin çağrı ve Boa'nın kendi hatası yalnızca o betiği bitirir, sayfanın
/// öbür betikleri sürer. Süre, döngü ve komut sınırı ise hepsini durdurur
fn fatal(e: &JsError) -> bool {
    matches!(e.as_engine(), Some(EngineError::NoInstructionsRemain | EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration)))
}
/// Sayfa kodunun yakalayamayacağı durdurma hatası
fn stop() -> JsError {
    JsError::from(EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration))
}
fn page<R>(f: impl FnOnce(&mut Page) -> R) -> JsResult<R> {
    super::page(f).map_err(|_| stop())
}
fn s(v: &str) -> JsValue {
    JsString::from(v).into()
}

// ---- değerler ----

fn put(v: V, c: &mut Context) -> JsResult<JsValue> {
    Ok(match v {
        V::Undef => JsValue::undefined(),
        V::Null => JsValue::null(),
        V::Bool(b) => b.into(),
        // Eksi sıfır ölçü sayfaya artı sıfır olarak gider
        V::Num(n) => (n + 0.0).into(),
        V::Str(t) => s(&t),
        V::List(l) => { let l = l.into_iter().map(|v| put(v, c)).collect::<JsResult<Vec<_>>>()?; JsArray::from_iter(l, c).into() }
        V::Packed(_) => JsValue::undefined(),
        V::Bytes(b) => JsArrayBuffer::from_byte_block(AlignedVec::from_iter(64, b), c)?.into(),
    })
}
fn take(v: &JsValue) -> V {
    if let Some(b) = v.as_boolean() { V::Bool(b) } else if v.is_null() { V::Null } else if let Some(n) = v.as_number() { V::Num(n) } else if let Some(t) = v.as_string() { V::Str(t.to_std_string_lossy()) } else { V::Undef }
}
struct Call<'a> { a: &'a [JsValue], c: &'a mut Context, e: Option<JsError> }
impl Args for Call<'_> {
    fn num(&self, i: usize) -> Option<f64> {
        self.a.get(i).and_then(|v| v.as_number())
    }
    fn yes(&self, i: usize) -> bool {
        self.a.get(i).is_some_and(|v| v.to_boolean())
    }
    fn none(&self, i: usize) -> bool {
        self.a.get(i).is_none_or(|v| v.is_null_or_undefined())
    }
    fn text(&mut self, i: usize) -> Result<String, Halt> {
        let Some(v) = self.a.get(i) else { return Ok(String::new()) };
        if let Some(t) = v.as_string() { return Ok(t.to_std_string_lossy()) }
        v.to_string(self.c).map(|t| t.to_std_string_lossy()).map_err(|e| { self.e = Some(e); Halt::Thrown })
    }
    fn bytes(&mut self, i: usize) -> Option<Vec<u8>> {
        let o = self.a.get(i)?.as_object()?;
        if let Ok(b) = JsArrayBuffer::from_object(o.clone()) { return Some(b.to_vec().unwrap_or_default()) }
        // Görünüm: yalnızca gösterdiği bölüm
        let mut get = |k: JsString| o.get(k, self.c).ok();
        let (b, at, n) = (get(js_string!("buffer"))?, get(js_string!("byteOffset"))?.as_number()? as usize, get(js_string!("byteLength"))?.as_number()? as usize);
        let b = JsArrayBuffer::from_object(b.as_object()?.clone()).ok()?.to_vec()?;
        b.get(at..at + n).map(<[u8]>::to_vec)
    }
    fn run(&mut self, src: &str, at: &str) -> Result<(), Halt> {
        if deep(src) { return Ok(()) }
        let own = super::page(|p| p.base_no(at))?;
        let new = bridge(src, own);
        let mut r = Script::parse(source(&new), None, self.c);
        if r.is_err() && matches!(new, std::borrow::Cow::Owned(_)) { r = Script::parse(source(src), None, self.c) }
        if let Err(e) = r.and_then(|x| x.evaluate(self.c)) {
            if fatal(&e) { return Err(Halt::Stop) }
            super::page(|p| p.complain(&e.to_string()))?;
        }
        Ok(())
    }
}

// ---- betikler ve modüller ----

/// Aşırı iç içe kaynak, çözümleyicinin yığınını taşırabilir; böyle betik hiç okunmaz.
fn deep(src: &str) -> bool {
    let (mut d, mut most, mut run, mut longest) = (0i32, 0i32, 0u32, 0u32);
    let mut last = 0u8;
    for b in src.bytes() {
        match b {
            b'(' | b'[' | b'{' => { d += 1; most = most.max(d) }
            b')' | b']' | b'}' => d = (d - 1).max(0),
            b';' => run = 0,
            b'!' | b'~' | b'?' | b'=' | b'+' | b'-' | b'*' => { run += 1; longest = longest.max(run) }
            b'e' if last == b's' => run += 1,
            _ => {}
        }
        last = b;
    }
    most > 2500 || longest > 60_000
}

#[derive(Default)]
struct Queue(RefCell<VecDeque<Micro>>);
impl JobExecutor for Queue {
    fn enqueue_job(self: Rc<Self>, job: Micro, _: &mut Context) {
        self.0.borrow_mut().push_back(job);
    }
    fn run_jobs(self: Rc<Self>, c: &mut Context) -> JsResult<()> {
        for k in 0u32.. {
            let Some(j) = self.0.borrow_mut().pop_front() else { return Ok(()) };
            if k % 64 == 63 { check().map_err(|_| stop())? }
            let r = match j {
                Micro::PromiseJob(p) => p.call(c).map(drop),
                Micro::GenericJob(g) => g.call(c).map(drop),
                // Modül istekleri: yükleyicimiz hiç beklemediği için tek adımda biter
                Micro::AsyncJob(a) => {
                    let cell = RefCell::new(&mut *c);
                    let mut f = std::pin::pin!(a.call(&cell));
                    match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) { std::task::Poll::Ready(r) => r.map(drop), std::task::Poll::Pending => Ok(()) }
                }
                _ => Ok(()),
            };
            if let Err(e) = r {
                if fatal(&e) { return Err(e) }
            }
        }
        Ok(())
    }
}

/// Modüller. Dosyalar ağdan sayfanın kendi sırasıyla gelir; yükleyici yalnızca gelmiş olanları verir,
/// eksikleri not eder. Eksikler gelince çizge yeniden denenir.
#[derive(Default)]
struct Mods {
    /// adres → modül; None: alınamadı ya da okunamadı
    map: RefCell<HashMap<String, Option<Module>>>,
    missing: RefCell<Vec<String>>,
}
fn place(p: Option<&std::path::Path>) -> String {
    p.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}
impl ModuleLoader for Mods {
    fn load_imported_module(self: Rc<Self>, by: Referrer, q: ModuleRequest, _: &RefCell<&mut Context>) -> impl Future<Output = JsResult<Module>> {
        let name = q.specifier().to_std_string_lossy();
        let r = page(|p| p.locate(&name, &place(by.path()))).and_then(|u| {
            let bad = |t: &str| boa_engine::JsNativeError::typ().with_message(format!("modül {t}: {name}"));
            let u = u.ok_or_else(|| bad("adresi çözülemedi"))?;
            match self.map.borrow().get(&u) {
                Some(Some(m)) => Ok(m.clone()),
                Some(None) => Err(bad("alınamadı").into()),
                None => { self.missing.borrow_mut().push(u); Err(bad("bekleniyor").into()) }
            }
        });
        async { r }
    }
    fn init_import_meta(self: Rc<Self>, meta: &JsObject, m: &Module, c: &mut Context) {
        let at = place(m.path());
        let _ = meta.create_data_property(js_string!("url"), s(&at), c);
        let f = c.global_object().get(js_string!("$kizilCoz"), c).ok().and_then(|f| f.as_callable()).and_then(|f| f.call(&JsValue::undefined(), &[s(&at)], c).ok());
        if let Some(f) = f { let _ = meta.create_data_property(js_string!("resolve"), f, c); }
    }
}
/// Boa, düzenli ifade sınıfında yan yana duran `\udbff\udc00-\udfff` yazımını tek harf sanıp "aralık ters" der
/// (lodash gibi çok yaygın kitaplıklarda geçer). İki parçanın yeri değişince anlam aynı kalır.
fn halves(src: &str) -> Option<String> {
    let b = src.as_bytes();
    let unit = |i: usize, set: &[u8]| b.get(i..i + 6).is_some_and(|u| u[0] == b'\\' && u[1] == b'u' && u[2].to_ascii_lowercase() == b'd' && set.contains(&u[3].to_ascii_lowercase()) && u[4..].iter().all(u8::is_ascii_hexdigit));
    let (hi, lo) = (|i| unit(i, b"89ab"), |i| unit(i, b"cdef"));
    let (mut o, mut from) = (String::new(), 0);
    for (i, _) in src.match_indices("\\u") {
        if i < from || !hi(i) || !lo(i + 6) || b.get(i + 12) != Some(&b'-') || !lo(i + 13) { continue }
        let at = if i >= from + 7 && b[i - 1] == b'-' && hi(i - 7) { i - 7 } else { i };
        o.push_str(&src[from..at]);
        o.push_str(&src[i + 6..i + 19]);
        o.push_str(&src[at..i + 6]);
        from = i + 19;
    }
    (from > 0).then(|| o + &src[from..])
}
/// import() çağrılarını kendi yükleyicimize bağlar. Eklenen metinde tırnak yoktur; bir dizgenin ya da açıklamanın
/// içine denk gelse de kodu bozmaz.
fn bridge(src: &str, base: usize) -> std::borrow::Cow<'_, str> {
    if let Some(s) = halves(src) { return bridge(&s, base).into_owned().into() }
    let b = src.as_bytes();
    let (mut o, mut from) = (String::new(), 0);
    for (i, _) in src.match_indices("import") {
        let k = i + 6 + b[i + 6..].iter().take_while(|c| c.is_ascii_whitespace()).count();
        let before = if i == 0 { b' ' } else { b[i - 1] };
        // "...import(x)" yayma işlecidir, "a.import(x)" ise bir yöntem
        let dot = before == b'.' && !src[..i].ends_with("...");
        if b.get(k) != Some(&b'(') || dot || before.is_ascii_alphanumeric() || matches!(before, b'_' | b'$' | b'#') || before >= 128 { continue }
        o.push_str(&src[from..i]);
        o.push_str(&format!("$kizilAl({base},"));
        from = k + 1;
    }
    if from == 0 { return src.into() }
    o.push_str(&src[from..]);
    o.into()
}
/// Geliştirici günlüğü: okunamayan betiğin takılınan yeri
fn spot(src: &str, e: &JsError) {
    if !crate::noisy() { return }
    let e = e.to_string();
    let n = |k: &str| e.rsplit_once(k).and_then(|x| x.1.split(|c: char| !c.is_ascii_digit()).next()?.parse::<usize>().ok()).unwrap_or(1).max(1) - 1;
    let c: Vec<char> = src.lines().nth(n("line ")).unwrap_or("").chars().collect();
    let at = n("col ").min(c.len());
    eprintln!("okunamadı: {}⟪burada⟫{}", c[at.saturating_sub(300)..at].iter().collect::<String>(), c[at..(at + 120).min(c.len())].iter().collect::<String>());
}
fn source(src: &str) -> Source<'static, boa_engine::parser::source::UTF8Input<&[u8]>> {
    Source::from_bytes(src)
}

struct Hooks;
impl HostHooks for Hooks {
    fn ensure_can_compile_strings(&self, _: boa_engine::realm::Realm, params: &[JsString], body: &JsString, _: bool, _: &mut Context) -> JsResult<()> {
        if deep(&body.to_std_string_lossy()) || params.iter().any(|p| deep(&p.to_std_string_lossy())) { Err(stop()) } else { Ok(()) }
    }
    fn max_buffer_size(&self, _: &mut Context) -> u64 {
        128 << 20
    }
    fn local_timezone_offset_seconds(&self, _: i64) -> i32 {
        // Türkiye saati; gerçek saat dilimi parmak izi olmasın diye sabittir
        3 * 3600
    }
}

pub struct Boa {
    c: Context,
    gate: JsObject,
    mods: Rc<Mods>,
    list: Vec<Module>,
}

impl Boa {
    pub fn new(pre: &str) -> Result<Self, String> {
        let mods = Rc::new(Mods::default());
        let mut c = Context::builder().module_loader(mods.clone()).job_executor(Rc::new(Queue::default())).host_hooks(Rc::new(Hooks)).instructions_remaining(FUEL).build().map_err(|e| e.to_string())?;
        let l = c.runtime_limits_mut();
        l.set_loop_iteration_limit(40_000_000);
        l.set_recursion_limit(DEEPEST);
        l.set_stack_size_limit(1_000_000);
        let o = JsObject::with_object_proto(c.intrinsics());
        let busy = crate::noisy();
        for (name, f) in NATIVE {
            let f = NativeFunction::from_copy_closure(move |_, a, c| {
                let mut k = Call { a, c, e: None };
                let t = busy.then(std::time::Instant::now);
                let r = f(&mut k);
                if let Some(t) = t { super::SPENT.with(|m| { let mut m = m.borrow_mut(); let e = m.entry(name).or_insert((0, 0.0)); *e = (e.0 + 1, e.1 + t.elapsed().as_secs_f32()) }) }
                match r {
                    Ok(v) => put(v, k.c),
                    Err(Halt::Range(m)) => Err(JsNativeError::range().with_message(m).into()),
                    Err(Halt::Thrown) => Err(k.e.unwrap_or_else(stop)),
                    Err(Halt::Stop) => Err(stop()),
                }
            });
            let f = FunctionObjectBuilder::new(c.realm(), f).name(js_string!(*name)).build();
            o.create_data_property_or_throw(js_string!(*name), f, &mut c).map_err(|e| e.to_string())?;
        }
        let f = c.eval(Source::from_bytes(pre)).map_err(|e| e.to_string())?;
        let g = c.global_object().into();
        let gate = f.as_callable().ok_or("giriş")?.call(&JsValue::undefined(), &[o.into(), g, false.into()], &mut c).map_err(|e| e.to_string())?;
        Ok(Self { gate: gate.as_object().ok_or("kapı")?.clone(), c, mods, list: vec![] })
    }
    fn end<T>(&mut self, r: JsResult<T>) -> Done<Option<T>> {
        let r = match r {
            Ok(v) => Some(v),
            Err(e) if fatal(&e) => return Err(Dead),
            Err(e) => { let _ = page(|p| p.complain(&e.to_string())); None }
        };
        self.c.run_jobs().map_err(|_| Dead)?;
        Ok(r)
    }
    fn call(&mut self, a: &[JsValue]) -> Done<Option<JsValue>> {
        let r = self.gate.call(&JsValue::undefined(), a, &mut self.c);
        self.end(r)
    }
    fn start(&mut self, m: &Module) -> JsResult<JsPromise> {
        m.link(&mut self.c)?;
        m.evaluate(&mut self.c)
    }
}
impl Dil for Boa {
    fn gate(&mut self, a: Vec<V>) -> Done<Option<V>> {
        let a = a.into_iter().map(|v| put(v, &mut self.c)).collect::<JsResult<Vec<_>>>().map_err(|_| Dead)?;
        Ok(self.call(&a)?.as_ref().map(take))
    }
    fn eval(&mut self, src: &str, at: &str) -> Done<()> {
        if deep(src) {
            let _ = page(|p| p.complain("betik aşırı iç içe"));
            return Ok(());
        }
        let own = page(|p| p.base_no(at)).map_err(|_| Dead)?;
        let t = std::time::Instant::now();
        let new = bridge(src, own);
        let mut r = Script::parse(source(&new), None, &mut self.c);
        let read = t.elapsed().as_secs_f32();
        if r.is_err() && matches!(new, std::borrow::Cow::Owned(_)) { r = Script::parse(source(src), None, &mut self.c) }
        let r = match r {
            Err(e) => { spot(src, &e); Err(e) }
            Ok(x) => {
                // Belirli aralıklarla durup süreyi ve belleği denetler
                let mut f = std::pin::pin!(x.evaluate_async_with_budget(&mut self.c, 400_000));
                let mut w = std::task::Context::from_waker(std::task::Waker::noop());
                loop {
                    match f.as_mut().poll(&mut w) {
                        std::task::Poll::Ready(r) => break r.map(drop),
                        std::task::Poll::Pending => if check().is_err() { return Err(Dead) },
                    }
                }
            }
        };
        if crate::noisy() && t.elapsed().as_millis() > 500 { eprintln!("ağır betik: {} KB, okuma {read:.1} sn, çalışma {:.1} sn", src.len() >> 10, t.elapsed().as_secs_f32() - read) }
        self.end(r).map(drop)
    }
    fn admit(&mut self, key: &str, at: &str, src: &str, json: bool) -> Option<usize> {
        let r = if deep(src) { None } else if json { Some(Module::parse_json(JsString::from(src), &mut self.c)) } else {
            let own = page(|p| p.base_no(at)).ok()?;
            // Boa, dosyanın sonundaki noktalı virgülsüz "export {…}" bildirimini okuyamıyor
            let src = &format!("{src}\n;");
            let new = bridge(src, own);
            let path = std::path::Path::new(at);
            let mut r = Module::parse(source(&new).with_path(path), None, &mut self.c);
            if r.is_err() && matches!(new, std::borrow::Cow::Owned(_)) { r = Module::parse(source(src).with_path(path), None, &mut self.c) }
            Some(r)
        };
        let m = match r {
            Some(Ok(m)) => Some(m),
            Some(Err(e)) => { spot(src, &e); let _ = page(|p| p.complain(&format!("{at}: {e}"))); None }
            None => { let _ = page(|p| p.complain("modül aşırı iç içe")); None }
        };
        if !key.is_empty() { self.mods.map.borrow_mut().insert(key.into(), m.clone()); }
        self.list.push(m?);
        Some(self.list.len() - 1)
    }
    fn lost(&mut self, key: &str) {
        self.mods.map.borrow_mut().insert(key.into(), None);
    }
    fn known(&self, key: &str) -> Option<Option<usize>> {
        self.mods.map.borrow().get(key).map(|m| m.as_ref().and_then(|m| self.list.iter().position(|x| x == m)))
    }
    fn graph(&mut self, m: usize) -> Done<Graph> {
        self.mods.missing.borrow_mut().clear();
        let r = self.list[m].clone().load(&mut self.c);
        self.c.run_jobs().map_err(|_| Dead)?;
        let lost = std::mem::take(&mut *self.mods.missing.borrow_mut());
        Ok(match r.state() {
            PromiseState::Fulfilled(_) => Graph::Ready,
            PromiseState::Rejected(e) if lost.is_empty() => Graph::Bad(e.display().to_string()),
            _ => Graph::Missing(lost),
        })
    }
    fn launch(&mut self, m: usize, call: Option<u32>) -> Done<()> {
        let m = self.list[m].clone();
        let r = self.start(&m);
        let Some(i) = call else {
            if let Some(p) = self.end(r)? { self.call(&[s("await"), p.into()])?; }
            return Ok(());
        };
        let [a, b] = match r { Ok(p) => [JsValue::from(p), m.namespace(&mut self.c).into()], Err(e) if fatal(&e) => return Err(Dead), Err(e) => [JsValue::undefined(), e.into_opaque(&mut self.c).map_err(|_| Dead)?] };
        self.call(&[s("brought"), JsValue::from(i), a, b]).map(drop)
    }
}
