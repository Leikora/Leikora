const MO = { year: 'all', kind: 'all', page: 0 };
const PAGE = 20;
S.orders = [];

const SKIPPED = {
  gift: n => N(n, 'Geschenk für andere', 'Geschenke für andere', 'gift for others', 'gifts for others'),
  market: n => N(n, 'Marktgeschäft', 'Marktgeschäfte', 'market transaction', 'market transactions'),
  wallet: n => N(n, 'Guthabenaufladung', 'Guthabenaufladungen', 'wallet top-up', 'wallet top-ups'),
  refund: n => N(n, 'erstatteter Kauf', 'erstattete Käufe', 'refunded purchase', 'refunded purchases'),
  free: n =>
    N(
      n,
      'kostenloser Eintrag ohne passendes Spiel',
      'kostenlose Einträge ohne passendes Spiel',
      'free entry without a matching game',
      'free entries without a matching game'
    ),
  other: n => N(n, 'sonstiger Eintrag', 'sonstige Einträge', 'other entry', 'other entries'),
};
const buys_ = n => N(n, 'Kauf', 'Käufe', 'purchase', 'purchases');
const ordersIn = cur =>
  S.orders.map(o => ((o.currency || cur) === cur ? o : { ...o, amount: worth(o.amount, o.currency), currency: cur, was: o })).filter(o => o.amount != null);
const unpriced = () => {
  const n = S.orders.filter(o => worth(o.amount, o.currency) == null).length;
  return n
    ? h(
        'p.note',
        { role: 'status' },
        T(
          `Fehlt in den Summen: ${buys_(n)}. Für die Währung gibt es gerade keinen Wechselkurs.`,
          X`Missing from the totals: ${buys_(n)}. There is no exchange rate for the currency right now.`
        )
      )
    : '';
};
const gratis = o => o.amount === 0;
const curOf = () => S.set.currency || 'EUR';
const byKey = k => S.lib.find(g => g.key === k);
const ordersOf = (key, ingame) => S.orders.filter(o => !!o.ingame === ingame && o.keys.includes(key));
const orderName = o => o.title || o.keys.map(k => byKey(k)?.title || k).join(', ');
const reload = async () => {
  await loadLib();
  again();
};

const paidText = g =>
  g.paid
    ? g.paid.how === 'gift' && !g.paid.amount
      ? T('Geschenk', 'Gift')
      : money(g.paid.amount, g.paid.currency)
    : g.code
      ? T('Per Key, Preis eintragen', 'By key, add the price')
      : T('Eintragen', 'Add');

function orderNote(o) {
  const l = [day(o.at)];
  if (o.keys.length > 1) l.push(games_(o.keys.length));
  if (o.ingame && !(o.keys.length && byKey(o.keys[0])?.title === o.title))
    l.push(o.keys.length ? T('im Spiel ', 'in ') + (byKey(o.keys[0])?.title || o.keys[0]) : T('Kauf im Spiel', 'in-game purchase'));
  if (o.from) l.push(P(o.from).name);
  if (o.how) l.push(o.how === 'gift' ? T('Geschenk', 'gift') : T('per Key aktiviert', 'activated by key'));
  if (o.auto) l.push(T('automatisch erfasst', 'recorded automatically'));
  if (o.guess) l.push(T('geschätzt', 'estimated'));
  return l.join(', ');
}
const orderRow = (o, click) => {
  const g = byKey(o.keys[0]);
  return h(
    'div.both',
    {},
    h(
      'button.mini',
      {
        'data-tip': o.keys.length > 1 ? o.keys.map(k => byKey(k)?.title || k).join(', ') : null,
        onclick: () => (o.keys.length === 1 && g ? go('game', g.key) : click(o)),
      },
      g
        ? pic(covers(g), () => h('div.nocover', { style: colorOf(g) }))
        : h('div.nocover', { style: { background: o.from ? P(o.from).color : 'var(--raised)' } }),
      h('div', {}, h('b', {}, o.keys.length === 1 && g && !o.ingame ? g.title : orderName(o)), h('span.muted', {}, orderNote(o)))
    ),
    o.open
      ? keyPrice(o)
      : h('button.link', { onclick: () => click(o) }, o.how === 'gift' && gratis(o) ? T('Geschenk', 'Gift') : (o.was ? '≈ ' : '') + money(o.amount, o.currency))
  );
};
const codesOf = l =>
  l.filter(g => g.code && !g.paid).map(g => ({ keys: [g.key], title: g.title, at: g.code, how: 'key', from: 'steam', open: true, amount: 0 }));
