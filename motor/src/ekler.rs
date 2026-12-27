// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Pencerenin eklenti bölümü (BETA): `kizil:eklentiler` sayfası, kurma, arka plan sayfaları, küçük pencere, sağ tık öğeleri.
//! Eklentilerin kendi işi `ekl.rs`'te görülür; burası onun istediklerini sekmelere uygular. Gizli sekmeler ona hiç bildirilmez.
use super::*;
use crate::{ekl::{self, Hub, Out}, eklenti::{self, Level}, own::shell, page::html_escape as e};

/// Küçük pencerenin genişliği
const WIDE: f32 = 420.0;

/// Pencerenin eklentiler için tuttukları
pub(super) struct Addons {
    pub hub: Hub,
    /// Görünmeyen arka plan sayfaları; numara, kapananın geç gelen iletilerini ayırır
    backs: HashMap<String, (u64, page::Worker)>,
    no: u64,
    /// Küçük pencerenin sekmesi ve o açılmadan önceki yan yana görünüm
    small: Option<(u64, Option<Pair>)>,
    /// İndirilen ya da açılan paket bekleniyor
    busy: bool,
}
impl Addons {
    pub fn new() -> Self { Self { hub: Hub::open(store::data().join("eklentiler")), backs: HashMap::new(), no: 0, small: None, busy: false } }
}

/// Mağaza bağlantısı, kimlik, dosya ya da klasör
enum From { Store(Url), Disk(PathBuf) }
fn source(t: &str) -> Result<From, String> {
    let t = t.trim().trim_matches('"');
    if let Some(id) = eklenti::store_id(t) { return Ok(From::Store(eklenti::store_url(&id))) }
    if t.starts_with("http") { return Err("Bu bir Chrome Web Mağazası eklenti bağlantısı değil.".into()) }
    let p = PathBuf::from(t);
    if t.is_empty() || !p.exists() { return Err("Mağaza bağlantısını ya da dosyanın tam yolunu yaz.".into()) }
    Ok(From::Disk(p))
}

