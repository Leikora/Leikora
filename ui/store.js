const price = o =>
  o.price == null
    ? h('span.price', {}, h('small', {}, T('Preis auf der Seite', 'See page for price')))
    : h(
        'span.price',
        {},
        o.cut > 0 && h('span.cut', {}, ltr(`-${o.cut}%`)),
        o.cut > 0 && o.regular && h('s', {}, money(o.regular, o.currency)),
        h('b', { 'data-tip': about(o.price, o.currency) || null }, money(o.price, o.currency))
      );
const CATALOG = ['steam', 'epic', 'gog', 'xbox', 'nintendo', 'playstation', 'indiegala', 'gamesplanet', 'gmg', 'fanatical', 'gamersgate'],
  here = id => !S.set.cash || id in S.set.cash,
  catalog = () => CATALOG.filter(id => shown(id) && here(id));
const SHOP_ID = {
  Steam: 'steam',
  GOG: 'gog',
  'Epic Games Store': 'epic',
  'Microsoft Store': 'xbox',
  'Nintendo eShop': 'nintendo',
  'PlayStation Store': 'playstation',
  IndieGala: 'indiegala',
  Gamesplanet: 'gamesplanet',
  GreenManGaming: 'gmg',
  Fanatical: 'fanatical',
  GamersGate: 'gamersgate',
  'Instant Gaming': 'instantgaming',
};
const offerOf = i => ({
  p: i.p || SHOP_ID[i.shop],
  shop: i.shop,
  price: i.price,
  regular: i.regular,
  cut: i.cut || 0,
  currency: i.currency,
  url: i.url,
  drm: i.drm,
});

const cheapest = o => {
  o.on.sort((a, b) => (worth(a.price, a.currency) ?? 1e12) - (worth(b.price, b.currency) ?? 1e12));
  const b = o.on[0];
  Object.assign(o, { price: b.price, regular: b.regular, cut: b.cut, currency: b.currency, shop: b.shop });
};
function joinInto(map, i) {
  const k = norm(i.title),
    o = map.get(k),
    n = offerOf(i);
  if (!o) {
    const x = { ...i, on: [n] };
    map.set(k, x);
    return x;
  }
  if (o.on.some(x => x.p === n.p)) return null;
  o.on.push(n);
  cheapest(o);
  for (const f of ['steam', 'gog', 'gog_url', 'demo_url', 'demo', 'soon', 'epic', 'short', 'rating', 'votes', 'date']) o[f] ??= i[f];
  if (!o.t?.length && i.t?.length) o.t = i.t;
  return o;
}
const shopDots = i => {
  const l = [...new Set((i.on || [offerOf(i)]).map(o => o.p).filter(Boolean))];
  return l.length ? h('span.dots', {}, l.map(dot)) : '';
};
const weave = ls => {
  const o = [];
  for (let n = 0; ls.some(l => n < l.length); n++) for (const l of ls) if (l[n]) o.push(l[n]);
  return o;
};
const joined = l => {
  const m = new Map();
  for (const i of l) joinInto(m, i);
  return [...m.values()];
};
const pickHit = d =>
  Object.fromEntries(
    ['title', 'steam', 'gog', 'gog_url', 'demo_url', 'epic', 'epic_ns', 'ms', 'image', 'short', 'also', 'also_at', 'links']
      .filter(k => (k === 'also' ? d.on || d.also : d[k]))
      .map(k => [k, k === 'also' ? d.also || d.on.filter(o => !['steam', 'gog', 'epic'].includes(o.p)) : d[k]])
  );
const ownLine = t => {
  const g = owned(t);
  return g
    ? h('span.own', {}, T('In deiner Bibliothek', 'In your library'))
    : famLine(t) ||
        (passOf(t).length
          ? h(
              'span.own',
              {},
              hasPass(t).length ? T('In deinem Abo: ', 'In your subscription: ') + hasPass(t).join(', ') : T('Im ', 'On ') + passOf(t).join(T(' und ', ' and '))
            )
          : null);
};
const ph = () => h('div.ph');
const imgs = i => [i.image, i.steam && steamImg(i.steam)];
const LOST = new Map(),
  lostKey = i => `${norm(i.title)}|${i.steam || ''}`;
const lostSeen = new IntersectionObserver(l => {
  for (const { target: e, isIntersecting } of l)
    if (isIntersecting || !e.isConnected) {
      lostSeen.unobserve(e);
      if (isIntersecting) search_(e);
    }
});
const search_ = async e => {
  const i = e.item,
    k = lostKey(i);
  if (!LOST.has(k))
    LOST.set(
      k,
      api('picture', pickHit(i)).then(
        l => l,
        () => []
      )
    );
  const l = await LOST.get(k);
  LOST.set(k, l);
  if (l.length && e.isConnected) e.replaceWith(pic(l, ph));
};
const shot = (i, first) => {
  const l = LOST.get(lostKey(i));
  return pic([first, ...(Array.isArray(l) ? l : []), ...imgs(i)], () => {
    const e = ph();
    e.item = i;
    if (i.title && !Array.isArray(l)) lostSeen.observe(e);
    return e;
  });
};
const tileText = i => h('div.b', {}, h('b', {}, i.title), ownLine(i.title), i.gem ? gemLine(i) : '', i.demo ? demoLine(i) : h('span.price', {}, price(i)));
const tile = i => {
  const e = h('button.tile', { onclick: () => go('detail', pickHit(e.item)) }, shot(i), shopDots(i), tileText(i));
  e.item = i;
  return e;
};
const tileSig = i => JSON.stringify([i.price, i.regular, i.cut, i.currency, i.rating, i.on?.map(o => o.p)]);
const retile = (e, i) => {
  const changed = tileSig(e.item) !== tileSig(i);
  e.item = i;
  if (!changed) return;
  e.querySelector('.b').replaceWith(tileText(i));
  e.querySelector('.dots')?.replaceWith(shopDots(i) || '');
};
const gemLine = i => h('small.muted', {}, T(`${i.rating} % von ${num(i.votes)} Bewertungen`, X`${i.rating}% of ${num(i.votes)} reviews`));
let gemOf = 0;
const gemTiers = () => {
  const [a, b, c] = steps();
  return [
    [0, T('Alle', 'All'), 0, 1e12],
    [1, T('bis ', 'up to ') + cash(a), 0, a],
    [2, `${num(a)}–${cash(b)}`, a, b],
    [3, `${num(b)}–${cash(c)}`, b, c],
    [4, T('über ', 'over ') + cash(c), c, 1e12],
  ];
};
const gemsToday = l => {
  const you = S.set.taste !== false && tasteOf(),
    day_ = Math.floor(now() / 86400),
    luck = i => ((+i.steam * 2654435761 + day_ * 40503) >>> 0) % 1000;
  return (you ? rankFor(you, l).slice(0, 90) : l).sort((a, b) => luck(a) - luck(b));
};
const demoLine = i =>
  h(
    'div.from',
    {},
    h('span.demo', {}, T('Demo', 'Demo')),
    i.price != null ? price(i) : i.soon ? h('span.muted', {}, T('Spiel kommt noch', 'Game not out yet')) : ''
  );
