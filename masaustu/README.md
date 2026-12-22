# Kızıl

Rust ile yazılmış, hafif, Chromium tabanlı bir tarayıcı. Motor olarak Windows'un içindeki WebView2'yi (Edge'in Chromium'u) kullanır; bu yüzden program birkaç MB'dir.

## Çalıştırma

`Kizil.exe` ve `WebView2Loader.dll` aynı klasörde durmalı. `Kizil.exe`'ye çift tıkla. İlk açılışta eski tarayıcından aktarma sayfası gelir.

İmzasız olduğu için Windows SmartScreen uyarı gösterebilir. İstersen aşağıdaki gibi kendin derle.

## Kaynaktan derleme

Rust 1.92 veya üstü ve Visual Studio C++ derleme araçları gerekir.

    rustup update
    cargo build --release

Çıktı: `target\release\kizil.exe` (bu derlemede ayrıca DLL gerekmez).

## Kısayollar

| Kısayol | İşlev |
|---|---|
| Ctrl T / Ctrl W / Ctrl Shift T | Yeni sekme / kapat / son kapatılanı aç |
| Ctrl Shift N | Gizli sekme |
| Ctrl Tab, Ctrl 1-9 | Sekmeler arası geçiş |
| Ctrl Boşluk | Açık sekmelerde ara |
| Ctrl L | Adres çubuğu |
| Ctrl D / Ctrl Shift B | Yer imi ekle / yer imleri |
| Ctrl H / Ctrl J | Geçmiş / indirilenler |
| Ctrl + / - / 0 | Yakınlaştırma (site başına hatırlanır) |
| Ctrl Shift S | Ekran görüntüsü (Resimler\Kizil) |
| F9 | Okuma modu |
| F11 / F12 | Tam ekran / geliştirici araçları |

Fare hareketleri: sağ tuşu basılı tutup sola çek (geri), sağa (ileri), aşağı (yeni sekme), yukarı (yenile).

Adres çubuğu kısayolları: `yt kedi` YouTube'da, `wiki Ankara` Vikipedi'de, `gh rust` GitHub'da, `harita Kadıköy` haritada arar.

Yan yana iki sayfa: bir sekmeye sağ tıkla, "Açık sekmeyle yan yana göster".

## Bellek

Kontrol panelinde üç mod var. **Tasarruf** (varsayılan) en çok 2 arka plan sekmesini canlı tutar. Kapanan sekme listede kalır, tıklayınca aynı yerden açılır. Ses çalan, dosya indiren ve içine metin yazdığın sekmeler kapanmaz.

## Reklam engelleyici

uBlock Origin, EasyList, EasyPrivacy, AdGuard Türkçe ve URLhaus listelerini Chromium'un kendi kural motoruna (declarativeNetRequest) çevirir. Listeler 4 günde bir kendini yeniler. Bir site bozulursa adres çubuğundaki kalkana tıkla, o sitede kapanır.

## Yerleşik DNS

Bağlantılar tarayıcının içindeki, yalnızca 127.0.0.1'i dinleyen bir aktarıcıdan geçer. Site adları DNS-over-HTTPS ile, olmazsa DNS-over-TLS ile sorulur; ikisi de olmazsa sistem DNS'i kullanılır. "Otomatik" Cloudflare, Google ve Quad9'dan en hızlısını seçer. Bu bir VPN değildir: IP adresin değişmez. Aktarıcı açıkken HTTP/3 yerine HTTP/2 kullanılır.

## Şifreler

Eski tarayıcının dışa aktardığı CSV dosyası Ayarlar > Şifreler'den alınır, Windows hesabına bağlı şifrelemeyle (DPAPI) saklanır. Giriş sayfasında adres çubuğundaki anahtara basınca doldurulur. Aktardıktan sonra CSV dosyasını sil.

## Veriler nerede?

`%LOCALAPPDATA%\Kizil`. Bu klasörü silersen tarayıcı sıfırlanır.

## Kod düzeni

| Dosya | İçerik |
|---|---|
| `src/main.rs` | Pencere, sekmeler, komutlar, oturum, uyutma |
| `src/win.rs` | WebView2: bellek ölçümü, sınırlayıcılar, reklam engelleme, uzantılar |
| `src/import.rs` | Başka tarayıcıdan aktarım ve testleri |
| `src/filters.rs` | Reklam listelerini derler |
| `src/vault.rs` | Kayıtlı şifreler |
| `src/net.rs` | Yerleşik DNS ve testleri |
| `src/store.rs` | Ayarlar, yer imleri, geçmiş ve testleri |
| `ui/` | Arayüz (HTML, CSS, JS) |
| `assets/blocklist.txt` | Engellenen reklam sunucuları |

Linux dalı yalnızca arayüz testi içindir.

## Lisans

Kızıl **GPL-3.0** ile lisanslıdır (`LICENSE`). Copyright (C) 2026 Ozispro.

Kullanılan parçalar, reklam listeleri ve lisans metinleri `UCUNCU-TARAF-LISANSLARI.txt` dosyasında. Aynı metinler programın içinde de var.
