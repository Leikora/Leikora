S.app = null;
const checkApp = fresh => api('app_update', { fresh }).then(u => (S.app = u));

function appRow() {
  const row = h('div');
  const draw = () => {
    const u = S.app;
    if (S.st.store)
      return row.replaceChildren(
        opt(T('Updates', 'Updates'), T('Updates kommen automatisch über den Microsoft Store.', 'Updates arrive automatically through the Microsoft Store.'), '')
      );
    row.replaceChildren(
      opt(
        u?.newer ? T(`Version ${u.version} ist da`, X`Version ${u.version} is available`) : T('Updates', 'Updates'),
        u?.newer
          ? T(`Du hast ${S.st.version}. Erschienen am ${day(u.at)}.`, X`You have ${S.st.version}. Released on ${day(u.at)}.`)
          : u
            ? u.version
              ? T('Du hast die neueste Version.', 'You have the latest version.')
              : T('Es gibt noch keine veröffentlichte Version.', 'No version has been published yet.')
            : T('Neue Versionen erscheinen auf GitHub.', 'New versions are published on GitHub.'),
        u?.newer
          ? h(
              'button.btn.pri',
              { id: 'appget', onclick: once(getApp) },
              S.canUpdate ? T('Update installieren', 'Install update') : T('Zur Download-Seite', 'Go to the download page')
            )
          : h(
              'button.btn',
              {
                onclick: once(async e => {
                  const b = e.currentTarget;
                  b.disabled = true;
                  try {
                    await checkApp(true);
                  } finally {
                    b.disabled = false;
                  }
                  draw();
                }),
              },
              T('Jetzt suchen', 'Check now')
            )
      ),
      u?.newer && u.notes ? h('div.relnotes', {}, relNotes(u.notes)) : ''
    );
  };
  draw();
  (TAURI ? TAURI.core.invoke('updatable').catch(() => false) : Promise.resolve(false)).then(v => {
    S.canUpdate = v;
    draw();
  });
  if (!S.st.store && S.set.app_updates !== false)
    checkApp()
      .then(draw)
      .catch(() => {});
  return row;
}
const relNotes = t => {
  const out = h('div');
  for (const l of t
    .split(/\r?\n/)
    .map(x => x.trim())
    .filter(Boolean)
    .slice(0, 60)) {
    const p = l.replace(/\*\*|`/g, '').replace(/\[([^\]]+)\]\([^)]*\)/g, '$1');
    if (/^#+ /.test(p)) out.append(h('h4', {}, p.replace(/^#+ /, '')));
    else if (/^[-*] /.test(p)) (out.lastChild?.tagName === 'UL' ? out.lastChild : out.appendChild(h('ul'))).append(h('li', {}, p.slice(2)));
    else out.append(h('p', {}, p));
  }
  return out;
};
async function getApp() {
  if (!S.canUpdate) return openUrl(S.app.url);
  const b = $('#appget');
  b.disabled = true;
  b.textContent = T('Lade Update …', 'Downloading update …');
  try {
    await TAURI.core.invoke('update_install');
  } catch (e) {
    toast(e, true);
    b.disabled = false;
    b.textContent = T('Noch einmal versuchen', 'Try again');
    b.nextSibling || b.after(h('button.link', { onclick: () => openUrl(S.app.url) }, T('Zur Download-Seite', 'Go to the download page')));
  }
}

const reportDialog = once(async () => {
  const text = await api('report', { ua: navigator.userAgent }),
    box = h('textarea.report', { readOnly: true, rows: 16, spellcheck: false, value: text, 'aria-label': T('Fehlerbericht', 'Error report') }),
    copy = () => navigator.clipboard.writeText(text);
  dialog(
    T('Fehlerbericht', 'Error report'),
    h(
      'div',
      {},
      h(
        'p',
        {},
        T(
          'Das ist der ganze Bericht. Zugangsdaten, Namen, Mailadressen und Kontonummern sind entfernt, und Leikora verschickt nichts von selbst. Lies ihn trotzdem kurz durch, bevor du ihn weitergibst.',
          'This is the entire report. Credentials, names, email addresses and account numbers are removed, and Leikora sends nothing by itself. Please still read it before you share it.'
        )
      ),
      box
    ),
    [
      [T('Schließen', 'Close')],
      [
        T('Als Datei speichern', 'Save as file'),
        async () => {
          toast(T('Gespeichert: ', 'Saved: ') + (await api('save_report', { text })));
          return false;
        },
      ],
      [
        T('Kopieren', 'Copy'),
        async () => {
          await copy();
          toast(T('Bericht kopiert', 'Report copied'));
          return false;
        },
      ],
      [
        T('Auf GitHub melden', 'Report on GitHub'),
        async () => {
          await copy();
          await openUrl('https://github.com/Leikora/Leikora/issues/new?template=bug.yml');
          toast(T('Der Bericht ist kopiert. Füge ihn auf GitHub mit Strg+V ein.', 'The report is copied. Paste it on GitHub with Ctrl+V.'));
          return false;
        },
        'pri',
      ],
    ]
  );
});

let noted = 0;
const noteError = t => {
  if (!t || /ResizeObserver/.test(t) || noted++ > 25) return;
  api('note_error', { text: t.slice(0, 500) }).catch(() => {});
};
addEventListener('error', e => e.message && noteError(`${e.message} (${(e.filename || '').split('/').pop()}:${e.lineno})`));
addEventListener('unhandledrejection', e => e.reason instanceof Error && noteError(String(e.reason.stack || e.reason)));

let fetched = '';
const secure = l => l.filter(u => /^https:/.test(u || ''));
function artAhead() {
  const l = S.lib.filter(g => !g.hidden),
    near = [...l].sort((a, b) => b.favorite - a.favorite || b.last - a.last).slice(0, 60),
    lists = [...near.map(covers), ...near.map(heroes), ...l.map(covers)].map(x => secure(x).slice(0, 4)).filter(x => x.length),
    key = lists.map(x => x[0]).join();
  if (key === fetched) return;
  fetched = key;
  api('art_ahead', { lists }).catch(() => {});
  warm();
}
const WARM = { kept: new Map(), urls: new Set(), room: 120e6, turn: 0 };
const wake = () => {
  for (const i of document.querySelectorAll('#main img[loading=lazy]')) if (i.src && WARM.urls.has(i.src)) i.loading = 'eager';
};
const loaded = u =>
  new Promise(ok => {
    const i = new Image();
    i.onload = () => ok(i);
    i.onerror = () => ok(null);
    i.src = local(u);
  });
async function warm() {
  const me = ++WARM.turn,
    pause = () => quiet(500).then(() => idle()),
    l = [...S.lib.filter(g => !g.hidden)].sort((a, b) => b.favorite - a.favorite || b.installed - a.installed || b.last - a.last),
    list = l.map(g => secure(covers(g))).filter(x => x.length),
    wanted = new Set(list.flat());
  for (const u of WARM.kept.keys())
    if (!wanted.has(u)) {
      WARM.urls.delete(WARM.kept.get(u).i.src);
      WARM.kept.delete(u);
    }
  let left = WARM.room - [...WARM.kept.values()].reduce((a, x) => a + x.size, 0),
    n = 0;
  const one = async urls => {
    if (urls.some(u => WARM.kept.has(u))) return;
    const bad = [];
    for (const u of urls.filter(u => !DUD.has(u))) {
      const i = await loaded(u);
      if (i) {
        const size = i.naturalWidth * i.naturalHeight * 0.17;
        left -= size;
        WARM.kept.set(u, { i, size });
        WARM.urls.add(i.src);
        if (WARM.kept.size % 60 === 0) wake();
        bad.forEach(b => DUD.add(b));
        return;
      }
      bad.push(u);
    }
  };
  const line = async () => {
    while (n < list.length && left > 0 && me === WARM.turn) {
      if (S.run.size || document.hidden) {
        await new Promise(f => setTimeout(f, 3000));
        continue;
      }
      await one(list[n++]);
      await pause();
    }
  };
  await Promise.all(Array.from({ length: 4 }, line));
  if (me === WARM.turn) wake();
}
function artRow() {
  const line = h('div.muted', {}, T('Wird gemessen …', 'Measuring …')),
    show = () =>
      api('art_size').then(
        n =>
          (line.textContent = T(
            `${size(n)} belegt. Damit laden Bilder sofort und auch ohne Internet.`,
            X`Uses ${size(n)}. Images load instantly and work offline.`
          ))
      );
  show();
  return h(
    'div.opt',
    {},
    h('div', {}, T('Gespeicherte Bilder', 'Stored images'), line),
    h(
      'button.btn',
      {
        onclick: once(async () => {
          await api('art_clear');
          fetched = '';
          WARM.kept.clear();
          WARM.urls.clear();
          DUD.clear();
          await show();
          toast(T('Bilder gelöscht. Leikora lädt sie bei Bedarf neu.', 'Images deleted. Leikora downloads them again when needed.'));
        }),
      },
      T('Bilder löschen', 'Delete images')
    )
  );
}

const speedRow = () => {
  const line = h('div.muted', {}, T(`Bereit nach ${num(S.speed || 0)} ms.`, X`Ready after ${num(S.speed || 0)} ms.`));
  api('speed')
    .then(r => r.memory && line.append(' ', T(`Belegt gerade ${size(r.memory)} Arbeitsspeicher.`, X`Uses ${size(r.memory)} of memory right now.`)))
    .catch(() => {});
  return h('div.opt', {}, h('div', {}, T('Tempo', 'Speed'), line));
};

let jumped = '';
function jumpList() {
  if (!TAURI || !S.set.setup_done) return;
  const safe = s => encodeURIComponent(s).replace(/~/g, '%7E').replace(/%/g, '~');
  const l = {
    head: T('Zuletzt gespielt', 'Recently played'),
    games: S.lib
      .filter(g => g.last && g.installed && !g.hidden && g.entries.some(e => e.installed && !e.console))
      .sort((a, b) => b.last - a.last)
      .slice(0, 8)
      .map(g => ({ title: g.title, args: '--play=' + safe(g.key), icon: g.entries.find(e => e.installed && /\.exe$/i.test(e.exe || ''))?.exe || '' })),
    tasks: [
      { title: T('Was spiele ich heute?', 'What should I play today?'), args: '--view=today' },
      { title: T('Sofa-Modus', 'Sofa mode'), args: '--view=sofa' },
    ],
  };
  const key = JSON.stringify(l);
  if (key === jumped) return;
  jumped = key;
  TAURI.core.invoke('jump_list', l).catch(() => {});
}
function runOrder(o) {
  if (!o || !hist.length || hist[pos].view === 'setup') return;
  if (o.view === 'sofa') return S.sofa || enterSofa();
  if (o.view) return go(o.view);
  const g = S.lib.find(g => g.key === o.play),
    e = g && best(g);
  if (!g) return toast(T('Dieses Spiel ist nicht mehr in der Bibliothek.', 'This game is no longer in the library.'), true);
  e?.installed ? act(g, e, 'play') : go('game', g.key);
}