function keyPrice(o) {
  const e = h('input.keyprice', {
    type: 'number',
    min: 0,
    step: '0.01',
    placeholder: T('Preis', 'Price') + ` (${curOf()})`,
    'aria-label': T(`Preis für ${o.title}`, X`Price of ${o.title}`),
    onchange: guard(async () => {
      const v = parseFloat(e.value);
      if (!(v >= 0)) return;
      await api('order_set', { order: { title: o.title, keys: o.keys, amount: v, currency: curOf(), at: o.at, how: 'key' } });
      o.open = false;
      o.amount = v;
      e.replaceWith(h('b', {}, money(v, curOf())));
      await loadLib();
    }),
  });
  return e;
}

function editOrder(o, done = reload) {
  o = o.was || o;
  const keys = [...(o.keys || [])],
    cur = o.currency || curOf(),
    name = h('input', { value: o.title || '', maxLength: 120 }),
    price = h('input', { type: 'number', min: 0, step: '0.01', value: o.amount ?? '', placeholder: '0,00' }),
    date = h('input', { type: 'date', value: dkey(o.at || now()) }),
    ingame = h('input', { type: 'checkbox', checked: !!o.ingame, onchange: () => draw() }),
    q = h('input', { type: 'search' }),
    chips = h('div.tags'),
    hits = h('div.minis.one'),
    note = h('p.muted'),
    nameBox = h('label', {}, h('span'), name);
  const merged = () =>
    ingame.checked || keys.length < 2 ? [] : S.orders.filter(x => x.id !== o.id && !x.ingame && x.keys.length === 1 && keys.includes(x.keys[0]));
  const search = () => {
    const w = norm(q.value || ' ').trim();
    hits.replaceChildren(
      ...(w ? S.lib.filter(g => !keys.includes(g.key) && g.key.includes(w)).slice(0, 5) : []).map(g =>
        mini(g, P(g.entries[0].platform).name, () => {
          keys.push(g.key);
          q.value = '';
          draw();
          q.focus();
        })
      )
    );
  };
  const draw = () => {
    chips.replaceChildren(
      ...keys.map(k =>
        h(
          'button.tag.on',
          {
            type: 'button',
            title: T('Entfernen', 'Remove'),
            onclick: () => {
              keys.splice(keys.indexOf(k), 1);
              draw();
            },
          },
          (byKey(k)?.title || k) + ' ×'
        )
      )
    );
    q.placeholder = keys.length ? T('Weiteres Spiel dazunehmen', 'Add another game') : T('Spiel suchen', 'Find a game');
    nameBox.hidden = keys.length === 1 && !ingame.checked;
    nameBox.firstChild.textContent = ingame.checked
      ? T('Was hast du gekauft?', 'What did you buy?')
      : T('Name des Bundles oder Kaufs', 'Name of the bundle or purchase');
    const m = merged(),
      have = m.reduce((a, x) => a + (worth(x.amount, x.currency) ?? 0), 0);
    note.textContent = m.length
      ? T(
          `Schon einzeln eingetragen: ${buys_(m.length)} für zusammen ${amount(have, curOf())}. Das geht in diesem Kauf auf.`,
          X`Already listed separately: ${buys_(m.length)} for ${amount(have, curOf())} in total. That becomes part of this purchase.`
        )
      : keys.length > 1 && !ingame.checked
        ? T(
            'Der Preis zählt als ein Kauf und verteilt sich gleichmäßig auf die Spiele.',
            'The price counts as one purchase and is split evenly between the games.'
          )
        : '';
    note.hidden = !note.textContent;
    search();
  };
  q.oninput = search;
  draw();
  dialog(
    o.id ? T('Kauf bearbeiten', 'Edit purchase') : T('Kauf eintragen', 'Add a purchase'),
    h(
      'div.order',
      {},
      chips,
      find(q),
      hits,
      nameBox,
      h('div.pair', {}, h('label', {}, T('Preis', 'Price') + ` (${cur})`, price), h('label', {}, T('Gekauft am', 'Bought on'), date)),
      h(
        'label.ingame',
        {},
        ingame,
        T('Kauf im Spiel, zum Beispiel Münzen, Skins oder ein Battle Pass', 'In-game purchase such as coins, skins or a battle pass')
      ),
      note
    ),
    [
      ...(o.id
        ? [
            [
              T('Löschen', 'Delete'),
              async () => {
                await api('order_del', { id: o.id });
                await done();
              },
            ],
          ]
        : []),
      [T('Abbrechen', 'Cancel')],
      [
        T('Speichern', 'Save'),
        async () => {
          const v = parseFloat(price.value);
          if (!(v >= 0)) throw T('Gib einen Preis ein, bei Geschenken 0', 'Enter a price, use 0 for gifts');
          const title = keys.length === 1 && !ingame.checked ? byKey(keys[0])?.title || name.value : name.value.trim();
          if (!keys.length && !title) throw T('Wähle ein Spiel aus oder gib einen Namen ein', 'Pick a game or enter a name');
          await api('order_set', {
            order: {
              id: o.id,
              title,
              keys,
              amount: v,
              currency: cur,
              at: Math.floor((Date.parse(date.value + 'T12:00') || Date.now()) / 1000),
              ingame: ingame.checked,
              how: o.how === 'key' || (o.how === 'gift' && !v) ? o.how : undefined,
            },
            drop: merged().map(x => x.id),
          });
          await done();
        },
        'pri',
      ],
    ]
  );
}

