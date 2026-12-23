#!/bin/bash
# Geçici ölçüm: Pardus 23'te WebKit sesi neden yarı hızda
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
(cd /tmp/s && python3 -m http.server 8099 >/dev/null 2>&1 &)
apt-get install -y -q --no-install-recommends gstreamer1.0-alsa gstreamer1.0-pipewire libasound2-plugins alsa-utils epiphany-browser >>"$O/apt.txt" 2>&1
ffmpeg -v error -f lavfi -i sine=440 -t 60 -ar 44100 -c:a aac -y /tmp/s/s44.m4a
ffmpeg -v error -f lavfi -i sine=440 -t 60 -ar 48000 -c:a aac -y /tmp/s/s48.m4a
for r in 44 48; do echo "<!doctype html><title>V</title><body style='background:#113;height:900px'><audio src=s$r.m4a></audio><script>const v=document.querySelector('audio');let t0=0,a=0;onclick=()=>v.play();v.onplaying=()=>{if(!t0){t0=performance.now();a=v.currentTime}};setInterval(()=>document.title=navigator.vendor.slice(0,5)+' oran='+(t0?((v.currentTime-a)*1000/(performance.now()-t0)).toFixed(2):'-'),300)</script>" >/tmp/s/$r.html; done
go() { local r=$1; shift; as env "$@" /usr/bin/kizil http://127.0.0.1:8099/$r.html >>"$O/kizil.txt" 2>&1 & sleep 4; ID=$(xdotool search --onlyvisible --class kizil | head -1); place; sleep 2; name | grep -q Apple || { xdotool mousemove 1779 81 click 1; sleep 4; }; xdotool mousemove 1600 700 click 1; sleep 10; say "$r [$*]: $(name)"; as pactl list sink-inputs | grep -E "Driver|Sample Spec|Latency|application.process.binary" | tr -s '\t\n' ' '; echo; stop; }
as /usr/bin/kizil >/dev/null 2>&1 & sleep 8; stop
go 44 A=1; go 48 A=1
go 44 WEBKIT_FORCE_SANDBOX=0
go 44 GST_PLUGIN_FEATURE_RANK=pulsesink:NONE,pipewiresink:NONE,alsasink:MAX
go 44 PULSE_LATENCY_MSEC=200
go 44 PULSE_SHM=0
as pactl load-module module-null-sink sink_name=k3 norewinds=1 rate=48000 >/dev/null; as pactl set-default-sink k3; go 48 A=48k-sink
as pactl load-module module-null-sink sink_name=k4 >/dev/null; as pactl set-default-sink k4; go 44 A=eski
as env GST_DEBUG=pulse*:4,baseaudiosink:4,audiobasesink:5 /usr/bin/kizil http://127.0.0.1:8099/44.html >/tmp/g.txt 2>&1 & sleep 6; ID=$(xdotool search --onlyvisible --class kizil | head -1); place; xdotool mousemove 1600 700 click 1; sleep 6; stop
grep -iE "discont|align|resync|skew|drift|latency|buffer.time|underflow" /tmp/g.txt | cut -c1-240 | head -40
