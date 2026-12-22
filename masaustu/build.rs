// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=ui");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/icon.ico").set("ProductName", "Kızıl").set("FileDescription", concat!("Kizil V.", env!("CARGO_PKG_VERSION")));
        if let Err(e) = r.compile() {
            println!("cargo:warning=simge eklenemedi: {e}");
        }
    }
}
