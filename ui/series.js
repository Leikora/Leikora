S.series = [];
const SR = { miss: false };
const loadSeries = () => api('series').then(l => (S.series = l));
const seriesBtn = () =>
  S.set.series !== false &&
  S.series.length > 0 &&
  h('button.btn.icon', { title: T('Spielereihen', 'Game series'), 'aria-label': T('Spielereihen', 'Game series'), onclick: () => go('series') }, ico('series'));
const partGame = p => S.lib.find(g => g.key === p.key);
const mineToo = g => !!g?.entries.some(e => !e.extra?.pass);
const soon = p => !p.at || p.at > now();
const partArt = p => {
  const g = partGame(p);
  return pic(g ? covers(g) : p.steam ? [steamImg(p.steam, 'library_600x900.jpg'), steamImg(p.steam)] : [], () =>
    h('div.nocover', { style: g ? colorOf(g) : {} }, p.title)
  );
};
const seriesSum = s => {
  const own = s.games.map(partGame).filter(mineToo),
    done = own.filter(g => g.status === 'done').length,
    miss = s.games.filter(p => !mineToo(partGame(p)) && !soon(p)).length;
  return { own: own.length, done, miss, all: s.games.length };
};
const seriesText = s => {
  const n = seriesSum(s);
  return [
    T(`${n.own} von ${n.all} im Besitz`, X`${n.own} of ${n.all} owned`),
    n.done ? T(`${n.done} durchgespielt`, X`${n.done} finished`) : '',
    n.miss ? T(`${n.miss} ${n.miss === 1 ? 'fehlt' : 'fehlen'}`, X`${n.miss} missing`) : '',
  ]
    .filter(Boolean)
    .join(', ');
};

function partCard(p, here, price) {
  const g = partGame(p),
    line = h(
      'span.muted',
      {},
      mineToo(g)
        ? STATUS()[statusOf(g)]
        : g
          ? T('Spielbar, aber nicht gekauft', 'Playable, but not bought')
          : soon(p)
            ? p.at
              ? T('Erscheint ', 'Coming ') + day(p.at)
              : T('Noch ohne Termin', 'No release date yet')
            : T('Fehlt dir', 'Not owned')
    );
  if (price && !mineToo(g) && !soon(p)) price(p, line);
  return h(
    'button.part',
    {
      class: here ? 'here' : g ? '' : 'off',
      'aria-current': here ? 'true' : null,
      onclick: () => !here && (g ? go('game', g.key) : go('detail', { title: p.title, steam: p.steam || undefined })),
    },
    h('div', {}, partArt(p), g?.status === 'done' ? h('i.fin', { title: T('Durchgespielt', 'Finished') }, ico('check')) : ''),
    h('b', {}, p.title),
    h('span.muted', {}, p.at ? new Date(p.at * 1000).getFullYear() : ''),
    line
  );
}

function seriesPrices(root, done) {
  const wait = [],
    best_ = [];
  let on = 0;
  const run = async () => {
    if (!wait.length || !root.isConnected) return on || done?.(best_);
    on++;
    const [p, line] = wait.shift(),
      r = await api('prices', { title: p.title, steam: p.steam || undefined }).catch(() => null),
      o = r?.offers.find(o => o.price != null);
    if (o) {
      best_.push(o);
      line.replaceChildren(h('b', {}, T('ab ', 'from ') + money(o.price, o.currency)), T(' bei ', ' at ') + o.shop);
      line.classList.remove('muted');
    } else if (r) line.textContent = T('Gerade nirgends im Angebot deiner Shops', 'Not sold by your shops right now');
    on--;
    run();
  };
  return {
    add: (p, line) => {
      wait.push([p, line]);
      line.textContent = T('Suche Preis …', 'Checking price …');
    },
    go: () => (run(), run()),
  };
}

