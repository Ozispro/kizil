#!/bin/bash
# Geçici ölçüm: Pardus 23'te ses saati (sanal hoparlör mü, WebKit mi)
D=$(cd "$(dirname "$0")" && pwd)
source <(sed '/^T0=/,$d' "$D/dene.sh")
(cd /tmp/s && python3 -m http.server 8099 >/dev/null 2>&1 &)
apt-get install -y -q --no-install-recommends gstreamer1.0-tools alsa-utils >>"$O/apt.txt" 2>&1
ffmpeg -v error -f lavfi -i sine=440 -t 60 -c:a aac -y /tmp/s/s.m4a
ffmpeg -v error -f lavfi -i sine=440 -t 10 -ar 44100 -ac 2 -y /tmp/s/k.wav; chmod -R a+rX /tmp/s
echo "<!doctype html><title>V</title><body style='background:#113;height:900px'><audio src=s.m4a></audio><script>const v=document.querySelector('audio');let t0=0,a=0;onclick=()=>v.play();v.onplaying=()=>{if(!t0){t0=performance.now();a=v.currentTime}};setInterval(()=>document.title=navigator.vendor.slice(0,5)+' oran='+(t0?((v.currentTime-a)*1000/(performance.now()-t0)).toFixed(2):'-'),300)</script>" >/tmp/s/t.html
ms() { S0=$(date +%s%N); "$@" >/tmp/ms 2>&1; echo $(( ($(date +%s%N)-S0)/1000000 )); }
go() { as env $2 /usr/bin/kizil http://127.0.0.1:8099/t.html >>"$O/kizil.txt" 2>&1 & sleep 3; ID=$(xdotool search --onlyvisible --class kizil | head -1); place; sleep 2; name | grep -q Apple || { xdotool mousemove 1779 81 click 1; sleep 4; }; xdotool mousemove 1600 700 click 1; sleep 12; say "$1: WebKit $(name)"; stop; }
all() {
  say "$1: 10 sn'lik ses paplay $(ms as timeout 40 paplay /tmp/s/k.wav) ms, gst $(ms as timeout 40 gst-launch-1.0 -q filesrc location=/tmp/s/k.wav ! wavparse ! audioconvert ! pulsesink) ms"
  go "$1"
}
all "boş hoparlör"
as pactl load-module module-null-sink sink_name=k2 norewinds=1 >/dev/null && { as pactl set-default-sink k2; all "boş hoparlör, norewinds"; }
aplay -l
C=$(grep -oE '^ *[0-9]+ \[(Dummy|Loopback)' /proc/asound/cards | head -1 | grep -oE '[0-9]+' | head -1)
if [ -n "$C" ]; then chmod a+rw /dev/snd/*; as pactl load-module module-alsa-sink device=hw:$C,0 sink_name=kart && { as pactl set-default-sink kart; all "ses kartı (çekirdek)"; }; else say "çekirdek ses kartı yok"; fi
