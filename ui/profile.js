const PTABS = () => ({
  home: T('Übersicht', 'Overview'),
  stats: T('Statistik', 'Statistics'),
  wins: T('Erfolge', 'Achievements'),
  badges: T('Abzeichen', 'Badges'),
  friends: T('Freunde', 'Friends'),
  money: T('Ausgaben', 'Spending'),
  year: T('Rückblick', 'Year in review'),
  diary: T('Tagebuch', 'Diary'),
  pics: T('Bilder', 'Screenshots'),
  disk: T('Speicherplatz', 'Storage'),
});

S.act = { log: [], added: [] };

S.lists = [];

S.tags = {};

S.added = new Map();

async function loadMine() {
  const names = api('tag_names').then(
    t => {
      S.tags = t;
      S.tagIds = null;
    },
    () => {}
  );
  const [a, l] = await Promise.all([api('activity'), api('lists'), Promise.race([names, new Promise(f => setTimeout(f, 400))])]);
  S.act = a;
  S.replay = null;
  S.lists = l;
  S.added = new Map(a.added.map(x => [x[0], x[2]]));
}

const myName = (v = S.set) => v.profile_name || S.me?.name || T('Mein Profil', 'My profile');
const face = (v = S.set) => pic([v.profile_pic, S.me?.avatar], () => h('span', {}, myName(v)[0]));
async function loadMe() {
  if (!P('steam').connected) return false;
  const m = await api('me').catch(() => null);
  if (m?.name) S.me = m;
  return !!m?.name;
}
function meForm(put) {
  const v = { profile_name: S.set.profile_name || '', profile_pic: S.set.profile_pic || '' },
    ava = h('div.ava'),
    file = h('input', { type: 'file', accept: 'image/*', hidden: true }),
    name = h('input', { value: v.profile_name, maxLength: 40 }),
    reset = h('button.btn', { type: 'button', onclick: guard(() => set({ profile_pic: '' })) });
  const draw = () => {
    ava.replaceChildren(face(v));
    name.placeholder = S.me?.name || '';
    reset.hidden = !v.profile_pic;
    reset.textContent = S.me?.avatar ? T('Steam-Bild verwenden', 'Use Steam picture') : T('Bild entfernen', 'Remove picture');
  };
  const set = async x => {
    Object.assign(v, x);
    await put(x);
    draw();
  };
  name.onchange = guard(() => set({ profile_name: name.value.trim() }));
  file.onchange = guard(async () => {
    if (file.files[0]) await set({ profile_pic: await shrink(file.files[0], 512, 512) });
    file.value = '';
  });
  draw();
  if (!S.me) loadMe().then(ok => ok && draw());
  return h(
    'div.meform',
    {},
    ava,
    h(
      'div',
      {},
      h('label', {}, T('Name', 'Name'), name),
      h('div.tags', {}, h('button.btn', { type: 'button', onclick: () => file.click() }, T('Bild wählen', 'Choose picture')), reset, file)
    )
  );
}
function editMe() {
  const v = {},
    form = meForm(x => Object.assign(v, x));
  dialog(T('Name und Bild', 'Name and picture'), form, [
    [T('Abbrechen', 'Cancel')],
    [
      T('Speichern', 'Save'),
      async () => {
        await save({ ...v, profile_name: form.querySelector('label input').value.trim() });
        again();
      },
      'pri',
    ],
  ]);
}

