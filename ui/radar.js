S.radar = {};
const loadRadar = async ids => {
  const l = [...new Set(ids.filter(Boolean).map(String))].filter(i => !(i in S.radar));
  if (!l.length) return false;
  const r = await api('radar', { ids: l });
  for (const i of l) S.radar[i] = r[i] || null;
  return true;
};
const radarOf = steam => S.radar[steam] || {};
const steamPage = steam => 'https://store.steampowered.com/app/' + steam;

function pulse(k) {
  if (!k.ea) return null;
  if (!k.patch) return { t: 'none', at: null };
  const at = k.patch.at,
    days = (now() - Math.max(at || 0, k.since || 0)) / 86400;
  return { t: days < 90 ? 'ok' : days < 180 ? 'slow' : 'old', at };
}
const agoLong = at => {
  const days = (now() - at) / 86400,
    f = new Intl.RelativeTimeFormat(loc(), { numeric: 'auto' });
  return days < 45 ? f.format(-Math.round(days), 'day') : days < 700 ? f.format(-Math.round(days / 30.4), 'month') : f.format(-Math.round(days / 365), 'year');
};
const lastPatch = p => (p.at ? T('Letztes Update ', 'Last update ') + agoLong(p.at) : T('Steam nennt kein einziges Update', 'Steam lists no update at all'));

function eaChip(steam) {
  const p = pulse(radarOf(steam));
  return (
    p &&
    h('span.pulse', { class: p.t, 'data-tip': p.t === 'none' ? '' : lastPatch(p) }, 'Early Access', p.t === 'old' ? T(', lange still', ', gone quiet') : '')
  );
}
const demoChip = steam =>
  h(
    'button.demo',
    { title: T('Demo auf der Steam-Seite holen', 'Get the demo on its Steam page'), onclick: guard(() => api('buy', { url: steamPage(steam) })) },
    T('Demo', 'Demo')
  );

