// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Windows'a (WebView2) özgü kısımlar: uyutma, bellek ölçümü, sınırlayıcılar, reklam engelleme.
use crate::{Ev, Proxy, Shared, TabMsg, Usage};
use std::{cell::Cell, collections::HashMap, path::Path, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, LocalFree, HLOCAL},
        Security::Cryptography::*,
        System::{
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Com::STGM_CREATE,
            JobObjects::*,
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::{Input::KeyboardAndMouse::GetKeyState, Shell::SHCreateStreamOnFileEx, WindowsAndMessaging::*},
    },
};
use wry::{MemoryUsageLevel, WebView, WebViewExtWindows};

type R<T> = windows::core::Result<T>;

fn text(f: impl FnOnce(*mut PWSTR) -> R<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() {
        take_pwstr(p)
    } else {
        String::new()
    }
}

pub fn cdp(v: &WebView, method: &str, params: &str) {
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
    unsafe {
        let _ = v.webview().CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params), &done);
    }
}

/// Bekleyen kısayollar: true dönerse sayfa bu tuşu görmez.
fn combo(vk: u32) -> Option<&'static str> {
    let down = |k: i32| unsafe { GetKeyState(k) } < 0;
    let (ctrl, shift, alt) = (down(0x11), down(0x10), down(0x12));
    crate::shortcut(vk, ctrl, shift, alt)
}

pub fn setup_tab(v: &WebView, id: u32, sh: &Rc<Shared>, px: &Proxy, extra: &[String], fallback: bool) -> R<()> {
    unsafe {
        let w = v.webview();
        let mut tok = 0i64;

        // Sayfalar programın iç nesnelerine hiçbir yoldan ulaşamasın
        w.Settings()?.SetAreHostObjectsAllowed(false)?;
        let p = px.clone();
        w.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let (mut ok, mut st) = (BOOL(0), COREWEBVIEW2_WEB_ERROR_STATUS::default());
                a.IsSuccess(&mut ok)?;
                a.WebErrorStatus(&mut st)?;
                if !ok.as_bool() && st != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    let _ = p.send_event(Ev::Tab(id, TabMsg::Fail));
                }
                Ok(())
            })),
            &mut tok,
        )?;
        if let Ok(s) = w.Settings()?.cast::<ICoreWebView2Settings4>() {
            s.SetIsPasswordAutosaveEnabled(true)?;
        }

        let p = px.clone();
        v.controller().add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                let mut vk = 0u32;
                a.KeyEventKind(&mut kind)?;
                a.VirtualKey(&mut vk)?;
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    if let Some(c) = combo(vk) {
                        a.SetHandled(true)?;
                        let _ = p.send_event(Ev::Key(c.into()));
                    }
                }
                Ok(())
            })),
            &mut tok,
        )?;

        let p = px.clone();
        w.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |w, a| {
                if let (Some(w), Some(a)) = (w, a) {
                    let mut new = BOOL(0);
                    a.IsNewDocument(&mut new)?;
                    let _ = p.send_event(Ev::Tab(id, TabMsg::Url(text(|s| w.Source(s)), new.as_bool())));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        let p = px.clone();
        w.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |w, _| {
                if let Some(w) = w {
                    let mut b = BOOL(0);
                    w.ContainsFullScreenElement(&mut b)?;
                    let _ = p.send_event(Ev::Tab(id, TabMsg::Full(b.as_bool())));
                }
                Ok(())
            })),
            &mut tok,
        )?;

        if let Ok(w8) = w.cast::<ICoreWebView2_8>() {
            let p = px.clone();
            w8.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |w, _| {
                    if let Some(w) = w.and_then(|w| w.cast::<ICoreWebView2_8>().ok()) {
                        let mut b = BOOL(0);
                        w.IsDocumentPlayingAudio(&mut b)?;
                        let _ = p.send_event(Ev::Tab(id, TabMsg::Audio(b.as_bool())));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        if let Ok(w15) = w.cast::<ICoreWebView2_15>() {
            let p = px.clone();
            w15.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |w, _| {
                    let Some(w) = w.and_then(|w| w.cast::<ICoreWebView2_15>().ok()) else { return Ok(()) };
                    if text(|s| w.FaviconUri(s)).is_empty() {
                        return Ok(());
                    }
                    let (p, host) = (p.clone(), crate::store::host(&text(|s| w.Source(s))));
                    w.GetFavicon(
                        COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                        &GetFaviconCompletedHandler::create(Box::new(move |_, st| {
                            let Some(st) = st else { return Ok(()) };
                            let mut out = vec![];
                            loop {
                                let (mut b, mut n) = ([0u8; 4096], 0u32);
                                let r = st.Read(b.as_mut_ptr() as *mut _, 4096, Some(&mut n));
                                if r.is_err() || n == 0 || out.len() > 300_000 {
                                    break;
                                }
                                out.extend_from_slice(&b[..n as usize]);
                            }
                            if out.len() > 60 && !host.is_empty() {
                                let _ = p.send_event(Ev::Icon(id, host, out));
                            }
                            Ok(())
                        })),
                    )
                })),
                &mut tok,
            )?;
        }

        {
            if let Ok(w4) = w.cast::<ICoreWebView2_4>() {
                let p = px.clone();
                w4.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, a| {
                        let Some(a) = a else { return Ok(()) };
                        let (p, last) = (p.clone(), Cell::new(0i64));
                        a.DownloadOperation()?.add_BytesReceivedChanged(
                            &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                                let Some(op) = op else { return Ok(()) };
                                let (mut got, mut all) = (0i64, 0i64);
                                op.BytesReceived(&mut got)?;
                                op.TotalBytesToReceive(&mut all)?;
                                // Arayüzü boğmamak için en az %1 / 1 MB adımla bildir
                                if got - last.get() > (all / 100).max(1 << 20) {
                                    last.set(got);
                                    let _ = p.send_event(Ev::DlProg(text(|s| op.Uri(s)), got, all));
                                }
                                Ok(())
                            })),
                            &mut 0i64,
                        )
                    })),
                    &mut tok,
                )?;
            }
        }

        // Kural tabanlı engelleyici kuruluysa yalnızca kullanıcının ek listesi buradan geçer
        adblock(v, id, sh, px, extra, fallback)
    }
}

