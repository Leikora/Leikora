const GPU = {
  nv: {
    460: 7,
    550: 7,
    560: 10,
    570: 13,
    580: 16,
    650: 9,
    660: 22,
    670: 28,
    680: 31,
    750: 14,
    '750ti': 18,
    760: 27,
    770: 34,
    780: 46,
    '780ti': 54,
    950: 25,
    960: 31,
    970: 50,
    980: 60,
    '980ti': 75,
    1030: 14,
    1050: 26,
    '1050ti': 32,
    1060: 57,
    1070: 78,
    '1070ti': 88,
    1080: 95,
    '1080ti': 120,
    1630: 20,
    1650: 44,
    '1650super': 58,
    1660: 67,
    '1660super': 77,
    '1660ti': 78,
    2050: 45,
    2060: 90,
    '2060super': 105,
    2070: 108,
    '2070super': 122,
    2080: 130,
    '2080super': 138,
    '2080ti': 155,
    3050: 70,
    3060: 100,
    '3060ti': 133,
    3070: 153,
    '3070ti': 163,
    3080: 200,
    '3080ti': 220,
    3090: 222,
    '3090ti': 240,
    4050: 85,
    4060: 118,
    '4060ti': 142,
    4070: 185,
    '4070super': 213,
    '4070ti': 230,
    '4070tisuper': 245,
    4080: 290,
    '4080super': 297,
    4090: 370,
    5050: 95,
    5060: 140,
    '5060ti': 165,
    5070: 220,
    '5070ti': 270,
    5080: 310,
    5090: 470,
  },
  amd: {
    260: 14,
    270: 22,
    280: 29,
    290: 45,
    '290x': 50,
    370: 22,
    380: 36,
    390: 52,
    '390x': 56,
    460: 22,
    470: 47,
    480: 53,
    550: 15,
    560: 24,
    570: 48,
    580: 56,
    590: 62,
    5500: 60,
    5600: 90,
    5700: 100,
    '5700xt': 112,
    6400: 45,
    6500: 52,
    6600: 97,
    '6600xt': 112,
    '6650xt': 115,
    6700: 125,
    '6700xt': 142,
    '6750xt': 150,
    6800: 175,
    '6800xt': 207,
    '6900xt': 222,
    '6950xt': 240,
    7600: 122,
    '7600xt': 127,
    '7700xt': 175,
    7700: 160,
    '7800xt': 213,
    '7900gre': 230,
    '7900xt': 270,
    '7900xtx': 315,
    9060: 140,
    '9060xt': 155,
    9070: 245,
    '9070xt': 275,
  },
  arc: { a380: 40, a580: 90, a750: 100, a770: 110, b570: 105, b580: 125 },
};

function gpuScores(t) {
  t =
    ' ' +
    String(t || '')
      .toLowerCase()
      .replace(/\((r|tm)\)|[®™()]/g, ' ') +
    ' ';
  const out = [],
    put = (tab, n, x) => {
      x = (x || '').replace(/[\s-]/g, '').replace(/^s$/, 'super');
      const v = tab[n + x] ?? tab[n];
      if (v) out.push(v * (/laptop|mobile|max-q|\d{4}m\b/.test(t) ? 0.78 : 1));
    };
  for (const m of t.matchAll(/(?:rtx|gtx|gts|gt|geforce)\s*-?\s*(\d{3,4})\s*-?\s*(ti\s*super|ti|super|s\b)?/g)) put(GPU.nv, m[1], m[2]);
  for (const m of t.matchAll(/(?:rx|r9|r7)\s*-?\s*(\d{3,4})\s*-?\s*(xtx|xt|gre|x\b)?/g)) put(GPU.amd, m[1], m[2]);
  for (const m of t.matchAll(/vega\s*(56|64)/g)) out.push(m[1] === '56' ? 85 : 95);
  for (const m of t.matchAll(/arc\s*(?:pro\s*)?([ab]\d{3})/g)) put(GPU.arc, m[1]);
  if (!out.length && /(iris|vega|radeon.*graphics)/.test(t)) out.push(11);
  if (!out.length && /\bu?hd graphics|intel hd/.test(t)) out.push(4);
  return out;
}

