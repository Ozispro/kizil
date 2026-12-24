// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Sürüme özel ad ve görünüm. Pardus TYPHOON (`--features typhoon`) her Kızıl ile aynı motoru kullanır;
//! farkı yalnızca buradaki adlar, yazılar ve renklerdir. İkisi yan yana kurulabilir: verileri ve paketleri ayrıdır.
use crate::page::html_escape as e;

pub const TYPHOON: bool = cfg!(feature = "typhoon");

const fn pick(plain: &'static str, typhoon: &'static str) -> &'static str {
    if TYPHOON { typhoon } else { plain }
}
pub const NAME: &str = pick("Kızıl", "Kızıl TYPHOON");
pub const VERSION: &str = pick(concat!("Kizil V.", env!("CARGO_PKG_VERSION")), concat!("Kizil TYPHOON V.", env!("CARGO_PKG_VERSION")));
/// Veri klasörünün ve anahtarlıktaki kaydın adı
pub const DATA: &str = pick("Kizil-Motor", "Kizil-Typhoon");
/// Pencere sınıfı; .desktop dosyasındaki StartupWMClass ile aynı olmalı
#[cfg(target_os = "linux")]
pub const CLASS: &str = pick("kizil", "kizil-typhoon");
pub const LOGO: &str = pick(include_str!("../assets/logo.svg"), include_str!("../assets/logo-typhoon.svg"));
/// Boş arama kutusunda yazan
pub const HINT: &str = pick("Ara ya da adres yaz", "Tayfun ve Kenan hocaya selam!");
/// Başlangıç sayfasının üst rengi
pub const SKY: &str = pick("#26101a", "#0b2f3d");

/// Motorun ekranda görünen adı ve sürümü
pub fn engine() -> String {
    if TYPHOON { "KızılFire+ Engine 3.8 V12 TURBO".into() } else { format!("{} v{}", crate::web::OWN, crate::ENGINE) }
}

/// Kılavuz konusunun köşeleri: Kenan hocanın tarihi, Tayfun hocanın İngilizcesi
pub struct Note {
    pub id: &'static str,
    /// Konunun kutusundaki kısa başlık
    pub when: &'static str,
    fact: &'static str,
    /// Konuyu denerken aranacak şey
    ask: &'static str,
    en: &'static str,
    tr: &'static str,
    say: &'static str,
}

