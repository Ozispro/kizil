# Değişiklikler

Bütün sürümler [Releases](../../releases) sayfasında. Adlandırma: **Kizil V.büyük.orta.küçük**

## Kizil V.0.5.2

**Kızıl 0.5.1: Temalar.** Tarayıcının içinde 0.5.1 yazar. 0.5.0 Hotfix #1 dosyalarda 0.5.1 numarasını aldığı için bu sürümün dosyalarında 0.5.2 yazar. Motorun sürümü **KızılFire v2.4.2 Kızıl&Colors**; "Colors" sözcüğünün her harfi ayrı renkte.

- **Temalar:** Üç çizgi, sonra Temalar. On hazır tema var: Klasik, Sıvı Cam, Buzlu Cam, Mat, Simsiyah, Aydınlık, Kızıl Tepeler, Derin Deniz, Sisli Orman ve Neon. Güncellemeden sonra görünüm değişmez, Klasik açık gelir.
- **Sıvı Cam:** Çubuklar ve menüler arkadaki görüntüyü bulanıklaştırır, kenarda mercek gibi büker ve ışık alır.
- **Her şey ayarlanır:** Zemin, vurgu ve yazı rengi, saydamlık, bulanıklık, köşe yuvarlaklığı, kenar ışığı ve arka planın koyuluğu.
- **Arka planlar:** Kendi çizdiğimiz sekiz arka plan var. İstersen kendi resmini de koyabilirsin; resim bilgisayarından çıkmaz.
- **Yavaş bilgisayarlar ve akıllı tahtalar:** Cam yavaş çizilirse Kızıl kendiliğinden sade cama geçer. Bunu Temalar sayfasından elle de seçebilirsin.
- **YDKOS işlemciyi daha az yoruyor:** Denememizde işlemci kullanımı 720p videoda yaklaşık yüzde 40, 360p'de yarıdan fazla azaldı. YDKOS kapalıyken de video daha hafif oynuyor. Çok hareketli 1080p videoda YDKOS hâlâ ağır.
- **Google'ın resimli robot sorusu** artık KızılFire'da çözülebiliyor: resme basınca soru kapanmıyor.
- **YouTube "Bir hata oluştu" deyince** video kaldığı saniyeden kendiliğinden yeniden yüklenir.
- **YouTube açılırken takılma:** Büyük betikler artık sayfa istemeden, arka planda derleniyor ve sonraki açılışlar için saklanıyor. Linux denememizde YouTube'un ilk açılışındaki en uzun donma 0,59 saniyeden 0,32 saniyeye indi. Derlenen betik gizli sekmede saklanmaz, geçmiş silinince silinir.
- **Tam ekrandan çıkış:** Pencerenin boyu değişince sayfanın bütün biçim kuralları baştan okunmuyor. YouTube'da bu iş 80 ile 124 milisaniye sürüyordu, artık 1 milisaniyenin altında. Yeni bir boya ilk geçiş yine yaklaşık 100 milisaniye sürer.
- **Sitelerdeki videolar KızılFire'da oynuyor:** Bugüne kadar YouTube dışındaki sitelerde video siyah kalıyordu, Windows'ta sesli video sayfayı durduruyordu. Artık görüntü de ses de geliyor, YDKOS bu videolarda da seçilebiliyor. Görüntü yine dışarıya kapalı süreçte çözülüyor.
- **Yazı kutuları:** Kutudaki yazı fareyle, çift tıkla, Shift ve oklarla seçiliyor. Seçili yazının üstüne yazılıyor, kesiliyor, Ctrl+Z ile geri alınıyor. Sağ tıkta Kes, Kopyala, Yapıştır, Tümünü seç ve Geri al var. Ctrl+A artık bütün sayfayı değil kutuyu seçiyor.
- **Satır içi düğme kodları:** `oninput="hesapla(value)"` gibi yazılmış düğmeler, kaydırıcılar ve formlar çalışıyor.
- **Google ve öteki Chromium siteleri boş kalmıyor:** Windows'ta program açıldıktan sonra Chromium ile açılan ilk site bazen boş ekranda kalıyordu; artık kendiliğinden yeniden isteniyor.
- **Chromium'un ilk açılışı:** Windows'ta Chromium bilgisayarda ilk kez açılırken pencere birkaç saniye bekleyebiliyor. Artık "Chromium hazırlanıyor" yazıyor. Cam temalarda araç çubuğundaki ileti alttaki adresle karışmıyor.
- **WAV sesleri** çalıyor. Sayfanın başına dönüldüğünü bekleyen siteler bunu artık öğreniyor.

## Kizil V.0.5.1

**0.5.0 Hotfix #1.** Yeni özellik yok, yalnızca düzeltmeler. Kızıl kendini güncelleyebilsin diye dosyalarda 0.5.1 yazar. Motorun sürümü **KızılFire v2.4.1 KızılAsh**.

