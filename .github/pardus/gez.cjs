// Geçici: ELT Arena'da kitap sunusu nasıl açılıyor?
const { chromium } = require('playwright-core');
(async () => {
  const b = await chromium.launch({ channel: 'chrome' }), c = await b.newContext({ viewport: { width: 1240, height: 786 }, locale: 'tr-TR' }), p = await c.newPage();
  c.on('page', (q) => console.log('gez yeni sayfa', q.url()));
  p.on('framenavigated', (f) => { if (!/google|doubleclick|blank/.test(f.url())) console.log('gez çerçeve', f.url().slice(0, 200)); });
  p.on('request', (r) => { if (['media', 'document'].includes(r.resourceType()) || /api|\.pdf|slide/.test(r.url()) && !/google/.test(r.url())) console.log('gez istek', r.resourceType(), r.url().slice(0, 200)); });
  for (const u of ['https://eltarena.com/materials?grade=8&subject=english&type=book-presentation&unit=370']) {
    await p.goto(u, { waitUntil: 'domcontentloaded' }); await p.waitForTimeout(7000);
    await p.keyboard.press('Escape'); await p.waitForTimeout(1000);
    const l = await p.$$eval('main button, main a', (l) => l.map((e, i) => i + ':' + e.innerText.replace(/\s+/g, ' ').slice(0, 60) + (e.href ? ' → ' + e.href : ''))); console.log('gez düğmeler\ngez ' + l.join('\ngez '));
    const k = await p.$('main button[class*="aspect-"]'); if (k) { await k.click({ force: true }).catch((e) => console.log('gez', String(e).slice(0, 200))); await p.waitForTimeout(8000); console.log('gez adres', p.url()); console.log('gez iframe', await p.$$eval('iframe', (l) => l.map((x) => x.src.slice(0, 160)).join(' '))); }
    console.log('RESIM gez ' + (await p.screenshot({ type: 'jpeg', quality: 50 })).toString('base64'));
    for (const q of c.pages().slice(1)) { console.log('gez açılan', q.url()); console.log('RESIM gez-yeni ' + (await q.screenshot({ type: 'jpeg', quality: 50 })).toString('base64')); }
  }
  process.exit(0);
})().catch((e) => { console.log('gez hata', e); process.exit(0); });
