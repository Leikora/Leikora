const NAV = () => [
  ['store', T('Store', 'Store')],
  ['library', T('Bibliothek', 'Library')],
  ['profile', T('Profil', 'Profile')],
  ['wishlist', T('Wunschliste', 'Wishlist')],
  ['settings', T('Einstellungen', 'Settings')],
];

const rootOf = v =>
  ({
    game: 'library',
    detail: 'store',
    browse: 'store',
    today: 'library',
    series: 'library',
    dlc: 'library',
    shows: 'store',
    news: 'library',
    keys: 'library',
    bundle: 'store',
    studios: 'store',
    cinema: 'store',
    sofa: 'library',
  })[v] || v;

function render(back) {
  hideSkills();
  stop.forEach(f => f());
  stop = [];
  S.stale = false;
  const { view, arg, top } = hist[pos],
    root = rootOf(view),
    held = $('#nav').contains(document.activeElement);
  $('#nav').replaceChildren(
    ...NAV().map(([v, t]) =>
      h('button', { class: v === root ? 'on' : '', 'aria-current': v === root ? 'page' : null, onclick: () => go(S.sofa && v === 'library' ? 'sofa' : v) }, t)
    )
  );
  if (held) $('#nav .on')?.focus({ preventScroll: true });
  $('#back').disabled = pos < 1;
  $('#fwd').disabled = pos >= hist.length - 1;
  $('#search input').placeholder = T('Store durchsuchen', 'Search the store');
  $('#tv').title = T('Sofa-Modus für Controller (F11)', 'Sofa mode for controllers (F11)');
  $('#back').setAttribute('aria-label', T('Zurück', 'Back'));
  $('#fwd').setAttribute('aria-label', T('Vor', 'Forward'));
  $('#top').classList.toggle('solid', !!(back && top > 24));
  VIEWS[view]($('#main'), arg, back ? top : 0);
  document.body.classList.toggle('sofa', !!S.sofa);
  document.body.classList.toggle('racks', view === 'sofa');
  document.body.classList.toggle('setup', view === 'setup');
  if (!['library', 'game', 'detail', 'profile', 'today', 'sofa', 'store', 'wishlist'].includes(view)) light();
  foot();
  netBar();
  drawMates();
  if (S.sofa) landing(back);
}

function foot() {
  const n = S.busy.size,
    run = S.lib.filter(g => S.run.has(g.key));
  $('#foot').replaceChildren(
    ...[
      run.length ? h('span', {}, T('Läuft: ', 'Running: ') + run.map(g => g.title).join(', ')) : S.status ? h('span', {}, S.status) : null,
      troubleLine(),
      n ? h('span.loading', {}, T('Gleiche ab: ', 'Syncing: ') + [...S.busy].map(i => P(i).name).join(', ')) : null,
    ].filter(Boolean)
  );
  const b = $('#syncall');
  if (b) b.disabled = n > 0;
}

async function loadLib() {
  const [l, o] = await Promise.all([api('library', { have: S.rev ?? -1 }), api('orders')]);
  S.orders = o;
  if (l.rev === S.rev) return false;
  S.rev = l.rev;
  const by = new Intl.Collator(loc(), { sensitivity: 'base' });
  S.lib = l.list.sort((a, b) => by.compare(a.title, b.title));
  clearTimeout(S.ahead);
  S.ahead = setTimeout(
    async () => {
      await quiet(600);
      await idle();
      jumpList();
      artAhead();
    },
    S.speed ? 800 : 3500
  );
  return true;
}

async function loadState() {
  const s = await api('state');
  S.st = s;
  S.set = s.settings;
  await words();
  S.plats = s.platforms;
  S.run = new Set(s.running);
}
const VIEWS = {
  library: (m, _, t) => library(m, null, t),
  game: library,
  profile,
  today,
  series,
  dlc: dlcPage,
  shows,
  sofa,
  setup,
  news,
  keys,
  bundle,
  studios,
  cinema,
  store,
  browse,
  detail,
  wishlist,
  settings,
};

