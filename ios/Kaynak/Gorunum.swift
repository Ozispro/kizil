// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import UIKit

enum Renk {
    static func hex(_ v: Int) -> UIColor {
        return UIColor(red: CGFloat((v >> 16) & 255) / 255, green: CGFloat((v >> 8) & 255) / 255, blue: CGFloat(v & 255) / 255, alpha: 1)
    }
    static let arka = hex(0x0E0B12)
    static let bar = hex(0x17121E)
    static let ust = hex(0x231B2D)
    static let cizgi = hex(0x322740)
    static let yazi = hex(0xF0EAF5)
    static let soluk = hex(0xA294B3)
    static let kizil = hex(0xFF3355)
    /// Ayarlardan seçilen vurgu rengi; seçilmediyse Kızıl'ın kendi rengi
    static var vurgu: UIColor { return Store.shared.s.renk.map(hex) ?? kizil }
    static let vurgular: [(String, Int?)] = [("Kızıl", nil), ("Turuncu", 0xFF8A2B), ("Altın", 0xE8B931), ("Yeşil", 0x3CC47C), ("Turkuaz", 0x2CC4C9), ("Mavi", 0x4C8DFF), ("Mor", 0x9B7BFF), ("Pembe", 0xFF6FB5)]
    static let gizli = hex(0x9B7BFF)

    static func site(_ host: String) -> UIColor {
        var n = 0
        for c in host.unicodeScalars { n = (n * 31 + Int(c.value)) % 360 }
        return UIColor(hue: CGFloat(n) / 360, saturation: 0.6, brightness: 0.6, alpha: 1)
    }
}

/// Çubukların simgeleri elle çizilir; menüdekiler sistemin simgeleridir
enum Simge {
    case geri, ileri, arti, kapat, menu, sekmeler, yenile, kalkan

    var image: UIImage {
        let f = UIGraphicsImageRenderer(size: CGSize(width: 24, height: 24))
        return f.image { _ in
            let p = UIBezierPath()
            func line(_ pts: [(CGFloat, CGFloat)]) {
                for (i, q) in pts.enumerated() {
                    let c = CGPoint(x: q.0, y: q.1)
                    if i == 0 { p.move(to: c) } else { p.addLine(to: c) }
                }
            }
            switch self {
            case .geri: line([(15, 4.5), (7.5, 12), (15, 19.5)])
            case .ileri: line([(9, 4.5), (16.5, 12), (9, 19.5)])
            case .arti:
                line([(12, 5), (12, 19)])
                line([(5, 12), (19, 12)])
            case .kapat:
                line([(7, 7), (17, 17)])
                line([(17, 7), (7, 17)])
            case .menu:
                line([(4.5, 7), (19.5, 7)])
                line([(4.5, 12), (19.5, 12)])
                line([(4.5, 17), (19.5, 17)])
            case .sekmeler: p.append(UIBezierPath(roundedRect: CGRect(x: 4, y: 4, width: 16, height: 16), cornerRadius: 4))
            case .yenile:
                p.addArc(withCenter: CGPoint(x: 12, y: 12), radius: 7, startAngle: -0.6, endAngle: 4.6, clockwise: true)
                line([(12, 1.5), (11.2, 5), (14.5, 6.6)])
            case .kalkan:
                line([(12, 3), (19, 6), (19, 12)])
                p.addQuadCurve(to: CGPoint(x: 12, y: 21), controlPoint: CGPoint(x: 18, y: 18.5))
                p.addQuadCurve(to: CGPoint(x: 5, y: 12), controlPoint: CGPoint(x: 6, y: 18.5))
                p.addLine(to: CGPoint(x: 5, y: 6))
                p.close()
            }
            p.lineWidth = 2
            p.lineCapStyle = .round
            p.lineJoinStyle = .round
            UIColor.black.setStroke()
            p.stroke()
        }.withRenderingMode(.alwaysTemplate)
    }
}

/// Basınca hafifçe küçülen düğme
final class Dugme: UIButton {
    var action: (() -> Void)?

    convenience init(_ icon: Simge, _ label: String, _ action: @escaping () -> Void) {
        self.init(frame: .zero)
        self.action = action
        setImage(icon.image, for: .normal)
        tintColor = Renk.yazi
        accessibilityLabel = label
        addTarget(self, action: #selector(tap), for: .touchUpInside)
    }
    @objc private func tap() { action?() }
    override var isHighlighted: Bool {
        didSet {
            UIView.animate(withDuration: 0.18, delay: 0, options: [.allowUserInteraction, .beginFromCurrentState], animations: {
                self.transform = self.isHighlighted ? CGAffineTransform(scaleX: 0.86, y: 0.86) : .identity
            })
        }
    }
    override var isEnabled: Bool { didSet { alpha = isEnabled ? 1 : 0.3 } }
}

/// Sitenin baş harfini gösteren kutucuk
final class Kutucuk: UICollectionViewCell {
    let letter = UILabel()
    let name = UILabel()