function profile(main, tab, top) {
  tab = PTABS()[tab] ? tab : 'home';
  const body = h('div'),
    head = h('header.phead'),
    sc = h(
      'div.scroll',
      {},
      h(
        'div.page.prof',
        {},
        head,
        h(
          'nav.ptabs',
          { 'aria-label': T('Profil', 'Profile') },
          Object.entries(PTABS()).map(([k, t]) =>
            h('button', { class: k === tab ? 'on' : '', 'aria-current': k === tab ? 'page' : null, onclick: () => go('profile', k) }, t)
          )
        ),
        body
      )
    );
  main.replaceChildren(sc);
  const d = facts();
  const star = d.top[0];
  profileScene(sc, star);
  const wait = d.l.length - d.played.length;
  const drawHead = () =>
    head.replaceChildren(
      h('button.ava', { title: T('Name und Bild ändern', 'Change name and picture'), onclick: editMe }, face()),
      h(
        'div',
        {},
        h(
          'h1.title',
          {},
          myName(),
          h(
            'button.btn.icon',
            {
              title: T('Name und Bild ändern', 'Change name and picture'),
              onclick: editMe,
            },
            ico('pen')
          ),
          h('button.btn.icon', { title: T('Hintergrund ändern', 'Change background'), onclick: profileArt }, ico('image'))
        ),
        h(
          'p.lead',
          {},
          T(`${num(d.total / 60)} Stunden in ${plural(d.played.length, 'Spiel', 'Spielen')}`, X`${num(d.total / 60)} hours in ${games_(d.played.length)}`)
        ),
        h(
          'p.muted',
          {},
          [
            S.me?.level && T(`Steam-Level ${S.me.level}`, X`Steam level ${S.me.level}`),
            T(`Noch nicht gespielt: ${games_(wait)}`, X`Still waiting for you: ${games_(wait)}`),
          ]
            .filter(Boolean)
            .join('. ') + '.'
        )
      ),
      h('button.btn.pri', { onclick: () => go('today') }, ico('dice'), T('Was spiele ich heute?', 'What should I play today?'))
    );
  drawHead();
  if (!S.me) loadMe().then(ok => ok && drawHead());
  if (!d.l.length)
    body.append(
      h('p.muted', {}, T('Hier entsteht dein Profil, sobald Spiele in der Bibliothek sind.', 'Your profile appears here once your library has games.')),
      h('button.btn.pri', { onclick: () => go('settings', 'platforms') }, T('Konten verbinden', 'Connect accounts'))
    );
  else
    ({ home: pHome, stats: pStats, wins: pWins, badges: pBadges, friends: pFriends, money: pMoney, year: pYear, diary: pDiary, pics: pPics, disk: pDisk })[tab](
      body,
      d
    );
  sc.scrollTop = top || 0;
}
const tracked = d =>
  h(
    'p.muted',
    {},
    d.from < d.since
      ? T(
          `Leikora misst seit dem ${day(d.since)}. Einzelne Sitzungen davor stammen aus dem Steam-Protokoll auf diesem PC und reichen bis zum ${day(d.from)} zurück, mit Lücken. Alles andere kennt es nur als Summe, ohne Tag.`,
          X`Leikora has been measuring since ${day(d.since)}. Single sessions before that come from the Steam log on this PC and go back to ${day(d.from)}, with gaps. Everything else is only known as a total, without dates.`
        )
      : d.since
        ? T(
            `Leikora zeichnet seit dem ${day(d.since)} auf. Ältere Spielzeit kennt es nur als Summe, ohne Tag.`,
            X`Leikora has been recording since ${day(d.since)}. Older playtime is only known as a total, without dates.`
          )
        : T('Der Verlauf beginnt mit dem nächsten Abgleich.', 'Your history starts with the next sync.')
  );

function jubilee(d) {
  const t = new Date(),
    hit = s => {
      const x = new Date(s * 1000);
      return s && x.getMonth() === t.getMonth() && x.getDate() === t.getDate() && t.getFullYear() - x.getFullYear();
    },
    years = n => T(`Vor ${plural(n, 'Jahr', 'Jahren')}`, X`${N(n, '', '', 'year', 'years')} ago`),
    l = d.l.flatMap(g => [
      hit(g.first) ? [hit(g.first), g, T('zum ersten Mal gespielt', 'played for the first time')] : null,
      hit(g.since) ? [hit(g.since), g, T('in deine Sammlung gekommen', 'joined your collection')] : null,
    ]);
  const show = l
    .filter(Boolean)
    .sort((a, b) => b[1].minutes - a[1].minutes || b[0] - a[0])
    .slice(0, 6);
  return show.length
    ? sect(
        T('Heute vor …', 'On this day'),
        h(
          'div.minis',
          {},
          show.map(([n, g, x]) => mini(g, `${years(n)} ${x}`))
        )
      )
    : '';
}

