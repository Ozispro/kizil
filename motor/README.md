# Kızıl 0.3: kendi motorumuz

Bu sürümde Chromium, WebView2, WebKit ya da Servo yoktur. HTML ve CSS okuyucusu, yerleşim, çizim, ağ katmanı ve pencere Rust ile sıfırdan yazıldı. Tek dosyadır, kurulum istemez.

Kendi yazmadığımız parçalar: yazı tipi okuma (`fontdb`, `ab_glyph`), resim açma (`image`, `resvg`), şifreleme (`rustls`), pencere açma (`winit`, `softbuffer`).

## Neler çalışır, neler çalışmaz

| Çalışır | Çalışmaz |
|---|---|
| Haber, blog, vikipedi, belge sayfaları, forumlar | JavaScript isteyen siteler: YouTube, WhatsApp Web, Instagram, internet bankacılığı |
| Flex, grid, tablo, float, renk geçişi, gölge, SVG | Video, ses, WebGL, canvas |
| Formlar, girişler, arama | Dosya yükleme |
| Sekmeler, yer imleri, geçmiş, sayfada bulma, indirme | Uzantılar, web yazı tipleri, animasyonlu CSS |

Açılmayan site için araç çubuğundaki **Tam sürümde aç** düğmesi var. Aynı klasörde `Kizil V.0.2.x.exe` varsa onu, yoksa varsayılan tarayıcını açar.

## Güvenlik

- Motorun kendi kodunda `unsafe` yasaktır (`#![forbid(unsafe_code)]`).
- JavaScript çalıştırılmaz.
- Her sekme ayrı iş parçacığıdır. Bir sayfa motoru çökertirse yalnızca o sekme hata gösterir.
- Geçersiz sertifika hiçbir koşulda kabul edilmez; "yine de devam et" düğmesi yoktur.
- Önce HTTPS denenir. Güvenli sayfa içinden şifresiz istek ya da form gönderilmez.
- Üçüncü taraf çerezi gönderilmez. Çerezler diske yazılmaz, program kapanınca silinir.
- İnternetteki bir sayfa bilgisayarındaki dosyalara, modeme ya da ev ağındaki cihazlara kendiliğinden istek gönderemez.
- Site adları şifreli DNS ile sorulur. 103 bin reklam ve izleme sunucusu engellenir.
- İndirme sorulmadan başlamaz. Çalıştırılabilir dosyada ayrıca uyarılır ve Windows'a dosyanın internetten geldiği bildirilir.
- Sayfa boyutu, resim boyutu, iç içe öğe sayısı ve yerleşim süresi sınırlıdır.

**Bilmen gereken:** Motor yenidir, bağımsız bir güvenlik denetiminden geçmedi ve sekmeler ayrı süreçte, korumalı alanda (sandbox) çalışmaz. Önemli hesapların için güncel bir Chromium tarayıcısı daha güvenlidir.

## Derleme

    cargo build --release
    cargo test --release

Testlerin arasında bozuk ve kötü niyetli sayfalar, rastgele bozulmuş 150 sayfa, sahte sertifika ve çerez kuralları da var.

## Veriler

`%LOCALAPPDATA%\Kizil-Motor\kizil.json`. Hatalar aynı klasördeki `hata.txt` dosyasına yazılır, hiçbir yere gönderilmez.

## Kod düzeni

| Dosya | İçerik |
|---|---|
| `html.rs`, `dom.rs` | HTML okuyucu ve belge ağacı |
| `css.rs`, `style.rs` | CSS okuyucu, seçiciler, stil hesabı |
| `layout.rs` | Blok, satır, flex, grid, tablo, float, konumlandırma |
| `paint.rs`, `text.rs` | Piksel çizimi ve yazı |
| `net.rs` | HTTP, TLS, DNS, çerez, engelleyici |
| `page.rs` | Sekme işçisi: yükleme, form, tıklama |
| `ui.rs`, `own.rs`, `store.rs` | Pencere, kendi sayfalarımız, kayıtlar |

## Lisans

Kızıl **GPL-3.0** ile lisanslıdır (`LICENSE`). Copyright (C) 2026 Ozispro.

Kullanılan parçalar, reklam listeleri ve lisans metinleri `UCUNCU-TARAF-LISANSLARI.txt` dosyasında. Aynı metinler programın içinde de var.
