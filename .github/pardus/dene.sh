#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
# Paketi gerçek Pardus deposuyla kurar, Xorg'da açar, dokunur, YouTube ve PhET'i dener.
# Pardus kabının içinde, yetkili çalışır: dene.sh PAKET.deb ÇIKTI_KLASÖRÜ
set -uo pipefail
DEB=$1 O=$2 S=$(cd "$(dirname "$0")" && pwd)
export DEBIAN_FRONTEND=noninteractive LANG=C.UTF-8
mkdir -p "$O" /tmp/s; . /etc/os-release
say() { echo "### $*" | tee -a "$O/sonuc.txt"; }
say "$PRETTY_NAME, paket $(dpkg-deb -f "$DEB" Version)"
apt-get -o Acquire::http::Timeout=20 -o Acquire::Retries=1 update -q >"$O/apt.txt" 2>&1 || { say "Pardus deposu okunamadı"; grep -E "^(Err|E:|W:)" "$O/apt.txt" | head -8; }
# Pardus deposu her ağa açık değil. Kapalıysa aynı sürümün Debian deposu kullanılır (Pardus'un "-deb" deposu onun kopyasıdır)
if ! apt-cache show libgtk-3-0t64 libgtk-3-0 >/dev/null 2>&1; then
  C=$([ "${VERSION_ID%%.*}" = 23 ] && echo bookworm || echo trixie)
  say "Pardus deposuna ulaşılamadı, Debian $C deposu kullanılıyor"
  K="[signed-by=$S/debian.pgp]"
  printf 'deb %s http://deb.debian.org/debian %s main\ndeb %s http://deb.debian.org/debian %s-updates main\ndeb %s http://deb.debian.org/debian-security %s-security main\n' "$K" $C "$K" $C "$K" $C >/etc/apt/sources.list
  apt-get update -q >>"$O/apt.txt" 2>&1 || grep -E "^(Err|E:|W:)" "$O/apt.txt" | tail -8
fi
# Önce yalnız paket: bağımlılıkları kendisi getirmeli
if apt-get install -y -q "$DEB" >>"$O/apt.txt" 2>&1; then say "kurulum: tamam"; else say "kurulum: HATA"; tail -30 "$O/apt.txt"; exit 1; fi
dpkg -l | awk '/webkit2gtk|gstreamer|bubblewrap|libc6:|gtk-3-0/{print $2,$3}' | tee "$O/paketler.txt"
ldd /usr/bin/kizil | grep "not found" && say "eksik kütüphane var"
apt-get install -y -q --no-install-recommends xserver-xorg-core xserver-xorg-video-dummy xserver-xorg-input-evdev x11-xserver-utils openbox xdotool x11-utils imagemagick pulseaudio pulseaudio-utils ffmpeg dbus gcc libc6-dev curl procps sudo desktop-file-utils xinput python3 >>"$O/apt.txt" 2>&1 || { say "deneme araçları kurulamadı"; tail -20 "$O/apt.txt"; exit 1; }
desktop-file-validate /usr/share/applications/kizil.desktop && say "masaüstü dosyası: tamam"

# Sanal dokunmatik ekran, sanal ekran, sanal hoparlör
gcc -O1 -o /tmp/dokun "$S/dokun.c" && mkfifo /tmp/d
/tmp/dokun </tmp/d &
exec 9>/tmp/d
sleep 2
E=$(grep -A5 kizil-dokun /proc/bus/input/devices | grep -o 'event[0-9]*' | head -1); say "sanal dokunmatik: ${E:-yok}"
cat >/tmp/x.conf <<C
Section "ServerFlags"
  Option "AutoAddDevices" "false"
EndSection
Section "Device"
  Identifier "d"
  Driver "dummy"
  VideoRam 256000
EndSection
Section "Monitor"
  Identifier "m"
  HorizSync 5-1000
  VertRefresh 5-200
  Modeline "1920x1080" 148.5 1920 2008 2052 2200 1080 1084 1089 1125
EndSection
Section "Screen"
  Identifier "s"
  Device "d"
  Monitor "m"
  DefaultDepth 24
  SubSection "Display"
    Depth 24
    Modes "1920x1080"
  EndSubSection
