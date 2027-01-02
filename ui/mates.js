const MT = { from: {}, links: [], watch: [], rows: new Map(), open: null, q: '', sofa: false, ready: false };
const RANK = { playing: 0, online: 1, away: 2, none: 3, offline: 4 };
const matesOn = () => S.plats.filter(p => p.friends && p.connected);
const matesOpen = () => (S.sofa ? MT.sofa : !!S.set.mates_open) && hist[pos]?.view !== 'setup';
const skips = () => S.set.mates_skip || [];
const titleIn = t => {
  const by = x => {
    const k = norm(x);
    return S.lib.find(g => g.key === k);
  };
  return by(t) || by(t.split(' - ')[0]);
};

function people_() {
  const all = matesOn()
    .filter(p => !skips().includes(p.id))
    .flatMap(p => (MT.from[p.id]?.list || []).map(f => ({ ...f, platform: p.id, key: p.id + ':' + f.id, now: f.game ? 'playing' : f.state || 'none' })));
  const by = new Map(all.map(f => [f.key, f])),
    used = new Set(),
    out = [];
  for (const keys of [...MT.links, ...all.map(f => [f.key])]) {
    const accounts = keys.map(k => by.get(k)).filter(f => f && !used.has(f.key));
    if (!accounts.length) continue;
    accounts.forEach(f => used.add(f.key));
    const top = accounts.reduce((a, b) => (RANK[b.now] < RANK[a.now] ? b : a));
    out.push({
      key: accounts[0].key,
      name: accounts[0].name,
      avatar: accounts.map(f => f.avatar),
      accounts,
      now: top.now === 'none' && accounts.some(f => f.now === 'offline') ? 'offline' : top.now,
      game: top.game,
      seen: Math.max(0, ...accounts.map(f => f.seen || 0)),
      watch: accounts.some(f => MT.watch.includes(f.key)),
    });
  }
  return out.sort((a, b) => a.name.localeCompare(b.name, loc(), { sensitivity: 'base' }));
}
const stateText = f =>
  f.game ||
  { online: T('Online', 'Online'), away: T('Abwesend', 'Away'), none: T('Status nicht bekannt', 'Status unknown') }[f.now] ||
  (f.seen ? T(`Zuletzt online ${ago_(f.seen)}`, X`Last online ${ago_(f.seen)}`) : T('Offline', 'Offline'));

const takeMates = v => {
  for (const f of v.from) if (!(MT.from[f.platform]?.at > f.at)) MT.from[f.platform] = f;
  for (const id in MT.from) if (!v.from.some(f => f.platform === id)) delete MT.from[id];
  [MT.links, MT.watch] = [v.links, v.watch];
  drawMates();
};
const pullMates = fresh =>
  Promise.all(
    matesOn()
      .filter(p => !skips().includes(p.id))
      .map(p =>
        api('mates', { platform: p.id, fresh })
          .then(v => {
            MT.from[p.id] = v;
            drawMates();
          })
          .catch(() => {})
      )
  );
async function loadMates(fresh) {
  clearTimeout(MT.next);
  const run = (MT.run = {});
  try {
    takeMates(await api('mates'));
    await pullMates(fresh);
    MT.ready = true;
    drawMates();
  } catch {}
  if (MT.run !== run) return;
  const near = matesOpen() && !document.hidden && !S.run.size;
  MT.next = setTimeout(loadMates, near ? 60000 : 300000);
}

function showMates(on = !matesOpen()) {
  if (S.sofa) MT.sofa = on;
  else save({ mates_open: (S.set.mates_open = on) });
  drawMates();
  if (on) loadMates();
}
const setMates = (method, args) => api(method, args).then(takeMates);