#[rustfmt::skip]
pub const NOTES: &[Note] = &[
    Note { id: "ara", when: "1513, Piri Reis haritası", fact: "Piri Reis ünlü dünya haritasını 1513'te çizdi. Aradığı kıyıları bulmak için birçok eski haritayı karşılaştırmıştı.", ask: "Piri Reis haritası", en: "search", tr: "aramak", say: "I search for old maps." },
    Note { id: "yanyana", when: "MÖ 13. yüzyıl, Kadeş Antlaşması", fact: "Hititler ile Mısırlılar Kadeş Antlaşması'nı iki ayrı dilde yazdı. İki metin bugün hâlâ yan yana konup karşılaştırılıyor.", ask: "Kadeş Antlaşması", en: "side by side", tr: "yan yana", say: "Read the two texts side by side." },
    Note { id: "ders", when: "1067, Nizamiye Medresesi", fact: "Büyük Selçuklu veziri Nizamülmülk'ün Bağdat'taki medresesi 1067'de derslere başladı.", ask: "Nizamiye Medresesi", en: "lesson", tr: "ders", say: "Our lesson starts now." },
    Note { id: "sekme", when: "8. yüzyıl, Orhun Yazıtları", fact: "Orhun Yazıtları tek taş değildir: Tonyukuk, Kül Tigin ve Bilge Kağan için ayrı ayrı dikildi. Sekmeler gibi, her birinin anlattığı başka.", ask: "Orhun Yazıtları", en: "tab", tr: "sekme", say: "Open a new tab, please." },
    Note { id: "gerigetir", when: "1822, Rosetta Taşı", fact: "Mısır hiyerogliflerini okumak yüzyıllarca unutulmuştu. Champollion, Rosetta Taşı'nın yardımıyla 1822'de bu yazıyı geri getirdi.", ask: "Rosetta Taşı", en: "restore", tr: "geri getirmek", say: "Can you restore my last tab?" },
    Note { id: "gizli", when: "2. Dünya Savaşı, Enigma", fact: "Almanya, 2. Dünya Savaşı'nda gizli iletilerini Enigma makinesiyle şifreledi. İngiltere'deki Bletchley Park'ta çalışanlar bu şifreyi çözdü.", ask: "Enigma makinesi", en: "private", tr: "özel, gizli", say: "This is a private tab." },
    Note { id: "yerimi", when: "17. yüzyıl, Evliya Çelebi", fact: "Evliya Çelebi gezdiği yerleri unutmamak için yazdı. Seyahatname on cilt tuttu.", ask: "Evliya Çelebi Seyahatname", en: "bookmark", tr: "yer imi", say: "I added a bookmark." },
    Note { id: "gecmis", when: "MÖ 5. yüzyıl, Herodot", fact: "\"Tarihin babası\" denen Herodot, bugünkü Bodrum'da, eski adıyla Halikarnassos'ta doğdu.", ask: "Herodot Halikarnassos", en: "history", tr: "hem tarih hem geçmiş", say: "History is my favourite lesson." },
    Note { id: "indir", when: "1855, Osmanlı'da telgraf", fact: "Osmanlı telgrafla Kırım Savaşı sırasında, 1855'te tanıştı. Günler süren haber artık dakikalar içinde geliyordu.", ask: "Osmanlı'da telgraf Kırım Savaşı", en: "download", tr: "indirmek", say: "Download the file first." },
    Note { id: "sifre", when: "MÖ 1. yüzyıl, Sezar şifresi", fact: "Julius Caesar gizli mektuplarında her harfin yerine alfabede üç sıra ötedekini yazardı. Bugün buna Sezar şifresi deniyor.", ask: "Sezar şifresi", en: "password", tr: "şifre, parola", say: "Never share your password." },
    Note { id: "aktar", when: "1928, Harf Devrimi", fact: "Yeni Türk harfleri 1 Kasım 1928'de kabul edildi. Bütün bir ülke yazısını yeni alfabeye taşıdı.", ask: "Harf Devrimi 1928", en: "import", tr: "içe aktarmak", say: "Import your bookmarks." },
    Note { id: "bul", when: "1870'ler, Truva kazıları", fact: "Heinrich Schliemann 1870'lerde Çanakkale'deki Hisarlık tepesini kazdı ve Truva'nın kalıntılarını ortaya çıkardı.", ask: "Truva kazıları Hisarlık", en: "find", tr: "bulmak", say: "Find the word on this page." },
    Note { id: "buyut", when: "1610, Galileo'nun teleskobu", fact: "Galileo 1610'da teleskobuyla Jüpiter'in dört büyük uydusunu gözledi.", ask: "Galileo Jüpiter uyduları 1610", en: "zoom in", tr: "yakınlaştırmak", say: "Zoom in, I can't read it." },
    Note { id: "motor", when: "1769, James Watt", fact: "James Watt, buhar makinesini çok daha verimli yapan buluşunun patentini 1769'da aldı.", ask: "James Watt buhar makinesi", en: "engine", tr: "motor", say: "This engine is fast." },
    Note { id: "reklam", when: "5. yüzyıl, İstanbul surları", fact: "İstanbul'un kara surları 5. yüzyılda, II. Theodosius döneminde yapıldı. Fatih Sultan Mehmed bu surları 1453'te aştı.", ask: "İstanbul kara surları", en: "block", tr: "engellemek", say: "Block the ads." },
    Note { id: "guncelle", when: "1729, Müteferrika matbaası", fact: "İbrahim Müteferrika'nın matbaasında basılan ilk kitap, 1729'da çıkan Vankulu Lügati'dir.", ask: "İbrahim Müteferrika Vankulu Lügati", en: "update", tr: "güncellemek", say: "Update your browser." },
    Note { id: "kisayol", when: "1869, Süveyş Kanalı", fact: "1869'da açılan Süveyş Kanalı, Avrupa'dan Asya'ya giden gemileri Afrika'yı dolaşmaktan kurtardı. Tarihin en ünlü kısayollarından biri.", ask: "Süveyş Kanalı 1869", en: "shortcut", tr: "kısayol", say: "Learn this shortcut." },
];