- **Sekme değiştirince çökme:** Kapanan bir sayfanın yazı tipleri bırakılırken program kapanabiliyordu. Artık kapanmıyor. Pencerede bundan sonra çıkabilecek tek bir çizim hatası da bütün sekmeleri kapatmıyor, pencere yeniden çiziliyor.
- **"Bu sayfa motorda bir hataya yol açtı":** Çok büyük ölçüler kullanan sayfalarda sekme duruyordu, artık açık kalıyor. Bir sayfa yine de durursa nedeni hata kaydına yazılıyor.
- **Chrome Web Mağazası** artık önceki siteye geri atmıyor. Betiğin aynı adresle açtığı geçmiş kayıtları da sayılıyor.
- **Google robot denetimi:** Denetim sayfası iki kez istenmiyor. Aynı anda giden ikinci istek kuşkuyu artırıyordu. "Robot değilim" kutucuğu da artık KızılFire'da çalışıyor: basınca dönüp kalmıyor, gerekirse resimli soru açılıyor.
- **Bellek:** Bakılmayan sekmeler artık bir saat yerine yarım saat sonra uyuyor, Kızıl 1 GB'ı aşınca en uzun süredir bakılmayan sekme uyutuluyor. Açık video ve simülasyon uyutulmaz. İkisi de ayarlardan değiştirilebilir. YouTube sekmesinde motorun kullandığı bellek Linux denememizde 70 MB'tan 44 MB'a indi.
- **Daha hızlı açılış:** Kalıcı olarak başka adrese taşınmış sayfalarda (site.com yerine www.site.com gibi) ikinci girişte aradaki istek atlanıyor.
- **YDKOS** 8 ve 15 FPS'lik görüntüde de çalışıyor: 30 ya da 60 FPS'lik dosyada yinelenen kareler ayıklanıyor. Yavaş bilgisayarda tamamen durmak yerine yetişebildiği kadar kare üretiyor.

## Kizil V.0.5.0

Öteki tarayıcıların en sevilen özellikleri Kızıl'da. Motorun sürümü **KızılFire v2.4.0 Fire+Logs**.

**Sekmeler**

- **Sekme grupları** (Chrome, Firefox, Edge): Sekmeleri adı ve rengi olan gruplara topla, gruba basınca daralt. Gruplar kapatıp açınca geri gelir.
- **Dikey sekmeler** (Edge, Brave, Firefox): Sekmeler solda, adları okunur biçimde durur; istersen yalnızca simgeleri kalır.
- **Sekmeyi sürükle:** Sekmenin yerini fareyle değiştir, gruba sürükleyerek kat.
- **Sekmelerde ara** (Chrome): Ctrl+Shift+A. Adres kutusu da açık olan sayfayı önerir.
- Sekmeyi çoğalt, öteki sekmeleri kapat.

**Hız ve bellek**

- **Simülasyonlar büyük tahtada akıcı:** 3840x2160 ekranda ve zayıf işlemcide PhET simülasyonları denemelerimizde 20 ile 42 kare arasından 60 kareye çıktı. Bilgisayar yetişemezse çizim çözünürlüğü kendiliğinden düşer. Gerçek bir akıllı tahtada henüz denenmedi.
- **Sayfalar daha hızlı değişir:** Uzun bir listede tek öğe değişince bütün liste yeniden kurulmaz.
- **Uyuyan sekmeler** (Edge): Bir saat bakmadığın sekme uyur ve bellek kullanmaz, tıklayınca yeniden açılır.
- **Bellek sınırı ve Performans sayfası** (Opera GX): Hangi sekmenin ne kadar bellek kullandığını gör, sınır koy, tek düğmeyle arkadakileri uyut.

**Sayfa araçları**

- **Okuma modu** (Firefox, Edge): F9. Yalnızca yazı ve resimler kalır.
- **Koyu siteler** (Opera GX): Koyu görünümü olmayan siteyi de koyu göster; tek tek ya da hepsi.
- **Ekran görüntüsü** (Firefox, Edge): Ctrl+Shift+S. Windows'ta Chromium ile açılan sayfalarda çalışmaz.
- **Temiz bağlantı** (Brave): Kopyalanan adresten izleme ekleri çıkar.
- **Bu siteyi unut** (Firefox, Brave) ve **Tertemiz başla** (Tor Browser): Bir siteden ya da bütün gezintiden bu bilgisayarda kalanları sil.

**Görünüm**

- **Yeni logo:** Daha modern bir K. Bacağı halkaya dönüşüp incelen bir kuyruk oluyor. Uygulama simgesi, sekme simgesi ve açılış animasyonu da yeni logoyla.
- **Vurgu rengi** (Opera GX): Yedi renkten birini seç.
- **Güncelleme sol üstte görünür:** Her açılışta "Güncellemeler taranıyor" yazar; yeni sürüm inerken ve kurulurken ilerleme çubuğu çıkar.
- **Üst çubuk:** Yer imlerin araç çubuğunun altında durur (Ctrl+Shift+B ile gizlenir). Sekmelerin sağında bellek göstergesi, gizli sekme ve sekmelerde arama düğmeleri, adres kutusunda sayfa araçları düğmesi var.
- **Kalp:** Adres kutusundaki kalbe basınca sayfa favori olur, yer imleri çubuğunda ve başlangıç sayfasında en başta durur.
- **Site logoları:** Girdiğin sitelerin logosu yer imleri çubuğunda, başlangıç sayfasında, yer imleri ve geçmiş listelerinde görünür. Gizli sekmenin logosu saklanmaz.
- **Eklentiler düğmesi (BETA):** Yapboz simgesi eklentiler sayfasını açar.
- **Üç çizgili menü:** Simgeler ve kısayollar, üstte üç büyük düğme, tek satırda yakınlaştırma. Ok tuşları ve Enter ile de gezilir.
- **İndirilenler:** Dosya türüne göre renkli simge, hız ve kalan süre, yarıda kalanı yeniden deneme. Dosya inerken üç nokta soldan sağa akar.
- **Yumuşak geçişler:** Menüler, kutular ve düğmeler yumuşak açılıp kapanır. Ayarlar'dan kapatılabilir.

