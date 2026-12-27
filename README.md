<p align="center"><img src="masaustu/assets/logo.svg" width="120" alt="Kızıl logosu"></p>

# Kızıl

Rust ile yazılmış, Yavaş, Eski Bilgisayarlar için ideal, yeni bilgisayarlar için ram performansı sağlayan tarayıcı. [v0.3.0 ve üstü sürümler için geçerli (v0.3.0 altı chromium tabanlı)]

**[İndir: bütün sürümler](../../releases)** · [Değişiklikler](CHANGELOG.md)

| Sürüm | Kimin için | Motor |
|---|---|---|
| **Kizil V.0.4.x** ([kaynak: `motor/`](motor)) | Günlük kullanım | Önce kendi motorumuz **KızılFire v2.4.0 Fire+Logs** (Rust; YouTube ve PhET simülasyonları da bununla açılır); açamadığı sitelerde ve banka gibi uygulama sitelerinde Windows'ta Chromium (WebView2), macOS ve Linux'ta WebKit |
| **Kizil V.0.2.x** ([kaynak: `masaustu/`](masaustu)) | Kenar çubuğu, uzantılar ve veri aktarımı isteyenler | Windows'ta Chromium (WebView2), macOS'ta WebKit |
| **iOS** ([kaynak: `ios/`](ios)) | iPhone ve iPad, iOS 12.2 ve üstü | WebKit |

V.0.4 siteye göre motoru kendisi seçer, ikisi de aynı sekmede açılır. Eski sürümlerle yan yana kullanılabilir.

## Hangi dosyayı indireyim?

- **Windows:** `Kizil-V.0.4.7-Windows.exe` tek başına çalışır; tarayıcın .exe indirmeye izin vermezse aynı adlı `.zip` dosyasını al. `Kizil-V.0.2.x-Windows.zip` içindeki iki dosya aynı klasörde durmalı.
- **Pardus, Debian, Ubuntu:** `Kizil-V.0.4.7-Pardus.deb` dosyasına çift tıklayıp kur ya da `sudo apt install ./Kizil-V.0.4.7-Pardus.deb` yaz. Pardus 23+, Debian 12+ ve Ubuntu 24.04+, 64 bit. Akıllı tahtadaki Pardus ETAP 23'te kurulum için `etapadmin` hesabı gerekir. Diğer Linux'lar için `-Linux.tar.gz` (webkit2gtk-4.1 gerekir).
- **macOS:** 0.5'e kadar yeni Mac sürümü çıkmıyor; son Mac dosyası [V.0.4.4](../../releases/tag/v0.4.4) sürümünde, `-Mac.zip`. Uygulama Apple'a onaylatılmadı; ilk açılışta Sistem Ayarları > Gizlilik ve Güvenlik'ten izin ver.
- **iPhone / iPad:** Son dosya [V.0.4.4](../../releases/tag/v0.4.4) sürümünde. `-iOS.ipa` imzasızdır. Windows'ta [Sideloadly](https://sideloadly.io) ile kendi Apple hesabınla kurulur. Ücretsiz hesapta 7 günde bir yenilemek gerekir.

Programlar imzasız olduğu için Windows SmartScreen uyarı gösterebilir.

## Derleme

Her klasörün kendi README dosyasına bak. Yeni sürüm, Actions sayfasındaki "Kizil derle ve yayınla" işi elle başlatılınca derlenir ve Releases sayfasına konur.

## Yapımcılar

- **[Ozispro](https://github.com/Ozispro)**: fikir, deneme, hata ayıklama, arayüz tasarlama, tarayıcı animasyonlarını yapma.
- **Claude**: Motorun Mimarisi, kodun yazımı.

Katkıda bulunan: **[z00mggwp](https://github.com/z00mggwp)** (KızılFire'ın CSS ve HTML desteği, [#1](https://github.com/Ozispro/kizil/pull/1)).

## Lisans

Copyright (C) 2026 Ozispro. Kızıl, [GNU Genel Kamu Lisansı sürüm 3](LICENSE) (GPL-3.0) ile lisanslanmış özgür yazılımdır. Kullanabilir, değiştirebilir ve dağıtabilirsin; değiştirdiğin sürümü dağıtırsan kaynak kodunu da aynı lisansla vermen gerekir. Hiçbir garanti verilmez.

Videolara kare üreten **YDKOS** (Yapay Destek ile Kare Oluşturma Sistemi), Copyright (C) 2026 Ozispro. Kodu GPL-3.0'dır; 0.5.0 ile gelen eğitilmiş modeli (`YDKOS.model`) kapalıdır, izinsiz kullanılamaz ve dağıtılamaz. Ayrıntı: [`motor/ara/TELIF.md`](motor/ara/TELIF.md).

Kullanılan kütüphaneler, reklam listeleri ve lisansları: [`masaustu/`](masaustu/UCUNCU-TARAF-LISANSLARI.txt), [`motor/`](motor/UCUNCU-TARAF-LISANSLARI.txt) ve [`ios/`](ios/UCUNCU-TARAF-LISANSLARI.txt) klasörlerinde.

Kızıl bağımsız bir projedir. Google, Microsoft, Apple ya da adı geçen başka bir şirketle bağlantısı yoktur; bu adlar sahiplerinin markalarıdır. "Kızıl" adı ve logosu, değiştirilmiş sürümleri resmi sürüm gibi göstermek için kullanılamaz.
