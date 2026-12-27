// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import UIKit

/// KızılFire'ın sayfadan bildirdikleri
protocol FireDelegate: AnyObject {
    func fire(_ f: FireView, _ olay: String, _ v: [String: Any])
}

/// Kendi motorumuzla açılan sayfa. Motor sayfayı kendi iş parçacığında hazırlar ve çizer; bu görünüm sonucu
/// ekrana koyar, parmağı ve klavyeyi motora iletir. Kaydırma iOS'unkidir.
final class FireView: UIScrollView, UIScrollViewDelegate, UIGestureRecognizerDelegate, UIKeyInput, UITextInputTraits {
    weak var alan: FireDelegate?
    private(set) var url: URL?
    private(set) var yuzde: Float = 0
    var isLoading: Bool { return yuzde < 1 }
    var canGoBack: Bool { return kizil_atlar(motor, -1) }
    var canGoForward: Bool { return kizil_atlar(motor, 1) }

    private var motor: OpaquePointer?
    private let resim = CALayer()
    private var tik: CADisplayLink?
    private var kirli = false, yazi = false, ham = false
    /// Klavyeyi yalnızca kullanıcının dokunduğu sayfa açabilir; kendi kendine odaklanan arama kutusu ekranı kapatmasın
    private var dokunuldu = false
    private var olcu = CGSize.zero
    private var dokunus = CGPoint.zero
    private var kayan: Int64 = -1
    private var parmaklar: [UITouch: UInt32] = [:]
    private var klavye: CGFloat = 0
    private var parmakKaydirma: UIPanGestureRecognizer!

    /// Motorun iş parçacığı kapanan görünüme dokunmasın diye araya giren nesne
    private final class Kutu {
        weak var v: FireView?
        init(_ v: FireView) { self.v = v }
    }

