const PAD = { dev: 'key', el: null, sig: '', rect: null, own: null, want: null, held: {}, at: {}, free: {}, moved: 0 };
const GLYPH = () => ({
  key: { a: 'Enter', b: 'Esc', x: 'X', y: 'Y', lb: 'Q', rb: 'E', lt: T('Bild ↑', 'PgUp'), rt: T('Bild ↓', 'PgDn'), start: 'M', u: '↑', d: '↓' },
  xbox: { a: 'A', b: 'B', x: 'X', y: 'Y', lb: 'LB', rb: 'RB', lt: 'LT', rt: 'RT', start: '☰', u: '↑', d: '↓' },
  ps: { a: '✕', b: '○', x: '□', y: '△', lb: 'L1', rb: 'R1', lt: 'L2', rt: 'R2', start: '☰', u: '↑', d: '↓' },
});
const REACH = 'button,a[href],input:not([type=file]),select,textarea,video,[tabindex="0"]';
const TYPED = e => e?.matches?.('textarea,input:not([type=checkbox],[type=radio],[type=range],[type=color],[type=file],[type=button])');

const full = on => {
  const zoom = on ? Math.min(3, Math.max(1, screen.height / 760)) * (S.set.sofa_size || 1) : 1;
  if (TAURI) return TAURI.core.invoke('fullscreen', { on, zoom }).catch(() => {});
  if (on) return document.documentElement.requestFullscreen?.().catch(() => {});
  if (document.fullscreenElement) document.exitFullscreen();
};
function enterSofa() {
  if (S.sofa) return;
  S.sofa = true;
  full(true);
  if (hist[pos].view === 'library') hist[pos] = { view: 'sofa' };
  render();
  cancelAnimationFrame(PAD.raf);
  poll();
  PAD.beat = setInterval(heartbeat, 180);
}
function leaveSofa() {
  S.sofa = MT.sofa = false;
  full(false);
  cancelAnimationFrame(PAD.raf);
  clearInterval(PAD.beat);
  PAD.el?.classList.remove('padon');
  PAD.el = null;
  document.body.classList.remove('still');
  hist = hist.map(x => (x.view === 'sofa' ? { view: 'library' } : x));
  render();
}
const toggleSofa = () => (S.sofa ? leaveSofa() : enterSofa());

const scopeOf = () => [...document.querySelectorAll('dialog[open]')].at(-1) || (!$('#notes').hidden ? $('#notes') : MT.sofa ? $('#mates') : $('#main'));
const seen_ = e =>
  !e.disabled &&
  e.tabIndex >= 0 &&
  e.getClientRects().length > 0 &&
  !e.closest('.heat,[aria-hidden=true]') &&
  e.checkVisibility?.({ visibilityProperty: true }) !== false;
const reach = box => [...box.querySelectorAll(REACH)].filter(seen_);
const sigOf = e => `${e.tagName}|${(e.getAttribute('aria-label') || e.placeholder || e.textContent || e.className).trim().slice(0, 90)}`;

