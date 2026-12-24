/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
/* Eski iOS'ta (12.2 - 16.3) bulunmayan web özelliklerini tamamlar. Yalnızca eksik olan eklenir.
   Yeni yazım kuralları (?. gibi) tamamlanamaz; bu dosyada da kullanılmaz. */
(function () {
  'use strict';
  var W = window, def = function (o, k, v) { if (o && !(k in o)) try { Object.defineProperty(o, k, { value: v, writable: true, configurable: true }); } catch (e) {} };
  var int = function (n) { n = Math.trunc(Number(n)); return n !== n ? 0 : n; };
  // Diziler
  var arrays = { at: function (i) { i = int(i); return this[i < 0 ? this.length + i : i]; },
    findLast: function (f, t) { for (var i = this.length - 1; i >= 0; i--) if (f.call(t, this[i], i, this)) return this[i]; },
    findLastIndex: function (f, t) { for (var i = this.length - 1; i >= 0; i--) if (f.call(t, this[i], i, this)) return i; return -1; },
    toReversed: function () { return this.slice().reverse(); },
    toSorted: function (f) { return this.slice().sort(f); },
    'with': function (i, v) { var a = this.slice(); i = int(i); if (i < 0) i += a.length; if (i < 0 || i >= a.length) throw new RangeError('Invalid index'); a[i] = v; return a; } };
  var typed = Object.getPrototypeOf(Int8Array.prototype);
  Object.keys(arrays).forEach(function (k) { def(Array.prototype, k, arrays[k]); def(typed, k, arrays[k]); });
  def(Array.prototype, 'toSpliced', function () { var a = Array.from(this); a.splice.apply(a, arguments); return a; });
  def(Array, 'fromAsync', async function (it, f) { var a = [], i = 0; for await (var x of it) a.push(f ? await f(x, i++) : x); return a; });
  // Metin
  def(String.prototype, 'at', function (i) { i = int(i); if (i < 0) i += this.length; return i < 0 || i >= this.length ? undefined : this.charAt(i); });
  def(String.prototype, 'replaceAll', function (a, b) {
    if (a instanceof RegExp) { if (a.flags.indexOf('g') < 0) throw new TypeError('replaceAll must be called with a global RegExp'); return this.replace(a, b); }
    return this.replace(new RegExp(String(a).replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'g'), b);
  });
  def(String.prototype, 'matchAll', function (r) { r = r instanceof RegExp ? new RegExp(r.source, r.flags) : new RegExp(r, 'g'); var s = String(this); return (function* () { var m; while ((m = r.exec(s))) { yield m; if (m[0] === '') r.lastIndex++; } })(); });
  def(String.prototype, 'isWellFormed', function () { return !/[\uD800-\uDBFF](?![\uDC00-\uDFFF])/.test(this); });
  def(String.prototype, 'toWellFormed', function () { return String(this); });
  // Nesne, küme, eşlem
  def(Object, 'hasOwn', function (o, k) { return Object.prototype.hasOwnProperty.call(o, k); });
  def(Object, 'fromEntries', function (l) { var o = {}; Array.from(l).forEach(function (e) { o[e[0]] = e[1]; }); return o; });
  def(Object, 'groupBy', function (l, f) { var o = Object.create(null), i = 0; Array.from(l).forEach(function (x) { var k = f(x, i++); (o[k] = o[k] || []).push(x); }); return o; });
  def(Map, 'groupBy', function (l, f) { var o = new Map(), i = 0; Array.from(l).forEach(function (x) { var k = f(x, i++); if (o.has(k)) o.get(k).push(x); else o.set(k, [x]); }); return o; });
  var keys = function (s) { return Array.from(s.keys()); };
  def(Set.prototype, 'union', function (s) { return new Set(keys(this).concat(keys(s))); });
  def(Set.prototype, 'intersection', function (s) { return new Set(keys(this).filter(function (x) { return s.has(x); })); });
  def(Set.prototype, 'difference', function (s) { return new Set(keys(this).filter(function (x) { return !s.has(x); })); });
  def(Set.prototype, 'isSubsetOf', function (s) { return keys(this).every(function (x) { return s.has(x); }); });
  // Söz (Promise)
  def(Promise, 'allSettled', function (l) { return Promise.all(Array.from(l).map(function (p) { return Promise.resolve(p).then(function (value) { return { status: 'fulfilled', value: value }; }, function (reason) { return { status: 'rejected', reason: reason }; }); })); });
  if (!W.AggregateError) def(W, 'AggregateError', class AggregateError extends Error { constructor(errors, m) { super(m); this.name = 'AggregateError'; this.errors = Array.from(errors); } });
  def(Promise, 'any', function (l) { l = Array.from(l); return new Promise(function (ok, no) { var left = l.length, e = []; if (!left) no(new W.AggregateError([], 'All promises were rejected')); l.forEach(function (p, i) { Promise.resolve(p).then(ok, function (x) { e[i] = x; if (!--left) no(new W.AggregateError(e, 'All promises were rejected')); }); }); }); });
  def(Promise, 'withResolvers', function () { var o = {}; o.promise = new Promise(function (a, b) { o.resolve = a; o.reject = b; }); return o; });
  // Olaylar
  try { new EventTarget(); } catch (e) {
    var Old = W.EventTarget, box = new WeakMap(), of = function (t) { return box.get(t) || t; };
    var New = function EventTarget() { var n = document.createComment(''); box.set(this, n); };
    New.prototype = Old.prototype;
    ['addEventListener', 'removeEventListener', 'dispatchEvent'].forEach(function (k) { var f = Old.prototype[k]; Old.prototype[k] = function () { return f.apply(this === undefined ? W : of(this), arguments); }; });
    W.EventTarget = New;
  }
  if (W.MediaQueryList && !MediaQueryList.prototype.addEventListener) {
    MediaQueryList.prototype.addEventListener = function (t, f) { if (t === 'change') this.addListener(f); };
    MediaQueryList.prototype.removeEventListener = function (t, f) { if (t === 'change') this.removeListener(f); };
  }
  if (W.AbortSignal) {
    var AP = AbortController.prototype, abort = AP.abort, why = new WeakMap(), err = function (m, n) { return new DOMException(m, n); };
    if (!('reason' in AbortSignal.prototype)) {
      Object.defineProperty(AbortSignal.prototype, 'reason', { configurable: true, get: function () { return this.aborted ? why.get(this) || err('signal is aborted without reason', 'AbortError') : undefined; } });
      AP.abort = function (r) { if (r !== undefined && !this.signal.aborted) why.set(this.signal, r); return abort.call(this); };
    }
    def(AbortSignal.prototype, 'throwIfAborted', function () { if (this.aborted) throw this.reason; });
    def(AbortSignal, 'abort', function (r) { var c = new AbortController(); c.abort(r); return c.signal; });
    def(AbortSignal, 'timeout', function (n) { var c = new AbortController(); setTimeout(function () { c.abort(err('signal timed out', 'TimeoutError')); }, n); return c.signal; });
    def(AbortSignal, 'any', function (l) { var c = new AbortController(); Array.from(l).forEach(function (s) { if (s.aborted) c.abort(s.reason); else s.addEventListener('abort', function () { c.abort(s.reason); }); }); return c.signal; });
  }
  def(W, 'reportError', function (e) { console.error(e); });
  def(W, 'queueMicrotask', function (f) { Promise.resolve().then(f); });
  def(W, 'requestIdleCallback', function (f, o) { return setTimeout(function () { var t = Date.now(); f({ didTimeout: false, timeRemaining: function () { return Math.max(0, 40 - (Date.now() - t)); } }); }, 1); });
  def(W, 'cancelIdleCallback', function (n) { clearTimeout(n); });
  // Kopyalama ve bellek
  def(W, 'structuredClone', function (v) {
    var seen = new Map();
    return (function go(v) {
      if (typeof v === 'function' || typeof v === 'symbol') throw new DOMException('The object can not be cloned.', 'DataCloneError');
      if (v === null || typeof v !== 'object') return v;
      if (seen.has(v)) return seen.get(v);
      var o, put = function (x) { seen.set(v, x); return x; };
      if (v instanceof Date) return put(new Date(+v));
      if (v instanceof RegExp) return put(new RegExp(v.source, v.flags));
      if (v instanceof ArrayBuffer) return put(v.slice(0));
      if (ArrayBuffer.isView(v)) { var b = go(v.buffer); return put(new v.constructor(b, v.byteOffset, v instanceof DataView ? v.byteLength : v.length)); }
      if (v instanceof Blob) return put(v);
      if (v instanceof Map) { o = put(new Map()); v.forEach(function (x, k) { o.set(go(k), go(x)); }); return o; }
      if (v instanceof Set) { o = put(new Set()); v.forEach(function (x) { o.add(go(x)); }); return o; }
      if (v instanceof Error) { o = put(Object.create(Object.getPrototypeOf(v))); ['name', 'message', 'stack', 'cause'].forEach(function (k) { if (v[k] !== undefined) Object.defineProperty(o, k, { value: v[k], writable: true, configurable: true }); }); return o; }
      if (v instanceof Node) throw new DOMException('The object can not be cloned.', 'DataCloneError');
      o = put(Array.isArray(v) ? new Array(v.length) : {});
      Object.keys(v).forEach(function (k) { o[k] = go(v[k]); });
      return o;
    })(v);
  });
  def(W, 'WeakRef', (function () { function WeakRef(o) { this._ = o; } WeakRef.prototype.deref = function () { return this._; }; return WeakRef; })());
  def(W, 'FinalizationRegistry', (function () { function FinalizationRegistry() {} FinalizationRegistry.prototype.register = FinalizationRegistry.prototype.unregister = function () {}; return FinalizationRegistry; })());
  if (W.crypto) def(Object.getPrototypeOf(crypto), 'randomUUID', function () { var b = crypto.getRandomValues(new Uint8Array(16)); b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128; var h = Array.from(b, function (x) { return (x + 256).toString(16).slice(1); }).join(''); return h.slice(0, 8) + '-' + h.slice(8, 12) + '-' + h.slice(12, 16) + '-' + h.slice(16, 20) + '-' + h.slice(20); });
  // Dosya, adres
  var read = function (b, k) { return new Promise(function (ok, no) { var r = new FileReader(); r.onload = function () { ok(r.result); }; r.onerror = function () { no(r.error); }; r[k](b); }); };
  def(Blob.prototype, 'text', function () { return read(this, 'readAsText'); });
  def(Blob.prototype, 'arrayBuffer', function () { return read(this, 'readAsArrayBuffer'); });
  def(Blob.prototype, 'stream', function () { return new Response(this).body; });
  def(URL, 'canParse', function (u, b) { try { new URL(u, b); return true; } catch (e) { return false; } });
  if (W.ReadableStream) {
    def(ReadableStream.prototype, Symbol.asyncIterator, function () { var r = this.getReader(); return { next: function () { return r.read(); }, 'return': function () { r.cancel(); r.releaseLock(); return Promise.resolve({ done: true }); }, [Symbol.asyncIterator]: function () { return this; } }; });
  }
  // Belge
  var nodes = function (l) { var f = document.createDocumentFragment(); Array.from(l).forEach(function (x) { f.appendChild(x instanceof Node ? x : document.createTextNode(x)); }); return f; };
  [Element.prototype, Document.prototype, DocumentFragment.prototype].forEach(function (P) { def(P, 'replaceChildren', function () { while (this.lastChild) this.removeChild(this.lastChild); this.appendChild(nodes(arguments)); }); });
  def(Element.prototype, 'checkVisibility', function () { return !!this.getClientRects().length; });
  if (!('inert' in HTMLElement.prototype)) Object.defineProperty(HTMLElement.prototype, 'inert', { configurable: true, get: function () { return this.hasAttribute('inert'); }, set: function (v) { if (v) this.setAttribute('inert', ''); else this.removeAttribute('inert'); } });
  if (!W.HTMLDialogElement) {
    var D = HTMLUnknownElement.prototype, open = function () { this.setAttribute('open', ''); };
    def(D, 'show', open); def(D, 'showModal', open);
    def(D, 'close', function (v) { if (!this.hasAttribute('open')) return; this.removeAttribute('open'); if (v !== undefined) this.returnValue = v; this.dispatchEvent(new Event('close')); });
  }
  if (!W.ResizeObserver) {
    var all = [], RO = function ResizeObserver(f) { this.f = f; this.m = new Map(); };
    RO.prototype = { observe: function (e) { this.m.set(e, ''); if (all.indexOf(this) < 0) all.push(this); tick(); }, unobserve: function (e) { this.m.delete(e); }, disconnect: function () { this.m.clear(); all = all.filter(function (x) { return x !== this; }, this); } };
    var wait = 0, tick = function () { if (wait) return; wait = setTimeout(function () { wait = 0; all.forEach(function (o) { var l = []; o.m.forEach(function (old, e) { var r = e.getBoundingClientRect(), k = r.width + 'x' + r.height; if (k === old) return; o.m.set(e, k); var s = [{ inlineSize: r.width, blockSize: r.height }]; l.push({ target: e, contentRect: { x: 0, y: 0, top: 0, left: 0, width: r.width, height: r.height, right: r.width, bottom: r.height }, borderBoxSize: s, contentBoxSize: s }); }); if (l.length) o.f(l, o); }); if (all.length) tick(); }, 120); };
    W.ResizeObserver = RO;
  }
  if (!W.BroadcastChannel) {
    var rooms = {};
    W.BroadcastChannel = class BroadcastChannel extends EventTarget {
      constructor(n) { super(); this.name = String(n); (rooms[n] = rooms[n] || new Set()).add(this); }
      postMessage(d) { var me = this; rooms[this.name].forEach(function (c) { if (c !== me) setTimeout(function () { var e = new MessageEvent('message', { data: d }); if (c.onmessage) c.onmessage(e); c.dispatchEvent(e); }); }); }
      close() { rooms[this.name].delete(this); }
    };
  }
  if (!('locks' in navigator)) {
    var line = {};
    def(navigator, 'locks', { request: function (n, o, f) { if (!f) f = o; var p = (line[n] || Promise.resolve()).then(function () { return f({ name: n, mode: 'exclusive' }); }); line[n] = p.catch(function () {}); return p; }, query: function () { return Promise.resolve({ held: [], pending: [] }); } });
  }
  // Yeni yazım kuralı kullanan betik hiç çalışmaz; onun açacağı bölümler gizli kalmasın
  var broken = false;
  W.addEventListener('error', function (e) { if (/SyntaxError|^Script error/.test(e.message || '')) broken = true; });
  W.addEventListener('load', function () {
    setTimeout(function () {
      if (!broken) return;
      Array.from(document.querySelectorAll('body *')).slice(0, 6000).forEach(function (e) {
        var s = getComputedStyle(e);
        if (s.opacity !== '0' || s.position === 'fixed' || s.position === 'absolute' || !(e.textContent || '').trim()) return;
        e.style.setProperty('opacity', '1', 'important'); e.style.setProperty('transform', 'none', 'important'); e.style.setProperty('filter', 'none', 'important');
      });
    }, 3000);
  });
  // Dil
  if (W.Intl) {
    def(Intl, 'ListFormat', class ListFormat { constructor(l, o) { this.o = o || {}; this.w = /^tr/.test([].concat(l || navigator.language)[0]) ? ['ve', 'veya'] : ['and', 'or']; } format(l) { l = Array.from(l); var w = this.o.type === 'disjunction' ? this.w[1] : this.w[0]; return l.length < 2 ? l.join('') : l.slice(0, -1).join(', ') + ' ' + w + ' ' + l[l.length - 1]; } });
    def(Intl, 'DisplayNames', class DisplayNames { of(c) { return c; } });
    def(Intl, 'Segmenter', class Segmenter { constructor(l, o) { this.g = o && o.granularity || 'grapheme'; } segment(s) { var g = this.g, i = 0; return (g === 'word' ? s.match(/[\p{L}\p{N}_']+|[^\p{L}\p{N}_']/gu) || [] : g === 'sentence' ? s.match(/[^.!?]+[.!?]*\s*/g) || [] : Array.from(s)).map(function (x) { var r = { segment: x, index: i, input: s }; if (g === 'word') r.isWordLike = /[\p{L}\p{N}]/u.test(x); i += x.length; return r; }); } });
    def(Intl, 'supportedValuesOf', function () { return []; });
    def(Intl, 'getCanonicalLocales', function (l) { return [].concat(l || []); });
  }
})();