let later;
const refresh = () => {
  clearTimeout(later);
  later = setTimeout(
    async () => {
      await loadState();
      const moved = await loadLib();
      await loadMine().catch(() => {});
      await quiet(400);
      await idle();
      checkBadges()
        .then(checkMiles)
        .catch(() => {});
      if (matesOn().some(p => !MT.from[p.id] || MT.from[p.id].error) || Object.keys(MT.from).some(id => !P(id).connected)) loadMates();
      const v = hist[pos];
      if ((v.view === 'library' && moved) || (v.view === 'settings' && v.arg === 'platforms') || (v.view === 'setup' && [1, 5].includes(WZ.n))) redo();
      foot();
    },
    S.busy.size ? 1500 : 300
  );
};
const ON = {
  pad: p => (RAW[p.i] = p.s),
  buys: p => {
    const b = $(`[data-buys="${p.platform}"]`);
    if (b?.disabled && p.n) b.textContent = T(`Wird gelesen … ${num(p.n)}`, X`Reading … ${num(p.n)}`);
  },
  sync: p => {
    p.busy ? S.busy.add(p.platform) : S.busy.delete(p.platform);
    p.busy ? redraw() : refresh();
  },
  game: p => {
    if (p.state === 'stopped') askDiary(p.key, p.secs || 0);
    p.state === 'stopped' ? S.run.delete(p.key) : S.run.add(p.key);
    S.status = null;
    if (p.state === 'stopped') {
      S.shots = null;
      Promise.all([loadLib(), loadMine().catch(() => {})]).then(() => {
        checkMiles().catch(() => {});
        if (['library', 'game', 'sofa'].includes(hist[pos].view)) redo();
        foot();
      });
    } else {
      if (['game', 'sofa'].includes(hist[pos].view)) redo();
      foot();
    }
  },
  covers: () => refresh(),
  history: () => refresh(),
  alarm: p => rung(p),
  health: v => {
    newHealth(v);
    if (hist[pos]?.view === 'settings' && hist[pos].arg === 'platforms' && !typing()) again();
  },
  notices: () => loadNotes(),
  gifts: () => S.gift?.(),
  closing: () => askClose(),
  order: o => runOrder(o),
  series: () => {
    const old = JSON.stringify(S.series);
    return loadSeries().then(() => JSON.stringify(S.series) !== old && ['library', 'series'].includes(hist[pos].view) && redo());
  },
  shows: () => loadShows(),
  app_update: u => {
    S.app = u;
    if (hist[pos].view === 'settings' && hist[pos].arg === 'about') again();
  },
  app_loading: p => {
    const b = $('#appget');
    if (b?.disabled) b.textContent = p < 100 ? T(`Lade Update … ${p} %`, X`Downloading update … ${p}%`) : T('Installiere …', 'Installing …');
  },
  status: p => {
    clearTimeout(S.statusEnd);
    S.status = p ? T(`Starte ${p.name} …`, X`Starting ${p.name} …`) : null;
    if (p) S.statusEnd = setTimeout(() => ON.status(null), 120000);
    foot();
  },
  wishlist: async () => {
    await loadWish();
    if (hist[pos].view === 'wishlist' && !typing() && !DRAG.keys.length && !document.querySelector('#main .head .btn:disabled')) {
      again();
    }
  },
};

for (const n of ['dragover', 'drop']) addEventListener(n, e => e.preventDefault());

const looseHint = () =>
  dialog(
    T('Leikora liegt noch in einem temporären Ordner', 'Leikora is still in a temporary folder'),
    T(
      'Du hast es wohl direkt aus dem Download oder einem Archiv geöffnet. Windows löscht solche Ordner irgendwann, und der Virenschutz misstraut ihnen. Beende Leikora, lege die Datei an einen festen Ort und starte sie von dort. Deine Einrichtung bleibt erhalten.',
      'You probably opened it straight from the download or an archive. Windows deletes such folders at some point, and virus protection distrusts them. Quit Leikora, put the file in a permanent place and start it from there. Your setup is kept.'
    ),
    [[T('Verstanden', 'Got it'), null, 'pri']]
  );