function cpuScores(t) {
  t = String(t || '')
    .toLowerCase()
    .replace(/[®™]|\((r|tm)\)/g, ' ');
  const out = [],
    tier = { 3: 0.78, 5: 1, 7: 1.15, 9: 1.28 };
  const intel = [0, 30, 40, 43, 48, 50, 54, 57, 75, 80, 88, 96, 130, 150, 155],
    ryzen = { 1: 55, 2: 62, 3: 80, 4: 80, 5: 105, 7: 145, 8: 135, 9: 165 };
  for (const m of t.matchAll(/i([3579])\s*-?\s*(\d{3,5})/g)) out.push((m[2].length === 3 ? 30 : intel[+m[2].slice(0, m[2].length - 3)] || 150) * tier[m[1]]);
  for (const m of t.matchAll(/ryzen\s*(?:tm\s*)?([3579])\s*(?:pro\s*)?(\d)(\d)(\d{2})\w*/g))
    out.push((ryzen[m[2]] || 100) * tier[m[1]] * (/x3d/.test(m[0]) ? 1.2 : 1));
  for (const m of t.matchAll(/ultra\s*([579])\s*(\d{3})/g)) out.push(155 * tier[m[1]]);
  if (/fx\s*-?\s*\d{4}/.test(t)) out.push(34);
  if (/core\s*2|phenom|athlon|pentium|celeron|dual\s*core|quad\s*core/.test(t)) out.push(18);
  if (!out.length && /\d\s*ghz/.test(t)) out.push(25);
  return out;
}
const gbOf = t => {
  const m = String(t || '').match(/(\d+(?:[.,]\d+)?)\s*(gb|mb|gigabyte)/i);
  return m ? parseFloat(m[1].replace(',', '.')) / (/mb/i.test(m[2]) ? 1024 : 1) : null;
};

function needs(html) {
  if (!html) return null;
  const o = {},
    lines = decode(html.replace(/<(br|\/?li|\/?p|\/?ul)[^>]*>/gi, '\n')).split('\n');
  for (const l of lines) {
    const m = l.match(/^\s*([^:]{2,30}):\s*(.+)$/);
    if (!m) continue;
    const k = m[1].toLowerCase(),
      v = m[2].trim();
    if (/prozessor|processor|^cpu/.test(k)) o.cpu = v;
    else if (/arbeitsspeicher|memory|^ram/.test(k) && !/video|grafik/.test(k)) o.ram = v;
    else if (/grafik|graphics|video/.test(k)) o.gpu = v;
    else if (/speicherplatz|festplatte|storage|hard/.test(k)) o.disk = v;
  }
  return Object.keys(o).length ? o : null;
}

function fitParts(n, hw, installed) {
  if (!n) return [];
  const low = l => (l.length ? Math.min(...l) : null),
    top = l => (l.length ? Math.max(...l) : null),
    cmp = (a, b, tol) => (a == null || b == null ? null : a >= b * tol ? 2 : a >= b * tol * 0.85 ? 1 : 0),
    rows = [];
  if (n.gpu) {
    let r = cmp(top(hw.gpu.flatMap(g => gpuScores(g.name))), low(gpuScores(n.gpu)), 0.97);
    const vr = gbOf(n.gpu),
      have = Math.max(0, ...hw.gpu.map(g => (g.vram || 0) / 2 ** 30));
    if (r == null && vr && have) r = cmp(have, vr, 0.95);
    rows.push(['gpu', T('Grafikkarte', 'Graphics card'), n.gpu, hw.gpu[0]?.name, r]);
  }
  if (n.cpu) rows.push(['cpu', T('Prozessor', 'Processor'), n.cpu, hw.cpu, cmp(top(cpuScores(hw.cpu)), low(cpuScores(n.cpu)), 0.95)]);
  const gb = hw.ram / 2 ** 30;
  if (n.ram && gb) rows.push(['ram', T('Arbeitsspeicher', 'Memory'), n.ram, Math.round(gb) + ' GB', cmp(gb, gbOf(n.ram), 0.93)]);
  if (n.disk && !installed && hw.drives.length) {
    const d = hw.drives.reduce((a, b) => (b.free > a.free ? b : a)),
      f = d.free / 2 ** 30;
    rows.push(['disk', T('Freier Platz', 'Free space'), n.disk, T(`${num(f)} GB auf ${d.drive}`, X`${num(f)} GB on ${d.drive}`), cmp(f, gbOf(n.disk), 1)]);
  }
  return rows;
}

