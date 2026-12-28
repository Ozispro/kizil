// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! YDKOS'un kapalı lisanslı modeli. Programın parçası değildir: YDKOS ilk açıldığında sürümün dosyalarından ayrı bir veri
//! dosyası olarak iner, SHA-256'sı denetlenir ve veri klasöründe durur. İnmezse 0.4.7'nin açık modeli (`ara::NET`) çalışır.
//! Lisans: `ara/TELIF.md`
use crate::net::{Kind, Net, Req};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

const FROM: &str = "https://github.com/Ozispro/kizil/releases/download/v0.5.0/YDKOS.model";
const SHA: &str = "f2e9bb98228aa426810a908c078a0c68ef6d7cd3a78cd723287e8d6a05960c4a";
const MOST: u64 = 4 << 20;

static GOT: OnceLock<Vec<u8>> = OnceLock::new();
static BUSY: AtomicBool = AtomicBool::new(false);

/// İnmişse kapalı model
pub fn get() -> Option<&'static [u8]> { GOT.get().map(|v| &v[..]) }
/// Kutudaki süreçte: dosyayı pencere verir
pub fn set(d: Vec<u8>) { let _ = GOT.set(d); }
/// Kullanılacak ağ
pub fn net() -> &'static [u8] { get().unwrap_or(ara::NET) }

/// Dosyanın başında telif bildirimi, sıfır baytından sonra ağ vardır
fn open(d: &[u8], sha: &str) -> Option<Vec<u8>> {
    let sum: String = ring::digest::digest(&ring::digest::SHA256, d).as_ref().iter().map(|b| format!("{b:02x}")).collect();
    if sum != sha { return None }
    let at = d.iter().position(|&b| b == 0)?;
    Some(d[at + 1..].to_vec())
}
/// YDKOS açıkken çağrılır: model klasördeyse okunur, değilse arka planda iner
pub fn want(rt: &tokio::runtime::Handle, net: Arc<Net>) {
    if GOT.get().is_some() || BUSY.swap(true, Relaxed) { return }
    rt.spawn(async move {
        if let Err(e) = fetch(&net).await { crate::store::log(&format!("YDKOS modeli inmedi, açık model kullanılıyor: {e}")) }
        BUSY.store(false, Relaxed);
    });
}
async fn fetch(net: &Net) -> Result<(), String> {
    let file = crate::store::data().join("ydkos.model");
    let read = |p: &std::path::Path| std::fs::read(p).ok().and_then(|d| open(&d, SHA));
    if let Some(m) = read(&file) { let _ = GOT.set(m); return Ok(()) }
    let part = file.with_extension("inen");
    // Fetch türü çerez göndermez
    let from = Req::new(url::Url::parse(FROM).map_err(|e| e.to_string())?, Kind::Fetch, None);
    let got = tokio::time::timeout(std::time::Duration::from_secs(300), net.save(from, &part, |n, _| n <= MOST)).await.unwrap_or_else(|_| Err("çok uzun sürdü".into()));
    let m = got.and_then(|_| read(&part).ok_or_else(|| "dosya doğrulanamadı".to_string()));
    let end = match m {
        Ok(m) => { let _ = GOT.set(m); std::fs::rename(&part, &file).map_err(|e| e.to_string()) }
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&part);
    end
}

#[cfg(test)]
mod tests {
    /// Yalnızca doğrulanan dosya açılır; başındaki bildirim ağa karışmaz
    #[test]
    fn opens_only_the_real_file() {
        let d = b"YDKOS\nCopyright (C) 2026 Ozispro\n\0\x04\x00ag";
        let sha: String = ring::digest::digest(&ring::digest::SHA256, d).as_ref().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(super::open(d, &sha).as_deref(), Some(&b"\x04\x00ag"[..]));
        assert_eq!(super::open(&d[1..], &sha), None);
        // Sürüme konacak dosya, programın beklediği dosyadır
        let real = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/ara/kapali/YDKOS.model")).unwrap();
        assert!(super::open(&real, super::SHA).is_some_and(|m| m.starts_with(&[4, 0, 6, 0])));
        assert!(super::SHA.len() == 64 && super::get().is_none() && super::net() == ara::NET);
    }
}