function accountsBox(d) {
  const box = h('div.accs'),
    out = sect(T('Deine Konten', 'Your accounts'), box),
    draw = () =>
      box.replaceChildren(
        ...S.accs.map(a => {
          const own = d.l.flatMap(g => g.entries.filter(e => e.platform === a.p)),
            min = own.reduce((n, e) => n + (e.playtime_min || 0), 0),
            got = own.reduce((n, e) => n + (e.extra?.ach?.[0] || 0), 0);
          return h(
            'button.acc',
            {
              onclick: () => {
                openList('');
                F.plat = a.p;
                render();
              },
            },
            h(
              'span.pic',
              {},
              pic([a.avatar], () => dot(a.p)),
              safeImg(a.avatar) ? dot(a.p) : ''
            ),
            h(
              'div',
              {},
              h('b', {}, a.name || P(a.p).name),
              h(
                'span.muted',
                {},
                [games_(own.filter(e => !famOf(e)).length), min && hours(min), got && N(got, 'Erfolg', 'Erfolge', 'achievement', 'achievements')]
                  .filter(Boolean)
                  .join(', ')
              ),
              h(
                'span.muted',
                {},
                [
                  a.level && T(`Level ${num(a.level)}`, X`Level ${num(a.level)}`),
                  a.platinum && T(`${num(a.platinum)} × Platin`, X`${num(a.platinum)} × platinum`),
                  a.score && `${num(a.score)} Gamerscore`,
                  a.since && T(`dabei seit ${new Date(a.since * 1000).getFullYear()}`, X`member since ${new Date(a.since * 1000).getFullYear()}`),
                ]
                  .filter(Boolean)
                  .join(', ')
              )
            )
          );
        })
      );
  if (S.accs) draw();
  api('accounts')
    .then(l => {
      S.accs = l;
      l.length ? draw() : out.remove();
    })
    .catch(() => S.accs || out.remove());
  return out;
}

function pHome(box, d) {
  const now_ = d.l.filter(g => g.status === 'playing').sort((a, b) => b.last - a.last),
    plan = d.l.filter(g => g.status === 'planned'),
    S1 = STATUS(),
    week = [...d.days].filter(([k]) => k > dkey(now() - 7 * 86400)).reduce((a, x) => a + x[1], 0);
  const got = d.ach.reduce((a, x) => a + x.got, 0),
    done = d.st.done || 0;
  box.append(
    ...[
      d.top.length ? sect(T('Darin steckt deine Zeit', 'Where your time went'), mosaic(d.top.slice(0, 26))) : '',
      h(
        'div.figs',
        {},
        fig(T('Letzte 7 Tage', 'Last 7 days'), hours(week), null, () => go('profile', 'stats')),
        fig(T('Durchgespielt', 'Finished'), num(done), null, () => openList('s:done')),
        fig(T('Erfolge', 'Achievements'), num(got), null, () => go('profile', 'wins')),
        fig(
          T('Längste Serie', 'Longest streak'),
          N(d.streak.best, 'Tag', 'Tage', 'day', 'days'),
          d.streak.cur > 1 ? T(`gerade ${d.streak.cur} Tage`, X`${d.streak.cur} days right now`) : null
        ),
        fig(T('Im Schnitt je Spiel', 'Average per game'), hours(Math.round(d.total / Math.max(1, d.played.length))))
      ),
      jubilee(d),
      accountsBox(d),
      now_.length
        ? sect(
            S1.playing,
            h(
              'div.minis',
              {},
              now_
                .slice(0, 9)
                .map(g =>
                  mini(g, g.time ? T(`${hours(g.minutes)} von etwa ${hours(g.time)}`, X`${hours(g.minutes)} of about ${hours(g.time)}`) : hours(g.minutes))
                )
            )
          )
        : '',
      plan.length
        ? sect(
            S1.planned,
            h(
              'div.minis',
              {},
              plan.slice(0, 9).map(g => mini(g, g.time ? T(`Dauert etwa ${hours(g.time)}`, X`Takes about ${hours(g.time)}`) : P(g.entries[0].platform).name))
            )
          )
        : '',
      h(
        'div.duo',
        {},
        sect(
          T('Stand deiner Sammlung', 'State of your collection'),
          bars(
            Object.entries(S1).map(([k, t]) => ({
              t,
              v: d.st[k] || 0,
              x: num(d.st[k] || 0),
              click: () => openList('s:' + k),
              tip:
                pct(d.st[k] || 0, d.l.length) + T(' % deiner Spiele, Klick zeigt sie in der Bibliothek', '% of your games, click to show them in the library'),
            }))
          ),
          !done &&
            h(
              'p.muted',
              {},
              T(
                'Auf der Seite eines Spiels hältst du fest, was du durchgespielt oder abgebrochen hast.',
                'Mark games as finished or dropped on each game’s page.'
              )
            )
        ),
        sect(T('Das spielst du am liebsten', 'What you like to play'), taste(d))
      ),
      badgeTeaser(d),
    ].filter(Boolean)
  );
}

