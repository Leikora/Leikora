const SYNC = ['steam', 'epic', 'gog', 'xbox', 'playstation', 'nintendo'];
const syncShops = () => (S.set.wish_sync === false ? [] : SYNC.filter(id => P(id).connected));
const wishOf = i => S.wish.find(w => (w.steam && i.steam && String(w.steam) === String(i.steam)) || w.key === norm(i.title));
const wishRow = key => S.wish.find(w => w.key === key);
const shopNames = l => new Intl.ListFormat(loc(), { type: 'conjunction' }).format(l.map(id => SHORT[id] || P(id).name));

async function pushWish(jobs) {
  jobs = jobs.filter(j => j.keys.length);
  if (!jobs.length) return true;
  const many = jobs.reduce((n, j) => n + j.keys.length, 0) > 3;
  if (jobs.some(j => j.shop === 'nintendo' && j.on))
    toast(T('Frage bei Nintendo an, das dauert ein paar Sekunden …', 'Asking Nintendo, this takes a few seconds …'));
  else if (many) toast(T('Übertrage in deine Konten, das dauert einen Moment …', 'Updating your accounts, this takes a moment …'));
  const res = (
    await Promise.all(
      jobs.map(j =>
        api('wish_push', j).then(
          l => l.map(r => ({ ...r, on: j.on })),
          e => [{ shop: j.shop, on: j.on, ok: false, title: '', why: String(e?.message || e) }]
        )
      )
    )
  ).flat();
  await loadWish();
  const ok = on => [...new Set(res.filter(r => r.ok && r.on === on).map(r => r.shop))],
    [added, gone] = [ok(true), ok(false)],
    bad = res.filter(r => !r.ok);
  if (added.length) toast(T(`Auch auf der Wunschliste bei ${shopNames(added)}`, X`Also on your wishlist at ${shopNames(added)}`));
  if (gone.length) toast(T(`Von der Wunschliste bei ${shopNames(gone)} entfernt`, X`Removed from your wishlist at ${shopNames(gone)}`));
  if (bad.length) failedWishes(bad);
  return !bad.length;
}

function failedWishes(bad) {
  const d = dialog(
    T('Das hat nicht überall geklappt', 'Some shops did not take it'),
    h(
      'div.failed',
      {},
      h(
        'p.muted',
        {},
        T('In Leikora ist alles gespeichert.', 'Everything is saved in Leikora.'),
        bad.some(r => r.url) ? T(' Im Shop kannst du es selbst nachholen.', ' You can do it yourself in the shop.') : ''
      ),
      bad
        .slice(0, 40)
        .map(r =>
          h(
            'div',
            {},
            dot(r.shop),
            h('span', {}, h('b', {}, r.title || P(r.shop).name), h('small.muted', {}, r.why)),
            r.url && h('button.btn', { onclick: () => api('buy', { url: r.url }).catch(() => openUrl(r.url)) }, T('Im Shop öffnen', 'Open in shop'))
          )
        )
    ),
    [[T('Schließen', 'Close')]]
  );
  d.classList.add('wide');
}

function dropWish(keys, done, ask) {
  const at = syncShops().filter(s => keys.some(k => wishRow(k)?.from?.includes(s))),
    n = keys.length,
    what = n === 1 ? `„${wishRow(keys[0])?.title || ''}“` : games_(n);
  const drop = async shops => {
    if (shops.length) await pushWish(shops.map(shop => ({ shop, on: false, keys: keys.filter(k => wishRow(k)?.from?.includes(shop)) })));
    for (const key of keys) await api('wish_del', { key });
    await loadWish();
    done();
  };
  if (!at.length && !ask) return drop([]);
  dialog(
    T(`${what} von der Wunschliste entfernen?`, X`Remove ${what} from the wishlist?`),
    h(
      'p.muted',
      {},
      at.length
        ? T(`Steht auch auf deiner Wunschliste bei ${shopNames(at)}.`, X`Also on your wishlist at ${shopNames(at)}.`)
        : S.plats.some(p => SYNC.includes(p.id) && p.connected)
          ? T('Auf den Wunschlisten deiner Konten ändert sich nichts.', 'Nothing changes on the wishlists of your accounts.')
          : T('Auch die Ordner merken sich diese Spiele dann nicht mehr.', 'Your folders will forget these games too.')
    ),
    at.length
      ? [
          [T('Abbrechen', 'Cancel')],
          [T('Nur in Leikora', 'Only in Leikora'), () => void guard(drop)([])],
          [T('Überall entfernen', 'Remove everywhere'), () => void guard(drop)(at), 'pri'],
        ]
      : [[T('Abbrechen', 'Cancel')], [T('Entfernen', 'Remove'), () => void guard(drop)([]), 'pri']]
  );
}

function shopTicks(keys, added, rows) {
  const last = S.set.wish_to || [];
  const l = syncShops().map(id => {
    const n = keys.filter(k => wishRow(k)?.from?.includes(id)).length,
      all = n === keys.length;
    return { id, shop: id, name: P(id).name, on: all || (!!added && last.includes(id)), some: n > 0 && !all, was: n };
  });
  const box = h('div.pick.checks');
  let ready = Promise.resolve();
  const draw = () => box.replaceChildren(...rows(l));
  draw();
  const hit = added || (keys.length === 1 && wishRow(keys[0]));
  if (l.length && hit) {
    for (const x of l) x.note = x.was ? '' : T('Suche das Spiel …', 'Looking for the game …');
    draw();
    ready = api('wish_find', hit)
      .catch(() => ({}))
      .then(f => {
        for (const x of l) {
          const has = f[x.id]?.has;
          x.note = has === false && !x.was ? T('Gibt es hier nicht', 'Not available here') : '';
          if (x.note) Object.assign(x, { on: false, off: true });
        }
        draw();
      });
  }
  const jobs = () =>
    l
      .filter(x => !x.some && !x.off)
      .map(x => ({ shop: x.id, on: x.on, keys: keys.filter(k => !!wishRow(k)?.from?.includes(x.id) !== x.on) }))
      .filter(j => j.keys.length);
  const keep = () => added && save({ wish_to: [...last.filter(id => !l.some(x => x.id === id && !x.off)), ...l.filter(x => x.on).map(x => x.id)] });
  return { box, jobs, keep, ready, any: l.length > 0, busy: l.length > 0 && !!hit };
}
