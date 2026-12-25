// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
include!("kutu/gec.rs");
fn main() {
    println!("cargo:rerun-if-changed=kutu/gec.rs");
    lazy("cargo:rustc-link-arg");
    println!("cargo:rerun-if-changed=assets");
    // Ses kitaplığı macOS 14.2'de gelen işlevlerin de adını taşır. Zayıf bağlanmazsa program eski macOS'ta hiç açılmaz
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") { println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio") }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico").set("ProductName", "Kizil").set("FileDescription", concat!("Kizil V.", env!("CARGO_PKG_VERSION")));
        if let Err(e) = r.compile() {
            println!("cargo:warning=simge eklenemedi: {e}");
        }
    }
}
