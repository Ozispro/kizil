<p align="center"><img src="logo.svg" width="120" alt="Kızıl logosu"></p>

# Kızıl

Rust ile yazılmış, Yavaş, Eski Bilgisayarlar için ideal, yeni bilgisayarlar için ram performansı sağlayan tarayıcı. [v0.3.0 ve üstü sürümler için geçerli (v0.3.0 altı chromium tabanlı)]

**[İndir: bütün sürümler](../../releases)** · [Değişiklikler](CHANGELOG.md)

| Sürüm | Kimin için | Motor |
|---|---|---|
| **Kizil V.0.4.x** | Günlük kullanım | Önce kendi motorumuz **KızılFire v2.3.3 +Fire** (Rust; PhET simülasyonları da bununla açılır); açamadığı sitelerde ve YouTube, banka gibi uygulama sitelerinde Windows'ta Chromium (WebView2), macOS ve Linux'ta WebKit |
| **Kizil V.0.2.x** | Kenar çubuğu, uzantılar ve veri aktarımı isteyenler | Windows'ta Chromium (WebView2), macOS'ta WebKit |
| **iOS** | iPhone ve iPad, iOS 12.2 ve üstü | WebKit |

V.0.4 siteye göre motoru kendisi seçer, ikisi de aynı sekmede açılır. Eski sürümlerle yan yana kullanılabilir.

## Hangi dosyayı indireyim?

- **Windows:** `Kizil-V.0.4.4-Windows.exe` tek başına çalışır; tarayıcın .exe indirmeye izin vermezse aynı adlı `.zip` dosyasını al. `Kizil-V.0.2.x-Windows.zip` içindeki iki dosya aynı klasörde durmalı.
- **Pardus, Debian, Ubuntu:** `Kizil-V.0.4.4-Pardus.deb` dosyasına çift tıklayıp kur ya da `sudo apt install ./Kizil-V.0.4.4-Pardus.deb` yaz. Pardus 23+, Debian 12+ ve Ubuntu 24.04+, 64 bit. Akıllı tahtadaki Pardus ETAP 23'te kurulum için `etapadmin` hesabı gerekir. Diğer Linux'lar için `-Linux.tar.gz` (webkit2gtk-4.1 gerekir).
- **macOS:** `-Mac.zip`. Uygulama Apple'a onaylatılmadı; ilk açılışta Sistem Ayarları > Gizlilik ve Güvenlik'ten izin ver.
- **iPhone / iPad:** `-iOS.ipa` imzasızdır. Windows'ta [Sideloadly](https://sideloadly.io) ile kendi Apple hesabınla kurulur. Ücretsiz hesapta 7 günde bir yenilemek gerekir.

Programlar imzasız olduğu için Windows SmartScreen uyarı gösterebilir.

## Yapımcılar

- **[Ozispro](https://github.com/Ozispro)**: fikir, deneme, hata ayıklama, arayüz tasarlama, tarayıcı animasyonlarını yapma.
- **Claude**: Motorun Mimarisi, kodun yazımı.

Katkıda bulunan: **[z00mggwp](https://github.com/z00mggwp)** (KızılFire'ın CSS ve HTML desteği, [#1](https://github.com/Ozispro/kizil/pull/1)).

## Lisans

Copyright (C) 2026 Ozispro. Kızıl'ı ücretsiz indirip kullanabilirsin. 0.4.4'ten sonraki sürümlerin kaynak kodu yayınlanmaz.

0.4.4 ve önceki sürümler [GPL-3.0](LICENSE-GPL-3.0.txt) ile yayınlandı; kaynakları o sürümlerin [Releases](../../releases) sayfasındadır.

Kullanılan parçalar ve lisansları: [UCUNCU-TARAF-LISANSLARI.txt](UCUNCU-TARAF-LISANSLARI.txt). Reklam listeleri kendi açık lisanslarıyla [`listeler/`](listeler) klasöründedir.

Kızıl bağımsız bir projedir. Google, Microsoft, Apple ya da adı geçen başka bir şirketle bağlantısı yoktur; bu adlar sahiplerinin markalarıdır. "Kızıl" adı ve logosu, değiştirilmiş sürümleri resmi sürüm gibi göstermek için kullanılamaz.
