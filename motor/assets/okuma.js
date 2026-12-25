/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
(() => {
  const old = document.getElementById('kizil-reader');
  if (old) { old.remove(); document.documentElement.style.overflow = ''; return; }
  // En çok paragraf metni taşıyan kapsayıcıyı bul
  let best = null, top = 0; const score = new Map();
  for (const p of document.querySelectorAll('p')) {
    const n = p.innerText.trim().length; if (n < 40) continue;
    for (let e = p.parentElement, w = 1; e && w > 0.2; e = e.parentElement, w /= 2) { const s = (score.get(e) || 0) + n * w; score.set(e, s); if (s > top) { top = s; best = e; } }
  }
  if (!best) return;
  const host = document.createElement('div'); host.id = 'kizil-reader'; host.style.cssText = 'position:fixed;inset:0;z-index:2147483647';
  const r = host.attachShadow({ mode: 'open' }), box = document.createElement('div'), art = document.createElement('article');
  const css = new CSSStyleSheet();
  css.replaceSync('div{position:absolute;inset:0;overflow:auto;background:#0d0d12;color:#dcdce6}article{max-width:680px;margin:0 auto;padding:56px 24px 120px;font:19px/1.7 Georgia,serif}h1{font-size:34px;line-height:1.25}h2,h3{line-height:1.3;margin-top:1.6em}img{max-width:100%;height:auto;border-radius:8px}a{color:#ff6b84}pre{overflow:auto;background:#17171f;padding:14px;border-radius:8px;font-size:15px}blockquote{margin:0;padding-left:18px;border-left:3px solid #ff3355}');
  r.adoptedStyleSheets = [css];
  const h1 = document.createElement('h1'); h1.textContent = (document.querySelector('h1')?.innerText || document.title).trim(); art.append(h1);
  const OK = { P: 1, H2: 1, H3: 1, H4: 1, UL: 1, OL: 1, PRE: 1, BLOCKQUOTE: 1, IMG: 1, FIGURE: 1, TABLE: 1 };
  const walk = (e) => { for (const c of e.children) {
    if (['NAV', 'ASIDE', 'FOOTER', 'FORM', 'SCRIPT', 'STYLE', 'BUTTON'].includes(c.tagName) || !c.getClientRects().length) continue;
    if (OK[c.tagName]) { const k = c.cloneNode(true); k.querySelectorAll('script,style,button,iframe,form').forEach((x) => x.remove()); for (const x of [k, ...k.querySelectorAll('*')]) { x.removeAttribute('style'); x.removeAttribute('class'); } art.append(k); } else walk(c);
  } };
  walk(best); box.append(art); r.append(box); document.body.append(host); document.documentElement.style.overflow = 'hidden';
})();