function linkMate(p) {
  const plain = x => norm(x.name.split('#')[0]).replace(/[\s_-]/g, ''),
    list = h('div.pick'),
    find_ = h('input', { type: 'search', placeholder: T('Name', 'Name'), 'aria-label': T('Name', 'Name'), oninput: () => draw() }),
    rest = people_()
      .filter(x => x.key !== p.key)
      .sort((a, b) => (plain(b) === plain(p)) - (plain(a) === plain(p)));
  const draw = () =>
    list.replaceChildren(
      ...rest
        .filter(x => x.name.toLowerCase().includes(find_.value.trim().toLowerCase()))
        .slice(0, 60)
        .map(x =>
          h(
            'button',
            {
              type: 'button',
              onclick: guard(async () => {
                await setMates('mate_link', { ids: [...p.accounts, ...x.accounts].map(f => f.key), on: true });
                d.close();
              }),
            },
            x.accounts.map(f => dot(f.platform)),
            h('span', {}, x.name)
          )
        )
    );
  draw();
  const d = dialog(
    T(`Wer ist auch ${p.name}?`, X`Who else is ${p.name}?`),
    h(
      'div.mlink',
      {},
      h(
        'p.muted',
        {},
        T(
          'Wähle das Konto derselben Person. Danach steht sie nur noch einmal in der Liste.',
          'Pick the account of the same person. They then appear in the list only once.'
        )
      ),
      find(find_),
      list
    ),
    [[T('Abbrechen', 'Cancel')]]
  );
}

function mateMore(p) {
  const g = p.game && titleIn(p.game),
    steam = p.accounts.find(f => f.platform === 'steam');
  return h(
    'div.mmore',
    {},
    p.accounts.map(f =>
      h(
        'div.macc',
        {},
        dot(f.platform),
        h('div', {}, h('b', {}, f.name), h('small.muted', {}, stateText(f))),
        ['steam', 'xbox', 'gog', 'epic'].includes(f.platform)
          ? h(
              'button.link',
              { onclick: guard(() => api('mate_open', { platform: f.platform, id: f.id, name: f.name.replace('#', '') })) },
              f.platform === 'steam' ? T('Schreiben', 'Message') : T('Profil', 'Profile')
            )
          : '',
        p.accounts.length > 1
          ? h(
              'button.btn.icon',
              {
                title: T('Von dieser Person trennen', 'Separate from this person'),
                onclick: guard(() => setMates('mate_link', { ids: [f.key], on: false })),
              },
              ico('close')
            )
          : ''
      )
    ),
    h(
      'div.mdo',
      {},
      p.game
        ? h(
            'button',
            { onclick: () => (g ? go('game', g.key) : openBrowse({ q: p.game.split(' - ')[0] })) },
            ico('play'),
            g ? T('Spiel öffnen, du hast es auch', 'Open the game, you own it too') : T('Spiel im Store suchen', 'Find the game in the store')
          )
        : '',
      steam
        ? h(
            'button',
            {
              onclick: () => {
                FR.pick = [steam.id];
                go('profile', 'friends');
              },
            },
            ico('users'),
            T('Gemeinsame Spiele', 'Games in common')
          )
        : '',
      p.accounts.some(f => f.state)
        ? h(
            'button',
            {
              'aria-pressed': String(p.watch),
              onclick: guard(() => setMates('mate_watch', { ids: p.accounts.map(f => f.key), on: !p.watch })),
            },
            ico(p.watch ? 'check' : 'bell'),
            p.watch ? T('Du wirst benachrichtigt', 'You will be notified') : T('Melden, wenn online', 'Tell me when online')
          )
        : '',
      h('button', { onclick: () => linkMate(p) }, ico('plus'), T('Weiteres Konto zuordnen', 'Add another account'))
    )
  );
}

function mateDots(p) {
  const l = p.accounts;
  if (l.length < 4) return l.map(f => dot(f.platform));
  const top = l.reduce((a, b) => (RANK[b.now] < RANK[a.now] ? b : a));
  return [dot(top.platform), h('small', { 'data-tip': [p.name, ...l.map(f => `${P(f.platform).name}: ${f.name}`)].join('\n') }, `+${l.length - 1}`)];
}