fn page(h: &Hub, able: bool, drop_id: &str) -> String {
    let enc = |t: &str| url::form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>();
    let flip = |to: &str, on: bool| format!("<a class=\"sw{}\" href=\"{to}{}\" aria-label=\"{}\"><b></b></a>", if on { " on" } else { "" }, !on as u8, if on { "Kapat" } else { "Aç" });
    let rows: String = h.items.iter().map(|i| {
        let (p, v) = (&i.pack, eklenti::verdict(&i.pack.man));
        let id = enc(&p.id);
        let live = h.on && i.on;
        let pic = p.icon().and_then(|f| Some((p.bytes(&f).filter(|b| b.len() < 300_000)?, f))).map_or("<i class=\"pic\"></i>".into(), |(b, f)| format!("<img class=\"pic\" alt=\"\" src=\"data:{};base64,{}\">", net::type_of(&f), crate::canvas::base64(&b)));
        let state = match v.level { Level::Works => "<span class=\"tag ok\">Çalışması beklenir</span>", Level::Partly => "<span class=\"tag\">Bir bölümü çalışır</span>", Level::No => "<span class=\"tag no\">Kızıl'da çalışmaz</span>" };
        let info = p.man["description"].as_str().unwrap_or("");
        let lacks = if v.lacks.is_empty() { String::new() } else { format!("<p>Kızıl'da olmayanlar: {}</p>", e(&v.lacks.join(", "))) };
        let sees = if v.sees.is_empty() { "<p>Sitelerine kendiliğinden erişmez.</p>".to_string() } else { v.sees.iter().map(|s| format!("<p class=\"see\">{}</p>", e(s))).collect() };
        let mut links = String::new();
        if live && (i.popup().is_some() || p.action().is_object()) { links += "<small>Çalıştırmak için bir sitede sağ tıkla, adını seç</small>" }
        if live && p.options().is_some() { links += &format!("<a href=\"kizil:eklenti-ayar?i={id}\">Seçenekleri</a>") }
        links += &if drop_id == p.id { format!("<span>Eklenti ve kaydettikleri silinsin mi?</span><a href=\"kizil:eklenti-sil?evet=1&i={id}\">Sil</a><a class=\"x\" href=\"kizil:eklentiler\">Vazgeç</a>") } else { format!("<a class=\"x\" href=\"kizil:eklenti-sil?i={id}\">Kaldır</a>") };
        format!("<div class=\"ext\">{pic}<div class=\"in\"><div class=\"nm\">{} <small>{}</small> {state}</div><p>{}</p>{sees}{lacks}<div class=\"go\">{links}</div></div>{}</div>", e(p.name()), e(p.version()), e(info), flip(&format!("kizil:eklenti-ac?i={id}&on="), i.on))
    }).collect();
    let body = if !able { "<p style=\"color:#ffaa3c\">Eklentiler bu bilgisayarda çalışmaz: KızılFire'ın korumalı bölmesi burada açılamıyor.</p>".into() } else {
        let list = if rows.is_empty() { "<p>Henüz eklenti kurmadın.</p>".into() } else { rows };
        format!("<div class=\"set\"><div>Chrome eklentilerini kullan<p>{}</p></div>{}</div>
<h2>Eklenti kur</h2><form class=\"add\" action=\"kizil:eklenti-kur\"><input type=\"text\" name=\"p\" placeholder=\"Chrome Web Mağazası bağlantısını yapıştır\"><button>Kur</button></form>
<p>Bağlantı yerine .crx ya da .zip dosyasının yolunu da yazabilirsin. <a href=\"kizil:eklenti-sec\">Bilgisayardan dosya seç</a></p>
<h2>Kurulu eklentiler</h2>{list}", if h.on { "Açık. Açtığın eklentiler yeni açılan sayfalarda çalışır" } else { "Kapalı. Kurulu eklentilerin hiçbiri çalışmaz" }, flip("kizil:eklenti-hepsi?on=", h.on))
    };
    shell("Eklentiler", &format!("<style>.add{{display:flex;gap:10px}}.add input{{flex:1}}.sw{{flex:none;width:46px;height:26px;border-radius:13px;background:#3a3a49;padding:3px;display:block}}.sw b{{display:block;width:20px;height:20px;border-radius:10px;background:#fff}}.sw.on{{background:#ff3355}}.sw.on b{{margin-left:20px}}
.ext{{display:flex;gap:16px;align-items:flex-start;padding:16px;background:#17171f;border:1px solid #22222d;border-radius:11px;margin:10px 0}}.pic{{flex:none;width:40px;height:40px;border-radius:9px;background:#262632}}img.pic{{background:none}}.in{{flex:1;min-width:0;overflow-wrap:anywhere}}.nm{{font-weight:600}}.nm small{{color:#77778a;font-weight:400;margin:0 6px}}.in p{{font-size:13px;margin:4px 0}}.in p.see{{color:#d9b27a}}.go{{margin-top:8px;font-size:14px}}.go a,.go span,.go small{{margin-right:18px}}.go small{{color:#8f8fa0}}.tag.ok{{background:#12291f;color:#4cc38a}}.tag.no{{background:#262632;color:#a9a9b8}}</style>
<div class=\"wrap\"><h1>Eklentiler <span class=\"tag\">BETA</span></h1>{body}
<h2>Bilmen gerekenler</h2><p>Eklenti çevirici deneme aşamasında; her eklenti çalışmaz. Sayfaya düğme, yazı ya da görünüm ekleyen, çerez kutularını kapatan, not tutan eklentiler en uygun olanlardır.</p>
<p>Reklam engelleyiciler, VPN, tema, ekran kaydı ve bilgisayardaki başka programa bağlanan eklentiler çalışmaz. Reklamları Kızıl kendisi engeller.</p>
<p>Eklentiler yalnızca KızılFire ile açılan sayfalarda çalışır; {} ile açılanlarda ve gizli sekmelerde çalışmaz. Yalnızca güvendiğin eklentiyi aç.</p></div>", web::NAME))
}

impl App {
    /// `kizil:eklenti…` adresleri: gösterilecek sayfa; None: sekmede bir şey değişmez
    pub(super) fn addons(&mut self, i: usize, what: &str, q: &HashMap<String, String>) -> Option<String> {
        let id = q.get("i").cloned().unwrap_or_default();
        let on = q.get("on").is_some_and(|v| v == "1");
        let mut sure = String::new();
        match what {
            "eklenti-hepsi" => { self.adds.hub.switch(on && self.ctx.kutu); self.tell(if self.adds.hub.on { "Eklentiler açıldı" } else { "Eklentiler kapandı" }) }
            "eklenti-ac" => {
                self.adds.hub.turn(&id, on);
                if on { self.tell(if self.adds.hub.on { "Eklenti açıldı. Açık sayfalarda çalışması için onları yenile" } else { "Eklentinin çalışması için üstteki düğmeyi de aç" }) }
            }
            "eklenti-sil" => if q.contains_key("evet") { self.adds.hub.remove(&id); self.tell("Eklenti kaldırıldı") } else { sure = id },
            "eklenti-ayar" => { if let Some(u) = self.adds.hub.item(&id).and_then(|x| Some(x.pack.url(x.pack.options()?))) { self.open(&u, true, None) } return None }
            "eklenti-kur" => { self.fetch_addon(q.get("p").map_or("", |p| p)); return None }
            "eklenti-sec" => {
                let p = self.proxy.clone();
                if let Some(w) = &self.win { secici::pick(w, ".crx,.zip", false, move |l| if let Some(f) = l.first() { drop(p.send_event(Msg::Pack(eklenti::load(f)))) }) }
                return None;
            }
            _ => {}
        }
        self.addons_do();
        if what != "eklentiler" { self.tabs[i].nav = Nav::Same }
        Some(page(&self.adds.hub, self.ctx.kutu, &sure))
    }
    fn fetch_addon(&mut self, t: &str) {
        if self.adds.busy { return self.tell("Önceki eklenti hâlâ iniyor") }
        let from = match source(t) { Ok(f) => f, Err(t) => return self.tell(t) };
        let (net, p) = (self.ctx.net.clone(), self.proxy.clone());
        self.adds.busy = true;
        self.tell("Eklenti alınıyor…");
        self.ctx.rt.spawn(async move {
            let r = match from {
                From::Disk(f) => tokio::task::spawn_blocking(move || eklenti::load(&f)).await.unwrap_or_else(|_| Err("Dosya okunamadı.".into())),
                // Fetch türü çerez göndermez: mağaza kimin indirdiğini görmez
                From::Store(u) => match tokio::time::timeout(Duration::from_secs(120), net.get(Req::new(u, Kind::Fetch, None))).await {
                    Err(_) => Err("İndirme çok uzun sürdü.".into()),
                    Ok(Err(e)) => Err(format!("Mağazaya ulaşılamadı: {e}")),
                    Ok(Ok(r)) if r.status != 200 || r.body.is_empty() => Err("Mağaza bu eklentiyi vermedi. Kaldırılmış ya da ücretli olabilir.".into()),
                    Ok(Ok(r)) => Ok(r.body),
                },
            };
            let _ = p.send_event(Msg::Pack(r));
        });
    }
    /// Alınan paketi kurar
    pub(super) fn got_addon(&mut self, r: Result<Vec<u8>, String>) {
        self.adds.busy = false;
        match r.and_then(|b| self.adds.hub.install(&b)) {
            Ok(id) => {
                let (name, on) = self.adds.hub.item(&id).map_or_else(Default::default, |x| (x.pack.name().to_string(), x.on));
                self.tell(if on { format!("{name} güncellendi") } else { format!("{name} kuruldu. Neye eriştiğine bak, sonra aç") });
            }
            Err(e) => self.tell(format!("Eklenti kurulamadı: {e}")),
        }
        self.addons_do();
        self.refresh("kizil:eklentiler");
    }
    /// Sayfa sekmesi (küçük pencere değil) öndeyse o, değilse yanındaki
    fn front(&self) -> Option<usize> {
        let small = |i: usize| self.adds.small.as_ref().is_some_and(|s| s.0 == self.tabs[i].id);
        [Some(self.cur).filter(|c| *c < self.tabs.len()), self.mate()].into_iter().flatten().find(|i| !small(*i))
    }
    fn press_addon(&mut self, id: &str) {
        let tab = self.front().filter(|i| !self.tabs[*i].quiet).map(|i| self.tabs[i].id);
        if let Some(u) = self.adds.hub.press(id, tab) { self.small(&u) }
        self.addons_do();
    }
    /// Eklentinin küçük penceresi sayfanın sağında açılır; başka sekmeye geçince kapanır
    fn small(&mut self, u: &str) {
        self.shut_small();
        let Some(c) = self.front().filter(|c| !self.tabs[*c].quiet) else { return self.tell("Eklentiler gizli sekmelerde çalışmaz") };
        if self.cur != c { self.aim(c) }
        let (a, was) = (self.tabs[c].id, self.pair);
        if let Some(m) = self.mate() { self.pair = None; self.hide(m) }
        self.pair = None;
        self.open_as(u, true, None, false);
        let b = self.tabs[self.cur].id;
        self.adds.small = Some((b, was));
        self.pair = Some(Pair { a, b, at: clamp_split(1.0 - WIDE / self.size().0) });
        self.show(self.cur);
        self.fit();
    }
    fn shut_small(&mut self) {
        let Some((id, was)) = self.adds.small.take() else { return };
        if let Some(i) = self.index(id) { self.shut(i); self.closed.pop(); }
        self.unsmall(was)
    }
    /// Küçük pencere kapandı: önceki yan yana görünüm geri gelir
    fn unsmall(&mut self, was: Option<Pair>) {
        let Some(p) = was.filter(|p| self.pair.is_none() && self.index(p.a).is_some() && self.index(p.b).is_some()) else { return };
        self.pair = Some(p);
        if self.mate().is_some() { self.show(self.cur); self.fit() }
    }
    /// Oturuma yazılmayacak sekme
    pub(super) fn is_small(&self, id: u64) -> bool { self.adds.small.as_ref().is_some_and(|s| s.0 == id) }
    /// Adres bir eklentinin sayfasıysa eklentinin adı
    pub(super) fn addon_name(&self, u: &str) -> Option<String> {
        if !u.contains(".eklenti") { return None }
        let u = Url::parse(u).ok()?;
        let id = eklenti::owner(&u)?;
        self.adds.hub.items.iter().find(|i| i.pack.id == id).map(|i| i.pack.name().to_string())
    }
    /// Sağ tık menüsünün eklenti satırları: düğmesi olan açık eklentiler, sonra kendi ekledikleri
    pub(super) fn addon_items(&self, c: usize, link: Option<&str>) -> Vec<(String, Do)> {
        let t = &self.tabs[c];
        if !self.adds.hub.on || t.quiet || t.eng || t.own { return vec![] }
        let words = if t.sel.is_some() { self.selected() } else { String::new() };
        let mut on = vec!["page"];
        let mut info = json!({});
        if let Some(l) = link { on = vec!["link"]; info["linkUrl"] = l.into() }
        if !words.is_empty() { on.push("selection"); info["selectionText"] = words.chars().take(4000).collect::<String>().into() }
        let short: String = words.chars().take(24).collect();
        let runs = self.adds.hub.items.iter().filter(|i| i.on && i.pack.action().is_object()).take(12).map(|i| (format!("Eklenti: {}", i.pack.name()), Do::Ext(i.pack.id.clone(), json!(null), json!(null))));
        runs.chain(self.adds.hub.menu(&t.url, &on).into_iter().take(12).map(|(id, item, n)| (n.replace("%s", &short), Do::Ext(id, item, info.clone())))).collect()
    }
    pub(super) fn pick_addon(&mut self, id: &str, item: &serde_json::Value, info: serde_json::Value) {
        if item.is_null() { return self.press_addon(id) }
        let t = self.tabs[self.cur].id;
        self.adds.hub.pick(id, item, t, info);
        self.addons_do();
    }
    /// Sekmedeki eklenti kodundan gelen ileti
    pub(super) fn hear_addon(&mut self, i: usize, id: &str, url: &str, t: &str) {
        if self.tabs[i].quiet { return }
        // Sayfanın sekmesi eklentiye bildirilmeden iletisi işlenmesin
        self.sync_addons();
        let at = ekl::Place::Tab(self.tabs[i].id);
        self.adds.hub.hear(at, id, url, t);
        self.addons_do();
    }
    /// Arka plan sayfasından gelen
    pub(super) fn back_addon(&mut self, id: String, no: u64, ev: Ev) {
        if self.adds.backs.get(&id).is_none_or(|b| b.0 != no) { return }
        match ev {
            Ev::Ext(x, url, t) if x == id => self.adds.hub.hear(ekl::Place::Back(id), &x, &url, &t),
            Ev::Error(_, m) => { store::log(&format!("eklenti {id}: arka plan sayfası açılmadı: {m}")); self.fall_addon(&id) }
            Ev::Crash => { store::log(&format!("eklenti {id}: arka plan sayfası çöktü")); self.fall_addon(&id) }
            _ => return,
        }
        self.addons_do();
    }
    fn fall_addon(&mut self, id: &str) {
        self.adds.backs.remove(id);
        self.adds.hub.left(&ekl::Place::Back(id.into()));
    }
    /// Sekmedeki belge değişti
    pub(super) fn left_addon(&mut self, id: u64) {
        self.adds.hub.left(&ekl::Place::Tab(id));
        self.addons_do();
    }
    /// Sekmelerin son hâlini eklentilere bildirir
    fn sync_addons(&mut self) {
        if !self.adds.hub.on { return }
        let cur = self.front();
        let l = self.tabs.iter().enumerate().filter(|(_, t)| !t.quiet && !self.is_small(t.id)).map(|(i, t)| ekl::Tab { id: t.id, url: t.url.clone(), title: t.title.clone(), active: Some(i) == cur, loading: t.load < 1.0, pinned: t.pin }).collect();
        self.adds.hub.sync(l);
    }
    /// Her olaydan sonra: sekme haberleri, zamanlayıcılar. Döner: bir sonraki bakılacak an
    pub(super) fn addons_tick(&mut self) -> Option<Instant> {
        if let Some((id, was)) = self.adds.small {
            match self.index(id) { None => { self.adds.small = None; self.unsmall(was) } Some(i) if !self.seen(i) => self.shut_small(), _ => {} }
        }
        self.sync_addons();
        if self.adds.hub.due().is_some_and(|d| d <= Instant::now()) { self.adds.hub.tick() }
        self.addons_do();
        self.adds.hub.due()
    }
    /// Eklentilerin istediklerini yapar
    pub(super) fn addons_do(&mut self) {
        for _ in 0..8 {
            let l = self.adds.hub.take();
            if l.is_empty() { return }
            for o in l { self.addon_out(o) }
        }
    }
    fn addon_out(&mut self, o: Out) {
        match o {
            Out::Send(ekl::Place::Tab(t), c) => if let Some(i) = self.index(t).filter(|i| !self.tabs[*i].quiet) { self.send(i, c) },
            Out::Send(ekl::Place::Back(id), c) => if let Some(b) = self.adds.backs.get(&id) { let _ = b.1.send(c); },
            Out::Back(id, u) => {
                self.adds.no += 1;
                let (p, no, x) = (self.proxy.clone(), self.adds.no, id.clone());
                let w = page::start(self.ctx.clone(), false, move |e| if matches!(e, Ev::Ext(..) | Ev::Error(..) | Ev::Crash) { drop(p.send_event(Msg::Back(x.clone(), no, e))) });
                let _ = w.send(Cmd::Show(false));
                let _ = w.send(Cmd::Go(Req::new(u, Kind::Page, None)));
                self.adds.backs.insert(id, (no, w));
            }
            Out::Shut(ekl::Place::Back(id)) => { self.adds.backs.remove(&id); }
            Out::Shut(ekl::Place::Tab(t)) => if self.is_small(t) { self.shut_small() } else if let Some(i) = self.index(t).filter(|i| !self.tabs[*i].quiet && !self.tabs[*i].pin) { self.shut(i) },
            // Eklenti yalnızca siteleri ve kendi sayfalarını açabilir, programın sayfalarını değil
            Out::Open(u, show) => if matches!(u.scheme(), "http" | "https") && self.tabs.len() < 200 { self.open(u.as_str(), show, None) },
            Out::Go(t, u) => if let Some(i) = self.index(t).filter(|_| matches!(u.scheme(), "http" | "https")) { self.wake(i); self.tabs[i].nav = Nav::New; self.load(i, u.as_str()) },
            Out::Hop(t, d) => if self.index(t) == Some(self.cur) { self.hop(d as isize) },
            Out::Reload(t) => if let Some(i) = self.index(t) { if let Some(v) = &self.tabs[i].web { v.reload() } else if self.tabs[i].tx.is_some() { let u = self.tabs[i].url.clone(); self.tabs[i].nav = Nav::Same; self.load(i, &u) } },
            Out::Show(t) => if let Some(i) = self.index(t) { self.show(i) },
            Out::Popup(id) => if let Some(u) = self.adds.hub.item(&id).and_then(|i| i.popup()) { self.small(&u) },
            Out::Tell(t) => self.tell(t),
            Out::Kit => self.ctx.net.equip(self.adds.hub.kit()),
        }
    }
    /// Program açılırken; korumalı bölme yoksa eklentiler hiç başlamaz
    pub(super) fn begin_addons(&mut self) {
        if !self.ctx.kutu { self.adds.hub.on = false; return }
        self.ctx.net.equip(self.adds.hub.kit());
        if self.adds.hub.on { self.adds.hub.begin() }
        self.addons_do();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn section() {
        let root = eklenti::tests::room("bolum");
        let mut h = Hub::open(root.clone());
        assert!(!h.on);
        let t = page(&h, true, "");
        assert!(t.contains("BETA") && t.contains("Kapalı. Kurulu") && t.contains("eklenti-hepsi?on=1"));
        assert!(!page(&h, false, "").contains("eklenti-hepsi"));
        let id = h.install(&eklenti::tests::zip(&[("manifest.json", r#"{"manifest_version":3,"name":"<b>Dene","version":"1.2","permissions":["tabs"],"content_scripts":[{"matches":["<all_urls>"],"js":["a.js"]}]}"#), ("a.js", "1")])).unwrap();
        // Yeni eklenti kapalı gelir, adı sayfaya öğe olarak giremez
        let t = page(&h, true, "");
        assert!(!h.items[0].on && t.contains("&lt;b&gt;Dene") && t.contains("bütün siteleri okuyup") && t.contains(&format!("eklenti-ac?i={id}&on=1")));
        assert!(page(&h, true, &id).contains("evet=1"));
        let _ = std::fs::remove_dir_all(root);
        assert!(matches!(source("https://chromewebstore.google.com/detail/ad/abcdefghijklmnopabcdefghijklmnop?hl=tr"), Ok(From::Store(_))));
        assert!(source("https://ornek.com").is_err() && source("").is_err() && source("/yok/boyle.crx").is_err());
    }
}