function taste(d) {
  const t = topTags(d.top, g => g.minutes).slice(0, 7);
  return t.length
    ? bars(t.map(x => ({ t: x.t, v: x.v, x: hours(Math.round(x.v)), tip: games_(x.n) })))
    : h('p.muted', {}, T('Die Genres deiner Spiele werden noch geladen.', 'Genres for your games are still loading.'));
}
const FR = { pick: [], coop: true };

function pFriends(box, d) {
  if (!P('steam').connected)
    return box.append(
      h(
        'p.muted',
        {},
        T(
          'Welche Spiele deine Freunde haben, verrät nur Steam. Verbinde dein Konto, dann findet Leikora Spiele, die ihr beide habt.',
          'Only Steam tells which games your friends own. Connect your account and Leikora finds games you both own.'
        )
      ),
      h('button.btn.pri', { onclick: () => go('settings', 'platforms') }, T('Steam verbinden', 'Connect Steam'))
    );
  const people = h('div.people', {}, h('div.loading', {}, T('Lade Freunde …', 'Loading friends …'))),
    out = h('div'),
    more = h('div.coop');
  let all = [];
  const mineIds = new Map(d.l.flatMap(g => g.entries.filter(e => e.platform === 'steam' && !famOf(e)).map(e => [e.id, g])));
  const draw = guard(async () => {
    [...people.children].forEach(b => {
      const on = FR.pick.includes(b.dataset.id);
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', String(on));
    });
    more.turn = (more.turn || 0) + 1;
    if (!FR.pick.length) more.replaceChildren();
    if (!FR.pick.length)
      return out.replaceChildren(
        h(
          'p.muted',
          {},
          T('Wähle einen oder mehrere Freunde. Dann siehst du, was ihr zusammen spielen könnt.', 'Pick one or more friends to see what you can play together.')
        )
      );
    out.replaceChildren(h('div.loading', {}, T('Vergleiche Bibliotheken …', 'Comparing libraries …')));
    const want = [...FR.pick],
      libs = await Promise.all(want.map(id => api('friend_games', { id }).catch(() => null)));
    if (String(want) !== String(FR.pick)) return;
    const who = want.map(id => all.find(p => p.id === id)),
      closed = who.filter((_, i) => !libs[i]),
      open = who.map((p, i) => [p, libs[i]]).filter(x => x[1]);
    const both = !open.length
        ? []
        : [...mineIds].filter(([id]) => open.every(([, l]) => id in l)).map(([id, g]) => ({ g, t: open.map(([p, l]) => [p, l[id]]) })),
      l = both
        .filter(x => !FR.coop || plays(x.g, MULTI))
        .sort((a, b) => Math.min(...b.t.map(x => x[1]), b.g.minutes) - Math.min(...a.t.map(x => x[1]), a.g.minutes) || b.t[0][1] - a.t[0][1]);
    out.replaceChildren(
      ...[
        closed.length ? h('p.muted', {}, T('Spiele nicht öffentlich: ', 'Games kept private: ') + closed.map(p => p.name).join(', ')) : '',
        open.length
          ? h(
              'div.sect',
              {},
              h('h2', {}, T('Habt ihr alle', 'You all own'), h('small.muted', {}, ' ' + l.length)),
              h(
                'div.wtools',
                {},
                segment(
                  [
                    [true, T('Zusammen spielbar', 'Playable together')],
                    [false, T('Alle gemeinsamen', 'All in common')],
                  ],
                  FR.coop,
                  v => {
                    FR.coop = v;
                    draw();
                  }
                ),
                l.length > 1
                  ? h('button.btn', { onclick: () => go('game', l[Math.floor(Math.random() * l.length)].g.key) }, ico('dice'), T('Eins auslosen', 'Pick one'))
                  : ''
              )
            )
          : '',
        open.length
          ? l.length
            ? h(
                'div.list2',
                {},
                l.slice(0, 120).map(x =>
                  h(
                    'div.both',
                    {},
                    mini(
                      x.g,
                      plays(x.g, COOP) ? T('Koop', 'Co-op') : plays(x.g, MULTI) ? T('Mehrspieler', 'Multiplayer') : T('Einzelspieler', 'Single player')
                    ),
                    h(
                      'div.vs',
                      {},
                      [[{ name: T('Du', 'You') }, x.g.minutes], ...x.t].map(([p, m]) =>
                        h('span', {}, h('span.muted', {}, p.name), h('b', {}, m ? hours(m) : '0 h'))
                      )
                    )
                  )
                )
              )
            : h('p.muted', {}, T('Nichts gefunden, was zu euch allen passt.', 'Nothing fits all of you.'))
          : '',
      ].filter(Boolean)
    );
    if (open.length)
      coopRound(
        more,
        open.map(x => x[0])
      );
    else more.replaceChildren();
  });
  box.append(sect(T('Mit wem willst du spielen?', 'Who do you want to play with?'), people), out, more);
  api('friends')
    .then(l => {
      all = l;
      FR.pick = FR.pick.filter(id => l.some(p => p.id === id));
      if (!l.length)
        return people.replaceChildren(h('p.muted', {}, T('Steam nennt keine Freunde für dieses Konto.', 'Steam lists no friends for this account.')));
      people.replaceChildren(
        ...l.map(p => {
          const b = h(
            'button.person',
            {
              class: p.online ? 'live' : '',
              onclick: () => {
                FR.pick = FR.pick.includes(p.id) ? FR.pick.filter(x => x !== p.id) : [...FR.pick, p.id].slice(-6);
                draw();
              },
            },
            pic([p.avatar], () => h('span.av', {}, p.name[0])),
            h('div', {}, h('b', {}, p.name), h('span.muted', {}, p.playing || (p.online ? T('Online', 'Online') : T('Offline', 'Offline'))))
          );
          b.dataset.id = p.id;
          return b;
        })
      );
      draw();
    })
    .catch(e => people.replaceChildren(h('p.muted', {}, String(e))));
}
const DK = { sel: new Set(), old: false };

