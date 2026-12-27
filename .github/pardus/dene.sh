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
# Depo yarım da okunabiliyor (bir bölümü gelir, gerisi gelmez): paketin bütün bağımlılıkları bulunabiliyor mu diye bakılır
if ! apt-get install -s "$DEB" >"$O/pardus-deposu.txt" 2>&1; then
  C=$([ "${VERSION_ID%%.*}" = 23 ] && echo bookworm || echo trixie)
  say "Pardus deposuna ulaşılamadı ya da eksik ($(grep -c "Depends:" "$O/pardus-deposu.txt") bağımlılık yok), Debian $C deposu kullanılıyor"
  K="[signed-by=$S/debian.pgp]"
  printf 'deb %s http://deb.debian.org/debian %s main\ndeb %s http://deb.debian.org/debian %s-updates main\ndeb %s http://deb.debian.org/debian-security %s-security main\n' "$K" $C "$K" $C "$K" $C >/etc/apt/sources.list
  apt-get update -q >>"$O/apt.txt" 2>&1 || grep -E "^(Err|E:|W:)" "$O/apt.txt" | tail -8
fi
# Önce yalnız paket: bağımlılıkları kendisi getirmeli
if apt-get install -y -q "$DEB" >>"$O/apt.txt" 2>&1; then say "kurulum: tamam"; else say "kurulum: HATA"; tail -30 "$O/apt.txt"; exit 1; fi
dpkg -l | awk '/webkit2gtk|gstreamer|bubblewrap|libc6:|gtk-3-0/{print $2,$3}' | tee "$O/paketler.txt"
ldd /usr/bin/kizil | grep "not found" && say "eksik kütüphane var"
apt-get install -y -q --no-install-recommends xserver-xorg-core xserver-xorg-video-dummy xserver-xorg-input-evdev x11-xserver-utils openbox xdotool x11-utils imagemagick pulseaudio pulseaudio-utils ffmpeg dbus gcc libc6-dev curl openssl procps sudo desktop-file-utils xinput python3 iproute2 >>"$O/apt.txt" 2>&1 || { say "deneme araçları kurulamadı"; tail -20 "$O/apt.txt"; exit 1; }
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
as() { sudo -u okul env KIZIL_GUNLUK=1 DISPLAY=:7 HOME=/home/okul XDG_RUNTIME_DIR=/run/user/$U LANG=C.UTF-8 DBUS_SESSION_BUS_ADDRESS="$BUS" "$@"; }
as dbus-daemon --session --fork --print-address=1 >/tmp/bus </dev/null; BUS=$(head -1 /tmp/bus)
# norewinds: onsuz boş hoparlör sesi gerçek hızında tüketmiyor, video da yavaşlıyor
as pulseaudio --start --exit-idle-time=-1 >/dev/null 2>&1; sleep 1
as pactl load-module module-null-sink sink_name=k norewinds=1 >/dev/null; as pactl set-default-sink k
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
mem() { for p in $(pgrep 'kizil|WebKit'); do sed -n 's/^Pss: *//p' /proc/$p/smaps_rollup; done | awk '{s+=$1}END{printf "%d MB",s/1024}'; }
name() { xdotool getwindowname "$ID"; }
loud() { timeout 8 sudo -u okul env XDG_RUNTIME_DIR=/run/user/$U parec -d k.monitor --file-format=wav >/tmp/ses.wav 2>/dev/null; ffmpeg -hide_banner -i /tmp/ses.wav -af volumedetect -f null - 2>&1 | sed -n 's/.*max_volume: //p'; }