    override init(frame: CGRect) {
        super.init(frame: frame)
        letter.textAlignment = .center
        letter.font = .systemFont(ofSize: 24, weight: .bold)
        letter.textColor = .white
        letter.layer.cornerRadius = 16
        letter.clipsToBounds = true
        name.textAlignment = .center
        name.font = .systemFont(ofSize: 12)
        name.textColor = Renk.yazi
        contentView.addSubview(letter)
        contentView.addSubview(name)
    }
    required init?(coder: NSCoder) { fatalError("kullanılmıyor") }

    override func layoutSubviews() {
        super.layoutSubviews()
        letter.frame = CGRect(x: (bounds.width - 60) / 2, y: 0, width: 60, height: 60)
        name.frame = CGRect(x: 0, y: 66, width: bounds.width, height: 18)
    }
    override var isHighlighted: Bool {
        didSet { UIView.animate(withDuration: 0.15) { self.letter.transform = self.isHighlighted ? CGAffineTransform(scaleX: 0.9, y: 0.9) : .identity } }
    }
}

/// Geçmiş, yer imleri ve sekmeler için ortak liste ekranı
final class Liste: UITableViewController, UISearchBarDelegate {
    struct Satir {
        var title: String
        var detail: String
        var on = false
    }
    var rows: () -> [Satir] = { [] }
    var pick: (Int) -> Void = { _ in }
    var remove: ((Int) -> Void)?
    var bos = "Burada henüz bir şey yok."
    /// Üstte arama kutusu dursun mu?
    var ara: String?
    private var aranan = ""
    /// Görünen satırlar ve asıl listedeki yerleri
    private var data: [(Int, Satir)] = []

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Renk.arka
        tableView.separatorColor = Renk.cizgi
        tableView.tableFooterView = UIView()
        navigationItem.leftBarButtonItem = UIBarButtonItem(title: "Kapat", style: .done, target: self, action: #selector(done))
        if let a = ara {
            let b = UISearchBar(frame: CGRect(x: 0, y: 0, width: view.bounds.width, height: 52))
            b.placeholder = a
            b.searchBarStyle = .minimal
            b.barStyle = .black
            b.autocapitalizationType = .none
            b.autocorrectionType = .no
            b.delegate = self
            tableView.tableHeaderView = b
            tableView.keyboardDismissMode = .onDrag
        }
        refresh()
    }
    func refresh() {
        let q = Liste.duz(aranan)
        data = rows().enumerated().filter { q.isEmpty || Liste.duz($0.element.title + " " + $0.element.detail).contains(q) }.map { ($0.offset, $0.element) }
        let l = UILabel()
        l.text = aranan.isEmpty ? bos : "Bulunamadı."
        l.textColor = Renk.soluk
        l.textAlignment = .center
        l.numberOfLines = 0
        tableView.backgroundView = data.isEmpty ? l : nil
        tableView.reloadData()
    }
    @objc private func done() { dismiss(animated: true) }
    /// Türkçe harfler ve büyüklük fark etmez: "sinif" yazan "SINIF"ı da bulur
    private static func duz(_ s: String) -> String {
        return s.replacingOccurrences(of: "ı", with: "i").folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
    }
    func searchBar(_ searchBar: UISearchBar, textDidChange searchText: String) {
        aranan = searchText.trimmingCharacters(in: .whitespaces)
        refresh()
    }
    func searchBarSearchButtonClicked(_ searchBar: UISearchBar) { searchBar.resignFirstResponder() }

    override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { return data.count }
    override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let c = tableView.dequeueReusableCell(withIdentifier: "s") ?? UITableViewCell(style: .subtitle, reuseIdentifier: "s")
        let r = data[indexPath.row].1
        c.backgroundColor = r.on ? Renk.ust : Renk.arka
        c.textLabel?.text = r.title
        c.textLabel?.textColor = r.on ? Renk.vurgu : Renk.yazi
        c.detailTextLabel?.text = r.detail
        c.detailTextLabel?.textColor = Renk.soluk
        let b = UIView()
        b.backgroundColor = Renk.ust
        c.selectedBackgroundView = b
        return c
    }
    override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        let i = data[indexPath.row].0
        dismiss(animated: true) { self.pick(i) }
    }
    override func tableView(_ tableView: UITableView, canEditRowAt indexPath: IndexPath) -> Bool { return remove != nil }
    override func tableView(_ tableView: UITableView, commit editingStyle: UITableViewCell.EditingStyle, forRowAt indexPath: IndexPath) {
        if editingStyle == .delete, indexPath.row < data.count {
            remove?(data[indexPath.row].0)
            // Kalanların asıl listedeki yerleri değişti
            refresh()
        }
    }
}
