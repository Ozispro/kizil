/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
'use strict';
// Sayfa başlıkları, adresler vb. dışarıdan gelir: DOM'a her zaman metin olarak yazılır (innerHTML yalnızca sabit simgeler için).
const $ = (s) => document.querySelector(s);
const send = (c, o = {}) => window.ipc.postMessage(JSON.stringify({ c, ...o }));
const run = (v) => send('run', { v });
let qn = 0; const waits = new Map();
const ask = (c, o) => new Promise((r) => { waits.set(++qn, r); send(c, { ...o, q: qn }); });

const P = {
  plus: 'M8 3v10M3 8h10', x: 'M4 4l8 8M12 4l-8 8', min: 'M3 8h10', max: 'M3.5 3.5h9v9h-9z', rest: 'M3.5 5.5h7v7h-7zM6 5V3h7v7h-2',
  back: 'M10 3L5 8l5 5', fwd: 'M6 3l5 5-5 5', reload: 'M13 8a5 5 0 1 1-1.5-3.6M13 2v3h-3', find: 'M7 11.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9zM10.5 10.5L14 14',
  heart: 'M8 13.5S2 10 2 6a3 3 0 0 1 6-1 3 3 0 0 1 6 1c0 4-6 7.500-6 7.500z', shield: 'M8 2l5 2v4c0 3-2 5-5 6-3-1-5-3-5-6V4z', lock: 'M4 7.500h8V13H4zM5.500 7.500V5a2.500 2.500 0 0 1 5 0v2.500', warn: 'M8 2.500L14 13H2zM8 7v2.500M8 11.300v.1',
  dial: 'M3 3h4v4H3zM9 3h4v4H9zM3 9h4v4H3zM9 9h4v4H9z', gauge: 'M2.500 11.500a6 6 0 1 1 11 0M8 9.500L10.500 6', hist: 'M8 5v3.500l2 1.500M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12z', dl: 'M8 2.500v7M5 7l3 3 3-3M3 13h10',
  cog: 'M8 10.200a2.200 2.200 0 1 0 0-4.400 2.200 2.200 0 0 0 0 4.400zM8 1.800v2M8 12.200v2M1.800 8h2M12.200 8h2M3.600 3.600L5 5M11 11l1.400 1.400M12.400 3.600L11 5M5 11l-1.400 1.400', folder: 'M2 4h4l1.500 2H14v7H2z', edit: 'M3 13l1-3 7-7 2 2-7 7z',
  key: 'M9.500 9a3 3 0 1 0-2.600-1.500L2.500 12v1.500H5V12h1.500v-1.500L8 9M10.500 5.500v.1',
  snd: 'M3 6.500v3h2l3 2.500V4L5 6.500zM10.500 6a3 3 0 0 1 0 4', mute: 'M3 6.500v3h2l3 2.500V4L5 6.500zM11 6.500l3 3M14 6.500l-3 3', zz: 'M4 4h5l-5 6h5M11 9h3l-3 4h3', imp: 'M9 3h4v10H9M2 8h7M6.500 5.500L9 8l-2.500 2.500',
};
const ic = (n) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 16 16'); s.setAttribute('aria-hidden', 'true'); const p = document.createElementNS(s.namespaceURI, 'path'); p.setAttribute('d', P[n]); s.append(p); return s; };
function h(tag, a = {}, ...kids) {
  const [t, ...cls] = tag.split('.'); const e = document.createElement(t || 'div');
  if (cls.length) e.className = cls.join(' ');
  for (const [k, v] of Object.entries(a || {})) {
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'title') { e.title = v; if (t === 'button') e.setAttribute('aria-label', v); }
    else if (k in e && typeof v !== 'string') e[k] = v; else if (v != null && v !== false) e.setAttribute(k, v);
  }
  e.append(...kids.flat().filter((k) => k != null && k !== false && k !== 0)); return e;
}
const btn = (i, title, onclick, cls = '') => h('button' + cls, { title, onclick }, ic(i));
const hostOf = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
const hue = (s) => { let n = 0; for (const c of s) n = (n * 31 + c.codePointAt(0)) % 360; return n; };
// Simge sırası: Rust'ın sakladığı simge → sayfanın bildirdiği adres → /favicon.ico → harf
const dead = new Set(), dark = new Map(), iv = new Map(); let ivAll = 0;
const cv = document.createElement('canvas'); cv.width = cv.height = 16; const cx = cv.getContext('2d', { willReadFrequently: true });
function isDark(img) {
  try {
    cx.clearRect(0, 0, 16, 16); cx.drawImage(img, 0, 0, 16, 16); const p = cx.getImageData(0, 0, 16, 16).data; let l = 0, n = 0;
    for (let i = 0; i < p.length; i += 4) if (p[i + 3] > 60) { l += p[i] * .3 + p[i + 1] * .59 + p[i + 2] * .11; n++; }
    return n > 0 && n < 235 && l / n < 75;
  } catch { return false; }
}
function fav(url, icon) {
  const n = hostOf(url), f = h('span.fav');
  if (url.startsWith('kizil:')) { f.append(ic({ 'kizil:settings': 'cog', 'kizil:history': 'hist', 'kizil:downloads': 'dl', 'kizil:bookmarks': 'heart', 'kizil:import': 'imp', 'kizil:passwords': 'key' }[url] || 'dial')); return f; }
  const own = `/icon/${n}?${ivAll}.${iv.get(n) || 0}`;
  const list = n ? [own, icon, new URL(url).origin + '/favicon.ico'].filter((s) => s && !dead.has(s)) : [];
  const next = () => {
    const src = list.shift();
    if (!src) { f.replaceChildren((n[0] || '•').toUpperCase()); f.style.cssText = `background:hsl(${hue(n)} 55% 38%);color:#fff`; return; }
    const i = new Image(); i.alt = ''; i.draggable = false; i.referrerPolicy = 'no-referrer'; i.decoding = 'async';
    i.onerror = () => { dead.add(src); next(); };
    i.onload = () => { if (src !== own) { f.classList.add('edge'); return; } if (!dark.has(src)) dark.set(src, isDark(i)); f.classList.toggle('plate', dark.get(src)); };
    i.src = src; f.replaceChildren(i);
  };
  next(); return f;
}
const mb = (b) => b > 1073741824 ? (b / 1073741824).toFixed(1).replace('.', ',') + ' GB' : Math.round(b / 1048576) + ' MB';

let SET = {}, drawn = null, S = null, L = { dial: [], marks: [] }, D = [], panel = null, shown = '', folder = 0, sig = '';
const cur = () => S?.tabs.find((t) => t.id === S.active) || { url: 'kizil:start' };
const go = (url, e) => send('go', { url, newtab: !!(e && (e.ctrlKey || e.button === 1)), bg: true });
const set = (k, v) => { S.set[k] = v; send('set', { k, v }); };

