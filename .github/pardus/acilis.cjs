// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
// Bir sitenin açılış süresi, KızılFire ile Chrome yan yana: acilis.cjs ADRES KIZIL-MOTOR
// belge: sayfa indi; ilk: ekranda ilk içerik; yük: her şey yüklendi (ms). "ilk açılış" boş, "ikinci" dolu önbellekle
const { chromium } = require('playwright-core'), { spawnSync } = require('child_process'), fs = require('fs'), os = require('os');
const [, , url, bin] = process.argv, mid = (l) => l.filter((x) => x === x).sort((a, b) => a - b)[(l.length - 1) >> 1];
const tmp = () => fs.mkdtempSync(os.tmpdir() + '/acilis-');
const ms = (t) => { const m = /([\d.]+)(ms|µs|s)$/.exec(t); return m ? Math.round(m[1] * { ms: 1, 'µs': 0.001, s: 1000 }[m[2]]) : NaN; };
function kizil(dir, env) {
  const t = spawnSync('timeout', ['-s', 'INT', '45', bin, '--cek', url, dir + '/p.png', '1240', '786'], { env: { ...process.env, KIZIL_GUNLUK: '1', KIZIL_DATA: dir, BEKLE: '1500', ...env }, encoding: 'utf8', maxBuffer: 1 << 28 }).stderr;
  const b = /^belge (\S+)/m.exec(t), s = [...t.matchAll(/^sahne (\S+) öğe (\d+)/gm)].find((m) => m[2] > 4), y = /^yüklendi: ([\d.]+)/m.exec(t);
  return [b ? ms(b[1]) : NaN, s ? ms(s[1]) : NaN, b && y ? ms(b[1]) + y[1] * 1000 : NaN];
}
async function krom(dir) {
  const c = await chromium.launchPersistentContext(dir, { channel: 'chrome', viewport: { width: 1240, height: 786 }, locale: 'tr-TR' }), p = c.pages()[0] || await c.newPage();
  try { await p.goto(url, { waitUntil: 'load', timeout: 40000 }); } catch {}
  await p.waitForTimeout(1500);
  const r = await p.evaluate(() => { const n = performance.getEntriesByType('navigation')[0], f = performance.getEntriesByName('first-contentful-paint')[0]; return [n.responseEnd, f ? f.startTime : NaN, n.loadEventEnd || NaN].map(Math.round); }).catch(() => [NaN, NaN, NaN]);
  await c.close();
  return r;
}
(async () => {
  const all = { eski: [], 'yeni ilk': [], 'yeni ikinci': [], 'krom ilk': [], 'krom ikinci': [] };
  // Bazı siteler art arda gelen bağlantıları bekletir: sıra her turda değişir, arada durulur
  const calm = () => new Promise((r) => setTimeout(r, 4000));
  for (let i = 0; i < 4; i++) {
    const a = tmp(), k = tmp();
    const turns = [
      () => all.eski.push(kizil(tmp(), { ONCUSUZ: '1' })),
      async () => { for (const n of ['yeni ilk', 'yeni ikinci']) { all[n].push(kizil(a, { ONBELLEK: a + '/onbellek' })); await calm(); } },
      async () => { for (const n of ['krom ilk', 'krom ikinci']) { all[n].push(await krom(k)); await calm(); } },
    ];
    for (let j = 0; j < 3; j++) { await turns[(i + j) % 3](); await calm(); }
  }
  console.log('açılış ' + url + ' (belge ilk yük): ' + Object.entries(all).map(([n, l]) => n + ' ' + [0, 1, 2].map((i) => mid(l.map((x) => x[i]))).join(' ')).join(' | '));
  console.log('turlar ' + JSON.stringify(all));
  process.exit(0);
})();
