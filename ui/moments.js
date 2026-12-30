const askAlarm = guard(async () => {
  const a = await api('alarm'),
    two = n => String(n).padStart(2, '0'),
    soon = new Date(Date.now() + 3600e3),
    clock = h('input', {
      type: 'time',
      value: a?.clock || `${two(soon.getHours())}:${two(Math.floor(soon.getMinutes() / 5) * 5)}`,
      'aria-label': T('Uhrzeit', 'Time'),
    }),
    daily = h('input', { type: 'checkbox', checked: !!a?.daily });
  const set = async (at, more) => {
    await api('alarm', { at: Math.round(at), ...more });
    toast(T('Leikora meldet sich um ', 'Leikora will remind you at ') + timeOf(at));
    await loadAlarm();
  };
  const d = dialog(
    T('Zeitwecker', 'Time reminder'),
    h(
      'div',
      {},
      h(
        'p.muted',
        {},
        T(
          'Sagt dir beim Spielen Bescheid, mit Ton und Windows-Meldung. Leikora muss dafür laufen, das Fenster darf zu sein.',
          'Tells you while you play, with a sound and a Windows notification. Leikora has to be running, the window may be closed.'
        )
      ),
      h(
        'div.tags',
        {},
        [30, 60, 90, 120].map(m =>
          h(
            'button.tag',
            {
              onclick: guard(async () => {
                await set(now() + m * 60, {});
                d.close();
              }),
            },
            T(`In ${m} Minuten`, X`In ${m} minutes`)
          )
        )
      ),
      h('label', {}, T('Oder um', 'Or at'), clock),
      h('label.fcheck', {}, daily, T('Jeden Tag', 'Every day'))
    ),
    [
      [T('Schließen', 'Close')],
      a && [
        T('Wecker aus', 'Turn off'),
        async () => {
          await api('alarm', { off: true });
          await loadAlarm();
        },
      ],
      [
        T('Stellen', 'Set'),
        async () => {
          const [hh, mm] = clock.value.split(':').map(Number);
          if (isNaN(hh)) throw T('Wähle eine Uhrzeit', 'Pick a time');
          await set(clockAt(hh, mm), { daily: daily.checked, clock: clock.value });
        },
        'pri',
      ],
    ].filter(Boolean)
  );
});
const clockAt = (hh, mm) => {
  const t = new Date();
  t.setHours(hh, mm, 0, 0);
  if (t <= new Date()) t.setDate(t.getDate() + 1);
  return t / 1000;
};
const timeOf = s => new Date(s * 1000).toLocaleTimeString(loc(), { hour: '2-digit', minute: '2-digit' });
async function loadAlarm() {
  const a = await api('alarm').catch(() => null);
  if (a?.daily && a.clock) {
    const at = clockAt(...a.clock.split(':').map(Number));
    if (Math.abs(at - a.at) > 60) await api('alarm', { ...a, at: Math.round(at) }).catch(() => {});
  }
  S.alarm = a?.at || a?.snooze ? { ...a, at: a.snooze || a.at } : null;
  const b = $('#alarm');
  b.title = S.alarm ? T('Zeitwecker um ', 'Time reminder at ') + timeOf(S.alarm.at) : T('Zeitwecker', 'Time reminder');
  b.setAttribute('aria-label', b.title);
  b.classList.toggle('on', !!S.alarm);
}
function rung(p) {
  loadAlarm();
  const g = S.lib.find(g => g.key === p.playing);
  dialog(
    T('Es ist so weit', 'Time is up'),
    h(
      'p',
      {},
      g
        ? T(`Es ist ${timeOf(now())}, und du spielst noch ${g.title}.`, X`It is ${timeOf(now())} and you are still playing ${g.title}.`)
        : T(`Es ist ${timeOf(now())}.`, X`It is ${timeOf(now())}.`)
    ),
    [
      [T('Noch 10 Minuten', '10 more minutes'), () => api('alarm', { at: Math.round(now()) + 600, snooze: true, daily: !!p.daily }).then(loadAlarm)],
      [T('Alles klar', 'Got it'), null, 'pri'],
    ]
  );
}

