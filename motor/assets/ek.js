  {

  // ---- yazı ve bayt akışlarının ekleri ----
  class ByteLengthQueuingStrategy { constructor(o) { this.highWaterMark = o.highWaterMark; } size(c) { return c.byteLength; } }
  class CountQueuingStrategy { constructor(o) { this.highWaterMark = o.highWaterMark; } size() { return 1; } }
  class TextEncoderStream extends TransformStream { constructor() { super({ transform: (v, c) => { const b = utf8.encode(v); if (b.length) c.enqueue(b); } }); this.encoding = 'utf-8'; } }
  // Sıkıştırma: parçalar toplanır, son parçayla birlikte tek seferde işlenir
  const squeeze = (k, pack) => { if (!['gzip', 'deflate', 'deflate-raw'].includes(k)) throw new TypeError('Bilinmeyen sıkıştırma: ' + k); const l = []; return { transform: (v) => { const b = view(v); if (!b) throw new TypeError('Bayt bekleniyordu'); l.push(b.slice()); }, flush: (c) => { const r = N.zip(k, pack, l.length ? join(l) : new Uint8Array(0)); if (r === null) throw new TypeError('Sıkıştırılmış veri bozuk'); if (r.byteLength) c.enqueue(new Uint8Array(r)); } }; };
  class CompressionStream extends TransformStream { constructor(k) { super(squeeze(k, true)); } }
  class DecompressionStream extends TransformStream { constructor(k) { super(squeeze(k, false)); } }

  // ---- çerezler ve bildirimler ----
  if (G.isSecureContext !== false) {
    const list = () => document.cookie.split('; ').filter(Boolean).map((c) => { const i = c.indexOf('='); return { name: i < 0 ? '' : c.slice(0, i), value: c.slice(i + 1) }; });
    const pick = (o) => (typeof o === 'string' ? o : o?.name);
    const told = (changed, deleted) => { const e = new Event('change'); e.changed = changed; e.deleted = deleted; queueMicrotask(() => { store.dispatchEvent(e); if (typeof store.onchange === 'function') store.onchange(e); }); };
    class CookieStore extends EventTarget {
      async get(o) { const n = pick(o); return list().find((c) => n === undefined || c.name === n) || null; }
      async getAll(o) { const n = pick(o); return list().filter((c) => n === undefined || c.name === n); }
      async set(o, v) { if (typeof o === 'string') o = { name: o, value: v }; const { name, value, expires, domain, path = '/', sameSite = 'strict' } = o; document.cookie = `${name}=${value}; path=${path}; SameSite=${sameSite}; Secure${domain ? '; domain=' + domain : ''}${expires != null ? '; expires=' + new Date(+expires).toUTCString() : ''}`; told([{ name, value }], []); }
      async delete(o) { const n = pick(o); document.cookie = `${n}=; path=${o?.path || '/'}; expires=Thu, 01 Jan 1970 00:00:00 GMT${o?.domain ? '; domain=' + o.domain : ''}`; told([], [{ name: n }]); }
    }
    const store = new CookieStore(); store.onchange = null;
    Object.assign(G, { CookieStore }); Object.defineProperty(G, 'cookieStore', { value: store, configurable: true, enumerable: true });
  }
  G.ReportingObserver ||= class ReportingObserver { constructor(f) { if (typeof f !== 'function') throw new TypeError('İşlev bekleniyordu'); } observe() {} disconnect() {} takeRecords() { return []; } };

  // ---- resimler ----
  class ImageBitmap { constructor() { throw new TypeError('Illegal constructor'); } get width() { return this.$_c ? this.$_c.width : 0; } get height() { return this.$_c ? this.$_c.height : 0; } get naturalWidth() { return this.width; } get naturalHeight() { return this.height; } get $kz() { return this.$_c ? this.$_c.$kz : undefined; } close() { this.$_c = null; } }
  const createImageBitmap = async (src, ...a) => {
    const o = typeof a[a.length - 1] === 'object' ? a.pop() || {} : {}; let e = src, url = null;
    if (src instanceof Blob) { e = new Image(); url = URL.createObjectURL(src); await new Promise((ok, no) => { e.onload = ok; e.onerror = () => no(new DOMException('Resim çözülemedi', 'InvalidStateError')); e.src = url; }).finally(() => URL.revokeObjectURL(url)); }
    else if (src instanceof ImageBitmap) { if (!src.$_c) throw new DOMException('Resim kapatılmış', 'InvalidStateError'); e = src.$_c; }
    else if (src instanceof ImageData) { e = document.createElement('canvas'); e.width = src.width; e.height = src.height; e.getContext('2d').putImageData(src, 0, 0); }
    else if (!(src instanceof HTMLCanvasElement || src instanceof HTMLImageElement || src instanceof HTMLVideoElement)) throw new TypeError('Resim bekleniyordu');
    const w = e.naturalWidth || e.videoWidth || e.width, h = e.naturalHeight || e.videoHeight || e.height; if (!w || !h) throw new DOMException('Resim boş', 'InvalidStateError');
    let [x = 0, y = 0, sw = w, sh = h] = a.map(Number); if (!sw || !sh) throw new RangeError('Boy sıfır olamaz'); if (sw < 0) { x += sw; sw = -sw; } if (sh < 0) { y += sh; sh = -sh; }
    const c = document.createElement('canvas'); c.width = o.resizeWidth || (o.resizeHeight ? Math.round(sw * o.resizeHeight / sh) : sw); c.height = o.resizeHeight || (o.resizeWidth ? Math.round(sh * o.resizeWidth / sw) : sh);
    const g = c.getContext('2d'); if (o.imageOrientation === 'flipY') { g.translate(0, c.height); g.scale(1, -1); } g.drawImage(e, x, y, sw, sh, 0, 0, c.width, c.height);
    const r = Object.create(ImageBitmap.prototype); Object.defineProperty(r, '$_c', { value: c, writable: true }); return r;
  };

  // ---- özel öğelerin iç yüzü ----
  class ElementInternals {
    constructor(e) { if (!e) throw new TypeError('Illegal constructor'); Object.defineProperties(this, { $_e: { value: e }, $_v: { value: { valid: true }, writable: true }, $_m: { value: '', writable: true } }); this.states = new Set(); }
    get shadowRoot() { return this.$_e.shadowRoot; } get form() { return this.$_e.closest('form'); } get labels() { return this.$_e.id ? document.querySelectorAll(`label[for="${CSS.escape(this.$_e.id)}"]`) : []; } get willValidate() { return true; }
    setFormValue(v) { this.$_e.$val = v; } setValidity(f = {}, m = '') { this.$_v = { valid: !Object.values(f).some(Boolean), ...f }; this.$_m = this.$_v.valid ? '' : String(m); } get validity() { return this.$_v; } get validationMessage() { return this.$_m; }
    checkValidity() { return this.$_v.valid || (dispatch(this.$_e, new Event('invalid', { cancelable: true })), false); } reportValidity() { return this.checkValidity(); }
  }
  HTMLElement.prototype.attachInternals = function () { if (!this.localName.includes('-')) throw new DOMException('Yalnızca özel öğelerde', 'NotSupportedError'); if (this.$in) throw new DOMException('Daha önce alındı', 'NotSupportedError'); Object.defineProperty(this, '$in', { value: new ElementInternals(this) }); return this.$in; };

  // ---- XPath ----
  const xpath = (() => {
    const TOK = /\s*(\/\/|::|\.\.|!=|<=|>=|"[^"]*"|'[^']*'|\d+(?:\.\d+)?|[\w\u0080-\uffff][\w\u0080-\uffff.-]*(?::(?!:)[\w*-]+)?|[/|+\-=<>*@.()[\],$])/y;
    const cache = new Map(), bad = (s) => { throw new DOMException(`XPath anlaşılmadı: ${s}`, 'SyntaxError'); };
    const str = (v) => Array.isArray(v) ? (v.length ? txt(v[0]) : '') : typeof v === 'number' ? (Object.is(v, -0) ? '0' : String(v)) : String(v), txt = (n) => n.nodeType === 2 ? n.value : n.nodeType === 9 ? n.documentElement?.textContent ?? '' : n.nodeType === 3 || n.nodeType === 8 ? n.data : n.textContent;
    const num = (v) => typeof v === 'number' ? v : typeof v === 'boolean' ? +v : ((s) => /^\s*-?(\d+(\.\d*)?|\.\d+)\s*$/.test(s) ? +s : NaN)(str(v)), yes = (v) => Array.isArray(v) ? v.length > 0 : typeof v === 'number' ? !!v : !!v;
    const up = (n) => n.nodeType === 2 ? n.ownerElement : n.parentNode;
    const under = (n, o = []) => { for (const c of n.childNodes || []) { o.push(c); under(c, o); } return o; };
    const AXES = { child: (n) => n.nodeType === 2 ? [] : [...n.childNodes || []], descendant: (n) => under(n), 'descendant-or-self': (n) => under(n, [n]), self: (n) => [n], parent: (n) => up(n) ? [up(n)] : [], ancestor: (n) => { const o = []; while ((n = up(n))) o.push(n); return o; }, 'ancestor-or-self': (n) => [n, ...AXES.ancestor(n)], attribute: (n) => n.nodeType === 1 ? [...n.attributes] : [], 'following-sibling': (n) => { const o = []; while ((n = n.nextSibling)) o.push(n); return o; }, 'preceding-sibling': (n) => { const o = []; while ((n = n.previousSibling)) o.push(n); return o; }, following: (n) => { const o = []; for (; n; n = up(n)) for (const s of AXES['following-sibling'](n)) under(s, (o.push(s), o)); return o; }, preceding: (n) => { const o = []; for (; n; n = up(n)) for (const s of AXES['preceding-sibling'](n)) o.push(...under(s, [s]).reverse()); return o; }, namespace: () => [] };
    const order = (l) => { const u = [...new Set(l)]; return u.length < 2 ? u : u.sort((a, b) => { if (a === b) return 0; const x = a.nodeType === 2 ? a.ownerElement : a, y = b.nodeType === 2 ? b.ownerElement : b; if (x === y) return a.nodeType === 2 ? (b.nodeType === 2 ? 0 : 1) : -1; return x.compareDocumentPosition(y) & 4 ? -1 : 1; }); };
    const FN = {
      last: (c) => c.n, position: (c) => c.i, count: (c, a) => a.length, name: (c, a) => ((n) => n ? n.nodeType === 1 ? n.localName : n.name || '' : '')(a ? a[0] : c.node), string: (c, a) => a === undefined ? txt(c.node) : str(a), concat: (c, ...a) => a.map(str).join(''), 'starts-with': (c, a, b) => str(a).startsWith(str(b)), contains: (c, a, b) => str(a).includes(str(b)), 'substring-before': (c, a, b) => { const s = str(a), i = s.indexOf(str(b)); return i < 0 ? '' : s.slice(0, i); }, 'substring-after': (c, a, b) => { const s = str(a), t = str(b), i = s.indexOf(t); return i < 0 ? '' : s.slice(i + t.length); },
      substring: (c, a, b, l) => { const f = Math.round(num(b)), e = l === undefined ? Infinity : f + Math.round(num(l)); return [...str(a)].filter((_, i) => i + 1 >= f && i + 1 < e).join(''); }, 'string-length': (c, a) => [...(a === undefined ? txt(c.node) : str(a))].length, 'normalize-space': (c, a) => (a === undefined ? txt(c.node) : str(a)).replace(/[ \t\r\n]+/g, ' ').replace(/^ | $/g, ''), translate: (c, a, b, d) => { const f = [...str(b)], t = [...str(d)]; return [...str(a)].map((x) => { const i = f.indexOf(x); return i < 0 ? x : t[i] ?? ''; }).join(''); },
      boolean: (c, a) => yes(a), not: (c, a) => !yes(a), true: () => true, false: () => false, lang: () => false, number: (c, a) => num(a === undefined ? [c.node] : a), sum: (c, a) => a.reduce((n, x) => n + num([x]), 0), floor: (c, a) => Math.floor(num(a)), ceiling: (c, a) => Math.ceil(num(a)), round: (c, a) => Math.round(num(a)), id: (c, a) => (Array.isArray(a) ? a.map(txt).join(' ') : str(a)).split(/\s+/).map((i) => i && document.getElementById(i)).filter(Boolean),
    }; FN['local-name'] = FN.name; FN['namespace-uri'] = (c, a) => (a ? a[0] : c.node)?.namespaceURI || '';
    const cmp = (op, a, b) => {
      if (Array.isArray(a) && Array.isArray(b)) return a.some((x) => b.some((y) => cmp(op, txt(x), txt(y)))); if (Array.isArray(b)) return cmp({ '<': '>', '>': '<', '<=': '>=', '>=': '<=' }[op] || op, b, a);
      if (Array.isArray(a)) return typeof b === 'boolean' ? cmp(op, yes(a), b) : a.some((x) => cmp(op, typeof b === 'number' ? num(txt(x)) : txt(x), b));
      if (op === '=' || op === '!=') { const r = typeof a === 'boolean' || typeof b === 'boolean' ? yes(a) === yes(b) : typeof a === 'number' || typeof b === 'number' ? num(a) === num(b) : a === b; return op === '=' ? r : !r; } const x = num(a), y = num(b); return op === '<' ? x < y : op === '>' ? x > y : op === '<=' ? x <= y : x >= y;
    };
    const parse = (src) => {
      const t = []; TOK.lastIndex = 0; let i = 0; while (/\S/.test(src.slice(TOK.lastIndex))) { const at = TOK.lastIndex, m = TOK.exec(src); if (!m) bad(src.slice(at)); t.push(m[1]); }
      const at = (x) => t[i] === x, eat = (x) => at(x) && (i++, true), need = (x) => { if (!eat(x)) bad(src); };
      const lv = [['or'], ['and'], ['=', '!='], ['<', '>', '<=', '>='], ['+', '-'], ['*', 'div', 'mod']];
      const bin = (k) => { if (k === lv.length) return neg(); let a = bin(k + 1); while (lv[k].includes(t[i])) { const op = t[i++], x = a, y = bin(k + 1); a = op === 'or' ? (c) => yes(x(c)) || yes(y(c)) : op === 'and' ? (c) => yes(x(c)) && yes(y(c)) : k < 4 ? (c) => cmp(op, x(c), y(c)) : (c) => { const p = num(x(c)), q = num(y(c)); return op === '+' ? p + q : op === '-' ? p - q : op === '*' ? p * q : op === 'div' ? p / q : p % q; }; } return a; };
      const neg = () => { if (eat('-')) { const a = neg(); return (c) => -num(a(c)); } let a = path(); while (eat('|')) { const x = a, y = path(); a = (c) => order([...x(c), ...y(c)]); } return a; };
      const preds = (f, back) => { const l = []; while (eat('[')) { l.push(bin(0)); need(']'); } return !l.length ? f : (c) => { let r = f(c); for (const p of l) r = r.filter((node, k) => { const v = p({ node, i: k + 1, n: r.length }); return typeof v === 'number' ? v === k + 1 : yes(v); }); return r; }; };
      const step = () => {
        if (eat('.')) return (c) => [c.node]; if (eat('..')) return (c) => up(c.node) ? [up(c.node)] : []; let ax = 'child'; if (eat('@')) ax = 'attribute'; else if (t[i + 1] === '::') { ax = t[i]; i += 2; if (!AXES[ax]) bad(src); }
        const n = t[i++]; let ok; if (n === undefined) bad(src); if (at('(') && ['text', 'node', 'comment', 'processing-instruction'].includes(n)) { i++; if (!at(')')) i++; need(')'); ok = n === 'text' ? (x) => x.nodeType === 3 : n === 'comment' ? (x) => x.nodeType === 8 : n === 'node' ? () => true : (x) => x.nodeType === 7; }
        else { if (!/^[\w*\u0080-\uffff]/.test(n)) bad(src); const w = n.split(':').pop(), kind = ax === 'attribute' ? 2 : 1, low = w.toLowerCase(); ok = w === '*' ? (x) => x.nodeType === kind : kind === 2 ? (x) => x.name === w || x.name === low || x.name === n : (x) => x.nodeType === 1 && (x.localName === w || x.localName === low && x.namespaceURI === 'http://www.w3.org/1999/xhtml'); }
        return preds((c) => AXES[ax](c.node).filter(ok));
      };
      const path = () => {
        let from = null, x = t[i]; if (x === undefined) bad(src);
        if (/^["']/.test(x)) { i++; const s = x.slice(1, -1); from = () => s; } else if (/^\d/.test(x)) { i++; const n = +x; from = () => n; } else if (eat('(')) { const e = bin(0); need(')'); from = preds(e); } else if (t[i + 1] === '(' && !['text', 'node', 'comment', 'processing-instruction'].includes(x)) { i += 2; const f = FN[x], a = []; if (!f) bad(x); while (!at(')')) { a.push(bin(0)); if (!eat(',')) break; } need(')'); from = preds((c) => f(c, ...a.map((y) => y(c)))); }
        const steps = []; if (!from) { if (at('/') || at('//')) { from = (c) => { let n = c.node; while (up(n)) n = up(n); return [n]; }; if (at('/') && (t[i + 1] === undefined || /^[)\]|=,!<>+]/.test(t[i + 1]) || ['and', 'or'].includes(t[i + 1]))) { i++; return from; } } else { from = (c) => [c.node]; steps.push(step()); } }
        while (at('/') || at('//')) { if (t[i++] === '//') steps.push((c) => AXES['descendant-or-self'](c.node)); steps.push(step()); }
        return !steps.length ? from : (c) => { let l = from(c); if (!Array.isArray(l)) bad(src); for (const s of steps) { const o = []; for (const node of l) o.push(...s({ node, i: 1, n: 1 })); l = l.length > 1 ? order(o) : o; } return order(l); };
      };
      const r = bin(0); if (i < t.length) bad(src); return r;
    };
    return (s, node) => { s = String(s); let f = cache.get(s); if (!f) { if (cache.size > 500) cache.clear(); cache.set(s, f = parse(s)); } return { v: f({ node, i: 1, n: 1 }), str, num, yes }; };
  })();
  class XPathResult {
    constructor(r, k) { if (!r) throw new TypeError('Illegal constructor'); const l = Array.isArray(r.v), t = k || (typeof r.v === 'number' ? 1 : typeof r.v === 'string' ? 2 : typeof r.v === 'boolean' ? 3 : 4); if (t > 3 && !l) throw new TypeError('Sonuç öğe listesi değil'); this.resultType = t; Object.defineProperties(this, { $r: { value: r }, $i: { value: 0, writable: true } }); }
    $k(...t) { if (!t.includes(this.resultType)) throw new TypeError('Sonuç başka türden'); return this.$r; } get numberValue() { const r = this.$k(1); return r.num(r.v); } get stringValue() { const r = this.$k(2); return r.str(r.v); } get booleanValue() { const r = this.$k(3); return r.yes(r.v); } get singleNodeValue() { return this.$k(8, 9).v[0] ?? null; } get snapshotLength() { return this.$k(6, 7).v.length; } get invalidIteratorState() { return false; } snapshotItem(i) { return this.$k(6, 7).v[i] ?? null; } iterateNext() { return this.$k(4, 5).v[this.$i++] ?? null; }
  }
  ['ANY_TYPE', 'NUMBER_TYPE', 'STRING_TYPE', 'BOOLEAN_TYPE', 'UNORDERED_NODE_ITERATOR_TYPE', 'ORDERED_NODE_ITERATOR_TYPE', 'UNORDERED_NODE_SNAPSHOT_TYPE', 'ORDERED_NODE_SNAPSHOT_TYPE', 'ANY_UNORDERED_NODE_TYPE', 'FIRST_ORDERED_NODE_TYPE'].forEach((n, i) => { XPathResult[n] = XPathResult.prototype[n] = i; });
  class XPathExpression { constructor(s) { Object.defineProperty(this, '$s', { value: s }); } evaluate(n, t = 0) { return new XPathResult(xpath(this.$s, n), t); } }
  class XPathEvaluator { createExpression(s) { return new XPathExpression(String(s)); } evaluate(s, n, r, t = 0) { return new XPathResult(xpath(s, n), t); } createNSResolver(n) { return n; } }
  for (const P of [Document.prototype, SideDocument.prototype]) for (const k of ['evaluate', 'createExpression', 'createNSResolver']) P[k] = XPathEvaluator.prototype[k];

  // ---- şifreleme (crypto.subtle): hesap Rust'ta ----
  const HASH = (h) => { const n = String(h?.name ?? h).toUpperCase(); if (!['SHA-1', 'SHA-256', 'SHA-384', 'SHA-512'].includes(n)) throw new DOMException('Bilinmeyen özet: ' + n, 'NotSupportedError'); return n; }, algo = (a) => ({ ...(typeof a === 'string' ? {} : a), name: String(a?.name ?? a) });
  const bytes = (b) => { const v = view(b); if (!v) throw new TypeError('ArrayBuffer bekleniyordu'); return v; }, no = (m, n = 'NotSupportedError') => { throw new DOMException(m, n); }, KNOWN = { 'HMAC': 'HMAC', 'AES-GCM': 'AES-GCM', 'PBKDF2': 'PBKDF2', 'HKDF': 'HKDF' };
  const named = (a) => KNOWN[a.name.toUpperCase()] || no('Desteklenmeyen yöntem: ' + a.name), b64 = { of: (b) => btoa(String.fromCharCode(...b)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''), to: (s) => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0)) };
  class CryptoKey { constructor() { throw new TypeError('Illegal constructor'); } }
  const keyOf = (raw, algorithm, extractable, usages) => { const k = Object.create(CryptoKey.prototype); Object.defineProperties(k, { $raw: { value: raw }, type: { value: 'secret', enumerable: true }, extractable: { value: !!extractable, enumerable: true }, algorithm: { value: algorithm, enumerable: true }, usages: { value: [...usages], enumerable: true } }); return k; };
  const uses = (k, a, u) => { if (!(k instanceof CryptoKey)) throw new TypeError('CryptoKey bekleniyordu'); if (k.algorithm.name !== named(a) || !k.usages.includes(u)) no('Anahtar bu iş için değil', 'InvalidAccessError'); return k.$raw; };
  const seal = (a, k, d, on) => { const n = named(a); let r; if (n === 'AES-GCM') { const t = a.tagLength ?? 128; if (t !== 128) no('Yalnızca 128 bitlik etiket'); if (bytes(a.iv).length !== 12) no('Yalnızca 12 baytlık iv'); r = N.seal(on, k, bytes(a.iv), d, a.additionalData ? bytes(a.additionalData) : new Uint8Array(0)); } else no('Şifreleme yöntemi değil'); if (r === null) no('İşlem başarısız', 'OperationError'); return r; };
  const bits = (a, k, n) => { const m = named(a); if (!n || n % 8) no('Uzunluk 8\'in katı olmalı', 'OperationError'); const r = m === 'PBKDF2' ? N.derive(m, HASH(a.hash), k, bytes(a.salt), new Uint8Array(0), a.iterations, n / 8) : m === 'HKDF' ? N.derive(m, HASH(a.hash), k, bytes(a.salt), bytes(a.info), 0, n / 8) : no('Türetme yöntemi değil'); if (r === null) no('Türetilemedi', 'OperationError'); return r; };
  const same = (a, b) => a.length === b.length && !a.reduce((n, x, i) => n | x ^ b[i], 0), BLOCK = { 'SHA-1': 64, 'SHA-256': 64, 'SHA-384': 128, 'SHA-512': 128 };
  class SubtleCrypto {
    async digest(a, d) { return N.digest(HASH(a), bytes(d)); }
    async importKey(f, d, a, x, u) {
      a = algo(a); const n = named(a); let raw; if (f === 'raw') raw = bytes(d).slice(); else if (f === 'jwk') { if (d.kty !== 'oct') no('Anahtar türü desteklenmiyor'); raw = b64.to(d.k); } else no('Anahtar biçimi desteklenmiyor');
      if (/^AES/.test(n) && ![16, 32].includes(raw.length)) no('AES anahtarı 128 ya da 256 bit olur', raw.length === 24 ? 'NotSupportedError' : 'DataError'); if (!u.length) no('Kullanım belirtilmeli', 'SyntaxError');
      return keyOf(raw, n === 'HMAC' ? { name: n, hash: { name: HASH(a.hash) }, length: raw.length * 8 } : /^AES/.test(n) ? { name: n, length: raw.length * 8 } : { name: n }, x, u);
    }
    async generateKey(a, x, u) { a = algo(a); const n = named(a); if (!u.length) no('Kullanım belirtilmeli', 'SyntaxError'); if (n === 'HMAC') { const h = HASH(a.hash), l = (a.length || BLOCK[h] * 8) / 8; return keyOf(new Uint8Array(N.rand(l)), { name: n, hash: { name: h }, length: l * 8 }, x, u); } if (!/^AES/.test(n) || ![128, 256].includes(a.length)) no('Anahtar üretilemez', 'OperationError'); return keyOf(new Uint8Array(N.rand(a.length / 8)), { name: n, length: a.length }, x, u); }
    async exportKey(f, k) { if (!k.extractable) no('Anahtar dışarı verilmez', 'InvalidAccessError'); if (f === 'raw') return k.$raw.slice().buffer; if (f !== 'jwk') no('Anahtar biçimi desteklenmiyor'); const n = k.algorithm.name; return { kty: 'oct', k: b64.of(k.$raw), alg: n === 'HMAC' ? 'HS' + k.algorithm.hash.name.slice(4) : `A${k.algorithm.length}${n.slice(4)}`, key_ops: [...k.usages], ext: true }; }
    async sign(a, k, d) { a = algo(a); const raw = uses(k, a, 'sign'); return N.hmac(k.algorithm.hash.name, raw, bytes(d)); }
    async verify(a, k, s, d) { a = algo(a); const raw = uses(k, a, 'verify'); return same(new Uint8Array(N.hmac(k.algorithm.hash.name, raw, bytes(d))), bytes(s)); }
    async encrypt(a, k, d) { a = algo(a); return seal(a, uses(k, a, 'encrypt'), bytes(d), true); }
    async decrypt(a, k, d) { a = algo(a); return seal(a, uses(k, a, 'decrypt'), bytes(d), false); }
    async deriveBits(a, k, n) { a = algo(a); return bits(a, uses(k, a, 'deriveBits'), n); }
    async deriveKey(a, k, t, x, u) { a = algo(a); t = algo(t); const n = t.length || (named(t) === 'HMAC' ? BLOCK[HASH(t.hash)] * 8 : 0); return this.importKey('raw', bits(a, uses(k, a, 'deriveKey'), n), t, x, u); }
    async wrapKey(f, k, w, a) { a = algo(a); const d = await this.exportKey(f, k); return seal(a, uses(w, a, 'wrapKey'), f === 'jwk' ? utf8.encode(JSON.stringify(d)) : bytes(d), true); }
    async unwrapKey(f, d, w, a, t, x, u) { a = algo(a); const r = seal(a, uses(w, a, 'unwrapKey'), bytes(d), false); return this.importKey(f, f === 'jwk' ? JSON.parse(plain.decode(r)) : r, t, x, u); }
  }
  if (isSecureContext) { const s = Object.create(SubtleCrypto.prototype); Object.defineProperty(crypto, 'subtle', { value: s, enumerable: true, configurable: true }); }
  give({ ByteLengthQueuingStrategy, CountQueuingStrategy, TextEncoderStream, CompressionStream, DecompressionStream, ImageBitmap, createImageBitmap, ElementInternals, XPathResult, XPathExpression, XPathEvaluator, CryptoKey, SubtleCrypto });
  CSS.registerProperty = (o) => { if (!/^--/.test(o?.name)) throw new DOMException('Özellik adı -- ile başlar', 'SyntaxError'); };

  // ---- IndexedDB: kayıtlar sayfa açık olduğu sürece bellekte durur ----
  const idb = (() => {
    const fail = (n, m = n) => new DOMException(m, n), stores_ = new Map(); // ad → { v, s: Map(depo), open: Set, wait: [] }
    const key = (k, deep = []) => {
      if (typeof k === 'number') { if (isNaN(k)) return undefined; return k; } if (typeof k === 'string') return k; if (k instanceof Date) return isNaN(+k) ? undefined : new Date(+k); if (k instanceof ArrayBuffer || ArrayBuffer.isView(k)) return view(k).slice().buffer;
      if (Array.isArray(k)) { if (deep.includes(k)) return undefined; const o = []; for (let i = 0; i < k.length; i++) { const x = key(k[i], [...deep, k]); if (x === undefined) return undefined; o.push(x); } return o; } return undefined;
    };
    const need = (k) => { const x = key(k); if (x === undefined) throw fail('DataError', 'Anahtar geçersiz'); return x; }, rank = (k) => typeof k === 'number' ? 1 : k instanceof Date ? 2 : typeof k === 'string' ? 3 : k instanceof ArrayBuffer ? 4 : 5;
    const cmp = (a, b) => {
      const x = rank(a), y = rank(b); if (x !== y) return x < y ? -1 : 1; if (x === 4) { a = new Uint8Array(a); b = new Uint8Array(b); }
      if (x >= 4) { for (let i = 0; i < a.length && i < b.length; i++) { const c = x === 4 ? Math.sign(a[i] - b[i]) : cmp(a[i], b[i]); if (c) return c; } return Math.sign(a.length - b.length); } if (x === 2) { a = +a; b = +b; } return a < b ? -1 : a > b ? 1 : 0;
    };
    // Sıralı listede yer: ilk `>=` (ya da `>`) olan
    const spot = (l, k, past = false) => { let a = 0, b = l.length; while (a < b) { const m = a + b >> 1, c = cmp(l[m].k, k); if (c < 0 || past && c === 0) a = m + 1; else b = m; } return a; };
    const dig = (v, p) => { if (p === '') return v; for (const n of p.split('.')) { if (v === null || v === undefined) return undefined; if (typeof v === 'string' && n === 'length') { v = v.length; continue; } if (v instanceof Blob && (n === 'size' || n === 'type')) { v = v[n]; continue; } if (!Object.hasOwn(Object(v), n)) return undefined; v = v[n]; } return v; };
    const by = (v, p) => { if (Array.isArray(p)) { const o = []; for (const q of p) { const k = key(dig(v, q)); if (k === undefined) return undefined; o.push(k); } return o; } return key(dig(v, p)); };
    const okPath = (p) => (Array.isArray(p) ? p.length && p.every((x) => okPath(x) && !Array.isArray(x)) : p === '' || String(p).split('.').every((x) => /^[\p{L}_$][\p{L}\p{N}_$]*$/u.test(x)));
    class DOMStringList2 extends Array { item(i) { return this[i] ?? null; } contains(x) { return this.includes(String(x)); } } const names = (l) => DOMStringList2.from([...l].sort((a, b) => a < b ? -1 : a > b ? 1 : 0));

    class IDBKeyRange {
      constructor(a, b, c, d) { this.lower = a; this.upper = b; this.lowerOpen = c; this.upperOpen = d; }
      static only(v) { v = need(v); return new IDBKeyRange(v, v, false, false); } static lowerBound(v, o = false) { return new IDBKeyRange(need(v), undefined, !!o, true); } static upperBound(v, o = false) { return new IDBKeyRange(undefined, need(v), true, !!o); }
      static bound(a, b, c = false, d = false) { a = need(a); b = need(b); const x = cmp(a, b); if (x > 0 || x === 0 && (c || d)) throw fail('DataError', 'Aralık geçersiz'); return new IDBKeyRange(a, b, !!c, !!d); }
      includes(k) { k = need(k); if (this.lower !== undefined) { const c = cmp(k, this.lower); if (c < 0 || c === 0 && this.lowerOpen) return false; } if (this.upper !== undefined) { const c = cmp(k, this.upper); if (c > 0 || c === 0 && this.upperOpen) return false; } return true; }
    }
    const range = (q, must) => { if (q instanceof IDBKeyRange) return q; if (q === undefined || q === null) { if (must) throw fail('DataError', 'Anahtar verilmedi'); return null; } return IDBKeyRange.only(q); };
    const ends = (l, r) => [r && r.lower !== undefined ? spot(l, r.lower, r.lowerOpen) : 0, r && r.upper !== undefined ? spot(l, r.upper, !r.upperOpen) : l.length];

    class IDBRequest extends EventTarget {
      constructor(source, tx) { super(); Object.defineProperties(this, { $s: { value: { done: false, r: undefined, e: null }, writable: true } }); this.source = source; this.transaction = tx; this.onsuccess = this.onerror = null; }
      get readyState() { return this.$s.done ? 'done' : 'pending'; } get result() { if (!this.$s.done) throw fail('InvalidStateError', 'İstek bitmedi'); return this.$s.r; } get error() { if (!this.$s.done) throw fail('InvalidStateError', 'İstek bitmedi'); return this.$s.e; }
    }
    class IDBOpenDBRequest extends IDBRequest { constructor() { super(null, null); this.onblocked = this.onupgradeneeded = null; } }
    const IDBVersionChangeEvent = evc('IDBVersionChangeEvent', Event, { oldVersion: 0, newVersion: null });
    // Olay önce isteğe, sonra işleme ve veri tabanına gider
    const bubble = (ev, l) => { let stop = false; const old = ev.stopPropagation.bind(ev); ev.stopPropagation = () => { stop = true; old(); }; let ok = true; for (const t of l) { if (!t || stop) break; ok = dispatch(t, ev) && ok; } return ok && !ev.defaultPrevented; };

    class IDBTransaction extends EventTarget {
      constructor(db, l, mode, up) { super(); this.db = db; this.mode = mode; this.error = null; this.durability = 'default'; this.oncomplete = this.onabort = this.onerror = null; Object.defineProperties(this, { $l: { value: l, writable: true }, $q: { value: [] }, $st: { value: 'wait', writable: true }, $undo: { value: [] }, $live: { value: true, writable: true }, $up: { value: up }, $os: { value: new Map() }, $want: { value: false, writable: true } }); }
      get objectStoreNames() { return names(this.$up ? this.db.$b.s.keys() : this.$l); }
      objectStore(n) { n = String(n); if (this.$st === 'end') throw fail('InvalidStateError', 'İşlem bitti'); const s = this.db.$b.s.get(n); if (!s || !this.$up && !this.$l.includes(n)) throw fail('NotFoundError', 'Depo yok: ' + n); let o = this.$os.get(s); if (!o) this.$os.set(s, o = new IDBObjectStore(s, this)); return o; }
      $ask(source, f) { if (this.$st === 'end' || !this.$live) throw fail('TransactionInactiveError', 'İşlem etkin değil'); const r = new IDBRequest(source, this); this.$q.push([r, f]); if (this.$st === 'run') this.$go(); return r; }
      $go() { if (this.$busy) return; Object.defineProperty(this, '$busy', { value: true, writable: true, configurable: true }); soon(() => this.$step()); }
      $step() {
        this.$busy = false; if (this.$st !== 'run') return; const n = this.$q.shift();
        if (!n) { this.$end(); return; }
        const [r, f] = n, s = r.$s; let bad = null; try { s.r = f(); s.e = null; } catch (e) { s.r = undefined; s.e = bad = e; } s.done = true; this.$live = true;
        const ok = bubble(bad ? new Event('error', { bubbles: true, cancelable: true }) : new Event('success'), bad ? [r, this, this.db] : [r]); if (bad && ok && this.$st !== 'end') { this.error = bad; this.abort(bad); return; }
        // İşleyicinin sözlerinde yapılan yeni istekler de bu işlemdendir; hiçbiri kalmayınca işlem biter
        this.$go();
      }
      commit() { if (this.$st === 'end') throw fail('InvalidStateError'); this.$want = true; this.$live = false; if (this.$st === 'run') this.$go(); }
      $end() { this.$st = 'end'; this.$live = false; this.$free(); dispatch(this, new Event('complete')); this.$after?.(true); }
      abort(why) {
        if (this.$st === 'end') throw fail('InvalidStateError', 'İşlem bitti'); this.$st = 'end'; this.$live = false; for (const f of this.$undo.splice(0).reverse()) f(); const l = this.$q.splice(0);
        soon(() => { for (const [r] of l) { r.$s.done = true; r.$s.e = fail('AbortError'); bubble(new Event('error', { bubbles: true, cancelable: true }), [r, this, this.db]); } this.$free(); bubble(new Event('abort', { bubbles: true }), [this, this.db]); this.$after?.(false); });
      }
      $free() { const b = this.db.$b, i = b.t.indexOf(this); if (i >= 0) b.t.splice(i, 1); turn(b); if (this.db.$close) shut(this.db); }
    }
    // Yazan işlem aynı depoları kullanan öncekileri bekler, okuyanlar birlikte çalışır
    const turn = (b) => { b.t.forEach((x, i) => { if (x.$st !== 'wait') return; if (b.t.slice(0, i).some((y) => (x.mode !== 'readonly' || y.mode !== 'readonly') && (y.$up || x.$up || y.$l.some((n) => x.$l.includes(n))))) return; x.$st = 'run'; x.$go(); }); };

    // Depo: { name, path, auto, no, l: [{k, v}], x: Map(dizin) }; dizin: { name, path, uniq, multi, l: [{k: dizin anahtarı, p: asıl anahtar, v}] }
    const place = (x, k, p) => { let a = spot(x.l, k); while (a < x.l.length && cmp(x.l[a].k, k) === 0 && cmp(x.l[a].p, p) < 0) a++; return a; };
    const keysOf = (x, v) => { const raw = !Array.isArray(x.path) && x.multi ? dig(v, x.path) : undefined; if (Array.isArray(raw)) { const o = []; for (const q of raw) { const k = key(q); if (k !== undefined && !o.some((y) => cmp(y, k) === 0)) o.push(k); } return o; } const k = by(v, x.path); return k === undefined ? [] : [k]; };
    const drop = (s, i) => { const [e] = s.l.splice(i, 1); for (const x of s.x.values()) x.l = x.l.filter((y) => y.e !== e); return e; };
    const add = (s, e) => { s.l.splice(spot(s.l, e.k), 0, e); for (const x of s.x.values()) for (const k of keysOf(x, e.v)) x.l.splice(place(x, k, e.k), 0, { k, p: e.k, e }); };
    const save = (tx, s) => { if (!tx.$undo.some((f) => f.$of === s)) { const l = s.l.slice(), no = s.no, x = [...s.x.values()].map((y) => [y, y.l.slice()]), f = () => { s.l = l; s.no = no; for (const [y, z] of x) y.l = z; }; f.$of = s; tx.$undo.push(f); } };
    const reader = (o, s, tx) => ({
      get: (q) => { const r = range(q, true); return tx.$ask(o, () => { const l = s().l, [a, b] = ends(l, r); return a < b ? clone((l[a].e || l[a]).v) : undefined; }); }, getKey: (q) => { const r = range(q, true); return tx.$ask(o, () => { const l = s().l, [a, b] = ends(l, r); return a < b ? l[a].e ? l[a].p : l[a].k : undefined; }); },
      all: (q, n, f) => { let back = null; if (q && typeof q === 'object' && !(q instanceof IDBKeyRange) && !(q instanceof Date) && !Array.isArray(q) && !(q instanceof ArrayBuffer) && !ArrayBuffer.isView(q)) { back = q.direction || 'next'; n = q.count; q = q.query; } const r = range(q); return tx.$ask(o, () => { const l = s().l, [a, b] = ends(l, r); let u = l.slice(a, b); if (back?.endsWith('unique')) u = u.filter((e, i) => !i || cmp(u[i - 1].k, e.k)); if (back?.startsWith('prev')) u.reverse(); return (n ? u.slice(0, n) : u).map(f); }); }, count: (q) => { const r = range(q); return tx.$ask(o, () => { const [a, b] = ends(s().l, r); return Math.max(b - a, 0); }); },
      cursor: (q, d, full) => { const r = range(q); if (!['next', 'nextunique', 'prev', 'prevunique'].includes(d)) throw new TypeError('Yön geçersiz'); const c = Object.create((full ? IDBCursorWithValue : IDBCursor).prototype), q0 = tx.$ask(o, () => c.$step()); Object.defineProperties(c, { $z: { value: { o, s, r, d, tx, q: q0, now: null, got: false, k: undefined, p: undefined, v: undefined, full } } }); return q0; },
    });
    class IDBCursor {
      get source() { return this.$z.o; } get direction() { return this.$z.d; } get key() { return this.$z.k; } get primaryKey() { return this.$z.p; } get request() { return this.$z.q; }
      $step(to, pk, n = 1) {
        const z = this.$z, l = z.s().l, [a, b] = ends(l, z.r), back = z.d.startsWith('prev'), uniq = z.d.endsWith('unique'); let i;
        const pos = (e) => e.e ? e.p : e.k, after = (e) => { const c = cmp(e.k, z.k) || (uniq ? 0 : cmp(pos(e), z.p)); return back ? c < 0 : c > 0; };
        for (i = back ? b - 1 : a; back ? i >= a : i < b; i += back ? -1 : 1) { const e = l[i]; if (z.now && !after(e)) continue; if (to !== undefined) { const c = cmp(e.k, to); if (back ? c > 0 : c < 0) continue; if (pk !== undefined && c === 0) { const d = cmp(pos(e), pk); if (back ? d > 0 : d < 0) continue; } } z.now = e; z.k = e.k; z.p = pos(e); if (--n <= 0) break; }
        if (back ? i < a : i >= b) { z.now = null; z.k = z.p = z.v = undefined; z.got = false; return null; }
        // Geriye doğru tek tek gidilirken aynı anahtarın ilki verilir
        if (back && uniq) { while (i > a && cmp(l[i - 1].k, z.k) === 0) i--; z.p = pos(l[i]); z.now = l[i]; } z.v = z.full ? clone((z.now.e || z.now).v) : undefined; z.got = true; return this;
      }
      $on(f) { const z = this.$z; if (z.tx.$st === 'end' || !z.tx.$live) throw fail('TransactionInactiveError'); if (!z.got) throw fail('InvalidStateError', 'İmleç ilerliyor ya da bitti'); z.got = false; z.q.$s.done = false; z.tx.$q.push([z.q, f]); z.tx.$go(); }
      continue(k) { const to = k === undefined ? undefined : need(k); if (to !== undefined) { const c = cmp(to, this.$z.k); if (this.$z.d.startsWith('prev') ? c >= 0 : c <= 0) throw fail('DataError', 'Anahtar geride kaldı'); } this.$on(() => this.$step(to)); } advance(n) { if (!(n > 0)) throw new TypeError('Sayı artı olmalı'); this.$on(() => this.$step(undefined, undefined, n)); }
      continuePrimaryKey(k, p) { this.$on(() => this.$step(need(k), need(p))); }
      update(v) { const z = this.$z, s = z.o instanceof IDBIndex ? z.o.objectStore : z.o; if (!z.got) throw fail('InvalidStateError'); if (s.keyPath !== null) { const k = by(v, s.keyPath); if (k === undefined || cmp(k, z.p)) throw fail('DataError', 'Anahtar değiştirilemez'); } return s.$put(v, s.keyPath === null ? z.p : undefined, true, this); } delete() { const z = this.$z, s = z.o instanceof IDBIndex ? z.o.objectStore : z.o; if (!z.got) throw fail('InvalidStateError'); return s.$del(IDBKeyRange.only(z.p), this); }
    }
    class IDBCursorWithValue extends IDBCursor { get value() { return this.$z.v; } }
    class IDBObjectStore {
      constructor(s, tx) { Object.defineProperties(this, { $s: { value: s }, $x: { value: new Map() } }); this.transaction = tx; Object.defineProperty(this, '$r', { value: reader(this, () => s, tx) }); }
      get name() { return this.$s.name; } set name(n) { this.$up(); n = String(n); const m = this.transaction.db.$b.s, s = this.$s, o = s.name; if (n === o) return; if (m.has(n)) throw fail('ConstraintError'); m.delete(o); m.set(n, s); s.name = n; this.transaction.$undo.push(() => { m.delete(n); s.name = o; m.set(o, s); }); } get keyPath() { return this.$s.path; } get autoIncrement() { return this.$s.auto; } get indexNames() { return names(this.$s.x.keys()); }
      $up() { if (!this.transaction.$up) throw fail('InvalidStateError', 'Yalnızca sürüm değişirken'); if (this.transaction.$st === 'end') throw fail('TransactionInactiveError'); } $w() { if (this.transaction.mode === 'readonly') throw fail('ReadOnlyError', 'İşlem yalnızca okur'); }
      $put(v, k, over, src) {
        this.$w(); const s = this.$s, tx = this.transaction; if (tx.$st === 'end' || !tx.$live) throw fail('TransactionInactiveError'); v = clone(v); if (s.path !== null && k !== undefined) throw fail('DataError', 'Anahtar değerin içinde'); let id = k === undefined ? undefined : need(k);
        if (s.path !== null) { id = by(v, s.path); if (id === undefined && (!s.auto || dig(v, s.path) !== undefined || typeof v !== 'object' || v === null)) throw fail('DataError', 'Değerde anahtar yok'); } else if (id === undefined && !s.auto) throw fail('DataError', 'Anahtar verilmedi');
        return tx.$ask(src || this, () => {
          save(tx, s); let p = id; if (p === undefined) { p = s.no++; if (s.path !== null) { const n = s.path.split('.'); let o = v; for (const x of n.slice(0, -1)) o = o[x] ??= {}; o[n[n.length - 1]] = p; } } else if (s.auto && typeof p === 'number' && p >= s.no) s.no = Math.floor(p) + 1;
          const i = spot(s.l, p), had = i < s.l.length && cmp(s.l[i].k, p) === 0; if (had && !over) throw fail('ConstraintError', 'Anahtar zaten var');
          for (const x of s.x.values()) if (x.uniq) for (const y of keysOf(x, v)) { const [a, b] = ends(x.l, IDBKeyRange.only(y)); for (let j = a; j < b; j++) if (cmp(x.l[j].p, p)) throw fail('ConstraintError', 'Dizinde aynı anahtar var: ' + x.name); }
          if (had) drop(s, i); add(s, { k: p, v }); return p;
        });
      }
      $del(q, src) { this.$w(); const r = range(q, true), s = this.$s; return this.transaction.$ask(src || this, () => { save(this.transaction, s); const [a, b] = ends(s.l, r); if (b <= a) return; const gone = new Set(s.l.splice(a, b - a)); for (const x of s.x.values()) x.l = x.l.filter((y) => !gone.has(y.e)); }); }
      put(v, k) { return this.$put(v, k, true); } add(v, k) { return this.$put(v, k, false); } delete(q) { return this.$del(q); } clear() { this.$w(); const s = this.$s; return this.transaction.$ask(this, () => { save(this.transaction, s); s.l = []; for (const x of s.x.values()) x.l = []; }); }
      get(q) { return this.$r.get(q); } getKey(q) { return this.$r.getKey(q); } getAll(q, n) { return this.$r.all(q, n, (e) => clone(e.v)); } getAllKeys(q, n) { return this.$r.all(q, n, (e) => e.k); } count(q) { return this.$r.count(q); } openCursor(q, d = 'next') { return this.$r.cursor(q, d, true); } openKeyCursor(q, d = 'next') { return this.$r.cursor(q, d, false); }
      index(n) { n = String(n); const x = this.$s.x.get(n); if (!x) throw fail('NotFoundError', 'Dizin yok: ' + n); let i = this.$x.get(x); if (!i) this.$x.set(x, i = new IDBIndex(this, x)); return i; }
      createIndex(n, path, o = {}) {
        this.$up(); n = String(n); const s = this.$s, tx = this.transaction; if (s.x.has(n)) throw fail('ConstraintError', 'Dizin zaten var'); if (!okPath(path)) throw fail('SyntaxError', 'Yol geçersiz'); const x = { name: n, path: Array.isArray(path) ? path.map(String) : String(path), uniq: !!o?.unique, multi: !!o?.multiEntry, l: [] };
        for (const e of s.l) for (const k of keysOf(x, e.v)) x.l.splice(place(x, k, e.k), 0, { k, p: e.k, e }); if (x.uniq && x.l.some((y, i) => i && cmp(x.l[i - 1].k, y.k) === 0)) soon(() => { if (tx.$st !== 'end') { tx.error = fail('ConstraintError'); tx.abort(); } }); s.x.set(n, x); tx.$undo.push(() => s.x.delete(n)); return this.index(n);
      }
      deleteIndex(n) { this.$up(); n = String(n); const x = this.$s.x.get(n); if (!x) throw fail('NotFoundError'); this.$s.x.delete(n); this.transaction.$undo.push(() => this.$s.x.set(n, x)); }
    }
    class IDBIndex {
      constructor(o, x) { this.objectStore = o; Object.defineProperties(this, { $s: { value: x }, $r: { value: reader(this, () => x, o.transaction) } }); } get name() { return this.$s.name; } get keyPath() { return this.$s.path; } get unique() { return this.$s.uniq; } get multiEntry() { return this.$s.multi; }
      get(q) { return this.$r.get(q); } getKey(q) { return this.$r.getKey(q); } getAll(q, n) { return this.$r.all(q, n, (e) => clone(e.e.v)); } getAllKeys(q, n) { return this.$r.all(q, n, (e) => e.p); } count(q) { return this.$r.count(q); } openCursor(q, d = 'next') { return this.$r.cursor(q, d, true); } openKeyCursor(q, d = 'next') { return this.$r.cursor(q, d, false); }
    }
    class IDBDatabase extends EventTarget {
      constructor(n, b, tx) { super(); this.name = n; Object.defineProperties(this, { $b: { value: b }, $v: { value: b.v, writable: true }, $close: { value: false, writable: true }, $up: { value: null, writable: true } }); this.onversionchange = this.onclose = this.onabort = this.onerror = null; } get version() { return this.$v; } get objectStoreNames() { return names(this.$b.s.keys()); }
      transaction(l, mode = 'readonly') { if (this.$close) throw fail('InvalidStateError', 'Veri tabanı kapandı'); if (this.$up) throw fail('InvalidStateError', 'Sürüm değişiyor'); l = typeof l === 'string' ? [l] : [...new Set([...l].map(String))]; if (!l.length) throw fail('InvalidAccessError'); for (const n of l) if (!this.$b.s.has(n)) throw fail('NotFoundError', 'Depo yok: ' + n); if (mode !== 'readonly' && mode !== 'readwrite') throw new TypeError('Kip geçersiz'); const t = new IDBTransaction(this, l, mode, false); this.$b.t.push(t); soon(() => turn(this.$b)); return t; }
      $chk() { if (!this.$up) throw fail('InvalidStateError', 'Yalnızca sürüm değişirken'); if (this.$up.$st === 'end') throw fail('TransactionInactiveError'); return this.$up; }
      createObjectStore(n, o = {}) { const tx = this.$chk(), m = this.$b.s; n = String(n); const path = o?.keyPath ?? null; if (path !== null && !okPath(path)) throw fail('SyntaxError', 'Yol geçersiz'); if (m.has(n)) throw fail('ConstraintError', 'Depo zaten var'); if (o?.autoIncrement && (path === '' || Array.isArray(path))) throw fail('InvalidAccessError'); m.set(n, { name: n, path: path === null ? null : Array.isArray(path) ? path.map(String) : String(path), auto: !!o?.autoIncrement, no: 1, l: [], x: new Map() }); tx.$undo.push(() => m.delete(n)); return tx.objectStore(n); }
      deleteObjectStore(n) { const tx = this.$chk(), m = this.$b.s; n = String(n); const s = m.get(n); if (!s) throw fail('NotFoundError'); m.delete(n); tx.$undo.push(() => m.set(n, s)); } close() { this.$close = true; shut(this); }
    }
    const shut = (d) => { const b = d.$b; if (b.t.some((t) => t.db === d)) return; b.open.delete(d); const f = b.wait[0]; if (f) soon(f); };
    const base = (n) => { let b = stores_.get(n); if (!b) stores_.set(n, b = { v: 0, s: new Map(), open: new Set(), t: [], wait: [] }); return b; };
    // Açma ve silme istekleri sırayla; sürüm değişikliği öteki bağlantıların kapanmasını bekler
    const line = (b, job) => { let told = false, over = false; const run = () => { if (!over && b.wait[0] === run && job(told, () => { told = true; })) { over = true; b.wait.shift(); if (b.wait[0]) soon(b.wait[0]); } }; b.wait.push(run); if (b.wait.length === 1) soon(run); };
    const settle_ = (r, v, e) => { r.$s.done = true; r.$s.r = v; r.$s.e = e || null; }, clear_ = (b, r, v, told, tell) => { if (![...b.open].length) return true; if (!told) { tell(); for (const d of [...b.open]) if (!d.$close) dispatch(d, new IDBVersionChangeEvent('versionchange', { oldVersion: b.v, newVersion: v })); if (b.open.size) dispatch(r, new IDBVersionChangeEvent('blocked', { oldVersion: b.v, newVersion: v })); } return !b.open.size; };
    class IDBFactory {
      open(n, v) {
        if (!arguments.length) throw new TypeError('Ad verilmedi'); if (v !== undefined && !((v = Math.floor(+v)) >= 1 && v <= Number.MAX_SAFE_INTEGER)) throw new TypeError('Sürüm geçersiz'); n = String(n); const b = base(n), r = new IDBOpenDBRequest();
        line(b, (told, tell) => {
          const to = v ?? (b.v || 1); if (to < b.v) { settle_(r, undefined, fail('VersionError', `İstenen sürüm (${to}) eldekinden (${b.v}) küçük`)); dispatch(r, new Event('error', { bubbles: true, cancelable: true })); return true; }
          if (to === b.v) { const d = new IDBDatabase(n, b); b.open.add(d); settle_(r, d); dispatch(r, new Event('success')); return true; }
          if (!clear_(b, r, to, told, tell)) return false; const old = b.v, d = new IDBDatabase(n, b); b.v = d.$v = to; b.open.add(d); const tx = new IDBTransaction(d, [], 'versionchange', true); d.$up = tx; b.t.push(tx); tx.$undo.push(() => { b.v = old; d.$v = old; }); settle_(r, d); r.transaction = tx;
          tx.$after = (ok) => { d.$up = null; r.transaction = null; if (ok && !d.$close) { settle_(r, d); dispatch(r, new Event('success')); } else { d.$close = true; shut(d); settle_(r, undefined, tx.error || fail('AbortError')); dispatch(r, new Event('error', { bubbles: true, cancelable: true })); } };
          dispatch(r, new IDBVersionChangeEvent('upgradeneeded', { oldVersion: old, newVersion: to })); if (tx.$st !== 'end') turn(b); return true;
        }); return r;
      }
      deleteDatabase(n) { n = String(n); const b = base(n), r = new IDBOpenDBRequest(); line(b, (told, tell) => { if (!clear_(b, r, null, told, tell)) return false; const old = b.v; b.v = 0; b.s = new Map(); settle_(r, undefined); dispatch(r, new IDBVersionChangeEvent('success', { oldVersion: old, newVersion: null })); return true; }); return r; }
      async databases() { return [...stores_].filter(([, b]) => b.v).map(([name, b]) => ({ name, version: b.v })); } cmp(a, b) { return cmp(need(a), need(b)); }
    }
    return { indexedDB: Object.create(IDBFactory.prototype), IDBFactory, IDBDatabase, IDBObjectStore, IDBIndex, IDBCursor, IDBCursorWithValue, IDBTransaction, IDBRequest, IDBOpenDBRequest, IDBKeyRange, IDBVersionChangeEvent };
  })();
  give(idb);
  }
  // Siteler bir yeteneği `'signal' in AbortController.prototype` diye arar. Burada bu alanlar nesnenin kendisinde durduğundan
  // sınıfa da adları konur; nesne kendi değerini yine kendisinde taşır
  for (const l of [
    'AbortController signal|AbortSignal aborted reason|Animation effect timeline id playbackRate playState startTime currentTime pending replaceState finished ready|AnimationEvent animationName|Attr ownerElement name',
    'BaseAudioContext sampleRate destination listener|Blob type size|BlobEvent data|BroadcastChannel name|ByteLengthQueuingStrategy highWaterMark|CSSRule cssText parentStyleSheet parentRule',
    'CSSStyleSheet disabled type title media parentStyleSheet ownerRule',
    'CanvasRenderingContext2D canvas fillStyle strokeStyle globalAlpha globalCompositeOperation lineWidth lineCap lineJoin miterLimit lineDashOffset font textAlign textBaseline direction imageSmoothingEnabled imageSmoothingQuality shadowBlur shadowColor shadowOffsetX shadowOffsetY filter letterSpacing fontKerning',
    'ClipboardEvent clipboardData|CloseEvent code reason wasClean|CommandEvent source command|CompositionEvent data|CountQueuingStrategy highWaterMark|Crypto subtle|DOMException code|DOMPointReadOnly x y z w|DOMQuad p1 p2 p3 p4',
    'DOMRect left x top y width height right bottom|DataTransfer dropEffect effectAllowed files items|DeviceMotionEvent acceleration accelerationIncludingGravity rotationRate interval|DeviceOrientationEvent alpha beta gamma absolute',
    'DragEvent dataTransfer|ElementInternals states|ErrorEvent message filename lineno colno error|Event type bubbles cancelable composed defaultPrevented srcElement currentTarget target timeStamp eventPhase',
    'File type size name lastModified webkitRelativePath|FileReader readyState error result',
    'FontFace family style weight stretch unicodeRange variant featureSettings variationSettings display ascentOverride descentOverride lineGapOverride status loaded|FontFaceSetLoadEvent fontfaces|FormDataEvent formData',
    'HashChangeEvent oldURL newURL|ImageData width height data colorSpace|InputEvent data inputType|IntersectionObserver root rootMargin thresholds|KeyboardEvent key code keyCode charCode repeat location isComposing',
    'KeyframeEffect target pseudoElement composite|MediaEncryptedEvent initDataType initData|MediaMetadata title artist album artwork|MediaQueryList media|MediaQueryListEvent media matches|MediaSource sourceBuffers activeSourceBuffers',
    'MessageChannel port1 port2|MessageEvent data origin source ports|MimeTypeArray length|MouseEvent ctrlKey shiftKey altKey metaKey clientX clientY pageX pageY screenX screenY x y button buttons which relatedTarget movementX movementY',
    'NamedNodeMap length|NodeIterator root referenceNode|PageTransitionEvent persisted|PerformanceEntry name entryType startTime duration|PerformanceMark detail|PerformanceMeasure detail|PerformanceNavigation type',
    'PerformanceNavigationTiming initiatorType nextHopProtocol workerStart redirectStart redirectEnd fetchStart domainLookupStart domainLookupEnd connectStart connectEnd secureConnectionStart requestStart responseStart responseEnd transferSize encodedBodySize decodedBodySize responseStatus serverTiming unloadEventStart unloadEventEnd type redirectCount activationStart',
    'PerformanceTiming navigationStart fetchStart domainLookupStart domainLookupEnd connectStart connectEnd secureConnectionStart requestStart responseStart responseEnd domLoading unloadEventStart unloadEventEnd redirectStart redirectEnd domInteractive domContentLoadedEventStart domContentLoadedEventEnd domComplete loadEventStart loadEventEnd',
    'PluginArray length|PointerEvent pointerId pointerType isPrimary width height pressure tangentialPressure tiltX tiltY twist altitudeAngle azimuthAngle|PopStateEvent state|ProgressEvent lengthComputable loaded total',
    'PromiseRejectionEvent promise reason|Request url method headers signal credentials mode cache redirect referrer referrerPolicy integrity keepalive destination|Response status statusText headers url redirected type',
    'ScreenOrientation type angle|SourceBuffer updating appendWindowStart appendWindowEnd|SourceBufferList length|SpeechSynthesisUtterance text lang voice volume rate pitch|StorageEvent key|SubmitEvent submitter',
    'TextEncoderStream readable writable encoding|TextMetrics width actualBoundingBoxLeft actualBoundingBoxRight actualBoundingBoxAscent actualBoundingBoxDescent fontBoundingBoxAscent fontBoundingBoxDescent',
    'TextTrack kind label language id mode cues activeCues|TextTrackCue startTime endTime id pauseOnExit|ToggleEvent oldState newState source',
    'Touch clientX clientY pageX pageY screenX screenY radiusX radiusY rotationAngle force identifier target|TouchEvent touches targetTouches changedTouches|TrackEvent track|TransformStream readable writable|TransitionEvent propertyName',
    'TreeWalker currentNode root whatToShow filter|UIEvent view detail|VisualViewport width height scale offsetLeft offsetTop pageLeft pageTop|WheelEvent deltaX deltaY deltaMode|WritableStream locked',
    'XMLHttpRequest status responseURL statusText responseType timeout withCredentials upload|XPathResult resultType',
  ].join('|').split('|')) { const [n, ...k] = l.split(' '), p = G[n]?.prototype; if (p) for (const x of k) if (!(x in p)) Object.defineProperty(p, x, { value: undefined, writable: true, configurable: true }); }
