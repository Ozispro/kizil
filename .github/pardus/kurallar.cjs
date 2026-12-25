// SPDX-License-Identifier: GPL-3.0-only
// Sitenin stil dosyalarını Chrome ile KızılFire'da ayrı ayrı ayrıştırır, kural ağacının ilk ayrıldığı yerleri yazar:
//   node kurallar.cjs ADRES KIZIL_MOTOR
// Çıktıda yalnız kural adları ve ayrılan yerin çevresindeki kısa bir parça vardır
const { chromium } = require('playwright-core'), http = require('http'), { execFile } = require('child_process');
function agac(css, krom) {
  const s = document.createElement('style'); s.textContent = css; document.head.append(s);
  const ad = (r) => (r.selectorText || r.media && r.media.mediaText || '').toLowerCase().replace(/::?/g, ':').replace(/\beven\b/g, '2n').replace(/\bodd\b/g, '2n+1').replace(/[\s"'\\]/g, '');
  const o = [], gez = (l, d) => { for (const r of l || []) { if (o.length > 60000) return; o.push(d + (r.selectorText ? ' ' : ' @') + ad(r)); if (!r.selectorText && r.type !== 7) gez(r.cssRules, d + 1); } };
  gez(s.sheet.cssRules, 0); s.remove();
  if (!krom) return o;
  // Birinde fazla olan kural atlanır, sonra yine eşleşen yerden sürdürülür
  const say = (l) => { const m = new Map(); for (const x of l) m.set(x, (m.get(x) || 0) + 1); return m; }, a = say(o), b = say(krom);
  const kir = (x) => x.slice(0, 150), yok = [...b].filter(([k, n]) => (a.get(k) || 0) < n), cok = [...a].filter(([k, n]) => (b.get(k) || 0) < n);
  console.log(`kurallar ${css.length} harf: biz ${o.length} krom ${krom.length} eksik ${yok.length} fazla ${cok.length}`);
  let i = 0; while (i < krom.length && o[i] === krom[i]) i++;
  if (i < krom.length || i < o.length) console.log(`kurallar ilk ayrılık ${i}: önce ${kir(krom[i - 1] || '')} | krom ${kir(krom[i] || '')} | biz ${kir(o[i] || '')}`);
  for (const [k] of yok.slice(0, 6)) console.log('kurallar eksik ' + kir(k));
  for (const [k] of cok.slice(0, 6)) console.log('kurallar fazla ' + kir(k));
}
// Kuralların uygulanışı: tek sınıflı seçicilerden seçilenler birer öğeye takılır, birkaç özellik Chrome'un bulduğuyla karşılaştırılır
function uygula(css, krom) {
  const s = document.createElement('style'); s.textContent = css; document.head.append(s);
  let l = [...css.matchAll(/\}\.([a-zA-Z][\w-]*)\{/g)].map((m) => [m[1], m.index]); const seen = new Set(); l = l.filter((x) => !seen.has(x[0]) && seen.add(x[0]));
  const adim = Math.max(1, Math.ceil(l.length / 1500)); l = l.filter((_, i) => i % adim === 0);
  const k = document.createElement('div'); document.body.append(k); k.innerHTML = l.map((x) => `<div class="${x[0]}"></div>`).join('');
  const P = ['position', 'display', 'fontSize', 'textAlign', 'color', 'backgroundColor', 'zIndex'], o = [...k.children].map((e) => { const c = getComputedStyle(e); return P.map((p) => c[p]).join('|'); });
  if (!krom) return o;
  const kotu = l.map((x, i) => [x, i]).filter(([, i]) => o[i] !== krom[i]);
  console.log(`kurallar uygulanan ${l.length} sınıfta ayrı ${kotu.length}`);
  // Ayrılan sınıfın öteki kuralları, içinde bulundukları koşulla
  const oteki = (ad) => { const l = [], gez = (r, y) => { for (const k of r || []) { if (l.length > 4) return; if (k.selectorText) { if (new RegExp('\\.' + ad + '(?![\\w-])').test(k.selectorText)) l.push(`${y}${k.selectorText.slice(0, 120)}{${k.cssText.slice(k.cssText.indexOf('{') + 1).slice(0, 110)}`); } else gez(k.cssRules, y + k.cssText.split('{')[0].slice(0, 90) + ' > '); } }; gez(s.sheet.cssRules, ''); return l; };
  for (const [x, i] of kotu.filter((_, i) => i < 6 || i % 40 === 0).slice(0, 16)) { const a = o[i].split('|'), b = krom[i].split('|'); console.log(`kurallar sınıf ${x[0]} yeri ${x[1]}: ${P.map((p, j) => a[j] === b[j] ? '' : `${p} ${a[j]} | ${b[j]}`).filter(Boolean).join('; ')} {${css.slice(x[1] + x[0].length + 3).split('}')[0].slice(0, 260)}}`); if (!/^textAlign|^zIndex/.test(P.find((p, j) => a[j] !== b[j]))) for (const y of oteki(x[0])) console.log('kurallar     ' + y); }
}
(async () => {
  const b = await chromium.launch({ channel: process.env.KROM ? undefined : 'chrome', executablePath: process.env.KROM }), c = await b.newContext({ viewport: { width: 1240, height: 786 }, locale: 'tr-TR' }), p = await c.newPage(), l = [];
  p.on('response', async (r) => { if (r.request().resourceType() === 'stylesheet') try { l.push([r.url(), await r.text()]); } catch { } });
  try { await p.goto(process.argv[2], { waitUntil: 'domcontentloaded', timeout: 25000 }); } catch (e) { console.log('krom hata', String(e).slice(0, 200)); }
  await p.waitForTimeout(6000);
  for (const t of await p.evaluate(() => [...document.querySelectorAll('style')].map((s) => s.textContent)).catch(() => [])) if (t.length > 200) l.push(['style', t]);
  const q = await c.newPage(); await q.goto('about:blank');
  l.sort((a, b) => b[1].length - a[1].length);
  for (const [u, css] of l.slice(0, 12)) {
    const krom = await q.evaluate(`(${agac})(${JSON.stringify(css)})`), u2 = await (async () => { const t = await c.newPage(); await t.setContent('<!doctype html><p>x</p>'); const r = await t.evaluate(`(${uygula})(${JSON.stringify(css)})`); await t.close(); return r; })(), veri = JSON.stringify([css, krom, u2]).replace(/</g, '\\u003c');
    const s = http.createServer((_, r) => { r.setHeader('content-type', 'text/html; charset=utf-8'); r.end(`<!doctype html><p>x</p><script>const v=${veri};(${agac})(v[0],v[1]);(${uygula})(v[0],v[2])</script>`); });
    await new Promise((ok) => s.listen(0, '127.0.0.1', ok));
    const cikti = await new Promise((ok) => execFile(process.argv[3], ['--cek', `http://127.0.0.1:${s.address().port}/`, '/tmp/kurallar.png', '1240', '786'], { env: { ...process.env, KIZIL_GUNLUK: '1', BEKLE: '3000' }, timeout: 40000 }, (e, a, h) => ok(a + h)));
    s.close(); console.log('stil ' + u.slice(0, 120));
    for (const x of cikti.split('\n')) if (x.startsWith('konsol: kurallar')) console.log(x.slice(8, 700));
  }
  process.exit(0);
})();