    init(frame: CGRect, gizli: Bool) {
        super.init(frame: frame)
        let k = Unmanaged.passRetained(Kutu(self))
        motor = kizil_yeni(gizli, { p in
            guard let p = p else { return }
            let k = Unmanaged<Kutu>.fromOpaque(p).takeUnretainedValue()
            DispatchQueue.main.async { k.v?.olaylar() }
        }, k.toOpaque())
        backgroundColor = Renk.arka
        delegate = self
        alwaysBounceVertical = true
        delaysContentTouches = false
        keyboardDismissMode = .interactive
        contentInsetAdjustmentBehavior = .never
        isMultipleTouchEnabled = true
        resim.actions = ["contents": NSNull(), "position": NSNull(), "bounds": NSNull()]
        resim.isOpaque = true
        layer.addSublayer(resim)

        let tap = UITapGestureRecognizer(target: self, action: #selector(dokundu(_:)))
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(basiliTuttu(_:)))
        parmakKaydirma = UIPanGestureRecognizer(target: self, action: #selector(alaniKaydir(_:)))
        parmakKaydirma.maximumNumberOfTouches = 1
        for g in [tap, hold, parmakKaydirma!] as [UIGestureRecognizer] {
            g.delegate = self
            g.cancelsTouchesInView = false
            addGestureRecognizer(g)
        }
        // Parmağın altında kayan bir alan varsa sayfa değil o kayar
        panGestureRecognizer.require(toFail: parmakKaydirma)
        NotificationCenter.default.addObserver(self, selector: #selector(klavyeDegisti(_:)), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
    }
    required init?(coder: NSCoder) { return nil }

    /// Sekme kapandı ya da öbür motora geçti
    func kapat() {
        tik?.invalidate()
        tik = nil
        kizil_birak(motor)
        motor = nil
        // Kutu bilerek bırakılmaz: işçinin son iletisi ne zaman gelirse gelsin geçerli bir nesne bulmalı (birkaç bayt)
    }
    deinit { kapat() }

    // MARK: Gezinme

    func load(_ u: URL) { if kizil_git(motor, u.absoluteString) { url = u; yuzde = 0.05 } }
    func reload() { kizil_yenile(motor) }
    func stopLoading() { kizil_dur(motor) }
    func anlat(_ s: String) { kizil_anlat(motor, s) }
    func goBack() { kizil_atla(motor, -1) }
    func goForward() { kizil_atla(motor, 1) }

    private func olaylar() {
        guard let m = motor, let p = kizil_olaylar(m) else { return }
        let d = Data(bytes: p, count: strlen(p))
        kizil_yazi_birak(p)
        for v in (try? JSONSerialization.jsonObject(with: d)) as? [[String: Any]] ?? [] {
            let t = v["t"] as? String ?? ""
            switch t {
            case "acildi", "adres":
                if let u = (v["u"] as? String).flatMap(URL.init(string:)) { url = u }
                if t == "acildi" {
                    setContentOffset(.zero, animated: false)
                    (yazi, dokunuldu) = (false, false)
                    resignFirstResponder()
                }
            case "yuzde": yuzde = (v["n"] as? NSNumber)?.floatValue ?? 1
            case "sahne": sahne(v)
            case "ciz": ciz()
            case "kaydir": if let y = v["y"] as? Double { setContentOffset(CGPoint(x: contentOffset.x, y: siniri(CGFloat(y))), animated: true) }
            case "parmak": parmakSayfanin()
            default: break
            }
            alan?.fire(self, t, v)
            // İleti sekmeyi kapatmış ya da motoru değiştirmiş olabilir
            if motor == nil { return }
        }
    }

    private func siniri(_ y: CGFloat) -> CGFloat { return min(max(0, y), max(0, contentSize.height + contentInset.bottom - bounds.height)) }

    private func sahne(_ v: [String: Any]) {
        let s = CGSize(width: v["en"] as? Double ?? 0, height: v["boy"] as? Double ?? 0)
        if s != contentSize { contentSize = s }
        ham = v["ham"] as? Bool ?? false
        if let y = v["y"] as? Double { setContentOffset(CGPoint(x: 0, y: siniri(CGFloat(y))), animated: false) }
        let y = v["yazi"] as? Bool ?? false
        if y != yazi {
            yazi = y
            if y, dokunuldu { becomeFirstResponder() } else if !y { resignFirstResponder() }
        }
        ciz()
    }

    // MARK: Çizim

    override func layoutSubviews() {
        super.layoutSubviews()
        let s = CGSize(width: bounds.width, height: bounds.height - klavye)
        if s != olcu, s.width > 0, s.height > 0 {
            olcu = s
            kizil_boyut(motor, Float(s.width), Float(s.height), Float(oran))
            ciz()
        }
    }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        kizil_goster(motor, window != nil)
        if window == nil {
            tik?.invalidate()
            tik = nil
        } else { ciz() }
    }
    private var oran: CGFloat { return UIScreen.main.scale }

    /// Bir sonraki ekran karesinde çizer; arada gelen istekler birleşir
    private func ciz() {
        kirli = true
        if tik != nil || window == nil { return }
        let t = CADisplayLink(target: Vekil(self), selector: #selector(Vekil.kare))
        t.add(to: .main, forMode: .common)
        tik = t
    }
    /// CADisplayLink hedefini tutar; görünüm bu yüzden araya konan nesneyle bağlanır
    private final class Vekil: NSObject {
        weak var v: FireView?
        init(_ v: FireView) { self.v = v }
        @objc func kare(_ l: CADisplayLink) { if let v = v { v.kare() } else { l.invalidate() } }
    }
    private func kare() {
        guard kirli else {
            tik?.invalidate()
            tik = nil
            return
        }
        kirli = false
        // Hızlı kayarken daha az piksel çizilir, durunca tam netliğe dönülür
        let k = isDragging || isDecelerating ? min(oran, 2) : oran
        let en = Int(bounds.width * k), boy = Int(bounds.height * k)
        guard en > 0, boy > 0, let p = kizil_ciz(motor, en, boy, Float(contentOffset.x), Float(contentOffset.y), Float(k)) else { return }
        let veri = Data(bytes: p, count: en * boy * 4)
        let bilgi = CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue)
        guard let kaynak = CGDataProvider(data: veri as CFData), let c = CGImage(width: en, height: boy, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: en * 4, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: bilgi, provider: kaynak, decode: nil, shouldInterpolate: false, intent: .defaultIntent) else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        resim.contentsScale = k
        resim.contents = c
        resim.frame = bounds
        CATransaction.commit()
        kizil_cizildi(motor)
    }

    func scrollViewDidScroll(_ scrollView: UIScrollView) {
        kizil_kaydir(motor, Float(contentOffset.y))
        ciz()
    }
    func scrollViewDidEndDecelerating(_ scrollView: UIScrollView) { ciz() }
    func scrollViewDidEndDragging(_ scrollView: UIScrollView, willDecelerate decelerate: Bool) { ciz() }

    // MARK: Parmak

    /// Dokunulan yerin ekrandaki karşılığı
    private func yer(_ p: CGPoint) -> (Float, Float) { return (Float(p.x - contentOffset.x), Float(p.y - contentOffset.y)) }

    @objc private func dokundu(_ g: UITapGestureRecognizer) {
        if ham { return }
        dokunus = g.location(in: self)
        dokunuldu = true
        let (x, y) = yer(dokunus)
        kizil_dokun(motor, x, y, Float(contentOffset.x))
        if yazi { becomeFirstResponder() }
    }
    @objc private func basiliTuttu(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began, !ham else { return }
        let (x, y) = yer(g.location(in: self))
        guard let p = kizil_baglanti(motor, x, y, Float(contentOffset.x)) else { return }
        let u = String(cString: p)
        kizil_yazi_birak(p)
        alan?.fire(self, "baglanti", ["u": u])
    }
    @objc private func alaniKaydir(_ g: UIPanGestureRecognizer) {
        let d = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        kizil_alan_kaydir(motor, kayan, Float(d.x), Float(d.y))
        ciz()
    }
    override func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard g === parmakKaydirma else { return super.gestureRecognizerShouldBegin(g) }
        if ham { return false }
        let d = parmakKaydirma.velocity(in: self), (x, y) = yer(parmakKaydirma.location(in: self))
        kayan = kizil_alan(motor, x, y, Float(contentOffset.x), Float(d.x), Float(d.y))
        return kayan >= 0
    }

