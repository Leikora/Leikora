const KINDS_ = [19, 21, 122, 9, 599, 597, 701, 699, 1664, 1774, 1625, 1667, 1743, 1666, 1716, 1662, 4328, 3799, 1752, 1628, 1645, 1698, 1687];
const BGROUPS = () => ({
  play: T('Spielen', 'Gaming'),
  wins: T('Erfolge', 'Achievements'),
  mix: T('Vielfalt', 'Variety'),
  time: T('Mit der Zeit', 'Over time'),
  care: T('Deine Sammlung pflegen', 'Looking after your collection'),
});

function badges(d) {
  const real = g => g.minutes >= 60 || (!g.minutes && !!(g.last || g.status === 'done')),
    tried = d.l.filter(real).sort((a, b) => b.minutes - a.minutes),
    done = d.l.filter(g => g.status === 'done' && (real(g) || (g.time && g.minutes >= g.time / 2))).sort((a, b) => (b.done_at || 0) - (a.done_at || 0)),
    long = g => g.minutes >= 2400 || g.time >= 2400,
    share = a => (a.platinum ? 1 : a.got / a.all),
    won = d.l
      .filter(g => g.ach?.length)
      .map(g => ({ g, a: g.ach.reduce((a, b) => (share(b) > share(a) ? b : a)), n: Math.max(...g.ach.map(a => a.got)) }))
      .sort((a, b) => b.n - a.n),
    big = won.filter(x => x.a.all >= 10),
    years = g => (g.last - (g.first || g.since || g.last)) / 31557600,
    split = (l, f) => {
      const m = new Map();
      for (const g of l) for (const k of f(g)) if (k) m.set(k, [...(m.get(k) || []), g]);
      return [...m].sort((a, b) => b[1].length - a[1].length);
    },
    kinds = split(tried, g => (g.facts?.t || []).slice(0, 5).filter(t => KINDS_.includes(t) && S.tags[t])),
    released = split(tried, g => [g.facts?.y]).sort((a, b) => a[0] - b[0]),
    homes = split(tried, g => [...new Set(g.entries.filter(e => e.playtime_min >= 60 || (!e.playtime_min && g.entries.length === 1)).map(e => e.platform))]),
    makers = split(tried, g => [g.facts?.d]).filter(x => x[1].length >= 3),
    counted = d.log.filter(x => x[4] === true || x[2] >= d.since),
    dayset = (f, shift = 0) => new Set(counted.filter(x => x[4] && x[4] !== 3 && f(x)).map(x => dkey(x[2] - shift))).size,
    clock = (at, m, a, b) => {
      const s = new Date(at * 1000),
        from = s.getHours() + s.getMinutes() / 60,
        to = from + m / 60;
      return [0, 24].some(o => from < b + o && to > a + o);
    },
    weeks = new Set(counted.map(x => Math.floor((Date.parse(dkey(x[2]) + 'T12:00') / 864e5 + 3) / 7))).size,
    notes = new Set((S.diary || []).filter(x => d.by.has(x.key)).map(x => x.key + dkey(x.at))).size,
    rated = tried.filter(g => g.rating),
    names = l => l.map(x => x[0]).join(', '),
    kept = S.set.badges || {};
  const g = (n, de, en) => T(`${games_(n)} ${de}`, en);
  const own = T(
    'Zählt nur, was Leikora selbst mitbekommt, bei allen also ab dem ersten Start.',
    'Counts only what Leikora sees itself, so everyone starts from zero.'
  );
  return [
    {
      id: 'hours',
      in: 'play',
      name: T('Dauerbrenner', 'Marathoner'),
      steps: [25, 150, 500, 1500],
      v: tried.reduce((a, x) => a + Math.min(100, x.minutes / 60), 0),
      goal: n => T(`${num(n)} Stunden spielen`, X`Play ${num(n)} hours`),
      rule: T(
        'Je Spiel zählen höchstens 100 Stunden. Ein einziges Dauerspiel oder ein vergessener Client reicht also nicht.',
        'At most 100 hours count per game, so one endless game or a client left running is not enough.'
      ),
      l: tried,
    },
    {
      id: 'tried',
      in: 'play',
      name: T('Entdecker', 'Explorer'),
      steps: [10, 40, 100, 250],
      v: tried.length,
      goal: n => g(n, 'richtig ausprobieren', X`Properly try ${games_(n)}`),
      rule: T('Ein Spiel zählt ab einer Stunde. Wie viele du besitzt, ist egal.', 'A game counts from one hour. How many you own does not matter.'),
      l: tried,
    },
    {
      id: 'loyal',
      in: 'play',
      name: T('Treue Seele', 'Loyal'),
      steps: [1, 5, 15, 30],
      v: tried.filter(x => x.minutes >= 3000).length,
      goal: n => g(n, 'über 50 Stunden spielen', X`Play ${games_(n)} for over 50 hours`),
      rule: T('Zählt jedes Spiel ab 50 Stunden Spielzeit.', 'Counts every game with at least 50 hours of playtime.'),
      l: tried.filter(x => x.minutes >= 3000),
    },
    {
      id: 'done',
      in: 'play',
      name: T('Abspann', 'Credits'),
      steps: [1, 10, 30, 75],
      v: done.length,
      goal: n => g(n, 'durchspielen', X`Finish ${games_(n)}`),
      rule: T(
        'Du markierst Spiele selbst als durchgespielt. Sie zählen, wenn du mindestens eine Stunde oder die halbe übliche Dauer gespielt hast. Liefert die Plattform keine Spielzeit, glaubt Leikora dir.',
        'You mark games as finished yourself. They count once you played for an hour or half the usual length. If the platform reports no playtime, Leikora takes your word for it.'
      ),
      l: done,
    },
    {
      id: 'epic',
      in: 'play',
      name: T('Langer Atem', 'Long haul'),
      steps: [1, 3, 8, 20],
      v: done.filter(long).length,
      goal: n => g(n, 'mit mindestens 40 Stunden durchspielen', X`Finish ${games_(n)} of at least 40 hours`),
      rule: T(
        'Zählt durchgespielte Spiele, in denen du selbst mindestens 40 Stunden verbracht hast oder die üblicherweise so lange dauern.',
        'Counts finished games you spent at least 40 hours in yourself, or that usually take that long.'
      ),
      l: done.filter(long),
    },
    {
      id: 'short',
      in: 'play',
      name: T('Kurz und gut', 'Short and sweet'),
      steps: [1, 5, 15, 40],
      v: done.filter(x => x.time && x.time <= 480).length,
      goal: n => g(n, 'bis 8 Stunden Länge durchspielen', X`Finish ${games_(n)} of 8 hours or less`),
      rule: T(
        'Das Gegenstück zum langen Atem, für alle mit wenig Zeit: durchgespielte Spiele, die üblicherweise höchstens 8 Stunden dauern.',
        'The counterpart to the long haul, for people with little time: finished games that usually take 8 hours at most.'
      ),
      l: done.filter(x => x.time && x.time <= 480),
    },
    {
      id: 'trophies',
      in: 'wins',
      name: T('Trophäenjäger', 'Trophy hunter'),
      steps: [50, 300, 1000, 3000],
      v: won.reduce((a, x) => a + Math.min(50, x.n), 0),
      goal: n => T(`${num(n)} Erfolge holen`, X`Earn ${num(n)} achievements`),
      rule: T(
        'Je Spiel zählen höchstens 50 Erfolge, doppelte Versionen nur einmal. Spiele, die mit Tausenden Erfolgen um sich werfen, bringen keinen Vorteil.',
        'At most 50 achievements count per game, and duplicate copies only once. Games that hand out thousands give no advantage.'
      ),
      l: won.filter(x => x.n).map(x => x.g),
    },
    {
      id: 'half',
      in: 'wins',
      name: T('Gründlich', 'Thorough'),
      steps: [2, 10, 30, 75],
      v: big.filter(x => share(x.a) >= 0.5).length,
      goal: n => T(`In ${num(n)} Spielen die Hälfte der Erfolge holen`, X`Earn half the achievements in ${games_(n)}`),
      rule: T(
        'Zählt Spiele mit mindestens zehn Erfolgen, in denen du die Hälfte oder mehr hast.',
        'Counts games with at least ten achievements where you have half or more.'
      ),
      l: big.filter(x => share(x.a) >= 0.5).map(x => x.g),
    },
    {
      id: 'perfect',
      in: 'wins',
      name: T('Perfektionist', 'Perfectionist'),
      steps: [1, 5, 15, 40],
      v: big.filter(x => share(x.a) >= 1).length,
      goal: n => T(`In ${num(n)} ${n === 1 ? 'Spiel' : 'Spielen'} alle Erfolge holen`, X`Earn every achievement in ${games_(n)}`),
      rule: T(
        'Zählt Spiele mit mindestens zehn Erfolgen. Bei PlayStation genügt die Platintrophäe, auch wenn später Zusatzinhalte dazukamen.',
        'Counts games with at least ten achievements. On PlayStation the platinum trophy is enough, even if add-ons came later.'
      ),
      l: big.filter(x => share(x.a) >= 1).map(x => x.g),
    },
    {
      id: 'kinds',
      in: 'mix',
      name: T('Allesspieler', 'All-rounder'),
      steps: [4, 8, 13, 18],
      v: kinds.length,
      goal: n => T(`${num(n)} Genres spielen`, X`Play ${num(n)} genres`),
      rule: T(
        `Zählt ${KINDS_.length} Genres, sobald du in einem davon ein Spiel eine Stunde gespielt hast.`,
        X`Counts ${KINDS_.length} genres once you have played a game in one of them for an hour.`
      ),
      has: kinds.map(x => S.tags[x[0]]).join(', '),
    },
    {
      id: 'years',
      in: 'mix',
      name: T('Zeitreisender', 'Time traveller'),
      steps: [4, 10, 18, 26],
      v: released.length,
      goal: n => T(`Spiele aus ${num(n)} Jahrgängen spielen`, X`Play games from ${num(n)} release years`),
      rule: T(
        'Zählt die verschiedenen Erscheinungsjahre der Spiele, die du gespielt hast. Alt und neu sind gleich viel wert.',
        'Counts the different release years among the games you played. Old and new are worth the same.'
      ),
      has: names(released),
    },
    {
      id: 'homes',
      in: 'mix',
      name: T('Grenzgänger', 'Traveller'),
      steps: [2, 3, 5, 7],
      v: homes.length,
      goal: n => T(`Auf ${num(n)} Plattformen spielen`, X`Play on ${num(n)} platforms`),
      rule: T(
        'Zählt Plattformen, auf denen du mindestens ein Spiel eine Stunde gespielt hast. Ein Konto zu verbinden reicht nicht.',
        'Counts platforms where you played at least one game for an hour. Connecting an account is not enough.'
      ),
      has: homes.map(x => P(x[0]).name).join(', '),
    },
    {
      id: 'makers',
      in: 'mix',
      name: T('Stammkunde', 'Studio fan'),
      steps: [1, 4, 10, 20],
      v: makers.length,
      goal: n => T(`Von ${plural(n, 'Studio', 'Studios')} je drei Spiele spielen`, X`Play three games each from ${N(n, '', '', 'studio', 'studios')}`),
      rule: T(
        'Zählt Studios, von denen du mindestens drei Spiele je eine Stunde gespielt hast.',
        'Counts studios with at least three games you played for an hour each.'
      ),
      has: names(makers),
    },
    {
      id: 'coop',
      in: 'mix',
      name: T('Mitspieler', 'Team player'),
      steps: [3, 10, 25, 60],
      v: tried.filter(x => plays(x, COOP)).length,
      goal: n => g(n, 'mit Koop-Modus spielen', X`Play ${games_(n)} with a co-op mode`),
      rule: T(
        'Zählt Spiele mit Koop-Modus ab einer Stunde. Ob du allein oder zu zweit gespielt hast, verrät keine Plattform.',
        'Counts games with a co-op mode from one hour. No platform tells whether you played alone or together.'
      ),
      l: tried.filter(x => plays(x, COOP)),
    },
    {
      id: 'regular',
      in: 'time',
      name: T('Stammgast', 'Regular'),
      steps: [4, 13, 26, 52],
      v: weeks,
      goal: n => T(`In ${num(n)} Wochen spielen`, X`Play in ${num(n)} different weeks`),
      rule:
        T(
          'Ein Tag in der Woche genügt, und Pausen kosten nichts. Es muss keine Serie sein.',
          'One day a week is enough and breaks cost nothing. It does not have to be a streak.'
        ) +
        ' ' +
        own,
    },
    {
      id: 'old',
      in: 'time',
      name: T('Alte Liebe', 'Old flame'),
      steps: [1, 4, 12, 25],
      v: tried.filter(x => years(x) >= 3).length,
      goal: n => g(n, 'nach drei Jahren noch spielen', X`Still play ${games_(n)} after three years`),
      rule: T(
        'Zählt Spiele, bei denen zwischen dem ersten und dem letzten Spielen mindestens drei Jahre liegen. Kennt die Plattform den ersten Start nicht, gilt das Kaufdatum.',
        'Counts games with at least three years between first and last play. If the platform does not know the first start, the purchase date is used.'
      ),
      l: tried.filter(x => years(x) >= 3).sort((a, b) => years(b) - years(a)),
    },
    {
      id: 'night',
      in: 'time',
      name: T('Nachteule', 'Night owl'),
      steps: [1, 5, 15, 40],
      v: dayset(x => clock(x[2], x[3], 23, 28) || clock(x[2], x[3], -1, 4), 5 * 3600),
      goal: n => T(`In ${plural(n, 'Nacht', 'Nächten')} spielen`, X`Play on ${N(n, '', '', 'night', 'nights')}`),
      rule:
        T(
          'Zählt Nächte zwischen 23 und 4 Uhr. Wie lange, ist egal, durchmachen bringt also nichts.',
          'Counts nights between 11 pm and 4 am. How long does not matter, so staying up gains nothing.'
        ) +
        ' ' +
        own,
    },
    {
      id: 'morning',
      in: 'time',
      name: T('Frühaufsteher', 'Early bird'),
      steps: [1, 5, 15, 40],
      v: dayset(x => clock(x[2], x[3], 5, 9)),
      goal: n => T(`An ${plural(n, 'Morgen', 'Morgen')} spielen`, X`Play on ${N(n, '', '', 'morning', 'mornings')}`),
      rule:
        T(
          'Das Gegenstück zur Nachteule: Tage, an denen du zwischen 5 und 9 Uhr gespielt hast.',
          'The counterpart to the night owl: days on which you played between 5 and 9 am.'
        ) +
        ' ' +
        own,
    },
    {
      id: 'critic',
      in: 'care',
      name: T('Kritiker', 'Critic'),
      steps: [3, 15, 50, 120],
      v: rated.length,
      goal: n => g(n, 'bewerten', X`Rate ${games_(n)}`),
      rule: T(
        'Zählt deine Sterne nur bei Spielen, die du mindestens eine Stunde gespielt hast.',
        'Your stars count only for games you played for at least an hour.'
      ),
      l: rated.sort((a, b) => b.rating - a.rating),
    },
    {
      id: 'diary',
      in: 'care',
      name: T('Chronist', 'Chronicler'),
      steps: [1, 10, 40, 100],
      v: notes,
      goal: n => T(`${plural(n, 'Tagebucheintrag', 'Tagebucheinträge')} schreiben`, X`Write ${N(n, '', '', 'diary entry', 'diary entries')}`),
      rule: T('Je Spiel und Tag zählt ein Eintrag.', 'One entry counts per game and day.'),
    },
  ].map(b => {
    const now_ = b.steps.filter(x => b.v >= x).length,
      lv = Math.max(now_, kept[b.id]?.lv || 0),
      next = b.steps[Math.min(lv, 3)];
    return { ...b, lv, next, text: b.goal(next), at: kept[b.id]?.at || [], p: lv > 3 ? 100 : Math.min(100, (b.v / next) * 100) };
  });
}
const stand = b => T(`${num(Math.floor(b.v))} von ${num(b.next)}`, X`${num(Math.floor(b.v))} of ${num(b.next)}`);
const badgeCard = b =>
  h(
    'button.badge',
    { class: b.lv ? 'l' + b.lv : 'nil', onclick: () => badgeInfo(b) },
    h('div.medal', { style: { '--p': b.p + '%' } }, h('b', {}, b.lv || '')),
    h(
      'div',
      {},
      h('b', {}, b.name),
      h('span.muted', {}, b.lv > 3 ? T('Höchste Stufe erreicht', 'Highest level reached') : b.text),
      b.lv < 4 && h('small.muted', {}, stand(b))
    )
  );