const openShop = guard(async id => {
  const r = await api('open_store', { platform: id });
  toast(r.in === 'client' ? T(`${r.name} wird geöffnet`, X`Opening ${r.name}`) : T(`${r.name} öffnet sich im Browser`, X`${r.name} opens in your browser`));
});
const SHOPS = [
  'steam',
  'epic',
  'gog',
  'xbox',
  'ea',
  'ubisoft',
  'battlenet',
  'amazon',
  'rockstar',
  'playstation',
  'nintendo',
  'itch',
  'humble',
  'indiegala',
  'riot',
  'hoyoplay',
  'wargaming',
  'paradox',
  'minecraft',
];
function openLaunchers() {
  const l = SHOPS.filter(id => S.plats.some(p => p.id === id && p.shown)),
    where = id =>
      S.set.open_in_client !== false && (P(id).client || id === 'xbox')
        ? T('Öffnet den Launcher', 'Opens the launcher')
        : T('Öffnet die Webseite', 'Opens the website');
  const d = dialog(
    T('Original-Store öffnen', 'Open the original store'),
    h(
      'div.pick.two',
      {},
      l.map(id =>
        h(
          'button',
          {
            onclick: () => {
              d.close();
              openShop(id);
            },
          },
          dot(id),
          h('span', {}, P(id).name, h('small.muted', {}, where(id)))
        )
      )
    ),
    [[T('Schließen', 'Close')]]
  );
  d.classList.add('wide');
}
const shopCard = id => {
  const sub = h('small.muted', {}, T('Lade …', 'Loading …')),
    best = h('em', { hidden: true }),
    e = h(
      'button.shop',
      { onclick: () => openBrowse({ shops: [id], sale: true, sort: S.set.taste !== false && tasteOf() ? 'taste' : 'pop' }) },
      dot(id),
      h('span', {}, h('b', {}, SHORT[id] || P(id).name), sub, best)
    );
  e.dataset.shop = id;
  e.fill = r => {
    e.full = true;
    sub.textContent =
      r.note || !r.items.length
        ? T('Gerade keine Angebote', 'No deals right now')
        : r.total
          ? N(r.total, 'Angebot', 'Angebote', 'deal', 'deals')
          : T('Angebote ansehen', 'View deals');
    const top = Math.max(0, ...r.items.map(i => i.cut || 0));
    best.hidden = !top;
    best.textContent = T(`bis −${top} %`, X`up to −${top}%`);
  };
  e.fail = () => {
    checkNet();
    if (e.full) return;
    sub.textContent = offline()
      ? T('Offline', 'Offline')
      : troubled(id)
        ? T('Störung beim Anbieter', 'Trouble at the provider')
        : T('Antwortet gerade nicht', 'Not responding');
  };
  return e;
};

function tasteOf() {
  const w = new Map(),
    now = Date.now() / 1000;
  for (const g of S.lib) {
    if (g.hidden || !g.facts?.t || !(g.minutes || g.rating || g.favorite)) continue;
    const v =
      Math.log2(1 + g.minutes / 60 + (g.favorite ? 5 : 0)) *
      (g.rating ? g.rating / 3 : 1) *
      (g.status === 'dropped' ? 0.25 : g.status === 'done' ? 1.2 : 1) *
      (g.last > now - 120 * 86400 ? 1.6 : 1);
    g.facts.t.forEach((t, i) => w.set(t, (w.get(t) || 0) + v * (1 - i * 0.06)));
  }
  if (w.size < 5) return null;
  const max = Math.max(...w.values());
  for (const [k, v] of w) w.set(k, v / max);
  return w;
}
const ALIAS = {
  rpg: 122,
  'role-playing': 122,
  turnbased: 1677,
  'turn-based': 1677,
  'story-rich': 1742,
  'hack-and-slash': 1646,
  shooter: 1774,
  fps: 1663,
  'open-world': 1695,
  strategy: 9,
  adventure: 21,
  action: 19,
  simulation: 599,
  puzzle: 1664,
  horror: 1667,
  'sci-fi': 3942,
  scifi: 3942,
  fantasy: 1684,
  exploration: 3834,
  platformer: 1625,
  racing: 699,
  sport: 701,
  sports: 701,
  management: 12472,
  managerial: 12472,
  'city-builder': 4328,
  survival: 1662,
  metroidvania: 1628,
  'point-and-click': 1698,
  pointandclick: 1698,
  building: 1643,
  sandbox: 3810,
  stealth: 1687,
  cyberpunk: 4115,
  roguelike: 1716,
  'tactical-rpg': 21725,
  jrpg: 4434,
  crpg: 4474,
  rts: 1676,
  funny: 4136,
};

function rankFor(w, l) {
  const byName = (S.tagIds ||= new Map(Object.entries(S.tags).map(([id, n]) => [n.toLowerCase(), +id])));
  const tags = i => (i.t?.length ? i.t : [...new Set((i.tn || []).map(([n, s]) => ALIAS[s] || byName.get(String(n).toLowerCase())).filter(Boolean))]),
    L = l.map(i => ({ i, t: tags(i) })),
    n = new Map();
  for (const x of L) for (const t of x.t) n.set(t, (n.get(t) || 0) + 1);
  const known = L.filter(x => x.t.length).length || 1;
  const out = L.map(({ i, t }, k) => {
    const p = t.map(t => [t, (w.get(t) || 0) * Math.log(1 + known / n.get(t))]).sort((a, b) => b[1] - a[1]),
      s = p.slice(0, 6).reduce((a, x) => a + x[1], 0) / Math.sqrt(Math.max(4, t.length));
    return {
      ...i,
      fit: t.length ? s + (i.cut || 0) / 1000 : -1 - k / 1000,
      fits: p
        .filter(x => x[1] > 0.25 && !BORING.has(x[0]) && S.tags[x[0]])
        .slice(0, 3)
        .map(x => S.tags[x[0]]),
    };
  });
  return out.sort((a, b) => b.fit - a.fit);
}

