// SPDX-License-Identifier: GPL-3.0-only
// yokla.sh ile gerçek sitede çalışır: boş kalan bölümlerin ve kaymayan sayfanın nedenini arar. Yazı ve içerik basmaz.
(() => {
  const w = (...a) => console.log('? ' + a.join(' ')), H = document.documentElement, B = document.body;
  const name = (e) => !e ? '-' : e.localName + (e.id ? '#' + String(e.id).slice(0, 24) : '') + '.' + String(e.getAttribute('class') || '').trim().split(/\s+/).slice(0, 4).join('.').slice(0, 70);
  const rect = (e) => { const r = e.getBoundingClientRect(); return [r.x, r.y + scrollY, r.width, r.height].map(Math.round).join(','); };
  const css = (e, ...k) => { const c = getComputedStyle(e); return k.map((x) => x + '=' + String(c[x]).slice(0, 60)).join(' '); };
  const T = (n, f) => { try { f(); } catch (e) { w(n, 'HATA', String(e).slice(0, 200)); } };
  T('kaydırma', () => {
    w('kaydırma', innerWidth, innerHeight, 'html', H.scrollHeight, rect(H), css(H, 'overflowY', 'height', 'position'), 'body', B.scrollHeight, rect(B), css(B, 'overflowY', 'height', 'position', 'top'));
    const l = [...document.querySelectorAll('body *')].filter((e) => e.scrollHeight > e.clientHeight + 40 && e.clientHeight > 300 && /auto|scroll/.test(getComputedStyle(e).overflowY)); l.slice(0, 4).forEach((e) => w('kayan', name(e), rect(e), e.scrollHeight));
    const tall = [...document.querySelectorAll('body *')].map((e) => [e.getBoundingClientRect().bottom + scrollY, e]).sort((a, b) => b[0] - a[0])[0]; if (tall) w('en alt', Math.round(tall[0]), name(tall[1]), css(tall[1], 'position'));
  });
  T('slayt', () => {
    const l = [...document.querySelectorAll('.swiper,.swiper-container,.slick-slider,.owl-carousel,.flickity-enabled,.splide,.glide,.keen-slider,.embla,[class*=carousel i],[class*=slider i],[class*=headline i],[class*=manset i]')].filter((e) => !e.parentElement.closest('.swiper,.swiper-container,.slick-slider,.owl-carousel,[class*=carousel i],[class*=slider i]'));
    w('slayt sayısı', l.length, 'Swiper', typeof G('Swiper'), 'jQuery', typeof G('jQuery'), 'slick', typeof G('jQuery')?.fn?.slick, 'owl', typeof G('jQuery')?.fn?.owlCarousel);
    for (const e of l.filter((e) => e.getBoundingClientRect().top + scrollY < 3500).slice(0, 9)) {
      w('slayt', name(e), rect(e), css(e, 'display', 'opacity', 'visibility', 'overflowX'));
      let k = e; for (let i = 0; i < 5 && (k = k.children[0]); i++) w('  '.repeat(i + 1), name(k), rect(k), k.children.length, css(k, 'display', 'position', 'opacity', 'visibility', 'transform'));
      const im = e.querySelector('img'); if (im) w('   ilk resim', rect(im), im.complete, im.naturalWidth, 'src=' + String(im.currentSrc || im.src).slice(0, 90), 'loading=' + im.loading, 'data-src=' + String(im.getAttribute('data-src')).slice(0, 60));
    }
  });
  function G(n) { return window[n]; }
  // Öğeye uyan kuralların yalnız ölçüyle ilgili bölümü
  function inside(e) { const o = []; const walk = (r) => { for (const x of r || []) { try { if (x.selectorText && e.matches(x.selectorText)) { const t = x.style.cssText.match(/(?:^|; ?)((?:display|grid|min-|max-|width|overflow|flex)[^;]*)/g); if (t) o.push(t.join('')); } } catch (_) {} if (x.cssRules && (!x.media || matchMedia(x.media.mediaText).matches)) walk(x.cssRules); } }; for (const s of document.styleSheets) { try { walk(s.cssRules); } catch (_) {} } return o.join(' | ').slice(0, 400); }
  T('resim', () => {
    const l = [...document.images].filter((i) => { const r = i.getBoundingClientRect(); return r.width > 30 && r.height > 30 && r.top + scrollY < 2500 && r.left < innerWidth && !i.naturalWidth; });
    w('resim', document.images.length, 'boş', l.length); l.slice(0, 8).forEach((i) => w('boş resim', name(i), rect(i), i.complete, 'src=' + String(i.src).slice(0, 90), 'srcset=' + String(i.srcset).slice(0, 60), 'loading=' + i.loading, i.closest('picture') ? 'picture ' + [...i.closest('picture').querySelectorAll('source')].map((s) => s.type + ' ' + s.media).join('|').slice(0, 90) : ''));
  });
  T('boşluk', () => {
    // İlk ekranlarda büyük ama içinde görünür hiçbir şey olmayan kutular
    const seen = (e) => { const c = getComputedStyle(e); return c.visibility !== 'hidden' && +c.opacity > 0.05; };
    const has = (e) => (e.localName === 'img' && e.naturalWidth) || /^(svg|canvas|video|iframe|input|textarea)$/.test(e.localName) || [...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim()) || getComputedStyle(e).backgroundImage !== 'none';
    let n = 0; for (const e of document.querySelectorAll('body *')) { if (n > 11) break; const r = e.getBoundingClientRect(); if (r.width < 260 || r.height < 140 || r.top + scrollY > 2600 || r.left >= innerWidth || r.right <= 0) continue; const all = [e, ...e.querySelectorAll('*')]; if (all.length > 600 || all.some((x) => { if (!has(x) || !seen(x)) return false; const q = x.getBoundingClientRect(); return q.width > 2 && q.height > 2 && q.left < innerWidth && q.right > 0; })) continue; if (e.parentElement?.$yok) { e.$yok = 1; continue; } e.$yok = 1; n++; w('boşluk', name(e), rect(e), 'içinde', all.length, css(e, 'display', 'position', 'opacity', 'visibility'), 'ilk çocuk', name(e.children[0]), e.children[0] ? css(e.children[0], 'display', 'opacity', 'visibility', 'transform') : ''); }
  });
  T('kapalı', () => { const f = [...document.querySelectorAll('body *')].filter((e) => { const r = e.getBoundingClientRect(); return r.width >= innerWidth * 0.9 && r.height >= innerHeight * 0.9 && /fixed/.test(getComputedStyle(e).position); }); f.slice(0, 3).forEach((e) => w('üstte', name(e), rect(e), css(e, 'opacity', 'visibility', 'zIndex', 'pointerEvents'))); });
  T('zincir', () => {
    // Ekrandan çok geniş kalan öğenin üstündekiler
    const e = [...document.querySelectorAll('body *')].find((x) => x.offsetWidth > 20000) || document.querySelector('.swiper-initialized'); if (!e) return;
    for (let k = e, i = 0; k && i < 14; k = k.parentElement, i++) w('geniş', name(k), rect(k), css(k, 'display', 'width', 'minWidth', 'maxWidth', 'flex', 'overflowX', 'gridTemplateColumns', 'gridTemplateAreas', 'position'), k.children.length, 'kural', inside(k));
  });
  T('sütun', () => {
    // Izgara sütunlarının eni ve onu veren kurallar
    const l = [...document.querySelectorAll('[class*="col-"]')].filter((e) => /col-(md|lg|xl)-\d/.test(e.className) && e.getBoundingClientRect().top + scrollY < 2500).slice(0, 5);
    for (const e of l) { w('sütun', name(e), rect(e), css(e, 'display', 'width', 'maxWidth', 'flex', 'boxSizing'), 'üst', name(e.parentElement), rect(e.parentElement), css(e.parentElement, 'display', 'flexWrap')); }
    const c = l[0] && [...l[0].classList].find((x) => /col-(md|lg|xl)-\d/.test(x)); if (!c) return;
    const walk = (r, m) => { for (const x of r || []) { if (x.selectorText?.split(',').some((q) => q.trim().endsWith('.' + c))) w('kural', m, x.selectorText.slice(0, 60), x.style.cssText.slice(0, 120)); if (x.cssRules) walk(x.cssRules, m + ' ' + (x.conditionText || x.media?.mediaText || x.name || '')); } };
    for (const s of document.styleSheets) { let r; try { r = s.cssRules; } catch (_) {} w('css', String(s.href).split('?')[0].slice(-50), s.media?.mediaText, s.disabled, r ? r.length : 'kapalı'); walk(r, ''); }
  });
  T('özel', () => { const d = [...new Set([...document.querySelectorAll('*')].map((e) => e.localName).filter((n) => n.includes('-')))]; if (d.length) w('özel öğe', d.length, 'tanımsız', d.filter((n) => !customElements.get(n)).slice(0, 14).join(' ')); });
})();