// ---- yerleşim: Rust web sekmesini buradan bildirilen kutuya oturtur ----
const own = (p) => p === 'control' || p === 'notes';
let lastLayout = '';
function layout() {
  const b = (e) => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; };
  const area = b($('#content')), drop = $('#drop');
  if (!drop.hidden) area.y = Math.max(area.y, drop.getBoundingClientRect().bottom); // sayfa yeniden dizilmeden aşağı kayar
  if ($('#dlg').open) area.y = innerHeight;
  const p = panel && !own(panel) && !$('#panel').hidden ? b($('#pbody')) : null;
  const s = JSON.stringify({ area, panel: p });
  if (s !== lastLayout) { lastLayout = s; send('layout', { area, panel: p }); }
}
new ResizeObserver(layout).observe($('#content')); new ResizeObserver(layout).observe($('#panel'));

// ---- sekmeler ----
let drag = null;
const calm = matchMedia('(prefers-reduced-motion:reduce)'), EASE = 'cubic-bezier(.2,.8,.2,1)';
const anim = (e, k, ms = 180) => !calm.matches && e.animate(k, { duration: ms, easing: EASE });
const T = new Map(); let first = true, seenActive = 0;
function makeTab(id) {
  const au = btn('snd', 'Sesi kapat', () => run('mute:' + id), '.au'), ti = h('span.ti'), e = h('div.tab', { role: 'tab', draggable: true,
    onmousedown: (ev) => { if (ev.button === 0 && !ev.target.closest('button')) send('activate', { id }); if (ev.button === 1) ev.preventDefault(); },
    onauxclick: (ev) => { if (ev.button === 1) run('close:' + id); },
    oncontextmenu: (ev) => { ev.preventDefault(); send('tabmenu', { id, x: ev.clientX, y: ev.clientY }); },
    ondragstart: () => { drag = id; e.classList.add('drag'); }, ondragover: (ev) => { if (drag) { ev.preventDefault(); e.classList.add('over'); } }, ondragleave: () => e.classList.remove('over'),
    ondrop: (ev) => { ev.preventDefault(); if (drag && drag !== id) send('reorder', { id: drag, before: id }); e.classList.remove('over'); },
  }, h('span.fav'), ti, au, btn('x', 'Sekmeyi kapat', () => run('close:' + id), '.x'));
  return { e, ti, au, f: '', a: '' };
}
// Öğeler yeniden yaratılmaz, yalnızca değişen yer güncellenir
function drawTabs() {
  const box = $('#tabs'), ids = new Set(S.tabs.map((t) => t.id)), old = new Map();
  for (const [id, t] of T) if (!ids.has(id)) {
    T.delete(id); const w = t.e.offsetWidth, a = !first && anim(t.e, [{ width: w + 'px', minWidth: 0, opacity: 1 }, { width: 0, minWidth: 0, padding: 0, opacity: 0 }], 150);
    t.e.classList.add('gone'); a ? a.onfinish = () => t.e.remove() : t.e.remove();
  }
  const have = [...box.children].filter((e) => !e.classList.contains('gone')), want = [];
  for (const t of S.tabs) {
    let x = T.get(t.id), fresh = !x; if (fresh) T.set(t.id, x = makeTab(t.id)); want.push(x.e); x.fresh = fresh;
    const fk = [hostOf(t.url), t.url.startsWith('kizil:') && t.url, t.icon, ivAll, iv.get(hostOf(t.url))].join('|');
    if (fk !== x.f) { x.f = fk; x.e.replaceChild(fav(t.url, t.icon), x.e.firstChild); }
    if (x.ti.textContent !== t.title) x.ti.textContent = t.title;
    const tip = t.title + (t.asleep ? '\n(uykuda, tıklayınca açılır)' : ''); if (x.e.title !== tip) x.e.title = tip;
    const a = t.muted ? 'mute' : t.audio ? 'snd' : ''; if (a !== x.a) { x.a = a; if (a) x.au.replaceChildren(ic(a)); } x.au.hidden = !a;
    for (const [c, on] of [['on', t.id === S.active], ['pin', t.pinned], ['private', t.private], ['split', t.split], ['asleep', t.asleep], ['load', t.loading]]) x.e.classList.toggle(c, on);
    x.e.setAttribute('aria-selected', String(t.id === S.active));
  }
  if (want.some((e, i) => have[i] !== e)) {
    for (const e of have) old.set(e, e.getBoundingClientRect().x);
    let at = box.firstElementChild; for (const e of want) { while (at?.classList.contains('gone')) at = at.nextElementSibling; if (at === e) at = at.nextElementSibling; else box.insertBefore(e, at); }
    const moved = have.length === want.length;
    for (const t of S.tabs) { const x = T.get(t.id);
      if (x.fresh) { if (!first) anim(x.e, [{ width: 0, minWidth: 0, opacity: 0 }, { width: x.e.offsetWidth + 'px', minWidth: 0, opacity: 1 }]); }
      else if (moved) { const d = old.get(x.e) - x.e.getBoundingClientRect().x; if (d) anim(x.e, [{ transform: `translateX(${d}px)` }, { transform: 'none' }], 200); } }
  }
  if (seenActive !== S.active) { seenActive = S.active; const e = T.get(S.active)?.e, go = () => e?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: calm.matches ? 'auto' : 'smooth' }); if (first) e?.scrollIntoView({ block: 'nearest', inline: 'nearest' }); else if (e?.getAnimations().length) setTimeout(go, 190); else go(); }
  first = false;
}
addEventListener('dragend', () => { drag = null; document.querySelectorAll('.drag,.over').forEach((e) => e.classList.remove('drag', 'over')); if (S) drawTabs(); });
$('#tabs').addEventListener('wheel', (e) => { $('#tabs').scrollLeft += e.deltaY || e.deltaX; }, { passive: true });
$('#grab').onmousedown = (e) => { if (e.button === 0 && e.detail === 1) send('win', { v: 'drag' }); };
$('#grab').ondblclick = () => send('win', { v: 'max' });
$('#grab').ondragover = (e) => drag && e.preventDefault();
$('#grab').ondrop = () => { if (drag) send('reorder', { id: drag, before: null }); drag = null; };
document.querySelectorAll('.rz').forEach((e) => { e.onmousedown = () => send('win', { v: e.dataset.w }); });
document.querySelectorAll('.w').forEach((e) => { e.append(ic({ min: 'min', max: 'max', close: 'x' }[e.dataset.w])); e.onclick = () => send('win', { v: e.dataset.w }); });
$('#newtab').append(ic('plus')); $('#newtab').onclick = () => run('new');
$('#find').append(ic('find')); $('#find').onclick = () => tabSearch();
$('#menu').onclick = () => send('menu', { x: 4, y: 38 });
for (const [i, n, c] of [['back', 'back', 'back'], ['fwd', 'fwd', 'forward']]) { $('#' + i).append(ic(n)); $('#' + i).onclick = () => run(c); }
$('#reload').onclick = () => run(cur().loading ? 'stop' : 'reload');
$('#heart').append(ic('heart')); $('#heart').onclick = () => run('bookmark');
$('#key').append(ic('key')); $('#key').onclick = () => run('fill');
$('#shield').onclick = () => run('adsite');
$('#pclose').append(ic('x')); $('#pclose').onclick = () => openPanel(null);

