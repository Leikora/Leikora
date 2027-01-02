function bars(rows, max) {
  max = max || Math.max(1, ...rows.map(r => r.v));
  return h(
    'div.bars',
    {},
    rows.map(r =>
      h(
        r.click ? 'button.bar' : 'div.bar',
        { onclick: r.click, 'data-tip': r.tip },
        r.icon || '',
        h('span', {}, r.t),
        h('i', {}, h('u', { style: { width: Math.max(r.v ? 1 : 0, (r.v / max) * 100) + '%' } })),
        h('b', {}, r.x)
      )
    )
  );
}

function columns(l, lab) {
  const max = Math.max(1, ...l.map(c => c.v)),
    top = l.reduce((a, c, i) => (c.v > l[a].v ? i : a), 0);
  return h(
    'div.cols2',
    { role: 'group', 'aria-label': lab },
    l.map((c, i) =>
      h(
        'div',
        { tabIndex: 0, 'data-tip': c.tip, 'aria-label': c.tip },
        h('b', {}, i === top && c.v ? c.x : ''),
        h('i', { class: c.v ? '' : 'nil', style: { height: Math.max(2, (c.v / max) * 116) + 'px' } }),
        h('span', {}, c.t)
      )
    )
  );
}
const fig = (t, v, sub, click) => h(click ? 'button.fig' : 'div.fig', { onclick: click }, h('span', {}, t), h('b', {}, v), sub ? h('small', {}, sub) : '');
const sect = (t, ...k) => h('section.psec', {}, h('h2', {}, t), ...k);
const mini = (g, sub, click) =>
  h(
    'button.mini',
    { onclick: click || (() => go('game', g.key)) },
    pic(covers(g), () => h('div.nocover', { style: colorOf(g) })),
    h('div', {}, h('b', {}, g.title), h('span.muted', {}, sub))
  );

function dayTip(d, date, o) {
  const k = dkey(date / 1000),
    l = [...(d.daily.get(k) || [])].sort((a, b) => b[1] - a[1]),
    m = d.days.get(k);
  return [
    date.toLocaleDateString(loc(), { weekday: 'short', day: 'numeric', ...o }) + ': ' + (m ? hours(m) : T('nicht gespielt', 'not played')),
    ...l.slice(0, 8).map(([g, n]) => `${byKey(g)?.title || T('Nicht mehr in der Bibliothek', 'No longer in your library')}: ${hours(n)}`),
    ...(l.length > 8 ? [T(`und ${l.length - 8} weitere`, X`and ${l.length - 8} more`)] : []),
  ].join('\n');
}

function heat(data, year) {
  const { days } = data,
    first = new Date(year, 0, 1),
    lead = (first.getDay() + 6) % 7,
    n = Math.round((new Date(year + 1, 0, 1) - first) / 864e5),
    max = Math.max(60, ...[...days].filter(([k]) => k.startsWith(year)).map(x => x[1])),
    cells = [];
  for (let i = 0; i < n; i++) {
    const d = new Date(year, 0, 1 + i, 12),
      k = dkey(d / 1000),
      m = days.get(k) || 0;
    cells.push(
      h('i', {
        class: d > new Date() ? 'fut' : '',
        style: {
          'grid-row': ((lead + i) % 7) + 2,
          'grid-column': Math.floor((lead + i) / 7) + 2,
          ...(m && { '--l': Math.round(24 + 76 * Math.min(1, m / max)) + '%' }),
        },
        'data-tip': dayTip(data, d, { month: 'long' }),
      })
    );
  }
  const months = [...Array(12)].map((_, m) =>
    h(
      'span',
      { style: { 'grid-row': 1, 'grid-column': Math.floor((lead + Math.round((new Date(year, m, 1) - first) / 864e5)) / 7) + 2 + ' / span 4' } },
      new Date(year, m, 1).toLocaleDateString(loc(), { month: 'short' })
    )
  );
  const wk = [0, 2, 4].map(i =>
    h('span.wk', { style: { 'grid-row': i + 2, 'grid-column': 1 } }, new Date(2024, 0, 1 + i).toLocaleDateString(loc(), { weekday: 'short' }))
  );
  return h(
    'div.heatwrap',
    {},
    h('div.heat', { role: 'img', 'aria-label': T(`Spielzeit je Tag im Jahr ${year}`, X`Playtime per day in ${year}`) }, months, wk, cells)
  );
}

function mosaic(l) {
  const box = h('div.mosaic', {
    role: 'group',
    'aria-label': T('Deine meistgespielten Spiele, Fläche nach Spielzeit', 'Your most played games, area by playtime'),
  });
  const lay = () => {
    const W = box.clientWidth,
      H = box.clientHeight;
    if (!W) return;
    const sum = l.reduce((a, g) => a + g.minutes, 0);
    let x = 0,
      y = 0,
      w = W,
      hh = H,
      i = 0;
    const out = [],
      area = g => (g.minutes / sum) * W * H;
    while (i < l.length) {
      const side = Math.min(w, hh);
      let row = [],
        s = 0,
        worst = Infinity;
      for (let j = i; j < l.length; j++) {
        const a = area(l[j]),
          s2 = s + a,
          r = [...row, a],
          wo = Math.max(...r.map(v => Math.max((side * side * v) / (s2 * s2), (s2 * s2) / (side * side * v))));
        if (wo > worst) break;
        row = r;
        s = s2;
        worst = wo;
      }
      const thick = s / side;
      let o = 0;
      for (const a of row) {
        const len = a / thick;
        out.push([l[i++], ...(w >= hh ? [x, y + o, thick, len] : [x + o, y, len, thick])]);
        o += len;
      }
      if (w >= hh) {
        x += thick;
        w -= thick;
      } else {
        y += thick;
        hh -= thick;
      }
    }
    box.replaceChildren(
      ...out.map(([g, a, b, c, d]) => {
        const [tall, land] = boxOf(g),
          st = g.entries.filter(e => e.platform === 'steam').map(e => steamImg(e.id));
        return h(
          'button',
          {
            style: { left: a + 'px', top: b + 'px', width: c - 3 + 'px', height: d - 3 + 'px' },
            'data-tip': `${g.title}: ${hours(g.minutes)}`,
            'aria-label': `${g.title}, ${hours(g.minutes)}`,
            onclick: () => go('game', g.key),
          },
          pic(c > d * 1.15 ? [land, ...st, ...heroes(g), ...covers(g)] : [tall, ...covers(g)], () =>
            h('div.nocover', { style: colorOf(g) }, c > 110 ? g.title : '')
          ),
          c > 92 && d > 60 ? h('span', {}, hours(g.minutes)) : ''
        );
      })
    );
  };
  const ro = new ResizeObserver(() => {
    clearTimeout(ro.t);
    ro.t = setTimeout(lay, 40);
  });
  ro.observe(box);
  stop.push(() => ro.disconnect());
  const need = l.filter(g => !(g.key in S.box)).map(g => g.key);
  if (need.length)
    api('boxart', { keys: need })
      .then(r => {
        for (const k of need) S.box[k] = r[k] || null;
        lay();
      })
      .catch(() => {});
  return box;
}
