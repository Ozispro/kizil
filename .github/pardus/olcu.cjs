// SPDX-License-Identifier: GPL-3.0-only
// olcu.cjs adres bizim-çıktı.txt [resim.jpg]: aynı sayfayı Chrome'da ölçer, ayrılan yerlerin kökünü basar
// olcu.cjs --kural istek.json bizim-çıktı.txt: aynı öğelere bizde uygulanan kuralları Chrome'unkilerle karşılaştırır
const { chromium } = require(process.env.OYUN || 'playwright-core'), fs = require('fs');
const read = (l) => { try { const p = JSON.parse(l.filter((x) => /^@.*@$/s.test(x)).map((x) => x.slice(1, -1)).join('')); return [p.slice(0, 5), new Map(p[5].map((r) => [r[0], r]))]; } catch (_) { return [null, new Map()]; } };
const keep = /^(display|position|float|clear|box-sizing|width|height|(min|max)-(width|height)|flex.*|grid.*|align-.*|justify-.*|place-.*|order|(row-|column-)?gap|margin.*|padding.*|top|right|bottom|left|inset.*|aspect-ratio|object-.*|overflow.*|white-space|word-.*|text-(wrap|indent|align|transform)|line-height|font.*|letter-spacing|vertical-align|columns?|column-.*|contain.*|content|transform|translate|zoom|visibility|writing-mode|direction|-webkit-(box|line).*)$/;
const plain = (s) => s.replace(/!important/g, '').replace(/^-webkit-/, '').replace(/\s+/g, '').replace(/"/g, "'").toLowerCase();
if (process.argv[2] === '--kural') {
  const ask = JSON.parse(fs.readFileSync(process.argv[3], 'utf8')), ours = new Map();
  for (const l of fs.readFileSync(process.argv[4], 'utf8').split('\n')) { const m = l.match(/^kural (\/\S*) (.*)$/); if (m) (ours.get(m[1]) || ours.set(m[1], []).get(m[1])).push(m[2]); }
  let n = 0; for (const { k, t, l } of ask) {
    const o = ours.get(k); if (!o || n > 24) continue;
    const has = new Set(o.flatMap((r) => r.split(';').map(plain))), all = new Set(l.flatMap((r) => r.d.map(plain))), cut = (s) => s.slice(0, 260);
    const no = l.map((r) => [r.s, r.d.filter((x) => !has.has(plain(x)))]).filter((r) => r[1].length).map(([s, d]) => `${s}{${d.join(';')}}`), more = o.filter((r) => !r.split(';').some((x) => all.has(plain(x))) && r.split(';').some((x) => keep.test(x.split(':')[0]))).map((r) => `{${r.slice(0, 120)}}`);
    if (no.length) { n++; console.log(`kural eksik ${t}: ${cut(no.join(' '))}`); } if (more.length) { n++; console.log(`kural fazla ${t}: ${cut(more.join(' '))}`); }
  }
  process.exit(0);
}
(async () => {
  const [, , url, file, pic] = process.argv, L = [];
  const b = await chromium.launch(process.env.OYUN ? {} : { channel: 'chrome' }), p = await b.newPage({ viewport: { width: 1240, height: 786 }, locale: 'tr-TR' });
  let wrong = 0; p.on('pageerror', (e) => { if (wrong++ < 8) console.log('krom sayfa hatası', String(e && e.message || e).split('\n')[0].slice(0, 160)); });
  p.on('console', (m) => { if (m.text().startsWith('@')) L.push(m.text()); });
  try { await p.goto(url, { waitUntil: 'domcontentloaded', timeout: 25000 }); } catch (e) { console.log('krom hata', String(e).slice(0, 200)); }
  await p.waitForTimeout(+process.env.BEKLE || 9000);
  if (pic) await p.screenshot({ path: pic, type: 'jpeg', quality: 60 }).catch(() => {});
  try { await p.evaluate(fs.readFileSync(__dirname + '/olcu.js', 'utf8')); } catch (e) { console.log('krom hata', String(e).slice(0, 200)); }
  await p.waitForTimeout(500);
  const [ph, H] = read(L), [pb, B] = read(fs.readFileSync(file, 'utf8').split('\n').map((x) => x.replace(/^konsol: /, '')));
  if (!ph || !pb) { console.log('ölçü yok: biz', !!pb, 'krom', !!ph); process.exit(0); }
  const P = ph[0], up = (k) => k.slice(0, k.lastIndexOf('/')), box = (r) => r.slice(2, 6).join(','), near = (a, b, t = 2) => Math.abs(a - b) <= t;
  console.log(`pencere biz ${pb.slice(1)} krom ${ph.slice(1)} öğe biz ${B.size} krom ${H.size} ortak ${[...H.keys()].filter((k) => B.has(k)).length}`);
  const size = (k) => { const a = B.get(k), c = H.get(k); return a && c && near(a[4], c[4]) && near(a[5], c[5]); }, kids = new Map();
  for (const k of new Set([...H.keys(), ...B.keys()])) { const u = up(k); kids.has(u) ? kids.get(u).push(k) : kids.set(u, [k]); }
  const css = (a, c) => P.map((p, i) => a[6][i] === c[6][i] ? '' : `${p}: ${a[6][i]} | ${c[6][i]}`).filter(Boolean).slice(0, 9).join('; ');
  // Boyu ayrılan öğelerden, içindekilerin hiçbiri ayrılmayanlar: fark orada doğmuştur
  const S = [], ask = new Map();
  for (const [k, c] of H) { const a = B.get(k); if (!a || size(k)) continue; const l = kids.get(k) || []; const dw = Math.abs(a[4] - c[4]), dh = Math.abs(a[5] - c[5]); const wide = !near(a[4], c[4]) && (B.get(up(k)) ? near(B.get(up(k))[4], H.get(up(k))[4]) : true); if (l.some((x) => B.has(x) && H.has(x) && !size(x)) && !wide) continue; S.push([dw * Math.max(c[5], 20) + dh * Math.max(c[4], 20), k, a, c, l.filter((x) => !B.has(x)).length, l.filter((x) => !H.has(x)).length]); }
  S.sort((x, y) => y[0] - x[0]); const seen = {}; let n = 0;
  for (const [, k, a, c, m, e] of S) { const g = a[1] + box(a).split(',').slice(2) + box(c).split(',').slice(2); if (seen[g]) continue; seen[g] = 1; if (++n > 22) break; const u = H.get(up(k)); ask.set(k, c[1]); console.log(`boy ${c[1]} biz ${box(a)} krom ${box(c)} yazı ${c[8]} ${m ? 'eksik ' + m : ''} ${e ? 'fazla ' + e : ''} [${c[6][0]} ${c[6][1]}] üst ${u ? u[1] + ' ' + u[6][0] : '-'} {${css(a, c)}} ${c[7]}`); }
  // Boyu aynı, üstüne göre yeri ayrı; öndeki kardeşi de yerinde
  n = 0; for (const [k, c] of H) { const a = B.get(k), u = up(k), ua = B.get(u), uc = H.get(u); if (!a || !ua || !size(k) || !c[4] || !c[5]) continue; const f = (r, q) => [r[2] - q[2], r[3] - q[3]], [x, y] = f(a, ua), [X, Y] = f(c, uc); if (near(x, X, 3) && near(y, Y, 3)) continue; const l = kids.get(u).filter((q) => H.has(q)), i = l.indexOf(k), o = l[i - 1]; if (o && (!B.has(o) || !size(o) || !near(B.get(o)[2] - ua[2], H.get(o)[2] - uc[2], 3) || !near(B.get(o)[3] - ua[3], H.get(o)[3] - uc[3], 3))) continue; if (!size(u) && l.some((q) => !size(q))) continue; if (seen['y' + c[1]]) continue; seen['y' + c[1]] = 1; if (++n > 14) break; ask.set(k, c[1]); console.log(`yer ${c[1]} ${c[4]}x${c[5]} biz ${x},${y} krom ${X},${Y} [${c[6][0]} ${c[6][1]}] üst ${uc[1]} ${uc[6][0]} {${css(a, c)}}`); }
  n = 0; for (const [t, X, Y] of [['bizde yok', H, B], ['kromda yok', B, H]]) { n = 0; for (const [k, c] of [...X].filter(([k, c]) => !Y.has(k) && (Y.has(up(k)) || !up(k)) && c[4] * c[5] > 900).sort((a, b) => b[1][4] * b[1][5] - a[1][4] * a[1][5])) { if (++n > 9) break; console.log(`${t} ${c[1]} ${box(c)} [${c[6][0]} ${c[6][1]}] üst ${up(k) ? X.get(up(k))[1] : 'body'}`); } }
  // Hesaplanan biçimi en çok ayrılan özellikler
  const D = {}; for (const [k, c] of H) { const a = B.get(k); if (a) P.forEach((p, i) => { if (a[6][i] !== c[6][i] && !(parseFloat(a[6][i]) && Math.abs(parseFloat(a[6][i]) - parseFloat(c[6][i])) < 1.5)) { const d = D[p] = D[p] || [0, {}]; d[0]++; const g = a[6][i] + ' | ' + c[6][i]; (d[1][g] = d[1][g] || [0, c[1]])[0]++; } }); }
  for (const [p, d] of Object.entries(D).sort((a, b) => b[1][0] - a[1][0]).slice(0, 26)) console.log(`biçim ${p} ${d[0]}: ` + Object.entries(d[1]).sort((a, b) => b[1][0] - a[1][0]).slice(0, 3).map(([g, v]) => `${v[0]}× ${g} (${v[1]})`).join(' ; '));
  // Ayrılan öğelere ve üstlerine Chrome'da uygulanan yerleşim kuralları
  const cdp = await p.context().newCDPSession(p), told = new Set(), told2 = [];
  try {
    await cdp.send('DOM.enable'); await cdp.send('CSS.enable'); await cdp.send('DOM.getDocument');
    const rules = async (k) => {
      const r = await cdp.send('Runtime.evaluate', { expression: `(() => { let e = document.body; for (const q of ${JSON.stringify(k)}.split('/').filter(Boolean)) { const m = q.match(/^(.*):(\\d+)$/); let n = +m[2]; const own = m[1][0] === '~'; e = [...(own ? e : e.shadowRoot || e).children].find((c) => c.localName === m[1].slice(own ? 1 : 0) && !--n); if (!e) return null } return e })()` });
      if (!r.result.objectId) return '';
      const { nodeId } = await cdp.send('DOM.requestNode', { objectId: r.result.objectId }), m = await cdp.send('CSS.getMatchedStylesForNode', { nodeId });
      const put = (st) => st.cssProperties.filter((x) => x.text && !x.disabled && keep.test(x.name)).map((x) => `${x.name}:${x.value}`).join(';');
      told2.push({ k, t: (H.get(k) || [])[1], l: (m.matchedCSSRules || []).filter((x) => x.rule.origin === 'regular').map(({ rule: q }) => ({ s: q.selectorList.text.slice(0, 80), d: q.style.cssProperties.filter((x) => x.text && !x.disabled && keep.test(x.name)).map((x) => `${x.name}:${x.value}`) })) });
      const l = (m.matchedCSSRules || []).filter((x) => x.rule.origin === 'regular').map(({ rule: q }) => { const t = put(q.style); return t && [...(q.media || []).filter((x) => x.source !== 'linkedSheet').map((x) => '@' + x.text), ...(q.containerQueries || []).map((x) => '@kap ' + x.text), q.selectorList.text.slice(0, 60)].join(' ') + '{' + t + '}'; });
      if (m.inlineStyle) l.push('style{' + put(m.inlineStyle) + '}');
      return l.filter((x) => x && !x.endsWith('{}')).join(' ');
    };
    for (const [k, t] of [...ask].slice(0, 26)) for (const q of [up(k), k]) if (q && !told.has(q)) { told.add(q); const l = await rules(q); if (l) console.log(`kural ${q === k ? '' : 'üst '}${q === k ? t : (H.get(q) || [])[1]}: ${l.slice(-900)}`); }
    if (process.env.ISTEK) { fs.writeFileSync(process.env.ISTEK + '.json', JSON.stringify(told2)); fs.writeFileSync(process.env.ISTEK + '.js', told2.map((x) => `console.timeLog(${JSON.stringify('?kural ' + x.k)});`).join('\n')); }
  } catch (e) { console.log('kural okunamadı', String(e).slice(0, 160)); }
  process.exit(0);
})();
