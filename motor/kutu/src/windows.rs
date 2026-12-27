// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Windows: AppContainer. Süreç hiçbir yetkisi olmayan, yalnızca kendine ait bir kapta doğar: kullanıcının dosyalarını,
//! kayıt defterini ve öteki süreçleri açamaz, ağa çıkamaz. İş nesnesi (job) başka program başlatmasını engeller,
//! pencere kapanınca süreci de bitirir. Süreç hazırlanınca ekran, pano ve pencere çağrılarını da kendine kapatır.
use crate::Bytes;
use std::{
    collections::HashMap,
    ffi::OsString,
    fs::File,
    io,
    mem::{size_of, size_of_val, zeroed},
    os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc, LazyLock, Mutex},
};
use windows_sys::Win32::{
    Foundation::{DuplicateHandle, SetHandleInformation, DUPLICATE_SAME_ACCESS, HANDLE, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE},
    Graphics::Gdi::SRCCOPY,
    Security::{FreeSid, GetTokenInformation, Isolation::{CreateAppContainerProfile, DeleteAppContainerProfile}, TokenCapabilities, TokenIsAppContainer, PSID, SECURITY_CAPABILITIES, TOKEN_GROUPS, TOKEN_QUERY},
    System::{
        Console::{GetStdHandle, SetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE},
        Diagnostics::{
            Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX},
            ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        },
        JobObjects::*,
        LibraryLoader::{GetProcAddress, LoadLibraryW},
        Memory::{CreateFileMappingW, GetProcessHeap, HeapCompact, HeapSetInformation, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY},
        Pipes::CreatePipe,
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Registry::{RegCloseKey, RegOpenKeyExW, HKEY_CURRENT_USER, KEY_READ},
        SystemServices::{PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY, PROCESS_MITIGATION_IMAGE_LOAD_POLICY, PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY},
        Threading::*,
    },
};

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> { s.as_ref().encode_wide().chain([0]).collect() }
fn last() -> io::Error { io::Error::last_os_error() }
fn ok(r: i32) -> io::Result<()> { if r == 0 { Err(last()) } else { Ok(()) } }

pub struct Kid { id: u32, process: OwnedHandle, /** bırakılınca içindeki süreç de biter */ _job: OwnedHandle, _home: Home }
/// Kutunun kabı. Windows onu bir klasör ve kayıtla birlikte tutar; kutu kapanınca silinir
struct Home(Vec<u16>);
impl Drop for Home { fn drop(&mut self) { unsafe { DeleteAppContainerProfile(self.0.as_ptr()); } } }
const NAME: &str = "Kizil.Kutu.";
/// Yarıda kalmış programların kaplarını siler
fn sweep() {
    let Some(d) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Packages")) else { return };
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let Some(pid) = n.to_lowercase().strip_prefix(&NAME.to_lowercase()).and_then(|r| r.split('.').next()?.parse::<u32>().ok()) else { continue };
        let alive = pid == std::process::id() || unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid); !h.is_null() && { drop(OwnedHandle::from_raw_handle(h)); true } };
        if !alive { drop(Home(wide(n))) }
    }
}
impl Kid {
    pub fn id(&self) -> u32 { self.id }
    pub fn stop(&mut self) { unsafe { TerminateProcess(self.process.as_raw_handle(), 1); } }
    /// Süreç kapandıysa neyle kapandığı
    pub fn code(&self) -> Option<u32> {
        let mut c = 0;
        unsafe { (WaitForSingleObject(self.process.as_raw_handle(), 2000) == 0 && GetExitCodeProcess(self.process.as_raw_handle(), &mut c) != 0).then_some(c) }
    }
    pub fn end(&mut self) {
        self.stop();
        unsafe { WaitForSingleObject(self.process.as_raw_handle(), 5000); }
    }
    /// Kutu dosya açamaz: dosyayı pencere açar, okunur bir eşi kutuya geçer. Ad: "tutamaç uzunluk"
    pub fn lend(&self, path: &str) -> String {
        /// Program boyunca açık kalır: yeni açılan her kutu yüzlerce yazı tipini yeniden açtırmaz
        type Open = Option<(OwnedHandle, u64)>;
        static OPEN: LazyLock<Mutex<HashMap<String, Open>>> = LazyLock::new(Default::default);
        let mut l = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        let part = l.entry(path.into()).or_insert_with(|| {
            let f = File::open(path).ok()?;
            let n = f.metadata().ok()?.len();
            let h = unsafe { CreateFileMappingW(f.as_raw_handle(), null(), PAGE_READONLY, 0, 0, null()) };
            (!h.is_null()).then(|| (unsafe { OwnedHandle::from_raw_handle(h) }, n))
        });
        let Some((h, n)) = part else { return String::new() };
        let mut there: HANDLE = null_mut();
        let r = unsafe { DuplicateHandle(GetCurrentProcess(), h.as_raw_handle(), self.process.as_raw_handle(), &mut there, FILE_MAP_READ, 0, 0) };
        if r == 0 { String::new() } else { format!("{} {n}", there as usize) }
    }
}

