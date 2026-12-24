#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Yayındaki paketle siteyi açar, yeniler, sonra araç çubuğundaki düğmeyle sistem motoruna geçirir: eksik ya da stilsiz açılan sitede
# hangisi işe yarıyor? dene.sh gibi çalışır: LISTE="a.com b.com" yenile.sh PAKET.deb ÇIKTI_KLASÖRÜ
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
as /usr/bin/kizil >/dev/null 2>&1 & sleep 9; stop
engine() { pgrep -f WebKitWebProcess >/dev/null && echo WebKit || echo KızılFire; }
look() { shot "$1"; say "$1: '$(name)', $(engine), renk $(colors "$1"), alınamayan dosya $(grep -a '^alınamadı' "$O/kizil.txt" | grep -avc 'engellendi$')"; : >"$O/kizil.txt"; }
for s in $LISTE; do
  for t in 1 2 3; do W=17 run "https://$s/"; look "$s-$t-1-acilis"; xdotool key F5; sleep 20; look "$s-$t-2-yenileme"; stop; done
  W=17 run "https://$s/"; xdotool mousemove 1702 81 click 1; sleep 20; look "$s-4-gecis"; stop
  W=17 run "https://$s/"; look "$s-5-sonraki-acilis"; stop
done
echo "--- sonuç"; cat "$O/sonuc.txt"
images
