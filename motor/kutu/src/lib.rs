// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sayfa kutusu. Web sayfası ayrı bir süreçte işlenir; bu kitaplık o süreci dosyalara, ağa, ekrana ve öteki süreçlere
//! kapatır. Sayfa betik motorunda bir açık bulsa bile dışarıya yalnızca pencereyle konuştuğu iki borudan ulaşabilir;
//! borudan geleni de pencere denetler (src/uzak.rs).
//! Kutunun istediği `unsafe` satırlar bütün programda yalnızca buradadır (V8 köprüsününkiler `ates` içinde).
//!
//! Linux'ta (seccomp) ve macOS'ta (Seatbelt) süreç hazırlanır, sonra `lock` ile kendini kapatır. Windows'ta kapalı doğar
//! (AppContainer); `lock` öyle doğduğunu denetler.
use std::{ffi::OsString, fs::File, io, path::PathBuf, sync::Arc};

#[cfg(unix)]
mod unix;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod os;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod os {
    use super::*;
    pub struct Kid;
    impl Kid { pub fn lend(&self, p: &str) -> String { p.into() } pub fn id(&self) -> u32 { 0 } pub fn stop(&mut self) {} pub fn end(&mut self) {} }
    pub fn map(_: &str) -> Option<crate::Bytes> { None }
    pub fn open(_: &[&str], _: &[(&str, OsString)], _: bool) -> io::Result<(Kid, File, File)> { Err(io::ErrorKind::Unsupported.into()) }
    pub fn tidy() {}
    pub fn pipes() -> Option<(File, File)> { None }
    pub fn quit(code: i32) -> ! { std::process::exit(code) }
    pub fn lock() -> Result<(), String> { Err("bu işletim sisteminde yok".into()) }
    pub fn leaks(_: &[PathBuf]) -> Vec<&'static str> { vec![] }
}

/// Belleğe eşlenmiş dosya
pub type Bytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// Baytlarını kopyalamadan kullanan yazı tipi: aynı dosyanın bütün kesimleri ve süreçleri tek kopyayı paylaşır
pub struct Type { font: ab_glyph::FontRef<'static>, data: Bytes }
impl Type {
    pub fn new(data: Bytes, index: u32) -> Option<Self> {
        let b: &[u8] = (*data).as_ref();
        // Güvenli: `data` yazı tipiyle birlikte tutulur ve ondan sonra bırakılır, içeriği de değişmez (`Bytes` ya eşlenmiş salt okunur
        // dosya ya da kimsenin değiştiremediği ortak bellektir). Dışarıya 'static ömür verilmez
        let b: &'static [u8] = unsafe { std::slice::from_raw_parts(b.as_ptr(), b.len()) };
        Some(Self { font: ab_glyph::FontRef::try_from_slice_and_index(b, index).ok()?, data })
    }
    pub fn font(&self) -> &ab_glyph::FontRef<'_> { &self.font }
    pub fn data(&self) -> &[u8] { (*self.data).as_ref() }
    /// Değişken yazı tipinin eksenini ayarlar
    pub fn set(&mut self, axis: &[u8; 4], v: f32) -> bool { ab_glyph::VariableFont::set_variation(&mut self.font, axis, v) }
}

/// Kutudaki süreç
pub struct Kid(os::Kid);
impl Kid {
    /// Çalışan programı `args` ile ikinci kez, kutuda başlatır: (süreç, ona yazılan, ondan okunan).
    /// Ortamında yalnızca `env` bulunur; `loud`: hata çıktısı pencereninkine karışır
    pub fn open(args: &[&str], env: &[(&str, OsString)], loud: bool) -> io::Result<(Kid, File, File)> { os::open(args, env, loud).map(|(k, w, r)| (Kid(k), w, r)) }
    /// Dosyayı kutuya yalnızca okunur olarak verir; kutu, dönen adı `map` ile açar
    pub fn lend(&self, path: &str) -> String { self.0.lend(path) }
    /// Süreç kapandıysa neyle kapandığı
    #[cfg(windows)]
    pub fn code(&self) -> Option<u32> { self.0.code() }
    /// Sürecin numarası
    pub fn id(&self) -> u32 { self.0.id() }
    /// Süreci bitirir, bittiğini beklemez
    pub fn stop(&mut self) { self.0.stop() }
    /// Süreci bitirir ve ondan kalanları toplar
    pub fn end(&mut self) { self.0.end() }
}

/// Kutudaki süreçte: pencereyle konuşulan borular (okunan, yazılan). Ölçünlü giriş ve çıkış boşa bağlanır:
/// kitaplıkların yazacağı şeyler ileti sanılmaz
pub fn pipes() -> Option<(File, File)> { os::pipes() }

/// Süreci hiçbir temizlik yapmadan bitirir
pub fn quit(code: i32) -> ! { os::quit(code) }

/// Kutuya girecek sürecin ilk işi: pencereden kalmış açık dosya ve bağlantıları bırakır.
/// Süreç daha hiçbir dosya açmamışken çağrılmalıdır
pub fn tidy() { os::tidy() }

/// Belleği idareli kullanmaya ayarlar; sürecin ilk işlerindendir. Boşalan büyük parçalar hemen geri verilir,
/// her iş parçacığı kendi bellek havuzunu açmaz
pub fn thrift() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, 1 << 20);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 4 << 20);
    }
}
/// Boşalmış ama süreçte tutulan belleği bilgisayara geri verir
pub fn trim() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe { libc::malloc_trim(0); }
    #[cfg(windows)]
    os::trim();
}

