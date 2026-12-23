/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
(() => {
  if (window.top !== window || !window.ipc) return;
  const C = __AYAR__, ipc = window.ipc, post = ipc.postMessage.bind(ipc), S = JSON.stringify;
  const send = (o) => { try { post(S(o)); } catch {} };
  // YouTube: video öncesi reklamları oynatıcı yanıtından çıkarır
  if (C.ad && /(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) {
    const cut = (o) => { if (o && typeof o === 'object') { for (const k of ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams']) if (k in o) delete o[k]; if (o.playerResponse) cut(o.playerResponse); if (Array.isArray(o)) o.forEach((x) => x?.playerResponse && cut(x)); } return o; };
    JSON.parse = new Proxy(JSON.parse, { apply: (t, a, b) => cut(Reflect.apply(t, a, b)) });
    Response.prototype.json = new Proxy(Response.prototype.json, { apply: (t, a, b) => Reflect.apply(t, a, b).then(cut) });
    // Listelerin arasındaki reklam kutuları
    const hide = () => { if (document.getElementById('kizil-yt')) return; const s = document.createElement('style'); s.id = 'kizil-yt'; s.textContent = 'ytd-ad-slot-renderer,ytd-in-feed-ad-layout-renderer,ytd-promoted-sparkles-web-renderer,ytd-display-ad-renderer,ytd-companion-slot-renderer,ytd-banner-promo-renderer,ytd-statement-banner-renderer,#masthead-ad,ytm-promoted-sparkles-web-renderer{display:none!important}'; (document.head || document.documentElement).append(s); };
    addEventListener('DOMContentLoaded', hide);
    let first; Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => first, set: (v) => { first = cut(v); } });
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
  // Ses çalan arka plan sekmesi uyutulmaz
  let on = false; const sound = () => { const v = [...document.querySelectorAll('video,audio')].some((m) => !m.paused && !m.muted && m.volume > 0); if (v !== on) { on = v; send({ t: 'ses', v }); } };
  for (const e of ['play', 'pause', 'ended', 'volumechange']) addEventListener(e, sound, true);
  // Yan yana iki sayfada tıklanan bölüm öne geçer (gömülü çerçeveye tıklanınca pencere odağı kaybeder)
  addEventListener('pointerdown', (e) => { if (e.isTrusted) send({ t: 'odak' }); }, true);
  addEventListener('blur', () => setTimeout(() => { if (document.hasFocus() && document.activeElement?.tagName === 'IFRAME') send({ t: 'odak' }); }, 0));
  // Tarayıcı kısayolları (sekme aç, kapat, değiştir…)
  addEventListener('keydown', (e) => {
    if (!e.isTrusted) return;
    const n = e.keyCode, c = !e.altKey && (C.mac ? e.metaKey || e.ctrlKey && e.key === 'Tab' : e.ctrlKey);
    // keyCode, klavye düzeni ve ekran klavyesi ne olursa olsun doludur
    let k = e.altKey ? '' : n === 122 ? 'F' : !c ? '' : n === 9 ? '\t' : n >= 49 && n <= 57 && !e.shiftKey ? String.fromCharCode(n) : { 84: 'T', 87: 'W', 76: 'L', 72: 'H', 74: 'J', 68: 'D', 78: e.shiftKey && 'N', 89: e.shiftKey && 'Y' }[n] || '';
    // Bunları Chromium kendisi yapar; WebKit'te kısayol yoktur
    if (!k && C.kit) k = e.altKey ? !C.mac && !e.ctrlKey && !e.shiftKey && { 37: '<', 39: '>' }[n] || '' : n === 116 ? 'R' : !c ? '' : { 70: '/', 82: 'R', 187: '+', 107: '+', 189: '-', 109: '-', 48: '0', 96: '0' }[n] || '';
    if (!k) return;
    e.preventDefault(); e.stopImmediatePropagation();
    send({ t: 'tus', k, s: e.shiftKey });
  }, true);
})();
