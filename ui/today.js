const MOODS = () => ({
  any: [T('Egal, überrasch mich', 'Surprise me')],
  calm: [T('Entspannen', 'Relax'), [1654, 97376, 4726, 87918, 599, 597, 12472, 5350], T('Entspannt', 'Relaxing')],
  action: [T('Action', 'Action'), [19, 3993, 1774, 1646, 1773, 1775, 1625], T('Viel los', 'Action-packed')],
  story: [T('Geschichte erleben', 'A good story'), [1742, 122, 21, 1698, 1684, 3942], T('Starke Geschichte', 'Story-rich')],
  think: [T('Knobeln und planen', 'Think and plan'), [1664, 9, 1677, 1741, 1666, 1676, 12472], T('Was zum Tüfteln', 'Something to think about')],
  scary: [T('Gruseln', 'Get scared'), [1667], T('Schaurig', 'Spooky')],
  race: [T('Rennen und Sport', 'Racing and sports'), [699, 701], T('Tempo', 'Fast-paced')],
  friends: [T('Mit anderen', 'With others'), null, T('Geht gemeinsam', 'Playable together')],
});
const Q = { time: 90, mood: 'any', only: 'all', seen: [] };

const isDemo = g => !!g.facts?.demo || /(^|[\s([:–-])demo(version)?[)\]]?$/i.test(g.title.trim());

function suit(g) {
  if (['done', 'dropped'].includes(g.status) || g.hidden || !best(g)) return null;
  if (Q.only === 'demo' ? !isDemo(g) : !S.set.today_demos && isDemo(g)) return null;
  let s = Math.random() * 1.6;
  const why = [],
    m = MOODS()[Q.mood],
    rest = left(g),
    st = statusOf(g);
  if (Q.only === 'installed' && !g.installed) return null;
  if (Q.only === 'fresh' && st !== 'fresh') return null;
  if (Q.only === 'going' && !['started', 'playing'].includes(st)) return null;
  if (Q.mood === 'friends') {
    if (!plays(g, MULTI)) return null;
    s += 1;
    why.push(m[2]);
  } else if (m[1]) {
    const i = g.facts?.t?.findIndex(t => m[1].includes(t)) ?? -1;
    if (i < 0) return null;
    s += 3 - i * 0.4;
    why.push(m[2]);
  }
  if (st === 'playing') {
    s += 1.5;
    why.push(T('Da bist du gerade dran', 'You are in the middle of it'));
  } else if (st === 'planned') {
    s += 1.2;
    why.push(T('Von dir vorgemerkt', 'You marked it as up next'));
  } else if (st === 'fresh') {
    s += 0.5;
    why.push(T('Noch nie gespielt', 'Never played so far'));
  } else if (g.last && g.last < now() - 200 * 86400)
    why.push(T('Zuletzt gespielt: ', 'Last played: ') + new Date(g.last * 1000).toLocaleDateString(loc(), { month: 'long', year: 'numeric' }));
  if (g.installed) {
    s += 1.1;
    why.push(T('Schon installiert', 'Already installed'));
  }
  if (rest != null && rest > 0) {
    if (rest <= Q.time * 1.15) {
      s += 2;
      why.push(T(`Noch etwa ${hours(rest)}, heute zu schaffen`, X`About ${hours(rest)} left, doable today`));
    } else if (Q.time <= 60 && rest > 1800) s -= 0.6;
    else if (Q.time >= 180 && rest > 600) s += 0.5;
  }
  if (Q.time <= 60 && has(g, 597, 1773, 3959, 1716, 1664, 699, 1621, 1666, 1752)) {
    s += 0.9;
    why.push(T('Gut für zwischendurch', 'Good for a quick round'));
  }
  if (g.rating >= 4) {
    s += 0.5;
    why.push(T('Von dir gut bewertet', 'You rated it highly'));
  }
  if (g.favorite) s += 0.4;
  if (Q.seen.includes(g.key)) s -= 6;
  return { g, s, why };
}