/// Süreci kapatır; geri dönüşü yoktur, sonradan açılan iş parçacıkları da kapalı doğar
pub fn lock() -> Result<(), String> { os::lock() }

/// Kapanan süreç dışarı çıkmayı dener; başarabildikleri döner. Boş değilse kutuya güvenilmez.
/// `own`: kullanıcının klasörleri (kendi klasörü, tarayıcının verileri …)
pub fn leaks(own: &[PathBuf]) -> Vec<&'static str> { os::leaks(own) }

/// Dosyayı belleğe eşler. Aynı yazı tipini kullanan bütün süreçler tek kopyayı paylaşır; kapanan süreç de okuyabilir.
/// Kutuda `name`, pencerenin `lend` ile verdiği addır
pub fn map(name: &str) -> Option<Bytes> { os::map(name) }

/// Windows: ses kitaplığı ve COM ilk sesten sonra program kapanana dek yüklü kalır. cpal aygıt listesini bütün iş parçacıkları için
/// bir kez kurar; onu kuran ses iş parçacığı bitince COM, sonradan yüklenen mmdevapi.dll'i (gec.rs) boşaltıyor, ikinci seste program çöküyordu
pub fn hold_sound() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" { fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void; }
        #[link(name = "ole32")]
        unsafe extern "system" { fn CoIncrementMTAUsage(cookie: *mut usize) -> i32; }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            LoadLibraryW("mmdevapi.dll\0".encode_utf16().collect::<Vec<_>>().as_ptr());
            CoIncrementMTAUsage(&mut 0);
        });
    }
}

/// Yalnızca bu sürecin kendine ait belleği (bayt)
pub fn own() -> u64 { os_memory(std::process::id()) }
/// Bu programın ve başlattığı bütün süreçlerin kendilerine ait belleği (bayt): (süreç, bellek). İlk sırada programın kendisi durur
pub fn family() -> Vec<(u32, u64)> {
    let (all, me) = (os_table(), std::process::id());
    let mut l = vec![me];
    let mut i = 0;
    while let Some(p) = l.get(i).copied() {
        l.extend(all.iter().filter(|x| x.1 == p && x.0 != p && !l.contains(&x.0)).map(|x| x.0).collect::<Vec<_>>());
        i += 1;
    }
    l.into_iter().map(|p| (p, os_memory(p))).collect()
}
#[cfg(windows)]
use os::{memory as os_memory, table as os_table};
/// (süreç, onu başlatan)
#[cfg(not(windows))]
fn os_table() -> Vec<(u32, u32)> {
    let dirs = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    dirs.filter_map(|d| {
        let id = d.file_name().to_str()?.parse().ok()?;
        // Adın içinde boşluk ve ayraç olabilir: "12 (ad) S 7 …"
        let t = std::fs::read_to_string(d.path().join("stat")).ok()?;
        Some((id, t.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()?))
    }).collect()
}
/// Süreçler arasında paylaşılan program dosyaları sayılmaz, yoksa her sekmede yeniden sayılırlardı
#[cfg(not(windows))]
fn os_memory(id: u32) -> u64 {
    let t = std::fs::read_to_string(format!("/proc/{id}/status")).unwrap_or_default();
    let kb = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()).unwrap_or(0);
    (kb("RssAnon:") + kb("RssShmem:")) << 10
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod family_tests {
    #[test]
    fn counts_children() {
        let mut c = std::process::Command::new(if cfg!(windows) { "ping" } else { "sleep" }).args(if cfg!(windows) { &["-n", "20", "127.0.0.1"][..] } else { &["20"] }).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let l = super::family();
        assert!(l[0].0 == std::process::id() && l[0].1 > 100 << 10, "{l:?}");
        assert!(l.iter().any(|x| x.0 == c.id() && x.1 > 0), "{l:?}");
        c.kill().unwrap();
        c.wait().unwrap();
    }
}
