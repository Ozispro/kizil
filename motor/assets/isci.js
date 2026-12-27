
  // ---- arka plan işçileri: her biri kendi iş parçacığında çalışan ayrı bir betik motoru ----
  // İletiyi V8 kopyalar. Onun bilmediği nesneler (Blob, ImageData, MessagePort) yerlerine konan boş nesnelerle birlikte ayrıca yazılır
  const uncopied = (x) => { throw new DOMException(`${typeof x === 'function' ? 'İşlev' : x.constructor?.name || 'Nesne'} kopyalanamaz`, 'DataCloneError'); };
  const odd = (x) => x instanceof Blob || x instanceof ImageData || x instanceof MessagePort || x instanceof DOMException;
  const holds = (v) => {
    const seen = new Set(), todo = [v];
    while (todo.length) {
      const x = todo.pop(); if (typeof x === 'function' || typeof x === 'symbol') uncopied(x); if (typeof x !== 'object' || x === null || seen.has(x)) continue; if (odd(x)) return true;
      if (ArrayBuffer.isView(x) || x instanceof ArrayBuffer || x instanceof Date || x instanceof RegExp) continue; if (x instanceof Node || x === G) uncopied(x); seen.add(x);
      if (x instanceof Map) for (const [k, y] of x) todo.push(k, y); else if (x instanceof Set) todo.push(...x); else if (Array.isArray(x)) { for (let i = 0; i < x.length; i++) if (typeof x[i] === 'object' || typeof x[i] === 'function') todo.push(x[i]); } else if (!(x instanceof Error)) for (const k of Object.keys(x)) todo.push(x[k]);
    }
    return false;
  };
  /** Karşı taraftaki betik motoruna giden yol. Kapılar (MessagePort) bu yolda numarayla gösterilir */
  let ways = 0;
  class Link {
    constructor(id, side) { this.id = id; this.side = side; this.ports = new Map(); this.get = null; }
    /** kind: 0 ileti, 1 hata, 2 bitti; to: kapı adı */
    send(kind, to, d, l = []) {
      const kit = []; let v = d; if (new Set(l).size !== l.length) throw new DOMException('Aynı nesne iki kez aktarılamaz', 'DataCloneError');
      if (holds(d) || l.some((x) => x instanceof MessagePort)) {
        const seen = new Map(), keep = (x, y) => { seen.set(x, y); return y; };
        const go = (x) => {
          if (typeof x !== 'object' || x === null) return x; if (seen.has(x)) return seen.get(x);
          if (x instanceof Blob) { const h = keep(x, {}); kit.push([h, x instanceof File ? 'file' : 'blob', x.$_b, x.type, x.name, x.lastModified]); return h; }
          if (x instanceof ImageData) { const h = keep(x, {}); kit.push([h, 'image', x.data, x.width, x.height]); return h; }
          if (x instanceof DOMException) { const h = keep(x, {}); kit.push([h, 'oops', x.message, x.name]); return h; }
          if (x instanceof MessagePort) { if (!l.includes(x)) throw new DOMException('MessagePort aktarılmalı', 'DataCloneError'); const h = keep(x, {}); kit.push([h, 'port', x]); return h; }
          if (ArrayBuffer.isView(x) || x instanceof ArrayBuffer || x instanceof Date || x instanceof RegExp || x instanceof Error) return x;
          if (x instanceof Map) { const m = keep(x, new Map()); for (const [k, y] of x) m.set(go(k), go(y)); return m; } if (x instanceof Set) { const m = keep(x, new Set()); for (const y of x) m.add(go(y)); return m; }
          const o = keep(x, Array.isArray(x) ? new Array(x.length) : {}); for (const k of Object.keys(x)) o[k] = go(x[k]); return o;
        };
        v = go(d);
        // Aktarılan kapı iletide geçmese de gider
        const out = l.filter((x) => x instanceof MessagePort).map((x) => { if (x.$gone) throw new DOMException('Kapı daha önce aktarılmış', 'DataCloneError'); return go(x); });
        // Sayı ve metinlerde taşınamayan bir şey varsa kapılar bağlanmadan anlaşılsın
        N.crew('copy', v); const after = []; for (const k of kit) if (k[1] === 'port') k[2] = this.lend(k[2], after);
        this.put([kind, to, v, kit, out]); after.forEach((f) => f());
      } else this.put([kind, to, v]);
      for (const x of l) if (x instanceof ArrayBuffer && !x.detached) x.transfer();
    }
    put(m) { try { N.crew('post', this.id, m); } catch (e) { throw e instanceof DOMException ? e : new DOMException(e?.message || 'Kopyalanamaz', 'DataCloneError'); } }
    /** Bu taraftaki kapıyı karşıya verir; eşi artık oraya yazar */
    lend(p, after) {
      const n = this.side + ++ways, o = p.$_o, back = p.$_q.splice(0), far = (d, l) => this.send(0, n, d, l); p.$_o = null; p.$gone = true;
      if (o?.$far) { o.$link.ports.set(o.$n, { $take: far }); this.ports.set(n, { $take: (d, l) => o.$far(d, l) }); } else if (o) { o.$_o = { $far: far, $link: this, $n: n }; this.ports.set(n, o); }
      after.push(() => { for (const m of back) far(...m); }); return n;
    }
    got([kind, to, v, kit, out]) {
      let ports = [];
      if (kit) {
        const real = new Map(), seen = new Set();
        for (const [h, k, a, b, c, d] of kit) real.set(h, k === 'blob' ? new Blob([a], { type: b }) : k === 'file' ? new File([a], c, { type: b, lastModified: d }) : k === 'image' ? new ImageData(a, b, c) : k === 'oops' ? new DOMException(a, b) : this.port(a));
        const go = (x) => {
          if (typeof x !== 'object' || x === null) return x; if (real.has(x)) return real.get(x); if (seen.has(x) || ArrayBuffer.isView(x) || x instanceof ArrayBuffer || x instanceof Date || x instanceof RegExp || x instanceof Error) return x; seen.add(x);
          if (x instanceof Map) { const l = [...x]; x.clear(); for (const [k, y] of l) x.set(go(k), go(y)); } else if (x instanceof Set) { const l = [...x]; x.clear(); for (const y of l) x.add(go(y)); } else for (const k of Object.keys(x)) { const y = x[k], z = go(y); if (z !== y) x[k] = z; }
          return x;
        };
        v = go(v); ports = out.map((h) => real.get(h));
      }
      if (to) this.ports.get(to)?.$take(v, ports); else this.get(kind, v, ports);
    }
    port(n) { const p = new MessagePort(); p.$_o = { $far: (d, l) => this.send(0, n, d, l), $link: this, $n: n }; this.ports.set(n, p); return p; }
  }
  // Belge ve pencere işçide yoktur; betikler "typeof window" ve "typeof document" ile buna bakar
  const offpage = /^(window|document|parent|top|frames|frameElement|opener|localStorage|sessionStorage|screen(X|Y|Left|Top)?|visualViewport|history|customElements|speechSynthesis|alert|confirm|prompt|open|print|stop|focus|blur|getComputedStyle|getSelection|matchMedia|scroll.*|move(To|By)|resize(To|By)|find|inner(Width|Height)|outer(Width|Height)|page[XY]Offset|devicePixelRatio|event|length|status|closed|external|clientInformation|.*bars?|captureEvents|releaseEvents|(webkit)?(request|cancel)AnimationFrame|(request|cancel)IdleCallback|Window|Document.*|DOMParser|DOMImplementation|XMLSerializer|XPath.*|Node.*|Element.*|HTML.*|SVG.*|CSS.*|StyleSheet.*|MediaQueryList.*|Attr|NamedNodeMap|CharacterData|Text|Comment|ShadowRoot|Range|Selection|TreeWalker|Image|Option|Audio|Mutation.*|IntersectionObserver.*|ResizeObserver.*|(Mouse|Pointer|Wheel|Keyboard|Focus|Input|Touch|Drag|UI|Animation|Transition|Storage|Submit|PopState|HashChange|Toggle|Command)Event|Animation|KeyframeEffect|MediaSource|SourceBuffer.*|AudioContext|webkitAudioContext|.*AudioNode|ServiceWorkerContainer|MediaDevices|on(?!error$|messageerror$|message$|unhandledrejection$|rejectionhandled$|online$|offline$|languagechange$).*)$/;
  const crews = new Map(), WHO = N.crew('who'); let crewNo = FIRST_NO, chief = null;
  const listOf = (t) => Array.isArray(t) ? t : [...(t?.transfer || [])];
  if (!WHO) {
    class Worker extends EventTarget {
      constructor(u, o) {
        super(); if (!arguments.length) throw new TypeError("Failed to construct 'Worker': 1 argument required, but only 0 present.");
        let at; try { at = new URL(String(u), document.baseURI); } catch { throw new DOMException('İşçinin adresi geçersiz', 'SyntaxError'); }
        if (at.protocol !== 'data:' && at.origin !== location.origin) throw new DOMException(`Failed to construct 'Worker': Script at '${at.href}' cannot be accessed from origin '${location.origin}'.`, 'SecurityError');
        const id = ++crewNo, link = new Link(id, 's'); Object.defineProperty(this, '$_l', { value: link, writable: true }); this.onmessage = this.onmessageerror = this.onerror = null;
        link.get = (kind, d, ports) => {
          if (kind === 0) dispatch(this, new MessageEvent('message', { data: d, ports }));
          else if (kind === 1) { if (dispatch(this, d ? new ErrorEvent('error', { ...d, cancelable: true }) : new Event('error', { cancelable: true })) && d) N.log('Hata: işçi: ' + d.message); }
          else this.terminate();
        };
        if (N.crew('start', id, at.href, o?.name === undefined ? '' : String(o.name), o?.type === 'module')) crews.set(id, link); else { this.$_l = null; soon(() => dispatch(this, new Event('error'))); }
      }
      postMessage(d, t) { if (!arguments.length) throw new TypeError("Failed to execute 'postMessage' on 'Worker': 1 argument required, but only 0 present."); if (this.$_l) this.$_l.send(0, '', d, listOf(t)); else N.crew('copy', d); }
      terminate() { const l = this.$_l; if (!l) return; this.$_l = null; l.ports.clear(); crews.delete(l.id); N.crew('end', l.id); }
    }
    for (const k of ['onmessage', 'onmessageerror', 'onerror']) Worker.prototype[k] = null;
    give({ Worker });
  } else {
    const [name, at] = WHO, url = new URL(at), link = chief = new Link(0, 'i'), quit = Symbol('bitti'); let early = [], over = false;
    for (const k of Object.getOwnPropertyNames(G)) if (offpage.test(k)) Reflect.deleteProperty(G, k);
    const place = { toString: () => at, origin: url.protocol === 'blob:' ? location.origin : url.origin }; for (const k of ['href', 'protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash']) place[k] = url[k];
    // importScripts: dosya gelene kadar işçi bekler; içindeki hata çağırana gider
    const importScripts = (...l) => { for (const u of l.map((u) => new URL(String(u), url.protocol === 'blob:' ? document.baseURI : at).href)) if (N.crew('run', u) === null) throw new DOMException(`Failed to execute 'importScripts' on 'WorkerGlobalScope': The script at '${u}' failed to load.`, 'NetworkError'); };
    class WorkerGlobalScope extends EventTarget { constructor() { super(); throw new TypeError('Illegal constructor'); } static [Symbol.hasInstance](x) { return x === G; } }
    class DedicatedWorkerGlobalScope extends WorkerGlobalScope {}
    class WorkerLocation {} class WorkerNavigator {}
    Object.setPrototypeOf(place, WorkerLocation.prototype); Object.freeze(place);
    const beat = (f) => setTimeout(() => f(performance.now()), 16);
    Object.defineProperty(G, Symbol.toStringTag, { value: 'DedicatedWorkerGlobalScope', configurable: true });
    give({ requestAnimationFrame: beat, cancelAnimationFrame: (n) => clearTimeout(n), name, importScripts, WorkerGlobalScope, DedicatedWorkerGlobalScope, WorkerLocation, WorkerNavigator, constructor: DedicatedWorkerGlobalScope, onmessage: null, onmessageerror: null, origin: place.origin, postMessage(d, t) { if (!arguments.length) throw new TypeError("Failed to execute 'postMessage' on 'DedicatedWorkerGlobalScope': 1 argument required, but only 0 present."); link.send(0, '', d, listOf(t)); }, close() { if (over) return; over = true; soon(() => link.send(2, '')); } });
    Object.defineProperty(G, 'location', { value: place, writable: false, configurable: true });
    delete navigator.serviceWorker; delete navigator.mediaDevices;
    link.get = (kind, data, ports) => { if (early) early.push([data, ports]); else if (!over) dispatch(G, new MessageEvent('message', { data, ports })); };
    // İletiler betiğin ilk çalışması bitince dağıtılır
    document.addEventListener('DOMContentLoaded', () => { const l = early; early = null; for (const [d, p] of l) soon(() => link.get(0, d, p)); });
    G.addEventListener('error', (e) => { queueMicrotask(() => { if (!e.defaultPrevented) link.send(1, '', { message: String(e.message), filename: String(e.filename || at), lineno: e.lineno | 0, colno: e.colno | 0 }); }); });
    document.addEventListener('error', (e) => { if (e.target instanceof HTMLScriptElement) link.send(1, '', null); }, true);
  }
  // ---- içteki sayfalar (iframe): her biri başka bir betik motorundadır, konuşmanın tek yolu iletidir ----
  let nested = null;
  if (!WHO) {
    const NEST = N.nest('who'), kids = new Map(), blanks = new Set(), talls = new WeakMap();
    const barred = (k) => { throw new DOMException(`Blocked a frame with origin "${location.origin}" from accessing a cross-origin frame.`, 'SecurityError'); };
    const aimOf = (t) => { if (t === undefined || t === '/') return '/'; if (t === '*') return t; try { return new URL(String(t)).origin; } catch { throw new DOMException(`Failed to execute 'postMessage' on 'Window': Invalid target origin '${t}' in a call to 'postMessage'.`, 'SyntaxError'); } };
    /** Karşıdaki sayfaya giden yol. Kapıların iletileri kime gittiği baştan belli olduğu için denetlenmez */
    class Way extends Link {
      constructor(go, side, source) { super(0, side); this.go = go; this.to = '*'; this.from = ''; this.get = (kind, data, ports) => dispatch(G, new MessageEvent('message', { data, ports, origin: this.from, source: source() })); }
      put(m) { try { this.go(m[1] ? '*' : this.to, m); } catch (e) { throw e instanceof DOMException ? e : new DOMException(e?.message || 'Kopyalanamaz', 'DataCloneError'); } }
      post(n, a, d, o, l) { if (!n) throw new TypeError("Failed to execute 'postMessage' on 'Window': 1 argument required, but only 0 present."); const w = typeof o === 'object' && o !== null; this.to = aimOf(w ? o.targetOrigin : o); this.send(0, '', d, w ? [...(o.transfer || [])] : [...(l || [])]); }
    }
    const EMPTY = /^\s*($|about:|javascript:)/i, blank = (e) => !e.hasAttribute('srcdoc') && EMPTY.test(e.getAttribute('src') || '');
    const near = (e) => { const s = e.getAttribute('sandbox'); if (s !== null && !/allow-same-origin/i.test(s)) return false; if (blank(e) || e.hasAttribute('srcdoc')) return true; try { return new URL(e.src, document.baseURI).origin === location.origin; } catch { return false; } };
    /** Adresi olmayan iç sayfanın belgesi buradadır; içine yazılan görünsün diye iç sayfaya gönderilir */
    const flush = (f) => { f.tick = 0; const h = f.text ?? (f.doc.body?.childNodes.length || f.doc.head?.childNodes.length ? f.doc.documentElement.outerHTML : ''); if (h && h !== f.sent && f.el.isConnected && blank(f.el)) { f.sent = h; N.nest('html', f.el.$kz, h); } };
    const watch = (f) => { if (f.tick) return; f.tick = 1; setTimeout(() => flush(f), 0); setTimeout(() => flush(f), 60); setTimeout(() => flush(f), 800); };
    const docOf = (f) => {
      const e = f.el, bare = blank(e), key = bare ? '' : e.getAttribute('srcdoc') ?? e.src;
      if (!f.doc || f.key !== key) {
        const d = e.hasAttribute('srcdoc') ? new DOMParser().parseFromString(key, 'text/html') : document.implementation.createHTMLDocument(''); f.doc = d; f.key = key; f.text = undefined;
        const own = { defaultView: { get: () => f.win }, readyState: { get: () => 'complete' }, location: { get: () => f.win.location }, open: { value: () => { f.text = ''; return d; } }, write: { value: (...a) => { f.text = (f.text ?? '') + a.join(''); watch(f); } }, writeln: { value: (...a) => d.write(...a, '\n') }, close: { value: () => { if (f.text !== undefined) { const t = f.text; flush(f); try { d.body.innerHTML = t; } catch {} } } } };
        for (const k in own) Object.defineProperty(d, k, { configurable: true, ...own[k] });
        // Aynı sitenin sayfasını boyuna göre uzatan siteler yalnızca bunu sorar
        const tall = () => talls.get(e) || 0; if (!bare) for (const x of [d.body, d.documentElement]) if (x) for (const k of ['scrollHeight', 'offsetHeight', 'clientHeight']) Object.defineProperty(x, k, { get: tall, configurable: true });
      }
      if (bare) watch(f); return f.doc;
    };
    const kid = (e) => {
      let f = kids.get(e.$kz); if (f && f.el === e) return f; f = { el: e, doc: null, tick: 0 }; kids.set(e.$kz, f);
      f.way = new Way((to, m) => N.nest('say', e.$kz, to, m), 'd', () => f.win);
      const own = {
        postMessage(d, o, l) { if (blank(e)) { if (o !== '*' && aimOf(o) !== '/' && aimOf(o) !== location.origin) return; const v = structuredClone(d); setTimeout(() => dispatch(f.win, new MessageEvent('message', { data: v, origin: location.origin, source: G })), 0); return; } f.way.post(arguments.length, 0, d, o, l); },
        get closed() { return !e.isConnected; }, get parent() { return G; }, get top() { return G.top; }, get window() { return f.win; }, get self() { return f.win; }, get frames() { return f.win; }, get length() { return 0; }, get opener() { return null; }, focus() { e.focus(); }, blur() { e.blur(); }, close() {},
        get frameElement() { return near(e) ? e : barred(); }, get document() { return near(e) ? docOf(f) : barred(); },
        get location() { const go = (u) => { e.src = new URL(String(u), document.baseURI).href; }; return { replace: go, assign: go, reload() { const s = e.getAttribute('src'); e.setAttribute('src', ''); setTimeout(() => e.setAttribute('src', s || ''), 0); }, set href(u) { go(u); }, get href() { return !near(e) ? barred() : blank(e) ? 'about:blank' : e.hasAttribute('srcdoc') ? 'about:srcdoc' : e.src; }, get origin() { return near(e) ? location.origin : barred(); }, get pathname() { return near(e) ? new URL(this.href).pathname : barred(); }, get search() { return near(e) ? new URL(this.href).search : barred(); }, get hash() { return near(e) ? new URL(this.href).hash : barred(); }, toString() { return this.href; } }; }, set location(u) { this.location.replace(u); },
      };
      const loose = { __proto__: null };
      // Başka kaynağın penceresinde yalnızca iletişim kurulabilir; kendi kaynağındaki, bizim genel nesnelerimizi gösterir
      f.win = new Proxy(new EventTarget(), {
        get: (t, k) => { if (k in own) return own[k]; if (typeof k === 'symbol' || k === 'then') return undefined; if (k in loose) return loose[k]; if (!near(e)) return barred(); if (k in t) return t[k].bind(t); const v = G[k]; return typeof v === 'function' && /^[a-z]/.test(k) ? v.bind(G) : v; },
        set: (t, k, v) => { if (k === 'location') own.location = v; else if (!near(e)) barred(); else loose[k] = v; return true; }, has: (t, k) => k in own || k in loose || k in t || near(e) && k in G,
      });
      return f;
    };
    for (const C of [HTMLIFrameElement, kinds.HTMLFrameElement]) {
      def(C.prototype, 'contentWindow', function () { return this.isConnected ? kid(this).win : null; });
      def(C.prototype, 'contentDocument', function () { return this.isConnected && near(this) ? docOf(kid(this)) : null; });
    }
    const all = () => [...document.querySelectorAll('iframe,frame')], named = (k) => typeof k !== 'string' ? null : /^\d+$/.test(k) ? all()[+k] : k && all().find((e) => e.getAttribute('name') === k || e.id === k);
    Object.defineProperty(G, 'length', { get: () => all().length, configurable: true });
    Object.defineProperty(G, 'frames', { value: new Proxy(G, { get: (t, k) => { if (typeof k === 'string' && (/^\d+$/.test(k) || !(k in G))) { const e = named(k); return e ? e.contentWindow : undefined; } const v = G[k]; return typeof v === 'function' && /^[a-z]/.test(String(k)) ? v.bind(G) : v; }, set: (t, k, v) => { G[k] = v; return true; } }), writable: true, configurable: true });
    let above = null;
    // Dıştaki sayfanın içindeki öteki sayfalar (`parent.frames.ad`): iletileri dıştaki sayfaya uğramadan gider. Google'ın robot
    // denetiminde kutucuk ile resimli soru böyle konuşur
    const beside = new Map(), kin = () => { const [me, ...l] = N.nest('kin') || [], o = []; for (let i = 0; i < l.length; i += 3) o.push({ id: l[i], name: l[i + 1], near: l[i + 2] }); return { me, all: o }; };
    const sib = (id) => {
      let b = beside.get(id); if (b) return b; b = { win: null, way: null, doc: null }; beside.set(id, b);
      const near = () => kin().all.some((k) => k.id === id && k.near);
      b.way = new Way((to, m) => N.nest('beside', id, to, m), `b${kin().me}.`, () => b.win);
      const own = {
        postMessage(d, o, l) { b.way.post(arguments.length, 0, d, o, l); }, length: 0, opener: null, focus() {}, blur() {}, close() {}, get closed() { return !kin().all.some((k) => k.id === id); }, get window() { return b.win; }, get self() { return b.win; }, get frames() { return b.win; }, get parent() { return above.win; }, get top() { return G.top; },
        // Kaynağı aynı olanın belgesine bakılabilir ama içeriği burada yoktur
        get document() { return near() ? b.doc ??= document.implementation.createHTMLDocument('') : barred(); },
      };
      b.win = new Proxy({}, { get: (t, k) => k in own ? own[k] : typeof k === 'symbol' || k === 'then' ? undefined : near() ? undefined : barred(), set: () => barred(), has: (t, k) => k in own });
      return b;
    };
    const beyond = (k) => { if (typeof k !== 'string' || !k) return null; if (k === G.name) return G; const x = kin().all.find((x) => x.name === k); return x ? sib(x.id).win : null; };
    if (NEST) {
      const [name, lone, ...ups] = NEST, outer = (top) => {
        const way = new Way((to, m) => N.nest('up', to, m, top), top ? 't' : 'u', () => win), go = (u) => N.nest('go', new URL(String(u), document.baseURI).href, top);
        const own = { postMessage(d, o, l) { way.post(arguments.length, 0, d, o, l); }, closed: false, length: 1, opener: null, focus() {}, blur() {}, close() {}, get window() { return win; }, get self() { return win; }, get frames() { return win; }, get parent() { return G.top; }, get top() { return G.top; }, get location() { return { replace: go, assign: go, set href(u) { go(u); }, get href() { return barred(); }, toString: barred }; } };
        const win = new Proxy({}, { get: (t, k) => k in own ? own[k] : typeof k === 'symbol' || k === 'then' ? undefined : !top && beyond(k) || barred(), set: (t, k, v) => { if (k !== 'location') barred(); go(v); return true; }, has: (t, k) => k in own }); return { win, way };
      };
      above = outer(false); const top = ups.length > 1 ? outer(true) : above; give({ name, parent: above.win, top: top.win }); Object.defineProperty(G, 'frameElement', { get: () => null, configurable: true });
      Object.defineProperty(location, 'ancestorOrigins', { value: Object.assign([...ups], { item: (i) => ups[i] ?? null, contains: (u) => ups.includes(u) }), configurable: true }); if (lone) give({ origin: 'null' });
    }
    // Öteki dünyada iç sayfanın penceresi düğümüyle, dıştakiler adıyla anılır
    whose = (w) => { for (const f of kids.values()) if (f.win === w) return f.el.$kz; for (const [id, b] of beside) if (b.win === w) return 'b' + id; return above && w === above.win ? 'u' : above && w === G.top ? 't' : null; };
    whom = (x) => (typeof x === 'number' ? wrap(x)?.contentWindow ?? null : typeof x === 'string' && x[0] === 'b' ? above && sib(+x.slice(1)).win : x === 'u' ? above?.win : x === 't' ? above && G.top : null);
    nested = (n, kind, from, m) => {
      if (kind === 'beside') { const b = sib(n); b.way.from = from; b.way.got(m); return; }
      if (n < 0) { if (kind === 'say') { above.way.from = from; above.way.got(m); } else if (kind === 'back') dispatch(G, new FocusEvent('focus')); return; }
      const e = wrap(n); if (!e) return;
      if (kind === 'load') { talls.set(e, +from || 0); dispatch(e, new Event('load')); }
      else if (kind === 'say') { const f = kid(e); f.way.from = from; f.way.got(m); }
      else if (kind === 'focus') { const o = document.activeElement; if (o !== e) { document.$_a = e; if (o && o !== document.body) dispatch(o, new FocusEvent('blur', { relatedTarget: e })); } dispatch(G, new FocusEvent('blur')); }
    };
  }
  { const old = more; more = (op, a, b, c, d) => {
    if (op === 'nest') { try { nested?.(a, b, c, d); } catch (e) { report(e); } return; }
    if (op !== 'crew') return old(op, a, b, c, d); const l = a === 0 ? chief : crews.get(a); if (!l) return;
    try { if (b) l.got(b); else l.get(1, null), l.get(2); } catch (e) { report(e); }
  }; }
