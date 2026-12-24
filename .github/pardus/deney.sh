#!/bin/bash
# Geçici ölçüm: Pardus 23'te WebKit'te parmakla sürükleme
source <(sed '/^T0=/,$d' "$(dirname "$0")/dene.sh")
(cd /tmp/s && python3 -m http.server 8099 >/dev/null 2>&1 &)
dpkg -l | awk '/libgtk-3-0|xserver-xorg-core|libwebkit2gtk/{print $2,$3}'
L="let n={},s='',z=0;const w=()=>document.title=navigator.vendor.slice(0,5)+' '+JSON.stringify(n).replace(/[\"{}]/g,'')+' y='+Math.round(scrollY)+' '+s;for(const e of ['pointerdown','pointermove','pointerup','pointercancel','touchstart','touchmove','touchend','touchcancel','mousedown','mousemove','mouseup'])addEventListener(e,x=>{const k=e.replace('pointer','p').replace('touch','t').replace('mouse','m');n[k]=(n[k]||0)+1;if(e=='pointermove'||e=='touchmove')z=Math.round(x.clientX||x.touches[0].clientX);s='x'+z;w()},{passive:false,capture:true});setInterval(w,300)"
{ echo "<!doctype html><title>a</title><body style='background:#cde;font-size:30px'><script>$L</script>"; for i in $(seq 150); do echo "<p>Satır $i</p>"; done; } >/tmp/s/p1.html
echo "<!doctype html><title>b</title><body style='background:#cde;height:900px;touch-action:none'><script>$L;addEventListener('touchstart',e=>e.preventDefault(),{passive:false});addEventListener('touchmove',e=>e.preventDefault(),{passive:false})</script>" >/tmp/s/p2.html
as /usr/bin/kizil >/dev/null 2>&1 & sleep 8; stop
go() { X=(); [ -n "${2:-}" ] && X=("$2"); as env "${X[@]}" /usr/bin/kizil http://127.0.0.1:8099/$1.html >>"$O/kizil.txt" 2>&1 & sleep 4; ID=$(xdotool search --onlyvisible --class kizil | head -1); place; name | grep -q Apple || { xdotool mousemove $PX 81 click 1; sleep 4; }
  say "$1 [${2:-}] önce: $(name)"; t s 900 800 900 300; sleep 2; say "   parmakla sürükleme: $(name)"; t s 900 800 1200 500; sleep 2; say "   ikinci: $(name)"
  xdotool mousemove 900 800 mousedown 1; for i in $(seq 10); do xdotool mousemove $((900+i*20)) $((800-i*20)); sleep 0.03; done; xdotool mouseup 1; sleep 1; say "   fareyle: $(name)"; stop; }
PX=1779; [ "$(dpkg-query -W -f '${Version}' kizil)" = 0.4.1 ] || PX=1690
go p1; go p2; go p2 GTK_TEST_TOUCHSCREEN_POLICY=always; go p1 WEBKIT_DISABLE_COMPOSITING_MODE=1; go p2 GDK_CORE_DEVICE_EVENTS=1
xinput list-props "$(xinput list --id-only kizil-dokun 2>/dev/null || echo 2)" | head -20
shot son; images
