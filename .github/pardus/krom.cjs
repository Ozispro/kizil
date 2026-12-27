// SPDX-License-Identifier: GPL-3.0-only
// yokla.js'i aynı sitede Chrome'da çalıştırır: iki çıktı yan yana okunur
const { chromium } = require('playwright-core'), fs = require('fs');
(async () => {
  const b = await chromium.launch({ channel: 'chrome' }), p = await b.newPage({ viewport: { width: 1240, height: 786 }, locale: 'tr-TR' });
  p.on('console', (m) => { if (m.text().startsWith('? ')) console.log('krom ' + m.text().slice(0, 900)); });
  // İkinci sözcük izle ise izle.js sayfadan önce çalışır, yokla.js çalışmaz
  const izle = process.argv[3] === 'izle'; if (izle) await p.addInitScript(fs.readFileSync(__dirname + '/izle.js', 'utf8'));
  try { await p.goto(process.argv[2], { waitUntil: 'domcontentloaded', timeout: 25000 }); } catch (e) { console.log('krom hata', String(e).slice(0, 200)); }
  await p.waitForTimeout(9000);
  if (!izle) try { await p.evaluate(fs.readFileSync(__dirname + '/yokla.js', 'utf8')); } catch (e) { console.log('krom hata', String(e).slice(0, 200)); }
  if (izle) { await p.evaluate(fs.readFileSync(process.argv[5], 'utf8')); await p.waitForTimeout(9000); const o = (process.argv[6] || '620,392').split(',').map(Number); await p.mouse.click(...o); await p.waitForTimeout(o[0] === 620 ? 3000 : 15000); await p.screenshot({ path: process.argv[4], type: 'jpeg', quality: 80 }); }
  await p.waitForTimeout(500); process.exit(0);
})();
