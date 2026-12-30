const GENRES = () => [
  ['action', T('Action', 'Action')],
  ['adventure', T('Abenteuer', 'Adventure')],
  ['rpg', T('Rollenspiel', 'RPG')],
  ['strategy', T('Strategie', 'Strategy')],
  ['simulation', T('Simulation', 'Simulation')],
  ['shooter', T('Shooter', 'Shooter')],
  ['puzzle', T('Rätsel', 'Puzzle')],
  ['platformer', T('Jump ’n’ Run', 'Platformer')],
  ['racing', T('Rennspiel', 'Racing')],
  ['sports', T('Sport', 'Sports')],
  ['fighting', T('Kampfspiel', 'Fighting')],
  ['cards', T('Karten und Brett', 'Card and board')],
  ['horror', T('Horror', 'Horror')],
  ['fantasy', T('Fantasy', 'Fantasy')],
  ['scifi', 'Science-Fiction'],
  ['survival', T('Survival', 'Survival')],
  ['openworld', T('Open World', 'Open World')],
  ['roguelike', T('Roguelike', 'Roguelike')],
  ['building', T('Aufbau', 'Building')],
  ['management', T('Management', 'Management')],
  ['metroidvania', T('Metroidvania', 'Metroidvania')],
  ['pointclick', 'Point-and-Click'],
  ['cozy', T('Gemütlich', 'Cozy')],
  ['story', T('Gute Geschichte', 'Story-rich')],
];
const B0 = {
  q: '',
  shops: null,
  genre: '',
  max: 0,
  free: false,
  demo: false,
  gem: false,
  sale: false,
  cut: 0,
  mode: '',
  sort: 'pop',
  rating: 0,
  age: 0,
  pass: false,
  list: false,
};

let BF = { ...B0 },
  BR = null;
const openBrowse = f => {
  BF = { ...B0, list: BF.list, ...f };
  BR = null;
  go('browse');
};

function catalogRun(f, ask_ = api) {
  const you = tasteOf(),
    sort = f.sort === 'taste' ? 'pop' : f.sort,
    ask = { q: f.q, genre: f.genre, max: f.max || null, free: f.free, demo: f.demo, gem: f.gem, sale: f.sale, cut: f.cut, mode: f.mode, sort };
  const src = catalog()
      .filter(s => !f.shops || f.shops.includes(s))
      .map(id => ({ id, buf: [], from: 0, more: true, n: 0 })),
    map = new Map(),
    late = Date.now() / 1000 - f.age * 86400;
  const ok = i => (!f.rating || i.rating >= f.rating) && (!f.age || i.date > late) && !mine(i) && (!f.pass || hasPass(i.title).length);
  const key =
    { price: i => worth(i.price, i.currency) ?? 1e12, cut: i => -(i.cut || 0), new: i => -(i.date || 0), rating: i => -(i.rating || 0) }[sort] || (() => 0);
  const fetch_ = async s => {
    try {
      const q = { shop: s.id, filter: ask, from: s.from },
        r = await ask_('browse', ask_ === api ? { ...q, aged: true } : q);
      if (!r) return void (s.more = false);
      if (r.aged) run.aged.push(q);
      s.note = r.note;
      s.total = r.total ?? s.total;
      s.more = r.next != null;
      s.from = r.next ?? 0;
      s.hid = (s.hid || 0) + r.items.filter(mine).length;
      s.buf.push(...r.items.filter(ok));
    } catch (e) {
      s.more = false;
      s.err = String(e);
      const pause = s.id === 'steam' && ask_ === api ? await api('pause').catch(() => 0) : 0;
      if (pause) s.back = performance.now() + pause * 1000;
      else checkNet();
    }
  };
  const run = {
    src,
    list: [],
    aged: [],
    end: false,
    async renew(show) {
      for (let q; (q = run.aged.shift());) {
        const r = await newest('browse', q).catch(() => null);
        for (const i of r?.items || []) {
          const o = map.get(norm(i.title)),
            x = o?.on.find(x => x.p === i.p);
          if (!x || (x.price === i.price && x.cut === i.cut)) continue;
          Object.assign(x, offerOf(i));
          cheapest(o);
          show(o);
        }
      }
    },
    async next(count = 48) {
      const add = [];
      let rounds = 0;
      while (add.length < count) {
        const dry = src.filter(s => !s.buf.length && s.more);
        if (dry.length) {
          if (++rounds > 6) break;
          await Promise.all(dry.map(fetch_));
          run.tick?.();
          if (dry.some(s => !s.buf.length && s.more)) continue;
        }
        const live = src.filter(s => s.buf.length);
        if (!live.length) {
          run.end = !src.some(s => s.more);
          break;
        }
        const s = live.reduce((a, b) => {
          const x = key(a.buf[0]),
            y = key(b.buf[0]);
          return y < x || (y === x && b.n < a.n) ? b : a;
        });
        s.n++;
        const i = s.buf.shift(),
          isNew = !map.has(norm(i.title)),
          o = joinInto(map, i);
        if (isNew) add.push(o);
        else if (o) o.dirty = true;
      }
      if (!src.some(s => s.more || s.buf.length)) run.end = true;
      run.list.push(...(f.sort === 'taste' && you ? rankFor(you, add).map(x => Object.assign(map.get(norm(x.title)), { fits: x.fits })) : add));
      return run;
    },
  };
  return run;
}

