/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
  // +Fire: parça parça gelen ağ yanıtları, video ve ses. fire.js'nin içine konur, oradaki ve dom.js'deki her şeyi görür.

  // ---- metin ve bayt ----
  const view = (b) => (b instanceof ArrayBuffer ? new Uint8Array(b) : ArrayBuffer.isView(b) ? new Uint8Array(b.buffer, b.byteOffset, b.byteLength) : null);
  const join = (l) => { if (l.length === 1) return l[0]; const r = new Uint8Array(l.reduce((n, x) => n + x.length, 0)); let i = 0; for (const x of l) { r.set(x, i); i += x.length; } return r; };
  class TextEncoder2 { get encoding() { return 'utf-8'; } encode(s = '') { s = String(s); return s ? new Uint8Array(N.encode(s)) : new Uint8Array(0); } encodeInto(s, d) { let i = 0, n = 0; for (const c of String(s)) { const b = this.encode(c); if (n + b.length > d.length) break; d.set(b, n); n += b.length; i += c.length; } return { read: i, written: n }; } }
  class TextDecoder2 {
    constructor(l = 'utf-8', o = {}) { const n = N.charset(String(l).trim()); if (!n) throw new RangeError('Bilinmeyen kodlama: ' + l); this.encoding = n; this.fatal = !!(o && o.fatal); this.ignoreBOM = !!(o && o.ignoreBOM); Object.defineProperty(this, '$_t', { value: null, writable: true }); }
    decode(b, o) {
      let a = b === undefined || b === null ? new Uint8Array(0) : view(b); if (!a) throw new TypeError('ArrayBuffer bekleniyordu');
      if (this.$_t) { a = join([this.$_t, a]); this.$_t = null; }
      if (o && o.stream && this.encoding === 'utf-8') { let i = a.length - 1, k = 0; while (i >= 0 && k < 3 && (a[i] & 0xc0) === 0x80) { i--; k++; } const c = i >= 0 ? a[i] : 0, need = c >= 0xf0 ? 4 : c >= 0xe0 ? 3 : c >= 0xc0 ? 2 : 1; if (need > k + 1) { this.$_t = a.slice(i); a = a.subarray(0, i); } }
      if (!a.length) return ''; const s = N.decode(this.encoding, a, this.fatal); if (s === null) throw new TypeError('Metin bozuk'); return !this.ignoreBOM && s.charCodeAt(0) === 0xfeff ? s.slice(1) : s;
    }
  }
  const utf8 = new TextEncoder2(), plain = new TextDecoder2();

  // ---- akışlar ----
  class ReadableStream {
    constructor(src = {}) {
      const s = this.$kz = { q: [], w: [], src, st: 'open', err: null, close: false, busy: false, r: null, used: false };
      const c = s.c = { get desiredSize() { return s.st === 'error' ? null : s.st === 'closed' ? 0 : 1 - s.q.length; }, enqueue: (v) => { if (s.st !== 'open' || s.close) throw new TypeError('Akış kapalı'); const w = s.w.shift(); if (w) w[0]({ value: v, done: false }); else s.q.push(v); }, close: () => { if (s.st !== 'open' || s.close) throw new TypeError('Akış kapalı'); s.close = true; this.$end(); }, error: (e) => { if (s.st !== 'open') return; s.st = 'error'; s.err = e; s.q = []; for (const w of s.w.splice(0)) w[1](e); if (s.r) s.r.$no(e); } };
      Promise.resolve(src.start && src.start(c)).then(() => { s.ready = true; this.$pull(); }, (e) => c.error(e));
    }
    $end() { const s = this.$kz; if (s.close && !s.q.length && s.st === 'open') { s.st = 'closed'; for (const w of s.w.splice(0)) w[0]({ value: undefined, done: true }); if (s.r) s.r.$ok(); } }
    $pull() { const s = this.$kz; if (!s.ready || s.busy || s.st !== 'open' || s.close || !s.src.pull || !(s.w.length || !s.q.length)) return; s.busy = true; Promise.resolve().then(() => s.src.pull(s.c)).then(() => { s.busy = false; if (s.w.length) this.$pull(); }, (e) => s.c.error(e)); }
    $read() { const s = this.$kz; s.used = true; if (s.q.length) { const v = s.q.shift(); this.$end(); this.$pull(); return Promise.resolve({ value: v, done: false }); } if (s.st === 'closed') return Promise.resolve({ value: undefined, done: true }); if (s.st === 'error') return Promise.reject(s.err); const p = new Promise((a, b) => s.w.push([a, b])); this.$pull(); return p; }
    get locked() { return !!this.$kz.r; } getReader() { if (this.$kz.r) throw new TypeError('Akış başkası tarafından okunuyor'); return new ReadableStreamDefaultReader(this); }
    cancel(r) { const s = this.$kz; if (s.st === 'open') { s.q = []; s.close = true; this.$end(); try { return Promise.resolve(s.src.cancel && s.src.cancel(r)).then(() => {}); } catch (e) { return Promise.reject(e); } } return Promise.resolve(); }
    tee() { const r = this.getReader(), out = [[], []].map(() => { let c; const s = new ReadableStream({ start: (x) => { c = x; } }); return [s, c]; }); (async () => { try { for (;;) { const { value, done } = await r.read(); for (const [, c] of out) try { done ? c.close() : c.enqueue(value); } catch {} if (done) return; } } catch (e) { out.forEach(([, c]) => c.error(e)); } })(); return out.map((o) => o[0]); }
    async pipeTo(w) { const r = this.getReader(), t = w.getWriter(); try { for (;;) { const { value, done } = await r.read(); if (done) break; await t.write(value); } await t.close(); } catch (e) { t.abort && t.abort(e).catch(() => {}); throw e; } } pipeThrough(t) { this.pipeTo(t.writable).catch(() => {}); return t.readable; }
    async *[Symbol.asyncIterator]() { const r = this.getReader(); try { for (;;) { const { value, done } = await r.read(); if (done) return; yield value; } } finally { r.releaseLock(); } } values() { return this[Symbol.asyncIterator](); }
    static from(l) { const i = (l[Symbol.asyncIterator] || l[Symbol.iterator]).call(l); return new ReadableStream({ pull: async (c) => { const { value, done } = await i.next(); done ? c.close() : c.enqueue(value); } }); }
  }
  class ReadableStreamDefaultReader { constructor(s) { Object.defineProperty(this, '$_s', { value: s, writable: true }); s.$kz.r = this; this.closed = new Promise((a, b) => { Object.defineProperties(this, { $ok: { value: a }, $no: { value: b } }); }); this.closed.catch(() => {}); if (s.$kz.st === 'closed') this.$ok(); else if (s.$kz.st === 'error') this.$no(s.$kz.err); } read() { return this.$_s ? this.$_s.$read() : Promise.reject(new TypeError('Okuyucu bırakıldı')); } releaseLock() { if (this.$_s) { this.$_s.$kz.r = null; this.$_s = null; } } cancel(r) { return this.$_s ? this.$_s.cancel(r) : Promise.reject(new TypeError('Okuyucu bırakıldı')); } }
  class WritableStream { constructor(k = {}) { Object.defineProperty(this, '$_k', { value: k }); this.$_q = Promise.resolve(k.start && k.start({ error: () => {} })); this.locked = false; } getWriter() { this.locked = true; const s = this, k = this.$_k, run = (f) => (s.$_q = s.$_q.then(f)); return { ready: Promise.resolve(), closed: new Promise(() => {}), desiredSize: 1, write: (v) => run(() => k.write && k.write(v, {})), close: () => run(() => k.close && k.close()), abort: (e) => run(() => k.abort && k.abort(e)), releaseLock() { s.locked = false; } }; } close() { return this.getWriter().close(); } abort(e) { return this.getWriter().abort(e); } }
  class TransformStream { constructor(t = {}) { let c; this.readable = new ReadableStream({ start: (x) => { c = x; } }); const k = { enqueue: (v) => c.enqueue(v), terminate: () => c.close(), error: (e) => c.error(e) }; this.writable = new WritableStream({ start: () => t.start && t.start(k), write: async (v) => { try { await (t.transform ? t.transform(v, k) : c.enqueue(v)); } catch (e) { c.error(e); throw e; } }, close: async () => { try { if (t.flush) await t.flush(k); } catch (e) { c.error(e); throw e; } try { c.close(); } catch {} }, abort: (e) => c.error(e) }); } }
  class TextDecoderStream extends TransformStream { constructor(l, o) { const d = new TextDecoder2(l, o); super({ transform: (v, c) => { const s = d.decode(v, { stream: true }); if (s) c.enqueue(s); }, flush: (c) => { const s = d.decode(); if (s) c.enqueue(s); } }); } }

  // ---- ağ ----
  const flows = new Map(); let flowNo = FIRST_NO;
  const bodyOf = (b) => {
    if (b === null || b === undefined) return [null, '']; if (typeof b === 'string') return [utf8.encode(b), 'text/plain;charset=UTF-8']; const v = view(b); if (v) return [v, '']; if (b instanceof Blob) return [b.$_b, b.type];
    if (b instanceof URLSearchParams) return [utf8.encode(b.toString()), 'application/x-www-form-urlencoded;charset=UTF-8'];
    if (b instanceof FormData) { const m = '----Kizil' + Math.random().toString(36).slice(2) + Date.now().toString(36), q = (s) => String(s).replace(/"/g, '%22').replace(/\r?\n/g, '%0D%0A'), l = []; for (const [k, x] of b) l.push(utf8.encode(`--${m}\r\nContent-Disposition: form-data; name="${q(k)}"${x instanceof Blob ? `; filename="${q(x.name || 'blob')}"\r\nContent-Type: ${x.type || 'application/octet-stream'}` : ''}\r\n\r\n`), x instanceof Blob ? x.$_b : utf8.encode(x), utf8.encode('\r\n')); l.push(utf8.encode(`--${m}--\r\n`)); return [join(l), 'multipart/form-data; boundary=' + m]; }
    return [utf8.encode(String(b)), 'text/plain;charset=UTF-8'];
  };
  // f(tür, …): 'head' durum adres başlıklar | 'data' baytlar | 'end' | 'fail' neden
  const flow = (method, url, headers, body, f) => { const i = ++flowNo, [b, t] = bodyOf(body), h = []; let ct = ''; headers.forEach((v, k) => { if (k === 'content-type') ct = v; else h.push(k + ': ' + v); }); flows.set(i, f); N.send(i, method, url, h.join('\n'), ct || t, b); return i; };
  const stopFlow = (i) => { if (flows.delete(i)) N.cut(i); };
  // Gelen gövde: her okuyan kendi yerinden okur; tek okuyan varsa okunan parça bırakılır
  class Pipe { constructor() { this.l = []; this.done = false; this.err = null; this.w = []; this.n = 1; this.stop = null; } go() { for (const f of this.w.splice(0)) f(); } put(b) { this.l.push(b); this.go(); } end(e) { if (this.done) return; this.done = true; this.err = e || null; this.go(); } async at(i) { for (;;) { if (i < this.l.length) { const v = this.l[i]; if (this.n === 1) this.l[i] = null; return v; } if (this.done) { if (this.err) throw this.err; return null; } await new Promise((r) => this.w.push(r)); } } }
  const PIPE = Symbol();
  const bodied = (C) => { tell(C.prototype, {
    $set(b, type) { let p = null; if (b instanceof Pipe) p = b; else if (b instanceof ReadableStream) { p = new Pipe(); const r = b.getReader(); (async () => { try { for (;;) { const { value, done } = await r.read(); if (done) break; p.put(typeof value === 'string' ? utf8.encode(value) : view(value)); } p.end(); } catch (e) { p.end(e); } })(); } else { const [v, t] = bodyOf(b); if (v) { p = new Pipe(); if (v.length) p.put(v); p.end(); if (t && type && !this.headers.has('content-type')) this.headers.set('content-type', t); } } Object.defineProperties(this, { [PIPE]: { value: p, writable: true }, $_i: { value: 0, writable: true }, $used: { value: false, writable: true }, $_s: { value: null, writable: true } }); },
    get body() { const p = this[PIPE]; if (!p) return null; return this.$_s ||= new ReadableStream({ pull: async (c) => { const v = await p.at(this.$_i); if (v) { this.$_i++; c.enqueue(v); } else c.close(); }, cancel: () => p.stop && p.stop() }); }, get bodyUsed() { return this.$used || !!(this.$_s && this.$_s.$kz.used); },
    async $all() { if (this.bodyUsed) throw new TypeError('Gövde zaten okundu'); const p = this[PIPE]; if (!p) return new Uint8Array(0); this.$used = true; const l = []; for (let v; (v = await p.at(this.$_i)); this.$_i++) l.push(v); return join(l); },
    async text() { return plain.decode(await this.$all()); }, async json() { return JSON.parse(await this.text()); }, async bytes() { return this.$all(); }, async arrayBuffer() { const b = await this.$all(); return b.byteLength === b.buffer.byteLength ? b.buffer : b.slice().buffer; }, async blob() { return new Blob([await this.$all()], { type: this.headers.get('content-type') || '' }); },
    async formData() { const f = new FormData(); for (const [k, v] of new URLSearchParams(await this.text())) f.append(k, v); return f; }, $twin(o) { const p = this[PIPE]; if (this.bodyUsed) throw new TypeError('Gövde zaten okundu'); if (p) p.n++; o.$set(p); return o; },
  }); };
  class Request2 {
    constructor(u, o = {}) {
      o = o || {}; const r = u instanceof Request2 ? u : null; this.url = r ? r.url : new URL(String(u), document.baseURI).href; this.method = String(o.method || r?.method || 'GET').toUpperCase(); this.headers = new Headers(o.headers || r?.headers); this.signal = o.signal || r?.signal || new AbortController().signal;
      for (const [k, d] of [['credentials', 'same-origin'], ['mode', 'cors'], ['cache', 'default'], ['redirect', 'follow'], ['referrer', 'about:client'], ['referrerPolicy', ''], ['integrity', ''], ['keepalive', false], ['priority', 'auto']]) this[k] = o[k] ?? r?.[k] ?? d; this.destination = '';
      const b = o.body ?? null; if (b !== null && /^(GET|HEAD)$/.test(this.method)) throw new TypeError('GET isteğinin gövdesi olamaz'); Object.defineProperty(this, '$raw', { value: b ?? r?.$raw ?? null }); this.$set(b === null && r ? r[PIPE] : b instanceof ReadableStream ? b : b, true);
    } clone() { return new Request2(this); }
  }
  class Response2 {
    constructor(b = null, o = {}) { o = o || {}; this.status = o.status ?? 200; this.statusText = o.statusText ?? ''; this.headers = new Headers(o.headers); this.url = o.url || ''; this.redirected = !!o.redirected; this.type = o.type || 'default'; this.$set(b, true); }
    get ok() { return this.status >= 200 && this.status < 300; } clone() { const r = new Response2(null, this); return this.$twin(r); } static json(v, o = {}) { const r = new Response2(JSON.stringify(v), o); r.headers.set('content-type', 'application/json'); return r; } static error() { const r = new Response2(null, { type: 'error' }); r.status = 0; return r; } static redirect(u, s = 302) { return new Response2(null, { status: s, headers: { location: String(u) } }); }
  }
  bodied(Request2); bodied(Response2);
  const stores = new Map(); // blob: adresleri
  const dataUrl = (u) => { const m = /^data:([^,]*?)(;base64)?,(.*)$/is.exec(u); if (!m) return null; return new Blob([m[2] ? Uint8Array.from(atob(decodeURIComponent(m[3])), (c) => c.charCodeAt(0)) : utf8.encode(decodeURIComponent(m[3]))], { type: m[1] || 'text/plain' }); };
  const near = (u) => (/^data:/i.test(u) ? dataUrl(u) : /^blob:/i.test(u) ? stores.get(u) : null);
  const fetch2 = (u, o) => new Promise((ok, no) => {
    const r = new Request2(u, o), g = r.signal; if (g.aborted) return no(g.reason);
    if (/^(data|blob):/i.test(r.url)) { const b = near(r.url); return b instanceof Blob ? ok(new Response2(b, { headers: { 'content-type': b.type }, url: r.url })) : no(new TypeError('Adres bulunamadı')); }
    const p = new Pipe(); let res = null;
    // `no-cors`: başka kaynağın yanıtı gelir ama betik onu göremez. Kendi başlığını da ekleyemez
    const blind = r.mode === 'no-cors' && new URL(r.url).origin !== location.origin;
    if (blind) for (const [k, v] of [...r.headers]) if (!/^(accept|accept-language|content-language)$/.test(k) && !(k === 'content-type' && /^(application\/x-www-form-urlencoded|multipart\/form-data|text\/plain)\b/i.test(v))) r.headers.delete(k);
    const shut = () => { const o = new Response2(null, { type: 'opaque' }); o.status = 0; ok(res = o); };
    const go = (raw) => {
      const id = flow(r.method, r.url, r.headers, raw, (k, a, b, c) => { if (blind) { if (k === 'head' || k === 'fail' && /\(CORS\)/.test(a)) { if (k === 'head') stopFlow(id); shut(); } else if (k === 'fail') no(new TypeError('Ağ hatası: ' + a)); } else if (k === 'head') ok(res = new Response2(/^(HEAD)$/.test(r.method) || a === 204 || a === 304 ? null : p, { status: a, headers: heads(c), url: b, type: 'basic', redirected: b !== r.url })); else if (k === 'data') p.put(new Uint8Array(a)); else if (k === 'end') p.end(); else { const e = new TypeError('Ağ hatası: ' + a); res ? p.end(e) : no(e); } });
      p.stop = () => { stopFlow(id); p.end(); }; g.addEventListener('abort', () => { stopFlow(id); res ? p.end(g.reason) : no(g.reason); });
    };
    if (r.$raw instanceof ReadableStream) r.$all().then(go, no); else go(r.$raw);
  });
  class XHR extends EventTarget {
    constructor() { super(); Object.defineProperty(this, '$kz', { value: { st: 0, h: new Headers(), r: null, l: [], n: 0, total: 0, id: 0, text: '', d: null, out: undefined, tick: 0, on: false } }); this.status = 0; this.statusText = this.responseURL = ''; this.responseType = ''; this.timeout = 0; this.withCredentials = false; this.upload = new EventTarget(); }
    get readyState() { return this.$kz.st; }
    open(m, u, a = true) { if (!a && !WHO && (this.responseType || this.timeout)) throw new DOMException("Failed to execute 'open' on 'XMLHttpRequest': Synchronous requests from a document must not set a response type.", 'InvalidAccessError'); this.abort(); const s = this.$kz; s.now = !a; s.m = String(m).toUpperCase(); s.u = new URL(str(u), document.baseURI).href; s.h = new Headers(); s.r = null; s.l = []; s.n = 0; s.text = ''; s.out = undefined; s.d = null; this.status = 0; this.statusText = this.responseURL = ''; this.$go(1); }
    $go(n) { this.$kz.st = n; dispatch(this, new Event('readystatechange')); } $ev(t) { const s = this.$kz; dispatch(this, new ProgressEvent(t, { loaded: s.n, total: s.total, lengthComputable: s.total > 0 })); }
    setRequestHeader(k, v) { if (this.$kz.st !== 1 || this.$kz.on) throw new DOMException('İstek açık değil', 'InvalidStateError'); this.$kz.h.append(k, v); } getResponseHeader(k) { return this.$kz.r?.get(k) ?? null; } getAllResponseHeaders() { return this.$kz.r ? [...this.$kz.r].map(([k, v]) => `${k}: ${v}\r\n`).join('') : ''; } overrideMimeType() {}
    abort() { const s = this.$kz; if (s.id) { stopFlow(s.id); s.id = 0; } if (s.on) { s.on = false; clear(s.late); this.status = 0; s.l = []; s.text = ''; s.n = 0; this.$go(4); this.$ev('abort'); this.$ev('loadend'); s.st = 0; } }
    $fail(t) { const s = this.$kz; s.id = 0; s.on = false; clear(s.late); this.status = 0; s.l = []; s.text = ''; this.$go(4); this.$ev(t); this.$ev('loadend'); }
    send(b) {
      const s = this.$kz; if (s.st !== 1 || s.on) throw new DOMException('İstek açık değil', 'InvalidStateError'); if (s.now) return this.$wait(/^(GET|HEAD)$/.test(s.m) ? null : b); s.on = true; this.$ev('loadstart'); if (!s.on) return; const texty = () => this.responseType === '' || this.responseType === 'text' || this.responseType === 'json';
      if (this.timeout > 0) s.late = setTimeout(() => { stopFlow(s.id); this.$fail('timeout'); }, this.timeout);
      s.id = flow(s.m, s.u, s.h, /^(GET|HEAD)$/.test(s.m) ? null : b, (k, a, url, h) => {
        if (k === 'head') { this.status = a; this.responseURL = url; s.r = new Headers(heads(h)); s.total = s.r.has('content-encoding') ? 0 : +s.r.get('content-length') || 0; s.d = new TextDecoder2(/charset=["']?([\w-]+)/i.exec(s.r.get('content-type') || '')?.[1] || 'utf-8'); this.$go(2); }
        else if (k === 'data') { const v = new Uint8Array(a); s.n += v.length; if (texty()) s.text += s.d.decode(v, { stream: true }); else s.l.push(v); const t = N.now(); if (s.st !== 3 || t - s.tick > 50) { s.tick = t; this.$go(3); if (s.on) this.$ev('progress'); } }
        else if (k === 'end') { s.id = 0; s.on = false; clear(s.late); if (texty()) s.text += s.d.decode(); if (s.st !== 3) this.$go(3); this.$ev('progress'); this.$go(4); this.$ev('load'); this.$ev('loadend'); }
        else this.$fail('error');
      });
    }
    // Beklemeli istek: yanıt gelene kadar betik durur (eski siteler, `async: false`)
    $wait(b) {
      const s = this.$kz, h = [], [x, t] = bodyOf(b); let ct = ''; s.h.forEach((v, k) => { if (k === 'content-type') ct = v; else h.push(k + ': ' + v); });
      const near1 = /^(data|blob):/i.test(s.u) ? near(s.u) : null, r = near1 instanceof Blob ? [200, s.u, 'content-type: ' + near1.type + '\n', near1.$_b] : N.await(s.m, s.u, h.join('\n'), ct || t, x);
      if (!r) { s.st = 4; throw new DOMException("Failed to execute 'send' on 'XMLHttpRequest': Failed to load '" + s.u + "'.", 'NetworkError'); }
      const v = new Uint8Array(r[3]); this.status = r[0]; this.responseURL = r[1]; s.r = new Headers(heads(r[2])); s.n = s.total = v.length; if (/^(|text|json)$/.test(this.responseType)) s.text = new TextDecoder2(/charset=["']?([\w-]+)/i.exec(s.r.get('content-type') || '')?.[1] || 'utf-8').decode(v); else s.l = [v];
      this.$go(4); this.$ev('load'); this.$ev('loadend');
    }
    get responseText() { if (!/^(|text)$/.test(this.responseType)) throw new DOMException('Yanıt metin değil', 'InvalidStateError'); return this.$kz.text; }
    get response() { const s = this.$kz, t = this.responseType; if (t === '' || t === 'text') return s.text; if (s.st !== 4 || !this.status) return null; if (s.out !== undefined) return s.out; if (t === 'json') { try { s.out = JSON.parse(s.text); } catch { s.out = null; } return s.out; } const b = join(s.l); s.l = []; return s.out = t === 'blob' ? new Blob([b], { type: s.r.get('content-type') || '' }) : t === 'document' ? new DOMParser().parseFromString(plain.decode(b), 'text/html') : b.byteLength === b.buffer.byteLength ? b.buffer : b.slice().buffer; }
    get responseXML() { const s = this.$kz; if (s.st !== 4 || !s.text || !/xml/.test(s.r?.get('content-type') || '')) return null; return s.xml ??= new DOMParser().parseFromString(s.text, 'text/xml'); }
  }
  for (const o of [XHR, XHR.prototype]) Object.assign(o, { UNSENT: 0, OPENED: 1, HEADERS_RECEIVED: 2, LOADING: 3, DONE: 4 });
  for (const t of ['readystatechange', 'loadstart', 'progress', 'abort', 'error', 'load', 'timeout', 'loadend']) if (!('on' + t in XHR.prototype)) XHR.prototype['on' + t] = null;
  Object.defineProperty(XHR, 'name', { value: 'XMLHttpRequest' });
  keepFile = (a) => {
    const u = a.href, o = /^blob:/i.test(u) || /^data:/i.test(u) && a.hasAttribute('download') ? near(u) : null; if (!(o instanceof Blob)) return /^blob:/i.test(u);
    N.offer(a.download || o.name || 'dosya' + ({ 'image/png': '.png', 'image/jpeg': '.jpg', 'text/csv': '.csv', 'application/json': '.json', 'text/plain': '.txt' }[o.type.split(';')[0]] || ''), o.$_b.slice().buffer); return true;
  };
  tell(URL, { createObjectURL(o) { const u = `blob:${location.origin}/${crypto.randomUUID()}`; stores.set(u, o); if (o instanceof Blob && o.size < 1 << 25) N.hold(u, o.type, o.$_b); return u; }, revokeObjectURL(u) { u = String(u); if (stores.delete(u)) N.revoke(u); } });
  for (const [C, name] of [[TextEncoder2, 'TextEncoder'], [TextDecoder2, 'TextDecoder'], [Request2, 'Request'], [Response2, 'Response'], [XHR, 'XMLHttpRequest'], [fetch2, 'fetch']]) Object.defineProperty(C, 'name', { value: name, configurable: true });
  give({ TextEncoder: TextEncoder2, TextDecoder: TextDecoder2, ReadableStream, ReadableStreamDefaultReader, WritableStream, TransformStream, TextDecoderStream, Request: Request2, Response: Response2, fetch: fetch2, XMLHttpRequest: XHR });
  tell(Blob.prototype, { stream() { const b = this.$_b; return new ReadableStream({ start: (c) => { if (b.length) c.enqueue(b); c.close(); } }); }, get $_t() { return plain.decode(this.$_b); } });

  // ---- canlı bağlantı ----
  const named = (o, l) => { for (const x of [o, o.prototype]) l.forEach((k, i) => Object.defineProperty(x, k, { value: i, enumerable: true })); for (const t of ['open', 'message', 'error', ...(o.name === 'WebSocket' ? ['close'] : [])]) o.prototype['on' + t] = null; };
  class WebSocket extends EventTarget {
    constructor(u, p = []) {
      super(); let a; try { a = new URL(str(u), document.baseURI); } catch { throw new DOMException('Adres geçersiz', 'SyntaxError'); }
      if (a.protocol === 'http:' || a.protocol === 'https:') a.protocol = a.protocol === 'https:' ? 'wss:' : 'ws:'; if (!/^wss?:$/.test(a.protocol) || a.hash) throw new DOMException('Adres geçersiz', 'SyntaxError');
      p = typeof p === 'string' ? [p] : [...p].map(String); if (new Set(p).size !== p.length || p.some((x) => !/^[!#$%&'*+\-.^_`|~0-9A-Za-z]+$/.test(x))) throw new DOMException('Alt protokol geçersiz', 'SyntaxError');
      const s = { st: 0, id: 0, proto: '', kind: 'blob', left: new Uint8Array(0), code: 1006, why: '', clean: false, sent: 0 }; Object.defineProperty(this, '$kz', { value: s }); Object.defineProperty(this, 'url', { value: a.href, enumerable: true });
      const h = new Headers(); if (p.length) h.set('sec-websocket-protocol', p.join(', '));
      const end = (bad) => { if (s.st === 3) return; s.st = 3; if (bad) dispatch(this, new Event('error')); dispatch(this, new CloseEvent('close', { code: s.code, reason: s.why, wasClean: s.clean })); };
      s.id = flow('GET', a.href, h, null, (k, x, _, hs) => {
        if (k === 'head') { if (s.st) return; s.proto = new Headers(heads(hs)).get('sec-websocket-protocol') || ''; s.st = 1; dispatch(this, new Event('open')); return; }
        if (k !== 'data') return end(!s.clean);
        let b = join([s.left, new Uint8Array(x)]); for (;;) {
          if (b.length < 5) break; const n = new DataView(b.buffer, b.byteOffset).getUint32(1, true); if (b.length < 5 + n) break; const d = b.slice(5, 5 + n), op = b[0]; b = b.subarray(5 + n);
          if (op === 8) { s.clean = true; s.code = n >= 2 ? d[0] << 8 | d[1] : 1005; s.why = plain.decode(d.subarray(2)); if (s.st < 2) s.st = 2; } else if (s.st === 1) { try { dispatch(this, new MessageEvent('message', { data: op === 1 ? plain.decode(d) : s.kind === 'blob' ? new Blob([d]) : d.buffer, origin: a.origin })); } catch (e) { report(e); } }
        } s.left = b.slice();
      });
    }
    get readyState() { return this.$kz.st; } get protocol() { return this.$kz.proto; } get extensions() { return ''; } get bufferedAmount() { return this.$kz.st > 1 ? this.$kz.sent : 0; } get binaryType() { return this.$kz.kind; } set binaryType(v) { if (v === 'blob' || v === 'arraybuffer') this.$kz.kind = v; }
    send(d) { const s = this.$kz; if (s.st === 0) throw new DOMException('Bağlantı henüz açılmadı', 'InvalidStateError'); const v = d instanceof Blob ? d.$_b : view(d), b = v || utf8.encode(String(d)); if (s.st > 1) { s.sent += b.length; return; } N.wire(s.id, v ? 2 : 1, b); }
    close(c, r = '') {
      const s = this.$kz; if (c !== undefined && c !== 1000 && !(c >= 3000 && c < 5000)) throw new DOMException('Kapanış kodu geçersiz', 'InvalidAccessError'); const w = utf8.encode(String(r)); if (w.length > 123) throw new DOMException('Neden çok uzun', 'SyntaxError');
      if (s.st > 1) return; if (s.st === 0) { stopFlow(s.id); s.st = 2; setTimeout(() => { s.st = 3; dispatch(this, new Event('error')); dispatch(this, new CloseEvent('close', { code: 1006, reason: '', wasClean: false })); }, 0); return; }
      s.st = 2; N.wire(s.id, 8, c === undefined ? new Uint8Array(0) : join([new Uint8Array([c >> 8, c & 255]), w]));
    }
  } named(WebSocket, ['CONNECTING', 'OPEN', 'CLOSING', 'CLOSED']);
  class EventSource extends EventTarget {
    constructor(u, o = {}) { super(); let a; try { a = new URL(str(u), document.baseURI).href; } catch { throw new DOMException('Adres geçersiz', 'SyntaxError'); } Object.defineProperty(this, '$kz', { value: { st: 0, id: 0, last: '', wait: 3000, late: 0 } }); this.url = a; this.withCredentials = !!(o && o.withCredentials); this.$go(); }
    get readyState() { return this.$kz.st; }
    $go() {
      const s = this.$kz, h = new Headers({ accept: 'text/event-stream' }); if (s.last) h.set('last-event-id', s.last); const d = new TextDecoder2(); let left = '', data = [], type = '', from = this.url;
      const line = (l) => {
        if (l === '') { if (data.length && s.st !== 2) { const e = new MessageEvent(type || 'message', { data: data.join('\n'), origin: new URL(from).origin, lastEventId: s.last }); try { Object.defineProperty(e, 'lastEventId', { value: s.last }); dispatch(this, e); } catch (x) { report(x); } } data = []; type = ''; return; }
        const i = l.indexOf(':'), k = i < 0 ? l : l.slice(0, i); let v = i < 0 ? '' : l.slice(i + 1); if (v[0] === ' ') v = v.slice(1); if (k === 'data') data.push(v); else if (k === 'event') type = v; else if (k === 'id' && !v.includes('\0')) s.last = v; else if (k === 'retry' && /^\d+$/.test(v)) s.wait = +v;
      };
      s.id = flow('GET', this.url, h, null, (k, a, b, c) => {
        if (s.st === 2) return; if (k === 'head') { from = b; if (a !== 200 || !/^text\/event-stream/i.test(new Headers(heads(c)).get('content-type') || '')) { this.close(); dispatch(this, new Event('error')); return; } s.st = 1; dispatch(this, new Event('open')); }
        else if (k === 'data') { left += d.decode(new Uint8Array(a), { stream: true }); const more = left.endsWith('\r'), l = (more ? left.slice(0, -1) : left).split(/\r\n|\n|\r/); left = l.pop() + (more ? '\r' : ''); l.forEach(line); }
        else { s.st = 0; dispatch(this, new Event('error')); if (s.st !== 2) s.late = setTimeout(() => this.$go(), s.wait); }
      });
    }
    close() { const s = this.$kz; s.st = 2; clear(s.late); stopFlow(s.id); }
  } named(EventSource, ['CONNECTING', 'OPEN', 'CLOSED']);
  if (!G.CloseEvent) { class CloseEvent extends Event { constructor(t, o = {}) { super(t, o); this.code = o.code || 0; this.reason = o.reason || ''; this.wasClean = !!o.wasClean; } } give({ CloseEvent }); } const { CloseEvent } = G;
  give({ WebSocket, EventSource });

  // ---- video ve ses ----
  // Yalnızca MP4 içinde H.264 ve AAC-LC; en çok 1080p (saniyede 30 kareden fazlasında 720p)
  const plays = (t) => {
    if (/^\s*audio\/(?:mpeg|mp3|x-mp3|x-mpeg)\s*(?:;\s*codecs\s*=\s*"?mp3"?\s*)?$/i.test(String(t))) return 'probably'; if (/^\s*audio\/(?:x-)?(?:wav|wave|pn-wav)\s*(?:;\s*codecs\s*=\s*"?1"?\s*)?$/i.test(String(t))) return 'probably';
    const m = /^\s*(video|audio)\/(?:mp4|x-m4v|x-m4a|m4a)\s*(;.*)?$/i.exec(String(t)); if (!m) return ''; const p = (k) => new RegExp('[;\\s]' + k + '\\s*=\\s*("[^"]*"|[^;\\s]+)', 'i').exec(m[2] || '')?.[1].replace(/"/g, ''); const w = +(p('width') || 0), h = +(p('height') || 0), f = +(p('framerate') || 0);
    if (w > 1920 || h > 1920 || w * h > 1920 * 1088 || f > 61 || f > 31 && w * h > 1280 * 736 || /^(rec2020|bt2020|smpte2084)/i.test(p('eotf') || '') || p('cryptoblockformat') || /^(smpte|arib|pq|hlg)/i.test(p('eotf') || '')) return '';
    const c = p('codecs'); if (c === undefined) return 'maybe';
    return c.split(',').every((x) => { x = x.trim().toLowerCase(); const a = /^avc[13]\.([0-9a-f]{2})[0-9a-f]{2}([0-9a-f]{2})$/.exec(x); return a ? m[1].toLowerCase() === 'video' && ['42', '4d', '58', '64'].includes(a[1]) && parseInt(a[2], 16) <= 42 : /^(mp4a\.40\.0?2|mp4a\.67)$/.test(x); }) ? 'probably' : '';
  };
  class TimeRanges { constructor(l = []) { Object.defineProperty(this, '$_l', { value: l }); } get length() { return this.$_l.length / 2; } $_a(i) { if (!(i >= 0 && i < this.length)) throw new DOMException('Sıra sınır dışında', 'IndexSizeError'); return i; } start(i) { return this.$_l[this.$_a(i) * 2]; } end(i) { return this.$_l[this.$_a(i) * 2 + 1]; } }
  class MediaError { constructor(c, m) { this.code = c; this.message = m; } } for (const o of [MediaError, MediaError.prototype]) Object.assign(o, { MEDIA_ERR_ABORTED: 1, MEDIA_ERR_NETWORK: 2, MEDIA_ERR_DECODE: 3, MEDIA_ERR_SRC_NOT_SUPPORTED: 4 });
  class TrackList extends EventTarget { constructor(l = []) { super(); l.forEach((t, i) => { this[i] = t; }); this.length = l.length; } getTrackById(i) { return [...this].find((t) => t.id === i) || null; } [Symbol.iterator]() { return Array.prototype[Symbol.iterator].call(this); } $add(t) { this[this.length++] = t; } } for (const t of ['change', 'addtrack', 'removetrack']) TrackList.prototype['on' + t] = null;
  class TextTrackCue extends EventTarget { constructor(a, b) { super(); this.startTime = a; this.endTime = b; this.id = ''; this.pauseOnExit = false; this.onenter = this.onexit = null; } } class VTTCue extends TextTrackCue { constructor(a, b, t) { super(a, b); Object.assign(this, { text: t, region: null, vertical: '', snapToLines: true, line: 'auto', lineAlign: 'start', position: 'auto', positionAlign: 'auto', size: 100, align: 'center' }); } getCueAsHTML() { const f = document.createDocumentFragment(); f.append(this.text); return f; } } class TextTrack extends EventTarget { constructor(k, l, g) { super(); this.kind = k; this.label = l || ''; this.language = g || ''; this.id = ''; this.mode = 'disabled'; this.cues = []; this.activeCues = []; } addCue(c) { this.cues.push(c); } removeCue(c) { this.cues = this.cues.filter((x) => x !== c); } }
  // Öğenin durumu; oynatıcı ilk kaynakla birlikte açılır
  const reels = new WeakMap(), alive = new Map(), NONE = { ready: 0, time: 0, dur: NaN, w: 0, h: 0, ended: false, seeking: false, stuck: false, shown: 0, lost: 0, fail: null };
  const reel = (e) => { let m = reels.get(e); if (!m) { reels.set(e, m = { on: false, ms: null, paused: true, rate: 1, base: 1, vol: 1, mute: null, look: NONE, net: 0, err: null, seeking: false, loaded: false, tick: 0, wait: [], src: '', gen: 0, auto: true, flow: 0, cbs: new Map(), cb: 0, texts: null, start: 0, pitch: true }); } return m; };
  const peek = (e, m) => { if (!m.on) return NONE; const l = N.film('look', e.$kz); return l ? { ready: l[0], time: l[1], dur: l[2], w: l[3], h: l[4], ended: l[5], seeking: l[6], stuck: l[7], shown: l[8], lost: l[9], fail: l[10] } : NONE; };
  const say = (e, t) => dispatch(e, new Event(t)), later = (e, ...l) => { const m = reel(e), g = m.gen; setTimeout(() => { for (const t of l) if (m.gen === g) say(e, t); }, 0); };
  const mute = (e, m) => (m.mute ?? e.hasAttribute('muted')), level = (e, m) => { if (m.on) { N.film('set', e.$kz, 'vol', m.vol); N.film('set', e.$kz, 'mute', mute(e, m) ? 1 : 0); } };
  const settle2 = (m, err) => { for (const [ok, no] of m.wait.splice(0)) err ? no(err) : ok(); };
  // Sunuların onlarca ses dosyası olur: en eskiden çalınıp duranın oynatıcısı kapatılır, yeniden istenirse kaldığı yerden açılır
  const spare = () => { let o = null; for (const [k, e] of alive) { const m = reel(e); if (m.on && m.paused && !m.ms && m.net === 1 && e.localName === 'audio' && !m.look.w && (!o || m.used < o[2].used)) o = [k, e, m]; } if (!o) return false; const [k, e, m] = o, l = peek(e, m); m.start = l.ended ? 0 : l.time; m.on = false; m.flow = 0; m.gen++; m.look = NONE; m.loaded = false; m.seeking = false; alive.delete(k); N.film('shut', k); return true; };
  const turnOn = (e, m) => { m.used = N.now(); if (!m.on) { if (alive.size >= 12) spare(); if (!N.film('open', e.$kz)) return false; m.on = true; alive.set(e.$kz, e); } level(e, m); N.film('set', e.$kz, 'rate', m.rate); N.film('set', e.$kz, 'play', m.paused ? 0 : 1); return true; };
  // Kimse sayfaya dokunmadan ses dosyası çalmaz. iSpring sunuları başlat düğmesini, hatanın içinde Chrome'un bu cümlesini
  // arayıp gösterir: cümle değişmemeli
  const hush = (e, m) => e.localName === 'audio' && acted < 0 && !mute(e, m);
  const failed = (e, m, code, why) => { m.err = new MediaError(code, why || ''); m.net = code === 4 ? 3 : 1; settle2(m, new DOMException(why || 'Oynatılamıyor', 'NotSupportedError')); say(e, 'error'); };
  const film = (e) => {
    const m = reel(e), o = m.look, l = m.look = peek(e, m), g = m.gen, go = (...t) => { for (const x of t) { if (m.gen !== g) return false; say(e, x); } return m.gen === g; };
    if (l.fail) { if (!m.err) { if (m.ms) m.ms.$close(); failed(e, m, 3, l.fail); } return; }
    if (l.ready >= 1 && o.ready < 1) { if (!go('durationchange', ...(l.w ? ['resize'] : []), 'loadedmetadata')) return; if (m.start > 0) { e.currentTime = m.start; m.start = 0; } }
    else { if (l.dur !== o.dur && !(isNaN(l.dur) && isNaN(o.dur)) && !go('durationchange')) return; if ((l.w !== o.w || l.h !== o.h) && l.w && !go('resize')) return; }
    if (m.seeking && !l.seeking) { m.seeking = false; if (!go('timeupdate', 'seeked')) return; }
    if (l.ready >= 2 && !m.loaded) { m.loaded = true; if (!go('loadeddata')) return; }
    if (l.ready >= 3 && o.ready < 3) { if (!go('canplay')) return; if (!m.paused) { settle2(m); if (!go('playing')) return; } }
    if (l.ready >= 4 && o.ready < 4) { if (!go('canplaythrough')) return; if (m.auto && m.paused && e.autoplay && !hush(e, m)) { m.auto = false; m.paused = false; N.film('set', e.$kz, 'play', 1); if (!go('play', 'playing')) return; } }
    if (l.ended && !o.ended) { if (e.loop) { e.currentTime = 0; return; } if (!go('timeupdate')) return; if (!m.paused) { m.paused = true; N.film('set', e.$kz, 'play', 0); if (!go('pause')) return; } go('ended'); return; }
    if (l.ready < 3 && o.ready >= 3 && !m.paused && !l.ended && !l.seeking) { if (!go('timeupdate', 'waiting')) return; }
    const t = N.now(); if (!m.paused && l.time !== o.time && t - m.tick > 200) { m.tick = t; go('timeupdate'); }
  };
  const TYPES = /\.(webm|ogv|ogg|oga|wav|flac|m3u8|mpd)([?#]|$)/i;
  const open = (e) => {
    const m = reel(e), g = ++m.gen; if (m.flow) { stopFlow(m.flow); m.flow = 0; } if (m.ms) { m.ms.$close(); m.ms = null; }
    if (m.net !== 0) { if (m.net === 2) say(e, 'abort'); settle2(m, new DOMException('Yeni kaynak yüklendi', 'AbortError')); say(e, 'emptied'); if (m.gen !== g) return; if (!m.paused) { m.paused = true; } }
    if (m.on) { N.film('set', e.$kz, 'play', 0); N.film('clear', e.$kz); } Object.assign(m, { look: NONE, err: null, seeking: false, loaded: false, auto: true, start: 0, net: 0 });
    let u = e.getAttribute('src'); if (u === null) { const s = [...e.children].filter((c) => c.localName === 'source'), c = s.find((x) => !x.type || plays(x.type)); u = c ? c.getAttribute('src') : null; if (!c && s.length) { m.net = 3; setTimeout(() => m.gen === g && s.forEach((x) => say(x, 'error')), 0); return; } }
    m.src = ''; if (u === null) return; m.net = 2; if (!u) return void setTimeout(() => m.gen === g && failed(e, m, 4, 'Kaynak boş'), 0); m.src = /^(blob|data):/i.test(u) ? u : new URL(u, document.baseURI).href; later(e, 'loadstart');
    const s = near(m.src); if (s instanceof MediaSource) { if (!turnOn(e, m)) return void setTimeout(() => failed(e, m, 4, 'Çok fazla oynatıcı'), 0); m.ms = s; return void setTimeout(() => m.gen === g && s.$open(e), 0); }
    if (/^(blob|data):/i.test(m.src) && !(s instanceof Blob) || TYPES.test(m.src)) return void setTimeout(() => m.gen === g && failed(e, m, 4, 'Dosya türü oynatılamıyor'), 0); if (s || e.preload !== 'none' || e.autoplay) pull(e, s);
  };
  // Tek dosya: gelen baytlar oynatıcıya aktarılır, başı yeten video indirilirken başlar
  const pull = (e, blob) => {
    const m = reel(e), g = m.gen; if (m.flow || !turnOn(e, m)) return; const id = N.film('file', e.$kz); if (blob) { m.flow = -1; setTimeout(() => { if (m.gen !== g) return; const x = N.film('append', e.$kz, id, blob.$_b, 0, 0, Infinity); if (x) failed(e, m, 4, x); else { N.film('set', e.$kz, 'end', 1); m.net = 1; film(e); } }, 0); return; }
    m.flow = flow('GET', m.src, new Headers(), null, (k, a, url, h) => { if (m.gen !== g) return; if (k === 'head') { if (a >= 400) { stopFlow(m.flow); failed(e, m, 4, 'Dosya alınamadı: ' + a); } else { const l = new Headers(heads(h)); if (!l.has('content-encoding')) N.film('set', e.$kz, 'size', +l.get('content-length') || 0); } } else if (k === 'data') { const x = N.film('append', e.$kz, id, new Uint8Array(a), 0, 0, Infinity); if (x) { stopFlow(m.flow); failed(e, m, 4, x); } else { say(e, 'progress'); film(e); } } else if (k === 'end') { N.film('set', e.$kz, 'end', 1); m.net = 1; say(e, 'suspend'); film(e); } else failed(e, m, m.look.ready ? 2 : 4, a); });
  };
  const M = HTMLMediaElement.prototype; for (const k of ['currentTime', 'volume', 'muted', 'preload']) delete M[k];
  tell(M, {
    load() { open(this); }, canPlayType(t) { return plays(t); }, addTextTrack(k, l, g) { const t = new TextTrack(k, l, g); this.textTracks.$add(t); return t; }, setMediaKeys: () => Promise.reject(new DOMException('Şifreli yayın desteklenmiyor', 'NotSupportedError')), setSinkId: () => Promise.resolve(),
    play() {
      const m = reel(this); if (m.err && m.err.code === 4) return Promise.reject(new DOMException('Kaynak oynatılamıyor', 'NotSupportedError')); if (hush(this, m)) { if (m.net === 0) open(this); return Promise.reject(new DOMException("play() failed because the user didn't interact with the document first.", 'NotAllowedError')); } if (m.net === 0) open(this); else if (!m.ms && !m.flow && m.src) pull(this, near(m.src)); m.auto = false;
      const l = m.look = peek(this, m); if (l.ended) this.currentTime = 0;
      if (m.paused) { m.paused = false; if (m.on) N.film('set', this.$kz, 'play', 1); later(this, 'play', l.ready >= 3 && !l.ended ? 'playing' : 'waiting'); }
      return new Promise((ok, no) => { m.wait.push([ok, no]); if (l.ready >= 3 && !l.ended) setTimeout(() => settle2(m), 0); });
    },
    pause() { const m = reel(this); if (m.net === 0) open(this); m.auto = false; if (m.paused) return; m.paused = true; if (m.on) N.film('set', this.$kz, 'play', 0); const err = new DOMException('Duraklatıldı', 'AbortError'), w = m.wait.splice(0); const g = m.gen; setTimeout(() => { if (m.gen === g) { say(this, 'timeupdate'); say(this, 'pause'); } w.forEach((x) => x[1](err)); }, 0); },
    fastSeek(t) { this.currentTime = t; }, get paused() { return reel(this).paused; }, get ended() { const m = reel(this); return m.on && peek(this, m).ended && !this.loop; }, get seeking() { return reel(this).seeking; }, get readyState() { const m = reel(this); return m.on ? peek(this, m).ready : 0; }, get networkState() { const m = reel(this); return m.ms ? 2 : m.net; }, get error() { return reel(this).err; }, get duration() { const m = reel(this); return m.on ? peek(this, m).dur : NaN; }, get currentSrc() { return reel(this).src; },
    get currentTime() { const m = reel(this); return m.on && m.look.ready + (m.seeking ? 1 : 0) >= 0 ? (m.start || N.film('time', this.$kz)) : m.start; },
    set currentTime(t) { t = +t; if (!isFinite(t)) throw new TypeError('Geçersiz zaman'); const m = reel(this); if (!m.on || peek(this, m).ready < 1) { m.start = Math.max(0, t); return; } N.film('seek', this.$kz, t); m.look = { ...m.look, ready: 1, ended: false }; const was = m.seeking; m.seeking = true; if (!was || !m.paused) later(this, 'seeking', ...(m.paused ? [] : ['waiting'])); else later(this, 'seeking'); },
    get volume() { return reel(this).vol; }, set volume(v) { v = +v; if (!(v >= 0 && v <= 1)) throw new DOMException('Ses 0 ile 1 arasında olmalı', 'IndexSizeError'); const m = reel(this); if (m.vol === v) return; m.vol = v; level(this, m); later(this, 'volumechange'); }, get muted() { return mute(this, reel(this)); }, set muted(v) { const m = reel(this); if (mute(this, m) === !!v) { m.mute = !!v; return; } m.mute = !!v; level(this, m); later(this, 'volumechange'); }, get defaultMuted() { return this.hasAttribute('muted'); }, set defaultMuted(v) { this.toggleAttribute('muted', !!v); },
    get playbackRate() { return reel(this).rate; }, set playbackRate(v) { v = +v; if (!(v >= 0 && v <= 16)) throw new DOMException('Hız desteklenmiyor', 'NotSupportedError'); const m = reel(this); if (m.rate === v) return; m.rate = v; if (m.on && v > 0) N.film('set', this.$kz, 'rate', v); later(this, 'ratechange'); }, get defaultPlaybackRate() { return reel(this).base; }, set defaultPlaybackRate(v) { reel(this).base = +v; }, get preservesPitch() { return true; }, set preservesPitch(v) {},
    get buffered() { const m = reel(this); return new TimeRanges(m.on ? N.film('ranges', this.$kz, -1) || [] : []); }, get seekable() { const m = reel(this), l = peek(this, m); return new TimeRanges(l.ready < 1 ? [] : isFinite(l.dur) ? [0, l.dur] : m.ms && m.ms.$live ? m.ms.$live : ((r) => (r.length ? [0, r.end(r.length - 1)] : []))(this.buffered)); }, get played() { const t = this.currentTime; return new TimeRanges(t > 0 ? [0, t] : []); },
    get textTracks() { const m = reel(this); return m.texts ||= new TrackList(); }, get audioTracks() { return new TrackList(); }, get videoTracks() { return new TrackList(); }, get srcObject() { const m = reel(this); return m.obj || null; }, set srcObject(o) { const m = reel(this); m.obj = o; if (o instanceof MediaSource) { this.src = URL.createObjectURL(o); } else if (o === null) open(this); }, get mediaKeys() { return null; }, get preload() { return this.getAttribute('preload') ?? 'auto'; }, set preload(v) { this.setAttribute('preload', v); }, get sinkId() { return ''; }, get crossOrigin() { return this.getAttribute('crossorigin'); }, set crossOrigin(v) { v === null ? this.removeAttribute('crossorigin') : this.setAttribute('crossorigin', v); },
    get webkitAudioDecodedByteCount() { return peek(this, reel(this)).shown * 400; },
    setAttribute(k, v) { Element.prototype.setAttribute.call(this, k, v); if (/^src$/i.test(k)) open(this); }, removeAttribute(k) { Element.prototype.removeAttribute.call(this, k); },
    get src() { const u = this.getAttribute('src'); return u === null ? '' : /^(blob|data):/i.test(u) || !u ? u : new URL(u, document.baseURI).href; }, set src(v) { this.setAttribute('src', String(v)); },
  });
  for (const o of [HTMLMediaElement, M]) Object.assign(o, { NETWORK_EMPTY: 0, NETWORK_IDLE: 1, NETWORK_LOADING: 2, NETWORK_NO_SOURCE: 3, HAVE_NOTHING: 0, HAVE_METADATA: 1, HAVE_CURRENT_DATA: 2, HAVE_FUTURE_DATA: 3, HAVE_ENOUGH_DATA: 4 });
  for (const t of ['abort', 'canplay', 'canplaythrough', 'durationchange', 'emptied', 'ended', 'error', 'loadeddata', 'loadedmetadata', 'loadstart', 'pause', 'play', 'playing', 'progress', 'ratechange', 'seeked', 'seeking', 'stalled', 'suspend', 'timeupdate', 'volumechange', 'waiting', 'encrypted', 'resize', 'enterpictureinpicture', 'leavepictureinpicture']) if (!('on' + t in M)) M['on' + t] = null;
  tell(HTMLVideoElement.prototype, {
    get videoWidth() { return peek(this, reel(this)).w; }, get videoHeight() { return peek(this, reel(this)).h; }, getVideoPlaybackQuality() { const l = peek(this, reel(this)); return { creationTime: N.now(), totalVideoFrames: l.shown, droppedVideoFrames: l.lost, corruptedVideoFrames: 0 }; }, get webkitDecodedFrameCount() { return peek(this, reel(this)).shown; }, get webkitDroppedFrameCount() { return peek(this, reel(this)).lost; }, get webkitVideoDecodedByteCount() { return peek(this, reel(this)).shown * 8000; },
    requestVideoFrameCallback(f) { const m = reel(this), i = ++m.cb; m.cbs.set(i, f); const step = (t) => { const l = peek(this, m); if (!m.cbs.has(i)) return; if (l.shown === m.seen) return requestAnimationFrame(step); m.seen = l.shown; m.cbs.delete(i); f(t, { presentationTime: t, expectedDisplayTime: t, width: l.w, height: l.h, mediaTime: l.time, presentedFrames: l.shown }); }; m.seen = peek(this, m).shown; G.requestAnimationFrame(step); return i; }, cancelVideoFrameCallback(i) { reel(this).cbs.delete(i); },
    requestPictureInPicture: () => Promise.reject(new DOMException('Desteklenmiyor', 'NotSupportedError')), get playsInline() { return this.hasAttribute('playsinline'); }, set playsInline(v) { this.toggleAttribute('playsinline', !!v); }, get disablePictureInPicture() { return true; }, set disablePictureInPicture(v) {},
    get width() { return parseInt(this.getAttribute('width')) || 0; }, set width(v) { this.setAttribute('width', v); }, get height() { return parseInt(this.getAttribute('height')) || 0; }, set height(v) { this.setAttribute('height', v); }, webkitEnterFullscreen() { this.requestFullscreen(); }, webkitExitFullscreen() { document.exitFullscreen(); },
  });

  // ---- MediaSource ----
  class SourceBufferList extends EventTarget { constructor() { super(); this.length = 0; } $set(l) { for (let i = 0; i < this.length; i++) delete this[i]; l.forEach((b, i) => { this[i] = b; }); this.length = l.length; } [Symbol.iterator]() { return Array.prototype[Symbol.iterator].call(this); } }
  class SourceBuffer extends EventTarget {
    constructor(s, id) { super(); Object.defineProperties(this, { $_s: { value: s, writable: true }, $id: { value: id }, $_n: { value: 0, writable: true }, $off: { value: 0, writable: true } }); this.updating = false; this.appendWindowStart = 0; this.appendWindowEnd = Infinity; this.audioTracks = new TrackList(); this.videoTracks = new TrackList(); this.textTracks = new TrackList(); }
    $chk() { if (!this.$_s) throw new DOMException('Tampon kaldırılmış', 'InvalidStateError'); if (this.updating) throw new DOMException('Tampon meşgul', 'InvalidStateError'); return this.$_s; } get mode() { return 'segments'; } set mode(v) {} get timestampOffset() { return this.$off; } set timestampOffset(v) { this.$chk(); this.$off = +v || 0; }
    get buffered() { if (!this.$_s) throw new DOMException('Tampon kaldırılmış', 'InvalidStateError'); return new TimeRanges(N.film('ranges', this.$_s.$_e.$kz, this.$id) || []); }
    $run(f) { const n = ++this.$_n; this.updating = true; const s = this.$_s; dispatch(this, new Event('updatestart')); setTimeout(() => { if (n !== this.$_n || !this.updating) return; const bad = f(); this.updating = false; dispatch(this, new Event(bad ? 'error' : 'update')); dispatch(this, new Event('updateend')); if (bad && s.$_e) { s.$fail(bad); return; } if (s.$_e) film(s.$_e); }, 0); }
    appendBuffer(d) { const s = this.$chk(), b = view(d); if (!b) throw new TypeError('ArrayBuffer bekleniyordu'); if (s.$_e.error) throw new DOMException('Öğe hatada', 'InvalidStateError'); if (s.$st === 'ended') s.$again(); const r = N.film('append', s.$_e.$kz, this.$id, b, this.$off, this.appendWindowStart, this.appendWindowEnd); if (r === 'dolu') throw new DOMException('Tampon dolu', 'QuotaExceededError'); this.$run(() => r); }
    remove(a, b) { const s = this.$chk(); a = +a; b = +b; if (!(a >= 0) || !(b > a)) throw new TypeError('Aralık geçersiz'); if (s.$st === 'ended') s.$again(); this.$run(() => { N.film('remove', s.$_e.$kz, this.$id, a, Math.min(b, 1e9)); }); }
    abort() { if (!this.$_s || this.$_s.$st !== 'open') throw new DOMException('Kaynak açık değil', 'InvalidStateError'); const was = this.updating; this.updating = false; this.$_n++; N.film('abort', this.$_s.$_e.$kz, this.$id); this.appendWindowStart = 0; this.appendWindowEnd = Infinity; if (was) { dispatch(this, new Event('abort')); dispatch(this, new Event('updateend')); } } changeType(t) { this.$chk(); if (!plays(t)) throw new DOMException('Tür desteklenmiyor', 'NotSupportedError'); N.film('abort', this.$_s.$_e.$kz, this.$id); }
  }
  class MediaSource extends EventTarget {
    constructor() { super(); Object.defineProperties(this, { $st: { value: 'closed', writable: true }, $_e: { value: null, writable: true }, $_l: { value: [], writable: true }, $live: { value: null, writable: true } }); this.sourceBuffers = new SourceBufferList(); this.activeSourceBuffers = new SourceBufferList(); }
    get readyState() { return this.$st; } $open(e) { this.$_e = e; this.$st = 'open'; dispatch(this, new Event('sourceopen')); } $again() { this.$st = 'open'; N.film('set', this.$_e.$kz, 'end', 0); setTimeout(() => dispatch(this, new Event('sourceopen')), 0); }
    $close() { if (this.$st === 'closed') return; this.$st = 'closed'; for (const b of this.$_l) { b.$_s = null; b.updating = false; b.$_n++; } this.$_l = []; this.sourceBuffers.$set([]); this.activeSourceBuffers.$set([]); setTimeout(() => dispatch(this, new Event('sourceclose')), 0); } $fail(why) { const e = this.$_e, m = reel(e); if (!m.err) { this.$st = 'ended'; dispatch(this, new Event('sourceended')); failed(e, m, m.look.ready ? 3 : 4, why); } }
    $chk() { if (this.$st !== 'open' || this.$_l.some((b) => b.updating)) throw new DOMException('Kaynak açık değil', 'InvalidStateError'); } get duration() { return this.$st === 'closed' ? NaN : peek(this.$_e, reel(this.$_e)).dur; }
    set duration(v) { v = +v; if (isNaN(v) || v < 0) throw new TypeError('Süre geçersiz'); this.$chk(); N.film('set', this.$_e.$kz, 'dur', v); this.$late(); } $late() { const e = this.$_e, g = reel(e).gen; setTimeout(() => reel(e).gen === g && film(e), 0); }
    addSourceBuffer(t) { if (!t) throw new TypeError('Tür boş'); if (!MediaSource.isTypeSupported(t)) throw new DOMException('Tür desteklenmiyor', 'NotSupportedError'); if (this.$st !== 'open') throw new DOMException('Kaynak açık değil', 'InvalidStateError'); if (this.$_l.length > 7) throw new DOMException('Çok fazla tampon', 'QuotaExceededError'); const b = new SourceBuffer(this, N.film('buf', this.$_e.$kz)); this.$_l.push(b); this.sourceBuffers.$set(this.$_l); this.activeSourceBuffers.$set(this.$_l); dispatch(this.sourceBuffers, new Event('addsourcebuffer')); return b; }
    removeSourceBuffer(b) { if (!this.$_l.includes(b)) throw new DOMException('Tampon burada değil', 'NotFoundError'); b.updating = false; b.$_n++; N.film('unbuf', this.$_e.$kz, b.$id); b.$_s = null; this.$_l = this.$_l.filter((x) => x !== b); this.sourceBuffers.$set(this.$_l); this.activeSourceBuffers.$set(this.$_l); dispatch(this.sourceBuffers, new Event('removesourcebuffer')); }
    endOfStream(why) { this.$chk(); this.$st = 'ended'; if (why) return void this.$fail(why === 'network' ? 'Ağ hatası' : 'Çözülemedi'); N.film('set', this.$_e.$kz, 'end', 1); setTimeout(() => dispatch(this, new Event('sourceended')), 0); this.$late(); } setLiveSeekableRange(a, b) { this.$live = [a, b]; } clearLiveSeekableRange() { this.$live = null; }
    static isTypeSupported(t) { return plays(t) === 'probably' && /mp4/i.test(t); } static get canConstructInDedicatedWorker() { return false; }
  }
  for (const [C, l] of [[SourceBufferList, ['addsourcebuffer', 'removesourcebuffer']], [SourceBuffer, ['updatestart', 'update', 'updateend', 'error', 'abort']], [MediaSource, ['sourceopen', 'sourceended', 'sourceclose']]]) for (const t of l) C.prototype['on' + t] = null;
  class MediaMetadata { constructor(o = {}) { Object.assign(this, { title: '', artist: '', album: '', artwork: [] }, o); } }
  const Audio = function (u) { const a = document.createElement('audio'); a.preload = 'auto'; if (u !== undefined) a.src = u; return a; }; Audio.prototype = HTMLAudioElement.prototype;
  const HTMLTrackElement = el('HTMLTrackElement', HTMLElement, { kind: '', src: ['src', 'u'], srclang: '', label: '', default: ['default', 'b'] }); TAGS.track = HTMLTrackElement;
  tell(HTMLTrackElement.prototype, { get track() { return this.$_t ||= new TextTrack(this.kind || 'subtitles', this.label, this.srclang); }, get readyState() { return 0; } });
  // Şifreli yayın açılmaz; oynatıcılar yalnızca adların varlığına bakar
  class MediaKeySystemAccess { getConfiguration() { return {}; } createMediaKeys() { return Promise.reject(new DOMException('Şifreli yayın desteklenmiyor', 'NotSupportedError')); } } class MediaKeys {} class MediaKeySession extends EventTarget {}
  give({ MediaSource, SourceBuffer, SourceBufferList, TimeRanges, MediaError, TextTrack, TextTrackCue, TextTrackList: TrackList, AudioTrackList: TrackList, VTTCue, HTMLTrackElement, Audio, MediaMetadata, MediaKeySystemAccess, MediaKeys, MediaKeySession, MediaEncryptedEvent: evc('MediaEncryptedEvent', Event, { initDataType: '', initData: null }) });
  Object.assign(navigator, {
    mediaCapabilities: { decodingInfo: (c) => { const v = c && c.video, a = c && c.audio, size = v ? v.width * v.height : 0, ok = (!v || plays(`${v.contentType}; width=${v.width}; height=${v.height}; framerate=${v.framerate}`) === 'probably') && (!a || plays(a.contentType) === 'probably') && !c.keySystemConfiguration; return Promise.resolve({ supported: ok, smooth: ok, powerEfficient: ok && size <= 1280 * 720, configuration: c }); } },
    mediaSession: { metadata: null, playbackState: 'none', setActionHandler() {}, setPositionState() {} }, requestMediaKeySystemAccess: () => Promise.reject(new DOMException('Şifreli yayın desteklenmiyor', 'NotSupportedError')),
  });
  // Belgede hazır yazılmış <video src>, <audio src>
  const scan = () => { for (const e of document.querySelectorAll('video,audio')) if (reel(e).net === 0 && (e.hasAttribute('src') || e.querySelector('source'))) open(e); };
  // ---- tam ekran ----
  // Pencere kabul edince ('full' iletisi) öğe büyür, söz tutulur. Yalnızca kullanıcının dokunuşundan sonra istenebilir
  let big = null, bigWish = null, bigOut = [];
  const bigNow = () => (big && big.isConnected ? big : null);
  const bigTell = (e, t) => { for (const n of [t, 'webkit' + t]) fire(e && e.isConnected ? e : document, Event, n, { bubbles: true, composed: true }); };
  const goBig = (e) => new Promise((ok, no) => {
    if (bigNow() === e) return ok();
    if (!e.isConnected || N.now() - acted > 5000) { later(e, 'fullscreenerror', 'webkitfullscreenerror'); return no(new TypeError('Tam ekran yalnızca dokununca açılır')); }
    if (bigWish) bigWish.no(new TypeError('Yerine başka istek geldi')); bigWish = { e, ok, no }; N.full(e.$kz);
  });
  const leaveBig = () => (bigNow() ? new Promise((ok) => { bigOut.push(ok); N.full(-1); }) : Promise.reject(new TypeError('Tam ekran açık değil')));
  const bigGate = (on) => {
    const w = bigWish, old = big; bigWish = null; big = on && w ? w.e : null;
    if (big) { bigTell(big, 'fullscreenchange'); w.ok(); return; }
    if (old) bigTell(old, 'fullscreenchange'); if (w) { bigTell(w.e, 'fullscreenerror'); w.no(new TypeError('Tam ekran açılamadı')); } for (const f of bigOut.splice(0)) f();
  };
  tell(Element.prototype, { requestFullscreen() { return goBig(this); }, webkitRequestFullscreen() { goBig(this).catch(() => {}); }, webkitRequestFullScreen() { goBig(this).catch(() => {}); } });
  tell(HTMLVideoElement.prototype, { webkitEnterFullscreen() { goBig(this).catch(() => {}); }, webkitEnterFullScreen() { goBig(this).catch(() => {}); }, get webkitSupportsFullscreen() { return true; }, get webkitDisplayingFullscreen() { return bigNow() === this; } });
  tell(Document.prototype, {
    get fullscreenElement() { return bigNow(); }, get webkitFullscreenElement() { return bigNow(); }, get webkitCurrentFullScreenElement() { return bigNow(); }, get webkitIsFullScreen() { return !!bigNow(); }, get fullscreen() { return !!bigNow(); },
    get fullscreenEnabled() { return true; }, get webkitFullscreenEnabled() { return true; }, exitFullscreen() { return leaveBig(); }, webkitExitFullscreen() { leaveBig().catch(() => {}); }, webkitCancelFullScreen() { leaveBig().catch(() => {}); },
  });
  // Rust'tan gelenler; ilgilenilmeyene false
  const mediaGate = (op, a, b, c, d) => {
    if (op === 'flow') { const f = flows.get(a); if (!f) return true; if (b === 'end' || b === 'fail') flows.delete(a); try { if (b === 'head') f(b, c[0], c[1], c[2]); else f(b, c); } catch (e) { report(e); } return true; }
    if (op === 'film') { const e = alive.get(a); if (e) film(e); return true; }
    if (op === 'full') { bigGate(a); return true; }
    if (op === 'ready') scan(); return false;
  };