function aim(e, still) {
  PAD.el?.classList.remove('padon');
  PAD.el = e;
  if (!e) return;
  e.classList.add('padon');
  e.focus({ preventScroll: true });
  PAD.sig = sigOf(e);
  PAD.rect = e.getBoundingClientRect();
  if (scopeOf() === $('#main') && hist[pos]) {
    hist[pos].focus = PAD.sig;
    PAD.main = { sig: PAD.sig, rect: PAD.rect };
  }
  if (!still) e.scrollIntoView({ block: PAD.rect.height > innerHeight * 0.55 ? 'nearest' : 'center', inline: 'nearest', behavior: 'smooth' });
}
function landing(back) {
  PAD.el?.classList.remove('padon');
  PAD.el = PAD.rect = PAD.main = null;
  const css = {
    store: '.feature',
    browse: '.tiles .tile,.brows .brow',
    detail: '.thumbs button,.buy .btn',
    profile: '.ptabs .on',
    settings: '.set>nav .on',
    wishlist: '.fcard',
    library: '.show .btn',
  }[hist[pos].view];
  PAD.want = back && hist[pos].focus ? { sig: hist[pos].focus, till: performance.now() + 4000 } : css ? { css, till: performance.now() + 5000 } : null;
  PAD.sig = '';
  hints();
}
function heartbeat() {
  if (!S.sofa || PAD.own?.live()) return;
  const box = scopeOf(),
    ok = PAD.el?.isConnected && seen_(PAD.el) && (box.contains(PAD.el) || (box === $('#main') && $('#top').contains(PAD.el)));
  if (PAD.want) {
    const fresh = PAD.want.css,
      e = reach(box).find(x => (PAD.want.css ? x.matches(PAD.want.css) : sigOf(x) === PAD.want.sig));
    if (e || performance.now() > PAD.want.till) PAD.want = null;
    if (e) return aim(e, fresh && inView_(e.getBoundingClientRect()));
  }
  if (ok) return;
  const l = reach(box);
  if (!l.length) return;
  const wasHere = PAD.box === box,
    { sig, rect } = wasHere ? PAD : (box === $('#main') && PAD.main) || {};
  const nearest = l =>
    rect &&
    l
      .map(x => [x, x.getBoundingClientRect()])
      .sort((a, b) => Math.hypot(a[1].x - rect.x, a[1].y - rect.y) - Math.hypot(b[1].x - rect.x, b[1].y - rect.y))[0]?.[0];
  const known = sig && (nearest(l.filter(x => sigOf(x) === sig)) || nearest(l));
  const start = box.querySelector('[data-first],.pick .on') || box.querySelector('.show .do .btn,.buy .btn,.end .pri');
  PAD.box = box;
  const to = known || (start && seen_(start) ? start : l[0]);
  aim(to, box === $('#main') && inView_(to.getBoundingClientRect()));
}

const inView_ = r => r.bottom > 0 && r.top < innerHeight;
function nextTo(dir, c, l, wide) {
  const flat = dir === 'l' || dir === 'r',
    mx = c.left + c.width / 2,
    my = c.top + c.height / 2;
  let best = null,
    low = Infinity;
  for (const e of l) {
    if (e === PAD.el) continue;
    const r = e.getBoundingClientRect(),
      x = r.left + r.width / 2,
      y = r.top + r.height / 2,
      gx = Math.max(0, r.left - c.right, c.left - r.right),
      gy = Math.max(0, r.top - c.bottom, c.top - r.bottom);
    let s;
    if (flat) {
      if (dir === 'r' ? x <= mx + 2 || r.left < c.left + 2 : x >= mx - 2 || r.right > c.right - 2) continue;
      if (gy > (wide ? 140 : 26)) continue;
      s = gx + gy * 5 + Math.abs(y - my) * 0.3;
    } else {
      if (dir === 'd' ? r.top < c.bottom - Math.min(8, c.height / 3) || y <= my : r.bottom > c.top + Math.min(8, c.height / 3) || y >= my) continue;
      s = gy + gx * 1.3 + Math.abs(r.left - c.left) * 0.04;
    }
    if (s < low) {
      low = s;
      best = e;
    }
  }
  return best || !flat || wide ? best : nextTo(dir, c, l, true);
}
function glide(by) {
  const s = scopeOf(),
    box =
      s === $('#main')
        ? $('#main .scroll')
        : [s, ...s.querySelectorAll('*')].find(e => e.scrollHeight > e.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(e).overflowY));
  if (!box) return false;
  const was = box.scrollTop,
    to = Math.max(0, Math.min(box.scrollHeight - box.clientHeight, was + by));
  box.scrollTo({ top: to, behavior: 'smooth' });
  return Math.abs(to - was) > 4;
}
function roam(dir) {
  const box = scopeOf(),
    el = PAD.el;
  PAD.want = null;
  if (box.matches('dialog.full'))
    return box.dispatchEvent(new KeyboardEvent('keydown', { key: { l: 'ArrowLeft', r: 'ArrowRight', u: 'ArrowUp', d: 'ArrowDown' }[dir], bubbles: true }));
  if (el?.type === 'range' && (dir === 'l' || dir === 'r')) {
    const n = Math.max(1, Math.round((el.max - el.min) / (el.step || 1) / 25));
    dir === 'l' ? el.stepDown(n) : el.stepUp(n);
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return;
  }
  const top = $('#top').contains(el),
    fresh = performance.now() - PAD.moved < 500,
    r = el?.isConnected && el.getBoundingClientRect(),
    here = r && (top || fresh || inView_(r)),
    c = here ? r : new DOMRect(innerWidth * 0.2, dir === 'u' ? innerHeight : 60, innerWidth * 0.2, 0),
    e = nextTo(dir, top && dir === 'd' ? new DOMRect(r.left, r.top, r.width, r.height) : c, reach(top && dir !== 'd' ? $('#top') : box));
  const far = e && !top && (dir === 'd' ? e.getBoundingClientRect().top - innerHeight : -e.getBoundingClientRect().bottom) > innerHeight * 0.3;
  if (e && !far) {
    PAD.moved = performance.now();
    return aim(e);
  }
  if (dir === 'l' || dir === 'r') return;
  if (glide((dir === 'd' ? 0.6 : -0.6) * innerHeight) || dir === 'd' || box !== $('#main') || top) return;
  aim(nextTo('u', c, reach($('#top'))) || reach($('#top'))[0], true);
}

