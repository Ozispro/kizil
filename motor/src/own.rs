// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Programın kendi sayfaları (başlangıç, yer imleri, geçmiş, ayarlar…). Hepsi kendi motorumuzla çizilir.
use crate::{import::Profile, page::html_escape as e, store::Store, surum, tema, web};
use std::{collections::BTreeMap, path::{Path, PathBuf}};

const CSS: &str = "*{box-sizing:border-box}html{background:#0d0d12;color:#ececf2;font-family:'Segoe UI',system-ui,sans-serif;font-size:15px;line-height:1.5}body{margin:0;min-height:100vh}
a{color:#ff6b84;text-decoration:none}h1{font-size:26px;font-weight:600;margin:0 0 6px}h2{font-size:16px;margin:26px 0 8px;font-weight:600}.wrap{max-width:860px;margin:0 auto;padding:34px 24px 60px}p{margin:6px 0;color:#a9a9b8}
.row{display:flex;gap:12px;align-items:center;padding:9px 14px;border-radius:9px;background:#17171f;margin:6px 0;border:1px solid #22222d}.row a.t{flex:1;color:#ececf2;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}.row small{color:#77778a;max-width:260px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.x{color:#77778a}input[type=text],input[type=password],select{background:#1b1b25;color:#ececf2;border:1px solid #32323f;border-radius:9px;padding:9px 12px;font-size:15px;font-family:'Segoe UI',system-ui,sans-serif}
button,.btn{background:#ff3355;color:white;border:0;border-radius:9px;padding:9px 18px;font-size:15px;font-family:'Segoe UI',system-ui,sans-serif;display:inline-block}.btn.g{background:#262632;color:#ececf2}
label{color:#ececf2}.set{display:flex;align-items:center;gap:14px;padding:12px 16px;background:#17171f;border:1px solid #22222d;border-radius:11px;margin:8px 0}.set div{flex:1}.set p{margin:0;font-size:13px}.set select{width:250px}.set input[type=checkbox]{width:18px;height:18px;background:#1b1b25;border:1px solid #55556a}
.tag{display:inline-block;background:#2a1119;color:#ff6b84;border-radius:20px;padding:2px 11px;font-size:13px}";

pub fn shell(title: &str, body: &str) -> String {
    surum::dress(format!("<!doctype html><html lang=\"tr\"><title>{}</title><style>{CSS}</style>{}<body>{body}", e(title), tema::ground_css(false)))
}
fn host(u: &str) -> String {
    url::Url::parse(u).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).unwrap_or_default()
}
/// Sayfada geçen sitelerin saklanmış logoları; her logo bir kez yazılır
#[derive(Default)]
struct Logos { css: String, seen: std::collections::HashMap<String, Option<usize>> }
impl Logos {
    /// Logosu varsa onu gösteren sınıfın adı
    fn of(&mut self, s: &Store, h: &str) -> Option<String> {
        let n = self.seen.len();
        let css = &mut self.css;
        let i = *self.seen.entry(h.into()).or_insert_with(|| {
            let x = s.v["icons"][h].as_str()?;
            let b = x.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect::<Option<Vec<u8>>>()?;
            css.push_str(&format!(".l{n}{{background-image:url(data:image/png;base64,{})!important}}", crate::canvas::base64(&b)));
            Some(n)
        });
        i.map(|n| format!("l{n}"))
    }
}

pub fn start(s: &Store) -> String {
    const C: [&str; 8] = ["#ff3355", "#ff7a2f", "#8b5cf6", "#2f9bff", "#17b890", "#e0457b", "#d9a514", "#5b6bff"];
    let mut logos = Logos::default();
    let tiles: String = s.marks().iter().take(18).map(|(u, n, _)| {
        let h = host(u);
        let n = if n.is_empty() { &h } else { n };
        let k = h.bytes().fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 8;
        if let Some(l) = logos.of(s, &h) { return format!("<a class=\"d\" href=\"{}\"><b class=\"lg {l}\"></b><span>{}</span></a>", e(u), e(n)) }
        format!("<a class=\"d\" href=\"{}\"><b style=\"background:{}\">{}</b><span>{}</span></a>", e(u), C[k], e(&h.chars().next().unwrap_or('?').to_uppercase().to_string()), e(n))
    }).collect();
    let turn = s.v["kose"].as_u64().unwrap_or(0);
    let css = logos.css;
    shell("Hızlı erişim", &format!("{}<style>{css}.d b.lg{{background-color:#23232e;background-repeat:no-repeat;background-position:center;background-size:28px 28px}}html{{background:#0d0d12 linear-gradient(180deg,{} 0,#0d0d12 420px) no-repeat}}
.top{{text-align:center;padding:60px 20px 0}}.top svg{{width:92px;height:92px}}.top h1{{font-size:30px;letter-spacing:.5px;margin:10px 0 2px}}
form{{display:flex;max-width:620px;margin:26px auto 40px;background:#1a1a24;border:1px solid #34343f;border-radius:26px;padding:5px 5px 5px 8px}}form input{{flex:1;min-width:0;background:none!important;border:0!important}}form button{{border-radius:22px}}
.g{{display:grid;grid-template-columns:repeat(auto-fill,minmax(128px,1fr));gap:14px;max-width:900px;margin:0 auto;padding:0 24px 40px}}.d{{background:#17171f;border:1px solid #23232e;border-radius:14px;padding:18px 10px 14px;text-align:center;color:#d9d9e2}}
.d b{{display:block;width:44px;height:44px;line-height:44px;border-radius:12px;color:white;margin:0 auto 10px;font-size:20px;font-weight:600}}.d span{{display:block;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;font-size:13px}}
.f{{text-align:center;color:#6c6c7e;font-size:13px;padding-bottom:30px}}</style>
<div class=\"top\">{}<h1>{}</h1><span class=\"tag\">{}</span></div><div style=\"padding:0 24px\"><form action=\"kizil:ara\"><input type=\"text\" name=\"q\" placeholder=\"{}\"><button>Ara</button></form></div>{}<div class=\"g\">{tiles}</div>{}
<div class=\"f\"><a href=\"kizil:yerimleri\">Yer imleri</a> · <a href=\"kizil:gecmis\">Geçmiş</a> · <a href=\"kizil:indirilenler\">İndirilenler</a> · <a href=\"kizil:sifreler\">Şifreler</a> · <a href=\"kizil:aktar\">Tarayıcından aktar</a> · <a href=\"kizil:ayarlar\">Ayarlar</a> · <a href=\"kizil:kilavuz\">Kılavuz</a> · <a href=\"kizil:hakkinda\">Hakkında</a></div>", tema::ground_css(true), surum::sky(), surum::logo(), surum::name(), surum::version(), e(surum::hint()), surum::turn(turn), surum::more(turn)))
}

fn enc(u: &str) -> String {
    url::form_urlencoded::byte_serialize(u.as_bytes()).collect()
}

/// Gizli sekmenin başlangıç sayfası
pub fn quiet() -> String {
    shell("Gizli sekme", &format!("<style>html{{background:#0d0d12 linear-gradient(180deg,#1d1436 0,#0d0d12 420px) no-repeat}}form{{display:flex;margin:24px 0 30px;background:#1a1a24;border:1px solid #3d3360;border-radius:26px;padding:5px 5px 5px 8px}}form input{{flex:1;min-width:0;background:none!important;border:0!important}}form button{{border-radius:22px;background:#8b5cf6}}li{{margin:6px 0;color:#c4c4d0}}</style>
<div class=\"wrap\" style=\"max-width:680px;padding-top:70px\"><h1>Gizli sekme</h1><p>Burada açtığın siteler geçmişe yazılmaz ve program kapanınca geri gelmez.</p>
<form action=\"kizil:ara\"><input type=\"text\" name=\"q\" placeholder=\"{}\"><button>Ara</button></form>
<h2>Ne silinir?</h2><ul><li>Çerezler ve açtığın oturumlar, son gizli sekme kapanınca silinir. Öteki sekmelerdeki oturumların burada görünmez.</li></ul>
<h2>Ne kalır?</h2><ul><li>İndirdiğin dosyalar ve eklediğin yer imleri kalır.</li><li>Gizli sekme seni internette görünmez yapmaz: girdiğin siteler, okulun ya da internet sağlayıcın bağlantını yine görebilir.</li></ul></div>", e(surum::hint())))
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

/// Listedeki satırın başı: logo, yoksa alan adının ilk harfi
fn letter(l: &mut Logos, s: &Store, h: &str) -> String {
    match l.of(s, h) {
        Some(c) => format!("<div class=\"lo {c}\" style=\"background-color:transparent\"></div>"),
        None => format!("<div class=\"lo\">{}</div>", e(&h.chars().next().unwrap_or('?').to_uppercase().to_string())),
    }
}
pub fn links(s: &Store, key: &str, title: &str, empty: &str, drop: &str) -> String {
    let l = if key == "marks" { s.marks() } else { s.list(key).into_iter().map(|(u, n)| (u, n, false)).collect() };
    let mut logos = Logos::default();
    let rows: String = l.iter().take(600).map(|(u, n, love)| format!("<div class=\"row\">{4}<a class=\"t\" href=\"{0}\">{1}</a><small>{2}</small><a class=\"x\" href=\"kizil:{drop}?u={3}\">Sil</a></div>", e(u), e(if n.is_empty() { u } else { n }), if *love { format!("Favori · {}", e(&host(u))) } else { e(&host(u)) }, url::form_urlencoded::byte_serialize(u.as_bytes()).collect::<String>(), letter(&mut logos, s, &host(u)))).collect();
    let css = logos.css;
    let clear = if key == "visits" && !l.is_empty() { "<p><a class=\"btn g\" href=\"kizil:gecmisi-sil\">Geçmişi temizle</a></p>" } else { "" };
    shell(title, &format!("<style>.lo{{width:20px;height:20px;line-height:20px;border-radius:5px;text-align:center;font-size:12px;font-weight:700;color:white;background-color:#32323f;background-repeat:no-repeat;background-position:center;background-size:20px 20px}}{css}</style><div class=\"wrap\"><h1>{title}</h1>{clear}{}</div>", if rows.is_empty() { format!("<p>{empty}</p>") } else { rows }))
}

pub struct File<'a> {
    pub id: u64, pub name: &'a str, pub state: String, pub here: bool, pub busy: bool, pub stop: bool, /** Yeniden denenebilir */ pub again: bool,
    pub share: Option<f32>, /** Türünün kısa adı ve rengi */ pub kind: String, pub color: String,
}

pub fn downloads(l: &[File], soft: bool) -> String {
    const CSS: &str = "<style>.dh{display:flex;align-items:center;gap:10px;margin-bottom:18px}.dh h1{flex:1;margin:0}.f{display:flex;align-items:center;gap:14px;padding:12px 14px;border-radius:12px;background:#17171f;border:1px solid #22222d;margin:8px 0}.k{width:44px;height:44px;line-height:44px;border-radius:11px;text-align:center;color:white;font-size:12px;font-weight:700}.o{opacity:.45}.m{flex:1;min-width:0}.m a,.m b{display:block;color:#ececf2;font-weight:600;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}.m small{display:block;color:#8f8fa0;font-size:13px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}.b{height:5px;border-radius:3px;background:#2c2c39;margin-top:7px;overflow:hidden}.b i{display:block;height:5px;border-radius:3px;background:#ff3355}.p{display:block;position:relative;height:8px;margin-top:7px}.p i{position:absolute;left:0;top:1px;width:6px;height:6px;border-radius:3px;background:#ff3355;opacity:0;animation:ak 1.6s linear 9999}@keyframes ak{0%{transform:translateX(0);opacity:0}18%{opacity:1}82%{opacity:1}100%{transform:translateX(110px);opacity:0}}.f .btn{font-size:13px;padding:6px 12px}.e{text-align:center;padding:70px 20px}</style>";
    let rows: String = l.iter().map(|f| {
        let go = |to: &str, t: &str, c: &str| format!("<a class=\"{c}\" href=\"kizil:{to}?i={}\">{t}</a>", f.id);
        let name = if f.here { go("dosya", &e(f.name), "") } else { format!("<b>{}</b>", e(f.name)) };
        let acts = if f.here { go("goster", "Klasörde göster", "btn g") } else if f.stop { go("indirme-durdur", "Durdur", "btn g") } else if f.again { go("indirme-yine", "Yeniden dene", "btn") } else { String::new() };
        let bar = f.share.map_or(String::new(), |p| format!("<div class=\"b\"><i style=\"width:{:.0}%\"></i></div>", p * 100.0));
        // Sayfa yenilense de noktalar kaldıkları yerden akar
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis() % 1600) as u32;
        let dots = if f.busy && soft { format!("<span class=\"p\">{}</span>", [0, 533, 1067].map(|d| format!("<i style=\"animation-delay:-{}ms\"></i>", t + d)).concat()) } else { String::new() };
        format!("<div class=\"f\"><div class=\"k{}\" style=\"background:{}\">{}</div><div class=\"m\">{name}<small>{}</small>{bar}{dots}</div>{acts}{}</div>", if f.here || f.busy { "" } else { " o" }, f.color, if f.kind.is_empty() { "?" } else { &f.kind }, e(&f.state), if f.busy { String::new() } else { go("indirme-sil", "Listeden sil", "x") })
    }).collect();
    let folder = "<a class=\"btn g\" href=\"kizil:indirme-klasor\">Klasörü aç</a>";
    shell("İndirilenler", &if rows.is_empty() { format!("{CSS}<div class=\"wrap\"><div class=\"dh\"><h1>İndirilenler</h1>{folder}</div><p class=\"e\">Henüz dosya indirmedin. İndirdiklerin burada görünür.</p></div>") } else { format!("{CSS}<div class=\"wrap\"><div class=\"dh\"><h1>İndirilenler</h1>{folder}<a class=\"btn g\" href=\"kizil:indirilenleri-temizle\">Listeyi temizle</a></div><p>Açmak için dosyanın adına bas. Listeden silmek dosyayı silmez.</p>{rows}</div>") })
}


pub fn settings(s: &Store, dns: &str, cookies: usize, blocked: u64) -> String {
    let opt = |cur: &str, l: &[(&str, &str)]| l.iter().map(|(v, n)| format!("<option value=\"{v}\"{}>{n}</option>", if *v == cur { " selected" } else { "" })).collect::<String>();
    let chk = |k: &str, d: bool, t: &str, p: &str| format!("<label class=\"set\"><div>{t}<p>{p}</p></div><input type=\"checkbox\" name=\"{k}\"{}></label>", if s.on(k, d) { " checked" } else { "" });
    let enc = |u: &str| url::form_urlencoded::byte_serialize(u.as_bytes()).collect::<String>();
    let sites: String = s.v["sites"].as_object().into_iter().flatten().take(400).map(|(h, k)| format!("<div class=\"row\"><a class=\"t\">{}</a><small>{}</small><a class=\"x\" href=\"kizil:motor-sil?u={}\">Unut</a></div>", e(h), if k == "web" { web::NAME } else { web::OWN }, enc(h))).collect();
    shell("Ayarlar", &format!("<div class=\"wrap\"><h1>Ayarlar</h1><form action=\"kizil:kaydet\">
<h2>Motor</h2><div class=\"set\"><div>Siteler hangi motorla açılsın?<p>Otomatikte siteler KızılFire ile açılır; Google, banka ve alışveriş gibi siteler {} ile. Öteki sitelerde motor kendiliğinden değişmez, yalnızca önerilir</p></div><select name=\"engine\">{}</select></div>{}
<h2>Genel</h2><div class=\"set\"><div>Arama motoru<p>Adres çubuğuna yazılanlar burada aranır</p></div><select name=\"search\">{}</select></div>{}{}
<h2>Video</h2><div class=\"set\"><div>YDKOS (akıcı video) Open BETA<p>Yapay Destek ile Kare Oluşturma Sistemi, Kızıl'ın kendi yapay zekâsıdır. 60 kareden az olan videoların arasına yeni kareler üretir; 8 kareli video da olur. Üretilen karelerde hızlı hareketler bulanık görünebilir. Bilgisayar yetişemezse kendiliğinden durur</p></div><select name=\"fps\">{}</select></div>{}{}
<h2>Görünüm</h2><div class=\"set\"><div>Tema, renkler ve arka plan<p>Sıvı Cam, Mat, Aydınlık ve öteki temalar; renk, saydamlık ve köşe ayarları</p></div><a class=\"btn\" href=\"kizil:temalar\">Temaları aç</a></div>{}{}{}{}
<h2>Bellek</h2><div class=\"set\"><div>Arka plandaki sekmeler uyusun<p>Uyuyan sekme bellek kullanmaz, tıklayınca yeniden açılır</p></div><select name=\"uyku\">{}</select></div><div class=\"set\"><div>Bellek sınırı<p>Kızıl bunu aşınca en uzun süredir bakmadığın sekme uyur. Şu anki kullanım <a href=\"kizil:performans\">Performans</a> sayfasında</p></div><select name=\"ram\">{}</select></div>
<h2>Eklentiler</h2><div class=\"set\"><div>Chrome eklentileri <span class=\"tag\">BETA</span><p>Chrome eklentilerini KızılFire'da çalıştırır. Kapalı gelir</p></div><a class=\"btn g\" href=\"kizil:eklentiler\">Eklentiler</a></div>
<h2>Güncelleme</h2>{}<p>Kullandığın sürüm: {}. <a href=\"kizil:guncelle\">Şimdi denetle</a></p>
<h2>Güvenlik ve gizlilik</h2><div class=\"set\"><div>Şifreli DNS<p>Site adları şifreli sorulur, internet sağlayıcın göremez. Şu an: {}. Değişiklik, programı yeniden açınca tam geçerli olur</p></div><select name=\"dns\">{}</select></div>{}{}{}{}
<p style=\"margin-top:20px\"><button>Kaydet</button></p></form>
<h2>Veriler</h2><p>{blocked} reklam ya da izleyici engellendi (KızılFire). KızılFire'da {cookies} çerez var. <a href=\"kizil:cerez-sil\">Bütün çerezleri ve oturumları sil</a></p><p><a href=\"kizil:sifreler\">Kayıtlı şifreler</a> · <a href=\"kizil:aktar\">Başka tarayıcıdan aktar</a></p>
<h2>Motoru seçilmiş siteler</h2>{}</div>",
        web::NAME,
        opt(&s.str("engine", "auto"), &[("auto", "Otomatik (önerilen)"), ("own", "Her zaman KızılFire"), ("web", if cfg!(windows) { "Her zaman Chromium" } else { "Her zaman WebKit" })]),
        chk("js", true, "JavaScript (KızılFire'da)", "Kapatırsan sayfalar daha hızlı ve güvenli açılır, ama düğmelerin bir bölümü çalışmaz"),
        opt(&s.search(), &[("google", "Google"), ("ddg", "DuckDuckGo"), ("mojeek", "Mojeek"), ("wiki", "Vikipedi")]),
        chk("restore", true, "Açık sekmeleri hatırla", "Açılışta kaldığın yerden devam eder"),
        chk("dark", true, "Koyu sayfaları iste", "Koyu görünümü olan siteler koyu açılır"),
        opt(&s.str("fps", "0"), &[("0", "Kapalı"), ("30", "30 FPS"), ("45", "45 FPS"), ("60", "60 FPS")]),
        chk("net", false, "Yapay zekâyla görüntü kalitesini yükselt (Open BETA)", "Ekranda kendi boyundan büyük duran videoları netleştirir: 720p videodan 1080p, 1080p videodan 2K. Bilgisayar yetişemezse kendiliğinden durur"),
        chk("stats", false, "Video istatistiklerini göster", "Videonun sol üst köşesinde FPS, gecikme, atlanan ve üretilen kareler yazar; YouTube'da da çalışır"),
        chk("cubuk", true, "Yer imleri çubuğu", "Yer imlerin araç çubuğunun altında durur"),
        chk("akis", true, "Yumuşak geçişler", "Menüler, kutular ve düğmeler yumuşak açılıp kapanır. Bilgisayarın zorlanırsa kapat"),
        chk("dikey", false, "Sekmeler solda dursun", "Çok sekme açınca adları okunur kalır"),
        chk("koyu", false, "Aydınlık siteleri de koyulaştır", "Koyu görünümü olmayan sitelerin renkleri Kızıl'da çevrilir. Beğenmediğin siteyi Sayfa araçları'ndan kendi rengine döndürebilirsin"),
        opt(&s.str("uyku", crate::ui::SLEEP), &[("0", "Kapalı"), ("15", "15 dakika sonra"), ("30", "30 dakika sonra"), ("60", "1 saat sonra"), ("180", "3 saat sonra")]),
        opt(&s.str("ram", crate::ui::RAM), &[("0", "Sınır yok"), ("1", "1 GB"), ("2", "2 GB"), ("3", "3 GB"), ("4", "4 GB"), ("6", "6 GB")]),
        chk("update", true, "Kendiliğinden güncelle", if !cfg!(target_os = "macos") { "Her açılışta bakar; yeni sürüm kendiliğinden iner, doğrulanır ve yeniden başlatınca açılır" } else { "Yeni sürüm çıkınca üstte haber verir" }),
        surum::version(),
        e(dns),
        opt(&s.dns(), &[("system", "Kapalı (sistem DNS'i)"), ("cloudflare", "Cloudflare"), ("guard", "Cloudflare (zararlı site engelli)"), ("quad9", "Quad9"), ("adguard", "AdGuard (reklam engelli)"), ("google", "Google")]),
        chk("adblock", true, "Reklam ve izleyici engelleyici", if cfg!(target_os = "macos") { "KızılFire'da çalışır; WebKit ile açılan sitelerde yalnızca YouTube reklamları kesilir" } else if cfg!(target_os = "linux") { "KızılFire'da ve WebKit ile açılan sitelerde çalışır" } else { "İki motorda da çalışır. Değişiklik, programı yeniden açınca tam geçerli olur" }),
        chk("https", false, "Yalnızca HTTPS", "Şifresiz siteler hiç açılmaz"),
        chk("history", true, "Geçmişi tut", "Kapalıyken ziyaretler ve indirilenler listesi kaydedilmez"),
        chk("logins", true, "Oturumları hatırla", "Kapalıyken KızılFire'da girdiğin sitelerden Kızıl kapanınca çıkılır"),
        if sites.is_empty() { "<p>Henüz yok. Araç çubuğundaki motor düğmesiyle seçtiğin siteler burada görünür.</p>".to_string() } else { sites }))
}

pub fn about() -> String {
    shell("Hakkında", &format!("<style>.wrap svg{{width:84px;height:84px}}li{{margin:5px 0;color:#c4c4d0}}</style><div class=\"wrap\">{4}<h1>{2}</h1><span class=\"tag\">{3}</span> <span class=\"tag\">{1}</span>
<p>Kızıl'ın iki motoru var. Siteleri önce kendi motorumuz <b>KızılFire</b> açar: HTML ve CSS okuyucusu, yerleşim, çizim, belge ve ağ katmanı Rust ile sıfırdan yazıldı; JavaScript'i açık kaynaklı V8 ve Boa çalıştırır. Sohbet uygulamaları, alışveriş ve banka siteleriyle KızılFire'ın açamadığı sayfalar aynı sekmede işletim sisteminin motoruyla ({0}) açılır.</p>
<h2>Güvenlik</h2><ul><li>Bellek hatalarına yol açan <b>unsafe</b> kod, bizim yazdığımız kodda yasaktır. İstisnalar V8'e, ekran kartına ve kapalı sürece bağlanan küçük parçalardır. {5}</li><li>KızılFire'da her betik süre, bellek ve iş sınırıyla çalışır; başka sitelerin verisini okuyamaz, kullanıcı dokunmadan yeni sekme açamaz.</li><li>Her sekme ayrı iş parçacığıdır; çöken sayfa pencereyi kapatmaz.</li><li>Geçersiz sertifikalı site KızılFire'da hiçbir koşulda açılmaz.</li><li>Üçüncü taraf çerezleri gönderilmez; oturumların bu bilgisayarda durur, gizli sekmelerinki diske yazılmaz.</li><li>İnternet sayfaları bilgisayarındaki dosyalara ve ev ağındaki cihazlara ulaşamaz.</li></ul>
<h2>Bilmen gerekenler</h2><ul><li>KızılFire çok yeni ve bağımsız bir güvenlik denetiminden geçmedi. Bankacılık ve alışveriş siteleri bu yüzden {0} ile açılır.</li><li>Bir site bozuk görünürse araç çubuğundaki motor düğmesine bas: site öteki motorla açılır ve Kızıl bunu hatırlar.</li></ul>
<h2>Yapımcılar</h2><ul><li><b>Ozispro</b>: fikir, deneme, hata ayıklama, arayüz tasarlama, tarayıcı animasyonlarını yapma</li><li><b>Claude</b>: motorun mimarisi, kodun yazımı</li></ul>
<h2>Lisans</h2><p>Copyright (C) 2026 Ozispro. Kızıl özgür yazılımdır: GNU Genel Kamu Lisansı sürüm 3 (GPL-3.0) koşullarıyla kullanabilir, değiştirebilir ve dağıtabilirsin. Hiçbir garanti verilmez.</p><p><b>YDKOS modeli</b> (Yapay Destek ile Kare Oluşturma Sistemi): Copyright (C) 2026 Ozispro. Tüm hakları saklıdır. Ayrı inen bu dosya GPL kapsamında değildir; Ozispro'nun izni olmadan dağıtılamaz ve başka yerde kullanılamaz. YDKOS'un kodu GPL-3.0'dır.</p><p><a href=\"https://github.com/Ozispro/kizil\">Kaynak kod</a> · <a href=\"kizil:lisanslar\">Lisans metinleri ve kullanılan parçalar</a></p></div>", web::NAME, e(&surum::engine()), surum::name(), surum::version(), surum::logo(),
        if crate::uzak::able() { "Betikli her site kendi kapalı sürecinde açılır: dosyalarına, ağa ve öteki programlara oradan ulaşamaz." } else { "V8 yalnızca PhET ve YouTube adreslerinde çalışır, öteki siteleri Boa yorumlar." }))
}

/// GPL-3.0 metni ve kullanılan parçaların lisansları
pub fn licenses() -> String {
    let mut t = String::new();
    let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&include_bytes!("../assets/lisanslar.gz")[..]), &mut t);
    shell("Lisanslar", &format!("<div class=\"wrap\"><h1>Lisanslar</h1><pre style=\"white-space:pre-wrap;font-family:Consolas,monospace;font-size:12.5px;color:#c4c4d0\">{}</pre></div>", e(&t)))
}

pub const FAILED: &str = "Sayfa açılamadı";
/// WebKit'in tek satırlık İngilizce hata sayfasının yerine
#[cfg(target_os = "linux")]
pub fn failed(url: &str, msg: &str) -> String {
    format!("<!doctype html><meta charset=utf-8><title>{FAILED}</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#0f0f14;color:#f3f3f7;font:17px/1.5 sans-serif}}div{{max-width:640px;padding:24px}}h1{{font-size:30px;margin:0 0 12px}}p{{color:#c4c4d0;overflow-wrap:anywhere}}a{{display:inline-block;margin-top:10px;padding:12px 24px;border-radius:12px;background:#ff2f4f;color:#fff;text-decoration:none}}</style><div><h1>{FAILED}</h1><p>{}</p><p>{}</p><a href=\"{}\">Yeniden dene</a></div>", e(msg), e(url), e(url))
}
pub fn error(url: &str, msg: &str) -> String {
    let url = crate::dosya::shown(url);
    let u: String = url::form_urlencoded::byte_serialize(url.as_bytes()).collect();
    let other = if url.starts_with("file:") { String::new() } else { format!(" &nbsp; <a class=\"btn g\" href=\"kizil:chromium?u={u}\">{} ile aç</a>", web::NAME) };
    shell(FAILED, &format!("<div class=\"wrap\" style=\"padding-top:90px\"><h1>Sayfa açılamadı</h1><p style=\"font-size:17px;color:#d9d9e2\">{}</p><p style=\"overflow-wrap:break-word\">{}</p><p style=\"margin-top:22px\"><a class=\"btn\" href=\"kizil:git?u={u}\">Yeniden dene</a>{other}</p></div>", e(msg), e(&url)))
}
