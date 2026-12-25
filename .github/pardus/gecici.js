(() => { if (window !== window.top) return; setTimeout(() => {
  const say = (x) => console.timeLog('? GEC ' + x), b = document.querySelector('.uikit-secondary-button_size_medium'), box = document.createElement('div');
  box.style.cssText = 'position:fixed;left:10px;top:200px;width:360px;height:300px;background:#fff;z-index:999999'; document.body.appendChild(box);
  const T = [(b, s) => {}, (b, s) => { s.style.position = 'relative'; s.style.zIndex = 1; }, (b, s) => { s.style.display = 'block'; }, (b, s) => { s.style.overflow = 'visible'; }, (b) => { b.style.borderRadius = 0; }, (b) => { b.style.transition = 'none'; },
    (b) => { b.style.background = 'none'; }, (b, s) => { s.style.margin = 0; }, (b, s) => { s.outerHTML = '<b>x</b>'; }, (b, s) => { b.style.display = 'block'; }, (b, s) => { b.style.position = 'static'; }, (b, s) => { b.className = ''; }, (b, s) => { s.removeAttribute('class'); }, (b, s) => { s.style.width = s.style.height = '30px'; }, (b, s) => { b.style.maxWidth = 'none'; },
    (b, s) => { const d = document.createElement('div'); d.className = b.className; d.appendChild(s); b.replaceWith(d); }, (b, s) => { s.style.flexShrink = 1; }, (b, s) => { b.style.padding = 0; }, (b, s) => { s.style.background = 'yellow'; }, (b, s) => { b.style.overflow = 'visible'; }];
  T.forEach((f, n) => { const c = b.cloneNode(true); const d = document.createElement('div'); d.style.cssText = 'position:absolute;left:' + (n % 7) * 50 + 'px;top:' + Math.floor(n / 7) * 50 + 'px'; box.appendChild(d); d.appendChild(c); try { f(c, c.querySelector('svg')); } catch (x) { say(n + ' ' + x); } });
  say('html ' + b.outerHTML.replace(/ d="[^"]*"/g, '').slice(0, 700));
  let m = 0; const go = (l, u) => { for (const r of l) { if (r.cssRules && !r.selectorText) go(r.cssRules, u + r.cssText.slice(0, 60) + ' » '); else if (/uikit-secondary-button|(^|[ ,>])(button|svg|path|\*)\b|::?(before|after)/.test(r.selectorText || '') && m++ < 120) say(u + r.cssText.replace(/\s+/g, ' ').slice(0, 420)); } };
  for (const S of document.styleSheets) try { go(S.cssRules, ''); } catch (_) {}
}, 8500); })();