const fire_ = (e, ...names) => names.forEach(n => e.dispatchEvent(new Event(n, { bubbles: true })));
function press_() {
  const e = PAD.el,
    box = scopeOf();
  if (box.matches('dialog.full')) return box.close();
  if (!e?.isConnected) return;
  if (e.tagName === 'SELECT')
    return choose(
      e.getAttribute('aria-label') || e.closest('.opt,label')?.querySelector('div,span')?.firstChild?.textContent || T('Auswählen', 'Choose'),
      [...e.options].filter(o => !o.disabled).map(o => [o.value, o.textContent, o.selected]),
      v => {
        e.value = v;
        fire_(e, 'input', 'change');
      }
    );
  if (e.type === 'color') return tint(e);
  if (e.tagName === 'VIDEO') return e.paused ? e.play().catch(() => {}) : e.pause();
  if (TYPED(e)) return board(e);
  e.click();
}
function choose(title, l, done) {
  const d = dialog(
    title,
    h(
      'div.pick',
      {},
      l.map(([v, t, on]) =>
        h(
          'button',
          {
            class: on ? 'on' : '',
            autofocus: !!on,
            onclick: () => {
              d.close();
              done(v);
            },
          },
          h('span', {}, t),
          on ? ico('check') : ''
        )
      )
    ),
    [[T('Abbrechen', 'Cancel')]]
  );
}
function tint(e) {
  const hsl = (a, s, b) => {
    const f = n => {
      const k = (n + a / 30) % 12;
      return Math.round(255 * (b - s * Math.min(b, 1 - b) * Math.max(-1, Math.min(k - 3, 9 - k, 1))))
        .toString(16)
        .padStart(2, '0');
    };
    return '#' + f(0) + f(8) + f(4);
  };
  const l = [
    ...[0.08, 0.2, 0.4, 0.6, 0.8, 0.96].flatMap(b => [hsl(210, 0.12, b), hsl(200, 0.4, b)]),
    ...[0.72, 0.55, 0.38].flatMap(b => [...Array(12)].map((_, i) => hsl(i * 30, 0.8, b))),
  ];
  const d = dialog(
    T('Farbe wählen', 'Pick a colour'),
    h(
      'div.tints',
      {},
      l.map(c =>
        h('button', {
          class: c === e.value ? 'on' : '',
          'aria-label': c,
          style: { background: c },
          onclick: () => {
            d.close();
            e.value = c;
            fire_(e, 'input', 'change');
          },
        })
      )
    ),
    [[T('Abbrechen', 'Cancel')]]
  );
}