function detail(main, hit) {
  const page = h('div.page.lit', {}, h('h1.title', { style: sized(hit.title) }, hit.title), h('p.muted', {}, T('Lade …', 'Loading …')));
  main.replaceChildren(h('div.scroll.stagey', {}, page));
  light(imgs(hit));
  const back = async d => {
    const more = await api('heroes', { title: d.title, steam: String(d.steam || hit.steam || '') }).catch(() => []),
      l = [...new Set([...more.slice(0, 1), d.steam ? null : d.background, d.shots?.[0]?.full, ...more.slice(1), d.background])].map(safeImg).filter(Boolean);
    if (!l.length) return page.classList.remove('lit');
    if (!page.isConnected) return;
    const e = h('img', { alt: '', draggable: false });
    e.onerror = () => (l.length ? (e.src = fleeting(l.shift())) : page.classList.remove('lit'));
    e.onload = () => {
      if (!page.isConnected) return;
      if (e.naturalWidth < 800 && l.length) return e.onerror();
      e.classList.toggle('low', e.naturalWidth < 800);
      page.before(h('div.art.behind', {}, e));
    };
    e.src = fleeting(l.shift());
  };
  const offers = h('section.offers', {}, h('h2', {}, T('Preisvergleich', 'Compare prices')), h('p.muted', {}, T('Frage Shops ab …', 'Checking shops …')));
  api('store_detail', hit)
    .then(d => {
      if (!page.isConnected) return;
      back(d);
      const full = { ...hit, ...pickHit(d) },
        g = owned(d.title);
      if (hist[pos].arg === hit) light([d.image, hit.image, d.shots?.[0]?.full]);
      const wish = () => wishOf({ ...full, title: d.title }),
        key = () => wish()?.key || norm(d.title);
      const wbtn = h('button.btn', {
        onclick: once(async () => {
          if (wish()) return dropWish([key()], label);
          await addWish({ ...full, title: d.title }, label);
        }),
      });
      const fbtn = h('button.btn', { onclick: () => pickFolder([key()], label) });
      const label = () => {
        wbtn.textContent = wish() ? T('Von der Wunschliste entfernen', 'Remove from wishlist') : T('Auf die Wunschliste', 'Add to wishlist');
        fbtn.hidden = !wish();
        fbtn.replaceChildren(
          ico('folder'),
          foldersOf(key())
            .map(f => f.name)
            .join(', ') || whereTo()
        );
      };
      label();
      page.replaceChildren(
        h('h1.title', { style: sized(d.title) }, d.title),
        h(
          'div.top2',
          {},
          d.shots?.length || d.videos?.length ? media(d) : pic([d.image, hit.image], ph, { style: { width: '100%' } }),
          h(
            'div',
            {},
            pic([d.image, hit.image], () => '', { className: 'boxart' }),
            d.short ? h('p', {}, decode(d.short)) : '',
            withCrowd(gameFacts(d), d.steam || hit.steam),
            h(
              'div.tags',
              { style: { 'margin-bottom': '14px' } },
              (d.genres || []).map(x => h('span.tag', {}, x))
            ),
            h(
              'div.acts2',
              {},
              wbtn,
              fbtn,
              !g && !d.coming
                ? h('button.btn', { onclick: () => discDialog({ ...full, title: d.title }, again) }, ico('disc'), T('Hab ich auf Disc', 'I own it on disc'))
                : '',
              (hit.links || [])
                .filter(l => shown(SHOP_ID[l.shop]))
                .map(l => h('button.btn', { onclick: () => openUrl(l.url) }, dot(SHOP_ID[l.shop]), T(`Bei ${l.shop} ansehen`, X`View at ${l.shop}`)))
            )
          )
        ),
        g
          ? h(
              'div.note',
              {},
              h('b', {}, T('Du besitzt dieses Spiel schon', 'You already own this game')),
              h(
                'div',
                {},
                T('Vorhanden auf: ', 'Owned on: ') +
                  [
                    ...new Set(
                      g.entries.filter(e => !e.extra?.pass).map(e => (isDisc(e) ? `${P('disc').name} (${e.devices?.[0] || ''})` : P(e.platform).name))
                    ),
                  ].join(', ') +
                  '. ',
                h('button.link', { onclick: () => go('game', g.key) }, T('In der Bibliothek zeigen', 'Show in library'))
              )
            )
          : lentOf(d.title)
            ? h(
                'div.note',
                {},
                h('b', {}, T('In deiner Steam-Familie', 'In your Steam family')),
                h(
                  'div',
                  {},
                  T('Du kannst es ohne Kauf spielen, solange eine Kopie frei ist. ', 'You can play without buying while a copy is free. '),
                  h('button.link', { onclick: () => go('game', lentOf(d.title).key) }, T('In der Bibliothek zeigen', 'Show in library'))
                )
              )
            : passOf(d.title).length
              ? h(
                  'div.note',
                  {},
                  h('b', {}, T('Enthalten in ', 'Included with ') + passOf(d.title).join(T(' und ', ' and '))),
                  hasPass(d.title).length
                    ? h('div', {}, T('Das Abo hast du schon. Du kannst ohne Kauf spielen.', 'You already have it. You can play without buying.'))
                    : ''
                )
              : '',
        radarNote(d.steam || hit.steam, hit.demo_url),
        offers,
        h(
          'div.cols',
          { style: { padding: 0, 'margin-top': '10px' } },
          h(
            'div',
            {},
            h('h2.sect', { style: { 'margin-top': 0 } }, T('Über dieses Spiel', 'About this game')),
            d.html ? clean(d.html) : h('p.muted', {}, d.short ? '' : T('Keine Beschreibung verfügbar.', 'No description available.')),
            d.source ? h('p.muted', {}, T('Quelle: ', 'Source: ') + d.source) : ''
          ),
          h(
            'div.slab',
            {},
            pcBox(d, owned(d.title)?.installed),
            timesBox(d.title, owned(d.title)?.minutes, d.steam),
            d.features?.length
              ? h(
                  'div.box',
                  {},
                  h('h3', {}, T('Merkmale', 'Features')),
                  h(
                    'div.tags',
                    {},
                    d.features.map(x => h('span.tag', {}, x))
                  )
                )
              : '',
            d.req_min
              ? h('div.box', {}, h('h3', {}, T('Systemanforderungen', 'System requirements')), clean(d.req_min), d.req_rec ? clean(d.req_rec) : '')
              : '',
            d.languages ? h('div.box', {}, h('h3', {}, T('Sprachen', 'Languages')), clean(d.languages)) : ''
          )
        )
      );
      if (d.steam && d.developers?.length)
        page.querySelector('.acts2').after(
          h(
            'div.tags.follow',
            {},
            d.developers.slice(0, 2).map(n => followBtn(n))
          )
        );
      page.append(seriesSection(d.title, d.steam), similarSection(d.title, d.steam, true));
      return api('prices', full)
        .then(p => showOffers(offers, p, d))
        .catch(e => offers.replaceChildren(h('header', {}, h('h2', {}, T('Preisvergleich', 'Compare prices'))), h('p.err', {}, String(e))));
    })
    .catch(e => {
      checkNet();
      page.classList.remove('lit');
      page.querySelector(':scope > p.muted')?.remove();
      page.append(h('p.err', {}, String(e)));
    });
}

