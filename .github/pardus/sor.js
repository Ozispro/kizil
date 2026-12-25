// SPDX-License-Identifier: GPL-3.0-only
// yokla.sh "site@seçici,seçici": yalnız sorulan öğelerin yeri, ölçüleri ve onlara uygulanan kurallar. Yazı ve içerik basmaz.
// Seçicideki boşluk ^ ile yazılır
((ask) => {
  // Bazı siteler console.log'u susturur (Trello)
  const say = /K[iı]z[iı]l/i.test(navigator.userAgent) ? console.timeLog : console.log;
  const P = ['display', 'position', 'width', 'minWidth', 'maxWidth', 'height', 'minHeight', 'maxHeight', 'flex', 'flexDirection', 'gridTemplateColumns', 'gridTemplateRows', 'gridTemplateAreas', 'gridArea', 'justifyContent', 'alignItems', 'columnGap', 'margin', 'padding', 'overflowX', 'top', 'left', 'transform', 'clip', 'clipPath', 'opacity', 'visibility', 'fontSize', 'fontWeight', 'fontFamily', 'lineHeight', 'letterSpacing', 'backgroundImage', 'color', 'zIndex'];
  const name = (e) => e.localName + (e.id ? '#' + String(e.id).slice(0, 24) : '') + '.' + String(e.getAttribute('class') || '').trim().split(/\s+/).slice(0, 3).join('.').slice(0, 60);
  const path = (e) => { let q = ''; for (; e && e !== document.body; e = e.parentElement) q = '/' + e.localName + ':' + ([...e.parentElement.children].filter((x) => x.localName === e.localName).indexOf(e) + 1) + q; return q; };
  const said = new Set();
  const tell = (e, w) => {
    if (!e || said.has(e) || said.size > 40) return; said.add(e);
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    say('sor ' + w + ' ' + name(e) + ' [' + [r.x, r.y + scrollY, r.width, r.height].map((x) => Math.round(x)).join(',') + '] ' + P.map((p) => [p, String(s[p]).slice(0, 90)]).filter((x) => !/^(auto|none|normal|0px|visible|static|)$/.test(x[1])).map((x) => x.join(':')).join('; '));
    if (e !== document.body) say('?kural ' + path(e));
  };
  for (const q of ask.replace(/\^/g, ' ').split(',')) {
    let l = []; try { l = [...document.querySelectorAll(q)]; } catch (_) {}
    say('sor ' + q + ': ' + l.length + ' tane');
    for (const e of l.slice(0, 2)) { tell(e.parentElement, 'üst'); tell(e, 'öğe'); for (const c of [...e.children].slice(0, 6)) tell(c, 'iç'); }
  }
})('SORU');