// ---- adres çubuğu ----
const A = $('#addr'); let sug = [], at = -1, mode = 'addr', seq = 0;
const pretty = (u) => u.startsWith('kizil:') ? '' : u;
A.onfocus = () => A.select();
A.oninput = () => suggest();
A.onblur = () => setTimeout(() => { if (document.activeElement !== A) closeDrop(); }, 120);
A.onkeydown = (e) => {
  if (e.key === 'Escape') { closeDrop(); A.value = pretty(cur().url); A.select(); }
  else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (!sug.length) return; at = (at + (e.key === 'ArrowDown' ? 1 : -1) + sug.length) % sug.length; drawDrop(); }
  else if (e.key === 'Enter') { e.preventDefault(); const s = sug[at]; s ? pick(s, e) : mode === 'addr' && A.value.trim() && done(A.value, e.altKey); }
  else return; e.stopPropagation();
};
const done = (url, nt) => { closeDrop(); A.blur(); send('go', { url, newtab: !!nt }); };
const pick = (s, e) => { if (s.k === 'tab') { closeDrop(); A.blur(); send('activate', { id: s.id }); } else done(s.url, e.altKey || e.ctrlKey); };
async function suggest() {
  const s = A.value.trim(), n = ++seq;
  if (mode === 'tabs') { sug = S.tabs.filter((t) => (t.title + t.url).toLocaleLowerCase('tr').includes(s.toLocaleLowerCase('tr'))).map((t) => ({ k: 'tab', ...t })); at = sug.length ? 0 : -1; return drawDrop(); }
  if (!s) return closeDrop();
  const r = await ask('suggest', { s }); if (n !== seq || document.activeElement !== A) return;
  sug = r; at = -1; drawDrop();
}
function drawDrop() {
  const d = $('#drop'), r = $('#field').getBoundingClientRect();
  if (!sug.length) return closeDrop();
  d.style.cssText = `left:${r.x}px;width:${r.width}px;top:${$('#bar').getBoundingClientRect().bottom - 2}px`;
  d.replaceChildren(...sug.map((s, i) => { const e = h('div.sg', { onmousedown: (ev) => { ev.preventDefault(); pick(s, ev); } }, fav(s.url, s.icon), h('b', {}, s.title || s.url), h('small', {}, s.k === 'tab' ? 'Açık sekmeye geç' : s.url)); e.classList.toggle('on', i === at); return e; }));
  const was = d.hidden; d.hidden = false; if (was) anim(d, [{ opacity: 0, transform: 'translateY(-6px)' }, { opacity: 1, transform: 'none' }], 140); layout();
}
function closeDrop() { seq++; sug = []; at = -1; $('#drop').hidden = true; if (mode === 'tabs') { mode = 'addr'; A.placeholder = 'Ara veya adres yaz'; A.value = pretty(cur().url); } layout(); }
function tabSearch() { mode = 'tabs'; A.placeholder = 'Açık sekmelerde ara'; A.value = ''; A.focus(); suggest(); }

// ---- yan çubuk ve paneller ----
function drawSide() {
  const u = cur().url, pg = (i, n, t) => { const b = btn(i, t, () => run(n)); b.classList.toggle('on', u === 'kizil:' + n); return b; };
  const ws = S.workspaces.map((w) => { const b = h('button.ws', { title: `${w.name} (${S.wscount[w.id] || 0} sekme) · düzenlemek için sağ tıkla`, onclick: () => send('ws', { id: w.id }), oncontextmenu: (e) => { e.preventDefault(); wsDialog(w); } }, w.icon); b.classList.toggle('on', w.id === S.ws); return b; });
  const ctl = btn('gauge', 'Kontrol: bellek, işlemci, ağ', () => openPanel('control')); ctl.classList.toggle('on', panel === 'control');
  const note = btn('note', 'Notlar', () => openPanel('notes')); note.classList.toggle('on', panel === 'notes');
  const apps = S.set.apps.map((a) => { const b = h('button', { title: a.name, onclick: () => openPanel(a.url) }, fav(a.url)); b.classList.toggle('on', panel === a.url); return b; });
  $('#side').replaceChildren(...ws, btn('plus', 'Yeni çalışma alanı', () => wsDialog()), h('hr'), ctl, note, ...apps, h('hr'), pg('bookmarks', 'bookmarks', 'Yer imleri'), pg('hist', 'history', 'Geçmiş'), pg('dl', 'downloads', 'İndirilenler'), h('div.sp'), pg('cog', 'settings', 'Ayarlar'));
  $('#side').append(ind); moveInd();
}
P.bookmarks = P.heart; P.note = 'M3.5 2.500h9v11h-9zM6 5.500h4M6 8h4M6 10.500h2';
const ind = h('i.ind');
function moveInd() { const b = $('#side').querySelector('button.on:not(.ws)') || $('#side').querySelector('button.on'); ind.style.opacity = b ? 1 : 0; if (b) ind.style.transform = `translateY(${b.offsetTop + 8}px)`; }
function openPanel(p) {
  if (p === panel) p = null;
  panel = p; $('#panel').hidden = !p; $('#pbody').replaceChildren(); sig = '';
  if (p) $('#phead b').textContent = p === 'control' ? 'Kontrol' : p === 'notes' ? 'Notlar' : S.set.apps.find((a) => a.url === p)?.name || hostOf(p);
  send('watch', { on: p === 'control' }); send('panel', { url: p && !own(p) ? p : '' });
  if (p === 'control') drawControl(); if (p === 'notes') drawNotes(); if (p) { anim($('#phead'), [{ opacity: 0, transform: 'translateX(-14px)' }, { opacity: 1, transform: 'none' }]); anim($('#pbody'), [{ opacity: 0, transform: 'translateX(-14px)' }, { opacity: 1, transform: 'none' }], 220); } drawSide(); lastLayout = ''; layout();
}
function drawNotes() {
  let t; const e = h('textarea.notes', { value: S.set.notes, placeholder: 'Buraya yazdıkların kendiliğinden kaydedilir', 'aria-label': 'Notlar', oninput: () => { clearTimeout(t); t = setTimeout(() => set('notes', e.value), 400); }, onblur: () => { clearTimeout(t); if (e.value !== S.set.notes) set('notes', e.value); } });
  $('#pbody').replaceChildren(e);
}
const MODES = [['save', 'Tasarruf', 'En çok 2 arka plan sekmesi canlı kalır, 5 dakika sonra onlar da kapanır.'], ['balanced', 'Dengeli', 'En çok 5 arka plan sekmesi canlı kalır, 15 dakika sonra kapanır.'], ['keep', 'Hız', 'Sekmeler bellekte tutulur. Çok RAM kullanır.']];
function drawControl() {
  const M = S.mem;
  const live = S.tabs.filter((t) => t.live).sort((a, b) => b.mem - a.mem), s = S.set, f = document.activeElement;
  if (f && $('#pbody').contains(f) && f.type === 'range' && f.matches(':active')) return;
  const slider = (label, k, min, max, step, fmt, off) => { const o = h('output', {}, fmt(s[k])); return h('label', {}, label, h('input', { type: 'range', min: String(min), max: String(max), step: String(step), value: String(s[k] || (off ? max : min)), disabled: off && !s[k], oninput: (e) => { o.textContent = fmt(+e.target.value); }, onchange: (e) => set(k, +e.target.value) }), o); };
  const sw = (label, on, cb) => h('label', {}, h('b', {}, label), h('input', { type: 'checkbox', checked: on, onchange: (e) => { cb(e.target.checked); drawControl(); } }));
  $('#pbody').replaceChildren(...h('div', {},
    h('div.big', {}, M.total ? mb(M.total) : '…'), h('small.note', {}, M.procs ? `${M.procs} süreçte, ayrılan özel bellek` : 'Ölçülüyor'),
    M.engine > 0 && [['Sekmeler', M.total - M.engine - M.back], ['Uzantılar ve arka plan', M.back], ['Motor ve arayüz', M.engine]].map(([n, b]) => h('div.part', {}, h('span', {}, n), h('b', {}, mb(Math.max(0, b))))),
    M.back > 314572800 && h('p.note', {}, `Uzantılar ve arka plan ${M.backs} süreç açmış. Kullanmadığın uzantıları kaldırırsan bellek düşer.`), M.back > 314572800 && h('button.btn', { onclick: () => run('settings') }, 'Uzantıları yönet'),
    h('h2', {}, 'Bellek modu'), h('div.seg', {}, MODES.map(([v, n]) => { const b = h('button', { onclick: () => { set('mem_mode', v); drawControl(); } }, n); b.classList.toggle('on', s.mem_mode === v); return b; })), h('small.note', {}, MODES.find((m) => m[0] === s.mem_mode)?.[2]),
    s.ram_limit_on && h('div.meter', {}, h('i', { style: `width:${Math.min(100, M.total / 10485.76 / s.ram_limit_mb)}%` })),
    h('h2', {}, 'Sınırlayıcılar'),
    sw('Bellek sınırı', s.ram_limit_on, (v) => set('ram_limit_on', v)), s.ram_limit_on && slider('Üst sınır', 'ram_limit_mb', 1024, 16384, 256, (v) => (v / 1024).toFixed(1).replace('.', ',') + ' GB'),
    s.ram_limit_on && h('small.note', {}, 'Sınır aşılınca en uzun süredir bakmadığın sekme bellekten atılır. Açık sekme, ses çalan ve içine yazı yazdığın sekmeler atılmaz.'),
    sw('İşlemci sınırı', s.cpu_limit > 0, (v) => set('cpu_limit', v ? 50 : 0)), s.cpu_limit > 0 && slider('En fazla', 'cpu_limit', 10, 95, 5, (v) => '%' + v),
    sw('Ağ sınırı (sekme başına)', s.net_limit > 0, (v) => set('net_limit', v ? 2048 : 0)), s.net_limit > 0 && slider('En fazla', 'net_limit', 128, 12800, 128, (v) => (v / 1024).toFixed(1).replace('.', ',') + ' MB/sn'),
    h('h2', {}, 'Bellekteki sekmeler'),
    live.length ? live.map((t) => h('div.row', {}, fav(t.url, t.icon), h('span.ti', {}, t.title), h('small', {}, t.mem ? mb(t.mem) : t.asleep ? 'uykuda' : ''), btn('x', 'Kapat', () => run('close:' + t.id)))) : h('small.note', {}, 'Bellekte web sekmesi yok.'),
    h('div.acts', {}, h('button.btn.go', { onclick: () => run('sleepall') }, 'Belleği boşalt'))).children);
}