# Ekran görüntüleri günlükten de okunabilsin
images() { for f in "$O"/*.png; do echo "RESIM $(basename "$f" .png) $(convert "$f" -resize 960x -quality 50 jpg:- | base64 -w0)"; done; }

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
  # Araç çubuğu: adres kutusuna dokunup yazma, sonra menü
  t d 800 83; sleep 1; xdotool type "127.0.0.1:8099/a.html"; xdotool key Return; sleep 3; say "adres kutusuna dokunup yazma: '$(name)' (Deneme olmalı)"
  shot 07-menu-once; t d 1896 83; sleep 1; shot 07-menu; say "menüye dokunma: $(diffpx 07-menu-once 07-menu) nokta değişti"
  stop
fi

# Ses ve video: H.264 + AAC ve VP9 + Opus.
ffmpeg -v error -f lavfi -i testsrc=s=640x360:r=25 -f lavfi -i sine=440 -t 30 -c:v libx264 -pix_fmt yuv420p -c:a aac -y /tmp/s/v.mp4
ffmpeg -v error -f lavfi -i testsrc=s=640x360:r=25 -f lavfi -i sine=440 -t 30 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -c:a libopus -y /tmp/s/v.webm
for f in mp4 webm; do
  gst-inspect-1.0 >/dev/null 2>&1 || apt-get install -y -q --no-install-recommends gstreamer1.0-tools >>"$O/apt.txt" 2>&1
  say "$f çözme: $(as timeout 20 gst-launch-1.0 -q uridecodebin uri=file:///tmp/s/v.$f name=d d. ! queue ! videoconvert ! fakesink d. ! queue ! audioconvert ! fakesink >/tmp/gst 2>&1 && echo tamam || tail -2 /tmp/gst)"
done

# Aynı videolar sistem motorunda: adres çubuğundaki motor düğmesiyle geçilir. Üçüncüsü YouTube gibi parça parça yükler (MSE)
ffmpeg -v error -i /tmp/s/v.mp4 -c copy -movflags frag_keyframe+empty_moov+default_base_moof -y /tmp/s/f.mp4
P="const v=document.querySelector('video');onclick=()=>v.play();ondblclick=()=>v.requestFullscreen();setInterval(()=>document.title=navigator.vendor.slice(0,5)+(v.error?' HATA '+v.error.code:' t='+v.currentTime.toFixed(1)),300);"
V="<!doctype html><title>V</title><body style='background:#113;height:900px'><video style='width:1200px;display:block'"
for f in mp4 webm; do echo "$V src=v.$f></video><script>$P</script>"; done | { read -r a; read -r b; echo "$a" >/tmp/s/1.html; echo "$b" >/tmp/s/2.html; }
echo "$V></video><script>$P const m=new MediaSource;v.src=URL.createObjectURL(m);m.onsourceopen=async()=>{const d=await(await fetch('f.mp4')).arrayBuffer();m.addSourceBuffer('video/mp4; codecs=\"avc1.64001e,mp4a.40.2\"').appendBuffer(d)}</script>" >/tmp/s/3.html
# Dördüncüsü YouTube'un yaptığı gibi: H.264 görüntü ile Opus ses ayrı dosyalardan, küçük parçalarla gelir
ffmpeg -v error -i /tmp/s/v.mp4 -an -c copy -movflags frag_keyframe+empty_moov+default_base_moof -y /tmp/s/g.mp4
ffmpeg -v error -i /tmp/s/v.webm -vn -c copy -y /tmp/s/s.webm
echo "$V></video><script>$P const m=new MediaSource;v.src=URL.createObjectURL(m);m.onsourceopen=()=>{for(const [f,c] of [['g.mp4','video/mp4; codecs=\"avc1.64001e\"'],['s.webm','audio/webm; codecs=\"opus\"']]){const b=m.addSourceBuffer(c);fetch(f).then((r)=>r.arrayBuffer()).then(async(d)=>{for(let i=0;i<d.byteLength;i+=65536){b.appendBuffer(d.slice(i,i+65536));await new Promise((r)=>{b.onupdateend=r})}})}}</script>" >/tmp/s/4.html
for n in 1 2 3 4; do
  W=3 run http://127.0.0.1:8099/$n.html
  # Motor düğmesinin yeri 0.5.0 ile değişti: sağına Eklentiler yazısı geldi
  if ! name | grep -q Apple; then case $(name) in *V.0.4.*) X=1664;; *) X=1530;; esac; xdotool mousemove $X 81 click 1; sleep 5; fi
  xdotool mousemove 1600 600 click 1; sleep 3; shot 08-video$n-a; L=$(loud); shot 09-video$n-b
  D=$(diffpx 08-video$n-a 09-video$n-b)
  say "WebKit video $n (1 H.264, 2 VP9, 3 parça parça, 4 YouTube gibi): '$(name)', görüntü farkı $D, ses ${L:-yok}"
  # Video sistem motorunda ilerlemeli, görüntüsü değişmeli, sesi duyulmalı
  N=$(name); case $N in *HATA*|*t=0.0*) N= ;; *Apple*) ;; *) N= ;; esac
  [ -n "$N" ] && [ "${D%%.*}" -gt 1000 ] 2>/dev/null && [ -n "$L" ] && [ "$L" != "-91.0 dB" ] || { say "KALDI: WebKit video $n oynamadı"; BAD=1; }
  if [ $n = 3 ]; then
    [ -n "$E" ] && { t d 1896 83; sleep 2; shot 09-menu-video; t d 1500 900; sleep 1; }
    xdotool mousemove 600 500 click --repeat 2 --delay 120 1; sleep 3; shot 09-tamekran
    say "tam ekran: üst kenarın rengi $(convert "$O/09-tamekran.png" -crop 1x1+960+20 +repage -format '%[pixel:p{0,0}]' info:)"
  fi
  stop
done

# Sistem motorunda parmak: yalnız pointer olaylarını dinleyen bir kutu (PhET gibi) sürüklenir, dokunuş bir kez sayılır, sayfa kayar
if [ -n "$E" ]; then
  cat >/tmp/s/p.html <<'C'
<!doctype html><body style="margin:0;height:5000px"><div id=k style="position:absolute;left:800px;top:300px;width:200px;height:200px;background:#c00;touch-action:none"></div><script>
let d=0,c=0,x=0,h='';onpointerdown=()=>d++;onclick=()=>c++;onerror=m=>h=m;
k.onpointerdown=e=>{x=e.clientX-k.offsetLeft;k.setPointerCapture(e.pointerId)};k.onpointermove=e=>{if(k.hasPointerCapture(e.pointerId))k.style.left=e.clientX-x+'px'};
k.addEventListener('touchmove',e=>e.preventDefault(),{passive:false});
setInterval(()=>document.title=`${navigator.vendor.slice(0,5)} kutu=${k.offsetLeft} basış=${d} tık=${c} kaydı=${scrollY>100} ${h}`,300)</script>
C
  W=4 run http://127.0.0.1:8099/p.html
  t s 900 550 1300 550; sleep 2; A=$(name); t d 400 700; sleep 2; B=$(name); t s 400 900 400 300; sleep 2
  say "WebKit'te parmak: sürükleme '$A' (kutu=1200 basış=1 olmalı), dokunuş '$B' (basış=2 tık=1 olmalı), kaydırma '$(name)' (true olmalı)"; stop
fi

# (Yukarıda 127.0.0.1 için sistem motoru seçildi; burada başka ad kullanılır.)
# Okul ağı gibi: kendi sertifikası sisteme kurulu bir https sunucusu (KızılFire'da açılmalı)
openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj "/CN=Okul Deneme" -addext "basicConstraints=critical,CA:TRUE" -keyout /tmp/ca.key -out /usr/local/share/ca-certificates/okul.crt 2>/dev/null
openssl req -newkey rsa:2048 -nodes -subj "/CN=localhost" -keyout /tmp/s.key -out /tmp/s.csr 2>/dev/null
printf 'subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n' >/tmp/ext
openssl x509 -req -in /tmp/s.csr -CA /usr/local/share/ca-certificates/okul.crt -CAkey /tmp/ca.key -CAcreateserial -days 30 -extfile /tmp/ext -out /tmp/s.crt 2>/dev/null
update-ca-certificates >/dev/null 2>&1
python3 -c "import http.server,ssl,os;os.chdir('/tmp/s');s=http.server.ThreadingHTTPServer(('127.0.0.1',8443),http.server.SimpleHTTPRequestHandler);c=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);c.load_cert_chain('/tmp/s.crt','/tmp/s.key');s.socket=c.wrap_socket(s.socket,server_side=True);s.serve_forever()" >/dev/null 2>&1 &
sleep 1; W=4 run https://localhost:8443/b.html; shot 06-okul-sertifikasi
say "okul sertifikası: '$(name)', renk $(convert "$O/06-okul-sertifikasi.png" -crop 1x1+900+600 +repage -format '%[pixel:p{0,0}]' info:) (yeşil olmalı)"; stop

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
# Öğretmenin yolu: tanıtım sayfası, sonra simülasyonu başlatan düğme
if [ -n "$E" ]; then
  W=14 run "https://phet.colorado.edu/tr/simulations/forces-and-motion-basics"; shot 17-phet-tanitim; A=$(name)
  for p in "660 480" "480 560" "960 560"; do t d $p; sleep 9; [ "$(name)" != "$A" ] && break; done
  sleep 6; shot 18-phet-tanitimdan; say "PhET tanıtım sayfasından: '$A' > '$(name)' (dokunulan yer $p)"; stop
fi
# Okul ağı: şifreli DNS'in adreslerine giden paketler kaybolur. Sayfa yine de çabuk açılmalı
if ip link add bos type dummy && ip link set bos up && ip route add 1.1.1.1/32 dev bos && ip route add 1.0.0.1/32 dev bos; then
  ready() { local t=$(date +%s); c=0; while :; do shot $1; c=$(colors $1); s=$(($(date +%s) - t)); [ "$c" -ge $2 ] || [ $s -ge 40 ] && break; sleep 1; done; }
  W=0 run "https://phet.colorado.edu/sims/html/ph-scale/latest/ph-scale_tr.html"; ready 19-dns-engelli 300
  say "şifreli DNS engelliyken PhET: '$(name)', $s sn, renk $c"; stop
  W=0 run "https://www.youtube.com/"; ready 20-dns-engelli-youtube 120; say "şifreli DNS engelliyken YouTube: '$(name)', $s sn"; stop
fi
# İnternet kesik: iki motorda da Türkçe açıklama ve Yeniden dene düğmesi
ip link set "$(ip route show default | sed -n 's/.* dev \([^ ]*\).*/\1/p' | head -1)" down
W=9 run "https://www.youtube.com/watch?v=yok"; shot 21-kesik-sistem; say "internet kesikken sistem motoru: '$(name)', renk $(colors 21-kesik-sistem)"; stop
W=9 run "https://sozluk.gov.tr/"; shot 22-kesik-kizilfire; say "internet kesikken KızılFire: '$(name)', renk $(colors 22-kesik-kizilfire)"; stop
echo "--- program çıktısı"; tail -40 "$O/kizil.txt"; find /home/okul -path '*izil*' -name '*.txt' -exec tail -n 20 {} \;
echo "--- sonuç"; cat "$O/sonuc.txt"
images
exit ${BAD:-0}