const MILES = {
  game: [50, 100, 250, 500, 1000, 2000],
  done: [1, 10, 25, 50, 100, 200, 500],
  all: [100, 500, 1000, 2500, 5000, 10000],
  lib: [100, 250, 500, 1000, 2000, 5000],
};
const reached = (l, v) => l.filter(x => v >= x).at(-1) || 0;
function milesNow() {
  const l = S.lib.filter(kept),
    out = {
      done: reached(MILES.done, l.filter(g => g.status === 'done').length),
      all: reached(MILES.all, l.reduce((a, g) => a + g.minutes, 0) / 60),
      lib: reached(MILES.lib, l.length),
    };
  for (const g of l) {
    const v = reached(MILES.game, g.minutes / 60);
    if (v) out['g:' + g.key] = v;
  }
  return out;
}
const mileText = (k, v) => {
  if (k === 'done')
    return [
      v === 1 ? T('Dein erstes durchgespieltes Spiel', 'Your first finished game') : T(`${num(v)} Spiele durchgespielt`, X`${num(v)} games finished`),
      null,
    ];
  if (k === 'all') return [T(`${num(v)} Stunden gespielt`, X`${num(v)} hours played`), T('In allen Spielen zusammen', 'Across all your games')];
  if (k === 'lib') return [T(`${num(v)} Spiele im Regal`, X`${num(v)} games on the shelf`), null];
  const g = S.lib.find(g => 'g:' + g.key === k);
  return [T(`${num(v)} Stunden in ${g.title}`, X`${num(v)} hours in ${g.title}`), null, g];
};
async function checkMiles() {
  if (!S.lib.length || S.set.miles_on === false || S.busy.size) return;
  const old = S.set.miles,
    now_ = milesNow(),
    keep = { ...old },
    fresh = [];
  for (const [k, v] of Object.entries(now_))
    if (v > (old?.[k] || 0)) {
      keep[k] = v;
      if (old && (k in old || k.startsWith('g:') || k === 'done')) fresh.push([k, v]);
    }
  if (old && !Object.keys(keep).some(k => keep[k] !== old[k])) return;
  await save({ miles: keep });
  if (!fresh.length || fresh.length > 3) return;
  const [t, sub, g] = mileText(...fresh.sort((a, b) => b[1] - a[1])[0]);
  cheer(t, sub, g);
  api('mile', { title: T('Meilenstein erreicht', 'Milestone reached'), text: t }).catch(() => {});
}
function cheer(t, sub, g) {
  const e = h(
    'div.cheer',
    { role: 'status' },
    g ? pic([boxOf(g)[0], ...covers(g)], () => ico('star')) : ico('star'),
    h('div', {}, h('small', {}, T('Glückwunsch!', 'Congratulations!')), h('b', {}, t), sub ? h('span.muted', {}, sub) : ''),
    h(
      'div.bits',
      { 'aria-hidden': 'true' },
      Array.from({ length: 14 }, (_, i) => h('i', { style: { '--n': i } }))
    )
  );
  e.onclick = () => e.remove();
  document.body.append(e);
  setTimeout(() => e.classList.add('off'), 6500);
  setTimeout(() => e.remove(), 7200);
}

const troubled = id => S.health?.shops?.[id];
const troubleText = id =>
  T(
    `${SHORT[id] || P(id).name} hat gerade Probleme, es liegt nicht an dir.`,
    X`${SHORT[id] || P(id).name} is having problems right now, it is not your fault.`
  );
const offline = () => !navigator.onLine || !!S.health?.offline;
const inStore = () => hist[pos] && rootOf(hist[pos].view) === 'store';
const checkNet = () => {
  if (offline() || now() - (S.netAt || 0) < 30) return;
  S.netAt = now();
  loadHealth(true).catch(() => {});
};
function netBar() {
  $('.netbar')?.remove();
  const sc = $('#main .scroll');
  if (!sc || !offline() || !inStore()) return;
  sc.prepend(
    h(
      'div.netbar',
      { role: 'status' },
      ico('info'),
      h(
        'div',
        {},
        h('b', {}, T('Du bist offline', 'You are offline')),
        h(
          'p.muted',
          {},
          T(
            'Ohne Internet kommen keine Preise, Angebote und Suchergebnisse. Was du noch siehst, ist der zuletzt gespeicherte Stand. Installierte Spiele starten weiterhin aus der Bibliothek.',
            'Without internet there are no prices, deals or search results. Anything you still see is what was saved last. Installed games still start from your library.'
          )
        )
      ),
      h(
        'button.btn',
        {
          onclick: once(async () => {
            await loadHealth(true);
            if (offline()) toast(T('Immer noch keine Verbindung', 'Still no connection'), true);
          }),
        },
        T('Nochmal versuchen', 'Try again')
      )
    )
  );
}
function netTurn(was) {
  if (was === offline()) return;
  if (!was) return netBar();
  words();
  if (inStore()) redo();
  else netBar();
}
addEventListener('offline', () => {
  netBar();
  foot();
});
addEventListener('online', () => {
  loadHealth(true)
    .then(() => $('.netbar') && netTurn(true))
    .catch(() => {});
});
const newHealth = v => {
  const was = offline(),
    sig = JSON.stringify(v);
  if (sig !== S.healthSig) {
    S.healthAt = now();
    setTimeout(foot, 31000);
  }
  [S.health, S.healthSig] = [v, sig];
  foot();
  netTurn(was);
};
const loadHealth = fresh => api('health', { fresh: !!fresh }).then(newHealth);
const troubleLine = () => {
  if (now() - (S.healthAt || 0) > 30) return null;
  if (offline()) return h('span.trouble', {}, ico('info'), T('Keine Verbindung zum Internet', 'No internet connection'));
  const l = Object.keys(S.health?.shops || {}).filter(id => P(id).connected);
  if (!l.length) return null;
  return h(
    'button.trouble',
    { onclick: () => go('settings', 'platforms') },
    ico('info'),
    l.length === 1 ? troubleText(l[0]) : T('Störung bei ', 'Trouble at ') + new Intl.ListFormat(loc()).format(l.map(id => SHORT[id] || P(id).name))
  );
};

