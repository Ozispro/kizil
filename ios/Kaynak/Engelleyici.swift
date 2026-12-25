// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import WebKit

/// Reklam engelleyici: masaüstü sürümüyle aynı listelerden üretilmiş kurallar, WebKit'in içinde çalışır.
/// Listeler GPL-3.0'dır ve uygulamanın parçası değildir: açık depodan indirilir, bir kez derlenir,
/// sonrasında WebKit diskteki hâlini kullanır. Uygulama güncellenince yenisi alınır.
final class Engelleyici {
    static let shared = Engelleyici()
    private(set) var list: WKContentRuleList?
    private(set) var durum = "Hazırlanıyor"
    var ready: (() -> Void)?

    private static let adres = URL(string: "https://raw.githubusercontent.com/Ozispro/kizil/main/listeler/ios-kurallar.json")!

    func start() {
        guard let store = WKContentRuleListStore.default() else { return }
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "1"
        let id = "kizil-liste-" + version
        store.lookUpContentRuleList(forIdentifier: id) { found, _ in
            DispatchQueue.main.async {
                if let l = found { return self.done(l, nil) }
                self.durum = "Liste indiriliyor"
                URLSession.shared.dataTask(with: Engelleyici.adres) { d, r, error in
                    guard (r as? HTTPURLResponse)?.statusCode == 200, let text = d.flatMap({ String(data: $0, encoding: .utf8) }) else {
                        return DispatchQueue.main.async { self.done(nil, error) }
                    }
                    DispatchQueue.main.async {
                        store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: text) { made, error in
                            DispatchQueue.main.async { self.done(made, error) }
                        }
                    }
                }.resume()
            }
        }
    }

    private func done(_ l: WKContentRuleList?, _ e: Error?) {
        list = l
        durum = l == nil ? "Liste alınamadı: \(e?.localizedDescription ?? "sunucu yanıt vermedi")" : "Açık"
        ready?()
    }

    /// YouTube oynatıcı yanıtından reklamları çıkarır. Eski Safari için `?.` kullanılmaz.
    static let youtube = """
    (function(){
      if(!/(^|\\.)youtube(-nocookie)?\\.com$/.test(location.hostname))return;
      function cut(o){if(o&&typeof o==='object'){['adPlacements','playerAds','adSlots','adBreakHeartbeatParams'].forEach(function(k){if(k in o)delete o[k]});if(o.playerResponse)cut(o.playerResponse);if(Array.isArray(o))o.forEach(function(x){if(x&&x.playerResponse)cut(x)})}return o}
      JSON.parse=new Proxy(JSON.parse,{apply:function(t,a,b){return cut(Reflect.apply(t,a,b))}});
      Response.prototype.json=new Proxy(Response.prototype.json,{apply:function(t,a,b){return Reflect.apply(t,a,b).then(cut)}});
      var first;Object.defineProperty(window,'ytInitialPlayerResponse',{configurable:true,get:function(){return first},set:function(v){first=cut(v)}});
    })();
    """
}
