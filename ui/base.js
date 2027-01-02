'use strict';
const TAURI = window.__TAURI__;
const api = async (method, args = {}) => {
  if (TAURI) return TAURI.core.invoke('api', { method, args });
  const r = await fetch('/api', { method: 'POST', body: JSON.stringify({ method, args }) });
  const j = await r.json();
  if (j.err) throw j.err;
  return j.ok;
};

const $ = s => document.querySelector(s);
const S = { lib: [], plats: [], set: {}, wish: [], subs: {}, run: new Set(), busy: new Set(), linking: new Set(), st: {}, box: {} };
const LANGS = {
  de: 'Deutsch',
  en: 'English',
  fr: 'Français',
  es: 'Español',
  it: 'Italiano',
  pt: 'Português (Brasil)',
  pl: 'Polski',
  nl: 'Nederlands',
  cs: 'Čeština',
  tr: 'Türkçe',
  ru: 'Русский',
  uk: 'Українська',
  ja: '日本語',
  ko: '한국어',
  zh: '简体中文',
  ar: 'العربية',
  he: 'עברית',
};
const LANG = () => S.set.lang || 'de';
const fill = (t, a) => t.replace(/\{(\d)\}/g, (_, i) => a[i]);
const X = (s, ...a) => ({ k: s.reduce((o, p, i) => `${o}{${i - 1}}${p}`), a });
const T = (de, en) => (LANG() === 'de' ? de : en.k ? fill(S.words?.[en.k] || en.k, en.a) : S.words?.[en] || en);
const N = (n, de, dem, en, enm) => {
  const f = S.words?.[`${en}|${enm}`];
  if (f) return fill(f[new Intl.PluralRules(loc()).select(n)] || f.other, [num(n)]);
  return LANG() === 'de' ? plural(n, de, dem) : plural(n, en, enm);
};

function h(tag, props, ...kids) {
  const [name, ...cls] = tag.split('.');
  const e = document.createElement(name || 'div');
  if (cls.length) e.className = cls.join(' ');
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'style') for (const [a, b] of Object.entries(v)) e.style.setProperty(a, b);
    else if (k === 'class') e.className += ' ' + v;
    else if (k in e && k !== 'list') e[k] = v;
    else e.setAttribute(k, v);
  }
  e.append(...kids.flat(9).filter(x => x != null && x !== false));
  return e;
}
const ICONS = {
  back: 'M15 5l-7 7 7 7',
  fwd: 'M9 5l7 7-7 7',
  find: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14M16.2 16.2L21 21',
  plus: 'M12 5v14M5 12h14',
  sync: 'M20 11a8 8 0 0 0-14.3-4L3.5 9.2M3.5 4v5.2h5.2M4 13a8 8 0 0 0 14.3 4l2.2-2.2M20.500 20v-5.200h-5.200',
  list: 'M9 6h11M9 12h11M9 18h11M4.500 6h.01M4.500 12h.01M4.500 18h.01',
  star: 'M12 3.500l2.600 5.400 5.900.8-4.300 4.100 1 5.900-5.200-2.800-5.200 2.800 1-5.900-4.300-4.100 5.900-.8z',
  close: 'M6 6l12 12M18 6L6 18',
  info: 'M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17M12 11v5.500M12 7.700h.01',
  series: 'M4 6h3v13H4zM10 6h3v13h-3zM16.200 6.500l2.900-.8 3 12.600-2.900.8z',
  dlc: 'M4 9h16v11H4zM8.500 9V4.500h7V9M12 11.500v6M9 14.500h6',
  folder: 'M3 5.500h6.500l2 2.500H21v11H3z',
  play: 'M7 4.500l12.500 7.500L7 19.500z',
  gear: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5M9 14.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5',
  dice: 'M5 4h14a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1M8.500 8.500h.01M15.500 8.500h.01M12 12h.01M8.500 15.500h.01M15.500 15.500h.01',
  sofa: 'M3 5h18v11H3zM8 20h8',
  pen: 'M4 20l1-4L16.500 4.500l3 3L8 19zM14 7l3 3',
  check: 'M5 12.500l4.500 4.500L19 7.500',
  users:
    'M9 11a3.500 3.500 0 1 0 0-7 3.500 3.500 0 0 0 0 7M2.500 20c.5-4 3-6 6.500-6s6 2 6.500 6M16 4.500a3.500 3.500 0 0 1 0 6.200M18 14.500c2 .8 3.200 2.600 3.500 5.500',
  image: 'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15.500 9h.01',
  news: 'M4 5h13v14H6a2 2 0 0 1-2-2zM17 9h3v8a2 2 0 0 1-2 2M7 9h7M7 12.500h7M7 16h4',
  gift: 'M4 9h16v11H4zM12 9v11M4 13h16M12 9c-5 0-5-5-2.500-5S12 9 12 9s0-5 2.500-5S17 9 12 9',
  bell: 'M6 16.500V11a6 6 0 0 1 12 0v5.500l1.500 2h-15zM10 21h4',
  key: 'M8 12a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7M10.500 13L19 4.500M16 7.500l2.500 2.500',
  cal: 'M4 6h16v14H4zM4 10.500h16M8.500 3.500v4M15.500 3.500v4',
  clock: 'M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17M12 7.500V12l3 2',
  sound: 'M4 9.500v5h3.500l5 4v-13l-5 4zM16 9a4.500 4.500 0 0 1 0 6M18.500 6.500a8 8 0 0 1 0 11',
  mute: 'M4 9.500v5h3.500l5 4v-13l-5 4zM16.500 9.500l5 5M21.500 9.500l-5 5',
  film: 'M4 5h16v14H4zM8.500 5v14M15.500 5v14M4 9.700h4.500M4 14.300h4.500M15.500 9.700H20M15.500 14.300H20',
  disc: 'M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17M12 9.500a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5',
  swap: 'M4 8h14l-3.500-3.500M20 16H6l3.500 3.500',
};