function showOffers(box, p, d) {
  const own = p.offers,
    head = h(
      'header',
      {},
      h('h2', {}, T('Preisvergleich', 'Compare prices')),
      p.low?.all != null
        ? h('span.muted', {}, T(`Niedrigster Preis seit ${day(p.low.since)}: `, X`Lowest since ${day(p.low.since)}: `) + money(p.low.all, p.low.currency))
        : ''
    );
  if (!p.offers.some(o => o.price != null) && d.coming)
    return box.replaceChildren(head, h('p.muted', {}, T('Das Spiel ist noch nicht erschienen.', 'Not released yet.')));
  if (!p.offers.length)
    return box.replaceChildren(
      head,
      h(
        'p.muted',
        {},
        T(
          'Keiner deiner Shops verkauft dieses Spiel gerade. Unter Einstellungen, Store und Preise kannst du auch nicht verbundene Shops einblenden.',
          'None of your shops sells this right now. You can include shops you have not connected under Settings, Store and prices.'
        )
      )
    );
  let sel =
    own.find(
      o =>
        S.set.shop &&
        (o.platform || SHOP_ID[o.shop]) === S.set.shop &&
        !o.side &&
        o.price != null &&
        worth(o.price, o.currency) <= worth(own[0].price, own[0].currency)
    ) ||
    own.find(o => o.price != null) ||
    own[0];
  const btn = h('button.btn.play', {
    onclick: guard(async () => {
      btn.disabled = true;
      try {
        const r = await api('buy', { url: sel.url, title: d.title, price: sel.price, currency: sel.currency });
        toast(
          r.in === 'client'
            ? T(`${r.name} öffnet die Spieleseite`, X`Opening the page in ${r.name}`)
            : T('Shopseite im Browser geöffnet', 'Shop page opened in your browser')
        );
      } finally {
        btn.disabled = false;
      }
    }),
  });
  const info = h('div.g');
  const upd = () => {
    btn.textContent =
      sel.price == null
        ? T(`Bei ${sel.shop} ansehen`, X`View at ${sel.shop}`)
        : sel.price === 0
          ? T(`Bei ${sel.shop} holen`, X`Get at ${sel.shop}`)
          : T(`Bei ${sel.shop} kaufen`, X`Buy at ${sel.shop}`);
    info.replaceChildren(
      price(sel),
      h(
        'div.muted',
        {},
        sel.client && S.set.open_in_client !== false
          ? T('Öffnet sich im installierten Client', 'Opens in the installed client')
          : T('Öffnet sich im Browser', 'Opens in your browser'),
        sel.voucher ? T(` · Gutschein: ${sel.voucher}`, X` · Voucher: ${sel.voucher}`) : ''
      )
    );
  };
  upd();
  const line = o =>
    h(
      'label.offer',
      {},
      h('input', {
        type: 'radio',
        name: 'shop',
        checked: o === sel,
        onchange: () => {
          sel = o;
          upd();
        },
      }),
      o.platform || SHOP_ID[o.shop] ? dot(o.platform || SHOP_ID[o.shop]) : h('i.dot', { style: { '--c': 'var(--muted)' } }),
      h('span', {}, DEALERS[SHOP_ID[o.shop]]?.[0] || o.shop, o.console ? [' ', dot(o.console)] : ''),
      h('span.muted', {}, o.drm?.length ? T('Aktivierung: ', 'Activates on: ') + o.drm.join(', ') : ''),
      h('span.near', {}, h('small.muted', {}, about(o.price, o.currency)), price(o))
    );
  box.replaceChildren(
    head,
    h('div.deal', {}, h('div', {}, own.map(line)), h('div.buy', {}, info, btn)),
    priceBox(p),
    p.notes?.length
      ? h(
          'p.muted.small',
          { title: p.notes.map(n => `${n.shop}: ${n.why}`).join('\n') },
          T('Preis gerade nicht abrufbar: ', 'Price not available right now: ') + p.notes.map(n => n.shop).join(', ') + '.'
        )
      : '',
    h('p.muted.small', {}, T('Es gilt der Preis im Shop.', 'The shop price applies.'))
  );
}

function priceBox(p) {
  const l = p.history || [],
    best = p.offers.find(o => o.price != null && !o.side);
  if (!best) return '';
  const tips = {
    buy: [
      T('Jetzt ist ein guter Moment', 'Good time to buy'),
      T('Der Preis liegt am oder nahe am bisherigen Tiefstpreis.', 'The price is at or near its all-time low.'),
    ],
    good: [
      T('Guter Rabatt', 'Good discount'),
      T('Mindestens die Hälfte gespart. Ein früherer Tiefstpreis ist nicht bekannt.', 'At least half off. No earlier low is known.'),
    ],
    wait: [T('Warten lohnt sich', 'Worth waiting'), T('Das Spiel war schon deutlich günstiger.', 'The game has been much cheaper before.')],
    none: [
      T('Noch kein Urteil', 'No verdict yet'),
      T(
        'Dafür fehlen Vergleichspreise. Mit jedem Besuch und auf der Wunschliste sammelt Leikora mehr.',
        'There are no prices to compare with yet. Leikora collects more with every visit and from your wishlist.'
      ),
    ],
  };
  const [t, s] = tips[p.advice] || tips.none;
  let svg = '';
  if (l.length > 1) {
    const N = 'http://www.w3.org/2000/svg',
      el = (n, a) => {
        const e = document.createElementNS(N, n);
        for (const k in a) e.setAttribute(k, a[k]);
        return e;
      },
      W = 520,
      H = 120,
      t0 = l[0][0],
      t1 = Math.max(now(), l.at(-1)[0]),
      hi = Math.max(...l.map(x => x[1])) * 1.08,
      lo = Math.min(...l.map(x => x[1])) * 0.85,
      X = a => 6 + ((a - t0) / Math.max(1, t1 - t0)) * (W - 12),
      Y = a => H - 8 - ((a - lo) / Math.max(0.01, hi - lo)) * (H - 24),
      low = l.reduce((a, x) => (x[1] < a[1] ? x : a));
    let path = `M${X(t0)} ${Y(l[0][1])}`;
    for (const x of l.slice(1)) path += `H${X(x[0])}V${Y(x[1])}`;
    path += `H${X(t1)}`;
    svg = el('svg', { viewBox: `0 0 ${W} ${H}`, class: 'hist', role: 'img', 'aria-label': T('Preisverlauf', 'Price history') });
    svg.append(el('path', { d: path }), el('circle', { cx: X(low[0]), cy: Y(low[1]), r: 5 }));
    for (const [i, x] of l.entries()) {
      const z = el('rect', {
        x: X(x[0]) - 4,
        y: 0,
        width: Math.max(8, (l[i + 1] ? X(l[i + 1][0]) : X(t1)) - X(x[0])),
        height: H,
        'data-tip': `${day(x[0])}: ${money(x[1], best.currency)}${x[2] ? T(' bei ', ' at ') + x[2] : ''}`,
      });
      svg.append(z);
    }
    svg = h(
      'figure',
      {},
      svg,
      h(
        'figcaption.muted',
        {},
        h('span', {}, day(t0)),
        h('span', {}, T('Tiefster: ', 'Lowest: ') + money(low[1], best.currency)),
        h('span', {}, T('Heute', 'Today'))
      )
    );
  }
  return h(
    'div.advice',
    { class: p.advice === 'buy' ? 'now' : '' },
    h('div', {}, h('h3', {}, t), h('p.muted', {}, s, saleHint(p.advice) ? ' ' + saleHint(p.advice) : '')),
    svg
  );
}