function browse(main, _, top) {
  const at = hist[pos];
  if (at.bf) [BF, BR] = [at.bf, at.br];
  const side = h('aside.filters'),
    grid = h('div'),
    foot = h('div.more'),
    chips = h('div.tags.chips'),
    head = h('p.muted', { role: 'status' }),
    sc = h('div.scroll'),
    you = !!tasteOf();
  const cur = () => BR,
    same = r => r === BR && hist[pos].view === 'browse';
  const qin = h('input', { type: 'search', value: BF.q, placeholder: T('Titel suchen', 'Search titles'), 'aria-label': T('Titel suchen', 'Search titles') });
  let wait;
  qin.oninput = () => {
    clearTimeout(wait);
    wait = setTimeout(() => {
      const q = qin.value.trim();
      if (q !== BF.q && q.length !== 1) set({ q });
    }, 500);
  };
  stop.push(() => clearTimeout(wait));
  const sorts = [
    ['pop', T('Beliebt', 'Popular')],
    you && ['taste', T('Passt zu mir', 'My taste')],
    ['new', T('Neueste', 'Newest')],
    ['rating', T('Beste Bewertung', 'Best rated')],
    ['price', T('Niedrigster Preis', 'Lowest price')],
    ['cut', T('Höchster Rabatt', 'Biggest discount')],
  ].filter(Boolean);
  const sortSel = h(
    'select',
    { 'aria-label': T('Sortierung', 'Sort'), onchange: e => set({ sort: e.target.value }) },
    sorts.map(([v, t]) => h('option', { value: v, selected: BF.sort === v }, t))
  );
  const kind = segment(
    [
      [false, T('Kacheln', 'Grid')],
      [true, T('Liste', 'List')],
    ],
    BF.list,
    v => {
      BF.list = v;
      draw();
    }
  );
  const fbtn = h(
    'button.btn.fbtn',
    { 'aria-expanded': 'false', onclick: () => fbtn.setAttribute('aria-expanded', String(side.classList.toggle('open'))) },
    T('Filter', 'Filter')
  );
  function set(p) {
    BF = { ...BF, ...p };
    if (BF.free && (p.max || p.sale || p.cut)) BF.free = false;
    if (p.free) Object.assign(BF, { max: 0, sale: false, cut: 0 });
    BR = null;
    if (qin.value.trim() !== BF.q) qin.value = BF.q;
    sortSel.value = BF.sort;
    panel();
    sc.scrollTop = 0;
    load();
  }
  const tag = (on, t, f) => h('button.tag', { class: on ? 'sel' : '', 'aria-pressed': String(!!on), onclick: f }, t);
  const pick = (k, l, none) =>
    h(
      'div.tags',
      {},
      l.map(([v, t]) => tag(BF[k] === v, t, () => set({ [k]: BF[k] === v ? none : v })))
    );
  const group = (t, ...k) => h('div.fgroup', {}, h('h3', {}, t), k);
  const why = {
    genre: T('Kennt dieses Genre nicht', 'Does not know this genre'),
    rating: T('Hat keine Bewertungen', 'Has no ratings'),
    search: T('Lässt sich so nicht durchsuchen', 'Cannot be searched this way'),
    mode: T('Kann nicht nach Spielmodus filtern', 'Cannot filter by mode'),
    free: T('Nennt keine kostenlosen Spiele', 'Does not list free games'),
    demo: T('Nennt keine Demos', 'Does not list demos'),
    gem: T('Geheimtipps kommen von Steam', 'Hidden gems come from Steam'),
    date: T('Nennt kein Erscheinungsdatum', 'Has no release dates'),
    region: T('In deinem Land nicht verfügbar', 'Not available in your country'),
  };
  const shopList = h('div.fshops');
  const drawShops = () =>
    shopList.replaceChildren(
      ...catalog().map(id => {
        const on = !BF.shops || BF.shops.includes(id),
          s = cur()?.src.find(x => x.id === id),
          l = catalog();
        return h(
          'button',
          {
            class: on ? 'on' : '',
            'aria-pressed': String(on),
            onclick: () => {
              const c = BF.shops || l;
              let n = !BF.shops ? [id] : on ? c.filter(x => x !== id) : [...c, id];
              if (!n.length || n.length === l.length) n = null;
              set({ shops: n });
            },
          },
          dot(id),
          h(
            'span',
            {},
            SHORT[id] || P(id).name,
            s?.back
              ? h('small', {}, T('Macht kurz Pause, geht von selbst weiter', 'Taking a short break, goes on by itself'))
              : s?.err
                ? s.err.includes('lädt noch')
                  ? h('small', {}, T('Preisliste lädt noch', 'Price list still loading'))
                  : h('small.err', {}, T('Antwortet gerade nicht', 'Not responding'))
                : s?.note
                  ? h('small', {}, why[s.note])
                  : id === 'playstation'
                    ? h('small', {}, T('Nur aktuelle Angebote', 'Current deals only'))
                    : ''
          ),
          h('em', {}, s?.total != null && !s.note ? s.total.toLocaleString(loc()) : '')
        );
      })
    );
  let allGenres = GENRES().findIndex(g => g[0] === BF.genre) > 11;
  function panel() {
    const g = GENRES();
    drawShops();
    side.replaceChildren(
      ...[
        catalog().length > 1 && group(T('Shops', 'Shops'), shopList),
        group(
          T('Preis', 'Price'),
          h(
            'div.tags',
            {},
            tag(BF.sale, T('Reduziert', 'On sale'), () => set({ sale: !BF.sale, cut: 0 })),
            tag(BF.free, T('Kostenlos', 'Free'), () => set({ free: !BF.free }))
          ),
          pick(
            'max',
            steps().map(v => [v, T('bis ', 'up to ') + cash(v)]),
            0
          )
        ),
        group(
          T('Besonderes', 'Specials'),
          h(
            'div.tags',
            {},
            tag(BF.demo, T('Mit Demo', 'With a demo'), () => set({ demo: !BF.demo, gem: false })),
            tag(BF.gem, T('Geheimtipps', 'Hidden gems'), () => set({ gem: !BF.gem, demo: false }))
          )
        ),
        group(
          T('Rabatt', 'Discount'),
          pick(
            'cut',
            [25, 50, 75, 90].map(v => [v, T(`ab ${v} %`, X`${v}%+`)]),
            0
          )
        ),
        group(
          T('Genre', 'Genre'),
          h(
            'div.tags',
            {},
            g.slice(0, allGenres ? 99 : 12).map(([v, t]) => tag(BF.genre === v, t, () => set({ genre: BF.genre === v ? '' : v })))
          ),
          h(
            'button.link',
            {
              onclick: () => {
                allGenres = !allGenres;
                panel();
              },
            },
            allGenres ? T('Weniger', 'Fewer') : T('Weitere Genres', 'More genres')
          )
        ),
        group(
          T('Spielmodus', 'Mode'),
          pick(
            'mode',
            [
              ['single', T('Allein', 'Single player')],
              ['coop', T('Koop', 'Co-op')],
              ['multi', T('Mehrspieler', 'Multiplayer')],
            ],
            ''
          )
        ),
        group(
          T('Bewertung', 'Rating'),
          pick(
            'rating',
            [70, 80, 90].map(v => [v, T(`ab ${v} %`, X`${v}%+`)]),
            0
          )
        ),
        group(
          T('Erschienen', 'Released'),
          pick(
            'age',
            [
              [30, T('Letzte 30 Tage', 'Last 30 days')],
              [365, T('Letztes Jahr', 'Last year')],
              [1825, T('Letzte 5 Jahre', 'Last 5 years')],
            ],
            0
          )
        ),
        group(
          T('Meine Sammlung', 'My collection'),
          h(
            'label.fcheck',
            {},
            h('input', {
              type: 'checkbox',
              checked: S.set.hide_owned !== false,
              onchange: async e => {
                await save({ hide_owned: e.target.checked });
                set({});
              },
            }),
            T('Eigene Spiele ausblenden', 'Hide games I own')
          ),
          (S.set.subs || []).length
            ? h(
                'label.fcheck',
                {},
                h('input', { type: 'checkbox', checked: BF.pass, onchange: e => set({ pass: e.target.checked }) }),
                T('Nur aus meinen Abos', 'Only from my subscriptions')
              )
            : ''
        ),
      ].filter(Boolean)
    );
    const g1 = g.find(x => x[0] === BF.genre),
      c = [
        BF.q && [`„${BF.q}“`, { q: '' }],
        ...(BF.shops || []).map(s => [SHORT[s] || P(s).name, { shops: BF.shops.length > 1 ? BF.shops.filter(x => x !== s) : null }]),
        BF.sale && !BF.cut && [T('Reduziert', 'On sale'), { sale: false }],
        BF.free && [T('Kostenlos', 'Free'), { free: false }],
        BF.demo && [T('Mit Demo', 'With a demo'), { demo: false }],
        BF.gem && [T('Geheimtipps', 'Hidden gems'), { gem: false }],
        BF.max && [T('bis ', 'up to ') + cash(BF.max), { max: 0 }],
        BF.cut && [T(`ab ${BF.cut} % Rabatt`, X`${BF.cut}%+ off`), { cut: 0 }],
        g1 && [g1[1], { genre: '' }],
        BF.mode && [{ single: T('Allein', 'Single player'), coop: T('Koop', 'Co-op'), multi: T('Mehrspieler', 'Multiplayer') }[BF.mode], { mode: '' }],
        BF.rating && [T(`Bewertung ab ${BF.rating} %`, X`Rated ${BF.rating}%+`), { rating: 0 }],
        BF.age && [
          { 30: T('Letzte 30 Tage', 'Last 30 days'), 365: T('Letztes Jahr', 'Last year'), 1825: T('Letzte 5 Jahre', 'Last 5 years') }[BF.age],
          { age: 0 },
        ],
        BF.pass && [T('Aus meinen Abos', 'From my subscriptions'), { pass: false }],
      ].filter(Boolean);
    chips.replaceChildren(
      ...c.map(([t, p]) => h('button.tag', { title: T('Filter entfernen', 'Remove filter'), onclick: () => set(p) }, t, ico('close'))),
      ...(c.length > 1 ? [h('button.link', { onclick: () => set({ ...B0, list: BF.list, sort: BF.sort }) }, T('Alle entfernen', 'Clear all'))] : [])
    );
    chips.hidden = !c.length;
    fbtn.textContent = T('Filter', 'Filter') + (c.length ? ` (${c.length})` : '');
  }
  const votes = i =>
    i.rating
      ? h(
          'span',
          { class: 'rate' + (i.rating >= 80 ? ' good' : i.rating < 50 ? ' low' : '') },
          `${Math.round(i.rating)} %`,
          i.votes ? h('small', {}, N(i.votes, 'Bewertung', 'Bewertungen', 'review', 'reviews')) : ''
        )
      : null;
  const line = i => {
    const tags = (i.t || [])
      .map(t => S.tags[t])
      .filter(Boolean)
      .concat((i.t || []).length ? [] : (i.tn || []).map(t => t[0]))
      .slice(0, 5);
    const e = h(
      'button.brow',
      { onclick: () => go('detail', pickHit(i)) },
      pic(imgs(i), ph),
      h(
        'div',
        {},
        h('b', {}, i.title),
        i.short ? h('p', {}, decode(i.short)) : '',
        h(
          'div.meta',
          {},
          votes(i),
          i.date ? h('span', {}, i.demo && i.on?.[0].p !== 'nintendo' ? T('Demo seit ', 'Demo since ') + day(i.date) : day(i.date)) : null,
          ownLine(i.title),
          tags.length ? h('span', {}, tags.join(', ')) : null
        )
      ),
      h(
        'div.bon',
        {},
        (i.on || [])
          .slice(0, 4)
          .map(o =>
            h(
              'span',
              {},
              dot(o.p),
              o.cut > 0 ? h('span.cut', {}, `-${o.cut}%`) : '',
              h('b', {}, o.price != null ? money(o.price, o.currency) : i.demo ? T('Demo', 'Demo') : '–')
            )
          )
      )
    );
    e.item = i;
    return e;
  };
  function draw() {
    const r = cur();
    if (!r) return;
    grid.className = BF.list ? 'brows' : 'tiles';
    grid.replaceChildren(...r.list.map(BF.list ? line : tile));
    drawShops();
    tail(r);
  }
  function tail(r) {
    const act = r.src.filter(s => !s.note && !s.err),
      known = act.length && act.every(s => s.total != null) && !BF.rating && !BF.age && !BF.pass,
      sum = act.reduce((a, s) => a + (s.total || 0), 0),
      hid = r.src.reduce((a, s) => a + (s.hid || 0), 0);
    head.textContent = r.list.length
      ? known && sum > r.list.length
        ? T(`${num(sum)} Einträge in ${plural(act.length, 'Shop', 'Shops')}`, X`${num(sum)} entries in ${N(act.length, '', '', 'shop', 'shops')}`)
        : games_(r.list.length) + (r.end ? '' : T(' geladen', ' loaded'))
      : '';
    foot.replaceChildren(
      r.src.some(s => s.back)
        ? h(
            'p.muted',
            {},
            T(
              'Steam nimmt gerade keine weiteren Anfragen an. In ein paar Minuten geht es von selbst weiter.',
              'Steam is not taking more requests right now. It goes on by itself in a few minutes.'
            )
          )
        : '',
      hid ? h('p.muted', {}, T(`${games_(hid)} aus deiner Bibliothek ausgeblendet`, X`${games_(hid)} from your library hidden`)) : '',
      r.busy
        ? h('div.loading', { role: 'status' }, T('Frage Shops ab …', 'Asking the shops …'))
        : !r.end
          ? h('button.btn.pri', { onclick: () => step_(r) }, r.list.length ? T('Mehr laden', 'Load more') : T('Weitersuchen', 'Keep looking'))
          : !r.list.length
            ? h(
                'div.empty.low',
                {},
                h(
                  'div',
                  {},
                  r.src.length && r.src.every(s => s.err || s.back)
                    ? [
                        h(
                          'h2',
                          {},
                          offline()
                            ? T('Ohne Internet geht die Suche nicht', 'Search needs the internet')
                            : T('Gerade antwortet kein Shop', 'No shop is responding right now')
                        ),
                        h('p.muted', {}, T('Versuche es gleich noch einmal.', 'Try again in a moment.')),
                      ]
                    : [
                        h('h2', {}, T('Kein Spiel passt zu diesen Filtern', 'No game matches these filters')),
                        h('p.muted', {}, T('Nimm oben einen Filter heraus oder wähle weitere Shops.', 'Remove a filter above or add more shops.')),
                      ]
                )
              )
            : r.src.some(s => s.back)
              ? ''
              : h('p.muted', {}, T('Das waren alle Treffer.', 'That is everything.'))
    );
  }
  const reprice = o => {
    const e = [...grid.children].find(e => e.item === o);
    if (!e) return;
    if (BF.list) return e.replaceWith(line(o));
    e.querySelector('.b').replaceWith(tileText(o));
    e.querySelector('.dots')?.replaceWith(shopDots(o) || '');
  };
  function comeBack(r) {
    const s = r.src.find(s => s.back && !s.timer);
    if (!s) return;
    s.timer = setTimeout(
      () => {
        Object.assign(s, { back: 0, timer: 0, err: null, more: true });
        r.end = false;
        if (same(r) && !r.busy) r.wake();
      },
      Math.max(1000, s.back - performance.now())
    );
  }
  const awake = r =>
    (r.wake = () => {
      drawShops();
      r.list.length < 48 ? step_(r) : tail(r);
    });
  async function step_(r) {
    if (r.busy) return;
    foot.replaceChildren(h('div.loading', { role: 'status' }, T('Frage Shops ab …', 'Asking the shops …')));
    r.tick = () => {
      if (same(r)) drawShops();
    };
    const n = r.list.length;
    r.busy = r.next();
    await r.busy;
    r.busy = null;
    comeBack(r);
    if (!same(r)) return;
    r.renew(o => same(r) && reprice(o));
    if (!n || r.list.slice(0, n).some(i => i.dirty)) {
      r.list.forEach(i => delete i.dirty);
      draw();
    } else {
      grid.append(...r.list.slice(n).map(BF.list ? line : tile));
      drawShops();
      tail(r);
    }
  }
  function load() {
    if (BR) return draw();
    BR = catalogRun(BF);
    [at.bf, at.br] = [BF, BR];
    awake(BR);
    grid.replaceChildren();
    head.textContent = '';
    return step_(BR);
  }
  sc.append(
    h(
      'div.page.browse',
      {},
      h('div.head', {}, h('h1', {}, T('Alle Spiele', 'All games'))),
      h('div.bcols', {}, side, h('div', {}, h('div.wtools', {}, find(qin), fbtn, sortSel, kind), chips, head, grid, foot))
    )
  );
  main.replaceChildren(sc);
  panel();
  if (BR) {
    awake(BR);
    draw();
    sc.scrollTop = top || 0;
    const r = BR;
    if (r.busy) {
      foot.replaceChildren(h('div.loading', { role: 'status' }, T('Frage Shops ab …', 'Asking the shops …')));
      r.tick = () => same(r) && drawShops();
      r.busy.then(() => setTimeout(() => same(r) && draw()));
    }
  } else load();
}