/// Yalnızca listedeki alan adlarına giden istekler Rust tarafına düşer; diğerleri hiç yavaşlamaz.
fn adblock(v: &WebView, id: u32, sh: &Rc<Shared>, px: &Proxy, extra: &[String], all: bool) -> R<()> {
    unsafe {
        if !all && extra.is_empty() {
            return Ok(());
        }
        let w = v.webview();
        let hosts = if all { include_str!("../assets/blocklist.txt") } else { "" }.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
        for h in hosts.chain(extra.iter().map(|s| s.as_str())) {
            for pat in [format!("*://{h}/*"), format!("*://*.{h}/*")] {
                let pat = HSTRING::from(pat);
                match w.cast::<ICoreWebView2_22>() {
                    Ok(w22) => w22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                        &pat,
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                    )?,
                    Err(_) => {
                        #[allow(deprecated)]
                        w.AddWebResourceRequestedFilter(&pat, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?
                    }
                }
            }
        }
        let (env, sh, px) = (v.environment(), sh.clone(), px.clone());
        w.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                a.ResourceContext(&mut ctx)?;
                // Kullanıcı bir adrese bilerek gidiyorsa karışma
                if !sh.block.get() || ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                    return Ok(());
                }
                let r = env.CreateWebResourceResponse(None, 403, &HSTRING::from("Engellendi"), &HSTRING::new())?;
                a.SetResponse(&r)?;
                sh.blocked.set(sh.blocked.get() + 1);
                if sh.blocked.get() == 1 || sh.blocked.get() % 5 == 0 {
                    let _ = px.send_event(Ev::Tab(id, TabMsg::Blocked));
                }
                Ok(())
            })),
            &mut 0i64,
        )
    }
}

pub fn mute(v: &WebView, on: bool) {
    unsafe {
        if let Ok(w) = v.webview().cast::<ICoreWebView2_8>() {
            let _ = w.SetIsMuted(on);
        }
    }
}

/// Sekmeyi dondurur: betikler durur, bellek diske bırakılır, sayfa durumu korunur.
pub fn suspend(v: &WebView) -> bool {
    let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
    unsafe {
        let Ok(w) = v.webview().cast::<ICoreWebView2_3>() else { return false };
        w.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())))).is_ok()
    }
}

pub fn resume(v: &WebView) {
    let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
    unsafe {
        if let Ok(w) = v.webview().cast::<ICoreWebView2_3>() {
            let _ = w.Resume();
        }
    }
}

