// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import os
import UIKit

/// Sorun kaydı: açılmayan sitenin nedeni telefonda kalan bir dosyaya yazılır. Kapalı başlar, hiçbir yere kendiliğinden
/// gönderilmez; kapatılınca silinir. Uygulama kapanırsa önceki kayıt da durur.
enum Kayit {
    private static let klasor = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
    private static let dosya = klasor.appendingPathComponent("kizil-kayit.txt")
    private static let onceki = klasor.appendingPathComponent("kizil-kayit-onceki.txt")
    private(set) static var acik = false
    private static let ilk = Date()

    static func basla() {
        if Store.shared.s.kayit != true { return }
        let fm = FileManager.default
        if fm.fileExists(atPath: dosya.path) {
            try? fm.removeItem(at: onceki)
            try? fm.moveItem(at: dosya, to: onceki)
        }
        ac()
    }
    static func sec(_ a: Bool) {
        Store.shared.s.kayit = a
        Store.shared.save()
        if a { return ac() }
        acik = false
        kizil_gunluk(false)
        _ = freopen("/dev/null", "w", stderr)
        dosyalar.forEach { try? FileManager.default.removeItem(at: $0) }
    }
    static var dosyalar: [URL] { return [dosya, onceki].filter { FileManager.default.fileExists(atPath: $0.path) } }

    /// Motorun günlüğü stderr'e yazar; dosyaya yönlendirilir
    private static func ac() {
        guard freopen(dosya.path, "w", stderr) != nil else { return }
        setvbuf(stderr, nil, _IOLBF, 0)
        acik = true
        kizil_gunluk(true)
        var u = utsname()
        uname(&u)
        let model = withUnsafeBytes(of: &u.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        let v = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
        yaz("Kizil \(v), iOS \(UIDevice.current.systemVersion), \(model), bellek \(ProcessInfo.processInfo.physicalMemory >> 20) MB")
    }
    static func yaz(_ s: String) {
        if !acik { return }
        var bos = ""
        if #available(iOS 13.0, *) { bos = " [\(os_proc_available_memory() >> 20) MB boş]" }
        fputs(String(format: "%.1f ", Date().timeIntervalSince(ilk)) + s + bos + "\n", stderr)
    }
}
