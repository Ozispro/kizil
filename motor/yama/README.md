# Yamalı parçalar

Boa 0.22'nin (https://github.com/boa-dev/boa, lisans: Unlicense ya da MIT) üç parçası, küçük değişikliklerle.
Değişen yerler "Kızıl için eklendi" ya da "Kızıl için değiştirildi" notuyla işaretlidir.

`boa_string`:

- 268 milyon karakterden uzun metin istenirse bütün program kapanmaz, yalnızca o sayfanın betiği durdurulur.
- Metin içinde arama, başlangıç yerinden öncesini yeniden saymaz (`indexOf`, `split`, `replaceAll`).

`boa_gc` (çöp toplayıcı):

- Son bağı kopan nesne bir sonraki nesne kurulurken bırakılır, kutusu yeniden kullanılır. Çöplerin üçte ikisi böyle gider.
- Birbirini tutan nesneler için çoğu zaman yalnızca son toplamadan beri kurulanlar taranır.
- Bütün bellek, son tam toplamadan kalanın iki katına çıkınca taranır (en az 8, en çok 64 MB fazlası); önceden %43 fazlasında.
- Zayıf bağla tutulmuş nesnelere (`WeakRef`, `WeakMap`, nesne biçimleri) yalnızca tam toplama dokunur.

`boa_engine` (betik motorunun kendisi; Boa'nın sınamaları buraya alınmadı):

- `Map` ve `Set` (`builtins/map/ordered_map.rs`): silmek listenin gerisini kaydırmaz. Süren bir gezinti, araya giren silme ve boşaltmalarda da yerini bilir; yarım kalmış gezintinin bırakılması sayfanın bütün betiklerini durdurmaz.

Sınamaları: `cargo test -p boa_gc -p boa_string`; `boa_engine` için `src/page.rs` içindekiler (`collections`, `garbage` …).
