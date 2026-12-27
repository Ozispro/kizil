// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
// Çok sayıda siteyi KızılFire ve Chrome'la sırayla açar: tarama.cjs KIZIL-MOTOR a.com b.com
// Her site için ilk içerik (ms, boş ve dolu önbellek), bellek (MB, bütün süreçler), işlemci (sn) ve KızılFire'daki hatalar
const { chromium } = require('playwright-core'), { spawn } = require('child_process'), fs = require('fs'), os = require('os');
const [, , bin, ...sites] = process.argv, tmp = () => fs.mkdtempSync(os.tmpdir() + '/tarama-'), nap = (n) => new Promise((r) => setTimeout(r, n));
const ms = (t) => { const m = /([\d.]+)(ms|µs|s)$/.exec(t || ''); return m ? Math.round(m[1] * { ms: 1, 'µs': 0.001, s: 1000 }[m[2]]) : NaN; };
const read = (f) => { try { return fs.readFileSync(f, 'utf8'); } catch { return ''; } };
// Bir sürecin ve ondan doğanların belleği (ortak sayfalar bölüşülerek) ve işlemci süresi
function family(root) {
  const up = {}; for (const p of fs.readdirSync('/proc')) if (+p) { const s = read(`/proc/${p}/stat`); if (s) { const f = s.slice(s.lastIndexOf(')') + 2).split(' '); up[p] = [f[1], +f[11] + +f[12]]; } }
  let mb = 0, cpu = 0; for (const p in up) { let k = p, n = 0; while (k && k !== String(root) && n++ < 20) k = up[k]?.[0]; if (k !== String(root)) continue; mb += +(/^Pss:\s+(\d+)/m.exec(read(`/proc/${p}/smaps_rollup`))?.[1] || 0) / 1024; cpu += up[p][1] / 100; }
  return [Math.round(mb), +cpu.toFixed(1)];
}
async function kizil(url, dir) {
  const c = spawn(bin, ['--cek', url, dir + '/p.png', '1240', '786'], { env: { ...process.env, KIZIL_GUNLUK: '1', KIZIL_DATA: dir, ONBELLEK: dir + '/onbellek', BEKLE: '4000' }, stdio: ['ignore', 'ignore', 'pipe'] });
  let t = '', end = false, top = [NaN, 0]; c.stderr.setEncoding('utf8').on('data', (d) => { if (t.length < 4e6) t += d; }); c.on('close', () => { end = true; });
  for (let i = 0; i < 70 && !end; i++) { await nap(500); if (/^bellek /m.test(t)) break; const f = family(c.pid); if (f[0] > 5) top = f; }
  await nap(300); if (!end) { c.kill('SIGKILL'); t += '\nSÜRE DOLDU'; await nap(300); }
  return { ilk: ms([...t.matchAll(/^sahne (\S+) öğe (\d+)/gm)].find((m) => m[2] > 4)?.[1]), belge: ms(/^belge (\S+)/m.exec(t)?.[1]), mb: top[0], cpu: top[1], t };
}
async function krom(url, dir) {
  const c = await chromium.launchPersistentContext(dir, { channel: 'chrome', viewport: { width: 1240, height: 786 }, locale: 'tr-TR' }), p = c.pages()[0] || await c.newPage(), errs = [];
  p.on('pageerror', (e) => errs.push(String(e).slice(0, 160)));
  try { await p.goto(url, { waitUntil: 'load', timeout: 25000 }); } catch {}
  await nap(4000);
  const pid = fs.readdirSync('/proc').find((q) => +q && read(`/proc/${q}/cmdline`).includes(dir) && !read(`/proc/${q}/cmdline`).includes('--type=')), f = pid ? family(pid) : [NaN, NaN];
  const r = await Promise.race([p.evaluate(() => { const n = performance.getEntriesByType('navigation')[0], f = performance.getEntriesByName('first-contentful-paint')[0]; return [n.responseEnd, f ? f.startTime : NaN].map(Math.round); }), nap(4000).then(() => [NaN, NaN])]).catch(() => [NaN, NaN]);
  await Promise.race([c.close(), nap(5000)]);
  return { belge: r[0], ilk: r[1], mb: f[0], cpu: f[1], errs };
}
(async () => {
  let turn = 0;
  for (const s of sites) {
    const url = 'https://' + s + (/[/?]/.test(s) ? '' : '/'), a = tmp(), k = tmp();
    // Siteye ilk gelen, dağıtım sunucusunun önbelleğini doldurur: ikisi de ısınmış siteye, sırayla birinci gelir
    await fetch(url).then((r) => r.text()).catch(() => {});
    const chrome = async () => [await krom(url, k).catch(() => ({ errs: [] })), await krom(url, k).catch(() => ({ errs: [] }))], own = async () => [await kizil(url, a), await kizil(url, a)];
    let x, y, u, v; if (turn++ % 2) { [u, v] = await chrome(); [x, y] = await own(); } else { [x, y] = await own(); [u, v] = await chrome(); }
    console.log(`tarama ${s} | belge ${x.belge} ${u.belge} | ilk ${x.ilk} ${u.ilk} | ikinci ${y.ilk} ${v.ilk} (belge ${y.belge} ${v.belge}) | bellek ${x.mb} ${u.mb} | işlemci ${x.cpu} ${u.cpu}`);
    console.log('  ' + (x.t.match(/^bağlantı .*/gm) || []).slice(0, 2).join(' ; ') + ' || ikincide ' + ((y.t.match(/^bağlantı .*/m) || [])[0] || ''));
    const seen = new Set(), known = u.errs.join('\n');
    for (const l of x.t.split('\n')) { const q = l.replace(/^konsol: /, '').slice(0, 330); if (!/^(betik|modül|okunamadı|TAM MOTOR|öneri|ÇÖKTÜ|hata|SÜRE|uzun iş|ağır betik|kutu:|sayfa kutusu|panicked|thread|yükleme sürüyor|alınamadı|boş sayfa)/.test(q) || seen.size > 14) continue; const n = q.replace(/\d+/g, '#').slice(0, 90); if (seen.has(n)) continue; seen.add(n); const m = /: (.{12,60})/.exec(q)?.[1]; console.log(`  ${m && known.includes(m) ? '(Chrome da) ' : ''}${q}`); }
    fs.rmSync(a, { recursive: true, force: true }); fs.rmSync(k, { recursive: true, force: true });
  }
  process.exit(0);
})();
