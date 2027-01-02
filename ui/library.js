const F = { q: '', plat: '', only: 'all', sort: 'title', list: false, view: '' };

try {
  Object.assign(F, JSON.parse(localStorage.filter || '{}'), { q: '' });
  if (F.only === 'unplayed') {
    F.only = 'all';
    F.view = 's:fresh';
  }
} catch {}
const covers = g => [g.cover, ...(g.auto || []), ...g.entries.map(e => e.cover), ...g.entries.filter(e => e.platform === 'steam').map(e => steamImg(e.id))];
const heroes = g => [g.hero, ...g.entries.map(e => e.hero), g.auto?.[1], ...g.entries.filter(e => e.platform === 'steam').map(e => steamImg(e.id))];
const colorOf = g => ({ '--c': `color-mix(in srgb, ${P(g.entries[0].platform).color} 55%, var(--panel))` });

function filtered() {
  const q = norm(F.q || ' '),
    fits = viewTest(F.view),
    l = S.lib.filter(
      g =>
        (F.only === 'hidden' ? g.hidden : !g.hidden) &&
        (!F.q || g.key.includes(q) || g.tags.some(t => t.toLowerCase().includes(F.q.toLowerCase()))) &&
        (!F.plat || g.entries.some(e => e.platform === F.plat)) &&
        (F.only !== 'installed' || g.installed) &&
        (F.only !== 'dupes' || g.entries.length > 1) &&
        fits(g)
    );
  const by = {
    last: (a, b) => b.last - a.last,
    minutes: (a, b) => b.minutes - a.minutes,
    rating: (a, b) => (b.rating || 0) - (a.rating || 0),
    time: (a, b) => (a.time || 1e9) - (b.time || 1e9),
    added: (a, b) => (S.added.get(b.key) || b.since || 0) - (S.added.get(a.key) || a.since || 0),
    size: (a, b) => Math.max(0, ...b.entries.map(e => e.size || 0)) - Math.max(0, ...a.entries.map(e => e.size || 0)),
  }[F.sort];
  return by ? [...l].sort(by) : l;
}
const dots = g => h('span.dots', {}, [...new Set(g.entries.map(e => e.platform))].map(dot));
const MARK = { on: null };
const card = g =>
  h(
    'button.card',
    {
      class: (g.installed ? '' : 'off') + (MARK.on?.has(g.key) ? ' picked' : ''),
      title: g.title,
      'aria-pressed': MARK.on ? String(MARK.on.has(g.key)) : null,
      onclick: e => (MARK.on ? MARK.flip(g, e) : go('game', g.key)),
    },
    pic(covers(g), () => h('div.nocover', { style: colorOf(g) }, g.title)),
    dots(g)
  );
const best = g => g.entries.find(e => e.installed) || g.entries.find(e => !e.console);
const verb = e => (isKey(e) ? T('Key einlösen', 'Redeem key') : e.installed ? T('Spielen', 'Play') : T('Installieren', 'Install'));

const CARDS = new Map();
const cardOf = g => {
  const old = CARDS.get(g.key),
    e = old?.g === g ? old.e : card(g);
  CARDS.delete(g.key);
  CARDS.set(g.key, { g, e });
  for (const [k, c] of CARDS) {
    if (CARDS.size <= 320) break;
    if (!c.e.isConnected && c.e !== e) CARDS.delete(k);
  }
  return paint(g, e);
};
const paint = (g, e) => {
  e.classList.toggle('picked', !!MARK.on?.has(g.key));
  MARK.on ? e.setAttribute('aria-pressed', String(MARK.on.has(g.key))) : e.removeAttribute('aria-pressed');
  return e;
};