function badgeInfo(b) {
  const l = (b.l || []).slice(0, 6);
  const d = dialog(
    b.name,
    h(
      'div.binfo',
      {},
      h('p', {}, b.rule),
      h(
        'ol',
        {},
        b.steps.map((n, i) => {
          const got = i < b.lv,
            at = b.at[i];
          return h(
            'li',
            { class: got ? 'got' : '' },
            h('i', {}, got ? ico('check') : i + 1),
            h('span', {}, b.goal(n)),
            h('small.muted', {}, got ? (at ? day(at) : T('geschafft', 'done')) : i === b.lv ? stand(b) : '')
          );
        })
      ),
      b.has && h('p.muted', {}, T('Dabei sind: ', 'So far: ') + b.has),
      l.length > 0 &&
        h(
          'h3',
          {},
          b.l.length > 6 ? T(`Dazu zählen ${b.l.length} Spiele, zum Beispiel`, X`${games_(b.l.length)} count, such as`) : T('Dazu zählen', 'These count')
        ),
      l.length > 0 &&
        h(
          'div.minis',
          {},
          l.map(g =>
            mini(g, hours(g.minutes), () => {
              d.close();
              go('game', g.key);
            })
          )
        )
    ),
    [[T('Schließen', 'Close')]]
  );
  d.classList.add('wide');
}
const levels = l => l.reduce((a, b) => a + b.lv, 0);

