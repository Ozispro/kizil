# Yamalı parçalar

Boa 0.22'nin (https://github.com/boa-dev/boa, lisans: Unlicense ya da MIT) iki parçası, küçük değişikliklerle.
Değişen yerler "Kızıl için eklendi" ya da "Kızıl için değiştirildi" notuyla işaretlidir.

`boa_string`:

- 268 milyon karakterden uzun metin istenirse bütün program kapanmaz, yalnızca o sayfanın betiği durdurulur.
- Metin içinde arama, başlangıç yerinden öncesini yeniden saymaz (`indexOf`, `split`, `replaceAll`).

`boa_gc` (çöp toplayıcı):

- Son bağı kopan nesne bir sonraki nesne kurulurken bırakılır, kutusu yeniden kullanılır. Çöplerin üçte ikisi böyle gider.
- Birbirini tutan nesneler için çoğu zaman yalnızca son toplamadan beri kurulanlar taranır.
- Bütün bellek, son tam toplamadan kalanın iki katına çıkınca taranır (en az 8, en çok 64 MB fazlası); önceden %43 fazlasında.
- Zayıf bağla tutulmuş nesnelere (`WeakRef`, `WeakMap`, nesne biçimleri) yalnızca tam toplama dokunur.

Sınamaları: `cargo test -p boa_gc -p boa_string`
