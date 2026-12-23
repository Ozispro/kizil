#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# YouTube'u motor düğmesiyle KızılFire'a geçirip dener (deneysel yol): ana sayfa, arama, video sayfası, gömülü oynatıcı
# dene.sh gibi çalışır: youtube.sh PAKET.deb ÇIKTI_KLASÖRÜ
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
as /usr/bin/kizil >/dev/null 2>&1 & sleep 9; stop
engine() { pgrep -f WebKitWebProcess >/dev/null && echo WebKit || echo KızılFire; }
look() { shot $1; say "$1: '$(name)', $(engine), renk $(colors $1), bellek $(mem), işlemci $(ps -eo pcpu,comm | awk '/kizil|WebKit/{s+=$1}END{print s}')%"; }
errors() { grep -aE "^(betik|modül|yakalanmayan|motor değişiyor)" "$O/kizil.txt" | cut -c1-900 | sort | uniq -c | sort -rn | head -${1:-25}; : >"$O/kizil.txt"; }

W=12 run https://www.youtube.com/; look 1-sistem
xdotool mousemove 1779 81 click 1; sleep 16; look 2-ana; errors
xdotool mousemove 900 135 click 1; sleep 1; xdotool type --delay 60 "fen deneyleri"; sleep 2; look 3-yazma; xdotool key Return; sleep 12; look 4-arama; errors
xdotool mousemove 700 500 click --repeat 6 --delay 120 5; sleep 4; look 5-kaydirma; errors
xdotool mousemove 700 500 click --repeat 9 --delay 120 4; sleep 2; xdotool click 1; sleep 14; look 6-video; errors; stop
W=20 run "https://www.youtube.com/watch?v=aqz-KE-bpKQ"; look 7-video-adresten; errors
xdotool mousemove 700 800 click --repeat 12 --delay 120 5; sleep 6; look 8-yorumlar; errors; stop
W=14 run "https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ"; look 9-gomulu; errors; stop
echo "--- sonuç"; cat "$O/sonuc.txt"
images