function badgeTeaser(d) {
  const l = badges(d),
    near = l.filter(b => b.lv < 4).sort((a, b) => b.p - a.p);
  return h(
    'section.psec',
    {},
    h(
      'div.sect',
      {},
      h('h2', {}, T('Abzeichen', 'Badges'), h('small', {}, T(`${levels(l)} von ${l.length * 4} Stufen`, X`${levels(l)} of ${l.length * 4} levels`))),
      h('button.btn', { onclick: () => go('profile', 'badges') }, T('Alle ansehen', 'See all'))
    ),
    near.length > 0 && h('p.muted', {}, T('Das schaffst du als Nächstes:', 'Next within reach:')),
    h('div.badges', {}, (near.length ? near : l).slice(0, 4).map(badgeCard))
  );
}

function pBadges(box, d) {
  const l = badges(d),
    n = levels(l);
  box.append(
    h(
      'div.figs',
      {},
      fig(T('Stufen', 'Levels'), T(`${n} von ${l.length * 4}`, X`${n} of ${l.length * 4}`)),
      fig(T('Angefangen', 'Started'), T(`${l.filter(b => b.lv).length} von ${l.length}`, X`${l.filter(b => b.lv).length} of ${l.length}`)),
      fig(T('Ganz oben', 'At the top'), num(l.filter(b => b.lv > 3).length))
    ),
    h(
      'p.muted',
      { style: { 'max-width': '760px', 'margin-bottom': '34px' } },
      T(
        'Hier zählt, was du spielst, nicht was du kaufst. Eine erreichte Stufe behältst du, auch wenn du ein Konto trennst oder ein Spiel ausblendest. Klick auf ein Abzeichen zeigt, wie es zählt.',
        'What counts is what you play, not what you buy. A level you reached stays yours, even if you disconnect an account or hide a game. Click a badge to see how it counts.'
      )
    ),
    ...Object.entries(BGROUPS()).map(([k, t]) => sect(t, h('div.badges', {}, l.filter(b => b.in === k).map(badgeCard))))
  );
}

async function checkBadges() {
  if (!S.lib.length || S.judging) return;
  S.judging = true;
  try {
    await judge();
  } finally {
    S.judging = false;
  }
}
async function judge() {
  await loadDiary();
  const old = S.set.badges,
    fresh = [],
    keep = { ...old };
  for (const b of badges(facts())) {
    const had = old?.[b.id]?.lv || 0;
    if (b.lv <= had) continue;
    const at = [...(old?.[b.id]?.at || [])];
    for (let i = had; i < b.lv; i++) at[i] = old ? Math.floor(now()) : 0;
    keep[b.id] = { lv: b.lv, at };
    fresh.push(b);
  }
  if (old && !fresh.length) return;
  await save({ badges: keep });
  if (old)
    await api('badge', {
      title:
        fresh.length === 1
          ? T(`Abzeichen „${fresh[0].name}“, Stufe ${fresh[0].lv}`, X`Badge “${fresh[0].name}”, level ${fresh[0].lv}`)
          : T('Neue Abzeichen', 'New badges'),
      text: fresh.length === 1 ? fresh[0].goal(fresh[0].steps[fresh[0].lv - 1]) : fresh.map(b => `${b.name} ${b.lv}`).join(', '),
    });
}
