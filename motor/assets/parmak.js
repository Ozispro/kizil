// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
// Pardus 23'ün WebKit'i parmak için touch olaylarını gönderir, pointer olaylarını göndermez.
// Yalnız pointer dinleyen sayfalarda (PhET gibi) parmakla hiçbir şey sürüklenemez; eksik olaylar burada üretilir.
// Pointer olayını kendisi gönderen motorda hiçbir şey yapmaz.
(() => {
  if (!window.PointerEvent) return;
  const BASE = 1000, open = new Map(), on = (n, f) => addEventListener(n, f, { capture: true, passive: true });
  let native = false, ready = false, last = -1e9;
  // Motor parmağın ardından fare olayları da üretir; pointer karşılıkları sayfaya ikinci bir basış gibi görünmemeli
  const mouse = e => {
    if (!e.isTrusted) return;
    if (e.pointerType === 'touch') native = true;
    else if (!native && (open.size || performance.now() - last < 500)) e.stopImmediatePropagation();
  };
  for (const n of ['pointerdown', 'pointermove', 'pointerup', 'pointerover', 'pointerout', 'pointerenter', 'pointerleave']) on(n, mouse);

  const send = (p, name, t, down, to = p.at) => {
    const stay = name === 'pointerenter' || name === 'pointerleave';
    return to.dispatchEvent(new PointerEvent(name, {
      bubbles: !stay, cancelable: !stay && name !== 'pointercancel', composed: true, view: window,
      pointerId: p.id, pointerType: 'touch', isPrimary: p.first,
      clientX: t.clientX, clientY: t.clientY, screenX: t.screenX, screenY: t.screenY,
      width: 2 * t.radiusX || 1, height: 2 * t.radiusY || 1, pressure: down ? 0.5 : 0,
      button: name === 'pointermove' ? -1 : 0, buttons: down ? 1 : 0,
    }));
  };
  // setPointerCapture yalnız motorun bildiği parmakları kabul eder, bizimkilerde hata verir
  const patch = () => {
    const E = Element.prototype, { setPointerCapture: set, releasePointerCapture: free, hasPointerCapture: has } = E;
    E.setPointerCapture = function (id) {
      const p = open.get(id);
      if (!p) return set.call(this, id);
      p.at = this; p.held = true;
    };
    E.releasePointerCapture = function (id) {
      const p = open.get(id);
      if (!p) return free.call(this, id);
      if (p.at === this) p.held = false;
    };
    E.hasPointerCapture = function (id) {
      const p = open.get(id);
      return p ? p.held && p.at === this : has.call(this, id);
    };
  };
  // Parmak, bırakılmadıkça ilk dokunduğu öğeye bağlıdır
  const aim = (p, t) => {
    if (!p.held || !p.at.isConnected) p.at = document.elementFromPoint(t.clientX, t.clientY) || document.documentElement;
  };
  on('touchstart', e => {
    if (native || !e.isTrusted) return;
    if (!ready) { ready = true; patch(); }
    for (const t of e.changedTouches) {
      const at = t.target.nodeType === 1 ? t.target : t.target.parentElement || document.documentElement;
      const p = { id: BASE + t.identifier, at, held: true, first: !open.size };
      open.set(p.id, p);
      for (const n of ['pointerover', 'pointerenter', 'pointerdown']) send(p, n, t, n === 'pointerdown');
    }
  });
  on('touchmove', e => {
    for (const t of e.isTrusted ? e.changedTouches : []) {
      const p = open.get(BASE + t.identifier);
      if (p) { aim(p, t); send(p, 'pointermove', t, true); }
    }
  });
  const end = name => e => {
    for (const t of e.isTrusted ? e.changedTouches : []) {
      const p = open.get(BASE + t.identifier);
      if (!p) continue;
      last = performance.now();
      aim(p, t);
      const at = p.at;
      send(p, name, t, false);
      open.delete(p.id);
      for (const n of ['pointerout', 'pointerleave']) send(p, n, t, false, at);
    }
  };
  on('touchend', end('pointerup'));
  on('touchcancel', end('pointercancel'));
})();