const PADS = { low: new Set() };
async function loadPads() {
  const on = [...(navigator.getGamepads?.() || [])].some(p => p?.connected),
    l = on || S.sofa || !TAURI ? await api('pads').catch(() => []) : [];
  const b = $('#pad'),
    p = l[0];
  b.hidden = !p;
  if (!p) return;
  b.replaceChildren(h('i.cell', { style: { '--v': p.level + '%' }, class: p.level <= 15 && !p.charging ? 'low' : '' }), p.rough ? '' : `${p.level} %`);
  b.title = [
    p.name || T('Controller', 'Controller'),
    p.charging ? T('lädt', 'charging') : p.level <= 15 ? T('Akku fast leer', 'battery almost empty') : T(`Akku ${p.level} %`, X`battery ${p.level}%`),
  ].join(', ');
  for (const x of l)
    if (x.level <= 15 && !x.charging && !PADS.low.has(x.name)) {
      PADS.low.add(x.name);
      toast(T('Der Akku deines Controllers ist fast leer.', 'Your controller battery is almost empty.'), true);
    } else if (x.level > 30) PADS.low.delete(x.name);
}
const padHint = g => {
  const c = g.facts?.c;
  if (!c) return null;
  return c.includes(28)
    ? T('Volle Controller-Unterstützung', 'Full controller support')
    : c.includes(18)
      ? T('Teilweise mit Controller', 'Partial controller support')
      : T('Maus und Tastatur nötig', 'Needs mouse and keyboard');
};

const padWord = g => (g.facts.c.includes(28) ? T('Ja', 'Yes') : g.facts.c.includes(18) ? T('Teilweise', 'Partly') : T('Nein', 'No'));

const SEASON = () => {
  const south = ['AU', 'NZ', 'AR', 'CL', 'ZA', 'BR', 'UY', 'PY', 'BO', 'PE'].includes(S.set.country),
    m = new Date().getMonth(),
    k = m === 9 ? 'scary' : ['winter', 'spring', 'summer', 'autumn'][Math.floor((((m + 1) % 12) + (south ? 6 : 0)) / 3) % 4];
  return {
    scary: [T('Grusel im Oktober', 'October chills'), [1667, 1721, 3978, 1659, 4342]],
    winter: [T('Gemütlich durch den Winter', 'Cozy winter games'), [97376, 1654, 87918, 5350, 4726]],
    spring: [T('Frühling: Bauen und gedeihen lassen', 'Spring: build and grow'), [87918, 4328, 12472, 1643, 599]],
    summer: [T('Sommer: Tempo und Abenteuer', 'Summer: speed and adventure'), [699, 701, 1695, 3834, 1625]],
    autumn: [T('Herbst: Zeit für gute Geschichten', 'Autumn: time for good stories'), [1742, 1698, 21, 5613, 122]],
  }[k];
};
const inSeason = () => {
  const [, tags] = SEASON(),
    fit = g => g.facts.t.reduce((a, t, i) => a + (tags.includes(t) ? (6 - tags.indexOf(t)) / (i + 2) : 0), 0);
  return S.lib
    .filter(g => !g.hidden && best(g) && g.status !== 'dropped' && g.facts?.t?.some(t => tags.slice(0, 3).includes(t)))
    .map(g => [g, fit(g) + (g.status === 'done' ? -1 : 0) + (g.last > now() - 30 * 86400 ? -0.5 : 0)])
    .sort((a, b) => b[1] - a[1])
    .map(x => x[0])
    .slice(0, 24);
};
function seasonRow() {
  if (S.set.season === false) return '';
  const l = inSeason();
  if (l.length < 4) return '';
  return h(
    'section.season',
    {},
    h('h2', {}, SEASON()[0]),
    h(
      'div.lane',
      {},
      l.map(g => card(g))
    )
  );
}

