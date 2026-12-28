// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
//! Kullanım kılavuzu (`kizil:kilavuz`): konu listesi, arama, resimli kısa adımlar ve "Yerini göster".
use crate::{own::shell, page::html_escape as e, surum, ui::svg_icon, web};

/// Özelliğin penceredeki yeri
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Addr, New, Split, Star, Pin, Down, Tab, Engine, /** Video kare hızı */ Ydkos, Row(&'static str) }

pub struct Topic {
    pub id: &'static str,
    icon: &'static str,
    title: &'static str,
    /// Aramada bulunması istenen öteki sözcükler
    words: &'static str,
    pub place: Option<Place>,
    /// "Yerini göster" deyince okun yanında yazan
    pub say: &'static str,
    steps: &'static [&'static str],
    tips: &'static [&'static str],
}

const SETTINGS: Place = Place::Row("Ayarlar");
const TOOLS: Place = Place::Row("Sayfa araçları");
const MENU: &str = "Sağ üstteki <b>üç çizgiye</b> bas.";

#[rustfmt::skip]
pub const TOPICS: &[Topic] = &[
    Topic { id: "ara", icon: "ara", title: "Arama yap, siteye git", words: "adres çubuğu google bul link yaz arama motoru duckduckgo", place: Some(Place::Addr), say: "Aradığını buraya yaz",
        steps: &["Üstteki <b>uzun kutuya</b> tıkla.", "Aradığın şeyi ya da site adresini yaz.", "<kbd>Enter</kbd>'a bas."],
        tips: &["Arama motorunu <a href=\"kizil:ayarlar\">Ayarlar</a>'dan değiştirebilirsin: Google, DuckDuckGo, Mojeek ya da Vikipedi.", "Yeşil kilit, bağlantının şifreli olduğunu gösterir. Turuncu uyarı görürsen o sayfaya şifre yazma."] },
    Topic { id: "yanyana", icon: "yan", title: "İki sayfayı yan yana aç", words: "2 sayfa ikili tab ekranı böl ikiye bölme bölünmüş split çift ekran aynı anda modu", place: Some(Place::Split), say: "Ekranı ikiye bölen düğme bu",
        steps: &["Sağ üstteki <b>Yan yana</b> düğmesine bas. Ekran ikiye bölünür.", "Yeni açılan tarafa ikinci siteyi yaz.", "Tek sayfaya dönmek için <b>aynı düğmeye</b> yeniden bas."],
        tips: &["Açık bir sekmeyi yanına almak için ona sağ tıkla, <b>Açık sekmeyle yan yana göster</b>'i seç.", "Üstünde renkli çizgi olan sayfa seçilidir. Ötekine geçmek için içine tıkla.", "Genişliği ayarlamak için aradaki çizgiyi sürükle.", "Pencere darsa düğmenin yazısı gizlenir, yalnızca iki sütunlu simgesi kalır."] },
    Topic { id: "ders", icon: "tam", title: "Derste simülasyon ya da video aç", words: "phet okul öğretmen fizik kimya matematik biyoloji deney simülasyon youtube akıllı tahta parmak", place: Some(Place::Addr), say: "Buraya phet.colorado.edu/tr yaz",
        steps: &["Üstteki <b>uzun kutuya</b> <b>phet.colorado.edu/tr</b> yaz, <kbd>Enter</kbd>'a bas.", "Simülasyonunu seç, <b>oynat</b> düğmesine bas.", "Parçaları fareyle ya da <b>parmağınla</b> sürükle."],
        tips: &["Sayfanın bütün ekranı kaplaması için <kbd>F11</kbd>'e bas, çıkmak için yeniden bas.", "YouTube videosunda sağ alttaki köşeli düğme tam ekran yapar. Çıkmak için <kbd>Esc</kbd>'e bas.", "Simülasyonlar KızılFire'da açılır ve az bellek kullanır. YouTube videoları da KızılFire'da oynar.", "Simülasyonun resmini kaydetmek için onun sağ altındaki <b>PhET</b> menüsünü aç, <b>Ekran görüntüsü</b>'nü (Screenshot) seç.", "Simülasyon ders sırasında dondu mu? Adres kutusunun solundaki <b>yenile</b> düğmesine bas."] },
    Topic { id: "sekme", icon: "arti", title: "Yeni sekme aç, sekme kapat", words: "tab artı çarpı bağlantı link", place: Some(Place::New), say: "Yeni sekme için artıya bas",
        steps: &["Açmak için sekmelerin yanındaki <b>artıya</b> bas.", "Kapatmak için sekmenin <b>çarpısına</b> bas."],
        tips: &["Bağlantıyı yeni sekmede açmak için <kbd>__CTRL__</kbd> basılıyken tıkla.", "Kızıl'ı yeniden açınca sekmelerin geri gelir. İstemezsen Ayarlar'dan <b>Açık sekmeleri hatırla</b>'yı kapat.", "Arka planda en çok üç __MOTOR__ sekmesi açık kalır. Ötekiler uyur, tıklayınca yeniden yüklenir."] },
    Topic { id: "sekmesabit", icon: "igne", title: "Sekmeyi sabitle", words: "pin pinle iğne sabit sekme küçült hep açık kapanmasın raptiye", place: Some(Place::Tab), say: "Sekmeye sağ tıkla, Sekmeyi sabitle'yi seç",
        steps: &["Üstteki <b>sekmeye</b> sağ tıkla. Akıllı tahtada parmağını basılı tut.", "<b>Sekmeyi sabitle</b>'ye bas. Sekme küçülür ve en sola geçer."],
        tips: &["Sabitlenen sekme yanlışlıkla kapanmaz ve Kızıl'ı yeniden açınca geri gelir.", "Geri almak için ona sağ tıkla, <b>Sekmenin sabitlemesini kaldır</b>'a bas.", "Gizli sekmeler ve başlangıç sayfası sabitlenmez."] },
    Topic { id: "sekmegrup", icon: "grup", title: "Sekmeleri grupla", words: "grup renk klasör topla düzenle ders ödev ayır sekme grubu", place: Some(Place::Tab), say: "Sekmeye sağ tıkla, Yeni gruba ekle'yi seç",
        steps: &["Üstteki <b>sekmeye</b> sağ tıkla. Akıllı tahtada parmağını basılı tut.", "<b>Yeni gruba ekle</b>'ye bas.", "Gruba bir ad yaz, <kbd>Enter</kbd>'a bas."],
        tips: &["Grubun <b>adına</b> basınca sekmeleri gizlenir, yeniden basınca açılır.", "Başka sekmeyi gruba almak için onu iki üyenin arasına sürükle ya da sağ tık menüsünden grubu seç.", "Rengini ve adını değiştirmek için grubun adına sağ tıkla. <b>Grubu dağıt</b> sekmeleri kapatmaz.", "Gruptaki sayfadan yeni sekmede açtığın bağlantı aynı gruba girer."] },
    Topic { id: "sekmesol", icon: "dikey", title: "Sekmeleri sola al", words: "dikey sekmeler yan liste sol kenar taşı sürükle sırala vertical", place: Some(Place::Tab), say: "Sekmeye sağ tıkla, Sekmeleri sola al'ı seç",
        steps: &["Herhangi bir <b>sekmeye</b> sağ tıkla.", "<b>Sekmeleri sola al</b>'a bas."],
        tips: &["Alttaki <b>ok</b> bölümü daraltır: yalnızca simgeler kalır.", "Geri almak için sekmeye sağ tıkla, <b>Sekmeleri üste al</b>'a bas.", "Sekmenin yerini değiştirmek için onu tutup sürükle. Üstteki sekmelerde de çalışır."] },
    Topic { id: "sekmeara", icon: "ara", title: "Açık sekmelerde ara", words: "hangi sekme kayboldu bulamıyorum çok sekme geç", place: Some(Place::Row("Sekmelerde ara")), say: "Açık sekmelerin listesi burada",
        steps: &["Sağ üst köşedeki <b>üst üste sekmeler</b> simgesine bas. Pencere darsa üç çizgili menüden <b>Sekmelerde ara</b>'yı seç.", "Sayfanın adından birkaç harf yaz, <kbd>Enter</kbd>'a bas."],
        tips: &["Daha hızlısı: <kbd>__CTRL__</kbd>, <kbd>Shift</kbd> ve <kbd>A</kbd>.", "Adres kutusuna yazarken de açık sekmeler önerilir; aynı sayfayı ikinci kez açmazsın."] },
    Topic { id: "performans", icon: "gosterge", title: "Belleği azalt, sekmeleri uyut", words: "ram bellek yavaş kasıyor donuyor performans uyku uyut sınır hızlandır gx", place: Some(Place::Row("Performans")), say: "Hangi sekme ne kadar bellek kullanıyor, burada",
        steps: &[MENU, "<b>Performans</b>'a bas.", "<b>Arkadakilerin hepsini uyut</b>'a bas."],
        tips: &["Kızıl'ın o an kullandığı bellek sağ üstte, sekmelerin yanında yazar. Ona basınca da bu sayfa açılır.", "Uyuyan sekme bellek kullanmaz ve simgesi soluk görünür. Tıklayınca sayfa yeniden yüklenir.", "Yarım saat bakmadığın sekme kendiliğinden uyur. Kızıl 1 GB'ı aşınca en eski sekme daha erken uyur. Süreyi ve <b>Bellek sınırı</b>'nı <a href=\"kizil:ayarlar\">Ayarlar</a>'dan değiştirebilirsin.", "Sabitlenmiş, gizli, ses çalan, dosya indiren ve kutusuna yazı yazdığın sekmeler kendiliğinden uyumaz."] },
    Topic { id: "sitesabit", icon: "igne", title: "Siteyi araç çubuğuna sabitle", words: "pin pinle iğne kısayol simge düğme sık girdiğim site raptiye", place: Some(Place::Pin), say: "Bir site açıkken iğne burada çıkar",
        steps: &["Sabitlemek istediğin siteyi aç.", "Adres kutusunun içindeki <b>iğneye</b> bas. Sitenin simgesi sağ üste gelir.", "Siteye gitmek için o <b>simgeye</b> bas."],
        tips: &["Kaldırmak ya da yerini değiştirmek için simgeye sağ tıkla.", "Sığmayan siteler simgelerin yanındaki <b>okun</b> içinde durur. Pencere çok darsa simgeler gizlenir."] },
    Topic { id: "gerigetir", icon: "yenile", title: "Kapattığım sekmeyi geri getir", words: "yanlışlıkla kapandı kapatılan geri al kayboldu", place: Some(Place::Row("Kapatılan sekmeyi aç")), say: "Son kapattığın sekme geri gelir",
        steps: &[MENU, "<b>Kapatılan sekmeyi aç</b>'a bas."],
        tips: &["Yeniden basarsan bir önceki de gelir. Program kapanınca bu liste sıfırlanır."] },
    Topic { id: "gizli", icon: "gizli", title: "Gizli sekme aç", words: "incognito gizlilik iz bırakma özel mor gözlük", place: Some(Place::Row("Yeni gizli sekme")), say: "Mor renkli gizli sekme açılır",
        steps: &[MENU, "<b>Yeni gizli sekme</b>'ye bas."],
        tips: &["Baktığın sayfalar geçmişe yazılmaz. Oturumların son gizli sekme kapanınca silinir.", "İndirdiğin dosyalar ve eklediğin yer imleri kalır.", "Girdiğin site, okulun ya da internet sağlayıcın bağlantını yine görebilir.", "__GIZLI__"] },
    Topic { id: "yerimi", icon: "yildiz", title: "Siteyi yer imlerine ekle", words: "yıldız kalp favori kaydet bookmark sık kullanılan çubuk çubuğu", place: Some(Place::Star), say: "Bir site açıkken yıldız burada çıkar",
        steps: &["Eklemek istediğin siteyi aç.", "Adres kutusunun içindeki <b>yıldıza</b> bas. Site, üstteki <b>yer imleri çubuğuna</b> gelir."],
        tips: &["Yanındaki <b>kalbe</b> basınca sayfa favori olur ve çubukta en başta durur. Kalbe yeniden basınca yer imi kalır, favoriden çıkar.", "Yıldıza yeniden basınca silinir. Çubuktaki adına sağ tıklayıp da silebilirsin.", "Çubuğa sığmayanlar sağdaki <b>okun</b> içindedir.", "Çubuğu gizlemek ya da göstermek için üç çizgili menüyü kullan ya da <kbd>__CTRL__</kbd>, <kbd>Shift</kbd> ve <kbd>B</kbd>'ye bas.", "Hepsi <a href=\"kizil:yerimleri\">Yer imleri</a> sayfasında. İlk 18'i başlangıç sayfasında da görünür."] },
    Topic { id: "gecmis", icon: "saat", title: "Geçmişe bak ya da sil", words: "eski siteler önceden girdiğim temizle history", place: Some(Place::Row("Geçmiş")), say: "Girdiğin siteler burada",
        steps: &[MENU, "<b>Geçmiş</b>'e bas.", "Birini silmek için <b>Sil</b>'e, hepsi için <b>Geçmişi temizle</b>'ye bas."],
        tips: &["Hiç tutulmasın istersen <a href=\"kizil:ayarlar\">Ayarlar</a>'dan <b>Geçmişi tut</b>'u kapat."] },
    Topic { id: "indir", icon: "indir", title: "İndirdiğim dosyayı bul", words: "indirilenler download indirme klasör nerede durdur iptal", place: Some(Place::Down), say: "İndirdiğin dosyalar burada",
        steps: &["Sağ üstteki <b>aşağı oka</b> bas. Son indirdiklerin açılır.", "Açmak için <b>dosyanın adına</b> bas.", "Dosyanın klasörünü görmek için yanındaki <b>klasör simgesine</b> bas."],
        tips: &["Dosya inerken okun altında kırmızı çizgi dolar. Listede hızı ve kalan süresi yazar. Bitince kırmızı nokta çıkar.", "KızılFire ile inen dosyayı durdurmak için yanındaki <b>çarpıya</b> bas. Yarıda kalırsa oradaki <b>okla</b> yeniden denersin.", "Hepsi <a href=\"kizil:indirilenler\">İndirilenler</a> sayfasında. Orada <b>Klasörde göster</b> ve <b>Listeden sil</b> de var; listeden silmek dosyayı silmez.", "Program olabilecek dosyalar tıklayınca çalışmaz, klasörü açılır.", "Gizli sekmede indirdiklerin son gizli sekme kapanınca listeden çıkar, dosyaları kalır.", "Dosya program çalıştırabiliyorsa Kızıl uyarır. Siteye güvenmiyorsan <b>Vazgeç</b> de."] },
    Topic { id: "sifre", icon: "anahtar", title: "Şifrelerimi kaydet", words: "parola giriş hesap csv otomatik doldur kayıtlı şifreler", place: Some(Place::Row("Kayıtlı şifreler")), say: "Şifrelerini buradan ekle",
        steps: &[MENU, "<b>Kayıtlı şifreler</b>'e bas.", "<b>Elle ekle</b> bölümünü doldur, <b>Kaydet</b>'e bas."],
        tips: &["O siteye girince adres kutusunda <b>anahtar</b> çıkar. Basınca şifren doldurulur.", "Başka tarayıcıdan getirmek için şifrelerini CSV dosyası olarak İndirilenler klasörüne kaydet, sonra bu sayfada <b>Aktar</b>'a bas. İş bitince <b>Dosyayı sil</b> de, çünkü o dosyayı herkes okuyabilir.", "Kızıl, siteye giriş yapınca şifreyi kendiliğinden kaydetmez.", "Şifreler bu bilgisayarda şifrelenmiş durur. __KASA__"] },
    Topic { id: "aktar", icon: "aktar", title: "Eski tarayıcımdan aktar", words: "chrome edge firefox opera taşı içe aktarma yer imleri import", place: Some(Place::Row("Başka tarayıcıdan aktar")), say: "Eski tarayıcındakileri buradan al",
        steps: &[MENU, "<b>Başka tarayıcıdan aktar</b>'a bas.", "Tarayıcını seç, <b>Aktar</b>'a bas."],
        tips: &["Yer imleri ve geçmişin en yeni 1500 kaydı gelir. Chrome ve Edge gibi tarayıcılardan açık sekmeler de gelir, Firefox'tan gelmez.", "Uzantılar gelmez. Şifreler için <a href=\"kizil:kilavuz?k=sifre\">şifre konusuna</a> bak."] },
    Topic { id: "bul", icon: "bul", title: "Sayfada sözcük bul", words: "ctrl f sayfa içinde kelime yazı arama", place: Some(Place::Row("Sayfada bul")), say: "Açık sayfanın içinde arar",
        steps: &[MENU, "<b>Sayfada bul</b>'a bas.", "Sözcüğü yaz. <kbd>Enter</kbd> sonrakine geçer."],
        tips: &["Kapatmak için <kbd>Esc</kbd>'e bas."] },
    Topic { id: "okuma", icon: "kitap", title: "Okuma modunu aç", words: "yazı oku sade makale haber reklamsız kitap reader dikkat", place: Some(TOOLS), say: "Okuma modu Sayfa araçları'nın içinde",
        steps: &["Okumak istediğin yazıyı aç.", MENU, "<b>Sayfa araçları</b>'na, sonra <b>Okuma modu</b>'na bas."],
        tips: &["Yalnızca yazı ve resimler kalır; menüler ve kutular gizlenir.", "Daha hızlısı <kbd>F9</kbd>. Yeniden basınca sayfaya dönersin.", "Uzun yazısı olmayan sayfalarda çalışmaz."] },
    Topic { id: "koyu", icon: "ay", title: "Siteyi koyu göster", words: "karanlık gece modu dark göz yoruyor beyaz parlak siyah tema", place: Some(TOOLS), say: "Koyu gösterme Sayfa araçları'nın içinde",
        steps: &["Siteyi aç.", MENU, "<b>Sayfa araçları</b>'na, sonra <b>Bu siteyi koyu göster</b>'e bas."],
        tips: &["Kızıl bu seçimi o site için hatırlar. Geri almak için aynı yerden <b>Bu siteyi kendi renginde göster</b>'e bas.", "Hepsi koyu olsun istersen <a href=\"kizil:ayarlar\">Ayarlar</a>'da <b>Aydınlık siteleri de koyulaştır</b>'ı işaretle.", "Bazı sitelerde renkler tuhaf görünebilir."] },
    Topic { id: "ekran", icon: "kamera", title: "Sayfanın resmini çek", words: "ekran görüntüsü screenshot foto resim kaydet png", place: Some(TOOLS), say: "Ekran görüntüsü Sayfa araçları'nın içinde",
        steps: &["Sayfayı aç.", MENU, "<b>Sayfa araçları</b>'na, sonra <b>Ekran görüntüsü al</b>'a bas."],
        tips: &["Sayfanın görünen bölümü İndirilenler klasörüne PNG olarak kaydedilir.", "Daha hızlısı: <kbd>__CTRL__</kbd>, <kbd>Shift</kbd> ve <kbd>S</kbd>.", "__EKRAN__"] },
    Topic { id: "baglanti", icon: "aktar", title: "Temiz bağlantı paylaş", words: "link kopyala paylaş takip izleme utm adres gönder", place: Some(TOOLS), say: "Temiz bağlantı Sayfa araçları'nın içinde",
        steps: &["Paylaşacağın sayfayı aç.", MENU, "<b>Sayfa araçları</b>'na, sonra <b>Temiz bağlantıyı kopyala</b>'ya bas."],
        tips: &["Adresin sonundaki, seni izlemeye yarayan ekler çıkarılır. Bağlantı aynı sayfayı açar.", "Bir bağlantıya sağ tıklayıp <b>Bağlantı adresini kopyala</b> dersen o da temizlenir."] },
    Topic { id: "unut", icon: "supurge", title: "Siteyi unut, tertemiz başla", words: "iz silme sil çıkış yap oturum kapat her şeyi temizle ortak bilgisayar çerez", place: Some(TOOLS), say: "İkisi de Sayfa araçları'nın içinde",
        steps: &["Unutulacak siteyi aç.", MENU, "<b>Sayfa araçları</b>'na, sonra <b>Bu siteyi unut</b>'a bas.", "Açılan sayfada <b>Siteyi unut</b>'a bas."],
        tips: &["Sitedeki oturumun kapanır; çerezleri ve geçmişteki kayıtları silinir. Yer imlerin ve şifrelerin kalır.", "Bütün siteler için <b>Tertemiz başla</b>'yı seç: sekmeler kapanır, geçmiş ve oturumlar silinir. Ortak bilgisayardan kalkarken işe yarar.", "Bu bilgisayardaki izleri siler. Girdiğin site ve okulun ağı ziyaretini yine bilebilir."] },
    Topic { id: "renk", icon: "renk", title: "Temayı ve renkleri değiştir", words: "tema temayı temalar görünüm vurgu mavi yeşil pembe turuncu kişiselleştir liquid glass sıvı cam mat saydam bulanık arka plan duvar kağıdı resim beyaz açık aydınlık renk", place: Some(Place::Row("Temalar")), say: "Bütün temalar burada",
        steps: &[MENU, "<b>Temalar</b>'a bas.", "Beğendiğin temaya bas. Hemen değişir."],
        tips: &["Aynı sayfada vurgu rengini ve arka planı seçebilir, kendi resmini koyabilirsin.", "<b>İnce ayar</b> bölümünde zemin ve yazı rengini, saydamlığı, bulanıklığı ve köşeleri değiştir, <b>Uygula</b>'ya bas.", "Beğenmezsen <b>Bu temanın ilk hâline dön</b>'e ya da <b>Klasik</b>'e bas.", "Bilgisayarın zorlanırsa <b>Cam çizimi</b>'ni <b>Hafif</b> yap."] },
    Topic { id: "buyut", icon: "buyut", title: "Yazıları büyüt ya da küçült", words: "yakınlaştır uzaklaştır zoom küçük görünmüyor okunmuyor boyut", place: Some(Place::Row("Yakınlaştır")), say: "Her basışta sayfa biraz büyür",
        steps: &[MENU, "<b>Sayfanın boyutu</b> satırındaki <b>+</b> ya da <b>−</b> düğmesine bas."],
        tips: &["Daha hızlısı: <kbd>__CTRL__</kbd> basılıyken <kbd>+</kbd> ya da <kbd>-</kbd>.", "Eski boya dönmek için aradaki <b>yüzdeye</b> bas ya da <kbd>__CTRL__</kbd> ve <kbd>0</kbd>."] },
    Topic { id: "akici", icon: "ydkos", title: "YDKOS ile videoları akıcı ve net oynat", words: "ydkos yapay destek ile kare oluşturma sistemi beta 60 fps 45 fps 30 fps kare hızı yapay zeka video takılıyor kasıyor akıcı youtube upscale kalite netleştir bulanık 720p 1080p 2k 4k istatistik gecikme ping", place: Some(Place::Ydkos), say: "Kare hızını buradan seç",
        steps: &["Üstteki <b>Open BETA</b> yazan düğmeye bas. Üzerinde iç içe iki kare vardır.", "<b>60 FPS</b>'i seç. Bilgisayarın zorlanırsa <b>45 FPS</b>'i dene.", "Görüntü de netleşsin istersen aynı menüden <b>Yapay zekâyla kaliteyi yükselt</b>'e bas."],
        tips: &["<b>YDKOS</b>'un açılımı: <b>Yapay Destek ile Kare Oluşturma Sistemi</b>. Kızıl'ın kendi yapay zekâsıdır. Modeli Copyright (C) 2026 Ozispro'ya aittir, izinsiz kullanılamaz. İlk açtığında bir kez iner (yarım MB'tan küçük).", "Çoğu video saniyede 30 karedir. YDKOS bu karelerin arasına yenilerini üretir. Videonun kendisi internetten aynı iner.", "8 ya da 15 kareli videolar da akıcılaşır. Kare ne kadar azsa yapay zekâ o kadar çok tahmin eder: hızlı hareketlerde bozulma artar.", "Kaliteyi yükseltme, ekranda kendi boyundan büyük duran videoda işe yarar: 720p videodan 1080p, 1080p videodan 2K. En çok tam ekranda fark edilir. Videoda hiç olmayan ayrıntıyı geri getiremez.", "<b>FPS ve gecikmeyi göster</b>'i seçersen videonun sol üstünde kare hızı, gecikme, atlanan ve üretilen kareler yazar. YouTube'da da çalışır.", "YDKOS <b>Open BETA</b>, yani herkesin deneyebildiği deneme aşamasında. Çok hızlı hareketlerde üretilen kareler bulanık görünebilir. Beğenmezsen aynı yerden <b>Kapalı</b>'yı seç.", "Pencere darsa düğme gizlenir. O zaman sağ üstteki menüden <b>YDKOS ve video kalitesi</b>'ya bas.", "Bilgisayar yetişemezse Kızıl önce kalite yükseltmeyi, sonra kare üretmeyi durdurur ve bunu söyler.", "Zaten 60 kare olan videolara dokunulmaz. Şifreli yayınlarda (Netflix gibi) ve başka siteye gömülü videolarda çalışmaz."] },
    Topic { id: "motor", icon: "uyari", title: "Site bozuk ya da açılmıyor", words: "çalışmıyor hata sorun motor kızılfire chromium webkit düğmeler yavaş beyaz ekran giriş oturum tanımıyor", place: Some(Place::Engine), say: "Bir site açıkken motor düğmesi burada çıkar",
        steps: &["Adres kutusunun sağındaki <b>KızılFire</b> ya da <b>__MOTOR__</b> yazan düğmeye bas.", "Site öteki motorla açılır ve Kızıl bunu hatırlar."],
        tips: &["Kızıl'ın iki motoru var. Siteler kendi motorumuz KızılFire ile açılır; Google, banka ve alışveriş gibi siteler __MOTOR__ ile. KızılFire bir sayfaya yetmezse altta __MOTOR__ önerilir, sen basmadan geçilmez.", "Kırmızı nokta KızılFire, mavi nokta __MOTOR__ demek. Pencere darsa düğme gizlenir.", "Seçimini <a href=\"kizil:ayarlar\">Ayarlar</a>'daki <b>Motoru seçilmiş siteler</b> listesinden silebilirsin.", "Sayfa hiç açılmıyorsa Ayarlar'da <b>Yalnızca HTTPS</b>'in kapalı olduğuna bak ve başka bir <b>Şifreli DNS</b> dene.", "Düzelmezse <a href=\"https://github.com/Ozispro/kizil/issues\">bize yaz</a>."] },
    Topic { id: "eklenti", icon: "arti", title: "Chrome eklentisi kullan (BETA)", words: "extension eklentiler uzantı mağaza web store crx çevirici kur ekle", place: Some(SETTINGS), say: "Eklentiler bölümü Ayarlar'ın içinde",
        steps: &["<a href=\"kizil:eklentiler\">Eklentiler</a> sayfasını aç, <b>Chrome eklentilerini kullan</b> düğmesini aç.", "Eklentinin Chrome Web Mağazası bağlantısını kutuya yapıştır, <b>Kur</b>'a bas.", "Neye eriştiğini oku, sonra eklentinin <b>kendi düğmesini</b> aç.", "Açık sayfaları <b>yenile</b>."],
        tips: &["Eklentiler başta kapalıdır. Yalnızca güvendiğin eklentiyi aç.", "Her eklenti çalışmaz: reklam engelleyici, VPN, tema ve ekran kaydı eklentileri Kızıl'da çalışmaz. Sayfa, kurduğun eklentide nelerin eksik olduğunu yazar.", "Eklentiler yalnızca KızılFire ile açılan sayfalarda çalışır, gizli sekmelerde çalışmaz.", "Düğmesi olan eklentiyi çalıştırmak için sitede <b>sağ tıkla</b>, menüden adını seç. Akıllı tahtada parmağını basılı tut."] },
    Topic { id: "reklam", icon: "kalkan", title: "Reklamlar ve gizlilik", words: "adblock engelle izleyici çerez sil oturum kapat dns https güvenlik", place: Some(SETTINGS), say: "Reklam ve gizlilik ayarları burada",
        steps: &[MENU, "<b>Ayarlar</b>'a bas.", "<b>Güvenlik ve gizlilik</b> bölümünden seç.", "Alttaki <b>Kaydet</b>'e bas."],
        tips: &["Reklam engelleyici açık gelir. __REKLAM__", "Şifreli DNS, hangi siteye girdiğini sorarken bağlantıyı şifreler. Kapalı gelir, <a href=\"kizil:ayarlar\">Ayarlar</a>'dan açabilirsin. __DNS__", "Bir siteye girince Kızıl'ı kapatıp açsan da girişin açık kalır. İstemezsen <b>Oturumları hatırla</b>'yı kapat.", "Her yerden çıkmak için Ayarlar'da <b>Bütün çerezleri ve oturumları sil</b>'e bas."] },
    Topic { id: "guncelle", icon: "yukari", title: "Kızıl'ı güncelle", words: "yeni sürüm versiyon update yükle animasyon", place: Some(SETTINGS), say: "Şimdi denetle düğmesi Ayarlar'ın içinde",
        steps: &["__YUKLE__"],
        tips: &["<b>Sonra</b> dersen menünün en üstünde bekler.", "Kendin bakmak için <a href=\"kizil:ayarlar\">Ayarlar</a>'da <b>Şimdi denetle</b>'ye bas.", "Kapatmak için <b>Kendiliğinden güncelle</b>'nin işaretini kaldır, <b>Kaydet</b>'e bas."] },
    Topic { id: "kisayol", icon: "klavye", title: "Klavye kısayolları", words: "tuş ctrl alt hızlı tam ekran f11", place: None, say: "", steps: &[], tips: &[] },
];

