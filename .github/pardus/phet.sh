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
  local a=$1 n=$2 i=0 d; shift 2
  W=12 run "https://phet.colorado.edu/sims/html/$a/latest/${a}_all.html?locale=tr"
  shot $a-1; local w; w=$(engine); d="-"
  if [ $n -gt 1 ]; then t d $((960 - (401 + (n - 1) * 250) / 2 + 200)) 540; sleep 4; shot $a-2; d=$(diffpx $a-1 $a-2); else cp "$O/$a-1.png" "$O/$a-2.png"; fi
  local s=""
  while [ $# -ge 4 ]; do
    i=$((i + 1)); shot x-once; t s $1 $2 $3 $4; sleep 2; shot $a-3$i; s+=" $(diffpx x-once $a-3$i)"; shift 4
  done
  say "PhET $a: $w, '$(name)', renk $(colors $a-1), ilk ekrana dokunma $d, sürükleme${s:- -}, bellek $(mem)"
  stop
}
sim circuit-construction-kit-dc 2 960 600 1100 450
sim energy-skate-park-basics 3 960 600 1100 450
sim build-an-atom 3 960 600 1100 450
sim masses-and-springs 4 960 600 1100 450
sim ph-scale 3 960 600 1100 450
sim balancing-chemical-equations 2 960 600 1100 450
sim wave-on-a-string 1 960 600 1100 450
sim fractions-intro 3 960 600 1100 450
sim states-of-matter-basics 3 960 600 1100 450
sim faradays-law 1 960 600 1100 450
sim geometric-optics 2 960 600 1100 450
sim projectile-motion 4 960 600 1100 450
sim forces-and-motion-basics 4 500 900 700 560
sim molecule-shapes 2 960 600 1100 450
echo "--- program çıktısı"; tail -n 40 "$O/kizil.txt"; find /home/okul -path '*izil*' -name '*.txt' -exec tail -n 20 {} \;
echo "--- sonuç"; cat "$O/sonuc.txt"
images
