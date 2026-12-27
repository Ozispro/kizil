// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import AVFoundation
import UIKit

final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?
    private let browser = Tarayici()

    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        Kayit.basla()
        // KızılFire'ın videoları telefon sessizdeyken de duyulur; ses ancak bir şey çalınca açılır
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
        UINavigationBar.appearance().barStyle = .black
        UINavigationBar.appearance().barTintColor = Renk.bar
        UINavigationBar.appearance().tintColor = Renk.vurgu
        let w = UIWindow(frame: UIScreen.main.bounds)
        w.tintColor = Renk.vurgu
        w.backgroundColor = Renk.arka
        w.rootViewController = browser
        w.makeKeyAndVisible()
        if #available(iOS 13.0, *) { w.overrideUserInterfaceStyle = .dark }
        window = w
        Engelleyici.shared.start()
        // Deneme: simctl launch … -ac https://ornek.com. Telefonda dışarıdan verilemez
        if let u = UserDefaults.standard.string(forKey: "ac").flatMap(URL.init(string:)) { browser.newTab(u) }
        // Deneme: -goster menu, ydkos ya da ayarlar o ekranı açar
        if let g = UserDefaults.standard.string(forKey: "goster") { DispatchQueue.main.asyncAfter(deadline: .now() + 12) { self.browser.goster(g) } }
        return true
    }

    /// kizil://https://ornek.com biçimindeki bağlantılar
    func application(_ app: UIApplication, open url: URL, options: [UIApplication.OpenURLOptionsKey: Any] = [:]) -> Bool {
        var s = url.absoluteString
        if s.hasPrefix("kizil://") { s = String(s.dropFirst(8)) }
        guard let u = URL(string: s), let scheme = u.scheme, scheme == "http" || scheme == "https" else { return false }
        browser.newTab(u)
        return true
    }

    func applicationDidEnterBackground(_ application: UIApplication) {
        Store.shared.flush()
        kizil_sakla()
    }
    func applicationDidReceiveMemoryWarning(_ application: UIApplication) { browser.trim(keep: 0) }
}