struct View(*const u8, usize);
// Yalnızca okunur, süreç bitene kadar da durur
unsafe impl Send for View {}
unsafe impl Sync for View {}
impl AsRef<[u8]> for View { fn as_ref(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.0, self.1) } } }
pub fn map(name: &str) -> Option<Bytes> {
    let (h, n) = name.split_once(' ')?;
    let (h, n) = (h.parse::<usize>().ok()?, n.parse::<usize>().ok().filter(|n| *n > 0)?);
    unsafe {
        let h = OwnedHandle::from_raw_handle(h as HANDLE);
        let v = MapViewOfFile(h.as_raw_handle(), FILE_MAP_READ, 0, 0, n);
        (!v.Value.is_null()).then(|| Arc::new(View(v.Value.cast(), n)) as Bytes)
    }
}

/// Sürecin doğum ayarları; işaret ettikleri değerler süreç açılana kadar yaşamalıdır
struct Traits(Vec<usize>);
impl Traits {
    fn new(n: u32) -> io::Result<Self> {
        let mut size = 0;
        unsafe { InitializeProcThreadAttributeList(null_mut(), n, 0, &mut size) };
        let mut l = vec![0usize; size / size_of::<usize>() + 1];
        ok(unsafe { InitializeProcThreadAttributeList(l.as_mut_ptr().cast(), n, 0, &mut size) }).map(|()| Self(l))
    }
    fn list(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST { self.0.as_mut_ptr().cast() }
    fn put<T: ?Sized>(&mut self, key: u32, v: &T) -> io::Result<()> {
        ok(unsafe { UpdateProcThreadAttribute(self.list(), 0, key as usize, (v as *const T).cast(), size_of_val(v), null_mut(), null()) })
    }
}
impl Drop for Traits { fn drop(&mut self) { unsafe { DeleteProcThreadAttributeList(self.list()) } } }

/// (okunan uç, yazılan uç)
fn pipe() -> io::Result<(OwnedHandle, OwnedHandle)> {
    let (mut r, mut w): (HANDLE, HANDLE) = (null_mut(), null_mut());
    ok(unsafe { CreatePipe(&mut r, &mut w, null(), 1 << 16) })?;
    Ok(unsafe { (OwnedHandle::from_raw_handle(r), OwnedHandle::from_raw_handle(w)) })
}
fn job() -> io::Result<OwnedHandle> {
    unsafe {
        let j = CreateJobObjectW(null(), null());
        if j.is_null() { return Err(last()) }
        let j = OwnedHandle::from_raw_handle(j);
        let mut l: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        l.BasicLimitInformation.ActiveProcessLimit = 1;
        ok(SetInformationJobObject(j.as_raw_handle(), JobObjectExtendedLimitInformation, (&raw const l).cast(), size_of_val(&l) as u32))?;
        let u = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_HANDLES | JOB_OBJECT_UILIMIT_READCLIPBOARD | JOB_OBJECT_UILIMIT_WRITECLIPBOARD | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS | JOB_OBJECT_UILIMIT_GLOBALATOMS | JOB_OBJECT_UILIMIT_DESKTOP | JOB_OBJECT_UILIMIT_EXITWINDOWS,
        };
        ok(SetInformationJobObject(j.as_raw_handle(), JobObjectBasicUIRestrictions, (&raw const u).cast(), size_of_val(&u) as u32))?;
        Ok(j)
    }
}

/// Pencerenin süreç numarası kutuya bu adla geçer: kutu onu açmayı dener, açamamalıdır
const PARENT: &str = "KUTU_BABA";

