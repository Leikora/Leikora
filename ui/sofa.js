const SO = { row: 0, i: {} };
function sofa(main) {
  const all = S.lib.filter(g => !g.hidden),
    rec = all.filter(g => g.last && best(g)).sort((a, b) => b.last - a.last),
    pc = all.filter(best);
  const rows = [
    [T('Zuletzt gespielt', 'Recently played'), rec.slice(0, 40)],
    [T('Installiert', 'Installed'), pc.filter(g => g.installed)],
    [T('Gerade dran', 'Playing'), pc.filter(g => g.status === 'playing')],
    [T('Vorgemerkt', 'Up next'), pc.filter(g => g.status === 'planned')],
    [T('Favoriten', 'Favourites'), pc.filter(g => g.favorite)],
    ...(S.set.season === false ? [] : [[SEASON()[0], inSeason()]]),
    ...S.lists.map(l => [l.name, pc.filter(g => inView(g, 'l:' + l.id))]),
    [T('Koop', 'Co-op'), pc.filter(g => plays(g, COOP))],
    [T('Alle Spiele', 'All games'), pc],
  ].filter(r => r[1].length);
  if (!rows.length) {
    main.replaceChildren(
      h(
        'div.empty',
        {},
        h(
          'div',
          {},
          h('h2', {}, T('Noch keine Spiele', 'No games yet')),
          h('button.btn.pri', { onclick: () => go('settings', 'platforms') }, T('Konten verbinden', 'Connect accounts'))
        )
      )
    );
    return;
  }
  SO.row = Math.min(SO.row, rows.length - 1);
  const art = h('div.art'),
    info = h('div.sinfo'),
    tabs = h('div.stabs', { role: 'tablist' }),
    strip = h('div.sstrip'),
    head = h('header', {}, tabs);
  let cur, wait;
  const gl = () => rows[SO.row][1],
    ix = () => Math.min(SO.i[SO.row] || 0, gl().length - 1);
  const hero = () => {
    const g = gl()[ix()];
    if (g === cur) return;
    cur = g;
    const olds = [...art.children];
    art.append(artwork(g));
    setTimeout(() => olds.forEach(o => o.remove()), 560);
    light([...heroes(g), ...covers(g)]);
    info.replaceChildren(
      h('h1.title', { style: sized(g.title) }, g.title),
      h(
        'div.do',
        {},
        S.run.has(g.key) ? h('b.run', {}, T('Läuft', 'Running')) : '',
        stats(g),
        g.time ? h('div.stat', {}, T('Dauert etwa', 'Takes about'), h('b', {}, hours(g.time))) : '',
        padHint(g) ? h('div.stat', {}, T('Controller', 'Controller'), h('b', {}, padWord(g))) : '',
        achOf(g) ? h('div.stat', {}, T('Erfolge', 'Achievements'), h('b', {}, `${achOf(g).got} / ${achOf(g).all}`)) : ''
      )
    );
    hints();
  };
  const draw = () => {
    const l = gl(),
      n = ix(),
      from = Math.max(0, n - 4);
    strip.replaceChildren(
      ...l.slice(from, n + 14).map((g, k) => {
        const i = from + k,
          b = h(
            'button',
            {
              class: i === n ? 'on' : '',
              'aria-label': g.title,
              tabIndex: i === n ? 0 : -1,
              onclick: () => {
                if (i === ix()) fire(g);
                else {
                  SO.i[SO.row] = i;
                  draw();
                }
              },
            },
            pic([boxOf(g)[0], ...covers(g)], () => h('div.nocover', { style: colorOf(g) }, g.title))
          );
        return b;
      })
    );
    strip.style.setProperty('--at', n - from);
    if (!document.querySelector('dialog[open]')) strip.querySelector('.on')?.focus({ preventScroll: true });
    clearTimeout(wait);
    wait = setTimeout(hero, cur ? 160 : 0);
    tabs.replaceChildren(
      ...rows.map(([t], i) =>
        h(
          'button',
          {
            role: 'tab',
            tabIndex: -1,
            class: i === SO.row ? 'on' : '',
            'aria-selected': String(i === SO.row),
            onclick: () => {
              SO.row = i;
              draw();
            },
          },
          t
        )
      )
    );
    tabs.querySelector('.on').scrollIntoView({ block: 'nearest', inline: 'center' });
  };
  const move = d => {
      const n = ix() + d;
      if (n >= 0 && n < gl().length) {
        SO.i[SO.row] = n;
        draw();
      }
    },
    turn = d => {
      SO.row = (SO.row + d + rows.length) % rows.length;
      draw();
    };
  const fire = g => {
      const e = best(g);
      if (!S.run.has(g.key) && e) act(g, e, e.installed ? 'play' : 'install');
    },
    rnd = () => {
      SO.i[SO.row] = Math.floor(Math.random() * gl().length);
      draw();
    };
  const open = () => go('game', gl()[ix()].key);
  PAD.own = {
    live: () => scopeOf() === $('#main'),
    l: () => move(-1),
    r: () => move(1),
    u: () => turn(-1),
    d: () => turn(1),
    lt: () => move(-8),
    rt: () => move(8),
    a: () => fire(gl()[ix()]),
    x: open,
    y: rnd,
    hints: () => {
      const g = gl()[ix()];
      return [
        ['a', g.installed ? T('Spielen', 'Play') : T('Installieren', 'Install')],
        ['x', T('Details', 'Details')],
        ['y', T('Zufall', 'Random')],
        ['lb rb', T('Bereich', 'Section')],
        ['start', T('Menü', 'Menu')],
      ];
    },
  };
  stop.push(() => {
    PAD.own = null;
    clearTimeout(wait);
  });
  main.replaceChildren(h('div.sofaview', {}, art, head, info, strip));
  draw();
  const need = all
    .filter(g => !(g.key in S.box))
    .slice(0, 300)
    .map(g => g.key);
  if (need.length)
    api('boxart', { keys: need })
      .then(r => {
        for (const k of need) S.box[k] = r[k] || null;
        if (hist[pos].view === 'sofa') draw();
      })
      .catch(() => {});
}
