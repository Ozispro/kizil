#!/bin/bash
# Geçici ölçüm: Pardus 23'te video neden yavaş ilerliyor
D=$(cd "$(dirname "$0")" && pwd)
source <(sed '/^T0=/,$d' "$D/dene.sh")
(cd /tmp/s && python3 -m http.server 8099 >/dev/null 2>&1 &)
ffmpeg -v error -f lavfi -i testsrc=s=640x360:r=25 -f lavfi -i sine=440 -t 60 -c:v libx264 -pix_fmt yuv420p -c:a aac -y /tmp/s/v.mp4
ffmpeg -v error -i /tmp/s/v.mp4 -an -c copy -y /tmp/s/n.mp4
ffmpeg -v error -i /tmp/s/v.mp4 -vn -c copy -y /tmp/s/s.m4a
page() { echo "<!doctype html><title>V</title><body style='background:#113;height:900px'><$2 style='width:${3:-1200}px;display:block' src=$1></$2><script>const v=document.querySelector('$2');let t0=0,a=0;onclick=()=>v.play();v.onplaying=()=>{if(!t0){t0=performance.now();a=v.currentTime}};setInterval(()=>document.title=navigator.vendor.slice(0,5)+' oran='+(t0?((v.currentTime-a)*1000/(performance.now()-t0)).toFixed(2):'-')+' kare='+(v.getVideoPlaybackQuality?.().totalVideoFrames??'')+'/'+(v.getVideoPlaybackQuality?.().droppedVideoFrames??''),300)</script>" >/tmp/s/$4.html; }
page v.mp4 video 1200 t1; page n.mp4 video 1200 t2; page s.m4a audio 600 t3; page v.mp4 video 300 t4
X=()
runx() { as env "${X[@]}" /usr/bin/kizil "$1" >>"$O/kizil.txt" 2>&1 & sleep 3; ID=$(xdotool search --onlyvisible --class kizil | head -1); place; sleep 2; }
go() { runx http://127.0.0.1:8099/$1.html; name | grep -q Apple || { xdotool mousemove 1779 81 click 1; sleep 4; }; xdotool mousemove 1600 700 click 1; sleep 12; say "$1 [${X[*]}] $(name) $(ps -eo pcpu,comm | awk '/WebKit|kizil|pulse|Xorg/{printf "%s=%s ",$2,$1}')"; stop; }
nproc; for i in 1 2 3 4; do go t$i; done
X=(WEBKIT_DISABLE_DMABUF_RENDERER=1); go t1
X=(WEBKIT_DISABLE_COMPOSITING_MODE=1); go t1
X=(GST_DEBUG=2); go t1; grep -iE "WARN|ERROR" "$O/kizil.txt" | sort | uniq -c | sort -rn | cut -c1-260 | head -15
apt-get install -y -q --no-install-recommends gstreamer1.0-tools >/dev/null 2>&1
S0=$(date +%s%N); as timeout 30 gst-launch-1.0 -q filesrc location=/tmp/s/s.m4a ! decodebin ! audioconvert ! audioresample ! autoaudiosink num-buffers=0 >/dev/null 2>&1; say "gst 60 sn'lik ses, en çok 30 sn'de: $(( ($(date +%s%N)-S0)/1000000 )) ms"
as pactl list sink-inputs | head -30; as pactl info | head -20
