const CAL = { month: null, day: null, only: '', all: false, shop: '', q: '', at: null };

function calendar(box, raw) {
  const items = raw.map(i => ({ ...i, shops: i.shops.filter(s => shown(s) && here(s)) })).filter(i => i.shops.length);
  if (!items.length) return box.replaceChildren();
  const have = CATALOG.filter(s => items.some(i => i.shops.includes(s)));
  if (!have.includes(CAL.shop)) CAL.shop = '';
  if (CAL.at !== hist[pos]) CAL.q = '';
  CAL.at = hist[pos];
  const hidden = CATALOG.filter(id => !shown(id) && raw.some(i => i.shops.includes(id)));
  const lc = loc(),
    ym = d => d.getFullYear() * 12 + d.getMonth(),
    now = new Date(),
    today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const wished = i => !!wishOf(i),
    tries = i => !!(radarOf(i.steam).demo || i.demo_url),
    demoTag = i => tries(i) && h('span.demo', {}, T('Demo', 'Demo'));
  const list = items.map(i => ({ ...i, d: dateOf(i.at) })),
    last = Math.min(Math.max(...list.map(i => ym(i.d))), ym(now) + 24);
  if (CAL.month == null || CAL.month < ym(now))
    CAL.month = ym(now) + (new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate() - now.getDate() < 7 && last > ym(now) ? 1 : 0);
  const star = i => {
    const b = h(
        'button.btn.icon.star',
        {
          onclick: once(async () => {
            const w = wishOf(i);
            if (w) return dropWish([w.key], () => draw());
            await addWish(pickHit(i), () => draw());
          }),
        },
        ico('star')
      ),
      on = wished(i);
    b.classList.toggle('on', on);
    b.title = on ? T('Von der Wunschliste entfernen', 'Remove from wishlist') : T('Auf die Wunschliste', 'Add to wishlist');
    b.setAttribute('aria-pressed', String(on));
    return b;
  };
  const game = (i, when) =>
    h(
      'div.cgame',
      {},
      h(
        'button',
        { onclick: () => go('detail', pickHit(i)) },
        pic(imgs(i), ph),
        h(
          'span',
          {},
          h('b', {}, i.title),
          when && h('span.when', {}, when),
          h('span.sold', {}, i.shops.map(dot), i.early ? h('small', {}, 'Early Access') : '', demoTag(i))
        )
      ),
      star(i)
    );
  let busy = true;
  function draw() {
    const y = Math.floor(CAL.month / 12),
      m = CAL.month % 12,
      first = new Date(y, m, 1),
      days = new Date(y, m + 1, 0).getDate(),
      lead = (first.getDay() + 6) % 7;
    const l = list.filter(i => (CAL.only !== 'wish' || wished(i)) && (CAL.only !== 'demo' || tries(i)) && (!CAL.shop || i.shops.includes(CAL.shop))),
      here = l.filter(i => ym(i.d) === CAL.month),
      by = {};
    for (const i of here) if (i.prec === 'day') (by[i.d.getDate()] ??= []).push(i);
    if (!by[CAL.day]) CAL.day = +Object.keys(by).sort((a, b) => by[a][0].rank - by[b][0].rank)[0] || null;
    const open = here.filter(i => i.prec === 'month'),
      q = Math.floor(m / 3),
      quarter = l.filter(i => i.prec === 'quarter' && i.d.getFullYear() === y && Math.floor(i.d.getMonth() / 3) === q);
    const move = n => {
      CAL.month += n;
      CAL.day = null;
      CAL.all = false;
      draw();
    };
    const cell = n => {
      const g = by[n],
        d = new Date(y, m, n),
        cls = (d < today ? 'past ' : '') + (+d === +today ? 'today ' : '') + (n === CAL.day ? 'on' : '');
      if (!g) return h('div.cday', { class: cls }, h('time', {}, n));
      const on = have.filter(s => g.some(i => i.shops.includes(s)));
      return h(
        'button.cday.full',
        {
          class: cls,
          'aria-pressed': String(n === CAL.day),
          'aria-label': d.toLocaleDateString(lc, { day: 'numeric', month: 'long' }) + ': ' + g.map(i => i.title).join(', '),
          onclick: () => {
            CAL.day = n;
            draw();
          },
        },
        pic(imgs(g[0]), () => ''),
        h('time', {}, n),
        h('span.sold', {}, on.slice(0, 3).map(dot), on.length > 3 ? h('small', {}, '+' + (on.length - 3)) : ''),
        g.some(wished) ? ico('star') : '',
        g.some(tries)
          ? h(
              'em.cdemo',
              {
                title:
                  T('Mit Demo: ', 'With a demo: ') +
                  g
                    .filter(tries)
                    .map(i => i.title)
                    .join(', '),
              },
              T('Demo', 'Demo')
            )
          : '',
        h(
          'span',
          {},
          h('b', {}, g[0].title),
          g.length > 1 ? h('small', {}, T(`und ${g.length - 1} ${g.length === 2 ? 'weiteres' : 'weitere'}`, X`and ${g.length - 1} more`)) : ''
        )
      );
    };
    const wk = [...Array(7)].map((_, i) => h('div.cwk', {}, new Date(2024, 0, i + 1).toLocaleDateString(lc, { weekday: 'short' })));
    const sel = CAL.day && by[CAL.day],
      more = [
        [
          T(`${first.toLocaleDateString(lc, { month: 'long' })}, Tag noch offen`, X`${first.toLocaleDateString(lc, { month: 'long' })}, day to be announced`),
          open,
        ],
        [T(`${q + 1}. Quartal ${y}`, X`Q${q + 1} ${y}`), quarter],
      ].filter(x => x[1].length);
    const seg = segment(
      [
        ['', T('Alle', 'All')],
        ['wish', T('Wunschliste', 'Wishlist')],
        ['demo', T('Mit Demo', 'With a demo')],
      ],
      CAL.only,
      v => {
        CAL.only = v;
        CAL.day = null;
        draw();
      }
    );
    const side = h(
      'aside.cside',
      {},
      sel
        ? [
            h('h3', {}, new Date(y, m, CAL.day).toLocaleDateString(lc, { weekday: 'long', day: 'numeric', month: 'long' })),
            h(
              'div',
              {},
              sel.map(i => game(i))
            ),
          ]
        : h(
            'p.muted',
            {},
            CAL.shop
              ? T(`${P(CAL.shop).name} nennt für diesen Monat keinen festen Tag.`, X`${P(CAL.shop).name} lists no fixed days for this month.`)
              : CAL.only === 'wish'
                ? T('Von deiner Wunschliste erscheint in diesem Monat nichts mit festem Tag.', 'Nothing from your wishlist has a fixed day this month.')
                : CAL.only === 'demo'
                  ? busy
                    ? T('Sehe noch nach, welche Spiele eine Demo haben …', 'Still checking which games have a demo …')
                    : T('In diesem Monat erscheint kein Spiel mit Demo und festem Tag.', 'No game with a demo has a fixed day this month.')
                  : T('Für diesen Monat steht noch kein Tag fest.', 'No fixed days for this month yet.')
          )
    );
    const pickShop =
      have.length > 1 &&
      h(
        'div.tags.calshops',
        { role: 'group', 'aria-label': T('Nach Shop filtern', 'Filter by shop') },
        h(
          'button.tag',
          {
            class: CAL.shop ? '' : 'sel',
            'aria-pressed': String(!CAL.shop),
            onclick: () => {
              CAL.shop = '';
              CAL.day = null;
              draw();
            },
          },
          T('Alle Shops', 'All shops')
        ),
        have.map(s =>
          h(
            'button.tag',
            {
              class: CAL.shop === s ? 'sel' : '',
              'aria-pressed': String(CAL.shop === s),
              onclick: () => {
                CAL.shop = CAL.shop === s ? '' : s;
                CAL.day = null;
                draw();
              },
            },
            dot(s),
            SHORT[s] || P(s).name
          )
        )
      );
    const month = [
      saleIn(y, m) ? h('p.sale', {}, saleIn(y, m)) : '',
      showsIn(y, m),
      h(
        'div.cal',
        {},
        h(
          'div',
          {},
          h(
            'div.chead',
            {},
            h('h3', { 'aria-live': 'polite' }, first.toLocaleDateString(lc, { month: 'long', year: 'numeric' })),
            h('button.btn.icon', { disabled: CAL.month <= ym(now), title: T('Voriger Monat', 'Previous month'), onclick: () => move(-1) }, ico('back')),
            h('button.btn.icon', { disabled: CAL.month >= last, title: T('Nächster Monat', 'Next month'), onclick: () => move(1) }, ico('fwd'))
          ),
          h(
            'div.cgrid',
            {},
            wk,
            [...Array(lead)].map(() => h('div')),
            [...Array(days)].map((_, i) => cell(i + 1))
          )
        ),
        side
      ),
      ...more.map(([t, g]) =>
        h(
          'div.copen',
          {},
          h('h3', {}, t),
          h(
            'div',
            {},
            g
              .slice(0, CAL.all ? 2000 : 9)
              .map(i =>
                h(
                  'button',
                  { onclick: () => go('detail', pickHit(i)) },
                  pic(imgs(i), ph),
                  h('span', {}, i.title),
                  h('span.sold', {}, i.shops.map(dot)),
                  demoTag(i),
                  wished(i) ? ico('star') : ''
                )
              ),
            g.length > 9 && !CAL.all
              ? h(
                  'button.all',
                  {
                    onclick: () => {
                      CAL.all = true;
                      draw();
                    },
                  },
                  T(`Alle ${g.length} anzeigen`, X`Show all ${g.length}`)
                )
              : ''
          )
        )
      ),
    ];
    const when = i =>
      i.prec === 'day'
        ? i.d.toLocaleDateString(lc, { weekday: 'short', day: 'numeric', month: 'long', year: 'numeric' })
        : i.prec === 'month'
          ? i.d.toLocaleDateString(lc, { month: 'long', year: 'numeric' }) + T(', Tag noch offen', ', day to be announced')
          : i.prec === 'quarter'
            ? T(`${Math.floor(i.d.getMonth() / 3) + 1}. Quartal ${i.d.getFullYear()}`, X`Q${Math.floor(i.d.getMonth() / 3) + 1} ${i.d.getFullYear()}`)
            : String(i.d.getFullYear());
    const hits = () => {
      const q = CAL.q.trim(),
        words = norm(q).split(' '),
        fits = i => words.every(w => norm(i.title).includes(w)) || i.title.toLowerCase().includes(q.toLowerCase()),
        found = l.filter(fits).sort((a, b) => a.at - b.at),
        rest = list.filter(fits).length - found.length;
      const wider =
        rest > 0 &&
        h(
          'button.btn',
          {
            onclick: () => {
              CAL.shop = '';
              CAL.only = '';
              draw();
            },
          },
          T(`${plural(rest, 'weiterer Treffer', 'weitere Treffer')} ohne Filter`, X`${N(rest, '', '', 'more match', 'more matches')} without filters`)
        );
      return [
        h(
          'p.muted.found',
          { role: 'status' },
          found.length
            ? N(found.length, 'Treffer', 'Treffer', 'match', 'matches')
            : T(`Kein Termin für „${q}“ im Kalender.`, X`No date for “${q}” in the calendar.`)
        ),
        found.length > 0 &&
          h(
            'div.list2',
            {},
            found.slice(0, 60).map(i =>
              h(
                'div.chit',
                {},
                game(i, when(i)),
                ['day', 'month'].includes(i.prec) &&
                  h(
                    'button.btn.icon',
                    {
                      title: T('Im Kalender zeigen', 'Show in calendar'),
                      onclick: () => {
                        CAL.month = ym(i.d);
                        CAL.day = i.prec === 'day' ? i.d.getDate() : null;
                        CAL.q = '';
                        draw();
                      },
                    },
                    ico('cal')
                  )
              )
            )
          ),
        found.length > 60 && h('p.muted', {}, T('Hier stehen die ersten 60. Tippe mehr vom Titel ein.', 'These are the first 60. Type more of the title.')),
        h('div.tags', {}, wider, !found.length && h('button.btn', { onclick: () => openBrowse({ q }) }, ico('find'), T('Im Store suchen', 'Search the store'))),
      ].filter(Boolean);
    };
    const out = h('div'),
      fill = () => out.replaceChildren(...(CAL.q.trim() ? hits() : month)),
      qin = h('input.calq', {
        type: 'search',
        value: CAL.q,
        placeholder: T('Titel im Kalender suchen', 'Search the calendar'),
        oninput: e => {
          CAL.q = e.target.value;
          fill();
        },
      });
    fill();
    const focus =
      document.activeElement?.matches('button') && box.contains(document.activeElement)
        ? [...box.querySelectorAll('button')].indexOf(document.activeElement)
        : -1;
    box.replaceChildren(
      h('div.sect', {}, h('h2', {}, T('Releasekalender', 'Release calendar')), h('div.wtools', {}, find(qin), seg)),
      pickShop || '',
      hidden.length
        ? h(
            'p.muted.small',
            {},
            T('Nicht verbunden und deshalb ausgeblendet: ', 'Hidden because not connected: ') + hidden.map(id => P(id).name).join(', ') + '. ',
            h('button.link', { onclick: () => go('settings', 'store') }, T('Ändern', 'Change'))
          )
        : '',
      out
    );
    if (focus >= 0) box.querySelectorAll('button')[focus]?.focus({ preventScroll: true });
  }
  draw();
  const now_ = i => (ym(i.d) === CAL.month ? 0 : 1),
    ids = [...list].sort((a, b) => now_(a) - now_(b) || a.at - b.at).map(i => i.steam);
  (async () => {
    for (let n = 0; n < ids.length && box.isConnected; n += 150) if ((await loadRadar(ids.slice(n, n + 150))) && box.isConnected && !typing()) draw();
  })()
    .catch(() => {})
    .then(() => {
      busy = false;
      if (CAL.only === 'demo' && box.isConnected && !typing()) draw();
    });
}
