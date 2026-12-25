// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! KızılFire'ın iOS uygulamasına gömülen hâli. Motorun dosyaları `motor/src` içindekilerin aynısıdır; burada yalnızca
//! masaüstüne özgü parçaların (pencere, şifre kasası, sistem motoru) yerini tutanlar ve Swift'e açılan arayüz vardır.
//! iOS çalışırken makine kodu üretmeye izin vermez: betikleri her sitede Boa yorumlar.
#![deny(unsafe_code)]
// Motorun masaüstünde kullanılan ama burada gerekmeyen parçaları
#![allow(dead_code)]

#[path = "../../../motor/src/ads.rs"]
mod ads;
#[path = "../../../motor/src/canvas.rs"]
mod canvas;
#[path = "../../../motor/src/cerceve.rs"]
mod cerceve;
#[path = "../../../motor/src/css.rs"]
mod css;
#[path = "../../../motor/src/dom.rs"]
mod dom;
#[path = "../../../motor/src/film.rs"]
mod film;
#[path = "../../../motor/src/hatir.rs"]
mod hatir;
#[path = "../../../motor/src/html.rs"]
mod html;
#[path = "../../../motor/src/layout.rs"]
mod layout;
#[path = "../../../motor/src/mp4.rs"]
mod mp4;
#[path = "../../../motor/src/net.rs"]
mod net;
#[path = "../../../motor/src/page.rs"]
mod page;
#[path = "../../../motor/src/paint.rs"]
mod paint;
#[path = "../../../motor/src/siteler.rs"]
mod siteler;
#[path = "../../../motor/src/sound.rs"]
mod sound;
#[path = "../../../motor/src/style.rs"]
mod style;
#[path = "../../../motor/src/svg.rs"]
mod svg;
#[path = "../../../motor/src/tel.rs"]
mod tel;
#[path = "../../../motor/src/text.rs"]
mod text;
#[path = "../../../motor/src/uzak.rs"]
mod uzak;

mod kapi;
mod sekme;

pub const VERSION: &str = concat!("Kizil V.", env!("CARGO_PKG_VERSION"));

/// Toplam bellek sayacı: betiklerin telefonu doldurmasını önler
#[global_allocator]
pub static MEM: cap::Cap<std::alloc::System> = cap::Cap::new(std::alloc::System, 2 << 30);

/// Sorun kaydı: ayarlardan açılır, denemede KIZIL_GUNLUK ile
pub static NOISY: std::sync::LazyLock<std::sync::atomic::AtomicBool> = std::sync::LazyLock::new(|| std::env::var_os("KIZIL_GUNLUK").is_some().into());
pub fn chatty() -> u8 { NOISY.load(std::sync::atomic::Ordering::Relaxed) as u8 }
pub fn noisy() -> bool { chatty() > 0 }

mod web {
    use url::Url;
    pub use crate::siteler::{sim, solid};
    /// V8 yok: hiçbir site "+Fire" değildir
    pub fn fire(_: &Url) -> bool { false }
}
mod store {
    use std::path::PathBuf;
    pub fn log(m: &str) { eprintln!("kizil: {m}") }
    /// iOS'ta uygulamanın bütün dosyaları kendi klasöründedir
    pub fn home() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default() }
    pub fn data() -> PathBuf { home().join("Library/Application Support") }
    pub fn downloads() -> PathBuf { home() }
}
mod vault {
    /// Kayıtlı şifreler iOS sürümünde yok; motorun beklediği tür
    pub struct Login { pub host: String, pub https: bool, pub user: String, pub pass: String }
    pub fn host(_: &str) -> Option<String> { None }
}
