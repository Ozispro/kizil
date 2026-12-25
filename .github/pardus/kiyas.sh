#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Siteleri aynı anda iki motorla açar: solda KızılFire, sağda WebKit. Sitenin nasıl görünmesi gerektiği sağdadır.
# KızılFire bir siteyi WebKit'e gerek kalmadan açabiliyor mu?
# dene.sh gibi çalışır: LISTE="a.com b.com" kiyas.sh PAKET.deb ÇIKTI_KLASÖRÜ
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
apt-get install -y -q --no-install-recommends xvfb >>"$O/apt.txt" 2>&1
Xvfb :8 -screen 0 1920x1080x24 >/dev/null 2>&1 & sleep 1
web() { sudo -u okul env DISPLAY=:8 KIZIL_DATA=/home/okul/web HOME=/home/okul XDG_RUNTIME_DIR=/run/user/$U LANG=C.UTF-8 DBUS_SESSION_BUS_ADDRESS="$BUS" "$@"; }
own() { as env KIZIL_DATA=/home/okul/own "$@"; }
web openbox >/dev/null 2>&1 &
for k in own web; do mkdir -p /home/okul/$k; echo "{\"engine\":\"$k\",\"motor_kaydi\":2}" >/home/okul/$k/kizil.json; done; chown -R okul /home/okul/own /home/okul/web
own /usr/bin/kizil >/dev/null 2>&1 & web /usr/bin/kizil >/dev/null 2>&1 & sleep 10; stop
wide() { local d I; for d in 7 8; do I=$(DISPLAY=:$d xdotool search --onlyvisible --class kizil | head -1); [ -n "$I" ] && DISPLAY=:$d xdotool windowsize "$I" 1920 1080 windowmove "$I" 0 0; done; }
wheel() { for d in 7 8; do DISPLAY=:$d xdotool mousemove 960 700 click --repeat 9 --delay 60 5; done; }
both() { for d in 7 8; do DISPLAY=:$d import -window root "/tmp/$1-$d.png"; done; }
# KızılFire'ın bütün süreçlerinin belleği; ortak sayfalar bir kez sayılır
pss() { for p in $(pgrep -u okul -f '^/usr/bin/kizil' | while read p; do grep -qz '^KIZIL_DATA=/home/okul/own$' /proc/$p/environ && echo $p; done) $(pgrep -u okul -x kizil-kutu); do sed -n 's/^Pss: *//p' /proc/$p/smaps_rollup; done | awk '{s+=$1}END{printf "%d MB", s/1024}'; }
# WebKit'in bütün süreçleri, aynı ölçüyle
pssw() { for p in $(pgrep -u okul); do grep -qz '^KIZIL_DATA=/home/okul/web$' /proc/$p/environ 2>/dev/null && sed -n 's/^Pss: *//p' /proc/$p/smaps_rollup 2>/dev/null; done | awk '{s+=$1}END{printf "%d MB", s/1024}'; }
for s in $LISTE; do
  : >/tmp/own.txt
  own /usr/bin/kizil "https://$s/" >/tmp/own.txt 2>&1 & web /usr/bin/kizil "https://$s/" >/dev/null 2>&1 & sleep 4; wide
  sleep 12; both a; ID=$(DISPLAY=:7 xdotool search --onlyvisible --class kizil | head -1)
  say "$s: '$(name)', $(pss), WebKit $(pssw), $(grep -a '^yüklendi' /tmp/own.txt | tail -1), $(grep -a '^bütün işler' /tmp/own.txt | tail -1 | cut -c1-160)"
  # Bellek neye gidiyor? Süreç süreç, türlerine göre
  for p in $(pgrep -u okul -f '^/usr/bin/kizil' | while read p; do grep -qz '^KIZIL_DATA=/home/okul/own$' /proc/$p/environ && echo $p; done) $(pgrep -u okul -x kizil-kutu); do
    awk -v n="$(cat /proc/$p/comm)" '/^[0-9a-f]+-/{k=$6; k=k==""?"adsız":k~/^\[heap/?"yığın":k~/^\[/?"öteki":k~/kizil/?"program":k~/ttf|otf|ttc/?"yazıtipi":k~/memfd|shm/?"ortak":"kitaplık"} /^Pss:/{a[k]+=$2;t+=$2} END{printf "döküm %s %d MB:",n,t/1024; for(k in a)if(a[k]>900)printf " %s %d",k,a[k]/1024; print ""}' /proc/$p/smaps
  done
  grep -a '^dinlenme' /tmp/own.txt | tail -2
  wheel; sleep 3; both b; stop
  convert \( /tmp/a-7.png /tmp/a-8.png +append \) \( /tmp/b-7.png /tmp/b-8.png +append \) -append -resize 1920x -quality 50 "$O/${s//\//-}.jpg"
  # Hatalar, bozulan kod parçasıyla birlikte
  awk '/^(betik|modül|alınamadı|okunamadı|motor değişiyor|uzun iş|ağır betik|sayfa kutusu|kutu:)/{if(r)print r; r=$0; n=0; next} /^ /{if(r&&n++<4){sub(/^ +/,""); r=r" | "$0} next} {if(r)print r; r=""} END{if(r)print r}' /tmp/own.txt | cut -c1-500 | sort | uniq -c | sort -rn | head -14
done
echo "--- sonuç"; cat "$O/sonuc.txt"
for f in "$O"/*.jpg; do echo "RESIM $(basename "$f" .jpg) $(base64 -w0 "$f")"; done