const CSS: &str = "<style>.kose{display:flex;flex-wrap:wrap;gap:14px;max-width:900px;margin:0 auto 30px}.kose div{flex:1;min-width:250px;background:#10222b;border:1px solid #1d4250;border-radius:14px;padding:14px 18px;text-align:left}.kose h2{font-size:14px;margin:0 0 6px;color:#5fd6e6}.kose p{color:#d5e3e8;margin:4px 0;font-size:14px}</style>";

fn corners(n: &Note) -> String {
    let q: String = url::form_urlencoded::byte_serialize(n.ask.as_bytes()).collect();
    format!("{CSS}<div class=\"kose\"><div><h2>Kenan hocanın tarih köşesi</h2><p><b>{}</b></p><p>{}</p><p><a href=\"kizil:ara?q={q}\">\"{}\" ara</a></p></div><div><h2>Tayfun hocanın İngilizce köşesi</h2><p><b>{}</b>: {}</p><p>{}</p></div></div>",
        e(n.when), e(n.fact), e(n.ask), e(n.en), e(n.tr), e(n.say))
}
/// Kılavuz konusunun altındaki köşeler; öteki sürümlerde boş
pub fn lesson(id: &str) -> String {
    note(id).map_or(String::new(), |n| format!("<div style=\"height:18px\"></div>{}", corners(n)))
}
pub fn note(id: &str) -> Option<&'static Note> {
    NOTES.iter().find(|n| TYPHOON && n.id == id)
}
/// Başlangıç sayfasında her gün başka bir köşe
pub fn today() -> String {
    if !TYPHOON { return String::new() }
    let day = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs() / 86400) as usize;
    format!("<div style=\"padding:0 24px\">{}</div>", corners(&NOTES[day % NOTES.len()]))
}
/// Ayarlar sayfasındaki bölüm
pub fn teachers() -> &'static str {
    if TYPHOON { "<h2>Hocalarımız</h2><div class=\"set\"><div>Tayfun hocamız<p>İngilizceci. Typhoon da İngilizcede tayfun demek.</p></div><span class=\"tag\">İngilizce</span></div><div class=\"set\"><div>Kenan hocamız<p>Tarihçi. Kılavuzun her konusunda bir tarih köşesi var.</p></div><span class=\"tag\">Tarih</span></div>" } else { "" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_a_note() {
        let ids = |l: Vec<&'static str>| { let mut l = l; l.sort(); l };
        assert_eq!(ids(NOTES.iter().map(|n| n.id).collect()), ids(crate::guide::TOPICS.iter().map(|t| t.id).collect()));
        // Köşeler yalnızca TYPHOON'da görünür
        for t in [lesson("ara"), today(), teachers().to_string()] { assert_eq!(t.contains("Kenan hoca"), TYPHOON) }
        assert_eq!(crate::guide::page("ara", "").contains("Piri Reis"), TYPHOON);
        // Açılış animasyonu logoyu satırlarından böler
        assert_eq!(LOGO.lines().count(), crate::own::LOGO.lines().count());
        #[cfg(target_os = "linux")]
        assert!(include_str!("../linux/kizil.desktop").contains("StartupWMClass=kizil\n"));
    }
}