function ico(name) {
  const N = 'http://www.w3.org/2000/svg',
    e = document.createElementNS(N, 'svg'),
    d = document.createElementNS(N, 'path');
  e.setAttribute('viewBox', '0 0 24 24');
  e.setAttribute('class', 'ico ' + name);
  e.setAttribute('aria-hidden', 'true');
  d.setAttribute('d', ICONS[name]);
  e.append(d);
  return e;
}
const find = input => h('div.find', {}, ico('find'), input);
const safeImg = u => (typeof u === 'string' && /^(https:\/\/|data:image\/(jpeg|png|webp);base64,)/.test(u) ? u : null);

const local = u => (/^https:/.test(u || '') ? (TAURI ? 'http://bild.localhost/netz?u=' : '/netz?u=') + encodeURIComponent(u) : u);
const fleeting = u => local(u).replace('/netz?', '/live?');
const bare = new Set(),
  DUD = new Set();

function pic(urls, none, props) {
  const all = [...new Set(urls.map(safeImg).filter(Boolean))],
    live = all.filter(u => !DUD.has(u)),
    own = live.length ? live : all,
    l = own.map(local);
  if (!l.length) return none();
  let i = 0;
  const e = h('img', { ...props, src: l[0], loading: 'lazy', alt: '', draggable: false });
  e.addEventListener('error', () => {
    if (i + 1 === own.length && !bare.has(own[0])) {
      bare.add(own[0]);
      l.push(...own);
    }
    if (++i < l.length) e.src = l[i];
    else e.replaceWith(none());
  });
  e.addEventListener('load', () => fine(e));
  return e;
}

let lit = '';

