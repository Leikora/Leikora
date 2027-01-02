const SCENE = { last: {} };
const appOf = g => String(g.steam || g.entries?.find(e => e.platform === 'steam')?.id || '');
const loadWide = u =>
  new Promise(f => {
    const e = h('img', { alt: '', draggable: false });
    e.onload = () => f(e.naturalWidth >= 900 && e.naturalWidth > e.naturalHeight * 1.4 ? e : null);
    e.onerror = () => f(null);
    e.src = local(u);
  });
const mixed_ = l =>
  l
    .map(x => [Math.random(), x])
    .sort((a, b) => a[0] - b[0])
    .map(x => x[1]);

async function scene(sc, place, games, inOrder) {
  const at = hist[pos],
    show = async (u, title) => {
      const e = safeImg(u) && (await loadWide(u));
      if (!e || !sc.isConnected) return false;
      sc.classList.add('stagey');
      sc.querySelector(':scope>.scene')?.remove();
      sc.prepend(h('div.art.behind.scene', { class: SCENE.url === u ? 'still' : '', 'aria-hidden': 'true' }, e));
      if (!inOrder) at.scene = [u, title];
      [SCENE.url, SCENE.last[place]] = [u, title];
      light([u]);
      return true;
    };
  if (!inOrder && at.scene && (await show(...at.scene))) return;
  const old = SCENE.last[place],
    list = inOrder ? games : mixed_(games).sort((a, b) => (a.title === old) - (b.title === old));
  for (const g of list.slice(0, 15)) {
    const steam = appOf(g);
    for (const f of [() => g.urls || [], () => api('heroes', { title: g.title, steam })])
      for (const u of await Promise.resolve(f()).catch(() => [])) {
        if (!sc.isConnected) return;
        if (await show(u, g.title)) return;
      }
  }
  if (sc.isConnected) light();
}

const WIDE = new Map();
const wideOf = async g => {
  const k = norm(g.title),
    steam = appOf(g),
    own = [g.large, ...imgs(g)].map(safeImg).filter(Boolean);
  if (WIDE.has(k)) return { u: WIDE.get(k) };
  for (const f of [
    () => api('heroes', { title: g.title, steam }),
    () => own,
    async () => {
      const d = await api('store_detail', g.entries ? { title: g.title, steam } : pickHit(g));
      return [d.background, ...(d.shots || []).slice(0, 3).map(s => s.full)];
    },
  ])
    for (const u of await Promise.resolve(f()).catch(() => []))
      if (safeImg(u) && (await loadWide(u))) {
        WIDE.set(k, u);
        return { u };
      }
  return own[0] ? { u: own[0], low: true } : null;
};
function follow(sc) {
  const known = new Map(),
    box = h('div.art.behind.scene', { 'aria-hidden': 'true' });
  let turn = 0,
    on;
  const find_ = g => {
    const k = norm(g.title);
    if (!known.has(k)) known.set(k, wideOf(g));
    return known.get(k);
  };
  const leave = e => {
    e.classList.add('out');
    setTimeout(() => e.remove(), 1300);
  };
  return async (g, next) => {
    const me = ++turn,
      a = await find_(g);
    if (me !== turn || !sc.isConnected) return;
    if (on !== a?.u) {
      const e = a && !a.low && h('img', { alt: '', draggable: false, src: local(a.u) });
      if (e) await e.decode().catch(() => {});
      if (me !== turn || !sc.isConnected) return;
      if (!box.isConnected) {
        sc.classList.add('stagey');
        sc.prepend(box);
      }
      box.querySelectorAll('.lay:not(.out)').forEach(leave);
      if (e) box.append(h('div.lay', { class: SCENE.url === a.u ? 'still' : '' }, e));
      on = a?.u;
      SCENE.url = on;
      light(on ? [on] : []);
    }
    if (next) find_(next);
  };
}

async function wideArts(grid, g, use, own = heroes(g), kind = 'hero') {
  const wide_ = kind === 'hero',
    turn = (grid.turn = {}),
    mine_ = [...new Set(own.map(safeImg).filter(Boolean))],
    one = (u, t, by) =>
      h(
        'button',
        { type: 'button', class: wide_ ? 'w' : '', title: by ? T('von ', 'by ') + by : '', onclick: () => use(u) },
        pic([t || u], () => '')
      );
  grid.replaceChildren(...mine_.map(u => one(u)), h('p.loading', {}, T('Suche Bilder …', 'Looking for artwork …')));
  try {
    const r = await api('artwork', { title: g.title, steam: appOf(g), kind });
    if (grid.turn !== turn) return;
    grid.replaceChildren(
      ...mine_.map(u => one(u)),
      ...r.map(i => one(i.url, i.thumb, i.by)),
      mine_.length + r.length
        ? ''
        : h(
            'p.muted',
            {},
            T(
              'Zu diesem Titel gibt es keine Bilder. Wähle eine Datei oder trage eine Adresse ein.',
              'No artwork found for this title. Choose a file or enter an address.'
            )
          )
    );
  } catch (e) {
    if (grid.turn === turn) grid.lastChild.replaceWith(h('p.err', {}, String(e)));
  }
}

function profileArt() {
  const box = h('div'),
    set = guard(async v => {
      await save({ profile_art: v });
      d.close();
      again();
    });
  const games = () => {
    const list = h('div.arts.tall_'),
      q = h('input', { type: 'search', placeholder: T('Spiel suchen', 'Find a game'), 'aria-label': T('Spiel suchen', 'Find a game'), oninput: () => draw() }),
      all = S.lib.filter(g => !g.hidden).sort((a, b) => (b.minutes || 0) - (a.minutes || 0));
    const draw = () => {
      const k = q.value.trim().toLowerCase(),
        l = all.filter(g => g.title.toLowerCase().includes(k));
      list.replaceChildren(
        ...l.slice(0, 80).map(g =>
          h(
            'button',
            { type: 'button', title: g.title, onclick: () => arts(g) },
            pic([boxOf(g)[0], ...covers(g)], () => h('div.nocover', { style: colorOf(g) }, g.title))
          )
        ),
        l.length ? '' : h('p.muted', {}, T('Kein Spiel heißt so.', 'No game has this name.'))
      );
    };
    draw();
    box.replaceChildren(h('p.muted', {}, T('Aus welchem Spiel soll das Bild sein?', 'Which game should the picture come from?')), find(q), list);
    q.focus();
  };
  const arts = g => {
    const grid = h('div.arts');
    box.replaceChildren(
      h('div.arow', {}, h('button.btn', { type: 'button', onclick: games }, ico('back'), T('Anderes Spiel', 'Another game')), h('b', {}, g.title)),
      grid
    );
    box.querySelector('.btn').focus();
    wideArts(grid, g, u => set({ title: g.title, key: g.key, url: u.startsWith('data:') ? null : u }));
  };
  const d = dialog(T('Hintergrund im Profil', 'Profile background'), box, [
    [T('Kein Bild', 'No picture'), () => set('none')],
    [T('Automatisch', 'Automatic'), () => set(null)],
    [T('Abbrechen', 'Cancel')],
  ]);
  d.classList.add('wide');
  games();
}
function profileScene(sc, star) {
  const v = S.set.profile_art,
    g = v?.key && S.lib.find(x => x.key === v.key);
  if (v === 'none') return light(star ? [...heroes(star), ...covers(star)] : []);
  scene(
    sc,
    'profile',
    [v?.key && { title: v.title, steam: g && appOf(g), urls: [v.url || g?.hero] }, star && { ...star, urls: heroes(star) }].filter(Boolean),
    true
  );
}