function startBtn(g) {
  const e = best(g);
  if (S.run.has(g.key)) return h('button.btn.play', { disabled: true }, T('Läuft', 'Running'));
  return e
    ? h(
        'button.btn',
        { class: e.installed ? 'play' : 'inst', onclick: () => act(g, e, e.installed ? 'play' : 'install') },
        e.installed ? ico('play') : '',
        verb(e)
      )
    : h(
        'span.muted',
        {},
        g.entries.every(isDisc) ? T('Steht als Disc in deinem Regal', 'On your shelf as a disc') : T('Nur auf der Konsole spielbar', 'Console only')
      );
}
const stats = g => [
  h('div.stat', {}, T('Zuletzt gespielt', 'Last played'), h('b', {}, day(g.last))),
  h('div.stat', {}, T('Spielzeit', 'Playtime'), h('b', {}, hours(g.minutes))),
];

function show() {
  const all = S.lib.filter(g => !g.hidden),
    played = all.filter(g => g.last).sort((a, b) => b.last - a.last),
    inst = all.filter(g => g.installed);
  const [name, src] = played.length
    ? [T('Zuletzt gespielt', 'Recently played'), played]
    : inst.length
      ? [T('Installiert', 'Installed'), inst]
      : [T('Aus deiner Bibliothek', 'From your library'), all];
  const l = src.slice(0, 9),
    art = h('div.art'),
    info = h('div'),
    strip = h('div');
  let cur, t;
  if (!l.length) return '';
  const set = g => {
    if (g === cur) return;
    cur = g;
    const old = [...art.children],
      e = artwork(g);
    art.append(e);
    setTimeout(() => old.forEach(o => o.remove()), 560);
    info.replaceChildren(
      h('h1.title', { style: sized(g.title) }, g.title),
      h(
        'div.do',
        {},
        startBtn(g),
        h('button.btn', { style: { 'min-height': '54px' }, onclick: () => go('game', g.key) }, T('Details', 'Details')),
        stats(g),
        h('span.sp'),
        newsBtn(),
        h('button.btn', { style: { 'min-height': '54px' }, onclick: () => go('today') }, ico('dice'), T('Was spiele ich heute?', 'What should I play today?'))
      )
    );
    [...strip.children].forEach((b, i) => b.classList.toggle('on', l[i] === g));
    light([...heroes(g), ...covers(g)]);
  };
  const faces = g => {
    const [tall, wideArt] = boxOf(g),
      st = g.entries.filter(e => e.platform === 'steam').map(e => steamImg(e.id)),
      no = () => h('div.nocover', { style: colorOf(g) }, g.title);
    return [
      h('span.tall', {}, pic([tall, ...covers(g).filter(u => !/header\.jpg/.test(u || ''))], no)),
      h('span.wide', {}, pic([wideArt, ...st, ...(tall ? [] : heroes(g)), ...covers(g)], no)),
      dots(g),
    ];
  };
  const fit = Math.max(3, Math.floor((innerWidth - (F.list ? 290 : 0) - 72 - 334) / 116) + 1);
  l.length = Math.min(l.length, fit);
  strip.append(
    ...l.map(g =>
      h(
        'button',
        {
          'aria-label': g.title,
          title: g.title,
          onclick: () => go('game', g.key),
          onfocus: () => set(g),
          onmouseenter: () => {
            t = setTimeout(() => set(g), 110);
          },
          onmouseleave: () => clearTimeout(t),
        },
        faces(g)
      )
    )
  );
  const need = l.filter(g => !(g.key in S.box)).map(g => g.key);
  if (need.length)
    api('boxart', { keys: need })
      .then(r => {
        for (const k of need) S.box[k] = r[k] || null;
        l.forEach((g, i) => {
          if (r[g.key]) strip.children[i]?.replaceChildren(...faces(g));
        });
      })
      .catch(() => {});
  stop.push(() => clearTimeout(t));
  set(l[0]);
  return h('section.show', {}, art, info, h('div.strip', {}, h('h3', {}, name), strip));
}