function light(urls) {
  const box = $('#light'),
    l = (urls || []).map(safeImg).filter(Boolean).map(local),
    key = l[0] || '';
  if (key === lit) return;
  lit = key;
  const swap = c => {
    for (const o of box.children) {
      o.className = '';
      setTimeout(() => o.remove(), 800);
    }
    if (c) {
      box.append(c);
      void c.offsetWidth;
      c.className = 'on';
    }
  };
  if (!l.length) return swap();
  const img = new Image();
  let i = 0;
  img.onerror = () => {
    if (lit === key && ++i < l.length) img.src = l[i];
    else if (lit === key) swap();
  };
  img.onload = () => {
    if (lit !== key) return;
    const c = h('canvas', { width: 160, height: 100 }),
      x = c.getContext('2d');
    x.filter = 'blur(18px) saturate(1.5)';
    x.drawImage(img, -30, -30, 220, 160);
    x.filter = 'none';
    x.globalAlpha = 0.8;
    x.globalCompositeOperation = 'luminosity';
    x.fillStyle = document.documentElement.style.colorScheme === 'light' ? '#d4d4d4' : '#424242';
    x.fillRect(0, 0, 160, 100);
    swap(c);
  };
  img.src = l[0];
}
const sized = t => ({ '--fit': t.length < 24 ? 1 : t.length < 40 ? 0.84 : 0.7 });
const artwork = g => {
  const better = async x => {
    const a = !g.own?.hero && (await wideOf(g));
    if (a && !a.low && x.isConnected) x.replaceWith(h('img', { src: local(a.u), alt: '', draggable: false }));
    return x;
  };
  const e = pic([...heroes(g), ...covers(g)], () => {
    const d = h('div.plain', { style: colorOf(g) });
    setTimeout(better, 0, d);
    return d;
  });
  if (e.tagName === 'IMG') {
    e.loading = 'eager';
    e.addEventListener('load', () => e.classList.toggle('low', e.naturalWidth < 800) && better(e));
  }
  return e;
};

function clean(html) {
  const ok = new Set(['P', 'BR', 'UL', 'OL', 'LI', 'B', 'STRONG', 'I', 'EM', 'U', 'H1', 'H2', 'H3', 'H4', 'HR']);
  const out = h('div.html');
  const walk = (from, to) => {
    for (const n of from.childNodes) {
      if (n.nodeType === 3) to.append(n.data);
      else if (n.nodeType === 1) {
        if (['SCRIPT', 'STYLE', 'IFRAME', 'VIDEO', 'OBJECT', 'TEMPLATE'].includes(n.tagName)) continue;
        if (n.tagName === 'IMG') {
          const s = safeImg(n.getAttribute('src'));
          if (s) to.append(h('img', { src: local(s), loading: 'lazy', alt: '' }));
          continue;
        }
        let t = to;
        if (ok.has(n.tagName)) {
          t = document.createElement(n.tagName === 'H1' ? 'H2' : n.tagName);
          to.append(t);
        }
        walk(n, t);
      }
    }
  };
  walk(new DOMParser().parseFromString(html || '', 'text/html').body, out);
  return out;
}
const decode = s => new DOMParser().parseFromString(s || '', 'text/html').body.textContent;

function toast(text, bad) {
  const t = h('div.toast' + (bad ? '.bad' : ''), {}, String(text));
  const box = $('#toasts');
  box.append(t);
  box.popover = 'manual';
  if (box.matches(':popover-open')) box.hidePopover();
  box.showPopover();
  setTimeout(() => t.remove(), bad ? 9000 : 4500);
}
const guard =
  f =>
  async (...a) => {
    try {
      return await f(...a);
    } catch (e) {
      toast(e?.message || e, true);
    }
  };

const once = f =>
  guard(async e => {
    const b = e.currentTarget;
    if (b.dataset.busy) return;
    b.dataset.busy = 1;
    try {
      return await f(e);
    } finally {
      delete b.dataset.busy;
    }
  });