function board(e) {
  const date = e.type === 'date',
    digits = date || e.type === 'number',
    rows = {
      de: ['1234567890', 'qwertzuiopü', 'asdfghjklöä', 'yxcvbnm,.-ß'],
      fr: ['1234567890', 'azertyuiop', 'qsdfghjklm', 'wxcvbnéèç-'],
      ru: ['1234567890', 'йцукенгшщзхъ', 'фывапролджэ', 'ячсмитьбюё-'],
      uk: ['1234567890', 'йцукенгшщзхї', 'фівапролджє', 'ячсмитьбюґ-'],
      pl: ['1234567890', 'qwertyuiopó', 'asdfghjklłą', 'zxcvbnmężć-'],
      tr: ['1234567890', 'qwertyuıopğü', 'asdfghjklşi', 'zxcvbnmöç-'],
      es: ['1234567890', 'qwertyuiop', 'asdfghjklñ', 'zxcvbnm,.-'],
    }[LANG()] || ['1234567890', 'qwertyuiop', 'asdfghjkl', 'zxcvbnm,.-'],
    signs = ['1234567890', '!?"\'@#&%/\\', '()[]+*=_:;', '€$<>|~°²³-'],
    out = h('output'),
    keys = h('div.kboard');
  let text = date ? e.value.split('-').reverse().join('.') : e.value,
    up = false,
    alt = false;
  const show = () => out.replaceChildren(text || h('span.muted', {}, date ? T('TT.MM.JJJJ', 'DD.MM.YYYY') : e.placeholder || ''), h('i'));
  const add = c => {
    text += up ? c.toUpperCase() : c;
    if (up) {
      up = false;
      draw();
    }
    show();
  };
  const del = () => {
    text = [...text].slice(0, -1).join('');
    show();
  };
  const done = () => {
    let v = text;
    if (date && text) {
      const m = text.match(/^(\d{1,2})\D(\d{1,2})\D(\d{4})$/);
      if (!m) return toast(T('Bitte als TT.MM.JJJJ eingeben', 'Please enter as DD.MM.YYYY'), true);
      v = `${m[3]}-${m[2].padStart(2, '0')}-${m[1].padStart(2, '0')}`;
    }
    if (e.type === 'number') v = v.replace(',', '.');
    d.close();
    e.value = v;
    fire_(e, 'input', 'change');
    if (e.tagName !== 'TEXTAREA') e.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    e.form?.requestSubmit();
  };
  const key = (t, f, c, l) => h('button', { type: 'button', class: c, 'aria-label': l, onclick: f }, t);
  const draw = () => {
    const at = PAD.el && keys.contains(PAD.el) ? PAD.el.dataset.k : null;
    const l = digits ? ['123', '456', '789', date ? '.0' : ',0'] : alt ? signs : rows;
    keys.replaceChildren(
      ...l.map(r =>
        h(
          'div',
          {},
          [...r].map(c => key(up ? c.toUpperCase() : c, () => add(c), ''))
        )
      ),
      h(
        'div',
        {},
        !digits && key('⇧', () => ((up = !up), draw()), up ? 'wide on' : 'wide', T('Großbuchstaben', 'Capitals')),
        !digits && key(alt ? 'abc' : '#+=', () => ((alt = !alt), draw()), 'wide', T('Sonderzeichen', 'Symbols')),
        !digits && key(T('Leerzeichen', 'Space'), () => add(' '), 'space'),
        key('⌫', del, 'wide', T('Löschen', 'Delete')),
        key(T('Fertig', 'Done'), done, 'wide pri')
      )
    );
    keys.querySelectorAll('button').forEach((b, i) => (b.dataset.k = i));
    const same = at != null && keys.querySelector(`[data-k="${at}"]`);
    if (same) aim(same, true);
  };
  const d = h(
    'dialog.osk',
    {},
    h('h2', {}, e.getAttribute('aria-label') || e.placeholder || e.closest('label')?.firstChild?.textContent || T('Eingabe', 'Input')),
    out,
    keys
  );
  d.osk = { x: del, y: () => !digits && add(' '), start: done };
  d.addEventListener('close', () => d.remove());
  d.addEventListener('keydown', k => {
    if (k.key === 'Backspace') del();
    else if (k.key.length === 1 && k.key !== ' ' && !k.ctrlKey && !k.metaKey) add(k.key);
    else return;
    k.preventDefault();
    k.stopPropagation();
  });
  draw();
  show();
  keys.children[digits ? 1 : 2].children[digits ? 1 : 4].autofocus = true;
  document.body.append(d);
  d.showModal();
}

