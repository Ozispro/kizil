/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
  // +Fire: yalnızca V8 ile açılan sayfaların gördüğü ek nesneler. dom.js'nin içine, kapılardan hemen önce
  // konur ve oradaki her şeyi görür.
  const give = (o) => { for (const k in o) Object.defineProperty(G, k, { value: o[k], writable: true, configurable: true, enumerable: false }); };
  const tell = (o, m) => { for (const k of Object.getOwnPropertyNames(m)) Object.defineProperty(o, k, { ...Object.getOwnPropertyDescriptor(m, k), enumerable: false }); };

  // Program adıyla uyuşan ortam bilgisi
  { const u = navigator.userAgent; navigator.platform = /Windows/.test(u) ? 'Win32' : /Mac OS/.test(u) ? 'MacIntel' : 'Linux x86_64'; if (/Chrome\//.test(u)) navigator.vendor = 'Google Inc.'; navigator.appVersion = u.replace(/^Mozilla\//, ''); }

  // ---- kareler ----
  let rafs = new Map(), rafNow = rafs, rafNo = 0;
  give({
    requestAnimationFrame: (f) => { if (typeof f !== 'function') throw new TypeError('İşlev bekleniyordu'); rafs.set(++rafNo, f); N.frame(); return rafNo; },
    cancelAnimationFrame: (i) => { rafs.delete(i); rafNow.delete(i); },
  });
  const frame = (t) => { rafNow = rafs; rafs = new Map(); for (const f of rafNow.values()) try { f.call(G, t); } catch (e) { report(e); } };

  // ---- fare, parmak ----
  const held = new Map(), want = new Map(), fingers = new Map();
  // `acted`: kullanıcının sayfaya son dokunduğu an
  let over = null, press = null, quiet = false, last = null, px = 0, py = 0, acted = -1e9;
  const count = { n: 0, t: 0, x: 0, y: 0, b: 0 };
  const line = (e) => { const l = []; for (let x = e; x; x = x.parentNode || x.host) if (x instanceof Element) l.push(x); return l; };
  const fire = (e, C, t, o) => { if (!e) return true; const v = new C(t, o); v.isTrusted = true; return dispatch(e, v); };
  // Öğeden öğeye geçiş: out/leave, over/enter
  const cross = (a, b, o, P, M) => {
    const l = line(a), m = line(b), A = new Set(l), Z = new Set(m), out = { ...o, relatedTarget: b }, into = { ...o, relatedTarget: a }, flat = { bubbles: false, cancelable: false };
    for (const [C, p] of [[PointerEvent, P], [MouseEvent, M]]) {
      if (!p) continue;
      if (a) { fire(a, C, p + 'out', out); for (const x of l) if (!Z.has(x)) fire(x, C, p + 'leave', { ...out, ...flat }); }
      if (b) { fire(b, C, p + 'over', into); for (const x of m.reverse()) if (!A.has(x)) fire(x, C, p + 'enter', { ...into, ...flat }); m.reverse(); }
    }
  };
  const FOCUS = 'a[href],button,input,select,textarea,summary,[tabindex],[contenteditable]';
  const focusAt = (e) => { const f = line(e).find((x) => x.matches(FOCUS) && !x.disabled); if (f) { if (document.$_a !== f) f.focus(); } else if (document.$_a) document.$_a.blur(); };
  // Yakalama isteği, bir sonraki işaretçi olayından hemen önce yürürlüğe girer: olayın içinde yapılan istek eskisini bozmaz
  const settleGrab = (id, o) => {
    const a = held.get(id), b = want.get(id), f = (e, t) => fire(e, PointerEvent, t, { ...o, button: 0, cancelable: false }); if (a === b) return;
    held.delete(id); if (a) f(a.isConnected ? a : document, 'lostpointercapture'); if (b) { held.set(id, b); f(b, 'gotpointercapture'); }
  };
  tell(Element.prototype, {
    setPointerCapture(i) { if (i !== 1 && !fingers.has(i)) throw new DOMException('Etkin işaretçi yok', 'NotFoundError'); if (i !== 1 || last && last.buttons) want.set(i, this); },
    releasePointerCapture(i) { if (i !== 1 && !fingers.has(i)) throw new DOMException('Etkin işaretçi yok', 'NotFoundError'); if (want.get(i) === this) want.delete(i); },
    hasPointerCapture(i) { return want.get(i) === this; },
  });
  const ptr = (i, [kind, x, y, button, buttons, mods, dx, dy, finger]) => {
    const touch = finger > 0, id = touch ? finger + 1 : 1, hit = i >= 0 ? wrap(i) : null;
    const o = last = { bubbles: true, cancelable: true, composed: true, view: G, clientX: x, clientY: y, x, y, pageX: x, pageY: y + N.scroll()[0], screenX: x, screenY: y, button, buttons, which: kind === 1 || kind === 2 ? button + 1 : buttons & 1 ? 1 : 0, ctrlKey: !!(mods & 1), shiftKey: !!(mods & 2), altKey: !!(mods & 4), metaKey: !!(mods & 8), movementX: x - px, movementY: y - py, pointerId: id, pointerType: touch ? 'touch' : 'mouse', isPrimary: !touch || fingers.size === 0 || fingers.keys().next().value === id, pressure: buttons || touch && kind < 2 ? 0.5 : 0, width: touch ? 24 : 1, height: touch ? 24 : 1 };
    px = x; py = y;
    settleGrab(id, o); const grab = held.get(id), at = grab && grab.isConnected ? grab : hit;
    if (kind === 1) { const t = N.now(); count.n = t - count.t < 500 && count.b === button && Math.hypot(x - count.x, y - count.y) < (touch ? 24 : 5) ? count.n + 1 : 1; Object.assign(count, { t, x, y, b: button }); }
    if (touch) return finger1(kind, id, hit, at, o);
    if (kind === 4) { if (over && !grab) { cross(over, null, o, 'pointer', 'mouse'); over = null; } return; }
    if (at !== over) { const w = over && over.isConnected ? over : null; over = at; cross(w, at, o, 'pointer', 'mouse'); }
    if (kind === 0) { fire(at, PointerEvent, 'pointermove', { ...o, button: -1 }); if (!quiet) fire(at, MouseEvent, 'mousemove', { ...o, button: 0 }); return; }
    if (kind === 3) return fire(at, WheelEvent, 'wheel', { ...o, deltaX: dx, deltaY: dy });
    const bit = [1, 4, 2][button] || 0, m = { ...o, detail: count.n };
    if (kind === 1) {
      if (!(buttons & ~bit)) { press = at; quiet = !fire(at, PointerEvent, 'pointerdown', o); } else fire(at, PointerEvent, 'pointermove', o);
      if (quiet ? true : fire(at, MouseEvent, 'mousedown', m)) focusAt(at);
      return button === 2 && fire(at, MouseEvent, 'contextmenu', { ...m, buttons: 0 }) ? 2 : 0;
    }
    fire(at, PointerEvent, buttons ? 'pointermove' : 'pointerup', o); if (!quiet) fire(at, MouseEvent, 'mouseup', m);
    if (buttons) return -1;
    quiet = false; const from = press; press = null;
    want.delete(1); if (held.has(1)) { settleGrab(1, o); if (hit !== over) { const w = over; over = hit; cross(w, hit, o, 'pointer', 'mouse'); } }
    if (button !== 0) { fire(at, MouseEvent, 'auxclick', m); return -1; }
    const up = new Set(line(from)), e = from && line(at).find((q) => up.has(q));
    return e ? e.$kz : -1;
  };
  const touchOf = (f) => ({ identifier: f.id, target: f.e, clientX: f.x, clientY: f.y, pageX: f.x, pageY: f.y + N.scroll()[0], screenX: f.x, screenY: f.y, radiusX: 12, radiusY: 12, rotationAngle: 0, force: 0.5 });
  const touches = (t, f, o) => { const l = [...fingers.values()].map(touchOf); l.item = (i) => l[i] || null; const mine = l.filter((x) => x.target === f.e), ch = [touchOf(f)]; ch.item = (i) => ch[i] || null; return fire(f.e, TouchEvent, t, { ...o, touches: l, targetTouches: mine, changedTouches: ch, cancelable: t !== 'touchcancel' }); };
  const finger1 = (kind, id, hit, at, o) => {
    if (kind === 1) {
      const f = { id, e: hit, x: o.x, y: o.y, x0: o.x, y0: o.y, moved: false, own: false }; if (!hit) return; fingers.set(id, f); want.set(id, hit);
      cross(null, hit, o, 'pointer'); f.quiet = !fire(hit, PointerEvent, 'pointerdown', o); f.own = !touches('touchstart', f, o); return !f.own;
    }
    const f = fingers.get(id); if (!f) return -1;
    f.x = o.x; f.y = o.y; if (Math.hypot(f.x - f.x0, f.y - f.y0) > 14) f.moved = true;
    if (kind === 0) { fire(at, PointerEvent, 'pointermove', { ...o, button: -1 }); if (!touches('touchmove', f, o)) f.own = true; return !f.own; }
    const gone = kind === 4; fire(at, PointerEvent, gone ? 'pointercancel' : 'pointerup', o); fingers.delete(id); const free = touches(gone ? 'touchcancel' : 'touchend', f, o); want.delete(id); settleGrab(id, o); cross(at, null, o, 'pointer');
    if (gone || f.moved || f.own || !free || !hit) return -1;
    const m = { ...o, detail: count.n, button: 0, buttons: 0 };
    if (over !== hit) { const w = over && over.isConnected ? over : null; over = hit; cross(w, hit, m, null, 'mouse'); }
    if (!f.quiet) { fire(hit, MouseEvent, 'mousemove', m); if (fire(hit, MouseEvent, 'mousedown', { ...m, buttons: 1 })) focusAt(hit); fire(hit, MouseEvent, 'mouseup', m); } else focusAt(hit);
    const up = new Set(line(f.e)), e = line(hit).find((q) => up.has(q));
    return e ? e.$kz : -1;
  };

  // ---- SVG'nin ölçüleri ----
  const NUM = /[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/gi, nums = (s) => (String(s).match(NUM) || []).map(Number);
  const rad = Math.PI / 180;
  const turn = (t, v) => { const c = Math.cos((v[0] || 0) * rad), s = Math.sin((v[0] || 0) * rad); return t === 'matrix' ? (v.length === 6 ? v : [1, 0, 0, 1, 0, 0]) : t === 'translate' ? [1, 0, 0, 1, v[0] || 0, v[1] || 0] : t === 'scale' ? [v[0] ?? 1, 0, 0, v[1] ?? v[0] ?? 1, 0, 0] : t === 'rotate' ? mul(mul([1, 0, 0, 1, v[1] || 0, v[2] || 0], [c, s, -s, c, 0, 0]), [1, 0, 0, 1, -v[1] || 0, -v[2] || 0]) : t === 'skewX' ? [1, 0, Math.tan((v[0] || 0) * rad), 1, 0, 0] : t === 'skewY' ? [1, Math.tan((v[0] || 0) * rad), 0, 1, 0, 0] : [1, 0, 0, 1, 0, 0]; };
  class SVGMatrix extends DOMMatrix { constructor(m) { super(m instanceof DOMMatrix ? m.$_m : m); } $_n(m) { return new SVGMatrix(m); } multiply(o) { return this.$_n(mul(this.$_m, [o.a, o.b, o.c, o.d, o.e, o.f])); } inverse() { const m = this.$_m; if (!(m[0] * m[3] - m[1] * m[2])) throw new DOMException('Tersi yok', 'InvalidStateError'); return this.$_n(inv(m)); } translate(x = 0, y = 0) { return this.$_n(mul(this.$_m, [1, 0, 0, 1, x, y])); } scale(k = 1) { return this.$_n(mul(this.$_m, [k, 0, 0, k, 0, 0])); } scaleNonUniform(x = 1, y = 1) { return this.$_n(mul(this.$_m, [x, 0, 0, y, 0, 0])); } rotate(a = 0) { return this.$_n(mul(this.$_m, turn('rotate', [a]))); } flipX() { return this.$_n(mul(this.$_m, [-1, 0, 0, 1, 0, 0])); } flipY() { return this.$_n(mul(this.$_m, [1, 0, 0, -1, 0, 0])); } skewX(a) { return this.$_n(mul(this.$_m, turn('skewX', [a]))); } skewY(a) { return this.$_n(mul(this.$_m, turn('skewY', [a]))); } }
  class SVGPoint { constructor(x = 0, y = 0) { this.x = x; this.y = y; } matrixTransform(m) { return new SVGPoint(m.a * this.x + m.c * this.y + m.e, m.b * this.x + m.d * this.y + m.f); } }
  const KINDS = ['unknown', 'matrix', 'translate', 'scale', 'rotate', 'skewX', 'skewY'];
  class SVGTransform {
    constructor(t = 1, v = [1, 0, 0, 1, 0, 0], up = null) { this.type = t; this.$_v = v; Object.defineProperty(this, '$up', { value: up, writable: true }); }
    get matrix() { const m = new SVGMatrix(turn(KINDS[this.type], this.$_v)); return m; } get angle() { return this.type > 3 ? this.$_v[0] || 0 : 0; } $_w(t, v) { this.type = t; this.$_v = v; this.$up && this.$up.$_w(); }
    setMatrix(m) { this.$_w(1, [m.a, m.b, m.c, m.d, m.e, m.f]); } setTranslate(x, y) { this.$_w(2, [x, y]); } setScale(x, y) { this.$_w(3, [x, y]); } setRotate(a, x, y) { this.$_w(4, [a, x, y]); } setSkewX(a) { this.$_w(5, [a]); } setSkewY(a) { this.$_w(6, [a]); } toString() { return `${KINDS[this.type]}(${this.$_v.join(' ')})`; }
  }
  class SVGTransformList {
    constructor(e) { Object.defineProperty(this, '$_e', { value: e }); this.$_r(); }
    $_r() { const s = N.attr(this.$_e.$kz, 'transform') || ''; if (s === this.$_s) return this; this.$_s = s; this.$_l = [...s.matchAll(/(\w+)\s*\(([^)]*)\)/g)].map((m) => new SVGTransform(Math.max(0, KINDS.indexOf(m[1])), nums(m[2]), this)); return this; }
    $_w() { this.$_s = this.$_l.join(' '); this.$_e.setAttribute('transform', this.$_s); } get numberOfItems() { return this.$_r().$_l.length; } get length() { return this.numberOfItems; }
    getItem(i) { const t = this.$_r().$_l[i]; if (!t) throw new DOMException('Sıra sınır dışında', 'IndexSizeError'); return t; } appendItem(t) { this.$_r().$_l.push(t); t.$up = this; this.$_w(); return t; } insertItemBefore(t, i) { this.$_r().$_l.splice(i, 0, t); t.$up = this; this.$_w(); return t; } replaceItem(t, i) { this.$_r().$_l[i] = t; t.$up = this; this.$_w(); return t; } removeItem(i) { const [t] = this.$_r().$_l.splice(i, 1); this.$_w(); return t; } clear() { this.$_l = []; this.$_w(); } initialize(t) { this.$_l = []; return this.appendItem(t); }
    createSVGTransformFromMatrix(m) { const t = new SVGTransform(); t.setMatrix(m); return t; } consolidate() { if (!this.$_r().$_l.length) return null; const t = this.createSVGTransformFromMatrix(new SVGMatrix(this.$_l.reduce((m, x) => mul(m, x.matrix.$_m), [1, 0, 0, 1, 0, 0]))); this.initialize(t); return t; } *[Symbol.iterator]() { yield* this.$_r().$_l; }
  }
  class SVGLength { constructor(e = null, k = '') { Object.defineProperties(this, { $_e: { value: e }, $_k: { value: k }, $_v: { value: 0, writable: true } }); } get value() { if (!this.$_e) return this.$_v; const s = N.attr(this.$_e.$kz, this.$_k), svg = /^(width|height)$/.test(this.$_k) && N.tag(this.$_e.$kz) === 'svg'; if (s === null || s.endsWith('%')) { const p = svg ? box(this.$_e) : box(this.$_e.ownerSVGElement || this.$_e), n = /^(height|y|cy|ry|y1|y2)$/.test(this.$_k) ? p[3] : p[2]; return s === null ? (svg ? n : 0) : n * parseFloat(s) / 100; } const v = parseFloat(s) || 0; return s.endsWith('em') ? v * 16 : v; } set value(v) { this.$_v = +v; if (this.$_e) this.$_e.setAttribute(this.$_k, v); } get valueInSpecifiedUnits() { return this.$_e ? parseFloat(N.attr(this.$_e.$kz, this.$_k)) || 0 : this.$_v; } get valueAsString() { return this.$_e ? N.attr(this.$_e.$kz, this.$_k) || '0' : String(this.$_v); } get unitType() { return 1; } newValueSpecifiedUnits(u, v) { this.value = v; } convertToSpecifiedUnits() {} }
  const lazy = (C, k, f) => def(C.prototype, k, function () { const v = f(this, k); Object.defineProperty(this, k, { value: v, configurable: true }); return v; });
  const twin = (v) => ({ baseVal: v, animVal: v });
  for (const k of ['x', 'y', 'width', 'height', 'cx', 'cy', 'r', 'rx', 'ry', 'x1', 'y1', 'x2', 'y2']) lazy(SVGElement, k, (e) => twin(new SVGLength(e, k)));
  lazy(SVGElement, 'transform', (e) => twin(new SVGTransformList(e)));
  def(SVGElement.prototype, 'className', function () { const e = this; return { get baseVal() { return e.getAttribute('class') || ''; }, set baseVal(v) { e.setAttribute('class', v); }, get animVal() { return e.getAttribute('class') || ''; }, toString() { return this.baseVal; } }; });
  def(SVGElement.prototype, 'href', function () { const e = this, v = () => N.attr(e.$kz, 'href') ?? N.attr(e.$kz, 'xlink:href') ?? ''; return { get baseVal() { return v(); }, set baseVal(x) { e.setAttribute('href', x); }, get animVal() { return v(); } }; });
  def(SVGElement.prototype, 'ownerSVGElement', function () { for (let p = this.parentNode; p instanceof SVGElement; p = p.parentNode) if (N.tag(p.$kz) === 'svg') return p; return null; }); def(SVGElement.prototype, 'viewportElement', function () { return this.ownerSVGElement; }); def(SVGElement.prototype, 'farthestViewportElement', function () { let r = null; for (let e = this.ownerSVGElement; e; e = e.ownerSVGElement) r = e; return r; }); def(SVGElement.prototype, 'nearestViewportElement', function () { return this.ownerSVGElement; });
  class SVGGraphicsElement extends SVGElement {
    getBBox() { const [x, y, width, height] = N.bbox(this.$kz); return Object.assign(new DOMRect(x, y, width, height)); }
    getCTM() { return new SVGMatrix(N.ctm(this.$kz, false)); } getScreenCTM() { if (dirty.size) settle(); return new SVGMatrix(N.ctm(this.$kz, true)); } getTransformToElement(e) { return e.getScreenCTM().inverse().multiply(this.getScreenCTM()); }
    focus(o) { HTMLElement.prototype.focus.call(this, o); } blur() { HTMLElement.prototype.blur.call(this); }
  }
  // Yol uzunluğu: eğriler küçük doğrulara bölünür
  const walk = (e) => { const d = N.attr(e.$kz, 'd') || ''; if (e.$len && e.$len.d === d) return e.$len; const p = new Path2D(d).$_p, l = [[0, 0, 0]]; let x = 0, y = 0, sx = 0, sy = 0, n = 0, i = 0; const go = (a, b) => { n += Math.hypot(a - x, b - y); x = a; y = b; l.push([n, x, y]); }; while (i < p.length) { const op = p[i++]; if (op === 0) { x = sx = p[i++]; y = sy = p[i++]; if (l.length === 1) l[0] = [0, x, y]; else l.push([n, x, y]); } else if (op === 1) go(p[i++], p[i++]); else if (op === 2) { const [a, b, c, f] = p.slice(i, i += 4), u = x, v = y; for (let t = 1; t <= 24; t++) { const k = t / 24, q = 1 - k; go(q * q * u + 2 * q * k * a + k * k * c, q * q * v + 2 * q * k * b + k * k * f); } } else if (op === 3) { const [a, b, c, f, g, h] = p.slice(i, i += 6), u = x, v = y; for (let t = 1; t <= 32; t++) { const k = t / 32, q = 1 - k; go(q * q * q * u + 3 * q * q * k * a + 3 * q * k * k * c + k * k * k * g, q * q * q * v + 3 * q * q * k * b + 3 * q * k * k * f + k * k * k * h); } } else if (op === 4) go(sx, sy); } const r = { d, l, n }; Object.defineProperty(e, '$len', { value: r, writable: true, configurable: true }); return r; };
  class SVGGeometryElement extends SVGGraphicsElement { getTotalLength() { return walk(this).n; } getPointAtLength(s) { const { l, n } = walk(this); s = Math.min(Math.max(+s || 0, 0), n); let a = 0, b = l.length - 1; while (a < b) { const m = a + b >> 1; if (l[m][0] < s) a = m + 1; else b = m; } const q = l[a], p = l[a - 1] || q, k = q[0] > p[0] ? (s - p[0]) / (q[0] - p[0]) : 0; return new SVGPoint(p[1] + (q[1] - p[1]) * k, p[2] + (q[2] - p[2]) * k); } isPointInFill() { return false; } isPointInStroke() { return false; } }
  class SVGTextContentElement extends SVGGraphicsElement { getComputedTextLength() { return N.length(this.$kz); } getNumberOfChars() { return this.textContent.length; } getSubStringLength(a, n) { const s = this.textContent.length; return s ? N.length(this.$kz) * Math.min(n, s) / s : 0; } }
  class SVGSVGElement extends SVGGraphicsElement {
    createSVGPoint() { return new SVGPoint(); } createSVGMatrix() { return new SVGMatrix(); } createSVGRect() { return new DOMRect(0, 0, 0, 0); } createSVGTransform() { return new SVGTransform(); } createSVGLength() { return new SVGLength(); } createSVGNumber() { return { value: 0 }; } createSVGTransformFromMatrix(m) { const t = new SVGTransform(); t.setMatrix(m); return t; }
    get viewBox() { const [x = 0, y = 0, width = 0, height = 0] = nums(this.getAttribute('viewBox') || ''); return twin({ x, y, width, height }); } get currentScale() { return 1; } get currentTranslate() { return new SVGPoint(); } getElementById(i) { return this.querySelector('#' + CSS.escape(i)); } suspendRedraw() { return 0; } unsuspendRedraw() {} unsuspendRedrawAll() {} forceRedraw() {} pauseAnimations() {} unpauseAnimations() {} getCurrentTime() { return N.now() / 1000; } setCurrentTime() {}
  }
  const vec = (n, B) => ({ [n]: class extends B {} })[n], SV = { SVGMatrix, SVGPoint, SVGTransform, SVGTransformList, SVGLength, SVGGraphicsElement, SVGGeometryElement, SVGTextContentElement, SVGSVGElement };
  for (const [t, n, B] of [['g', 'G', SVGGraphicsElement], ['defs', 'Defs', SVGGraphicsElement], ['use', 'Use', SVGGraphicsElement], ['image', 'Image', SVGGraphicsElement], ['switch', 'Switch', SVGGraphicsElement], ['foreignObject', 'ForeignObject', SVGGraphicsElement], ['path', 'Path', SVGGeometryElement], ['rect', 'Rect', SVGGeometryElement], ['circle', 'Circle', SVGGeometryElement], ['ellipse', 'Ellipse', SVGGeometryElement], ['line', 'Line', SVGGeometryElement], ['polyline', 'Polyline', SVGGeometryElement], ['polygon', 'Polygon', SVGGeometryElement], ['text', 'Text', SVGTextContentElement], ['tspan', 'TSpan', SVGTextContentElement], ['textPath', 'TextPath', SVGTextContentElement], ['symbol', 'Symbol', SVGElement], ['clipPath', 'ClipPath', SVGElement], ['mask', 'Mask', SVGElement], ['pattern', 'Pattern', SVGElement], ['marker', 'Marker', SVGElement], ['linearGradient', 'LinearGradient', SVGElement], ['radialGradient', 'RadialGradient', SVGElement], ['stop', 'Stop', SVGElement], ['filter', 'Filter', SVGElement]]) { const c = SV[`SVG${n}Element`] = vec(`SVG${n}Element`, B); SVGS[t] = c; SVGS[t.toLowerCase()] = c; }
  SVGS.svg = SVGSVGElement; give(SV);

  // ---- iletiler ----
  const soon = (f) => setTimeout(f, 0);
  const clone = (v) => {
    const seen = new Map();
    const go = (x) => {
      if (typeof x === 'symbol' || typeof x === 'function') throw new DOMException('Kopyalanamaz', 'DataCloneError'); if (typeof x !== 'object' || x === null) return x; if (seen.has(x)) return seen.get(x);
      const keep = (y) => { seen.set(x, y); return y; };
      if (x instanceof Date) return keep(new Date(+x)); if (x instanceof RegExp) return keep(new RegExp(x.source, x.flags)); if (x instanceof ArrayBuffer) return keep(x.slice(0)); if (ArrayBuffer.isView(x)) return keep(x instanceof DataView ? new DataView(go(x.buffer), x.byteOffset, x.byteLength) : x.slice()); if (x instanceof Blob || x instanceof MessagePort) return keep(x); if (x instanceof ImageData) return keep(new ImageData(x.data.slice(), x.width, x.height));
      if (x instanceof Map) { const m = keep(new Map()); for (const [k, y] of x) m.set(go(k), go(y)); return m; } if (x instanceof Set) { const m = keep(new Set()); for (const y of x) m.add(go(y)); return m; } if (x instanceof Error) { const e = keep(new (G[x.name] || Error)(x.message)); e.stack = x.stack; return e; }
      if (x instanceof Number || x instanceof String || x instanceof Boolean) return keep(Object(x.valueOf())); if (x instanceof Node || x instanceof Promise || x instanceof WeakMap) throw new DOMException('Kopyalanamaz', 'DataCloneError');
      const o = keep(Array.isArray(x) ? new Array(x.length) : {}); for (const k of Object.keys(x)) o[k] = go(x[k]); return o;
    };
    return go(v);
  };
  class MessagePort extends EventTarget {
    constructor() { super(); Object.defineProperties(this, { $_o: { value: null, writable: true }, $_q: { value: [], writable: true }, $go: { value: false, writable: true }, $_f: { value: null, writable: true } }); }
    postMessage(d, t) { const o = this.$_o; if (!o) return; const ports = (Array.isArray(t) ? t : t?.transfer || []).filter((x) => x instanceof MessagePort), v = clone(d); const f = () => dispatch(o, new MessageEvent('message', { data: v, ports })); if (o.$go) soon(f); else o.$_q.push(f); }
    start() { if (this.$go) return; this.$go = true; for (const f of this.$_q.splice(0)) soon(f); } close() { if (this.$_o) this.$_o.$_o = null; this.$_o = null; } get onmessage() { return this.$_f; } set onmessage(f) { this.$_f = f; this.start(); }
  }
  class MessageChannel { constructor() { this.port1 = new MessagePort(); this.port2 = new MessagePort(); this.port1.$_o = this.port2; this.port2.$_o = this.port1; } }
  const radio = new Map();
  class BroadcastChannel extends EventTarget { constructor(n) { super(); this.name = String(n); this.onmessage = null; radio.set(this.name, [...(radio.get(this.name) || []), this]); } postMessage(d) { const v = clone(d); for (const c of radio.get(this.name) || []) if (c !== this) soon(() => dispatch(c, new MessageEvent('message', { data: v, origin: location.origin }))); } close() { radio.set(this.name, (radio.get(this.name) || []).filter((c) => c !== this)); } }
  give({ MessagePort, MessageChannel, BroadcastChannel, structuredClone: (v) => clone(v) });

  // ---- ses (Web Audio): düğümler Rust'ta; buradakiler yalnızca numara taşır ----
  const lost = new FinalizationRegistry((i) => N.au('free', i)), dropped = new FinalizationRegistry((i) => N.au('drop', i)), live = new Map(), hears = new Map(); let hearNo = 0;
  const fin = (v, w = 'Değer') => { v = +v; if (!isFinite(v)) throw new TypeError(`${w} sonlu bir sayı olmalı`); return v; }, when = (t) => { if ((t = fin(t, 'Zaman')) < 0) throw new RangeError('Zaman eksi olamaz'); return t; };
  const f32 = (a) => new Float32Array(a);
  class AudioParam {
    constructor(k, i, n) { if (k !== KEY) throw new TypeError('Illegal constructor'); Object.defineProperties(this, { $_n: { value: i }, $_k: { value: n } }); this.automationRate = 'a-rate'; }
    $_p(op, v, t, x) { N.au('param', this.$_n, this.$_k, op, v, t, x); return this; } $_r(i) { return N.au('param', this.$_n, this.$_k, 'range')[i]; }
    get value() { return N.au('param', this.$_n, this.$_k, 'get'); } set value(v) { this.$_p('set', fin(v)); } get defaultValue() { return this.$_r(0); } get minValue() { return this.$_r(1); } get maxValue() { return this.$_r(2); }
    setValueAtTime(v, t) { return this.$_p('at', fin(v), when(t)); } linearRampToValueAtTime(v, t) { return this.$_p('line', fin(v), when(t)); } exponentialRampToValueAtTime(v, t) { return this.$_p('exp', fin(v), when(t)); } setTargetAtTime(v, t, c) { return this.$_p('near', fin(v), when(t), when(c)); } setValueCurveAtTime(l, t, d) { return this.$_p('curve', f32(l), when(t), when(d)); } cancelScheduledValues(t) { return this.$_p('drop', 0, when(t)); } cancelAndHoldAtTime(t) { return this.$_p('hold', 0, when(t)); }
  }
  class AudioNode extends EventTarget {
    constructor(c, kind, i, n = 1, m = 1, v) { super(); if (!(c instanceof BaseAudioContext)) throw new TypeError('Ses bağlamı bekleniyordu'); Object.defineProperties(this, { context: { value: c, enumerable: true }, $_n: { value: i ?? N.au('make', c.$_n, kind, v) }, $to: { value: new Set() } }); this.numberOfInputs = n; this.numberOfOutputs = m; this.channelCount = 2; this.channelCountMode = 'max'; this.channelInterpretation = 'speakers'; if (i === undefined) lost.register(this, this.$_n); }
    $ps(...l) { for (const k of l) Object.defineProperty(this, k, { value: new AudioParam(KEY, this.$_n, k), enumerable: true }); } $_o(o, ...l) { if (o) for (const k of l) if (o[k] !== undefined) { if (this[k] instanceof AudioParam) this[k].value = o[k]; else this[k] = o[k]; } }
    connect(d, o = 0, i = 0) { if (d instanceof AudioParam) { N.au('wire', this.$_n, d.$_n, d.$_k, o, 0); return; } if (!(d instanceof AudioNode)) throw new TypeError('Ses düğümü bekleniyordu'); N.au('wire', this.$_n, d.$_n, '', o, i); this.$to.add(d); return d; }
    disconnect(d) { if (d instanceof AudioParam) N.au('cut', this.$_n, d.$_n, d.$_k); else if (d instanceof AudioNode) { N.au('cut', this.$_n, d.$_n, ''); this.$to.delete(d); } else { N.au('cut', this.$_n); this.$to.clear(); } }
  }
  class AudioBuffer {
    constructor(o, i) { if (i === undefined) { const { numberOfChannels: n = 1, length: l, sampleRate: r } = o || {}; if (!(n > 0 && n <= 32 && l > 0 && l < 2e8 && r >= 3000 && r <= 384000)) throw new DOMException('Ses parçası ölçüsü geçersiz', 'NotSupportedError'); o = [-1, n, l | 0, r]; } const [b, n, l, r] = i || o; Object.defineProperties(this, { $_b: { value: b, writable: true }, $_c: { value: new Array(n) } }); this.numberOfChannels = n; this.length = l; this.sampleRate = r; this.duration = l / r; if (b >= 0) dropped.register(this, b, this); }
    getChannelData(i) { if (!(i >= 0 && i < this.numberOfChannels)) throw new DOMException('Kanal yok', 'IndexSizeError'); return this.$_c[i] ||= this.$_b >= 0 ? f32(N.au('data', this.$_b, i)) : f32(this.length); }
    copyFromChannel(d, c, s = 0) { const a = this.getChannelData(c).subarray(s, s + d.length); d.set(a); } copyToChannel(d, c, s = 0) { this.getChannelData(c).set(d.subarray(0, Math.max(0, this.length - s)), s); }
    // Betiğin değiştirebileceği kanallar varsa ses parçası yeniden gönderilir
    get $id() { if (!this.$_c.some(Boolean) && this.$_b >= 0) return this.$_b; for (let i = 0; i < this.numberOfChannels; i++) this.getChannelData(i); if (this.$_b >= 0) { dropped.unregister(this); N.au('drop', this.$_b); } this.$_b = N.au('clip', this.sampleRate, ...this.$_c); dropped.register(this, this.$_b, this); return this.$_b; }
  }
  class AudioScheduledSourceNode extends AudioNode {
    constructor(c, kind, o) { super(c, kind, undefined, 0); this.onended = null; } start(t = 0, a, d) { if (this.$on) throw new DOMException('Kaynak ikinci kez başlatılamaz', 'InvalidStateError'); this.$go && this.$go(); Object.defineProperty(this, '$on', { value: true }); live.set(this.$_n, this); N.au('start', this.$_n, when(t), a === undefined ? 0 : when(a), d === undefined ? undefined : when(d)); }
    stop(t = 0) { if (!this.$on) throw new DOMException('Kaynak başlatılmadı', 'InvalidStateError'); if (live.has(this.$_n)) N.au('stop', this.$_n, when(t)); }
  }
  class AudioBufferSourceNode extends AudioScheduledSourceNode {
    constructor(c, o) { super(c, 'clip'); this.$ps('playbackRate', 'detune'); Object.defineProperties(this, { $_v: { value: { buffer: null, loop: false, loopStart: 0, loopEnd: 0 } } }); this.$_o(o, 'buffer', 'loop', 'loopStart', 'loopEnd', 'playbackRate', 'detune'); }
    get buffer() { return this.$_v.buffer; } set buffer(b) { this.$_v.buffer = b; if (this.$on || !b) N.au('set', this.$_n, 'buffer', b ? b.$id : -1); } $go() { if (this.$_v.buffer) N.au('set', this.$_n, 'buffer', this.$_v.buffer.$id); }
  }
  for (const k of ['loop', 'loopStart', 'loopEnd']) Object.defineProperty(AudioBufferSourceNode.prototype, k, { get() { return this.$_v[k]; }, set(v) { this.$_v[k] = v; N.au('set', this.$_n, k, +v); }, configurable: true, enumerable: true });
  class PeriodicWave { constructor(c, o = {}) { const n = Math.max(o.real?.length || 0, o.imag?.length || 0, 2); this.$_w = [f32(o.real || n), f32(o.imag || n), !!o.disableNormalization]; } }
  class OscillatorNode extends AudioScheduledSourceNode { constructor(c, o) { super(c, 'osc'); this.$ps('frequency', 'detune'); Object.defineProperty(this, '$_t', { value: 'sine', writable: true }); if (o?.periodicWave) this.setPeriodicWave(o.periodicWave); this.$_o(o, 'type', 'frequency', 'detune'); } get type() { return this.$_t; } set type(t) { if (['sine', 'square', 'sawtooth', 'triangle'].includes(t)) { this.$_t = t; N.au('set', this.$_n, 'type', t); } } setPeriodicWave(w) { this.$_t = 'custom'; N.au('set', this.$_n, 'wave', ...w.$_w); } }
  class ConstantSourceNode extends AudioScheduledSourceNode { constructor(c, o) { super(c, 'const'); this.$ps('offset'); this.$_o(o, 'offset'); } }
  class GainNode extends AudioNode { constructor(c, o) { super(c, 'gain'); this.$ps('gain'); this.$_o(o, 'gain'); } }
  class BiquadFilterNode extends AudioNode { constructor(c, o) { super(c, 'filter'); this.$ps('frequency', 'detune', 'Q', 'gain'); Object.defineProperty(this, '$_t', { value: 'lowpass', writable: true }); this.$_o(o, 'type', 'frequency', 'detune', 'Q', 'gain'); } get type() { return this.$_t; } set type(t) { this.$_t = String(t); N.au('set', this.$_n, 'type', this.$_t); } getFrequencyResponse() {} }
  class DelayNode extends AudioNode { constructor(c, o) { super(c, 'delay', undefined, 1, 1, o?.maxDelayTime); this.$ps('delayTime'); this.$_o(o, 'delayTime'); } }
  class DynamicsCompressorNode extends AudioNode { constructor(c, o) { super(c, 'press'); this.$ps('threshold', 'knee', 'ratio', 'attack', 'release'); this.reduction = 0; this.$_o(o, 'threshold', 'knee', 'ratio', 'attack', 'release'); } }
  class ConvolverNode extends AudioNode { constructor(c, o) { super(c, 'room'); Object.defineProperties(this, { $_v: { value: null, writable: true }, $_z: { value: true, writable: true } }); if (o?.disableNormalization) this.normalize = false; this.$_o(o, 'buffer'); } get buffer() { return this.$_v; } set buffer(b) { this.$_v = b; N.au('set', this.$_n, 'buffer', b ? b.$id : -1); } get normalize() { return this.$_z; } set normalize(v) { this.$_z = !!v; N.au('set', this.$_n, 'normalize', +this.$_z); } }
  class StereoPannerNode extends AudioNode { constructor(c, o) { super(c, 'pan'); this.$ps('pan'); this.$_o(o, 'pan'); } }
  class PannerNode extends AudioNode { constructor(c, o) { super(c, 'place'); this.$ps('positionX', 'positionY', 'positionZ', 'orientationX', 'orientationY', 'orientationZ'); Object.assign(this, { panningModel: 'equalpower', distanceModel: 'inverse', refDistance: 1, maxDistance: 10000, rolloffFactor: 1, coneInnerAngle: 360, coneOuterAngle: 360, coneOuterGain: 0 }); this.$_o(o, 'positionX', 'positionY', 'positionZ'); } setPosition(x, y, z) { this.positionX.value = x; this.positionY.value = y; this.positionZ.value = z; } setOrientation(x, y, z) { this.orientationX.value = x; this.orientationY.value = y; this.orientationZ.value = z; } }
  class ChannelSplitterNode extends AudioNode { constructor(c, o) { const n = o?.numberOfOutputs || 6; super(c, 'split', undefined, 1, n, n); } } class ChannelMergerNode extends AudioNode { constructor(c, o) { const n = o?.numberOfInputs || 6; super(c, 'join', undefined, n, 1, n); } }
  class WaveShaperNode extends AudioNode { constructor(c, o) { super(c, 'shape'); Object.defineProperty(this, '$_v', { value: null, writable: true }); this.oversample = 'none'; this.$_o(o, 'curve'); } get curve() { return this.$_v; } set curve(v) { this.$_v = v; if (v) N.au('set', this.$_n, 'curve', f32(v)); } }
  class AnalyserNode extends AudioNode {
    constructor(c, o) { super(c, 'look'); Object.defineProperties(this, { $_f: { value: 2048, writable: true }, $_s: { value: 0.8, writable: true } }); this.minDecibels = -100; this.maxDecibels = -30; this.$_o(o, 'fftSize', 'smoothingTimeConstant'); }
    get fftSize() { return this.$_f; } set fftSize(v) { if (v < 32 || v > 32768 || v & (v - 1)) throw new DOMException('fftSize geçersiz', 'IndexSizeError'); this.$_f = v; N.au('set', this.$_n, 'fftSize', v); } get frequencyBinCount() { return this.$_f / 2; } get smoothingTimeConstant() { return this.$_s; } set smoothingTimeConstant(v) { this.$_s = +v; N.au('set', this.$_n, 'smoothing', this.$_s); }
    getByteFrequencyData(a) { a.set(new Uint8Array(N.au('look', this.$_n, 'bf')).subarray(0, a.length)); } getByteTimeDomainData(a) { a.set(new Uint8Array(N.au('look', this.$_n, 'bt')).subarray(0, a.length)); } getFloatFrequencyData(a) { a.set(f32(N.au('look', this.$_n, 'ff')).subarray(0, a.length)); } getFloatTimeDomainData(a) { a.set(f32(N.au('look', this.$_n, 'ft')).subarray(0, a.length)); }
  }
  class AudioDestinationNode extends AudioNode { constructor(c, i) { super(c, '', i, 1, 0); this.maxChannelCount = 2; } }
  class AudioListener { constructor() { for (const k of ['positionX', 'positionY', 'positionZ', 'forwardX', 'forwardY', 'forwardZ', 'upX', 'upY', 'upZ']) this[k] = { value: 0, setValueAtTime() { return this; }, linearRampToValueAtTime() { return this; }, setTargetAtTime() { return this; }, cancelScheduledValues() { return this; } }; } setPosition() {} setOrientation() {} }
  const desks = new Set();
  class BaseAudioContext extends EventTarget {
    constructor() { super(); const [n, rate, out] = N.au('open'); Object.defineProperties(this, { $_n: { value: n }, $_s: { value: 'suspended', writable: true }, $want: { value: true, writable: true }, $_w: { value: [], writable: true }, $out: { value: out } }); this.sampleRate = rate; this.destination = new AudioDestinationNode(this, out); this.listener = new AudioListener(); this.onstatechange = null; desks.add(this); }
    get currentTime() { return this.$_s === 'closed' ? this.$_t : N.au('time', this.$_n); } get state() { return this.$_s; } $to(s) { if (this.$_s === s) return; this.$_s = s; soon(() => dispatch(this, new Event('statechange'))); }
    createGain() { return new GainNode(this); } createBufferSource() { return new AudioBufferSourceNode(this); } createOscillator() { return new OscillatorNode(this); } createConstantSource() { return new ConstantSourceNode(this); } createBiquadFilter() { return new BiquadFilterNode(this); } createDelay(maxDelayTime = 1) { return new DelayNode(this, { maxDelayTime }); } createDynamicsCompressor() { return new DynamicsCompressorNode(this); } createConvolver() { return new ConvolverNode(this); } createStereoPanner() { return new StereoPannerNode(this); } createPanner() { return new PannerNode(this); } createAnalyser() { return new AnalyserNode(this); } createWaveShaper() { return new WaveShaperNode(this); } createChannelSplitter(n) { return new ChannelSplitterNode(this, { numberOfOutputs: n }); } createChannelMerger(n) { return new ChannelMergerNode(this, { numberOfInputs: n }); } createPeriodicWave(real, imag, o) { return new PeriodicWave(this, { ...o, real, imag }); }
    createBuffer(n, l, r) { return new AudioBuffer({ numberOfChannels: n, length: l, sampleRate: r }); }
    decodeAudioData(b, ok, no) { const p = new Promise((y, n) => { if (!(b instanceof ArrayBuffer)) throw new TypeError('ArrayBuffer bekleniyordu'); hears.set(++hearNo, (l) => (l ? y(new AudioBuffer(null, l)) : n(new DOMException('Ses çözülemedi', 'EncodingError')))); N.au('read', hearNo, this.sampleRate, b); }); if (ok || no) p.then(ok, no || (() => {})); return p; }
  }
  class AudioContext extends BaseAudioContext {
    constructor() { super(); this.baseLatency = 0.01; this.outputLatency = 0.02; this.$run(); }
    // Kullanıcı sayfaya dokunana kadar ses başlamaz; resume() sözü o zamana kadar bekler
    $run() { if (this.$_s !== 'suspended' || !this.$want || !N.au('run', this.$_n)) return false; this.$to('running'); for (const f of this.$_w.splice(0)) f(); return true; }
    resume() { if (this.$_s === 'closed') return Promise.reject(new DOMException('Ses bağlamı kapalı', 'InvalidStateError')); this.$want = true; if (this.$_s === 'running' || this.$run()) return Promise.resolve(); return new Promise((ok) => this.$_w.push(ok)); }
    suspend() { this.$want = false; if (this.$_s === 'running') { N.au('hush', this.$_n); this.$to('suspended'); } return Promise.resolve(); } close() { Object.defineProperty(this, '$_t', { value: this.currentTime }); N.au('close', this.$_n); desks.delete(this); this.$to('closed'); return Promise.resolve(); } getOutputTimestamp() { return { contextTime: this.currentTime, performanceTime: N.now() }; }
  }
  const wake = () => { for (const c of desks) c.$run && c.$run(); };
  give({ AudioContext, webkitAudioContext: AudioContext, BaseAudioContext, AudioNode, AudioParam, AudioBuffer, AudioScheduledSourceNode, AudioBufferSourceNode, OscillatorNode, ConstantSourceNode, GainNode, BiquadFilterNode, DelayNode, DynamicsCompressorNode, ConvolverNode, StereoPannerNode, PannerNode, ChannelSplitterNode, ChannelMergerNode, WaveShaperNode, AnalyserNode, AudioDestinationNode, AudioListener, PeriodicWave });

  // ---- küçük eksikler ----
  refl(simple.HTMLSourceElement, { src: ['src', 'u'], srcset: '', sizes: '', type: '', media: '' });
  refl(HTMLElement, { autofocus: ['autofocus', 'b'], nonce: '', enterKeyHint: '', inputMode: '' });
  for (const k of 'Label Hidden Expanded Selected Checked Pressed Disabled Live Modal Current Busy Atomic Level Orientation Description RoleDescription HasPopup Invalid Required ReadOnly Placeholder KeyShortcuts ValueNow ValueMin ValueMax ValueText PosInSet SetSize MultiLine MultiSelectable AutoComplete Sort ColCount ColIndex RowCount RowIndex'.split(' ')) { const a = 'aria-' + k.toLowerCase(); def(Element.prototype, 'aria' + k, function () { return this.getAttribute(a); }, function (v) { v === null || v === undefined ? this.removeAttribute(a) : this.setAttribute(a, v); }); }
  const looks = (e) => getComputedStyle(e), edge0 = (e, k) => parseFloat(looks(e)['border-' + k + '-width'] || looks(e).getPropertyValue('border-' + k + '-width')) || 0;
  tell(Element.prototype, {
    checkVisibility(o = {}) { if (!N.rect(this.$kz)) return false; if ((o.visibilityProperty || o.checkVisibilityCSS) && looks(this).visibility !== 'visible') return false; if (o.opacityProperty || o.checkOpacity) for (let p = this; p; p = p.parentElement) if (looks(p).opacity === '0') return false; return true; },
    scrollIntoViewIfNeeded() { this.scrollIntoView({ block: 'nearest' }); },
  });
  tell(HTMLElement.prototype, {
    get offsetParent() { if (this === document.body || !N.rect(this.$kz)) return null; const p0 = looks(this).position; if (p0 === 'fixed') return null; for (let p = this.parentElement; p; p = p.parentElement) if (p === document.body || looks(p).position !== 'static' || p0 === 'static' && /^(TD|TH|TABLE)$/.test(p.tagName)) return p; return null; },
    get offsetTop() { const p = this.offsetParent; return Math.round(box(this)[1] - (p && p !== document.body ? box(p)[1] + edge0(p, 'top') : 0)); }, get offsetLeft() { const p = this.offsetParent; return Math.round(box(this)[0] - (p && p !== document.body ? box(p)[0] + edge0(p, 'left') : 0)); },
  });
  Object.assign(navigator, {
    connection: Object.assign(new EventTarget(), { effectiveType: '4g', downlink: 10, rtt: 50, saveData: false, onchange: null }), deviceMemory: 4, getGamepads: () => [], userActivation: { get hasBeenActive() { return acted > 0; }, get isActive() { return N.now() - acted < 5000; } },
    storage: { estimate: () => Promise.resolve({ quota: 5e7, usage: 0 }), persisted: () => Promise.resolve(false), persist: () => Promise.resolve(false) }, locks: { request: (n, o, f) => Promise.resolve((f || o)({ name: n, mode: 'exclusive' })), query: () => Promise.resolve({ held: [], pending: [] }) },
  });
  tell(Document.prototype, { get pictureInPictureEnabled() { return false; }, get pictureInPictureElement() { return null; }, exitPictureInPicture() { return Promise.reject(new DOMException('Küçük pencere yok', 'InvalidStateError')); }, get lastModified() { return new Date().toLocaleString('en-US'); }, get prerendering() { return false; }, get wasDiscarded() { return false; }, hasStorageAccess: () => Promise.resolve(true), requestStorageAccess: () => Promise.resolve() });
  const screenBox = Object.create(EventTarget.prototype, { width: { get: () => innerWidth }, height: { get: () => innerHeight }, scale: { value: 1 }, offsetLeft: { value: 0 }, offsetTop: { value: 0 }, pageLeft: { get: () => scrollX }, pageTop: { get: () => scrollY }, onresize: { value: null, writable: true }, onscroll: { value: null, writable: true } });
  give({
    visualViewport: screenBox, crossOriginIsolated: false, MediaStream: class MediaStream extends EventTarget {}, Selection: class Selection {},
    scheduler: { postTask: (f, o = {}) => new Promise((ok, no) => { if (o.signal && o.signal.aborted) return no(o.signal.reason); setTimeout(() => { try { ok(f()); } catch (e) { no(e); } }, o.delay || 0); }), yield: () => new Promise((ok) => setTimeout(ok, 0)) },
    PageTransitionEvent: evc('PageTransitionEvent', Event, { persisted: false }), MediaQueryListEvent: evc('MediaQueryListEvent', Event, { media: '', matches: false }), BeforeUnloadEvent: evc('BeforeUnloadEvent', Event, {}), SecurityPolicyViolationEvent: evc('SecurityPolicyViolationEvent', Event, {}),
  });

  // ---- süre ölçümü ----
  const marks = [], at = (x, d) => (typeof x === 'number' ? x : x === undefined ? d : marks.findLast((m) => m.name === String(x))?.startTime ?? Math.max(0, (performance.timing[x] || 0) - performance.timeOrigin));
  class PerformanceEntry { constructor(n, t, s, d) { this.name = String(n); this.entryType = t; this.startTime = s; this.duration = d; } toJSON() { return { ...this }; } }
  class PerformanceMark extends PerformanceEntry { constructor(n, o = {}) { super(n, 'mark', o.startTime ?? N.now(), 0); this.detail = o.detail ?? null; } }
  class PerformanceMeasure extends PerformanceEntry { constructor(n, s, d, v = null) { super(n, 'measure', s, d); this.detail = v; } }
  const noted = (e) => { marks.push(e); if (marks.length > 2000) marks.splice(0, 1000); return e; }, wipe = (t, n) => { for (let i = marks.length; i--;) if (marks[i].entryType === t && (n === undefined || marks[i].name === String(n))) marks.splice(i, 1); };
  const sorted = (f) => marks.filter(f).sort((a, b) => a.startTime - b.startTime);
  Object.assign(performance, {
    mark: (n, o) => noted(new PerformanceMark(n, o || {})), clearMarks: (n) => wipe('mark', n), clearMeasures: (n) => wipe('measure', n),
    measure(n, a, b) { const o = a && typeof a === 'object' ? a : { start: a, end: b }, d = o.duration, e = o.end === undefined && d !== undefined ? at(o.start, 0) + d : at(o.end, N.now()), s = o.start === undefined && d !== undefined ? e - d : at(o.start, 0); return noted(new PerformanceMeasure(n, s, e - s, o.detail)); },
    getEntries: () => sorted(() => true), getEntriesByType: (t) => sorted((e) => e.entryType === t), getEntriesByName: (n, t) => sorted((e) => e.name === String(n) && (t === undefined || e.entryType === t)),
    clearResourceTimings() {}, setResourceTimingBufferSize() {}, toJSON() { return { timeOrigin: this.timeOrigin }; },
  });

  // Yakalanmayan hatalar ve karşılanmayan sözler pencereye bildirilir. Dinleyicinin kendi hatası yeniden bildirilmez
  let hurt = false;
  mishap = (e) => {
    if (hurt) return; hurt = true;
    const m = /(?:\(|at )(\S+?):(\d+):(\d+)\)?$/m.exec(e && e.stack || '') || ['', '', 0, 0];
    try { dispatch(G, new ErrorEvent('error', { cancelable: true, message: 'Uncaught ' + (e instanceof Error ? `${e.name}: ${e.message}` : e), filename: m[1], lineno: +m[2], colno: +m[3], error: e })); } finally { hurt = false; }
  };
  Object.defineProperty(G, '$kizilHata', { value: report });
  Object.defineProperty(G, '$kizilSoz', { value: (promise, reason) => { dispatch(G, new PromiseRejectionEvent('unhandledrejection', { cancelable: true, promise, reason })); } });

  // PhET: simülasyon açılamazsa ya da durmadan hata verirse sayfa öbür motorda yeniden açılır
  if (location.host === 'phet.colorado.edu' && /^\/sims\/html\//.test(location.pathname)) {
    let bad = 0, was = 0, sec = 0; for (const k of ['error', 'unhandledrejection']) addEventListener(k, () => { bad++; });
    const up = () => { try { const s = G.phet.joist.sim; return !!s && (!s.isConstructionCompleteProperty || s.isConstructionCompleteProperty.value) && !document.getElementById('progressBarForeground'); } catch { return false; } };
    // Geliştirici günlüğü: açılış ekranında kalan simülasyon neyi bekliyor?
    const pics = [], waits = new Map(); let stuck = () => {};
    if (N.noisy()) {
      const src = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src'), late = G.setTimeout; let no = 0;
      def(HTMLImageElement.prototype, 'src', src.get, function (v) { if (pics.length < 4000) pics.push([this, String(v).slice(0, 40), String(v).length, N.now()]); src.set.call(this, v); });
      G.setTimeout = (f, t, ...a) => { const k = ++no; waits.set(k, [t, f]); if (waits.size > 500) waits.delete(waits.keys().next().value); return late(typeof f === 'function' ? (...x) => { waits.delete(k); return f(...x); } : f, t, ...a); };
      const cut = (f, n = 260) => String(f).replace(/\s+/g, ' ').slice(0, n), safe = (f) => { try { return f(); } catch (e) { return String(e); } };
      stuck = () => {
        N.log('takılan simülasyon: phet ' + safe(() => Object.keys(G.phet).join(' ')) + ' | joist ' + safe(() => Object.keys(G.phet.joist).join(' ')) + ' | splash ' + typeof G.phetSplashScreenDownloadComplete + ' | gövde ' + safe(() => [...document.body.children].map((e) => e.tagName + '#' + e.id).join(' ')));
        N.log('takılan resimler: ' + pics.length + ', bitmeyen ' + pics.filter((p) => !p[0].complete || !p[0].naturalWidth).slice(0, 6).map((p) => `${p[1]} ${p[2]} ${p[0].complete} ${p[0].naturalWidth} ${Math.round(p[3])} ${cut(p[0].onload, 120)}`).join(' | ') + ' son: ' + pics.slice(-3).map((p) => `${p[1]} ${p[2]} ${p[0].complete} ${p[0].naturalWidth} ${Math.round(p[3])} ${cut(p[0].onload, 120)}`).join(' | '));
        N.log('takılan beklemeler: ' + [...waits.values()].slice(-4).map(([t, f]) => t + ' ' + cut(f)).join(' | '));
        for (const e of document.scripts) { const t = e.textContent; for (const k of ['phetSplashScreenDownloadComplete', '.launch(', 'WebGLRenderer(']) for (let i = t.indexOf(k), n = 0; i >= 0 && n < 3; i = t.indexOf(k, i + 1), n++) N.log(`takılan kod ${k}: ` + cut(t.slice(Math.max(0, i - 350), i + 350), 700)); }
      };
    }
    const look = setInterval(() => {
      if (document.hidden || document.readyState !== 'complete') return; const n = bad - was; was = bad; sec++;
      if (sec === 15 && !up() && N.noisy()) stuck();
      if (up() ? n < 20 : sec < (bad ? 8 : 45)) return; clearInterval(look); N.need(up() ? 'Simülasyon hata verdi' : 'Simülasyon açılamadı', 1);
    }, 1000);
  }

  // YouTube: video başlamıyorsa ya da ortasında takılıp kalıyorsa sayfa öbür motorda aynı saniyeden açılır
  if (/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) {
    let still = 0, was = -1;
    const look = setInterval(() => {
      // Ana sayfadaki önizlemeler de oynatıcıdır; yalnızca açılan videonunki izlenir
      const path = location.pathname, box = /^\/(watch|shorts\/|live\/|embed\/)/.test(path) ? document.getElementById(path.startsWith('/shorts/') ? 'shorts-player' : 'movie_player') : null, v = box && box.querySelector('video');
      if (document.hidden || !box) { still = 0; return; }
      let says = ''; try { says = box.getPlayerResponse().playabilityStatus.status; } catch {}
      const t = v ? v.currentTime : -1, stuck = says === 'LOGIN_REQUIRED' || !/ERROR|UNPLAYABLE/.test(says) && v && (v.error || !v.paused && !v.ended && v.readyState < 3 && t === was);
      was = t; still = stuck ? still + 1 : 0;
      if (still < (says === 'LOGIN_REQUIRED' || v && v.error ? 3 : 12)) return;
      clearInterval(look);
      if (t > 5 && path === '/watch') try { const u = new URL(location.href); u.searchParams.set('t', Math.floor(t) + 's'); history.replaceState(history.state, '', u.href); } catch {}
      N.need('Video KızılFire\'da oynatılamadı', 1);
    }, 1000);
  }

  more = (op, a, b, c, d) => {
    if (mediaGate(op, a, b, c, d)) return;
    if (op === 'frame') return void frame(a);
    if (op === 'keep') { const e = wrap(a); return void (e && keepFile(e)); }
    if (op === 'ptr') { if (b[0] === 1 || b[0] === 2) { acted = N.now(); if (desks.size) wake(); } return ptr(a, b); }
    if (op === 'key' && desks.size) wake();
    if (op === 'press') {
      acted = N.now();
      const [key, code, num, m, repeat, location] = b, e = document.$_a && document.$_a.isConnected ? document.$_a : document.body; if (a !== 'keyup' && desks.size) wake();
      const c = a === 'keypress' ? (key === 'Enter' ? 13 : key.charCodeAt(0)) : 0;
      const ok = !e || fire(e, KeyboardEvent, a, { bubbles: true, cancelable: true, composed: true, view: G, key, code, keyCode: c || num, which: c || num, charCode: c, repeat, location, ctrlKey: !!(m & 1), shiftKey: !!(m & 2), altKey: !!(m & 4), metaKey: !!(m & 8) });
      if (ok && a === 'keydown' && key === 'Escape') escape(); return ok;
    }
    if (op === 'heard') { const f = hears.get(a); hears.delete(a); return void (f && f(b)); }
    if (op === 'hushed') { const s = live.get(a); live.delete(a); if (s) dispatch(s, new Event('ended')); return; }
    if (op === 'mouse' && c.length === 1) { const e = wrap(a); if (!e) return true; const o = { ...last, button: 0, buttons: 0, detail: count.n, which: 1 }; outside(e, o); const ok = fire(e, PointerEvent, 'click', o); if (ok) does(e); if (count.n === 2) fire(e, MouseEvent, 'dblclick', o); return ok; }
    return SKIP;
  };