function library(main, key, top) {
  const list = h('aside.side'),
    body = h('div.scroll'),
    out = h('section.shelf'),
    marks = h('div.marks.libmarks', { role: 'status', hidden: true }),
    box = h('div.lib', { class: F.list ? 'list' : '' }, F.list ? list : '', body);
  const row = g =>
    h(
      'button.row',
      { class: (g.installed ? 'in ' : '') + (S.run.has(g.key) ? 'run ' : '') + (g.key === key ? 'on' : ''), title: g.title, onclick: () => go('game', g.key) },
      pic(covers(g), () => h('i', { style: { background: P(g.entries[0].platform).color } })),
      h('span', {}, g.title)
    );
  let rolls = [],
    typed,
    shownNow = [],
    from_ = null,
    first_ = true;
  MARK.on = null;
  const unroll = () => {
    rolls.forEach(r => r.end());
    rolls = [];
  };
  stop.push(() => {
    MARK.on = null;
    clearTimeout(typed);
    unroll();
  });
  MARK.flip = (g, e) => {
    const l = shownNow.map(g => g.key),
      [a, b] = [l.indexOf(from_), l.indexOf(g.key)],
      add = !MARK.on.has(g.key);
    for (const k of e.shiftKey && a >= 0 ? l.slice(Math.min(a, b), Math.max(a, b) + 1) : [g.key]) MARK.on[add ? 'add' : 'delete'](k);
    from_ = g.key;
    for (const c of CARDS.values()) paint(c.g, c.e);
    drawMarks();
  };
  const markMode = on => {
    if (!on && S.stale) {
      MARK.on = null;
      return again();
    }
    MARK.on = on ? new Set() : null;
    from_ = null;
    draw();
  };
  const all_ = async (args, text) => {
    const keys = [...MARK.on];
    await api('meta_many', { keys, ...args });
    await loadLib();
    draw();
    toast(T(`${games_(keys.length)}: ${text}`, X`${games_(keys.length)}: ${text}`));
  };
  const drawMarks = () => {
    marks.hidden = !MARK.on;
    const b = $('#pickbtn');
    b?.classList.toggle('on', !!MARK.on);
    b?.setAttribute('aria-pressed', String(!!MARK.on));
    if (!MARK.on) return;
    const n = MARK.on.size,
      whole = n && n === shownNow.length,
      hand = S.lists.filter(l => !l.rule);
    const menu = (t, opts, f) =>
      h(
        'select',
        {
          disabled: !n,
          'aria-label': t,
          onchange: e => {
            const v = e.target.value;
            e.target.value = '';
            f(v);
          },
        },
        h('option', { value: '' }, t),
        opts.map(([v, x]) => h('option', { value: v }, x))
      );
    marks.replaceChildren(
      h('b', {}, T(`${n} ausgewählt`, X`${n} selected`)),
      h(
        'button.btn',
        {
          onclick: () => {
            MARK.on = new Set(whole ? [] : shownNow.map(g => g.key));
            draw();
          },
        },
        whole ? T('Keine', 'None') : T('Alle', 'All')
      ),
      menu(
        T('Status setzen', 'Set status'),
        [['-', T('Automatisch', 'Automatic')], ...['planned', 'playing', 'done', 'dropped'].map(k => [k, STATUS()[k]])],
        v =>
          all_(
            { set: { status: v === '-' ? null : v, done_at: v === 'done' ? Math.floor(now()) : null } },
            v === '-' ? T('Automatisch', 'Automatic') : STATUS()[v]
          )
      ),
      menu(T('In eine Liste', 'Add to a list'), [...hand.map(l => [l.id, l.name]), ['+', T('Neue Liste …', 'New list …')]], v => {
        const keys = [...MARK.on],
          put = guard(async l => {
            if (!l || l.rule) return;
            await saveLists(S.lists.map(x => (x.id === l.id ? { ...x, keys: [...new Set([...x.keys, ...keys])] } : x)));
            toast(T(`${games_(keys.length)} in „${l.name}“`, X`${games_(keys.length)} in “${l.name}”`));
          });
        v === '+' ? editList(null, put) : put(S.lists.find(l => l.id === v));
      }),
      h('button.btn', { disabled: !n, onclick: tagMany }, T('Tag geben', 'Add a tag')),
      h('button.btn', { disabled: !n, onclick: () => all_({ set: { favorite: true } }, T('Favoriten', 'Favourites')) }, ico('star'), T('Favorit', 'Favourite')),
      F.only === 'hidden'
        ? h('button.btn', { disabled: !n, onclick: () => all_({ set: { hidden: false } }, T('eingeblendet', 'shown again')) }, T('Einblenden', 'Unhide'))
        : h('button.btn', { disabled: !n, onclick: () => all_({ set: { hidden: true } }, T('ausgeblendet', 'hidden')) }, T('Ausblenden', 'Hide')),

      h('button.btn.pri', { onclick: () => markMode(false) }, T('Fertig', 'Done'))
    );
  };
  const tagMany = () => {
    const i = h('input', { maxLength: 40, list: 'mytags', placeholder: T('zum Beispiel „Mit Emil“', 'for example “With Emil”') });
    dialog(
      T('Tag geben', 'Add a tag'),
      h(
        'div',
        {},
        h('label', {}, T('Tag', 'Tag'), i),
        h(
          'datalist',
          { id: 'mytags' },
          [...new Set(S.lib.flatMap(g => g.tags))].map(t => h('option', { value: t }))
        )
      ),
      [
        [T('Abbrechen', 'Cancel')],
        [
          T('Hinzufügen', 'Add'),
          async () => {
            const t = i.value.trim();
            if (!t) throw T('Gib einen Tag ein', 'Enter a tag');
            await all_({ tag: t }, t);
          },
          'pri',
        ],
      ]
    );
  };
  const draw = () => {
    try {
      localStorage.filter = JSON.stringify(F);
    } catch {}
    const l = filtered(),
      fav = l.filter(g => g.favorite),
      rest = l.filter(g => !g.favorite);
    unroll();
    if (F.list) {
      const boxes = [fav, rest].map(() => h('div'));
      list.replaceChildren(
        ...(fav.length ? [h('h3', {}, `${T('Favoriten', 'Favourites')} (${fav.length})`), boxes[0]] : []),
        h('h3', {}, `${T('Spiele', 'Games')} (${rest.length})`),
        boxes[1]
      );
      for (const [i, x] of [fav, rest].entries()) {
        const made = new Map(),
          r = roll(list, boxes[i], x, g => made.get(g) || made.set(g, row(g)).get(g), 500),
          at = key && first_ ? x.findIndex(g => g.key === key) : -1;
        rolls.push(r);
        if (at >= 0) r.show(at);
      }
      first_ = false;
    }
    shownNow = l;
    if (MARK.on) MARK.on = new Set(l.map(g => g.key).filter(k => MARK.on.has(k)));
    drawMarks();
    out.classList.toggle('marking', !!MARK.on);
    if (!key) {
      const grid = h('div.grid');
      out.replaceChildren(
        F.q || F.plat || F.view || F.only !== 'all' || MARK.on ? '' : seasonRow(),
        h('h2', {}, T('Alle Spiele', 'All games'), h('small', {}, l.length)),
        l.length ? grid : h('p.muted', {}, T('Kein Spiel passt zu diesem Filter.', 'No game matches this filter.'))
      );
      if (l.length) rolls.push(roll(body, grid, l, cardOf));
    }
  };
  const listBtn = () =>
    h(
      'button.btn.icon',
      {
        class: F.list ? 'on' : '',
        title: T('Spieleliste an der Seite', 'Game list on the side'),
        'aria-pressed': String(F.list),
        onclick: () => {
          F.list = !F.list;
          try {
            localStorage.filter = JSON.stringify(F);
          } catch {}
          again();
        },
      },
      ico('list')
    );
  main.replaceChildren(box);
  if (key)
    gamePage(
      body,
      S.lib.find(g => g.key === key),
      listBtn
    );
  else if (!S.lib.length) {
    light();
    body.append(
      h(
        'div.empty',
        {},
        h(
          'div',
          {},
          h('h2', {}, T('Noch keine Spiele', 'No games yet')),
          h(
            'p.muted',
            {},
            T(
              'Installierte Spiele erscheinen nach dem ersten Abgleich von selbst. Verbinde deine Konten, um auch alle anderen zu sehen.',
              'Installed games appear after the first sync. Connect your accounts to see the rest.'
            )
          ),
          h(
            'div.do',
            { style: { 'justify-content': 'center' } },
            h('button.btn.pri', { onclick: () => go('settings', 'platforms') }, T('Konten verbinden', 'Connect accounts')),
            h('button.btn', { onclick: () => gameDialog() }, T('Spiel hinzufügen', 'Add a game'))
          )
        )
      )
    );
  } else {
    const changed = () => {
      draw();
      const y = tools.offsetTop - 76;
      if (stage && body.scrollTop < out.offsetTop - 170) body.scrollTop = Math.max(0, y);
    };
    const pick = (k, label, opts) =>
      h(
        'select',
        {
          'aria-label': label,
          onchange: e => {
            F[k] = e.target.value;
            changed();
          },
        },
        opts.map(([v, t]) => h('option', { value: v, selected: F[k] === v }, t))
      );
    const seg = segment(
      [
        ['all', T('Alle', 'All')],
        ['installed', T('Installiert', 'Installed')],
        ['dupes', T('Mehrfach', 'Duplicates')],
        ['hidden', T('Ausgeblendet', 'Hidden')],
      ],
      F.only,
      v => {
        F.only = v;
        changed();
      }
    );
    const tools = h(
      'div.tools',
      {},
      listBtn(),
      find(
        h('input', {
          type: 'search',
          placeholder: T('Bibliothek filtern', 'Filter library'),
          value: F.q,
          oninput: e => {
            F.q = e.target.value;
            clearTimeout(typed);
            typed = setTimeout(changed, 70);
          },
        })
      ),
      seg,
      h('span.sp'),
      listSelect(changed),
      pick('plat', T('Plattform', 'Platform'), [
        ['', T('Alle Plattformen', 'All platforms')],
        ...S.plats.filter(p => p.count || p.id === F.plat).map(p => [p.id, p.name]),
      ]),
      pick(
        'sort',
        T('Sortierung', 'Sort'),
        [
          ['title', T('Nach Name', 'By name')],
          ['last', T('Zuletzt gespielt', 'Recently played')],
          ['minutes', T('Spielzeit', 'Playtime')],
          ['rating', T('Meine Wertung', 'My rating')],
          ['time', T('Kürzeste zuerst', 'Shortest first')],
          ['added', T('Neu hinzugefügt', 'Recently added')],
          ['size', T('Größe', 'Size')],
        ].filter(Boolean)
      ),
      seriesBtn(),
      dlcBtn(),
      keysBtn(),
      h('button.btn.icon', { id: 'pickbtn', title: T('Mehrere Spiele auswählen', 'Select several games'), onclick: () => markMode(!MARK.on) }, ico('check')),
      h('button.btn.icon', { title: T('Spiel hinzufügen', 'Add a game'), onclick: () => gameDialog() }, ico('plus')),
      h('button.btn.icon', { id: 'syncall', title: T('Alles abgleichen', 'Sync all'), onclick: syncAll }, ico('sync'))
    );
    const stage = show();
    body.append(stage, tools, out, marks);
  }
  draw();
  body.scrollTop = top || 0;
}
const act = guard(async (g, e, action) => {
  if (action === 'play') {
    if (S.going === g.key) return;
    S.going = g.key;
    setTimeout(() => S.going === g.key && (S.going = null), 4000);
  }
  const r = await api('action', { platform: e.platform, id: e.id, action });
  for (const n of r?.notes || []) toast(n, true);
  if (r?.missing_client) {
    toast(T(`${r.name} ist nicht installiert. Das Spiel braucht den Client.`, X`${r.name} is not installed. This game needs it.`), true);
    const u = CLIENTS[r.missing_client];
    if (u) openUrl(u);
  }
});

