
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
  const crews = new Map(), WHO = N.crew('who'); let crewNo = 0, chief = null;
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
    give({ Worker });
  } else {
    const [name, at] = WHO, url = new URL(at), link = chief = new Link(0, 'i'), quit = Symbol('bitti'); let early = [], over = false;
    // Belge ve pencere işçide yoktur; betikler "typeof window" ve "typeof document" ile buna bakar
    const gone = /^(window|document|parent|top|frames|frameElement|opener|localStorage|sessionStorage|screen(X|Y|Left|Top)?|visualViewport|history|customElements|speechSynthesis|alert|confirm|prompt|open|print|stop|focus|blur|getComputedStyle|getSelection|matchMedia|scroll.*|move(To|By)|resize(To|By)|find|inner(Width|Height)|outer(Width|Height)|page[XY]Offset|devicePixelRatio|event|length|status|closed|external|clientInformation|.*bars?|captureEvents|releaseEvents|(webkit)?(request|cancel)AnimationFrame|(request|cancel)IdleCallback|Window|Document.*|DOMParser|DOMImplementation|XMLSerializer|XPath.*|Node.*|Element.*|HTML.*|SVG.*|CSS.*|StyleSheet.*|MediaQueryList.*|Attr|NamedNodeMap|CharacterData|Text|Comment|ShadowRoot|Range|Selection|TreeWalker|Image|Option|Audio|Mutation.*|IntersectionObserver.*|ResizeObserver.*|(Mouse|Pointer|Wheel|Keyboard|Focus|Input|Touch|Drag|UI|Animation|Transition|Storage|Submit|PopState|HashChange|Toggle|Command)Event|Animation|KeyframeEffect|MediaSource|SourceBuffer.*|AudioContext|webkitAudioContext|.*AudioNode|ServiceWorkerContainer|MediaDevices|on(?!error$|messageerror$|message$|unhandledrejection$|rejectionhandled$|online$|offline$|languagechange$).*)$/;
    for (const k of Object.getOwnPropertyNames(G)) if (gone.test(k)) Reflect.deleteProperty(G, k);
    const place = { toString: () => at, origin: url.protocol === 'blob:' ? location.origin : url.origin }; for (const k of ['href', 'protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash']) place[k] = url[k];
    // importScripts: dosya gelene kadar işçi bekler; içindeki hata çağırana gider
    const importScripts = (...l) => { for (const u of l.map((u) => new URL(String(u), url.protocol === 'blob:' ? document.baseURI : at).href)) if (N.crew('run', u) === null) throw new DOMException(`Failed to execute 'importScripts' on 'WorkerGlobalScope': The script at '${u}' failed to load.`, 'NetworkError'); };
    class WorkerGlobalScope extends EventTarget { constructor() { super(); throw new TypeError('Illegal constructor'); } static [Symbol.hasInstance](x) { return x === G; } }
    class DedicatedWorkerGlobalScope extends WorkerGlobalScope {}
    class WorkerLocation {} class WorkerNavigator {}
    Object.setPrototypeOf(place, WorkerLocation.prototype); Object.freeze(place);
    give({ name, importScripts, WorkerGlobalScope, DedicatedWorkerGlobalScope, WorkerLocation, WorkerNavigator, constructor: DedicatedWorkerGlobalScope, onmessage: null, onmessageerror: null, origin: place.origin, postMessage(d, t) { if (!arguments.length) throw new TypeError("Failed to execute 'postMessage' on 'DedicatedWorkerGlobalScope': 1 argument required, but only 0 present."); link.send(0, '', d, listOf(t)); }, close() { if (over) return; over = true; soon(() => link.send(2, '')); } });
    Object.defineProperty(G, 'location', { value: place, writable: false, configurable: true });
    delete navigator.serviceWorker; delete navigator.mediaDevices;
    link.get = (kind, data, ports) => { if (early) early.push([data, ports]); else if (!over) dispatch(G, new MessageEvent('message', { data, ports })); };
    // İletiler betiğin ilk çalışması bitince dağıtılır
    document.addEventListener('DOMContentLoaded', () => { const l = early; early = null; for (const [d, p] of l) soon(() => link.get(0, d, p)); });
    G.addEventListener('error', (e) => { queueMicrotask(() => { if (!e.defaultPrevented) link.send(1, '', { message: String(e.message), filename: String(e.filename || at), lineno: e.lineno | 0, colno: e.colno | 0 }); }); });
    document.addEventListener('error', (e) => { if (e.target instanceof HTMLScriptElement) link.send(1, '', null); }, true);
  }
  { const old = more; more = (op, a, b, c, d) => {
    if (op !== 'crew') return old(op, a, b, c, d); const l = a === 0 ? chief : crews.get(a); if (!l) return;
    try { if (b) l.got(b); else l.get(1, null), l.get(2); } catch (e) { report(e); }
  }; }
