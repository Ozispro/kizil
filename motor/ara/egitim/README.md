# YDKOS: Yapay Destek ile Kare Oluşturma Sistemi

Kızıl'ın videoları akıcılaştıran yapay zekâsı YDKOS, iki video karesinin arasına yeni kare üretir. Ağ, bu klasördeki kodla sıfırdan eğitildi; hazır bir modelden türetilmedi.

- `ag.py`: ağ. Kareyi 1/32'den 1/4'e dört düzeyde inceler; her düzeyde birkaç hareketi dener (`maliyet.cpp`), en iyi tutanı seçer ve düzeltir. 228 bin sayıdan oluşur, 457 KB yer tutar. Çıkan hareket iki adımda temizlenir (`../src/duz.rs`): tek başına kalan yanlış hareketler silinir, olduğu yerde duran yazı ve şekillerin hareketi sıfırlanır.
- `getir.py`: eğitim videolarını indirir ve parçalar. Kaynak: YouTube UGC Dataset, CC BY 4.0. Kullanılan videolar ve sahipleri `KAYNAKLAR.txt` içinde.
- `egit.py`: eğitim. Ağ, aradaki gerçek kareyi görmeden tahmin eder, gerçeğiyle karşılaştırılır. Örneklerin beşte biri çizimdir (`cizim`): dönen, kayan düz renkli şekiller ve duran yazılar. Gerçek çekimlerde bunlar az olduğu için çizgi film ve grafiklerde kenarlar bozuluyordu.
- `olc.py`: eğitimde görülmeyen videolarda kalite ölçümü.
- `yaz.py`: ağı `../ag.bin` biçimine çevirir. `esit.py`: Rust kodunun aynı kareyi ürettiğini denetler.

```
pip install torch numpy pillow
g++ -O3 -march=native -fopenmp -shared -fPIC maliyet.cpp -o maliyet.so
python getir.py veri
python egit.py ag.pt 28000 8 2e-3
python egit.py ag2.pt 8000 12 3e-4 ag.pt   # var olan ağı sürdürmek için
python olc.py ag.pt
python yaz.py ag.pt ../ag.bin
```

`olc.py`'ye ikinci sayı olarak 4 ya da 8 verilirse 15 ve 7,5 FPS'lik videolar ölçülür.

# Kalite yükseltme

Ekranda kendi boyundan büyük duran videonun parlaklığını iki katına çıkarırken kaybolan ayrıntıyı tahmin eder (720p videodan 1440p, oradan ekrandaki boya). Ağ küçüktür (828 sayı): video oynarken her kareye yetişmesi gerekir.

- `getir_net.py`: 1080p ve daha büyük özgün videoları indirir; yarısına küçültülüp H.264 ile sıkıştırılmış halini girdi, özgün halini hedef yapar.
- `net.py`: ağ, eğitim (`egit`), ölçüm (`olc`) ve `../net.bin` biçimine çevirme (`yaz`).

```
python getir_net.py
VERI=veri python net.py egit net.pt 9000
VERI=veri python net.py olc net.pt
python net.py yaz net.pt ../net.bin
```

Ağları çalıştıran iki eş kod vardır: `../src` (KızılFire, işlemcide) ve `../../assets/akis.js` (sistem motoru, ekran kartında). Bir ağın yapısı değişirse ikisi de değişmelidir.
