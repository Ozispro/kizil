// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
import WebKit

/// Reklam engelleyici: masaüstü sürümüyle aynı listelerden üretilmiş kurallar, WebKit'in içinde çalışır.
/// Kurallar ilk açılışta bir kez derlenir, sonrasında WebKit diskteki hâlini kullanır.
final class Engelleyici {
    static let shared = Engelleyici()
    private(set) var list: WKContentRuleList?
    private(set) var durum = "Hazırlanıyor"
    var ready: (() -> Void)?

    func start() {
        guard let store = WKContentRuleListStore.default() else { return }
        let version = Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "1"
        let id = "kizil-" + version
        store.lookUpContentRuleList(forIdentifier: id) { found, _ in
            DispatchQueue.main.async {
                if let l = found { return self.done(l, nil) }
                DispatchQueue.global(qos: .utility).async {
                    guard let u = Bundle.main.url(forResource: "kurallar", withExtension: "json"), let text = try? String(contentsOf: u, encoding: .utf8) else { return }
                    DispatchQueue.main.async {
                        store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: text) { made, error in
                            DispatchQueue.main.async { self.done(made, error) }
                        }
                    }
                }
            }
        }
    }

    private func done(_ l: WKContentRuleList?, _ e: Error?) {
        list = l
        durum = l == nil ? "Kurulamadı: \(e?.localizedDescription ?? "bilinmeyen hata")" : "Açık"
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
