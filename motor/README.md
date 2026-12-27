# Kızıl 0.4: iki motor, tek pencere

Siteleri önce kendi motorumuz **KızılFire** açar: HTML ve CSS okuyucusu, belge, yerleşim, çizim, ağ katmanı ve pencere Rust ile sıfırdan yazıldı. Onun açamadığı siteler aynı sekmede işletim sisteminin motoruyla açılır (Windows'ta Chromium tabanlı WebView2, macOS ve Linux'ta WebKit). Tek dosyadır, kurulum istemez.

Kendi yazmadığımız parçalar: JavaScript dili (`boa_engine`; YouTube ve PhET'te `v8`), video ve ses çözme (`openh264`, `symphonia`), Web Audio (`web-audio-api`) ve ses aygıtı (`cpal`), yazı tipi okuma (`fontdb`, `ab_glyph`), resim açma (`image`, `resvg`), şifreleme (`rustls`), pencere açma (`winit`, `softbuffer`) ve sistem motorunun penceresi (`wry`).

## Hangi site hangi motorla açılır?

- **KızılFire +Fire:** PhET simülasyonları (phet.colorado.edu/sims/html/...). Betiklerini V8 çalıştırır. 3B olanların çizimini (WebGL) `gl` klasöründeki kitaplık ekran kartına, o çalışmazsa işlemciye yaptırır; macOS'ta 3B olanlar sistem motorundadır. Sitenin tanıtım sayfaları da sistem motorundadır; açılamayan simülasyon kendiliğinden ona geçer ve yalnızca o simülasyon hatırlanır.
- **KızılFire:** haber, blog, vikipedi, belge sayfaları, forumlar, arama, paket ve kod siteleri, modern JavaScript kullanan siteler. Listede olmayan her site önce burada denenir.
- **Chromium / WebKit:** YouTube, WhatsApp Web, Instagram, Google, alışveriş, banka, e-Devlet gibi uygulama siteleri (`web.rs` içindeki liste) ve son çare olarak KızılFire'da açılamayan sayfa: WebGL, robot denetimi, boş kalan sayfa. Giriş sayfasında öteki motor yalnızca önerilir.

Seçim kendiliğindendir. Araç çubuğundaki düğme o an hangi motorun çalıştığını gösterir; basınca site öteki motorla açılır ve bu seçim hatırlanır. Ayarlar'dan her zaman tek motor da seçilebilir. YouTube bu düğmeyle KızılFire'da denenebilir: gerçek sitede ana sayfa, arama ve video sayfası açılıyor, oynatıcısı deneme videosuyla çalıştı. Gerçek sitede video oynatma denenemedi (YouTube deneme makinelerinden oturum açmalarını istiyor).

## KızılFire'da neler çalışır, neler çalışmaz

| Çalışır | Çalışmaz |
|---|---|
| Flex, grid, tablo, float, renk geçişi, gölge, SVG, web yazı tipleri, yapışkan başlık, sayfa içi kaydırma | Animasyonlu CSS, `:hover` |
| JavaScript: jQuery, React, Vue, Alpine ve Bootstrap denendi; modüller, gölge ağacı, Canvas 2D | WebGL, WebSocket, worker, sayfanın içinde iframe |
| Formlar, girişler, `fetch`, `localStorage`, `history` | Dosya yükleme |
| Yalnızca +Fire sayfalarında (YouTube, PhET): MP4 içinde H.264 ve AAC, Media Source, Web Audio, tam ekran, canlı SVG, fare ve parmak olayları | Öteki sitelerde video ve ses; VP9, AV1, Opus |
| Sekmeler, yan yana iki sayfa, gizli sekme, yer imleri, geçmiş, sayfada bulma, indirme | Uzantılar |

Sayfa KızılFire'da kullanılamıyorsa site sistem motoruna geçer; video gibi tek bir parça eksikse sayfa kalır, o parça istenince öteki motor önerilir ya da açılır.

## Güvenlik

- Yazdığımız kodda `unsafe` yasaktır (`#![forbid(unsafe_code)]`). İstisnalar: V8'e bağlanan `ates/` ve işlemcinin geniş komutlarını kullanan `ara/` (akıcı videonun ara kareleri).
- V8 yalnızca YouTube ve PhET adreslerinde, şifreli bağlantıda çalışır: makine kodu ürettiği için hızlıdır, ama KızılFire'ın sayfaları ayrı süreçte olmadığından her siteye açılmaz. Öteki bütün siteler Boa ile yorumlanır.
- Betikler süre, komut, bellek ve belge boyutu sınırıyla çalışır. Takılan betik yalnızca kendi sayfasında kapanır.
- Betik başka kaynağın yanıtını ancak o site izin verirse okur (CORS), HttpOnly çerezleri göremez, istek başlıklarına satır sonu sokamaz, kullanıcı dokunmadan yeni sekme açamaz. Sitenin betik kuralı (CSP) ve dosya bütünlüğü (`integrity`) uygulanır.
- Her sekme ayrı iş parçacığıdır. Bir sayfa motoru çökertirse yalnızca o sekme hata gösterir.
- KızılFire'da geçersiz sertifika hiçbir koşulda kabul edilmez. Önce HTTPS denenir; güvenli sayfa içinden şifresiz istek ya da form gönderilmez.
- Üçüncü taraf çerezi gönderilmez. KızılFire'ın çerezleri diske yazılmaz.
- İnternetteki bir sayfa bilgisayarındaki dosyalara, modeme ya da ev ağındaki cihazlara istek gönderemez.
- Site adları şifreli DNS ile sorulur; Windows ve Linux'ta sistem motoru da aynı DNS'i kullanır. 103 bin reklam ve izleme sunucusu engellenir. Windows'ta sistem motoruna ayrıca 21 bin reklam kuralı yüklenir.
- Linux'ta WebKit'in site süreçleri `bubblewrap` ile yalıtılır (sistem kullanıcı ad alanlarına izin veriyorsa).
- Program açıkken gelen bağlantılar yalnızca bu bilgisayardan ve `acik.txt` dosyasındaki, her açılışta değişen anahtarla kabul edilir.
- Sistem motorundaki sayfa programa yalnızca sınırlı birkaç ileti gönderebilir (adres, simge, kısayol, tam ekran, ses).
- Kayıtlı şifreler diskte şifreli durur; anahtarı işletim sisteminin şifre kasasındadır (Windows Kimlik Bilgileri Yöneticisi, macOS Anahtar Zinciri, Linux'ta Secret Service). Şifre yalnızca sen anahtar simgesine basınca ve yalnızca kaydedildiği adreste doldurulur.
- Gizli sekmeler ayrı çerez kabı ve ayrı ağ katmanı kullanır; geçmişe ve oturum kaydına yazılmaz. Son gizli sekme kapanınca çerezleri silinir. İndirilen dosyalar ve yer imleri kalır. macOS'ta gizli sekmelerin sistem motoru şifreli DNS'i ve reklam listesini kullanmaz.

**Bilmen gereken:** KızılFire yenidir, bağımsız bir güvenlik denetiminden geçmedi ve ayrı süreçte, korumalı alanda (sandbox) çalışmaz. Çok kötü niyetli bir sayfa programı kapatabilir; sekmeler sonraki açılışta geri gelir. Banka ve alışveriş siteleri bu yüzden sistem motoruyla açılır.

## Güncelleme

Program her açılışta, açıkken simgesine yeniden basılınca ve 6 saatte bir GitHub'daki son sürüme bakar (`api.github.com`; kimlik ya da çerez gönderilmez). GitHub'ın istek sınırı dolmuşsa yayındaki `guncelleme.json` dosyasına bakılır. Bakarken sol üstte "Güncellemeler taranıyor" yazar (yeni sürümün ilk açılışında animasyon bitince); ağ daha bağlanmamışsa 15 saniye sonra yeniden denenir (sonra 45 saniye, 2 ve 10 dakika, ardından saatte bir). İnişi ve kurulumu aynı yerdeki çubuk gösterir. Yeni sürüm sormadan iner; boyutu ve SHA-256 kodu GitHub'ın bildirdiğiyle aynı değilse silinir. Hazır olunca üstte yeniden başlatma sorulur, "Sonra" denirse sonraki açılışta gelir. Ayarlar'dan kapatılabilir; kapalıyken "Şimdi denetle" önce sorar.

- **Windows:** yeni exe programın yerine konur. Dosyanın adı değişmez, kısayollar bozulmaz. Yazma izni olmayan klasörde yalnızca haber verilir.
- **Linux (Pardus):** yönetici parolası gerekmez. `.deb` bir kez kurulur; yeni sürümler `-Linux.tar.gz` dosyasından kullanıcının `~/.local/share/Kizil-Motor/surum` klasörüne açılır ve sistemdeki `kizil` işi ona devreder. Her hesap kendi kopyasını indirir. Yeni sürüm önce denenir; çalışmazsa ya da iki kez açılırken kapanırsa eldeki sürümle devam edilir. Yeni bir sistem kütüphanesi gerekirse `.deb` yeniden kurulmalıdır. Yönetici `/etc/kizil/guncelleme-yok` dosyasını koyarsa güncelleme kapanır.
- **macOS:** yalnızca haber verilir, menüden indirme sayfası açılır.

Yeni sürümün ilk açılışında kısa bir animasyon oynar; tıklayınca ya da tuşa basınca geçilir. Altında programın ve KızılFire'ın sürümü yazar; motorun sürümü `main.rs` içindeki `ENGINE` sabitidir ve elle yükseltilir.

Eski sürüme dönülmez. Yeni sürümde `Kizil-V.X.Y.Z-Windows.exe` ve `Kizil-V.X.Y.Z-Linux.tar.gz` adları ve `vX.Y.Z` etiketi korunmalı; güncelleme bunlara bakar. Dosyalar ayrıca imzalanmaz: güven, GitHub hesabına ve HTTPS bağlantısına dayanır.

## Derleme

    cargo build --release
    cargo test --release

İlk derleme V8'in hazır kitaplığını indirir. Windows'ta MSVC araçları önerilir; exe tek başına çalışır. Pardus ve Debian'da önce `sudo apt install build-essential libgtk-3-dev libwebkit2gtk-4.1-dev`; `linux/paketle.sh` .deb paketini hazırlar. Wayland oturumunda XWayland üzerinden çalışır.

Testlerin arasında bozuk ve kötü niyetli sayfalar, sonsuz döngülü ve bellek dolduran betikler, sahte sertifika, çerez ve kaynaklar arası istek kuralları da var.

## Veriler

Windows'ta `%LOCALAPPDATA%\Kizil-Motor`, Linux'ta `~/.local/share/Kizil-Motor`. Ayarlar, yer imleri ve geçmiş `kizil.json` dosyasında; kayıtlı girişler şifreli olarak `sifreler.bin` dosyasında; sistem motorunun oturumları `web` klasöründe. Gizli sekmelerin geçici klasörü `web-gizli` kapanışta silinir. Hatalar `hata.txt` dosyasına yazılır, hiçbir yere gönderilmez. Bozuk açılan bir siteyi bildirirken program uçbirimden `KIZIL_GUNLUK=1 kizil` ile açılırsa sayfanın betik hataları da görünür.

## Kod düzeni

| Dosya | İçerik |
|---|---|
| `html.rs`, `dom.rs` | HTML okuyucu ve belge ağacı |
| `css.rs`, `style.rs` | CSS okuyucu, seçiciler, stil hesabı |
| `layout.rs` | Blok, satır, flex, grid, tablo, float, konumlandırma |
| `paint.rs`, `text.rs` | Piksel çizimi ve yazı |
| `js.rs`, `assets/dom.js` | Betiklerin gördüğü belge, olay, zamanlayıcı ve ağ nesneleri |
| `boa.rs`, `ates/` | Betikleri çalıştıran iki makine: Boa ve +Fire'ın V8'i |
| `assets/fire.js`, `assets/medya.js` | +Fire sayfalarının ek nesneleri: canlı çizim, fare ve parmak, akan ağ, video, ses |
| `film.rs`, `mp4.rs`, `sound.rs` | Video ve ses: MP4 okuyucu, çözme, saat, Web Audio |
| `canvas.rs`, `svg.rs` | Canvas 2D ve canlı SVG |
| `net.rs` | HTTP, TLS, DNS, çerez, engelleyici |
| `page.rs` | Sekme işçisi: yükleme, form, tıklama, betik sırası |
| `web.rs`, `assets/web.js` | Sistem motoru |
| `update.rs`, `haber.rs`, `intro.rs` | Güncelleme, sol üstteki iletisi ve yeni sürümün açılış animasyonu |
| `guide.rs` | Kullanım kılavuzu: konular, arama, "Yerini göster" |
| `ui.rs`, `own.rs`, `store.rs` | Pencere, kendi sayfalarımız, kayıtlar |
| `vault.rs`, `assets/fill.js` | Kayıtlı şifreler ve giriş kutularını doldurma |
| `import.rs` | Başka tarayıcıdan yer imi, geçmiş ve sekme aktarma |
| `linux/` | Pardus/Debian paketi |
| `yama/` | Küçük değişiklikle kullanılan `boa_string` |
| `lisanslar.py` | Parçalar değişince lisans dosyasını yeniler |

## Lisans

Kızıl **GPL-3.0** ile lisanslıdır (`LICENSE`). Copyright (C) 2026 Ozispro.

Kullanılan parçalar, reklam listeleri ve lisans metinleri `UCUNCU-TARAF-LISANSLARI.txt` dosyasında. Aynı metinler programın içinde de var.
