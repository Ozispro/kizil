// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import UIKit

/// Yer imi, geçmiş kaydı
struct Site: Codable, Equatable {
    var title: String
    var url: String
    var time: Double = 0
}

struct SavedTab: Codable {
    var title: String
    var url: String
}

struct SavedState: Codable {
    var tabs: [SavedTab] = []
    var active = 0
    var marks: [Site] = [
        Site(title: "YouTube", url: "https://m.youtube.com/"),
        Site(title: "GitHub", url: "https://github.com/"),
        Site(title: "Vikipedi", url: "https://tr.wikipedia.org/"),
        Site(title: "Haritalar", url: "https://www.google.com/maps"),
    ]
    var history: [Site] = []
    var engine = "Google"
    var block = true
    var off: [String] = []
    var httpsFirst = true
    var desktop = false
    // Sonradan eklenenler isteğe bağlı olmalı: yoksa eski sürümün kayıtları okunamaz
    /// "fire", "webkit" ya da boş (otomatik)
    var motor: String?
    /// Motoru seçilmiş siteler: WebKit mi?
    var motorlar: [String: Bool]?
    /// Seçimlerin nasıl yazıldığı
    var motorSurum: String?
    /// Sorun kaydı tutulsun mu?
    var kayit: Bool?
    /// YDKOS'un hedefi: 30, 45 ya da 60 kare; boşsa kapalı
    var kare: Int?
    /// Büyük gösterilen videoda yapay zekâyla kalite yükseltme ve videonun üstündeki istatistikler
    var kalite: Bool?
    var pano: Bool?
    /// Şifreli DNS; boşsa kapalı, telefonun kendi DNS'i kullanılır
    var dns: Bool?
    /// Vurgu rengi (0xRRGGBB); boşsa Kızıl'ın rengi
    var renk: Int?
}

final class Store {
    static let shared = Store()
    var s: SavedState
    private let file: URL
    private var pending = false

    private init() {
        let fm = FileManager.default
        let dir = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true, attributes: nil)
        file = dir.appendingPathComponent("durum.json")
        if let d = try? Data(contentsOf: file), let v = try? JSONDecoder().decode(SavedState.self, from: d) {
            s = v
        } else {
            s = SavedState()
        }
        // 0.4'te siteler kendiliğinden WebKit'e geçip öyle hatırlanıyordu: o kayıtlar bir kez silinir.
        // Artık yalnızca kullanıcının seçtikleri yazılır, onlar yeni sürümde de kalır
        if s.motorSurum != "secim" { (s.motorSurum, s.motorlar) = ("secim", nil) }
    }

    /// Art arda gelen değişiklikleri tek yazmada toplar
    func save() {
        if pending { return }
        pending = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.flush() }
    }

    func flush() {
        pending = false
        if let d = try? JSONEncoder().encode(s) {
            try? d.write(to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        }
    }

    func visit(_ title: String, _ url: String) {
        s.history.removeAll { $0.url == url }
        s.history.insert(Site(title: title.isEmpty ? url : title, url: url, time: Date().timeIntervalSince1970), at: 0)
        if s.history.count > 2000 { s.history.removeLast(s.history.count - 2000) }
        save()
    }
}

enum Address {
    static let engines: [(String, String)] = [
        ("Google", "https://www.google.com/search?q="),
        ("DuckDuckGo", "https://duckduckgo.com/?q="),
        ("Yandex", "https://yandex.com.tr/search/?text="),
        ("Bing", "https://www.bing.com/search?q="),
        ("Brave", "https://search.brave.com/search?q="),
    ]
    static let trackers: Set<String> = [
        "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "utm_id", "utm_name", "utm_social", "fbclid", "gclid", "gbraid", "wbraid", "dclid",
        "msclkid", "yclid", "twclid", "ttclid", "igshid", "igsh", "mc_eid", "_openstat", "srsltid",
    ]

    /// Yazılanı adrese ya da aramaya çevirir
    static func resolve(_ text: String) -> URL? {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if t.isEmpty { return nil }
        let low = t.lowercased()
        if low.hasPrefix("http://") || low.hasPrefix("https://"), let u = URL(string: t) { return u }
        let host = t.split(whereSeparator: { "/?#".contains($0) }).first.map(String.init) ?? ""
        let name = host.split(separator: ":").first.map(String.init) ?? ""
        let parts = name.split(separator: ".", omittingEmptySubsequences: false)
        if !t.contains(" "), let last = parts.last {
            let ip = parts.count == 4 && parts.allSatisfy { UInt8($0) != nil }
            if ip || name == "localhost" { return URL(string: "http://" + t) }
            if parts.count > 1, last.count >= 2, !parts.contains(""), last.rangeOfCharacter(from: .decimalDigits) == nil, let u = URL(string: "https://" + t) { return u }
        }
        var ok = CharacterSet.alphanumerics
        ok.insert(charactersIn: "-._~")
        let base = engines.first { $0.0 == Store.shared.s.engine }?.1 ?? engines[0].1
        return URL(string: base + (t.addingPercentEncoding(withAllowedCharacters: ok) ?? ""))
    }

    static func host(_ url: URL?) -> String {
        var h = (url?.host ?? "").lowercased()
        if h.hasPrefix("www.") { h = String(h.dropFirst(4)) }
        return h
    }

    /// Takip parametrelerini çıkarır; değişiklik yoksa nil
    static func clean(_ url: URL) -> URL? {
        guard var c = URLComponents(url: url, resolvingAgainstBaseURL: false), let q = c.percentEncodedQuery else { return nil }
        let all = q.components(separatedBy: "&")
        let keep = all.filter { !trackers.contains(($0.components(separatedBy: "=").first ?? "").lowercased()) }
        if keep.count == all.count { return nil }
        c.percentEncodedQuery = keep.isEmpty ? nil : keep.joined(separator: "&")
        return c.url
    }

    /// Paylaşılacak adres: kimin nereden geldiğini izleyen, siteye özgü ekler de çıkar
    static func temiz(_ url: URL) -> URL {
        let u = clean(url) ?? url
        let h = host(u)
        let ekler: [(String, [String])] = [("youtube.com", ["si", "pp", "feature"]), ("youtu.be", ["si", "feature"]), ("spotify.com", ["si", "nd"]), ("x.com", ["s", "t"]), ("twitter.com", ["s", "t"]), ("tiktok.com", ["_r", "_t"])]
        guard let k = ekler.first(where: { h == $0.0 || h.hasSuffix("." + $0.0) })?.1, var c = URLComponents(url: u, resolvingAgainstBaseURL: false), let q = c.percentEncodedQuery else { return u }
        let kalan = q.components(separatedBy: "&").filter { !k.contains($0.components(separatedBy: "=").first ?? "") }
        c.percentEncodedQuery = kalan.isEmpty ? nil : kalan.joined(separator: "&")
        return c.url ?? u
    }

    /// Yerel ağ ve IP adreslerinde https zorlanmaz
    static func isLocal(_ url: URL) -> Bool {
        let h = url.host ?? ""
        return !h.contains(".") || h.hasSuffix(".local") || h.hasSuffix(".lan") || h.contains(":") || h.split(separator: ".").allSatisfy { UInt8($0) != nil }
    }
}
