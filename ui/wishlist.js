const W = { q: '', sort: 'cut', only: 'all', shop: '', folder: null, marked: null, at: null };

function wishlist(main, arg, top) {
  if (W.at !== hist[pos]) {
    W.marked = null;
    if (arg === 'sale') Object.assign(W, { only: 'sale', shop: '', folder: null, q: '' });
  }
  W.at = hist[pos];
  if (W.folder && !S.folders.some(f => f.id === W.folder)) W.folder = null;
  const chk = h(
    'button.btn',
    {
      onclick: guard(async () => {
        chk.disabled = true;
        chk.textContent = T('Prüfe Preise …', 'Checking prices …');
        try {
          await api('wish_check');
          await loadWish();
        } finally {
          if (hist[pos].view === 'wishlist') again();
        }
      }),
    },
    T('Preise jetzt prüfen', 'Check prices now')
  );
  if (!S.wish.length) light();
  if (!S.wish.length)
    return main.replaceChildren(
      h(
        'div.scroll',
        {},
        h(
          'div.empty',
          {},
          h(
            'div',
            {},
            h('h2', {}, T('Deine Wunschliste ist leer', 'Your wishlist is empty')),
            h(
              'p.muted',
              {},
              T(
                'Setze Spiele aus dem Store auf die Liste. Wunschlisten deiner verbundenen Konten kommen beim Abgleich von selbst dazu.',
                'Add games from the store. Wishlists from your connected accounts are added automatically on sync.'
              )
            ),
            h('button.btn.pri', { onclick: () => go('store') }, T('Zum Store', 'Go to store'))
          )
        )
      )
    );
  const list = h('div.list2'),
    bar = h('div.fbar'),
    title = h('h2'),
    pen = h('button.btn.icon', {
      title: T('Ordner umbenennen oder löschen', 'Rename or delete folder'),
      onclick: () =>
        editFolder(
          S.folders.find(f => f.id === W.folder),
          [],
          enter
        ),
    }),
    marks = h('div.marks', { role: 'status' }),
    choose = h('button.btn', { onclick: () => mark(W.marked ? null : new Set()) }),
    by = {
      cut: (a, b) => (b.best?.cut || 0) - (a.best?.cut || 0),
      price: (a, b) => (worth(a.best?.price, a.best?.currency) ?? 1e12) - (worth(b.best?.price, b.best?.currency) ?? 1e12),
      added: (a, b) => (b.added || 0) - (a.added || 0),
      title: () => 0,
    },
    only = {
      all: () => true,
      sale: w => w.best?.cut > 0,
      soon: w => w.release,
      demo: w => radarOf(w.steam).demo,
    };
  pen.append(ico('pen'));
  const inShop = w => !W.shop || (W.shop === '-' ? !w.from?.length : !!w.from?.includes(W.shop));
  const sign = new Intl.NumberFormat(loc(), { style: 'currency', currency: S.set.currency || 'EUR' }).formatToParts(0).find(p => p.type === 'currency').value;
  let seen = [];
  const mark = v => {
    W.marked = v;
    draw();
  };
  const open = id => {
    W.folder = id;
    if (W.marked) W.marked.clear();
    for (const c of bar.querySelectorAll('.fcard:not(.new)')) {
      c.classList.toggle('on', c.dataset.id === String(id));
      c.setAttribute('aria-pressed', String(c.dataset.id === String(id)));
    }
    draw();
  };
  const enter = id => {
    W.folder = id;
    paint();
  };
  const moved = late => {
    if (late !== true) W.marked = null;
    if (sc.isConnected) paint();
  };
  const remove = (keys, ask) => dropWish(keys, () => (S.wish.length ? moved() : again()), ask);
  const alarm = w =>
    h(
      'label.alarm',
      {
        class: w.target != null ? 'set' : '',
        'data-tip': T('Leikora meldet sich, sobald das Spiel so günstig ist', 'Leikora tells you once the game is this cheap'),
      },
      ico('bell'),
      h('input', {
        type: 'number',
        min: 0,
        step: '0.5',
        value: w.target ?? '',
        'aria-label': T(`Preisalarm für ${w.title}`, X`Price alert for ${w.title}`),
        placeholder: T('Alarm ab', 'Alert at'),
        onchange: guard(async e => {
          const v = parseFloat(e.target.value);
          e.target.parentNode.classList.toggle('set', !isNaN(v));
          await api('wish_set', { title: w.title, target: isNaN(v) ? null : v });
          await loadWish();
        }),
      }),
      sign
    );
  const line = w => {
    const inside = foldersOf(w.key),
      on = W.marked?.has(w.key);
    const flip = () => {
      W.marked[on ? 'delete' : 'add'](w.key);
      draw();
    };
    return h(
      'div.wish',
      {
        class: on ? 'sel' : '',
        draggable: !S.sofa,
        ondragstart: e => (e.target.matches?.('input') ? e.preventDefault() : dragOut(e, on ? [...W.marked] : [w.key], w.title)),
        ondragend: dragEnd,
      },
      W.marked && h('input', { type: 'checkbox', checked: on, 'aria-label': w.title, onchange: flip }),
      h('div.shot', { onclick: W.marked ? flip : () => go('detail', pickHit(w)) }, pic(imgs(w), ph)),
      h(
        'div',
        {},
        h('button.link', { onclick: W.marked ? flip : () => go('detail', pickHit(w)) }, h('b', {}, w.title)),
        h(
          'div.from',
          {},
          (w.from || []).map(dot),
          inside.filter(f => f.id !== W.folder).map(f => h('button.link.infolder', { onclick: () => open(f.id) }, ico('folder'), f.name)),
          ownLine(w.title),
          eaChip(w.steam),
          radarOf(w.steam).demo && demoChip(w.steam),
          w.release
            ? h('span.muted', {}, T('Erscheint am ', 'Out on ') + day(w.release))
            : w.low?.all != null
              ? h('span.muted', {}, T('Tiefstpreis: ', 'Low: ') + money(w.low.all, w.low.currency))
              : null
        )
      ),
      w.best ? h('span.cost', {}, price(w.best), h('div.muted', {}, w.best.shop)) : h('span.cost.muted', {}, T('Noch kein Preis', 'No price yet')),
      alarm(w),
      h(
        'div.acts',
        {},
        h(
          'button.btn.icon',
          {
            title: whereTo(),
            onclick: () => pickFolder([w.key], moved),
          },
          ico('folder')
        ),
        h(
          'button.btn.icon',
          {
            title: T('Von der Wunschliste entfernen', 'Remove from wishlist'),
            onclick: once(() => remove([w.key])),
          },
          ico('close')
        )
      )
    );
  };
  const sum = l => {
    const p = l.filter(w => w.best),
      c = S.set.currency,
      add = f => p.reduce((a, w) => a + worth(f(w.best), w.best.currency), 0),
      full = add(b => b.regular || b.price),
      cost = add(b => b.price);
    if (!p.length || p.some(w => worth(w.best.price, w.best.currency) == null)) return games_(l.length);
    return [
      games_(l.length) + T(', zusammen ', ', together '),
      h('b', {}, (p.some(w => w.best.currency !== c) ? '≈ ' : '') + amount(cost, c)),
      full - cost > 0.01 ? T(` statt ${money(full, c)}`, X` instead of ${money(full, c)}`) : '',
      p.length < l.length ? T(` (${l.length - p.length} noch ohne Preis)`, X` (${l.length - p.length} without a price yet)`) : '',
    ];
  };
  const drawMarks = () => {
    const n = W.marked?.size || 0,
      whole = n === seen.length;
    choose.textContent = W.marked ? T('Auswahl beenden', 'Stop selecting') : T('Auswählen', 'Select');
    choose.disabled = !seen.length && !W.marked;
    marks.hidden = !W.marked;
    if (!W.marked) return;
    marks.replaceChildren(
      h('b', {}, T(`${n} ausgewählt`, X`${n} selected`)),
      h(
        'button.btn',
        { disabled: !seen.length, onclick: () => mark(new Set(whole ? [] : seen.map(w => w.key))) },
        whole && n ? T('Keine', 'None') : T('Alle', 'All')
      ),
      h('button.btn.pri', { disabled: !n, onclick: () => pickFolder([...W.marked], moved) }, ico('folder'), whereTo()),
      h(
        'button.btn',
        {
          disabled: !n,
          onclick: () => remove([...W.marked], true),
        },
        T('Entfernen', 'Remove')
      )
    );
  };
  const none = here =>
    here.length
      ? h('p.muted', {}, T('Kein Spiel passt zu diesem Filter.', 'No game matches this filter.'))
      : W.folder
        ? h(
            'div',
            {},
            h('p', {}, T('Dieser Ordner ist noch leer.', 'This folder is still empty.')),
            h('p.muted', {}, T('Zieh Spiele auf den Ordner oder wähle gleich mehrere aus.', 'Drag games onto the folder or select several at once.')),
            h(
              'button.btn.pri',
              {
                onclick: () => {
                  open(null);
                  mark(new Set());
                },
              },
              T('Spiele auswählen', 'Select games')
            )
          )
        : h('p.muted', {}, T('Jedes Spiel liegt in einem Ordner.', 'Every game is in a folder.'));
  const draw = () => {
    const q = norm(W.q || ' ').trim(),
      here = inFolder(W.folder),
      f = S.folders.find(f => f.id === W.folder);
    seen = here
      .filter(w => (!q || w.key.includes(q)) && only[W.only](w) && inShop(w))
      .sort((a, b) => a.title.localeCompare(b.title))
      .sort(by[W.sort]);
    if (W.marked) W.marked = new Set(seen.map(w => w.key).filter(k => W.marked.has(k)));
    title.replaceChildren(f?.name || (W.folder === '' ? T('Ohne Ordner', 'No folder') : T('Alle Spiele', 'All games')), h('small', {}, sum(seen)));
    pen.hidden = !f;
    list.classList.toggle('marking', !!W.marked);
    list.replaceChildren(...(seen.length ? seen.map(line) : [h('div.nothing', {}, none(here))]));
    drawMarks();
  };
  const paint = () => {
    bar.replaceChildren(folderBar(W.folder, open, enter, moved));
    draw();
  };
  const sets = [
    ['all', T('Alle', 'All')],
    ['sale', T('Im Angebot', 'On sale')],
    ['soon', T('Kommt noch', 'Upcoming')],
    ['demo', T('Mit Demo', 'With a demo')],
  ].filter(([k]) => !['soon', 'demo'].includes(k) || S.wish.some(only[k]));
  if (!sets.some(s => s[0] === W.only)) W.only = 'all';
  const at = SHOPS.filter(id => S.wish.some(w => w.from?.includes(id))),
    alone = S.wish.filter(w => !w.from?.length).length;
  if (W.shop === '-' ? !alone : !at.includes(W.shop)) W.shop = '';
  const shopSel =
    at.length > 0 &&
    h(
      'select',
      {
        'aria-label': T('Nach Store filtern', 'Filter by store'),
        onchange: e => {
          W.shop = e.target.value;
          draw();
        },
      },
      [
        ['', T('Alle Stores', 'All stores')],
        ...at.map(id => [id, `${P(id).name} (${S.wish.filter(w => w.from?.includes(id)).length})`]),
        ...(alone ? [['-', T(`Nur in Leikora (${alone})`, X`Only in Leikora (${alone})`)]] : []),
      ].map(([v, t]) => h('option', { value: v, selected: W.shop === v }, t))
    );
  const seg = segment(sets, W.only, v => {
    W.only = v;
    draw();
  });
  const sc = h(
    'div.scroll',
    {},
    h(
      'div.page.wishes',
      {},
      h('div.head', {}, h('h1', {}, T('Wunschliste', 'Wishlist')), chk),
      bar,
      h('div.wtitle', {}, title, pen),
      h(
        'div.wtools',
        {},
        find(
          h('input', {
            type: 'search',
            placeholder: T('Wunschliste filtern', 'Filter wishlist'),
            value: W.q,
            oninput: e => {
              W.q = e.target.value;
              draw();
            },
          })
        ),
        seg,
        shopSel,
        h(
          'select',
          {
            'aria-label': T('Sortierung', 'Sort'),
            onchange: e => {
              W.sort = e.target.value;
              draw();
            },
          },
          [
            ['cut', T('Höchster Rabatt', 'Biggest discount')],
            ['price', T('Günstigste zuerst', 'Lowest price')],
            ['added', T('Zuletzt hinzugefügt', 'Recently added')],
            ['title', T('Nach Name', 'By name')],
          ].map(([v, t]) => h('option', { value: v, selected: W.sort === v }, t))
        ),
        choose
      ),
      list,
      marks
    )
  );
  main.replaceChildren(sc);
  scene(sc, 'wishlist', S.wish);
  paint();
  sc.scrollTop = top || 0;
  loadRadar(S.wish.map(w => w.steam))
    .then(new_ => new_ && sc.isConnected && (typing() || W.marked ? draw() : again()))
    .catch(() => {});
}
const KY = { only: 'all' };
const keysBtn = () =>
  S.lib.some(g => g.entries.some(isKey)) &&
  h('button.btn.icon', { title: T('Offene Humble-Keys', 'Unredeemed Humble keys'), onclick: () => go('keys') }, ico('key'));