const until = t => {
  const soon = t - now() < 172800;
  return new Date(t * 1000).toLocaleString(
    loc(),
    soon ? { weekday: 'long', hour: '2-digit', minute: '2-digit' } : { day: 'numeric', month: 'short', year: 'numeric' }
  );
};
function giftRow(l) {
  const big = g => g.platform && g.platform !== 'itch',
    open = g => (g.platform === 'epic' ? !owned(g.title)?.entries.some(e => e.platform === 'epic' && !e.extra?.pass) : !mine({ title: g.title }));
  const show = g =>
    h(
      'button.tile',
      { onclick: guard(() => (g.epic ? go('detail', pickHit(g)) : openUrl(g.url))) },
      pic([g.image], ph),
      h(
        'div.b',
        {},
        h('b', {}, g.title),
        ownLine(g.title),
        h(
          'div.from',
          {},
          g.platform ? dot(g.platform) : '',
          h('span.muted', {}, g.ends ? T('Bis ', 'Until ') + until(g.ends) : T('Solange der Vorrat reicht', 'While stocks last'))
        )
      )
    );
  const all = l.filter(g => big(g) && open(g)).map(show),
    rest = l.filter(g => !big(g) && open(g));
  if (!all.length && !rest.length) return null;
  const tiles = h('div.tiles', {}, all.length ? all.slice(0, 16) : rest.splice(0, 8).map(show)),
    more = rest.length
      ? h(
          'button.btn',
          {
            onclick: () => {
              more.remove();
              tiles.append(...rest.map(show));
            },
          },
          T(`${rest.length} kleinere zeigen`, X`Show ${rest.length} smaller ones`)
        )
      : '';
  return h(
    'div',
    {},
    h(
      'div.sect',
      {},
      h(
        'h2',
        {},
        T('Gerade geschenkt', 'Free to keep right now'),
        l.some(g => !g.epic)
          ? h(
              'button.link.credit',
              { onclick: () => openUrl('https://www.gamerpower.com') },
              T('mit Funden von GamerPower.com', 'with finds from GamerPower.com')
            )
          : ''
      ),
      more
    ),
    tiles
  );
}

let dealsOf = '';

function jumpBar(sc, bar, list) {
  const full = e => !e.hidden && e.getClientRects().length && e.firstElementChild,
    line = () => bar.getBoundingClientRect().bottom + 24;
  let sig = '',
    held = 0;
  const mark = i => {
    [...bar.children].forEach((b, n) => {
      b.classList.toggle('on', n === i);
      b.toggleAttribute('aria-current', n === i);
    });
    const b = bar.children[i];
    if (b) {
      const [x, y] = [b.getBoundingClientRect(), bar.getBoundingClientRect()];
      bar.scrollLeft += x.left + x.width / 2 - y.left - y.width / 2;
    }
  };
  const look = () => {
    if (held > performance.now()) return;
    const l = list.filter(x => full(x[1]));
    let at = -1;
    l.forEach((x, i) => x[1].getBoundingClientRect().top <= line() && (at = i));
    if (at >= 0 && sc.scrollTop + sc.clientHeight >= sc.scrollHeight - 4) at = l.length - 1;
    mark(at);
  };
  const draw = () => {
    const l = list.filter(x => full(x[1])),
      now_ = l.map(x => x[0]).join('|');
    if (now_ === sig) return;
    sig = now_;
    bar.replaceChildren(
      ...l.map(([t, e], i) =>
        h(
          'button',
          {
            onclick: () => {
              held = performance.now() + 900;
              mark(i);
              sc.scrollTo({
                top: sc.scrollTop + e.getBoundingClientRect().top - line() + 14,
                behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
              });
            },
          },
          t
        )
      )
    );
    look();
  };
  const o = new ResizeObserver(draw);
  o.observe(bar.parentElement);
  sc.addEventListener('scroll', look, { passive: true });
  stop.push(() => o.disconnect());
}

const shownBefore = () => {
  try {
    return JSON.parse(localStorage.featured || '[]');
  } catch {
    return [];
  }
};