pub fn find(id: &str) -> Option<&'static Topic> {
    TOPICS.iter().find(|t| t.id == id)
}

/// Küçük harf, Türkçe harfler ve etiketler sadeleşir: "Şifre" ile "sifre" aynı sayılır
fn fold(s: &str) -> String {
    let mut tag = false;
    s.chars().filter_map(|c| {
        match c { '<' => tag = true, '>' if tag => { tag = false; return Some(' ') } _ => {} }
        if tag { return None }
        Some(match c { 'İ' | 'I' | 'ı' => 'i', 'Ş' | 'ş' => 's', 'Ğ' | 'ğ' => 'g', 'Ü' | 'ü' => 'u', 'Ö' | 'ö' => 'o', 'Ç' | 'ç' => 'c', c if c.is_alphanumeric() => c.to_lowercase().next().unwrap_or(c), _ => ' ' })
    }).collect()
}

/// En uygun konular önce. Sözcüğün eki farklı olabilir ("sekmeyi", "sekmeler"), bu yüzden başı karşılaştırılır.
fn search(q: &str) -> Vec<&'static Topic> {
    const SKIP: &str = " nasil nerede nereden neden icin olan bir bu ne var mi mu ve ya da ile gibi istiyorum yapilir yaparim yapabilirim yap kullanilir acilir kizil tarayici ozellik ";
    let q = fold(q);
    let words: Vec<String> = q.split_whitespace().filter(|w| !SKIP.contains(&format!(" {w} "))).map(|w| w.chars().take(5).collect()).collect();
    let has = |hay: &str, w: &str| hay.split_whitespace().any(|h| h.starts_with(w));
    let mut l: Vec<(usize, &Topic)> = TOPICS.iter().map(|t| {
        let (head, body) = (fold(&format!("{} {}", t.title, t.words)), fold(&[t.steps, t.tips].concat().join(" ")));
        (words.iter().map(|w| if has(&head, w) { 4 } else if has(&body, w) { 1 } else { 0 }).sum(), t)
    }).filter(|x| x.0 > 0).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    let best = l.first().map_or(0, |x| x.0);
    l.into_iter().filter(|x| x.0 * 2 >= best).map(|x| x.1).collect()
}

