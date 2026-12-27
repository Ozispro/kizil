/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
(() => {
  if (window.top !== window || !window.ipc) return;
  const C = __AYAR__, ipc = window.ipc, post = ipc.postMessage.bind(ipc), S = JSON.stringify;
  const send = (o) => { try { post(S(o)); } catch {} };
  const tube = /(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname);
  // Pardus: YouTube'dan H.264 istenir. Akıllı tahtaların eski işlemcileri VP9 ve AV1'i yazılımla çözerken takılır
  if (tube && C.kit && !C.mac && window.MediaSource?.isTypeSupported('video/mp4; codecs="avc1.640028"')) {
    const slow = (x) => /vp0?9|av01/i.test(x);
    MediaSource.isTypeSupported = new Proxy(MediaSource.isTypeSupported, { apply: (t, a, b) => !slow(b[0]) && Reflect.apply(t, a, b) });
    HTMLMediaElement.prototype.canPlayType = new Proxy(HTMLMediaElement.prototype.canPlayType, { apply: (t, a, b) => slow(b[0]) ? '' : Reflect.apply(t, a, b) });
  }
  // YouTube: video öncesi reklamları oynatıcı yanıtından çıkarır. YouTube bu yüzden videoyu açmazsa sekme reklamlarla yeniden yüklenir
  let plain = false; try { plain = tube && sessionStorage.getItem('kizil-yt') === '1'; } catch {}
  if (C.ad && tube && !plain) {
    const cut = (o) => { if (o && typeof o === 'object') { for (const k of ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams']) if (k in o) delete o[k]; if (o.playerResponse) cut(o.playerResponse); if (Array.isArray(o)) o.forEach((x) => x?.playerResponse && cut(x)); } return o; };
    JSON.parse = new Proxy(JSON.parse, { apply: (t, a, b) => cut(Reflect.apply(t, a, b)) });
    Response.prototype.json = new Proxy(Response.prototype.json, { apply: (t, a, b) => Reflect.apply(t, a, b).then(cut) });
    // Listelerin arasındaki reklam kutuları
    const hide = () => { if (document.getElementById('kizil-yt')) return; const s = document.createElement('style'); s.id = 'kizil-yt'; s.textContent = 'ytd-ad-slot-renderer,ytd-in-feed-ad-layout-renderer,ytd-promoted-sparkles-web-renderer,ytd-display-ad-renderer,ytd-companion-slot-renderer,ytd-banner-promo-renderer,ytd-statement-banner-renderer,#masthead-ad,ytm-promoted-sparkles-web-renderer{display:none!important}'; (document.head || document.documentElement).append(s); };
    addEventListener('DOMContentLoaded', hide);
    let first; Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => first, set: (v) => { first = cut(v); } });
    // YouTube, reklam engelleyici açıkken videoyu reklam süresi kadar bekletebiliyor: neden beklendiği yazılır, istenirse reklamlarla açılır
    let still = 0, was = -1, video = '', began = false, note;
    const open = () => { try { sessionStorage.setItem('kizil-yt', '1'); } catch { return; } location.reload(); };
    const tell = (box) => {
      const d = document.createElement('div'), t = document.createElement('span'), b = document.createElement('button');
      t.textContent = 'Video birazdan başlar. YouTube, reklam engelleyici açıkken bekletebiliyor.'; b.textContent = 'Reklamlarla hemen aç';
      d.style.cssText = 'position:absolute;left:50%;bottom:76px;transform:translateX(-50%);z-index:70;display:flex;gap:14px;align-items:center;width:max-content;max-width:92%;box-sizing:border-box;padding:10px 10px 10px 18px;border-radius:12px;background:rgba(18,18,18,.94);color:#fff;font:15px/1.4 system-ui,sans-serif;text-align:left';
      b.style.cssText = 'flex:none;min-height:42px;padding:0 16px;border:0;border-radius:10px;background:#fff;color:#111;font:600 15px system-ui,sans-serif;cursor:pointer';
      for (const k of ['pointerdown', 'mousedown', 'mouseup', 'touchstart', 'touchend', 'dblclick', 'click']) d.addEventListener(k, (e) => { e.stopPropagation(); if (k === 'click' && e.target === b) open(); });
      d.append(t, b); box.append(d); return d;
    };
    const look = setInterval(() => {
      if (document.hidden) return;
      const path = location.pathname, box = /^\/(watch|shorts\/|live\/|embed\/)/.test(path) ? document.getElementById(path.startsWith('/shorts/') ? 'shorts-player' : 'movie_player') : null, v = box?.querySelector('video'), t = v ? v.currentTime : -1, id = path + location.search;
      if (id !== video) { video = id; began = false; still = 0; } else if (v && !v.paused && t > was && was >= 0) began = true;
      still = v && !began && !v.paused && !v.ended && v.readyState < 3 && t === was ? still + 1 : 0; was = t;
      if (still < 4) { note?.remove(); note = null; } else note ||= tell(box);
      if (still < 25 && !document.querySelector('ytd-enforcement-message-view-model')?.getClientRects().length) return;
      clearInterval(look); open();
    }, 1000);
  }
  // Reklam kutuları: resmi engellenen ya da "Reklam" etiketli bağlantı, boş ama tıklanabilir bir yer bırakmadan kalkar.
  // KızılFire'daki karşılığı src/ads.rs; ikisi aynı kuralı uygular.
  if (C.ad) {
    const label = (t) => /^\s*(reklam|sponsorlu|ad|ads|advertisement|sponsored|anzeige|publicidad|publicité)\s*$/i.test(t);
    const blocked = new WeakSet(), hidden = new Map(), box = /^(A|DIV|SECTION|ASIDE|CENTER|FIGURE|PICTURE|P|SPAN|LI|INS)$/;
    const sponsored = (e) => { if (!e.matches('a[href][rel~="sponsored" i]')) return false; const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT); while (w.nextNode()) if (label(w.currentNode.data)) return true; return false; };
    // 0 boş ya da yalnızca etiket, 1 reklam, 2 gerçek içerik
    const look = (n, d) => {
      if (n.nodeType === 3) return !n.data.trim() || label(n.data) ? 0 : 2;
      if (n.nodeType !== 1) return 0;
      const t = n.tagName;
      if (/^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|BR|SOURCE)$/.test(t)) return 0;
      if (t === 'IMG') return blocked.has(n) ? 1 : 2;
      if (t === 'A' && sponsored(n)) return 1;
      if (!box.test(t) || d > 9) return 2;
      let most = 0;
      for (let k = n.firstChild; k; k = k.nextSibling) { const h = look(k, d + 1); if (h === 2) return 2; if (h) most = h; }
      return most;
    };
    const hide = (e) => {
      if (look(e, 0) !== 1) return;
      for (let p; (p = e.parentElement) && box.test(p.tagName) && look(p, 0) === 1;) e = p;
      if (hidden.has(e)) return;
      hidden.set(e, [e.style.getPropertyValue('display'), e.style.getPropertyPriority('display')]);
      e.style.setProperty('display', 'none', 'important');
    };
    const scan = () => {
      // Sonradan gerçek içerik gelen kutu geri açılır
      for (const [e, v] of hidden) if (!e.isConnected) hidden.delete(e); else if (look(e, 0) !== 1) { hidden.delete(e); e.style.setProperty('display', ...v); }
      for (const e of document.querySelectorAll('a[href][rel~="sponsored" i]')) hide(e);
    };
    // Chromium, eklentinin engellediği resmi sayfadan kaldırır; yalnızca bozuk olan resim görünür kalır
    addEventListener('error', (e) => { const i = e.target; if (i?.tagName === 'IMG') setTimeout(() => { if (i.isConnected && !i.naturalWidth && getComputedStyle(i).display === 'none' && i.style.display !== 'none') { blocked.add(i); hide(i); } }, 0); }, true);
    let wait = 0;
    new MutationObserver(() => { wait ||= setTimeout(() => { wait = 0; scan(); }, 100); }).observe(document, { childList: true, subtree: true });
    addEventListener('DOMContentLoaded', scan);
  }
  // Adres çubuğu ve geri/ileri: sayfa kendi içinde gezinince de doğru kalsın
  const N = window.navigation, at = () => send({ t: 'yer', u: location.href, i: N?.currentEntry ? N.currentEntry.index : -1 });
  at();
  if (N) N.addEventListener('currententrychange', () => setTimeout(at, 0)); else { let l = location.href; setInterval(() => { if (location.href !== l) { l = location.href; at(); } }, 700); }
  addEventListener('pageshow', at);
  const icon = () => { const l = [...document.querySelectorAll('link[rel~="icon"]')].pop(), h = l ? l.href : location.origin.startsWith('http') ? location.origin + '/favicon.ico' : ''; if (h && h.length < 60000) send({ t: 'simge', u: h }); };
  addEventListener('DOMContentLoaded', icon);
  addEventListener('load', () => setTimeout(icon, 300));
  addEventListener('fullscreenchange', () => send({ t: 'tam', v: !!document.fullscreenElement }));
  // Akıcı video, kalite yükseltme, istatistikler: biri açıkken bir video oynayınca bu işlerin betiği istenir (akis.js, bu işlevin yerine geçer)
  const flow = Symbol.for('kizil.akis'), ask = () => { if (window[flow]?.n?.some((k) => k) && [...document.querySelectorAll('video')].some((v) => !v.paused && v.clientWidth > 200)) { removeEventListener('playing', ask, true); send({ t: 'akis' }); } };
  const turn = (n) => { turn.n = n; if (n.some((k) => k)) { addEventListener('playing', ask, true); ask(); } }; Object.defineProperty(window, flow, { value: turn, configurable: true }); turn(C.film);
  // Ses çalan arka plan sekmesi uyutulmaz
  let on = false; const sound = () => { const v = [...document.querySelectorAll('video,audio')].some((m) => !m.paused && !m.muted && m.volume > 0); if (v !== on) { on = v; send({ t: 'ses', v }); } };
  for (const e of ['play', 'pause', 'ended', 'volumechange']) addEventListener(e, sound, true);
  // Yan yana iki sayfada tıklanan bölüm öne geçer (gömülü çerçeveye tıklanınca pencere odağı kaybeder)
  addEventListener('pointerdown', (e) => { if (e.isTrusted) send({ t: 'odak' }); }, true);
  addEventListener('blur', () => setTimeout(() => { if (document.hasFocus() && document.activeElement?.tagName === 'IFRAME') send({ t: 'odak' }); }, 0));
  // Yarım kalmış yazısı olan sekme uyutulmaz
  let wrote = false; addEventListener('input', (e) => { if (e.isTrusted && !wrote) { wrote = true; send({ t: 'yazdi' }); } }, true);
  // Tarayıcı kısayolları (sekme aç, kapat, değiştir…)
  addEventListener('keydown', (e) => {
    if (!e.isTrusted) return;
    const n = e.keyCode, c = !e.altKey && (C.mac ? e.metaKey || e.ctrlKey && e.key === 'Tab' : e.ctrlKey);
    // keyCode, klavye düzeni ve ekran klavyesi ne olursa olsun doludur
    let k = e.altKey ? '' : n === 122 ? 'F' : n === 120 ? 'O' : !c ? '' : n === 9 ? '\t' : n >= 49 && n <= 57 && !e.shiftKey ? String.fromCharCode(n) : { 84: 'T', 87: 'W', 76: 'L', 72: 'H', 74: 'J', 68: 'D', 78: e.shiftKey && 'N', 89: e.shiftKey && 'Y', 65: e.shiftKey && 'A', 83: e.shiftKey && 'S' }[n] || '';
    // Bunları Chromium kendisi yapar; WebKit'te kısayol yoktur
    if (!k && C.kit) k = e.altKey ? !C.mac && !e.ctrlKey && !e.shiftKey && { 37: '<', 39: '>' }[n] || '' : n === 116 ? 'R' : !c ? '' : { 70: '/', 82: 'R', 187: '+', 107: '+', 189: '-', 109: '-', 48: '0', 96: '0' }[n] || '';
    if (!k) return;
    e.preventDefault(); e.stopImmediatePropagation();
    send({ t: 'tus', k, s: e.shiftKey });
  }, true);
})();