// ---- iletişim kutusu ----
function dialog(title, fields, ok, extra) {
  const d = $('#dlg'), inp = fields.map(([k, label, v, ph]) => [k, h('input', { name: k, value: v || '', placeholder: ph || '' }), label]);
  const close = () => { d.close(); layout(); };
  d.onclose = layout;
  d.replaceChildren(h('h2', {}, title), h('form', { onsubmit: (e) => { e.preventDefault(); ok(Object.fromEntries(inp.map(([k, i]) => [k, i.value.trim()]))); close(); } },
    inp.map(([, i, l]) => h('label', {}, l, i)), h('div.acts', {}, h('button.btn.go', { type: 'submit' }, 'Kaydet'), h('button.btn', { type: 'button', onclick: close }, 'Vazgeç'), extra && h('button.btn', { type: 'button', onclick: () => { extra[1](); close(); } }, extra[0]))));
  d.showModal(); inp[0][1].select(); layout();
}
const wsDialog = (w) => dialog(w ? 'Çalışma alanını düzenle' : 'Yeni çalışma alanı', [['name', 'Ad', w?.name, 'İş'], ['icon', 'Simge (emoji)', w?.icon || '🎮']], (r) => r.name && send('wsedit', { id: w?.id || 0, name: r.name, icon: r.icon || '•' }), w && S.workspaces.length > 1 && ['Sil (sekmeler ilk alana geçer)', () => send('wsdel', { id: w.id })]);
const nodeDialog = (list, n, parent) => dialog(n ? 'Düzenle' : 'Ekle', [['name', 'Ad', n?.name, 'İsteğe bağlı'], ...(n && !n.url ? [] : [['url', list === 'marks' && !n ? 'Adres (boş bırakırsan klasör olur)' : 'Adres', n?.url, 'ornek.com']])], (r) => (r.name || r.url) && send('node', { v: n ? 'edit' : 'add', list, id: n?.id || parent || 0, ...r }), n && ['Sil', () => send('node', { v: 'del', list, id: n.id })]);