function mateRow(p) {
  const open = MT.open === p.key,
    sig = JSON.stringify([p, open, open && p.game && !!titleIn(p.game), stateText(p), LANG()]),
    old = MT.rows.get(p.key);
  if (old?.sig === sig) return old.e;
  const face = `${p.name}|${p.avatar}`,
    had = old?.face === face && old.e.querySelector('.mface>:first-child'),
    e = h(
      'li',
      { class: p.now },
      h(
        'button.mrow',
        {
          'aria-expanded': String(open),
          onclick: () => {
            MT.open = open ? null : p.key;
            drawMates();
            MT.rows.get(p.key)?.e.scrollIntoView({ block: 'nearest' });
          },
        },
        h('span.mface', {}, had || pic(p.avatar, () => h('span.av', {}, ([...p.name][0] || '?').toUpperCase())), h('i')),
        h('span.mname', {}, h('b', {}, p.name), h('small', {}, stateText(p))),
        h('span.mdots', {}, p.watch ? ico('bell') : '', ...mateDots(p))
      ),
      open ? mateMore(p) : ''
    );
  MT.rows.set(p.key, { sig, e, face });
  return e;
}

function mateButton(all) {
  const b = $('#mbtn'),
    n = all.filter(p => ['playing', 'online'].includes(p.now)).length;
  b.hidden = !matesOn().length;
  b.classList.toggle('on', matesOpen());
  b.setAttribute('aria-expanded', String(matesOpen()));
  b.replaceChildren(ico('users'), n ? h('span.badge2', {}, n > 99 ? '99+' : n) : '');
  b.title = T('Freunde', 'Friends');
  b.setAttribute('aria-label', b.title + (n ? T(`, ${n} online`, X`, ${n} online`) : ''));
}

function gameMates() {
  const box = $('#gmates'),
    g = box && S.lib.find(x => x.key === box.dataset.key);
  if (!g) return;
  const l = people_().filter(p => p.game && titleIn(p.game) === g);
  box.hidden = !l.length;
  box.replaceChildren(ico('users'), T('Spielt gerade: ', 'Playing right now: ') + l.map(p => p.name).join(', '));
}

