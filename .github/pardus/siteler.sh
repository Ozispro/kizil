#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Gündelik siteleri yeni paketle ve yayındaki sürümle yan yana açar: yeni sürüm bir siteyi bozmuş mu?
# dene.sh gibi çalışır: PARCA=0|1 siteler.sh PAKET.deb ÇIKTI_KLASÖRÜ
# LISTE="a.com b.com" verilirse yalnız bu siteler, üçer kez, iki sürümle sırayla (aynı anda değil) açılır
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
apt-get install -y -q --no-install-recommends xvfb >>"$O/apt.txt" 2>&1
V=$(curl -sI https://github.com/Ozispro/kizil/releases/latest | tr -d '\r' | sed -n 's|^location: .*/tag/v||Ip')
curl -sfL -o /tmp/eski.deb "https://github.com/Ozispro/kizil/releases/download/v$V/Kizil-V.$V-Pardus.deb" && dpkg -x /tmp/eski.deb /tmp/eski; say "yayındaki sürüm: $V"
Xvfb :8 -screen 0 1920x1080x24 >/dev/null 2>&1 & sleep 1
mkdir -p /home/okul/eski; chown okul /home/okul/eski
old() { sudo -u okul env KIZIL_GUNLUK=1 DISPLAY=:8 HOME=/home/okul/eski XDG_RUNTIME_DIR=/run/user/$U LANG=C.UTF-8 DBUS_SESSION_BUS_ADDRESS="$BUS" "$@"; }
old openbox >/dev/null 2>&1 &
as /usr/bin/kizil >/dev/null 2>&1 & old /tmp/eski/usr/bin/kizil >/dev/null 2>&1 & sleep 10; stop
wheel() { for d in 7 8; do DISPLAY=:$d xdotool mousemove 960 700 click --repeat 9 --delay 60 5; done; }
both() { for d in 7 8; do DISPLAY=:$d import -window root "/tmp/$1-$d.png"; done; }
# Ortak sayfalar bir kez sayılır; yeni sürümün sayfaları ayrı süreçlerdedir (kizil-kutu)
rss() { for p in $(pgrep -f "^$1"); do sed -n 's/^Pss: *//p' /proc/$p/smaps_rollup; done | awk '{s+=$1}END{printf "%d MB", s/1024}'; }

wide() { local d; for d in 7 8; do I=$(DISPLAY=:$d xdotool search --onlyvisible --class kizil | head -1); [ -n "$I" ] && DISPLAY=:$d xdotool windowsize "$I" 1920 1080 windowmove "$I" 0 0; done; }
if [ -n "$LISTE" ]; then
  for t in 1 2 3; do for s in $LISTE; do
    for d in $([ $((t % 2)) = 1 ] && echo 7 8 || echo 8 7); do
      if [ $d = 7 ]; then as env KIZIL_GUNLUK=2 /usr/bin/kizil "https://$s/" >/tmp/$d.txt 2>&1 & else old /tmp/eski/usr/bin/kizil "https://$s/" >/tmp/$d.txt 2>&1 & fi
      sleep 4; wide; sleep 16; DISPLAY=:$d import -window root "/tmp/a-$d.png"; stop
      say "$s $t $([ $d = 7 ] && echo yeni || echo eski): $(grep -acE '^(betik|modül|alınamadı)' /tmp/$d.txt) satır"
      # Hatalar, bozulan kod parçasıyla birlikte
      awk '/^(betik|modül|alınamadı|okunamadı|motor değişiyor|uzun iş|ağır betik|bütün işler)/{if(r)print r; r=$0; n=0; next} /^ /{if(r&&n++<4){sub(/^ +/,""); r=r" | "$0} next} {if(r)print r; r=""} END{if(r)print r}' /tmp/$d.txt | cut -c1-700 | sort | uniq -c | sort -rn >/tmp/satir.txt
      grep -av ' alınamadı' /tmp/satir.txt | head -24; grep -a ' alınamadı' /tmp/satir.txt | head -4
    done
    # Yeni sürümün son kutu düzeni: bozuk duran bir parça nereden geliyor?
    [ $t = 1 ] && awk '/^kutular:/{n=0; next} /^kutu /{l[n++]=$0} END{for(i=0;i<n;i++)print l[i]}' /tmp/7.txt | cut -c1-220
    convert /tmp/a-7.png /tmp/a-8.png +append -resize 1920x -quality 55 "$O/$s-$t.jpg"
  done; done
  echo "--- sonuç"; cat "$O/sonuc.txt"
  for f in "$O"/*.jpg; do echo "RESIM $(basename "$f" .jpg) $(base64 -w0 "$f")"; done
  exit
fi

n=0
for u in https://tr.wikipedia.org/wiki/Fotosentez https://www.meb.gov.tr/ https://www.eba.gov.tr/ https://sozluk.gov.tr/ 'https://duckduckgo.com/?q=fen+deneyleri' https://www.trthaber.com/ https://www.hurriyet.com.tr/ https://www.ntv.com.tr/ \
  https://tubitak.gov.tr/ https://bilimgenc.tubitak.gov.tr/ https://www.osym.gov.tr/ https://github.com/Ozispro/kizil https://eksisozluk.com/ https://www.mynet.com/ https://tr.khanacademy.org/ https://www.morpakampus.com/ \
  https://www.mgm.gov.tr/ https://www.bbc.com/turkce https://www.sabah.com.tr/ https://ogmmateryal.eba.gov.tr/ https://eodev.com/ https://pardus.org.tr/ https://evrimagaci.org/ https://phet.colorado.edu/tr/; do
  [ $((n++ % 2)) = "${PARCA:-0}" ] || continue
  k=$(sed -E 's,https?://(www\.)?,,; s,[^a-zA-Z0-9]+,-,g; s,-$,,' <<<"$u" | cut -c1-32)
  : >/tmp/yeni.txt; : >/tmp/eski.txt
  as /usr/bin/kizil "$u" >/tmp/yeni.txt 2>&1 & old /tmp/eski/usr/bin/kizil "$u" >/tmp/eski.txt 2>&1 & sleep 4
  wide
  sleep 11; both a; ID=$(xdotool search --onlyvisible --class kizil | head -1)
  say "$k: '$(name)', bellek yeni $(rss /usr/bin/kizil), eski $(rss /tmp/eski/usr/bin/kizil)"
  wheel; sleep 3; both b; stop
  # Üstte sayfanın başı, altta kaydırılmış hâli; solda yeni, sağda eski sürüm
  convert \( /tmp/a-7.png /tmp/a-8.png +append \) \( /tmp/b-7.png /tmp/b-8.png +append \) -append -resize 1920x -quality 55 "$O/$k.jpg"
  grep -aE "^(betik|modül|alınamadı|motor değişiyor|uzun iş)" /tmp/yeni.txt | cut -c1-260 | sort | uniq -c | sort -rn | head -6
done
echo "--- sonuç"; cat "$O/sonuc.txt"
for f in "$O"/*.jpg; do echo "RESIM $(basename "$f" .jpg) $(base64 -w0 "$f")"; done