function dialog(title, body, buttons) {
  let busy = false;
  const d = h(
    'dialog',
    { 'aria-label': title },
    h('h2', {}, title),
    body,
    h(
      'div.end',
      {},
      buttons.map(([t, f, c]) =>
        h(
          'button.btn',
          {
            type: 'button',
            class: c,
            onclick: guard(async () => {
              if (!f) return d.close();
              if (busy) return;
              busy = true;
              try {
                if ((await f()) !== false) d.close();
              } finally {
                busy = false;
              }
            }),
          },
          t
        )
      )
    )
  );
  d.addEventListener('close', () => d.remove());
  document.body.append(d);
  d.showModal();
  return d;
}
const NORMS = new Map();
const norm = t => {
  let k = NORMS.get(t);
  if (k === undefined) {
    if (NORMS.size > 30000) NORMS.clear();
    NORMS.set(t, (k = plain_(t)));
  }
  return k;
};
const plain_ = t => {
  let w = t
    .toLowerCase()
    .replace(/™|®|©|\(tm\)|\(r\)|’|'/g, '')
    .replace(/&/g, ' and ')
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
  for (const s of ['standard edition', 'windows edition', 'pc edition', 'for windows 10', 'for windows', 'windows 10', 'pc', 'windows']) {
    const p = s.split(' ');
    if (w.length > p.length && w.slice(-p.length).join(' ') === s) w = w.slice(0, -p.length);
  }
  return w.length ? w.join(' ') : t.trim().toLowerCase();
};
const COINS = new Map();
const amount = (n, c = S.set.currency) => {
  const k = loc() + (c || 'EUR');
  if (!COINS.has(k)) COINS.set(k, new Intl.NumberFormat(loc(), { style: 'currency', currency: c || 'EUR' }));
  return COINS.get(k).format(n);
};
const cash = (n, c) => new Intl.NumberFormat(loc(), { style: 'currency', currency: c || S.set.currency || 'EUR', maximumFractionDigits: 0 }).format(n);
const worth = (n, c) => {
  if (n == null || !c || c === S.set.currency) return n;
  const x = (n / S.rates?.[c]) * S.rates?.[S.set.currency];
  return Number.isFinite(x) ? x : null;
};
const steps = () => {
  const f = S.rates?.[S.set.currency] || 1,
    nice = v => {
      const e = 10 ** Math.floor(Math.log10(v));
      return [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].map(x => x * e).reduce((a, b) => (Math.abs(b - v) < Math.abs(a - v) ? b : a));
    };
  return f > 0.6 && f < 1.6 ? [5, 10, 20, 30, 50] : [...new Set([5, 10, 20, 30, 50].map(v => nice(v * f)))];
};
const about = (n, c) => (n > 0 && c && c !== S.set.currency && worth(n, c) ? `≈ ${amount(worth(n, c))}` : '');
const words = async () => {
  S.lands ||= await api('lands');
  if (S.told !== LANG()) [S.words, S.told] = [await api('words'), LANG()];
  api('rates').then(
    r => {
      const first = !S.rates;
      S.rates = r;
      const v = hist[pos];
      if (first && v?.view === 'profile' && ['money', 'year'].includes(v.arg)) redo();
    },
    () => {}
  );
};
const money = (n, c) => (n === 0 ? T('Kostenlos', 'Free') : amount(n, c));
const ltr = t => (['ar', 'he'].includes(LANG()) ? `\u2066${t}\u2069` : t);
const hours = m => ltr(m < 1 ? '–' : m < 60 ? m + ' min' : (m / 60).toLocaleString(loc(), { maximumFractionDigits: m < 6000 ? 1 : 0 }) + ' h');
const dateOf = s => {
  const d = new Date(s * 1000);
  return s % 86400 ? d : new Date(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate());
};
const day = s => (s ? dateOf(s).toLocaleDateString(loc(), { day: 'numeric', month: 'short', year: 'numeric' }) : '–');
const size = b => {
  if (!b) return '–';
  const big = b >= 2 ** 30 / 10;
  return ltr((b / 2 ** (big ? 30 : 20)).toLocaleString(loc(), { maximumFractionDigits: 1 }) + (big ? ' GB' : ' MB'));
};
const num = n => Math.round(n).toLocaleString(loc());
const loc = () => `${LANG()}-${S.set.country || 'DE'}` + (LANG() === 'ar' ? '-u-ca-gregory-nu-latn' : '');
const pct = (a, b) => (b ? Math.round((a / b) * 100) : 0);
const dkey = t => {
  const d = new Date(t * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};
const plural = (n, a, b) => `${num(n)} ${n === 1 ? a : b}`;
const label = (n, ...w) =>
  N(n, ...w)
    .replace(num(n), '')
    .trim();
const games_ = n => N(n, 'Spiel', 'Spiele', 'game', 'games');

{
  const tip = h('div.tip', { role: 'tooltip' });
  let wait;
  const showTip = e => {
    const x = e.target.closest?.('[data-tip]');
    clearTimeout(wait);
    if (!x || x.dataset.wait) tip.remove();
    if (x?.dataset.wait) wait = setTimeout(() => x.isConnected && put(x), 450);
    else if (x) put(x);
  };
  const put = x => {
    tip.textContent = x.dataset.tip;
    document.body.append(tip);
    const r = x.getBoundingClientRect(),
      w = tip.offsetWidth,
      up = r.top - tip.offsetHeight - 8,
      down = r.bottom + 8,
      y = x.dataset.wait && down + tip.offsetHeight < innerHeight ? 0 : up;
    tip.style.left = Math.min(innerWidth - w - 8, Math.max(8, r.left + r.width / 2 - w / 2)) + 'px';
    tip.style.top = (y < 8 ? down : y) + 'px';
  };
  addEventListener('pointerover', showTip);
  addEventListener('focusin', showTip);
  addEventListener('scroll', () => tip.remove(), true);
  addEventListener('click', () => {
    clearTimeout(wait);
    tip.remove();
  });
}
const now = () => Date.now() / 1000;
const typing = () => document.activeElement?.matches('input:not([type=checkbox]),textarea,select') || !!document.querySelector('dialog[open]');
const calm = () => !typing() && !MARK.on;
const redo = () => (calm() ? again() : (S.stale = true));
const catchUp = wait => setTimeout(() => S.stale && calm() && again(), wait);
const again = () => {
  hist[pos].top = $('#main .scroll')?.scrollTop;
  render(true);
};
const loadWish = async () => {
  [S.wish, S.folders] = await Promise.all([api('wishlist'), api('wish_folders')]);
};
const openUrl = url => {
  if (S.sofa) toast(T('Öffnet sich im Browser, dort brauchst du Maus oder Tastatur', 'Opens in your browser, where you need a mouse or keyboard'));
  return api('open', { url });
};
const steamImg = (id, file = 'header.jpg') => `https://shared.steamstatic.com/store_item_assets/steam/apps/${id}/${file}`;
const save = guard(async set => {
  S.set = await api('settings', { set });
  if (['lang', 'country', 'currency'].some(k => k in set)) await words();
});
const opt = (t, d, ctl) => h('div.opt', {}, h('div', {}, t, d && h('div.muted', {}, d)), ctl);
const check = (k, t, d, then, off) =>
  opt(
    t,
    d,
    h('input', {
      type: 'checkbox',
      checked: off ? S.set[k] === true : S.set[k] !== false,
      'aria-label': t,
      onchange: async e => {
        await save({ [k]: e.target.checked });
        await then?.();
      },
    })
  );

function segment(opts, val, on) {
  const seg = h(
    'div.seg',
    { role: 'group' },
    opts.map(([v, t]) =>
      h(
        'button',
        {
          type: 'button',
          class: v === val ? 'on' : '',
          'aria-pressed': String(v === val),
          onclick: e => {
            for (const b of seg.children) {
              b.classList.toggle('on', b === e.currentTarget);
              b.setAttribute('aria-pressed', String(b === e.currentTarget));
            }
            on(v);
          },
        },
        t
      )
    )
  );
  return seg;
}

let hist = [],
  pos = -1;

function go(view, arg, replace) {
  if (pos >= 0) hist[pos].top = $('#main .scroll')?.scrollTop;
  if (replace) hist[pos] = { view, arg };
  else {
    hist = hist.slice(0, pos + 1);
    hist.push({ view, arg });
    pos++;
  }
  render();
}
const step = d => {
  if (hist[pos + d]) {
    hist[pos].top = $('#main .scroll')?.scrollTop;
    pos += d;
    render(true);
  }
};

let stop = [];