const ROOTS = ['store', 'library', 'sofa', 'profile', 'wishlist', 'settings'];
function section(d) {
  const l = NAV().map(n => n[0]),
    at = l.indexOf(rootOf(hist[pos].view)),
    to = l[(at + d + l.length) % l.length];
  if (at < 0) return;
  go(to === 'library' ? 'sofa' : to, undefined, ROOTS.includes(hist[pos].view));
}
function subtab(d) {
  const l = [...document.querySelectorAll('#main .ptabs button,#main .set>nav button')],
    at = l.findIndex(b => b.classList.contains('on'));
  if (at < 0) return glide(d * innerHeight * 0.8);
  l[(at + d + l.length) % l.length].click();
}
function goBack() {
  const box = scopeOf();
  if (box.matches('dialog')) return box.dispatchEvent(new Event('cancel', { cancelable: true })) && box.close();
  if (box.id === 'notes') return closeNotes();
  if (box.id === 'mates') return showMates(false);
  if (pos > 0 && hist[pos - 1].view !== 'setup') return step(-1);
  sofaMenu();
}
function seek() {
  const e = $('#main .tools input[type=search],#main .wtools input[type=search]:not(.calq)');
  if (e && seen_(e)) aim(e);
  board(e && seen_(e) ? e : $('#search input'));
}
function sofaMenu() {
  if (document.querySelector('dialog[open]')) return;
  const item = (i, t, f) =>
    h(
      'button',
      {
        onclick: () => {
          d.close();
          f();
        },
      },
      ico(i),
      h('span', {}, t)
    );
  const n = S.notes.filter(x => !x.read).length;
  const d = dialog(
    T('Menü', 'Menu'),
    h(
      'div.pick',
      {},
      item('find', T('Suchen', 'Search'), seek),
      item('dice', T('Was spiele ich heute?', 'What should I play today?'), () => go('today')),
      item('film', T('Trailer-Kino', 'Trailer cinema'), () => go('cinema')),
      item('list', T('Bibliothek mit Filtern', 'Library with filters'), () => go('library')),
      item('clock', T('Zeitwecker', 'Time reminder') + (S.alarm ? ` (${timeOf(S.alarm.at)})` : ''), askAlarm),
      item('bell', T('Benachrichtigungen', 'Notifications') + (n ? ` (${n})` : ''), toggleNotes),
      matesOn().length ? item('users', T('Freunde', 'Friends'), () => showMates(true)) : '',
      item('sync', T('Alle jetzt abgleichen', 'Sync all now'), syncAll),
      item('image', T('Größe der Anzeige', 'Display size'), () =>
        choose(
          T('Größe der Anzeige', 'Display size'),
          [
            [0.85, T('Klein', 'Small')],
            [1, T('Normal', 'Normal')],
            [1.2, T('Groß', 'Large')],
            [1.4, T('Sehr groß', 'Extra large')],
          ].map(([v, t]) => [v, t, v === (S.set.sofa_size || 1)]),
          async v => {
            await save({ sofa_size: v });
            full(true);
          }
        )
      ),
      item('sofa', T('Sofa-Modus verlassen', 'Leave sofa mode'), leaveSofa),
      TAURI ? item('close', T('Leikora beenden', 'Quit Leikora'), () => TAURI.core.invoke('closing', { how: 'quit' })) : ''
    ),
    [[T('Zurück', 'Back')]]
  );
}