const DEMO_ASK = { calm: ['cozy'], action: ['action'], story: ['story'], think: ['puzzle', 'strategy'], scary: ['horror'], race: ['racing', 'sports'] };
const demoPool = {};
const shopDemos = mood =>
  (demoPool[mood] ||= (async () => {
    const f = { ...B0, demo: true, mode: mood === 'friends' ? 'multi' : '' },
      runs = (DEMO_ASK[mood] || ['']).flatMap(genre => [catalogRun({ ...f, genre }).next(100), catalogRun({ ...f, genre, sort: 'new' }).next(40)]),
      l = [...new Map((await Promise.all(runs)).flatMap(r => r.list).map(i => [norm(i.title), i])).values()],
      you = tasteOf();
    if (!l.length) delete demoPool[mood];
    return you ? rankFor(you, l) : l;
  })().catch(e => {
    delete demoPool[mood];
    throw e;
  }));
const suitDemo = (i, n, l) => {
  const key = 'demo:' + norm(i.title),
    m = MOODS()[Q.mood],
    why = [Q.mood === 'any' ? null : m[2]];
  if (owned(i.title)) return null;
  let s = Math.random() * 1.6 + 2 * (1 - n / l.length);
  if (i.fits?.length) why.push(T('Dein Geschmack: ', 'Your taste: ') + i.fits.slice(0, 2).join(', '));
  if (wishOf(i)) {
    s += 1.5;
    why.push(T('Auf deiner Wunschliste', 'On your wishlist'));
  }
  if (i.date > now() - 30 * 86400 && i.on?.[0].p !== 'nintendo') why.push(T('Neue Demo', 'New demo'));
  if (i.soon) why.push(T('Spiel kommt noch', 'Game not out yet'));
  if (Q.seen.includes(key)) s -= 6;
  return { i, key, s, why: why.filter(Boolean) };
};
function demoArt(i) {
  const box = h('div.art', {}, pic(imgs(i), ph));
  box.firstChild.classList.add('low');
  api('hero', { title: i.title, steam: String(i.steam || '') })
    .then(u => {
      if (!safeImg(u)) return;
      const e = h('img', { alt: '', draggable: false });
      e.onload = () => box.replaceChildren(e);
      e.src = fleeting(safeImg(u));
    })
    .catch(() => {});
  return box;
}

