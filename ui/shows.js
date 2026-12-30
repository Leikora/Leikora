S.shows = [];
const SH = { year: null, by: null, q: '', f: {} };
const loadShows = fresh =>
  api('shows', { fresh: !!fresh }).then(r => {
    S.shows = r.list;
    S.showsBad = r.trouble;
    S.drawShows?.();
  });
const showsNote = () =>
  S.showsBad &&
  h(
    'p.note',
    {},
    T('Die Termine ließen sich nicht vollständig laden. ', 'Some dates could not be loaded. '),
    h('span.muted', {}, S.showsBad + ' '),
    h('button.link', { onclick: once(() => loadShows(true)) }, T('Noch einmal versuchen', 'Try again'))
  );
const MAKERS = () => [
  [null, T('Alle', 'All')],
  ['nintendo', 'Nintendo'],
  ['playstation', 'PlayStation'],
  ['xbox', 'Xbox'],
  ['', T('Weitere', 'Others')],
];
const ahead = s => (s.end || s.at + 5400) > now();
const live = s => s.timed && s.at <= now() && ahead(s) && now() - s.at < 6 * 3600;
const showTime = s => new Date(s.at * 1000).toLocaleTimeString(loc(), { hour: '2-digit', minute: '2-digit' }) + T(' Uhr', '');
const showDay = (s, o) => new Date(s.at * 1000).toLocaleDateString(loc(), o || { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
const showIn = s => {
  if (live(s)) return T('Läuft gerade', 'Live now');
  const a = new Date(),
    b = new Date(s.at * 1000),
    d = Math.round((new Date(b.getFullYear(), b.getMonth(), b.getDate()) - new Date(a.getFullYear(), a.getMonth(), a.getDate())) / 864e5);
  const t = new Intl.RelativeTimeFormat(loc(), { numeric: 'auto' }).format(d, 'day');
  return t[0].toUpperCase() + t.slice(1) + (s.timed ? ', ' + showTime(s) : '');
};
const dateBlock = s =>
  h(
    'time.shday',
    { dateTime: new Date(s.at * 1000).toISOString() },
    h('b', {}, new Date(s.at * 1000).getDate()),
    showDay(s, { month: 'short' }).replace('.', '')
  );
const bellFor = (s, then) => {
  const paint = () => {
      b.classList.toggle('on', !!s.watched);
      b.setAttribute('aria-pressed', String(!!s.watched));
      b.replaceChildren(ico('bell'), s.watched ? T('Erinnerung an', 'Reminder on') : T('Erinnern', 'Remind me'));
    },
    b = h('button.btn', {
      onclick: once(async () => {
        await api('show_watch', { id: s.id, on: !s.watched });
        s.watched = !s.watched;
        paint();
        then?.();
      }),
    });
  paint();
  return b;
};
const showArt = s =>
  h(
    'span.sheads',
    { 'aria-hidden': 'true' },
    (s.heads || []).slice(0, 5).map(u => pic([u], () => ''))
  );
const showRow = s =>
  h(
    'button.shrow',
    { onclick: () => go('shows', s.id) },
    dateBlock(s),
    h('span.shname', {}, h('b', {}, s.by ? dot(s.by) : '', s.name), h('small', {}, s.n > 0 && games_(s.n))),
    showArt(s)
  );
const showNext = s =>
  h(
    'div.shnext',
    {},
    h(
      'button',
      { onclick: () => go('shows', s.id) },
      dateBlock(s),
      h('span.shname', {}, h('b', {}, s.by ? dot(s.by) : '', s.name), h('small', { class: live(s) ? 'live' : '' }, showIn(s)))
    ),
    live(s) && s.watch ? h('button.btn.pri', { onclick: () => openUrl(s.watch) }, ico('play'), T('Ansehen', 'Watch')) : bellFor(s)
  );

function showsFront() {
  let sig;
  const body = h('div'),
    draw = () => {
      const now_ = JSON.stringify([S.shows, S.showsBad]);
      if (now_ === sig) return;
      sig = now_;
      const next = S.shows.filter(ahead).slice(0, 3),
        past = S.shows
          .filter(s => !ahead(s) && s.n !== 0)
          .slice(-(6 - next.length))
          .reverse();
      body.replaceChildren(
        ...[
          showsNote(),
          next.length && h('div.shnexts', {}, next.map(showNext)),
          past.length && h('div.shlist.two', {}, past.map(showRow)),
          !S.shows.length && !S.showsBad && h('p.loading', { role: 'status' }, T('Lade die Konferenzen …', 'Loading the showcases …')),
        ].filter(Boolean)
      );
    };
  S.drawShows = draw;
  stop.push(() => (S.drawShows = null));
  draw();
  loadShows(true).catch(e => {
    S.showsBad = String(e?.message || e);
    draw();
  });
  return h(
    'section',
    {},
    h(
      'div.sect',
      {},
      h('h2', {}, T('Spielekonferenzen', 'Game showcases')),
      h('button.btn', { onclick: () => go('shows') }, T('Alle Konferenzen', 'All showcases'))
    ),
    body
  );
}
const showsIn = (y, m) => {
  const l = S.shows.filter(s => {
    const d = new Date(s.at * 1000);
    return ahead(s) && d.getFullYear() === y && d.getMonth() === m;
  });
  return l.length
    ? h(
        'p.shmonth',
        {},
        T('Konferenzen: ', 'Showcases: '),
        l.map((s, i) => [
          i ? ', ' : '',
          h('button.link', { onclick: () => go('shows', s.id) }, `${s.name} (${showDay(s, { day: 'numeric', month: 'numeric' })})`),
        ])
      )
    : '';
};

function shows(main, id, top) {
  const page = h('div.page.shows'),
    sc = h('div.scroll', {}, page);
  main.replaceChildren(sc);
  if (id) return showPage(page, id, () => (sc.scrollTop = top || 0));
  const yearOf = s => new Date(s.at * 1000).getFullYear(),
    out = h('div'),
    years = [],
    here = new Date().getFullYear();
  const draw = () => {
    const q = norm(SH.q),
      fits = s => (SH.by == null || s.by === SH.by) && (!SH.q.trim() || norm(s.name).includes(q)),
      next = S.shows.filter(s => ahead(s) && fits(s)),
      past = S.shows.filter(s => !ahead(s) && fits(s) && (SH.q.trim() || yearOf(s) === SH.year)).reverse(),
      months = new Map();
    for (const s of past) {
      const k = showDay(s, { month: 'long', year: 'numeric' });
      months.set(k, [...(months.get(k) || []), s]);
    }
    out.replaceChildren(
      h('h2.sect', {}, T('Demnächst', 'Coming up')),
      next.length
        ? h('div.shnexts', {}, next.map(showNext))
        : h(
            'p.muted',
            {},
            T('Gerade ist nichts angekündigt. Neue Termine erscheinen hier von selbst.', 'Nothing is announced right now. New dates appear here by themselves.')
          ),
      h(
        'div.sect',
        {},
        h('h2', {}, T('Bisher', 'Past')),
        SH.q.trim() || !years.length
          ? ''
          : h(
              'select',
              {
                'aria-label': T('Jahr', 'Year'),
                onchange: e => {
                  SH.year = +e.target.value;
                  draw();
                },
              },
              years.filter(y => y <= here).map(y => h('option', { value: y, selected: y === SH.year }, y))
            )
      ),
      ...[...months].map(([m, l]) => h('section', {}, h('h3.shm', {}, m), h('div.shlist', {}, l.map(showRow)))),
      past.length ? '' : h('p.muted', {}, T('Dazu gibt es hier keine Konferenz.', 'No showcase matches here.'))
    );
  };
  page.append(
    h('h1', {}, T('Spielekonferenzen', 'Game showcases')),
    h(
      'div.shtools',
      {},
      find(
        h('input', {
          type: 'search',
          value: SH.q,
          placeholder: T('Konferenz suchen', 'Search showcases'),
          oninput: e => {
            SH.q = e.target.value;
            draw();
          },
        })
      ),
      segment(MAKERS(), SH.by, v => {
        SH.by = v;
        draw();
      })
    ),
    out
  );
  const paint = () => {
    years.splice(0, years.length, ...[...new Set(S.shows.map(yearOf))].sort((a, b) => b - a));
    if (!years.includes(SH.year)) SH.year = years.find(y => y <= here) || years[0];
    if (S.shows.length) draw();
    else out.replaceChildren(S.showsBad ? '' : h('p.loading', { role: 'status' }, T('Lade die Konferenzen …', 'Loading the showcases …')));
    const n = showsNote();
    if (n) out.prepend(n);
  };
  S.drawShows = paint;
  stop.push(() => (S.drawShows = null));
  paint();
  loadShows(true).catch(e => {
    S.showsBad = String(e?.message || e);
    paint();
  });
  page.append(
    h(
      'p.muted.small',
      {},
      T('Termine und Spiele: ', 'Dates and games: '),
      h('button.link', { onclick: () => openUrl('https://www.igdb.com/events') }, 'IGDB.com'),
      T(' und Nintendo.', ' and Nintendo.')
    )
  );
  sc.scrollTop = top || 0;
}

const showWhen = d => {
  const [y, m, t] = d.split('-');
  if (!m) return y;
  if (m[0] === 'Q') return T(`${m[1]}. Quartal ${y}`, X`${m} ${y}`);
  return new Date(+y, m - 1, t || 1).toLocaleDateString(loc(), { day: t && 'numeric', month: 'long', year: 'numeric' });
};
const dateKey = g => {
  const [y, m, t] = (g.date || '9999').split('-');
  return `${y}-${!m ? '99' : m[0] === 'Q' ? String(m[1] * 3).padStart(2, '0') : m}-${t || '99'}`;
};
const isOut = g => (g.soon != null ? !g.soon : g.date ? dateKey(g) <= dkey(now()) : null);
function showGame(g, again_, why) {
  const hit = {
      title: g.title,
      steam: g.steam,
      image: g.wide || undefined,
      links: (g.links || []).filter(l => l.p !== 'steam').map(l => ({ shop: Object.keys(SHOP_ID).find(n => SHOP_ID[n] === l.p) || l.p, url: l.url })),
    },
    links = (g.links || []).filter(l => shown(l.p) && here(l.p)),
    w = wishOf(g),
    star = h(
      'button.btn.icon.star',
      {
        class: w ? 'on' : '',
        'aria-pressed': String(!!w),
        title: w ? T('Von der Wunschliste entfernen', 'Remove from wishlist') : T('Auf die Wunschliste', 'Add to wishlist'),
        onclick: once(async () => (w ? dropWish([w.key], again_) : addWish(pickHit(hit), again_))),
      },
      ico('star')
    );
  return h(
    'div.shgame',
    {},
    h(
      'button.shcover',
      { 'aria-label': g.title, onclick: () => go('detail', pickHit(hit)) },
      pic([g.image, g.steam && steamImg(g.steam, 'library_600x900.jpg'), g.steam && steamImg(g.steam)], () => h('div.nocover', {}, g.title))
    ),
    h('div.shacts', {}, g.film && h('button.btn.icon', { title: T('Trailer ansehen', 'Watch trailer'), onclick: () => openUrl(g.film) }, ico('play')), star),
    h(
      'div.shinfo',
      {},
      why && h('small.why', {}, why),
      h('b', {}, g.title),
      g.date && h('small', {}, showWhen(g.date)),
      ownLine(g.title),
      g.price != null && price(g),
      (g.demo || g.ea) && h('div.from', {}, g.ea && h('span.pulse', {}, 'Early Access'), g.demo && demoChip(g.steam))
    ),
    h(
      'div.shlinks',
      {},
      links.map(l =>
        h(
          'button',
          {
            title: T(`Bei ${P(l.p).name} öffnen`, X`Open at ${P(l.p).name}`),
            'aria-label': T(`${g.title} bei ${P(l.p).name} öffnen`, X`Open ${g.title} at ${P(l.p).name}`),
            onclick: guard(() => api('buy', { url: l.url })),
          },
          dot(l.p)
        )
      ),
      g.links && !links.length ? h('small.muted', {}, T('Keine Shopseite gefunden', 'No shop page found')) : ''
    )
  );
}

function showPage(page, id, settle) {
  const known = S.shows.find(s => s.id === id),
    head = h('div'),
    out = h('div', {}, h('p.loading', { role: 'status' }, T('Lade die gezeigten Spiele …', 'Loading the games shown …')));
  let data = known || { id, name: '', at: 0 };
  const top = busy => {
    const s = data;
    if (!s.at) return;
    const mins = s.end ? Math.round((s.end - s.at) / 60) : 0;
    head.replaceChildren(
      h(
        'div.head',
        {},
        h('h1', {}, s.by ? dot(s.by) : '', s.name),
        h(
          'div.tags',
          {},
          ahead(s) && !live(s) ? bellFor(s, () => known && (known.watched = s.watched)) : '',
          s.watch
            ? h(
                'button.btn' + (live(s) ? '.pri' : ''),
                { onclick: () => openUrl(s.watch) },
                ico('play'),
                ahead(s) ? T('Zum Stream', 'Open stream') : T('Aufzeichnung', 'Recording')
              )
            : '',
          h('button.btn', { onclick: () => go('shows') }, T('Alle Konferenzen', 'All showcases'))
        )
      ),
      h(
        'p.muted.shsub',
        {},
        [
          showDay(s) + (s.timed ? ', ' + showTime(s) : ''),
          mins > 4 && mins < 600 && T(`${mins} Minuten`, X`${mins} minutes`),
          s.games?.length && games_(s.games.length),
          busy && T('Suche Shopseiten …', 'Looking up shop pages …'),
        ]
          .filter(Boolean)
          .join('  ·  ')
      )
    );
  };
  const f = (SH.f[id] ??= { set: 'all', q: '', genre: '', price: '', when: '', shop: '', sort: '' }),
    has = { wish: g => !!wishOf(g), shop: g => (g.links || []).some(x => shown(x.p) && here(x.p)), own: g => !!owned(g.title), demo: g => !!g.demo },
    mine = h('div'),
    grid = h('div.shgames'),
    count = h('p.muted.small.shcount', { role: 'status' }),
    bar = h('div.shtools'),
    word = h('input', {
      type: 'search',
      value: f.q,
      placeholder: T('Spiel suchen', 'Search games'),
      oninput: e => {
        f.q = e.target.value;
        list();
      },
    });
  const list = () => {
    const q = norm(f.q),
      l = data.games || [];
    const base = l.filter(
      g =>
        (f.set === 'all' || has[f.set](g)) &&
        (!f.q.trim() || norm(g.title).includes(q)) &&
        (!f.genre || (g.genres || []).includes(f.genre)) &&
        (!f.when || (f.when === 'out') === isOut(g)) &&
        (!f.shop || (g.links || []).some(x => x.p === f.shop))
    );
    const fits = g => g.price != null && (f.price === 'free' ? g.price === 0 : f.price === 'sale' ? g.cut > 0 : worth(g.price, g.currency) <= +f.price),
      v = f.price ? base.filter(fits) : [...base],
      last = x => (x == null ? Infinity : x);
    const by = {
      title: (a, b) => a.title.localeCompare(b.title, loc()),
      date: (a, b) => dateKey(a).localeCompare(dateKey(b)),
      price: (a, b) => last(worth(a.price, a.currency)) - last(worth(b.price, b.currency)) || 0,
      cut: (a, b) => (b.cut || 0) - (a.cut || 0),
    }[f.sort];
    if (by) v.sort(by);
    const blind = f.price ? base.filter(g => g.price == null).length : 0,
      any = f.set !== 'all' || f.q.trim() || f.genre || f.price || f.when || f.shop;
    count.replaceChildren(
      ...(any
        ? [
            T(`${v.length} von ${l.length} Spielen`, X`${v.length} of ${games_(l.length)}`),
            blind ? T(`. Bei ${blind} ist kein Preis bekannt.`, X`. No price is known for ${blind}.`) : '',
            ' ',
            h(
              'button.link',
              {
                onclick: () => {
                  Object.assign(f, { set: 'all', q: '', genre: '', price: '', when: '', shop: '' });
                  word.value = '';
                  draw();
                },
              },
              T('Filter zurücksetzen', 'Reset filters')
            ),
          ]
        : [])
    );
    grid.replaceChildren(...v.map(g => showGame(g, list)));
  };
  const choose = (key, label, opts) =>
    h(
      'select',
      {
        'aria-label': label,
        onchange: e => {
          f[key] = e.target.value;
          list();
        },
      },
      opts.map(([v, t]) => h('option', { value: v, selected: v === f[key] }, t))
    );
  const draw = () => {
    const l = data.games || [];
    if (!l.length)
      return out.replaceChildren(
        h(
          'p.muted',
          {},
          ahead(data)
            ? T('Die Spiele stehen hier, sobald die Konferenz gelaufen ist.', 'The games appear here once the showcase has aired.')
            : T('Für diese Konferenz liegt keine Spieleliste vor.', 'There is no list of games for this showcase.')
        )
      );
    const sets = [
        ['all', T('Alle', 'All')],
        ['shop', T('Mit Shopseite', 'With a shop page')],
        ['demo', T('Mit Demo', 'With a demo')],
        ['wish', T('Wunschliste', 'Wishlist')],
        ['own', T('Bibliothek', 'Library')],
      ].filter(([k]) => k === 'all' || k === f.set || l.some(has[k])),
      genres = GENRES()
        .map(([k, t]) => [k, t, l.filter(g => (g.genres || []).includes(k)).length])
        .filter(x => x[2])
        .sort((a, b) => b[2] - a[2]),
      paid = l.filter(g => g.price != null),
      upTo = n => T('Bis ', 'Up to ') + cash(n),
      shops = catalog().filter(s => l.some(g => (g.links || []).some(x => x.p === s))),
      typed = document.activeElement === word;
    bar.replaceChildren(
      ...[
        sets.length > 1 &&
          segment(sets, f.set, x => {
            f.set = x;
            list();
          }),
        l.length > 12 && find(word),
        genres.length > 1 && choose('genre', T('Genre', 'Genre'), [['', T('Alle Genres', 'All genres')], ...genres.map(([k, t, n]) => [k, `${t} (${n})`])]),
        paid.length > 1 &&
          choose('price', T('Preis', 'Price'), [
            ['', T('Jeder Preis', 'Any price')],
            ...(paid.some(g => g.cut > 0) || f.price === 'sale' ? [['sale', T('Im Angebot', 'On sale')]] : []),
            ...(paid.some(g => g.price === 0) || f.price === 'free' ? [['free', T('Kostenlos', 'Free')]] : []),
            ...steps()
              .slice(1)
              .map(n => [String(n), upTo(n)]),
          ]),
        l.some(isOut) &&
          l.some(g => isOut(g) === false) &&
          choose('when', T('Erscheinung', 'Release'), [
            ['', T('Jeder Termin', 'Any release date')],
            ['out', T('Schon erschienen', 'Already released')],
            ['soon', T('Kommt noch', 'Upcoming')],
          ]),
        shops.length > 1 && choose('shop', T('Shop', 'Shop'), [['', T('Alle Shops', 'All shops')], ...shops.map(s => [s, P(s).name])]),
        l.length > 2 &&
          choose('sort', T('Sortierung', 'Sorting'), [
            ['', T('Reihenfolge der Liste', 'Order of the list')],
            ['title', T('Nach Titel', 'By title')],
            ['date', T('Nach Termin', 'By date')],
            ...(paid.length > 1
              ? [
                  ['price', T('Nach Preis', 'By price')],
                  ['cut', T('Nach Rabatt', 'By discount')],
                ]
              : []),
          ]),
      ].filter(Boolean)
    );
    list();
    const picks = ahead(data) ? [] : forYou(l);
    mine.replaceChildren(
      ...(picks.length
        ? [
            h('h2.sect', {}, T('Das war für dich dabei', 'In it for you')),
            h(
              'div.shgames.along',
              {},
              picks.map(x => showGame(x[1], draw, x[2]))
            ),
            h('h2.sect', {}, T('Alle gezeigten Spiele', 'All games shown')),
          ]
        : [])
    );
    out.replaceChildren(mine, bar, count, grid);
    if (typed) word.focus();
  };
  page.append(
    head,
    out,
    h(
      'p.muted.small',
      {},
      T('Spieleliste: ', 'List of games: '),
      h('button.link', { onclick: () => openUrl(data.page || 'https://www.igdb.com/events') }, id.startsWith('nin-') ? 'Nintendo' : 'IGDB.com'),
      T(
        '. Preise: Steam, sonst Nintendo. Den vollen Vergleich zeigt die Spielseite.',
        '. Prices: Steam, otherwise Nintendo. The game page has the full comparison.'
      )
    )
  );
  top();
  api('show', { id })
    .then(async s => {
      data = s;
      top(s.games.length > 0);
      draw();
      settle();
      if (!s.games.length) return;
      data = await api('show', { id, shops: true }).catch(() => s);
      if (!out.isConnected) return;
      top();
      draw();
    })
    .catch(e => out.replaceChildren(h('p.err', {}, String(e?.message || e))));
}