function gameDialog(e) {
  const f = e ? { id: e.id, title: e.title, exe: e.exe || '', args: e.extra?.args || '', cover: e.cover || '' } : {},
    field = (k, t, p) => h('label', {}, t, h('input', { placeholder: p || '', value: f[k] || '', oninput: e => (f[k] = e.target.value.trim()) }));
  const exe = field('exe', T('Programm (.exe)', 'Program (.exe)'), 'D:\\Games\\…\\game.exe');
  if (TAURI)
    exe.append(
      h(
        'button.btn',
        {
          type: 'button',
          onclick: guard(async () => {
            const p = await TAURI.core.invoke('pick_exe');
            if (p) {
              f.exe = p;
              exe.querySelector('input').value = p;
            }
          }),
        },
        T('Durchsuchen …', 'Browse …')
      )
    );
  dialog(
    e ? T('Spiel bearbeiten', 'Edit game') : T('Spiel hinzufügen', 'Add a game'),
    h(
      'div',
      {},
      field('title', T('Name', 'Name')),
      exe,
      field('args', T('Startoptionen (optional)', 'Launch options (optional)')),
      field('cover', T('Titelbild-Adresse (optional)', 'Cover URL (optional)'), 'https://')
    ),
    [
      [T('Abbrechen', 'Cancel')],
      [
        e ? T('Speichern', 'Save') : T('Hinzufügen', 'Add'),
        async () => {
          if (!f.title) throw T('Gib dem Spiel einen Namen', 'Give the game a name');
          if (!f.exe) throw T('Wähle das Programm aus', 'Choose the program');
          const key = await api(e ? 'manual_edit' : 'manual_add', f);
          await loadLib();
          await loadState();
          if (e) go('game', key, true);
          else again();
        },
        'pri',
      ],
    ]
  );
}
const STATUS = () => ({
  playing: T('Gerade dran', 'Playing'),
  planned: T('Vorgemerkt', 'Up next'),
  started: T('Angefangen', 'Started'),
  done: T('Durchgespielt', 'Finished'),
  dropped: T('Abgebrochen', 'Dropped'),
  fresh: T('Nie gespielt', 'Never played'),
});
const statusOf = g => g.status || (g.minutes || g.last ? 'started' : 'fresh');
const has = (g, ...t) => !!g.facts?.t?.some(x => t.includes(x));
const COOP = [9, 24, 38, 39],
  MULTI = [1, 9, 24, 27, 36, 37, 38, 39, 49];
