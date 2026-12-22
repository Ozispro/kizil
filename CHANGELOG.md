# Değişiklikler

Bütün sürümler [Releases](../../releases) sayfasında. Adlandırma: **Kizil V.büyük.orta.küçük**

## Kizil V.0.3.0

İlk kez kendi motorumuzla. Chromium, WebView2 ve WebKit kullanılmaz.

- HTML ve CSS okuyucusu, yerleşim (blok, flex, grid, tablo, float), çizim ve ağ katmanı Rust ile sıfırdan yazıldı.
- Tek dosya, 10 MB. Linux testinde başlangıç sayfası 34 MB, uzun bir belge sayfası 45 MB bellek kullandı.
- Güvenlik: motor kodunda `unsafe` yasak, JavaScript yok, geçersiz sertifika kabul edilmez, üçüncü taraf çerez yok, sayfalar yerel dosyalara ve ev ağına kendiliğinden ulaşamaz, indirme önce sorulur.
- Sekmeler, yer imleri, geçmiş, sayfada bulma, yakınlaştırma, form, metin seçme ve kopyalama, yumuşak kaydırma.
- Şifreli DNS ve 103 bin sunuculu reklam engelleyici.
- "Tam sürümde aç": JavaScript isteyen siteyi Kizil V.0.2.x ya da varsayılan tarayıcıda açar.
- Eksikler: JavaScript, video, web yazı tipleri, dosya yükleme, uzantılar.
- Lisans: GPL-3.0. Kullanılan parçaların lisansları Hakkında > Lisans metinleri sayfasında.

## Kizil V.0.2.3

- Yeni logo.
- Sürüm adı pencere başlığında, Ayarlar'da ve dosya özelliklerinde "Kizil V.x.x.x" olarak yazar.
- iPhone ve iPad (iOS 12.2 ve üstü) ile macOS sürümleri.
- Lisans: GPL-3.0. Kullanılan parçaların lisansları Ayarlar > Lisans bölümünde.

## Kizil V.0.2.2

- "0x8007139F: Grup veya kaynak istenen işlemi gerçekleştirmek için doğru durumda değil" hatasıyla açılmama sorunu giderildi. Önceki açılıştan kalan süreçler temizleniyor.

## Kizil V.0.2.1

- Yeni sekmede eski sayfanın adresi görünmüyor.
- Eksik site logoları eski tarayıcının simge arşivinden ve sayfanın kendisinden alınıyor.
- Bellek: "Tasarruf" modunda en çok 2 arka plan sekmesi canlı kalır.

## Kizil V.0.2.0

- Sekme çubuğundaki görüntü hatası giderildi, bütün geçişler yumuşatıldı.
- Başka tarayıcıdan şifre aktarımı (CSV ile), şifreler Windows hesabına bağlı şifrelenir.
- Yeni reklam engelleyici: uBlock Origin, EasyList ve AdGuard listeleri tarayıcının kendi kural motorunda çalışır.
- DNS geliştirildi: en hızlı sunucuyu seçme, DNS-over-TLS yedeği, yerel ağa yönlendirme koruması.
- Bu sürümün program dosyası yayınlanmadı: kaynak kodu saklanmadı, içindeki GPL-3.0 lisanslı reklam listeleri ise kaynağın da verilmesini istiyor. Aynı özellikler V.0.2.1'de var.

## Kizil V.0.1.1

- Yerleşik şifreli DNS, yan yana iki sayfa, okuma modu, notlar.
- Program dosyasının özelliklerinde sürüm 0.1.0 yazar; ayrı numara sonradan verildi.
- Kaynak kodu saklanmadı; GPL-3.0 kapsamında değildir. Program dosyası ücretsiz kullanılabilir.

## Kizil V.0.1.0

- İlk sürüm: Rust ve WebView2 (Chromium) ile sekmeli, kenar çubuklu arayüz.
- Kullandığın tarayıcıdan yer imi, geçmiş, sekme ve ayar aktarımı.
- Çalışma alanları, kenar çubuğu, hızlı erişim, bellek ve işlemci sınırlayıcı.
- Kaynak kodu saklanmadı; GPL-3.0 kapsamında değildir. Program dosyası ücretsiz kullanılabilir.
