// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro

/// Windows: pencere ve çizim kitaplıkları program açılınca değil ilk kullanıldığında yüklenir. Kutudaki süreç onları hiç
/// yüklemez: yüklense çekirdeğin pencere çağrıları kapatılamazdı (kutu/src/windows.rs, `lock`), bellek de boşa giderdi
fn lazy(key: &str) {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") { return }
    for d in "user32 gdi32 shell32 ole32 oleaut32 comctl32 comdlg32 uxtheme dwmapi imm32 winmm d3d9 d3d11 d3d12 dxgi opengl32 shlwapi shcore setupapi avrt propsys version msimg32 mmdevapi".split(' ') {
        println!("{key}=/DELAYLOAD:{d}.dll");
    }
    println!("{key}=delayimp.lib");
    // Listedekilerden kullanılmayan için uyarı vermesin
    println!("{key}=/IGNORE:4199");
}