fn icon(n: &str, size: u32, c: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 24 24\"><path d=\"{}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"1.7\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>", svg_icon(n))
}

/// Pencerenin üst bölümünün küçük resmi; aranan düğme kırmızı kutudadır
fn picture(p: Place) -> String {
    let b = |n: &str, on: bool| format!("<span class=\"b{}\">{}</span>", if on { " on" } else { "" }, icon(n, 20, if on { "#ffffff" } else { "#77778a" }));
    let row = if let Place::Row(r) = p { Some(r) } else { None };
    let menu = row.map_or(String::new(), |r| format!("<div class=\"mn\"><i></i><i></i><b>{}</b><i></i></div>", e(r)));
    format!("<div class=\"pic\"><div class=\"tb\"><span class=\"t1{}\">Sekme</span>{}</div><div class=\"br\">{}{}{}{}<span class=\"ad{}\"><em>{}</em>{}</span>{}<span class=\"pl{}\">KızılFire</span>{}{}</div>{menu}</div>",
        if p == Place::Tab { " on" } else { "" }, b("arti", p == Place::New), b("geri", false), b("ileri", false), b("yenile", false), b("ev", false),
        if p == Place::Addr { " on" } else { "" }, if p == Place::Addr { surum::hint() } else { "ornek.com" }, format!("{}{}", b("igne", p == Place::Pin), b("yildiz", p == Place::Star)), if p == Place::Ydkos { format!("<span class=\"yn on\">{}Open BETA</span>", icon("ydkos", 18, "#ffffff")) } else { String::new() },
        if p == Place::Engine { " on" } else { "" }, format!("<span class=\"yn{}\">{}Yan yana</span>", if p == Place::Split { " on" } else { "" }, icon("yan", 18, if p == Place::Split { "#ffffff" } else { "#77778a" })), format!("{}{}", b("indir", p == Place::Down), b("menu", row.is_some())))
}

