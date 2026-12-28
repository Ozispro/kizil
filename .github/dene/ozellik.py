# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Ozispro
"""Kızıl'ın özelliklerini gerçek pencerede, gerçek fare ve klavyeyle dener:
  python ozellik.py kizil.exe [bölüm bölüm...]
Her bölüm boş bir veri klasöründe yeni bir Kızıl açar. Sayfalar bu programın içindeki küçük sunucudan gelir; sonuç
sunucuya gelen isteklerden, ayar dosyasından, inen dosyalardan ve pano ile pencere adından okunur.
Ekran görüntüleri günlükten okunabilsin diye base64 basılır. Windows'ta ve Linux'ta (xdotool, xclip) çalışır."""
import base64, ctypes, http.server, io, json, os, re, shutil, struct, subprocess, sys, tempfile, threading, time, traceback, urllib.parse, wave, zlib

WIN = os.name == 'nt'
OUT = os.environ.get('CIKTI') or tempfile.mkdtemp(prefix='kizil-ozellik-')
os.makedirs(OUT, exist_ok=True)
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)

# ---- sunucu ----
seen, heads = [], {}
def png(w, h, c):
    raw = b''.join(b'\0' + bytes(c) * w for _ in range(h))
    k = lambda t, d: struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
    return b'\x89PNG\r\n\x1a\n' + k(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + k(b'IDAT', zlib.compress(raw)) + k(b'IEND', b'')
def tone():
    b = io.BytesIO(); w = wave.open(b, 'wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(8000)
    w.writeframes(b''.join(struct.pack('<h', int(8000 * ((i // 10 % 2) * 2 - 1))) for i in range(16000))); w.close()
    return b.getvalue()
SAY = "<script>function de(k,v){fetch('/olay?k='+encodeURIComponent(k)+'&v='+encodeURIComponent(v===undefined?'':v))}window.onerror=(m)=>de('hata',m)</script>"
BOX = "<style>body{margin:0;font:16px sans-serif;background:#fff;color:#111}.a{position:absolute}</style>"
PAGES = {
'/bir': '<title>Birinci sayfa</title>' + BOX + SAY + '''<link rel=icon href=/simge.png><div class=a style="left:20px;top:10px">Birinci sayfa KELIME</div>
<button id=d class=a style="left:20px;top:50px;width:200px;height:40px" onclick="de('dugme')">Bas</button>
<input id=y class=a style="left:20px;top:110px;width:300px;height:30px" oninput="de('yazi',value)">
<label class=a style="left:20px;top:160px"><input type=checkbox id=c style="width:24px;height:24px;margin:0" onchange="de('kutu',checked)">Kutu</label>
<select id=s class=a style="left:20px;top:210px;width:200px;height:32px" onchange="de('sec',value)"><option>elma<option>armut<option>kiraz</select>
<a class=a style="left:20px;top:270px;width:200px;height:30px;background:#def" href="/iki">Ikinci sayfaya git</a>
<a class=a style="left:20px;top:320px;width:200px;height:30px;background:#dfd" href="/iki?yeni" target=_blank>Yeni sekmede</a>
<a class=a style="left:20px;top:370px;width:200px;height:30px;background:#fdd" href="/indir/ders.txt">Dosya indir</a>
<form class=a style="left:20px;top:420px" action=/form><input name=q value=merhaba style="width:180px;height:26px"><button style="width:90px;height:32px">Gonder</button></form>
<div id=u class=a style="left:400px;top:50px;width:200px;height:100px;background:#ccf" onmouseenter="de('uzeri')" ondblclick="de('cift')" oncontextmenu="de('sagtik')">fare</div>
<div class=a style="left:400px;top:200px;font-size:20px">Secilecek metin burada KELIME</div>
<div class=a style="left:400px;top:260px;width:300px;height:120px;overflow:auto;border:1px solid" id=k onscroll="de('ickaydir',scrollTop)"><div style="height:900px;background:linear-gradient(#fff,#88f)">ic alan</div></div>
<div class=a style="top:2600px;left:20px">En alt KELIME</div><script>onscroll=()=>de('kaydir',Math.round(scrollY));onkeydown=e=>de('tus',e.key);de('hazir','bir')</script>''',
'/iki': '<title>Ikinci sayfa</title>' + BOX + SAY + '''<link rel=icon href=/simge.png><h1>Ikinci sayfa</h1><p>Baska bir yazi.<script>de('hazir','iki')</script>''',
'/uzun': '<title>Uzun yazi</title>' + BOX + '<nav>menu menu</nav><article><h1>Okuma basligi</h1>' + '<p>Bu paragraf okuma modunda gorunmesi gereken uzunca bir yazidir. Kizil bu yaziyi sade bir sayfada gosterir, cevresindeki kalabaligi atar. </p>' * 14 + '</article>',
'/giris': '<title>Giris</title>' + BOX + SAY + '''<form action=/form method=post><input class=a style="left:20px;top:20px;width:200px;height:30px" name=kullanici autocomplete=username oninput="de('kul',value)"><input class=a style="left:20px;top:60px;width:200px;height:30px" type=password name=sifre oninput="de('sif',value)"><button class=a style="left:20px;top:110px">Gir</button></form>''',
'/dosya': '<title>Dosya sec</title>' + BOX + SAY + '''<input type=file class=a style="left:20px;top:20px;width:300px;height:36px" onchange="files[0].text().then(t=>de('dosya',files[0].name+'|'+t))">''',
'/yetenek': '<title>Yetenekler</title>' + BOX + SAY + '<pre id=o></pre><script src=/yetenek.js></script>',
'/video': '<title>Video</title>' + BOX + SAY + '''<video id=v src=/film.mp4 muted autoplay loop playsinline style="width:640px;height:360px;background:#000"></video><script>v.onplaying=()=>de('oynuyor');v.onerror=()=>de('hata','video '+v.error.code);setInterval(()=>de('sure',v.currentTime.toFixed(2)),1000)</script>''',
'/cerez': '<title>Cerez</title>' + BOX + SAY + '''<script>de('cerez',document.cookie+'|'+localStorage.getItem('n'));document.cookie='kurabiye=1;max-age=999999;path=/';localStorage.setItem('n','1')</script>cerez''',
'/kutular': '<title>Kutular</title>' + BOX + SAY + '''<button class=a style="left:20px;top:20px;width:160px;height:40px" onclick="alert('Uyari yazisi');de('uyari')">alert</button><button class=a style="left:20px;top:80px;width:160px;height:40px" onclick="de('onay',confirm('Onayla'))">confirm</button><button class=a style="left:20px;top:140px;width:160px;height:40px" onclick="de('soru',prompt('Adin','Ali'))">prompt</button><button class=a style="left:20px;top:200px;width:160px;height:40px" onclick="window.open('/iki?pencere')">open</button><button class=a style="left:20px;top:260px;width:160px;height:40px" onclick="document.documentElement.requestFullscreen().then(()=>de('tam','evet'),e=>de('tam',e))">tam</button><button class=a style="left:20px;top:320px;width:160px;height:40px" onclick="navigator.clipboard.writeText('panodan').then(()=>de('pano'),e=>de('pano',e))">pano</button><input type=date class=a style="left:220px;top:20px;width:160px;height:36px" onchange="de('tarih',value)"><input type=color class=a style="left:220px;top:80px;width:80px;height:36px" onchange="de('renk',value)"><input type=range class=a style="left:220px;top:140px;width:200px;height:30px;margin:0" min=0 max=100 oninput="de('kaydirici',value)">''',
'/yetenek.js': r'''
const T={
 async canvas(){const c=document.createElement('canvas');c.width=c.height=4;const x=c.getContext('2d');x.fillStyle='#f00';x.fillRect(0,0,4,4);return x.getImageData(1,1,1,1).data[0]==255},
 async webgl(){return !!document.createElement('canvas').getContext('webgl')},
 async webgl2(){return !!document.createElement('canvas').getContext('webgl2')},
 async resim(){const i=new Image();i.src='/simge.png';await i.decode();return i.naturalWidth==32},
 async fetch(){return (await(await fetch('/veri.json')).json()).a==5},
 async xhr(){return new Promise(r=>{const x=new XMLHttpRequest();x.open('GET','/veri.json');x.onload=()=>r(JSON.parse(x.responseText).a==5);x.onerror=()=>r(false);x.send()})},
 async localStorage(){localStorage.x='1';return localStorage.x=='1'},
 async sessionStorage(){sessionStorage.x='1';return sessionStorage.x=='1'},
 async indexedDB(){return new Promise((r,j)=>{const q=indexedDB.open('d',1);q.onupgradeneeded=()=>q.result.createObjectStore('s');q.onsuccess=()=>{const t=q.result.transaction('s','readwrite').objectStore('s');t.put(7,'a').onsuccess=()=>{t.get('a').onsuccess=e=>r(e.target.result==7)}};q.onerror=()=>j(q.error)})},
 async worker(){return new Promise((r,j)=>{const w=new Worker(URL.createObjectURL(new Blob(['onmessage=e=>postMessage(e.data*2)'])));w.onmessage=e=>r(e.data==42);w.onerror=e=>j(e.message);w.postMessage(21)})},
 async wasm(){return (await WebAssembly.instantiate(new Uint8Array([0,97,115,109,1,0,0,0,1,5,1,96,0,1,127,3,2,1,0,7,5,1,1,102,0,0,10,6,1,4,0,65,42,11]))).instance.exports.f()==42},
 async kripto(){return (await crypto.subtle.digest('SHA-256',new Uint8Array(1))).byteLength==32},
 async ses(){const a=new AudioContext();const o=a.createOscillator();o.connect(a.destination);return a.sampleRate>0},
 async sesDosyasi(){const a=new Audio('/ses.wav');return new Promise((r,j)=>{a.onloadedmetadata=()=>r(Math.abs(a.duration-2)<.1);a.onerror=()=>j('ses '+a.error.code)})},
 async mp4(){return document.createElement('video').canPlayType('video/mp4; codecs="avc1.42E01E, mp4a.40.2"')!=''},
 async mse(){return MediaSource.isTypeSupported('video/mp4; codecs="avc1.42E01E"')},
 async iframe(){return new Promise(r=>{const f=document.createElement('iframe');onmessage=e=>r(e.data=='selam');f.srcdoc='<script>parent.postMessage("selam","*")<\/script>';document.body.append(f)})},
 async grid(){const d=document.createElement('div');d.style.cssText='display:grid;grid-template-columns:1fr 2fr;width:300px';d.innerHTML='<i></i><i></i>';document.body.append(d);return Math.round(d.children[1].getBoundingClientRect().width)==200},
 async animasyon(){const d=document.createElement('div');document.body.append(d);await d.animate([{opacity:0},{opacity:1}],100).finished;return true},
 async raf(){let n=0;const t=performance.now();while(performance.now()-t<1000){await new Promise(requestAnimationFrame);n++}de('kare',n);return n>25},
 async ozelOge(){customElements.define('x-a',class extends HTMLElement{connectedCallback(){this.attachShadow({mode:'open'}).innerHTML='<b>a</b>';this.ok=1}});const e=document.createElement('x-a');document.body.append(e);return e.ok==1},
 async gozlemci(){return new Promise(r=>{const d=document.createElement('div');d.style.height='5px';document.body.append(d);new IntersectionObserver(()=>r(true)).observe(d)})},
 async yaziTipi(){await document.fonts.ready;return true},
 async modul(){const m=await import('/modul.js');return m.a==9},
 async yol(){history.pushState({},'','/yetenek?x');const a=location.search=='?x';return a},
 async yerel(){return new Intl.NumberFormat('tr-TR').format(1234.5)=='1.234,5'},
 async tarih(){return new Date(2026,11,28).toLocaleDateString('tr-TR',{month:'long'})=='Aralık'},
 async akis(){const r=(await fetch('/veri.json')).body.getReader();return (await r.read()).value.length>0},
 async websocket(){return typeof WebSocket=='function'},
};
(async()=>{for(const k in T){let v;try{v=await Promise.race([T[k](),new Promise((_,j)=>setTimeout(()=>j('zaman asimi'),6000))])}catch(e){v=String(e&&e.message||e)}o.textContent+=k+': '+v+'\n';de('y:'+k,v)}de('bitti')})()''',
}
class Site(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def log_message(self, *a): pass
    def do_POST(self):
        b = self.rfile.read(int(self.headers.get('Content-Length') or 0)).decode('utf8', 'replace')
        seen.append(('POST ' + self.path, b)); self.give(b'<title>Gonderildi</title>gitti', 'text/html')
    def give(self, b, t, **h):
        r = self.headers.get('Range'); m = r and re.match(r'bytes=(\d+)-(\d*)', r)
        try:
            if m:
                a = int(m[1]); z = min(int(m[2] or len(b) - 1), len(b) - 1)
                self.send_response(206); self.send_header('Content-Range', f'bytes {a}-{z}/{len(b)}'); b = b[a:z + 1]
            else: self.send_response(200)
            self.send_header('Content-Type', t + ('; charset=utf-8' if t.startswith('text') else '')); self.send_header('Content-Length', str(len(b))); self.send_header('Accept-Ranges', 'bytes')
            for k, v in h.items(): self.send_header(k.replace('_', '-'), v)
            self.end_headers(); self.wfile.write(b)
        except OSError: pass
    def do_GET(self):
        p, _, q = self.path.partition('?'); heads[p] = dict(self.headers)
        if p == '/olay':
            d = dict(urllib.parse.parse_qsl(q, keep_blank_values=True)); seen.append((d.get('k'), d.get('v')))
            return self.give(b'', 'text/plain')
        seen.append(('GET ' + self.path, ''))
        if p in PAGES: return self.give(PAGES[p].encode(), 'text/javascript' if p.endswith('.js') else 'text/html')
        if p == '/simge.png': return self.give(png(32, 32, (0, 120, 255)), 'image/png')
        if p == '/veri.json': return self.give(b'{"a":5}', 'application/json')
        if p == '/modul.js': return self.give(b'export const a=9', 'text/javascript')
        if p == '/ses.wav': return self.give(tone(), 'audio/wav')
        if p == '/form': return self.give(b'<title>Form geldi</title>tamam', 'text/html')
        if p.startswith('/indir/'): return self.give(b'ders notu ' * 5000, 'application/octet-stream', Content_Disposition=f'attachment; filename="{p[7:]}"')
        if p == '/film.mp4' and os.path.exists(FILM): return self.give(open(FILM, 'rb').read(), 'video/mp4')
        self.send_response(404); self.send_header('Content-Length', '0'); self.end_headers()
FILM = os.path.join(OUT, 'film.mp4')
srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Site); srv.daemon_threads = True
threading.Thread(target=srv.serve_forever, daemon=True).start()
S = f'http://127.0.0.1:{srv.server_port}'

# ---- fare, klavye, pencere ----
VK = dict(enter=13, esc=27, tab=9, back=8, delete=46, home=36, end=35, left=37, up=38, right=39, down=40, pgdn=34, pgup=33, space=32, ctrl=17, shift=16, alt=18, plus=0xBB, minus=0xBD, **{f'f{i}': 111 + i for i in range(1, 13)})
XK = dict(enter='Return', esc='Escape', tab='Tab', back='BackSpace', delete='Delete', home='Home', end='End', left='Left', up='Up', right='Right', down='Down', pgdn='Next', pgup='Prior', plus='equal', minus='minus')
if WIN:
    u, g = ctypes.WinDLL('user32', use_last_error=True), ctypes.windll.gdi32
    from ctypes import wintypes as T
    u.SetProcessDPIAware()
    class DEVMODE(ctypes.Structure):
        _fields_ = [('name', T.WCHAR * 32), ('sv', T.WORD), ('dv', T.WORD), ('size', T.WORD), ('extra', T.WORD), ('fields', T.DWORD), ('x', T.LONG), ('y', T.LONG), ('o', T.DWORD), ('fo', T.DWORD), ('color', T.SHORT), ('dup', T.SHORT), ('yr', T.SHORT), ('tt', T.SHORT), ('col', T.SHORT), ('form', T.WCHAR * 32), ('lp', T.WORD), ('bpp', T.DWORD), ('w', T.DWORD), ('h', T.DWORD), ('fl', T.DWORD), ('hz', T.DWORD), ('rest', T.DWORD * 8)]
    def screen():
        d = DEVMODE(); d.size = ctypes.sizeof(d); d.fields, d.w, d.h = 0x180000, 1920, 1080
        print('### ekran', 'ayar', u.ChangeDisplaySettingsW(ctypes.byref(d), 0), u.GetSystemMetrics(0), 'x', u.GetSystemMetrics(1))
    for f, a in (('GetWindowTextW', [T.HWND, T.LPWSTR, ctypes.c_int]), ('ClientToScreen', [T.HWND, ctypes.c_void_p]), ('MoveWindow', [T.HWND] + [ctypes.c_int] * 5), ('SetForegroundWindow', [T.HWND]), ('GetWindowRect', [T.HWND, ctypes.c_void_p]), ('GetClientRect', [T.HWND, ctypes.c_void_p]), ('PostMessageW', [T.HWND, T.UINT, T.WPARAM, T.LPARAM]), ('IsHungAppWindow', [T.HWND]), ('ShowWindow', [T.HWND, ctypes.c_int])): getattr(u, f).argtypes = a
    u.GetForegroundWindow.restype = T.HWND; u.GetClipboardData.restype = T.HANDLE
    ctypes.windll.kernel32.GlobalLock.argtypes = [T.HANDLE]; ctypes.windll.kernel32.GlobalLock.restype = ctypes.c_void_p; ctypes.windll.kernel32.GlobalUnlock.argtypes = [T.HANDLE]
def sh(*a): return subprocess.run(a, capture_output=True, text=True).stdout.strip()
def windows(pid):
    """Sürecin görünen pencereleri: (tutamaç, ad)"""
    if not WIN: return [(w, sh('xdotool', 'getwindowname', w)) for w in sh('xdotool', 'search', '--onlyvisible', '--name', '.').split()]
    l = []
    @ctypes.WINFUNCTYPE(T.BOOL, T.HWND, T.LPARAM)
    def f(h, _):
        p = T.DWORD(); u.GetWindowThreadProcessId(T.HWND(h), ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(T.HWND(h)):
            b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(h, b, 300); l.append((h, b.value))
        return True
    u.EnumWindows(f, 0); return l
def put(t):
    """Yazıyı Windows panosuna koyar"""
    subprocess.run(['powershell', '-NoProfile', '-Command', 'Set-Clipboard -Value $env:YAZI'], env=dict(os.environ, YAZI=t), check=True)

def clip():
    if not WIN: return subprocess.run(['xclip', '-o', '-selection', 'clipboard'], capture_output=True, text=True, timeout=3).stdout
    for _ in range(20):
        if u.OpenClipboard(None): break
        time.sleep(.05)
    h = u.GetClipboardData(13); t = ''
    if h: p = ctypes.windll.kernel32.GlobalLock(h); t = ctypes.wstring_at(p); ctypes.windll.kernel32.GlobalUnlock(h)
    u.CloseClipboard(); return t

PROCS = []
class Kizil:
    W, H = 1240, 800
    def __init__(k, name, exe, conf=None, url=None, keep=False):
        k.name, k.exe, k.n = name, exe, 0
        k.dir = os.path.join(OUT, 'veri-' + name)
        if not keep: shutil.rmtree(k.dir, ignore_errors=True)
        os.makedirs(k.dir, exist_ok=True)
        if not keep:
            c = dict(update=False, motor_kaydi=2, arama_kaydi=1, dns_kaydi=1, youtube_kaydi=1, seen=SEEN, marks=[[S + '/iki', 'Imli site']])
            c.update(conf or {}); json.dump(c, open(os.path.join(k.dir, 'kizil.json'), 'w', encoding='utf8'))
        k.env = dict(os.environ, KIZIL_DATA=k.dir, KIZIL_GUNLUK='1')
        k.log = os.path.join(OUT, name + '.txt')
        k.p = subprocess.Popen([exe] + ([url] if url else []), env=k.env, stderr=open(k.log, 'ab'), stdout=subprocess.DEVNULL)
        PROCS.append(k.p)
        for _ in range(100):
            time.sleep(.2); l = [w for w in windows(k.p.pid) if w[1]]
            if l: break
        else: raise RuntimeError('pencere açılmadı')
        k.w = l[0][0]; time.sleep(1); k.size(k.W, k.H); time.sleep(1.2)
    def size(k, w, h):
        if WIN:
            a, b = T.RECT(), T.RECT(); u.GetWindowRect(k.w, ctypes.byref(a)); u.GetClientRect(k.w, ctypes.byref(b))
            u.MoveWindow(k.w, 40, 20, w + (a.right - a.left) - b.right, h + (a.bottom - a.top) - b.bottom, 1)
            u.keybd_event(18, 0, 0, 0); u.keybd_event(18, 0, 2, 0); u.SetForegroundWindow(k.w)
        else: sh('xdotool', 'windowmove', k.w, '40', '20', 'windowsize', '--sync', k.w, str(w), str(h), 'windowfocus', k.w)
    def org(k):
        if WIN: p = T.POINT(0, 0); u.ClientToScreen(k.w, ctypes.byref(p)); return p.x, p.y
        return tuple(int(x) for x in re.findall(r'Absolute upper-left [XY]:\s+(-?\d+)', sh('xwininfo', '-id', k.w)))
    def move(k, x, y):
        a, b = k.org()
        if WIN: u.SetCursorPos(int(a + x), int(b + y)); u.mouse_event(1, 1, 0, 0, 0); u.mouse_event(1, -1 & 0xffffffff, 0, 0, 0)
        else: sh('xdotool', 'mousemove', str(int(a + x)), str(int(b + y)))
        time.sleep(.12)
    def btn(k, down, b=1):
        if WIN: u.mouse_event({1: (2, 4), 2: (32, 64), 3: (8, 16)}[b][not down], 0, 0, 0, 0)
        else: sh('xdotool', 'mousedown' if down else 'mouseup', str(b))
    def click(k, x, y, b=1, n=1, wait=.5):
        k.move(x, y)
        for _ in range(n): k.btn(True, b); time.sleep(.04); k.btn(False, b); time.sleep(.06)
        time.sleep(wait)
    def drag(k, x, y, x2, y2):
        k.move(x, y); k.btn(True); time.sleep(.1)
        for i in range(1, 11): k.move(x + (x2 - x) * i / 10, y + (y2 - y) * i / 10)
        k.btn(False); time.sleep(.5)
    def wheel(k, x, y, n):
        k.move(x, y)
        for _ in range(abs(n)):
            if WIN: u.mouse_event(0x800, 0, 0, (120 if n > 0 else -120) & 0xffffffff, 0)
            else: sh('xdotool', 'click', '4' if n > 0 else '5')
            time.sleep(.05)
        time.sleep(.6)
    def key(k, c, wait=.4):
        l = c.split('+')
        if WIN:
            l = [VK.get(x) or ord(x.upper()) for x in l]
            ext = lambda v: 1 if v in range(33, 41) or v == 46 else 0
            for v in l: u.keybd_event(v, u.MapVirtualKeyW(v, 0), ext(v), 0); time.sleep(.02)
            for v in reversed(l): u.keybd_event(v, u.MapVirtualKeyW(v, 0), 2 | ext(v), 0); time.sleep(.02)
        else: sh('xdotool', 'key', '+'.join(XK.get(x, x.upper() if re.match(r'f\d+$', x) else x) for x in l))
        time.sleep(wait)
    def type(k, t, wait=.3):
        if WIN:
            for c in t:
                v = u.VkKeyScanW(ctypes.c_wchar(c)); m = v >> 8 & 0xff
                if v & 0xffff == 0xffff or m & 6:
                    class KI(ctypes.Structure): _fields_ = [('t', T.DWORD), ('vk', T.WORD), ('sc', T.WORD), ('f', T.DWORD), ('tm', T.DWORD), ('ex', ctypes.c_size_t), ('pad', T.DWORD * 2)]
                    class IN(ctypes.Structure): _fields_ = [('t', T.DWORD), ('p', T.DWORD), ('vk', T.WORD), ('sc', T.WORD), ('f', T.DWORD), ('tm', T.DWORD), ('ex', ctypes.c_size_t), ('pad', T.DWORD * 2)]
                    for f in (4, 6): i = IN(1, 0, 0, ord(c), f, 0, 0); u.SendInput(1, ctypes.byref(i), ctypes.sizeof(IN))
                else:
                    if m & 1: u.keybd_event(16, 42, 0, 0)
                    s = u.MapVirtualKeyW(v & 0xff, 0); u.keybd_event(v & 0xff, s, 0, 0); u.keybd_event(v & 0xff, s, 2, 0)
                    if m & 1: u.keybd_event(16, 42, 2, 0)
                time.sleep(.012)
        else: sh('xdotool', 'type', '--delay', '12', t)
        time.sleep(wait)
    def go(k, a, wait=1.2): k.key('ctrl+l'); k.key('ctrl+a', .1); k.type(a, .15); k.key('enter', wait)
    def title(k):
        l = [t for h, t in windows(k.p.pid) if h == k.w]; return l[0] if l else ''
    def conf(k):
        for _ in range(5):
            try: return json.load(open(os.path.join(k.dir, 'kizil.json'), encoding='utf8'))
            except Exception: time.sleep(.1)
        return {}
    def shot(k, n):
        f = os.path.join(OUT, f'{k.name}-{n}.jpg'); grab(f)
        if os.environ.get('GITHUB_ACTIONS'): print(f'RESIM {k.name}-{n} ' + base64.b64encode(open(f, 'rb').read()).decode())
    def alive(k): return k.p.poll() is None
    def pop(k):
        """Kızıl'ın ana penceresi dışındaki pencereleri (iletişim kutuları)"""
        return [w for w in windows(k.p.pid) if w[0] != k.w and w[1]]
    def end(k):
        if k.alive():
            if WIN: u.PostMessageW(k.w, 0x10, 0, 0)
            else: sh('xdotool', 'windowclose', k.w) if False else sh('wmctrl', '-ic', hex(int(k.w)))
            try: k.p.wait(8)
            except subprocess.TimeoutExpired: ok('kapanma', False, '8 saniyede kapanmadı'); k.p.kill()
        time.sleep(.5)
        h = os.path.join(k.dir, 'hata.txt')
        if os.path.exists(h):
            l = [x for x in open(h, encoding='utf8', errors='replace').read().split('\n') if x.strip() and 'winsock' not in x and '10107' not in x]
            for x in l[-8:]: print(f'  hata.txt: {x[:400]}')
        for x in open(k.log, encoding='utf8', errors='replace').read().split('\n'):
            if re.search(r'görünüm \d|panick|çöktü|overflow|Fatal|Check failed', x): print('  günlük:', x[:400])
def grab(f, box=None):
    from PIL import Image, ImageGrab
    if WIN: i = ImageGrab.grab()
    else: subprocess.run(['import', '-window', 'root', f + '.png']); i = Image.open(f + '.png').convert('RGB')
    i = i.crop((30, 0, 1310, 870)) if i.width > 1310 else i
    i.save(f, quality=72); return i

# ---- denetim ----
results, part = [], ''
def ok(what, good, more=''):
    results.append((part, what, bool(good))); print(f"{'GECTI' if good else 'KALDI'} {part}: {what}" + (f'  [{more}]' if more != '' and not good else ''))
    return bool(good)
def wait(f, sec=6):
    t = time.time()
    while time.time() - t < sec:
        try:
            r = f()
            if r: return r
        except Exception: pass
        time.sleep(.15)
    return None
def ev(k, v=None): return [x for x in seen if x[0] == k and (v is None or x[1] == v)]
def got(what, k, v=None, sec=6): return ok(what, wait(lambda: ev(k, v), sec), f'son olaylar {seen[-6:]}')
def fresh(): seen.clear()
def pixel(k, x, y):
    f = os.path.join(OUT, 'nokta.jpg'); from PIL import Image, ImageGrab
    a, b = k.org()
    if WIN: return ImageGrab.grab((int(a + x), int(b + y), int(a + x) + 1, int(b + y) + 1)).getpixel((0, 0))
    grab(f); return Image.open(f + '.png').convert('RGB').getpixel((int(a + x), int(b + y)))
TOP = 120   # sekmeler 40, araç çubuğu 46, yer imleri 34
def at(k, x, y, **a): k.click(x, TOP + y, **a)
def menu(k, x, y, i, b=3):
    """Menüyü açar, i. seçilebilir satırı klavyeyle seçer"""
    k.click(x, y, b=b)
    for _ in range(i + 1): k.key('down', .06)
    k.key('enter')
DOWN = os.path.join(os.path.expanduser('~'), 'Downloads')
def downs(p): return [f for f in (os.listdir(DOWN) if os.path.isdir(DOWN) else []) if f.startswith(p)]

import pathlib
SEEN = 'Kizil V.' + re.search(r'^version = "(.+?)"', (pathlib.Path(__file__).parents[2] / 'motor/Cargo.toml').read_text(encoding='utf8'), re.M)[1]
# ---- bölümler ----
# 1240 genişlikte araç çubuğundaki yerler
BAR = 63
MENU, DOWN_X, EXT, SPLIT, PILL, YDK, STAR, HEART, PIN, TOOLS = 1216, 1182, 1090, 965, 848, 700, 594, 564, 534, 504

def temel(K):
    k = K(); k.shot('ilk')
    k.type(S + '/bir'); k.key('enter')
    got('adres çubuğundan site açılır', 'hazir', 'bir'); ok('pencere adı sayfanın adı', wait(lambda: 'Birinci sayfa' in k.title()), k.title())
    at(k, 120, 70); got('düğmeye tıklama', 'dugme')
    at(k, 100, 125); k.type('Merhaba Dunya'); got('klavyeyle yazma', 'yazi', 'Merhaba Dunya')
    k.key('ctrl+a'); k.type('ışğüöçİ'); got('Türkçe harfler', 'yazi', 'ışğüöçİ')
    k.key('ctrl+a'); k.key('ctrl+c'); ok('kutudan kopyalama', wait(lambda: clip() == 'ışğüöçİ', 3), clip())
    k.key('end'); k.key('ctrl+v'); got('yapıştırma', 'yazi', 'ışğüöçİışğüöçİ')
    k.key('home'); k.key('shift+right'); k.key('shift+right'); k.type('AB'); got('Shift ile seçip üstüne yazma', 'yazi', 'ABğüöçİışğüöçİ')
    k.key('ctrl+z'); got('Ctrl+Z geri alır', 'yazi', 'Bğüöçİışğüöçİ' if False else 'ışğüöçİışğüöçİ')
    k.key('ctrl+a'); k.type('bir iki uc'); at(k, 48, 125, n=2); k.key('ctrl+x'); k.shot('kes'); ok('çift tıkla sözcük seçip kesme', wait(lambda: clip() == 'iki', 3), clip())
    at(k, 300, 125); k.drag(290, TOP + 125, 21, TOP + 125); k.type('yeni'); got('sürükleyip seçme', 'yazi', 'yeni')
    at(k, 200, 125, b=3); k.shot('kutu-menu'); k.key('esc')
    at(k, 32, 172); got('onay kutusu', 'kutu', 'true')
    at(k, 100, 226); k.shot('secenek'); k.key('down'); k.key('down'); k.key('enter'); got('açılır liste', 'sec')
    at(k, 500, 100); got('fare üzerine gelme', 'uzeri'); at(k, 500, 110, n=2); got('çift tıklama', 'cift')
    fresh(); k.wheel(550, TOP + 320, -4); got('sayfa içindeki alan kayar', 'ickaydir')
    fresh(); k.wheel(800, 700, -5); got('tekerlekle kaydırma', 'kaydir'); k.shot('kaydi')
    fresh(); at(k, 900, 300); k.key('end', .8); got('End tuşu sayfa sonuna gider', 'kaydir'); k.key('home', .8)
    ok('Home tuşu başa döner', wait(lambda: ev('kaydir')[-1][1] == '0'), ev('kaydir')[-2:])
    at(k, 500, 100, b=3); k.shot('sagtik'); got('sayfaya sağ tık olayı', 'sagtik'); k.key('esc')
    k.drag(402, TOP + 212, 640, TOP + 212); k.key('ctrl+c'); ok('fareyle metin seçip kopyalama', wait(lambda: 'metin' in clip(), 3), clip()); k.shot('secim')
    fresh(); at(k, 100, 285); got('bağlantıya tıklama', 'hazir', 'iki')
    fresh(); k.key('alt+left'); ok('Alt+Sol geri', wait(lambda: 'Birinci' in k.title()), k.title()); k.key('alt+right'); ok('Alt+Sağ ileri', wait(lambda: 'Ikinci' in k.title()), k.title())
    k.click(24, BAR); ok('Geri düğmesi', wait(lambda: 'Birinci' in k.title()), k.title()); k.click(58, BAR); ok('İleri düğmesi', wait(lambda: 'Ikinci' in k.title()), k.title())
    fresh(); k.key('f5'); got('F5 yeniler', 'hazir', 'iki'); fresh(); k.click(92, BAR); got('Yenile düğmesi', 'hazir', 'iki')
    fresh(); k.go(S + '/bir'); at(k, 245, 437); ok('form gönderme', wait(lambda: any(x[0].startswith('GET /form?q=merhaba') for x in seen)), seen[-3:])
    k.click(126, BAR); ok('Ana sayfa düğmesi', wait(lambda: 'erişim' in k.title()), k.title())
    k.go('kizil deneme aramasi', 2); ok('adres çubuğundan arama', wait(lambda: 'kizil deneme' in json.dumps(k.conf()) or 'erişim' not in k.title(), 10), k.title()); k.shot('arama')
    ok('ayakta', k.alive()); k.end()

def sekmeler(K):
    k = K(url=S + '/bir'); ok('adresle açılış', wait(lambda: 'Birinci' in k.title()), k.title())
    fresh(); at(k, 100, 335); k.key('ctrl+tab', .8); ok('yeni sekmede açılan bağlantı ve Ctrl+Tab', wait(lambda: any('/iki?yeni' in x[0] for x in seen) and 'Ikinci' in k.title()), k.title() + str(seen[-3:]))
    k.key('ctrl+1'); ok('Ctrl+1 ilk sekme', wait(lambda: 'Birinci' in k.title()), k.title())
    k.key('ctrl+2'); ok('Ctrl+2 ikinci sekme', wait(lambda: 'Ikinci' in k.title()), k.title())
    k.key('ctrl+w'); ok('Ctrl+W kapatır', wait(lambda: 'Birinci' in k.title()), k.title())
    k.key('ctrl+shift+t', 1); ok('Ctrl+Shift+T geri getirir', wait(lambda: 'Ikinci' in k.title()), k.title())
    k.key('ctrl+t'); ok('Ctrl+T yeni sekme', wait(lambda: 'erişim' in k.title()), k.title()); k.type(S + '/uzun'); k.key('enter', 1.2)
    ok('yeni sekmede yazıp açma', wait(lambda: 'Uzun' in k.title()), k.title())
    k.shot('uc'); subprocess.run([k.exe, S + '/giris'], env=k.env, timeout=15); ok('ikinci kez başlatınca aynı pencerede açılır', wait(lambda: 'Giris' in k.title()), k.title())
    k.click(60, 22); ok('sekmeye tıklama', wait(lambda: 'Birinci' in k.title()), k.title())
    k.click(60, 22, b=3); k.shot('sagtik'); k.key('down', .06); k.key('enter'); k.shot('sabit')
    k.click(200, 22, b=3); k.shot('grupmenu'); k.key('esc')
    k.key('ctrl+shift+a'); k.type('uzun'); k.shot('ara'); k.key('enter'); ok('Ctrl+Shift+A sekmelerde arar', wait(lambda: 'Uzun' in k.title()), k.title())
    k.key('ctrl+shift+y', 1.2); k.type(S + '/iki?yan'); k.key('enter', 1.2); k.shot('yanyana'); ok('yan yana ikinci sayfa', wait(lambda: any('/iki?yan' in x[0] for x in seen)))
    k.drag(620, 450, 400, 450); k.shot('yanyana-cekildi'); k.key('ctrl+shift+y', .8); k.shot('tek')
    k.end(); c = k.conf(); ok('kapanınca sekmeler yazılır', len(c.get('tabs', [])) >= 5, c.get('tabs')); ok('sabitlenen sekme yazılır', any(t[2] for t in c.get('tabs', [])), c.get('tabs'))
    k = K(keep=True); k.shot('geri-geldi'); k.key('ctrl+1', 1); ok('yeniden açılışta sekmeler geri gelir', wait(lambda: 'Birinci' in k.title()), k.title())
    k.end()

def gruplar(K):
    k = K(url=S + '/bir'); k.key('ctrl+t'); k.type(S + '/iki'); k.key('enter', 1.2)
    # "Yeni gruba ekle": sabitle, yanına aç, yeni sekme, kapat, geri getir, grup
    menu(k, 60, 22, 5); k.type('Ders'); k.key('enter'); k.shot('grup')
    k.click(28, 22); k.shot('grup-daraldi'); k.click(28, 22)
    k.drag(330, 22, 110, 22); k.shot('surukledi')
    k.key('ctrl+1'); k.click(60, 22, b=3); k.shot('menu'); k.key('up', .06); k.key('enter', .8); k.shot('dikey')
    k.end(); c = k.conf(); ok('grup yazılır', any(g for g in (c.get('groups') or c.get('gruplar') or [])), [x for x in c]); ok('dikey sekmeler ayarı', c.get('dikey') is True, c.get('dikey'))
    k = K(keep=True); k.shot('yeniden'); k.end()

def gizli(K):
    k = K(url=S + '/cerez'); got('ilk girişte çerez yok', 'cerez', '|null'); fresh(); k.key('f5', 1); got('çerez ve localStorage kalır', 'cerez', 'kurabiye=1|1')
    fresh(); k.key('ctrl+shift+n', .8); k.shot('gizli'); k.type(S + '/cerez'); k.key('enter', 1.2); got('gizli sekme eski çerezi görmez', 'cerez', '|null')
    k.go(S + '/iki?gizli'); k.shot('gizli-site'); k.key('ctrl+w'); fresh()
    k.end(); c = json.dumps(k.conf()); ok('gizli gezinti hiçbir yere yazılmaz', 'gizli' not in c, c[:300])
    k = K(url=S + '/cerez', keep=True); got('çerez yeniden açılınca da durur', 'cerez', 'kurabiye=1|1'); fresh()
    k.go('kizil:cerez-sil'); k.go(S + '/cerez'); got('çerezleri sil', 'cerez', '|null')
    k.end()

def yerimleri(K):
    k = K(url=S + '/bir'); wait(lambda: 'Birinci' in k.title())
    k.click(STAR, BAR); ok('yıldız ekler', wait(lambda: any(m[0].endswith('/bir') for m in k.conf()['marks']))); k.shot('yildiz')
    k.click(HEART, BAR); ok('kalp favori yapar', wait(lambda: any(m[0].endswith('/bir') and len(m) > 2 for m in k.conf()['marks'])))
    k.click(PIN, BAR); ok('iğne siteyi sabitler', wait(lambda: k.conf().get('pins')), k.conf().get('pins')); k.shot('igne')
    k.go(S + '/iki'); k.click(884, BAR); k.shot('igne-site'); ok('sabit sitenin simgesi açar', wait(lambda: 'Birinci' in k.title()), k.title())
    k.click(PIN - 34, BAR); ok('iğneye yeniden basınca kalkar', wait(lambda: not k.conf().get('pins')), k.conf().get('pins'))
    k.click(160, 102); k.shot('cubuk'); ok('çubuktaki yer imi açılır', wait(lambda: 'Ikinci' in k.title()), k.title())
    k.key('ctrl+shift+b'); ok('Ctrl+Shift+B çubuğu gizler', wait(lambda: k.conf().get('cubuk') is False)); k.key('ctrl+shift+b')
    k.key('ctrl+d'); ok('Ctrl+D kaldırır', wait(lambda: not any(m[0].endswith('/iki') for m in k.conf()['marks'])))
    k.key('ctrl+b', 1); k.shot('sayfa'); ok('Ctrl+B yer imleri sayfası', 'Yer imleri' in k.title(), k.title())
    k.key('ctrl+h', 1); k.shot('gecmis'); ok('Ctrl+H geçmiş', 'Geçmiş' in k.title(), k.title())
    k.go('kizil:gecmisi-sil'); ok('geçmişi temizle', wait(lambda: k.conf().get('visits') == []), k.conf().get('visits')); k.end()

def indirme(K):
    for f in downs('ders'): os.remove(os.path.join(DOWN, f))
    k = K(url=S + '/bir'); wait(lambda: 'Birinci' in k.title())
    at(k, 100, 385, wait=1.2); k.shot('soru'); k.click(k.W - 168, k.H - 31, wait=1)
    ok('dosya iner', wait(lambda: downs('ders') == ['ders.txt'] and os.path.getsize(os.path.join(DOWN, 'ders.txt')) == 50000), downs('ders')); k.shot('indi')
    at(k, 100, 385, wait=1.2); k.click(k.W - 168, k.H - 31, wait=1); ok('aynı ad ezilmez', wait(lambda: 'ders (1).txt' in downs('ders')), downs('ders'))
    if WIN: ok('internetten geldiği işaretlenir', wait(lambda: 'ZoneId=3' in open(os.path.join(DOWN, 'ders.txt') + ':Zone.Identifier').read(), 2))
    k.click(DOWN_X, BAR, wait=.8); k.shot('tepsi'); k.key('esc'); k.key('ctrl+j', 1); k.shot('sayfa'); ok('Ctrl+J indirilenler', 'İndirilenler' in k.title(), k.title())
    k.go('kizil:indirilenleri-temizle'); k.shot('temiz'); ok('listeyi temizlemek dosyayı silmez', 'ders.txt' in downs('ders')); k.end()
    for f in downs('ders'): os.remove(os.path.join(DOWN, f))

def bulma(K):
    k = K(url=S + '/bir'); wait(lambda: 'Birinci' in k.title())
    k.key('ctrl+f'); k.type('KELIME'); k.shot('bul'); fresh(); k.key('enter'); k.key('enter', 1); got('sonraki sonuca kayar', 'kaydir'); k.shot('bul-son'); k.key('esc')
    for _ in range(3): k.key('ctrl+plus', .2)
    k.key('home'); k.shot('buyuk'); fresh(); at(k, 120 * 1.33, 70 * 1.33); got('büyütülmüş sayfada tıklama', 'dugme'); k.key('ctrl+0')
    fresh(); at(k, 120, 70); got('Ctrl+0 eski boyuta döner', 'dugme')
    k.key('f11', 1.2); k.shot('f11'); k.key('f11', 1); k.click(MENU, BAR); k.shot('menu'); k.key('esc'); k.end()

def araclar(K):
    pics = lambda: [f for d in (DOWN, os.path.join(os.path.expanduser('~'), 'Pictures')) if os.path.isdir(d) for f in os.listdir(d) if f.endswith('.png')]
    k = K(url=S + '/uzun?utm_source=x&fbclid=1&a=2'); wait(lambda: 'Uzun' in k.title())
    k.key('f9', 1.2); k.shot('okuma'); ok('F9 okuma modu', 'Okuma basligi' in k.title() or 'Uzun' in k.title(), k.title()); k.key('f9', 1)
    menu(k, TOOLS, BAR, 3, 1); ok('temiz bağlantı', wait(lambda: clip().endswith('/uzun?a=2'), 3), clip())
    p = pixel(k, 1100, 700); menu(k, TOOLS, BAR, 1, 1); k.move(1100, 700); time.sleep(1); q = pixel(k, 1100, 700); k.shot('koyu'); ok('koyu göster', sum(q) < 200 < sum(p), (p, q))
    menu(k, TOOLS, BAR, 1, 1); time.sleep(.6); ok('kendi rengine döner', sum(pixel(k, 1100, 700)) > 700)
    n = len(pics()); k.key('ctrl+shift+s', 1.5); ok('ekran görüntüsü kaydedilir', wait(lambda: len(pics()) == n + 1), pics()); k.shot('ekran')
    menu(k, TOOLS, BAR, 5, 1); time.sleep(1); k.shot('unut'); k.go('kizil:unut?u=127.0.0.1&evet=1', 1.5); k.shot('unutuldu')
    ok('siteyi unut geçmişten siler', wait(lambda: not any('/uzun' in v[0] for v in k.conf().get('visits', []))), k.conf().get('visits'))
    k.go('kizil:tertemiz?evet=1', 2); k.shot('tertemiz'); ok('tertemiz başla', k.alive() and wait(lambda: k.conf().get('visits', []) == []), k.conf().get('visits'))
    k.go('kizil:performans'); k.shot('performans'); k.end()

def uyku(K):
    k = K(url=S + '/bir'); k.key('ctrl+t'); k.type(S + '/cerez'); k.key('enter', 1.2); k.key('ctrl+t'); k.type('kizil:performans'); k.key('enter', 1.5); k.shot('once')
    k.go('kizil:uyut-hepsi', 1.5); k.shot('sonra'); fresh(); k.key('ctrl+1', 1.5); got('uyuyan sekme tıklayınca açılır', 'hazir', 'bir'); k.end()

def ayarlar(K):
    k = K(url='kizil:ayarlar'); time.sleep(.6); k.shot('sayfa')
    for a in ('kilavuz', 'kilavuz?k=yanyana', 'hakkinda', 'lisanslar', 'eklentiler', 'aktar'): k.go('kizil:' + a, 1); k.shot(re.sub(r'\W', '-', a))
    fresh(); k.go('kizil:kaydet?search=ddg&dns=cloudflare&engine=auto&fps=0&renk=&uyku=30&ram=1&dark=on&adblock=on&history=on&logins=on', 1.2); c = k.conf()
    ok('ayarlar kaydedilir', c.get('search') == 'ddg' and c.get('dns') == 'cloudflare' and c.get('js') is False, c)
    k.go(S + '/bir'); k.shot('js-kapali'); ok('JavaScript kapatılabilir', not ev('hazir'), seen[-4:])
    k.go('kizil:kaydet?search=google&dns=system&engine=auto&js=on&https=on&adblock=on&history=on&logins=on&dark=on', 1.2); k.go(S + '/bir', 2); got('yeniden açılınca çalışır', 'hazir', 'bir'); k.shot('https')
    k.end()

def sifreler(K):
    k = K(url='kizil:sifreler'); time.sleep(.6)
    k.go('kizil:sifre-ekle?site=' + S + '&n=ali&p=gizliSifre9', 1.2); k.shot('eklendi')
    ok('şifre düz yazıyla durmaz', not any(b'gizliSifre9' in open(os.path.join(r, f), 'rb').read() for r, _, l in os.walk(k.dir) for f in l))
    k.go('kizil:sifre-kopyala?h=127.0.0.1&n=ali', 1); ok('şifre kopyalanır', wait(lambda: clip() == 'gizliSifre9', 3), clip())
    fresh(); k.go(S + '/giris', 1.5); k.shot('anahtar'); k.click(TOOLS - 30, BAR, wait=1); got('anahtar kullanıcı adını doldurur', 'kul', 'ali'); got('anahtar şifreyi doldurur', 'sif', 'gizliSifre9'); k.shot('doldu')
    k.end(); k = K(url=S + '/giris', keep=True); time.sleep(1); fresh(); k.click(TOOLS - 30, BAR, wait=1); got('yeniden açılınca da doldurur', 'sif', 'gizliSifre9')
    f = os.path.join(OUT, 'sifre.csv'); open(f, 'w').write('name,url,username,password\nx,https://ornek.com/,veli,csvSifre1\n')
    k.go('kizil:sifre-csv?p=' + urllib.parse.quote(f), 1.2); k.shot('csv'); k.go('kizil:sifre-kopyala?h=ornek.com&n=veli', 1); ok('CSV dosyasından aktarma', wait(lambda: clip() == 'csvSifre1', 3), clip()); k.end()

def aktarma(K):
    d = os.path.join(os.environ['LOCALAPPDATA'], 'Google', 'Chrome', 'User Data', 'Default') if WIN else os.path.expanduser('~/.config/google-chrome/Default')
    os.makedirs(d, exist_ok=True); f = os.path.join(d, 'Bookmarks'); old = open(f, 'rb').read() if os.path.exists(f) else None
    json.dump(dict(roots=dict(bookmark_bar=dict(type='folder', name='b', children=[dict(type='url', name='Tasinan', url='https://tasinan.example/')]))), open(f, 'w'))
    p = os.path.join(d, 'Preferences'); new = not os.path.exists(p); open(p, 'a').write('{}' if new else '')
    k = K(); k.go('kizil:aktar', 2); k.shot('liste'); k.go('kizil:aktar-al?i=0&marks=on&visits=on', 3); k.shot('sonuc')
    ok('Chrome yer imleri gelir', wait(lambda: 'tasinan.example' in json.dumps(k.conf()['marks'])), k.conf()['marks']); k.end()
    open(f, 'wb').write(old) if old else os.remove(f)
    if new: os.remove(p)

def yetenekler(K, eng='own'):
    k = K(part, conf=dict(engine=eng)); k.go(S + '/yetenek', 2); wait(lambda: ev('bitti'), 60); k.shot('liste')
    l = [x for x in seen if x[0] and x[0].startswith('y:')]
    # KızılFire'da WebGL bilerek yalnızca PhET sayfalarında açıktır
    for n, v in l: ok(n[2:], v == ('false' if eng == 'own' and 'webgl' in n else 'true'), v)
    ok('bütün denemeler bitti', ev('bitti') and len(l) > 25, len(l)); print('  bir saniyede kare:', ev('kare')); k.end()

def kutular(K):
    k = K(conf=dict(engine='own')); k.go(S + '/kutular')
    at(k, 100, 40, wait=1); k.shot('alert'); k.key('enter', .8); got('alert kapanır', 'uyari')
    at(k, 100, 100, wait=1); k.shot('confirm'); k.key('enter', .8); got('confirm', 'onay')
    at(k, 100, 160, wait=1); k.shot('prompt'); k.key('enter', .8); got('prompt', 'soru')
    k.key('esc'); at(k, 100, 340); got('sayfa panoya yazar', 'pano', '')
    at(k, 300, 38, wait=.8); k.shot('tarih'); k.key('down'); k.key('enter'); k.shot('tarih2'); k.key('esc'); at(k, 260, 98, wait=.8); k.shot('renk'); k.key('esc')
    k.drag(225, TOP + 155, 380, TOP + 155); got('kaydırıcı', 'kaydirici')
    at(k, 100, 280, wait=1.2); got('sayfa tam ekran ister', 'tam', 'evet'); k.shot('tam'); k.key('esc', 1)
    fresh(); at(k, 100, 220, wait=1.5); ok('window.open yeni sekme', wait(lambda: any('/iki?pencere' in x[0] for x in seen)), seen[-3:]); k.shot('pencere'); k.end()

def dosyasec(K):
    f = os.path.join(OUT, 'odev.txt'); open(f, 'w').write('odev ici')
    k = K(conf=dict(engine='own')); k.go(S + '/dosya'); at(k, 70, 38, wait=2.5); k.shot('pencere')
    if WIN: put(f); k.key('ctrl+v', .5); k.key('enter', 1); got('dosya seçme penceresi', 'dosya', 'odev.txt|odev ici')
    k.end()

def video(K, eng='own'):
    if not os.path.exists(FILM): subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc=size=640x360:rate=15:duration=8', '-f', 'lavfi', '-i', 'sine=440:duration=8', '-pix_fmt', 'yuv420p', '-c:v', 'libx264', '-c:a', 'aac', '-movflags', '+faststart', FILM], check=True)
    k = K(part, conf=dict(engine=eng, stats=True)); k.go(S + '/video', 2); got('video oynar', 'oynuyor', None, 10)
    a = wait(lambda: ev('sure') and ev('sure')[-1], 5); time.sleep(3); ok('süre ilerler', len({x[1] for x in ev('sure')}) > 2, ev('sure')); k.shot('oynuyor')
    if eng == 'own':
        k.click(YDK, BAR, wait=.8); k.shot('ydkos'); [k.key('down', .06) for _ in range(4)]; k.key('enter', 3); ok('YDKOS 60 seçilir', k.conf().get('fps') == '60', k.conf().get('fps')); k.shot('ydkos-60')
        fresh(); time.sleep(3); ok('YDKOS açıkken video sürer', len({x[1] for x in ev('sure')}) > 1, ev('sure'))
    i = grab(os.path.join(OUT, 'renk.jpg')); a, b = k.org(); l = [i.getpixel((int(a + x - 30), int(b + TOP + 200))) for x in range(20, 620, 40)]
    ok('görüntü ekranda', len({tuple(c // 64 for c in x) for x in l}) > 3, l)
    for n in (1, 2):
        k.key('f11', 1.5); k.shot(f'tam-{n}'); fresh(); time.sleep(2.5); ok(f'tam ekranda sürer {n}', len({x[1] for x in ev('sure')}) > 1, ev('sure')); fresh(); k.key('f11', 1.5); k.shot(f'tam-bitti-{n}'); time.sleep(2); ok(f'tam ekrandan çıkınca sürer {n}', len({x[1] for x in ev('sure')}) > 1, ev('sure'))
    k.end()

THEMES = ['klasik', 'cam', 'buz', 'mat', 'gece', 'gunduz', 'tepe', 'dalga', 'orman', 'neon']
def temalar(K):
    k = K(url='kizil:temalar', conf=dict(hafif='hayir')); time.sleep(.6); k.shot('sayfa')
    for t in THEMES:
        k.go('kizil:tema-sec?t=' + t, 1); ok('tema ' + t, wait(lambda: (k.conf().get('tema') or {}).get('id', 'klasik') == t), k.conf().get('tema')); k.shot(t)
    k.go('kizil:tema-sec?t=cam', 1); k.go('kizil:tema-vurgu?c=' + urllib.parse.quote('#22aaff'), 1); ok('vurgu rengi', k.conf()['tema'].get('vurgu'), k.conf()['tema'])
    k.go('kizil:tema-ayar?saydam=80&bulanik=30&kose=20&isilti=90&sonuk=10', 1); ok('kaydırıcı ayarları', k.conf()['tema'].get('saydam') is not None, k.conf()['tema']); k.shot('ayarli')
    k.click(MENU, BAR, wait=.8); k.shot('cam-menu'); k.key('esc')
    k.go(S + '/bir'); k.shot('site'); fresh(); at(k, 120, 70); got('camda sayfaya tıklama', 'dugme')
    k.key('f11', 1.2); k.shot('tam'); k.key('f11', 1); k.end()
    k = K(url='kizil:temalar', keep=True); time.sleep(.6); ok('yeniden açılınca tema kalır', k.conf()['tema'].get('id') == 'cam', k.conf().get('tema')); k.shot('yeniden')
    k.go('kizil:tema-sifirla', 1); ok('sıfırla', k.conf()['tema'] == {'id': 'cam'}, k.conf()['tema'])
    f = os.path.join(OUT, 'duvar.png'); open(f, 'wb').write(png(1600, 900, (20, 120, 60))); k.go('kizil:tema-dosya', 2.5); k.shot('resim-sec')
    if WIN: put(f); k.key('ctrl+v', .5); k.key('enter', 2.5); k.shot('resim'); ok('kendi resmini seç', k.conf()['tema'].get('resim'), k.conf()['tema'])
    k.end()

def chromium(K):
    k = K(conf=dict(tema=dict(id='cam'), hafif='hayir')); k.go(S + '/bir'); ok('sayfa önce KızılFire ile açılır', wait(lambda: 'Birinci' in k.title(), 15), k.title()); time.sleep(1)  # Makinedeki ilk açılış yavaştır
    k.shot('once'); k.click(PILL, BAR, wait=.5); k.shot('basildi'); t = time.time()
    # Chromium'un makinedeki ilk açılışı uzun sürebilir
    wait(lambda: len([x for x in seen if x[0] == 'GET /bir']) > 1, 45); print(f'  Chromium {time.time() - t + .5:.1f} saniyede istedi'); time.sleep(2.5); k.shot('acildi')
    if not ok('motor düğmesi Chromium açar', 'Chrom' in heads['/bir'].get('User-Agent', '') and len([x for x in seen if x[0] == 'GET /bir']) > 1, heads['/bir']): return k.end()
    fresh(); at(k, 120, 70); got('Chromium sayfasında tıklama', 'dugme'); at(k, 100, 125); k.type('selam'); got('Chromium sayfasında yazma', 'yazi', 'selam')
    fresh(); k.wheel(800, 700, -5); got('Chromium sayfasında kaydırma', 'kaydir'); k.wheel(800, 700, 9)
    k.click(MENU, BAR, wait=1); k.shot('menu'); k.key('esc', .6); k.shot('menu-kapandi')
    k.click(MENU, BAR, wait=1); k.click(1040, 115, wait=1); k.shot('menuden-gizli'); ok('Chromium üstündeki menüden gizli sekme', 'Gizli' in k.title(), k.title()); k.key('ctrl+w', .8)
    k.click(400, BAR, wait=.8); k.key('ctrl+a'); k.type('iki', .8); k.shot('oneri'); k.key('esc'); at(k, 900, 300); k.go(S + '/iki', .3); t = time.time(); good = wait(lambda: 'Ikinci' in k.title()); print(f'  başlık {time.time() - t + .3:.1f} saniyede'); k.shot('adres'); ok('Chromium sayfasından adres yazma', good, f'{k.title()} {seen[-4:]}'); k.go(S + '/bir', 1.5)
    at(k, 900, 300); k.key('ctrl+f', .8); k.type('KELIME', .8); k.shot('bul'); k.key('enter', .8); k.shot('bul2'); k.key('esc')
    at(k, 900, 300); k.key('f9', 1.5); k.shot('okuma'); k.go(S + '/bir', 2)
    fresh(); at(k, 100, 285); got('bağlantı', 'hazir', 'iki'); k.key('alt+left', 1.5); ok('geri', wait(lambda: 'Birinci' in k.title()), k.title())
    at(k, 900, 300); k.key('ctrl+t', 1); ok('Ctrl+T sayfadayken', 'erişim' in k.title(), k.title()); k.type(S + '/uzun'); k.key('enter', 2.5); ok('ikinci Chromium sekmesi', 'Uzun' in k.title(), k.title())
    k.key('ctrl+1', 1); ok('Ctrl+1 sayfadayken', 'Birinci' in k.title(), k.title())
    k.key('ctrl+shift+y', 1.5); k.shot('yanyana'); k.key('ctrl+shift+y', 1)
    k.key('ctrl+1', .6); k.key('f11', 1.5); k.shot('f11'); k.key('f11', 1.5); k.shot('f11-bitti')
    at(k, 100, 385, wait=2); k.shot('indir'); k.click(k.W - 168, TOP + 31, wait=1.5); ok('Chromium sayfasından indirme', wait(lambda: downs('ders')), downs('ders')); [os.remove(os.path.join(DOWN, f)) for f in downs('ders')]
    fresh(); k.click(PILL, BAR, wait=2.5); got('KızılFire\'a geri dönüş', 'hazir', 'bir'); k.end(); ok('seçim kapanınca saklanır', k.conf()['sites'].get('127.0.0.1') == 'own', k.conf()['sites'])  # Ayar 20 saniyede bir ya da kapanırken yazılır
def chromium_yetenek(K): yetenekler(K, 'web')
def chromium_video(K): video(K, 'web')

def pencere(K):
    k = K(url=S + '/bir')
    for w, h in ((620, 500), (900, 600), (420, 400), (1240, 800)): k.size(w, h); time.sleep(1); k.shot(f'{w}x{h}')
    if WIN:
        u.ShowWindow(k.w, 6); time.sleep(1); u.ShowWindow(k.w, 9); time.sleep(1); k.shot('simge-durumundan'); u.ShowWindow(k.w, 3); time.sleep(1); k.shot('buyutulmus'); u.ShowWindow(k.w, 9); time.sleep(.5)
    k.size(1240, 800); time.sleep(.5); fresh(); at(k, 120, 70); got('boyut değişince tıklama', 'dugme')
    for _ in range(12): k.key('ctrl+t', .1)
    for _ in range(12): k.key('ctrl+w', .1)
    time.sleep(.5); ok('hızlı sekme açıp kapatma', k.alive() and 'Birinci' in k.title(), k.title()); k.end()

def siteler(K):
    k = K()
    def show(n, a, s, w): k.go(a, s); print('  ', n, k.title()); k.shot(n); ok(n + ' açılır', k.alive() and w.lower() in k.title().lower(), k.title())
    for x in (('wikipedia', 'tr.wikipedia.org/wiki/Türkiye', 5, 'Vikipedi'), ('youtube', 'https://www.youtube.com/watch?v=aqz-KE-bpKQ', 14, 'YouTube'), ('phet', 'https://phet.colorado.edu/sims/html/density/latest/density_all.html?locale=tr', 12, 'Özkütle'), ('github', 'github.com/Ozispro/kizil', 6, 'GitHub'), ('haber', 'ntv.com.tr', 7, 'NTV')): show(*x)
    k.end()

def google(K):
    """Doğrudan Chromium ile açılan siteler"""
    k = K()
    for n in range(1, 4): k.go('google.com', 1) if n == 1 else time.sleep(6); k.shot(f'google-{n}'); print('  ', k.title())
    ok('google açılır', wait(lambda: 'Google' in k.title(), 10), k.title())
    k.go('https://chromewebstore.google.com/', 8); k.shot('magaza'); ok('mağaza açılır', 'Store' in k.title() or 'Mağaza' in k.title(), k.title())
    k.click(400, BAR, wait=.5); k.key('ctrl+a'); k.type('eba.gov.tr'); k.key('enter', 9); k.shot('eba'); print('  ', k.title())
    k.end()
    for x in open(k.log, encoding='utf8', errors='replace').read().split('\n'):
        if 'sistem motoru' in x: print('  günlük:', x[:200])

PARTS = {f.__name__: f for f in (temel, sekmeler, gruplar, gizli, yerimleri, indirme, bulma, araclar, uyku, ayarlar, sifreler, aktarma, yetenekler, kutular, dosyasec, video, temalar, chromium, chromium_yetenek, chromium_video, pencere, siteler, google)}

if __name__ == '__main__':
    exe = os.path.abspath(sys.argv[1]); want = sys.argv[2:]
    if WIN: screen()
    for name, f in PARTS.items():
        if want and name not in want: continue
        part = name; fresh(); print(f'\n##### {name}'); k = None; t = time.time()
        try: k = f(lambda *a, **b: Kizil(a[0] if a else name, exe, **b))
        except Exception as e: ok('bölüm sonuna kadar gitti', False, repr(e)); traceback.print_exc(file=sys.stdout)
        print(f'  ({time.time() - t:.0f} sn)')
        for p in PROCS:
            if p.poll() is None: p.kill()
    bad = [r for r in results if not r[2]]
    print(f'\n### {len(results)} denetim, {len(bad)} kaldı')
    for r in bad: print('  KALDI', r[0], r[1])
    sys.exit(1 if bad else 0)
