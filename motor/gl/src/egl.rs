// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Ekran dışı OpenGL ES 3 bağlamı. Linux'ta Mesa'nın ya da ekran kartının EGL'si, Windows'ta WebView2 ile gelen ANGLE kullanılır.
//! Ekran kartı sınama çiziminden geçemezse aynı kitaplığın işlemciyle çizen sürücüsüne geçilir.
use std::{cell::Cell, ffi::{c_char, c_void, CStr, CString}, path::PathBuf, ptr::null, sync::{Mutex, OnceLock}};

type P = *const c_void;
type Get = unsafe extern "system" fn(*const c_char) -> P;

macro_rules! egl { ($($n:ident($($t:ty),*) -> $r:ty;)*) => {
    #[allow(non_snake_case)]
    struct Egl { get: Get, $($n: unsafe extern "system" fn($($t),*) -> $r,)* }
    impl Egl {
        fn load(l: &'static libloading::Library) -> Option<Self> {
            unsafe {
                let get: Get = *l.get(b"eglGetProcAddress\0").ok()?;
                Some(Self { get, $($n: *l.get(concat!(stringify!($n), "\0").as_bytes()).ok()?,)* })
            }
        }
    }
} }
egl! {
    eglInitialize(P, *mut i32, *mut i32) -> u32;
    eglTerminate(P) -> u32;
    eglBindAPI(u32) -> u32;
    eglQueryString(P, i32) -> *const c_char;
    eglChooseConfig(P, *const i32, *mut P, i32, *mut i32) -> u32;
    eglCreateContext(P, P, P, *const i32) -> P;
    eglDestroyContext(P, P) -> u32;
    eglCreatePbufferSurface(P, P, *const i32) -> P;
    eglMakeCurrent(P, P, P, P) -> u32;
}

/// Seçilen sürücü. EGL'nin tutamaçları iş parçacıkları arasında paylaşılabilir
struct Screen { e: Egl, d: P, config: P, surface: bool, strong: bool, soft: bool }
unsafe impl Send for Screen {}
unsafe impl Sync for Screen {}

pub struct Context { c: P, s: P }
thread_local!(static NOW: Cell<P> = const { Cell::new(null()) });

const NONE: i32 = 0x3038;
/// İşareti duran dosya: ekran kartının sürücüsü önceki çalışmada programı düşürdü
static MARK: Mutex<Option<PathBuf>> = Mutex::new(None);

fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

#[cfg(not(windows))]
fn library() -> Option<libloading::Library> {
    unsafe { libloading::Library::new("libEGL.so.1").ok() }
}
/// WebView2'nin klasörü: …\Application\131.0.2903.70\libEGL.dll. En yeni sürüm alınır
#[cfg(windows)]
fn library() -> Option<libloading::Library> {
    let roots = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(std::env::var_os);
    let mut l: Vec<(Vec<u32>, PathBuf)> = roots.flat_map(|r| ["EdgeWebView", "Edge"].map(|n| PathBuf::from(&r).join("Microsoft").join(n).join("Application")))
        .filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten()
        .filter_map(|e| Some((e.file_name().to_str()?.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>()?, e.path())))
        .filter(|(_, p)| p.join("libEGL.dll").is_file() && p.join("libGLESv2.dll").is_file()).collect();
    l.sort();
    l.into_iter().rev().find_map(|(_, p)| unsafe {
        use libloading::os::windows::{Library, LOAD_WITH_ALTERED_SEARCH_PATH};
        // libEGL, yanındaki libGLESv2'yi kendisi arar
        let g = Library::load_with_flags(p.join("libGLESv2.dll"), LOAD_WITH_ALTERED_SEARCH_PATH).ok()?;
        let e = Library::load_with_flags(p.join("libEGL.dll"), LOAD_WITH_ALTERED_SEARCH_PATH).ok()?;
        std::mem::forget(g);
        Some(e.into())
    })
}

impl Egl {
    fn proc(&self, n: &str) -> P {
        CString::new(n).map_or(null(), |n| unsafe { (self.get)(n.as_ptr()) })
    }
    /// Denenecek sürücüler: (görüntü, işlemciyle mi çiziyor)
    #[cfg(not(windows))]
    fn displays(&self) -> Vec<(P, bool)> {
        type Devices = unsafe extern "system" fn(i32, *mut P, *mut i32) -> u32;
        type Name = unsafe extern "system" fn(P, i32) -> *const c_char;
        type Open = unsafe extern "system" fn(u32, P, *const i32) -> P;
        let (a, b, c) = (self.proc("eglQueryDevicesEXT"), self.proc("eglQueryDeviceStringEXT"), self.proc("eglGetPlatformDisplayEXT"));
        let mut o = vec![];
        if c.is_null() { return o }
        let open: Open = unsafe { std::mem::transmute(c) };
        if !a.is_null() && !b.is_null() {
            let (list, name): (Devices, Name) = unsafe { (std::mem::transmute(a), std::mem::transmute(b)) };
            let (mut l, mut n) = ([null(); 16], 0);
            if unsafe { list(16, l.as_mut_ptr(), &mut n) } != 0 {
                for d in &l[..n.clamp(0, 16) as usize] {
                    let soft = text(unsafe { name(*d, 0x3055) }).contains("EGL_MESA_device_software");
                    o.push((unsafe { open(0x313F, *d, null()) }, soft));
                }
            }
        }
        // Aygıt listesi olmayan eski kitaplık
        o.push((unsafe { open(0x31DD, null(), null()) }, true));
        o.sort_by_key(|x| x.1);
        o
    }
    #[cfg(windows)]
    fn displays(&self) -> Vec<(P, bool)> {
        type Open = unsafe extern "system" fn(u32, P, *const i32) -> P;
        let c = self.proc("eglGetPlatformDisplayEXT");
        if c.is_null() { return vec![] }
        let open: Open = unsafe { std::mem::transmute(c) };
        // ANGLE'ın Direct3D 11'i: önce ekran kartı, sonra Windows'un işlemciyle çizen WARP'ı
        [(0x320A, false), (0x320B, true)].map(|(kind, soft)| (unsafe { open(0x3202, null(), [0x3203, 0x3208, 0x3209, kind, NONE].as_ptr()) }, soft)).into()
    }
}