function drawMates() {
  const all = people_(),
    on = matesOpen(),
    box = $('#mates');
  mateButton(all);
  gameMates();
  document.body.classList.toggle('mated', on);
  box.hidden = !on;
  if (!on) return;
  if (MT.told !== LANG()) {
    MT.told = LANG();
    MT.head = h('header');
    MT.list = h('div.mlist');
    MT.find = h('input', {
      type: 'search',
      placeholder: T('Freund suchen', 'Find a friend'),
      'aria-label': T('Freund suchen', 'Find a friend'),
      value: MT.q,
      oninput: e => {
        MT.q = e.target.value;
        drawMates();
      },
    });
    MT.seek = find(MT.find);
    box.setAttribute('aria-label', T('Freunde', 'Friends'));
    box.replaceChildren(MT.head, MT.seek, MT.list);
  }
  const plats = matesOn(),
    sig = JSON.stringify([plats.map(p => p.id), skips(), Object.values(MT.from).map(f => f.error)]);
  if (MT.sig !== sig + LANG()) {
    MT.sig = sig + LANG();
    MT.head.replaceChildren(
      h('h2', {}, T('Freunde', 'Friends')),
      h('button.btn.icon', { title: T('Ausblenden', 'Hide'), onclick: () => showMates(false) }, ico('close')),
      plats.length > 1
        ? h(
            'div.mplats',
            {},
            plats.map(p => {
              const off = skips().includes(p.id);
              return h(
                'button',
                {
                  class: off ? 'off' : MT.from[p.id]?.error ? 'bad' : '',
                  title: off ? T(`${p.name} anzeigen`, X`Show ${p.name}`) : T(`${p.name} ausblenden`, X`Hide ${p.name}`),
                  'aria-pressed': String(!off),
                  onclick: guard(async () => {
                    await save({ mates_skip: off ? skips().filter(x => x !== p.id) : [...skips(), p.id] });
                    drawMates();
                    if (off) loadMates();
                  }),
                },
                dot(p.id)
              );
            })
          )
        : ''
    );
  }
  MT.seek.hidden = all.length < 9;
  const q = MT.seek.hidden ? '' : MT.q.trim().toLowerCase(),
    l = q ? all.filter(p => p.accounts.some(f => f.name.toLowerCase().includes(q))) : all,
    of = (...s) => l.filter(p => s.includes(p.now)),
    away = of('offline').sort((a, b) => (a.seen && b.seen ? b.seen - a.seen : (b.seen > 0) - (a.seen > 0)));
  const part = (t, l, fold) => {
    const shut = fold && !q && S.set[fold] === false;
    return l.length
      ? [
          fold
            ? h(
                'button.mhead',
                {
                  'aria-expanded': String(!shut),
                  onclick: guard(async () => {
                    await save({ [fold]: shut });
                    drawMates();
                  }),
                },
                t,
                h('span.muted', {}, num(l.length)),
                ico('fwd')
              )
            : h('h3.mhead', {}, t, h('span.muted', {}, num(l.length))),
          shut ? '' : h('ul', {}, l.map(mateRow)),
        ]
      : [];
  };
  const bad = plats.filter(p => !skips().includes(p.id) && MT.from[p.id]?.error),
    top = MT.list.scrollTop,
    held = MT.list.contains(document.activeElement) && document.activeElement,
    here = held && held.closest('li'),
    spot = held && !here ? [...MT.list.querySelectorAll('button.mhead,.mbad button')].indexOf(held) : -1,
    focus = here && [...MT.rows].find(([, r]) => r.e === here)?.[0];
  MT.list.replaceChildren(
    ...[
      ...part(T('Spielt gerade', 'Playing now'), of('playing')),
      ...part(T('Online', 'Online'), [...of('online'), ...of('away')]),
      ...part(T('Offline', 'Offline'), away, 'mates_offline'),
      ...part(T('Status nicht bekannt', 'Status unknown'), of('none'), 'mates_unknown'),
      !plats.length
        ? h(
            'div.mnone',
            {},
            h(
              'p.muted',
              {},
              T(
                'Verbinde Steam, Xbox oder eine andere Plattform, dann stehen deine Freunde hier.',
                'Connect Steam, Xbox or another platform and your friends appear here.'
              )
            ),
            h('button.btn', { onclick: () => go('settings', 'platforms') }, T('Plattform verbinden', 'Connect a platform'))
          )
        : !l.length
          ? h(
              'p.muted.mnone',
              {},
              q
                ? T('Kein Freund heißt so.', 'No friend has this name.')
                : MT.ready
                  ? T('Deine Plattformen nennen gerade keine Freunde.', 'Your platforms list no friends right now.')
                  : T('Lade Freunde …', 'Loading friends …')
            )
          : '',
      ...plats
        .filter(p => {
          const f = !skips().includes(p.id) && MT.from[p.id];
          return f && !f.error && f.list.length && f.list.every(x => !x.state);
        })
        .map(p =>
          h(
            'div.mbad',
            {},
            dot(p.id),
            h(
              'small.muted',
              {},
              T(`${p.name} nennt keinen Online-Status`, X`${p.name} does not share the online status`),
              MT.from[p.id].why ? ` (${MT.from[p.id].why.trim()})` : ''
            )
          )
        ),
      ...bad.map(p =>
        h(
          'div.mbad',
          {},
          dot(p.id),
          h('div', {}, h('b', {}, p.name), h('small.muted', {}, MT.from[p.id].error)),
          MT.from[p.id].auth
            ? h('button.link', { onclick: () => go('settings', 'platforms') }, T('Anmelden', 'Sign in'))
            : h('button.link', { onclick: guard(() => loadMates(true)) }, T('Nochmal', 'Try again'))
        )
      ),
    ].filter(Boolean)
  );
  MT.list.scrollTop = top;
  if (spot >= 0) ([...MT.list.querySelectorAll('button.mhead,.mbad button')].at(Math.min(spot, 99)) || MT.find).focus({ preventScroll: true });
  if (focus) (MT.rows.get(focus)?.e.querySelector('.mrow') || MT.find).focus({ preventScroll: true });
  const keep = new Set(all.map(p => p.key));
  for (const k of MT.rows.keys()) if (!keep.has(k)) MT.rows.delete(k);
}

addEventListener('DOMContentLoaded', () => {
  $('#mbtn').onclick = () => showMates();
  $('#mates').addEventListener('pointerover', e => {
    const x = e.target.closest('.mname>*,.macc b,.macc small');
    if (!x) return;
    if (x.scrollWidth > x.clientWidth) [x.dataset.tip, x.dataset.wait] = [x.textContent, 1];
    else delete x.dataset.tip;
  });
  document.addEventListener('visibilitychange', () => !document.hidden && MT.next && matesOpen() && loadMates());
});
