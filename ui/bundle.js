const BU = { text: '', r: null, price: '' };

function bundle(main, _, top) {
  const out = h('div'),
    text = h('textarea', {
      rows: 5,
      value: BU.text,
      placeholder: T(
        'https://store.steampowered.com/bundle/…\noder die Titel, einer je Zeile',
        'https://store.steampowered.com/bundle/…\nor the titles, one per line'
      ),
      'aria-label': T('Bundle', 'Bundle'),
      oninput: e => (BU.text = e.target.value),
    });
  const run = h(
    'button.btn.pri',
    {
      onclick: guard(async () => {
        if (!text.value.trim()) throw T('Füge zuerst die Adresse oder die Titel ein', 'Paste the address or the titles first');
        run.disabled = true;
        out.replaceChildren(h('p.loading', {}, T('Prüfe das Bundle …', 'Checking the bundle …')));
        try {
          BU.r = await api('bundle', { text: text.value });
          BU.price = BU.r.price == null ? '' : Math.round((worth(BU.r.price, BU.r.currency) ?? BU.r.price) * 100) / 100;
        } catch (e) {
          BU.r = null;
          out.replaceChildren();
          throw e;
        } finally {
          run.disabled = false;
        }
        draw();
      }),
    },
    T('Prüfen', 'Check')
  );
  const draw = () => {
    const r = BU.r;
    if (!r) return;
    const own = i => owned(i.title) || (i.steam && S.lib.find(g => g.entries.some(e => e.platform === 'steam' && !famOf(e) && e.id === i.steam))),
      mineL = r.items.filter(own),
      rest = r.items.filter(i => !own(i)),
      cur = curOf(),
      sum = k => rest.reduce((a, i) => a + (worth(i[k], i.currency) ?? 0), 0),
      unk = rest.filter(i => i.price == null).length,
      verdict = h('p.lead');
    const say = () => {
      const p = parseFloat(String(BU.price).replace(',', '.')),
        s = sum('price');
      verdict.textContent = !rest.length
        ? T('Du hast schon alles aus diesem Bundle.', 'You already own everything in this bundle.')
        : !(p >= 0)
          ? T(
              'Trage den Preis des Bundles ein, dann rechnet Leikora aus, ob es sich lohnt.',
              'Enter the bundle price and Leikora works out whether it is worth it.'
            )
          : unk === rest.length
            ? T('Zu diesen Spielen kennt Leikora keinen Preis.', 'Leikora knows no price for these games.')
            : p < s * 0.98
              ? T(
                  `Lohnt sich: Einzeln kosten die fehlenden Spiele gerade ${money(s, cur)}, du sparst ${money(s - p, cur)}.`,
                  X`Worth it: bought separately, the missing games cost ${money(s, cur)} right now. You save ${money(s - p, cur)}.`
                )
              : unk
                ? T(
                    `Schwer zu sagen: ${unk} ${unk === 1 ? 'Spiel hat' : 'Spiele haben'} keinen Preis, die übrigen kosten einzeln gerade ${money(s, cur)}.`,
                    X`Hard to say: No price is known for ${games_(unk)}, the rest cost ${money(s, cur)} separately right now.`
                  )
                : T(
                    `Lohnt sich nicht: Einzeln bekommst du die fehlenden Spiele gerade für ${money(s, cur)}.`,
                    X`Not worth it: the missing games cost only ${money(s, cur)} separately right now.`
                  );
    };
    const line = i => {
      const g = own(i);
      return h(
        'div.both',
        { class: g ? 'have' : '' },
        h(
          'button.mini',
          { onclick: () => (g ? go('game', g.key) : go('detail', pickHit(i))) },
          pic(g ? covers(g) : [i.steam && steamImg(i.steam, 'library_600x900.jpg'), ...imgs(i)], () => h('div.nocover')),
          h(
            'div',
            {},
            h('b', {}, i.title),
            h(
              'span.muted',
              {},
              g
                ? T('Hast du auf ', 'You own it on ') + [...new Set(g.entries.filter(e => !e.extra?.pass).map(e => P(e.platform).name))].join(', ')
                : passOf(i.title).length
                  ? T('Im ', 'On ') + passOf(i.title).join(', ')
                  : S.wish.some(w => w.key === norm(i.title))
                    ? T('Steht auf deiner Wunschliste', 'On your wishlist')
                    : ''
            )
          )
        ),
        i.price == null
          ? h('span.muted', {}, T('Preis unbekannt', 'Price unknown'))
          : price({ ...i, cut: i.regular > i.price ? Math.round((1 - i.price / i.regular) * 100) : 0 })
      );
    };
    out.replaceChildren(
      h(
        'section.psec',
        { style: { 'margin-top': '40px' } },
        h('h2', {}, r.name || T('Dein Bundle', 'Your bundle')),
        verdict,
        h(
          'div.figs',
          {},
          fig(T('Hast du schon', 'Already yours'), `${mineL.length} / ${r.items.length}`),
          fig(T('Neu für dich', 'New to you'), num(rest.length)),
          fig(T('Wert der neuen Spiele', 'Value of the new games'), amount(sum('price'), cur), unk ? T(`${unk} ohne Preis`, X`${unk} without a price`) : null),
          h(
            'label.fig',
            {},
            h('span', {}, T('Preis des Bundles', 'Bundle price')),
            h('input', {
              type: 'number',
              min: 0,
              step: '0.01',
              value: BU.price,
              oninput: e => {
                BU.price = e.target.value;
                say();
              },
            })
          )
        ),
        h('div.list2', {}, [...rest, ...mineL].map(line)),
        h(
          'p.muted.small',
          { style: { 'margin-top': '14px' } },
          T(
            'Einzelpreise von Steam. Bei „Set vervollständigen“ zeigt dir Steam nach der Anmeldung oft einen niedrigeren Bundle-Preis.',
            'Single prices from Steam. For “complete the set” bundles, Steam often shows a lower price once you are signed in.'
          )
        )
      )
    );
    say();
  };
  const sc = h(
    'div.scroll',
    {},
    h(
      'div.page',
      { style: { 'max-width': '980px' } },
      h('h1', {}, T('Lohnt sich das Bundle?', 'Is that bundle worth it?')),
      h(
        'p.lead',
        {},
        T(
          'Füge die Adresse eines Steam-Bundles ein. Von Humble, Fanatical und anderen kopierst du die Titelliste.',
          'Paste the address of a Steam bundle. For Humble, Fanatical and others, copy the list of titles.'
        )
      ),
      h('div.bform', {}, text, run),
      out
    )
  );
  main.replaceChildren(sc);
  draw();
  sc.scrollTop = top || 0;
  if (!BU.r) text.focus();
}
