#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Gerçek PhET simülasyonlarını parmakla dener: açılış ekranı, ilk ekrana dokunma, bir parçayı sürükleme.
# dene.sh gibi çalışır: phet.sh PAKET.deb ÇIKTI_KLASÖRÜ
# Hazırlık (kurulum, ekran, sanal dokunmatik, ses) dene.sh'ten alınır
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
[ -n "$E" ] || { say "dokunmatik ekran kurulamadı"; exit 1; }
as /usr/bin/kizil >>"$O/kizil.txt" 2>&1 & sleep 9; stop

# Sayfa hangi motorda? Uyuyan sekmeler WebKit süreci açmaz
engine() { pgrep -f WebKitWebProcess >/dev/null && echo WebKit || echo KızılFire; }
# AD EKRAN_SAYISI [X1 Y1 X2 Y2]...: ilk ekranın simgesine dokunur, sonra verilen sürüklemeleri yapar
sim() {
  local a=$1 n=$2 i=0 d; shift 2; : >"$O/kizil.txt"
  W=12 run "https://phet.colorado.edu/sims/html/$a/latest/${a}_all.html?locale=tr"
  shot $a-1
  # Açılış ekranında kaldıysa bir süre daha beklenir
  [ "$(colors $a-1)" -lt 300 ] && { sleep 20; say "$a: 17 sn'de açılmadı, 20 sn daha beklendi"; shot $a-1; }
  local w; w=$(engine); d="-"
  if [ $n -gt 1 ]; then t d $((960 - (401 + (n - 1) * 250) / 2 + 200)) 540; sleep 4; shot $a-2; d=$(diffpx $a-1 $a-2); else cp "$O/$a-1.png" "$O/$a-2.png"; fi
  local s=""
  while [ $# -ge 4 ]; do
    i=$((i + 1)); shot x-once; t s $1 $2 $3 $4; sleep 2; shot $a-3$i; s+=" $(diffpx x-once $a-3$i)"; shift 4
  done
  # Açılmadıysa ya da öbür motora geçtiyse nedeni yazılır
  { [ "$(colors $a-1)" -lt 300 ] || grep -q "motor değişiyor" "$O/kizil.txt"; } && grep -aE "^(betik|modül|yakalanmayan|motor)" -A5 "$O/kizil.txt" | cut -c1-420 | head -20
  say "PhET $a: $w, '$(name)', renk $(colors $a-1), ilk ekrana dokunma $d, sürükleme${s:- -}, bellek $(mem)"
  stop
}
# Koordinatlar 1920x1080 pencerede, elle bakılarak seçildi. Başı ve sonu aynı olan sürükleme dokunuştur
sim circuit-construction-kit-dc 2 111 328 900 550            # pili çalışma alanına
sim energy-skate-park-basics 3
sim build-an-atom 3 358 862 657 515                          # protonu çekirdeğe
sim masses-and-springs 4 263 924 788 490                     # kütleyi yaya
sim ph-scale 3 626 864 1232 747                              # ölçeri suya
sim balancing-chemical-equations 3
sim wave-on-a-string 1 414 576 414 400                       # teli yukarı
sim fractions-intro 3 833 823 833 520                        # dilimi daireye
sim states-of-matter-basics 2 980 929 980 870                # ısıtıcı
sim faradays-law 1 1313 470 1000 500                         # mıknatısı bobine
sim geometric-optics 2 460 485 460 620                       # kalemi aşağı
sim projectile-motion 4 722 960 722 960                      # ateşle
sim forces-and-motion-basics 4 323 833 760 600 955 778 955 778  # oyuncuyu ipe, sonra "Başla!"
sim molecule-shapes 2 860 520 1060 600                       # molekülü çevir; 3B, KızılFire'da açılmalı
sim density 3 ; sim buoyancy 5 ; sim build-a-molecule 3        # 3B
# KızılFire'ın kendi sesi (Web Audio) hoparlöre ulaşıyor mu: ilk ekrana geçiş ve sıfırlama düğmesi ses çıkarır
W=12 run "https://phet.colorado.edu/sims/html/forces-and-motion-basics/latest/forces-and-motion-basics_all.html?locale=tr"
loud >/tmp/ses.txt & P=$!; sleep 1; t d 585 540; sleep 2; t d 1648 338; sleep 1; t d 1648 338; wait $P; say "PhET sesi: $(cat /tmp/ses.txt), $(engine)"; stop
# Aynı simülasyon sistem motorunda (KızılFire bir sorun görürse oraya geçilir): parmakla sürükleme orada da çalışmalı
W=14 run "https://phet.colorado.edu/sims/html/forces-and-motion-basics/latest/forces-and-motion-basics_all.html?locale=tr"
[ "$(engine)" = WebKit ] || { xdotool mousemove 1700 81 click 1; sleep 14; }
t d 585 540; sleep 4; shot wk-1; t s 323 833 760 600; sleep 2; shot wk-2
say "PhET $(engine)'te: ekrandaki oyuncuyu sürükleme $(diffpx wk-1 wk-2) nokta"; stop
echo "--- program çıktısı"; tail -n 40 "$O/kizil.txt"; find /home/okul -path '*izil*' -name '*.txt' -exec tail -n 20 {} \;
echo "--- sonuç"; cat "$O/sonuc.txt"
images