EndSection
C
[ -n "$E" ] && cat >>/tmp/x.conf <<C
Section "InputDevice"
  Identifier "t"
  Driver "evdev"
  Option "Device" "/dev/input/$E"
EndSection
Section "ServerLayout"
  Identifier "l"
  Screen "s"
  InputDevice "t" "SendCoreEvents"
EndSection
C
Xorg :7 -config /tmp/x.conf -noreset -logfile "$O/xorg.txt" >/dev/null 2>&1 &
export DISPLAY=:7; sleep 4; xdpyinfo | grep dimensions || { say "Xorg açılmadı"; tail -30 "$O/xorg.txt"; exit 1; }
xinput list
useradd -m -s /bin/bash okul; usermod -aG audio,video okul; xhost + >/dev/null
U=$(id -u okul); mkdir -p /run/user/$U; chown okul /run/user/$U; chmod 700 /run/user/$U
BUS=
as() { sudo -u okul env DISPLAY=:7 HOME=/home/okul XDG_RUNTIME_DIR=/run/user/$U LANG=C.UTF-8 DBUS_SESSION_BUS_ADDRESS="$BUS" "$@"; }
as dbus-daemon --session --fork --print-address=1 >/tmp/bus </dev/null; BUS=$(head -1 /tmp/bus)
as pulseaudio --start --exit-idle-time=-1 >/dev/null 2>&1; sleep 1
as pactl load-module module-null-sink sink_name=k >/dev/null; as pactl set-default-sink k
as openbox >/dev/null 2>&1 &
sleep 1

shot() { import -window root "$O/$1.png" 2>/dev/null; }
# Kaç ayrı renk var: boş ekranı ayırt eder
colors() { convert "$O/$1.png" -crop 1920x900+0+150 +repage -format %k info:; }
# İki görüntüde değişen nokta sayısı
diffpx() { compare -metric AE -fuzz 5% "$O/$1.png" "$O/$2.png" null: 2>&1 | cut -d' ' -f1; }
t() { echo "$*" >&9; }
place() { xdotool windowsize "$ID" 1920 1080 windowmove "$ID" 0 0; sleep 2; }
run() { as /usr/bin/kizil "$@" >>"$O/kizil.txt" 2>&1 & sleep 3; ID=$(xdotool search --onlyvisible --class kizil | head -1); [ -n "$ID" ] && place; sleep "${W:-6}"; }
stop() { pkill -x kizil; sleep 2; pkill -9 -x kizil; sleep 1; }
mem() { ps -eo rss,comm | awk '/kizil|WebKit/{s+=$1}END{printf "%d MB",s/1024}'; }
name() { xdotool getwindowname "$ID"; }
loud() { timeout 8 sudo -u okul env XDG_RUNTIME_DIR=/run/user/$U parec -d k.monitor --file-format=wav >/tmp/ses.wav 2>/dev/null; ffmpeg -hide_banner -i /tmp/ses.wav -af volumedetect -f null - 2>&1 | sed -n 's/.*max_volume: //p'; }

T0=$(date +%s%N); as /usr/bin/kizil >>"$O/kizil.txt" 2>&1 &
ID=
for _ in $(seq 100); do ID=$(xdotool search --onlyvisible --class kizil 2>/dev/null | head -1); [ -n "$ID" ] && break; sleep 0.1; done
[ -n "$ID" ] && say "pencere: açıldı ($(( ($(date +%s%N)-T0)/1000000 )) ms)" || { say "pencere: AÇILMADI"; cat "$O/kizil.txt"; exit 1; }
sleep 6; place; shot 01-ilk; say "ilk ekran: $(colors 01-ilk) renk, bellek $(mem)"
stop