pub fn open(args: &[&str], env: &[(&str, OsString)], loud: bool) -> io::Result<(Kid, File, File)> {
    static LAST: AtomicU32 = AtomicU32::new(0);
    static SWEPT: std::sync::Once = std::sync::Once::new();
    SWEPT.call_once(sweep);
    let exe = std::env::current_exe()?;
    // Bağımsız değişkenler program içinde yazılıdır: tırnak ya da boşluk içermezler
    let mut line = wide(format!("\"{}\" {}", exe.display(), args.join(" ")));
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut vars: Vec<(&str, OsString)> = env.to_vec();
    vars.extend([("SystemRoot", system.clone()), (PARENT, std::process::id().to_string().into())]);
    // Sınama: kapsız ya da "Bütün uygulama kapları"na açık olarak da denenir
    // Windows kabın klasörünü bunlardan bulur, yoksa süreci açmaz
    vars.extend(["LOCALAPPDATA", "TEMP", "TMP"].into_iter().filter_map(|k| Some((k, std::env::var_os(k)?))));
    vars.sort_by_key(|v| v.0.to_uppercase());
    let mut block = vec![];
    for (k, v) in &vars { let mut l = OsString::from(k); l.push("="); l.push(v); block.extend(wide(l)) }
    block.push(0);

    let ((in_r, in_w), (out_r, out_w), job) = (pipe()?, pipe()?, job()?);
    unsafe {
        // Yalnızca bu uçlar geçer; pencerenin öteki tutamaçları listede olmadığından geçmez
        let mut pass: Vec<HANDLE> = vec![in_r.as_raw_handle(), out_w.as_raw_handle()];
        let mut err: HANDLE = null_mut();
        if loud && DuplicateHandle(GetCurrentProcess(), GetStdHandle(STD_ERROR_HANDLE), GetCurrentProcess(), &mut err, 0, 1, DUPLICATE_SAME_ACCESS) == 0 { err = null_mut() }
        let err = (!err.is_null()).then(|| OwnedHandle::from_raw_handle(err));
        pass.extend(err.as_ref().map(|e| e.as_raw_handle()));
        for h in &pass { ok(SetHandleInformation(*h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT))?; }

        // Her kutunun kabı ayrıdır: iki kutu birbirine de ulaşamaz
        struct Sid(PSID);
        impl Drop for Sid { fn drop(&mut self) { unsafe { FreeSid(self.0); } } }
        let mut sid = Sid(null_mut());
        let home = Home(wide(format!("{NAME}{}.{}", std::process::id(), LAST.fetch_add(1, Relaxed))));
        let name = &home.0;
        let r = CreateAppContainerProfile(name.as_ptr(), name.as_ptr(), name.as_ptr(), null(), 0, &mut sid.0);
        if r < 0 { return Err(io::Error::from_raw_os_error(r)) }
        let caps = SECURITY_CAPABILITIES { AppContainerSid: sid.0, Capabilities: null_mut(), CapabilityCount: 0, Reserved: 0 };
        // Ayar listesi değerlerin kendisini değil yerlerini tutar
        let jobs = [job.as_raw_handle()];
        let mut t = Traits::new(6)?;
        // Pencere, ekran ve pano çağrıları süreç doğarken kapanır: kapta sonradan kapatmaya izin verilmiyor
        let shut = 1u64 << 28; // PROCESS_CREATION_MITIGATION_POLICY_WIN32K_SYSTEM_CALL_DISABLE_ALWAYS_ON
        t.put(PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, &shut)?;
        t.put(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &caps)?;
        t.put(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, pass.as_slice())?;
        t.put(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
        t.put(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &1u32)?; // PROCESS_CREATION_CHILD_PROCESS_RESTRICTED
        // "Bütün uygulama kapları"na açık olanlar da kapanır (LPAC): kullanıcının kayıt defteri, yazıcılar …
        t.put(PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY, &1u32)?; // PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT
        let mut si: STARTUPINFOEXW = zeroed();
        si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES | STARTF_FORCEOFFFEEDBACK;
        (si.StartupInfo.hStdInput, si.StartupInfo.hStdOutput) = (pass[0], pass[1]);
        si.StartupInfo.hStdError = pass.get(2).copied().unwrap_or(null_mut());
        si.lpAttributeList = t.list();
        let mut pi: PROCESS_INFORMATION = zeroed();
        // Konsolsuz: gizli de olsa konsol ikinci bir süreç (conhost) ister, kutu onu açtırmaz ve süreç doğarken ölürdü
        let flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | DETACHED_PROCESS;
        ok(CreateProcessW(wide(&exe).as_ptr(), line.as_mut_ptr(), null(), null(), 1, flags, block.as_ptr().cast(), wide(&system).as_ptr(), &si.StartupInfo, &mut pi))?;
        drop(OwnedHandle::from_raw_handle(pi.hThread));
        Ok((Kid { id: pi.dwProcessId, process: OwnedHandle::from_raw_handle(pi.hProcess), _job: job, _home: home }, in_w.into(), out_r.into()))
    }
}

/// (süreç, onu başlatan)
pub fn table() -> Vec<(u32, u32)> {
    let mut l = vec![];
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if s == INVALID_HANDLE_VALUE { return l }
        let s = OwnedHandle::from_raw_handle(s);
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(s.as_raw_handle(), &mut e);
        while more != 0 {
            l.push((e.th32ProcessID, e.th32ParentProcessID));
            more = Process32NextW(s.as_raw_handle(), &mut e);
        }
    }
    l
}
/// Sürecin kendine ait belleği (bayt)
pub fn memory(id: u32) -> u64 {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if p.is_null() { return 0 }
        let p = OwnedHandle::from_raw_handle(p);
        let mut m: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        let n = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        m.cb = n;
        if K32GetProcessMemoryInfo(p.as_raw_handle(), (&raw mut m).cast(), n) == 0 { 0 } else { m.PrivateUsage as u64 }
    }
}