function pDisk(box, d) {
  const out = h(
    'div',
    {},
    h('div.loading', {}, T('Messe Ordner, das kann beim ersten Mal etwas dauern …', 'Measuring folders, this can take a while the first time …'))
  );
  box.append(out);
  const gb = b => (b / 2 ** 30).toLocaleString(loc(), { maximumFractionDigits: b < 2 ** 34 ? 1 : 0 }) + ' GB';
  api('storage')
    .then(s => {
      const l = s.games
          .map(x => ({ ...x, g: d.by.get(x.key) || S.lib.find(g => g.key === x.key) }))
          .filter(x => x.g)
          .sort((a, b) => (b.size || 0) - (a.size || 0)),
        total = l.reduce((a, x) => a + (x.size || 0), 0),
        stale = x => !x.g.last || x.g.last < now() - 90 * 86400,
        list = h('div'),
        sumB = h('div.sumbar');
      if (!l.length)
        return out.replaceChildren(h('p.muted', {}, T('Auf diesem PC ist gerade kein Spiel installiert.', 'No games are installed on this PC right now.')));
      const id = x => x.platform + ':' + x.id,
        pickSum = () => {
          const p = l.filter(x => DK.sel.has(id(x))),
            b = p.reduce((a, x) => a + (x.size || 0), 0);
          sumB.replaceChildren(
            ...(p.length
              ? [
                  h('b', {}, T(`${gb(b)} werden frei`, X`${gb(b)} will be freed`)),
                  h('span.muted', {}, games_(p.length)),
                  h(
                    'button.btn',
                    {
                      onclick: () => {
                        DK.sel.clear();
                        draw();
                      },
                    },
                    T('Auswahl aufheben', 'Clear')
                  ),
                  h(
                    'button.btn.pri',
                    {
                      onclick: guard(async () => {
                        for (const x of p) await act(x.g, { platform: x.platform, id: x.id }, 'uninstall');
                        toast(T('Bestätige das Entfernen in den Clients', 'Confirm the removal in each client'));
                        DK.sel.clear();
                        draw();
                      }),
                    },
                    T('Deinstallieren', 'Uninstall')
                  ),
                ]
              : [])
          );
        };
      const draw = () => {
        const v = l.filter(x => !DK.old || stale(x)),
          max = Math.max(1, ...l.map(x => x.size || 0));
        list.replaceChildren(
          v.length
            ? h(
                'div.list2',
                {},
                v.map(x => {
                  const c = h('input', {
                    type: 'checkbox',
                    checked: DK.sel.has(id(x)),
                    'aria-label': T('Auswählen: ', 'Select: ') + x.title,
                    disabled: LOCAL.includes(x.platform),
                    onchange: e => {
                      e.target.checked ? DK.sel.add(id(x)) : DK.sel.delete(id(x));
                      pickSum();
                    },
                  });
                  return h(
                    'div.disk',
                    {},
                    mini(
                      x.g,
                      (x.g.last ? T('Zuletzt gespielt ', 'Last played ') + day(x.g.last) : T('Nie gespielt', 'Never played')) +
                        (x.drive ? T(`, auf ${x.drive}`, X`, on ${x.drive}`) : '')
                    ),
                    h('i', {}, h('u', { style: { width: ((x.size || 0) / max) * 100 + '%' } })),
                    h('b', {}, x.size ? gb(x.size) : T('unbekannt', 'unknown')),
                    c
                  );
                })
              )
            : h('p.muted', {}, T('Alles davon hast du in den letzten drei Monaten gespielt.', 'You have played all of these in the last three months.'))
        );
        pickSum();
      };
      draw();
      const old = l.filter(stale),
        oldB = old.reduce((a, x) => a + (x.size || 0), 0);
      out.replaceChildren(
        h(
          'div.figs',
          {},
          fig(T('Belegt durch Spiele', 'Used by games'), gb(total), games_(l.length)),
          old.length ? fig(T('Seit drei Monaten nicht gespielt', 'Not played for three months'), gb(oldB), games_(old.length)) : ''
        ),
        s.drives.length
          ? sect(
              T('Laufwerke', 'Drives'),
              h(
                'div.drives',
                {},
                s.drives.map(v => {
                  const u = v.total - v.free,
                    gsum = l.filter(x => x.drive === v.drive).reduce((a, x) => a + (x.size || 0), 0);
                  return h(
                    'div.drive',
                    {},
                    h('h3', {}, v.drive),
                    h(
                      'i',
                      {},
                      h('u', { style: { width: (gsum / v.total) * 100 + '%' } }),
                      h('s', { style: { width: (Math.max(0, u - gsum) / v.total) * 100 + '%' } })
                    ),
                    h(
                      'p.muted',
                      {},
                      T(
                        `${gb(gsum)} Spiele, ${gb(Math.max(0, u - gsum))} anderes, ${gb(v.free)} frei`,
                        X`${gb(gsum)} games, ${gb(Math.max(0, u - gsum))} other, ${gb(v.free)} free`
                      )
                    )
                  );
                })
              )
            )
          : '',
        twiceSect(l, gb, e => {
          DK.sel.add(id(e));
          DK.old = false;
          draw();
        }),
        h(
          'section.psec',
          {},
          h(
            'div.sect',
            {},
            h('h2', {}, T('Installierte Spiele', 'Installed games')),
            segment(
              [
                [false, T('Alle', 'All')],
                [true, T('Lange nicht gespielt', 'Not played lately')],
              ],
              DK.old,
              v => {
                DK.old = v;
                draw();
              }
            )
          ),
          list
        ),
        sumB
      );
    })
    .catch(e => out.replaceChildren(h('p.err', {}, String(e))));
}
const PB = { g: '' };