function runsHere(d, hw, installed) {
  const lo = fitParts(needs(d.req_min), hw, installed),
    hi = fitParts(needs(d.req_rec), hw, installed),
    worst = l => (l.some(r => r[4] === 0) ? 0 : l.some(r => r[4] === 1) ? 1 : 2),
    sure = l => l.some(r => (r[0] === 'gpu' || r[0] === 'cpu') && r[4] != null);
  if (!sure(lo) && !sure(hi)) return null;
  if (sure(hi) && worst(hi) === 2)
    return {
      ok: 3,
      t: T('Läuft gut', 'Runs well'),
      s: T('Dein PC erfüllt die empfohlenen Anforderungen.', 'Your PC meets the recommended requirements.'),
      rows: hi,
      of: T('Empfohlen', 'Recommended'),
    };
  const w = worst(lo.length ? lo : hi),
    rows = lo.length ? lo : hi,
    of = lo.length ? T('Minimum', 'Minimum') : T('Empfohlen', 'Recommended');
  if (w === 2)
    return {
      ok: 2,
      t: T('Läuft', 'Runs'),
      s: sure(hi)
        ? T(
            'Das Minimum ist erfüllt, die Empfehlung nicht ganz. Rechne mit niedrigeren Einstellungen.',
            'Meets the minimum but not quite the recommendation. Expect lower settings.'
          )
        : T('Dein PC erfüllt die Mindestanforderungen.', 'Your PC meets the minimum requirements.'),
      rows,
      of,
    };
  return w === 1
    ? { ok: 1, t: T('Grenzwertig', 'Borderline'), s: T('Dein PC liegt knapp unter dem Minimum.', 'Your PC is just below the minimum.'), rows, of }
    : {
        ok: 0,
        t: T('Läuft wohl nicht rund', 'Probably will not run well'),
        s: T('Mindestens ein Bauteil liegt deutlich unter dem Minimum.', 'At least one part is well below the minimum.'),
        rows,
        of,
      };
}
const hardware = () =>
  (S.hw ||= api('hardware').catch(e => {
    S.hw = null;
    throw e;
  }));

function pcBox(d, installed) {
  const box = h('div.box', { hidden: true });
  if (d.req_min || d.req_rec)
    hardware()
      .then(hw => {
        const r = runsHere(d, hw, installed);
        if (!r) return;
        const w = [T('zu wenig', 'too little'), T('knapp', 'close'), T('reicht', 'fine')];
        box.hidden = false;
        box.replaceChildren(
          h('h3', {}, T('Läuft das bei mir?', 'Can my PC run it?')),
          h('p.runs.r' + r.ok, {}, h('b', {}, r.t), h('span.muted', {}, r.s)),
          h(
            'div.need',
            {},
            r.rows.map(([, n, a, b, v]) =>
              h(
                'div',
                { 'data-tip': `${r.of}: ${a}`, tabIndex: 0 },
                h('span.muted', {}, n),
                h('span', {}, b || '–'),
                h('b.v' + v, {}, v == null ? T('unklar', 'unclear') : w[v])
              )
            )
          ),
          h('p.muted.small', {}, T('Geschätzt aus den Angaben im Shop.', 'Estimated from the details in the shop.'))
        );
      })
      .catch(() => {});
  return box;
}