# KızılFire'da uzun bir sayfa: kaydırma, basılı tutma, bağlantı
{ echo '<!doctype html><meta charset=utf-8><title>Deneme</title><body style="font-size:30px"><a href="/b.html" style="display:block;background:#fc8;padding:40px">Bağlantı</a>'; for i in $(seq 150); do echo "<p>Satır $i</p>"; done; } >/tmp/s/a.html
echo '<!doctype html><title>B</title><body style="background:#080;height:900px">' >/tmp/s/b.html
(cd /tmp/s && python3 -m http.server 8099 >/dev/null 2>&1 &)
if [ -n "$E" ]; then
  run http://127.0.0.1:8099/a.html; shot 02-sayfa
  t s 900 900 900 300; sleep 2; shot 03-kaydirma; say "parmakla kaydırma: $(diffpx 02-sayfa 03-kaydirma) nokta değişti"
  t b 900 600 900; sleep 2; shot 04-basili; say "basılı tutma: $(diffpx 03-kaydirma 04-basili) nokta değişti"
  t d 300 900; sleep 1; t s 900 300 900 1000; t s 900 300 900 1000; sleep 1; t d 600 170; sleep 2; shot 05-baglanti
  say "bağlantıya dokunma: renk $(convert "$O/05-baglanti.png" -crop 1x1+900+600 +repage -format '%[pixel:p{0,0}]' info:) (yeşil olmalı)"
  stop
fi

# Ses ve video: H.264 + AAC ve VP9 + Opus.
ffmpeg -v error -f lavfi -i testsrc=s=640x360:r=25 -f lavfi -i sine=440 -t 30 -c:v libx264 -pix_fmt yuv420p -c:a aac -y /tmp/s/v.mp4
ffmpeg -v error -f lavfi -i testsrc=s=640x360:r=25 -f lavfi -i sine=440 -t 30 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -c:a libopus -y /tmp/s/v.webm
for f in mp4 webm; do
  gst-inspect-1.0 >/dev/null 2>&1 || apt-get install -y -q --no-install-recommends gstreamer1.0-tools >>"$O/apt.txt" 2>&1
  say "$f çözme: $(as timeout 20 gst-launch-1.0 -q uridecodebin uri=file:///tmp/s/v.$f name=d d. ! queue ! videoconvert ! fakesink d. ! queue ! audioconvert ! fakesink >/tmp/gst 2>&1 && echo tamam || tail -2 /tmp/gst)"
done

# Gerçek siteler
for u in https://www.youtube.com https://phet.colorado.edu https://api.github.com; do say "$u: $(curl -s -o /dev/null -m 15 -w '%{http_code}' $u)"; done
W=25 run "https://www.youtube.com/watch?v=aqz-KE-bpKQ"; shot 10-youtube
L=$(loud); shot 11-youtube
say "YouTube: '$(name)', görüntü farkı $(diffpx 10-youtube 11-youtube), ses ${L:-yok}, bellek $(mem), işlemci $(ps -eo pcpu,comm | awk '/kizil|WebKit/{s+=$1}END{print s}')%"
if [ -n "$E" ]; then t d 600 500; sleep 6; shot 12-youtube-dokunma; L=$(loud); shot 13-youtube; say "YouTube, dokunduktan sonra: görüntü farkı $(diffpx 12-youtube-dokunma 13-youtube), ses ${L:-yok}"; fi
stop
W=30 run "https://phet.colorado.edu/sims/html/forces-and-motion-basics/latest/forces-and-motion-basics_tr.html"; shot 14-phet
if [ -n "$E" ]; then t d 560 560; else xdotool mousemove 560 560 click 1; fi
sleep 5; shot 15-phet
say "PhET: '$(name)', renk $(colors 14-phet), dokunma farkı $(diffpx 14-phet 15-phet), bellek $(mem)"
stop
W=20 run "https://phet.colorado.edu/tr/simulations/browse"; shot 16-phet-liste; say "PhET listesi: '$(name)', renk $(colors 16-phet-liste)"; stop
echo "--- program çıktısı"; tail -40 "$O/kizil.txt"; find /home/okul -path '*izil*' -name '*.txt' -exec tail -20 {} +
echo "--- sonuç"; cat "$O/sonuc.txt"
# Ekran görüntüleri günlükten de okunabilsin
for f in "$O"/*.png; do echo "RESIM $(basename "$f" .png) $(convert "$f" -resize 960x -quality 50 jpg:- | base64 -w0)"; done
