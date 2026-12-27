// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import UIKit
import UniformTypeIdentifiers
import WebKit

final class Tab {
    var title: String
    var url: URL?
    let isPrivate: Bool
    /// Sayfayı açan motor: ikisinden en çok biri doludur
    var web: WKWebView?
    var fire: FireView?
    var seen = Date()
    var watch: [NSKeyValueObservation] = []
    /// https denemesi başarısız olursa dönülecek http adresi
    var plain: URL?
    /// WebKit'in eski kaldığı, bu yüzden KızılFire'a geçilen site; geri dönülüp döngüye girilmez
    var gecilen: String?
    /// Bu pencereyi açan sekme
    weak var acan: Tab?

    init(_ title: String, _ url: URL?, _ isPrivate: Bool) {
        self.title = title
        self.url = url
        self.isPrivate = isPrivate
    }

    var page: UIView? { return fire ?? web }
    var loading: Bool { return fire?.isLoading ?? web?.isLoading ?? false }
    var progress: CGFloat { return CGFloat(fire.map { Double($0.yuzde) } ?? web?.estimatedProgress ?? 0) }
    func reload() { if let f = fire { f.reload() } else { web?.reload() } }
    func stop() { if let f = fire { f.stopLoading() } else { web?.stopLoading() } }
    func back() { if let f = fire { f.goBack() } else { web?.goBack() } }
    func forward() { if let f = fire { f.goForward() } else { web?.goForward() } }
    /// Sayfayı bellekten atar; adres durur
    func drop() {
        watch = []
        web?.stopLoading()
        page?.removeFromSuperview()
        fire?.kapat()
        (web, fire) = (nil, nil)
    }
}

/// Sitelere gönderilen tarayıcı kimliği. WKWebView kendi başına "Safari" ve sürüm yazmaz;
/// birçok site bunu eski tarayıcı sanıp açılmıyordu.
enum Kimlik {
    static let surum = UIDevice.current.systemVersion.split(separator: ".").prefix(2).joined(separator: ".")
    static var ek: String {
        // iPad, iOS 13'ten beri kendini masaüstü Safari olarak tanıtır
        if #available(iOS 13.0, *), UIDevice.current.userInterfaceIdiom == .pad { return "Version/\(surum) Safari/605.1.15" }
        return "Version/\(surum) Mobile/15E148 Safari/604.1"
    }
    /// iOS 16.4'ten önce eksik olan web özelliklerini tamamlayan betik
    static let onarim: String? = {
        if #available(iOS 16.4, *) { return nil }
        return Bundle.main.url(forResource: "onarim", withExtension: "js").flatMap { try? String(contentsOf: $0, encoding: .utf8) }
    }()
}

typealias Secim = (String, UIAlertAction.Style, () -> Void)

final class Tarayici: UIViewController, UITextFieldDelegate, UICollectionViewDataSource, UICollectionViewDelegateFlowLayout, UITableViewDataSource, UITableViewDelegate, UIDocumentPickerDelegate, FireDelegate {
    private let store = Store.shared
    private var tabs: [Tab] = []
    private var current = 0
    private var httpOK = Set<String>()
    private let privateStore = WKWebsiteDataStore.nonPersistent()

    private let top = UIView(), field = UITextField(), box = UIView(), bottom = UIView(), progress = UIView()
    private let count = UILabel(), toast = UILabel()
    private var progressWidth: NSLayoutConstraint!
    private var back: Dugme!, forward: Dugme!, reload: Dugme!, shield: Dugme!
    private var start: UICollectionView!
    private let hints = UITableView()
    private var found: [Site] = []
    private var toastIs: (() -> Void)?, toastSon: DispatchWorkItem?

    private var aktif: Tab { return tabs[current] }
    override var preferredStatusBarStyle: UIStatusBarStyle { return .lightContent }

