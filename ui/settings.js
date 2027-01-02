const THEMES = [
  ['nacht', 'Nacht', 'Night', '#10212b #182d39 #24404f #ebf4f6 #9ab3bf #7fdce6 #ffc068'],
  ['fjord', 'Fjord', 'Fjord', '#0d1f22 #132b2f #1d3c41 #e3efec #8caeab #f2a65a #2f9e83'],
  ['tiefsee', 'Tiefsee', 'Deep sea', '#071630 #0e2145 #193363 #e6eefb #93abd0 #5fb0ff #1fc7a4'],
  ['polar', 'Polar', 'Polar', '#232a36 #2d3644 #3d4959 #eef2f7 #aab7c7 #a3d0ee #b9d58c'],
  ['wald', 'Wald', 'Forest', '#111d14 #19291d #263c2b #eaf2e6 #9db59e #bfe06f #e3a93f'],
  ['glut', 'Glut', 'Ember', '#1e0f0c #2b1712 #43251c #fbece4 #c6a194 #ff9257 #ffce54'],
  ['kupfer', 'Kupfer', 'Copper', '#1a1613 #26201b #3a3129 #f3ebe3 #b5a596 #e6a577 #5bb0a6'],
  ['beere', 'Beere', 'Berry', '#200f1e #2f182c #472744 #fbeaf6 #c39dba #ff9fc8 #9d85ff'],
  ['synth', 'Synthwave', 'Synthwave', '#160f2b #20163d #30225a #f1e9ff #a596cc #ff5fb7 #12a5b8'],
  ['neon', 'Neonstadt', 'Neon city', '#08090f #10131f #1d2236 #e9f3ff #8f9dbd #1fe4f5 #ff3d8b', '4px'],
  ['terminal', 'Terminal', 'Terminal', '#050c07 #0a160d #143020 #cffbd9 #78ab86 #5cff93 #ffb52e', '2px'],
  ['kohle', 'Schwarz', 'Black', '#000000 #0c0c0d #1c1c1f #ededed #8f8f96 #ffffff #3f8f3a'],
  ['papier', 'Hell', 'Light', '#eceff2 #ffffff #dde3ea #1b232c #5b6875 #0b66c3 #3c8a1f'],
  ['duene', 'Düne', 'Dune', '#efe6d6 #fbf7ee #e2d5be #2a2118 #6c5d4b #97470f #1f6f69'],
  ['flieder', 'Flieder', 'Lilac', '#ece7f5 #ffffff #ddd3ee #241a36 #655a7b #6536bd #b32d72'],
  ['minze', 'Minze', 'Mint', '#e0efe8 #fafffc #cbe2d7 #12261f #4c675c #0a6852 #bf4a18'],
].map(([id, de, en, colors, radius = '14px']) => {
  const [bg, panel, raised, text, muted, accent, play] = colors.split(' ');
  return { id, name: () => T(de, en), vars: { bg, panel, raised, text, muted, accent, play, radius } };
});
const COLORS = () => [
  ['accent', T('Akzent', 'Accent')],
  ['play', T('Spielen-Knopf', 'Play button')],
  ['bg', T('Hintergrund', 'Background')],
  ['panel', T('Flächen', 'Panels')],
  ['raised', T('Knöpfe', 'Buttons')],
  ['text', T('Schrift', 'Text')],
  ['muted', T('Nebentext', 'Secondary text')],
];
const lum = c => {
  const v = [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255).map(x => (x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
  return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
};
const ink = c => (/^#[0-9a-f]{6}$/i.test(c || '') && lum(c) > 0.22 ? '#0a1118' : '#ffffff');

function applyTheme() {
  const t = THEMES.find(t => t.id === S.set.theme) || THEMES[0],
    v = { ...t.vars, ...S.set.colors },
    r = document.documentElement;
  r.removeAttribute('style');
  for (const [k, x] of Object.entries(v)) if (/^[a-z-]+$/.test(k)) r.style.setProperty('--' + k, x);
  r.style.setProperty('--on-accent', ink(v.accent));
  r.style.setProperty('--on-play', ink(v.play));
  r.style.setProperty('--cover', (S.set.cover || 152) + 'px');
  const light = /^#/.test(v.bg) && lum(v.bg) > 0.4;
  r.style.colorScheme = light ? 'light' : 'dark';
  r.style.setProperty('--glow', light ? 0.34 : 0.5);
  r.style.setProperty('--scrim', light ? '93%' : '84%');
  r.style.setProperty('--bad', light ? '#a92a16' : '#ff9a86');
  if (TAURI) TAURI.core.invoke('chrome', { bg: v.bg, text: v.text, dark: !light }).catch(() => {});
  r.style.setProperty('--line', light ? '#0000001c' : '#ffffff14');
  const look = Object.fromEntries([...r.style].filter(k => k.startsWith('--') || k === 'color-scheme').map(k => [k, r.style.getPropertyValue(k)]));
  if (S.set.theme !== undefined || S.set.look)
    if (JSON.stringify(look) !== JSON.stringify(S.set.look)) {
      S.set.look = look;
      clearTimeout(applyTheme.t);
      applyTheme.t = setTimeout(() => api('settings', { set: { look } }).catch(() => {}), 700);
    }
  document.documentElement.lang = LANG();
  document.documentElement.dir = ['ar', 'he'].includes(LANG()) ? 'rtl' : 'ltr';
  return v;
}
const themePick = () =>
  h(
    'div.themes',
    {},
    THEMES.map(t => {
      const on = (S.set.theme || 'nacht') === t.id,
        x = t.vars;
      return h(
        'button.theme',
        {
          class: on ? 'on' : '',
          'aria-pressed': String(on),
          onclick: async () => {
            await save({ theme: t.id, colors: {} });
            applyTheme();
            again();
          },
        },
        h('div.pv', { style: { '--b': x.bg, '--a': x.accent, '--g': x.play, '--t': x.text } }, h('u'), h('i')),
        h('span', {}, t.name())
      );
    })
  );
const dealerPick = () =>
  h(
    'div.tags.dealers',
    {},
    Object.keys(DEALERS).map(d => {
      const off = S.set.dealers_off || [],
        on = !off.includes(d);
      return h(
        'button.tag',
        {
          class: on ? 'sel' : '',
          'aria-pressed': String(on),
          onclick: async () => {
            await save({ dealers_off: on ? [...off, d] : off.filter(x => x !== d) });
            again();
          },
        },
        on ? ico('check') : '',
        P(d).name
      );
    })
  );
const named = (kind, c) => {
  try {
    return new Intl.DisplayNames(loc(), { type: kind }).of(c);
  } catch {
    return c;
  }
};
const choice = (key, list, then) => {
  const l = list.map(([v, t]) => [v, t || v]).sort((a, b) => a[1].localeCompare(b[1], loc())),
    now = l.find(x => x[0] === S.set[key])?.[1] || S.set[key];
  return h(
    'select',
    {
      'aria-label': { lang: T('Sprache', 'Language'), country: T('Land', 'Country'), currency: T('Währung', 'Currency') }[key],
      onchange: async e => {
        await save({ [key]: e.target.value });
        await then?.();
        again();
      },
    },
    h('option', { value: 'auto', selected: S.set.auto?.[key] }, T('Automatisch', 'Automatic') + (S.set.auto?.[key] ? `: ${now}` : '')),
    l.map(([v, t]) => h('option', { value: v, selected: !S.set.auto?.[key] && v === S.set[key] }, t))
  );
};
const familyText = () => {
  const { error, people } = S.st.family || {};
  if (error) return T('Steam hat die Liste zuletzt nicht geliefert: ', 'Steam did not send the list last time: ') + error;
  return (
    T(
      'Geteilte Spiele stehen mit Besitzer in der Bibliothek, zählen aber nicht als gekauft.',
      'Shared games appear in the library with their owner, but do not count as bought.'
    ) + (people > 1 ? ' ' + T(`Deine Familie hat ${people} Mitglieder.`, X`Your family has ${people} members.`) : '')
  );
};
const language = () =>
  opt(
    T('Sprache', 'Language'),
    T('Automatisch folgt der Sprache von Windows.', 'Automatic follows the language of Windows.'),
    choice('lang', Object.entries(LANGS), async () => {
      applyTheme();
      await loadState();
      await loadMine().catch(() => {});
      loadAlarm();
      drawBell();
    })
  );
const country = () => {
  const gone = CATALOG.filter(id => !here(id)).map(id => SHORT[id] || P(id).name);
  return [
    opt(
      T('Land', 'Country'),
      [
        T('Bestimmt, welche Shops du siehst und welche Preise dort gelten.', 'Decides which shops you see and which prices apply there.'),
        gone.length ? T('Hier nicht dabei: ', 'Not available here: ') + gone.join(', ') + '.' : '',
      ]
        .filter(Boolean)
        .join(' '),
      choice(
        'country',
        (S.lands || []).map(([c]) => [c, named('region', c)])
      )
    ),
    opt(
      T('Währung', 'Currency'),
      T(
        'Für deine Ausgaben und zum Vergleichen. Verkauft ein Shop in einer anderen Währung, steht der umgerechnete Betrag daneben.',
        'For your spending and for comparing. If a shop sells in another currency, the converted amount is shown next to it.'
      ),
      choice(
        'currency',
        [...new Set((S.lands || []).map(x => x[1]))].map(c => [c, `${named('currency', c)} (${c})`])
      )
    ),
  ];
};
const syncEvery = () => {
  const now = S.set.sync_hours ?? 24;
  return opt(
    T('Konten abgleichen', 'Sync accounts'),
    T(
      'Neu installierte Spiele findet Leikora bei jedem Start, auch ohne Abgleich. Von Hand geht der Abgleich jederzeit.',
      'Leikora finds newly installed games at every start, even without a sync. You can sync by hand at any time.'
    ),
    h(
      'select',
      { 'aria-label': T('Konten abgleichen', 'Sync accounts'), onchange: e => save({ sync_hours: +e.target.value }) },
      [
        [0, T('Bei jedem Start', 'At every start')],
        [6, T('Alle 6 Stunden', 'Every 6 hours')],
        [12, T('Alle 12 Stunden', 'Every 12 hours')],
        [24, T('Täglich', 'Daily')],
        [72, T('Alle 3 Tage', 'Every 3 days')],
        [168, T('Wöchentlich', 'Weekly')],
        [720, T('Alle 30 Tage', 'Every 30 days')],
        [-1, T('Nur von Hand', 'Only by hand')],
      ].map(([v, t]) => h('option', { value: v, selected: v === now }, t))
    )
  );
};
const mySubs = () =>
  !passes().length
    ? ''
    : opt(
        T('Meine Abos', 'My subscriptions'),
        T(
          'Ohne gewähltes Abo zeigt die Bibliothek nur, was dir gehört. Im Store sind Spiele aus deinen Abos gekennzeichnet.',
          'Without a subscription, the library only shows what you own. In the store, games in your subscriptions are marked.'
        ),
        h(
          'span.keys',
          {},
          passes()
            .map(k => [k, PASS[k]])
            .map(([k, n]) => {
              const on = (S.set.subs || []).includes(k);
              return h(
                'button.tag',
                {
                  class: on ? 'sel' : '',
                  'aria-pressed': String(on),
                  onclick: async () => {
                    await save({ subs: on ? S.set.subs.filter(x => x !== k) : [...(S.set.subs || []), k] });
                    await Promise.all([loadLib(), loadState()]);
                    again();
                  },
                },
                on ? ico('check') : '',
                n
              );
            })
        )
      );

function desk() {
  if (!TAURI) return [];
  const auto = h(
    'select',
    {
      'aria-label': T('Mit Windows starten', 'Start with Windows'),
      disabled: S.st.loose,
      onchange: guard(async e => {
        const v = e.target.value;
        if (v) await save({ start_as: v });
        await api('autostart', { on: !!v });
      }),
    },
    [
      ['', T('Aus', 'Off')],
      ['tray', T('Im Infobereich', 'In the notification area')],
      ['min', T('Minimiert in der Taskleiste', 'Minimized in the taskbar')],
      ['open', T('Mit offenem Fenster', 'With the window open')],
    ].map(([v, t]) => h('option', { value: v }, t))
  );
  api('autostart')
    .then(on => (auto.value = on ? S.set.start_as || 'tray' : ''))
    .catch(() => {});
  const key = h(
    'button.btn',
    {
      onclick: () => {
        key.disabled = true;
        key.textContent = T('Tasten drücken …', 'Press keys …');
        const f = guard(async e => {
          e.preventDefault();
          e.stopPropagation();
          if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return;
          removeEventListener('keydown', f, true);
          if (e.key === 'Escape') return again();
          const m = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super'].filter(Boolean);
          if (!m.length) {
            again();
            throw T('Nimm mindestens eine Taste wie Strg oder Alt dazu', 'Include at least one key such as Ctrl or Alt');
          }
          const combo = [...m, e.code].join('+');
          try {
            await TAURI.core.invoke('hotkey', { combo });
            await save({ hotkey: combo });
          } finally {
            again();
          }
        });
        addEventListener('keydown', f, true);
        stop.push(() => removeEventListener('keydown', f, true));
      },
    },
    keyName(S.set.hotkey ?? HOTKEY)
  );
  const st = opt(
    T('Schnellstart', 'Quick start'),
    T(
      'Diese Tasten öffnen überall ein kleines Suchfeld. Titel tippen, Eingabetaste, und das Spiel startet.',
      'These keys open a small search box anywhere. Type a title, press Enter, and the game starts.'
    ),
    h(
      'span.keys',
      {},
      key,
      (S.set.hotkey ?? HOTKEY) &&
        h(
          'button.btn',
          {
            onclick: guard(async () => {
              await TAURI.core.invoke('hotkey', { combo: '' });
              await save({ hotkey: '' });
              again();
            }),
          },
          T('Ausschalten', 'Turn off')
        )
    )
  );
  if (S.set.hotkey ?? HOTKEY)
    TAURI.core
      .invoke('hotkey', { combo: null })
      .then(
        ok =>
          ok ||
          st.firstChild.append(
            h(
              'div.err',
              {},
              T('Diese Tasten benutzt schon ein anderes Programm. Wähle andere.', 'Another program already uses these keys. Pick different ones.')
            )
          )
      )
      .catch(() => {});
  return [
    st,
    opt(
      T('Beim Schließen des Fensters', 'When closing the window'),
      T(
        'Im Infobereich neben der Uhr funktionieren Schnellstart und Meldungen weiter.',
        'In the notification area next to the clock, quick start and alerts keep working.'
      ),
      h(
        'select',
        { 'aria-label': T('Beim Schließen', 'On close'), onchange: e => save({ on_close: e.target.value }) },
        CLOSE().map(([v, t]) => h('option', { value: v, selected: (S.set.on_close || 'ask') === v }, t))
      )
    ),
    opt(
      T('Mit Windows starten', 'Start with Windows'),
      S.st.loose
        ? T('Geht erst, wenn Leikora an einem festen Ort liegt.', 'Only works once Leikora is in a permanent place.')
        : T('Bestimmt, wie sich Leikora nach dem Anmelden bei Windows zeigt.', 'Decides how Leikora appears after you sign in to Windows.'),
      auto
    ),
  ];
}
const CLOSE = () => [
  ['ask', T('Nachfragen', 'Ask me')],
  ['tray', T('In den Infobereich', 'Move to notification area')],
  ['quit', T('Beenden', 'Quit')],
];
function askClose() {
  TAURI.core.invoke('closing', { how: null });
  if ($('dialog.closing')) return;
  const keep = h('input', { type: 'checkbox' });
  const pick = how => async () => {
    if (keep.checked) await save({ on_close: how });
    await TAURI.core.invoke('closing', { how });
  };
  const text = T(
    'Im Infobereich neben der Uhr laufen Schnellstart und Meldungen weiter.',
    'In the notification area next to the clock, quick start and alerts keep running.'
  );
  const remember = h(
    'label.fcheck',
    {},
    keep,
    T('Auswahl merken (änderbar unter Einstellungen, Allgemein)', 'Remember my choice (change it under Settings, General)')
  );
  dialog(T('Leikora beenden?', 'Quit Leikora?'), h('div', {}, h('p', {}, text), remember), [
    [T('Abbrechen', 'Cancel')],
    [T('Beenden', 'Quit'), pick('quit')],
    [T('In den Infobereich', 'Move to notification area'), pick('tray'), 'pri'],
  ]).classList.add('closing');
}
const HOTKEY = 'Ctrl+Alt+KeyP';
const keyName = k =>
  k
    ? k
        .split('+')
        .map(
          x => ({ Ctrl: T('Strg', 'Ctrl'), Shift: T('Umschalt', 'Shift'), Super: 'Win', Space: T('Leertaste', 'Space') })[x] || x.replace(/^(Key|Digit)/, '')
        )
        .join(' + ')
    : T('Aus', 'Off');
const TABS = {
  general: [
    () => T('Allgemein', 'General'),
    box =>
      box.append(
        h('h2.sect', {}, T('Sprache und Region', 'Language and region')),
        language(),
        ...country(),
        h('h2.sect', {}, T('Start und Fenster', 'Start and window')),
        ...desk(),
        check(
          'sofa_start',
          T('Im Sofa-Modus starten', 'Start in sofa mode'),
          T(
            'Leikora öffnet sich im Vollbild und lässt sich ganz mit dem Controller bedienen. F11 wechselt jederzeit.',
            'Leikora opens full screen and can be used entirely with a controller. F11 switches at any time.'
          ),
          null,
          true
        )
      ),
  ],
  play: [
    () => T('Spielen und Bibliothek', 'Playing and library'),
    box => {
      const past = h('p.muted'),
        told = async look => {
          const r = await api('history', { look }).catch(() => null);
          past.textContent = r?.n ? T(`${num(r.n)} Sitzungen aus Steam seit ${day(r.from)}`, X`${num(r.n)} sessions from Steam since ${day(r.from)}`) : '';
          past.hidden = !r?.n;
          if (look) refresh();
        };
      told();
      box.append(
        h('h2.sect', {}, T('Beim Spielen', 'While playing')),
        check(
          'watch_play',
          T('Spielzeit immer messen', 'Always measure playtime'),
          T(
            'Zählt auch, wenn du ein Spiel im Launcher oder auf dem Desktop startest. Leikora muss dafür laufen, der Infobereich neben der Uhr genügt.',
            'Counts even when you start a game from its launcher or the desktop. Leikora has to be running, the notification area is enough.'
          )
        ),
        check(
          'idle_apart',
          T('Leerlauf getrennt zählen', 'Count idle time separately'),
          T(
            'Ohne Eingabe oder mit dem Spiel im Hintergrund gilt die Zeit nach zehn Minuten nicht als gespielt. Spielzeiten der Plattformen bleiben, wie sie sind.',
            'With no input, or with the game in the background, time stops counting as played after ten minutes. Playtimes from the platforms stay as they are.'
          )
        ),
        check(
          'steam_log',
          T('Spielsitzungen aus Steam nachtragen', 'Add play sessions from Steam'),
          T(
            'Steam führt auf diesem PC ein Protokoll. Daraus kommen Sitzungen, die Leikora nicht selbst gemessen hat, auch von früher. Nichts zählt doppelt. Beim Ausschalten verschwinden sie wieder.',
            'Steam keeps a log on this PC. Leikora takes sessions from it that it did not measure itself, including older ones. Nothing counts twice. If you turn this off, they disappear again.'
          ),
          () => told(true)
        ),
        past,
        check(
          'close_client',
          T('Client nach dem Spielen schließen', 'Close the client after playing'),
          T(
            'Nur wenn dieses Programm ihn gestartet hat, 45 Sekunden nach Spielende. Laufende Downloads im Client brechen dabei ab.',
            'Only if this app started it, 45 seconds after the game ends. Downloads in the client will stop.'
          )
        ),
        S.st.discord
          ? check(
              'discord',
              T('Discord zeigt, was du spielst', 'Discord shows what you play'),
              T(
                'Auch bei Emulatoren und eigenen Spielen. Titel und Spielzeit gehen dafür an das Discord-Programm auf diesem PC. Ausgeblendete Spiele bleiben geheim.',
                'Also for emulators and your own games. The title and playtime go to the Discord app on this PC. Hidden games stay private.'
              ),
              null,
              true
            )
          : '',
        check(
          'miles_on',
          T('Meilensteine feiern', 'Celebrate milestones'),
          T('Eine kleine Gratulation, etwa zur 100. Stunde in einem Spiel.', 'A small congratulation, such as for your 100th hour in a game.')
        ),
        h('h2.sect', {}, T('In der Bibliothek', 'In the library')),
        P('steam').connected
          ? check('family', T('Spiele der Steam-Familie zeigen', 'Show games from your Steam family'), familyText(), () =>
              api('sync', { platform: 'steam', again: true }).then(async () => {
                await Promise.all([loadState(), loadLib()]);
                if (hist[pos].view === 'settings') redo();
              })
            )
          : '',
        check(
          'series',
          T('Spielereihen anzeigen', 'Show game series'),
          T(
            'Sucht bei Wikidata, welche Spiele zusammengehören. Übertragen werden dabei nur Steam-Nummern von Spielen.',
            'Looks up on Wikidata which games belong together. Only Steam numbers of games are sent.'
          )
        ),
        check(
          'season',
          T('Regal zur Jahreszeit', 'Seasonal shelf'),
          T(
            'Zeigt über deinen Spielen passende zur Jahreszeit, im Oktober zum Beispiel zum Gruseln.',
            'Shows games from your library that fit the season, such as spooky ones in October.'
          )
        )
      );
    },
  ],
  disk: [() => T('Speicherplatz', 'Storage'), diskPage],
  platforms: [
    () => T('Plattformen', 'Platforms'),
    box => {
      const ago = p =>
        p.status?.at ? T('Abgeglichen ', 'Synced ') + new Date(p.status.at * 1000).toLocaleString(loc(), { dateStyle: 'short', timeStyle: 'short' }) : '';
      const row = p =>
        h(
          'div.plat',
          {},
          dot(p.id),
          h(
            'div',
            {},
            h('div.pname', {}, h('b', {}, p.name), skillBtn(p)),
            h(
              'div.muted',
              {},
              [
                p.keys == null
                  ? T(`${games_(p.count)}, ${p.installed} installiert`, X`${games_(p.count)}, ${p.installed} installed`)
                  : T(`Offene Keys: ${p.keys}`, X`Unredeemed keys: ${p.keys}`) +
                    ' · ' +
                    T(`Spiele ohne Kopierschutz: ${p.count}`, X`DRM-free games: ${p.count}`),
                p.status?.wishes ? T(`${p.status.wishes} auf der Wunschliste`, X`${p.status.wishes} on the wishlist`) : '',
                p.client === false ? T('Client nicht installiert', 'Client not installed') : '',
                ago(p),
              ]
                .filter(Boolean)
                .join(' · ')
            ),
            S.busy.has(p.id)
              ? h(
                  'div.loading',
                  { role: 'status' },
                  p.connected
                    ? T(
                        'Verbunden. Spiele werden eingelesen, bei großen Bibliotheken dauert das etwas.',
                        'Connected. Reading your games, large libraries take a while.'
                      )
                    : T('Suche nach Spielen …', 'Looking for games …')
                )
              : null,
            p.note && h('div.muted', {}, p.note),
            p.keys != null &&
              h(
                'div.muted',
                {},
                T(
                  'Eingelöste Keys zählen nicht mit. Diese Spiele stehen bei der Plattform, auf der du sie eingelöst hast.',
                  'Redeemed keys are not counted. Those games are listed under the platform where you redeemed them.'
                ),
                p.docs ? ' ' + T(`Gelesene Einträge bei Humble: ${p.docs}`, X`Entries read at Humble: ${p.docs}`) : ''
              ),
            troubled(p.id) && h('div.err', {}, troubleText(p.id)),
            p.status?.wish_error && wishTrouble(p),
            !S.busy.has(p.id) && p.status?.out != null && signedOut(p),
            !S.busy.has(p.id) && !troubled(p.id) && p.status?.error && h('div.err', {}, p.status.error)
          ),
          h(
            'div.acts',
            {},
            h('button.btn', { disabled: S.busy.has(p.id), onclick: () => crawl(p.id) }, T('Abgleichen', 'Sync')),
            p.login &&
              (p.connected
                ? h(
                    'button.btn',
                    {
                      onclick: guard(async () => {
                        S.plats = await api('logout', { platform: p.id });
                        S.me = S.accs = null;
                        await loadLib();
                        await loadWish();
                        again();
                      }),
                    },
                    T('Trennen', 'Disconnect')
                  )
                : h(
                    'button.btn.pri',
                    { disabled: S.linking.has(p.id), onclick: () => connect(p) },
                    S.linking.has(p.id) ? T('Warte auf Anmeldung …', 'Waiting for sign-in …') : T('Verbinden', 'Connect')
                  ))
          )
        );
      box.append(
        h(
          'div.sect',
          {},
          h('h2', {}, T('Deine Plattformen', 'Your platforms')),
          h(
            'button.btn.pri',
            { disabled: !!S.all, onclick: syncAll },
            ico('sync'),
            S.all ? T('Gleiche ab …', 'Syncing …') : T('Alle jetzt abgleichen', 'Sync all now')
          )
        ),
        h(
          'p.muted',
          {},
          T(
            'Installierte Spiele findet das Programm von selbst. Für die ganze Sammlung verbindest du dein Konto auf der Seite des Anbieters. Dein Passwort sieht das Programm nicht.',
            'Installed games are found automatically. To see your whole collection, sign in on the provider’s own page. This app never sees your password.'
          )
        ),
        syncEvery(),
        ...[
          [
            p => p.login,
            T('Mit Konto verbinden', 'Connect an account'),
            T(
              'Hier meldest du dich beim Anbieter an. Dann kommen die ganze Sammlung und, wo es sie gibt, Spielzeit und Erfolge.',
              'Sign in with the provider to get your whole collection and, where available, playtime and achievements.'
            ),
          ],
          [
            p => !p.login,
            T('Automatisch aus dem Launcher', 'Automatically from the launcher'),
            T(
              'Diese Spiele liest Leikora direkt aus dem Launcher auf diesem PC. Eine Anmeldung ist nicht nötig.',
              'Leikora reads these games straight from the launcher on this PC. No sign-in needed.'
            ),
          ],
        ].flatMap(([f, t, x]) => [h('h2.sect', {}, t), h('p.muted', {}, x), h('div.list2', {}, S.plats.filter(p => !LOCAL.includes(p.id) && f(p)).map(row))]),
        emulators()
      );
    },
  ],
  look: [
    () => T('Aussehen', 'Appearance'),
    box => {
      const v = applyTheme();
      box.append(
        themePick(),
        h('h2', {}, T('Eigene Farben', 'Custom colours')),
        ...COLORS().map(([k, t]) =>
          opt(
            t,
            null,
            h('input', {
              type: 'color',
              value: v[k],
              'aria-label': t,
              oninput: e => {
                S.set.colors = { ...S.set.colors, [k]: e.target.value };
                applyTheme();
              },
              onchange: () => save({ colors: S.set.colors }),
            })
          )
        ),
        opt(
          T('Größe der Titelbilder', 'Cover size'),
          null,
          h('input', {
            type: 'range',
            min: 110,
            max: 260,
            'aria-label': T('Größe der Titelbilder', 'Cover size'),
            value: S.set.cover || 152,
            oninput: e => {
              S.set.cover = +e.target.value;
              applyTheme();
            },
            onchange: () => save({ cover: S.set.cover }),
          })
        ),
        artRow(),
        h(
          'div.acts2',
          {},
          h(
            'button.btn',
            {
              onclick: async () => {
                await save({ colors: {} });
                applyTheme();
                again();
              },
            },
            T('Farben zurücksetzen', 'Reset colours')
          )
        )
      );
    },
  ],
  store: [
    () => T('Store und Preise', 'Store and prices'),
    box => {
      box.append(
        check(
          'open_in_client',
          T('Shopseiten im Client öffnen', 'Open shop pages in the client'),
          T('Ist der Client nicht installiert, öffnet sich der Browser.', 'Falls back to your browser if the client is missing.')
        ),
        check(
          'only_linked',
          T('Nur verbundene Shops zeigen', 'Only show connected shops'),
          T(
            'Gilt für Store, Kalender, Geschenke und Preisvergleich. Reine Händler wie Fanatical bleiben im Preisvergleich sichtbar.',
            'Applies to the store, calendar, giveaways and price comparison. Key shops such as Fanatical stay in the price comparison.'
          ),
          loadState
        ),
        check(
          'hide_owned',
          T('Spiele aus meiner Bibliothek ausblenden', 'Hide games from my library'),
          T('Gilt für die Store-Startseite und „Alle Spiele“.', 'Applies to the store front and “All games”.')
        ),
        check(
          'taste',
          T('Angebote nach meinem Geschmack', 'Deals to my taste'),
          T(
            'Ordnet die Startseite nach den Genres, die du am meisten spielst. Berechnet wird das nur auf diesem PC.',
            'Sorts the front page by the genres you play most. This is worked out on this PC only.'
          )
        ),
        check(
          'import_wishlist',
          T('Wunschlisten der Konten übernehmen', 'Import wishlists from accounts'),
          T(
            `Liest beim Abgleich die Wunschlisten von ${namesOf(...SYNC) || 'Steam, Epic, GOG, Xbox, PlayStation und Nintendo'}. In den Konten wird nichts geändert.`,
            X`Reads your ${namesOf(...SYNC) || 'Steam, Epic, GOG, Xbox, PlayStation and Nintendo'} wishlists on sync. Nothing is changed in those accounts.`
          )
        ),
        check(
          'wish_sync',
          T('Wunschliste in die Konten eintragen', 'Add wishes to your accounts'),
          T(
            'Beim Merken und Entfernen kannst du wählen, in welchen Shops das auch passieren soll. Klappt bei Steam, Epic, GOG, Xbox, PlayStation und Nintendo. Ausgeschaltet ändert Leikora nichts in deinen Konten.',
            'When adding or removing a game you choose the shops where it should happen too. For Steam, Epic, GOG, Xbox, PlayStation and Nintendo. Switched off, Leikora changes nothing in your accounts.'
          )
        ),
        opt(
          T('Zusatzshops', 'Extra shops'),
          T(
            'Verkaufen Schlüssel für Steam und andere Launcher, ein Konto ist nicht nötig.',
            'They sell keys for Steam and other launchers, no account needed.'
          ),
          dealerPick()
        ),
        mySubs(),
        !passes().length
          ? ''
          : check(
              'hide_unbought',
              T('Gespielte, aber nicht gekaufte Spiele ausblenden', 'Hide games you played but did not buy'),
              T(
                'Gilt für Xbox und EA, solange oben kein passendes Abo gewählt ist. Ausschalten, wenn dir Spiele von Disc fehlen. Installierte Spiele bleiben immer sichtbar.',
                'Applies to Xbox and EA while no matching subscription is selected above. Turn off if games you own on disc are missing. Installed games always stay visible.'
              ),
              () => Promise.all([loadLib(), loadState()])
            ),
        opt(
          T('Lieblingsshop', 'Favourite shop'),
          T('Wird bei gleichem Preis vorausgewählt.', 'Preselected when prices tie.'),
          h(
            'select',
            { 'aria-label': T('Lieblingsshop', 'Favourite shop'), onchange: e => save({ shop: e.target.value }) },
            h('option', { value: '' }, '–'),
            [...new Set([...S.plats.filter(p => p.shops.length).map(p => p.id), ...Object.keys(DEALERS)])]
              .filter(shown)
              .map(id => [id, P(id).name])
              .sort((a, b) => a[1].localeCompare(b[1], loc()))
              .map(([id, n]) => h('option', { value: id, selected: S.set.shop === id }, n))
          )
        )
      );
    },
  ],
  alerts: [
    () => T('Benachrichtigungen', 'Notifications'),
    box =>
      box.append(
        h(
          'p.muted',
          {},
          T(
            'Die Glocke oben sammelt alles, was du hier einschaltest. Auf Wunsch meldet sich auch Windows, solange Leikora läuft.',
            'The bell at the top collects everything you turn on here. Windows can notify you as well while Leikora is running.'
          )
        ),
        notifyMenu()
      ),
  ],
  about: [
    () => T('Über und Hilfe', 'About and help'),
    box =>
      box.append(
        h('p', {}, `${S.st.app} ${S.st.version}`),
        appRow(),
        S.st.store
          ? ''
          : check(
              'app_updates',
              T('Selbst nach Updates suchen', 'Check for updates automatically'),
              T(
                'Fragt einmal am Tag bei GitHub nach. Installiert wird nur, wenn du es anklickst.',
                'Asks GitHub once a day. Nothing is installed unless you click it.'
              )
            ),
        h('h2.sect', {}, T('Hilfe', 'Help')),
        opt(
          T('Rundgang', 'Tour'),
          T('Zeigt dir in einer Minute, wo du was findest.', 'Shows you where to find things in one minute.'),
          h('button.btn', { onclick: tour }, T('Tour starten', 'Start the tour'))
        ),
        opt(
          T('Einrichtung', 'Setup'),
          T('Führt noch einmal durch Aussehen, Konten und Schnellstart.', 'Walks you through appearance, accounts and quick start again.'),
          h(
            'button.btn',
            {
              onclick: () => {
                WZ.n = 0;
                go('setup');
              },
            },
            T('Assistent öffnen', 'Open assistant')
          )
        ),
        opt(
          T('Klingt etwas komisch?', 'Does something sound odd?'),
          T(
            'Klick auf den Text in Leikora, schreib es besser und schick es über GitHub.',
            'Click the text in Leikora, write it better and send it through GitHub.'
          ),
          h('button.btn', { onclick: startTalk }, T('Übersetzung verbessern', 'Improve the translation'))
        ),
        opt(
          T('Etwas klappt nicht?', 'Something not working?'),
          T(
            'Sammelt Version, Plattformen und die letzten Fehlermeldungen, ohne Zugangsdaten. Du siehst alles, bevor du es weitergibst.',
            'Collects the version, platforms and recent error messages, without credentials. You see everything before you share it.'
          ),
          h('button.btn', { onclick: reportDialog }, T('Fehlerbericht erstellen', 'Create error report'))
        ),
        opt(
          T('Neu in dieser Version', 'New in this version'),
          T('Das Wichtigste aus dem letzten Update.', 'The highlights of the last update.'),
          h('button.btn', { onclick: () => showNews() }, T('Neuerungen zeigen', 'Show what is new'))
        ),
        opt(
          T('Quelltext und Versionen', 'Source code and versions'),
          'github.com/Leikora/Leikora',
          h('button.btn', { onclick: () => openUrl('https://github.com/Leikora/Leikora') }, T('GitHub öffnen', 'Open GitHub'))
        ),
        opt(T('Datenordner', 'Data folder'), S.st.dir, null),
        speedRow(),
        h('h2.sect', {}, T('Rechtliches', 'Legal')),
        h('p', {}, T('Freie Software unter der GPL 3.0, ohne Gewähr.', 'Free software under the GPL 3.0, without warranty.')),
        h(
          'p.muted',
          {},
          T(
            'Steht in keiner Verbindung zu Valve, Epic, GOG, Microsoft, EA, Ubisoft, Blizzard, Amazon, Sony, Nintendo oder anderen Anbietern. Alle Marken gehören ihren Inhabern. Spieldaten: Steam, GOG und Wikidata. Preise: die Shops selbst, Gamesplanet, Green Man Gaming, IndieGala, Fanatical, GamersGate und Instant Gaming. Gratis-Spiele: GamerPower.com. Titelbilder für Emulatoren: libretro-thumbnails. Mods: Nexus Mods.',
            'Not affiliated with Valve, Epic, GOG, Microsoft, EA, Ubisoft, Blizzard, Amazon, Sony, Nintendo or other providers. All trademarks belong to their owners. Game data: Steam, GOG and Wikidata. Prices: the shops, Gamesplanet, Green Man Gaming, IndieGala, Fanatical, GamersGate and Instant Gaming. Free games: GamerPower.com. Emulator covers: libretro-thumbnails. Mods: Nexus Mods.'
          )
        ),
        h(
          'p.muted',
          {},
          T(
            'Enthält hls.js (Apache License 2.0) und die Schrift Onest (SIL Open Font License 1.1).',
            'Includes hls.js (Apache License 2.0) and the typeface Onest (SIL Open Font License 1.1).'
          )
        )
      ),
  ],
};

function settings(main, tab, top) {
  tab = TABS[tab] ? tab : 'general';
  const page = h('div.page', {}, h('h1', {}, TABS[tab][0]())),
    sc = h('div.scroll', {}, page);
  main.replaceChildren(
    h(
      'div.set',
      {},
      h(
        'nav',
        {},
        Object.entries(TABS).map(([k, [t]]) =>
          h('button', { class: k === tab ? 'on' : '', 'aria-current': k === tab ? 'page' : null, onclick: () => go('settings', k) }, t())
        )
      ),
      sc
    )
  );
  TABS[tab][1](page);
  sc.scrollTop = top || 0;
}