function editPaid(g, ingame) {
  const l = ordersOf(g.key, ingame);
  if (!l.length || (l.length === 1 && !ingame)) return editOrder(l[0] || { keys: [g.key], ingame, at: (!ingame && g.code) || undefined });
  const d = dialog(
    ingame ? T('Käufe im Spiel', 'In-game purchases') : T('Käufe', 'Purchases'),
    h(
      'div',
      {},
      h('p.muted', {}, g.title),
      l
        .sort((a, b) => b.at - a.at)
        .map(o =>
          orderRow(o, x => {
            d.close();
            editOrder(x);
          })
        )
    ),
    [
      [T('Kauf eintragen', 'Add a purchase'), () => editOrder({ keys: [g.key], ingame })],
      [T('Schließen', 'Close'), null, 'pri'],
    ]
  );
}

function buyPreview(v) {
  const cur = curOf(),
    shop = P(v.shop).name,
    off = new Set(v.shop === 'xbox' ? v.orders.filter(o => !o.keys.length && !o.ingame).map(o => o.id) : []),
    line = h('p'),
    free_ = o => gratis(o) && o.how !== 'gift',
    codes = (v.codes || []).sort((a, b) => b.at - a.at),
    prices = new Map(),
    skip = Object.entries(v.skip).map(([k, n]) => SKIPPED[k](n)),
    l = v.orders.sort((a, b) => b.at - a.at);
  const draw = () => {
    const all = l.filter(o => !off.has(o.id)),
      on = all.filter(o => !gratis(o)),
      free = all.length - on.length;
    if (!l.length) return (line.textContent = T('Keine neuen Käufe, aber aktivierte Keys.', 'No new purchases, but activated keys.'));
    if (!l.some(o => !gratis(o)))
      return (line.textContent = T(`${games_(free)} kostenlos. Schalte aus, was nicht passt.`, X`${games_(free)} for free. Turn off what is wrong.`));
    const sum =
      (on.some(o => o.currency !== cur) ? '≈ ' : '') +
      amount(
        on.reduce((a, o) => a + (worth(o.amount, o.currency) ?? 0), 0),
        cur
      );
    line.textContent = [
      T(`${buys_(on.length)} für zusammen ${sum}.`, X`${buys_(on.length)} for ${sum} in total.`),
      free ? T(`Dazu ${games_(free)} kostenlos.`, X`Plus ${games_(free)} for free.`) : '',
      T('Schalte aus, was nicht passt.', 'Turn off what is wrong.'),
    ]
      .filter(Boolean)
      .join(' ');
  };
  draw();
  const part = (t, info, x) =>
    x.length
      ? [
          h('h3', {}, `${t} (${x.length})`),
          info ? h('p.muted', {}, info) : '',
          x.map(o =>
            h(
              'label.bought',
              {},
              h('input', {
                type: 'checkbox',
                checked: !off.has(o.id),
                'aria-label': orderName(o),
                onchange: e => {
                  off[e.target.checked ? 'delete' : 'add'](o.id);
                  draw();
                },
              }),
              h('span', {}, h('b', {}, orderName(o)), h('small.muted', {}, orderNote({ ...o, from: null }))),
              h('span', {}, money(o.amount, o.currency))
            )
          ),
        ]
      : '';
  dialog(
    T(`Käufe von ${shop}`, X`Purchases from ${shop}`),
    h(
      'div.buys',
      {},
      l.length || codes.length
        ? line
        : h(
            'p',
            {},
            v.none === 'late'
              ? T(
                  `${shop} hat deine älteren Bestellungen noch nicht in die neue Übersicht übertragen und zeigt dort gerade keine an. Lies sie später noch einmal.`,
                  X`${shop} has not moved your older orders to its new overview yet and currently shows none there. Read them again later.`
                )
              : v.none && v.shop === 'nintendo'
                ? T(
                    'Nintendo zeigt für dein Konto keine Käufe an. Dort sind nur die letzten zwei Jahre zu sehen.',
                    'Nintendo shows no purchases for your account. It only lists the last two years.'
                  )
                : v.none
                  ? T(`${shop} zeigt für dein Konto keine Käufe an.`, X`${shop} shows no purchases for your account.`)
                  : T('Es gibt keine neuen Käufe zum Übernehmen.', 'There are no new purchases to import.')
          ),
      part(
        T('Spiele', 'Games'),
        '',
        l.filter(o => o.keys.length && !o.ingame && !gratis(o))
      ),
      part(
        T('Käufe im Spiel', 'In-game purchases'),
        '',
        l.filter(o => o.ingame)
      ),
      part(
        T('Ohne passendes Spiel', 'Without a matching game'),
        v.shop === 'xbox'
          ? T(
              'Microsoft führt hier auch Programme, Abos und Geräte auf. Schalte ein, was zum Spielen gehört.',
              'Microsoft also lists programs, subscriptions and devices here. Turn on what belongs to gaming.'
            )
          : T(
              'Zum Beispiel Bundles, Zusatzinhalte und Abos. Die Spiele dazu kannst du später selbst zuordnen.',
              'For example bundles, add-ons and subscriptions. You can assign the games yourself later.'
            ),
        l.filter(o => !o.keys.length && !o.ingame)
      ),
      part(
        T('Geschenke an dich', 'Gifts to you'),
        T('Steam führt diese Spiele als Geschenk. Leikora trägt sie mit 0 € ein.', 'Steam lists these games as gifts. Leikora records them at no cost.'),
        l.filter(o => o.how === 'gift')
      ),
      codes.length
        ? [
            h('h3', {}, T('Per Key aktiviert', 'Activated by key') + ` (${codes.length})`),
            h(
              'p.muted',
              {},
              T(
                'Steam kennt den Preis nicht, weil der Key woanders herkommt. Trag ihn ein, wenn du ihn noch weißt. Bei geschenkten Keys 0. Leere Felder findest du später unter „Alle Käufe“ bei den Keys ohne Preis.',
                'Steam does not know the price because the key came from elsewhere. Enter it if you remember, or 0 for keys you were given. Empty fields can be filled in later under “All purchases”, keys without a price.'
              )
            ),
            h(
              'details',
              { open: codes.length < 13 },
              h('summary', {}, T('Preise eintragen', 'Enter prices')),
              codes.map(c =>
                h(
                  'label.bought.bykey',
                  {},
                  ico('key'),
                  h('span', {}, h('b', {}, c.title), h('small.muted', {}, day(c.at))),
                  h('input', {
                    type: 'number',
                    min: 0,
                    step: '0.01',
                    placeholder: T('Preis', 'Price') + ` (${cur})`,
                    'aria-label': T(`Preis für ${c.title}`, X`Price of ${c.title}`),
                    oninput: e => prices.set(c, parseFloat(e.target.value)),
                  })
                )
              )
            ),
          ]
        : '',
      l.some(free_)
        ? h(
            'details',
            { open: l.every(free_) },
            h('summary', {}, T(`Kostenlos (${l.filter(free_).length})`, X`Free (${l.filter(free_).length})`)),
            part(T('Kostenlos', 'Free'), '', l.filter(free_)).slice(1)
          )
        : '',
      l.some(o => o.guess)
        ? h(
            'p.muted',
            {},
            T(
              '„Geschätzt“ heißt: Der Shop nennt für den Einkauf nur die Gesamtsumme, Leikora hat sie auf die Spiele aufgeteilt.',
              '“Estimated” means the shop only shows the total of the order and Leikora split it between the games.'
            )
          )
        : '',
      v.shop === 'amazon' && l.length
        ? h(
            'p.muted',
            {},
            T(
              'Amazon nennt keine Preise, nur seit wann du ein Spiel hast. Leikora trägt deshalb alle als kostenlos über Prime ein. Hast du eines gekauft, ändere den Preis danach in der Käufeliste.',
              'Amazon gives no prices, only since when you own a game. Leikora therefore records all of them as free with Prime. If you bought one, change its price in the purchase list afterwards.'
            )
          )
        : '',
      skip.length ? h('p.muted', {}, T('Nicht gezählt: ', 'Not counted: ') + skip.join(', ') + '.') : '',
      v.part
        ? h(
            'p.warn',
            {},
            T(
              `${shop} hat vorzeitig aufgehört zu liefern (${v.part}). Ältere Käufe können fehlen. Lies später noch einmal, doppelte Einträge entstehen dabei nicht.`,
              X`${shop} stopped answering early (${v.part}). Older purchases may be missing. Read again later, this will not create duplicates.`
            )
          )
        : '',
      v.miss
        ? h(
            'p.warn',
            {},
            T(
              `Steam hat die Lizenzliste nicht geliefert (${v.miss}). Geschenke und Keys fehlen deshalb.`,
              X`Steam did not deliver the list of licences (${v.miss}). Gifts and keys are missing.`
            )
          )
        : '',
      v.kept
        ? h('p.muted', {}, T(`Schon von dir eingetragen und unverändert: ${buys_(v.kept)}.`, X`Already entered by you and unchanged: ${buys_(v.kept)}.`))
        : ''
    ),
    l.length || codes.length
      ? [
          [T('Abbrechen', 'Cancel')],
          [
            T('Übernehmen', 'Import'),
            async () => {
              const paid = codes
                  .filter(c => prices.get(c) >= 0)
                  .map(c => ({
                    id: `${v.shop}:${c.at}:key:${c.key}`,
                    title: c.title,
                    keys: [c.key],
                    amount: prices.get(c),
                    currency: cur,
                    at: c.at,
                    from: v.shop,
                    ingame: false,
                    own: true,
                    how: 'key',
                  })),
                n = await api('buys_put', { shop: v.shop, orders: [...l.filter(o => !off.has(o.id)), ...paid], codes: v.codes });
              await reload();
              toast(T(`${shop}: ${buys_(n)} übernommen`, X`${shop}: ${buys_(n)} imported`));
            },
            'pri',
          ],
        ]
      : [[T('Schließen', 'Close'), null, 'pri']]
  ).classList.add('wide');
}