/// KB/sn; 0 sınırı kaldırır.
pub fn net_limit(v: &WebView, kb: u32) {
    let bps = if kb == 0 { -1i64 } else { kb as i64 * 1024 };
    cdp(v, "Network.enable", r#"{"maxTotalBufferSize":1,"maxResourceBufferSize":1}"#);
    cdp(v, "Network.emulateNetworkConditions", &format!(r#"{{"offline":false,"latency":0,"downloadThroughput":{bps},"uploadThroughput":{bps}}}"#));
    if kb == 0 {
        cdp(v, "Network.disable", "{}");
    }
}

pub fn force_dark(v: &WebView, on: bool) {
    cdp(v, "Emulation.setAutoDarkModeOverride", if on { r#"{"enabled":true}"# } else { "{}" });
}

pub fn color_scheme(v: &WebView, theme: &str) {
    unsafe {
        if let Ok(p) = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()) {
            let _ = p.SetPreferredColorScheme(match theme {
                "light" => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
                _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
            });
        }
    }
}

pub fn permissions(v: &WebView, list: &[(String, String, bool)]) {
    unsafe {
        let Ok(p) = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile4>()) else { return };
        for (kind, origin, allow) in list {
            let k = match kind.as_str() {
                "notifications" => COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
                "geolocation" => COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
                "camera" => COREWEBVIEW2_PERMISSION_KIND_CAMERA,
                "microphone" => COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                _ => continue,
            };
            let st = if *allow { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY };
            let _ = p.SetPermissionState(k, &HSTRING::from(origin), st, &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))));
        }
    }
}

pub fn add_extension(v: &WebView, dir: &Path, px: &Proxy) {
    unsafe {
        let Ok(p) = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) else { return };
        let (px, name) = (px.clone(), dir.file_name().unwrap_or_default().to_string_lossy().to_string());
        let _ = p.AddBrowserExtension(
            &HSTRING::from(dir.as_os_str()),
            &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, _| {
                let _ = px.send_event(Ev::Ext(name, r.err().map(|e| e.message())));
                Ok(())
            })),
        );
    }
}

/// Uzantılar WebView2 profilinde kalıcıdır; klasörü silinenleri kaldırır.
pub fn clear_extensions(v: &WebView) {
    unsafe {
        let Ok(p) = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) else { return };
        let _ = p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(|_, l| {
            if let Some(l) = l {
                let mut n = 0;
                l.Count(&mut n)?;
                for i in 0..n {
                    let x = l.GetValueAtIndex(i)?;
                    if text(|s| x.Name(s)).starts_with(crate::filters::NAME) {
                        continue;
                    }
                    x.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(()))))?;
                }
            }
            Ok(())
        })));
    }
}

pub fn snapshot(v: &WebView, file: &Path, px: &Proxy) {
    unsafe {
        let name = HSTRING::from(file.as_os_str());
        // 0x1001 = STGM_CREATE | STGM_WRITE
        let Ok(st) = SHCreateStreamOnFileEx(&name, STGM_CREATE.0 | 1, 0x80, true, None) else { return };
        let (px, f, keep) = (px.clone(), file.to_string_lossy().to_string(), st.clone());
        let _ = v.webview().CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &st,
            &CapturePreviewCompletedHandler::create(Box::new(move |r| {
                let _ = keep.Commit(windows::Win32::System::Com::STGC(0));
                let _ = px.send_event(Ev::Toast(if r.is_ok() { format!("Ekran görüntüsü kaydedildi: {f}") } else { "Ekran görüntüsü alınamadı".into() }));
                Ok(())
            })),
        );
    }
}

fn mem_of(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, n);
        let _ = CloseHandle(h);
        // Paylaşılan sayfalar iki kez sayılmasın diye özel (private) bellek
        if ok.is_ok() { c.PrivateUsage as u64 } else { 0 }
    }
}

pub fn frame_id(v: &WebView) -> u32 {
    let mut id = 0;
    unsafe {
        if let Ok(w) = v.webview().cast::<ICoreWebView2_20>() {
            let _ = w.FrameId(&mut id);
        }
    }
    id
}

