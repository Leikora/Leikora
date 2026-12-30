S.studios = [];
const follows = n => S.studios.some(s => norm(s) === norm(n));
const followBtn = (n, then) => {
  const b = h('button.btn', {
    onclick: once(async () => {
      S.studios = await api('studio', { name: n, on: !follows(n) });
      draw();
      then?.();
    }),
  });
  const draw = () => {
    b.classList.toggle('has', follows(n));
    b.setAttribute('aria-pressed', String(follows(n)));
    b.replaceChildren(ico(follows(n) ? 'check' : 'plus'), follows(n) ? T(`Du folgst ${n}`, X`Following ${n}`) : T(`${n} folgen`, X`Follow ${n}`));
  };
  draw();
  return b;
};
const inQuarter = i => {
  const d = dateOf(i.date || 0);
  if (!i.date || i.prec === 'open') return T('Termin offen', 'No date yet');
  if (i.prec === 'day') return day(i.date);
  if (i.prec === 'month') return d.toLocaleDateString(loc(), { month: 'long', year: 'numeric' });
  if (i.prec === 'quarter')
    return T(`${Math.floor(d.getMonth() / 3) + 1}. Quartal ${d.getFullYear()}`, X`Q${Math.floor(d.getMonth() / 3) + 1} ${d.getFullYear()}`);
  return String(d.getFullYear());
};
const madeBy = () => {
  const by = new Map();
  for (const g of S.lib)
    if (!g.hidden && g.facts?.d && g.minutes > 60 && !follows(g.facts.d)) {
      const x = by.get(g.facts.d) || { n: 0, min: 0 };
      by.set(g.facts.d, { n: x.n + 1, min: x.min + g.minutes });
    }
  return [...by].sort((a, b) => b[1].min - a[1].min).slice(0, 12);
};

function studios(main, _, top) {
  const box = h(
      'div',
      {},
      S.studios.length ? h('p.loading', { role: 'status' }, T('Lade die Spiele deiner Studios …', 'Loading games from your studios …')) : ''
    ),
    tips = h('div.studiotips'),
    input = h('input', {
      type: 'text',
      placeholder: T('Name des Studios, wie er im Store steht', 'Studio name as shown in the store'),
      'aria-label': T('Studio', 'Studio'),
    }),
    sc = h('div.scroll', {});
  const show = i =>
    h(
      'button.tile',
      { onclick: () => go('detail', pickHit({ ...i, on: null, also: [] })) },
      pic(imgs(i), ph),
      h('div.b', {}, h('b', {}, i.title), ownLine(i.title), i.soon ? h('span.muted', {}, inQuarter(i)) : h('span.price', {}, price(i)))
    );
  const part = s => {
    const all = s.games,
      soon = all.filter(i => i.soon).sort((a, b) => (a.date || 9e12) - (b.date || 9e12)),
      out = all.filter(i => !i.soon).sort((a, b) => (b.cut || 0) - (a.cut || 0) || (b.date || 0) - (a.date || 0)),
      l = [...soon, ...out],
      tiles = h('div.tiles', {}, l.slice(0, 8).map(show)),
      more =
        l.length > 8 &&
        h(
          'button.btn',
          {
            onclick: () => {
              more.remove();
              tiles.append(...l.slice(8).map(show));
            },
          },
          T('Alle anzeigen', 'Show all')
        );
    return h(
      'section',
      {},
      h('div.sect', {}, h('h2', {}, s.name, h('small.muted', {}, s.err ? '' : games_(l.length))), more || '', followBtn(s.name, load)),
      l.length
        ? tiles
        : h(
            'p.muted',
            {},
            s.err
              ? T('Steam antwortet gerade nicht. Versuche es gleich noch einmal.', 'Steam is not responding right now. Try again in a moment.')
              : T('Unter diesem Namen führt Steam keine Spiele.', 'Steam lists no games under this name.')
          )
    );
  };
  const hints = () => {
    const l = madeBy();
    tips.replaceChildren(
      ...(l.length
        ? [
            h('div.sect', {}, h('h2', {}, T('Vielleicht auch', 'You might like'), h('small.muted', {}, T('nach deiner Spielzeit', 'by your playtime')))),
            h(
              'div.tags',
              {},
              l.map(([n]) => followBtn(n, load))
            ),
          ]
        : [])
    );
  };
  const load = guard(async () => {
    hints();
    const me = (load.turn = (load.turn || 0) + 1),
      l = S.studios.length ? await api('studio_page') : [];
    if (!sc.isConnected || me !== load.turn) return;
    box.replaceChildren(...(l.length ? l.map(part) : [h('p.muted', {}, T('Du folgst noch keinem Studio.', 'You are not following any studio yet.'))]));
  });
  sc.append(
    h(
      'div.page',
      {},
      h('h1', {}, T('Deine Studios', 'Your studios')),
      h(
        'p.muted.lead',
        {},
        T(
          'Leikora meldet sich, wenn ein Studio ein neues Spiel ankündigt, einen Termin nennt, etwas veröffentlicht oder reduziert.',
          'Leikora tells you when a studio announces a new game, names a date, releases something or lowers a price.'
        )
      ),
      h(
        'form.studioadd',
        {
          onsubmit: guard(async e => {
            e.preventDefault();
            const n = input.value.trim();
            if (!n) return;
            S.studios = await api('studio', { name: n, on: true });
            input.value = '';
            await load();
          }),
        },
        input,
        h('button.btn.pri', { type: 'submit' }, T('Folgen', 'Follow'))
      ),
      box,
      tips
    )
  );
  main.replaceChildren(sc);
  load().then(() => (sc.scrollTop = top || 0));
}