const linkOf = g => 'leikora://play/' + encodeURIComponent(g.key);
const iconOf = async g => {
  for (const u of [boxOf(g)[0], ...covers(g)].filter(safeImg)) {
    try {
      const src = await api('image_data', { url: u }),
        i = await new Promise((ok, no) => {
          const i = new Image();
          i.onload = () => ok(i);
          i.onerror = no;
          i.src = src;
        }),
        c = h('canvas', { width: 256, height: 256 }),
        x = c.getContext('2d'),
        k = Math.min(256 / i.naturalWidth, 256 / i.naturalHeight),
        [w, t] = [i.naturalWidth * k, i.naturalHeight * k];
      x.imageSmoothingQuality = 'high';
      x.beginPath();
      x.roundRect((256 - w) / 2, (256 - t) / 2, w, t, 14);
      x.clip();
      x.drawImage(i, (256 - w) / 2, (256 - t) / 2, w, t);
      return c.toDataURL('image/png');
    } catch {}
  }
  return '';
};
const quickLinks = g => [
  TAURI &&
    h(
      'button.btn',
      {
        onclick: once(async () => {
          const safe = encodeURIComponent(g.key).replace(/~/g, '%7E').replace(/%/g, '~');
          await TAURI.core.invoke('shortcut', { title: g.title, args: '--play=' + safe, png: await iconOf(g) });
          toast(T('Die Verknüpfung liegt auf dem Desktop', 'The shortcut is on your desktop'));
        }),
      },
      T('Auf den Desktop', 'Add to desktop')
    ),
  h(
    'button.btn',
    {
      'data-tip': T('Startet das Spiel aus Stream Deck, Browser oder anderen Programmen', 'Starts the game from a Stream Deck, browser or other programs'),
      onclick: once(async () => {
        if (TAURI && !(await TAURI.core.invoke('own_scheme')))
          throw T('Geht erst, wenn Leikora an einem festen Ort liegt.', 'Only works once Leikora is in a permanent place.');
        await navigator.clipboard.writeText(linkOf(g));
        toast(T('Adresse kopiert: ', 'Address copied: ') + linkOf(g));
      }),
    },
    T('Startadresse kopieren', 'Copy launch address')
  ),
];

const DISCS = () => [
  'PC',
  'PlayStation 5',
  'PlayStation 4',
  'PlayStation 3',
  'PlayStation 2',
  'PlayStation',
  'Xbox Series X',
  'Xbox One',
  'Xbox 360',
  'Nintendo Switch 2',
  'Nintendo Switch',
  'Wii U',
  'Wii',
  'Nintendo 3DS',
  T('Anderes System', 'Other system'),
];
const isDisc = e => e.platform === 'disc';
function discDialog(i, then) {
  let system = localStorage.disc || 'PC';
  dialog(
    T('Hab ich auf Disc', 'I own it on disc'),
    h(
      'div',
      {},
      h('p', {}, i.title),
      h(
        'label',
        {},
        T('Für welches System?', 'For which system?'),
        h(
          'select',
          { onchange: e => (system = e.target.value) },
          DISCS().map(s => h('option', { value: s, selected: s === system }, s))
        )
      ),
      h(
        'p.muted',
        {},
        T(
          'Das Spiel zählt dann als deins, und der Store warnt dich vor einem Doppelkauf.',
          'The game then counts as yours, and the store warns you before you buy it twice.'
        )
      )
    ),
    [
      [T('Abbrechen', 'Cancel')],
      [
        T('Ins Regal stellen', 'Put on the shelf'),
        async () => {
          try {
            localStorage.disc = system;
          } catch {}
          await api('disc', { title: i.title, system, steam: String(i.steam || ''), cover: i.steam ? steamImg(i.steam, 'library_600x900.jpg') : i.image });
          await Promise.all([loadLib(), loadState()]);
          then?.();
        },
        'pri',
      ],
    ]
  );
}