const plays = (g, l) => !!g.facts?.p?.some(x => l.includes(x));
const achOf = g => (g.ach?.length ? g.ach.reduce((a, b) => (b.got / b.all > a.got / a.all ? b : a)) : null);
const left = g => (g.time ? Math.max(0, g.time - g.minutes) : null);
const AUTO = () => ({
  short: [T('Kurz, unter 10 Stunden', 'Short, under 10 hours'), g => g.time && g.time <= 600],
  near: [T('Fast durch', 'Nearly finished'), g => g.time && g.minutes >= g.time * 0.6 && g.minutes < g.time * 1.3 && !['done', 'dropped'].includes(g.status)],
  dusty: [T('Lange nicht gespielt', 'Not played for ages'), g => g.last && g.last < now() - 365 * 86400 && g.status !== 'done'],
  coop: [T('Zu zweit oder zu mehreren', 'Co-op'), g => plays(g, COOP)],
  multi: [T('Mehrspieler', 'Multiplayer'), g => plays(g, MULTI)],
  pad: [T('Mit Controller', 'Controller support'), g => g.facts?.c?.includes(28)],
  perfect: [T('Alle Erfolge', 'All achievements'), g => g.ach?.some(a => a.got === a.all)],
  season: [SEASON()[0], g => !!g.facts?.t?.some(t => SEASON()[1].slice(0, 3).includes(t))],
  disc: [T('Auf Disc', 'On disc'), g => g.entries.some(isDisc)],
  family: [T('Aus der Steam-Familie', 'From your Steam family'), g => g.entries.some(famOf)],
  fresh: [T('Neu in der Bibliothek', 'New in the library'), g => S.added?.get(g.key) > now() - 60 * 86400],
});
const ruleFits = (r, g) =>
  (!r.tag || g.facts?.t?.includes(+r.tag)) &&
  (!r.plat || g.entries.some(e => e.platform === r.plat)) &&
  (!r.status || statusOf(g) === r.status) &&
  (!r.max || (g.time && g.time <= r.max * 60)) &&
  (!r.mode || plays(g, r.mode === 'coop' ? COOP : r.mode === 'multi' ? MULTI : [2])) &&
  (!r.rating || g.rating >= r.rating) &&
  (!r.installed || g.installed);

