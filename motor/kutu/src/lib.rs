// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sayfa kutusu. Web sayfası ayrı bir süreçte işlenir; bu kitaplık o süreci dosyalara, ağa, ekrana ve öteki süreçlere
//! kapatır. Sayfa betik motorunda bir açık bulsa bile dışarıya yalnızca pencereyle konuştuğu iki borudan ulaşabilir;
//! borudan geleni de pencere denetler (src/uzak.rs).
//! Kutunun istediği `unsafe` satırlar bütün programda yalnızca buradadır (V8 köprüsününkiler `ates` içinde).
use std::{path::Path, sync::Arc};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod os;
#[cfg(not(target_os = "linux"))]
mod os {
    pub fn tidy() {}
    pub fn pipes() -> Option<(std::fs::File, std::fs::File)> { None }
    pub fn quit(code: i32) -> ! { std::process::exit(code) }
    pub fn lock() -> Result<(), String> { Err("bu işletim sisteminde henüz yok".into()) }
    pub fn leaks() -> Vec<&'static str> { vec![] }
}

/// Pencereyle konuşulan borular. Ölçünlü giriş ve çıkış boşa bağlanır: kitaplıkların yazacağı şeyler ileti sanılmaz
pub fn pipes() -> Option<(std::fs::File, std::fs::File)> { os::pipes() }

/// Süreci hiçbir temizlik yapmadan bitirir
pub fn quit(code: i32) -> ! { os::quit(code) }

/// Kutuya girecek sürecin ilk işi: pencereden kalmış açık dosya ve bağlantıları bırakır.
/// Süreç daha hiçbir dosya açmamışken çağrılmalıdır
pub fn tidy() { os::tidy() }

/// Süreci kapatır; geri dönüşü yoktur, sonradan açılan iş parçacıkları da kapalı doğar
pub fn lock() -> Result<(), String> { os::lock() }

/// Kapanan süreç dışarı çıkmayı dener; başarabildikleri döner. Boş değilse kutuya güvenilmez
pub fn leaks() -> Vec<&'static str> { os::leaks() }

struct Map(memmap2::Mmap);
impl AsRef<[u8]> for Map { fn as_ref(&self) -> &[u8] { &self.0 } }

/// Dosyayı belleğe eşler. Aynı yazı tipini kullanan bütün süreçler tek kopyayı paylaşır; kapanan süreç de okuyabilir
pub fn map(p: &Path) -> Option<Arc<dyn AsRef<[u8]> + Send + Sync>> {
    let f = std::fs::File::open(p).ok()?;
    // Dosya bu sırada kısaltılırsa okuyan sürecin sekmesi kapanır, pencere etkilenmez
    Some(Arc::new(Map(unsafe { memmap2::Mmap::map(&f) }.ok()?)))
}
