# YDKOS: Yapay Destek ile Kare Oluşturma Sistemi

Kızıl'ın videoları akıcılaştıran yapay zekâsı YDKOS, iki video karesinin arasına yeni kare üretir. Ağ, bu klasördeki kodla sıfırdan eğitildi; hazır bir modelden türetilmedi.

- `ag.py`: ağ. Kareyi 1/32'den 1/4'e dört düzeyde inceler; her düzeyde birkaç hareketi dener (`maliyet.cpp`), en iyi tutanı seçer ve düzeltir. 222 bin sayıdan oluşur, 446 KB yer tutar.
- `getir.py`: eğitim videolarını indirir ve parçalar. Kaynak: YouTube UGC Dataset, CC BY 4.0. Kullanılan videolar ve sahipleri `KAYNAKLAR.txt` içinde.
- `egit.py`: eğitim. Ağ, aradaki gerçek kareyi görmeden tahmin eder, gerçeğiyle karşılaştırılır.
- `olc.py`: eğitimde görülmeyen videolarda kalite ölçümü.
- `yaz.py`: ağı `../ag.bin` biçimine çevirir. `esit.py`: Rust kodunun aynı kareyi ürettiğini denetler.

```
pip install torch numpy
g++ -O3 -march=native -fopenmp -shared -fPIC maliyet.cpp -o maliyet.so
python getir.py veri
python egit.py ag.pt 28000 8 2e-3
python olc.py ag.pt
python yaz.py ag.pt ../ag.bin
```

Ağı çalıştıran iki eş kod vardır: `../src` (KızılFire, işlemcide) ve `../../assets/akis.js` (sistem motoru, ekran kartında). Ağın yapısı değişirse ikisi de değişmelidir.