function viewTest(v) {
  const [k, id] = [v?.[0], v?.slice(2)];
  if (k === 's') return g => statusOf(g) === id;
  if (k === 'a') return AUTO()[id]?.[1] || (() => false);
  const l = S.lists.find(l => l.id === id);
  if (!l) return () => true;
  if (l.rule) return g => ruleFits(l.rule, g);
  const keys = new Set(l.keys);
  return g => keys.has(g.key);
}
const saveLists = async l => {
  S.lists = await api('lists_set', { lists: l });
};
const tagSelect = (val, on) => {
  const n = {};
  for (const g of S.lib) for (const t of g.facts?.t || []) n[t] = (n[t] || 0) + 1;
  return h(
    'select',
    { onchange: e => on(e.target.value) },
    h('option', { value: '' }, T('Egal', 'Any')),
    Object.entries(n)
      .filter(([t]) => S.tags[t])
      .sort((a, b) => S.tags[a[0]].localeCompare(S.tags[b[0]]))
      .map(([t, c]) => h('option', { value: t, selected: t === String(val) }, `${S.tags[t]} (${c})`))
  );
};

function editList(l, done) {
  const isNew = !l,
    d = l ? structuredClone(l) : { id: Date.now().toString(36), name: '', keys: [] };
  let auto = !!d.rule;
  const r = { ...d.rule };
  const name = h('input', { value: d.name, maxLength: 60, placeholder: T('zum Beispiel „Für den Winter“', 'for example “For winter”') }),
    rules = h('div.rules'),
    hits = h('p.muted');
  const cnt = () =>
    (hits.textContent = auto
      ? T('Passt gerade auf ', 'Currently matches ') + games_(S.lib.filter(g => !g.hidden && ruleFits(r, g)).length)
      : T('Spiele fügst du auf der Seite des Spiels hinzu.', 'Add games from each game’s page.'));
  const set = (k, v) => {
    if (v) r[k] = v;
    else delete r[k];
    cnt();
  };
  const sel = (k, t, o) =>
    h(
      'label',
      {},
      t,
      h(
        'select',
        { onchange: e => set(k, e.target.value) },
        h('option', { value: '' }, T('Egal', 'Any')),
        o.map(([v, n]) => h('option', { value: v, selected: String(r[k]) === String(v) }, n))
      )
    );
  const draw = () => {
    rules.replaceChildren(
      ...(auto
        ? [
            h(
              'label',
              {},
              T('Genre oder Merkmal', 'Genre or tag'),
              tagSelect(r.tag, v => set('tag', v))
            ),
            sel('status', T('Status', 'Status'), Object.entries(STATUS())),
            sel(
              'plat',
              T('Plattform', 'Platform'),
              S.plats.filter(p => p.count).map(p => [p.id, p.name])
            ),
            sel('mode', T('Spielart', 'Mode'), [
              ['single', T('Einzelspieler', 'Single player')],
              ['coop', T('Koop', 'Co-op')],
              ['multi', T('Mehrspieler', 'Multiplayer')],
            ]),
            sel(
              'max',
              T('Dauer', 'Length'),
              [5, 10, 20, 40].map(x => [x, T(`Bis ${x} Stunden`, X`Up to ${x} hours`)])
            ),
            sel(
              'rating',
              T('Meine Wertung', 'My rating'),
              [3, 4, 5].map(x => [x, T(`Mindestens ${x} Sterne`, X`At least ${x} stars`)])
            ),
            sel('installed', T('Installiert', 'Installed'), [[1, T('Nur installierte', 'Installed only')]]),
          ].filter(Boolean)
        : [])
    );
    cnt();
  };
  const seg = segment(
    [
      [false, T('Von Hand', 'By hand')],
      [true, T('Automatisch', 'Automatic')],
    ],
    auto,
    v => {
      auto = v;
      draw();
    }
  );
  draw();
  dialog(
    isNew ? T('Neue Liste', 'New list') : T('Liste ändern', 'Edit list'),
    h('div', {}, h('label', {}, T('Name', 'Name'), name), h('div', { style: { 'margin-bottom': '14px' } }, seg), rules, hits),
    [
      ...(isNew
        ? []
        : [
            [
              T('Liste löschen', 'Delete list'),
              async () => {
                await saveLists(S.lists.filter(x => x.id !== d.id));
                done?.(null);
              },
            ],
          ]),
      [T('Abbrechen', 'Cancel')],
      [
        T('Speichern', 'Save'),
        async () => {
          d.name = name.value.trim();
          if (!d.name) throw T('Gib der Liste einen Namen', 'Give the list a name');
          if (auto) {
            d.rule = r;
          } else delete d.rule;
          d.keys ||= [];
          await saveLists(isNew ? [...S.lists, d] : S.lists.map(x => (x.id === d.id ? d : x)));
          done?.(d);
        },
        'pri',
      ],
    ]
  );
}