function radarNote(steam, url) {
  const box = h('div', { hidden: true });
  if (!steam && !url) return box;
  loadRadar([steam])
    .then(() => {
      const k = radarOf(steam),
        p = pulse(k),
        at = k.demo ? 'Steam' : url && (/gog\.com\//.test(url) ? 'GOG' : 'Nintendo');
      if (!p && !at) return;
      const since = k.since ? T('Im Early Access seit ', 'In Early Access since ') + day(k.since) + '. ' : '',
        say =
          p &&
          {
            ok: [T('Early Access, wird gepflegt', 'Early Access, actively updated'), ''],
            slow: [T('Early Access, es wird ruhiger', 'Early Access, slowing down'), ''],
            old: [
              T('Early Access, lange kein Update', 'Early Access, no update for a long time'),
              T(' Es ist offen, ob das Spiel noch fertig wird.', ' It is uncertain whether the game will be finished.'),
            ],
            none: [
              T('Early Access', 'Early Access'),
              T('Wann zuletzt ein Update kam, war gerade nicht zu erfahren.', 'The date of the last update is not available right now.'),
            ],
          }[p.t];
      box.hidden = false;
      box.append(
        ...[
          p && h('div.note.pulsed', { class: p.t }, h('b', {}, say[0]), h('div', {}, since, p.t === 'none' ? '' : lastPatch(p) + '.', say[1])),
          at &&
            h(
              'div.note.demoed',
              {},
              h('div', {}, h('b', {}, T('Es gibt eine Demo', 'There is a demo')), h('div', {}, T('Erst ausprobieren, dann kaufen.', 'Try it before you buy.'))),
              h(
                'button.btn',
                { onclick: guard(() => api('buy', { url: k.demo ? steamPage(steam) : url })) },
                T(`Demo bei ${at} holen`, X`Get the demo at ${at}`)
              )
            ),
        ].filter(Boolean)
      );
    })
    .catch(() => {});
  return box;
}

const wordsOf = t =>
  (t || '')
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
const begins = (t, n) => n.join('').length > 3 && n.every((w, i) => t[i] === w);
function forYou(l) {
  const names = S.series.filter(s => s.games.some(partGame)).map(s => [wordsOf(s.name), s.name]),
    stems = S.lib.filter(g => !g.hidden && mineToo(g)).map(g => [wordsOf(g.title.split(/:| [-–] /)[0].replace(/\s+(\d+|[IVX]+)$/, '')), g]),
    out = [],
    rest = [];
  for (const g of l) {
    if (owned(g.title)) continue;
    const w = wordsOf(g.title),
      s = names.find(n => begins(w, n[0])),
      o =
        !s &&
        stems.find(([n]) => begins(w, n) && w.length > n.length && (/^(\d+|[ivx]+)$/.test(w[n.length]) || /^\s*[:–-]/.test(g.title.slice(n.join(' ').length))));
    if (wishOf(g)) out.push([0, g, T('Auf deiner Wunschliste', 'On your wishlist')]);
    else if (s) out.push([1, g, T('Aus deiner Reihe ', 'From your series ') + s[1]]);
    else if (o) out.push([1, g, T('Du hast ', 'You own ') + o[1].title]);
    else rest.push(g);
  }
  const you = tasteOf();
  if (you && l.length > 7)
    for (const g of rankFor(
      you,
      rest.map(g => ({ ...g, tn: (g.genres || []).map(x => [x, x]), cut: 0, was: g }))
    )
      .filter(g => g.fits.length > 1)
      .slice(0, 6))
      out.push([2, g.was, T('Dein Geschmack: ', 'Your taste: ') + g.fits.slice(0, 2).join(', ')]);
  return out.sort((a, b) => a[0] - b[0]).slice(0, 14);
}

const dlcSum = v => {
  const own = v.list.filter(o => o.own),
    free = v.list.filter(o => !o.own && !o.soon && o.price === 0),
    miss = v.list.filter(o => !o.own && !o.soon && o.price > 0),
    sum = miss.reduce((a, o) => a + o.price, 0),
    sets = v.sets
      .map(s => {
        const l = miss.filter(o => s.dlc.includes(o.steam));
        return { ...s, n: l.length, worth: l.reduce((a, o) => a + o.price, 0) };
      })
      .filter(s => s.n > 1 || (s.n && miss.length === 1)),
    good = sets.filter(s => s.worth - s.price > 0.5).sort((a, b) => b.worth - b.price - (a.worth - a.price))[0];
  return { own, free, miss, sum, good, full: [...sets].sort((a, b) => b.n - a.n || a.price - b.price)[0], cur: v.list[0]?.currency };
};
const dlcText = (v, n) =>
  [
    v.known
      ? T(`${n.own.length} von ${v.list.length} hast du`, X`${n.own.length} of ${v.list.length} owned`)
      : T(`${v.list.length} im Shop`, X`${v.list.length} in the shop`),
    n.miss.length && v.known ? T(`die fehlenden kosten ${amount(n.sum, n.cur)}`, X`the missing ones cost ${amount(n.sum, n.cur)}`) : '',
    n.free.length ? T(`${n.free.length} kostenlos`, X`${n.free.length} free`) : '',
  ]
    .filter(Boolean)
    .join(', ');
const setText = n =>
  n.good
    ? T(
        `${n.good.title} kostet ${amount(n.good.price, n.cur)} statt ${amount(n.good.worth, n.cur)} einzeln.`,
        X`${n.good.title} costs ${amount(n.good.price, n.cur)} instead of ${amount(n.good.worth, n.cur)} separately.`
      )
    : '';

let owning = null;
const askOwn = () => (owning ||= api('dlc_own').finally(() => (owning = null)));
function ownNote(v, done) {
  if (v.known && (v.fresh || v.tried)) return null;
  if (!v.tried && P('steam').connected) return h('p.muted', { role: 'status' }, T('Frage Steam, welche du schon hast …', 'Asking Steam which ones you own …'));
  if (v.known) return null;
  return h(
    'p.muted.ownask',
    {},
    T('Steam verrät gerade nicht, welche davon du schon hast.', 'Steam does not say right now which of these you own.'),
    P('steam').connected
      ? h('button.btn', { onclick: once(async () => (await api('dlc_own', { ask: true })) && done()) }, T('Bei Steam nachsehen', 'Check with Steam'))
      : h('button.btn', { onclick: () => go('settings', 'platforms') }, T('Steam verbinden', 'Connect Steam'))
  );
}

function dlcSection(steam) {
  const s = h('section.gsec', { hidden: true });
  if (!steam || !/^\d+$/.test(steam)) return s;
  let all = false;
  const draw = v => {
    const n = dlcSum(v),
      order = [...n.free, ...n.miss, ...v.list.filter(o => o.soon && !o.own), ...n.own],
      set = n.good || n.full;
    s.hidden = false;
    s.replaceChildren(
      ...[
        h('h2.sect', {}, T('Erweiterungen', 'Expansions'), h('small', {}, dlcText(v, n))),
        ownNote(v, () => get().then(draw)),
        set &&
          h(
            'div.note.demoed',
            {},
            h(
              'div',
              {},
              h('b', {}, n.good ? T('Im Paket günstiger', 'Cheaper as a set') : T('Einzeln günstiger', 'Cheaper separately')),
              h(
                'div',
                {},
                n.good
                  ? setText(n)
                  : T(
                      `${set.title} kostet ${amount(set.price, n.cur)}, einzeln zahlst du dafür ${amount(set.worth, n.cur)}.`,
                      X`${set.title} costs ${amount(set.price, n.cur)}, separately you pay ${amount(set.worth, n.cur)}.`
                    ),
                v.known
                  ? T(` Enthält ${set.n} von ${n.miss.length} fehlenden.`, X` Contains ${set.n} of ${n.miss.length} missing ones.`)
                  : T(` Enthält ${set.n} von ${n.miss.length} Erweiterungen.`, X` Contains ${set.n} of ${n.miss.length} expansions.`),
                set.bundle ? T(' Was du schon hast, zieht Steam beim Kauf noch ab.', ' Steam deducts what you already own at checkout.') : ''
              )
            ),
            h('button.btn', { onclick: guard(() => api('buy', { url: set.url })) }, T('Paket ansehen', 'View set'))
          ),
        h(
          'div.dlcs',
          {},
          order
            .slice(0, all ? 400 : 6)
            .map(o =>
              h(
                'button',
                { class: o.own ? 'have' : '', onclick: guard(() => api('buy', { url: steamPage(o.steam) })) },
                pic([o.image], ph),
                h('b', {}, o.title),
                o.own ? h('span.muted', {}, T('Hast du', 'Owned')) : o.soon ? h('span.muted', {}, T('Kommt noch', 'Upcoming')) : price(o)
              )
            )
        ),
        order.length > 6 &&
          h(
            'button.btn',
            {
              onclick: () => {
                all = !all;
                draw(v);
              },
            },
            all ? T('Weniger zeigen', 'Show fewer') : T(`Alle ${order.length} zeigen`, X`Show all ${order.length}`)
          ),
      ].filter(Boolean)
    );
  };
  const get = () => api('dlc', { id: String(steam) });
  get()
    .then(async v => {
      if (!v.list.length) return;
      draw(v);
      if (v.fresh) return;
      await askOwn().catch(() => false);
      if (s.isConnected) draw({ ...(await get()), tried: true });
    })
    .catch(() => {});
  return s;
}

const steamOf = g => g.entries.find(e => e.platform === 'steam' && !isKey(e) && !famOf(e))?.id;
const dlcBtn = () =>
  S.lib.some(steamOf) &&
  h(
    'button.btn.icon',
    {
      id: 'dlcbtn',
      title: T('Fehlende Erweiterungen', 'Missing expansions'),
      'aria-label': T('Fehlende Erweiterungen', 'Missing expansions'),
      onclick: () => go('dlc'),
    },
    ico('dlc')
  );

function dlcPage(main, _, top) {
  const l = S.lib
      .filter(g => steamOf(g) && !g.hidden && (g.favorite || g.minutes > 60))
      .sort((a, b) => (b.favorite ? 1 : 0) - (a.favorite ? 1 : 0) || b.minutes - a.minutes)
      .slice(0, 30),
    list = h('div.list2'),
    note = h('p.muted', { role: 'status' }),
    ask = h('div'),
    sc = h(
      'div.scroll',
      {},
      h(
        'div.page',
        { style: { 'max-width': '1080px' } },
        h('div.head', {}, h('h1', {}, T('Erweiterungen deiner Lieblingsspiele', 'Expansions for your favourite games'))),
        note,
        ask,
        list
      )
    ),
    got = new Map();
  main.replaceChildren(sc);
  let n = 0,
    bad = 0,
    tried = false;
  const draw = () => {
    const some = [...got.values()].find(v => v.list.length);
    ask.replaceChildren((some && ownNote({ ...some, tried }, () => load())) || '');
    const rows = l.filter(g => got.get(g)?.list.length).map(g => [g, got.get(g), dlcSum(got.get(g))]);
    note.textContent = !l.length
      ? T(
          'Hier stehen deine Favoriten und meistgespielten Steam-Spiele, sobald du welche hast.',
          'Your favourite and most played Steam games appear here once you have some.'
        )
      : n < l.length
        ? T(`Sehe bei Steam nach, ${n} von ${l.length} Spielen`, X`Checking Steam, ${n} of ${l.length} games`)
        : [
            rows.length
              ? T('Deine Favoriten und meistgespielten Steam-Spiele. Preise von Steam.', 'Your favourite and most played Steam games. Prices from Steam.')
              : T('Für deine Lieblingsspiele gibt es keine Erweiterungen.', 'There are no expansions for your favourite games.'),
            bad && T(`${bad} Spiele ließen sich nicht abfragen.`, X`${bad} games could not be checked.`),
          ]
            .filter(Boolean)
            .join(' ');
    list.replaceChildren(
      ...rows.map(([g, v, x]) =>
        h(
          'div.both.dlcrow',
          {},
          mini(g, dlcText(v, x)),
          h(
            'div.dlcend',
            {},
            v.known && !x.miss.length && !x.free.length
              ? h('span.muted', {}, T('Alles da', 'Complete'))
              : [
                  x.good ? h('span.better', {}, setText(x)) : '',
                  h('b', {}, x.sum ? amount(x.sum, x.cur) : x.free.length ? T('Kostenlos', 'Free') : T('Kommt noch', 'Coming soon')),
                ]
          )
        )
      )
    );
  };
  const run = async () => {
    const g = l[run.at++];
    if (!g || !sc.isConnected) return;
    const v = await api('dlc', { id: steamOf(g) }).catch(() => null);
    n++;
    if (v) got.set(g, v);
    else bad++;
    if (sc.isConnected) draw();
    return run();
  };
  const load = () => {
    run.at = n = bad = 0;
    draw();
    return Promise.all([run(), run(), run()]);
  };
  load().then(async () => {
    sc.scrollTop = sc.scrollTop || top || 0;
    const v = [...got.values()].find(v => v.list.length);
    if (!v || v.fresh) return;
    await askOwn().catch(() => false);
    tried = true;
    if (sc.isConnected) load();
  });
}

const RD = { sort: 'cost' };
function coopRound(box, who) {
  const name = id => (id === 'me' ? T('dir', 'you') : who.find(p => p.id === id)?.name || '?'),
    group = ['me', ...who.map(p => p.id)],
    names = l => new Intl.ListFormat(loc(), { type: 'conjunction' }).format(l.map(name));
  box.replaceChildren(h('div.loading', {}, T('Rechne aus, was euch wenig kostet …', 'Working out what costs you little …')));
  const me = box.turn;
  api('round', { ids: who.map(p => p.id) })
    .then(r => {
      if (!box.isConnected || me !== box.turn) return;
      const draw = () => {
        const l = r.list.filter(o => !FR.coop || o.coop),
          paid = l
            .filter(o => o.price > 0)
            .sort((a, b) => (RD.sort === 'own' ? b.own.length - a.own.length || a.cost - b.cost : a.cost - b.cost || b.own.length - a.own.length))
            .sort((a, b) => (RD.sort === 'wish' ? b.wish - a.wish : 0)),
          free = l.filter(o => o.price === 0).sort((a, b) => b.minutes - a.minutes);
        box.replaceChildren(
          h(
            'div.sect',
            {},
            h('h2', {}, T('Fehlt noch jemandem', 'Someone still needs it'), h('small.muted', {}, ' ' + paid.length)),
            h(
              'div.wtools',
              {},
              segment(
                [
                  ['cost', T('Günstigste für alle', 'Cheapest for everyone')],
                  ['own', T('Meiste haben es schon', 'Most already own it')],
                  ...(paid.some(o => o.wish) ? [['wish', T('Von deiner Wunschliste', 'From your wishlist')]] : []),
                ],
                RD.sort,
                v => {
                  RD.sort = v;
                  draw();
                }
              )
            )
          ),
          paid.length
            ? h(
                'div.list2',
                {},
                paid.slice(0, 40).map(o => {
                  const miss = group.filter(id => !o.own.includes(id));
                  return h(
                    'div.both',
                    {},
                    h(
                      'button.mini.wide',
                      { onclick: () => go('detail', pickHit(o)) },
                      pic([o.image], ph),
                      h(
                        'div',
                        {},
                        h('b', {}, o.title),
                        h(
                          'span.muted',
                          {},
                          miss.length === group.length ? T('Hat noch keiner von euch', 'None of you own it') : T('Fehlt ', 'Missing for ') + names(miss)
                        )
                      )
                    ),
                    h(
                      'div.dlcend',
                      {},
                      h('b', {}, amount(o.cost, o.currency)),
                      h('span.muted', {}, miss.length > 1 ? `${miss.length} × ${amount(o.price, o.currency)}` : '', o.cut > 0 ? ` (−${o.cut} %)` : '')
                    )
                  );
                })
              )
            : h('p.muted', {}, T('Kein passendes Spiel gefunden.', 'No matching game found.')),
          free.length
            ? h(
                'p.muted',
                {},
                T('Für alle kostenlos: ', 'Free for everyone: '),
                free.slice(0, 8).map((o, i) => [i ? ', ' : '', h('button.link', { onclick: () => go('detail', pickHit(o)) }, o.title)])
              )
            : '',
          h(
            'p.muted.small',
            {},
            T('Gerechnet mit Steam-Preisen in deiner Währung, je fehlendem Exemplar.', 'Based on Steam prices in your currency, per missing copy.')
          )
        );
      };
      draw();
    })
    .catch(e => box.replaceChildren(h('p.muted', {}, String(e?.message || e))));
}