function command(n) {
  const box = scopeOf();
  if (box.osk?.[n]) return box.osk[n]();
  if (PAD.own?.live() && PAD.own[n]) return PAD.own[n]();
  if ('lrud'.includes(n)) return roam(n);
  const inside = box !== $('#main');
  if (n === 'a') return press_();
  if (n === 'b') return goBack();
  if (n === 'lt') return inside ? glide(-innerHeight * 0.6) : subtab(-1);
  if (n === 'rt') return inside ? glide(innerHeight * 0.6) : subtab(1);
  if (inside) return;
  if (n === 'y') seek();
  if (n === 'lb') section(-1);
  if (n === 'rb') section(1);
  if (n === 'start') sofaMenu();
  if (n === 'select') toggleNotes();
}
function device(d) {
  document.body.classList.toggle('still', true);
  if (PAD.dev === d) return;
  PAD.dev = d;
  hints();
}
const clock = () => new Date().toLocaleTimeString(loc(), { hour: '2-digit', minute: '2-digit' });

function hints() {
  if (!S.sofa) return;
  const g = GLYPH()[PAD.dev],
    l = PAD.own?.hints?.() || [
      ['a', T('Auswählen', 'Select')],
      ['b', T('Zurück', 'Back')],
      ['y', T('Suchen', 'Search')],
      ['lt rt', $('#main .ptabs,#main .set>nav') ? T('Reiter', 'Tabs') : T('Blättern', 'Scroll')],
      ['lb rb', T('Bereich', 'Section')],
      ['start', T('Menü', 'Menu')],
    ];
  $('#keys').replaceChildren(
    ...l.map(([k, t]) =>
      h(
        'button',
        { tabIndex: -1, onclick: () => command(k.split(' ').at(-1)) },
        k.split(' ').map(x => h('kbd', {}, g[x])),
        t
      )
    )
  );
  $('#clock').textContent = clock();
  $('#nav').dataset.l = g.lb;
  $('#nav').dataset.r = g.rb;
}