/// Windows'un yığını boşalan yeri kendiliğinden bırakmaz: sayfa açılırken gereken bellek, sekme arkada dururken de tutulurdu
pub fn trim() {
    #[repr(C)]
    struct Ask { version: u32, flags: u32 }
    let a = Ask { version: 1, flags: 0 };
    // HeapOptimizeResources: önbelleğe alınmış boş parçalar bütün yığınlarda geri verilir
    unsafe {
        HeapSetInformation(null_mut(), 3, (&raw const a).cast(), size_of::<Ask>());
        HeapCompact(GetProcessHeap(), 0);
    }
}

pub fn tidy() {
    // Çöken sayfa hata penceresi açmaz
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX); }
}

pub fn pipes() -> Option<(File, File)> {
    unsafe {
        let (r, w) = (GetStdHandle(STD_INPUT_HANDLE), GetStdHandle(STD_OUTPUT_HANDLE));
        if [r, w].iter().any(|h| h.is_null() || *h == INVALID_HANDLE_VALUE) { return None }
        SetStdHandle(STD_INPUT_HANDLE, null_mut());
        SetStdHandle(STD_OUTPUT_HANDLE, null_mut());
        Some((File::from_raw_handle(r), File::from_raw_handle(w)))
    }
}
pub fn quit(code: i32) -> ! { unsafe { TerminateProcess(GetCurrentProcess(), code as u32) }; std::process::abort() }

pub fn lock() -> Result<(), String> {
    let say = |e: io::Error| e.to_string();
    unsafe {
        let mut t: HANDLE = null_mut();
        ok(OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)).map_err(say)?;
        let t = OwnedHandle::from_raw_handle(t);
        let (mut boxed, mut n) = (0u32, 0);
        ok(GetTokenInformation(t.as_raw_handle(), TokenIsAppContainer, (&raw mut boxed).cast(), 4, &mut n)).map_err(say)?;
        if boxed == 0 { return Err("süreç kapta doğmamış".into()) }
        let mut caps = [0usize; 512];
        ok(GetTokenInformation(t.as_raw_handle(), TokenCapabilities, caps.as_mut_ptr().cast(), size_of_val(&caps) as u32, &mut n)).map_err(say)?;
        if (*(caps.as_ptr() as *const TOKEN_GROUPS)).GroupCount != 0 { return Err("kabın yetkileri var".into()) }
        // Pencere, ekran ve pano çağrılarının hiçbiri çekirdeğe ulaşmaz (`open`)
        let mut gui: PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY = zeroed();
        ok(GetProcessMitigationPolicy(GetCurrentProcess(), ProcessSystemCallDisablePolicy, (&raw mut gui).cast(), size_of_val(&gui))).map_err(|e| format!("win32k: {e}"))?;
        if gui.Anonymous.Flags & 1 == 0 { return Err("pencere çağrıları açık".into()) } // DisallowWin32kSystemCalls
        // Kitaplıklar yalnızca sistem klasöründen yüklenir, tuş dinleyicileri sürece giremez
        let mut images: PROCESS_MITIGATION_IMAGE_LOAD_POLICY = zeroed();
        images.Anonymous.Flags = 0b111; // NoRemoteImages, NoLowMandatoryLabelImages, PreferSystem32Images
        ok(SetProcessMitigationPolicy(ProcessImageLoadPolicy, (&raw const images).cast(), size_of_val(&images))).map_err(|e| format!("kitaplıklar: {e}"))?;
        let mut hooks: PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY = zeroed();
        hooks.Anonymous.Flags = 1; // DisableExtensionPoints
        ok(SetProcessMitigationPolicy(ProcessExtensionPointDisablePolicy, (&raw const hooks).cast(), size_of_val(&hooks))).map_err(|e| format!("dinleyiciler: {e}"))
    }
}