function store(main, _, top) {
  const page = h('div.page', {}, h('p.muted', {}, T('Lade Store …', 'Loading store …'))),
    sc = h('div.scroll', {}, page);
  main.replaceChildren(sc);
  const shops = catalog();
  if (!shops.includes(dealsOf)) dealsOf = '';
  const you = S.set.taste !== false && tasteOf(),
    front = h('div.front'),
    box = h('div'),
    pager = h('div.pager');
  let feat = [],
    n = 0;
  const { quiet, swap } = steady(sc),
    cards = Object.fromEntries(shops.map(id => [id, shopCard(id)]));
  let soft = false;
  const here = hist[pos],
    up = new Set(),
    rows = [],
    began = performance.now();
  const paint_ = follow(sc);
  const show = i => {
    here.n = n = i;
    const f = feat[i];
    paint_(f, feat[(i + 1) % feat.length]);
    box.replaceChildren(
      h(
        'button.feature',
        { onclick: () => go('detail', pickHit(f)) },
        shot(f, f.large),
        shopDots(f),
        h(
          'div',
          {},
          h('h2', { style: sized(f.title) }, f.title),
          f.fits?.length ? h('span.own', {}, T('Passt zu dir: ', 'Your taste: ') + f.fits.join(', ')) : ownLine(f.title),
          price(f)
        )
      )
    );
    pager.replaceChildren(...feat.map((x, j) => h('button', { class: j === i ? 'on' : '', onclick: () => show(j) }, shot(x), h('span', {}, x.title))));
  };
  const setFeat = l => {
    feat = l;
    front.hidden = !feat.length;
    if (!feat.length) return;
    up.clear();
    feat.forEach(f => up.add(norm(f.title)));
    front.classList.toggle('solo', feat.length < 2);
    front.replaceChildren(...[box, feat.length > 1 && pager].filter(Boolean));
    show(feat[here.n] ? here.n : 0);
    rows.forEach(r => r.again());
  };
  const pickFeat = v => {
    if (here.feat) return setFeat(here.feat);
    const last = shownBefore(),
      age = i => last.lastIndexOf(norm(i.title)),
      pretty = v.filter(i => i.large || i.steam || i.image),
      best = (you ? pretty.filter(i => i.fits?.length) : pretty).slice(0, 60),
      from = best.length > 11 ? best : pretty.slice(0, 60),
      l = from
        .map(i => [i, age(i), Math.random()])
        .sort((a, b) => a[1] - b[1] || a[2] - b[2])
        .map(x => x[0]),
      out = [];
    const fresh_ = l.filter(i => age(i) < 0);
    for (const [src, most] of [
      [fresh_, 2],
      [fresh_, 9],
      [l, 9],
    ])
      for (const i of src) if (out.length < 6 && !out.includes(i) && out.filter(o => o.on[0].p === i.on[0].p).length < most) out.push(i);
    here.feat = out;
    try {
      localStorage.featured = JSON.stringify([...last.filter(k => !out.some(i => norm(i.title) === k)), ...out.map(i => norm(i.title))].slice(-54));
    } catch {}
    setFeat(out);
  };
  const t = setInterval(() => {
    if (feat.length > 1 && !front.matches(':hover') && !front.contains(document.activeElement)) show((n + 1) % feat.length);
  }, 7000);
  stop.push(() => clearInterval(t));
  const row = (title, filter, label, extra) => {
    const tiles = h('div.tiles'),
      note = h('small.muted'),
      sec = h(
        'section',
        { hidden: true },
        h('div.sect', {}, h('h2', {}, title, note), extra || '', h('button.btn', { onclick: () => openBrowse(filter()) }, label)),
        tiles
      );
    let now_ = null;
    const r = {
      sec,
      note,
      tiles,
      put: (l, max) => {
        now_ = [l, max];
        const free = l.filter(i => !up.has(norm(i.title)));
        if (soft) return swap(sec, tiles, free.slice(0, max));
        sec.hidden = !free.length;
        tiles.replaceChildren(...free.slice(0, max).map(tile));
      },
      again: () => now_ && r.put(...now_),
      clear: (...k) => {
        now_ = null;
        tiles.replaceChildren(...k);
      },
    };
    rows.push(r);
    return r;
  };
  const all = T('Alle anzeigen', 'Show all'),
    pick = h(
      'select',
      { 'aria-label': T('Angebote nach Launcher filtern', 'Filter deals by launcher'), onchange: e => dealsFrom(e.target.value) },
      h('option', { value: '' }, T('Alle Launcher', 'All launchers')),
      shops.map(id => h('option', { value: id, selected: id === dealsOf }, P(id).name))
    ),
    dealsFilter = () => ({ sale: true, sort: you ? 'taste' : 'pop', shops: dealsOf ? [dealsOf] : null }),
    deals = row(T('Angebote', 'Deals'), dealsFilter, T('Alle Angebote', 'All deals'), shops.length > 1 && pick),
    demos = row(T('Neue Demos', 'New demos'), () => ({ demo: true, sort: 'new' }), T('Alle Demos', 'All demos')),
    topRow = row(T('Beliebt', 'Popular'), () => ({ sort: 'pop' }), all),
    fresh = row(T('Neu erschienen', 'New releases'), () => ({ sort: 'new' }), all),
    gemPick = h('div'),
    gems = row(
      T('Geheimtipps', 'Hidden gems'),
      () => ({ gem: true, shops: ['steam'], max: gemOf && gemOf < 4 ? gemTiers()[gemOf][3] : 0 }),
      T('Alle Geheimtipps', 'All hidden gems'),
      gemPick
    ),
    jumps = h('nav.jumps', { 'aria-label': T('Zu einem Abschnitt springen', 'Jump to a section') });
  gems.sec.classList.add('gems');
  let gemList = [];
  const drawGems = () => {
    const [, , lo, hi] = gemTiers()[gemOf],
      l = gemList.filter(i => {
        const p = worth(i.price, i.currency) ?? i.price;
        return gemOf ? p > lo && p <= hi : true;
      });
    if (l.length || !gemList.length) return gems.put(gemsToday(l), 12);
    gems.sec.hidden = false;
    gems.clear(
      h('p.muted', {}, T('In dieser Preisklasse gibt es gerade keinen Geheimtipp für dich.', 'There is no hidden gem for you in this price range right now.'))
    );
  };
  const cal = h('section'),
    gifts = h('section'),
    talks = showsFront(),
    wait = h('p.loading', { role: 'status' }, T('Suche Angebote in deinen Shops …', 'Looking for deals in your shops …'));
  const hint =
    !S.plats.some(p => p.login && p.connected) &&
    h(
      'p.note',
      {},
      T('Noch ist kein Konto verbunden, deshalb siehst du alle Shops. ', 'No account is connected yet, so you see every shop. '),
      h('button.link', { onclick: () => go('settings', 'platforms') }, T('Konten verbinden', 'Connect accounts'))
    );
  const more = h(
    'div.more.big',
    {},
    h('button.btn.pri', { onclick: () => openBrowse({}) }, T('Mehr Spiele', 'More games')),
    h('span.muted', {}, T('Alle Shops durchsuchen und filtern', 'Browse and filter every shop'))
  );
  page.replaceChildren(
    h(
      'div.head.shead',
      {},
      h('div', {}, h('h1', {}, 'Store'), saleLine() || h('p.sale', {}, T('Alle deine Shops auf einen Blick', 'All your shops at a glance'))),
      h(
        'div.tags',
        {},
        h('button.btn', { onclick: () => go('bundle') }, ico('gift'), T('Bundle prüfen', 'Check a bundle')),
        h('button.btn', { onclick: () => go('shows') }, ico('cal'), T('Konferenzen', 'Showcases')),
        h('button.btn', { onclick: () => go('studios') }, ico('users'), T('Studios', 'Studios')),
        h('button.btn', { onclick: () => go('cinema') }, ico('film'), T('Trailer-Kino', 'Trailer cinema')),
        h('button.btn', { onclick: openLaunchers }, ico('swap'), T('Original-Stores', 'Original stores'))
      )
    ),
    jumps,
    shops.length ? h('nav.shopcards', { 'aria-label': T('Angebote nach Shop', 'Deals by shop') }, Object.values(cards)) : '',
    hint || '',
    front,
    wait,
    gifts,
    deals.sec,
    gems.sec,
    demos.sec,
    more,
    cal,
    talks,
    topRow.sec,
    fresh.sec
  );
  front.hidden = true;
  jumpBar(sc, jumps, [
    [T('Geschenkt', 'Free'), gifts],
    [T('Angebote', 'Deals'), deals.sec],
    [T('Geheimtipps', 'Hidden gems'), gems.sec],
    [T('Demos', 'Demos'), demos.sec],
    [T('Kalender', 'Calendar'), cal],
    [T('Konferenzen', 'Showcases'), talks],
    [T('Beliebt', 'Popular'), topRow.sec],
    [T('Neu', 'New'), fresh.sec],
  ]);
  const free = l => (l || []).filter(i => !mine(i)),
    byHand = f => {
      const was = soft;
      soft = false;
      f();
      soft = was;
    };
  const drawn = {};
  const block = (id, box, v, draw) => {
    const sig = JSON.stringify(v);
    if (drawn[id] === sig) return;
    const f = () => {
      drawn[id] = sig;
      draw(v);
    };
    soft ? quiet(box, f) : f();
  };
  const gift = l =>
    block(
      'gifts',
      gifts,
      (l || []).filter(g => (!g.platform || shown(g.platform)) && !(g.ends < now())),
      v => gifts.replaceChildren(...[giftRow(v)].filter(Boolean))
    );
  S.gift = () => api('freebies').then(gift, () => {});
  stop.push(() => (S.gift = null));
  const got = {};
  let mixed = [],
    turn = 0,
    left = shops.length;
  const putDeals = v => {
    deals.note.textContent = you && v[0]?.fits?.length ? T('nach deinem Geschmack', 'picked for you') : '';
    deals.put(v, 20);
  };
  async function dealsFrom(id) {
    const me = ++turn;
    dealsOf = id;
    if (!id) return byHand(() => putDeals(mixed));
    deals.sec.hidden = false;
    deals.note.textContent = '';
    deals.clear(h('p.loading', { role: 'status' }, T('Lade Angebote neu …', 'Reloading deals …')));
    const run = catalogRun(dealsFilter());
    for (let i = 0; i < 4 && !run.end && run.list.filter(x => !up.has(norm(x.title))).length < 20; i++) {
      await run.next(40);
      if (me !== turn) return;
    }
    if (run.list.length) return byHand(() => putDeals(you ? [...run.list].sort((a, b) => (b.fits?.length || 0) - (a.fits?.length || 0)) : run.list));
    deals.clear(
      h(
        'p.muted',
        {},
        run.src.some(s => s.err)
          ? T(`${P(id).name} antwortet gerade nicht. Versuche es gleich noch einmal.`, X`${P(id).name} is not responding right now. Try again in a moment.`)
          : T(`${P(id).name} hat gerade keine Angebote, die du noch nicht besitzt.`, X`${P(id).name} has no deals right now that you do not already own.`)
      )
    );
  }
  const renew = v => {
    const by = new Map(v.map(i => [norm(i.title), i])),
      fresh_ = i => by.get(norm(i.title));
    feat = here.feat = feat.map(i => fresh_(i) || i);
    if (feat.length && feat.every(fresh_)) return;
    quiet(front, () => {
      here.feat = null;
      pickFeat(v);
    });
  };
  const mix = done => {
    const l = joined(weave(shops.map(s => got[s] || []))).filter(i => !mine(i)),
      v = you ? spread(rankFor(you, l)) : l;
    if (!v.length && !done) return;
    if (!dealsOf) putDeals(v);
    mixed = v;
    if (done && !v.length) light();
    if (soft) return v.length && renew(v);
    if (!feat.length && v.length && (done || here.feat || performance.now() - began > 2500)) pickFeat(v);
  };
  let soon;
  stop.push(() => clearTimeout(soon));
  const rowsOf = d => {
    const tops = Promise.all([d.home.catch(() => null), ...Object.values(d.top).map(p => p.catch(() => []))]),
      news = Promise.all([d.home.catch(() => null), ...Object.values(d.fresh).map(p => p.catch(() => []))]),
      put = (r, id, [home, ...ls]) => {
        const l = joined(weave([free(home?.rows.find(x => x.id === id)?.items).map(i => ({ ...i, p: 'steam' })), ...ls.map(free)]));
        if (l.length || !soft) r.put(l, 12);
      };
    return [tops.then(l => put(topRow, 'top', l)), news.then(l => put(fresh, 'new', l))];
  };
  const fill = d => {
    const gone = () => !sc.isConnected;
    const jobs = [
      ...shops.map(s =>
        d.cards[s].then(
          r => r && !gone() && (cards[s].full ? quiet(cards[s], () => cards[s].fill(r)) : cards[s].fill(r)),
          () => gone() || cards[s].fail()
        )
      ),
      d.gems.then(l => {
        if (!l?.length || gone()) return;
        gemList = free(l).map(i => ({ ...i, p: 'steam', gem: true }));
        gems.note.textContent = T('selten gekauft, fast nur gelobt', 'rarely bought, almost only praised');
        if (!gemPick.firstChild)
          gemPick.replaceChildren(
            segment(
              gemTiers().map(t => t.slice(0, 2)),
              gemOf,
              v => {
                gemOf = v;
                byHand(drawGems);
              }
            )
          );
        drawGems();
      }),
      d.gifts.then(l => l && !gone() && gift(l)),
      d.calendar.then(l => l && !gone() && block('cal', cal, l, v => calendar(cal, v))),
      d.demos.then(({ list }) => {
        if (!list.length || gone()) return;
        const l = you ? spread(rankFor(you, list)) : list;
        demos.note.textContent = you && l[0].fits?.length ? T('nach deinem Geschmack', 'picked for you') : '';
        demos.put(l, 20);
      }),
      ...rowsOf(d),
    ];
    const pools = shops.map(s =>
      d.pools[s].then(
        l => {
          if (l?.length || !got[s]) got[s] = free(l).map(i => ({ ...i, p: s }));
        },
        () => {}
      )
    );
    return { pools, done: Promise.allSettled([...jobs, ...pools]) };
  };
  const refresh = async () => {
    if (frontRest() || offline()) return;
    const { pools } = fill(frontNew());
    await Promise.all(pools);
    if (sc.isConnected) mix(true);
  };
  const again_ = setInterval(refresh, 300000);
  stop.push(() => clearInterval(again_));
  (async () => {
    if (!shops.length) return;
    wait.hidden = true;
    const old = fill(frontData(older));
    await Promise.all(old.pools);
    const warm = sc.isConnected && Object.values(got).some(l => l.length);
    if (warm) {
      wait.remove();
      left = 0;
      mix(true);
    }
    await old.done;
    if (!sc.isConnected) return;
    if (warm) {
      soft = true;
      return refresh();
    }
    wait.hidden = false;
    fill(frontNew()).pools.forEach(p =>
      p.then(() => {
        if (!sc.isConnected) return;
        clearTimeout(soon);
        if (--left) return void (soon = setTimeout(() => mix(false), 400));
        wait.remove();
        mix(true);
        soft = true;
        if (!offline() && !Object.values(got).some(l => l.length))
          deals.sec.before(
            h(
              'p.muted',
              {},
              T(
                'Gerade liefert keiner deiner Shops Angebote. Versuche es in ein paar Minuten noch einmal.',
                'None of your shops returned deals. Try again in a few minutes.'
              )
            )
          );
      })
    );
  })();
  if (dealsOf) dealsFrom(dealsOf);
  if (!shops.length) {
    light();
    wait.remove();
    page.append(
      h(
        'p.muted',
        {},
        T(
          'Für deine verbundenen Shops gibt es keine Angebotslisten. Die Suche und der Preisvergleich funktionieren trotzdem.',
          'Your connected shops have no deal lists. Search and price comparison still work.'
        )
      )
    );
  }
  if (top) {
    const go_ = () => {
      sc.scrollTop = top;
    };
    const o = new ResizeObserver(() => {
      if (sc.scrollHeight >= top + sc.clientHeight) {
        go_();
        o.disconnect();
      }
    });
    o.observe(page);
    const end = () => o.disconnect();
    sc.addEventListener('wheel', end, { once: true });
    stop.push(end);
  }
}

