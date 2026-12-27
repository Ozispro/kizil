// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import UIKit

/// Menü ve ayarlar: başlıklı bölümler, simgeli satırlar, açma kapama düğmeleri
final class Sayfa: UITableViewController {
    struct Satir {
        var simge: String?
        /// Simgenin kendi rengi
        var renk: UIColor?
        var ad: String
        /// Adın altındaki açıklama
        var alt: String?
        /// Sağda duran seçim
        var deger: String?
        /// Adın yanındaki küçük etiket
        var etiket: String?
        /// Doluysa satırın sağında açma kapama düğmesi durur
        var acik: Bool?
        var secili = false
        var tehlike = false
        /// Dokununca sayfa kapanmaz (alt sayfa açanlar ve seçimler)
        var kal = false
        var is_: (Sayfa) -> Void

        init(_ ad: String, simge: String? = nil, renk: UIColor? = nil, alt: String? = nil, deger: String? = nil, etiket: String? = nil, acik: Bool? = nil, secili: Bool = false, tehlike: Bool = false, kal: Bool = false, _ is_: @escaping (Sayfa) -> Void) {
            (self.ad, self.simge, self.alt, self.deger, self.etiket) = (ad, simge, alt, deger, etiket)
            (self.renk, self.acik, self.secili, self.tehlike, self.kal, self.is_) = (renk, acik, secili, tehlike, kal, is_)
        }
    }
    struct Bolum {
        var baslik: String?
        var not: String?
        var satirlar: [Satir]
    }
    private let hazirla: () -> [Bolum]
    private var veri: [Bolum] = []

    init(_ baslik: String, _ hazirla: @escaping () -> [Bolum]) {
        self.hazirla = hazirla
        super.init(style: .insetGrouped)
        title = baslik
    }
    required init?(coder: NSCoder) { return nil }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Renk.arka
        tableView.separatorColor = Renk.cizgi
        navigationItem.rightBarButtonItem = UIBarButtonItem(title: "Bitti", style: .done, target: self, action: #selector(bitti))
        veri = hazirla()
    }
    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        yenile()
    }
    /// Seçimlerden sonra satırlar yeni hâliyle yazılır
    func yenile() {
        veri = hazirla()
        tableView.reloadData()
    }
    func ac(_ s: Sayfa) { navigationController?.pushViewController(s, animated: true) }
    @objc private func bitti() { dismiss(animated: true) }

    private final class Anahtar: UISwitch {
        var is_: (() -> Void)?
    }
    @objc private func cevrildi(_ a: UISwitch) { (a as? Anahtar)?.is_?() }

    override func numberOfSections(in tableView: UITableView) -> Int { return veri.count }
    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { return veri[section].satirlar.count }
    override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? { return veri[section].baslik }
    override func tableView(_ tableView: UITableView, titleForFooterInSection section: Int) -> String? { return veri[section].not }
    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let r = veri[indexPath.section].satirlar[indexPath.row]
        let c = UITableViewCell(style: r.deger == nil ? .subtitle : .value1, reuseIdentifier: nil)
        c.backgroundColor = Renk.bar
        let renk = r.tehlike ? Renk.vurgu : Renk.yazi
        let ad = NSMutableAttributedString(string: r.ad, attributes: [.foregroundColor: renk, .font: UIFont.systemFont(ofSize: 16)])
        if let e = r.etiket {
            ad.append(NSAttributedString(string: "  " + e, attributes: [.foregroundColor: Renk.vurgu, .font: UIFont.systemFont(ofSize: 11, weight: .bold)]))
        }
        c.textLabel?.attributedText = ad
        c.textLabel?.numberOfLines = 0
        c.detailTextLabel?.text = r.deger ?? r.alt
        c.detailTextLabel?.textColor = Renk.soluk
        c.detailTextLabel?.numberOfLines = 0
        c.imageView?.image = r.simge.flatMap { UIImage(systemName: $0) }
        c.imageView?.tintColor = r.renk ?? (r.tehlike ? Renk.vurgu : Renk.soluk)
        if let on = r.acik {
            let a = Anahtar()
            a.isOn = on
            a.onTintColor = Renk.vurgu
            a.accessibilityLabel = r.ad
            a.is_ = { [weak self] in if let s = self { r.is_(s) } }
            a.addTarget(self, action: #selector(cevrildi(_:)), for: .valueChanged)
            c.accessoryView = a
            c.selectionStyle = .none
        } else if r.secili {
            c.accessoryType = .checkmark
            c.tintColor = Renk.vurgu
        } else if r.kal, r.deger != nil || r.etiket != nil {
            c.accessoryType = .disclosureIndicator
        }
        let b = UIView()
        b.backgroundColor = Renk.ust
        c.selectedBackgroundView = b
        return c
    }
    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        tableView.deselectRow(at: indexPath, animated: true)
        let r = veri[indexPath.section].satirlar[indexPath.row]
        if r.acik != nil { return }
        if r.kal { return r.is_(self) }
        dismiss(animated: true) { r.is_(self) }
    }

    /// Ekranın altından açılır; iOS 15'te yarım boyda durur ve yukarı çekilir
    static func goster(_ s: Sayfa, _ kim: UIViewController, yarim: Bool) {
        let n = UINavigationController(rootViewController: s)
        if #available(iOS 15.0, *), let p = n.sheetPresentationController {
            p.detents = yarim ? [.medium(), .large()] : [.large()]
            p.prefersGrabberVisible = true
            p.preferredCornerRadius = 22
        }
        kim.present(n, animated: true)
    }
}
