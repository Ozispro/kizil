#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Siteleri pencere açmadan yükler, sonra yokla.js ile neyin boş kaldığını sorar:
#   yokla.sh "a.com b.com"
# Çıktıda yalnız öğe adları, ölçüler, hatalar ve bellek vardır, sitenin yazıları yoktur
set -uf
export DEBIAN_FRONTEND=noninteractive
sudo apt-get update -q >/dev/null
sudo apt-get install -y -q --no-install-recommends libasound2-dev libgtk-3-dev libwebkit2gtk-4.1-dev fonts-dejavu-core fonts-liberation imagemagick >/dev/null
sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0 2>/dev/null
Y=$(cd "$(dirname "$0")" && pwd)/yokla.js
cd "$(dirname "$0")/../../motor" || exit 1
cargo build --profile dene --features cek 2>&1 | tail -2
# Başında + olan siteye Chrome'la da bakılır
case " $1" in *' +'*|*' ='*|*' %'*|*' ~'*|*' ^'*|' *'*) (cd "$(dirname "$Y")" && npm i --no-save --silent playwright-core@1 >/dev/null 2>&1) ;; esac
# Başında = olan sitenin yerleşimi Chrome'la ölçülerek karşılaştırılır (olcu.cjs), yanına iki küçük resim konur
# Yolu ya da sorgusu olmayan adresin sonuna / gelir
adres() { case $1 in */*|*\?*) echo "https://$1";; *) echo "https://$1/";; esac; }
fark() {
  local s=${1#=} d; d=$(mktemp -d); local K; K=$(dirname "$Y")
  KIZIL_GUNLUK=2 KIZIL_DATA=$d/v BEKLE=${BEKLE:-9000} TIKLA="?$K/olcu.js" timeout -s INT 75 target/dene/kizil-motor --cek "$(adres "$s")" "$d/p.png" 1240 786 >"$d/p.txt" 2>&1
  { echo "### $s"; ISTEK=$d/istek timeout 90 node "$K/olcu.cjs" "$(adres "$s")" "$d/p.txt" "$d/k.jpg" 2>&1 | cut -c1-900; sed 's/^konsol: //' "$d/p.txt" | grep -aE '^(betik|yönlendirme|motor değişiyor|yüklendi|alınamadı)' | cut -c1-300 | awk '!v[$0]++' | head -16
    # Ayrılan öğelerde hangi kural bizde eksik ya da fazla?
    if [ -s "$d/istek.js" ]; then
      KIZIL_GUNLUK=1 KIZIL_DATA=$d/v BEKLE=${BEKLE:-9000} TIKLA="?$d/istek.js" timeout -s INT 75 target/dene/kizil-motor --cek "$(adres "$s")" "$d/p2.png" 1240 786 >"$d/p2.txt" 2>&1
      node "$K/olcu.cjs" --kural "$d/istek.json" "$d/p2.txt" 2>&1 | cut -c1-400
    fi
    convert "$d/p.png" "$d/k.jpg" +append -resize 1240x -quality 55 "$d/i.jpg" 2>/dev/null && echo "RESIM $(echo "$s" | tr './?&%=+' '-------') $(base64 -w0 "$d/i.jpg")"; } >"$d/o.txt"; cat "$d/o.txt"
}
# Sonunda @seçici,seçici olan sitede yalnız o öğeler sorulur (sor.js)
sor() {
  local s=${1%%@*} d; d=$(mktemp -d)
  sed "s/'SORU'/'${1#*@}'/" "$S" >"$d/sor.js"
  KIZIL_GUNLUK=2 KIZIL_DATA=$d/v BEKLE=${BEKLE:-9000} TIKLA="?$d/sor.js" timeout -s INT 75 target/dene/kizil-motor --cek "$(adres "$s")" "$d/p.png" 1240 786 >"$d/p.txt" 2>&1
  { echo "### $1"; sed 's/^konsol: //' "$d/p.txt" | grep -aE '^(sor|kural|betik|yüklendi|alınamadı)' | cut -c1-2600 | awk '!v[$0]++'
    convert "$d/p.png" -resize 1240x -quality 60 "$d/i.jpg" 2>/dev/null && echo "RESIM $(echo "$s" | tr './?&%=+' '-------') $(base64 -w0 "$d/i.jpg")"; } >"$d/o.txt"; cat "$d/o.txt"
}
# Başında % olan sitenin stil dosyaları iki motorda ayrıştırılıp karşılaştırılır (kurallar.cjs)
stiller() { echo "### $1"; timeout 200 node "$(dirname "$Y")/kurallar.cjs" "$(adres "${1#%}")" target/dene/kizil-motor 2>&1 | cut -c1-700 | head -120; }
# Başında ! olan site takılıyor demektir: 14. ve 17. saniyede işlem yapan iş parçacıklarının yığını yazılır
takilan() {
  local d; d=$(mktemp -d); command -v gdb >/dev/null || sudo apt-get install -y -q gdb >/dev/null 2>&1
  KIZIL_GUNLUK=3 KIZIL_DATA=$d/v BEKLE=11000 TIKLA="?$(dirname "$Y")/burada.js;?$(dirname "$Y")/burada.js" timeout -s KILL 50 target/dene/kizil-motor --cek "$(adres "$1")" "$d/p.png" 1240 786 >"$d/p.txt" 2>&1 & sleep 14
  { echo "### !$1"; for i in 1 2; do
      for p in $(pgrep -f kizil-motor | head -12); do echo "süreç $p $(cat /proc/"$p"/comm 2>/dev/null)"; ps -L -o tid=,pcpu=,comm= -p "$p" | sort -rnk2 | head -3
        sudo timeout 40 gdb -p "$p" -batch -ex 'set print frame-arguments none' -ex 'thread apply all bt 40' 2>/dev/null | awk '/^Thread/{n=0;b=$0} {l[n++]=$0} /^$/{t="";for(i=0;i<n;i++)t=t"\n"l[i]; if(t ~ /"sekme"/ || t !~ /epoll_wait|futex_wait|syscall|cond_wait|poll \(/)print substr(t,1,6000); n=0}'; done; sleep 3; done
    wait; grep -aE '^(konsol: )?(iz: |uzun iş|yüklendi|bütün işler|dinlenme|kaçak|hata|ÇÖKTÜ|betik|panicked|yakalanan|motor)' "$d/p.txt" | tail -60 | cut -c1-400; } >"$d/o.txt"; cat "$d/o.txt"
}
# Başında ~ olan sitede sayfa kurulurken neyin beklendiği iki motorda da izlenir (izle.js); sonra ortasına
# (sunuların başlat düğmesi) tıklanır. "~site@seçici,seçici": ortasından önce sırayla bunlara basılır (boşluk ^ ile yazılır; x:y o noktadaki düğmedir)
# ve birkaç saniye sonraki görüntüler yan yana konur
izle() {
  local s=${1#\~} q= d K; case $s in *@*) q=${s#*@}; s=${s%%@*}; esac; d=$(mktemp -d); K=$(dirname "$Y")
  # "~site@+x:y": ortası yerine o noktaya iki motorda da gerçek fareyle basılır (çerçevenin içine de ulaşır), on beş saniye beklenir;
  # "@+x:y,+x:y" bizde sırayla hepsine, Chrome'da yalnız ilkine basar
  local o=620,392 z= w=10000; case $q in +*) o=$(echo "${q#+}" | sed 's/,+/;/g' | tr : ,); q=; z=';@6,5' w=5000;; esac
  echo "'$q'.replace(/\\^/g,' ').split(',').filter(Boolean).forEach((q,i)=>setTimeout(()=>{const n=/^([0-9]+):([0-9]+)\$/.exec(q),t=n&&document.elementFromPoint(+n[1],+n[2]),e=n?t&&(t.closest('button,a')||t):document.querySelector(q);(console.timeLog||console.log).call(console,'? bas '+q+' '+!!e);e&&e.click()},i*1500))" >"$d/bas.js"
  cp -r ../motor/assets "$d/a"; cat "$K/izle.js" >>"$d/a/isci.js"
  # Kutu diskteki betiği okuyamaz
  KUTUSUZ=1 ATES=1 DOMJS=$d/a/dom.js KIZIL_GUNLUK=1 KIZIL_DATA=$d/v BEKLE=$w TIKLA="${q:+?$d/bas.js;}$o;@5,5$z" timeout -k 5 -s INT 60 target/dene/kizil-motor --cek "$(adres "$s")" "$d/p.png" 1240 786 >"$d/p.txt" 2>&1
  timeout -k 5 60 node "$K/krom.cjs" "$(adres "$s")" izle "$d/k.jpg" "$d/bas.js" "${o%%;*}" >"$d/k.txt" 2>&1
  { echo "### $1"; sed 's/^konsol: //' "$d/p.txt" | grep -aE '^(\?|betik|yüklendi|alınamadı|hata|ÇÖKTÜ|panicked|ağ: |adres |aç |başlık |motor )' | grep -v ' kod \| play ' | cut -c1-900 | grep -v "message MessagePort" | head -430; grep -av ' kod ' "$d/k.txt" | cut -c1-500 | head -200
    [ -s "$d/p.png" ] || { echo "resim yok:"; grep -av '^?\|^konsol: ?' "$d/p.txt" | tail -40 | cut -c1-400; }
    convert "$d/p.png" "$d/k.jpg" +append -resize 1240x -quality 60 "$d/i.jpg" 2>/dev/null && echo "RESIM $(echo "$s" | tr './?&%=+' '-------') $(base64 -w0 "$d/i.jpg")"; } >"$d/o.txt"; cat "$d/o.txt"
}
# jeton: Google'ın denemeler için verdiği, hep geçen anahtarla reCAPTCHA'nın sonuna kadar gidilir (jeton.html)
jeton() {
  local d; d=$(mktemp -d); python3 -m http.server 8765 --bind 127.0.0.1 -d "$(dirname "$Y")" >"$d/s.txt" 2>&1 & local s=$!
  sleep 1; KIZIL_GUNLUK=1 KIZIL_DATA=$d/v BEKLE=5000 TIKLA='38,38;@5,5;@6,5' timeout -s INT 55 target/dene/kizil-motor --cek http://127.0.0.1:8765/jeton.html "$d/p.png" 620 400 >"$d/p.txt" 2>&1; kill $s
  { echo "### jeton"; grep -av '^sahne\|^çizim' "$d/p.txt" | cut -c1-300 | tail -60; cut -c1-200 "$d/s.txt"; convert "$d/p.png" -quality 60 "$d/i.jpg" && echo "RESIM jeton $(base64 -w0 "$d/i.jpg")"; } >"$d/o.txt"; cat "$d/o.txt"
}
one() {
  case $1 in jeton) jeton; return;; ^*) return;; \~*) izle "$1"; return;; !*) takilan "${1#!}"; return;; %*) stiller "$1"; return;; =*) fark "$1"; return;; *@*) sor "$1"; return;; esac
  local s=${1#+} d; d=$(mktemp -d)
  KIZIL_GUNLUK=3 KIZIL_DATA=$d/v BEKLE=${BEKLE:-9000} TIKLA="?$Y" timeout -s INT 75 target/dene/kizil-motor --cek "$(adres "$s")" "$d/p.png" 1240 786 >"$d/p.txt" 2>&1
  { echo "### $s"; echo "eksik: $(sed -n 's/^konsol: eksik //p' "$d/p.txt" | grep -v '^_\|^goog\|^webpack' | tr '\n' ' ' | cut -c1-1500)"
    grep -aE '^(konsol: )?(iz: |uzun iş|yükleme sürüyor|yüklendi|bütün işler|dinlenme|yönlendirme koşul|boş sayfa|ilk ekran)' "$d/p.txt" | cut -c1-1500 | head -24
    sed 's/^konsol: //' "$d/p.txt" | grep -aE '^(\?|yakalanan|yönlendirme|    kod:|adres|aç |ağır betik|betik|modül|okunamadı|bellek|yüklendi|bütün işler|öneri|TAM MOTOR|motor değişiyor|boş sayfa|ilk ekran|hata|sayfa kutusu|kutu:|alınamadı|ağ: )' | cut -c1-900 | awk '/^iz:/ || !s[$0]++' | awk '/^iz:/ { if (++n > 9) next } /^ağ:/ { if (++m > 14) next } { print }' | head -110; echo "son: $(tail -4 "$d/p.txt" | cut -c1-300 | tr '\n' '|')"; } >"$d/o.txt"; [ "$1" = "$s" ] || timeout 60 node "$(dirname "$Y")/krom.cjs" "$(adres "$s")" 2>&1 | head -90 >>"$d/o.txt"; cat "$d/o.txt"
}
# Başında ^ olan sitenin açılış süresi Chrome'la ölçülür (acilis.cjs). Ölçümler birbirini etkilemesin diye en sonda, sırayla
export -f one jeton izle takilan fark sor stiller adres; S=$(dirname "$Y")/sor.js; export Y S
printf '%s\n' $1 | xargs -P 3 -I{} bash -c 'one "$1"' _ {}
for s in $1; do case $s in ^*) node "$(dirname "$Y")/acilis.cjs" "$(adres "${s#^}")" target/dene/kizil-motor 2>&1;; esac; done
# Başında * olan siteler Chrome'la art arda taranır: süre, bellek, hatalar (tarama.cjs)
T=$(printf '%s\n' $1 | sed -n 's/^\*//p'); [ -z "$T" ] || node "$(dirname "$Y")/tarama.cjs" target/dene/kizil-motor $T 2>&1