function betterCopy(g) {
  const l = g.entries.filter(e => !e.console);
  if (l.length < 2) return null;
  const ach = e => g.ach?.find(a => a.p === e.platform)?.got || 0,
    by = f => [...l].sort((a, b) => f(b) - f(a)),
    t = by(e => e.playtime_min || 0),
    a = by(ach);
  if (t[0].playtime_min >= 30 && t[0].playtime_min > (t[1].playtime_min || 0) * 1.3)
    return [
      t[0],
      T(`Hier hast du ${hours(t[0].playtime_min)} gespielt.`, X`You played ${hours(t[0].playtime_min)} here.`) +
        (ach(t[0]) ? ' ' + T(`Erfolge: ${ach(t[0])}.`, X`Achievements: ${ach(t[0])}.`) : '') +
        ' ' +
        T('Dein Spielstand liegt meist auch dort.', 'Your saves are most likely here too.'),
    ];
  if (ach(a[0]) > ach(a[1])) return [a[0], T(`Hier hast du ${ach(a[0])} Erfolge.`, X`You have ${ach(a[0])} achievements here.`)];
  const i = l.filter(e => e.installed);
  if (i.length === 1) return [i[0], T('Diese Version ist schon installiert.', 'This copy is already installed.')];
  const gog = l.find(e => e.platform === 'gog');
  return gog ? [gog, T('Läuft ohne Launcher und ohne Kopierschutz.', 'Runs without a launcher and without copy protection.')] : null;
}

function betterLine(g, setMeta) {
  const b = betterCopy(g);
  if (!b) return '';
  const [e, why] = b;
  return h(
    'div.better',
    {},
    h('b', {}, T('Am besten über ', 'Best on ') + P(e.platform).name),
    h('p.muted', {}, why),
    g.prefer !== e.platform ? h('button.link', { onclick: () => setMeta({ prefer: e.platform }) }, T('Immer hier starten', 'Always start here')) : ''
  );
}

async function shrink(file, w, hh) {
  const b = await createImageBitmap(file),
    s = Math.min(1, w / b.width, hh / b.height),
    c = h('canvas', { width: Math.round(b.width * s), height: Math.round(b.height * s) });
  c.getContext('2d').drawImage(b, 0, 0, c.width, c.height);
  return c.toDataURL('image/jpeg', 0.86);
}

