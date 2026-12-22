/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
(() => {
  if (window.top !== window || window.__kizil) return;
  Object.defineProperty(window, '__kizil', { value: 1 });
  const C = __CFG__;
  const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch {} };
  // YouTube: video öncesi reklamları oynatıcı yanıtından çıkarır
  if (C.yt && /(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) {
    const cut = (o) => { if (o && typeof o === 'object') { for (const k of ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams']) if (k in o) delete o[k]; if (o.playerResponse) cut(o.playerResponse); if (Array.isArray(o)) o.forEach((x) => x?.playerResponse && cut(x)); } return o; };
    JSON.parse = new Proxy(JSON.parse, { apply: (t, a, b) => cut(Reflect.apply(t, a, b)) });
    Response.prototype.json = new Proxy(Response.prototype.json, { apply: (t, a, b) => Reflect.apply(t, a, b).then(cut) });
    let first; Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => first, set: (v) => { first = cut(v); } });
  }
  const icon = () => {
    const l = [...document.querySelectorAll('link[rel~="icon"]')].pop();
    const h = l ? l.href : (location.origin.startsWith('http') ? location.origin + '/favicon.ico' : '');
    if (h && h.length < 60000) send({ t: 'icon', v: h });
  };
  addEventListener('DOMContentLoaded', icon);
  addEventListener('load', () => setTimeout(icon, 300));
  let st;
  addEventListener('scroll', () => { clearTimeout(st); st = setTimeout(() => send({ t: 'scroll', v: scrollY }), 400); }, { passive: true });
  addEventListener('pointerdown', (e) => { if (e.isTrusted) send({ t: 'focus' }); }, { capture: true, passive: true });
  let dirty = false;
  addEventListener('input', (e) => { if (!dirty && e.isTrusted && (e.target.matches?.('textarea') || e.target.isContentEditable)) { dirty = true; send({ t: 'dirty' }); } }, true);
  addEventListener('change', (e) => { if (!dirty && e.isTrusted && e.target.type === 'file') { dirty = true; send({ t: 'dirty' }); } }, true);
  addEventListener('wheel', (e) => {
    if (e.ctrlKey && e.isTrusted) { e.preventDefault(); send({ t: 'zoom', v: e.deltaY < 0 ? 1 : -1 }); }
  }, { passive: false });
  // Fare hareketleri: sağ tuş basılı + sol = geri, sağ = ileri, aşağı = yeni sekme, yukarı = yenile
  if (C.gestures) {
    let g = null, did = false;
    addEventListener('mousedown', (e) => { if (e.button === 2 && e.isTrusted) { g = [e.clientX, e.clientY]; did = false; } }, true);
    addEventListener('mouseup', (e) => {
      if (e.button !== 2 || !g) return;
      const dx = e.clientX - g[0], dy = e.clientY - g[1]; g = null;
      if (Math.hypot(dx, dy) < 60) return;
      did = true;
      if (Math.abs(dx) > Math.abs(dy)) dx < 0 ? history.back() : history.forward();
      else if (dy > 0) send({ t: 'newtab' }); else location.reload();
    }, true);
    addEventListener('contextmenu', (e) => { if (did) { e.preventDefault(); e.stopPropagation(); did = false; } }, true);
  }
  if (C.keys) addEventListener('keydown', (e) => {
    const ctrl = C.mac ? e.metaKey || (e.ctrlKey && e.key === 'Tab') : e.ctrlKey;
    if (!e.isTrusted || !(ctrl || e.altKey || /^F\d+$/.test(e.key))) return;
    if (['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) return;
    send({ t: 'key', k: e.keyCode, c: ctrl, s: e.shiftKey, a: e.altKey });
    if (ctrl && [84, 87, 72, 74, 76, 68, 32, 9, 187, 189, 48].includes(e.keyCode)) e.preventDefault();
  }, true);
})();