addEventListener('DOMContentLoaded', async () => {
  if (TAURI) for (const [n, f] of Object.entries(ON)) TAURI.event.listen(n, e => f(e.payload));
  $('#tv').append(ico('sofa'));
  $('#tv').onclick = enterSofa;
  $('#alarm').append(ico('clock'));
  $('#alarm').onclick = askAlarm;
  $('#back').append(ico('back'));
  $('#fwd').append(ico('fwd'));
  $('#search').prepend(ico('find'));
  addEventListener(
    'scroll',
    e => {
      if (e.target.classList?.contains('scroll')) $('#top').classList.toggle('solid', e.target.scrollTop > 24);
    },
    true
  );
  const turn = n => document.querySelector('dialog[open]') || step(n);
  $('#back').onclick = () => step(-1);
  $('#fwd').onclick = () => step(1);
  document.addEventListener('close', () => catchUp(0), true);
  document.addEventListener('focusout', () => S.stale && catchUp(600));
  addEventListener('mouseup', e => {
    if (e.button === 3) turn(-1);
    if (e.button === 4) turn(1);
  });
  addEventListener('keydown', e => {
    if (e.key === 'F11' && hist[pos]?.view !== 'setup') {
      e.preventDefault();
      toggleSofa();
    }
    if (e.altKey && e.key === 'ArrowLeft') turn(-1);
    if (e.altKey && e.key === 'ArrowRight') turn(1);
    if (e.ctrlKey && e.key === 'f') {
      e.preventDefault();
      ($('.tools input') || $('#search input')).focus();
    }
  });
  $('#search').onsubmit = e => {
    e.preventDefault();
    const q = $('#search input').value.trim();
    if (q.length > 1) openBrowse({ q });
  };
  try {
    await loadState();
    applyTheme();
    const later_ = Promise.all([loadSeries().catch(() => {}), loadShows().catch(() => {})]).then(() => 1);
    await Promise.all([loadLib(), loadWish(), loadMine().catch(() => {}), api('studios').then(l => (S.studios = l))]);
    if (!(await Promise.race([later_, new Promise(f => setTimeout(f, 60))]))) later_.then(() => hist[pos].view === 'library' && redo());
    if (!hist.length) go(S.set.setup_done || S.plats.some(p => p.connected) ? 'library' : 'setup');
    if (S.set.sofa_start && hist[pos].view === 'library') enterSofa();
    if (TAURI) TAURI.core.invoke('ready');
    S.speed = Math.round(performance.now());
    if (S.st.loose) looseHint();
    setTimeout(newsAfterUpdate, 1200);
    setTimeout(() => S.set.setup_done && frontData(older), 1500);
    if (TAURI)
      TAURI.core
        .invoke('first_order')
        .then(runOrder)
        .catch(() => {});
    idle(4000)
      .then(checkBadges)
      .then(checkMiles)
      .catch(() => {});
    loadAlarm();
    setTimeout(loadMates, 400);
    loadPads();
    setInterval(loadPads, 60000);
    addEventListener('gamepadconnected', () => setTimeout(loadPads, 1500));
    addEventListener('gamepaddisconnected', loadPads);
    const subs = await api('subscriptions').catch(() => ({}));
    for (const k in subs) S.subs[k] = new Set(subs[k]);
    setTimeout(
      () => {
        loadHealth().catch(() => {});
        loadNews().catch(() => {});
        loadUpdates().catch(() => {});
        warmFront();
        setInterval(warmFront, 600000);
      },
      TAURI ? 9000 : 300
    );
  } catch (e) {
    document.body.append(h('div.toast.bad', {}, String(e)));
  }
});