**Düzelen**

- Pardus ve Linux'ta WebKit ile açık sayfa yan yana bölününce kırpık kalıyordu, artık yarıya sığıyor.

**Siteler ve HTML**

- **Kaynak kodu görünen sayfalar düzeldi:** Sunucusu sayfanın türünü alışılmadık yazan sitelerde sayfa yerine kaynak kodu görünüyordu.
- **Bilgisayardaki sayfalar:** `index.html` dosyası çift tıklayınca ya da yolu adres çubuğuna yazılınca açılır; stilleri, resimleri, betikleri ve bağlantılarıyla. Siteler bu dosyalara ulaşamaz.
- **Tarih, saat, ay, hafta ve renk kutuları:** Basınca takvim, saat ya da renk penceresi açılır. Tarihi klavyeden `27122026` gibi de yazabilirsin.
- **Matematik formülleri (MathML):** Kesirler, kökler, üsler, toplamlar ve matrisler gerçek formül olarak çizilir.
- Çince ve Japonca yazıların üstündeki okunuşlar (ruby), kayan yazılar (marquee), çerçeve adları (fieldset), XHTML ve XML sayfaları.

**Videolar**

- **YDKOS (Open BETA):** Videoların arasına kare üreten yapay zekâmızın adı artık YDKOS, yani Yapay Destek ile Kare Oluşturma Sistemi. Üst çubukta kendi logolu düğmesi var: seçili kare hızını gösterir, basınca **Kapalı**, **30 FPS**, **45 FPS** ya da **60 FPS** seçilir.
- **Az kareli videolar da akıcı:** YDKOS artık yalnızca 30 karelik videolarda değil, 5 kareye kadar her videoda çalışır; 8 kareli video 56'ya, 15 kareli video 30, 45 ya da 60'a çıkar. Kare azaldıkça hızlı hareketlerde bozulma artar.
- **YDKOS daha temiz ve daha hafif:** Duran yazılar, logolar ve düz renkli şekiller artık bozulmuyor, üretilen kareler daha az bulanık ve daha az bükülüyor. 1080p'de bir kareyi üretmek denememizde 18 yerine 15 ms sürdü. Yeni eğitilen modeli YDKOS'u ilk açtığında bir kez iner; modelin lisansı kapalıdır ([motor/ara/TELIF.md](motor/ara/TELIF.md)).
- **Yapay zekâyla görüntü kalitesi (Open BETA):** Ekranda kendi boyundan büyük duran videolar netleşir: 720p videodan 1080p, 1080p videodan 2K. Bu ağı da sıfırdan biz eğittik; bilgisayarında çalışır, internete bir şey göndermez. YDKOS menüsünden açılır, başta kapalıdır; bilgisayar yetişemezse kendiliğinden durur.
- **Video istatistikleri:** YouTube'da ve öteki sitelerde videonun köşesinde kare hızı, gecikme, atlanan ve üretilen kareler görünür. YDKOS menüsünden ya da Ayarlar'dan açılır.

**Düzelen videolar**

- KızılFire'da video oynarken ilerleme çubuğunun ucunda ve noktasının çevresinde beyaz köşeler belirip titremesi.
- Video oynarken ara sıra görülen titreme: karelerin saati ses aygıtının birkaç milisaniyelik oynamasını artık izlemiyor.

**Değişen**

- **YouTube artık KızılFire'da açılır:** Videolar kendi motorumuzda oynar. Takılan video öteki motora geçmez, kaldığı saniyeden kendini yeniden yükler.
- **Kızıl kendiliğinden motor değiştirmez:** Robot denetimi, oynamayan video ya da boş kalan sayfa yüzünden artık öteki motora geçilmez. Altta bir öneri çıkar; geçip geçmemek sana kalır. Google, banka ve alışveriş gibi siteler yine doğrudan öteki motorda açılır. PDF ve video dosyaları da ancak düğmeye basınca orada açılır.
- **Şifreli DNS kapalı gelir:** Siteler bilgisayarın kendi DNS'iyle açılır. Quad9, AdGuard ya da Google DNS'i seçtiysen seçimin değişmez; şifreli DNS'i Ayarlar'dan yeniden açabilirsin.

**Chrome eklentileri (BETA)**