function spread(l) {
  const r = [...l],
    o = [];
  while (r.length) {
    const last = o.slice(-3).map(i => i.on[0].p),
      same = last.length === 3 && last.every(p => p === last[0]);
    let k = same ? r.slice(0, 40).findIndex(i => i.on[0].p !== last[0]) : 0;
    o.push(r.splice(k < 0 ? 0 : k, 1)[0]);
  }
  return o;
}
const SALES = [
  ['Steam Winter Sale', '2026-12-17', '2027-01-04'],
  ['Steam Spring Sale', '2027-03-18', '2027-03-25'],
  ['Steam Summer Sale', '2027-06-24', '2027-07-08'],
].map(([n, a, b]) => ({ n, a: Date.parse(a + 'T18:00Z'), b: Date.parse(b + 'T18:00Z') }));
const ourSales = () => (shown('steam') ? SALES : []);
const saleNow = () => ourSales().find(s => s.a <= Date.now() && s.b > Date.now()),
  saleNext = () => ourSales().find(s => s.a > Date.now()),
  dm = t => new Date(t).toLocaleDateString(loc(), { day: 'numeric', month: 'long' }),
  inDays = t => {
    const n = Math.round((new Date(t).setHours(0, 0, 0, 0) - new Date().setHours(0, 0, 0, 0)) / 864e5);
    return n < 1 ? T('heute', 'today') : n < 2 ? T('morgen', 'tomorrow') : T(`in ${n} Tagen`, X`in ${n} days`);
  };
