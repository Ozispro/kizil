// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Swift'in çağırdığı C işlevleri (bildirimleri `kizil.h` içinde). `unsafe` satırlar yalnızca buradadır.
//! Bütün işlevler ana iş parçacığından çağrılır; yalnızca `haber` motorun iş parçacığından gelir.
#![allow(unsafe_code)]
use crate::sekme::{self, Sekme};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
};

/// Swift'in nesnesi: yalnızca `haber` içinde, dokunulmadan geri verilir
#[derive(Clone, Copy)]
struct User(*mut c_void);
unsafe impl Send for User {}
impl User { fn get(self) -> *mut c_void { self.0 } }

/// Rust çökmesi C sınırından geçemez
fn safe<T>(other: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(other)
}
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
fn give(t: String) -> *mut c_char {
    CString::new(t.replace('\0', "")).map_or(std::ptr::null_mut(), CString::into_raw)
}
unsafe fn with<T>(s: *mut Sekme, other: T, f: impl FnOnce(&mut Sekme) -> T) -> T {
    match unsafe { s.as_mut() } { Some(s) => safe(other, || f(s)), None => other }
}

#[unsafe(no_mangle)]
pub extern "C" fn kizil_yeni(gizli: bool, haber: extern "C" fn(*mut c_void), kim: *mut c_void) -> *mut Sekme {
    let kim = User(kim);
    safe(std::ptr::null_mut(), || Box::into_raw(Box::new(Sekme::new(gizli, move || haber(kim.get())))))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_birak(s: *mut Sekme) {
    if !s.is_null() { safe((), || drop(unsafe { Box::from_raw(s) })) }
}
/// Dönen yazı `kizil_yazi_birak` ile geri verilir
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_olaylar(s: *mut Sekme) -> *mut c_char {
    unsafe { with(s, std::ptr::null_mut(), |s| give(s.events().to_string())) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_yazi_birak(p: *mut c_char) {
    if !p.is_null() { drop(unsafe { CString::from_raw(p) }) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_git(s: *mut Sekme, u: *const c_char) -> bool {
    let u = unsafe { text(u) };
    unsafe { with(s, false, |s| s.go(&u)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_yenile(s: *mut Sekme) { unsafe { with(s, (), |s| s.reload()) } }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_dur(s: *mut Sekme) { unsafe { with(s, (), |s| s.stop()) } }
#[unsafe(no_mangle)]
pub extern "C" fn kizil_gunluk(acik: bool) {
    crate::NOISY.store(acik, std::sync::atomic::Ordering::Relaxed);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_anlat(s: *mut Sekme, neden: *const c_char) {
    let t = unsafe { text(neden) };
    unsafe { with(s, (), |s| s.explain(&t)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_atla(s: *mut Sekme, d: i32) { unsafe { with(s, (), |s| s.hop(d)) } }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_atlar(s: *mut Sekme, d: i32) -> bool { unsafe { with(s, false, |s| s.can(d)) } }

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_boyut(s: *mut Sekme, en: f32, boy: f32, k: f32) { unsafe { with(s, (), |s| s.resize(en, boy, k)) } }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_goster(s: *mut Sekme, on: bool) { unsafe { with(s, (), |s| s.show(on)) } }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_kaydir(s: *mut Sekme, y: f32) { unsafe { with(s, (), |s| s.scroll(y)) } }
/// en × boy tane 0x00RRGGBB piksel; aynı sekmenin bir sonraki çağrısına kadar geçerlidir
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_ciz(s: *mut Sekme, en: usize, boy: usize, x: f32, y: f32, k: f32) -> *const u32 {
    if en == 0 || boy == 0 || en > 10_000 || boy > 10_000 { return std::ptr::null() }
    unsafe { with(s, std::ptr::null(), |s| s.draw(en, boy, x, y, k).as_ptr()) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_cizildi(s: *mut Sekme) { unsafe { with(s, (), |s| s.drawn()) } }

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_dokun(s: *mut Sekme, x: f32, y: f32, sx: f32) { unsafe { with(s, (), |s| s.tap(x, y, sx)) } }
/// Noktadaki bağlantının adresi ya da boş
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_baglanti(s: *mut Sekme, x: f32, y: f32, sx: f32) -> *mut c_char {
    unsafe { with(s, std::ptr::null_mut(), |s| s.link(x, y, sx).map_or(std::ptr::null_mut(), give)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_parmak(s: *mut Sekme, is: u8, no: u32, x: f32, y: f32, sx: f32) { unsafe { with(s, (), |s| s.finger(is, no, x, y, sx)) } }
/// Parmağın altında, gittiği yönde kayabilen alan; yoksa -1
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_alan(s: *mut Sekme, x: f32, y: f32, sx: f32, dx: f32, dy: f32) -> i64 {
    unsafe { with(s, -1, |s| s.area(x, y, sx, (dx, dy)).map_or(-1, |n| n as i64)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_alan_kaydir(s: *mut Sekme, alan: i64, dx: f32, dy: f32) {
    if let Ok(n) = usize::try_from(alan) { unsafe { with(s, (), |s| s.roll(n, dx, dy)) } }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_yaz(s: *mut Sekme, t: *const c_char) {
    let t = unsafe { text(t) };
    unsafe { with(s, (), |s| s.text(&t)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_tus(s: *mut Sekme, k: u8) { unsafe { with(s, (), |s| s.key(k)) } }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_sec(s: *mut Sekme, n: i64, v: *const c_char) {
    let v = unsafe { text(v) };
    if let Ok(n) = usize::try_from(n) { unsafe { with(s, (), |s| s.choose(n, &v)) } }
}

#[unsafe(no_mangle)]
pub extern "C" fn kizil_engelleyici(on: bool) { safe((), || sekme::blocker(on)) }
#[unsafe(no_mangle)]
pub extern "C" fn kizil_unut(hepsi: bool) { safe((), || sekme::forget(hepsi)) }
#[unsafe(no_mangle)]
pub extern "C" fn kizil_sakla() { safe((), sekme::save) }
#[unsafe(no_mangle)]
pub extern "C" fn kizil_dns(sifreli: bool) { safe((), || sekme::dns(sifreli)) }
#[unsafe(no_mangle)]
pub extern "C" fn kizil_video(fps: u32, kalite: bool, istatistik: bool) { safe((), || sekme::video(fps, kalite, istatistik)) }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_site_unut(site: *const c_char) {
    let t = unsafe { text(site) };
    safe((), || sekme::forget_site(&t))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_kok(u: *const c_char) -> *mut c_char {
    let u = unsafe { text(u) };
    safe(std::ptr::null_mut(), || give(sekme::root(&u)))
}
#[unsafe(no_mangle)]
pub extern "C" fn kizil_akis() -> *mut c_char { safe(std::ptr::null_mut(), || give(sekme::flow())) }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_agir(u: *const c_char) -> bool {
    let u = unsafe { text(u) };
    safe(false, || sekme::heavy(&u))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kizil_site(u: *const c_char) -> *mut c_char {
    let u = unsafe { text(u) };
    safe(std::ptr::null_mut(), || give(sekme::key(&u)))
}
