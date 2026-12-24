#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# YouTube'u motor düğmesiyle KızılFire'a geçirip dener (deneysel yol): ana sayfa, arama, video sayfası, gömülü oynatıcı
# dene.sh gibi çalışır: youtube.sh PAKET.deb ÇIKTI_KLASÖRÜ
source <(sed '/^T0=/,$d; s/KIZIL_GUNLUK=1/KIZIL_GUNLUK=2/' "$(dirname "$0")/dene.sh")
as /usr/bin/kizil >/dev/null 2>&1 & sleep 9; stop
engine() { pgrep -f WebKitWebProcess >/dev/null && echo WebKit || echo KızılFire; }
look() { shot $1; say "$1: '$(name)', $(engine), renk $(colors $1), bellek $(mem), işlemci $(ps -eo pcpu,comm | awk '/kizil|WebKit/{s+=$1}END{print s}')%"; }
# Hatalar bozulan kod parçası ve çağrı sırasıyla; ardından sayfanın arayıp bulamadığı yeni adlar
errors() {
  awk '/^(betik|modül|yakalanmayan|motor değişiyor|konsol: yakalanan)/{if(r)print r; r=$0; n=0; next} /^ /{if(r&&n++<7){sub(/^ +/,""); r=r" | "$0} next} {if(r)print r; r=""} END{if(r)print r}' "$O/kizil.txt" | grep -av 'google.com/js/th/' | cut -c1-1500 | sort | uniq -c | sort -rn | head -${1:-14}
  echo "ağ: $(grep -a "^ağ:" "$O/kizil.txt" | cut -c5- | sort | uniq -c | sort -rn | head -40 | tr -s " " | tr "\n" ";" | cut -c1-3500)"
  touch "$O/eski.txt"; grep -a "^konsol: eksik" "$O/kizil.txt" | cut -d' ' -f3 | sort -u | grep -avxFf "$O/eski.txt" >"$O/yeni.txt"; cat "$O/yeni.txt" >>"$O/eski.txt"; echo "bulunamayan adlar: $(tr '\n' ' ' <"$O/yeni.txt" | cut -c1-4000)"
  # Son yerleşim: öğeler, yerleri ve gizli olanlar
  awk '/^konsol: yer /{if($3!=k){k=$3;s=""} s=s substr($0,14+length($3))} END{print "yerleşim: " s}' "$O/kizil.txt" | cut -c1-16000
  awk '/^konsol: altında /{if($3!=k){k=$3;s=""} s=s substr($0,18+length($3))} END{if(s)print "farenin altı: " s}' "$O/kizil.txt" | cut -c1-9000
  awk '/^yerleşim: [0-9]/{n++; s+=$2; if($2>m){m=$2; p=$4}} END{print "yavaş yerleşim: " n+0 " kez, toplam " s+0 " ms, en uzunu " m+0 " ms (" p+0 " parça)"}' "$O/kizil.txt"
  : >"$O/kizil.txt"
}

W=12 run https://www.youtube.com/; look 1-sistem
xdotool mousemove 1702 81 click 1; sleep 16; look 2-ana; errors
xdotool mousemove 900 135 click 1; sleep 1; xdotool type --delay 60 "fen deneyleri"; sleep 2; look 3-yazma; xdotool key Return; sleep 12; look 4-arama; errors
xdotool mousemove 700 500 click --repeat 6 --delay 120 5; sleep 4; look 5-kaydirma; errors
xdotool mousemove 700 400 click --repeat 9 --delay 120 4; sleep 2; xdotool click 1; sleep 14; look 6-video; errors; stop
W=20 run "https://www.youtube.com/watch?v=aqz-KE-bpKQ"; look 7-video-adresten; xdotool mousemove 1884 338; sleep 2; errors
xdotool mousemove 700 800 click --repeat 12 --delay 120 5; sleep 6; look 8-yorumlar; errors; stop
W=10 run "https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ"; xdotool mousemove 1702 81 click 1; sleep 14; look 9-gomulu; errors; stop
echo "--- sonuç"; cat "$O/sonuc.txt"
images
