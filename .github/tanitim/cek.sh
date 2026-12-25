#!/bin/bash
# Tanıtım videosu için ekran kaydı (geçici). cek.sh ÇIKTI sahne...
O=$1; shift; mkdir -p "$O" ~/.config/openbox
cat > ~/.config/openbox/rc.xml <<'C'
<openbox_config xmlns="http://openbox.org/3.4/rc"><applications><application class="*"><decor>no</decor></application></applications></openbox_config>
C
D=${EKRAN:-7}; Xvfb :$D -screen 0 1600x900x24 >/dev/null 2>&1 & X=$!
export DISPLAY=:$D KIZIL_GUNLUK=1; sleep 2; openbox >/dev/null 2>&1 & sleep 1
MX=1300 MY=700
ac() { kizil "$1" >>"$O/$S.txt" 2>&1 & K=$!; I=; for _ in $(seq 60); do I=$(xdotool search --onlyvisible --class kizil 2>/dev/null|head -1); [ -n "$I" ] && break; sleep .25; done; xdotool windowsize $I 1600 900 windowmove $I 0 0; }
kapa() { kill $K; wait $K 2>/dev/null; sleep 1; }
# Fare yumuşak gider
git_() { local n=${3:-28} a=(); for i in $(seq $n); do a+=($(awk -v i=$i -v n=$n -v a=$MX -v b=$MY -v c=$1 -v d=$2 'BEGIN{t=i/n;t=t*t*(3-2*t);printf "mousemove %d %d sleep 0.012",a+(c-a)*t,b+(d-b)*t}')); done; xdotool "${a[@]}"; MX=$1 MY=$2; }
bas() { git_ $1 $2; sleep .15; xdotool click 1; }
surukle() { git_ $1 $2; xdotool mousedown 1; sleep .1; git_ $3 $4 ${5:-50}; xdotool mouseup 1; }
kaydir() { xdotool click --repeat $1 --delay ${2:-110} ${3:-5}; }
kayit() { ffmpeg -v error -y -f x11grab -framerate 60 -video_size 1600x900 -i :$D -c:v libx264 -preset ultrafast -crf 16 -pix_fmt yuv420p "$O/$S.mkv" </dev/null & F=$!; sleep .6; }
dur() { sleep ${1:-.5}; kill -INT $F; wait $F; }
P=https://phet.colorado.edu/sims/html
S=isinma; xdotool mousemove $MX $MY; ac ""; sleep 8; kapa
set +e; YER=$(find ~ -maxdepth 4 -iname "*kizil*" -type d | grep -v "/kizil/" | head -1); rm -rf /tmp/yer$D; cp -a "$YER" /tmp/yer$D
for S in "$@"; do rm -rf "$YER"; cp -a /tmp/yer$D "$YER"; MX=1300 MY=700; xdotool mousemove $MX $MY; case $S in
 baslangic) ac ""; sleep 5; kayit; bas 600 63; xdotool type --delay 55 "tr.wikipedia.org/wiki/Kapadokya"; sleep .4; xdotool key Return; git_ 1000 560; sleep 4; kaydir 26; sleep 1; kaydir 14; dur 1;;
 maddenin) ac "$P/states-of-matter/latest/states-of-matter_all.html?locale=tr"; sleep 11; kayit; bas 496 480; sleep 2.5; bas 1266 422; sleep 2.5; bas 1266 485; sleep 2; surukle 816 758 816 730 30; import -window root "$O/$S.png"; dur 5;;
 molekul) ac "$P/molecule-shapes/latest/molecule-shapes_all.html?locale=tr"; sleep 13; kayit; bas 560 480; sleep 2; for _ in 1 2 3; do bas 1293 158; sleep .5; done; surukle 700 420 1000 560; surukle 1000 560 640 400; surukle 640 400 900 600; import -window root "$O/$S.png"; dur 1;;
 kaykay) ac "$P/energy-skate-park-basics/latest/energy-skate-park-basics_all.html?locale=tr"; sleep 11; kayit; bas 500 480; sleep 2.5; surukle 1060 663 535 330 45; import -window root "$O/$S.png"; dur 6;;
 sozluk) ac https://sozluk.gov.tr/; sleep 8; bas 1550 612; bas 285 640; sleep .6; kayit; bas 750 600; xdotool type --delay 90 "kızıl"; sleep .4; xdotool key Return; sleep 3; kaydir 5; dur 2;;
 github) ac https://github.com/Ozispro/kizil/releases/tag/v0.4.7; sleep 9; kayit; git_ 900 560; sleep .6; kaydir 45 140; dur 1;;
 arapca) ac https://ar.wikipedia.org/wiki/إسطنبول; sleep 9; kayit; git_ 900 560; sleep .6; kaydir 45 140; dur 1;;
 pardus) ac https://pardus.org.tr/; sleep 22; kayit; git_ 1540 560; sleep 1; kaydir 45 170; dur 1;;
 evrim) ac https://evrimagaci.org/; sleep 11; kayit; git_ 900 560; kaydir 30; dur 1;;
 satranc) ac https://lichess.org/training; sleep 12; kayit; git_ 1000 500; dur 6;;
 harita) ac "https://www.openstreetmap.org/#map=13/41.0256/28.9850"; sleep 14; bas 324 212; sleep 1; kayit; surukle 1000 600 640 400 60; sleep 1; surukle 700 380 1000 560 60; sleep 1; bas 1580 168; sleep 2.5; git_ 1300 500; dur 1.5;;
 bilim) ac https://bilimgenc.tubitak.gov.tr/; sleep 14; kayit; git_ 1500 560; sleep .6; kaydir 45 140; dur 1;;
 akici) ac kizil:kilavuz; sleep 5; kapa; ac ""; sleep 5; kayit; bas 1577 63; sleep 1.2; bas 1390 424; sleep 1; import -window root "$O/$S.png"; git_ 1390 470; dur 2;;
esac; import -window root "$O/$S-son.png"; kapa; pgrep -f WebKitWebProcess >/dev/null && echo "$S: WebKit" ; done
kill $X
