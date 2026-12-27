/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
  // ---- eklentiler (BETA): `chrome.…` komutları ----
  // Yalnızca eklentinin kendi sayfasında ya da içerik betiklerinin dünyasında (EXT) kurulur. İşin kendisini penceredeki yüz (src/ekl.rs) yapar:
  // buradan ona { d: belge, n: yanıt numarası, k: komut, a: [...] }, oradan buraya yanıt (r), olay (ev), ileti (msg) ve kapı (con, post, dis) gelir.
  if (EXT) {
    const KIND = EXT.kind, CONTENT = KIND === 'content', MAN = EXT.man, HOME = EXT.home, V2 = MAN.manifest_version === 2, TOP = G.top === G;
    const DOC = [...new Uint8Array(N.rand(12))].map((b) => b.toString(16).padStart(2, '0')).join('');
    const waits = new Map(); let no = 0, last = null;
    const tell_ = (k, a = [], n = 0) => N.ekl(EXT.id, JSON.stringify({ d: DOC, n, k, a }));
    const ask_ = (k, ...a) => new Promise((ok, no_) => { const n = ++no; waits.set(n, [ok, no_]); tell_(k, a, n); });
    /** Son bağımsız değişken işlevse sonuç ona gider ve hata `runtime.lastError` olur; değilse söz döner */
    const answer = (p, f) => { if (!f) return p; const go = (e, ...v) => { last = e; try { f(...v); } catch (x) { report(x); } finally { last = null; } }; p.then((v) => go(null, ...(v === undefined ? [] : [v])), (e) => go({ message: e?.message || String(e) })); };
    const api = (run) => (...a) => { const f = typeof a.at(-1) === 'function' ? a.pop() : null; let p; try { p = Promise.resolve(run(...a)); } catch (e) { p = Promise.reject(e); } return answer(p, f); };
    const far_ = (k) => api((...a) => ask_(k, ...a));
    const copy = (v) => { const t = JSON.stringify(v); return t === undefined ? undefined : JSON.parse(t); };

    const events = new Map();
    class ChromeEvent {
      constructor(name) { this.$_l = new Map(); Object.defineProperty(this, '$_l', { enumerable: false }); if (name) events.set(name, this); }
      addListener(f, ...o) { if (typeof f === 'function') this.$_l.set(f, o); } removeListener(f) { this.$_l.delete(f); } hasListener(f) { return this.$_l.has(f); } hasListeners() { return this.$_l.size > 0; }
      $go(...a) { for (const f of [...this.$_l.keys()]) try { f(...a); } catch (e) { report(e); } }
    }
    Object.defineProperty(ChromeEvent.prototype, '$go', { enumerable: false });
    const ev = (name) => new ChromeEvent(name);

    // ---- iletiler ve kapılar ----
    const onMessage = ev(), onConnect = ev(), onExternal = ev(), onConnectExternal = ev(), ports = new Map();
    const heardMsg = ({ m, v, s }) => {
      let done = false, wait = false; const back = (x) => { if (done) return; done = true; tell_('ans', [m, x === undefined ? null : x]); };
      for (const f of [...onMessage.$_l.keys()]) { let r; try { r = f(copy(v), s, back); } catch (e) { report(e); continue; } if (r === true) wait = true; else if (r instanceof Promise) { wait = true; r.then(back, (e) => { if (!done) { done = true; tell_('non', [m, String(e?.message || e), true]); } }); } }
      if (!done && !wait) tell_('non', [m, null, onMessage.hasListeners()]);
    };
    class Port {
      constructor(id, name, sender) { this.name = name; this.sender = sender; this.onMessage = ev(); this.onDisconnect = ev(); Object.defineProperty(this, '$_i', { value: id }); ports.set(id, this); }
      postMessage(v) { if (!ports.has(this.$_i)) throw new Error('Attempting to use a disconnected port object'); tell_('post', [this.$_i, v === undefined ? null : v]); }
      disconnect() { if (ports.delete(this.$_i)) tell_('dis', [this.$_i]); }
    }
    const connect = (tab, o = {}) => { const id = DOC + '-' + ++no, p = new Port(id, String(o.name ?? '')); tell_('con', [id, p.name, tab, o.frameId ?? null]); return p; };
    const ownId = (a) => typeof a[0] === 'string' && (a.length > 1 && (a[1] === null || typeof a[1] === 'object' || a.length > 2) || a[0] === EXT.id && a.length > 1) ? a.shift() : EXT.id;
    const sendMessage = api((...a) => { const id = ownId(a); if (id && id !== EXT.id) throw new Error('Could not establish connection. Receiving end does not exist.'); return ask_('msg', null, a[0] === undefined ? null : a[0], null); });

    // Sayfaya giren kod: içerik betiklerinin dünyasında ya da sayfanınkinde
    const visit = async ({ n, code, main, args }) => {
      let v = null, e = null; try {
        for (const [at, src] of code) { const t = (args ? `(${src}\n)(...${JSON.stringify(args)})` : src) + (at ? `\n//# sourceURL=${at}` : ''); v = main ? JSON.parse(ask('run', t) ?? 'null') : await (0, eval)(t); }
        v = copy(v) ?? null;
      } catch (x) { report(x); e = String(x?.message || x); v = null; }
      tell_('did', [n, v, e, !PART || TOP]);
    };
    const got = (m) => {
      switch (m.k) {
        case 'r': { const w = waits.get(m.n); waits.delete(m.n); if (w) m.e ? w[1](new Error(m.e)) : w[0](m.v ?? undefined); return; }
        case 'ev': events.get(m.e)?.$go(...m.a); return;
        case 'msg': return heardMsg(m);
        case 'con': { if (!onConnect.hasListeners()) return tell_('noc', [m.p]); const p = new Port(m.p, m.name, m.s); tell_('acc', [m.p]); return onConnect.$go(p); }
        case 'post': return ports.get(m.p)?.onMessage.$go(m.v, ports.get(m.p));
        case 'dis': { const p = ports.get(m.p); ports.delete(m.p); if (p) { last = m.e ? { message: m.e } : null; p.onDisconnect.$go(p); last = null; } return; }
        case 'run': return void visit(m);
      }
    };
    { const old = more; more = (op, a, b, c, d) => { if (op !== 'ekl') return old(op, a, b, c, d); try { const m = JSON.parse(a); if (!m.d || m.d === DOC) got(m); } catch (e) { report(e); } }; }

    // ---- komutlar ----
    const L = 'tr', MSGS = EXT.msgs || {};
    const message = (k, subs) => {
      const at = { '@@extension_id': EXT.id, '@@ui_locale': L, '@@bidi_dir': 'ltr', '@@bidi_reversed_dir': 'rtl', '@@bidi_start_edge': 'left', '@@bidi_end_edge': 'right' }; if (k in at) return at[k];
      const m = MSGS[String(k).toLowerCase()]; if (!m) return ''; const l = subs === undefined || subs === null ? [] : Array.isArray(subs) ? subs : [subs], num = (t) => t.replace(/\$(\$|[1-9])/g, (_, i) => i === '$' ? '$' : l[i - 1] ?? '');
      const p = {}; for (const x of Object.keys(m.placeholders || {})) p[x.toLowerCase()] = m.placeholders[x].content || '';
      return num(m.message.replace(/\$([a-z0-9_@]+)\$/gi, (t, x) => { const c = p[x.toLowerCase()]; return c === undefined ? t : c.replace(/\$\$/g, '$$$$'); }));
    };
    const url = (p = '') => HOME + '/' + String(p).replace(/^\//, '');
    const anyChange = ev(), areas = {};
    const area = (name) => {
      const change = ev(); areas[name] = change; const list = (k) => (k === undefined || k === null ? null : typeof k === 'string' ? [k] : Array.isArray(k) ? k : Object.keys(k));
      return {
        get: api(async (k) => { const v = await ask_('store.get', name, list(k)); return k && typeof k === 'object' && !Array.isArray(k) ? { ...copy(k), ...v } : v; }),
        set: api((o) => ask_('store.set', name, o)), remove: api((k) => ask_('store.del', name, list(k))), clear: api(() => ask_('store.del', name, null)), getKeys: api(async () => Object.keys(await ask_('store.get', name, null))),
        getBytesInUse: api(async (k) => JSON.stringify(await ask_('store.get', name, list(k))).length - 2), setAccessLevel: api(async () => {}), onChanged: change,
        QUOTA_BYTES: name === 'local' ? 10485760 : 102400, ...(name === 'sync' ? { QUOTA_BYTES_PER_ITEM: 8192, MAX_ITEMS: 512, MAX_WRITE_OPERATIONS_PER_HOUR: 1800, MAX_WRITE_OPERATIONS_PER_MINUTE: 120 } : {}),
      };
    };
    events.set('store', { $go: (name, c) => { areas[name]?.$go(c, name); anyChange.$go(c, name); } });
    const runtime = {
      id: EXT.id, get lastError() { return last ?? undefined; }, getManifest: () => copy(MAN), getURL: url, sendMessage, onMessage, onConnect, onMessageExternal: onExternal, onConnectExternal,
      connect: (...a) => { if (typeof a[0] === 'string') a.shift(); return connect(null, a[0] || {}); },
      onInstalled: ev('runtime.onInstalled'), onStartup: ev('runtime.onStartup'), onSuspend: ev('runtime.onSuspend'), onSuspendCanceled: ev(), onUpdateAvailable: ev(),
      OnInstalledReason: { INSTALL: 'install', UPDATE: 'update', CHROME_UPDATE: 'chrome_update', SHARED_MODULE_UPDATE: 'shared_module_update' }, ContextType: { TAB: 'TAB', POPUP: 'POPUP', BACKGROUND: 'BACKGROUND', OFFSCREEN_DOCUMENT: 'OFFSCREEN_DOCUMENT', SIDE_PANEL: 'SIDE_PANEL' }, PlatformOs: { MAC: 'mac', WIN: 'win', LINUX: 'linux' },
    };
    const i18n = { getMessage: message, getUILanguage: () => L, getAcceptLanguages: api(async () => ['tr', 'en']), detectLanguage: api(async () => ({ isReliable: false, languages: [] })) };
    const chrome = { runtime, i18n, storage: { local: area('local'), sync: area('sync'), session: area('session'), managed: area('managed'), onChanged: anyChange } };
    const root = { openOrClosedShadowRoot: (e) => { const s = N.shade(e.$kz, false); return s < 0 ? null : wrap(s); } };
    chrome.dom = root; chrome.extension = { getURL: url, inIncognitoContext: false, onMessage, sendMessage, ...(CONTENT ? {} : { getBackgroundPage: () => (KIND === 'back' ? G : null), getViews: () => [G], isAllowedIncognitoAccess: api(async () => false), isAllowedFileSchemeAccess: api(async () => false) }) };

    if (!CONTENT) {
      const perms = new Set([...(MAN.permissions || []), ...(MAN.host_permissions || [])]), has = (p) => perms.has(p);
      Object.assign(runtime, {
        openOptionsPage: far_('options'), getPlatformInfo: api(async () => ({ os: EXT.os, arch: 'x86-64', nacl_arch: 'x86-64' })), reload: () => tell_('reload'), setUninstallURL: api(async () => {}), requestUpdateCheck: api(async () => ({ status: 'no_update' })),
        getBackgroundPage: api(async () => { if (KIND === 'back') return G; throw new Error('Kızıl arka plan sayfasını başka sayfaya vermiyor.'); }), getContexts: api(async () => []), connectNative: (name) => {
          const p = { name: String(name), onMessage: ev(), onDisconnect: ev(), postMessage() {}, disconnect() {} };
          soon(() => { last = { message: 'Specified native messaging host not found.' }; p.onDisconnect.$go(p); last = null; }); return p;
        }, sendNativeMessage: api(async () => { throw new Error('Specified native messaging host not found.'); }),
      });
      const evs = (space, ...l) => Object.fromEntries(l.map((n) => [n, ev(`${space}.${n}`)])), fars = (space, ...l) => Object.fromEntries(l.map((n) => [n, far_(`${space}.${n}`)]));
      const mine = async (t) => { if (typeof t === 'number') return t; const a = await ask_('tabs.active'); if (!a) throw new Error('No active tab'); return a.id; };
      const legacy = (k) => api(async (...a) => { const o = a.pop() || {}, id = await mine(a[0]); return ask_(k, id, { code: o.code, file: o.file, all: !!o.allFrames }); });
      const source = (o) => ({ func: o.func || o.function ? String(o.func || o.function) : undefined, args: o.args, files: o.files, css: o.css, main: o.world === 'MAIN', all: !!o.target?.allFrames });
      const tabs = chrome.tabs = {
        ...fars('tabs', 'query', 'get', 'create', 'update', 'remove', 'duplicate', 'goBack', 'goForward', 'move'), getCurrent: far_('tabs.current'), reload: api(async (...a) => ask_('tabs.reload', await mine(a[0]))),
        sendMessage: api((tab, v, o) => ask_('msg', tab, v === undefined ? null : v, o?.frameId ?? null)), connect: (tab, o) => connect(tab, o || {}),
        ...(V2 ? { executeScript: legacy('run2'), insertCSS: legacy('css2') } : {}), captureVisibleTab: api(async () => { throw new Error('Kızıl sekme görüntüsünü eklentilere vermiyor.'); }), detectLanguage: api(async () => 'und'), getZoom: api(async () => 1), setZoom: api(async () => {}),
        ...evs('tabs', 'onCreated', 'onUpdated', 'onRemoved', 'onActivated', 'onMoved', 'onReplaced', 'onAttached', 'onDetached', 'onHighlighted', 'onZoomChange'), TAB_ID_NONE: -1, TabStatus: { UNLOADED: 'unloaded', LOADING: 'loading', COMPLETE: 'complete' },
      };
      const win = async (o) => ({ id: 1, focused: true, type: 'normal', state: 'normal', incognito: false, alwaysOnTop: false, ...(o?.populate ? { tabs: await ask_('tabs.query', {}) } : {}) });
      chrome.windows = { getCurrent: api(win), get: api((i, o) => win(o)), getLastFocused: api(win), getAll: api(async (o) => [await win(o)]), create: api(async (o) => { for (const u of [o?.url || []].flat()) await ask_('tabs.create', { url: u }); return win(); }), update: api((i) => win()), remove: api(async () => {}), ...evs('windows', 'onCreated', 'onRemoved', 'onFocusChanged'), WINDOW_ID_NONE: -1, WINDOW_ID_CURRENT: -2 };
      const button = { ...fars('action', 'setBadgeText', 'getBadgeText', 'setTitle', 'getTitle', 'setPopup', 'getPopup'), setIcon: api(async () => {}), setBadgeBackgroundColor: api(async () => {}), getBadgeBackgroundColor: api(async () => [0, 0, 0, 0]), setBadgeTextColor: api(async () => {}), enable: api(async () => {}), disable: api(async () => {}), show: api(async () => {}), hide: api(async () => {}), isEnabled: api(async () => true), openPopup: far_('popup'), getUserSettings: api(async () => ({ isOnToolbar: false })), onClicked: ev('action.onClicked') };
      if (MAN.action) chrome.action = button; if (MAN.browser_action) chrome.browserAction = button; if (MAN.page_action) chrome.pageAction = button;
      const met = api(async () => {});
      if (has('scripting')) chrome.scripting = {
        executeScript: api(async (o) => ask_('run3', o.target?.tabId ?? (await mine()), source(o))), insertCSS: api((o) => ask_('css3', o.target?.tabId, source(o), true)), removeCSS: api((o) => ask_('css3', o.target?.tabId, source(o), false)),
        registerContentScripts: far_('reg.add'), updateContentScripts: far_('reg.add'), unregisterContentScripts: api((o) => ask_('reg.del', o?.ids ?? null)), getRegisteredContentScripts: api((o) => ask_('reg.get', o?.ids ?? null)), ExecutionWorld: { ISOLATED: 'ISOLATED', MAIN: 'MAIN' },
      };
      if (has('contextMenus') || has('menus')) {
        const clicks = new Map(), onClicked = ev('contextMenus.onClicked'); onClicked.addListener((i, t) => clicks.get(i.menuItemId)?.(i, t)); let auto = 0;
        const make = (o, f) => { const { onclick, ...r } = o, id = r.id ?? (V2 ? ++auto : 'm' + ++auto); if (onclick) clicks.set(id, onclick); answer(ask_('menu.add', { ...r, id }), f || (() => {})); return id; };
        chrome.contextMenus = { create: make, update: api((id, o) => { const { onclick, ...r } = o; if (onclick) clicks.set(id, onclick); return ask_('menu.set', id, r); }), remove: far_('menu.del'), removeAll: api(() => ask_('menu.del', null)), onClicked, ContextType: { ALL: 'all', PAGE: 'page', LINK: 'link', IMAGE: 'image', SELECTION: 'selection', ACTION: 'action' }, ItemType: { NORMAL: 'normal', SEPARATOR: 'separator', CHECKBOX: 'checkbox', RADIO: 'radio' }, ACTION_MENU_TOP_LEVEL_LIMIT: 6 };
      }
      if (has('alarms')) chrome.alarms = { create: api((...a) => { const o = a.pop() || {}; return ask_('alarm.add', String(a[0] ?? ''), { when: o.when ?? null, delay: o.delayInMinutes ?? null, period: o.periodInMinutes ?? null }); }), get: api((n = '') => ask_('alarm.get', n)), getAll: api(() => ask_('alarm.get', null)), clear: api((n = '') => ask_('alarm.del', n)), clearAll: api(() => ask_('alarm.del', null)), onAlarm: ev('alarms.onAlarm') };
      if (has('notifications')) chrome.notifications = { create: api((...a) => { const o = a.pop() || {}, id = a[0] || DOC + ++no; return ask_('notify', id, o.title, o.message).then(() => id); }), update: api(async () => true), clear: api(async () => true), getAll: api(async () => ({})), getPermissionLevel: api(async () => 'granted'), ...evs('notifications', 'onClicked', 'onClosed', 'onButtonClicked') };
      if (has('webNavigation')) chrome.webNavigation = { getFrame: api(async () => null), getAllFrames: api(async (o) => { const t = await ask_('tabs.get', o.tabId); return [{ frameId: 0, parentFrameId: -1, url: t.url, errorOccurred: false }]; }), ...evs('webNavigation', 'onBeforeNavigate', 'onCommitted', 'onDOMContentLoaded', 'onCompleted', 'onErrorOccurred', 'onHistoryStateUpdated', 'onReferenceFragmentUpdated', 'onCreatedNavigationTarget') };
      const all = (o) => [...(o?.permissions || []), ...(o?.origins || [])].every((p) => has(p) || perms.has('<all_urls>') && (p.includes('://') || p === '<all_urls>'));
      chrome.permissions = { contains: api(async (o) => all(o)), request: api(async (o) => all(o)), remove: api(async () => false), getAll: api(async () => ({ permissions: [...perms].filter((p) => !p.includes(':') && p !== '<all_urls>'), origins: [...perms].filter((p) => p.includes('://') || p === '<all_urls>') })), ...evs('permissions', 'onAdded', 'onRemoved') };
      chrome.commands = { getAll: api(async () => []), onCommand: ev('commands.onCommand') };
      if (has('idle')) chrome.idle = { queryState: api(async () => 'active'), setDetectionInterval: () => {}, onStateChanged: ev(), IdleState: { ACTIVE: 'active', IDLE: 'idle', LOCKED: 'locked' } };
      // Kızıl'da karşılığı olmayan izinler: eklenti açılırken çökmesin, istediği iş hata versin
      const absent = (space) => {
        const f = api(async () => { throw new Error(`chrome.${space} Kızıl'da yok.`); }), made = {};
        return new Proxy(f, { get: (t, k) => (typeof k !== 'string' || k === 'then' || k in Function.prototype ? t[k] : k in made ? made[k] : (made[k] = /^on[A-Z]/.test(k) ? ev() : /^[A-Z]/.test(k) ? {} : absent(`${space}.${k}`))), set: (t, k, v) => { made[k] = v; return true; } });
      };
      for (const p of perms) if (/^[a-z]+[a-zA-Z]*$/.test(p) && !(p in chrome) && !['activeTab', 'unlimitedStorage', 'background', 'clipboardRead', 'clipboardWrite', 'geolocation', 'webRequestBlocking', 'nativeMessaging', 'declarativeNetRequestWithHostAccess', 'declarativeNetRequestFeedback', 'favicon', 'scripting', 'menus'].includes(p)) chrome[p] = absent(p);
      if (perms.has('declarativeNetRequestWithHostAccess') && !chrome.declarativeNetRequest) chrome.declarativeNetRequest = absent('declarativeNetRequest');
      G.close = () => tell_('close');
      if (KIND === 'worker') {
        const at = new URL(MAN.background.service_worker.replace(/^\//, ''), HOME + '/'), place = { toString: () => at.href, origin: at.origin }; for (const k of ['href', 'protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash']) place[k] = at[k];
        const doc = document; for (const k of Object.getOwnPropertyNames(G)) if (offpage.test(k)) Reflect.deleteProperty(G, k); Object.defineProperty(G, 'location', { value: Object.freeze(place), configurable: true });
        class ServiceWorkerGlobalScope extends EventTarget { static [Symbol.hasInstance](x) { return x === G; } } class ExtendableEvent extends Event { waitUntil() {} }
        const registration = Object.assign(new EventTarget(), { scope: HOME + '/', active: { state: 'activated', scriptURL: at.href }, installing: null, waiting: null, update: async () => {}, unregister: async () => false, showNotification: async (t, o) => { await ask_('notify', '', t, o?.body); }, getNotifications: async () => [] });
        give({ ServiceWorkerGlobalScope, ExtendableEvent, registration, serviceWorker: registration.active, skipWaiting: async () => {}, clients: { claim: async () => {}, matchAll: async () => [], get: async () => undefined, openWindow: async (u) => { await ask_('tabs.create', { url: u }); return null; } }, importScripts: (...l) => { for (const u of l.map((u) => new URL(String(u), at).href)) if (N.crew('run', u) === null) throw new DOMException(`Failed to execute 'importScripts' on 'WorkerGlobalScope': The script at '${u}' failed to load.`, 'NetworkError'); } });
        doc.addEventListener('DOMContentLoaded', () => { for (const t of ['install', 'activate']) dispatch(G, new ExtendableEvent(t)); });
      }
    }
    Object.defineProperty(G, 'chrome', { value: chrome, writable: true, configurable: true, enumerable: true });
    if (KIND === 'back' || KIND === 'worker') G.addEventListener('load', () => soon(() => tell_('ready', [[...events].filter(([, e]) => e.hasListeners?.()).map(([k]) => k).concat(anyChange.hasListeners() || Object.values(areas).some((a) => a.hasListeners()) ? 'store' : [], onMessage.hasListeners() ? 'msg' : [], onConnect.hasListeners() ? 'con' : [])])));
    tell_('hello', [KIND, TOP]);

    // ---- içerik betiklerinin dünyası: videonun ve açılır pencerelerin gerçek hâli sayfanınkindedir ----
    if (PART) {
      const thing = (e, op, k, v) => ask('thing', e === document ? -1 : e.$kz, op, k, v), P = HTMLMediaElement.prototype;
      const spans = (t) => { const l = JSON.parse(t || '[]'); return { length: l.length, start: (i) => l[i][0], end: (i) => l[i][1] }; };
      for (const k of ['currentTime', 'duration', 'paused', 'ended', 'seeking', 'playbackRate', 'defaultPlaybackRate', 'preservesPitch', 'volume', 'muted', 'readyState', 'networkState', 'currentSrc', 'videoWidth', 'videoHeight', 'buffered', 'seekable', 'played']) {
        const C = k.startsWith('video') ? HTMLVideoElement.prototype : P, range = ['buffered', 'seekable', 'played'].includes(k);
        Object.defineProperty(C, k, { configurable: true, enumerable: true, get() { const v = thing(this, 'get', k); return range ? spans(v) : v; }, set(v) { thing(this, 'set', k, v); } });
      }
      for (const k of ['play', 'pause', 'load']) P[k] = function () { thing(this, 'call', k); return k === 'play' ? Promise.resolve() : undefined; };
      for (const [C, l] of [[Element, ['requestFullscreen', 'webkitRequestFullscreen']], [HTMLElement, ['showPopover', 'hidePopover', 'togglePopover']], [HTMLDialogElement, ['show', 'showModal', 'close']]]) for (const k of l) if (k in C.prototype) C.prototype[k] = function () { thing(this, 'call', k); return /Fullscreen/.test(k) ? Promise.resolve() : undefined; };
      document.exitFullscreen = async () => { thing(document, 'call', 'exitFullscreen'); }; for (const k of ['fullscreenElement', 'webkitFullscreenElement']) Object.defineProperty(document, k, { configurable: true, get: () => { const i = thing(document, 'get', k); return typeof i === 'number' ? wrap(i) : null; } });
    }
  }