function listSelect(changed) {
  const all = S.lib.filter(g => !g.hidden),
    n = v => all.filter(viewTest(v)).length,
    o = (v, t) => h('option', { value: v, selected: F.view === v }, `${t} (${n(v)})`),
    grp = (t, k) => (k.length ? h('optgroup', { label: t }, k) : null);
  const pen = h(
    'button.btn.icon',
    {
      title: T('Liste ändern', 'Edit list'),
      hidden: F.view[0] !== 'l',
      onclick: () =>
        editList(
          S.lists.find(l => l.id === F.view.slice(2)),
          d => {
            if (!d) F.view = '';
            again();
          }
        ),
    },
    ico('pen')
  );
  const s = h(
    'select',
    {
      'aria-label': T('Liste', 'List'),
      onchange: e => {
        const v = e.target.value;
        if (v === '+') {
          s.value = F.view;
          return editList(null, d => {
            F.view = 'l:' + d.id;
            again();
          });
        }
        F.view = v;
        pen.hidden = v[0] !== 'l';
        changed();
      },
    },
    h('option', { value: '' }, T('Alle Listen', 'All lists')),
    grp(
      T('Status', 'Status'),
      Object.entries(STATUS()).map(([k, t]) => o('s:' + k, t))
    ),
    grp(
      T('Meine Listen', 'My lists'),
      S.lists.map(l => o('l:' + l.id, l.name))
    ),
    grp(
      T('Fertige Listen', 'Ready-made lists'),
      Object.entries(AUTO())
        .map(([k, [t]]) => o('a:' + k, t))
        .filter(x => x.selected || !x.textContent.endsWith('(0)'))
    ),
    h('option', { value: '+' }, T('Neue Liste …', 'New list …'))
  );
  return [s, pen];
}
const openList = v => {
  F.view = v;
  F.only = 'all';
  F.plat = '';
  F.q = '';
  go('library');
  setTimeout(() => $('.tools')?.scrollIntoView({ block: 'start' }), 60);
};
const boxOf = g => {
  const b = S.box[g.key] || [];
  return [g.own?.cover || b[0], g.own?.hero && !b[1] ? g.own.hero : b[1]];
};