const saleLine = () => {
  const s = saleNow(),
    n = saleNext();
  return s
    ? h('p.sale', {}, h('b', {}, s.n), T(` läuft noch bis ${dm(s.b)}`, X` runs until ${dm(s.b)}`))
    : n && n.a - Date.now() < 45 * 864e5
      ? h('p.sale', {}, h('b', {}, n.n), T(` beginnt ${inDays(n.a)}, am ${dm(n.a)}`, X` starts ${inDays(n.a)}, on ${dm(n.a)}`))
      : '';
};
const saleHint = advice => {
  const s = saleNow(),
    n = saleNext();
  return s
    ? T(`Der ${s.n} läuft noch bis ${dm(s.b)}.`, X`The ${s.n} runs until ${dm(s.b)}.`)
    : n && advice !== 'buy' && n.a - Date.now() < 100 * 864e5
      ? T(`Der ${n.n} beginnt ${inDays(n.a)}. Dann sinken viele Preise.`, X`The ${n.n} starts ${inDays(n.a)}. Many prices drop then.`)
      : '';
};
const saleIn = (y, m) =>
  ourSales()
    .filter(s => {
      const a = new Date(s.a),
        b = new Date(s.b),
        k = y * 12 + m;
      return a.getFullYear() * 12 + a.getMonth() <= k && b.getFullYear() * 12 + b.getMonth() >= k && s.b > Date.now();
    })
    .map(s => T(`${s.n}: ${dm(s.a)} bis ${dm(s.b)}`, X`${s.n}: ${dm(s.a)} to ${dm(s.b)}`))
    .join(', ');

function rarity() {
  const n = new Map();
  let c = 0;
  for (const g of S.lib)
    if (g.facts?.t) {
      c++;
      for (const t of g.facts.t) n.set(t, (n.get(t) || 0) + 1);
    }
  return t => (BORING.has(t) ? 0 : Math.log(1 + (c + 1) / ((n.get(t) || 0) + 1)));
}

function alike(a, b, w) {
  const v = l => {
      const m = new Map();
      l.forEach((t, i) => m.set(t, w(t) * (1 - i * 0.06)));
      return m;
    },
    x = v(a),
    y = v(b),
    len = m => Math.sqrt([...m.values()].reduce((s, k) => s + k * k, 0)) || 1;
  let dot_ = 0;
  for (const [t, k] of x) if (y.has(t)) dot_ += k * y.get(t);
  return dot_ / len(x) / len(y);
}

function similarSection(title, steam, inStore) {
  const s = h('section.gsec', { hidden: true }),
    me = owned(title);
  (async () => {
    let t = me?.facts?.t;
    if (!t?.length && steam) t = (await api('store_tags', { ids: [String(steam)] }))[steam];
    if (!t?.length) return;
    const w = rarity(),
      key = norm(title);
    const lib = S.lib
        .filter(g => g.key !== key && !g.hidden && !lent(g) && g.facts?.t)
        .map(g => ({ g, v: alike(t, g.facts.t, w) }))
        .filter(x => x.v > 0.3)
        .sort((a, b) => b.v - a.v)
        .slice(0, 6),
      A = lib.length
        ? h(
            'div',
            {},
            h('h2.sect', {}, T('Ähnlich, und du hast es schon', 'Similar, and already yours')),
            h(
              'div.grid',
              {},
              lib.map(x => card(x.g))
            )
          )
        : '',
      B = h('div');
    s.hidden = !lib.length;
    s.append(...(inStore ? [B, A] : [A, B]));
    const key3 = t
        .map((x, i) => [x, w(x) * (1 - i * 0.05)])
        .filter(x => x[1])
        .sort((a, b) => b[1] - a[1])
        .slice(0, 3)
        .map(x => x[0]),
      l = (await api('similar', { tags: key3, not: String(steam || '') }))
        .filter(i => !mine(i) && norm(i.title) !== key)
        .map(i => ({ i, v: alike(t, i.t || [], w) }))
        .sort((a, b) => b.v - a.v)
        .slice(0, 8);
    if (l.length) {
      s.hidden = false;
      B.append(
        h('h2.sect', {}, T('Ähnlich im Store', 'Similar in the store')),
        h(
          'div.tiles',
          {},
          l.map(x => tile(x.i))
        )
      );
    }
  })().catch(() => {});
  return s;
}