    // MARK: Kurulum

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Renk.bar
        tabs = store.s.tabs.map { Tab($0.title, URL(string: $0.url), false) }
        if tabs.isEmpty { tabs = [Tab("Hızlı erişim", nil, false)] }
        current = min(max(0, store.s.active), tabs.count - 1)
        kizil_dns(store.s.dns == true)
        video()
        build()
        Engelleyici.shared.ready = { [weak self] in self?.applyBlocker() }
        show(current, animated: false)
    }

    private func pin(_ v: UIView, _ c: [NSLayoutConstraint]) {
        v.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate(c)
    }

    private func build() {
        let g = view.safeAreaLayoutGuide
        [box, top, bottom, progress, hints, toast].forEach { view.addSubview($0) }
        box.backgroundColor = Renk.arka
        box.clipsToBounds = true
        top.backgroundColor = Renk.bar
        bottom.backgroundColor = Renk.bar
        progress.backgroundColor = Renk.vurgu
        pin(top, [top.topAnchor.constraint(equalTo: g.topAnchor), top.leadingAnchor.constraint(equalTo: g.leadingAnchor), top.trailingAnchor.constraint(equalTo: g.trailingAnchor), top.heightAnchor.constraint(equalToConstant: 50)])
        pin(bottom, [bottom.bottomAnchor.constraint(equalTo: g.bottomAnchor), bottom.leadingAnchor.constraint(equalTo: g.leadingAnchor), bottom.trailingAnchor.constraint(equalTo: g.trailingAnchor), bottom.heightAnchor.constraint(equalToConstant: 48)])
        pin(box, [box.topAnchor.constraint(equalTo: top.bottomAnchor), box.bottomAnchor.constraint(equalTo: bottom.topAnchor), box.leadingAnchor.constraint(equalTo: view.leadingAnchor), box.trailingAnchor.constraint(equalTo: view.trailingAnchor)])
        progressWidth = progress.widthAnchor.constraint(equalToConstant: 0)
        pin(progress, [progress.bottomAnchor.constraint(equalTo: top.bottomAnchor), progress.leadingAnchor.constraint(equalTo: view.leadingAnchor), progress.heightAnchor.constraint(equalToConstant: 2), progressWidth])

        // Adres çubuğu
        field.delegate = self
        field.backgroundColor = Renk.arka
        field.textColor = Renk.yazi
        field.attributedPlaceholder = NSAttributedString(string: "Ara veya adres yaz", attributes: [.foregroundColor: Renk.soluk])
        field.font = .systemFont(ofSize: 16)
        field.layer.cornerRadius = 12
        field.leftView = UIView(frame: CGRect(x: 0, y: 0, width: 14, height: 1))
        field.leftViewMode = .always
        field.clearButtonMode = .whileEditing
        field.keyboardType = .webSearch
        field.keyboardAppearance = .dark
        field.returnKeyType = .go
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        field.addTarget(self, action: #selector(typed), for: .editingChanged)
        shield = Dugme(.kalkan, "Reklam engelleyici") { [weak self] in self?.toggleSite() }
        reload = Dugme(.yenile, "Yenile") { [weak self] in
            guard let t = self?.aktif else { return }
            if t.loading { t.stop() } else { t.reload() }
        }
        [field, shield, reload].forEach { top.addSubview($0) }
        pin(field, [field.leadingAnchor.constraint(equalTo: top.leadingAnchor, constant: 10), field.centerYAnchor.constraint(equalTo: top.centerYAnchor), field.heightAnchor.constraint(equalToConstant: 38), field.trailingAnchor.constraint(equalTo: shield.leadingAnchor, constant: -4)])
        pin(shield, [shield.trailingAnchor.constraint(equalTo: reload.leadingAnchor), shield.centerYAnchor.constraint(equalTo: top.centerYAnchor), shield.widthAnchor.constraint(equalToConstant: 40), shield.heightAnchor.constraint(equalToConstant: 44)])
        pin(reload, [reload.trailingAnchor.constraint(equalTo: top.trailingAnchor, constant: -4), reload.centerYAnchor.constraint(equalTo: top.centerYAnchor), reload.widthAnchor.constraint(equalToConstant: 40), reload.heightAnchor.constraint(equalToConstant: 44)])

        // Alt çubuk
        back = Dugme(.geri, "Geri") { [weak self] in self?.aktif.back() }
        forward = Dugme(.ileri, "İleri") { [weak self] in self?.aktif.forward() }
        let plus = Dugme(.arti, "Yeni sekme") { [weak self] in
            self?.newTab(nil)
            self?.field.becomeFirstResponder()
        }
        let all = Dugme(.sekmeler, "Sekmeler") { [weak self] in self?.showTabs() }
        let menu = Dugme(.menu, "Menü") { [weak self] in self?.showMenu() }
        count.font = .systemFont(ofSize: 10, weight: .bold)
        count.textColor = Renk.yazi
        count.textAlignment = .center
        all.addSubview(count)
        pin(count, [count.centerXAnchor.constraint(equalTo: all.centerXAnchor), count.centerYAnchor.constraint(equalTo: all.centerYAnchor)])
        let row = UIStackView(arrangedSubviews: [back, forward, plus, all, menu])
        row.distribution = .fillEqually
        bottom.addSubview(row)
        pin(row, [row.leadingAnchor.constraint(equalTo: bottom.leadingAnchor), row.trailingAnchor.constraint(equalTo: bottom.trailingAnchor), row.topAnchor.constraint(equalTo: bottom.topAnchor), row.bottomAnchor.constraint(equalTo: bottom.bottomAnchor)])

        // Hızlı erişim
        let flow = UICollectionViewFlowLayout()
        flow.itemSize = CGSize(width: 78, height: 88)
        flow.minimumLineSpacing = 18
        flow.sectionInset = UIEdgeInsets(top: 36, left: 18, bottom: 20, right: 18)
        start = UICollectionView(frame: box.bounds, collectionViewLayout: flow)
        start.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        start.backgroundColor = Renk.arka
        start.alwaysBounceVertical = true
        start.keyboardDismissMode = .onDrag
        start.dataSource = self
        start.delegate = self
        start.register(Kutucuk.self, forCellWithReuseIdentifier: "k")
        start.addGestureRecognizer(UILongPressGestureRecognizer(target: self, action: #selector(holdTile(_:))))
        box.addSubview(start)

        // Öneriler
        hints.isHidden = true
        hints.backgroundColor = Renk.bar
        hints.separatorColor = Renk.cizgi
        hints.dataSource = self
        hints.delegate = self
        hints.tableFooterView = UIView()
        hints.keyboardDismissMode = .onDrag
        pin(hints, [hints.topAnchor.constraint(equalTo: top.bottomAnchor), hints.leadingAnchor.constraint(equalTo: view.leadingAnchor), hints.trailingAnchor.constraint(equalTo: view.trailingAnchor), hints.bottomAnchor.constraint(equalTo: view.bottomAnchor)])

        toast.alpha = 0
        toast.backgroundColor = Renk.vurgu
        toast.textColor = .white
        toast.font = .systemFont(ofSize: 14, weight: .medium)
        toast.textAlignment = .center
        toast.numberOfLines = 0
        toast.layer.cornerRadius = 12
        toast.clipsToBounds = true
        toast.isUserInteractionEnabled = true
        toast.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(iletiyeDokundu)))
        pin(toast, [toast.bottomAnchor.constraint(equalTo: bottom.topAnchor, constant: -12), toast.centerXAnchor.constraint(equalTo: view.centerXAnchor), toast.widthAnchor.constraint(equalTo: view.widthAnchor, constant: -40), toast.heightAnchor.constraint(greaterThanOrEqualToConstant: 44)])
    }

    /// `dokununca`: iletiye dokununca yapılacak iş
    private func say(_ t: String, _ sure: Double = 2.8, _ dokununca: (() -> Void)? = nil) {
        toastIs = dokununca
        toast.text = t
        toast.transform = CGAffineTransform(translationX: 0, y: 16)
        UIView.animate(withDuration: 0.3, delay: 0, usingSpringWithDamping: 0.8, initialSpringVelocity: 0, options: [], animations: {
            self.toast.alpha = 1
            self.toast.transform = .identity
        })
        toastSon?.cancel()
        let son = DispatchWorkItem { [weak self] in self?.iletiyiKapat() }
        toastSon = son
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3 + sure, execute: son)
    }
    private func iletiyiKapat() {
        toastIs = nil
        UIView.animate(withDuration: 0.3) { self.toast.alpha = 0 }
    }
    @objc private func iletiyeDokundu() {
        let f = toastIs
        toastSon?.cancel()
        iletiyiKapat()
        f?()
    }

    // MARK: Sekmeler

    private func prepare(_ c: WKWebViewConfiguration, _ t: Tab) {
        c.websiteDataStore = t.isPrivate ? privateStore : .default()
        c.allowsInlineMediaPlayback = true
        c.applicationNameForUserAgent = Kimlik.ek
        c.preferences.javaScriptCanOpenWindowsAutomatically = false
        if let s = Kimlik.onarim {
            c.userContentController.addUserScript(WKUserScript(source: s, injectionTime: .atDocumentStart, forMainFrameOnly: false))
        }
        if store.s.block {
            c.userContentController.addUserScript(WKUserScript(source: Engelleyici.youtube, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        }
    }
    /// `pencere`: sitenin açtığı pencerenin ayarları. Betikleri ve çerezleri açan sayfadan gelir
    private func makeWeb(_ t: Tab, pencere: WKWebViewConfiguration? = nil) -> WKWebView {
        let c = pencere ?? WKWebViewConfiguration()
        if pencere == nil { prepare(c, t) }
        let w = WKWebView(frame: box.bounds, configuration: c)
        w.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        w.backgroundColor = Renk.arka
        w.allowsBackForwardNavigationGestures = true
        w.allowsLinkPreview = true
        if store.s.desktop {
            w.customUserAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/\(Kimlik.surum) Safari/605.1.15"
        }
        // Temsilciler KVC ile bağlanır: yöntem imzaları Xcode sürümleri arasında değiştiği için
        // Swift protokolü yerine Objective-C adları kullanılır (dosyanın sonundaki bölüm).
        w.setValue(self, forKey: "navigationDelegate")
        w.setValue(self, forKey: "UIDelegate")
        let r = UIRefreshControl()
        r.tintColor = Renk.vurgu
        r.addTarget(self, action: #selector(pulled(_:)), for: .valueChanged)
        w.scrollView.refreshControl = r
        t.watch = [
            w.observe(\.estimatedProgress) { [weak self] _, _ in self?.sync() },
            w.observe(\.canGoBack) { [weak self] _, _ in self?.sync() },
            w.observe(\.canGoForward) { [weak self] _, _ in self?.sync() },
            w.observe(\.title) { [weak self, weak t] v, _ in
                if let s = v.title, !s.isEmpty { t?.title = s }
                self?.sync()
            },
            w.observe(\.url) { [weak self, weak t] v, _ in
                if let u = v.url, u.scheme == "http" || u.scheme == "https" { t?.url = u }
                self?.applyBlocker()
                self?.sync()
            },
        ]
        return w
    }

    /// Adresi seçilen motorla açar; sekmede öbür motor varsa yerini bırakır
    private func open(_ u: URL, in t: Tab, webkit: Bool) {
        t.url = u
        Kayit.yaz((webkit ? "WebKit açıyor: " : "KızılFire açıyor: ") + u.absoluteString)
        if webkit ? t.web == nil : t.fire == nil { t.drop() }
        applyBlocker()
        if webkit {
            if t.web == nil {
                t.web = makeWeb(t)
                applyBlocker()
            }
            t.web?.load(URLRequest(url: u))
        } else {
            let f = t.fire ?? FireView(frame: box.bounds, gizli: t.isPrivate)
            f.alan = self
            f.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            t.fire = f
            f.load(Address.clean(u) ?? u)
        }
    }
    /// Sayfayı öbür motorla açar ve site için hatırlar
    private func change(_ t: Tab, webkit: Bool, remember: Bool = true) {
        guard let u = t.url else { return }
        if remember, !t.isPrivate { Motor.hatirla(u, webkit: webkit) }
        open(u, in: t, webkit: webkit)
        if t === aktif { show(current, animated: false) }
    }

    // MARK: KızılFire'ın iletileri

    func fire(_ f: FireView, _ olay: String, _ v: [String: Any]) {
        guard let t = tabs.first(where: { $0.fire === f }) else { return }
        let here = t === aktif
        let to = (v["u"] as? String).flatMap(URL.init(string:))
        if Kayit.acik, !["yuzde", "sahne", "ciz", "kaydir"].contains(olay) { Kayit.yaz("KızılFire \(olay): \(v["u"] ?? "") \(v["s"] ?? "")") }
        switch olay {
        case "acildi", "adres":
            t.url = f.url
            saveTabs()
        case "baslik":
            if let s = v["s"] as? String, !s.isEmpty { t.title = s }
            if !t.isPrivate, let u = t.url { store.visit(t.title, u.absoluteString) }
        case "git":
            if let u = to { open(u, in: t, webkit: Motor.webkit(u)); if here { show(current, animated: false) } }
        case "yeni": if here, let u = to { newTab(u, isPrivate: t.isPrivate) }
        case "webkit": if let u = to { t.url = u; change(t, webkit: true) }
        case "gerek":
            // Öteki motora hiçbir yerde kendiliğinden geçilmez: önerilir, kullanıcı dokunursa açılır
            guard v["sart"] as? Bool == true else { break }
            let why = v["s"] as? String ?? "Bu sayfa KızılFire'da açılamadı"
            // Gösterilecek bir sayfa yoksa nedeni ve WebKit düğmesi sayfanın yerine yazılır
            if v["bos"] as? Bool == true { f.anlat(why + ". KızılFire bunu henüz yapamıyor.") } else if here {
                say(why + ".\nWebKit ile açmak için dokun", 8) { [weak self, weak t] in if let t = t { self?.change(t, webkit: true) } }
            }
        case "dosya":
            guard let u = to else { break }
            let ad = v["ad"] as? String ?? "indirilen"
            if here, v["goster"] as? Bool == true {
                sheet(ad, "KızılFire bu dosyayı gösteremiyor.", [
                    ("WebKit ile göster", .default, {
                        t.url = u
                        self.change(t, webkit: true, remember: false)
                    }),
                    ("İndir", .default, { self.download(u, ad, nil) }),
                ])
            } else if here { download(u, ad, nil) }
        case "sakla": if here, let p = v["yol"] as? String { share([URL(fileURLWithPath: p)]) }
        case "soyle": if here { say(v["s"] as? String ?? "") }
        case "kopya":
            if here {
                UIPasteboard.general.string = v["s"] as? String
                say("Kopyalandı")
            }
        case "menu":
            let n = (v["n"] as? NSNumber)?.int64Value ?? -1
            let l = v["l"] as? [[String]] ?? []
            if here { sheet(nil, nil, l.filter { $0.count == 2 }.map { o in (o[1], .default, { [weak f] in f?.sec(n, o[0]) }) }) }
        case "baglanti":
            guard here, let u = to else { break }
            sheet(nil, u.absoluteString, [
                ("Yeni sekmede aç", .default, { self.newTab(u, isPrivate: t.isPrivate) }),
                ("Temiz adresi kopyala", .default, { UIPasteboard.general.url = Address.temiz(u) }),
                ("Paylaş", .default, { self.share([u]) }),
            ])
        default: break
        }
        if here { sync() }
    }

    private func show(_ i: Int, animated: Bool = true) {
        tabs[current].seen = Date()
        current = min(max(0, i), tabs.count - 1)
        let t = aktif
        t.seen = Date()
        var target: UIView = start
        if let u = t.url {
            if t.page == nil { open(u, in: t, webkit: Motor.webkit(u)) }
            target = t.page ?? start
        } else if let p = t.page {
            // Sitenin açtığı pencerenin adresi henüz belli değil
            target = p
        } else {
            start.reloadData()
        }
        target.frame = box.bounds
        for v in box.subviews where v !== target && v !== start { v.removeFromSuperview() }
        start.isHidden = target !== start
        if target !== start { box.addSubview(target) }
        if animated {
            target.alpha = 0
            target.transform = CGAffineTransform(scaleX: 0.97, y: 0.97)
            UIView.animate(withDuration: 0.28, delay: 0, usingSpringWithDamping: 0.9, initialSpringVelocity: 0, options: [.allowUserInteraction], animations: {
                target.alpha = 1
                target.transform = .identity
            })
        }
        trim(keep: 2)
        sync()
        saveTabs()
    }

    /// Arka planda en çok `keep` sekme bellekte kalır; ötekiler tıklanınca yeniden yüklenir.
    func trim(keep: Int) {
        if tabs.isEmpty { return }
        let live = tabs.enumerated().filter { $0.offset != current && $0.element.page != nil }.map { $0.element }.sorted { $0.seen > $1.seen }
        for t in live.dropFirst(keep) {
            t.drop()
        }
    }

    func newTab(_ url: URL?, isPrivate: Bool = false) {
        loadViewIfNeeded()
        let i = min(current + 1, tabs.count)
        tabs.insert(Tab(url?.host ?? (isPrivate ? "Gizli sekme" : "Hızlı erişim"), url, isPrivate), at: i)
        show(i)
    }

    private func close(_ i: Int) {
        guard tabs.indices.contains(i) else { return }
        let old = tabs.remove(at: i)
        old.drop()
        // Son gizli sekmeyle birlikte onun çerezleri de gider
        if old.isPrivate, !tabs.contains(where: { $0.isPrivate }) { kizil_unut(false) }
        if tabs.isEmpty { tabs = [Tab("Hızlı erişim", nil, false)] }
        if i < current || current >= tabs.count { current = max(0, current - 1) }
        show(current)
    }

    private func saveTabs() {
        let keep = tabs.filter { !$0.isPrivate }
        store.s.tabs = keep.map { SavedTab(title: $0.title, url: $0.url?.absoluteString ?? "") }
        store.s.active = keep.firstIndex { $0 === aktif } ?? 0
        store.save()
    }

    private func go(_ url: URL) {
        let t = aktif, first = t.page == nil
        open(url, in: t, webkit: Motor.webkit(url))
        show(current, animated: first)
    }

    /// Arayüzü etkin sekmeyle eşitler
    private func sync() {
        let t = aktif, p = t.progress
        back.isEnabled = t.fire?.canGoBack ?? t.web?.canGoBack ?? false
        forward.isEnabled = t.fire?.canGoForward ?? t.web?.canGoForward ?? false
        reload.isEnabled = t.page != nil
        reload.setImage((t.loading ? Simge.kapat : Simge.yenile).image, for: .normal)
        count.text = String(tabs.count)
        shield.isHidden = t.url == nil || !store.s.block
        shield.tintColor = store.s.off.contains(Address.host(t.url)) ? Renk.soluk : Renk.vurgu
        top.backgroundColor = t.isPrivate ? Renk.hex(0x2A2145) : Renk.bar
        if !field.isFirstResponder { field.text = t.url.map { Address.host($0) } }
        let busy = t.loading
        progressWidth.constant = busy ? max(0.08, p) * view.bounds.width : view.bounds.width
        UIView.animate(withDuration: 0.25, animations: {
            self.view.layoutIfNeeded()
            self.progress.alpha = busy ? 1 : 0
        }, completion: { _ in
            if !self.aktif.loading { self.progressWidth.constant = 0 }
        })
    }

    // MARK: Reklam engelleyici

    private func applyBlocker() {
        kizil_engelleyici(store.s.block && !store.s.off.contains(Address.host(aktif.url)))
        for t in tabs {
            guard let c = t.web?.configuration.userContentController else { continue }
            c.removeAllContentRuleLists()
            if store.s.block, !store.s.off.contains(Address.host(t.url)), let l = Engelleyici.shared.list { c.add(l) }
        }
    }

    private func toggleSite() {
        let h = Address.host(aktif.url)
        if h.isEmpty { return }
        if let i = store.s.off.firstIndex(of: h) {
            store.s.off.remove(at: i)
            say("Reklam engelleme bu sitede açıldı")
        } else {
            store.s.off.append(h)
            say("Reklam engelleme bu sitede kapatıldı")
        }
        store.save()
        applyBlocker()
        aktif.reload()
        sync()
    }

    // MARK: Menüler

    private func sheet(_ title: String?, _ message: String?, _ items: [Secim]) {
        let a = UIAlertController(title: title, message: message, preferredStyle: .actionSheet)
        for (t, s, f) in items { a.addAction(UIAlertAction(title: t, style: s) { _ in f() }) }
        a.addAction(UIAlertAction(title: "Vazgeç", style: .cancel))
        // iPad'de açılır menünün bir dayanağı olmalı
        a.popoverPresentationController?.sourceView = bottom
        a.popoverPresentationController?.sourceRect = CGRect(x: bottom.bounds.width - 60, y: 0, width: 50, height: 10)
        present(a, animated: true)
    }

    private func list(_ title: String, _ make: (Liste) -> Void) {
        let l = Liste()
        l.title = title
        make(l)
        present(UINavigationController(rootViewController: l), animated: true)
    }

    private func showTabs() {
        list("Sekmeler") { l in
            if self.tabs.count > 4 { l.ara = "Sekmelerde ara" }
            l.rows = { self.tabs.enumerated().map { Liste.Satir(title: ($0.element.isPrivate ? "Gizli: " : "") + $0.element.title, detail: Address.host($0.element.url), on: $0.offset == self.current) } }
            l.pick = { self.show($0) }
            l.remove = { self.close($0) }
        }
    }

    func goster(_ ne: String) {
        switch ne {
        case "ydkos": Sayfa.goster(ydkos(), self, yarim: false)
        case "ayarlar": Sayfa.goster(ayarlar(), self, yarim: false)
        default: showMenu()
        }
    }
    private func showMenu() {
        Sayfa.goster(Sayfa("Kızıl") { [weak self] in self?.menu() ?? [] }, self, yarim: true)
    }
    private func menu() -> [Sayfa.Bolum] {
        typealias S = Sayfa.Satir
        var l: [Sayfa.Bolum] = []
        let kare = store.s.kare.map { "\($0) FPS" } ?? "Kapalı"
        l.append(Sayfa.Bolum(baslik: nil, not: nil, satirlar: [
            S("YDKOS", simge: "wand.and.stars", deger: kare, etiket: "Open BETA", kal: true) { [weak self] p in if let s = self { p.ac(s.ydkos()) } },
        ]))
        if let u = aktif.url {
            let fire = aktif.fire != nil
            var sayfa: [S] = [
                S(fire ? "WebKit ile aç" : "KızılFire ile aç", simge: fire ? "safari" : "flame", alt: fire ? "Sayfa şimdi KızılFire ile açık" : "Sayfa şimdi WebKit ile açık") { _ in
                    self.change(self.aktif, webkit: fire)
                    self.say(fire ? "Bu site artık WebKit ile açılacak" : "Bu site artık KızılFire ile açılacak")
                },
                S("Paylaş", simge: "square.and.arrow.up") { _ in self.share([Address.temiz(u)]) },
                S("Temiz bağlantıyı kopyala", simge: "link", alt: "Kimin paylaştığını izleyen ekler çıkar") { _ in
                    UIPasteboard.general.url = Address.temiz(u)
                    self.say("Kopyalandı")
                },
                S("Ekran görüntüsü al", simge: "camera.viewfinder") { _ in self.resimCek() },
                S("Türkçeye çevir (Google)", simge: "character.bubble") { _ in
                    var c = URLComponents(string: "https://translate.google.com/translate")!
                    c.queryItems = [URLQueryItem(name: "sl", value: "auto"), URLQueryItem(name: "tl", value: "tr"), URLQueryItem(name: "u", value: u.absoluteString)]
                    if let t = c.url { self.newTab(t) }
                },
                S("Hızlı erişime ekle", simge: "star") { _ in
                    self.store.s.marks.append(Site(title: self.aktif.title, url: u.absoluteString))
                    self.store.save()
                    self.say("Eklendi")
                },
            ]
            if !fire {
                sayfa.append(S(store.s.desktop ? "Mobil siteye dön" : "Masaüstü sitesini iste", simge: "desktopcomputer") { _ in
                    self.store.s.desktop = !self.store.s.desktop
                    self.store.save()
                    self.aktif.drop()
                    self.show(self.current)
                })
            }
            sayfa.append(S("Bu siteyi unut", simge: "trash", alt: "Çerezleri, verileri ve geçmişi silinir", tehlike: true) { _ in self.unut(u) })
            l.append(Sayfa.Bolum(baslik: Address.host(u), not: nil, satirlar: sayfa))
        }
        var genel: [S] = [S("Yeni gizli sekme", simge: "eyeglasses") { _ in self.newTab(nil, isPrivate: true) }]
        if aktif.url != nil { genel.append(S("Hızlı erişim", simge: "square.grid.2x2") { _ in self.newTab(nil) }) }
        genel.append(S("Geçmiş", simge: "clock") { _ in self.showHistory() })
        genel.append(S("Ayarlar", simge: "gearshape", kal: true) { [weak self] p in if let s = self { p.ac(s.ayarlar()) } })
        l.append(Sayfa.Bolum(baslik: nil, not: nil, satirlar: genel))
        return l
    }

    // MARK: YDKOS

    /// Seçimleri iki motora da bildirir; oynayan video da hemen uyar
    private func video() {
        kizil_video(UInt32(store.s.kare ?? 0), store.s.kalite == true, store.s.pano == true)
        for t in tabs { if let w = t.web { akis(w) } }
    }
    /// WebKit'teki videolarda aynı ağlar ekran kartında çalışır (motor/assets/akis.js)
    private func akis(_ w: WKWebView) {
        guard #available(iOS 15.4, *) else { return }
        let n = "[\(store.s.kare ?? 0),\(store.s.kalite == true ? 1 : 0),\(store.s.pano == true ? 1 : 0)]"
        w.evaluateJavaScript("(function(f){return f?(f(\(n)),true):false})(window[Symbol.for('kizil.akis')])") { [weak self, weak w] r, _ in
            guard let s = self, let w = w, r as? Bool == false, s.store.s.kare != nil || s.store.s.kalite == true || s.store.s.pano == true, let p = kizil_akis() else { return }
            defer { kizil_yazi_birak(p) }
            w.evaluateJavaScript(String(cString: p) + ";0", completionHandler: nil)
        }
    }
    private func ydkos() -> Sayfa {
        return Sayfa("YDKOS") { [weak self] in
            guard let self = self else { return [] }
            typealias S = Sayfa.Satir
            func sec(_ p: Sayfa) {
                self.store.save()
                self.video()
                p.yenile()
            }
            let kareler = [nil, 30, 45, 60].map { (k: Int?) in
                S(k.map { "\($0) FPS" } ?? "Kapalı", secili: self.store.s.kare == k, kal: true) { p in
                    self.store.s.kare = k
                    sec(p)
                }
            }
            return [
                Sayfa.Bolum(baslik: "Yapay Destek ile Kare Oluşturma Sistemi · Open BETA", not: "Az kareli videoların arasına kendi yapay zekâmız yeni kareler üretir. Telefonu ısıtır ve pili daha çabuk bitirir; telefon yetişemezse kendiliğinden durur ve video olduğu gibi oynar.", satirlar: kareler),
                Sayfa.Bolum(baslik: "Video", not: "Kalite yükseltme, ekranda kendi boyundan büyük duran videoyu yapay zekâyla netleştirir. İstatistikler videonun üstünde kare hızını ve gecikmeyi gösterir.", satirlar: [
                    S("Kaliteyi yükselt", simge: "sparkles", acik: self.store.s.kalite == true) { p in
                        self.store.s.kalite = !(self.store.s.kalite == true)
                        self.store.save()
                        self.video()
                    },
                    S("İstatistikleri göster", simge: "speedometer", acik: self.store.s.pano == true) { p in
                        self.store.s.pano = !(self.store.s.pano == true)
                        self.store.save()
                        self.video()
                    },
                ]),
            ]
        }
    }

    // MARK: Sayfa araçları

    private func resimCek() {
        func ver(_ i: UIImage?) {
            guard let i = i else { return say("Ekran görüntüsü alınamadı") }
            share([i])
        }
        if let w = aktif.web { return w.takeSnapshot(with: nil) { i, _ in ver(i) } }
        guard let v = aktif.fire else { return }
        ver(UIGraphicsImageRenderer(size: v.bounds.size).image { _ in _ = v.drawHierarchy(in: CGRect(origin: .zero, size: v.bounds.size), afterScreenUpdates: false) })
    }
    /// Sitenin bıraktığı her şeyi iki motordan da siler; sekmeleri kapanır
    private func unut(_ u: URL) {
        let site = Motor.kok(u)
        if site.isEmpty { return }
        for i in tabs.indices.reversed() where tabs[i].url.map(Motor.kok) == site { close(i) }
        kizil_site_unut(site)
        store.s.history.removeAll { URL(string: $0.url).map(Motor.kok) == site }
        store.s.motorlar?[site] = nil
        store.save()
        let d = WKWebsiteDataStore.default(), hepsi = WKWebsiteDataStore.allWebsiteDataTypes()
        d.fetchDataRecords(ofTypes: hepsi) { l in
            d.removeData(ofTypes: hepsi, for: l.filter { $0.displayName == site || $0.displayName.hasSuffix("." + site) }) { self.say(site + " unutuldu") }
        }
    }

    private func showHistory() {
        list("Geçmiş") { l in
            l.bos = "Geçmiş boş."
            l.ara = "Geçmişte ara"
            l.rows = { self.store.s.history.map { Liste.Satir(title: $0.title, detail: $0.url) } }
            l.pick = { i in if let u = URL(string: self.store.s.history[i].url) { self.newTab(u) } }
            l.remove = { i in
                self.store.s.history.remove(at: i)
                self.store.save()
            }
        }
    }

    private func ayarlar() -> Sayfa {
        return Sayfa("Ayarlar") { [weak self] in
            guard let self = self else { return [] }
            typealias S = Sayfa.Satir
            let s = self.store.s
            let adlar = ["fire": "KızılFire", "webkit": "WebKit"]
            let v = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
            var sorun: [S] = [S("Sorun kaydı tut", simge: "ladybug", acik: Kayit.acik) { p in
                Kayit.sec(!Kayit.acik)
                p.yenile()
            }]
            if Kayit.acik { sorun.append(S("Sorun kaydını paylaş", simge: "square.and.arrow.up") { _ in self.share(Kayit.dosyalar) }) }
            return [
                Sayfa.Bolum(baslik: "Gezinme", not: nil, satirlar: [
                    S("Arama motoru", simge: "magnifyingglass", deger: s.engine, kal: true) { p in p.ac(self.aramaMotoru()) },
                    S("Motor", simge: "flame", deger: s.motor.flatMap { adlar[$0] } ?? "Otomatik", kal: true) { p in p.ac(self.motorSec()) },
                    S("Vurgu rengi", simge: "paintpalette", deger: Renk.vurgular.first { $0.1 == s.renk }?.0 ?? "Kızıl", kal: true) { p in p.ac(self.renkSec()) },
                ]),
                Sayfa.Bolum(baslik: "Gizlilik", not: "Reklam engelleyici listesi (WebKit): \(s.block ? Engelleyici.shared.durum : "Kapalı"). Şifreli DNS yalnızca KızılFire ile açılan siteleri etkiler.", satirlar: [
                    S("Reklam engelleyici", simge: "shield", acik: s.block) { _ in
                        self.store.s.block = !self.store.s.block
                        self.store.save()
                        self.applyBlocker()
                        self.aktif.reload()
                        self.sync()
                    },
                    S("Önce şifreli bağlantı", simge: "lock", acik: s.httpsFirst) { _ in
                        self.store.s.httpsFirst = !self.store.s.httpsFirst
                        self.store.save()
                    },
                    S("Şifreli DNS (Cloudflare)", simge: "network", acik: s.dns == true) { _ in
                        self.store.s.dns = !(self.store.s.dns == true)
                        self.store.save()
                        kizil_dns(self.store.s.dns == true)
                    },
                    S("Geçmişi ve site verilerini sil", simge: "trash", tehlike: true) { _ in
                        self.store.s.history = []
                        self.store.save()
                        kizil_unut(true)
                        WKWebsiteDataStore.default().removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: Date(timeIntervalSince1970: 0)) { self.say("Silindi") }
                    },
                ]),
                Sayfa.Bolum(baslik: "Diğer", not: "Kayıt açıkken açılmayan siteyi dene, sonra kaydı paylaş. Kayıtta açtığın adresler yazar; kapatınca silinir.\n\nKizil V.\(v)\nYapımcılar: Ozispro ve Claude", satirlar: [
                    S("Bilgisayardaki Kızıl'dan yer imi al", simge: "square.and.arrow.down") { _ in
                        let p = UIDocumentPickerViewController(forOpeningContentTypes: [.json, .data], asCopy: true)
                        p.delegate = self
                        self.present(p, animated: true)
                    },
                ] + sorun),
            ]
        }
    }
    private func motorSec() -> Sayfa {
        return Sayfa("Motor") { [weak self] in
            guard let self = self else { return [] }
            typealias S = Sayfa.Satir
            let l: [(String, String?)] = [("Otomatik (önerilen)", nil), ("Her zaman KızılFire", "fire"), ("Her zaman WebKit", "webkit")]
            return [
                Sayfa.Bolum(baslik: nil, not: "Otomatikte siteler (YouTube da) KızılFire ile, banka ve alışveriş gibi ağır siteler WebKit ile açılır. Açık bir sayfa, sen dokunmadan öteki motora geçmez.", satirlar: l.map { x in
                    S(x.0, secili: self.store.s.motor == x.1, kal: true) { p in
                        self.store.s.motor = x.1
                        self.store.save()
                        if let u = self.aktif.url, Motor.webkit(u) != (self.aktif.web != nil) { self.change(self.aktif, webkit: Motor.webkit(u), remember: false) }
                        p.yenile()
                    }
                }),
                Sayfa.Bolum(baslik: nil, not: nil, satirlar: [S("Seçilmiş siteleri unut", tehlike: true) { _ in
                    self.store.s.motorlar = nil
                    self.store.save()
                    self.say("Unutuldu")
                }]),
            ]
        }
    }
    private func aramaMotoru() -> Sayfa {
        return Sayfa("Arama motoru") { [weak self] in
            guard let self = self else { return [] }
            return [Sayfa.Bolum(baslik: nil, not: nil, satirlar: Address.engines.map { e in
                Sayfa.Satir(e.0, secili: self.store.s.engine == e.0, kal: true) { p in
                    self.store.s.engine = e.0
                    self.store.save()
                    p.yenile()
                }
            })]
        }
    }
    private func renkSec() -> Sayfa {
        return Sayfa("Vurgu rengi") { [weak self] in
            guard let self = self else { return [] }
            return [Sayfa.Bolum(baslik: nil, not: nil, satirlar: Renk.vurgular.map { r in
                Sayfa.Satir(r.0, simge: "circle.fill", renk: r.1.map(Renk.hex) ?? Renk.kizil, secili: self.store.s.renk == r.1, kal: true) { p in
                    self.store.s.renk = r.1
                    self.store.save()
                    self.boya()
                    p.navigationController?.navigationBar.tintColor = Renk.vurgu
                    p.yenile()
                }
            })]
        }
    }
    /// Yeni vurgu rengini açık duran parçalara yayar
    private func boya() {
        view.window?.tintColor = Renk.vurgu
        UINavigationBar.appearance().tintColor = Renk.vurgu
        progress.backgroundColor = Renk.vurgu
        toast.backgroundColor = Renk.vurgu
        sync()
    }

    private func share(_ what: [Any]) {
        let a = UIActivityViewController(activityItems: what, applicationActivities: nil)
        a.popoverPresentationController?.sourceView = bottom
        a.popoverPresentationController?.sourceRect = bottom.bounds
        present(a, animated: true)
    }

    /// Masaüstündeki bookmarks.json: hızlı erişim ve yer imleri
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let u = urls.first, let d = try? Data(contentsOf: u), let root = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any] else { return say("Dosya okunamadı") }
        var n = 0
        func walk(_ v: Any?) {
            for x in v as? [[String: Any]] ?? [] {
                if let a = x["url"] as? String, a.hasPrefix("http"), !store.s.marks.contains(where: { $0.url == a }) {
                    store.s.marks.append(Site(title: x["name"] as? String ?? a, url: a))
                    n += 1
                }
                walk(x["children"])
            }
        }
        walk(root["dial"])
        walk(root["marks"])
        store.save()
        start.reloadData()
        say("\(n) yer imi eklendi")
    }

    // MARK: Hızlı erişim

    func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int { return store.s.marks.count }
    func collectionView(_ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell {
        let c = collectionView.dequeueReusableCell(withReuseIdentifier: "k", for: indexPath)
        if let k = c as? Kutucuk {
            let m = store.s.marks[indexPath.item], h = Address.host(URL(string: m.url))
            k.letter.text = String(h.first ?? "•").uppercased()
            k.letter.backgroundColor = Renk.site(h)
            k.name.text = m.title
        }
        return c
    }
    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        if let u = URL(string: store.s.marks[indexPath.item].url) { go(u) }
    }
    @objc private func holdTile(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, let i = start.indexPathForItem(at: g.location(in: start)) else { return }
        sheet(store.s.marks[i.item].title, nil, [("Kaldır", .destructive, {
            self.store.s.marks.remove(at: i.item)
            self.store.save()
            self.start.deleteItems(at: [i])
        })])
    }

    // MARK: Adres çubuğu

    func textFieldDidBeginEditing(_ textField: UITextField) {
        textField.text = aktif.url?.absoluteString
        DispatchQueue.main.async { textField.selectAll(nil) }
    }
    func textFieldDidEndEditing(_ textField: UITextField) {
        hints.isHidden = true
        sync()
    }
    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        let u = Address.resolve(textField.text ?? "")
        textField.resignFirstResponder()
        if let u = u { go(u) }
        return true
    }
    @objc private func typed() {
        let q = (field.text ?? "").lowercased()
        var seen = Set<String>()
        found = []
        if !q.isEmpty {
            for x in store.s.marks + store.s.history where found.count < 12 {
                if (x.title.lowercased().contains(q) || x.url.lowercased().contains(q)) && seen.insert(x.url).inserted { found.append(x) }
            }
        }
        hints.isHidden = found.isEmpty
        hints.reloadData()
    }
    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { return found.count }
    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let c = tableView.dequeueReusableCell(withIdentifier: "o") ?? UITableViewCell(style: .subtitle, reuseIdentifier: "o")
        c.backgroundColor = Renk.bar
        c.textLabel?.textColor = Renk.yazi
        c.detailTextLabel?.textColor = Renk.soluk
        c.textLabel?.text = found[indexPath.row].title
        c.detailTextLabel?.text = found[indexPath.row].url
        return c
    }
    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let u = URL(string: found[indexPath.row].url)
        field.resignFirstResponder()
        if let u = u { go(u) }
    }
    @objc private func pulled(_ r: UIRefreshControl) {
        aktif.reload()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { r.endRefreshing() }
    }

    // MARK: WebKit temsilcisi (Objective-C adlarıyla)

    private func owner(_ w: WKWebView) -> Tab? { return tabs.first { $0.web === w } }

    @objc(webView:decidePolicyForNavigationAction:decisionHandler:)
    func policy(_ w: WKWebView, _ a: WKNavigationAction, _ answer: @escaping (WKNavigationActionPolicy) -> Void) {
        guard let u = a.request.url, let scheme = u.scheme?.lowercased() else { return answer(.cancel) }
        let main = a.targetFrame?.isMainFrame ?? false
        if !["http", "https", "about", "data", "blob"].contains(scheme) {
            answer(.cancel)
            // tel:, mailto:, itms-apps: gibi adresler yalnızca kullanıcı dokunduysa ve onaylarsa açılır
            if a.navigationType == .linkActivated, UIApplication.shared.canOpenURL(u) || ["tel", "mailto", "sms"].contains(scheme) {
                sheet("Başka bir uygulama açılsın mı?", u.absoluteString, [("Aç", .default, { UIApplication.shared.open(u) })])
            }
            return
        }
        if main, a.request.httpMethod == nil || a.request.httpMethod == "GET" {
            if store.s.httpsFirst, scheme == "http", !Address.isLocal(u), !httpOK.contains(Address.host(u)), var c = URLComponents(url: u, resolvingAgainstBaseURL: false) {
                c.scheme = "https"
                if let p = owner(w)?.plain, Address.host(p) == Address.host(u) {
                    // Site https'ten http'ye geri yönlendiriyor: döngüye girme
                    httpOK.insert(Address.host(u))
                } else if let s = c.url {
                    owner(w)?.plain = u
                    answer(.cancel)
                    w.load(URLRequest(url: s))
                    return
                }
            }
            if let c = Address.clean(u) {
                answer(.cancel)
                w.load(URLRequest(url: c))
                return
            }
        }
        answer(.allow)
    }

    @objc(webView:decidePolicyForNavigationResponse:decisionHandler:)
    func response(_ w: WKWebView, _ r: WKNavigationResponse, _ answer: @escaping (WKNavigationResponsePolicy) -> Void) {
        let file = (r.response as? HTTPURLResponse)?.allHeaderFields["Content-Disposition"] as? String ?? ""
        if r.canShowMIMEType && !file.lowercased().hasPrefix("attachment") { return answer(.allow) }
        answer(.cancel)
        if let u = r.response.url { download(u, r.response.suggestedFilename ?? "indirilen", w) }
    }

    /// Dosyayı sitenin çerezleriyle indirir, bitince paylaşım menüsünü açar (Dosyalar'a kaydet dahil)
    private func download(_ u: URL, _ name: String, _ w: WKWebView?) {
        say("İndiriliyor: " + name)
        let take: (@escaping ([HTTPCookie]) -> Void) -> Void = { f in
            if let w = w { w.configuration.websiteDataStore.httpCookieStore.getAllCookies(f) } else { f([]) }
        }
        take { cookies in
            let c = URLSessionConfiguration.ephemeral
            cookies.forEach { c.httpCookieStorage?.setCookie($0) }
            let s = URLSession(configuration: c)
            s.downloadTask(with: u) { tmp, _, error in
                var done: URL?
                if let tmp = tmp {
                    let to = FileManager.default.temporaryDirectory.appendingPathComponent((name as NSString).lastPathComponent)
                    try? FileManager.default.removeItem(at: to)
                    if (try? FileManager.default.moveItem(at: tmp, to: to)) != nil { done = to }
                }
                DispatchQueue.main.async {
                    if let d = done { self.share([d]) } else { self.say("İndirilemedi: " + (error?.localizedDescription ?? name)) }
                }
            }.resume()
            s.finishTasksAndInvalidate()
        }
    }

    @objc(webView:didFinishNavigation:)
    func finished(_ w: WKWebView, _ n: WKNavigation?) {
        guard let t = owner(w) else { return }
        t.plain = nil
        akis(w)
        if !t.isPrivate, let u = w.url, u.scheme == "http" || u.scheme == "https" { store.visit(w.title ?? "", u.absoluteString) }
        saveTabs()
        sync()
        if #available(iOS 16.4, *) { return }
        // Eski iOS: yeni kod kullanan siteler boş kalabilir ya da kendileri uyarı gösterir. Nedenini söyle.
        check(w, late: false)
        check(w, late: true)
    }
    /// Uyarı yazısına 3, boş kalan sayfaya 10 saniyede bakılır: yavaş telefonda içerik geç gelir
    private func check(_ w: WKWebView, late: Bool) {
        let at = w.url
        DispatchQueue.main.asyncAfter(deadline: .now() + (late ? 10 : 3)) { [weak self, weak w] in
            guard let w = w, w.url == at, !w.isLoading else { return }
            w.evaluateJavaScript(#"(function(){var t=((document.body||{}).innerText||'').trim();return '"# + (late ? "1" : "") + #"'&&t.length<30&&!document.querySelector('video,canvas,img,iframe,input')||t.length<1500&&/(outdated|unsupported|not supported|no longer support|update your) ?(browser|ios|safari)|(browser|software).{0,60}(outdated|out of date|unsupported|not supported|update)|taray\u0131c\u0131.{0,40}(eski|desteklen|g\u00fcncel)/i.test(t)})()"#) { r, _ in
                guard let self = self, r as? Bool == true, let u = w.url, u == at else { return }
                guard let t = self.owner(w) else { return }
                let h = Address.host(u)
                Kayit.yaz("WebKit bu siteye eski kaldı: " + u.absoluteString)
                // iOS'un motoru bu siteye eski kalmış. KızılFire iOS sürümüne bağlı değildir: o dener.
                // Ağır sitelerde (giriş isteyen uygulamalar) sayfa elinden alınmaz, menü önerilir.
                if !kizil_agir(u.absoluteString), self.store.s.motor != "webkit", t.gecilen != h, self.store.s.motorlar?[Motor.site(u)] != true {
                    t.gecilen = h
                    self.change(t, webkit: false)
                    if t === self.aktif { self.say("iOS \(UIDevice.current.systemVersion) bu siteye eski kaldı; KızılFire ile açılıyor", 5) }
                } else if t === self.aktif {
                    self.say("Bu site iOS \(UIDevice.current.systemVersion) sürümünden yenisini istiyor. Menüden \"KızılFire ile aç\" dersen kendi motorumuz dener.", 7)
                }
            }
        }
    }

    @objc(webView:didFailProvisionalNavigation:withError:)
    func failed(_ w: WKWebView, _ n: WKNavigation?, _ error: Error) {
        let e = error as NSError
        // İptal edilen ya da indirmeye dönüşen gezinmeler hata değildir
        if e.code == NSURLErrorCancelled || e.code == 102 { return }
        if let t = owner(w), let p = t.plain {
            t.plain = nil
            httpOK.insert(Address.host(p))
            w.load(URLRequest(url: p))
            return say("Bu site şifreli bağlantı sunmuyor. Şifre veya kart bilgisi yazma")
        }
        Kayit.yaz("WebKit açamadı: \(e.domain) \(e.code) \(e.userInfo[NSURLErrorFailingURLStringErrorKey] ?? "")")
        say(e.localizedDescription)
        sync()
    }

    @objc(webViewWebContentProcessDidTerminate:)
    func crashed(_ w: WKWebView) {
        Kayit.yaz("WebKit süreci kapandı: " + (w.url?.absoluteString ?? ""))
        if w === aktif.web { w.reload() }
    }

    @objc(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:)
    func open(_ w: WKWebView, _ c: WKWebViewConfiguration, _ a: WKNavigationAction, _ f: WKWindowFeatures) -> WKWebView? {
        guard let from = owner(w) else { return nil }
        let u = a.request.url.flatMap { $0.scheme == "http" || $0.scheme == "https" ? $0 : nil }
        if a.navigationType == .linkActivated {
            if let u = u { newTab(u, isPrivate: from.isPrivate) }
            return nil
        }
        // Betiğin açtığı pencere (Google ile giriş gibi) sonucu açan sayfaya bildirir: bağı kopmamalı, aynı motorda açılır
        let t = Tab(u?.host ?? "Yeni pencere", u, from.isPrivate), v = makeWeb(t, pencere: c)
        t.web = v
        t.acan = from
        tabs.insert(t, at: min(current + 1, tabs.count))
        show(min(current + 1, tabs.count - 1))
        return v
    }

    /// Site kendi açtığı pencereyi kapattı: açan sayfaya dönülür
    @objc(webViewDidClose:)
    func closed(_ w: WKWebView) {
        guard let i = tabs.firstIndex(where: { $0.web === w }), let from = tabs[i].acan else { return }
        let here = i == current
        close(i)
        if here, let j = tabs.firstIndex(where: { $0 === from }) { show(j) }
    }

    private func dialog(_ w: WKWebView, _ text: String, _ make: (UIAlertController) -> Void) {
        let a = UIAlertController(title: Address.host(w.url), message: text, preferredStyle: .alert)
        make(a)
        present(a, animated: true)
    }

    @objc(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:)
    func alert(_ w: WKWebView, _ text: String, _ f: WKFrameInfo, _ done: @escaping () -> Void) {
        if presentedViewController != nil || w !== aktif.web { return done() }
        dialog(w, text) { $0.addAction(UIAlertAction(title: "Tamam", style: .default) { _ in done() }) }
    }

    @objc(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:)
    func confirm(_ w: WKWebView, _ text: String, _ f: WKFrameInfo, _ done: @escaping (Bool) -> Void) {
        if presentedViewController != nil || w !== aktif.web { return done(false) }
        dialog(w, text) {
            $0.addAction(UIAlertAction(title: "Vazgeç", style: .cancel) { _ in done(false) })
            $0.addAction(UIAlertAction(title: "Tamam", style: .default) { _ in done(true) })
        }
    }

    @objc(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:)
    func prompt(_ w: WKWebView, _ text: String, _ value: String?, _ f: WKFrameInfo, _ done: @escaping (String?) -> Void) {
        if presentedViewController != nil || w !== aktif.web { return done(nil) }
        dialog(w, text) { a in
            a.addTextField { $0.text = value }
            a.addAction(UIAlertAction(title: "Vazgeç", style: .cancel) { _ in done(nil) })
            a.addAction(UIAlertAction(title: "Tamam", style: .default) { [weak a] _ in done(a?.textFields?.first?.text) })
        }
    }
}