async function buyShops() {
  const l = (await api('buy_shops')).filter(id => P(id).connected);
  const d = dialog(
    T('Käufe übernehmen', 'Import purchases'),
    h(
      'div.buys',
      {},
      h(
        'p.muted',
        {},
        T(
          'Leikora liest die Bestellübersicht auf der Seite des Shops. Manchmal musst du dich dort noch einmal anmelden. Du siehst alles, bevor es gespeichert wird.',
          'Leikora reads the order history on the shop’s website. Sometimes you have to sign in there again. You see everything before it is saved.'
        )
      ),
      l.length ? '' : h('p', {}, T('Verbinde zuerst eine Plattform.', 'Connect a platform first.')),
      l.map(id => {
        const n = S.orders.filter(o => o.from === id).length,
          b = h(
            'button.btn',
            {
              onclick: once(async () => {
                b.disabled = true;
                b.textContent = T('Wird gelesen …', 'Reading …');
                try {
                  const v = await api('buys', { shop: id });
                  if (!d.isConnected) return;
                  d.close();
                  buyPreview(v);
                } finally {
                  b.disabled = false;
                  b.textContent = T('Lesen', 'Read');
                }
              }),
            },
            T('Lesen', 'Read')
          );
        b.dataset.buys = id;
        return h(
          'div.bought.from',
          {},
          dot(id),
          h(
            'span',
            {},
            h('b', {}, P(id).name),
            h('small.muted', {}, n ? T(`${buys_(n)} übernommen`, X`${buys_(n)} imported`) : T('Noch nichts übernommen', 'Nothing imported yet'))
          ),
          h(
            'span.wtools',
            {},
            n
              ? h(
                  'button.link',
                  {
                    onclick: guard(async () => {
                      const k = await api('buys_undo', { shop: id });
                      d.close();
                      await reload();
                      toast(T(`${P(id).name}: ${buys_(k)} entfernt`, X`${P(id).name}: ${buys_(k)} removed`));
                    }),
                  },
                  T('Wieder entfernen', 'Remove again')
                )
              : '',
            b
          )
        );
      })
    ),
    [[T('Schließen', 'Close')]]
  );
  d.classList.add('wide');
}