// ---- iç sayfalar ----
const pages = {
  start() {
    if (cur().private) return h('div.priv', {}, h('h1', {}, 'Gizli sekme'), 'Bu sekmede gezdiğin sayfalar geçmişe ve oturuma yazılmaz; çerezler tüm gizli sekmeler kapanınca silinir. Ziyaret ettiğin siteler ve internet sağlayıcın seni yine görebilir.');
    const all = (l) => l.flatMap((n) => [n, ...all(n.children || [])]);
    const f = folder && all(L.dial).find((n) => n.id === folder), items = f ? f.children || [] : L.dial;
    const tile = (n) => { const kids = n.children || []; const e = h('div.tile', { draggable: !f, title: n.url || n.name, onclick: (ev) => { if (ev.target.closest('.ed')) return; n.url ? go(n.url, ev) : (folder = n.id, render(true)); }, onauxclick: (ev) => ev.button === 1 && n.url && go(n.url, ev),
      ondragstart: () => { drag = 'd' + n.id; }, ondragover: (ev) => { ev.preventDefault(); e.classList.add('over'); }, ondragleave: () => e.classList.remove('over'), ondrop: (ev) => { ev.preventDefault(); if (String(drag)[0] === 'd') send('node', { v: 'move', list: 'dial', id: +drag.slice(1), before: n.id }); drag = null; } },
      h('div.box', {}, n.url ? fav(n.url) : h('span.fav.many', {}, kids.slice(0, 4).map((k) => k.url ? fav(k.url) : ic('folder')))), h('span.n', {}, n.name || hostOf(n.url)), btn('edit', 'Düzenle', () => nodeDialog('dial', n), '.ed')); return e; };
    const q = h('input', { placeholder: `${S.set.search_name} ile ara veya adres yaz`, 'aria-label': 'Ara' });
    return h('div.start', {}, h('form', { onsubmit: (e) => { e.preventDefault(); if (q.value.trim()) send('go', { url: q.value }); } }, q),
      h('div.dial', {}, f && h('div.tile', { onclick: () => { folder = 0; render(true); } }, h('div.box', {}, ic('back')), h('span.n', {}, 'Geri')), items.map(tile),
        h('div.tile', { onclick: () => nodeDialog('dial', null, f?.id) }, h('div.box', {}, ic('plus')), h('span.n', {}, 'Site ekle'))));
  },
  history() {
    const list = h('div'), fill = async (s) => {
      const r = await ask('hist', { s }); let day = ''; list.replaceChildren(...r.flatMap((x) => {
        const d = new Date(x.t * 1000), k = d.toLocaleDateString('tr', { day: 'numeric', month: 'long', year: 'numeric', weekday: 'long' }), out = [];
        if (k !== day) { day = k; out.push(h('div.day', {}, k)); }
        const row = h('div.row', { onclick: (e) => { if (!e.target.closest('button')) go(x.url, e); } }, h('time', {}, d.toLocaleTimeString('tr', { hour: '2-digit', minute: '2-digit' })), fav(x.url), h('span.ti', {}, x.title || x.url, h('small', {}, hostOf(x.url))), btn('x', 'Geçmişten sil', () => { send('histdel', { url: x.url }); row.remove(); }));
        return [...out, row];
      })); if (!r.length) list.append(h('p.note', {}, s ? 'Eşleşen sayfa yok.' : 'Geçmiş boş.'));
    };
    fill(''); return h('div.doc', {}, h('h1', {}, 'Geçmiş'), h('input', { type: 'search', placeholder: 'Geçmişte ara', oninput: (e) => fill(e.target.value.trim()) }), list);
  },
  bookmarks() {
    const node = (n, top) => [h('div.row', { onclick: (e) => { if (n.url && !e.target.closest('button')) go(n.url, e); } }, n.url ? fav(n.url) : ic('folder'), h('span.ti', {}, n.name || n.url, n.url && h('small', {}, hostOf(n.url))), !n.url && btn('plus', 'Buraya ekle', () => nodeDialog('marks', null, n.id)), !top && btn('edit', 'Düzenle', () => nodeDialog('marks', n)), !top && btn('x', 'Sil', () => send('node', { v: 'del', list: 'marks', id: n.id }))), n.children && h('div.kids', {}, n.children.map((c) => node(c)))];
    return h('div.doc', {}, h('h1', {}, 'Yer imleri'), L.marks.map((n, i) => node(n, i < 2)));
  },
  downloads() {
    const act = (id, v) => send('dl', { id, v });
    return h('div.doc', {}, h('h1', {}, 'İndirilenler'), D.length ? D.map((d, i) => h('div.row', {}, ic('dl'), h('span.ti', {}, d.path.split(/[\\/]/).pop(), h('small', {}, { run: d.all ? `${mb(d.got)} / ${mb(d.all)}` : 'iniyor', ok: 'tamamlandı', fail: 'başarısız' }[d.state])), d.state === 'run' && d.all > 0 && h('progress', { max: d.all, value: d.got }), d.state === 'ok' && [btn('fwd', 'Aç', () => act(i, 'open')), btn('folder', 'Klasörde göster', () => act(i, 'show'))])).reverse() : h('p.note', {}, 'Bu oturumda indirilen dosya yok.'), D.length > 0 && h('div.acts', {}, h('button.btn', { onclick: () => act(0, 'clear') }, 'Listeyi temizle')));
  },
  import() {
    const box = h('div', {}, h('p.note', {}, 'Tarayıcı profilleri aranıyor…')), path = h('input.txt', { placeholder: 'Bulunamadıysa profil klasörünün yolu' });
    const scan = async (p) => { const r = await ask('scan', { path: p }); box.replaceChildren(...(r.length ? r.map(card) : [h('p.note', {}, p ? 'Bu klasörde tarayıcı profili yok.' : 'Bu bilgisayarda tarayıcı profili bulunamadı. Yolu aşağıya yapıştırabilirsin; tarayıcının "hakkında" sayfasında "Profil" satırında yazar.')])); };
    const card = (p) => {
      const opt = [['settings', 'Ayarlar: arama motoru, açılış, indirme klasörü, yakınlaştırma, site izinleri', p.settings], ['bookmarks', `Hızlı erişim (${p.dial}) ve yer imleri (${p.bookmarks})`, p.dial + p.bookmarks], ['history', `Geçmiş (${p.history} sayfa)`, p.history], ['tabs', `Açık sekmeler (${p.tabs})`, p.tabs], ['extensions', `Uzantılar (${p.extensions}), deneysel`, p.extensions]]
        .map(([k, l, n]) => [k, h('input', { type: 'checkbox', checked: !!n && k !== 'extensions', disabled: !n }), l]);
      const out = h('div'), b = h('button.btn.go', { onclick: async () => { b.disabled = true; b.textContent = 'Aktarılıyor…'; await new Promise((r) => setTimeout(r, 30)); const r = await ask('import', { path: p.path, ...Object.fromEntries(opt.map(([k, i]) => [k, i.checked])) }); b.textContent = 'Aktarıldı'; out.replaceChildren(h('ul', {}, r.map((x) => h('li', {}, x))), h('div.acts', {}, h('button.btn', { onclick: () => run('new') }, 'Gezinmeye başla'))); } }, 'Seçilenleri aktar');
      return h('div.prof', {}, h('h2', {}, p.name), h('code', {}, p.path), opt.map(([, i, l]) => h('label', {}, i, l)), b, out);
    };
    scan(''); return h('div.doc', {}, h('h1', {}, S.set.first_run ? "Kızıl'a hoş geldin" : "Tarayıcından aktar"), h('p', {}, "Eski tarayıcındaki verilerini buraya kopyala. Oradaki hiçbir şey değişmez. Eksiksiz aktarım için önce o tarayıcıyı kapat."), h('p.note', {}, 'Şifreler ayrı bir adımda gelir. Açık oturumlar (çerezler) aktarılamaz.'), h('div.acts', {}, h('button.btn', { onclick: () => run('passwords') }, 'Şifreleri aktar')), box,
      h('div.acts', {}, path, h('button.btn', { onclick: () => scan(path.value) }, 'Bu klasörde ara'), S.set.first_run && h('button.btn', { onclick: () => { set('first_run', false); send('go', { url: 'kizil:start' }); } }, 'Aktarmadan başla')));
  },
  passwords() {
    const list = h('div'), out = h('p.note'); let all = [], q = '';
    const draw = () => list.replaceChildren(...all.filter((x) => (x[0] + x[1]).toLowerCase().includes(q)).slice(0, 400).map(([host, user]) => h('div.row', {}, fav('https://' + host), h('span.ti', {}, host, h('small', {}, user)), btn('x', 'Sil', () => { send('pwdel', { host, user }); all = all.filter((x) => x[0] !== host || x[1] !== user); draw(); }))));
    const load = async () => { all = await ask('pwlist'); draw(); }; load();
    const file = h('input', { type: 'file', accept: '.csv,text/csv', hidden: true, onchange: async () => { const f = file.files[0]; if (!f) return; const r = await ask('pwimport', { text: await f.text() }); file.value = ''; out.textContent = r.err || `${r.added} giriş eklendi, ${r.changed} giriş güncellendi. Şimdi CSV dosyasını sil ve Geri Dönüşüm Kutusu'nu boşalt: içinde şifrelerin açık hâlde yazıyor.`; out.className = r.err ? 'note' : 'warn'; load(); } });
    return h('div.doc', {}, h('h1', {}, 'Şifreler'), h('p', {}, 'Şifrelerini eski tarayıcının kendi dışa aktarma düğmesiyle alıp buraya ekle:'),
      h('ol', {}, h('li', {}, 'Eski tarayıcında ayarlardaki şifre yöneticisini aç.'), h('li', {}, 'Şifreleri dışa aktarma düğmesine bas ve dosyayı kaydet. Windows PIN\'ini sorabilir.'), h('li', {}, 'Aşağıdaki düğmeyle o CSV dosyasını seç.')),
      h('div.acts', {}, h('button.btn.go', { onclick: () => file.click() }, 'CSV dosyasını seç'), h('button.btn', { onclick: () => { if (all.length) dialog('Bütün şifreler silinsin mi?', [['ok', 'Onaylamak için SİL yaz', '']], (r) => { if (r.ok.toLocaleUpperCase('tr') === 'SİL') { send('pwclear'); all = []; draw(); } }); } }, 'Hepsini sil')), file, out,
      h('p.note', {}, 'Şifreler bu bilgisayarda, Windows hesabınla şifrelenmiş olarak saklanır. Giriş sayfasında adres çubuğundaki anahtara basınca doldurulur, kendiliğinden doldurulmaz.'), h('br'), h('input.txt', { type: 'search', placeholder: 'Site veya kullanıcı ara', oninput: (e) => { q = e.target.value.toLowerCase(); draw(); } }), list);
  },
  settings() {
    const s = S.set, row = (t, d, c) => h('div.set', {}, h('div', {}, t, d && h('small', {}, d)), c);
    const chk = (k, t, d) => row(t, d, h('input', { type: 'checkbox', 'aria-label': t, checked: s[k], onchange: (e) => set(k, e.target.checked) }));
    const sel = (k, t, d, o, cb) => { const e = h('select', { 'aria-label': t, onchange: () => cb ? cb(e.value) : set(k, typeof s[k] === 'number' ? +e.value : e.value) }, o.map(([v, l]) => h('option', { value: String(v) }, l))); e.value = String(s[k]); return row(t, d, e); };
    const txt = (k, t, d, ph) => row(t, d, h('input', { 'aria-label': t, value: s[k], placeholder: ph || '', onchange: (e) => set(k, e.target.value.trim()) }));
    const E = [['Google', 'https://www.google.com/search?q=%s'], ['DuckDuckGo', 'https://duckduckgo.com/?q=%s'], ['Yandex', 'https://yandex.com.tr/search/?text=%s'], ['Bing', 'https://www.bing.com/search?q=%s'], ['Brave', 'https://search.brave.com/search?q=%s']];
    if (!E.some((e) => e[1] === s.search_url)) E.push([s.search_name, s.search_url]);
    const file = h('input', { type: 'file', accept: 'image/*', 'aria-label': 'Duvar kâğıdı', onchange: () => { const r = new FileReader(); r.onload = () => send('wallpaper', { data: r.result }); if (file.files[0]) r.readAsDataURL(file.files[0]); } });
    const exts = h('div'), ep = h('input.txt', { placeholder: 'Açılmış uzantı klasörünün yolu' }), le = async () => { const r = await ask('exts'); exts.replaceChildren(...r.map((x) => row(x.name, x.version, h('button.btn', { onclick: async () => { await ask('extdel', { name: x.id }); le(); } }, 'Kaldır')))); }; le();
    const DNS = [['auto', 'Otomatik (en hızlısı)'], ['cloudflare', 'Cloudflare (hızlı)'], ['cloudflare-guard', 'Cloudflare (zararlı site korumalı)'], ['google', 'Google'], ['quad9', 'Quad9 (zararlı site korumalı)'], ['adguard', 'AdGuard (reklam da engeller)'], ['system', 'Kapalı, sistem DNS\'i']];
    if (!DNS.some((d) => d[0] === s.dns)) DNS.push([s.dns, s.dns]);
    const dnsInfo = h('p.note'); ask('dnsstat').then((r) => { dnsInfo.textContent = r.n + r.failed ? `Bu oturumda ${r.n} ad ${r.name} üzerinden şifreli soruldu (ortalama ${r.ms} ms), ${r.cached} ad bellekten geldi` + (r.guarded ? `, ${r.guarded} şüpheli yönlendirme engellendi` : '') + (r.failed ? `. ${r.failed} kez sunucuya ulaşılamadı` : '') + '.' : ''; });
    const dnsOut = h('div'), dnsRow = () => {
      const e = h('select', { 'aria-label': 'Yerleşik DNS', onchange: () => { if (e.value !== '+') return set('dns', e.value); e.value = s.dns; dialog('Özel DNS', [['url', 'DNS-over-HTTPS adresi', '', 'https://dns.ornek.com/dns-query']], (r) => { if (/^https:\/\/[^\s:/]+(\/\S*)?$/.test(r.url)) { set('dns', r.url); render(true); } }); } }, [...DNS, ['+', 'Özel adres…']].map(([v, l]) => h('option', { value: v }, l))); e.value = s.dns;
      const b = h('button.btn', { onclick: async () => { b.disabled = true; const l = DNS.filter((d) => d[0] !== 'system' && d[0] !== 'auto'); dnsOut.replaceChildren(...l.map(([v, n]) => { const o = h('small', {}, 'sınanıyor…'); ask('dnstest', { v }).then((r) => { o.textContent = r.err ? 'ulaşılamadı' : r.ms + ' ms'; o.title = r.err || ''; }); return h('div.row', {}, h('span.ti', {}, n), o); })); setTimeout(() => { b.disabled = false; }, 3000); } }, 'Hızları sına');
      return row('Yerleşik DNS', 'Site adları şifreli sorulur, internet sağlayıcın sorguları göremez. Ulaşılamazsa sistem DNS\'i kullanılır. Kapalıyken açmak ve vekil sunucu değişiklikleri yeniden başlatma ister.', h('div.duo', {}, e, b));
    };
    const apps = h('div', {}, s.apps.map((a, i) => row(a.name, a.url, h('button.btn', { onclick: () => { set('apps', s.apps.filter((_, j) => j !== i)); render(true); } }, 'Kaldır'))));
    return h('div.doc', {}, h('h1', {}, 'Ayarlar ', h('span.ver', {}, document.body.dataset.v)),
      h('h2', {}, 'Görünüm'), sel('theme', 'Tema', '', [['dark', 'Koyu'], ['light', 'Açık']]), row('Vurgu rengi', '', h('input', { type: 'color', 'aria-label': 'Vurgu rengi', value: s.accent, oninput: (e) => document.documentElement.style.setProperty('--ac', e.target.value), onchange: (e) => set('accent', e.target.value) })),
      row('Duvar kâğıdı', 'Başlangıç sayfasında görünür', s.wallpaper ? h('button.btn', { onclick: () => send('wallpaper', {}) }, 'Kaldır') : file), chk('bookmarks_bar', 'Yer imleri çubuğu', 'Adres çubuğunun altında göster'), chk('force_dark', 'Sayfaları koyu göster', 'Koyu teması olmayan sitelere de uygular'),
      sel('default_zoom', 'Varsayılan yakınlaştırma', 'Bir sitede değiştirdiğin oran o site için ayrıca hatırlanır', [...new Set([0.8, 0.9, 1, 1.1, 1.25, 1.5, s.default_zoom])].sort((a, b) => a - b).map((z) => [z, '%' + Math.round(z * 100)])),
      h('h2', {}, 'Gezinme'), sel('on_start', 'Açılışta', 'Sekmeler listeye gelir, tıkladıkça yüklenir', [['session', 'Kaldığım yerden devam et'], ['start', 'Hızlı erişimi aç']]), sel('search_url', 'Arama motoru', '', E.map(([n, u]) => [u, n]), (v) => { set('search_name', E.find((e) => e[1] === v)[0]); set('search_url', v); }), txt('download_dir', 'İndirme klasörü', 'Yeni açılan sekmelerde geçerli olur', 'İndirilenler'), chk('gestures', 'Fare hareketleri', 'Sağ tuşu basılı tut: sola geri, sağa ileri, aşağı yeni sekme, yukarı yenile'),
      h('h2', {}, 'Bellek'), sel('mem_mode', 'Bellek modu', 'Kapanan sekme listede kalır, tıklayınca aynı yerden açılır. Ses çalan ve metin yazdığın sekmeler kapanmaz', MODES.map(([v, n]) => [v, n])), h('p.note', {}, 'Bellek, işlemci ve ağ sınırları yan çubuktaki Kontrol panelinde.'),
      h('h2', {}, 'Reklam engelleyici'), chk('adblock', 'Reklam, izleyici ve zararlı siteleri engelle', 'uBlock Origin, EasyList, AdGuard Türkçe ve URLhaus listeleri'), row('Filtre listeleri', s.filters_at ? `${s.filters_rules.toLocaleString('tr')} kural, ${new Date(s.filters_at * 1000).toLocaleDateString('tr', { day: 'numeric', month: 'long' })}. 4 günde bir kendini yeniler` : 'Hazırlanıyor', h('button.btn', { onclick: (e) => { e.target.disabled = true; e.target.textContent = 'Güncelleniyor…'; send('filters'); } }, 'Şimdi güncelle')), h('label', {}, h('small.note', {}, 'Ek engellenecek alan adları, her satıra bir tane (yeni açılan sekmelerde geçerli olur)'), h('textarea', { value: s.adblock_extra.join('\n'), onchange: (e) => set('adblock_extra', e.target.value.split('\n').map((l) => l.trim().toLowerCase()).filter((l) => /^[a-z0-9.-]+\.[a-z]{2,}$/.test(l))) })),
      s.adblock_off.map((x) => row(x, 'Engelleme kapalı', h('button.btn', { onclick: () => { set('adblock_off', s.adblock_off.filter((y) => y !== x)); render(true); } }, 'Yeniden engelle'))),
      h('h2', {}, 'Yan panel uygulamaları'), apps, h('div.acts', {}, h('button.btn', { onclick: () => dialog('Uygulama ekle', [['name', 'Ad', '', 'Instagram'], ['url', 'Adres', '', 'instagram.com']], (r) => { if (!r.url) return; const url = /^https?:\/\//.test(r.url) ? r.url : 'https://' + r.url; set('apps', [...s.apps, { name: r.name || hostOf(url), url }]); render(true); }) }, 'Uygulama ekle')),
      h('h2', {}, 'Uzantılar (deneysel)'), h('p.note', {}, 'Uzantılar arka planda çalışır; araç çubuğu düğmeleri ve açılır pencereleri desteklenmez.'), exts, h('div.acts', {}, ep, h('button.btn', { onclick: async () => { await ask('extadd', { path: ep.value }); le(); } }, 'Klasörden ekle')),
      h('h2', {}, 'Ağ ve gizlilik'), S.mac ? h('p.note', {}, 'macOS\'ta motor Apple\'ın WebKit\'idir ve sistemin DNS ayarını kullanır.') : [dnsRow(), dnsOut, dnsInfo], chk('https_first', 'Önce şifreli bağlantı', 'http adresleri https ile dener, olmazsa uyararak açar'), sel('tracking', 'İzleme koruması', 'Sitelerin seni başka sitelerde izlemesini sınırlar. Katı seçenek bazı siteleri bozabilir', [['balanced', 'Dengeli'], ['strict', 'Katı'], ['off', 'Kapalı']]), chk('dns_guard', 'Yerel ağ koruması', 'Bir sitenin modemine veya evdeki cihazlara yönlenmesini engeller'), chk('clean_links', 'Takip parametrelerini temizle', 'Bağlantılardan utm_source, fbclid, gclid gibi ekleri çıkarır'), txt('proxy', 'Vekil sunucu (proxy)', 'Yeniden başlatınca geçerli olur. Doluysa yerleşik DNS devre dışı kalır', 'socks5://127.0.0.1:1080'), row('Şifreler', 'Kayıtlı girişler ve şifre aktarma', h('button.btn', { onclick: () => run('passwords') }, 'Şifreleri aç')), row('Tarayıcı verileri', 'Ayar, yer imi, geçmiş ve sekmeler', h('button.btn', { onclick: () => run('import') }, "Tarayıcından aktar")), row('Geçmişi sil', '', h('button.btn', { onclick: () => send('clear', { history: true }) }, 'Geçmişi sil')), row('Çerez ve önbelleği sil', 'Tüm sitelerdeki oturumların kapanır', h('button.btn', { onclick: () => send('clear', { site: true }) }, 'Site verilerini sil')),
      h('h2', {}, 'Yapımcılar'), row('Ozispro', 'Fikir, tasarım kararları, deneme ve yayın', ''), row('Claude', 'Anthropic\'in yapay zekâsı: kodun yazımı', ''),
      h('h2', {}, 'Lisans'), h('p.note', {}, 'Copyright (C) 2026 Ozispro. Kızıl özgür yazılımdır: GNU Genel Kamu Lisansı sürüm 3 (GPL-3.0) koşullarıyla kullanabilir, değiştirebilir ve dağıtabilirsin. Hiçbir garanti verilmez.'),
      h('div.acts', {}, h('button.btn', { onclick: () => send('go', { url: 'https://github.com/Ozispro/kizil' }) }, 'Kaynak kod'), h('button.btn', { onclick: () => send('go', { url: 'kizil:licenses' }) }, 'Lisans metinleri')));
  },
  licenses() {
    const t = h('pre.lic'); ask('licenses').then((x) => { t.textContent = x; });
    return h('div.doc', {}, h('h1', {}, 'Lisanslar'), t);
  },
};
function render(force) {
  const u = cur().url, inner = u.startsWith('kizil:'), p = $('#page');
  const key = inner ? S.active + u : '';
  if (!force && key === shown) return;
  const move = key !== shown || folder !== lastFolder; if (key !== shown) folder = 0; lastFolder = folder;
  const y = key === shown ? p.scrollTop : 0; shown = key;
  p.hidden = !inner; if (!inner) return p.replaceChildren();
  const n = u.slice(6); p.replaceChildren((pages[n] || pages.start)()); p.scrollTop = y; if (move) anim(p.firstElementChild, [{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], 200);
  const wall = S.set.wallpaper && !cur().private && (n === 'start' || !pages[n]); p.classList.toggle('wall', wall); p.style.backgroundImage = wall ? `url(/wallpaper?${wallV})` : '';
}
let wallV = Date.now(), lastFolder = 0;
function drawMarks() {
  const on = S.set.bookmarks_bar && !!L.marks[0]?.children?.length, m = $('#marks'); m.classList.toggle('on', on); if (!on) return;
  m.replaceChildren(...(L.marks[0]?.children || []).slice(0, 40).map((n) => h('button', { title: n.url || n.name, onclick: (e) => n.url ? go(n.url, e) : run('bookmarks'), onauxclick: (e) => n.url && go(n.url, e) }, n.url ? fav(n.url) : ic('folder'), h('span', {}, n.name))));
}

let tt;
window.K = { on(kind, d) {
  if (kind === 'reply') { waits.get(d[0])?.(d[1]); waits.delete(d[0]); }
  else if (kind === 'toast') { const t = $('#toast'); t.textContent = d; t.title = d; t.classList.add('on'); clearTimeout(tt); tt = setTimeout(() => t.classList.remove('on'), 3500); }
  else if (kind === 'focus') { if (d === 'tabsearch') tabSearch(); else { A.focus(); A.select(); } }
  else if (kind === 'downloads') { D = d; if (S && cur().url === 'kizil:downloads') render(true); }
  else if (kind === 'lib') { L = d; if (S) { drawMarks(); if (['kizil:start', 'kizil:bookmarks'].includes(cur().url)) render(true); } }
  else if (kind === 'icon') { if (d) { iv.set(d, (iv.get(d) || 0) + 1); } else ivAll++; if (S) { drawTabs(); if (!d) { sig = ''; drawSide(); drawMarks(); if (cur().url === 'kizil:start') render(true); } } }
  else if (kind === 'set') SET = d;
  else if (kind === 'state') {
    const old = S; S = d; S.set = SET; const oldSet = drawn; drawn = { ...SET }; const c = cur(), s = S.set;
    if (oldSet && oldSet.wallpaper !== s.wallpaper) { wallV = Date.now(); if (c.url.startsWith('kizil:')) render(true); }
    document.documentElement.style.setProperty('--ac', s.accent); document.documentElement.classList.toggle('light', s.theme === 'light'); document.body.classList.toggle('max', S.max || S.full);
    if (!drag) drawTabs();
    const ns = JSON.stringify([S.workspaces, S.ws, S.wscount, s.apps, c.url.startsWith('kizil:') && c.url, panel]); if (ns !== sig) { sig = ns; drawSide(); }
    if (oldSet?.bookmarks_bar !== s.bookmarks_bar) drawMarks();
    if (old?.active !== S.active) { const was = old?.tabs.find((t) => t.id === old.active)?.url || ''; if (mode === 'addr' && (document.activeElement !== A || c.url !== 'kizil:start' || A.value === pretty(was))) A.value = pretty(c.url); closeDrop(); }
    if (document.activeElement !== A) A.value = pretty(c.url);
    $('#back').disabled = !S.back; $('#fwd').disabled = !S.fwd; $('#reload').replaceChildren(ic(c.loading ? 'x' : 'reload')); $('#reload').disabled = c.url.startsWith('kizil:');
    $('#lock').replaceChildren(ic(c.url.startsWith('https:') ? 'lock' : c.url.startsWith('http:') ? 'warn' : 'find')); $('#lock').className = c.url.startsWith('http:') ? 'bad' : ''; $('#lock').title = c.url.startsWith('http:') ? 'Bağlantı güvenli değil' : '';
    const web = /^https?:/.test(c.url), off = s.adblock_off.includes(hostOf(c.url)); $('#shield').hidden = !web || !s.adblock; $('#shield').replaceChildren(ic('shield'), off ? 'kapalı' : String(S.blocked || '')); $('#shield').title = off ? 'Reklam engelleme bu sitede kapalı. Açmak için tıkla' : 'Reklam engelleme açık. Bu sitede kapatmak için tıkla';
    $('#key').hidden = !S.logins; document.body.classList.toggle('busy', !!c.loading); $('#heart').hidden = !web; $('#heart').classList.toggle('on', S.marked);
    document.querySelector('.w[data-w=max]').replaceChildren(ic(S.max ? 'rest' : 'max'));
    if (panel === 'control') drawControl(); render(); layout();
  }
} };

addEventListener('keydown', (e) => {
  const c = S?.mac ? e.metaKey || (e.ctrlKey && e.key === 'Tab') : e.ctrlKey, s = e.shiftKey, a = e.altKey, k = e.keyCode, d = k - 48;
  const m = c && !a ? (!s ? { 84: 'new', 78: 'new', 87: 'close', 9: 'next', 76: 'address', 32: 'tabsearch', 68: 'bookmark', 72: 'history', 74: 'downloads', 187: 'zoomin', 107: 'zoomin', 189: 'zoomout', 109: 'zoomout', 48: 'zoomreset', 82: 'reload' }[k] || (d >= 1 && d <= 8 ? 'go:' + d : d === 9 ? 'go:last' : null) : { 84: 'reopen', 78: 'private', 9: 'prev', 66: 'bookmarks', 83: 'snapshot' }[k]) : a && !c ? { 37: 'back', 39: 'forward', 68: 'address' }[k] : !s && !c ? { 116: 'reload', 117: 'address', 120: 'reader', 122: 'fullscreen', 123: 'devtools' }[k] : null;
  if (m) { e.preventDefault(); run(m); }
});
addEventListener('contextmenu', (e) => { if (!e.target.matches('input,textarea')) e.preventDefault(); });
addEventListener('mousedown', (e) => { if (e.button === 1) e.preventDefault(); });
addEventListener('resize', layout);
send('ready');