function keys(main, _, top) {
  const out = h('div', {}, h('p.loading', {}, T('Lade Keys …', 'Loading keys …'))),
    seg = h('div'),
    sc = h(
      'div.scroll',
      {},
      h(
        'div.page',
        { style: { 'max-width': '980px' } },
        h(
          'div.head',
          {},
          h('h1', {}, T('Offene Humble-Keys', 'Unredeemed Humble keys')),
          h('button.btn', { onclick: () => openUrl('https://www.humblebundle.com/home/keys') }, T('Bei Humble einlösen', 'Redeem at Humble'))
        ),
        seg,
        out
      )
    );
  main.replaceChildren(sc);
  let l = [];
  const dup = k => k.own.length > 0 || k.copies > 1,
    soon = k => k.ends && k.ends < now() + 60 * 86400;
  const SETS = () => [
    ['all', T('Alle', 'All'), () => true],
    ['dup', T('Doppelt', 'Duplicates'), dup],
    ['ends', T('Laufen ab', 'Expiring'), soon],
    ['give', T('Zum Verschenken', 'To give away'), k => k.give],
  ];
  const TYPE = { steam: 'steam', gog: 'gog', origin: 'ea', uplay: 'ubisoft', epic: 'epic' };
  const line = k =>
    h(
      'div.both',
      {},
      h(
        'div.mini',
        {},
        pic([k.steam && steamImg(k.steam, 'library_600x900.jpg'), k.steam && steamImg(k.steam)], () => h('div.nocover')),
        h(
          'div',
          {},
          h('b', {}, k.title),
          h(
            'span.muted',
            {},
            [
              TYPE[k.type] ? P(TYPE[k.type]).name : k.type,
              k.own.length ? T('hast du schon auf ', 'already yours on ') + k.own.map(p => P(p).name).join(', ') : '',
              k.copies > 1 ? T(`${k.copies} Keys davon`, X`${k.copies} keys of it`) : '',
              k.from ? T('aus ', 'part of ') + k.from : '',
            ]
              .filter(Boolean)
              .join(', ')
          ),
          k.ends
            ? h(
                'span',
                { class: soon(k) ? 'err' : 'muted' },
                k.ends < now() ? T('Abgelaufen am ', 'Expired on ') + day(k.ends) : T('Einlösen bis ', 'Redeem by ') + day(k.ends)
              )
            : ''
        )
      ),
      h(
        'button.btn',
        {
          class: k.give ? 'has' : '',
          'aria-pressed': String(k.give),
          onclick: guard(async () => {
            l = await api('key_give', { id: k.id, on: !k.give });
            draw();
          }),
        },
        k.give ? ico('check') : ico('gift'),
        T('Verschenken', 'Give away')
      )
    );
  const draw = () => {
    const sets = SETS(),
      v = l.filter(sets.find(s => s[0] === KY.only)[2]).sort((a, b) => (a.ends || 1e12) - (b.ends || 1e12) || a.title.localeCompare(b.title));
    seg.replaceChildren(
      h(
        'div.wtools',
        {},
        segment(
          sets.map(([k, t, f]) => [k, `${t} (${l.filter(f).length})`]),
          KY.only,
          x => {
            KY.only = x;
            draw();
          }
        ),
        KY.only === 'give' && v.length
          ? h(
              'button.btn',
              {
                onclick: guard(async () => {
                  await navigator.clipboard.writeText(v.map(k => k.title).join('\n'));
                  toast(T('Liste kopiert', 'List copied'));
                }),
              },
              T('Titel kopieren', 'Copy titles')
            )
          : ''
      )
    );
    out.replaceChildren(
      v.length
        ? h('div.list2', {}, v.map(line))
        : h(
            'p.muted',
            { style: { 'margin-top': '20px' } },
            {
              all: T('Alle Keys sind eingelöst.', 'All keys are redeemed.'),
              dup: T('Kein Key ist doppelt.', 'No duplicate keys.'),
              ends: T('In den nächsten zwei Monaten läuft kein Key ab.', 'No key expires in the next two months.'),
              give: T('Markiere Keys mit „Verschenken“, dann sammelt Leikora sie hier.', 'Mark keys with “Give away” to collect them here.'),
            }[KY.only]
          )
    );
  };
  api('keys')
    .then(x => {
      l = x;
      draw();
      sc.scrollTop = top || 0;
    })
    .catch(e => out.replaceChildren(h('p.err', {}, String(e))));
}