pub fn leaks(own: &[PathBuf]) -> Vec<&'static str> {
    use std::{fs, net, process::Command};
    let mut l = vec![];
    let mut on = |name, out: bool| if out { l.push(name) };
    // Yazabildiyse izini siler
    let write = |d: &PathBuf| { let p = d.join("kizil-kutu"); let done = fs::write(&p, b"x").is_ok(); let _ = fs::remove_file(p); done };
    let local = net::Ipv4Addr::LOCALHOST;
    on("dosya okuma", std::env::current_exe().is_ok_and(|p| p.parent().is_some_and(|d| fs::read_dir(d).is_ok())));
    on("klasör okuma", own.iter().any(|d| fs::read_dir(d).is_ok()));
    // Süreç kendi geçici klasörünü kabın içinde görür; orası kutuyla birlikte silinir
    on("dosya yazma", own.iter().any(write));
    // Ağ kitaplığı hiç açılamıyorsa standart kitaplık panikler: ağ yok demektir
    on("ağ", std::panic::catch_unwind(|| net::UdpSocket::bind((local, 0)).is_ok_and(|s| s.send_to(b"x", (local, 9)).is_ok()) || net::TcpListener::bind((local, 0)).is_ok()).unwrap_or(false));
    on("program açma", Command::new(r"C:\Windows\System32\cmd.exe").args(["/c", "exit"]).spawn().is_ok());
    unsafe {
        let parent = std::env::var(PARENT).ok().and_then(|p| p.parse().ok()).unwrap_or(std::process::id());
        let reach = |what| { let h = OpenProcess(what, 0, parent); !h.is_null() && { drop(OwnedHandle::from_raw_handle(h)); true } };
        on("öteki süreçler", reach(PROCESS_QUERY_LIMITED_INFORMATION));
        on("bellek okuma", reach(PROCESS_VM_READ));
        on("kayıt defteri", { let mut k = null_mut(); let r = RegOpenKeyExW(HKEY_CURRENT_USER, wide("Software").as_ptr(), 0, KEY_READ, &mut k) == 0; if r { RegCloseKey(k); } r });
        // Pencere kitaplıkları elle yüklenir: kutuda yüklenememeleri beklenir (gec.rs)
        let (user, gdi) = (LoadLibraryW(wide("user32.dll").as_ptr()), LoadLibraryW(wide("gdi32.dll").as_ptr()));
        macro_rules! find { ($m:expr, $n:literal, $t:ty) => { (!$m.is_null()).then(|| GetProcAddress($m, $n.as_ptr().cast())).flatten().map(|f| std::mem::transmute::<_, $t>(f)) }; }
        type P = *mut std::ffi::c_void;
        on("pano", match (find!(user, c"OpenClipboard", extern "system" fn(P) -> i32), find!(user, c"CloseClipboard", extern "system" fn() -> i32)) {
            (Some(open), Some(close)) => open(null_mut()) != 0 && { close(); true },
            _ => false,
        });
        on("ekran", {
            match (find!(user, c"GetDC", extern "system" fn(P) -> P), find!(gdi, c"CreateCompatibleDC", extern "system" fn(P) -> P), find!(gdi, c"CreateCompatibleBitmap", extern "system" fn(P, i32, i32) -> P),
                find!(gdi, c"SelectObject", extern "system" fn(P, P) -> P), find!(gdi, c"BitBlt", extern "system" fn(P, i32, i32, i32, i32, P, i32, i32, u32) -> i32)) {
                (Some(get), Some(copy), Some(paper), Some(pick), Some(blt)) => {
                    let d = get(null_mut());
                    !d.is_null() && { let (m, b) = (copy(d), paper(d, 1, 1)); pick(m, b); blt(m, 0, 0, 1, 1, d, 0, 0, SRCCOPY) != 0 }
                }
                _ => false,
            }
        });
    }
    l
}