function pPics(box, d) {
  const out = h('div', {}, h('p.loading', {}, T('Suche Bilder …', 'Looking for screenshots …')));
  box.append(out);
  const run = fresh =>
    loadShots(fresh)
      .then(all => {
        const cnt = {};
        for (const s of all) cnt[s.key] = (cnt[s.key] || 0) + 1;
        if (!cnt[PB.g]) PB.g = '';
        const l = all.filter(s => !PB.g || s.key === PB.g);
        let n = 60;
        const grid = h('div.shots'),
          more = h('div.more');
        const draw = () => {
          grid.replaceChildren(...l.slice(0, n).map((_, i) => shotTile(l, i)));
          more.replaceChildren(
            l.length > n
              ? h(
                  'button.btn.pri',
                  {
                    onclick: () => {
                      n += 120;
                      draw();
                    },
                  },
                  T('Mehr zeigen', 'Show more')
                )
              : ''
          );
        };
        out.replaceChildren(
          h(
            'div.sect',
            { style: { 'margin-top': 0 } },
            h('h2', {}, T('Deine Bilder', 'Your screenshots'), h('small', {}, num(l.length))),
            h(
              'div.wtools',
              {},
              all.length
                ? h(
                    'select',
                    {
                      'aria-label': T('Spiel', 'Game'),
                      onchange: e => {
                        PB.g = e.target.value;
                        run();
                      },
                    },
                    h('option', { value: '' }, T('Alle Spiele', 'All games')),
                    Object.keys(cnt)
                      .sort()
                      .map(k => h('option', { value: k, selected: PB.g === k }, `${(d.by.get(k) || S.lib.find(g => g.key === k))?.title || k} (${cnt[k]})`))
                  )
                : '',
              h('button.btn.icon', { title: T('Neu suchen', 'Search again'), onclick: guard(() => run(true)) }, ico('sync'))
            )
          ),
          all.length
            ? grid
            : h(
                'p.muted',
                {},
                T(
                  'Noch keine Bilder gefunden. Leikora schaut bei Steam, in der Xbox Game Bar, bei NVIDIA und in den Ordnern deiner Spiele.',
                  'No screenshots found yet. Leikora looks in Steam, the Xbox Game Bar, NVIDIA and your game folders.'
                )
              ),
          more
        );
        draw();
      })
      .catch(e => out.replaceChildren(h('p.err', {}, String(e))));
  run();
}

