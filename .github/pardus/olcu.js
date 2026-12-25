// SPDX-License-Identifier: GPL-3.0-only
// Sayfadaki öğelerin yerini ve biçimini basar: olcu.cjs iki tarayıcının çıktısını karşılaştırır. Yazı ve içerik basmaz.
(() => {
  // Bazı siteler console.log'u susturur (Trello)
  const say = /K[iı]z[iı]l/i.test(navigator.userAgent) ? console.timeLog : console.log;
  const P = ['display', 'position', 'visibility', 'opacity', 'float', 'boxSizing', 'fontSize', 'lineHeight', 'fontWeight', 'fontFamily', 'whiteSpace', 'color', 'backgroundColor', 'overflowX', 'overflowY', 'flexGrow', 'flexShrink', 'flexBasis', 'flexDirection', 'flexWrap', 'alignItems', 'alignSelf', 'justifyContent', 'gridTemplateColumns', 'gridTemplateRows', 'columnGap', 'rowGap', 'marginTop', 'marginRight', 'marginBottom', 'marginLeft', 'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft', 'borderTopWidth', 'minWidth', 'maxWidth', 'minHeight', 'maxHeight', 'top', 'left', 'right', 'bottom', 'zIndex', 'transform', 'objectFit', 'aspectRatio', 'textAlign', 'verticalAlign', 'textTransform', 'letterSpacing', 'textIndent', 'backgroundSize', 'filter', 'borderTopLeftRadius', 'webkitTextFillColor'];
  const out = [], name = (e) => e.localName + (e.id ? '#' + String(e.id).slice(0, 24) : '') + '.' + String(e.getAttribute('class') || '').trim().split(/\s+/).slice(0, 3).join('.').slice(0, 60);
  const walk = (e, k) => {
    const n = {};
    // Gölge kökü olan öğenin kendi çocukları (yuvalara konanlar) "~" ile ayrılır
    for (const [c, p] of e.shadowRoot ? [...[...e.shadowRoot.children].map((c) => [c, '']), ...[...e.children].map((c) => [c, '~'])] : [...e.children].map((c) => [c, ''])) {
      const t = p + c.localName, i = n[t] = (n[t] || 0) + 1; if (/^~?(script|style|noscript|template|link|meta|br|option)$/.test(t) && !c.getBoundingClientRect().height || out.length > 5000) continue;
      const r = c.getBoundingClientRect(), y = r.y + scrollY; if (y > 5000 && getComputedStyle(c).position !== 'fixed') continue;
      const q = k + '/' + t + ':' + i, s = getComputedStyle(c); if (s.display === 'none') continue;
      out.push([q, name(c), Math.round(r.x), Math.round(y), Math.round(r.width), Math.round(r.height), P.map((p) => String(s[p]).slice(0, 60)), (c.currentSrc || (t === 'img' && c.src) || '').slice(0, 80), [...c.childNodes].some((x) => x.nodeType === 3 && x.data.trim()) ? 1 : 0]);
      if (c.namespaceURI !== 'http://www.w3.org/2000/svg') walk(c, q);
    }
  };
  walk(document.body, '');
  // Satırlar bin harfte kesilir: parça parça
  const t = JSON.stringify([P, innerWidth, innerHeight, document.documentElement.scrollHeight, document.documentElement.scrollWidth, out]);
  for (let i = 0; i < t.length; i += 900) say('@' + t.slice(i, i + 900) + '@');
})();
