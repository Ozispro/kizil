/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
  // +Fire: sitelerin her tarayıcıda bulacağını varsaydığı öteki nesneler. medya.js'den sonra, adlar.js'den önce gelir
  // ve onlardaki her şeyi görür. Yapamadığımız iş sessizce olmuş gibi gösterilmez: isteyen sayfaya "izin yok" denir.
  const refuse = (m, n = 'NotAllowedError') => Promise.reject(new DOMException(m, n));

  // ---- öğelerin öznitelikleri: "Ad özellik[:tür[:öznitelik]] …" (türler refl'dekiler) ----
  const mirror = (all, find) => { for (const p of all.split('|')) { const [n, ...l] = p.trim().split(/\s+/), C = find(n); for (const x of l) { const [k, t = 's', a = k.toLowerCase()] = x.split(':'); if (C && !(k in C.prototype)) refl(C, { [k]: [a, t] }); } } };
  mirror(`HTMLElement spellcheck autocapitalize|HTMLAnchorElement hreflang ping referrerPolicy name charset coords rev shape|HTMLAreaElement href:u alt coords shape target download ping rel referrerPolicy|HTMLLinkElement disabled:b hreflang referrerPolicy sizes fetchPriority imageSrcset imageSizes integrity charset rev target
    |HTMLImageElement isMap:b fetchPriority name align hspace:n vspace:n longDesc:u border|HTMLScriptElement referrerPolicy fetchPriority event htmlFor:s:for|HTMLStyleElement disabled:b|HTMLInputElement formAction:u formEnctype formMethod formNoValidate:b formTarget height:n width:n minLength:n dirName align useMap
    |HTMLTextAreaElement minLength:n wrap dirName|HTMLSelectElement size:n|HTMLButtonElement formAction:u formEnctype formMethod formNoValidate:b formTarget|HTMLFormElement acceptCharset:s:accept-charset autocomplete encoding:s:enctype rel|HTMLLIElement value:n type|HTMLOListElement reversed:b start:n type compact:b
    |HTMLUListElement type compact:b|HTMLTimeElement dateTime|HTMLQuoteElement cite:u|HTMLOutputElement name htmlFor:s:for|HTMLFieldSetElement disabled:b name|HTMLTableCellElement headers scope abbr width height align vAlign bgColor noWrap:b|HTMLTableElement width border cellPadding cellSpacing align bgColor summary frame rules
    |HTMLTableRowElement align vAlign bgColor|HTMLTableSectionElement align vAlign|HTMLHRElement color size width align noShade:b|HTMLDivElement align|HTMLParagraphElement align|HTMLHeadingElement align|HTMLBRElement clear|HTMLBodyElement text link vLink aLink bgColor background|HTMLHtmlElement version|HTMLPreElement width:n
    |HTMLMapElement name|HTMLObjectElement data:u type name useMap width height|HTMLEmbedElement src:u type width height name|HTMLIFrameElement srcdoc allowFullscreen:b referrerPolicy loading scrolling frameBorder marginWidth marginHeight align longDesc:u|HTMLMetaElement media scheme|HTMLBaseElement href:u target
    |HTMLSourceElement width:n height:n|SVGElement nonce autofocus:b`, (n) => simple[n] || { HTMLElement, SVGElement, HTMLAnchorElement, HTMLLinkElement, HTMLImageElement, HTMLScriptElement, HTMLStyleElement, HTMLInputElement, HTMLTextAreaElement, HTMLSelectElement, HTMLButtonElement, HTMLFormElement, HTMLTableElement, HTMLTableRowElement, HTMLIFrameElement, HTMLMetaElement }[n]);
  for (const k of 'BrailleLabel BrailleRoleDescription ColSpan ColIndexText Relevant RowSpan RowIndexText'.split(' ')) { const a = 'aria-' + k.toLowerCase(); def(Element.prototype, 'aria' + k, function () { return this.getAttribute(a); }, function (v) { v === null || v === undefined ? this.removeAttribute(a) : this.setAttribute(a, v); }); }
  def(Element.prototype, 'role', function () { return this.getAttribute('role'); }, function (v) { v === null ? this.removeAttribute('role') : this.setAttribute('role', v); });
  const tokens = (C, k, a) => { const s = Symbol(k); def(C.prototype, k, function () { return this[s] ||= new DOMTokenList(this, a); }, function (v) { this.setAttribute(a, v); }); };
  tokens(Element, 'part', 'part'); tokens(HTMLAnchorElement, 'relList', 'rel'); tokens(HTMLLinkElement, 'relList', 'rel'); tokens(simple.HTMLAreaElement, 'relList', 'rel'); tokens(HTMLFormElement, 'relList', 'rel'); tokens(HTMLIFrameElement, 'sandbox', 'sandbox');
  const textOf = (C, k) => def(C.prototype, k, function () { return this.textContent; }, function (v) { this.textContent = v; });
  textOf(HTMLAnchorElement, 'text'); textOf(simple.HTMLTitleElement, 'text');
  tell(Element.prototype, {
    get prefix() { return null; }, get currentCSSZoom() { return 1; }, getHTML() { return this.innerHTML; }, setHTMLUnsafe(h) { this.innerHTML = h; }, getAttributeNodeNS(_, n) { return this.getAttributeNode(n); }, setAttributeNodeNS(a) { return this.setAttributeNode(a); },
    requestPointerLock: () => refuse('İmleç kilitlenemiyor'), computedStyleMap() { const s = getComputedStyle(this); return { get: (k) => { const v = s.getPropertyValue(k), m = /^(-?[\d.]+)([a-z%]*)$/.exec(v); return v === '' ? undefined : m ? { value: +m[1], unit: m[2] || 'number', toString: () => v } : { value: v, toString: () => v }; }, has: (k) => s.getPropertyValue(k) !== '' }; },
  });
  for (const C of [Element, Document, DocumentFragment]) tell(C.prototype, { moveBefore(n, r) { this.insertBefore(n, r); } });
  tell(HTMLElement.prototype, { get translate() { return this.getAttribute('translate') !== 'no'; }, set translate(v) { this.setAttribute('translate', v ? 'yes' : 'no'); } });
  tell(HTMLImageElement.prototype, { get x() { return Math.round(box(this)[0]); }, get y() { return Math.round(box(this)[1]); } });
  tell(simple.HTMLProgressElement.prototype, { get max() { return parseFloat(this.getAttribute('max')) || 1; }, set max(v) { this.setAttribute('max', v); }, get value() { return Math.min(this.max, parseFloat(this.getAttribute('value')) || 0); }, set value(v) { this.setAttribute('value', v); }, get position() { return this.hasAttribute('value') ? this.value / this.max : -1; }, get labels() { return pack([]); } });
  tell(simple.HTMLOutputElement.prototype, { get type() { return 'output'; }, get value() { return this.textContent; }, set value(v) { this.textContent = v; }, get defaultValue() { return this.textContent; }, set defaultValue(v) { this.textContent = v; } });
  tell(simple.HTMLDataListElement.prototype, { get options() { return this.$_op2 ||= roster(() => [...this.querySelectorAll('option')]); } });
  tell(simple.HTMLMapElement.prototype, { get areas() { return this.$_ar ||= roster(() => [...this.querySelectorAll('area')]); } });
  tell(simple.HTMLFieldSetElement.prototype, { get type() { return 'fieldset'; }, get elements() { return this.$_el2 ||= roster(() => [...this.querySelectorAll('button,fieldset,input,object,output,select,textarea')]); }, get willValidate() { return false; }, get validationMessage() { return ''; }, setCustomValidity() {}, checkValidity() { return [...this.elements].every((e) => !(e instanceof Field) || e.checkValidity()); }, reportValidity() { return this.checkValidity(); } });
  for (const C of [simple.HTMLFieldSetElement, simple.HTMLOutputElement, simple.HTMLObjectElement, simple.HTMLLegendElement, HTMLLabelElement, HTMLOptionElement]) if (!('form' in C.prototype)) tell(C.prototype, { get form() { return this.closest('form'); } });
  if (!('control' in HTMLLabelElement.prototype)) tell(HTMLLabelElement.prototype, { get control() { return this.htmlFor ? document.getElementById(this.htmlFor) : this.querySelector('button,input:not([type=hidden]),meter,output,progress,select,textarea'); } });
  for (const C of [simple.HTMLObjectElement, HTMLIFrameElement]) tell(C.prototype, { getSVGDocument: () => null }); tell(simple.HTMLObjectElement.prototype, { get contentDocument() { return null; }, get contentWindow() { return null; } });
  { const step = (e, n) => { const s = parseFloat(e.step) || 1, lo = parseFloat(e.min), hi = parseFloat(e.max); let v = (parseFloat(e.value) || 0) + s * n; if (v < lo) v = lo; if (v > hi) v = hi; e.value = String(+v.toFixed(10)); };
    tell(HTMLInputElement.prototype, { stepUp(n = 1) { step(this, n); }, stepDown(n = 1) { step(this, -n); }, showPicker() {}, get list() { const i = this.getAttribute('list'); return i ? document.getElementById(i) : null; }, get indeterminate() { return !!this.$_in; }, set indeterminate(v) { this.$_in = !!v; }, get valueAsDate() { const d = new Date(this.value); return isNaN(d) ? null : d; }, set valueAsDate(d) { this.value = d ? d.toISOString().slice(0, 10) : ''; }, get webkitEntries() { return []; } });
    tell(HTMLSelectElement.prototype, { showPicker() {} }); tell(HTMLTextAreaElement.prototype, { get type() { return 'textarea'; }, get textLength() { return this.value.length; } });
    for (const C of [HTMLInputElement, HTMLTextAreaElement]) tell(C.prototype, { get selectionDirection() { return 'none'; }, set selectionDirection(v) {}, setRangeText(t, a = this.selectionStart, b = this.selectionEnd) { const v = this.value; this.value = v.slice(0, a) + t + v.slice(b); } }); }
  tell(CharacterData.prototype, {
    substringData(i, n) { return this.data.substr(i, n); }, insertData(i, s) { this.replaceData(i, 0, s); }, deleteData(i, n) { this.replaceData(i, n, ''); }, replaceData(i, n, s) { const d = this.data; if (i > d.length) throw new DOMException('Yer yazının dışında', 'IndexSizeError'); this.data = d.slice(0, i) + s + d.slice(i + n); },
    get previousElementSibling() { let n = this.previousSibling; while (n && n.nodeType !== 1) n = n.previousSibling; return n; }, get nextElementSibling() { let n = this.nextSibling; while (n && n.nodeType !== 1) n = n.nextSibling; return n; },
  });
  const fixed = (C, o) => { for (const [k, v] of Object.entries(o)) for (const t of [C, C.prototype]) if (!(k in t)) Object.defineProperty(t, k, { value: v, enumerable: true }); };
  fixed(Node, { CDATA_SECTION_NODE: 4, ENTITY_REFERENCE_NODE: 5, ENTITY_NODE: 6, PROCESSING_INSTRUCTION_NODE: 7, DOCUMENT_TYPE_NODE: 10, NOTATION_NODE: 12, DOCUMENT_POSITION_DISCONNECTED: 1, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC: 32 });
  fixed(Event, { NONE: 0, CAPTURING_PHASE: 1, AT_TARGET: 2, BUBBLING_PHASE: 3 }); fixed(WheelEvent, { DOM_DELTA_PIXEL: 0, DOM_DELTA_LINE: 1, DOM_DELTA_PAGE: 2 }); fixed(KeyboardEvent, { DOM_KEY_LOCATION_STANDARD: 0, DOM_KEY_LOCATION_LEFT: 1, DOM_KEY_LOCATION_RIGHT: 2, DOM_KEY_LOCATION_NUMPAD: 3 });
  fixed(DOMException, Object.fromEntries('INDEX_SIZE DOMSTRING_SIZE HIERARCHY_REQUEST WRONG_DOCUMENT INVALID_CHARACTER NO_DATA_ALLOWED NO_MODIFICATION_ALLOWED NOT_FOUND NOT_SUPPORTED INUSE_ATTRIBUTE INVALID_STATE SYNTAX INVALID_MODIFICATION NAMESPACE INVALID_ACCESS VALIDATION TYPE_MISMATCH SECURITY NETWORK ABORT URL_MISMATCH QUOTA_EXCEEDED TIMEOUT INVALID_NODE_TYPE DATA_CLONE'.split(' ').map((k, i) => [k + '_ERR', i + 1])));
  tell(Node.prototype, { lookupNamespaceURI: () => null, lookupPrefix: () => null, isDefaultNamespace: (u) => !u || u === 'http://www.w3.org/1999/xhtml' });

  // ---- seçim ve kopyalama ----
  // Yazıyı sayfada seçili göstermiyoruz; ama düzenleyiciler ve "kopyala" düğmeleri seçimin nesnesiyle çalışır
  const pickOf = new WeakMap(); let chosen = null;
  class Selection {
    get rangeCount() { return pickOf.get(this) ? 1 : 0; } getRangeAt(i) { const r = pickOf.get(this); if (!r || i) throw new DOMException('Seçim yok', 'IndexSizeError'); return r; }
    addRange(r) { if (!pickOf.get(this)) this.$put(r); } removeAllRanges() { this.$put(null); } empty() { this.$put(null); } removeRange(r) { if (pickOf.get(this) === r) this.$put(null); }
    $put(r) { if (!r && !pickOf.get(this)) return; pickOf.set(this, r); chosen = null; soon(() => dispatch(document, new Event('selectionchange'))); }
    get anchorNode() { return pickOf.get(this)?.startContainer ?? null; } get anchorOffset() { return pickOf.get(this)?.startOffset ?? 0; } get focusNode() { return pickOf.get(this)?.endContainer ?? null; } get focusOffset() { return pickOf.get(this)?.endOffset ?? 0; }
    get baseNode() { return this.anchorNode; } get baseOffset() { return this.anchorOffset; } get extentNode() { return this.focusNode; } get extentOffset() { return this.focusOffset; } get isCollapsed() { return pickOf.get(this)?.collapsed ?? true; } get type() { const r = pickOf.get(this); return !r ? 'None' : r.collapsed ? 'Caret' : 'Range'; } get direction() { return this.isCollapsed ? 'none' : 'forward'; }
    collapse(n, i = 0) { if (!n) return this.$put(null); const r = new Range(); r.setStart(n, i); r.collapse(true); this.$put(r); } setPosition(n, i) { this.collapse(n, i); } collapseToStart() { this.collapse(this.anchorNode, this.anchorOffset); } collapseToEnd() { this.collapse(this.focusNode, this.focusOffset); }
    extend(n, i = 0) { const r = pickOf.get(this); if (!r) throw new DOMException('Seçim yok', 'InvalidStateError'); this.setBaseAndExtent(r.startContainer, r.startOffset, n, i); }
    setBaseAndExtent(a, i, b, j) { const r = new Range(); r.setStart(a, i); r.setEnd(b, j); if (r.startContainer !== a || r.startOffset !== i) { r.setStart(b, j); r.setEnd(a, i); } this.$put(r); }
    selectAllChildren(n) { const r = new Range(); r.selectNodeContents(n); this.$put(r); } containsNode(n) { return !!pickOf.get(this)?.intersectsNode(n); } deleteFromDocument() { pickOf.get(this)?.deleteContents(); } modify() {} getComposedRanges() { const r = pickOf.get(this); return r ? [r] : []; } toString() { const r = pickOf.get(this); return r ? String(r) : ''; }
  }
  const picked = new Selection(); give({ Selection, getSelection: () => picked }); tell(Document.prototype, { getSelection: () => picked }); tell(ShadowRoot.prototype, { getSelection: () => picked });
  tell(Field.prototype, { select() { chosen = this; soon(() => dispatch(this, new Event('select', { bubbles: true }))); }, setSelectionRange(a, b) { chosen = b > a ? this : null; } });
  tell(Document.prototype, {
    execCommand(c) { c = String(c).toLowerCase(); if (c !== 'copy' && c !== 'cut') return false; const t = chosen && chosen.isConnected ? chosen.value : String(picked), d = new G.DataTransfer(), e = document.$_a && document.$_a.isConnected ? document.$_a : document.body; const ok = dispatch(e, new G.ClipboardEvent(c, { bubbles: true, cancelable: true, composed: true, clipboardData: d })), s = ok ? t : d.getData('text/plain'); if (!s) return false; N.copyText(s); return true; },
    queryCommandSupported: (c) => /^(copy|cut)$/i.test(c), queryCommandEnabled: (c) => /^(copy|cut)$/i.test(c), queryCommandState: () => false, queryCommandIndeterm: () => false, queryCommandValue: () => '',
    get dir() { return document.documentElement.dir; }, set dir(v) { document.documentElement.dir = v; }, get designMode() { return 'off'; }, set designMode(v) {}, get pointerLockElement() { return null; }, exitPointerLock() {}, get rootElement() { return null; }, get inputEncoding() { return this.characterSet; }, get xmlEncoding() { return null; }, get xmlVersion() { return null; }, get xmlStandalone() { return false; },
    captureEvents() {}, releaseEvents() {}, clear() {}, caretRangeFromPoint(x, y) { const e = this.elementFromPoint(x, y); if (!e) return null; const r = new Range(); r.selectNodeContents(e); r.collapse(true); return r; }, caretPositionFromPoint(x, y) { const e = this.elementFromPoint(x, y); return e ? { offsetNode: e, offset: 0, getClientRect: () => e.getBoundingClientRect() } : null; },
    createAttributeNS(_, n) { return this.createAttribute(n); }, createCDATASection(t) { return this.createTextNode(t); }, createProcessingInstruction(a, b) { return this.createComment(`${a} ${b}`); }, get webkitHidden() { return this.hidden; }, get webkitVisibilityState() { return this.visibilityState; },
  });

  // ---- yazı tipleri ----
  const facing = new Set(); let sheet3 = null;
  const FACE = { style: 'normal', weight: 'normal', stretch: 'normal', unicodeRange: 'U+0-10FFFF', variant: 'normal', featureSettings: 'normal', variationSettings: 'normal', display: 'auto', ascentOverride: 'normal', descentOverride: 'normal', lineGapOverride: 'normal' };
  class FontFace {
    constructor(family, source, o = {}) {
      const b = view(source); let s = String(source); if (b) { let t = ''; for (let i = 0; i < b.length; i += 8192) t += String.fromCharCode.apply(null, b.subarray(i, i + 8192)); s = `url(data:font/ttf;base64,${btoa(t)})`; }
      this.family = String(family).replace(/^(["'])(.*)\1$/, '$2'); for (const k in FACE) this[k] = o[k] === undefined ? FACE[k] : String(o[k]); this.status = 'unloaded'; let go; this.loaded = new Promise((ok) => { go = ok; }); Object.defineProperties(this, { $_s: { value: s }, $go: { value: go } });
    }
    load() { if (this.status === 'unloaded') { this.status = 'loading'; setTimeout(() => { this.status = 'loaded'; this.$go(this); }, 30); } return this.loaded; }
  }
  const faceText = (f) => `@font-face{font-family:"${f.family.replace(/["\\]/g, '')}";src:${f.$_s};font-style:${f.style};font-weight:${f.weight};font-stretch:${f.stretch};unicode-range:${f.unicodeRange}}`;
  const reface = () => { if (!sheet3) { sheet3 = new CSSStyleSheet(); underlay.push(sheet3.$_i); } sheet3.replaceSync([...facing].map(faceText).join('\n')); N.adopt(document.$kz, [...(document.$ad || []).map((s) => s.$_i), ...underlay].join()); };
  // Biçim dosyasındaki yüzler de sayılır: bekleyen sayfa boş liste alırsa yazı tipi hiç gelmedi sanır
  const facesFor = (f) => { const n = /(?:^|\s|,)(?:"([^"]+)"|'([^']+)'|([^\s,\d][^,]*))\s*(?:,|$)/.exec(String(f).replace(/^.*?\d[\w.%/]*\s+/, '')), k = n ? (n[1] || n[2] || n[3]).trim() : '', l = [...facing].filter((x) => x.family === k); return l.length ? l : [Object.assign(new FontFace(k, 'local("")'), { status: 'loaded' })]; };
  class FontFaceSet extends EventTarget {
    get size() { return facing.size; } get status() { return 'loaded'; } get ready() { return Promise.resolve(this); } has(f) { return facing.has(f); } add(f) { facing.add(f); f.load(); reface(); return this; } delete(f) { const r = facing.delete(f); if (r) reface(); return r; } clear() { facing.clear(); if (sheet3) reface(); }
    forEach(f, t) { for (const x of facing) f.call(t, x, x, this); } keys() { return facing.values(); } values() { return facing.values(); } entries() { return facing.entries(); } [Symbol.iterator]() { return facing.values(); } check() { return true; } load(f) { return Promise.all(facesFor(f).map((x) => x.load())); }
  }
  handlers(FontFaceSet.prototype); const faceSet = new FontFaceSet(); tell(Document.prototype, { get fonts() { return faceSet; } }); give({ FontFace, FontFaceSet, FontFaceSetLoadEvent: evc('FontFaceSetLoadEvent', Event, { fontfaces: [] }) });

  // ---- ortam sorguları: pencerenin boyu ya da tema değişince dinleyenlere haber verilir ----
  const asked = new Set();
  class MediaQueryList extends EventTarget {
    constructor(q) { super(); this.media = String(q); Object.defineProperty(this, '$_w', { value: N.media(this.media), writable: true }); this.onchange = null; }
    get matches() { return N.media(this.media); } addListener(f) { this.addEventListener('change', f); } removeListener(f) { this.removeEventListener('change', f); }
    addEventListener(t, f, o) { asked.add(this); N.listen(-1, 'resize'); super.addEventListener(t, f, o); }
  }
  give({ MediaQueryList, matchMedia: (q) => { const m = new MediaQueryList(q); if (asked.size < 5000) asked.add(m); return m; } });
  const relook = () => { for (const m of asked) { const v = m.matches; if (v !== m.$_w) { m.$_w = v; dispatch(m, new G.MediaQueryListEvent('change', { media: m.media, matches: v })); } } };

  // ---- süreler ----
  const T0 = performance.timeOrigin, stamps = { domInteractive: 0, domContentLoadedEventStart: 0, domContentLoadedEventEnd: 0, domComplete: 0, loadEventStart: 0, loadEventEnd: 0 };
  { const t = performance.timing; for (const k of ['fetchStart', 'domainLookupStart', 'domainLookupEnd', 'connectStart', 'connectEnd', 'secureConnectionStart', 'requestStart', 'responseStart', 'responseEnd', 'domLoading']) t[k] = T0; for (const k of ['unloadEventStart', 'unloadEventEnd', 'redirectStart', 'redirectEnd']) t[k] = 0; for (const k in stamps) def(t, k, () => (stamps[k] ? Math.round(T0 + stamps[k]) : 0)); t.toJSON = function () { return { ...this }; }; }
  class PerformanceResourceTiming extends PerformanceEntry { constructor(n, t, s, d, o) { super(n, t, s, d); Object.assign(this, { initiatorType: 'other', nextHopProtocol: 'http/1.1', workerStart: 0, redirectStart: 0, redirectEnd: 0, fetchStart: s, domainLookupStart: s, domainLookupEnd: s, connectStart: s, connectEnd: s, secureConnectionStart: s, requestStart: s, responseStart: s + d / 2, responseEnd: s + d, transferSize: 0, encodedBodySize: 0, decodedBodySize: 0, responseStatus: 200, serverTiming: [] }, o); } }
  class PerformanceNavigationTiming extends PerformanceResourceTiming { constructor() { super(location.href, 'navigation', 0, 0, { initiatorType: 'navigation', unloadEventStart: 0, unloadEventEnd: 0, type: 'navigate', redirectCount: 0, activationStart: 0 }); def(this, 'duration', () => stamps.loadEventEnd); } }
  for (const k in stamps) def(PerformanceNavigationTiming.prototype, k, () => stamps[k]); marks.push(new PerformanceNavigationTiming());
  give({ PerformanceResourceTiming, PerformanceNavigationTiming, PerformancePaintTiming: class PerformancePaintTiming extends PerformanceEntry {} });
  Object.assign(performance, { eventCounts: new Map(), interactionCount: 0, onresourcetimingbufferfull: null });
  const step0 = (op) => { const t = N.now(); if (op === 'ready') stamps.domInteractive = stamps.domContentLoadedEventStart = t; else { stamps.domComplete = stamps.loadEventStart = t; } return () => { if (op === 'ready') stamps.domContentLoadedEventEnd = N.now(); else { stamps.loadEventEnd = N.now(); for (const n of ['first-paint', 'first-contentful-paint']) noted(new G.PerformancePaintTiming(n, 'paint', stamps.domInteractive, 0)); } }; };

  // ---- olmayan hizmetler: varlığı sorulmadan kullanılanlar "yok" ya da "izin verilmedi" der ----
  class ServiceWorkerContainer extends EventTarget { get controller() { return null; } get ready() { return this.$_r ||= new Promise(() => {}); } register() { return refuse('Arka plan hizmeti yok', 'SecurityError'); } getRegistration() { return Promise.resolve(undefined); } getRegistrations() { return Promise.resolve([]); } startMessages() {} } handlers(ServiceWorkerContainer.prototype);
  class MediaDevices extends EventTarget { enumerateDevices() { return Promise.resolve([]); } getSupportedConstraints() { return {}; } getUserMedia() { return refuse('Kamera ve mikrofon kapalı'); } getDisplayMedia() { return refuse('Ekran paylaşımı yok'); } }
  Object.assign(navigator, { productSub: '20030107', vendorSub: '', pdfViewerEnabled: true, scheduling: { isInputPending: () => false }, serviceWorker: new ServiceWorkerContainer(), mediaDevices: new MediaDevices(), credentials: { get: () => Promise.resolve(null), create: () => refuse('Kimlik oluşturulamıyor'), store: () => Promise.resolve(), preventSilentAccess: () => Promise.resolve() }, wakeLock: { request: () => refuse('Ekran açık tutulamıyor') }, registerProtocolHandler() {}, unregisterProtocolHandler() {}, getInstalledRelatedApps: () => Promise.resolve([]), setAppBadge: () => Promise.resolve(), clearAppBadge: () => Promise.resolve() });
  class Notification extends EventTarget { constructor() { super(); throw new TypeError('Bildirim izni yok'); } static get permission() { return 'denied'; } static get maxActions() { return 0; } static requestPermission(f) { if (typeof f === 'function') soon(() => f('denied')); return Promise.resolve('denied'); } }
  const bar = { visible: true };
  give({
    Notification, ServiceWorkerContainer, MediaDevices, clientInformation: navigator, menubar: bar, toolbar: bar, locationbar: bar, personalbar: bar, scrollbars: bar, statusbar: bar, external: { AddSearchProvider() {}, IsSearchProviderInstalled() {} }, offscreenBuffering: true, originAgentCluster: false,
    scroll: scrollTo, moveTo() {}, moveBy() {}, resizeTo() {}, resizeBy() {}, find: () => false, captureEvents() {}, releaseEvents() {}, webkitRequestAnimationFrame: requestAnimationFrame, webkitCancelAnimationFrame: cancelAnimationFrame, webkitURL: URL,
  });
  { const old = more; more = (op, a, b, c, d) => { if (op === 'ready' || op === 'load') soon(step0(op)); if (op === 'win' && (a === 'resize' || a === '$tema')) { relook(); if (a === '$tema') return; } return old(op, a, b, c, d); }; }