function seriesSection(title, steam) {
  const s = h('section.gsec', { hidden: true }),
    key = norm(title),
    here = p => p.key === key || (steam && String(p.steam) === String(steam)) || norm(p.title) === key;
  const draw = l => {
    if (!l.length) return;
    s.hidden = false;
    s.replaceChildren(
      ...l.slice(0, 2).flatMap(x => [
        h(
          'h2.sect',
          {},
          T('Reihe: ', 'Series: ') + x.name,
          h('small', {}, seriesText(x)),
          S.series.some(y => y.id === x.id) ? h('button.link', { onclick: () => go('series', x.id) }, T('Mit Preisen ansehen', 'View with prices')) : ''
        ),
        h(
          'div.parts.along',
          {},
          x.games.map(p => partCard(p, here(p)))
        ),
      ])
    );
    for (const e of s.querySelectorAll('.here')) e.parentNode.scrollLeft += e.getBoundingClientRect().left - e.parentNode.getBoundingClientRect().left - 160;
  };
  const known = S.series.filter(x => x.games.some(here));
  if (S.set.series === false) return s;
  if (known.length) setTimeout(() => draw(known));
  else if (steam)
    api('series', { steam: String(steam), fresh: true })
      .then(l => draw(l))
      .catch(() => {});
  return s;
}

function series(main, id, top) {
  const one = S.series.find(s => s.id === id),
    page = h('div.page'),
    sc = h('div.scroll', {}, page);
  main.replaceChildren(sc);
  if (one) {
    const sum = h('p.muted', {}, seriesText(one)),
      q = seriesPrices(page, l => {
        const c = l[0]?.currency;
        const all = seriesSum(one).miss;
        if (l.length > 1 && l.every(o => o.currency === c))
          sum.append(
            l.length === all
              ? T('. Alle fehlenden Teile zusammen ab ', '. All missing parts together from ')
              : T(`. ${l.length} von ${all} fehlenden Teilen zusammen ab `, X`. ${l.length} of ${all} missing parts together from `),
            h(
              'b',
              {},
              money(
                l.reduce((a, o) => a + o.price, 0),
                c
              )
            )
          );
      });
    page.append(
      h('div.head', {}, h('h1', {}, one.name), h('button.btn', { onclick: () => go('series') }, T('Alle Reihen', 'All series'))),
      sum,
      h(
        'div.parts',
        {},
        one.games.map(p => partCard(p, false, q.add))
      )
    );
    q.go();
  } else {
    const l = S.series.filter(s => !SR.miss || seriesSum(s).miss),
      n = s => seriesSum(s);
    page.append(
      h(
        'div.head',
        {},
        h('h1', {}, T('Spielereihen', 'Game series')),
        segment(
          [
            [false, T('Alle', 'All')],
            [true, T('Mit fehlenden Teilen', 'With missing parts')],
          ],
          SR.miss,
          v => {
            SR.miss = v;
            again();
          }
        )
      ),
      l.length
        ? h(
            'div.serl',
            {},
            l.map(s =>
              h(
                'button',
                { onclick: () => go('series', s.id) },
                h('b', {}, s.name),
                h('span.muted', {}, seriesText(s)),
                h(
                  'i.prog',
                  { 'aria-hidden': 'true' },
                  h('u', { style: { width: (n(s).own / n(s).all) * 100 + '%' } }),
                  h('u.fin', { style: { width: (n(s).done / n(s).all) * 100 + '%' } })
                ),
                h(
                  'span.heads',
                  {},
                  s.games.slice(0, 9).map(p => h('span', { class: partGame(p) ? '' : 'off' }, partArt(p))),
                  s.games.length > 9 ? h('em', {}, `+${s.games.length - 9}`) : ''
                )
              )
            )
          )
        : h(
            'p.muted',
            {},
            S.series.length
              ? T('Von keiner Reihe fehlt dir ein Teil.', 'You are not missing a part of any series.')
              : T(
                  'Leikora sucht die Reihen zu deinen Spielen im Hintergrund. Schau später noch einmal vorbei.',
                  'Leikora looks up the series of your games in the background. Check back later.'
                )
          ),
      h('p.muted.small', {}, T('Welche Spiele zu einer Reihe gehören, steht bei Wikidata.', 'Which games belong to a series comes from Wikidata.'))
    );
  }
  sc.scrollTop = top || 0;
}
