const WN = { q: '', sort: 'pct' };

function pWins(box, d) {
  if (!d.ach.length)
    return box.append(
      h(
        'p.muted',
        {},
        T(
          'Noch keine Erfolge. Sie kommen beim Abgleich von Steam, Epic, GOG, Xbox, PlayStation und EA, wenn das Konto verbunden ist.',
          'No achievements yet. They arrive on sync from Steam, Epic, GOG, Xbox, PlayStation and EA once the account is connected.'
        )
      ),
      h('button.btn.pri', { onclick: () => syncAll() }, T('Jetzt abgleichen', 'Sync now'))
    );
  const got = d.ach.reduce((a, x) => a + x.got, 0),
    all = d.ach.reduce((a, x) => a + x.all, 0),
    full = d.ach.filter(a => a.got === a.all),
    begun = d.ach.filter(a => a.got),
    avg = begun.reduce((a, x) => a + x.got / x.all, 0) / Math.max(1, begun.length),
    score = d.ach.reduce((a, x) => a + (x.score || 0), 0),
    plt = d.ach.filter(a => a.platinum).length;
  const near = d.ach
      .filter(a => a.got < a.all && a.got / a.all >= 0.7)
      .sort((a, b) => a.all - a.got - (b.all - b.got))
      .slice(0, 9),
    per = group(
      d.ach,
      a => a.p,
      a => a.got
    ).filter(x => known_(x.t)),
    rare = h('div'),
    list = h('div');
  const draw = () => {
    const q = norm(WN.q || ' ').trim(),
      l = d.ach
        .filter(a => a.got && (!q || a.g.key.includes(q)))
        .sort({ pct: (a, b) => b.got / b.all - a.got / a.all, got: (a, b) => b.got - a.got, open: (a, b) => a.all - a.got - (b.all - b.got) }[WN.sort]);
    list.replaceChildren(
      bars(
        l.slice(0, 100).map(a => ({ icon: dot(a.p), t: a.g.title, v: a.got / a.all, x: `${a.got} / ${a.all}`, click: () => go('game', a.g.key) })),
        1
      )
    );
  };
  draw();
  box.append(
    ...[
      h(
        'div.figs',
        {},
        fig(T('Erfolge', 'Achievements'), num(got), T(`von ${num(all)}`, X`of ${num(all)}`)),
        fig(T('Alles geholt', 'Completed'), games_(full.length)),
        fig(T('Im Schnitt', 'On average'), Math.round(avg * 100) + ' %', T('in begonnenen Spielen', 'in games you started')),
        score ? fig('Gamerscore', num(score)) : '',
        plt ? fig(T('Platin', 'Platinum'), num(plt)) : ''
      ),
      huntBox(),
      near.length
        ? sect(
            T('Da fehlt nicht mehr viel', 'Almost there'),
            h(
              'div.minis',
              {},
              near.map(a =>
                mini(a.g, T(`Noch ${plural(a.all - a.got, 'Erfolg', 'Erfolge')}`, X`${N(a.all - a.got, '', '', 'achievement', 'achievements')} left`))
              )
            )
          )
        : '',
      P('steam').connected ? sect(T('Deine seltensten Erfolge', 'Your rarest achievements'), rare) : '',
      full.length
        ? sect(
            T('Alles geholt', 'Completed'),
            h(
              'div.minis',
              {},
              full.slice(0, 18).map(a => mini(a.g, `${a.all} / ${a.all}`))
            )
          )
        : '',
      per.length > 1
        ? sect(T('Nach Plattform', 'By platform'), bars(per.map(x => ({ icon: dot(x.t), t: P(x.t).name, v: x.v, x: num(x.v), tip: games_(x.n) }))))
        : '',
      h(
        'section.psec',
        {},
        h(
          'div.sect',
          {},
          h('h2', {}, T('Alle Spiele mit Erfolgen', 'All games with achievements')),
          h(
            'div.wtools',
            {},
            find(
              h('input', {
                type: 'search',
                placeholder: T('Spiel suchen', 'Find a game'),
                value: WN.q,
                oninput: e => {
                  WN.q = e.target.value;
                  draw();
                },
              })
            ),
            h(
              'select',
              {
                'aria-label': T('Sortierung', 'Sort'),
                onchange: e => {
                  WN.sort = e.target.value;
                  draw();
                },
              },
              [
                ['pct', T('Am weitesten zuerst', 'Furthest first')],
                ['open', T('Wenigste offen', 'Fewest left')],
                ['got', T('Meiste geholt', 'Most earned')],
              ].map(([v, t]) => h('option', { value: v, selected: WN.sort === v }, t))
            )
          )
        ),
        list
      ),
    ].filter(Boolean)
  );
  if (P('steam').connected) {
    rare.append(h('div.loading', {}, T('Lade …', 'Loading …')));
    api('rarest')
      .then(l => {
        const byId = new Map(d.l.flatMap(g => g.entries.filter(e => e.platform === 'steam').map(e => [e.id, g])));
        rare.replaceChildren(
          l.length
            ? h(
                'div.rares',
                {},
                l.slice(0, 12).map(a => {
                  const g = byId.get(a.app);
                  return h(
                    'button.rare',
                    { onclick: () => g && go('game', g.key) },
                    pic([a.icon], ph),
                    h(
                      'div',
                      {},
                      h('b', {}, a.name),
                      h('span.muted', {}, g?.title || ''),
                      h(
                        'span.muted',
                        {},
                        a.rare != null ? T(`Haben ${a.rare.toLocaleString(loc())} % der Spieler`, X`${a.rare.toLocaleString(loc())}% of players have it`) : ''
                      )
                    )
                  );
                })
              )
            : h('p.muted', {}, T('Steam nennt gerade keine.', 'Steam lists none right now.'))
        );
      })
      .catch(e => rare.replaceChildren(h('p.muted', {}, String(e))));
  }
}