impl Screen {
    fn open(e: Egl, d: P, soft: bool) -> Result<Self, Egl> {
        unsafe {
            let (mut a, mut b) = (0, 0);
            if d.is_null() || (e.eglInitialize)(d, &mut a, &mut b) == 0 { return Err(e) }
            let ext = text((e.eglQueryString)(d, 0x3055));
            (e.eglBindAPI)(0x30A0);
            let surface = !ext.contains("EGL_KHR_surfaceless_context");
            let (mut config, mut n) = (null(), 0);
            let want = [0x3040, 0x40, 0x3033, i32::from(surface), 0x3024, 8, 0x3023, 8, 0x3022, 8, NONE];
            if (e.eglChooseConfig)(d, want.as_ptr(), &mut config, 1, &mut n) == 0 || n < 1 {
                if surface || !ext.contains("EGL_KHR_no_config_context") { return Err(e) }
                config = null();
            }
            let strong = ext.contains("EGL_EXT_create_context_robustness");
            Ok(Self { e, d, config, surface, strong, soft })
        }
    }
    fn context(&self) -> Option<Context> {
        unsafe {
            (self.e.eglBindAPI)(0x30A0);
            let mut c = null();
            // Dayanıklı bağlamda sürücü, sınır dışı okumaları kendisi de engeller
            if self.strong { c = (self.e.eglCreateContext)(self.d, self.config, null(), [0x3098, 3, 0x30BF, 1, NONE].as_ptr()) }
            if c.is_null() { c = (self.e.eglCreateContext)(self.d, self.config, null(), [0x3098, 3, NONE].as_ptr()) }
            if c.is_null() { return None }
            let s = if self.surface { (self.e.eglCreatePbufferSurface)(self.d, self.config, [0x3057, 1, 0x3056, 1, NONE].as_ptr()) } else { null() };
            Some(Context { c, s })
        }
    }
    fn enter(&self, x: &Context) -> bool {
        if NOW.get() == x.c { return true }
        let ok = unsafe { (self.e.eglBindAPI)(0x30A0) != 0 && (self.e.eglMakeCurrent)(self.d, x.s, x.s, x.c) != 0 };
        NOW.set(if ok { x.c } else { null() });
        ok
    }
    fn leave(&self) {
        unsafe { (self.e.eglMakeCurrent)(self.d, null(), null(), null()) };
        NOW.set(null());
    }
}

fn screen() -> Option<&'static Screen> {
    static S: OnceLock<Option<Screen>> = OnceLock::new();
    S.get_or_init(|| {
        let l: &'static libloading::Library = Box::leak(Box::new(library()?));
        let mark = MARK.lock().ok()?.clone();
        let weak = std::env::var("KIZIL_GL").is_ok_and(|v| v == "yazilim") || mark.as_ref().is_some_and(|p| p.exists());
        // İşaret kalkmasın: sonraki açılışlarda da ekran kartı denenmez
        if weak { MARK.lock().ok()?.take(); }
        let mut e = Egl::load(l)?;
        for (d, soft) in e.displays() {
            if weak && !soft { continue }
            if !soft { if let Some(p) = &mark { let _ = std::fs::write(p, env!("CARGO_PKG_VERSION")); } }
            match Screen::open(e, d, soft) {
                Ok(s) => {
                    let ok = s.context().is_some_and(|c| {
                        // `Drop` bu işlevin sonucunu bekler: burada elle bırakılır
                        let c = std::mem::ManuallyDrop::new(c);
                        let ok = s.enter(&c) && crate::trial(&|n| s.e.proc(n));
                        s.leave();
                        unsafe { (s.e.eglDestroyContext)(s.d, c.c) };
                        ok
                    });
                    if ok { if soft && !weak { calm() } return Some(s) }
                    unsafe { (s.e.eglTerminate)(s.d) };
                    e = s.e;
                }
                Err(x) => e = x,
            }
        }
        if !weak { calm() }
        None
    }).as_ref()
}
/// Çizim sorunsuz bitti: işaret kaldırılır
pub fn calm() {
    if let Some(p) = MARK.lock().ok().and_then(|mut m| m.take()) { let _ = std::fs::remove_file(p); }
}
/// Sürücü programı düşürürse sonraki açılışta işlemciyle çizilsin diye işaretin konacağı dosya
pub fn mark(p: PathBuf) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| if let Ok(mut m) = MARK.lock() { *m = Some(p) });
}

impl Context {
    pub fn new() -> Option<Self> {
        let s = screen()?;
        let c = s.context()?;
        s.enter(&c).then_some(c)
    }
    pub fn enter(&self) -> bool { screen().is_some_and(|s| s.enter(self)) }
    pub fn proc(n: &str) -> P { screen().map_or(null(), |s| s.e.proc(n)) }
    pub fn soft() -> bool { screen().is_some_and(|s| s.soft) }
}
impl Drop for Context {
    fn drop(&mut self) {
        let Some(s) = screen() else { return };
        if NOW.get() == self.c { s.leave() }
        unsafe { (s.e.eglDestroyContext)(s.d, self.c) };
        calm();
    }
}
