const NW = { all: false };
const newsNew = () => (S.news || []).filter(n => n.patch && n.at > (S.set.news_seen || now() - 7 * 86400)).length;
const loadNews = () =>
  api('news').then(l => {
    S.news = l;
    const b = $('#newsbtn');
    if (b) b.replaceChildren(...newsLabel());
    return l;
  });
const newsLabel = () => {
  const n = newsNew() + (S.upd?.list.length || 0);
  return [ico('news'), T('Updates', 'Updates'), n ? h('span.badge2', { 'aria-label': T(`${n} neu`, X`${n} new`) }, n) : ''];
};
const newsBtn = () => h('button.btn', { id: 'newsbtn', style: { 'min-height': '54px' }, onclick: () => go('news') }, newsLabel());

function news(main, _, top) {
  const seen = S.set.news_seen || now() - 7 * 86400,
    out = h('div', {}, h('p.loading', {}, T('Frage nach Neuigkeiten …', 'Checking for news …'))),
    sc = h(
      'div.scroll',
      {},
      h(
        'div.page',
        {},
        h(
          'div.head',
          {},
          h('h1', {}, T('Neues zu deinen Spielen', 'News for your games')),
          segment(
            [
              [false, T('Nur Updates', 'Updates only')],
              [true, T('Alles', 'Everything')],
            ],
            NW.all,
            v => {
              NW.all = v;
              draw();
            }
          )
        ),
        updateBox(),
        h('h2', {}, T('Neuigkeiten', 'News')),
        out
      )
    );
  main.replaceChildren(sc);
  let l = S.news;
  const draw = () => {
    const v = l.filter(n => NW.all || n.patch);
    out.replaceChildren(
      v.length
        ? h(
            'div.newsl',
            {},
            v.slice(0, 100).map(n => {
              const g = S.lib.find(g => g.key === n.key);
              return h(
                'article',
                { class: n.at > seen ? 'new' : '' },
                h('button', { 'aria-label': n.game, onclick: () => go('game', n.key) }, g ? pic(covers(g), () => h('div.nocover', { style: colorOf(g) })) : ''),
                h(
                  'div',
                  {},
                  h('div.muted', {}, `${n.game}, ${day(n.at)}`, n.at > seen ? h('span.badge2', {}, T('neu', 'new')) : ''),
                  h('h2', {}, n.title),
                  n.text ? h('p', {}, decode(n.text)) : '',
                  h('button.link', { onclick: () => openUrl(n.url) }, T('Ganz lesen', 'Read in full'))
                )
              );
            })
          )
        : h(
            'p.muted',
            {},
            S.lib.some(g => g.installed)
              ? T('In den letzten Monaten gab es nichts Neues zu deinen installierten Spielen.', 'Nothing new for your installed games in recent months.')
              : T('Hier stehen Updates zu Spielen, die auf diesem PC installiert sind.', 'Updates for games installed on this PC appear here.')
          )
    );
  };
  if (l) {
    draw();
    sc.scrollTop = top || 0;
  }
  loadNews()
    .then(x => {
      l = x;
      if (hist[pos].view === 'news') {
        const y = sc.scrollTop;
        draw();
        sc.scrollTop = y || top || 0;
        save({ news_seen: Math.floor(now()) });
      }
    })
    .catch(e => {
      if (!l) out.replaceChildren(h('p.err', {}, String(e)));
    });
}

S.upd = null;
const loadUpdates = () =>
  api('updates').then(u => {
    S.upd = u;
    const b = $('#newsbtn');
    if (b) b.replaceChildren(...newsLabel());
    return u;
  });

function updateBox() {
  const box = h('section.upds');
  const draw = u => {
    const names = l => new Intl.ListFormat(loc()).format(l.map(p => P(p).name));
    const failed = u.unknown.filter(p => ['steam', 'epic', 'gog'].includes(p));
    box.replaceChildren(
      h('h2', {}, T('Wartende Updates', 'Pending updates')),
      u.list.length
        ? h(
            'div.list2',
            {},
            u.list.map(x => {
              const g = S.lib.find(g => g.key === x.key);
              return h(
                'div.both',
                {},
                g
                  ? mini(g, [P(x.platform).name, x.size ? size(x.size) : '', x.version ? T('Version ', 'version ') + x.version : ''].filter(Boolean).join(', '))
                  : h('b', {}, x.title),
                h('button.btn', { onclick: guard(() => api('update_open', { uri: x.uri })) }, T('Im Client zeigen', 'Show in client'))
              );
            })
          )
        : u.checked.length
          ? h('p.muted', {}, T(`Alle Spiele von ${names(u.checked)} sind aktuell.`, X`Every game from ${names(u.checked)} is up to date.`))
          : '',
      failed.length ? h('p.muted.small', {}, T(`${names(failed)} antwortet gerade nicht.`, X`${names(failed)} is not responding right now.`)) : '',
      u.unknown.length > failed.length
        ? h(
            'p.muted.small',
            {},
            T(
              'Bei den übrigen Plattformen weiß nur deren Client, ob ein Update wartet.',
              'For the other platforms, only their client knows whether an update is waiting.'
            )
          )
        : ''
    );
    box.hidden = !u.list.length && !u.checked.length && !u.unknown.length;
  };
  if (S.upd) draw(S.upd);
  else box.append(h('p.loading', {}, T('Sehe nach Updates …', 'Checking for updates …')));
  loadUpdates()
    .then(draw)
    .catch(() => S.upd || box.remove());
  return box;
}
