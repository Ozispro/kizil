// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Programın kendi sayfaları (başlangıç, yer imleri, geçmiş, ayarlar…). Hepsi kendi motorumuzla çizilir.
use crate::{import::Profile, page::html_escape as e, store::Store, web, VERSION};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub const LOGO: &str = include_str!("../assets/logo.svg");

const CSS: &str = "*{box-sizing:border-box}html{background:#0d0d12;color:#ececf2;font-family:'Segoe UI',system-ui,sans-serif;font-size:15px;line-height:1.5}body{margin:0;min-height:100vh}
a{color:#ff6b84;text-decoration:none}h1{font-size:26px;font-weight:600;margin:0 0 6px}h2{font-size:16px;margin:26px 0 8px;font-weight:600}.wrap{max-width:860px;margin:0 auto;padding:34px 24px 60px}p{margin:6px 0;color:#a9a9b8}
.row{display:flex;gap:12px;align-items:center;padding:9px 14px;border-radius:9px;background:#17171f;margin:6px 0;border:1px solid #22222d}.row a.t{flex:1;color:#ececf2;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}.row small{color:#77778a;max-width:260px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.x{color:#77778a}input[type=text],input[type=password],select{background:#1b1b25;color:#ececf2;border:1px solid #32323f;border-radius:9px;padding:9px 12px;font-size:15px;font-family:'Segoe UI',system-ui,sans-serif}
button,.btn{background:#ff3355;color:white;border:0;border-radius:9px;padding:9px 18px;font-size:15px;font-family:'Segoe UI',system-ui,sans-serif;display:inline-block}.btn.g{background:#262632;color:#ececf2}
label{color:#ececf2}.set{display:flex;align-items:center;gap:14px;padding:12px 16px;background:#17171f;border:1px solid #22222d;border-radius:11px;margin:8px 0}.set div{flex:1}.set p{margin:0;font-size:13px}.set select{width:250px}.set input[type=checkbox]{width:18px;height:18px;background:#1b1b25;border:1px solid #55556a}
.tag{display:inline-block;background:#2a1119;color:#ff6b84;border-radius:20px;padding:2px 11px;font-size:13px}";

fn shell(title: &str, body: &str) -> String {
    format!("<!doctype html><html lang=\"tr\"><title>{}</title><style>{CSS}</style><body>{body}", e(title))
}
fn host(u: &str) -> String {
    url::Url::parse(u).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()
}

pub fn start(s: &Store) -> String {
    const C: [&str; 8] = ["#ff3355", "#ff7a2f", "#8b5cf6", "#2f9bff", "#17b890", "#e0457b", "#d9a514", "#5b6bff"];
    let tiles: String = s.list("marks").iter().take(18).map(|(u, n)| {
        let h = host(u);
        let n = if n.is_empty() { &h } else { n };
        let k = h.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 8;
        format!("<a class=\"d\" href=\"{}\"><b style=\"background:{}\">{}</b><span>{}</span></a>", e(u), C[k], e(&h.chars().next().unwrap_or('?').to_uppercase().to_string()), e(n))
    }).collect();
    shell("Hızlı erişim", &format!("<style>html{{background:#0d0d12 linear-gradient(180deg,#26101a 0,#0d0d12 420px) no-repeat}}
.top{{text-align:center;padding:60px 20px 0}}.top svg{{width:92px;height:92px}}.top h1{{font-size:30px;letter-spacing:.5px;margin:10px 0 2px}}
form{{display:flex;max-width:620px;margin:26px auto 40px;background:#1a1a24;border:1px solid #34343f;border-radius:26px;padding:5px 5px 5px 8px}}form input{{flex:1;min-width:0;background:none!important;border:0!important}}form button{{border-radius:22px}}
.g{{display:grid;grid-template-columns:repeat(auto-fill,minmax(128px,1fr));gap:14px;max-width:900px;margin:0 auto;padding:0 24px 40px}}.d{{background:#17171f;border:1px solid #23232e;border-radius:14px;padding:18px 10px 14px;text-align:center;color:#d9d9e2}}
.d b{{display:block;width:44px;height:44px;line-height:44px;border-radius:12px;color:white;margin:0 auto 10px;font-size:20px;font-weight:600}}.d span{{display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;font-size:13px}}
.f{{text-align:center;color:#6c6c7e;font-size:13px;padding-bottom:30px}}</style>
<div class=\"top\">{LOGO}<h1>Kızıl</h1><span class=\"tag\">{VERSION}</span></div><div style=\"padding:0 24px\"><form action=\"kizil:ara\"><input type=\"text\" name=\"q\" placeholder=\"Ara ya da adres yaz\"><button>Ara</button></form></div><div class=\"g\">{tiles}</div>
<div class=\"f\"><a href=\"kizil:yerimleri\">Yer imleri</a> · <a href=\"kizil:gecmis\">Geçmiş</a> · <a href=\"kizil:indirilenler\">İndirilenler</a> · <a href=\"kizil:sifreler\">Şifreler</a> · <a href=\"kizil:aktar\">Tarayıcından aktar</a> · <a href=\"kizil:ayarlar\">Ayarlar</a> · <a href=\"kizil:kilavuz\">Kılavuz</a> · <a href=\"kizil:hakkinda\">Hakkında</a></div>"))
}

fn enc(u: &str) -> String {
    url::form_urlencoded::byte_serialize(u.as_bytes()).collect()
}

/// Gizli sekmenin başlangıç sayfası
pub fn quiet() -> String {
    shell("Gizli sekme", &format!("<style>html{{background:#0d0d12 linear-gradient(180deg,#1d1436 0,#0d0d12 420px) no-repeat}}form{{display:flex;margin:24px 0 30px;background:#1a1a24;border:1px solid #3d3360;border-radius:26px;padding:5px 5px 5px 8px}}form input{{flex:1;min-width:0;background:none!important;border:0!important}}form button{{border-radius:22px;background:#8b5cf6}}li{{margin:6px 0;color:#c4c4d0}}</style>
<div class=\"wrap\" style=\"max-width:680px;padding-top:70px\"><h1>Gizli sekme</h1><p>Burada açtığın siteler geçmişe yazılmaz ve program kapanınca geri gelmez.</p>
<form action=\"kizil:ara\"><input type=\"text\" name=\"q\" placeholder=\"Ara ya da adres yaz\"><button>Ara</button></form>
<h2>Ne silinir?</h2><ul><li>Çerezler ve açtığın oturumlar, son gizli sekme kapanınca silinir. Öteki sekmelerdeki oturumların burada görünmez.</li></ul>
<h2>Ne kalır?</h2><ul><li>İndirdiğin dosyalar ve eklediğin yer imleri kalır.</li><li>Gizli sekme seni internette görünmez yapmaz: girdiğin siteler, okulun ya da internet sağlayıcın bağlantını yine görebilir.</li></ul></div>"))
}

/// Kayıtlı girişler. Şifrelerin kendisi sayfaya hiç yazılmaz.
pub fn logins(names: &BTreeMap<String, Vec<String>>, fault: Option<&str>, files: &[PathBuf], done: Option<&Path>, sure: bool) -> String {
    let rows: String = names.iter().flat_map(|(h, l)| l.iter().map(move |n| (h, n))).take(1000).map(|(h, n)| {
        let q = format!("h={}&amp;n={}", enc(h), enc(n));
        format!("<div class=\"row\"><a class=\"t\" href=\"https://{0}/\">{0}</a><small>{1}</small><a href=\"kizil:sifre-kopyala?{q}\">Şifreyi kopyala</a><a class=\"x\" href=\"kizil:sifre-sil?{q}\">Sil</a></div>", e(h), e(if n.is_empty() { "(kullanıcı adı yok)" } else { n }))
    }).collect();
    let show = |p: &Path| e(&p.to_string_lossy());
    let found: String = files.iter().filter(|f| Some(f.as_path()) != done).map(|f| format!("<div class=\"row\"><a class=\"t\">{}</a><a href=\"kizil:sifre-csv?p={}\">Aktar</a></div>", show(f), enc(&f.to_string_lossy()))).collect();
    let after = done.map_or(String::new(), |p| format!("<div class=\"set\"><div>Aktarılan dosyayı sil<p>{} içinde şifrelerin herkesin okuyabileceği biçimde duruyor.</p></div><a class=\"btn\" href=\"kizil:sifre-csv-sil\">Dosyayı sil</a></div>", show(p)));
    let all = if let Some(t) = fault { format!("<p style=\"color:#ffaa3c\">{}</p>", e(t)) } else if rows.is_empty() { "<p>Henüz kayıtlı giriş yok.</p>".to_string() } else { format!("{rows}{}", if sure { "<div class=\"set\"><div>Bütün kayıtlı girişler silinsin mi?<p>Geri alınamaz</p></div><a class=\"btn\" href=\"kizil:sifreler-sil?evet=1\">Hepsini sil</a><a class=\"btn g\" href=\"kizil:sifreler\">Vazgeç</a></div>" } else { "<p><a class=\"x\" href=\"kizil:sifreler-sil\">Bütün kayıtlı girişleri sil</a></p>" }) };
    shell("Kayıtlı şifreler", &format!("<style>.add{{display:flex;gap:10px;flex-wrap:wrap}}.add input{{flex:1;min-width:150px}}</style><div class=\"wrap\"><h1>Kayıtlı şifreler</h1><p>Bir sitenin girişi kayıtlıysa adres çubuğunda anahtar simgesi çıkar; basınca kutular doldurulur. Şifreler bu bilgisayarda şifreli durur.</p>{after}
<h2>Kayıtlı girişler</h2>{all}
<h2>Elle ekle</h2><form class=\"add\" action=\"kizil:sifre-ekle\"><input type=\"text\" name=\"site\" placeholder=\"Site (ornek.com)\"><input type=\"text\" name=\"n\" placeholder=\"Kullanıcı adı\"><input type=\"password\" name=\"p\" placeholder=\"Şifre\"><button>Kaydet</button></form>
<h2>Başka tarayıcıdan aktar</h2><p>Eski tarayıcının şifre ayarlarında \"Şifreleri dışa aktar\" de ve CSV dosyasını İndirilenler, Belgeler ya da Masaüstü klasörüne kaydet. Sonra bu sayfayı yenile.</p>{found}
<form class=\"add\" action=\"kizil:sifre-csv\"><input type=\"text\" name=\"p\" placeholder=\"Dosya başka yerdeyse tam yolunu yaz\"><button>Aktar</button></form></div>"))
}

/// Başka tarayıcıdan aktarma. `None`: hâlâ aranıyor
pub fn import(l: Option<&[Profile]>) -> String {
    let body = match l {
        None => "<p>Bilgisayarındaki tarayıcılar aranıyor…</p>".to_string(),
        Some([]) => "<p>Aktarılabilecek bir tarayıcı bulunamadı.</p><p><a class=\"btn g\" href=\"kizil:aktar-yenile\">Yeniden ara</a></p>".into(),
        Some(l) => {
            let o: String = l.iter().enumerate().map(|(i, p)| format!("<option value=\"{i}\">{}</option>", e(&p.name))).collect();
            let c = |k: &str, t: &str, d: &str, on: bool| format!("<label class=\"set\"><div>{t}<p>{d}</p></div><input type=\"checkbox\" name=\"{k}\"{}></label>", if on { " checked" } else { "" });
            format!("<form action=\"kizil:aktar-al\"><div class=\"set\"><div>Hangi tarayıcı?<p>O tarayıcıdaki hiçbir şey değişmez ya da silinmez</p></div><select name=\"i\">{o}</select></div>{}{}{}<p style=\"margin-top:20px\"><button>Aktar</button> &nbsp; <a class=\"btn g\" href=\"kizil:aktar-yenile\">Yeniden ara</a></p></form>",
                c("marks", "Yer imleri", "Var olanlar yinelenmez", true), c("visits", "Geçmiş", "En yeni 1500 kayıt", true), c("tabs", "Açık sekmeler", "Tıklayana kadar yüklenmez. Firefox'ta desteklenmez", false))
        }
    };
    shell("Başka tarayıcıdan aktar", &format!("<div class=\"wrap\"><h1>Başka tarayıcıdan aktar</h1>{body}<h2>Şifreler</h2><p>Tarayıcılar şifreleri kendileri kilitlediği için buradan alınamaz. <a href=\"kizil:sifreler\">Kayıtlı şifreler</a> sayfasında dosyayla aktarabilirsin.</p></div>"))
}

pub fn links(s: &Store, key: &str, title: &str, empty: &str, drop: &str) -> String {
    let l = s.list(key);
    let rows: String = l.iter().take(600).map(|(u, n)| format!("<div class=\"row\"><a class=\"t\" href=\"{0}\">{1}</a><small>{2}</small><a class=\"x\" href=\"kizil:{drop}?u={3}\">Sil</a></div>", e(u), e(if n.is_empty() { u } else { n }), e(&host(u)), url::form_urlencoded::byte_serialize(u.as_bytes()).collect::<String>())).collect();
    let clear = if key == "visits" && !l.is_empty() { "<p><a class=\"btn g\" href=\"kizil:gecmisi-sil\">Geçmişi temizle</a></p>" } else { "" };
    shell(title, &format!("<div class=\"wrap\"><h1>{title}</h1>{clear}{}</div>", if rows.is_empty() { format!("<p>{empty}</p>") } else { rows }))
}

pub fn downloads(l: &[(String, String, bool)]) -> String {
    let rows: String = l.iter().enumerate().rev().map(|(i, (n, t, ok))| format!("<div class=\"row\"><a class=\"t\">{}</a><small>{}</small>{}</div>", e(n), e(t), if *ok { format!("<a href=\"kizil:goster?i={i}\">Klasörde göster</a>") } else { String::new() })).collect();
    shell("İndirilenler", &format!("<div class=\"wrap\"><h1>İndirilenler</h1>{}</div>", if rows.is_empty() { "<p>Bu oturumda dosya indirilmedi.</p>".into() } else { rows }))
}

pub fn settings(s: &Store, dns: &str, cookies: usize, blocked: u64) -> String {
    let opt = |cur: &str, l: &[(&str, &str)]| l.iter().map(|(v, n)| format!("<option value=\"{v}\"{}>{n}</option>", if *v == cur { " selected" } else { "" })).collect::<String>();
    let chk = |k: &str, d: bool, t: &str, p: &str| format!("<label class=\"set\"><div>{t}<p>{p}</p></div><input type=\"checkbox\" name=\"{k}\"{}></label>", if s.on(k, d) { " checked" } else { "" });
    let enc = |u: &str| url::form_urlencoded::byte_serialize(u.as_bytes()).collect::<String>();
    let sites: String = s.v["sites"].as_object().into_iter().flatten().take(400).map(|(h, k)| format!("<div class=\"row\"><a class=\"t\">{}</a><small>{}</small><a class=\"x\" href=\"kizil:motor-sil?u={}\">Unut</a></div>", e(h), if k == "web" { web::NAME } else { web::OWN }, enc(h))).collect();
    shell("Ayarlar", &format!("<div class=\"wrap\"><h1>Ayarlar</h1><form action=\"kizil:kaydet\">
<h2>Motor</h2><div class=\"set\"><div>Siteler hangi motorla açılsın?<p>Otomatikte siteler KızılFire ile açılır; {} yalnızca KızılFire'ın açamadığı sitede devreye girer</p></div><select name=\"engine\">{}</select></div>{}
<h2>Genel</h2><div class=\"set\"><div>Arama motoru<p>Adres çubuğuna yazılanlar burada aranır</p></div><select name=\"search\">{}</select></div>{}{}
<h2>Güncelleme</h2>{}<p>Kullandığın sürüm: {VERSION}. <a href=\"kizil:guncelle\">Şimdi denetle</a></p>
<h2>Güvenlik ve gizlilik</h2><div class=\"set\"><div>Şifreli DNS<p>Şu an: {}</p></div><select name=\"dns\">{}</select></div>{}{}{}
<p style=\"margin-top:20px\"><button>Kaydet</button></p></form>
<h2>Veriler</h2><p>{blocked} reklam ya da izleyici engellendi (KızılFire). {cookies} çerez bellekte; program kapanınca silinir. {} ile açılan sitelerin oturumları açık kalır. <a href=\"kizil:cerez-sil\">Bütün çerezleri ve oturumları sil</a></p><p><a href=\"kizil:sifreler\">Kayıtlı şifreler</a> · <a href=\"kizil:aktar\">Başka tarayıcıdan aktar</a></p>
<h2>Motoru seçilmiş siteler</h2>{}</div>",
        web::NAME,
        opt(&s.str("engine", "auto"), &[("auto", "Otomatik (önerilen)"), ("own", "Her zaman KızılFire"), ("web", if cfg!(windows) { "Her zaman Chromium" } else { "Her zaman WebKit" })]),
        chk("js", true, "JavaScript (KızılFire'da)", "Kapatırsan sayfalar daha hızlı ve güvenli açılır, ama düğmelerin bir bölümü çalışmaz"),
        opt(&s.str("search", "ddg"), &[("ddg", "DuckDuckGo"), ("google", "Google"), ("mojeek", "Mojeek"), ("wiki", "Vikipedi")]),
        chk("restore", true, "Açık sekmeleri hatırla", "Açılışta kaldığın yerden devam eder"),
        chk("dark", true, "Koyu sayfaları iste", "Koyu görünümü olan siteler koyu açılır"),
        chk("update", true, "Güncellemeleri denetle", if cfg!(windows) { "Yeni sürüm çıkınca üstte sorar; istersen iner, doğrulanır ve kurulur" } else { "Yeni sürüm çıkınca üstte haber verir" }),
        e(dns),
        opt(&s.str("dns", "cloudflare"), &[("cloudflare", "Cloudflare"), ("guard", "Cloudflare (zararlı site engelli)"), ("quad9", "Quad9"), ("adguard", "AdGuard (reklam engelli)"), ("google", "Google"), ("system", "Sistem DNS'i (şifresiz)")]),
        chk("adblock", true, "Reklam ve izleyici engelleyici", if cfg!(target_os = "macos") { "KızılFire'da çalışır; WebKit ile açılan sitelerde yalnızca YouTube reklamları kesilir" } else if cfg!(target_os = "linux") { "KızılFire'da ve WebKit ile açılan sitelerde çalışır" } else { "İki motorda da çalışır. Değişiklik, programı yeniden açınca tam geçerli olur" }),
        chk("https", false, "Yalnızca HTTPS", "Şifresiz siteler hiç açılmaz"),
        chk("history", true, "Geçmişi tut", "Kapalıyken ziyaretler kaydedilmez"),
        web::NAME,
        if sites.is_empty() { "<p>Henüz yok. Araç çubuğundaki motor düğmesiyle seçtiğin siteler burada görünür.</p>".to_string() } else { sites }))
}

pub fn about() -> String {
    shell("Hakkında", &format!("<style>.wrap svg{{width:84px;height:84px}}li{{margin:5px 0;color:#c4c4d0}}</style><div class=\"wrap\">{LOGO}<h1>Kızıl</h1><span class=\"tag\">{VERSION}</span>
<p>Kızıl'ın iki motoru var. Siteleri önce kendi motorumuz <b>KızılFire</b> açar: HTML ve CSS okuyucusu, yerleşim, çizim, belge ve ağ katmanı Rust ile sıfırdan yazıldı; JavaScript dilini açık kaynaklı Boa yorumluyor. YouTube, sohbet uygulamaları, alışveriş ve banka siteleriyle KızılFire'ın açamadığı sayfalar aynı sekmede işletim sisteminin motoruyla ({0}) açılır.</p>
<h2>Güvenlik</h2><ul><li>Bellek hatalarına yol açan <b>unsafe</b> kod, bizim yazdığımız kodda yasaktır.</li><li>KızılFire'da her betik süre, bellek ve iş sınırıyla çalışır; başka sitelerin verisini okuyamaz, kullanıcı dokunmadan yeni sekme açamaz.</li><li>Her sekme ayrı iş parçacığıdır; çöken sayfa pencereyi kapatmaz.</li><li>Geçersiz sertifikalı site KızılFire'da hiçbir koşulda açılmaz.</li><li>Üçüncü taraf çerezleri gönderilmez; KızılFire'ın çerezleri diske yazılmaz.</li><li>İnternet sayfaları bilgisayarındaki dosyalara ve ev ağındaki cihazlara ulaşamaz.</li></ul>
<h2>Bilmen gerekenler</h2><ul><li>KızılFire çok yeni ve bağımsız bir güvenlik denetiminden geçmedi; ayrı bir korumalı alanı (sandbox) yok. Bankacılık ve alışveriş siteleri bu yüzden {0} ile açılır.</li><li>Bir site bozuk görünürse araç çubuğundaki motor düğmesine bas: site öteki motorla açılır ve Kızıl bunu hatırlar.</li></ul>
<h2>Yapımcılar</h2><ul><li><b>Ozispro</b>: fikir, deneme, hata ayıklama, arayüz tasarlama, tarayıcı animasyonlarını yapma</li><li><b>Claude</b>: motorun mimarisi, kodun yazımı</li></ul>
<h2>Lisans</h2><p>Copyright (C) 2026 Ozispro. Kızıl özgür yazılımdır: GNU Genel Kamu Lisansı sürüm 3 (GPL-3.0) koşullarıyla kullanabilir, değiştirebilir ve dağıtabilirsin. Hiçbir garanti verilmez.</p><p><a href=\"https://github.com/Ozispro/kizil\">Kaynak kod</a> · <a href=\"kizil:lisanslar\">Lisans metinleri ve kullanılan parçalar</a></p></div>", web::NAME))
}

/// Yan yana sayfalar, gizli sekme, kayıtlı şifreler ve aktarma programda var mı? Yoksa kılavuzda da görünmezler.
const FRESH: bool = true;

/// Kullanım kılavuzu. Metin `assets/kilavuz.html` içinde; sisteme göre değişen yerler burada doldurulur,
/// `<!--yeni-->` arasındaki bölümler yalnızca `FRESH` ise gösterilir.
pub fn guide() -> String {
    guide_with(FRESH)
}
fn guide_with(fresh: bool) -> String {
    let mac = cfg!(target_os = "macos");
    let ctrl = if mac { "Cmd" } else { "Ctrl" };
    enum Os { All, NotMac, Fresh }
    let keys: String = [
        ("__CTRL__+L", "Adres çubuğuna geç", Os::All),
        ("__CTRL__+T", "Yeni sekme", Os::All),
        ("__CTRL__+W", "Sekmeyi kapat", Os::All),
        ("__CTRL__+Shift+T", "Kapatılan sekmeyi aç", Os::All),
        ("__CTRL__+Shift+Y", "Yan yana iki sayfayı aç ya da kapat", Os::Fresh),
        ("__CTRL__+Shift+N", "Yeni gizli sekme", Os::Fresh),
        ("Ctrl+Tab", "Sonraki sekme (Shift ile önceki)", Os::All),
        ("__CTRL__+1", "Birinci sekme; 2'den 8'e kadar aynı biçimde, 9 son sekme", Os::All),
        ("Alt+Sol ok", "Geri", Os::NotMac),
        ("Alt+Sağ ok", "İleri", Os::NotMac),
        ("__CTRL__+R", "Sayfayı yenile", Os::All),
        ("__CTRL__+F", "Sayfada bul", Os::All),
        ("__CTRL__+D", "Yer imi ekle ya da sil", Os::All),
        ("Ctrl+B", "Yer imleri (KızılFire sayfalarında)", Os::NotMac),
        ("Ctrl+H", "Geçmiş", Os::NotMac),
        ("__CTRL__+J", "İndirilenler", Os::All),
        ("F11", "Tam ekran", Os::NotMac),
    ].iter().filter(|k| match k.2 { Os::All => true, Os::NotMac => !mac, Os::Fresh => fresh }).map(|(k, t, _)| format!("<tr><td class=\"s\">{}</td><td>{t}</td></tr>", k.split('+').map(|k| format!("<kbd>{k}</kbd>")).collect::<Vec<_>>().join(" + "))).collect();
    let (ads, dns) = if cfg!(windows) {
        ("İki motorda da çalışır. Kapatıp açtıysan tam geçerli olması için Kızıl'ı yeniden başlat.", "İki motorda da geçerlidir.")
    } else if mac {
        ("KızılFire'da çalışır; WebKit ile açılan sitelerde yalnızca YouTube reklamları kesilir.", "KızılFire'da geçerlidir; WebKit, Mac'in kendi DNS'ini kullanır.")
    } else {
        ("KızılFire'da ve WebKit ile açılan sitelerde çalışır.", "İki motorda da geçerlidir.")
    };
    let by_hand = "<b>Sayfayı aç</b>'a basınca indirme sayfası açılır; yeni sürümü oradan indirip kendin kurarsın.";
    let up = if cfg!(windows) {
        format!("<li><b>Yükle:</b> Sen basmadan hiçbir şey inmez. İnip doğrulandıktan sonra yeniden başlatmak ister misin diye sorar; sekmelerin geri açılır. O zaman <b>Sonra</b> dersen yeni sürüm bir sonraki açılışta gelir. İndirme sürerken yeniden başlatılmaz.</li><li><b>Yükle yerine Sayfayı aç yazıyorsa:</b> Kızıl bulunduğu klasöre yazamıyordur. {by_hand}</li>")
    } else {
        format!("<li><b>Kur:</b> {by_hand}</li>")
    };
    let quiet = if mac { "<li><b>Mac'te:</b> WebKit ile açılan gizli sayfalarda şifreli DNS ve reklam listesi çalışmaz.</li>" } else if cfg!(target_os = "linux") { "<li><b>Linux'ta:</b> WebKit ile açılan gizli sekmeler oturumu birbiriyle paylaşmaz; her birinde ayrı giriş yapman gerekir.</li>" } else { "" };
    let safe = if cfg!(windows) { "Anahtarı Windows Kimlik Bilgisi Yöneticisi'nde saklanır." } else if mac { "Anahtarı Mac'in Anahtar Zinciri'nde saklanır." } else { "Anahtarı sistemin anahtarlığında saklanır; anahtarlık hizmeti yoksa şifre kaydedilemez ve sayfa nedenini yazar." };
    let text: String = include_str!("../assets/kilavuz.html").split("<!--yeni-->").enumerate().filter(|(i, _)| fresh || i % 2 == 0).map(|x| x.1).collect();
    shell("Kılavuz", &text.replace("__GIZLI__", quiet).replace("__KASA__", safe).replace("__KISAYOL__", &keys).replace("__CTRL__", ctrl).replace("__MOTOR__", web::NAME).replace("__REKLAM__", ads).replace("__DNS__", dns).replace("__GUNCELLEME__", &up))
}

/// GPL-3.0 metni ve kullanılan parçaların lisansları
pub fn licenses() -> String {
    let mut t = String::new();
    let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&include_bytes!("../assets/lisanslar.gz")[..]), &mut t);
    shell("Lisanslar", &format!("<div class=\"wrap\"><h1>Lisanslar</h1><pre style=\"white-space:pre-wrap;font-family:Consolas,monospace;font-size:12.5px;color:#c4c4d0\">{}</pre></div>", e(&t)))
}

pub fn error(url: &str, msg: &str) -> String {
    let u: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
    shell("Sayfa açılamadı", &format!("<div class=\"wrap\" style=\"padding-top:90px\"><h1>Sayfa açılamadı</h1><p style=\"font-size:17px;color:#d9d9e2\">{}</p><p style=\"overflow-wrap:break-word\">{}</p><p style=\"margin-top:22px\"><a class=\"btn\" href=\"kizil:git?u={u}\">Yeniden dene</a> &nbsp; <a class=\"btn g\" href=\"kizil:chromium?u={u}\">{} ile aç</a></p></div>", e(msg), e(url), web::NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_is_whole() {
        // Özellik programa girince `FRESH` de açılmalı, daha önce değil
        assert_eq!(FRESH, include_str!("ui.rs").contains("\"Yan yana iki sayfa\""), "FRESH ile program uyuşmuyor");
        assert!(!guide_with(false).contains("yanyana") && guide_with(true).contains("Yeni gizli sekme"));
        for g in [guide_with(false), guide_with(true)] { whole(&g) }
    }
    fn whole(g: &str) {
        assert!(!g.contains("__"), "doldurulmamış yer kaldı");
        // İçindekiler listesindeki her bağlantının bölümü var
        for a in g.split("href=\"#").skip(1).filter_map(|x| x.split('"').next()) {
            assert!(g.contains(&format!("id=\"{a}\"")), "{a}");
        }
        // Kılavuzda adı geçen ayarlar gerçekten var
        let s = include_str!("own.rs").split("pub fn about").next().unwrap();
        for n in ["Güncellemeleri denetle", "Şimdi denetle", "Açık sekmeleri hatırla", "Geçmişi tut", "Yalnızca HTTPS", "Şifreli DNS", "Motoru seçilmiş siteler", "Bütün çerezleri ve oturumları sil", "Güvenlik ve gizlilik"] {
            assert!(g.contains(n) && s.contains(n), "{n}");
        }
    }
}