/// Toplamı ve ana çerçeve kimliğine göre sekme belleğini ölçüp olay olarak yollar.
pub fn measure(v: &WebView, px: &Proxy) {
    unsafe {
        let env = v.environment();
        let own = mem_of(std::process::id());
        let px = px.clone();
        if let Ok(e) = env.cast::<ICoreWebView2Environment13>() {
            let _ = e.GetProcessExtendedInfos(&GetProcessExtendedInfosCompletedHandler::create(Box::new(move |_, l| {
                let Some(l) = l else { return Ok(()) };
                let (mut n, mut per) = (0, HashMap::<u32, u64>::new());
                let mut r = Usage { total: own, engine: own, procs: 1, ..Default::default() };
                l.Count(&mut n)?;
                for i in 0..n {
                    let x = l.GetValueAtIndex(i)?;
                    let mut pid = 0;
                    x.ProcessInfo()?.ProcessId(&mut pid)?;
                    let m = mem_of(pid as u32);
                    r.total += m;
                    r.procs += 1;
                    let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
                    x.ProcessInfo()?.Kind(&mut kind)?;
                    let mut tops = vec![];
                    let it = x.AssociatedFrameInfos()?.GetIterator()?;
                    let mut more = BOOL(0);
                    it.HasCurrent(&mut more)?;
                    while more.as_bool() {
                        let mut f = it.GetCurrent()?.cast::<ICoreWebView2FrameInfo2>()?;
                        while let Ok(p) = f.ParentFrameInfo().and_then(|p| p.cast()) {
                            f = p;
                        }
                        let mut id = 0;
                        f.FrameId(&mut id)?;
                        if !tops.contains(&id) {
                            tops.push(id);
                        }
                        it.MoveNext(&mut more)?;
                    }
                    // Çerçevesi olmayan sayfa süreci: uzantı, hizmet çalışanı ya da yedek
                    if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
                        r.engine += m;
                    } else if tops.is_empty() {
                        r.back += m;
                        r.backs += 1;
                    }
                    for t in &tops {
                        *per.entry(*t).or_default() += m / tops.len() as u64;
                    }
                }
                let _ = px.send_event(Ev::Mem(r, per));
                Ok(())
            })));
        } else if let Ok(l) = env.cast::<ICoreWebView2Environment8>().and_then(|e| e.GetProcessInfos()) {
            let (mut n, mut total) = (0, own);
            let _ = l.Count(&mut n);
            for i in 0..n {
                let mut pid = 0;
                if l.GetValueAtIndex(i).and_then(|p| p.ProcessId(&mut pid)).is_ok() {
                    total += mem_of(pid as u32);
                }
            }
            let _ = px.send_event(Ev::Mem(Usage { total, procs: n + 1, ..Default::default() }, HashMap::new()));
        }
    }
}

/// Tarayıcı ve tüm alt süreçleri için CPU tavanı.
pub struct Job(windows::Win32::Foundation::HANDLE);
impl Job {
    /// WebView2 başlamadan çağrılmalı ki alt süreçler işe dahil olsun.
    pub fn new() -> Option<Self> {
        unsafe {
            let j = CreateJobObjectW(None, PCWSTR::null()).ok()?;
            AssignProcessToJobObject(j, GetCurrentProcess()).ok()?;
            Some(Self(j))
        }
    }
    pub fn cpu(&self, percent: u32) {
        let mut i = JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default();
        if percent > 0 && percent < 100 {
            i.ControlFlags = JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
            i.Anonymous.CpuRate = percent * 100;
        }
        unsafe {
            let _ = SetInformationJobObject(self.0, JobObjectCpuRateControlInformation, &i as *const _ as *const _, size_of_val(&i) as u32);
        }
    }
}

pub fn alert(msg: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(msg), &HSTRING::from("Kızıl"), MB_OK | MB_ICONERROR);
    }
}

/// Üst üste duran kardeş webview'lerin birbirinin üstüne çizmesini önler.
pub fn clip(v: &WebView) {
    unsafe {
        let h = v.hwnd();
        SetWindowLongPtrW(h, GWL_STYLE, GetWindowLongPtrW(h, GWL_STYLE) | WS_CLIPSIBLINGS.0 as isize);
    }
}

/// Arka plana geçen sayfanın önbelleklerini küçültür; betikler çalışmaya devam eder.
pub fn low(v: &WebView) {
    let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
}

/// Bilgisayarın dolu bellek yüzdesi.
pub fn pressure() -> u32 {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut m);
    }
    m.dwMemoryLoad
}