function today(main, _, top) {
  const out = h('div.pick'),
    toggle = h('div'),
    sc = h(
      'div.scroll',
      {},
      h(
        'div.page',
        {},
        h('h1', {}, T('Was spiele ich heute?', 'What should I play today?')),
        h(
          'div.ask',
          {},
          h(
            'div',
            {},
            h('h3', {}, T('So viel Zeit habe ich', 'I have this much time')),
            segment(
              [
                [30, '30 min'],
                [60, '1 h'],
                [90, T('1,5 h', '1.5 h')],
                [180, '3 h'],
                [360, T('Den ganzen Abend', 'All evening')],
              ],
              Q.time,
              v => {
                Q.time = v;
                Q.seen = [];
                roll();
              }
            )
          ),
          h(
            'div',
            {},
            h('h3', {}, T('Danach ist mir', 'I am in the mood for')),
            segment(
              Object.entries(MOODS()).map(([k, [t]]) => [k, t]),
              Q.mood,
              v => {
                Q.mood = v;
                Q.seen = [];
                roll();
              }
            )
          ),
          h(
            'div',
            {},
            h('h3', {}, T('Auswahl', 'Choose from')),
            segment(
              [
                ['all', T('Alle Spiele', 'All games')],
                ['installed', T('Nur installierte', 'Installed')],
                ['fresh', T('Nie gespielte', 'Never played')],
                ['going', T('Angefangene', 'Started')],
                ['demo', T('Demos', 'Demos')],
              ],
              Q.only,
              v => {
                Q.only = v;
                Q.seen = [];
                drawSwitch();
                roll();
              }
            ),
            toggle
          )
        ),
        out
      )
    );
  const drawSwitch = () => {
    const demo = Q.only === 'demo',
      key = demo ? 'demo_shops' : 'today_demos';
    toggle.replaceChildren(
      h(
        'label.fcheck',
        {},
        h('input', {
          type: 'checkbox',
          checked: demo ? S.set[key] !== false : !!S.set[key],
          onchange: async e => {
            await save({ [key]: e.target.checked });
            Q.seen = [];
            roll();
          },
        }),
        demo ? T('Auch Demos, die nicht in meiner Bibliothek sind', 'Also demos that are not in my library') : T('Demos einbeziehen', 'Include demos')
      )
    );
  };
  const nothing = t => {
    light();
    out.replaceChildren(h('p.muted', { role: 'status' }, t));
  };
  const big = { style: { 'min-height': '54px' } };
  const other = () => h('button.btn', { ...big, onclick: roll }, ico('dice'), T('Etwas anderes', 'Something else'));
  const demoBtn = i => {
    const p = i.steam ? 'steam' : i.on?.[0].p;
    return h(
      'button.btn.pri',
      { ...big, onclick: guard(() => api('buy', { url: i.steam ? steamPage(i.steam) : i.demo_url })) },
      T(`Demo bei ${P(p).name} holen`, X`Get the demo at ${P(p).name}`)
    );
  };
  let turn = 0;
  const roll = async () => {
    const me = ++turn;
    let shop = [],
      bad = '';
    if (Q.only === 'demo' && S.set.demo_shops !== false) {
      if (!catalog().some(s => ['steam', 'gog', 'nintendo'].includes(s)))
        bad = T(
          'Demos aus Stores gibt es, sobald Steam, GOG oder Nintendo verbunden ist.',
          'Demos from stores appear once Steam, GOG or Nintendo is connected.'
        );
      else {
        const slow = setTimeout(() => me === turn && nothing(T('Suche Demos in den Stores …', 'Looking for demos in the stores …')), 150);
        shop = await shopDemos(Q.mood).catch(e => ((bad = String(e?.message || e)), []));
        clearTimeout(slow);
        if (me !== turn || !sc.isConnected) return;
      }
    }
    const l = [...S.lib.map(suit), ...shop.map(suitDemo)].filter(Boolean).sort((a, b) => b.s - a.s);
    if (!l.length)
      return nothing(
        bad ||
          (Q.only === 'demo'
            ? T('Dazu gibt es gerade keine Demo. Wähle eine andere Stimmung.', 'There is no demo for this right now. Try another mood.')
            : S.lib.some(g => g.facts?.t)
              ? T('Dazu passt gerade nichts. Wähle eine andere Stimmung oder mehr Spiele.', 'Nothing fits right now. Try another mood or a wider selection.')
              : T(
                  'Leikora lädt die Genres deiner Spiele noch. Das dauert nach dem ersten Abgleich ein paar Minuten.',
                  'Leikora is still loading genres for your games. This takes a few minutes after the first sync.'
                ))
      );
    const { g, i, key, why } = l[0],
      rest = l.slice(1, 7),
      own = rest.filter(x => x.g),
      shops = rest.filter(x => x.i);
    Q.seen = [...Q.seen, key || g.key].slice(-40);
    light(g ? [...heroes(g), ...covers(g)] : imgs(i));
    out.replaceChildren(
      h(
        'section.show.game.today',
        {},
        g ? h('div.art', {}, artwork(g)) : demoArt(i),
        h('h1.title', { style: sized((g || i).title) }, (g || i).title),
        h(
          'div.tags',
          {},
          why.map(w => h('span.tag', {}, w))
        ),
        h(
          'div.do',
          {},
          g ? startBtn(g) : demoBtn(i),
          other(),
          h('button.btn', { ...big, onclick: () => (g ? go('game', g.key) : go('detail', pickHit(i))) }, T('Details', 'Details')),
          g?.time ? h('div.stat', {}, T('Dauert etwa', 'Takes about'), h('b', {}, hours(g.time))) : null
        )
      ),
      rest.length ? h('h2.sect', {}, T('Passt auch', 'Also a good fit')) : '',
      own.length
        ? h(
            'div.grid',
            {},
            own.map(x => card(x.g))
          )
        : '',
      shops.length
        ? h(
            'div.tiles',
            {},
            shops.map(x => tile(x.i))
          )
        : ''
    );
  };
  drawSwitch();
  main.replaceChildren(sc);
  roll();
  sc.scrollTop = top || 0;
}
