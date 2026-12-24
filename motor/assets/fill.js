/* SPDX-License-Identifier: GPL-3.0-only | Copyright (C) 2026 Ozispro */
(() => {
  // Sayfa bu arada değiştiyse parola hiç okunmadan çıkılır
  const l = location, h = __HOST__;
  if (l.hostname !== h && l.hostname !== 'www.' + h || __TLS__ && l.protocol !== 'https:') return;
  const user = __USER__, pass = __PASS__;
  const seen = (e) => e.getClientRects().length && !e.disabled && !e.readOnly;
  const put = (e, v) => { e.focus(); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, v); for (const t of ['input', 'change']) e.dispatchEvent(new Event(t, { bubbles: true })); };
  const all = [...document.querySelectorAll('input')].filter(seen);
  const p = all.find((e) => e.type === 'password' && e.autocomplete !== 'new-password');
  const texts = all.filter((e) => ['text', 'email', 'tel'].includes(e.type));
  const named = (l) => l.find((e) => /user|email|login|kullan|e-?posta|telefon|phone/i.test([e.autocomplete, e.name, e.id, e.placeholder].join(' ')));
  const before = p ? texts.filter((e) => (!p.form || e.form === p.form) && e.compareDocumentPosition(p) & 4) : texts;
  const u = p ? named(before) || before.pop() : named(before);
  if (u) put(u, user);
  if (p) put(p, pass);
})();