    /// Sürükleme ve çizim yapan sayfalar parmağın her hareketini alır
    private func ilet(_ l: Set<UITouch>, _ tur: UInt8) {
        guard ham || !parmaklar.isEmpty else { return }
        dokunuldu = true
        for t in l {
            if tur == 0, parmaklar[t] == nil { parmaklar[t] = (1...10).first { n in !parmaklar.values.contains(n) } ?? 10 }
            guard let n = parmaklar[t] else { continue }
            let (x, y) = yer(t.location(in: self))
            kizil_parmak(motor, tur, n, x, y, Float(contentOffset.x))
            if tur > 1 { parmaklar[t] = nil }
        }
        if parmaklar.isEmpty { isScrollEnabled = true }
    }
    /// Sayfa parmağı kendi kullanıyor: bırakılana kadar kaydırma yapılmaz
    private func parmakSayfanin() { if !parmaklar.isEmpty { isScrollEnabled = false } }
    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) { ilet(touches, 0); super.touchesBegan(touches, with: event) }
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) { ilet(touches, 1); super.touchesMoved(touches, with: event) }
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) { ilet(touches, 2); super.touchesEnded(touches, with: event) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) { ilet(touches, 3); super.touchesCancelled(touches, with: event) }

    // MARK: Klavye

    var autocorrectionType: UITextAutocorrectionType = .no
    var autocapitalizationType: UITextAutocapitalizationType = .none
    var spellCheckingType: UITextSpellCheckingType = .no
    var keyboardAppearance: UIKeyboardAppearance = .dark
    override var canBecomeFirstResponder: Bool { return yazi }
    var hasText: Bool { return true }
    func insertText(_ text: String) { if text == "\n" { kizil_tus(motor, 1) } else { kizil_yaz(motor, text) } }
    func deleteBackward() { kizil_tus(motor, 0) }
    func sec(_ n: Int64, _ v: String) { kizil_sec(motor, n, v) }

    @objc private func klavyeDegisti(_ n: Notification) {
        guard let w = window, let r = (n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? NSValue)?.cgRectValue else { return }
        let ben = convert(bounds, to: w)
        klavye = isFirstResponder || yazi ? max(0, ben.maxY - w.convert(r, from: nil).minY) : 0
        contentInset.bottom = klavye
        setNeedsLayout()
        // Yazılan kutu klavyenin arkasında kalmasın
        let alt = contentOffset.y + bounds.height - klavye - 60
        if klavye > 0, dokunus.y > alt { setContentOffset(CGPoint(x: contentOffset.x, y: siniri(contentOffset.y + dokunus.y - alt)), animated: true) }
    }
}

/// Siteyi hangi motor açacak?
enum Motor {
    static func site(_ u: URL) -> String {
        guard let p = kizil_site(u.absoluteString) else { return "" }
        defer { kizil_yazi_birak(p) }
        return String(cString: p)
    }
    /// Alt alan adları atılmış site: çerezler ve veriler bununla unutulur
    static func kok(_ u: URL) -> String {
        guard let p = kizil_kok(u.absoluteString) else { return "" }
        defer { kizil_yazi_birak(p) }
        return String(cString: p)
    }
    /// Kullanıcının seçimi, sonra bilinen ağır siteler
    static func webkit(_ u: URL) -> Bool {
        let s = Store.shared.s
        if s.motor == "fire" { return false }
        if s.motor == "webkit" { return true }
        return s.motorlar?[site(u)] ?? kizil_agir(u.absoluteString)
    }
    static func hatirla(_ u: URL, webkit: Bool) {
        var l = Store.shared.s.motorlar ?? [:]
        l[site(u)] = webkit
        Store.shared.s.motorlar = l
        Store.shared.save()
    }
}
