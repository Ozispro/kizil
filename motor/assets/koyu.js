/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
// Aydınlık sayfayı koyulaştırır: bütün sayfa ters çevrilir, resim ve videolar yeniden çevrilerek kendi renginde kalır
(() => {
  const on = __ACIK__, ID = 'kizil-koyu', D = document, root = D.documentElement;
  if (!root) return;
  D.getElementById(ID)?.remove();
  if (!on) return;
  const light = (e) => { const m = e && getComputedStyle(e).backgroundColor.match(/[\d.]+/g); if (!m || m[3] === '0') return null; return (m[0] * 0.3 + m[1] * 0.59 + m[2] * 0.11) > 110; };
  // Zaten koyu olan sayfaya dokunulmaz. Zemini yazılmamış sayfa beyazdır
  const go = () => {
    D.getElementById(ID)?.remove();
    if ((light(D.body) ?? light(root) ?? true) === false) return;
    const s = D.createElement('style'); s.id = ID;
    s.textContent = 'html{filter:invert(.92) hue-rotate(180deg)!important;background-color:#fff!important}img,video,picture>img,canvas,iframe,embed,object,[style*="background-image"]{filter:invert(1) hue-rotate(180deg)!important}[style*="background-image"] img,[style*="background-image"] video{filter:none!important}#kizil-reader{filter:invert(1) hue-rotate(180deg)!important}:fullscreen,:fullscreen video{filter:none!important}';
    (D.head || root).append(s);
  };
  if (D.body) go(); else addEventListener('DOMContentLoaded', go, { once: true });
})();
