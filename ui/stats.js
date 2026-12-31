const ST = { span: 30, year: new Date().getFullYear(), rank: 'v' };

function grown(d) {
  const by = new Map(d.bought.map(x => [x.t, x.n])),
    a = Math.min(...by.keys()),
    l = [...Array(new Date().getFullYear() - a + 1)].map((_, i) => a + i),
    from = [...new Set(d.l.flatMap(g => g.entries.filter(e => e.extra?.since).map(e => e.platform)))];
  let sum = 0;
  return sect(
    T('So ist deine Sammlung gewachsen', 'How your collection grew'),
    columns(
      l.map((y, i) => {
        const n = by.get(y) || 0;
        sum += n;
        return {
          v: n,
          x: num(n),
          t: l.length > 12 && (l.length - 1 - i) % 2 ? '' : y,
          tip: T(`${y}: ${games_(n)} dazu, zusammen ${num(sum)}`, X`${y}: ${games_(n)} added, ${num(sum)} in total`),
        };
      }),
      T('Neue Spiele je Jahr', 'New games per year')
    ),
    h('p.muted', {}, T(`Das Kaufdatum nennen: ${namesOf(...from)}.`, X`Purchase dates come from ${namesOf(...from)}.`))
  );
}

function pStats(box, d) {
  const years = [...new Set([new Date().getFullYear(), ...[...d.days.keys()].map(k => +k.slice(0, 4))])].sort((a, b) => b - a),
    hb = h('div'),
    cb = h('div');
  const drawHeat = () => hb.replaceChildren(heat(d.days, ST.year));
  drawHeat();
  const drawCols = () => {
    const t = new Date();
    let l;
    if (ST.span === 30)
      l = [...Array(30)].map((_, i) => {
        const x = new Date(t.getFullYear(), t.getMonth(), t.getDate() - 29 + i, 12),
          m = d.days.get(dkey(x / 1000)) || 0;
        return {
          v: m,
          x: hours(m),
          t: i % 5 === 4 ? x.getDate() + '.' : '',
          tip: x.toLocaleDateString(loc(), { weekday: 'short', day: 'numeric', month: 'short' }) + ': ' + (m ? hours(m) : '0 h'),
        };
      });
    else
      l = [...Array(12)].map((_, i) => {
        const x = new Date(t.getFullYear(), t.getMonth() - 11 + i, 1),
          m = d.months.get(dkey(x / 1000 + 43200).slice(0, 7)) || 0;
        return {
          v: m,
          x: hours(m),
          t: x.toLocaleDateString(loc(), { month: 'short' }),
          tip: x.toLocaleDateString(loc(), { month: 'long', year: 'numeric' }) + ': ' + (m ? hours(m) : '0 h'),
        };
      });
    cb.replaceChildren(columns(l, T('Spielzeit im Verlauf', 'Playtime over time')));
  };
  drawCols();
  const wk = d.week.map((m, i) => {
    const n = new Date(2024, 0, 1 + i);
    return { v: m, x: hours(m), t: n.toLocaleDateString(loc(), { weekday: 'short' }), tip: n.toLocaleDateString(loc(), { weekday: 'long' }) + ': ' + hours(m) };
  });
  const hr = d.hour.map((m, i) => ({
    v: m,
    x: hours(Math.round(m)),
    t: i % 3 ? '' : i,
    tip: T(`${i} bis ${i + 1} Uhr: `, X`${i}:00 to ${i + 1}:00: `) + hours(Math.round(m)),
  }));
  const dist = [
    [0, 1, T('Nie', 'Never')],
    [1, 60, '< 1 h'],
    [60, 300, '1–5 h'],
    [300, 1200, '5–20 h'],
    [1200, 3000, '20–50 h'],
    [3000, 6000, '50–100 h'],
    [6000, 1e9, '> 100 h'],
  ].map(([a, b, t]) => {
    const n = d.l.filter(g => g.minutes >= a && g.minutes < b).length;
    return { t, v: n, x: num(n), tip: `${t}: ${games_(n)}` };
  });
  const plat = group(
    d.l.flatMap(g => [...new Set(g.entries.map(e => e.platform))].filter(known_).map(p => ({ p, g }))),
    x => x.p,
    x => x.g.entries.filter(e => e.platform === x.p).reduce((a, e) => a + (e.playtime_min || 0), 0)
  );
  const dev = group(
      d.l,
      g => g.facts?.d,
      g => g.minutes
    ),
    tags = topTags(d.l, g => g.minutes),
    dec = {};
  for (const g of d.l) if (g.facts?.y) dec[g.facts.y] = (dec[g.facts.y] || 0) + 1;
  const ys = Object.keys(dec).map(Number),
    yl = ys.length ? [...Array(Math.max(...ys) - Math.min(...ys) + 1)].map((_, i) => Math.min(...ys) + i).slice(-30) : [];
  const mode = [
    [T('Allein spielbar', 'Single player'), [2]],
    [T('Koop', 'Co-op'), COOP],
    [T('Gegeneinander', 'Versus'), [36, 37, 49]],
  ].map(([t, p]) => {
    const n = d.l.filter(g => plays(g, p)).length;
    return { t, v: n, x: games_(n) };
  });
  const fresh = d.l.filter(g => statusOf(g) === 'fresh'),
    known = fresh.filter(g => g.time),
    need = (known.reduce((a, g) => a + g.time, 0) / Math.max(1, known.length)) * fresh.length,
    tracked_ = d.since ? Math.max(7, (now() - d.since) / 86400) : 0,
    pace = tracked_ >= 14 ? [...d.days].reduce((a, [k, m]) => a + (k >= dkey(d.since) ? m : 0), 0) / tracked_ : 0;
  const rec = [],
    add = (t, g, s) => g && rec.push(mini(g, s, null, t)) && (rec.at(-1).dataset.t = t);
  const rank = h('div'),
    drawRank = () =>
      rank.replaceChildren(
        bars(
          [...(ST.dev ? dev : tags)]
            .sort((a, b) => b[ST.rank] - a[ST.rank])
            .slice(0, 12)
            .map(x => ({ t: x.t, v: x[ST.rank], x: ST.rank === 'v' ? hours(Math.round(x.v)) : games_(x.n), tip: `${hours(Math.round(x.v))}, ${games_(x.n)}` }))
        )
      );
  drawRank();
  const nearly = AUTO().near[1],
    old = d.played.filter(g => g.facts?.y).sort((a, b) => a.facts.y - b.facts.y)[0],
    gone = d.played.filter(g => g.last && g.minutes > 1200).sort((a, b) => a.last - b.last)[0],
    ln = d.longest && d.by.get(d.longest.k),
    near = d.l.filter(g => nearly(g) && left(g) > 0).sort((a, b) => left(a) - left(b))[0],
    fav = d.l.filter(g => g.rating === 5).sort((a, b) => b.minutes - a.minutes)[0],
    bought_ = g => g.entries.filter(e => !e.extra?.pass).length,
    many = [...d.l].sort((a, b) => bought_(b) - bought_(a))[0];
  add(
    T('Am meisten gespielt', 'Most played'),
    d.top[0],
    d.top[0] &&
      T(
        `${hours(d.top[0].minutes)}, das sind ${pct(d.top[0].minutes, d.total)} % deiner Zeit`,
        X`${hours(d.top[0].minutes)}, ${pct(d.top[0].minutes, d.total)}% of your time`
      )
  );
  add(T('Längste Sitzung', 'Longest session'), ln, d.longest && `${hours(d.longest.m)}, ${day(d.longest.at)}`);
  add(T('Fast durch', 'Nearly finished'), near, near && T(`Noch etwa ${hours(left(near))}`, X`About ${hours(left(near))} left`));
  add(
    T('Lange verlassen', 'Long abandoned'),
    gone,
    gone && T(`${hours(gone.minutes)}, zuletzt ${day(gone.last)}`, X`${hours(gone.minutes)}, last ${day(gone.last)}`)
  );
  add(T('Ältestes gespieltes', 'Oldest played'), old, old && T(`Erschienen ${old.facts.y}`, X`Released ${old.facts.y}`));
  add(T('Am längsten bei dir', 'Yours the longest'), d.elder, d.elder && T(`Seit ${day(d.elder.since)}`, X`Since ${day(d.elder.since)}`));
  add(T('Dein erstes Spiel', 'Your first game'), d.debut, d.debut && T(`Zuerst gespielt ${day(d.debut.first)}`, X`First played ${day(d.debut.first)}`));
  add(T('Dein Liebling', 'Your favourite'), fav, fav && T('5 Sterne von dir', '5 stars from you'));
  if (many && bought_(many) > 1) add(T('Am häufigsten gekauft', 'Owned most often'), many, T(`${bought_(many)} Versionen`, X`${bought_(many)} copies`));
  box.append(
    ...[
      h(
        'section.psec',
        {},
        h(
          'div.sect',
          {},
          h('h2', {}, T('Spielzeit im Verlauf', 'Playtime over time')),
          segment(
            [
              [30, T('30 Tage', '30 days')],
              [12, T('12 Monate', '12 months')],
            ],
            ST.span,
            v => {
              ST.span = v;
              drawCols();
            }
          )
        ),
        cb,
        tracked(d)
      ),
      h(
        'section.psec',
        {},
        h(
          'div.sect',
          {},
          h('h2', {}, T('Dein Jahr, Tag für Tag', 'Your year, day by day')),
          years.length > 1
            ? segment(
                years.map(y => [y, String(y)]),
                ST.year,
                v => {
                  ST.year = v;
                  drawHeat();
                }
              )
            : ''
        ),
        hb
      ),
      h(
        'div.duo',
        {},
        sect(T('An diesen Tagen', 'On these days'), columns(wk, T('Spielzeit je Wochentag', 'Playtime by weekday'))),
        sect(
          T('Zu diesen Uhrzeiten', 'At these hours'),
          d.exact
            ? columns(hr, T('Spielzeit je Uhrzeit', 'Playtime by hour'))
            : h(
                'p.muted',
                {},
                T(
                  'Uhrzeiten kennt Leikora von Spielen, die es selbst misst, und aus dem Steam-Protokoll auf diesem PC.',
                  'Leikora knows the time of day for games it measures itself, and from the Steam log on this PC.'
                )
              )
        )
      ),
      d.bought.length > 1 ? grown(d) : '',
      rec.length
        ? sect(
            T('Rekorde', 'Records'),
            h(
              'div.minis.rec',
              {},
              rec.map(r => h('div', {}, h('h3', {}, r.dataset.t), r))
            )
          )
        : '',
      h(
        'section.psec',
        {},
        h(
          'div.sect',
          {},
          segment(
            [
              [false, T('Genres', 'Genres')],
              [true, T('Studios', 'Studios')],
            ],
            !!ST.dev,
            v => {
              ST.dev = v;
              drawRank();
            }
          ),
          segment(
            [
              ['v', T('Nach Zeit', 'By time')],
              ['n', T('Nach Anzahl', 'By count')],
            ],
            ST.rank,
            v => {
              ST.rank = v;
              drawRank();
            }
          )
        ),
        tags.length ? rank : h('p.muted', {}, T('Die Genres deiner Spiele werden noch geladen.', 'Genres for your games are still loading.'))
      ),
      h(
        'div.duo',
        {},
        sect(
          T('Plattformen', 'Platforms'),
          bars(plat.sort((a, b) => b.n - a.n).map(x => ({ icon: dot(x.t), t: P(x.t).name, v: x.n, x: num(x.n), tip: `${games_(x.n)}, ${hours(x.v)}` })))
        ),
        sect(T('So lange bleibst du', 'How long you stay'), columns(dist, T('Spiele nach Spielzeit', 'Games by playtime')))
      ),
      h(
        'div.duo',
        {},
        sect(T('Spielarten', 'Modes'), bars(mode, d.l.length)),
        yl.length
          ? sect(
              T('Erscheinungsjahre', 'Release years'),
              columns(
                yl.map((y, i) => ({ v: dec[y] || 0, x: num(dec[y] || 0), t: (yl.length - 1 - i) % 5 ? '' : y, tip: `${y}: ${games_(dec[y] || 0)}` })),
                T('Spiele nach Erscheinungsjahr', 'Games by release year')
              )
            )
          : ''
      ),
      fresh.length
        ? sect(
            T('Dein Stapel', 'Your backlog'),
            h(
              'div.figs',
              {},
              fig(T('Nie gespielt', 'Never played'), num(fresh.length), null, () => openList('s:fresh')),
              known.length > 4
                ? fig(
                    T('Zeit für alle zusammen', 'Time for all of them'),
                    hours(Math.round(need)),
                    T(`geschätzt aus ${known.length} bekannten Spielzeiten`, X`estimated from ${known.length} known lengths`)
                  )
                : '',
              known.length > 4 && pace > 0
                ? fig(
                    T('In deinem Tempo', 'At your pace'),
                    T(
                      `${(need / pace / 365).toLocaleString(loc(), { maximumFractionDigits: 1 })} Jahre`,
                      X`${(need / pace / 365).toLocaleString(loc(), { maximumFractionDigits: 1 })} years`
                    ),
                    T(`bei ${hours(Math.round(pace))} am Tag`, X`at ${hours(Math.round(pace))} a day`)
                  )
                : ''
            )
          )
        : '',
    ].filter(Boolean)
  );
}