function huntBox() {
  const box = h('section.psec.hunt');
  const draw = v => {
    const done = v.got >= v.goal,
      days = Math.max(1, Math.ceil((v.ends - now()) / 86400)),
      games = v.games.map(x => [x, S.lib.find(g => g.key === x.key)]).filter(x => x[1]);
    box.replaceChildren(
      h(
        'div.sect',
        {},
        h('h2', {}, T('Wochenziel', 'Weekly goal')),
        segment(
          [3, 5, 10].map(n => [n, N(n, 'Erfolg', 'Erfolge', 'achievement', 'achievements')]),
          v.goal,
          n => run({ goal: n })
        )
      ),
      h(
        'div.hbar',
        { role: 'progressbar', 'aria-valuenow': v.got, 'aria-valuemax': v.goal },
        h('i', { style: { width: Math.min(100, (v.got / v.goal) * 100) + '%' } })
      ),
      h(
        'p',
        {},
        h('b', {}, `${v.got} / ${v.goal}`),
        ' ',
        done ? T('Geschafft!', 'Done!') : T(`Noch ${plural(days, 'Tag', 'Tage')}`, X`${N(days, '', '', 'day', 'days')} left`),
        v.streak > 1 ? T(`, ${v.streak} Wochen in Folge`, X`, ${v.streak} weeks in a row`) : ''
      ),
      games.length
        ? h(
            'div.minis',
            {},
            games.map(([x, g]) =>
              h(
                'div.hgame',
                {},
                mini(
                  g,
                  T(`Noch ${plural(x.all - x.got, 'Erfolg', 'Erfolge')}`, X`${N(x.all - x.got, '', '', 'achievement', 'achievements')} left`) +
                    (x.new ? T(`, ${x.new} neu`, X`, ${x.new} new`) : '')
                ),
                h('button.btn.icon', { title: T('Anderes Spiel vorschlagen', 'Suggest another game'), onclick: () => run({ swap: x.key }) }, ico('swap'))
              )
            )
          )
        : '',
      v.past.length
        ? h(
            'div.weeks',
            { 'aria-label': T('Vergangene Wochen', 'Past weeks') },
            v.past.slice(-12).map(p =>
              h('i', {
                class: p.got >= p.goal ? 'ok' : '',
                'data-tip': T(`Woche ab ${day(p.week * 86400)}: ${p.got} von ${p.goal}`, X`Week of ${day(p.week * 86400)}: ${p.got} of ${p.goal}`),
                tabIndex: 0,
              })
            )
          )
        : ''
    );
  };
  const run = guard(async set => draw(await api('hunt', set)));
  run({});
  return box;
}
