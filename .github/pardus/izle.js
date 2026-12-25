// SPDX-License-Identifier: GPL-3.0-only
// yokla.sh "~site": sayfanın betiklerinden önce çalışır (KızılFire'da ve Chrome'da), yarıda kalan bir sayfanın neyi
// beklediğini gösterir: hangi öğeler kuruldu, hangi olaylar beklendi, hangileri geldi, hangi kod durmadan yineleniyor.
(() => {
  const say = /K[iı]z[iı]l/i.test(navigator.userAgent) ? console.timeLog.bind(console) : console.log.bind(console), t0 = Date.now(), later = setTimeout.bind(window);
  let n = 0; const w = (...a) => { if (n++ < 260) say('? ' + (Date.now() - t0) + ' ' + a.join(' ')); };
  const src = (f) => { try { return Function.prototype.toString.call(typeof f === 'function' ? f : f.handleEvent).slice(0, 900).replace(/\s+/g, ' ').slice(0, 260); } catch (_) { return typeof f; } };
  const name = (e) => e === window ? 'window' : e === document ? 'document' : !e ? '-' : e.localName ? e.localName + ' ' + String(e.src || e.href || e.className || '').slice(0, 70).replace(/\n/g, ' ') : e.constructor?.name;
  const KIND = /^(load|error|abort|canplay|canplaythrough|loadedmetadata|loadeddata|loadingdone|readystatechange|message|DOMContentLoaded|transitionend|animationend)$/, top = window === window.top;
  if (!top) return;
  window.addEventListener('error', (e) => w('HATA', e.message, String(e.error?.stack).slice(0, 500)), true);
  window.addEventListener('unhandledrejection', (e) => w('RET', String(e.reason?.stack || e.reason).slice(0, 500)));
  const add = EventTarget.prototype.addEventListener;
  const wrapAdd = (P) => { const a = P.addEventListener; if (!a || a.$iz) return; const f = function (k, h, o) { if (KIND.test(k)) { w('dinler', k, name(this)); add.call(this, k, () => w('GELDİ', k, name(this)), o); } return a.call(this, k, h, o); }; f.$iz = 1; P.addEventListener = f; };
  wrapAdd(EventTarget.prototype); wrapAdd(window); wrapAdd(document);
  const seen = {}, make = Document.prototype.createElement;
  Document.prototype.createElement = function (k, o) { const e = make.call(this, k, o); seen[k] = (seen[k] || 0) + 1; if (/^(link|script|img|audio|video|iframe|object|embed)$/i.test(k) && seen[k] < 25) { w('kurdu', k); for (const z of ['load', 'error']) add.call(e, z, () => w('GELDİ', z, name(e))); later(() => w('  sonra', k, name(e), 'onload=' + src(e.onload), e.isConnected ? 'belgede' : 'belgede değil'), 30); } return e; };
  const I = window.Image; if (I) { window.Image = function (a, b) { const e = new I(a, b); for (const z of ['load', 'error']) add.call(e, z, () => w('GELDİ', z, name(e))); w('kurdu Image'); return e; }; window.Image.prototype = I.prototype; }
  const xo = XMLHttpRequest.prototype.open; XMLHttpRequest.prototype.open = function (m, u, ...r) { w('xhr', m, String(u).slice(-70)); add.call(this, 'loadend', () => w('xhr bitti', this.status, String(u).slice(-50))); return xo.call(this, m, u, ...r); };
  if (window.fetch) { const f = window.fetch; window.fetch = function (u, o) { w('fetch', String(u?.url || u).slice(-70)); return f.call(this, u, o); }; }
  const F = document.fonts; if (F) for (const k of ['load', 'check', 'add']) { const f = F[k]; if (f) try { F[k] = function (...a) { const r = f.apply(F, a); w('fonts.' + k, a.map(String).join(',').slice(0, 80), k === 'check' ? r : ''); r?.then?.((x) => w('fonts.' + k + ' bitti', x?.length), (e) => w('fonts.' + k + ' olmadı', e)); return r; }; } catch (_) {} }
  const polls = new Map(); for (const k of ['setTimeout', 'setInterval', 'requestAnimationFrame']) { const f = window[k]; window[k] = function (h, ...a) { const s = k + ' ' + (k[0] === 'r' ? '' : a[0]) + ' ' + src(h); polls.set(s, (polls.get(s) || 0) + 1); return f.call(window, h, ...a); }; }
  const vp = HTMLMediaElement.prototype, pl = vp.play; vp.play = function () { w('play', name(this)); const r = pl.call(this); r?.then?.(() => w('play oldu'), (e) => w('play olmadı', e)); return r; };
  // Tıklamadan sonra her saniye: çalan ya da yüklenen ses ve videolar
  const media = new Set(); for (const k of ['play', 'load']) { const f = vp[k]; vp[k] = function () { media.add(this); return f.call(this); }; }
  let hit = 0; add.call(window, 'click', () => { if (hit++) return; const t1 = Date.now(); for (let i = 0; i < 12; i++) later(() => { n = 0; w('an +' + (Date.now() - t1), [...media].filter((e) => e.src || e.currentSrc).map((e) => name(e).slice(-40) + ' t=' + e.currentTime.toFixed(1) + '/' + (+e.duration).toFixed(1) + ' hazır=' + e.readyState + (e.paused ? ' durdu' : ' çalıyor') + (e.error ? ' hata=' + e.error.message : '')).slice(0, 8).join(' | ')); }, 400 + i * 700); }, true);
  // Sonda: en çok yinelenen zamanlayıcılar ve oynatıcı kodunun yükleme bölümleri
  later(async () => {
    n = 0; w('kurulan', JSON.stringify(seen)); [...polls].sort((a, b) => b[1] - a[1]).slice(0, 14).forEach(([s, c]) => w('zamanlayıcı', c + '×', s));
    [...document.querySelectorAll('svg')].filter((e) => e.getBoundingClientRect().width).slice(0, 4).forEach((e) => { const k = e.querySelector('path,use,circle,rect') || e, c = getComputedStyle(k); w('svg', e.outerHTML.replace(/\s+/g, ' ').slice(0, 420), 'fill=' + c.fill, 'stroke=' + c.stroke, 'color=' + c.color, 'opacity=' + c.opacity); });
    [...document.querySelectorAll('video')].slice(0, 3).forEach((e) => w('video', e.currentSrc.slice(-90), e.readyState, 'hata=' + e.error?.message, e.videoWidth, e.paused, [...e.querySelectorAll('source')].map((s) => s.type + ' ' + s.src.slice(-60)).join('|')));
    const s = [...document.scripts].find((x) => /player\.js/.test(x.src)); if (!s) return;
    const t = await (await fetch(s.src)).text();
    for (const k of ['.fonts', 'FontFace', 'cssRules', 'styleSheets', 'readyState', 'offsetWidth!=', 'stylesheet', 'preloader', 'launch-screen', 'getBBox', 'MutationObserver', 'IntersectionObserver', 'ResizeObserver', 'fontFamily', 'slide1', '.css"', 'canPlayType']) { let i = -1, c = 0; while ((i = t.indexOf(k, i + 1)) >= 0 && c++ < 4) w('kod', k, '«' + t.slice(Math.max(0, i - 260), i + 260).replace(/\s+/g, ' ') + '»'); }
  }, 8000);
})();
