/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
// Sayfa betiklerinin gördüğü tarayıcı nesneleri. Belgenin kendisi Rust tarafında durur; buradaki
// nesneler yalnızca düğüm numarası taşır. N: Rust'ın sunduğu işlevler (yalnızca bu sayfanın belgesine dokunur).
// FIRE: dili V8 çalıştırıyor (+Fire); Boa için konmuş önlemler o zaman gerekmez.
((N, G, FIRE, KIN) => {
  'use strict';
  // ---- eklenti dünyaları (yalnız V8) ----
  // Eklentinin içerik betikleri aynı belgeye başka bir dünyadan bakar: bu dosya orada bir kez daha çalışır, nesneler hiç karışmaz.
  // Dünyalar yalnızca kopyalanan değerlerle ve düğüm numaralarıyla haberleşir. EXT: bu dünya kimin; PART: sırası (0 sayfanın kendisi);
  // FIRST_NO: zamanlayıcı ve istek numaraları karışmasın diye her dünyada başka yerden başlar
  const EXT = KIN ? JSON.parse(KIN) : null, PART = EXT?.part || 0, FIRST_NO = PART * 2 ** 25;
  /** crowd: başka dünya var mı; far: onlardan biri değişiklikleri izliyor mu; away: dinledikleri olaylar */
  let crowd = PART > 0, far = false; const away = new Set();
  const cast = (...a) => N.cast(a), ask = (...a) => N.ask(a);
  if (PART) { const l = N.listen; N.listen = (i, t) => { if (!away.has(t)) { away.add(t); cast('ear', t); } return l(i, t); }; }
  // Boa `source` içinde zaten kaçışlı `/` imini ikinci kez kaçırıyor
  if (!FIRE) { const g = Object.getOwnPropertyDescriptor(RegExp.prototype, 'source').get, cache = new Map(); Object.defineProperty(RegExp.prototype, 'source', { configurable: true, get() { const s = g.call(this); if (!s.includes('\\\\/')) return s; let r = cache.get(s); if (r === undefined) { r = ''; const o = s.replaceAll('\\/', '/'); let c = false; for (let i = 0; i < o.length; i++) { const x = o[i]; if (x === '\\') { r += x + (o[++i] ?? ''); continue; } if (x === '[') c = true; else if (x === ']') c = false; r += x === '/' && !c ? '\\/' : x; } if (cache.size > 200) cache.clear(); cache.set(s, r); } return r; } }); }
  const { Promise } = G, first = Promise.prototype.then, settled = Promise.resolve();
  const custom = new Map(), roots = new Set(), W = new Map(), def = (o, k, get, set) => Object.defineProperty(o, k, { get, set: set || (() => {}), configurable: true, enumerable: true });
  const str = (v) => (v === null || v === undefined ? String(v) : String(v));
  let mishap = null, keepFile = null, unseen = null;
  // Belge değiştikçe artar: canlı listeler kendini buna göre yeniler
  let tick = 0; const stir = () => { tick++; if (crowd) N.stir(true); }; for (const k of ['put', 'off', 'fill', 'html', 'fold']) { const f = N[k]; N[k] = (a, b, c) => { stir(); return f(a, b, c); }; }
  for (const k of ['set', 'del']) { const f = N[k], L = new Set(['class', 'id', 'name', 'type', 'form', 'href']); N[k] = (a, b, c) => { if (L.has(b)) stir(); return f(a, b, c); }; }
  // Betiğin bastığı öğenin kendi işi; blob: bağlantısı dosya olarak verilir
  const press = (e) => { const b = e.closest('button,input'), f = b && !b.disabled && (b.type === 'submit' || b.type === 'image') && b.form; if (f) return f.requestSubmit(b); if (!(keepFile && e instanceof HTMLAnchorElement && keepFile(e))) N.act(e.$kz); };
  const report = (e) => { try { const m = e instanceof Error ? `${e.name}: ${e.message}` : '', s = e && e.stack || '', c = FIRE && N.near(e); N.log('Hata: ' + (m && !s.includes(m) ? m + '\n' + s : s || String(e)).replace('\n', () => (c ? '\n    kod: ' + c : '') + '\n')); } catch {} if (mishap) try { mishap(e); } catch {} };

  // Dev uzunluklar bütün programın belleğini tüketebilir; makul sınırın üstü hata verir
  const cap = (o, k, big) => { const f = o[k]; Object.defineProperty(o, k, { value: function (...a) { if (big(this, a) > 3e7) throw new RangeError('Çok uzun'); return Reflect.apply(f, this, a); }, writable: true, configurable: true }); };
  if (!FIRE) { cap(String.prototype, 'repeat', (t, a) => Math.max(+a[0] || 0, String(t).length * (+a[0] || 0) / 8)); for (const k of ['padStart', 'padEnd']) cap(String.prototype, k, (t, a) => +a[0] || 0);
  for (const k of ['join', 'fill', 'concat', 'toString']) cap(Array.prototype, k, (t) => (t && +t.length) || 0); cap(Array, 'from', (t, a) => (a[0] && +a[0].length) || 0); }

  // ---- olaylar ----
  const L = new WeakMap();
  const lis = (t) => { let m = L.get(t); if (!m) L.set(t, m = new Map()); return m; };
  // `addEventListener(…)` tek başına çağrılınca `this` yoktur: hedef penceredir
  class EventTarget {
    addEventListener(type, fn, o) {
      if (!fn) return;
      const c = typeof o === 'boolean' ? { capture: o } : o || {}, t = this ?? G, m = lis(t), l = m.get(type) || m.set(type, []).get(type);
      if (l.some((x) => x.fn === fn && x.capture === !!c.capture)) return;
      // Pencereye ve belgeye konan kaydırma dinleyicileri, tersi istenmedikçe kaydırmayı durduramaz
      const x = { fn, capture: !!c.capture, once: !!c.once, calm: c.passive ?? ((type === 'wheel' || type === 'touchstart' || type === 'touchmove') && (!(t instanceof Element) || top1(t))) };
      l.push(x);
      if (type === 'wheel' && !x.calm) N.listen(-1, '!wheel');
      if (c.signal) c.signal.addEventListener('abort', () => t.removeEventListener(type, fn, c));
      N.listen(t instanceof Node ? t.$kz : -1, String(type));
    }
    removeEventListener(type, fn, o) {
      const cap = !!(typeof o === 'boolean' ? o : o && o.capture), m = L.get(this ?? G), l = m && m.get(type);
      if (l) { const i = l.findIndex((x) => x.fn === fn && x.capture === cap); if (i >= 0) l.splice(i, 1); }
    }
    dispatchEvent(ev) { const t = this ?? G, ok = dispatch(t, ev); if (FIRE && ok && ev.type === 'click' && ev instanceof MouseEvent && t instanceof HTMLAnchorElement) press(t); return ok; }
  }
  const edge = (e, a, b) => { const c = getComputedStyle(e); return (parseFloat(c[a]) || 0) + (parseFloat(c[b]) || 0); };
  // Belgenin kendisini kaydıran öğe
  const top1 = (e) => e === document.documentElement || e === document.body;
  // Gövde kendi içinde kaydırılıyorsa kaydırma sayfanın değil onundur
  // Yazılan işaretlemeyi, konacağı öğenin içindeymiş gibi okur
  // Parça, konacağı öğenin kurallarıyla okunur: `<tr>` yalnızca tablo parçalarının içinde anlamlıdır
  const shell = (p, h) => { const e = p instanceof Element && p.localName !== 'html', k = N.make(e ? N.tag(p.$kz) : 'body', e ? N.space(p.$kz) : 0), t = new Element(KEY, k); W.set(k, t); N.html(k, String(h)); const l = [...t.childNodes]; return l; };
  const spill = (e, i) => (wide(e) ? Math.round((N.span(e.$kz) || [0, 0])[i]) : 0);
  // Standart sayfada gövdenin kaydırması sayfanınki değildir: hep 0 okunur, yazmak bir şey yapmaz
  const inert = (e) => e === document.body && document.compatMode === 'CSS1Compat' && !N.roll(e.$kz);
  // Sayfanın kaydırılması yalnız eski kipteki belgede gövdenin sayılır
  const page2 = (e) => e === document.documentElement || e === document.body && document.compatMode === 'BackCompat' && !N.roll(e.$kz);
  const page1 = (e) => e === document.documentElement || e === document.body && !N.roll(e.$kz);
  // Olay yolu: yuvaya konan düğüm yuvadan, gölge kökü ev sahibinden geçer
  const parentOf = (t, ev, root) => { if (!(t instanceof Node)) return null; /* Dosyaların `load` olayı pencereye varmaz: varsa web-vitals her dosyada dinleyicilerini ikiye katlıyordu */ if (t === document) return ev && ev.type === 'load' ? null : window; if (t instanceof ShadowRoot) return ev && !ev.composed && t === root ? null : t.host; if (roots.size) { const s = wrap(N.slot(t.$kz)); if (s) return s; } return t.parentNode; };
  // Dışarıdaki dinleyici, gölge ağacının içindeki hedefi ev sahibi olarak görür
  const aim = (t, p) => { while (t instanceof Node) { const r = t.getRootNode(); if (!(r instanceof ShadowRoot)) return t; for (let x = p; x instanceof Node; x = x instanceof ShadowRoot ? x.host : x.parentNode) if (x === r) return t; t = r.host; } return t; };
  // Eski sayfaların işlevleri olayı `window.event`ten okur
  let nowEv;
  function call(t, ev, cap) {
    const was = nowEv; nowEv = ev; try { callIn(t, ev, cap); } finally { nowEv = was; }
  }
  function callIn(t, ev, cap) {
    ev.currentTarget = t;
    const m = L.get(t), l = m && m.get(ev.type);
    if (l) for (const x of [...l]) {
      if (cap !== null && x.capture !== cap || !l.includes(x)) continue;
      if (x.once) t.removeEventListener(ev.type, x.fn, x.capture);
      ev.$calm = x.calm;
      try { typeof x.fn === 'function' ? x.fn.call(t, ev) : x.fn.handleEvent(ev); } catch (e) { report(e); }
      ev.$calm = false;
      if (ev.$now) return;
    }
    if (cap !== true) {
      const h = t['on' + ev.type];
      if (typeof h === 'function') try { const x = t === G && ev instanceof ErrorEvent, r = x ? h.call(t, ev.message, ev.filename, ev.lineno, ev.colno, ev.error) : h.call(t, ev); if (r === x) ev.preventDefault(); } catch (e) { report(e); }
    }
  }
  // Olayın sırası: 0…n-1 yakalama, n hedefin kendisi, sonrası kabarma. Başka dünyada durdurulan olay ($lim) burada da orada kesilir
  function deliver(t, ev) {
    ev.target = ev.target || t; ev.$stop = ev.$now = false;
    const path = [], root = roots.size && t instanceof Node ? t.getRootNode() : null;
    for (let p = parentOf(t, ev, root); p; p = parentOf(p, ev, root)) path.push(p);
    ev.$path = [t, ...path];
    const n = path.length, lim = ev.$lim ?? Infinity, cut = (q) => { if (!ev.$stop) return false; ev.$cut = q * 2 + (ev.$now ? 0 : 1); return true; };
    if (root instanceof ShadowRoot) {
      const at = path.map((p) => aim(t, p));
      ev.eventPhase = 1; for (let i = n - 1; i >= 0; i--) { const q = n - 1 - i; if (q * 2 >= lim) return !ev.defaultPrevented; ev.target = at[i]; ev.eventPhase = at[i] === path[i] ? 2 : 1; call(path[i], ev, true); if (cut(q)) return !ev.defaultPrevented; }
      ev.target = t; ev.eventPhase = 2; if (n * 2 < lim) call(t, ev, null); cut(n);
      for (let i = 0; i < n && !ev.$stop && (n + 1 + i) * 2 < lim; i++) { ev.target = at[i]; if (at[i] === path[i]) ev.eventPhase = 2; else if (ev.bubbles) ev.eventPhase = 3; else continue; call(path[i], ev, false); cut(n + 1 + i); }
      ev.eventPhase = 0; ev.currentTarget = null; ev.target = aim(t, document);
      return !ev.defaultPrevented;
    }
    ev.eventPhase = 1; for (let i = n - 1; i >= 0; i--) { const q = n - 1 - i; if (q * 2 >= lim) return !ev.defaultPrevented; call(path[i], ev, true); if (cut(q)) return !ev.defaultPrevented; }
    ev.eventPhase = 2; if (n * 2 < lim) call(t, ev, null); cut(n);
    if (ev.bubbles && !ev.$stop) { ev.eventPhase = 3; for (let i = 0; i < n && (n + 1 + i) * 2 < lim; i++) { call(path[i], ev, false); if (cut(n + 1 + i)) break; } }
    ev.eventPhase = 0; ev.currentTarget = null;
    return !ev.defaultPrevented;
  }
  /** Olay önce öteki dünyalara gider; orada engellenen ya da durdurulan burada da öyledir */
  function dispatch(t, ev) {
    if (crowd && (PART || away.has(ev.type))) spread(t, ev);
    return deliver(t, ev);
  }
  let whose = null, whom = null; // iç sayfanın penceresi ⇄ düğümü (isci.js)
  const DULL = new Set(['target', 'currentTarget', 'srcElement', 'view', 'eventPhase', 'ports', 'path']), LISTS = new Set(['touches', 'targetTouches', 'changedTouches']);
  const spread = (t, ev) => {
    const id = t === G ? -1 : t instanceof Node ? t.$kz : null; if (id === null) return;
    const o = { __proto__: null }, refs = { __proto__: null }; let name = 'Event';
    for (let p = ev; (p = Object.getPrototypeOf(p));) { const c = p.constructor?.name; if (/^[A-Z]\w*Event$/.test(c)) { name = c; break; } }
    for (const k of Object.keys(ev)) {
      if (k[0] === '$' || DULL.has(k)) continue; const v = ev[k], y = typeof v;
      if (v === null || y !== 'object' && y !== 'function' && y !== 'symbol') o[k] = v;
      else if (v instanceof Node) refs[k] = v.$kz;
      else if (k === 'source') { if (v === G) refs[k] = -1; else o[k] = whose?.(v) ?? null; }
      else if (LISTS.has(k)) o[k] = [...v].map((x) => ({ identifier: x.identifier, clientX: x.clientX, clientY: x.clientY, pageX: x.pageX, pageY: x.pageY, screenX: x.screenX, screenY: x.screenY, target: x.target instanceof Node ? x.target.$kz : -1 }));
      else if (k === 'data' || k === 'detail') try { N.crew('copy', v); o[k] = v; } catch { o[k] = null; }
    }
    for (const r of cast('event', id, name, o, refs)) { if (r % 2 && ev.cancelable) ev.defaultPrevented = true; const c = (r >> 1) - 1; if (c >= 0) ev.$lim = Math.min(ev.$lim ?? Infinity, c); }
  };
  const felt = (id, name, o, refs) => {
    const t = id < 0 ? G : wrap(id); if (!t) return 0; let ev; try { ev = new G[name](o.type, {}); } catch { ev = new Event(o.type); }
    for (const k of Object.keys(o)) try { ev[k] = k === 'source' ? whom?.(o[k]) ?? null : LISTS.has(k) ? o[k].map((x) => ({ ...x, target: x.target < 0 ? null : wrap(x.target) })) : o[k]; } catch {}
    for (const k of Object.keys(refs)) try { ev[k] = refs[k] < 0 ? G : wrap(refs[k]); } catch {}
    deliver(t, ev); if (o.type === 'scroll' || o.type === 'resize') looks();
    return (ev.defaultPrevented ? 1 : 0) + (ev.$cut === undefined ? 0 : (ev.$cut + 1) * 2);
  };
  class Event {
    constructor(type, o = {}) { this.type = String(type); this.bubbles = !!o.bubbles; this.cancelable = !!o.cancelable; this.composed = !!o.composed; this.defaultPrevented = false; this.target = this.currentTarget = this.srcElement = null; this.timeStamp = N.now(); this.isTrusted = false; this.eventPhase = 0; }
    preventDefault() { if (this.cancelable && !this.$calm) this.defaultPrevented = true; }
    stopPropagation() { this.$stop = true; }
    stopImmediatePropagation() { this.$stop = this.$now = true; }
    composedPath() { return this.$path || []; }
    initEvent(t, b, c) { this.type = t; this.bubbles = !!b; this.cancelable = !!c; }
    get returnValue() { return !this.defaultPrevented; } set returnValue(v) { if (!v) this.preventDefault(); }
    set cancelBubble(v) { if (v) this.$stop = true; }
  }
  const evc = (name, base, d) => ({ [name]: class extends base { constructor(t, o = {}) { super(t, o); for (const k in d) this[k] = k in o ? o[k] : d[k]; } } })[name];
  const CustomEvent = evc('CustomEvent', Event, { detail: null }); CustomEvent.prototype.initCustomEvent = function (t, b, c, d) { this.initEvent(t, b, c); this.detail = d; };
  const UIEvent = evc('UIEvent', Event, { view: null, detail: 0, composed: true });
  UIEvent.prototype.initUIEvent = function (t, b, c, v = null, d = 0) { this.initEvent(t, b, c); this.view = v; this.detail = d; };
  const mods = { ctrlKey: false, shiftKey: false, altKey: false, metaKey: false };
  const MouseEvent = evc('MouseEvent', UIEvent, { ...mods, clientX: 0, clientY: 0, pageX: 0, pageY: 0, screenX: 0, screenY: 0, x: 0, y: 0, button: 0, buttons: 0, which: 1, relatedTarget: null, movementX: 0, movementY: 0 });
  for (const [k, c, s] of [['offsetX', 'clientX', 'left'], ['offsetY', 'clientY', 'top']]) Object.defineProperty(MouseEvent.prototype, k, { get() { const t = this.target; return t instanceof Element ? this[c] - t.getBoundingClientRect()[s] : this[c]; }, configurable: true, enumerable: true });
  const PointerEvent = evc('PointerEvent', MouseEvent, { pointerId: 1, pointerType: 'mouse', isPrimary: true, width: 1, height: 1, pressure: 0, tangentialPressure: 0, tiltX: 0, tiltY: 0, twist: 0, altitudeAngle: Math.PI / 2, azimuthAngle: 0 }); PointerEvent.prototype.getCoalescedEvents = function () { return this.isTrusted === false ? [] : [this]; }; PointerEvent.prototype.getPredictedEvents = () => [];
  MouseEvent.prototype.initMouseEvent = function (t, b, c, v, d, sx = 0, sy = 0, x = 0, y = 0, ctrlKey = false, altKey = false, shiftKey = false, metaKey = false, button = 0, relatedTarget = null) { this.initUIEvent(t, b, c, v, d); Object.assign(this, { screenX: sx, screenY: sy, clientX: x, clientY: y, x, y, pageX: x + (globalThis.scrollX || 0), pageY: y + (globalThis.scrollY || 0), ctrlKey, altKey, shiftKey, metaKey, button, relatedTarget }); };
  const WheelEvent = evc('WheelEvent', MouseEvent, { deltaX: 0, deltaY: 0, deltaMode: 0 });
  const KeyboardEvent = evc('KeyboardEvent', UIEvent, { ...mods, key: '', code: '', keyCode: 0, which: 0, charCode: 0, repeat: false, location: 0, isComposing: false }); MouseEvent.prototype.getModifierState = KeyboardEvent.prototype.getModifierState = function (k) { return !!this[{ Control: 'ctrlKey', Shift: 'shiftKey', Alt: 'altKey', Meta: 'metaKey' }[k]]; };
  const FocusEvent = evc('FocusEvent', UIEvent, { relatedTarget: null }), InputEvent = evc('InputEvent', UIEvent, { data: null, inputType: '' }), SubmitEvent = evc('SubmitEvent', Event, { submitter: null });
  const MessageEvent = evc('MessageEvent', Event, { data: null, origin: '', source: null, ports: [] }), ErrorEvent = evc('ErrorEvent', Event, { message: '', filename: '', lineno: 0, colno: 0, error: null }), PromiseRejectionEvent = evc('PromiseRejectionEvent', Event, { promise: null, reason: undefined }), ProgressEvent = evc('ProgressEvent', Event, { lengthComputable: false, loaded: 0, total: 0 });
  const HashChangeEvent = evc('HashChangeEvent', Event, { oldURL: '', newURL: '' }), PopStateEvent = evc('PopStateEvent', Event, { state: null }), AnimationEvent = evc('AnimationEvent', Event, { animationName: '' }), TransitionEvent = evc('TransitionEvent', Event, { propertyName: '' }), StorageEvent = evc('StorageEvent', Event, { key: null }), TouchEvent = evc('TouchEvent', UIEvent, { ...mods, touches: [], targetTouches: [], changedTouches: [] });

  // ---- düğümler ----
  const SPACES = ['http://www.w3.org/1999/xhtml', 'http://www.w3.org/2000/svg', 'http://www.w3.org/1998/Math/MathML'];
  // Kendi sınıfı olmayan bilinen öğeler; geri kalanlar HTMLUnknownElement'tir
  const KNOWN = /-|^(?:abbr|acronym|address|article|aside|b|basefont|bdi|bdo|big|center|cite|code|dd|dfn|dt|em|figcaption|figure|footer|header|hgroup|i|kbd|main|mark|nav|nobr|noembed|noframes|noscript|plaintext|rb|rp|rt|rtc|ruby|s|samp|search|section|small|strike|strong|sub|summary|sup|tt|u|var|wbr)$/;
  const plain = (i, t) => { const s = N.space(i), n = new (s === 1 ? SVGS[t] || SVGElement : s === 2 ? MathMLElement : s === 3 ? Element : TAGS[t] || (KNOWN.test(t) ? HTMLElement : simple.HTMLUnknownElement))(KEY, i); if (t.includes('-')) Object.defineProperty(n, '$raw', { value: t, writable: true }); W.set(i, n); return n; };
  const wrap = (i) => {
    if (!(i >= 0) || i === null || i === undefined) return null;
    let n = W.get(i); if (n) return n;
    const k = N.kind(i);
    if (k === 9) return document;
    if (k === 12) return new ShadowRoot(KEY, i);
    if (k === 3) n = new Text(KEY, i); else if (k === 8) n = new Comment(KEY, i);
    else {
      // Özel öğe tanımlıysa kurulur; <template> içindekiler belgeye girene ya da kopyalanana kadar bekler
      const t = N.tag(i), up = custom.get(t);
      n = up && !N.inert(i) ? upgrade(up, i) : plain(i, t);
    }
    W.set(i, n); return n;
  };
  // Seçilenlerin listesi dizidir ve değişmez
  // Dizi değildir: `Array.isArray` yanlış, `map` ve `filter` yok. Bazı kitaplıklar (GLightbox) dizi sandığı listede yanılıyordu
  let sized; class NodeList { #n = 0; static { sized = (l, n) => { l.#n = n; return l; }; } get length() { return #n in this ? this.#n : 0; } item(i) { return this[i >>> 0] ?? null; } get [Symbol.toStringTag]() { return 'NodeList'; } }
  for (const [k, f] of [['forEach', 'forEach'], ['entries', 'entries'], ['keys', 'keys'], ['values', 'values'], [Symbol.iterator, 'values']]) Object.defineProperty(NodeList.prototype, k, { value: Array.prototype[f], writable: true, configurable: true, enumerable: typeof k === 'string' });
  // Dizi olmayan, yalnız okunan listeler: sınıfı ve bir diziden örneğini yapan işlev
  const listy = (name) => {
    let set; const C = { [name]: class { #n = 0; static { set = (a) => { const l = new this(); a.forEach((x, i) => (l[i] = x)); l.#n = a.length; return l; }; } get length() { return #n in this ? this.#n : 0; } item(i) { return this[i >>> 0] ?? null; } get [Symbol.toStringTag]() { return name; } } }[name];
    Object.defineProperty(C.prototype, Symbol.iterator, { value: Array.prototype.values, writable: true, configurable: true });
    return [C, set];
  };
  const [FileList, filed] = listy('FileList'), [DOMRectList, rectList] = listy('DOMRectList'), [StyleSheetList, sheetList] = listy('StyleSheetList');
  const pack = (a) => { const l = new NodeList(); let n = 0; for (const x of a) l[n++] = x; return sized(l, n); }, list = (a) => { const l = new NodeList(), n = a.length; for (let i = 0; i < n; i++) l[i] = wrap(a[i]); return sized(l, n); };
  // Ada göre arananlar ve çocuklar canlıdır: `while (l.length) l[0].remove()` gibi döngüler bununla biter
  const called = (a, k) => { const l = a.filter((e) => e.id === k || e.getAttribute('name') === k); if (l.length < 2 || !(l[0] instanceof Field)) return l[0]; const r = pack(l); def(r, 'value', () => l.find((e) => e.checked)?.value ?? '', (v) => { for (const e of l) if (e.value === String(v)) e.checked = true; }); return r; };
  class HTMLCollection { get length() { return 0; } item(i) { return this[i >>> 0] ?? null; } namedItem(n) { return called([...this], String(n)) ?? null; } get [Symbol.toStringTag]() { return 'HTMLCollection'; } }
  Object.defineProperty(HTMLCollection.prototype, Symbol.iterator, { value: Array.prototype.values, writable: true, configurable: true });
  class HTMLFormControlsCollection extends HTMLCollection { get [Symbol.toStringTag]() { return 'HTMLFormControlsCollection'; } }
  class HTMLOptionsCollection extends HTMLCollection { get selectedIndex() { return this.$_s.selectedIndex; } set selectedIndex(i) { this.$_s.selectedIndex = i; } add(o, b) { this.$_s.add(o, b); } remove(i) { this.$_s.remove(i); } get [Symbol.toStringTag]() { return 'HTMLOptionsCollection'; } }
  const digits = /^\d+$/, live = (make, C = HTMLCollection, put = null, when = null) => {
    let at = -1, l = []; const now = () => { const t = when ? when() : crowd ? N.stir(false) : tick; if (at !== t) { l = make(); at = t; } return l; };
    return new Proxy(Object.create(C.prototype), {
      get(t, k, r) { if (typeof k !== 'string') return t[k]; const a = now(); if (k === 'length') return a.length; const c = k.charCodeAt(0); return c > 47 && c < 58 ? a[k] : k in t ? Reflect.get(t, k, r) : called(a, k); },
      has: (t, k) => k in t || typeof k === 'string' && (digits.test(k) ? +k < now().length : !!called(now(), k)),
      set(t, k, v) { if (put && (k === 'length' || digits.test(String(k)))) { put(k, v); return true; } if (k === 'selectedIndex') put('=', v); else t[k] = v; return true; },
      ownKeys: (t) => [...now().map((_, i) => String(i)), ...Reflect.ownKeys(t)],
      getOwnPropertyDescriptor(t, k) { const a = now(); return typeof k === 'string' && digits.test(k) && +k < a.length ? { value: a[k], writable: false, enumerable: true, configurable: true } : Reflect.getOwnPropertyDescriptor(t, k); },
    });
  };
  const roster = live; // fire.js'de `live` başka bir şeydir
  const kin = (e) => { const l = []; for (const i of N.elems(e.$kz)) l.push(wrap(i)); return l; };
  const shadeOf = (i) => { const s = N.shade(i, false); return s >= 0 && s !== null ? s : null; };
  let idle = null;
  // childNodes hep aynı ve güncel nesnedir: `while (l.length)` döngüleri ve DOMPurify'ın kimlik denetimi buna dayanır
  const relist = (n) => { const l = n.$cn, t = N.turn(n.$kz); if (l.$turn === t) return l; l.$turn = t; const k = N.kids(n.$kz); let i = 0; if (l.length === k.length) while (i < k.length && l[i].$kz === k[i]) i++; if (i < k.length || l.length !== k.length) { const n = k.length; for (let j = l.length; j-- > n;) delete l[j]; for (let j = 0; j < n; j++) l[j] = wrap(k[j]); sized(l, n); } return l; };
  const KEY = Symbol('k'), SVGS = { __proto__: null }; let pending = -1;
  // MutationObserver: kayıt değişiklik anında, o sırada izleyenlere ve yalnız istedikleri türden yazılır
  const obs = new Set(); let owed = false, hush = false; const watched = () => obs.size > 0 || far;
  const wants = (c, r) => r.type === 'childList' ? c.childList : r.type === 'characterData' ? c.characterData : c.attributes && (!c.attributeFilter || c.attributeFilter.includes(r.attributeName));
  const note = (r) => {
    if (hush) return; const ids = (l) => (l || []).map((x) => x.$kz);
    if (far) cast('note', { type: r.type, target: r.target.$kz, attributeName: r.attributeName ?? null, oldValue: r.oldValue ?? null }, ids(r.addedNodes), ids(r.removedNodes), r.previousSibling?.$kz ?? -1, r.nextSibling?.$kz ?? -1);
    if (obs.size) noted1(r);
  };
  const noted1 = (r) => {
    let up = null;
    for (const o of obs) {
      let hit = 0;
      for (const [n, c] of o.$_t) {
        if (!wants(c, r)) continue;
        if (n !== r.target) { if (!c.subtree) continue; if (!up) { up = new Set(); for (let x = r.target; x; x = x.parentNode) up.add(x); } if (!up.has(n)) continue; }
        hit |= (r.type === 'attributes' ? c.attributeOldValue : c.characterDataOldValue) ? 3 : 1;
      }
      if (!hit) continue;
      o.$_q.push({ previousSibling: null, nextSibling: null, attributeName: null, attributeNamespace: null, ...r, addedNodes: pack(r.addedNodes || []), removedNodes: pack(r.removedNodes || []), oldValue: hit > 1 ? r.oldValue : null });
      if (!owed) { owed = true; queueMicrotask(flush); }
    }
  };
  // Değişen çocukların eski hâli; izleyen yoksa boşuna sayılmaz
  const kidsOf = (n) => (watched() ? [...n.childNodes] : []);
  const flush = () => { owed = false; for (const o of [...obs]) { const m = o.$_q; if (!m.length) continue; o.$_q = []; try { o.$_f.call(o, m, o); } catch (e) { report(e); } } };
  const toNode = (x) => (x instanceof Node ? x : document.createTextNode(str(x)));
  class Node extends EventTarget {
    // Özel öğe yerinde kurulur: sayfanın elindeki nesne aynı kalır, üstüne yazılanlar ve dinleyiciler durur
    constructor(k, i) {
      super();
      if (k !== KEY) {
        const C = new.target;
        if (pending < 0) { if (!Object.hasOwn(C, '$_n') || custom.get(C.$_n) !== C) throw new TypeError('Illegal constructor'); pending = N.make(C.$_n, 0); }
        i = pending; pending = -1; const old = W.get(i);
        if (old) { Object.setPrototypeOf(old, C.prototype); return old; }
        W.set(i, this);
      }
      Object.defineProperty(this, '$kz', { value: i });
    }
    // DOMPurify gibi kitaplıklar okuyucuları doğrudan Node.prototype'tan alıp başka düğümlere uygular
    get nodeType() { return this instanceof Element ? 1 : this.nodeType; } get nodeName() { return this.nodeName; } get ownerDocument() { if (!N.inert(this.$kz)) return document; const r = this.getRootNode(); return r instanceof SideDocument ? r : idle ||= side('', false); }
    get parentNode() { return wrap(N.up(this.$kz)); }
    get parentElement() { const p = this.parentNode; return p instanceof Element ? p : null; }
    get childNodes() { if (!this.$cn) { const l = list([]); Object.defineProperty(l, '$turn', { value: -1, writable: true }); Object.defineProperty(this, '$cn', { value: l }); } return relist(this); }
    get firstChild() { return wrap(N.end(this.$kz, 0)); } get lastChild() { return wrap(N.end(this.$kz, 1)); }
    get nextSibling() { return wrap(N.side(this.$kz, 1)); } get previousSibling() { return wrap(N.side(this.$kz, -1)); }
    get isConnected() { return N.live(this.$kz); }
    get textContent() { return N.get(this.$kz); } set textContent(v) { if (this instanceof CharacterData) { this.data = v; return; } const was = leaving(this), old = kidsOf(this); N.fill(this.$kz, v === null || v === undefined ? '' : String(v)); if (this.$cn) relist(this); was.forEach(gone); if (v && this instanceof HTMLScriptElement) born(this); if (this.$sheet) this.$sheet.$_r = null; if (roots.size) slots(this); note({ type: 'childList', target: this, addedNodes: kidsOf(this), removedNodes: old }); }
    get nodeValue() { return this instanceof CharacterData ? this.data : null; } set nodeValue(v) { if (this instanceof CharacterData) this.data = v; }
    get baseURI() { return location.href; }
    hasChildNodes() { return N.end(this.$kz, 0) >= 0; }
    contains(o) { return !!o && N.holds(this.$kz, o.$kz); }
    getRootNode(o) { const n = wrap(N.root(this.$kz)); return o && o.composed && n instanceof ShadowRoot ? n.host.getRootNode(o) : n; }
    insertBefore(n, b) {
      if (!(n instanceof Node)) throw new TypeError('Node bekleniyordu');
      if (!(n instanceof CharacterData) && N.holds(n.$kz, this.$kz)) throw new DOMException('Döngü', 'HierarchyRequestError');
      const add = n instanceof DocumentFragment ? [...n.childNodes] : [n];
      const last = !b && this.$cn && this.$cn.length;
      const from = n.parentNode, after = watched() ? b ? b.previousSibling : this.lastChild : null, near = watched() && from ? [n.previousSibling, n.nextSibling] : null;
      for (const x of add) { if (!N.put(this.$kz, x.$kz, b ? b.$kz : -1)) throw new RangeError('Belge çok büyük'); }
      if (from && from.$cn) relist(from); if (this.$cn) { if (!b && from === null && this.$cn.length === last) { let i = this.$cn.length; for (const x of add) this.$cn[i++] = x; sized(this.$cn, i); } else relist(this); }
      for (const x of add) born(x); if (this instanceof HTMLScriptElement) born(this);
      if (this.$sheet) this.$sheet.$_r = null; if (roots.size) slots(this);
      if (watched()) { if (from) note({ type: 'childList', target: from, removedNodes: [n], previousSibling: near[0], nextSibling: near[1] }); if (add.length) note({ type: 'childList', target: this, addedNodes: add, nextSibling: b || null, previousSibling: after === n ? null : after }); }
      return n;
    }
    appendChild(n) { return this.insertBefore(n, null); }
    removeChild(n) { if (!n || n.parentNode !== this) throw new DOMException('Alt öğe değil', 'NotFoundError'); const [a, b] = watched() ? [n.previousSibling, n.nextSibling] : []; N.off(n.$kz); if (this.$cn) { const l = this.$cn, e = l.length - 1; let i = Array.prototype.indexOf.call(l, n); if (i >= 0) { for (; i < e; i++) l[i] = l[i + 1]; delete l[e]; sized(l, e); } } gone(n); if (this.$sheet) this.$sheet.$_r = null; if (roots.size) slots(this); note({ type: 'childList', target: this, removedNodes: [n], previousSibling: a, nextSibling: b }); return n; }
    replaceChild(n, o) {
      if (!o || o.parentNode !== this) throw new DOMException('Alt öğe değil', 'NotFoundError'); if (n === o) return o;
      if (!watched()) { this.insertBefore(n, o); this.removeChild(o); return o; }
      const add = n instanceof DocumentFragment ? [...n.childNodes] : [n]; if (n.parentNode) n.parentNode.removeChild(n);
      hush = true; let a, b; try { this.insertBefore(n, o); a = add.length ? add[0].previousSibling : o.previousSibling; b = o.nextSibling; this.removeChild(o); } finally { hush = false; }
      note({ type: 'childList', target: this, addedNodes: add, removedNodes: [o], previousSibling: a, nextSibling: b }); return o;
    }
    cloneNode(deep) { return wrap(N.copy(this.$kz, !!deep)); }
    normalize() { let t = null; for (const c of [...this.childNodes]) { if (c.nodeType !== 3) { t = null; c.normalize(); } else if (!c.data) c.remove(); else if (t) { t.data += c.data; c.remove(); } else t = c; } } isSameNode(o) { return o === this; } isEqualNode(o) { return !!o && N.outer(this.$kz) === N.outer(o.$kz); }
    compareDocumentPosition(o) { if (o === this) return 0; if (this.contains(o)) return 20; if (o.contains(this)) return 10; return N.before(this.$kz, o.$kz) ? 4 : 2; }
    before(...a) { const p = this.parentNode; a.forEach((x) => p && p.insertBefore(toNode(x), this)); }
    after(...a) { const p = this.parentNode, n = this.nextSibling; a.forEach((x) => p && p.insertBefore(toNode(x), n)); }
    replaceWith(...a) { this.before(...a); this.remove(); }
    remove() { const p = this.parentNode; if (p) p.removeChild(this); }
  }
  Object.entries({ ELEMENT_NODE: 1, ATTRIBUTE_NODE: 2, TEXT_NODE: 3, COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_FRAGMENT_NODE: 11, DOCUMENT_POSITION_FOLLOWING: 4, DOCUMENT_POSITION_PRECEDING: 2, DOCUMENT_POSITION_CONTAINS: 8, DOCUMENT_POSITION_CONTAINED_BY: 16 }).forEach(([k, v]) => { Node[k] = Node.prototype[k] = v; });
  // Belgeye giren betikler çalıştırılır, özel öğeler uyandırılır
  // Eklentinin koyduğu betik de sayfanın dünyasında çalışır
  const born = (x) => { if (!(x instanceof Element) || !N.live(x.$kz)) return; if (PART) return void cast('born', x.$kz); N.scripts(x.$kz); wake(x); };
  const raise = (e) => { const C = e.$raw && custom.get(e.$raw); if (C) upgrade(C, e.$kz); };
  const wake = (x) => { if (custom.size || roots.size) for (const e of [x, ...list(N.all(x.$kz, '*'))]) { if (e.$raw) raise(e); if (e.connectedCallback && !e.$on) { e.$on = true; try { e.connectedCallback(); } catch (r) { report(r); } } const s = roots.size ? shadeOf(e.$kz) : null; if (s !== null) for (const c of wrap(s).children) wake(c); } };
  const leaving = (n) => (custom.size && n.children ? [...n.children] : []);
  const gone = (x) => { if (PART) { if (x instanceof Element) cast('gone', x.$kz); return; } if (custom.size && x instanceof Element) for (const e of [x, ...list(N.all(x.$kz, '*'))]) if (e.$on) { e.$on = false; try { e.disconnectedCallback && e.disconnectedCallback(); } catch (r) { report(r); } if (e.$sr) for (const c of e.$sr.children) gone(c); } };
  class CharacterData extends Node {
    get data() { return N.get(this.$kz); } set data(v) { const o = watched() ? this.data : null; N.say(this.$kz, str(v)); note({ type: 'characterData', target: this, oldValue: o }); }
    get nodeValue() { return this.data; } set nodeValue(v) { this.data = v; } get textContent() { return this.data; } set textContent(v) { this.data = v; } get length() { return this.data.length; }
    appendData(s) { this.data += s; } get wholeText() { return this.data; }
    splitText(i) { const d = this.data, t = document.createTextNode(d.slice(i)); this.data = d.slice(0, i); this.parentNode && this.parentNode.insertBefore(t, this.nextSibling); return t; }
  }
  class Text extends CharacterData { constructor(k, i) { super(KEY, k === KEY ? i : N.text(k === undefined ? '' : str(k))); if (k !== KEY) W.set(this.$kz, this); } get nodeType() { return 3; } get nodeName() { return '#text'; } }
  class Comment extends CharacterData { constructor(k, i) { super(KEY, k === KEY ? i : N.remark(k === undefined ? '' : str(k))); if (k !== KEY) W.set(this.$kz, this); } get nodeType() { return 8; } get nodeName() { return '#comment'; } }

  const sel = (n, s, f) => { const r = f(n.$kz, String(s)); if (r === null) throw new DOMException(`'${s}' geçerli bir seçici değil`, 'SyntaxError'); return r; };
  const parentMix = {
    querySelector(s) { return wrap(sel(this, s, N.find)); }, querySelectorAll(s) { return list(sel(this, s, N.all)); },
    getElementsByTagName(t) { t = t === '*' ? '*' : CSS.escape(String(t).toLowerCase()); return live(() => N.all(this.$kz, t).map(wrap)); }, getElementsByTagNameNS(_, t) { return this.getElementsByTagName(t); },
    getElementsByClassName(c) { const l = String(c).trim().split(/\s+/).filter(Boolean).map((x) => '.' + CSS.escape(x)).join(''); return live(() => (l ? N.all(this.$kz, l).map(wrap) : [])); },
    append(...a) { a.forEach((x) => this.appendChild(toNode(x))); }, prepend(...a) { const f = this.firstChild; a.forEach((x) => this.insertBefore(toNode(x), f)); }, replaceChildren(...a) { this.textContent = ''; this.append(...a); },
  };
  const parentGet = { children() { return this.$_ch ||= live(() => kin(this), HTMLCollection, null, () => N.turn(this.$kz)); }, firstElementChild() { for (const i of N.kids(this.$kz)) if (N.kind(i) === 1) return wrap(i); return null; }, lastElementChild() { const l = N.kids(this.$kz); for (let i = l.length - 1; i >= 0; i--) if (N.kind(l[i]) === 1) return wrap(l[i]); return null; }, childElementCount() { return this.children.length; } };
  const mix = (C) => { Object.assign(C.prototype, parentMix); for (const k in parentGet) def(C.prototype, k, parentGet[k]); };

  class DOMTokenList {
    constructor(e, a) { Object.defineProperty(this, 'e', { value: e }); Object.defineProperty(this, 'a', { value: a }); }
    get l() { return [...new Set((N.attr(this.e.$kz, this.a) || '').split(/\s+/).filter(Boolean))]; }
    // Değişmeyen liste yalnızca izleyen varsa yeniden yazılır (kayıt için); olmayan öznitelik boş yere açılmaz
    w(l) { const v = l.join(' '), o = N.attr(this.e.$kz, this.a); if (o === null ? v : v !== o || watched()) this.e.setAttribute(this.a, v); }
    contains(c) { const o = N.attr(this.e.$kz, this.a); return !!o && o.includes(c) && this.l.includes(String(c)); } add(...c) { this.w([...new Set([...this.l, ...c.map(String)])]); } remove(...c) { c = c.map(String); this.w(this.l.filter((x) => !c.includes(x))); }
    toggle(c, f) { const h = this.contains(c); if (h) { if (f) return true; this.remove(c); return false; } if (f === false) return false; this.add(c); return true; }
    replace(a, b) { if (!this.contains(a)) return false; this.w(this.l.map((x) => (x === a ? b : x))); return true; }
    item(i) { return this.l[i] ?? null; } get length() { return this.l.length; } get value() { return this.l.join(' '); } set value(v) { this.e.setAttribute(this.a, v); } toString() { return this.value; } supports() { return false; }
    forEach(f, t) { this.l.forEach(f, t); } [Symbol.iterator]() { return this.l[Symbol.iterator](); } entries() { return this.l.entries(); } keys() { return this.l.keys(); } values() { return this.l.values(); }
  }
  for (let i = 0; i < 64; i++) def(DOMTokenList.prototype, i, function () { return this.l[i]; });
  // Başka tarayıcıların ön ekleri burada yoktur: sayfa bizi onlardan sanmasın
  const alien = (k) => /^(?:-?moz|-?ms|-?o|-?khtml)(?:-|[A-Z])/i.test(k) && /^(?:-|Moz|ms[A-Z]|O[A-Z]|khtml|Khtml)/.test(k);
  const SAME = /^-webkit-(?=(?:transform|transition|animation|perspective|backface|box-s|border-|background-|mask|filter|clip-path|opacity|order|flex|align-|justify-|appearance|user-select|column|shape-))/;
  // Aynı birkaç ad her karede yeniden çevrilmesin
  const dashed = new Map(), dash = (k) => { let r = dashed.get(k); if (r === undefined) { r = k.startsWith('--') ? k : k === 'cssFloat' ? 'float' : k.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase()).replace(/^(webkit|moz|ms)-/, '-$1-').replace(SAME, ''); if (dashed.size < 1000) dashed.set(k, r); } return r; };
  const parseStyle = (s) => { const m = new Map(); let d = 0, q = '', cur = ''; for (const c of s + ';') { if (q) { if (c === q) q = ''; } else if (c === '"' || c === "'") q = c; else if (c === '(') d++; else if (c === ')') d--; else if (c === ';' && d <= 0) { const i = cur.indexOf(':'); if (i > 0) { const k = cur.slice(0, i).trim(); m.set(k.startsWith('--') ? k : k.toLowerCase().replace(SAME, ''), cur.slice(i + 1).trim()); } cur = ''; continue; } cur += c; } return m; };
  // `'gap' in öğe.style`: sayfalar tarayıcının neyi bildiğine böyle bakar
  const heard = new Map(), styled = (k) => { let v = heard.get(k); if (v === undefined) heard.set(k, v = k === 'cssText' || k === 'length' ? 2 : alien(k) ? 0 : N.knows(dash(k))); return v; };
  // `for (k in öğe.style)` bütün adları dolaşır
  const names = () => names.all ||= N.longs().split(' ').filter((k) => styled(k) > 1).map((k) => k.replace(/^-/, '').replace(/-([a-z])/g, (_, c) => c.toUpperCase())); names.own = { setProperty: 1, getPropertyValue: 1, removeProperty: 1, getPropertyPriority: 1, item: 1 };
  const styleOf = (e) => {
    // Yazı değişmediyse yeniden çözümlenmez: canlandırma aynı öğenin stilini her karede yazar
    let last = null, parsed = null, keep = false;
    const rd = () => { const s = N.attr(e.$kz, 'style') || ''; if (s !== last) { parsed = parseStyle(s); last = s; } return parsed; };
    const wr = (m) => { let s = ''; for (const [k, v] of m) s += (s ? '; ' : '') + k + ': ' + v; if (s) s += ';'; last = keep ? s : null; parsed = m; keep = false; if (s !== (N.attr(e.$kz, 'style') ?? '')) e.setAttribute('style', s); };
    const api = {
      setProperty(k, v, p) { const m = rd(), n = dash(k), t = v === null || v === undefined ? '' : String(v); if (t === '') m.delete(n); else m.set(n, t + (p ? ' !important' : '')); // Yeniden çözümlense aynı çıkacaksa çözümlenmiş hali saklanır
        keep = !/[;"'()]|^\s|\s$/.test(t) && (n.startsWith('--') || n === n.toLowerCase()); wr(m); }, getPropertyValue(k) { return (rd().get(dash(k)) || '').replace(/\s*!important$/, ''); }, removeProperty(k) { const o = this.getPropertyValue(k); this.setProperty(k, ''); return o; }, getPropertyPriority(k) { return /!important$/.test(rd().get(dash(k)) || '') ? 'important' : ''; }, item(i) { return [...rd().keys()][i] || ''; },
    };
    return new Proxy(api, { get: (t, k) => (typeof k !== 'string' ? k === Symbol.iterator ? () => [...rd().keys()][Symbol.iterator]() : k === Symbol.toStringTag ? 'CSSStyleDeclaration' : undefined : k in t ? t[k] : digits.test(k) ? t.item(+k) : !styled(k) ? undefined : k === 'cssText' ? N.attr(e.$kz, 'style') || '' : k === 'length' ? rd().size : t.getPropertyValue(k)), set: (t, k, v) => { if (k === 'cssText') e.setAttribute('style', v); else if (typeof k !== 'string') return true; else if (styled(k)) t.setProperty(k, v); else t[k] = v; return true; }, has: (t, k) => typeof k === 'string' && (k in t || styled(k) > 1), ownKeys: (t) => [...new Set([...rd().keys()].map((_, i) => String(i)).concat(names(), Object.keys(t).filter((k) => !Object.hasOwn(names.own, k))))], getOwnPropertyDescriptor: (t, k) => (k in t ? Object.getOwnPropertyDescriptor(t, k) : typeof k === 'string' && (digits.test(k) || styled(k)) ? { value: '', writable: true, enumerable: true, configurable: true } : undefined) });
  };
  const EVS = ('click dblclick mousedown mouseup mousemove mouseover mouseout mouseenter mouseleave keydown keyup keypress input change submit reset focus blur load error scroll resize touchstart touchend touchmove wheel contextmenu pointerdown pointerup pointermove pointerover pointerout pointerenter pointerleave pointercancel gotpointercapture lostpointercapture touchcancel toggle select animationend transitionend DOMContentLoaded hashchange popstate message beforeunload unload pageshow pagehide readystatechange play pause ended' + (FIRE ? ' abort beforeinput beforematch beforetoggle cancel canplay canplaythrough close command cuechange drag dragend dragenter dragleave dragover dragstart drop durationchange emptied formdata invalid loadeddata loadedmetadata loadstart playing progress ratechange scrollend securitypolicyviolation seeked seeking slotchange stalled suspend timeupdate volumechange waiting auxclick selectstart selectionchange animationcancel animationiteration animationstart transitionrun transitionstart transitioncancel copy cut paste offline online storage unhandledrejection rejectionhandled languagechange messageerror afterprint beforeprint' : '')).split(' ');
  const handlers = (P) => EVS.forEach((t) => { const k = Symbol(t); def(P, 'on' + t, function () { if (this[k] === undefined && this instanceof Element) { const s = N.attr(this.$kz, 'on' + t); this[k] = s ? inline(s, this) : null; } return this[k] || null; }, function (f) { this[k] = typeof f === 'function' ? f : null; if (f) { N.listen(this instanceof Node ? this.$kz : -1, t); if (t === 'wheel' && this instanceof Element) N.listen(-1, '!wheel'); } }); });
  // Satır içi olay kodu öğenin, formunun ve belgenin alanlarını adıyla görür: oninput="yaz(value)"
  const inline = (s) => { if (PART || !N.inlineOk()) return null; try { new Function('event', s); return new Function('event', `with(document)with(this&&this.form||{})with(this||{}){${s}\n}`); } catch (e) { report(e); return null; } };
  class DOMRect { constructor(x = 0, y = 0, w = 0, h = 0) { this.x = this.left = x; this.y = this.top = y; this.width = w; this.height = h; this.right = x + w; this.bottom = y + h; } toJSON() { return { ...this }; } }
  const box = (e) => (dirty.size && settle(), N.rect(e.$kz)) || [0, 0, 0, 0];
  // Öğenin kendi eni ve boyu: `transform` büyütmesi sayılmaz
  const wide = (e) => { const b = box(e); return b[4] ?? b[2]; }, tall = (e) => { const b = box(e); return b[5] ?? b[3]; };

  class Attr { constructor(e, n) { Object.defineProperties(this, { ownerElement: { value: e, configurable: true }, name: { value: n, enumerable: true }, $_v: { value: e ? N.attr(e.$kz, n) ?? '' : '', writable: true } }); } get value() { return this.ownerElement ? N.attr(this.ownerElement.$kz, this.name) ?? this.$_v : this.$_v; } set value(v) { this.$_v = String(v); if (this.ownerElement) this.ownerElement.setAttribute(this.name, v); } get localName() { return this.name.split(':').pop(); } get prefix() { const i = this.name.indexOf(':'); return i > 0 ? this.name.slice(0, i) : null; } get nodeName() { return this.name; } get nodeValue() { return this.value; } get textContent() { return this.value; } get nodeType() { return 2; } get namespaceURI() { return /^xlink:/.test(this.name) ? 'http://www.w3.org/1999/xlink' : null; } get specified() { return true; } }
  class NamedNodeMap { constructor() { Object.defineProperty(this, 'length', { value: 0, writable: true }); } item(i) { return this[i] || null; } getNamedItem(n) { for (const a of this) if (a.name === n) return a; return null; } removeNamedItem(n) { const a = this.getNamedItem(n); if (!a) throw new DOMException("Failed to execute 'removeNamedItem' on 'NamedNodeMap': No item with name '" + n + "' was found.", 'NotFoundError'); return a.ownerElement.removeAttributeNode(a); } setNamedItem(a) { this[0] && this[0].ownerElement.setAttribute(a.name, a.value); } *[Symbol.iterator]() { for (let i = 0; i < this.length; i++) yield this[i]; } }
  // `attributes` canlı listedir: elde tutulan listede de silinen kaybolur, eklenen görünür. React 19 gövdeyi `while (l.length)` ile boşaltır
  const attrs = (e) => {
    const m = e.$at, l = N.names(e.$kz);
    for (const k of Object.keys(m)) if (!l.includes(m[k].name) || /^\d+$/.test(k) && m[k].name !== l[k]) delete m[k];
    l.forEach((n, i) => { if (!(i in m)) Object.defineProperty(m, i, { value: Object.hasOwn(m, n) ? m[n] : new Attr(e, n), configurable: true, enumerable: true }); if (!(n in m)) Object.defineProperty(m, n, { value: m[i], configurable: true, enumerable: true }); });
    m.length = l.length;
  };
  const owns = (a, e, v) => { if (v !== undefined) a.$_v = v; Object.defineProperty(a, 'ownerElement', { value: e, configurable: true }); };
  class Element extends Node {
    get tagName() { const t = N.tag(this.$kz); return N.space(this.$kz) ? t : t.toUpperCase(); } get nodeName() { return this.tagName; } get localName() { const t = N.tag(this.$kz); return N.space(this.$kz) === 3 ? t.slice(t.indexOf(':') + 1) : t; } get prefix() { const t = N.tag(this.$kz), i = N.space(this.$kz) ? t.indexOf(':') : -1; return i > 0 ? t.slice(0, i) : null; }
    get namespaceURI() { const s = N.space(this.$kz); if (s < 3) return SPACES[s]; if (this.$_ns !== undefined) return this.$_ns; const p = this.prefix, k = p ? 'xmlns:' + p : 'xmlns'; for (let e = this; e instanceof Element; e = e.parentNode) if (e.hasAttribute(k)) return e.getAttribute(k) || null; return null; }
    getAttribute(k) { return N.attr(this.$kz, String(k).toLowerCase()) ?? N.attr(this.$kz, String(k)); }
    setAttribute(k, v) { k = this instanceof SVGElement ? String(k) : String(k).toLowerCase(); v = str(v); const o = N.attr(this.$kz, k); N.set(this.$kz, k, v); if (o === null && this.$at) attrs(this); if (k === 'src' || k === 'srcset') { /* Belgeye boş eklenip adresi sonradan verilen betik o anda yüklenir (iSpring sunuları) */ if (o === null && k === 'src' && this instanceof HTMLScriptElement) born(this); if (this instanceof HTMLImageElement) N.watch(this.$kz); else if (k === 'srcset' && this.localName === 'source' && this.parentNode?.localName === 'picture') for (const i of this.parentNode.children) if (i instanceof HTMLImageElement) N.watch(i.$kz); } if (k.startsWith('on') && EVS.includes(k.slice(2))) { if (PART) cast('on', this.$kz, k, v); else this[k] = inline(v); } if (this.attributeChangedCallback && this.constructor.$_o?.includes(k)) try { this.attributeChangedCallback(k, o, v, null); } catch (e) { report(e); } note({ type: 'attributes', target: this, attributeName: k, oldValue: o }); if (k === 'open' || k === 'popover') sprung(this, k, o); }
    removeAttribute(k) { k = String(k); if (!(this instanceof SVGElement)) k = k.toLowerCase(); const o = N.attr(this.$kz, k); if (o === null) return; const a = this.$at?.getNamedItem(k); if (a) owns(a, null, o); N.del(this.$kz, k); if (this.$at) attrs(this); if (this.attributeChangedCallback && this.constructor.$_o?.includes(k)) try { this.attributeChangedCallback(k, o, null, null); } catch (e) { report(e); } note({ type: 'attributes', target: this, attributeName: k, oldValue: o }); if (k === 'open' || k === 'popover') sprung(this, k, o); }
    hasAttribute(k) { return this.getAttribute(k) !== null; } hasAttributes() { return N.names(this.$kz).length > 0; } getAttributeNames() { return N.names(this.$kz); }
    toggleAttribute(k, f) { const h = this.hasAttribute(k); if (h && f) return true; if (f === undefined ? h : !f) { this.removeAttribute(k); return false; } this.setAttribute(k, ''); return true; }
    getAttributeNS(_, k) { return this.getAttribute(k); } setAttributeNS(_, k, v) { this.setAttribute(k, v); } removeAttributeNS(_, k) { this.removeAttribute(k); } hasAttributeNS(_, k) { return this.hasAttribute(k); }
    getAttributeNode(k) { return this.attributes.getNamedItem(k) || this.attributes.getNamedItem(String(k).toLowerCase()); } setAttributeNode(a) { const o = this.getAttributeNode(a.name), v = a.value; if (o === a) return a; if (o) this.removeAttributeNode(o); this.setAttribute(a.name, v); const m = this.attributes, i = Object.keys(m).find((k) => /^\d+$/.test(k) && m[k].name === a.name); owns(a, this); if (i !== undefined) for (const k of [i, a.name]) Object.defineProperty(m, k, { value: a, configurable: true, enumerable: true }); return o; } removeAttributeNode(a) { if (!a || a.ownerElement !== this) throw new DOMException("Failed to execute 'removeAttributeNode' on 'Element': The node provided is owned by another element.", 'NotFoundError'); this.removeAttribute(a.name); owns(a, null); return a; }
    get attributes() { if (!this.$at) { Object.defineProperty(this, '$at', { value: new NamedNodeMap(), writable: false }); attrs(this); } return this.$at; }
    get id() { return this.getAttribute('id') || ''; } set id(v) { this.setAttribute('id', v); }
    get className() { return this.getAttribute('class') || ''; } set className(v) { this.setAttribute('class', v); }
    get classList() { return this.$_c ||= new DOMTokenList(this, 'class'); } set classList(v) { this.className = v; }
    get innerHTML() { return N.inner(this.$kz); } set innerHTML(v) { const was = leaving(this), old = kidsOf(this); if (!N.html(this.$kz, v === null ? '' : str(v))) throw new RangeError('Belge çok büyük'); if (this.$cn) relist(this); was.forEach(gone); if (custom.size) for (const e of kin(this)) born(e); if (roots.size) slots(this); note({ type: 'childList', target: this, addedNodes: kidsOf(this), removedNodes: old }); }
    get outerHTML() { return N.outer(this.$kz); } set outerHTML(v) { this.replaceWith(...shell(this.parentNode, v)); }
    insertAdjacentHTML(p, h) { this.insertAdjacent(p, shell(/^(before|after)begin$|^beforeend$/i.test(p) && !/^beforebegin$/i.test(p) ? this : this.parentNode, h)); }
    insertAdjacentElement(p, e) { this.insertAdjacent(p, [e]); return e; } insertAdjacentText(p, s) { this.insertAdjacent(p, [document.createTextNode(s)]); }
    insertAdjacent(p, l) { p = String(p).toLowerCase(); if (p === 'beforebegin') this.before(...l); else if (p === 'afterbegin') this.prepend(...l); else if (p === 'beforeend') this.append(...l); else this.after(...l); }
    matches(s) { return sel(this, s, N.is); } webkitMatchesSelector(s) { return this.matches(s); } msMatchesSelector(s) { return this.matches(s); }
    closest(s) { for (let e = this; e instanceof Element; e = e.parentNode) if (e.matches(s)) return e; return null; }
    get nextElementSibling() { let n = this; while ((n = n.nextSibling)) if (n instanceof Element) return n; return null; } get previousElementSibling() { let n = this; while ((n = n.previousSibling)) if (n instanceof Element) return n; return null; }
    getBoundingClientRect() { const [x, y, w, h] = box(this); return new DOMRect(x - scrollX, y - scrollY, w, h); } getClientRects() { const r = this.getBoundingClientRect(), l = []; if (r.width || r.height) l.push(r); return rectList(l); }
    get clientWidth() { if (this === document.documentElement) return innerWidth; const w = wide(this); return w ? Math.round(Math.max(0, w - edge(this, 'borderLeftWidth', 'borderRightWidth'))) : 0; } get clientHeight() { if (this === document.documentElement) return innerHeight; const h = tall(this); return h ? Math.round(Math.max(0, h - edge(this, 'borderTopWidth', 'borderBottomWidth'))) : 0; } get clientTop() { return wide(this) ? Math.round(edge(this, 'borderTopWidth')) : 0; } get clientLeft() { return wide(this) ? Math.round(edge(this, 'borderLeftWidth')) : 0; }
    get scrollWidth() { const r = page1(this) ? null : N.roll(this.$kz); return r ? Math.round(r[4] + r[2]) : Math.max(this.clientWidth, spill(this, 0)); } get scrollHeight() { if (page1(this)) return Math.max(innerHeight, Math.round(N.scroll(true)[1])); const r = N.roll(this.$kz); if (r) return Math.round(r[5] + r[3]); const d = this.localName === 'textarea' ? N.depth(this.$kz) : null; return Math.max(this.clientHeight, d === null ? spill(this, 1) : Math.round(d)); }
    get scrollTop() { return inert(this) ? 0 : page2(this) ? scrollY : (N.roll(this.$kz) || [0, 0])[1]; } set scrollTop(v) { this.scrollTo(this.scrollLeft, v); } get scrollLeft() { return page1(this) ? 0 : (N.roll(this.$kz) || [0])[0]; } set scrollLeft(v) { this.scrollTo(v, this.scrollTop); }
    scrollTo(x, y) { if (typeof x === 'object' && x) { y = x.top ?? this.scrollTop; x = x.left ?? this.scrollLeft; } if (inert(this)) return; if (page2(this)) N.scrollTo(+y || 0); else N.rollTo(this.$kz, +x || 0, +y || 0); } scroll(x, y) { this.scrollTo(x, y); }
    scrollBy(x, y) { if (typeof x === 'object' && x) { y = x.top; x = x.left; } this.scrollTo(this.scrollLeft + (+x || 0), this.scrollTop + (+y || 0)); }
    scrollIntoView(o) {
      const how = o === false ? 'end' : (o && o.block) || 'start', put = (r, lo, hi) => (how === 'center' ? (r.top + r.bottom - lo - hi) / 2 : how === 'end' ? r.bottom - hi : how === 'nearest' ? (r.top < lo ? r.top - lo : r.bottom > hi ? r.bottom - hi : 0) : r.top - lo);
      for (let p = parentOf(this); p instanceof Node; p = parentOf(p)) {
        if (!(p instanceof Element) || top1(p) || !N.roll(p.$kz)) continue;
        const r = this.getBoundingClientRect(), q = p.getBoundingClientRect();
        p.scrollTo(p.scrollLeft + (r.left < q.left ? r.left - q.left : r.right > q.right ? Math.min(r.right - q.right, r.left - q.left) : 0), p.scrollTop + put(r, q.top, q.bottom));
      }
      const r = this.getBoundingClientRect(), d = put(r, 0, innerHeight);
      if (d) N.scrollTo(Math.max(0, scrollY + d));
    }
    attachShadow(o = {}) { const old = shadeOf(this.$kz); if (old !== null && this.$sr) throw new DOMException('Gölge kökü zaten var', 'NotSupportedError'); const s = wrap(N.shade(this.$kz, true)); if (!s) throw new RangeError('Belge çok büyük'); if (old !== null) s.textContent = ''; s.mode = o.mode || 'open'; s.delegatesFocus = !!o.delegatesFocus; if (crowd) cast('root', this.$kz, s.mode); return s; }
    get shadowRoot() { if (!this.$sr) { const s = shadeOf(this.$kz); if (s === null) return null; wrap(s); } return this.$sr.mode === 'closed' ? null : this.$sr; } get assignedSlot() { return wrap(N.slot(this.$kz)); } get slot() { return this.getAttribute('slot') || ''; } set slot(v) { this.setAttribute('slot', v); }
    animate(k, o) { const a = new Animation(new KeyframeEffect(this, k, o), document.timeline); a.id = o && o.id || ''; a.play(); return a; } getAnimations() { return [...moving].filter((a) => a.effect && a.effect.target === this); }
    setPointerCapture() {} releasePointerCapture() {} hasPointerCapture() { return false; } requestFullscreen() { return Promise.reject(new TypeError('Tam ekran yok')); }
  }
  mix(Element); handlers(Element.prototype);
  const refl = (C, o) => { for (const [k, a] of Object.entries(o)) { const [n, t] = Array.isArray(a) ? a : [a || k.toLowerCase(), 's']; def(C.prototype, k, t === 'b' ? function () { return this.hasAttribute(n); } : t === 'n' ? function () { return parseInt(this.getAttribute(n), 10) || 0; } : t === 'u' ? function () { const v = this.getAttribute(n); if (v === null) return ''; const u = N.parse(v, document.baseURI); return u ? u[0] : v; } : function () { return this.getAttribute(n) || ''; }, t === 'b' ? function (v) { v ? this.setAttribute(n, '') : this.removeAttribute(n); } : function (v) { this.setAttribute(n, v); }); } };
  class MathMLElement extends Element { get style() { return this.$_s ||= styleOf(this); } set style(v) { this.setAttribute('style', v); } get dataset() { return this.$_d ||= data(this); } } refl(MathMLElement, { tabIndex: ['tabindex', 'n'] });
  class SVGElement extends Element { get style() { return this.$_s ||= styleOf(this); } get dataset() { return data(this); } get className() { return { baseVal: this.getAttribute('class') || '', animVal: this.getAttribute('class') || '' }; } getBBox() { const [x, y, width, height] = box(this); return { x, y, width, height }; } createSVGRect() { return new DOMRect(0, 0, 0, 0); } createSVGPoint() { return { x: 0, y: 0, matrixTransform() { return this; } }; } focus() {} blur() {} }
  const data = (e) => new Proxy({}, { get: (_, k) => (typeof k === 'string' ? N.attr(e.$kz, 'data-' + dash(k)) ?? undefined : undefined), set: (_, k, v) => { e.setAttribute('data-' + dash(k), v); return true; }, has: (_, k) => N.attr(e.$kz, 'data-' + dash(String(k))) !== null, deleteProperty: (_, k) => { e.removeAttribute('data-' + dash(k)); return true; }, ownKeys: () => N.names(e.$kz).filter((n) => n.startsWith('data-')).map((n) => n.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())), getOwnPropertyDescriptor: (_, k) => ({ enumerable: true, configurable: true, value: N.attr(e.$kz, 'data-' + dash(String(k))) ?? undefined }) });
  class HTMLElement extends Element {
    get style() { return this.$_s ||= styleOf(this); } set style(v) { this.setAttribute('style', v); }
    get dataset() { return this.$_d ||= data(this); }
    get innerText() { return this.firstElementChild ? N.shown(this.$kz) : N.get(this.$kz); } set innerText(v) { this.textContent = v; } get outerText() { return this.innerText; }
    get offsetWidth() { return Math.round(wide(this)); } get offsetHeight() { return Math.round(tall(this)); } get offsetTop() { return Math.round(box(this)[1] - (this.offsetParent ? box(this.offsetParent)[1] : 0)); } get offsetLeft() { return Math.round(box(this)[0] - (this.offsetParent ? box(this.offsetParent)[0] : 0)); } get offsetParent() { return this === document.body || !N.rect(this.$kz) ? null : document.body; }
    click() { const e = new MouseEvent('click', { bubbles: true, cancelable: true, composed: true }); if (dispatch(this, e)) { press(this); does(this); } }
    focus() { if (document.activeElement === this) return; const o = document.activeElement; document.$_a = this; if (o && o !== document.body) dispatch(o, new FocusEvent('blur')); N.focus(this.$kz); dispatch(this, new FocusEvent('focus')); dispatch(this, new FocusEvent('focusin', { bubbles: true })); } blur() { if (document.activeElement !== this) return; document.$_a = null; N.focus(-1); dispatch(this, new FocusEvent('blur')); dispatch(this, new FocusEvent('focusout', { bubbles: true })); }
    get isContentEditable() { return false; } get contentEditable() { return 'inherit'; } get draggable() { return false; } attachInternals() { return { setFormValue() {}, setValidity() {} }; }
  }
  refl(HTMLElement, { title: '', lang: '', dir: '', hidden: ['hidden', 'b'], inert: ['inert', 'b'], tabIndex: ['tabindex', 'n'], accessKey: '', role: '' });
  const el = (name, base = HTMLElement, o) => { const C = { [name]: class extends base {} }[name]; if (o) refl(C, o); return C; };
  const HTMLAnchorElement = el('HTMLAnchorElement', HTMLElement, { href: ['href', 'u'], target: '', rel: '', download: '', type: '' });
  ['protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash', 'origin'].forEach((k) => def(HTMLAnchorElement.prototype, k, function () { try { return new URL(this.href)[k]; } catch { return ''; } }, function (v) { try { const u = new URL(this.href); u[k] = v; this.href = u.href; } catch {} })); HTMLAnchorElement.prototype.toString = function () { return this.href; };
  const valued = { value: null };
  // Alanların kuralları: `required`, `type=email`, `min` gibi olanlara motor bakar, `pattern` buradadır
  const verdict = (e) => {
    const s = N.sound(e.$kz), v = e.value, box = e.type === 'checkbox' || e.type === 'radio', miss = s === 0 && (box || !v), text = s >= 0 && !!v && !box, kind = e.type, num = kind === 'number' || kind === 'range';
    let pat = false; if (text && e.localName === 'input' && e.hasAttribute('pattern') && !num) { try { pat = !new RegExp(`^(?:${e.getAttribute('pattern')})$`, 'v').test(v); } catch {} }
    const wrong = s === 0 && !miss, shape = wrong && (kind === 'email' || kind === 'url'), lo = wrong && !shape && e.min !== '' && (num ? +v < +e.min : v < e.min), hi = wrong && !shape && e.max !== '' && (num ? +v > +e.max : v > e.max), bad = wrong && num && v.trim() !== '' && isNaN(+v);
    const r = { valueMissing: miss, typeMismatch: shape, patternMismatch: pat, tooLong: false, tooShort: false, rangeUnderflow: lo, rangeOverflow: hi, stepMismatch: wrong && !shape && !lo && !hi && !bad, badInput: bad, customError: s >= 0 && !!e.$_cv };
    return Object.setPrototypeOf({ ...r, valid: !Object.values(r).some(Boolean) }, G.ValidityState?.prototype || Object.prototype);
  };
  const flawed = (e) => e.willValidate && !verdict(e).valid;
  const blame = (e) => { const v = verdict(e); return v.valueMissing ? (e.type === 'checkbox' ? 'Devam etmek için bu kutuyu işaretleyin.' : e.type === 'radio' || e.localName === 'select' ? 'Lütfen listeden bir seçenek seçin.' : 'Lütfen bu alanı doldurun.') : v.typeMismatch && e.type === 'email' ? 'Lütfen bir e-posta adresi yazın.' : v.typeMismatch ? 'Lütfen bir adres (URL) yazın.' : v.patternMismatch ? 'Lütfen istenen biçime uyun.' + (e.title ? ' ' + e.title : '') : v.rangeUnderflow ? `Değer en az ${e.min} olmalı.` : v.rangeOverflow ? `Değer en çok ${e.max} olmalı.` : v.badInput ? 'Lütfen bir sayı yazın.' : 'Lütfen geçerli bir değer yazın.'; };
  /** Hatalı alanlara `invalid` gönderir, ilkine gidip nedenini söyler. Hepsi doğruysa true */
  const sift = (l) => { const bad = [...l].filter((e) => e instanceof Field && flawed(e)), say = bad.filter((e) => dispatch(e, new Event('invalid', { cancelable: true }))); if (say.length) { say[0].focus(); N.warn(say[0].$_cv || blame(say[0])); } return !bad.length; };
  const passes = (f, by) => f.noValidate || !!by?.hasAttribute('formnovalidate') || sift(f.elements);
  class Field extends HTMLElement {
    get value() { return N.val(this.$kz); } set value(v) { N.setval(this.$kz, v === null || v === undefined ? '' : String(v)); }
    get form() { return wrap(N.owner(this.$kz)); } get labels() { if (this.type === 'hidden') return null; const l = new Set(this.id ? document.querySelectorAll(`label[for="${CSS.escape(this.id)}"]`) : []), up = this.closest('label'); if (up && !up.hasAttribute('for')) l.add(up); return pack(l); }
    get defaultValue() { return this.getAttribute('value') || ''; } set defaultValue(v) { this.setAttribute('value', v); }
    checkValidity() { return !flawed(this) || (dispatch(this, new Event('invalid', { cancelable: true })), false); } reportValidity() { return sift([this]); } setCustomValidity(m) { this.$_cv = String(m ?? ''); }
    get validity() { return verdict(this); } get validationMessage() { return flawed(this) ? this.$_cv || blame(this) : ''; } get willValidate() { return N.sound(this.$kz) >= 0; }
    select() { N.setsel(this.$kz, 0, 1e9); } setSelectionRange(a, b) { a = a >>> 0; N.setsel(this.$kz, a, Math.max(a, b >>> 0)); } get selectionStart() { return N.sel(this.$kz)?.[0] ?? this.value.length; } set selectionStart(v) { this.setSelectionRange(v, Math.max(v, this.selectionEnd)); } get selectionEnd() { return N.sel(this.$kz)?.[1] ?? this.value.length; } set selectionEnd(v) { this.setSelectionRange(Math.min(v, this.selectionStart), v); }
  }
  refl(Field, { name: '', disabled: ['disabled', 'b'], required: ['required', 'b'], readOnly: ['readonly', 'b'], placeholder: '', autocomplete: '', autofocus: ['autofocus', 'b'], min: '', max: '', step: '', pattern: '', maxLength: ['maxlength', 'n'], multiple: ['multiple', 'b'] });
  const HTMLInputElement = el('HTMLInputElement', Field, { accept: '', src: ['src', 'u'], alt: '', size: ['size', 'n'] }); def(HTMLInputElement.prototype, 'type', function () { return (this.getAttribute('type') || 'text').toLowerCase(); }, function (v) { this.setAttribute('type', v); }); def(HTMLInputElement.prototype, 'checked', function () { return N.on(this.$kz); }, function (v) { N.seton(this.$kz, !!v); }); def(HTMLInputElement.prototype, 'defaultChecked', function () { return this.hasAttribute('checked'); }, function (v) { v ? this.setAttribute('checked', '') : this.removeAttribute('checked'); }); def(HTMLInputElement.prototype, 'files', function () { if (this.type !== 'file') return null; const k = this.$kz, a = N.files(k), n = N.filemark(k); if (this.$fs?.[0] !== n) this.$fs = [n, filed((a || []).map((x) => new File([x[3]], x[0], { type: x[1], lastModified: x[2] })))]; return this.$fs[1]; }, function (l) { if (this.type !== 'file' || !(l instanceof FileList)) return; N.setval(this.$kz, ''); for (const f of l) N.putfile(this.$kz, f.name, f.type, f.lastModified, f.$_b); this.$fs = [N.filemark(this.$kz), l]; }); def(HTMLInputElement.prototype, 'valueAsNumber', function () { return parseFloat(this.value); }, function (v) { this.value = v; });
  const HTMLTextAreaElement = el('HTMLTextAreaElement', Field, { rows: ['rows', 'n'], cols: ['cols', 'n'] }), HTMLButtonElement = el('HTMLButtonElement', Field); def(HTMLButtonElement.prototype, 'type', function () { return (this.getAttribute('type') || 'submit').toLowerCase(); }, function (v) { this.setAttribute('type', v); });
  // `secim.options[secim.length] = new Option(…)` ve `secim.length = 0` eski sayfaların seçenek ekleme ve boşaltma yoludur
  const stock = (s) => (k, v) => { const l = [...s.querySelectorAll('option')]; if (k === '=') s.selectedIndex = v; else if (k === 'length') { for (const o of l.slice(+v || 0)) o.remove(); for (let i = l.length; i < Math.min(+v || 0, 10000); i++) s.append(new Option()); } else if (!v) l[k]?.remove(); else if (l[k]) l[k].replaceWith(v); else s.append(v); };
  class HTMLSelectElement extends Field {
    constructor(k, i) { super(k, i); return new Proxy(this, { get: (t, k, r) => (typeof k === 'string' && digits.test(k) ? r.options[k] : Reflect.get(t, k, r)), set: (t, k, v, r) => { if (typeof k === 'string' && digits.test(k)) { stock(r)(k, v); return true; } return Reflect.set(t, k, v, r); } }); }
    get options() { if (!this.$_op) { const put = stock(this); this.$_op = live(() => [...this.querySelectorAll('option')], HTMLOptionsCollection, put); Object.defineProperty(this.$_op, '$_s', { value: this, configurable: true }); } return this.$_op; } set length(n) { stock(this)('length', n); } [Symbol.iterator]() { return this.options[Symbol.iterator](); }
    remove(i) { if (i === undefined) super.remove(); else this.options[i]?.remove(); } namedItem(n) { return this.options.namedItem(n); }
    get selectedIndex() { const o = N.picked(this.$kz)[0]; return o === undefined ? -1 : [...this.options].findIndex((e) => e.$kz === o); } set selectedIndex(i) { const o = this.options[i]; o ? N.pick(this.$kz, o.$kz, 0) : N.pick(this.$kz, -1, 0); } get selectedOptions() { return roster(() => N.picked(this.$kz).map(wrap)); } get length() { return this.options.length; } get type() { return this.multiple ? 'select-multiple' : 'select-one'; } add(o, b) { const x = b instanceof Node ? b : typeof b === 'number' ? this.options[b] : null; if (x) x.parentNode.insertBefore(o, x); else this.appendChild(o); } item(i) { return this.options[i] || null; } }
  class HTMLOptionElement extends HTMLElement { get value() { return this.getAttribute('value') ?? this.textContent.trim(); } set value(v) { this.setAttribute('value', v); } get text() { return this.textContent.trim(); } set text(v) { this.textContent = v; } get selected() { return N.picked((this.closest('select') || this).$kz).includes(this.$kz); } set selected(v) { N.pick((this.closest('select') || this).$kz, this.$kz, v ? 1 : 2); } get index() { const s = this.closest('select'); return s ? [...s.options].indexOf(this) : 0; } get label() { return this.getAttribute('label') || this.text; } } refl(HTMLOptionElement, { disabled: ['disabled', 'b'], defaultSelected: ['selected', 'b'] });
  // `form.kullanici.value`: alanlar formun üstünde kendi adlarıyla da durur
  class HTMLFormElement extends HTMLElement {
    constructor(k, i) { super(k, i); return new Proxy(this, { get: (t, k, r) => (k in t || typeof k !== 'string' || k[0] === '$' ? Reflect.get(t, k, r) : r.elements[k]) }); }
    get elements() { return this.$_el ||= live(() => N.members(this.$kz).map(wrap), HTMLFormControlsCollection); } [Symbol.iterator]() { return this.elements[Symbol.iterator](); }
    get length() { return this.elements.length; } submit() { N.submit(this.$kz, -1); } requestSubmit(b) { if (passes(this, b) && dispatch(this, new SubmitEvent('submit', { bubbles: true, cancelable: true, submitter: b || null })) && !shuts(this, b)) N.submit(this.$kz, b ? b.$kz : -1); } reset() { for (const e of this.elements) { if (!(e instanceof Field)) continue; if (e.type === 'checkbox' || e.type === 'radio') e.checked = e.defaultChecked; else if (e instanceof HTMLSelectElement) N.pick(e.$kz, -1, 3); else if (e.type !== 'submit') e.value = e.defaultValue || ''; } dispatch(this, new Event('reset', { bubbles: true })); } checkValidity() { return [...this.elements].map((e) => !(e instanceof Field) || e.checkValidity()).every(Boolean); } reportValidity() { return sift(this.elements); } } refl(HTMLFormElement, { action: ['action', 'u'], method: '', name: '', target: '', enctype: '', noValidate: ['novalidate', 'b'] });
  const HTMLImageElement = el('HTMLImageElement', HTMLElement, { src: ['src', 'u'], srcset: '', sizes: '', alt: '', loading: '', decoding: '', crossOrigin: '', useMap: '', referrerPolicy: '' }); def(HTMLImageElement.prototype, 'currentSrc', function () { return N.current(this.$kz); });
  { const d = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src'); def(HTMLImageElement.prototype, 'src', d.get, function (v) { d.set.call(this, v); }); const nat = (i) => (e) => { const v = N.natural(e.$kz); return v ? Math.round(v[i]) : 0; }, nw = nat(0), nh = nat(1); def(HTMLImageElement.prototype, 'naturalWidth', function () { return nw(this); }); def(HTMLImageElement.prototype, 'naturalHeight', function () { return nh(this); }); def(HTMLImageElement.prototype, 'complete', function () { const v = N.natural(this.$kz); return !v || !!v[2]; }); def(HTMLImageElement.prototype, 'width', function () { return Math.round(box(this)[2]) || parseInt(this.getAttribute('width'), 10) || nw(this); }, function (v) { this.setAttribute('width', v); }); def(HTMLImageElement.prototype, 'height', function () { return Math.round(box(this)[3]) || parseInt(this.getAttribute('height'), 10) || nh(this); }, function (v) { this.setAttribute('height', v); }); HTMLImageElement.prototype.decode = function () { return new Promise((ok, no) => { if (this.complete) return this.naturalWidth || !this.src ? ok() : no(new DOMException('Resim açılamadı', 'EncodingError')); this.addEventListener('load', () => ok(), { once: true }); this.addEventListener('error', () => no(new DOMException('Resim açılamadı', 'EncodingError')), { once: true }); }); }; }
  const HTMLScriptElement = el('HTMLScriptElement', HTMLElement, { src: ['src', 'u'], type: '', defer: ['defer', 'b'], noModule: ['nomodule', 'b'], charset: '', crossOrigin: '', integrity: '' }); def(HTMLScriptElement.prototype, 'text', function () { return this.textContent; }, function (v) { this.textContent = v; }); HTMLScriptElement.supports = (t) => ['classic', 'module', 'importmap'].includes(t);
  // Betiğin eklediği betik geldiği anda çalışır; `async = false` ise eklenme sırasını bekler
  def(HTMLScriptElement.prototype, 'async', function () { return this.hasAttribute('async') || !!this.$_as; }, function (v) { this.$_as = false; v ? this.setAttribute('async', '') : this.removeAttribute('async'); if (!v) N.rank(this.$kz); });
  const HTMLLinkElement = el('HTMLLinkElement', HTMLElement, { href: ['href', 'u'], rel: '', type: '', media: '', as: '', crossOrigin: '' }), HTMLStyleElement = el('HTMLStyleElement', HTMLElement, { media: '', type: '' }); const sheetOf = function () { return this.isConnected || this instanceof HTMLStyleElement && this.getRootNode() instanceof SideDocument ? this.$sheet ||= new CSSStyleSheet({}, this) : null; }; def(HTMLStyleElement.prototype, 'sheet', sheetOf); def(HTMLLinkElement.prototype, 'sheet', sheetOf); def(HTMLStyleElement.prototype, 'styleSheet', () => undefined);
  const HTMLIFrameElement = el('HTMLIFrameElement', HTMLElement, { src: ['src', 'u'], name: '', width: '', height: '', allow: '' }); def(HTMLIFrameElement.prototype, 'contentWindow', () => null); def(HTMLIFrameElement.prototype, 'contentDocument', () => null);
  class HTMLMediaElement extends HTMLElement { play() { if (!this.muted && !this.autoplay && !this.hasAttribute('muted')) N.need('Video ve ses'); return Promise.reject(new DOMException('Video desteklenmiyor', 'NotSupportedError')); } pause() {} load() {} canPlayType() { return ''; } get paused() { return true; } get duration() { return NaN; } get readyState() { return 0; } addTextTrack() { return {}; } } HTMLMediaElement.prototype.currentTime = 0; HTMLMediaElement.prototype.volume = 1; HTMLMediaElement.prototype.muted = false; refl(HTMLMediaElement, { src: ['src', 'u'], autoplay: ['autoplay', 'b'], loop: ['loop', 'b'], controls: ['controls', 'b'], preload: '' });
  // ---- canvas (2B): komutlar birikir, iş bitince toplu olarak çizilir ----
  const inv = ([a, b, c, d, e, f]) => { const k = a * d - b * c; return k ? [d / k, -b / k, -c / k, a / k, (c * f - d * e) / k, (b * e - a * f) / k] : [0, 0, 0, 0, 0, 0]; };
  const mul = (p, q) => [p[0] * q[0] + p[2] * q[1], p[1] * q[0] + p[3] * q[1], p[0] * q[2] + p[2] * q[3], p[1] * q[2] + p[3] * q[3], p[0] * q[4] + p[2] * q[5] + p[4], p[1] * q[4] + p[3] * q[5] + p[5]];
  // Dönüşüm dizeyi: 16 sayı, sütun sütun (m11, m12 … m44)
  const M4 = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1], mul4 = (p, q) => { const r = new Array(16); for (let c = 0; c < 16; c += 4) for (let i = 0; i < 4; i++) r[c + i] = p[i] * q[c] + p[4 + i] * q[c + 1] + p[8 + i] * q[c + 2] + p[12 + i] * q[c + 3]; return r; };
  const inv4 = (m) => {
    const a = [], r = new Array(16); for (let i = 0; i < 4; i++) a.push([m[i], m[4 + i], m[8 + i], m[12 + i], +(i === 0), +(i === 1), +(i === 2), +(i === 3)]);
    for (let i = 0; i < 4; i++) { let p = i; for (let j = i + 1; j < 4; j++) if (Math.abs(a[j][i]) > Math.abs(a[p][i])) p = j; if (!a[p][i]) return new Array(16).fill(NaN); [a[i], a[p]] = [a[p], a[i]]; const d = a[i][i]; for (let k = 0; k < 8; k++) a[i][k] /= d; for (let j = 0; j < 4; j++) if (j !== i) { const f = a[j][i]; if (f) for (let k = 0; k < 8; k++) a[j][k] -= f * a[i][k]; } }
    for (let i = 0; i < 4; i++) for (let k = 0; k < 4; k++) r[k * 4 + i] = a[i][4 + k]; return r;
  };
  const turn4 = (x, y, z, deg) => { const l = Math.hypot(x, y, z), r = M4(); if (!l) return r; x /= l; y /= l; z /= l; const t = deg * Math.PI / 180, c = Math.cos(t), s = Math.sin(t), k = 1 - c; r[0] = x * x * k + c; r[1] = x * y * k + z * s; r[2] = x * z * k - y * s; r[4] = x * y * k - z * s; r[5] = y * y * k + c; r[6] = y * z * k + x * s; r[8] = x * z * k + y * s; r[9] = y * z * k - x * s; r[10] = z * z * k + c; return r; };
  const flat4 = (m) => !m[2] && !m[3] && !m[6] && !m[7] && !m[8] && !m[9] && m[10] === 1 && m[11] === 0 && !m[14] && m[15] === 1;
  class DOMMatrixReadOnly {
    constructor(m) {
      let v = M4(), flat = true; const bad = () => { throw new DOMException('Dönüşüm çözülemedi', 'SyntaxError'); };
      const from = (l) => { if (l.length === 6) return [l[0], l[1], 0, 0, l[2], l[3], 0, 0, 0, 0, 1, 0, l[4], l[5], 0, 1]; if (l.length === 16) { flat = false; return l; } throw new TypeError('6 ya da 16 sayı gerekir'); };
      if (m instanceof DOMMatrixReadOnly) { v = m.$_4.slice(); flat = m.is2D; }
      else if (typeof m === 'string') { let s = m.trim(); if (s && s !== 'none') { const ang = (x) => { const n = parseFloat(x); return /rad$/.test(x) && !/grad$/.test(x) ? n * 180 / Math.PI : /turn$/.test(x) ? n * 360 : /grad$/.test(x) ? n * 0.9 : n; };
        while (s) { const f = /^([a-zA-Z0-9]+)\(([^()]*)\)\s*,?\s*/.exec(s); if (!f) bad(); s = s.slice(f[0].length); const a = f[2].split(/[\s,]+/).filter(Boolean), n = a.map(parseFloat); if (n.some(isNaN)) bad(); let t = new DOMMatrix(); const k = f[1].toLowerCase();
          switch (k) { case 'matrix': case 'matrix3d': t = new DOMMatrix(n); if (k === 'matrix3d') flat = false; break; case 'translate': t.translateSelf(n[0], n[1] || 0); break; case 'translatex': t.translateSelf(n[0]); break; case 'translatey': t.translateSelf(0, n[0]); break; case 'translatez': t.translateSelf(0, 0, n[0]); flat = false; break; case 'translate3d': t.translateSelf(n[0], n[1], n[2]); flat = false; break; case 'scale': t.scaleSelf(n[0], n[1] ?? n[0]); break; case 'scalex': t.scaleSelf(n[0], 1); break; case 'scaley': t.scaleSelf(1, n[0]); break; case 'scalez': t.scaleSelf(1, 1, n[0]); flat = false; break; case 'scale3d': t.scaleSelf(n[0], n[1], n[2]); flat = false; break; case 'rotate': case 'rotatez': t.rotateSelf(ang(a[0])); if (k !== 'rotate') flat = false; break; case 'rotatex': t.rotateAxisAngleSelf(1, 0, 0, ang(a[0])); flat = false; break; case 'rotatey': t.rotateAxisAngleSelf(0, 1, 0, ang(a[0])); flat = false; break; case 'rotate3d': t.rotateAxisAngleSelf(n[0], n[1], n[2], ang(a[3])); flat = false; break; case 'skewx': t.skewXSelf(ang(a[0])); break; case 'skewy': t.skewYSelf(ang(a[0])); break; case 'skew': t = new DOMMatrix([1, Math.tan(ang(a[1] || '0') * Math.PI / 180), Math.tan(ang(a[0]) * Math.PI / 180), 1, 0, 0]); break; case 'perspective': if (n[0]) t.$_4[11] = -1 / n[0]; flat = false; break; default: bad(); }
          v = mul4(v, t.$_4); } } }
      else if (m !== undefined && m !== null && typeof m[Symbol.iterator] === 'function') v = from([...m].map(Number));
      Object.defineProperty(this, '$_4', { value: v, writable: true }); Object.defineProperty(this, '$_f', { value: flat, writable: true });
    }
    get $_m() { const m = this.$_4; return [m[0], m[1], m[4], m[5], m[12], m[13]]; }
    get is2D() { return this.$_f; } get isIdentity() { const i = M4(); return this.$_4.every((v, k) => v === i[k]); }
    $_c() { const r = new DOMMatrix(); r.$_4 = this.$_4.slice(); r.$_f = this.$_f; return r; }
    multiply(o) { return this.$_c().multiplySelf(o); } translate(x, y, z) { return this.$_c().translateSelf(x, y, z); } scale(...a) { return this.$_c().scaleSelf(...a); } scale3d(...a) { return this.$_c().scale3dSelf(...a); } scaleNonUniform(x, y) { return this.$_c().scaleSelf(x ?? 1, y ?? 1); } rotate(x, y, z) { return this.$_c().rotateSelf(x, y, z); } rotateAxisAngle(...a) { return this.$_c().rotateAxisAngleSelf(...a); } rotateFromVector(x, y) { return this.$_c().rotateFromVectorSelf(x, y); } skewX(a) { return this.$_c().skewXSelf(a); } skewY(a) { return this.$_c().skewYSelf(a); } inverse() { return this.$_c().invertSelf(); } flipX() { return this.multiply(new DOMMatrix([-1, 0, 0, 1, 0, 0])); } flipY() { return this.multiply(new DOMMatrix([1, 0, 0, -1, 0, 0])); }
    transformPoint(p = {}) { const x = +(p.x ?? 0), y = +(p.y ?? 0), z = +(p.z ?? 0), w = +(p.w ?? 1), m = this.$_4, f = (i) => m[i] * x + m[4 + i] * y + m[8 + i] * z + m[12 + i] * w; return typeof G.DOMPoint === 'function' ? new G.DOMPoint(f(0), f(1), f(2), f(3)) : { x: f(0), y: f(1), z: f(2), w: f(3) }; }
    toFloat32Array() { return new Float32Array(this.$_4); } toFloat64Array() { return new Float64Array(this.$_4); }
    toString() { return this.$_f ? `matrix(${this.$_m.join(', ')})` : `matrix3d(${this.$_4.join(', ')})`; }
    toJSON() { const o = {}; for (const k of M6) o[k] = this[k]; for (const k of M16) o[k] = this[k]; o.is2D = this.is2D; o.isIdentity = this.isIdentity; return o; }
    static fromMatrix(o = {}) { const r = new this(); if (o instanceof DOMMatrixReadOnly) { r.$_4 = o.$_4.slice(); r.$_f = o.is2D; return r; } const m = r.$_4; for (let i = 0; i < 16; i++) if (o[M16[i]] !== undefined) m[i] = +o[M16[i]]; M6.forEach((k, i) => { if (o[k] !== undefined) m[AT6[i]] = +o[k]; }); r.$_f = o.is2D ?? flat4(m); return r; }
    static fromFloat32Array(a) { return new this([...a]); } static fromFloat64Array(a) { return new this([...a]); }
  }
  const M6 = ['a', 'b', 'c', 'd', 'e', 'f'], AT6 = [0, 1, 4, 5, 12, 13], M16 = [1, 2, 3, 4].flatMap((c) => [1, 2, 3, 4].map((r) => `m${c}${r}`));
  class DOMMatrix extends DOMMatrixReadOnly {
    $_x(m, flat = true) { this.$_4 = mul4(this.$_4, m); if (!flat) this.$_f = false; return this; }
    multiplySelf(o) { const m = o instanceof DOMMatrixReadOnly ? o : DOMMatrix.fromMatrix(o); return this.$_x(m.$_4, m.is2D); } preMultiplySelf(o) { const m = o instanceof DOMMatrixReadOnly ? o : DOMMatrix.fromMatrix(o); this.$_4 = mul4(m.$_4, this.$_4); if (!m.is2D) this.$_f = false; return this; }
    translateSelf(x = 0, y = 0, z = 0) { const m = M4(); m[12] = +x; m[13] = +y; m[14] = +z; return this.$_x(m, !z); }
    scaleSelf(x = 1, y = x, z = 1, ox = 0, oy = 0, oz = 0) { const m = M4(); m[0] = +x; m[5] = +y; m[10] = +z; const o = ox || oy || oz; if (o) this.translateSelf(ox, oy, oz); this.$_x(m, +z === 1); return o ? this.translateSelf(-ox, -oy, -oz) : this; } scale3dSelf(s = 1, x, y, z) { return this.scaleSelf(s, s, s, x, y, z); }
    rotateSelf(x = 0, y, z) { if (y === undefined && z === undefined) { z = x; x = y = 0; } y ??= 0; z ??= 0; if (z) this.$_x(turn4(0, 0, 1, z)); if (y) this.$_x(turn4(0, 1, 0, y), false); if (x) this.$_x(turn4(1, 0, 0, x), false); return this; }
    rotateAxisAngleSelf(x = 0, y = 0, z = 0, a = 0) { return this.$_x(turn4(x, y, z, a), !x && !y); } rotateFromVectorSelf(x = 0, y = 0) { return this.rotateSelf(x || y ? Math.atan2(y, x) * 180 / Math.PI : 0); }
    skewXSelf(a = 0) { const m = M4(); m[4] = Math.tan(a * Math.PI / 180); return this.$_x(m); } skewYSelf(a = 0) { const m = M4(); m[1] = Math.tan(a * Math.PI / 180); return this.$_x(m); }
    invertSelf() { if (this.$_f) { const m = inv(this.$_m), ok = m[0] || m[1] || m[2] || m[3]; this.$_4 = ok ? [m[0], m[1], 0, 0, m[2], m[3], 0, 0, 0, 0, 1, 0, m[4], m[5], 0, 1] : new Array(16).fill(NaN); if (!ok) this.$_f = false; } else { this.$_4 = inv4(this.$_4); } return this; }
    setMatrixValue(s) { const m = new DOMMatrix(String(s)); this.$_4 = m.$_4; this.$_f = m.is2D; return this; }
  }
  for (const [k, i] of [...M6.map((k, n) => [k, AT6[n]]), ...M16.map((k, n) => [k, n])]) { const get = function () { return this.$_4[i]; }; Object.defineProperty(DOMMatrixReadOnly.prototype, k, { get, configurable: true, enumerable: true }); Object.defineProperty(DOMMatrix.prototype, k, { get, set(v) { this.$_4[i] = +v; if (i % 4 > 1 || i > 7 && i < 12 || i > 13) { if (this.$_4[i] !== M4()[i]) this.$_f = false; } }, configurable: true, enumerable: true }); }
  // Yol: noktalar eklendikleri andaki dönüşümle saklanır
  class Path2D {
    constructor(p) { this.$_p = p instanceof Path2D ? [...p.$_p] : []; this.$_m = [1, 0, 0, 1, 0, 0]; if (typeof p === 'string') svgPath(this, p); }
    $_a(op, ...c) { const m = this.$_m, p = this.$_p; for (const v of c) if (!isFinite(v)) return; p.push(op); for (let i = 0; i < c.length; i += 2) p.push(m[0] * c[i] + m[2] * c[i + 1] + m[4], m[1] * c[i] + m[3] * c[i + 1] + m[5]); if (c.length) { this.$_x = c[c.length - 2]; this.$_y = c[c.length - 1]; } }
    $_s(x, y) { if (!this.$_p.length) this.$_a(0, x, y); }
    moveTo(x, y) { this.$_a(0, +x, +y); } lineTo(x, y) { this.$_p.length ? this.$_a(1, +x, +y) : this.$_a(0, +x, +y); } quadraticCurveTo(a, b, x, y) { this.$_s(a, b); this.$_a(2, +a, +b, +x, +y); } bezierCurveTo(a, b, c, d, x, y) { this.$_s(a, b); this.$_a(3, +a, +b, +c, +d, +x, +y); } closePath() { if (this.$_p.length) this.$_p.push(4); }
    rect(x, y, w, h) { x = +x; y = +y; w = +w; h = +h; this.$_a(0, x, y); this.$_a(1, x + w, y); this.$_a(1, x + w, y + h); this.$_a(1, x, y + h); this.$_p.push(4); this.$_a(0, x, y); }
    roundRect(x, y, w, h, r = 0) { r = (Array.isArray(r) ? r : [r]).map((v) => (typeof v === 'object' ? v.x : +v) || 0); let [a, b = a, c = a, d = b] = r; const k = Math.min(1, Math.abs(w) / Math.max(a + b, c + d, 1e-9), Math.abs(h) / Math.max(a + d, b + c, 1e-9)); a *= k; b *= k; c *= k; d *= k; this.$_a(0, x + a, y); this.$_a(1, x + w - b, y); this.$_a(2, x + w, y, x + w, y + b); this.$_a(1, x + w, y + h - c); this.$_a(2, x + w, y + h, x + w - c, y + h); this.$_a(1, x + d, y + h); this.$_a(2, x, y + h, x, y + h - d); this.$_a(1, x, y + a); this.$_a(2, x, y, x + a, y); this.$_p.push(4); this.$_a(0, x, y); }
    arc(x, y, r, s, e, ccw) { this.ellipse(x, y, r, r, 0, s, e, ccw); }
    ellipse(x, y, rx, ry, rot, s, e, ccw) {
      if (rx < 0 || ry < 0) throw new DOMException('Yarıçap eksi olamaz', 'IndexSizeError'); const T = Math.PI * 2; let d = e - s; if (ccw ? d <= -T : d >= T) d = ccw ? -T : T; else { d %= T; if (ccw ? d > 0 : d < 0) d += ccw ? -T : T; }
      const c = Math.cos(rot), q = Math.sin(rot), at = (u, v) => [x + rx * u * c - ry * v * q, y + rx * u * q + ry * v * c], n = Math.max(1, Math.ceil(Math.abs(d) / (Math.PI / 2) - 1e-9)), st = d / n, k = 4 / 3 * Math.tan(st / 4); this.lineTo(...at(Math.cos(s), Math.sin(s)));
      for (let i = 0, a = s; i < n; i++, a += st) { const b = a + st, C = Math.cos(a), S = Math.sin(a), D = Math.cos(b), E = Math.sin(b); this.$_a(3, ...at(C - k * S, S + k * C), ...at(D + k * E, E - k * D), ...at(D, E)); }
    }
    arcTo(a, b, c, d, r) { const x = this.$_x ?? a, y = this.$_y ?? b; this.$_s(a, b); let ux = x - a, uy = y - b, vx = c - a, vy = d - b; const ul = Math.hypot(ux, uy), vl = Math.hypot(vx, vy), k = ux * vy - uy * vx; if (!ul || !vl || !r || Math.abs(k) < 1e-9) return this.lineTo(a, b); ux /= ul; uy /= ul; vx /= vl; vy /= vl; const h = Math.acos(Math.max(-1, Math.min(1, ux * vx + uy * vy))) / 2, t = r / Math.tan(h), g = r / Math.sin(h), bl = Math.hypot(ux + vx, uy + vy), cx = a + (ux + vx) / bl * g, cy = b + (uy + vy) / bl * g; this.arc(cx, cy, r, Math.atan2(b + uy * t - cy, a + ux * t - cx), Math.atan2(b + vy * t - cy, a + vx * t - cx), k > 0); }
    addPath(p, m) { if (!m) this.$_p.push(...p.$_p); else { const q = p.$_p, M = [m.a ?? 1, m.b ?? 0, m.c ?? 0, m.d ?? 1, m.e ?? 0, m.f ?? 0]; for (let i = 0; i < q.length;) { const o = q[i++]; this.$_p.push(o); for (let n = [1, 1, 2, 3, 0][o]; n--; i += 2) this.$_p.push(M[0] * q[i] + M[2] * q[i + 1] + M[4], M[1] * q[i] + M[3] * q[i + 1] + M[5]); } } }
  }
  const svgPath = (P, s) => {
    const t = s.match(/[a-zA-Z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gi) || []; let i = 0, c = '', x = 0, y = 0, sx = 0, sy = 0, px = 0, py = 0, pc = ''; const num = () => +t[i++];
    const arc = (rx, ry, rot, big, sw, X, Y) => { rx = Math.abs(rx); ry = Math.abs(ry); if (!rx || !ry || x === X && y === Y) return P.lineTo(X, Y); const f = rot * Math.PI / 180, C = Math.cos(f), S = Math.sin(f), dx = (x - X) / 2, dy = (y - Y) / 2, a = C * dx + S * dy, b = C * dy - S * dx, l = a * a / (rx * rx) + b * b / (ry * ry); if (l > 1) { rx *= Math.sqrt(l); ry *= Math.sqrt(l); } let q = Math.sqrt(Math.max(0, (rx * rx * ry * ry - rx * rx * b * b - ry * ry * a * a) / (rx * rx * b * b + ry * ry * a * a))); if (!!big === !!sw) q = -q; const u = q * rx * b / ry, v = -q * ry * a / rx; P.ellipse(C * u - S * v + (x + X) / 2, S * u + C * v + (y + Y) / 2, rx, ry, f, Math.atan2((b - v) / ry, (a - u) / rx), Math.atan2((-b - v) / ry, (-a - u) / rx), !sw); };
    while (i < t.length) {
      if (/[a-z]/i.test(t[i])) c = t[i++]; const r = c === c.toLowerCase(), o = c.toUpperCase(), X = () => num() + (r ? x : 0), Y = () => num() + (r ? y : 0);
      if (o === 'M') { x = X(); y = Y(); P.moveTo(x, y); sx = x; sy = y; c = r ? 'l' : 'L'; } else if (o === 'L') { x = X(); y = Y(); P.lineTo(x, y); } else if (o === 'H') { x = X(); P.lineTo(x, y); } else if (o === 'V') { y = Y(); P.lineTo(x, y); } else if (o === 'Z') { P.closePath(); x = sx; y = sy; }
      else if (o === 'C' || o === 'S') { let a, b; if (o === 'C') { a = X(); b = Y(); } else { a = /[CS]/.test(pc) ? 2 * x - px : x; b = /[CS]/.test(pc) ? 2 * y - py : y; } px = X(); py = Y(); const e = X(), f = Y(); P.bezierCurveTo(a, b, px, py, e, f); x = e; y = f; }
      else if (o === 'Q' || o === 'T') { if (o === 'Q') { px = X(); py = Y(); } else { px = /[QT]/.test(pc) ? 2 * x - px : x; py = /[QT]/.test(pc) ? 2 * y - py : y; } const e = X(), f = Y(); P.quadraticCurveTo(px, py, e, f); x = e; y = f; }
      else if (o === 'A') { const a = num(), b = num(), k = num(); let g = t[i++], h; if (g.length > 1) { h = g[1]; const z = g.slice(2); g = g[0]; if (z) t[--i] = z; } else { h = t[i++]; if (h.length > 1) { t[--i] = h.slice(1); h = h[0]; } } const e = X(), f = Y(); arc(a, b, k, +g, +h, e, f); x = e; y = f; } else break; pc = o;
    }
  };
  class CanvasGradient { constructor(k, v) { this.k = k; this.v = v; this.s = []; } addColorStop(o, c) { if (!(o >= 0 && o <= 1)) throw new DOMException('Durak 0 ile 1 arasında olmalı', 'IndexSizeError'); this.s.push([+o, String(c)]); } }
  class CanvasPattern { constructor(i, r) { this.i = i; this.r = r; this.m = [1, 0, 0, 1, 0, 0]; } setTransform(m) { this.m = [m.a, m.b, m.c, m.d, m.e, m.f]; } }
  class ImageData { constructor(a, b, c) { if (typeof a === 'number') { this.width = a; this.height = b; this.data = new Uint8ClampedArray(a * b * 4); } else { this.data = a; this.width = b; this.height = c ?? a.length / 4 / b; } this.colorSpace = 'srgb'; } }
  const BASE = { fillStyle: '#000000', strokeStyle: '#000000', globalAlpha: 1, globalCompositeOperation: 'source-over', lineWidth: 1, lineCap: 'butt', lineJoin: 'miter', miterLimit: 10, lineDashOffset: 0, font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic', direction: 'inherit', imageSmoothingEnabled: true, imageSmoothingQuality: 'low', shadowBlur: 0, shadowColor: 'rgba(0, 0, 0, 0)', shadowOffsetX: 0, shadowOffsetY: 0, filter: 'none', letterSpacing: '0px', fontKerning: 'auto' };
  const boards = new Set(); let due = false;
  const paintAll = () => { due = false; for (const c of boards) c.$_f(); boards.clear(); };
  class CanvasRenderingContext2D extends Path2D {
    constructor(c) { super(); this.canvas = c; this.$_q = []; this.$_r(); }
    $_r() { Object.assign(this, BASE); this.$_d = []; this.$st = []; this.$_k = []; this.$_m = [1, 0, 0, 1, 0, 0]; this.$_p = []; this.$_q.length = 0; }
    $_o(...c) { this.$_q.push(c); if (this.$_q.length > 4000) this.$_f(); else { boards.add(this); if (!due) { due = true; queueMicrotask(paintAll); } } }
    $_f() { if (this.$_q.length) { const q = JSON.stringify(this.$_q); this.$_q = []; N.draw(this.canvas.$kz, q); } }
    $_c(s) { return s instanceof CanvasGradient ? [s.k, s.v, this.$_m, s.s] : s instanceof CanvasPattern ? ['p', s.i.$kz, s.r, mul(this.$_m, s.m)] : String(s); }
    $_w() { const m = this.$_m, k = Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2])) || 1; return [this.lineWidth * k, this.lineCap, this.lineJoin, this.miterLimit, this.$_d.map((v) => v * k), this.lineDashOffset * k]; }
    // Gölge: bulanıklık yerine kaydırılmış, yarı saydam bir kopya
    $sh(f) { const c = this.shadowColor; if (!this.shadowOffsetX && !this.shadowOffsetY || /rgba\(0, 0, 0, 0\)|transparent/.test(c)) return; const m = this.$_m; this.$_m = mul([1, 0, 0, 1, this.shadowOffsetX, this.shadowOffsetY], m); f(String(c), this.globalAlpha * (this.shadowBlur ? 0.5 : 1)); this.$_m = m; }
    getContextAttributes() { return { alpha: true, desynchronized: false }; } isContextLost() { return false; } reset() { this.$_r(); N.resize(this.canvas.$kz); }
    save() { const s = {}; for (const k in BASE) s[k] = this[k]; this.$st.push([s, this.$_m, this.$_d, this.$_k]); } restore() { const s = this.$st.pop(); if (!s) return; Object.assign(this, s[0]); this.$_m = s[1]; this.$_d = s[2]; if (this.$_k !== s[3]) { this.$_k = s[3]; this.$_o('k', this.$_k); } }
    scale(x, y) { this.$_m = mul(this.$_m, [+x, 0, 0, +y, 0, 0]); } translate(x, y) { this.$_m = mul(this.$_m, [1, 0, 0, 1, +x, +y]); } rotate(r) { const c = Math.cos(r), s = Math.sin(r); this.$_m = mul(this.$_m, [c, s, -s, c, 0, 0]); } transform(...m) { this.$_m = mul(this.$_m, m.map(Number)); } setTransform(...m) { this.$_m = m.length > 1 ? m.map(Number) : m[0] ? DOMMatrix.fromMatrix(m[0]).$_m : [1, 0, 0, 1, 0, 0]; } resetTransform() { this.$_m = [1, 0, 0, 1, 0, 0]; } getTransform() { return new DOMMatrix([...this.$_m]); }
    beginPath() { this.$_p = []; this.$_x = this.$_y = undefined; }
    $path(p) { if (!(p instanceof Path2D)) return this.$_p; const q = new Path2D(); q.addPath(p, DOMMatrix.fromMatrix(new DOMMatrix(this.$_m))); return q.$_p; }
    fill(p, r) { if (typeof p === 'string') { r = p; p = null; } const v = this.$path(p); if (v.length) this.$_o('f', [...v], this.$_c(this.fillStyle), this.globalAlpha, this.globalCompositeOperation, r || ''); }
    stroke(p) { const v = this.$path(p); if (v.length) this.$_o('s', [...v], this.$_c(this.strokeStyle), this.globalAlpha, this.globalCompositeOperation, ...this.$_w()); }
    clip(p, r) { if (typeof p === 'string') { r = p; p = null; } this.$_k = [...this.$_k, [[...this.$path(p)], r || '']]; this.$_o('k', this.$_k); }
    $_b(x, y, w, h) { const q = new Path2D(); q.$_m = this.$_m; q.rect(x, y, w, h); return q.$_p; }
    fillRect(x, y, w, h) { this.$sh((c, a) => this.$_o('f', this.$_b(x, y, w, h), c, a, this.globalCompositeOperation, '')); this.$_o('f', this.$_b(x, y, w, h), this.$_c(this.fillStyle), this.globalAlpha, this.globalCompositeOperation, ''); } strokeRect(x, y, w, h) { this.$_o('s', this.$_b(x, y, w, h), this.$_c(this.strokeStyle), this.globalAlpha, this.globalCompositeOperation, ...this.$_w()); } clearRect(x, y, w, h) { this.$_o('c', this.$_b(x, y, w, h)); }
    fillText(t, x, y, w) { const f = (c, a) => this.$_o('t', str(t), this.font, +x, +y, this.$_m, c, a, this.globalCompositeOperation, this.textAlign, this.textBaseline, +w || 0, null); this.$sh(f); f(this.$_c(this.fillStyle), this.globalAlpha); }
    strokeText(t, x, y, w) { this.$_o('t', str(t), this.font, +x, +y, this.$_m, this.$_c(this.strokeStyle), this.globalAlpha, this.globalCompositeOperation, this.textAlign, this.textBaseline, +w || 0, this.$_w()); }
    measureText(t) { const [w, a, d] = N.measure(this.font, str(t)), k = { center: w / 2, right: w, end: w }[this.textAlign] || 0; return { width: w, actualBoundingBoxLeft: k, actualBoundingBoxRight: w - k, actualBoundingBoxAscent: a * 0.8, actualBoundingBoxDescent: d * 0.8, fontBoundingBoxAscent: a, fontBoundingBoxDescent: d, emHeightAscent: a, emHeightDescent: d }; }
    setLineDash(l) { l = [...l].map(Number); if (l.some((v) => !(v >= 0))) return; this.$_d = l.length % 2 ? [...l, ...l] : l; } getLineDash() { return [...this.$_d]; }
    createLinearGradient(...v) { return new CanvasGradient('l', v.map(Number)); } createRadialGradient(...v) { return new CanvasGradient('r', v.map(Number)); } createConicGradient() { return new CanvasGradient('l', [0, 0, 1, 0]); } createPattern(i, r) { return i && i.$kz !== undefined ? new CanvasPattern(i, r || 'repeat') : null; }
    drawImage(i, ...a) { if (!i || i.$kz === undefined) return; const c = CTX.get(i); if (c) c.$_f(); a = a.map(Number); let s = null, d; if (a.length >= 8) { s = a.slice(0, 4); d = a.slice(4, 8); } else { const w = i instanceof HTMLCanvasElement ? i.width : i.naturalWidth, h = i instanceof HTMLCanvasElement ? i.height : i.naturalHeight; d = [a[0], a[1], a[2] ?? w, a[3] ?? h]; } this.$_o('i', i.$kz, s, d, this.$_m, this.globalAlpha, this.globalCompositeOperation, !!this.imageSmoothingEnabled); if (i instanceof HTMLCanvasElement) this.$_f(); }
    createImageData(w, h) { return typeof w === 'object' ? new ImageData(w.width, w.height) : new ImageData(Math.abs(w | 0), Math.abs(h | 0)); }
    getImageData(x, y, w, h) { this.$_f(); w |= 0; h |= 0; const b = N.pixels(this.canvas.$kz, x | 0, y | 0, w, h); if (b === null) throw new DOMException('Çizim alanında başka siteden resim var', 'SecurityError'); return new ImageData(new Uint8ClampedArray(b), w, h); }
    putImageData(d, x, y) { this.$_f(); const v = d.data, b = v.byteLength === v.buffer.byteLength ? v.buffer : v.slice().buffer; N.paste(this.canvas.$kz, b, d.width, x | 0, y | 0); }
    isPointInPath(...a) { const r = a[0] instanceof Path2D ? this.$path(a.shift()) : this.$_p, [x, y] = a; let hit = false, sx = 0, sy = 0, px = 0, py = 0; const e = (X, Y) => { if ((py > y) !== (Y > y) && x < (X - px) * (y - py) / (Y - py) + px) hit = !hit; px = X; py = Y; }; for (let i = 0; i < r.length;) { const o = r[i++]; if (o === 0) { e(sx, sy); sx = px = r[i++]; sy = py = r[i++]; } else if (o === 4) e(sx, sy); else { const n = [0, 1, 2, 3][o], c = r.slice(i, i + n * 2); i += n * 2; const q = [px, py, ...c]; for (let s = 1; s <= (n > 1 ? 12 : 1); s++) { const t = s / (n > 1 ? 12 : 1), u = 1 - t; n === 1 ? e(q[2], q[3]) : n === 2 ? e(u * u * q[0] + 2 * u * t * q[2] + t * t * q[4], u * u * q[1] + 2 * u * t * q[3] + t * t * q[5]) : e(u * u * u * q[0] + 3 * u * u * t * q[2] + 3 * u * t * t * q[4] + t * t * t * q[6], u * u * u * q[1] + 3 * u * u * t * q[3] + 3 * u * t * t * q[5] + t * t * t * q[7]); } } } e(sx, sy); return hit; } isPointInStroke() { return false; } drawFocusIfNeeded() {}
  }
  const CTX = new WeakMap();
  class HTMLCanvasElement extends HTMLElement {
    getContext(t) { t = String(t); if (t === '2d') { let c = CTX.get(this); if (!c) CTX.set(this, c = new CanvasRenderingContext2D(this)); return c; } if (/webgl|webgpu/.test(t)) { N.solid(this.$kz); if (FIRE && G.THREE) N.need('Sayfada 3B çizim var', 1); } return null; }
    toDataURL() { CTX.get(this)?.$_f(); const u = N.snap(this.$kz); if (u === null) throw new DOMException('Çizim alanında başka siteden resim var', 'SecurityError'); return u; }
    toBlob(f) { const u = this.toDataURL(); setTimeout(() => f(new Blob([Uint8Array.from(atob(u.split(',')[1]), (c) => c.charCodeAt(0))], { type: 'image/png' })), 0); } captureStream() { return {}; } transferControlToOffscreen() { return this; }
    setAttribute(k, v) { super.setAttribute(k, v); if (k === 'width' || k === 'height') { CTX.get(this)?.$_r(); N.resize(this.$kz); } }
  }
  [['width', 300], ['height', 150]].forEach(([k, d]) => def(HTMLCanvasElement.prototype, k, function () { const v = parseInt(this.getAttribute(k), 10); return v >= 0 ? v : d; }, function (v) { this.setAttribute(k, Math.max(0, v | 0)); }));
  const OffscreenCanvas = function (w, h) { const c = document.createElement('canvas'); c.width = w; c.height = h; c.convertToBlob = () => new Promise((r) => c.toBlob(r)); return c; };
  class HTMLTemplateElement extends HTMLElement { get content() { if (!this.$_t) { this.$_t = document.createDocumentFragment(); N.fold(this.$kz, this.$_t.$kz); N.kids(this.$kz).forEach((i) => N.put(this.$_t.$kz, i, -1)); } return this.$_t; } set innerHTML(v) { const c = this.content; N.html(c.$kz, str(v)); if (c.$cn) relist(c); } get innerHTML() { return N.inner(this.content.$kz); } }
  // ---- üst katman: açılır parçalar (`popover`) ve kipli pencereler ----
  const ToggleEvent = evc('ToggleEvent', Event, { oldState: '', newState: '', source: null }), CommandEvent = evc('CommandEvent', Event, { source: null, command: '' });
  // Açılış sırasıyla { e: öğe, t: 'modal' | 'auto' | 'hint' | 'manual', by: açan düğme, was: önceki odak }
  let tops = [];
  const raised = () => N.top(...tops.map((t) => t.e.$kz * 2 + (t.t === 'modal' ? 1 : 0)));
  const drop = (f) => { const l = tops.filter((t) => !f(t)); if (l.length < tops.length) { tops = l; raised(); } };
  const tidy = () => drop((t) => !t.e.isConnected || t.t === 'modal' && !t.e.open);
  const topOf = (e) => tops.find((t) => t.e === e), folds = (t) => t.t === 'auto' || t.t === 'hint';
  const popKind = (e) => { const v = e.getAttribute('popover'); return v === null ? null : /^(auto)?$/i.test(v) ? 'auto' : /^hint$/i.test(v) ? 'hint' : 'manual'; };
  const within = (a, x) => { for (; x; x = x.parentNode || x.host) if (x === a) return true; return false; };
  const wrong = (m, n = 'InvalidStateError') => { throw new DOMException(m, n); };
  // `toggle` sonraki işte gelir; o arada birkaç kez açılıp kapanan öğe için bir kez
  const flips = new Map();
  const flip = (e, from, to, by = null) => { const f = flips.get(e); if (f) { f.to = to; f.by = by; return; } const n = { from, to, by }; flips.set(e, n); setTimeout(() => { flips.delete(e); dispatch(e, new ToggleEvent('toggle', { oldState: n.from, newState: n.to, source: n.by })); }, 0); };
  const before = (e, open, by = null) => dispatch(e, new ToggleEvent('beforetoggle', { cancelable: open, oldState: open ? 'closed' : 'open', newState: open ? 'open' : 'closed', source: by }));
  // Öğenin ya da onu açan düğmenin içinde durduğu açık parçalar
  const around = (...l) => { const k = new Set(), up = (x) => { if (x) for (const t of tops) if (!k.has(t.e) && within(t.e, x)) { k.add(t.e); up(t.e.parentNode); up(t.by); } }; l.forEach(up); return k; };
  const foldAll = (keep, back) => { for (const t of [...tops].reverse()) if (folds(t) && !keep.has(t.e)) hidePop(t.e, back); };
  const inFocus = (e, was) => { const a = document.activeElement; if (was && was !== document.body && was.isConnected && (!a || a === document.body || within(e, a))) was.focus(); else if (a && within(e, a)) a.blur(); };
  const showPop = (e, by = null) => {
    const t = popKind(e); if (t === null) wrong('Öğenin popover özniteliği yok', 'NotSupportedError');
    tidy(); if (topOf(e)) return; if (!e.isConnected || e instanceof HTMLDialogElement && e.open) wrong('Bu öğe şimdi açılamaz');
    if (!before(e, true, by) || !e.isConnected || topOf(e) || popKind(e) !== t) return;
    if (t !== 'manual') foldAll(around(e.parentNode, by), false);
    tops.push({ e, t, by, was: document.activeElement }); raised(); flip(e, 'closed', 'open', by);
    const f = e.hasAttribute('autofocus') ? e : e.querySelector('[autofocus]'); if (f) f.focus();
  };
  const hidePop = (e, back = true) => {
    const t = topOf(e); if (!t || t.t === 'modal') return;
    // Bunun içinden açılmış olanlar önce kapanır
    if (folds(t)) for (const x of [...tops].reverse()) if (x !== t && folds(x) && around(x.e.parentNode, x.by).has(e)) hidePop(x.e, back);
    before(e, false); if (!tops.includes(t)) return;
    drop((x) => x === t); flip(e, 'open', 'closed'); if (back) inFocus(e, t.was);
  };
  const togglePop = (e, o, by) => { const f = typeof o === 'boolean' ? o : o?.force, was = topOf(e), on = !!was && was.t !== 'modal'; if (on && f !== true) hidePop(e); else if (!on && f !== false) showPop(e, by ?? o?.source); else if (popKind(e) === null) wrong('Öğenin popover özniteliği yok', 'NotSupportedError'); return !!topOf(e); };
  Object.assign(HTMLElement.prototype, { showPopover(o) { showPop(this, o?.source); }, hidePopover() { if (popKind(this) === null) wrong('Öğenin popover özniteliği yok', 'NotSupportedError'); hidePop(this); }, togglePopover(o) { return togglePop(this, o); } });
  def(HTMLElement.prototype, 'popover', function () { return popKind(this); }, function (v) { v === null || v === undefined ? this.removeAttribute('popover') : this.setAttribute('popover', v); });

  const HTMLDetailsElement = el('HTMLDetailsElement', HTMLElement, { open: ['open', 'b'], name: '' });
  class HTMLDialogElement extends HTMLElement {
    show() { if (this.open) return topOf(this) ? wrong('Pencere zaten açık') : undefined; if (!before(this, true) || this.open) return; this.setAttribute('open', ''); this.$was = document.activeElement; flip(this, 'closed', 'open'); aimIn(this); }
    showModal(by = null) {
      tidy(); if (this.open && topOf(this)) return; if (this.open || !this.isConnected || topOf(this)) wrong('Bu pencere şimdi açılamaz');
      if (!before(this, true, by) || this.open || !this.isConnected) return;
      foldAll(around(this.parentNode, by), false); this.setAttribute('open', ''); this.$was = document.activeElement;
      tops.push({ e: this, t: 'modal', by, was: null }); raised(); flip(this, 'closed', 'open', by); aimIn(this);
    }
    close(v) { if (!this.open) return; before(this, false); if (!this.open) return; this.removeAttribute('open'); if (v !== undefined) this.returnValue = v; drop((t) => t.e === this); setTimeout(() => dispatch(this, new Event('close')), 0); flip(this, 'open', 'closed'); inFocus(this, this.$was); this.$was = null; }
    requestClose(v) { if (this.open && dispatch(this, new Event('cancel', { cancelable: true }))) this.close(v); }
    get returnValue() { return this.$rv ?? ''; } set returnValue(v) { this.$rv = String(v); }
    get closedBy() { const v = (this.getAttribute('closedby') || '').toLowerCase(); return /^(any|closerequest|none)$/.test(v) ? v : topOf(this) ? 'closerequest' : 'none'; } set closedBy(v) { this.setAttribute('closedby', v); }
  }
  refl(HTMLDialogElement, { open: ['open', 'b'] });
  const aimIn = (e) => { const f = e.querySelector('[autofocus]') || [...e.querySelectorAll('a[href],button,input,select,textarea,[tabindex]')].find((x) => !x.disabled && x.type !== 'hidden' && x.getAttribute('tabindex') !== '-1'); (f || e).focus(); };
  // Dışına basılan parça kapanır. Onu açan düğme dışarısı sayılmaz: düğme kendisi kapatır
  const outside = (x, o) => {
    if (!tops.length) return; tidy(); const keep = around(x); for (const t of tops) if (t.by && within(t.by, x)) { keep.add(t.e); for (const k of around(t.by)) keep.add(k); }
    foldAll(keep, false);
    const m = tops.findLast((t) => t.t === 'modal'); if (!m || m.e !== x || m.e.closedBy !== 'any') return;
    const r = m.e.getBoundingClientRect(); if (o.clientX < r.left || o.clientX > r.right || o.clientY < r.top || o.clientY > r.bottom) m.e.requestClose();
  };
  const shutTop = () => { if (!tops.length) return; tidy(); const t = tops.findLast((t) => folds(t) || t.t === 'modal' && t.e.closedBy !== 'none'); if (t) t.t === 'modal' ? t.e.requestClose() : hidePop(t.e); };
  // Basılan düğmenin betiksiz işi: `command`, `popovertarget`; başlığın (`summary`) altını açıp kapaması
  const COMMANDS = { 'show-modal': (e, b) => e.showModal?.(b), close: (e, b) => e.close?.(b.hasAttribute('value') ? b.value : undefined), 'request-close': (e, b) => e.requestClose?.(b.hasAttribute('value') ? b.value : undefined), 'toggle-popover': (e, b) => togglePop(e, undefined, b), 'show-popover': (e, b) => showPop(e, b), 'hide-popover': (e) => hidePop(e) };
  const aimed = (b, a, k) => { if (b[k] && b[k].isConnected) return b[k]; const i = b.getAttribute(a), r = b.getRootNode(); return i && r.getElementById ? r.getElementById(i) : null; };
  const does = (x) => {
    const b = x instanceof Element && x.closest('a[href],button,input,select,textarea,label,summary'); if (!b) return;
    if (b.localName === 'summary') { const d = b.parentNode; if (d instanceof HTMLDetailsElement && [...d.children].find((c) => c.localName === 'summary') === b) d.open = !d.open; return; }
    if (b.localName !== 'button' && !/^(button|submit|reset|image)$/.test(b.type) || b.disabled) return;
    const cmd = b.getAttribute('command') || '', t = aimed(b, 'commandfor', '$cf'), kind = (b.getAttribute('type') || '').toLowerCase();
    if (b.closest('form') && (kind === 'submit' || kind === 'reset' || kind !== 'button' && !cmd)) return;
    if (t) { const c = cmd.toLowerCase(); if ((cmd.startsWith('--') || c in COMMANDS) && dispatch(t, new CommandEvent('command', { cancelable: true, source: b, command: cmd })) && !cmd.startsWith('--')) COMMANDS[c](t, b); return; }
    const p = aimed(b, 'popovertarget', '$pt'); if (!p || popKind(p) === null) return;
    const how = (b.getAttribute('popovertargetaction') || '').toLowerCase(), on = !!topOf(p);
    if (on && how !== 'show') hidePop(p); else if (!on && how !== 'hide') showPop(p, b);
  };
  // Açılıp kapanan `<details>` haber verir, aynı adlı kardeşini kapatır; türü değişen açık parça kapanır
  const sprung = (e, k, o) => {
    if (k === 'popover') { const t = topOf(e); if (t && t.t !== 'modal' && popKind(e) !== t.t) { drop((x) => x === t); flip(e, 'open', 'closed'); } return; }
    const on = e.open; if (!(e instanceof HTMLDetailsElement) || on === (o !== null)) return;
    flip(e, on ? 'closed' : 'open', on ? 'open' : 'closed');
    if (on && e.name) for (const d of e.getRootNode().querySelectorAll('details[open]')) if (d !== e && d.name === e.name) d.open = false;
  };
  // `<form method=dialog>` pencereyi kapatır, hiçbir yere gönderilmez
  const shuts = (f, b) => { if (((b && b.getAttribute('formmethod')) || f.getAttribute('method') || '').toLowerCase() !== 'dialog') return false; const d = f.closest('dialog'); if (d) d.close(b ? b.value : undefined); return true; };
  for (const [k, a, p] of [['commandForElement', 'commandfor', '$cf'], ['popoverTargetElement', 'popovertarget', '$pt']]) for (const C of [HTMLButtonElement, HTMLInputElement]) def(C.prototype, k, function () { return aimed(this, a, p); }, function (v) { this[p] = v; v ? this.setAttribute(a, v.id || '') : this.removeAttribute(a); });
  for (const C of [HTMLButtonElement, HTMLInputElement]) { def(C.prototype, 'popoverTargetAction', function () { const v = (this.getAttribute('popovertargetaction') || '').toLowerCase(); return v === 'show' || v === 'hide' ? v : 'toggle'; }, function (v) { this.setAttribute('popovertargetaction', v); }); refl(C, { command: '' }); }
  const HTMLLabelElement = el('HTMLLabelElement', HTMLElement, { htmlFor: 'for' }), HTMLMetaElement = el('HTMLMetaElement', HTMLElement, { name: '', content: '', httpEquiv: 'http-equiv' });
  const having = (e, ...t) => kin(e).filter((x) => t.includes(x.localName)), trs = (e) => having(e, 'tr'), rowAt = (e, l, i) => { const r = document.createElement('tr'), at = l[i]; if (at) at.parentNode.insertBefore(r, at); else { const p = l.length ? l[l.length - 1].parentNode : e; p.appendChild(r); } return r; };
  class HTMLTableElement extends HTMLElement {
    get rows() { return this.$_ro ||= live(() => [...having(this, 'thead').flatMap(trs), ...kin(this).flatMap((x) => (x.localName === 'tr' ? [x] : x.localName === 'tbody' ? trs(x) : [])), ...having(this, 'tfoot').flatMap(trs)]); } get tBodies() { return this.$_bo ||= live(() => having(this, 'tbody')); }
    get tHead() { return having(this, 'thead')[0] || null; } get tFoot() { return having(this, 'tfoot')[0] || null; } get caption() { return having(this, 'caption')[0] || null; }
    $make(t, at) { const o = having(this, t)[0]; if (o) return o; const e = document.createElement(t); this.insertBefore(e, at ? at() : null); return e; } createTHead() { return this.$make('thead', () => kin(this).find((x) => x.localName !== 'caption' && x.localName !== 'colgroup') || null); } createTFoot() { return this.$make('tfoot'); } createCaption() { return this.$make('caption', () => this.firstChild); } createTBody() { const e = document.createElement('tbody'); this.insertBefore(e, having(this, 'tbody').pop()?.nextSibling || null); return e; } deleteTHead() { this.tHead?.remove(); } deleteTFoot() { this.tFoot?.remove(); } deleteCaption() { this.caption?.remove(); }
    insertRow(i = -1) { const l = [...this.rows]; return rowAt(l.length ? this : having(this, 'tbody').pop() || this.createTBody(), l, i); } deleteRow(i) { const l = this.rows; l[i < 0 ? l.length - 1 : i]?.remove(); }
  }
  class HTMLTableRowElement extends HTMLElement { get cells() { return this.$_ce ||= live(() => having(this, 'td', 'th')); } insertCell(i = -1) { const c = document.createElement('td'); this.insertBefore(c, i < 0 ? null : this.cells[i] || null); return c; } deleteCell(i) { const l = this.cells; l[i < 0 ? l.length - 1 : i]?.remove(); } get rowIndex() { const t = this.closest('table'); return t ? [...t.rows].indexOf(this) : -1; } get sectionRowIndex() { return this.parentNode ? trs(this.parentNode).indexOf(this) : -1; } }
  const simple = {}; 'HTMLDivElement HTMLSpanElement HTMLParagraphElement HTMLHeadingElement HTMLUListElement HTMLOListElement HTMLLIElement HTMLBodyElement HTMLHtmlElement HTMLHeadElement HTMLTableCellElement HTMLTableSectionElement HTMLPreElement HTMLHRElement HTMLBRElement HTMLFieldSetElement HTMLLegendElement HTMLUnknownElement HTMLPictureElement HTMLSourceElement HTMLQuoteElement HTMLTimeElement HTMLProgressElement HTMLObjectElement HTMLEmbedElement HTMLOutputElement HTMLDataListElement HTMLTitleElement HTMLBaseElement HTMLAreaElement HTMLMapElement'.split(' ').forEach((n) => { simple[n] = el(n); });
  { const S = simple.HTMLTableSectionElement.prototype, C = simple.HTMLTableCellElement.prototype; def(S, 'rows', function () { return this.$_ro ||= live(() => trs(this)); }); Object.defineProperties(S, { insertRow: { value(i = -1) { return rowAt(this, trs(this), i); }, writable: true, configurable: true }, deleteRow: { value(i) { const l = trs(this); l[i < 0 ? l.length - 1 : i]?.remove(); }, writable: true, configurable: true } });
    def(C, 'cellIndex', function () { return this.parentNode ? having(this.parentNode, 'td', 'th').indexOf(this) : -1; }); for (const k of ['colSpan', 'rowSpan']) def(C, k, function () { return Math.max(1, parseInt(this.getAttribute(k)) || 1); }, function (v) { this.setAttribute(k, v); }); }
  const deepSlots = (s, l) => l.flatMap((n) => (n instanceof HTMLSlotElement && n.getRootNode() instanceof ShadowRoot ? n.assignedNodes({ flatten: true }) : [n]));
  class HTMLSlotElement extends HTMLElement { get name() { return this.getAttribute('name') || ''; } set name(v) { this.setAttribute('name', v); } assignedNodes(o) { let l = list(N.assigned(this.$kz)); if (o && o.flatten) l = deepSlots(this, l.length ? [...l] : [...this.childNodes]); return [...l]; } assignedElements(o) { return this.assignedNodes(o).filter((n) => n instanceof Element); } assign() {} } simple.HTMLSlotElement = HTMLSlotElement;
  const HTMLVideoElement = el('HTMLVideoElement', HTMLMediaElement, { poster: ['poster', 'u'] }), HTMLAudioElement = el('HTMLAudioElement', HTMLMediaElement);
  // Radix ve React araçları asıl okuyucuyu ve yazıcıyı öğenin kendi sınıfında arar: `getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set`
  { const up = (p, k) => { for (; p; p = Object.getPrototypeOf(p)) { const d = Object.getOwnPropertyDescriptor(p, k); if (d) return d; } }, box = 'value name disabled required', line = box + ' placeholder readOnly defaultValue selectionStart selectionEnd setSelectionRange select';
    for (const [C, l] of [[HTMLInputElement, line + ' min max step pattern maxLength'], [HTMLTextAreaElement, line], [HTMLSelectElement, box + ' multiple'], [HTMLButtonElement, box]]) for (const k of l.split(' ')) { const d = !Object.hasOwn(C.prototype, k) && up(C.prototype, k); if (d) Object.defineProperty(C.prototype, k, d); } }
  const TAGS = { __proto__: null, a: HTMLAnchorElement, area: simple.HTMLAreaElement, input: HTMLInputElement, textarea: HTMLTextAreaElement, button: HTMLButtonElement, select: HTMLSelectElement, option: HTMLOptionElement, form: HTMLFormElement, img: HTMLImageElement, script: HTMLScriptElement, link: HTMLLinkElement, style: HTMLStyleElement, iframe: HTMLIFrameElement, video: HTMLVideoElement, audio: HTMLAudioElement, canvas: HTMLCanvasElement, template: HTMLTemplateElement, details: HTMLDetailsElement, dialog: HTMLDialogElement, label: HTMLLabelElement, meta: HTMLMetaElement, table: HTMLTableElement, tr: HTMLTableRowElement, div: simple.HTMLDivElement, span: simple.HTMLSpanElement, p: simple.HTMLParagraphElement, ul: simple.HTMLUListElement, ol: simple.HTMLOListElement, li: simple.HTMLLIElement, body: simple.HTMLBodyElement, html: simple.HTMLHtmlElement, head: simple.HTMLHeadElement, thead: simple.HTMLTableSectionElement, tbody: simple.HTMLTableSectionElement, tfoot: simple.HTMLTableSectionElement, td: simple.HTMLTableCellElement, th: simple.HTMLTableCellElement, pre: simple.HTMLPreElement, h1: simple.HTMLHeadingElement, h2: simple.HTMLHeadingElement, h3: simple.HTMLHeadingElement, h4: simple.HTMLHeadingElement, h5: simple.HTMLHeadingElement, h6: simple.HTMLHeadingElement, slot: simple.HTMLSlotElement, source: simple.HTMLSourceElement, title: simple.HTMLTitleElement, listing: simple.HTMLPreElement, xmp: simple.HTMLPreElement };
  class DocumentFragment extends Node { constructor(k, i) { super(KEY, k === KEY ? i : N.frag()); W.set(this.$kz, this); } get nodeType() { return 11; } get nodeName() { return '#document-fragment'; } get parentNode() { return null; } get innerHTML() { return N.inner(this.$kz); } set innerHTML(v) { N.html(this.$kz, str(v)); if (this.$cn) relist(this); } getElementById(i) { return this.querySelector('#' + CSS.escape(i)); } cloneNode(d) { return new DocumentFragment(KEY, N.copy(this.$kz, !!d)); } }
  mix(DocumentFragment);
  const TextNode = Text; def(TextNode.prototype, 'assignedSlot', function () { return wrap(N.slot(this.$kz)); });

  // ---- gölge ağaçları ve biçim sayfaları ----
  class ShadowRoot extends DocumentFragment {
    constructor(k, i) { super(k, i); this.mode = 'open'; this.host.$sr = this; roots.add(this); }
    get host() { return wrap(N.up(this.$kz)); } get innerHTML() { return N.inner(this.$kz); } set innerHTML(v) { const was = leaving(this), old = kidsOf(this); if (!N.html(this.$kz, v === null ? '' : str(v))) throw new RangeError('Belge çok büyük'); if (this.$cn) relist(this); was.forEach(gone); if (this.isConnected) for (const c of kin(this)) wake(c); slots(this); note({ type: 'childList', target: this, addedNodes: kidsOf(this), removedNodes: old }); }
    get activeElement() { let a = document.$_a; while (a) { const r = a.getRootNode(); if (r === this) return a; a = r instanceof ShadowRoot ? r.host : null; } return null; } elementFromPoint(x, y) { return wrap(N.at(x, y)); } elementsFromPoint(x, y) { const e = this.elementFromPoint(x, y); return e ? [e] : []; } getSelection() { return window.getSelection(); } get styleSheets() { return sheetList([...this.querySelectorAll('style,link[rel~=stylesheet]')].map((e) => e.sheet).filter(Boolean)); }
    cloneNode() { throw new DOMException('Gölge kökü kopyalanamaz', 'NotSupportedError'); }
  }
  // Yuvaların içeriği değişince `slotchange` olayı
  let slotted = null;
  const slots = (n) => { if (slotted) { slotted.add(n); return; } slotted = new Set([n]); queueMicrotask(() => { const l = slotted; slotted = null; const seen = new Set(); for (const n of l) { const r = n.$sr || n.getRootNode(); if (!(r instanceof ShadowRoot) || seen.has(r)) continue; seen.add(r); for (const s of r.querySelectorAll('slot')) { const k = N.assigned(s.$kz).join(); if (k !== (s.$_k || '')) { s.$_k = k; dispatch(s, new Event('slotchange', { bubbles: true })); } } } }); };
  const splitRules = (t) => { const o = []; let d = 0, a = 0, q = ''; for (let i = 0; i < t.length; i++) { const c = t[i]; if (q) { if (c === '\\') i++; else if (c === q) q = ''; } else if (c === '"' || c === "'") q = c; else if (c === '/' && t[i + 1] === '*') { const e = t.indexOf('*/', i + 2); i = e < 0 ? t.length : e + 1; } else if ((c === 'u' || c === 'U') && t[i + 3] === '(' && /^url\(\s*[^\s"']/i.test(t.slice(i, i + 40))) { const e = t.indexOf(')', i); i = e < 0 ? t.length : e; } else if (c === '{') d++; else if (c === '}' && --d <= 0 || c === ';' && !d) { d = 0; const r = t.slice(a, i + 1).replace(/^(?:\s+|\/\*[^]*?\*\/|;)+/, '').trim(); if (r) o.push(r); a = i + 1; } } return o; };
  class CSSRule {
    constructor(t, s, p = null) { this.cssText = t; this.parentStyleSheet = s; this.parentRule = p; }
    get $_b() { const i = this.cssText.indexOf('{'); return i < 0 ? '' : this.cssText.slice(i + 1, this.cssText.lastIndexOf('}')); }
    get $_h() { const i = this.cssText.indexOf('{'); return (i < 0 ? this.cssText.replace(/;$/, '') : this.cssText.slice(0, i)).replace(/\/\*[^]*?\*\//g, '').trim(); }
    get $_q() { return this.$_h.replace(/^@[\w-]+\s*/, ''); } get type() { return 0; }
    // İçteki kural değişince dıştakinin yazısı da yenilenir
    $set(t) { this.cssText = t; if (this.parentRule) this.parentRule.$fold(); else if (this.parentStyleSheet) this.parentStyleSheet.$dirty(); }
  }
  class CSSStyleRule extends CSSRule { get type() { return 1; } get selectorText() { return this.$_h; } get style() { const l = {}; for (const x of this.$_b.split(/;(?![^(]*\))/)) { const i = x.indexOf(':'); if (i > 0) l[x.slice(0, i).trim()] = x.slice(i + 1).trim(); } const o = { cssText: this.$_b.trim(), getPropertyValue: (k) => l[k] || '', setProperty: (k, v) => { l[k] = v; const t = this.$_h + '{' + Object.entries(l).map((e) => e.join(':')).join(';') + '}'; this.$set(t); }, removeProperty(k) { this.setProperty(k, ''); return ''; }, length: Object.keys(l).length, item: (i) => Object.keys(l)[i] || '' }; return new Proxy(o, { get: (t, k) => (k in t || typeof k !== 'string' ? t[k] : /^\d+$/.test(k) ? Object.keys(l)[k] : l[k.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase())] || ''), set: (t, k, v) => { t.setProperty(String(k).replace(/[A-Z]/g, (c) => '-' + c.toLowerCase()), String(v)); return true; } }); } }
  const ruled = Object.getOwnPropertyDescriptor(CSSStyleRule.prototype, 'style');
  class CSSFontFaceRule extends CSSRule { get type() { return 5; } } class CSSKeyframeRule extends CSSRule { get type() { return 8; } get keyText() { return this.$_h; } }
  for (const C of [CSSFontFaceRule, CSSKeyframeRule]) Object.defineProperty(C.prototype, "style", ruled);
  class CSSImportRule extends CSSRule { get type() { return 3; } get href() { return /^(?:url\(\s*)?["']?([^"')\s]*)/i.exec(this.$_q)[1]; } }
  class CSSGroupingRule extends CSSRule {
    get cssRules() { if (!this.$_l) Object.defineProperty(this, '$_l', { value: splitRules(this.$_b).map((t) => this.$_new(t)), writable: true, configurable: true }); return this.$_l; } $_new(t) { return ruleOf(t, this.parentStyleSheet, this); }
    $fold() { this.$set(this.$_h + '{' + this.cssRules.map((r) => r.cssText).join('\n') + '}'); }
    insertRule(r, i = 0) { r = String(r).trim(); if (i > this.cssRules.length) throw new DOMException('Sıra sınır dışında', 'IndexSizeError'); if (!r) throw new DOMException('Kural okunamadı', 'SyntaxError'); this.cssRules.splice(i, 0, this.$_new(r)); this.$fold(); return i; }
    deleteRule(i) { if (i >= this.cssRules.length) throw new DOMException('Sıra sınır dışında', 'IndexSizeError'); this.cssRules.splice(i, 1); this.$fold(); }
  }
  class CSSConditionRule extends CSSGroupingRule { get conditionText() { return this.$_q; } }
  class CSSMediaRule extends CSSConditionRule { get type() { return 4; } get media() { return { mediaText: this.conditionText, length: 1 }; } } class CSSSupportsRule extends CSSConditionRule { get type() { return 12; } } class CSSContainerRule extends CSSConditionRule { }
  class CSSLayerBlockRule extends CSSGroupingRule { get name() { return this.$_q; } }
  class CSSKeyframesRule extends CSSGroupingRule { get type() { return 7; } get name() { return this.$_q.replace(/^["']|["']$/g, ''); } $_new(t) { return new CSSKeyframeRule(t, this.parentStyleSheet, this); } appendRule(r) { this.insertRule(r, this.cssRules.length); } findRule(k) { return this.cssRules.find((r) => r.keyText === k) || null; } }
  const RULES = { media: CSSMediaRule, supports: CSSSupportsRule, container: CSSContainerRule, layer: CSSLayerBlockRule, keyframes: CSSKeyframesRule, '-webkit-keyframes': CSSKeyframesRule, 'font-face': CSSFontFaceRule, import: CSSImportRule, scope: CSSGroupingRule, 'starting-style': CSSGroupingRule };
  const ruleOf = (t, s, p = null) => { if (t[0] !== '@') return new CSSStyleRule(t, s, p); const C = RULES[/^@([\w-]*)/.exec(t)[1].toLowerCase()] || CSSRule; return new (C.prototype instanceof CSSGroupingRule && !t.includes('{') ? CSSRule : C)(t, s, p); };
  let sheetNo = FIRST_NO; const dirty = new Set();
  // Betik ölçü sormadan ya da sayfa çizilmeden önce değişen kurallar motora geçer
  const settle = () => { for (const s of dirty) s.$push(); dirty.clear(); };
  class CSSStyleSheet {
    constructor(o = {}, e = null) { Object.defineProperty(this, '$_e', { value: e }); Object.defineProperty(this, '$_l', { value: null, writable: true }); Object.defineProperty(this, '$_i', { value: e ? 0 : ++sheetNo }); this.disabled = false; this.type = 'text/css'; this.title = ''; this.media = { mediaText: e ? e.getAttribute('media') || '' : String(o.media || ''), length: 0 }; this.ownerRule = this.parentStyleSheet = null; if (!e) { this.$_r = []; N.sheet(this.$_i, ''); } }
    get $_r() { return this.$_l ||= typeof this.$_t === 'string' ? splitRules(this.$_t).map((t) => ruleOf(t, this)) : null; } set $_r(v) { this.$_l = v; this.$_t = null; }
    get ownerNode() { return this.$_e; } get href() { return this.$_e && this.$_e.href || null; }
    get cssRules() { if (!this.$_r) { const e = this.$_e; if (e instanceof HTMLLinkElement) { if (N.parse(e.href, location.href)?.[8] !== location.origin) throw new DOMException('Başka sitenin biçim sayfası okunamaz', 'SecurityError'); this.$_r = []; } else this.$_r = splitRules(N.get(e.$kz)).map((t) => ruleOf(t, this)); this.$_r.item = (i) => this.$_r[i] || null; } return this.$_r; } get rules() { return this.cssRules; }
    $dirty() { if (!dirty.size) queueMicrotask(settle); dirty.add(this); }
    $push() { const t = (this.$_r || []).map((r) => r.cssText).join('\n'); if (!this.$_e) N.sheet(this.$_i, t); else if (this.$_e instanceof HTMLStyleElement) N.fill(this.$_e.$kz, t); }
    insertRule(r, i = 0) { r = String(r).trim(); const l = this.cssRules; if (i > l.length) throw new DOMException('Sıra sınır dışında', 'IndexSizeError'); if (!r) throw new DOMException('Kural okunamadı', 'SyntaxError'); if (r[0] !== '@' && !r.endsWith('}')) r += '}'; l.splice(i, 0, ruleOf(r, this)); this.$dirty(); return i; } addRule(s, b, i) { this.insertRule(`${s}{${b}}`, i ?? this.cssRules.length); return -1; }
    deleteRule(i) { if (i >= this.cssRules.length) throw new DOMException('Sıra sınır dışında', 'IndexSizeError'); this.cssRules.splice(i, 1); this.$dirty(); } removeRule(i = 0) { this.deleteRule(i); }
    replaceSync(t) { if (this.$_e) throw new DOMException('Yalnızca betikle kurulan sayfa değiştirilir', 'NotAllowedError'); this.$_l = null; Object.defineProperty(this, '$_t', { value: String(t), writable: true, configurable: true }); dirty.delete(this); N.sheet(this.$_i, this.$_t); } replace(t) { try { this.replaceSync(t); return Promise.resolve(this); } catch (e) { return Promise.reject(e); } }
  }
  // Sayfanın kendi listesinde görünmeyen biçimler (FontFace ile eklenen yazı tipleri)
  const underlay = [];
  const adopt = (C) => def(C.prototype, 'adoptedStyleSheets', function () { return this.$ad || (this.adoptedStyleSheets = [], this.$ad); }, function (v) { const l = [...v], put = () => N.adopt(this.$kz, [...l.map((s) => s.$_i), ...(this === document ? underlay : [])].join(), PART); if (l.some((s) => !(s instanceof CSSStyleSheet) || s.$_e)) throw new TypeError('CSSStyleSheet bekleniyordu'); for (const k of ['push', 'splice', 'unshift', 'pop', 'shift']) Object.defineProperty(l, k, { value: (...a) => { const r = Array.prototype[k].apply(l, a); put(); return r; } }); if (this.$ad || l.length) put(); this.$ad = l; }); adopt(ShadowRoot);

  // ---- belge ----
  class TreeWalker {
    constructor(r, w = 0xffffffff, f = null) { this.root = this.currentNode = r; this.whatToShow = w >>> 0; this.filter = f; }
    $_f(n) { if (!(this.whatToShow >>> (n.nodeType - 1) & 1)) return 3; const f = this.filter; return f ? (typeof f === 'function' ? f(n) : f.acceptNode(n)) : 1; }
    nextNode() { let n = this.currentNode, r = 1; for (;;) { let c = r === 2 ? null : n.firstChild; while (!c && n && n !== this.root) { c = n.nextSibling; if (!c) n = n.parentNode; } if (!c || !n) return null; n = c; r = this.$_f(n); if (r === 1) return this.currentNode = n; } }
    previousNode() { let n = this.currentNode; while (n && n !== this.root) { let s = n.previousSibling; if (s) { let r = this.$_f(s); while (r !== 2 && s.lastChild) { s = s.lastChild; r = this.$_f(s); } n = s; if (r === 1) return this.currentNode = n; continue; } n = n.parentNode; if (!n) return null; if (this.$_f(n) === 1) return this.currentNode = n; } return null; }
    parentNode() { let n = this.currentNode; while (n && n !== this.root) { n = n.parentNode; if (n && this.$_f(n) === 1) return this.currentNode = n; } return null; }
    $_c(a, b) { let n = this.currentNode[a]; while (n) { const r = this.$_f(n); if (r === 1) return this.currentNode = n; if (r === 3 && n[a]) { n = n[a]; continue; } while (n && !n[b]) { n = n.parentNode; if (!n || n === this.root || n === this.currentNode) return null; } n = n && n[b]; } return null; }
    firstChild() { return this.$_c('firstChild', 'nextSibling'); } lastChild() { return this.$_c('lastChild', 'previousSibling'); }
    $_s(b) { let n = this.currentNode; if (n === this.root) return null; while ((n = n[b])) if (this.$_f(n) === 1) return this.currentNode = n; return null; } nextSibling() { return this.$_s('nextSibling'); } previousSibling() { return this.$_s('previousSibling'); }
  }
  class NodeIterator { constructor(...a) { this.$_w = new TreeWalker(...a); this.root = a[0]; this.referenceNode = a[0]; this.$new = true; } nextNode() { if (this.$new) { this.$new = false; if (this.$_w.$_f(this.root) === 1) return this.root; } const n = this.$_w.nextNode(); if (n) this.referenceNode = n; return n; } previousNode() { const n = this.$_w.previousNode(); if (n) this.referenceNode = n; return n; } detach() {} }
  class DocumentType { constructor(k, n) { if (k !== KEY) throw new TypeError('Illegal constructor'); [this.name, this.$_p = '', this.$_s = ''] = n; } get nodeType() { return 10; } get nodeName() { return this.name; } get publicId() { return this.$_p; } get systemId() { return this.$_s; } }
  class Document extends Node {
    get nodeType() { return 9; } get nodeName() { return '#document'; } get documentElement() { return wrap(N.main(this.$kz, 0)); } get head() { return wrap(N.main(this.$kz, 1)); } get body() { return wrap(N.main(this.$kz, 2)); } set body(v) {} get scrollingElement() { return this.documentElement; } get parentNode() { return null; } get ownerDocument() { return null; }
    get title() { return (this.querySelector('title')?.textContent || '').trim(); } set title(v) { let t = this.querySelector('title'); if (!t && this.head) this.head.appendChild(t = this.createElement('title')); if (t) t.textContent = v; N.title(str(v)); }
    createElement(t, o, calm) { t = String(t).toLowerCase(); if (!/^([a-z][^\s/>\0]*|[:_\u0080-\u{10ffff}][-.:\w\u0080-\u{10ffff}]*)$/iu.test(t)) throw new DOMException('Geçersiz öğe adı', 'InvalidCharacterError'); const i = N.make(t, 0); if (calm === KEY) return plain(i, t); let n; if (i >= 0 && !custom.has(t)) W.set(i, n = plain(i, t)); else n = wrap(i); if (t === 'script') n.$_as = true; return n; } createElementNS(ns, t) { const u = ns === null || ns === undefined ? '' : String(ns), s = SPACES.indexOf(u); t = String(t); const n = wrap(N.make(s >= 0 && t.includes(':') ? t.split(':').pop() : t, s < 0 ? 3 : s)); if (s < 0) Object.defineProperty(n, '$_ns', { value: u || null }); return n; }
    createTextNode(s) { return new Text(str(s)); } createComment(s) { return new Comment(s); } createDocumentFragment() { return new DocumentFragment(); } createEvent(t) { return new (({ customevent: CustomEvent, mouseevent: MouseEvent, mouseevents: MouseEvent, uievents: UIEvent, keyboardevent: KeyboardEvent })[String(t).toLowerCase()] || Event)(''); } createAttribute(n) { return new Attr(null, String(n)); }
    createRange() { return new Range(); } createTreeWalker(r, w, f) { return new TreeWalker(r, w, f); } createNodeIterator(...a) { return new NodeIterator(...a); }
    importNode(n, d) { return n.cloneNode(d); } adoptNode(n) { n.remove && n.remove(); return n; }
    getElementById(i) { return wrap(N.byid(String(i))); } getElementsByName(n) { const q = `[name="${String(n).replace(/["\\]/g, '\\$&')}"]`; return live(() => [...this.querySelectorAll(q)], NodeList); }
    get cookie() { return N.cookie(); } set cookie(v) { N.setcookie(String(v)); } get URL() { return N.url(); } get documentURI() { return N.url(); } get baseURI() { return N.base(); } get domain() { return location.hostname; } set domain(v) {} get referrer() { return N.came(); } get location() { return location; } set location(v) { location.href = v; }
    get readyState() { return state; } get hidden() { return false; } get visibilityState() { return 'visible'; } get characterSet() { return 'UTF-8'; } get charset() { return 'UTF-8'; } get compatMode() { return this.doctype, this.$_q ? 'BackCompat' : 'CSS1Compat'; } get contentType() { return 'text/html'; } get defaultView() { return window; } get doctype() { if (this.$_dt === undefined) { const [q, ...k] = N.kind_of_page(); this.$_q = q; this.$_dt = k.length ? new DocumentType(KEY, k) : null; } return this.$_dt; } get implementation() { return { createHTMLDocument: (t) => { const d = side('', false); if (t !== undefined) d.title = t; return d; }, createDocument: (ns, q) => side(q ? `<${q}></${q}>` : '', true), createDocumentType: (...n) => new DocumentType(KEY, n), hasFeature: () => true }; }
    get activeElement() { return this.$_a && this.$_a.isConnected ? (roots.size ? aim(this.$_a, this) : this.$_a) : this.body; } hasFocus() { return true; } get currentScript() { return cur; } get styleSheets() { return sheetList([...this.querySelectorAll('style,link[rel~=stylesheet]')].map((e) => e.sheet).filter(Boolean)); } get fonts() { return { ready: Promise.resolve(), load: () => Promise.resolve([]), check: () => true, addEventListener() {}, forEach() {} }; }
    // `document.all` hep bir nesnedir: Google'ın denetleyicisi boş değeri `değer !== document.all` diye ayırır
    get timeline() { return this.$_tl ||= Object.defineProperty({}, 'currentTime', { get: () => performance.now(), enumerable: true }); } getAnimations() { return [...moving]; }
    get all() { return every(this, '*'); } get forms() { return every(this, 'form'); } get images() { return every(this, 'img'); } get links() { return every(this, 'a[href],area[href]'); } get scripts() { return every(this, 'script'); } get anchors() { return every(this, 'a[name]'); } get embeds() { return every(this, 'embed'); } get plugins() { return every(this, 'embed'); } get applets() { return live(() => []); }
    write(...a) { scribe(this, a.join('')); } writeln(...a) { this.write(...a, '\n'); } open() { return this; } close() {}
    execCommand() { return false; } queryCommandSupported() { return false; } elementFromPoint(x, y) { const e = wrap(N.at(x, y)); return e && roots.size ? aim(e, this) : e; } elementsFromPoint(x, y) { const e = this.elementFromPoint(x, y); return e ? [e] : []; } getSelection() { return window.getSelection(); } exitFullscreen() { return Promise.resolve(); } startViewTransition(f) { f && f(); return { ready: Promise.resolve(), finished: Promise.resolve(), updateCallbackDone: Promise.resolve() }; }
  }
  // Canlandırmaların ara kareleri çizilmez; süresi dolunca sayfa haberini alır, istediyse son hâli öğede kalır
  const moving = new Set();
  class KeyframeEffect {
    constructor(t, k, o) { this.target = t; this.pseudoElement = null; this.composite = 'replace'; Object.defineProperties(this, { $k: { value: k, writable: true }, $o: { value: typeof o === 'number' ? { duration: o } : { ...(o || {}) } } }); }
    getTiming() { return { delay: 0, endDelay: 0, duration: 'auto', iterations: 1, iterationStart: 0, direction: 'normal', easing: 'linear', fill: 'auto', ...this.$o }; } updateTiming(o) { Object.assign(this.$o, o); }
    getComputedTiming() { const t = this.getTiming(), d = +t.duration || 0, a = d ? d * t.iterations : 0, now = this.$a && this.$a.currentTime; let p = null, i = null; if (now != null) { const l = now - t.delay, before = l < 0, after = l >= a; if (!(before && !/backwards|both/.test(t.fill)) && !(after && !/forwards|both/.test(t.fill))) { const x = before ? 0 : after ? t.iterations : l / d; i = after && x % 1 === 0 && x > 0 ? x - 1 : Math.floor(x); p = x - i; if (t.direction === 'reverse' || t.direction === 'alternate' && i % 2 || t.direction === 'alternate-reverse' && !(i % 2)) p = 1 - p; } } return { ...t, duration: d, activeDuration: a, endTime: Math.max(0, t.delay + a + t.endDelay), progress: p, currentIteration: i, localTime: now ?? null }; }
    getKeyframes() { const k = this.$k; if (!k) return []; if (typeof k[Symbol.iterator] === 'function') return [...k].map((f) => ({ ...f })); const l = []; for (const [p, v] of Object.entries(k)) (Array.isArray(v) ? v : [v]).forEach((x, i) => { (l[i] ||= {})[p] = x; }); return l; } setKeyframes(k) { this.$k = k; }
    // Karelerin CSS'teki yazılışı; her özelliğin değerleri kendi içinde eşit aralıklıdır
    $css() {
      const k = this.$k || {}, l = [], name = (p) => p === 'cssFloat' ? 'float' : p === 'cssOffset' ? 'offset' : p.startsWith('--') ? p : p.replace(/^(webkit|moz|ms)(?=[A-Z])/, '-$1').replace(/[A-Z]/g, (c) => '-' + c.toLowerCase()), put = (at, body, e) => { if (!/[{}]/.test(body + (e || ''))) l.push(`${+(at * 100).toFixed(4)}%{${body}${e && e !== 'linear' ? `;animation-timing-function:${e}` : ''}}`); };
      if (typeof k[Symbol.iterator] === 'function') {
        const f = [...k].filter((x) => x && typeof x === 'object'), at = f.map((x) => x.offset == null ? null : +x.offset), n = f.length - 1; if (n >= 0) { at[n] ??= 1; if (n) at[0] ??= 0; }
        for (let i = 1; i < n; i++) if (at[i] == null) { let j = i; while (at[j] == null) j++; const a = at[i - 1], d = (at[j] - a) / (j - i + 1); for (let q = i; q < j; q++) at[q] = a + d * (q - i + 1); }
        f.forEach((x, i) => put(at[i], Object.entries(x).filter(([p, v]) => !['offset', 'easing', 'composite', 'computedOffset'].includes(p) && v != null).map(([p, v]) => `${name(p)}:${v}`).join(';'), x.easing));
      } else for (const [p, v] of Object.entries(k)) if (!['offset', 'easing', 'composite'].includes(p)) { const f = Array.isArray(v) ? v : [v], e = [].concat(k.easing || []), o = [].concat(k.offset ?? []); f.forEach((x, i) => put(o[i] ?? (f.length > 1 ? i / (f.length - 1) : 1), `${name(p)}:${x}`, e.length ? e[i % e.length] : '')); }
      return l.join('');
    }
    $last() { const o = {}, k = this.$k || {}; if (typeof k[Symbol.iterator] === 'function') Object.assign(o, [...k].pop()); else for (const [p, v] of Object.entries(k)) o[p] = Array.isArray(v) ? v[v.length - 1] : v; for (const p of ['offset', 'easing', 'composite', 'computedOffset']) delete o[p]; return o; }
  }
  let movers = FIRST_NO;
  class Animation extends EventTarget {
    constructor(e = null, t) { super(); Object.assign(this, { effect: e, timeline: t === undefined ? document.timeline : t, id: '', playState: 'idle', pending: false, replaceState: 'active', onfinish: null, oncancel: null, onremove: null }); Object.defineProperties(this, { $i: { value: ++movers }, $r: { value: 1, writable: true }, $z: { value: 0, writable: true }, $c: { value: null, writable: true } }); if (e) Object.defineProperty(e, '$a', { value: this, configurable: true }); this.$new(); }
    $new() { this.finished = new Promise((y, n) => { Object.defineProperties(this, { $y: { value: y, configurable: true }, $n: { value: n, configurable: true } }); }); this.finished.catch(() => {}); this.ready = Promise.resolve(this); }
    $end() { return this.effect ? this.effect.getComputedTiming().endTime : 0; }
    get currentTime() { return this.playState === 'running' ? this.$c + (performance.now() - this.$z) * this.$r : this.$c; }
    set currentTime(v) { if (v == null) return; this.$c = +v; this.$z = performance.now(); if (this.playState === 'idle') this.playState = 'paused'; if (this.playState === 'finished') { this.$new(); this.playState = 'running'; } this.$go(); }
    get startTime() { return this.playState === 'running' ? this.$z - this.$c / (this.$r || 1) : null; } set startTime(v) { if (v != null) this.currentTime = (performance.now() - v) * this.$r; }
    get playbackRate() { return this.$r; } set playbackRate(r) { this.$c = this.currentTime; this.$z = performance.now(); this.$r = +r; if (this.playState === 'running') this.$go(); }
    // Çizimi motora bırakır, bitişini bekler
    $go() {
      clear(this.$t); const e = this.effect, run = this.playState === 'running', now = this.$c; if (run) moving.add(this);
      if (e && e.target && e.target.$kz != null && !e.pseudoElement) { const t = e.getTiming(), r = Math.abs(this.$r) || 1, d = +t.duration || 0, back = this.$r < 0, turn = { normal: 'reverse', reverse: 'normal', alternate: 'alternate-reverse', 'alternate-reverse': 'alternate' }; N.move(this.$i, e.target.$kz, e.$css(), d / r / 1000, (back ? t.endDelay : t.delay) / r / 1000, t.iterations === Infinity ? -1 : t.iterations, (back ? this.$end() - now : now) / r / 1000, String(back ? turn[t.direction] : t.direction), String(t.fill === 'auto' ? 'none' : t.fill), String(t.easing), !run || !this.$r); }
      if (run && this.$r) { const left = (this.$r > 0 ? this.$end() - now : now) / Math.abs(this.$r); if (isFinite(left)) this.$t = setTimeout(() => this.finish(), Math.max(0, left)); }
    }
    $off() { const e = this.effect; if (e && e.target && e.target.$kz != null) N.unmove(this.$i, e.target.$kz); }
    play() { if (this.playState === 'running') return; if (this.playState === 'finished') this.$new(); const end = this.$end(), c = this.$c; this.$c = c == null || this.$r > 0 && c >= end || this.$r < 0 && c <= 0 ? this.$r < 0 ? end : 0 : c; this.$z = performance.now(); this.playState = 'running'; this.$go(); }
    pause() { if (this.playState === 'paused') return; this.$c = this.currentTime ?? 0; this.playState = 'paused'; this.$go(); }
    reverse() { this.$c = this.currentTime; this.$r = -this.$r; this.playState = 'idle'; this.play(); } updatePlaybackRate(r) { this.playbackRate = r; } persist() {}
    commitStyles() { const e = this.effect; if (e && e.target) for (const [k, v] of Object.entries(e.$last())) e.target.style[k] = v; }
    finish() { clear(this.$t); if (this.playState === 'finished') return; this.$c = this.$r < 0 ? 0 : this.$end(); this.playState = 'finished'; moving.delete(this); const f = this.effect && this.effect.$o.fill; if (this.$r > 0 ? /forwards|both/.test(f) : /backwards|both/.test(f)) this.$go(); else this.$off(); this.$y(this); Promise.resolve().then(() => dispatch(this, new Event('finish'))); }
    cancel() { clear(this.$t); moving.delete(this); if (this.playState === 'idle') return; this.playState = 'idle'; this.$c = null; this.$off(); this.$n(new DOMException('Canlandırma iptal edildi', 'AbortError')); this.$new(); dispatch(this, new Event('cancel')); }
  }
  const every = (d, q) => { d.$_ev ||= new Map(); if (!d.$_ev.has(q)) d.$_ev.set(q, live(() => [...d.querySelectorAll(q)])); return d.$_ev.get(q); };
  // Sayfada görünmeyen ikinci belge (DOMParser, createHTMLDocument)
  class SideDocument extends DocumentFragment { }
  for (const k of ['createElement', 'createElementNS', 'createTextNode', 'createComment', 'createDocumentFragment', 'createEvent', 'createAttribute', 'createRange', 'createTreeWalker', 'createNodeIterator', 'importNode', 'adoptNode', 'getElementsByName', 'write', 'writeln', 'open', 'close', 'hasFocus', 'execCommand']) SideDocument.prototype[k] = Document.prototype[k];
  Object.defineProperties(SideDocument.prototype, { nodeType: { get: () => 9 }, nodeName: { get: () => '#document' }, readyState: { get: () => 'complete' }, defaultView: { get: () => null }, cookie: { get: () => '', set() {} }, implementation: { get: () => document.implementation }, ownerDocument: { get: () => null }, location: { get: () => null }, URL: { get: () => location.href }, styleSheets: { get: () => sheetList([]) }, doctype: { get() { return this.$_dt ?? null; } }, compatMode: { get() { return this.$_q ? 'BackCompat' : 'CSS1Compat'; } }, contentType: { get() { return this.$_x ? 'application/xml' : 'text/html'; } }, characterSet: { get: () => 'UTF-8' } });
  for (const k of ['title', 'forms', 'images', 'links', 'scripts', 'anchors', 'all']) Object.defineProperty(SideDocument.prototype, k, Object.getOwnPropertyDescriptor(Document.prototype, k));
  for (const k of ['head', 'body']) def(SideDocument.prototype, k, function () { return this.querySelector(k); }); def(SideDocument.prototype, 'documentElement', function () { return this.firstElementChild; });
  SideDocument.prototype.createElement = function (t) { return Document.prototype.createElement.call(this, t, null, KEY); };
  def(SideDocument.prototype, 'title', function () { return (this.querySelector('title')?.textContent || '').trim(); }, function (v) { let t = this.querySelector('title'); if (!t && this.head) this.head.append(t = document.createElement('title')); if (t) t.textContent = str(v); });
  const side = (s, xml) => {
    const d = new SideDocument(); N.fold(d.$kz, d.$kz);
    if (xml) { d.$_x = true; if (!N.read(d.$kz, s.trim(), true)) { while (d.firstChild) d.firstChild.remove(); d.append(d.createElementNS('http://www.mozilla.org/newlayout/xml/parsererror.xml', 'parsererror')); d.firstChild.textContent = 'XML okunamadı'; } return d; }
    const [q, ...k] = list(N.read(d.$kz, s, false)); d.$_q = q; if (k.length) d.$_dt = new DocumentType(KEY, k);
    return d;
  };
  adopt(Document); mix(Document); handlers(Document.prototype); for (const k of ['onvisibilitychange', 'onfullscreenchange', 'onfullscreenerror', 'onfreeze', 'onresume', 'onpointerlockchange', 'onpointerlockerror']) if (!(k in Document.prototype)) Document.prototype[k] = null;
  let state = 'loading', cur = null;
  // document.write: ayrı ayrı yazılan parçalar ("<table>", "<tr>…", "</table>") tek belge gibi okunur.
  // Açık kalan öğelerin yalnızca adları saklanır; yeni parça onların içinde ayrıştırılıp sayfadaki ağaca eklenir
  const TAIL = '\u0001kz', pen = { at: null, html: '', open: [], last: null, body: null };
  // `old`: sayfadaki açık öğe, `rest`: içindeki açık öğeler. `fresh` ilk çocuğunda onları yineler
  const graft = (old, rest, fresh, put) => {
    let l = [...fresh.childNodes]; const end = old ? old.lastChild : pen.last;
    if (rest.length) { const e = rest[0]; if (l[0]) graft(e, rest.slice(1), l[0], (m) => e.append(...m)); l = l.slice(1); }
    else if (l[0]?.nodeType === 3 && end?.nodeType === 3 && end.isConnected) { end.data += l[0].data; l = l.slice(1); }
    if (l.length) put(l);
  };
  const BLOCKS = /^(?:address|article|aside|blockquote|center|details|dialog|dir|div|dl|fieldset|fig(?:caption|ure)|footer|form|h[1-6r]|header|hgroup|main|menu|nav|ol|p|pre|section|summary|table|ul)$/;
  const HEADS = /^(?:script|link|style|meta|title|base|noscript|template)$/;
  const scribe = (doc, h) => {
    if (pen.at !== cur || pen.last && !pen.last.isConnected) { pen.at = cur; pen.html = ''; pen.open = []; pen.last = null; }
    pen.html += h;
    if (/<(?:[a-z/!][^>]*)?$/i.test(pen.html)) return;
    const t = doc.createElement('div'); t.innerHTML = pen.open.map((e) => `<${e.localName}>`).join('') + pen.html + `<!--${TAIL}-->`;
    // Sondaki işaret açık kalan en iç öğeye düşer; yarım kalan betik ve biçim kapanana dek bekler
    let e = t, path = []; while (e.lastChild) { e = e.lastChild; path.push(e); } if (e.nodeType !== 8 || e.data !== TAIL) return;
    path.pop(); e.remove(); pen.html = '';
    // Eski açık öğelerin yeni ağaçtaki yerine sayfadakiler geçer
    const twin = new Map(); { let x = t; for (const o of pen.open) { x = x.firstChild; if (x) twin.set(x, o); } }
    const open = path.map((x) => twin.get(x) || x);
    const put = (m) => {
      const at = pen.last || cur, head = at?.isConnected && doc.head?.contains(at);
      // <head> içinde yazılan ilk gövde öğesi <body>'yi başlatır
      const i = head ? m.findIndex((x) => x.nodeType === 1 ? !HEADS.test(x.localName) : x.nodeType === 3 && x.data.trim()) : -1, a = i < 0 ? m : m.slice(0, i), b = i < 0 ? [] : m.slice(i);
      if (a.length) {
        const p = at?.isConnected && at.parentElement, k = p && p.localName === 'p' ? a.findIndex((x) => BLOCKS.test(x.localName)) : -1;
        // Açık <p> içinde yazılan blok onu kapatır, ardındakiler de dışarı çıkar
        if (k >= 0) { const rest = []; for (let x = at.nextSibling; x; x = x.nextSibling) rest.push(x); if (k) at.after(...a.slice(0, k)); p.after(...a.slice(k), ...rest); }
        else if (at?.isConnected) at.after(...a); else doc.body?.append(...a);
        pen.last = a[a.length - 1]; if (pen.body === at) pen.body = pen.last;
      }
      if (b.length && doc.body) { if (pen.body?.parentNode === doc.body) pen.body.after(...b); else doc.body.prepend(...b); pen.last = pen.body = b[b.length - 1]; }
    };
    N.writes(true, t.$kz); try { graft(null, pen.open, t, put); } finally { N.writes(false, -1); }
    pen.open = open;
  };
  const document = new Document(KEY, 0); W.set(0, document);
  const sizeOf = (n) => (n instanceof CharacterData ? n.data.length : n.childNodes.length), indexOf = (n) => { const l = n.parentNode.childNodes; for (let i = 0; i < l.length; i++) if (l[i] === n) return i; return -1; };
  // İki sınır noktasının belgedeki sırası: -1, 0, 1
  const order = (a, i, b, j) => { if (a === b) return Math.sign(i - j); const inner = (x, y) => { while (x && x.parentNode !== y) x = x.parentNode; return x; }; let c = inner(a, b); if (c) return indexOf(c) < j ? -1 : 1; c = inner(b, a); if (c) return indexOf(c) < i ? 1 : -1; return N.before(a.$kz, b.$kz) ? -1 : 1; };
  class Range {
    constructor() { Object.defineProperties(this, { $s: { value: [document, 0], writable: true }, $e: { value: [document, 0], writable: true } }); }
    get startContainer() { return this.$s[0]; } get startOffset() { return this.$s[1]; } get endContainer() { return this.$e[0]; } get endOffset() { return this.$e[1]; } get collapsed() { return this.$s[0] === this.$e[0] && this.$s[1] === this.$e[1]; }
    get commonAncestorContainer() { let n = this.$s[0]; while (n.parentNode && !n.contains(this.$e[0])) n = n.parentNode; return n; }
    setStart(n, i) { this.$s = [n, i]; if (n.getRootNode() !== this.$e[0].getRootNode() || order(n, i, ...this.$e) > 0) this.$e = [n, i]; } setEnd(n, i) { this.$e = [n, i]; if (n.getRootNode() !== this.$s[0].getRootNode() || order(...this.$s, n, i) > 0) this.$s = [n, i]; }
    setStartBefore(n) { this.setStart(n.parentNode, indexOf(n)); } setStartAfter(n) { this.setStart(n.parentNode, indexOf(n) + 1); } setEndBefore(n) { this.setEnd(n.parentNode, indexOf(n)); } setEndAfter(n) { this.setEnd(n.parentNode, indexOf(n) + 1); }
    selectNode(n) { const i = indexOf(n); this.$s = [n.parentNode, i]; this.$e = [n.parentNode, i + 1]; } selectNodeContents(n) { this.$s = [n, 0]; this.$e = [n, sizeOf(n)]; } collapse(first) { if (first) this.$e = [...this.$s]; else this.$s = [...this.$e]; }
    cloneRange() { const r = new Range(); r.$s = [...this.$s]; r.$e = [...this.$e]; return r; } detach() {}
    compareBoundaryPoints(how, r) { const [a, b] = [[this.$s, r.$s], [this.$e, r.$s], [this.$e, r.$e], [this.$s, r.$e]][how]; return order(...a, ...b); } comparePoint(n, i) { return order(n, i, ...this.$s) < 0 ? -1 : order(n, i, ...this.$e) > 0 ? 1 : 0; } isPointInRange(n, i) { return this.comparePoint(n, i) === 0; }
    intersectsNode(n) { const p = n.parentNode; if (!p) return true; const i = indexOf(n); return order(p, i, ...this.$e) < 0 && order(p, i + 1, ...this.$s) > 0; }
    // Aralıktaki düğümler: [düğüm, bütünüyle içinde mi, yazıda ilk ve son harf, içindekiler]
    $list(n = this.commonAncestorContainer) {
      const cut = (c) => [c, false, c === this.$s[0] ? this.$s[1] : 0, c === this.$e[0] ? this.$e[1] : c.data.length];
      if (n instanceof CharacterData) return this.collapsed ? [] : [cut(n)];
      return [...n.childNodes].filter((c) => this.intersectsNode(c)).map((c) => { const i = indexOf(c); return order(n, i, ...this.$s) >= 0 && order(n, i + 1, ...this.$e) <= 0 ? [c, true] : c instanceof CharacterData ? cut(c) : [c, false, 0, 0, this.$list(c)]; });
    }
    $take(move, keep) {
      const f = document.createDocumentFragment(), go = (l, into) => { for (const [c, whole, a, b, l2] of l) {
        if (whole) { if (keep) into.appendChild(move ? c : c.cloneNode(true)); else c.remove(); continue; }
        const d = keep ? c.cloneNode(false) : null; if (l2) go(l2, d); else { const t = c.data; if (keep) d.data = t.slice(a, b); if (move) c.data = t.slice(0, a) + t.slice(b); } if (keep) into.appendChild(d); } };
      go(this.collapsed ? [] : this.$list(), f); if (move) this.collapse(true); return f;
    }
    deleteContents() { this.$take(true, false); } extractContents() { return this.$take(true, true); } cloneContents() { return this.$take(false, true); } toString() { return this.$take(false, true).textContent; }
    insertNode(n) { let [a, i] = this.$s; const was = this.collapsed; if (a instanceof CharacterData) { const t = a.splitText(i); a.parentNode.insertBefore(n, t); if (this.$e[0] === a) this.$e = [t, Math.max(0, this.$e[1] - i)]; } else a.insertBefore(n, a.childNodes[i] || null); if (was && n.parentNode) this.$e = [n.parentNode, indexOf(n) + 1]; }
    surroundContents(n) { const f = this.extractContents(); n.textContent = ''; this.insertNode(n); n.appendChild(f); this.selectNode(n); }
    getClientRects() { const o = [], go = (l) => { for (const [c, whole, , , l2] of l) { if (l2) { go(l2); continue; } const e = c instanceof Element ? c : c.parentElement; if (e) for (const r of e.getClientRects()) o.push(r); } }; go(this.$list()); return rectList(o); }
    getBoundingClientRect() { const l = [...this.getClientRects()]; if (!l.length) return new DOMRect(); const x = Math.min(...l.map((r) => r.left)), y = Math.min(...l.map((r) => r.top)); return new DOMRect(x, y, Math.max(...l.map((r) => r.right)) - x, Math.max(...l.map((r) => r.bottom)) - y); }
    createContextualFragment(h) { const f = document.createDocumentFragment(), c = this.startContainer; f.append(...shell(c instanceof Element ? c : c?.parentNode, h)); N.writes(true, f.$kz); N.writes(false, -1); return f; }
  }
  Object.entries({ START_TO_START: 0, START_TO_END: 1, END_TO_END: 2, END_TO_START: 3 }).forEach(([k, v]) => { Range[k] = Range.prototype[k] = v; });

  // ---- adres ----
  class URLSearchParams {
    constructor(i = '') { this.$_p = []; if (typeof i === 'string') i.replace(/^\?/, '').split('&').filter(Boolean).forEach((x) => { const k = x.indexOf('='); this.$_p.push([dec(k < 0 ? x : x.slice(0, k)), dec(k < 0 ? '' : x.slice(k + 1))]); }); else if (i && i[Symbol.iterator]) for (const [k, v] of i) this.$_p.push([String(k), String(v)]); else for (const k in i) this.$_p.push([k, String(i[k])]); }
    $_w() { this.$_u && this.$_u(this.toString()); } get(k) { const x = this.$_p.find((p) => p[0] === String(k)); return x ? x[1] : null; } getAll(k) { return this.$_p.filter((p) => p[0] === String(k)).map((p) => p[1]); } has(k) { return this.$_p.some((p) => p[0] === String(k)); }
    set(k, v) { const i = this.$_p.findIndex((p) => p[0] === String(k)); if (i < 0) this.$_p.push([String(k), String(v)]); else { this.$_p[i][1] = String(v); this.$_p = this.$_p.filter((p, j) => j <= i || p[0] !== String(k)); } this.$_w(); } append(k, v) { this.$_p.push([String(k), String(v)]); this.$_w(); } delete(k) { this.$_p = this.$_p.filter((p) => p[0] !== String(k)); this.$_w(); } sort() { this.$_p.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0)); this.$_w(); }
    toString() { return this.$_p.map(([k, v]) => enc(k) + '=' + enc(v)).join('&'); } forEach(f, t) { this.$_p.forEach(([k, v]) => f.call(t, v, k, this)); } entries() { return this.$_p.map((p) => [...p])[Symbol.iterator](); } keys() { return this.$_p.map((p) => p[0])[Symbol.iterator](); } values() { return this.$_p.map((p) => p[1])[Symbol.iterator](); } [Symbol.iterator]() { return this.entries(); } get size() { return this.$_p.length; }
  }
  const dec = (s) => { try { return decodeURIComponent(s.replace(/\+/g, ' ')); } catch { return s; } }, enc = (s) => encodeURIComponent(s).replace(/%20/g, '+').replace(/[!'()~]/g, (c) => '%' + c.charCodeAt(0).toString(16).toUpperCase());
  const PARTS = ['href', 'protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash', 'origin'];
  class URL {
    constructor(u, b) { const p = N.parse(str(u), b === undefined ? '' : str(b)); if (!p) throw new TypeError(`Geçersiz adres: ${u}`); this.$_v = p; }
    get searchParams() { if (!this.$_q) { this.$_q = new URLSearchParams(this.search); this.$_q.$_u = (s) => { this.$_v = N.parse(this.$_v[0].replace(/[?#].*$/, '') + (s ? '?' + s : '') + this.hash, '') || this.$_v; }; } return this.$_q; }
    get username() { return ''; } get password() { return ''; } toString() { return this.$_v[0]; } toJSON() { return this.$_v[0]; }
    static canParse(u, b) { return !!N.parse(str(u), b === undefined ? '' : str(b)); } static parse(u, b) { try { return new URL(u, b); } catch { return null; } } static createObjectURL(o) { const u = `blob:${location.origin}/${crypto.randomUUID()}`; if (o instanceof Blob && o.size < 1 << 25) N.hold(u, o.type, o.$_b); return u; } static revokeObjectURL(u) { N.revoke(str(u)); }
  }
  const setPart = (v, k, x) => { const [, pr, , hn, po, pa, se, ha] = v, o = { protocol: pr, hostname: hn, port: po, pathname: pa, search: se, hash: ha }; x = String(x); if (k === 'href') return N.parse(x, ''); if (k === 'host') { const [a, b] = x.split(':'); o.hostname = a; o.port = b || ''; } else o[k] = x; if (o.search && o.search[0] !== '?') o.search = '?' + o.search; if (o.hash && o.hash[0] !== '#') o.hash = '#' + o.hash; if (!o.protocol.endsWith(':')) o.protocol += ':'; return N.parse(`${o.protocol}//${o.hostname}${o.port ? ':' + o.port : ''}${o.pathname[0] === '/' ? '' : '/'}${o.pathname}${o.search}${o.hash}`, ''); };
  PARTS.forEach((k, i) => def(URL.prototype, k, function () { return this.$_v[i]; }, i === 8 ? undefined : function (x) { this.$_v = setPart(this.$_v, k, x) || this.$_v; this.$_q = null; }));
  // Geliştirirken: sayfa kendini başka yere gönderdiyse hangi kod gönderdi
  const trail = () => { if (N.noisy() > 1) { const e = new Error('iz'); N.log(('yönlendirme ' + N.near(e) + ' ' + String(e.stack).split('\n').slice(1, 9).map((l) => l.trim().slice(0, 90)).join(' < ')).slice(0, 980));
    // Sayfanın kendi içindeki betikse kararın verildiği satırlar da yazılır
    const no = Object.getOwnPropertyNames(globalThis).filter((k) => /^(supports?|has|is)[A-Z]/.test(k)).map((k) => { try { const v = globalThis[k]; return k + '=' + (typeof v === 'function' ? String(v()) : v); } catch (x) { return k + '!' + x; } }); if (no.length) N.log('yönlendirme koşulları ' + no.join(' ').slice(0, 900));
    const at = N.near(e).trim(); if (at.length > 20) for (const s of document.scripts) { const t = s.src ? '' : s.textContent, i = t.indexOf(at.slice(0, 200)); if (i >= 0) { N.log('yönlendirme öncesi ' + t.slice(Math.max(0, i - 800), i).replace(/\s+/g, ' ')); break; } } } };
  const location = { assign(u) { this.href = u; }, replace(u) { trail(); N.go(str(u), true); }, reload() { N.go(N.url(), true); }, toString() { return N.url(); }, ancestorOrigins: [] };
  PARTS.forEach((k, i) => def(location, k, () => (N.parse(N.url(), '') || [])[i] ?? '', i === 8 ? undefined : (x) => { if (k === 'href') { trail(); return N.go(str(x), false); } const v = setPart(N.parse(N.url(), ''), k, x); if (v) N.go(v[0], false); }));
  // Durumlar adrese değil geçmiş kaydına bağlıdır: pushState aynı adresle de yeni kayıt açar, history.back() önce oraya döner
  let hstate = null; const states = new Map(), saveState = (s, u, replace) => { if (!N.push(u === undefined || u === null ? N.url() : new URL(String(u), document.baseURI).href, replace)) throw new DOMException('Başka sitenin adresi yazılamaz', 'SecurityError'); hstate = s === undefined ? null : s; states.set(N.entry()[0], hstate); }, history = { get state() { return hstate; }, get length() { return N.entry()[1]; }, scrollRestoration: 'auto', pushState(s, _, u) { saveState(s, u, false); }, replaceState(s, _, u) { saveState(s, u, true); }, back() { N.back(-1); }, forward() { N.back(1); }, go(n) { n ? N.back(n | 0) : location.reload(); } };

  // ---- zaman ----
  let tn = FIRST_NO; const T = new Map();
  const timer = (f, ms, rep, a) => { const i = ++tn; T.set(i, { f: typeof f === 'function' ? f : () => (0, eval)(String(f)), a, rep }); N.timer(i, Math.max(rep ? 10 : 0, +ms || 0), rep); return i; };
  const setTimeout = (f, ms, ...a) => timer(f, ms, false, a), setInterval = (f, ms, ...a) => timer(f, ms, true, a), clear = (i) => { if (T.delete(i)) N.untimer(i); };
  const raf = (f) => timer(() => f(N.now()), 16, false, []);
  // Sitelerin uyumluluk paketi (core-js) Promise'i kendininkiyle değiştirir ve işlerini queueMicrotask ile sıraya koyar.
  // Burada baştaki `then` kullanılır; sayfanınki kullanılsa ikisi birbirini sonsuza dek çağırırdı
  const queueMicrotask = (f) => { if (typeof f !== 'function') throw new TypeError('queueMicrotask bir işlev ister'); Reflect.apply(first, settled, [() => { try { f(); } catch (e) { report(e); } }]); };

  // ---- ağ ----
  class Headers { constructor(i) { this.$_h = new Map(); if (i) (i instanceof Headers ? [...i] : Array.isArray(i) ? i : Object.entries(i)).forEach(([k, v]) => this.append(k, v)); } get(k) { return this.$_h.get(String(k).toLowerCase()) ?? null; } set(k, v) { k = String(k); v = String(v).trim(); if (!/^[\w!#$%&'*+.^`|~-]+$/.test(k) || /[\0\r\n]/.test(v)) throw new TypeError('Başlık geçersiz'); this.$_h.set(k.toLowerCase(), v); } append(k, v) { const o = this.get(k); this.set(k, o === null ? v : o + ', ' + v); if (String(k).toLowerCase() === 'set-cookie') (this.$_s ||= []).push(String(v).trim()); } getSetCookie() { return this.has('set-cookie') ? this.$_s || [this.get('set-cookie')] : []; } has(k) { return this.$_h.has(String(k).toLowerCase()); } delete(k) { this.$_h.delete(String(k).toLowerCase()); } forEach(f, t) { this.$_h.forEach((v, k) => f.call(t, v, k, this)); } entries() { return this.$_h.entries(); } keys() { return this.$_h.keys(); } values() { return this.$_h.values(); } [Symbol.iterator]() { return this.$_h.entries(); } }
  class FormData { constructor(f, by) { this.$_p = []; if (f) for (const e of f.elements) { if (!e.name || e.disabled || e.type === 'submit' || e.type === 'button' || e.type === 'reset' || e.localName === 'fieldset' || e.localName === 'output') { if (by && e === by) this.$_p.push([e.name, e.value]); continue; } if (e.type === 'file' && e.files) { const l = [...e.files]; for (const x of l.length ? l : [new File([], '', { type: 'application/octet-stream' })]) this.$_p.push([e.name, x]); continue; } if (e instanceof HTMLSelectElement) { for (const o of N.picked(e.$kz).map(wrap)) if (!o.matches(':disabled')) this.$_p.push([e.name, o.value]); continue; } if ((e.type === 'checkbox' || e.type === 'radio') && !e.checked) continue; this.$_p.push([e.name, e.type === 'checkbox' || e.type === 'radio' ? e.getAttribute('value') ?? 'on' : e.value]); } } append(k, v, n) { this.$_p.push([String(k), v instanceof Blob ? v instanceof File && n === undefined ? v : new File([v], n ?? 'blob', { type: v.type, lastModified: v.lastModified }) : String(v)]); } set(k, ...v) { const i = this.$_p.findIndex((p) => p[0] === String(k)); this.delete(k); this.append(k, ...v); if (i >= 0) this.$_p.splice(i, 0, this.$_p.pop()); } get(k) { const x = this.$_p.find((p) => p[0] === k); return x ? x[1] : null; } getAll(k) { return this.$_p.filter((p) => p[0] === k).map((p) => p[1]); } has(k) { return this.$_p.some((p) => p[0] === k); } delete(k) { this.$_p = this.$_p.filter((p) => p[0] !== k); } entries() { return this.$_p[Symbol.iterator](); } forEach(f) { this.$_p.forEach(([k, v]) => f(v, k, this)); } [Symbol.iterator]() { return this.entries(); } keys() { return this.$_p.map((p) => p[0])[Symbol.iterator](); } values() { return this.$_p.map((p) => p[1])[Symbol.iterator](); } }
  class Blob {
    constructor(p = [], o = {}) {
      const all = [...p].map((x) => (x instanceof Blob ? x.$_b : x instanceof ArrayBuffer ? new Uint8Array(x) : ArrayBuffer.isView(x) ? new Uint8Array(x.buffer, x.byteOffset, x.byteLength) : new TextEncoder().encode(String(x))));
      const b = all.length === 1 ? all[0].slice() : new Uint8Array(all.reduce((n, x) => n + x.length, 0)); if (all.length > 1) { let i = 0; for (const x of all) { b.set(x, i); i += x.length; } }
      Object.defineProperty(this, '$_b', { value: b }); this.type = String(o.type || '').toLowerCase(); this.size = b.length;
    }
    get $_t() { return new TextDecoder().decode(this.$_b); } text() { return Promise.resolve(this.$_t); } arrayBuffer() { return Promise.resolve(this.$_b.slice().buffer); } bytes() { return Promise.resolve(this.$_b.slice()); } slice(a, b, t) { return new Blob([this.$_b.slice(a, b)], { type: t || '' }); }
  }
  class File extends Blob { constructor(p, n, o = {}) { super(p, o); this.name = String(n); this.lastModified = o.lastModified ?? Date.now(); this.webkitRelativePath = ''; } }
  class FileReader extends EventTarget {
    constructor() { super(); this.readyState = 0; this.result = this.error = null; }
    $read(f) {
      if (this.readyState === 1) throw new DOMException('Okuma sürüyor', 'InvalidStateError');
      const turn = this.$_n = {}, say = (t, n) => dispatch(this, new ProgressEvent(t, { lengthComputable: true, loaded: n, total: n })); this.readyState = 1; this.result = null;
      setTimeout(() => { if (this.$_n !== turn) return; say('loadstart', 0); let r, bad = null; try { r = f(); } catch (e) { bad = e; } if (this.$_n !== turn) return; this.readyState = 2; const n = r?.byteLength ?? r?.length ?? 0; if (bad) { this.error = new DOMException('Dosya okunamadı', 'NotReadableError'); say('error', 0); } else { this.result = r; say('progress', n); say('load', n); } if (this.readyState !== 1) say('loadend', n); }, 0);
    }
    readAsText(b) { this.$read(() => b.$_t); } readAsArrayBuffer(b) { this.$read(() => b.$_b.slice().buffer); }
    readAsBinaryString(b) { this.$read(() => { let s = ''; for (const x of b.$_b) s += String.fromCharCode(x); return s; }); }
    readAsDataURL(b) { this.$read(() => { let s = ''; for (const x of b.$_b) s += String.fromCharCode(x); return `data:${b.type || 'application/octet-stream'};base64,${btoa(s)}`; }); }
    abort() { if (this.readyState !== 1) return; this.$_n = null; this.readyState = 2; this.result = null; dispatch(this, new ProgressEvent('abort')); dispatch(this, new ProgressEvent('loadend')); }
  }
  for (const k of ['loadstart', 'progress', 'load', 'abort', 'error', 'loadend']) FileReader.prototype['on' + k] = null;
  Object.assign(FileReader, { EMPTY: 0, LOADING: 1, DONE: 2 });
  let fn = FIRST_NO; const F = new Map();
  const net = (method, url, headers, body, done) => { const i = ++fn; F.set(i, done); let ct = headers.get('content-type'); if (body instanceof URLSearchParams || body instanceof FormData) { ct ||= 'application/x-www-form-urlencoded'; body = new URLSearchParams([...body]).toString(); } else if (body instanceof Blob) body = body.$_t; else if (body !== null && body !== undefined) { body = String(body); ct ||= 'text/plain;charset=UTF-8'; } const h = []; headers.forEach((v, k) => { if (k !== 'content-type') h.push(k + ': ' + v); }); N.fetch(i, String(method).toUpperCase(), String(url), h.join('\n'), ct || '', body === null || body === undefined ? null : body); return i; };
  class Request { constructor(u, o = {}) { const r = u instanceof Request ? u : null; this.url = r ? r.url : new URL(String(u), document.baseURI).href; this.method = (o.method || r?.method || 'GET').toUpperCase(); this.headers = new Headers(o.headers || r?.headers); this.body = o.body ?? r?.body ?? null; this.signal = o.signal || r?.signal || null; this.credentials = 'same-origin'; } clone() { return new Request(this); } }
  class Response { constructor(b = '', o = {}) { this.$_b = b === null ? '' : String(b); this.status = o.status ?? 200; this.statusText = o.statusText || ''; this.headers = new Headers(o.headers); this.ok = this.status >= 200 && this.status < 300; this.url = o.url || ''; this.redirected = false; this.type = 'basic'; this.bodyUsed = false; this.body = null; } text() { this.bodyUsed = true; return Promise.resolve(this.$_b); } json() { return this.text().then((t) => JSON.parse(t)); } blob() { return this.text().then((t) => new Blob([t], { type: this.headers.get('content-type') || '' })); } arrayBuffer() { return this.text().then((t) => new TextEncoder().encode(t).buffer); } clone() { return new Response(this.$_b, this); } static json(v) { return new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } }); } static error() { return new Response('', { status: 0 }); } }
  const heads = (s) => s.split('\n').filter(Boolean).map((l) => { const i = l.indexOf(': '); return [l.slice(0, i), l.slice(i + 2)]; });
  const fetch = (u, o) => new Promise((ok, no) => { const r = new Request(u, o); if (r.signal?.aborted) return no(new DOMException('İptal', 'AbortError')); r.signal?.addEventListener('abort', () => no(new DOMException('İptal', 'AbortError'))); net(r.method, r.url, r.headers, r.body, (st, url, h, b) => (st ? ok(new Response(b, { status: st, headers: heads(h), url })) : no(new TypeError('Ağ hatası: ' + b)))); });
  class XMLHttpRequest extends EventTarget {
    constructor() { super(); this.readyState = 0; this.status = 0; this.statusText = this.responseText = this.responseURL = ''; this.responseType = ''; this.timeout = 0; this.withCredentials = false; this.upload = new EventTarget(); this.$_h = new Headers(); }
    open(m, u) { this.$_m = m; this.$_u = new URL(str(u), document.baseURI).href; this.$_s(1); } setRequestHeader(k, v) { this.$_h.append(k, v); } getResponseHeader(k) { return this.$_r?.get(k) ?? null; } getAllResponseHeaders() { return this.$_r ? [...this.$_r].map(([k, v]) => `${k}: ${v}`).join('\r\n') : ''; } overrideMimeType() {} abort() { this.$_x = true; }
    $_s(n) { this.readyState = n; dispatch(this, new Event('readystatechange')); }
    send(b) { net(this.$_m, this.$_u, this.$_h, b, (st, url, h, t) => { if (this.$_x) return; this.status = st; this.$_r = new Headers(heads(h)); if (st) { this.responseText = t; this.responseURL = url; } this.$_s(2); this.$_s(3); this.$_s(4); const p = { loaded: t.length, total: t.length }; dispatch(this, new ProgressEvent(st ? 'load' : 'error', p)); dispatch(this, new ProgressEvent('loadend', p)); }); }
    get response() { if (this.responseType === 'json') { try { return JSON.parse(this.responseText); } catch { return null; } } return this.responseText; } get responseXML() { return null; }
  }
  EVS.concat('loadend', 'loadstart', 'progress', 'timeout', 'abort').forEach((t) => { if (!('on' + t in XMLHttpRequest.prototype)) XMLHttpRequest.prototype['on' + t] = null; });

  // ---- çeşitli ----
  class DOMException extends Error { constructor(m, n = 'Error') { super(m); Object.defineProperty(this, 'name', { value: n }); this.code = { IndexSizeError: 1, HierarchyRequestError: 3, WrongDocumentError: 4, InvalidCharacterError: 5, NoModificationAllowedError: 7, NotFoundError: 8, NotSupportedError: 9, InUseAttributeError: 10, InvalidStateError: 11, SyntaxError: 12, InvalidModificationError: 13, NamespaceError: 14, InvalidAccessError: 15, TypeMismatchError: 17, SecurityError: 18, NetworkError: 19, AbortError: 20, URLMismatchError: 21, QuotaExceededError: 22, TimeoutError: 23, InvalidNodeTypeError: 24, DataCloneError: 25 }[n] || 0; } }
  // Kayıtların tek sahibi sayfanın dünyasıdır; eklenti onları oradan okur ve yazar
  const STORES = [], lent2 = (w) => ({ get: (k) => ask('store', w, 'get', String(k)) ?? undefined, has: (k) => ask('store', w, 'has', String(k)), set: (k, v) => ask('store', w, 'set', k, v), delete: (k) => ask('store', w, 'delete', k), clear: () => ask('store', w, 'clear'), get size() { return ask('store', w, 'size'); }, keys: () => JSON.parse(ask('store', w, 'keys') || '[]') });
  const stored = (w, op, k, v) => { const m = STORES[+w]; if (op === 'keys') return JSON.stringify([...m.keys()]); if (op === 'size') return m.size; const r = m[op](k, v); if (op === 'set') N.keep(w, k, v); if (op === 'delete' || op === 'clear') N.keep(w, k ?? '', null); return typeof r === 'object' ? undefined : r; };
  const storage = (w) => { const m = PART ? lent2(w) : new Map(); if (!PART) { STORES[+w] = m; const l = N.seed(w); for (let i = 0; i < l.length; i += 2) m.set(l[i], l[i + 1]); } return new Proxy({ getItem: (k) => m.get(String(k)) ?? null, setItem: (k, v) => { k = String(k); v = String(v); if (m.size > 2000 || v.length > 2e6) throw new DOMException('Yer kalmadı', 'QuotaExceededError'); m.set(k, v); if (!PART) N.keep(w, k, v); }, removeItem: (k) => { m.delete(String(k)); if (!PART) N.keep(w, String(k), null); }, clear: () => { m.clear(); if (!PART) N.keep(w, '', null); }, key: (i) => [...m.keys()][i] ?? null }, { get: (t, k) => (k === 'length' ? m.size : k in t ? t[k] : m.get(k)), set: (t, k, v) => { t.setItem(k, v); return true; }, deleteProperty: (t, k) => { t.removeItem(k); return true; }, has: (t, k) => k in t || m.has(k), ownKeys: () => [...m.keys()], getOwnPropertyDescriptor: (t, k) => (m.has(k) ? { enumerable: true, configurable: true, value: m.get(k) } : undefined) }); };
  let gazing = false; // öteki dünyalara değişiklikleri izlediğimiz söylendi mi
  class MutationObserver {
    constructor(f) { if (typeof f !== 'function') throw new TypeError("Failed to construct 'MutationObserver': parameter 1 is not of type 'Function'."); for (const [k, v] of [['$_f', f], ['$_t', []], ['$_q', []]]) Object.defineProperty(this, k, { value: v, writable: true }); }
    observe(n, o) {
      if (!(n instanceof Node)) throw new TypeError("Failed to execute 'observe' on 'MutationObserver': parameter 1 is not of type 'Node'.");
      const c = { ...o }; for (const k in o) c[k] = o[k];
      if (c.attributeFilter) c.attributeFilter = [...c.attributeFilter].map(String);
      if (c.attributes === undefined && (c.attributeOldValue !== undefined || c.attributeFilter)) c.attributes = true;
      if (c.characterData === undefined && c.characterDataOldValue !== undefined) c.characterData = true;
      if (!c.childList && !c.attributes && !c.characterData) throw new TypeError("Failed to execute 'observe' on 'MutationObserver': The options object must set at least one of 'attributes', 'characterData', or 'childList' to true.");
      const t = this.$_t.find((x) => x[0] === n); if (t) t[1] = c; else this.$_t.push([n, c]); obs.add(this); if (crowd && !gazing) { gazing = true; cast('gaze'); }
    }
    disconnect() { this.$_t = []; this.$_q = []; obs.delete(this); } takeRecords() { const q = this.$_q; this.$_q = []; return q; }
  }
  // Görünürlük gözcüsü: kaydırınca, boyut değişince ve belge yenilenince ölçer
  const eyes = new Set(); let looking = false;
  const looks = () => { if (looking || !eyes.size) return; looking = true; setTimeout(() => { looking = false; for (const e of [...eyes]) e.$look(); }, 30); };
  class IntersectionObserver {
    constructor(f, o = {}) { o = o || {}; this.$_f = f; this.root = o.root || null; this.rootMargin = o.rootMargin || '0px'; const t = [].concat(o.threshold ?? 0); this.thresholds = t.length ? t.map(Number).sort((a, b) => a - b) : [0]; this.$_t = new Map(); const m = String(this.rootMargin).trim().split(/\s+/), p = (i) => m[i] ?? m[i - 2] ?? m[0]; this.$_m = [p(0), p(1), p(2), p(3) ?? p(1)]; }
    observe(e) { if (!(e instanceof Element) || this.$_t.has(e)) return; this.$_t.set(e, -1); eyes.add(this); N.listen(-1, 'scroll'); N.listen(-1, '$bak'); looks(); }
    unobserve(e) { this.$_t.delete(e); if (!this.$_t.size) eyes.delete(this); } disconnect() { this.$_t.clear(); eyes.delete(this); } takeRecords() { return []; }
    $look() {
      const el = this.root instanceof Element ? this.root : null, b = el ? el.getBoundingClientRect() : new DOMRect(0, 0, innerWidth, innerHeight), g = (i, n) => { const v = parseFloat(this.$_m[i]) || 0; return String(this.$_m[i]).endsWith('%') ? (v * n) / 100 : v; };
      const R = new DOMRect(b.left - g(3, b.width), b.top - g(0, b.height), b.width + g(3, b.width) + g(1, b.width), b.height + g(0, b.height) + g(2, b.height)), out = [];
      for (const [e, was] of this.$_t) {
        const r = e.getBoundingClientRect(), shown = e.isConnected && (r.width > 0 || r.height > 0 || !!N.rect(e.$kz));
        let x0 = Math.max(r.left, R.left), y0 = Math.max(r.top, R.top), x1 = Math.min(r.right, R.right), y1 = Math.min(r.bottom, R.bottom);
        for (let p = e.parentElement; p && p !== el && !top1(p); p = p.parentElement) if (N.roll(p.$kz)) { const q = p.getBoundingClientRect(); y0 = Math.max(y0, q.top - g(0, b.height)); y1 = Math.min(y1, q.bottom + g(2, b.height)); x0 = Math.max(x0, q.left - g(3, b.width)); x1 = Math.min(x1, q.right + g(1, b.width)); }
        const on = shown && x1 >= x0 && y1 >= y0, a = r.width * r.height, k = on ? (a ? Math.min(1, ((x1 - x0) * (y1 - y0)) / a) : 1) : 0;
        const now = on ? 1 + this.thresholds.filter((t) => t > 0 && k >= t - 0.001).length : 0;
        if (now === was) continue;
        this.$_t.set(e, now);
        out.push({ target: e, isIntersecting: on && (k > 0 || !a) && (this.thresholds[0] === 0 || now > 1), intersectionRatio: k, boundingClientRect: r, intersectionRect: on ? new DOMRect(x0, y0, x1 - x0, y1 - y0) : new DOMRect(0, 0, 0, 0), rootBounds: R, time: N.now() });
      }
      if (out.length) try { this.$_f.call(this, out, this); } catch (x) { report(x); }
    }
  }
  class ResizeObserver {
    constructor(f) { this.$_f = f; this.$_t = new Map(); }
    observe(e) { if (!(e instanceof Element) || this.$_t.has(e)) return; this.$_t.set(e, ''); eyes.add(this); N.listen(-1, '$bak'); looks(); }
    unobserve(e) { this.$_t.delete(e); if (!this.$_t.size) eyes.delete(this); } disconnect() { this.$_t.clear(); eyes.delete(this); }
    $look() {
      const out = [];
      for (const [e, was] of this.$_t) {
        const r = { width: wide(e), height: tall(e) }, k = r.width + 'x' + r.height;
        if (k === was || (was === '' && !e.isConnected)) continue;
        this.$_t.set(e, k);
        const c = getComputedStyle(e), n = (p) => parseFloat(c[p]) || 0, l = n('paddingLeft'), t = n('paddingTop'), w = Math.max(0, r.width - l - n('paddingRight') - n('borderLeftWidth') - n('borderRightWidth')), h = Math.max(0, r.height - t - n('paddingBottom') - n('borderTopWidth') - n('borderBottomWidth'));
        out.push({ target: e, contentRect: new DOMRect(l, t, w, h), contentBoxSize: [{ inlineSize: w, blockSize: h }], borderBoxSize: [{ inlineSize: r.width, blockSize: r.height }], devicePixelContentBoxSize: [{ inlineSize: w * devicePixelRatio, blockSize: h * devicePixelRatio }] });
      }
      if (out.length) try { this.$_f.call(this, out, this); } catch (x) { report(x); }
    }
  }
  class PerformanceObserver { observe() {} disconnect() {} static get supportedEntryTypes() { return []; } }
  class AbortSignal extends EventTarget { constructor() { super(); this.aborted = false; this.reason = undefined; } throwIfAborted() { if (this.aborted) throw this.reason; } static timeout(ms) { const c = new AbortController(); setTimeout(() => c.abort(new DOMException('Süre doldu', 'TimeoutError')), ms); return c.signal; } static abort(r) { const c = new AbortController(); c.abort(r); return c.signal; } static any(l) { const c = new AbortController(), all = [...l], end = (s) => { for (const x of all) x.removeEventListener('abort', on); c.abort(s.reason); }, on = (e) => end(e.target); const now = all.find((s) => s.aborted); if (now) c.abort(now.reason); else for (const s of all) s.addEventListener('abort', on); return c.signal; } }
  class AbortController { constructor() { this.signal = new AbortSignal(); } abort(r) { if (this.signal.aborted) return; this.signal.aborted = true; this.signal.reason = r ?? new DOMException('İptal', 'AbortError'); dispatch(this.signal, new Event('abort')); } }
  const waits = new Map();
  const upgrade = (C, i) => { const was = W.get(i); if (was) was.$raw = ''; pending = i; let e; try { e = new C(); } catch (x) { report(x); pending = -1; e = was || new HTMLElement(KEY, i); } W.set(i, e); (C.$_o || []).forEach((a) => { const v = N.attr(i, a); if (v !== null && e.attributeChangedCallback) try { e.attributeChangedCallback(a, null, v, null); } catch (x) { report(x); } }); return e; };
  const customElements = { define(n, C) { if (custom.has(n)) throw new DOMException('Zaten tanımlı', 'NotSupportedError'); custom.set(n, C); C.$_n = n; C.$_o = [...(C.observedAttributes || [])].map((x) => String(x).toLowerCase()); for (const i of [...(N.all(0, n) || []), ...[...roots].filter((r) => r.isConnected).flatMap((r) => N.all(r.$kz, n) || [])]) { const e = W.get(i); if (e) raise(e); born(wrap(i)); } waits.get(n)?.forEach((f) => f(C)); }, get: (n) => custom.get(n), whenDefined: (n) => new Promise((r) => (custom.has(n) ? r(custom.get(n)) : waits.set(n, [...(waits.get(n) || []), r]))), upgrade(r) { for (const e of [r, ...list(N.all(r.$kz, '*'))]) if (e.$raw) raise(e); }, getName: (C) => C.$_n || null };
  const B = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  const btoa = (s) => { s = String(s); let o = ''; for (let i = 0; i < s.length; i += 3) { const [a, b, c] = [s.charCodeAt(i), s.charCodeAt(i + 1), s.charCodeAt(i + 2)]; if (a > 255 || b > 255 || c > 255) throw new DOMException('Latin1 dışı', 'InvalidCharacterError'); o += B[a >> 2] + B[(a & 3) << 4 | b >> 4] + (i + 1 < s.length ? B[(b & 15) << 2 | c >> 6] : '=') + (i + 2 < s.length ? B[c & 63] : '='); } return o; };
  const atob = (s) => { s = String(s).replace(/[\s=]/g, ''); let o = '', a = 0, n = 0; for (const c of s) { const v = B.indexOf(c); if (v < 0) throw new DOMException('Bozuk base64', 'InvalidCharacterError'); a = (a << 6 | v) & 0xffffff; n += 6; if (n >= 8) { n -= 8; o += String.fromCharCode(a >> n & 255); } } return o; };
  class TextEncoder { get encoding() { return 'utf-8'; } encode(s = '') { const u = unescape(encodeURIComponent(String(s))), a = new Uint8Array(u.length); for (let i = 0; i < u.length; i++) a[i] = u.charCodeAt(i); return a; } }
  class TextDecoder { get encoding() { return 'utf-8'; } decode(b) { if (!b) return ''; const a = b instanceof ArrayBuffer ? new Uint8Array(b) : new Uint8Array(b.buffer, b.byteOffset, b.byteLength); let s = ''; for (const x of a) s += String.fromCharCode(x); try { return decodeURIComponent(escape(s)); } catch { return s; } } }
  const clone = (v, m) => {
    if (typeof v === 'function' || typeof v === 'symbol' || v instanceof Node) throw new DOMException('Bu değer kopyalanamaz', 'DataCloneError');
    if (v === null || typeof v !== 'object') return v;
    if (m.has(v)) return m.get(v);
    const keep = (r) => (m.set(v, r), r);
    if (v instanceof Date) return keep(new Date(+v)); if (v instanceof RegExp) return keep(new RegExp(v.source, v.flags)); if (v instanceof ArrayBuffer) return keep(v.slice(0));
    if (ArrayBuffer.isView(v)) return keep(new v.constructor(clone(v.buffer, m), v.byteOffset, v instanceof DataView ? v.byteLength : v.length));
    if (v instanceof Map) { const r = keep(new Map()); for (const [k, x] of v) r.set(clone(k, m), clone(x, m)); return r; }
    if (v instanceof Set) { const r = keep(new Set()); for (const x of v) r.add(clone(x, m)); return r; }
    if (v instanceof Error) { const r = keep(new Error(v.message)); r.name = v.name; r.stack = v.stack; return r; }
    const r = keep(Array.isArray(v) ? new Array(v.length) : {}); for (const k of Object.keys(v)) r[k] = clone(v[k], m); return r;
  };
  const media = (q) => { const m = { media: q, matches: N.media(String(q)), onchange: null, addListener() {}, removeListener() {}, addEventListener() {}, removeEventListener() {}, dispatchEvent: () => true }; return m; };
  let longs; const LONG = () => (longs ||= N.longs().split(' ')); // hesaplanmış biçimde sıralanan adlar
  const computed = (e, p) => { const part = /^::?(before|after)$/i.exec(p ?? ''), lead = part ? `::${part[1].toLowerCase()}/` : '', see = (k) => (dirty.size && settle(), N.look(e.$kz, lead + dash(String(k)))) ?? '';
    return new Proxy({ getPropertyValue: see, getPropertyPriority: () => '', item: (i) => LONG()[i] ?? '', get length() { return LONG().length; } }, { get: (t, k) => (k in t ? t[k] : typeof k !== 'string' ? k === Symbol.iterator ? () => LONG().values() : k === Symbol.toStringTag ? 'CSSStyleDeclaration' : undefined : digits.test(k) ? LONG()[k] : styled(k) ? see(k) : undefined), has: (t, k) => typeof k === 'string' && (k in t || styled(k) > 1) }); };
  const console = {}; ['log', 'info', 'warn', 'error', 'debug', 'trace', 'table', 'dir', 'group', 'groupCollapsed', 'groupEnd', 'time', 'timeEnd', 'timeLog', 'assert', 'count', 'clear'].forEach((k) => { console[k] = (...a) => { try { N.log(a.map((x) => (typeof x === 'object' && x ? (x instanceof Error ? String(x) : '[nesne]') : String(x))).join(' ')); } catch {} }; }); const plainLog = { ...console };
  const navigator = { userAgent: N.agent(), appName: 'Netscape', appVersion: '5.0', appCodeName: 'Mozilla', product: 'Gecko', platform: 'Win32', vendor: '', language: 'tr-TR', languages: ['tr-TR', 'tr', 'en'], onLine: true, cookieEnabled: true, hardwareConcurrency: 4, maxTouchPoints: 0, doNotTrack: '1', globalPrivacyControl: true, plugins: [], mimeTypes: [], webdriver: false, javaEnabled: () => false, sendBeacon: () => true, vibrate: () => false, clipboard: { writeText: (s) => { N.copyText(str(s)); return Promise.resolve(); }, readText: () => Promise.reject(new DOMException('İzin yok', 'NotAllowedError')) }, permissions: { query: () => Promise.resolve({ state: 'denied', addEventListener() {} }) }, geolocation: { getCurrentPosition: (_, e) => e && e({ code: 1, message: 'İzin yok' }), watchPosition: () => 0, clearWatch() {} } };
  const CSS = { escape: (s) => String(s).replace(/[^\w\u0080-\uffff-]/g, '\\$&').replace(/^(-?)(\d)/, (_, a, d) => `${a}\\3${d} `), supports: (...a) => N.supports(a.length > 1 ? `(${a[0]}:${a[1]})` : a[0]) };
  const perf = { now: () => N.now(), timeOrigin: Date.now(), mark() {}, measure() {}, getEntriesByType: () => [], getEntriesByName: () => [], getEntries: () => [], clearMarks() {}, clearMeasures() {}, timing: { navigationStart: Date.now() }, navigation: { type: 0 } };
  const crypto = { getRandomValues(a) { new Uint8Array(a.buffer, a.byteOffset, a.byteLength).set(new Uint8Array(N.rand(a.byteLength))); return a; }, randomUUID() { const h = [...new Uint8Array(N.rand(16))]; h[6] = h[6] & 15 | 64; h[8] = h[8] & 63 | 128; const s = h.map((x) => x.toString(16).padStart(2, '0')).join(''); return `${s.slice(0, 8)}-${s.slice(8, 12)}-${s.slice(12, 16)}-${s.slice(16, 20)}-${s.slice(20)}`; } };
  const Image = function (w, h) { const i = document.createElement('img'); if (w) i.width = w; if (h) i.height = h; return i; }; Image.prototype = HTMLImageElement.prototype;
  const Option = function (t = '', v, d, s) { const o = document.createElement('option'); o.textContent = t; if (v !== undefined) o.value = v; if (s) o.selected = true; return o; };
  class DOMParser { parseFromString(s, t) { return side(String(s), /xml/.test(t)); } }
  class XMLSerializer { serializeToString(n) { if (n.nodeType === 9) n = n.documentElement; const s = n.outerHTML ?? n.textContent; return n.localName === 'svg' && !n.hasAttribute('xmlns') ? s.replace('<svg', '<svg xmlns="http://www.w3.org/2000/svg"') : s; } }
  // Sesli okuma: konuşan bir sesimiz yok; sesi kurulu olmayan bir tarayıcı gibi davranır. Bazı siteler yokluğunu hiç sormaz
  class SpeechSynthesisUtterance extends EventTarget { constructor(t = '') { super(); Object.assign(this, { text: String(t), lang: '', voice: null, volume: 1, rate: 1, pitch: 1 }); } }
  const speech = Object.assign(new EventTarget(), { pending: false, speaking: false, paused: false, onvoiceschanged: null, getVoices: () => [], cancel() {}, pause() {}, resume() {}, speak(u) { setTimeout(() => dispatch(u, Object.assign(new Event('error'), { error: 'synthesis-unavailable', utterance: u })), 0); } });
  const Window = function () {}; // id'si olan öğelere adıyla da erişilir: <button id=b> → b
  // <body>'nin bu olayları pencerenindir: `<body onload="…">`, `document.body.onscroll = …`
  const LENT = 'load error blur focus resize scroll hashchange popstate beforeunload unload storage message messageerror pagehide pageshow online offline languagechange unhandledrejection rejectionhandled afterprint beforeprint'.split(' ');
  for (const C of [simple.HTMLBodyElement, simple.HTMLFrameSetElement]) if (C) for (const t of LENT) def(C.prototype, 'on' + t, () => G['on' + t] || null, (f) => { G['on' + t] = f; });
  let lent = false;
  const lend = (at) => { const b = !lent && !PART && document.body; if (!b || at && !b.contains(at)) return; lent = true; for (const t of LENT) { const s = N.attr(b.$kz, 'on' + t); if (s) { const f = inline(s, b); if (f) G['on' + t] = (...a) => f.apply(G, a); } } };
  // `document.form1`: adlı form, resim ve çerçeveler belgenin alanı gibi okunur
  const called2 = (k) => { if (!N.named(k)) return undefined; const l = [...document.getElementsByName(k)].filter((e) => /^(form|img|iframe|embed|object)$/.test(e.localName)), i = document.getElementById(k); if (!l.length && i && (/^(iframe|embed|object)$/.test(i.localName) || i.localName === 'img' && i.getAttribute('name'))) l.push(i); return l.length > 1 ? l : l.length ? l[0].localName === 'iframe' ? l[0].contentWindow : l[0] : undefined; };
  Object.setPrototypeOf(Document.prototype, new Proxy(Object.create(Node.prototype), { get: (t, k, r) => (k in t || typeof k !== 'string' || k[0] === '$' || r !== document ? Reflect.get(t, k, r) : called2(k)), has: (t, k) => k in t || typeof k === 'string' && k[0] !== '$' && called2(k) !== undefined }));
  Object.setPrototypeOf(Window.prototype, new Proxy(EventTarget.prototype, { get: (t, k, r) => (k in t || typeof k !== 'string' ? Reflect.get(t, k, r) : wrap(N.byid(k)) ?? (unseen ? unseen(k) : undefined)), has: (t, k) => k in t || typeof k === 'string' && (N.byid(k) >= 0 || !!(unseen && unseen(k))) })); Object.setPrototypeOf(G, Window.prototype); const window = G; handlers(Window.prototype);
  const add = { window: G, self: G, top: G, parent: G, frames: G, document, location, history, navigator, console, performance: perf, crypto, customElements: PART ? null : customElements, CSS, localStorage: storage(false), sessionStorage: storage(true), screen: { get width() { return N.size()[0]; }, get height() { return N.size()[1]; }, get availWidth() { return N.size()[0]; }, get availHeight() { return N.size()[1]; }, colorDepth: 24, pixelDepth: 24, orientation: { type: 'landscape-primary', angle: 0, addEventListener() {} } }, setTimeout, setInterval, clearTimeout: clear, clearInterval: clear, requestAnimationFrame: raf, cancelAnimationFrame: clear, requestIdleCallback: (f) => setTimeout(() => f({ didTimeout: false, timeRemaining: () => 10 }), 1), cancelIdleCallback: clear, queueMicrotask, fetch, atob, btoa, matchMedia: media, getComputedStyle: computed, getSelection: () => ({ toString: () => '', rangeCount: 0, isCollapsed: true, removeAllRanges() {}, addRange() {}, getRangeAt: () => new Range(), anchorNode: null, focusNode: null, type: 'None' }), alert: (s) => N.toast(str(s ?? '')), confirm: () => false, prompt: () => null, print() {}, open: (u) => { if (u) N.pop(String(new URL(String(u), document.baseURI))); return null; }, close() {}, stop() {}, focus() {}, blur() {}, postMessage(d) { setTimeout(() => dispatch(G, new MessageEvent('message', { data: d, origin: location.origin, source: G })), 0); }, scrollTo: (x, y) => N.scrollTo(typeof x === 'object' && x ? +x.top || 0 : +y || 0), scrollBy: (x, y) => N.scrollTo(N.scroll()[0] + (typeof x === 'object' && x ? +x.top || 0 : +y || 0)), structuredClone: (v) => clone(v, new Map()), reportError: report, origin: location.origin, isSecureContext: location.protocol === 'https:' || /^(localhost|127\.\d+\.\d+\.\d+|\[::1\]|.+\.localhost)$/.test(location.hostname), name: '', closed: false, opener: null, frameElement: null, length: 0, status: '', NodeFilter: { SHOW_ALL: 0xffffffff, SHOW_ELEMENT: 1, SHOW_TEXT: 4, SHOW_COMMENT: 128, FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3 },
    Window, EventTarget, DocumentType, Event, CustomEvent, UIEvent, MouseEvent, PointerEvent, WheelEvent, KeyboardEvent, FocusEvent, InputEvent, SubmitEvent, MessageEvent, ErrorEvent, PromiseRejectionEvent, ProgressEvent, HashChangeEvent, PopStateEvent, AnimationEvent, TransitionEvent, StorageEvent, TouchEvent, ToggleEvent, CommandEvent, Node, Element, SVGElement, MathMLElement, HTMLElement, CharacterData, Text, Comment, Document, HTMLDocument: Document, DocumentFragment, Attr, NamedNodeMap, TreeWalker, NodeIterator, ShadowRoot, CSSStyleSheet, StyleSheet: CSSStyleSheet, CSSRule, CSSStyleRule, CSSGroupingRule, CSSConditionRule, CSSMediaRule, CSSSupportsRule, CSSContainerRule, CSSLayerBlockRule, CSSKeyframesRule, CSSKeyframeRule, CSSFontFaceRule, CSSImportRule, File, FileList, StyleSheetList, FileReader, DOMTokenList, DOMRect, DOMException, DOMParser, XMLSerializer, Range, KeyframeEffect, Animation, NodeList, HTMLCollection, HTMLFormControlsCollection, HTMLOptionsCollection, DOMRectList, XMLHttpRequest, Headers, Request, Response, FormData, Blob, URL, URLSearchParams, MutationObserver, IntersectionObserver, ResizeObserver, PerformanceObserver, AbortController, AbortSignal, TextEncoder, TextDecoder, Image, Option, HTMLAnchorElement, HTMLInputElement, HTMLTextAreaElement, HTMLButtonElement, HTMLSelectElement, HTMLOptionElement, HTMLFormElement, HTMLImageElement, HTMLScriptElement, HTMLLinkElement, HTMLStyleElement, HTMLIFrameElement, HTMLMediaElement, CanvasRenderingContext2D, CanvasGradient, CanvasPattern, Path2D, ImageData, OffscreenCanvas, DOMMatrix, DOMMatrixReadOnly, HTMLVideoElement, HTMLAudioElement, HTMLCanvasElement, HTMLTemplateElement, HTMLDetailsElement, HTMLDialogElement, HTMLLabelElement, HTMLMetaElement, HTMLTableElement, HTMLTableRowElement, ...simple };
  // PhET bunu görünce konuşan bir ses var sanıp seslendirme düğmeleri gösterir
  if (location.hostname !== 'phet.colorado.edu') Object.assign(add, { speechSynthesis: speech, SpeechSynthesisUtterance });
  for (const k in add) Object.defineProperty(G, k, { value: add[k], writable: true, configurable: true, enumerable: false });
  def(G, 'event', () => nowEv);
  Object.defineProperty(G, 'location', { get: () => location, set: (v) => { location.href = v; }, configurable: !!N.crew('who') || EXT?.kind === 'worker' });
  // Tarayıcı nesnelerinin üyeleri sayılabilir: zone.js (Angular) ve benzerleri sarmalayacakları yöntemleri `for in` ile bulur
  const PLAIN = new Set(['constructor', 'prototype', 'name', 'length']);
  for (const C of new Set(Object.values(add))) if (typeof C === 'function' && C.prototype) for (const o of [C.prototype, C]) for (const k of Object.getOwnPropertyNames(o)) {
    if (PLAIN.has(k) || k[0] === '$') continue;
    const d = Object.getOwnPropertyDescriptor(o, k); if (!d.enumerable && d.configurable) { d.enumerable = true; Object.defineProperty(o, k, d); }
  }
  def(G, 'innerWidth', () => N.size()[0], () => {}); def(G, 'innerHeight', () => N.size()[1], () => {}); def(G, 'outerWidth', () => N.size()[0]); def(G, 'outerHeight', () => N.size()[1]); def(G, 'devicePixelRatio', () => N.size()[2]); ['scrollY', 'pageYOffset'].forEach((k) => def(G, k, () => N.scroll()[0])); ['scrollX', 'pageXOffset', 'screenX', 'screenY', 'screenLeft', 'screenTop'].forEach((k) => def(G, k, () => 0));
  const scrollX = 0; let sy; def(globalThis, '$sy', () => 0); delete globalThis.$sy;

  // ---- tarih yazımları: Boa yalnızca tam ISO biçimini okur, siteler "2026-12-09 12:34", "Dec 9, 2026 10:00 PM" de yazar ----
  if (isNaN(Date.parse('2026/12/09 10:00'))) {
    const D = Date, own = D.parse, zones = { z: 0, ut: 0, utc: 0, gmt: 0, est: -5, edt: -4, cst: -6, cdt: -5, mst: -7, mdt: -6, pst: -8, pdt: -7 };
    const read = (v) => {
      let s = String(v).trim(), r = own(s); if (!isNaN(r)) return r;
      let h = 0, mi = 0, sec = 0, ms = 0, zone = null, year, mon, day; s = s.replace(/\([^)]*\)/g, ' ');
      s = s.replace(/(^|[^\d:])(\d{1,2}):(\d{2})(?::(\d{2})(?:[.,](\d+))?)?(?!\d)\s*([ap]\.?m\b\.?)?/i, (a, p, x, y, z, f, ap) => { h = +x; mi = +y; sec = +(z || 0); ms = f ? Math.floor(+('0.' + f) * 1000) : 0; if (ap) h = h % 12 + (/^p/i.test(ap) ? 12 : 0); return (/t/i.test(p) ? ' ' : p) + ' @ '; });
      const cut = s.indexOf('@'); let tail = cut < 0 ? s : s.slice(cut + 1), head = cut < 0 ? '' : s.slice(0, cut);
      tail = tail.replace(/(?:\b(z|utc?|gmt|[ecmp][sd]t)\s*)?([+-])(\d{2}):?(\d{2})?(?![\d-])|\b(z|utc?|gmt|[ecmp][sd]t)\b/i, (a, n, g, hh, mm, m) => { n ||= m; if (!n && cut < 0) return a; zone = (n ? zones[n.toLowerCase()] * 60 : 0) + (g ? (g === '-' ? -1 : 1) * (+hh * 60 + +(mm || 0)) : 0); return ' '; });
      s = head + ' ' + tail; const words = s.match(/[a-zçğıöşü]+/gi) || [], nums = s.match(/\d+/g) || [];
      for (const w of words) { const k = w.slice(0, 3).toLowerCase(), i = 'janfebmaraprmayjunjulaugsepoctnovdec'.indexOf(k); if (w.length > 2 && i >= 0 && i % 3 === 0 && mon === undefined) mon = i / 3; else if (!/^(sun|mon|tue|wed|thu|fri|sat)/i.test(w) && !/^(st|nd|rd|th|t|of|at)$/i.test(w)) return NaN; }
      if (mon !== undefined) { if (!nums.length || nums.length > 2) return NaN; const big = nums.findIndex((n) => n.length > 2 || +n > 31); if (nums.length === 1) { if (big === 0) { year = nums[0]; day = 1; } else { day = nums[0]; year = 2001; } } else { year = nums[big === 0 ? 0 : 1]; day = nums[big === 0 ? 1 : 0]; } }
      else { if (nums.length !== 3) return NaN; if (nums[0].length > 2 || +nums[0] > 31) [year, mon, day] = nums; else [mon, day, year] = nums; mon -= 1; }
      year = +year; day = +day; if (String(year).length < 3) year += year < 50 ? 2000 : 1900; if (mon < 0 || mon > 11 || day < 1 || day > 31 || h > 24 || mi > 59 || sec > 59) return NaN;
      return zone === null ? new D(year, mon, day, h, mi, sec, ms).getTime() : D.UTC(year, mon, day, h, mi, sec, ms) - zone * 60000;
    };
    const wide = new Proxy(D, { construct(t, a, n) { if (a.length === 1 && !(a[0] instanceof D)) { const v = typeof a[0] === 'object' && a[0] ? (a[0][Symbol.toPrimitive] ? a[0][Symbol.toPrimitive]('default') : typeof a[0].valueOf() === 'object' ? String(a[0]) : a[0].valueOf()) : a[0]; a = [typeof v === 'string' ? read(v) : v]; } return Reflect.construct(t, a, n === wide ? t : n); } });
    Object.defineProperty(D, 'parse', { value: { parse: (s) => read(s) }.parse, writable: true, configurable: true }); Object.defineProperty(D.prototype, 'constructor', { value: wide, writable: true, configurable: true }); Object.defineProperty(G, 'Date', { value: wide, writable: true, configurable: true });
  }
  // ---- yerel biçimler (küçük bir Intl): Türkçe ve İngilizce sayı ve tarih yazımı ----
  const loc = (l) => { const s = String((Array.isArray(l) ? l[0] : l) || 'tr-TR'); return { tag: s, tr: !/^en/i.test(s) }; };
  const MON = { tr: 'Ocak Şubat Mart Nisan Mayıs Haziran Temmuz Ağustos Eylül Ekim Kasım Aralık'.split(' '), en: 'January February March April May June July August September October November December'.split(' ') }, DAY = { tr: 'Pazar Pazartesi Salı Çarşamba Perşembe Cuma Cumartesi'.split(' '), en: 'Sunday Monday Tuesday Wednesday Thursday Friday Saturday'.split(' ') }, DS = 'Paz Pzt Sal Çar Per Cum Cmt'.split(' ');
  class NumberFormat {
    constructor(l, o = {}) { this.l = loc(l); this.o = o || {}; } resolvedOptions() { return { locale: this.l.tag, numberingSystem: 'latn', ...this.o }; }
    format(v) { const o = this.o, tr = this.l.tr; v = Number(v); if (!isFinite(v)) return isNaN(v) ? 'NaN' : v < 0 ? '-∞' : '∞'; let suf = ''; if (o.style === 'percent') v *= 100; if (o.notation === 'compact') { const u = tr ? [[1e9, ' Mr'], [1e6, ' Mn'], [1e3, ' B']] : [[1e9, 'B'], [1e6, 'M'], [1e3, 'K']]; for (const [k, s] of u) if (Math.abs(v) >= k) { v /= k; suf = s; break; } }
      const cur = o.style === 'currency', min = o.minimumFractionDigits ?? (cur ? 2 : 0), max = Math.max(min, o.maximumFractionDigits ?? (cur ? 2 : o.style === 'percent' ? 0 : suf ? 1 : 3)); let [a, b = ''] = Math.abs(v).toFixed(Math.min(max, 20)).split('.'); while (b.length > min && b.endsWith('0')) b = b.slice(0, -1); a = a.padStart(o.minimumIntegerDigits || 1, '0'); if (o.useGrouping !== false && !suf) a = a.replace(/\B(?=(\d{3})+(?!\d))/g, tr ? '.' : ','); let s = a + (b ? (tr ? ',' : '.') + b : '') + suf; const neg = v < 0 && /[1-9]/.test(s) ? '-' : ''; if (cur) { const c = { TRY: '₺', USD: '$', EUR: '€', GBP: '£' }[o.currency] || o.currency + ' '; s = c + s; } if (o.style === 'percent') s = tr ? '%' + s : s + '%'; return neg + s; }
    formatToParts(v) { return [{ type: 'literal', value: this.format(v) }]; } static supportedLocalesOf(l) { return [].concat(l || []); }
  }
  class DateTimeFormat {
    constructor(l, o) { this.l = loc(l); this.o = { ...(o || {}) }; const k = this.o; if (k.dateStyle) Object.assign(k, k.dateStyle === 'short' ? { day: '2-digit', month: '2-digit', year: 'numeric' } : { day: 'numeric', month: k.dateStyle === 'medium' ? 'short' : 'long', year: 'numeric' }, k.dateStyle === 'full' ? { weekday: 'long' } : {}); if (k.timeStyle) Object.assign(k, { hour: '2-digit', minute: '2-digit' }, k.timeStyle === 'short' ? {} : { second: '2-digit' }); if (!['weekday', 'year', 'month', 'day', 'hour', 'minute', 'second'].some((x) => k[x])) Object.assign(k, { day: '2-digit', month: '2-digit', year: 'numeric' }); } resolvedOptions() { return { locale: this.l.tag, timeZone: 'Europe/Istanbul', calendar: 'gregory', numberingSystem: 'latn', ...this.o }; }
    format(d) { d = d === undefined ? new Date() : new Date(d); if (isNaN(d)) throw new RangeError('Invalid time value'); if (this.o.timeZone === 'UTC') d = new Date(d.getTime() + d.getTimezoneOffset() * 60000); const o = this.o, tr = this.l.tr, L = tr ? 'tr' : 'en', p = (n, t) => (t === '2-digit' ? String(n).padStart(2, '0') : String(n)); const w = o.weekday && (o.weekday === 'long' ? DAY[L][d.getDay()] : tr ? DS[d.getDay()] : DAY.en[d.getDay()].slice(0, 3)), y = o.year && (o.year === '2-digit' ? String(d.getFullYear()).slice(2) : String(d.getFullYear())), g = o.day && p(d.getDate(), o.day), word = o.month === 'long' || o.month === 'short', m = o.month && (word ? (o.month === 'long' ? MON[L][d.getMonth()] : MON[L][d.getMonth()].slice(0, 3)) : p(d.getMonth() + 1, o.month));
      let s = word ? (tr ? [g, m, y, w].filter(Boolean).join(' ') : [w, [m, g].filter(Boolean).join(' '), y].filter(Boolean).join(', ')) : [tr ? [g, m, y].filter(Boolean).join('.') : [m, g, y].filter(Boolean).join('/'), w].filter(Boolean).join(' '); if (o.hour || o.minute || o.second) { const h12 = o.hour12 ?? !tr; let h = d.getHours(); const ap = h < 12 ? ' AM' : ' PM'; if (h12) h = h % 12 || 12; const q = [o.hour && (h12 ? String(h) : String(h).padStart(2, '0')), o.minute && String(d.getMinutes()).padStart(2, '0'), o.second && String(d.getSeconds()).padStart(2, '0')].filter(Boolean).join(':') + (h12 && o.hour ? ap : ''); s = s ? s + (tr ? ' ' : ', ') + q : q; } return s; }
    formatToParts(d) { return [{ type: 'literal', value: this.format(d) }]; } static supportedLocalesOf(l) { return [].concat(l || []); }
  }
  // Sıralama yerleşik koddadır: ç c'den, ı i'den ayrı harftir; büyük küçük ayrımına yalnızca geri kalan her şey eşitse bakılır
  const how = (l, o) => (loc(l).tr ? 1 : 0) | (o && o.numeric ? 2 : 0) | (o && o.sensitivity === 'base' ? 4 : o && o.sensitivity === 'accent' ? 8 : 0);
  // Uzun bir listeyi sıralayan sayfa aynı dili on binlerce kez sorar
  let asked = {}, answer = 0; const same = (l) => (l === asked ? answer : (answer = how(asked = l)));
  class Collator { constructor(l, o) { this.o = o || {}; const f = how(l, o); this.compare = (a, b) => N.order(a, b, f); } resolvedOptions() { return { locale: 'tr-TR', ...this.o }; } }
  class PluralRules { constructor(l) { this.l = l; } select(n) { return n === 1 ? 'one' : 'other'; } }
  class RelativeTimeFormat { constructor(l) { this.l = loc(l); } format(v, u) { const n = Math.abs(v); u = String(u).replace(/s$/, ''); return this.l.tr ? `${n} ${{ second: 'saniye', minute: 'dakika', hour: 'saat', day: 'gün', week: 'hafta', month: 'ay', quarter: 'çeyrek', year: 'yıl' }[u] || u} ${v < 0 ? 'önce' : 'sonra'}` : v < 0 ? `${n} ${u}${n === 1 ? '' : 's'} ago` : `in ${n} ${u}${n === 1 ? '' : 's'}`; } }
  class ListFormat { constructor(l, o = {}) { this.l = loc(l); this.o = o; } format(a) { a = [...a]; return a.length < 2 ? a.join('') : a.slice(0, -1).join(', ') + (this.l.tr ? (this.o.type === 'disjunction' ? ' veya ' : ' ve ') : this.o.type === 'disjunction' ? ' or ' : ' and ') + a[a.length - 1]; } }
  if (typeof G.Intl === 'undefined') {
    // `Intl.DateTimeFormat()` yazımı `new` istemez
    const free = (C) => { const F = function (...a) { return Reflect.construct(C, a, new.target || F); }; Object.setPrototypeOf(F, C); Object.defineProperty(F, 'name', { value: C.name }); F.prototype = C.prototype; Object.defineProperty(C.prototype, 'constructor', { value: F, writable: true, configurable: true }); return F; };
    Object.defineProperty(G, 'Intl', { value: { NumberFormat: free(NumberFormat), DateTimeFormat: free(DateTimeFormat), Collator: free(Collator), PluralRules, RelativeTimeFormat, ListFormat, getCanonicalLocales: (l) => [].concat(l || []) }, writable: true, configurable: true });
    const put = (o, k, f) => Object.defineProperty(o, k, { value: f, writable: true, configurable: true });
    put(Number.prototype, 'toLocaleString', function (l, o) { return new NumberFormat(l, o).format(this); });
    put(Date.prototype, 'toLocaleDateString', function (l, o) { return new DateTimeFormat(l, o).format(this); });
    put(Date.prototype, 'toLocaleTimeString', function (l, o) { return new DateTimeFormat(l, o || { hour: '2-digit', minute: '2-digit', second: '2-digit' }).format(this); });
    put(Date.prototype, 'toLocaleString', function (l, o) { return new DateTimeFormat(l, o || { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit' }).format(this); });
    // Türkçede I'nın küçüğü ı, i'nin büyüğü İ'dir; dil söylenmediyse sayfanın kendi adları bozulmasın diye düz çevrilir
    const tr = (l) => l !== undefined && /^(tr|az)\b/i.test(Array.isArray(l) ? l[0] : l), low = String.prototype.toLowerCase, up = String.prototype.toUpperCase;
    put(String.prototype, 'toLocaleLowerCase', function (l) { return tr(l) ? N.cased(this, false) : low.call(this); });
    put(String.prototype, 'toLocaleUpperCase', function (l) { return tr(l) ? N.cased(this, true) : up.call(this); });
    put(String.prototype, 'localeCompare', function (b, l, o) { return N.order(this, b, o === undefined ? same(l) : how(l, o)); });
  }

  // ---- modüller: import() ve import.meta.resolve ----
  let im = FIRST_NO; const I = new Map();
  Object.defineProperty(G, '$kizilAl', { value: (b, s) => new Promise((ok, no) => { I.set(++im, [ok, no]); N.bring(im, b, String(s)); }) });
  Object.defineProperty(G, '$kizilCoz', { value: (at) => (s) => { const u = N.locate(String(s), at); if (u === null) throw new TypeError(`Modül adresi çözülemedi: ${s}`); return u; } });

  // ---- +Fire ----
  const SKIP = Symbol('kapı değil'); let more = null;
  { /*+FIRE*/ }

  // ---- öteki dünyalardan gelenler ----
  // Odak bütün dünyalarda aynı öğededir
  let act = null; Object.defineProperty(document, '$_a', { get: () => act, set: (e) => { act = e; if (crowd) cast('act', e ? e.$kz : -1); } });
  const FAR = {
    event: felt, ear: (t) => void away.add(t), gaze: () => { far = true; }, act: (i) => { act = i < 0 ? null : wrap(i); }, state: (v) => { state = v; },
    note: (r, a, d, p, n) => { if (obs.size) noted1({ ...r, target: wrap(r.target), addedNodes: a.map(wrap), removedNodes: d.map(wrap), previousSibling: wrap(p), nextSibling: wrap(n) }); },
    born: (i) => { if (!PART) born(wrap(i)); }, gone: (i) => { if (!PART) gone(wrap(i)); }, on: (i, k, v) => { if (!PART) wrap(i)[k] = inline(v); }, root: (i, mode) => { const s = wrap(N.shade(i, false)); if (s) s.mode = mode; },
    win: (a) => gate('win', a), store: stored,
    // Eklentinin sayfanın kendi dünyasında istediği kod
    run: (src) => { let v = (0, eval)(src); if (v instanceof Promise) v = undefined; return JSON.stringify(v) ?? 'null'; },
    // Videonun, sesin ve pencerelerin gerçek nesnesi sayfanın dünyasındadır
    thing: (i, op, k, v) => {
      const e = i < 0 ? document : wrap(i); if (!e) return; if (op === 'set') { e[k] = v; return; }
      const r = op === 'call' ? e[k](...(v === undefined ? [] : [v])) : e[k]; if (r instanceof Promise) { r.catch(() => {}); return; }
      if (r instanceof Node) return r.$kz; if (r && typeof r.start === 'function') return JSON.stringify(Array.from({ length: r.length }, (_, i) => [r.start(i), r.end(i)])); return typeof r === 'object' ? undefined : r;
    },
  };
  const farGate = ([k, ...a]) => (Object.hasOwn(FAR, k) ? FAR[k](...a) : undefined);

  // ---- Rust'ın çağırdığı kapılar ----
  const mouse = (t, o) => new (/^pointer/.test(t) ? PointerEvent : MouseEvent)(t, { bubbles: true, cancelable: true, view: G, ...o });
  const gate = (op, a, b, c, d) => {
    if (op === 'far') { try { return farGate(a); } catch (e) { report(e); return; } }
    // Sayfaya yeni bir dünya katıldı
    if (op === 'crowd') { crowd = true; cast('state', state); cast('act', act ? act.$kz : -1); if (obs.size) { gazing = true; cast('gaze'); } for (const r of roots) if (r.mode !== 'open') cast('root', r.host.$kz, r.mode); return; }
    if (crowd && !PART) { if (op === 'win' && a[0] === '$') cast('win', a); if (op === 'ready' || op === 'load') cast('state', op === 'load' ? 'complete' : 'interactive'); }
    if (more) { const r = more(op, a, b, c, d); if (r !== SKIP) return r; }
    if (op === 'brought') { const p = I.get(a); I.delete(a); if (!p) return; if (b) b.then(() => p[0](c), p[1]); else p[1](c instanceof Error ? c : new TypeError(String(c))); return; }
    if (op === 'await') { a.then(null, report); return; }
    if (op === 'timer') { const t = T.get(a); if (!t) return; if (!t.rep) T.delete(a); try { t.f.apply(G, t.a); } catch (e) { report(e); } return; }
    // Deneme betikleri, sayfa konsolu susturmuş olsa da yazabilsin
    if (op === 'konsol') { try { Object.assign(window.console, plainLog); } catch {} return; }
    if (op === 'script') { cur = a < 0 ? null : wrap(a); if (cur && !lent) lend(cur); return; }
    if (op === 'loaded') { const e = wrap(a); if (e) dispatch(e, new Event(b)); return; }
    if (op === 'moved') { const e = wrap(a), [t, name, elapsedTime, pseudoElement] = b, o = { bubbles: true, cancelable: true, elapsedTime, pseudoElement }; if (e) dispatch(e, t[0] === 't' ? new TransitionEvent(t, { ...o, propertyName: name }) : new AnimationEvent(t, { ...o, animationName: name })); return; }
    if (op === 'ready') { lend(); state = 'interactive'; dispatch(document, new Event('readystatechange')); dispatch(document, new Event('DOMContentLoaded', { bubbles: true })); return; }
    if (op === 'load') { state = 'complete'; dispatch(document, new Event('readystatechange')); dispatch(G, new Event('load')); dispatch(G, new Event('pageshow')); return; }
    if (op === 'fetch') { const f = F.get(a); F.delete(a); if (f) try { f(b, c[0], c[1], d); } catch (e) { report(e); } return; }
    if (op === 'mouse') { const e = wrap(a), o = { clientX: b[0], clientY: b[1], x: b[0], y: b[1], pageX: b[0], pageY: b[1] + N.scroll()[0], button: b[2], ctrlKey: !!b[3] }; if (!e) return true; let ok = true; for (const t of c) { if (t === 'click') outside(e, o); const v = mouse(t, o); v.isTrusted = true; ok = dispatch(e, v); } if (ok && c.at(-1) === 'click') does(e); return ok; }
    if (op === 'hover') { const o = a < 0 ? null : wrap(a), e = b < 0 ? null : wrap(b); if (o) { dispatch(o, mouse('mouseout', { relatedTarget: e })); for (let x = o; x instanceof Element && !(e && x.contains(e)); x = x.parentNode) call(x, Object.assign(new MouseEvent('mouseleave'), { target: x }), null); } if (e) { dispatch(e, mouse('mouseover', { relatedTarget: o })); for (let x = e; x instanceof Element && !(o && x.contains(o)); x = x.parentNode) call(x, Object.assign(new MouseEvent('mouseenter'), { target: x }), null); } return; }
    if (op === 'key') { const e = document.$_a && document.$_a.isConnected ? document.$_a : document.body; if (!e) return true; const v = new KeyboardEvent(b, { bubbles: true, cancelable: true, key: c, code: c.length === 1 ? 'Key' + c.toUpperCase() : c, keyCode: d, which: d }); v.isTrusted = true; const ok = dispatch(e, v); if (ok && b === 'keydown' && c === 'Escape') shutTop(); return ok; }
    if (op === 'input') { const e = wrap(a); if (e) { const v = new (b === 'input' ? InputEvent : Event)(b, { bubbles: true }); if (b === 'click') v.composed = true; v.isTrusted = true; dispatch(e, v); } return; }
    if (op === 'focus') { const o = document.$_a, e = a < 0 ? null : wrap(a); if (o === e) return; document.$_a = e; if (o) { dispatch(o, new FocusEvent('blur')); dispatch(o, new FocusEvent('focusout', { bubbles: true })); } if (e) { dispatch(e, new FocusEvent('focus')); dispatch(e, new FocusEvent('focusin', { bubbles: true })); } return; }
    if (op === 'submit') { const f = wrap(a), by = b < 0 ? null : wrap(b); return passes(f, by) && dispatch(f, new SubmitEvent('submit', { bubbles: true, cancelable: true, submitter: by })) && !shuts(f, by); }
    if (a === '$bak') return looks();
    if (op === 'win') { const v = new Event(a); dispatch(a === 'scroll' ? document : G, a === 'scroll' ? new Event('scroll', { bubbles: true }) : v); looks(); return; }
    if (op === 'roll') { dispatch(wrap(a), new Event('scroll')); looks(); return; }
    if (op === 'hash') { hstate = states.get(N.entry()[0]) ?? null; dispatch(G, new HashChangeEvent('hashchange', { oldURL: a, newURL: b })); return; }
    if (op === 'pop') { hstate = states.get(N.entry()[0]) ?? null; dispatch(G, new PopStateEvent('popstate', { state: hstate })); return; }
  };
  return gate;
})