function pDiary(box, d) {
  const out = h('div');
  box.append(out);
  const draw = () =>
    loadDiary()
      .then(a => {
        const l = a.filter(x => d.by.has(x.key)),
          per = group(
            l,
            x => x.key,
            x => x.mood
          )
            .filter(x => x.n > 1)
            .sort((a, b) => b.v / b.n - a.v / a.n)[0],
          mon = {};
        for (const x of l) (mon[dkey(x.at).slice(0, 7)] ||= []).push(x);
        out.replaceChildren(
          ...(l.length
            ? [
                h(
                  'div.figs',
                  {},
                  fig(T('Einträge', 'Entries'), num(l.length)),
                  fig(T('Meistens', 'Mostly'), MOOD()[Math.round(l.reduce((a, x) => a + x.mood, 0) / l.length)]),
                  per ? fig(T('Beste Laune bei', 'Best mood with'), d.by.get(per.t).title, null, () => go('game', per.t)) : ''
                ),
                ...Object.entries(mon).map(([m, e]) =>
                  sect(
                    new Date(m + '-15').toLocaleDateString(loc(), { month: 'long', year: 'numeric' }),
                    h(
                      'div.entries',
                      {},
                      e.map(x => diaryRow(x, d.by.get(x.key), draw, true))
                    )
                  )
                ),
              ]
            : [
                h(
                  'p.muted',
                  {},
                  T(
                    'Dein Tagebuch ist noch leer. Nach dem Spielen fragt Leikora kurz nach. Einträge gehen auch auf der Seite jedes Spiels.',
                    'Your diary is empty. Leikora asks briefly after you play. You can also add entries on each game’s page.'
                  )
                ),
              ]),
          opt(
            T('Nach dem Spielen fragen', 'Ask after playing'),
            T('Ab zehn Minuten Spielzeit.', 'After at least ten minutes of play.'),
            h('input', {
              type: 'checkbox',
              checked: S.set.diary_ask !== false,
              'aria-label': T('Nach dem Spielen fragen', 'Ask after playing'),
              onchange: e => save({ diary_ask: e.target.checked }),
            })
          )
        );
      })
      .catch(e => out.replaceChildren(h('p.err', {}, String(e))));
  draw();
}
