const famOf = e => (Array.isArray(e.extra?.family) ? e.extra.family : null);
const lent = g => g.entries.every(famOf);
const kept = g => !g.hidden && (!lent(g) || g.minutes > 0);
const lentOf = title =>
  inLib()
    .by.get(norm(title))
    ?.find(g => g.entries.some(famOf));
const famText = l =>
  l.length
    ? T(`Aus der Steam-Familie, von ${l.join(', ')}`, X`From your Steam family, shared by ${l.join(', ')}`)
    : T('Aus der Steam-Familie', 'From your Steam family');
const famLine = title => {
  const g = lentOf(title);
  return g ? h('span.own', {}, T('In deiner Steam-Familie', 'In your Steam family')) : null;
};
function famNow(e) {
  const line = h('div.muted', { hidden: true });
  api('family_now', { id: e.id })
    .then(l => {
      if (!l.length) return;
      line.textContent =
        T('Spielt gerade: ', 'Playing right now: ') +
        l.join(', ') +
        (l.length >= (e.extra.copies || 1) ? T('. Bis dahin ist keine Kopie frei.', '. No copy is free until then.') : '');
      line.hidden = false;
    })
    .catch(() => {});
  return line;
}

const players = async (id, show) => {
  const n = id && (await api('players', { id: String(id) }).catch(() => 0));
  if (n > 0) show(num(n));
};
function crowd(id) {
  const e = h('div.stat', { hidden: true });
  players(id, n => {
    e.append(T('Spielen gerade auf Steam', 'Playing on Steam now'), h('b', {}, n));
    e.hidden = false;
  });
  return e;
}
function withCrowd(dl, id) {
  players(id, n => dl.append(...fact(T('Spielen gerade', 'Playing now'), T(`${n} auf Steam`, X`${n} on Steam`))));
  return dl;
}

const path = e => e.install_dir.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase() + '\\';
function twice(g) {
  const l = [];
  for (const e of g.entries.filter(e => e.installed && !e.console && e.install_dir && e.platform !== 'emulator'))
    if (!l.some(x => path(x).startsWith(path(e)) || path(e).startsWith(path(x))) && !l.some(x => x.platform === e.platform)) l.push(e);
  return l.length > 1 ? l.sort((a, b) => (b.platform === g.prefer) - (a.platform === g.prefer) || b.playtime_min - a.playtime_min) : null;
}
const twiceNote = g => {
  const l = twice(g);
  return (
    l &&
    h(
      'p.muted',
      {},
      T(
        `Doppelt installiert: über ${l.map(e => P(e.platform).name).join(T(' und ', ' and '))}. `,
        X`Installed twice: through ${l.map(e => P(e.platform).name).join(T(' und ', ' and '))}. `
      ),
      h('button.link', { onclick: () => go('settings', 'disk') }, T('Platz schaffen', 'Free up space'))
    )
  );
};
function twiceSect(l, gb, pick) {
  const rows = [...new Set(l.map(x => x.g))].flatMap(g => {
    const both = twice(g)?.map(e => ({ e, size: l.find(x => x.platform === e.platform && x.id === e.id)?.size || 0 }));
    return both ? [{ g, both, free: both.slice(1).reduce((a, x) => a + x.size, 0) }] : [];
  });
  if (!rows.length) return '';
  rows.sort((a, b) => b.free - a.free);
  return sect(
    T('Doppelt installiert', 'Installed twice'),
    h(
      'p.muted',
      {},
      T(
        `Dieselben Spiele liegen über mehrere Launcher auf dem PC. Behältst du je eine Version, werden ${gb(rows.reduce((a, x) => a + x.free, 0))} frei. Sieh vorher nach, ob deine Spielstände in der Cloud liegen.`,
        X`These games are on this PC through more than one launcher. Keeping one copy of each frees ${gb(rows.reduce((a, x) => a + x.free, 0))}. Check first that your saves are in the cloud.`
      )
    ),
    h(
      'div.list2',
      {},
      rows.map(({ g, both }) =>
        h(
          'div.twice',
          {},
          mini(g, both.map(x => `${P(x.e.platform).name} ${x.size ? gb(x.size) : ''}`.trim()).join(', ')),
          both
            .filter(x => !LOCAL.includes(x.e.platform))
            .map(x => h('button.btn', { onclick: () => pick(x.e) }, T(`${P(x.e.platform).name}-Version auswählen`, X`Select the ${P(x.e.platform).name} copy`)))
        )
      )
    )
  );
}