const CSS: &str = "<style>.wrap{max-width:900px}form{display:flex;gap:8px;background:#1a1a24;border:1px solid #34343f;border-radius:26px;padding:5px 5px 5px 8px;margin:18px 0 24px}form input{flex:1;min-width:0;background:none!important;border:0!important}form button{border-radius:22px}
.g{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:12px}.d{display:flex;align-items:center;gap:14px;background:#17171f;border:1px solid #23232e;border-radius:14px;padding:15px 16px;color:#ececf2}.d span{flex:1}.i{flex:none!important;width:40px;height:40px;border-radius:11px;background:#2a1119;padding:9px}.i svg,.b svg{display:block}
.pic{background:#0a0a0f;border:1px solid #2c2c39;border-radius:12px;margin:18px 0;overflow:hidden}.tb{display:flex;align-items:center;gap:6px;padding:7px 10px 0}.t1{background:#17171f;border-radius:8px 8px 0 0;padding:4px 60px 4px 14px;font-size:12px;color:#77778a}.br{display:flex;align-items:center;gap:4px;background:#17171f;padding:8px 10px}
.b{flex:none;width:32px;height:32px;padding:6px;border-radius:8px}.ad{flex:1;display:flex;align-items:center;background:#20202b;border-radius:10px;height:34px;padding:0 4px 0 14px;font-size:13px;color:#77778a}.ad em{flex:1;font-style:normal}.pl{background:#20202b;border-radius:14px;padding:4px 13px;font-size:12px;color:#77778a;margin:0 4px}
.yn{display:flex;align-items:center;gap:6px;height:32px;border-radius:8px;padding:0 10px;font-size:12px;color:#77778a}.on{background:#ff3355!important;color:#ffffff!important}.mn{width:230px;margin:4px 10px 12px auto;background:#1b1b25;border:1px solid #2c2c39;border-radius:10px;padding:8px}.mn i{display:block;height:8px;border-radius:4px;background:#2c2c39;margin:9px 60px 9px 10px}.mn b{display:block;background:#ff3355;color:#ffffff;border-radius:7px;padding:6px 10px;font-size:13px;font-weight:600}
.st{display:flex;gap:14px;align-items:center;margin:12px 0;font-size:17px;color:#ececf2}.st span{flex:none;width:32px;height:32px;line-height:32px;border-radius:16px;background:#ff3355;color:#ffffff;text-align:center;font-weight:600;font-size:15px}.st div{flex:1}
.tp{background:#17171f;border:1px solid #22222d;border-radius:12px;padding:8px 20px;margin-top:24px}.tp li{margin:8px 0;color:#c4c4d0}.tp ul{margin:6px 0;padding-left:18px}.tp h2{margin:8px 0 0}
table{width:100%;border-collapse:collapse}td{padding:7px 0;border-bottom:1px solid #22222d;color:#c4c4d0}td.s{width:230px}kbd{display:inline-block;background:#262632;border:1px solid #3a3a49;border-radius:6px;padding:1px 8px;color:#ececf2;font-family:'Segoe UI',system-ui,sans-serif;font-size:13px}</style>";

/// `k`: konu, `q`: aranan. İkisi de yoksa bütün konular listelenir.
pub fn page(k: &str, q: &str) -> String {
    if let Some(t) = find(k) { return topic(t) }
    let hits = search(q);
    let (note, l): (String, Vec<&Topic>) = if q.trim().is_empty() { ("Ne yapmak istiyorsun? Yaz ya da aşağıdan seç.".into(), TOPICS.iter().collect()) }
        else if hits.is_empty() { (format!("\"{}\" için bir şey bulunamadı. Bütün konular aşağıda.", e(q)), TOPICS.iter().collect()) }
        else { (format!("\"{}\" için bulunanlar. <a href=\"kizil:kilavuz\">Bütün konuları göster</a>", e(q)), hits) };
    let tiles: String = l.iter().map(|t| format!("<a class=\"d\" href=\"kizil:kilavuz?k={}\"><span class=\"i\">{}</span><span>{}{}</span></a>", t.id, icon(t.icon, 22, "#ff6b84"), t.title, surum::small(t.id))).collect();
    shell("Kılavuz", &format!("{CSS}<div class=\"wrap\"><h1>Kılavuz</h1><p>{note}</p><form action=\"kizil:kilavuz\"><input type=\"text\" name=\"q\" value=\"{}\" placeholder=\"Örnek: ekranı ikiye böl\"><button>Bul</button></form><div class=\"g\">{tiles}</div></div>", e(q)))
}

fn topic(t: &Topic) -> String {
    let steps: String = t.steps.iter().enumerate().map(|(i, s)| format!("<div class=\"st\"><span>{}</span><div>{s}</div></div>", i + 1)).collect();
    let show = t.place.map_or(String::new(), |p| format!("{}<p><a class=\"btn\" href=\"kizil:yer?k={}\">Yerini göster</a></p>", picture(p), t.id));
    let tips: String = t.tips.iter().map(|s| fill(s)).filter(|s| !s.is_empty()).map(|s| format!("<li>{s}</li>")).collect();
    let tips = if tips.is_empty() { tips } else { format!("<div class=\"tp\"><h2>Bilmen iyi olur</h2><ul>{tips}</ul></div>") };
    let keys = if t.id == "kisayol" { format!("<table>{}</table>", keys()) } else { String::new() };
    shell("Kılavuz", &format!("{CSS}<div class=\"wrap\"><p><a href=\"kizil:kilavuz\">‹ Bütün konular</a></p><h1>{}</h1>{}{show}{}{tips}{}</div>", t.title, fill(&steps), fill(&keys), surum::lesson(t.id)))
}

/// Sisteme göre değişen yerler
fn fill(s: &str) -> String {
    let (win, mac) = (cfg!(windows), cfg!(target_os = "macos"));
    s.replace("__CTRL__", if mac { "Cmd" } else { "Ctrl" }).replace("__MOTOR__", web::NAME)
        .replace("__GIZLI__", if mac { "Mac'te WebKit ile açılan gizli sayfalarda şifreli DNS ve reklam listesi çalışmaz." } else if win { "" } else { "Linux'ta WebKit ile açılan gizli sekmeler oturumu birbiriyle paylaşmaz." })
        .replace("__KASA__", if win { "Anahtarı Windows Kimlik Bilgisi Yöneticisi'nde saklanır." } else if mac { "Anahtarı Mac'in Anahtar Zinciri'nde saklanır." } else { "Anahtarı sistemin anahtarlığında saklanır; anahtarlık yoksa şifre kaydedilemez." })
        .replace("__EKRAN__", if win { "Chromium ile açılan sayfalarda bunun yerine <kbd>Windows</kbd>, <kbd>Shift</kbd> ve <kbd>S</kbd>'ye bas." } else if mac { "WebKit ile açılan sayfalarda çalışmaz." } else { "" })
        .replace("__REKLAM__", if win { "Kapatıp açtıysan Kızıl'ı yeniden başlat." } else if mac { "WebKit ile açılan sitelerde yalnızca YouTube reklamları kesilir." } else { "" })
        .replace("__DNS__", if mac { "WebKit, Mac'in kendi DNS'ini kullanır." } else { "" })
        .replace("__YUKLE__", if cfg!(target_os = "macos") { "Yeni sürüm çıkınca üstte bir pencere açılır. <b>Sayfayı aç</b>'a bas, yeni sürümü oradan indirip kur." } else { "Kızıl her açılışta yeni sürüme kendisi bakar; sol üstte <b>Güncellemeler taranıyor</b> yazar. Yeni sürüm varsa inişini oradaki çubuktan izlersin, basınca yazı kapanır. Üstte pencere çıkınca <b>Yeniden başlat</b>'a bas; sekmelerin geri açılır." })
}

fn keys() -> String {
    let mac = cfg!(target_os = "macos");
    [
        ("__CTRL__+L", "Adres kutusuna geç", true),
        ("__CTRL__+T", "Yeni sekme", true),
        ("__CTRL__+W", "Sekmeyi kapat", true),
        ("__CTRL__+Shift+T", "Kapatılan sekmeyi aç", true),
        ("__CTRL__+Shift+A", "Açık sekmelerde ara", true),
        ("__CTRL__+Shift+Y", "Yan yana iki sayfa", true),
        ("__CTRL__+Shift+N", "Yeni gizli sekme", true),
        ("Ctrl+Tab", "Sonraki sekme (Shift ile önceki)", true),
        ("__CTRL__+1", "Birinci sekme; 2'den 8'e kadar aynı biçimde, 9 son sekme", true),
        ("Alt+Sol ok", "Geri", false),
        ("Alt+Sağ ok", "İleri", false),
        ("__CTRL__+R", "Sayfayı yenile", true),
        ("__CTRL__+F", "Sayfada bul", true),
        ("F9", "Okuma modu", true),
        ("__CTRL__+Shift+S", "Ekran görüntüsü al", true),
        ("__CTRL__+D", "Yer imi ekle ya da sil", true),
        ("Ctrl+B", "Yer imleri (KızılFire sayfalarında)", false),
        ("__CTRL__+Shift+B", "Yer imleri çubuğunu göster ya da gizle", true),
        ("Ctrl+H", "Geçmiş", false),
        ("__CTRL__+J", "İndirilenler", true),
        ("F11", "Tam ekran", false),
    ].iter().filter(|k| k.2 || !mac).map(|(k, t, _)| format!("<tr><td class=\"s\">{}</td><td>{t}</td></tr>", k.split('+').map(|k| format!("<kbd>{k}</kbd>")).collect::<Vec<_>>().join(" + "))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_are_whole() {
        let ui = include_str!("cubuk.rs");
        let settings = include_str!("own.rs");
        for t in TOPICS {
            let g = topic(t);
            assert!(!g.contains("__") && !svg_icon(t.icon).is_empty(), "{}", t.id);
            // Kılavuzun gösterdiği menü satırı gerçekten var
            if t.place == Some(TOOLS) { assert!(include_str!("ozellik.rs").contains(match t.id { "okuma" => "Okuma modu", "koyu" => "Bu siteyi koyu göster", "ekran" => "Ekran görüntüsü al", "baglanti" => "Temiz bağlantıyı kopyala", _ => "Bu siteyi unut" })) }
            if let Some(Place::Row(r)) = t.place { assert!(ui.contains(&format!("(\"{r}\".into()")) || ui.contains(&format!("own(\"{r}\"")), "{r}") }
            // Kılavuzdan kılavuza bağlantılar
            for k in g.split("kizil:kilavuz?k=").skip(1).filter_map(|x| x.split('"').next()) { assert!(find(k).is_some(), "{k}") }
        }
        let all: String = TOPICS.iter().map(topic).collect();
        for n in ["Kendiliğinden güncelle", "Şimdi denetle", "Açık sekmeleri hatırla", "Geçmişi tut", "Oturumları hatırla", "Yalnızca HTTPS", "Şifreli DNS", "Motoru seçilmiş siteler", "Bütün çerezleri ve oturumları sil", "Güvenlik ve gizlilik", "Klasörde göster", "Elle ekle", "Dosyayı sil", "Bellek sınırı", "Aydınlık siteleri de koyulaştır"] {
            assert!(all.contains(n) && settings.contains(n), "{n}");
        }
        for n in ["İnce ayar", "Uygula", "Bu temanın ilk hâline dön", "Klasik", "Cam çizimi", "Hafif"] { assert!(all.contains(n) && include_str!("tema.rs").contains(n), "{n}") }
    }
    #[test]
    fn finds_topics() {
        for (q, id) in [("2 sayfa modu", "yanyana"), ("ekranı ikiye bölme", "yanyana"), ("yan yana", "yanyana"), ("SIFRE", "sifre"), ("parolamı nasıl kaydederim", "sifre"), ("yanlışlıkla kapattım", "gerigetir"), ("favorilere ekle", "yerimi"), ("site açılmıyor", "motor"), ("reklamları engelle", "reklam"), ("yazı çok küçük", "buyut"), ("chrome'dan geçiş", "aktar"), ("indirdiğim dosya nerede", "indir"), ("sekme pinleme", "sekmesabit"), ("siteyi sabitle", "sitesabit"), ("yeni sürüm", "guncelle"), ("gizli sekme", "gizli"), ("fizik deneyi", "ders"), ("phet simülasyonu", "ders"), ("tam ekran", "kisayol"), ("video kasıyor", "akici"), ("60 fps", "akici"), ("ydkos", "akici"), ("video kalitesi", "akici"), ("sekme grubu", "sekmegrup"), ("dikey sekmeler", "sekmesol"), ("ram çok kullanıyor", "performans"), ("okuma modu", "okuma"), ("karanlık mod", "koyu"), ("ekran görüntüsü", "ekran"), ("siteyi unut", "unut"), ("temayı mavi yap", "renk")] {
            assert_eq!(search(q).first().map(|t| t.id), Some(id), "{q}");
        }
        assert!(search("qwxz").is_empty() && search("").is_empty());
        assert!(page("", "<script>").contains("&lt;script"));
    }
}