function artDialog(g, setMeta) {
  let kind = 'cover';
  const steam = g.entries.find(e => e.platform === 'steam')?.id || '',
    grid = h('div.arts'),
    url = h('input', { type: 'url', placeholder: 'https://…' }),
    file = h('input', { type: 'file', accept: 'image/*', hidden: true });
  const use = guard(async v => {
    await setMeta({ [kind]: v });
    d.close();
  });
  const draw = async () => {
    const wide_ = kind === 'hero',
      own = [...new Set((wide_ ? [...heroes(g)] : [S.box[g.key]?.[0], ...covers(g)]).map(safeImg).filter(Boolean))],
      k = kind,
      one = (u, t, by) =>
        h(
          'button',
          { class: wide_ ? 'w' : '', title: by ? T('von ', 'by ') + by : '', onclick: () => use(u) },
          pic([t || u], () => '')
        );
    grid.replaceChildren(...own.map(u => one(u)), h('p.loading', {}, T('Suche Bilder …', 'Looking for artwork …')));
    try {
      const r = await api('artwork', { title: g.title, steam, kind });
      if (k !== kind) return;
      grid.replaceChildren(
        ...own.map(u => one(u)),
        ...r.map(i => one(i.url, i.thumb, i.by)),
        own.length + r.length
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
      grid.lastChild.replaceWith(h('p.err', {}, String(e)));
    }
  };
  file.onchange = guard(async () => {
    if (file.files[0]) await use(await shrink(file.files[0], kind === 'hero' ? 1920 : 600, kind === 'hero' ? 1080 : 900));
  });
  const d = dialog(
    T('Bilder ändern', 'Change artwork'),
    h(
      'div',
      {},
      h(
        'div.arow',
        {},
        segment(
          [
            ['cover', T('Titelbild', 'Cover')],
            ['hero', T('Hintergrund', 'Background')],
          ],
          kind,
          v => {
            kind = v;
            draw();
          }
        ),
        h('button.btn', { type: 'button', onclick: () => file.click() }, T('Datei wählen …', 'Choose a file …')),
        file
      ),
      grid,
      h('label', { style: { margin: '16px 0 0' } }, T('Oder die Adresse eines Bildes', 'Or the address of an image'), url)
    ),
    [
      [
        T('Auf Standard zurücksetzen', 'Reset to default'),
        async () => {
          await setMeta({ cover: null, hero: null });
        },
      ],
      [T('Schließen', 'Close')],
      [
        T('Adresse übernehmen', 'Use address'),
        async () => {
          const u = url.value.trim();
          if (!/^https:\/\//.test(u)) throw T('Die Adresse muss mit https:// beginnen', 'The address must start with https://');
          await setMeta({ [kind]: u });
        },
        'pri',
      ],
    ]
  );
  d.classList.add('wide');
  draw();
}

function prepDialog(g, setMeta) {
  const p = structuredClone(g.prep || {}),
    apps = p.apps || [];
  let vol = p.volume ?? null;
  const list = h('div.preps'),
    known = !!best(g)?.install_dir;
  const draw = () =>
    list.replaceChildren(
      ...apps.map((a, i) =>
        h(
          'div',
          {},
          h(
            'div.arow',
            {},
            h('input', {
              value: a.path || '',
              placeholder: 'C:\\Programme\\…\\tool.exe',
              'aria-label': T('Programm', 'Program'),
              oninput: e => (a.path = e.target.value.trim()),
            }),
            TAURI
              ? h(
                  'button.btn',
                  {
                    type: 'button',
                    onclick: guard(async () => {
                      const f = await TAURI.core.invoke('pick_exe');
                      if (f) {
                        a.path = f;
                        draw();
                      }
                    }),
                  },
                  T('Wählen …', 'Browse …')
                )
              : '',
            h(
              'button.btn.icon',
              {
                type: 'button',
                title: T('Entfernen', 'Remove'),
                onclick: () => {
                  apps.splice(i, 1);
                  draw();
                },
              },
              ico('close')
            )
          ),
          h(
            'div.arow',
            {},
            h('input', {
              value: a.args || '',
              placeholder: T('Startoptionen (optional)', 'Launch options (optional)'),
              'aria-label': T('Startoptionen', 'Launch options'),
              oninput: e => (a.args = e.target.value.trim()),
            }),
            h(
              'label.chk',
              {},
              h('input', { type: 'checkbox', checked: a.close !== false, onchange: e => (a.close = e.target.checked) }),
              T('Danach schließen', 'Close afterwards')
            )
          )
        )
      ),
      h(
        'button.btn',
        {
          type: 'button',
          onclick: () => {
            apps.push({ path: '', args: '', close: true });
            draw();
          },
        },
        ico('plus'),
        T('Programm hinzufügen', 'Add a program')
      )
    );
  draw();
  const disp = h(
    'select',
    { disabled: !known, 'aria-label': T('Bildschirme', 'Displays') },
    [
      ['', T('Nicht ändern', 'Leave as is')],
      ['internal', T('Nur Hauptbildschirm', 'Main display only')],
      ['external', T('Nur zweiter Bildschirm', 'Second display only')],
      ['clone', T('Duplizieren', 'Duplicate')],
      ['extend', T('Erweitern', 'Extend')],
    ].map(([v, t]) => h('option', { value: v, selected: (p.display || '') === v }, t))
  );
  const out = h('b', {}, vol == null ? T('Nicht ändern', 'Leave as is') : vol + ' %'),
    rng = h('input', {
      type: 'range',
      min: 0,
      max: 100,
      step: 5,
      value: vol ?? 50,
      disabled: !known || vol == null,
      'aria-label': T('Lautstärke', 'Volume'),
      oninput: e => {
        vol = +e.target.value;
        out.textContent = vol + ' %';
      },
    }),
    on = h('input', {
      type: 'checkbox',
      checked: vol != null,
      disabled: !known,
      'aria-label': T('Lautstärke setzen', 'Set volume'),
      onchange: e => {
        vol = e.target.checked ? +rng.value : null;
        rng.disabled = vol == null;
        out.textContent = vol == null ? T('Nicht ändern', 'Leave as is') : vol + ' %';
      },
    });
  const d = dialog(
    T('Startprofil', 'Launch profile'),
    h(
      'div',
      {},
      h(
        'p.muted',
        {},
        T(
          `Passiert, bevor ${g.title} startet. Nach dem Spielen stellt Leikora alles zurück.`,
          X`Happens before ${g.title} starts. Leikora puts everything back after you play.`
        )
      ),
      h('h3', {}, T('Programme starten', 'Start programs')),
      list,
      opt(T('Bildschirme', 'Displays'), T('Wie Windows-Taste und P', 'Like Windows key and P'), disp),
      opt(T('Lautstärke', 'Volume'), out, h('span.keys', {}, rng, on)),
      known
        ? ''
        : h(
            'p.muted',
            {},
            T(
              'Bildschirm und Lautstärke gehen nur bei Spielen, deren Ordner Leikora kennt. Sonst merkt es nicht, wann du fertig bist.',
              'Displays and volume only work for games whose folder Leikora knows. Otherwise it cannot tell when you are done.'
            )
          )
    ),
    [
      ...(g.prep ? [[T('Profil löschen', 'Delete profile'), () => setMeta({ prep: null })]] : []),
      [T('Abbrechen', 'Cancel')],
      [
        T('Speichern', 'Save'),
        async () => {
          const a = apps.filter(a => a.path);
          await setMeta({ prep: a.length || disp.value || vol != null ? { apps: a, display: disp.value || null, volume: vol } : null });
        },
        'pri',
      ],
    ]
  );
  d.classList.add('wide');
}

function modsBox(g) {
  const box = h('div.box', { hidden: true });
  api('mods', { key: g.key, title: g.title })
    .then(m => {
      const steam = g.entries.find(e => e.platform === 'steam')?.id;
      if (!m.nexus && !(m.workshop && steam) && !m.folders.length) return;
      box.hidden = false;
      box.replaceChildren(
        h('h3', {}, 'Mods'),
        h(
          'div.tags',
          {},
          m.nexus
            ? h(
                'button.btn',
                { onclick: () => openUrl('https://www.nexusmods.com/games/' + encodeURIComponent(m.nexus.domainName)) },
                T(`Nexus Mods, ${num(m.nexus.modCount)} Mods`, X`Nexus Mods, ${num(m.nexus.modCount)} mods`)
              )
            : '',
          m.workshop && steam ? h('button.btn', { onclick: () => openUrl(`https://steamcommunity.com/app/${steam}/workshop/`) }, 'Steam Workshop') : ''
        ),
        m.folders.length
          ? h(
              'div.mfold',
              {},
              m.folders.map((f, n) =>
                h(
                  'button.link',
                  { onclick: guard(() => api('mods_open', { key: g.key, n })) },
                  f.workshop ? T('Abonniert im Workshop', 'Subscribed in the Workshop') : f.name,
                  h('span.muted', {}, ' ' + N(f.count, 'Eintrag', 'Einträge', 'item', 'items'))
                )
              )
            )
          : ''
      );
    })
    .catch(() => {});
  return box;
}