function pagesOf(n, cur, on) {
  const last = Math.ceil(n / PAGE) - 1,
    show = [...new Set([0, cur - 1, cur, cur + 1, last])].filter(i => i >= 0 && i <= last).sort((a, b) => a - b),
    btn = (i, t, lab) =>
      h(
        'button',
        { class: i === cur ? 'on' : '', disabled: i < 0 || i > last, 'aria-label': lab, 'aria-current': i === cur ? 'page' : null, onclick: () => on(i) },
        t
      );
  return last < 1
    ? ''
    : h(
        'nav.pages',
        { 'aria-label': T('Seiten', 'Pages') },
        btn(cur - 1, '‹', T('Vorige Seite', 'Previous page')),
        show.flatMap((i, k) => [k && i - show[k - 1] > 1 ? h('span', {}, '…') : '', btn(i, String(i + 1), T(`Seite ${i + 1}`, X`Page ${i + 1}`))]),
        btn(cur + 1, '›', T('Nächste Seite', 'Next page'))
      );
}

function pMoney(box, d) {
  const cur = curOf(),
    codes = codesOf(d.l),
    mine = ordersIn(cur),
    Y = new Date().getFullYear(),
    yr = o => new Date(o.at * 1000).getFullYear(),
    sum = l => l.reduce((a, o) => a + o.amount, 0),
    thisY = mine.filter(o => yr(o) === Y),
    bud = +S.set.budget || 0;
  const addBtn = h('button.btn.pri', { onclick: () => editOrder({}) }, ico('plus'), T('Kauf eintragen', 'Add a purchase'));
  const getBtn = h('button.btn', { onclick: guard(buyShops) }, T('Käufe übernehmen', 'Import purchases'));
  const setBud = h(
    'button.btn',
    {
      onclick: () => {
        const i = h('input', { type: 'number', min: 0, step: 10, value: bud || '' });
        dialog(
          T('Budget für ein Jahr', 'Yearly budget'),
          h('label', {}, T('So viel möchtest du höchstens ausgeben', 'The most you want to spend') + ` (${cur})`, i),
          [
            [T('Abbrechen', 'Cancel')],
            [
              T('Speichern', 'Save'),
              async () => {
                await save({ budget: +i.value || 0 });
                again();
              },
              'pri',
            ],
          ]
        );
      },
    },
    bud ? T('Budget ändern', 'Change budget') : T('Budget festlegen', 'Set a budget')
  );
  const spent = sum(thisY),
    head = h(
      'section.psec',
      {},
      h('div.sect', {}, h('h2', {}, T(`Dein Jahr ${Y}`, X`Your ${Y}`)), h('div.wtools', {}, getBtn, setBud, addBtn)),
      unpriced(),
      bud
        ? h(
            'div.budget',
            { class: spent > bud ? 'over' : '' },
            h('p', {}, h('b', {}, amount(spent, cur)), T(` von ${amount(bud, cur)}`, X` of ${amount(bud, cur)}`)),
            h('i', {}, h('u', { style: { width: Math.min(100, (spent / bud) * 100) + '%' } })),
            h(
              'p.muted',
              {},
              spent > bud
                ? T(`${amount(spent - bud, cur)} über deinem Budget`, X`${amount(spent - bud, cur)} over budget`)
                : T(`${amount(bud - spent, cur)} übrig`, X`${amount(bud - spent, cur)} left`)
            )
          )
        : ''
    );
  const inPass = S.wish.filter(w => passOf(w.title).length),
    ownPass = d.l.filter(g => passOf(g.title).length);
  const passBox =
    ownPass.length || inPass.length
      ? sect(
          T('Abos', 'Subscriptions'),
          h(
            'p',
            {},
            T(
              `${games_(ownPass.length)} aus deiner Bibliothek und ${inPass.length} von deiner Wunschliste stecken gerade in: ${passes()
                .map(p => PASS[p])
                .join(', ')}.`,
              X`${games_(ownPass.length)} from your library and ${inPass.length} from your wishlist are currently in: ${passes()
                .map(p => PASS[p])
                .join(', ')}.`
            )
          ),
          inPass.length
            ? h(
                'div.minis',
                {},
                inPass
                  .slice(0, 9)
                  .map(w =>
                    h(
                      'button.mini',
                      { onclick: () => go('detail', pickHit(w)) },
                      pic(imgs(w), ph),
                      h('div', {}, h('b', {}, w.title), h('span.muted', {}, passOf(w.title).join(', ')))
                    )
                  )
              )
            : ''
        )
      : '';
  if (!mine.length && !codes.length)
    return box.append(
      head,
      h(
        'p.muted',
        {},
        T(
          'Noch keine Käufe. Übernimm sie von deinen Plattformen oder trage sie selbst ein. Kaufst du über Leikora, wird der Preis erfasst, sobald das Spiel in deiner Bibliothek auftaucht.',
          'No purchases yet. Import them from your platforms or add them yourself. Buy through Leikora and the price is recorded once the game shows up in your library.'
        )
      ),
      passBox
    );
  const listed = [...mine, ...codes];
  if (!listed.some(o => yr(o) === MO.year)) MO.year = 'all';
  const inYear = o => MO.year === 'all' || yr(o) === MO.year,
    every = mine.filter(inYear),
    shown_ = listed.filter(inYear),
    l = every.filter(o => !gratis(o)),
    given = new Set(every.filter(gratis).flatMap(o => (o.keys.length ? o.keys : [o.title]))).size,
    extra = l.filter(o => o.ingame),
    cost = new Map(),
    full = l.filter(o => !o.ingame && o.keys.length);
  for (const o of l) for (const k of o.keys) cost.set(k, (cost.get(k) || 0) + o.amount / o.keys.length);
  const owned = [...cost].map(([k, c]) => ({ g: d.by.get(k), c })).filter(x => x.g && x.c > 0),
    per = owned
      .filter(x => x.g.minutes >= 30)
      .map(x => ({ g: x.g, c: x.c / (x.g.minutes / 60) }))
      .sort((a, b) => a.c - b.c),
    used = owned.filter(x => x.g.minutes),
    tm = used.reduce((a, x) => a + x.g.minutes, 0),
    idle = owned.filter(x => !x.g.minutes && !x.g.last).sort((a, b) => b.c - a.c),
    bought = new Set(full.flatMap(o => o.keys)).size,
    add = x => x.reduce((a, y) => a + y.c, 0),
    t = new Date();
  const mon = [...Array(12)].map((_, i) => {
    const x = new Date(t.getFullYear(), t.getMonth() - 11 + i, 1),
      k = dkey(x / 1000 + 43200).slice(0, 7),
      v = sum(mine.filter(o => dkey(o.at).startsWith(k)));
    return {
      v,
      x: amount(v, cur),
      t: x.toLocaleDateString(loc(), { month: 'short' }),
      tip: x.toLocaleDateString(loc(), { month: 'long', year: 'numeric' }) + ': ' + (v ? amount(v, cur) : '0'),
    };
  });
  const years = [...new Set(listed.map(yr))].sort((a, b) => b - a),
    ph_ = c => T(`${amount(c, cur)} je Stunde`, X`${amount(c, cur)} per hour`),
    home = o => {
      const g = d.by.get(o.keys[0]);
      return o.from || (g && (g.entries.find(e => known_(e.platform)) || g.entries[0]).platform);
    },
    plats = group(l, home, o => o.amount),
    spenders = group(
      extra.filter(o => d.by.get(o.keys[0])),
      o => o.keys[0],
      o => o.amount
    ).slice(0, 5);
  const list = h('div'),
    KINDS_ = [
      ['all', T('Alle', 'All'), o => !gratis(o) || o.how],
      ['game', T('Spiele', 'Games'), o => !gratis(o) && !o.ingame && o.keys.length === 1],
      ['bundle', T('Bundles und Sonstiges', 'Bundles and other'), o => !gratis(o) && !o.ingame && o.keys.length !== 1],
      ['ingame', T('Im Spiel', 'In-game'), o => !gratis(o) && o.ingame],
      ['idle', T('Nie gespielt', 'Never played'), o => idle.some(x => o.keys.includes(x.g.key))],
      ['gift', T('Geschenke', 'Gifts'), o => gratis(o) && o.how === 'gift'],
      ['code', T('Keys ohne Preis', 'Keys without a price'), o => o.open],
      ['free', T('Kostenlos', 'Free'), o => gratis(o) && !o.how],
    ].filter(x => shown_.some(x[2]));
  if (!KINDS_.some(x => x[0] === MO.kind)) MO.kind = KINDS_[0][0];
  const idleRow = ({ g, c }) => {
    const o = l.filter(o => o.keys.includes(g.key)).sort((a, b) => b.at - a.at)[0];
    return h('div.both', {}, mini(g, T('Gekauft: ', 'Bought: ') + orderNote(o)), h('button.link', { onclick: () => editOrder(o) }, money(c, cur)));
  };
  const drawList = () => {
    const f = MO.kind === 'idle' ? idle : shown_.filter(KINDS_.find(x => x[0] === MO.kind)[2]).sort((a, b) => b.at - a.at);
    MO.page = Math.min(MO.page, Math.max(0, Math.ceil(f.length / PAGE) - 1));
    list.replaceChildren(
      ...[
        KINDS_.length > 2 || given
          ? h(
              'div.years',
              {},
              segment(
                KINDS_.map(x => x.slice(0, 2)),
                MO.kind,
                v => {
                  MO.kind = v;
                  MO.page = 0;
                  drawList();
                }
              )
            )
          : '',
        h(
          'div.list2.orders',
          {},
          f.slice(MO.page * PAGE, (MO.page + 1) * PAGE).map(o => (o.g ? idleRow(o) : orderRow(o, x => editOrder(x))))
        ),
        pagesOf(f.length, MO.page, i => {
          MO.page = i;
          drawList();
          list.scrollIntoView({ block: 'start' });
        }),
      ].filter(Boolean)
    );
  };
  drawList();
  box.append(
    ...[
      head,
      years.length > 1
        ? h(
            'div.years',
            {},
            segment([['all', T('Alle Jahre', 'All years')], ...years.map(y => [y, String(y)])], MO.year, v => {
              MO.year = v;
              MO.page = 0;
              again();
            })
          )
        : '',
      h(
        'div.figs',
        {},
        fig(T('Ausgegeben', 'Spent'), amount(sum(l), cur), buys_(l.length)),
        extra.length ? fig(T('Davon in Spielen', 'Of that inside games'), amount(sum(extra), cur), buys_(extra.length)) : '',
        bought ? fig(T('Im Schnitt je Spiel', 'Average per game'), money(sum(full) / bought, cur), games_(bought)) : '',
        tm ? fig(T('Je Spielstunde', 'Per hour played'), amount(add(used) / (tm / 60), cur)) : '',
        idle.length
          ? fig(T('Gekauft, nie gespielt', 'Bought, never played'), amount(add(idle), cur), games_(idle.length) + T(' ansehen', ', show'), () => {
              MO.kind = 'idle';
              MO.page = 0;
              drawList();
              list.closest('section').scrollIntoView({ block: 'start', behavior: 'smooth' });
            })
          : '',
        given ? fig(T('Kostenlos bekommen', 'Got for free'), games_(given)) : ''
      ),
      sect(T('Ausgaben je Monat', 'Spending per month'), columns(mon, T('Ausgaben je Monat', 'Spending per month'))),
      per.length && per.length <= 5
        ? sect(
            T('Hat sich gelohnt', 'Best value'),
            h(
              'div.minis',
              {},
              per.map(x => mini(x.g, ph_(x.c)))
            )
          )
        : per.length
          ? h(
              'div.duo',
              {},
              sect(
                T('Hat sich gelohnt', 'Best value'),
                h(
                  'div.minis.one',
                  {},
                  per.slice(0, 5).map(x => mini(x.g, ph_(x.c)))
                )
              ),
              per.length > 5
                ? sect(
                    T('Da geht noch was', 'Still room to play'),
                    h(
                      'div.minis.one',
                      {},
                      per
                        .slice(5)
                        .slice(-5)
                        .reverse()
                        .map(x => mini(x.g, ph_(x.c)))
                    )
                  )
                : ''
            )
          : '',
      spenders.length
        ? sect(
            T('Am meisten in Spielen ausgegeben', 'Most spent inside games'),
            h(
              'div.minis',
              {},
              spenders.map(x => mini(d.by.get(x.t), amount(x.v, cur)))
            )
          )
        : '',
      plats.length > 1
        ? sect(T('Nach Plattform', 'By platform'), bars(plats.map(x => ({ icon: dot(x.t), t: P(x.t).name, v: x.v, x: amount(x.v, cur), tip: buys_(x.n) }))))
        : '',
      passBox,
      sect(T('Alle Käufe', 'All purchases'), list),
    ].filter(Boolean)
  );
}