- **Eklenti çevirici:** Chrome eklentileri KızılFire'da çalışır. Ayarlar'daki **Eklentiler** bölümünden açılır, kapalı gelir. Eklenti Chrome Web Mağazası bağlantısıyla, .crx ya da .zip dosyasıyla kurulur.
- Her eklenti kapalı kurulur; neye eriştiği ve Kızıl'da nelerinin eksik kalacağı açmadan önce yazar. Tek tek açılıp kapanır, kaldırılınca kaydettikleri de silinir.
- Eklentinin kodu sayfanın kodundan ayrı bir alanda çalışır, gizli sekmeleri göremez.
- Henüz çalışmayanlar: reklam engelleyiciler (Kızıl'ın kendi engelleyicisi var), VPN, tema, ekran kaydı ve bilgisayardaki başka programa bağlananlar. Eklentiler sistem motoruyla açılan sayfalarda ve macOS'ta çalışmaz.

## Kizil V.0.4.7

KızılFire v2.3.4 +Fire.

**Yeni**

- **Akıcı video:** Menüdeki **Akıcı video**'dan 45 ya da 60 FPS seçince yapay zekâ, 30 karelik videoların arasına yeni kareler üretir. Ağı ve onu çalıştıran kodu sıfırdan biz yazdık; bilgisayarında çalışır, internete bir şey göndermez. İki motorda da vardır: KızılFire'da işlemci, öteki motorda ekran kartı kullanılır. Bilgisayar yetişemezse kendiliğinden durur ve video olduğu gibi oynar. Başta kapalıdır.
- **Varsayılan arama motoru Google:** DuckDuckGo okul ağlarında açılmadığı için. Ayarlar'da Google, Mojeek ya da Vikipedi seçtiysen seçimin değişmez; DuckDuckGo'yu Ayarlar'dan yeniden seçebilirsin.
- **Daha geniş HTML desteği:** HTML okuyucumuz tarayıcı standardına göre baştan yazıldı. Hatalı yazılmış sayfalar da Chrome'daki gibi açılır; rastgele bozulmuş 3.000 HTML parçasının hepsinde aynı sonucu verdi.
- **Listeler ve formlar:** Çok seçenekli listeler, gruplu ve kapalı seçenekler, tablonun içine sıkışmış formlar çalışır. Tarih, saat, sayı ve renk kutuları yanlış değeri kabul etmez.
- **Eski sayfalar:** Çerçeveli sayfalar (`frameset`) açılır, soldaki menü yandaki çerçeveyi değiştirir. Eski sayfaların yazı boyu, renk, çizgi, liste ve tablo ayarları uygulanır.
- **Sağdan sola yazılar:** Arapça, Farsça ve İbranice sayfalar sağdan sola dizilir, Arap harfleri birbirine bağlanır.
- **XML ve matematik öğeleri:** Betikler XML belgelerini okuyabilir; SVG ve MathML öğeleri kendi türünde tanınır.
- **Ders sunuları:** Slaytlarını sonradan yükleyen İngilizce ders sunuları açılır, MP3 sesleri çalar, emojiler renkli görünür.

**Hız ve bellek**

- **Akıcı kaydırma ve çizim:** Ekranda yalnızca değişen yerler çizilir. Bulut bilgisayarında kaydırma saniyede 31 kareden 186 kareye çıktı, tıklamaya tepki 49 milisaniyeden 23 milisaniyeye indi.
- **Canlandırmalar:** Sayfalardaki geçişler ve hareketler artık KızılFire'da da oynar.
- **PhET simülasyonları:** Maddenin halleri simülasyonu aynı bilgisayarda saniyede 14 kareden 60 kareye çıktı.
- **Daha çabuk açılan sayfalar:** Biçim, betik, resim ve yazı tipi dosyaları diskte saklanır; ikinci kez açılan haber siteleri belirgin biçimde hızlandı. Gizli sekmeler diske yazmaz, geçmişi ya da çerezleri silmek bu dosyaları da siler.
- Betiklerin sayfaya HTML eklemesi deneme sayfasında yaklaşık 1,7 kat hızlandı.
- Engin'in (z00mggwp) hızlandırmaları eklendi: betiklerin öğe biçimlerini yazıp okuması, eksik harfler, gölgeler ve uzun listeler daha hızlı.

**Düzeltilen**

- **Google'ın robot kontrolü daha az çıkmalı:** Şifreli DNS açıkken Kızıl sitelere yalnızca IPv4 ile bağlanıyordu. Birçok internet sağlayıcısında bu adresi çok sayıda abone paylaşır, Google da kalabalık adreslere robot kontrolü gösterebilir. Artık bağlantında IPv6 varsa öteki tarayıcılardaki gibi önce o kullanılır ve bir sitenin gördüğü adres istekten isteğe değişmez.
- KızılFire'dan öteki motora geçerken Google'ın robot kontrolü sayfası değil, istediğin arama sayfası açılır.
- Bağlanılamayan sunucu adresi hata verir vermez sıradaki adres denenir.
- Windows'ta güncellemeden sonra yeniden başlayan pencere öteki programların arkasında kalabiliyordu; artık öne gelir.
- Yavaş bilgisayarlarda bazı sayfalar yüklendiğini 4 saniye, YouTube 20 saniye geç anlayabiliyordu; artık beklemez.
- Yapışkan başlıkların altındaki hareketli öğeler görünmüyordu.
- Tablo başlığı tablonun çerçevesinin içinde kalıyordu; artık dışında durur, istenirse altta yer alır.

## Kizil V.0.4.6

KızılFire'ı geliştirme sürümü: daha çok site kendi motorumuzda açılır, sayfalar daha hızlı çizilir.

**Yeni**

- **Windows'ta siteler de kapalı süreçte:** Betikli siteler Windows'ta da V8 ile, kendi kilitli sürecinde açılır. Pardus ve Linux 0.4.5'ten beri böyleydi.
- **Daha çok site KızılFire'da:** Steam, Epic, Roblox, Airbnb, Temu, Bing, Waze, OpenStreetMap, THY, Lichess, turkcell.com.tr gibi 30'dan fazla site artık doğrudan bizim motorumuzda açılıyor. Discord, Slack, Zoom, Telegram ve dokuz bankanın tanıtım sayfaları da öyle; giriş yapılan bölümleri öteki motorda kalır.
- **Dosya yükleme:** KızılFire'daki sayfalara dosya seçip gönderebilirsin.
- **Yerleşim Chrome'a çok yaklaştı:** Izgara, sütun, tablo ve kapsayıcı sorguları, hesaplı renkler, gömülü yazı tipleri ve kırpılmış biçimler sitelerin beklediği gibi çalışır.
- **Açılan menüler:** Fareyle üstüne gelince açılan menüler, betiksiz açılıp kapanan bölümler ve yazı yazınca yukarı kayan alan adları KızılFire'da da çalışır.
- **Form denetimi:** Boş bırakılan zorunlu alan ya da yanlış yazılmış e-posta varsa form gönderilmez, Kızıl hangi alanın düzeltilmesi gerektiğini söyler.
- **Banka onayı gibi yönlendiren formlar:** Kendiliğinden gönderilen formlar ve iç sayfadan üst sayfaya geçişler çalışır.

**Hız ve bellek**

- Bir site sonradan biçim kuralı eklediğinde yalnızca etkilenen öğeler yeniden hesaplanır. Büyük bir deneme sayfasında bu iş 24 milisaniyeden 3 milisaniyeye indi.
- 56 gerçek sitede ölçüldü: KızılFire site başına ortalama 217 MB, WebKit 722 MB bellek kullanıyor.
- Üç boyutlu PhET simülasyonları daha az bellek harcar ve zayıf bilgisayarlarda daha hızlı çalışır.

**Düzeltilen**

- Biçim dosyasına gömülü resimler arkalarından gelen kuralları bozabiliyordu; Discord bu yüzden dağınık açılıyordu.
- İç içe hesaplanan boylar okunmuyordu; TradingView gibi sitelerde düğmeler küçücük kalıyordu.
- Sayfanın parça parça yazdığı tablolar ve yazılar ters sırada ya da boş çıkabiliyordu. Bu daha çok eski sitelerde oluyordu.
- Bir bölümü büyütülmüş ya da küçültülmüş sayfalar (`zoom`) doğru ölçüde çizilir.
- Trello gibi, verisini sayfanın içine gömen siteler yanlışlıkla betiksiz ve dağınık açılıyordu.
- Satırları ızgara gibi dizilen tablolarda hücreler sütunlarını dolduruyor.
- Notion ve GitHub gibi sitelerde başlıkların altındaki fazla boşluk gitti (`text-box`).
- Hesapla yazılmış renkler yok sayılıyordu, bazı sitelerde düğmelerin arka planı görünmüyordu.
- Üç boyutlu simülasyon açıkken Kızıl kapanınca çökmüyor. Windows'ta aynı anda iki üç boyutlu sayfa açmak da çökertmiyor.

**Bilinen eksikler**

- YouTube, Google, alışveriş ve sohbet sitelerinin çoğu hâlâ doğrudan Chromium ya da WebKit ile açılır.
- YouTube ve PhET dışındaki sitelerde KızılFire video ve ses oynatmaz; oynat düğmesine basınca öteki motoru önerir.
- macOS ve iOS dosyaları bu sürümde yok.

## Kizil V.0.4.5

Windows ve Pardus/Linux sürümü. Bundan sonraki güncellemeler kendiliğinden kurulur.

**Yeni**

- **Kendiliğinden güncelleme:** Kızıl her açılışta bakar, yeni sürümü indirir, doğrular ve yeniden başlatınca açar. Pardus'ta yönetici parolası istemez; bu sürümün .deb paketi bir kez kurulur. İstemezsen Ayarlar'dan kapatabilirsin.
- **Üç boyutlu PhET simülasyonları:** KızılFire artık WebGL çiziyor; Molekül Şekilleri, Özkütle gibi simülasyonlar kendi motorumuzda açılır. Ekran kartı uygun değilse simülasyon öteki motorla açılır.
- **Siteler, Pardus ve Linux'ta:** Betikli her site kendi kapalı sürecinde, V8 ile açılır: daha hızlıdır, sayfa bilgisayarındaki dosyalara ulaşamaz. Canlı bağlantılar (WebSocket), arka plan işçileri ve HTTP/2 de geldi.
- **Sayfa içindeki sayfalar:** Sitelerin içine gömülen sayfalar (iframe) KızılFire'da görünür.
- **Oturumların açık kalır:** KızılFire'da girdiğin sitelerden Kızıl kapanınca çıkılmaz. İstemezsen Ayarlar'da **Oturumları hatırla**'yı kapat. Gizli sekmeler hiçbir şey yazmaz.
- **İndirilenler düğmesi:** Araç çubuğunda ilerleme görünür; durdurabilir, dosyayı açabilir, klasöründe gösterebilirsin. Liste program kapanınca silinmez.
- **Sabitleme:** Sekmeler en solda simge olarak durur ve açılışta geri gelir. Adres kutusundaki iğne, siteyi araç çubuğuna sabitler.

**Düzeltilen**

- Açılır menüler ve kipli pencereler KızılFire'da açılıyor.
- Pardus ve Linux'ta öteki motorun gösteremediği dosyalar iniyor.

**Bilinen eksikler**

- Windows'ta siteler henüz kapalı süreçte açılmıyor; PhET ve YouTube dışındaki betikleri eskisi gibi Boa çalıştırıyor.
- YouTube, banka, alışveriş ve sohbet siteleri hâlâ doğrudan Chromium ya da WebKit ile açılır.
- macOS ve iOS dosyaları bu sürümde yok.

## Kizil V.0.4.4

YouTube için düzeltme sürümü.

**Düzeltilen**

- **YouTube videoyu bekletirse:** YouTube, reklam engelleyici açıkken videoyu geç başlatabiliyor. Artık nedeni videonun üstünde yazar, **Reklamlarla hemen aç** düğmesiyle beklemeden açabilirsin. Video 25 saniyede yine başlamazsa ya da YouTube reklam engelleyici uyarısı gösterirse sayfa kendiliğinden reklamlarla açılır.
- **YouTube KızılFire'da oynamazsa:** Motor düğmesiyle KızılFire'da açtığın video başlamazsa, yarıda takılırsa ya da YouTube oturum açmanı isterse sayfa kaldığı yerden Chromium ya da WebKit ile açılır.
- **Pardus'ta YouTube:** Videolar artık H.264 ile istenir. Akıllı tahta gibi eski bilgisayarlarda VP9 ve AV1'den daha az işlemci harcar.

## Kizil V.0.4.3

Okulda çok açılan siteler için düzeltme sürümü.

**Düzeltilen**

- **TDK sözlüğü:** sozluk.gov.tr, 0.4.2'de KızılFire'da boş kalıyordu. Artık açılıyor.
- **meb.gov.tr ve mgm.gov.tr:** Aynı anda çok bağlantı gelince bir kısmını yanıtsız bırakan bu siteler stilsiz ya da eksik resimlerle açılabiliyordu. KızılFire artık öteki tarayıcılar gibi bir siteye en çok altı bağlantı açar, yanıtsız kalanı bir kez daha dener.
- **Boş görünen sayfa:** İçeriği görünmeyen sayfa kendiliğinden öteki motorla açılır. Betikleri KızılFire'a ağır gelen sayfada öteki motor önerilir.
- **Yenile:** Yüklenen sayfada F5 yalnızca yüklemeyi durduruyordu, artık sayfayı baştan yükler. Durdurmak için araç çubuğundaki çarpıya bas.
- **Türkçe harfler:** Sitelerin betikle büyüttüğü ya da küçülttüğü yazılarda I ile ı, İ ile i karışmıyor.
- **Hız:** Uzun Türkçe listeleri sıralayan sayfalar çok daha hızlı. 10.000 kelime 0,2 saniyede sıralanıyor, 0.4.2'de 10 saniyeden uzun sürüyordu.

## Kizil V.0.4.2

Okullar için: PhET simülasyonları KızılFire'da açılıyor, akıllı tahtada parmak her yerde çalışıyor.

**Yeni**

- **KızılFire v2.3.3 +Fire:** PhET simülasyonlarının betiklerini artık V8 çalıştırıyor. Gerçek sitedeki 123 simülasyonun hepsi Pardus 25'te tek tek açıldı: 117 tanesi KızılFire'da, çoğu 5-6 saniyede. "Kuvvet ve Hareket" 290 MB bellek kullandı, öteki motorda 1150 MB kullanıyordu. Parçalar fareyle ya da parmakla sürüklenir, ses çalışır, menüdeki Ekran görüntüsü dosyaya kaydedilir.
- **Yedek plan:** Üç boyutlu altı simülasyon (Molekül Şekilleri, Molekül Şekilleri: Temel, Molekül Oluştur, Özkütle, Kaldırma Kuvveti, Kaldırma Kuvveti: Basit) doğrudan öteki motorla açılır. KızılFire'da açılamayan simülasyon da birkaç saniyede kendiliğinden ona geçer.
- **Video ve ses:** KızılFire, YouTube ve PhET sayfalarında H.264 video ve AAC ses oynatıyor, tam ekranı destekliyor.
- **YouTube (deneysel):** YouTube yine Chromium ya da WebKit ile açılır. Açıkken motor düğmesine basarsan KızılFire'da deneyebilirsin. Gerçek sitede ana sayfa, arama ve video sayfası KızılFire'da açıldı.
- **Akıllı tahta:** Parmakla dokunma, kaydırma ve basılı tutma araç çubuğunda, menülerde ve KızılFire sayfalarında da çalışır.
- **Okul ağı:** Linux'ta sisteme kurulu sertifikaları KızılFire da tanır; Windows'ta KızılFire'ın tanımadığı sertifikayı sistem tanıyorsa site öteki motorla kendiliğinden açılır. Ağ şifreli DNS'i engelliyorsa sayfalar artık beklemez.
- **Kılavuz sadeleşti:** Aradığını yazıp bulabilir, Yerini göster ile düğmenin pencerede nerede olduğunu görebilirsin. Derste simülasyon ve video açma konusu eklendi. Yan yana düğmesinin artık yazısı var.

**Düzeltilen**

- Pardus 23'te sesli videolar yavaş oynuyordu.
- Pardus 23'te öteki motorla açılan sayfalarda parçalar parmakla sürüklenemiyordu.
- Yavaş internette bir dakikadan uzun süren sayfalar yarıda kesiliyordu. Artık veri geldiği sürece beklenir.
- Pardus paketi, ses ve video eklentilerini kendisi kurar.
- Linux'ta internet kesilince WebKit sayfalarında İngilizce tek satır yerine açıklama ve Yeniden dene düğmesi çıkar.
- Büyütülmüş ya da kaydırılmış sayfa parçaları (`transform: scale`, `matrix`) doğru yerde çizilir.
- Yazı boyunu `rem` birimiyle veren sitelerde yazılar KızılFire'da gereğinden büyük çıkıyordu.
- Sitelerin eski yöntemlerle kullandığı listeler, formlar ve tablolar KızılFire'da Chrome'daki gibi davranır.
- Tarihi `2026-12-09 12:34` gibi yazan siteler KızılFire'da boş kalabiliyordu (crates.io gibi). Türkçe harfler betiklerin sıraladığı listelerde artık doğru yerinde.
- Bazı sitelerde renkler eksik çıkıyor, yan yana durması gereken sütunlar alt alta kayıyordu.
- Binlerce satırlık listeyi betikle dolaşan sayfalar çok daha hızlı.

**Eksik**

- YouTube'un kendi oynatıcısı KızılFire'da deneme videosuyla çalıştı. Gerçek sitede video oynatma denenemedi, çünkü YouTube deneme makinelerinden oturum açmalarını istiyor. Bu yüzden varsayılan motoru değişmedi.
- Video ve ses, YouTube ve PhET dışındaki sitelerde öteki motorla oynar. KızılFire'da WebGL (3B çizim), WebSocket, dosya yükleme ve `:hover` yok.
- Program büyüdü: Windows dosyası 76 MB, Pardus paketi 24 MB.
- Windows, macOS ve Pardus'ta otomatik denendi, gerçek bir akıllı tahtada denenmedi. Sorun görürsen Issues sayfasına yaz.

## Kizil V.0.4.1

KızılFire artık çok daha fazla siteyi kendisi açıyor; Chromium ve WebKit son çareye indi.

**Yeni**

- **KızılFire modern siteleri açıyor:** JavaScript modülleri, web yazı tipleri, Canvas 2D çizimi, web bileşenleri (gölge ağacı) ve sayfa içinde ayrı kayan bölümler geldi. NuGet, pub.dev, RubyGems, Node.js, PyPI, Packagist ve Hex'in ana sayfaları Chrome ile yan yana karşılaştırılarak düzeltildi.
- **Öteki motor son çare:** Sayfada video ya da gömülü çerçeve olması artık motor değiştirmiyor. Site ancak KızılFire'da gerçekten açılamıyorsa öteki motora geçiyor; giriş sayfalarında yalnızca öneriliyor. YouTube, WhatsApp, Instagram, alışveriş ve banka gibi siteler hâlâ doğrudan öteki motorla açılır; GitHub, Stack Overflow, Ekşi Sözlük ve haber siteleri artık önce KızılFire'da denenir. 0.4.0'ın kendiliğinden kaydettiği motor seçimleri bir kez sıfırlanır; istediğin siteyi araç çubuğundaki düğmeyle yeniden seçebilirsin.
- **Otomatik güncelleme:** Yeni sürüm çıkınca Kızıl üstte sorar: Windows'ta onaylarsan iner, doğrulanır ve kurulur; macOS ve Linux'ta indirme sayfası açılır. Yeni sürümün ilk açılışında kısa bir animasyon oynar.
- **Kullanım kılavuzu:** Menüdeki Kılavuz, özelliklerin nasıl kullanıldığını ve klavye kısayollarını internetsiz de gösterir.
- **Yan yana iki sayfa** (Ctrl+Shift+Y): tek pencerede iki site.
- **Gizli sekmeler** (Ctrl+Shift+N): geçmişe yazılmaz, çerezleri kapanınca silinir.
- **Kayıtlı şifreler:** şifreli saklama, CSV'den aktarma, tek tıkla doldurma. Başka tarayıcıdan yer imi, geçmiş ve açık sekme aktarma.
- Adres çubuğunda ve aramada yazarken harfler yumuşak belirir, imleç kayar.
- Kaydırınca üstte kalan başlıklar, sayaçlı listeler, geçiş renkli yazılar ve dosyadan gelen simgeler KızılFire'da görünür.

**Düzeltilen**

- Gizlenen reklamın yerindeki boşluk kalkar, yanlışlıkla tıklanmaz.
- Bir sayfanın adres çubuğunda başka site göstermesi engellendi.
- Satır aralığı, tablo, düğme ve arama kutusu yerleşimleri Chrome'a yaklaştı.
- Bir siteyi bozan betik hataları: `addEventListener`, belge sıralaması, görünürlük ve boyut gözcüleri.

**Eksik**

- KızılFire'da video ve ses, WebGL (3B çizim), WebSocket, dosya yükleme ve fare üzerine gelince değişen biçimler (`:hover`) yok. Gömülü çerçeveler yerinde değil, yeni sekmede açılır.
- KızılFire'daki oturumlar program kapanınca silinir.
- 0.4.0'da güncelleyici olmadığı için bu sürümü bir kez elle indirmek gerekir. Sonrakiler programın içinden gelir.
- macOS sürümü gerçek bir bilgisayarda denenmedi. Sorun görürsen Issues sayfasına yaz.

## Kizil V.0.4.0

Artık günlük kullanıma uygun: YouTube, Google, Instagram, WhatsApp Web, alışveriş ve banka siteleri açılıyor.

**Yeni**

- Kendi motorumuzun adı artık **KızılFire**.
- İki motor aynı sekmede: basit sayfalar KızılFire ile, ağır siteler Windows'ta Chromium (WebView2), macOS ve Linux'ta WebKit ile açılır. Seçim kendiliğindendir ve site başına hatırlanır. Araç çubuğundaki düğmeyle değiştirilebilir.
- KızılFire'a JavaScript geldi. Menüler, düğmeler, formlar ve sayfa içi veri istekleri çalışıyor; jQuery, React, Vue, Alpine ve Bootstrap ile denendi. Dili açık kaynaklı Boa yorumluyor, belge ve ağ nesneleri bizim kodumuz.
- KızılFire'ın kaldıramadığı sayfalar (robot denetimi, video, modüllü ya da çok büyük JavaScript, giriş sayfaları) kendiliğinden öteki motora geçer.
- **Linux sürümü:** Pardus 23 ve üstü, Debian 12+ ve Ubuntu 24.04+ için `.deb` paketi (64 bit).
- Sekme kapatınca da animasyon oynar: sekme küçülerek kaybolur, ötekiler yerine kayar.
- PDF, video ve ses dosyaları indirmeden sekmede açılır.
- Program açıkken yeniden başlatılırsa ya da başka programdan bağlantı gelirse aynı pencerede açılır.
- YouTube'da video öncesi reklamlar kesilir. Reklam engelleyici ve şifreli DNS Windows ve Linux'ta iki motorda da çalışır.
- Arka planda en çok üç ağır sekme açık kalır, ötekiler uyur ve tıklanınca geri gelir. Ses çalan sekme uyutulmaz.

**Düzeltilen**

- iPhone ve iPad: sitelere doğru tarayıcı kimliği gönderiliyor. iOS 16.4'ten eski cihazlarda eksik web özelliklerini tamamlayan bir ek var; claude.com'un ana sayfası bununla açılıyor. Yine de daha yeni iOS isteyen siteler (örneğin Claude'un sohbet sayfası) eski iPhone'da hiçbir tarayıcıda açılmaz; program bunu ekranda söyler.
- Kapatılan sekmelerin belleği artık gerçekten geri veriliyor (0.3.0'da geri verilmiyordu).
- Pencere boyutu değişince sayfa düzeni yeniden uyarlanıyor; tek renkli simgeler, bazı biçim dosyaları ve menüler düzeltildi.
- [z00mggwp](https://github.com/z00mggwp) katkısı: yazı gölgesi, kesikli ve çift kenarlıklar, yeni renk geçişleri, `:has()` ve form seçicileri, geriye sayan listeler, Türkçe ı/İ büyük-küçük harf dönüşümü, HTML okuyucu düzeltmeleri.

**Güvenlik**

- KızılFire'da betikler süre, bellek ve iş sınırıyla çalışır; CORS, HttpOnly çerez, CSP ve dosya bütünlüğü kuralları uygulanır.
- Linux'ta WebKit sayfaları, sistem izin veriyorsa yalıtılmış kutuda (sandbox) çalışır.

**Eksik**

- KızılFire'da video, web yazı tipleri, dosya yükleme, modüller ve canvas yok; gerektiğinde site öteki motorla açılır.
- Linux sürümü Debian 12 ve 13'te sanal ortamda denendi, Pardus kurulu bir bilgisayarda denenmedi. macOS sürümü hiç denenmedi. Sorun görürsen Issues sayfasına yaz.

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