const RAW = {};
const STICK = /stick|hotas|hosas|throttle|wheel|pedal|rudder|shifter|vjoy|virpil|vkb|t\.?16000|warthog|fanatec|moza|simagic/i;
const isPs = id => /054c|dualsense|dualshock/i.test(id) || (/wireless controller/i.test(id) && !/xbox|045e/i.test(id));
function sources() {
  const web = document.hasFocus() ? [...(navigator.getGamepads?.() || [])].filter(p => p?.connected) : [],
    good = web.filter(p => p.mapping === 'standard').map(webPad);
  for (const i in RAW) if (RAW[i]) good.push(rawPad(i, RAW[i]));
  return good.length
    ? good
    : web
        .filter(p => !STICK.test(p.id))
        .slice(0, 1)
        .map(webPad);
}
function stick(x, y) {
  const side = Math.abs(x) >= Math.abs(y);
  return { l: side && x < -0.6, r: side && x > 0.6, u: !side && y < -0.6, d: !side && y > 0.6 };
}
function webPad(p) {
  const b = i => !!p.buttons[i]?.pressed,
    [x = 0, y = 0, , ry = 0] = p.axes,
    s = stick(x, y),
    on = { l: b(14) || s.l, r: b(15) || s.r, u: b(12) || s.u, d: b(13) || s.d };
  ['a', 'b', 'x', 'y', 'lb', 'rb', 'lt', 'rt', 'select', 'start'].forEach((n, i) => (on[n] = b(i)));
  return { id: `web${p.index}`, dev: isPs(p.id) ? 'ps' : 'xbox', on, ry };
}
function rawPad(i, [m, lt, rt, x, y, ry]) {
  const s = stick(x / 32768, -y / 32768),
    on = { l: !!(m & 4) || s.l, r: !!(m & 8) || s.r, u: !!(m & 1) || s.u, d: !!(m & 2) || s.d, lt: lt > 120, rt: rt > 120 };
  Object.entries({ a: 0x1000, b: 0x2000, x: 0x4000, y: 0x8000, lb: 0x100, rb: 0x200, select: 0x20, start: 0x10 }).forEach(([n, v]) => (on[n] = !!(m & v)));
  return { id: `raw${i}`, dev: 'xbox', on, ry: -ry / 32768 };
}
function poll() {
  PAD.raf = requestAnimationFrame(poll);
  const src = sources(),
    was = PAD.free,
    t = performance.now(),
    now = {};
  PAD.free = {};
  for (const p of src) {
    const f = (PAD.free[p.id] = was[p.id] || {});
    if (Math.abs(p.ry) < 0.2) f.ry = 1;
    if (f.ry && Math.abs(p.ry) > 0.25 && scopeOf().id === 'main') {
      $('#main .scroll')?.scrollBy(0, p.ry * 22);
      device(p.dev);
      break;
    }
  }
  for (const p of src) {
    const f = (PAD.free[p.id] ??= was[p.id] || {});
    for (const n in p.on)
      if (!p.on[n]) f[n] = 1;
      else if (f[n]) now[n] ??= p.dev;
  }
  for (const n of ['l', 'r', 'u', 'd', 'a', 'b', 'x', 'y', 'lb', 'rb', 'lt', 'rt', 'select', 'start']) {
    if (!now[n]) PAD.held[n] = 0;
    else if (!PAD.held[n]) {
      PAD.held[n] = 1;
      PAD.at[n] = t + 400;
      device(now[n]);
      command(n);
    } else if (t > PAD.at[n] && (['l', 'r', 'u', 'd', 'lt', 'rt'].includes(n) || (n === 'x' && scopeOf().osk))) {
      PAD.at[n] = t + 95;
      command(n);
    }
  }
}

addEventListener('keydown', e => {
  if (!S.sofa || !e.isTrusted || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
  const typing = TYPED(document.activeElement),
    n =
      { ArrowUp: 'u', ArrowDown: 'd', Escape: 'b' }[e.key] ||
      (typing
        ? null
        : { ArrowLeft: 'l', ArrowRight: 'r', Backspace: 'b', PageUp: 'lt', PageDown: 'rt', q: 'lb', e: 'rb', m: 'start', x: 'x', y: 'y' }[
            e.key.length === 1 ? e.key.toLowerCase() : e.key
          ]);
  if (e.key === 'Enter' && (PAD.own?.live() || document.activeElement?.matches('select,input[type=color],video'))) {
    e.preventDefault();
    device('key');
    return command('a');
  }
  if (!n || (typing && document.activeElement.tagName === 'TEXTAREA' && n !== 'b')) return;
  e.preventDefault();
  device('key');
  command(n);
});
setInterval(() => {
  if (S.sofa) $('#clock').textContent = clock();
}, 10000);
addEventListener('focusin', e => {
  if (S.sofa && e.target !== PAD.el && e.target.matches?.(REACH) && scopeOf().contains(e.target) && !PAD.own?.live()) aim(e.target, true);
});
addEventListener('pointermove', e => {
  if (S.sofa && (e.movementX || e.movementY)) document.body.classList.remove('still');
});