fn dpapi(b: &[u8], f: impl FnOnce(&CRYPT_INTEGER_BLOB, &mut CRYPT_INTEGER_BLOB) -> R<()>) -> Option<Vec<u8>> {
    let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut o = CRYPT_INTEGER_BLOB::default();
    f(&i, &mut o).ok()?;
    unsafe {
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(o.pbData as *mut _)));
        Some(v)
    }
}
/// Yalnızca bu Windows kullanıcısının açabileceği biçimde şifreler.
pub fn seal(b: &[u8]) -> Option<Vec<u8>> {
    dpapi(b, |i, o| unsafe { CryptProtectData(i, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, o) })
}
pub fn open(b: &[u8]) -> Option<Vec<u8>> {
    dpapi(b, |i, o| unsafe { CryptUnprotectData(i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, o) })
}

pub fn tracking(v: &WebView, level: &str) {
    unsafe {
        if let Ok(p) = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile3>()) {
            let _ = p.SetPreferredTrackingPreventionLevel(match level {
                "off" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE,
                "strict" => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
                _ => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
            });
        }
    }
}

/// Yerleşik engelleyicinin istenen sürümünü kurar, eskilerini kaldırır.
pub fn install_blocker(v: &WebView, dir: &Path, name: &str, on: bool, px: &Proxy) {
    let done = {
        let px = px.clone();
        move |e: Option<String>| drop(px.send_event(Ev::Ext(crate::filters::NAME.into(), e)))
    };
    unsafe {
        let Ok(p) = v.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) else {
            return done(Some("bu WebView2 sürümü uzantı desteklemiyor".into()));
        };
        let (dir, name, p2) = (HSTRING::from(dir.as_os_str()), name.to_string(), p.clone());
        let d2 = done.clone();
        let r = p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, l| {
            let mut old = vec![];
            let mut have = false;
            if let Some(l) = l {
                let mut n = 0;
                l.Count(&mut n)?;
                for i in 0..n {
                    let x = l.GetValueAtIndex(i)?;
                    let t = text(|s| x.Name(s));
                    if t == name && on {
                        have = true;
                    } else if t.starts_with(crate::filters::NAME) {
                        old.push(x);
                    }
                }
            }
            let left = Rc::new(Cell::new(old.len()));
            let add = move || {
                if have || !on {
                    return done(None);
                }
                let d = done.clone();
                let _ = p2.AddBrowserExtension(&dir, &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, _| {
                    d(r.err().map(|e| e.message()));
                    Ok(())
                })));
            };
            if old.is_empty() {
                add();
                return Ok(());
            }
            // Aynı klasörden yeniden kurmadan önce eskisinin kalkmasını bekle
            let add = Rc::new(add);
            for x in old {
                let (left, add) = (left.clone(), add.clone());
                x.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| {
                    left.set(left.get() - 1);
                    if left.get() == 0 {
                        add();
                    }
                    Ok(())
                })))?;
            }
            Ok(())
        })));
        if let Err(e) = r {
            d2(Some(e.message()));
        }
    }
}

/// Bu profilin dosyalarını açık tutan, sahipsiz kalmış WebView2 süreçlerini kapatır.
/// Tek kopya kilidi bizde olduğundan bunlar çalışan başka bir Kızıl'a ait olamaz.
pub fn end_stale(profile: &Path) {
    use windows::Win32::System::{RestartManager::*, Threading::*};
    let files: Vec<HSTRING> = ["lockfile", "Default\\History", "Default\\Network\\Cookies"].iter().map(|f| profile.join(f)).filter(|p| p.exists()).map(|p| HSTRING::from(p.as_os_str())).collect();
    if files.is_empty() {
        return;
    }
    unsafe {
        let mut session = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        if RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())).is_err() {
            return;
        }
        let names: Vec<PCWSTR> = files.iter().map(|f| PCWSTR(f.as_ptr())).collect();
        let mut list = vec![RM_PROCESS_INFO::default(); 64];
        let (mut need, mut n, mut why) = (0u32, list.len() as u32, 0u32);
        if RmRegisterResources(session, Some(&names), None, None).is_ok() && RmGetList(session, &mut need, &mut n, Some(list.as_mut_ptr()), &mut why).is_ok() {
            for p in &list[..n as usize] {
                let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, p.Process.dwProcessId) else { continue };
                let (mut name, mut len) = ([0u16; 1024], 1024u32);
                let ours = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len).is_ok()
                    && String::from_utf16_lossy(&name[..len as usize]).to_lowercase().ends_with("msedgewebview2.exe");
                if ours && TerminateProcess(h, 0).is_ok() {
                    WaitForSingleObject(h, 3000);
                }
                let _ = CloseHandle(h);
            }
        }
        let _ = RmEndSession(session);
    }
}
